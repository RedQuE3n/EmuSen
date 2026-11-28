//! Settings ▸ Display ▸ Shaders and Shader levers, and a console's Shader levers, without Qt (EmuSen_Qt.md §7.7): the
//! shaders a console may draw with as a page of choices, the choice stored in its `ScreenFilter` with the recent list,
//! and the levers of the shader it draws with, as the base reports them, stored in `ShaderParameters`.

use emusen_kit_core::settings::RowKind;
use emusen_qt_models::consoles::Console;
use emusen_qt_models::settings::{self, Model, Outcome, Preview, SettingsSource, SettingsView};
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
    let consoles = view.sections().iter().position(|s| s == "Consoles").unwrap();
    view.choose_section(consoles);
    let at = index(view, &format!("console:{console}"));
    assert_eq!(view.choose(at), Outcome::Opened);
    let levers = index(view, "consolelevers");
    assert_eq!(view.choose(levers), Outcome::Opened);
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
    assert_eq!(view.trail(), ["Consoles", "NES name", "Shader levers"]);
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
    let levers = index(&view, "consolelevers");
    assert!(!view.rows()[levers].held, "the CRT chosen, its levers are offered");
    assert_eq!(view.choose(levers), Outcome::Opened);
    assert_eq!(view.trail(), ["Consoles", "NES name", "Shader levers"]);
    assert_eq!(view.rows().iter().map(|r| r.label.clone()).collect::<Vec<_>>(), ["Quality", "Tube gamma"]);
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
