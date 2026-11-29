//! Eclipse `#21` Cheats backend: grouped list, inspector, local database card, browser, and code editor.

use crate::card::Row as CardRow;
use crate::cheats::List;
use crate::clients::ClientSource;
use crate::game_model::cover_url;
use crate::library::{console_name, title_of, LibrarySource, COVER};
use crate::question::confirm;
use crate::settings_shown::planet_of;
use crate::tools::{eclipse_help_entry, eclipse_trail, Effect};
use emusen_crystal_client::shapes::CheatCodecs;
use emusen_kit_core::input::UiButton;
use emusen_platform_client::cheats::CheatsDatabase;
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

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
pub const ACT_AUTO_TRIM: &str = "toggleAutoTrim";
pub const ACT_TRIM_DB: &str = "trimUnownedDb";
pub const ACT_DISABLE_ALL: &str = "disableAll";
pub const ACT_SELECT_SYSTEM: &str = "selectSystem";
pub const ACT_SELECT_GAME: &str = "selectGame";
pub const ACT_INLINE_SAVE: &str = "inlineSave";
pub const ACT_INLINE_DUP: &str = "inlineDuplicate";
const ASK_REMOVE_PREFIX: &str = "removeCheat:";
const ASK_TRIM_DB: &str = "trimUnownedDb";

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
    pub system_badge: String,
    pub list_console: String,
    pub core_name: String,
    pub planet: i32,
    pub cover: String,
    pub codecs_summary: String,
    pub default_space: String,
    pub auto_codec: Option<String>,
    pub explicit_codec: Option<String>,
    pub db_file: Option<(String, String, String)>,
    pub cht_entries: Vec<ChtEntry>,
    pub cht_loaded: bool,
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
}

/// Focus region on the main `#21` Cheats surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Master = 0,
    Filters = 1,
    Rows = 2,
    DbBrowse = 3,
    DbUpdate = 4,
    AddCard = 5,
}

impl Zone {
    pub fn from_code_pub(code: i32) -> Self {
        Self::from_code(code)
    }

