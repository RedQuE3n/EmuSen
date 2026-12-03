//! Eclipse 2.0 games view in the running program (EmuSen_Qt.md §3.4.10), driven by an SDL pad inside this process over a library of 120 games.

use crate::common::{draw_covers, sandbox, wait_for};
use crate::eclipse_pad::{focused, press};
use emusen_client_fixture::library;
use emusen_kit_core::canvas::DESIGN_HEIGHT;
use emusen_kit_core::input::PadControl;
use emusen_platform_client::galaxia::consts::{FILE_GAMES, MODEL_APP_SETTINGS, SAVE_RESUME_STATE, SAVE_STATE};
use emusen_platform_client::library::Library;
use emusen_platform_client::{Lent, Platform};
use emusen_qt::MAIN_URL;
use emusen_qt_models::themes;
use emusen_qt_test::harness::SIZES;
use emusen_qt_test::tree::Tree;
use emusen_qt_test::virtual_pad::{Sdl, VirtualPad};
use emusen_qt_test::Scene;
use serde_json::json;

/// The covers drawn, each a shape of its own: tall, wide and square, at sizes that are constants of this test.
const COVERS: [(&str, (u32, u32)); 3] = [("Aurora Drift", (300, 420)), ("Amber Relay", (420, 300)), ("Basalt Kings", (360, 360))];
/// The first by name, played, so the column shows its last play as the board does; with every fact the board draws.
const PLAYED: &str = "Amber Relay";
/// The second by name, with no fact at all.
const BARE: &str = "Aurora Drift";
/// Its facts, as edits in games.db, which the scraper's metadata reads first: the board's words for a game invented for the tests.
const DESCRIPTION: &str = "Amber Relay is a game invented for EmuSen's tests. It has no story and no pictures of its own; every image shown for it is a flat colour with its name written on it.";
/// The library's size, the most this fixture shelves, and how many of its games are favourites.
const GAMES: usize = 120;
const FAVOURITES: usize = 30;
/// The collection of one game, the fewest a list holds.
const COLLECTION: &str = "One";
/// A second console's one game, so LB and RB step between two systems' glows.
const OTHER: (&str, &str) = ("GB", "Zephyr Pulse.gb");
/// Super Nintendo's key.
const SNES: &str = "snes";
/// Super Nintendo's core, Venus, and its planet's colour, which Game Selection's sky glows in (PlanetInk, eclipse-kit PLANETS.venus).
const VENUS_GLOW: &str = "#e8b34b";

/// The games' titles: the covers' three, then names under every letter but A, a long one among them that wraps on its tile.
fn titles() -> Vec<String> {
    const WORDS: [&str; 12] = ["Brass", "Cinder", "Dune", "Ember", "Fathom", "Granite", "Harbor", "Indigo", "Juniper", "Kestrel", "Lumen", "Marble"];
    let mut out: Vec<String> = COVERS.iter().map(|(t, _)| t.to_string()).collect();
    out.push("Nettle and Thorn of the Long Midsummer Lantern".into());
    let mut n = 0;
    while out.len() < GAMES {
        out.push(format!("{} Run {:03}", WORDS[n % WORDS.len()], n));
        n += 1;
    }
    out
}

/// games.db where Galaxia names it, as the program opens it.
fn records() -> Library {
    let platform = Platform::load(library()).unwrap();
    let sqlite = Lent::open("libsqlite3.so.0").unwrap();
    Library::open(&platform, &platform.file(FILE_GAMES).unwrap(), &sqlite).unwrap()
}

/// The visible item of the tree by name; of a Line (parts/Line.qml), whose words carry its name too, the words.
fn shown<'a>(tree: &'a Tree, name: &str) -> Option<&'a emusen_qt_test::tree::Node> {
    let named = || tree.nodes.iter().filter(|n| n.name == name && n.visible);
    named().find(|n| n.text.is_some()).or_else(|| named().next())
}

fn words(scene: &mut Scene<'_>, name: &str) -> String {
    let tree = scene.tree();
    shown(&tree, name).and_then(|n| n.text.clone()).unwrap_or_default()
}

/// Waits until the shown element of a name says `want`, as a delegate's words are found by the tree alone.
fn says(scene: &mut Scene<'_>, name: &str, want: &str) {
    for _ in 0..100 {
        if words(scene, name) == want {
            return;
        }
        scene.wait(50);
    }
    assert_eq!(words(scene, name), want, "{name} after 5 s");
}

fn middle(scene: &mut Scene<'_>, name: &str) -> (f64, f64) {
    let tree = scene.tree();
    let n = shown(&tree, name).unwrap_or_else(|| panic!("{name} shown"));
    (n.x + n.w / 2.0, n.y + n.h / 2.0)
}

/// A property of the shown element of a name, where a hidden one shares it.
fn read_shown(tree: &Tree, name: &str, property: &str) -> String {
    let Some(n) = shown(tree, name) else { return String::new() };
    emusen_qt_test::ffi::ffi::harness_property(crate::eclipse_board::object(n.id.parse().unwrap()), &cxx_qt_lib::QString::from(name), &cxx_qt_lib::QString::from(property)).to_string()
}

