//! Commands as programs (§7): the ones the install ships beside the shell, each described by a manifest
//! `<name>.dianash.json` of kind `program` read without running anything, and run as a process when named. A program
//! is given argv, the previous stage's output or the terminal, the real directory behind the shell's working
//! directory, and the environment with every exported variable and `DIANASH_ROOT`, `DIANASH_USER` and
//! `DIANASH_SHELL`; it is given no service (§7.2). See EmuSen_DianaSh.md §7 and §13.11.

use crate::host::MAX_OUTPUT_BYTES;
use crate::interp::{Interp, Outcome};
use crate::shell::World;
use emusen_galaxia::tree;
use serde_json::Value;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

const PIPE_JOIN_TIMEOUT: Duration = Duration::from_millis(250);

/// Returns true for exported variable names blocked from child process inheritance.
pub(crate) fn is_blocked_env(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.starts_with("LD_") || upper.starts_with("DYLD_") || upper == "IFS" || upper.starts_with("DIANASH_")
}

#[cfg(unix)]
fn kill_process_group(child: &mut Child) {
    unsafe extern "C" {
        fn killpg(pgrp: i32, sig: i32) -> i32;
    }
    const SIGKILL: i32 = 9;
    let pid = child.id() as i32;
    if pid > 0 {
        unsafe { killpg(pid, SIGKILL) };
    }
    let _ = child.kill();
}

#[cfg(not(unix))]
fn kill_process_group(child: &mut Child) {
    let _ = child.kill();
}

/// A shipped program: the command it answers, its usage line, and the file that runs it.
#[derive(Clone, Debug)]
pub struct Program {
    pub name: String,
    pub usage: String,
    pub read_only: bool,
    pub file: String,
}

/// The programs beside the shell, in the order of their manifests' names, read once per process.
pub fn shipped() -> &'static [Program] {
    static SHIPPED: OnceLock<Vec<Program>> = OnceLock::new();
    SHIPPED.get_or_init(|| read(&tree::shell_modules_directory().to_string_lossy()))
}

/// The manifests of kind `program` in a folder whose executable is there too.
pub fn read(folder: &str) -> Vec<Program> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut manifests: Vec<String> = entries.filter_map(|e| e.ok()).map(|e| e.path().to_string_lossy().into_owned()).filter(|p| p.ends_with(".dianash.json")).collect();
    manifests.sort();
    let mut programs = Vec::new();
    for manifest in manifests {
        let Ok(text) = std::fs::read_to_string(&manifest) else { continue };
        let Ok(value) = serde_json::from_str::<Value>(&text) else { continue };
        if value.get("kind").and_then(Value::as_str) != Some("program") {
            continue;
        }
        let Some(file) = value.get("file").and_then(Value::as_str) else { continue };
        let file = Path::new(folder).join(&format!("{file}{}", std::env::consts::EXE_SUFFIX)).to_string_lossy().into_owned();
        if !std::path::Path::new(&file).is_file() {
            continue;
        }
        if let Some(Value::Array(commands)) = value.get("commands") {
            for command in commands {
                let Some(name) = command.get("name").and_then(Value::as_str) else { continue };
                programs.push(Program {
                    name: name.to_string(),
                    usage: command.get("usage").and_then(Value::as_str).unwrap_or("").to_string(),
                    read_only: matches!(command.get("read_only"), Some(Value::Bool(true))),
                    file: file.clone(),
                });
            }
        }
    }
    programs
}

/// Text a program wrote, the line end it closed with dropped, as the shell adds its own.
fn text(bytes: Vec<u8>) -> String {
    let text = String::from_utf8_lossy(&bytes).into_owned();
    text.strip_suffix("\r\n").or_else(|| text.strip_suffix('\n')).map(str::to_string).unwrap_or(text)
}

