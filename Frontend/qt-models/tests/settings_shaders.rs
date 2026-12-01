//! Settings ▸ Display ▸ Shaders and Shader levers, and a console's Shader levers, without Qt (EmuSen_Qt.md §7.7): the
//! shaders a console may draw with as a page of choices, the choice stored in its `ScreenFilter` with the recent list,
//! and the levers of the shader it draws with, as the base reports them, stored in `ShaderParameters`.

use emusen_kit_core::settings::RowKind;
use emusen_qt_models::consoles::Console;
use emusen_qt_models::settings::{self, Model, Outcome, Preview, SettingsSource, SettingsView};
use emusen_qt_models::settings_card::CardPage;
use serde_json::{json, Value};

const ROWS: &str = include_str!("../../../Platform/galaxia/data/frontend_settings.json");

fn f(v: f32) -> u64 {
    u64::from(v.to_bits())
}

fn parameter(id: &str, description: &str, initial: f32, minimum: f32, maximum: f32, step: f32) -> Value {
    json!({"id": id, "description": description, "initial": f(initial), "minimum": f(minimum), "maximum": f(maximum), "step": f(step)})
}

struct Fake {
    graphics: Value,
}

impl SettingsSource for Fake {
    fn rows(&self) -> Result<Value, String> {
        Ok(serde_json::from_str(ROWS).unwrap())
    }
    fn load(&self, model: Model) -> Result<Value, String> {
        Ok(if model == Model::App { json!({}) } else { self.graphics.clone() })
    }
    fn save(&self, _: Model, _: &Value) -> Result<(), String> {
        Ok(())
    }
    fn catalogue(&self) -> Result<Value, String> {
        Ok(json!({
            "filters": [
                {"key": "CRT", "name": "CRT", "consoles": ["NES"], "credit": "a credit", "defaults": {"NES": {"gamma": f(2.2)}},
                 "settings": [
                    {"id": "quality", "description": "Quality", "initial": f(1.0), "minimum": f(0.0), "maximum": f(2.0), "step": f(1.0), "choices": ["Performance", "Balanced", "Accurate"]},
                    {"id": "gamma", "description": "Tube gamma", "initial": f(2.4), "minimum": f(2.0), "maximum": f(2.8), "step": f(0.05), "choices": null}]},
                {"key": "LCD", "name": "Game Boy LCD", "consoles": ["GB"], "settings": []},
                {"key": "effect.None.nearest", "name": "None", "consoles": null, "settings": []}
            ],
            "screens": [{"console": "NES", "kind": "Television"}, {"console": "GB", "kind": "Lcd"}]
        }))
    }
    fn outputs(&self) -> Vec<String> {
        Vec::new()
    }
    fn folders(&self) -> std::collections::BTreeMap<String, String> {
        Default::default()
    }
    fn pack(&self) -> Vec<String> {
        vec!["crt/crt_glow.slangp".into(), "handheld/lcd_grid.slangp".into(), "tint.slangp".into()]
    }
    fn preset_parameters(&self, path: &str) -> Result<Vec<Value>, String> {
        match path {
            "crt/crt_glow.slangp" => Ok(vec![parameter("heading", "--- Glow ---", 0.0, 0.0, 0.0, 0.0), parameter("glow", "Glow strength", 0.5, 0.0, 1.0, 0.0)]),
            "tint.slangp" => Err("tint.slang could not be read".into()),
            _ => Ok(Vec::new()),
        }
    }
}

fn view(graphics: Value) -> SettingsView {
    let mut view = SettingsView::new();
    view.read = settings::read(&Fake { graphics }).unwrap();
    view.read.consoles.consoles = ["NES", "GB"].map(|c| Console { console: c.into(), name: format!("{c} name"), engines: vec!["Engine".into()], ..Console::default() }).to_vec();
    view
}

fn open_console_levers(view: &mut SettingsView, console: &str) {
    assert_eq!(view.open_shader_consoles(true), Outcome::Opened);
    let at = index(view, &format!("shaders:{console}"));
    assert_eq!(view.choose(at), Outcome::Opened);
}

fn index(view: &SettingsView, id: &str) -> usize {
    view.rows().iter().position(|r| r.id == id).unwrap_or_else(|| panic!("no row {id}: {:?}", view.rows().iter().map(|r| r.id.clone()).collect::<Vec<_>>()))
}

fn shown(view: &SettingsView) -> Vec<(String, String, RowKind, bool)> {
    view.rows().into_iter().map(|r| (r.label, r.value, r.kind, r.marked)).collect()
}

#[test]
fn qt_7_7_shaders_lists_a_console_s_recent_built_in_and_pack_shaders_and_stores_the_one_chosen() {
    use emusen_qt_models::settings_shaders::ShadersBoard;
    let mut v = view(json!({"Consoles": {"NES": {"ScreenFilter": "CRT"}}, "RecentShaders": {"NES": ["slang:gone.slangp", "CRT"]}}));
    // Reference ShaderConsoles/Shaders page flow (used by Reference UI Tools -> Shaders).
    assert_eq!(v.open_shader_consoles(false), Outcome::Opened);
    assert_eq!(v.trail(), ["Display", "Shaders"]);
    assert_eq!(shown(&v), [("NES name".into(), "CRT".into(), RowKind::Opens, false), ("GB name".into(), "None".into(), RowKind::Opens, false)]);
    assert_eq!(v.pane(0).sentence, "NES name · CRT");
    assert_eq!(v.choose(0), Outcome::Opened);
    assert_eq!(v.trail(), ["Display", "Shaders", "NES name"]);
    assert_eq!(v.help(), emusen_qt_models::help::Screen::SettingsChoices);
    let rows = shown(&v);
    let labels: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(labels, ["Recently used", "CRT", "Built into EmuSen", "CRT", "None", "The shader pack", "tint", "crt", "crt glow", "handheld", "lcd grid"]);
    assert_eq!(rows[1], ("CRT".into(), "Default".into(), RowKind::Choice, true));
    assert!(rows[0].2 == RowKind::Action && v.rows()[0].held);
    assert_eq!(v.pane(index(&v, "shader:slang:crt/crt_glow.slangp")).sentence, "crt/crt_glow.slangp");
    assert_eq!(v.pane(index(&v, "shader:CRT")).sentence, "a credit");
    let glow_row = index(&v, "shader:slang:crt/crt_glow.slangp");
    let Outcome::All(outcomes) = v.choose(glow_row) else { panic!("a choice saves and reads again") };
    assert_eq!(outcomes, [Outcome::Saved(Model::Graphics, v.read.graphics.clone()), Outcome::Reread]);
    assert_eq!(v.read.graphics["Consoles"]["NES"]["ScreenFilter"], "slang:crt/crt_glow.slangp");
    assert_eq!(v.read.graphics["RecentShaders"]["NES"], json!(["slang:crt/crt_glow.slangp", "slang:gone.slangp", "CRT"]));
    let marked: Vec<String> = v.rows().into_iter().filter(|r| r.marked).map(|r| r.id).collect();
    assert_eq!(marked, ["recent:slang:crt/crt_glow.slangp", "shader:slang:crt/crt_glow.slangp"]);
    assert_eq!(v.choose(index(&v, "shader:None")), Outcome::Saved(Model::Graphics, v.read.graphics.clone()));
    assert_eq!(v.read.graphics["Consoles"]["NES"]["ScreenFilter"], "None");
    v.read.graphics = json!({"Consoles": {"NES": {"ScreenFilter": "CRT"}}, "RecentShaders": {"NES": ["slang:gone.slangp", "CRT"]}});

    let mut board = ShadersBoard::open_immediate(&v, 0);
    assert!(board.set_console_in_memory(&v, 0));
    board.set_source_in_memory(&v, 0);
    let builtin_all = board.source_items(&v, 0);
    let builtin_names: Vec<&str> = builtin_all.iter().map(|p| p.name.as_str()).collect();
    assert!(!builtin_names.contains(&"Game Boy LCD"), "the GB's LCD is not offered to the NES");
    assert!(builtin_names.contains(&"CRT") && builtin_names.contains(&"None"));
    let none_cat = builtin_all.iter().find(|p| p.stored == "None").unwrap().category;

    board.set_source_in_memory(&v, 1);
    board.set_category_in_memory(&v, 1);
    let pack_items = board.visible_items(&v);
    let glow = pack_items.iter().position(|p| p.stored == "slang:crt/crt_glow.slangp").unwrap();
    board.focused_preset = glow;
    board.preview_stored = Some("slang:crt/crt_glow.slangp".into());
    assert!(matches!(board.apply_current(&mut v), Outcome::All(_)));
    assert_eq!(v.read.graphics["Consoles"]["NES"]["ScreenFilter"], "slang:crt/crt_glow.slangp");
    assert_eq!(v.read.graphics["RecentShaders"]["NES"], json!(["slang:crt/crt_glow.slangp", "slang:gone.slangp", "CRT"]));

    board.set_source_in_memory(&v, 0);
    board.set_category_in_memory(&v, none_cat);
    let builtin_items = board.visible_items(&v);
    let none = builtin_items.iter().position(|p| p.stored == "None").unwrap();
    board.focused_preset = none;
    board.preview_stored = Some("None".into());
    assert!(matches!(board.apply_current(&mut v), Outcome::Saved(..)));
    assert_eq!(v.read.graphics["Consoles"]["NES"]["ScreenFilter"], "None");
}

