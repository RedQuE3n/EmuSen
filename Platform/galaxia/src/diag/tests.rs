use super::layout::zero_page;
use super::runtime::{
    FATAL_SIGNALS, decode_token, ensure_page, handle_sigusr1, init_page_fields, write_atomic_bytes,
};
use super::snapshot::read_self_comm;
use super::threads::crystal_gate_run_state_into;
use super::*;
use std::fs;
use std::mem::{align_of, offset_of, size_of};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use std::sync::Arc;

#[test]
fn shared_page_layout_matches_spec_exactly() {
    assert_eq!(size_of::<DiagSharedPage>(), 65_536);
    assert_eq!(align_of::<DiagSharedPage>(), 64);
    assert_eq!(offset_of!(DiagSharedPage, header), 0x0000);
    assert_eq!(offset_of!(DiagSharedPage, subsystems), 0x0100);
    assert_eq!(offset_of!(DiagSharedPage, threads), 0x0200);
    assert_eq!(offset_of!(DiagSharedPage, flight), 0x2200);
    assert_eq!(offset_of!(DiagSharedPage, crash), 0xE200);
    assert_eq!(size_of::<ThreadSlot>(), 128);
    assert_eq!(size_of::<FlightEntry>(), 96);
    assert_eq!(size_of::<CrashBreadcrumb>(), 7_680);
}

#[test]
fn seqlock_flight_ring_handles_concurrent_writers_without_tearing() {
    let page = Arc::new(zero_page());
    init_page_fields(&page);
    let done = Arc::new(AtomicBool::new(false));
    let mut writers = Vec::new();
    for w in 0..4u64 {
        let p = Arc::clone(&page);
        writers.push(std::thread::spawn(move || {
            for i in 0..400u64 {
                let msg = format!("w{w}-{i}");
                record_into(&p, Subsystem::Crystal as u8, Level::Info as u8, EventKind::Generic as u16, w, i, msg.as_bytes());
            }
        }));
    }
    let reader_page = Arc::clone(&page);
    let reader_done = Arc::clone(&done);
    let reader = std::thread::spawn(move || {
        let mut verified = 0usize;
        while !reader_done.load(Ordering::Acquire) {
            for ev in read_flight_events(&reader_page) {
                let expected = format!("w{}-{}", ev.arg_a, ev.arg_b);
                assert_eq!(ev.msg, expected, "seqlock read tore payload fields");
                verified += 1;
            }
        }
        verified
    });
    for h in writers {
        h.join().unwrap();
    }
    done.store(true, Ordering::Release);
    let _ = reader.join().unwrap();
    let final_events = read_flight_events(&page);
    assert_eq!(final_events.len(), FLIGHT_RING_COUNT);
    for pair in final_events.windows(2) {
        assert!(pair[0].seq < pair[1].seq);
    }
    for ev in final_events {
        assert_eq!(ev.msg, format!("w{}-{}", ev.arg_a, ev.arg_b));
    }
}

#[test]
fn spawn_comm_sets_os_name_and_cleans_up_slot_on_exit_and_panic() {
    let _ = ensure_page();
    let handle = spawn_comm("emu-test-worker-too-long", "test-worker:alpha", ThreadRole::ToolWorker, || {
        let tid = current_os_tid();
        let comm = read_self_comm(tid).unwrap_or_default();
        let snap = snapshot_current(0);
        let found = snap.threads.iter().any(|t| t.registered && t.name == "test-worker:alpha" && t.role == "ToolWorker");
        (comm, found)
    });
    let (comm, found) = handle.join().unwrap();
    assert!(comm.len() <= 15, "comm must fit 15 bytes: {comm}");
    assert_eq!(comm, "emu-test-worker");
    assert!(found);

    let after = snapshot_current(0);
    assert!(!after.threads.iter().any(|t| t.registered && t.name == "test-worker:alpha"));

    let panic_handle = spawn_named("panic-worker-slot", ThreadRole::UiWorker, || {
        panic!("intentional unwind check");
    });
    assert!(panic_handle.join().is_err());
    let after_panic = snapshot_current(0);
    assert!(!after_panic.threads.iter().any(|t| t.registered && t.name == "panic-worker-slot"));
}

