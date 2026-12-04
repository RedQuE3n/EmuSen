//! Shared oracle for Eclipse 2.0 Pause Drawer and all subpages (R-20261128-2).
#![allow(dead_code)]

use crate::common::console::{card_words, until};
use crate::common::{approved_console_core, draw_covers, sandbox, wait_for};
use crate::eclipse_board::{boxes, object, painted, picture, read};
use cxx_qt_lib::QString;
use emusen_client_fixture::library;
use emusen_crystal_client::shapes::{SettingRow, ShownWith};
use emusen_kit_core::input::UiButton;
use emusen_kit_core::tokens::Colour;
use emusen_platform_client::galaxia::consts::{FILE_GRAPHICS, MODEL_APP_SETTINGS, MODEL_GRAPHICS_CONFIG};
use emusen_platform_client::Platform;
use emusen_qt::MAIN_URL;
use emusen_qt_models::cards::{Card as MediaCard, Medium, Slot};
use emusen_qt_models::cheats::Switch;
use emusen_qt_models::pause::{CardFacts, DiscFacts, Facts, SlotFact};
use emusen_qt_models::words;
use emusen_qt_test::virtual_pad::Sdl;
use emusen_qt_test::{Harness, Scene};
use serde_json::json;
use std::collections::BTreeMap;

const ECLIPSE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/eclipse");
const DAY: i64 = 86_400;

fn midnight() -> i64 {
    words::now().div_euclid(DAY) * DAY
}

fn theme_object(scene: &mut Scene<'_>, name: &str) -> u64 {
    let tree = scene.tree();
    tree.nodes[tree.find_named(name).unwrap_or_else(|| panic!("{name} is placed")) as usize].id.parse().unwrap()
}

fn file_url(path: &std::path::Path) -> String {
    format!("file://{}", path.display())
}

fn base_facts(tower_path: &str, slot1: &str, slot2: &str) -> Facts {
    let held: Vec<u64> = (0..=56).map(|i| 1000 + i * 30).collect();
    let slots = vec![
        SlotFact { slot: 1, exists: true, when: "Sun 8 Nov, 20:40".into(), picture: slot1.to_owned() },
        SlotFact { slot: 2, exists: true, when: "Sun 8 Nov, 21:42".into(), picture: slot2.to_owned() },
    ];
    let mut slot_when = BTreeMap::new();
    slot_when.insert(1, "8:40 PM".into());
    slot_when.insert(2, "8 November".into());
    let mut facts = Facts {
        path: tower_path.to_owned(),
        system: "psx".into(),
        slot: 2,
        speed: 100,
        rewind_seconds: 42.0,
        held,
        now: 2690,
        slots,
        slot_when,
        discs: DiscFacts { count: 3, index: Some(0), lid_open: false, unread: false, can_change: true },
        cheats: vec![Switch { description: "Infinite lives".into(), on: false }],
        active_shader: "Serenity CRT".into(),
        ..Facts::default()
    };
    facts.cards = card_facts(&["Card 1", "Card 2", "Card 3"], 2);
    facts
}

