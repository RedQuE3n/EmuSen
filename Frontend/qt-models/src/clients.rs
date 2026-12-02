//! The library view's source over the two client crates: the systems and the shelves from the frontend API, the games
//! from a scan of the library handle, whose roots are the player's ROM folder (AppSettings) and whose systems are the
//! shelves' (emusen_library.h), the records from games.db, where Galaxia names it, and each game's cover and hero art from the media
//! store through the scraper's sources-alone handle (emusen.scrape `media`, EmuSen_Backend.md §40.5).

use crate::esde_shelves::{MediaIndex, Metadata, Plays};
use crate::gamelists::Collection;
use crate::library::{
    favourites_from_records, hidden_from_edits, names_from_edits, played_from_records, plays_from_records, without_port_mark, Engine, LatestState, LibrarySource,
};
use emusen_crystal_client::shapes::{CoreRow, SystemRow};
use emusen_crystal_client::{Runtime, Scope};
use emusen_platform_client::galaxia::consts::{DIR_ARTWORK, DIR_COMPRESSED, DIR_MEDIA, DIR_PACKAGES, DIR_THEMES, FILE_GAMES, FILE_SETTINGS, MODEL_APP_SETTINGS};
use emusen_platform_client::library::{GameFile, Library, ScanRequest};
use emusen_platform_client::scrape::{ScrapeService, ScraperConfig};
use emusen_platform_client::{Lent, Platform};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Process-wide live `ClientSource` scraper owners and the active handle serial they share.
struct ScraperRegistry {
    live: usize,
    next_id: u64,
    latest_serial: u64,
    store_owner: Option<u64>,
}

static SCRAPER_REGISTRY: Mutex<ScraperRegistry> = Mutex::new(ScraperRegistry { live: 0, next_id: 0, latest_serial: 0, store_owner: None });

/// The back end as the library view reads it.
pub struct ClientSource {
    pub runtime: Runtime,
    pub platform: Arc<Platform>,
    pub library: Library,
    /// The SQLite lent to the library and the scraper, kept while they are open.
    _sqlite: Lent,
    /// The scraper for the covers, opened for its sources alone except while a scrape runs; none where it could not open.
    scraper: Option<Scraper>,
    /// The last media index and the scraper's stamps it was walked at, so an unchanged tree is not walked again.
    walked: Mutex<Option<(String, MediaIndex)>>,
}

/// The process's one scraper as a source holds it: its owner id, table, and sources-alone config.
struct Scraper {
    id: u64,
    service: ScrapeService,
    config: ScraperConfig,
}

impl Drop for ClientSource {
    fn drop(&mut self) {
        let Some(scraper) = &self.scraper else { return };
        let mut reg = SCRAPER_REGISTRY.lock().unwrap_or_else(|p| p.into_inner());
        reg.live = reg.live.saturating_sub(1);
        if reg.live == 0 {
            reg.store_owner = None;
            let serial = std::mem::take(&mut reg.latest_serial);
            if serial != 0 {
                let _ = self.platform.scraper_close(serial);
            }
        } else if reg.store_owner == Some(scraper.id) {
            let running = scraper.service.progress(0).ok().is_some_and(|v| v["state"] == "running");
            if !running {
                if let Ok(serial) = self.platform.scraper_open(&scraper.config, Some(&self._sqlite)) {
                    reg.latest_serial = serial;
                    reg.store_owner = None;
                }
            }
        }
    }
}

