//! End-to-end `SessionService` + `DianashShell` + `CheatSearchState` test on the synthetic core.

use emusen_client_fixture::{library, World};
use emusen_crystal_client::{consts, Api, Config, Open, Runtime};
use emusen_platform_client::dianash::{DianashConfig, DianashShell};
use emusen_platform_client::Platform;
use emusen_qt_models::cheat_search_logic::{
    build_cheat_from_freeze_command, build_cheat_poke_command, build_freeze_add_command,
    build_list_command, build_search_command, build_write_command, parse_freeze_list,
    parse_mem_rows, parse_search_list, parse_search_summary, CheatSearchState, SpaceOption,
};

#[test]
fn dianash_cheat_search_and_freeze_flow_on_synthetic_core() {
    let world = World::new("cheat-search-test");
    let cores = world.dir("Cores");
    world.player_core(&cores);
    let rom = world.root.join("Roms/test/SyntheticCheat.tst");
    std::fs::create_dir_all(rom.parent().unwrap()).unwrap();
    std::fs::write(&rom, emusen_client_fixture::image(&[1, 2, 3, 4])).unwrap();

    let api = Api::load(library()).expect("load api");
    let rt = Runtime::new(
        &api,
        &Config {
            development: false,
            cores: Some(Vec::new()),
            player_cores: Some(vec![cores.to_string_lossy().into_owned()]),
        },
    )
    .expect("create runtime");
    let sha = rt
        .cores()
        .unwrap()
        .into_iter()
        .find(|c| c.directory.as_deref() == Some("player"))
        .and_then(|c| c.sha256)
        .expect("test core sha");
    rt.core_approve(&sha).unwrap();

    let sid = rt
        .open(&Open { path: Some(rom.to_string_lossy().into_owned()), ..Open::default() })
        .expect("open rom");
    let service = rt.session_service(sid, 0).expect("session service");
    let spaces = service.spaces(sid).expect("query spaces");
    assert!(!spaces.is_empty(), "testcore exposes at least one memory space");

    let platform = Platform::load(library()).expect("load platform");
    let shell = DianashShell::new(
        platform,
        Some(DianashConfig { sessions: false, interactive: false, root: None, budget_ms: 5000 }),
    )
    .expect("create shell");
    unsafe { shell.attach_session(sid, service.raw_session_services().cast()) }.expect("attach session");

    let mut state = CheatSearchState::default();
    state.set_spaces(
        spaces
            .into_iter()
            .map(|s| SpaceOption {
                name: s.name,
                size: s.size.max(0) as u64,
                writable: s.writable,
                side_effects: s.side_effects,
                byte_order: s.byte_order,
            })
            .collect(),
    );
    state.set_width(1);

    let init_cmd = build_search_command(&state).expect("initial cmd");
    let (_sub, code, out) = shell.run(sid, &init_cmd).expect("run initial scan");
    assert_eq!(code, 0, "{out}");
    let (total, _undo) = parse_search_summary(&out).expect("parse summary");
    assert!(total > 0, "initial unknown scan finds bytes");

    let (_sub, code, list_out) = shell.run(sid, &build_list_command(&state)).expect("run search list");
    assert_eq!(code, 0, "{list_out}");
    let (_t, _u, hits) = parse_search_list(&list_out).expect("parse search list");
    assert!(!hits.is_empty());

    let addr = hits[0].addr_hex.clone();
    let write_cmd = build_write_command(&state, &addr, "42").expect("write cmd");
    let (_sub, code, write_out) = shell.run(sid, &write_cmd).expect("write value");
    assert_eq!(code, 0, "{write_out}");

    let (_sub, code, mem_out) = shell.run(sid, &format!("mem {} {addr} 16 --json", state.space)).expect("mem dump");
    assert_eq!(code, 0, "{mem_out}");
    let mem_rows = parse_mem_rows(&mem_out).expect("parse mem");
    assert!(!mem_rows.is_empty());

    let freeze_cmd = build_freeze_add_command(&state, &addr, Some("77"));
    let (_sub, code, freeze_out) = shell.run(sid, &freeze_cmd).expect("freeze add");
    assert_eq!(code, 0, "{freeze_out}");

    let (_sub, code, flist_out) = shell.run(sid, "freeze list --json").expect("freeze list");
    assert_eq!(code, 0, "{flist_out}");
    let freezes = parse_freeze_list(&flist_out).expect("parse freeze list");
    assert_eq!(freezes.len(), 1);

    let grad_cmd = build_cheat_from_freeze_command(freezes[0].id, false, "Test Freeze Cheat");
    let (_sub, code, grad_out) = shell.run(sid, &grad_cmd).expect("graduate freeze");
    assert_eq!(code, 0, "{grad_out}");

    let poke_cmd = build_cheat_poke_command(&state, &addr, "88", "Test Poke Cheat").expect("poke cmd");
    let (_sub, code, poke_out) = shell.run(sid, &poke_cmd).expect("cheat poke");
    assert_eq!(code, 0, "{poke_out}");

    let exported = service
        .cheat_op(sid, consts::CHEAT_EXPORT, &serde_json::json!({}))
        .expect("export cheats");
    let arr = exported["Cheats"].as_array().expect("Cheats array");
    assert_eq!(arr.len(), 2, "both graduated and poked cheats export to CheatFile");

    drop(shell);
    drop(service);
    drop(rt);
}
