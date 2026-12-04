//! Eclipse `#21` Cheats backend: grouped list, inspector, local database card, browser, and code editor.

use crate::cheats::List;
use crate::clients::ClientSource;
use crate::game_model::cover_url;
use crate::library::{console_name, title_of, LibrarySource, COVER};
use crate::question::Question;
use crate::settings_shown::planet_of;
use crate::tools::{eclipse_help_entry, eclipse_trail, Effect, FileDialogSpec, CHEATS_LOAD_CHT_FILE, CHEATS_SAVE_CHT_FILE};
use emusen_crystal_client::consts::CHEAT_DB_STATUS;
use emusen_crystal_client::service_flags::NO_GAME;
use emusen_crystal_client::shapes::{CheatCodecs, SystemRow};
use emusen_kit_core::input::UiButton;
use emusen_platform_client::cheats::CheatsDatabase;
use emusen_platform_client::library::GameFile;
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Keyboard erase icon SVG path reused cleanly by `EclipseKeyboard`.
const ERASE_ICON: &str = "M20 6H9l-6 6 6 6h11a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2zM17 10l-4 4M13 10l4 4";
const FILTER_SPECS: [(&str, &str); 4] = [("all", "All"), ("database", "From database"), ("yours", "Yours"), ("active", "Active")];
const SORT_CAPTION: &str = "Active first, then A\u{2013}Z";

pub const ACT_TOGGLE: &str = "toggle";
pub const ACT_MASTER: &str = "master";
pub const ACT_MORE: &str = "more";
pub const ACT_BROWSE: &str = "browse";
pub const ACT_ADD: &str = "add";
pub const ACT_UPDATE_DB: &str = "updateDb";
pub const ACT_EDIT_ROW: &str = "cheatEdit";
pub const ACT_REMOVE_ROW: &str = "cheatRemove";
pub const ACT_LIVE_SEARCH: &str = "liveSearch";
pub const ACT_APPLY: &str = "applyCheats";
pub const ACT_LOAD_CHT: &str = "loadCht";
pub const ACT_SAVE_CHT: &str = "saveCht";
pub const ACT_PRUNE_PREVIEW: &str = "prunePreview";
pub const ACT_DISABLE_ALL: &str = "disableAll";
pub const ACT_SELECT_SYSTEM: &str = "selectSystem";
pub const ACT_SELECT_GAME: &str = "selectGame";
pub const ACT_DUPLICATE: &str = "duplicateCheat";
pub const ACT_BACK: &str = "requestBack";
pub const ACT_ACK_LEAVE: &str = "ackLeave";
const ASK_REMOVE_PREFIX: &str = "removeCheat:";
pub const ASK_PRUNE_DB: &str = "pruneDb";
pub const ASK_DISCARD_BACK: &str = "discardBack";

/// One entry parsed out of a game's matching `.cht` database file.
#[derive(Clone, Debug, PartialEq)]
pub struct ChtEntry {
    pub description: String,
    pub raw_code: String,
    pub badge: String,
    pub is_live_ram: bool,
    pub display_code: String,
    pub decoded: String,
    pub entry: Value,
}

/// Complete Eclipse data for one cheat-capable library game.
#[derive(Clone, Debug, PartialEq)]
pub struct EclipseGame {
    pub path: String,
    pub title: String,
    pub console_id: String,
    pub console_name: String,
    pub esde_system: String,
    pub system_badge: String,
    pub list_console: String,
    pub core_name: String,
    pub planet: i32,
    pub cover: String,
    pub cover_loaded: bool,
    pub codecs_summary: String,
    pub default_space: String,
    pub auto_codec: Option<String>,
    pub explicit_codec: Option<String>,
    pub db_file: Option<(String, String, String)>,
    pub cht_entries: Vec<ChtEntry>,
    pub cht_loaded: bool,
    pub committed_file: Value,
    pub list: Option<List>,
    pub list_path_display: String,
}

/// Shared handle to the opened platform cheat database for `db_systems`, `db_games`, and `db_find`.
#[derive(Clone)]
pub struct DbHandle(pub Arc<CheatsDatabase>);

impl std::fmt::Debug for DbHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("DbHandle").finish()
    }
}

impl PartialEq for DbHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// System mapping metadata used to match libretro `.cht` folders to EmuSen consoles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrowseSystemInfo {
    pub folder: String,
    pub console_id: String,
    pub label: String,
    pub total_files: usize,
    pub matched_files: usize,
}

/// Global local cheat database snapshot read off the GUI thread.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EclipseRead {
    pub directory: String,
    pub exists: bool,
    pub attribution: String,
    pub files: usize,
    pub newest: Option<i64>,
    pub codecs: CheatCodecs,
    pub games: Vec<EclipseGame>,
    pub db: Option<DbHandle>,
    pub db_error: Option<String>,
    pub db_entries: Vec<(String, String, String)>,
    pub db_systems: Vec<BrowseSystemInfo>,
    pub db_game_matches: Vec<Option<usize>>,
    pub system_aliases: Vec<(String, String, Vec<String>)>,
}

/// Focus region within the Libretro Cheats Browse overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BrowseZone {
    Systems = 0,
    Files = 1,
    Mode = 2,
    Search = 3,
    Target = 4,
    SelectAll = 5,
    #[default]
    Entries = 6,
    ImportSelected = 7,
    ImportAll = 8,
    Close = 9,
}

/// Focus region on the main `#21` Cheats surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    SystemRail = 0,
    GameRail = 1,
    Filters = 2,
    Rows = 3,
    MiddleActions = 4,
    LiveSearch = 5,
    Master = 6,
    InspectorActions = 7,
    DbActions = 8,
    AddCard = 9,
}

impl Zone {
    pub fn from_code_pub(code: i32) -> Self {
        Self::from_code(code)
    }

    fn from_code(code: i32) -> Self {
        match code {
            0 => Zone::SystemRail,
            1 => Zone::GameRail,
            2 => Zone::Filters,
            4 => Zone::MiddleActions,
            5 => Zone::LiveSearch,
            6 => Zone::Master,
            7 => Zone::InspectorActions,
            8 => Zone::DbActions,
            9 => Zone::AddCard,
            _ => Zone::Rows,
        }
    }
}