fn card_facts(labels: &[&str], held_count: usize) -> CardFacts {
    let drawer_cards: Vec<MediaCard> = labels
        .iter()
        .enumerate()
        .map(|(i, name)| MediaCard {
            path: format!("/cards/{name}.mcd"),
            name: (*name).into(),
            label: (*name).into(),
            games_own: false,
            held_by: (i < held_count).then(|| "Tower Set".to_owned()),
        })
        .collect();
    let choices: Vec<String> = labels.iter().map(|s| (*s).to_owned()).collect();
    CardFacts {
        console: "PlayStation".into(),
        media: vec![Medium {
            medium: "psx.card".into(),
            title: "Memory Card".into(),
            noun: "Card".into(),
            noun_in_text: "card".into(),
            extension: ".mcd".into(),
            kind: "card".into(),
            capacity: Some(15),
            unit: Some("block".into()),
            mode: "named".into(),
            mode_key: "Cards".into(),
            slots: vec![
                Slot { label: "Slot 1".into(), name: "Card 1".into(), path: "/cards/Card 1.mcd".into() },
                Slot { label: "Slot 2".into(), name: "Card 2".into(), path: "/cards/Card 2.mcd".into() },
            ],
            cards: drawer_cards,
            next_name: format!("Card {}", labels.len() + 1),
            opened: Vec::new(),
        }],
        schema: vec![
            SettingRow {
                key: "Cards".into(),
                label: "Mode".into(),
                kind: "choice".into(),
                default: Some("named".into()),
                choices: Some(vec!["shared".into(), "named".into(), "per_game".into()]),
                choice_labels: Some(vec!["Shared".into(), "Named".into(), "Per game".into()]),
                ..SettingRow::default()
            },
            SettingRow {
                key: "Card1".into(),
                label: "Slot 1".into(),
                kind: "choice".into(),
                default: Some("Card 1".into()),
                choices: Some(choices.clone()),
                shown_with: Some(ShownWith { key: "Cards".into(), value: "named".into() }),
                ..SettingRow::default()
            },
            SettingRow {
                key: "Card2".into(),
                label: "Slot 2".into(),
                kind: "choice".into(),
                default: Some("Card 2".into()),
                choices: Some(choices),
                shown_with: Some(ShownWith { key: "Cards".into(), value: "named".into() }),
                ..SettingRow::default()
            },
        ],
        values: BTreeMap::from([("Cards".into(), "named".into()), ("Card1".into(), "Card 1".into()), ("Card2".into(), "Card 2".into())]),
    }
}

fn assert_pause_drawer_geometry(scene: &mut Scene<'_>, label: &str) {
    let tree = scene.tree();
    let bx = boxes(&tree, 1.0);
    let drawer = bx.get("pauseDrawerBg").unwrap_or_else(|| panic!("{label}: pauseDrawerBg visible"));
    assert!(drawer.x >= 0.0 && drawer.x <= 40.0, "{label}: pause drawer must dock at left edge, got x={:.1}", drawer.x);
    assert!(drawer.w >= 320.0 && drawer.w <= 640.0, "{label}: pause drawer width {:.1} out of range", drawer.w);
    assert!(
        !tree.nodes.iter().any(|n| n.visible && n.name == "AdaptiveCardPane"),
        "{label}: Eclipse 2.0 Pause must never show floating AdaptiveCardPane"
    );
    assert!(
        !tree.nodes.iter().any(|n| n.visible && n.name == "cardDisc"),
        "{label}: Eclipse 2.0 Pause must never render CoronaDisc"
    );
    assert!(
        tree.nodes.iter().any(|n| n.visible && n.name == "pauseDrawerFooter"),
        "{label}: pauseDrawerFooter visible"
    );
}

