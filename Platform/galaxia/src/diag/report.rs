//! Atomic JSON dumps, out-of-band `.ebdf` reader, self-test, and CLI text formatters.

use super::layout::{DiagSharedPage, EventKind, Level, Subsystem};
use super::runtime::{
    DUMP_SEQ, LAST_DUMP_PATH, diag_dir, ensure_page, init, is_file_mapped, live_ebdf_path, mono_now_ns,
    parse_pid_from_name, process_alive, prune_matching, unix_now_ms,
};
#[cfg(not(target_os = "linux"))]
use super::runtime::notify_watchdog_dump;
use super::snapshot::{DiagSnapshot, FlightEventSnapshot, read_flight_events, snapshot_current, snapshot_from_page};
use super::threads::record;
use super::{DEFAULT_STALL_THRESHOLD_MS, DIAG_INIT_DEFAULT, DIAG_MAGIC, DIAG_PAGE_SIZE, DIAG_VERSION, MAX_RETAINED_FILES};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::mem::align_of;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn write_atomic_json(path: &Path, snap: &DiagSnapshot) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_vec_pretty(snap).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension(format!("json.tmp.{}.{}", std::process::id(), mono_now_ns()));
    let mut file = OpenOptions::new().create(true).write(true).truncate(true).open(&tmp)?;
    file.write_all(&body)?;
    file.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub(super) fn write_latest_json(snap: &DiagSnapshot) -> std::io::Result<PathBuf> {
    let path = diag_dir().join("latest.json");
    write_atomic_json(&path, snap)?;
    *LAST_DUMP_PATH.lock().unwrap_or_else(|p| p.into_inner()) = Some(path.to_string_lossy().into_owned());
    Ok(path)
}

pub(super) fn write_stall_and_latest(snap: &DiagSnapshot, stall_seq: u32) -> std::io::Result<PathBuf> {
    let dir = diag_dir();
    let stall_path = dir.join(format!("stall-{}-{}-{stall_seq}.json", unix_now_ms(), snap.pid));
    write_atomic_json(&stall_path, snap)?;
    let _ = write_atomic_json(&dir.join("latest.json"), snap);
    prune_matching(&dir, "stall-", ".json", MAX_RETAINED_FILES);
    *LAST_DUMP_PATH.lock().unwrap_or_else(|p| p.into_inner()) = Some(stall_path.to_string_lossy().into_owned());
    Ok(stall_path)
}

/// Writes a full diagnostic bundle to `path` (or `~/.cache/emusen/diag/latest.json` when `None`).
pub fn dump_to_file(path: Option<&Path>) -> std::io::Result<PathBuf> {
    let snap = snapshot_current(0);
    let target = match path {
        Some(p) => p.to_path_buf(),
        None => diag_dir().join("latest.json"),
    };
    write_atomic_json(&target, &snap)?;
    *LAST_DUMP_PATH.lock().unwrap_or_else(|p| p.into_inner()) = Some(target.to_string_lossy().into_owned());
    record(Subsystem::Watchdog, Level::Info, EventKind::DumpWritten, snap.threads.len() as u64, snap.events.len() as u64, target.to_string_lossy().as_bytes());
    Ok(target)
}

/// Reads an `.ebdf` shared page `O_RDONLY` without `ptrace` (works on deadlocked or `SIGSTOP`ped targets).
pub fn read_ebdf_file(path: &Path) -> Result<DiagSnapshot, String> {
    let file = File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    let meta = file.metadata().map_err(|e| format!("failed to stat {}: {e}", path.display()))?;
    if (meta.len() as usize) < DIAG_PAGE_SIZE {
        return Err(format!("{} is too small ({} bytes, expected {DIAG_PAGE_SIZE})", path.display(), meta.len()));
    }
    let mmap = unsafe { memmap2::Mmap::map(&file) }.map_err(|e| format!("failed to mmap {}: {e}", path.display()))?;
    if mmap.as_ptr() as usize % align_of::<DiagSharedPage>() != 0 {
        return Err(format!("{} mapping is not 64-byte aligned", path.display()));
    }
    let page = unsafe { &*(mmap.as_ptr().cast::<DiagSharedPage>()) };
    let mut magic = [0u8; 8];
    for (i, atom) in page.header.magic.iter().enumerate() {
        magic[i] = atom.load(Ordering::Acquire);
    }
    if magic != DIAG_MAGIC {
        return Err(format!("{} has invalid magic {:?}", path.display(), String::from_utf8_lossy(&magic)));
    }
    let version = page.header.version.load(Ordering::Acquire);
    if version != DIAG_VERSION {
        return Err(format!("{} has unsupported version {version} (expected {DIAG_VERSION})", path.display()));
    }
    let source = format!("ebdf:{}", path.display());
    Ok(snapshot_from_page(page, Path::new("/proc"), mono_now_ns(), DEFAULT_STALL_THRESHOLD_MS, &source))
}

