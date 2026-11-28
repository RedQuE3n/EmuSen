//! Eclipse 2.0 in-game Cheat Search workbench integration test on the software backend.

use crate::common::console::card_words;
use crate::common::{sandbox, wait_for};
use crate::eclipse_resume_oracle::prepare_testcore_slot0;
use cxx_qt_lib::QString;
use emusen_client_fixture::library;
use emusen_kit_core::input::UiButton;
use emusen_qt::MAIN_URL;
use emusen_qt_models::cheat_search_model::qobject::CheatSearchModel;
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_test::virtual_pad::Sdl;
use emusen_qt_test::Harness;
use std::pin::Pin;

const ECLIPSE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/eclipse");

#[test]
fn eclipse_cheat_search_opens_scans_pokes_freezes_saves_and_updates_pause_badge() {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let world = sandbox("qt-app-eclipse-cs", &[("test", "Cheat Light (USA).tst")]);
    let rom = world.root.join("Roms/test/Cheat Light (USA).tst");
    std::fs::write(&rom, emusen_client_fixture::image(&[1, 2, 3, 4])).unwrap();

    let sdl = Sdl::open();
    let pad = sdl.attach("Wireless Controller", 0x045e, 0x028e);
    let mut harness = Harness::new();
    let (rt, sid, _) = prepare_testcore_slot0(&world, &mut harness, &rom, None);
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "onlyPads", &pad.id.to_string()));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    assert!(scene.set_property("program", "theme", &std::fs::canonicalize(ECLIPSE).unwrap().display().to_string()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);

    // Attach synthetic session, enter Pause Card, and navigate to Cheat Search.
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
    scene.wait(100);
    assert!(scene.tree().nodes.iter().any(|n| n.visible && n.name == "cheatSearchStage"), "Cheat Search stage visible");

    let cs_ptr = scene.object("cheatSearch") as *mut CheatSearchModel;
    assert!(!cs_ptr.is_null());
    let mut cs = unsafe { Pin::new_unchecked(&mut *cs_ptr) };
    cs.as_mut().set_width(1);
    cs.as_mut().run_scan();
    scene.wait(80);
    let hits: i32 = scene.property("cheatSearch", "hitCount").parse().unwrap_or(0);
    assert!(hits > 0, "initial unknown scan produces hits: {hits}");

    // Poke, freeze, and save first hit.
    cs.as_mut().select_hit(0);
    cs.as_mut().open_poke_hit(0);
    cs.as_mut().set_poke_text(&QString::from("55"));
    cs.as_mut().apply_poke();
    cs.as_mut().toggle_freeze_hit(0);
    cs.as_mut().set_save_title(&QString::from("Custom Test Cheat"));
    cs.as_mut().save_to_yours();
    scene.wait(80);
    let frozen: i32 = scene.property("cheatSearch", "frozenCount").parse().unwrap_or(0);
    assert_eq!(frozen, 1, "one active freeze created");

    // Returning to Pause Card updates the Cheat Search row badge.
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "cheatSearch", "shown", "false", 3000);
    wait_for(&mut scene, "cardCanvas", "visible", "true", 3000);
    scene.wait(80);
    let updated = card_words(&mut scene);
    assert!(updated[4].1.contains("Hits") && updated[4].1.contains("1 Frozen"), "unexpected badge: {:?}", updated[4]);

    scene.assert_quiet();
    sdl.detach(pad);
}
