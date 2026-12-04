//! Standalone ptrace-free out-of-band diagnostics inspector (`dianash --diag [pid|latest|--watch]`).

use emusen_galaxia::diag::{self, DiagSnapshot};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const USAGE: &str = "usage: dianash --diag [pid | latest | <file.ebdf|file.json>] [--watch [<ms>]] [--count <n>] [--events <n>] [--sub <name>] [--dir <path>] [--list] [--json]";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Target {
    Auto,
    Latest,
    Pid(u32),
    File(PathBuf),
}

#[derive(Clone, Debug)]
struct Options {
    target: Target,
    watch: bool,
    interval_ms: u64,
    count: Option<usize>,
    events: usize,
    subsystem: Option<String>,
    dir: PathBuf,
    list: bool,
    json: bool,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        target: Target::Auto,
        watch: false,
        interval_ms: 500,
        count: None,
        events: 32,
        subsystem: None,
        dir: diag::diag_dir(),
        list: false,
        json: false,
    };
    let mut i = 0usize;
    let mut target_set = false;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => return Err(USAGE.to_owned()),
            "--json" => opts.json = true,
            "--list" => opts.list = true,
            "--watch" => {
                opts.watch = true;
                if let Some(next) = args.get(i + 1).and_then(|v| v.parse::<u64>().ok()) {
                    opts.interval_ms = next.clamp(50, 5_000);
                    i += 1;
                }
            }
            "--count" => {
                i += 1;
                let val = args.get(i).ok_or_else(|| "--count requires a number".to_owned())?;
                let n = val.parse::<usize>().map_err(|_| format!("invalid --count '{val}'"))?;
                if n == 0 {
                    return Err("--count must be >= 1".to_owned());
                }
                opts.count = Some(n);
            }
            "--events" => {
                i += 1;
                let val = args.get(i).ok_or_else(|| "--events requires a number".to_owned())?;
                opts.events = val.parse::<usize>().map_err(|_| format!("invalid --events '{val}'"))?.min(diag::FLIGHT_RING_COUNT);
            }
            "--sub" => {
                i += 1;
                let val = args.get(i).ok_or_else(|| "--sub requires a subsystem name".to_owned())?;
                opts.subsystem = Some(val.clone());
            }
            "--dir" => {
                i += 1;
                let val = args.get(i).ok_or_else(|| "--dir requires a directory path".to_owned())?;
                opts.dir = PathBuf::from(val);
            }
            other if other.starts_with("--sub=") => {
                opts.subsystem = Some(other["--sub=".len()..].to_owned());
            }
            other if other.starts_with("--dir=") => {
                opts.dir = PathBuf::from(&other["--dir=".len()..]);
            }
            other if !other.starts_with('-') && !target_set => {
                target_set = true;
                if other == "latest" {
                    opts.target = Target::Latest;
                } else if let Ok(pid) = other.parse::<u32>() {
                    opts.target = Target::Pid(pid);
                } else {
                    opts.target = Target::File(PathBuf::from(other));
                }
            }
            other => return Err(format!("unknown --diag argument '{other}'\n{USAGE}")),
        }
        i += 1;
    }
    Ok(opts)
}

fn load_snapshot(opts: &Options) -> Result<DiagSnapshot, String> {
    match &opts.target {
        Target::Auto => diag::read_best_in(&opts.dir, false),
        Target::Latest => diag::read_best_in(&opts.dir, true),
        Target::Pid(pid) => diag::read_pid_in(&opts.dir, *pid),
        Target::File(path) => {
            if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("json")) {
                diag::read_json_dump(path)
            } else {
                diag::read_ebdf_file(path)
            }
        }
    }
}

fn format_full_report(snap: &DiagSnapshot, opts: &Options) -> Result<String, String> {
    if opts.json {
        return diag_snapshot_json(snap);
    }
    let events = diag::filter_events(snap, opts.events, opts.subsystem.as_deref());
    Ok([
        diag::format_status_text(snap),
        String::new(),
        diag::format_locks_text(snap),
        String::new(),
        diag::format_threads_text(snap),
        String::new(),
        diag::format_events_text(&events),
    ]
    .join("\n"))
}

fn diag_snapshot_json(snap: &DiagSnapshot) -> Result<String, String> {
    // Use galaxia's serde_json serialization helper by dumping into a JSON string without adding deps to dianash.
    emusen_galaxia::diag::snapshot_to_json(snap)
}