/// Runs a program: at a terminal, alone, it owns the terminal; otherwise its input and output are the pipeline's.
pub(crate) fn run(interp: &mut Interp, world: &mut World, program: &Program, args: &[String], stdin: Option<&str>) -> Result<Outcome, String> {
    let mut command = Command::new(&program.file);
    command.args(&args[1..]);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::arg0(&mut command, &args[0]);
    command.current_dir(world.cwd(interp.session));
    command.envs(interp.exported_variables().into_iter().filter(|(k, _)| !is_blocked_env(k)));
    command.env("DIANASH_ROOT", world.sandbox.root());
    command.env("DIANASH_USER", world.session(interp.session).map(|s| s.user.clone()).unwrap_or_default());
    command.env("DIANASH_SHELL", crate::shell::version_text());
    let owns_terminal = world.config.interactive && stdin.is_none();
    if owns_terminal {
        command.stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit());
    } else {
        command.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
    }
    let mut child = command.spawn().map_err(|e| format!("{}: {e}", program.name))?;
    let writer = child.stdin.take().map(|mut pipe| {
        let input = stdin.unwrap_or("").to_string();
        let (tx, rx) = mpsc::channel();
        let _ = std::thread::Builder::new().name("dianash-pipe".into()).spawn(move || {
            let _ = pipe.write_all(input.as_bytes());
            let _ = tx.send(());
        });
        rx
    });
    let truncated = Arc::new(AtomicBool::new(false));
    let reader = |pipe: Option<Box<dyn Read + Send>>, truncated: Arc<AtomicBool>| -> Option<Receiver<(Vec<u8>, bool)>> {
        pipe.map(|mut pipe| {
            let (tx, rx) = mpsc::channel();
            let _ = std::thread::Builder::new().name("dianash-pipe".into()).spawn(move || {
                let mut bytes = Vec::new();
                let mut buf = [0u8; 8192];
                let mut hit_cap = false;
                loop {
                    match pipe.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let rem = MAX_OUTPUT_BYTES.saturating_sub(bytes.len());
                            if n > rem {
                                bytes.extend_from_slice(&buf[..rem]);
                                hit_cap = true;
                                truncated.store(true, Ordering::Relaxed);
                                break;
                            }
                            bytes.extend_from_slice(&buf[..n]);
                        }
                    }
                }
                let _ = tx.send((bytes, hit_cap));
            });
            rx
        })
    };
    let out = reader(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>), truncated.clone());
    let err = reader(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>), truncated.clone());
    // A program the player stops, or one past the line's budget, is ended; one that owns the terminal takes Ctrl-C itself.
    let mut killed = false;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        let over = interp.started().is_some_and(|s| s.elapsed() > world.config.budget) && !owns_terminal;
        if world.cancel.load(Ordering::Relaxed) || over || truncated.load(Ordering::Relaxed) {
            killed = true;
            if owns_terminal {
                let _ = child.kill();
            } else {
                kill_process_group(&mut child);
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    if let Some(rx) = writer {
        let _ = if killed { rx.recv_timeout(PIPE_JOIN_TIMEOUT).ok() } else { rx.recv().ok() };
    }
    let collect = |rx: Option<Receiver<(Vec<u8>, bool)>>| -> (Vec<u8>, bool) {
        let Some(rx) = rx else { return (Vec::new(), false) };
        let res = if killed { rx.recv_timeout(PIPE_JOIN_TIMEOUT).ok() } else { rx.recv().ok() };
        res.unwrap_or_default()
    };
    let (out_bytes, out_trunc) = collect(out);
    let (err_bytes, err_trunc) = collect(err);
    if out_trunc || err_trunc || truncated.load(Ordering::Relaxed) {
        return Err(format!("{}: output exceeded {MAX_OUTPUT_BYTES} byte limit (truncated)", program.name));
    }
    let output = text(out_bytes);
    let errors = String::from_utf8_lossy(&err_bytes).into_owned();
    Ok(Outcome { output, errors, status: exit_status(status), request: None })
}

/// The exit status as `$?` gives it: the code, or 128 and the signal that ended it, as Unix shells give.
fn exit_status(status: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return 128 + signal;
    }
    status.code().unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::{Config, Shell};
    use std::time::Instant;

    #[test]
    fn blocked_env_names_are_scrubbed() {
        for blocked in ["LD_PRELOAD", "ld_library_path", "DYLD_INSERT_LIBRARIES", "IFS", "ifs", "DIANASH_ROOT", "dianash_custom"] {
            assert!(is_blocked_env(blocked), "{blocked}");
        }
        for allowed in ["PATH", "HOME", "FOO", "MY_VAR"] {
            assert!(!is_blocked_env(allowed), "{allowed}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn program_strips_blocked_env_kills_process_group_and_caps_output() {
        let dir = std::env::temp_dir().join(format!("dianash-prog-sec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut sh = Shell::new(Config { sessions: false, interactive: false, root: Some(dir.to_string_lossy().into_owned()), budget: Duration::from_millis(100) });
        sh.submit(0, "export LD_PRELOAD=/evil.so DYLD_INSERT_LIBRARIES=/evil.dylib IFS=: DIANASH_ROOT=/evil SAFE_VAR=ok").unwrap();

        let prog = Program { name: "sh".into(), usage: String::new(), read_only: true, file: "/bin/sh".into() };
        let interp = sh.interps.get_mut(&1).unwrap();
        let env_args = vec!["sh".into(), "-c".into(), "printf '%s|%s|%s|%s' \"$LD_PRELOAD\" \"$DYLD_INSERT_LIBRARIES\" \"$SAFE_VAR\" \"$DIANASH_ROOT\"".into()];
        let out = run(interp, &mut sh.world, &prog, &env_args, None).unwrap();
        assert_eq!(out.output, format!("||ok|{}", dir.to_string_lossy()));

        let start = Instant::now();
        sh.submit(0, "true").unwrap();
        let interp = sh.interps.get_mut(&1).unwrap();
        let hang_args = vec!["sh".into(), "-c".into(), "sleep 30 & sleep 30".into()];
        let _ = run(interp, &mut sh.world, &prog, &hang_args, None).unwrap();
        assert!(start.elapsed() < Duration::from_secs(2), "hung for {:?}", start.elapsed());

        sh.world.config.budget = Duration::from_secs(10);
        sh.submit(0, "true").unwrap();
        let interp = sh.interps.get_mut(&1).unwrap();
        let big_args = vec!["sh".into(), "-c".into(), "dd if=/dev/zero bs=65536 count=280 2>/dev/null".into()];
        let err = run(interp, &mut sh.world, &prog, &big_args, None).err().unwrap();
        assert!(err.contains("output exceeded"), "{err}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
