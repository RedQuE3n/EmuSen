//! Linear-time glob compilation, matching, pattern stripping, and sandbox pathname expansion.

use super::MAX_GLOB_MATCHES;
use crate::abi::RESOLVE_READ;
use crate::shell::World;
use std::path::{Path, PathBuf};

/// Linear-time glob token sequence (`*`, `?`, `[...]`, literals).
#[derive(Clone, Debug)]
pub(super) enum GlobTok {
    Lit(char),
    AnyChar,
    AnySeq,
    Class { negated: bool, ranges: Vec<(char, char)> },
}

pub(super) fn compile_glob(chars: &[(char, bool)]) -> Vec<GlobTok> {
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (c, quoted) = chars[i];
        if quoted {
            toks.push(GlobTok::Lit(c));
            i += 1;
            continue;
        }
        match c {
            '*' => {
                if !matches!(toks.last(), Some(GlobTok::AnySeq)) {
                    toks.push(GlobTok::AnySeq);
                }
                i += 1;
            }
            '?' => {
                toks.push(GlobTok::AnyChar);
                i += 1;
            }
            '[' => {
                if let Some((tok, next)) = parse_char_class(chars, i) {
                    toks.push(tok);
                    i = next;
                } else {
                    toks.push(GlobTok::Lit('['));
                    i += 1;
                }
            }
            _ => {
                toks.push(GlobTok::Lit(c));
                i += 1;
            }
        }
    }
    toks
}

fn parse_char_class(chars: &[(char, bool)], start: usize) -> Option<(GlobTok, usize)> {
    let mut i = start + 1;
    if i >= chars.len() {
        return None;
    }
    let negated = !chars[i].1 && matches!(chars[i].0, '!' | '^');
    if negated {
        i += 1;
    }
    let mut ranges = Vec::new();
    let body_start = i;
    while i < chars.len() {
        if i > body_start && !chars[i].1 && chars[i].0 == ']' {
            return Some((GlobTok::Class { negated, ranges }, i + 1));
        }
        let lo = chars[i].0;
        if i + 2 < chars.len() && !chars[i + 1].1 && chars[i + 1].0 == '-' && !(chars[i + 2].0 == ']' && !chars[i + 2].1) {
            let hi = chars[i + 2].0;
            ranges.push((lo, hi));
            i += 3;
        } else {
            ranges.push((lo, lo));
            i += 1;
        }
    }
    None
}

fn matches_single(tok: &GlobTok, ch: char) -> bool {
    match tok {
        GlobTok::Lit(c) => *c == ch,
        GlobTok::AnyChar => true,
        GlobTok::Class { negated, ranges } => {
            let hit = ranges.iter().any(|(lo, hi)| ch >= *lo && ch <= *hi);
            if *negated { !hit } else { hit }
        }
        GlobTok::AnySeq => false,
    }
}

/// Iterative two-pointer $O(P \cdot N)$ glob matcher (zero exponential backtracking).
pub(super) fn glob_match(pattern: &[GlobTok], text: &str) -> bool {
    let s: Vec<char> = text.chars().collect();
    let (mut pi, mut si) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_si = 0usize;
    while si < s.len() {
        if pi < pattern.len() && matches!(pattern[pi], GlobTok::AnySeq) {
            star_pi = Some(pi);
            star_si = si;
            pi += 1;
        } else if pi < pattern.len() && matches_single(&pattern[pi], s[si]) {
            pi += 1;
            si += 1;
        } else if let Some(sp) = star_pi {
            star_si += 1;
            si = star_si;
            pi = sp + 1;
        } else {
            return false;
        }
    }
    while pi < pattern.len() && matches!(pattern[pi], GlobTok::AnySeq) {
        pi += 1;
    }
    pi == pattern.len()
}

pub(super) fn strip_prefix_glob(value: &str, pat: &[GlobTok], longest: bool) -> String {
    let boundaries: Vec<usize> = value.char_indices().map(|(i, _)| i).chain(std::iter::once(value.len())).collect();
    if longest {
        for &b in boundaries.iter().rev() {
            if glob_match(pat, &value[..b]) {
                return value[b..].to_string();
            }
        }
    } else {
        for &b in &boundaries {
            if glob_match(pat, &value[..b]) {
                return value[b..].to_string();
            }
        }
    }
    value.to_string()
}

