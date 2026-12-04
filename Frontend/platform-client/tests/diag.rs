//! Integration tests for ABI v53 `emusen_diag_*` safe Rust wrappers.

use emusen_client_fixture::{library, World};
use emusen_platform_client::diag::{
    self, builder_phase, window_flags, EventKind, Level, Subsystem, ThreadGuard, ThreadPhase, ThreadRole, INIT_NO_SIGNALS,
    INIT_NO_WATCHDOG,
};
use emusen_platform_client::Platform;
use std::path::Path;
use std::sync::mpsc;

#[test]
fn diag_wrappers_roundtrip_all_abi_v53_exports_and_raii_unregister() {
    let world = World::new("platform-client-diag");
    let _platform = Platform::load(library()).unwrap();
    assert!(diag::is_attached());
    assert!(diag::attached_platform().is_some());

    diag::init(INIT_NO_WATCHDOG | INIT_NO_SIGNALS).unwrap();

    // Verify `spawn_named` enforces `<= 15 B` OS comm, exposes full name, updates phase, and unregisters on exit.
    let (ready_tx, ready_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let handle = diag::spawn_named("frontend-long-worker:alpha", ThreadRole::LibraryWorker, move || {
        let os_name = std::thread::current().name().unwrap_or_default().to_owned();
        diag::set_phase(ThreadPhase::DiskIo, 77);
        ready_tx.send(os_name).unwrap();
        release_rx.recv().unwrap();
        let _pg = diag::phase_guard(ThreadPhase::NetIo, 88);
    });

    let os_name = ready_rx.recv().unwrap();
    assert_eq!(os_name, "frontend-long-w");
    assert!(os_name.len() <= 15);

    diag::set_ui_state(4, 2, window_flags::ACTIVE | window_flags::BIG_SCREEN | window_flags::DEBUG_OPEN);
    diag::set_feed_state(120, 118, 116, 2, 1, 987_654, 4242, builder_phase::BUILDING);
    diag::record(Subsystem::Ui, Level::Info, EventKind::UiScreen, 4, 2, "diag-client-test-event");

    let snap = diag::snapshot(0).unwrap().expect("attached snapshot");
    assert_eq!(snap["schema"].as_u64(), Some(1));
    assert_eq!(snap["ui"]["shown_screen"].as_u64(), Some(4));
    assert_eq!(snap["ui"]["prev_screen"].as_u64(), Some(2));
    assert_eq!(snap["picture_feed"]["swaps"].as_u64(), Some(120));
    assert_eq!(snap["picture_feed"]["handed"].as_u64(), Some(118));
    assert_eq!(snap["picture_feed"]["shown"].as_u64(), Some(116));
    assert_eq!(snap["picture_feed"]["dropped"].as_u64(), Some(2));
    assert_eq!(snap["picture_feed"]["repeated"].as_u64(), Some(1));
    assert_eq!(snap["picture_feed"]["drawing_tid"].as_u64(), Some(4242));
    assert_eq!(snap["picture_feed"]["builder_phase"].as_str(), Some("BUILDING"));

    let threads = snap["threads"].as_array().expect("threads array");
    assert!(
        threads.iter().any(|t| {
            t["name"].as_str() == Some("frontend-long-worker:alpha")
                && t["role"].as_str() == Some("LibraryWorker")
                && t["phase"].as_str() == Some("DiskIo")
                && t["phase_arg"].as_u64() == Some(77)
        }),
        "expected registered worker slot in {threads:?}"
    );
    let events = snap["events"].as_array().expect("events array");
    assert!(
        events.iter().any(|e| {
            e["msg"].as_str() == Some("diag-client-test-event")
                && e["subsystem"].as_str() == Some("ui")
                && e["arg_a"].as_u64() == Some(4)
                && e["arg_b"].as_u64() == Some(2)
        }),
        "expected flight-recorder event in {events:?}"
    );

    release_tx.send(()).unwrap();
    handle.join().unwrap();

    let after = diag::snapshot(0).unwrap().expect("post-exit snapshot");
    let after_threads = after["threads"].as_array().expect("threads array");
    assert!(
        !after_threads.iter().any(|t| t["name"].as_str() == Some("frontend-long-worker:alpha")),
        "ThreadGuard must unregister slot on thread exit"
    );

    // Verify `dump_file` writes valid JSON to an explicit target path.
    let target = world.root.join("Logs").join("diag-client-dump.json");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    let written = diag::dump_file(Some(&target)).unwrap().expect("written path");
    assert_eq!(written, target.to_string_lossy());
    assert!(target.is_file());
    let dumped: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&target).unwrap()).unwrap();
    assert_eq!(dumped["schema"].as_u64(), Some(1));

    // Verify `ThreadGuard` unregisters even if the spawned thread panics.
    let panic_handle = diag::spawn_comm("emu-panic-test", "frontend-panic-worker", ThreadRole::UiWorker, || {
        diag::set_phase(ThreadPhase::ClosingJoin, 99);
        panic!("expected unwind for RAII ThreadGuard verification");
    });
    assert!(panic_handle.join().is_err());
    let after_panic = diag::snapshot(0).unwrap().expect("post-panic snapshot");
    let after_panic_threads = after_panic["threads"].as_array().expect("threads array");
    assert!(
        !after_panic_threads.iter().any(|t| t["name"].as_str() == Some("frontend-panic-worker")),
        "ThreadGuard must unregister slot on unwind"
    );

    // Verify `set_ui_screen` and `update_window_flag` preserve orthogonal window bits.
    diag::set_ui_state(0, 0, window_flags::ACTIVE | window_flags::FULLSCREEN | window_flags::SPLASH);
    diag::set_ui_screen(5, 0, false, false);
    diag::update_window_flag(window_flags::DEBUG_OPEN, true);
    let ui_snap = diag::snapshot(0).unwrap().expect("ui flags snapshot");
    assert_eq!(ui_snap["ui"]["shown_screen"].as_u64(), Some(5));
    assert_eq!(
        ui_snap["ui"]["window_flags"].as_u64(),
        Some((window_flags::ACTIVE | window_flags::FULLSCREEN | window_flags::SPLASH | window_flags::DEBUG_OPEN) as u64)
    );

    // Verify `dump_file` rejects interior NUL and non-UTF-8 paths before crossing FFI.
    let nul_err = diag::dump_file(Some(Path::new("/tmp/diag\0bad.json"))).unwrap_err();
    assert!(nul_err.to_string().contains("EMUSEN_PLATFORM_BAD_STRING"), "unexpected NUL error: {nul_err}");
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let bad_utf8 = Path::new(OsStr::from_bytes(b"/tmp/diag-\xff.json"));
        let utf8_err = diag::dump_file(Some(bad_utf8)).unwrap_err();
        assert!(utf8_err.to_string().contains("EMUSEN_PLATFORM_BAD_STRING"), "unexpected UTF-8 error: {utf8_err}");
    }
}