/// Runs Eclipse 2.0 Pause Drawer navigation, 8-slot grids, and subpages on the active backend.
pub fn pause(backend: &str) {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    std::env::set_var("TZ", "UTC");
    let roms = [
        ("psx", "Tower Set.cue"),
        ("psx", "Glass Orchard.cue"),
        ("psx", "Ninth Lantern.cue"),
        ("psx", "Saltwater Kings.cue"),
    ];
    let world = sandbox(&format!("qt-app-eclipse-pause-{backend}"), &roms);
    let cores = world.dir("Cores");
    approved_console_core(&cores);
    let tower_path = world.root.join("Roms/psx/Tower Set.cue").to_string_lossy().into_owned();

    let mut harness = Harness::new();
    let media = world.dir("EsdeMedia");
    let shots = world.dir("Shots");
    let slot1_path = shots.join("slot1.png");
    let slot2_path = shots.join("slot2.png");
    let pictures = vec![
        (media.join("psx/covers/Tower Set.png"), (400, 500), 1, String::new()),
        (media.join("psx/covers/Glass Orchard.png"), (400, 500), 2, String::new()),
        (media.join("psx/covers/Ninth Lantern.png"), (400, 500), 3, String::new()),
        (slot1_path.clone(), (320, 240), 4, String::new()),
        (slot2_path.clone(), (320, 240), 5, String::new()),
    ];
    draw_covers(&mut harness, &world.root, &pictures, |_| {});
    let platform = Platform::load(library()).unwrap();
    let mut settings = platform.model_load(MODEL_APP_SETTINGS, None, "appsettings.json").unwrap().unwrap();
    settings["EsdeMediaDirectory"] = json!(media.to_str().unwrap());
    settings["OpenEmuFallback"] = json!(false);
    settings["Volume"] = json!(0.6);
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    let gfx_file = platform.file(FILE_GRAPHICS).unwrap();
    let gfx_name = gfx_file.file_name().unwrap().to_str().unwrap();
    let mut gfx = platform.model_load(MODEL_GRAPHICS_CONFIG, None, gfx_name).unwrap().unwrap_or_else(|| platform.model_new(MODEL_GRAPHICS_CONFIG).unwrap());
    gfx["Consoles"]["PlayStation"]["ScreenFilter"] = json!("CRT");
    gfx["Consoles"]["PlayStation"]["Overscan"] = json!("tv");
    gfx["Consoles"]["PlayStation"]["PictureShape"] = json!("tv");
    gfx["ShaderParameters"]["PlayStation"]["CRT"]["quality"] = json!("1");
    platform.model_save(MODEL_GRAPHICS_CONFIG, None, gfx_name, &gfx).unwrap();

    let sdl = Sdl::open();
    let pad = sdl.attach("Wireless Controller", 0x045e, 0x028e);
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "onlyPads", &pad.id.to_string()));
    assert!(scene.set_property("library", "cores", cores.to_str().unwrap()));
    assert!(scene.set_property("program", "coverStores", media.to_str().unwrap()));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    assert!(scene.set_property("program", "theme", &std::fs::canonicalize(ECLIPSE).unwrap().display().to_string()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    until(&mut scene, 10, "virtual pad connected", |s| s.property("pads", "connected") == "1");
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    assert_eq!(scene.property("theme", "failed"), "false", "{}", scene.property("theme", "warnings"));
    assert!(scene.set_property("clock", "now", &(midnight() + 21 * 3600 + 41 * 60).to_string()));
    let family = emusen_kit_qt::kinds::family_of(emusen_kit_core::glyph::PadFamily::Xbox).repr;
    assert!(scene.set_property("theme", "family", &family.to_string()));
    assert!(scene.set_property("cardCanvas", "battery", "82"));
    scene.wait(300);

    // Launch Tower Set into Game screen (feed == 0 keeps SessionModel quiet), then open Pause Card via Guide.
    let home_id = theme_object(&mut scene, "homeScreen");
    assert!(emusen_theme_qt::host::actions(object(home_id)).expect("Actions").play(&QString::from(&tower_path)));
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    scene.wait(100);
    scene.pad(UiButton::Guide);
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    wait_for(&mut scene, "cardCanvas", "slide", "0", 3000);
    scene.wait(200);

    let facts = base_facts(&tower_path, &file_url(&slot1_path), &file_url(&slot2_path));
    assert!(scene.set_property("pause", "facts", &facts.to_json()));
    let settings_facts = json!({ "game": tower_path, "system": "psx" }).to_string();
    assert!(scene.set_property("settingsModel", "facts", &settings_facts));
    scene.wait(200);

    // Pause Drawer root: left-docked panel, Quick State Strip, Take Screenshot row, zero floating pane.
    assert_pause_drawer_geometry(&mut scene, "Pause Root");
    assert!(scene.tree().nodes.iter().any(|n| n.visible && n.name == "quickStateStrip"), "Quick State Strip visible on root");
    assert_eq!(
        card_words(&mut scene),
        vec![
            ("Resume".into(), "".into()),
            ("Save State".into(), "All 8".into()),
            ("Load State".into(), "2 Ready".into()),
            ("Rewind".into(), "42 s".into()),
            ("Cheat Search".into(), "Search".into()),
            ("Speed".into(), "100%".into()),
            ("Take Screenshot".into(), "Capture".into()),
            ("Change Disc".into(), "".into()),
            ("Core Options".into(), "".into()),
            ("Game Options".into(), "".into()),
            ("Leave".into(), "".into()),
        ]
    );
    assert_eq!(read(&scene.tree(), "cardTitle", "text"), "Tower Set");
    assert_eq!(read(&scene.tree(), "quickMenuWords", "text"), "Serenity CRT");
    let root_boxes = boxes(&scene.tree(), 1.0);
    let resume_box = root_boxes.get("cardRow.0").expect("Resume row visible");
    let strip_box = root_boxes.get("quickStateStrip").expect("Quick State Strip visible");
    let save_box = root_boxes.get("cardRow.1").expect("Save State row visible");
    let load_box = root_boxes.get("cardRow.2").expect("Load State row visible");
    let leave_box = root_boxes.get("cardRow.10").expect("Leave row visible");
    let footer_box = root_boxes.get("pauseDrawerFooter").expect("pauseDrawerFooter visible");
    assert!(resume_box.y + resume_box.h <= strip_box.y + 1.0, "Resume must appear above Quick State Strip");
    assert!(strip_box.y + strip_box.h <= save_box.y + 1.0, "Quick State Strip must appear above Save/Load pair");
    assert!((save_box.y - load_box.y).abs() <= 2.0 && save_box.x + save_box.w <= load_box.x + 1.0, "Save/Load must sit 2-up side-by-side");
    assert!(leave_box.y + leave_box.h <= footer_box.y + 1.0, "Leave row must fit cleanly above pauseDrawerFooter");
    assert_eq!(read(&scene.tree(), "rowDesc.3", "text"), "Preview captured states & scrub timeline");
    assert_eq!(read(&scene.tree(), "rowDesc.8", "text"), "Configure active core settings, categories & hints");
    picture(&mut scene, &format!("pause-1920x1200-{backend}.png"));

    // Save State opens 2-up 8-slot grid inside the left drawer; Load State does the same.
    scene.pad(UiButton::Down);
    scene.wait(80);
    scene.pad(UiButton::Right);
    scene.wait(60);
    assert_eq!(scene.property("session", "slot"), "3", "Right on Save State steps Slot 3");
    scene.pad(UiButton::Accept);
    scene.wait(160);
    assert_pause_drawer_geometry(&mut scene, "Save Slots");
    assert_eq!(scene.property("pause", "title"), "Save State (8 Slots)");
    let save_tree = scene.tree();
    assert!(save_tree.nodes.iter().any(|n| n.visible && n.name == "pauseSlotGrid"), "8-slot grid visible");
    for s in 1..=8 {
        assert!(save_tree.nodes.iter().any(|n| n.visible && n.name == format!("pauseSlotCard.{s}")), "pauseSlotCard.{s} visible");
    }
    scene.pad(UiButton::Back);
    scene.wait(120);
    assert_eq!(scene.property("pause", "title"), "Tower Set");
    assert_eq!(scene.property("pause", "current"), "1", "Back from Save Slots restores Save State focus");

    // Step down to Speed (row 5), verify Right steps to 300%, then open Change Disc (row 7).
    for _ in 0..4 {
        scene.pad(UiButton::Down);
    }
    scene.wait(80);
    assert_eq!(scene.property("pause", "current"), "5", "4 Downs from Save State lands on Speed");
    scene.pad(UiButton::Right);
    scene.wait(60);
    assert_eq!(scene.property("session", "speed"), "300", "Right on Speed selects 300%");

    // Change Disc subpage stays inside the left drawer.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    scene.wait(200);
    assert_eq!(scene.property("pause", "title"), "Change Disc");
    assert_pause_drawer_geometry(&mut scene, "Change Disc");
    assert_eq!(
        card_words(&mut scene),
        vec![
            ("Tower Set (Disc 1)".into(), "Inserted".into()),
            ("Tower Set (Disc 2)".into(), "".into()),
            ("Tower Set (Disc 3)".into(), "".into()),
            ("Glass Orchard".into(), "".into()),
            ("Ninth Lantern".into(), "".into()),
            ("Saltwater Kings".into(), "".into()),
            ("Eject disc".into(), "".into()),
        ]
    );
    picture(&mut scene, &format!("pause-disc-1920x1200-{backend}.png"));
    scene.pad(UiButton::Back);
    scene.wait(150);
    assert_eq!(scene.property("pause", "title"), "Tower Set");

    // Core Options opens full-screen CoreSettingsEclipse over Pause and Back returns cleanly to Pause.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "coreSettingsEclipseCanvas", "visible", "true", 3000);
    assert_eq!(scene.property("screens", "shown"), "Pause");
    assert_eq!(scene.property("coreSettingsModel", "caller"), "pause");
    assert_eq!(scene.property("coreSettingsModel", "scope"), "game");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "coreSettingsLoader", "active", "false", 2000);
    assert_eq!(scene.property("pause", "title"), "Tower Set");

    // Game Options subpage stays inside the left drawer.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    scene.wait(200);
    assert_pause_drawer_geometry(&mut scene, "Game Options");
    assert_eq!(
        card_words(&mut scene),
        vec![
            ("Cheats".into(), "".into()),
            ("Controllers".into(), "".into()),
            ("Display".into(), "".into()),
            ("Sound".into(), "".into()),
            ("Memory Cards".into(), "".into()),
            ("Core Options".into(), "".into()),
            ("System & Debug".into(), "".into()),
        ]
    );
    picture(&mut scene, &format!("pause-options-1920x1200-{backend}.png"));

    // Cheats subpage includes Master Cheats Switch, Apply Cheats primary row, and staged toggle + Y apply.
    scene.pad(UiButton::Accept);
    until(&mut scene, 5, "Cheats opened", |s| s.property("pause", "title") == "Cheats" && !card_words(s).is_empty());
    assert_pause_drawer_geometry(&mut scene, "Cheats");
    let cheat_rows = card_words(&mut scene);
    assert_eq!(cheat_rows[0].0, "Master Cheats Switch");
    assert_eq!(cheat_rows[1].0, "Apply Cheats");
    assert_eq!(cheat_rows[2].0, "Infinite lives");
    // Stage toggling Infinite lives -> Apply Cheats (1), capture screenshots at 1920x1200 and 1280x800, then apply via Y.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    until(&mut scene, 5, "Apply Cheats shows pending count", |s| card_words(s).get(1).is_some_and(|r| r.0 == "Apply Cheats (1)"));
    picture(&mut scene, &format!("pause-cheats-1920x1200-{backend}.png"));
    if let Some(folder) = std::env::var_os("EMUSEN_ECLIPSE_PICTURES") {
        std::fs::create_dir_all(&folder).unwrap();
        scene.resize(1280, 800);
        scene.wait(250);
        let p = std::path::Path::new(&folder).join(format!("pause-cheats-1280x800-{backend}.png"));
        assert!(scene.grab(&p.display().to_string()), "{} is grabbed", p.display());
        scene.resize(1920, 1200);
        scene.wait(200);
    }
    scene.pad(UiButton::Search);
    until(&mut scene, 5, "Y applies staged cheats", |s| card_words(s).get(1).is_some_and(|r| r.0 == "Apply Cheats"));
    scene.pad(UiButton::Back);
    scene.wait(100);

    // System & Debug opens from Game Options over the paused session and Back returns cleanly to Pause.
    for _ in 0..6 {
        scene.pad(UiButton::Down);
    }
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "debugEclipseCanvas", "visible", "true", 3000);
    assert_eq!(scene.property("screens", "shown"), "Pause");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "debugLoader", "active", "false", 2000);
    assert_eq!(scene.property("pause", "title"), "Game Options");
    for _ in 0..6 {
        scene.pad(UiButton::Up);
    }
    scene.wait(60);

    // Controllers subpage stays inside the left drawer and renders inline LIVE CONSOLE BINDINGS OVERLAY.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    until(&mut scene, 5, "Controllers opened", |s| s.property("pause", "title") == "Controllers" && !card_words(s).is_empty());
    scene.wait(120);
    assert_pause_drawer_geometry(&mut scene, "Controllers");
    assert!(scene.tree().nodes.iter().any(|n| n.visible && n.name == "pauseControllerOverlay"), "inline controller bindings overlay visible");
    assert_eq!(
        card_words(&mut scene),
        vec![
            ("Player 1".into(), "Wireless Controller".into()),
            ("Player 2".into(), "None".into()),
            ("Profile".into(), "Default".into()),
            ("Bindings".into(), "".into()),
            ("Swap Players".into(), "".into()),
        ]
    );
    picture(&mut scene, &format!("pause-controllers-1920x1200-{backend}.png"));
    scene.pad(UiButton::Back);
    scene.wait(100);

    // Display subpage stays inside left drawer with live shader stepping.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    until(&mut scene, 5, "Display opened", |s| s.property("pause", "title") == "Display" && !card_words(s).is_empty());
    scene.wait(120);
    assert_pause_drawer_geometry(&mut scene, "Display");
    assert_eq!(
        card_words(&mut scene),
        vec![
            ("Shader".into(), "CRT".into()),
            ("Shader levers".into(), "".into()),
            ("Crop overscan".into(), "TV overscan".into()),
            ("Picture shape".into(), "TV shape".into()),
        ]
    );
    assert_eq!(read(&scene.tree(), "pauseOpenShadersLabel", "text"), "Open Shaders (PlayStation) \u{203a}");
    picture(&mut scene, &format!("pause-display-1920x1200-{backend}.png"));
    scene.pad(UiButton::Right);
    until(&mut scene, 5, "Shader CRT (Lottes)", |s| card_words(s)[0].1 == "CRT (Lottes)");
    scene.pad(UiButton::Left);
    until(&mut scene, 5, "Shader CRT restored", |s| card_words(s)[0].1 == "CRT");
    scene.pad(UiButton::Back);
    scene.wait(100);

    // Sound subpage stays inside left drawer and steps Volume cleanly.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    until(&mut scene, 5, "Sound opened", |s| s.property("pause", "title") == "Sound" && !card_words(s).is_empty());
    scene.wait(120);
    assert_pause_drawer_geometry(&mut scene, "Sound");
    assert_eq!(card_words(&mut scene), vec![("Volume".into(), "60%".into()), ("Output".into(), "System default".into())]);
    picture(&mut scene, &format!("pause-sound-1920x1200-{backend}.png"));
    for _ in 0..4 {
        scene.pad(UiButton::Right);
        scene.wait(40);
    }
    until(&mut scene, 5, "Volume at 80%", |s| card_words(s)[0].1 == "80%");
    scene.pad(UiButton::Back);
    scene.wait(100);

    // Memory Cards and Drawer stay inside left drawer.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    until(&mut scene, 5, "Memory Cards opened", |s| s.property("pause", "title") == "Memory Cards" && !card_words(s).is_empty());
    scene.wait(120);
    assert_pause_drawer_geometry(&mut scene, "Memory Cards");
    assert_eq!(
        card_words(&mut scene),
        vec![
            ("Slot 1".into(), "Card 1".into()),
            ("Slot 2".into(), "Card 2".into()),
            ("Mode".into(), "Named".into()),
            ("Cards".into(), "3 cards".into()),
        ]
    );
    for _ in 0..3 {
        scene.pad(UiButton::Down);
    }
    scene.pad(UiButton::Accept);
    until(&mut scene, 5, "Drawer opened", |s| card_words(s).len() == 3 && card_words(s)[0].0 == "Card 1");
    assert_pause_drawer_geometry(&mut scene, "Memory Cards Drawer");
    scene.pad(UiButton::Back);
    scene.wait(100);
    scene.pad(UiButton::Back);
    scene.wait(100);
    let mut no_cheats = facts.clone();
    no_cheats.cheats.clear();
    assert!(scene.set_property("pause", "facts", &no_cheats.to_json()));
    scene.wait(80);
    assert_eq!(card_words(&mut scene).len(), 6, "Game Options hides Cheats when none exist");
    assert!(scene.set_property("pause", "facts", &facts.to_json()));
    scene.pad(UiButton::Back);
    scene.wait(150);

    // Leave and Ask stay inside left drawer with confirmation subtitles.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    scene.wait(200);
    assert_pause_drawer_geometry(&mut scene, "Leave");
    assert_eq!(
        card_words(&mut scene),
        vec![
            ("Back to Library".into(), "".into()),
            ("Restart Game...".into(), "".into()),
            ("Quit Game...".into(), "".into()),
            ("Quit EmuSen...".into(), "".into()),
        ]
    );
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    scene.wait(200);
    assert_pause_drawer_geometry(&mut scene, "Ask");
    assert_eq!(card_words(&mut scene), vec![("No".into(), "".into()), ("Yes".into(), "".into())]);
    assert_eq!(painted(&scene.tree(), "rowBg.0"), Colour::parse("#FFF6E7D8"), "No row focused cream fill");
    assert_eq!(read(&scene.tree(), "cardSubtitle", "text"), "The game closes and the library comes back.");
    scene.pad(UiButton::Accept);
    scene.wait(100);
    assert_eq!(scene.property("pause", "title"), "Leave");
    assert_eq!(scene.property("pause", "current"), "2", "No returns to Quit Game row");
    scene.pad(UiButton::Up);
    scene.pad(UiButton::Accept);
    scene.wait(100);
    assert_eq!(scene.property("pause", "title"), "Restart Game?");
    assert_eq!(read(&scene.tree(), "cardSubtitle", "text"), "The game starts again from the beginning. Progress since your last save is lost.");
    scene.pad(UiButton::Back);
    scene.wait(100);
    assert_eq!(scene.property("pause", "current"), "1", "B returns to Restart Game row");
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    scene.wait(100);
    assert_eq!(scene.property("pause", "title"), "Quit EmuSen?");
    assert_eq!(read(&scene.tree(), "cardSubtitle", "text"), "The game closes, then EmuSen.");
    scene.pad(UiButton::Back);
    scene.wait(100);
    assert_eq!(scene.property("pause", "current"), "3", "B returns to Quit EmuSen row");

    // Launching from Home returns to Home on Back to Library; launching from Grid returns to exact Grid key and row.
    for _ in 0..3 {
        scene.pad(UiButton::Up);
    }
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);

    let lib_key = QString::from("library");
    let psx_key = QString::from("psx");
    let home_obj = theme_object(&mut scene, "homeScreen");
    assert!(emusen_theme_qt::host::actions(object(home_obj)).expect("Actions").open_section(&lib_key));
    wait_for(&mut scene, "screens", "shown", "Consoles", 3000);
    let cons_obj = theme_object(&mut scene, "consolesScreen");
    assert!(emusen_theme_qt::host::actions(object(cons_obj)).expect("Actions").open_console(&psx_key));
    wait_for(&mut scene, "screens", "shown", "Grid", 3000);
    wait_for(&mut scene, "screens", "key", "psx", 3000);
    until(&mut scene, 5, "grid loaded 4 psx games", |s| s.property("gridGames", "count") == "4");
    assert!(scene.set_property("gridGames", "focused", "2"));
    scene.wait(100);
    let ninth_path = world.root.join("Roms/psx/Ninth Lantern.cue").to_string_lossy().into_owned();
    let grid_obj = theme_object(&mut scene, "gridScreen");
    assert!(emusen_theme_qt::host::actions(object(grid_obj)).expect("Actions").play(&QString::from(&ninth_path)));
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    scene.wait(100);
    scene.pad(UiButton::Guide);
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    wait_for(&mut scene, "cardCanvas", "slide", "0", 3000);
    scene.wait(120);
    // Navigate to Leave -> Back to Library -> returns directly to Grid("psx") on row 2.
    for _ in 0..10 {
        scene.pad(UiButton::Down);
    }
    scene.pad(UiButton::Accept);
    scene.wait(150);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "screens", "shown", "Grid", 3000);
    assert_eq!(scene.property("screens", "key"), "psx", "Back to Library from Grid-launched game keeps console key");
    assert_eq!(scene.property("gridGames", "focused"), "2", "Back to Library preserves exact focused game row");

    scene.assert_quiet();
    sdl.detach(pad);
}
