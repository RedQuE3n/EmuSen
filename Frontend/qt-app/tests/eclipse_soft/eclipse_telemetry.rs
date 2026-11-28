//! Soft integration tests for Eclipse 2.0 System Telemetry (`SysTelemetryModel` + `DebugEclipse` + `DesktopDebug`).

use crate::common::{sandbox, wait_for};
use emusen_client_fixture::library;
use emusen_qt::MAIN_URL;
use emusen_qt_models::themes;

#[test]
fn eclipse_telemetry_populates_host_and_process_metrics_in_big_picture_and_desktop() {
    let _world = sandbox("qt-app-eclipse-telemetry", &[("NES", "Aurora.nes")]);
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    assert!(scene.set_property("program", "theme", &themes::built_in_folder("eclipse")));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);

    // Confirm background telemetry stays dormant during normal library/gameplay until Debug UI opens.
    assert_eq!(scene.property("sysTelemetry", "active"), "false");

    assert!(scene.set_property("program", "debugOpen", "true"));
    wait_for(&mut scene, "sysTelemetry", "active", "true", 2000);
    wait_for(&mut scene, "sysTelemetry", "ready", "true", 5000);
    wait_for(&mut scene, "debugEclipseTelemetry", "visible", "true", 2000);
    assert!(scene.property("sysTelemetry", "logicalCores").parse::<i32>().unwrap_or(0) >= 1);
    assert!(scene.property("sysTelemetry", "procPid").parse::<i32>().unwrap_or(0) > 0);
    assert!(!scene.property("sysTelemetry", "summaryPill").is_empty());

    assert!(scene.set_property("program", "debugOpen", "false"));
    wait_for(&mut scene, "sysTelemetry", "active", "false", 2000);

    assert!(scene.set_property("program", "bigScreen", "false"));
    assert!(scene.set_property("desktopModel", "view", "3"));
    wait_for(&mut scene, "sysTelemetry", "active", "true", 2000);
    wait_for(&mut scene, "desktopDebugTelemetryView", "visible", "true", 2000);
    assert!(!scene.property("desktopDebugTelemetryPill", "text").is_empty());
    scene.assert_quiet();
}
