//! Contextual tab completion for commands, subcommands, live session symbols, variables, and sandbox paths.

use crate::abi::RESOLVE_READ;
use crate::host;
use crate::interp::{Interp, LANGUAGE};
use crate::shell::{json_string, World};
use crate::table::{Kind, Table};
use std::collections::BTreeSet;
use std::path::PathBuf;

const MAX_COMPLETIONS: usize = 256;

const KEYWORDS: [&str; 6] = ["if", "for", "while", "until", "case", "function"];

/// Result of completing a line at a byte cursor offset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    pub start: usize,
    pub end: usize,
    pub candidates: Vec<String>,
}

impl Completion {
    /// Serializes as `{"start":N,"end":N,"candidates":[...]}`.
    pub fn to_json(&self) -> String {
        let items: Vec<String> = self.candidates.iter().map(|c| json_string(c)).collect();
        format!(r#"{{"start":{},"end":{},"candidates":[{}]}}"#, self.start, self.end, items.join(","))
    }
}

/// Computes completions for `line` at byte offset `cursor` in the given interpreter and world.
pub(crate) fn complete(interp: &mut Interp, world: &mut World, line: &str, cursor: usize) -> Completion {
    let end = clamp_char_boundary(line, cursor);
    let prefix_line = &line[..end];
    let (seg_start, tokens, current_start, current_raw) = parse_active_segment(prefix_line);
    let _ = seg_start;
    let prefix = unescape_prefix(current_raw);

    if let Some(var_prefix) = current_raw.strip_prefix("${") {
        let mut out = BTreeSet::new();
        for name in interp.variable_names() {
            if name.starts_with(var_prefix) {
                out.insert(format!("${{{name}}}"));
            }
        }
        return finish(current_start, end, out);
    }
    if let Some(var_prefix) = current_raw.strip_prefix('$') {
        if !var_prefix.contains(['(', '{', '\'']) {
            let mut out = BTreeSet::new();
            for name in interp.variable_names() {
                if name.starts_with(var_prefix) {
                    out.insert(format!("${name}"));
                }
            }
            return finish(current_start, end, out);
        }
    }

    let table = world.session(interp.session).map(|s| s.table.clone()).unwrap_or_else(Table::builtins);

    if tokens.is_empty() {
        if prefix.contains('/') || prefix.starts_with('.') || prefix.starts_with('~') {
            return finish(current_start, end, complete_paths(world, interp.session, &prefix, false));
        }
        return finish(current_start, end, complete_commands(interp, &table, &prefix));
    }

    if let Some(prev) = tokens.last() {
        if matches!(prev.as_str(), ">" | ">>" | "<" | "2>" | "2>>" | "&>" | "&>>" | "1>" | "1>>") {
            return finish(current_start, end, complete_paths(world, interp.session, &prefix, false));
        }
    }

    let cmd = table.canonical(&tokens[0]);
    let arg_index = tokens.len();
    let sub1 = tokens.get(1).map(|s| s.to_lowercase());
    let mut out = BTreeSet::new();

    if arg_index == 1 {
        if let Some(subs) = subcommands_for(&cmd) {
            for s in subs {
                if starts_with_icase(s, &prefix) {
                    out.insert((*s).to_string());
                }
            }
        }
        if matches!(cmd.as_str(), "man" | "which" | "command") {
            out.extend(complete_commands(interp, &table, &prefix));
        }
        if cmd == "cd" {
            out.extend(complete_paths(world, interp.session, &prefix, true));
        } else if is_path_command(&cmd) || prefix.contains('/') || prefix.starts_with('.') || prefix.starts_with('~') {
            out.extend(complete_paths(world, interp.session, &prefix, false));
        }
        add_live_completions(interp, world, &table, &cmd, arg_index, sub1.as_deref(), &prefix, &mut out);
        return finish(current_start, end, out);
    }

    // Nested subcommands and positional arguments (arg_index >= 2).
    if cmd == "cheat" && sub1.as_deref() == Some("db") && arg_index == 2 {
        for s in ["status", "find", "load", "update", "prune"] {
            if starts_with_icase(s, &prefix) {
                out.insert(s.to_string());
            }
        }
    } else if cmd == "set" && matches!(tokens.last().map(String::as_str), Some("-o" | "+o")) {
        for s in ["errexit", "nounset", "pipefail", "xtrace"] {
            if starts_with_icase(s, &prefix) {
                out.insert(s.to_string());
            }
        }
    } else if cmd == "bp" && arg_index == 2 && !is_bp_sub(sub1.as_deref().unwrap_or("")) {
        // After `bp <cpu> <tab>`, offer bp subcommands.
        for s in ["add", "write", "read", "uninit", "list", "on", "off", "remove"] {
            if starts_with_icase(s, &prefix) {
                out.insert(s.to_string());
            }
        }
    }

    add_live_completions(interp, world, &table, &cmd, arg_index, sub1.as_deref(), &prefix, &mut out);
    if is_path_arg(&cmd, sub1.as_deref(), arg_index) || prefix.contains('/') || prefix.starts_with('.') || prefix.starts_with('~') {
        out.extend(complete_paths(world, interp.session, &prefix, cmd == "cd"));
    }

    finish(current_start, end, out)
}

fn add_live_completions(interp: &mut Interp, world: &mut World, table: &Table, cmd: &str, arg_index: usize, sub1: Option<&str>, prefix: &str, out: &mut BTreeSet<String>) {
    if takes_space_at(cmd, arg_index, sub1) {
        add_matching(out, &live_spaces(interp, world, table), prefix);
    }
    if takes_cpu_at(cmd, arg_index, sub1) {
        add_matching(out, &live_cpus(interp, world, table), prefix);
    }
    if takes_label_at(cmd, arg_index, sub1) {
        add_matching(out, &live_labels(interp, world, table), prefix);
    }
}

fn finish(start: usize, end: usize, set: BTreeSet<String>) -> Completion {
    Completion { start, end, candidates: set.into_iter().take(MAX_COMPLETIONS).collect() }
}

fn clamp_char_boundary(text: &str, cursor: usize) -> usize {
    let mut pos = cursor.min(text.len());
    while pos > 0 && !text.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

fn starts_with_icase(candidate: &str, prefix: &str) -> bool {
    candidate.len() >= prefix.len()
        && candidate.get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn add_matching(out: &mut BTreeSet<String>, items: &[String], prefix: &str) {
    for item in items {
        if starts_with_icase(item, prefix) {
            out.insert(item.clone());
        }
    }
}

fn unescape_prefix(raw: &str) -> String {
    let trimmed = raw.trim_start_matches(['"', '\'']);
    let mut out = String::with_capacity(trimmed.len());
    let mut chars = trimmed.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Splits the active command segment ending at cursor into prior tokens and the current token span.
fn parse_active_segment(prefix_line: &str) -> (usize, Vec<String>, usize, &str) {
    let bytes = prefix_line.as_bytes();
    let mut seg_start = 0usize;
    let mut in_sq = false;
    let mut in_dq = false;
    let mut esc = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if esc {
            esc = false;
            i += 1;
            continue;
        }
        if b == b'\\' && !in_sq {
            esc = true;
            i += 1;
            continue;
        }
        if b == b'\'' && !in_dq {
            in_sq = !in_sq;
            i += 1;
            continue;
        }
        if b == b'"' && !in_sq {
            in_dq = !in_dq;
            i += 1;
            continue;
        }
        if !in_sq && !in_dq {
            if matches!(b, b';' | b'|' | b'\n' | b'(' | b'{') {
                seg_start = i + 1;
                if b == b'|' && bytes.get(i + 1) == Some(&b'&') {
                    seg_start = i + 2;
                    i += 2;
                    continue;
                }
            } else if b == b'&' && bytes.get(i + 1) == Some(&b'&') {
                seg_start = i + 2;
                i += 2;
                continue;
            }
        }
        i += 1;
    }

    let segment = &prefix_line[seg_start..];
    let mut tokens = Vec::new();
    let mut tok_start: Option<usize> = None;
    let mut in_sq = false;
    let mut in_dq = false;
    let mut esc = false;
    let sbytes = segment.as_bytes();
    let mut j = 0usize;
    while j < sbytes.len() {
        let b = sbytes[j];
        if esc {
            esc = false;
            j += 1;
            continue;
        }
        if b == b'\\' && !in_sq {
            if tok_start.is_none() {
                tok_start = Some(j);
            }
            esc = true;
            j += 1;
            continue;
        }
        if b == b'\'' && !in_dq {
            if tok_start.is_none() {
                tok_start = Some(j);
            }
            in_sq = !in_sq;
            j += 1;
            continue;
        }
        if b == b'"' && !in_sq {
            if tok_start.is_none() {
                tok_start = Some(j);
            }
            in_dq = !in_dq;
            j += 1;
            continue;
        }
        if !in_sq && !in_dq && matches!(b, b' ' | b'\t') {
            if let Some(s) = tok_start.take() {
                tokens.push(unescape_prefix(&segment[s..j]));
            }
            j += 1;
            continue;
        }
        if !in_sq && !in_dq && matches!(b, b'>' | b'<') {
            if let Some(s) = tok_start.take() {
                let prev = &segment[s..j];
                if matches!(prev, "1" | "2" | "&") {
                    let mut k = j;
                    while k < sbytes.len() && matches!(sbytes[k], b'>' | b'<') {
                        k += 1;
                    }
                    tokens.push(segment[s..k].to_string());
                    j = k;
                    continue;
                }
                tokens.push(unescape_prefix(prev));
            }
            let mut k = j;
            while k < sbytes.len() && matches!(sbytes[k], b'>' | b'<') {
                k += 1;
            }
            tokens.push(segment[j..k].to_string());
            j = k;
            continue;
        }
        if tok_start.is_none() {
            tok_start = Some(j);
        }
        j += 1;
    }

    match tok_start {
        Some(s) => (seg_start, tokens, seg_start + s, &segment[s..]),
        None => (seg_start, tokens, prefix_line.len(), ""),
    }
}

fn complete_commands(interp: &Interp, table: &Table, prefix: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for entry in table.entries() {
        if starts_with_icase(&entry.name, prefix) {
            out.insert(entry.name.clone());
        }
    }
    for alias in table.alias_names() {
        if starts_with_icase(&alias, prefix) {
            out.insert(alias);
        }
    }
    for name in LANGUAGE {
        if starts_with_icase(name, prefix) {
            out.insert(name.to_string());
        }
    }
    for kw in KEYWORDS {
        if starts_with_icase(kw, prefix) {
            out.insert(kw.to_string());
        }
    }
    for func in interp.function_names() {
        if starts_with_icase(&func, prefix) {
            out.insert(func);
        }
    }
    out
}

fn subcommands_for(cmd: &str) -> Option<&'static [&'static str]> {
    Some(match cmd {
        "bp" => &["add", "write", "read", "uninit", "when", "depth", "forbid", "log", "list", "on", "off", "remove"],
        "stack" => &["status", "threads", "locks", "events", "dump", "watch", "selftest"],
        "trace" => &["on", "off", "tail", "export", "stream", "status", "clear"],
        "cores" => &["ls", "info", "fetch", "get", "update", "rollback", "rm", "verify", "approve", "default", "wait"],
        "cheat" => &["add", "poke", "gg", "rompatch", "list", "master", "enable", "disable", "remove", "clear", "save", "load", "files", "import", "export", "db", "from-freeze"],
        "tmux" => &["new", "list", "switch", "kill"],
        "watch" => &["add", "list", "log", "summary", "clear", "remove"],
        "search" => &["unknown", "refine", "changed", "unchanged", "increased", "decreased", "incby", "decby", "list", "reset"],
        "snapshot" => &["list", "remove"],
        "label" => &["add", "list", "at", "remove", "clear", "load", "save"],
        "freeze" => &["add", "list", "remove", "clear"],
        "profile" => &["on", "off", "arm", "clear", "top", "hottest"],
        "counters" => &["on", "off", "clear", "top", "cold"],
        "cov" => &["on", "off", "arm", "clear", "mark", "new", "funcs", "status", "save", "load", "export"],
        "cdl" => &["on", "off", "status", "save", "load", "clear"],
        "events" => &["on", "off", "status", "list", "clear"],
        "dma" => &["log", "stats"],
        "framelog" => &["add", "list", "show", "clear", "remove"],
        "copflow" => &["on", "off", "clear", "tail", "stats", "poll"],
        "memcard" => &["ls", "cp", "mv", "rm", "import", "new", "dup", "rename"],
        "chd" => &["ls", "convert", "check", "wait"],
        "pkg" => &["make", "ls", "check", "migrate", "patch", "zip", "identity", "wait"],
        "rom" => &["hash", "check", "dups", "wait"],
        "scrape" => &["ls", "plan", "run", "status", "wait"],
        "state" => &["save", "load"],
        "log" => &["on", "off", "status"],
        "history" => &["clear"],
        "set" => &["-e", "-u", "-x", "-o", "+e", "+u", "+x", "+o", "--"],
        "mem" => &["find"],
        "eval" => &["symbols"],
        "runto" => &["nmi", "irq", "brk", "cop", "scanline", "dot", "frame"],
        "step" => &["over", "out"],
        _ => return None,
    })
}

fn is_bp_sub(word: &str) -> bool {
    matches!(word, "add" | "write" | "read" | "uninit" | "when" | "depth" | "forbid" | "log" | "list" | "on" | "off" | "remove")
}

fn is_path_command(cmd: &str) -> bool {
    matches!(cmd, "cd" | "ls" | "cat" | "head" | "tail" | "wc" | "cp" | "touch" | "find" | "xxd" | "hexdump" | "nano" | "source" | "." | "trust" | "hotaru" | "core")
}

fn is_path_arg(cmd: &str, sub1: Option<&str>, arg_index: usize) -> bool {
    if is_path_command(cmd) {
        return true;
    }
    matches!(
        (cmd, sub1, arg_index),
        ("label", Some("load" | "save"), 2)
            | ("trace", Some("export" | "stream"), 2)
            | ("cov", Some("save" | "load" | "export"), 2)
            | ("cdl", Some("save" | "load"), 3)
            | ("cheat", Some("import" | "export"), 2)
            | ("stack", Some("dump"), 2)
            | ("dump", _, 4)
            | ("load", _, 3)
            | ("state", Some("save" | "load"), 2)
    )
}

fn takes_space_at(cmd: &str, arg_index: usize, sub1: Option<&str>) -> bool {
    match (cmd, arg_index, sub1) {
        ("mem" | "write" | "memfind" | "dump" | "load" | "tile" | "tilemap" | "snapshot" | "search" | "writers" | "readers" | "disasm", 1, _) => true,
        ("mem", 2, Some("find")) => true,
        ("search", 2, Some("unknown")) => true,
        ("watch", 2, Some("add")) => true,
        ("bp", 2, Some("write" | "read" | "uninit")) => true,
        ("freeze" | "framelog", 2, Some("add")) => true,
        ("counters", 2, Some("on")) => true,
        ("cdl", 2, Some("on" | "save" | "load")) => true,
        ("cheat", 2, Some("poke")) => true,
        _ => false,
    }
}

fn takes_cpu_at(cmd: &str, arg_index: usize, _sub1: Option<&str>) -> bool {
    arg_index == 1 && matches!(cmd, "regs" | "setreg" | "disasm" | "bt" | "step" | "eval" | "bp" | "cov" | "profile" | "callers")
}

fn takes_label_at(cmd: &str, arg_index: usize, sub1: Option<&str>) -> bool {
    match (cmd, arg_index, sub1) {
        ("runto" | "addr" | "callers", 1, _) => true,
        ("eval", _, _) => true,
        ("disasm", 2, _) => true,
        ("bp", 2, Some("add")) => true,
        ("label", 2, Some("remove" | "at")) => true,
        _ => false,
    }
}

/// Runs a read-only command directly without mutating `$?`, history, or `Shell::output`.
fn query_read_only(interp: &mut Interp, world: &mut World, table: &Table, command: &str, args: &[String]) -> Option<String> {
    let entry = table.find(command)?;
    let prev_ro = world.read_only_context;
    world.read_only_context = true;
    let res = match entry.kind {
        Kind::Module(index) => host::run_module(interp, world, index, command, args, None),
        Kind::Host(registration) => host::run(interp, world, registration, command, args, None),
        _ => {
            world.read_only_context = prev_ro;
            return None;
        }
    };
    world.read_only_context = prev_ro;
    match res {
        Ok(outcome) if outcome.status == 0 => Some(outcome.output),
        _ => None,
    }
}

fn live_spaces(interp: &mut Interp, world: &mut World, table: &Table) -> Vec<String> {
    let args = vec!["spaces".to_string()];
    let Some(output) = query_read_only(interp, world, table, "spaces", &args) else { return Vec::new() };
    let mut names = Vec::new();
    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("  ") {
            if let Some(name) = rest.split_whitespace().next() {
                names.push(name.to_string());
            }
        }
    }
    names
}

fn live_cpus(interp: &mut Interp, world: &mut World, table: &Table) -> Vec<String> {
    let args = vec!["cpus".to_string()];
    let Some(output) = query_read_only(interp, world, table, "cpus", &args) else { return Vec::new() };
    let mut names = Vec::new();
    for line in output.lines() {
        if line.contains("PC=") {
            if let Some(rest) = line.strip_prefix("  ") {
                if let Some(name) = rest.split_whitespace().next() {
                    names.push(name.to_string());
                }
            }
        }
    }
    names
}

fn live_labels(interp: &mut Interp, world: &mut World, table: &Table) -> Vec<String> {
    let args = vec!["label".to_string(), "list".to_string()];
    let Some(output) = query_read_only(interp, world, table, "label", &args) else { return Vec::new() };
    let mut names = Vec::new();
    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("  $") {
            let mut parts = rest.split_whitespace();
            let _addr = parts.next();
            if let Some(name) = parts.next() {
                names.push(name.to_string());
            }
        }
    }
    names
}

