#[cfg(test)]
mod identity_tests {
    use crate::run::scraped_first;

    #[test]
    fn a_patched_package_sends_its_dump_unless_its_identity_is_patched() {
        let manifest = |identity: &str| {
            format!(
                r#"{{"format":"emusen-package","version":"1.0","system":"snes","mode":"linked","game":{{"role":"image","where":"library","path":"snes/a.sfc"}},
                "patches":[{{"file":"a.bps","format":"bps"}}],"patched":{{"size":4,"crc32":"0000000a","md5":"0000000000000000000000000000000b","sha1":"000000000000000000000000000000000000000c"}},"identity":"{identity}"}}"#
            )
        };
        let original = emusen_galaxia::package::parse(&manifest("original")).unwrap();
        assert_eq!(scraped_first(&original), None, "identity original sends the file's hashes, the dump's");
        let patched = emusen_galaxia::package::parse(&manifest("patched")).unwrap();
        let h = scraped_first(&patched).unwrap();
        assert_eq!((h.crc32.as_str(), h.size), ("0000000a", 4));
    }
}

#[cfg(test)]
mod cover_found_tests {
    use crate::Scraper;
    use serde_json::json;
    use std::sync::Arc;

    const GAME: &str = "/roms/snes/Game.sfc";

    /// What decides a run's failover is the cover found: a game showing its own title screen or another game's cover as its cover, with none found for it, still lacks one, while `media` gives the picture shown (EmuSen_Backend.md §30.6).
    #[test]
    fn a_game_showing_a_chosen_cover_still_lacks_the_cover_found() {
        let sqlite = emusen_sqlite::for_tests();
        let dir = std::env::var("TMPDIR").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join(format!("emusen-scrape-cover-found-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let snes = dir.join("esde").join("snes");
        for (folder, name) in [("titlescreens", "Game.png"), ("covers", "Other.png")] {
            std::fs::create_dir_all(snes.join(folder)).unwrap();
            std::fs::write(snes.join(folder).join(name), folder).unwrap();
        }
        let library = Arc::new(emusen_library::Library::open(sqlite.clone(), &dir.join("games.db").to_string_lossy()).unwrap());
        let settings = json!({ "developer_files": false, "openemu": false, "sources_alone": true, "esde_media": dir.join("esde").to_string_lossy(), "cores": [["snes"]], "test": { "offline": true } });
        let scraper = Scraper::open(sqlite, &dir.join("Media").to_string_lossy(), Some(library.clone()), &[], &settings.to_string()).unwrap();
        let cores = crate::consoles::cores(&scraper.settings().cores);
        let game = crate::media::Game { file: GAME, folder_path: String::new(), folder: false };
        for (field, value, shown) in [("covertype", "titlescreen", snes.join("titlescreens").join("Game.png")), ("coverfrom", "/roms/snes/Other.sfc", snes.join("covers").join("Other.png"))] {
            library.change_request(&json!({ "op": "save_edits", "path": GAME, "changes": { "covertype": null, "coverfrom": null } }).to_string()).unwrap();
            library.change_request(&json!({ "op": "save_edits", "path": GAME, "changes": { field: value } }).to_string()).unwrap();
            let shown = shown.to_string_lossy().into_owned();
            assert_eq!(scraper.locate("snes", &game, "cover").unwrap().map(|(_, p)| p), Some(shown), "{field}: the picture shown");
            assert_eq!(scraper.inner.cover_found(GAME, &cores), None, "{field}: no cover found, so the failover still asks for one");
        }
        drop(scraper);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scraper_can_be_moved_after_start_and_shuts_down_cleanly() {
        let sqlite = emusen_sqlite::for_tests();
        let dir = std::env::var("TMPDIR").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir()).join(format!("emusen-scrape-move-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let rom = dir.join("Game.sfc");
        std::fs::write(&rom, b"sixteen bytes!!!").unwrap();
        let mut embedded = vec![b'E', b'S', b'S', b'D', 1, 1, 0x55];
        embedded.extend(br#"{"devid":"dev","devpassword":"pass","softname":"EmuSen"}"#.iter().map(|b| b ^ 0x55));
        let store_dir = dir.join("Media").to_string_lossy().into_owned();
        let settings = json!({ "developer_files": false, "openemu": false, "test": { "offline": true } }).to_string();
        let scraper = Scraper::open(sqlite.clone(), &store_dir, None, &embedded, &settings).unwrap();
        let choices = crate::run::Choices { kinds: vec![crate::kinds::COVER], region: "wor".into(), language: "en".into(), region_fallback: true, threads: 1, refresh: false };
        let queued = scraper.start(&[(rom.to_string_lossy().into_owned(), "snes".into())], crate::store::Priority::Library, false, false, None, true, choices).unwrap();
        assert_eq!(queued, 1);
        let boxed = Box::new(scraper);
        std::thread::spawn(move || {
            let moved = *boxed;
            moved.wait(1, 2_000);
            moved.cancel();
            drop(moved);
        })
        .join()
        .unwrap();
        let reopened = Scraper::open(sqlite, &store_dir, None, &embedded, &settings);
        assert!(reopened.is_ok(), "store lock must be released on drop after move");
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
