//! Tests for `SessionService` debug wrappers: info, spaces, read/write, and run control.

use emusen_client_fixture::{library, World};
use emusen_crystal_client::consts::{RUN_RESUME, RUN_STEP, RUN_TO_ADDRESS, RUN_TO_FRAME};
use emusen_crystal_client::{service_flags, Api, Config, Error, Open, Runtime};
use serde_json::json;

fn open_test_session(world: &World) -> (Runtime, u32) {
    let player = world.dir("Cores");
    world.player_core(&player);
    let api = Api::load(library()).unwrap();
    let cfg = Config { development: false, cores: Some(Vec::new()), player_cores: Some(vec![player.to_str().unwrap().into()]) };
    let rt = Runtime::new(&api, &cfg).unwrap();
    let sha = rt.cores().unwrap().into_iter().find(|c| c.directory.as_deref() == Some("player")).and_then(|c| c.sha256).unwrap();
    rt.core_approve(&sha).unwrap();
    let rom = world.game("WrapProbe.tst", &[0x12, 0x34, 0x56, 0x78]);
    let sid = rt.open(&Open { path: Some(rom.to_str().unwrap().into()), ..Open::default() }).unwrap();
    (rt, sid)
}

#[test]
fn session_service_debug_wrappers_enforce_read_only_and_step_frames() {
    let world = World::new("crystal-debug-wrappers");
    let (rt, sid) = open_test_session(&world);

    let ro = rt.session_service(sid, service_flags::READ_ONLY).unwrap();
    let info = ro.info_json(sid).unwrap();
    let f0 = info["frame"].as_u64().unwrap();
    let spaces = ro.spaces_json(sid).unwrap();
    assert!(!spaces.as_array().unwrap().is_empty());

    let space_name = spaces[0]["name"].as_str().unwrap().to_owned();
    let mut page = [0u8; 16];
    ro.space_read(sid, &space_name, 0, &mut page).unwrap();
    assert!(matches!(ro.run_control(sid, RUN_STEP, 0, 1), Err(Error::Status { name: "EMUSEN_SVC_READ_ONLY", .. })));

    let rw = rt.session_service(sid, 0).unwrap();
    if let Some(wr) = spaces.as_array().unwrap().iter().find(|s| s["writable"].as_bool() == Some(true)).and_then(|s| s["name"].as_str()) {
        rw.space_write(sid, wr, 0, &[0xAB, 0xCD]).unwrap();
        let mut back = [0u8; 2];
        rw.space_read(sid, wr, 0, &mut back).unwrap();
        assert_eq!(back, [0xAB, 0xCD]);
    }
    rw.run_control(sid, RUN_TO_FRAME, 0, (f0 + 1) as i64).unwrap();
    let mut fi = emusen_crystal_client::frame_info();
    for _ in 0..40 {
        let _ = rt.frame(sid, &mut fi);
        if rw.info_json(sid).unwrap()["frame"].as_u64().unwrap_or(0) > f0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(rw.info_json(sid).unwrap()["frame"].as_u64().unwrap_or(0) > f0);

    let units = rw.units(sid).unwrap();
    let timer = units.iter().find(|u| u.name == "Timer").expect("Timer unit present");
    assert!(timer.writable_registers && !timer.registers.is_empty());
    rw.set_register(sid, timer.id, "Count", 0x5A).unwrap();
    assert!(rw.units(sid).unwrap().iter().find(|u| u.id == timer.id).unwrap().registers.iter().any(|r| r.name == "Count" && r.value == 0x5A));
    assert!(matches!(rw.set_register(sid, timer.id, "Frames", 1), Err(Error::Status { name: "EMUSEN_SVC_READ_ONLY", .. })));
    assert!(matches!(ro.set_register(sid, timer.id, "Count", 0x11), Err(Error::Status { name: "EMUSEN_SVC_READ_ONLY", .. })));
    let counters = rw.telemetry_counters(sid).unwrap();
    assert!(counters.iter().any(|c| c.name == "test.frames"));
    let phases = rw.telemetry_phases(sid).unwrap();
    assert!(!phases.is_empty());
    let peek = rw.audio_peek_samples(sid).unwrap().unwrap();
    assert!(peek.sample_rate > 0);

    rw.coverage_set_armed(sid, 0, true).unwrap();
    assert_eq!(rw.coverage_status(sid, 0).unwrap()["armed"], true);
    let cov_q = rw.coverage_query(sid, 0, 0, 0x100, Some(16)).unwrap();
    assert!(cov_q["total"].as_u64().unwrap_or(0) > 0);
    rw.coverage_mark(sid, 0).unwrap();
    rw.coverage_clear_mark(sid, 0).unwrap();
    rw.coverage_set_armed(sid, 0, false).unwrap();

    rw.profile_set_armed(sid, 0, true).unwrap();
    assert_eq!(rw.profile_status(sid, 0).unwrap()["profiling"], true);
    assert!(rw.profile_hottest(sid, 0, Some(8)).unwrap().is_array());
    rw.profile_set_armed(sid, 0, false).unwrap();
    rw.profile_clear(sid, 0).unwrap();

    let fz = rw.freeze_add_wide(sid, "RAM", 0x10, 0xCAFE, 2, false).unwrap();
    assert!(rw.freeze_list(sid).unwrap().as_array().unwrap().iter().any(|x| x["id"] == fz));
    rw.freeze_remove(sid, fz as u32).unwrap();
    assert!(rw.freeze_list(sid).unwrap().as_array().unwrap().is_empty());

    rw.label_add(sid, 0x8000, "ResetEntry", Some("boot")).unwrap();
    assert_eq!(rw.label_at(sid, 0x8000).unwrap().unwrap()["name"], "ResetEntry");
    assert!(rw.label_list(sid).unwrap().as_array().unwrap().iter().any(|x| x["name"] == "ResetEntry"));
    rw.label_remove(sid, Some("ResetEntry"), 0).unwrap();
    assert!(rw.label_at(sid, 0x8000).unwrap().is_none());

    let code_bp = rw.bp_add(sid, 0, &json!({ "address": 0x12, "condition": "frame >= 0", "log_expr": "frame" })).unwrap();
    let data_bp = rw.bp_add_data(sid, 0, &json!({ "space": "RAM", "address": 0x04, "on_read": true, "log_expr": "frame" })).unwrap();
    rw.bp_set_enabled(sid, 0, code_bp as u32, false).unwrap();
    let bps = rw.bp_list(sid, 0).unwrap();
    assert_eq!(bps["code"][0]["enabled"], false);
    assert_eq!(bps["code"][0]["condition"], "frame >= 0");
    assert_eq!(bps["code"][0]["log_expr"], "frame");
    assert_eq!(bps["code"][0]["hit_count"], 0);
    assert_eq!(bps["data"][0]["access"], "r");
    rw.bp_remove(sid, 0, code_bp as u32).unwrap();
    rw.bp_remove(sid, 0, data_bp as u32).unwrap();

    let ep_bp = rw.run_control(sid, RUN_TO_ADDRESS, 0, 0x44).unwrap();
    assert!(ep_bp > 0);
    rw.run_control(sid, RUN_RESUME, 0, 0).unwrap();
    assert!(rw.bp_list(sid, 0).unwrap()["code"].as_array().unwrap().is_empty());

    rt.close(sid).unwrap();
}