fn words(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl ClientSource {
    /// The sources-alone scraper, for a game's metadata and media; none where it could not open.
    pub fn scraper(&self) -> Option<&ScrapeService> {
        self.scraper.as_ref().map(|s| &s.service)
    }

    /// A run started on `request` (emusen_scrape_service.h `start`): the scraper opened again with its store, the player's
    /// ScreenScraper developer file read, and `test` as its test seam where one is given; how many games it queued
    /// (EmuSen_Backend.md §30.3).
    /// Opens the scraper store with developer credentials and optional test seam, keeping picks across search and start.
    pub fn scrape_open_store(&self, test: Option<&Value>) -> Result<(), String> {
        let scraper = self.scraper.as_ref().ok_or(NO_SCRAPER)?;
        let mut config = scraper.config.clone();
        config.settings["sources_alone"] = json!(false);
        config.settings["developer_files"] = json!(true);
        if let Some(test) = test {
            config.settings["test"] = test.clone();
        }
        self.reopen(scraper, &config, true)
    }

    /// Starts a run on the already-open scraper store so prior `search` picks stay intact.
    pub fn scrape_start_open(&self, request: &Value) -> Result<i64, String> {
        let scraper = self.scraper.as_ref().ok_or(NO_SCRAPER)?;
        match scraper.service.start(request) {
            Ok(0) => Err("the scraper queued nothing".into()),
            Ok(n) => Ok(n),
            Err(why) => Err(why.to_string()),
        }
    }

    /// Searches ScreenScraper by name on an open store, returning the raw `search` response JSON.
    pub fn scrape_search(&self, path: &str, esde_system: &str, text: &str, enabled: bool, test: Option<&Value>) -> Result<Value, String> {
        self.scrape_open_store(test)?;
        let scraper = self.scraper.as_ref().ok_or(NO_SCRAPER)?;
        scraper.service.change(&json!({ "op": "search", "path": path, "system": esde_system, "text": text, "enabled": enabled })).map_err(words)
    }

    /// Forgets one game's scraped record and store media files, restoring sources-alone mode afterwards.
    pub fn scrape_forget(&self, path: &str, esde_system: &str) -> Result<(), String> {
        self.scrape_open_store(None)?;
        let scraper = self.scraper.as_ref().ok_or(NO_SCRAPER)?;
        let res = scraper.service.change(&json!({ "op": "forget", "path": path, "system": esde_system })).map(drop).map_err(words);
        let end = self.scrape_end();
        res.and(end)
    }

    pub fn scrape_start(&self, request: &Value, test: Option<&Value>) -> Result<i64, String> {
        self.scrape_open_store(test)?;
        self.scrape_start_open(request)
    }

    /// Opens the scraper again on `config`, keeping the shared registry serial current.
    fn reopen(&self, scraper: &Scraper, config: &ScraperConfig, store_open: bool) -> Result<(), String> {
        let mut reg = SCRAPER_REGISTRY.lock().unwrap_or_else(|p| p.into_inner());
        let serial = self.platform.scraper_open(config, Some(&self._sqlite)).map_err(words)?;
        reg.latest_serial = serial;
        reg.store_owner = store_open.then_some(scraper.id);
        Ok(())
    }

    /// Waits at most `ms` for the run's serial to pass `serial`; the serial then.
    pub fn scrape_wait(&self, serial: u64, ms: u32) -> Result<u64, String> {
        self.scraper().ok_or(NO_SCRAPER)?.wait(serial, ms).map_err(words)
    }

    /// The run as it stands, every result of it.
    pub fn scrape_progress(&self) -> Result<Value, String> {
        self.scraper().ok_or(NO_SCRAPER)?.progress(0).map_err(words)
    }

    /// The run paused, or resumed; true when that changed it.
    pub fn scrape_pause(&self, paused: bool) -> Result<bool, String> {
        self.scraper().ok_or(NO_SCRAPER)?.pause(paused).map_err(words)
    }

    /// The run stopped; what was fetched is kept.
    pub fn scrape_cancel(&self) -> Result<bool, String> {
        self.scraper().ok_or(NO_SCRAPER)?.cancel().map_err(words)
    }

    /// The run over: the scraper opened again for its sources alone, its store let go for the Scraper tool and DianaSh.
    pub fn scrape_end(&self) -> Result<(), String> {
        let scraper = self.scraper.as_ref().ok_or(NO_SCRAPER)?;
        self.reopen(scraper, &scraper.config, false)
    }

    /// The scan's request: the player's ROM folder, the shelves' systems, and the packages and compressed folders.
    pub fn scan_request(&self) -> Result<ScanRequest, String> {
        let settings = app_settings(&self.platform)?;
        let roots =
            settings.get("RomDirectory").and_then(Value::as_str).filter(|r| !r.is_empty()).map(|r| vec![r.to_owned()]).unwrap_or_default();
        let mut systems: Vec<String> = self.runtime.shelves().map_err(words)?.into_iter().map(|s| s.system).collect();
        systems.dedup();
        let folder = |which| self.platform.directory(which).map(|d| d.map(|d| d.to_string_lossy().into_owned()));
        Ok(ScanRequest {
            roots,
            systems,
            packages: folder(DIR_PACKAGES).map_err(words)?,
            compressed: folder(DIR_COMPRESSED).map_err(words)?,
        })
    }
}

/// The player's settings as Galaxia's model reads them, the file Mistress reads; null where there is none yet.
pub fn app_settings(platform: &Platform) -> Result<Value, String> {
    // The settings file sits in the config directory itself, so its name is all the model's load asks.
    let file = platform.file(FILE_SETTINGS).map_err(words)?;
    let name = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| format!("{} names no settings file", file.display()))?;
    Ok(platform.model_load(MODEL_APP_SETTINGS, None, name).map_err(words)?.unwrap_or(Value::Null))
}

