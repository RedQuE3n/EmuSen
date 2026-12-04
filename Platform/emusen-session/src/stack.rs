//! DianaSh `stack` command: live diagnostics, thread/lock state, flight recorder, dumps, watch, and selftest.

use dianash_module::{Answer, Call};
use emusen_galaxia::diag::{self, DiagServiceV1, DiagSnapshot, SelfTestReport};
use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

const USAGE: &str = "Usage: stack [status|threads|locks|events [<n>] [--sub <name>]|dump [<path>]|watch [<ms>] [--count <n>]|selftest] [--json]";
const MAX_SYMLINK_HOPS: usize = 40;

struct DiagClient {
    table: Option<&'static DiagServiceV1>,
}

impl DiagClient {
    fn from_call(call: &Call) -> Self {
        let table = call
            .service(diag::DIAG_SERVICE, diag::DIAG_SERVICE_MAJOR)
            .and_then(|ptr| {
                let raw = ptr.cast::<DiagServiceV1>();
                let t = unsafe { &*raw };
                (t.size as usize >= std::mem::size_of::<DiagServiceV1>()).then_some(t)
            });
        Self { table }
    }

    fn direct() -> Self {
        Self { table: None }
    }

    fn query_service(mut ask: impl FnMut(*mut u8, usize) -> i64) -> Result<String, String> {
        let needed = ask(std::ptr::null_mut(), 0);
        if needed < 0 {
            return Err(format!("emusen.diag service returned status {needed}"));
        }
        let mut buf = vec![0u8; needed as usize];
        let written = ask(buf.as_mut_ptr(), buf.len());
        if written < 0 {
            return Err(format!("emusen.diag service returned status {written}"));
        }
        buf.truncate((written as usize).min(buf.len()));
        String::from_utf8(buf).map_err(|e| format!("emusen.diag returned invalid UTF-8: {e}"))
    }

    fn snapshot(&self) -> Result<DiagSnapshot, String> {
        if let Some(table) = self.table {
            let text = Self::query_service(|out, len| unsafe { (table.snapshot)(0, out, len) })?;
            return serde_json::from_str(&text).map_err(|e| format!("invalid diag snapshot json: {e}"));
        }
        Ok(diag::snapshot_current(0))
    }

    fn dump_file(&self, path: Option<&str>) -> Result<String, String> {
        if let Some(table) = self.table {
            let (ptr, plen) = path.map_or((std::ptr::null(), 0), |s| (s.as_ptr(), s.len()));
            return Self::query_service(|out, len| unsafe { (table.dump_file)(ptr, plen, out, len) });
        }
        diag::dump_to_file(path.map(Path::new))
            .map(|p| p.to_string_lossy().into_owned())
            .map_err(|e| format!("failed to write diagnostics dump: {e}"))
    }

    fn selftest(&self) -> Result<SelfTestReport, String> {
        if let Some(table) = self.table {
            let text = Self::query_service(|out, len| unsafe { (table.selftest)(out, len) })?;
            return serde_json::from_str(&text).map_err(|e| format!("invalid selftest json: {e}"));
        }
        Ok(diag::run_selftest())
    }
}

/// Entry point for the DianaSh `stack` command (`args` excludes argv[0]).
pub fn run(call: &Call, args: &[String]) -> Answer {
    let client = DiagClient::from_call(call);
    let sub = args.first().map(String::as_str).unwrap_or("status");
    if sub == "--json" {
        return cmd_status(&client, args);
    }
    if matches!(sub, "-h" | "--help" | "help") {
        return Answer::ok(USAGE);
    }
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    match sub {
        "status" => cmd_status(&client, rest),
        "threads" => cmd_threads(&client, rest),
        "locks" => cmd_locks(&client, rest),
        "events" => cmd_events(&client, rest),
        "dump" => cmd_dump(call, &client, rest),
        "watch" => cmd_watch(call, &client, rest),
        "selftest" => cmd_selftest(&client, rest),
        other => Answer::fail(format!("stack: unknown subcommand '{other}'\n{USAGE}")),
    }
}

fn parse_json_only(sub: &str, args: &[String]) -> Result<bool, Answer> {
    let mut json = false;
    for arg in args {
        if arg == "--json" {
            json = true;
        } else {
            return Err(Answer::fail(format!("stack {sub}: unknown option '{arg}'")));
        }
    }
    Ok(json)
}

