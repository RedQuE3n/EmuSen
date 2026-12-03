//! Oracle for Eclipse 2.0 Controllers 3-column workspace (Players, Button & Key Mapping, Hotkeys, Input & Rumble Tester) and Reference fallback.
#![allow(dead_code)]

use crate::common::wait_for;
use crate::eclipse_board::{boxes, picture, read};
use crate::eclipse_pad::{focused, press};
use crate::eclipse_settings_oracle::{at, settings, settle, shown};
use cxx_qt::casting::Upcast;
use emusen_client_fixture::library;
use emusen_kit_core::input::PadControl;
use emusen_platform_client::bindings::consts as binding_files;
use emusen_platform_client::galaxia::consts::MODEL_APP_SETTINGS;
use emusen_platform_client::Platform;
use emusen_qt::MAIN_URL;
use emusen_qt_models::library_model::qobject::QAbstractListModel;
use emusen_qt_models::settings_model::qobject::SettingsModel;
use emusen_qt_models::themes;
use emusen_qt_test::harness::SIZES;
use emusen_qt_test::virtual_pad::{Sdl, VirtualPad};
use emusen_qt_test::Scene;

const WORLD_JSON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../qt-app/tests/eclipse/settings_s6_world.json");

fn until(scene: &mut Scene<'_>, what: &str, mut pred: impl FnMut(&mut Scene<'_>) -> bool) {
    for _ in 0..100 {
        if pred(scene) {
            return;
        }
        scene.wait(50);
    }
    panic!("timed out waiting for {what}");
}