/// The player's settings with one key changed, saved through Galaxia's model, which writes every other key as it read it.
pub fn store_app_setting(platform: &Platform, key: &str, value: Value) -> Result<(), String> {
    change_app_settings(platform, |settings| settings[key] = value).map(|_| ())
}

/// The player's settings changed by `change` and saved in one write, as `store_app_setting` saves one key; gives what was saved.
pub fn change_app_settings(platform: &Platform, change: impl FnOnce(&mut Value)) -> Result<Value, String> {
    let file = platform.file(FILE_SETTINGS).map_err(words)?;
    let name = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| format!("{} names no settings file", file.display()))?;
    let mut settings = match app_settings(platform)? {
        Value::Null => platform.model_new(MODEL_APP_SETTINGS).map_err(words)?,
        read => read,
    };
    change(&mut settings);
    platform.model_save(MODEL_APP_SETTINGS, None, name, &settings).map_err(words)?;
    Ok(settings)
}

impl LibrarySource for ClientSource {
    fn systems(&self) -> Result<Vec<SystemRow>, String> {
        self.runtime.systems().map_err(words)
    }

    fn games(&self) -> Result<Vec<GameFile>, String> {
        self.library.scan(&self.scan_request()?).map_err(words)?;
        Ok(self.library.games(None).map_err(words)?.games)
    }

    fn records_table(&self) -> Result<Option<Value>, String> {
        self.library.get(&json!({ "what": "records" })).map(Some).map_err(words)
    }

    fn edits_table(&self) -> Result<Option<Value>, String> {
        self.library.get(&json!({ "what": "all_edits" })).map(Some).map_err(words)
    }

    fn favourites(&self, games: &[GameFile]) -> Result<Vec<String>, String> {
        Ok(favourites_from_records(&self.library.get(&json!({ "what": "records" })).map_err(words)?, games))
    }

    fn hidden(&self, games: &[GameFile]) -> Result<Vec<String>, String> {
        Ok(hidden_from_edits(&self.library.get(&json!({ "what": "all_edits" })).map_err(words)?, games))
    }

    fn names(&self, games: &[GameFile]) -> Result<Vec<(String, String)>, String> {
        Ok(names_from_edits(&self.library.get(&json!({ "what": "all_edits" })).map_err(words)?, games))
    }

    fn recent(&self, games: &[GameFile]) -> Result<Vec<String>, String> {
        let paths: Vec<String> = games.iter().map(|g| g.path.clone()).collect();
        self.library.recent(u32::MAX, &paths).map_err(words)
    }

    fn media(&self, systems: &[SystemRow], games: &[GameFile], types: &[&str]) -> Result<Vec<(String, String)>, String> {
        let Some(scraper) = self.scraper() else { return Ok(Vec::new()) };
        let mut present_by_sys: std::collections::HashMap<&str, std::collections::HashSet<String>> = std::collections::HashMap::new();
        for sys in systems {
            let sys_games: Vec<Value> = games
                .iter()
                .filter(|g| g.system.as_deref() == Some(sys.id.as_str()))
                .map(|g| json!({ "path": g.path }))
                .collect();
            if sys_games.is_empty() {
                continue;
            }
            let found = scraper.get(&json!({ "what": "present", "system": sys.esde_system, "games": sys_games })).map_err(words)?;
            let set = found.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect();
            present_by_sys.insert(sys.id.as_str(), set);
        }
        let mut out = Vec::new();
        for g in games {
            let Some(system) = systems.iter().find(|s| Some(&s.id) == g.system.as_ref()) else { continue };
            let Some(present) = present_by_sys.get(system.id.as_str()) else { continue };
            for kind in types {
                if !present.contains(*kind) {
                    continue;
                }
                let found = scraper.get(&json!({ "what": "media", "path": g.path, "system": system.esde_system, "type": kind })).map_err(words)?;
                if let Some(path) = found.get("path").and_then(Value::as_str) {
                    out.push((g.path.clone(), path.to_owned()));
                    break;
                }
            }
        }
        Ok(out)
    }

    fn played(&self, games: &[GameFile]) -> Result<Vec<(String, i64)>, String> {
        Ok(played_from_records(&self.library.get(&json!({ "what": "records" })).map_err(words)?, games))
    }

    fn started(&self, path: &str) -> Result<(), String> {
        let at = crate::words::utc(crate::words::now());
        self.library.change(&json!({ "op": "started", "path": path, "at": at })).map(|_| ()).map_err(words)
    }