#[test]
fn qt_7_7_a_recent_list_keeps_the_newest_five() {
    use emusen_qt_models::settings_shaders::ShadersBoard;
    let mut v = view(json!({"RecentShaders": {"NES": ["CRT", "None", "slang:tint.slangp", "slang:a", "slang:b"]}}));
    let mut board = ShadersBoard::open_immediate(&v, 0);
    assert!(board.set_console_in_memory(&v, 0));
    board.set_source_in_memory(&v, 1);
    board.set_category_in_memory(&v, 2);
    let lcd = board.visible_items(&v).iter().position(|p| p.stored == "slang:handheld/lcd_grid.slangp").unwrap();
    board.focused_preset = lcd;
    board.preview_stored = Some("slang:handheld/lcd_grid.slangp".into());
    board.apply_current(&mut v);
    assert_eq!(v.read.graphics["RecentShaders"]["NES"], json!(["slang:handheld/lcd_grid.slangp", "CRT", "None", "slang:tint.slangp", "slang:a"]));
}

#[test]
fn qt_7_7_a_pack_preset_s_levers_are_its_parameters_each_a_slider_saved_and_set_on_the_picture() {
    let mut view = view(json!({"Consoles": {"NES": {"ScreenFilter": "slang:crt/crt_glow.slangp"}}}));
    open_console_levers(&mut view, "NES");
    assert_eq!(view.trail(), ["Display", "Shader levers", "NES name"]);
    // A parameter with no range heads its group; the rest are sliders at the preset's own value.
    assert_eq!(shown(&view), [("--- Glow ---".into(), String::new(), RowKind::Action, false), ("Glow strength".into(), "0.5".into(), RowKind::Slider, false)]);
    assert!(view.rows()[0].held);
    assert_eq!(view.slider(0), None);
    // No step of its own: the kit's hundredth of the range.
    assert_eq!(view.slider(1), Some([0.0, 1.0, 0.01, 0.5]));
    let pane = view.pane(1);
    assert_eq!((pane.sentence.as_str(), pane.preview, pane.caption.as_str()), ("0.5 is the shader's own value.", Preview::Picture, "The last game · live preview"));

    let lever = |value: f32| Outcome::Lever { console: "NES".into(), id: "glow".into(), value };
    let Outcome::All(outcomes) = view.step(1, 1) else { panic!("a step saves and sets the picture") };
    assert_eq!(outcomes, [Outcome::Saved(Model::Graphics, view.read.graphics.clone()), lever(0.51)]);
    assert_eq!(view.read.graphics["ShaderParameters"]["NES"]["slang:crt/crt_glow.slangp"]["glow"], "0.51");
    assert_eq!(view.rows()[1].value, "0.51");
    let Outcome::All(outcomes) = view.slide(1, 7.0) else { panic!("a slide saves") };
    assert_eq!(outcomes[1], lever(1.0), "held inside the range");
    // Back at the shader's own value, the value is forgotten.
    let Outcome::All(outcomes) = view.slide(1, 0.5) else { panic!("a slide saves") };
    assert_eq!(outcomes[1], lever(0.5));
    assert_eq!(view.read.graphics["ShaderParameters"], json!({}), "nothing kept at the shader's own value");
}

#[test]
fn qt_7_7_a_built_in_filter_s_levers_are_its_catalogue_settings_at_the_console_s_own_values() {
    let mut view = view(json!({"Consoles": {"NES": {"ScreenFilter": "CRT"}}, "ShaderParameters": {"NES": {"CRT": {"quality": "2"}}}}));
    open_console_levers(&mut view, "NES");
    assert_eq!(shown(&view), [("Quality".into(), "Accurate".into(), RowKind::Steps, false), ("Tube gamma".into(), "2.2".into(), RowKind::Slider, false)]);
    let gamma = view.slider(1).unwrap();
    assert!((gamma[0] - 2.0).abs() < 1e-6 && (gamma[1] - 2.8).abs() < 1e-6 && (gamma[2] - 0.05).abs() < 1e-6 && (gamma[3] - 2.2).abs() < 1e-6, "{gamma:?}");
    assert_eq!(view.pane(1).sentence, "2.2 is the shader's own value.", "the console's own default");
    // A setting of named values steps through them, round.
    let Outcome::All(outcomes) = view.step(0, 1) else { panic!("a step saves") };
    assert_eq!(outcomes[1], Outcome::Lever { console: "NES".into(), id: "quality".into(), value: 0.0 });
    assert_eq!(view.rows()[0].value, "Performance");
    assert_eq!(view.read.graphics["ShaderParameters"]["NES"]["CRT"]["quality"], "0");
}

#[test]
fn qt_7_7_a_shader_without_levers_or_whose_levers_cannot_be_read_says_so() {
    let mut bad = view(json!({"Consoles": {"NES": {"ScreenFilter": "slang:tint.slangp"}}}));
    open_console_levers(&mut bad, "NES");
    assert_eq!(shown(&bad), [("tint.slang could not be read".into(), String::new(), RowKind::Action, false)]);
    let mut none = view(json!({"Consoles": {"NES": {"ScreenFilter": "effect.None.nearest"}}}));
    open_console_levers(&mut none, "NES");
    assert_eq!(shown(&none), [("This shader has no levers.".into(), String::new(), RowKind::Action, false)]);
    assert!(none.rows()[0].held);
    assert_eq!(none.choose(0), Outcome::Nothing);
}

