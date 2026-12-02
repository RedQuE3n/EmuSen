//! The library view's source over the real clients, built from this commit, in a scratch tree: the scan's request is
//! read from the player's settings and the shelves, games.db is where Galaxia names it, and a refresh of a synthetic game
//! makes the places and its console.

use emusen_client_fixture::{library, World};
use emusen_crystal_client::Config;
use emusen_esde::loader::ThemeSystem;
use emusen_platform_client::galaxia::consts::{FILE_GAMES, MODEL_APP_SETTINGS};
use emusen_platform_client::Platform;
use emusen_qt_models::clients::ClientSource;
use emusen_qt_models::library::{refresh, Kind};

#[test]
fn the_client_source_scans_the_player_s_folder_and_makes_the_rows() {
    let world = World::new("models-clients");
    let roms = world.dir("Roms");
    let path = library().to_str().unwrap();
    let platform = Platform::load(path).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = serde_json::json!(roms.to_str().unwrap());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();

    let none = Config { development: false, cores: Some(Vec::new()), player_cores: Some(Vec::new()) };
    let source = ClientSource::open(path, &none).unwrap();
    let request = source.scan_request().unwrap();
    assert_eq!(request.roots, [roms.to_str().unwrap()]);
    let shelves: Vec<String> = source.runtime.shelves().unwrap().into_iter().map(|s| s.system).collect();
    assert_eq!(request.systems, shelves, "the scan's systems are the shelves'");
    assert!(shelves.iter().any(|s| s == "nes"), "{shelves:?}");

    // A synthetic NES image, an iNES header and 16 KiB of zeros, is the library's one game and the NES its one console.
    let mut image = b"NES\x1a\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
    image.resize(16 + 16384, 0);
    std::fs::write(world.dir("Roms/NES").join("Synthetic.nes"), image).unwrap();
    let rows = refresh(&source).unwrap().rows;
    let seen: Vec<(Option<Kind>, &str, usize)> = rows.iter().map(|r| (r.kind, r.key.as_str(), r.count)).collect();
    assert_eq!(
        seen,
        [
            (Some(Kind::Place), "all", 1),
            (Some(Kind::Place), "favourites", 0),
            (Some(Kind::Place), "recent", 0),
            (Some(Kind::Console), "nes", 1)
        ]
    );
    let nes = source.runtime.systems().unwrap().into_iter().find(|s| s.id == "nes").unwrap();
    assert_eq!((rows[3].name.as_str(), rows[3].hue), (nes.display_name.as_str(), nes.look.hue), "the table's name and hue");
    // The NES's engine through the runtime's Setting(console, "Engine") with nothing stored: the console's default, named
    // from the cores listing, so a stored choice would be read the same way.
    let engine = source.runtime.settings_get(0, emusen_crystal_client::Scope::Console, Some("nes"), "Engine").unwrap().unwrap_or_default();
    assert_eq!(rows[3].engine, if engine.is_empty() { nes.engines.first().cloned().unwrap_or_default() } else { engine });
    assert!(!rows[3].engine_name.is_empty() && rows[3].facts.ends_with("an EmuSen core"), "{}", rows[3].facts);
    let games = platform.file(FILE_GAMES).unwrap();
    assert!(games.starts_with(&world.root) && games.is_file(), "games.db where Galaxia names it: {games:?}");

    let refused = ClientSource::open(world.root.join("libnot.so").to_str().unwrap(), &none).err().expect("no library there");
    assert!(refused.contains("libnot.so"), "{refused}");
}