    fn toggle_favourite(&self, path: &str) -> Result<(), String> {
        self.library.change(&json!({ "op": "toggle_favourite", "path": path })).map(|_| ()).map_err(words)
    }

    fn shelves(&self) -> Result<Vec<String>, String> {
        Ok(self.runtime.shelves().map_err(words)?.into_iter().map(|s| s.system).collect())
    }

    fn settings(&self) -> Result<Value, String> {
        app_settings(&self.platform)
    }

    fn metadata(&self, games: &[GameFile]) -> Result<Vec<(String, Metadata)>, String> {
        let Some(scraper) = self.scraper() else { return Ok(Vec::new()) };
        let names = app_settings(&self.platform)?.get("ScrapeGameNames").and_then(Value::as_bool).unwrap_or(false);
        let found = scraper.get(&json!({ "what": "found" })).map_err(words)?;
        let index = FoundIndex::new(&found);
        let edits = self.library.get(&json!({ "what": "all_edits" })).map_err(words)?;
        Ok(games.iter().map(|g| (g.path.clone(), resolve_game_metadata(&g.path, lookup_found(&index, &g.path), edits.get(&g.path), names))).collect())
    }

    fn firmware(&self, system: &str) -> Result<Vec<emusen_crystal_client::shapes::FirmwareFile>, String> {
        self.runtime.firmware_status(system).map(|s| s.map(|s| s.firmware).unwrap_or_default()).map_err(words)
    }

    fn plays(&self, games: &[GameFile]) -> Result<Vec<(String, Plays)>, String> {
        Ok(plays_from_records(&self.library.get(&json!({ "what": "records" })).map_err(words)?, games))
    }

    fn screens(&self) -> Result<Vec<(String, String)>, String> {
        let catalogue = emusen_platform_client::serenity::catalogue(&self.platform).map_err(words)?;
        let text = |s: &Value, key: &str| s[key].as_str().unwrap_or_default().to_owned();
        Ok(catalogue["screens"].as_array().into_iter().flatten().map(|s| (text(s, "console"), text(s, "kind"))).collect())
    }

    fn collections(&self) -> Result<Vec<Collection>, String> {
        let all = self.library.get(&json!({ "what": "collections" })).map_err(words)?;
        let mut out = Vec::new();
        for c in all.as_array().into_iter().flatten() {
            let Some(id) = c.get("id").and_then(Value::as_i64) else { continue };
            let members = self.library.get(&json!({ "what": "members", "id": id })).map_err(words)?;
            let members = members.as_array().map(|m| m.iter().filter_map(|p| p.as_str().map(str::to_owned)).collect()).unwrap_or_default();
            let pinned = c.get("pinned").and_then(Value::as_bool).unwrap_or(false);
            out.push(Collection { id, name: c.get("name").and_then(Value::as_str).unwrap_or("").to_owned(), members, pinned });
        }
        Ok(out)
    }

    fn cheats(&self, console: &str, path: &str) -> Result<usize, String> {
        Ok(crate::cheats::List::of(&self.platform, console, path)?.map_or(0, |l| l.entries().len()))
    }

    fn played_for(&self, path: &str, seconds: f64, max_hours: i32) -> Result<Option<f64>, String> {
        let kept = self.library.change(&json!({ "op": "played", "path": path, "seconds": seconds, "max_hours": max_hours })).map_err(words)?;
        Ok(kept.as_f64())
    }

    fn state_count(&self, game: &GameFile) -> Result<usize, String> {
        Ok(self.states(game, &app_settings(&self.platform)?)?.len())
    }

    fn state_counts(&self, games: &[GameFile]) -> Result<Vec<(String, usize)>, String> {
        let settings = app_settings(&self.platform)?;
        let mut out = Vec::new();
        for g in games {
            let n = self.states(g, &settings)?.len();
            if n > 0 {
                out.push((g.path.clone(), n));
            }
        }
        Ok(out)
    }

    fn state_summaries(&self, games: &[GameFile]) -> Result<Vec<(String, LatestState)>, String> {
        let settings = app_settings(&self.platform)?;
        let mut out = Vec::new();
        for g in games {
            let list = self.states(g, &settings)?;
            if let Some(newest) = list.first() {
                out.push((
                    g.path.clone(),
                    LatestState {
                        count: list.len(),
                        picture: newest.picture.clone(),
                        when: newest.when,
                        auto: matches!(newest.slot, crate::game_page::Slot::Auto),
                    },
                ));
            }
        }
        Ok(out)
    }