#[test]
fn qt_7_7_a_console_s_own_shader_levers_row_opens_its_levers() {
    let mut view = view(json!({"Consoles": {"NES": {"ScreenFilter": "CRT"}}}));
    let consoles = view.sections().iter().position(|s| s == "Consoles").unwrap();
    view.choose_section(consoles);
    view.choose(index(&view, "console:NES"));
    assert!(
        !view.rows().iter().any(|r| matches!(r.id.as_str(), "crtprofile" | "consolelevers" | "shader" | "shaderlevers" | "screen")),
        "Settings -> Consoles omits shader rows: {:?}",
        view.rows().iter().map(|r| &r.id).collect::<Vec<_>>()
    );
    open_console_levers(&mut view, "NES");
    assert_eq!(view.trail(), ["Display", "Shader levers", "NES name"]);
    assert_eq!(view.rows().iter().map(|r| r.label.clone()).collect::<Vec<_>>(), ["Quality", "Tube gamma"]);
    view.card_open(CardPage::Display, "NES");
    let card_levers = view.card_rows().rows.iter().position(|r| r.key == "shaderlevers").expect("shaderlevers on Pause Display");
    assert_eq!(view.card_settings_act(card_levers, 0), Outcome::Opened);
    assert_eq!(view.card_rows().title, "Shader levers");
}

/// The base's own reads, over a pack the test writes: the presets listed by their paths in the pack's folder, a link
/// not followed; a preset's parameters as its passes declare them, its own values over theirs; a pass that cannot be
/// read said in the reader's words.
#[test]
fn qt_7_7_the_pack_and_a_preset_s_parameters_are_read_through_the_platform_library() {
    use emusen_platform_client::galaxia::consts::DIR_SHADERS;
    let _world = emusen_client_fixture::World::new("models-settings-shaders");
    let platform = emusen_platform_client::Platform::load(emusen_client_fixture::library()).unwrap();
    let pack = platform.directory(DIR_SHADERS).unwrap().expect("the pack's folder");
    std::fs::create_dir_all(pack.join("Test/deeper")).unwrap();
    let shader = "#version 450\n#pragma parameter tint \"Tint toward magenta\" 1.0 0.0 1.0 0.05\n#pragma parameter width \"Width\" 2.0 1.0 4.0 0.0\n#pragma stage vertex\nvoid main() {}\n#pragma stage fragment\nvoid main() {}\n";
    std::fs::write(pack.join("Test/tint.slang"), shader).unwrap();
    std::fs::write(pack.join("Test/magenta_tint.slangp"), "shaders = 1\nshader0 = tint.slang\nwidth = 3.0\n").unwrap();
    std::fs::write(pack.join("Test/deeper/Broken.SLANGP"), "shaders = 1\nshader0 = missing.slang\n").unwrap();
    std::fs::write(pack.join("Test/notes.txt"), "not a preset").unwrap();
    std::os::unix::fs::symlink(pack.join("Test"), pack.join("Linked")).unwrap();

    let source = emusen_qt_models::settings_source::ClientSettings::open(&emusen_client_fixture::library().display().to_string()).unwrap();
    assert_eq!(source.pack(), ["Test/deeper/Broken.SLANGP", "Test/magenta_tint.slangp"]);
    let read = source.preset_parameters("Test/magenta_tint.slangp").unwrap();
    assert_eq!(read, [parameter("tint", "Tint toward magenta", 1.0, 0.0, 1.0, 0.05), parameter("width", "Width", 3.0, 1.0, 4.0, 0.0)]);
    let broken = source.preset_parameters("Test/deeper/Broken.SLANGP").unwrap_err();
    assert!(broken.contains("missing.slang"), "the reader's words: {broken}");

    // Read with the settings: the levers of the preset the console draws with.
    let file = platform.file(emusen_platform_client::galaxia::consts::FILE_GRAPHICS).unwrap();
    let graphics = json!({"Consoles": {"NES": {"ScreenFilter": "slang:Test/magenta_tint.slangp"}}});
    platform.model_save(emusen_platform_client::galaxia::consts::MODEL_GRAPHICS_CONFIG, None, file.file_name().unwrap().to_str().unwrap(), &graphics).unwrap();
    let read = settings::read(&source).unwrap();
    assert_eq!(read.pack.len(), 2);
    assert_eq!(read.levers.keys().collect::<Vec<_>>(), ["slang:Test/magenta_tint.slangp"]);
    assert_eq!(read.levers["slang:Test/magenta_tint.slangp"].as_ref().map(Vec::len), Ok(2));
}

#[test]
fn qt_7_7_eclipse_shaders_board_state_favourites_pack_and_sliders() {
    use emusen_platform_client::galaxia::consts::DIR_SHADERS;
    use emusen_qt_models::settings_shaders::{ShadersBoard, ShadersOutcome};

    let _world = emusen_client_fixture::World::new("models-eclipse-shaders-board");
    let lib_str = emusen_client_fixture::library().display().to_string();
    let platform = emusen_platform_client::Platform::load(emusen_client_fixture::library()).unwrap();
    let pack = platform.directory(DIR_SHADERS).unwrap().expect("shaders dir");
    std::fs::create_dir_all(pack.join("pack/crt")).unwrap();
    let shader = "#version 450\n#pragma parameter glow \"Glow\" 0.5 0.0 1.0 0.05\n#pragma stage vertex\nvoid main() {}\n#pragma stage fragment\nvoid main() {}\n";
    std::fs::write(pack.join("pack/crt/test_glow.slang"), shader).unwrap();
    std::fs::write(pack.join("pack/crt/test_glow.slangp"), "shaders = 1\nshader0 = test_glow.slang\n").unwrap();
    std::fs::create_dir_all(pack.join("custom")).unwrap();
    std::fs::write(pack.join("custom/user.slang"), shader).unwrap();
    std::fs::write(pack.join("custom/user.slangp"), "shaders = 1\nshader0 = user.slang\n").unwrap();

    let source = emusen_qt_models::settings_source::ClientSettings::open(&lib_str).unwrap();
    let mut v = SettingsView::new();
    v.read = settings::read(&source).unwrap();
    v.read.consoles.consoles = vec![Console { console: "SNES".into(), name: "Super Nintendo".into(), engines: vec!["Engine".into()], ..Console::default() }];
    v.read.graphics["Consoles"]["SNES"]["ScreenFilter"] = json!("slang:pack/crt/test_glow.slangp");
    v.read.graphics["RecentShaders"]["SNES"] = json!(["slang:pack/crt/test_glow.slangp", "slang:custom/user.slangp", "CRT"]);
    v.read.graphics["ShaderParameters"]["SNES"] = json!({"slang:pack/crt/test_glow.slangp": {"glow": "0.8"}, "slang:custom/user.slangp": {"glow": "0.3"}});

    let mut board = ShadersBoard::open(&v, &lib_str, 2);
    let snap = board.to_json(&v, &lib_str, false);
    assert_eq!(snap["categories"].as_array().unwrap().len(), 8);
    let snes = snap["consoles"].as_array().unwrap().iter().find(|c| c["console"] == "SNES").unwrap();
    assert_eq!(snes["activeShader"], "test glow");
    assert!(snap.get("scopes").is_none());
    let dump = snap.to_string();
    assert!(!dump.contains("Every console"));
    assert!(!dump.contains("All Televisions"));
    assert!(!dump.contains("ms of each"), "unmeasured timing omitted");
    assert!(!dump.contains("This game"));
    assert!(!dump.contains("Newer pack"));
    assert!(!dump.contains("Get it"));

    board.set_source(&v, &lib_str, 1);
    assert!(board.toggle_favourite(&v, &lib_str));
    let reopened = ShadersBoard::open(&v, &lib_str, 2);
    assert_eq!(reopened.category_counts(&v)[0], 1, "favourites persisted in sidecar");

    assert!(board.step_split(0.1));
    let out = board.step_slider(&mut v, &lib_str, 0, 1).expect("live glow slider");
    assert_eq!(out.0, "glow");
    board.param_search = "missing".to_owned();
    assert!(board.to_json(&v, &lib_str, false)["sliders"].as_array().unwrap().is_empty());
    board.param_search.clear();
    let reset_outs = board.reset_params_in_memory(&mut v);
    assert!(matches!(reset_outs, Outcome::All(_) | Outcome::Saved(..)));
    assert_eq!(v.read.graphics["ShaderParameters"]["SNES"].get("slang:pack/crt/test_glow.slangp"), None);
    board.focus_zone = 2;
    board.pack_btn = 0;
    assert!(matches!(board.accept(&mut v, &lib_str), ShadersOutcome::OpenFolder));
    board.remove_pack(&mut v, &lib_str).unwrap();
    assert!(!pack.join("pack").exists(), "managed pack folder removed");
    assert!(pack.join("custom/user.slangp").exists(), "sibling user preset preserved");
    assert!(pack.join("custom/user.slang").exists(), "sibling user shader preserved");
    assert_eq!(v.read.pack, vec!["custom/user.slangp".to_owned()]);
    assert_eq!(v.read.graphics["Consoles"]["SNES"]["ScreenFilter"], "None");
    assert_eq!(v.read.graphics["RecentShaders"]["SNES"], json!(["slang:custom/user.slangp", "CRT"]));
    assert!(v.read.graphics["ShaderParameters"]["SNES"].get("slang:pack/crt/test_glow.slangp").is_none());
    assert_eq!(v.read.graphics["ShaderParameters"]["SNES"]["slang:custom/user.slangp"]["glow"], "0.3");
}

