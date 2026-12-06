pub(super) mod test_counters {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    static QUERIED_GAMES: AtomicUsize = AtomicUsize::new(0);
    static DECODED_CHTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

    pub fn reset() {
        QUERIED_GAMES.store(0, Ordering::SeqCst);
        DECODED_CHTS.lock().unwrap().clear();
    }

    pub fn record_query(n: usize) {
        QUERIED_GAMES.fetch_add(n, Ordering::SeqCst);
    }

    pub fn record_cht_decode(path: &str) {
        DECODED_CHTS.lock().unwrap().push(path.to_owned());
    }

    pub fn snapshot() -> (usize, Vec<String>) {
        (QUERIED_GAMES.load(Ordering::SeqCst), DECODED_CHTS.lock().unwrap().clone())
    }
}

use super::*;
use super::codec::{parse_cht_raw_codes, parse_explicit_colon_code};
use crate::tools::{Effect, CHEATS_LOAD_CHT_FILE, CHEATS_SAVE_CHT_FILE};
use emusen_platform_client::Platform;
use serde_json::json;
use std::sync::Mutex;

fn sample_game() -> EclipseGame {
    let initial_file = json!({
        "Cheats": [
            { "Kind": "RamPoke", "Description": "Start disabled", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "7E00F0", "Value": "01", "Width": 1, "Type": "Set" }] },
            { "Kind": "RamPoke", "Description": "Infinite lives", "Enabled": true, "Writes": [{ "Space": "CpuBus", "Address": "7E00F2", "Value": "04", "Width": 1, "Type": "Set" }] },
            { "Kind": "RamPoke", "Description": "Fast dash", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "7E00A4", "Value": "02", "Width": 1, "Type": "Set" }] },
            { "Kind": "RamPoke", "Description": "Double speed", "Enabled": true, "Writes": [{ "Space": "CpuBus", "Address": "7E00A4", "Value": "04", "Width": 1, "Type": "Set" }] }
        ]
    });
    EclipseGame {
        path: "/roms/snes/Chrono Trigger (USA).sfc".to_owned(),
        title: "Chrono Trigger".to_owned(),
        console_id: "snes".to_owned(),
        console_name: "Super Nintendo".to_owned(),
        esde_system: "snes".to_owned(),
        system_badge: "SNES".to_owned(),
        list_console: "snes".to_owned(),
        core_name: "Venus".to_owned(),
        planet: 1,
        cover: String::new(),
        cover_loaded: true,
        codecs_summary: "snes.par \u{00B7} Pro Action Replay / snes.gg \u{00B7} Game Genie".to_owned(),
        default_space: "CpuBus".to_owned(),
        auto_codec: Some("snes.par".to_owned()),
        explicit_codec: Some("snes.gg".to_owned()),
        db_file: Some(("Nintendo - Super Nintendo Entertainment System".to_owned(), "Chrono Trigger (USA)".to_owned(), "/db/ct.cht".to_owned())),
        cht_entries: vec![
            ChtEntry {
                description: "Infinite lives".to_owned(),
                raw_code: "7E00F2:04".to_owned(),
                badge: "Live RAM".to_owned(),
                is_live_ram: true,
                display_code: "7E00F2:04".to_owned(),
                decoded: "WRAM $7E00F2 \u{2190} 0x04 / frame".to_owned(),
                entry: json!({
                    "Kind": "RamPoke",
                    "Description": "Infinite lives",
                    "Enabled": true,
                    "Writes": [{ "Space": "CpuBus", "Address": "7E00F2", "Value": "04", "Width": 1, "Type": "Set" }]
                }),
            },
            ChtEntry {
                description: "Walk through walls".to_owned(),
                raw_code: "7E0110:01".to_owned(),
                badge: "Live RAM".to_owned(),
                is_live_ram: true,
                display_code: "7E0110:01".to_owned(),
                decoded: "WRAM $7E0110 \u{2190} 0x01 / frame".to_owned(),
                entry: json!({
                    "Kind": "RamPoke",
                    "Description": "Walk through walls",
                    "Enabled": false,
                    "Writes": [{ "Space": "CpuBus", "Address": "7E0110", "Value": "01", "Width": 1, "Type": "Set" }]
                }),
            },
        ],
        committed_file: initial_file.clone(),
        list: Some(List {
            name: "Chrono Trigger".to_owned(),
            category: "cheats".to_owned(),
            file: initial_file,
        }),
        cht_loaded: true,
        list_path_display: "cheats/Chrono Trigger.json".to_owned(),
    }
}

