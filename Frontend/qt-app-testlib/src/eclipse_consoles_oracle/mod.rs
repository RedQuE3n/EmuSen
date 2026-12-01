//! Eclipse 2.0's Console Selection in the running program, driven by an SDL pad in this process (EmuSen_Qt.md §3.4.9, Proof).

use crate::common::{approved_console_core, wait_for, CONSOLES};
use crate::eclipse_pad::{focused, press};
use emusen_client_fixture::{library, World};
use emusen_crystal_client::Config;
use emusen_kit_core::input::PadControl;
use emusen_kit_core::tokens::Colour;
use emusen_platform_client::galaxia::consts::{DIR_MEDIA, FILE_GAMES, MODEL_APP_SETTINGS};
use emusen_platform_client::library::Library;
use emusen_platform_client::{Lent, Platform};
use emusen_qt::MAIN_URL;
use emusen_qt_models::clients::ClientSource;
use emusen_qt_models::console_list::{Order, Show};
use emusen_qt_models::library::{refresh, LibrarySource, LibraryView};
use emusen_qt_models::{library as games, themes, words};
use emusen_qt_test::harness::SIZES;
use emusen_qt_test::tree::Tree;
use emusen_qt_test::virtual_pad::{Sdl, VirtualPad};
use emusen_qt_test::Scene;
use emusen_theme_qt::view::{consoles_listed, Cell, CONSOLE_ROLES};
use serde_json::json;

/// Minimal 1x1 RGBA PNG for synthetic console art and screenshot fixtures.
const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0,
    0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The card that stands first on the shelf, before the consoles.
const ALL_GAMES: &str = "allGamesPlate";

/// Eclipse 2.0 Console Selection invariants at each gate size with `c` focused, and the landscape tinted in `c`'s hue.
fn board_held(scene: &mut Scene<'_>, c: &Console) {
    let mut differences = Vec::new();
    for (width, height) in SIZES {
        scene.resize(width, height);
        scene.wait(300);
        let tree = scene.tree();
        let at = format!("{width}x{height}");
        let unit: f64 = crate::eclipse_board::read(&tree, "consolesCanvas", "unit").parse().expect("the canvas's unit");
        assert_eq!(crate::eclipse_board::read(&tree, "wordmark", "text"), words::NAME, "{at}: wordmark");
        assert_eq!(crate::eclipse_board::read(&tree, "plate.0", "activeFocus"), "true", "{at}: plate.0 focused");
        // Eclipse 2.0 4-tab top nav (Home | Library | Collections | Settings & Tools), Library marked.
        for (key, want) in [("home", "Home"), ("library", "Library"), ("collections", "Collections"), ("settings", words::SETTINGS_TITLE)] {
            let have = crate::eclipse_board::read(&tree, &format!("navWords.{key}"), "text");
            if have != want {
                differences.push(format!("{at}: navWords.{key} says {have:?} where Eclipse 2.0 says {want:?}"));
            }
        }
        assert!(tree.nodes.iter().any(|n| n.name == "navUnderline.library" && n.visible), "{at}: the nav marks Library");
        assert!(!tree.nodes.iter().any(|n| n.name == "nav.consoles" && n.visible), "{at}: nav.consoles removed in Eclipse 2.0");
        for gone in ["consolesRibbon", "consoleAside", "consoleFan", "consoleFacts", "consoleOpen"] {
            assert!(!tree.nodes.iter().any(|n| n.name == gone && n.visible), "{at}: the monolith shelf replaces {gone}");
        }
        for must_show in ["consolesUtilityBar", "chip.0", "sort", "consoleFocus", "plates", ALL_GAMES, "plate.0", "plateRing", "consolesHelp", "consolePlace"] {
            if !tree.nodes.iter().any(|n| n.name == must_show && n.visible) {
                differences.push(format!("{at}: Eclipse 2.0 element {must_show} is not visible"));
            }
        }
        let scale = crate::eclipse_board::read(&tree, "consolesBackdrop", "pixelScale").parse::<f64>().unwrap_or(f64::NAN);
        if (scale - unit).abs() > 1e-9 {
            differences.push(format!("{at}: consolesBackdrop.pixelScale={scale} != unit={unit}"));
        }
        let shelf_scale = crate::eclipse_board::read(&tree, "consolesShelf", "pixelScale").parse::<f64>().unwrap_or(f64::NAN);
        if (shelf_scale - unit).abs() > 1e-9 {
            differences.push(format!("{at}: consolesShelf.pixelScale={shelf_scale} != unit={unit}"));
        }
        // All Games and the first console side by side, one card and a gap apart, the same box.
        let (all, first) = (shown(&tree, ALL_GAMES).map(edges), shown(&tree, "plate.0").map(edges));
        if let (Some(a), Some(p)) = (all, first) {
            let pitch = (320.0 + 22.0) * f64::from(height) / 1200.0;
            if (p[0] - a[0] - pitch).abs() > 1.0 || (p[1] - a[1]).abs() > 1.0 || ((p[2] - p[0]) - (a[2] - a[0])).abs() > 1.0 || ((p[3] - p[1]) - (a[3] - a[1])).abs() > 1.0 {
                differences.push(format!("{at}: All Games {a:?} and plate.0 {p:?} do not stand side by side"));
            }
        }
        if let Some(problem) = hue_problem(&tree, c, &at) {
            differences.push(problem);
        }
    }
    assert!(differences.is_empty(), "{} differences from Eclipse 2.0 Consoles:\n{}", differences.len(), differences.join("\n"));
}