#[test]
fn qt_7_7_pack_path_traversal_and_symlink_guards() {
    use emusen_qt_models::settings::SettingsSource;
    use emusen_qt_models::settings_shaders::{is_managed_pack_rel, is_safe_pack_rel, ShadersBoard};

    assert!(is_safe_pack_rel("pack/crt/a.slangp"));
    assert!(is_safe_pack_rel("custom/user.slangp"));
    for bad in ["", ".", "/pack/a.slangp", "\\pack\\a.slangp", "./pack/crt/a.slangp", ".\\pack\\crt\\a.slangp", "pack/./crt/a.slangp", "pack\\.\\crt\\a.slangp", "pack/../user.slangp", "../etc/passwd", "pack\\..\\user.slangp"] {
        assert!(!is_safe_pack_rel(bad), "expected unsafe: {bad:?}");
        assert!(!is_managed_pack_rel(bad), "expected non-managed: {bad:?}");
    }
    assert!(is_managed_pack_rel("pack/crt/a.slangp"));
    assert!(!is_managed_pack_rel("custom/user.slangp"));

    let world = emusen_client_fixture::World::new("models-shader-traversal-guard");
    let custom = world.dir("custom_target");
    let kept_file = custom.join("kept.txt");
    std::fs::write(&kept_file, b"keep").unwrap();
    let link = world.root.join("pack");
    std::os::unix::fs::symlink(&custom, &link).unwrap();
    ShadersBoard::remove_pack_dir(&link).unwrap();
    assert!(kept_file.exists(), "remove_pack_dir must never follow symlinks into target dirs");

    let source = emusen_qt_models::settings_source::ClientSettings::open(&emusen_client_fixture::library().display().to_string()).unwrap();
    assert!(source.preset_parameters("../outside.slangp").is_err(), "preset_parameters must reject parent traversal");
}

#[test]
fn favourites_toggled_while_loading_merge_with_disk_on_open() {
    use emusen_qt_models::settings_shaders::{ShadersBoard, ShadersOpenData};

    let source = Fake {
        graphics: json!({
            "Consoles": { "SNES": { "ScreenFilter": "None" } },
            "ConsoleShaders": {},
            "ShaderParameters": {},
            "RecentShaders": {},
        }),
    };
    let mut v = SettingsView::new();
    v.read = settings::read(&source).unwrap();
    v.read.consoles.consoles = vec![Console { console: "SNES".into(), name: "Super Nintendo".into(), engines: vec!["Engine".into()], ..Console::default() }];
    v.read.catalogue = json!({
        "filters": [
            { "key": "CRT", "name": "CRT", "passes": [], "settings": [] },
            { "key": "Scanlines", "name": "Scanlines", "passes": [], "settings": [] }
        ],
        "screens": [{ "console": "SNES", "kind": "Television" }]
    });

    let mut board = ShadersBoard::open_immediate(&v, 2);
    assert!(!board.favourites_loaded);
    assert!(board.set_console_in_memory(&v, 0));
    board.category = 1;
    board.focused_preset = 0;
    let first_stored = board.visible_items(&v)[0].stored.clone();
    let (pre_favs, loaded) = board.toggle_favourite_in_memory(&v).expect("pre-open delta");
    assert!(!loaded);
    assert_eq!(pre_favs, vec![first_stored.clone()]);

    let data = ShadersOpenData {
        favourites: Some(vec!["Existing".to_owned()]),
        ..Default::default()
    };
    let to_persist = board.apply_open_data(data, &v).expect("merged deltas must persist after open scan");
    assert!(board.favourites_loaded);
    assert_eq!(to_persist, vec!["Existing".to_owned(), first_stored.clone()]);
    assert_eq!(board.favourites, vec!["Existing".to_owned(), first_stored]);

    // Zone 0/2/5 D-pad navigation has no traps: Zone 0 left enters console sidebar, Zone 2 right exits pack card, Zone 5 up returns above.
    board.focus_zone = 0;
    board.set_source_in_memory(&v, 0);
    board.nav_in_memory(&v, -1, 0);
    assert_eq!(board.focus_zone, 1);
    board.focus_zone = 2;
    board.pack_btn = 1;
    board.nav_in_memory(&v, 1, 0);
    assert_ne!(board.focus_zone, 2);
    board.focus_zone = 5;
    board.nav_in_memory(&v, 0, -1);
    assert!(matches!(board.focus_zone, 3 | 8));
}

fn make_zip(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        for (name, body, mode) in entries {
            let mut opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            if let Some(m) = mode {
                opts = opts.unix_permissions(*m);
            }
            writer.start_file(*name, opts).unwrap();
            writer.write_all(body).unwrap();
        }
        writer.finish().unwrap();
    }
    buf.into_inner()
}

struct PackServer {
    pack_url: String,
    held_url: String,
    fail_url: String,
    badzip_url: String,
    held_hits: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

fn spawn_pack_server() -> PackServer {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    };

