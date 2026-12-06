use super::*;

fn sample_events() -> Vec<Value> {
    vec![
        json!({
            "event": "package",
            "source": "snes/Super Metroid",
            "title": "Super Metroid",
            "system": "snes",
            "console": "SNES",
            "core": "Snes9x",
            "mode": "linked",
            "state": "ok",
            "size": 8_200_000,
            "game_size": 4_194_304,
            "patches": [
                { "file": "Super Metroid.ips", "name": "Super Metroid Redux v1.8.ips", "format": "ips", "sha1": "a3c194f01122e21b" },
                { "file": "Super Metroid.ips1", "name": "MSU Audio Hook.ips", "format": "ips", "sha1": "7f08b912cc4409d1" }
            ],
            "retroarch": true,
            "identity": "patched"
        }),
        json!({
            "event": "package",
            "source": "saturn/Panzer Dragoon II",
            "title": "Panzer Dragoon II Zwei",
            "system": "saturn",
            "console": "Saturn",
            "core": "Beetle Saturn",
            "mode": "linked",
            "state": "ok",
            "size": 694_000_000,
            "game_size": 694_000_000,
            "convertible": true
        }),
        json!({
            "event": "game",
            "source": "gba/Metroid Fusion.gba",
            "title": "Metroid Fusion",
            "system": "gba",
            "console": "GBA",
            "size": 8_388_608,
            "convertible": false
        }),
        json!({
            "event": "package",
            "source": "psx/Castlevania",
            "title": "Castlevania: Symphony of the Night",
            "system": "psx",
            "console": "PS1",
            "mode": "self-contained",
            "state": "changed",
            "size": 412_000_000,
            "game_size": 412_000_000,
            "is_disc": true
        }),
    ]
}

#[test]
fn filters_and_cartridge_layers_exclude_discs() {
    let mut p = EclipsePackages::new();
    p.entries_from_test_scan(&sample_events());

    assert_eq!(p.filtered_entries().len(), 4);
    p.choose_filter("packaged");
    assert_eq!(p.filtered_entries().len(), 3);
    p.choose_filter("unpackaged");
    assert_eq!(p.filtered_entries().len(), 1);
    p.choose_filter("convertible");
    assert_eq!(p.filtered_entries().len(), 1);
    p.choose_filter("patched");
    assert_eq!(p.filtered_entries().len(), 1);
    p.choose_filter("needs_check");
    assert_eq!(p.filtered_entries().len(), 1);

    let layers = p.layers_entries();
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].title, "Super Metroid");
    assert!(!layers.iter().any(|e| e.is_disc));
}

#[test]
fn packaged_page_omits_make_package_audit_180() {
    let mut p = EclipsePackages::new();
    p.entries_from_test_scan(&sample_events());

    let pkg = p.entries.iter().find(|e| e.title == "Super Metroid").unwrap();
    let pkg_actions = EclipsePackages::page_actions_for(pkg);
    let labels: Vec<&str> = pkg_actions.iter().filter_map(|a| a["label"].as_str()).collect();
    assert!(!labels.iter().any(|l| l.contains("Make Package") || l.contains("Make linked")));
    assert!(labels.contains(&"Soft patches"));
    assert!(labels.contains(&"Check Package"));
    assert!(labels.contains(&"Stores"));

    let raw = p.entries.iter().find(|e| e.title == "Metroid Fusion").unwrap();
    let raw_actions = EclipsePackages::page_actions_for(raw);
    let raw_labels: Vec<&str> = raw_actions.iter().filter_map(|a| a["label"].as_str()).collect();
    assert!(raw_labels.contains(&"Make linked package"));
    assert!(raw_labels.contains(&"Make self-contained"));
}

#[test]
fn batch_queue_tracks_marks_and_generates_requests() {
    let mut p = EclipsePackages::new();
    p.entries_from_test_scan(&sample_events());
    p.toggle_smart_mark(Some("pkg:saturn/Panzer Dragoon II"));
    p.toggle_smart_mark(Some("gba/Metroid Fusion.gba"));
    assert_eq!(p.batch_queue.len(), 1);
    p.toggle_smart_mark(Some("game:gba/Metroid Fusion.gba"));
    assert_eq!(p.batch_queue.len(), 2);

    let q = p.review_batch_question();
    assert!(q.title.contains("2 queued"));
    p.start_queued_batch();
    assert_eq!(p.pending_execs.len(), 2);
}

#[test]
fn page_navigation_back_pops_to_library() {
    let mut p = EclipsePackages::new();
    p.entries_from_test_scan(&sample_events());
    let _ = p.act("open-page", Some("pkg:snes/Super Metroid"));
    assert_eq!(p.screen_code(), SCREEN_PAGE);
    let _ = p.act("open-layers", None);
    assert_eq!(p.screen_code(), SCREEN_LAYERS);
    let _ = p.action_key("back");
    assert_eq!(p.screen_code(), SCREEN_PAGE);
    let _ = p.action_key("back");
    assert_eq!(p.screen_code(), SCREEN_LIBRARY);
}

#[test]
fn pkg_ls_package_key_and_game_event_parse() {
    let mut p = EclipsePackages::new();
    p.queue_scan();
    let exec = p.take_next_request().unwrap();
    p.ingest_event(&exec, &json!({
        "event": "package",
        "package": "Super Nintendo/Super Metroid.sfc",
        "state": "ok",
        "mode": "linked",
        "console": "Super Nintendo",
        "size": 1024,
        "game": "snes/Super Metroid.sfc",
        "patches": []
    }));
    p.ingest_event(&exec, &json!({
        "event": "game",
        "source": "gba/Metroid Fusion.gba",
        "system": "Game Boy Advance",
        "state": "unpackaged",
        "size": 32768
    }));
    p.finish_exec(exec, None);
    assert_eq!(p.entries.len(), 2);
    assert_eq!(p.entries[0].key, "game:gba/Metroid Fusion.gba");
    assert_eq!(p.entries[1].key, "pkg:Super Nintendo/Super Metroid.sfc");
}
