//! Interactive line editor with history, Ctrl-R search, Ctrl-A/E/W/U/K/L, multi-line wrap math, and Tab completion.

use crate::terminal::{self, Raw};
use emusen_dianash::complete::Completion;
use emusen_dianash::shell::{Config, Shell};
use std::io::{self, BufRead, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Enter,
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Up,
    Down,
    Tab,
    CtrlA,
    CtrlE,
    CtrlW,
    CtrlU,
    CtrlK,
    CtrlL,
    CtrlR,
    CtrlG,
    Escape,
    Interrupt,
    EndOfInput,
    Char(char),
    Other,
}

/// Reads one line, or `None` on EOF. Falls back to plain stdin reading when not attached to a terminal.
pub fn read_line(prompt_width: usize, history: &[String]) -> Option<String> {
    read_line_with_completer(prompt_width, history, default_complete)
}

/// Reads one line using a custom completion callback `(line, cursor_byte) -> Completion`.
#[allow(dead_code)]
pub fn read_line_with_completer<F>(prompt_width: usize, history: &[String], completer: F) -> Option<String>
where
    F: FnMut(&str, usize) -> Completion,
{
    if !terminal::is_terminal() {
        let mut line = String::new();
        return match io::stdin().lock().read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(line.trim_end_matches(['\n', '\r']).to_string()),
        };
    }
    let Some(_raw) = Raw::enter() else {
        let mut line = String::new();
        return io::stdin().lock().read_line(&mut line).ok().filter(|n| *n > 0).map(|_| line.trim_end_matches(['\n', '\r']).to_string());
    };
    let cols = terminal::size().map(|(c, _)| c.max(1)).unwrap_or(80);
    Editor::new(prompt_width, cols).run(history, completer)
}

fn default_complete(line: &str, cursor: usize) -> Completion {
    let mut shell = Shell::new(Config { sessions: false, interactive: true, ..Config::default() });
    let _ = shell.add_module(&dianash_text::MODULE);
    let _ = shell.add_module(&emusen_dev_module::MODULE);
    let _ = shell.add_module(&emusen_testing_module::MODULE);
    shell.complete(0, line, cursor).unwrap_or(Completion { start: cursor, end: cursor, candidates: Vec::new() })
}

/// Pure editing buffer state shared by the interactive terminal loop and unit tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct EditState {
    buffer: Vec<char>,
    cursor: usize,
}

impl EditState {
    fn text(&self) -> String {
        self.buffer.iter().collect()
    }

    fn set(&mut self, text: &str) {
        self.buffer = text.chars().collect();
        self.cursor = self.buffer.len();
    }

    fn cursor_byte(&self) -> usize {
        self.buffer[..self.cursor].iter().map(|c| c.len_utf8()).sum()
    }

    fn insert(&mut self, ch: char) {
        self.buffer.insert(self.cursor, ch);
        self.cursor += 1;
    }

    fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.buffer.remove(self.cursor - 1);
        self.cursor -= 1;
        true
    }

    fn delete(&mut self) -> bool {
        if self.cursor >= self.buffer.len() {
            return false;
        }
        self.buffer.remove(self.cursor);
        true
    }

    fn move_home(&mut self) {
        self.cursor = 0;
    }

    fn move_end(&mut self) {
        self.cursor = self.buffer.len();
    }

    fn kill_prev_word(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let mut pos = self.cursor;
        while pos > 0 && self.buffer[pos - 1].is_whitespace() {
            pos -= 1;
        }
        while pos > 0 && !self.buffer[pos - 1].is_whitespace() {
            pos -= 1;
        }
        self.buffer.drain(pos..self.cursor);
        self.cursor = pos;
        true
    }

    fn kill_to_start(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.buffer.drain(..self.cursor);
        self.cursor = 0;
        true
    }

    fn kill_to_end(&mut self) -> bool {
        if self.cursor >= self.buffer.len() {
            return false;
        }
        self.buffer.truncate(self.cursor);
        true
    }

    /// Applies completion results, returning candidate list when the caller should display choices.
    fn apply_completion(&mut self, completion: &Completion) -> Option<Vec<String>> {
        if completion.candidates.is_empty() {
            return None;
        }
        let line = self.text();
        let start_char = byte_to_char_idx(&line, completion.start);
        let end_char = byte_to_char_idx(&line, completion.end);
        if completion.candidates.len() == 1 {
            let mut replacement = completion.candidates[0].clone();
            if !replacement.ends_with('/') {
                replacement.push(' ');
            }
            let rep_chars: Vec<char> = replacement.chars().collect();
            let rep_len = rep_chars.len();
            self.buffer.splice(start_char..end_char, rep_chars);
            self.cursor = start_char + rep_len;
            return None;
        }
        let lcp = longest_common_prefix(&completion.candidates);
        let existing: String = self.buffer[start_char..end_char].iter().collect();
        if lcp.len() > existing.len() {
            let rep_chars: Vec<char> = lcp.chars().collect();
            let rep_len = rep_chars.len();
            self.buffer.splice(start_char..end_char, rep_chars);
            self.cursor = start_char + rep_len;
            return None;
        }
        Some(completion.candidates.clone())
    }
}