/// Eclipse 2.0 Design B held at every gate size: sidebar without global tabs, bottom-anchored cover hero, video and telemetry monolith, and rail fit.
fn board_held(scene: &mut Scene<'_>) {
    let mut differences = Vec::new();
    for (width, height) in SIZES {
        crate::eclipse_board::resize_settle(scene, width, height);
        let tree = scene.tree();
        let at = format!("{width}x{height}");
        let unit: f64 = crate::eclipse_board::read(&tree, "gridCanvas", "unit").parse().expect("the canvas's unit");
        let px = DESIGN_HEIGHT / 1200.0 * unit;
        let scale = crate::eclipse_board::read(&tree, "gamesBackdrop", "pixelScale").parse::<f64>().unwrap_or(f64::NAN);
        if (scale - unit).abs() > 1e-9 {
            differences.push(format!("{at}: gamesBackdrop pixelScale {scale} != unit {unit}"));
        }
        for gone in [
            "gamesDisc", "nav", "wordmark", "gamesConsoleRibbon", "gamesViewToggle",
            "gamesActions", "gamesStart", "gamesPage", "gamesMenuBtn",
        ] {
            if shown(&tree, gone).is_some() {
                differences.push(format!("{at}: Game Selection must not draw {gone}"));
            }
        }
        for name in [
            "gamesStatus", "battery", "clock", "search", "gamesSidebar", "gamesCrumb", "gamesConsoleStepper", "gamesHeading",
            "gamesFilterCycle", "gamesSort", "gamesCounter", "gamesRail", "gamesGrid", "gamesCoverMonolith", "gamesCoverArt",
            "gamesConsole", "gamesTitle", "gamesFavBtn", "gamesAside", "gamesMediaSource", "gamesPreviewStage", "gamesFacts",
            "gamesFooter", "gamesHelp", "help", "help-PlayResume", "help-Back", "help-GamePage", "help-Favourite", "help-Places",
            "gamesSummaryPill", "gamesFootSummary",
        ] {
            if shown(&tree, name).is_none() {
                differences.push(format!("{at}: {name} not shown"));
            }
        }
        if let (Some(help_pill), Some(summary)) = (shown(&tree, "gamesHelp"), shown(&tree, "gamesSummaryPill")) {
            if help_pill.x + help_pill.w + 16.0 * px > summary.x {
                differences.push(format!(
                    "{at}: gamesHelp right edge {:.1} overlaps gamesSummaryPill at {:.1}",
                    help_pill.x + help_pill.w,
                    summary.x
                ));
            }
        }
        if let (Some(card), Some(aside), Some(sidebar)) = (shown(&tree, "gamesCoverMonolith"), shown(&tree, "gamesAside"), shown(&tree, "gamesSidebar")) {
            if ((card.y + card.h) - (aside.y + aside.h)).abs() > 1.0 {
                differences.push(format!("{at}: gamesCoverMonolith bottom {:.1} not flush with gamesAside bottom {:.1}", card.y + card.h, aside.y + aside.h));
            }
            if card.x + card.w > aside.x || card.x < sidebar.x + sidebar.w {
                differences.push(format!("{at}: gamesCoverMonolith {:?} not between the sidebar's edge {:.1} and the monolith {:.1}", (card.x, card.w), sidebar.x + sidebar.w, aside.x));
            }
            if aside.x + aside.w > f64::from(width) {
                differences.push(format!("{at}: gamesAside runs past the window's right edge"));
            }
        }
        if let Some(stage) = shown(&tree, "gamesPreviewStage") {
            if (stage.w / stage.h - 16.0 / 9.0).abs() > 0.02 {
                differences.push(format!("{at}: gamesPreviewStage {:.1}x{:.1} is not 16:9", stage.w, stage.h));
            }
        }
        if let Some(rail) = shown(&tree, "gamesRail") {
            let last = tree.nodes.iter().filter(|n| n.visible && n.name.starts_with("gamesRailLetter.")).map(|n| n.y + n.h).fold(0.0, f64::max);
            if last > rail.y + rail.h {
                differences.push(format!("{at}: the rail's last letter at {last:.1} runs past the rail's foot {:.1}", rail.y + rail.h));
            }
        }
    }
    assert!(differences.is_empty(), "Eclipse's games view against its board:\n{}", differences.join("\n"));
}