fn press_crossing(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, control: PadControl, what: &str, mut done: impl FnMut(&mut Scene<'_>) -> bool) {
    let code = emusen_qt_endymion::reading::sdl_button(control).expect("pad button");
    sdl.press(pad, code, true);
    until(scene, what, &mut done);
    sdl.press(pad, code, false);
    scene.wait(80);
}

fn centre(scene: &mut Scene<'_>, name: &str) -> (f64, f64) {
    let tree = scene.tree();
    let n = tree.nodes.iter().rev().find(|n| n.name == name && n.visible).unwrap_or_else(|| panic!("{name} is drawn"));
    (n.x + n.w / 2.0, n.y + n.h / 2.0)
}

fn pad_meta(scene: &mut Scene<'_>) -> serde_json::Value {
    serde_json::from_str(&scene.property("settingsModel", "bindingsPad")).expect("bindingsPad JSON")
}

fn grab_both_aspects(scene: &mut Scene<'_>, prefix: &str, backend: &str) {
    let Some(folder) = std::env::var_os("EMUSEN_ECLIPSE_PICTURES") else { return };
    std::fs::create_dir_all(&folder).unwrap();
    for (width, height) in [(1920, 1200), (1920, 1080)] {
        scene.resize(width, height);
        scene.wait(300);
        let path = std::path::Path::new(&folder).join(format!("{prefix}-{width}x{height}-{backend}.png"));
        assert!(scene.grab(&path.display().to_string()), "{} is grabbed", path.display());
    }
    scene.resize(1280, 800);
    scene.wait(200);
}

fn check_workspace_sizes(scene: &mut Scene<'_>, differences: &mut Vec<String>) {
    for (width, height) in SIZES {
        scene.resize(width, height);
        scene.wait(250);
        let tree = scene.tree();
        let unit: f64 = read(&tree, "controllersEclipse", "unit").parse().expect("controllersEclipse unit");
        let got = boxes(&tree, unit);
        let at_size = format!("controllers {width}x{height}");
        for req in [
            "controllersBoard",
            "ctrlSideNav",
            "ctrlSidebarFlick",
            "ctrlNav.0",
            "ctrlNav.1",
            "ctrlNav.2",
            "ctrlNav.3",
            "ctrlModePad",
            "ctrlModeKey",
            "ctrlPlayerTabs",
            "ctrlPlayerTab.1",
            "ctrlPlayerTab.2",
            "ctrlMappingView",
            "ctrlConsoleHeading",
            "ctrlPadDrawing",
            "ctrlDetailHeading",
            "ctrlWizardBtn",
            "ctrlResetAllBtn",
            "ctrlFooterHelp",
            "ctrlHelpLbRb",
            "help-Player",
        ] {
            if !shown(scene, req) {
                differences.push(format!("{at_size}: {req} is not drawn"));
            }
        }
        assert!(!shown(scene, "ctrlBackBtn"), "{at_size}: ctrlBackBtn must not be drawn");
        let foot = tree.nodes.iter().rev().find(|n| n.name == "ctrlFooterHelp" && n.visible).unwrap_or_else(|| panic!("{at_size}: ctrlFooterHelp missing"));
        assert!(foot.x + foot.w <= f64::from(width) - 32.0, "{at_size}: ctrlFooterHelp right {} exceeds {}", foot.x + foot.w, f64::from(width) - 32.0);
        if let (Some(nav), Some(view)) = (got.get("ctrlSideNav"), got.get("ctrlMappingView")) {
            if view.x <= nav.right() {
                differences.push(format!("{at_size}: ctrlMappingView x={} overlaps ctrlSideNav right={}", view.x, nav.right()));
            }
        }
        let pic = read(&tree, "ctrlPadDrawing", "source");
        if !pic.starts_with("data:image/svg+xml;utf8,") {
            differences.push(format!("{at_size}: ctrlPadDrawing source missing SVG data URL: {pic:?}"));
        }
    }
    scene.resize(1280, 800);
    scene.wait(250);
}

fn with_pad_world(tag: &str, f: impl FnOnce(&mut Scene<'_>, &Sdl, &VirtualPad, &str)) {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let _kwin = if std::env::var_os("EMUSEN_QT_GPU").is_some() {
        let kwin = emusen_qt_test::compositor::Compositor::start(1920, 1200);
        kwin.watch(300);
        std::env::set_var("QT_QUICK_BACKEND", "rhi");
        std::env::set_var("QSG_RHI_BACKEND", "vulkan");
        std::env::set_var("QSG_RENDER_LOOP", "threaded");
        Some(kwin)
    } else {
        None
    };
    let world = emusen_client_fixture::World::new(tag);
    let game_path = world.dir("Roms/snes").join("Hero.sfc");
    std::fs::write(&game_path, vec![0u8; 4096]).unwrap();
    let platform = Platform::load(library()).unwrap();
    let mut stored = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    stored["RomDirectory"] = serde_json::json!(world.root.join("Roms").to_str().unwrap());
    stored["SwapPadButtons"] = serde_json::json!(false);
    stored["AnalogStickAsDpad"] = serde_json::json!(true);
    stored["StickDeadzone"] = serde_json::json!(0.12);
    stored["Rumble"] = serde_json::json!(true);
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &stored).unwrap();
    let pad_defaults = platform.bindings_defaults(binding_files::GAMEPAD).unwrap();
    platform.bindings_save(binding_files::GAMEPAD, &serde_json::json!({ "Consoles": { "SNES": pad_defaults }, "Players": {} })).unwrap();
    let power = world.power_supply().join("BAT0");
    std::fs::create_dir_all(&power).unwrap();
    for (key, value) in [("type", "Battery"), ("capacity", "82"), ("status", "Discharging")] {
        std::fs::write(power.join(key), format!("{value}\n")).unwrap();
    }
    let sdl = Sdl::open();
    let pad = sdl.attach("Simulated pad", 0x045e, 0x028e);
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("clock", "now", &emusen_qt_models::words::now().to_string()));
    assert!(scene.set_property("program", "onlyPads", &pad.id.to_string()));
    assert!(scene.set_property("settingsModel", "world", WORLD_JSON));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);
    scene.run_pad_clock();
    for _ in 0..40 {
        if focused(&mut scene) == "place.0" {
            break;
        }
        scene.wait(50);
    }
    for _ in 0..5 {
        press(&mut scene, &sdl, &pad, PadControl::Right);
    }
    press(&mut scene, &sdl, &pad, PadControl::South);
    wait_for(&mut scene, "screens", "shown", "Settings", 2000);
    assert!(scene.set_property("program", "theme", &themes::built_in_folder("eclipse")));
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    for _ in 0..40 {
        if scene.property("theme", "settings") == "true" {
            break;
        }
        scene.wait(50);
    }
    assert_eq!(scene.property("theme", "settings"), "true", "Eclipse draws Settings");
    let game_str = game_path.display().to_string();
    f(&mut scene, &sdl, &pad, &game_str);
    sdl.detach(pad);
    drop(scene);
    drop(harness);
    drop(_kwin);
}

