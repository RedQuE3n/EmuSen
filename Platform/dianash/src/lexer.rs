//! Words and operators, with quoting and references tagged but nothing expanded.

use crate::ast::{PartKind, Word, WordPart};

/// Token kinds; legacy names are preserved because syntax errors format them with `Debug`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenType {
    Word,
    Pipe,
    PipeAnd,
    Semicolon,
    DSemicolon,
    Newline,
    AndAnd,
    OrOr,
    Greater,
    DGreater,
    Less,
    TLess,
    ErrGreater,
    ErrDGreater,
    ErrToOut,
    OutToErr,
    BothGreater,
    BothDGreater,
    LParen,
    RParen,
    EOF,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenType,
    pub word: Option<Word>,
}

/// Tokens, or incomplete input when a quote, substitution, or trailing backslash is still open.
#[derive(Debug, PartialEq, Eq)]
pub enum Lexed {
    Tokens(Vec<Token>),
    NeedsMoreInput,
}

/// A line the shell refuses outright (`&` alone, `<<`), with its message.
pub type LexError = String;

pub fn tokenize(src: &str) -> Result<Lexed, LexError> {
    Lexer {
        src: src.chars().collect(),
        pos: 0,
        in_double_quote: false,
        tokens: Vec::new(),
        current: None,
        literal: String::new(),
        literal_quoted: false,
    }
    .run()
}

struct Lexer {
    src: Vec<char>,
    pos: usize,
    in_double_quote: bool,
    tokens: Vec<Token>,
    current: Option<Vec<WordPart>>,
    literal: String,
    literal_quoted: bool,
}

impl Lexer {
    fn cur(&self) -> char {
        self.src.get(self.pos).copied().unwrap_or('\0')
    }

    fn peek(&self) -> char {
        self.src.get(self.pos + 1).copied().unwrap_or('\0')
    }

    fn peek_at(&self, offset: usize) -> char {
        self.src.get(self.pos + offset).copied().unwrap_or('\0')
    }