    fn from_code(code: i32) -> Self {
        match code {
            0 => Zone::Master,
            1 => Zone::Filters,
            3 => Zone::DbBrowse,
            4 => Zone::DbUpdate,
            5 => Zone::AddCard,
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
    pub master_on: bool,
    pub selected_game: usize,
    pub selected_game_path: String,
    pub active_filter: String,
    pub filter_cursor: usize,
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
    pub auto_trim_planned: bool,
    pub inline_desc: String,
    pub inline_code: String,
    pub inline_notes: String,
    pub inline_synced_for: Option<(String, usize)>,
    pub inline_error: String,
}

impl Default for State {
    fn default() -> Self {
        State {
            read: None,
            read_target: None,
            requested_game: String::new(),
            session_game: String::new(),
            master_on: true,
            selected_game: 0,
            selected_game_path: String::new(),
            active_filter: "all".to_owned(),
            filter_cursor: 0,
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
            auto_trim_planned: false,
            inline_desc: String::new(),
            inline_code: String::new(),
            inline_notes: String::new(),
            inline_synced_for: None,
            inline_error: String::new(),
        }
    }
}

/// Reads library cheat games for Eclipse `#21`, filtering to `requested_game` when provided and deferring `.cht` decoding in overview mode.
pub fn read_eclipse(source: &ClientSource, found: &super::cheats::Found) -> Result<EclipseRead, String> {
    read_eclipse_for(source, found, None)
}

/// Reads library cheat games for Eclipse `#21`, optionally filtered to a single `requested_game`.
pub fn read_eclipse_for(source: &ClientSource, found: &super::cheats::Found, requested_game: Option<&str>) -> Result<EclipseRead, String> {
    let target = requested_game.map(str::trim).filter(|s| !s.is_empty());
    let codecs = source.runtime.cheat_codec_list().unwrap_or_default();
    let systems = source.systems().unwrap_or_default();
    let all_games = source.games().unwrap_or_default();
    let system_aliases: Vec<(String, String, Vec<String>)> = systems
        .iter()
        .filter(|s| !s.cheat_systems.is_empty())
        .map(|s| (s.id.clone(), console_name(s), s.cheat_systems.clone()))
        .collect();
    let mut db_error: Option<String> = None;
    let db = if found.exists {
        match CheatsDatabase::open(&source.platform, &found.directory) {
            Ok(d) => Some(Arc::new(d)),
            Err(why) => {
                db_error = Some(format!("Could not open cheat database: {why}"));
                None
            }
        }
    } else {
        None
    };
    let db_entries = match db.as_ref() {
        Some(d) => match d.entries() {
            Ok(v) => v,
            Err(why) => {
                db_error.get_or_insert_with(|| format!("Could not read database entries: {why}"));
                Vec::new()
            }
        },
        None => Vec::new(),
    };
    let raw_db_systems: Vec<(String, usize)> = match db.as_ref() {
        Some(d) => match d.query(&json!({ "op": "systems" })) {
            Ok(v) => serde_json::from_value(v).unwrap_or_default(),
            Err(why) => {
                db_error.get_or_insert_with(|| format!("Could not read database systems: {why}"));
                Vec::new()
            }
        },
        None => Vec::new(),
    };

    let candidates: Vec<_> = all_games
        .into_iter()
        .filter_map(|game| {
            if target.is_some_and(|req| game.path != req) {
                return None;
            }
            let system = systems.iter().find(|s| Some(&s.id) == game.system.as_ref()).filter(|s| !s.cheat_systems.is_empty())?.clone();
            Some((game, system))
        })
        .collect();
    if candidates.is_empty() {
        let db_systems = build_browse_systems(&raw_db_systems, &db_entries, &[], &system_aliases);
        let db_game_matches = vec![None; db_entries.len()];
        return Ok(EclipseRead {
            directory: found.directory.clone(),
            exists: found.exists,
            attribution: found.attribution.clone(),
            files: found.files,
            newest: found.newest,
            codecs,
            games: Vec::new(),
            db: db.map(DbHandle),
            db_error,
            db_entries,
            db_systems,
            db_game_matches,
            system_aliases,
        });
    }
    let query_games: Vec<_> = candidates.iter().map(|(g, _)| g.clone()).collect();
    #[cfg(test)]
    test_counters::record_query(query_games.len());
    let engines: HashMap<String, _> = source.engines(&systems).unwrap_or_default().into_iter().collect();
    let names: HashMap<String, String> = source.names(&query_games).unwrap_or_default().into_iter().collect();
    let covers: HashMap<String, String> = source.media(&systems, &query_games, &[COVER]).unwrap_or_default().into_iter().collect();

    let mut out_games = Vec::with_capacity(candidates.len());
    for (game, system) in &candidates {
        let stem = Path::new(&game.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let title = names.get(&game.path).filter(|t| !t.is_empty()).cloned().unwrap_or_else(|| title_of(&game.path));
        let db_file = db.as_ref().and_then(|d| find_db_match(d, &db_entries, &stem, &system.cheat_systems));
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
            system_badge: system.id.to_uppercase(),
            list_console: system.console.clone(),
            core_name,
            planet,
            cover,
            codecs_summary,
            default_space,
            auto_codec,
            explicit_codec,
            db_file,
            cht_entries,
            cht_loaded,
            list,
            list_path_display,
        });
    }

    // Put games with active/existing cheats or DB matches first, sorted by title for deterministic overview selection.
    out_games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
    let db_game_matches = map_db_game_matches(&db_entries, &out_games);
    let db_systems = build_browse_systems(&raw_db_systems, &db_entries, &db_game_matches, &system_aliases);

    Ok(EclipseRead {
        directory: found.directory.clone(),
        exists: found.exists,
        attribution: found.attribution.clone(),
        files: found.files,
        newest: found.newest,
        codecs,
        games: out_games,
        db: db.map(DbHandle),
        db_error,
        db_entries,
        db_systems,
        db_game_matches,
        system_aliases,
    })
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
    if game.cht_loaded {
        return;
    }
    if let Some((_, _, cht_path)) = game.db_file.as_ref() {
        game.cht_entries = load_cht_entries(&source.platform, &source.runtime, &game.console_id, cht_path, codecs);
    }
    game.cht_loaded = true;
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
    raw_systems
        .iter()
        .map(|(folder, total)| {
            let (console_id, label) = aliases
                .iter()
                .find(|(_, _, list)| list.iter().any(|a| a.eq_ignore_ascii_case(folder)))
                .map(|(id, name, _)| (id.clone(), name.clone()))
                .unwrap_or_else(|| (String::new(), folder.clone()));
            let matched = db_entries
                .iter()
                .enumerate()
                .filter(|(idx, (sys, _, _))| sys.eq_ignore_ascii_case(folder) && db_matches.get(*idx).and_then(|m| *m).is_some())
                .count();
            BrowseSystemInfo { folder: folder.clone(), console_id, label, total_files: *total, matched_files: matched }
        })
        .collect()
}

fn find_db_match(db: &CheatsDatabase, entries: &[(String, String, String)], stem: &str, cheat_systems: &[String]) -> Option<(String, String, String)> {
    let places = db.query(&json!({ "op": "find", "text": stem, "limit": entries.len().max(1) })).ok()?;
    let ours = |e: &&(String, String, String)| cheat_systems.iter().any(|c| c.eq_ignore_ascii_case(&e.0));
    places
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_u64)
        .filter_map(|at| entries.get(at as usize))
        .find(ours)
        .cloned()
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

impl State {
    pub fn set_target(&mut self, game: &str, session_game: &str, master_on: bool) {
        let changed_req = self.requested_game != game;
        self.requested_game = game.to_owned();
        self.session_game = session_game.to_owned();
        self.master_on = master_on;
        if changed_req {
            self.apply_requested_game();
        }
    }

