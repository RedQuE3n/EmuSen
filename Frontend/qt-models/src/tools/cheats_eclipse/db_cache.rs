// Cheat database lookup index, directory-stamp cache, and Eclipse read builders.

use super::*;
use super::codec::load_cht_entries;
use crate::clients::ClientSource;
use crate::game_model::cover_url;
use crate::library::{console_name, title_of, LibrarySource, COVER};
use crate::settings_shown::planet_of;
use emusen_crystal_client::consts::CHEAT_DB_STATUS;
use emusen_crystal_client::service_flags::NO_GAME;
use emusen_crystal_client::shapes::SystemRow;
use emusen_platform_client::library::GameFile;
use emusen_platform_client::Platform;
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

#[derive(Clone, Debug, Default)]
struct SystemBucket {
    exact: HashMap<String, usize>,
    entries: Vec<(usize, String, String)>,
}

/// In-memory per-system lookup index over cheat database entries preserving `Database::find` ranking semantics.
#[derive(Clone, Debug, Default)]
pub struct CheatDbIndex {
    by_system: HashMap<String, SystemBucket>,
}

/// Zero-allocation name normalization matching `Platform/cheats/src/database.rs`.
fn normalize_db_name(text: &str) -> &str {
    let t = text.trim();
    const EXTS: [&str; 4] = [".cht", ".sfc", ".smc", ".zip"];
    EXTS.iter()
        .find_map(|ext| t.get(..t.len().checked_sub(ext.len())?).filter(|_| t[t.len() - ext.len()..].eq_ignore_ascii_case(ext)))
        .unwrap_or(t)
}

impl CheatDbIndex {
    pub fn build(entries: &[(String, String, String)]) -> Self {
        let mut by_system: HashMap<String, SystemBucket> = HashMap::new();
        for (entry_idx, (system, game, _)) in entries.iter().enumerate() {
            let sys_key = system.to_ascii_lowercase();
            let norm = normalize_db_name(game);
            let norm_upper = norm.to_uppercase();
            let game_upper = if norm.len() == game.len() { norm_upper.clone() } else { game.to_uppercase() };
            let bucket = by_system.entry(sys_key).or_default();
            match bucket.exact.entry(norm_upper.clone()) {
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(entry_idx);
                }
                std::collections::hash_map::Entry::Occupied(mut o) => {
                    let cur_idx = *o.get();
                    if game_upper < entries[cur_idx].1.to_uppercase() {
                        o.insert(entry_idx);
                    }
                }
            }
            bucket.entries.push((entry_idx, norm_upper, game_upper));
        }
        Self { by_system }
    }

    pub fn find_for_systems(&self, stem: &str, cheat_systems: &[String]) -> Option<usize> {
        let needle_upper = normalize_db_name(stem).to_uppercase();
        if needle_upper.is_empty() || cheat_systems.is_empty() {
            return None;
        }
        let mut exact_hit: Option<(usize, &SystemBucket)> = None;
        let mut best_exact: Option<(usize, &str)> = None;
        for sys in cheat_systems {
            let Some(bucket) = self.by_system.get(&sys.to_ascii_lowercase()) else { continue };
            if let Some(&entry_idx) = bucket.exact.get(&needle_upper) {
                match exact_hit {
                    None => exact_hit = Some((entry_idx, bucket)),
                    Some((first_idx, first_bucket)) => {
                        if first_idx == entry_idx {
                            continue;
                        }
                        if best_exact.is_none() {
                            let first_gu = first_bucket.entries.iter().find(|(i, _, _)| *i == first_idx).map_or("", |(_, _, g)| g.as_str());
                            best_exact = Some((first_idx, first_gu));
                        }
                        let gu = bucket.entries.iter().find(|(i, _, _)| *i == entry_idx).map_or("", |(_, _, g)| g.as_str());
                        if let Some((b_idx, b_gu)) = best_exact {
                            if (gu, entry_idx) < (b_gu, b_idx) {
                                best_exact = Some((entry_idx, gu));
                            }
                        }
                    }
                }
            }
        }
        if let Some((idx, _)) = best_exact {
            return Some(idx);
        }
        if let Some((idx, _)) = exact_hit {
            return Some(idx);
        }
        let mut best: Option<(u8, &str, usize)> = None;
        for sys in cheat_systems {
            let Some(bucket) = self.by_system.get(&sys.to_ascii_lowercase()) else { continue };
            for (entry_idx, norm_upper, game_upper) in &bucket.entries {
                let score = if norm_upper.starts_with(&needle_upper) {
                    2u8
                } else if norm_upper.contains(&needle_upper) {
                    1u8
                } else {
                    continue;
                };
                let better = match best {
                    None => true,
                    Some((b_score, b_gu, b_idx)) => score > b_score || (score == b_score && (game_upper.as_str(), *entry_idx) < (b_gu, b_idx)),
                };
                if better {
                    best = Some((score, game_upper.as_str(), *entry_idx));
                }
            }
        }
        best.map(|(_, _, idx)| idx)
    }
}