/// The cover hero at each fixture cover's own natural shape, never cropped or stretched, anchored flush with the monolith's bottom beside it.
fn covers_held(scene: &mut Scene<'_>) {
    crate::eclipse_board::resize_settle(scene, 1920, 1200);
    let mut sorted: Vec<(&str, (u32, u32))> = COVERS.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    let mut heights = Vec::new();
    for (i, (title, (w, h))) in sorted.iter().enumerate() {
        let tree = scene.tree();
        assert!(scene.focus_item(&tree, tree.find_named(&format!("gamesTile.{i}")).expect("the cover's tile")));
        wait_for(scene, "gamesTitle", "text", title, 2000);
        let want = f64::from(*w) / f64::from(*h);
        let mut last = String::new();
        let mut held = false;
        for _ in 0..40 {
            scene.wait(50);
            let tree = scene.tree();
            let (Some(art), Some(card), Some(aside)) = (shown(&tree, "gamesCoverArt"), shown(&tree, "gamesCoverMonolith"), shown(&tree, "gamesAside")) else { continue };
            let ratio = art.w / art.h;
            last = format!("{title}: art {:.1}x{:.1} ({ratio:.3}, want {want:.3}), card {:.1}x{:.1} at {:.1}, aside foot {:.1}", art.w, art.h, card.w, card.h, card.y, aside.y + aside.h);
            if (ratio - want).abs() / want < 0.02 && card.h > art.h && art.w <= card.w + 0.5 && ((card.y + card.h) - (aside.y + aside.h)).abs() <= 1.0 {
                heights.push(art.h);
                held = true;
                break;
            }
        }
        assert!(held, "the cover hero at its own shape: {last}");
    }
    // Amber Relay is wide, Aurora Drift tall, Basalt Kings square: the tall the tallest, the wide the shortest.
    assert!(heights[1] > heights[2] && heights[2] > heights[0], "cover heights tall > square > wide: {heights:?}");
    let tree = scene.tree();
    assert!(scene.focus_item(&tree, tree.find_named("gamesTile.0").unwrap()));
    wait_for(scene, "gamesTitle", "text", PLAYED, 2000);
}

/// The pictures for the tester, when a folder is named.
fn pictures(scene: &mut Scene<'_>, backend: &str, game: &str) {
    let Some(folder) = std::env::var_os("EMUSEN_ECLIPSE_PICTURES") else { return };
    std::fs::create_dir_all(&folder).unwrap();
    for (width, height) in [(1920, 1200), (1280, 800)] {
        scene.resize(width, height);
        scene.wait(500);
        let path = std::path::Path::new(&folder).join(format!("games-{game}-{width}x{height}-{backend}.png"));
        assert!(scene.grab(&path.display().to_string()), "{} is grabbed", path.display());
    }
}

/// The game with no facts focused: optional genre/players/description stay hidden while console tag, telemetry and Play prompt stay shown.
fn bare_flows(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad) {
    press(scene, sdl, pad, PadControl::Down);
    wait_for(scene, "gamesTitle", "text", BARE, 2000);
    let mut tree = scene.tree();
    for _ in 0..100 {
        if shown(&tree, "genreChip").is_none() && shown(&tree, "playersChip").is_none() && shown(&tree, "description").is_none() {
            break;
        }
        scene.wait(50);
        tree = scene.tree();
    }
    for name in ["genreChip", "playersChip", "description"] {
        assert!(shown(&tree, name).is_none(), "{name} is drawn for a game with none of it");
    }
    assert_eq!(read_shown(&tree, "gamesConsole", "tagText"), "Super Nintendo");
    assert_eq!(words(scene, "gamesFactValue.2"), "0");
    assert_eq!(words(scene, "helpWords-PlayResume"), "Play");
    assert!(shown(&tree, "help-PlayResume").is_some(), "Play prompt remains shown on bare game");
}

/// The focused tile's index.
fn at_tile(scene: &mut Scene<'_>) -> Option<usize> {
    focused(scene).strip_prefix("gamesTile.").and_then(|n| n.parse().ok())
}

/// Tile `i` drawn whole inside the grid's view, above the help line, with its title visible inside the tile.
fn whole(tree: &Tree, i: usize) -> Result<(), String> {
    let tile = shown(tree, &format!("gamesTile.{i}")).ok_or(format!("gamesTile.{i} not drawn"))?;
    let view = shown(tree, "gamesGrid").ok_or("no grid")?;
    let help = shown(tree, "help").ok_or("no help line")?;
    let inside = tile.x >= view.x - 1e-6 && tile.y >= view.y - 1e-6 && tile.x + tile.w <= view.x + view.w + 1e-6 && tile.y + tile.h <= view.y + view.h + 1e-6;
    if !inside || tile.y + tile.h > help.y {
        return Err(format!("gamesTile.{i} at {:?} outside the view {:?} or under the help line at {}", (tile.x, tile.y, tile.w, tile.h), (view.x, view.y, view.w, view.h), help.y));
    }
    let title = format!("tileTitle.{i}");
    let Some(t) = shown(tree, &title) else {
        return Err(format!("{title} not drawn"));
    };
    if t.y + t.h > tile.y + tile.h + 1.0 {
        return Err(format!("{title} overflows tile bottom"));
    }
    Ok(())
}

// Checks wheel scroll + pointer hover over one row of tiles inside `gamesGrid`.
fn hover_row(scene: &mut Scene<'_>, size: &str, count: usize, start: usize, end: usize) {
    for i in start..end {
        let (cx, cy) = middle(scene, &format!("gamesTile.{i}"));
        scene.hover(cx, cy);
        let mut waited = 0;
        while at_tile(scene) != Some(i) && waited < 250 {
            scene.wait(8);
            waited += 8;
        }
        assert_eq!(at_tile(scene), Some(i), "{size}: the pointer on game {i} of {count}");
        if let Err(why) = whole(&scene.tree(), i) {
            panic!("{size}: by the wheel, {why}");
        }
    }
}

