//! Tests for `SessionService` debug wrappers: info, spaces, read/write, and run control.

use emusen_client_fixture::{library, World};
use emusen_crystal_client::consts::{RUN_STEP, RUN_TO_FRAME};
use emusen_crystal_client::{service_flags, Api, Config, Error, Open, Runtime};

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
    rt.close(sid).unwrap();
}