#[derive(Clone, Debug)]
struct ResolvedCheat {
    orig_index: usize,
    name: String,
    desc: String,
    on: bool,
    is_live_ram: bool,
    badge: String,
    state_tag: String,
    code: String,
    decoded: String,
    from_db: bool,
    writes: Vec<NormWrite>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NormWrite {
    space: String,
    address: u32,
    value: u32,
    width: i32,
}

/// Interactive state for Eclipse `#21` Cheats.
pub struct State {
    pub read: Option<EclipseRead>,
    pub read_target: Option<String>,
    pub requested_game: String,
    pub session_game: String,
    pub committed_master: bool,
    pub working_master: bool,
    pub master_explicitly_toggled: bool,
    pub selected_game: usize,
    pub selected_game_path: String,
    pub active_filter: String,
    pub filter_cursor: usize,
    pub sys_rail_cursor: usize,
    pub game_rail_cursor: usize,
    pub mid_action_cursor: usize,
    pub inspector_cursor: usize,
    pub db_action_cursor: usize,
    pub zone: Zone,
    pub focused_orig_index: Option<usize>,
    pub browse_open: bool,
    pub browse_zone: BrowseZone,
    pub browse_typing: bool,
    pub browse_mode_cursor: usize,
    pub browse_sys_cursor: usize,
    pub browse_file_cursor: usize,
    pub browse_cursor: usize,
    pub browse_system: String,
    pub browse_matched_only: bool,
    pub browse_query: String,
    pub browse_file_idx: Option<usize>,
    pub browse_entries: Vec<ChtEntry>,
    pub browse_loaded_path: String,
    pub browse_checked: BTreeSet<usize>,
    pub browse_target_game_idx: Option<usize>,
    pub browse_import_note: String,
    pub browse_import_error: bool,
    pub editor_open: bool,
    pub editor_edit_orig: Option<usize>,
    pub editor_field: usize,
    pub editor_typing: bool,
    pub editor_desc: String,
    pub editor_code: String,
    pub editor_error: String,
    pub status_note: String,
    pub cheats_dirty_for: Option<String>,
    pub master_dirty: Option<bool>,
    pub system_filter: String,
    pub downloading: bool,
    pub pruning: bool,
    pub leave_requested: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            read: None,
            read_target: None,
            requested_game: String::new(),
            session_game: String::new(),
            committed_master: true,
            working_master: true,
            master_explicitly_toggled: false,
            selected_game: 0,
            selected_game_path: String::new(),
            active_filter: "all".to_owned(),
            filter_cursor: 0,
            sys_rail_cursor: 0,
            game_rail_cursor: 0,
            mid_action_cursor: 0,
            inspector_cursor: 0,
            db_action_cursor: 0,
            zone: Zone::Rows,
            focused_orig_index: None,
            browse_open: false,
            browse_zone: BrowseZone::Entries,
            browse_typing: false,
            browse_mode_cursor: 0,
            browse_sys_cursor: 0,
            browse_file_cursor: 0,
            browse_cursor: 0,
            browse_system: String::new(),
            browse_matched_only: false,
            browse_query: String::new(),
            browse_file_idx: None,
            browse_entries: Vec::new(),
            browse_loaded_path: String::new(),
            browse_checked: BTreeSet::new(),
            browse_target_game_idx: None,
            browse_import_note: String::new(),
            browse_import_error: false,
            editor_open: false,
            editor_edit_orig: None,
            editor_field: 0,
            editor_typing: false,
            editor_desc: String::new(),
            editor_code: String::new(),
            editor_error: String::new(),
            status_note: String::new(),
            cheats_dirty_for: None,
            master_dirty: None,
            system_filter: String::new(),
            downloading: false,
            pruning: false,
            leave_requested: false,
        }
    }
}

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
    found: &mut super::cheats::Found,
    system: &SystemRow,
    path: &str,
    stem: &str,
    entry: &(String, String, String),
    switches: Vec<crate::cheats::Switch>,
) {
    if !found.consoles.iter().any(|c| c.0 == system.id) {
        found.consoles.push((system.id.clone(), console_name(system)));
    }
    found.games.push(super::cheats::Game {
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
    mut found_out: Option<&mut super::cheats::Found>,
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
) -> Result<(super::cheats::Found, Option<EclipseRead>), String> {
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
    let mut found = super::cheats::Found {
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
pub fn read_eclipse(source: &ClientSource, found: &super::cheats::Found) -> Result<EclipseRead, String> {
    read_eclipse_for(source, found, None)
}

/// Reads library cheat games for Eclipse `#21`, optionally filtered to a single `requested_game`.
pub fn read_eclipse_for(source: &ClientSource, found: &super::cheats::Found, requested_game: Option<&str>) -> Result<EclipseRead, String> {
    read_eclipse_with_cache(source, found, requested_game, None)
}

/// Reads library cheat games for Eclipse `#21`, reusing `cache` when provided.
pub(crate) fn read_eclipse_with_cache(
    source: &ClientSource,
    found: &super::cheats::Found,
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

fn load_game_cht(source: &ClientSource, codecs: &CheatCodecs, game: &mut EclipseGame) {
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

fn load_cht_entries(platform: &Platform, runtime: &emusen_crystal_client::Runtime, system_id: &str, cht_path: &str, codecs: &CheatCodecs) -> Vec<ChtEntry> {
    load_cht_entries_res(platform, runtime, system_id, cht_path, codecs).unwrap_or_default()
}

fn load_cht_entries_res(platform: &Platform, runtime: &emusen_crystal_client::Runtime, system_id: &str, cht_path: &str, codecs: &CheatCodecs) -> Result<Vec<ChtEntry>, String> {
    #[cfg(test)]
    test_counters::record_cht_decode(cht_path);
    let raw_codes = std::fs::read_to_string(cht_path).map(|text| parse_cht_raw_codes(&text)).unwrap_or_default();
    let parsed = platform.cheats_parse(&json!({ "path": cht_path, "system": system_id })).map_err(|why| format!("Could not parse .cht file: {why}"))?;
    let explicit_codec = codecs.systems.iter().find(|s| s.id == system_id).and_then(|s| s.explicit.as_deref());
    let Some(entries) = parsed["file"]["Cheats"].as_array() else { return Ok(Vec::new()) };
    Ok(entries
        .iter()
        .map(|entry| {
            let description = entry["Description"].as_str().unwrap_or_default().to_owned();
            let raw_code = raw_codes.get(&description.to_lowercase()).cloned().unwrap_or_default();
            let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
            let writes = parse_writes(entry);
            let encoded_gg = if is_patch && raw_code.is_empty() {
                writes.first().and_then(|w| explicit_codec.and_then(|c| runtime.cheat_encode(c, w.address as i32, w.value).ok().flatten()))
            } else {
                None
            };
            let display_code = if !raw_code.is_empty() { raw_code.clone() } else { encoded_gg.unwrap_or_else(|| format_entry_code(entry, system_id, &writes)) };
            let decoded = format_decoded_line(entry, system_id, &writes);
            ChtEntry {
                description,
                raw_code,
                badge: if is_patch { "ROM Patch".to_owned() } else { "Live RAM".to_owned() },
                is_live_ram: !is_patch,
                display_code,
                decoded,
                entry: entry.clone(),
            }
        })
        .collect())
}

fn parse_cht_raw_codes(text: &str) -> HashMap<String, String> {
    let mut fields: HashMap<String, String> = HashMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let val = v.trim();
        let unquoted = val.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(val);
        fields.insert(k.trim().to_ascii_lowercase(), unquoted.to_owned());
    }
    let count = fields.get("cheats").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let mut out = HashMap::new();
    for i in 0..count {
        let desc = fields.get(&format!("cheat{i}_desc")).map(String::as_str).unwrap_or("");
        let code = fields.get(&format!("cheat{i}_code")).map(String::as_str).unwrap_or("");
        if !desc.is_empty() && !code.is_empty() {
            out.insert(desc.to_ascii_lowercase(), code.to_owned());
        }
    }
    out
}

fn parse_hex_u32(val: &Value) -> u32 {
    match val {
        Value::String(s) => {
            let trimmed = s.trim().trim_start_matches("0x").trim_start_matches("0X").trim_start_matches('$');
            u32::from_str_radix(trimmed, 16).unwrap_or(0)
        }
        Value::Number(n) => n.as_u64().unwrap_or(0) as u32,
        _ => 0,
    }
}

fn parse_writes(entry: &Value) -> Vec<NormWrite> {
    let mut out = Vec::new();
    if let Some(arr) = entry["Writes"].as_array() {
        for w in arr {
            let address = parse_hex_u32(&w["Address"]);
            let value = parse_hex_u32(&w["Value"]);
            let space = w["Space"].as_str().unwrap_or_default().to_owned();
            let width = w["Width"].as_i64().unwrap_or(1).clamp(1, 4) as i32;
            out.push(NormWrite { space, address, value, width });
        }
    }
    if out.is_empty() && (entry.get("Address").is_some() || entry.get("Value").is_some()) {
        out.push(NormWrite {
            space: entry["Space"].as_str().unwrap_or_default().to_owned(),
            address: parse_hex_u32(&entry["Address"]),
            value: parse_hex_u32(&entry["Value"]),
            width: 1,
        });
    }
    out
}

fn display_address(w: &NormWrite, system_id: &str) -> (String, u32) {
    if system_id == "snes" && w.space.eq_ignore_ascii_case("WRAM") && w.address < 0x02_0000 {
        ("WRAM".to_owned(), 0x7E_0000 + w.address)
    } else if system_id == "snes" && w.space.eq_ignore_ascii_case("CpuBus") && (0x7E_0000..=0x7F_FFFF).contains(&w.address) {
        ("WRAM".to_owned(), w.address)
    } else {
        let space = if w.space.is_empty() { "ROM".to_owned() } else { w.space.clone() };
        (space, w.address)
    }
}

fn format_entry_code(entry: &Value, system_id: &str, writes: &[NormWrite]) -> String {
    let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
    let Some(w) = writes.first() else { return "\u{2014}".to_owned() };
    let val_digits = (w.width as usize * 2).max(2);
    if is_patch {
        return format!("${:06X}:{:0val_digits$X}", w.address, w.value);
    }
    let (_, addr) = display_address(w, system_id);
    let addr_digits = if addr > 0xFFFF { 6 } else { 4 };
    if writes.len() > 1 {
        format!("{:0addr_digits$X}:{:0val_digits$X} +{}", addr, w.value, writes.len() - 1)
    } else {
        format!("{:0addr_digits$X}:{:0val_digits$X}", addr, w.value)
    }
}

fn primary_write_summary(entry: &Value, system_id: &str, writes: &[NormWrite]) -> Option<(bool, String, String, String)> {
    let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
    let w = writes.first()?;
    let val_digits = (w.width as usize * 2).max(2);
    let (space, addr) = display_address(w, system_id);
    let addr_digits = if addr > 0xFFFF { 6 } else { 4 };
    Some((is_patch, space, format!("{addr:0addr_digits$X}"), format!("{:0val_digits$X}", w.value)))
}

fn format_decoded_line(entry: &Value, system_id: &str, writes: &[NormWrite]) -> String {
    let Some((is_patch, space, addr_hex, val_hex)) = primary_write_summary(entry, system_id, writes) else { return String::new() };
    if is_patch {
        match entry["Compare"].as_str().filter(|s| !s.is_empty()) {
            Some(c) => format!("ROM ${addr_hex} \u{2190} 0x{val_hex} if 0x{c}"),
            None => format!("ROM ${addr_hex} \u{2190} 0x{val_hex} (patch)"),
        }
    } else {
        format!("{space} ${addr_hex} \u{2190} 0x{val_hex} / frame")
    }
}

fn describe_writes(entry: &Value, system_id: &str, writes: &[NormWrite]) -> String {
    let Some((is_patch, space, addr_hex, val_hex)) = primary_write_summary(entry, system_id, writes) else { return String::new() };
    if is_patch {
        format!("Patches cartridge byte ${addr_hex} to 0x{val_hex}.")
    } else if writes.len() > 1 {
        format!("Writes {} {space} addresses each frame, starting at ${addr_hex}.", writes.len())
    } else {
        format!("Writes 0x{val_hex} to {space} ${addr_hex} each frame.")
    }
}

fn write_sig(entry: &Value, writes: &[NormWrite]) -> (bool, Vec<(String, u32, u32, i32)>) {
    let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
    let sig = writes.iter().map(|w| (w.space.to_ascii_lowercase(), w.address, w.value, w.width)).collect();
    (is_patch, sig)
}

fn resolve_game_cheats(game: &EclipseGame) -> Vec<ResolvedCheat> {
    let mut db_by_sig: BTreeMap<(bool, Vec<(String, u32, u32, i32)>), &ChtEntry> = BTreeMap::new();
    let mut db_by_desc: HashMap<String, &ChtEntry> = HashMap::new();
    for cht in &game.cht_entries {
        let cht_writes = parse_writes(&cht.entry);
        db_by_sig.insert(write_sig(&cht.entry, &cht_writes), cht);
        db_by_desc.insert(cht.description.trim().to_ascii_lowercase(), cht);
    }
    let Some(list) = game.list.as_ref() else { return Vec::new() };
    list.entries()
        .iter()
        .enumerate()
        .map(|(orig_index, entry)| {
            let name = entry["Description"].as_str().unwrap_or_default().to_owned();
            let on = entry["Enabled"].as_bool() == Some(true);
            let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
            let writes = parse_writes(entry);
            let sig = write_sig(entry, &writes);
            let matched = db_by_sig.get(&sig).copied().or_else(|| db_by_desc.get(&name.trim().to_ascii_lowercase()).copied());
            let from_db = matched.is_some();
            let code = matched.map(|c| c.display_code.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| format_entry_code(entry, &game.console_id, &writes));
            let decoded = format_decoded_line(entry, &game.console_id, &writes);
            let desc = describe_writes(entry, &game.console_id, &writes);
            let state_tag = format!("{} \u{00B7} {}", if on { "ON" } else { "OFF" }, if is_patch { "ROM PATCH" } else { "RAM POKE" });
            ResolvedCheat {
                orig_index,
                name,
                desc,
                on,
                is_live_ram: !is_patch,
                badge: if is_patch { "ROM Patch".to_owned() } else { "Live RAM".to_owned() },
                state_tag,
                code,
                decoded,
                from_db,
                writes,
            }
        })
        .collect()
}

fn short_attribution(raw: &str, exists: bool) -> String {
    if !exists {
        return "Not installed".to_owned();
    }
    if raw.contains("CC BY-SA 4.0") && raw.to_ascii_lowercase().contains("libretro") {
        "CC BY-SA 4.0 \u{00B7} libretro".to_owned()
    } else if raw.contains("MIT") && raw.to_ascii_lowercase().contains("libretro") {
        "MIT \u{00B7} libretro".to_owned()
    } else if raw.is_empty() {
        "Local DB".to_owned()
    } else {
        raw.lines().next().unwrap_or("Local DB").trim().chars().take(36).collect()
    }
}

/// Validates and parses user-entered description and code into a Galaxia `CheatFileEntry`.
pub fn parse_user_cheat(platform: &Platform, game: &EclipseGame, desc: &str, raw_code: &str) -> Result<Value, String> {
    let desc = desc.trim();
    if desc.is_empty() {
        return Err("Enter a description for the cheat.".to_owned());
    }
    let normalized_lines: String = raw_code
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("+");
    let code = normalized_lines.trim();
    if code.is_empty() {
        return Err("Enter a cheat code.".to_owned());
    }
    let try_parse = |candidate: &str| -> Option<Value> {
        let text = format!("cheats = 1\ncheat0_desc = \"{}\"\ncheat0_code = \"{candidate}\"\ncheat0_enable = true\n", desc.replace('"', "\\\""));
        let parsed = platform.cheats_parse(&json!({ "text": text, "system": game.console_id })).ok()?;
        parsed["file"]["Cheats"].as_array().and_then(|a| a.first()).cloned()
    };
    if let Some(entry) = try_parse(code) {
        return Ok(entry);
    }
    // Strip colons/spaces across `+`-separated parts for codecs such as `snes.par` that accept 8 bare hex digits (`7E00F2:04` -> `7E00F204`).
    if code.contains(':') {
        let compact: String = code
            .split('+')
            .map(|p| p.chars().filter(|c| !c.is_whitespace() && *c != ':').collect::<String>())
            .collect::<Vec<_>>()
            .join("+");
        if let Some(entry) = try_parse(&compact) {
            return Ok(entry);
        }
        // Fallback explicit hex `ADDR:VALUE` write on systems that expose a cheat write space.
        if let Some(entry) = parse_explicit_colon_code(game, desc, code) {
            return Ok(entry);
        }
    }
    Err(format!("'{code}' is not a valid cheat code for {}.", game.console_name))
}

fn parse_explicit_colon_code(game: &EclipseGame, desc: &str, code: &str) -> Option<Value> {
    let mut writes = Vec::new();
    for part in code.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        let (addr_s, val_s) = part.split_once(':')?;
        let addr_s = addr_s.trim().trim_start_matches("0x").trim_start_matches("0X").trim_start_matches('$');
        let val_s = val_s.trim().trim_start_matches("0x").trim_start_matches("0X");
        if addr_s.is_empty() || val_s.is_empty() || addr_s.len() > 8 || val_s.len() > 8 {
            return None;
        }
        if !addr_s.chars().all(|c| c.is_ascii_hexdigit()) || !val_s.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let addr = u32::from_str_radix(addr_s, 16).ok()?;
        let val = u32::from_str_radix(val_s, 16).ok()?;
        let width_digits = if val > 0xFFFF { 8 } else if val > 0xFF { 4 } else { 2 };
        let width = width_digits / 2;
        writes.push(json!({
            "Space": game.default_space,
            "Address": format!("{addr:06X}"),
            "Value": format!("{val:0width_digits$X}"),
            "Width": width,
            "Type": "Set",
        }));
    }
    (!writes.is_empty()).then(|| json!({ "Kind": "RamPoke", "Description": desc, "Enabled": true, "Writes": writes }))
}

/// Follow-up worker action requested by `State::eclipse_act` for `tools/cheats.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActFollowup {
    None,
    ToggleDownload,
    PrunePreview,
}

/// Converts Galaxia `CheatFile` entries into the lowercase integer schema `emusen_cheats_write` expects.
pub fn entries_to_cht_write_request(entries: &[Value]) -> Result<Value, String> {
    let mut out = Vec::with_capacity(entries.len());
    for (idx, entry) in entries.iter().enumerate() {
        let desc = entry["Description"].as_str().unwrap_or("").to_owned();
        let enabled = entry["Enabled"].as_bool().unwrap_or(false);
        let kind = if entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch")) {
            "RomPatch"
        } else {
            "RamPoke"
        };
        let flat_fallback = [entry.clone()];
        let writes_in: &[Value] = match entry["Writes"].as_array() {
            Some(arr) if !arr.is_empty() => arr.as_slice(),
            _ if entry.get("Address").is_some() || entry.get("Value").is_some() => &flat_fallback,
            _ => continue,
        };
        let mut writes = Vec::with_capacity(writes_in.len());
        for w in writes_in {
            let parse_hex_i64 = |field: &str, default: i64| -> Result<i64, String> {
                match &w[field] {
                    Value::Number(n) => n.as_i64().ok_or_else(|| format!("cheat #{idx} {field} out of range")),
                    Value::String(s) => {
                        let clean = s.trim().trim_start_matches("0x").trim_start_matches("0X").trim_start_matches('$');
                        if clean.is_empty() {
                            Ok(default)
                        } else {
                            i64::from_str_radix(clean, 16).map_err(|e| format!("cheat #{idx} invalid hex {field} '{s}': {e}"))
                        }
                    }
                    _ => Ok(default),
                }
            };
            let op_idx: i64 = match &w["Type"] {
                Value::Number(n) => n.as_i64().filter(|v| (0..=6).contains(v)).ok_or_else(|| format!("cheat #{idx} unsupported write Type '{n}'"))?,
                Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                    "" | "set" | "0" => 0,
                    "increase" | "1" => 1,
                    "decrease" | "2" => 2,
                    "ifequal" | "3" => 3,
                    "ifnotequal" | "4" => 4,
                    "ifless" | "5" => 5,
                    "ifgreater" | "6" => 6,
                    other => return Err(format!("cheat #{idx} unsupported write Type '{other}'")),
                },
                _ => 0,
            };
            writes.push(json!({
                "space": w["Space"].as_str().filter(|s| !s.is_empty()).unwrap_or("CpuBus"),
                "address": parse_hex_i64("Address", 0)?,
                "value": parse_hex_i64("Value", 0)?,
                "width": w["Width"].as_i64().unwrap_or(1),
                "type": op_idx,
                "bit": w.get("BitPosition").or_else(|| w.get("Bit")).and_then(Value::as_i64),
                "big_endian": w["BigEndian"].as_bool().unwrap_or(false),
                "repeat": w["RepeatCount"].as_i64().or_else(|| w["Repeat"].as_i64()).unwrap_or(1),
                "repeat_address": parse_hex_i64("RepeatAddAddress", 0)?,
                "repeat_value": parse_hex_i64("RepeatAddValue", 0)?,
            }));
        }
        if !writes.is_empty() {
            out.push(json!({
                "desc": desc,
                "enabled": enabled,
                "kind": kind,
                "writes": writes,
            }));
        }
    }
    Ok(json!({ "cheats": out }))
}

/// Builds a two-choice `#14` Question with the safe cancel action focused at index 0.
pub fn two_choice_question(title: &str, sentences: &[&str], cancel_label: &str, accept_label: &str) -> Question {
    Question {
        title: title.to_owned(),
        sentences: sentences.iter().map(|s| (*s).to_owned()).collect(),
        caption: String::new(),
        choices: vec![cancel_label.to_owned(), accept_label.to_owned()],
        back: Some(0),
        picture: String::new(),
    }
}

fn game_pending_count(game: &EclipseGame) -> usize {
    let working = game.list.as_ref().map(List::entries).unwrap_or(&[]);
    let committed = game.committed_file["Cheats"].as_array().map_or(&[][..], Vec::as_slice);
    if working == committed {
        return 0;
    }
    let common = working.len().min(committed.len());
    let mut diff = working.len().abs_diff(committed.len());
    for i in 0..common {
        if working[i] != committed[i] {
            diff += 1;
        }
    }
    diff.max(1)
}

impl State {
    pub fn set_target(&mut self, game: &str, session_game: &str, master_on: bool) {
        let changed_req = self.requested_game != game;
        self.requested_game = game.to_owned();
        self.session_game = session_game.to_owned();
        self.committed_master = master_on;
        if !self.master_explicitly_toggled {
            self.working_master = master_on;
        }
        if changed_req {
            self.apply_requested_game();
        }
    }

    pub fn take_read(&mut self, mut read: EclipseRead, read_target: Option<String>) {
        // Preserve uncommitted working edits across background DB refreshes.
        if let Some(prev) = self.read.as_ref() {
            let mut dirty_lists: HashMap<String, List> = HashMap::new();
            for g in &prev.games {
                if game_pending_count(g) > 0 {
                    if let Some(list) = g.list.clone() {
                        dirty_lists.insert(g.path.clone(), list);
                    }
                }
            }
            if !dirty_lists.is_empty() {
                for g in &mut read.games {
                    if let Some(list) = dirty_lists.remove(&g.path) {
                        g.list = Some(list);
                    }
                }
            }
        }
        self.read_target = read_target.filter(|s| !s.is_empty());
        self.read = Some(read);
        self.apply_requested_game();
        self.clamp_focus();
    }

    pub fn ensure_current_cht(&mut self, source: &ClientSource) {
        let Some(read) = self.read.as_mut() else { return };
        if let Some(game) = read.games.get_mut(self.selected_game) {
            load_game_cht(source, &read.codecs, game);
        }
    }

    pub fn needs_refresh(&self) -> bool {
        let Some(read) = self.read.as_ref() else { return false };
        match self.read_target.as_deref() {
            Some(loaded) if !loaded.is_empty() => loaded != self.requested_game,
            _ => !self.requested_game.is_empty() && !read.games.iter().any(|g| g.path == self.requested_game),
        }
    }

    pub fn pending_count(&self) -> usize {
        let game_changes: usize = self.read.as_ref().map_or(0, |r| r.games.iter().map(game_pending_count).sum());
        game_changes + usize::from(self.working_master != self.committed_master)
    }

    pub fn pending_apply(&self) -> bool {
        self.pending_count() > 0
    }

    fn system_ids(&self) -> Vec<(String, String, usize)> {
        let mut system_counts: Vec<(String, String, usize)> = Vec::new();
        if let Some(read) = self.read.as_ref() {
            for g in &read.games {
                if let Some(entry) = system_counts.iter_mut().find(|(id, _, _)| id == &g.console_id) {
                    entry.2 += 1;
                } else {
                    system_counts.push((g.console_id.clone(), g.console_name.clone(), 1));
                }
            }
        }
        system_counts
    }

    fn filtered_game_indices(&self) -> Vec<usize> {
        let Some(read) = self.read.as_ref() else { return Vec::new() };
        read.games
            .iter()
            .enumerate()
            .filter(|(_, g)| self.system_filter.is_empty() || g.console_id.eq_ignore_ascii_case(&self.system_filter))
            .map(|(i, _)| i)
            .collect()
    }

    fn sync_rail_cursors(&mut self) {
        let systems = self.system_ids();
        self.sys_rail_cursor = if self.system_filter.is_empty() {
            0
        } else {
            systems.iter().position(|(id, _, _)| id.eq_ignore_ascii_case(&self.system_filter)).map_or(0, |i| i + 1)
        };
        let filtered = self.filtered_game_indices();
        self.game_rail_cursor = filtered.iter().position(|&gi| gi == self.selected_game).unwrap_or(0);
    }

    fn apply_requested_game(&mut self) {
        let Some(read) = self.read.as_ref() else { return };
        if read.games.is_empty() {
            self.selected_game = 0;
            self.selected_game_path.clear();
            self.focused_orig_index = None;
            self.sync_rail_cursors();
            return;
        }
        let next_idx = if !self.requested_game.is_empty() {
            read.games.iter().position(|g| g.path == self.requested_game).unwrap_or(0)
        } else if !self.selected_game_path.is_empty() {
            read.games.iter().position(|g| g.path == self.selected_game_path).unwrap_or(0)
        } else {
            read.games
                .iter()
                .position(|g| g.list.as_ref().is_some_and(|l| !l.entries().is_empty()))
                .or_else(|| read.games.iter().position(|g| g.db_file.is_some()))
                .unwrap_or(0)
        };
        self.selected_game_path = read.games[next_idx].path.clone();
        if next_idx != self.selected_game {
            self.selected_game = next_idx;
            self.focused_orig_index = None;
            self.browse_open = false;
            self.editor_open = false;
        }
        self.sync_rail_cursors();
    }

    fn current_game(&self) -> Option<&EclipseGame> {
        self.read.as_ref()?.games.get(self.selected_game)
    }

    fn current_game_mut(&mut self) -> Option<&mut EclipseGame> {
        self.read.as_mut()?.games.get_mut(self.selected_game)
    }

    fn sorted_groups(&self) -> (Vec<ResolvedCheat>, Vec<ResolvedCheat>, Vec<usize>, usize, usize, usize, usize) {
        let Some(game) = self.current_game() else {
            return (Vec::new(), Vec::new(), Vec::new(), 0, 0, 0, 0);
        };
        let all = resolve_game_cheats(game);
        let total = all.len();
        let db_count = all.iter().filter(|c| c.from_db).count();
        let yours_count = all.iter().filter(|c| !c.from_db).count();
        let active_count = all.iter().filter(|c| c.on).count();

        let matches_filter = |c: &ResolvedCheat| match self.active_filter.as_str() {
            "database" => c.from_db,
            "yours" => !c.from_db,
            "active" => c.on,
            _ => true,
        };
        let sort_group = |mut items: Vec<ResolvedCheat>| {
            items.sort_by(|a, b| b.on.cmp(&a.on).then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())).then_with(|| a.orig_index.cmp(&b.orig_index)));
            items
        };
        let db_group = sort_group(all.iter().filter(|c| c.from_db && matches_filter(c)).cloned().collect());
        let yours_group = sort_group(all.iter().filter(|c| !c.from_db && matches_filter(c)).cloned().collect());
        let order: Vec<usize> = db_group.iter().chain(yours_group.iter()).map(|c| c.orig_index).collect();
        (db_group, yours_group, order, total, db_count, yours_count, active_count)
    }

    fn can_remove_focused(&self) -> bool {
        let Some(idx) = self.focused_orig_index else { return false };
        self.current_game().and_then(|g| g.list.as_ref()).is_some_and(|l| idx < l.entries().len())
    }

    fn enabled_mid_actions(&self) -> Vec<usize> {
        if self.current_game().is_none() {
            return Vec::new();
        }
        let (_, _, _, _, _, _, active_count) = self.sorted_groups();
        let mut out = vec![0, 1, 2, 3];
        if self.can_remove_focused() {
            out.push(4);
        }
        if active_count > 0 {
            out.push(5);
        }
        out
    }

    fn enabled_db_actions(&self, downloading: bool) -> Vec<usize> {
        let Some(read) = self.read.as_ref() else { return vec![1] };
        let has_browse = self.current_game().is_some_and(|g| !g.cht_entries.is_empty()) || !read.db_entries.is_empty();
        let mut out = Vec::new();
        if has_browse {
            out.push(0);
        }
        if !self.pruning {
            out.push(1);
        }
        if read.exists && !downloading && !self.pruning {
            out.push(2);
        }
        if out.is_empty() {
            out.push(1);
        }
        out
    }

    pub fn set_downloading(&mut self, downloading: bool) {
        if self.downloading != downloading {
            self.downloading = downloading;
            self.clamp_focus();
        }
    }

    fn clamp_focus(&mut self) {
        let (_, _, order, _, _, _, _) = self.sorted_groups();
        if let Some(cur) = self.focused_orig_index {
            if !order.contains(&cur) {
                self.focused_orig_index = order.first().copied();
            }
        } else {
            self.focused_orig_index = order.first().copied();
        }
        if self.current_game().is_none() {
            if !matches!(self.zone, Zone::DbActions) {
                self.zone = Zone::DbActions;
            }
        } else {
            if order.is_empty() && matches!(self.zone, Zone::Rows | Zone::InspectorActions) {
                self.zone = Zone::MiddleActions;
            }
            let mid = self.enabled_mid_actions();
            if !mid.contains(&self.mid_action_cursor) {
                self.mid_action_cursor = mid.first().copied().unwrap_or(0);
            }
        }
        let db_acts = self.enabled_db_actions(self.downloading);
        if !db_acts.contains(&self.db_action_cursor) {
            self.db_action_cursor = db_acts.first().copied().unwrap_or(1);
        }
        self.inspector_cursor = self.inspector_cursor.min(2);
        let sys_max = self.system_ids().len();
        self.sys_rail_cursor = self.sys_rail_cursor.min(sys_max);
        let game_max = self.filtered_game_indices().len().saturating_sub(1);
        self.game_rail_cursor = self.game_rail_cursor.min(game_max);
    }

    pub fn choose_filter(&mut self, key: &str) {
        if let Some(pos) = FILTER_SPECS.iter().position(|(k, _)| *k == key) {
            self.active_filter = key.to_owned();
            self.filter_cursor = pos;
            if self.sorted_groups().2.is_empty() {
                self.zone = Zone::Filters;
            }
            self.clamp_focus();
        }
    }

    pub fn step_filter(&mut self, delta: i32) {
        let idx = (FILTER_SPECS.iter().position(|(k, _)| *k == self.active_filter).unwrap_or(0) as i32 + delta).rem_euclid(FILTER_SPECS.len() as i32) as usize;
        let key = FILTER_SPECS[idx].0;
        self.choose_filter(key);
    }

    pub fn step_game(&mut self, delta: i32) {
        let len = self.read.as_ref().map_or(0, |r| r.games.len());
        if len <= 1 {
            return;
        }
        self.selected_game = (self.selected_game as i32 + delta).rem_euclid(len as i32) as usize;
        if let Some(p) = self.read.as_ref().and_then(|r| r.games.get(self.selected_game)).map(|g| g.path.clone()) {
            self.selected_game_path = p;
        }
        self.focused_orig_index = None;
        self.browse_open = false;
        self.editor_open = false;
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub fn focus_cheat_key(&mut self, key: &str) {
        if let Ok(idx) = key.parse::<usize>() {
            self.focused_orig_index = Some(idx);
            self.zone = Zone::Rows;
            self.clamp_focus();
        }
    }

    pub fn toggle_cheat(&mut self, _platform: &Platform, orig_index: usize) {
        let Some(game) = self.current_game_mut() else { return };
        let Some(list) = game.list.as_mut() else { return };
        let current = list.entries().get(orig_index).and_then(|e| e["Enabled"].as_bool()) == Some(true);
        if list.set(orig_index, !current) {
            self.status_note.clear();
        }
        self.focused_orig_index = Some(orig_index);
        self.clamp_focus();
    }

    pub fn toggle_master(&mut self) {
        self.working_master = !self.working_master;
        self.master_explicitly_toggled = true;
    }

    pub fn apply_cheats(&mut self, platform: &Platform) {
        let Some(read) = self.read.as_mut() else { return };
        let mut saved_selected = None;
        let mut saved_session = None;
        for (gi, game) in read.games.iter_mut().enumerate() {
            let dirty = game_pending_count(game) > 0;
            if !dirty && gi != self.selected_game {
                continue;
            }
            if let Some(list) = game.list.as_mut() {
                if dirty {
                    if let Err(why) = list.save(platform) {
                        self.status_note = format!("Could not save cheats for {}: {why}", game.title);
                        return;
                    }
                    game.committed_file = list.file.clone();
                }
                if !self.session_game.is_empty() && self.session_game == game.path {
                    saved_session = Some(game.path.clone());
                }
                if gi == self.selected_game {
                    saved_selected = Some(game.path.clone());
                }
            }
        }
        let selected_active = read
            .games
            .get(self.selected_game)
            .and_then(|g| g.list.as_ref())
            .map_or(0, |l| l.entries().iter().filter(|e| e["Enabled"].as_bool() == Some(true)).count());
        let selected_title = read.games.get(self.selected_game).map(|g| g.title.clone()).unwrap_or_default();
        let selected_path = read.games.get(self.selected_game).map(|g| g.path.clone()).unwrap_or_default();

        if !self.master_explicitly_toggled && !self.working_master && selected_active > 0 {
            self.working_master = true;
        }
        self.committed_master = self.working_master;
        self.master_explicitly_toggled = false;
        self.cheats_dirty_for = saved_session.or(saved_selected);
        self.master_dirty = Some(self.working_master);

        let is_live = !self.session_game.is_empty() && self.session_game == selected_path;
        self.status_note = if is_live {
            if !self.working_master {
                "Master cheat switch turned off in session.".to_owned()
            } else {
                format!("Applied {selected_active} active cheat(s) to {selected_title}.")
            }
        } else {
            format!("Saved {selected_active} active cheat(s) for {selected_title}.")
        };
    }

    pub fn discard_staged(&mut self) {
        if let Some(read) = self.read.as_mut() {
            for game in &mut read.games {
                if let Some(list) = game.list.as_mut() {
                    list.file = game.committed_file.clone();
                }
            }
        }
        self.working_master = self.committed_master;
        self.master_explicitly_toggled = false;
        self.clamp_focus();
    }

    pub fn file_dialog_spec(&self, host_action: &str) -> Option<FileDialogSpec> {
        let read = self.read.as_ref()?;
        let game = self.current_game()?;
        let folder = if !read.directory.is_empty() && Path::new(&read.directory).is_dir() {
            read.directory.clone()
        } else {
            String::new()
        };
        let filters = vec!["Libretro cheat files (*.cht)".to_owned(), "All files (*)".to_owned()];
        match host_action {
            CHEATS_SAVE_CHT_FILE => Some(FileDialogSpec {
                title: format!("Export .cht for {}", game.title),
                folder,
                filters,
                save_mode: true,
                default_suffix: "cht".to_owned(),
            }),
            CHEATS_LOAD_CHT_FILE => Some(FileDialogSpec {
                title: format!("Load .cht file for {}", game.title),
                folder,
                filters,
                save_mode: false,
                default_suffix: String::new(),
            }),
            _ => None,
        }
    }

    pub fn file_chosen(&mut self, platform: &Platform, host_action: &str, path: Option<&str>) {
        let Some(raw_path) = path.map(str::trim).filter(|p| !p.is_empty()) else { return };
        match host_action {
            CHEATS_SAVE_CHT_FILE => self.export_cht_to(platform, raw_path),
            CHEATS_LOAD_CHT_FILE => self.load_cht_from(platform, raw_path),
            _ => {}
        }
    }

    fn export_cht_to(&mut self, platform: &Platform, raw_path: &str) {
        let Some(game) = self.current_game() else { return };
        let entries: Vec<Value> = game.list.as_ref().map(|l| l.entries().to_vec()).unwrap_or_default();
        let req = match entries_to_cht_write_request(&entries) {
            Ok(r) => r,
            Err(why) => {
                self.status_note = format!("Could not prepare .cht export: {why}");
                return;
            }
        };
        let cht_text = match platform.cheats_write(&req) {
            Ok(text) => text,
            Err(why) => {
                self.status_note = format!("Could not build .cht file: {why}");
                return;
            }
        };
        let target = if Path::new(raw_path).extension().is_none() {
            format!("{raw_path}.cht")
        } else {
            raw_path.to_owned()
        };
        let target_path = Path::new(&target);
        if let Some(parent) = target_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp_path = target_path.with_extension("cht.tmp");
        let write_res = std::fs::write(&tmp_path, cht_text.as_bytes())
            .and_then(|()| std::fs::rename(&tmp_path, target_path))
            .or_else(|_| {
                let _ = std::fs::remove_file(&tmp_path);
                std::fs::write(target_path, cht_text.as_bytes())
            });
        match write_res {
            Ok(()) => {
                let mut saved_path = None;
                if let Some(game) = self.current_game_mut() {
                    if let Some(list) = game.list.as_ref() {
                        if let Err(why) = list.save(platform) {
                            self.status_note = format!("Exported .cht, but could not save cheat list: {why}");
                            return;
                        }
                        game.committed_file = list.file.clone();
                        saved_path = Some(game.path.clone());
                    }
                }
                if let Some(path) = saved_path {
                    self.cheats_dirty_for = Some(path);
                }
                let filename = target_path.file_name().and_then(|s| s.to_str()).unwrap_or(&target);
                self.status_note = format!("Saved list & exported {} cheat(s) to {filename}.", entries.len());
            }
            Err(why) => self.status_note = format!("Could not write .cht file: {why}"),
        }
    }

    fn load_cht_from(&mut self, platform: &Platform, raw_path: &str) {
        let Some(game_console_id) = self.current_game().map(|g| g.console_id.clone()) else { return };
        let Some(game_console_name) = self.current_game().map(|g| g.console_name.clone()) else { return };
        let parsed = match platform.cheats_parse(&json!({ "path": raw_path, "system": game_console_id })) {
            Ok(v) => v,
            Err(why) => {
                self.status_note = format!("Could not parse .cht file: {why}");
                return;
            }
        };
        let skipped = parsed["skipped"].as_u64().unwrap_or(0) + parsed["left_out"].as_u64().unwrap_or(0);
        let parsed_entries = parsed["file"]["Cheats"].as_array().cloned().unwrap_or_default();
        let filename = Path::new(raw_path).file_name().and_then(|s| s.to_str()).unwrap_or(raw_path).to_owned();
        let Some(game) = self.current_game_mut() else { return };
        let mut list = match take_or_open_list(game, platform) {
            Ok(l) => l,
            Err(why) => {
                self.status_note = why;
                return;
            }
        };
        let mut existing_sigs: Vec<(bool, Vec<(String, u32, u32, i32)>)> = list.entries().iter().map(|e| write_sig(e, &parse_writes(e))).collect();
        let mut added = 0usize;
        let mut last_idx = None;
        for entry in parsed_entries {
            let sig = write_sig(&entry, &parse_writes(&entry));
            if existing_sigs.iter().any(|s| *s == sig) {
                continue;
            }
            existing_sigs.push(sig);
            if let Some(arr) = list.file.get_mut("Cheats").and_then(Value::as_array_mut) {
                arr.push(entry);
                last_idx = Some(arr.len() - 1);
            } else {
                list.file = json!({ "Cheats": [entry] });
                last_idx = Some(0);
            }
            added += 1;
        }
        game.list = Some(list);
        if let Some(idx) = last_idx {
            self.focused_orig_index = Some(idx);
        }
        self.status_note = if added > 0 {
            let skip_note = if skipped > 0 { format!(" ({skipped} unsupported skipped)") } else { String::new() };
            format!("Loaded {added} cheat(s) from {filename}{skip_note} \u{00B7} Press Apply to commit.")
        } else if skipped > 0 {
            format!("No codes in {filename} could be decoded for {game_console_name} ({skipped} skipped).")
        } else {
            format!("All cheats in {filename} are already in your list.")
        };
        self.clamp_focus();
    }

    fn clear_browse_preview(&mut self) {
        self.browse_loaded_path.clear();
        self.browse_entries.clear();
        self.browse_checked.clear();
        self.browse_import_note.clear();
        self.browse_import_error = false;
        self.browse_cursor = 0;
    }

    pub fn open_browse(&mut self) {
        let (games_empty, cur_db_path, cur_entries) = {
            let Some(read) = self.read.as_ref() else { return };
            let cur = read.games.get(self.selected_game);
            let has_local_cht = cur.is_some_and(|g| !g.cht_entries.is_empty());
            if read.db_entries.is_empty() && !has_local_cht {
                return;
            }
            (
                read.games.is_empty(),
                cur.and_then(|g| g.db_file.as_ref().map(|(_, _, p)| p.clone())),
                cur.map(|g| g.cht_entries.clone()).unwrap_or_default(),
            )
        };
        self.browse_open = true;
        self.browse_typing = false;
        self.browse_mode_cursor = 0;
        self.browse_sys_cursor = 0;
        self.browse_system.clear();
        self.browse_matched_only = false;
        self.browse_query.clear();
        self.clear_browse_preview();
        self.browse_target_game_idx = if games_empty { None } else { Some(self.selected_game) };
        let visible = self.browse_visible_indices();
        if let Some(cur_path) = cur_db_path {
            let file_idx = self.read.as_ref().and_then(|r| r.db_entries.iter().position(|(_, _, p)| *p == cur_path));
            self.browse_file_idx = file_idx;
            self.browse_file_cursor = file_idx.and_then(|i| visible.iter().position(|&v| v == i)).unwrap_or(0);
            self.browse_entries = cur_entries;
            self.browse_loaded_path = cur_path;
            self.browse_zone = if self.browse_entries.is_empty() { BrowseZone::Files } else { BrowseZone::Entries };
        } else {
            self.browse_file_idx = visible.first().copied();
            self.browse_file_cursor = 0;
            self.browse_zone = BrowseZone::Files;
        }
        self.browse_checked = (0..self.browse_entries.len()).collect();
    }

    pub fn ensure_browse_preview(&mut self, source: &ClientSource) {
        if !self.browse_open {
            return;
        }
        let Some(read) = self.read.as_ref() else {
            self.clear_browse_preview();
            return;
        };
        let Some(idx) = self.browse_file_idx else {
            self.clear_browse_preview();
            return;
        };
        let Some((sys_folder, _, cht_path)) = read.db_entries.get(idx).cloned() else {
            self.clear_browse_preview();
            return;
        };
        if self.browse_loaded_path == cht_path {
            return;
        }
        let cur_game = read.games.get(self.selected_game);
        let console_id = read
            .db_systems
            .iter()
            .find(|s| s.folder.eq_ignore_ascii_case(&sys_folder))
            .map(|s| s.console_id.clone())
            .filter(|id| !id.is_empty())
            .or_else(|| cur_game.map(|g| g.console_id.clone()))
            .unwrap_or_default();
        self.browse_target_game_idx = if let Some(matched) = read.db_game_matches.get(idx).copied().flatten() {
            Some(matched)
        } else if !console_id.is_empty() {
            read.games.iter().position(|g| g.console_id == console_id)
        } else {
            None
        };
        if let Some(g) = cur_game.filter(|g| g.db_file.as_ref().is_some_and(|(_, _, p)| *p == cht_path) && g.cht_loaded) {
            self.browse_entries = g.cht_entries.clone();
            self.browse_loaded_path = cht_path;
            self.browse_checked = (0..self.browse_entries.len()).collect();
            self.browse_import_note.clear();
            self.browse_import_error = false;
            self.browse_cursor = 0;
            return;
        }
        match load_cht_entries_res(&source.platform, &source.runtime, &console_id, &cht_path, &read.codecs) {
            Ok(entries) => {
                self.browse_entries = entries;
                self.browse_loaded_path = cht_path;
                self.browse_checked = (0..self.browse_entries.len()).collect();
                self.browse_import_note.clear();
                self.browse_import_error = false;
                self.browse_cursor = 0;
            }
            Err(why) => {
                self.clear_browse_preview();
                self.browse_loaded_path = cht_path;
                self.browse_import_note = why;
                self.browse_import_error = true;
            }
        }
    }

    pub fn browse_visible_indices(&self) -> Vec<usize> {
        let Some(read) = self.read.as_ref() else { return Vec::new() };
        let q = self.browse_query.trim();
        let ql = q.to_ascii_lowercase();
        if self.browse_matched_only || read.db.is_none() {
            return (0..read.db_entries.len())
                .filter(|&i| {
                    let (sys, game, _) = &read.db_entries[i];
                    (!self.browse_matched_only || read.db_game_matches.get(i).and_then(|m| *m).is_some())
                        && (self.browse_system.is_empty() || sys.eq_ignore_ascii_case(&self.browse_system))
                        && (ql.is_empty() || game.to_ascii_lowercase().contains(&ql))
                })
                .collect();
        }
        let handle = read.db.as_ref().unwrap();
        let query_res = if !q.is_empty() && self.browse_system.is_empty() {
            handle.0.query(&json!({ "op": "find", "text": q, "limit": 2000 }))
        } else if !self.browse_system.is_empty() {
            let mut req = json!({ "op": "games", "system": self.browse_system });
            if !q.is_empty() {
                req["filter"] = json!(q);
            }
            handle.0.query(&req)
        } else {
            return (0..read.db_entries.len()).collect();
        };
        match query_res {
            Ok(v) => serde_json::from_value(v).unwrap_or_default(),
            Err(_) => (0..read.db_entries.len())
                .filter(|&i| {
                    let (sys, game, _) = &read.db_entries[i];
                    (self.browse_system.is_empty() || sys.eq_ignore_ascii_case(&self.browse_system))
                        && (ql.is_empty() || game.to_ascii_lowercase().contains(&ql))
                })
                .collect(),
        }
    }

    pub fn open_add_editor(&mut self) {
        if self.current_game().is_none() {
            return;
        }
        self.editor_open = true;
        self.editor_edit_orig = None;
        self.editor_field = 0;
        self.editor_typing = false;
        self.editor_desc.clear();
        self.editor_code.clear();
        self.editor_error.clear();
    }

    pub fn open_edit_editor(&mut self, orig_index: usize) {
        let Some(game) = self.current_game() else { return };
        let resolved = resolve_game_cheats(game);
        let Some(cheat) = resolved.iter().find(|c| c.orig_index == orig_index) else { return };
        let edit_code = if cheat.from_db || cheat.writes.len() <= 1 {
            cheat.code.clone()
        } else {
            let entry = game.list.as_ref().and_then(|l| l.entries().get(orig_index));
            cheat
                .writes
                .iter()
                .map(|w| entry.map_or_else(|| cheat.code.clone(), |e| format_entry_code(e, &game.console_id, std::slice::from_ref(w))))
                .collect::<Vec<_>>()
                .join(" + ")
        };
        self.editor_open = true;
        self.editor_edit_orig = Some(orig_index);
        self.editor_field = 1;
        self.editor_typing = false;
        self.editor_desc = cheat.name.clone();
        self.editor_code = edit_code;
        self.editor_error.clear();
    }

    pub fn set_field(&mut self, field: i32, text: &str) {
        match field {
            0 => {
                self.editor_desc = text.to_owned();
                self.editor_error.clear();
            }
            1 => {
                self.editor_code = text.to_owned();
                self.editor_error.clear();
            }
            _ => {}
        }
    }

    pub fn select_system(&mut self, console_id: &str) {
        self.system_filter = console_id.trim().to_owned();
        if let Some(read) = self.read.as_ref() {
            if !self.system_filter.is_empty() {
                if let Some(idx) = read.games.iter().position(|g| g.console_id.eq_ignore_ascii_case(&self.system_filter)) {
                    self.selected_game = idx;
                    self.selected_game_path = read.games[idx].path.clone();
                    self.focused_orig_index = None;
                }
            }
        }
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub fn select_game(&mut self, path: &str) {
        let Some(idx) = self.read.as_ref().and_then(|r| r.games.iter().position(|g| g.path == path)) else { return };
        self.selected_game = idx;
        self.selected_game_path = path.to_owned();
        self.focused_orig_index = None;
        self.browse_open = false;
        self.editor_open = false;
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub fn disable_all_cheats(&mut self, _platform: &Platform) {
        let Some(game) = self.current_game_mut() else { return };
        let Some(list) = game.list.as_mut() else { return };
        let mut changed = 0usize;
        let len = list.entries().len();
        for idx in 0..len {
            if list.entries()[idx]["Enabled"].as_bool() == Some(true) && list.set(idx, false) {
                changed += 1;
            }
        }
        if changed == 0 {
            self.status_note = "No active cheats to disable.".to_owned();
            return;
        }
        self.status_note = format!("Staged disabling {changed} cheat(s) \u{00B7} Press Apply to commit.");
        self.clamp_focus();
    }

    fn upsert_staged_entry(&mut self, platform: &Platform, target_orig: Option<usize>, entry: Value) -> Result<usize, String> {
        let game = self.current_game_mut().ok_or_else(|| "No game selected.".to_owned())?;
        let mut list = take_or_open_list(game, platform)?;
        let arr = match list.file.get_mut("Cheats").and_then(Value::as_array_mut) {
            Some(a) => a,
            None => {
                list.file = json!({ "Cheats": [] });
                list.file.get_mut("Cheats").and_then(Value::as_array_mut).unwrap()
            }
        };
        let saved_idx = match target_orig {
            Some(idx) if idx < arr.len() => {
                let keep_on = arr[idx]["Enabled"].as_bool() == Some(true);
                let mut updated = entry;
                if let Some(obj) = updated.as_object_mut() {
                    obj.insert("Enabled".into(), Value::Bool(keep_on));
                }
                arr[idx] = updated;
                idx
            }
            _ => {
                arr.push(entry);
                arr.len() - 1
            }
        };
        game.list = Some(list);
        Ok(saved_idx)
    }

    pub fn duplicate_focused_cheat(&mut self, platform: &Platform) {
        let Some(orig_idx) = self.focused_orig_index else { return };
        let Some(game) = self.current_game_mut() else { return };
        let mut list = match take_or_open_list(game, platform) {
            Ok(l) => l,
            Err(why) => {
                self.status_note = why;
                return;
            }
        };
        let Some(mut dup) = list.entries().get(orig_idx).cloned() else {
            game.list = Some(list);
            return;
        };
        if let Some(obj) = dup.as_object_mut() {
            let desc = obj.get("Description").and_then(Value::as_str).unwrap_or("Cheat");
            obj.insert("Description".into(), Value::String(format!("{desc} (Copy)")));
            obj.insert("Enabled".into(), Value::Bool(false));
        }
        let new_idx = if let Some(arr) = list.file.get_mut("Cheats").and_then(Value::as_array_mut) {
            arr.push(dup);
            arr.len() - 1
        } else {
            game.list = Some(list);
            return;
        };
        game.list = Some(list);
        self.focused_orig_index = Some(new_idx);
        self.status_note = "Staged duplicate cheat \u{00B7} Press Apply to commit.".to_owned();
        self.clamp_focus();
    }

    pub fn submit_editor(&mut self, platform: &Platform) {
        let Some(game_clone) = self.current_game().cloned() else { return };
        let desc = self.editor_desc.trim().to_owned();
        let entry = match parse_user_cheat(platform, &game_clone, &desc, &self.editor_code) {
            Ok(e) => e,
            Err(why) => {
                self.editor_error = why;
                return;
            }
        };
        let edit_orig = self.editor_edit_orig;
        match self.upsert_staged_entry(platform, edit_orig, entry) {
            Ok(target_idx) => {
                self.editor_open = false;
                self.editor_typing = false;
                self.editor_error.clear();
                self.focused_orig_index = Some(target_idx);
                self.zone = Zone::Rows;
                self.status_note = format!("Staged '{desc}' \u{00B7} Press Apply to commit.");
                self.clamp_focus();
            }
            Err(why) => self.editor_error = why,
        }
    }

    pub fn import_cht_entry(&mut self, platform: &Platform, cht_idx: usize) {
        let Some(cht) = self.browse_entries.get(cht_idx).cloned() else { return };
        let Some(target_idx) = self.browse_target_game_idx else {
            self.browse_import_note = "No matching library game to import into.".to_owned();
            self.browse_import_error = true;
            return;
        };
        let Some(game) = self.read.as_mut().and_then(|r| r.games.get_mut(target_idx)) else {
            self.browse_import_note = "No matching library game to import into.".to_owned();
            self.browse_import_error = true;
            return;
        };
        let target_title = game.title.clone();
        let resolved = resolve_game_cheats(game);
        let cht_writes = parse_writes(&cht.entry);
        let cht_sig = write_sig(&cht.entry, &cht_writes);
        if let Some(existing) = resolved.iter().find(|r| {
            game.list.as_ref().is_some_and(|l| write_sig(&l.entries()[r.orig_index], &r.writes) == cht_sig)
                || r.name.eq_ignore_ascii_case(&cht.description)
        }) {
            let idx = existing.orig_index;
            let path = game.path.clone();
            self.selected_game = target_idx;
            self.selected_game_path = path;
            self.toggle_cheat(platform, idx);
            self.browse_import_note = format!("Already in {target_title}; staged toggle \u{00B7} Press Apply to commit.");
            self.browse_import_error = false;
            return;
        }
        let mut list = match take_or_open_list(game, platform) {
            Ok(l) => l,
            Err(why) => {
                self.browse_import_note = why;
                self.browse_import_error = true;
                return;
            }
        };
        let new_idx = push_enabled_cheat(&mut list, cht.entry);
        let path = game.path.clone();
        game.list = Some(list);
        self.selected_game = target_idx;
        self.selected_game_path = path;
        self.focused_orig_index = Some(new_idx);
        self.browse_import_note = format!("Imported 1 cheat into {target_title} \u{00B7} Press Apply to commit.");
        self.browse_import_error = false;
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub fn import_browse_entries(&mut self, platform: &Platform, selected_only: bool) {
        if self.browse_entries.is_empty() {
            return;
        }
        if selected_only && self.browse_checked.is_empty() {
            self.browse_import_note = "Select at least one cheat to import.".to_owned();
            self.browse_import_error = true;
            return;
        }
        let Some(target_idx) = self.browse_target_game_idx else {
            self.browse_import_note = "No matching library game to import into.".to_owned();
            self.browse_import_error = true;
            return;
        };
        let entries = self.browse_entries.clone();
        let Some(game) = self.read.as_mut().and_then(|r| r.games.get_mut(target_idx)) else {
            self.browse_import_note = "No matching library game to import into.".to_owned();
            self.browse_import_error = true;
            return;
        };
        let mut list = match take_or_open_list(game, platform) {
            Ok(l) => l,
            Err(why) => {
                self.browse_import_note = why;
                self.browse_import_error = true;
                return;
            }
        };
        let mut existing_sigs: Vec<((bool, Vec<(String, u32, u32, i32)>), String)> = list
            .entries()
            .iter()
            .map(|e| (write_sig(e, &parse_writes(e)), e["Description"].as_str().unwrap_or_default().to_ascii_lowercase()))
            .collect();
        let mut added = 0usize;
        for (i, cht) in entries.into_iter().enumerate() {
            if selected_only && !self.browse_checked.contains(&i) {
                continue;
            }
            let sig = write_sig(&cht.entry, &parse_writes(&cht.entry));
            let desc_l = cht.description.trim().to_ascii_lowercase();
            if existing_sigs.iter().any(|(s, d)| *s == sig || *d == desc_l) {
                continue;
            }
            existing_sigs.push((sig, desc_l));
            let _ = push_enabled_cheat(&mut list, cht.entry);
            added += 1;
        }
        let path = game.path.clone();
        let title = game.title.clone();
        game.list = Some(list);
        self.selected_game = target_idx;
        self.selected_game_path = path;
        self.browse_import_note = if added == 0 {
            format!("All selected cheats already in {title}.")
        } else {
            format!("Imported {} into {title} \u{00B7} Press Apply to commit.", crate::words::counted(added, "cheat", "cheats"))
        };
        self.browse_import_error = false;
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub fn remove_cheat(&mut self, _platform: &Platform, orig_index: usize) {
        let name = resolve_game_cheats_name(self.current_game(), orig_index);
        let Some(game) = self.current_game_mut() else { return };
        let Some(list) = game.list.as_mut() else { return };
        let Some(arr) = list.file.get_mut("Cheats").and_then(Value::as_array_mut) else { return };
        if orig_index >= arr.len() {
            return;
        }
        arr.remove(orig_index);
        self.status_note = format!("Removed \"{name}\" \u{00B7} Press Apply to commit.");
        self.focused_orig_index = None;
        self.clamp_focus();
    }

    pub fn navigate(&mut self, dir: &str) -> Effect {
        if self.browse_open {
            if self.browse_typing {
                return Effect::Done;
            }
            let sys_len = self.read.as_ref().map_or(1, |r| r.db_systems.len() + 1);
            let files_len = self.browse_visible_indices().len();
            let entries_len = self.browse_entries.len();
            let multi_games = self.read.as_ref().is_some_and(|r| r.games.len() > 1);
            match dir {
                "up" => match self.browse_zone {
                    BrowseZone::Systems => {
                        if self.browse_sys_cursor > 0 {
                            self.browse_sys_cursor -= 1;
                        } else {
                            self.browse_zone = BrowseZone::Mode;
                        }
                    }
                    BrowseZone::Files => {
                        if self.browse_file_cursor > 0 {
                            self.browse_file_cursor -= 1;
                        } else {
                            self.browse_zone = BrowseZone::Mode;
                        }
                    }
                    BrowseZone::Entries => {
                        if self.browse_cursor > 0 {
                            self.browse_cursor -= 1;
                        } else {
                            self.browse_zone = BrowseZone::SelectAll;
                        }
                    }
                    BrowseZone::Target | BrowseZone::SelectAll => self.browse_zone = BrowseZone::Search,
                    BrowseZone::ImportSelected | BrowseZone::ImportAll => {
                        self.browse_zone = if entries_len > 0 { BrowseZone::Entries } else { BrowseZone::SelectAll };
                    }
                    BrowseZone::Mode | BrowseZone::Search | BrowseZone::Close => {}
                },
                "down" => match self.browse_zone {
                    BrowseZone::Mode => self.browse_zone = BrowseZone::Systems,
                    BrowseZone::Search => {
                        self.browse_zone = if files_len > 0 {
                            BrowseZone::Files
                        } else if multi_games {
                            BrowseZone::Target
                        } else if entries_len > 0 {
                            BrowseZone::SelectAll
                        } else {
                            BrowseZone::Systems
                        };
                    }
                    BrowseZone::Close => {
                        self.browse_zone = if entries_len > 0 {
                            BrowseZone::SelectAll
                        } else if files_len > 0 {
                            BrowseZone::Files
                        } else {
                            BrowseZone::Systems
                        };
                    }
                    BrowseZone::Systems => {
                        if self.browse_sys_cursor + 1 < sys_len {
                            self.browse_sys_cursor += 1;
                        }
                    }
                    BrowseZone::Files => {
                        if self.browse_file_cursor + 1 < files_len {
                            self.browse_file_cursor += 1;
                        }
                    }
                    BrowseZone::Target | BrowseZone::SelectAll => {
                        self.browse_zone = if entries_len > 0 {
                            BrowseZone::Entries
                        } else if files_len > 0 {
                            BrowseZone::Files
                        } else {
                            BrowseZone::Systems
                        };
                    }
                    BrowseZone::Entries => {
                        if self.browse_cursor + 1 < entries_len {
                            self.browse_cursor += 1;
                        } else {
                            self.browse_zone = BrowseZone::ImportSelected;
                        }
                    }
                    BrowseZone::ImportSelected | BrowseZone::ImportAll => {}
                },
                "left" => match self.browse_zone {
                    BrowseZone::Mode => {
                        if self.browse_mode_cursor > 0 {
                            self.browse_mode_cursor -= 1;
                        }
                    }
                    BrowseZone::Search => self.browse_zone = BrowseZone::Mode,
                    BrowseZone::Close => self.browse_zone = BrowseZone::Search,
                    BrowseZone::Files => self.browse_zone = BrowseZone::Systems,
                    BrowseZone::Entries => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Systems },
                    BrowseZone::Target => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Systems },
                    BrowseZone::SelectAll => {
                        self.browse_zone = if multi_games {
                            BrowseZone::Target
                        } else if files_len > 0 {
                            BrowseZone::Files
                        } else {
                            BrowseZone::Systems
                        };
                    }
                    BrowseZone::ImportSelected => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Systems },
                    BrowseZone::ImportAll => self.browse_zone = BrowseZone::ImportSelected,
                    BrowseZone::Systems => {}
                },
                "right" => match self.browse_zone {
                    BrowseZone::Systems => {
                        self.browse_zone = if files_len > 0 {
                            BrowseZone::Files
                        } else if entries_len > 0 {
                            BrowseZone::Entries
                        } else {
                            BrowseZone::Mode
                        };
                    }
                    BrowseZone::Files => {
                        self.browse_zone = if entries_len > 0 {
                            BrowseZone::Entries
                        } else if multi_games {
                            BrowseZone::Target
                        } else {
                            BrowseZone::Close
                        };
                    }
                    BrowseZone::Mode => {
                        if self.browse_mode_cursor == 0 {
                            self.browse_mode_cursor = 1;
                        } else {
                            self.browse_zone = BrowseZone::Search;
                        }
                    }
                    BrowseZone::Search => self.browse_zone = BrowseZone::Close,
                    BrowseZone::Target => self.browse_zone = BrowseZone::SelectAll,
                    BrowseZone::ImportSelected => self.browse_zone = BrowseZone::ImportAll,
                    BrowseZone::Close | BrowseZone::SelectAll | BrowseZone::Entries | BrowseZone::ImportAll => {}
                },
                _ => {}
            }
            return Effect::Done;
        }
        if self.editor_open {
            if !self.editor_typing {
                match (self.editor_field, dir) {
                    (0, "down" | "right") => self.editor_field = 1,
                    (1, "up" | "left") => self.editor_field = 0,
                    (1, "down") => self.editor_field = 2,
                    (2, "up") | (3, "up") => self.editor_field = 1,
                    (2, "right") => self.editor_field = 3,
                    (3, "left") => self.editor_field = 2,
                    _ => {}
                }
            }
            return Effect::Done;
        }
        let (_, _, order, _, _, _, _) = self.sorted_groups();
        let has_game = self.current_game().is_some();
        let has_cheat = self.focused_orig_index.is_some();
        let sys_len = self.system_ids().len() + 1;
        let filtered_games = self.filtered_game_indices();
        let games_len = filtered_games.len();
        let mid_enabled = self.enabled_mid_actions();
        let db_enabled = self.enabled_db_actions(self.downloading);
        match dir {
            "up" => match self.zone {
                Zone::SystemRail => {
                    if self.sys_rail_cursor > 0 {
                        self.sys_rail_cursor -= 1;
                    } else if has_game {
                        self.zone = Zone::LiveSearch;
                    }
                }
                Zone::GameRail => {
                    if self.game_rail_cursor > 0 {
                        self.game_rail_cursor -= 1;
                        self.select_game_at_rail_cursor(&filtered_games);
                    } else {
                        self.zone = Zone::SystemRail;
                        self.sys_rail_cursor = sys_len.saturating_sub(1);
                    }
                }
                Zone::Filters => self.zone = Zone::LiveSearch,
                Zone::Rows => {
                    let pos = self.focused_orig_index.and_then(|k| order.iter().position(|&x| x == k)).unwrap_or(0);
                    if pos > 0 {
                        self.focused_orig_index = Some(order[pos - 1]);
                    } else {
                        self.zone = Zone::Filters;
                    }
                }
                Zone::MiddleActions => {
                    if let Some(&last) = order.last() {
                        self.focused_orig_index = Some(last);
                        self.zone = Zone::Rows;
                    } else {
                        self.zone = Zone::Filters;
                    }
                }
                Zone::LiveSearch => {}
                Zone::Master => self.zone = Zone::LiveSearch,
                Zone::InspectorActions => self.zone = Zone::Master,
                Zone::DbActions => {
                    if has_cheat {
                        self.zone = Zone::InspectorActions;
                    } else if has_game {
                        self.zone = Zone::Master;
                    }
                }
                Zone::AddCard => {
                    self.zone = Zone::DbActions;
                    if !db_enabled.contains(&self.db_action_cursor) {
                        self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                    }
                }
            },
            "down" => match self.zone {
                Zone::SystemRail => {
                    if self.sys_rail_cursor + 1 < sys_len {
                        self.sys_rail_cursor += 1;
                    } else if games_len > 0 {
                        self.zone = Zone::GameRail;
                        self.game_rail_cursor = self.game_rail_cursor.min(games_len - 1);
                    }
                }
                Zone::GameRail => {
                    if self.game_rail_cursor + 1 < games_len {
                        self.game_rail_cursor += 1;
                        self.select_game_at_rail_cursor(&filtered_games);
                    }
                }
                Zone::Filters => {
                    if let Some(first) = order.first().copied() {
                        self.focused_orig_index = Some(first);
                        self.zone = Zone::Rows;
                    } else if has_game {
                        self.zone = Zone::MiddleActions;
                        self.mid_action_cursor = mid_enabled.first().copied().unwrap_or(0);
                    }
                }
                Zone::Rows => {
                    let pos = self.focused_orig_index.and_then(|k| order.iter().position(|&x| x == k)).unwrap_or(0);
                    if pos + 1 < order.len() {
                        self.focused_orig_index = Some(order[pos + 1]);
                    } else {
                        self.zone = Zone::MiddleActions;
                        self.mid_action_cursor = mid_enabled.first().copied().unwrap_or(0);
                    }
                }
                Zone::MiddleActions => {}
                Zone::LiveSearch => {
                    self.zone = if has_game { Zone::Master } else { Zone::DbActions };
                }
                Zone::Master => {
                    if has_cheat {
                        self.zone = Zone::InspectorActions;
                        self.inspector_cursor = 0;
                    } else {
                        self.zone = Zone::DbActions;
                        self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                    }
                }
                Zone::InspectorActions => {
                    self.zone = Zone::DbActions;
                    self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                }
                Zone::DbActions => {
                    if has_game {
                        self.zone = Zone::AddCard;
                    }
                }
                Zone::AddCard => {}
            },
            "left" => match self.zone {
                Zone::SystemRail | Zone::GameRail => {}
                Zone::Filters => {
                    if self.filter_cursor > 0 {
                        self.filter_cursor -= 1;
                    } else {
                        self.zone = Zone::SystemRail;
                    }
                }
                Zone::Rows => {
                    self.zone = if games_len > 0 { Zone::GameRail } else { Zone::SystemRail };
                }
                Zone::MiddleActions => {
                    let pos = mid_enabled.iter().position(|&c| c == self.mid_action_cursor).unwrap_or(0);
                    if pos > 0 {
                        self.mid_action_cursor = mid_enabled[pos - 1];
                    } else {
                        self.zone = if games_len > 0 { Zone::GameRail } else { Zone::SystemRail };
                    }
                }
                Zone::LiveSearch => {
                    if has_game {
                        self.zone = Zone::Filters;
                    }
                }
                Zone::Master => {
                    self.zone = Zone::Filters;
                    self.filter_cursor = FILTER_SPECS.len() - 1;
                }
                Zone::InspectorActions => {
                    if self.inspector_cursor > 0 {
                        self.inspector_cursor -= 1;
                    } else {
                        self.zone = if !order.is_empty() { Zone::Rows } else { Zone::MiddleActions };
                    }
                }
                Zone::DbActions => {
                    let pos = db_enabled.iter().position(|&c| c == self.db_action_cursor).unwrap_or(0);
                    if pos > 0 {
                        self.db_action_cursor = db_enabled[pos - 1];
                    } else if !order.is_empty() {
                        self.zone = Zone::Rows;
                    } else if has_game {
                        self.zone = Zone::MiddleActions;
                    }
                }
                Zone::AddCard => {
                    self.zone = Zone::MiddleActions;
                    self.mid_action_cursor = mid_enabled.last().copied().unwrap_or(0);
                }
            },
            "right" => match self.zone {
                Zone::SystemRail => {
                    self.zone = if has_game { Zone::Filters } else { Zone::DbActions };
                }
                Zone::GameRail => {
                    if !order.is_empty() {
                        self.zone = Zone::Rows;
                    } else {
                        self.zone = Zone::MiddleActions;
                        self.mid_action_cursor = mid_enabled.first().copied().unwrap_or(0);
                    }
                }
                Zone::Filters => {
                    if self.filter_cursor + 1 < FILTER_SPECS.len() {
                        self.filter_cursor += 1;
                    } else {
                        self.zone = Zone::Master;
                    }
                }
                Zone::Rows => {
                    if has_cheat {
                        self.zone = Zone::InspectorActions;
                        self.inspector_cursor = 0;
                    } else {
                        self.zone = Zone::DbActions;
                        self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                    }
                }
                Zone::MiddleActions => {
                    let pos = mid_enabled.iter().position(|&c| c == self.mid_action_cursor).unwrap_or(0);
                    if pos + 1 < mid_enabled.len() {
                        self.mid_action_cursor = mid_enabled[pos + 1];
                    } else {
                        self.zone = Zone::DbActions;
                        self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                    }
                }
                Zone::InspectorActions => {
                    if self.inspector_cursor < 2 {
                        self.inspector_cursor += 1;
                    }
                }
                Zone::DbActions => {
                    let pos = db_enabled.iter().position(|&c| c == self.db_action_cursor).unwrap_or(0);
                    if pos + 1 < db_enabled.len() {
                        self.db_action_cursor = db_enabled[pos + 1];
                    }
                }
                Zone::LiveSearch | Zone::Master | Zone::AddCard => {}
            },
            _ => {}
        }
        Effect::Done
    }

    pub fn eclipse_act(&mut self, platform: &Platform, action: &str, key: Option<&str>, downloading: bool) -> (Effect, ActFollowup) {
        self.set_downloading(downloading);
        if action == ACT_ACK_LEAVE {
            self.leave_requested = false;
            return (Effect::Done, ActFollowup::None);
        }
        if action == "closeOverlay" {
            if self.browse_typing {
                self.browse_typing = false;
            } else if self.editor_typing {
                self.editor_typing = false;
            } else if self.editor_open {
                self.editor_open = false;
                self.editor_error.clear();
            } else if self.browse_open {
                self.browse_open = false;
            }
            return (Effect::Done, ActFollowup::None);
        }
        if self.browse_open {
            match action {
                "stopTyping" => self.browse_typing = false,
                "browseStartTyping" => {
                    self.browse_zone = BrowseZone::Search;
                    self.browse_typing = true;
                }
                ACT_TOGGLE | "activate" => {
                    if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()) {
                        self.browse_cursor = idx;
                        self.browse_zone = BrowseZone::Entries;
                        self.import_cht_entry(platform, idx);
                    } else {
                        match self.browse_zone {
                            BrowseZone::Systems => {
                                let folder = if self.browse_sys_cursor == 0 {
                                    String::new()
                                } else {
                                    self.read
                                        .as_ref()
                                        .and_then(|r| r.db_systems.get(self.browse_sys_cursor - 1))
                                        .map(|s| s.folder.clone())
                                        .unwrap_or_default()
                                };
                                self.browse_system = folder;
                                let vis = self.browse_visible_indices();
                                self.browse_file_idx = vis.first().copied();
                                self.browse_file_cursor = 0;
                                self.clear_browse_preview();
                            }
                            BrowseZone::Mode => {
                                self.browse_matched_only = self.browse_mode_cursor == 0;
                                let vis = self.browse_visible_indices();
                                self.browse_file_idx = vis.first().copied();
                                self.browse_file_cursor = 0;
                                self.clear_browse_preview();
                            }
                            BrowseZone::Search => {
                                self.browse_typing = true;
                            }
                            BrowseZone::Files => {
                                let vis = self.browse_visible_indices();
                                if let Some(&db_idx) = vis.get(self.browse_file_cursor) {
                                    self.browse_file_idx = Some(db_idx);
                                    self.clear_browse_preview();
                                }
                            }
                            BrowseZone::Target => {
                                let len = self.read.as_ref().map_or(0, |r| r.games.len());
                                if len > 0 {
                                    let cur = self.browse_target_game_idx.unwrap_or(self.selected_game);
                                    self.browse_target_game_idx = Some((cur + 1) % len);
                                }
                            }
                            BrowseZone::SelectAll => {
                                let total = self.browse_entries.len();
                                if self.browse_checked.len() == total {
                                    self.browse_checked.clear();
                                } else {
                                    self.browse_checked = (0..total).collect();
                                }
                            }
                            BrowseZone::Entries => {
                                self.import_cht_entry(platform, self.browse_cursor);
                            }
                            BrowseZone::ImportSelected => self.import_browse_entries(platform, true),
                            BrowseZone::ImportAll => self.import_browse_entries(platform, false),
                            BrowseZone::Close => self.browse_open = false,
                        }
                    }
                }
                ACT_MORE => {
                    let idx = key.and_then(|k| k.parse::<usize>().ok()).unwrap_or(self.browse_cursor);
                    if idx < self.browse_entries.len() && !self.browse_checked.remove(&idx) {
                        self.browse_checked.insert(idx);
                    }
                }
                "prevFilter" | "nextFilter" => {
                    self.browse_matched_only = !self.browse_matched_only;
                    self.browse_mode_cursor = usize::from(!self.browse_matched_only);
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "prevGame" | "nextGame" => {
                    let len = self.read.as_ref().map_or(0, |r| r.games.len());
                    if len > 0 {
                        let cur = self.browse_target_game_idx.unwrap_or(self.selected_game);
                        let delta = if action == "prevGame" { len - 1 } else { 1 };
                        self.browse_target_game_idx = Some((cur + delta) % len);
                    }
                }
                "browseSystem" => {
                    self.browse_system = key.unwrap_or_default().to_owned();
                    self.browse_sys_cursor = if self.browse_system.is_empty() {
                        0
                    } else {
                        self.read
                            .as_ref()
                            .and_then(|r| r.db_systems.iter().position(|s| s.folder.eq_ignore_ascii_case(&self.browse_system)))
                            .map_or(0, |p| p + 1)
                    };
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseModeMatched" => {
                    self.browse_matched_only = true;
                    self.browse_mode_cursor = 0;
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseModeAll" => {
                    self.browse_matched_only = false;
                    self.browse_mode_cursor = 1;
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseMatchedOnly" => {
                    self.browse_matched_only = key.is_some_and(|k| k == "1" || k == "true");
                    self.browse_mode_cursor = usize::from(!self.browse_matched_only);
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseSearch" => {
                    self.browse_query = key.unwrap_or_default().to_owned();
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseSelectFile" => {
                    if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()) {
                        self.browse_file_idx = Some(idx);
                        self.browse_file_cursor = self.browse_visible_indices().iter().position(|&v| v == idx).unwrap_or(0);
                        self.clear_browse_preview();
                    }
                }
                "browseToggleCheck" => {
                    let idx = key.and_then(|k| k.parse::<usize>().ok()).unwrap_or(self.browse_cursor);
                    if !self.browse_checked.remove(&idx) {
                        self.browse_checked.insert(idx);
                    }
                }
                "browseSelectAll" => {
                    let total = self.browse_entries.len();
                    if self.browse_checked.len() == total {
                        self.browse_checked.clear();
                    } else {
                        self.browse_checked = (0..total).collect();
                    }
                }
                "browseImportSelected" => self.import_browse_entries(platform, true),
                "browseImportAll" => self.import_browse_entries(platform, false),
                "browseNextTarget" => {
                    let len = self.read.as_ref().map_or(0, |r| r.games.len());
                    if len > 0 {
                        let cur = self.browse_target_game_idx.unwrap_or(self.selected_game);
                        self.browse_target_game_idx = Some((cur + 1) % len);
                    }
                }
                "browseTargetGame" => {
                    let len = self.read.as_ref().map_or(0, |r| r.games.len());
                    if len > 0 {
                        let cur = self.browse_target_game_idx.unwrap_or(self.selected_game);
                        let next = match key {
                            Some("-1") => (cur + len - 1) % len,
                            Some("1") => (cur + 1) % len,
                            Some(s) => s.parse::<usize>().ok().filter(|&i| i < len).unwrap_or(cur),
                            None => (cur + 1) % len,
                        };
                        self.browse_target_game_idx = Some(next);
                    }
                }
                _ => {}
            }
            return (Effect::Done, ActFollowup::None);
        }
        if self.editor_open {
            match action {
                "focusField" => {
                    if let Some(f) = key.and_then(|k| k.parse::<usize>().ok()) {
                        self.editor_field = f.min(3);
                        self.editor_typing = self.editor_field <= 1;
                    }
                }
                "focusField0" => {
                    self.editor_field = 0;
                    self.editor_typing = true;
                }
                "focusField1" => {
                    self.editor_field = 1;
                    self.editor_typing = true;
                }
                "stopTyping" => self.editor_typing = false,
                "saveEditor" => self.submit_editor(platform),
                "cancelEditor" => {
                    self.editor_open = false;
                    self.editor_typing = false;
                    self.editor_error.clear();
                }
                ACT_TOGGLE | "activate" => match self.editor_field {
                    0 | 1 => self.editor_typing = !self.editor_typing,
                    2 => self.submit_editor(platform),
                    _ => {
                        self.editor_open = false;
                        self.editor_typing = false;
                        self.editor_error.clear();
                    }
                },
                _ => {}
            }
            return (Effect::Done, ActFollowup::None);
        }

        let mut followup = ActFollowup::None;
        let eff = match action {
            ACT_MASTER => {
                self.toggle_master();
                Effect::Done
            }
            ACT_APPLY => {
                self.apply_cheats(platform);
                Effect::Done
            }
            ACT_LOAD_CHT => {
                if self.current_game().is_some() {
                    Effect::Host(CHEATS_LOAD_CHT_FILE.to_owned())
                } else {
                    Effect::Done
                }
            }
            ACT_SAVE_CHT => {
                if self.current_game().is_some() {
                    Effect::Host(CHEATS_SAVE_CHT_FILE.to_owned())
                } else {
                    Effect::Done
                }
            }
            ACT_BROWSE => {
                self.open_browse();
                Effect::Done
            }
            ACT_ADD => {
                self.open_add_editor();
                Effect::Done
            }
            ACT_UPDATE_DB => {
                followup = ActFollowup::ToggleDownload;
                Effect::Done
            }
            ACT_PRUNE_PREVIEW => {
                if self.read.as_ref().is_some_and(|r| r.exists) && !downloading && !self.pruning {
                    followup = ActFollowup::PrunePreview;
                }
                Effect::Done
            }
            ACT_BACK => {
                if self.pending_apply() {
                    Effect::Ask(
                        two_choice_question(
                            "Unapplied cheat changes",
                            &["Discard unapplied cheat changes and leave Cheats?"],
                            "Stay",
                            "Discard",
                        ),
                        ASK_DISCARD_BACK.to_owned(),
                    )
                } else {
                    self.leave_requested = true;
                    Effect::Done
                }
            }
            "prevFilter" => {
                self.step_filter(-1);
                Effect::Done
            }
            "nextFilter" => {
                self.step_filter(1);
                Effect::Done
            }
            "prevGame" => {
                self.step_game(-1);
                Effect::Done
            }
            "nextGame" => {
                self.step_game(1);
                Effect::Done
            }
            "chooseFilter" => {
                if let Some(k) = key {
                    self.choose_filter(k);
                }
                Effect::Done
            }
            ACT_MORE => {
                if matches!(self.zone, Zone::Rows | Zone::InspectorActions) {
                    if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()).or(self.focused_orig_index) {
                        self.open_edit_editor(idx);
                    } else {
                        self.open_add_editor();
                    }
                } else if self.current_game().is_some() {
                    self.open_add_editor();
                }
                Effect::Done
            }
            ACT_EDIT_ROW => {
                if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()).or(self.focused_orig_index) {
                    self.open_edit_editor(idx);
                }
                Effect::Done
            }
            ACT_REMOVE_ROW => {
                let target = key.and_then(|k| k.parse::<usize>().ok()).or(self.focused_orig_index);
                if let (Some(idx), Some(game)) = (target, self.current_game()) {
                    if game.list.as_ref().is_some_and(|l| idx < l.entries().len()) {
                        let name = resolve_game_cheats_name(Some(game), idx);
                        let msg = format!("Remove \"{name}\" from {}'s cheat list?", game.title);
                        Effect::Ask(two_choice_question("Remove Cheat?", &[&msg], "Cancel", "Remove"), format!("{ASK_REMOVE_PREFIX}{idx}"))
                    } else {
                        Effect::Done
                    }
                } else {
                    Effect::Done
                }
            }
            ACT_LIVE_SEARCH => {
                if let Some(g) = self.current_game() {
                    if !self.session_game.is_empty() && self.session_game == g.path {
                        Effect::Host(format!("cheatSearch:{}", g.path))
                    } else {
                        self.status_note = "Launch this game first to open Live Cheat Search.".to_owned();
                        Effect::Done
                    }
                } else {
                    Effect::Done
                }
            }
            ACT_DISABLE_ALL => {
                self.disable_all_cheats(platform);
                Effect::Done
            }
            ACT_SELECT_SYSTEM => {
                if let Some(k) = key {
                    self.select_system(k);
                }
                Effect::Done
            }
            ACT_SELECT_GAME => {
                if let Some(k) = key {
                    self.select_game(k);
                }
                Effect::Done
            }
            ACT_DUPLICATE => {
                self.duplicate_focused_cheat(platform);
                Effect::Done
            }
            ACT_TOGGLE | "activate" => {
                if let Some(k) = key {
                    if let Ok(idx) = k.parse::<usize>() {
                        self.toggle_cheat(platform, idx);
                        return (Effect::Done, ActFollowup::None);
                    }
                }
                match self.zone {
                    Zone::SystemRail => {
                        let sys_id = if self.sys_rail_cursor == 0 {
                            String::new()
                        } else {
                            self.system_ids().get(self.sys_rail_cursor - 1).map(|(id, _, _)| id.clone()).unwrap_or_default()
                        };
                        self.select_system(&sys_id);
                        self.zone = Zone::SystemRail;
                        Effect::Done
                    }
                    Zone::GameRail => {
                        let filtered = self.filtered_game_indices();
                        if let Some(&gi) = filtered.get(self.game_rail_cursor) {
                            if let Some(p) = self.read.as_ref().and_then(|r| r.games.get(gi)).map(|g| g.path.clone()) {
                                self.select_game(&p);
                                self.zone = Zone::GameRail;
                            }
                        }
                        Effect::Done
                    }
                    Zone::Filters => {
                        let fk = FILTER_SPECS[self.filter_cursor.min(FILTER_SPECS.len() - 1)].0;
                        self.choose_filter(fk);
                        Effect::Done
                    }
                    Zone::Rows => {
                        if let Some(idx) = self.focused_orig_index {
                            self.toggle_cheat(platform, idx);
                        }
                        Effect::Done
                    }
                    Zone::MiddleActions => match self.mid_action_cursor {
                        0 => {
                            self.apply_cheats(platform);
                            Effect::Done
                        }
                        1 => {
                            self.open_add_editor();
                            Effect::Done
                        }
                        2 => return self.eclipse_act(platform, ACT_LOAD_CHT, None, downloading),
                        3 => return self.eclipse_act(platform, ACT_SAVE_CHT, None, downloading),
                        4 => return self.eclipse_act(platform, ACT_REMOVE_ROW, None, downloading),
                        _ => {
                            self.disable_all_cheats(platform);
                            Effect::Done
                        }
                    },
                    Zone::LiveSearch => return self.eclipse_act(platform, ACT_LIVE_SEARCH, None, downloading),
                    Zone::Master => {
                        self.toggle_master();
                        Effect::Done
                    }
                    Zone::InspectorActions => match self.inspector_cursor {
                        0 => return self.eclipse_act(platform, ACT_EDIT_ROW, None, downloading),
                        1 => {
                            self.duplicate_focused_cheat(platform);
                            Effect::Done
                        }
                        _ => return self.eclipse_act(platform, ACT_REMOVE_ROW, None, downloading),
                    },
                    Zone::DbActions => match self.db_action_cursor {
                        0 => {
                            self.open_browse();
                            Effect::Done
                        }
                        1 => {
                            followup = ActFollowup::ToggleDownload;
                            Effect::Done
                        }
                        _ => {
                            if self.read.as_ref().is_some_and(|r| r.exists) && !downloading && !self.pruning {
                                followup = ActFollowup::PrunePreview;
                            }
                            Effect::Done
                        }
                    },
                    Zone::AddCard => {
                        self.open_add_editor();
                        Effect::Done
                    }
                }
            }
            _ => Effect::Done,
        };
        (eff, followup)
    }

    /// Handles `#14` Question confirmation responses; returns `true` when `ASK_PRUNE_DB` was confirmed.
    pub fn answer(&mut self, asked: &str, yes: bool, platform: &Platform) -> bool {
        if asked == ASK_PRUNE_DB {
            return yes;
        }
        if asked == ASK_DISCARD_BACK {
            if yes {
                self.discard_staged();
                self.leave_requested = true;
            }
            return false;
        }
        if let Some(rest) = asked.strip_prefix(ASK_REMOVE_PREFIX) {
            if yes {
                if let Ok(idx) = rest.parse::<usize>() {
                    self.remove_cheat(platform, idx);
                }
            }
        }
        false
    }

    pub fn projection(&self, downloading: bool) -> Value {
        let Some(read) = self.read.as_ref() else {
            return json!({
                "ready": false,
                "title": "Cheats",
                "trail": eclipse_trail(&["Tools", "Cheats"]),
                "eraseIcon": ERASE_ICON,
                "footerHelp": [],
            });
        };

        let db_badge = if self.pruning {
            "Pruning database\u{2026}"
        } else if downloading {
            "Downloading\u{2026}"
        } else if read.exists {
            "Libretro DB \u{00B7} CC BY-SA 4.0"
        } else {
            "Not Installed"
        };
        let update_label = if downloading {
            "Stop Download"
        } else if read.exists {
            "Update DB"
        } else {
            "Get Libretro DB"
        };

        let Some(game) = self.current_game() else {
            let db_copy = if let Some(err) = read.db_error.as_ref() {
                err.clone()
            } else if !read.exists {
                format!("No cheat database found at {}.", read.directory)
            } else {
                format!("Database holds {} files in {}.", grouped(read.files), read.directory)
            };
            let has_browse = !read.db_entries.is_empty();
            let ui_labels = ui_labels_json();
            let empty_inspector = json!({
                "empty": true,
                "hasCheat": false,
                "canRemove": false,
                "eyebrow": "FOCUSED CHEAT",
                "name": "No game selected",
                "stateTag": "",
                "stateActive": false,
                "code": "",
                "decoded": "",
                "sentence": "",
                "facts": [],
                "editLabel": "Edit Cheat",
                "duplicateLabel": "Duplicate",
                "removeLabel": "Remove",
            });
            let empty_db_card = json!({
                "title": "Local cheat database",
                "attributionTag": short_attribution(&read.attribution, read.exists),
                "dbBadge": db_badge,
                "meterPct": 0.0,
                "copy": db_copy,
                "showBrowse": has_browse,
                "browseLabel": "Browse DB",
                "updateLabel": update_label,
                "showPrune": read.exists,
                "canPrune": read.exists && !downloading && !self.pruning,
                "pruneLabel": "Prune DB",
                "downloading": downloading,
                "pruning": self.pruning,
                "statusNote": self.status_note,
            });
            let empty_add_card = json!({
                "pill": "VIEW",
                "title": "Add a cheat code\u{2026}",
                "copy": "Open a supported game to add codes.",
                "focused": false,
            });
            let mut out = json!({
                "ready": true,
                "hasGame": false,
                "trail": eclipse_trail(&["Tools", "Cheats"]),
                "gameTitle": "No cheat-capable games in library",
                "systemBadge": "",
                "cover": "",
                "coreText": "",
                "planet": -2,
                "listPathText": "",
                "dbMatchText": "",
                "activeSummary": "0 of 0 active",
                "appliedSub": "Add a supported ROM to manage cheats",
                "pendingCount": 0,
                "pendingApply": false,
                "applyLabel": "Apply",
                "canRemoveFocused": false,
                "leaveRequested": self.leave_requested,
                "masterOn": self.working_master,
                "masterLabel": if self.working_master { "Cheats on" } else { "Cheats off" },
                "masterFocused": false,
            });
            {
                let obj = out.as_object_mut().expect("object");
                self.insert_cursor_fields(obj);
                obj.insert("filters".into(), Value::Array(Vec::new()));
                obj.insert("systemFilters".into(), Value::Array(Vec::new()));
                obj.insert("gamesStrip".into(), Value::Array(Vec::new()));
                obj.insert("sortCaption".into(), Value::String(SORT_CAPTION.to_owned()));
                obj.insert("groups".into(), Value::Array(Vec::new()));
                obj.insert("ui".into(), ui_labels);
                obj.insert("inspector".into(), empty_inspector);
                obj.insert("dbCard".into(), empty_db_card);
                obj.insert("addCard".into(), empty_add_card);
                obj.insert("positionCounter".into(), Value::String("0 of 0".to_owned()));
                obj.insert("overlayOpen".into(), Value::Bool(self.browse_open));
                obj.insert("browseOpen".into(), Value::Bool(self.browse_open));
                obj.insert("editorOpen".into(), Value::Bool(false));
                obj.insert("percentSuffix".into(), Value::String("%".to_owned()));
                let lines = if self.browse_typing {
                    format!("stopTyping {:?}\n", UiButton::Back)
                } else if self.browse_open {
                    format!("closeOverlay {:?}\nprevFilter {:?}\nnextFilter {:?}\n", UiButton::Back, UiButton::PageUp, UiButton::PageDown)
                } else {
                    String::new()
                };
                obj.insert("actionLines".into(), Value::String(lines));
                obj.insert("eraseIcon".into(), Value::String(ERASE_ICON.to_owned()));
                obj.insert(
                    "footerHelp".into(),
                    json!([{ "button": UiButton::Back.index() as i32, "label": if self.browse_open { "Close" } else { "Back" }, "enabled": true }]),
                );
            }
            self.insert_browse_fields(read, None, &mut out);
            return out;
        };

        let (db_group, yours_group, order, total, db_count, yours_count, active_count) = self.sorted_groups();
        let all_resolved = resolve_game_cheats(game);
        let focused_orig = self.focused_orig_index.filter(|k| order.contains(k)).or_else(|| order.first().copied());
        let focused_pos = focused_orig.and_then(|k| order.iter().position(|&x| x == k));
        let is_live_session = !self.session_game.is_empty() && self.session_game == game.path;
        let pending_count = self.pending_count();
        let pending_apply = pending_count > 0;
        let apply_label = if pending_count > 0 {
            format!("Apply ({pending_count})")
        } else {
            "Apply".to_owned()
        };

        let trail = eclipse_trail(&["Consoles", &game.console_name, &game.title, "Cheats"]);
        let db_match_text = match &game.db_file {
            Some((_, name, _)) => format!("Database match: {name}.cht"),
            None => "Database: No match".to_owned(),
        };
        let active_summary = format!("{active_count} of {total} active");
        let applied_sub = if pending_apply {
            format!(
                "{pending_count} unapplied {} \u{00B7} Press Apply or [Y]",
                if pending_count == 1 { "change" } else { "changes" }
            )
        } else if !self.working_master {
            "Master switch OFF \u{00B7} Cheats muted".to_owned()
        } else if is_live_session {
            "Applied live to running session".to_owned()
        } else {
            "Saved \u{00B7} Armed for next launch".to_owned()
        };
        let filters: Vec<Value> = FILTER_SPECS
            .iter()
            .enumerate()
            .map(|(i, (k, label))| {
                let count = match *k {
                    "database" => db_count,
                    "yours" => yours_count,
                    "active" => active_count,
                    _ => total,
                };
                json!({
                    "key": k,
                    "label": label,
                    "count": count.to_string(),
                    "active": *k == self.active_filter,
                    "focused": self.zone == Zone::Filters && self.filter_cursor == i,
                    "objectName": format!("filterPill.{k}"),
                    "labelObjectName": format!("filterWords.{k}"),
                })
            })
            .collect();

        let mut vis_idx = 0usize;
        let mut to_row_json = |c: &ResolvedCheat| {
            let cur = vis_idx;
            vis_idx += 1;
            json!({
                "key": c.orig_index.to_string(),
                "origIndex": c.orig_index,
                "visualIndex": cur,
                "name": c.name,
                "desc": c.desc,
                "on": c.on,
                "isLiveRam": c.is_live_ram,
                "badge": c.badge,
                "code": c.code,
                "focused": self.zone == Zone::Rows && focused_orig == Some(c.orig_index),
                "objectName": format!("cheatRow.{cur}"),
                "bgObjectName": format!("cheatRowBg.{cur}"),
                "ringObjectName": format!("cheatRowRing.{cur}"),
            })
        };

        let mut groups = Vec::new();
        if !db_group.is_empty() {
            let rows: Vec<Value> = db_group.iter().map(&mut to_row_json).collect();
            groups.push(json!({ "title": format!("From the database \u{00B7} {}", db_group.len()), "rows": rows, "objectName": "groupLabel.database" }));
        }
        if !yours_group.is_empty() {
            let rows: Vec<Value> = yours_group.iter().map(&mut to_row_json).collect();
            groups.push(json!({ "title": format!("Yours \u{00B7} {}", yours_group.len()), "rows": rows, "objectName": "groupLabel.yours" }));
        }

        let focused_cheat = focused_orig.and_then(|idx| all_resolved.iter().find(|c| c.orig_index == idx));
        let can_remove_focused = self.can_remove_focused();
        let inspector = match focused_cheat {
            Some(c) => {
                let takes_effect = if !self.working_master {
                    "Paused while master switch is off"
                } else if pending_apply {
                    "Pending Apply"
                } else if is_live_session {
                    "Immediately in running session"
                } else {
                    "Next launch"
                };
                let origin = if c.from_db {
                    game.db_file.as_ref().map(|(_, f, _)| format!("{f}.cht")).unwrap_or_else(|| "Database".to_owned())
                } else {
                    "Entered by you".to_owned()
                };
                let conflicts = find_conflicts(c, &all_resolved);
                let mut facts = vec![
                    json!({ "label": "Takes effect", "value": takes_effect, "mono": false, "planet": -3 }),
                    json!({ "label": "Origin", "value": origin, "mono": c.from_db, "planet": -3 }),
                    json!({ "label": "Core codec", "value": game.codecs_summary, "mono": false, "planet": game.planet }),
                ];
                if !conflicts.is_empty() {
                    facts.push(json!({ "label": "Not with", "value": conflicts.join(", "), "mono": false, "planet": -3 }));
                }
                json!({
                    "empty": false,
                    "hasCheat": true,
                    "canRemove": can_remove_focused,
                    "eyebrow": "FOCUSED CHEAT",
                    "name": c.name,
                    "stateTag": c.state_tag,
                    "stateActive": c.on,
                    "code": c.code,
                    "decoded": c.decoded,
                    "sentence": c.desc,
                    "facts": facts,
                    "editLabel": "Edit Cheat",
                    "duplicateLabel": "Duplicate",
                    "removeLabel": "Remove",
                })
            }
            None => json!({
                "empty": true,
                "hasCheat": false,
                "canRemove": false,
                "eyebrow": "FOCUSED CHEAT",
                "name": if total == 0 { "No cheats in this game's list" } else { "No cheats match this filter" },
                "stateTag": "",
                "stateActive": false,
                "code": "\u{2014}",
                "decoded": "",
                "sentence": if total == 0 {
                    "Add a custom code or load a .cht file to get started."
                } else {
                    "Choose another filter tab with LB or RB."
                },
                "facts": [
                    { "label": "Core codec", "value": game.codecs_summary, "mono": false, "planet": game.planet }
                ],
                "editLabel": "Edit Cheat",
                "duplicateLabel": "Duplicate",
                "removeLabel": "Remove",
            }),
        };

        let db_added = all_resolved.iter().filter(|c| c.from_db).count();
        let cht_total = game.cht_entries.len();
        let meter_pct = if cht_total > 0 { (db_added as f64 / cht_total as f64).min(1.0) } else { 0.0 };
        let newest_words = read.newest.map(format_epoch_date).unwrap_or_default();
        let db_copy = if let Some(err) = read.db_error.as_ref() {
            err.clone()
        } else if !read.exists {
            format!("No cheat database in {}. Download it to browse .cht files offline.", read.directory)
        } else if let Some((_, file_name, _)) = &game.db_file {
            if newest_words.is_empty() {
                format!("{db_added} of {cht_total} codes from {file_name}.cht are in your list. Database holds {} files.", grouped(read.files))
            } else {
                format!("{db_added} of {cht_total} codes from {file_name}.cht are in your list. Database holds {} files \u{00B7} newest {newest_words}.", grouped(read.files))
            }
        } else if newest_words.is_empty() {
            format!("No .cht match for this game. Database holds {} files.", grouped(read.files))
        } else {
            format!("No .cht match for this game. Database holds {} files \u{00B7} newest {newest_words}.", grouped(read.files))
        };

        let mut help = Vec::new();
        if self.browse_open {
            if self.browse_typing {
                eclipse_help_entry(&mut help, UiButton::Accept, None, "Type");
                eclipse_help_entry(&mut help, UiButton::Back, None, "Delete");
                eclipse_help_entry(&mut help, UiButton::Screensaver, None, "Done");
            } else {
                let a_words = match self.browse_zone {
                    BrowseZone::Search => "Search",
                    BrowseZone::SelectAll => "Toggle all",
                    BrowseZone::Target => "Next game",
                    BrowseZone::ImportSelected => "Import selected",
                    BrowseZone::ImportAll => "Import all",
                    BrowseZone::Close => "Close",
                    BrowseZone::Systems | BrowseZone::Files | BrowseZone::Mode => "Select",
                    BrowseZone::Entries => "Add or switch",
                };
                eclipse_help_entry(&mut help, UiButton::Accept, None, a_words);
                if self.browse_zone == BrowseZone::Entries {
                    eclipse_help_entry(&mut help, UiButton::Screensaver, None, "Check");
                }
                eclipse_help_entry(&mut help, UiButton::PageUp, Some(UiButton::PageDown), "Mode");
                eclipse_help_entry(&mut help, UiButton::Back, None, "Close");
            }
        } else if self.editor_open {
            if self.editor_typing {
                eclipse_help_entry(&mut help, UiButton::Accept, None, "Type");
                eclipse_help_entry(&mut help, UiButton::Back, None, "Delete");
                eclipse_help_entry(&mut help, UiButton::Screensaver, None, "Done");
            } else {
                eclipse_help_entry(&mut help, UiButton::Accept, None, if self.editor_field <= 1 { "Edit field" } else { "Confirm" });
                eclipse_help_entry(&mut help, UiButton::Back, None, "Cancel");
            }
        } else {
            let a_label = match self.zone {
                Zone::SystemRail => "Filter system",
                Zone::GameRail => "Select game",
                Zone::Filters => "Apply filter",
                Zone::Rows => focused_cheat.map_or("Toggle", |c| if c.on { "Turn off" } else { "Turn on" }),
                Zone::MiddleActions => match self.mid_action_cursor {
                    0 => apply_label.as_str(),
                    1 => "Add code",
                    2 => "Load .cht",
                    3 => "Save .cht",
                    4 => "Remove",
                    _ => "Disable All",
                },
                Zone::LiveSearch => "Live Search",
                Zone::Master => if self.working_master { "Turn off all" } else { "Turn on all" },
                Zone::InspectorActions => match self.inspector_cursor {
                    0 => "Edit Cheat",
                    1 => "Duplicate",
                    _ => "Remove",
                },
                Zone::DbActions => match self.db_action_cursor {
                    0 => "Browse DB",
                    1 => update_label,
                    _ => "Prune DB",
                },
                Zone::AddCard => "Add code",
            };
            eclipse_help_entry(&mut help, UiButton::Accept, None, a_label);
            eclipse_help_entry(&mut help, UiButton::Search, None, &apply_label);
            let x_label = if matches!(self.zone, Zone::Rows | Zone::InspectorActions) && focused_cheat.is_some() {
                "Edit"
            } else {
                "Add"
            };
            eclipse_help_entry(&mut help, UiButton::Screensaver, None, x_label);
            eclipse_help_entry(&mut help, UiButton::PageUp, Some(UiButton::PageDown), "Tab");
            eclipse_help_entry(&mut help, UiButton::Back, None, "Back");
        }

        let position_counter = if order.is_empty() {
            "0 of 0".to_owned()
        } else {
            format!("{} of {}", focused_pos.unwrap_or(0) + 1, order.len())
        };
        let action_lines = if self.browse_typing || self.editor_typing {
            format!("stopTyping {:?}\n", UiButton::Back)
        } else if self.browse_open {
            format!(
                "closeOverlay {:?}\nprevFilter {:?}\nnextFilter {:?}\nprevGame {:?}\nnextGame {:?}\n{ACT_MORE} {:?}\n",
                UiButton::Back,
                UiButton::PageUp,
                UiButton::PageDown,
                UiButton::First,
                UiButton::Last,
                UiButton::Screensaver,
            )
        } else if self.editor_open {
            format!("closeOverlay {:?}\n", UiButton::Back)
        } else {
            let mut lines = format!(
                "{ACT_MASTER} {:?}\nprevFilter {:?}\nnextFilter {:?}\nprevGame {:?}\nnextGame {:?}\n{ACT_APPLY} {:?}\n{ACT_ADD} {:?}\n{ACT_MORE} {:?}\n",
                UiButton::Menu,
                UiButton::PageUp,
                UiButton::PageDown,
                UiButton::First,
                UiButton::Last,
                UiButton::Search,
                UiButton::Options,
                UiButton::Screensaver,
            );
            if pending_apply {
                lines.push_str(&format!("{ACT_BACK} {:?}\n", UiButton::Back));
            }
            lines
        };

        let system_counts = self.system_ids();
        let mut system_filters = vec![json!({
            "id": "",
            "objectName": "cheatsSysFilter.all",
            "label": "All Systems",
            "displayLabel": "All Systems",
            "count": read.games.len(),
            "active": self.system_filter.is_empty(),
            "focused": self.zone == Zone::SystemRail && self.sys_rail_cursor == 0,
        })];
        for (idx, (id, label, count)) in system_counts.into_iter().enumerate() {
            system_filters.push(json!({
                "id": id,
                "objectName": format!("cheatsSysFilter.{id}"),
                "label": label,
                "displayLabel": label,
                "count": count,
                "active": self.system_filter.eq_ignore_ascii_case(&id),
                "focused": self.zone == Zone::SystemRail && self.sys_rail_cursor == idx + 1,
            }));
        }
        let filtered_indices = self.filtered_game_indices();
        let games_strip: Vec<Value> = filtered_indices
            .iter()
            .enumerate()
            .map(|(fi, &gi)| {
                let g = &read.games[gi];
                let g_all = resolve_game_cheats(g);
                let g_active = g_all.iter().filter(|c| c.on).count();
                json!({
                    "objectName": format!("cheatsGameRail.{fi}"),
                    "path": g.path,
                    "title": g.title,
                    "systemBadge": g.system_badge,
                    "activeCount": g_active,
                    "totalCount": g_all.len(),
                    "countLine": format!("{} \u{00B7} {}/{} on", g.system_badge, g_active, g_all.len()),
                    "selected": g.path == game.path,
                    "focused": self.zone == Zone::GameRail && self.game_rail_cursor == fi,
                })
            })
            .collect();
        let ui_labels = ui_labels_json();
        let db_card = json!({
            "title": "Local cheat database",
            "attributionTag": short_attribution(&read.attribution, read.exists),
            "dbBadge": db_badge,
            "meterPct": meter_pct,
            "copy": db_copy,
            "showBrowse": cht_total > 0 || !read.db_entries.is_empty(),
            "browseLabel": "Browse DB",
            "updateLabel": update_label,
            "showPrune": read.exists,
            "canPrune": read.exists && !downloading && !self.pruning,
            "pruneLabel": "Prune DB",
            "downloading": downloading,
            "pruning": self.pruning,
            "statusNote": self.status_note,
        });
        let add_card = json!({
            "pill": "VIEW",
            "title": "Add a cheat code\u{2026}",
            "copy": "Type a Game Genie, Action Replay, or raw address:value code.",
            "focused": self.zone == Zone::AddCard,
        });
        let mut out = json!({
            "ready": true,
            "hasGame": true,
            "percentSuffix": "%",
            "actionLines": action_lines,
            "trail": trail,
            "gameTitle": game.title,
            "systemBadge": game.system_badge,
            "cover": game.cover,
            "coreText": format!("Core: {}", game.core_name),
            "planet": game.planet,
            "listPathText": format!("List: {}", game.list_path_display),
            "dbMatchText": db_match_text,
            "dotSep": "\u{00B7}",
            "multiGame": read.games.len() > 1,
            "activeSummary": active_summary,
            "appliedSub": applied_sub,
            "pendingCount": pending_count,
            "pendingApply": pending_apply,
            "applyLabel": apply_label,
            "canRemoveFocused": can_remove_focused,
            "leaveRequested": self.leave_requested,
            "masterHint": "MENU",
            "masterOn": self.working_master,
            "masterLabel": if self.working_master { "Cheats on" } else { "Cheats off" },
            "masterFocused": self.zone == Zone::Master,
        });
        {
            let obj = out.as_object_mut().expect("object");
            self.insert_cursor_fields(obj);
            obj.insert("filters".into(), Value::Array(filters));
            obj.insert("systemFilters".into(), Value::Array(system_filters));
            obj.insert("gamesStrip".into(), Value::Array(games_strip));
            obj.insert("canDisableAll".into(), Value::Bool(active_count > 0));
            obj.insert("canLiveSearch".into(), Value::Bool(is_live_session));
            obj.insert("ui".into(), ui_labels);
            obj.insert("sortCaption".into(), Value::String(SORT_CAPTION.to_owned()));
            obj.insert("groups".into(), Value::Array(groups));
            obj.insert(
                "emptyStateWords".into(),
                Value::String(
                    if total == 0 { "No cheats in this game's list yet." } else { "No cheats match this filter." }.to_owned(),
                ),
            );
            obj.insert("inspector".into(), inspector);
            obj.insert("dbCard".into(), db_card);
            obj.insert("addCard".into(), add_card);
            obj.insert("positionCounter".into(), Value::String(position_counter));
            obj.insert("focusedOrigIndex".into(), Value::from(focused_orig.map_or(-1i32, |i| i as i32)));
            obj.insert("focusedVisualIndex".into(), Value::from(focused_pos.map_or(-1i32, |i| i as i32)));
            obj.insert("editorOpen".into(), Value::Bool(self.editor_open));
            obj.insert("editorTitle".into(), Value::String(if self.editor_edit_orig.is_some() { "Edit cheat code" } else { "Add a cheat code" }.to_owned()));
            obj.insert("editorSubtitle".into(), Value::String(format!("Staged for {} ({})", game.list_path_display, game.console_name)));
            obj.insert("editorField".into(), Value::from(self.editor_field));
            obj.insert("editorTyping".into(), Value::Bool(self.editor_typing));
            obj.insert("editorDesc".into(), Value::String(self.editor_desc.clone()));
            obj.insert("editorCode".into(), Value::String(self.editor_code.clone()));
            obj.insert("editorError".into(), Value::String(self.editor_error.clone()));
            obj.insert("editorDescLabel".into(), Value::String("Description".to_owned()));
            obj.insert("editorDescHint".into(), Value::String("e.g. Infinite lives".to_owned()));
            obj.insert("editorCodeLabel".into(), Value::String("Cheat code".to_owned()));
            obj.insert("editorCodeHint".into(), Value::String("e.g. 7E00F2:04 or DD62-6DAD".to_owned()));
            obj.insert("editorSaveLabel".into(), Value::String(if self.editor_edit_orig.is_some() { "Update Cheat" } else { "Stage Cheat" }.to_owned()));
            obj.insert("editorCancelLabel".into(), Value::String("Cancel".to_owned()));
            obj.insert("eraseIcon".into(), Value::String(ERASE_ICON.to_owned()));
            obj.insert("footerHelp".into(), Value::Array(help));
        }
        self.insert_browse_fields(read, Some(game), &mut out);
        out
    }

    fn select_game_at_rail_cursor(&mut self, filtered_games: &[usize]) {
        if let Some(&gi) = filtered_games.get(self.game_rail_cursor) {
            if let Some(p) = self.read.as_ref().and_then(|r| r.games.get(gi)).map(|g| g.path.clone()) {
                self.selected_game = gi;
                self.selected_game_path = p;
                self.focused_orig_index = None;
                self.clamp_focus();
                self.zone = Zone::GameRail;
            }
        }
    }

    fn insert_cursor_fields(&self, obj: &mut serde_json::Map<String, Value>) {
        obj.insert("zoneCode".into(), Value::from(self.zone as i32));
        obj.insert("sysRailCursor".into(), Value::from(self.sys_rail_cursor));
        obj.insert("gameRailCursor".into(), Value::from(self.game_rail_cursor));
        obj.insert("midActionCursor".into(), Value::from(self.mid_action_cursor));
        obj.insert("inspectorCursor".into(), Value::from(self.inspector_cursor));
        obj.insert("dbActionCursor".into(), Value::from(self.db_action_cursor));
    }

    fn insert_browse_fields(&self, read: &EclipseRead, current: Option<&EclipseGame>, out: &mut Value) {
        let target_game = self.browse_target_game_idx.and_then(|i| read.games.get(i));
        let target_resolved = target_game.map(resolve_game_cheats).unwrap_or_default();
        let preview_entries: &[ChtEntry] = &self.browse_entries;
        let browse_rows: Vec<Value> = if self.browse_open {
            preview_entries
                .iter()
                .enumerate()
                .map(|(i, cht)| {
                    let cht_writes = parse_writes(&cht.entry);
                    let sig = write_sig(&cht.entry, &cht_writes);
                    let added = target_game.is_some_and(|tg| {
                        target_resolved.iter().any(|r| {
                            tg.list.as_ref().and_then(|l| l.entries().get(r.orig_index)).is_some_and(|e| write_sig(e, &r.writes) == sig)
                                || r.name.eq_ignore_ascii_case(&cht.description)
                        })
                    });
                    json!({
                        "index": i,
                        "indexKey": i.to_string(),
                        "name": cht.description,
                        "code": cht.display_code,
                        "decoded": cht.decoded,
                        "badge": cht.badge,
                        "isLiveRam": cht.is_live_ram,
                        "checked": self.browse_checked.contains(&i),
                        "added": added,
                        "statusWords": if added { "In list" } else { "Add" },
                        "focused": self.browse_zone == BrowseZone::Entries && self.browse_cursor == i,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let browse_visible = if self.browse_open { self.browse_visible_indices() } else { Vec::new() };
        let (win_start, win_end) = browse_file_window(browse_visible.len(), self.browse_file_cursor);
        let shown_files = win_end - win_start;
        let browse_file_cursor = if browse_visible.is_empty() {
            -1
        } else {
            (self.browse_file_cursor.min(browse_visible.len() - 1) - win_start) as i32
        };
        let browse_sys_cursor = if self.browse_open { self.browse_sys_cursor.min(read.db_systems.len()) as i32 } else { -1 };
        let browse_files: Vec<Value> = if self.browse_open {
            browse_visible[win_start..win_end]
                .iter()
                .enumerate()
                .map(|(offset, &db_idx)| {
                    let vis_i = win_start + offset;
                    let (sys_folder, game_name, _) = &read.db_entries[db_idx];
                    let matched_idx = read.db_game_matches.get(db_idx).copied().flatten();
                    json!({
                        "index": db_idx,
                        "indexKey": db_idx.to_string(),
                        "title": game_name,
                        "systemFolder": sys_folder,
                        "matched": matched_idx.is_some(),
                        "badgeWords": if matched_idx.is_some() { "Matched" } else { "DB" },
                        "selected": self.browse_file_idx == Some(db_idx),
                        "focused": self.browse_zone == BrowseZone::Files && self.browse_file_cursor == vis_i,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let browse_systems: Vec<Value> = if self.browse_open {
            let total_matched = read.db_game_matches.iter().filter(|m| m.is_some()).count();
            let mut list = vec![json!({
                "folder": "",
                "label": "All Systems",
                "countText": format!("{total_matched}/{}", grouped(read.db_entries.len())),
                "active": self.browse_system.is_empty(),
                "focused": self.browse_zone == BrowseZone::Systems && self.browse_sys_cursor == 0,
            })];
            for (idx, sys) in read.db_systems.iter().enumerate() {
                list.push(json!({
                    "folder": sys.folder,
                    "label": sys.label,
                    "countText": if sys.matched_files > 0 { format!("{} \u{00B7} {}", sys.matched_files, grouped(sys.total_files)) } else { grouped(sys.total_files) },
                    "active": self.browse_system.eq_ignore_ascii_case(&sys.folder),
                    "focused": self.browse_zone == BrowseZone::Systems && self.browse_sys_cursor == idx + 1,
                }));
            }
            list
        } else {
            Vec::new()
        };
        let browse_selected_file = self
            .browse_file_idx
            .and_then(|i| read.db_entries.get(i))
            .map(|(_, n, _)| format!("{n}.cht"))
            .or_else(|| current.and_then(|g| g.db_file.as_ref().map(|(_, n, _)| format!("{n}.cht"))))
            .unwrap_or_else(|| "Libretro Cheats".to_owned());
        let files_words = if browse_visible.len() > shown_files {
            format!("Showing {shown_files} of {} files", grouped(browse_visible.len()))
        } else {
            format!("{} files", grouped(browse_visible.len()))
        };
        let target_summary = match target_game {
            Some(tg) => format!("{} ({})", tg.title, tg.console_name),
            None => "No matching library game".to_owned(),
        };
        let obj = out.as_object_mut().expect("object");
        obj.insert("browseCursor".into(), Value::from(self.browse_cursor as i32));
        obj.insert("browseSysCursor".into(), Value::from(browse_sys_cursor));
        obj.insert("browseFileCursor".into(), Value::from(browse_file_cursor));
        obj.insert("browseZone".into(), Value::from(self.browse_zone as i32));
        obj.insert("browseModeCursor".into(), Value::from(self.browse_mode_cursor as i32));
        obj.insert("browseTyping".into(), Value::Bool(self.browse_typing));
        obj.insert("overlayOpen".into(), Value::Bool(self.browse_open || self.editor_open));
        obj.insert("browseOpen".into(), Value::Bool(self.browse_open));
        obj.insert("browseTitle".into(), Value::String(browse_selected_file));
        obj.insert("browseSubtitle".into(), Value::String(format!("{} codes in archive", preview_entries.len())));
        obj.insert("browseHeaderSub".into(), Value::String(format!("{} codes in archive \u{00B7} {files_words}", preview_entries.len())));
        obj.insert("browseModeMatchedLabel".into(), Value::String("Library Matches".to_owned()));
        obj.insert("browseModeAllLabel".into(), Value::String("Full Database".to_owned()));
        obj.insert("browseSearchPlaceholder".into(), Value::String("Search game or .cht\u{2026}".to_owned()));
        obj.insert("browseTargetLabel".into(), Value::String("Target:".to_owned()));
        obj.insert("browseTargetSummary".into(), Value::String(target_summary));
        obj.insert("browseNextGameLabel".into(), Value::String("Next game".to_owned()));
        obj.insert("browseToggleAllLabel".into(), Value::String("Toggle all".to_owned()));
        obj.insert("browseCheckGlyph".into(), Value::String("\u{2713}".to_owned()));
        obj.insert("browseImportSelectedLabel".into(), Value::String(format!("Import Selected ({})", self.browse_checked.len())));
        obj.insert("browseImportAllLabel".into(), Value::String("Import All".to_owned()));
        obj.insert("browseMatchedOnly".into(), Value::Bool(self.browse_matched_only));
        obj.insert("browseSystem".into(), Value::String(self.browse_system.clone()));
        obj.insert("browseQuery".into(), Value::String(self.browse_query.clone()));
        obj.insert("browseTotalFiles".into(), Value::from(browse_visible.len()));
        obj.insert("browseFilesTruncated".into(), Value::Bool(browse_visible.len() > shown_files));
        obj.insert("browseSystems".into(), Value::Array(browse_systems));
        obj.insert("browseFiles".into(), Value::Array(browse_files));
        obj.insert("browseTargetGameTitle".into(), Value::String(target_game.map(|tg| tg.title.clone()).unwrap_or_default()));
        obj.insert("browseTargetConsole".into(), Value::String(target_game.map(|tg| tg.console_name.clone()).unwrap_or_default()));
        obj.insert("browseTargetMulti".into(), Value::Bool(read.games.len() > 1));
        obj.insert("browseCheckedCount".into(), Value::from(self.browse_checked.len()));
        obj.insert("browseImportNote".into(), Value::String(self.browse_import_note.clone()));
        obj.insert("browseImportError".into(), Value::Bool(self.browse_import_error));
        obj.insert("browseRows".into(), Value::Array(browse_rows));
    }
}

fn ui_labels_json() -> Value {
    json!({
        "liveSearchLabel": "Live Search",
        "systemsHeading": "SYSTEMS",
        "gamesHeading": "GAMES",
        "addLabel": "+ Add",
        "loadChtLabel": "Load .cht",
        "saveChtLabel": "Save .cht",
        "removeLabel": "Remove",
        "disableAllLabel": "Disable All",
    })
}

fn take_or_open_list(game: &mut EclipseGame, platform: &Platform) -> Result<List, String> {
    if let Some(l) = game.list.take() {
        return Ok(l);
    }
    match List::of(platform, &game.list_console, &game.path) {
        Ok(Some(l)) => Ok(l),
        Ok(None) => Err(format!("{} cannot store a cheat file.", game.title)),
        Err(why) => Err(format!("Could not open cheat list for {}: {why}", game.title)),
    }
}

fn push_enabled_cheat(list: &mut List, mut entry: Value) -> usize {
    if let Some(obj) = entry.as_object_mut() {
        obj.insert("Enabled".into(), Value::Bool(true));
    }
    if let Some(arr) = list.file.get_mut("Cheats").and_then(Value::as_array_mut) {
        arr.push(entry);
    } else {
        list.file = json!({ "Cheats": [entry] });
    }
    list.entries().len().saturating_sub(1)
}

fn find_conflicts(focused: &ResolvedCheat, all: &[ResolvedCheat]) -> Vec<String> {
    let mut names = Vec::new();
    for other in all {
        if other.orig_index == focused.orig_index {
            continue;
        }
        let collides = focused.writes.iter().any(|fw| {
            other
                .writes
                .iter()
                .any(|ow| fw.address == ow.address && fw.space.eq_ignore_ascii_case(&ow.space))
        });
        if collides && !names.iter().any(|n| n == &other.name) {
            names.push(other.name.clone());
        }
    }
    names
}

fn resolve_game_cheats_name(game: Option<&EclipseGame>, orig_idx: usize) -> String {
    game.and_then(|g| g.list.as_ref())
        .and_then(|l| l.entries().get(orig_idx))
        .and_then(|e| e["Description"].as_str())
        .unwrap_or("This cheat")
        .to_owned()
}

fn grouped(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn format_epoch_date(secs: i64) -> String {
    // Civil calendar conversion from Unix seconds (Howard Hinnant algorithm) in UTC.
    let days = secs.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mon = MONTHS.get((m - 1).clamp(0, 11) as usize).copied().unwrap_or("Jan");
    format!("{d} {mon} {y}")
}

#[cfg(test)]
mod test_counters {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    static QUERIED_GAMES: AtomicUsize = AtomicUsize::new(0);
    static DECODED_CHTS: Mutex<Vec<String>> = Mutex::new(Vec::new());

    pub fn reset() {
        QUERIED_GAMES.store(0, Ordering::SeqCst);
        DECODED_CHTS.lock().unwrap().clear();
    }

    pub fn record_query(n: usize) {
        QUERIED_GAMES.fetch_add(n, Ordering::SeqCst);
    }

    pub fn record_cht_decode(path: &str) {
        DECODED_CHTS.lock().unwrap().push(path.to_owned());
    }

    pub fn snapshot() -> (usize, Vec<String>) {
        (QUERIED_GAMES.load(Ordering::SeqCst), DECODED_CHTS.lock().unwrap().clone())
    }
}

const BROWSE_FILE_WINDOW: usize = 150;

fn browse_file_window(total: usize, cursor: usize) -> (usize, usize) {
    if total <= BROWSE_FILE_WINDOW {
        return (0, total);
    }
    let half = BROWSE_FILE_WINDOW / 2;
    let start = cursor.min(total - 1).saturating_sub(half).min(total - BROWSE_FILE_WINDOW);
    (start, start + BROWSE_FILE_WINDOW)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_game() -> EclipseGame {
        let initial_file = json!({
            "Cheats": [
                { "Kind": "RamPoke", "Description": "Start disabled", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "7E00F0", "Value": "01", "Width": 1, "Type": "Set" }] },
                { "Kind": "RamPoke", "Description": "Infinite lives", "Enabled": true, "Writes": [{ "Space": "CpuBus", "Address": "7E00F2", "Value": "04", "Width": 1, "Type": "Set" }] },
                { "Kind": "RamPoke", "Description": "Fast dash", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "7E00A4", "Value": "02", "Width": 1, "Type": "Set" }] },
                { "Kind": "RamPoke", "Description": "Double speed", "Enabled": true, "Writes": [{ "Space": "CpuBus", "Address": "7E00A4", "Value": "04", "Width": 1, "Type": "Set" }] }
            ]
        });
        EclipseGame {
            path: "/roms/snes/Chrono Trigger (USA).sfc".to_owned(),
            title: "Chrono Trigger".to_owned(),
            console_id: "snes".to_owned(),
            console_name: "Super Nintendo".to_owned(),
            esde_system: "snes".to_owned(),
            system_badge: "SNES".to_owned(),
            list_console: "snes".to_owned(),
            core_name: "Venus".to_owned(),
            planet: 1,
            cover: String::new(),
            cover_loaded: true,
            codecs_summary: "snes.par \u{00B7} Pro Action Replay / snes.gg \u{00B7} Game Genie".to_owned(),
            default_space: "CpuBus".to_owned(),
            auto_codec: Some("snes.par".to_owned()),
            explicit_codec: Some("snes.gg".to_owned()),
            db_file: Some(("Nintendo - Super Nintendo Entertainment System".to_owned(), "Chrono Trigger (USA)".to_owned(), "/db/ct.cht".to_owned())),
            cht_entries: vec![
                ChtEntry {
                    description: "Infinite lives".to_owned(),
                    raw_code: "7E00F2:04".to_owned(),
                    badge: "Live RAM".to_owned(),
                    is_live_ram: true,
                    display_code: "7E00F2:04".to_owned(),
                    decoded: "WRAM $7E00F2 \u{2190} 0x04 / frame".to_owned(),
                    entry: json!({
                        "Kind": "RamPoke",
                        "Description": "Infinite lives",
                        "Enabled": true,
                        "Writes": [{ "Space": "CpuBus", "Address": "7E00F2", "Value": "04", "Width": 1, "Type": "Set" }]
                    }),
                },
                ChtEntry {
                    description: "Walk through walls".to_owned(),
                    raw_code: "7E0110:01".to_owned(),
                    badge: "Live RAM".to_owned(),
                    is_live_ram: true,
                    display_code: "7E0110:01".to_owned(),
                    decoded: "WRAM $7E0110 \u{2190} 0x01 / frame".to_owned(),
                    entry: json!({
                        "Kind": "RamPoke",
                        "Description": "Walk through walls",
                        "Enabled": false,
                        "Writes": [{ "Space": "CpuBus", "Address": "7E0110", "Value": "01", "Width": 1, "Type": "Set" }]
                    }),
                },
            ],
            committed_file: initial_file.clone(),
            list: Some(List {
                name: "Chrono Trigger".to_owned(),
                category: "cheats".to_owned(),
                file: initial_file,
            }),
            cht_loaded: true,
            list_path_display: "cheats/Chrono Trigger.json".to_owned(),
        }
    }

    fn state_with_sample() -> State {
        let mut s = State::default();
        s.take_read(
            EclipseRead {
                directory: "/db".to_owned(),
                exists: true,
                attribution: "Cheat data comes from the libretro cheat database, licensed CC BY-SA 4.0.".to_owned(),
                files: 19412,
                newest: Some(1_763_600_000),
                codecs: CheatCodecs::default(),
                games: vec![sample_game()],
                ..EclipseRead::default()
            },
            None,
        );
        s
    }

    #[test]
    fn groups_and_sorting_put_active_first_and_separate_database_from_yours() {
        let s = state_with_sample();
        let v = s.projection(false);
        let groups = v["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0]["title"], "From the database \u{00B7} 1");
        assert_eq!(groups[1]["title"], "Yours \u{00B7} 3");
        let yours_rows = groups[1]["rows"].as_array().unwrap();
        assert_eq!(yours_rows[0]["name"], "Double speed");
        assert_eq!(yours_rows[0]["on"], true);
        assert_eq!(yours_rows[1]["name"], "Fast dash");
        assert_eq!(yours_rows[2]["name"], "Start disabled");
    }

    #[test]
    fn inspector_omits_not_with_when_no_address_conflict_exists() {
        let mut s = state_with_sample();
        s.focus_cheat_key("1");
        let v = s.projection(false);
        let facts = v["inspector"]["facts"].as_array().unwrap();
        assert!(!facts.iter().any(|f| f["label"] == "Not with"));

        s.focus_cheat_key("2");
        let v2 = s.projection(false);
        let facts2 = v2["inspector"]["facts"].as_array().unwrap();
        let conflict = facts2.iter().find(|f| f["label"] == "Not with").expect("conflict row expected");
        assert_eq!(conflict["value"], "Double speed");
    }

    #[test]
    fn filters_step_through_all_database_yours_active() {
        let mut s = state_with_sample();
        s.step_filter(1);
        assert_eq!(s.active_filter, "database");
        assert_eq!(s.projection(false)["groups"].as_array().unwrap().len(), 1);
        s.step_filter(1);
        assert_eq!(s.active_filter, "yours");
        assert_eq!(s.projection(false)["groups"].as_array().unwrap()[0]["rows"].as_array().unwrap().len(), 3);
        s.step_filter(1);
        assert_eq!(s.active_filter, "active");
        assert_eq!(s.projection(false)["positionCounter"], "2 of 2");
    }

    #[test]
    fn parse_cht_raw_codes_extracts_descriptions_and_codes() {
        let parsed = parse_cht_raw_codes("cheats = 2\ncheat0_desc = \"Infinite lives\"\ncheat0_code = \"7E00F2:04\"\ncheat1_desc = \"All keys\"\ncheat1_code = \"DD62-6DAD\"\n");
        assert_eq!(parsed.get("infinite lives").map(String::as_str), Some("7E00F2:04"));
        assert_eq!(parsed.get("all keys").map(String::as_str), Some("DD62-6DAD"));
    }

    #[test]
    fn explicit_colon_fallback_accepts_hex_pair_and_rejects_garbage() {
        let game = sample_game();
        let ok = parse_explicit_colon_code(&game, "Test cheat", "7E00F2:04");
        assert!(ok.is_some());
        assert!(parse_explicit_colon_code(&game, "Bad", "ZZZZ:04").is_none());
        assert!(parse_explicit_colon_code(&game, "Bad", "notacode").is_none());
    }

    #[test]
    fn single_game_cheat_open_skips_unrelated_cht_files_and_overview_lazy_loads() {
        use emusen_client_fixture::{library, World};

        let world = World::new("models-cheats-eclipse-single-game");
        let (_platform, target_rom, _other_rom, target_cht) = crate::tools::cheats::seed_alpha_beta_world(&world);

        let source = crate::clients::source_for(library().to_str().unwrap(), "").unwrap();
        let found = crate::tools::cheats::read(&source).unwrap();
        assert!(found.exists);

        test_counters::reset();
        let target_str = target_rom.to_string_lossy().into_owned();
        let single = read_eclipse_for(&source, &found, Some(&target_str)).unwrap();
        let (queried, decoded) = test_counters::snapshot();
        assert_eq!(single.games.len(), 1);
        assert_eq!(single.games[0].path, target_str);
        assert!(single.games[0].cht_loaded);
        assert_eq!(single.games[0].cht_entries.len(), 2);
        assert_eq!(queried, 1);
        assert_eq!(decoded, vec![target_cht.to_string_lossy().into_owned()]);

        test_counters::reset();
        let overview = read_eclipse_for(&source, &found, None).unwrap();
        let (queried_all, decoded_none) = test_counters::snapshot();
        assert_eq!(overview.games.len(), 2);
        assert!(overview.games.iter().all(|g| !g.cht_loaded && g.cht_entries.is_empty()));
        assert_eq!(queried_all, 2);
        assert!(decoded_none.is_empty(), "overview mode must defer .cht decoding");

        let mut state = State::default();
        state.take_read(overview, None);
        state.ensure_current_cht(&source);
        let (_, decoded_one) = test_counters::snapshot();
        assert_eq!(decoded_one.len(), 1);
        assert_eq!(decoded_one[0], target_cht.to_string_lossy().into_owned());
    }

    #[test]
    fn browse_clears_stale_entries_handles_empty_selection_and_library_and_navigates() {
        let mut s = state_with_sample();
        s.read.as_mut().unwrap().db_entries = vec![
            ("Nintendo - Super Nintendo Entertainment System".to_owned(), "Chrono Trigger (USA)".to_owned(), "/db/ct.cht".to_owned()),
            ("Sony - PlayStation".to_owned(), "Unmatched Game".to_owned(), "/db/psx.cht".to_owned()),
        ];
        s.read.as_mut().unwrap().db_game_matches = vec![Some(0), None];
        s.read.as_mut().unwrap().db_systems = vec![
            BrowseSystemInfo { folder: "Nintendo - Super Nintendo Entertainment System".to_owned(), console_id: "snes".to_owned(), label: "Super Nintendo".to_owned(), total_files: 1, matched_files: 1 },
            BrowseSystemInfo { folder: "Sony - PlayStation".to_owned(), console_id: "psx".to_owned(), label: "PlayStation".to_owned(), total_files: 1, matched_files: 0 },
        ];
        s.open_browse();
        assert_eq!(s.browse_entries.len(), 2);
        assert_eq!(s.browse_checked.len(), 2);

        let world = emusen_client_fixture::World::new("models-cheats-browse-fixes");
        let platform = Platform::load(emusen_client_fixture::library()).unwrap();
        // Unchecking all and importing selected must decline cleanly without saving or claiming already imported.
        s.browse_checked.clear();
        s.import_browse_entries(&platform, true);
        assert!(s.browse_import_error);
        assert!(s.browse_import_note.contains("Select at least one"));

        // Filtering / mode switch clears stale browse_entries & browse_checked instead of leaking old rows.
        s.eclipse_act(&platform, "browseSystem", Some("Sony - PlayStation"), false);
        assert!(s.browse_entries.is_empty());
        assert!(s.browse_checked.is_empty());
        assert_eq!(s.projection(false)["browseRows"].as_array().unwrap().len(), 0);

        // Controller navigation moves across systems, mode, search, files, and import buttons.
        assert_eq!(s.browse_sys_cursor, 2);
        s.browse_zone = BrowseZone::Systems;
        s.navigate("up");
        assert_eq!(s.browse_sys_cursor, 1);
        s.navigate("up");
        assert_eq!(s.browse_sys_cursor, 0);
        s.navigate("down");
        assert_eq!(s.browse_sys_cursor, 1);
        s.navigate("up");
        s.navigate("up");
        assert_eq!(s.browse_zone, BrowseZone::Mode);
        s.navigate("right");
        assert_eq!(s.browse_mode_cursor, 1);
        s.navigate("right");
        assert_eq!(s.browse_zone, BrowseZone::Search);
        s.eclipse_act(&platform, "browseStartTyping", None, false);
        assert!(s.browse_typing);
        s.eclipse_act(&platform, "closeOverlay", None, false);
        assert!(!s.browse_typing);

        // Empty games library with non-empty DB still enables Browse card & Browse overlay projection.
        s.read.as_mut().unwrap().games.clear();
        s.browse_open = false;
        let empty_proj = s.projection(false);
        assert_eq!(empty_proj["hasGame"], false);
        assert_eq!(empty_proj["dbCard"]["showBrowse"], true);
        s.open_browse();
        assert!(s.browse_open);
        assert!(s.browse_target_game_idx.is_none());

        // Search -> Down skips Target pill when files_len == 0 and games.len() <= 1.
        s.browse_query = "zzzz-no-match".to_owned();
        s.browse_entries.clear();
        s.browse_zone = BrowseZone::Search;
        s.navigate("down");
        assert_eq!(s.browse_zone, BrowseZone::Systems);
        let _ = world;
    }

    #[test]
    fn browse_windows_over_150_matches_keeping_cursor_and_selected_file_visible() {
        let mut s = state_with_sample();
        let mut entries = Vec::new();
        let mut matches = Vec::new();
        for i in 0..220 {
            entries.push(("Nintendo - Super Nintendo Entertainment System".to_owned(), format!("Game {i:03}"), format!("/db/game_{i:03}.cht")));
            matches.push((i == 175).then_some(0));
        }
        let read = s.read.as_mut().unwrap();
        read.db_entries = entries;
        read.db_game_matches = matches;
        read.games[0].db_file = Some(("Nintendo - Super Nintendo Entertainment System".to_owned(), "Game 175".to_owned(), "/db/game_175.cht".to_owned()));
        read.db_systems = vec![BrowseSystemInfo {
            folder: "Nintendo - Super Nintendo Entertainment System".to_owned(),
            console_id: "snes".to_owned(),
            label: "Super Nintendo".to_owned(),
            total_files: 220,
            matched_files: 1,
        }];

        s.open_browse();
        assert_eq!(s.browse_file_cursor, 175);
        let proj = s.projection(false);
        assert_eq!(proj["browseFilesTruncated"], true);
        assert_eq!(proj["browseTotalFiles"], 220);
        let files = proj["browseFiles"].as_array().unwrap();
        assert_eq!(files.len(), 150);
        let win_cur = proj["browseFileCursor"].as_i64().unwrap();
        assert!((0..150).contains(&win_cur), "windowed browseFileCursor must sit inside 0..150, got {win_cur}");
        assert_eq!(files[win_cur as usize]["index"], 175);
        assert_eq!(files[win_cur as usize]["selected"], true);

        s.browse_zone = BrowseZone::Files;
        s.navigate("down");
        assert_eq!(s.browse_file_cursor, 176);
        let proj2 = s.projection(false);
        let win_cur2 = proj2["browseFileCursor"].as_i64().unwrap();
        let files2 = proj2["browseFiles"].as_array().unwrap();
        assert_eq!(files2[win_cur2 as usize]["index"], 176);
        assert_eq!(files2[win_cur2 as usize]["focused"], true);
    }

    #[test]
    fn eclipse_v2_staged_apply_cht_io_remove_and_full_controller_navigation() {
        let world = emusen_client_fixture::World::new("models-cheats-v2-staged");
        let platform = Platform::load(emusen_client_fixture::library()).unwrap();
        let mut s = state_with_sample();
        // Bind the sample game's cheat file to the sandboxed Galaxia store so Apply/Save write cleanly.
        let list_key = platform.cheat_game_list(Some("snes"), &s.read.as_ref().unwrap().games[0].path).unwrap().unwrap();
        {
            let g = &mut s.read.as_mut().unwrap().games[0];
            if let Some(l) = g.list.as_mut() {
                l.name = list_key.0.clone();
                l.category = list_key.1.clone();
                l.save(&platform).unwrap();
                g.committed_file = l.file.clone();
            }
        }
        let proj = s.projection(false);
        assert_eq!(proj["canDisableAll"], true);
        assert_eq!(proj["systemFilters"].as_array().unwrap().len(), 2);
        assert!(!proj.to_string().contains("[Planned]"), "zero [Planned] labels anywhere in #21 projection");
        assert_eq!(proj["gamesStrip"].as_array().unwrap().len(), 1);
        assert_eq!(proj["dbCard"]["dbBadge"], "Libretro DB \u{00B7} CC BY-SA 4.0");
        assert_eq!(proj["pendingApply"], false);

        // 1. Staged toggle does not write disk until ACT_APPLY.
        s.eclipse_act(&platform, ACT_TOGGLE, Some("0"), false);
        assert_eq!(s.projection(false)["pendingApply"], true);
        assert_eq!(s.projection(false)["applyLabel"], "Apply (1)");
        let before_apply = platform.model_load(emusen_platform_client::galaxia::consts::MODEL_CHEAT_FILE, Some(&list_key.1), &format!("{}.json", list_key.0)).unwrap().unwrap();
        assert_eq!(before_apply["Cheats"][0]["Enabled"], false, "disk file stays unchanged until Apply");
        assert!(s.cheats_dirty_for.is_none());

        s.eclipse_act(&platform, ACT_APPLY, None, false);
        assert_eq!(s.projection(false)["pendingApply"], false);
        assert!(s.cheats_dirty_for.is_some());
        assert_eq!(s.master_dirty, Some(true));
        let after_apply = platform.model_load(emusen_platform_client::galaxia::consts::MODEL_CHEAT_FILE, Some(&list_key.1), &format!("{}.json", list_key.0)).unwrap().unwrap();
        assert_eq!(after_apply["Cheats"][0]["Enabled"], true, "Apply commits staged toggle to disk");

        // 2. Explicit Master OFF toggle + ACT_APPLY keeps working_master == false.
        s.eclipse_act(&platform, ACT_MASTER, None, false);
        assert_eq!(s.working_master, false);
        assert_eq!(s.projection(false)["pendingApply"], true);
        s.eclipse_act(&platform, ACT_APPLY, None, false);
        assert_eq!(s.working_master, false);
        assert_eq!(s.committed_master, false);
        assert_eq!(s.master_dirty, Some(false));

        // 3. Save .cht -> round-trip write & parse, then Load .cht stages new cheats and deduplicates.
        let export_path = world.root.join("exported.cht");
        let export_str = export_path.to_string_lossy().into_owned();
        let (save_eff, _) = s.eclipse_act(&platform, ACT_SAVE_CHT, None, false);
        assert_eq!(save_eff, Effect::Host(CHEATS_SAVE_CHT_FILE.to_owned()));
        let save_spec = s.file_dialog_spec(CHEATS_SAVE_CHT_FILE).expect("save dialog spec");
        assert!(save_spec.save_mode);
        assert_eq!(save_spec.default_suffix, "cht");
        s.file_chosen(&platform, CHEATS_SAVE_CHT_FILE, Some(&export_str));
        assert!(export_path.exists(), "exported .cht file created on disk");
        let exported_text = std::fs::read_to_string(&export_path).unwrap();
        assert!(exported_text.contains("Infinite lives"), "exported .cht holds cheat descriptions");

        // Round-trip via entries_to_cht_write_request -> cheats_write -> cheats_parse.
        let raw_entries = s.current_game().unwrap().list.as_ref().unwrap().entries().to_vec();
        let write_req = entries_to_cht_write_request(&raw_entries).unwrap();
        let written = platform.cheats_write(&write_req).unwrap();
        let rt_path = world.root.join("roundtrip.cht");
        std::fs::write(&rt_path, &written).unwrap();
        let reparsed = platform.cheats_parse(&json!({ "path": rt_path.to_string_lossy(), "system": "snes" })).unwrap();
        assert_eq!(reparsed["file"]["Cheats"].as_array().unwrap().len(), raw_entries.len());

        // Load .cht with a brand-new cheat stages it, and repeating load deduplicates cleanly.
        let import_path = world.root.join("extra.cht");
        std::fs::write(&import_path, "cheats = 1\ncheat0_desc = \"Super jump\"\ncheat0_code = \"7E00FA05\"\ncheat0_enable = true\n").unwrap();
        let import_str = import_path.to_string_lossy().into_owned();
        let (load_eff, _) = s.eclipse_act(&platform, ACT_LOAD_CHT, None, false);
        assert_eq!(load_eff, Effect::Host(CHEATS_LOAD_CHT_FILE.to_owned()));
        let load_spec = s.file_dialog_spec(CHEATS_LOAD_CHT_FILE).expect("load dialog spec");
        assert!(!load_spec.save_mode);
        s.file_chosen(&platform, CHEATS_LOAD_CHT_FILE, Some(&import_str));
        assert_eq!(s.projection(false)["pendingApply"], true);
        assert!(s.status_note.contains("Loaded 1 cheat(s)"));
        s.file_chosen(&platform, CHEATS_LOAD_CHT_FILE, Some(&import_str));
        assert!(s.status_note.contains("already in your list"), "repeat load deduplicates");

        // 4. Disable All stages disabling and Remove opens #14 confirm and removes on confirm.
        s.eclipse_act(&platform, ACT_DISABLE_ALL, None, false);
        assert_eq!(s.projection(false)["canDisableAll"], false);
        assert_eq!(s.projection(false)["activeSummary"], "0 of 5 active");

        let (rem_eff, _) = s.eclipse_act(&platform, ACT_REMOVE_ROW, Some("0"), false);
        let asked_key = match rem_eff {
            Effect::Ask(q, key) => {
                assert_eq!(q.title, "Remove Cheat?");
                assert_eq!(q.choices, vec!["Cancel", "Remove"]);
                key
            }
            other => panic!("expected Effect::Ask for remove, got {other:?}"),
        };
        assert!(!s.answer(&asked_key, true, &platform));
        assert_eq!(s.current_game().unwrap().list.as_ref().unwrap().entries().len(), 4);

        // 5. Complete 2D D-pad walk across all 10 main Zone variants (0..=9).
        s.zone = Zone::SystemRail;
        assert_eq!(s.zone as i32, 0);
        s.navigate("down");
        s.navigate("down");
        assert_eq!(s.zone, Zone::GameRail);
        s.navigate("right");
        assert_eq!(s.zone, Zone::Rows);
        s.navigate("up");
        assert_eq!(s.zone, Zone::Filters);
        s.navigate("up");
        assert_eq!(s.zone, Zone::LiveSearch);
        s.navigate("down");
        assert_eq!(s.zone, Zone::Master);
        s.navigate("down");
        assert_eq!(s.zone, Zone::InspectorActions);
        s.navigate("down");
        assert_eq!(s.zone, Zone::DbActions);
        s.navigate("down");
        assert_eq!(s.zone, Zone::AddCard);
        s.navigate("left");
        assert_eq!(s.zone, Zone::MiddleActions);

        // 6. 2x2 Editor overlay grid (0..=3).
        s.open_add_editor();
        assert_eq!(s.editor_field, 0);
        s.navigate("right");
        assert_eq!(s.editor_field, 1);
        s.navigate("down");
        assert_eq!(s.editor_field, 2);
        s.navigate("right");
        assert_eq!(s.editor_field, 3);
        s.navigate("left");
        assert_eq!(s.editor_field, 2);
        s.navigate("up");
        assert_eq!(s.editor_field, 1);
        s.navigate("left");
        assert_eq!(s.editor_field, 0);
        s.eclipse_act(&platform, "cancelEditor", None, false);
        assert!(!s.editor_open);

        // 7. Browse overlay Close zone (9) reachable via Search -> Right.
        s.read.as_mut().unwrap().db_entries = vec![("Nintendo - Super Nintendo Entertainment System".to_owned(), "Chrono Trigger (USA)".to_owned(), "/db/ct.cht".to_owned())];
        s.open_browse();
        s.browse_zone = BrowseZone::Search;
        s.navigate("right");
        assert_eq!(s.browse_zone, BrowseZone::Close);
        s.navigate("left");
        assert_eq!(s.browse_zone, BrowseZone::Search);
        s.navigate("right");
        s.eclipse_act(&platform, "activate", None, false);
        assert!(!s.browse_open);

        // 8. Save .cht dialog cancel preserves staged edits; accept exports .cht, clears pendingApply, and sets cheats_dirty_for.
        s.eclipse_act(&platform, ACT_APPLY, None, false);
        s.cheats_dirty_for = None;
        s.session_game = s.current_game().unwrap().path.clone();
        s.eclipse_act(&platform, ACT_TOGGLE, Some("0"), false);
        assert_eq!(s.projection(false)["pendingApply"], true);
        assert!(s.cheats_dirty_for.is_none());
        let (save2_eff, _) = s.eclipse_act(&platform, ACT_SAVE_CHT, None, false);
        assert_eq!(save2_eff, Effect::Host(CHEATS_SAVE_CHT_FILE.to_owned()));
        assert_eq!(s.projection(false)["pendingApply"], true, "opening Save dialog must not commit before accept");
        assert!(s.cheats_dirty_for.is_none());
        s.file_chosen(&platform, CHEATS_SAVE_CHT_FILE, None);
        assert_eq!(s.projection(false)["pendingApply"], true, "canceling Save dialog keeps staged edits");
        assert!(s.cheats_dirty_for.is_none());
        let export2_path = world.root.join("exported_after_stage.cht");
        let export2_str = export2_path.to_string_lossy().into_owned();
        s.file_chosen(&platform, CHEATS_SAVE_CHT_FILE, Some(&export2_str));
        assert!(export2_path.exists());
        assert_eq!(s.projection(false)["pendingApply"], false, "accepting Save dialog clears pendingApply");
        assert_eq!(s.cheats_dirty_for.as_deref(), Some(s.session_game.as_str()));
        let _ = world;
    }

    #[test]
    fn entries_to_cht_write_request_handles_bitposition_case_insensitive_types_and_flat_entries() {
        let entries = vec![
            json!({
                "Description": "Patch bit op",
                "Enabled": true,
                "Kind": "rompatch",
                "Writes": [
                    { "Space": "CpuBus", "Address": "7E00F0", "Value": "01", "Width": 1, "Type": "ifequal", "BitPosition": 3 },
                    { "Space": "CpuBus", "Address": "7E00F1", "Value": "02", "Width": 1, "Type": "" },
                    { "Space": "CpuBus", "Address": "7E00F2", "Value": "03", "Width": 1, "Type": "2", "Bit": 5 }
                ]
            }),
            json!({
                "Description": "Legacy flat entry",
                "Enabled": true,
                "Space": "CpuBus",
                "Address": "7E00A4",
                "Value": "09"
            }),
        ];
        let req = entries_to_cht_write_request(&entries).expect("valid cht write request");
        let cheats = req["cheats"].as_array().expect("cheats array");
        assert_eq!(cheats.len(), 2);
        assert_eq!(cheats[0]["kind"], "RomPatch");
        let w0 = cheats[0]["writes"].as_array().unwrap();
        assert_eq!(w0[0]["type"], 3);
        assert_eq!(w0[0]["bit"], 3);
        assert_eq!(w0[1]["type"], 0);
        assert_eq!(w0[2]["type"], 2);
        assert_eq!(w0[2]["bit"], 5);
        assert_eq!(cheats[1]["desc"], "Legacy flat entry");
        let w1 = cheats[1]["writes"].as_array().unwrap();
        assert_eq!(w1.len(), 1);
        assert_eq!(w1[0]["address"], 0x7E00A4);
        assert_eq!(w1[0]["value"], 0x09);
        assert_eq!(w1[0]["type"], 0);
    }

    #[test]
    fn downloading_skips_prune_in_db_actions_navigation() {
        let mut s = state_with_sample();
        s.zone = Zone::DbActions;
        s.db_action_cursor = 2;
        s.set_downloading(true);
        assert_ne!(s.db_action_cursor, 2, "starting download clamps focus off disabled Prune button");
        s.navigate("right");
        assert_ne!(s.db_action_cursor, 2, "right nav skips Prune while downloading");
        s.navigate("right");
        assert_ne!(s.db_action_cursor, 2);
        s.set_downloading(false);
        s.navigate("right");
        assert_eq!(s.db_action_cursor, 2, "Prune becomes focusable again once download ends");
    }

    #[test]
    fn cheat_db_index_matches_database_find_semantics() {
        let world = emusen_client_fixture::World::new("models-cheats-db-index-parity");
        let platform = Platform::load(emusen_client_fixture::library()).unwrap();
        let db_dir = world.dir("cheat-db");
        let files = [
            ("Nintendo - Super Nintendo Entertainment System", "Mario Paint.cht"),
            ("Nintendo - Super Nintendo Entertainment System", "Mario (Beta).cht"),
            ("Nintendo - Super Nintendo Entertainment System", "Mario (Alpha).cht"),
            ("Nintendo - Super Nintendo Entertainment System", "Super Mario World (USA).cht"),
            ("Nintendo - Super Nintendo Entertainment System", "Pokémon Édition (France).cht"),
            ("Nintendo - Satellaview", "BS Mario Paint.cht"),
            ("Nintendo - Satellaview", "Mario (Alpha).cht"),
            ("Sega - Mega Drive", "Sonic the Hedgehog.cht"),
            ("Sega - Mega Drive", "Mario.cht"),
        ];
        for (dir, file) in files {
            std::fs::create_dir_all(db_dir.join(dir)).unwrap();
            std::fs::write(db_dir.join(dir).join(file), b"cheats = 0\n").unwrap();
        }
        let db = CheatsDatabase::open(&platform, db_dir.to_str().unwrap()).unwrap();
        let entries = db.entries().unwrap();
        let index = CheatDbIndex::build(&entries);

        let reference_find = |stem: &str, cheat_systems: &[String]| -> Option<usize> {
            let places = db.query(&json!({ "op": "find", "text": stem, "limit": entries.len().max(1) })).ok()?;
            places
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_u64)
                .map(|i| i as usize)
                .find(|&at| entries.get(at).is_some_and(|e| cheat_systems.iter().any(|c| c.eq_ignore_ascii_case(&e.0))))
        };

        let snes_only = vec!["Nintendo - Super Nintendo Entertainment System".to_owned()];
        let snes_and_bs = vec![
            "Nintendo - Satellaview".to_owned(),
            "Nintendo - Super Nintendo Entertainment System".to_owned(),
        ];
        let sega_only = vec!["Sega - Mega Drive".to_owned()];

        let cases = [
            ("mario paint.sfc", &snes_only),
            ("Mario Paint.ZIP", &snes_only),
            ("mario", &snes_only),
            ("world", &snes_only),
            ("pokémon édition", &snes_only),
            ("mario (alpha)", &snes_and_bs),
            ("mario paint", &snes_and_bs),
            ("mario.smc", &sega_only),
            ("sonic", &sega_only),
            ("sonic", &snes_only),
            ("   .zip  ", &snes_only),
            ("", &snes_only),
        ];
        for (stem, systems) in cases {
            let expected = reference_find(stem, systems);
            let actual = index.find_for_systems(stem, systems);
            assert_eq!(actual, expected, "mismatch for stem={stem:?} systems={systems:?}");
        }
    }

    #[test]
    fn cheat_db_index_handles_500_games_against_15000_entries_under_150ms() {
        let systems: Vec<String> = (0..30).map(|s| format!("System - Console {s:02}")).collect();
        let mut entries = Vec::with_capacity(15_000);
        for (si, sys) in systems.iter().enumerate() {
            for g in 0..500 {
                let name = format!("Title S{si:02} Game {g:04} (USA)");
                let path = format!("/db/{sys}/{name}.cht");
                entries.push((sys.clone(), name, path));
            }
        }
        let queries: Vec<(String, Vec<String>)> = (0..500)
            .map(|i| {
                let si = i % systems.len();
                let stem = match i % 4 {
                    0 => format!("Title S{si:02} Game {:04} (USA)", i % 500),
                    1 => format!("Title S{si:02} Game {:04}", i % 500),
                    2 => format!("Game {:04}", i % 500),
                    _ => format!("Unmatched Library Game {i:04}"),
                };
                (stem, vec![systems[si].clone()])
            })
            .collect();

        let started = std::time::Instant::now();
        let index = CheatDbIndex::build(&entries);
        let mut hits = 0usize;
        for (stem, sys) in &queries {
            if index.find_for_systems(stem, sys).is_some() {
                hits += 1;
            }
        }
        let elapsed = started.elapsed();
        eprintln!("cheat_db_index 500x15000 elapsed: {:.2} ms (hits={hits})", elapsed.as_secs_f64() * 1000.0);
        assert_eq!(hits, 375);
        assert!(elapsed.as_millis() < 150, "expected <150ms for 500 games against 15000 entries, got {}ms", elapsed.as_millis());
    }

    #[test]
    fn cached_cheat_db_reuses_snapshot_and_invalidates_on_change() {
        let world = emusen_client_fixture::World::new("models-cheats-cached-db");
        let platform = Platform::load(emusen_client_fixture::library()).unwrap();
        let db_dir = world.dir("cheat-db");
        let snes_dir = db_dir.join("Nintendo - Super Nintendo Entertainment System");
        std::fs::create_dir_all(&snes_dir).unwrap();
        std::fs::write(snes_dir.join("Alpha.cht"), b"cheats = 0\n").unwrap();

        let cache = Mutex::new(None);
        let dir_str = db_dir.to_string_lossy().into_owned();
        let snap1 = load_cached_db(&platform, &cache, &dir_str).unwrap();
        assert_eq!(snap1.entries.len(), 1);
        assert!(snap1.newest.is_some());

        let snap2 = load_cached_db(&platform, &cache, &dir_str).unwrap();
        assert!(Arc::ptr_eq(&snap1, &snap2), "unchanged directory must reuse cached snapshot");

        let md_dir = db_dir.join("Sega - Mega Drive");
        std::fs::create_dir_all(&md_dir).unwrap();
        std::fs::write(md_dir.join("Sonic.cht"), b"cheats = 0\n").unwrap();

        let snap3 = load_cached_db(&platform, &cache, &dir_str).unwrap();
        assert!(!Arc::ptr_eq(&snap1, &snap3), "adding a system directory must invalidate cached snapshot");
        assert_eq!(snap3.entries.len(), 2);

        *cache.lock().unwrap() = None;
        let snap4 = load_cached_db(&platform, &cache, &dir_str).unwrap();
        assert!(!Arc::ptr_eq(&snap3, &snap4), "clearing cache must rescan database");
        assert_eq!(snap4.entries.len(), 2);
    }
}