    pub fn take_read(&mut self, read: EclipseRead, read_target: Option<String>) {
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

    fn apply_requested_game(&mut self) {
        let Some(read) = self.read.as_ref() else { return };
        if read.games.is_empty() {
            self.selected_game = 0;
            self.selected_game_path.clear();
            self.focused_orig_index = None;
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

    fn clamp_focus(&mut self) {
        let (_, _, order, _, _, _, _) = self.sorted_groups();
        if let Some(cur) = self.focused_orig_index {
            if !order.contains(&cur) {
                self.focused_orig_index = order.first().copied();
            }
        } else {
            self.focused_orig_index = order.first().copied();
        }
        if order.is_empty() && self.zone == Zone::Rows {
            self.zone = Zone::AddCard;
        }
        self.sync_inline_editor();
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
        self.clamp_focus();
    }

    pub fn focus_cheat_key(&mut self, key: &str) {
        if let Ok(idx) = key.parse::<usize>() {
            self.focused_orig_index = Some(idx);
            self.zone = Zone::Rows;
            self.clamp_focus();
        }
    }

    pub fn toggle_cheat(&mut self, platform: &Platform, orig_index: usize) {
        let Some(game) = self.current_game_mut() else { return };
        let path = game.path.clone();
        let Some(list) = game.list.as_mut() else { return };
        let current = list.entries().get(orig_index).and_then(|e| e["Enabled"].as_bool()) == Some(true);
        if list.set(orig_index, !current) {
            if let Err(why) = list.save(platform) {
                self.status_note = format!("Could not save cheats: {why}");
            } else {
                self.status_note.clear();
                self.cheats_dirty_for = Some(path);
            }
        }
        self.focused_orig_index = Some(orig_index);
        self.clamp_focus();
    }

    pub fn toggle_master(&mut self) {
        self.master_on = !self.master_on;
        self.master_dirty = Some(self.master_on);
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
        self.editor_field = 0;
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
            2 => {
                self.inline_desc = text.to_owned();
                self.inline_error.clear();
            }
            3 => {
                self.inline_code = text.to_owned();
                self.inline_error.clear();
            }
            4 => self.inline_notes = text.to_owned(),
            _ => {}
        }
    }

    fn sync_inline_editor(&mut self) {
        let Some(game) = self.current_game() else {
            self.inline_desc.clear();
            self.inline_code.clear();
            self.inline_synced_for = None;
            return;
        };
        let resolved = resolve_game_cheats(game);
        let Some(orig_idx) = self.focused_orig_index.or_else(|| resolved.first().map(|c| c.orig_index)) else {
            self.inline_desc.clear();
            self.inline_code.clear();
            self.inline_synced_for = None;
            return;
        };
        let key = (game.path.clone(), orig_idx);
        if self.inline_synced_for.as_ref() == Some(&key) {
            return;
        }
        if let Some(cheat) = resolved.iter().find(|c| c.orig_index == orig_idx) {
            let edit_code = if cheat.from_db || cheat.writes.len() <= 1 {
                cheat.code.clone()
            } else {
                let entry = game.list.as_ref().and_then(|l| l.entries().get(orig_idx));
                cheat
                    .writes
                    .iter()
                    .map(|w| entry.map_or_else(|| cheat.code.clone(), |e| format_entry_code(e, &game.console_id, std::slice::from_ref(w))))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            self.inline_desc = cheat.name.clone();
            self.inline_code = edit_code;
            self.inline_error.clear();
            self.inline_synced_for = Some(key);
        }
    }

    pub fn select_system(&mut self, console_id: &str) {
        if console_id.eq_ignore_ascii_case("ps2") {
            self.status_note = "PS2 PNACH cheat support is planned.".to_owned();
            return;
        }
        self.system_filter = console_id.trim().to_owned();
        if let Some(read) = self.read.as_ref() {
            if !self.system_filter.is_empty() {
                if let Some(idx) = read.games.iter().position(|g| g.console_id.eq_ignore_ascii_case(&self.system_filter)) {
                    self.selected_game = idx;
                    self.selected_game_path = read.games[idx].path.clone();
                    self.focused_orig_index = None;
                    self.inline_synced_for = None;
                }
            }
        }
        self.clamp_focus();
        self.sync_inline_editor();
    }

    pub fn select_game(&mut self, path: &str) {
        let Some(idx) = self.read.as_ref().and_then(|r| r.games.iter().position(|g| g.path == path)) else { return };
        self.selected_game = idx;
        self.selected_game_path = path.to_owned();
        self.focused_orig_index = None;
        self.inline_synced_for = None;
        self.browse_open = false;
        self.editor_open = false;
        self.clamp_focus();
        self.sync_inline_editor();
    }

    pub fn disable_all_cheats(&mut self, platform: &Platform) {
        let Some(game) = self.current_game_mut() else { return };
        let path = game.path.clone();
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
        match list.save(platform) {
            Ok(()) => {
                self.status_note = format!("Disabled {changed} cheat(s).");
                self.cheats_dirty_for = Some(path);
            }
            Err(why) => self.status_note = format!("Could not save cheats: {why}"),
        }
        self.clamp_focus();
    }

    fn upsert_cheat_entry(&mut self, platform: &Platform, target_orig: Option<usize>, entry: Value) -> Result<(usize, String), String> {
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
        let saved = list.save(platform);
        let path = game.path.clone();
        game.list = Some(list);
        saved.map(|()| (saved_idx, path)).map_err(|why| format!("Could not save cheats: {why}"))
    }

    pub fn save_inline_editor(&mut self, platform: &Platform) {
        let Some(game_clone) = self.current_game().cloned() else { return };
        let entry = match parse_user_cheat(platform, &game_clone, &self.inline_desc, &self.inline_code) {
            Ok(e) => e,
            Err(why) => {
                self.inline_error = why;
                return;
            }
        };
        let target_orig = self.focused_orig_index;
        match self.upsert_cheat_entry(platform, target_orig, entry) {
            Ok((saved_idx, path)) => {
                self.inline_error.clear();
                self.status_note = "Saved cheat changes.".to_owned();
                self.focused_orig_index = Some(saved_idx);
                self.inline_synced_for = None;
                self.cheats_dirty_for = Some(path);
                self.clamp_focus();
                self.sync_inline_editor();
            }
            Err(why) => self.inline_error = why,
        }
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
        let saved = list.save(platform);
        let path = game.path.clone();
        game.list = Some(list);
        match saved {
            Ok(()) => {
                self.focused_orig_index = Some(new_idx);
                self.inline_synced_for = None;
                self.status_note = "Duplicated cheat entry.".to_owned();
                self.cheats_dirty_for = Some(path);
                self.clamp_focus();
                self.sync_inline_editor();
            }
            Err(why) => self.status_note = format!("Could not duplicate cheat: {why}"),
        }
    }

    pub fn trim_unowned_db(&mut self) {
        let Some(read) = self.read.as_mut() else { return };
        let mut removed = 0usize;
        let mut kept_entries = Vec::with_capacity(read.db_entries.len());
        let mut kept_matches = Vec::with_capacity(read.db_game_matches.len());
        for (i, entry) in read.db_entries.iter().enumerate() {
            let matched = read.db_game_matches.get(i).copied().flatten();
            if matched.is_none() {
                if std::fs::remove_file(&entry.2).is_ok() {
                    removed += 1;
                    continue;
                }
            }
            kept_entries.push(entry.clone());
            kept_matches.push(matched);
        }
        read.db_entries = kept_entries;
        read.db_game_matches = kept_matches;
        read.files = read.db_entries.len();
        self.status_note = if removed == 0 {
            "No unowned .cht files removed.".to_owned()
        } else {
            format!("Trimmed {removed} unowned .cht file(s).")
        };
    }

    pub fn submit_editor(&mut self, platform: &Platform) {
        let Some(game_clone) = self.current_game().cloned() else { return };
        let entry = match parse_user_cheat(platform, &game_clone, &self.editor_desc, &self.editor_code) {
            Ok(e) => e,
            Err(why) => {
                self.editor_error = why;
                return;
            }
        };
        let edit_orig = self.editor_edit_orig;
        match self.upsert_cheat_entry(platform, edit_orig, entry) {
            Ok((target_idx, path)) => {
                self.editor_open = false;
                self.editor_typing = false;
                self.editor_error.clear();
                self.focused_orig_index = Some(target_idx);
                self.zone = Zone::Rows;
                self.cheats_dirty_for = Some(path);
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
            self.browse_import_note = format!("Already in {target_title}; toggled.");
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
        let saved = list.save(platform);
        let path = game.path.clone();
        game.list = Some(list);
        match saved {
            Ok(()) => {
                self.selected_game = target_idx;
                self.selected_game_path = path.clone();
                self.focused_orig_index = Some(new_idx);
                self.cheats_dirty_for = Some(path);
                self.browse_import_note = format!("Imported into {target_title}.");
                self.browse_import_error = false;
                self.clamp_focus();
            }
            Err(why) => {
                self.browse_import_note = format!("Could not save cheats: {why}");
                self.browse_import_error = true;
            }
        }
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
        let saved = list.save(platform);
        let path = game.path.clone();
        let title = game.title.clone();
        game.list = Some(list);
        match saved {
            Ok(()) => {
                self.selected_game = target_idx;
                self.selected_game_path = path.clone();
                if added > 0 {
                    self.cheats_dirty_for = Some(path);
                }
                self.browse_import_note = if added == 0 {
                    format!("All selected cheats already in {title}.")
                } else {
                    format!("Imported {} into {title}.", crate::words::counted(added, "cheat", "cheats"))
                };
                self.browse_import_error = false;
                self.clamp_focus();
            }
            Err(why) => {
                self.browse_import_note = format!("Could not save cheats: {why}");
                self.browse_import_error = true;
            }
        }
    }

    pub fn remove_cheat(&mut self, platform: &Platform, orig_index: usize) {
        let Some(game) = self.current_game_mut() else { return };
        let path = game.path.clone();
        let Some(list) = game.list.as_mut() else { return };
        let Some(arr) = list.file.get_mut("Cheats").and_then(Value::as_array_mut) else { return };
        if orig_index >= arr.len() {
            return;
        }
        arr.remove(orig_index);
        if let Err(why) = list.save(platform) {
            self.status_note = format!("Could not save cheats: {why}");
        } else {
            self.status_note.clear();
            self.focused_orig_index = None;
            self.cheats_dirty_for = Some(path);
            self.clamp_focus();
        }
    }

    pub fn navigate(&mut self, dir: &str) -> Effect {
        if self.browse_open {
            if self.browse_typing {
                return Effect::Done;
            }
            let sys_len = self.read.as_ref().map_or(1, |r| r.db_systems.len() + 1);
            let files_len = self.browse_visible_indices().len();
            let entries_len = self.browse_entries.len();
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
                    BrowseZone::Mode | BrowseZone::Search => {}
                },
                "down" => match self.browse_zone {
                    BrowseZone::Mode => self.browse_zone = BrowseZone::Systems,
                    BrowseZone::Search => {
                        let multi_games = self.read.as_ref().is_some_and(|r| r.games.len() > 1);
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
                        self.browse_zone = if entries_len > 0 { BrowseZone::Entries } else { BrowseZone::ImportSelected };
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
                    BrowseZone::Files => self.browse_zone = BrowseZone::Systems,
                    BrowseZone::Entries => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Systems },
                    BrowseZone::Target => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Systems },
                    BrowseZone::SelectAll => self.browse_zone = if self.read.as_ref().is_some_and(|r| r.games.len() > 1) { BrowseZone::Target } else { BrowseZone::Files },
                    BrowseZone::ImportSelected => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Systems },
                    BrowseZone::ImportAll => self.browse_zone = BrowseZone::ImportSelected,
                    BrowseZone::Systems => {}
                },
                "right" => match self.browse_zone {
                    BrowseZone::Systems => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Entries },
                    BrowseZone::Files => self.browse_zone = if entries_len > 0 { BrowseZone::Entries } else { BrowseZone::SelectAll },
                    BrowseZone::Mode => {
                        if self.browse_mode_cursor == 0 {
                            self.browse_mode_cursor = 1;
                        } else {
                            self.browse_zone = BrowseZone::Search;
                        }
                    }
                    BrowseZone::Target => self.browse_zone = BrowseZone::SelectAll,
                    BrowseZone::ImportSelected => self.browse_zone = BrowseZone::ImportAll,
                    BrowseZone::Search | BrowseZone::SelectAll | BrowseZone::Entries | BrowseZone::ImportAll => {}
                },
                _ => {}
            }
            return Effect::Done;
        }
        if self.editor_open {
            if !self.editor_typing {
                match dir {
                    "up" if self.editor_field > 0 => self.editor_field -= 1,
                    "down" if self.editor_field < 3 => self.editor_field += 1,
                    "left" if self.editor_field == 3 => self.editor_field = 2,
                    "right" if self.editor_field == 2 => self.editor_field = 3,
                    _ => {}
                }
            }
            return Effect::Done;
        }
        let (_, _, order, _, _, _, _) = self.sorted_groups();
        let has_browse = self.current_game().is_some_and(|g| !g.cht_entries.is_empty()) || self.read.as_ref().is_some_and(|r| !r.db_entries.is_empty());
        match dir {
            "up" => match self.zone {
                Zone::Master => {}
                Zone::Filters => self.zone = Zone::Master,
                Zone::Rows => {
                    let pos = self.focused_orig_index.and_then(|k| order.iter().position(|&x| x == k)).unwrap_or(0);
                    if pos > 0 {
                        self.focused_orig_index = Some(order[pos - 1]);
                    } else {
                        self.zone = Zone::Filters;
                    }
                }
                Zone::DbBrowse => self.zone = Zone::Master,
                Zone::DbUpdate => self.zone = if has_browse { Zone::DbBrowse } else { Zone::Master },
                Zone::AddCard => self.zone = Zone::DbUpdate,
            },
            "down" => match self.zone {
                Zone::Master => self.zone = Zone::Filters,
                Zone::Filters => {
                    if let Some(first) = order.first().copied() {
                        self.focused_orig_index = Some(first);
                        self.zone = Zone::Rows;
                    } else {
                        self.zone = if has_browse { Zone::DbBrowse } else { Zone::AddCard };
                    }
                }
                Zone::Rows => {
                    let pos = self.focused_orig_index.and_then(|k| order.iter().position(|&x| x == k)).unwrap_or(0);
                    if pos + 1 < order.len() {
                        self.focused_orig_index = Some(order[pos + 1]);
                    }
                }
                Zone::DbBrowse => self.zone = Zone::DbUpdate,
                Zone::DbUpdate => self.zone = Zone::AddCard,
                Zone::AddCard => {}
            },
            "left" => match self.zone {
                Zone::Filters => {
                    if self.filter_cursor > 0 {
                        self.filter_cursor -= 1;
                    }
                }
                Zone::DbBrowse | Zone::DbUpdate | Zone::AddCard => {
                    self.zone = if order.is_empty() { Zone::Filters } else { Zone::Rows };
                }
                Zone::Master => self.zone = Zone::Filters,
                Zone::Rows => {}
            },
            "right" => match self.zone {
                Zone::Filters => {
                    if self.filter_cursor + 1 < FILTER_SPECS.len() {
                        self.filter_cursor += 1;
                    } else {
                        self.zone = if has_browse { Zone::DbBrowse } else { Zone::DbUpdate };
                    }
                }
                Zone::Rows => self.zone = if has_browse { Zone::DbBrowse } else { Zone::DbUpdate },
                Zone::DbBrowse | Zone::DbUpdate | Zone::AddCard => {}
                Zone::Master => {}
            },
            _ => {}
        }
        Effect::Done
    }

