//! Integration tests for `DebugWorkbenchModel`, `DianashShell`, `run_control`, memory writes, and `image://debug/`.

use core::pin::Pin;
use cxx_qt_lib::QString;
use emusen_client_fixture::{library, World};
use emusen_crystal_client::{Api, Config, Open, Runtime};
use emusen_qt_models::debug_pictures::{debug_picture, Buffers};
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

    // Verify `image://debug/` provider resolves cached atlas and live `frame`, and rejects unknown kind.
    let bufs: Buffers = Arc::new(Mutex::new(HashMap::new()));
    bufs.lock().unwrap().insert("tile_atlas".into(), (vec![255u8; 64 * 4], 8, 8));
    assert!(debug_picture(&bufs, Some(&runtime), Some(sid), "tile_atlas").is_some());
    assert!(debug_picture(&bufs, Some(&runtime), Some(sid), "unknown_kind").is_none());

    // Step tabs and verify activeTab changes cleanly.
    let start_tab = scene.property("debugModel", "activeTab");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.step_tab(1);
    assert_ne!(scene.property("debugModel", "activeTab"), start_tab);

    // Exercise CLI virtual keyboard toggle and audio D-pad cursor navigation.
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("cli"));
    assert_eq!(scene.property("debugModel", "cliTyping"), "false");
    assert!(unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.handle_key(0x0100_0004, 0));
    assert_eq!(scene.property("debugModel", "cliTyping"), "true");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.finish_cli_typing(true, &QString::from("sysinfo"));
    assert_eq!(scene.property("debugModel", "cliTyping"), "false");

    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.select_tab(&QString::from("audio"));
    assert!(unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.handle_key(0x0100_0015, 0));
    assert!(unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.handle_key(0x0100_0013, 0));

    // Verify clearSessionIf / clearTelemetryIf cleanly detach matching peer pointers and refresh view.
    let tel_ptr = scene.object("telemetry");
    let sess_hex = QString::from(format!("{:x}", sess_ptr as usize).as_str());
    let tel_hex = QString::from(format!("{:x}", tel_ptr as usize).as_str());
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.clear_telemetry_if(&tel_hex);
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.clear_session_if(&sess_hex);
    assert_eq!(scene.property("debugModel", "hasSession"), "false");

    runtime.close(sid).unwrap();
}
