//! Eclipse 2.0 dedicated Rewind Preview Window integration tests on the software backend.

use crate::common::console::card_words;
use crate::common::{approved_console_core, sandbox, wait_for};
use crate::eclipse_board::{kit_tokens, object, painted, read};
use emusen_client_fixture::library;
use emusen_kit_core::input::UiButton;
use emusen_kit_core::tokens::Colour;
use emusen_qt::MAIN_URL;
use emusen_qt_models::pause::{DiscFacts, Facts, SlotFact};
use emusen_qt_test::virtual_pad::Sdl;
use emusen_qt_test::{Harness, Scene};
use cxx_qt_lib::QString;
use std::collections::BTreeMap;

const ECLIPSE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/eclipse");

fn theme_object(scene: &mut Scene<'_>, name: &str) -> u64 {
    let tree = scene.tree();
    tree.nodes[tree.find_named(name).unwrap_or_else(|| panic!("{name} placed")) as usize]
        .id
        .parse()
        .unwrap()
}

#[test]
fn eclipse_rewind_window_opens_navigates_returns_and_commits() {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let world = sandbox("qt-app-eclipse-rewind", &[("psx", "Tower Set.cue")]);
    let cores = world.dir("Cores");
    approved_console_core(&cores);
    let tower_path = world.root.join("Roms/psx/Tower Set.cue").to_string_lossy().into_owned();

    let sdl = Sdl::open();
    let pad = sdl.attach("Wireless Controller", 0x045e, 0x028e);
    let mut harness = Harness::new();
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "onlyPads", &pad.id.to_string()));
    assert!(scene.set_property("library", "cores", cores.to_str().unwrap()));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    assert!(scene.set_property("program", "theme", &std::fs::canonicalize(ECLIPSE).unwrap().display().to_string()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    scene.wait(150);

    let home_id = theme_object(&mut scene, "homeScreen");
    assert!(emusen_theme_qt::host::actions(object(home_id))
        .expect("Actions")
        .play(&QString::from(&tower_path)));
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    scene.pad(UiButton::Guide);
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    wait_for(&mut scene, "cardCanvas", "slide", "0", 3000);

    let facts = Facts {
        path: tower_path,
        system: "psx".into(),
        slot: 1,
        speed: 100,
        rewind_seconds: 2.0,
        held: vec![1000, 1030, 1060, 1090],
        now: 1120,
        hz: 60.0,
        slots: vec![SlotFact { slot: 1, exists: true, when: "8:40 PM".into(), ..SlotFact::default() }],
        slot_when: BTreeMap::new(),
        discs: DiscFacts::default(),
        ..Facts::default()
    };
    assert!(scene.set_property("pause", "facts", &facts.to_json()));
    scene.wait(120);

    // Move to Rewind row (index 3) and open the dedicated Rewind window.
    assert_eq!(card_words(&mut scene)[3].0, "Rewind");
    for _ in 0..3 {
        scene.pad(UiButton::Down);
    }
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "pause", "rewindWindowOpen", "true", 3000);
    wait_for(&mut scene, "rewindWindowFocus", "activeFocus", "true", 3000);
    scene.wait(120);

    let tree = scene.tree();
    assert!(tree.nodes.iter().any(|n| n.visible && n.name == "rewindWindow"), "Rewind window visible");
    assert!(!tree.nodes.iter().any(|n| n.visible && n.name == "cardCanvas"), "Pause drawer hides while Rewind window opens");
    let tokens = kit_tokens(&mut scene);
    assert_eq!(painted(&tree, "rewindWindow"), Colour::parse(&tokens["surface"]), "uses theme surface token");

    let before_badge = read(&tree, "rewindTimeBadgeText", "text");
    scene.pad(UiButton::Left);
    scene.wait(80);
    let after_badge = read(&scene.tree(), "rewindTimeBadgeText", "text");
    assert_ne!(before_badge, after_badge, "Left steps backward to an earlier rewind mark");

    // Back returns to Pause Card cleanly without resuming gameplay.
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "pause", "rewindWindowOpen", "false", 3000);
    assert_eq!(scene.property("screens", "shown"), "Pause");
    assert_eq!(scene.property("cardCanvas", "visible"), "true");

    // Re-open Rewind and commit returns to Game.
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "pause", "rewindWindowOpen", "true", 3000);
    scene.wait(80);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "screens", "shown", "Game", 5000);

    scene.assert_quiet();
    sdl.detach(pad);
}