/// Computes `(row, col)` (both 0-based) for `char_pos` given `prompt_width` and `cols`.
fn cursor_row_col(prompt_width: usize, cols: usize, char_pos: usize) -> (usize, usize) {
    let cols = cols.max(1);
    let offset = prompt_width + char_pos;
    (offset / cols, offset % cols)
}

fn byte_to_char_idx(text: &str, byte_offset: usize) -> usize {
    let clamped = byte_offset.min(text.len());
    text.char_indices().take_while(|(b, _)| *b < clamped).count()
}

fn longest_common_prefix(items: &[String]) -> String {
    let Some(first) = items.first() else { return String::new() };
    let mut prefix: Vec<char> = first.chars().collect();
    for item in &items[1..] {
        let common = prefix.iter().zip(item.chars()).take_while(|(a, b)| **a == *b).count();
        prefix.truncate(common);
        if prefix.is_empty() {
            break;
        }
    }
    prefix.into_iter().collect()
}

/// Finds the newest history entry at or before `from_idx` containing `query`.
fn reverse_search(history: &[String], query: &str, from_idx: usize) -> Option<usize> {
    if history.is_empty() {
        return None;
    }
    let start = from_idx.min(history.len() - 1);
    for i in (0..=start).rev() {
        if history[i].contains(query) {
            return Some(i);
        }
    }
    None
}

struct Editor {
    start: usize,
    cols: usize,
    state: EditState,
    cursor_row: usize,
}

impl Editor {
    fn new(start: usize, cols: usize) -> Self {
        let (cursor_row, _) = cursor_row_col(start, cols, 0);
        Editor { start, cols: cols.max(1), state: EditState::default(), cursor_row }
    }

    fn refresh_cols(&mut self) {
        if let Some((c, _)) = terminal::size() {
            self.cols = c.max(1);
        }
    }

