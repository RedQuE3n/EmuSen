use emusen_crystal_client::shapes::{SettingRow, ShownWith};
use emusen_qt_models::core_settings_eclipse::{categorize_rows, filter_core_rows, Caller, CoreSettingsState, EditScope};
use std::collections::HashSet;

fn row(key: &str, label: &str) -> SettingRow {
    SettingRow {
        key: key.to_owned(),
        label: label.to_owned(),
        kind: "choice".to_owned(),
        default: Some("off".to_owned()),
        choices: Some(vec!["off".to_owned(), "on".to_owned()]),
        choice_labels: Some(vec!["Off".to_owned(), "On".to_owned()]),
        ..SettingRow::default()
    }
}

#[test]
fn preserves_explicit_categories_and_filters_engine_media_and_shown_with() {
    let mut r_video = row("scale", "Internal Resolution");
    r_video.group = Some("Video".to_owned());
    r_video.effect = Some("enhancement".to_owned());
    r_video.choices = Some(vec!["1x".into(), "2x".into(), "4x".into()]);
    r_video.choice_labels = Some(vec!["1x Native".into(), "2x".into(), "4x".into()]);
    r_video.default = Some("1x".into());

    let mut r_audio = row("reverb", "SPU Reverb");
    r_audio.group = Some("Audio".to_owned());
    r_audio.effect = Some("accurate".to_owned());

    let mut r_hidden = row("pgxp_cull", "PGXP Culling");
    r_hidden.group = Some("Video".to_owned());
    r_hidden.shown_with = Some(ShownWith { key: "scale".into(), value: "4x".into() });

    let mut r_console = row("region", "Region");
    r_console.group = None;
    r_console.category = Some("Console".to_owned());
    r_console.effect = Some("accurate".to_owned());

    let engine = row("Engine", "Core");
    let media = row("Card1", "Slot 1");

    let mut media_keys = HashSet::new();
    media_keys.insert("Card1".to_owned());

    let filtered = filter_core_rows(vec![engine, media, r_video, r_audio, r_console, r_hidden], &media_keys);
    let keys: Vec<&str> = filtered.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, vec!["scale", "reverb", "region", "pgxp_cull"], "Engine and media rows are filtered out");

    let mut state = CoreSettingsState::default();
    state.schema = filtered;
    let (tabs, rows) = state.build_view();
    let names: Vec<&str> = tabs.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(names, vec!["Video", "Audio", "Console"]);
    assert_eq!(rows.len(), 1, "unmet shown_with row is hidden");
    assert_eq!(rows[0].key, "scale");

    // When shown_with condition is met, the dependent row appears in its category.
    state.console_values.insert("scale".to_owned(), "4x".to_owned());
    let (_, met_rows) = state.build_view();
    assert!(met_rows.iter().any(|r| r.key == "pgxp_cull"));
}

#[test]
fn ungrouped_rows_group_by_prefix_when_more_than_eight_and_single_general_otherwise() {
    let small: Vec<SettingRow> = (0..6).map(|i| row(&format!("opt_{i}"), &format!("Option {i}"))).collect();
    let small_refs: Vec<&SettingRow> = small.iter().collect();
    let small_cats = categorize_rows(&small_refs);
    assert_eq!(small_cats.len(), 1);
    assert_eq!(small_cats[0].0, "General");
    assert_eq!(small_cats[0].1.len(), 6);

    let mut large = Vec::new();
    for i in 0..4 {
        large.push(row(&format!("gpu_feat_{i}"), &format!("GPU: Feature {i}")));
    }
    for i in 0..4 {
        large.push(row(&format!("audio_feat_{i}"), &format!("Audio - Feature {i}")));
    }
    large.push(row("misc", "Standalone Option"));
    let large_refs: Vec<&SettingRow> = large.iter().collect();
    let large_cats = categorize_rows(&large_refs);
    let names: Vec<&str> = large_cats.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, vec!["GPU", "Audio", "General"]);
    assert_eq!(large_cats[0].1.len(), 4);
    assert_eq!(large_cats[1].1.len(), 4);
    assert_eq!(large_cats[2].1.len(), 1);
}