    fn core_counts(&self) -> Result<(usize, usize), String> {
        let cores = self.runtime.cores().map_err(words)?;
        let mut native = std::collections::HashSet::new();
        let mut libretro = std::collections::HashSet::new();
        for c in &cores {
            let key = c.engine.as_deref().or(c.name.as_deref()).or(c.library.as_deref()).unwrap_or_default();
            if key.is_empty() {
                continue;
            }
            if c.libretro.is_some() {
                libretro.insert(key.to_ascii_lowercase());
            } else {
                native.insert(key.to_ascii_lowercase());
            }
        }
        Ok((native.len(), libretro.len()))
    }

    fn states(&self, game: &GameFile) -> Result<Vec<crate::game_page::State>, String> {
        self.states(game, &app_settings(&self.platform)?)
    }

    fn folder_links(&self) -> Result<Vec<(String, String)>, String> {
        let edits = self.library.get(&json!({ "what": "all_edits" })).map_err(words)?;
        let link = |(folder, e): (&String, &Value)| {
            let link = e.get("folderlink")?.as_str().filter(|l| !l.is_empty())?;
            Some((folder.clone(), lexical(&std::path::Path::new(folder).join(link))))
        };
        Ok(edits.as_object().map(|by| by.iter().filter_map(link).collect()).unwrap_or_default())
    }

    fn media_index(&self, systems: &[String]) -> Result<MediaIndex, String> {
        let Some(scraper) = self.scraper() else { return Ok(MediaIndex::default()) };
        let settings = app_settings(&self.platform)?;
        let store = self.platform.directory(DIR_MEDIA).map_err(words)?;
        let esde = settings.get("EsdeMediaDirectory").and_then(Value::as_str).filter(|d| !d.trim().is_empty()).map(std::path::PathBuf::from);
        let roots: Vec<std::path::PathBuf> = store.into_iter().chain(esde).collect();
        let mut stamps = roots.iter().map(|r| r.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n");
        for system in systems {
            let stamp = scraper.get(&json!({ "what": "stamp", "system": system })).map_err(words)?;
            stamps.push_str(&format!("\n{system}={stamp}"));
        }
        let mut walked = self.walked.lock().map_err(words)?;
        if let Some((_, index)) = walked.as_ref().filter(|(at, _)| *at == stamps) {
            return Ok(index.clone());
        }
        let kinds = scraper.get(&json!({ "what": "kinds" })).map_err(words)?;
        let kinds: Vec<(&str, &str)> = kinds
            .as_array()
            .map(|all| all.iter().filter_map(|k| Some((k.get("type")?.as_str()?, k.get("folder")?.as_str()?))).collect())
            .unwrap_or_default();
        let mut index = MediaIndex::default();
        for root in &roots {
            for system in systems {
                for (kind, folder) in &kinds {
                    index.walk(root, system, kind, folder);
                }
            }
        }
        *walked = Some((stamps, index.clone()));
        Ok(index)
    }

    fn console_art(&self, systems: &[SystemRow]) -> Result<Vec<(String, String)>, String> {
        let settings = app_settings(&self.platform).unwrap_or(Value::Null);
        let mut dirs: Vec<std::path::PathBuf> = Vec::new();
        let mut push_dir = |path: std::path::PathBuf| {
            if !dirs.contains(&path) {
                dirs.push(path);
            }
        };
        if let Some(dir) = settings.get("ArtworkDirectory").and_then(Value::as_str).filter(|d| !d.trim().is_empty()) {
            push_dir(std::path::PathBuf::from(dir).join("consoles"));
        }
        for key in [DIR_ARTWORK, DIR_MEDIA] {
            if let Some(dir) = self.platform.directory(key).map_err(words)? {
                push_dir(dir.join("consoles"));
            }
        }
        if let Some(dir) = self.platform.directory(DIR_THEMES).map_err(words)? {
            push_dir(dir.join("eclipse-console-art"));
        }
        Ok(resolve_console_art(systems, &dirs))
    }

    fn engines(&self, systems: &[SystemRow]) -> Result<Vec<(String, Engine)>, String> {
        let cores = self.runtime.cores().map_err(words)?;
        let mut out = Vec::new();
        for s in systems {
            // The runtime's Setting(console, "Engine"): the stored choice, else the engine row's default.
            let chosen = self.runtime.settings_get(0, Scope::Console, Some(crate::consoles::settings_console(s)), crate::consoles::ENGINE_KEY).map_err(words)?;
            let Some(id) = chosen.filter(|c| !c.is_empty()).or_else(|| s.engines.first().cloned()) else { continue };
            out.push((s.id.clone(), engine_shown(&id, &cores)));
        }
        Ok(out)
    }
}

/// Resolves curated console slice art across priority-ordered directories, checking png, jpg, and webp.
pub fn resolve_console_art(systems: &[SystemRow], dirs: &[std::path::PathBuf]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for s in systems {
        if s.id.is_empty() || s.id.contains('/') || s.id.contains('\\') || s.id == "." || s.id == ".." {
            continue;
        }
        'found: for dir in dirs {
            for ext in ["png", "jpg", "webp"] {
                let candidate = dir.join(format!("{}.{ext}", s.id));
                if candidate.is_file() {
                    out.push((s.id.clone(), candidate.to_string_lossy().into_owned()));
                    break 'found;
                }
            }
        }
    }
    if !out.iter().any(|(id, _)| id == crate::library::ALL) {
        'found_all: for dir in dirs {
            for ext in ["png", "jpg", "webp"] {
                let candidate = dir.join(format!("{}.{ext}", crate::library::ALL));
                if candidate.is_file() {
                    out.push((crate::library::ALL.to_owned(), candidate.to_string_lossy().into_owned()));
                    break 'found_all;
                }
            }
        }
    }
    out
}