    fn run<F>(mut self, history: &[String], mut completer: F) -> Option<String>
    where
        F: FnMut(&str, usize) -> Completion,
    {
        let mut index: Option<usize> = None;
        let mut pending = String::new();
        loop {
            match read_key()? {
                Key::Enter => {
                    self.move_to_end_row();
                    print!("\r\n");
                    flush();
                    return Some(self.state.text());
                }
                Key::Backspace => {
                    if self.state.backspace() {
                        self.redraw();
                    }
                }
                Key::Delete => {
                    if self.state.delete() {
                        self.redraw();
                    }
                }
                Key::Left if self.state.cursor > 0 => {
                    self.state.cursor -= 1;
                    self.place();
                }
                Key::Right if self.state.cursor < self.state.buffer.len() => {
                    self.state.cursor += 1;
                    self.place();
                }
                Key::Home | Key::CtrlA => {
                    self.state.move_home();
                    self.place();
                }
                Key::End | Key::CtrlE => {
                    self.state.move_end();
                    self.place();
                }
                Key::CtrlW => {
                    if self.state.kill_prev_word() {
                        self.redraw();
                    }
                }
                Key::CtrlU => {
                    if self.state.kill_to_start() {
                        self.redraw();
                    }
                }
                Key::CtrlK => {
                    if self.state.kill_to_end() {
                        self.redraw();
                    }
                }
                Key::CtrlL => {
                    print!("\x1b[H\x1b[2J{}", prompt_prefix(self.start));
                    self.refresh_cols();
                    self.cursor_row = cursor_row_col(self.start, self.cols, 0).0;
                    self.redraw();
                }
                Key::CtrlR => {
                    if let Some(submit_line) = self.reverse_search_mode(history) {
                        return submit_line;
                    }
                }
                Key::Tab => {
                    let line = self.state.text();
                    let cursor_byte = self.state.cursor_byte();
                    let comp = completer(&line, cursor_byte);
                    if let Some(choices) = self.state.apply_completion(&comp) {
                        let safe: Vec<String> = choices.iter().map(|c| sanitize_display(c)).collect();
                        self.move_to_end_row();
                        print!("\r\n{}\r\n{}", safe.join("  "), prompt_prefix(self.start));
                        self.refresh_cols();
                        self.cursor_row = cursor_row_col(self.start, self.cols, 0).0;
                        self.redraw();
                    } else {
                        self.redraw();
                    }
                }
                Key::Up if !history.is_empty() => {
                    match index {
                        None => {
                            pending = self.state.text();
                            index = Some(history.len() - 1);
                        }
                        Some(i) if i > 0 => index = Some(i - 1),
                        _ => {}
                    }
                    self.set(&history[index.unwrap_or(0)]);
                }
                Key::Down => match index {
                    None => {}
                    Some(i) if i + 1 < history.len() => {
                        index = Some(i + 1);
                        self.set(&history[i + 1]);
                    }
                    Some(_) => {
                        index = None;
                        let restored = pending.clone();
                        self.set(&restored);
                    }
                },
                Key::Escape => {
                    index = None;
                    self.set("");
                }
                Key::Interrupt => {
                    self.move_to_end_row();
                    print!("^C\r\n");
                    flush();
                    return Some(String::new());
                }
                Key::EndOfInput => {
                    if self.state.buffer.is_empty() {
                        print!("\r\n");
                        flush();
                        return None;
                    }
                    if self.state.delete() {
                        self.redraw();
                    }
                }
                Key::Char(c) => {
                    self.state.insert(c);
                    self.redraw();
                }
                _ => {}
            }
        }
    }

    /// Runs interactive `Ctrl-R` reverse history search; returns `Some(res)` if Enter/Ctrl-C/EOF ended the line.
    fn reverse_search_mode(&mut self, history: &[String]) -> Option<Option<String>> {
        let saved = self.state.clone();
        let mut query = String::new();
        let mut matched: Option<usize> = history.len().checked_sub(1);
        self.render_search(&query, matched.and_then(|i| history.get(i)).map(String::as_str));
        loop {
            let Some(key) = read_key() else { return Some(None) };
            match key {
                Key::Enter => {
                    if let Some(idx) = matched {
                        self.state.set(&history[idx]);
                    }
                    self.redraw();
                    self.move_to_end_row();
                    print!("\r\n");
                    flush();
                    return Some(Some(self.state.text()));
                }
                Key::Interrupt => {
                    self.state.set("");
                    print!("^C\r\n");
                    flush();
                    return Some(Some(String::new()));
                }
                Key::Escape | Key::CtrlG => {
                    self.state = saved;
                    self.redraw();
                    return None;
                }
                Key::CtrlR => {
                    if let Some(prev) = matched.and_then(|i| i.checked_sub(1)) {
                        if let Some(next) = reverse_search(history, &query, prev) {
                            matched = Some(next);
                        }
                    } else if !history.is_empty() {
                        matched = reverse_search(history, &query, history.len() - 1);
                    }
                    self.render_search(&query, matched.and_then(|i| history.get(i)).map(String::as_str));
                }
                Key::Backspace => {
                    query.pop();
                    matched = if history.is_empty() { None } else { reverse_search(history, &query, history.len() - 1) };
                    self.render_search(&query, matched.and_then(|i| history.get(i)).map(String::as_str));
                }
                Key::Char(c) => {
                    query.push(c);
                    let from = matched.unwrap_or_else(|| history.len().saturating_sub(1));
                    matched = reverse_search(history, &query, from);
                    self.render_search(&query, matched.and_then(|i| history.get(i)).map(String::as_str));
                }
                Key::Left | Key::Right | Key::Home | Key::End | Key::CtrlA | Key::CtrlE | Key::Tab => {
                    if let Some(idx) = matched {
                        self.state.set(&history[idx]);
                    }
                    self.redraw();
                    return None;
                }
                _ => {}
            }
        }
    }

