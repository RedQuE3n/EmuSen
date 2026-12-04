//! Eclipse 2.0 Themes workbench software test: Settings navigation, 3-zone controller, catalog, modal, and zip install.

use crate::common::{draw_covers, wait_for};
use crate::eclipse_pad::{focused, press};
use crate::eclipse_settings_oracle::{at, settle};
use cxx_qt_lib::{QString, QVariant};
use emusen_client_fixture::{library, World};
use emusen_kit_core::input::{PadControl, UiButton};
use emusen_platform_client::galaxia::consts::{DIR_THEMES, MODEL_APP_SETTINGS};
use emusen_platform_client::Platform;
use emusen_qt::MAIN_URL;
use emusen_qt_models::themes;
use emusen_qt_test::virtual_pad::Sdl;
use emusen_qt_test::{Harness, Scene};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn until(scene: &mut Scene<'_>, what: &str, ms: i32, mut pred: impl FnMut(&mut Scene<'_>) -> bool) {
    let mut waited = 0;
    while !pred(scene) && waited < ms {
        scene.wait(50);
        waited += 50;
    }
    assert!(pred(scene), "{what} within {ms} ms");
}

fn wb_json(scene: &mut Scene<'_>) -> Value {
    serde_json::from_str(&scene.property("themesModel", "workbenchJson")).unwrap_or(Value::Null)
}

fn make_esde_zip() -> Vec<u8> {
    let caps = b"<themeCapabilities><themeName>Aurora ES-DE</themeName>\
        <variant name=\"carousel\"><label>Carousel</label><selectable>true</selectable></variant>\
        <variant name=\"grid\"><label>Grid</label><selectable>true</selectable></variant>\
        <colorScheme name=\"dark\"><label>Dark</label></colorScheme>\
        <colorScheme name=\"light\"><label>Light</label></colorScheme>\
        <aspectRatio>16:10</aspectRatio><aspectRatio>16:9</aspectRatio>\
        <fontSize>medium</fontSize><fontSize>large</fontSize>\
        <language>en_US</language></themeCapabilities>";
    let xml = b"<theme><view name=\"system, gamelist\"><text name=\"t\"><text>Aurora</text></text></view></theme>";
    themes::pack_stored_zip(&[("aurora-es-de-abc1234/capabilities.xml", caps), ("aurora-es-de-abc1234/theme.xml", xml)])
}

fn write_esde_fixture(themes_dir: &Path, folder_id: &str, display_name: &str, tiny_png: &[u8]) -> std::path::PathBuf {
    let dir = themes_dir.join(folder_id);
    std::fs::create_dir_all(dir.join("_inc/images")).unwrap();
    let caps = format!(
        "<themeCapabilities><themeName>{display_name}</themeName>\
         <variant name=\"carousel\"><label>Carousel</label><selectable>true</selectable></variant>\
         <colorScheme name=\"dark\"><label>Dark</label></colorScheme>\
         <aspectRatio>16:10</aspectRatio><language>en_US</language></themeCapabilities>"
    );
    let xml = format!("<theme><view name=\"system, gamelist\"><text name=\"t\"><text>{display_name}</text></text></view></theme>");
    std::fs::write(dir.join("capabilities.xml"), caps).unwrap();
    std::fs::write(dir.join("theme.xml"), xml).unwrap();
    std::fs::write(dir.join("_inc/images/space.png"), tiny_png).unwrap();
    std::fs::write(dir.join("_inc/images/shadow.png"), tiny_png).unwrap();
    dir
}

fn grid_content_y(scene: &mut Scene<'_>) -> f64 {
    scene.property("themesCardGrid", "contentY").parse::<f64>().unwrap_or(0.0)
}

fn start_catalog_server(listener: TcpListener, routes: HashMap<String, (String, Vec<u8>)>) -> Arc<AtomicBool> {
    listener.set_nonblocking(true).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = stop.clone();
    std::thread::spawn(move || {
        while !stop_flag.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let mut req = [0u8; 2048];
                    let n = stream.read(&mut req).unwrap_or(0);
                    let first_line = String::from_utf8_lossy(&req[..n]).lines().next().unwrap_or("").to_owned();
                    let path = first_line.split_whitespace().nth(1).unwrap_or("/");
                    if let Some((ct, body)) = routes.get(path) {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(body);
                    } else {
                        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                    let _ = stream.flush();
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
                Err(_) => break,
            }
        }
    });
    stop
}

