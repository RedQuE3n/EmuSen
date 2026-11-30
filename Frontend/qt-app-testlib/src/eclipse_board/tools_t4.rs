//! Shared oracle for Eclipse Scraper (#66), Scrape Status (#67), and Library Manager (#68).
#![allow(dead_code)]

use crate::common::wait_for;
use crate::eclipse_board::{glyphs_in, painted, picture, read, words_under};
use emusen_client_fixture::scraper::RecordedScraper;
use emusen_client_fixture::{library, World};
use emusen_kit_core::input::UiButton;
use emusen_platform_client::galaxia::consts::MODEL_APP_SETTINGS;
use emusen_platform_client::Platform;
use emusen_qt::MAIN_URL;
use emusen_qt_test::harness::SIZES;
use emusen_qt_test::{Harness, Scene};
use serde_json::{json, Value};

const ECLIPSE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/eclipse");
const TABLE_SCRAPER: &str = include_str!("../../../qt-app/tests/eclipse/scraper.tsv");
const TABLE_STATUS: &str = include_str!("../../../qt-app/tests/eclipse/scrape_status.tsv");
const TABLE_LIBRARY: &str = include_str!("../../../qt-app/tests/eclipse/library_manager.tsv");

const SHEET_MISSING: &str = "FILE \"MissingDisc.bin\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n";
const PNG_1X1: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn midnight() -> i64 {
    emusen_qt_models::words::now().div_euclid(86_400) * 86_400
}

fn until(scene: &mut Scene<'_>, what: &str, ms: i32, mut done: impl FnMut(&mut Scene<'_>) -> bool) {
    let mut waited = 0;
    while !done(scene) && waited < ms {
        scene.wait(50);
        waited += 50;
    }
    assert!(done(scene), "{what} within {ms} ms (eclipseScreen={})", scene.property("jobsModel", "eclipseScreen"));
}

fn focused_name(scene: &mut Scene<'_>) -> String {
    let tree = scene.tree();
    scene.focus(&tree).map(|i| tree.nodes[i as usize].name.clone()).unwrap_or_default()
}

fn click_named(scene: &mut Scene<'_>, name: &str) {
    let tree = scene.tree();
    let i = tree.find_named(name).unwrap_or_else(|| panic!("{name} not found in tree"));
    let n = &tree.nodes[i as usize];
    scene.click(n.x + n.w / 2.0, n.y + n.h / 2.0);
}

fn confirm_question(scene: &mut Scene<'_>, step: &str) {
    until(scene, &format!("{step}: jobsModel.asking == true"), 2000, |s| s.property("jobsModel", "asking") == "true");
    wait_for(scene, "jobsQuestion", "opened", "true", 3000);
    scene.wait(300);
    scene.pad(UiButton::Right);
    scene.wait(150);
    scene.pad(UiButton::Accept);
    wait_for(scene, "jobsModel", "asking", "false", 2000);
    wait_for(scene, "jobsQuestion", "opened", "false", 2000);
    scene.wait(250);
}

fn open_eclipse_tool(scene: &mut Scene<'_>, want_tool: &str) {
    crate::common::pick_card_rows(scene, &["Tools", want_tool]);
    wait_for(scene, "screens", "shown", "Tool", 4000);
    wait_for(scene, "jobsModel", "title", want_tool, 4000);
    scene.wait(200);
}

fn freeze_header(scene: &mut Scene<'_>) {
    assert!(scene.set_property("clock", "now", &(midnight() + 21 * 3600 + 41 * 60).to_string()));
    assert!(scene.set_property("jobs", "battery", "82"));
    assert!(scene.set_property("jobs", "clockText", "9:41 PM"));
    scene.wait(200);
}

fn hold_board(scene: &mut Scene<'_>, tag: &str, must_show: &[&str], words: &[(&str, &str, bool)], glyphs: &[&str], help_name: &str, help_words: &[&str], differences: &mut Vec<String>) {
    for (width, height) in SIZES {
        scene.resize(width, height);
        scene.wait(200);
        let tree = scene.tree();
        let at = format!("{tag} {width}x{height}");
        for name in must_show {
            assert_eq!(
                tree.nodes.iter().any(|n| n.name == *name && n.visible),
                true,
                "{at}: Eclipse 2.0 element {name} must be visible"
            );
        }
        for (name, want, upper) in words {
            let have = read(&tree, name, "text");
            let drawn = if *upper { have.to_uppercase() } else { have };
            assert_eq!(drawn, *want, "{at}: {name}");
        }
        let line = words_under(&tree, help_name);
        assert_eq!(line, help_words, "{at}: {help_name} words");
        let seen_glyphs = glyphs_in(&tree, help_name);
        assert_eq!(seen_glyphs, glyphs, "{at}: {help_name} glyphs");
    }
    let _ = differences;
    scene.resize(1280, 800);
    scene.wait(200);
}

