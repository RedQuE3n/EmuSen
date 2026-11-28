//! Integration tests for ABI 51 `emusen_sys_telemetry_snapshot` safe wrapper.

use emusen_client_fixture::{library, World};
use emusen_platform_client::sysinfo::TelemetryPaths;
use emusen_platform_client::{Error, Platform};

#[test]
fn sys_telemetry_snapshot_parses_host_process_and_storage_paths() {
    let world = World::new("platform-client-sysinfo");
    let platform = Platform::load(library()).unwrap();

    let base = platform.sys_telemetry_snapshot(None).unwrap();
    assert_eq!(base.schema, 1);
    assert!(base.host.cpu.logical_cores >= 1);
    assert!(base.process.pid > 0);
    assert!(base.process.storage.games_library_bytes.is_none());

    let ds = world.root.join("DataStore");
    let games = world.root.join("Games");
    std::fs::create_dir_all(ds.join("Saves/Save States")).unwrap();
    std::fs::create_dir_all(&games).unwrap();
    std::fs::write(ds.join("Saves/slot.srm"), vec![0u8; 96]).unwrap();
    std::fs::write(ds.join("Saves/Save States/slot.state"), vec![0u8; 160]).unwrap();
    std::fs::write(games.join("sample.sfc"), vec![0u8; 1024]).unwrap();

    let paths = TelemetryPaths {
        data_store: Some(ds.to_string_lossy().into_owned()),
        games: Some(games.to_string_lossy().into_owned()),
        refresh_storage: true,
        ..TelemetryPaths::default()
    };
    let snap = platform.sys_telemetry_snapshot(Some(&paths)).unwrap();
    assert_eq!(snap.schema, 1);
    assert_eq!(snap.process.storage.categories.saves, 96);
    assert_eq!(snap.process.storage.categories.save_states, 160);
    assert_eq!(snap.process.storage.writable_total_bytes, 256);
    assert_eq!(snap.process.storage.games_library_bytes, Some(1024));
    assert!(!snap.host.mounts.is_empty());
}

#[test]
fn sys_telemetry_snapshot_rejects_malformed_paths_json() {
    let _world = World::new("platform-client-sysinfo-err");
    let platform = Platform::load(library()).unwrap();
    let err = platform.sys_telemetry_snapshot_raw(Some("{bad")).unwrap_err();
    assert!(matches!(err, Error::Status { name: "EMUSEN_PLATFORM_PARSE", .. }), "expected PARSE status, got {err:?}");
}
