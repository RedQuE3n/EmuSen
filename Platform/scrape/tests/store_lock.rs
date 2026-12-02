//! One scraper a store across processes (emusen_scrape.h 1.1): a second handle, in another process or this one, is refused while the first holds it - see EmuSen_LibraryTools.md §8.8.

use emusen_scrape::{Error, Scraper, abi};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const SETTINGS: &str = r#"{"developer_files":false,"openemu":false,"test":{"offline":true}}"#;

fn open(dir: &Path) -> Result<Scraper, Error> {
    Scraper::open(emusen_sqlite::for_tests(), &dir.to_string_lossy(), None, &[], SETTINGS)
}

fn refused(r: Result<Scraper, Error>) -> Error {
    match r {
        Ok(_) => panic!("a second scraper opened a held store"),
        Err(e) => e,
    }
}

fn wait_for(file: &Path) {
    let until = Instant::now() + Duration::from_secs(60);
    while !file.exists() {
        assert!(Instant::now() < until, "{} never appeared", file.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_second_process_is_refused_while_the_first_holds_the_store() {
    if let Some(dir) = std::env::var_os("SCRAPE_LOCK_HOLDER").map(PathBuf::from) {
        let held = open(&dir).expect("the holder opens the store");
        std::fs::write(dir.join("held"), b"").unwrap();
        wait_for(&dir.join("release"));
        drop(held);
        return;
    }
    let dir = std::env::var("TMPDIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join(format!("emusen-scrape-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut holder = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["a_second_process_is_refused_while_the_first_holds_the_store", "--exact", "--nocapture", "--test-threads=1"])
        .env("SCRAPE_LOCK_HOLDER", &dir)
        .spawn()
        .unwrap();
    wait_for(&dir.join("held"));

    let other = refused(open(&dir));
    assert_eq!(other.status(), abi::STORE_IN_USE);
    assert!(other.words().contains("in use by another program") && other.words().contains("Close the other"), "{}", other.words());

    std::fs::write(dir.join("release"), b"").unwrap();
    assert!(holder.wait().unwrap().success(), "the holding process failed");
    let mine = open(&dir).expect("the store opens once the other process let it go");
    let again = refused(open(&dir));
    assert_eq!(again.status(), abi::STORE_IN_USE);
    assert!(again.words().contains("EmuSen's scraper in this program"), "{}", again.words());
    drop(mine);
    drop(open(&dir).expect("closing a handle lets the store go"));
    let _ = std::fs::remove_dir_all(&dir);
}

// A handle for finding pictures alone (1.2) makes no folder and no media.db, holds no lock, and finds a picture already there.
#[test]
fn a_handle_for_sources_alone_makes_nothing_on_disk_and_holds_no_lock() {
    let sqlite = emusen_sqlite::for_tests();
    let dir = std::env::var("TMPDIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join(format!("emusen-scrape-alone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = dir.join("Media");
    let esde = dir.join("esde");
    std::fs::create_dir_all(esde.join("snes").join("covers")).unwrap();
    std::fs::write(esde.join("snes").join("covers").join("Game.png"), b"png").unwrap();
    let settings = format!(r#"{{"developer_files":false,"openemu":false,"sources_alone":true,"esde_media":{:?},"test":{{"offline":true}}}}"#, esde.to_string_lossy());
    let alone = Scraper::open(sqlite.clone(), &store.to_string_lossy(), None, &[], &settings).expect("a handle for sources alone opens");
    let game = emusen_scrape::media::Game { file: "/roms/snes/Game.sfc", folder_path: String::new(), folder: false };
    let found = alone.locate("snes", &game, "cover").unwrap().map(|(_, p)| p);
    assert_eq!(found.as_deref(), Some(esde.join("snes").join("covers").join("Game.png").to_string_lossy().as_ref()));
    assert!(!store.exists(), "a handle for sources alone made {}", store.display());
    let full = open(&store).expect("a full handle opens beside one for sources alone");
    assert!(store.join("media.db").exists());
    drop(full);
    drop(alone);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_handle_for_sources_alone_reads_existing_media_db_without_locking() {
    use emusen_scrape::store::{Key, Record, State, Store};

    let sqlite = emusen_sqlite::for_tests();
    let dir = std::env::var("TMPDIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join(format!("emusen-scrape-alone-meta-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = dir.join("Media");
    let rom = "/roms/snes/Chrono.sfc";

    // Seed `<store>/media.db` with a Found game record, then open and drop a full Scraper handle.
    {
        let db = Store::open(sqlite.clone(), &store.to_string_lossy()).unwrap();
        let key = Key::md5("0123456789abcdef0123456789abcdef", 16384);
        db.remember_file(rom, key.bytes, 1_700_000_000, key.md5_text(), "deadbeef", "0123456789abcdef0123456789abcdef01234567").unwrap();
        let mut rec = Record::new(&key, State::Found, 1_700_000_000 * 10_000_000);
        rec.name = Some("Chrono".into());
        rec.release_date = Some("1995-03-11".into());
        rec.genre = Some("Role playing games".into());
        rec.players = Some("1".into());
        rec.description = Some("A timeless adventure.".into());
        db.record(&rec).unwrap();
    }
    let seeded = open(&store).expect("a full handle opens the seeded store");
    drop(seeded);

    let alone_settings = r#"{"developer_files":false,"openemu":false,"sources_alone":true,"test":{"offline":true}}"#;
    let alone = Scraper::open(sqlite.clone(), &store.to_string_lossy(), None, &[], alone_settings).expect("a sources-alone handle opens an existing media.db");
    let found: serde_json::Value = serde_json::from_str(&alone.get_request(r#"{"what":"found"}"#).unwrap()).unwrap();
    let rec = found.get(rom).expect("the seeded game record is read in sources-alone mode");
    assert_eq!(rec["release_date"].as_str(), Some("1995-03-11"));
    assert_eq!(rec["genre"].as_str(), Some("Role playing games"));
    assert_eq!(rec["players"].as_str(), Some("1"));
    assert_eq!(rec["description"].as_str(), Some("A timeless adventure."));

    // A full handle opens concurrently while the sources-alone handle remains alive.
    let full = open(&store).expect("a full handle opens beside one for sources alone without STORE_IN_USE");
    let full_found: serde_json::Value = serde_json::from_str(&full.get_request(r#"{"what":"found"}"#).unwrap()).unwrap();
    assert_eq!(full_found[rom]["release_date"].as_str(), Some("1995-03-11"));
    drop(full);
    drop(alone);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sources_alone_reads_uncheckpointed_wal_rows_beside_active_writer_without_lock_file() {
    use emusen_scrape::store::{Key, Record, State, Store};

    let sqlite = emusen_sqlite::for_tests();
    let dir = std::env::var("TMPDIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join(format!("emusen-scrape-alone-wal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = dir.join("Media");
    let rom = "/roms/snes/WalGame.sfc";

    // Keep the writer open so its committed WAL rows remain uncheckpointed.
    let writer = Store::open(sqlite.clone(), &store.to_string_lossy()).unwrap();
    let key = Key::md5("fedcba9876543210fedcba9876543210", 32768);
    writer.remember_file(rom, key.bytes, 1_700_000_000, key.md5_text(), "cafebabe", "fedcba9876543210fedcba9876543210fedcba98").unwrap();
    let mut rec = Record::new(&key, State::Found, 1_700_000_000 * 10_000_000);
    rec.release_date = Some("1994-04-02".into());
    rec.genre = Some("Adventure".into());
    rec.players = Some("1".into());
    rec.description = Some("Committed in WAL.".into());
    writer.record(&rec).unwrap();
    assert!(store.join("media.db-wal").is_file() && std::fs::metadata(store.join("media.db-wal")).unwrap().len() > 0);
    assert!(!store.join("media.db.lock").exists());

    let alone_settings = r#"{"developer_files":false,"openemu":false,"sources_alone":true,"test":{"offline":true}}"#;
    let alone = Scraper::open(sqlite, &store.to_string_lossy(), None, &[], alone_settings).expect("sources_alone opens alongside active WAL writer");
    assert!(!store.join("media.db.lock").exists(), "sources_alone must not create media.db.lock");
    let found: serde_json::Value = serde_json::from_str(&alone.get_request(r#"{"what":"found"}"#).unwrap()).unwrap();
    assert_eq!(found[rom]["release_date"].as_str(), Some("1994-04-02"));
    assert_eq!(found[rom]["genre"].as_str(), Some("Adventure"));
    assert_eq!(found[rom]["description"].as_str(), Some("Committed in WAL."));

    drop(alone);
    drop(writer);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sources_alone_handles_near_exhausted_daily_quota_without_writing() {
    use emusen_scrape::quota;
    use emusen_scrape::store::{Day, Store};

    const NOW: i64 = 1_790_000_000 * 10_000_000;
    let sqlite = emusen_sqlite::for_tests();
    let dir = std::env::var("TMPDIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join(format!("emusen-scrape-alone-quota-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = dir.join("Media");
    let today = quota::day_of(NOW);
    {
        let db = Store::open(sqlite.clone(), &store.to_string_lossy()).unwrap();
        let day = Day { day: today.clone(), requests: 99, ko: 0, max_per_day: Some(100), max_ko_per_day: None, stopped_until: None, stop_reason: None };
        db.save_day(&day).unwrap();
    }

    let settings = format!(r#"{{"developer_files":false,"openemu":false,"sources_alone":true,"test":{{"offline":true,"clock":{NOW}}}}}"#);
    let alone = Scraper::open(sqlite.clone(), &store.to_string_lossy(), None, &[], &settings).unwrap();
    let q: serde_json::Value = serde_json::from_str(&alone.get_request(r#"{"what":"quota"}"#).unwrap()).unwrap();
    assert_eq!(q["gate"].as_str(), Some("stopped"));

    let plan: serde_json::Value = serde_json::from_str(&alone.get_request(r#"{"what":"plan","games":["/roms/snes/Game.sfc"],"kinds":["cover"]}"#).unwrap()).unwrap();
    assert_eq!(plan["games"].as_i64(), Some(1));

    let progress: serde_json::Value = serde_json::from_str(&alone.progress_request("{}").unwrap()).unwrap();
    assert_eq!(progress["quota"]["gate"].as_str(), Some("stopped"));
    drop(alone);

    let check = Store::open(sqlite, &store.to_string_lossy()).unwrap();
    assert_eq!(check.day(&today).unwrap().stopped_until, None, "read-only stop_for_the_day must not write media.db");
    drop(check);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sources_alone_blocks_mutations_folder_moves_and_background_hashing() {
    use emusen_scrape::store::{Key, Record, State, Store, Stored};

    let sqlite = emusen_sqlite::for_tests();
    let dir = std::env::var("TMPDIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join(format!("emusen-scrape-alone-guards-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = dir.join("Media");
    let roms = dir.join("Roms");
    let sub_rom = roms.join("snes").join("RPG").join("Flat.sfc");
    std::fs::create_dir_all(sub_rom.parent().unwrap()).unwrap();
    std::fs::write(&sub_rom, vec![0x11u8; 4096]).unwrap();
    let flat_cover = store.join("snes").join("covers").join("Flat.png");
    std::fs::create_dir_all(flat_cover.parent().unwrap()).unwrap();
    std::fs::write(&flat_cover, b"png").unwrap();

    let big_rom = roms.join("psx").join("Big.iso");
    std::fs::create_dir_all(big_rom.parent().unwrap()).unwrap();
    std::fs::write(&big_rom, vec![0x22u8; 4096]).unwrap();
    let (big_bytes, big_mtime) = emusen_galaxia::files::file_info(&big_rom).unwrap();

    {
        let db = Store::open(sqlite.clone(), &store.to_string_lossy()).unwrap();
        let key = Key::md5("11111111111111111111111111111111", 4096);
        db.remember_file(&sub_rom.to_string_lossy(), key.bytes, 1_700_000_000, key.md5_text(), "12345678", "1111111111111111111111111111111111111111").unwrap();
        db.record(&Record::new(&key, State::Found, 1_700_000_000 * 10_000_000)).unwrap();
        db.record_media(&key, &Stored { ty: "cover".into(), relative_path: "snes/covers/Flat.png".into(), region: None, sha1: None }, 1_700_000_000 * 10_000_000).unwrap();
        db.remember_fingerprint(&big_rom.to_string_lossy(), big_bytes, big_mtime, "fp0123456789").unwrap();
    }

    let settings = r#"{"developer_files":false,"openemu":false,"sources_alone":true,"test":{"offline":true}}"#;
    let alone = Scraper::open(sqlite.clone(), &store.to_string_lossy(), None, &[], settings).unwrap();

    // Updating settings must not flip sources_alone, move flat art, or fail on the read-only store.
    let req = format!(r#"{{"op":"settings","developer_files":true,"sources_alone":false,"roms":{:?}}}"#, roms.to_string_lossy());
    assert_eq!(alone.change_request(&req).unwrap(), "true");
    assert!(alone.settings().sources_alone, "apply_settings must preserve sources_alone");
    assert!(flat_cover.is_file(), "flat art must remain unmoved in sources_alone mode");

    // Ending gameplay must not spawn background hashing on a read-only store.
    alone.set_playing(false);
    std::thread::sleep(Duration::from_millis(50));

    // Mutating change ops are rejected with BadRequest in sources_alone mode.
    for req in [
        format!(r#"{{"op":"forget","path":{:?}}}"#, sub_rom.to_string_lossy()),
        format!(r#"{{"op":"forget_unfound","path":{:?}}}"#, sub_rom.to_string_lossy()),
        r#"{"op":"clean_up","relatives":["snes/covers/Flat.png"]}"#.to_string(),
        format!(r#"{{"op":"search","path":{:?},"system":"snes","text":"Flat"}}"#, sub_rom.to_string_lossy()),
    ] {
        let err = alone.change_request(&req).unwrap_err();
        assert_eq!(err.status(), abi::BAD_REQUEST, "{req} -> {err:?}");
    }
    drop(alone);

    let check = Store::open(sqlite, &store.to_string_lossy()).unwrap();
    assert_eq!(check.unhashed().unwrap().len(), 1, "background hashing must not have mutated media.db");
    drop(check);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sources_alone_falls_back_on_newer_or_tableless_media_db() {
    use emusen_scrape::store::{FILE_NAME, SCHEMA_VERSION};
    use emusen_sqlite::Connection;

    let sqlite = emusen_sqlite::for_tests();
    let dir = std::env::var("TMPDIR").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join(format!("emusen-scrape-alone-probe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let settings = r#"{"developer_files":false,"openemu":false,"sources_alone":true,"test":{"offline":true}}"#;

    let newer = dir.join("newer");
    std::fs::create_dir_all(&newer).unwrap();
    {
        let db = Connection::open(sqlite.clone(), &newer.join(FILE_NAME).to_string_lossy()).unwrap();
        db.execute(&format!("PRAGMA user_version = {};", SCHEMA_VERSION + 1)).unwrap();
    }
    let a = Scraper::open(sqlite.clone(), &newer.to_string_lossy(), None, &[], settings).expect("newer schema falls back to :memory:");
    assert_eq!(a.get_request(r#"{"what":"found"}"#).unwrap(), "{}");
    drop(a);

    let tableless = dir.join("tableless");
    std::fs::create_dir_all(&tableless).unwrap();
    {
        let db = Connection::open(sqlite.clone(), &tableless.join(FILE_NAME).to_string_lossy()).unwrap();
        db.execute(&format!("PRAGMA user_version = {SCHEMA_VERSION};")).unwrap();
    }
    let b = Scraper::open(sqlite, &tableless.to_string_lossy(), None, &[], settings).expect("table-less DB falls back to :memory:");
    assert_eq!(b.get_request(r#"{"what":"found"}"#).unwrap(), "{}");
    drop(b);
    let _ = std::fs::remove_dir_all(&dir);
}
