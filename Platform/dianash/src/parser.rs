//! Hand-written recursive descent parser over lexer tokens.

use crate::ast::*;
use crate::lexer::{Token, TokenType};

/// Out of tokens means incomplete input; an unexpected token is a syntax error.
#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    Incomplete(String),
    Syntax(String),
}

pub fn parse(tokens: &[Token]) -> Result<StatementList, ParseError> {
    let mut parser = Parser { tokens, pos: 0 };
    let list = parser.statement_list_until(&[], &[])?;
    parser.expect(TokenType::EOF)?;
    Ok(list)
}

/// `^[A-Za-z_][A-Za-z0-9_]*$`.
pub fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_') && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A word's text when it is one unquoted literal: for messages and keywords only, never for expansion.
pub fn literal_text(word: &Word) -> Option<&str> {
    match word.parts.as_slice() {
        [part] if part.kind == PartKind::Literal && !part.quoted => Some(&part.text),
        _ => None,
    }
}

fn describe(token: &Token) -> String {
    match &token.word {
        Some(word) if token.kind == TokenType::Word => format!("'{}'", literal_text(word).unwrap_or("")),
        _ => format!("{:?}", token.kind),
    }
}

fn is_redirect_token(kind: TokenType) -> bool {
    matches!(
        kind,
        TokenType::Greater
            | TokenType::DGreater
            | TokenType::Less
            | TokenType::TLess
            | TokenType::ErrGreater
            | TokenType::ErrDGreater
            | TokenType::ErrToOut
            | TokenType::OutToErr
            | TokenType::BothGreater
            | TokenType::BothDGreater
    )
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl Parser<'_> {
    fn cur(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset)
    }

    fn at_end(&self) -> bool {
        self.cur().kind == TokenType::EOF
    }

    fn advance(&mut self) {
        if !self.at_end() {
            self.pos += 1;
        }
    }

    fn fail<T>(&self, message: String) -> Result<T, ParseError> {
        Err(if self.at_end() { ParseError::Incomplete(message) } else { ParseError::Syntax(message) })
    }

    fn expect(&mut self, kind: TokenType) -> Result<(), ParseError> {
        if self.cur().kind != kind {
            return self.fail(format!("Expected {kind:?} but found {}.", describe(self.cur())));
        }
        self.advance();
        Ok(())
    }

    fn is_keyword(&self, keyword: &str) -> bool {
        self.cur().kind == TokenType::Word && self.cur().word.as_ref().and_then(literal_text) == Some(keyword)
    }

    fn expect_keyword(&mut self, keyword: &str) -> Result<(), ParseError> {
        if !self.is_keyword(keyword) {
            return self.fail(format!("Expected '{keyword}' but found {}.", describe(self.cur())));
        }
        self.advance();
        Ok(())
    }

    fn is_separator(&self) -> bool {
        matches!(self.cur().kind, TokenType::Semicolon | TokenType::Newline)
    }

    fn skip_separators(&mut self) {
        while self.is_separator() {
            self.advance();
        }
    }

    fn skip_newlines(&mut self) {
        while self.cur().kind == TokenType::Newline {
            self.advance();
        }
    }

    fn matches_stop(&self, keywords: &[&str], tokens: &[TokenType]) -> bool {
        keywords.iter().any(|k| self.is_keyword(k)) || tokens.contains(&self.cur().kind)
    }

    /// Parses statements until one of `keywords` or `stop_tokens` is reached without consuming it.
    fn statement_list_until(&mut self, keywords: &[&str], stop_tokens: &[TokenType]) -> Result<StatementList, ParseError> {
        let mut list = StatementList::default();
        self.skip_separators();
        while !self.at_end() && !self.matches_stop(keywords, stop_tokens) {
            list.statements.push(self.statement()?);
            if !self.at_end() && !self.is_separator() && !self.matches_stop(keywords, stop_tokens) {
                return Err(ParseError::Syntax(format!(
                    "Expected ';', a newline, or one of [{}] but found {}.",
                    keywords.join(", "),
                    describe(self.cur())
                )));
            }
            self.skip_separators();
        }
        if (!keywords.is_empty() || !stop_tokens.is_empty()) && !self.matches_stop(keywords, stop_tokens) {
            let names: Vec<String> = keywords.iter().map(|k| (*k).to_string()).chain(stop_tokens.iter().map(|t| format!("{t:?}"))).collect();
            return Err(ParseError::Incomplete(format!("Expected one of [{}] to close this block.", names.join(", "))));
        }
        Ok(list)
    }

    fn statement(&mut self) -> Result<Node, ParseError> {
        if self.is_function_def() {
            return self.function_def();
        }
        let and_or = self.and_or_list()?;
        if and_or.rest.is_empty() && !and_or.first.negate && and_or.first.stages.len() == 1 {
            if let Stage::Compound { node, redirections } = &and_or.first.stages[0] {
                if redirections.is_empty() {
                    return Ok((**node).clone());
                }
            }
        }
        Ok(Node::AndOr(and_or))
    }

    fn is_function_def(&self) -> bool {
        if self.is_keyword("function") {
            return self.peek(1).is_some_and(|t| t.kind == TokenType::Word && t.word.as_ref().and_then(literal_text).is_some_and(is_identifier));
        }
        self.cur().kind == TokenType::Word
            && self.cur().word.as_ref().and_then(literal_text).is_some_and(is_identifier)
            && self.peek(1).is_some_and(|t| t.kind == TokenType::LParen)
            && self.peek(2).is_some_and(|t| t.kind == TokenType::RParen)
    }

    fn function_def(&mut self) -> Result<Node, ParseError> {
        let had_keyword = self.is_keyword("function");
        if had_keyword {
            self.advance();
        }
        let name = self
            .cur()
            .word
            .as_ref()
            .and_then(literal_text)
            .filter(|n| is_identifier(n))
            .ok_or_else(|| ParseError::Syntax("Function name must be a plain identifier.".to_string()))?
            .to_string();
        self.advance();
        if self.cur().kind == TokenType::LParen {
            self.advance();
            self.expect(TokenType::RParen)?;
        } else if !had_keyword {
            return self.fail("Expected '()' after function name.".to_string());
        }
        self.skip_newlines();
        let body = if self.is_keyword("{") {
            self.group_statement()?
        } else if self.cur().kind == TokenType::LParen {
            self.subshell_statement()?
        } else if self.is_keyword("if") {
            self.if_statement()?
        } else if self.is_keyword("for") {
            self.for_statement()?
        } else if self.is_keyword("while") || self.is_keyword("until") {
            self.while_statement()?
        } else if self.is_keyword("case") {
            self.case_statement()?
        } else {
            return self.fail(format!("Expected function body ('{{ ...; }}') but found {}.", describe(self.cur())));
        };
        Ok(Node::FunctionDef { name, body: Box::new(body) })
    }

    fn if_statement(&mut self) -> Result<Node, ParseError> {
        let mut branches = Vec::new();
        self.advance();
        let condition = self.statement_list_until(&["then"], &[])?;
        self.expect_keyword("then")?;
        let body = self.statement_list_until(&["elif", "else", "fi"], &[])?;
        branches.push((condition, body));
        while self.is_keyword("elif") {
            self.advance();
            let condition = self.statement_list_until(&["then"], &[])?;
            self.expect_keyword("then")?;
            let body = self.statement_list_until(&["elif", "else", "fi"], &[])?;
            branches.push((condition, body));
        }
        let mut else_body = None;
        if self.is_keyword("else") {
            self.advance();
            else_body = Some(self.statement_list_until(&["fi"], &[])?);
        }
        self.expect_keyword("fi")?;
        Ok(Node::If { branches, else_body })
    }

    fn for_statement(&mut self) -> Result<Node, ParseError> {
        self.advance();
        if self.cur().kind != TokenType::Word {
            return self.fail(format!("Expected a loop variable name after 'for' but found {}.", describe(self.cur())));
        }
        let var = match self.cur().word.as_ref().and_then(literal_text) {
            Some(name) if is_identifier(name) => name.to_string(),
            _ => return Err(ParseError::Syntax("'for' loop variable must be a plain, unquoted name.".to_string())),
        };
        self.advance();
        let mut items = Vec::new();
        if self.is_keyword("in") {
            self.advance();
            while self.cur().kind == TokenType::Word {
                items.push(self.cur().word.clone().expect("a word token"));
                self.advance();
            }
            if !self.is_separator() {
                return self.fail(format!("Expected ';' or a newline after the 'for ... in' list but found {}.", describe(self.cur())));
            }
            self.skip_separators();
        } else if self.is_separator() || self.is_keyword("do") {
            self.skip_separators();
            items.push(Word { parts: vec![WordPart { kind: PartKind::Variable, text: "@".to_string(), quoted: true }] });
        } else {
            return self.expect_keyword("in").map(|_| unreachable!());
        }
        self.expect_keyword("do")?;
        let body = self.statement_list_until(&["done"], &[])?;
        self.expect_keyword("done")?;
        Ok(Node::For { var, items, body })
    }

    fn while_statement(&mut self) -> Result<Node, ParseError> {
        let until = self.is_keyword("until");
        self.advance();
        let condition = self.statement_list_until(&["do"], &[])?;
        self.expect_keyword("do")?;
        let body = self.statement_list_until(&["done"], &[])?;
        self.expect_keyword("done")?;
        Ok(Node::While { condition, body, until })
    }

    fn case_statement(&mut self) -> Result<Node, ParseError> {
        self.advance();
        if self.cur().kind != TokenType::Word {
            return self.fail(format!("Expected a word after 'case' but found {}.", describe(self.cur())));
        }
        let word = self.cur().word.clone().expect("a word token");
        self.advance();
        self.skip_newlines();
        self.expect_keyword("in")?;
        self.skip_newlines();
        let mut arms = Vec::new();
        while !self.at_end() && !self.is_keyword("esac") {
            if self.cur().kind == TokenType::LParen {
                self.advance();
            }
            let mut patterns = Vec::new();
            loop {
                if self.cur().kind != TokenType::Word {
                    return self.fail(format!("Expected a case pattern before ')' but found {}.", describe(self.cur())));
                }
                patterns.push(self.cur().word.clone().expect("a word token"));
                self.advance();
                if self.cur().kind == TokenType::Pipe {
                    self.advance();
                    continue;
                }
                break;
            }
            self.expect(TokenType::RParen)?;
            let body = self.statement_list_until(&["esac"], &[TokenType::DSemicolon])?;
            arms.push(CaseArm { patterns, body });
            if self.cur().kind == TokenType::DSemicolon {
                self.advance();
            }
            self.skip_newlines();
        }
        self.expect_keyword("esac")?;
        Ok(Node::Case { word, arms })
    }

    fn subshell_statement(&mut self) -> Result<Node, ParseError> {
        self.expect(TokenType::LParen)?;
        let list = self.statement_list_until(&[], &[TokenType::RParen])?;
        self.expect(TokenType::RParen)?;
        if list.statements.is_empty() {
            return Err(ParseError::Syntax("Expected a command inside '( ... )'.".to_string()));
        }
        Ok(Node::Subshell(list))
    }

    fn group_statement(&mut self) -> Result<Node, ParseError> {
        self.expect_keyword("{")?;
        let list = self.statement_list_until(&["}"], &[])?;
        self.expect_keyword("}")?;
        if list.statements.is_empty() {
            return Err(ParseError::Syntax("Expected a command inside '{ ...; }'.".to_string()));
        }
        Ok(Node::Group(list))
    }

    fn break_or_continue(&mut self, is_break: bool) -> Result<Node, ParseError> {
        let name = if is_break { "break" } else { "continue" };
        self.advance();
        let count = if self.cur().kind == TokenType::Word {
            let n = self
                .cur()
                .word
                .as_ref()
                .and_then(literal_text)
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|&n| n >= 1)
                .ok_or_else(|| ParseError::Syntax(format!("'{name}' loop count must be a positive integer.")))?;
            self.advance();
            n
        } else {
            1
        };
        Ok(if is_break { Node::Break(count) } else { Node::Continue(count) })
    }

    fn and_or_list(&mut self) -> Result<AndOrList, ParseError> {
        let first = self.pipeline()?;
        let mut rest = Vec::new();
        while matches!(self.cur().kind, TokenType::AndAnd | TokenType::OrOr) {
            let kind = if self.cur().kind == TokenType::AndAnd { AndOr::And } else { AndOr::Or };
            self.advance();
            rest.push((kind, self.pipeline()?));
        }
        Ok(AndOrList { first, rest })
    }

    fn pipeline(&mut self) -> Result<Pipeline, ParseError> {
        let mut pipeline = Pipeline::default();
        if self.cur().kind == TokenType::Word && self.cur().word.as_ref().and_then(literal_text) == Some("!") {
            pipeline.negate = true;
            self.advance();
        }
        pipeline.stages.push(self.stage()?);
        while matches!(self.cur().kind, TokenType::Pipe | TokenType::PipeAnd) {
            let with_stderr = self.cur().kind == TokenType::PipeAnd;
            self.advance();
            pipeline.pipe_stderr.push(with_stderr);
            pipeline.stages.push(self.stage()?);
        }
        Ok(pipeline)
    }

    fn stage(&mut self) -> Result<Stage, ParseError> {
        let compound = if self.cur().kind == TokenType::LParen {
            Some(self.subshell_statement()?)
        } else if self.is_keyword("{") {
            Some(self.group_statement()?)
        } else if self.is_keyword("if") {
            Some(self.if_statement()?)
        } else if self.is_keyword("for") {
            Some(self.for_statement()?)
        } else if self.is_keyword("while") || self.is_keyword("until") {
            Some(self.while_statement()?)
        } else if self.is_keyword("case") {
            Some(self.case_statement()?)
        } else if self.is_keyword("break") {
            Some(self.break_or_continue(true)?)
        } else if self.is_keyword("continue") {
            Some(self.break_or_continue(false)?)
        } else {
            None
        };
        if let Some(node) = compound {
            let mut redirections = Vec::new();
            while is_redirect_token(self.cur().kind) {
                redirections.push(self.redirection()?);
            }
            return Ok(Stage::Compound { node: Box::new(node), redirections });
        }
        Ok(Stage::Simple(self.simple_command()?))
    }

    fn redirection(&mut self) -> Result<Redirection, ParseError> {
        let kind = match self.cur().kind {
            TokenType::Greater => RedirectKind::Truncate,
            TokenType::DGreater => RedirectKind::Append,
            TokenType::Less => RedirectKind::Input,
            TokenType::TLess => RedirectKind::HereString,
            TokenType::ErrGreater => RedirectKind::ErrTruncate,
            TokenType::ErrDGreater => RedirectKind::ErrAppend,
            TokenType::ErrToOut => RedirectKind::ErrToOut,
            TokenType::OutToErr => RedirectKind::OutToErr,
            TokenType::BothGreater => RedirectKind::BothTruncate,
            TokenType::BothDGreater => RedirectKind::BothAppend,
            _ => unreachable!(),
        };
        self.advance();
        if matches!(kind, RedirectKind::ErrToOut | RedirectKind::OutToErr) {
            return Ok(Redirection { kind, target: Word::default() });
        }
        if self.cur().kind != TokenType::Word {
            return self.fail("Expected a filename after a redirection operator.".to_string());
        }
        let target = self.cur().word.clone().expect("a word token");
        self.advance();
        Ok(Redirection { kind, target })
    }

    fn simple_command(&mut self) -> Result<SimpleCommand, ParseError> {
        let mut command = SimpleCommand::default();
        let mut accepting_assignments = true;
        loop {
            let kind = self.cur().kind;
            if is_redirect_token(kind) {
                command.redirections.push(self.redirection()?);
                accepting_assignments = false;
                continue;
            }
            if kind == TokenType::Word {
                let word = self.cur().word.clone().expect("a word token");
                if accepting_assignments {
                    if let Some(assignment) = assignment(&word) {
                        command.assignments.push(assignment);
                        self.advance();
                        continue;
                    }
                }
                accepting_assignments = false;
                command.words.push(word);
                self.advance();
                continue;
            }
            break;
        }
        if command.assignments.is_empty() && command.words.is_empty() && command.redirections.is_empty() {
            return self.fail(format!("Expected a command but found {}.", describe(self.cur())));
        }
        Ok(command)
    }
}

