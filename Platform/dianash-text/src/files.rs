//! The commands that read and write files: each resolves its paths through the call, as the C# resolved them
//! through `DianaShSandbox`, and words its refusals the same way.

use crate::{clock, Answer, Run};
use dianash_module::abi::{RESOLVE_READ, RESOLVE_WRITE};
use dianash_module::Call;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const MAX_READ_BYTES: usize = 16 * 1024 * 1024;
const MAX_XXD_BYTES: usize = 64 * 1024;

/// A path through the sandbox, or the refusal the command words as `<name>: <refusal>`.
fn resolve(call: &Call, name: &str, path: &str) -> Result<String, Answer> {
    call.resolve_flags(path, RESOLVE_READ).map_err(|refusal| Answer::fail(format!("{name}: {refusal}")))
}

/// Resolves a write destination through the sandbox with `RESOLVE_WRITE`.
fn resolve_write(call: &Call, name: &str, path: &str) -> Result<String, Answer> {
    call.resolve_flags(path, RESOLVE_WRITE).map_err(|refusal| Answer::fail(format!("{name}: {refusal}")))
}

/// `File.Exists`: there and not a directory, a dangling link counted as a file; never a path ending in a separator.
fn file_exists(path: &str) -> bool {
    if path.is_empty() || path.ends_with('/') || path.ends_with(std::path::MAIN_SEPARATOR) {
        return false;
    }
    match std::fs::metadata(path) {
        Ok(metadata) => !metadata.is_dir(),
        Err(_) => std::fs::symlink_metadata(path).is_ok_and(|link| link.file_type().is_symlink()),
    }
}

fn directory_exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_dir())
}

/// True only when `path` is a real directory and not a symlink.
fn is_real_dir(path: &str) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_dir())
}

/// Escapes ASCII/C1 control characters so interactive terminal output cannot inject escapes.
fn escape_control(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let code = c as u32;
        if code < 0x20 || code == 0x7F || (0x80..=0x9F).contains(&code) {
            out.push_str(&format!("\\x{code:02x}"));
        } else {
            out.push(c);
        }
    }
    out
}

/// Reads one `\n`-delimited line from `reader` bounded by `max_bytes`, returning `None` at EOF.
fn read_line_capped<R: BufRead>(reader: &mut R, max_bytes: usize, path: &str) -> Result<Option<(String, bool)>, String> {
    let mut buf = Vec::new();
    let n = reader.by_ref().take((max_bytes as u64).saturating_add(1)).read_until(b'\n', &mut buf).map_err(|e| format!("{path}: {e}"))?;
    if n == 0 {
        return Ok(None);
    }
    if buf.len() > max_bytes {
        return Err(format!("{path}: line exceeds {max_bytes} byte limit"));
    }
    let ended_nl = buf.last() == Some(&b'\n');
    if ended_nl {
        buf.pop();
    }
    let line = String::from_utf8(buf).map_err(|e| format!("{path}: {e}"))?;
    Ok(Some((line, ended_nl)))
}

/// `Path.GetFileName`.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', std::path::MAIN_SEPARATOR]).next().unwrap_or(path)
}

/// `Path.Combine` of two parts, the second relative.
fn combine(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        return name.to_string();
    }
    if dir.ends_with('/') || dir.ends_with(std::path::MAIN_SEPARATOR) { format!("{dir}{name}") } else { format!("{dir}{}{name}", std::path::MAIN_SEPARATOR) }
}

pub fn cat(call: &Call, args: &[String], stdin: Option<String>) -> Run {
    if args.len() < 2 {
        return Ok(match stdin {
            Some(text) => Answer::ok(text),
            None => Answer::fail("cat: usage: cat <path>..."),
        });
    }
    let mut text = String::new();
    for path in &args[1..] {
        if call.cancelled() {
            break;
        }
        let resolved = match resolve(call, "cat", path) {
            Ok(r) => r,
            Err(answer) => return Ok(answer),
        };
        if !file_exists(&resolved) {
            return Ok(Answer::fail(format!("cat: no such file: {path}")));
        }
        let file = File::open(&resolved).map_err(|e| format!("{}: {e}", resolved))?;
        let rem = MAX_READ_BYTES.saturating_sub(text.len());
        let mut reader = BufReader::new(file);
        let mut bytes = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            if call.cancelled() {
                break;
            }
            let n = reader.read(&mut buf).map_err(|e| format!("{}: {e}", resolved))?;
            if n == 0 {
                break;
            }
            if bytes.len() + n > rem {
                return Err(format!("{resolved}: exceeds {MAX_READ_BYTES} byte limit"));
            }
            bytes.extend_from_slice(&buf[..n]);
        }
        let chunk = String::from_utf8(bytes).map_err(|e| format!("{}: {e}", resolved))?;
        text.push_str(&chunk);
    }
    Ok(Answer::ok(text.trim_end_matches('\n')))
}