/// Completes sandboxed filesystem entries relative to `session.cwd` without escaping the sandbox.
fn complete_paths(world: &World, session: u32, prefix: &str, dirs_only: bool) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let cwd = world.cwd(session);
    let expanded = if prefix == "~" {
        "/".to_string()
    } else if let Some(rest) = prefix.strip_prefix("~/") {
        format!("/{rest}")
    } else {
        prefix.to_string()
    };
    let (dir_prefix, leaf_prefix) = match expanded.rfind('/') {
        Some(idx) => (&expanded[..=idx], &expanded[idx + 1..]),
        None => ("", expanded.as_str()),
    };
    let lookup_dir = if dir_prefix.is_empty() { "." } else { dir_prefix };
    let (inside, resolved_dir) = world.sandbox.resolve_from(lookup_dir, &cwd, RESOLVE_READ);
    if !inside {
        return out;
    }
    let Ok(entries) = std::fs::read_dir(&resolved_dir) else { return out };
    let show_hidden = leaf_prefix.starts_with('.');
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') && !show_hidden {
            continue;
        }
        if has_control_char(&name) {
            continue;
        }
        if !name.starts_with(leaf_prefix) {
            continue;
        }
        let child_shell = format!("{dir_prefix}{name}");
        let (child_inside, child_resolved) = world.sandbox.resolve_from(&child_shell, &cwd, RESOLVE_READ);
        if !child_inside {
            continue;
        }
        let is_dir = PathBuf::from(&child_resolved).is_dir();
        if dirs_only && !is_dir {
            continue;
        }
        let mut suggestion = child_shell;
        if is_dir {
            suggestion.push('/');
        }
        out.insert(suggestion);
        if out.len() >= MAX_COMPLETIONS {
            break;
        }
    }
    out
}

fn has_control_char(text: &str) -> bool {
    text.chars().any(|c| {
        let code = c as u32;
        code < 0x20 || code == 0x7F || (0x80..=0x9F).contains(&code)
    })
}