fn format_rating(rating: f32) -> String {
    let v = rating.clamp(0.0, 1.0) as f64;
    let seven: f64 = format!("{v:.6e}").parse().unwrap_or(v);
    let text = format!("{seven:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// O(N) lookup index over scraped metadata records for exact, sibling-extension, and relocated-folder fallback.
pub struct FoundIndex<'a> {
    exact: Option<&'a serde_json::Map<String, Value>>,
    by_parent_stem: HashMap<(String, String), Option<&'a Value>>,
    by_folder_stem: HashMap<(String, String), Option<&'a Value>>,
}

fn path_lookup_keys(rom_path: &str) -> Option<(String, String, String)> {
    let norm = rom_path.replace('\\', "/");
    let (parent_raw, file_name) = match norm.rsplit_once('/') {
        Some((p, f)) => (p, f),
        None => ("", norm.as_str()),
    };
    let stem = std::path::Path::new(file_name).file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty())?;
    let mut parent_norm = String::with_capacity(parent_raw.len());
    let mut prev_slash = false;
    for ch in parent_raw.chars() {
        if ch == '/' {
            if !prev_slash {
                parent_norm.push('/');
            }
            prev_slash = true;
        } else {
            parent_norm.push(ch);
            prev_slash = false;
        }
    }
    let parent = if parent_norm.len() > 1 { parent_norm.trim_end_matches('/') } else { parent_norm.as_str() };
    let folder = parent.rsplit('/').next().unwrap_or("");
    Some((parent.to_lowercase(), folder.to_lowercase(), stem.to_lowercase()))
}

fn insert_unique<'a>(map: &mut HashMap<(String, String), Option<&'a Value>>, key: (String, String), val: &'a Value) {
    map.entry(key).and_modify(|slot| *slot = None).or_insert(Some(val));
}

impl<'a> FoundIndex<'a> {
    pub fn new(found: &'a Value) -> Self {
        let exact = found.as_object();
        let mut by_parent_stem = HashMap::new();
        let mut by_folder_stem = HashMap::new();
        if let Some(map) = exact {
            for (path, record) in map {
                if let Some((parent, folder, stem)) = path_lookup_keys(path) {
                    if !parent.is_empty() {
                        insert_unique(&mut by_parent_stem, (parent, stem.clone()), record);
                    }
                    if !folder.is_empty() {
                        insert_unique(&mut by_folder_stem, (folder, stem), record);
                    }
                }
            }
        }
        Self { exact, by_parent_stem, by_folder_stem }
    }
}

/// Resolves a ROM's scraped record by exact path, then unambiguous `(parent, stem)`, then unambiguous `(folder, stem)`.
pub fn lookup_found<'a>(index: &FoundIndex<'a>, rom_path: &str) -> Option<&'a Value> {
    if let Some(exact) = index.exact.and_then(|map| map.get(rom_path)) {
        return Some(exact);
    }
    let (parent, folder, stem) = path_lookup_keys(rom_path)?;
    if !parent.is_empty() {
        if let Some(found) = index.by_parent_stem.get(&(parent, stem.clone())).and_then(|v| *v) {
            return Some(found);
        }
    }
    if !folder.is_empty() {
        if let Some(found) = index.by_folder_stem.get(&(folder, stem)).and_then(|v| *v) {
            return Some(found);
        }
    }
    None
}

