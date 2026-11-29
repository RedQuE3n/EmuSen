//! Eclipse 2.0 in-game Cheat Search workbench integration test driven via gamepad on the software backend.

use crate::common::console::card_words;
use crate::common::{sandbox, wait_for};
use crate::eclipse_board::{boxes, read, resize_settle};
use crate::eclipse_resume_oracle::{open_eclipse_program_with_cores, prepare_testcore_slot0, wait_tree_prop};
use emusen_kit_core::audit::{fit, Rect};
use emusen_kit_core::input::{ElementId, UiButton, WalkForm};
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_test::harness::Measures;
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
    for child in ["csLeftPane", "csCenterPane", "csRightPane", "csScanBtn", "csAdvanceBtn", "csHistoryPill", "csHintBar"] {
        let c = bx.get(child).unwrap_or_else(|| panic!("{child} box"));
        assert!(
            c.x >= stage.x - 1.0 && c.y >= stage.y - 1.0 && c.right() <= stage.right() + 1.0 && c.bottom() <= stage.bottom() + 1.0,
            "{child} overflows cheatSearchStage at {w}x{h}: {c:?} vs {stage:?}"
        );
    }
    let subtree_id = ElementId(tree.find_named("cheatSearchCanvas").expect("cheatSearchCanvas node"));
    let subtree = tree.root.find(subtree_id).expect("cheatSearchCanvas subtree");
    let measures = Measures::of(WalkForm::BigScreen, f64::from(h));
    let faults: Vec<String> = fit(subtree, Rect::new(0.0, 0.0, f64::from(w), f64::from(h)), measures.slack, 0.0)
        .into_iter()
        .map(|f| {
            let who: Vec<String> = f
                .items()
                .into_iter()
                .map(|i| {
                    let n = &tree.nodes[i.0 as usize];
                    let txt = n.text.as_deref().unwrap_or("");
                    format!("{}:{}:{}={txt:?}", n.name, n.ty, n.cls)
                })
                .collect();
            format!("{f} ({})", who.join("; "))
        })
        .collect();
    assert!(faults.is_empty(), "cheatSearchCanvas fit faults at {w}x{h}:\n{}", faults.join("\n"));
}