/// Reads a JSON diagnostic dump written by the watchdog or `stack dump`.
pub fn read_json_dump(path: &Path) -> Result<DiagSnapshot, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let mut snap: DiagSnapshot = serde_json::from_str(&text).map_err(|e| format!("invalid diag json {}: {e}", path.display()))?;
    snap.source = format!("json:{}", path.display());
    Ok(snap)
}

/// Describes a diagnostic artifact present in the diag cache directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagFileEntry {
    pub kind: String,
    pub pid: Option<u32>,
    pub alive: bool,
    pub path: String,
}

/// Lists all `.ebdf` and `.json` files in `dir`, newest first.
pub fn list_diag_files(dir: &Path) -> Vec<DiagFileEntry> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut items: Vec<(SystemTime, DiagFileEntry)> = Vec::new();
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(name) = fname.to_str() else { continue };
        let mtime = entry.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(UNIX_EPOCH);
        let path = entry.path().to_string_lossy().into_owned();
        if let Some(pid) = parse_pid_from_name(name, "live-", ".ebdf") {
            items.push((mtime, DiagFileEntry { kind: "live".into(), pid: Some(pid), alive: process_alive(pid), path }));
        } else if let Some(pid) = parse_pid_from_name(name, "crashed-", ".ebdf") {
            items.push((mtime, DiagFileEntry { kind: "crashed".into(), pid: Some(pid), alive: false, path }));
        } else if name == "latest.json" {
            items.push((mtime, DiagFileEntry { kind: "latest".into(), pid: None, alive: false, path }));
        } else if name.starts_with("stall-") && name.ends_with(".json") {
            items.push((mtime, DiagFileEntry { kind: "stall".into(), pid: None, alive: false, path }));
        }
    }
    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().map(|(_, e)| e).collect()
}

/// Reads diagnostics for a specific PID (`live-<pid>.ebdf`, falling back to `crashed-<pid>.ebdf`).
pub fn read_pid_in(dir: &Path, pid: u32) -> Result<DiagSnapshot, String> {
    let live = dir.join(format!("live-{pid}.ebdf"));
    if live.exists() {
        return read_ebdf_file(&live);
    }
    let crashed = dir.join(format!("crashed-{pid}.ebdf"));
    if crashed.exists() {
        return read_ebdf_file(&crashed);
    }
    Err(format!("no diagnostics file for pid {pid} in {}", dir.display()))
}

/// Reads the most relevant diagnostics source in `dir`: live process `.ebdf`, else newest crashed `.ebdf`, else `latest.json`.
pub fn read_best_in(dir: &Path, prefer_latest_json: bool) -> Result<DiagSnapshot, String> {
    let latest = dir.join("latest.json");
    if prefer_latest_json && latest.exists() {
        return read_json_dump(&latest);
    }
    let files = list_diag_files(dir);
    if let Some(live) = files.iter().find(|e| e.kind == "live" && e.alive) {
        return read_ebdf_file(Path::new(&live.path));
    }
    if let Some(crashed) = files.iter().find(|e| e.kind == "crashed" || e.kind == "live") {
        return read_ebdf_file(Path::new(&crashed.path));
    }
    if latest.exists() {
        return read_json_dump(&latest);
    }
    Err(format!("no diagnostics files found in {}", dir.display()))
}

/// Non-destructive watchdog, seqlock, and `SIGUSR1` self-pipe self-test result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfTestReport {
    pub passed: bool,
    pub mapped: bool,
    pub ebdf_path: Option<String>,
    pub flight_roundtrip: bool,
    pub watchdog_alive: bool,
    pub sigusr1_dump_ok: bool,
    pub dump_path: Option<String>,
    pub detail: String,
}

