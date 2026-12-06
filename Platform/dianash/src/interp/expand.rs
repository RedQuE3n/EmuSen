//! Word, brace, tilde, variable, parameter, and command-substitution expansion.

use super::glob::{
    GlobTok, compile_glob, expand_glob, has_unquoted_glob, strip_prefix_glob, strip_suffix_glob,
};
use super::{Exec, Flow, Interp, MAX_BRACE_RESULTS, MAX_SUBSHELL_DEPTH};
use crate::ast::{PartKind, Word, WordPart};
use crate::lexer::{self, Lexed};
use crate::parser;
use crate::shell::World;

impl Interp {
    /// Expands a word with brace expansion, tilde expansion, parameter/command/arithmetic expansion, splitting, and globbing.
    pub(super) fn expand_word(&mut self, world: &mut World, word: &Word) -> Exec<Vec<String>> {
        let braced = expand_braces(word);
        let mut results = Vec::new();
        for mut w in braced {
            expand_tilde(&mut w);
            results.extend(self.expand_word_no_brace(world, &w)?);
        }
        Ok(results)
    }

    fn expand_word_no_brace(&mut self, world: &mut World, word: &Word) -> Exec<Vec<String>> {
        if word.parts.is_empty() {
            return Ok(vec![String::new()]);
        }
        // Handle quoted `"$@"` splitting into distinct positional words.
        if word.parts.iter().any(|p| p.kind == PartKind::Variable && p.text == "@" && p.quoted) {
            return self.expand_word_with_quoted_at(world, word);
        }
        let mut text: Vec<(char, bool)> = Vec::new();
        let mut unquoted = false;
        for part in &word.parts {
            let value = self.expand_part(world, part)?;
            if !part.quoted {
                unquoted = true;
            }
            text.extend(value.chars().map(|c| (c, part.quoted)));
        }
        let cwd = world.cwd(self.session);
        if !unquoted {
            return Ok(vec![text.into_iter().map(|(c, _)| c).collect()]);
        }
        let mut split_words: Vec<Vec<(char, bool)>> = Vec::new();
        let mut current: Vec<(char, bool)> = Vec::new();
        for (c, quoted) in text {
            if matches!(c, ' ' | '\t' | '\n') && !quoted {
                if !current.is_empty() {
                    split_words.push(std::mem::take(&mut current));
                }
            } else {
                current.push((c, quoted));
            }
        }
        if !current.is_empty() {
            split_words.push(current);
        }
        let mut out = Vec::new();
        for chars in split_words {
            if has_unquoted_glob(&chars) {
                let matched = expand_glob(world, &cwd, &chars);
                if matched.is_empty() {
                    out.push(chars.into_iter().map(|(c, _)| c).collect());
                } else {
                    out.extend(matched);
                }
            } else {
                out.push(chars.into_iter().map(|(c, _)| c).collect());
            }
        }
        Ok(out)
    }

    fn expand_word_with_quoted_at(&mut self, world: &mut World, word: &Word) -> Exec<Vec<String>> {
        let params: Vec<String> = self.current_frame().get(1..).map(|s| s.to_vec()).unwrap_or_default();
        let mut words: Vec<String> = vec![String::new()];
        let mut had_non_at = false;
        for part in &word.parts {
            if part.kind == PartKind::Variable && part.text == "@" && part.quoted {
                if params.is_empty() {
                    continue;
                }
                let prefix = words.pop().unwrap_or_default();
                for (i, param) in params.iter().enumerate() {
                    if i == 0 {
                        words.push(format!("{prefix}{param}"));
                    } else {
                        words.push(param.clone());
                    }
                }
            } else {
                had_non_at = true;
                let value = self.expand_part(world, part)?;
                if let Some(last) = words.last_mut() {
                    last.push_str(&value);
                }
            }
        }
        if params.is_empty() && !had_non_at {
            return Ok(Vec::new());
        }
        Ok(words)
    }