/// One console of `Library.consoles` as the model gives it.
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct Console {
    key: String,
    name: String,
    display_name: String,
    maker: String,
    year: i32,
    count: usize,
    played: usize,
    glow: String,
    engine_name: String,
    engine_kind: String,
    screen: String,
    art: String,
    group: usize,
    group_index: usize,
}

fn cell<'a>(row: &'a [Cell], role: &str) -> &'a Cell {
    &row[CONSOLE_ROLES.iter().position(|r| *r == role).expect("a console role")]
}

fn text(row: &[Cell], role: &str) -> String {
    match cell(row, role) {
        Cell::Text(t) => t.clone(),
        other => panic!("{role} is no text: {other:?}"),
    }
}

fn whole(row: &[Cell], role: &str) -> i32 {
    match cell(row, role) {
        Cell::Whole(n) => *n,
        other => panic!("{role} is no whole number: {other:?}"),
    }
}

/// The eleven consoles' games in their ES-DE folders, some played (EmuSen_Qt.md §3.4.9, the tests' means).
fn written(world: &World) -> Vec<String> {
    let source = ClientSource::open(&library().to_string_lossy(), &Config::default()).unwrap();
    let systems = source.systems().unwrap();
    let mut played = Vec::new();
    for (n, id) in CONSOLES.iter().enumerate() {
        let system = systems.iter().find(|s| s.id == *id).expect("a canvas console in the table");
        let ext = system.extensions.first().unwrap_or_else(|| panic!("{id} takes an extension"));
        // The Nintendo 64, which a core runs, holds no game, so the All chip holds one With games does not.
        if *id == "n64" {
            continue;
        }
        let mut image = vec![0u8; 4096];
        image[0x143] = if *id == "gbc" { 0x80 } else { 0 };
        for g in 0..=(n % 3) {
            let path = world.dir(&format!("Roms/{}", system.esde_system)).join(format!("{id} game {g}{ext}"));
            std::fs::write(&path, &image).unwrap();
            if g == 0 || (n == 0 && g == 1) {
                played.push(path.to_string_lossy().into_owned());
            }
        }
    }
    played
}

/// The library written, the fixture's PlayStation core approved, its plays recorded; the consoles `Library.consoles` gives.
fn library_of(world: &World, cores: &std::path::Path) -> (Vec<Console>, LibraryView, std::path::PathBuf) {
    let platform = Platform::load(library()).unwrap();
    let media = platform.directory(DIR_MEDIA).unwrap().expect("the media folder");
    std::fs::create_dir_all(media.join("consoles")).unwrap();
    std::fs::write(media.join("consoles").join("all.png"), TINY_PNG).unwrap();
    std::fs::write(media.join("consoles").join("nes.png"), TINY_PNG).unwrap();
    std::fs::create_dir_all(media.join("snes").join("screenshots")).unwrap();
    std::fs::write(media.join("snes").join("screenshots").join("snes game 0.png"), TINY_PNG).unwrap();
    std::fs::create_dir_all(media.join("gb").join("covers")).unwrap();
    std::fs::write(media.join("gb").join("covers").join("gb game 0.png"), TINY_PNG).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = json!(world.root.join("Roms").to_string_lossy());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    let played = written(world);
    approved_console_core(cores);
    let source = emusen_qt_models::clients::source_for(&library().to_string_lossy(), cores.to_str().unwrap()).unwrap();
    source.games().unwrap();
    let sqlite = Lent::open("libsqlite3.so.0").unwrap();
    let records = Library::open(&platform, &platform.file(FILE_GAMES).unwrap(), &sqlite).unwrap();
    for (i, path) in played.iter().enumerate() {
        records.change(&json!({ "op": "started", "path": path, "at": words::utc(words::now() - 3600 * (i as i64 + 1)) })).unwrap();
    }
    // One favourite, so the Favourites chip holds its console alone.
    records.change(&json!({ "op": "toggle_favourite", "path": played[0] })).unwrap();
    let mut view = LibraryView::empty();
    view.apply(refresh(&source));
    assert!(view.problem.is_empty(), "{}", view.problem);
    assert!(view.rows.rows().iter().find(|r| r.key == "all").expect("all shelf").art.ends_with("/consoles/all.png"));
    // Eclipse shows the All chip in maker order first: every console a core runs, each maker's together.
    let model = consoles_listed(&view, Show::All, Order::Maker, &[])
        .iter()
        .map(|r| Console {
            key: text(r, "key"),
            name: text(r, "name"),
            display_name: text(r, "displayName"),
            maker: text(r, "maker"),
            year: whole(r, "year"),
            count: whole(r, "count") as usize,
            played: whole(r, "played") as usize,
            glow: text(r, "glow"),
            engine_name: text(r, "engineName"),
            engine_kind: text(r, "engineKind"),
            screen: text(r, "screen"),
            art: text(r, "art"),
            group: whole(r, "group") as usize,
            group_index: whole(r, "groupIndex") as usize,
        })
        .collect();
    (model, view, media)
}