#[test]
fn with_a_theme_chosen_the_real_library_s_rows_carry_their_es_de_names() {
    let world = World::new("models-clients-esde");
    let roms = world.dir("Roms");
    let path = library().to_str().unwrap();
    let platform = Platform::load(path).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = serde_json::json!(roms.to_str().unwrap());
    settings["LibraryStyle"] = serde_json::json!("Theme");
    settings["BigPictureTheme"] = serde_json::json!(world.dir("Themes/plain").to_str().unwrap());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    let mut image = b"NES\x1a\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
    image.resize(16 + 16384, 0);
    std::fs::write(world.dir("Roms/NES").join("Synthetic.nes"), &image).unwrap();
    std::fs::write(world.dir("Roms/NES/Puzzle").join("Foldered.nes"), &image).unwrap();
    std::fs::write(world.dir("Roms/SNES").join("Synthetic.sfc"), vec![0u8; 0x8000]).unwrap();
    std::fs::write(world.dir("Roms/GB").join("Synthetic.gb"), vec![0u8; 0x8000]).unwrap();

    let none = Config { development: false, cores: Some(Vec::new()), player_cores: Some(Vec::new()) };
    let source = ClientSource::open(path, &none).unwrap();
    let read = refresh(&source).unwrap();
    assert!(read.esde_settings.themed);
    let shelves: serde_json::Value = serde_json::from_str(&read.esde.shelves).unwrap();
    let nes = source.runtime.systems().unwrap().into_iter().find(|s| s.id == "nes").unwrap();
    assert_eq!(shelves[0]["system"].as_str(), Some("nes"), "{shelves}");
    assert_eq!((shelves[0]["name"].as_str(), shelves[0]["full_name"].as_str()), (Some(nes.esde_system.as_str()), Some(nes.esde_full_name.as_str())), "the systems table's names");
    // ES-DE 3.4.1's user guide, "Supported game systems": a theme's ${system.fullName}, never the program's display_name.
    for (system, full) in [("nes", "Nintendo Entertainment System"), ("snes", "Nintendo SNES (Super Nintendo)"), ("gb", "Nintendo Game Boy")] {
        let shelf = shelves.as_array().unwrap().iter().find(|s| s["system"] == system).unwrap_or_else(|| panic!("no {system} shelf: {shelves}"));
        let seen = ThemeSystem::new(shelf["name"].as_str().unwrap(), shelf["full_name"].as_str().unwrap(), shelf["theme"].as_str().unwrap());
        assert_eq!(seen.variables()["system.fullName"], full, "{system}");
    }
    let folder = &shelves[0]["games"][0];
    assert_eq!((folder["name"].as_str(), folder["folder"].as_bool(), folder["folder_path"].as_str()), (Some("Puzzle"), Some(true), Some("Puzzle")), "the scan's folder (emusen_library.h 1.3) makes a folder entry");
    let game = &shelves[0]["games"][1];
    assert!(game["file"].as_str().unwrap().ends_with("Synthetic.nes"), "{game}");
    assert_eq!((game["name"].as_str(), game["play_count"].as_i64(), game["favourite"].as_bool()), (Some("Synthetic"), Some(0), Some(false)));
    eprintln!("the row: {game}");
}

#[test]
fn qt_7_7_h_the_profile_every_console_has_is_named_by_endymion() {
    let _world = World::new("models-default-profile");
    let source = emusen_qt_models::settings_source::ClientSettings::open(library().to_str().unwrap()).unwrap();
    let bindings = source.bindings(&["SNES"]).unwrap();
    let platform = Platform::load(library()).unwrap();
    let none = serde_json::json!({});
    let named = platform.bindings_choose(Some(&none), Some(&none), "SNES", 1, None, Some("no such profile")).unwrap();
    assert_eq!(bindings.default_profile, named["profile"].as_str().unwrap(), "the name bindings_choose gives a profile the console lacks");
    assert_eq!(bindings.profiles("SNES"), [bindings.default_profile.clone()]);
}