#[test]
fn detect_stalls_flags_frame_and_deadlock_phases() {
    let page = zero_page();
    init_page_fields(&page);
    let base = 10_000_000_000u64;
    let slot = &page.threads[0];
    slot.state.store(slot_state::ACTIVE, Ordering::Release);
    slot.generation.store(1, Ordering::Relaxed);
    slot.os_tid.store(4242, Ordering::Relaxed);
    slot.role.store(ThreadRole::SessionFrame as u32, Ordering::Relaxed);
    slot.phase.store(ThreadPhase::InCoreRunFrame as u32, Ordering::Relaxed);
    slot.phase_since_ns.store(base, Ordering::Relaxed);
    let n = write_atomic_bytes(&slot.name, b"session-frame:1");
    slot.name_len.store(n as u32, Ordering::Relaxed);
    page.subsystems.crystal_gate.last_frame_ns.store(base, Ordering::Release);
    page.subsystems.crystal_gate.run_flags.store(0, Ordering::Release);

    assert!(detect_stalls(&page, base + 1_500_000_000, 2_000).is_empty());
    let frame_stalls = detect_stalls(&page, base + 2_500_000_000, 2_000);
    assert_eq!(frame_stalls.len(), 1);
    assert_eq!(frame_stalls[0].kind, "frame_stall");

    page.subsystems.crystal_gate.run_flags.store(run_flags::PAUSED, Ordering::Release);
    assert!(detect_stalls(&page, base + 5_000_000_000, 2_000).is_empty());

    for phase in [ThreadPhase::ClosingJoin, ThreadPhase::InPictureWithdraw, ThreadPhase::WaitingCrystalGate] {
        slot.phase.store(phase as u32, Ordering::Relaxed);
        slot.phase_since_ns.store(base, Ordering::Relaxed);
        let stalls = detect_stalls(&page, base + 2_200_000_000, 2_000);
        assert_eq!(stalls.len(), 1);
        assert_eq!(stalls[0].kind, "phase_deadlock");
        assert_eq!(stalls[0].phase, phase.name());
    }
}

#[test]
fn selftest_and_out_of_band_ebdf_reader_verify_sigusr1_and_proc_enrichment() {
    let report = run_selftest();
    assert!(report.passed, "selftest failed: {report:?}");
    assert!(report.flight_roundtrip);
    assert!(report.watchdog_alive);
    assert!(report.sigusr1_dump_ok);
    let path = report.ebdf_path.expect("linux process maps live .ebdf");
    let snap = read_ebdf_file(Path::new(&path)).expect("O_RDONLY ebdf read must succeed");
    assert_eq!(snap.pid, std::process::id());
    assert!(snap.alive);
    assert!(snap.threads.iter().any(|t| t.name == "emusen-diag-wd" && t.os_state.is_some()));
    assert!(snap.events.iter().any(|e| e.kind == "selftest"));
    let dump = report.dump_path.expect("SIGUSR1 must produce latest.json");
    let json_snap = read_json_dump(Path::new(&dump)).expect("latest.json must parse");
    assert_eq!(json_snap.pid, std::process::id());
}

#[test]
fn watchdog_detects_synthetic_closing_join_stall_and_writes_dump() {
    init(DIAG_INIT_DEFAULT);
    set_stall_threshold_ms(100);
    let page = ensure_page();
    let before_seq = page.header.stall_seq.load(Ordering::Acquire);
    let guard = ThreadGuard::register("synthetic-stall-gui", ThreadRole::QtGui);
    guard.set_phase(ThreadPhase::ClosingJoin, 77);
    let mut detected = false;
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(50));
        if page.header.stall_seq.load(Ordering::Acquire) > before_seq {
            detected = true;
            break;
        }
    }
    drop(guard);
    set_stall_threshold_ms(DEFAULT_STALL_THRESHOLD_MS);
    assert!(detected, "watchdog did not detect synthetic ClosingJoin stall");
    let snap = snapshot_current(0);
    assert!(snap.events.iter().any(|e| e.kind == "stall_detected" && e.msg.contains("ClosingJoin")));
}

#[test]
fn seqlock_lap_guard_prevents_stale_writer_from_clobbering_newer_seq() {
    let page = zero_page();
    init_page_fields(&page);
    let slot = &page.flight[0];
    let old_writing = 1u64;
    let old_commit = 2u64;
    let newer_commit = 1026u64;
    slot.seq.store(newer_commit, Ordering::Release);
    assert!(slot.seq.compare_exchange(old_writing, old_commit, Ordering::Release, Ordering::Relaxed).is_err());
    assert_eq!(slot.seq.load(Ordering::Acquire), newer_commit);
}

#[cfg(target_os = "linux")]
#[test]
fn sigusr1_preserves_errno_and_handlers_use_sa_onstack() {
    init(DIAG_INIT_DEFAULT);
    unsafe {
        let mut cur: libc::sigaction = std::mem::zeroed();
        assert_eq!(libc::sigaction(libc::SIGUSR1, std::ptr::null(), &mut cur), 0);
        assert_ne!(cur.sa_flags & libc::SA_ONSTACK, 0, "SIGUSR1 must set SA_ONSTACK");
        for &sig in &FATAL_SIGNALS {
            let mut fcur: libc::sigaction = std::mem::zeroed();
            assert_eq!(libc::sigaction(sig, std::ptr::null(), &mut fcur), 0);
            assert_ne!(fcur.sa_flags & libc::SA_ONSTACK, 0, "fatal signal {sig} must set SA_ONSTACK");
            assert_ne!(fcur.sa_flags & libc::SA_SIGINFO, 0, "fatal signal {sig} must set SA_SIGINFO");
        }
        *libc::__errno_location() = libc::ENOENT;
        handle_sigusr1(libc::SIGUSR1);
        assert_eq!(*libc::__errno_location(), libc::ENOENT, "handle_sigusr1 must preserve errno");
    }
}