    const SLANG: &str = concat!(
        "#version 450\n",
        "#pragma parameter glow \"Glow\" 0.5 0.0 1.0 0.05\n",
        "#pragma stage vertex\nvoid main() {}\n",
        "#pragma stage fragment\nvoid main() {}\n",
    );
    let zip_one = make_zip(&[
        ("slang-shaders-master/crt/synth_crt.slang", SLANG.as_bytes(), None),
        ("slang-shaders-master/crt/synth_crt.slangp", b"shaders = 1\nshader0 = synth_crt.slang\n", None),
    ]);
    let zip_two = make_zip(&[
        ("slang-shaders-master/handheld/synth_lcd.slang", SLANG.as_bytes(), None),
        ("slang-shaders-master/handheld/synth_lcd.slangp", b"shaders = 1\nshader0 = synth_lcd.slang\n", None),
    ]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let held_hits = Arc::new(AtomicUsize::new(0));
    let stop_bg = stop.clone();
    let held_hits_bg = held_hits.clone();
    std::thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        let mut first = true;
        while !stop_bg.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut req_buf = [0u8; 1024];
                    let _ = stream.read(&mut req_buf);
                    let req = String::from_utf8_lossy(&req_buf);
                    let path = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/");
                    if path == "/fail" {
                        let _ = stream.write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 4\r\nConnection: close\r\n\r\nfail");
                    } else if path == "/badzip" {
                        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 16\r\nConnection: close\r\n\r\n<html>404</html>");
                    } else if path == "/held" {
                        held_hits_bg.fetch_add(1, Ordering::AcqRel);
                        let stop_conn = stop_bg.clone();
                        std::thread::spawn(move || {
                            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10000\r\nConnection: close\r\n\r\nPK\x03\x04partial");
                            let _ = stream.flush();
                            for _ in 0..100 {
                                if stop_conn.load(Ordering::Acquire) {
                                    break;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(50));
                                if stream.write_all(b"x").is_err() {
                                    break;
                                }
                            }
                        });
                    } else {
                        let body = if first {
                            first = false;
                            &zip_one
                        } else {
                            &zip_two
                        };
                        let hdr = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                        let _ = stream.write_all(hdr.as_bytes());
                        let _ = stream.write_all(body);
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    PackServer {
        pack_url: format!("http://{addr}/pack.zip"),
        held_url: format!("http://{addr}/held"),
        fail_url: format!("http://{addr}/fail"),
        badzip_url: format!("http://{addr}/badzip"),
        held_hits,
        stop,
    }
}

fn patch_single_entry_uncompressed_size(zip: &mut [u8], new_size: u32) {
    let le = new_size.to_le_bytes();
    let lfh = zip.windows(4).position(|w| w == b"PK\x03\x04").expect("local file header");
    zip[lfh + 22..lfh + 26].copy_from_slice(&le);
    let cdh = zip.windows(4).position(|w| w == b"PK\x01\x02").expect("central directory header");
    zip[cdh + 24..cdh + 28].copy_from_slice(&le);
}

#[test]
fn pack_zip_extracts_flat_and_nested_archives_safely() {
    use emusen_qt_models::shader_pack::{extract_shader_pack_zip, ExtractStats};

    let world = emusen_client_fixture::World::new("models-shader-pack-extract");
    let dest = world.dir("Shaders").join("pack");
    let flat_files: [(&str, &[u8]); 3] = [
        ("crt/glow.slang", b"shader"),
        ("crt/glow.slangp", b"shaders = 1\nshader0 = glow.slang\n"),
        ("tint.slangp", b"shaders = 1\nshader0 = crt/glow.slang\n"),
    ];
    let flat_entries: Vec<(&str, &[u8], Option<u32>)> = flat_files.iter().map(|(k, v)| (*k, *v, None)).collect();
    let flat_zip = make_zip(&flat_entries);
    let expected_flat_bytes: u64 = flat_files.iter().map(|(_, v)| v.len() as u64).sum();
    let stats = extract_shader_pack_zip(&flat_zip, &dest).unwrap();
    assert_eq!(stats, ExtractStats { files: 3, presets: 2, bytes: expected_flat_bytes });
    assert_eq!(std::fs::read_to_string(dest.join("crt/glow.slang")).unwrap(), "shader");
    assert!(dest.join("tint.slangp").is_file());

    let nested_files: [(&str, &[u8]); 4] = [
        ("slang-shaders-master/crt/royale.slang", b"royale"),
        ("slang-shaders-master/crt/royale.slangp", b"shaders = 1\nshader0 = royale.slang\n"),
        ("slang-shaders-master/handheld/lcd.slangp", b"shaders = 1\n"),
        ("slang-shaders-master/README.md", b"readme"),
    ];
    let nested_entries: Vec<(&str, &[u8], Option<u32>)> = nested_files.iter().map(|(k, v)| (*k, *v, None)).collect();
    let nested_zip = make_zip(&nested_entries);
    let expected_nested_bytes: u64 = nested_files.iter().map(|(_, v)| v.len() as u64).sum();
    let stats2 = extract_shader_pack_zip(&nested_zip, &dest).unwrap();
    assert_eq!(stats2, ExtractStats { files: 4, presets: 2, bytes: expected_nested_bytes });
    assert!(!dest.join("slang-shaders-master").exists(), "uniform top-level directory stripped");
    assert!(!dest.join("tint.slangp").exists(), "prior pack files replaced atomically");
    assert!(dest.join("crt/royale.slangp").is_file());
    assert!(dest.join("handheld/lcd.slangp").is_file());
    assert_eq!(std::fs::read_to_string(dest.join("README.md")).unwrap(), "readme");
}

#[test]
fn pack_zip_rejects_zip_slip_symlinks_and_corrupt_archives_keeping_existing_pack() {
    use emusen_qt_models::shader_pack::extract_shader_pack_zip;

    let world = emusen_client_fixture::World::new("models-shader-pack-guards");
    let shaders_dir = world.dir("Shaders");
    let dest = shaders_dir.join("pack");
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::write(dest.join("kept.slangp"), b"keep").unwrap();

    for bad_path in ["../escape.slangp", "crt/../../escape.slang", "/etc/passwd", "C:\\evil.slangp", "..\\back.slangp", "./sub/../evil.slang"] {
        let bad_zip = make_zip(&[(bad_path, b"evil", None)]);
        assert!(extract_shader_pack_zip(&bad_zip, &dest).is_err(), "expected Zip Slip rejection for {bad_path}");
        assert_eq!(std::fs::read_to_string(dest.join("kept.slangp")).unwrap(), "keep");
    }
    assert!(!shaders_dir.join("escape.slangp").exists());

    let mut symlink_buf = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut symlink_buf);
        writer.add_symlink("slang-shaders-master/link.slangp", "/etc/passwd", zip::write::SimpleFileOptions::default()).unwrap();
        writer.finish().unwrap();
    }
    assert!(extract_shader_pack_zip(&symlink_buf.into_inner(), &dest).is_err(), "symlink entry must be rejected");
    assert_eq!(std::fs::read_to_string(dest.join("kept.slangp")).unwrap(), "keep");

    assert!(extract_shader_pack_zip(&b"not a zip"[..], &dest).is_err(), "non-zip bytes must fail");
    assert_eq!(std::fs::read_to_string(dest.join("kept.slangp")).unwrap(), "keep");

