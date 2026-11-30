//! Shared oracle for the Eclipse 2.0 Quick Menu (HomeCard) left drawer and Library Options (ListCard) centered modal.
#![allow(dead_code)]

use crate::common::{draw_covers, sandbox, wait_for};
use crate::eclipse_board::{boxes, object, painted, picture, read};
use cxx_qt_lib::QString;
use emusen_client_fixture::library;
use emusen_kit_core::input::UiButton;
use emusen_kit_core::tokens::Colour;
use emusen_platform_client::galaxia::consts::{FILE_GAMES, MODEL_APP_SETTINGS};
use emusen_platform_client::library::Library;
use emusen_platform_client::{Lent, Platform};
use emusen_qt::MAIN_URL;
use emusen_qt_models::{home_card, words};
use emusen_qt_test::{Harness, Scene};
use serde_json::{json, Value};

const ECLIPSE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/eclipse");
const DAY: i64 = 86_400;

const PSX_TITLES: [&str; 12] = [
    "Amber Coast", "Brass Lantern", "Cinder Mile", "Dune Signal", "Ember Drift", "Frost Gate",
    "Gilded Reef", "Harbor Echo", "Ivory Keep", "Jade Orbit", "Kestrel Bay", "Lumen Ridge",
];

fn midnight() -> i64 {
    words::now().div_euclid(DAY) * DAY
}

fn records(platform: &std::sync::Arc<Platform>) -> Library {
    let sqlite = Lent::open("libsqlite3.so.0").unwrap();
    Library::open(platform, &platform.file(FILE_GAMES).unwrap(), &sqlite).unwrap()
}

fn theme_object(scene: &mut Scene<'_>, name: &str) -> u64 {
    let tree = scene.tree();
    tree.nodes[tree.find_named(name).unwrap_or_else(|| panic!("{name} is placed")) as usize].id.parse().unwrap()
}

fn card_rows(scene: &mut Scene<'_>) -> Vec<(String, String)> {
    crate::common::console::card_words(scene)
}

fn assert_modal_card(scene: &mut Scene<'_>, label: &str) {
    let tree = scene.tree();
    let bx = boxes(&tree, 1.0);
    let modal = bx.get("cardModal").unwrap_or_else(|| panic!("{label}: cardModal visible"));
    assert!(modal.w >= 380.0 && modal.w <= 820.0, "{label}: modal width {:.1} out of range", modal.w);
    assert!(modal.x > 40.0, "{label}: modal should be centered, got x={:.1}", modal.x);
    assert!(
        !tree.nodes.iter().any(|n| n.visible && n.name == "cardDisc"),
        "{label}: Eclipse 2.0 Quick Menu / List Card must never render CoronaDisc"
    );
}

fn assert_left_drawer(scene: &mut Scene<'_>, label: &str) {
    let tree = scene.tree();
    let shown = |name: &str| tree.nodes.iter().any(|n| n.visible && n.name == name);
    assert!(shown("quickMenuDrawerBg"), "{label}: quickMenuDrawerBg visible");
    assert!(!shown("cardModal"), "{label}: no centered cardModal");
    assert!(!shown("cardDisc"), "{label}: Eclipse 2.0 Quick Menu must never render CoronaDisc");
    let bx = boxes(&tree, 1.0);
    let drawer = bx.get("quickMenuDrawerBg").unwrap_or_else(|| panic!("{label}: quickMenuDrawerBg placed"));
    assert!(drawer.x >= 12.0 && drawer.x <= 40.0, "{label}: drawer should dock left, got x={:.1}", drawer.x);
    assert!(drawer.w >= 330.0 && drawer.w <= 580.0, "{label}: drawer width {:.1} out of range", drawer.w);
    assert!(drawer.h >= 720.0, "{label}: drawer should run full height, got h={:.1}", drawer.h);
}

