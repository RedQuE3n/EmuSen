//! Oracle for Eclipse Cheats (#21) on software and GPU backends.
#![allow(dead_code)]

use crate::common::cheats::{database_folder, SNES};
use crate::common::wait_for;
use crate::eclipse_board::{glyphs_in, picture, read, words_under};
use emusen_client_fixture::{library, World};
use emusen_crystal_client::{consts, Api, Config, Open, Runtime};
use emusen_kit_core::input::UiButton;
use emusen_platform_client::galaxia::consts::{MODEL_APP_SETTINGS, MODEL_CHEAT_FILE};
use emusen_platform_client::Platform;
use emusen_qt::MAIN_URL;
use emusen_qt_models::screens::qobject::Screens;
use emusen_qt_models::tool_model::qobject::ToolModel;
use emusen_qt_test::harness::SIZES;
use emusen_qt_test::{Harness, Scene};
use serde_json::{json, Value};
use std::pin::Pin;
use std::sync::Arc;

const ECLIPSE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/eclipse");
const TABLE_CHEATS: &str = include_str!("../../../qt-app/tests/eclipse/cheats.tsv");

fn midnight() -> i64 {
    emusen_qt_models::words::now().div_euclid(86_400) * 86_400
}

fn until(scene: &mut Scene<'_>, what: &str, ms: i32, mut done: impl FnMut(&mut Scene<'_>) -> bool) {
    let mut waited = 0;
    while !done(scene) && waited < ms {
        scene.wait(40);
        waited += 40;
    }
    assert!(
        done(scene),
        "{what} within {ms} ms (shown={}, eclipseScreen={}, view={})",
        scene.property("screens", "shown"),
        scene.property("jobsModel", "eclipseScreen"),
        scene.property("jobsModel", "eclipseCores")
    );
}

fn view_json(scene: &mut Scene<'_>) -> Value {
    serde_json::from_str(&scene.property("jobsModel", "eclipseCores")).unwrap_or(Value::Null)
}

fn freeze_header(scene: &mut Scene<'_>) {
    assert!(scene.set_property("clock", "now", &(midnight() + 21 * 3600 + 41 * 60).to_string()));
    assert!(scene.set_property("jobs", "battery", "82"));
    assert!(scene.set_property("jobs", "clockText", "9:41 PM"));
    scene.wait(200);
}

fn click_named(scene: &mut Scene<'_>, name: &str) {
    let tree = scene.tree();
    let n = tree
        .nodes
        .iter()
        .find(|n| n.name == name && n.visible)
        .unwrap_or_else(|| panic!("visible {name} not found in tree"));
    scene.click(n.x + n.w / 2.0, n.y + n.h / 2.0);
}

fn confirm_question(scene: &mut Scene<'_>) {
    wait_for(scene, "jobsModel", "asking", "true", 2000);
    wait_for(scene, "jobsQuestion", "opened", "true", 3000);
    scene.wait(250);
    scene.pad(UiButton::Right);
    scene.wait(120);
    scene.pad(UiButton::Accept);
    wait_for(scene, "jobsModel", "asking", "false", 2000);
    wait_for(scene, "jobsQuestion", "opened", "false", 2000);
    wait_for(scene, "jobsCheatsView", "sheetOpen", "false", 2000);
    scene.wait(80);
}

fn open_eclipse_tool(scene: &mut Scene<'_>, want_tool: &str) {
    crate::common::pick_card_rows(scene, &["Tools", want_tool]);
    wait_for(scene, "screens", "shown", "Tool", 4000);
    wait_for(scene, "jobsModel", "title", want_tool, 4000);
    scene.wait(200);
}