/// The card focused as a place on the shelf: All Games, plate `k`, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Card {
    All,
    Plate(usize),
}

fn card_of(name: &str) -> Option<Card> {
    if name == ALL_GAMES {
        return Some(Card::All);
    }
    name.strip_prefix("plate.").and_then(|n| n.parse::<usize>().ok()).map(Card::Plate)
}

/// Back on plate `k` along the shelf: Down from the chips, Right from All Games, Left or Right along the consoles.
fn go_to(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, k: usize) {
    for _ in 0..200 {
        let now = focused(scene);
        let control = match card_of(&now) {
            Some(Card::Plate(f)) if f == k => {
                scene.wait(250);
                return;
            }
            Some(Card::Plate(f)) if f + 4 < k => PadControl::RightTrigger,
            Some(Card::Plate(f)) if f > k + 4 => PadControl::LeftTrigger,
            Some(Card::Plate(f)) if f < k => PadControl::Right,
            Some(Card::Plate(_)) => PadControl::Left,
            Some(Card::All) => PadControl::Right,
            None => PadControl::Down,
        };
        press(scene, sdl, pad, control);
    }
    panic!("plate.{k} reached again; the focus is on {}", focused(scene));
}

/// The visible item of the tree by name; of a Line (parts/Line.qml), whose words carry its name too, the words.
fn shown<'a>(tree: &'a Tree, name: &str) -> Option<&'a emusen_qt_test::tree::Node> {
    let named = || tree.nodes.iter().filter(|n| n.name == name && n.visible);
    named().find(|n| n.text.is_some()).or_else(|| named().next())
}

/// A box's edges: left, top, right, bottom.
fn edges(n: &emusen_qt_test::tree::Node) -> [f64; 4] {
    [n.x, n.y, n.x + n.w, n.y + n.h]
}