pub fn resolve_game_metadata(rom: &str, found: Option<&Value>, edits: Option<&Value>, scraped_names: bool) -> Metadata {
    const FLAGS: [&str; 7] = ["completed", "kidgame", "hidden", "broken", "nogamecount", "nomultiscrape", "hidemetadata"];
    let mut out = Metadata::new();
    let put = |out: &mut Metadata, key: &str, value: Option<String>| {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            out.insert(key.to_owned(), v);
        }
    };
    let edited = |k: &str| edits.and_then(|e| e.get(k)).and_then(Value::as_str).map(str::to_owned);
    let scraped = |k: &str| found.and_then(|f| f.get(k)).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned);
    let name = edited("name")
        .or_else(|| if scraped_names { scraped("name") } else { None })
        .unwrap_or_else(|| std::path::Path::new(rom).file_stem().unwrap_or_default().to_string_lossy().into_owned());
    put(&mut out, "name", Some(name));
    for key in ["description", "developer", "publisher", "genre", "players"] {
        put(&mut out, key, edited(key).or_else(|| scraped(key)));
    }
    let rating = edited("rating").or_else(|| found.and_then(|f| f.get("rating")).and_then(Value::as_f64).map(|r| format_rating(r as f32)));
    put(&mut out, "rating", rating);
    put(&mut out, "releasedate", edited("releasedate").or_else(|| scraped("release_date")));
    for key in ["sortname", "collectionsortname", "controller", "altemulator"] {
        put(&mut out, key, edited(key));
    }
    for key in FLAGS {
        put(&mut out, key, edited(key).or_else(|| Some("0".to_owned())));
    }
    out
}

/// An engine by the name a choice stores, shown by its libretro corename or by its original name (`without_port_mark`).
pub fn engine_shown(id: &str, cores: &[CoreRow]) -> Engine {
    let row = cores.iter().find(|c| c.engine.as_deref() == Some(id));
    let libretro = row.and_then(|r| r.libretro.as_ref());
    let name = match (row, libretro) {
        (_, Some(l)) => l.corename.clone().or_else(|| row.and_then(|r| r.name.clone())).unwrap_or_else(|| id.to_owned()),
        (Some(r), None) => without_port_mark(r.name.as_deref().unwrap_or(id)).to_owned(),
        (None, None) => without_port_mark(id).to_owned(),
    };
    Engine { id: id.to_owned(), name, libretro: libretro.is_some() }
}

impl ClientSource {
    /// The clients opened on the platform library at `platform_library`, a runtime made with `config`, and games.db where
    /// Galaxia names it, on the system's SQLite, as the Qt front end lends it (EmuSen_Qt.md §1.1.2).
    pub fn open(platform_library: &str, config: &emusen_crystal_client::Config) -> Result<ClientSource, String> {
        let platform = Platform::load(platform_library).map_err(words)?;
        let api = emusen_crystal_client::Api::load(platform_library).map_err(words)?;
        let sqlite = lent_sqlite()?;
        let runtime = runtime_on(&api, config, Some(&sqlite))?;
        let games_db = platform.file(FILE_GAMES).map_err(words)?;
        let library = Library::open(&platform, &games_db, &sqlite).map_err(words)?;
        let scraper = open_scraper(&platform, &runtime, &games_db.to_string_lossy(), &sqlite);
        Ok(ClientSource { runtime, platform, library, _sqlite: sqlite, scraper, walked: Mutex::new(None) })
    }
}

/// What a call that needs the scraper says where it could not be opened.
pub const NO_SCRAPER: &str = "the scraper could not be opened";

/// The scraper as a handle for finding pictures alone, with the player's folders as Mistress gives them; none where the
/// platform library could not open one, so the screens show generated cards.
fn open_scraper(platform: &Arc<Platform>, runtime: &Runtime, games_db: &str, sqlite: &Lent) -> Option<Scraper> {
    let settings = app_settings(platform).ok()?;
    let text = |key: &str| settings.get(key).and_then(Value::as_str).filter(|v| !v.is_empty());
    let cores: Vec<Vec<String>> = runtime.cores().ok()?.into_iter().map(|c| c.systems).filter(|s| !s.is_empty()).collect();
    let config = ScraperConfig {
        root: platform.directory(DIR_MEDIA).ok()??.to_string_lossy().into_owned(),
        games_db: Some(games_db.to_owned()),
        settings: json!({
            "roms": text("RomDirectory"), "art": text("ArtworkDirectory"), "esde_media": text("EsdeMediaDirectory"),
            "openemu": settings.get("OpenEmuFallback").and_then(Value::as_bool).unwrap_or(true),
            "developer_files": false, "cores": cores, "sources_alone": true,
        }),
        ..ScraperConfig::default()
    };
    let service = platform.scrape_service().ok()?;
    let mut reg = SCRAPER_REGISTRY.lock().unwrap_or_else(|p| p.into_inner());
    let id = reg.next_id + 1;
    let active_store_or_run = reg.live > 0 && (reg.store_owner.is_some() || service.progress(0).ok().is_some_and(|v| v["state"] == "running"));
    if reg.live == 0 || !active_store_or_run {
        let serial = platform.scraper_open(&config, Some(sqlite)).ok()?;
        reg.latest_serial = serial;
        reg.store_owner = None;
    }
    reg.next_id = id;
    reg.live += 1;
    Some(Scraper { id, service, config })
}