    pub fn eclipse_act(&mut self, platform: &Platform, action: &str, key: Option<&str>, downloading: bool) -> (Effect, bool) {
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
            return (Effect::Done, false);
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
            return (Effect::Done, false);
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
            return (Effect::Done, false);
        }

        let mut db_toggle = false;
        let eff = match action {
            ACT_MASTER => {
                self.toggle_master();
                Effect::Done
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
                db_toggle = true;
                Effect::Done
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
                let target = key.and_then(|k| k.parse::<usize>().ok()).or(self.focused_orig_index);
                if let Some(idx) = target {
                    self.focused_orig_index = Some(idx);
                    let rows = vec![CardRow::new(ACT_EDIT_ROW, "Edit code\u{2026}"), CardRow::new(ACT_REMOVE_ROW, "Remove from list\u{2026}")];
                    Effect::Page("Cheat options".to_owned(), rows)
                } else {
                    Effect::Done
                }
            }
            ACT_EDIT_ROW => {
                if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()).or(self.focused_orig_index) {
                    self.open_edit_editor(idx);
                }
                Effect::Done
            }
            ACT_REMOVE_ROW => {
                if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()).or(self.focused_orig_index) {
                    let name = resolve_game_cheats_name(self.current_game(), idx);
                    Effect::Ask(confirm("Remove this cheat?", &[&name, "This deletes it from the game's cheat file."]), format!("{ASK_REMOVE_PREFIX}{idx}"))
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
            ACT_AUTO_TRIM => {
                self.auto_trim_planned = !self.auto_trim_planned;
                self.status_note = if self.auto_trim_planned {
                    "Auto-Trim DB [Planned] toggled on.".to_owned()
                } else {
                    "Auto-Trim DB [Planned] toggled off.".to_owned()
                };
                Effect::Done
            }
            ACT_TRIM_DB => {
                let unowned = self.read.as_ref().map_or(0, |r| r.db_game_matches.iter().filter(|m| m.is_none()).count());
                if unowned == 0 {
                    self.status_note = "All local .cht files already match your library.".to_owned();
                    Effect::Done
                } else {
                    Effect::Ask(
                        confirm(
                            "Trim unowned cheat files?",
                            &[&format!("Removes {unowned} .cht file(s) with no matching ROM in your library."), "You can re-download the database anytime."],
                        ),
                        ASK_TRIM_DB.to_owned(),
                    )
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
            ACT_INLINE_SAVE => {
                self.save_inline_editor(platform);
                Effect::Done
            }
            ACT_INLINE_DUP => {
                self.duplicate_focused_cheat(platform);
                Effect::Done
            }
            ACT_TOGGLE | "activate" => {
                if let Some(k) = key {
                    if let Ok(idx) = k.parse::<usize>() {
                        self.toggle_cheat(platform, idx);
                        return (Effect::Done, false);
                    }
                }
                match self.zone {
                    Zone::Master => self.toggle_master(),
                    Zone::Filters => {
                        let fk = FILTER_SPECS[self.filter_cursor.min(FILTER_SPECS.len() - 1)].0;
                        self.choose_filter(fk);
                    }
                    Zone::Rows => {
                        if let Some(idx) = self.focused_orig_index {
                            self.toggle_cheat(platform, idx);
                        }
                    }
                    Zone::DbBrowse => self.open_browse(),
                    Zone::DbUpdate => {
                        let _ = downloading;
                        db_toggle = true;
                    }
                    Zone::AddCard => self.open_add_editor(),
                }
                Effect::Done
            }
            _ => Effect::Done,
        };
        (eff, db_toggle)
    }

    pub fn answer(&mut self, asked: &str, yes: bool, platform: &Platform) {
        if asked == ASK_TRIM_DB {
            if yes {
                self.trim_unowned_db();
            }
            return;
        }
        if let Some(rest) = asked.strip_prefix(ASK_REMOVE_PREFIX) {
            if yes {
                if let Ok(idx) = rest.parse::<usize>() {
                    self.remove_cheat(platform, idx);
                }
            }
        }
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

        let Some(game) = self.current_game() else {
            let db_copy = if let Some(err) = read.db_error.as_ref() {
                err.clone()
            } else if !read.exists {
                format!("No cheat database found at {}.", read.directory)
            } else {
                format!("Database holds {} files in {}.", grouped(read.files), read.directory)
            };
            let has_browse = !read.db_entries.is_empty();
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
                "masterOn": self.master_on,
                "masterLabel": if self.master_on { "Cheats on" } else { "Cheats off" },
                "masterFocused": false,
                "filters": [],
                "sortCaption": SORT_CAPTION,
                "groups": [],
                "inspector": { "empty": true, "eyebrow": "FOCUSED CHEAT", "name": "No game selected", "stateTag": "", "stateActive": false, "code": "", "decoded": "", "sentence": "", "facts": [] },
                "dbCard": { "title": "Local cheat database", "attributionTag": short_attribution(&read.attribution, read.exists), "meterPct": 0.0, "copy": db_copy, "showBrowse": has_browse, "browseLabel": format!("Browse {} files\u{2026}", grouped(read.db_entries.len())), "browseFocused": has_browse && self.zone == Zone::DbBrowse, "updateLabel": if downloading { "Stop download" } else if read.exists { "Update database\u{2026}" } else { "Get database\u{2026}" }, "updateFocused": !has_browse || self.zone == Zone::DbUpdate, "downloading": downloading, "statusNote": self.status_note },
                "addCard": { "pill": "VIEW", "title": "Add a cheat code\u{2026}", "copy": "Open a supported game to add codes.", "focused": false },
                "positionCounter": "0 of 0",
                "overlayOpen": self.browse_open,
                "browseOpen": self.browse_open,
                "editorOpen": false,
                "percentSuffix": "%",
                "actionLines": if self.browse_typing { format!("stopTyping {:?}\n", UiButton::Back) } else if self.browse_open { format!("closeOverlay {:?}\nprevFilter {:?}\nnextFilter {:?}\n", UiButton::Back, UiButton::PageUp, UiButton::PageDown) } else { format!("{ACT_BROWSE} {:?}\n", UiButton::Search) },
                "eraseIcon": ERASE_ICON,
                "footerHelp": [
                    { "button": UiButton::Back.index() as i32, "label": if self.browse_open { "Close" } else { "Back" }, "enabled": true }
                ],
            });
            self.insert_browse_fields(read, None, &mut out);
            return out;
        };