#[test]
fn live_scope_toggles_between_game_override_and_console_default_and_handles_locks_and_hints() {
    let mut r_res = row("res", "Resolution");
    r_res.group = Some("Video".into());
    r_res.effect = Some("enhancement".into());
    r_res.hint = Some("Renders 3D geometry at higher resolution.".into());
    r_res.default = Some("1x".into());
    r_res.choices = Some(vec!["1x".into(), "2x".into(), "4x".into()]);
    r_res.choice_labels = Some(vec!["1x".into(), "2x".into(), "4x".into()]);

    let mut r_bios = row("hle", "HLE BIOS");
    r_bios.group = Some("System".into());
    r_bios.effect = Some("compromise".into());
    r_bios.locked = true;
    r_bios.default = Some("off".into());

    let mut state = CoreSettingsState::default();
    state.caller = Caller::Pause;
    state.live = true;
    state.console_name = "PlayStation".into();
    state.core_name = "Diamond".into();
    state.game_title = "Tower Set".into();
    state.game_path = "/roms/psx/Tower Set.cue".into();
    state.scope = EditScope::Game;
    state.schema = vec![r_res, r_bios];
    state.console_values.insert("res".into(), "2x".into());

    assert!(state.can_toggle_scope());
    assert_eq!(state.scope_label(), "This Game");
    assert_eq!(state.header_title(), "Diamond · Core Options");

    let (tabs, rows) = state.build_view();
    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs[0].label, "Video");
    assert_eq!(tabs[1].label, "System");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].display_value, "2x");
    assert_eq!(rows[0].scope_badge, "Console");
    assert_eq!(rows[0].hint, "Renders 3D geometry at higher resolution.");
    assert_eq!(rows[0].effect_label, "Enhancement");
    assert_eq!(rows[0].live_status, "Applies Immediately");

    // Stepping in Game scope writes to game_values without mutating console_values.
    let stepped = state.step_row_value(0, 1).expect("stepped resolution");
    assert_eq!(stepped, ("res".to_owned(), "4x".to_owned()));
    assert_eq!(state.game_values.get("res").map(String::as_str), Some("4x"));
    assert_eq!(state.console_values.get("res").map(String::as_str), Some("2x"));
    let (_, after_step) = state.build_view();
    assert_eq!(after_step[0].scope_badge, "Game Override");
    assert!(after_step[0].is_modified);

    // Toggling scope to Console sees console_values ("2x") instead of Game override ("4x").
    assert!(state.toggle_scope());
    assert_eq!(state.scope, EditScope::Console);
    assert_eq!(state.scope_label(), "All PlayStation Games");
    let (_, console_rows) = state.build_view();
    assert_eq!(console_rows[0].display_value, "2x");

    // Resetting in Console scope clears console_values back to schema default "1x".
    assert_eq!(state.reset_focused(), Some("res".to_owned()));
    let (_, reset_rows) = state.build_view();
    assert_eq!(reset_rows[0].display_value, "1x");
    assert!(!reset_rows[0].is_modified);

    // Switching category to System shows locked row with default hint fallback and blocks mutation.
    assert!(state.step_category(1));
    assert_eq!(state.active_category_index, 1);
    let (_, sys_rows) = state.build_view();
    assert_eq!(sys_rows.len(), 1);
    assert!(sys_rows[0].locked);
    assert_eq!(sys_rows[0].hint, "Default: Off.");
    assert_eq!(sys_rows[0].effect_label, "Compromise");
    assert_eq!(sys_rows[0].live_status, "Restart Required");
    assert_eq!(state.step_row_value(0, 1), None);
    assert!(state.notice.contains("restart required"));
    assert_eq!(state.reset_focused(), None);

    // Reset all unlocked only touches unlocked keys.
    state.console_values.insert("res".into(), "4x".into());
    state.console_values.insert("hle".into(), "on".into());
    let cleared = state.reset_all_unlocked();
    assert_eq!(cleared, vec!["res".to_owned()]);
    assert_eq!(state.console_values.get("hle").map(String::as_str), Some("on"));
}