/// A path with its `.` and `..` resolved by name alone, as .NET's GetFullPath resolves a folder link.
fn lexical(path: &std::path::Path) -> String {
    use std::path::Component;
    let mut out = std::path::PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out.to_string_lossy().into_owned()
}

/// A game's own crop, games.db's, read on the front end's SQLite; none where it has none.
pub fn game_crop(platform: &Arc<Platform>, path: &str) -> Result<Option<crate::display::Crop>, String> {
    let sqlite = lent_sqlite()?;
    let library = Library::open(platform, &platform.file(FILE_GAMES).map_err(words)?, &sqlite).map_err(words)?;
    Ok(crate::display::Crop::from_record(&library.get(&json!({ "what": "crop", "path": path })).map_err(words)?))
}

/// The system's soname of SQLite, which the Qt front end lends to the platform library and to the runtime (EmuSen_Qt.md §1.1.2).
pub const SQLITE: &str = "libsqlite3.so.0";

fn lent_sqlite() -> Result<Lent, String> {
    Lent::open(SQLITE).map_err(words)
}

/// A runtime on `config`, lent the front end's SQLite, so it keeps its state records (EmuSen_Qt.md §7.9): how every
/// model makes its runtime. Where SQLite cannot be loaded the runtime is lent none and games still open; the second value
/// then says that no state records are kept.
pub fn runtime(api: &Arc<emusen_crystal_client::Api>, config: &emusen_crystal_client::Config) -> Result<(Runtime, Option<String>), String> {
    runtime_lending(api, config, lent_sqlite())
}

/// As `runtime`, lent `sqlite` as loaded, or nothing where it failed to load.
pub fn runtime_lending(
    api: &Arc<emusen_crystal_client::Api>,
    config: &emusen_crystal_client::Config,
    sqlite: Result<Lent, String>,
) -> Result<(Runtime, Option<String>), String> {
    match sqlite {
        Ok(sqlite) => Ok((runtime_on(api, config, Some(&sqlite))?, None)),
        Err(why) => Ok((runtime_on(api, config, None)?, Some(format!("The states' records are not kept, since SQLite could not be loaded: {why}")))),
    }
}

fn runtime_on(api: &Arc<emusen_crystal_client::Api>, config: &emusen_crystal_client::Config, sqlite: Option<&Lent>) -> Result<Runtime, String> {
    // SAFETY: a Lent is a loader's handle never closed, so it outlives every runtime.
    let lent = sqlite.and_then(|s| unsafe { emusen_crystal_client::LentLibrary::from_handle(s.handle()) });
    Runtime::lent(api, config, lent).map_err(words)
}

/// The clients on the platform library, their runtime made on `runtime_config` with the cores folder `cores`, as every
/// model's runtime is, so the library lists the player's cores the session opens games on (EmuSen_Qt.md §7.9).
pub fn source_for(platform_library: &str, cores: &str) -> Result<ClientSource, String> {
    let platform = Platform::load(platform_library).map_err(words)?;
    ClientSource::open(platform_library, &runtime_config(&platform, cores)?)
}

/// The runtime's configuration a program's models share: the cores folder a test or a build names, with the player's
/// own from Galaxia beside it; the runtime's defaults with none named.
pub fn runtime_config(platform: &Platform, cores: &str) -> Result<emusen_crystal_client::Config, String> {
    if cores.is_empty() {
        return Ok(emusen_crystal_client::Config::default());
    }
    let player = platform.directory(emusen_platform_client::galaxia::consts::DIR_CORES).map_err(words)?;
    Ok(emusen_crystal_client::Config {
        cores: Some(vec![cores.to_owned()]),
        player_cores: Some(player.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()),
        ..emusen_crystal_client::Config::default()
    })
}