#[test]
fn diag_slot_exhaustion_prevents_repeated_or_role_overriding_passive_registration() {
    let _world = World::new("platform-client-diag-slots");
    let _platform = Platform::load(library()).unwrap();
    diag::init(INIT_NO_WATCHDOG | INIT_NO_SIGNALS).unwrap();

    // Fill all 64 thread slots with explicit tokens so subsequent registrations fail with 0.
    let mut filler_tokens = Vec::new();
    for i in 0..64 {
        let tok = diag::register_thread(&format!("filler-{i}"), ThreadRole::UiWorker);
        if tok == 0 {
            break;
        }
        filler_tokens.push(tok);
    }
    assert!(!filler_tokens.is_empty());

    // Spawn a thread whose ThreadGuard::register fails under exhaustion, then free a slot before `set_phase`.
    let (guard_done_tx, guard_done_rx) = mpsc::channel();
    let (guard_go_tx, guard_go_rx) = mpsc::channel();
    let (guard_checked_tx, guard_checked_rx) = mpsc::channel();
    let guarded = std::thread::Builder::new()
        .name("overflow-guard".to_owned())
        .spawn(move || {
            let guard = ThreadGuard::register("overflow-guard-slot", ThreadRole::LibraryWorker);
            guard_done_tx.send(guard.token()).unwrap();
            guard_go_rx.recv().unwrap();
            diag::set_phase(ThreadPhase::DiskIo, 12);
            guard_checked_tx.send(()).unwrap();
            guard_go_rx.recv().unwrap();
        })
        .unwrap();

    // Also spawn a passive thread whose first `set_phase` fails under exhaustion, then retry after freeing a slot.
    let (passive_done_tx, passive_done_rx) = mpsc::channel();
    let (passive_go_tx, passive_go_rx) = mpsc::channel();
    let (passive_checked_tx, passive_checked_rx) = mpsc::channel();
    let passive = std::thread::Builder::new()
        .name("overflow-pass".to_owned())
        .spawn(move || {
            diag::set_phase(ThreadPhase::NetIo, 1);
            passive_done_tx.send(()).unwrap();
            passive_go_rx.recv().unwrap();
            diag::set_phase(ThreadPhase::NetIo, 2);
            passive_checked_tx.send(()).unwrap();
            passive_go_rx.recv().unwrap();
        })
        .unwrap();

    assert_eq!(guard_done_rx.recv().unwrap(), 0);
    passive_done_rx.recv().unwrap();

    // Free two slots, then let both threads call `set_phase` again.
    if let Some(tok) = filler_tokens.pop() {
        assert!(diag::unregister_thread(tok));
    }
    if let Some(tok) = filler_tokens.pop() {
        assert!(diag::unregister_thread(tok));
    }
    guard_go_tx.send(()).unwrap();
    passive_go_tx.send(()).unwrap();
    guard_checked_rx.recv().unwrap();
    passive_checked_rx.recv().unwrap();

    let snap = diag::snapshot(0).unwrap().expect("exhaustion snapshot");
    let threads = snap["threads"].as_array().expect("threads array");
    assert!(
        !threads.iter().any(|t| {
            t["registered"].as_bool() == Some(true)
                && matches!(t["name"].as_str(), Some("overflow-guard" | "overflow-guard-slot" | "overflow-pass"))
        }),
        "failed ThreadGuard or passive thread must not lazily register later: {threads:?}"
    );

    guard_go_tx.send(()).unwrap();
    passive_go_tx.send(()).unwrap();
    guarded.join().unwrap();
    passive.join().unwrap();
    for tok in filler_tokens {
        let _ = diag::unregister_thread(tok);
    }
}