/// Cached snapshot of the opened cheat database, invalidated when the directory stamp changes.
pub struct CachedCheatDb {
    pub directory: String,
    pub stamp: Vec<(String, i64)>,
    pub db: Arc<CheatsDatabase>,
    pub entries: Vec<(String, String, String)>,
    pub raw_systems: Vec<(String, usize)>,
    pub newest: Option<i64>,
    pub index: CheatDbIndex,
}

fn mtime_secs(path: &Path) -> Option<i64> {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs() as i64)
}

/// Stats `dir` and its immediate child directories to detect changes without stat'ing every `.cht` file.
pub(crate) fn dir_stamp(dir: &Path) -> (Vec<(String, i64)>, Option<i64>) {
    let mut stamp = Vec::new();
    let mut max_mtime: Option<i64> = None;
    if let Some(root_t) = mtime_secs(dir) {
        stamp.push((String::new(), root_t));
        max_mtime = Some(root_t);
    }
    if let Ok(read_dir) = std::fs::read_dir(dir) {
        for entry in read_dir.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_dir() {
                continue;
            }
            let t = meta
                .modified()
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            if t > 0 {
                max_mtime = Some(max_mtime.map_or(t, |cur| cur.max(t)));
            }
            stamp.push((entry.file_name().to_string_lossy().into_owned(), t));
        }
    }
    stamp.sort_by(|a, b| a.0.cmp(&b.0));
    (stamp, max_mtime)
}

/// Returns a cached database snapshot if the directory stamp still matches, otherwise scans and indexes once.
pub fn load_cached_db(
    platform: &Arc<Platform>,
    cache: &Mutex<Option<Arc<CachedCheatDb>>>,
    directory: &str,
) -> Result<Arc<CachedCheatDb>, String> {
    let (stamp, max_dir_mtime) = dir_stamp(Path::new(directory));
    {
        let guard = cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(existing) = guard.as_ref() {
            if existing.directory == directory && existing.stamp == stamp {
                return Ok(Arc::clone(existing));
            }
        }
    }
    let db = Arc::new(CheatsDatabase::open(platform, directory).map_err(|e| e.to_string())?);
    let entries = db.entries().map_err(|e| e.to_string())?;
    let raw_systems: Vec<(String, usize)> = db
        .query(&json!({ "op": "systems" }))
        .ok()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let newest = if entries.len() <= 512 {
        entries.iter().filter_map(|e| mtime_secs(Path::new(&e.2))).max()
    } else {
        max_dir_mtime
    };
    let index = CheatDbIndex::build(&entries);
    let snap = Arc::new(CachedCheatDb {
        directory: directory.to_owned(),
        stamp,
        db,
        entries,
        raw_systems,
        newest,
        index,
    });
    *cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&snap));
    Ok(snap)
}

struct DbMeta {
    directory: String,
    exists: bool,
    attribution: String,
    files: usize,
    newest: Option<i64>,
}

struct DbSnapshot {
    db: Option<Arc<CheatsDatabase>>,
    db_error: Option<String>,
    entries: Vec<(String, String, String)>,
    raw_systems: Vec<(String, usize)>,
    index: CheatDbIndex,
}

