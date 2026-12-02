//! The oracle of Eclipse's Home, run by eclipse_home.rs on the software backend and by eclipse_home_gpu.rs on the card.

use crate::eclipse_board::{object, read};
use emusen_qt_test::Scene;
use emusen_client_fixture::{library, World};
use emusen_crystal_client::Config;
use emusen_kit_core::input::WalkForm;
use emusen_kit_core::tokens::Colour;
use emusen_kit_qt::kinds;
use emusen_platform_client::galaxia::consts::{FILE_GAMES, MODEL_APP_SETTINGS, SAVE_PICTURE, SAVE_RESUME_STATE, SAVE_STATE};
use emusen_platform_client::library::Library;
use emusen_platform_client::{Lent, Platform};
use emusen_qt_models::clients::ClientSource;
use emusen_qt_models::library::{refresh, LibrarySource, LibraryView};
use emusen_qt_models::words;
use emusen_qt_test::harness::SIZES;
use emusen_theme_qt::device::DeviceFacts;
use emusen_theme_qt::host;
use emusen_theme_qt::session::SessionFacts;
use serde_json::json;

const ECLIPSE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/eclipse");

/// The board's six games in Recent's order, each with an extension only its console lists; the first is the one suspended.
pub const GAMES: [(&str, &str); 6] = [
    ("Aurora Drift", "sfc"),
    ("Lumen Garden", "gb"),
    ("Tower Set", "nes"),
    ("Cobalt Harbor", "z64"),
    ("Ember Circuit", "sfc"),
    ("Juniper Vale", "gb"),
];

/// Qt's key codes for the arrows, which a theme's walk answers as the pad's.
const UP: i32 = 0x0100_0013;
const RIGHT: i32 = 0x0100_0014;
const LEFT: i32 = 0x0100_0012;
const DOWN: i32 = 0x0100_0015;

/// The moment the board shows, day 20000 at 21:41 in the zone the oracle sets, and the suspended game's pause the day
/// before at 21:12 (Main.dc.html:49, 56, 59).
const NOW: i64 = 20_000 * 86_400 + 21 * 3600 + 41 * 60;
const PAUSED: i64 = NOW - 86_400 - 29 * 60;

/// The theme host and one slot filling the window, as theme-audit's scene places a screen.
const SCENE: &str = r##"import QtQuick
import EmuSen.ThemeHost
Window {
    id: scene
    objectName: "scene"
    visible: false
    width: 1280
    height: 800
    color: "black"
    property bool placed: false
    ThemeHost {
        id: host
        objectName: "host"
        onGenerationChanged: scene.placed = host.ready && host.place(ThemeHost.Home, slot)
    }
    // The paused game's picture, which the host gives Session: two bands, as the board's stand-in for it draws (Main:58).
    Rectangle {
        objectName: "pausedFrame"
        width: 640
        height: 400
        color: "#1FC9A8"
        Rectangle { y: 400 - 26 * 400 / 60; width: 640; height: 26 * 400 / 60; color: "#6A4CF0" }
    }
    Item {
        id: slot
        objectName: "slot"
        anchors.fill: parent
    }
}
"##;

pub fn rom(world: &World, title: &str, ext: &str) -> String {
    world.dir("Roms").join(format!("{title}.{ext}")).to_string_lossy().into_owned()
}

/// The covers' size in pixels, three by four, and save-state snapshot size, sixteen by nine.
const COVER: (u32, u32) = (450, 600);
const STATE_SHOT: (u32, u32) = (640, 360);