fn maybe_capture(scene: &mut Scene<'_>, filename: &str, w: i32, h: i32) {
    let Some(dir) = std::env::var_os("EMUSEN_THEMES_CAPTURE_DIR") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    scene.resize(w, h);
    scene.wait(250);
    scene.assert_quiet();
    let path = Path::new(&dir).join(filename);
    assert!(scene.grab(&path.display().to_string()), "grabbed {}", path.display());
}

#[test]
fn themes_workbench_settings_controller_catalog_and_preview_modal() {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let world = World::new("qt-app-themes-workbench");
    let snes = world.dir("Roms/snes");
    std::fs::write(snes.join("Aurora Drift.sfc"), vec![1u8; 4096]).unwrap();

    let platform = Platform::load(library()).unwrap();
    let mut app = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    app["RomDirectory"] = json!(world.root.join("Roms").to_str().unwrap());
    app["EmuSenTheme"] = json!("eclipse");
    app["OpenEmuFallback"] = json!(false);
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &app).unwrap();

    let mut harness = Harness::new();
    // Generate crisp real PNG screenshots for the loopback catalog server and local fixtures.
    let shot_dir = world.dir("Shots");
    let shot_specs = [
        ("aurora_01.png", 0usize, "Aurora System View"),
        ("aurora_02.png", 1usize, "Aurora Gamelist View"),
        ("iconic_01.png", 2usize, "Iconic System View"),
        ("canvas_01.png", 3usize, "Canvas Editorial View"),
        ("linear_01.png", 4usize, "Linear Belt View"),
        ("slate_01.png", 5usize, "Slate Tiles View"),
        ("artflix_01.png", 0usize, "Artflix Rows View"),
        ("nordic_01.png", 1usize, "Nordic Clean Grid"),
        ("catppuccin_01.png", 2usize, "Catppuccin Mocha"),
        ("alekfull_01.png", 3usize, "Alekfull NX View"),
        ("modern_01.png", 4usize, "Modern Carousel View"),
    ];
    let shot_defs: Vec<_> = shot_specs
        .iter()
        .map(|(file, pal, label)| (shot_dir.join(file), (1280, 720), *pal, (*label).to_owned()))
        .collect();
    draw_covers(&mut harness, &world.root, &shot_defs, |_| {});

    // Populate 8 installed ES-DE themes (+ 2 built-ins = 10 installed themes, 5 grid rows).
    let themes_dir = platform.directory(DIR_THEMES).unwrap().unwrap();
    let tiny_png = std::fs::read(shot_dir.join("aurora_01.png")).unwrap();
    write_esde_fixture(&themes_dir, "iconic", "Iconic", &tiny_png);
    write_esde_fixture(&themes_dir, "canvas-es-de", "Canvas (ES-DE)", &tiny_png);
    write_esde_fixture(&themes_dir, "linear-es-de", "Linear (ES-DE)", &tiny_png);
    write_esde_fixture(&themes_dir, "slate-es-de", "Slate (ES-DE)", &tiny_png);
    write_esde_fixture(&themes_dir, "artflix-es-de", "Artflix Reimagined", &tiny_png);
    write_esde_fixture(&themes_dir, "nordic-clean", "Nordic Clean", &tiny_png);
    let cat_dir = write_esde_fixture(&themes_dir, "catppuccin-es-de", "Catppuccin Mocha", &tiny_png);
    std::fs::create_dir_all(cat_dir.join("screenshots")).unwrap();
    std::fs::copy(shot_dir.join("catppuccin_01.png"), cat_dir.join("screenshots/system.png")).unwrap();
    let alek_dir = write_esde_fixture(&themes_dir, "alekfull-es-de", "Alekfull NX", &tiny_png);
    std::fs::copy(shot_dir.join("alekfull_01.png"), alek_dir.join("theme-preview.png")).unwrap();

    let mut routes = HashMap::new();
    for (file, _, _) in &shot_specs {
        routes.insert(format!("/{file}"), ("image/png".into(), std::fs::read(shot_dir.join(file)).unwrap()));
    }
    routes.insert("/aurora-es-de.zip".into(), ("application/zip".into(), make_esde_zip()));

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let base_url = format!("http://127.0.0.1:{port}");
    let catalog_json = json!({
        "format": "emusen-themes",
        "version": 1,
        "themes": [
            {
                "name": "Aurora ES-DE",
                "author": "anthonycaccese",
                "folder": "upstream/aurora-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "abc1234deadbeef",
                "licence": "MIT",
                "emusen": { "rating": "minor", "notes": "Survey clean with 2 minor unmapped properties.", "missing": [] },
                "variants": ["Carousel", "Grid"],
                "colorSchemes": ["Dark", "Light"],
                "aspectRatios": ["16:10", "16:9", "4:3"],
                "fontSizes": ["Medium", "Large"],
                "transitions": ["Slide", "Fade"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/aurora_01.png"), "caption": "System view, Carousel variant, Dark color scheme" },
                    { "image": format!("{base_url}/aurora_02.png"), "caption": "Gamelist view, Grid variant, Dark color scheme" }
                ]
            },
            {
                "name": "Iconic (ES-DE)",
                "author": "Samael",
                "folder": "upstream/iconic-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "89c2e14abc",
                "licence": "CC-BY-NC-SA",
                "emusen": { "rating": "major", "notes": "Video elements show the still image only.", "missing": ["video.playback"] },
                "variants": ["Carousel", "List"],
                "colorSchemes": ["Obsidian", "Light"],
                "aspectRatios": ["16:10", "16:9"],
                "fontSizes": ["Medium", "Large"],
                "transitions": ["Slide", "Fade", "Instant"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/iconic_01.png"), "caption": "System view, Carousel variant, Obsidian scheme" }
                ]
            },
            {
                "name": "Canvas (ES-DE)",
                "author": "anthonycaccese",
                "folder": "upstream/canvas-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "b7411c2def",
                "licence": "MIT",
                "emusen": { "rating": "minor", "notes": "All views drawn cleanly.", "missing": [] },
                "variants": ["Editorial", "Grid"],
                "colorSchemes": ["Charcoal", "Paper Light"],
                "aspectRatios": ["16:10", "16:9", "4:3"],
                "fontSizes": ["Small", "Medium", "Large"],
                "transitions": ["Fade", "Instant"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/canvas_01.png"), "caption": "System view, Editorial variant, Charcoal scheme" }
                ]
            },
            {
                "name": "Linear (ES-DE)",
                "author": "anthonycaccese",
                "folder": "upstream/linear-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "c8411c2def",
                "licence": "MIT",
                "emusen": { "rating": "minor", "notes": "All views drawn cleanly.", "missing": [] },
                "variants": ["Horizontal Belt"],
                "colorSchemes": ["Amber"],
                "aspectRatios": ["16:10", "16:9"],
                "fontSizes": ["Medium"],
                "transitions": ["Slide"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/linear_01.png"), "caption": "Linear system view" }
                ]
            },
            {
                "name": "Slate (ES-DE)",
                "author": "anthonycaccese",
                "folder": "upstream/slate-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "d9411c2def",
                "licence": "MIT",
                "emusen": { "rating": "minor", "notes": "All views drawn cleanly.", "missing": [] },
                "variants": ["Tiles"],
                "colorSchemes": ["Violet"],
                "aspectRatios": ["16:10", "16:9"],
                "fontSizes": ["Medium"],
                "transitions": ["Fade"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/slate_01.png"), "caption": "Slate system view" }
                ]
            },
            {
                "name": "Artflix Reimagined",
                "author": "Luka",
                "folder": "upstream/artflix-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "e1411c2def",
                "licence": "CC-BY-NC-SA",
                "emusen": { "rating": "major", "notes": "Compatible layout.", "missing": [] },
                "variants": ["Rows"],
                "colorSchemes": ["Crimson"],
                "aspectRatios": ["16:10", "16:9"],
                "fontSizes": ["Medium"],
                "transitions": ["Slide"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/artflix_01.png"), "caption": "Artflix system view" }
                ]
            },
            {
                "name": "Nordic Clean",
                "author": "nord-esde",
                "folder": "upstream/nordic-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "f2411c2def",
                "licence": "CC0",
                "emusen": { "rating": "minor", "notes": "All views drawn cleanly.", "missing": [] },
                "variants": ["Grid"],
                "colorSchemes": ["Frost"],
                "aspectRatios": ["16:10", "16:9"],
                "fontSizes": ["Medium"],
                "transitions": ["Fade"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/nordic_01.png"), "caption": "Nordic system view" }
                ]
            },
            {
                "name": "Catppuccin Mocha",
                "author": "cat-esde",
                "folder": "upstream/catppuccin-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "13411c2def",
                "licence": "MIT",
                "emusen": { "rating": "minor", "notes": "All views drawn cleanly.", "missing": [] },
                "variants": ["Tiles"],
                "colorSchemes": ["Mocha"],
                "aspectRatios": ["16:10", "16:9"],
                "fontSizes": ["Medium"],
                "transitions": ["Fade"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/catppuccin_01.png"), "caption": "Catppuccin system view" }
                ]
            },
            {
                "name": "Alekfull NX",
                "author": "fagnerpc",
                "folder": "upstream/alekfull-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "24411c2def",
                "licence": "CC-BY-NC-SA",
                "emusen": { "rating": "fails", "notes": "Experimental.", "missing": [] },
                "variants": ["NX Carousel"],
                "colorSchemes": ["Switch"],
                "aspectRatios": ["16:10", "16:9"],
                "fontSizes": ["Medium"],
                "transitions": ["Slide"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/alekfull_01.png"), "caption": "Alekfull system view" }
                ]
            },
            {
                "name": "Modern Carousel",
                "author": "mod-esde",
                "folder": "upstream/modern-es-de",
                "url": format!("{base_url}/aurora-es-de.zip"),
                "branch": "main",
                "commit": "35411c2def",
                "licence": "MIT",
                "emusen": { "rating": "minor", "notes": "All views drawn cleanly.", "missing": [] },
                "variants": ["Carousel"],
                "colorSchemes": ["Midnight"],
                "aspectRatios": ["16:10", "16:9"],
                "fontSizes": ["Medium"],
                "transitions": ["Slide"],
                "languages": ["en_US"],
                "screenshots": [
                    { "image": format!("{base_url}/modern_01.png"), "caption": "Modern system view" }
                ]
            }
        ]
    });
    routes.insert("/themes.json".into(), ("application/json".into(), catalog_json.to_string().into_bytes()));
    let stop_srv = start_catalog_server(listener, routes);

    let sdl = Sdl::open();
    let pad = sdl.attach("EmuSen Test Xbox Pad", 0x045e, 0x028e);
    let start = emusen_qt::start::read(library());
    let mut initial = emusen_qt::start::initial(&start);
    initial.insert(QString::from("splash"), QVariant::from(&false));
    initial.insert(QString::from("onlyPads"), QVariant::from(&QString::from(&pad.id.to_string())));
    initial.insert(QString::from("themesCatalogUrl"), QVariant::from(&QString::from(&format!("{base_url}/themes.json"))));
    let mut scene = harness.load_initial(MAIN_URL, 1280, 800, &initial, |_| {});
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    until(&mut scene, "Eclipse Home active", 5000, |s| s.property("theme", "home") == "true");
    scene.run_pad_clock();

    // Open Settings -> Library -> Themes via Start -> Home Card -> Settings.
    until(&mut scene, "Eclipse Home focused", 3000, |s| !focused(s).is_empty());
    press(&mut scene, &sdl, &pad, PadControl::Start);
    wait_for(&mut scene, "screens", "shown", "HomeCard", 2000);
    scene.wait(300);
    for _ in 0..12 {
        let tree = scene.tree();
        let is_settings = scene.focus(&tree).is_some_and(|i| {
            let row_id = &tree.nodes[i as usize].id;
            tree.nodes.iter().any(|n| n.parent == *row_id && n.name == "label" && n.text.as_deref() == Some("Settings & Tools"))
        });
        if is_settings {
            break;
        }
        scene.pad(UiButton::Down);
        scene.wait(40);
    }
    scene.pad(UiButton::Accept);
    scene.run_pad_clock();
    wait_for(&mut scene, "screens", "shown", "Settings", 2000);
    until(&mut scene, "Eclipse draws Settings", 3000, |s| s.property("theme", "settings") == "true");
    for _ in 0..4 {
        press(&mut scene, &sdl, &pad, PadControl::RightTrigger);
        settle(&mut scene);
    }
    assert_eq!(at(&mut scene).1, "library");
    for _ in 0..2 {
        press(&mut scene, &sdl, &pad, PadControl::Down);
        settle(&mut scene);
    }
    assert_eq!(at(&mut scene).0, 2);
    press(&mut scene, &sdl, &pad, PadControl::South);
    wait_for(&mut scene, "screens", "shown", "Themes", 3000);
    until(&mut scene, "Eclipse Themes workbench visible", 3000, |s| s.property("themesEclipseWorkbench", "visible") == "true");

    // Verify Back returns cleanly to Settings with focus settled on Themes (row 2).
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Settings", 3000);
    scene.run_pad_clock();
    settle(&mut scene);
    assert_eq!(at(&mut scene), (2, "library".to_owned()));

    // Re-open Themes workbench: verify ALL 10 installed themes get real previews (none point to space.png/shadow.png).
    press(&mut scene, &sdl, &pad, PadControl::South);
    wait_for(&mut scene, "screens", "shown", "Themes", 3000);
    until(&mut scene, "live catalog fetched (10 entries) and all 10 installed previews populated", 10000, |s| {
        let wb = wb_json(s);
        wb["catalogCount"] == 10
            && wb["installedCount"] == 10
            && wb["isInstalledMode"] == true
            && wb["cards"]
                .as_array()
                .is_some_and(|c| c.len() == 10 && c.iter().all(|card| !card["preview"].as_str().unwrap_or("").is_empty()))
    });
    let installed_wb = wb_json(&mut scene);
    let installed_cards = installed_wb["cards"].as_array().unwrap();
    for card in installed_cards {
        let id = card["id"].as_str().unwrap_or("");
        let prev = card["preview"].as_str().unwrap_or("");
        assert!(!prev.is_empty(), "installed theme {id} has non-empty preview");
        assert!(!prev.contains("space.png") && !prev.contains("shadow.png"), "installed theme {id} must not use _inc/images texture: {prev}");
    }
    let eclipse_card = installed_cards.iter().find(|c| c["id"] == "eclipse").expect("eclipse card");
    assert_eq!(eclipse_card["preview"], "qrc:/emusen/themes/eclipse/assets/previews/home.png");
    let cat_card = installed_cards.iter().find(|c| c["id"] == "catppuccin-es-de").expect("catppuccin card");
    assert!(cat_card["preview"].as_str().unwrap().ends_with("screenshots/system.png"), "local screenshots/ preferred");
    let alek_card = installed_cards.iter().find(|c| c["id"] == "alekfull-es-de").expect("alekfull card");
    assert!(alek_card["preview"].as_str().unwrap().ends_with("theme-preview.png"), "local root *preview*.png preferred");

    // Capture Installed mode at top (built-in EmuSen + Eclipse + ES-DE previews).
    maybe_capture(&mut scene, "themes-installed-top-1920x1200.png", 1920, 1200);
    maybe_capture(&mut scene, "themes-installed-top-1920x1080.png", 1920, 1080);
    scene.resize(1280, 800);
    scene.wait(150);

    // Installed mode GridView auto-scroll: press Down through rows, assert contentY > 0, capture, then Up back to top.
    for _ in 0..4 {
        scene.pad(UiButton::Down);
        scene.wait(40);
    }
    until(&mut scene, "Installed grid scrolled down to bottom row", 3000, |s| {
        wb_json(s)["selectedIndex"] == 8 && grid_content_y(s) > 0.0
    });
    assert!(grid_content_y(&mut scene) > 0.0, "Installed mode GridView scrolled below top");
    maybe_capture(&mut scene, "themes-installed-scrolled-1920x1200.png", 1920, 1200);
    maybe_capture(&mut scene, "themes-installed-scrolled-1920x1080.png", 1920, 1080);
    scene.resize(1280, 800);
    scene.wait(150);
    for _ in 0..4 {
        scene.pad(UiButton::Up);
        scene.wait(40);
    }
    until(&mut scene, "Installed grid returned to index 0 and top", 3000, |s| {
        wb_json(s)["selectedIndex"] == 0 && grid_content_y(s) < 1.0
    });
    assert!(grid_content_y(&mut scene) < 1.0, "Installed mode GridView scrolled back to top");

    // Switch to Theme Catalog via RB (PageDown) and verify cached previews + GridView auto-scroll.
    scene.pad(UiButton::PageDown);
    until(&mut scene, "Catalog mode active with cached screenshots", 10000, |s| {
        let wb = wb_json(s);
        wb["isCatalogMode"] == true
            && wb["cards"]
                .as_array()
                .is_some_and(|c| c.len() == 10 && c.iter().all(|card| !card["preview"].as_str().unwrap_or("").is_empty()))
    });

    // Capture 1920x1200 and 1920x1080 screenshots of the Themes workbench in Catalog mode (top).
    maybe_capture(&mut scene, "themes-workbench-1920x1200.png", 1920, 1200);
    maybe_capture(&mut scene, "themes-workbench-1920x1080.png", 1920, 1080);
    scene.resize(1280, 800);
    scene.wait(150);

    // Catalog mode GridView auto-scroll: press Down through rows, assert contentY > 0, capture, then Up back to top.
    for _ in 0..4 {
        scene.pad(UiButton::Down);
        scene.wait(40);
    }
    until(&mut scene, "Catalog grid scrolled down to bottom row", 3000, |s| {
        wb_json(s)["selectedIndex"] == 8 && grid_content_y(s) > 0.0
    });
    assert!(grid_content_y(&mut scene) > 0.0, "Catalog mode GridView scrolled below top");
    maybe_capture(&mut scene, "themes-catalog-scrolled-1920x1200.png", 1920, 1200);
    maybe_capture(&mut scene, "themes-catalog-scrolled-1920x1080.png", 1920, 1080);
    scene.resize(1280, 800);
    scene.wait(150);
    for _ in 0..4 {
        scene.pad(UiButton::Up);
        scene.wait(40);
    }
    until(&mut scene, "Catalog grid returned to index 0 and top", 3000, |s| {
        wb_json(s)["selectedIndex"] == 0 && grid_content_y(s) < 1.0
    });
    assert!(grid_content_y(&mut scene) < 1.0, "Catalog mode GridView scrolled back to top");

    // Test 3-zone controller navigation: Zone 1 Cards -> Left -> Zone 0 Filters -> Right -> Zone 1 -> Right x2 -> Zone 2 Inspector.
    assert_eq!(wb_json(&mut scene)["focusZone"], 1);
    scene.pad(UiButton::Left);
    until(&mut scene, "Zone 0 Filters focused", 2000, |s| wb_json(s)["focusZone"] == 0);
    scene.pad(UiButton::Down);
    until(&mut scene, "Filter focus moved down", 2000, |s| wb_json(s)["filterFocus"] == 1);
    scene.pad(UiButton::Right);
    until(&mut scene, "Returned to Zone 1 Cards", 2000, |s| wb_json(s)["focusZone"] == 1);
    scene.pad(UiButton::Right);
    until(&mut scene, "Card 1 selected in col 1", 2000, |s| wb_json(s)["selectedIndex"] == 1);
    scene.pad(UiButton::Right);
    until(&mut scene, "Zone 2 Inspector focused", 2000, |s| wb_json(s)["focusZone"] == 2);
    scene.pad(UiButton::Left);
    until(&mut scene, "Left from PreviewStage returns to Zone 1 Cards", 2000, |s| wb_json(s)["focusZone"] == 1);
    scene.pad(UiButton::Left);
    until(&mut scene, "Back to card 0 (Aurora ES-DE)", 2000, |s| wb_json(s)["selectedIndex"] == 0);

    // Open Full-Screen Theme Preview Modal via Y (UiButton::Search) on Catalog theme before downloading.
    scene.pad(UiButton::Search);
    until(&mut scene, "Full-screen preview modal visible with screenshot", 5000, |s| {
        let wb = wb_json(s);
        wb["modal"]["open"] == true && wb["modal"]["shotCounter"] == "1 / 2" && !wb["modal"]["currentImage"].as_str().unwrap_or("").is_empty()
    });
    assert_eq!(scene.property("themePreviewModal", "visible"), "true");

    // Capture 1920x1200 and 1920x1080 screenshots of the open Full-Screen Theme Preview Modal.
    maybe_capture(&mut scene, "themes-preview-modal-1920x1200.png", 1920, 1200);
    maybe_capture(&mut scene, "themes-preview-modal-1920x1080.png", 1920, 1080);
    scene.resize(1280, 800);
    scene.wait(150);

    // Cycle screenshot via RB inside modal, then download & install directly via A.
    scene.pad(UiButton::PageDown);
    until(&mut scene, "Modal cycled to screenshot 2 / 2", 2000, |s| wb_json(s)["modal"]["shotCounter"] == "2 / 2");
    scene.pad(UiButton::Accept);
    until(&mut scene, "Aurora ES-DE downloaded, extracted, verified, and listed as installed", 10000, |s| {
        let wb = wb_json(s);
        wb["modal"]["installed"] == true && wb["installedCount"] == 11
    });
    assert!(themes_dir.join("aurora-es-de/capabilities.xml").is_file(), "extracted ES-DE theme present in DIR_THEMES");

    // Close modal with B and verify clean state.
    scene.pad(UiButton::Back);
    until(&mut scene, "Preview modal closed", 2000, |s| wb_json(s)["modal"]["open"] == false);
    scene.assert_quiet();

    stop_srv.store(true, Ordering::Relaxed);
    sdl.detach(pad);
}
