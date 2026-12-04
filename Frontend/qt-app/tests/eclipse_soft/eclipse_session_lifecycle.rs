//! Regression tests for handheld session close/reopen, Quit Game when not running, Game Mode background guard, and PickSlot resume.

use crate::common::console::card_words;
use crate::common::{approved_console_core, sandbox, wait_for};
use crate::eclipse_board::object;
use crate::eclipse_resume_oracle::{open_eclipse_program_with_cores, prepare_testcore_slot0};
use cxx_qt_lib::QString;
use emusen_client_fixture::image;
use emusen_kit_core::input::UiButton;
use emusen_qt_models::screens::qobject::Screens;
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_test::virtual_pad::Sdl;
use emusen_qt_test::{Harness, Scene};
use std::pin::Pin;

fn theme_object(scene: &mut Scene<'_>, name: &str) -> u64 {
    let tree = scene.tree();
    tree.nodes[tree.find_named(name).unwrap_or_else(|| panic!("{name} placed")) as usize]
        .id
        .parse()
        .unwrap()
}

fn choose_pause_row(scene: &mut emusen_qt_test::Scene<'_>, label: &str) {
    let rows = card_words(scene);
    let target = rows.iter().position(|(name, _)| name == label).unwrap_or_else(|| panic!("row {label:?} in {rows:?}"));
    let current: usize = scene.property("pause", "current").parse().unwrap_or(0);
    if target > current {
        for _ in current..target {
            scene.pad(UiButton::Down);
        }
    } else {
        for _ in target..current {
            scene.pad(UiButton::Up);
        }
    }
    scene.pad(UiButton::Accept);
}

#[test]
fn eclipse_session_lifecycle_guards_quit_game_menu_chord_background_and_pick_slot() {
    let world = sandbox("qt-app-eclipse-session-lifecycle", &[("psx", "Tower Set.cue")]);
    let cores = world.dir("Cores");
    approved_console_core(&cores);
    let tower_path = world.root.join("Roms/psx/Tower Set.cue").to_string_lossy().into_owned();
    let test_roms = world.dir("Roms/test");
    std::fs::create_dir_all(&test_roms).unwrap();
    let rom_pick = test_roms.join("Pick Slot Drift (USA).tst");
    std::fs::write(&rom_pick, image(&[1, 2, 3, 4])).unwrap();

    let sdl = Sdl::open();
    let pad = sdl.attach("Wireless Controller", 0x045e, 0x028e);
    let mut harness = Harness::new();
    let (rt_pick, sid_pick, _) = prepare_testcore_slot0(&world, &mut harness, &rom_pick, None);
    let mut scene = open_eclipse_program_with_cores(&mut harness, 1280, 800, true, Some(&pad.id.to_string()), Some(&cores));
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);

    // 1. Quit Game from Screens.Pause when session.running == false returns to origin and clears game.
    let home_id = theme_object(&mut scene, "homeScreen");
    assert!(emusen_theme_qt::host::actions(object(home_id))
        .expect("Actions")
        .play(&QString::from(&tower_path)));
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    assert_eq!(scene.property("session", "running"), "false");
    assert_eq!(scene.property("session", "game"), tower_path);

    scene.pad(UiButton::Guide);
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    wait_for(&mut scene, "cardCanvas", "slide", "0", 3000);
    scene.wait(100);
    choose_pause_row(&mut scene, "Leave");
    scene.wait(120);
    choose_pause_row(&mut scene, "Quit Game...");
    scene.wait(120);
    choose_pause_row(&mut scene, "Yes");
    wait_for(&mut scene, "screens", "shown", "Home", 5000);
    assert_eq!(scene.property("session", "game"), "", "Quit Game clears session.game");

    // 2. Menu Chord cannot open Screens.Pause over a non-running session with no active game.
    let screens_ptr = scene.object("screens") as *mut Screens;
    assert!(!screens_ptr.is_null());
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.play();
    wait_for(&mut scene, "screens", "shown", "Game", 3000);
    assert_eq!(scene.property("session", "running"), "false");
    assert_eq!(scene.property("session", "game"), "");
    scene.pad(UiButton::Guide);
    scene.wait(250);
    assert_eq!(scene.property("screens", "shown"), "Game", "Menu Chord must not open Pause over non-running session");
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.closed();
    wait_for(&mut scene, "screens", "shown", "Home", 3000);

    // 3. Answer::PickSlot opens Load Slots and clears holding so canceling/resuming unpauses cleanly.
    let session_ptr = scene.object("session") as *mut SessionModel;
    assert!(!session_ptr.is_null());
    unsafe { Pin::new_unchecked(&mut *session_ptr) }.attach_resume_test_session(rt_pick, sid_pick, &rom_pick.to_string_lossy());
    wait_for(&mut scene, "session", "resumeAsked", "true", 2000);
    wait_for(&mut scene, "screens", "shown", "Game", 3000);
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "session", "resumeAsked", "false", 3000);
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    wait_for(&mut scene, "cardCanvas", "slide", "0", 3000);
    assert_eq!(scene.property("session", "paused"), "true");
    scene.wait(100);
    // Cancel out of Load State back to Pause root, then Resume -> must unpause cleanly.
    scene.pad(UiButton::Back);
    scene.wait(120);
    choose_pause_row(&mut scene, "Resume");
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    wait_for(&mut scene, "session", "paused", "false", 5000);

    // 4. SteamOS Game Mode suppresses background-pause from transient !Window.active focus blips.
    assert!(scene.set_property("program", "gameMode", "true"));
    assert!(scene.set_property("program", "visible", "false"));
    scene.wait(200);
    assert_eq!(scene.property("session", "background"), "false", "gameMode ignores !Window.active blips");
    assert_eq!(scene.property("session", "paused"), "false", "gameMode does not silently freeze gameplay");
    assert!(scene.set_property("program", "visible", "true"));
    scene.wait(100);

    // 5. set_background(false) never resumes underneath an open Screens.Pause.
    assert!(scene.set_property("program", "gameMode", "false"));
    assert!(scene.set_property("session", "background", "true"));
    assert_eq!(scene.property("session", "paused"), "true");
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.menu();
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    assert_eq!(scene.property("session", "inFront"), "false");
    assert!(scene.set_property("session", "background", "false"));
    scene.wait(120);
    assert_eq!(scene.property("session", "paused"), "true", "foreground return must not resume underneath Pause");

    // Close cleanly before teardown.
    unsafe { Pin::new_unchecked(&mut *session_ptr) }.close();
    wait_for(&mut scene, "screens", "shown", "Home", 5000);
    assert_eq!(scene.property("session", "game"), "");
    scene.assert_quiet();
}