        let (db_group, yours_group, order, total, db_count, yours_count, active_count) = self.sorted_groups();
        let all_resolved = resolve_game_cheats(game);
        let focused_orig = self.focused_orig_index.filter(|k| order.contains(k)).or_else(|| order.first().copied());
        let focused_pos = focused_orig.and_then(|k| order.iter().position(|&x| x == k));
        let is_live_session = !self.session_game.is_empty() && self.session_game == game.path;

        let trail = eclipse_trail(&["Consoles", &game.console_name, &game.title, "Cheats"]);
        let db_match_text = match &game.db_file {
            Some((_, name, _)) => format!("Database match: {name}.cht"),
            None => "Database: No match".to_owned(),
        };
        let active_summary = format!("{active_count} of {total} active");
        let applied_sub = if !self.master_on {
            "Master switch is off".to_owned()
        } else if is_live_session {
            "Applied live to session".to_owned()
        } else {
            "Applied on next launch".to_owned()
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
        let inspector = match focused_cheat {
            Some(c) => {
                let takes_effect = if !self.master_on {
                    "Paused while master switch is off"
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
                    "eyebrow": "FOCUSED CHEAT",
                    "name": c.name,
                    "stateTag": c.state_tag,
                    "stateActive": c.on,
                    "code": c.code,
                    "decoded": c.decoded,
                    "sentence": c.desc,
                    "facts": facts,
                })
            }
            None => json!({
                "empty": true,
                "eyebrow": "FOCUSED CHEAT",
                "name": if total == 0 { "No cheats in this game's list" } else { "No cheats match this filter" },
                "stateTag": "",
                "stateActive": false,
                "code": "\u{2014}",
                "decoded": "",
                "sentence": if total == 0 {
                    "Add a custom code with VIEW or import cheats from a matching database file."
                } else {
                    "Choose another filter tab with LB or RB."
                },
                "facts": [
                    { "label": "Core codec", "value": game.codecs_summary, "mono": false, "planet": game.planet }
                ],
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
                Zone::Master => if self.master_on { "Turn off all" } else { "Turn on all" },
                Zone::Filters => "Apply filter",
                Zone::Rows => focused_cheat.map_or("Toggle", |c| if c.on { "Turn off" } else { "Turn on" }),
                Zone::DbBrowse => "Browse file",
                Zone::DbUpdate => if downloading { "Stop" } else { "Update" },
                Zone::AddCard => "Add code",
            };
            eclipse_help_entry(&mut help, UiButton::Accept, None, a_label);
            if self.zone == Zone::Rows && focused_cheat.is_some() {
                eclipse_help_entry(&mut help, UiButton::Screensaver, None, "Edit or remove\u{2026}");
            }
            if cht_total > 0 || !read.db_entries.is_empty() {
                eclipse_help_entry(&mut help, UiButton::Search, None, "Browse file");
            }
            eclipse_help_entry(&mut help, UiButton::Options, None, "Add code");
            eclipse_help_entry(&mut help, UiButton::PageUp, Some(UiButton::PageDown), "Filter");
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
            format!(
                "{ACT_MASTER} {:?}\nprevFilter {:?}\nnextFilter {:?}\nprevGame {:?}\nnextGame {:?}\n{ACT_BROWSE} {:?}\n{ACT_ADD} {:?}\n{ACT_MORE} {:?}\n",
                UiButton::Menu,
                UiButton::PageUp,
                UiButton::PageDown,
                UiButton::First,
                UiButton::Last,
                UiButton::Search,
                UiButton::Options,
                UiButton::Screensaver,
            )
        };

        let focused_row_y = if let Some(pos) = focused_pos {
            let db_len = db_group.len();
            let mut y = 8i64;
            if db_len > 0 {
                y += 28;
                if pos < db_len {
                    y += pos as i64 * 79;
                } else {
                    y += db_len as i64 * 79 - 9 + 18 + 28 + (pos - db_len) as i64 * 79;
                }
            } else if !yours_group.is_empty() {
                y += 28 + pos as i64 * 79;
            }
            y
        } else {
            0
        };

        let mut system_counts: Vec<(String, String, usize)> = Vec::new();
        for g in &read.games {
            if let Some(entry) = system_counts.iter_mut().find(|(id, _, _)| id == &g.console_id) {
                entry.2 += 1;
            } else {
                system_counts.push((g.console_id.clone(), g.console_name.clone(), 1));
            }
        }
        let mut system_filters = vec![json!({
            "id": "",
            "objectName": "cheatsSysFilter.all",
            "label": "All Systems",
            "displayLabel": "All Systems",
            "count": read.games.len(),
            "active": self.system_filter.is_empty(),
            "planned": false,
        })];
        for (id, label, count) in system_counts {
            system_filters.push(json!({
                "id": id,
                "objectName": format!("cheatsSysFilter.{id}"),
                "label": label,
                "displayLabel": label,
                "count": count,
                "active": self.system_filter.eq_ignore_ascii_case(&id),
                "planned": false,
            }));
        }
        system_filters.push(json!({
            "id": "ps2",
            "objectName": "cheatsSysFilter.ps2",
            "label": "PS2 PNACH",
            "displayLabel": "PS2 PNACH [Planned]",
            "count": 0,
            "active": false,
            "planned": true,
        }));
        let games_strip: Vec<Value> = read
            .games
            .iter()
            .filter(|g| self.system_filter.is_empty() || g.console_id.eq_ignore_ascii_case(&self.system_filter))
            .map(|g| {
                let g_all = resolve_game_cheats(g);
                let g_active = g_all.iter().filter(|c| c.on).count();
                json!({
                    "path": g.path,
                    "title": g.title,
                    "systemBadge": g.system_badge,
                    "activeCount": g_active,
                    "totalCount": g_all.len(),
                    "countLine": format!("{} \u{00B7} {}/{} on", g.system_badge, g_active, g_all.len()),
                    "selected": g.path == game.path,
                })
            })
            .collect();
        let unowned_db_count = read.db_game_matches.iter().filter(|m| m.is_none()).count();
        let inline_editor = json!({
            "heading": "INLINE CODE EDITOR",
            "desc": self.inline_desc,
            "code": self.inline_code,
            "notes": self.inline_notes,
            "descPlaceholder": "Description (e.g. Infinite lives)",
            "codePlaceholder": "Multi-line code (e.g. 7E00F2:04)",
            "notesPlaceholder": "Notes [Planned]",
            "saveLabel": "Save Changes",
            "duplicateLabel": "Duplicate",
            "deleteLabel": "Delete",
            "codecLabel": game.codecs_summary,
            "plannedCodec": "PS2 PNACH [Planned]",
            "error": self.inline_error,
            "hasFocused": focused_cheat.is_some(),
            "statusNote": self.status_note,
        });
        let ui_labels = json!({
            "liveSearchLabel": "Live Cheat Search",
            "autoTrimLabel": if self.auto_trim_planned { "Auto-Trim DB: ON [Planned]" } else { "Auto-Trim DB [Planned]" },
            "trimNowLabel": "Trim Unowned Games Now",
            "systemsHeading": "SYSTEMS",
            "gamesHeading": "GAMES",
            "addCustomLabel": "+ Add Custom Cheat",
            "browseLibretroLabel": "Browse Libretro Cheats",
            "disableAllLabel": "Disable All",
        });
        let db_card = json!({
            "title": "Local cheat database",
            "attributionTag": short_attribution(&read.attribution, read.exists),
            "dbBadge": "Libretro DB [Live] \u{00B7} + ~1,480 PNACH [Planned]",
            "meterPct": meter_pct,
            "copy": db_copy,
            "showBrowse": cht_total > 0 || !read.db_entries.is_empty(),
            "browseLabel": if cht_total > 0 { format!("Browse {cht_total} in file\u{2026}") } else { format!("Browse {} files\u{2026}", grouped(read.db_entries.len())) },
            "browseFocused": self.zone == Zone::DbBrowse,
            "updateLabel": if downloading { "Stop download" } else if read.exists { "Update database\u{2026}" } else { "Get database\u{2026}" },
            "updateFocused": self.zone == Zone::DbUpdate,
            "downloading": downloading,
            "statusNote": self.status_note,
            "unownedCount": unowned_db_count,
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
            "focusedRowY": focused_row_y,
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
            "masterHint": "MENU",
            "masterOn": self.master_on,
            "masterLabel": if self.master_on { "Cheats on" } else { "Cheats off" },
            "masterFocused": self.zone == Zone::Master,
            "filters": filters,
            "systemFilters": system_filters,
            "gamesStrip": games_strip,
            "autoTrimPlanned": self.auto_trim_planned,
            "canDisableAll": active_count > 0,
            "canLiveSearch": is_live_session,
            "inlineEditor": inline_editor,
            "ui": ui_labels,
            "sortCaption": SORT_CAPTION,
            "groups": groups,
            "emptyStateWords": if total == 0 { "No cheats in this game's list yet." } else { "No cheats match this filter." },
            "inspector": inspector,
            "dbCard": db_card,
            "addCard": add_card,
            "positionCounter": position_counter,
        });
        let zone_code = match self.zone {
            Zone::Master => 0i32,
            Zone::Filters => 1,
            Zone::Rows => 2,
            Zone::DbBrowse => 3,
            Zone::DbUpdate => 4,
            Zone::AddCard => 5,
        };
        {
            let obj = out.as_object_mut().expect("object");
            obj.insert("zoneCode".into(), Value::from(zone_code));
            obj.insert("focusedOrigIndex".into(), Value::from(focused_orig.map_or(-1i32, |i| i as i32)));
            obj.insert("focusedVisualIndex".into(), Value::from(focused_pos.map_or(-1i32, |i| i as i32)));
            obj.insert("editorOpen".into(), Value::Bool(self.editor_open));
            obj.insert("editorTitle".into(), Value::String(if self.editor_edit_orig.is_some() { "Edit cheat code" } else { "Add a cheat code" }.to_owned()));
            obj.insert("editorSubtitle".into(), Value::String(format!("Saved to {} for {}", game.list_path_display, game.console_name)));
            obj.insert("editorField".into(), Value::from(self.editor_field));
            obj.insert("editorTyping".into(), Value::Bool(self.editor_typing));
            obj.insert("editorDesc".into(), Value::String(self.editor_desc.clone()));
            obj.insert("editorCode".into(), Value::String(self.editor_code.clone()));
            obj.insert("editorError".into(), Value::String(self.editor_error.clone()));
            obj.insert("editorDescLabel".into(), Value::String("Description".to_owned()));
            obj.insert("editorDescHint".into(), Value::String("e.g. Infinite lives".to_owned()));
            obj.insert("editorCodeLabel".into(), Value::String("Cheat code".to_owned()));
            obj.insert("editorCodeHint".into(), Value::String("e.g. 7E00F2:04 or DD62-6DAD".to_owned()));
            obj.insert("editorSaveLabel".into(), Value::String(if self.editor_edit_orig.is_some() { "Save changes" } else { "Add to list" }.to_owned()));
            obj.insert("editorCancelLabel".into(), Value::String("Cancel".to_owned()));
            obj.insert("eraseIcon".into(), Value::String(ERASE_ICON.to_owned()));
            obj.insert("footerHelp".into(), Value::Array(help));
        }
        self.insert_browse_fields(read, Some(game), &mut out);
        out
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
        EclipseGame {
            path: "/roms/snes/Chrono Trigger (USA).sfc".to_owned(),
            title: "Chrono Trigger".to_owned(),
            console_id: "snes".to_owned(),
            console_name: "Super Nintendo".to_owned(),
            system_badge: "SNES".to_owned(),
            list_console: "snes".to_owned(),
            core_name: "Venus".to_owned(),
            planet: 1,
            cover: String::new(),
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
            list: Some(List {
                name: "Chrono Trigger".to_owned(),
                category: "cheats".to_owned(),
                file: json!({
                    "Cheats": [
                        { "Kind": "RamPoke", "Description": "Start disabled", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "7E00F0", "Value": "01", "Width": 1, "Type": "Set" }] },
                        { "Kind": "RamPoke", "Description": "Infinite lives", "Enabled": true, "Writes": [{ "Space": "CpuBus", "Address": "7E00F2", "Value": "04", "Width": 1, "Type": "Set" }] },
                        { "Kind": "RamPoke", "Description": "Fast dash", "Enabled": false, "Writes": [{ "Space": "CpuBus", "Address": "7E00A4", "Value": "02", "Width": 1, "Type": "Set" }] },
                        { "Kind": "RamPoke", "Description": "Double speed", "Enabled": true, "Writes": [{ "Space": "CpuBus", "Address": "7E00A4", "Value": "04", "Width": 1, "Type": "Set" }] }
                    ]
                }),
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
    fn eclipse_v2_disable_all_system_filter_and_inline_editor_work() {
        let world = emusen_client_fixture::World::new("models-cheats-v2-inline");
        let platform = Platform::load(emusen_client_fixture::library()).unwrap();
        let mut s = state_with_sample();
        let proj = s.projection(false);
        assert_eq!(proj["canDisableAll"], true);
        assert_eq!(proj["systemFilters"].as_array().unwrap().len(), 3);
        assert_eq!(proj["systemFilters"][2]["planned"], true);
        assert_eq!(proj["gamesStrip"].as_array().unwrap().len(), 1);
        assert_eq!(proj["dbCard"]["dbBadge"], "Libretro DB [Live] \u{00B7} + ~1,480 PNACH [Planned]");

        s.eclipse_act(&platform, ACT_DISABLE_ALL, None, false);
        assert_eq!(s.projection(false)["canDisableAll"], false);
        assert_eq!(s.projection(false)["activeSummary"], "0 of 4 active");

        s.set_field(2, "Custom inline cheat");
        s.set_field(3, "7E00F2:09\n7E00F3:01");
        s.eclipse_act(&platform, ACT_INLINE_SAVE, None, false);
        assert_eq!(s.inline_error, "");
        assert_eq!(s.projection(false)["inspector"]["name"], "Custom inline cheat");
        let _ = world;
    }
}
