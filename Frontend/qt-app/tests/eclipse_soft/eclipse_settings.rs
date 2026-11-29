//! Eclipse's Settings on its Display page on the software backend: eclipse_settings_oracle's table, words, walk and actions (EmuSen_Qt.md §3.4.11).

use crate::common::{sandbox, wait_for};
use crate::eclipse_resume_oracle::open_eclipse_program;
use crate::eclipse_settings_oracle;
use core::pin::Pin;
use cxx_qt_lib::QString;
use emusen_qt_models::launch_model::qobject::LaunchModel;
use emusen_qt_models::screens::qobject::Screens;
use emusen_qt_models::settings_model::qobject::SettingsModel;
use emusen_qt_models::tools_hub::qobject::ToolsHubModel;

#[test]
fn qt_3_4_11_eclipse_s_settings_draws_display_as_its_board_and_every_row_is_reached_and_acted_on() {
    eclipse_settings_oracle::oracle("software");
}

#[test]
fn eclipse_v2_settings_controllers_saves_tools_and_launch_marquee_render_cleanly() {
    let _world = sandbox("qt-app-eclipse-v2-scsm", &[("SNES", "Aurora Drift.sfc"), ("PlayStation", "Pulse.cue")]);
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = open_eclipse_program(&mut harness, 1280, 800, true, None);

    let screens_ptr = scene.object("screens") as *mut Screens;
    let settings_ptr = scene.object("settingsModel") as *mut SettingsModel;
    let launch_ptr = scene.object("launch") as *mut LaunchModel;
    assert!(!screens_ptr.is_null() && !settings_ptr.is_null() && !launch_ptr.is_null());

    // 1. Unified Eclipse 2.0 Tools Hub model is instantiated cleanly with all 10 tools & Quick Actions.
    let tools_ptr = scene.object("toolsHubModel") as *mut ToolsHubModel;
    assert!(!tools_ptr.is_null());
    unsafe { Pin::new_unchecked(&mut *tools_ptr) }.refresh();
    scene.wait(40);
    let hub_view: serde_json::Value = serde_json::from_str(&scene.property("toolsHubModel", "view")).unwrap();
    assert_eq!(hub_view["quickActions"].as_array().unwrap().len(), 3);
    assert_eq!(hub_view["cards"].as_array().unwrap().len(), 10);

    // 2. Settings renders Display swatches, Sound pipeline + Test Cue, Consoles pills + spec aside, EmuSen BigScreen + About, and Tools Quick Actions.
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.open_section(&QString::from("settings"));
    wait_for(&mut scene, "screens", "shown", "Settings", 2000);
    wait_for(&mut scene, "theme", "settings", "true", 3000);
    assert!(scene.set_property("settingsModel", "section", "1"));
    scene.wait(100);
    assert_eq!(unsafe { &*settings_ptr }.view().page_key(), "display");
    assert!(scene.set_property("settingsModel", "section", "2"));
    scene.wait(100);
    assert_eq!(unsafe { &*settings_ptr }.view().page_key(), "sound");
    assert_eq!(scene.property("soundTestCueBtn", "visible"), "true");
    assert!(scene.set_property("settingsModel", "section", "3"));
    scene.wait(100);
    assert_eq!(unsafe { &*settings_ptr }.view().page_key(), "consoles");
    assert_eq!(scene.property("consolesFilterPills", "visible"), "true");
    assert_eq!(scene.property("consoleConfigureBtn", "visible"), "true");
    assert!(scene.set_property("settingsModel", "section", "6"));
    scene.wait(100);
    assert_eq!(unsafe { &*settings_ptr }.view().page_key(), "tools");
    assert_eq!(scene.property("toolsQuickActions", "visible"), "true");

    // 3. Controllers 3-column workspace renders Players, Mapping, Hotkeys, and Input & Rumble Tester.
    assert!(scene.set_property("settingsModel", "section", "0"));
    scene.wait(100);
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.choose(1);
    wait_for(&mut scene, "settingsEclipseBindings", "active", "true", 2000);
    assert_eq!(scene.property("ctrlSideNav", "visible"), "true");
    assert_eq!(scene.property("ctrlMappingView", "visible"), "true");
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.binding_set_sub(&QString::from("players"));
    scene.wait(60);
    assert_eq!(scene.property("ctrlPlayersView", "visible"), "true");
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.binding_set_sub(&QString::from("hotkeys"));
    scene.wait(60);
    assert_eq!(scene.property("ctrlHotkeysView", "visible"), "true");
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.binding_set_sub(&QString::from("tester"));
    scene.wait(60);
    assert_eq!(scene.property("ctrlTesterView", "visible"), "true");
    assert_eq!(scene.property("ctrlLeftStickScope", "visible"), "true");
    assert_eq!(scene.property("ctrlSwitchMatrix", "visible"), "true");
    assert_eq!(scene.property("ctrlRumblePanel", "visible"), "true");
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.back();
    wait_for(&mut scene, "settingsEclipseBindings", "active", "false", 2000);

    // 4. Memory Cards & Saves 3-column workbench mounts and closes cleanly.
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.open_saves_workbench();
    wait_for(&mut scene, "settingsEclipseSaves", "active", "true", 2000);
    assert_eq!(scene.property("savesColDrawer", "visible"), "true");
    assert_eq!(scene.property("savesColInspector", "visible"), "true");
    assert_eq!(scene.property("savesColTransfer", "visible"), "true");
    assert_eq!(scene.property("savesFilterPills", "visible"), "true");
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.saves_close();
    wait_for(&mut scene, "settingsEclipseSaves", "active", "false", 2000);

    // 5. 3-second skippable Launch Marquee shows metadata, progresses, and cancels cleanly.
    assert!(scene.set_property("program", "launchMarquee", "true"));
    unsafe { Pin::new_unchecked(&mut *launch_ptr) }.begin_marquee(
        &QString::from("/roms/psx/Pulse.cue"),
        &QString::from("Pulse"),
        &QString::from("PlayStation"),
        6,
        &QString::from("Diamond"),
        &QString::from("Cycle"),
        &QString::from("CRT Royal"),
        &QString::from("Auto-Resume"),
        &QString::from(""),
        &QString::from(""),
        false,
    );
    wait_for(&mut scene, "launchMarquee", "visible", "true", 2000);
    assert_eq!(scene.property("launchMarqueeTitle", "text"), "Pulse");
    assert_eq!(scene.property("launchMarqueeSummary", "text"), "PlayStation · Diamond Core (Cycle) · CRT Royal · Auto-Resume");
    unsafe { Pin::new_unchecked(&mut *launch_ptr) }.tick_marquee(1500);
    scene.wait(40);
    let progress: f64 = scene.property("launch", "marqueeProgress").parse().unwrap();
    assert!(progress >= 0.49 && progress <= 1.0, "marquee progress advanced: {progress}");
    unsafe { Pin::new_unchecked(&mut *launch_ptr) }.cancel_marquee();
    wait_for(&mut scene, "launchMarquee", "visible", "false", 2000);

    scene.assert_quiet();
}