/// An audit grab of the scene at 1920x1200, by its file name.
fn audit(scene: &mut Scene<'_>, file: &str) {
    let shot = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".cache/emusen/audit/2026-11-30").join(file);
    std::fs::create_dir_all(shot.parent().unwrap()).unwrap();
    scene.resize(1920, 1200);
    scene.wait(500);
    assert!(scene.grab(shot.to_str().unwrap()), "{} is grabbed", shot.display());
    scene.resize(1280, 800);
    scene.wait(300);
}

/// The quick menu open over `shown`: `under` drawn behind the drawer and Home not, the drawer offering Home, and B back to `shown`.
fn quick_menu_over(scene: &mut Scene<'_>, shown: &str, under: &str, grab: Option<&str>) {
    wait_for(scene, "screens", "shown", "HomeCard", 3000);
    scene.wait(400);
    assert_left_drawer(scene, &format!("quick menu over {shown}"));
    assert_eq!(scene.property("screens", "homeCardOrigin"), shown, "the quick menu knows the screen under it");
    let tree = scene.tree();
    let drawn = |name: &str| tree.nodes.iter().any(|n| n.visible && n.name == name);
    assert!(drawn(under), "{shown}: {under} stays drawn under the quick menu");
    assert!(!drawn("homeScreen"), "{shown}: Home is not drawn under the quick menu");
    let rows = card_rows(scene);
    assert!(rows.iter().any(|(label, _)| label == words::HOME_SECTION), "{shown}: the quick menu offers Home: {rows:?}");
    if let Some(file) = grab {
        audit(scene, file);
    }
    scene.pad(UiButton::Back);
    wait_for(scene, "screens", "shown", shown, 3000);
    scene.wait(300);
    let tree = scene.tree();
    assert!(tree.nodes.iter().any(|n| n.visible && n.name == under), "{shown}: B returns to {under}");
    assert!(!tree.nodes.iter().any(|n| n.visible && n.name == "quickMenuDrawerBg"), "{shown}: the drawer closed");
}

fn startable_board() -> Value {
    json!([
        { "console": "PlayStation", "name": "PlayStation", "engine": "Diamond", "firmware": "✓ Firmware found.", "system": "psx", "libretro": false },
        { "console": "PlayStation 2", "name": "PlayStation 2", "engine": "Sapphire", "firmware": "", "system": "ps2", "libretro": false }
    ])
}