pub(super) fn strip_suffix_glob(value: &str, pat: &[GlobTok], longest: bool) -> String {
    let boundaries: Vec<usize> = value.char_indices().map(|(i, _)| i).chain(std::iter::once(value.len())).collect();
    if longest {
        for &b in &boundaries {
            if glob_match(pat, &value[b..]) {
                return value[..b].to_string();
            }
        }
    } else {
        for &b in boundaries.iter().rev() {
            if glob_match(pat, &value[b..]) {
                return value[..b].to_string();
            }
        }
    }
    value.to_string()
}

pub(super) fn has_unquoted_glob(chars: &[(char, bool)]) -> bool {
    for (i, &(c, quoted)) in chars.iter().enumerate() {
        if quoted {
            continue;
        }
        if matches!(c, '*' | '?') {
            return true;
        }
        if c == '[' && parse_char_class(chars, i).is_some() {
            return true;
        }
    }
    false
}

/// Safe sandbox pathname expansion against `cwd`, enforcing sandbox containment and `MAX_GLOB_MATCHES`.
pub(super) fn expand_glob(world: &World, cwd: &Path, chars: &[(char, bool)]) -> Vec<String> {
    let rooted = chars.first().is_some_and(|&(c, _)| c == '/');
    let trailing_slash = chars.len() > 1 && chars.last().is_some_and(|&(c, _)| c == '/');
    let mut segments: Vec<Vec<(char, bool)>> = Vec::new();
    let mut cur = Vec::new();
    for &(c, q) in chars {
        if c == '/' {
            if !cur.is_empty() {
                segments.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push((c, q));
        }
    }
    if !cur.is_empty() {
        segments.push(cur);
    }
    if segments.is_empty() {
        return Vec::new();
    }
    let start_dir = if rooted { PathBuf::from(world.sandbox.root()) } else { cwd.to_path_buf() };
    let mut frontier: Vec<(PathBuf, String)> = vec![(start_dir, if rooted { "/".to_string() } else { String::new() })];
    for (seg_idx, seg) in segments.iter().enumerate() {
        let is_last = seg_idx + 1 == segments.len();
        let mut next = Vec::new();
        if has_unquoted_glob(seg) {
            let compiled = compile_glob(seg);
            let match_dot = seg.first().is_some_and(|&(c, _)| c == '.');
            for (dir_path, disp_prefix) in frontier {
                let Ok(entries) = std::fs::read_dir(&dir_path) else { continue };
                let mut names: Vec<String> = entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                names.sort();
                for name in names {
                    if name.starts_with('.') && !match_dot {
                        continue;
                    }
                    if !glob_match(&compiled, &name) {
                        continue;
                    }
                    let child_disp = join_display(&disp_prefix, &name);
                    let (inside, resolved) = world.sandbox.resolve_from(&child_disp, cwd, RESOLVE_READ);
                    if !inside {
                        continue;
                    }
                    let resolved_path = PathBuf::from(resolved);
                    if (!is_last || trailing_slash) && !resolved_path.is_dir() {
                        continue;
                    }
                    next.push((resolved_path, child_disp));
                    if next.len() >= MAX_GLOB_MATCHES {
                        break;
                    }
                }
                if next.len() >= MAX_GLOB_MATCHES {
                    break;
                }
            }
        } else {
            let literal: String = seg.iter().map(|(c, _)| *c).collect();
            for (_dir_path, disp_prefix) in frontier {
                let child_disp = join_display(&disp_prefix, &literal);
                let (inside, resolved) = world.sandbox.resolve_from(&child_disp, cwd, RESOLVE_READ);
                if !inside {
                    continue;
                }
                let resolved_path = PathBuf::from(resolved);
                if is_last && !trailing_slash {
                    if !resolved_path.exists() {
                        continue;
                    }
                } else if !resolved_path.is_dir() {
                    continue;
                }
                next.push((resolved_path, child_disp));
                if next.len() >= MAX_GLOB_MATCHES {
                    break;
                }
            }
        }
        frontier = next;
        if frontier.is_empty() {
            return Vec::new();
        }
    }
    let mut results: Vec<String> = frontier
        .into_iter()
        .map(|(_, mut disp)| {
            if trailing_slash && !disp.ends_with('/') {
                disp.push('/');
            }
            disp
        })
        .collect();
    results.sort();
    results
}

fn join_display(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else if prefix == "/" {
        format!("/{name}")
    } else {
        format!("{prefix}/{name}")
    }
}