#[test]
fn eclipse_cheat_search_navigates_scans_freezes_saves_and_resumes_by_pad() {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let world = sandbox("qt-app-eclipse-cs", &[("test", "Cheat Light (USA).tst"), ("test", "Cheat Two (USA).tst")]);
    let rom1 = world.root.join("Roms/test/Cheat Light (USA).tst");
    let rom2 = world.root.join("Roms/test/Cheat Two (USA).tst");
    std::fs::write(&rom1, emusen_client_fixture::image(&[1, 2, 3, 4])).unwrap();
    std::fs::write(&rom2, emusen_client_fixture::image(&[5, 6, 7, 8])).unwrap();

    let sdl = Sdl::open();
    let pad = sdl.attach("Wireless Controller", 0x045e, 0x028e);
    let mut harness = Harness::new();
    let (rt1, sid1, _) = prepare_testcore_slot0(&world, &mut harness, &rom1, None);
    let (rt2, sid2, _) = prepare_testcore_slot0(&world, &mut harness, &rom2, None);
    let mut scene = open_eclipse_program_with_cores(&mut harness, 1280, 800, true, Some(&pad.id.to_string()), None);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);

    // Attach synthetic session, enter Pause Card, and open Cheat Search via gamepad.
    let session_ptr = scene.object("session") as *mut SessionModel;
    assert!(!session_ptr.is_null());
    unsafe { Pin::new_unchecked(&mut *session_ptr) }.attach_resume_test_session(rt1, sid1, &rom1.to_string_lossy());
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
    // Verify all 12 comparison operators, Advance +2s Play, History pill, and Save Cheat preview card are rendered.
    let cs_tree = scene.tree();
    for op_i in 0..12 {
        let op_name = format!("csOp.{op_i}");
        assert!(cs_tree.nodes.iter().any(|n| n.visible && n.name == op_name), "missing operator {op_name}");
    }
    assert!(cs_tree.nodes.iter().any(|n| n.visible && n.name == "csSavePreviewCard"), "missing Save Cheat preview card");

    // Fits cleanly at all handheld, desktop, and 4K display sizes with 0 audit::fit faults.
    for (w, h) in [(1280, 720), (1280, 800), (1920, 1080), (3840, 2160), (1920, 1200)] {
        assert_cs_fit(&mut scene, w, h);
    }

    // Mode switching + mode-aware keypad Y open/Up target/close.
    scene.pad(UiButton::Right);
    wait_for(&mut scene, "csModeAob", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    scene.pad(UiButton::Search);
    wait_for(&mut scene, "csKeypadBox", "visible", "true", 3000);
    wait_tree_prop(&mut scene, "csPadKey.7", "activeFocus", "true", 3000);
    scene.pad(UiButton::Up);
    wait_for(&mut scene, "csAobKeypadBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Search);
    wait_for(&mut scene, "csKeypadBox", "visible", "false", 3000);
    wait_for(&mut scene, "csScanBtn", "activeFocus", "true", 2000);

    for _ in 0..2 {
        scene.pad(UiButton::Up);
    }
    wait_for(&mut scene, "csModeAob", "activeFocus", "true", 2000);
    scene.pad(UiButton::Right);
    wait_for(&mut scene, "csModePointer", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    scene.pad(UiButton::Search);
    wait_for(&mut scene, "csKeypadBox", "visible", "true", 3000);
    wait_tree_prop(&mut scene, "csPadKey.7", "activeFocus", "true", 3000);
    scene.pad(UiButton::Up);
    wait_for(&mut scene, "csPtrKeypadBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Search);
    wait_for(&mut scene, "csKeypadBox", "visible", "false", 3000);

    // Return to Value mode and verify disabled csPokeBtn does not trap traversal from csScanBtn.
    wait_for(&mut scene, "csScanBtn", "activeFocus", "true", 2000);
    for _ in 0..2 {
        scene.pad(UiButton::Up);
    }
    wait_for(&mut scene, "csModePointer", "activeFocus", "true", 2000);
    scene.pad(UiButton::Left);
    scene.pad(UiButton::Left);
    wait_for(&mut scene, "csModeValue", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);

    // Toggle keypad with Y (UiButton::Search), enter a digit, and close back onto Scan.
    scene.pad(UiButton::Search);
    wait_for(&mut scene, "csKeypadBox", "visible", "true", 3000);
    wait_tree_prop(&mut scene, "csPadKey.7", "activeFocus", "true", 3000);
    scene.pad(UiButton::Accept);
    scene.pad(UiButton::Search);
    wait_for(&mut scene, "csKeypadBox", "visible", "false", 3000);
    wait_for(&mut scene, "csScanBtn", "activeFocus", "true", 3000);

    // Right across disabled csPokeBtn lands cleanly on csTabSave and Left returns cleanly to csScanBtn.
    scene.pad(UiButton::Right);
    wait_for(&mut scene, "csTabSave", "activeFocus", "true", 2000);
    scene.pad(UiButton::Left);
    wait_for(&mut scene, "csScanBtn", "activeFocus", "true", 2000);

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
    assert!(hits > 1, "initial unknown scan produces multiple hits: {hits}");

    // Traverse across 2+ hits in hitsList without snapping back to row 0.
    scene.pad(UiButton::Right);
    wait_tree_prop(&mut scene, "csHitRow.0", "activeFocus", "true", 2000);
    let row0_banner = read(&scene.tree(), "csSelectedBanner", "text");
    assert!(!row0_banner.is_empty(), "row 0 selected");
    scene.pad(UiButton::Down);
    wait_tree_prop(&mut scene, "csHitRow.1", "activeFocus", "true", 2000);
    scene.wait(80);
    assert_eq!(read(&scene.tree(), "csHitRow.1", "activeFocus"), "true", "row 1 keeps focus after selectHit");
    let row1_banner = read(&scene.tree(), "csSelectedBanner", "text");
    assert_ne!(row0_banner, row1_banner, "row 1 updates selected banner");
    scene.pad(UiButton::Up);
    wait_tree_prop(&mut scene, "csHitRow.0", "activeFocus", "true", 2000);

    // Walk to Poke -> Write -> Freeze -> press A twice on csFreezePlus.0 without snapping back to minus.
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

    scene.pad(UiButton::Right);
    wait_tree_prop(&mut scene, "csFreezeMinus.0", "activeFocus", "true", 2000);
    scene.pad(UiButton::Right);
    wait_tree_prop(&mut scene, "csFreezePlus.0", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    scene.wait(60);
    assert_eq!(read(&scene.tree(), "csFreezePlus.0", "activeFocus"), "true", "first + keeps focus on csFreezePlus.0");
    scene.pad(UiButton::Accept);
    scene.wait(60);
    assert_eq!(read(&scene.tree(), "csFreezePlus.0", "activeFocus"), "true", "second + keeps focus on csFreezePlus.0");
    assert_eq!(scene.property("cheatSearch", "frozenCount"), "1");

    // Save to Yours Cheats via right pane, then inspect Tab 1 (Writers & Hex) fit & Watch.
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

    scene.pad(UiButton::Up);
    scene.pad(UiButton::Up);
    wait_for(&mut scene, "csTabSave", "activeFocus", "true", 2000);
    scene.pad(UiButton::Right);
    wait_for(&mut scene, "csTabInspect", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    scene.pad(UiButton::Down);
    wait_for(&mut scene, "csStartWatchBtn", "activeFocus", "true", 2000);
    scene.pad(UiButton::Accept);
    scene.wait(60);
    assert_cs_fit(&mut scene, 1280, 800);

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
    wait_for(&mut scene, "csModeValue", "activeFocus", "true", 3000);
    scene.pad(UiButton::Menu);
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    assert_eq!(scene.property("cheatSearch", "shown"), "false");
    assert_eq!(scene.property("cardCanvas", "visible"), "false");

    // Closing Game 1 clears search/freeze state cleanly before opening Game 2.
    unsafe { Pin::new_unchecked(&mut *session_ptr) }.close();
    wait_for(&mut scene, "session", "running", "false", 5000);
    wait_for(&mut scene, "cheatSearch", "hasSearch", "false", 3000);
    assert_eq!(scene.property("cheatSearch", "hitCount"), "0");
    assert_eq!(scene.property("cheatSearch", "frozenCount"), "0");

    unsafe { Pin::new_unchecked(&mut *session_ptr) }.attach_resume_test_session(rt2, sid2, &rom2.to_string_lossy());
    wait_for(&mut scene, "session", "resumeAsked", "true", 2000);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    wait_for(&mut scene, "session", "resumeAsked", "false", 5000);
    wait_for(&mut scene, "game", "activeFocus", "true", 5000);
    scene.wait(120);
    scene.pad(UiButton::Guide);
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    wait_for(&mut scene, "cardCanvas", "slide", "0", 3000);
    for _ in 0..4 {
        scene.pad(UiButton::Down);
    }
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "cheatSearch", "shown", "true", 3000);
    assert_eq!(scene.property("cheatSearch", "hasSearch"), "false", "Game 2 starts without stale search");
    assert_eq!(scene.property("cheatSearch", "hitCount"), "0");
    assert_eq!(scene.property("cheatSearch", "frozenCount"), "0");

    scene.assert_quiet();
    sdl.detach(pad);
}