/// Runs a non-destructive verification of shared page mapping, seqlock ring, watchdog, and `SIGUSR1`.
pub fn run_selftest() -> SelfTestReport {
    init(DIAG_INIT_DEFAULT);
    let page = ensure_page();
    let tag = format!("selftest-{}", mono_now_ns());
    record(Subsystem::Watchdog, Level::Info, EventKind::SelfTest, 0x5E1F, 1, tag.as_bytes());
    let events = read_flight_events(page);
    let flight_roundtrip = events.iter().any(|e| e.kind == "selftest" && e.msg == tag);

    let beat_before = page.header.watchdog_beat_ns.load(Ordering::Acquire);
    let dump_before = DUMP_SEQ.load(Ordering::Acquire);

    #[cfg(target_os = "linux")]
    let signaled = unsafe { libc::kill(std::process::id() as libc::pid_t, libc::SIGUSR1) } == 0;
    #[cfg(not(target_os = "linux"))]
    let signaled = notify_watchdog_dump();

    let mut sigusr1_dump_ok = false;
    let mut watchdog_alive = false;
    if signaled {
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(25));
            let beat_now = page.header.watchdog_beat_ns.load(Ordering::Acquire);
            if beat_now > beat_before {
                watchdog_alive = true;
            }
            if DUMP_SEQ.load(Ordering::Acquire) > dump_before {
                sigusr1_dump_ok = true;
                watchdog_alive = true;
                break;
            }
        }
    }
    let latest_path = diag_dir().join("latest.json");
    if sigusr1_dump_ok && !latest_path.exists() {
        sigusr1_dump_ok = false;
    }
    let passed = flight_roundtrip && watchdog_alive && sigusr1_dump_ok;
    let detail = if passed {
        "shared page, seqlock flight ring, watchdog heartbeat, and SIGUSR1 self-pipe dump verified".to_owned()
    } else {
        format!("selftest incomplete: flight={flight_roundtrip} watchdog={watchdog_alive} sigusr1={sigusr1_dump_ok}")
    };
    SelfTestReport {
        passed,
        mapped: is_file_mapped(),
        ebdf_path: live_ebdf_path().map(|p| p.to_string_lossy().into_owned()),
        flight_roundtrip,
        watchdog_alive,
        sigusr1_dump_ok,
        dump_path: latest_path.exists().then(|| latest_path.to_string_lossy().into_owned()),
        detail,
    }
}

/// Serializes a `DiagSnapshot` as pretty JSON.
pub fn snapshot_to_json(snap: &DiagSnapshot) -> Result<String, String> {
    serde_json::to_string_pretty(snap).map_err(|e| format!("failed to serialize diag snapshot: {e}"))
}

/// Serializes discovered diagnostic file entries as pretty JSON.
pub fn file_entries_to_json(entries: &[DiagFileEntry]) -> Result<String, String> {
    serde_json::to_string_pretty(entries).map_err(|e| format!("failed to serialize diag file list: {e}"))
}

/// Formats one-screen `stack status` text from a `DiagSnapshot`.
pub fn format_status_text(snap: &DiagSnapshot) -> String {
    let mut lines = Vec::new();
    let alive = if snap.alive { "alive" } else { "exited" };
    lines.push(format!(
        "Stack Health: {}  PID: {} ({alive})  Uptime: {}ms  Stalls: {}  Source: {}",
        snap.health, snap.pid, snap.uptime_ms, snap.stall_seq, snap.source
    ));
    let flags = if snap.ui.window_flag_names.is_empty() { "NONE".to_owned() } else { snap.ui.window_flag_names.join("|") };
    lines.push(format!(
        "UI: screen={} (prev={})  WindowFlags: {}  WatchdogAge: {}",
        snap.ui.shown_screen,
        snap.ui.prev_screen,
        flags,
        snap.watchdog_age_ms.map_or_else(|| "N/A".to_owned(), |ms| format!("{ms}ms"))
    ));
    let gate = &snap.crystal_gate;
    lines.push(format!(
        "CrystalGate: session={}  frames={}  frame_age={}  owner={}  pending={}  max_wait={:.2}ms",
        gate.session_id,
        gate.total_frames,
        gate.frame_age_ms.map_or_else(|| "N/A".to_owned(), |ms| format!("{ms}ms")),
        gate.owner_name.as_deref().unwrap_or("none"),
        gate.pending_waiters,
        gate.max_gate_wait_ms
    ));
    let audio = &snap.audio;
    lines.push(format!(
        "Audio: {}Hz  queued={}/{}  submitted={}  open={}",
        audio.sample_rate, audio.queued_frames, audio.target_frames, audio.submitted_frames, audio.device_open
    ));
    if let Some(dump) = &snap.last_dump_path {
        lines.push(format!("Last Dump: {dump}"));
    }
    for stall in &snap.stalls {
        lines.push(format!("STALL [{}]: {}", stall.kind, stall.detail));
    }
    if let Some(crash) = &snap.crash {
        lines.push(format!("CRASH [sig={} tid={}]: {}", crash.signal, crash.os_tid, crash.text));
    }
    lines.join("\n")
}