/// `head` and `tail`, which differ only in which end they keep.
pub fn head(call: &Call, args: &[String], stdin: Option<String>, tail: bool) -> Run {
    let name = if tail { "tail" } else { "head" };
    let mut count = 10i32;
    let mut path: Option<&str> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "-n" && i + 1 < args.len() {
            i += 1;
            match args[i].trim().parse::<i32>().ok() {
                Some(n) if n >= 0 => count = n,
                _ => return Ok(Answer::fail(format!("{name}: -n expects a non-negative integer"))),
            }
        } else {
            path = Some(&args[i]);
        }
        i += 1;
    }
    let count = count as usize;
    match (stdin, path) {
        (Some(text), _) => {
            if text.is_empty() || count == 0 {
                return Ok(Answer::ok(""));
            }
            let lines: Vec<&str> = text.split('\n').collect();
            let kept = if tail { &lines[lines.len().saturating_sub(count)..] } else { &lines[..count.min(lines.len())] };
            Ok(Answer::ok(kept.join("\n")))
        }
        (None, Some(path)) => {
            let resolved = match resolve(call, name, path) {
                Ok(r) => r,
                Err(answer) => return Ok(answer),
            };
            if !file_exists(&resolved) {
                return Ok(Answer::fail(format!("{name}: no such file: {path}")));
            }
            if count == 0 {
                return Ok(Answer::ok(""));
            }
            let file = File::open(&resolved).map_err(|e| format!("{}: {e}", resolved))?;
            let mut reader = BufReader::new(file);
            if !tail {
                let mut kept = Vec::new();
                let mut total_bytes = 0usize;
                let mut last_ended_nl = false;
                while kept.len() < count {
                    if call.cancelled() {
                        break;
                    }
                    let rem = MAX_READ_BYTES.saturating_sub(total_bytes);
                    let Some((line, ended_nl)) = read_line_capped(&mut reader, rem, &resolved)? else {
                        if last_ended_nl && kept.len() < count {
                            kept.push(String::new());
                        }
                        break;
                    };
                    total_bytes += line.len() + usize::from(ended_nl);
                    last_ended_nl = ended_nl;
                    kept.push(line);
                }
                Ok(Answer::ok(kept.join("\n")))
            } else {
                let mut ring: VecDeque<String> = VecDeque::with_capacity(count.min(1024));
                let mut ring_bytes = 0usize;
                let mut had_any = false;
                let mut last_ended_nl = false;
                while let Some((line, ended_nl)) = read_line_capped(&mut reader, MAX_READ_BYTES, &resolved)? {
                    had_any = true;
                    last_ended_nl = ended_nl;
                    if ring.len() == count {
                        if let Some(evicted) = ring.pop_front() {
                            ring_bytes = ring_bytes.saturating_sub(evicted.len() + 1);
                        }
                    }
                    ring_bytes = ring_bytes.saturating_add(line.len() + 1);
                    if ring_bytes > MAX_READ_BYTES + 1 {
                        return Err(format!("{resolved}: tail output exceeds {MAX_READ_BYTES} byte limit"));
                    }
                    ring.push_back(line);
                    if call.cancelled() {
                        break;
                    }
                }
                if !had_any {
                    return Ok(Answer::ok(""));
                }
                if last_ended_nl {
                    if ring.len() == count {
                        if let Some(evicted) = ring.pop_front() {
                            ring_bytes = ring_bytes.saturating_sub(evicted.len() + 1);
                        }
                    }
                    ring_bytes = ring_bytes.saturating_add(1);
                    if ring_bytes > MAX_READ_BYTES + 1 {
                        return Err(format!("{resolved}: tail output exceeds {MAX_READ_BYTES} byte limit"));
                    }
                    ring.push_back(String::new());
                }
                let kept: Vec<String> = ring.into_iter().collect();
                Ok(Answer::ok(kept.join("\n")))
            }
        }
        (None, None) => Ok(Answer::fail(format!("{name}: usage: {name} [-n N] [path]"))),
    }
}

