//! Snapshot structs, `/proc` thread enrichment, stall evaluation, and seqlock ring reads.

use super::layout::{DiagSharedPage, EventKind, Level, Subsystem, ThreadPhase, ThreadRole};
use super::runtime::{
    LAST_DUMP_PATH, ensure_page, mono_now_ns, process_alive, read_atomic_str, stall_threshold_ms,
};
use super::{builder_phase, run_flags, slot_state, window_flags};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::sync::atomic::{Ordering, fence};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StallDiagnosis {
    pub kind: String,
    pub thread_name: String,
    pub os_tid: u64,
    pub phase: String,
    pub duration_ms: u64,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiStateSnapshot {
    pub shown_screen: u32,
    pub prev_screen: u32,
    pub window_flags: u32,
    pub window_flag_names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrystalGateSnapshot {
    pub session_id: u32,
    pub frame_tid: u64,
    pub in_frame_tid: u64,
    pub owner_tid: u64,
    pub owner_name: Option<String>,
    pub pending_waiters: u32,
    pub run_flags: u32,
    pub run_flag_names: Vec<String>,
    pub total_frames: u64,
    pub frame_age_ms: Option<u64>,
    pub max_gate_wait_ms: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureFeedSnapshot {
    pub swaps: u64,
    pub handed: u64,
    pub shown: u64,
    pub dropped: u64,
    pub repeated: u64,
    pub last_swap_age_ms: Option<u64>,
    pub drawing_tid: u64,
    pub drawing_name: Option<String>,
    pub waiting_taken_target: u64,
    pub builder_phase: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioSnapshot {
    pub sample_rate: u32,
    pub queued_frames: u64,
    pub target_frames: u64,
    pub submitted_frames: u64,
    pub device_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadSnapshot {
    pub slot: Option<u32>,
    pub registered: bool,
    pub os_tid: u64,
    pub crystal_tid: u64,
    pub name: String,
    pub os_comm: Option<String>,
    pub role: String,
    pub phase: String,
    pub in_phase_ms: Option<u64>,
    pub heartbeat_age_ms: Option<u64>,
    pub phase_arg: u64,
    pub transitions: u64,
    pub os_state: Option<String>,
    pub wchan: Option<String>,
    pub utime_ticks: Option<u64>,
    pub stime_ticks: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlightEventSnapshot {
    pub seq: u64,
    pub mono_ns: u64,
    pub delta_us: u64,
    pub os_tid: u32,
    pub subsystem: String,
    pub level: String,
    pub kind: String,
    pub arg_a: u64,
    pub arg_b: u64,
    pub msg: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrashBreadcrumbSnapshot {
    pub seq: u32,
    pub signal: u32,
    pub os_tid: u64,
    pub mono_ns: u64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiagSnapshot {
    pub schema: u32,
    pub source: String,
    pub health: String,
    pub stalls: Vec<StallDiagnosis>,
    pub pid: u32,
    pub alive: bool,
    pub start_unix_ms: u64,
    pub uptime_ms: u64,
    pub watchdog_age_ms: Option<u64>,
    pub stall_seq: u32,
    pub panic_state: u32,
    pub build_tag: String,
    pub ui: UiStateSnapshot,
    pub crystal_gate: CrystalGateSnapshot,
    pub picture_feed: PictureFeedSnapshot,
    pub audio: AudioSnapshot,
    pub threads: Vec<ThreadSnapshot>,
    pub events: Vec<FlightEventSnapshot>,
    pub crash: Option<CrashBreadcrumbSnapshot>,
    pub last_dump_path: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct ProcTaskInfo {
    comm: Option<String>,
    state: Option<String>,
    wchan: Option<String>,
    utime: Option<u64>,
    stime: Option<u64>,
}

pub(super) fn read_self_comm(tid: u64) -> Option<String> {
    if tid == 0 {
        return None;
    }
    fs::read_to_string(format!("/proc/self/task/{tid}/comm")).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn parse_proc_task_stat(text: &str) -> (Option<String>, Option<u64>, Option<u64>) {
    let Some(close) = text.rfind(')') else { return (None, None, None) };
    let mut fields = text[close + 1..].split_whitespace();
    let state = fields.next().map(str::to_owned);
    // After `)`, field 0 is state (stat field 3), utime is stat field 14 (index 11), stime is 15 (index 12).
    let utime = fields.nth(10).and_then(|s| s.parse::<u64>().ok());
    let stime = fields.next().and_then(|s| s.parse::<u64>().ok());
    (state, utime, stime)
}

fn read_proc_tasks(proc_root: &Path, pid: u32) -> BTreeMap<u64, ProcTaskInfo> {
    let mut out = BTreeMap::new();
    let task_dir = if pid == std::process::id() && proc_root == Path::new("/proc") {
        proc_root.join("self/task")
    } else {
        proc_root.join(pid.to_string()).join("task")
    };
    let Ok(entries) = fs::read_dir(&task_dir) else { return out };
    for entry in entries.flatten() {
        let Ok(tid) = entry.file_name().to_string_lossy().parse::<u64>() else { continue };
        let path = entry.path();
        let comm = fs::read_to_string(path.join("comm")).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        let (state, utime, stime) = fs::read_to_string(path.join("stat"))
            .ok()
            .map_or((None, None, None), |s| parse_proc_task_stat(&s));
        let wchan = fs::read_to_string(path.join("wchan")).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        out.insert(tid, ProcTaskInfo { comm, state, wchan, utime, stime });
    }
    out
}

fn decode_window_flags(flags: u32) -> Vec<String> {
    let mut out = Vec::new();
    for (bit, name) in [
        (window_flags::ACTIVE, "ACTIVE"),
        (window_flags::FULLSCREEN, "FULLSCREEN"),
        (window_flags::BIG_SCREEN, "BIG_SCREEN"),
        (window_flags::BACKGROUND, "BACKGROUND"),
        (window_flags::SPLASH, "SPLASH"),
        (window_flags::DEBUG_OPEN, "DEBUG_OPEN"),
    ] {
        if flags & bit != 0 {
            out.push(name.to_owned());
        }
    }
    out
}

fn decode_run_flags(flags: u32) -> Vec<String> {
    let mut out = Vec::new();
    for (bit, name) in [
        (run_flags::PAUSED, "PAUSED"),
        (run_flags::HALTED, "HALTED"),
        (run_flags::RUN_REQ, "RUN_REQ"),
        (run_flags::CLOSED, "CLOSED"),
    ] {
        if flags & bit != 0 {
            out.push(name.to_owned());
        }
    }
    out
}

/// Evaluates automatic stall rules directly against a `DiagSharedPage`.
pub fn detect_stalls(page: &DiagSharedPage, now_mono_ns: u64, threshold_ms: u64) -> Vec<StallDiagnosis> {
    let threshold_ns = threshold_ms.saturating_mul(1_000_000);
    let mut stalls = Vec::new();
    let mut session_frame_active = None::<(u64, String, ThreadPhase)>;

    for slot in &page.threads {
        if slot.state.load(Ordering::Acquire) != slot_state::ACTIVE {
            continue;
        }
        let os_tid = slot.os_tid.load(Ordering::Relaxed);
        let role = ThreadRole::from_u32(slot.role.load(Ordering::Relaxed));
        let phase_raw = slot.phase.load(Ordering::Acquire);
        let phase = ThreadPhase::from_u32(phase_raw).unwrap_or(ThreadPhase::Idle);
        let since = slot.phase_since_ns.load(Ordering::Relaxed);
        fence(Ordering::Acquire);
        if slot.phase.load(Ordering::Relaxed) != phase_raw {
            continue;
        }
        let nlen = slot.name_len.load(Ordering::Relaxed) as usize;
        let name = read_atomic_str(&slot.name, Some(nlen));
        if role == ThreadRole::SessionFrame {
            session_frame_active = Some((os_tid, name.clone(), phase));
        }
        if phase.is_stall_watched() && since != 0 && now_mono_ns > since {
            let elapsed_ns = now_mono_ns - since;
            if elapsed_ns >= threshold_ns {
                let duration_ms = elapsed_ns / 1_000_000;
                stalls.push(StallDiagnosis {
                    kind: "phase_deadlock".to_owned(),
                    thread_name: name.clone(),
                    os_tid,
                    phase: phase.name().to_owned(),
                    duration_ms,
                    detail: format!("{name} stuck in {} for {duration_ms}ms", phase.name()),
                });
            }
        }
    }

    let gate = &page.subsystems.crystal_gate;
    let flags = gate.run_flags.load(Ordering::Acquire);
    let last_frame = gate.last_frame_ns.load(Ordering::Acquire);
    if let Some((os_tid, name, phase)) = session_frame_active {
        let paused_or_halted = (flags & (run_flags::PAUSED | run_flags::HALTED | run_flags::CLOSED)) != 0;
        if !paused_or_halted && last_frame != 0 && now_mono_ns > last_frame {
            let elapsed_ns = now_mono_ns - last_frame;
            if elapsed_ns >= threshold_ns {
                let duration_ms = elapsed_ns / 1_000_000;
                stalls.push(StallDiagnosis {
                    kind: "frame_stall".to_owned(),
                    thread_name: name.clone(),
                    os_tid,
                    phase: phase.name().to_owned(),
                    duration_ms,
                    detail: format!("{name} unpaused frame stall for {duration_ms}ms (phase={})", phase.name()),
                });
            }
        }
    }
    stalls
}

/// Reads all committed flight-recorder entries using the wait-free Vyukov seqlock protocol.
pub fn read_flight_events(page: &DiagSharedPage) -> Vec<FlightEventSnapshot> {
    let mut raw = Vec::new();
    for entry in &page.flight {
        for _ in 0..4 {
            let s1 = entry.seq.load(Ordering::Acquire);
            if s1 == 0 {
                break;
            }
            if (s1 & 1) != 0 {
                std::hint::spin_loop();
                continue;
            }
            let mono_ns = entry.mono_ns.load(Ordering::Relaxed);
            let os_tid = entry.os_tid.load(Ordering::Relaxed);
            let subsystem = entry.subsystem.load(Ordering::Relaxed);
            let level = entry.level.load(Ordering::Relaxed);
            let kind = entry.kind.load(Ordering::Relaxed);
            let arg_a = entry.arg_a.load(Ordering::Relaxed);
            let arg_b = entry.arg_b.load(Ordering::Relaxed);
            let msg = read_atomic_str(&entry.msg, None);
            fence(Ordering::Acquire);
            let s2 = entry.seq.load(Ordering::Relaxed);
            if s1 == s2 {
                raw.push((s1, mono_ns, os_tid, subsystem, level, kind, arg_a, arg_b, msg));
                break;
            }
        }
    }
    raw.sort_by_key(|e| e.0);
    let mut out = Vec::with_capacity(raw.len());
    let mut prev_ns = None::<u64>;
    for (seq, mono_ns, os_tid, subsystem, level, kind, arg_a, arg_b, msg) in raw {
        let delta_us = prev_ns.map_or(0, |p| mono_ns.saturating_sub(p) / 1_000);
        prev_ns = Some(mono_ns);
        out.push(FlightEventSnapshot {
            seq,
            mono_ns,
            delta_us,
            os_tid,
            subsystem: Subsystem::from_u8(subsystem).name().to_owned(),
            level: Level::from_u8(level).name().to_owned(),
            kind: EventKind::from_u16(kind).name().to_owned(),
            arg_a,
            arg_b,
            msg,
        });
    }
    out
}

/// Captures a complete `DiagSnapshot` from any `DiagSharedPage` (live or `O_RDONLY` mapped).
pub fn snapshot_from_page(
    page: &DiagSharedPage,
    proc_root: &Path,
    now_mono_ns: u64,
    threshold_ms: u64,
    source: &str,
) -> DiagSnapshot {
    let pid = page.header.pid.load(Ordering::Acquire);
    let alive = process_alive(pid);
    let start_unix_ms = page.header.start_unix_ms.load(Ordering::Relaxed);
    let start_mono_ns = page.header.start_mono_ns.load(Ordering::Relaxed);
    let wd_beat = page.header.watchdog_beat_ns.load(Ordering::Acquire);
    let ref_now = if alive && now_mono_ns >= start_mono_ns {
        now_mono_ns
    } else {
        wd_beat.max(start_mono_ns)
    };
    let stall_seq = page.header.stall_seq.load(Ordering::Acquire);
    let panic_state = page.header.panic_state.load(Ordering::Acquire);
    let shown_screen = page.header.shown_screen.load(Ordering::Relaxed);
    let prev_screen = page.header.prev_screen.load(Ordering::Relaxed);
    let wflags = page.header.window_flags.load(Ordering::Relaxed);
    let build_tag = read_atomic_str(&page.header.build_tag, None);

    let mut proc_tasks = if alive { read_proc_tasks(proc_root, pid) } else { BTreeMap::new() };
    let mut tid_names: HashMap<u64, String> = HashMap::new();
    let mut threads = Vec::new();

    for (idx, slot) in page.threads.iter().enumerate() {
        if slot.state.load(Ordering::Acquire) != slot_state::ACTIVE {
            continue;
        }
        let os_tid = slot.os_tid.load(Ordering::Relaxed);
        let crystal_tid = slot.crystal_tid.load(Ordering::Relaxed);
        let role = ThreadRole::from_u32(slot.role.load(Ordering::Relaxed));
        let phase = ThreadPhase::from_u32(slot.phase.load(Ordering::Relaxed)).unwrap_or(ThreadPhase::Idle);
        let hb = slot.heartbeat_ns.load(Ordering::Relaxed);
        let since = slot.phase_since_ns.load(Ordering::Relaxed);
        let phase_arg = slot.phase_arg.load(Ordering::Relaxed);
        let transitions = slot.transitions.load(Ordering::Relaxed);
        let nlen = slot.name_len.load(Ordering::Relaxed) as usize;
        let name = read_atomic_str(&slot.name, Some(nlen));
        if os_tid != 0 {
            tid_names.insert(os_tid, name.clone());
        }
        if crystal_tid != 0 {
            tid_names.entry(crystal_tid).or_insert_with(|| name.clone());
        }
        let pinfo = proc_tasks.remove(&os_tid);
        threads.push(ThreadSnapshot {
            slot: Some(idx as u32),
            registered: true,
            os_tid,
            crystal_tid,
            name,
            os_comm: pinfo.as_ref().and_then(|p| p.comm.clone()),
            role: role.name().to_owned(),
            phase: phase.name().to_owned(),
            in_phase_ms: (since != 0).then(|| ref_now.saturating_sub(since) / 1_000_000),
            heartbeat_age_ms: (hb != 0).then(|| ref_now.saturating_sub(hb) / 1_000_000),
            phase_arg,
            transitions,
            os_state: pinfo.as_ref().and_then(|p| p.state.clone()),
            wchan: pinfo.as_ref().and_then(|p| p.wchan.clone()),
            utime_ticks: pinfo.as_ref().and_then(|p| p.utime),
            stime_ticks: pinfo.as_ref().and_then(|p| p.stime),
        });
    }

    for (os_tid, pinfo) in proc_tasks {
        let name = pinfo.comm.clone().unwrap_or_else(|| format!("tid-{os_tid}"));
        tid_names.entry(os_tid).or_insert_with(|| name.clone());
        threads.push(ThreadSnapshot {
            slot: None,
            registered: false,
            os_tid,
            crystal_tid: 0,
            name,
            os_comm: pinfo.comm,
            role: "Unregistered".to_owned(),
            phase: "Unknown".to_owned(),
            in_phase_ms: None,
            heartbeat_age_ms: None,
            phase_arg: 0,
            transitions: 0,
            os_state: pinfo.state,
            wchan: pinfo.wchan,
            utime_ticks: pinfo.utime,
            stime_ticks: pinfo.stime,
        });
    }

    let gate = &page.subsystems.crystal_gate;
    let owner_tid = gate.owner_tid.load(Ordering::Acquire);
    let last_frame = gate.last_frame_ns.load(Ordering::Acquire);
    let rflags = gate.run_flags.load(Ordering::Acquire);
    let crystal_gate = CrystalGateSnapshot {
        session_id: gate.session_id.load(Ordering::Relaxed),
        frame_tid: gate.frame_tid.load(Ordering::Relaxed),
        in_frame_tid: gate.in_frame_tid.load(Ordering::Acquire),
        owner_tid,
        owner_name: (owner_tid != 0).then(|| tid_names.get(&owner_tid).cloned().unwrap_or_else(|| format!("tid-{owner_tid}"))),
        pending_waiters: gate.pending_waiters.load(Ordering::Acquire),
        run_flags: rflags,
        run_flag_names: decode_run_flags(rflags),
        total_frames: gate.total_frames.load(Ordering::Relaxed),
        frame_age_ms: (last_frame != 0).then(|| ref_now.saturating_sub(last_frame) / 1_000_000),
        max_gate_wait_ms: gate.max_gate_wait_ns.load(Ordering::Relaxed) as f64 / 1_000_000.0,
    };

    let feed = &page.subsystems.picture_feed;
    let drawing_tid = feed.drawing_tid.load(Ordering::Relaxed);
    let last_swap = feed.last_swap_ns.load(Ordering::Relaxed);
    let picture_feed = PictureFeedSnapshot {
        swaps: feed.swaps.load(Ordering::Relaxed),
        handed: feed.handed.load(Ordering::Relaxed),
        shown: feed.shown.load(Ordering::Relaxed),
        dropped: feed.dropped.load(Ordering::Relaxed),
        repeated: feed.repeated.load(Ordering::Relaxed),
        last_swap_age_ms: (last_swap != 0).then(|| ref_now.saturating_sub(last_swap) / 1_000_000),
        drawing_tid,
        drawing_name: (drawing_tid != 0).then(|| tid_names.get(&drawing_tid).cloned().unwrap_or_else(|| format!("tid-{drawing_tid}"))),
        waiting_taken_target: feed.waiting_taken_target.load(Ordering::Relaxed),
        builder_phase: builder_phase::name(feed.builder_phase.load(Ordering::Relaxed)).to_owned(),
    };

    let audio_raw = &page.subsystems.audio;
    let audio = AudioSnapshot {
        sample_rate: audio_raw.sample_rate.load(Ordering::Relaxed),
        queued_frames: audio_raw.queued_frames.load(Ordering::Relaxed),
        target_frames: audio_raw.target_frames.load(Ordering::Relaxed),
        submitted_frames: audio_raw.submitted_frames.load(Ordering::Relaxed),
        device_open: audio_raw.device_open.load(Ordering::Relaxed) != 0,
    };

    let stalls = detect_stalls(page, ref_now, threshold_ms);
    let events = read_flight_events(page);

    let crash_seq = page.crash.seq.load(Ordering::Acquire);
    let crash = (crash_seq > 0).then(|| {
        let clen = page.crash.len.load(Ordering::Relaxed) as usize;
        CrashBreadcrumbSnapshot {
            seq: crash_seq,
            signal: page.crash.signal.load(Ordering::Relaxed),
            os_tid: page.crash.os_tid.load(Ordering::Relaxed),
            mono_ns: page.crash.mono_ns.load(Ordering::Relaxed),
            text: read_atomic_str(&page.crash.text, Some(clen)),
        }
    });

    let health = if panic_state != 0 || crash.is_some() {
        "CRASHED"
    } else if !stalls.is_empty() {
        "STALLED"
    } else {
        "HEALTHY"
    }
    .to_owned();

    let last_dump_path = if pid == std::process::id() {
        LAST_DUMP_PATH.lock().unwrap_or_else(|p| p.into_inner()).clone()
    } else {
        None
    };

    DiagSnapshot {
        schema: 1,
        source: source.to_owned(),
        health,
        stalls,
        pid,
        alive,
        start_unix_ms,
        uptime_ms: ref_now.saturating_sub(start_mono_ns) / 1_000_000,
        watchdog_age_ms: (wd_beat != 0).then(|| ref_now.saturating_sub(wd_beat) / 1_000_000),
        stall_seq,
        panic_state,
        build_tag,
        ui: UiStateSnapshot { shown_screen, prev_screen, window_flags: wflags, window_flag_names: decode_window_flags(wflags) },
        crystal_gate,
        picture_feed,
        audio,
        threads,
        events,
        crash,
        last_dump_path,
    }
}

/// Captures a snapshot of the current process's live diagnostics page.
pub fn snapshot_current(_flags: u32) -> DiagSnapshot {
    let page = ensure_page();
    snapshot_from_page(page, Path::new("/proc"), mono_now_ns(), stall_threshold_ms(), "live")
}