// Resizes, scrolls back to the first row, focuses tile 0, and walks `rows` rows across `columns` via the pad.
fn reset_and_walk_rows(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, width: i32, height: i32, count: usize, max_rows: Option<usize>) -> (String, usize, usize) {
    crate::eclipse_board::resize_settle(scene, width, height);
    let size = format!("{width}x{height}");
    let (x, y) = middle(scene, "gamesGrid");
    scene.wheel(x, y, 200);
    scene.wait(150);
    let tree = scene.tree();
    assert!(scene.focus_item(&tree, tree.find_named("gamesTile.0").expect("the first tile")));
    scene.wait(50);
    let columns: usize = crate::eclipse_board::read(&scene.tree(), "grid", "columns").parse().expect("the grid's columns");
    let total_rows = count.div_ceil(columns);
    let walk = max_rows.map_or(total_rows, |m| total_rows.min(m));
    for row in 0..walk {
        let row_start = row * columns;
        let row_end = ((row + 1) * columns).min(count);
        for i in row_start..row_end {
            assert_eq!(at_tile(scene), Some(i), "{size}: the pad's walk over {count}");
            if let Err(why) = whole(&scene.tree(), i) {
                panic!("{size}: {why}");
            }
            if i + 1 < row_end {
                press(scene, sdl, pad, PadControl::Right);
            }
        }
        if row + 1 < walk {
            for _ in 0..(row_end - row_start - 1) {
                press(scene, sdl, pad, PadControl::Left);
            }
            press(scene, sdl, pad, PadControl::Down);
        }
    }
    (size, columns, total_rows)
}

// Reaches every game at `1920x1200` via pad row-by-row navigation and wheel + pointer across all rows.
fn reached_all_1920(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, count: usize) {
    let (size, columns, total_rows) = reset_and_walk_rows(scene, sdl, pad, 1920, 1200, count, None);
    let (x, y) = middle(scene, "gamesGrid");
    scene.wheel(x, y, 200);
    scene.wait(250);
    assert!(whole(&scene.tree(), 0).is_ok(), "{size}: the wheel back to the first row");
    for row in 0..total_rows {
        if row > 0 {
            scene.wheel(x, y, -1);
            scene.wait(80);
        }
        scene.hover(1.0, 1.0);
        scene.wait(16);
        hover_row(scene, &size, count, row * columns, ((row + 1) * columns).min(count));
    }
}

// Reaches first two rows and last row via pad and wheel + pointer at each non-1920x1200 gate size.
fn reached_boundary_other(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, count: usize) {
    for &(width, height) in SIZES.iter().filter(|&&(w, h)| (w, h) != (1920, 1200)) {
        let (size, columns, total_rows) = reset_and_walk_rows(scene, sdl, pad, width, height, count, Some(2));
        if count > 2 * columns {
            for _ in 0..columns - 1 {
                press(scene, sdl, pad, PadControl::Left);
            }
            assert_eq!(at_tile(scene), Some(columns), "{size}: aligned on column 0 of row 1");
            let last_row = (count - 1) / columns;
            for _ in 1..last_row {
                press(scene, sdl, pad, PadControl::Down);
            }
            for i in last_row * columns..count {
                assert_eq!(at_tile(scene), Some(i), "{size}: the pad's last-row walk over {count}");
                if let Err(why) = whole(&scene.tree(), i) {
                    panic!("{size}: {why}");
                }
                if i + 1 < count {
                    press(scene, sdl, pad, PadControl::Right);
                }
            }
        }
        let (x, y) = middle(scene, "gamesGrid");
        scene.wheel(x, y, 200);
        scene.wait(150);
        assert!(whole(&scene.tree(), 0).is_ok(), "{size}: the wheel back to the first row");
        scene.hover(1.0, 1.0);
        scene.wait(16);
        hover_row(scene, &size, count, 0, columns.min(count));
        if total_rows > 1 {
            scene.wheel(x, y, -1);
            scene.wait(80);
            scene.hover(1.0, 1.0);
            scene.wait(16);
            hover_row(scene, &size, count, columns, (2 * columns).min(count));
        }
        if total_rows > 2 {
            scene.wheel(x, y, -200);
            scene.wait(150);
            scene.hover(1.0, 1.0);
            scene.wait(16);
            hover_row(scene, &size, count, (total_rows - 1) * columns, count);
        }
    }
}

/// A list narrowed as a theme narrows it, through the Actions the program gives every theme.
fn set_filter(scene: &mut Scene<'_>, key: &str, count: usize) {
    let tree = scene.tree();
    let screen: u64 = tree.nodes[tree.find_named("gridScreen").expect("Eclipse's games view") as usize].id.parse().unwrap();
    let actions = emusen_theme_qt::host::actions(crate::eclipse_board::object(screen)).expect("the theme's Actions");
    assert!(actions.set_filter(&cxx_qt_lib::QString::from(key)), "{key} taken");
    wait_for(scene, "gamesGrid", "count", &count.to_string(), 3000);
    scene.wait(200);
}