    let mut two_buf = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut two_buf);
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        writer.start_file("crt/good.slangp", stored).unwrap();
        std::io::Write::write_all(&mut writer, b"shaders = 1\n").unwrap();
        writer.start_file("crt/bad.slang", stored).unwrap();
        std::io::Write::write_all(&mut writer, b"BADPAYLOAD").unwrap();
        writer.finish().unwrap();
    }
    let mut corrupt_zip = two_buf.into_inner();
    let payload_pos = corrupt_zip.windows(10).position(|w| w == b"BADPAYLOAD").expect("stored payload");
    corrupt_zip[payload_pos] ^= 0xFF;
    assert!(extract_shader_pack_zip(&corrupt_zip, &dest).is_err(), "corrupt archive must fail mid-extraction");
    assert_eq!(std::fs::read_to_string(dest.join("kept.slangp")).unwrap(), "keep");
    assert!(!dest.join("crt/good.slangp").exists());
    assert!(!dest.join("crt/bad.slang").exists());
    let leftover_staging = std::fs::read_dir(&shaders_dir).unwrap().filter_map(Result::ok).any(|e| e.file_name().to_string_lossy().contains("staging"));
    assert!(!leftover_staging, "failed extraction leaves no staging dir");
}

#[test]
fn pack_zip_zone2_nav_and_accept_outcomes() {
    use emusen_qt_models::settings_shaders::{ShadersBoard, ShadersOutcome};

    let mut v = view(json!({}));
    let mut board = ShadersBoard::open_immediate(&v, 0);
    board.focus_zone = 2;
    board.pack_btn = 0;
    board.nav_in_memory(&v, 0, 1);
    assert_eq!(board.pack_btn, 2);
    assert!(matches!(board.accept(&mut v, ""), ShadersOutcome::StartPackDownload));
    board.pack_transfer.downloading = true;
    assert!(matches!(board.accept(&mut v, ""), ShadersOutcome::CancelPackTransfer));
    board.nav_in_memory(&v, 0, -1);
    assert_eq!(board.pack_btn, 0);
}

#[test]
fn the_pad_reaches_every_source_tab_and_folder_pill_and_the_rows_in_the_order_drawn() {
    use emusen_qt_models::settings_shaders::{ShadersBoard, LAST_SOURCE, SHADER_FOLDERS, ZONE_FOLDERS};

    let v = view(json!({}));
    let mut board = ShadersBoard::open_immediate(&v, 0);
    board.focus_zone = 0;
    board.set_source_in_memory(&v, 0);
    for tab in 1..=LAST_SOURCE {
        board.nav_in_memory(&v, 1, 0);
        assert_eq!((board.focus_zone, board.source), (0, tab), "right steps to tab {tab}");
    }
    board.nav_in_memory(&v, 1, 0);
    assert_eq!(board.focus_zone, 5, "right of the last tab leaves the row");
    board.focus_zone = 0;
    board.nav_in_memory(&v, -1, 0);
    assert_eq!((board.focus_zone, board.source), (0, LAST_SOURCE - 1), "left steps back one tab");

    board.nav_in_memory(&v, 0, 1);
    assert_eq!((board.focus_zone, board.folder), (ZONE_FOLDERS, 0), "down from the tabs is the folders");
    for folder in 1..SHADER_FOLDERS.len() {
        board.nav_in_memory(&v, 1, 0);
        assert_eq!((board.focus_zone, board.folder), (ZONE_FOLDERS, folder), "right steps to folder {folder}");
    }
    board.nav_in_memory(&v, 1, 0);
    assert_eq!(board.focus_zone, 5, "right of the last folder leaves the row");
    board.focus_zone = ZONE_FOLDERS;
    board.nav_in_memory(&v, 0, 1);
    assert_eq!(board.focus_zone, 3, "down from the folders is the search box");
    board.nav_in_memory(&v, 0, -1);
    assert_eq!(board.focus_zone, ZONE_FOLDERS, "up from the search box is the folders");
    board.nav_in_memory(&v, 0, -1);
    assert_eq!(board.focus_zone, 0, "up from the folders is the tabs");
    board.focus_zone = ZONE_FOLDERS;
    board.set_category_in_memory(&v, emusen_qt_models::settings_shaders::FOLDER_ACTION_BASE);
    board.nav_in_memory(&v, -1, 0);
    assert_eq!(board.focus_zone, 1, "left of the first folder is the console list");
}

