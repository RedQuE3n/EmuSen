//! Eclipse global LB/RB and tap navigation across Home, Library (Console Selection), Collections, and Settings & Tools (EmuSen_Qt.md §3.4.8, R-20261115-7).

use crate::common;

use common::{sandbox, wait_for};
use emusen_client_fixture::library;
use emusen_kit_core::input::{PadControl, UiButton};
use emusen_qt::MAIN_URL;
use emusen_qt_endymion::reading::sdl_button;
use emusen_qt_models::{library as games, sections, themes};
use emusen_qt_test::virtual_pad::{Sdl, VirtualPad};
use emusen_qt_test::Scene;

/// A shoulder pressed and let go as a hand does: down, then up, then held no more by the router before the next press.
fn shoulder(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, control: PadControl, button: UiButton) {
    let id = sdl_button(control).expect("an SDL button");
    sdl.press(pad, id, true);
    scene.wait(100);
    sdl.press(pad, id, false);
    for _ in 0..40 {
        scene.wait(25);
        if !scene.pad_held(button) {
            return;
        }
    }
    panic!("the router still holds {button:?}");
}

const LB: (PadControl, UiButton) = (PadControl::LeftShoulder, UiButton::PageUp);
const RB: (PadControl, UiButton) = (PadControl::RightShoulder, UiButton::PageDown);
const LT: (PadControl, UiButton) = (PadControl::LeftTrigger, UiButton::First);
const RT: (PadControl, UiButton) = (PadControl::RightTrigger, UiButton::Last);

/// A trigger pulled and released via SDL trigger axes, waiting until the router releases it.
fn trigger(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, control: PadControl, button: UiButton) {
    let axis = if control == PadControl::LeftTrigger { 4 } else { 5 };
    sdl.axis(pad, axis, i16::MAX);
    scene.wait(100);
    sdl.axis(pad, axis, 0);
    for _ in 0..40 {
        scene.wait(25);
        if !scene.pad_held(button) {
            return;
        }
    }
    panic!("the router still holds {button:?}");
}

/// Which of the nav's sections is marked: the one whose underline is drawn.
fn marked(scene: &mut Scene<'_>) -> Vec<String> {
    let tree = scene.tree();
    sections::all().iter().filter(|s| tree.nodes.iter().any(|n| n.name == format!("navUnderline.{}", s.key) && n.visible)).map(|s| s.key.to_owned()).collect()
}

/// The screen settled: the pad's clock run and the theme's screen placed.
fn settle(scene: &mut Scene<'_>) {
    scene.run_pad_clock();
    scene.wait(400);
}

/// B, waiting for the screen it returns to.
fn back(scene: &mut Scene<'_>, to: &str) {
    scene.pad(UiButton::Back);
    wait_for(scene, "screens", "shown", to, 2000);
    settle(scene);
}

/// The section drawn on the nav, tapped in its middle.
fn tap(scene: &mut Scene<'_>, key: &str) {
    let tree = scene.tree();
    let n = tree.nodes.iter().rev().find(|n| n.name == format!("nav.{key}") && n.visible).cloned().unwrap_or_else(|| panic!("the nav's {key} is drawn"));
    scene.click(n.x + n.w / 2.0, n.y + n.h / 2.0);
}

/// Where a section left the program: the screen shown, the grid's key, the Home card's page, and the List card's page.
fn at(scene: &mut Scene<'_>) -> [String; 4] {
    ["shown", "key", "page", "listPage"].map(|p| scene.property("screens", p))
}

