//! Shell interpreter: expansion, redirections, pipelines, control flow, functions, options, and globbing.

mod arith;
mod dispatch;
mod exec;
mod expand;
mod glob;

use crate::ast::*;
use crate::lexer::{self, Lexed};
use crate::parser::{self, ParseError};
use crate::shell::{History, Request, World};
use crate::table::Table;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

/// Control-flow signal unwinding through statements, loops, functions, and scripts.
pub(crate) enum Flow {
    Break(usize),
    Continue(usize),
    Return(i32),
    ErrExit(i32),
    /// Cancellation flag observed: stops execution, prints `^C`, sets `$?` to 130.
    Interrupted,
    Error(String),
}

pub(crate) type Exec<T> = Result<T, Flow>;

/// A command's answer: stdout, stderr, exit status, and optional host request.
pub(crate) struct Outcome {
    pub output: String,
    pub errors: String,
    pub status: i32,
    pub request: Option<Request>,
}

impl Outcome {
    pub fn ok(output: impl Into<String>) -> Outcome {
        Outcome { output: output.into(), errors: String::new(), status: 0, request: None }
    }

    pub fn fail(output: impl Into<String>) -> Outcome {
        Outcome { output: output.into(), errors: String::new(), status: 1, request: None }
    }

    pub fn with(output: impl Into<String>, request: Request) -> Outcome {
        Outcome { output: output.into(), errors: String::new(), status: 0, request: Some(request) }
    }
}

/// Shell execution options managed by `set`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ShellOpts {
    pub errexit: bool,
    pub nounset: bool,
    pub pipefail: bool,
    pub xtrace: bool,
}

/// Stream collector: merges stdout/stderr chronologically at top level, or keeps them split for redirected compounds.
struct Sink {
    out: String,
    err: String,
    combined: String,
    split: bool,
}

impl Sink {
    fn combined() -> Self {
        Sink { out: String::new(), err: String::new(), combined: String::new(), split: false }
    }

    fn split() -> Self {
        Sink { out: String::new(), err: String::new(), combined: String::new(), split: true }
    }

    fn push_out(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let target = if self.split { &mut self.out } else { &mut self.combined };
        target.push_str(text);
        target.push('\n');
    }

    fn push_err(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let target = if self.split { &mut self.err } else { &mut self.combined };
        target.push_str(text);
        if !text.ends_with('\n') {
            target.push('\n');
        }
    }
}

#[derive(Clone, Debug)]
enum Dest {
    Stdout,
    Stderr,
    File { path: String, append: bool },
    DevNull,
}

const MAX_SOURCE_DEPTH: u32 = 20;
const MAX_SUBSHELL_DEPTH: u32 = 16;
const MAX_CALL_DEPTH: u32 = 32;
const MAX_ARITH_DEPTH: u32 = 64;
const MAX_BRACE_RESULTS: usize = 256;
const MAX_GLOB_MATCHES: usize = 1024;

/// `$?` after an interrupt: 128 + SIGINT.
const INTERRUPTED_STATUS: i32 = 130;

/// Shell language keywords/builtins dispatched before the command table.
pub(crate) const LANGUAGE: [&str; 11] = ["help", "man", "export", "unset", "source", ".", "which", "command", "trust", "local", "return"];

pub(crate) struct Interp {
    pub session: u32,
    variables: HashMap<String, String>,
    exported: HashSet<String>,
    functions: HashMap<String, Node>,
    locals: Vec<HashMap<String, Option<String>>>,
    positional: Vec<Vec<String>>,
    pub opts: ShellOpts,
    suppress_errexit: u32,
    inherited_stdin: Option<String>,
    own_history: Option<History>,
    pending_input: String,
    source_depth: u32,
    subshell_depth: u32,
    call_depth: u32,
    pending_request: Option<Request>,
    started: Option<Instant>,
    is_root: bool,
    last_return: Option<i32>,
}

impl Interp {
    pub fn new(session: u32) -> Interp {
        let mut variables = HashMap::new();
        variables.insert("?".to_string(), "0".to_string());
        Interp {
            session,
            variables,
            exported: HashSet::new(),
            functions: HashMap::new(),
            locals: Vec::new(),
            positional: vec![vec!["dianash".to_string()]],
            opts: ShellOpts::default(),
            suppress_errexit: 0,
            inherited_stdin: None,
            own_history: None,
            pending_input: String::new(),
            source_depth: 0,
            subshell_depth: 0,
            call_depth: 0,
            pending_request: None,
            started: None,
            is_root: true,
            last_return: None,
        }
    }