    /// Expands a word into a single string (no splitting or pathname globbing), still applying tilde expansion.
    pub(super) fn expand_word_single(&mut self, world: &mut World, word: &Word) -> Exec<String> {
        let mut w = word.clone();
        expand_tilde(&mut w);
        let mut out = String::new();
        for part in &w.parts {
            out.push_str(&self.expand_part(world, part)?);
        }
        Ok(out)
    }

    /// Expands a `case` pattern word into glob tokens, keeping quoted characters literal.
    pub(super) fn expand_pattern(&mut self, world: &mut World, word: &Word) -> Exec<Vec<GlobTok>> {
        let mut chars: Vec<(char, bool)> = Vec::new();
        for part in &word.parts {
            let value = self.expand_part(world, part)?;
            chars.extend(value.chars().map(|c| (c, part.quoted)));
        }
        Ok(compile_glob(&chars))
    }

    fn expand_part(&mut self, world: &mut World, part: &WordPart) -> Exec<String> {
        match part.kind {
            PartKind::Literal => Ok(part.text.clone()),
            PartKind::Variable => self.lookup_variable(&part.text, true),
            PartKind::ParamExpansion => self.expand_param(world, &part.text),
            PartKind::CommandSubstitution => self.substitute(world, &part.text),
            PartKind::Arithmetic => self.eval_arithmetic(world, &part.text).map(|v| v.to_string()),
        }
    }

    pub(super) fn lookup_variable(&mut self, name: &str, check_nounset: bool) -> Exec<String> {
        if name.is_empty() {
            return Ok(String::new());
        }
        match name {
            "?" => return Ok(self.variable("?").to_string()),
            "#" => return Ok(self.current_frame().len().saturating_sub(1).to_string()),
            "@" | "*" => {
                let rest = self.current_frame().get(1..).unwrap_or(&[]);
                return Ok(rest.join(" "));
            }
            _ => {}
        }
        if name.chars().all(|c| c.is_ascii_digit()) {
            let idx = name.parse::<usize>().unwrap_or(usize::MAX);
            if let Some(val) = self.current_frame().get(idx) {
                return Ok(val.clone());
            }
            if check_nounset && self.opts.nounset && idx > 0 {
                self.variables.insert("?".to_string(), "1".to_string());
                return Err(Flow::Error(format!("{name}: unbound variable")));
            }
            return Ok(String::new());
        }
        if let Some(val) = self.variables.get(name) {
            return Ok(val.clone());
        }
        if check_nounset && self.opts.nounset {
            self.variables.insert("?".to_string(), "1".to_string());
            return Err(Flow::Error(format!("{name}: unbound variable")));
        }
        Ok(String::new())
    }

    fn is_set(&self, name: &str) -> Option<String> {
        match name {
            "?" => Some(self.variable("?").to_string()),
            "#" => Some(self.current_frame().len().saturating_sub(1).to_string()),
            "@" | "*" => Some(self.current_frame().get(1..).unwrap_or(&[]).join(" ")),
            _ if name.chars().all(|c| c.is_ascii_digit()) => {
                let idx = name.parse::<usize>().unwrap_or(usize::MAX);
                self.current_frame().get(idx).cloned()
            }
            _ => self.variables.get(name).cloned(),
        }
    }