#[test]
fn diag_passive_thread_unregisters_cleanly_on_tls_teardown_without_panic() {
    let _world = World::new("platform-client-diag-passive-drop");
    let _platform = Platform::load(library()).unwrap();
    diag::init(INIT_NO_WATCHDOG | INIT_NO_SIGNALS).unwrap();

    let (ready_tx, ready_rx) = mpsc::channel();
    let (exit_tx, exit_rx) = mpsc::channel();
    let handle = std::thread::Builder::new()
        .name("passive-render".to_owned())
        .spawn(move || {
            let token = diag::ensure_current_thread("passive-qt-render", ThreadRole::QtRender);
            diag::set_phase(ThreadPhase::QtRenderDraw, 1);
            ready_tx.send(token).unwrap();
            exit_rx.recv().unwrap();
        })
        .unwrap();

    let token = ready_rx.recv().unwrap();
    assert_ne!(token, 0, "passive thread should acquire a diagnostics slot");
    let during = diag::snapshot(0).unwrap().expect("snapshot while passive thread runs");
    assert!(
        during["threads"].as_array().unwrap().iter().any(|t| {
            t["registered"].as_bool() == Some(true)
                && t["name"].as_str() == Some("passive-qt-render")
                && t["role"].as_str() == Some("QtRender")
                && t["phase"].as_str() == Some("QtRenderDraw")
        }),
        "expected registered passive thread in snapshot"
    );

    exit_tx.send(()).unwrap();
    handle.join().expect("PassiveSlot::drop must not panic during TLS teardown");

    let after = diag::snapshot(0).unwrap().expect("snapshot after passive thread exit");
    assert!(
        !after["threads"].as_array().unwrap().iter().any(|t| {
            t["registered"].as_bool() == Some(true) && t["name"].as_str() == Some("passive-qt-render")
        }),
        "PassiveSlot::drop must unregister the slot on thread exit"
    );
}
