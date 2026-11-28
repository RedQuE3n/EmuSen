//! Eclipse 2.0 dedicated Rewind Preview Window integration tests on the software backend.

use crate::common::console::card_words;
use crate::common::{approved_console_core, sandbox, wait_for};
use crate::eclipse_board::{boxes, kit_tokens, object, painted, read, resize_settle};
use crate::eclipse_resume_oracle::{open_eclipse_program_with_cores, prepare_testcore_slot0};
use cxx_qt_lib::QString;
use emusen_crystal_client::frame_info;
use emusen_kit_core::audit::{self, fit, Rect};
use emusen_kit_core::input::{ElementId, UiButton, WalkForm};
use emusen_kit_core::tokens::Colour;
use emusen_qt_models::pause::{DiscFacts, Facts, SlotFact};
use emusen_qt_models::reel;
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_test::harness::Measures;
use emusen_qt_test::virtual_pad::Sdl;
use emusen_qt_test::{Harness, Scene};
use std::collections::BTreeMap;
use std::pin::Pin;

fn theme_object(scene: &mut Scene<'_>, name: &str) -> u64 {
    let tree = scene.tree();
    tree.nodes[tree.find_named(name).unwrap_or_else(|| panic!("{name} placed")) as usize]
        .id
        .parse()
        .unwrap()
}

fn assert_rewind_fit(scene: &mut Scene<'_>, w: i32, h: i32) {
    resize_settle(scene, w, h);
    let tree = scene.tree();
    let bx = boxes(&tree, 1.0);
    let win = bx.get("rewindWindow").expect("rewindWindow box");
    assert!(
        win.x >= 0.0 && win.y >= 0.0 && win.right() <= f64::from(w) + 1.0 && win.bottom() <= f64::from(h) + 1.0,
        "rewindWindow out of {w}x{h}: {win:?}"
    );
    for child in ["rewindPrevPeek", "rewindMainFrame", "rewindNextPeek", "rewindFilmstrip", "rewindCommitBtn"] {
        let c = bx.get(child).unwrap_or_else(|| panic!("{child} box"));
        assert!(
            c.x >= win.x - 1.0 && c.y >= win.y - 1.0 && c.right() <= win.right() + 1.0 && c.bottom() <= win.bottom() + 1.0,
            "{child} overflows rewindWindow at {w}x{h}: {c:?} vs {win:?}"
        );
    }
    let subtree_id = ElementId(tree.find_named("rewindWindowCanvas").expect("rewindWindowCanvas node"));
    let subtree = tree.root.find(subtree_id).expect("rewindWindowCanvas subtree");
    let measures = Measures::of(WalkForm::BigScreen, f64::from(h));
    let smallest = measures.floor * audit::DESKTOP_CAPS * measures.unit;
    let faults: Vec<String> = fit(subtree, Rect::new(0.0, 0.0, f64::from(w), f64::from(h)), measures.slack, smallest)
        .into_iter()
        .map(|f| {
            let who: Vec<String> = f.items().into_iter().map(|i| tree.nodes[i.0 as usize].name.clone()).collect();
            format!("{f} ({})", who.join("; "))
        })
        .collect();
    assert!(faults.is_empty(), "rewindWindowCanvas fit faults at {w}x{h}:\n{}", faults.join("\n"));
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
    let mut scene = open_eclipse_program_with_cores(&mut harness, 1280, 800, true, Some(&pad.id.to_string()), Some(&cores));
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);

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

    // Held Right/Left release leaves holding mode cleared.
    scene.pad(UiButton::Right);
    scene.wait(60);
    assert_eq!(read(&scene.tree(), "rewindTimeBadgeText", "text"), before_badge);

    // Fits cleanly at all handheld, desktop, and 4K display sizes.
    for (w, h) in [(1280, 720), (1280, 800), (1920, 1080), (3840, 2160), (1920, 1200)] {
        assert_rewind_fit(&mut scene, w, h);
    }

    // Back returns to Pause Card cleanly without resuming gameplay.
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "pause", "rewindWindowOpen", "false", 3000);
    assert_eq!(scene.property("screens", "shown"), "Pause");
    assert_eq!(scene.property("cardCanvas", "visible"), "true");

    // Re-open Rewind and commit returns straight to Game with Pause Card staying hidden.
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "pause", "rewindWindowOpen", "true", 3000);
    scene.wait(80);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    assert_eq!(scene.property("cardCanvas", "visible"), "false");

    scene.assert_quiet();
    sdl.detach(pad);
}

#[test]
fn eclipse_rewind_window_loads_real_session_reel_thumbnail() {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let world = sandbox("qt-app-eclipse-rewind-thumb", &[("test", "Reel Light (USA).tst")]);
    let rom = world.root.join("Roms/test/Reel Light (USA).tst");
    std::fs::write(&rom, emusen_client_fixture::image(&[1, 2, 3, 4])).unwrap();

    let sdl = Sdl::open();
    let pad = sdl.attach("Wireless Controller", 0x045e, 0x028e);
    let mut harness = Harness::new();
    let (rt, sid, _) = prepare_testcore_slot0(&world, &mut harness, &rom, None);
    reel::keep(&rt, sid).expect("enable rewind reel");
    let mut frame = frame_info();
    for _ in 0..120 {
        rt.frame(sid, &mut frame).expect("step testcore frame");
    }

    let mut scene = open_eclipse_program_with_cores(&mut harness, 1280, 800, true, Some(&pad.id.to_string()), None);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);

    let session_ptr = scene.object("session") as *mut SessionModel;
    assert!(!session_ptr.is_null());
    unsafe { Pin::new_unchecked(&mut *session_ptr) }.attach_resume_test_session(rt, sid, &rom.to_string_lossy());
    wait_for(&mut scene, "session", "resumeAsked", "true", 2000);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    wait_for(&mut scene, "game", "activeFocus", "true", 5000);
    scene.wait(100);

    scene.pad(UiButton::Guide);
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    wait_for(&mut scene, "cardCanvas", "slide", "0", 3000);
    for _ in 0..3 {
        scene.pad(UiButton::Down);
    }
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "pause", "rewindWindowOpen", "true", 3000);
    wait_for(&mut scene, "rewindMainPicture", "status", "Ready", 5000);
    assert_eq!(scene.property("rewindMainPicture", "visible"), "true");
    assert_rewind_fit(&mut scene, 1920, 1200);

    scene.assert_quiet();
    sdl.detach(pad);
}