/// `NAME=value` in command position: an unquoted literal first part, a valid name before the first `=`.
fn assignment(word: &Word) -> Option<Assignment> {
    let first = word.parts.first()?;
    if first.kind != PartKind::Literal || first.quoted {
        return None;
    }
    let eq = first.text.find('=')?;
    if eq == 0 {
        return None;
    }
    let name = &first.text[..eq];
    if !is_identifier(name) {
        return None;
    }
    let mut parts = Vec::new();
    let rest = &first.text[eq + 1..];
    if !rest.is_empty() {
        parts.push(WordPart { kind: PartKind::Literal, text: rest.to_string(), quoted: false });
    }
    parts.extend(word.parts[1..].iter().cloned());
    Some(Assignment { name: name.to_string(), value: Word { parts } })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::{tokenize, Lexed};

    fn parsed(src: &str) -> Result<StatementList, ParseError> {
        let Ok(Lexed::Tokens(tokens)) = tokenize(src) else { panic!("{src}") };
        parse(&tokens)
    }

    #[test]
    fn errors_name_the_token_as_the_csharp_does() {
        assert_eq!(parsed("| x"), Err(ParseError::Syntax("Expected a command but found Pipe.".into())));
        assert_eq!(parsed("&& echo x"), Err(ParseError::Syntax("Expected a command but found AndAnd.".into())));
        assert_eq!(parsed("echo x |"), Err(ParseError::Incomplete("Expected a command but found EOF.".into())));
        assert_eq!(parsed("if true; then echo"), Err(ParseError::Incomplete("Expected one of [elif, else, fi] to close this block.".into())));
        assert_eq!(parsed("for 'x' in a; do echo; done"), Err(ParseError::Syntax("'for' loop variable must be a plain, unquoted name.".into())));
    }

    #[test]
    fn an_assignment_is_only_a_valid_name_in_command_position() {
        let list = parsed("A=1 B=$X echo C=2").unwrap();
        let Node::AndOr(and_or) = &list.statements[0] else { panic!() };
        let Stage::Simple(command) = &and_or.first.stages[0] else { panic!() };
        assert_eq!(command.assignments.len(), 2);
        assert_eq!(command.words.len(), 2);
        assert_eq!(command.assignments[1].value.parts[0].kind, PartKind::Variable);
    }

    #[test]
    fn parses_subshell_group_case_function_and_redirs() {
        assert!(matches!(parsed("( cd /Logs && pwd )").unwrap().statements[0], Node::Subshell(_)));
        assert!(matches!(parsed("{ echo a; echo b; } > out.txt").unwrap().statements[0], Node::AndOr(_)));
        assert!(matches!(parsed("case $x in a|b) echo hi;; *) echo no;; esac").unwrap().statements[0], Node::Case { .. }));
        assert!(matches!(parsed("greet() { echo hi; }").unwrap().statements[0], Node::FunctionDef { .. }));
        assert!(matches!(parsed("break 2").unwrap().statements[0], Node::Break(2)));
    }
}