fn setup_world(tag: &str, server: &RecordedScraper) -> World {
    let world = World::new(tag);
    let roms = world.dir("Roms");
    let nes = roms.join("nes");
    let gbc = roms.join("gbc");
    let snes = roms.join("snes");
    let psx = roms.join("psx");
    std::fs::create_dir_all(&nes).unwrap();
    std::fs::create_dir_all(&gbc).unwrap();
    std::fs::create_dir_all(&snes).unwrap();
    std::fs::create_dir_all(&psx).unwrap();

    std::fs::write(nes.join("Cobalt Harbor.nes"), emusen_client_fixture::play::image("nes").unwrap().1).unwrap();
    std::fs::write(gbc.join("Lumen Garden.gbc"), emusen_client_fixture::play::image("gbc").unwrap().1).unwrap();
    let mut blob = emusen_client_fixture::play::image("snes").unwrap().1;
    std::fs::write(snes.join("Starlight Drift (USA).sfc"), &blob).unwrap();
    std::fs::write(snes.join("Starlight Drift (Copy).sfc"), &blob).unwrap();
    blob[0] ^= 0x01;
    std::fs::write(snes.join("Starlight Drift (Europe).sfc"), &blob).unwrap();
    for i in 0..8 {
        blob[0] = 0x50 + i;
        std::fs::write(snes.join(format!("Valley {i}.sfc")), &blob).unwrap();
    }
    std::fs::write(psx.join("Tower Set (Disc 2).cue"), SHEET_MISSING).unwrap();

    let media = world.dir("Home/Media");
    for folder in ["covers", "screenshots", "marquees", "titlescreens", "miximages"] {
        std::fs::create_dir_all(media.join("nes").join(folder)).unwrap();
        std::fs::write(media.join("nes").join(folder).join("Cobalt Harbor.png"), PNG_1X1).unwrap();
    }
    std::fs::create_dir_all(media.join("nes/manuals")).unwrap();
    std::fs::write(media.join("nes/manuals/Cobalt Harbor.pdf"), b"%PDF-1.4\n%%EOF\n").unwrap();
    for folder in ["covers", "screenshots", "marquees"] {
        std::fs::create_dir_all(media.join("gbc").join(folder)).unwrap();
        std::fs::write(media.join("gbc").join(folder).join("Lumen Garden.png"), PNG_1X1).unwrap();
    }

    let platform = Platform::load(library()).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = json!(roms.to_str().unwrap());
    settings["OpenEmuFallback"] = json!(false);
    settings["ScrapeVideos"] = json!(false);
    for on in ["ScrapeCovers", "ScrapeScreenshots", "ScrapeMarquees", "ScrapeTitleScreens", "ScrapeMiximages", "ScrapeManuals"] {
        settings[on] = json!(true);
    }
    for off in ["ScrapeBackcovers", "Scrape3dboxes", "ScrapePhysicalmedia", "ScrapeFanart"] {
        settings[off] = json!(false);
    }
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    RecordedScraper::developer(&world.root.join("Config"));
    let _ = server;
    world
}

fn view_json(scene: &mut Scene<'_>) -> Value {
    serde_json::from_str(&scene.property("jobsModel", "eclipseCores")).unwrap_or(Value::Null)
}