    /// Evaluates `${#var}`, `${var:-def}`, `${var:=def}`, `${var:+alt}`, `${var:?err}`, `${var#pat}`, `${var%pat}`.
    pub(super) fn expand_param(&mut self, world: &mut World, expr: &str) -> Exec<String> {
        if let Some(rest) = expr.strip_prefix('#') {
            if rest == "@" || rest == "*" {
                return Ok(self.current_frame().len().saturating_sub(1).to_string());
            }
            let val = self.lookup_variable(rest, true)?;
            return Ok(val.chars().count().to_string());
        }
        let (name, rest) = split_param_name(expr);
        if rest.is_empty() {
            return self.lookup_variable(name, true);
        }
        if let Some(pat_src) = rest.strip_prefix("##") {
            let val = self.lookup_variable(name, true)?;
            let pat = self.expand_inline_glob(world, pat_src)?;
            return Ok(strip_prefix_glob(&val, &pat, true));
        }
        if let Some(pat_src) = rest.strip_prefix('#') {
            let val = self.lookup_variable(name, true)?;
            let pat = self.expand_inline_glob(world, pat_src)?;
            return Ok(strip_prefix_glob(&val, &pat, false));
        }
        if let Some(pat_src) = rest.strip_prefix("%%") {
            let val = self.lookup_variable(name, true)?;
            let pat = self.expand_inline_glob(world, pat_src)?;
            return Ok(strip_suffix_glob(&val, &pat, true));
        }
        if let Some(pat_src) = rest.strip_prefix('%') {
            let val = self.lookup_variable(name, true)?;
            let pat = self.expand_inline_glob(world, pat_src)?;
            return Ok(strip_suffix_glob(&val, &pat, false));
        }
        let (check_empty, op, arg_src) = if let Some(after_colon) = rest.strip_prefix(':') {
            let mut chars = after_colon.chars();
            let op = chars.next().unwrap_or('\0');
            (true, op, chars.as_str())
        } else {
            let mut chars = rest.chars();
            let op = chars.next().unwrap_or('\0');
            (false, op, chars.as_str())
        };
        let current = self.is_set(name);
        let present = match &current {
            Some(v) => !check_empty || !v.is_empty(),
            None => false,
        };
        match op {
            '-' => {
                if present {
                    Ok(current.unwrap_or_default())
                } else {
                    self.expand_inline_text(world, arg_src)
                }
            }
            '=' => {
                if present {
                    Ok(current.unwrap_or_default())
                } else {
                    if world.read_only_context {
                        return Err(Flow::Error("variable assignment is not allowed in read-only context".to_string()));
                    }
                    if !parser::is_identifier(name) {
                        self.variables.insert("?".to_string(), "1".to_string());
                        return Err(Flow::Error(format!("{name}: cannot assign to non-identifier parameter")));
                    }
                    let val = self.expand_inline_text(world, arg_src)?;
                    self.variables.insert(name.to_string(), val.clone());
                    Ok(val)
                }
            }
            '+' => {
                if present {
                    self.expand_inline_text(world, arg_src)
                } else {
                    Ok(String::new())
                }
            }
            '?' => {
                if present {
                    Ok(current.unwrap_or_default())
                } else {
                    let msg = self.expand_inline_text(world, arg_src)?;
                    self.variables.insert("?".to_string(), "1".to_string());
                    let detail = if msg.is_empty() { format!("{name}: parameter null or not set") } else { format!("{name}: {msg}") };
                    Err(Flow::Error(detail))
                }
            }
            _ => {
                self.variables.insert("?".to_string(), "1".to_string());
                Err(Flow::Error(format!("Bad substitution: ${{{expr}}}")))
            }
        }
    }

    fn expand_inline_text(&mut self, world: &mut World, src: &str) -> Exec<String> {
        if src.is_empty() {
            return Ok(String::new());
        }
        match lexer::tokenize(src) {
            Ok(Lexed::Tokens(tokens)) => {
                let mut out = String::new();
                let mut first = true;
                for tok in tokens {
                    if let Some(word) = tok.word {
                        if !first {
                            out.push(' ');
                        }
                        first = false;
                        out.push_str(&self.expand_word_single(world, &word)?);
                    }
                }
                Ok(out)
            }
            _ => Ok(src.to_string()),
        }
    }