#[test]
fn settings_model_downloads_extracts_cancels_and_reports_shader_pack_errors() {
    use emusen_client_fixture::{library, World};
    use emusen_platform_client::galaxia::consts::DIR_SHADERS;
    use emusen_platform_client::Platform;
    use emusen_qt_models::settings_model::qobject::SettingsModel;
    use emusen_qt_test::Harness;
    use std::sync::atomic::Ordering;

    let world = World::new("models-settings-pack-download");
    let platform = Platform::load(library()).unwrap();
    let shaders_dir = platform.directory(DIR_SHADERS).unwrap().expect("shaders dir");
    let srv = spawn_pack_server();

    let mut harness = Harness::new();
    let scene_file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/SettingsScene.qml");
    let mut scene = harness.load(&format!("file://{scene_file}"), 640, 480);
    assert!(scene.set_property("scene", "platformLibrary", library().to_str().unwrap()));
    assert!(scene.set_property("scene", "open", "true"));
    let mut waited = 0;
    while scene.property("scene", "ready") != "true" && waited < 5000 {
        scene.wait(50);
        waited += 50;
    }
    assert_eq!(scene.property("settings", "shadersShown"), "false");
    assert_eq!(scene.property("scene", "ready"), "true");

    let ptr = scene.object("settings");
    let mut model = unsafe { core::pin::Pin::new_unchecked(&mut *(ptr as *mut SettingsModel)) };
    model.as_mut().open_shaders_door();
    for _ in 0..60 {
        if scene.property("settings", "shadersLoading") == "false" && scene.property("settings", "shadersShown") == "true" {
            break;
        }
        scene.wait(25);
    }
    assert_eq!(scene.property("settings", "shadersShown"), "true");

    // 1. Failed HTTP download reports inline errorWords and leaves pack absent.
    assert!(scene.set_property("settings", "shadersPackUrl", &srv.fail_url));
    model.as_mut().shaders_download_pack();
    for _ in 0..100 {
        let board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
        if board["pack"]["downloading"] == false && board["pack"]["extracting"] == false && !board["pack"]["errorWords"].as_str().unwrap_or_default().is_empty() {
            break;
        }
        scene.wait(50);
    }
    let fail_board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
    assert_eq!(fail_board["pack"]["installed"], false);
    assert!(!fail_board["pack"]["errorWords"].as_str().unwrap_or_default().is_empty());

    // 2. Duplicate calls while active are ignored and held download cancels cleanly.
    assert!(scene.set_property("settings", "shadersPackUrl", &srv.held_url));
    model.as_mut().shaders_download_pack();
    model.as_mut().shaders_download_pack();
    for _ in 0..100 {
        let board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
        if board["pack"]["downloading"] == true && board["pack"]["progressPct"].as_f64().unwrap_or(0.0) > 0.0 {
            break;
        }
        scene.wait(25);
    }
    assert_eq!(srv.held_hits.load(Ordering::Acquire), 1, "duplicate download call ignored");
    model.as_mut().shaders_cancel_pack_download();
    for _ in 0..100 {
        let board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
        if board["pack"]["downloading"] == false && board["pack"]["extracting"] == false {
            break;
        }
        scene.wait(25);
    }
    assert!(!shaders_dir.join("pack").exists(), "cancelled download creates no pack folder");

    // 3. Successful download extracts and immediately refreshes presets without reopening.
    assert!(scene.set_property("settings", "shadersPackUrl", &srv.pack_url));
    model.as_mut().shaders_download_pack();
    for _ in 0..150 {
        let board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
        if board["pack"]["installed"] == true && board["pack"]["downloading"] == false && board["pack"]["extracting"] == false {
            break;
        }
        scene.wait(50);
    }
    let ok_board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
    assert_eq!(ok_board["pack"]["installed"], true);
    assert_eq!(ok_board["pack"]["errorWords"], "");
    assert_eq!(ok_board["sources"][1]["text"], "libretro · 1");
    assert!(shaders_dir.join("pack/crt/synth_crt.slangp").is_file());
    assert!(model.view().read.pack.contains(&"pack/crt/synth_crt.slangp".to_owned()));

    // 4. Update replaces the existing pack cleanly with the new archive's presets.
    model.as_mut().shaders_download_pack();
    for _ in 0..150 {
        if model.view().read.pack.contains(&"pack/handheld/synth_lcd.slangp".to_owned()) {
            let board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
            if board["pack"]["downloading"] == false && board["pack"]["extracting"] == false {
                break;
            }
        }
        scene.wait(50);
    }
    assert!(!shaders_dir.join("pack/crt/synth_crt.slangp").exists());
    assert!(shaders_dir.join("pack/handheld/synth_lcd.slangp").is_file());
    assert_eq!(model.view().read.pack, vec!["pack/handheld/synth_lcd.slangp".to_owned()]);

    // 5. HTTP 200 non-zip payload leaves installed pack intact and surfaces errorWords.
    assert!(scene.set_property("settings", "shadersPackUrl", &srv.badzip_url));
    model.as_mut().shaders_download_pack();
    for _ in 0..100 {
        let board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
        if board["pack"]["downloading"] == false && board["pack"]["extracting"] == false && !board["pack"]["errorWords"].as_str().unwrap_or_default().is_empty() {
            break;
        }
        scene.wait(50);
    }
    let bad_board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
    assert_eq!(bad_board["pack"]["installed"], true);
    assert!(!bad_board["pack"]["errorWords"].as_str().unwrap_or_default().is_empty());
    assert!(shaders_dir.join("pack/handheld/synth_lcd.slangp").is_file());
    assert_eq!(model.view().read.pack, vec!["pack/handheld/synth_lcd.slangp".to_owned()]);

    // 6. shaders_back() mid-transfer leaves installed pack consistent upon reopen.
    assert!(scene.set_property("settings", "shadersPackUrl", &srv.held_url));
    model.as_mut().shaders_download_pack();
    for _ in 0..100 {
        let board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
        if board["pack"]["downloading"] == true && board["pack"]["progressPct"].as_f64().unwrap_or(0.0) > 0.0 {
            break;
        }
        scene.wait(25);
    }
    model.as_mut().shaders_back();
    assert_eq!(scene.property("settings", "shadersShown"), "false");
    scene.wait(150);
    model.as_mut().open_shaders_door();
    for _ in 0..80 {
        if scene.property("settings", "shadersLoading") == "false" && scene.property("settings", "shadersShown") == "true" {
            break;
        }
        scene.wait(25);
    }
    let reopened: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
    assert_eq!(reopened["pack"]["installed"], true);
    assert_eq!(reopened["pack"]["downloading"], false);
    assert!(shaders_dir.join("pack/handheld/synth_lcd.slangp").is_file());
    assert_eq!(model.view().read.pack, vec!["pack/handheld/synth_lcd.slangp".to_owned()]);

    // 7. Dropping SettingsModel mid-transfer cancels cleanly with installed pack intact.
    model.as_mut().shaders_download_pack();
    for _ in 0..100 {
        let board: Value = serde_json::from_str(&scene.property("settings", "shadersBoard")).unwrap();
        if board["pack"]["downloading"] == true {
            break;
        }
        scene.wait(25);
    }
    drop(scene);
    drop(harness);
    assert!(shaders_dir.join("pack/handheld/synth_lcd.slangp").is_file());

    srv.stop.store(true, Ordering::Release);
    drop(world);
}

#[test]
fn pack_zip_rejects_zip_bombs_entry_count_declared_and_spoofed_streams() {
    use emusen_qt_models::shader_pack::{extract_shader_pack_zip, MAX_SHADER_PACK_BYTES, MAX_SHADER_PACK_ENTRIES};
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    let world = emusen_client_fixture::World::new("models-shader-pack-bombs");
    let shaders_dir = world.dir("Shaders");
    let dest = shaders_dir.join("pack");
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::write(dest.join("kept.slangp"), b"keep").unwrap();

    // 1. Entry count above MAX_SHADER_PACK_ENTRIES.
    let mut many_buf = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut many_buf);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for i in 0..=MAX_SHADER_PACK_ENTRIES {
            writer.start_file(format!("e{i}.slang"), opts).unwrap();
        }
        writer.finish().unwrap();
    }
    let err_entries = extract_shader_pack_zip(&many_buf.into_inner(), &dest).unwrap_err();
    assert!(err_entries.contains("too many entries"), "{err_entries}");
    assert_eq!(std::fs::read_to_string(dest.join("kept.slangp")).unwrap(), "keep");

    // 2. Declared central-directory size above MAX_SHADER_PACK_BYTES.
    let mut declared_bomb = make_zip(&[("crt/tiny.slang", b"tiny", None)]);
    patch_single_entry_uncompressed_size(&mut declared_bomb, MAX_SHADER_PACK_BYTES as u32 + 1);
    let err_declared = extract_shader_pack_zip(&declared_bomb, &dest).unwrap_err();
    assert!(err_declared.contains(&MAX_SHADER_PACK_BYTES.to_string()), "{err_declared}");
    assert_eq!(std::fs::read_to_string(dest.join("kept.slangp")).unwrap(), "keep");

    // 3. Spoofed stream: header declares 1 byte while deflated payload expands past MAX_SHADER_PACK_BYTES.
    let mut spoof_buf = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut spoof_buf);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).compression_level(Some(1));
        writer.start_file("crt/bomb.slang", opts).unwrap();
        let mib = vec![0u8; 1024 * 1024];
        for _ in 0..513 {
            writer.write_all(&mib).unwrap();
        }
        writer.finish().unwrap();
    }
    let mut spoof_zip = spoof_buf.into_inner();
    patch_single_entry_uncompressed_size(&mut spoof_zip, 1);
    let err_spoof = extract_shader_pack_zip(&spoof_zip, &dest).unwrap_err();
    assert!(
        err_spoof.contains(&MAX_SHADER_PACK_BYTES.to_string()) || err_spoof.contains("declared uncompressed size"),
        "{err_spoof}"
    );
    assert_eq!(std::fs::read_to_string(dest.join("kept.slangp")).unwrap(), "keep");
    let leftover_staging = std::fs::read_dir(&shaders_dir).unwrap().filter_map(Result::ok).any(|e| e.file_name().to_string_lossy().contains("staging"));
    assert!(!leftover_staging, "rejected zip bomb leaves no staging dir");
}

