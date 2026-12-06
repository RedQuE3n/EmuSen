//! Checked `i64` arithmetic expression lexer and recursive-descent evaluator.

use super::{Exec, Flow, Interp, MAX_ARITH_DEPTH};
use crate::lexer;
use crate::shell::World;

impl Interp {
    /// Evaluates `$((...))` using checked `i64` recursive-descent arithmetic.
    pub(super) fn eval_arithmetic(&mut self, world: &mut World, raw: &str) -> Exec<i64> {
        let expanded = self.expand_arith_dollars(world, raw)?;
        let tokens = lex_arith(&expanded).map_err(|e| {
            self.variables.insert("?".to_string(), "1".to_string());
            Flow::Error(e)
        })?;
        if tokens.is_empty() {
            return Ok(0);
        }
        let mut eval = ArithEval { interp: self, world, tokens: &tokens, pos: 0, depth: 0 };
        let value = eval.expr()?;
        if eval.pos < eval.tokens.len() {
            eval.interp.variables.insert("?".to_string(), "1".to_string());
            return Err(Flow::Error(format!("Arithmetic syntax error near '{:?}'", eval.tokens[eval.pos])));
        }
        Ok(value)
    }

    /// Expands `$VAR`, `${...}`, `$(...)`, `$((...))`, and backticks inside arithmetic without mangling quotes.
    fn expand_arith_dollars(&mut self, world: &mut World, src: &str) -> Exec<String> {
        if !src.contains('$') && !src.contains('`') {
            return Ok(src.to_string());
        }
        let chars: Vec<char> = src.chars().collect();
        let mut out = String::with_capacity(src.len());
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] == '`' {
                let Some((inner, close)) = lexer::scan_backtick(&chars, i + 1) else {
                    self.variables.insert("?".to_string(), "1".to_string());
                    return Err(Flow::Error("Unclosed backtick in arithmetic expression".to_string()));
                };
                i = close + 1;
                out.push_str(&self.substitute(world, &inner)?);
                continue;
            }
            if chars[i] != '$' {
                out.push(chars[i]);
                i += 1;
                continue;
            }
            i += 1;
            if i >= chars.len() {
                out.push('$');
                break;
            }
            if chars[i] == '(' && chars.get(i + 1) == Some(&'(') {
                let start = i + 2;
                let Some(close) = lexer::scan_balanced_arith(&chars, start) else {
                    self.variables.insert("?".to_string(), "1".to_string());
                    return Err(Flow::Error("Unclosed '$((...))' in arithmetic expression".to_string()));
                };
                let inner: String = chars[start..close].iter().collect();
                i = close + 2;
                out.push_str(&self.eval_arithmetic(world, &inner)?.to_string());
                continue;
            }
            if chars[i] == '(' {
                let start = i + 1;
                let Some(close) = lexer::scan_balanced_delim(&chars, start, '(', ')') else {
                    self.variables.insert("?".to_string(), "1".to_string());
                    return Err(Flow::Error("Unclosed '$(...)' in arithmetic expression".to_string()));
                };
                let inner: String = chars[start..close].iter().collect();
                i = close + 1;
                out.push_str(&self.substitute(world, &inner)?);
                continue;
            }
            if chars[i] == '{' {
                let start = i + 1;
                let Some(close) = lexer::scan_balanced_delim(&chars, start, '{', '}') else {
                    self.variables.insert("?".to_string(), "1".to_string());
                    return Err(Flow::Error("Unclosed '${...}' in arithmetic expression".to_string()));
                };
                let inner: String = chars[start..close].iter().collect();
                i = close + 1;
                out.push_str(&self.expand_param(world, &inner)?);
                continue;
            }
            if matches!(chars[i], '?' | '#' | '@' | '*') || chars[i].is_ascii_digit() {
                let name = chars[i].to_string();
                i += 1;
                out.push_str(&self.lookup_variable(&name, true)?);
                continue;
            }
            if chars[i].is_ascii_alphabetic() || chars[i] == '_' {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let name: String = chars[start..i].iter().collect();
                out.push_str(&self.lookup_variable(&name, true)?);
                continue;
            }
            out.push('$');
        }
        Ok(out)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ArithTok {
    Num(i64),
    Ident(String),
    LParen,
    RParen,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Shl,
    Shr,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    BitAnd,
    BitXor,
    BitOr,
    BitNot,
    LogAnd,
    LogOr,
    LogNot,
    Question,
    Colon,
    Comma,
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    ModAssign,
}

