//! Shell interpreter: expansion, redirections, pipelines, control flow, functions, options, and globbing.

use crate::abi::{RESOLVE_READ, RESOLVE_WRITE};
use crate::ast::*;
use crate::builtins;
use crate::host;
use crate::lexer::{self, Lexed};
use crate::parser::{self, ParseError};
use crate::shell::{History, Request, World};
use crate::table::{Kind, Table};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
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

    fn statement_list(&mut self, world: &mut World, list: &StatementList, sink: &mut Sink) -> Exec<i32> {
        let mut exit = 0;
        for statement in &list.statements {
            self.check_cancel(world)?;
            exit = self.statement(world, statement, sink)?;
            if exit != 0 && self.opts.errexit && self.suppress_errexit == 0 {
                return Err(Flow::ErrExit(exit));
            }
        }
        Ok(exit)
    }

    fn statement(&mut self, world: &mut World, node: &Node, sink: &mut Sink) -> Exec<i32> {
        match node {
            Node::AndOr(list) => self.and_or(world, list, sink),
            Node::If { branches, else_body } => {
                for (condition, body) in branches {
                    self.suppress_errexit += 1;
                    let cond = self.statement_list(world, condition, sink);
                    self.suppress_errexit -= 1;
                    if cond? == 0 {
                        return self.statement_list(world, body, sink);
                    }
                }
                match else_body {
                    Some(body) => self.statement_list(world, body, sink),
                    None => {
                        self.variables.insert("?".to_string(), "0".to_string());
                        Ok(0)
                    }
                }
            }
            Node::For { var, items, body } => {
                if world.read_only_context {
                    return Err(Flow::Error("for loop variable assignment is not allowed in read-only context".to_string()));
                }
                let mut exit = 0;
                let mut values = Vec::new();
                for word in items {
                    values.extend(self.expand_word(world, word)?);
                }
                for value in values {
                    self.check_timeout(world)?;
                    self.variables.insert(var.clone(), value);
                    match self.run_loop_body(world, body, sink)? {
                        Some(code) => exit = code,
                        None => break,
                    }
                }
                self.variables.insert("?".to_string(), exit.to_string());
                Ok(exit)
            }
            Node::While { condition, body, until } => {
                let mut exit = 0;
                loop {
                    self.check_timeout(world)?;
                    self.suppress_errexit += 1;
                    let code = self.statement_list(world, condition, sink);
                    self.suppress_errexit -= 1;
                    let code = code?;
                    let run = if *until { code != 0 } else { code == 0 };
                    if !run {
                        break;
                    }
                    match self.run_loop_body(world, body, sink)? {
                        Some(code) => exit = code,
                        None => break,
                    }
                }
                self.variables.insert("?".to_string(), exit.to_string());
                Ok(exit)
            }
            Node::Case { word, arms } => {
                let subject = self.expand_word_single(world, word)?;
                for arm in arms {
                    let mut matched = false;
                    for pat in &arm.patterns {
                        let glob = self.expand_pattern(world, pat)?;
                        if glob_match(&glob, &subject) {
                            matched = true;
                            break;
                        }
                    }
                    if matched {
                        return self.statement_list(world, &arm.body, sink);
                    }
                }
                self.variables.insert("?".to_string(), "0".to_string());
                Ok(0)
            }
            Node::Subshell(list) => self.run_subshell(world, list, sink),
            Node::Group(list) => self.statement_list(world, list, sink),
            Node::FunctionDef { name, body } => {
                if world.read_only_context {
                    return Err(Flow::Error("function definition is not allowed in read-only context".to_string()));
                }
                self.functions.insert(name.clone(), (**body).clone());
                self.variables.insert("?".to_string(), "0".to_string());
                Ok(0)
            }
            Node::Break(n) => Err(Flow::Break(*n)),
            Node::Continue(n) => Err(Flow::Continue(*n)),
        }
    }

    fn run_loop_body(&mut self, world: &mut World, body: &StatementList, sink: &mut Sink) -> Exec<Option<i32>> {
        match self.statement_list(world, body, sink) {
            Ok(code) => Ok(Some(code)),
            Err(Flow::Continue(n)) if n <= 1 => Ok(Some(0)),
            Err(Flow::Continue(n)) => Err(Flow::Continue(n - 1)),
            Err(Flow::Break(n)) if n <= 1 => Ok(None),
            Err(Flow::Break(n)) => Err(Flow::Break(n - 1)),
            Err(e) => Err(e),
        }
    }

    fn run_subshell(&mut self, world: &mut World, list: &StatementList, sink: &mut Sink) -> Exec<i32> {
        if self.subshell_depth >= MAX_SUBSHELL_DEPTH {
            self.variables.insert("?".to_string(), "1".to_string());
            return Err(Flow::Error(format!("Too many nested subshells (>{MAX_SUBSHELL_DEPTH}).")));
        }
        self.check_timeout(world)?;
        let saved_cwd = world.cwd(self.session);
        let mut sub = self.subshell();
        sub.inherited_stdin = self.inherited_stdin.take();
        let mut sub_sink = if sink.split { Sink::split() } else { Sink::combined() };
        let res = sub.statement_list(world, list, &mut sub_sink);
        if let Some(s) = world.session_mut(self.session) {
            s.cwd = saved_cwd;
        }
        if sink.split {
            sink.push_out(sub_sink.out.trim_end_matches('\n'));
            sink.push_err(sub_sink.err.trim_end_matches('\n'));
        } else if !sub_sink.combined.is_empty() {
            sink.combined.push_str(&sub_sink.combined);
        }
        let code = match res {
            Ok(c) => c,
            Err(Flow::Return(c)) | Err(Flow::ErrExit(c)) => c,
            Err(Flow::Break(_)) | Err(Flow::Continue(_)) => 0,
            Err(Flow::Interrupted) => return Err(Flow::Interrupted),
            Err(Flow::Error(e)) => return Err(Flow::Error(e)),
        };
        self.variables.insert("?".to_string(), code.to_string());
        Ok(code)
    }

    fn and_or(&mut self, world: &mut World, list: &AndOrList, sink: &mut Sink) -> Exec<i32> {
        let has_rest = !list.rest.is_empty();
        if has_rest {
            self.suppress_errexit += 1;
        }
        let first = self.pipeline(world, &list.first, sink);
        if has_rest {
            self.suppress_errexit -= 1;
        }
        let mut exit = first?;
        let last_idx = list.rest.len().saturating_sub(1);
        for (idx, (kind, pipeline)) in list.rest.iter().enumerate() {
            if (*kind == AndOr::And && exit != 0) || (*kind == AndOr::Or && exit == 0) {
                continue;
            }
            self.check_cancel(world)?;
            let is_lhs = idx < last_idx;
            if is_lhs {
                self.suppress_errexit += 1;
            }
            let next = self.pipeline(world, pipeline, sink);
            if is_lhs {
                self.suppress_errexit -= 1;
            }
            exit = next?;
        }
        Ok(exit)
    }

    pub(crate) fn check_cancel(&self, world: &World) -> Exec<()> {
        if world.cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Flow::Interrupted);
        }
        Ok(())
    }

    pub(crate) fn check_timeout(&self, world: &World) -> Exec<()> {
        self.check_cancel(world)?;
        if self.started.is_some_and(|started| started.elapsed() > world.config.budget) {
            return Err(Flow::Error(format!(
                "Loop exceeded the {}-second safety timeout - aborting rather than hanging the console.",
                world.config.budget.as_secs_f64().round()
            )));
        }
        Ok(())
    }

    fn pipeline(&mut self, world: &mut World, pipeline: &Pipeline, sink: &mut Sink) -> Exec<i32> {
        let mut stdin: Option<String> = self.inherited_stdin.take();
        let mut stage_output = String::new();
        let mut code = 0;
        let mut pipefail_code = 0;
        let last_index = pipeline.stages.len().saturating_sub(1);
        if pipeline.negate {
            self.suppress_errexit += 1;
        }
        let mut loop_err: Option<Flow> = None;
        for (idx, stage) in pipeline.stages.iter().enumerate() {
            if let Err(e) = self.check_cancel(world) {
                loop_err = Some(e);
                break;
            }
            let res = match stage {
                Stage::Simple(simple) => self.simple_command(world, simple, stdin.take()),
                Stage::Compound { node, redirections } => self.compound_stage(world, node, redirections, stdin.take()),
            };
            let (out, errors, st) = match res {
                Ok(v) => v,
                Err(e) => {
                    loop_err = Some(e);
                    break;
                }
            };
            if let Err(e) = self.check_cancel(world) {
                loop_err = Some(e);
                break;
            }
            stage_output = out;
            code = st;
            if code != 0 {
                pipefail_code = code;
            }
            let pipe_both = idx < last_index && pipeline.pipe_stderr.get(idx).copied().unwrap_or(false);
            if pipe_both {
                let mut combined = stage_output.clone();
                if !errors.is_empty() {
                    if !combined.is_empty() && !combined.ends_with('\n') {
                        combined.push('\n');
                    }
                    combined.push_str(errors.trim_end_matches('\n'));
                }
                stdin = Some(combined);
            } else {
                if !errors.is_empty() {
                    sink.push_err(&errors);
                }
                if idx < last_index {
                    stdin = Some(stage_output.clone());
                }
            }
        }
        if pipeline.negate {
            self.suppress_errexit -= 1;
        }
        if let Some(e) = loop_err {
            return Err(e);
        }
        if self.opts.pipefail && pipefail_code != 0 {
            code = pipefail_code;
        }
        if pipeline.negate {
            code = if code == 0 { 1 } else { 0 };
        }
        self.variables.insert("?".to_string(), code.to_string());
        if !stage_output.is_empty() {
            sink.push_out(&stage_output);
        }
        Ok(code)
    }

    fn compound_stage(&mut self, world: &mut World, node: &Node, redirections: &[Redirection], stdin: Option<String>) -> Exec<(String, String, i32)> {
        let (stage_stdin, fd1, fd2) = self.resolve_redirections(world, redirections, stdin)?;
        let prev_stdin = self.inherited_stdin.take();
        self.inherited_stdin = stage_stdin;
        let mut sub_sink = Sink::split();
        let res = self.statement(world, node, &mut sub_sink);
        self.inherited_stdin = prev_stdin;
        let status = res?;
        let out = sub_sink.out.trim_end_matches('\n').to_string();
        let err = sub_sink.err.trim_end_matches('\n').to_string();
        self.apply_destinations(out, err, status, fd1, fd2)
    }

    fn resolve_redirections(&mut self, world: &mut World, redirections: &[Redirection], mut stdin: Option<String>) -> Exec<(Option<String>, Dest, Dest)> {
        let mut fd1 = Dest::Stdout;
        let mut fd2 = Dest::Stderr;
        let cwd = world.cwd(self.session);
        for redirection in redirections {
            let writes_file = matches!(
                redirection.kind,
                RedirectKind::Truncate
                    | RedirectKind::Append
                    | RedirectKind::ErrTruncate
                    | RedirectKind::ErrAppend
                    | RedirectKind::BothTruncate
                    | RedirectKind::BothAppend
            );
            if world.read_only_context && writes_file {
                return Err(Flow::Error("output redirection is not allowed in read-only context".to_string()));
            }
            match redirection.kind {
                RedirectKind::ErrToOut => {
                    fd2 = fd1.clone();
                    continue;
                }
                RedirectKind::OutToErr => {
                    fd1 = fd2.clone();
                    continue;
                }
                RedirectKind::HereString => {
                    let value = self.expand_word_single(world, &redirection.target)?;
                    stdin = Some(value);
                    continue;
                }
                _ => {}
            }
            let target = self.expand_word_single(world, &redirection.target)?;
            if target == "/dev/null" {
                match redirection.kind {
                    RedirectKind::Input => stdin = Some(String::new()),
                    RedirectKind::Truncate | RedirectKind::Append => fd1 = Dest::DevNull,
                    RedirectKind::ErrTruncate | RedirectKind::ErrAppend => fd2 = Dest::DevNull,
                    RedirectKind::BothTruncate | RedirectKind::BothAppend => {
                        fd1 = Dest::DevNull;
                        fd2 = Dest::DevNull;
                    }
                    _ => {}
                }
                continue;
            }
            let flags = if redirection.kind == RedirectKind::Input { RESOLVE_READ } else { RESOLVE_WRITE };
            let (inside, resolved) = world.sandbox.resolve_from(&target, &cwd, flags);
            if !inside {
                return Err(Flow::Error(world.sandbox.outside(&target)));
            }
            match redirection.kind {
                RedirectKind::Input => stdin = Some(read_text_capped(&resolved, host::MAX_OUTPUT_BYTES).map_err(Flow::Error)?),
                RedirectKind::Truncate => fd1 = Dest::File { path: resolved, append: false },
                RedirectKind::Append => fd1 = Dest::File { path: resolved, append: true },
                RedirectKind::ErrTruncate => fd2 = Dest::File { path: resolved, append: false },
                RedirectKind::ErrAppend => fd2 = Dest::File { path: resolved, append: true },
                RedirectKind::BothTruncate => {
                    fd1 = Dest::File { path: resolved.clone(), append: false };
                    fd2 = Dest::File { path: resolved, append: false };
                }
                RedirectKind::BothAppend => {
                    fd1 = Dest::File { path: resolved.clone(), append: true };
                    fd2 = Dest::File { path: resolved, append: true };
                }
                _ => {}
            }
        }
        Ok((stdin, fd1, fd2))
    }

    fn apply_destinations(&self, out: String, err: String, status: i32, fd1: Dest, fd2: Dest) -> Exec<(String, String, i32)> {
        let mut visible_out = String::new();
        let mut visible_err = String::new();
        let append_stream = |dst: &mut String, src: &str| {
            if src.is_empty() {
                return;
            }
            if !dst.is_empty() && !dst.ends_with('\n') {
                dst.push('\n');
            }
            dst.push_str(src);
        };
        if let (Dest::File { path: p1, append: a1 }, Dest::File { path: p2, append: _ }) = (&fd1, &fd2) {
            if p1 == p2 {
                let mut merged = String::new();
                append_stream(&mut merged, out.trim_end_matches('\n'));
                append_stream(&mut merged, err.trim_end_matches('\n'));
                let content = if merged.is_empty() { String::new() } else { format!("{merged}\n") };
                write_text(p1, &content, *a1).map_err(Flow::Error)?;
                return Ok((visible_out, visible_err, status));
            }
        }
        match fd1 {
            Dest::Stdout => append_stream(&mut visible_out, &out),
            Dest::Stderr => append_stream(&mut visible_err, &out),
            Dest::DevNull => {}
            Dest::File { path, append } => {
                let content = if out.is_empty() { String::new() } else { format!("{out}\n") };
                write_text(&path, &content, append).map_err(Flow::Error)?;
            }
        }
        match fd2 {
            Dest::Stdout => append_stream(&mut visible_out, err.trim_end_matches('\n')),
            Dest::Stderr => append_stream(&mut visible_err, &err),
            Dest::DevNull => {}
            Dest::File { path, append } => {
                let trimmed = err.trim_end_matches('\n');
                let content = if trimmed.is_empty() { String::new() } else { format!("{trimmed}\n") };
                write_text(&path, &content, append).map_err(Flow::Error)?;
            }
        }
        Ok((visible_out, visible_err, status))
    }

    fn simple_command(&mut self, world: &mut World, command: &SimpleCommand, stdin: Option<String>) -> Exec<(String, String, i32)> {
        if !command.assignments.is_empty() && world.read_only_context {
            return Err(Flow::Error("variable assignment is not allowed in read-only context".to_string()));
        }
        for assignment in &command.assignments {
            let value = self.expand_word_single(world, &assignment.value)?;
            self.variables.insert(assignment.name.clone(), value);
        }
        let (stdin, fd1, fd2) = self.resolve_redirections(world, &command.redirections, stdin)?;
        if command.words.is_empty() {
            return self.apply_destinations(String::new(), String::new(), 0, fd1, fd2);
        }
        let mut args = Vec::new();
        for word in &command.words {
            args.extend(self.expand_word(world, word)?);
        }
        if args.is_empty() {
            return self.apply_destinations(String::new(), String::new(), 0, fd1, fd2);
        }
        let trace_line = if self.opts.xtrace { Some(format!("+ {}", args.join(" "))) } else { None };
        let name = args[0].clone();
        let mut outcome = self.dispatch(world, &name, &args, stdin)?;
        if let Some(trace) = trace_line {
            if outcome.errors.is_empty() {
                outcome.errors = trace;
            } else {
                outcome.errors = format!("{trace}\n{}", outcome.errors);
            }
        }
        if outcome.request.is_some() {
            self.pending_request = outcome.request;
        }
        self.apply_destinations(outcome.output, outcome.errors, outcome.status, fd1, fd2)
    }

    fn dispatch(&mut self, world: &mut World, name: &str, args: &[String], stdin: Option<String>) -> Exec<Outcome> {
        self.dispatch_as(world, name, args, stdin, false)
    }

    fn dispatch_as(&mut self, world: &mut World, name: &str, args: &[String], stdin: Option<String>, as_itself: bool) -> Exec<Outcome> {
        let lower = name.to_lowercase();
        let table = self.table(world);
        match lower.as_str() {
            "help" => return Ok(Outcome::ok(builtins::help(&table))),
            "man" => return Ok(builtins::man(&table, args)),
            "export" => return Ok(self.bind_vars(world, "export", &args[1..], true)),
            "unset" => {
                if world.read_only_context {
                    return Ok(Outcome::fail("unset: command is not allowed in read-only context"));
                }
                let mut errors = Vec::new();
                let mut status = 0;
                for arg in &args[1..] {
                    if !parser::is_identifier(arg) {
                        errors.push(format!("unset: '{arg}': not a valid identifier"));
                        status = 1;
                        continue;
                    }
                    self.variables.remove(arg);
                    self.exported.remove(arg);
                    self.functions.remove(arg);
                }
                return Ok(Outcome { output: String::new(), errors: errors.join("\n"), status, request: None });
            }
            "local" => {
                if !world.read_only_context && (self.call_depth == 0 || self.locals.is_empty()) {
                    return Ok(Outcome::fail("local: can only be used in a function"));
                }
                return Ok(self.bind_vars(world, "local", &args[1..], false));
            }
            "return" => {
                if self.call_depth == 0 && self.source_depth == 0 {
                    return Ok(Outcome::fail("return: can only 'return' from a function or sourced script"));
                }
                let code = match args.get(1) {
                    None => self.last_status(),
                    Some(raw) => match raw.trim().parse::<i32>() {
                        Ok(n) => n,
                        Err(_) => return Ok(Outcome::fail(format!("return: {raw}: numeric argument required"))),
                    },
                };
                return Err(Flow::Return(code));
            }
            "source" | "." => {
                if world.read_only_context {
                    return Ok(Outcome::fail(format!("{lower}: command is not allowed in read-only context")));
                }
                return Ok(self.run_script(world, args));
            }
            "which" => return Ok(self.which(&table, args)),
            "command" => return self.run_as_itself(world, &table, args, stdin),
            "trust" => {
                if world.read_only_context {
                    return Ok(Outcome::fail("trust: command is not allowed in read-only context"));
                }
                return Ok(self.trust(world, args));
            }
            _ => {}
        }
        if !as_itself {
            if let Some(body) = self.functions.get(name).cloned() {
                return self.call_function(world, &body, &args[1..], stdin);
            }
        }
        let canonical = if as_itself { lower.clone() } else { table.canonical(&lower) };
        let Some(entry) = table.find(&canonical) else {
            let names: Vec<&str> = table.entries().iter().map(|e| e.name.as_str()).collect();
            return Ok(Outcome::fail(format!("Unknown command '{canonical}'.{} Type 'help' for a list.", emusen_suggest::hint(&canonical, &names, 2))));
        };
        if world.read_only_context && !entry.read_only {
            return Ok(Outcome::fail(format!("{canonical}: command is not allowed in read-only context")));
        }
        let outcome = match entry.kind {
            Kind::Builtin(builtin) => builtins::run(builtin, self, world, args, stdin.as_deref()),
            Kind::Host(registration) => host::run(self, world, registration, &canonical, args, stdin.as_deref()),
            Kind::Module(index) => host::run_module(self, world, index, &canonical, args, stdin.as_deref()),
            Kind::Program(index) => {
                let program = world.programs[index].clone();
                crate::program::run(self, world, &program, args, stdin.as_deref())
            }
        };
        Ok(outcome.unwrap_or_else(|words| Outcome::fail(format!("Error: {words}"))))
    }

    fn bind_vars(&mut self, world: &World, cmd: &str, items: &[String], is_export: bool) -> Outcome {
        if world.read_only_context {
            return Outcome::fail(format!("{cmd}: command is not allowed in read-only context"));
        }
        let mut errors = Vec::new();
        let mut status = 0;
        for arg in items {
            let (var_name, val) = match arg.find('=') {
                Some(eq) => (&arg[..eq], Some(&arg[eq + 1..])),
                None => (arg.as_str(), None),
            };
            if !parser::is_identifier(var_name) {
                errors.push(format!("{cmd}: '{arg}': not a valid identifier"));
                status = 1;
                continue;
            }
            if is_export {
                match val {
                    Some(v) => {
                        self.variables.insert(var_name.to_string(), v.to_string());
                    }
                    None => {
                        self.variables.entry(var_name.to_string()).or_default();
                    }
                }
                self.exported.insert(var_name.to_string());
            } else {
                if let Some(frame) = self.locals.last_mut() {
                    frame.entry(var_name.to_string()).or_insert_with(|| self.variables.get(var_name).cloned());
                }
                if let Some(v) = val {
                    self.variables.insert(var_name.to_string(), v.to_string());
                }
            }
        }
        Outcome { output: String::new(), errors: errors.join("\n"), status, request: None }
    }

    fn call_function(&mut self, world: &mut World, body: &Node, args: &[String], stdin: Option<String>) -> Exec<Outcome> {
        if self.call_depth >= MAX_CALL_DEPTH {
            self.variables.insert("?".to_string(), "1".to_string());
            return Err(Flow::Error(format!("Too many nested function calls (>{MAX_CALL_DEPTH}).")));
        }
        self.check_timeout(world)?;
        let argv0 = self.current_frame().first().cloned().unwrap_or_else(|| "dianash".to_string());
        self.push_positional(argv0, args.to_vec());
        self.locals.push(HashMap::new());
        self.call_depth += 1;
        let prev_stdin = self.inherited_stdin.take();
        self.inherited_stdin = stdin;
        let mut sink = Sink::split();
        let res = self.statement(world, body, &mut sink);
        self.inherited_stdin = prev_stdin;
        self.call_depth -= 1;
        self.pop_positional();
        if let Some(saved) = self.locals.pop() {
            for (name, old) in saved {
                match old {
                    Some(v) => {
                        self.variables.insert(name, v);
                    }
                    None => {
                        self.variables.remove(&name);
                    }
                }
            }
        }
        let status = match res {
            Ok(code) => code,
            Err(Flow::Return(code)) => code,
            Err(e) => return Err(e),
        };
        let out = sink.out.trim_end_matches('\n').to_string();
        let err = sink.err.trim_end_matches('\n').to_string();
        Ok(Outcome { output: out, errors: err, status, request: self.pending_request.take() })
    }

    fn answered_by_shell(table: &Table, lower: &str) -> bool {
        LANGUAGE.contains(&lower) || table.find(lower).is_some_and(|e| matches!(e.kind, Kind::Builtin(_)))
    }

    fn which(&self, table: &Table, args: &[String]) -> Outcome {
        if args.len() < 2 {
            return Outcome::fail("which: usage: which <name>...");
        }
        let mut lines = Vec::new();
        let mut status = 0;
        for name in &args[1..] {
            let lower = name.to_lowercase();
            if self.functions.contains_key(name) {
                lines.push(format!("{name}: shell function"));
            } else if Self::answered_by_shell(table, &lower) {
                lines.push(format!("{name}: shell builtin"));
            } else if let Some(target) = table.alias_of(&lower) {
                lines.push(format!("{name}: alias for {target}"));
            } else if table.find(&lower).is_some() {
                lines.push(format!("{name}: command"));
            } else {
                lines.push(format!("which: no {name}"));
                status = 1;
            }
        }
        Outcome { output: lines.join("\n"), errors: String::new(), status, request: None }
    }

    fn run_as_itself(&mut self, world: &mut World, table: &Table, args: &[String], stdin: Option<String>) -> Exec<Outcome> {
        const USAGE: &str = "command: usage: command [-v] <name> [args...]";
        if args.len() < 2 {
            return Ok(Outcome::fail(USAGE));
        }
        if args[1] != "-v" {
            return self.dispatch_as(world, &args[1], &args[1..], stdin, true);
        }
        if args.len() < 3 {
            return Ok(Outcome::fail(USAGE));
        }
        let found: Vec<&String> = args[2..]
            .iter()
            .filter(|n| {
                let lower = n.to_lowercase();
                self.functions.contains_key(n.as_str()) || Self::answered_by_shell(table, &lower) || table.alias_of(&lower).is_some() || table.find(&lower).is_some()
            })
            .collect();
        let status = if found.len() == args.len() - 2 { 0 } else { 1 };
        Ok(Outcome { output: found.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"), errors: String::new(), status, request: None })
    }

    pub(crate) fn at_prompt(&self) -> bool {
        self.source_depth == 0 && self.is_root
    }

    fn trust(&self, world: &World, args: &[String]) -> Outcome {
        if args.len() < 2 {
            return Outcome::fail("trust: usage: trust <path>");
        }
        if self.source_depth > 0 || !self.is_root {
            return Outcome::fail("trust: a module is approved at the prompt, not by a script");
        }
        let cwd = world.cwd(self.session);
        let (inside, resolved) = world.sandbox.resolve_from(&args[1], &cwd, RESOLVE_READ);
        if !inside {
            return Outcome::fail(format!("trust: {}", world.sandbox.outside(&args[1])));
        }
        if !emusen_galaxia::files::file_exists(&resolved) {
            return Outcome::fail(format!("trust: no such file: {}", args[1]));
        }
        let bytes = match std::fs::read(&resolved) {
            Ok(bytes) => bytes,
            Err(e) => return Outcome::fail(format!("Error: {}: {}", resolved, e)),
        };
        use sha2::{Digest, Sha256};
        let hash: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        let store = emusen_galaxia::tree::tree().config().join("dianash");
        let _ = std::fs::create_dir_all(&store);
        let file = store.join("trusted");
        if let Err(words) = write_text(&file.to_string_lossy(), &format!("{hash}  {resolved}\n"), true) {
            return Outcome::fail(format!("Error: {words}"));
        }
        Outcome::ok(format!("trust: approved {} (sha256 {hash})", args[1]))
    }

    /// Runs a script file in the current scope, passing `args[2..]` on the positional stack.
    fn run_script(&mut self, world: &mut World, args: &[String]) -> Outcome {
        let name = &args[0];
        if args.len() < 2 {
            return Outcome::fail(format!("{name}: usage: {name} <path>"));
        }
        if self.source_depth >= MAX_SOURCE_DEPTH {
            return Outcome::fail(format!("{name}: too many nested source calls (>{MAX_SOURCE_DEPTH}) - probably a self-referential script."));
        }
        let requested = &args[1];
        let cwd = world.cwd(self.session);
        let (inside, resolved) = world.sandbox.resolve_from(requested, &cwd, RESOLVE_READ);
        if !inside {
            return Outcome::fail(format!("{name}: {}", world.sandbox.outside(requested)));
        }
        if !emusen_galaxia::files::file_exists(&resolved) {
            return Outcome::fail(format!("{name}: no such file: {requested}"));
        }
        let lines = match read_text_capped(&resolved, host::MAX_OUTPUT_BYTES).map(|t| t.lines().map(str::to_string).collect::<Vec<_>>()) {
            Ok(lines) => lines,
            Err(words) => return Outcome::fail(format!("{name}: {words}")),
        };
        let mut out = String::new();
        let mut request = None;
        let mut ran_any = false;
        let mut failed_eof = false;
        let mut returned: Option<i32> = None;
        let script_args = if args.len() > 2 {
            args[2..].to_vec()
        } else {
            self.current_frame().get(1..).map(|s| s.to_vec()).unwrap_or_default()
        };
        self.push_positional(requested.clone(), script_args);
        self.source_depth += 1;
        for raw in &lines {
            if !self.awaiting() {
                let trimmed = raw.trim_start();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
            }
            let (needs_more, output, action) = self.submit_core(world, raw, false);
            if world.cancel.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            if needs_more {
                continue;
            }
            ran_any = true;
            if !output.is_empty() {
                out.push_str(&output);
                out.push('\n');
            }
            if let Some(code) = self.last_return.take() {
                returned = Some(code);
                break;
            }
            if action.is_some() {
                request = action;
                break;
            }
            if self.opts.errexit && self.suppress_errexit == 0 && self.last_status() != 0 {
                break;
            }
        }
        self.source_depth -= 1;
        self.pop_positional();
        if self.awaiting() {
            self.pending_input.clear();
            out.push_str(&format!("{name}: unexpected end of file - unterminated block in {requested}"));
            failed_eof = true;
        }
        if out.ends_with('\n') {
            out.pop();
        }
        let status = if failed_eof {
            1
        } else if let Some(code) = returned {
            code
        } else if ran_any {
            self.last_status()
        } else {
            0
        };
        Outcome { output: out, errors: String::new(), status, request }
    }

    /// Expands a word with brace expansion, tilde expansion, parameter/command/arithmetic expansion, splitting, and globbing.
    fn expand_word(&mut self, world: &mut World, word: &Word) -> Exec<Vec<String>> {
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
    fn expand_word_single(&mut self, world: &mut World, word: &Word) -> Exec<String> {
        let mut w = word.clone();
        expand_tilde(&mut w);
        let mut out = String::new();
        for part in &w.parts {
            out.push_str(&self.expand_part(world, part)?);
        }
        Ok(out)
    }

    /// Expands a `case` pattern word into glob tokens, keeping quoted characters literal.
    fn expand_pattern(&mut self, world: &mut World, word: &Word) -> Exec<Vec<GlobTok>> {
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

    fn lookup_variable(&mut self, name: &str, check_nounset: bool) -> Exec<String> {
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
    fn expand_param(&mut self, world: &mut World, expr: &str) -> Exec<String> {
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

    fn substitute(&mut self, world: &mut World, source: &str) -> Exec<String> {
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

    /// Evaluates `$((...))` using checked `i64` recursive-descent arithmetic.
    fn eval_arithmetic(&mut self, world: &mut World, raw: &str) -> Exec<i64> {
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

/// Linear-time glob token sequence (`*`, `?`, `[...]`, literals).
#[derive(Clone, Debug)]
enum GlobTok {
    Lit(char),
    AnyChar,
    AnySeq,
    Class { negated: bool, ranges: Vec<(char, char)> },
}

fn compile_glob(chars: &[(char, bool)]) -> Vec<GlobTok> {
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
fn glob_match(pattern: &[GlobTok], text: &str) -> bool {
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

fn strip_prefix_glob(value: &str, pat: &[GlobTok], longest: bool) -> String {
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

fn strip_suffix_glob(value: &str, pat: &[GlobTok], longest: bool) -> String {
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

fn has_unquoted_glob(chars: &[(char, bool)]) -> bool {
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
fn expand_glob(world: &World, cwd: &Path, chars: &[(char, bool)]) -> Vec<String> {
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

/// Reads UTF-8 text from `path`, failing cleanly if the file exceeds `cap` bytes.
fn read_text_capped(path: &str, cap: usize) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut bytes = Vec::new();
    file.take((cap as u64).saturating_add(1)).read_to_end(&mut bytes).map_err(|e| format!("{path}: {e}"))?;
    if bytes.len() > cap {
        return Err(format!("{path}: exceeds {cap} byte limit"));
    }
    String::from_utf8(bytes).map_err(|e| format!("{path}: {e}"))
}

/// Writes `text` to `path`, creating or truncating unless `append` is true.
fn write_text(path: &str, text: &str, append: bool) -> Result<(), String> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.create(true);
    if append { options.append(true) } else { options.write(true).truncate(true) };
    options.open(path).and_then(|mut file| file.write_all(text.as_bytes())).map_err(|e| format!("{path}: {e}"))
}