fn overlap(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The landscape's valley glow tints in the focused console's own colour; the problem in words where it does not.
fn hue_problem(tree: &Tree, c: &Console, size: &str) -> Option<String> {
    let hue = Colour::parse(&c.glow).expect("a glow").to_hsl().0;
    let have = Colour::parse(&crate::eclipse_board::read(tree, "valleyGlow", "paint")).map(|p| p.to_hsl());
    (!have.is_some_and(|h| emusen_kit_core::world::wrap_hue(h.0 - hue).abs() <= 2.0))
        .then(|| format!("{size}: valleyGlow painted {have:?} where {}'s glow hue is {hue:.1}", c.display_name))
}

fn hue_holds(tree: &Tree, c: &Console, size: &str) {
    if let Some(problem) = hue_problem(tree, c, size) {
        panic!("{problem}");
    }
}

/// The walk, the table and the pictures over the running program, on the software backend or the card as `backend` names it.
pub fn oracle(backend: &str) {
    let world = World::new("qt-app-eclipse-consoles");
    let cores = world.dir("lib");
    let (model, view, media) = library_of(&world, &cores);
    assert!(model.iter().any(|c| c.key == "psx") && model.len() > 5, "the consoles a core runs, the PlayStation among them: {model:?}");
    let nes_idx = model.iter().position(|c| c.key == "nes").expect("nes in consoles model");
    assert!(model[nes_idx].art.starts_with("file://") && model[nes_idx].art.ends_with("/consoles/nes.png"), "nes curated art: {:?}", model[nes_idx].art);
    let snes_idx = model.iter().position(|c| c.key == "snes").expect("snes in consoles model");
    assert!(model[snes_idx].art.starts_with("file://") && model[snes_idx].art.ends_with("/snes/screenshots/snes game 0.png"), "snes screenshot fallback: {:?}", model[snes_idx].art);
    let gb_idx = model.iter().position(|c| c.key == "gb").expect("gb in consoles model");
    assert!(model[gb_idx].art.is_empty(), "gb cover-only console must never fall back to box cover: {:?}", model[gb_idx].art);
    let colours: Vec<&str> = model.iter().map(|c| c.glow.as_str()).collect();

    let sdl = Sdl::open();
    let pad = sdl.attach("EmuSen Test Xbox Pad", 0x045e, 0x028e);
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "coverStores", media.to_str().unwrap()));
    assert!(scene.set_property("program", "onlyPads", &pad.id.to_string()));
    assert!(scene.set_property("library", "cores", cores.to_str().unwrap()));
    // The machine's battery at the board's 82%, discharging, in the world's made-up power_supply tree (EclipseConsoles:37).
    let power = world.power_supply().join("BAT0");
    std::fs::create_dir_all(&power).unwrap();
    for (key, value) in [("type", "Battery"), ("capacity", "82"), ("status", "Discharging")] {
        std::fs::write(power.join(key), format!("{value}\n")).unwrap();
    }
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);
    scene.run_pad_clock();

    // Home's Games place by the pad, then Eclipse chosen over it, which places its own Console Selection.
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
    assert_eq!(focused(&mut scene), "place.0", "Home's Games place reached by the pad");
    press(&mut scene, &sdl, &pad, PadControl::South);
    wait_for(&mut scene, "screens", "shown", "Consoles", 2000);
    assert!(scene.set_property("program", "theme", &themes::built_in_folder("eclipse")));
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    wait_for(&mut scene, "theme", "consoles", "true", 2000);
    for _ in 0..40 {
        if focused(&mut scene).starts_with("plate.") {
            break;
        }
        scene.wait(50);
    }
    assert_eq!(focused(&mut scene), "plate.0", "the first maker's first console has the focus, All Games before it");
    // The battery's level alone, the board's words, and none of Home's picture of it (EclipseConsoles:37).
    let mut tree = scene.tree();
    for _ in 0..100 {
        if shown(&tree, "battery").is_some_and(|n| n.text.is_some()) {
            break;
        }
        scene.wait(50);
        tree = scene.tree();
    }
    assert_eq!(shown(&tree, "battery").and_then(|n| n.text.clone()).as_deref(), Some("82%"), "the battery's level as the board draws it");
    assert!(shown(&tree, "batteryIcon").is_none(), "Console Selection's board draws no picture of the battery");
    go_to(&mut scene, &sdl, &pad, nes_idx);
    let art_tree = scene.tree();
    assert!(shown(&art_tree, "allGamesSliceArt").is_some(), "curated all shelf art renders allGamesSliceArt");
    let all_source = crate::eclipse_board::read(&art_tree, "allGamesSliceArt", "source");
    assert!(all_source.starts_with("file://") && all_source.ends_with("/consoles/all.png"), "allGamesSliceArt source: {all_source:?}");
    assert!(shown(&art_tree, &format!("plateArt.{nes_idx}")).is_some(), "curated console slice art renders plateArt.{nes_idx}");
    let nes_source = crate::eclipse_board::read(&art_tree, &format!("plateArt.{nes_idx}"), "source");
    assert!(nes_source.starts_with("file://") && nes_source.ends_with("/consoles/nes.png"), "plateArt.{nes_idx} source: {nes_source:?}");
    go_to(&mut scene, &sdl, &pad, snes_idx);
    let snes_tree = scene.tree();
    assert!(shown(&snes_tree, &format!("plateArt.{snes_idx}")).is_some(), "gameplay screenshot fallback renders plateArt.{snes_idx}");
    go_to(&mut scene, &sdl, &pad, gb_idx);
    let gb_tree = scene.tree();
    assert!(shown(&gb_tree, &format!("plateArt.{gb_idx}")).is_none(), "cover-only console keeps plateArt.{gb_idx} hidden");
    go_to(&mut scene, &sdl, &pad, 0);
    board_held(&mut scene, &model[0]);
    pictures(&mut scene, backend, "eleven");

    // The shelf's cards are the model's consoles, in its order, each heard by its full name.
    assert_eq!(walked_names(&mut scene, &sdl, &pad), model.iter().map(|c| c.display_name.clone()).collect::<Vec<_>>(), "the shelf walks the model's consoles in order");
    for (w, h) in SIZES {
        scene.resize(w, h);
        scene.wait(200);
        let size = format!("{w}x{h}");
        let mut reached = vec![false; model.len()];
        let start = match card_of(&focused(&mut scene)) {
            Some(Card::Plate(k)) => k,
            other => panic!("{size}: a plate focused, not {other:?}"),
        };
        let mut queue = vec![start];
        while let Some(k) = queue.pop() {
            if reached[k] {
                continue;
            }
            reached[k] = true;
            go_to(&mut scene, &sdl, &pad, k);
            let c = &model[k];
            let left = if k > 0 { format!("plate.{}", k - 1) } else { ALL_GAMES.to_owned() };
            let right = if k + 1 < model.len() { format!("plate.{}", k + 1) } else { format!("plate.{k}") };
            for (control, to) in [(PadControl::Left, left), (PadControl::Right, right), (PadControl::Up, "chip.0".to_owned()), (PadControl::Down, format!("plate.{k}"))] {
                press(&mut scene, &sdl, &pad, control);
                let now = focused(&mut scene);
                assert_eq!(now, to, "{size}: {control:?} from plate.{k} ({})", c.display_name);
                if let Some(Card::Plate(t)) = card_of(&now) {
                    queue.push(t);
                }
                go_to(&mut scene, &sdl, &pad, k);
            }

            // On the card: drawn whole inside the window and the shelf, over no other card, ringed.
            let tree = scene.tree();
            let plate = shown(&tree, &format!("plate.{k}")).unwrap_or_else(|| panic!("{size}: plate.{k} shown"));
            let shelf = shown(&tree, "plates").expect("the shelf");
            let (p, v) = (edges(plate), edges(shelf));
            assert!(p[0] >= v[0] - 1.0 && p[1] >= v[1] - 1.0 && p[2] <= v[2] + 1.0 && p[3] <= v[3] + 1.0, "{size}: plate.{k} {p:?} whole in the shelf {v:?}");
            assert!(p[0] >= 0.0 && p[1] >= 0.0 && p[2] <= f64::from(w) && p[3] <= f64::from(h), "{size}: plate.{k} {p:?} inside the window");
            for o in tree.nodes.iter().filter(|n| n.visible && n.name != plate.name && card_of(&n.name).is_some()) {
                let e = edges(o);
                let clipped = e[0] >= v[2] || e[2] <= v[0];
                assert!(clipped || !overlap(p, e), "{size}: plate.{k} {p:?} over {} {e:?}", o.name);
            }
            let ring = edges(shown(&tree, "plateRing").expect("the focus ring"));
            assert!(ring[0] <= p[0] + 1.0 && ring[1] <= p[1] + 1.0 && ring[2] >= p[2] - 1.0 && ring[3] >= p[3] - 1.0, "{size}: plateRing {ring:?} rings plate.{k} {p:?}");
            // Its words are the model's; the landscape tints in its colour.
            let said = |n: &str| shown(&tree, n).and_then(|n| n.text.clone()).unwrap_or_default();
            let name = said(&format!("plateName.{k}"));
            assert!(name == c.display_name || name == c.name, "{size}: plate.{k}'s name {name:?} is {:?} or, past two lines, {:?}", c.display_name, c.name);
            let line = if c.count > 0 { words::games(c.count) } else { words::NO_GAMES_LINE.to_owned() };
            assert_eq!(said(&format!("plateLine.{k}")), line, "{size}: plate.{k}'s line");
            if !c.engine_name.is_empty() {
                assert_eq!(said(&format!("plateCoreWords.{k}")), c.engine_name, "{size}: plate.{k}'s core name");
                assert_eq!(crate::eclipse_board::read(&tree, &format!("plateCoreWords.{k}"), "truncated"), "false", "{size}: plate.{k}'s core name is not truncated");
                assert!(shown(&tree, &format!("plateCoreSymbol.{k}")).is_some(), "{size}: plate.{k}'s core symbol is shown");
            }
            assert_eq!(said("consoleFocusName"), c.name, "{size}: the focused console named at the sub-header's right");
            if c.key == "psx" {
                assert!(!c.screen.is_empty() && c.screen == words::screen("Television"), "the PlayStation's screen: {:?}", c.screen);
            }
            hue_holds(&tree, c, &size);
        }
        let missed: Vec<&str> = model.iter().zip(&reached).filter(|(_, r)| !**r).map(|(c, _)| c.display_name.as_str()).collect();
        assert!(missed.is_empty(), "{size}: every plate reached by the pad; not {missed:?}");
    }
    scene.resize(1280, 800);
    scene.wait(200);

    // Two consoles of different colours, each tinting the landscape in its own hue.
    let other = (1..model.len()).find(|&k| colours[k] != colours[0]).expect("two consoles of different colours");
    for k in [0, other] {
        go_to(&mut scene, &sdl, &pad, k);
        let tree = scene.tree();
        hue_holds(&tree, &model[k], "1280x800");
    }

    // LT and RT jump four cards along the shelf.
    go_to(&mut scene, &sdl, &pad, 0);
    press(&mut scene, &sdl, &pad, PadControl::RightTrigger);
    assert_eq!(focused(&mut scene), format!("plate.{}", 4.min(model.len() - 1)), "RT jumps four consoles on");
    press(&mut scene, &sdl, &pad, PadControl::LeftTrigger);
    assert_eq!(focused(&mut scene), "plate.0", "LT jumps four consoles back");

    // Help line and footer summary.
    let tree = scene.tree();
    let bar = edges(shown(&tree, "consolesHelp").expect("the help line"));
    let help: Vec<String> = tree.nodes.iter().filter(|n| n.visible && n.text.is_some() && overlap(edges(n), bar)).filter_map(|n| n.text.clone()).collect();
    assert!(help.iter().any(|t| t == "Maker") && !help.iter().any(|t| t == "Group"), "the help line draws LT RT and no LB RB: {help:?}");
    let entries: Vec<&String> = help.iter().filter(|t| ["Open", "Back", "Maker", "Favourites", "Random game"].contains(&t.as_str())).collect();
    assert_eq!(entries, ["Open", "Back", "Maker"], "the board's entries, in its order: {help:?}");
    assert_eq!(shown(&tree, "consolePlace").and_then(|n| n.text.clone()).unwrap_or_default(), words::summary(model.len(), view.catalog.games.len()));

    // A on a plate opens that console's games; B comes back to it.
    let k = 1.min(model.len() - 1);
    go_to(&mut scene, &sdl, &pad, k);
    press(&mut scene, &sdl, &pad, PadControl::South);
    wait_for(&mut scene, "screens", "shown", "Grid", 2000);
    assert_eq!(scene.property("screens", "key"), model[k].key, "A opens {}'s games", model[k].display_name);
    press(&mut scene, &sdl, &pad, PadControl::East);
    wait_for(&mut scene, "screens", "shown", "Consoles", 2000);
    for _ in 0..40 {
        if focused(&mut scene) == format!("plate.{k}") {
            break;
        }
        scene.wait(50);
    }
    assert_eq!(focused(&mut scene), format!("plate.{k}"), "back on the console it opened");

    // All Games, Left of the first console: A opens every game, B comes back to Console Selection.
    go_to(&mut scene, &sdl, &pad, 0);
    press(&mut scene, &sdl, &pad, PadControl::Left);
    assert_eq!(focused(&mut scene), ALL_GAMES, "Left from the first console reaches All Games");
    let tree = scene.tree();
    assert_eq!(shown(&tree, "allGamesLine").and_then(|n| n.text.clone()).unwrap_or_default(), words::games(view.catalog.games.len()), "All Games counts every game");
    press(&mut scene, &sdl, &pad, PadControl::South);
    wait_for(&mut scene, "screens", "shown", "Grid", 2000);
    assert_eq!(scene.property("screens", "key"), games::ALL, "A on All Games opens every game");
    press(&mut scene, &sdl, &pad, PadControl::East);
    wait_for(&mut scene, "screens", "shown", "Consoles", 2000);
    for _ in 0..40 {
        if card_of(&focused(&mut scene)).is_some() {
            break;
        }
        scene.wait(50);
    }
    chips_sort_and_options(&mut scene, &sdl, &pad, &model, &cores);
    wheel_scrolls(&mut scene, &sdl, &pad, &view, backend);
    sdl.detach(pad);
    scene.assert_quiet();
}