// Sets up the 120-game Eclipse library fixture, navigates to the Eclipse games grid, and passes scene + pad.
fn with_games_view(world_name: &str, f: impl FnOnce(&mut Scene<'_>, &Sdl, &VirtualPad)) {
    let titles = titles();
    let files: Vec<String> = titles.iter().map(|t| format!("{t}.sfc")).collect();
    let mut shelved: Vec<(&str, &str)> = files.iter().map(|f| ("SNES", f.as_str())).collect();
    shelved.push(OTHER);
    let world = sandbox(world_name, &shelved);
    let path = |title: &str| world.root.join("Roms/SNES").join(format!("{title}.sfc")).to_str().unwrap().to_owned();
    let games = records();
    games.change(&json!({ "op": "started", "path": path(PLAYED), "at": "2026-11-13T10:00:00Z" })).unwrap();
    let changes = json!({ "releasedate": "1994-03-18", "genre": "Action", "players": "1-2", "description": DESCRIPTION });
    games.change(&json!({ "op": "save_edits", "path": path(PLAYED), "changes": changes, "at": "2026-11-13T10:00:00Z" })).unwrap();
    // 3 h 20 min played, the board's.
    games.change(&json!({ "op": "played", "path": path(PLAYED), "seconds": 12_000.0, "max_hours": 24 })).unwrap();
    for title in titles.iter().take(FAVOURITES) {
        games.change(&json!({ "op": "toggle_favourite", "path": path(title) })).unwrap();
    }
    let id = games.change(&json!({ "op": "create_collection", "name": COLLECTION, "at": "2026-11-13T10:00:00Z" })).unwrap();
    games.change(&json!({ "op": "add_to_collection", "id": id, "path": path(&titles[5]) })).unwrap();
    drop(games);
    let platform = Platform::load(library()).unwrap();
    let media = world.dir("Media");
    // Three states, the board's: two slots and the automatic one.
    for (kind, slot) in [(SAVE_STATE, 1), (SAVE_STATE, 2), (SAVE_RESUME_STATE, 0)] {
        let file = platform.save_path(kind, &path(PLAYED), None, slot).unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"state").unwrap();
    }
    // Machine battery at the board's 82%, discharging, in the world's synthetic power_supply tree.
    let power = world.power_supply().join("BAT0");
    std::fs::create_dir_all(&power).unwrap();
    for (key, value) in [("type", "Battery"), ("capacity", "82"), ("status", "Discharging")] {
        std::fs::write(power.join(key), format!("{value}\n")).unwrap();
    }

    let sdl = Sdl::open();
    let pad = sdl.attach("EmuSen Test Xbox Pad", 0x045e, 0x028e);
    let mut harness = emusen_qt_test::Harness::new();
    let covers: Vec<_> = COVERS.iter().enumerate().map(|(i, (t, size))| (media.join("snes/covers").join(format!("{t}.png")), *size, i, t.to_string())).collect();
    draw_covers(&mut harness, &world.root, &covers, |_| {});
    let mut settings = platform.model_load(MODEL_APP_SETTINGS, None, "appsettings.json").unwrap().unwrap();
    settings["EsdeMediaDirectory"] = json!(media.to_str().unwrap());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();

    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "onlyPads", &pad.id.to_string()));
    assert!(scene.set_property("program", "coverStores", media.to_str().unwrap()));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);
    scene.run_pad_clock();
    wait_for(&mut scene, "screens", "shown", "Home", 3000);
    for _ in 0..40 {
        if !focused(&mut scene).is_empty() {
            break;
        }
        scene.wait(50);
    }
    for _ in 0..12 {
        let now = focused(&mut scene);
        if now == "place.0" {
            break;
        }
        press(&mut scene, &sdl, &pad, if now.starts_with("place.") { PadControl::Left } else { PadControl::Down });
    }
    press(&mut scene, &sdl, &pad, PadControl::South);
    wait_for(&mut scene, "screens", "shown", "Consoles", 2000);
    let places: usize = scene.property("library", "places").parse().unwrap();
    // Super Nintendo on Choose a console, after Game Boy where Game Boy shelves first.
    for tile in places..places + 2 {
        let tree = scene.tree();
        assert!(scene.focus_item(&tree, tree.find_named(&format!("tile.{tile}")).expect("a console on Choose a console")));
        press(&mut scene, &sdl, &pad, PadControl::South);
        wait_for(&mut scene, "screens", "shown", "Grid", 2000);
        if scene.property("screens", "key") == SNES {
            break;
        }
        press(&mut scene, &sdl, &pad, PadControl::East);
        wait_for(&mut scene, "screens", "shown", "Consoles", 2000);
    }
    assert_eq!(scene.property("screens", "key"), SNES, "Super Nintendo's games are open");
    assert!(scene.set_property("program", "theme", &themes::built_in_folder("eclipse")));
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    let warnings = scene.property("host.theme", "warnings");
    assert!(warnings.is_empty() && scene.property("host.theme", "failed") == "false", "Eclipse's screens load clean: {warnings}");
    wait_for(&mut scene, "gamesGrid", "count", &GAMES.to_string(), 5000);
    for _ in 0..40 {
        if focused(&mut scene) == "gamesTile.0" {
            break;
        }
        scene.wait(50);
    }
    assert_eq!(focused(&mut scene), "gamesTile.0", "the first game by name has the focus");
    wait_for(&mut scene, "gamesTitle", "text", PLAYED, 2000);
    says(&mut scene, "gamesFactValue.2", "3");
    says(&mut scene, "battery", "82%");
    f(&mut scene, &sdl, &pad);
}