/// Runs all 4 Eclipse Cards boards (#5, #44, #45, #46) and undrawn states on the active backend.
pub fn cards(backend: &str) {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    std::env::set_var("TZ", "UTC");
    let mut roms: Vec<(&str, String)> = vec![("SNES", "Aurora Drift.sfc".into())];
    for t in PSX_TITLES {
        roms.push(("psx", format!("{t}.iso")));
    }
    let rom_refs: Vec<(&str, &str)> = roms.iter().map(|(c, f)| (*c, f.as_str())).collect();
    let world = sandbox(&format!("qt-app-eclipse-cards-{backend}"), &rom_refs);
    let psx_dir = world.root.join("Roms/psx");
    let first_psx = psx_dir.join(format!("{}.iso", PSX_TITLES[0]));
    for n in 13..=212 {
        std::fs::hard_link(&first_psx, psx_dir.join(format!("Title {n:03}.iso"))).unwrap();
    }
    let cores = world.dir("Cores");
    crate::common::approved_console_core(&cores);
    let platform = Platform::load(library()).unwrap();
    let games = records(&platform);
    let snes_path = world.root.join("Roms/SNES/Aurora Drift.sfc").to_string_lossy().into_owned();
    let psx_path = |t: &str| world.root.join("Roms/psx").join(format!("{t}.iso")).to_string_lossy().into_owned();
    games.change(&json!({ "op": "started", "path": snes_path, "at": words::utc(words::now() - 3600) })).unwrap();
    games.change(&json!({ "op": "started", "path": psx_path("Brass Lantern"), "at": words::utc(words::now() - 7200) })).unwrap();
    games.change(&json!({ "op": "toggle_favourite", "path": psx_path("Amber Coast") })).unwrap();
    for (name, members) in [
        ("Couch nights", vec!["Amber Coast", "Brass Lantern"]),
        ("Finished", vec!["Cinder Mile"]),
        ("Rainy day", vec!["Dune Signal"]),
    ] {
        let id = games.change(&json!({ "op": "create_collection", "name": name, "at": "2026-11-13T10:00:00Z" })).unwrap();
        for m in members {
            games.change(&json!({ "op": "add_to_collection", "id": id, "path": psx_path(m) })).unwrap();
        }
    }
    drop(games);

    let mut harness = Harness::new();
    let media = world.dir("EsdeMedia");
    let mut pictures = vec![(media.join("snes/covers/Aurora Drift.png"), (560, 315), 0, String::new())];
    for (i, t) in PSX_TITLES.iter().enumerate() {
        pictures.push((media.join("psx/covers").join(format!("{t}.png")), (400, 400), i + 1, String::new()));
    }
    draw_covers(&mut harness, &world.root, &pictures, |_| {});
    let mut settings = platform.model_load(MODEL_APP_SETTINGS, None, "appsettings.json").unwrap().unwrap();
    settings["EsdeMediaDirectory"] = json!(media.to_str().unwrap());
    settings["OpenEmuFallback"] = json!(false);
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();

    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("library", "cores", cores.to_str().unwrap()));
    assert!(scene.set_property("program", "coverStores", media.to_str().unwrap()));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    assert!(scene.set_property("program", "theme", &std::fs::canonicalize(ECLIPSE).unwrap().display().to_string()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    assert_eq!(scene.property("theme", "failed"), "false", "{}", scene.property("theme", "warnings"));
    assert!(scene.set_property("clock", "now", &(midnight() + 21 * 3600 + 41 * 60).to_string()));
    let family = emusen_kit_qt::kinds::family_of(emusen_kit_core::glyph::PadFamily::Xbox).repr;
    assert!(scene.set_property("theme", "family", &family.to_string()));
    assert!(scene.set_property("theme", "battery", "82"));
    assert!(scene.set_property("homeCardCanvas", "battery", "82"));
    assert!(scene.set_property("listCardCanvas", "battery", "82"));
    scene.wait(400);

    // Undrawn state: opening Home Card with no suspended game omits Continue and clears Quit hint.
    scene.pad(UiButton::Menu);
    wait_for(&mut scene, "screens", "shown", "HomeCard", 3000);
    scene.wait(350);
    assert_eq!(scene.property("homeCardModel", "menu"), "true");
    assert_eq!(scene.property("homeCardModel", "hasContinue"), "false");
    let idle_rows = card_rows(&mut scene);
    assert_eq!(idle_rows.last().unwrap(), &("Quit EmuSen".to_owned(), String::new()), "idle Quit hint empty: {idle_rows:?}");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);
    scene.wait(300);

    // Eclipse 2.0 Quick Menu (HomeCard) with suspended game, Continue card, and Start Console row.
    let home_facts = json!({
        "suspended": "Aurora Drift",
        "suspendedConsole": "Super Nintendo",
        "suspendedPicture": "",
        "paused": "Super Nintendo · Paused just now",
        "totalGames": 1284,
        "inHand": "Aurora Drift",
        "inHandConsole": "Super Nintendo",
        "inHandCover": "",
        "inHandFavourite": true,
        "search": true,
        "startable": startable_board(),
        "gameMode": false,
        "tools": {},
        "unread": ""
    });
    assert!(scene.set_property("homeCardModel", "facts", &home_facts.to_string()));
    scene.pad(UiButton::Menu);
    wait_for(&mut scene, "screens", "shown", "HomeCard", 3000);
    scene.wait(400);
    assert_left_drawer(&mut scene, "HomeCard");
    assert_eq!(scene.property("homeCardModel", "hasContinue"), "true");
    assert_eq!(
        card_rows(&mut scene),
        vec![
            ("Continue".into(), "Aurora Drift".into()),
            ("Game page".into(), "Aurora Drift".into()),
            ("Search".into(), "1,284 games".into()),
            ("Library".into(), "".into()),
            ("Start Console".into(), "2 Systems".into()),
            ("Tools".into(), "Cores, Scraper, Packages".into()),
            ("Settings & Tools".into(), "".into()),
            ("Power".into(), "Sleep, restart, shut down".into()),
            ("Quit EmuSen".into(), "The game closes first".into()),
        ]
    );
    assert_eq!(read(&scene.tree(), "cardTitle", "text"), "EmuSen Quick Menu");
    assert_eq!(read(&scene.tree(), "continueTitle", "text"), "Aurora Drift");
    assert_eq!(read(&scene.tree(), "continueSubtitle", "text"), "Suspended · Super Nintendo");
    picture(&mut scene, &format!("card-home-1920x1200-{backend}.png"));

    // Focusing a nav row switches Continue card to dark surface and highlights the nav row.
    scene.pad(UiButton::Down);
    scene.wait(200);
    let tree = scene.tree();
    assert_eq!(painted(&tree, "rowBg.0"), Colour::parse("#FF0F1119"), "unfocused Continue card dark fill");
    assert_eq!(painted(&tree, "rowBg.1"), Colour::parse("#FFF6E7D8"), "focused nav row cream fill");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);
    scene.wait(300);

    // Start Console subpage opened from HomeCard renders inside the left drawer with firmware status.
    assert!(scene.set_property("homeCardModel", "start", home_card::START_CONSOLE));
    scene.pad(UiButton::Menu);
    wait_for(&mut scene, "screens", "shown", "HomeCard", 3000);
    scene.wait(400);
    assert_left_drawer(&mut scene, "Start Console");
    assert_eq!(scene.property("homeCardModel", "page"), home_card::START_CONSOLE);
    assert_eq!(
        card_rows(&mut scene),
        vec![("PlayStation".into(), "Diamond".into()), ("PlayStation 2".into(), "Sapphire".into())]
    );
    assert_eq!(read(&scene.tree(), "cardTitle", "text"), "Start Console");
    assert_eq!(read(&scene.tree(), "paneStatus", "text"), "✓ Firmware found.");
    picture(&mut scene, &format!("card-start-console-1920x1200-{backend}.png"));

    // Missing firmware on Start Console paints Eclipse rose #F3C9D2.
    let mut missing_fw = home_facts.clone();
    missing_fw["startable"] = json!([
        { "console": "PlayStation", "name": "PlayStation", "engine": "Diamond", "firmware": "✗ Not found: add it in Settings → Firmware", "system": "psx", "libretro": false }
    ]);
    assert!(scene.set_property("homeCardModel", "facts", &missing_fw.to_string()));
    scene.wait(150);
    assert_eq!(painted(&scene.tree(), "paneStatus"), Colour::parse("#FFF0B4C4"), "missing firmware paints rose");
    assert!(scene.set_property("homeCardModel", "start", ""));
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);
    scene.wait(300);

    // Start on Settings opens the quick menu over Settings, which B returns to.
    let home_id = theme_object(&mut scene, "homeScreen");
    assert!(emusen_theme_qt::host::actions(object(home_id)).expect("Actions").open_section(&QString::from("settings")));
    wait_for(&mut scene, "screens", "shown", "Settings", 3000);
    scene.wait(300);
    scene.pad(UiButton::Menu);
    quick_menu_over(&mut scene, "Settings", "settingsScreen", None);
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);
    scene.wait(300);

    // Navigate Home -> Consoles -> PlayStation games view for Library Options (ListCard) and Filter.
    let home_id = theme_object(&mut scene, "homeScreen");
    assert!(emusen_theme_qt::host::actions(object(home_id)).expect("Actions").open_section(&QString::from("consoles")));
    wait_for(&mut scene, "screens", "shown", "Consoles", 3000);
    scene.wait(300);
    // The quick menu over Consoles, by Start and by the controller pill.
    scene.pad(UiButton::Menu);
    quick_menu_over(&mut scene, "Consoles", "consolesScreen", Some("v2-quickmenu-over-consoles-1920x1200.png"));
    let cons_id = theme_object(&mut scene, "consolesScreen");
    assert!(emusen_theme_qt::host::actions(object(cons_id)).expect("Actions").open_home_card(), "the controller pill opens the quick menu");
    quick_menu_over(&mut scene, "Consoles", "consolesScreen", None);
    let cons_id = theme_object(&mut scene, "consolesScreen");
    assert!(emusen_theme_qt::host::actions(object(cons_id)).expect("Actions").open_console(&QString::from("psx")));
    wait_for(&mut scene, "screens", "shown", "Grid", 3000);
    wait_for(&mut scene, "gamesGrid", "count", "212", 5000);
    scene.wait(300);
    scene.pad(UiButton::Menu);
    quick_menu_over(&mut scene, "Grid", "gridScreen", Some("v2-quickmenu-over-games-1920x1200.png"));
    assert_eq!(scene.property("screens", "key"), "psx", "the games shown stay PlayStation's");

    // Inject startable into listCardModel facts while keeping every live GameModel list field intact.
    let mut lf: Value = serde_json::from_str(&scene.property("gridGames", "listFacts")).expect("live listFacts");
    lf["startable"] = startable_board();
    assert!(scene.set_property("listCardModel", "facts", &lf.to_string()));
    scene.pad(UiButton::Options);
    wait_for(&mut scene, "screens", "shown", "List", 3000);
    scene.wait(400);
    assert_modal_card(&mut scene, "ListCard");
    scene.pad(UiButton::Down);
    scene.wait(200);
    assert_eq!(
        card_rows(&mut scene),
        vec![
            ("Search".into(), "".into()),
            ("Sort".into(), "Name".into()),
            ("Filter".into(), "".into()),
            ("Jump to".into(), "A".into()),
            ("Random game".into(), "".into()),
            ("Start Console".into(), "".into()),
            ("Collections".into(), "".into()),
        ]
    );
    assert_eq!(read(&scene.tree(), "cardBreadcrumb", "text").to_uppercase(), "LIBRARY OPTIONS");
    assert_eq!(read(&scene.tree(), "cardTitle", "text"), "PlayStation · 212 games");
    picture(&mut scene, &format!("card-list-1920x1200-{backend}.png"));

    // List Card Filter subpage keeps LIBRARY OPTIONS breadcrumb inside centered modal.
    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    scene.wait(300);
    assert_modal_card(&mut scene, "ListCard Filter");
    assert_eq!(scene.property("listCardModel", "page"), "filter");
    scene.pad(UiButton::Down);
    scene.wait(200);
    assert_eq!(
        card_rows(&mut scene),
        vec![
            ("Every game".into(), "".into()),
            ("Favourites".into(), "".into()),
            ("Not played".into(), "".into()),
            ("Packaged".into(), "".into()),
            ("Soft-Patched".into(), "".into()),
            ("Multi-Disc".into(), "".into()),
            ("Missing Media".into(), "".into()),
            ("Couch nights".into(), "".into()),
            ("Finished".into(), "".into()),
            ("Rainy day".into(), "".into()),
        ]
    );
    assert_eq!(read(&scene.tree(), "cardBreadcrumb", "text").to_uppercase(), "LIBRARY OPTIONS");
    assert_eq!(read(&scene.tree(), "cardTitle", "text"), "Filter");
    picture(&mut scene, &format!("card-filter-1920x1200-{backend}.png"));

    // Verify B returns from Filter to List Card, and Start Console is also reachable from List Card.
    scene.pad(UiButton::Back);
    scene.wait(200);
    assert_eq!(scene.property("listCardModel", "page"), "list");
    for _ in 0..3 {
        scene.pad(UiButton::Down);
    }
    scene.pad(UiButton::Accept);
    scene.wait(250);
    assert_eq!(scene.property("listCardModel", "page"), home_card::START_CONSOLE);

    scene.assert_quiet();
}
