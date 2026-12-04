//! Eclipse 2.0 pilot gallery verification and 16:10 / 16:9 screenshot capture suite on the software backend.

use crate::common::{approved_console_core, draw_covers, pick_card_rows, wait_for};
use crate::eclipse_board::{picture, read};
use crate::eclipse_resume_oracle::{open_eclipse_program_with_cores, prepare_testcore_slot0};
use core::pin::Pin;
use cxx_qt_lib::QString;
use emusen_client_fixture::scraper::RecordedScraper;
use emusen_client_fixture::{library, World};
use emusen_kit_core::input::UiButton;
use emusen_platform_client::galaxia::consts::{FILE_GAMES, MODEL_APP_SETTINGS};
use emusen_platform_client::library::Library;
use emusen_platform_client::{Lent, Platform};
use emusen_qt_models::launch_model::qobject::LaunchModel;
use emusen_qt_models::pause::{DiscFacts, Facts, SlotFact};
use emusen_qt_models::screens::qobject::Screens;
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_models::settings_model::qobject::SettingsModel;
use emusen_qt_models::tools_hub;
use emusen_qt_test::virtual_pad::Sdl;
use emusen_qt_test::{Harness, Scene};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

const PNG_1X1: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

const SHEET_MISSING: &str = "FILE \"MissingDisc.bin\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n";

fn until(scene: &mut Scene<'_>, what: &str, ms: i32, mut done: impl FnMut(&mut Scene<'_>) -> bool) {
    let mut waited = 0;
    while !done(scene) && waited < ms {
        scene.wait(50);
        waited += 50;
    }
    assert!(done(scene), "{what} within {ms} ms");
}

fn capture_16x10(scene: &mut Scene<'_>, name: &str) {
    scene.resize(1920, 1200);
    scene.wait(250);
    scene.assert_quiet();
    picture(scene, name);
}

fn capture_16x9(scene: &mut Scene<'_>, name: &str) {
    scene.resize(1920, 1080);
    scene.wait(250);
    scene.assert_quiet();
    if let Some(folder) = std::env::var_os("EMUSEN_ECLIPSE_PICTURES") {
        std::fs::create_dir_all(&folder).unwrap();
        scene.wait(250);
        let path = Path::new(&folder).join(name);
        assert!(scene.grab(&path.display().to_string()), "{} is grabbed", path.display());
    }
    scene.resize(1280, 800);
    scene.wait(200);
}

fn view_json(scene: &mut Scene<'_>) -> Value {
    serde_json::from_str(&scene.property("jobsModel", "eclipseCores")).unwrap_or(Value::Null)
}