fn collection_filter_key(scene: &mut Scene<'_>) -> String {
    let tree = scene.tree();
    for n in tree.nodes.iter().filter(|n| n.name.starts_with("gamesFilterItem.")) {
        let id: u64 = n.id.parse().unwrap();
        let key = emusen_qt_test::ffi::ffi::harness_property(crate::eclipse_board::object(id), &cxx_qt_lib::QString::from(n.name.as_str()), &cxx_qt_lib::QString::from("key")).to_string();
        if key.starts_with("collection:") {
            return key;
        }
    }
    panic!("the collection's filter item is in Browse.filters");
}

pub fn board_and_facts(backend: &str) {
    with_games_view("qt-app-eclipse-games-facts", |scene, sdl, pad| {
        scene.wait(200);
        board_held(scene);
        covers_held(scene);
        let tree = scene.tree();
        assert_eq!(read_shown(&tree, "genreChip", "tagText"), "Action");
        assert_eq!(read_shown(&tree, "playersChip", "tagText"), "1 to 2 players");
        assert_eq!(read_shown(&tree, "gamesConsole", "tagText"), "Super Nintendo");
        assert_eq!(words(scene, "description"), DESCRIPTION);
        assert_eq!(words(scene, "gamesFactValue.2"), "3");
        assert_eq!(words(scene, "gamesFactValue.3"), "3 h 20 min");
        pictures(scene, backend, "facts");
        crate::eclipse_board::resize_settle(scene, 1280, 800);
        bare_flows(scene, sdl, pad);
        pictures(scene, backend, "none");
        press(scene, sdl, pad, PadControl::Up);
        wait_for(scene, "gamesTitle", "text", PLAYED, 2000);
    });
}