#[test]
fn a_refresh_reads_the_collections_and_the_last_games_cheats_and_play_time_is_kept_under_the_limit() {
    use emusen_platform_client::galaxia::consts::MODEL_CHEAT_FILE;
    use emusen_qt_models::library::{refresh, LibrarySource};
    let world = World::new("models-clients-doors");
    let roms = world.dir("Roms");
    let path = library().to_str().unwrap();
    let platform = Platform::load(path).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = serde_json::json!(roms.to_str().unwrap());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    let mut image = b"NES\x1a\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
    image.resize(16 + 16384, 0);
    let game = world.dir("Roms/NES").join("Synthetic.nes");
    std::fs::write(&game, image).unwrap();
    let game = game.to_str().unwrap();
    let none = Config { development: false, cores: Some(Vec::new()), player_cores: Some(Vec::new()) };
    let source = ClientSource::open(path, &none).unwrap();

    let read = refresh(&source).unwrap();
    assert_eq!((read.catalog.collections.len(), read.catalog.last_cheats), (0, 0), "nothing played, no collections");
    let id = source.library.change(&serde_json::json!({ "op": "create_collection", "name": "Couch", "at": "2026-11-13T10:00:00Z" })).unwrap();
    source.library.change(&serde_json::json!({ "op": "add_to_collection", "id": id, "path": game })).unwrap();
    source.library.change(&serde_json::json!({ "op": "started", "path": game, "at": "2026-11-13T10:00:00Z" })).unwrap();
    let console = source.runtime.systems().unwrap().into_iter().find(|s| s.id == "nes").unwrap().console;
    let (name, category) = platform.cheat_game_list(Some(&console), game).unwrap().unwrap();
    let cheat = serde_json::json!({ "Kind": "RamPoke", "Description": "Lives", "Enabled": false, "Writes": [] });
    platform.model_save(MODEL_CHEAT_FILE, Some(&category), &format!("{name}.json"), &serde_json::json!({ "Cheats": [cheat] })).unwrap();
    let read = refresh(&source).unwrap();
    assert_eq!(read.catalog.collections.iter().map(|c| (c.name.as_str(), c.members.clone())).collect::<Vec<_>>(), [("Couch", vec![game.to_owned()])]);
    assert_eq!(read.catalog.last_cheats, 1, "the game last played has one cheat");

    // Play time: none with tracking off, none for a launch past the limit, else kept and added.
    assert_eq!(source.played_for(game, 60.0, 0).unwrap(), None);
    assert_eq!(source.played_for(game, 7_200.0, 1).unwrap(), None);
    assert_eq!(source.played_for(game, 90.0, 8).unwrap(), Some(90.0));
    assert_eq!(source.played_for(game, 30_000.0, 24).unwrap(), Some(30_000.0), "24 is no limit");
    assert_eq!(source.library.record(game).unwrap().unwrap().play_seconds, 30_090.0);
}

#[test]
fn a_games_facts_are_its_scraped_genre_players_and_description_its_time_played_and_its_states() {
    use emusen_platform_client::galaxia::consts::{SAVE_RESUME_STATE, SAVE_STATE};
    use emusen_qt_models::library::{facts_of, refresh, seconds_played, GameFacts, LibrarySource};
    let world = World::new("models-clients-facts");
    let roms = world.dir("Roms");
    let path = library().to_str().unwrap();
    let platform = Platform::load(path).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = serde_json::json!(roms.to_str().unwrap());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    let mut image = b"NES\x1a\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
    image.resize(16 + 16384, 0);
    for name in ["Facts.nes", "Bare.nes"] {
        std::fs::write(world.dir("Roms/NES").join(name), &image).unwrap();
    }
    let none = Config { development: false, cores: Some(Vec::new()), player_cores: Some(Vec::new()) };
    let source = ClientSource::open(path, &none).unwrap();
    let read = refresh(&source).unwrap();
    let game = |name: &str| read.catalog.games.iter().find(|g| g.path.ends_with(name)).unwrap().clone();
    let (facts, bare) = (game("Facts.nes"), game("Bare.nes"));
    assert_eq!(facts_of(&source, &bare, seconds_played(&read.catalog, &bare.path)).unwrap(), GameFacts { path: bare.path.clone(), ..GameFacts::default() }, "a game with none has none");

    // Its facts as edits in games.db, which the scraper's metadata reads first; 3 h 20 min played; two slots and the automatic state.
    let changes = serde_json::json!({ "releasedate": "1994-03-18", "genre": "Action", "players": "1-2", "description": "Made for the test." });
    source.library.change(&serde_json::json!({ "op": "save_edits", "path": facts.path, "changes": changes, "at": "2026-11-16T00:00:00Z" })).unwrap();
    source.started(&facts.path).unwrap();
    assert_eq!(source.played_for(&facts.path, 12_000.0, 24).unwrap(), Some(12_000.0));
    for (kind, slot) in [(SAVE_STATE, 1), (SAVE_STATE, 4), (SAVE_RESUME_STATE, 0)] {
        let file = platform.save_path(kind, &facts.path, None, slot).unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"state").unwrap();
    }
    let read = refresh(&source).unwrap();
    assert_eq!(read.catalog.plays.iter().find(|(p, _)| *p == facts.path).map(|(_, n)| (n.count, n.seconds)), Some((1, 12_000)), "games.db's real seconds read whole");
    let want = GameFacts {
        path: facts.path.clone(),
        year: "1994".into(),
        genre: "Action".into(),
        players: "1 to 2 players".into(),
        description: "Made for the test.".into(),
        time_played: "3 h 20 min".into(),
        states: 3,
    };
    assert_eq!(facts_of(&source, &facts, seconds_played(&read.catalog, &facts.path)).unwrap(), want);
    assert_eq!(source.state_count(&bare).unwrap(), 0);
}

