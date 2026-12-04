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
use std::path::Path;

fn grab_debug_shot(scene: &mut emusen_qt_test::Scene<'_>, name: &str) {
    if let Some(folder) = std::env::var_os("EMUSEN_ECLIPSE_PICTURES") {
        std::fs::create_dir_all(&folder).unwrap();
        scene.wait(120);
        let path = Path::new(&folder).join(name);
        assert!(scene.grab(&path.display().to_string()), "grabbed {}", path.display());
    }
}

fn assert_no_horizontal_overflow(scene: &mut emusen_qt_test::Scene<'_>, win_w: f64, label: &str) {
    let tree = scene.tree();
    for obj in [
        "debugEclipseTopStrip",
        "debugEclipseBodyRow",
        "debugEclipseLeftRail",
        "debugEclipseCenterStage",
        "debugEclipseInspector",
        "debugEclipseMiniScreen",
        "debugEclipseHelpBar",
    ] {
        let idx = tree.find_named(obj).unwrap_or_else(|| panic!("{label}: missing {obj}")) as usize;
        let n = &tree.nodes[idx];
        assert!(n.x >= -1.0, "{label}: {obj} x={} < 0", n.x);
        assert!(n.x + n.w <= win_w + 1.5, "{label}: {obj} right={} > {win_w}", n.x + n.w);
    }
}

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

    // Verify 3-column Eclipse 2.0 zero-overflow geometry at 1280x800, 1920x1200, and 1920x1080 + capture verification PNGs.
    assert_no_horizontal_overflow(&mut scene, 1280.0, "1280x800-telemetry");
    assert_eq!(scene.property("debugEclipseSetRegRow", "visible"), "false", "Set Reg gated when writableRegisters is false");

    // Verify interactive debugger controls are instantiated and tab/sub-tab/zone/HexPad flows work cleanly.
    for control in [
        "debugEclipseStepOverBtn",
        "debugEclipseStepOutBtn",
        "debugEclipseLiveBtn",
        "debugEclipseLeftRail",
        "debugEclipseMiniScreen",
        "debugEclipseCenterStage",
        "debugEclipseInspector",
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
    for tab in ["tiles", "tilemaps", "events", "memory", "cpu", "trace", "breakpoints", "audio", "units", "cli"] {
        unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from(tab));
        scene.wait(40);
        assert_eq!(scene.property("debugWorkbench", "activeTab"), tab);
        if tab == "trace" || tab == "events" || tab == "units" {
            assert_no_horizontal_overflow(&mut scene, 1280.0, &format!("1280x800-{tab}"));
        }
        if tab == "audio" || tab == "units" {
            let notice = if tab == "audio" { "debugEclipseAudioEmpty" } else { "debugEclipseUnitsEmpty" };
            let tree = scene.tree();
            let idx = tree.find_named(notice).unwrap_or_else(|| panic!("missing {notice}")) as usize;
            let n = &tree.nodes[idx];
            assert!(n.w > 100.0, "{notice} width={} <= 100.0", n.w);
        }
    }

    // Exercise LT/RT sub-tab cycling on CPU tool (cpu -> breakpoints -> profile).
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("cpu"));
    scene.wait(60);
    scene.pad(UiButton::Last);
    wait_for(&mut scene, "debugWorkbench", "activeTab", "breakpoints", 1000);
    scene.pad(UiButton::First);
    wait_for(&mut scene, "debugWorkbench", "activeTab", "cpu", 1000);

    // Exercise Zone D-Pad navigation (Zone 0 Rail -> Zone 1 Disasm -> Zone 1 Registers -> Zone 2 Inspector -> back to Zone 0).
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.set_focus_zone(0);
    scene.wait(40);
    scene.pad(UiButton::Right);
    wait_for(&mut scene, "debugWorkbench", "focusZone", "1", 1000);
    scene.pad(UiButton::Right);
    scene.wait(60);
    let cpu_v: serde_json::Value = serde_json::from_str(&scene.property("debugWorkbench", "viewJson")).unwrap();
    assert_eq!(cpu_v["cpuSubPane"], 1);
    scene.pad(UiButton::Right);
    wait_for(&mut scene, "debugWorkbench", "focusZone", "2", 1000);
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "debugWorkbench", "focusZone", "1", 1000);
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "debugWorkbench", "focusZone", "0", 1000);

    // Capture 1920x1200 CPU & Memory+HexPad & 1920x1080 Telemetry & 1280x800 PPU screenshots + zero-overflow checks.
    scene.resize(1920, 1200);
    scene.wait(180);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("cpu"));
    scene.wait(100);
    assert_no_horizontal_overflow(&mut scene, 1920.0, "1920x1200-cpu");
    grab_debug_shot(&mut scene, "debug-cpu-1920x1200.png");

    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("memory"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_memory_cursor(2);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.open_hex_pad(&QString::from("memPoke"), &QString::from("A5"));
    wait_for(&mut scene, "debugEclipseHexPad", "visible", "true", 1000);
    scene.resize(1280, 800);
    scene.wait(180);
    assert_no_horizontal_overflow(&mut scene, 1280.0, "1280x800-mem-hexpad");
    grab_debug_shot(&mut scene, "debug-mem-hexpad-1280x800.png");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "debugEclipseHexPad", "visible", "false", 1000);

    scene.resize(1920, 1080);
    scene.wait(180);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("telemetry"));
    scene.wait(100);
    assert_no_horizontal_overflow(&mut scene, 1920.0, "1920x1080-telemetry");
    grab_debug_shot(&mut scene, "debug-telemetry-1920x1080.png");

    // Exercise Stack Health & Flight Recorder sub-tab via RT (Last), controller X Dump Diagnostics, D-pad pane switch, and 3 aspect ratios.
    let _ = emusen_platform_client::diag::init(emusen_platform_client::diag::INIT_NO_WATCHDOG | emusen_platform_client::diag::INIT_NO_SIGNALS);
    scene.pad(UiButton::Last);
    wait_for(&mut scene, "debugWorkbench", "activeTab", "stack", 1000);
    wait_for(&mut scene, "debugEclipseStackHealth", "visible", "true", 1000);
    let stack_view: serde_json::Value = serde_json::from_str(&scene.property("debugWorkbench", "viewJson")).unwrap();
    assert_eq!(stack_view["inspector"]["kind"].as_str(), Some("stack_thread"), "entering Stack Health must populate thread inspector: {}", stack_view["inspector"]);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.set_focus_zone(1);
    scene.wait(60);
    scene.pad(UiButton::Screensaver);
    scene.wait(120);
    let stack_h: serde_json::Value = serde_json::from_str(&scene.property("debugWorkbench", "stackHealthJson")).unwrap();
    let dumped = stack_h["dumpPath"].as_str().unwrap_or("");
    assert!(!dumped.is_empty() && Path::new(dumped).is_file(), "X button Dump Diagnostics writes valid file: {stack_h}");
    assert_no_horizontal_overflow(&mut scene, 1920.0, "1920x1080-stack");
    grab_debug_shot(&mut scene, "debug-stack-1920x1080.png");

    scene.resize(1920, 1200);
    scene.wait(160);
    scene.pad(UiButton::Right);
    scene.wait(60);
    let stack_h2: serde_json::Value = serde_json::from_str(&scene.property("debugWorkbench", "stackHealthJson")).unwrap();
    assert_eq!(stack_h2["pane"].as_u64(), Some(1), "Right switches Stack Health from Threads to Flight Recorder pane");
    let stack_view2: serde_json::Value = serde_json::from_str(&scene.property("debugWorkbench", "viewJson")).unwrap();
    assert_eq!(stack_view2["inspector"]["kind"].as_str(), Some("stack_event"), "switching to Flight Recorder pane must populate event inspector");
    assert_no_horizontal_overflow(&mut scene, 1920.0, "1920x1200-stack");
    grab_debug_shot(&mut scene, "debug-stack-1920x1200.png");

    scene.resize(1280, 800);
    scene.wait(160);
    scene.pad(UiButton::Left);
    scene.wait(60);
    assert_no_horizontal_overflow(&mut scene, 1280.0, "1280x800-stack");
    grab_debug_shot(&mut scene, "debug-stack-1280x800.png");
    scene.pad(UiButton::First);
    wait_for(&mut scene, "debugWorkbench", "activeTab", "telemetry", 1000);

    scene.resize(1280, 800);
    scene.wait(150);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("cli"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.set_focus_zone(0);
    scene.wait(60);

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

    // RB steps dynamic tool rail cleanly; Back from Zone 0 closes DebugEclipse.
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
    {
        let tree = scene.tree();
        let tb = tree.find_named("desktopDebugToolbar").expect("desktopDebugToolbar") as usize;
        let n = &tree.nodes[tb];
        assert!(n.x + n.w <= 1281.5, "desktopDebugToolbar right={} > 1280", n.x + n.w);
    }
    grab_debug_shot(&mut scene, "debug-desktop-1280x800.png");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("stack"));
    wait_for(&mut scene, "desktopDebugStackHealth", "visible", "true", 1000);
    scene.wait(80);
    grab_debug_shot(&mut scene, "debug-desktop-stack-1280x800.png");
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