    fn expand_inline_glob(&mut self, world: &mut World, src: &str) -> Exec<Vec<GlobTok>> {
        if src.is_empty() {
            return Ok(Vec::new());
        }
        match lexer::tokenize(src) {
            Ok(Lexed::Tokens(tokens)) => {
                let mut chars = Vec::new();
                for tok in tokens {
                    if let Some(word) = tok.word {
                        for part in &word.parts {
                            let val = self.expand_part(world, part)?;
                            chars.extend(val.chars().map(|c| (c, part.quoted)));
                        }
                    }
                }
                Ok(compile_glob(&chars))
            }
            _ => Ok(compile_glob(&src.chars().map(|c| (c, false)).collect::<Vec<_>>())),
        }
    }

    pub(super) fn substitute(&mut self, world: &mut World, source: &str) -> Exec<String> {
        if self.subshell_depth >= MAX_SUBSHELL_DEPTH {
            return Err(Flow::Error(format!("Too many nested command substitutions (>{MAX_SUBSHELL_DEPTH}).")));
        }
        self.check_timeout(world)?;
        let saved_cwd = world.cwd(self.session);
        let mut sub = self.subshell();
        let (needs_more, output, _) = sub.submit_core(world, source, true);
        if let Some(s) = world.session_mut(self.session) {
            s.cwd = saved_cwd;
        }
        self.check_cancel(world)?;
        if needs_more {
            return Err(Flow::Error(
                "Command substitution \"$(...)\" isn't syntactically complete (e.g. a missing 'fi'/'done') - finish the block outside the substitution instead.".to_string(),
            ));
        }
        Ok(output.trim_end_matches('\n').to_string())
    }
}

fn split_param_name(expr: &str) -> (&str, &str) {
    if let Some(first) = expr.chars().next() {
        if matches!(first, '?' | '#' | '@' | '*') {
            return (&expr[..1], &expr[1..]);
        }
        if first.is_ascii_digit() {
            let end = expr.find(|c: char| !c.is_ascii_digit()).unwrap_or(expr.len());
            return (&expr[..end], &expr[end..]);
        }
        if first.is_ascii_alphabetic() || first == '_' {
            let end = expr.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(expr.len());
            return (&expr[..end], &expr[end..]);
        }
    }
    ("", expr)
}

/// Leading unquoted `~` or `~/...` expands to the sandbox root `/`.
fn expand_tilde(word: &mut Word) {
    let single = word.parts.len() == 1;
    let Some(first) = word.parts.first_mut() else { return };
    if first.kind != PartKind::Literal || first.quoted {
        return;
    }
    if first.text == "~" && single {
        first.text = "/".to_string();
    } else if first.text.starts_with("~/") {
        first.text = format!("/{}", &first.text[2..]);
    }
}

/// Expands unquoted `{a,b}` and `{start..end}` brace expressions before variable expansion and globbing.
fn expand_braces(word: &Word) -> Vec<Word> {
    let mut out = vec![word.clone()];
    let mut idx = 0;
    while idx < out.len() {
        if let Some(expanded) = expand_first_brace(&out[idx], MAX_BRACE_RESULTS.saturating_sub(out.len().saturating_sub(1))) {
            out.splice(idx..=idx, expanded);
        } else {
            idx += 1;
        }
    }
    out
}

enum BraceAtom {
    Ch(char, bool),
    Part(WordPart),
}