/// The six games written with realistic metadata, playtimes, save-state snapshots, favourites, and a pinned collection.
pub fn synthetic(world: &World, harness: &mut emusen_qt_test::Harness) -> (LibraryView, std::path::PathBuf) {
    for (title, ext) in GAMES {
        std::fs::write(rom(world, title, ext), [0u8; 4096]).unwrap();
    }
    let platform = Platform::load(library()).unwrap();
    let media = world.dir("Media");
    let states_dir = media.join("states");
    std::fs::create_dir_all(&states_dir).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = json!(world.root.join("Roms").to_string_lossy());
    settings["StateDirectory"] = json!(states_dir.to_string_lossy());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    let none = Config { development: false, cores: Some(Vec::new()), player_cores: Some(Vec::new()) };
    let source = ClientSource::open(&library().to_string_lossy(), &none).unwrap();
    source.games().unwrap();
    let sqlite = Lent::open("libsqlite3.so.0").unwrap();
    let file = platform.file(FILE_GAMES).unwrap();
    let records = Library::open(&platform, &file, &sqlite).unwrap();
    let now = words::now();
    let played_secs = [12_000.0, 7_800.0, 4_500.0, 2_400.0, 1_500.0, 900.0];
    let meta = [
        (
            "1994-03-18",
            "Action-RPG",
            "1-2",
            "Chart ancient floating islands across an endless twilight sea, unlocking lost star-engines and forging alliances with forgotten sky-guilds. Pilot an adaptable brass airship through shifting cloud canyons while gathering relics from sunken observatories. Customize your crew's elemental loadouts, decode celestial star-charts, and uncover the hidden history behind the shattered horizon. Master real-time aerial skirmishes alongside tactical turn-based boarding encounters as rival fleets close in. Every voyage reshapes trade routes and opens secret sanctuaries across the upper archipelago.",
        ),
        (
            "1992-07-04",
            "Puzzle Adventure",
            "1",
            "Tend a bioluminescent terraced sanctuary by guiding refracted moonbeams through shifting glass aqueducts before dawn arrives.",
        ),
        (
            "1989-11-12",
            "Platformer",
            "1-2",
            "Scale twelve mechanical clockwork spires packed with collapsing bridges, pendulum traps, and hidden blueprint vaults.",
        ),
    ];
    for (i, (title, ext)) in GAMES.iter().enumerate() {
        let p = rom(world, title, ext);
        let at = now - 3600 * (i as i64 + 1);
        records.change(&json!({ "op": "started", "path": p, "at": words::utc(at) })).unwrap();
        records.change(&json!({ "op": "played", "path": p, "seconds": played_secs[i], "max_hours": 24 })).unwrap();
        if let Some((date, genre, players, desc)) = meta.get(i) {
            let changes = json!({ "releasedate": date, "genre": genre, "players": players, "description": desc });
            records.change(&json!({ "op": "save_edits", "path": p, "changes": changes, "at": "2026-11-09T00:00:00Z" })).unwrap();
        }
    }
    for idx in [0usize, 2] {
        records.change(&json!({ "op": "toggle_favourite", "path": rom(world, GAMES[idx].0, GAMES[idx].1) })).unwrap();
    }
    let col_id = records
        .change(&json!({ "op": "create_collection", "name": "Weekend Co-op", "at": "2026-11-13T10:00:00Z" }))
        .unwrap()
        .as_i64()
        .unwrap();
    for idx in [0usize, 2] {
        records.change(&json!({ "op": "add_to_collection", "id": col_id, "path": rom(world, GAMES[idx].0, GAMES[idx].1) })).unwrap();
    }
    // Each game's cover but the last's under its console's id, plus 16:9 save-state snapshots for the first two games.
    let mut first = LibraryView::empty();
    first.apply(refresh(&source));
    let mut art_jobs: Vec<_> = GAMES[..GAMES.len() - 1]
        .iter()
        .enumerate()
        .map(|(i, (title, ext))| {
            let system = first.game(&rom(world, title, ext)).expect("a game of the library").system;
            (media.join(&system).join("covers").join(format!("{title}.png")), COVER, i)
        })
        .collect();
    let states_dir_str = states_dir.to_string_lossy().into_owned();
    let write_state = |rom_path: &str, kind: u32, slot: i32| {
        let state_file = platform.save_path(kind, rom_path, Some(&states_dir_str), slot).unwrap();
        if let Some(parent) = state_file.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&state_file, [1u8; 64]).unwrap();
        platform.save_path(SAVE_PICTURE, &state_file.to_string_lossy(), None, 0).unwrap()
    };
    let g0 = rom(world, GAMES[0].0, GAMES[0].1);
    let g1 = rom(world, GAMES[1].0, GAMES[1].1);
    art_jobs.push((write_state(&g0, SAVE_STATE, 1), STATE_SHOT, 6));
    art_jobs.push((write_state(&g0, SAVE_RESUME_STATE, 0), STATE_SHOT, 0));
    art_jobs.push((write_state(&g1, SAVE_STATE, 1), STATE_SHOT, 1));
    emusen_qt_test::covers::draw_art(harness, &world.dir("Covers"), &art_jobs, |_| {});
    settings["EsdeMediaDirectory"] = json!(media.to_string_lossy());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    drop(source);
    let source = ClientSource::open(&library().to_string_lossy(), &none).unwrap();
    let mut view = LibraryView::empty();
    view.apply(refresh(&source));
    assert!(view.problem.is_empty(), "{}", view.problem);
    (view, media)
}