/// With `EMUSEN_ECLIPSE_PICTURES` naming a folder, the screen grabbed at the board's shape and the handheld's into it.
fn pictures(scene: &mut Scene<'_>, backend: &str, library: &str) {
    let Some(folder) = std::env::var_os("EMUSEN_ECLIPSE_PICTURES") else { return };
    std::fs::create_dir_all(&folder).unwrap();
    for (width, height) in [(1920, 1200), (1280, 800)] {
        scene.resize(width, height);
        scene.wait(500);
        let path = std::path::Path::new(&folder).join(format!("consoles-{library}-{width}x{height}-{backend}.png"));
        assert!(scene.grab(&path.display().to_string()), "{} is grabbed", path.display());
    }
}

/// The name a reader hears for the focused card.
fn heard_focus(scene: &mut Scene<'_>) -> String {
    let tree = scene.tree();
    scene.focus(&tree).map(|i| tree.nodes[i as usize].heard.clone()).unwrap_or_default()
}

/// The consoles on the shelf as the pad walks them from the first to the last, each by the name a reader hears.
fn walked_names(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad) -> Vec<String> {
    for _ in 0..12 {
        if card_of(&focused(scene)).is_some() {
            break;
        }
        press(scene, sdl, pad, PadControl::Down);
    }
    for _ in 0..64 {
        match card_of(&focused(scene)) {
            Some(Card::Plate(0)) => break,
            Some(Card::All) => press(scene, sdl, pad, PadControl::Right),
            Some(Card::Plate(_)) => press(scene, sdl, pad, PadControl::LeftTrigger),
            None => panic!("a card focused, not {}", focused(scene)),
        }
    }
    let mut names = vec![heard_focus(scene)];
    for _ in 0..200 {
        let before = focused(scene);
        press(scene, sdl, pad, PadControl::Right);
        if focused(scene) == before {
            break;
        }
        names.push(heard_focus(scene));
    }
    names
}