    fn render_search(&mut self, query: &str, candidate: Option<&str>) {
        self.refresh_cols();
        self.move_to_origin();
        let (start_row, start_col) = cursor_row_col(self.start, self.cols, 0);
        if start_row > 0 {
            print!("\x1b[{}B", start_row);
        }
        let shown = sanitize_display(candidate.unwrap_or(""));
        let safe_query = sanitize_display(query);
        let label = if candidate.is_some() || query.is_empty() { "reverse-i-search" } else { "failed reverse-i-search" };
        let rendered = format!("({label})`{safe_query}': {shown}");
        let rendered_len = rendered.chars().count();
        print!("\r\x1b[{}G\x1b[J{rendered}", start_col + 1);
        let total = self.start + rendered_len;
        if total > 0 && total % self.cols == 0 && rendered_len > 0 {
            print!(" \x08");
        }
        let (end_row, _) = cursor_row_col(self.start, self.cols, rendered_len);
        self.cursor_row = end_row;
        flush();
    }

    fn move_to_origin(&mut self) {
        if self.cursor_row > 0 {
            print!("\x1b[{}A", self.cursor_row);
            self.cursor_row = 0;
        }
    }

    fn move_to_end_row(&mut self) {
        let (end_row, _) = cursor_row_col(self.start, self.cols, self.state.buffer.len());
        if end_row > self.cursor_row {
            print!("\x1b[{}B", end_row - self.cursor_row);
            self.cursor_row = end_row;
        }
    }

    fn place(&mut self) {
        self.refresh_cols();
        let (target_row, target_col) = cursor_row_col(self.start, self.cols, self.state.cursor);
        if target_row > self.cursor_row {
            print!("\x1b[{}B", target_row - self.cursor_row);
        } else if target_row < self.cursor_row {
            print!("\x1b[{}A", self.cursor_row - target_row);
        }
        print!("\r\x1b[{}G", target_col + 1);
        self.cursor_row = target_row;
        flush();
    }

    fn redraw(&mut self) {
        self.refresh_cols();
        self.move_to_origin();
        let (start_row, start_col) = cursor_row_col(self.start, self.cols, 0);
        if start_row > 0 {
            print!("\x1b[{}B", start_row);
        }
        let text = self.state.text();
        print!("\r\x1b[{}G\x1b[J{text}", start_col + 1);
        let total = self.start + self.state.buffer.len();
        if total > 0 && total % self.cols == 0 && !self.state.buffer.is_empty() {
            print!(" \x08");
        }
        let (end_row, _) = cursor_row_col(self.start, self.cols, self.state.buffer.len());
        self.cursor_row = end_row;
        self.place();
    }

    fn set(&mut self, text: &str) {
        self.state.set(text);
        self.redraw();
    }
}

fn flush() {
    let _ = io::stdout().flush();
}