#[test]
fn shaders_board_defaults_built_in_first_and_selects_handheld_category_on_handhelds() {
    use emusen_qt_models::settings_shaders::ShadersBoard;
    let mut v = view(json!({"Consoles": {"NES": {"ScreenFilter": "None"}, "GB": {"ScreenFilter": "None"}}}));
    let mut board = ShadersBoard::open_immediate(&v, 0);
    assert_eq!(board.source, 0, "default source prefers built-in filters for None/built-in active shaders");
    assert_eq!(board.category, 1, "television console defaults to CRT category");
    assert!(board.set_console_in_memory(&v, 1));
    assert_eq!(board.category, 2, "handheld console defaults to Handheld category");

    v.read.graphics = json!({"Consoles": {"NES": {"ScreenFilter": "slang:crt/crt_glow.slangp"}}});
    let crt_board = ShadersBoard::open_immediate(&v, 0);
    assert_eq!(crt_board.source, 1, "active pack preset opens on pack source");
}

#[test]
fn non_crt_levers_reset_omits_crt_tier_copy_and_resets_all_parameters() {
    let mut v = view(json!({"Consoles": {"NES": {"ScreenFilter": "Sharp"}}}));
    let f = |n: f32| u64::from(n.to_bits());
    v.read.catalogue["filters"].as_array_mut().unwrap().push(json!({
        "key": "Sharp",
        "name": "Sharp",
        "consoles": ["NES"],
        "settings": [{"id": "sharpness", "description": "Sharpness", "initial": f(0.5), "minimum": f(0.0), "maximum": f(1.0), "step": f(0.1)}]
    }));
    v.read.graphics["ShaderParameters"] = json!({"NES": {"Sharp": {"sharpness": "0.9", "quality": "2"}}});
    v.themed_settings = true;
    open_console_levers(&mut v, "NES");
    let rows = v.rows();
    let reset = rows.iter().position(|r| r.id == "levers:reset").expect("levers:reset present");
    assert_eq!(rows[reset].label, "Reset parameters");
    assert_eq!(v.pane(reset).sentence, "Restore default parameter values.");
    let Outcome::All(_) = v.choose(reset) else { panic!("reset emits Outcome::All") };
    assert!(v.read.graphics["ShaderParameters"]["NES"]["Sharp"].is_null(), "non-CRT reset clears all keys");
}

#[test]
fn shaders_board_eclipse_v2_sources_folders_bulk_apply_reset_and_headings() {
    use emusen_qt_models::settings_shaders::{
        ShadersBoard, ShadersOutcome, ACTION_APPLY_ALL_HANDHELD, ACTION_APPLY_ALL_TV, ACTION_OPEN_ALL_PARAMS, ACTION_RESET_CONSOLE_DEFAULT, FOLDER_ACTION_BASE,
    };

    let mut v = view(json!({
        "Consoles": { "NES": { "ScreenFilter": "CRT" }, "GB": { "ScreenFilter": "None" } },
        "RecentShaders": { "NES": ["CRT", "slang:crt/crt_glow.slangp"] },
        "ShaderParameters": { "NES": { "CRT": { "curvature": "0.2" } } },
    }));
    let mut board = ShadersBoard::open_immediate(&v, 0);

    // 5 source tabs: Built-in (0), Pack (1), All (2), Recent (3), Favorites (4).
    board.set_source_in_memory(&v, 2);
    assert!(board.visible_items(&v).len() >= 3, "All source combines built-in and pack presets");
    board.set_source_in_memory(&v, 3);
    assert!(!board.visible_items(&v).is_empty(), "Recent source returns active console recent shaders");
    let _ = board.toggle_favourite_in_memory(&v);
    board.set_source_in_memory(&v, 4);
    assert_eq!(board.visible_items(&v).len(), 1, "Favorites source filters to starred presets");

    // Folder filter pills narrow presets by .slangp folder.
    board.set_source_in_memory(&v, 2);
    board.set_category_in_memory(&v, FOLDER_ACTION_BASE + 1);
    assert!(board.visible_items(&v).iter().all(|i| i.stored.contains("crt") || i.category == 1));
    board.set_category_in_memory(&v, FOLDER_ACTION_BASE);

    // Metadata emits GPU cost, SPIR-V Cached badge, extraSources, folders, and CRT parameter group headings.
    board.set_source_in_memory(&v, 0);
    let parts = board.to_parts_in_memory(&v, false, true);
    assert_eq!(parts.meta["extraSources"].as_array().unwrap().len(), 3);
    assert_eq!(parts.meta["folders"].as_array().unwrap().len(), 7);
    assert_eq!(parts.meta["preview"]["spirvLabel"], "SPIR-V Cached");
    let sliders: Vec<serde_json::Value> = serde_json::from_str(&parts.sliders_json).unwrap();
    assert!(sliders.iter().any(|s| s["isHeading"] == true && s["label"] == "BOARD PRIORITY"));

    // Bulk apply to all TV consoles & all handhelds, Reset Console Default, and All N parameters channel.
    board.set_category_in_memory(&v, ACTION_APPLY_ALL_TV);
    assert!(matches!(board.accept(&mut v, ""), ShadersOutcome::Saved(_)));
    assert_eq!(v.read.graphics["Consoles"]["NES"]["ScreenFilter"], "CRT");

    board.set_category_in_memory(&v, ACTION_RESET_CONSOLE_DEFAULT);
    assert!(matches!(board.accept(&mut v, ""), ShadersOutcome::Saved(_)));
    assert!(v.read.graphics["Consoles"]["NES"].get("ScreenFilter").is_none());

    board.set_console_in_memory(&v, 1);
    board.set_source_in_memory(&v, 1);
    board.set_category_in_memory(&v, ACTION_APPLY_ALL_HANDHELD);
    assert!(matches!(board.accept(&mut v, ""), ShadersOutcome::Saved(_)));
    assert_eq!(v.read.graphics["Consoles"]["GB"]["ScreenFilter"], "slang:handheld/lcd_grid.slangp");
    assert!(v.read.graphics["Consoles"]["NES"].get("ScreenFilter").is_none());

    board.set_category_in_memory(&v, ACTION_OPEN_ALL_PARAMS);
    assert!(matches!(board.accept(&mut v, ""), ShadersOutcome::OpenSettingsPage { .. }));
}

#[test]
fn a_large_shader_pack_is_listed_in_one_pass_on_the_card_and_in_settings() {
    let mut v = view(json!({"Consoles": {"NES": {"ScreenFilter": "CRT"}}}));
    v.read.pack = (0..3000).map(|i| format!("folder{:02}/sub{}/preset_{i}.slangp", i % 40, i % 7)).collect();
    v.card_open(CardPage::Display, "NES");
    let shader = v.card_rows().rows.iter().position(|r| r.key == "shader").expect("the card's Shader row");
    assert_eq!(v.card_settings_act(shader, 0), Outcome::Opened);
    let began = std::time::Instant::now();
    let rows = v.card_rows();
    let card = began.elapsed();
    assert!(rows.rows.len() > 3000, "{} rows", rows.rows.len());
    assert!(card < std::time::Duration::from_secs(3), "the card's shader list took {card:?} for {} rows", rows.rows.len());

    // Settings' own page: the rows once, and a pane for each of a screenful of them, as the list's delegates ask.
    assert_eq!(v.open_shader_consoles(false), Outcome::Opened);
    assert_eq!(v.choose(0), Outcome::Opened);
    let began = std::time::Instant::now();
    let count = v.rows().len();
    let panes = (count - 24..count).filter(|&i| !v.pane(i).sentence.is_empty()).count();
    let settings = began.elapsed();
    assert!(count > 3000 && panes > 0, "{count} rows, {panes} panes");
    assert!(settings < std::time::Duration::from_secs(3), "Settings' shader list took {settings:?}");
}