    fn subshell(&self) -> Interp {
        Interp {
            session: self.session,
            variables: self.variables.clone(),
            exported: self.exported.clone(),
            functions: self.functions.clone(),
            locals: Vec::new(),
            positional: self.positional.clone(),
            opts: self.opts,
            suppress_errexit: self.suppress_errexit,
            inherited_stdin: None,
            own_history: Some(History::default()),
            pending_input: String::new(),
            source_depth: self.source_depth,
            subshell_depth: self.subshell_depth + 1,
            call_depth: self.call_depth,
            pending_request: None,
            started: self.started,
            is_root: false,
            last_return: None,
        }
    }

    pub fn awaiting(&self) -> bool {
        !self.pending_input.is_empty()
    }

    pub fn last_status(&self) -> i32 {
        self.variable("?").parse().unwrap_or(0)
    }

    pub fn variable(&self, name: &str) -> &str {
        self.variables.get(name).map_or("", String::as_str)
    }

    pub fn all_variables(&self) -> impl Iterator<Item = (&String, &String)> {
        self.variables.iter()
    }

    pub fn variable_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.variables.keys().filter(|k| k.as_str() != "?").cloned().collect();
        names.sort();
        names
    }

    pub fn function_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.functions.keys().cloned().collect();
        names.sort();
        names
    }

    pub fn exported_variables(&self) -> HashMap<String, String> {
        self.exported.iter().map(|name| (name.clone(), self.variable(name).to_string())).collect()
    }

    pub fn started(&self) -> Option<Instant> {
        self.started
    }

    fn current_frame(&self) -> &[String] {
        self.positional.last().map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn set_positional_args(&mut self, args: &[String]) {
        let argv0 = self.current_frame().first().cloned().unwrap_or_else(|| "dianash".to_string());
        let mut frame = Vec::with_capacity(args.len() + 1);
        frame.push(argv0);
        frame.extend(args.iter().cloned());
        if let Some(top) = self.positional.last_mut() {
            *top = frame;
        } else {
            self.positional.push(frame);
        }
    }

    pub fn push_positional(&mut self, argv0: String, args: Vec<String>) {
        let mut frame = Vec::with_capacity(args.len() + 1);
        frame.push(argv0);
        frame.extend(args);
        self.positional.push(frame);
    }

    pub fn pop_positional(&mut self) {
        if self.positional.len() > 1 {
            self.positional.pop();
        }
    }

    fn history<'a>(&'a mut self, world: &'a mut World) -> Option<&'a mut History> {
        match &mut self.own_history {
            Some(history) => Some(history),
            None => world.session_mut(self.session).map(|s| &mut s.history),
        }
    }

    fn table(&self, world: &World) -> Arc<Table> {
        world.session(self.session).map(|s| s.table.clone()).unwrap_or_else(Table::builtins)
    }

    /// One simple command, no assignment or redirection, a literal name the table marks read-only.
    pub fn is_read_only(&self, table: &Table, raw: &str) -> bool {
        let trimmed = raw.trim();
        if trimmed.is_empty() || !self.pending_input.is_empty() || trimmed.starts_with('!') {
            return false;
        }
        let Ok(Lexed::Tokens(tokens)) = lexer::tokenize(trimmed) else { return false };
        let Ok(script) = parser::parse(&tokens) else { return false };
        let [Node::AndOr(and_or)] = script.statements.as_slice() else { return false };
        if !and_or.rest.is_empty() || and_or.first.negate || and_or.first.stages.len() != 1 {
            return false;
        }
        let Stage::Simple(simple) = &and_or.first.stages[0] else { return false };
        if !simple.assignments.is_empty() || !simple.redirections.is_empty() || simple.words.is_empty() {
            return false;
        }
        if !simple.words.iter().all(|w| w.parts.iter().all(|p| matches!(p.kind, PartKind::Literal | PartKind::Variable))) {
            return false;
        }
        match simple.words[0].parts.as_slice() {
            [part] if part.kind == PartKind::Literal => !self.functions.contains_key(&part.text) && table.is_read_only(&part.text),
            _ => false,
        }
    }

    /// Runs a line; sourced lines share scope without recording history or `!` expansion.
    pub fn submit_core(&mut self, world: &mut World, raw: &str, interactive: bool) -> (bool, String, Option<Request>) {
        let mut line = raw.to_string();
        if interactive && !world.read_only_context && self.pending_input.is_empty() && line.trim_start().starts_with('!') {
            match self.expand_history(world, line.trim()) {
                Ok(expanded) => line = expanded,
                Err(words) => return (false, format!("Error: {words}"), None),
            }
        }
        let combined = if self.pending_input.is_empty() { line } else { format!("{}\n{}", self.pending_input, line) };
        let tokens = match lexer::tokenize(&combined) {
            Ok(Lexed::Tokens(tokens)) => tokens,
            Ok(Lexed::NeedsMoreInput) => {
                if world.read_only_context {
                    self.pending_input.clear();
                    self.variables.insert("?".to_string(), "1".to_string());
                    return (false, "Error: incomplete command is not allowed in read-only context".to_string(), None);
                }
                self.pending_input = combined;
                return (true, String::new(), None);
            }
            Err(words) => {
                self.pending_input.clear();
                return (false, format!("Error: {words}"), None);
            }
        };
        let script = match parser::parse(&tokens) {
            Ok(script) => script,
            Err(ParseError::Incomplete(_)) => {
                if world.read_only_context {
                    self.pending_input.clear();
                    self.variables.insert("?".to_string(), "1".to_string());
                    return (false, "Error: incomplete command is not allowed in read-only context".to_string(), None);
                }
                self.pending_input = combined;
                return (true, String::new(), None);
            }
            Err(ParseError::Syntax(words)) => {
                self.pending_input.clear();
                return (false, format!("Syntax error: {words}"), None);
            }
        };
        self.pending_input.clear();
        let final_text = combined.trim().to_string();
        if final_text.is_empty() {
            return (false, String::new(), None);
        }
        if interactive && !world.read_only_context {
            if let Some(history) = self.history(world) {
                history.add(&final_text);
            }
        }
        if self.is_root {
            self.started = Some(Instant::now());
        }
        self.pending_request = None;
        self.last_return = None;
        let mut sink = Sink::combined();
        match self.statement_list(world, &script, &mut sink) {
            Ok(_) | Err(Flow::Break(_)) => {}
            Err(Flow::Return(code)) => {
                self.variables.insert("?".to_string(), code.to_string());
                self.last_return = Some(code);
            }
            Err(Flow::ErrExit(code)) => {
                self.variables.insert("?".to_string(), code.to_string());
            }
            Err(Flow::Continue(_)) => self.pending_request = Some(Request::Continue),
            Err(Flow::Interrupted) if !self.is_root || self.source_depth > 0 => {}
            Err(Flow::Interrupted) => {
                world.cancel.store(false, std::sync::atomic::Ordering::Relaxed);
                self.variables.insert("?".to_string(), INTERRUPTED_STATUS.to_string());
                if !sink.combined.is_empty() && !sink.combined.ends_with('\n') {
                    sink.combined.push('\n');
                }
                sink.combined.push_str("^C");
            }
            Err(Flow::Error(words)) => {
                if !sink.combined.is_empty() && !sink.combined.ends_with('\n') {
                    sink.combined.push('\n');
                }
                sink.combined.push_str("Error: ");
                sink.combined.push_str(&words);
            }
        }
        if sink.combined.ends_with('\n') {
            sink.combined.pop();
        }
        (false, sink.combined, self.pending_request.clone())
    }

    fn expand_history(&mut self, world: &mut World, trimmed: &str) -> Result<String, String> {
        let entries: Vec<String> = self.history(world).map(|h| h.entries().to_vec()).unwrap_or_default();
        if trimmed == "!!" {
            return entries.last().cloned().ok_or_else(|| "History is empty - nothing to repeat.".to_string());
        }
        if trimmed.chars().count() > 1 {
            if let Ok(index) = trimmed[1..].trim().parse::<i32>() {
                if index < 1 || index as usize > entries.len() {
                    return Err(format!("No history entry {index}."));
                }
                return Ok(entries[index as usize - 1].clone());
            }
        }
        Ok(trimmed.to_string())
    }
}