pub fn tools_t4(backend: &str) {
    std::env::set_var("TZ", "UTC");
    let server = RecordedScraper::start();
    let world = setup_world(&format!("qt-app-eclipse-tools-t4-{backend}"), &server);
    let mut harness = Harness::new();
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "coverStores", world.dir("Home/Media").to_str().unwrap()));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    assert!(scene.set_property("program", "scraperTest", &server.test));
    assert!(scene.set_property("program", "theme", &std::fs::canonicalize(ECLIPSE).unwrap().display().to_string()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    let mut differences = Vec::new();

    // 1. Open Scraper (#66) via Home card -> Tools -> Scraper, check board, mark, toggles, filters, cards, then start run -> #67.
    open_eclipse_tool(&mut scene, "Scraper");
    wait_for(&mut scene, "jobsModel", "eclipseScreen", "2", 3000);
    freeze_header(&mut scene);

    // Focus row 1 (Lumen Garden, Game Boy Advance) and mark it so #66 matches board states cleanly.
    scene.pad(UiButton::Down);
    scene.wait(150);
    scene.pad(UiButton::Accept);
    scene.wait(150);
    let v66 = view_json(&mut scene);
    assert!(v66["rows"].as_array().is_some_and(|r| r.len() >= 2), "scraper populated rows");
    assert_eq!(v66["aside"]["title"], "Lumen Garden");
    assert!(v66["markBarText"].as_str().unwrap_or("").starts_with("1 game marked to scrape"));

    hold_board(
        &mut scene,
        "scraper",
        &[
            "scrapeTopControls",
            "scrapeTopEnabled",
            "scrapeProviderPill",
            "scrapeOpenEmuPill",
            "scrapeThreadsPill",
            "scrapeAllBtn",
            "scrapeFilteredBtn",
            "scraperSystemsRail",
            "scrapeStatusFilterBar",
            "scrapeRightTabs",
            "scrapeTabMedia",
            "scrapeTabAccount",
            "scrapeTabLog",
            "scrapeMediaTabPanel",
            "scrapeActiveRules",
        ],
        &[
            ("trailWords.0", "Tools", false),
            ("trailWords.1", "Scraper", false),
            ("battery", "82%", false),
            ("clock", "9:41 PM", false),
            ("filterWords.all", "All", false),
            ("asideHeading", "Lumen Garden", false),
            ("asideConsole", "Console: Game Boy Color", false),
            ("mediaLabel.0", "Cover", false),
            ("markToggleWords.0", "Videos · Off", false),
            ("markToggleWords.1", "Overwrite · Off", false),
        ],
        &["A", "B", "LB", "X", "VIEW", "MENU"],
        "scraperHelp",
        &["Mark", "Back", "Console", "More", "List", "Apply…"],
        &mut differences,
    );
    {
        let tree = scene.tree();
        let placed = crate::eclipse_board::boxes(&tree, 1.0);
        let rail = placed.get("scraperSystemsRail").expect("scraperSystemsRail placed");
        assert!(rail.h > rail.w, "Scraper Systems rail is a vertical sidebar (w={}, h={})", rail.w, rail.h);
        assert!(rail.x < 100.0, "Scraper Systems rail sits on the left edge (x={})", rail.x);
        assert_eq!(
            tree.nodes.iter().any(|n| n.name == "toolTitle" && n.visible),
            false,
            "Scraper 3-pane workbench omits oversized hero title"
        );
    }
    picture(&mut scene, &format!("scraper-1920x1200-{backend}.png"));

    // Pointer click on Videos & Overwrite toggle pills flips state live.
    click_named(&mut scene, "markToggle.0");
    until(&mut scene, "Videos toggle flipped On", 2000, |s| read(&s.tree(), "markToggleWords.0", "text") == "Videos · On");
    click_named(&mut scene, "markToggle.1");
    until(&mut scene, "Overwrite toggle flipped On", 2000, |s| read(&s.tree(), "markToggleWords.1", "text") == "Overwrite · On");
    click_named(&mut scene, "markToggle.0");
    click_named(&mut scene, "markToggle.1");
    until(&mut scene, "toggles restored Off", 2000, |s| read(&s.tree(), "markToggleWords.0", "text") == "Videos · Off");

    // LB/RB filter stepping and X More / SELECT List cards.
    scene.pad(UiButton::PageDown);
    scene.wait(150);
    assert_ne!(view_json(&mut scene)["filters"][0]["active"], true, "RB steps past All");
    scene.pad(UiButton::PageUp);
    scene.wait(150);
    assert_eq!(view_json(&mut scene)["filters"][0]["active"], true, "LB steps back to All");

    scene.pad(UiButton::Screensaver);
    wait_for(&mut scene, "jobsModel", "cardOpen", "true", 2000);
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "jobsModel", "cardOpen", "false", 2000);

    // Clear single mark and mark games without art via List card so >4 games enter #67.
    scene.pad(UiButton::Options);
    wait_for(&mut scene, "jobsModel", "cardOpen", "true", 2000);
    scene.wait(300);
    scene.pad(UiButton::Down);
    scene.wait(100);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "jobsModel", "cardOpen", "false", 2000);
    scene.wait(150);

    // 2. Apply -> confirm #14 -> inline live monitor card on Scraper (#66, stays on eclipseScreen=2).
    scene.pad(UiButton::Menu);
    confirm_question(&mut scene, "scraper apply");
    wait_for(&mut scene, "jobsModel", "eclipseScreen", "2", 3000);
    until(&mut scene, "inline monitor visible with active run", 10000, |s| {
        let v = view_json(s);
        v["monitor"]["shown"] == true && painted(&s.tree(), "scrapeMonitorCard").is_some()
    });
    until(&mut scene, "live monitor progress, pool wording, and recent results", 30000, |s| {
        let v = view_json(s);
        v["monitor"]["done"].as_u64().unwrap_or(0) >= 1
            && v["monitor"]["total"].as_u64().unwrap_or(0) > 0
            && v["monitor"]["recentLines"].as_array().is_some_and(|r| !r.is_empty())
    });
    assert_eq!(scene.property("jobsModel", "eclipseScreen"), "2", "Scraper stays inline during active run");
    assert!(painted(&scene.tree(), "monitorHeading").is_some());
    assert!(painted(&scene.tree(), "monitorDoneBadge").is_some());
    assert!(painted(&scene.tree(), "monitorRemainingBadge").is_some());
    assert!(painted(&scene.tree(), "monitorWorkersBadge").is_some());
    assert!(read(&scene.tree(), "monitorWorkersBadge", "text").contains("pool up to"));
    assert!(painted(&scene.tree(), "monitorCountsLine").is_some());
    assert!(painted(&scene.tree(), "monitorPaceLine").is_some());
    // Controller Up reaches monitor Pause/Resume zone, toggles Pause -> Resume -> Pause, Down returns to filters.
    for _ in 0..4 {
        if scene.property("jobsModel", "eclipseFocusedZone") == "3" {
            break;
        }
        scene.pad(UiButton::Up);
        scene.wait(80);
    }
    assert_eq!(scene.property("jobsModel", "eclipseFocusedZone"), "3");
    scene.pad(UiButton::Accept);
    until(&mut scene, "Pause -> Resume via pad", 4000, |s| read(&s.tree(), "monitorPauseWords", "text") == "Resume");
    scene.pad(UiButton::Accept);
    until(&mut scene, "Resume -> Pause via pad", 4000, |s| read(&s.tree(), "monitorPauseWords", "text") == "Pause");
    scene.pad(UiButton::Down);
    wait_for(&mut scene, "jobsModel", "busy", "false", 45000);
    until(&mut scene, "monitor offers Clear after completion", 4000, |s| read(&s.tree(), "monitorCancelWords", "text") == "Clear");
    click_named(&mut scene, "monitorCancelBtn");
    until(&mut scene, "Clear hides inline monitor", 2000, |s| view_json(s)["monitor"]["shown"] == false);
    assert_eq!(painted(&scene.tree(), "scrapeMonitorCard"), None);

    // Return to Home before opening Library Manager (#68).
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);

    // 3. Open Library Manager (#68) via Home card -> Tools -> Library Manager.
    open_eclipse_tool(&mut scene, "Library Manager");
    wait_for(&mut scene, "jobsModel", "eclipseScreen", "4", 3000);
    wait_for(&mut scene, "jobsModel", "busy", "false", 15000);
    freeze_header(&mut scene);

    // Move to row 2 (focused) for #68 board assertion across all 5 gate sizes.
    scene.pad(UiButton::Down);
    scene.wait(100);
    scene.pad(UiButton::Down);
    scene.wait(100);
    hold_board(
        &mut scene,
        "library_manager",
        &[
            "libraryTopActionBar",
            "libCheckEveryDumpBtn",
            "libFindDupsBtn",
            "libScanNewBtn",
            "libSortBtn",
            "libConsoleFilterBar",
            "libInspectorActionsCard",
            "libInspectorHideBtn",
        ],
        &[
            ("trailWords.0", "Tools", false),
            ("trailWords.1", "Library Manager", false),
            ("battery", "82%", false),
            ("clock", "9:41 PM", false),
            ("filterWords.all", "All", false),
            ("filterWords.same_dump", "Same Dump", false),
            ("asideContractHeading", "Read-only library guarantee", false),
        ],
        &["A", "X", "LB", "VIEW", "MENU", "B"],
        "libraryHelp",
        &["Hide…", "Mark", "Filter", "Sort & jobs", "Apply marked…", "Back"],
        &mut differences,
    );
    {
        let tree = scene.tree();
        let placed = crate::eclipse_board::boxes(&tree, 1.0);
        let rail = placed.get("libConsoleFilterBar").expect("libConsoleFilterBar placed");
        assert!(rail.h > rail.w, "Library Manager Systems rail is a vertical sidebar (w={}, h={})", rail.w, rail.h);
        assert!(rail.x < 100.0, "Library Manager Systems rail sits on the left edge (x={})", rail.x);
        assert_eq!(
            tree.nodes.iter().any(|n| n.name == "toolTitle" && n.visible),
            false,
            "Library Manager 3-pane workbench omits oversized hero title"
        );
    }
    picture(&mut scene, &format!("library_manager-1920x1200-{backend}.png"));

    // Verify findings filter pills, A Hide… -> games.db hide + Show Again…, and X More mark + START Apply… batch.
    scene.pad(UiButton::PageDown);
    scene.wait(120);
    assert_eq!(view_json(&mut scene)["filters"][1]["active"], true, "RB activates Same Dump filter");
    scene.pad(UiButton::PageDown);
    scene.wait(120);
    assert_eq!(view_json(&mut scene)["filters"][2]["active"], true, "RB activates Same Game filter");
    scene.pad(UiButton::PageDown);
    scene.wait(120);
    assert_eq!(view_json(&mut scene)["filters"][3]["active"], true, "RB activates Broken or Suspect filter");
    assert!(view_json(&mut scene)["rows"].as_array().is_some_and(|r| !r.is_empty()), "broken filter shows failed disc cue");

    // A Hide… -> confirms and marks row hidden in games.db.
    scene.pad(UiButton::Accept);
    confirm_question(&mut scene, "lib hide");
    until(&mut scene, "row becomes hidden", 2000, |s| view_json(s)["rows"][0]["cells"][5] == "hidden");

    // A Show again… -> confirms and removes hidden in games.db.
    scene.pad(UiButton::Accept);
    confirm_question(&mut scene, "lib unhide");
    until(&mut scene, "row unhidden", 2000, |s| view_json(s)["rows"][0]["cells"][5] == "");

    // Switch back to All, mark via X More, and batch apply via START Apply….
    click_named(&mut scene, "filterPill.all");
    scene.wait(150);
    scene.pad(UiButton::Screensaver);
    wait_for(&mut scene, "jobsModel", "cardOpen", "true", 2000);
    scene.wait(300);
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "jobsModel", "cardOpen", "false", 2000);
    until(&mut scene, "mark bar shows 1 to hide", 2000, |s| {
        view_json(s)["markBarText"].as_str().unwrap_or("").starts_with("1 to hide")
    });
    scene.pad(UiButton::Menu);
    confirm_question(&mut scene, "lib batch apply");
    until(&mut scene, "batch apply hides game and clears marks", 2000, |s| {
        let v = view_json(s);
        v["markBarText"].as_str().unwrap_or("").starts_with("Nothing marked") && v["rows"][0]["cells"][5] == "hidden"
    });

    // 4. Open Compressed Discs (CHD, eclipseScreen === 9) and verify Eclipse 2.0 Pilot workbench controls.
    wait_for(&mut scene, "libraryEclipse", "sheetOpen", "false", 2000);
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);
    open_eclipse_tool(&mut scene, "Compressed Discs");
    wait_for(&mut scene, "jobsModel", "eclipseScreen", "9", 3000);
    wait_for(&mut scene, "jobsModel", "busy", "false", 15000);
    freeze_header(&mut scene);
    let chd_tree = scene.tree();
    for must_show in [
        "chdTopBar",
        "chdCodecToggle",
        "chdDestToggle",
        "chdFreeSpaceBadge",
        "chdVerifyAllBtn",
        "chdConvertQueueBtn",
        "chdConsoleBar",
        "chdVerifyCard",
        "chdCmdPreview",
        "chdSavingsBanner",
        "chdOpenFolderBtn",
    ] {
        assert_eq!(
            chd_tree.nodes.iter().any(|n| n.name == must_show && n.visible),
            true,
            "Compressed Discs element {must_show} must be visible"
        );
    }
    assert_eq!(view_json(&mut scene)["compressed"]["codec"], "best");
    click_named(&mut scene, "chdCodecToggle");
    until(&mut scene, "codec toggled to fast", 2000, |s| view_json(s)["compressed"]["codec"] == "fast");
    assert_eq!(view_json(&mut scene)["compressed"]["dest"], "compressed");
    click_named(&mut scene, "chdDestToggle");
    until(&mut scene, "dest toggled to packages", 2000, |s| view_json(s)["compressed"]["dest"] == "packages");

    assert!(painted(&scene.tree(), "backdropGround").is_some());
    assert!(differences.is_empty(), "{} differences:\n{}", differences.len(), differences.join("\n"));
}