fn setup_gallery_world(server: &RecordedScraper) -> (World, std::path::PathBuf) {
    let world = World::new("qt-app-eclipse-v2-gallery");
    let roms = world.dir("Roms");
    for sub in ["nes", "snes", "gbc", "psx", "test"] {
        std::fs::create_dir_all(roms.join(sub)).unwrap();
    }

    let nes_rom = roms.join("nes/Cobalt Harbor.nes");
    let snes_rom = roms.join("snes/Aurora Drift.sfc");
    let gbc_rom = roms.join("gbc/Lumen Garden.gbc");
    let psx_rom = roms.join("psx/Tower Set.cue");
    let test_rom = roms.join("test/Cheat Light (USA).tst");

    std::fs::write(&nes_rom, emusen_client_fixture::play::image("nes").unwrap().1).unwrap();
    let mut snes_blob = emusen_client_fixture::play::image("snes").unwrap().1;
    std::fs::write(&snes_rom, &snes_blob).unwrap();
    snes_blob[0] = 0x41;
    std::fs::write(roms.join("snes/Valley 0.sfc"), &snes_blob).unwrap();
    std::fs::write(&gbc_rom, emusen_client_fixture::play::image("gbc").unwrap().1).unwrap();
    std::fs::write(&psx_rom, SHEET_MISSING).unwrap();
    std::fs::write(&test_rom, emusen_client_fixture::image(&[1, 2, 3, 4])).unwrap();

    let media = world.dir("Home/Media");
    for (sys, title) in [("nes", "Cobalt Harbor"), ("snes", "Aurora Drift"), ("gbc", "Lumen Garden")] {
        for folder in ["covers", "screenshots", "marquees"] {
            std::fs::create_dir_all(media.join(sys).join(folder)).unwrap();
            std::fs::write(media.join(sys).join(folder).join(format!("{title}.png")), PNG_1X1).unwrap();
        }
    }

    let platform = Platform::load(library()).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = json!(roms.to_str().unwrap());
    settings["OpenEmuFallback"] = json!(false);
    settings["ScrapeVideos"] = json!(false);
    for on in ["ScrapeCovers", "ScrapeScreenshots", "ScrapeMarquees"] {
        settings[on] = json!(true);
    }
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    RecordedScraper::developer(&world.root.join("Config"));

    let sqlite = Lent::open("libsqlite3.so.0").unwrap();
    let db = Library::open(&platform, &platform.file(FILE_GAMES).unwrap(), &sqlite).unwrap();
    let aurora = snes_rom.to_string_lossy().into_owned();
    let cobalt = nes_rom.to_string_lossy().into_owned();
    db.change(&json!({ "op": "started", "path": aurora, "at": "2026-11-29T10:00:00Z" })).unwrap();
    db.change(&json!({ "op": "toggle_favourite", "path": aurora })).unwrap();
    let facts = json!({ "releasedate": "1994-03-18", "genre": "Racing", "players": "1-2", "description": "Aurora Drift is a game invented for EmuSen's tests: a night race under the northern lights, drawn here as flat colour." });
    db.change(&json!({ "op": "save_edits", "path": aurora, "changes": facts, "at": "2026-11-29T10:00:00Z" })).unwrap();
    db.change(&json!({ "op": "played", "path": aurora, "seconds": 12_000.0, "max_hours": 24 })).unwrap();
    let c1 = db.change(&json!({ "op": "create_collection", "name": "Couch co-op", "at": "2026-11-29T10:00:00Z" })).unwrap().as_i64().unwrap();
    db.change(&json!({ "op": "add_to_collection", "id": c1, "path": aurora })).unwrap();
    db.change(&json!({ "op": "add_to_collection", "id": c1, "path": cobalt })).unwrap();
    drop(db);

    let _ = server;
    (world, test_rom)
}

