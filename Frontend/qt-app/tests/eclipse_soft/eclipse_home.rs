//! Eclipse's Home held to its board (EmuSen_Qt.md §3.4.8): the screen placed through the theme host on a synthetic library
//! of the board's six games, the first suspended, and every row of `eclipse_home.tsv` held to the built screen at each of the
//! gate's sizes: its box by the board's own rule, its colour, its type size and the part that draws it; every row the program
//! has nothing for is not drawn; every word is the program's.

// The modules the scene imports register through the program's crate, which a test must link.

use crate::common::{wait_for, write_clip};
use crate::eclipse_board::read;
use crate::eclipse_home_oracle;
use emusen_client_fixture::{library, World};
use emusen_platform_client::galaxia::consts::{FILE_GAMES, MODEL_APP_SETTINGS};
use emusen_platform_client::library::Library;
use emusen_platform_client::{Lent, Platform};
use emusen_qt::MAIN_URL;
use emusen_qt_models::{themes, words};
use serde_json::json;

#[test]
fn qt_3_4_8_eclipse_s_home_is_its_board_at_every_size() {
    eclipse_home_oracle::oracle("software");
}

#[test]
fn qt_3_4_8_eclipse_s_home_marquee_and_video_preview_stage() {
    let world = World::new("qt-app-eclipse-home-media");
    let rom = world.dir("Roms").join("Aurora Drift.sfc");
    std::fs::write(&rom, [0u8; 4096]).unwrap();
    let media = world.dir("Media");
    let mut harness = emusen_qt_test::Harness::new();
    let marquee_path = media.join("snes").join("marquees").join("Aurora Drift.png");
    let cover_path = media.join("snes").join("covers").join("Aurora Drift.png");
    emusen_qt_test::covers::draw_art(&mut harness, &world.dir("Art"), &[(marquee_path, (480, 140), 0), (cover_path, (450, 600), 1)], |_| {});
    write_clip(&media.join("snes").join("videos").join("Aurora Drift.mkv"));

    let platform = Platform::load(library()).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = json!(world.dir("Roms").to_string_lossy());
    settings["EsdeMediaDirectory"] = json!(media.to_string_lossy());
    settings["PlayVideos"] = json!(true);
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    let sqlite = Lent::open("libsqlite3.so.0").unwrap();
    let records = Library::open(&platform, &platform.file(FILE_GAMES).unwrap(), &sqlite).unwrap();
    records.change(&json!({ "op": "started", "path": rom.to_string_lossy(), "at": words::utc(words::now() - 600) })).unwrap();

    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    assert!(scene.set_property("program", "theme", &themes::built_in_folder("eclipse")));
    wait_for(&mut scene, "host.theme", "ready", "true", 3000);
    assert_eq!(scene.property("theme", "home"), "true");

    // Marquee image loads and replaces text title; trusted HomeClipStage activates and streams video frames.
    let mut ready = false;
    for _ in 0..80 {
        let tree = scene.tree();
        let mq = tree.nodes.iter().any(|n| n.name == "heroMarquee" && n.visible);
        let vid = tree.nodes.iter().any(|n| n.name == "heroVideoPicture" && n.visible);
        if mq && vid {
            ready = true;
            break;
        }
        scene.wait(50);
    }
    assert!(ready, "heroMarquee and heroVideoPicture both visible within 4 s");
    let tree = scene.tree();
    assert!(!tree.nodes.iter().any(|n| n.name == "title" && n.visible), "marquee hides fallback text title");
    assert_eq!(scene.property("homeScreen", "previewClipActive"), "true");
    assert!(scene.property("homeScreen", "previewClipSource").ends_with("Aurora Drift.mkv"));
    assert_eq!(scene.property("homeVideoPlayer", "playbackState"), "PlayingState");
    assert!(scene.property("homeVideoFrames", "frames").parse::<i32>().unwrap_or(0) > 0);
    assert_eq!(read(&tree, "heroPreviewBadgeWords", "text").to_uppercase(), "VIDEO PREVIEW");
    assert_eq!(read(&tree, "heroPreviewMuteWords", "text"), "Muted (R3)");

    // Clicking heroPreviewMute toggles audio mute state on HomeClipStage.
    let mute = tree.nodes.iter().find(|n| n.name == "heroPreviewMute" && n.visible).expect("heroPreviewMute visible");
    scene.click(mute.x + mute.w / 2.0, mute.y + mute.h / 2.0);
    scene.wait(100);
    let after = scene.tree();
    assert_eq!(read(&after, "heroPreviewMuteWords", "text"), "Audio On (R3)");
    assert_eq!(scene.property("homeScreen", "previewMuted"), "false");
    scene.assert_quiet();
}