fn cmd_snapshot_view(
    client: &DiagClient,
    sub: &str,
    args: &[String],
    to_json: impl FnOnce(&DiagSnapshot) -> serde_json::Value,
    to_text: impl FnOnce(&DiagSnapshot) -> String,
) -> Answer {
    let json = match parse_json_only(sub, args) {
        Ok(v) => v,
        Err(ans) => return ans,
    };
    let snap = match client.snapshot() {
        Ok(s) => s,
        Err(e) => return Answer::fault(e),
    };
    if json {
        return match serde_json::to_string(&to_json(&snap)) {
            Ok(t) => Answer::ok(t),
            Err(e) => Answer::fault(format!("stack {sub}: serialize failed: {e}")),
        };
    }
    Answer::ok(to_text(&snap))
}

fn cmd_status(client: &DiagClient, args: &[String]) -> Answer {
    cmd_snapshot_view(
        client,
        "status",
        args,
        |snap| {
            serde_json::json!({
                "schema": snap.schema,
                "source": snap.source,
                "health": snap.health,
                "stalls": snap.stalls,
                "pid": snap.pid,
                "alive": snap.alive,
                "uptime_ms": snap.uptime_ms,
                "watchdog_age_ms": snap.watchdog_age_ms,
                "stall_seq": snap.stall_seq,
                "panic_state": snap.panic_state,
                "ui": snap.ui,
                "crystal_gate": snap.crystal_gate,
                "audio": snap.audio,
                "crash": snap.crash,
                "last_dump_path": snap.last_dump_path,
            })
        },
        diag::format_status_text,
    )
}

fn cmd_threads(client: &DiagClient, args: &[String]) -> Answer {
    cmd_snapshot_view(
        client,
        "threads",
        args,
        |snap| {
            serde_json::json!({
                "schema": snap.schema,
                "pid": snap.pid,
                "health": snap.health,
                "threads": snap.threads,
            })
        },
        diag::format_threads_text,
    )
}

fn cmd_locks(client: &DiagClient, args: &[String]) -> Answer {
    cmd_snapshot_view(
        client,
        "locks",
        args,
        |snap| {
            serde_json::json!({
                "schema": snap.schema,
                "pid": snap.pid,
                "crystal_gate": snap.crystal_gate,
                "picture_feed": snap.picture_feed,
                "audio": snap.audio,
            })
        },
        diag::format_locks_text,
    )
}

fn cmd_events(client: &DiagClient, args: &[String]) -> Answer {
    let mut json = false;
    let mut count = 50usize;
    let mut count_set = false;
    let mut sub_filter = None::<String>;
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--json" {
            json = true;
        } else if arg == "--sub" {
            i += 1;
            let Some(name) = args.get(i) else {
                return Answer::fail("stack events: --sub requires a subsystem name");
            };
            sub_filter = Some(name.clone());
        } else if let Some(name) = arg.strip_prefix("--sub=") {
            sub_filter = Some(name.to_owned());
        } else if !arg.starts_with('-') && !count_set {
            match arg.parse::<usize>() {
                Ok(n) => {
                    count = n.min(diag::FLIGHT_RING_COUNT);
                    count_set = true;
                }
                Err(_) => return Answer::fail(format!("stack events: invalid count '{arg}'")),
            }
        } else {
            return Answer::fail(format!("stack events: unknown option '{arg}'"));
        }
        i += 1;
    }
    let snap = match client.snapshot() {
        Ok(s) => s,
        Err(e) => return Answer::fault(e),
    };
    let filtered = diag::filter_events(&snap, count, sub_filter.as_deref());
    if json {
        let doc = serde_json::json!({
            "schema": snap.schema,
            "pid": snap.pid,
            "subsystem": sub_filter,
            "count": filtered.len(),
            "events": filtered,
        });
        return match serde_json::to_string(&doc) {
            Ok(t) => Answer::ok(t),
            Err(e) => Answer::fault(format!("stack events: serialize failed: {e}")),
        };
    }
    Answer::ok(diag::format_events_text(&filtered))
}

