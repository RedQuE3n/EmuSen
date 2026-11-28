//! Eclipse 2.0 in-game Cheat Search workbench integration test driven via gamepad on the software backend.

use crate::common::console::card_words;
use crate::common::{sandbox, wait_for};
use crate::eclipse_board::{boxes, read, resize_settle};
use crate::eclipse_resume_oracle::{open_eclipse_program_with_cores, prepare_testcore_slot0, wait_tree_prop};
use emusen_kit_core::input::UiButton;
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_test::virtual_pad::Sdl;
use emusen_qt_test::{Harness, Scene};
use std::pin::Pin;

fn assert_cs_fit(scene: &mut Scene<'_>, w: i32, h: i32) {
    resize_settle(scene, w, h);
    let tree = scene.tree();
    let bx = boxes(&tree, 1.0);
    let stage = bx.get("cheatSearchStage").expect("cheatSearchStage box");
    assert!(
        stage.x >= 0.0 && stage.y >= 0.0 && stage.right() <= f64::from(w) + 1.0 && stage.bottom() <= f64::from(h) + 1.0,
        "cheatSearchStage out of {w}x{h}: {stage:?}"
    );
    for child in ["csLeftPane", "csCenterPane", "csRightPane", "csScanBtn", "csHintBar"] {
        let c = bx.get(child).unwrap_or_else(|| panic!("{child} box"));
        assert!(
            c.x >= stage.x - 1.0 && c.y >= stage.y - 1.0 && c.right() <= stage.right() + 1.0 && c.bottom() <= stage.bottom() + 1.0,
            "{child} overflows cheatSearchStage at {w}x{h}: {c:?} vs {stage:?}"
        );
    }
}

#[test]
fn eclipse_cheat_search_navigates_scans_freezes_saves_and_resumes_by_pad() {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let world = sandbox("qt-app-eclipse-cs", &[("test", "Cheat Light (USA).tst")]);
    let rom = world.root.join("Roms/test/Cheat Light (USA).tst");
    std::fs::write(&rom, emusen_client_fixture::image(&[1, 2, 3, 4])).unwrap();

    let sdl = Sdl::open();
    let pad = sdl.attach("Wireless Controller", 0x045e, 0x028e);
    let mut harness = Harness::new();
    let (rt, sid, _) = prepare_testcore_slot0(&world, &mut harness, &rom, None);
    let mut scene = open_eclipse_program_with_cores(&mut harness, 1280, 800, true, Some(&pad.id.to_string()), None);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);

    // Attach synthetic session, enter Pause Card, and open Cheat Search via gamepad.
    let session_ptr = scene.object("session") as *mut SessionModel;
    assert!(!session_ptr.is_null());
    unsafe { Pin::new_unchecked(&mut *session_ptr) }.attach_resume_test_session(rt, sid, &rom.to_string_lossy());
    wait_for(&mut scene, "session", "resumeAsked", "true", 2000);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    wait_for(&mut scene, "session", "resumeAsked", "false", 5000);
    wait_for(&mut scene, "game", "activeFocus", "true", 5000);
    scene.wait(120);

    scene.pad(UiButton::Guide);
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    wait_for(&mut scene, "cardCanvas", "slide", "0", 3000);
    scene.wait(100);

    let words = card_words(&mut scene);
    assert_eq!(words[4], ("Cheat Search".into(), "Search".into()));
    for _ in 0..4 {
        scene.pad(UiButton::Down);
    }
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "cheatSearch", "shown", "true", 3000);
    wait_for(&mut scene, "csModeValue", "activeFocus", "true", 3000);
    assert!(scene.tree().nodes.iter().any(|n| n.visible && n.name == "cheatSearchStage"), "Cheat Search stage visible");

    // Fits cleanly at all handheld, desktop, and 4K display sizes.
    for (w, h) in [(1280, 720), (1920, 1080), (1920, 1200), (3840, 2160), (1280, 800)] {
        assert_cs_fit(&mut scene, w, h);
    }

    // Toggle keypad with Y (UiButton::Search), enter a digit, and close back onto Scan.
    scene.pad(UiButton::Search);
    wait_for(&mut scene, "csKeypadBox", "visible", "true", 3000);
    wait_tree_prop(&mut scene, "csPadKey.7", "activeFocus", "true", 3000);
    scene.pad(UiButton::Accept);
    scene.pad(UiButton::Search);
    wait_for(&mut scene, "csKeypadBox", "visible", "false", 3000);
    wait_for(&mut scene, "csScanBtn", "activeFocus", "true", 3000);

    // Walk up to 8-bit width chip, select it, then walk back down and run Unknown Initial scan.
    for _ in 0..3 {
        scene.pad(UiButton::Up);
    }
    wait_for(&mut scene, "csWidth1", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    for _ in 0..3 {
        scene.pad(UiButton::Down);
    }
    wait_for(&mut scene, "csScanBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "cheatSearch", "hasSearch", "true", 5000);
    let hits: i32 = scene.property("cheatSearch", "hitCount").parse().unwrap_or(0);
    assert!(hits > 0, "initial unknown scan produces hits: {hits}");

    // Walk to candidate row 0 -> Poke -> Write -> Freeze -> Step freeze (+1) -> Save to Yours Cheats.
    scene.pad(UiButton::Right);
    wait_tree_prop(&mut scene, "csHitRow.0", "activeFocus", "true", 2000);
    assert!(!read(&scene.tree(), "csSelectedBanner", "text").is_empty(), "row 0 selected");

    scene.pad(UiButton::Right);
    wait_for(&mut scene, "csPokeBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "csPokeApplyBtn", "visible", "true", 2000);
    scene.pad(UiButton::Down);
    wait_for(&mut scene, "csPokeApplyBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "csPokeApplyBtn", "visible", "false", 2000);
    wait_for(&mut scene, "csPokeBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Right);
    wait_for(&mut scene, "csFreezeToggleBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "cheatSearch", "frozenCount", "1", 3000);

    // Step active freeze (+1) then Save to Yours Cheats via right pane.
    scene.pad(UiButton::Right);
    wait_tree_prop(&mut scene, "csFreezeMinus.0", "activeFocus", "true", 2000);
    scene.pad(UiButton::Right);
    wait_tree_prop(&mut scene, "csFreezePlus.0", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    scene.wait(60);
    assert_eq!(scene.property("cheatSearch", "frozenCount"), "1");

    scene.pad(UiButton::Down);
    wait_for(&mut scene, "csTabSave", "activeFocus", "true", 2000);
    scene.pad(UiButton::Down);
    wait_for(&mut scene, "csSaveEnableBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Down);
    wait_for(&mut scene, "csSaveSubmitBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    scene.wait(80);
    let banner = read(&scene.tree(), "csBannerText", "text");
    assert!(banner.contains("Saved cheat"), "saved banner shown: {banner}");

    // Back returns to Pause Card and updates the Cheat Search row badge.
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "cheatSearch", "shown", "false", 3000);
    wait_for(&mut scene, "cardCanvas", "visible", "true", 3000);
    scene.wait(80);
    let updated = card_words(&mut scene);
    assert!(updated[4].1.contains("Hits") && updated[4].1.contains("1 Frozen"), "unexpected badge: {:?}", updated[4]);

    // Re-open Cheat Search and verify Start (UiButton::Menu) resumes straight back to Game.
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "cheatSearch", "shown", "true", 3000);
    scene.pad(UiButton::Menu);
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    assert_eq!(scene.property("cheatSearch", "shown"), "false");
    assert_eq!(scene.property("cardCanvas", "visible"), "false");

    scene.assert_quiet();
    sdl.detach(pad);
}