fn lex_arith(src: &str) -> Result<Vec<ArithTok>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            if c == '0' && i + 1 < chars.len() && matches!(chars[i + 1], 'x' | 'X') {
                i += 2;
                let hex_start = i;
                while i < chars.len() && chars[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let text: String = chars[hex_start..i].iter().collect();
                let n = i64::from_str_radix(&text, 16).map_err(|_| format!("Invalid hex integer '0x{text}'"))?;
                out.push(ArithTok::Num(n));
            } else if c == '0' && i + 1 < chars.len() && matches!(chars[i + 1], 'b' | 'B') {
                i += 2;
                let bin_start = i;
                while i < chars.len() && matches!(chars[i], '0' | '1') {
                    i += 1;
                }
                let text: String = chars[bin_start..i].iter().collect();
                let n = i64::from_str_radix(&text, 2).map_err(|_| format!("Invalid binary integer '0b{text}'"))?;
                out.push(ArithTok::Num(n));
            } else {
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                let n = if text.len() > 1 && text.starts_with('0') {
                    i64::from_str_radix(&text[1..], 8).map_err(|_| format!("Invalid octal integer '{text}'"))?
                } else {
                    text.parse::<i64>().map_err(|_| format!("Integer out of range '{text}'"))?
                };
                out.push(ArithTok::Num(n));
            }
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push(ArithTok::Ident(chars[start..i].iter().collect()));
            continue;
        }
        let next = chars.get(i + 1).copied().unwrap_or('\0');
        let tok = match (c, next) {
            ('<', '<') => { i += 2; ArithTok::Shl }
            ('>', '>') => { i += 2; ArithTok::Shr }
            ('<', '=') => { i += 2; ArithTok::Le }
            ('>', '=') => { i += 2; ArithTok::Ge }
            ('=', '=') => { i += 2; ArithTok::Eq }
            ('!', '=') => { i += 2; ArithTok::Ne }
            ('&', '&') => { i += 2; ArithTok::LogAnd }
            ('|', '|') => { i += 2; ArithTok::LogOr }
            ('+', '=') => { i += 2; ArithTok::AddAssign }
            ('-', '=') => { i += 2; ArithTok::SubAssign }
            ('*', '=') => { i += 2; ArithTok::MulAssign }
            ('/', '=') => { i += 2; ArithTok::DivAssign }
            ('%', '=') => { i += 2; ArithTok::ModAssign }
            ('(', _) => { i += 1; ArithTok::LParen }
            (')', _) => { i += 1; ArithTok::RParen }
            ('+', _) => { i += 1; ArithTok::Plus }
            ('-', _) => { i += 1; ArithTok::Minus }
            ('*', _) => { i += 1; ArithTok::Star }
            ('/', _) => { i += 1; ArithTok::Slash }
            ('%', _) => { i += 1; ArithTok::Percent }
            ('<', _) => { i += 1; ArithTok::Lt }
            ('>', _) => { i += 1; ArithTok::Gt }
            ('&', _) => { i += 1; ArithTok::BitAnd }
            ('^', _) => { i += 1; ArithTok::BitXor }
            ('|', _) => { i += 1; ArithTok::BitOr }
            ('~', _) => { i += 1; ArithTok::BitNot }
            ('!', _) => { i += 1; ArithTok::LogNot }
            ('?', _) => { i += 1; ArithTok::Question }
            (':', _) => { i += 1; ArithTok::Colon }
            (',', _) => { i += 1; ArithTok::Comma }
            ('=', _) => { i += 1; ArithTok::Assign }
            _ => return Err(format!("Unexpected character '{c}' in arithmetic expression")),
        };
        out.push(tok);
    }
    Ok(out)
}