/// The wheel scrolls the shelf, and the pad's next press brings its landing back into sight (EmuSen_Qt.md §3.4.9, Proof).
fn wheel_scrolls(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, view: &LibraryView, backend: &str) {
    scene.resize(1280, 800);
    scene.wait(200);
    let first = text(&consoles_listed(view, Show::All, Order::Maker, &[])[0], "key");
    let seed = view.cored.iter().find(|r| r.key == first).expect("the first maker's first console").clone();
    let mut crowd = view.clone();
    for n in 0..60 {
        let mut row = seed.clone();
        row.key = format!("{}-{n:02}", seed.key);
        row.name = format!("{} {n:02}", seed.name);
        if n >= 40 {
            row.maker = format!("Maker {n:02}");
        }
        crowd.cored.push(row);
    }
    let tree = scene.tree();
    let screen: u64 = tree.nodes[tree.find_named("consolesScreen").expect("Eclipse's Console Selection") as usize].id.parse().unwrap();
    emusen_theme_qt::host::library(crate::eclipse_board::object(screen)).expect("the theme's Library").show(&crowd, "[]");
    scene.wait(300);
    go_to(scene, sdl, pad, 0);
    assert_eq!(focused(scene), "plate.0", "the first console focused");
    pictures(scene, backend, "crowd");
    let at = |scene: &mut Scene<'_>| -> f64 {
        let tree = scene.tree();
        crate::eclipse_board::read(&tree, "plates", "contentX").parse().expect("the shelf's contentX")
    };
    let before = at(scene);
    let (x, y) = middle(scene, "plates");
    scene.wheel(x, y, -10);
    scene.wait(800);
    assert!(at(scene) > before, "the wheel over the shelf scrolls it on");
    assert!(!whole_in(&scene.tree(), "plate.1", "plates"), "the first consoles scrolled out of sight");
    press(scene, sdl, pad, PadControl::Right);
    scene.wait(300);
    assert_eq!(focused(scene), "plate.1", "Right along the shelf");
    assert!(whole_in(&scene.tree(), "plate.1", "plates"), "the card Right landed on is brought back into sight");
    every_system_whole(scene, view, screen);
    empty_held(scene, view, screen);
}