/// Streams a file through a fixed-size `BufReader` to count lines, words, and bytes.
fn wc_file(call: &Call, path: &str) -> Result<(usize, usize, usize), String> {
    let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut reader = BufReader::new(file);
    let mut buf = [0u8; 8192];
    let mut carry = Vec::with_capacity(4);
    let mut total_bytes = 0usize;
    let mut newlines = 0usize;
    let mut word_count = 0usize;
    let mut in_word = false;
    loop {
        if call.cancelled() {
            break;
        }
        let n = reader.read(&mut buf).map_err(|e| format!("{path}: {e}"))?;
        if n == 0 {
            if !carry.is_empty() {
                for ch in String::from_utf8_lossy(&carry).chars() {
                    if ch.is_whitespace() {
                        in_word = false;
                    } else if !in_word {
                        word_count += 1;
                        in_word = true;
                    }
                }
            }
            break;
        }
        total_bytes += n;
        newlines += buf[..n].iter().filter(|&&b| b == b'\n').count();
        let mut slice: Vec<u8> = Vec::with_capacity(carry.len() + n);
        slice.extend_from_slice(&carry);
        slice.extend_from_slice(&buf[..n]);
        carry.clear();
        let mut pos = 0;
        while pos < slice.len() {
            match std::str::from_utf8(&slice[pos..]) {
                Ok(valid) => {
                    for ch in valid.chars() {
                        if ch.is_whitespace() {
                            in_word = false;
                        } else if !in_word {
                            word_count += 1;
                            in_word = true;
                        }
                    }
                    break;
                }
                Err(e) => {
                    let valid = std::str::from_utf8(&slice[pos..pos + e.valid_up_to()]).unwrap_or("");
                    for ch in valid.chars() {
                        if ch.is_whitespace() {
                            in_word = false;
                        } else if !in_word {
                            word_count += 1;
                            in_word = true;
                        }
                    }
                    pos += e.valid_up_to();
                    match e.error_len() {
                        Some(bad_len) => {
                            if !in_word {
                                word_count += 1;
                                in_word = true;
                            }
                            pos += bad_len;
                        }
                        None => {
                            carry.extend_from_slice(&slice[pos..]);
                            break;
                        }
                    }
                }
            }
        }
    }
    let line_count = if total_bytes == 0 { 0 } else { newlines + 1 };
    Ok((line_count, word_count, total_bytes))
}

pub fn wc(call: &Call, args: &[String], stdin: Option<String>) -> Run {
    let (mut lines, mut words, mut bytes) = (false, false, false);
    let mut path: Option<&str> = None;
    for arg in &args[1..] {
        match arg.as_str() {
            "-l" => lines = true,
            "-w" => words = true,
            "-c" => bytes = true,
            other => path = Some(other),
        }
    }
    let mut resolved = None;
    if stdin.is_none() {
        if let Some(path) = path {
            match resolve(call, "wc", path) {
                Ok(r) => resolved = Some(r),
                Err(answer) => return Ok(answer),
            }
        }
    }
    let (line_count, word_count, byte_count) = match (stdin, resolved) {
        (Some(text), _) => {
            let line_count = if text.is_empty() { 0 } else { text.split('\n').count() };
            let word_count = text.split(char::is_whitespace).filter(|w| !w.is_empty()).count();
            (line_count, word_count, text.len())
        }
        (None, Some(file)) => wc_file(call, &file)?,
        (None, None) => (0, 0, 0),
    };
    let all = !lines && !words && !bytes;
    let mut fields = Vec::new();
    if all || lines {
        fields.push(line_count.to_string());
    }
    if all || words {
        fields.push(word_count.to_string());
    }
    if all || bytes {
        fields.push(byte_count.to_string());
    }
    if let Some(path) = path {
        fields.push(path.to_string());
    }
    Ok(Answer::ok(fields.join(" ")))
}

fn entry(dir: &str, name: &str, long: bool, interactive: bool) -> String {
    let full = combine(dir, name);
    let is_dir = directory_exists(&full);
    let shown = if interactive { escape_control(name) } else { name.to_string() };
    if !long {
        return if is_dir { format!("{shown}/") } else { shown };
    }
    let metadata = std::fs::metadata(&full).ok();
    let size = if is_dir { 0 } else { metadata.as_ref().map_or(0, |m| m.len()) };
    let modified = metadata.and_then(|m| m.modified().ok()).map(clock::local).unwrap_or_else(|| "1601-01-01 00:00:00".to_string());
    format!("{} {size:>10} {modified} {shown}", if is_dir { 'd' } else { '-' })
}