fn setup_world(tag: &str) -> (World, String, String, String, Arc<Platform>) {
    let world = World::new(tag);
    let snes = world.dir("Roms/snes");
    let nes = world.dir("Roms/nes");
    std::fs::create_dir_all(&snes).unwrap();
    std::fs::create_dir_all(&nes).unwrap();

    let ct_path = snes.join("Chrono Trigger (USA).sfc");
    let nes_path = nes.join("Cobalt Harbor.nes");
    std::fs::write(&ct_path, emusen_client_fixture::play::image("snes").unwrap().1).unwrap();
    std::fs::write(&nes_path, emusen_client_fixture::play::image("nes").unwrap().1).unwrap();

    let platform = Platform::load(library()).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = json!(world.dir("Roms").to_str().unwrap());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();

    // Seed local .cht database file inside sandboxed CheatsDatabase folder.
    let db_dir = database_folder().join(SNES);
    std::fs::create_dir_all(&db_dir).unwrap();
    let cht_text = concat!(
        "cheats = 6\n",
        "cheat0_desc = \"Infinite lives\"\ncheat0_code = \"7E00F204\"\ncheat0_enable = false\n",
        "cheat1_desc = \"999 coins\"\ncheat1_code = \"7E2C50E7\"\ncheat1_enable = false\n",
        "cheat2_desc = \"Max level\"\ncheat2_code = \"7E281063\"\ncheat2_enable = false\n",
        "cheat3_desc = \"Start with all keys\"\ncheat3_code = \"DD62-6DAD\"\ncheat3_enable = false\n",
        "cheat4_desc = \"Walk through walls\"\ncheat4_code = \"7E011001\"\ncheat4_enable = false\n",
        "cheat5_desc = \"Infinite MP\"\ncheat5_code = \"7E284063\"\ncheat5_enable = false\n",
    );
    std::fs::write(db_dir.join("Chrono Trigger (USA).cht"), cht_text).unwrap();

    let ct_str = ct_path.to_str().unwrap().to_owned();
    let nes_str = nes_path.to_str().unwrap().to_owned();
    let rt = Runtime::new(&Api::load(library()).unwrap(), &Config::default()).unwrap();
    let snes_console = rt.systems().unwrap().into_iter().find(|s| s.id == "snes").expect("snes system").console;
    drop(rt);
    let list = platform.cheat_game_list(Some(&snes_console), &ct_str).unwrap().expect("cheat list key");
    let cheats_json = json!({
        "Cheats": [
            { "Kind": "RamPoke", "Description": "Infinite lives", "Enabled": true, "Writes": [{ "Space": "CpuBus", "Address": "7E00F2", "Value": "04", "Width": 1, "Type": "Set" }] },
            { "Kind": "RamPoke", "Description": "999 coins", "Enabled": true, "Writes": [{ "Space": "CpuBus", "Address": "7E2C50", "Value": "E7", "Width": 1, "Type": "Set" }] },
            { "Kind": "RomPatch", "Description": "Start with all keys", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "00B41C", "Value": "FF", "Width": 1, "Type": "Set" }] },
            { "Kind": "RamPoke", "Description": "Walk through walls", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "7E0110", "Value": "01", "Width": 1, "Type": "Set" }] },
            { "Kind": "RamPoke", "Description": "Fast dash", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "7E00A4", "Value": "02", "Width": 1, "Type": "Set" }] },
            { "Kind": "RamPoke", "Description": "Double speed", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "7E00A4", "Value": "08", "Width": 1, "Type": "Set" }] }
        ]
    });
    platform.model_save(MODEL_CHEAT_FILE, Some(&list.1), &format!("{}.json", list.0), &cheats_json).unwrap();
    (world, ct_str, nes_str, snes_console, platform)
}

fn picture_at(scene: &mut Scene<'_>, w: i32, h: i32, name: &str) {
    let Some(folder) = std::env::var_os("EMUSEN_ECLIPSE_PICTURES") else { return };
    std::fs::create_dir_all(&folder).unwrap();
    scene.resize(w, h);
    scene.wait(300);
    let path = std::path::Path::new(&folder).join(name);
    assert!(scene.grab(&path.display().to_string()), "{} is grabbed", path.display());
}

fn assert_node_in_flick_viewport(scene: &mut Scene<'_>, flick_name: &str, child_name: &str, ctx: &str) {
    let tree = scene.tree();
    let flick = tree
        .nodes
        .iter()
        .find(|n| n.name == flick_name && n.visible)
        .unwrap_or_else(|| panic!("{ctx}: visible {flick_name} missing"));
    let child = tree
        .nodes
        .iter()
        .find(|n| n.name == child_name && n.visible)
        .unwrap_or_else(|| panic!("{ctx}: visible {child_name} missing"));
    assert!(
        child.y >= flick.y - 4.0 && child.y + child.h <= flick.y + flick.h + 4.0,
        "{ctx}: {child_name} ({:.1}..{:.1}) must sit inside {flick_name} viewport ({:.1}..{:.1})",
        child.y,
        child.y + child.h,
        flick.y,
        flick.y + flick.h,
    );
}