#[test]
fn crystal_gate_unpause_and_session_switch_refresh_last_frame_ns() {
    let page = zero_page();
    init_page_fields(&page);
    let t0 = 10_000_000_000u64;
    let slot = &page.threads[0];
    slot.state.store(slot_state::ACTIVE, Ordering::Release);
    slot.generation.store(1, Ordering::Relaxed);
    slot.os_tid.store(5050, Ordering::Relaxed);
    slot.role.store(ThreadRole::SessionFrame as u32, Ordering::Relaxed);
    slot.phase.store(ThreadPhase::InCoreRunFrame as u32, Ordering::Release);
    slot.phase_since_ns.store(t0, Ordering::Relaxed);
    let n = write_atomic_bytes(&slot.name, b"session-frame:1");
    slot.name_len.store(n as u32, Ordering::Relaxed);

    let gate = &page.subsystems.crystal_gate;
    crystal_gate_run_state_into(gate, 1, 5050, 0, t0);
    gate.total_frames.store(120, Ordering::Relaxed);
    gate.last_frame_ns.store(t0, Ordering::Release);

    // Pause for 5 seconds, then unpause: last_frame_ns must refresh so no false frame_stall fires.
    crystal_gate_run_state_into(gate, 1, 5050, run_flags::PAUSED, t0 + 100_000_000);
    let t_unpause = t0 + 5_000_000_000;
    crystal_gate_run_state_into(gate, 1, 5050, 0, t_unpause);
    assert_eq!(gate.last_frame_ns.load(Ordering::Acquire), t_unpause);
    assert!(detect_stalls(&page, t_unpause + 100_000_000, 2_000).is_empty());

    // Close session 1, then start session 2 after 5 seconds: total_frames resets and last_frame_ns refreshes.
    crystal_gate_run_state_into(gate, 1, 5050, run_flags::CLOSED, t_unpause + 100_000_000);
    let t_sess2 = t_unpause + 5_000_000_000;
    crystal_gate_run_state_into(gate, 2, 5050, 0, t_sess2);
    assert_eq!(gate.total_frames.load(Ordering::Relaxed), 0);
    assert_eq!(gate.last_frame_ns.load(Ordering::Acquire), t_sess2);
    assert!(detect_stalls(&page, t_sess2 + 100_000_000, 2_000).is_empty());
}

#[test]
fn phase_transition_does_not_trigger_false_deadlock_on_stale_timestamp() {
    let _ = ensure_page();
    let guard = ThreadGuard::register("phase-tear-check", ThreadRole::QtGui);
    let (idx, _) = decode_token(guard.token()).unwrap();
    let slot = &ensure_page().threads[idx];
    // Simulate a thread that sat Idle for 10 seconds before entering ClosingJoin.
    slot.phase.store(ThreadPhase::Idle as u32, Ordering::Release);
    slot.phase_since_ns.store(mono_now_ns().saturating_sub(10_000_000_000), Ordering::Relaxed);
    guard.set_phase(ThreadPhase::ClosingJoin, 1);
    let stalls = detect_stalls(ensure_page(), mono_now_ns(), 2_000);
    assert!(!stalls.iter().any(|s| s.thread_name == "phase-tear-check"), "stale Idle timestamp leaked into ClosingJoin: {stalls:?}");
}

#[test]
fn reinstall_panic_breadcrumb_hook_writes_once_when_double_chained() {
    let _ = ensure_page();
    install_panic_breadcrumb_hook();
    reinstall_panic_breadcrumb_hook();
    reinstall_panic_breadcrumb_hook();
    let h = spawn_named("panic-once-check", ThreadRole::UiWorker, || {
        panic!("breadcrumb-once-check");
    });
    assert!(h.join().is_err());
    let events = read_flight_events(ensure_page());
    let count = events.iter().filter(|e| e.kind == "panic" && e.msg.contains("breadcrumb-once-check")).count();
    assert_eq!(count, 1, "double-chained panic hook must record breadcrumb exactly once");
}

#[test]
fn stale_ebdf_rotation_preserves_crashed_and_prunes_to_sixteen() {
    let dir = std::env::temp_dir().join(format!("galaxia-diag-prune-{}-{}", std::process::id(), mono_now_ns()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("live-99999999.ebdf"), vec![0u8; 64]).unwrap();
    for i in 0..20 {
        let p = dir.join(format!("crashed-{i}.ebdf"));
        fs::write(&p, vec![0u8; 32]).unwrap();
    }
    rotate_and_prune_dir(&dir);
    assert!(!dir.join("live-99999999.ebdf").exists());
    let crashed_count = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("crashed-"))
        .count();
    assert_eq!(crashed_count, MAX_RETAINED_FILES);
    let _ = fs::remove_dir_all(&dir);
}
