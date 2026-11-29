//! Soft integration tests for Eclipse 2.0 Core Debug (`DebugEclipse.qml` and `DesktopDebug.qml`).

use crate::common::{sandbox, wait_for};
use crate::eclipse_resume_oracle::open_eclipse_program;
use core::pin::Pin;
use cxx_qt_lib::QString;
use emusen_client_fixture::library;
use emusen_crystal_client::{Api, Config, Open, Runtime};
use emusen_kit_core::input::UiButton;
use emusen_qt_models::debug_workbench_model::qobject::DebugWorkbenchModel;
use emusen_qt_models::desktop::qobject::DesktopModel;
use emusen_qt_models::screens::qobject::Screens;
use emusen_qt_models::session_model::qobject::SessionModel;

#[test]
fn eclipse_debug_mounts_idle_and_active_session_without_hardcoded_switches() {
    let world = sandbox("qt-app-eclipse-debug", &[("SNES", "Aurora Drift.sfc")]);
    let player = world.dir("Cores");
    world.player_core(&player);
    let api = Api::load(library()).unwrap();
    let config = Config { development: false, cores: Some(Vec::new()), player_cores: Some(vec![player.to_str().unwrap().into()]) };
    let runtime = Runtime::new(&api, &config).unwrap();
    let sha = runtime.cores().unwrap().into_iter().find(|c| c.directory.as_deref() == Some("player")).and_then(|c| c.sha256).unwrap();
    runtime.core_approve(&sha).unwrap();
    let game_path = world.game("Probe.tst", &[0xAA, 0xBB, 0xCC, 0xDD]);
    let sid = runtime.open(&Open { path: Some(game_path.to_str().unwrap().into()), ..Open::default() }).unwrap();

    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = open_eclipse_program(&mut harness, 1280, 800, true, None);

    // Open Big Picture Debug overlay while idle -> Telemetry & DianaSh CLI active, honest idle notice.
    assert!(scene.set_property("program", "debugOpen", "true"));
    wait_for(&mut scene, "debugLoader", "active", "true", 2000);
    wait_for(&mut scene, "debugEclipseCanvas", "visible", "true", 2000);
    assert_eq!(scene.property("debugWorkbench", "hasSession"), "false");
    assert_eq!(scene.property("debugWorkbench", "activeTab"), "telemetry");

    // Inject active session into SessionModel and refresh workbench.
    let sess_ptr = scene.object("session") as *mut SessionModel;
    let dbg_ptr = scene.object("debugWorkbench") as *mut DebugWorkbenchModel;
    assert!(!sess_ptr.is_null() && !dbg_ptr.is_null());
    *unsafe { &*sess_ptr }.shown_handle().lock().unwrap() = Some((runtime.clone(), sid));
    assert!(scene.set_property("debugWorkbench", "open", "false"));
    assert!(scene.set_property("debugWorkbench", "open", "true"));
    wait_for(&mut scene, "debugWorkbench", "hasSession", "true", 2000);

    // Live runControl("stepFrame") uses writable SessionService without READ_ONLY failure and steps frame.
    let before: serde_json::Value = serde_json::from_str(&scene.property("debugWorkbench", "viewJson")).unwrap();
    let f0 = before["frame"].as_u64().unwrap_or(0);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_control(&QString::from("stepFrame"));
    assert!(scene.property("debugWorkbench", "problem").is_empty());
    let mut fi = emusen_crystal_client::frame_info();
    for _ in 0..40 {
        let _ = runtime.frame(sid, &mut fi);
        unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.refresh();
        let after: serde_json::Value = serde_json::from_str(&scene.property("debugWorkbench", "viewJson")).unwrap();
        if after["frame"].as_u64().unwrap_or(0) > f0 {
            break;
        }
        scene.wait(15);
    }
    let after: serde_json::Value = serde_json::from_str(&scene.property("debugWorkbench", "viewJson")).unwrap();
    assert!(after["frame"].as_u64().unwrap_or(0) > f0);

    // Verify interactive debugger controls are instantiated and tab switching works cleanly.
    for control in [
        "debugEclipseStepOverBtn",
        "debugEclipseStepOutBtn",
        "debugEclipseBppBar",
        "debugEclipseMemSpaces",
        "debugEclipseMemAddrInput",
        "debugEclipseMemWriteInput",
        "debugEclipseRegNameInput",
        "debugEclipseRegValInput",
        "debugEclipseBpInput",
        "debugEclipseWatchAddrInput",
    ] {
        assert!(!scene.object(control).is_null(), "DebugEclipse mounts {control}");
    }
    for tab in ["tiles", "memory", "cpu", "breakpoints", "cli"] {
        unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from(tab));
        scene.wait(40);
        assert_eq!(scene.property("debugWorkbench", "activeTab"), tab);
    }
    assert!(scene.set_property("debugWorkbench", "cliTyping", "true"));
    wait_for(&mut scene, "debugEclipseCliKeyboard", "visible", "true", 1000);
    wait_for(&mut scene, "debugEclipseCliKeyboard", "activeFocus", "true", 1000);
    scene.pad(UiButton::Right);
    scene.pad(UiButton::Accept);
    scene.pad(UiButton::Screensaver);
    wait_for(&mut scene, "debugWorkbench", "cliTyping", "false", 1000);
    assert!(!scene.property("debugWorkbench", "cliOutput").is_empty());

    // Switching away from cli closes cliTyping cleanly too.
    assert!(scene.set_property("debugWorkbench", "cliTyping", "true"));
    wait_for(&mut scene, "debugEclipseCliKeyboard", "activeFocus", "true", 1000);
    scene.pad(UiButton::PageDown);
    wait_for(&mut scene, "debugWorkbench", "cliTyping", "false", 1000);

    // RB steps dynamic tab bar cleanly; Back closes DebugEclipse.
    scene.pad(UiButton::PageDown);
    scene.wait(80);
    assert_ne!(scene.property("debugWorkbench", "activeTab"), "cli");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "program", "debugOpen", "false", 2000);

    // F12 and Ctrl+Shift+D toggle Big Picture DebugEclipse cleanly.
    scene.key(0x0100_003b, 0);
    wait_for(&mut scene, "debugEclipseCanvas", "visible", "true", 2000);
    scene.key(0x44, 0x0600_0000);
    wait_for(&mut scene, "debugLoader", "active", "false", 2000);

    // Switch to Desktop Mode: DesktopModel::openSettingsTool(6), Screens::openTool("debug"), and Esc return to Settings (view 2).
    assert!(scene.set_property("program", "bigScreen", "false"));
    wait_for(&mut scene, "desktopShellLoader", "active", "true", 2000);
    assert!(scene.set_property("desktopModel", "view", "2"));
    scene.wait(60);
    let dm_ptr = scene.object("desktopModel") as *mut DesktopModel;
    let sc_ptr = scene.object("screens") as *mut Screens;
    assert!(!dm_ptr.is_null() && !sc_ptr.is_null());
    unsafe { Pin::new_unchecked(&mut *dm_ptr) }.open_settings_tool(6);
    wait_for(&mut scene, "desktopDebug", "visible", "true", 2000);
    assert_eq!(scene.property("desktopModel", "view"), "3");
    scene.key(0x0100_0000, 0);
    wait_for(&mut scene, "desktopModel", "view", "2", 2000);

    unsafe { Pin::new_unchecked(&mut *sc_ptr) }.open_tool_screen(&QString::from("debug"));
    wait_for(&mut scene, "desktopDebug", "visible", "true", 2000);
    assert_eq!(scene.property("desktopModel", "view"), "3");
    scene.key(0x0100_0000, 0);
    wait_for(&mut scene, "desktopModel", "view", "2", 2000);
    assert_ne!(scene.property("screens", "shown"), "Debug");

    *unsafe { &*sess_ptr }.shown_handle().lock().unwrap() = None;
    runtime.close(sid).unwrap();
    scene.assert_quiet();
}