fn filter_cheat_candidates(all_games: Vec<GameFile>, systems: &[SystemRow], target: Option<&str>) -> Vec<(GameFile, SystemRow)> {
    all_games
        .into_iter()
        .filter_map(|game| {
            if target.is_some_and(|req| game.path != req) {
                return None;
            }
            let system = systems
                .iter()
                .find(|s| Some(&s.id) == game.system.as_ref())
                .filter(|s| !s.cheat_systems.is_empty())?
                .clone();
            Some((game, system))
        })
        .collect()
}

fn push_found_game(
    found: &mut crate::tools::cheats::Found,
    system: &SystemRow,
    path: &str,
    stem: &str,
    entry: &(String, String, String),
    switches: Vec<crate::cheats::Switch>,
) {
    if !found.consoles.iter().any(|c| c.0 == system.id) {
        found.consoles.push((system.id.clone(), console_name(system)));
    }
    found.games.push(crate::tools::cheats::Game {
        path: path.to_owned(),
        name: stem.to_owned(),
        console: system.id.clone(),
        file: (entry.0.clone(), entry.1.clone()),
        cht: entry.2.clone(),
        list_console: system.console.clone(),
        list: switches,
    });
}

fn build_eclipse_read(
    source: &ClientSource,
    meta: DbMeta,
    snap: DbSnapshot,
    systems: &[SystemRow],
    candidates: &[(GameFile, SystemRow)],
    target: Option<&str>,
    mut found_out: Option<&mut crate::tools::cheats::Found>,
) -> EclipseRead {
    let codecs = source.runtime.cheat_codec_list().unwrap_or_default();
    let system_aliases: Vec<(String, String, Vec<String>)> = systems
        .iter()
        .filter(|s| !s.cheat_systems.is_empty())
        .map(|s| (s.id.clone(), console_name(s), s.cheat_systems.clone()))
        .collect();
    if candidates.is_empty() {
        let db_systems = build_browse_systems(&snap.raw_systems, &snap.entries, &[], &system_aliases);
        let db_game_matches = vec![None; snap.entries.len()];
        return EclipseRead {
            directory: meta.directory,
            exists: meta.exists,
            attribution: meta.attribution,
            files: meta.files,
            newest: meta.newest,
            codecs,
            games: Vec::new(),
            db: snap.db.map(DbHandle),
            db_error: snap.db_error,
            db_entries: snap.entries,
            db_systems,
            db_game_matches,
            system_aliases,
        };
    }

    let query_games: Vec<_> = candidates.iter().map(|(g, _)| g.clone()).collect();
    #[cfg(test)]
    test_counters::record_query(query_games.len());
    let engines: HashMap<String, _> = source.engines(systems).unwrap_or_default().into_iter().collect();
    let names: HashMap<String, String> = source.names(&query_games).unwrap_or_default().into_iter().collect();
    let covers: HashMap<String, String> = if target.is_some() {
        source.media(systems, &query_games, &[COVER]).unwrap_or_default().into_iter().collect()
    } else {
        HashMap::new()
    };

    let mut out_games = Vec::with_capacity(candidates.len());
    for (game, system) in candidates {
        let stem = Path::new(&game.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let title = names.get(&game.path).filter(|t| !t.is_empty()).cloned().unwrap_or_else(|| title_of(&game.path));
        let db_file = snap.index.find_for_systems(&stem, &system.cheat_systems).map(|i| snap.entries[i].clone());
        let (cht_entries, cht_loaded) = if target.is_some() {
            let loaded = db_file
                .as_ref()
                .map(|(_, _, cht_path)| load_cht_entries(&source.platform, &source.runtime, &system.id, cht_path, &codecs))
                .unwrap_or_default();
            (loaded, true)
        } else {
            (Vec::new(), false)
        };
        let list = List::of(&source.platform, &system.console, &game.path).ok().flatten();
        if let (Some(found), Some(entry)) = (found_out.as_deref_mut(), db_file.as_ref()) {
            push_found_game(found, system, &game.path, &stem, entry, list.as_ref().map(List::switches).unwrap_or_default());
        }
        let committed_file = list.as_ref().map(|l| l.file.clone()).unwrap_or_else(|| json!({ "Cheats": [] }));
        let list_path_display = list.as_ref().map(|l| format!("cheats/{}.json", l.name)).unwrap_or_else(|| format!("cheats/{stem}.json"));
        let engine = engines.get(&system.id);
        let core_name = engine.map(|e| e.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Unassigned".to_owned());
        let planet = engine.map(|e| planet_of(&e.name, e.libretro, !e.name.is_empty())).unwrap_or(-2);
        let pair = codecs.systems.iter().find(|p| p.id == system.id);
        let auto_codec = pair.and_then(|p| p.auto.clone());
        let explicit_codec = pair.and_then(|p| p.explicit.clone());
        let default_space = auto_codec
            .as_deref()
            .and_then(|id| codecs.codecs.iter().find(|c| c.id == id))
            .and_then(|c| c.space.clone())
            .unwrap_or_else(|| "CpuBus".to_owned());
        let codecs_summary = build_codecs_summary(&codecs, auto_codec.as_deref(), explicit_codec.as_deref());
        let cover = covers.get(&game.path).map(|f| cover_url(f)).unwrap_or_default();

        out_games.push(EclipseGame {
            path: game.path.clone(),
            title,
            console_id: system.id.clone(),
            console_name: console_name(system),
            esde_system: system.esde_system.clone(),
            system_badge: system.id.to_uppercase(),
            list_console: system.console.clone(),
            core_name,
            planet,
            cover,
            cover_loaded: target.is_some(),
            codecs_summary,
            default_space,
            auto_codec,
            explicit_codec,
            db_file,
            cht_entries,
            cht_loaded,
            committed_file,
            list,
            list_path_display,
        });
    }

    // Sort games by title for deterministic overview selection.
    out_games.sort_by_cached_key(|g| (g.title.to_lowercase(), g.path.clone()));
    let db_game_matches = map_db_game_matches(&snap.entries, &out_games);
    let db_systems = build_browse_systems(&snap.raw_systems, &snap.entries, &db_game_matches, &system_aliases);

    EclipseRead {
        directory: meta.directory,
        exists: meta.exists,
        attribution: meta.attribution,
        files: meta.files,
        newest: meta.newest,
        codecs,
        games: out_games,
        db: snap.db.map(DbHandle),
        db_error: snap.db_error,
        db_entries: snap.entries,
        db_systems,
        db_game_matches,
        system_aliases,
    }
}

/// Reads cheat database status, matches library games once via `CheatDbIndex`, and populates `Found` and optional `EclipseRead`.
pub fn read_combined(
    source: &ClientSource,
    cache: &Mutex<Option<Arc<CachedCheatDb>>>,
    requested_game: Option<&str>,
    want_eclipse: bool,
) -> Result<(crate::tools::cheats::Found, Option<EclipseRead>), String> {
    let target = requested_game.map(str::trim).filter(|s| !s.is_empty());
    let words = |e: emusen_crystal_client::Error| e.to_string();
    let status = source
        .runtime
        .session_service(0, NO_GAME)
        .and_then(|s| s.cheat_op(0, CHEAT_DB_STATUS, &json!({})))
        .map_err(words)?;
    let text = |k: &str| status[k].as_str().unwrap_or_default().to_owned();
    let directory = text("directory");
    let exists = status["exists"].as_bool() == Some(true);
    let attribution = text("attribution");

    let cached = if exists {
        Some(load_cached_db(&source.platform, cache, &directory)?)
    } else {
        *cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        None
    };

    let files = cached.as_ref().map_or(0, |c| c.entries.len());
    let newest = cached.as_ref().and_then(|c| c.newest);
    let mut found = crate::tools::cheats::Found {
        directory: directory.clone(),
        exists,
        attribution: attribution.clone(),
        files,
        newest,
        consoles: Vec::new(),
        games: Vec::new(),
    };

    let has_db_entries = cached.as_ref().is_some_and(|c| !c.entries.is_empty());
    if !want_eclipse && !has_db_entries {
        return Ok((found, None));
    }

    let systems = if has_db_entries { source.systems()? } else { source.systems().unwrap_or_default() };
    let all_games = if has_db_entries { source.games()? } else { source.games().unwrap_or_default() };
    let candidates = filter_cheat_candidates(all_games, &systems, target);

    if !want_eclipse {
        let Some(snap) = cached.as_ref() else { return Ok((found, None)) };
        for (game, system) in &candidates {
            let stem = Path::new(&game.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let Some(entry_idx) = snap.index.find_for_systems(&stem, &system.cheat_systems) else { continue };
            let switches = List::of(&source.platform, &system.console, &game.path)?.map(|l| l.switches()).unwrap_or_default();
            push_found_game(&mut found, system, &game.path, &stem, &snap.entries[entry_idx], switches);
        }
        return Ok((found, None));
    }

    let snap = match cached.as_ref() {
        Some(c) => DbSnapshot {
            db: Some(Arc::clone(&c.db)),
            db_error: None,
            entries: c.entries.clone(),
            raw_systems: c.raw_systems.clone(),
            index: c.index.clone(),
        },
        None => DbSnapshot {
            db: None,
            db_error: None,
            entries: Vec::new(),
            raw_systems: Vec::new(),
            index: CheatDbIndex::default(),
        },
    };
    let meta = DbMeta { directory, exists, attribution, files, newest };
    let mut eclipse_read = build_eclipse_read(source, meta, snap, &systems, &candidates, target, Some(&mut found));
    if target.is_none() {
        ensure_initial_cht(source, &mut eclipse_read);
    }
    Ok((found, Some(eclipse_read)))
}

/// Reads library cheat games for Eclipse `#21`, filtering to `requested_game` when provided and deferring `.cht` decoding in overview mode.
pub fn read_eclipse(source: &ClientSource, found: &crate::tools::cheats::Found) -> Result<EclipseRead, String> {
    read_eclipse_for(source, found, None)
}

/// Reads library cheat games for Eclipse `#21`, optionally filtered to a single `requested_game`.
pub fn read_eclipse_for(source: &ClientSource, found: &crate::tools::cheats::Found, requested_game: Option<&str>) -> Result<EclipseRead, String> {
    read_eclipse_with_cache(source, found, requested_game, None)
}

/// Reads library cheat games for Eclipse `#21`, reusing `cache` when provided.
pub(crate) fn read_eclipse_with_cache(
    source: &ClientSource,
    found: &crate::tools::cheats::Found,
    requested_game: Option<&str>,
    cache: Option<&Mutex<Option<Arc<CachedCheatDb>>>>,
) -> Result<EclipseRead, String> {
    let target = requested_game.map(str::trim).filter(|s| !s.is_empty());
    let systems = source.systems().unwrap_or_default();
    let candidates = filter_cheat_candidates(source.games().unwrap_or_default(), &systems, target);
    let mut db_error: Option<String> = None;
    let snap = if found.exists {
        if let Some(c) = cache {
            match load_cached_db(&source.platform, c, &found.directory) {
                Ok(cached) => DbSnapshot {
                    db: Some(Arc::clone(&cached.db)),
                    db_error: None,
                    entries: cached.entries.clone(),
                    raw_systems: cached.raw_systems.clone(),
                    index: cached.index.clone(),
                },
                Err(why) => DbSnapshot {
                    db: None,
                    db_error: Some(format!("Could not open cheat database: {why}")),
                    entries: Vec::new(),
                    raw_systems: Vec::new(),
                    index: CheatDbIndex::default(),
                },
            }
        } else {
            let db = match CheatsDatabase::open(&source.platform, &found.directory) {
                Ok(d) => Some(Arc::new(d)),
                Err(why) => {
                    db_error = Some(format!("Could not open cheat database: {why}"));
                    None
                }
            };
            let entries = match db.as_ref() {
                Some(d) => match d.entries() {
                    Ok(v) => v,
                    Err(why) => {
                        db_error.get_or_insert_with(|| format!("Could not read database entries: {why}"));
                        Vec::new()
                    }
                },
                None => Vec::new(),
            };
            let raw_systems: Vec<(String, usize)> = match db.as_ref() {
                Some(d) => match d.query(&json!({ "op": "systems" })) {
                    Ok(v) => serde_json::from_value(v).unwrap_or_default(),
                    Err(why) => {
                        db_error.get_or_insert_with(|| format!("Could not read database systems: {why}"));
                        Vec::new()
                    }
                },
                None => Vec::new(),
            };
            let index = CheatDbIndex::build(&entries);
            DbSnapshot { db, db_error, entries, raw_systems, index }
        }
    } else {
        DbSnapshot { db: None, db_error: None, entries: Vec::new(), raw_systems: Vec::new(), index: CheatDbIndex::default() }
    };
    let meta = DbMeta {
        directory: found.directory.clone(),
        exists: found.exists,
        attribution: found.attribution.clone(),
        files: found.files,
        newest: found.newest,
    };
    Ok(build_eclipse_read(source, meta, snap, &systems, &candidates, target, None))
}

/// Decodes `.cht` entries only for the first selected overview game off the GUI thread.
pub fn ensure_initial_cht(source: &ClientSource, read: &mut EclipseRead) {
    if read.games.is_empty() {
        return;
    }
    let idx = read
        .games
        .iter()
        .position(|g| g.list.as_ref().is_some_and(|l| !l.entries().is_empty()))
        .or_else(|| read.games.iter().position(|g| g.db_file.is_some()))
        .unwrap_or(0);
    load_game_cht(source, &read.codecs, &mut read.games[idx]);
}

pub(super) fn load_game_cht(source: &ClientSource, codecs: &CheatCodecs, game: &mut EclipseGame) {
    if !game.cht_loaded {
        if let Some((_, _, cht_path)) = game.db_file.as_ref() {
            game.cht_entries = load_cht_entries(&source.platform, &source.runtime, &game.console_id, cht_path, codecs);
        }
        game.cht_loaded = true;
    }
    if !game.cover_loaded {
        if !game.esde_system.is_empty() {
            let sys = SystemRow {
                id: game.console_id.clone(),
                esde_system: game.esde_system.clone(),
                ..SystemRow::default()
            };
            let gf = GameFile {
                path: game.path.clone(),
                system: Some(game.console_id.clone()),
                ..GameFile::default()
            };
            if let Ok(found) = source.media(&[sys], &[gf], &[COVER]) {
                if let Some((_, file)) = found.into_iter().find(|(p, _)| p == &game.path) {
                    game.cover = cover_url(&file);
                }
            }
        }
        game.cover_loaded = true;
    }
}

fn map_db_game_matches(db_entries: &[(String, String, String)], games: &[EclipseGame]) -> Vec<Option<usize>> {
    let by_path: HashMap<&str, usize> = games
        .iter()
        .enumerate()
        .filter_map(|(gi, g)| g.db_file.as_ref().map(|(_, _, p)| (p.as_str(), gi)))
        .collect();
    db_entries.iter().map(|(_, _, path)| by_path.get(path.as_str()).copied()).collect()
}

fn build_browse_systems(
    raw_systems: &[(String, usize)],
    db_entries: &[(String, String, String)],
    db_matches: &[Option<usize>],
    aliases: &[(String, String, Vec<String>)],
) -> Vec<BrowseSystemInfo> {
    let mut matched_by_sys: HashMap<String, usize> = HashMap::new();
    for (idx, (sys, _, _)) in db_entries.iter().enumerate() {
        if db_matches.get(idx).and_then(|m| *m).is_some() {
            *matched_by_sys.entry(sys.to_ascii_lowercase()).or_insert(0) += 1;
        }
    }
    raw_systems
        .iter()
        .map(|(folder, total)| {
            let (console_id, label) = aliases
                .iter()
                .find(|(_, _, list)| list.iter().any(|a| a.eq_ignore_ascii_case(folder)))
                .map(|(id, name, _)| (id.clone(), name.clone()))
                .unwrap_or_else(|| (String::new(), folder.clone()));
            let matched = matched_by_sys.get(&folder.to_ascii_lowercase()).copied().unwrap_or(0);
            BrowseSystemInfo { folder: folder.clone(), console_id, label, total_files: *total, matched_files: matched }
        })
        .collect()
}

fn build_codecs_summary(codecs: &CheatCodecs, auto_id: Option<&str>, explicit_id: Option<&str>) -> String {
    let mut parts = Vec::new();
    for id in [auto_id, explicit_id].into_iter().flatten() {
        if let Some(c) = codecs.codecs.iter().find(|c| c.id == id) {
            parts.push(format!("{} \u{00B7} {}", c.id, c.name));
        }
    }
    if parts.is_empty() { "System codecs".to_owned() } else { parts.join(" / ") }
}