fn hold_cheats_board(scene: &mut Scene<'_>, backend: &str, differences: &mut Vec<String>) {
    for (width, height) in SIZES {
        scene.resize(width, height);
        scene.wait(200);
        let tree = scene.tree();
        let at = format!("cheats {width}x{height}");
        for must_show in [
            "cheatsTopActions",
            "cheatsLiveSearchBtn",
            "cheatsSystemRail",
            "cheatsSysList",
            "cheatsGamesList",
            "cheatsMiddleActions",
            "cheatsApplyBtn",
            "cheatsAddBtn",
            "cheatsLoadChtBtn",
            "cheatsSaveChtBtn",
            "cheatsRemoveBtn",
            "cheatsDisableAllBtn",
            "inspectorActionsRow",
            "inspectorEditBtn",
            "inspectorDuplicateBtn",
            "inspectorRemoveBtn",
            "dbBadgeLine",
            "dbBrowseButton",
            "dbUpdateButton",
            "dbPruneButton",
        ] {
            assert_eq!(
                tree.nodes.iter().any(|n| n.name == must_show && n.visible),
                true,
                "{at}: Eclipse 2.0 Cheats element {must_show} must be visible"
            );
        }
        // Assert zero visible Text nodes contain "[Planned]".
        for node in &tree.nodes {
            if node.visible && node.ty.contains("Text") {
                if let Some(txt) = node.text.as_deref() {
                    assert!(!txt.contains("[Planned]"), "{at}: unexpected [Planned] text in {}: {txt}", node.name);
                }
            }
        }
        for (name, want, upper) in [
            ("trailWords.0", "Consoles", false),
            ("trailWords.3", "Cheats", false),
            ("cheatsBattery", "82%", false),
            ("cheatsClock", "9:41 PM", false),
            ("sortCaption", "Active first, then A\u{2013}Z", false),
            ("groupLabel.database", "FROM THE DATABASE \u{00B7} 4", true),
            ("inspectorName", "999 coins", false),
        ] {
            let have = read(&tree, name, "text");
            let drawn = if upper { have.to_uppercase() } else { have };
            assert_eq!(drawn, want, "{at}: {name}");
        }
        let line = words_under(&tree, "cheatsHelp");
        let want_help = vec!["Turn off", "Apply", "Edit", "Tab", "Back"];
        assert_eq!(line, want_help, "{at}: cheatsHelp words");
        let seen_glyphs = glyphs_in(&tree, "cheatsHelp");
        let want_glyphs = vec!["A", "Y", "X", "LB", "B"];
        assert_eq!(seen_glyphs, want_glyphs, "{at}: cheatsHelp glyphs");

        // Walk controller focus from Rows -> Inspector -> DB -> AddCard and verify rightColumnFlick auto-scroll.
        scene.pad(UiButton::Right);
        until(scene, &format!("{at}: focus InspectorActions"), 1500, |s| view_json(s)["zoneCode"] == 7);
        scene.wait(100);
        assert_node_in_flick_viewport(scene, "rightColumnFlick", "inspectorEditBtn", &at);
        scene.pad(UiButton::Down);
        until(scene, &format!("{at}: focus DbActions"), 1500, |s| view_json(s)["zoneCode"] == 8);
        scene.wait(100);
        assert_node_in_flick_viewport(scene, "rightColumnFlick", "dbBrowseButton", &at);
        scene.pad(UiButton::Right);
        until(scene, &format!("{at}: focus DbUpdate"), 1500, |s| view_json(s)["dbActionCursor"] == 1);
        scene.pad(UiButton::Right);
        until(scene, &format!("{at}: focus DbPrune"), 1500, |s| view_json(s)["dbActionCursor"] == 2);
        assert_node_in_flick_viewport(scene, "rightColumnFlick", "dbPruneButton", &at);
        scene.pad(UiButton::Down);
        until(scene, &format!("{at}: focus AddCard"), 1500, |s| view_json(s)["zoneCode"] == 9);
        scene.wait(100);
        assert_node_in_flick_viewport(scene, "rightColumnFlick", "addCheatCard", &at);

        // Walk back to MiddleActions and across Apply..DisableAll, then back to Rows.
        scene.pad(UiButton::Left);
        until(scene, &format!("{at}: focus MiddleActions"), 1500, |s| view_json(s)["zoneCode"] == 4);
        scene.pad(UiButton::Up);
        until(scene, &format!("{at}: back to Rows"), 1500, |s| view_json(s)["zoneCode"] == 3);
        scene.pad(UiButton::Left);
        until(scene, &format!("{at}: focus GameRail"), 1500, |s| view_json(s)["zoneCode"] == 1);
        scene.pad(UiButton::Up);
        until(scene, &format!("{at}: focus SystemRail"), 1500, |s| view_json(s)["zoneCode"] == 0);
        scene.pad(UiButton::Right);
        until(scene, &format!("{at}: focus Filters"), 1500, |s| view_json(s)["zoneCode"] == 2);
        scene.pad(UiButton::Down);
        until(scene, &format!("{at}: return to Rows row 0"), 1500, |s| view_json(s)["zoneCode"] == 3 && view_json(s)["inspector"]["name"] == "999 coins");

        picture_at(scene, width, height, &format!("cheats-{width}x{height}-{backend}.png"));
    }
    let _ = differences;
    scene.resize(1920, 1200);
    scene.wait(200);
    let pic = if backend == "gpu" { "cheats.png".to_owned() } else { format!("cheats-1920x1200-{backend}.png") };
    picture(scene, &pic);
    scene.resize(1280, 800);
    scene.wait(150);
}