pub fn controls_and_navigation() {
    with_games_view("qt-app-eclipse-games-nav", |scene, sdl, pad| {
        assert_eq!(words(scene, "gamesFilterCycleWords"), "Every game");
        assert_eq!(words(scene, "gamesSortWords"), "Name, A to Z");
        assert_eq!(words(scene, "helpWords-PlayResume"), "Resume");
        assert_eq!(words(scene, "helpWords-Back"), "Back");
        assert_eq!(words(scene, "helpWords-GamePage"), "Game page");
        assert_eq!(words(scene, "helpWords-Favourite"), "Favourite");
        assert_eq!(words(scene, "helpWords-Places"), "places");
        assert_eq!(read_shown(&scene.tree(), "help-Places", "capitalization"), "4");
        press(scene, sdl, pad, PadControl::Down);
        wait_for(scene, "gamesTitle", "text", BARE, 2000);
        assert_eq!(words(scene, "helpWords-PlayResume"), "Play");
        press(scene, sdl, pad, PadControl::Up);
        wait_for(scene, "gamesTitle", "text", PLAYED, 2000);
        assert_eq!(words(scene, "helpWords-PlayResume"), "Resume");
        assert_eq!(words(scene, "gamesFactLabel.0"), "Core");
        assert_eq!(words(scene, "gamesFactLabel.1"), "Year");
        assert_eq!(words(scene, "gamesFactLabel.2"), "States");
        assert_eq!(words(scene, "gamesFactLabel.3"), "Time played");
        assert_eq!(words(scene, "gamesFactLabel.4"), "Players");
        let helped: Vec<String> = scene.tree().nodes.iter().filter(|n| n.visible && n.name.starts_with("help-")).map(|n| n.name.clone()).collect();
        assert_eq!(helped, ["help-PlayResume", "help-Back", "help-GamePage", "help-Favourite", "help-Places"], "the foot names A, B, X, Y and Menu");

        // Interactive left A-Z rail + LT/RT letter stepping.
        assert_eq!(read_shown(&scene.tree(), "gamesRail", "activeLetter"), "A");
        press(scene, sdl, pad, PadControl::RightTrigger);
        wait_for(scene, "gamesRail", "activeLetter", "B", 2000);
        press(scene, sdl, pad, PadControl::LeftTrigger);
        wait_for(scene, "gamesRail", "activeLetter", "A", 2000);
        let (x, y) = middle(scene, "gamesRailLetter.1");
        scene.click(x, y);
        wait_for(scene, "gamesRail", "activeLetter", "B", 2000);
        let (x, y) = middle(scene, "gamesRailLetter.0");
        scene.click(x, y);
        wait_for(scene, "gamesRail", "activeLetter", "A", 2000);
        wait_for(scene, "gamesTitle", "text", PLAYED, 2000);

        // The pad's walk from the first row: the filter pill and search above, favourite to the right, the rail to the left.
        let tree = scene.tree();
        assert!(scene.focus_item(&tree, tree.find_named("gamesTile.0").unwrap()));
        press(scene, sdl, pad, PadControl::Up);
        assert_eq!(focused(scene), "gamesFilterCycle");
        press(scene, sdl, pad, PadControl::Up);
        assert_eq!(focused(scene), "search");
        press(scene, sdl, pad, PadControl::Down);
        assert_eq!(focused(scene), "gamesFilterCycle");
        press(scene, sdl, pad, PadControl::Down);
        assert_eq!(focused(scene), "gamesTile.0");
        press(scene, sdl, pad, PadControl::Right);
        assert_eq!(focused(scene), "gamesFavBtn");
        press(scene, sdl, pad, PadControl::Left);
        assert_eq!(focused(scene), "gamesTile.0");
        press(scene, sdl, pad, PadControl::Left);
        assert_eq!(focused(scene), "gamesRailLetter.0");
        press(scene, sdl, pad, PadControl::Right);
        assert_eq!(focused(scene), "gamesTile.0");

        // Favouriting non-favourites moves them to the top block while advancing focus to the game below.
        press(scene, sdl, pad, PadControl::RightTrigger);
        wait_for(scene, "gamesRail", "activeLetter", "B", 2000);
        assert_eq!(at_tile(scene), Some(FAVOURITES));
        for _ in 0..4 {
            press(scene, sdl, pad, PadControl::Down);
        }
        assert_eq!(at_tile(scene), Some(FAVOURITES + 4));
        let fav_title = words(scene, &format!("tileTitle.{}", FAVOURITES + 2));
        let below_title = words(scene, &format!("tileTitle.{}", FAVOURITES + 3));
        let below_title_2 = words(scene, &format!("tileTitle.{}", FAVOURITES + 4));
        assert!(!fav_title.is_empty() && !below_title.is_empty() && !below_title_2.is_empty());
        assert!(fav_title != below_title && below_title != below_title_2);
        press(scene, sdl, pad, PadControl::Up);
        press(scene, sdl, pad, PadControl::Up);
        assert_eq!(at_tile(scene), Some(FAVOURITES + 2));
        wait_for(scene, "gamesTitle", "text", &fav_title, 2000);
        press(scene, sdl, pad, PadControl::North);
        wait_for(scene, "gamesTitle", "text", &below_title, 3000);
        assert_eq!(at_tile(scene), Some(FAVOURITES + 3));
        assert_eq!(read_shown(&scene.tree(), "gamesGrid", "currentIndex"), (FAVOURITES + 3).to_string());
        press(scene, sdl, pad, PadControl::North);
        wait_for(scene, "gamesTitle", "text", &below_title_2, 3000);
        assert_eq!(at_tile(scene), Some(FAVOURITES + 4));
        assert_eq!(read_shown(&scene.tree(), "gamesGrid", "currentIndex"), (FAVOURITES + 4).to_string());
        press(scene, sdl, pad, PadControl::LeftTrigger);
        wait_for(scene, "gamesRail", "activeLetter", "A", 2000);
        wait_for(scene, "gamesTitle", "text", PLAYED, 2000);
        assert_eq!(words(scene, "tileTitle.6"), fav_title);
        assert_eq!(words(scene, "tileTitle.7"), below_title);
        let after_top_pair = words(scene, "tileTitle.8");
        let tree = scene.tree();
        assert!(scene.focus_item(&tree, tree.find_named("gamesTile.6").unwrap()));
        wait_for(scene, "gamesTitle", "text", &fav_title, 2000);
        press(scene, sdl, pad, PadControl::North);
        wait_for(scene, "gamesTitle", "text", &below_title, 3000);
        assert_eq!(at_tile(scene), Some(6));
        press(scene, sdl, pad, PadControl::North);
        wait_for(scene, "gamesTitle", "text", &after_top_pair, 3000);
        assert_eq!(at_tile(scene), Some(6));
        let tree = scene.tree();
        assert!(scene.focus_item(&tree, tree.find_named("gamesTile.0").unwrap()));
        wait_for(scene, "gamesTitle", "text", PLAYED, 2000);

        // Filter cycle pill narrows to Favourites, then resets to Every game.
        let tree = scene.tree();
        assert!(scene.focus_item(&tree, tree.find_named("gamesFilterCycle").unwrap()));
        press(scene, sdl, pad, PadControl::South);
        wait_for(scene, "gamesGrid", "count", &FAVOURITES.to_string(), 3000);
        set_filter(scene, emusen_qt_models::list_card::EVERY_GAME, GAMES);

        // Clicking the footer Places and Game page prompts opens List and Page and returns with B.
        let (x, y) = middle(scene, "help-Places");
        scene.click(x, y);
        wait_for(scene, "screens", "shown", "List", 2000);
        scene.wait(300);
        press(scene, sdl, pad, PadControl::East);
        wait_for(scene, "screens", "shown", "Grid", 2000);
        assert_eq!(scene.property("screens", "shown"), "Grid");
        let (x, y) = middle(scene, "help-GamePage");
        scene.click(x, y);
        wait_for(scene, "screens", "shown", "Page", 2000);
        scene.wait(300);
        press(scene, sdl, pad, PadControl::East);
        wait_for(scene, "screens", "shown", "Grid", 2000);
        assert_eq!(scene.property("screens", "shown"), "Grid");

        // LB / RB and the stepper pill step the console beside this one; no global tabs are drawn here.
        let here = scene.property("screens", "key");
        press(scene, sdl, pad, PadControl::RightShoulder);
        stepped_from(scene, &here, true);
        assert_eq!(scene.property("screens", "shown"), "Grid", "RB stays on Game Selection");
        press(scene, sdl, pad, PadControl::LeftShoulder);
        stepped_from(scene, &here, false);
        let tree = scene.tree();
        let stepper = shown(&tree, "gamesConsoleStepper").expect("the console stepper");
        let (sx, sy, sw) = (stepper.x, stepper.y + stepper.h / 2.0, stepper.w);
        scene.click(sx + sw * 0.75, sy);
        stepped_from(scene, &here, true);
        scene.click(sx + sw * 0.25, sy);
        stepped_from(scene, &here, false);

        // RB walks to Game Boy's games and the sky, moon and cover glow in its colour; LB walks back to Venus's gold.
        let glow_here = glow(scene);
        assert_eq!(glow_here, VENUS_GLOW, "Super Nintendo's sky glows in its core Venus's gold, not its cover's hue");
        let mut steps = 0;
        let mut at = here.clone();
        loop {
            press(scene, sdl, pad, PadControl::RightShoulder);
            stepped_from(scene, &at, true);
            at = scene.property("screens", "key");
            steps += 1;
            if glow_turns(scene, &glow_here) {
                break;
            }
            assert!(steps < 4, "RB reaches another system's glow within 3 steps (at {at}, glow {})", glow(scene));
        }
        for _ in 0..steps {
            let from = scene.property("screens", "key");
            press(scene, sdl, pad, PadControl::LeftShoulder);
            stepped_from(scene, &from, true);
        }
        stepped_from(scene, &here, false);
        glows_in(scene, &glow_here, true);
        wait_for(scene, "gamesGrid", "count", &GAMES.to_string(), 3000);
        scene.wait(200);
        {
            let tree = scene.tree();
            assert!(shown(&tree, "nav").is_none(), "Game Selection draws no global tabs");
            assert!(shown(&tree, "wordmark").is_none(), "Game Selection draws no wordmark");
            assert!(shown(&tree, "gamesCrumb").is_some(), "Game Selection draws its breadcrumb");
            assert!(shown(&tree, "search").is_some(), "Game Selection draws its search button");
        }

        // B returns to Console Selection, and from there to Home.
        press(scene, sdl, pad, PadControl::East);
        wait_for(scene, "screens", "shown", "Consoles", 2000);
        press(scene, sdl, pad, PadControl::East);
        wait_for(scene, "screens", "shown", "Home", 2000);
    });
}