#[test]
fn dropping_a_second_client_source_keeps_the_first_source_s_scraper_open() {
    let world = World::new("models-clients-shared-scraper");
    let path = library().to_str().unwrap();
    let platform = Platform::load(path).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = serde_json::json!(world.dir("Roms").to_str().unwrap());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    let none = Config { development: false, cores: Some(Vec::new()), player_cores: Some(Vec::new()) };

    let first = ClientSource::open(path, &none).unwrap();
    let second = ClientSource::open(path, &none).unwrap();
    drop(second);
    assert!(refresh(&first).is_ok(), "library refresh keeps reading after a tool drops its ClientSource");
    assert!(first.scraper().unwrap().get(&serde_json::json!({ "what": "kinds" })).is_ok());

    first.scrape_open_store(None).unwrap();
    let third = ClientSource::open(path, &none).unwrap();
    assert!(third.scrape_open_store(None).is_ok(), "live third source can claim the open store");
    drop(first);
    let err = third.scrape_start_open(&serde_json::json!({ "games": [], "one": false, "enabled": false, "choices": { "kinds": [] } })).unwrap_err();
    assert_eq!(err, "the scraper queued nothing", "dropping non-owner keeps third's open store active");
    assert!(third.scrape_end().is_ok());
    drop(third);
    assert!(platform.scrape_service().unwrap().get(&serde_json::json!({ "what": "kinds" })).is_err(), "last drop closes the scraper");
}

#[test]
fn lookup_found_matches_exact_sibling_chd_and_relocated_folders_without_guessing_ambiguities() {
    use emusen_qt_models::clients::{lookup_found, resolve_game_metadata, FoundIndex};

    let found = serde_json::json!({
        "/roms/psx/Ape Escape (USA).cue": {
            "name": "Ape Escape",
            "genre": "Platformer",
            "players": "1",
            "release_date": "1999-05-31",
            "description": "Catch escaped apes across time."
        },
        "/roms/psx/Exact Match (USA).cue": {
            "genre": "Old Cue"
        },
        "/roms/psx/Exact Match (USA).chd": {
            "genre": "Exact Chd"
        },
        "/srv/Mistress/home/Roms/saturn/Nights into Dreams (USA).cue": {
            "genre": "Action",
            "players": "1",
            "release_date": "1996-07-05",
            "description": "Soar through Nightopia."
        },
        "/mnt/a/psx/Ambiguous (USA).cue": { "genre": "Copy A" },
        "/mnt/b/psx/Ambiguous (USA).cue": { "genre": "Copy B" }
    });
    let index = FoundIndex::new(&found);

    // Exact match takes priority over sibling extension in the same directory.
    let exact = lookup_found(&index, "/roms/psx/Exact Match (USA).chd").expect("exact match");
    assert_eq!(exact["genre"], "Exact Chd");

    // Sibling .cue record resolves for a .chd in the same folder and feeds resolve_game_metadata.
    let chd = "/roms/psx/Ape Escape (USA).chd";
    let sibling = lookup_found(&index, chd).expect("sibling .cue match for .chd");
    let meta = resolve_game_metadata(chd, Some(sibling), None, false);
    assert_eq!(meta.get("genre").map(String::as_str), Some("Platformer"));
    assert_eq!(meta.get("players").map(String::as_str), Some("1"));
    assert_eq!(meta.get("releasedate").map(String::as_str), Some("1999-05-31"));
    assert_eq!(meta.get("description").map(String::as_str), Some("Catch escaped apes across time."));

    // Relocated root matches unambiguously by (folder_name, stem).
    let relocated = lookup_found(&index, "/home/red/Apps/EmuSen/home/Roms/saturn/Nights into Dreams (USA).chd").expect("relocated folder match");
    assert_eq!(relocated["genre"], "Action");

    // Ambiguous (folder_name, stem) or mismatched stems do not guess.
    assert!(lookup_found(&index, "/mnt/c/psx/Ambiguous (USA).chd").is_none());
    assert!(lookup_found(&index, "/roms/psx/Other Game (USA).chd").is_none());
}