fn canonicalize_left_to_right(path: &Path) -> Result<PathBuf, String> {
    let mut pending: VecDeque<OsString> = VecDeque::new();
    let mut cur = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => cur.push(p.as_os_str()),
            Component::RootDir => cur.push(Component::RootDir.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => pending.push_back("..".into()),
            Component::Normal(s) => pending.push_back(s.to_os_string()),
        }
    }
    let mut hops = 0usize;
    while let Some(part) = pending.pop_front() {
        if part == "." {
            continue;
        }
        if part == ".." {
            cur.pop();
            continue;
        }
        let next = cur.join(&part);
        match std::fs::symlink_metadata(&next) {
            Ok(meta) if meta.file_type().is_symlink() => {
                hops += 1;
                if hops > MAX_SYMLINK_HOPS {
                    return Err("too many levels of symbolic links".to_owned());
                }
                let target = std::fs::read_link(&next).map_err(|e| format!("failed to read symlink: {e}"))?;
                let mut rest = VecDeque::new();
                if target.is_absolute() {
                    cur = PathBuf::new();
                }
                for comp in target.components() {
                    match comp {
                        Component::Prefix(p) => cur.push(p.as_os_str()),
                        Component::RootDir => cur.push(Component::RootDir.as_os_str()),
                        Component::CurDir => {}
                        Component::ParentDir => rest.push_back("..".into()),
                        Component::Normal(s) => rest.push_back(s.to_os_string()),
                    }
                }
                while let Some(c) = rest.pop_back() {
                    pending.push_front(c);
                }
            }
            _ => cur = next,
        }
    }
    Ok(cur)
}

fn confine_to_logs(logs_dir: &Path, candidate: &Path) -> Result<PathBuf, String> {
    let canon_logs = canonicalize_left_to_right(logs_dir)?;
    let canon_target = canonicalize_left_to_right(candidate)?;
    if canon_target == canon_logs || !canon_target.starts_with(&canon_logs) {
        return Err("path must stay inside /Logs/".to_owned());
    }
    Ok(canon_target)
}

fn normalize_dump_sandbox_path(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err("path must not be empty".to_owned());
    }
    let normalized = trimmed.replace('\\', "/");
    if normalized.split('/').any(|seg| seg == "..") {
        return Err("path must not contain '..'".to_owned());
    }
    if normalized.starts_with('/') {
        if normalized == "/Logs" || normalized == "/Logs/" || !normalized.starts_with("/Logs/") {
            return Err("path must stay inside /Logs/".to_owned());
        }
        Ok(normalized)
    } else {
        Ok(format!("/Logs/{normalized}"))
    }
}

fn cmd_dump(call: &Call, client: &DiagClient, args: &[String]) -> Answer {
    if call.read_only_context() {
        return Answer::fail("stack dump: cannot write files in a read-only context");
    }
    let mut json = false;
    let mut raw_path = None::<String>;
    for arg in args {
        if arg == "--json" {
            json = true;
        } else if !arg.starts_with('-') && raw_path.is_none() {
            raw_path = Some(arg.clone());
        } else {
            return Answer::fail(format!("stack dump: unknown option '{arg}'"));
        }
    }

    let resolved_target = if let Some(raw) = raw_path {
        let sandbox_path = match normalize_dump_sandbox_path(&raw) {
            Ok(p) => p,
            Err(msg) => return Answer::fail(format!("stack dump: {msg}")),
        };
        let logs_dir = match call.resolve("/Logs") {
            Ok(d) => d,
            Err(words) => return Answer::fail(format!("stack dump: {words}")),
        };
        let candidate = match call.resolve(&sandbox_path) {
            Ok(real) => real,
            Err(words) => return Answer::fail(format!("stack dump: {words}")),
        };
        match confine_to_logs(Path::new(&logs_dir), Path::new(&candidate)) {
            Ok(safe) => Some(safe.to_string_lossy().into_owned()),
            Err(msg) => return Answer::fail(format!("stack dump: {msg}")),
        }
    } else if let Ok(logs_dir) = call.resolve("/Logs") {
        let name = format!("diag-{}-{}.json", diag::unix_now_ms(), std::process::id());
        match confine_to_logs(Path::new(&logs_dir), &Path::new(&logs_dir).join(name)) {
            Ok(safe) => Some(safe.to_string_lossy().into_owned()),
            Err(msg) => return Answer::fail(format!("stack dump: {msg}")),
        }
    } else {
        None
    };

    let written = match client.dump_file(resolved_target.as_deref()) {
        Ok(p) => p,
        Err(e) => return Answer::fail(e),
    };
    if resolved_target.is_some() {
        let _ = client.dump_file(None);
    }
    let display_path = if resolved_target.is_some() { call.display(&written) } else { "latest.json".to_owned() };
    if json {
        let doc = serde_json::json!({ "schema": 1, "path": display_path });
        return match serde_json::to_string(&doc) {
            Ok(t) => Answer::ok(t),
            Err(e) => Answer::fault(format!("stack dump: serialize failed: {e}")),
        };
    }
    Answer::ok(format!("Wrote diagnostics bundle to {display_path}"))
}

