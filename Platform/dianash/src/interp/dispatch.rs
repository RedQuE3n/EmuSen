//! Command dispatch, shell language builtins, function invocation, and script sourcing.

use super::exec::{read_text_capped, write_text};
use super::{Exec, Flow, Interp, LANGUAGE, MAX_CALL_DEPTH, MAX_SOURCE_DEPTH, Outcome, Sink};
use crate::abi::RESOLVE_READ;
use crate::ast::Node;
use crate::builtins;
use crate::host;
use crate::parser;
use crate::shell::World;
use crate::table::{Kind, Table};
use std::collections::HashMap;

impl Interp {
    pub(super) fn dispatch(&mut self, world: &mut World, name: &str, args: &[String], stdin: Option<String>) -> Exec<Outcome> {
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
}
