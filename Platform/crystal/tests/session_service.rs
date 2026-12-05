//! Tests for session service metadata (`system`, `byte_order`), bulk `space_read` parity, and wide freezes.

use emusen_core_host::{sha256, sidecar, trust::MANIFEST};
use emusen_crystal::open::Asked;
use emusen_crystal::runtime::{Config, Runtime};
use emusen_crystal::service::{args::Raw, machine, registries, views, Call};
use emusen_session_service::abi::{cdl, counters, coverage, hw_events, profile, run, status, telemetry, trace};
use emusen_crystal::session::OpenedWith;
use emusen_galaxia::tree::{tree_mut, Override};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn example(name: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    emusen_core_host::cargo_out::find_cdylib(&exe, "emusen-crystal", &emusen_core_host::cargo_out::cdylib_filename(name))
}

fn scratch(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("crystal-svc-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn install(dir: &Path) {
    let build = scratch("build").join("libcrystal_test_core.so");
    std::fs::copy(example("crystal_test_core"), &build).unwrap();
    let written = sidecar::write(&build, false).unwrap();
    let to = dir.join("libcrystal_test_core.so");
    std::fs::copy(&build, &to).unwrap();
    std::fs::copy(&written, sidecar::path_for(&to)).unwrap();
    std::fs::write(dir.join(MANIFEST), format!("{}  libcrystal_test_core.so\n", sha256::file_hex(&to).unwrap())).unwrap();
}

#[test]
fn info_spaces_bulk_read_and_wide_freeze_work_over_session_service() {
    let root = scratch("root");
    let cores = root.join("cores");
    std::fs::create_dir_all(&cores).unwrap();
    install(&cores);
    {
        let mut t = tree_mut();
        t.set_override(Override::Data, Some(root.join("Home")));
        t.set_override(Override::Config, Some(root.join("Config")));
    }
    let game = root.join("game.tst");
    std::fs::write(&game, [b'V', b'1', b'T', b'C', 4, 0, 1, 2, 3, 4]).unwrap();
    let rt = Runtime::new(&Config { fetch: None, player_cores: None, cores: Some(vec![cores.to_string_lossy().into_owned()]), development: Some(false), sqlite: None, lender: None });
    let game_str = game.to_string_lossy().into_owned();
    let id = rt.open(&Asked { path: Some(&game_str), console: None, engine: None, opened: OpenedWith::default() }).unwrap();
    let s = rt.sessions.get(id).unwrap();
    let call = Call { rt: &rt, s: &s, asked: id, read_only: false };

    let info: Value = serde_json::from_slice(&machine::info(&call).unwrap()).unwrap();
    assert_eq!(info["system"], "test");
    assert_eq!(info["byte_order"], "little");

    let spaces: Value = serde_json::from_slice(&machine::spaces(&call).unwrap()).unwrap();
    let ram = spaces.as_array().unwrap().iter().find(|x| x["name"] == "RAM").unwrap();
    assert_eq!(ram["byte_order"], "little");
    let ram_size = ram["size"].as_u64().unwrap() as usize;

    let mut bulk = vec![0u8; ram_size + 17];
    machine::space_read(&call, Raw::from_slice(b"RAM"), 13, &mut bulk).unwrap();
    for (i, &b) in bulk.iter().enumerate() {
        let mut one = [0u8; 1];
        machine::space_read(&call, Raw::from_slice(b"RAM"), 13 + i as u32, &mut one).unwrap();
        assert_eq!(b, one[0], "mismatch at offset {i}");
    }

    let fz_id = registries::freeze_add_wide(&call, Raw::from_slice(b"RAM"), 0x20, 0x1234_5678, 4, 1).unwrap();
    assert!(fz_id > 0);
    let list: Value = serde_json::from_slice(&registries::freeze_list(&call).unwrap()).unwrap();
    assert_eq!(list[0]["width"], 4);
    assert_eq!(list[0]["big_endian"], true);
    assert_eq!(list[0]["value"], 0x1234_5678);

    let caps: Value = serde_json::from_slice(&views::debug_caps(&call).unwrap()).unwrap();
    assert_eq!(caps["architecture"], "generic");
    assert_eq!(caps["system"], "test");
    assert_eq!(caps["tilemap_layers"], 0);
    assert_eq!(caps["has_oam_addr"], false);
    assert!(caps["gfx_views"].as_array().unwrap().iter().any(|v| v["id"] == "framebuffer"));

    let layers: Value = serde_json::from_slice(&views::tilemap_layers(&call).unwrap()).unwrap();
    assert_eq!(layers.as_array().unwrap().len(), 0);

    let fb = views::gfx_view(&call, Raw::from_slice(b"framebuffer")).unwrap();
    assert!(fb.len() > 8);
    let err = views::gfx_view(&call, Raw::from_slice(b"ps1_vram")).unwrap_err();
    assert_eq!(err.0, status::ABSENT);

    assert_eq!(info["halted"], false);
    assert_eq!(info["paused"], false);
    let cap_names: Vec<&str> = info["capabilities"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(cap_names.contains(&"units"));
    assert!(cap_names.contains(&"telemetry"));
    assert!(cap_names.contains(&"profile"));
    assert!(cap_names.contains(&"coverage"));

    let units: Value = serde_json::from_slice(&views::telemetry(&call, telemetry::UNITS).unwrap()).unwrap();
    let timer = units.as_array().unwrap().iter().find(|u| u["name"] == "Timer").unwrap();
    assert_eq!(timer["kind"], "timer");
    assert_eq!(timer["writable_registers"], true);
    assert!(timer["registers"].as_array().unwrap().iter().any(|r| r["name"] == "Frames"));

    assert_eq!(caps["can_set_register"], true);
    assert_eq!(caps["can_disassemble_ex"], true);
    assert_eq!(caps["can_trace"], true);
    assert_eq!(caps["can_hw_events"], true);
    assert_eq!(caps["can_cdl"], true);

    let timer_id = timer["id"].as_u64().unwrap() as u32;
    machine::set_register(&call, 0, Raw::from_slice(b"F"), 7).unwrap();
    machine::set_register(&call, timer_id, Raw::from_slice(b"Count"), 0x42).unwrap();
    let ro_err = machine::set_register(&call, timer_id, Raw::from_slice(b"Frames"), 1).unwrap_err();
    assert_eq!(ro_err.0, status::READ_ONLY);
    let wide_err = machine::set_register(&call, timer_id, Raw::from_slice(b"Count"), 0x1FF).unwrap_err();
    assert_eq!(wide_err.0, status::BAD_ARGUMENT);

    let dis_ex: Value = serde_json::from_slice(&machine::disassemble(&call, 0, Raw::from_slice(b"RAM"), 0, 2, Raw::from_slice(br#"["m8","x16"]"#)).unwrap()).unwrap();
    assert!(dis_ex[0]["operands"].as_str().unwrap().contains(";f=0x9"));

    registries::trace_op(&call, trace::ARM, Raw::from_slice(br#"{"processors":[0],"capacity":64,"memory":true,"registers":true}"#)).unwrap();
    registries::hw_events_op(&call, hw_events::ARM, Raw::from_slice(br#"{"categories":1}"#)).unwrap();
    registries::cdl_op(&call, cdl::ARM, Raw::from_slice(br#"{"space":"RAM"}"#)).unwrap();
    registries::counters_op(&call, counters::ARM, Raw::from_slice(br#"{"space":"RAM","size":256}"#)).unwrap();

    s.frame(None).unwrap();

    let tr_status: Value = serde_json::from_slice(&registries::trace_op(&call, trace::STATUS, Raw::from_slice(b"{}")).unwrap()).unwrap();
    assert_eq!(tr_status["supported"], true);
    assert_eq!(tr_status["armed"], true);
    assert!(tr_status["buffered"].as_u64().unwrap() >= 1);
    let tr_tail: Value = serde_json::from_slice(&registries::trace_op(&call, trace::TAIL, Raw::from_slice(br#"{"count":10}"#)).unwrap()).unwrap();
    assert!(tr_tail["total"].as_u64().unwrap() >= 1);
    let trace_file = root.join("out.trace");
    let export_args = format!(r#"{{"path":"{}"}}"#, trace_file.to_string_lossy());
    let tr_exp: Value = serde_json::from_slice(&registries::trace_op(&call, trace::EXPORT, Raw::from_slice(export_args.as_bytes())).unwrap()).unwrap();
    assert!(tr_exp["written"].as_u64().unwrap() >= 1);
    assert!(trace_file.is_file());
    registries::trace_op(&call, trace::DISARM, Raw::from_slice(b"{}")).unwrap();

    let hw_snap: Value = serde_json::from_slice(&registries::hw_events_op(&call, hw_events::SNAPSHOT, Raw::from_slice(br#"{"which":0}"#)).unwrap()).unwrap();
    assert_eq!(hw_snap["events"].as_array().unwrap().len(), 1);
    assert_eq!(hw_snap["events"][0]["category_name"], "ppu_write");
    let hw_canvas = registries::hw_events_op(&call, hw_events::CANVAS, Raw::from_slice(br#"{"which":0,"backdrop":true}"#)).unwrap();
    let cw = u32::from_le_bytes(hw_canvas[0..4].try_into().unwrap());
    let ch = u32::from_le_bytes(hw_canvas[4..8].try_into().unwrap());
    assert_eq!((cw, ch), (341, 262));
    assert_eq!(hw_canvas.len(), 8 + (cw * ch * 4) as usize);

    let dot_arg = (12i64 << 32) | 34i64;
    machine::run_control(&call, run::TO_DOT, 0, dot_arg).unwrap();
    s.frame(None).unwrap();
    let hs: Value = serde_json::from_slice(&machine::halt_state(&call, 0).unwrap()).unwrap();
    assert!(hs["last_event_break"].as_str().unwrap().contains("scanline 12 dot 34"));
    machine::run_control(&call, run::RESUME, 0, 0).unwrap();

    let cdl_st: Value = serde_json::from_slice(&registries::cdl_op(&call, cdl::STATUS, Raw::from_slice(br#"{"space":"RAM"}"#)).unwrap()).unwrap();
    assert_eq!(cdl_st["supported"], true);
    assert!(cdl_st["spaces"][0]["code_bytes"].as_u64().unwrap() >= 1);
    let cdl_sl = registries::cdl_op(&call, cdl::SLICE, Raw::from_slice(br#"{"space":"RAM","address":0,"length":16}"#)).unwrap();
    assert_eq!(cdl_sl.len(), 16);
    let cdl_file = root.join("ram.cdl");
    let cdl_exp_args = format!(r#"{{"space":"RAM","path":"{}"}}"#, cdl_file.to_string_lossy());
    let cdl_exp: Value = serde_json::from_slice(&registries::cdl_op(&call, cdl::EXPORT, Raw::from_slice(cdl_exp_args.as_bytes())).unwrap()).unwrap();
    assert_eq!(cdl_exp["bytes"], 256);
    registries::cdl_op(&call, cdl::CLEAR, Raw::from_slice(br#"{"space":"RAM"}"#)).unwrap();
    let cdl_imp_args = format!(r#"{{"space":"RAM","path":"{}","merge":true}}"#, cdl_file.to_string_lossy());
    registries::cdl_op(&call, cdl::IMPORT, Raw::from_slice(cdl_imp_args.as_bytes())).unwrap();

    let cnt_slice: Value = serde_json::from_slice(&registries::counters_op(&call, counters::SLICE, Raw::from_slice(br#"{"address":0,"length":8}"#)).unwrap()).unwrap();
    assert_eq!(cnt_slice["space"], "RAM");
    assert_eq!(cnt_slice["writes"].as_array().unwrap().len(), 8);
    assert_eq!(cnt_slice["write_age"].as_array().unwrap().len(), 8);

    machine::space_write(&call, Raw::from_slice(b"RAM"), 0x40, Raw::from_slice(&[0xDE, 0xAD, 0xBE, 0xEF])).unwrap();
    let found: Value = serde_json::from_slice(&machine::space_search(&call, Raw::from_slice(br#"{"space":"RAM","kind":"hex","pattern":"DE ?? BE EF"}"#)).unwrap()).unwrap();
    assert_eq!(found["total_matches"], 1);
    assert_eq!(found["matches"][0]["address"], 0x40);

    let mmio: Value = serde_json::from_slice(&views::mmio_registers(&call, Raw::none()).unwrap()).unwrap();
    assert_eq!(mmio["system"], "test");

    let counters: Value = serde_json::from_slice(&views::telemetry(&call, telemetry::COUNTERS).unwrap()).unwrap();
    assert!(counters.as_array().unwrap().iter().any(|c| c["name"] == "test.frames"));

    let phases: Value = serde_json::from_slice(&views::telemetry(&call, telemetry::PHASES).unwrap()).unwrap();
    assert!(!phases.as_array().unwrap().is_empty());
    assert!(phases[0]["name"].is_string());
    assert!(phases[0]["ms"].is_number());

    let audio = views::audio_peek(&call).unwrap();
    assert!(audio.len() >= 4);

    let bad_proc = machine::disassemble(&call, 9, Raw::from_slice(b"RAM"), 0, 4, Raw::none()).unwrap_err();
    assert_eq!(bad_proc.0, status::BAD_ARGUMENT);

    let ep_id = machine::run_control(&call, run::TO_ADDRESS, 0, 0x10).unwrap();
    assert!(ep_id > 0);
    let listed_before: Value = serde_json::from_slice(&registries::bp_list(&call, 0).unwrap()).unwrap();
    assert_eq!(listed_before["code"].as_array().unwrap().len(), 1);
    assert_eq!(listed_before["code"][0]["ephemeral"], true);
    machine::run_control(&call, run::RESUME, 0, 0).unwrap();
    let listed_after: Value = serde_json::from_slice(&registries::bp_list(&call, 0).unwrap()).unwrap();
    assert_eq!(listed_after["code"].as_array().unwrap().len(), 0);

    let code_bp = registries::bp_add(&call, 0, Raw::from_slice(br#"{"address":32,"condition":"frame >= 0","log_expr":"frame"}"#)).unwrap();
    let data_bp = registries::bp_add_data(&call, 0, Raw::from_slice(br#"{"space":"RAM","address":4,"end":6,"on_read":true,"condition":"frame >= 0","log_expr":"frame"}"#)).unwrap();
    registries::bp_set_enabled(&call, 0, code_bp as u32, false).unwrap();
    let bps: Value = serde_json::from_slice(&registries::bp_list(&call, 0).unwrap()).unwrap();
    assert_eq!(bps["code"][0]["id"], code_bp);
    assert_eq!(bps["code"][0]["enabled"], false);
    assert_eq!(bps["code"][0]["condition"], "frame >= 0");
    assert_eq!(bps["code"][0]["log_expr"], "frame");
    assert_eq!(bps["code"][0]["hit_count"], 0);
    assert_eq!(bps["code"][0]["access"], "x");
    assert_eq!(bps["data"][0]["id"], data_bp);
    assert_eq!(bps["data"][0]["on_read"], true);
    assert_eq!(bps["data"][0]["access"], "r");
    assert_eq!(bps["data"][0]["log_expr"], "frame");
    registries::bp_remove(&call, 0, code_bp as u32).unwrap();
    registries::bp_remove(&call, 0, data_bp as u32).unwrap();

    registries::coverage_op(&call, 0, coverage::ARM, Raw::from_slice(b"{}")).unwrap();
    let cov_status: Value = serde_json::from_slice(&registries::coverage_op(&call, 0, coverage::STATUS, Raw::from_slice(b"{}")).unwrap()).unwrap();
    assert_eq!(cov_status["armed"], true);
    registries::profile_op(&call, 0, profile::ARM, Raw::from_slice(b"{}")).unwrap();
    let prof_status: Value = serde_json::from_slice(&registries::profile_op(&call, 0, profile::STATUS, Raw::from_slice(b"{}")).unwrap()).unwrap();
    assert_eq!(prof_status["profiling"], true);

    drop(s);
    let _ = rt.close(id);
    let _ = std::fs::remove_dir_all(&root);
}