#[test]
fn qt_3_4_8_the_shoulders_and_a_tap_open_eclipse_s_sections_from_home_and_consoles() {
    let _world = sandbox("qt-app-eclipse-nav", &[("NES", "One.nes"), ("NES", "Two.nes")]);
    let sdl = Sdl::open();
    let pad = sdl.attach("EmuSen Test Xbox Pad", 0x045e, 0x028e);
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "onlyPads", &pad.id.to_string()));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "screens", "shown", "Home", 2000);
    settle(&mut scene);
    assert_eq!(scene.property("screens", "section"), "home", "Home is the program's first section");

    // Under the reference theme the shoulders open no section, and no nav is drawn.
    for (control, button) in [RB, LB] {
        shoulder(&mut scene, &sdl, &pad, control, button);
    }
    scene.wait(300);
    assert_eq!(scene.property("screens", "shown"), "Home", "the reference's Home keeps its shoulders");
    assert!(marked(&mut scene).is_empty(), "the reference draws no nav");

    // Eclipse: its Home draws the nav, Home marked.
    assert!(scene.set_property("program", "theme", &themes::built_in_folder("eclipse")));
    wait_for(&mut scene, "host.theme", "ready", "true", 3000);
    wait_for(&mut scene, "theme", "home", "true", 3000);
    settle(&mut scene);
    assert_eq!(scene.property("host.theme", "failed"), "false", "{}", scene.property("host.theme", "warnings"));
    assert_eq!(marked(&mut scene), ["home"], "the nav marks Home");

    // Home's LB wraps to Settings & Tools; B back to Home.
    shoulder(&mut scene, &sdl, &pad, LB.0, LB.1);
    wait_for(&mut scene, "screens", "shown", "Settings", 2000);
    settle(&mut scene);
    assert_eq!(scene.property("screens", "section"), "settings");
    assert_eq!(marked(&mut scene), ["settings"], "LB on Home wraps to Settings & Tools");
    back(&mut scene, "Home");
    assert_eq!(marked(&mut scene), ["home"], "back on Home, the nav marks Home");

    // Home's RB: Library, Console Selection; RB goes to Collections, B returns to Home.
    shoulder(&mut scene, &sdl, &pad, RB.0, RB.1);
    wait_for(&mut scene, "screens", "shown", "Consoles", 2000);
    settle(&mut scene);
    assert_eq!(at(&mut scene)[0], "Consoles", "RB on Home opens Library: Console Selection");
    assert_eq!(scene.property("screens", "section"), "library");
    assert_eq!(marked(&mut scene), ["library"], "Library's nav marks Library");
    // A console's games: Game Selection, B back to Console Selection with Library still marked.
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "screens", "shown", "Grid", 2000);
    settle(&mut scene);
    assert_ne!(scene.property("screens", "key"), games::ALL, "A on the first console opens that console's games");
    back(&mut scene, "Consoles");
    assert_eq!(marked(&mut scene), ["library"], "back on Console Selection, the nav marks Library");
    back(&mut scene, "Home");
    assert_eq!(marked(&mut scene), ["home"], "B from Library goes Home");
    shoulder(&mut scene, &sdl, &pad, RB.0, RB.1);
    wait_for(&mut scene, "screens", "shown", "Consoles", 2000);
    settle(&mut scene);
    shoulder(&mut scene, &sdl, &pad, RB.0, RB.1);
    wait_for(&mut scene, "screens", "shown", "Collections", 3000);
    settle(&mut scene);
    assert_eq!(scene.property("screens", "section"), "collections");
    assert_eq!(marked(&mut scene), ["collections"], "RB from Library opens Collections");

    // Collections' LB returns to Library; RB back to Collections, then RB to Settings & Tools.
    shoulder(&mut scene, &sdl, &pad, LB.0, LB.1);
    wait_for(&mut scene, "screens", "shown", "Consoles", 2000);
    settle(&mut scene);
    assert_eq!(at(&mut scene)[0], "Consoles", "LB on Collections opens Library: Console Selection");
    assert_eq!(marked(&mut scene), ["library"], "LB from Collections marks Library");
    shoulder(&mut scene, &sdl, &pad, RB.0, RB.1);
    wait_for(&mut scene, "screens", "shown", "Collections", 3000);
    settle(&mut scene);
    shoulder(&mut scene, &sdl, &pad, RB.0, RB.1);
    wait_for(&mut scene, "screens", "shown", "Settings", 3000);
    settle(&mut scene);
    assert_eq!(scene.property("screens", "section"), "settings");
    assert_eq!(marked(&mut scene), ["settings"], "RB from Collections opens Settings & Tools");

    // Verify Pilot nav hint, search shortcut badge, and pad seat pill are drawn on the unified header.
    {
        let tree = scene.tree();
        for name in ["navHint", "searchKbd", "padPill"] {
            assert!(tree.nodes.iter().any(|n| n.name == name && n.visible), "{name} is drawn on Settings header");
        }
    }

    // Two-tier nav on Settings: LT/RT steps Settings sections while staying on Settings; LB/RB steps global tabs.
    assert_eq!(scene.property("settingsModel", "section"), "0");
    trigger(&mut scene, &sdl, &pad, RT.0, RT.1);
    wait_for(&mut scene, "settingsModel", "section", "1", 2000);
    assert_eq!(scene.property("screens", "shown"), "Settings");
    trigger(&mut scene, &sdl, &pad, LT.0, LT.1);
    wait_for(&mut scene, "settingsModel", "section", "0", 2000);
    assert_eq!(scene.property("screens", "shown"), "Settings");

    shoulder(&mut scene, &sdl, &pad, LB.0, LB.1);
    wait_for(&mut scene, "screens", "shown", "Collections", 2000);
    settle(&mut scene);
    assert_eq!(marked(&mut scene), ["collections"], "LB on Settings goes to Collections");
    // Two-tier nav on Collections: RT/LT cycles filter subtabs (all -> smart -> custom -> all).
    assert_eq!(scene.property("collectionsEclipseModel", "filter"), "all");
    trigger(&mut scene, &sdl, &pad, RT.0, RT.1);
    wait_for(&mut scene, "collectionsEclipseModel", "filter", "smart", 2000);
    trigger(&mut scene, &sdl, &pad, RT.0, RT.1);
    wait_for(&mut scene, "collectionsEclipseModel", "filter", "custom", 2000);
    trigger(&mut scene, &sdl, &pad, RT.0, RT.1);
    wait_for(&mut scene, "collectionsEclipseModel", "filter", "all", 2000);
    trigger(&mut scene, &sdl, &pad, LT.0, LT.1);
    wait_for(&mut scene, "collectionsEclipseModel", "filter", "custom", 2000);
    trigger(&mut scene, &sdl, &pad, RT.0, RT.1);
    wait_for(&mut scene, "collectionsEclipseModel", "filter", "all", 2000);

    // RB from Collections -> Settings, RB from Settings -> Home, LB from Home -> Settings.
    shoulder(&mut scene, &sdl, &pad, RB.0, RB.1);
    wait_for(&mut scene, "screens", "shown", "Settings", 2000);
    settle(&mut scene);
    shoulder(&mut scene, &sdl, &pad, RB.0, RB.1);
    wait_for(&mut scene, "screens", "shown", "Home", 2000);
    settle(&mut scene);
    assert_eq!(marked(&mut scene), ["home"], "RB on Settings wraps to Home");

    // Return to Settings before pointer tap assertions.
    shoulder(&mut scene, &sdl, &pad, LB.0, LB.1);
    wait_for(&mut scene, "screens", "shown", "Settings", 2000);
    settle(&mut scene);

    // A tap: Collections from Settings, Back to Home, Settings from Home, and Home from Settings.
    tap(&mut scene, "collections");
    wait_for(&mut scene, "screens", "shown", "Collections", 2000);
    settle(&mut scene);
    assert_eq!(marked(&mut scene), ["collections"], "Collections tapped on Settings");
    back(&mut scene, "Home");
    tap(&mut scene, "settings");
    wait_for(&mut scene, "screens", "shown", "Settings", 2000);
    settle(&mut scene);
    assert_eq!(marked(&mut scene), ["settings"], "Settings tapped on Home");
    tap(&mut scene, "home");
    wait_for(&mut scene, "screens", "shown", "Home", 2000);
    settle(&mut scene);
    assert_eq!(marked(&mut scene), ["home"], "Home tapped on Settings");
    // The section shown, tapped, stays.
    tap(&mut scene, "home");
    scene.wait(400);
    assert_eq!(scene.property("screens", "shown"), "Home", "the section shown stays");
    scene.assert_quiet();
}