fn expand_first_brace(word: &Word, cap: usize) -> Option<Vec<Word>> {
    let mut atoms = Vec::new();
    for part in &word.parts {
        if part.kind == PartKind::Literal {
            for ch in part.text.chars() {
                atoms.push(BraceAtom::Ch(ch, part.quoted));
            }
        } else {
            atoms.push(BraceAtom::Part(part.clone()));
        }
    }
    let mut open = None;
    let mut close = None;
    let mut commas = Vec::new();
    let mut i = 0;
    while i < atoms.len() {
        if matches!(atoms[i], BraceAtom::Ch('{', false)) {
            let start = i;
            let mut depth = 0usize;
            let mut found_commas = Vec::new();
            let mut j = i;
            let mut matched_close = None;
            while j < atoms.len() {
                match atoms[j] {
                    BraceAtom::Ch('{', false) => depth += 1,
                    BraceAtom::Ch('}', false) => {
                        depth -= 1;
                        if depth == 0 {
                            matched_close = Some(j);
                            break;
                        }
                    }
                    BraceAtom::Ch(',', false) if depth == 1 => found_commas.push(j),
                    _ => {}
                }
                j += 1;
            }
            if let Some(end) = matched_close {
                let inner_is_range = found_commas.is_empty() && parse_brace_range(&atoms[start + 1..end]).is_some();
                if !found_commas.is_empty() || inner_is_range {
                    open = Some(start);
                    close = Some(end);
                    commas = found_commas;
                    break;
                }
            }
        }
        i += 1;
    }
    let (open, close) = (open?, close?);
    let build_word = |slice_a: &[BraceAtom], middle: &[BraceAtom], slice_b: &[BraceAtom]| -> Word {
        let mut parts: Vec<WordPart> = Vec::new();
        let mut push_atoms = |atoms: &[BraceAtom]| {
            for atom in atoms {
                match atom {
                    BraceAtom::Ch(c, q) => match parts.last_mut() {
                        Some(last) if last.kind == PartKind::Literal && last.quoted == *q => last.text.push(*c),
                        _ => parts.push(WordPart { kind: PartKind::Literal, text: c.to_string(), quoted: *q }),
                    },
                    BraceAtom::Part(p) => parts.push(p.clone()),
                }
            }
        };
        push_atoms(slice_a);
        push_atoms(middle);
        push_atoms(slice_b);
        Word { parts }
    };
    let prefix = &atoms[..open];
    let suffix = &atoms[close + 1..];
    if !commas.is_empty() {
        let mut items = Vec::new();
        let mut seg_start = open + 1;
        for comma in commas {
            if items.len() >= cap.max(1) {
                break;
            }
            items.push(build_word(prefix, &atoms[seg_start..comma], suffix));
            seg_start = comma + 1;
        }
        if items.len() < cap.max(1) {
            items.push(build_word(prefix, &atoms[seg_start..close], suffix));
        }
        return Some(items);
    }
    let range_vals = parse_brace_range(&atoms[open + 1..close])?;
    let mut items = Vec::new();
    for val in range_vals.into_iter().take(cap.max(1)) {
        let mid: Vec<BraceAtom> = val.chars().map(|c| BraceAtom::Ch(c, false)).collect();
        items.push(build_word(prefix, &mid, suffix));
    }
    Some(items)
}

fn parse_brace_range(atoms: &[BraceAtom]) -> Option<Vec<String>> {
    let mut text = String::new();
    for a in atoms {
        match a {
            BraceAtom::Ch(c, false) => text.push(*c),
            _ => return None,
        }
    }
    let (lhs, rhs) = text.split_once("..")?;
    if rhs.contains("..") {
        return None;
    }
    if let (Ok(a), Ok(b)) = (lhs.parse::<i64>(), rhs.parse::<i64>()) {
        if a.abs_diff(b) > MAX_BRACE_RESULTS as u64 {
            return None;
        }
        let mut out = Vec::new();
        if a <= b {
            for n in a..=b {
                out.push(n.to_string());
            }
        } else {
            for n in (b..=a).rev() {
                out.push(n.to_string());
            }
        }
        return Some(out);
    }
    let lc: Vec<char> = lhs.chars().collect();
    let rc: Vec<char> = rhs.chars().collect();
    if lc.len() == 1 && rc.len() == 1 && lc[0].is_ascii_alphabetic() && rc[0].is_ascii_alphabetic() {
        let (a, b) = (lc[0] as u8, rc[0] as u8);
        let mut out = Vec::new();
        if a <= b {
            for c in a..=b {
                out.push((c as char).to_string());
            }
        } else {
            for c in (b..=a).rev() {
                out.push((c as char).to_string());
            }
        }
        return Some(out);
    }
    None
}
