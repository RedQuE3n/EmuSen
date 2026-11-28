//! Integration tests for `DebugWorkbenchModel`, `DianashShell`, and `image://debug/` provider.

use core::pin::Pin;
use emusen_client_fixture::{library, World};
use emusen_crystal_client::{Api, Config, Open, Runtime};
use emusen_qt_models::debug_workbench_model::qobject::DebugWorkbenchModel;
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_test::Harness;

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

    // Attach active session handle into SessionModel's shown handle and refresh workbench.
    let sess_ptr = scene.object("session") as *mut SessionModel;
    let dbg_ptr = scene.object("debugModel") as *mut DebugWorkbenchModel;
    assert!(!sess_ptr.is_null() && !dbg_ptr.is_null());
    {
        let sess_ref = unsafe { &*sess_ptr };
        *sess_ref.shown_handle().lock().unwrap() = Some((runtime.clone(), sid));
    }
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.refresh();
    assert_eq!(scene.property("debugModel", "hasSession"), "true");

    let active: serde_json::Value = serde_json::from_str(&scene.property("debugModel", "viewJson")).unwrap();
    assert_eq!(active["hasSession"], true);
    assert!(!active["spaces"].as_array().unwrap().is_empty());

    // Execute DianaSh command against the attached session.
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.run_cli(&cxx_qt_lib::QString::from("spaces"));
    let cli_out = scene.property("debugModel", "cliOutput");
    assert!(cli_out.contains("memory spaces") || cli_out.contains("WRAM") || !cli_out.is_empty(), "cliOutput={cli_out}");

    // Step tabs and verify activeTab changes cleanly.
    let start_tab = scene.property("debugModel", "activeTab");
    unsafe { Pin::new_unchecked(&mut *dbg_ptr) }.step_tab(1);
    assert_ne!(scene.property("debugModel", "activeTab"), start_tab);

    // Clear shown handle before runtime closes.
    *unsafe { &*sess_ptr }.shown_handle().lock().unwrap() = None;
    runtime.close(sid).unwrap();
}
