use super::av_display::{eclipse_when_words, preset_document_for_rel};
use super::lifecycle_resume::{holding_for, left_off_step, resolve_resume_console, resolve_resume_core, resume_when_words_at, strip_engine_suffix, LeftOff};
use super::qobject;
use crate::pictures;
use crate::resume;
use crate::session::Report;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_crystal_client::{Api, Config, Runtime};
use emusen_platform_client::Platform;

#[test]
fn resume_never_holds_nothing_and_still_begins_play() {
    let setting = resume::Setting::read("Restart");
    assert_eq!(setting, resume::Setting::Never);
    let holding = holding_for(true, false, setting);
    assert_eq!(holding, None);
    assert_eq!(left_off_step(None, holding, || false), LeftOff::BeginOnly);

    let dir = std::env::temp_dir().join(format!("emusen-session-never-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let qml = dir.join("Scene.qml");
    std::fs::write(
        &qml,
        "import QtQuick\nimport EmuSen.Models\nWindow {\n    id: root\n    objectName: \"scene\"\n    property string startedGame: \"\"\n    property string playedGame: \"\"\n    SessionModel {\n        id: s\n        objectName: \"session\"\n        onStartedPlaying: (path) => root.startedGame = path\n        onPlayed: (path, seconds) => root.playedGame = path\n    }\n}\n",
    )
    .unwrap();
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(&format!("file://{}", qml.display()), 320, 240);
    let session_ptr = scene.object("session");
    assert!(!session_ptr.is_null(), "session object");
    let mut session = unsafe { Pin::new_unchecked(&mut *(session_ptr as *mut qobject::SessionModel)) };
    session.as_mut().set_game(QString::from("/rom/Aurora.sfc"));
    session.as_mut().set_running(true);
    session.as_mut().rust_mut().holding = None;
    session.as_mut().left_off(1);
    assert!(session.playing.is_some(), "Resume = Never must still record playing start");
    assert_eq!(scene.property("scene", "startedGame"), "/rom/Aurora.sfc");
    session.as_mut().reported(Report::Closed);
    assert_eq!(scene.property("scene", "playedGame"), "/rom/Aurora.sfc");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn force_fresh_bypasses_auto_and_ask_resume() {
    assert_eq!(holding_for(true, false, resume::Setting::Never), None);
    assert_eq!(holding_for(true, false, resume::Setting::Always), Some(resume::Setting::Always));
    assert_eq!(holding_for(true, false, resume::Setting::Ask), Some(resume::Setting::Ask));
    assert_eq!(left_off_step(None, None, || true), LeftOff::BeginOnly);
}

#[test]
fn slang_preset_path_guard_rejects_traversal_and_curdir_pack() {
    let world = emusen_client_fixture::World::new("models-session-slang-guard");
    let platform = Platform::load(emusen_client_fixture::library()).unwrap();
    let shaders = platform.directory(emusen_platform_client::galaxia::consts::DIR_SHADERS).unwrap().expect("shaders dir");
    std::fs::create_dir_all(shaders.join("custom")).unwrap();
    let shader = "#version 450\n#pragma stage vertex\nvoid main() {}\n#pragma stage fragment\nvoid main() {}\n";
    std::fs::write(shaders.join("custom/user.slang"), shader).unwrap();
    std::fs::write(shaders.join("custom/user.slangp"), "shaders = 1\nshader0 = user.slang\n").unwrap();

    for bad in ["../outside.slangp", "./pack/crt/a.slangp", ".\\pack\\crt\\a.slangp", "pack/../user.slangp"] {
        assert_eq!(preset_document_for_rel(&platform, bad), Err("Invalid shader preset path".to_owned()), "must reject {bad:?}");
    }
    assert!(preset_document_for_rel(&platform, "custom/user.slangp").is_ok());
    drop(world);
}

fn write_test_png(path: &std::path::Path, width: i32, height: i32) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let rgba = vec![0xD0u8; (width * height * 4) as usize];
    let image = unsafe { cxx_qt_lib::QImage::from_raw_bytes(rgba, width, height, cxx_qt_lib::QImageFormat::Format_RGBA8888) };
    assert!(pictures::ffi::save_png(&image, &QString::from(path.to_string_lossy().as_ref())), "wrote png at {}", path.display());
}

#[test]
fn resume_helpers_format_when_core_console_and_stage_meta() {
    let now = crate::words::parse_utc("2026-11-27T20:00:00Z").unwrap();
    let today = resume_when_words_at(Some("2026-11-27T18:30:00Z"), now);
    assert!(today.starts_with("Today, "), "expected Today prefix, got {today}");
    let yesterday = resume_when_words_at(Some("2026-11-26T18:30:00Z"), now);
    assert!(yesterday.starts_with("Yesterday, "), "expected Yesterday prefix, got {yesterday}");
    let older = resume_when_words_at(Some("2026-11-08T18:30:00Z"), now);
    assert!(older.contains(", ") && !older.starts_with("Today") && !older.starts_with("Yesterday"), "expected date prefix, got {older}");
    assert!(eclipse_when_words(Some("2026-11-08T18:30:00Z")).is_empty() == false);

    assert_eq!(strip_engine_suffix("Snes9x Engine"), "Snes9x");
    assert_eq!(strip_engine_suffix("Moon engine "), "Moon");
    assert_eq!(strip_engine_suffix("bsnes"), "bsnes");

    let systems = vec![emusen_crystal_client::shapes::SystemRow {
        id: "snes".into(),
        name: "Super Nintendo".into(),
        console: "Super Nintendo Entertainment System".into(),
        esde_system: "snes".into(),
        ..Default::default()
    }];
    let disp = resolve_resume_console(&systems, "SNES");
    assert!(!disp.is_empty(), "console {disp}");
    assert_eq!(resolve_resume_console(&systems, "unknown"), "unknown");

    let engines = vec![emusen_crystal_client::shapes::Engine {
        id: "moon".into(),
        name: "Moon Engine".into(),
        ..Default::default()
    }];
    assert_eq!(resolve_resume_core("moon", &[], &engines), ("Moon".into(), 0));
    let libretro_core = emusen_crystal_client::shapes::CoreRow {
        engine: Some("snes9x".into()),
        libretro: Some(Default::default()),
        name: Some("Snes9x".into()),
        ..Default::default()
    };
    assert_eq!(resolve_resume_core("snes9x", &[libretro_core], &[]), ("Snes9x".into(), -1));
    assert_eq!(resolve_resume_core("", &[], &[]), (String::new(), -2));

    assert_eq!(crate::words::resume_stage_meta(256, 224), "8:7 · 256×224");
    assert_eq!(crate::words::resume_stage_meta(640, 480), "4:3 · 640×480");
    assert_eq!(crate::words::resume_stage_meta(240, 160), "3:2 · 240×160");
    assert_eq!(crate::words::resume_stage_meta(160, 144), "10:9 · 160×144");
    assert_eq!(crate::words::resume_stage_meta(1280, 720), "16:9 · 1280×720");
    assert_eq!(crate::words::resume_stage_meta(0, 0), "STATE READY");
}

#[test]
fn left_off_populates_resume_facts_serves_slot0_image_and_clears_on_let_go_and_close() {
    use emusen_client_fixture::{library, World};
    use emusen_crystal_client::Open;
    use emusen_platform_client::galaxia::consts::SAVE_PICTURE;
    let world = World::new("session-resume-facts");
    let player = world.dir("Cores");
    world.player_core(&player);
    let api = Api::load(library()).unwrap();
    let config = Config { development: false, cores: Some(Vec::new()), player_cores: Some(vec![player.to_str().unwrap().into()]) };
    let runtime = Runtime::new(&api, &config).unwrap();
    let sha = runtime.cores().unwrap().into_iter().find(|c| c.directory.as_deref() == Some("player")).and_then(|c| c.sha256).unwrap();
    runtime.core_approve(&sha).unwrap();

    let roms = world.dir("Roms/test");
    std::fs::create_dir_all(&roms).unwrap();
    let game_path = roms.join("Aurora Drift (USA).tst");
    std::fs::write(&game_path, emusen_client_fixture::image(&[1, 2, 3, 4])).unwrap();
    let sid = runtime.open(&Open { path: Some(game_path.to_str().unwrap().into()), ..Open::default() }).unwrap();

    let platform = Platform::load(library()).unwrap();
    runtime.resume_save(sid).unwrap();
    let slots = runtime.state_slots(sid).unwrap();
    let slot0 = slots.iter().find(|s| s.slot == 0 && s.exists).expect("slot 0 exists");
    let slot0_png = platform.save_path(SAVE_PICTURE, &slot0.path, None, 0).unwrap();
    write_test_png(&slot0_png, 16, 14);

    let qml = world.root.join("ResumeScene.qml");
    std::fs::write(
        &qml,
        "import QtQuick\nimport EmuSen.Models\nWindow {\n    id: root\n    objectName: \"scene\"\n    SessionModel { id: s; objectName: \"session\" }\n    Image { id: slotPic; objectName: \"slotPic\"; source: s.resumePicture; asynchronous: false }\n}\n",
    )
    .unwrap();
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(&format!("file://{}", qml.display()), 320, 240);
    let session_ptr = scene.object("session");
    assert!(!session_ptr.is_null(), "session object");
    let mut session = unsafe { Pin::new_unchecked(&mut *(session_ptr as *mut qobject::SessionModel)) };
    session.as_mut().rust_mut().platform_library = QString::from(library().to_str().unwrap());
    session.as_mut().rust_mut().game = QString::from(game_path.to_str().unwrap());
    session.as_mut().rust_mut().runtime = Some(runtime.clone());
    session.as_mut().rust_mut().opened = Some(sid);
    session.as_mut().rust_mut().holding = Some(resume::Setting::Ask);
    session.as_mut().left_off(sid);

    assert!(session.resume_asked, "left_off Ask sets resumeAsked");
    let pic_url = session.resume_picture.to_string();
    assert!(pic_url.starts_with("image://session/") && pic_url.ends_with("/slot/0"), "resumePicture={pic_url}");
    assert!(!session.resume_when.is_empty(), "resumeWhen populated");
    assert!(!session.resume_console.is_empty(), "resumeConsole populated");
    assert!(!session.resume_core.is_empty() && !session.resume_core.to_string().contains("Engine"), "resumeCore={}", session.resume_core);
    assert!(session.resume_planet >= -1, "resumePlanet={}", session.resume_planet);
    assert_eq!(scene.property("slotPic", "status"), "Ready", "slot 0 PNG decoded via image://session/<serial>/slot/0");
    assert_eq!((scene.property("slotPic", "implicitWidth"), scene.property("slotPic", "implicitHeight")), ("16".into(), "14".into()));

    // Pause Card refresh must keep slot 0 registered in slot_pictures.
    session.as_mut().read_card_facts();
    assert!(session.slot_pictures.lock().unwrap().iter().any(|(n, _)| *n == 0), "slot 0 preserved in slot_pictures");

    // let_go resets all resume facts.
    session.as_mut().let_go(false);
    assert!(!session.resume_asked);
    assert!(session.resume_picture.is_empty());
    assert!(session.resume_when.is_empty());
    assert!(session.resume_console.is_empty());
    assert!(session.resume_core.is_empty());
    assert_eq!(session.resume_planet, -2);

    // Missing slot 0 PNG still populates when/console/core while clearing resumePicture, and close clears all.
    std::fs::remove_file(&slot0_png).unwrap();
    session.as_mut().rust_mut().holding = Some(resume::Setting::Ask);
    session.as_mut().left_off(sid);
    assert!(session.resume_asked);
    assert!(session.resume_picture.is_empty(), "missing slot 0 PNG leaves resumePicture empty");
    assert!(!session.resume_when.is_empty() && !session.resume_console.is_empty());
    session.as_mut().close();
    assert!(!session.resume_asked && session.resume_when.is_empty() && session.resume_console.is_empty() && session.resume_core.is_empty() && session.resume_planet == -2);
    assert!(session.game.is_empty(), "close() must clear session.game");
}

fn with_session_scene(tag: &str, qml_source: &str, check: impl FnOnce(&mut emusen_qt_test::Scene<'_>, Pin<&mut qobject::SessionModel>)) {
    let dir = std::env::temp_dir().join(format!("emusen-session-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let qml = dir.join("Scene.qml");
    std::fs::write(&qml, qml_source).unwrap();
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(&format!("file://{}", qml.display()), 320, 240);
    let session_ptr = scene.object("session");
    assert!(!session_ptr.is_null(), "session object");
    let session = unsafe { Pin::new_unchecked(&mut *(session_ptr as *mut qobject::SessionModel)) };
    check(&mut scene, session);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn set_background_false_never_resumes_over_explicit_pause_or_hidden_front() {
    with_session_scene(
        "bg",
        "import QtQuick\nimport EmuSen.Models\nWindow {\n    id: root\n    objectName: \"scene\"\n    SessionModel { id: s; objectName: \"session\" }\n}\n",
        |_scene, mut session| {
            session.as_mut().rust_mut().opened = Some(1);
            session.as_mut().set_running(true);
            session.as_mut().set_pause_in_background(true);
            session.as_mut().set_in_front(true);

            // Normal background -> foreground resumes gameplay while in front.
            session.as_mut().set_background(true);
            assert!(session.paused && session.backgrounded, "background pauses active foreground game");
            session.as_mut().set_background(false);
            assert!(!session.paused && !session.backgrounded, "foreground resumes backgrounded game");

            // Explicit pause while backgrounded clears backgrounded so foreground return stays paused.
            session.as_mut().set_background(true);
            assert!(session.paused && session.backgrounded);
            session.as_mut().pause();
            assert!(!session.backgrounded, "explicit pause supersedes background pause");
            session.as_mut().set_background(false);
            assert!(session.paused, "returning to foreground must not resume an explicit pause");

            // Opening Pause overlay (`inFront = false`) while backgrounded prevents auto-resume.
            session.as_mut().resume();
            assert!(!session.paused);
            session.as_mut().set_background(true);
            assert!(session.paused && session.backgrounded);
            session.as_mut().set_in_front(false);
            session.as_mut().set_background(false);
            assert!(session.paused, "returning to foreground must not resume underneath Pause overlay");
        },
    );
}

#[test]
fn answer_pick_slot_clears_holding_so_resume_is_not_blocked() {
    with_session_scene(
        "pickslot",
        "import QtQuick\nimport EmuSen.Models\nWindow {\n    id: root\n    objectName: \"scene\"\n    property int pickAsked: 0\n    property int started: 0\n    SessionModel {\n        id: s\n        objectName: \"session\"\n        onPickSlotAsked: root.pickAsked += 1\n        onStartedPlaying: root.started += 1\n    }\n}\n",
        |scene, mut session| {
            session.as_mut().set_game(QString::from("/rom/Aurora.sfc"));
            session.as_mut().rust_mut().opened = Some(7);
            session.as_mut().set_running(true);
            session.as_mut().rust_mut().holding = Some(resume::Setting::Ask);
            session.as_mut().set_resume_asked(true);

            session.as_mut().answer_resume(2);
            assert_eq!(scene.property("scene", "pickAsked"), "1", "Answer::PickSlot emits pickSlotAsked");
            assert!(session.holding.is_none(), "Answer::PickSlot must clear self.holding");
            assert!(!session.resume_asked, "Answer::PickSlot dismisses resumeAsked");
            assert!(session.paused, "Answer::PickSlot keeps session paused until slot/resume");

            // Resuming after canceling or loading a slot must unpause and emit startedPlaying.
            session.as_mut().resume();
            assert!(!session.paused, "resume() must not stay blocked after Answer::PickSlot");
            assert_eq!(scene.property("scene", "started"), "1", "resume() records startedPlaying");
        },
    );
}