/// Runs `dianash --diag ...` directly without initializing a DianaSh shell or using `ptrace`.
pub fn run(args: &[String]) -> ExitCode {
    let opts = match parse_args(args) {
        Ok(o) => o,
        Err(msg) => {
            if msg == USAGE {
                println!("{msg}");
                return ExitCode::SUCCESS;
            }
            eprintln!("dianash --diag: {msg}");
            return ExitCode::from(2);
        }
    };

    if opts.list {
        let entries = diag::list_diag_files(&opts.dir);
        if opts.json {
            match diag::file_entries_to_json(&entries) {
                Ok(text) => println!("{text}"),
                Err(err) => {
                    eprintln!("dianash --diag: {err}");
                    return ExitCode::from(1);
                }
            }
            return ExitCode::SUCCESS;
        }
        if entries.is_empty() {
            println!("No diagnostics files in {}", opts.dir.display());
            return ExitCode::SUCCESS;
        }
        for e in entries {
            let pid_str = e.pid.map_or_else(|| "-".to_owned(), |p| p.to_string());
            let state = if e.alive { "alive" } else { "stopped/exited" };
            println!("{:<8} pid={:<8} {:<15} {}", e.kind, pid_str, state, e.path);
        }
        return ExitCode::SUCCESS;
    }

    let cancel = Arc::new(AtomicBool::new(false));
    crate::terminal::on_interrupt_cancel(Arc::clone(&cancel));

    let mut iter = 0usize;
    loop {
        match load_snapshot(&opts) {
            Ok(snap) => match format_full_report(&snap, &opts) {
                Ok(text) => println!("{text}"),
                Err(err) => {
                    eprintln!("dianash --diag: {err}");
                    return ExitCode::from(1);
                }
            },
            Err(err) => {
                eprintln!("dianash --diag: {err}");
                return ExitCode::from(1);
            }
        }
        iter += 1;
        if !opts.watch || opts.count.is_some_and(|limit| iter >= limit) || cancel.load(Ordering::Relaxed) {
            return ExitCode::SUCCESS;
        }
        let mut waited = 0u64;
        while waited < opts.interval_ms {
            if cancel.load(Ordering::Relaxed) {
                return ExitCode::SUCCESS;
            }
            let step = (opts.interval_ms - waited).min(50);
            std::thread::sleep(Duration::from_millis(step));
            waited += step;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_handles_pid_latest_watch_and_filters() {
        let p = parse_args(&["12345".into(), "--watch".into(), "250".into(), "--count".into(), "2".into(), "--sub".into(), "crystal".into(), "--json".into()]).unwrap();
        assert_eq!(p.target, Target::Pid(12345));
        assert!(p.watch);
        assert_eq!(p.interval_ms, 250);
        assert_eq!(p.count, Some(2));
        assert_eq!(p.subsystem.as_deref(), Some("crystal"));
        assert!(p.json);

        let l = parse_args(&["latest".into(), "--events".into(), "10".into()]).unwrap();
        assert_eq!(l.target, Target::Latest);
        assert_eq!(l.events, 10);
    }

    #[test]
    fn out_of_band_reader_inspects_live_ebdf_file_without_ptrace() {
        diag::init(diag::DIAG_INIT_DEFAULT);
        diag::record(diag::Subsystem::Dianash, diag::Level::Info, diag::EventKind::Generic, 1, 2, b"oob-reader-test");
        let ebdf = diag::live_ebdf_path().expect("live ebdf mapped on linux");
        let opts = parse_args(&[ebdf.to_string_lossy().into_owned(), "--events".into(), "20".into(), "--sub".into(), "dianash".into()]).unwrap();
        let snap = load_snapshot(&opts).expect("O_RDONLY read succeeds");
        assert_eq!(snap.pid, std::process::id());
        let report = format_full_report(&snap, &opts).unwrap();
        assert!(report.contains("Stack Health:"));
        assert!(report.contains("CrystalGate:"));
        assert!(report.contains("emusen-diag-wd"));
        assert!(report.contains("oob-reader-test"));

        let json_opts = parse_args(&[ebdf.to_string_lossy().into_owned(), "--json".into()]).unwrap();
        let json_out = format_full_report(&snap, &json_opts).unwrap();
        assert!(json_out.contains("\"schema\":1") || json_out.contains("\"schema\": 1"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn out_of_band_reader_inspects_sigstopped_target_without_ptrace() {
        use std::process::Command;
        let mut child = Command::new("/bin/sleep").arg("10").spawn().expect("spawn sleep");
        let cpid = child.id();
        assert_eq!(unsafe { libc::kill(cpid as libc::pid_t, libc::SIGSTOP) }, 0);
        // Wait briefly for kernel task state to transition to 'T' (stopped).
        for _ in 0..40 {
            if std::fs::read_to_string(format!("/proc/{cpid}/task/{cpid}/stat"))
                .is_ok_and(|s| s.rfind(')').is_some_and(|i| s[i + 1..].trim_start().starts_with('T')))
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        let dir = std::env::temp_dir().join(format!("dianash-diag-sigstop-{cpid}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut buf = vec![0u8; diag::DIAG_PAGE_SIZE];
        buf[0..8].copy_from_slice(&diag::DIAG_MAGIC);
        buf[8..12].copy_from_slice(&diag::DIAG_VERSION.to_ne_bytes());
        buf[12..16].copy_from_slice(&cpid.to_ne_bytes());
        let ebdf = dir.join(format!("live-{cpid}.ebdf"));
        std::fs::write(&ebdf, &buf).unwrap();

        let opts = parse_args(&[cpid.to_string(), "--dir".into(), dir.to_string_lossy().into_owned()]).unwrap();
        let snap = load_snapshot(&opts).expect("O_RDONLY read must succeed on SIGSTOPped process");
        let _ = unsafe { libc::kill(cpid as libc::pid_t, libc::SIGKILL) };
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(snap.pid, cpid);
        assert!(snap.alive);
        assert!(
            snap.threads.iter().any(|t| t.os_tid == u64::from(cpid) && t.os_state.as_deref() == Some("T")),
            "expected SIGSTOPped thread with state T, got: {:?}",
            snap.threads
        );
    }
}