/// The names in a directory, in .NET's ordinal order.
fn names(dir: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort_by(|a, b| a.cmp(b));
    names
}

pub fn ls(call: &Call, args: &[String]) -> Run {
    let (mut all, mut long) = (false, false);
    let mut path = ".";
    for arg in &args[1..] {
        match arg.as_str() {
            "-a" => all = true,
            "-l" => long = true,
            "-al" | "-la" => {
                all = true;
                long = true;
            }
            other => path = other,
        }
    }
    let resolved = match resolve(call, "ls", path) {
        Ok(r) => r,
        Err(answer) => return Ok(answer),
    };
    let interactive = call.interactive();
    if file_exists(&resolved) {
        let parent = Path::new(&resolved).parent().map(|p| p.to_string_lossy().into_owned()).filter(|p| !p.is_empty()).unwrap_or_else(|| ".".to_string());
        return Ok(Answer::ok(entry(&parent, file_name(&resolved), long, interactive)));
    }
    if !directory_exists(&resolved) {
        return Ok(Answer::fail(format!("ls: no such file or directory: {path}")));
    }
    let lines: Vec<String> = names(&resolved).iter().filter(|n| all || !n.starts_with('.')).map(|n| entry(&resolved, n, long, interactive)).collect();
    Ok(Answer::ok(lines.join("\n")))
}

enum Wild {
    Star,
    Any,
    Char(char),
}

/// Iterative two-pointer $O(P \cdot N)$ wildcard matcher: `*`, `?`, and `\` escapes, case-insensitive.
fn matches(pattern: &[char], name: &[char]) -> bool {
    let mut pat = Vec::with_capacity(pattern.len());
    let mut i = 0;
    while i < pattern.len() {
        match pattern[i] {
            '*' => {
                if !matches!(pat.last(), Some(Wild::Star)) {
                    pat.push(Wild::Star);
                }
            }
            '?' => pat.push(Wild::Any),
            '\\' if i + 1 < pattern.len() => {
                i += 1;
                pat.push(Wild::Char(pattern[i]));
            }
            c => pat.push(Wild::Char(c)),
        }
        i += 1;
    }
    let (mut pi, mut ni) = (0usize, 0usize);
    let (mut star_p, mut star_n) = (None::<usize>, 0usize);
    while ni < name.len() {
        if pi < pat.len() {
            match pat[pi] {
                Wild::Star => {
                    star_p = Some(pi);
                    star_n = ni;
                    pi += 1;
                    continue;
                }
                Wild::Any => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                Wild::Char(c) if c.to_uppercase().eq(name[ni].to_uppercase()) => {
                    pi += 1;
                    ni += 1;
                    continue;
                }
                _ => {}
            }
        }
        if let Some(sp) = star_p {
            star_n += 1;
            ni = star_n;
            pi = sp + 1;
        } else {
            return false;
        }
    }
    while pi < pat.len() && matches!(pat[pi], Wild::Star) {
        pi += 1;
    }
    pi == pat.len()
}

pub fn find(call: &Call, args: &[String]) -> Run {
    let mut path = ".";
    let mut pattern: Option<Vec<char>> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "-name" && i + 1 < args.len() {
            i += 1;
            pattern = Some(args[i].chars().collect());
        } else {
            path = &args[i];
        }
        i += 1;
    }
    let resolved = match resolve(call, "find", path) {
        Ok(r) => r,
        Err(answer) => return Ok(answer),
    };
    if !directory_exists(&resolved) && !file_exists(&resolved) {
        return Ok(Answer::fail(format!("find: no such file or directory: {path}")));
    }
    let mut results = Vec::new();
    walk(call, &resolved, path, pattern.as_deref(), &mut results);
    Ok(Answer::ok(results.join("\n")))
}

fn walk(call: &Call, resolved: &str, shown: &str, pattern: Option<&[char]>, results: &mut Vec<String>) {
    let name: Vec<char> = file_name(resolved).chars().collect();
    if pattern.is_none_or(|p| matches(p, &name)) {
        results.push(shown.to_string());
    }
    if !is_real_dir(resolved) || call.cancelled() {
        return;
    }
    for child in names(resolved) {
        let child_shown = if shown == "." { child.clone() } else { combine(shown, &child) };
        walk(call, &combine(resolved, &child), &child_shown, pattern, results);
    }
}

