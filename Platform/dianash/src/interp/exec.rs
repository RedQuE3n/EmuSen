//! Statement, control-flow, pipeline, and redirection execution for the shell interpreter.

use super::glob::glob_match;
use super::{Dest, Exec, Flow, Interp, MAX_SUBSHELL_DEPTH, Sink};
use crate::abi::{RESOLVE_READ, RESOLVE_WRITE};
use crate::ast::*;
use crate::host;
use crate::shell::World;
use std::io::Read;

impl Interp {
    pub(super) fn statement_list(&mut self, world: &mut World, list: &StatementList, sink: &mut Sink) -> Exec<i32> {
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

    pub(super) fn statement(&mut self, world: &mut World, node: &Node, sink: &mut Sink) -> Exec<i32> {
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
}

/// Reads UTF-8 text from `path`, failing cleanly if the file exceeds `cap` bytes.
pub(super) fn read_text_capped(path: &str, cap: usize) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut bytes = Vec::new();
    file.take((cap as u64).saturating_add(1)).read_to_end(&mut bytes).map_err(|e| format!("{path}: {e}"))?;
    if bytes.len() > cap {
        return Err(format!("{path}: exceeds {cap} byte limit"));
    }
    String::from_utf8(bytes).map_err(|e| format!("{path}: {e}"))
}

/// Writes `text` to `path`, creating or truncating unless `append` is true.
pub(super) fn write_text(path: &str, text: &str, append: bool) -> Result<(), String> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.create(true);
    if append { options.append(true) } else { options.write(true).truncate(true) };
    options.open(path).and_then(|mut file| file.write_all(text.as_bytes())).map_err(|e| format!("{path}: {e}"))
}
