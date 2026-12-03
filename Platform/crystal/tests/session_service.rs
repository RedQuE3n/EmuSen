//! Tests for session service metadata (`system`, `byte_order`), bulk `space_read` parity, and wide freezes.

use emusen_core_host::{sha256, sidecar, trust::MANIFEST};
use emusen_crystal::open::Asked;
use emusen_crystal::runtime::{Config, Runtime};
use emusen_crystal::service::{args::Raw, machine, registries, views, Call};
use emusen_session_service::abi::{coverage, profile, run, status, telemetry};
use emusen_crystal::session::OpenedWith;
use emusen_galaxia::tree::{tree_mut, Override};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn example(name: &str) -> PathBuf {
    let profile = std::env::current_exe().unwrap().parent().unwrap().parent().unwrap().to_path_buf();
    profile.join("examples").join(format!("lib{name}.so"))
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
    assert_eq!(timer["writable_registers"], false);
    assert!(timer["registers"].as_array().unwrap().iter().any(|r| r["name"] == "Frames"));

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