#[test]
fn qt_3_4_10_question_eclipse_rearms_multistep_and_reopens_on_showing_back() {
    let dir = std::env::temp_dir().join(format!("emusen-question-eclipse-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let qml = dir.join("QuestionScene.qml");
    let _link = MAIN_URL;
    std::fs::write(
        &qml,
        r#"import QtQuick
import EmuSen.App
import EmuSen.Kit as Kit

Window {
    id: root
    objectName: "scene"
    width: 1280
    height: 800
    visible: true
    property int step: 0
    property int picked: -99
    property bool showing: false
    property bool keepShowingOnBack: false
    Kit.Frame {
        id: frame
        objectName: "frame"
        anchors.fill: parent
        focus: true
        QuestionHost {
            id: host
            objectName: "host"
            controller: frame.controller
            title: "Confirm action"
            sentences: root.step === 0 ? ["Step 1"] : ["Step 2"]
            choices: root.step === 0 ? ["First", "Next"] : ["Keep", "Done"]
            backIndex: root.step === 0 ? 0 : 1
            showing: root.showing
            onChosen: (index) => {
                root.picked = index
                if (root.step === 0)
                    root.step = 1
                else if (index === 1 && !root.keepShowingOnBack)
                    root.showing = false
            }
        }
    }
}
"#,
    )
    .unwrap();
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(&format!("file://{}", qml.display()), 1280, 800);
    scene.kit_tokens().expect("kit tokens").set_overrides(vec![(emusen_kit_core::tokens::Variant::Dark, "coronaRim".into(), "2".into())]);
    wait_for(&mut scene, "host", "eclipse", "true", 2000);
    assert!(scene.set_property("scene", "showing", "true"));
    wait_for(&mut scene, "host", "opened", "true", 2000);
    // Advance selection off index 0 then choose item 1; showing stays true with the same title.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "scene", "step", "1", 1000);
    assert_eq!(scene.property("scene", "picked"), "1");
    scene.wait(100);
    // Step 2 must reset choiceList to 0 while keeping showing true.
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "scene", "picked", "0", 1000);
    scene.wait(100);
    // Keeping showing true on Back (backIndex = 1) must re-open cleanly rather than wedging the popup closed.
    assert!(scene.set_property("scene", "keepShowingOnBack", "true"));
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "scene", "picked", "1", 1000);
    wait_for(&mut scene, "host", "opened", "true", 2000);
    assert!(scene.set_property("scene", "keepShowingOnBack", "false"));
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "scene", "showing", "false", 1000);
    scene.assert_quiet();
    let _ = std::fs::remove_dir_all(&dir);
}