pub fn oracle(backend: &str) {
    with_pad_world(&format!("qt-app-eclipse-pad-{backend}"), |scene, sdl, pad, game_path| {
        let mut differences = Vec::new();
        // Open Controller bindings from Controllers row 1.
        assert_eq!(settings(scene).shown_rows()[1].id, "bindings");
        press(scene, sdl, pad, PadControl::Down);
        settle(scene);
        press_crossing(scene, sdl, pad, PadControl::South, "ControllersEclipse shown", |s| s.property("settingsModel", "bindingsShown") == "true" && shown(s, "controllersBoard"));
        assert_eq!(scene.property("theme", "holdsFocus"), "false", "themeHost yields focus while Eclipse bindings runs");

        let meta = pad_meta(scene);
        assert_eq!(meta["subIndex"].as_i64(), Some(1), "opens on Mapping sub-view");
        assert_eq!(meta["console"].as_str(), Some("Super Nintendo"), "opens on SNES");
        assert_eq!(meta["controlsList"].as_array().map(|a| a.len()), Some(12), "SNES lists 12 controls");
        assert_eq!(read(&scene.tree(), "ctrlConsoleHeading", "text"), "Super Nintendo");
        check_workspace_sizes(scene, &mut differences);
        grab_both_aspects(scene, "eclipse-pad-buttons", backend);

        // D-Pad steps focus sequentially down 0..3 and back up 3..0.
        assert_eq!(pad_meta(scene)["focus"].as_i64(), Some(0));
        for expected in 1..=3 {
            press(scene, sdl, pad, PadControl::Down);
            until(scene, "Down steps focus", |s| pad_meta(s)["focus"].as_i64() == Some(expected));
        }
        for expected in (0..=2).rev() {
            press(scene, sdl, pad, PadControl::Up);
            until(scene, "Up steps focus", |s| pad_meta(s)["focus"].as_i64() == Some(expected));
        }

        // RB and LB cycle consoles cleanly between Super Nintendo and PlayStation.
        press(scene, sdl, pad, PadControl::RightShoulder);
        until(scene, "RB cycles to PlayStation", |s| read(&s.tree(), "ctrlConsoleHeading", "text") == "PlayStation");

        // Stick rebinding on PlayStation: focus LeftY- (row 16), tilt Right Stick Up to rebind, clear via X, reset via Y.
        let psx_meta = pad_meta(scene);
        let stick_idx = psx_meta["controlsList"].as_array().unwrap().iter().position(|r| r["id"] == "LeftY-").expect("PSX LeftY- row");
        assert_eq!(psx_meta["controlsList"][stick_idx]["label"].as_str(), Some("Left stick up"));
        assert_eq!(psx_meta["controlsList"][stick_idx]["bound"].as_str(), Some("Left Stick Up"));
        assert_eq!(psx_meta["controlsList"][stick_idx]["bindable"].as_bool(), Some(true));
        for step in 1..=stick_idx {
            press(scene, sdl, pad, PadControl::Down);
            until(scene, "Down steps to stick row", |s| pad_meta(s)["focus"].as_i64() == Some(step as i64));
        }
        press(scene, sdl, pad, PadControl::South);
        until(scene, "stick rebind popup opens", |s| s.property("settingsModel", "listeningPad") == "true");
        sdl.axis(pad, 3, -30000);
        until(scene, "Right Stick Up captured onto Left stick up", |s| {
            s.property("settingsModel", "listeningPad") == "false"
                && pad_meta(s)["controlsList"][stick_idx]["bound"].as_str() == Some("Right Stick Up")
        });
        sdl.axis(pad, 3, 0);
        settle(scene);
        // Inline row Reset pill restores the default stick input rather than clearing to Unbound.
        let (rx, ry) = centre(scene, &format!("ctrlRowReset.{stick_idx}"));
        scene.click(rx, ry);
        until(scene, "row Reset pill restores Left Stick Up", |s| pad_meta(s)["controlsList"][stick_idx]["bound"].as_str() == Some("Left Stick Up"));
        press(scene, sdl, pad, PadControl::West);
        until(scene, "stick cleared to Unbound", |s| pad_meta(s)["controlsList"][stick_idx]["bound"].as_str() == Some("Unbound"));
        press(scene, sdl, pad, PadControl::North);
        until(scene, "stick reset to Left Stick Up", |s| pad_meta(s)["controlsList"][stick_idx]["bound"].as_str() == Some("Left Stick Up"));

        press(scene, sdl, pad, PadControl::LeftShoulder);
        until(scene, "LB cycles back to Super Nintendo", |s| read(&s.tree(), "ctrlConsoleHeading", "text") == "Super Nintendo");

        // RT and LT cycle Player 1..2 with ctrlPlayerTabs and help-Player footer prompt visible.
        assert!(shown(scene, "ctrlPlayerTabs") && shown(scene, "help-Player"), "Player tabs and LT/RT footer shown");
        sdl.axis(pad, 5, 28000);
        until(scene, "RT advances to Player 2", |s| pad_meta(s)["players"][1]["active"].as_bool() == Some(true));
        sdl.axis(pad, 5, 0);
        settle(scene);
        sdl.axis(pad, 4, 28000);
        until(scene, "LT returns to Player 1", |s| pad_meta(s)["players"][0]["active"].as_bool() == Some(true));
        sdl.axis(pad, 4, 0);
        settle(scene);

        // Left D-pad moves focus into Left Sidebar, activates Tester, drives rumble via pad, and returns to Mapping.
        press(scene, sdl, pad, PadControl::Left);
        until(scene, "Left enters SideNav", |s| pad_meta(s)["sideFocused"].as_bool() == Some(true) && pad_meta(s)["sideNav"][1]["focused"].as_bool() == Some(true));
        press(scene, sdl, pad, PadControl::Down);
        until(scene, "Down walks SideNav to Hotkeys", |s| pad_meta(s)["sideNav"][2]["focused"].as_bool() == Some(true));
        press(scene, sdl, pad, PadControl::Down);
        until(scene, "Down walks SideNav to Tester", |s| pad_meta(s)["sideNav"][3]["focused"].as_bool() == Some(true));
        press(scene, sdl, pad, PadControl::South);
        until(scene, "South opens Tester subview", |s| shown(s, "ctrlTesterView") && s.property("settingsModel", "testing") == "true");
        press(scene, sdl, pad, PadControl::Right);
        until(scene, "Right enters Tester Main pane", |s| pad_meta(s)["sideFocused"].as_bool() == Some(false) && pad_meta(s)["tester"]["focusedIndex"].as_i64() == Some(0));
        press(scene, sdl, pad, PadControl::Down);
        until(scene, "Down focuses Strong motor", |s| pad_meta(s)["tester"]["focusedIndex"].as_i64() == Some(1));
        press(scene, sdl, pad, PadControl::South);
        until(scene, "South triggers Strong motor pulse", |s| pad_meta(s)["tester"]["lastRumbleTest"].as_str().is_some_and(|t| t.contains("Strong")));
        press(scene, sdl, pad, PadControl::Left);
        until(scene, "Left exits Tester Main to SideNav", |s| pad_meta(s)["sideFocused"].as_bool() == Some(true) && pad_meta(s)["sideNav"][3]["focused"].as_bool() == Some(true));
        press(scene, sdl, pad, PadControl::Up);
        until(scene, "Up walks SideNav back to Hotkeys", |s| pad_meta(s)["sideNav"][2]["focused"].as_bool() == Some(true));
        press(scene, sdl, pad, PadControl::Up);
        until(scene, "Up walks SideNav back to Mapping", |s| pad_meta(s)["sideNav"][1]["focused"].as_bool() == Some(true));
        press(scene, sdl, pad, PadControl::South);
        until(scene, "South returns to Mapping subview", |s| shown(s, "ctrlMappingView") && s.property("settingsModel", "testing") == "false");
        press(scene, sdl, pad, PadControl::Right);
        until(scene, "Right returns to Main pane", |s| pad_meta(s)["sideFocused"].as_bool() == Some(false));

        // Rebind via pad, cancel with Escape, rebind to West, clear via X, and reset via Y.
        let orig_heading = read(&scene.tree(), "ctrlDetailHeading", "text");
        press(scene, sdl, pad, PadControl::South);
        until(scene, "pad listen starts", |s| s.property("settingsModel", "listeningPad") == "true");
        assert!(shown(scene, "ctrlRebindPopup"), "South opens rebind popup");
        let popup_tree = scene.tree();
        assert!(!read(&popup_tree, "ctrlRebindMapping", "text").is_empty(), "rebind popup names control");
        let cur_bind = read(&popup_tree, "ctrlRebindCurrent", "text");
        assert!(!cur_bind.is_empty() && cur_bind != "Press Input…", "rebind popup shows current binding: {cur_bind:?}");
        grab_both_aspects(scene, "eclipse-pad-rebind", backend);
        scene.key(0x0100_0000, 0);
        until(scene, "Escape cancels listen", |s| s.property("settingsModel", "listeningPad") == "false");
        assert!(!shown(scene, "ctrlRebindPopup"), "Escape closes rebind popup");
        assert_eq!(read(&scene.tree(), "ctrlDetailHeading", "text"), orig_heading, "cancel leaves binding untouched");

        press(scene, sdl, pad, PadControl::South);
        until(scene, "pad listen starts again", |s| s.property("settingsModel", "listeningPad") == "true");
        assert!(shown(scene, "ctrlRebindPopup"), "rebind popup shown before West capture");
        let west = emusen_qt_endymion::reading::sdl_button(PadControl::West).unwrap();
        sdl.press(pad, west, true);
        until(scene, "rebound via West", |s| s.property("settingsModel", "listening") == "false");
        assert!(!shown(scene, "ctrlRebindPopup"), "West capture closes rebind popup immediately");
        sdl.press(pad, west, false);
        settle(scene);
        press(scene, sdl, pad, PadControl::West);
        until(scene, "binding cleared", |s| read(&s.tree(), "ctrlDetailHeading", "text") == "Not bound to a button.");
        press(scene, sdl, pad, PadControl::North);
        until(scene, "binding reset", |s| read(&s.tree(), "ctrlDetailHeading", "text") != "Not bound to a button.");

        // Switch Player seat (P2) and Console (PlayStation with DualShock/Digital variants), then back to SNES.
        let (p2x, p2y) = centre(scene, "ctrlPlayer.1");
        scene.click(p2x, p2y);
        until(scene, "Player 2 selected", |s| pad_meta(s)["players"][1]["active"].as_bool() == Some(true));
        let (c1x, c1y) = centre(scene, "ctrlConsole.1");
        scene.click(c1x, c1y);
        until(scene, "PlayStation selected", |s| read(&s.tree(), "ctrlConsoleHeading", "text") == "PlayStation");
        assert!(shown(scene, "ctrlVariant.0") && shown(scene, "ctrlVariant.1"), "PlayStation shows DualShock/Digital variant pills");
        let (c0x, c0y) = centre(scene, "ctrlConsole.0");
        scene.click(c0x, c0y);
        until(scene, "Super Nintendo restored", |s| read(&s.tree(), "ctrlConsoleHeading", "text") == "Super Nintendo");

        // Switch to Keyboard mode, rebind K, clear, reset, and return to Gamepad mode.
        let (kx, ky) = centre(scene, "ctrlModeKey");
        scene.click(kx, ky);
        until(scene, "Keyboard mode active", |s| s.property("settingsModel", "bindingsKeys") == "true");
        picture(scene, &format!("eclipse-pad-keys-1920x1200-{backend}.png"));
        let key_focus_before = pad_meta(scene)["focus"].as_i64();
        press(scene, sdl, pad, PadControl::South);
        until(scene, "listening for key", |s| s.property("settingsModel", "listening") == "true" && s.property("settingsModel", "listeningPad") == "false");
        // Pad D-pad presses do not move focus behind keyboard listening.
        press(scene, sdl, pad, PadControl::Down);
        settle(scene);
        assert_eq!(pad_meta(scene)["focus"].as_i64(), key_focus_before, "pad press ignored while listening for key");
        scene.key(0x4b, 0);
        until(scene, "rebound to K", |s| s.property("settingsModel", "listening") == "false" && pad_meta(s)["detailLine2"].as_str() == Some("Bound to the key K."));
        press(scene, sdl, pad, PadControl::West);
        until(scene, "key cleared", |s| pad_meta(s)["detailLine2"].as_str() == Some("Not bound to a key."));
        press(scene, sdl, pad, PadControl::North);
        until(scene, "key reset", |s| pad_meta(s)["detailLine2"].as_str() != Some("Not bound to a key."));
        let (gx, gy) = centre(scene, "ctrlModePad");
        scene.click(gx, gy);
        until(scene, "Gamepad mode restored", |s| s.property("settingsModel", "bindingsKeys") == "false");

        // Switch across all 4 sidenav sub-views: Players (0), Hotkeys (2), Input & Rumble Tester (3).
        let (n0x, n0y) = centre(scene, "ctrlNav.0");
        scene.click(n0x, n0y);
        until(scene, "Players subview shown", |s| shown(s, "ctrlPlayersView") && shown(s, "ctrlSeatCard.0"));
        assert_eq!(pad_meta(scene)["playersSeats"].as_array().map(|a| a.len()), Some(4), "defaults to 4 player seats");
        let (s8x, s8y) = centre(scene, "ctrlToggle8Seats");
        scene.click(s8x, s8y);
        until(scene, "8 seats shown", |s| pad_meta(s)["playersSeats"].as_array().map(|a| a.len()) == Some(8));

        let (n2x, n2y) = centre(scene, "ctrlNav.2");
        scene.click(n2x, n2y);
        until(scene, "Hotkeys subview shown", |s| shown(s, "ctrlHotkeysView") && shown(s, "ctrlHotkeyRow.0") && shown(s, "ctrlGuideChordsToggle"));

        let (n3x, n3y) = centre(scene, "ctrlNav.3");
        scene.click(n3x, n3y);
        until(scene, "Tester subview shown", |s| shown(s, "ctrlTesterView") && shown(s, "ctrlLeftStickScope") && shown(s, "ctrlRightStickScope") && shown(s, "ctrlSwitchMatrix") && shown(s, "ctrlRumblePanel"));

        // Return to Mapping and click ctrlBackOverview to close ControllersEclipse and restore focus to chosenTheme.
        let (n1x, n1y) = centre(scene, "ctrlNav.1");
        scene.click(n1x, n1y);
        until(scene, "Mapping subview restored", |s| shown(s, "ctrlMappingView"));
        let (bx, by) = centre(scene, "ctrlBackOverview");
        scene.click(bx, by);
        until(scene, "ctrlBackOverview returns to Settings", |s| s.property("settingsModel", "bindingsShown") == "false" && at(s).1 == "controllers");
        assert_eq!(scene.property("theme", "holdsFocus"), "true", "focus restored to chosenTheme");

        // Pause Card bindings door locks sidenav away from other subviews and hides Back to Overview.
        let facts = serde_json::json!({ "game": game_path, "system": "snes" }).to_string();
        assert!(scene.set_property("settingsModel", "facts", &facts));
        let door_row = settings(scene).view().game_rows().iter().position(|r| r.key == "gbindings").expect("gbindings row");
        // Safety: settingsModel lives pinned inside QQmlApplicationEngine for the life of `scene`.
        unsafe {
            let model = &mut *(<SettingsModel as Upcast<QAbstractListModel>>::from_base_ptr(scene.object("settingsModel") as *const QAbstractListModel) as *mut SettingsModel);
            std::pin::Pin::new_unchecked(model).card_act(door_row as i32, 0);
        }
        until(scene, "Pause Card door opens ControllersEclipse", |s| s.property("settingsModel", "bindingsShown") == "true" && s.property("settingsModel", "bindingsFromCard") == "true");
        assert!(!shown(scene, "ctrlBackOverview"), "fromCard hides ctrlBackOverview");
        let (locked_x, locked_y) = centre(scene, "ctrlNav.0");
        scene.click(locked_x, locked_y);
        settle(scene);
        assert_eq!(scene.property("settingsModel", "bindingsShown"), "true", "fromCard blocks nav switch");
        assert!(shown(scene, "ctrlMappingView"), "fromCard stays on Mapping subview");
        press_crossing(scene, sdl, pad, PadControl::East, "B closes fromCard bindings", |s| s.property("settingsModel", "bindingsShown") == "false");

        // Built-in reference theme still uses Settings.qml untouched (R-20261114-21).
        assert!(scene.set_property("program", "theme", &themes::built_in_folder("emusen")));
        settle(scene);
        if scene.property("screens", "shown") != "Settings" {
            for _ in 0..5 {
                press(scene, sdl, pad, PadControl::Right);
            }
            press(scene, sdl, pad, PadControl::South);
            wait_for(scene, "screens", "shown", "Settings", 2000);
        }
        until(scene, "emusen SettingsSlot active", |s| s.property("settingsSlot", "active") == "true");
        press(scene, sdl, pad, PadControl::Down);
        settle(scene);
        press(scene, sdl, pad, PadControl::South);
        until(scene, "emusen reference bindings open", |s| s.property("settingsModel", "bindingsShown") == "true");
        assert!(!shown(scene, "controllersBoard"), "reference Settings.qml draws bindings, not ControllersEclipse");
        press(scene, sdl, pad, PadControl::East);
        until(scene, "reference bindings closed", |s| s.property("settingsModel", "bindingsShown") == "false");
        press(scene, sdl, pad, PadControl::East);
        wait_for(scene, "screens", "shown", "Home", 2000);
        assert!(differences.is_empty(), "{} differences:\n{}", differences.len(), differences.join("\n"));
        scene.assert_quiet();
    });
}