/// Whether `name` is drawn whole inside the view `view`.
fn whole_in(tree: &Tree, name: &str, view: &str) -> bool {
    let (Some(n), Some(v)) = (shown(tree, name), shown(tree, view)) else { return false };
    let (n, v) = (edges(n), edges(v));
    n[0] >= v[0] - 1e-6 && n[1] >= v[1] - 1e-6 && n[2] <= v[2] + 1e-6 && n[3] <= v[3] + 1e-6
}

/// A chip that holds none draws the empty state at every gate size, and no shelf.
fn empty_held(scene: &mut Scene<'_>, view: &LibraryView, screen: u64) {
    let library = |cored: Vec<emusen_qt_models::library::LibraryRow>| {
        let mut shown = view.clone();
        shown.cored = cored;
        emusen_theme_qt::host::library(crate::eclipse_board::object(screen)).expect("the theme's Library").show(&shown, "[]");
    };
    let every = emusen_qt_models::library::console_rows(&view.systems, &Default::default(), &[]);
    for (chip, cored, words_said) in [(0, Vec::new(), (words::NO_CONSOLES, words::ADD_FOLDER)), (2, every, (words::NO_GAMES, ""))] {
        library(cored);
        scene.wait(300);
        let (x, y) = middle(scene, &format!("chip.{chip}"));
        scene.click(x, y);
        scene.wait(300);
        for (width, height) in SIZES {
            scene.resize(width, height);
            scene.wait(300);
            let tree = scene.tree();
            let at = format!("{width}x{height}, chip {chip}");
            assert!(!tree.nodes.iter().any(|n| n.visible && card_of(&n.name).is_some()), "{at}: the chip holds no card");
            let said = |n: &str| shown(&tree, n).and_then(|n| n.text.clone()).unwrap_or_default();
            assert_eq!((said("noConsolesWords").as_str(), said("noConsolesAbout").as_str()), words_said, "{at}: the chip's own words");
            let headline = edges(shown(&tree, "noConsolesWords").expect("the headline"));
            let under: Vec<&str> = tree.nodes.iter().filter(|n| n.visible && (n.name == "plateRing" || n.name == "consoleFocus") && overlap(headline, edges(n))).map(|n| n.name.as_str()).collect();
            assert!(under.is_empty(), "{at}: the headline {headline:?} over {under:?}");
        }
    }
}

/// Every console of the systems table on a card renders cleanly at every gate size: its name whole in two lines, inside its card.
fn every_system_whole(scene: &mut Scene<'_>, view: &LibraryView, screen: u64) {
    let mut every = view.clone();
    every.cored = emusen_qt_models::library::console_rows(&view.systems, &Default::default(), &[]);
    assert!(every.cored.len() > view.cored.len(), "the table holds more consoles than the fixture shelves");
    emusen_theme_qt::host::library(crate::eclipse_board::object(screen)).expect("the theme's Library").show(&every, "[]");
    scene.wait(300);
    for (width, height) in SIZES {
        scene.resize(width, height);
        scene.wait(300);
        let tree = scene.tree();
        let size = format!("{width}x{height}");
        let mut drawn = 0;
        for card in tree.nodes.iter().filter(|n| n.visible && n.name.starts_with("plate.")) {
            let k = &card.name["plate.".len()..];
            let Some(name) = shown(&tree, &format!("plateName.{k}")) else { continue };
            let (c, n) = (edges(card), edges(name));
            assert!(n[0] >= c[0] - 1.0 && n[2] <= c[2] + 1.0 && n[1] >= c[1] - 1.0 && n[3] <= c[3] + 1.0, "{size}: plateName.{k} {n:?} inside its card {c:?}");
            drawn += 1;
        }
        assert!(drawn > 0, "{size}: cards drawn");
    }
}

/// The middle of a shown element, where a pointer presses it.
fn middle(scene: &mut Scene<'_>, name: &str) -> (f64, f64) {
    let tree = scene.tree();
    let n = tree.nodes.iter().find(|n| n.name == name && n.visible).unwrap_or_else(|| panic!("{name} shown"));
    (n.x + n.w / 2.0, n.y + n.h / 2.0)
}

