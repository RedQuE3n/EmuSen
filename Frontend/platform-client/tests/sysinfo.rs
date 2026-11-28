//! Integration tests for ABI 51 `emusen_sys_telemetry_snapshot` safe wrapper.

use emusen_client_fixture::{library, World};
use emusen_platform_client::sysinfo::TelemetryPaths;
use emusen_platform_client::{Error, Platform};

#[test]
fn sys_telemetry_snapshot_parses_host_process_and_storage_paths() {
    let world = World::new("platform-client-sysinfo");
    let platform = Platform::load(library()).unwrap();

    let base = platform.sys_telemetry_snapshot(None).unwrap();
    assert_eq!(base.schema(), 1);
    assert!(base.cpu()["logical_cores"].as_u64().unwrap_or(0) >= 1);
    assert!(base.pid() > 0);
    assert!(base.games_library_bytes().is_none());

    let ds = world.root.join("DataStore");
    let games = world.root.join("Games");
    std::fs::create_dir_all(ds.join("Saves/Save States")).unwrap();
    std::fs::create_dir_all(&games).unwrap();
    std::fs::write(ds.join("Saves/slot.srm"), vec![0u8; 96]).unwrap();
    std::fs::write(ds.join("Saves/Save States/slot.state"), vec![0u8; 160]).unwrap();
    std::fs::write(games.join("sample.sfc"), vec![0u8; 1024]).unwrap();

    let mut paths = TelemetryPaths::default();
    paths.set_dir("data_store", &ds.to_string_lossy());
    paths.set_dir("games", &games.to_string_lossy());
    paths.set_storage_flags(true, false);

    let snap = platform.sys_telemetry_snapshot(Some(&paths)).unwrap();
    assert_eq!(snap.schema(), 1);
    assert_eq!(snap.storage_category("saves"), 96);
    assert_eq!(snap.storage_category("save_states"), 160);
    assert_eq!(snap.storage()["writable_total_bytes"].as_u64(), Some(256));
    assert_eq!(snap.games_library_bytes(), Some(1024));
    assert!(!snap.mounts().is_empty());
}

#[test]
fn sys_telemetry_snapshot_rejects_malformed_paths_json() {
    let _world = World::new("platform-client-sysinfo-err");
    let platform = Platform::load(library()).unwrap();
    let err = platform.sys_telemetry_snapshot_raw(Some("{bad")).unwrap_err();
    assert!(matches!(err, Error::Status { name: "EMUSEN_PLATFORM_PARSE", .. }), "expected PARSE status, got {err:?}");
}