fn cmd_watch(call: &Call, client: &DiagClient, args: &[String]) -> Answer {
    let mut json = false;
    let mut interval_ms = 500u64;
    let mut interval_set = false;
    let mut max_samples = None::<usize>;
    let mut i = 0usize;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--json" {
            json = true;
        } else if arg == "--count" {
            i += 1;
            let Some(val) = args.get(i) else {
                return Answer::fail("stack watch: --count requires a number");
            };
            match val.parse::<usize>() {
                Ok(n) if n > 0 => max_samples = Some(n),
                _ => return Answer::fail(format!("stack watch: invalid count '{val}'")),
            }
        } else if !arg.starts_with('-') && !interval_set {
            match arg.parse::<u64>() {
                Ok(ms) => {
                    interval_ms = ms.clamp(50, 5_000);
                    interval_set = true;
                }
                Err(_) => return Answer::fail(format!("stack watch: invalid interval '{arg}'")),
            }
        } else {
            return Answer::fail(format!("stack watch: unknown option '{arg}'"));
        }
        i += 1;
    }

    let mut samples = 0usize;
    let mut last_seq = 0u64;
    loop {
        let snap = match client.snapshot() {
            Ok(s) => s,
            Err(e) => return Answer::fault(e),
        };
        let new_events = snap.events.iter().filter(|e| e.seq > last_seq).count();
        if let Some(last) = snap.events.last() {
            last_seq = last.seq;
        }
        let line = if json {
            serde_json::json!({
                "health": snap.health,
                "uptime_ms": snap.uptime_ms,
                "stalls": snap.stalls.len(),
                "frames": snap.crystal_gate.total_frames,
                "frame_age_ms": snap.crystal_gate.frame_age_ms,
                "gate_owner": snap.crystal_gate.owner_name,
                "gate_pending": snap.crystal_gate.pending_waiters,
                "new_events": new_events,
            })
            .to_string()
        } else {
            format!(
                "[{}ms] {}  frames={}  frame_age={}  gate={} (pending={})  stalls={}  +{}ev",
                snap.uptime_ms,
                snap.health,
                snap.crystal_gate.total_frames,
                snap.crystal_gate.frame_age_ms.map_or_else(|| "N/A".to_owned(), |ms| format!("{ms}ms")),
                snap.crystal_gate.owner_name.as_deref().unwrap_or("none"),
                snap.crystal_gate.pending_waiters,
                snap.stalls.len(),
                new_events
            )
        };
        call.out(&line);
        call.out("\n");
        samples += 1;
        if max_samples.is_some_and(|limit| samples >= limit) || call.cancelled() {
            break;
        }
        let mut waited = 0u64;
        while waited < interval_ms {
            if call.cancelled() {
                return Answer::ok("");
            }
            let step = (interval_ms - waited).min(50);
            std::thread::sleep(Duration::from_millis(step));
            waited += step;
        }
    }
    Answer::ok("")
}

fn cmd_selftest(client: &DiagClient, args: &[String]) -> Answer {
    let json = match parse_json_only("selftest", args) {
        Ok(v) => v,
        Err(ans) => return ans,
    };
    let report = match client.selftest() {
        Ok(r) => r,
        Err(e) => return Answer::fault(e),
    };
    if json {
        let text = match serde_json::to_string(&report) {
            Ok(t) => t,
            Err(e) => return Answer::fault(format!("stack selftest: serialize failed: {e}")),
        };
        return Answer::with(text, if report.passed { 0 } else { 1 });
    }
    let verdict = if report.passed { "PASS" } else { "FAIL" };
    let line = format!(
        "stack selftest: {verdict}  mapped={}  flight={}  watchdog={}  sigusr1={}  {}",
        report.mapped, report.flight_roundtrip, report.watchdog_alive, report.sigusr1_dump_ok, report.detail
    );
    if report.passed { Answer::ok(line) } else { Answer::fail(line) }
}