pub fn cp(call: &Call, args: &[String]) -> Run {
    let recursive = args.len() >= 2 && (args[1].eq_ignore_ascii_case("-r") || args[1].eq_ignore_ascii_case("-rf"));
    let start = if recursive { 2 } else { 1 };
    if args.len() < start + 2 {
        return Ok(Answer::fail("cp: usage: cp [-r] <src> <dst>"));
    }
    let src = match resolve(call, "cp", &args[start]) {
        Ok(r) => r,
        Err(answer) => return Ok(answer),
    };
    let mut dst = match resolve_write(call, "cp", &args[start + 1]) {
        Ok(r) => r,
        Err(answer) => return Ok(answer),
    };
    if directory_exists(&dst) {
        dst = combine(&dst, file_name(src.trim_end_matches(['/', '\\'])));
        dst = match resolve_write(call, "cp", &dst) {
            Ok(r) => r,
            Err(answer) => return Ok(answer),
        };
    }
    let copied = if directory_exists(&src) {
        if !recursive {
            return Ok(Answer::fail(format!("cp: '{}' is a directory (use -r to copy directories)", args[start])));
        }
        copy_directory(call, &src, &dst)
    } else if file_exists(&src) {
        copy_file(&src, &dst)
    } else {
        return Ok(Answer::fail(format!("cp: no such file or directory: {}", args[start])));
    };
    Ok(match copied {
        Ok(()) => Answer::ok(""),
        Err(words) => Answer::fail(format!("cp: {words}")),
    })
}

/// `File.Copy(src, dst, overwrite: true)`, which refuses a file onto itself as being in use rather than truncating it.
fn copy_file(src: &str, dst: &str) -> Result<(), String> {
    let same = std::fs::canonicalize(src).ok().zip(std::fs::canonicalize(dst).ok()).is_some_and(|(a, b)| a == b);
    if same {
        return Err(format!("The process cannot access the file '{dst}' because it is being used by another process."));
    }
    std::fs::copy(src, dst).map(|_| ()).map_err(|e| format!("{}: {}", dst, e))
}

fn copy_directory(call: &Call, src: &str, dst: &str) -> Result<(), String> {
    if call.cancelled() {
        return Ok(());
    }
    std::fs::create_dir_all(dst).map_err(|e| format!("{}: {}", dst, e))?;
    let canon_dst = std::fs::canonicalize(dst).ok();
    for name in names(src) {
        if call.cancelled() {
            return Ok(());
        }
        let (from, to) = (combine(src, &name), combine(dst, &name));
        let Ok(meta) = std::fs::symlink_metadata(&from) else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.file_type().is_dir() {
            if canon_dst.is_some() && std::fs::canonicalize(&from).ok() == canon_dst {
                continue;
            }
            copy_directory(call, &from, &to)?;
        } else {
            copy_file(&from, &to)?;
        }
    }
    Ok(())
}

/// `mv` and `rm`, parked while a published root holds its own install (`man rm`).
pub fn suspended(name: &str) -> Answer {
    Answer::fail(format!(
        "{name}: suspended - a published build's own binaries live inside this root now (/lib/EmuSen), and nothing here distinguishes them from your data. See 'man {name}' and 'man hier'."
    ))
}

pub fn touch(call: &Call, args: &[String]) -> Run {
    if args.len() < 2 {
        return Ok(Answer::fail("touch: usage: touch <path>"));
    }
    let resolved = match resolve_write(call, "touch", &args[1]) {
        Ok(r) => r,
        Err(answer) => return Ok(answer),
    };
    if directory_exists(&resolved) {
        return Ok(Answer::fail(format!("touch: '{}' is a directory", args[1])));
    }
    let touched = if file_exists(&resolved) {
        std::fs::OpenOptions::new().write(true).open(&resolved).and_then(|f| f.set_modified(std::time::SystemTime::now()))
    } else {
        std::fs::write(&resolved, [])
    };
    Ok(match touched {
        Ok(()) => Answer::ok(""),
        Err(e) => Answer::fail(format!("touch: {}: {}", resolved, e)),
    })
}

/// Parses a non-negative integer in decimal or `0x`-prefixed hexadecimal.
fn parse_size_arg(text: &str) -> Option<u64> {
    let s = text.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
}

