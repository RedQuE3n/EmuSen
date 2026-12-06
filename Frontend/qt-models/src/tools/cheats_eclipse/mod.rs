//! Eclipse `#21` Cheats backend: grouped list, inspector, local database card, browser, and code editor.

mod cht_io;
mod codec;
mod db_cache;
mod input;
mod mutations;
mod navigation;
mod projection;
#[cfg(test)]
mod tests;

pub use codec::{entries_to_cht_write_request, parse_user_cheat};
pub use db_cache::{ensure_initial_cht, load_cached_db, read_combined, read_eclipse, read_eclipse_for, CachedCheatDb, CheatDbIndex};
pub(crate) use db_cache::read_eclipse_with_cache;
#[allow(unused_imports)]
pub(crate) use db_cache::dir_stamp;

use codec::NormWrite;
#[cfg(test)]
use tests::test_counters;

use crate::cheats::List;
use crate::question::Question;
use emusen_crystal_client::shapes::CheatCodecs;
use emusen_platform_client::cheats::CheatsDatabase;
use serde_json::Value;
use std::collections::BTreeSet;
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

/// Follow-up worker action requested by `State::eclipse_act` for `tools/cheats.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActFollowup {
    None,
    ToggleDownload,
    PrunePreview,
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