/// Direct dispatch helper for unit tests without a DianaSh shell harness.
pub fn run_direct(args: &[&str]) -> Answer {
    let owned: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    let client = DiagClient::direct();
    let sub = owned.first().map(String::as_str).unwrap_or("status");
    let rest = if owned.is_empty() { &[][..] } else { &owned[1..] };
    match sub {
        "status" => cmd_status(&client, rest),
        "threads" => cmd_threads(&client, rest),
        "locks" => cmd_locks(&client, rest),
        "events" => cmd_events(&client, rest),
        "selftest" => cmd_selftest(&client, rest),
        other => Answer::fail(format!("stack: unknown subcommand '{other}'\n{USAGE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn stack_subcommands_return_structured_json_and_text_without_session() {
        diag::init(diag::DIAG_INIT_DEFAULT);
        diag::record(diag::Subsystem::Crystal, diag::Level::Info, diag::EventKind::GateWait, 11, 22, b"stack-cmd-event");

        let status_json = run_direct(&["status", "--json"]);
        assert_eq!(status_json.status, 0);
        let sv: Value = serde_json::from_str(&status_json.out).unwrap();
        assert_eq!(sv["schema"].as_u64(), Some(1));
        assert_eq!(sv["pid"].as_u64(), Some(u64::from(std::process::id())));

        let status_text = run_direct(&["status"]);
        assert_eq!(status_text.status, 0);
        assert!(status_text.out.contains("Stack Health:"));

        let threads_json = run_direct(&["threads", "--json"]);
        assert_eq!(threads_json.status, 0);
        let tv: Value = serde_json::from_str(&threads_json.out).unwrap();
        assert!(tv["threads"].as_array().is_some_and(|a| !a.is_empty()));

        let locks_text = run_direct(&["locks"]);
        assert_eq!(locks_text.status, 0);
        assert!(locks_text.out.contains("CrystalGate:") && locks_text.out.contains("PictureFeed:") && locks_text.out.contains("AudioSink:"));

        let events_json = run_direct(&["events", "10", "--sub", "crystal", "--json"]);
        assert_eq!(events_json.status, 0);
        let ev: Value = serde_json::from_str(&events_json.out).unwrap();
        assert_eq!(ev["subsystem"].as_str(), Some("crystal"));
        assert!(ev["events"].as_array().unwrap().iter().any(|e| e["msg"].as_str() == Some("stack-cmd-event")));

        let self_json = run_direct(&["selftest", "--json"]);
        assert_eq!(self_json.status, 0);
        let rv: Value = serde_json::from_str(&self_json.out).unwrap();
        assert_eq!(rv["passed"].as_bool(), Some(true));

        let bad = run_direct(&["bogus"]);
        assert_eq!(bad.status, 1);
    }

    #[test]
    fn stack_dump_confinement_defaults_bare_names_and_rejects_escapes() {
        assert_eq!(normalize_dump_sandbox_path("snap.json").unwrap(), "/Logs/snap.json");
        assert_eq!(normalize_dump_sandbox_path("sub/snap.json").unwrap(), "/Logs/sub/snap.json");
        assert_eq!(normalize_dump_sandbox_path("/Logs/snap.json").unwrap(), "/Logs/snap.json");
        assert!(normalize_dump_sandbox_path("/appsettings.json").is_err());
        assert!(normalize_dump_sandbox_path("/Saves/foo.json").is_err());
        assert!(normalize_dump_sandbox_path("/Logs/../appsettings.json").is_err());
        assert!(normalize_dump_sandbox_path("/Logs").is_err());

        let tmp = std::env::temp_dir().join(format!("stack-dump-confine-{}-{}", std::process::id(), diag::mono_now_ns()));
        let _ = std::fs::remove_dir_all(&tmp);
        let logs = tmp.join("Logs");
        let sub = logs.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        let outside = tmp.join("appsettings.json");
        std::fs::write(&outside, "{}").unwrap();

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, logs.join("link.json")).unwrap();
            std::os::unix::fs::symlink(&tmp, sub.join("shallow")).unwrap();
            std::os::unix::fs::symlink("shallow/../outside.json", sub.join("trick")).unwrap();
            assert!(confine_to_logs(&logs, &logs.join("link.json")).is_err());
            assert!(confine_to_logs(&logs, &sub.join("trick")).is_err());
        }
        let ok = confine_to_logs(&logs, &logs.join("valid.json")).unwrap();
        assert!(ok.ends_with("Logs/valid.json"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