/// The colour Game Selection's sky, moon and cover glow in: the system's.
fn glow(scene: &mut Scene<'_>) -> String {
    crate::eclipse_board::read(&scene.tree(), "gamesBackdrop", "accentColor").to_lowercase()
}

/// Whether the system's glow turns from `from` within a second.
fn glow_turns(scene: &mut Scene<'_>, from: &str) -> bool {
    for _ in 0..20 {
        if glow(scene) != from {
            return true;
        }
        scene.wait(50);
    }
    false
}

/// Waits until the system's glow is `want` (`same`), or another colour: a step of console changes the glow live.
fn glows_in(scene: &mut Scene<'_>, want: &str, same: bool) {
    for _ in 0..60 {
        if (glow(scene) == want) == same {
            return;
        }
        scene.wait(50);
    }
    panic!("the glow in section {}: {} (want {want}, same {same})", scene.property("screens", "key"), glow(scene));
}

/// Waits until the section shown is another than `from` (`away`), or `from` again.
fn stepped_from(scene: &mut Scene<'_>, from: &str, away: bool) {
    for _ in 0..60 {
        if (scene.property("screens", "key") != from) == away {
            return;
        }
        scene.wait(50);
    }
    panic!("the section after the step: {} (from {from}, away {away})", scene.property("screens", "key"));
}

pub fn grid_scroll_1920x1200() {
    with_games_view("qt-app-eclipse-games-scroll", |scene, sdl, pad| {
        let collection = collection_filter_key(scene);
        set_filter(scene, &collection, 1);
        reached_all_1920(scene, sdl, pad, 1);
        set_filter(scene, emusen_qt_models::list_card::FAVOURITES_ONLY, FAVOURITES);
        reached_all_1920(scene, sdl, pad, FAVOURITES);
        set_filter(scene, emusen_qt_models::list_card::EVERY_GAME, GAMES);
        reached_all_1920(scene, sdl, pad, GAMES);
    });
}

pub fn grid_fit_other_sizes() {
    with_games_view("qt-app-eclipse-games-sizes", |scene, sdl, pad| {
        let collection = collection_filter_key(scene);
        set_filter(scene, &collection, 1);
        reached_boundary_other(scene, sdl, pad, 1);
        set_filter(scene, emusen_qt_models::list_card::FAVOURITES_ONLY, FAVOURITES);
        reached_boundary_other(scene, sdl, pad, FAVOURITES);
        set_filter(scene, emusen_qt_models::list_card::EVERY_GAME, GAMES);
        reached_boundary_other(scene, sdl, pad, GAMES);
    });
}