/// Places Eclipse's Home on the synthetic library and holds it to the table; with `EMUSEN_ECLIPSE_PICTURES` naming a folder,
/// grabs it at the board's shape and the handheld's into that folder, each named by the size and `backend`.
pub fn oracle(backend: &str) {
    // The machine's locale and zone, as `QLocale::system()` and the local zone read them: the board's, en_US in UTC.
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    std::env::set_var("TZ", "UTC");
    let world = World::new("qt-app-eclipse-home");
    let mut harness = emusen_qt_test::Harness::new();
    let (view, media) = synthetic(&world, &mut harness);
    let file = world.root.join("Scene.qml");
    std::fs::write(&file, SCENE).unwrap();
    let mut scene = harness.load(&format!("file://{}", file.display()), 1280, 800);
    assert!(scene.set_property("host", "coverStores", &media.display().to_string()));
    let folder = std::fs::canonicalize(ECLIPSE).unwrap().display().to_string();
    assert!(scene.set_property("host", "folder", &folder));
    scene.wait(200);
    assert_eq!(scene.property("scene", "placed"), "true", "{}", scene.property("host", "warnings"));
    let tree = scene.tree();
    let screen: u64 = tree.nodes[tree.find_named("homeScreen").expect("Eclipse's Home is placed") as usize].id.parse().unwrap();

    // The views fed as the program's host feeds them: the library, the first game suspended twelve minutes ago, the clock.
    let now = NOW;
    let first = rom(&world, GAMES[0].0, GAMES[0].1);
    let game = view.game(&first).expect("the suspended game is in the library");
    // Three hours and twenty minutes played, as games.db would hold it (Main.dc.html:56).
    let session_played = 12_000;
    let session = SessionFacts {
        has_game: true,
        key: first.clone(),
        title: game.title.clone(),
        console_id: game.system.clone(),
        console: game.console.clone(),
        engine_name: game.engine_name.clone(),
        libretro: game.libretro,
        hue: game.hue,
        paused_since: PAUSED,
        played: session_played,
    };
    host::words(object(screen)).expect("Words").show_now(now as f64);
    host::library(object(screen)).expect("Library").show_at(&view, "[]", now);
    // Home shown, the section the program's screens name (qt-models/src/sections.rs).
    host::library(object(screen)).expect("Library").show_section(emusen_qt_models::sections::all()[0].key);
    host::session(object(screen)).expect("Session").show(&session);
    let frame: u64 = tree.nodes[tree.find_named("pausedFrame").expect("the paused picture") as usize].id.parse().unwrap();
    // Safety: the scene's item lives as long as the scene, longer than the screen that draws it.
    host::session(object(screen)).expect("Session").show_frame(frame as *mut _);
    // One pad, of the family whose letters the board draws (A, X, Y; Main:62-68).
    let family = emusen_kit_qt::kinds::family_of(emusen_kit_core::glyph::PadFamily::Xbox).repr;
    // The machine's battery at the board's 82%, discharging (Main.dc.html:45-47).
    host::device(object(screen)).expect("Device").show(&DeviceFacts { controllers: 1, family, battery: 82, charging: false,
        clock: emusen_qt_models::clock::clock_time(now),
        short_time: emusen_qt_models::clock::short_time(now),
        ..DeviceFacts::default()
    });
    let package = emusen_theme_host::package::read(&std::fs::read_to_string(format!("{ECLIPSE}/theme.json")).unwrap()).unwrap();
    host::set_token_overrides(object(screen), &package.overrides());
    host::kit_tokens(object(screen)).expect("the kit's tokens").set_form(kinds::form_of(WalkForm::BigScreen));
    scene.wait(200);
    // Placed and fed, the screen has logged nothing, and comes to rest: no frame swapped for two seconds.
    scene.assert_quiet();
    scene.assert_still("Eclipse's Home at rest");
    // Under reduced motion too, nothing is redrawn for two seconds (EmuSen_Qt.md §3.4.8: a frame was once seen there).
    host::kit_tokens(object(screen)).expect("the kit's tokens").set_reduced_motion(true);
    scene.wait(200);
    scene.assert_still("Eclipse's Home at rest under reduced motion");
    host::kit_tokens(object(screen)).expect("the kit's tokens").set_reduced_motion(false);
    scene.wait(200);

    let mut differences = Vec::new();
    for (width, height) in SIZES {
        scene.resize(width, height);
        scene.wait(300);
        let tree = scene.tree();
        let at = format!("{width}x{height}");
        let named = |n: &str| tree.nodes.iter().rev().find(|m| m.name == n && m.visible).or_else(|| tree.nodes.iter().rev().find(|m| m.name == n));

        // Eclipse 2.0 Home invariants: Recent's first tile focused with FocusRing, zero GAME ART badge, zero CoronaDisc.
        assert_eq!(read(&tree, "tile.0", "activeFocus"), "true", "{at}: the first tile holds the focus");
        let rings: Vec<_> = tree.nodes.iter().filter(|n| n.name == "tileRing" && n.visible).collect();
        let tile0 = named("tile.0").map(|n| n.id.clone()).unwrap_or_default();
        if rings.len() != 1 || rings[0].parent != tile0 || !rings[0].ty.contains("FocusRing") {
            differences.push(format!("{at}: the focused tile's ring is {:?}", rings.iter().map(|r| (&r.parent, &r.ty)).collect::<Vec<_>>()));
        }
        if tree.nodes.iter().any(|n| n.name == "artLabel" || n.name == "artWords") {
            differences.push(format!("{at}: banned Eclipse 1.0 artLabel/artWords present on Home"));
        }
        if tree.nodes.iter().any(|n| n.ty.contains("CoronaDisc")) {
            differences.push(format!("{at}: banned CoronaDisc present on Home"));
        }
        for must_show in ["disc", "eyebrowCoreSymbol", "tileCoreSymbol.0", "heroBlurb", "heroMedia", "heroBoxOverlay", "heroPreviewMute", "heroAutoSaveBadge", "tileStateTag.0", "tilePlayed.0", "homeJumpPanel", "homeFavPanel", "homeFavCard.0", "recentHeading", "recentSub", "homeHelpPill", "homeTelemetryPill"] {
            if !tree.nodes.iter().any(|n| n.name == must_show && n.visible) {
                differences.push(format!("{at}: Eclipse 2.0 element {must_show} is not visible"));
            }
        }
        for must_hide in ["navHint", "buttons", "button.0", "heroFavButton"] {
            if tree.nodes.iter().any(|n| n.name == must_hide && n.visible) {
                differences.push(format!("{at}: removed Home control {must_hide} is still visible"));
            }
        }
        let max_lines = read(&tree, "heroBlurb", "maximumLineCount").parse::<i32>().unwrap_or(0);
        if max_lines < 5 {
            differences.push(format!("{at}: heroBlurb maximumLineCount is {max_lines}, expected >= 5"));
        }
        // Verify zero horizontal/vertical overlap between hero left column, hero media, recent shelf, below-fold panels, and footer pills.
        if let (Some(media_box), Some(recent_box), Some(below_box), Some(footer_box), Some(help_box), Some(telem_box)) =
            (named("heroMedia"), named("recentHeading"), named("homeBelowFold"), named("homeFooter"), named("homeHelpPill"), named("homeTelemetryPill"))
        {
            for left_name in ["eyebrowPill", "titleLine", "heroMetaRow", "heroBlurb"] {
                if let Some(n) = named(left_name) {
                    if n.x + n.w > media_box.x + 1.0 {
                        differences.push(format!("{at}: {left_name} right ({:.1}) overlaps heroMedia left ({:.1})", n.x + n.w, media_box.x));
                    }
                    if n.y + n.h > recent_box.y + 1.0 {
                        differences.push(format!("{at}: {left_name} bottom ({:.1}) overlaps recentHeading top ({:.1})", n.y + n.h, recent_box.y));
                    }
                }
            }
            if below_box.y + below_box.h > footer_box.y + 1.0 {
                differences.push(format!("{at}: homeBelowFold bottom ({:.1}) overlaps homeFooter top ({:.1})", below_box.y + below_box.h, footer_box.y));
            }
            if help_box.x + help_box.w > telem_box.x + 1.0 {
                differences.push(format!("{at}: homeHelpPill right ({:.1}) overlaps homeTelemetryPill left ({:.1})", help_box.x + help_box.w, telem_box.x));
            }
        }
        if let (Some(ring), Some(wrap)) = (rings.first(), named("tileCoverWrap.0")) {
            if (ring.h - wrap.h).abs() > 2.0 || (ring.w - wrap.w).abs() > 2.0 {
                differences.push(format!("{at}: tileRing ({:.1}x{:.1}) must frame tileCoverWrap.0 ({:.1}x{:.1}) only", ring.w, ring.h, wrap.w, wrap.h));
            }
        }
        let words_of = vec![
            ("wordmark", "EmuSen", false),
            ("clock", "9:41 PM", false),
            ("batteryLevel", "82%", false),
            ("eyebrow", "CONTINUE PLAYING · SUPER NINTENDO · VENUS", true),
            ("eyebrowCoreSuffix", "CORE", true),
            ("title", "Aurora Drift", false),
            ("facts", "1994 · Action-RPG · 1-2 Players · Played 3h 20m", false),
            ("heroAutoSaveWords", "Auto-Save Ready · Yesterday", false),
            ("heroPreviewBadgeWords", "VIDEO PREVIEW", true),
            ("heroPreviewMuteWords", "Muted (R3)", false),
            ("recentHeading", "continue playing", false),
            ("recentSub", "Focus any game to preview artwork & clip; press A to resume", false),
            ("allGamesLabel", "View All 6 Games →", false),
            ("tileTitle.0", "Aurora Drift", false),
            ("tileFacts.0", "Super Nintendo · Venus", false),
            ("tileStateWords.0", "2 States", false),
            ("tilePlayed.0", "3h 20m", false),
            ("homeJumpHeading", "Jump to System", false),
            ("homeBrowseConsolesWords", "Browse All 4 Consoles →", false),
            ("homeFavHeading", "Pinned & Favorites", false),
            ("homeOpenCollectionsWords", "Open Collections →", false),
            ("homeTelemetryWords", "6 Games · 4 Systems · 4 Native + 0 Libretro Cores", false),
            ("helpWords-ResumePlay", "Resume / Play", false),
            ("helpWords-LaunchFresh", "Launch Fresh", false),
            ("helpWords-GameDetails", "Game Details", false),
            ("helpWords-SwitchTab", "Switch Tab", false),
            ("helpWords-QuickMenu", "Quick Menu", false),
        ];
        for (name, want, upper) in words_of {
            let have = read(&tree, name, "text");
            let drawn = if upper { have.to_uppercase() } else { have.clone() };
            if drawn != want {
                differences.push(format!("{at}: {name} says {drawn:?} where Eclipse 2.0 says {want:?}"));
            }
        }
    }
    // The landscape's dynamic valley mist glow tracks the focused game's primary art hue across cover changes.
    {
        scene.resize(1920, 1200);
        scene.wait(500);
        for cover in 0..2 {
            if cover > 0 {
                scene.key(RIGHT, 0);
                scene.wait(500);
            }
            let tree = scene.tree();
            let game = view.game(&rom(&world, GAMES[cover].0, GAMES[cover].1)).expect("a game of the library");
            let hero = if game.hero.is_empty() { game.cover } else { game.hero };
            let art = emusen_qt_models::art_hues::hues_of_file(&hero, 3);
            assert!(!art.is_empty(), "cover {cover} has hues: {hero}");
            let want_hue = art[0];
            let glow_rgb = Colour::parse(&read(&tree, "valleyGlow", "paint")).expect("valley glow paint");
            let glow = glow_rgb.to_hsl();
            if emusen_kit_core::world::wrap_hue(glow.0 - want_hue).abs() > 2.0 {
                differences.push(format!("{backend}: cover {cover}: valleyGlow hue {:.1} where art gives {want_hue:.1}", glow.0));
            }
        }
        scene.key(LEFT, 0);
        scene.wait(500);
    }
    if let Some(folder) = std::env::var_os("EMUSEN_ECLIPSE_PICTURES") {
        std::fs::create_dir_all(&folder).unwrap();
        for (width, height) in [(1280, 800), (1920, 1200), (1920, 1080)] {
            scene.resize(width, height);
            scene.wait(500);
            let path = std::path::Path::new(&folder).join(format!("home-{width}x{height}-{backend}.png"));
            assert!(scene.grab(&path.display().to_string()), "{} is grabbed", path.display());
        }
        // Each game shown in turn: the first four covers' colours in the board's fields, then the sixth game's, which has no
        // art and so takes its console's hue.
        scene.resize(1920, 1200);
        for i in 1..GAMES.len() {
            scene.key(RIGHT, 0);
            scene.wait(500);
            let name = if i + 1 == GAMES.len() { format!("home-1920x1200-no-art-{backend}.png") } else { format!("home-1920x1200-game{i}-{backend}.png") };
            let path = std::path::Path::new(&folder).join(name);
            assert!(scene.grab(&path.display().to_string()), "{} is grabbed", path.display());
        }
        for _ in 1..GAMES.len() {
            scene.key(LEFT, 0);
            scene.wait(50);
        }
    }

    // The pad reaches tiles and search directly: Right to tile.1, Up to search, Down back to tile.1, Left to tile.0.
    scene.resize(1280, 800);
    scene.wait(200);
    let focused = |scene: &mut Scene<'_>| {
        let tree = scene.tree();
        scene.focus(&tree).map(|i| tree.nodes[i as usize].name.clone()).unwrap_or_default()
    };
    let mut walked = vec![focused(&mut scene)];
    for key in [RIGHT, UP, DOWN, LEFT] {
        scene.key(key, 0);
        scene.wait(50);
        walked.push(focused(&mut scene));
    }
    if walked != ["tile.0", "tile.1", "search", "tile.1", "tile.0"] {
        differences.push(format!("the pad walks {walked:?}"));
    }
    // A cover written again at its path, as a scrape replaces one, is read again once the library is fed: the shown game's
    // second field takes the new picture's hue, not the hue read before.
    {
        let cover = |i: usize| {
            let game = view.game(&rom(&world, GAMES[i].0, GAMES[i].1)).expect("a game of the library");
            if game.hero.is_empty() { game.cover } else { game.hero }
        };
        let shown = cover(0);
        let was = emusen_qt_models::art_hues::hues_of_file(&shown, 3);
        let other = (1..GAMES.len())
            .map(&cover)
            .find(|p| {
                let h = emusen_qt_models::art_hues::hues_of_file(p, 3);
                !h.is_empty() && !was.is_empty() && emusen_kit_core::world::wrap_hue(h[0] - was[0]).abs() > 10.0
            })
            .expect("another cover with a distinct primary hue");
        std::fs::copy(&other, &shown).expect("the cover written again");
        let now = emusen_qt_models::art_hues::hues_of_file(&shown, 3);
        assert!(!now.is_empty() && !was.is_empty() && emusen_kit_core::world::wrap_hue(now[0] - was[0]).abs() > 10.0, "the new picture's hues differ: {was:?} {now:?}");
        host::library(object(screen)).expect("Library").show(&view, "[]");
        let mut seen = f64::NAN;
        for _ in 0..40 {
            scene.wait(50);
            let tree = scene.tree();
            seen = Colour::parse(&read(&tree, "valleyGlow", "paint")).expect("valley glow paint").to_hsl().0;
            if emusen_kit_core::world::wrap_hue(seen - now[0]).abs() <= 2.0 {
                break;
            }
        }
        if emusen_kit_core::world::wrap_hue(seen - now[0]).abs() > 2.0 {
            differences.push(format!("{backend}: the cover written again keeps the hue {seen:.1} where its new picture gives {:.1}", now[0]));
        }
    }
    assert!(differences.is_empty(), "{} differences:\n{}", differences.len(), differences.join("\n"));
    scene.assert_quiet();
    // The host drops the screen and its engine and places it again, as theme-check's audit places each screen: nothing is logged.
    assert!(scene.set_property("host", "folder", ""));
    scene.wait(300);
    assert!(scene.set_property("host", "folder", &folder));
    scene.wait(300);
    assert!(scene.set_property("host", "folder", ""));
    scene.wait(300);
    scene.assert_quiet();
}