pub fn xxd(call: &Call, args: &[String], stdin: Option<String>) -> Run {
    let mut offset = 0u64;
    let mut limit: Option<usize> = None;
    let mut path: Option<&str> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "-s" && i + 1 < args.len() {
            i += 1;
            let Some(v) = parse_size_arg(&args[i]) else {
                return Ok(Answer::fail("xxd: -s expects a non-negative offset"));
            };
            offset = v;
        } else if args[i] == "-n" && i + 1 < args.len() {
            i += 1;
            let Some(v) = parse_size_arg(&args[i]).and_then(|n| usize::try_from(n).ok()) else {
                return Ok(Answer::fail("xxd: -n expects a non-negative length"));
            };
            if v > MAX_XXD_BYTES {
                return Ok(Answer::fail(format!("xxd: -n exceeds maximum of {MAX_XXD_BYTES} bytes (64 KiB) per call")));
            }
            limit = Some(v);
        } else {
            path = Some(&args[i]);
        }
        i += 1;
    }
    let cap = limit.unwrap_or(MAX_XXD_BYTES);
    let (data, truncated) = match stdin {
        Some(text) => {
            let bytes = text.into_bytes();
            let start = usize::try_from(offset).unwrap_or(bytes.len()).min(bytes.len());
            let slice = &bytes[start..];
            let more = limit.is_none() && slice.len() > cap;
            (slice[..slice.len().min(cap)].to_vec(), more)
        }
        None => {
            let Some(path) = path else {
                return Ok(Answer::fail("xxd: usage: xxd <path>"));
            };
            let resolved = match resolve(call, "xxd", path) {
                Ok(r) => r,
                Err(answer) => return Ok(answer),
            };
            if !file_exists(&resolved) {
                return Ok(Answer::fail(format!("xxd: no such file: {path}")));
            }
            let mut file = File::open(&resolved).map_err(|e| format!("{}: {}", resolved, e))?;
            if offset > 0 {
                file.seek(SeekFrom::Start(offset)).map_err(|e| format!("{}: {}", resolved, e))?;
            }
            let mut buf = Vec::new();
            file.take((cap as u64).saturating_add(1)).read_to_end(&mut buf).map_err(|e| format!("{}: {}", resolved, e))?;
            let more = limit.is_none() && buf.len() > cap;
            if buf.len() > cap {
                buf.truncate(cap);
            }
            (buf, more)
        }
    };
    if data.is_empty() {
        return Ok(Answer::ok(""));
    }
    let mut out = String::new();
    for (row, chunk) in data.chunks(16).enumerate() {
        if call.cancelled() {
            break;
        }
        out.push_str(&format!("  {:06X}: ", offset.saturating_add((row * 16) as u64)));
        let mut ascii = String::new();
        for col in 0..16 {
            match chunk.get(col) {
                Some(b) => {
                    out.push_str(&format!("{b:02X} "));
                    ascii.push(if (0x20..0x7F).contains(b) { *b as char } else { '.' });
                }
                None => out.push_str("   "),
            }
        }
        out.push(' ');
        out.push_str(&ascii);
        out.push('\n');
    }
    if truncated {
        out.push_str(&format!("(truncated at {MAX_XXD_BYTES} bytes; use -s <offset> -n <len>)"));
    }
    Ok(Answer::ok(out.trim_end_matches(char::is_whitespace)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_wildcard_matches_escapes_case_and_avoids_backtracking_hang() {
        let pat: Vec<char> = "*a*a*a*a*a*a*a*a*a*a*a*a*b".chars().collect();
        let name: Vec<char> = "a".repeat(80).chars().collect();
        assert!(!matches(&pat, &name));
        let yes: Vec<char> = format!("{}b", "A".repeat(40)).chars().collect();
        assert!(matches(&pat, &yes));
        assert!(matches(&['\\', '*', 'x'], &['*', 'X']));
        assert!(!matches(&['\\', '*', 'x'], &['a', 'x']));
        assert!(matches(&['a', '?', 'c'], &['A', 'b', 'C']));
    }

    #[test]
    fn escape_control_neutralizes_ansi_and_c1_bytes() {
        assert_eq!(escape_control("ok\x1b]52;c;abc\x07\x7f\u{9b}31m"), "ok\\x1b]52;c;abc\\x07\\x7f\\x9b31m");
        assert_eq!(escape_control("plain_file-1.txt"), "plain_file-1.txt");
    }
}
