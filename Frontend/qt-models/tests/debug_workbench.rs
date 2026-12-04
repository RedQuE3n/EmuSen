//! Integration tests for `DebugWorkbenchModel`, `DianashShell`, `run_control`, memory writes, and `image://debug/`.

use core::pin::Pin;
use cxx_qt_lib::QString;
use emusen_client_fixture::{library, World};
use emusen_crystal_client::{Api, Config, Open, Runtime};
use emusen_qt_models::debug_pictures::{debug_picture, Buffers};
use emusen_qt_models::debug_workbench::{dispatch_diag_op, DebugSource, LiveDebugSource};
use emusen_qt_models::debug_workbench_model::qobject::DebugWorkbenchModel;
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_test::Harness;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[test]
fn debug_workbench_model_handles_idle_session_cli_memory_and_image_provider() {
    let world = World::new("models-debug-workbench");
    let player = world.dir("Cores");
    world.player_core(&player);
    let api = Api::load(library()).unwrap();
    let config = Config { development: false, cores: Some(Vec::new()), player_cores: Some(vec![player.to_str().unwrap().into()]) };
    let runtime = Runtime::new(&api, &config).unwrap();
    let sha = runtime.cores().unwrap().into_iter().find(|c| c.directory.as_deref() == Some("player")).and_then(|c| c.sha256).unwrap();
    runtime.core_approve(&sha).unwrap();

    let game_path = world.game("ProbeGame.tst", &[0x11, 0x22, 0x33, 0x44]);
    let sid = runtime.open(&Open { path: Some(game_path.to_str().unwrap().into()), ..Open::default() }).unwrap();

    let qml = world.root.join("DebugScene.qml");
    std::fs::write(
        &qml,
        r#"import QtQuick
import EmuSen.Models

Window {
    id: root
    objectName: "scene"
    width: 320
    height: 200
    SessionModel { id: sess; objectName: "session" }
    SysTelemetryModel { id: tel; objectName: "telemetry" }
    DebugWorkbenchModel {
        id: dbg
        objectName: "debugModel"
        session: sess
        telemetry: tel
        open: true
    }
}
"#,
    )
    .unwrap();

    let mut harness = Harness::new();
    let mut scene = harness.load(&format!("file://{}", qml.display()), 320, 200);
    assert!(scene.set_property("debugModel", "platformLibrary", library().to_str().unwrap()));
    assert_eq!(scene.property("debugModel", "hasSession"), "false");

    let idle: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    assert_eq!(idle["hasSession"], false);
    assert!(idle["panelNotice"].as_str().unwrap().contains("No active emulation session"));

    // Run `sysinfo` CLI cleanly while idle.
    let dbg_ptr = scene.object("debugModel") as *mut DebugWorkbenchModel;
    assert!(!dbg_ptr.is_null());
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_cli(&QString::from("sysinfo"));
    let sys_out = scene.property("debugModel", "cliOutput");
    assert!(!sys_out.is_empty());

    // Attach active session handle into SessionModel's shown handle and refresh workbench.
    let sess_ptr = scene.object("session") as *mut SessionModel;
    assert!(!sess_ptr.is_null());
    {
        let sess_ref = unsafe { &*sess_ptr };
        *sess_ref.shown_handle().lock().unwrap() = Some((runtime.clone(), sid));
    }
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.refresh();
    assert_eq!(scene.property("debugModel", "hasSession"), "true");

    let active: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    assert_eq!(active["hasSession"], true);
    let spaces = active["spaces"].as_array().unwrap();
    assert!(!spaces.is_empty());

    // Exercise `mem` CLI and `writeMemory` / `problem` surfacing.
    let space_name = spaces[0]["name"].as_str().unwrap();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_cli(&QString::from(format!("mem {space_name} 0 16").as_str()));
    assert!(!scene.property("debugModel", "cliOutput").is_empty());

    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.write_memory(&QString::from("ZZ"), &QString::from("AA"), 1);
    assert!(!scene.property("debugModel", "problem").is_empty());
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.clear_problem();
    assert!(scene.property("debugModel", "problem").is_empty());

    // Exercise live `runControl("stepFrame")` and verify no `READ_ONLY` rejection and frame advances.
    let f0 = active["frame"].as_u64().unwrap_or(0);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_control(&QString::from("stepFrame"));
    assert!(scene.property("debugModel", "problem").is_empty(), "problem={}", scene.property("debugModel", "problem"));
    let mut fi = emusen_crystal_client::frame_info();
    for _ in 0..40 {
        let _ = runtime.frame(sid, &mut fi);
        unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.refresh();
        let after: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
        if after["frame"].as_u64().unwrap_or(0) > f0 {
            break;
        }
        scene.wait(15);
    }
    let after: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    assert!(after["frame"].as_u64().unwrap_or(0) > f0);

    // Verify `image://debug/` provider resolves cached atlas, tilemap render, sprite cell slicing, and rejects unknown kind.
    let bufs: Buffers = Arc::new(Mutex::new(HashMap::new()));
    bufs.lock().unwrap().insert("tile_atlas".into(), (vec![255u8; 64 * 4], 8, 8));
    bufs.lock().unwrap().insert("tilemap_render".into(), (vec![128u8; 16 * 16 * 4], 16, 16));
    bufs.lock().unwrap().insert("sprite_atlas".into(), (vec![200u8; 256 * 16 * 4], 256, 16));
    bufs.lock().unwrap().insert("hw_events".into(), (vec![96u8; 341 * 262 * 4], 341, 262));
    bufs.lock().unwrap().insert("gfx_tilemap_0".into(), (vec![64u8; 32 * 32 * 4], 32, 32));
    assert!(debug_picture(&bufs, Some(&runtime), Some(sid), "tile_atlas").is_some());
    assert!(debug_picture(&bufs, Some(&runtime), Some(sid), "tilemap_render").is_some());
    assert!(debug_picture(&bufs, Some(&runtime), Some(sid), "hw_events").is_some());
    assert!(debug_picture(&bufs, Some(&runtime), Some(sid), "gfx_tilemap_0").is_some());
    let sp0 = debug_picture(&bufs, Some(&runtime), Some(sid), "sprite/0").expect("sprite/0 sliced from sprite_atlas");
    assert_eq!((sp0.1, sp0.2, sp0.0.len()), (16, 16, 16 * 16 * 4));
    assert!(debug_picture(&bufs, Some(&runtime), Some(sid), "unknown_kind").is_none());

    // Verify Memory cursor selection updates Object Inspector probe and HexPad seek/poke flow.
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("memory"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_memory_cursor(4);
    let mem_view: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    assert_eq!(mem_view["inspector"]["kind"], "memory");
    assert_eq!(mem_view["inspector"]["addr"], 4);
    assert!(!scene.property("debugModel", "memoryRowsJson").is_empty());

    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.open_hex_pad(&QString::from("memSeek"), &QString::from(""));
    assert_eq!(scene.property("debugModel", "hexPadOpen"), "true");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.hex_pad_press(1);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.hex_pad_press(0);
    assert_eq!(scene.property("debugModel", "hexPadValue"), "10");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.hex_pad_press(19);
    assert_eq!(scene.property("debugModel", "hexPadOpen"), "false");
    let sought: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    assert_eq!(sought["memoryAddrHex"], "000010");

    // Verify CLI clears draft on submit and recalls history with Up/Down.
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.set_cli_draft(QString::from("sysinfo"));
    assert_eq!(scene.property("debugModel", "cliDraft"), "sysinfo");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_cli(&QString::from("sysinfo"));
    assert!(scene.property("debugModel", "cliDraft").is_empty());
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.recall_cli_history(-1);
    assert_eq!(scene.property("debugModel", "cliDraft"), "sysinfo");

    // Step tabs and verify activeTab changes cleanly.
    let start_tab = scene.property("debugModel", "activeTab");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.step_tab(1);
    assert_ne!(scene.property("debugModel", "activeTab"), start_tab);

    // Exercise CLI virtual keyboard toggle and audio D-pad cursor navigation.
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("cli"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.set_focus_zone(1);
    assert_eq!(scene.property("debugModel", "cliTyping"), "false");
    assert!(unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.handle_key(0x0100_0004, 0));
    assert_eq!(scene.property("debugModel", "cliTyping"), "true");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.finish_cli_typing(true, &QString::from("sysinfo"));
    assert_eq!(scene.property("debugModel", "cliTyping"), "false");

    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("audio"));
    assert!(unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.handle_key(0x0100_0015, 0));
    assert!(unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.handle_key(0x0100_0013, 0));

    // Exercise SessionService v1.6 wrappers (freezes, labels, coverage, profiler, units, phases, counters, audio_peek_samples).
    {
        let svc = runtime.session_service(sid, 0).unwrap();
        let src = LiveDebugSource { service: &svc, session: sid };
        let fid = src.freeze_add(space_name, 0, 0x5A).unwrap();
        assert!(src.freezes().unwrap().as_array().is_some_and(|a| !a.is_empty()));
        src.freeze_remove(fid as u32).unwrap();

        src.label_add(0x0010, "ResetVec", Some("entry")).unwrap();
        assert!(src.labels().unwrap().as_array().is_some_and(|a| a.iter().any(|l| l["name"] == "ResetVec")));
        src.label_remove(Some("ResetVec"), 0x0010).unwrap();

        let _ = src.coverage_status(0).unwrap();
        let _ = src.profile_status(0).unwrap();
        let _ = src.profile_hottest(0, 8).unwrap();
        let _ = src.units_json().unwrap();
        let _ = src.telemetry_phases().unwrap();
        let _ = src.telemetry_counters().unwrap();
        let _ = src.audio_peek_samples().unwrap();

        // Confirm dispatch_diag_op calls real SessionService coverage/profile methods (never returns stub error).
        for (kind, act) in [("coverage", "arm"), ("coverage", "disarm"), ("coverage", "clear"), ("profile", "arm"), ("profile", "disarm"), ("profile", "clear")] {
            if let Err(err) = dispatch_diag_op(&svc, sid, 0, kind, act) {
                assert!(!err.contains("require SessionService v1.6"), "unexpected stub error: {err}");
            }
        }
    }

    // Verify Telemetry tab exposes v1.6 corePhases (with ms/percentText) and coreCounters tiles.
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("telemetry"));
    let tel_view: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    let phases = tel_view["corePhases"].as_array().unwrap();
    assert!(phases.iter().all(|p| p["name"].is_string() && p["percentText"].is_string() && p["ms"].is_f64()));
    let counters = tel_view["coreCounters"].as_array().unwrap();
    assert!(!counters.is_empty(), "expected v1.6 TELEMETRY_COUNTERS from V1TestCore");
    assert!(counters.iter().all(|c| c["label"].is_string() && c["valueText"].is_string()));

    // Verify queued runControl("pause") + runControl("resume") round-trip without re-entrant aliasing.
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_control(&QString::from("pause"));
    scene.wait(60);
    assert!(scene.property("debugModel", "problem").is_empty());
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_control(&QString::from("resume"));
    scene.wait(60);
    assert!(scene.property("debugModel", "problem").is_empty());

    // Verify removeBreakpoint removes a data breakpoint by id without adding a code breakpoint.
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("breakpoints"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.add_data_breakpoint(&QString::from(space_name), &QString::from("12"), &QString::from("write"));
    let bp_added: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    let code_before = bp_added["breakpoints"]["code"].as_array().map_or(0, Vec::len);
    let data_bps = bp_added["breakpoints"]["data"].as_array().cloned().unwrap_or_default();
    let id = data_bps.first().and_then(|b| b["id"].as_i64()).expect("data breakpoint added");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.remove_breakpoint(id as i32);
    let bp_after: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    assert_eq!(bp_after["breakpoints"]["code"].as_array().map_or(0, Vec::len), code_before);
    assert!(bp_after["breakpoints"]["data"].as_array().map_or(true, Vec::is_empty));

    // Verify Phase 2 model properties, memory search/overlays, tilemap toggles, and keyboard purpose routing.
    for prop in ["traceRowsJson", "hwEventsRowsJson", "memSearchRowsJson", "mmioRowsJson"] {
        let parsed: serde_json::Value = serde_json::from_str(&scene.property("debugModel", prop)).unwrap();
        assert!(parsed.is_array(), "{prop} must be a JSON array");
    }
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("memory"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.cycle_mem_search_kind();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_mem_search(&QString::from("11 22"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.toggle_mem_heatmap();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.toggle_mem_cdl_overlay();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.clear_mem_search();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.open_keyboard(&QString::from("memSearch"), &QString::from(""));
    assert_eq!(scene.property("debugModel", "keyboardPurpose"), "memSearch");
    assert_eq!(scene.property("debugModel", "cliTyping"), "true");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.finish_cli_typing(false, &QString::from(""));
    assert_eq!(scene.property("debugModel", "cliTyping"), "false");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.toggle_tilemap_rendered();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.toggle_tilemap_scroll();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.toggle_tilemap_sprites();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.toggle_tilemap_grid();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("trace"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.trace_toggle_arm();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.cdl_toggle_arm();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("events"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.hw_events_toggle_arm();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.hw_events_toggle_which();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.hw_events_toggle_backdrop();
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("units"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_mmio_group(&QString::from("PPU"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.cycle_disasm_hint();
    // Verify select_space clears stale search state and CPU sub-pane controller navigation.
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("memory"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_mem_search(&QString::from("11"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_space(&QString::from(space_name));
    let mem_after_switch: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    assert!(mem_after_switch["memSearch"]["matches"].as_array().unwrap().is_empty());
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("cpu"));
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.set_focus_zone(1);
    let cpu_before: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    if !cpu_before["registers"].as_array().unwrap().is_empty() {
        assert!(unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.handle_key(0x0100_0014, 0));
        let cpu_regs: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
        assert_eq!(cpu_regs["cpuSubPane"], 1);
        assert!(unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.handle_key(0x0100_0012, 0));
        let cpu_dis: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
        assert_eq!(cpu_dis["cpuSubPane"], 0);
    }
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.clear_problem();

    // Verify clearSessionIf / clearTelemetryIf cleanly detach matching peer pointers and refresh view.
    let tel_ptr = scene.object("telemetry");
    let sess_hex = QString::from(format!("{:x}", sess_ptr as usize).as_str());
    let tel_hex = QString::from(format!("{:x}", tel_ptr as usize).as_str());
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.clear_telemetry_if(&tel_hex);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.clear_session_if(&sess_hex);
    assert_eq!(scene.property("debugModel", "hasSession"), "false");

    runtime.close(sid).unwrap();
}
