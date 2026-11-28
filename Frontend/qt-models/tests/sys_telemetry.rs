//! Integration tests for `SysTelemetryModel` QObject: 1000 ms background polling, `active` gating, error propagation, and clean Drop.

use emusen_client_fixture::{library, World};
use emusen_platform_client::galaxia::consts::MODEL_APP_SETTINGS;
use emusen_platform_client::Platform;
use emusen_qt_test::Harness;

#[test]
fn sys_telemetry_model_polls_background_and_stops_cleanly_on_drop() {
    assert!(!emusen_qt_models::words::DESKTOP_STRIP_DEBUG.is_empty());
    let world = World::new("models-sys-telemetry");
    let roms = world.dir("Roms/SNES");
    std::fs::write(roms.join("Synthetic.sfc"), vec![0u8; 2048]).unwrap();
    let saves = world.dir("Saves");
    std::fs::write(saves.join("test.srm"), vec![0u8; 512]).unwrap();
    let platform = Platform::load(library()).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = serde_json::json!(world.root.join("Roms").to_str().unwrap());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();

    let qml = world.root.join("SysTelemetryScene.qml");
    std::fs::write(
        &qml,
        r#"import QtQuick
import EmuSen.Models

Window {
    id: root
    objectName: "scene"
    width: 320
    height: 200
    SysTelemetryModel {
        id: tel
        objectName: "telemetry"
        active: false
    }
}
"#,
    )
    .unwrap();

    let mut harness = Harness::new();
    let mut scene = harness.load(&format!("file://{}", qml.display()), 320, 200);
    assert_eq!(scene.property("telemetry", "every"), "1000");
    assert_eq!(scene.property("telemetry", "ready"), "false");

    // Verify `active: false` suppresses background polling even once `platformLibrary` is set.
    assert!(scene.set_property("telemetry", "platformLibrary", library().to_str().unwrap()));
    scene.wait(200);
    assert_eq!(scene.property("telemetry", "ready"), "false");

    // Verify invalid library path surfaces an error in `problem` when activated.
    let bad_lib = world.root.join("missing_platform.so");
    assert!(scene.set_property("telemetry", "active", "true"));
    assert!(scene.set_property("telemetry", "platformLibrary", bad_lib.to_str().unwrap()));
    for _ in 0..40 {
        if !scene.property("telemetry", "problem").is_empty() {
            break;
        }
        scene.wait(50);
    }
    assert!(!scene.property("telemetry", "problem").is_empty());

    // Restore valid library and confirm live snapshot clears `problem` and populates all sections.
    assert!(scene.set_property("telemetry", "platformLibrary", library().to_str().unwrap()));
    for _ in 0..80 {
        if scene.property("telemetry", "ready") == "true" && scene.property("telemetry", "problem").is_empty() {
            break;
        }
        scene.wait(50);
    }
    assert_eq!(scene.property("telemetry", "ready"), "true");
    assert!(scene.property("telemetry", "problem").is_empty());
    assert!(scene.property("telemetry", "logicalCores").parse::<i32>().unwrap_or(0) >= 1);
    assert!(scene.property("telemetry", "procPid").parse::<i32>().unwrap_or(0) > 0);
    assert!(scene.property("telemetry", "ramTotalBytes").parse::<i64>().unwrap_or(0) > 0);
    assert!(!scene.property("telemetry", "summaryPill").is_empty());

    let snap: serde_json::Value = serde_json::from_str(&scene.property("telemetry", "snapshotJson")).unwrap();
    assert_eq!(snap["labels"]["hostHeading"], "This Machine");
    assert_eq!(snap["labels"]["processHeading"], "EmuSen Usage");
    assert!(snap["host"]["mounts"].is_array());
    assert!(snap["host"]["perCore"].is_array());
    assert!(snap["process"]["storageRows"].is_array());
}