/// The chips, Y and X, each by the pad and by the pointer, and B back from Settings (EmuSen_Qt.md §3.4.9).
fn chips_sort_and_options(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, model: &[Console], cores: &std::path::Path) {
    let of_key = |key: &str| model.iter().find(|c| c.key == key).expect("a console of the model");
    let source_names = |show: Show, order: Order| -> Vec<String> {
        let source = emusen_qt_models::clients::source_for(&library().to_string_lossy(), cores.to_str().unwrap()).unwrap();
        let mut view = LibraryView::empty();
        view.apply(refresh(&source));
        consoles_listed(&view, show, order, &[]).iter().map(|r| of_key(&text(r, "key")).display_name.clone()).collect()
    };
    let all: Vec<String> = model.iter().map(|c| c.display_name.clone()).collect();
    let with: Vec<String> = model.iter().filter(|c| c.count > 0).map(|c| c.display_name.clone()).collect();
    let favourites = source_names(Show::Favourites, Order::Maker);
    assert!(with.len() < all.len() && favourites.len() == 1, "the fixture: {all:?} {with:?} {favourites:?}");
    let said = |scene: &mut Scene<'_>, name: &str| {
        let tree = scene.tree();
        shown(&tree, name).and_then(|n| n.text.clone()).unwrap_or_default()
    };
    for (i, n) in [all.len(), with.len(), favourites.len()].into_iter().enumerate() {
        assert_eq!(said(scene, &format!("chipWords.{i}")), words::line(&[words::CONSOLE_SHOWS[i], &words::grouped(n)]), "chip {i}'s words and count");
    }
    assert_eq!(walked_names(scene, sdl, pad), all, "All shows every console a core runs, the one with no game among them");

    // By the pad: Up from the shelf to the chips, Right along them, A presses one.
    let up_to_chip = |scene: &mut Scene<'_>| {
        for _ in 0..8 {
            if focused(scene).starts_with("chip.") {
                break;
            }
            press(scene, sdl, pad, PadControl::Up);
        }
    };
    up_to_chip(scene);
    assert_eq!(focused(scene), "chip.0", "Up from the shelf reaches the pressed chip");
    press(scene, sdl, pad, PadControl::Right);
    assert_eq!(focused(scene), "chip.1");
    press(scene, sdl, pad, PadControl::South);
    scene.wait(200);
    assert!(shown(&scene.tree(), ALL_GAMES).is_none(), "All Games stands on the All chip alone");
    assert_eq!(walked_names(scene, sdl, pad), with, "With games by the pad");
    up_to_chip(scene);
    assert_eq!(focused(scene), "chip.1", "Up from the shelf reaches the pressed chip");
    press(scene, sdl, pad, PadControl::Right);
    press(scene, sdl, pad, PadControl::South);
    scene.wait(200);
    assert_eq!(walked_names(scene, sdl, pad), favourites, "Favourites by the pad");
    // By the pointer: All again.
    let (x, y) = middle(scene, "chip.0");
    scene.click(x, y);
    scene.wait(200);
    assert!(shown(&scene.tree(), ALL_GAMES).is_some(), "All Games back on the All chip");
    assert_eq!(walked_names(scene, sdl, pad), all, "All by the pointer");

    // Y by the pad, then the entry by the pointer: the order steps, the entry says it, the shelf follows it.
    assert_eq!(said(scene, "sortWords"), words::CONSOLE_SORTS[0]);
    press(scene, sdl, pad, PadControl::North);
    scene.wait(200);
    assert_eq!(said(scene, "sortWords"), words::CONSOLE_SORTS[1], "Y steps to the next order");
    assert_eq!(walked_names(scene, sdl, pad), source_names(Show::All, Order::Year), "the shelf by year");
    let (x, y) = middle(scene, "sort");
    scene.click(x, y);
    scene.wait(200);
    assert_eq!(said(scene, "sortWords"), words::CONSOLE_SORTS[2], "the entry pressed by the pointer steps it too");
    let drawn = walked_names(scene, sdl, pad);
    assert_eq!(drawn, source_names(Show::All, Order::Name), "the shelf by name");
    assert_eq!(drawn.len(), model.len(), "every console by name");
    for _ in 0..2 {
        let (x, y) = middle(scene, "sort");
        scene.click(x, y);
        scene.wait(100);
    }
    assert_eq!(said(scene, "sortWords"), words::CONSOLE_SORTS[0], "round to the maker's order");

    // X by the pad on a card: Settings at the console's page; B twice comes back.
    for _ in 0..8 {
        if matches!(card_of(&focused(scene)), Some(Card::Plate(_))) {
            break;
        }
        let control = if focused(scene) == ALL_GAMES { PadControl::Right } else { PadControl::Down };
        press(scene, sdl, pad, control);
    }
    let Some(Card::Plate(k)) = card_of(&focused(scene)) else { panic!("a plate focused, not {}", focused(scene)) };
    press(scene, sdl, pad, PadControl::West);
    wait_for(scene, "screens", "shown", "Settings", 2000);
    assert_eq!(scene.property("screens", "settingsAt"), model[k].key, "Settings asked at {}'s page", model[k].display_name);
    // The page's trail names the console as Settings lists it, the systems table's short name.
    let tree = scene.tree();
    let texts: Vec<&str> = tree.nodes.iter().filter(|n| n.visible).filter_map(|n| n.text.as_deref()).collect();
    assert!(texts.contains(&model[k].name.as_str()), "{}'s page open over the consoles' section: {texts:?}", model[k].name);
    // B once Settings holds the focus closes the console's page, then leaves Settings (Main.qml's settingsSlot).
    let mut seen = Vec::new();
    for _ in 0..2 {
        for _ in 0..40 {
            if !focused(scene).is_empty() {
                break;
            }
            scene.wait(50);
        }
        press(scene, sdl, pad, PadControl::East);
        seen.push((scene.property("screens", "shown"), focused(scene)));
    }
    wait_for(scene, "screens", "shown", "Consoles", 2000);
    assert_eq!(scene.property("screens", "shown"), "Consoles", "B twice from the console's page: {seen:?}");
    for _ in 0..40 {
        if card_of(&focused(scene)).is_some() {
            break;
        }
        scene.wait(50);
    }
}