#[test]
fn eclipse_v2_pilot_gallery_captures_16x10_and_16x9_views() {
    std::env::set_var("TZ", "UTC");
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let server = RecordedScraper::start();
    let (world, test_rom) = setup_gallery_world(&server);
    let cores = world.dir("Cores");
    approved_console_core(&cores);

    let sdl = Sdl::open();
    let pad = sdl.attach("Wireless Controller", 0x045e, 0x028e);
    let mut harness = Harness::new();
    // Drawn covers and shots in place of the 1x1 stand-ins, so Game Selection shows a cover at its own shape.
    let media = world.dir("Home/Media");
    let art: Vec<_> = [("snes", "Aurora Drift", (300, 420)), ("nes", "Cobalt Harbor", (300, 420)), ("gbc", "Lumen Garden", (360, 360))]
        .iter()
        .enumerate()
        .flat_map(|(i, (sys, title, size))| [(media.join(sys).join("covers").join(format!("{title}.png")), *size, i, title.to_string()), (media.join(sys).join("screenshots").join(format!("{title}.png")), (512, 448), i + 3, title.to_string())])
        .collect();
    draw_covers(&mut harness, &world.root, &art, |_| {});
    let (rt, sid, _) = prepare_testcore_slot0(&world, &mut harness, &test_rom, None);
    let mut scene = open_eclipse_program_with_cores(&mut harness, 1280, 800, true, Some(&pad.id.to_string()), Some(&cores));
    assert!(scene.set_property("program", "coverStores", world.dir("Home/Media").to_str().unwrap()));
    assert!(scene.set_property("program", "scraperTest", &server.test));
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);

    let screens_ptr = scene.object("screens") as *mut Screens;
    let settings_ptr = scene.object("settingsModel") as *mut SettingsModel;
    let launch_ptr = scene.object("launch") as *mut LaunchModel;
    let session_ptr = scene.object("session") as *mut SessionModel;
    assert!(!screens_ptr.is_null() && !settings_ptr.is_null() && !launch_ptr.is_null() && !session_ptr.is_null());

    // 1. v2-library-consoles (1920x1200): the Library section opens Console Selection
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.open_section(&QString::from("library"));
    wait_for(&mut scene, "screens", "shown", "Consoles", 3000);
    scene.wait(200);
    assert_eq!(scene.property("screens", "shown"), "Consoles");
    capture_16x10(&mut scene, "v2-library-consoles.png");
    capture_16x9(&mut scene, "v2-library-consoles-16x9.png");

    // 1b. v2-library-games (16:10 + 16:9): Super Nintendo's Game Selection, Aurora Drift focused
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.open(&QString::from("snes"));
    wait_for(&mut scene, "screens", "shown", "Grid", 3000);
    wait_for(&mut scene, "gamesTitle", "text", "Aurora Drift", 3000);
    scene.wait(300);
    capture_16x10(&mut scene, "v2-library-games.png");
    capture_16x9(&mut scene, "v2-library-games-16x9.png");
    let venus = read(&scene.tree(), "gamesBackdrop", "accentColor").to_lowercase();
    assert_eq!(venus, "#e8b34b", "Super Nintendo's Game Selection glows in its core Venus's gold");
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.back();
    wait_for(&mut scene, "screens", "shown", "Consoles", 3000);

    // 1c. Game Boy Color's and the NES's Game Selection: each system's own glow, not Super Nintendo's.
    for (console, title, picture) in [("gbc", "Lumen Garden", "v2-library-games-gbc.png"), ("nes", "Cobalt Harbor", "v2-library-games-nes.png")] {
        unsafe { Pin::new_unchecked(&mut *screens_ptr) }.open(&QString::from(console));
        wait_for(&mut scene, "screens", "shown", "Grid", 3000);
        wait_for(&mut scene, "gamesTitle", "text", title, 3000);
        scene.wait(300);
        let glow = read(&scene.tree(), "gamesBackdrop", "accentColor").to_lowercase();
        assert_ne!(glow, venus, "{console}'s Game Selection glows in its own system's colour");
        capture_16x10(&mut scene, picture);
        unsafe { Pin::new_unchecked(&mut *screens_ptr) }.back();
        wait_for(&mut scene, "screens", "shown", "Consoles", 3000);
    }

    // 2. v2-collections (1920x1200)
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.open_section(&QString::from("collections"));
    wait_for(&mut scene, "screens", "shown", "Collections", 3000);
    scene.wait(200);
    assert_eq!(scene.property("screens", "shown"), "Collections");
    capture_16x10(&mut scene, "v2-collections.png");

    // 3. v2-tools-hub (1920x1200) inside Settings & Tools -> Tools tab
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.open_section(&QString::from("settings"));
    wait_for(&mut scene, "screens", "shown", "Settings", 3000);
    wait_for(&mut scene, "theme", "settings", "true", 3000);
    assert!(scene.set_property("settingsModel", "section", "6"));
    scene.wait(200);
    assert_eq!(unsafe { &*settings_ptr }.view().page_key(), "tools");
    assert_eq!(scene.property("toolsQuickActions", "visible"), "true");
    capture_16x10(&mut scene, "v2-tools-hub.png");

    // 4. Settings -> Controllers: v2-ctrl-mapping (16:10 + 16:9), v2-ctrl-players (16:10), v2-ctrl-tester (16:10)
    assert!(scene.set_property("settingsModel", "section", "0"));
    scene.wait(120);
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.choose(1);
    wait_for(&mut scene, "settingsEclipseBindings", "active", "true", 3000);
    assert_eq!(scene.property("ctrlMappingView", "visible"), "true");
    capture_16x10(&mut scene, "v2-ctrl-mapping.png");
    capture_16x9(&mut scene, "v2-ctrl-mapping-16x9.png");

    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.binding_set_sub(&QString::from("players"));
    scene.wait(120);
    assert_eq!(scene.property("ctrlPlayersView", "visible"), "true");
    capture_16x10(&mut scene, "v2-ctrl-players.png");

    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.binding_set_sub(&QString::from("tester"));
    scene.wait(120);
    assert_eq!(scene.property("ctrlTesterView", "visible"), "true");
    capture_16x10(&mut scene, "v2-ctrl-tester.png");

    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.back();
    wait_for(&mut scene, "settingsEclipseBindings", "active", "false", 3000);

    // 5. v2-tool-memory-cards (1920x1200)
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.open_saves_workbench();
    wait_for(&mut scene, "settingsEclipseSaves", "active", "true", 3000);
    assert_eq!(scene.property("savesColDrawer", "visible"), "true");
    capture_16x10(&mut scene, "v2-tool-memory-cards.png");
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.saves_close();
    wait_for(&mut scene, "settingsEclipseSaves", "active", "false", 3000);

    // 6. v2-tool-themes (1920x1200)
    assert_eq!(scene.property("screens", "shown"), "Settings");
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.act(&QString::from("themes"));
    wait_for(&mut scene, "screens", "shown", "Themes", 3000);
    scene.wait(250);
    assert_eq!(scene.property("screens", "shown"), "Themes");
    assert_eq!(scene.property("themesEclipseWorkbench", "visible"), "true");
    assert_eq!(read(&scene.tree(), "themesWorkbenchTitle", "text"), "Themes & ES-DE");
    capture_16x10(&mut scene, "v2-tool-themes.png");
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.back();
    wait_for(&mut scene, "screens", "shown", "Settings", 3000);
    assert_eq!(scene.property("screens", "shown"), "Settings");
    scene.wait(120);

    // 7. v2-shaders-16x9 (1920x1080)
    assert!(tools_hub::open_tools_settings("shaders", unsafe { Pin::new_unchecked(&mut *settings_ptr) }).is_some());
    wait_for(&mut scene, "settingsModel", "shadersShown", "true", 3000);
    scene.wait(200);
    assert_eq!(scene.property("settingsModel", "shadersShown"), "true");
    capture_16x9(&mut scene, "v2-shaders-16x9.png");
    unsafe { Pin::new_unchecked(&mut *settings_ptr) }.back();
    wait_for(&mut scene, "settingsModel", "shadersShown", "false", 3000);

    // Return to Home for tool workbenches and marquee.
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.open_section(&QString::from("home"));
    wait_for(&mut scene, "screens", "shown", "Home", 3000);
    scene.wait(150);

    // 8. v2-tool-packages (1920x1200)
    pick_card_rows(&mut scene, &["Tools", "Packages"]);
    wait_for(&mut scene, "screens", "shown", "Tool", 4000);
    wait_for(&mut scene, "jobsModel", "title", "Packages", 4000);
    wait_for(&mut scene, "jobsModel", "busy", "false", 10000);
    scene.wait(150);
    assert_eq!(scene.property("jobsModel", "title"), "Packages");
    capture_16x10(&mut scene, "v2-tool-packages.png");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);

    // 9. v2-tool-compressed-chd (1920x1200)
    pick_card_rows(&mut scene, &["Tools", "Compressed Discs"]);
    wait_for(&mut scene, "jobsModel", "eclipseScreen", "9", 4000);
    wait_for(&mut scene, "jobsModel", "busy", "false", 10000);
    scene.wait(150);
    assert_eq!(scene.property("jobsModel", "eclipseScreen"), "9");
    capture_16x10(&mut scene, "v2-tool-compressed-chd.png");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);

    // 10. v2-scraper-live (1920x1200 + 1920x1080)
    pick_card_rows(&mut scene, &["Tools", "Scraper"]);
    wait_for(&mut scene, "jobsModel", "eclipseScreen", "2", 4000);
    scene.wait(200);
    // Mark all games without art via List card, then start live scrape run.
    scene.pad(UiButton::Options);
    wait_for(&mut scene, "jobsModel", "cardOpen", "true", 2000);
    scene.wait(250);
    scene.pad(UiButton::Down);
    scene.wait(80);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "jobsModel", "cardOpen", "false", 2000);
    scene.wait(120);
    scene.pad(UiButton::Menu);
    until(&mut scene, "scraper confirm dialog", 2000, |s| s.property("jobsModel", "asking") == "true");
    wait_for(&mut scene, "jobsQuestion", "opened", "true", 3000);
    scene.wait(250);
    scene.pad(UiButton::Right);
    scene.wait(120);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "jobsModel", "asking", "false", 2000);
    until(&mut scene, "live scrape monitor card visible", 10000, |s| view_json(s)["monitor"]["shown"] == true);
    assert_eq!(scene.property("jobsModel", "eclipseScreen"), "2");
    capture_16x10(&mut scene, "v2-scraper-live.png");
    capture_16x9(&mut scene, "v2-scraper-live-16x9.png");
    wait_for(&mut scene, "jobsModel", "busy", "false", 45000);
    if let Some(cancel_idx) = scene.tree().find_named("monitorCancelBtn") {
        let n = &scene.tree().nodes[cancel_idx as usize];
        scene.click(n.x + n.w / 2.0, n.y + n.h / 2.0);
        scene.wait(120);
    }
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);

    // 11. v2-rewind-window (16:10 + 16:9) & 12. v2-cheat-search (16:10 + 16:9)
    unsafe { Pin::new_unchecked(&mut *session_ptr) }.attach_resume_test_session(rt, sid, &test_rom.to_string_lossy());
    wait_for(&mut scene, "session", "resumeAsked", "true", 2000);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "screens", "shown", "Game", 5000);
    wait_for(&mut scene, "session", "resumeAsked", "false", 5000);
    wait_for(&mut scene, "game", "activeFocus", "true", 5000);
    scene.wait(120);

    scene.pad(UiButton::Guide);
    wait_for(&mut scene, "screens", "shown", "Pause", 5000);
    wait_for(&mut scene, "cardCanvas", "slide", "0", 3000);
    let rewind_facts = Facts {
        path: test_rom.to_string_lossy().into_owned(),
        system: "test".into(),
        slot: 1,
        speed: 100,
        rewind_seconds: 2.0,
        held: vec![1000, 1030, 1060, 1090],
        now: 1120,
        hz: 60.0,
        slots: vec![SlotFact { slot: 1, exists: true, when: "8:40 PM".into(), ..SlotFact::default() }],
        slot_when: BTreeMap::new(),
        discs: DiscFacts::default(),
        active_shader: "Serenity CRT".into(),
        active_core: "TestCore".into(),
        ..Facts::default()
    };
    assert!(scene.set_property("pause", "facts", &rewind_facts.to_json()));
    scene.wait(120);

    for _ in 0..3 {
        scene.pad(UiButton::Down);
    }
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "pause", "rewindWindowOpen", "true", 3000);
    scene.wait(120);
    assert_eq!(scene.property("pause", "rewindWindowOpen"), "true");
    capture_16x10(&mut scene, "v2-rewind-window.png");
    capture_16x9(&mut scene, "v2-rewind-window-16x9.png");

    scene.pad(UiButton::Back);
    wait_for(&mut scene, "pause", "rewindWindowOpen", "false", 3000);
    scene.wait(120);

    scene.pad(UiButton::Down);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "cheatSearch", "shown", "true", 3000);
    scene.wait(120);
    assert_eq!(scene.property("cheatSearch", "shown"), "true");
    capture_16x10(&mut scene, "v2-cheat-search.png");
    capture_16x9(&mut scene, "v2-cheat-search-16x9.png");

    scene.pad(UiButton::Back);
    wait_for(&mut scene, "cheatSearch", "shown", "false", 3000);
    unsafe { Pin::new_unchecked(&mut *session_ptr) }.close();
    wait_for(&mut scene, "session", "running", "false", 5000);
    unsafe { Pin::new_unchecked(&mut *screens_ptr) }.open_section(&QString::from("home"));
    wait_for(&mut scene, "screens", "shown", "Home", 3000);
    scene.wait(120);

    // 13. v2-launch-marquee (1920x1200)
    assert!(scene.set_property("program", "launchMarquee", "true"));
    unsafe { Pin::new_unchecked(&mut *launch_ptr) }.begin_marquee(
        &QString::from("/roms/psx/Tower Set.cue"),
        &QString::from("Tower Set"),
        &QString::from("PlayStation"),
        6,
        &QString::from("Diamond"),
        &QString::from("Cycle"),
        &QString::from("Serenity CRT"),
        &QString::from("Auto-Resume"),
        &QString::from(""),
        &QString::from(""),
        false,
    );
    wait_for(&mut scene, "launchMarquee", "visible", "true", 2000);
    unsafe { Pin::new_unchecked(&mut *launch_ptr) }.tick_marquee(300);
    scene.wait(80);
    assert_eq!(scene.property("launchMarqueeTitle", "text"), "Tower Set");
    capture_16x10(&mut scene, "v2-launch-marquee.png");
    unsafe { Pin::new_unchecked(&mut *launch_ptr) }.cancel_marquee();
    wait_for(&mut scene, "launchMarquee", "visible", "false", 2000);
    assert!(scene.set_property("program", "launchMarquee", "false"));

    sdl.detach(pad);
}