    fn at_end(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn run(mut self) -> Result<Lexed, LexError> {
        let mut at_word_start = true;
        while !self.at_end() {
            let c = self.cur();
            if c == '#' && at_word_start && self.current.is_none() {
                while !self.at_end() && self.cur() != '\n' {
                    self.pos += 1;
                }
                continue;
            }
            if c == ' ' || c == '\t' {
                self.end_word();
                self.pos += 1;
                at_word_start = true;
                continue;
            }
            if c == '\n' {
                self.end_word();
                self.tokens.push(Token { kind: TokenType::Newline, word: None });
                self.pos += 1;
                at_word_start = true;
                continue;
            }
            if c == '\'' {
                if !self.read_single_quoted() {
                    return Ok(Lexed::NeedsMoreInput);
                }
                at_word_start = false;
                continue;
            }
            if c == '"' {
                if !self.read_double_quoted() {
                    return Ok(Lexed::NeedsMoreInput);
                }
                at_word_start = false;
                continue;
            }
            if c == '\\' {
                self.pos += 1;
                if self.at_end() {
                    return Ok(Lexed::NeedsMoreInput);
                }
                if self.cur() == '\n' {
                    self.pos += 1;
                    continue;
                }
                if self.cur() == '\r' && self.peek() == '\n' {
                    self.pos += 2;
                    continue;
                }
                let escaped = self.cur();
                self.append_char(escaped, true);
                self.pos += 1;
                at_word_start = false;
                continue;
            }
            if c == '`' {
                if !self.read_backtick(false) {
                    return Ok(Lexed::NeedsMoreInput);
                }
                at_word_start = false;
                continue;
            }
            if c == '$' {
                let quoted = self.in_double_quote;
                if !self.read_dollar(quoted) {
                    return Ok(Lexed::NeedsMoreInput);
                }
                at_word_start = false;
                continue;
            }
            if !self.in_double_quote && self.current.is_none() && (c == '1' || c == '2') && self.peek() == '>' {
                self.fd_redirect(c);
                at_word_start = true;
                continue;
            }
            if !self.in_double_quote && matches!(c, '|' | ';' | '&' | '>' | '<' | '(' | ')') {
                self.end_word();
                self.operator(c)?;
                at_word_start = true;
                continue;
            }
            let quoted = self.in_double_quote;
            self.append_char(c, quoted);
            self.pos += 1;
            at_word_start = false;
        }
        self.end_word();
        self.tokens.push(Token { kind: TokenType::EOF, word: None });
        Ok(Lexed::Tokens(self.tokens))
    }

    fn push(&mut self, kind: TokenType) {
        self.tokens.push(Token { kind, word: None });
    }

    /// Consumes `1>`, `1>>`, `1>&2`, `2>`, `2>>`, or `2>&1` at word start.
    fn fd_redirect(&mut self, fd: char) {
        if fd == '2' && self.peek_at(2) == '&' && self.peek_at(3) == '1' {
            self.pos += 4;
            self.push(TokenType::ErrToOut);
            return;
        }
        if fd == '1' && self.peek_at(2) == '&' && self.peek_at(3) == '2' {
            self.pos += 4;
            self.push(TokenType::OutToErr);
            return;
        }
        if self.peek_at(2) == '>' {
            self.pos += 3;
            self.push(if fd == '2' { TokenType::ErrDGreater } else { TokenType::DGreater });
            return;
        }
        self.pos += 2;
        self.push(if fd == '2' { TokenType::ErrGreater } else { TokenType::Greater });
    }

    fn operator(&mut self, c: char) -> Result<(), LexError> {
        self.pos += 1;
        match c {
            '|' if self.cur() == '|' => {
                self.pos += 1;
                self.push(TokenType::OrOr);
            }
            '|' if self.cur() == '&' => {
                self.pos += 1;
                self.push(TokenType::PipeAnd);
            }
            '|' => self.push(TokenType::Pipe),
            ';' if self.cur() == ';' => {
                self.pos += 1;
                self.push(TokenType::DSemicolon);
            }
            ';' => self.push(TokenType::Semicolon),
            '&' if self.cur() == '&' => {
                self.pos += 1;
                self.push(TokenType::AndAnd);
            }
            '&' if self.cur() == '>' => {
                self.pos += 1;
                if self.cur() == '>' {
                    self.pos += 1;
                    self.push(TokenType::BothDGreater);
                } else {
                    self.push(TokenType::BothGreater);
                }
            }
            '&' => return Err("Background jobs ('&') aren't supported - this shell runs everything synchronously. Did you mean '&&'?".to_string()),
            '>' if self.cur() == '>' => {
                self.pos += 1;
                self.push(TokenType::DGreater);
            }
            '>' => self.push(TokenType::Greater),
            '<' if self.cur() == '<' && self.peek() == '<' => {
                self.pos += 2;
                self.push(TokenType::TLess);
            }
            '<' if self.cur() == '<' => {
                return Err("Heredocs ('<<') aren't supported - use '<' with a real file, or a variable, instead.".to_string());
            }
            '<' => self.push(TokenType::Less),
            '(' => self.push(TokenType::LParen),
            ')' => self.push(TokenType::RParen),
            _ => unreachable!(),
        }
        Ok(())
    }

    fn read_single_quoted(&mut self) -> bool {
        self.pos += 1;
        self.ensure_word();
        let start = self.pos;
        while self.cur() != '\'' {
            if self.at_end() {
                return false;
            }
            self.pos += 1;
        }
        let text: String = self.src[start..self.pos].iter().collect();
        self.append_text(&text, true);
        self.pos += 1;
        true
    }

    /// Reads ANSI-C `$'...'` string escapes (`\n`, `\r`, `\t`, `\\`, `\'`, `\xHH`, `\uHHHH`).
    fn read_ansi_c_quoted(&mut self) -> bool {
        self.pos += 1;
        self.ensure_word();
        let mut out = String::new();
        while self.cur() != '\'' {
            if self.at_end() {
                return false;
            }
            if self.cur() == '\\' {
                self.pos += 1;
                if self.at_end() {
                    return false;
                }
                let esc = self.cur();
                self.pos += 1;
                match esc {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '\\' => out.push('\\'),
                    '\'' => out.push('\''),
                    '"' => out.push('"'),
                    'a' => out.push('\x07'),
                    'b' => out.push('\x08'),
                    'e' | 'E' => out.push('\x1b'),
                    'f' => out.push('\x0c'),
                    'v' => out.push('\x0b'),
                    '0' => out.push('\0'),
                    'x' => {
                        if let Some(val) = self.read_hex_digits(2) {
                            out.push(val as u8 as char);
                        } else {
                            out.push_str("\\x");
                        }
                    }
                    'u' => {
                        if let Some(val) = self.read_hex_digits(4) {
                            out.push(char::from_u32(val).unwrap_or('\u{FFFD}'));
                        } else {
                            out.push_str("\\u");
                        }
                    }
                    'U' => {
                        if let Some(val) = self.read_hex_digits(8) {
                            out.push(char::from_u32(val).unwrap_or('\u{FFFD}'));
                        } else {
                            out.push_str("\\U");
                        }
                    }
                    other => {
                        out.push('\\');
                        out.push(other);
                    }
                }
                continue;
            }
            out.push(self.cur());
            self.pos += 1;
        }
        self.pos += 1;
        self.append_text(&out, true);
        true
    }

    fn read_hex_digits(&mut self, max_digits: usize) -> Option<u32> {
        let mut val = 0u32;
        let mut count = 0usize;
        while count < max_digits && !self.at_end() {
            let Some(digit) = self.cur().to_digit(16) else { break };
            val = (val << 4) | digit;
            self.pos += 1;
            count += 1;
        }
        (count > 0).then_some(val)
    }

    fn read_double_quoted(&mut self) -> bool {
        self.pos += 1;
        self.ensure_word();
        let was = self.in_double_quote;
        self.in_double_quote = true;
        while self.cur() != '"' {
            if self.at_end() {
                self.in_double_quote = was;
                return false;
            }
            if self.cur() == '\\' {
                if self.peek() == '\n' {
                    self.pos += 2;
                    continue;
                }
                if self.peek() == '\r' && self.peek_at(2) == '\n' {
                    self.pos += 3;
                    continue;
                }
                if matches!(self.peek(), '"' | '\\' | '$' | '`') {
                    let escaped = self.peek();
                    self.append_char(escaped, true);
                    self.pos += 2;
                    continue;
                }
            }
            if self.cur() == '`' {
                if !self.read_backtick(true) {
                    self.in_double_quote = was;
                    return false;
                }
                continue;
            }
            if self.cur() == '$' {
                if !self.read_dollar(true) {
                    self.in_double_quote = was;
                    return false;
                }
                continue;
            }
            let c = self.cur();
            self.append_char(c, true);
            self.pos += 1;
        }
        self.pos += 1;
        self.in_double_quote = was;
        true
    }

    /// Reads backtick command substitution `` `...` `` with POSIX backslash unescaping.
    fn read_backtick(&mut self, quoted: bool) -> bool {
        self.pos += 1;
        let mut inner = String::new();
        while !self.at_end() && self.cur() != '`' {
            if self.cur() == '\\' {
                let next = self.peek();
                if next == '\n' {
                    self.pos += 2;
                    continue;
                }
                if next == '\r' && self.peek_at(2) == '\n' {
                    self.pos += 3;
                    continue;
                }
                if matches!(next, '$' | '`' | '\\') || (quoted && next == '"') {
                    inner.push(next);
                    self.pos += 2;
                    continue;
                }
            }
            inner.push(self.cur());
            self.pos += 1;
        }
        if self.at_end() {
            return false;
        }
        self.pos += 1;
        self.part(PartKind::CommandSubstitution, inner, quoted);
        true
    }

    /// Reads `$'...'`, `$((...))`, `$(...)`, `${...}`, special parameters, or `$NAME`.
    fn read_dollar(&mut self, quoted: bool) -> bool {
        self.pos += 1;
        if !quoted && self.cur() == '\'' {
            return self.read_ansi_c_quoted();
        }
        if self.cur() == '(' && self.peek() == '(' {
            self.pos += 2;
            let start = self.pos;
            let Some(close) = scan_balanced_arith(&self.src, start) else {
                return false;
            };
            let inner: String = self.src[start..close].iter().collect();
            self.pos = close + 2;
            self.part(PartKind::Arithmetic, inner, quoted);
            return true;
        }
        if self.cur() == '(' {
            self.pos += 1;
            let start = self.pos;
            let mut depth = 1;
            while depth > 0 {
                if self.at_end() {
                    return false;
                }
                match self.cur() {
                    '\\' => {
                        self.pos += 1;
                        if self.at_end() {
                            return false;
                        }
                    }
                    '\'' => {
                        self.pos += 1;
                        while self.cur() != '\'' {
                            if self.at_end() {
                                return false;
                            }
                            self.pos += 1;
                        }
                    }
                    '"' => {
                        self.pos += 1;
                        while self.cur() != '"' {
                            if self.at_end() {
                                return false;
                            }
                            if self.cur() == '\\' {
                                self.pos += 1;
                                if self.at_end() {
                                    return false;
                                }
                            }
                            self.pos += 1;
                        }
                    }
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                if depth > 0 {
                    self.pos += 1;
                }
            }
            let inner: String = self.src[start..self.pos].iter().collect();
            self.pos += 1;
            self.part(PartKind::CommandSubstitution, inner, quoted);
            return true;
        }
        if self.cur() == '{' {
            self.pos += 1;
            let start = self.pos;
            let mut brace_depth = 1usize;
            let mut saw_operator = false;
            while brace_depth > 0 {
                if self.at_end() {
                    return false;
                }
                match self.cur() {
                    '\\' if saw_operator => {
                        self.pos += 1;
                        if self.at_end() {
                            return false;
                        }
                    }
                    '\'' if saw_operator => {
                        self.pos += 1;
                        while self.cur() != '\'' {
                            if self.at_end() {
                                return false;
                            }
                            self.pos += 1;
                        }
                    }
                    '"' if saw_operator => {
                        self.pos += 1;
                        while self.cur() != '"' {
                            if self.at_end() {
                                return false;
                            }
                            if self.cur() == '\\' {
                                self.pos += 1;
                                if self.at_end() {
                                    return false;
                                }
                            }
                            self.pos += 1;
                        }
                    }
                    '-' | '=' | '+' | '?' | '#' | '%' | ':' if brace_depth == 1 => {
                        saw_operator = true;
                    }
                    '{' if saw_operator => brace_depth += 1,
                    '}' => brace_depth -= 1,
                    _ => {}
                }
                if brace_depth > 0 {
                    self.pos += 1;
                }
            }
            let inner: String = self.src[start..self.pos].iter().collect();
            self.pos += 1;
            let kind = if is_param_expansion(&inner) { PartKind::ParamExpansion } else { PartKind::Variable };
            self.part(kind, inner, quoted);
            return true;
        }
        if matches!(self.cur(), '?' | '#' | '@' | '*') || self.cur().is_ascii_digit() {
            let ch = self.cur();
            self.pos += 1;
            self.part(PartKind::Variable, ch.to_string(), quoted);
            return true;
        }
        if self.cur().is_alphabetic() || self.cur() == '_' {
            let start = self.pos;
            while self.cur().is_alphanumeric() || self.cur() == '_' {
                self.pos += 1;
            }
            let name: String = self.src[start..self.pos].iter().collect();
            self.part(PartKind::Variable, name, quoted);
            return true;
        }
        self.append_char('$', quoted);
        true
    }

    fn part(&mut self, kind: PartKind, text: String, quoted: bool) {
        self.ensure_word();
        self.flush_literal();
        self.current.as_mut().expect("ensured").push(WordPart { kind, text, quoted });
    }

    fn ensure_word(&mut self) {
        self.current.get_or_insert_with(Vec::new);
    }

    fn append_char(&mut self, c: char, quoted: bool) {
        self.ensure_word();
        if !self.literal.is_empty() && self.literal_quoted != quoted {
            self.flush_literal();
        }
        self.literal_quoted = quoted;
        self.literal.push(c);
    }

    fn append_text(&mut self, text: &str, quoted: bool) {
        self.ensure_word();
        if !self.literal.is_empty() && self.literal_quoted != quoted {
            self.flush_literal();
        }
        self.literal_quoted = quoted;
        self.literal.push_str(text);
    }

    fn flush_literal(&mut self) {
        if self.literal.is_empty() {
            return;
        }
        let text = std::mem::take(&mut self.literal);
        self.current.as_mut().expect("a literal belongs to a word").push(WordPart { kind: PartKind::Literal, text, quoted: self.literal_quoted });
    }

    fn end_word(&mut self) {
        self.flush_literal();
        if let Some(parts) = self.current.take() {
            self.tokens.push(Token { kind: TokenType::Word, word: Some(Word { parts }) });
        }
    }
}

/// Skips a quoted span (`'...'`, `"..."`, or `` `...` ``), returning index right after closing quote.
fn scan_quoted(chars: &[char], start: usize, quote: char, allow_escape: bool) -> Option<usize> {
    let mut i = start;
    while i < chars.len() {
        if allow_escape && chars[i] == '\\' {
            if i + 1 >= chars.len() {
                return None;
            }
            i += 2;
            continue;
        }
        if chars[i] == quote {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

/// Scans `$((...))` body respecting `\`, `'...'`, `"..."`, `` `...` ``, `{...}`, and nested `(...)`.
pub(crate) fn scan_balanced_arith(chars: &[char], start: usize) -> Option<usize> {
    let mut i = start;
    let mut paren_depth = 0usize;
    let mut brace_depth = 0usize;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                if i + 1 >= chars.len() {
                    return None;
                }
                i += 2;
            }
            '\'' => i = scan_quoted(chars, i + 1, '\'', false)?,
            '"' => i = scan_quoted(chars, i + 1, '"', true)?,
            '`' => i = scan_quoted(chars, i + 1, '`', true)?,
            '{' => {
                brace_depth += 1;
                i += 1;
            }
            '}' => {
                brace_depth = brace_depth.saturating_sub(1);
                i += 1;
            }
            '(' if brace_depth == 0 => {
                paren_depth += 1;
                i += 1;
            }
            ')' if brace_depth == 0 => {
                if paren_depth > 0 {
                    paren_depth -= 1;
                    i += 1;
                } else if chars.get(i + 1) == Some(&')') {
                    return Some(i);
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    None
}

/// Scans balanced `open`..`close` (e.g. `(...)` or `{...}`) respecting quotes and escapes.
pub(crate) fn scan_balanced_delim(chars: &[char], start: usize, open: char, close: char) -> Option<usize> {
    let mut i = start;
    let mut depth = 1usize;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                if i + 1 >= chars.len() {
                    return None;
                }
                i += 2;
            }
            '\'' => i = scan_quoted(chars, i + 1, '\'', false)?,
            '"' => i = scan_quoted(chars, i + 1, '"', true)?,
            '`' => i = scan_quoted(chars, i + 1, '`', true)?,
            c if c == open => {
                depth += 1;
                i += 1;
            }
            c if c == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// Scans backtick body respecting POSIX `\$`, `` \` ``, `\\`, returning `(inner, close_index)`.
pub(crate) fn scan_backtick(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut i = start;
    let mut inner = String::new();
    while i < chars.len() {
        if chars[i] == '`' {
            return Some((inner, i));
        }
        if chars[i] == '\\' {
            if i + 1 >= chars.len() {
                return None;
            }
            if matches!(chars[i + 1], '$' | '`' | '\\') {
                inner.push(chars[i + 1]);
                i += 2;
                continue;
            }
        }
        inner.push(chars[i]);
        i += 1;
    }
    None
}

/// True when `${inner}` uses a parameter operator (`#var`, `:-`, `:=`, `:+`, `:?`, `#`, `%`, etc.).
fn is_param_expansion(inner: &str) -> bool {
    if let Some(rest) = inner.strip_prefix('#') {
        return !rest.is_empty()
            && (matches!(rest, "@" | "*" | "?") || rest.chars().all(|c| c.is_ascii_digit()) || crate::parser::is_identifier(rest));
    }
    let Some(first) = inner.chars().next() else { return false };
    let rest = if matches!(first, '?' | '#' | '@' | '*') {
        &inner[1..]
    } else if first.is_ascii_digit() {
        let end = inner.find(|c: char| !c.is_ascii_digit()).unwrap_or(inner.len());
        &inner[end..]
    } else if first.is_ascii_alphabetic() || first == '_' {
        let end = inner.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(inner.len());
        &inner[end..]
    } else {
        return false;
    };
    rest.starts_with([':', '-', '=', '+', '?', '#', '%'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(src: &str) -> Vec<Vec<(PartKind, String, bool)>> {
        let Ok(Lexed::Tokens(tokens)) = tokenize(src) else { panic!("{src}") };
        tokens.into_iter().filter_map(|t| t.word).map(|w| w.parts.into_iter().map(|p| (p.kind, p.text, p.quoted)).collect()).collect()
    }

    #[test]
    fn quoting_and_references_are_tagged_not_expanded() {
        use PartKind::*;
        assert_eq!(words("echo 'a b' \"x $Y\" $(ls -l) ${Z}w"), vec![
            vec![(Literal, "echo".into(), false)],
            vec![(Literal, "a b".into(), true)],
            vec![(Literal, "x ".into(), true), (Variable, "Y".into(), true)],
            vec![(CommandSubstitution, "ls -l".into(), false)],
            vec![(Variable, "Z".into(), false), (Literal, "w".into(), false)],
        ]);
        assert_eq!(words("''"), vec![Vec::<(PartKind, String, bool)>::new()]);
        assert_eq!(words("a$ b$?"), vec![vec![(Literal, "a$".into(), false)], vec![(Literal, "b".into(), false), (Variable, "?".into(), false)]]);
    }

    #[test]
    fn an_open_quote_asks_for_more_and_a_lone_ampersand_is_refused() {
        assert_eq!(tokenize("echo 'a"), Ok(Lexed::NeedsMoreInput));
        assert_eq!(tokenize("echo $(ls"), Ok(Lexed::NeedsMoreInput));
        assert_eq!(tokenize("echo \\"), Ok(Lexed::NeedsMoreInput));
        assert!(tokenize("sleep &").unwrap_err().starts_with("Background jobs"));
        assert!(tokenize("cat <<EOF").unwrap_err().starts_with("Heredocs"));
    }

    #[test]
    fn a_hash_is_a_comment_only_where_a_word_could_start() {
        assert_eq!(words("echo a#b # c"), vec![vec![(PartKind::Literal, "echo".into(), false)], vec![(PartKind::Literal, "a#b".into(), false)]]);
    }

    #[test]
    fn line_continuation_ansi_c_backticks_and_arithmetic_lex_cleanly() {
        use PartKind::*;
        assert_eq!(words("echo hel\\\nlo"), vec![vec![(Literal, "echo".into(), false)], vec![(Literal, "hello".into(), false)]]);
        assert_eq!(words("echo $'a\\nb\\tc\\'\\\\\\x41\\u0042'"), vec![
            vec![(Literal, "echo".into(), false)],
            vec![(Literal, "a\nb\tc'\\AB".into(), true)],
        ]);
        assert_eq!(words("echo \"\\`x\\`\""), vec![
            vec![(Literal, "echo".into(), false)],
            vec![(Literal, "`x`".into(), true)],
        ]);
        assert_eq!(words("echo `pwd` $((1 + 2)) ${X:-def}"), vec![
            vec![(Literal, "echo".into(), false)],
            vec![(CommandSubstitution, "pwd".into(), false)],
            vec![(Arithmetic, "1 + 2".into(), false)],
            vec![(ParamExpansion, "X:-def".into(), false)],
        ]);
        // Quoted and braced `))` inside `$((...))` do not terminate early; unclosed inner constructs ask for more.
        assert_eq!(words("echo $(( $(printf '%s' '))')0 + 1 ))"), vec![
            vec![(Literal, "echo".into(), false)],
            vec![(Arithmetic, " $(printf '%s' '))')0 + 1 ".into(), false)],
        ]);
        assert_eq!(words("echo $(( ${X:-))}0 + 1 ))"), vec![
            vec![(Literal, "echo".into(), false)],
            vec![(Arithmetic, " ${X:-))}0 + 1 ".into(), false)],
        ]);
        assert_eq!(tokenize("echo $(( ${a\\))"), Ok(Lexed::NeedsMoreInput));
        assert_eq!(tokenize("echo $(( $(echo ')' \\))"), Ok(Lexed::NeedsMoreInput));
        assert_eq!(tokenize("echo $(( ${a ))"), Ok(Lexed::NeedsMoreInput));
    }
}