/// Escapes ASCII/C1 control bytes before printing untrusted filenames or history to a terminal.
fn sanitize_display(text: &str) -> String {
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

/// Re-emits a prompt prefix matching `start` width after clearing the screen or printing completion choices.
fn prompt_prefix(start: usize) -> String {
    match start {
        11 => "DianaSh #: ".to_string(),
        4 => "  > ".to_string(),
        2 => "> ".to_string(),
        _ => " ".repeat(start),
    }
}

/// Reads one key from terminal bytes: UTF-8 text, control bytes, and CSI/SS3 sequences.
fn read_key() -> Option<Key> {
    let byte = terminal::read_byte()?;
    Some(match byte {
        b'\r' | b'\n' => Key::Enter,
        0x7F | 0x08 => Key::Backspace,
        0x01 => Key::CtrlA,
        0x02 => Key::Left,
        0x03 => Key::Interrupt,
        0x04 => Key::EndOfInput,
        0x05 => Key::CtrlE,
        0x06 => Key::Right,
        0x07 => Key::CtrlG,
        0x09 => Key::Tab,
        0x0B => Key::CtrlK,
        0x0C => Key::CtrlL,
        0x12 => Key::CtrlR,
        0x15 => Key::CtrlU,
        0x17 => Key::CtrlW,
        0x1B => {
            if !terminal::byte_waiting(50) {
                return Some(Key::Escape);
            }
            match terminal::read_byte()? {
                b'[' => csi(),
                b'O' => match terminal::read_byte()? {
                    b'H' => Key::Home,
                    b'F' => Key::End,
                    _ => Key::Other,
                },
                _ => Key::Other,
            }
        }
        b if b < 0x20 => Key::Other,
        b if b < 0x80 => Key::Char(b as char),
        lead => {
            let extra = if lead >= 0xF0 { 3 } else if lead >= 0xE0 { 2 } else { 1 };
            let mut bytes = vec![lead];
            for _ in 0..extra {
                bytes.push(terminal::read_byte()?);
            }
            match std::str::from_utf8(&bytes).ok().and_then(|s| s.chars().next()) {
                Some(c) if !c.is_control() => Key::Char(c),
                _ => Key::Other,
            }
        }
    })
}

fn csi() -> Key {
    let mut parameters = String::new();
    loop {
        let Some(b) = terminal::read_byte() else { return Key::Other };
        if (0x40..=0x7E).contains(&b) {
            return match (b, parameters.as_str()) {
                (b'A', _) => Key::Up,
                (b'B', _) => Key::Down,
                (b'C', _) => Key::Right,
                (b'D', _) => Key::Left,
                (b'H', _) => Key::Home,
                (b'F', _) => Key::End,
                (b'~', "1" | "7") => Key::Home,
                (b'~', "4" | "8") => Key::End,
                (b'~', "3") => Key::Delete,
                _ => Key::Other,
            };
        }
        parameters.push(b as char);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_navigation_and_kill_bindings_operate_on_buffer() {
        let mut st = EditState::default();
        st.set("echo hello world");
        st.move_home();
        assert_eq!(st.cursor, 0);
        st.move_end();
        assert_eq!(st.cursor, 16);
        assert!(st.kill_prev_word());
        assert_eq!(st.text(), "echo hello ");
        st.cursor = 5;
        assert!(st.kill_to_end());
        assert_eq!(st.text(), "echo ");
        st.set("prefix middle");
        st.cursor = 7;
        assert!(st.kill_to_start());
        assert_eq!(st.text(), "middle");
        assert_eq!(st.cursor, 0);
    }

    #[test]
    fn reverse_search_finds_and_cycles_history() {
        let history = vec![
            "echo first".to_string(),
            "bp add 8000".to_string(),
            "echo second".to_string(),
            "mem wram 0 16".to_string(),
        ];
        assert_eq!(reverse_search(&history, "echo", 3), Some(2));
        assert_eq!(reverse_search(&history, "echo", 1), Some(0));
        assert_eq!(reverse_search(&history, "bp", 3), Some(1));
        assert_eq!(reverse_search(&history, "nope", 3), None);
    }

    #[test]
    fn multiline_wrap_math_computes_rows_and_cols() {
        assert_eq!(cursor_row_col(10, 80, 0), (0, 10));
        assert_eq!(cursor_row_col(10, 80, 70), (1, 0));
        assert_eq!(cursor_row_col(10, 80, 155), (2, 5));
        assert_eq!(cursor_row_col(12, 20, 28), (2, 0));
    }

    #[test]
    fn tab_completion_inserts_unique_extends_lcp_and_lists_ambiguities() {
        let mut st = EditState::default();
        st.set("ec");
        let unique = Completion { start: 0, end: 2, candidates: vec!["echo".to_string()] };
        assert!(st.apply_completion(&unique).is_none());
        assert_eq!(st.text(), "echo ");

        st.set("s");
        let ambig = Completion { start: 0, end: 1, candidates: vec!["stack".to_string(), "state".to_string()] };
        assert!(st.apply_completion(&ambig).is_none());
        assert_eq!(st.text(), "sta");

        let still_ambig = Completion { start: 0, end: 3, candidates: vec!["stack".to_string(), "state".to_string()] };
        let shown = st.apply_completion(&still_ambig).unwrap();
        assert_eq!(shown, vec!["stack", "state"]);
    }

    #[test]
    fn sanitize_display_and_prompt_prefix_protect_terminal() {
        let escaped = sanitize_display("bad\x1b]52;c;abc\x07\u{009b}.txt");
        assert!(!escaped.contains('\x1b'));
        assert!(!escaped.contains('\x07'));
        assert!(!escaped.contains('\u{009b}'));
        assert_eq!(escaped, "bad\\x1b]52;c;abc\\x07\\x9b.txt");
        assert_eq!(prompt_prefix(11), "DianaSh #: ");
        assert_eq!(prompt_prefix(4), "  > ");
        assert_eq!(prompt_prefix(2), "> ");
        assert_eq!(prompt_prefix(7).len(), 7);
    }
}