#[test]
fn cold_boot_client_source_loads_scraped_metadata_without_opening_store() {
    use emusen_client_fixture::scraper::RecordedScraper;
    use emusen_platform_client::galaxia::consts::DIR_MEDIA;
    use emusen_qt_models::library::{facts_of, games_of, GameFacts, LibrarySource};

    let world = World::new("models-clients-cold-metadata");
    let roms = world.dir("Roms");
    let rom = world.dir("Roms/SNES").join("ColdBoot.sfc");
    std::fs::write(&rom, vec![0x42u8; 512 * 1024]).unwrap();
    let rom_path = rom.to_str().unwrap().to_owned();

    let path = library().to_str().unwrap();
    let platform = Platform::load(path).unwrap();
    let mut settings = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = serde_json::json!(roms.to_str().unwrap());
    settings["OpenEmuFallback"] = serde_json::json!(false);
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    RecordedScraper::developer(&world.root.join("Config"));
    let none = Config { development: false, cores: Some(Vec::new()), player_cores: Some(Vec::new()) };

    // Seed `<DIR_MEDIA>/media.db` with a recorded scrape run, then drop the handle and server completely.
    {
        let server = RecordedScraper::start();
        let seed = ClientSource::open(path, &none).unwrap();
        let games = seed.games().unwrap();
        assert_eq!(games.len(), 1);
        let test: serde_json::Value = serde_json::from_str(&server.test).unwrap();
        assert_eq!(emusen_qt_models::scrape_run::start(&seed, &games, true, Some(&test)).unwrap(), 1);
        let mut last_state = String::new();
        emusen_qt_models::scrape_run::follow(&seed, |p| {
            if let Some(s) = p["state"].as_str() {
                last_state = s.to_owned();
            }
        })
        .unwrap();
        assert_eq!(last_state, "done");
    }

    assert!(platform.directory(DIR_MEDIA).unwrap().unwrap().join("media.db").is_file(), "media.db must exist on disk");
    assert!(platform.scrape_service().unwrap().get(&serde_json::json!({ "what": "kinds" })).is_err(), "previous scraper handle must be closed");

    // Cold-boot ClientSource opens with `sources_alone: true` and never calls `scrape_open_store`.
    let cold = ClientSource::open(path, &none).unwrap();
    let read = refresh(&cold).unwrap();
    let meta = read.catalog.metadata.iter().find(|(p, _)| p == &rom_path).map(|(_, m)| m).expect("catalog.metadata contains the scraped game");
    assert_eq!(meta.get("releasedate").map(String::as_str), Some("1991-08-23"));
    assert_eq!(meta.get("genre").map(String::as_str), Some("Racing"));
    assert_eq!(meta.get("players").map(String::as_str), Some("1-2"));
    assert_eq!(meta.get("description").map(String::as_str), Some("A game."));

    let rows = games_of("all", &read.systems, &read.catalog);
    let row = rows.iter().find(|r| r.path == rom_path).expect("GameRow present on cold boot");
    assert_eq!(row.year, "1991");
    assert_eq!(row.genre, "Racing");
    assert_eq!(row.players, "1-2");

    let game = read.catalog.games.iter().find(|g| g.path == rom_path).unwrap();
    let facts = facts_of(&cold, game, 0).unwrap();
    assert_eq!(
        facts,
        GameFacts {
            path: rom_path,
            year: "1991".into(),
            genre: "Racing".into(),
            players: "1 to 2 players".into(),
            description: "A game.".into(),
            time_played: String::new(),
            states: 0,
        }
    );
}