pub fn cheats_oracle(backend: &str) {
    std::env::set_var("TZ", "UTC");
    let (world, ct_path, _nes_path, snes_console, platform) = setup_world(&format!("qt-app-eclipse-cheats-{backend}"));
    let mut harness = Harness::new();
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    assert!(scene.set_property("program", "theme", &std::fs::canonicalize(ECLIPSE).unwrap().display().to_string()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);

    // 1. Entry Point A: Home -> Tools -> Cheats (#21), board verification, and functional checks.
    open_eclipse_tool(&mut scene, "Cheats");
    wait_for(&mut scene, "jobsModel", "eclipseScreen", "8", 3000);
    until(&mut scene, "cheats view loaded", 4000, |s| view_json(s)["ready"] == true && view_json(s)["hasGame"] == true);
    freeze_header(&mut scene);

    let v0 = view_json(&mut scene);
    assert_eq!(v0["positionCounter"], "1 of 6");
    assert_eq!(v0["activeSummary"], "2 of 6 active");
    assert_eq!(v0["appliedSub"], "Saved \u{00B7} Armed for next launch");
    assert_eq!(v0["pendingApply"], false);
    assert!(!v0["inspector"]["facts"].as_array().unwrap().iter().any(|f| f["label"] == "Not with"), "unconflicted cheat omits Not with");
    assert!(v0["dbCard"]["copy"].as_str().unwrap().contains("4 of 6 codes"));

    let mut differences = Vec::new();
    hold_cheats_board(&mut scene, backend, &mut differences);
    assert!(differences.is_empty(), "board diffs:\n{}", differences.join("\n"));

    // 2. Filtering via LB / RB.
    scene.pad(UiButton::PageDown);
    until(&mut scene, "From database filter active", 2000, |s| view_json(s)["positionCounter"] == "1 of 4");
    scene.pad(UiButton::PageDown);
    until(&mut scene, "Yours filter active", 2000, |s| view_json(s)["positionCounter"] == "1 of 2");
    // Conditional Not with appears on Double speed (shares $7E00A4 with Fast dash).
    let yours_facts = view_json(&mut scene)["inspector"]["facts"].as_array().unwrap().clone();
    let conflict = yours_facts.iter().find(|f| f["label"] == "Not with").expect("shared address conflict row");
    assert_eq!(conflict["value"], "Fast dash");
    scene.pad(UiButton::PageDown);
    until(&mut scene, "Active filter active", 2000, |s| view_json(s)["positionCounter"] == "1 of 2");
    scene.pad(UiButton::PageDown);
    until(&mut scene, "All filter active again", 2000, |s| view_json(s)["positionCounter"] == "1 of 6");

    // 3. Staged toggle (A) -> pendingApply == true without disk mutation -> Apply (Y) commits to disk.
    scene.pad(UiButton::Down);
    scene.wait(100);
    scene.pad(UiButton::Down);
    until(&mut scene, "focus moved to Start with all keys", 1500, |s| view_json(s)["inspector"]["name"] == "Start with all keys");
    scene.pad(UiButton::Accept);
    until(&mut scene, "cheat staged on", 2000, |s| view_json(s)["activeSummary"] == "3 of 6 active" && view_json(s)["pendingApply"] == true);
    let list_key = platform.cheat_game_list(Some(&snes_console), &ct_path).unwrap().unwrap();
    let disk_before = platform.model_load(MODEL_CHEAT_FILE, Some(&list_key.1), &format!("{}.json", list_key.0)).unwrap().unwrap();
    assert_eq!(disk_before["Cheats"][2]["Enabled"], false, "staged toggle does not write CheatFile before Apply");
    scene.pad(UiButton::Search);
    until(&mut scene, "Apply committed toggle", 2000, |s| view_json(s)["pendingApply"] == false);
    let disk_after = platform.model_load(MODEL_CHEAT_FILE, Some(&list_key.1), &format!("{}.json", list_key.0)).unwrap().unwrap();
    assert_eq!(disk_after["Cheats"][2]["Enabled"], true, "Apply saves toggle cleanly to CheatFile");

    // 4. Master toggle (MENU) staged -> Apply (Y) commits muted state -> restore master ON.
    scene.pad(UiButton::Menu);
    until(&mut scene, "master switch staged off", 2000, |s| view_json(s)["masterOn"] == false && view_json(s)["pendingApply"] == true);
    scene.pad(UiButton::Search);
    until(&mut scene, "master switch applied off", 2000, |s| view_json(s)["masterOn"] == false && view_json(s)["appliedSub"] == "Master switch OFF \u{00B7} Cheats muted");
    scene.pad(UiButton::Menu);
    scene.wait(100);
    scene.pad(UiButton::Search);
    until(&mut scene, "master switch restored on", 2000, |s| view_json(s)["masterOn"] == true && view_json(s)["pendingApply"] == false);

    // 5. Add cheat modal (VIEW) with invalid rejection then valid staged add -> Apply.
    scene.pad(UiButton::Options);
    until(&mut scene, "editor opened", 2000, |s| view_json(s)["editorOpen"] == true);
    let set_field = |s: &mut Scene<'_>, idx: i32, text: &str| {
        let obj = s.object("jobsModel") as *mut ToolModel;
        assert!(!obj.is_null());
        unsafe { Pin::new_unchecked(&mut *obj) }.eclipse_set_field(idx, &cxx_qt_lib::QString::from(text));
        s.wait(100);
    };
    set_field(&mut scene, 0, "Moon jump");
    set_field(&mut scene, 1, "BADCODE");
    click_named(&mut scene, "cheatEditorSave");
    until(&mut scene, "invalid code error shown", 2000, |s| {
        !view_json(s)["editorError"].as_str().unwrap_or("").is_empty() && view_json(s)["editorOpen"] == true
    });
    picture_at(&mut scene, 1920, 1200, &format!("cheats-editor-1920x1200-{backend}.png"));
    scene.resize(1280, 800);
    scene.wait(120);
    set_field(&mut scene, 1, "7E00F6:02");
    click_named(&mut scene, "cheatEditorSave");
    until(&mut scene, "added cheat staged in list", 2000, |s| view_json(s)["activeSummary"] == "4 of 7 active" && view_json(s)["editorOpen"] == false && view_json(s)["pendingApply"] == true);
    scene.pad(UiButton::Search);
    until(&mut scene, "added cheat applied", 2000, |s| view_json(s)["pendingApply"] == false);

    // 6. Headless Save .cht (fileDialogMode == 1) and Load .cht (fileDialogMode == 0) via fileCatching + fileAnswer.
    assert!(scene.set_property("jobsModel", "fileCatching", "true"));
    let exported_cht = world.root.join("headless-export.cht");
    click_named(&mut scene, "cheatsSaveChtBtn");
    wait_for(&mut scene, "jobsModel", "fileWaiting", "true", 2000);
    assert_eq!(scene.property("jobsModel", "fileDialogMode"), "1");
    assert_eq!(scene.property("jobsModel", "fileDialogDefaultSuffix"), "cht");
    assert!(scene.set_property("jobsModel", "fileAnswer", &exported_cht.display().to_string()));
    wait_for(&mut scene, "jobsModel", "fileWaiting", "false", 2000);
    until(&mut scene, "exported .cht exists", 2000, |_| exported_cht.exists());
    let exported_body = std::fs::read_to_string(&exported_cht).unwrap();
    assert!(exported_body.contains("Moon jump"), "exported .cht includes added cheat");

    let extra_cht = world.root.join("headless-import.cht");
    std::fs::write(&extra_cht, "cheats = 1\ncheat0_desc = \"Hyper dash\"\ncheat0_code = \"7E00FB09\"\ncheat0_enable = true\n").unwrap();
    click_named(&mut scene, "cheatsLoadChtBtn");
    wait_for(&mut scene, "jobsModel", "fileWaiting", "true", 2000);
    assert_eq!(scene.property("jobsModel", "fileDialogMode"), "0");
    assert!(scene.set_property("jobsModel", "fileAnswer", &extra_cht.display().to_string()));
    wait_for(&mut scene, "jobsModel", "fileWaiting", "false", 2000);
    until(&mut scene, "loaded .cht staged", 2000, |s| view_json(s)["activeSummary"] == "5 of 8 active" && view_json(s)["pendingApply"] == true);
    scene.pad(UiButton::Search);
    until(&mut scene, "loaded .cht applied", 2000, |s| view_json(s)["pendingApply"] == false);
    assert!(scene.set_property("jobsModel", "fileCatching", "false"));

    // 7. Libretro Cheats Browser -> systems/mode/search/selective import -> close cleanly.
    click_named(&mut scene, "dbBrowseButton");
    until(&mut scene, "browse overlay opened", 2000, |s| view_json(s)["browseOpen"] == true);
    assert_eq!(view_json(&mut scene)["browseRows"].as_array().unwrap().len(), 6);
    assert!(scene.tree().nodes.iter().any(|n| n.name == "browseSystemsList" && n.visible));
    assert!(scene.tree().nodes.iter().any(|n| n.name == "browseFilesList" && n.visible));
    assert!(crate::eclipse_board::painted(&scene.tree(), "browseModeAll").is_some());
    assert!(crate::eclipse_board::painted(&scene.tree(), "browseTargetTitle").is_some());
    picture_at(&mut scene, 1920, 1200, &format!("cheats-browse-1920x1200-{backend}.png"));
    scene.resize(1280, 800);
    scene.wait(120);
    click_named(&mut scene, "browseModeAll");
    until(&mut scene, "Full Database mode selected", 2000, |s| view_json(s)["browseMatchedOnly"] == false);
    click_named(&mut scene, "browseModeMatched");
    until(&mut scene, "Library Matches mode restored", 2000, |s| view_json(s)["browseMatchedOnly"] == true);
    click_named(&mut scene, "browseCloseButton");
    until(&mut scene, "browse overlay closed cleanly", 2000, |s| view_json(s)["browseOpen"] == false && s.property("screens", "shown") == "Tool");

    // 8. Edit via X (direct editor modal) & Remove via inspectorRemoveBtn -> #14 Question confirm -> Apply.
    scene.pad(UiButton::Screensaver);
    until(&mut scene, "edit modal opened", 2000, |s| view_json(s)["editorOpen"] == true && view_json(s)["editorTitle"] == "Edit cheat code");
    set_field(&mut scene, 0, "High jump");
    click_named(&mut scene, "cheatEditorSave");
    until(&mut scene, "edited cheat staged", 2000, |s| view_json(s)["editorOpen"] == false && view_json(s)["inspector"]["name"] == "High jump");
    click_named(&mut scene, "inspectorRemoveBtn");
    confirm_question(&mut scene);
    until(&mut scene, "cheat removed in working copy", 2000, |s| view_json(s)["activeSummary"] == "4 of 7 active" && view_json(s)["pendingApply"] == true);
    scene.pad(UiButton::Search);
    until(&mut scene, "removal applied", 2000, |s| view_json(s)["pendingApply"] == false);

    // Leave Tools -> Cheats cleanly.
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Home", 3000);

    // 8. Entry Point B: Game Page -> Cheats tab -> X All cheats -> #21 -> B returns to Page tab 5.
    let screens_obj = |s: &mut Scene<'_>| unsafe { Pin::new_unchecked(&mut *(s.object("screens") as *mut Screens)) };
    screens_obj(&mut scene).open_game(&cxx_qt_lib::QString::from(ct_path.as_str()));
    wait_for(&mut scene, "screens", "shown", "Page", 3000);
    until(&mut scene, "Cheats tab button shown", 3000, |s| s.tree().nodes.iter().any(|n| n.name == "tab.5" && n.visible));
    click_named(&mut scene, "tab.5");
    until(&mut scene, "Game Page Cheats tab shown", 3000, |s| s.tree().nodes.iter().any(|n| n.name == "pageRow.0" && n.visible));
    scene.wait(120);
    scene.pad(UiButton::Screensaver);
    wait_for(&mut scene, "screens", "shown", "Tool", 3000);
    wait_for(&mut scene, "jobsModel", "eclipseScreen", "8", 3000);
    until(&mut scene, "Chrono Trigger loaded from GamePage", 3000, |s| view_json(s)["gameTitle"] == "Chrono Trigger (USA)");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Page", 3000);
    assert_eq!(scene.property("screens", "pageAt"), "cheats");

    // 9. Entry Point C: Pause Card -> Cheats + live runtime session reload verification.
    let player_cores = world.dir("Home/Cores");
    let core_path = world.player_core(&player_cores);
    let tst_path = world.dir("Roms").join("SessionTest.tst");
    std::fs::write(&tst_path, emusen_client_fixture::image(&[1, 2, 3, 4])).unwrap();
    let rt_cfg = Config { player_cores: Some(vec![player_cores.to_str().unwrap().into()]), ..Config::default() };
    let api = Api::load(library()).unwrap();
    let rt = Runtime::new(&api, &rt_cfg).unwrap();
    rt.core_approve(&emusen_client_fixture::cores::sha256(&core_path)).unwrap();
    let tst_str = tst_path.to_string_lossy().into_owned();
    let opened = rt.open(&Open { path: Some(tst_str.clone()), ..Open::default() }).unwrap();
    let tst_console = rt.session_info(opened).unwrap().console;
    let tst_key = platform.cheat_game_list(Some(&tst_console), &tst_str).unwrap().unwrap();
    platform.model_save(MODEL_CHEAT_FILE, Some(&tst_key.1), &format!("{}.json", tst_key.0), &json!({
        "Cheats": [
            { "Kind": "RamPoke", "Description": "Hold byte", "Enabled": true, "Writes": [{ "Space": "RAM", "Address": "2", "Value": "5A", "Width": 1, "Type": "Set" }] },
            { "Kind": "RamPoke", "Description": "Extra code", "Enabled": false, "Writes": [{ "Space": "RAM", "Address": "3", "Value": "10", "Width": 1, "Type": "Set" }] }
        ]
    })).unwrap();
    let given = emusen_qt_models::cheats::give(&platform, &rt, opened, &tst_str).unwrap().expect("given");
    assert_eq!(given.list.entries().len(), 2);
    assert_eq!(emusen_qt_models::cheats::master(&rt, opened).unwrap(), true);
    emusen_qt_models::cheats::set_master(&rt, opened, false).unwrap();
    assert_eq!(emusen_qt_models::cheats::master(&rt, opened).unwrap(), false);
    platform.model_save(MODEL_CHEAT_FILE, Some(&tst_key.1), &format!("{}.json", tst_key.0), &json!({
        "Cheats": [
            { "Kind": "RamPoke", "Description": "Hold byte", "Enabled": true, "Writes": [{ "Space": "RAM", "Address": "2", "Value": "5A", "Width": 1, "Type": "Set" }] }
        ]
    })).unwrap();
    let reloaded = emusen_qt_models::cheats::reload(&platform, &rt, opened, &tst_str).unwrap().unwrap();
    assert_eq!(reloaded.list.entries().len(), 1);
    let svc = rt.session_service(opened, 0).unwrap();
    let listed = svc.cheat_op(opened, consts::CHEAT_LIST, &json!({})).unwrap();
    assert_eq!(listed["cheats"].as_array().unwrap().len(), 1);
    rt.close(opened).unwrap();

    // Verify PauseCard screen transition in QML (`Pause` -> `Tool("cheats")` -> `Pause` back).
    assert!(scene.set_property("screens", "pauseGame", &ct_path));
    screens_obj(&mut scene).play();
    wait_for(&mut scene, "screens", "shown", "Game", 2000);
    screens_obj(&mut scene).menu();
    wait_for(&mut scene, "screens", "shown", "Pause", 2000);
    screens_obj(&mut scene).open_cheats();
    wait_for(&mut scene, "screens", "shown", "Tool", 3000);
    wait_for(&mut scene, "jobsModel", "eclipseScreen", "8", 3000);
    until(&mut scene, "Pause opens Chrono Trigger cheats", 3000, |s| view_json(s)["gameTitle"] == "Chrono Trigger (USA)");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "screens", "shown", "Pause", 2000);
}