struct ArithEval<'a> {
    interp: &'a mut Interp,
    world: &'a World,
    tokens: &'a [ArithTok],
    pos: usize,
    depth: u32,
}

impl ArithEval<'_> {
    fn cur(&self) -> Option<&ArithTok> {
        self.tokens.get(self.pos)
    }

    fn err(&mut self, msg: impl Into<String>) -> Flow {
        self.interp.variables.insert("?".to_string(), "1".to_string());
        Flow::Error(msg.into())
    }

    fn enter(&mut self) -> Exec<()> {
        self.depth += 1;
        if self.depth > MAX_ARITH_DEPTH {
            return Err(self.err(format!("Arithmetic expression nested deeper than {MAX_ARITH_DEPTH}")));
        }
        Ok(())
    }

    fn expr(&mut self) -> Exec<i64> {
        let mut val = self.assign()?;
        while self.cur() == Some(&ArithTok::Comma) {
            self.pos += 1;
            val = self.assign()?;
        }
        Ok(val)
    }

    fn assign(&mut self) -> Exec<i64> {
        self.enter()?;
        let res = self.assign_inner();
        self.depth -= 1;
        res
    }

    fn assign_inner(&mut self) -> Exec<i64> {
        if let (Some(ArithTok::Ident(name)), Some(op)) = (self.tokens.get(self.pos), self.tokens.get(self.pos + 1)) {
            if matches!(op, ArithTok::Assign | ArithTok::AddAssign | ArithTok::SubAssign | ArithTok::MulAssign | ArithTok::DivAssign | ArithTok::ModAssign) {
                if self.world.read_only_context {
                    return Err(self.err("variable assignment is not allowed in read-only context"));
                }
                let name = name.clone();
                let op = op.clone();
                self.pos += 2;
                let rhs = self.assign()?;
                let cur = if op == ArithTok::Assign { 0 } else { self.read_var(&name)? };
                let next = match op {
                    ArithTok::Assign => rhs,
                    ArithTok::AddAssign => cur.checked_add(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?,
                    ArithTok::SubAssign => cur.checked_sub(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?,
                    ArithTok::MulAssign => cur.checked_mul(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?,
                    ArithTok::DivAssign => {
                        if rhs == 0 {
                            return Err(self.err("Division by zero in arithmetic expression"));
                        }
                        cur.checked_div(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?
                    }
                    ArithTok::ModAssign => {
                        if rhs == 0 {
                            return Err(self.err("Division by zero in arithmetic expression"));
                        }
                        cur.checked_rem(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?
                    }
                    _ => unreachable!(),
                };
                self.interp.variables.insert(name, next.to_string());
                return Ok(next);
            }
        }
        self.ternary()
    }

    fn ternary(&mut self) -> Exec<i64> {
        self.enter()?;
        let res = self.ternary_inner();
        self.depth -= 1;
        res
    }

    fn ternary_inner(&mut self) -> Exec<i64> {
        let cond = self.log_or()?;
        if self.cur() != Some(&ArithTok::Question) {
            return Ok(cond);
        }
        self.pos += 1;
        if cond != 0 {
            let then_val = self.expr()?;
            if self.cur() != Some(&ArithTok::Colon) {
                return Err(self.err("Expected ':' in ternary arithmetic expression"));
            }
            self.pos += 1;
            self.skip_ternary_branch(true);
            Ok(then_val)
        } else {
            self.skip_ternary_branch(false);
            if self.cur() != Some(&ArithTok::Colon) {
                return Err(self.err("Expected ':' in ternary arithmetic expression"));
            }
            self.pos += 1;
            self.ternary()
        }
    }

    fn skip_ternary_branch(&mut self, stop_on_comma: bool) {
        let mut paren = 0usize;
        let mut nested = 0usize;
        while let Some(tok) = self.cur() {
            match tok {
                ArithTok::LParen => paren += 1,
                ArithTok::RParen if paren > 0 => paren -= 1,
                ArithTok::RParen => break,
                ArithTok::Question if paren == 0 => nested += 1,
                ArithTok::Colon if paren == 0 && nested == 0 => break,
                ArithTok::Colon if paren == 0 => nested -= 1,
                ArithTok::Comma if stop_on_comma && paren == 0 && nested == 0 => break,
                _ => {}
            }
            self.pos += 1;
        }
    }

    fn log_or(&mut self) -> Exec<i64> {
        let mut lhs = self.log_and()?;
        while self.cur() == Some(&ArithTok::LogOr) {
            self.pos += 1;
            if lhs != 0 {
                let _ = self.skip_log_and()?;
                lhs = 1;
            } else {
                lhs = i64::from(self.log_and()? != 0);
            }
        }
        Ok(lhs)
    }

    fn log_and(&mut self) -> Exec<i64> {
        let mut lhs = self.bit_or()?;
        while self.cur() == Some(&ArithTok::LogAnd) {
            self.pos += 1;
            if lhs == 0 {
                let _ = self.skip_bit_or()?;
                lhs = 0;
            } else {
                lhs = i64::from(self.bit_or()? != 0);
            }
        }
        Ok(lhs)
    }

    fn skip_log_and(&mut self) -> Exec<()> {
        self.skip_bit_or()?;
        while self.cur() == Some(&ArithTok::LogAnd) {
            self.pos += 1;
            self.skip_bit_or()?;
        }
        Ok(())
    }

    fn skip_bit_or(&mut self) -> Exec<()> {
        let mut depth = 0usize;
        while let Some(tok) = self.cur() {
            match tok {
                ArithTok::LParen => depth += 1,
                ArithTok::RParen if depth > 0 => depth -= 1,
                ArithTok::RParen | ArithTok::LogOr | ArithTok::LogAnd | ArithTok::Question | ArithTok::Colon | ArithTok::Comma if depth == 0 => break,
                _ => {}
            }
            self.pos += 1;
        }
        Ok(())
    }

    fn bit_or(&mut self) -> Exec<i64> {
        let mut lhs = self.bit_xor()?;
        while self.cur() == Some(&ArithTok::BitOr) {
            self.pos += 1;
            lhs |= self.bit_xor()?;
        }
        Ok(lhs)
    }

    fn bit_xor(&mut self) -> Exec<i64> {
        let mut lhs = self.bit_and()?;
        while self.cur() == Some(&ArithTok::BitXor) {
            self.pos += 1;
            lhs ^= self.bit_and()?;
        }
        Ok(lhs)
    }

    fn bit_and(&mut self) -> Exec<i64> {
        let mut lhs = self.equality()?;
        while self.cur() == Some(&ArithTok::BitAnd) {
            self.pos += 1;
            lhs &= self.equality()?;
        }
        Ok(lhs)
    }

    fn equality(&mut self) -> Exec<i64> {
        let mut lhs = self.relational()?;
        while let Some(op @ (ArithTok::Eq | ArithTok::Ne)) = self.cur().cloned() {
            self.pos += 1;
            let rhs = self.relational()?;
            lhs = i64::from(if op == ArithTok::Eq { lhs == rhs } else { lhs != rhs });
        }
        Ok(lhs)
    }

    fn relational(&mut self) -> Exec<i64> {
        let mut lhs = self.shift()?;
        while let Some(op @ (ArithTok::Lt | ArithTok::Le | ArithTok::Gt | ArithTok::Ge)) = self.cur().cloned() {
            self.pos += 1;
            let rhs = self.shift()?;
            lhs = i64::from(match op {
                ArithTok::Lt => lhs < rhs,
                ArithTok::Le => lhs <= rhs,
                ArithTok::Gt => lhs > rhs,
                ArithTok::Ge => lhs >= rhs,
                _ => unreachable!(),
            });
        }
        Ok(lhs)
    }

    fn shift(&mut self) -> Exec<i64> {
        let mut lhs = self.additive()?;
        while let Some(op @ (ArithTok::Shl | ArithTok::Shr)) = self.cur().cloned() {
            self.pos += 1;
            let rhs = self.additive()?;
            let amount = u32::try_from(rhs).map_err(|_| self.err("Negative shift count in arithmetic expression"))?;
            lhs = if op == ArithTok::Shl {
                lhs.checked_shl(amount).ok_or_else(|| self.err("Shift count out of range in arithmetic expression"))?
            } else {
                lhs.checked_shr(amount).ok_or_else(|| self.err("Shift count out of range in arithmetic expression"))?
            };
        }
        Ok(lhs)
    }

    fn additive(&mut self) -> Exec<i64> {
        let mut lhs = self.multiplicative()?;
        while let Some(op @ (ArithTok::Plus | ArithTok::Minus)) = self.cur().cloned() {
            self.pos += 1;
            let rhs = self.multiplicative()?;
            lhs = if op == ArithTok::Plus {
                lhs.checked_add(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?
            } else {
                lhs.checked_sub(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?
            };
        }
        Ok(lhs)
    }

    fn multiplicative(&mut self) -> Exec<i64> {
        let mut lhs = self.unary()?;
        while let Some(op @ (ArithTok::Star | ArithTok::Slash | ArithTok::Percent)) = self.cur().cloned() {
            self.pos += 1;
            let rhs = self.unary()?;
            lhs = match op {
                ArithTok::Star => lhs.checked_mul(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?,
                ArithTok::Slash => {
                    if rhs == 0 {
                        return Err(self.err("Division by zero in arithmetic expression"));
                    }
                    lhs.checked_div(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?
                }
                ArithTok::Percent => {
                    if rhs == 0 {
                        return Err(self.err("Division by zero in arithmetic expression"));
                    }
                    lhs.checked_rem(rhs).ok_or_else(|| self.err("Arithmetic overflow"))?
                }
                _ => unreachable!(),
            };
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Exec<i64> {
        self.enter()?;
        let res = match self.cur().cloned() {
            Some(ArithTok::Plus) => {
                self.pos += 1;
                self.unary()
            }
            Some(ArithTok::Minus) => {
                self.pos += 1;
                let v = self.unary()?;
                v.checked_neg().ok_or_else(|| self.err("Arithmetic overflow"))
            }
            Some(ArithTok::BitNot) => {
                self.pos += 1;
                Ok(!self.unary()?)
            }
            Some(ArithTok::LogNot) => {
                self.pos += 1;
                Ok(i64::from(self.unary()? == 0))
            }
            _ => self.primary(),
        };
        self.depth -= 1;
        res
    }

    fn primary(&mut self) -> Exec<i64> {
        match self.cur().cloned() {
            Some(ArithTok::Num(n)) => {
                self.pos += 1;
                Ok(n)
            }
            Some(ArithTok::Ident(name)) => {
                self.pos += 1;
                self.read_var(&name)
            }
            Some(ArithTok::LParen) => {
                self.pos += 1;
                let val = self.expr()?;
                if self.cur() != Some(&ArithTok::RParen) {
                    return Err(self.err("Expected ')' in arithmetic expression"));
                }
                self.pos += 1;
                Ok(val)
            }
            other => Err(self.err(format!("Unexpected token in arithmetic expression: {other:?}"))),
        }
    }

    fn read_var(&mut self, name: &str) -> Exec<i64> {
        let text = self.interp.lookup_variable(name, true)?;
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok(0);
        }
        trimmed.parse::<i64>().map_err(|_| self.err(format!("'{trimmed}' is not an integer in arithmetic expression")))
    }
}