fn state_with_sample() -> State {
    let mut s = State::default();
    s.take_read(
        EclipseRead {
            directory: "/db".to_owned(),
            exists: true,
            attribution: "Cheat data comes from the libretro cheat database, licensed CC BY-SA 4.0.".to_owned(),
            files: 19412,
            newest: Some(1_763_600_000),
            codecs: CheatCodecs::default(),
            games: vec![sample_game()],
            ..EclipseRead::default()
        },
        None,
    );
    s
}

#[test]
fn groups_and_sorting_put_active_first_and_separate_database_from_yours() {
    let s = state_with_sample();
    let v = s.projection(false);
    let groups = v["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0]["title"], "From the database \u{00B7} 1");
    assert_eq!(groups[1]["title"], "Yours \u{00B7} 3");
    let yours_rows = groups[1]["rows"].as_array().unwrap();
    assert_eq!(yours_rows[0]["name"], "Double speed");
    assert_eq!(yours_rows[0]["on"], true);
    assert_eq!(yours_rows[1]["name"], "Fast dash");
    assert_eq!(yours_rows[2]["name"], "Start disabled");
}

#[test]
fn inspector_omits_not_with_when_no_address_conflict_exists() {
    let mut s = state_with_sample();
    s.focus_cheat_key("1");
    let v = s.projection(false);
    let facts = v["inspector"]["facts"].as_array().unwrap();
    assert!(!facts.iter().any(|f| f["label"] == "Not with"));

    s.focus_cheat_key("2");
    let v2 = s.projection(false);
    let facts2 = v2["inspector"]["facts"].as_array().unwrap();
    let conflict = facts2.iter().find(|f| f["label"] == "Not with").expect("conflict row expected");
    assert_eq!(conflict["value"], "Double speed");
}

#[test]
fn filters_step_through_all_database_yours_active() {
    let mut s = state_with_sample();
    s.step_filter(1);
    assert_eq!(s.active_filter, "database");
    assert_eq!(s.projection(false)["groups"].as_array().unwrap().len(), 1);
    s.step_filter(1);
    assert_eq!(s.active_filter, "yours");
    assert_eq!(s.projection(false)["groups"].as_array().unwrap()[0]["rows"].as_array().unwrap().len(), 3);
    s.step_filter(1);
    assert_eq!(s.active_filter, "active");
    assert_eq!(s.projection(false)["positionCounter"], "2 of 2");
}

#[test]
fn parse_cht_raw_codes_extracts_descriptions_and_codes() {
    let parsed = parse_cht_raw_codes("cheats = 2\ncheat0_desc = \"Infinite lives\"\ncheat0_code = \"7E00F2:04\"\ncheat1_desc = \"All keys\"\ncheat1_code = \"DD62-6DAD\"\n");
    assert_eq!(parsed.get("infinite lives").map(String::as_str), Some("7E00F2:04"));
    assert_eq!(parsed.get("all keys").map(String::as_str), Some("DD62-6DAD"));
}

#[test]
fn explicit_colon_fallback_accepts_hex_pair_and_rejects_garbage() {
    let game = sample_game();
    let ok = parse_explicit_colon_code(&game, "Test cheat", "7E00F2:04");
    assert!(ok.is_some());
    assert!(parse_explicit_colon_code(&game, "Bad", "ZZZZ:04").is_none());
    assert!(parse_explicit_colon_code(&game, "Bad", "notacode").is_none());
}

#[test]
fn single_game_cheat_open_skips_unrelated_cht_files_and_overview_lazy_loads() {
    use emusen_client_fixture::{library, World};

    let world = World::new("models-cheats-eclipse-single-game");
    let (_platform, target_rom, _other_rom, target_cht) = crate::tools::cheats::seed_alpha_beta_world(&world);

    let source = crate::clients::source_for(library().to_str().unwrap(), "").unwrap();
    let found = crate::tools::cheats::read(&source).unwrap();
    assert!(found.exists);

    test_counters::reset();
    let target_str = target_rom.to_string_lossy().into_owned();
    let single = read_eclipse_for(&source, &found, Some(&target_str)).unwrap();
    let (queried, decoded) = test_counters::snapshot();
    assert_eq!(single.games.len(), 1);
    assert_eq!(single.games[0].path, target_str);
    assert!(single.games[0].cht_loaded);
    assert_eq!(single.games[0].cht_entries.len(), 2);
    assert_eq!(queried, 1);
    assert_eq!(decoded, vec![target_cht.to_string_lossy().into_owned()]);

    test_counters::reset();
    let overview = read_eclipse_for(&source, &found, None).unwrap();
    let (queried_all, decoded_none) = test_counters::snapshot();
    assert_eq!(overview.games.len(), 2);
    assert!(overview.games.iter().all(|g| !g.cht_loaded && g.cht_entries.is_empty()));
    assert_eq!(queried_all, 2);
    assert!(decoded_none.is_empty(), "overview mode must defer .cht decoding");

    let mut state = State::default();
    state.take_read(overview, None);
    state.ensure_current_cht(&source);
    let (_, decoded_one) = test_counters::snapshot();
    assert_eq!(decoded_one.len(), 1);
    assert_eq!(decoded_one[0], target_cht.to_string_lossy().into_owned());
}

#[test]
fn browse_clears_stale_entries_handles_empty_selection_and_library_and_navigates() {
    let mut s = state_with_sample();
    s.read.as_mut().unwrap().db_entries = vec![
        ("Nintendo - Super Nintendo Entertainment System".to_owned(), "Chrono Trigger (USA)".to_owned(), "/db/ct.cht".to_owned()),
        ("Sony - PlayStation".to_owned(), "Unmatched Game".to_owned(), "/db/psx.cht".to_owned()),
    ];
    s.read.as_mut().unwrap().db_game_matches = vec![Some(0), None];
    s.read.as_mut().unwrap().db_systems = vec![
        BrowseSystemInfo { folder: "Nintendo - Super Nintendo Entertainment System".to_owned(), console_id: "snes".to_owned(), label: "Super Nintendo".to_owned(), total_files: 1, matched_files: 1 },
        BrowseSystemInfo { folder: "Sony - PlayStation".to_owned(), console_id: "psx".to_owned(), label: "PlayStation".to_owned(), total_files: 1, matched_files: 0 },
    ];
    s.open_browse();
    assert_eq!(s.browse_entries.len(), 2);
    assert_eq!(s.browse_checked.len(), 2);

    let world = emusen_client_fixture::World::new("models-cheats-browse-fixes");
    let platform = Platform::load(emusen_client_fixture::library()).unwrap();
    // Unchecking all and importing selected must decline cleanly without saving or claiming already imported.
    s.browse_checked.clear();
    s.import_browse_entries(&platform, true);
    assert!(s.browse_import_error);
    assert!(s.browse_import_note.contains("Select at least one"));

    // Filtering / mode switch clears stale browse_entries & browse_checked instead of leaking old rows.
    s.eclipse_act(&platform, "browseSystem", Some("Sony - PlayStation"), false);
    assert!(s.browse_entries.is_empty());
    assert!(s.browse_checked.is_empty());
    assert_eq!(s.projection(false)["browseRows"].as_array().unwrap().len(), 0);

    // Controller navigation moves across systems, mode, search, files, and import buttons.
    assert_eq!(s.browse_sys_cursor, 2);
    s.browse_zone = BrowseZone::Systems;
    s.navigate("up");
    assert_eq!(s.browse_sys_cursor, 1);
    s.navigate("up");
    assert_eq!(s.browse_sys_cursor, 0);
    s.navigate("down");
    assert_eq!(s.browse_sys_cursor, 1);
    s.navigate("up");
    s.navigate("up");
    assert_eq!(s.browse_zone, BrowseZone::Mode);
    s.navigate("right");
    assert_eq!(s.browse_mode_cursor, 1);
    s.navigate("right");
    assert_eq!(s.browse_zone, BrowseZone::Search);
    s.eclipse_act(&platform, "browseStartTyping", None, false);
    assert!(s.browse_typing);
    s.eclipse_act(&platform, "closeOverlay", None, false);
    assert!(!s.browse_typing);

    // Empty games library with non-empty DB still enables Browse card & Browse overlay projection.
    s.read.as_mut().unwrap().games.clear();
    s.browse_open = false;
    let empty_proj = s.projection(false);
    assert_eq!(empty_proj["hasGame"], false);
    assert_eq!(empty_proj["dbCard"]["showBrowse"], true);
    s.open_browse();
    assert!(s.browse_open);
    assert!(s.browse_target_game_idx.is_none());

    // Search -> Down skips Target pill when files_len == 0 and games.len() <= 1.
    s.browse_query = "zzzz-no-match".to_owned();
    s.browse_entries.clear();
    s.browse_zone = BrowseZone::Search;
    s.navigate("down");
    assert_eq!(s.browse_zone, BrowseZone::Systems);
    let _ = world;
}

#[test]
fn browse_windows_over_150_matches_keeping_cursor_and_selected_file_visible() {
    let mut s = state_with_sample();
    let mut entries = Vec::new();
    let mut matches = Vec::new();
    for i in 0..220 {
        entries.push(("Nintendo - Super Nintendo Entertainment System".to_owned(), format!("Game {i:03}"), format!("/db/game_{i:03}.cht")));
        matches.push((i == 175).then_some(0));
    }
    let read = s.read.as_mut().unwrap();
    read.db_entries = entries;
    read.db_game_matches = matches;
    read.games[0].db_file = Some(("Nintendo - Super Nintendo Entertainment System".to_owned(), "Game 175".to_owned(), "/db/game_175.cht".to_owned()));
    read.db_systems = vec![BrowseSystemInfo {
        folder: "Nintendo - Super Nintendo Entertainment System".to_owned(),
        console_id: "snes".to_owned(),
        label: "Super Nintendo".to_owned(),
        total_files: 220,
        matched_files: 1,
    }];

    s.open_browse();
    assert_eq!(s.browse_file_cursor, 175);
    let proj = s.projection(false);
    assert_eq!(proj["browseFilesTruncated"], true);
    assert_eq!(proj["browseTotalFiles"], 220);
    let files = proj["browseFiles"].as_array().unwrap();
    assert_eq!(files.len(), 150);
    let win_cur = proj["browseFileCursor"].as_i64().unwrap();
    assert!((0..150).contains(&win_cur), "windowed browseFileCursor must sit inside 0..150, got {win_cur}");
    assert_eq!(files[win_cur as usize]["index"], 175);
    assert_eq!(files[win_cur as usize]["selected"], true);

    s.browse_zone = BrowseZone::Files;
    s.navigate("down");
    assert_eq!(s.browse_file_cursor, 176);
    let proj2 = s.projection(false);
    let win_cur2 = proj2["browseFileCursor"].as_i64().unwrap();
    let files2 = proj2["browseFiles"].as_array().unwrap();
    assert_eq!(files2[win_cur2 as usize]["index"], 176);
    assert_eq!(files2[win_cur2 as usize]["focused"], true);
}

#[test]
fn eclipse_v2_staged_apply_cht_io_remove_and_full_controller_navigation() {
    let world = emusen_client_fixture::World::new("models-cheats-v2-staged");
    let platform = Platform::load(emusen_client_fixture::library()).unwrap();
    let mut s = state_with_sample();
    // Bind the sample game's cheat file to the sandboxed Galaxia store so Apply/Save write cleanly.
    let list_key = platform.cheat_game_list(Some("snes"), &s.read.as_ref().unwrap().games[0].path).unwrap().unwrap();
    {
        let g = &mut s.read.as_mut().unwrap().games[0];
        if let Some(l) = g.list.as_mut() {
            l.name = list_key.0.clone();
            l.category = list_key.1.clone();
            l.save(&platform).unwrap();
            g.committed_file = l.file.clone();
        }
    }
    let proj = s.projection(false);
    assert_eq!(proj["canDisableAll"], true);
    assert_eq!(proj["systemFilters"].as_array().unwrap().len(), 2);
    assert!(!proj.to_string().contains("[Planned]"), "zero [Planned] labels anywhere in #21 projection");
    assert_eq!(proj["gamesStrip"].as_array().unwrap().len(), 1);
    assert_eq!(proj["dbCard"]["dbBadge"], "Libretro DB \u{00B7} CC BY-SA 4.0");
    assert_eq!(proj["pendingApply"], false);

    // 1. Staged toggle does not write disk until ACT_APPLY.
    s.eclipse_act(&platform, ACT_TOGGLE, Some("0"), false);
    assert_eq!(s.projection(false)["pendingApply"], true);
    assert_eq!(s.projection(false)["applyLabel"], "Apply (1)");
    let before_apply = platform.model_load(emusen_platform_client::galaxia::consts::MODEL_CHEAT_FILE, Some(&list_key.1), &format!("{}.json", list_key.0)).unwrap().unwrap();
    assert_eq!(before_apply["Cheats"][0]["Enabled"], false, "disk file stays unchanged until Apply");
    assert!(s.cheats_dirty_for.is_none());

    s.eclipse_act(&platform, ACT_APPLY, None, false);
    assert_eq!(s.projection(false)["pendingApply"], false);
    assert!(s.cheats_dirty_for.is_some());
    assert_eq!(s.master_dirty, Some(true));
    let after_apply = platform.model_load(emusen_platform_client::galaxia::consts::MODEL_CHEAT_FILE, Some(&list_key.1), &format!("{}.json", list_key.0)).unwrap().unwrap();
    assert_eq!(after_apply["Cheats"][0]["Enabled"], true, "Apply commits staged toggle to disk");

    // 2. Explicit Master OFF toggle + ACT_APPLY keeps working_master == false.
    s.eclipse_act(&platform, ACT_MASTER, None, false);
    assert_eq!(s.working_master, false);
    assert_eq!(s.projection(false)["pendingApply"], true);
    s.eclipse_act(&platform, ACT_APPLY, None, false);
    assert_eq!(s.working_master, false);
    assert_eq!(s.committed_master, false);
    assert_eq!(s.master_dirty, Some(false));

    // 3. Save .cht -> round-trip write & parse, then Load .cht stages new cheats and deduplicates.
    let export_path = world.root.join("exported.cht");
    let export_str = export_path.to_string_lossy().into_owned();
    let (save_eff, _) = s.eclipse_act(&platform, ACT_SAVE_CHT, None, false);
    assert_eq!(save_eff, Effect::Host(CHEATS_SAVE_CHT_FILE.to_owned()));
    let save_spec = s.file_dialog_spec(CHEATS_SAVE_CHT_FILE).expect("save dialog spec");
    assert!(save_spec.save_mode);
    assert_eq!(save_spec.default_suffix, "cht");
    s.file_chosen(&platform, CHEATS_SAVE_CHT_FILE, Some(&export_str));
    assert!(export_path.exists(), "exported .cht file created on disk");
    let exported_text = std::fs::read_to_string(&export_path).unwrap();
    assert!(exported_text.contains("Infinite lives"), "exported .cht holds cheat descriptions");

    // Round-trip via entries_to_cht_write_request -> cheats_write -> cheats_parse.
    let raw_entries = s.current_game().unwrap().list.as_ref().unwrap().entries().to_vec();
    let write_req = entries_to_cht_write_request(&raw_entries).unwrap();
    let written = platform.cheats_write(&write_req).unwrap();
    let rt_path = world.root.join("roundtrip.cht");
    std::fs::write(&rt_path, &written).unwrap();
    let reparsed = platform.cheats_parse(&json!({ "path": rt_path.to_string_lossy(), "system": "snes" })).unwrap();
    assert_eq!(reparsed["file"]["Cheats"].as_array().unwrap().len(), raw_entries.len());

    // Load .cht with a brand-new cheat stages it, and repeating load deduplicates cleanly.
    let import_path = world.root.join("extra.cht");
    std::fs::write(&import_path, "cheats = 1\ncheat0_desc = \"Super jump\"\ncheat0_code = \"7E00FA05\"\ncheat0_enable = true\n").unwrap();
    let import_str = import_path.to_string_lossy().into_owned();
    let (load_eff, _) = s.eclipse_act(&platform, ACT_LOAD_CHT, None, false);
    assert_eq!(load_eff, Effect::Host(CHEATS_LOAD_CHT_FILE.to_owned()));
    let load_spec = s.file_dialog_spec(CHEATS_LOAD_CHT_FILE).expect("load dialog spec");
    assert!(!load_spec.save_mode);
    s.file_chosen(&platform, CHEATS_LOAD_CHT_FILE, Some(&import_str));
    assert_eq!(s.projection(false)["pendingApply"], true);
    assert!(s.status_note.contains("Loaded 1 cheat(s)"));
    s.file_chosen(&platform, CHEATS_LOAD_CHT_FILE, Some(&import_str));
    assert!(s.status_note.contains("already in your list"), "repeat load deduplicates");

    // 4. Disable All stages disabling and Remove opens #14 confirm and removes on confirm.
    s.eclipse_act(&platform, ACT_DISABLE_ALL, None, false);
    assert_eq!(s.projection(false)["canDisableAll"], false);
    assert_eq!(s.projection(false)["activeSummary"], "0 of 5 active");

    let (rem_eff, _) = s.eclipse_act(&platform, ACT_REMOVE_ROW, Some("0"), false);
    let asked_key = match rem_eff {
        Effect::Ask(q, key) => {
            assert_eq!(q.title, "Remove Cheat?");
            assert_eq!(q.choices, vec!["Cancel", "Remove"]);
            key
        }
        other => panic!("expected Effect::Ask for remove, got {other:?}"),
    };
    assert!(!s.answer(&asked_key, true, &platform));
    assert_eq!(s.current_game().unwrap().list.as_ref().unwrap().entries().len(), 4);

    // 5. Complete 2D D-pad walk across all 10 main Zone variants (0..=9).
    s.zone = Zone::SystemRail;
    assert_eq!(s.zone as i32, 0);
    s.navigate("down");
    s.navigate("down");
    assert_eq!(s.zone, Zone::GameRail);
    s.navigate("right");
    assert_eq!(s.zone, Zone::Rows);
    s.navigate("up");
    assert_eq!(s.zone, Zone::Filters);
    s.navigate("up");
    assert_eq!(s.zone, Zone::LiveSearch);
    s.navigate("down");
    assert_eq!(s.zone, Zone::Master);
    s.navigate("down");
    assert_eq!(s.zone, Zone::InspectorActions);
    s.navigate("down");
    assert_eq!(s.zone, Zone::DbActions);
    s.navigate("down");
    assert_eq!(s.zone, Zone::AddCard);
    s.navigate("left");
    assert_eq!(s.zone, Zone::MiddleActions);

    // 6. 2x2 Editor overlay grid (0..=3).
    s.open_add_editor();
    assert_eq!(s.editor_field, 0);
    s.navigate("right");
    assert_eq!(s.editor_field, 1);
    s.navigate("down");
    assert_eq!(s.editor_field, 2);
    s.navigate("right");
    assert_eq!(s.editor_field, 3);
    s.navigate("left");
    assert_eq!(s.editor_field, 2);
    s.navigate("up");
    assert_eq!(s.editor_field, 1);
    s.navigate("left");
    assert_eq!(s.editor_field, 0);
    s.eclipse_act(&platform, "cancelEditor", None, false);
    assert!(!s.editor_open);

    // 7. Browse overlay Close zone (9) reachable via Search -> Right.
    s.read.as_mut().unwrap().db_entries = vec![("Nintendo - Super Nintendo Entertainment System".to_owned(), "Chrono Trigger (USA)".to_owned(), "/db/ct.cht".to_owned())];
    s.open_browse();
    s.browse_zone = BrowseZone::Search;
    s.navigate("right");
    assert_eq!(s.browse_zone, BrowseZone::Close);
    s.navigate("left");
    assert_eq!(s.browse_zone, BrowseZone::Search);
    s.navigate("right");
    s.eclipse_act(&platform, "activate", None, false);
    assert!(!s.browse_open);

    // 8. Save .cht dialog cancel preserves staged edits; accept exports .cht, clears pendingApply, and sets cheats_dirty_for.
    s.eclipse_act(&platform, ACT_APPLY, None, false);
    s.cheats_dirty_for = None;
    s.session_game = s.current_game().unwrap().path.clone();
    s.eclipse_act(&platform, ACT_TOGGLE, Some("0"), false);
    assert_eq!(s.projection(false)["pendingApply"], true);
    assert!(s.cheats_dirty_for.is_none());
    let (save2_eff, _) = s.eclipse_act(&platform, ACT_SAVE_CHT, None, false);
    assert_eq!(save2_eff, Effect::Host(CHEATS_SAVE_CHT_FILE.to_owned()));
    assert_eq!(s.projection(false)["pendingApply"], true, "opening Save dialog must not commit before accept");
    assert!(s.cheats_dirty_for.is_none());
    s.file_chosen(&platform, CHEATS_SAVE_CHT_FILE, None);
    assert_eq!(s.projection(false)["pendingApply"], true, "canceling Save dialog keeps staged edits");
    assert!(s.cheats_dirty_for.is_none());
    let export2_path = world.root.join("exported_after_stage.cht");
    let export2_str = export2_path.to_string_lossy().into_owned();
    s.file_chosen(&platform, CHEATS_SAVE_CHT_FILE, Some(&export2_str));
    assert!(export2_path.exists());
    assert_eq!(s.projection(false)["pendingApply"], false, "accepting Save dialog clears pendingApply");
    assert_eq!(s.cheats_dirty_for.as_deref(), Some(s.session_game.as_str()));
    let _ = world;
}

#[test]
fn entries_to_cht_write_request_handles_bitposition_case_insensitive_types_and_flat_entries() {
    let entries = vec![
        json!({
            "Description": "Patch bit op",
            "Enabled": true,
            "Kind": "rompatch",
            "Writes": [
                { "Space": "CpuBus", "Address": "7E00F0", "Value": "01", "Width": 1, "Type": "ifequal", "BitPosition": 3 },
                { "Space": "CpuBus", "Address": "7E00F1", "Value": "02", "Width": 1, "Type": "" },
                { "Space": "CpuBus", "Address": "7E00F2", "Value": "03", "Width": 1, "Type": "2", "Bit": 5 }
            ]
        }),
        json!({
            "Description": "Legacy flat entry",
            "Enabled": true,
            "Space": "CpuBus",
            "Address": "7E00A4",
            "Value": "09"
        }),
    ];
    let req = entries_to_cht_write_request(&entries).expect("valid cht write request");
    let cheats = req["cheats"].as_array().expect("cheats array");
    assert_eq!(cheats.len(), 2);
    assert_eq!(cheats[0]["kind"], "RomPatch");
    let w0 = cheats[0]["writes"].as_array().unwrap();
    assert_eq!(w0[0]["type"], 3);
    assert_eq!(w0[0]["bit"], 3);
    assert_eq!(w0[1]["type"], 0);
    assert_eq!(w0[2]["type"], 2);
    assert_eq!(w0[2]["bit"], 5);
    assert_eq!(cheats[1]["desc"], "Legacy flat entry");
    let w1 = cheats[1]["writes"].as_array().unwrap();
    assert_eq!(w1.len(), 1);
    assert_eq!(w1[0]["address"], 0x7E00A4);
    assert_eq!(w1[0]["value"], 0x09);
    assert_eq!(w1[0]["type"], 0);
}

#[test]
fn downloading_skips_prune_in_db_actions_navigation() {
    let mut s = state_with_sample();
    s.zone = Zone::DbActions;
    s.db_action_cursor = 2;
    s.set_downloading(true);
    assert_ne!(s.db_action_cursor, 2, "starting download clamps focus off disabled Prune button");
    s.navigate("right");
    assert_ne!(s.db_action_cursor, 2, "right nav skips Prune while downloading");
    s.navigate("right");
    assert_ne!(s.db_action_cursor, 2);
    s.set_downloading(false);
    s.navigate("right");
    assert_eq!(s.db_action_cursor, 2, "Prune becomes focusable again once download ends");
}

#[test]
fn cheat_db_index_matches_database_find_semantics() {
    let world = emusen_client_fixture::World::new("models-cheats-db-index-parity");
    let platform = Platform::load(emusen_client_fixture::library()).unwrap();
    let db_dir = world.dir("cheat-db");
    let files = [
        ("Nintendo - Super Nintendo Entertainment System", "Mario Paint.cht"),
        ("Nintendo - Super Nintendo Entertainment System", "Mario (Beta).cht"),
        ("Nintendo - Super Nintendo Entertainment System", "Mario (Alpha).cht"),
        ("Nintendo - Super Nintendo Entertainment System", "Super Mario World (USA).cht"),
        ("Nintendo - Super Nintendo Entertainment System", "Pokémon Édition (France).cht"),
        ("Nintendo - Satellaview", "BS Mario Paint.cht"),
        ("Nintendo - Satellaview", "Mario (Alpha).cht"),
        ("Sega - Mega Drive", "Sonic the Hedgehog.cht"),
        ("Sega - Mega Drive", "Mario.cht"),
    ];
    for (dir, file) in files {
        std::fs::create_dir_all(db_dir.join(dir)).unwrap();
        std::fs::write(db_dir.join(dir).join(file), b"cheats = 0\n").unwrap();
    }
    let db = CheatsDatabase::open(&platform, db_dir.to_str().unwrap()).unwrap();
    let entries = db.entries().unwrap();
    let index = CheatDbIndex::build(&entries);

    let reference_find = |stem: &str, cheat_systems: &[String]| -> Option<usize> {
        let places = db.query(&json!({ "op": "find", "text": stem, "limit": entries.len().max(1) })).ok()?;
        places
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .map(|i| i as usize)
            .find(|&at| entries.get(at).is_some_and(|e| cheat_systems.iter().any(|c| c.eq_ignore_ascii_case(&e.0))))
    };

    let snes_only = vec!["Nintendo - Super Nintendo Entertainment System".to_owned()];
    let snes_and_bs = vec![
        "Nintendo - Satellaview".to_owned(),
        "Nintendo - Super Nintendo Entertainment System".to_owned(),
    ];
    let sega_only = vec!["Sega - Mega Drive".to_owned()];

    let cases = [
        ("mario paint.sfc", &snes_only),
        ("Mario Paint.ZIP", &snes_only),
        ("mario", &snes_only),
        ("world", &snes_only),
        ("pokémon édition", &snes_only),
        ("mario (alpha)", &snes_and_bs),
        ("mario paint", &snes_and_bs),
        ("mario.smc", &sega_only),
        ("sonic", &sega_only),
        ("sonic", &snes_only),
        ("   .zip  ", &snes_only),
        ("", &snes_only),
    ];
    for (stem, systems) in cases {
        let expected = reference_find(stem, systems);
        let actual = index.find_for_systems(stem, systems);
        assert_eq!(actual, expected, "mismatch for stem={stem:?} systems={systems:?}");
    }
}

#[test]
fn cheat_db_index_handles_500_games_against_15000_entries_under_150ms() {
    let systems: Vec<String> = (0..30).map(|s| format!("System - Console {s:02}")).collect();
    let mut entries = Vec::with_capacity(15_000);
    for (si, sys) in systems.iter().enumerate() {
        for g in 0..500 {
            let name = format!("Title S{si:02} Game {g:04} (USA)");
            let path = format!("/db/{sys}/{name}.cht");
            entries.push((sys.clone(), name, path));
        }
    }
    let queries: Vec<(String, Vec<String>)> = (0..500)
        .map(|i| {
            let si = i % systems.len();
            let stem = match i % 4 {
                0 => format!("Title S{si:02} Game {:04} (USA)", i % 500),
                1 => format!("Title S{si:02} Game {:04}", i % 500),
                2 => format!("Game {:04}", i % 500),
                _ => format!("Unmatched Library Game {i:04}"),
            };
            (stem, vec![systems[si].clone()])
        })
        .collect();

    let started = std::time::Instant::now();
    let index = CheatDbIndex::build(&entries);
    let mut hits = 0usize;
    for (stem, sys) in &queries {
        if index.find_for_systems(stem, sys).is_some() {
            hits += 1;
        }
    }
    let elapsed = started.elapsed();
    eprintln!("cheat_db_index 500x15000 elapsed: {:.2} ms (hits={hits})", elapsed.as_secs_f64() * 1000.0);
    assert_eq!(hits, 375);
    assert!(elapsed.as_millis() < 150, "expected <150ms for 500 games against 15000 entries, got {}ms", elapsed.as_millis());
}

#[test]
fn cached_cheat_db_reuses_snapshot_and_invalidates_on_change() {
    let world = emusen_client_fixture::World::new("models-cheats-cached-db");
    let platform = Platform::load(emusen_client_fixture::library()).unwrap();
    let db_dir = world.dir("cheat-db");
    let snes_dir = db_dir.join("Nintendo - Super Nintendo Entertainment System");
    std::fs::create_dir_all(&snes_dir).unwrap();
    std::fs::write(snes_dir.join("Alpha.cht"), b"cheats = 0\n").unwrap();

    let cache = Mutex::new(None);
    let dir_str = db_dir.to_string_lossy().into_owned();
    let snap1 = load_cached_db(&platform, &cache, &dir_str).unwrap();
    assert_eq!(snap1.entries.len(), 1);
    assert!(snap1.newest.is_some());

    let snap2 = load_cached_db(&platform, &cache, &dir_str).unwrap();
    assert!(Arc::ptr_eq(&snap1, &snap2), "unchanged directory must reuse cached snapshot");

    let md_dir = db_dir.join("Sega - Mega Drive");
    std::fs::create_dir_all(&md_dir).unwrap();
    std::fs::write(md_dir.join("Sonic.cht"), b"cheats = 0\n").unwrap();

    let snap3 = load_cached_db(&platform, &cache, &dir_str).unwrap();
    assert!(!Arc::ptr_eq(&snap1, &snap3), "adding a system directory must invalidate cached snapshot");
    assert_eq!(snap3.entries.len(), 2);

    *cache.lock().unwrap() = None;
    let snap4 = load_cached_db(&platform, &cache, &dir_str).unwrap();
    assert!(!Arc::ptr_eq(&snap3, &snap4), "clearing cache must rescan database");
    assert_eq!(snap4.entries.len(), 2);
}