/// Formats `stack threads` table from a `DiagSnapshot`.
pub fn format_threads_text(snap: &DiagSnapshot) -> String {
    let mut lines = vec![format!(
        "{:<8} {:<24} {:<16} {:<18} {:<11} {:<10} {:<4} {}",
        "TID", "NAME", "ROLE", "PHASE", "IN_PHASE_MS", "HB_AGE_MS", "OS", "WCHAN"
    )];
    for t in &snap.threads {
        lines.push(format!(
            "{:<8} {:<24} {:<16} {:<18} {:<11} {:<10} {:<4} {}",
            t.os_tid,
            t.name,
            t.role,
            t.phase,
            t.in_phase_ms.map_or_else(|| "-".to_owned(), |v| v.to_string()),
            t.heartbeat_age_ms.map_or_else(|| "-".to_owned(), |v| v.to_string()),
            t.os_state.as_deref().unwrap_or("-"),
            t.wchan.as_deref().unwrap_or("-"),
        ));
    }
    lines.join("\n")
}

/// Formats `stack locks` summary from a `DiagSnapshot`.
pub fn format_locks_text(snap: &DiagSnapshot) -> String {
    let g = &snap.crystal_gate;
    let f = &snap.picture_feed;
    let a = &snap.audio;
    let rflags = if g.run_flag_names.is_empty() { "RUNNING".to_owned() } else { g.run_flag_names.join("|") };
    [
        format!(
            "CrystalGate: session={}  owner={} ({})  in_frame={}  frame_tid={}  pending={}  flags={}  max_wait={:.2}ms",
            g.session_id,
            g.owner_name.as_deref().unwrap_or("none"),
            g.owner_tid,
            g.in_frame_tid,
            g.frame_tid,
            g.pending_waiters,
            rflags,
            g.max_gate_wait_ms
        ),
        format!(
            "PictureFeed: swaps={}  handed={}  shown={}  dropped={}  repeated={}  drawing={} ({})  waiting_taken={}  builder={}  swap_age={}",
            f.swaps,
            f.handed,
            f.shown,
            f.dropped,
            f.repeated,
            f.drawing_name.as_deref().unwrap_or("none"),
            f.drawing_tid,
            f.waiting_taken_target,
            f.builder_phase,
            f.last_swap_age_ms.map_or_else(|| "N/A".to_owned(), |ms| format!("{ms}ms"))
        ),
        format!(
            "AudioSink: sample_rate={}Hz  queued={}/{}  submitted={}  device_open={}",
            a.sample_rate, a.queued_frames, a.target_frames, a.submitted_frames, a.device_open
        ),
    ]
    .join("\n")
}

/// Filters and formats the chronological tail of flight-recorder events.
pub fn filter_events<'a>(snap: &'a DiagSnapshot, count: usize, subsystem: Option<&str>) -> Vec<&'a FlightEventSnapshot> {
    let filtered: Vec<&FlightEventSnapshot> = snap
        .events
        .iter()
        .filter(|e| subsystem.is_none_or(|sub| e.subsystem.eq_ignore_ascii_case(sub)))
        .collect();
    let keep = count.min(filtered.len());
    filtered[filtered.len() - keep..].to_vec()
}

pub fn format_events_text(events: &[&FlightEventSnapshot]) -> String {
    if events.is_empty() {
        return "No flight-recorder events.".to_owned();
    }
    let mut lines = Vec::with_capacity(events.len() + 1);
    lines.push(format!("{:<8} {:<10} {:<8} {:<10} {:<6} {:<15} {}", "SEQ", "DELTA", "TID", "SUB", "LVL", "KIND", "MSG"));
    for e in events {
        let delta = if e.delta_us >= 1_000 {
            format!("+{:.2}ms", e.delta_us as f64 / 1_000.0)
        } else {
            format!("+{}us", e.delta_us)
        };
        lines.push(format!(
            "{:<8} {:<10} {:<8} {:<10} {:<6} {:<15} {} (a={} b={})",
            e.seq, delta, e.os_tid, e.subsystem, e.level, e.kind, e.msg, e.arg_a, e.arg_b
        ));
    }
    lines.join("\n")
}
