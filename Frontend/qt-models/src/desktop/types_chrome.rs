use crate::library::{GameFacts, ALL};
use crate::words;
use serde_json::{json, Value};

/// Pure Rust filter/sort/selection state for Desktop Mode projections and unit testing.
#[derive(Clone, Debug)]
pub struct DesktopState {
    pub view: i32,
    pub sidebar_open: bool,
    pub inspector_open: bool,
    pub drawer_open: bool,
    pub drawer_tab: i32,
    pub debug_docked: bool,
    pub console_key: String,
    pub filter_key: String,
    pub search_query: String,
    pub console_filter: String,
    pub console_scope: i32,
    pub sort_index: i32,
    pub sort_ascending: bool,
    pub selected_key: String,
    pub marked_keys: Vec<String>,
    pub settings_tool_index: i32,
    pub settings_filter: String,
    pub settings_modified_only: bool,
}

impl Default for DesktopState {
    fn default() -> Self {
        DesktopState {
            view: 0,
            sidebar_open: true,
            inspector_open: true,
            drawer_open: false,
            drawer_tab: 0,
            debug_docked: false,
            console_key: ALL.to_owned(),
            filter_key: ALL.to_owned(),
            search_query: String::new(),
            console_filter: String::new(),
            console_scope: 1,
            sort_index: 0,
            sort_ascending: true,
            selected_key: String::new(),
            marked_keys: Vec::new(),
            settings_tool_index: -1,
            settings_filter: String::new(),
            settings_modified_only: false,
        }
    }
}

impl DesktopState {
    pub fn set_view(&mut self, view: i32) -> bool {
        let clamped = view.clamp(0, 3);
        if self.view != clamped {
            self.view = clamped;
            true
        } else {
            false
        }
    }

    pub fn toggle_mark(&mut self, path: &str) {
        if path.is_empty() {
            return;
        }
        if let Some(pos) = self.marked_keys.iter().position(|k| k == path) {
            self.marked_keys.remove(pos);
        } else {
            self.marked_keys.push(path.to_owned());
        }
    }

    pub fn mark_all(&mut self, visible_paths: &[String]) {
        if visible_paths.is_empty() {
            return;
        }
        let all_selected = visible_paths.iter().all(|p| self.marked_keys.contains(p));
        if all_selected {
            self.marked_keys.retain(|k| !visible_paths.contains(k));
        } else {
            for p in visible_paths {
                if !self.marked_keys.contains(p) {
                    self.marked_keys.push(p.clone());
                }
            }
        }
    }

    pub fn clear_marks(&mut self) {
        self.marked_keys.clear();
    }
}

/// Live or snapshot info about the running emulation session for Desktop Mode projections.
#[derive(Clone, Debug, Default)]
pub struct SessionSnapshot {
    pub running: bool,
    pub paused: bool,
    pub game: String,
    pub console: String,
    pub fps_words: String,
    pub status: String,
    pub slot: u32,
    pub speed: u32,
    pub master_cheats: bool,
    pub card_facts: String,
}

/// Cached per-game inspector details fetched off the GUI thread.
#[derive(Clone, Debug, Default)]
pub struct CachedInspector {
    pub path: String,
    pub facts: GameFacts,
    pub size_bytes: Option<u64>,
    pub cheats_count: usize,
    pub states: Vec<crate::game_page::State>,
}

/// Structured Workspace projection shared by `DesktopModel` JSON serialization and `ThemeFeed`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopPlace {
    pub key: String,
    pub label: String,
    pub count: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopConsole {
    pub key: String,
    pub name: String,
    pub full_name: String,
    pub maker: String,
    pub year: i32,
    pub games: i32,
    pub played: i32,
    pub engine: String,
    pub engine_kind: String,
    pub planet: i32,
    pub libretro: bool,
    pub has_games: bool,
    pub screen: String,
    pub hue: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopFilter {
    pub key: String,
    pub label: String,
    pub count: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopSort {
    pub index: i32,
    pub label: String,
    pub key: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopGame {
    pub key: String,
    pub title: String,
    pub system: String,
    pub console: String,
    pub core: String,
    pub planet: i32,
    pub libretro: bool,
    pub year: String,
    pub genre: String,
    pub subtitle: String,
    pub played_words: String,
    pub played_seconds: i64,
    pub last_played_words: String,
    pub favourite: bool,
    pub marked: bool,
    pub resume_ready: bool,
    pub badge: String,
    pub cover: String,
    pub hero: String,
    pub swatch: Value,
    pub format: String,
    pub states_count: i32,
    pub states_label: String,
    pub status_label: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopStateEntry {
    pub path: String,
    pub label: String,
    pub when_words: String,
    pub picture: String,
    pub is_auto: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopWorkspaceData {
    pub theme_name: String,
    pub status_text: String,
    pub status_summary: String,
    pub mode_badge: String,
    pub big_picture_hint: String,
    pub status_hints: String,
    pub counts_line: String,
    pub controllers_line: String,
    pub marked_count: i32,
    pub all_marked: bool,
    pub count: i32,
    pub total_count: i32,
    pub summary_line: String,
    pub empty_words: String,
    pub active_heading: String,
    pub active_core: String,
    pub active_planet: i32,
    pub active_screen: String,
    pub has_selection: bool,
    pub effective_selected: String,
    pub inspector_title: String,
    pub inspector_subtitle: String,
    pub inspector_console: String,
    pub inspector_system: String,
    pub inspector_core: String,
    pub inspector_core_line: String,
    pub inspector_planet: i32,
    pub inspector_libretro: bool,
    pub inspector_played_words: String,
    pub inspector_players: String,
    pub inspector_genre: String,
    pub inspector_description: String,
    pub inspector_file_name: String,
    pub inspector_folder_path: String,
    pub inspector_size_words: String,
    pub inspector_favourite: bool,
    pub inspector_running: bool,
    pub inspector_cover: String,
    pub inspector_hero: String,
    pub inspector_swatch: Value,
    pub inspector_states_count: i32,
    pub inspector_states_heading: String,
    pub inspector_package_words: String,
    pub inspector_cheats_words: String,
    pub places: Vec<DesktopPlace>,
    pub consoles: Vec<DesktopConsole>,
    pub filters: Vec<DesktopFilter>,
    pub sorts: Vec<DesktopSort>,
    pub letters: Vec<String>,
    pub games: Vec<DesktopGame>,
    pub inspector_states: Vec<DesktopStateEntry>,
    pub visible_paths: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopPlayingSlot {
    pub slot: i32,
    pub exists: bool,
    pub when: String,
    pub picture: String,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopPlayingCheat {
    pub index: i32,
    pub description: String,
    pub on: bool,
    pub code: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopPlayingConsoleOption {
    pub key: String,
    pub label: String,
    pub value: String,
    pub display_value: String,
    pub choice_count: i32,
    pub choices: Vec<String>,
    pub choice_labels: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopPlayingRewindMark {
    pub frame: f64,
    pub label: String,
    pub short: String,
    pub picture: String,
    pub now: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopPlayingData {
    pub running: bool,
    pub paused: bool,
    pub game: String,
    pub system: String,
    pub title: String,
    pub console: String,
    pub core: String,
    pub planet: i32,
    pub fps_words: String,
    pub status: String,
    pub slot: i32,
    pub speed: i32,
    pub master_cheats: bool,
    pub has_rewind: bool,
    pub latest_rewind_frame: f64,
    pub slots: Vec<DesktopPlayingSlot>,
    pub cheats: Vec<DesktopPlayingCheat>,
    pub console_options: Vec<DesktopPlayingConsoleOption>,
    pub rewind_marks: Vec<DesktopPlayingRewindMark>,
}

/// Output bundle of `project_desktop`.
#[derive(Clone, Debug)]
pub struct DesktopProjection {
    pub consoles_json: String,
    pub games_json: String,
    pub inspector_json: String,
    pub playing_json: String,
    pub status_text: String,
    pub mode_badge: String,
    pub status_summary: String,
    pub effective_selected: String,
    pub visible_paths: Vec<String>,
    pub all_marked: bool,
}

pub(super) const SORT_LABELS: [&str; 7] = words::DESKTOP_SORT_LABELS;
pub(super) const SORT_KEYS: [&str; 7] = ["title", "console", "core", "year", "genre", "played", "states"];
pub(super) const TOOL_KEYS: [&str; 7] = ["cores", "shaders", "packages", "scraper", "library", "themes", "debug"];

/// Static dictionary of every user-facing string and icon path in Reference Desktop Mode.
pub fn chrome_json() -> String {
    let mut map = serde_json::Map::new();
    let merge = |dst: &mut serde_json::Map<String, Value>, part: Value| {
        if let Value::Object(obj) = part {
            dst.extend(obj);
        }
    };
    merge(
        &mut map,
        json!({
            "wordmark": words::NAME,
            "navTabs": words::DESKTOP_NAV_TABS,
            "viewModes": words::DESKTOP_VIEW_MODES,
            "searchPlaceholder": words::DESKTOP_SEARCH_PLACEHOLDER,
            "bigPictureLabel": words::DESKTOP_BIG_PICTURE_LABEL,
            "bigPictureHint": words::DESKTOP_BIG_PICTURE_HINT,
            "resumeLabel": words::DESKTOP_RESUME_LABEL,
            "sidebarTip": words::DESKTOP_SIDEBAR_TIP,
            "inspectorTip": words::DESKTOP_INSPECTOR_TIP,
            "constellationHeading": words::DESKTOP_CONSTELLATION_HEADING,
            "continueLabel": words::CONTINUE_ENTRY,
            "allGamesLabel": words::DESKTOP_ALL_GAMES_LABEL,
            "favouritesLabel": words::FAVOURITES_FILTER,
            "recentLabel": words::DESKTOP_RECENT_LABEL,
            "consolesHeading": words::DESKTOP_CONSOLES_HEADING,
            "scopeAll": words::ALL,
            "scopeActive": words::DESKTOP_SCOPE_ACTIVE,
            "consoleFilterPlaceholder": words::DESKTOP_CONSOLE_FILTER_PLACEHOLDER,
            "idleStatus": words::DESKTOP_IDLE_STATUS,
            "runningStatus": words::DESKTOP_RUNNING_STATUS,
            "pausedStatus": words::DESKTOP_PAUSED_STATUS,
            "noControllers": words::DESKTOP_NO_CONTROLLERS,
            "batchGuaranteeTitle": words::DESKTOP_BATCH_GUARANTEE_TITLE,
            "contractNote": words::DESKTOP_CONTRACT_NOTE
        }),
    );
    merge(
        &mut map,
        json!({
            "filters": [
                { "key": "all", "label": words::ALL },
                { "key": "favourites", "label": words::FAVOURITES_FILTER },
                { "key": "resume", "label": words::DESKTOP_FILTER_RESUME_READY },
                { "key": "unplayed", "label": words::DESKTOP_FILTER_UNPLAYED }
            ],
            "sortLabel": words::DESKTOP_SORT_LABEL,
            "sortOptions": SORT_LABELS,
            "consoleOptionsLabel": words::DESKTOP_CONSOLE_OPTIONS_LABEL,
            "resumeBadge": words::DESKTOP_RESUME_BADGE,
            "emptyLibrary": words::NO_GAMES,
            "emptyFiltered": words::NO_GAMES_FOUND,
            "inspectorHeading": words::DESKTOP_INSPECTOR_HEADING,
            "playLabel": words::DESKTOP_PLAY_LABEL,
            "resumeSlotLabel": words::DESKTOP_RESUME_LABEL,
            "saveStatesLabel": words::DESKTOP_SAVE_STATES_LABEL,
            "noStatesLabel": words::DESKTOP_NO_STATES_LABEL,
            "programFactsLabel": words::DESKTOP_PROGRAM_FACTS_LABEL,
            "factCore": words::DESKTOP_FACT_CORE,
            "factPlayed": words::DESKTOP_FACT_PLAYED,
            "factPlayers": words::DESKTOP_FACT_PLAYERS,
            "factGenre": words::DESKTOP_FACT_GENRE,
            "factFile": words::DESKTOP_FACT_FILE,
            "factSize": words::DESKTOP_FACT_SIZE,
            "factLastPlayed": words::DESKTOP_FACT_LAST_PLAYED,
            "favouriteLabel": words::DESKTOP_FAVOURITE_LABEL,
            "unfavouriteLabel": words::DESKTOP_UNFAVOURITE_LABEL,
            "detailsLabel": words::DESKTOP_DETAILS_LABEL,
            "folderLabel": words::DESKTOP_FOLDER_LABEL,
            "libretroSuffix": words::DESKTOP_LIBRETRO_SUFFIX,
            "nativeSuffix": words::DESKTOP_NATIVE_SUFFIX
        }),
    );
    merge(
        &mut map,
        json!({
            "tableHeading": words::DESKTOP_TABLE_HEADING,
            "clearFiltersLabel": words::DESKTOP_CLEAR_FILTERS_LABEL,
            "columns": words::DESKTOP_TABLE_COLUMNS,
            "sortAsc": words::DESKTOP_SORT_ASC,
            "sortDesc": words::DESKTOP_SORT_DESC,
            "statusResume": words::DESKTOP_RESUME_LABEL,
            "statusFav": words::DESKTOP_FAVOURITE_LABEL,
            "statusReady": words::DESKTOP_STATUS_READY,
            "selectedSuffix": words::DESKTOP_SELECTED_SUFFIX,
            "clearSelectionLabel": words::DESKTOP_CLEAR_LABEL,
            "batchMarkFav": words::DESKTOP_FAVOURITE_LABEL,
            "batchUnmarkFav": words::DESKTOP_UNMARK_FAV_LABEL,
            "batchPage": words::DESKTOP_DETAILS_LABEL,
            "batchPlay": words::DESKTOP_PLAY_LABEL,
            "batchClear": words::DESKTOP_CLEAR_LABEL,
            "dash": words::DESKTOP_DASH
        }),
    );
    merge(
        &mut map,
        json!({
            "stripLibrary": words::LIBRARY_SECTION,
            "stripPause": words::DESKTOP_STRIP_PAUSE,
            "stripResume": words::DESKTOP_RESUME_LABEL,
            "stripRewind": words::DESKTOP_STRIP_REWIND,
            "stripStates": words::DESKTOP_STRIP_STATES,
            "stripShaders": words::DESKTOP_STRIP_SHADERS,
            "stripCheats": words::DESKTOP_STRIP_CHEATS,
            "stripDebug": words::DESKTOP_STRIP_DEBUG,
            "stripControls": words::OPTIONS,
            "stripScreenshot": words::DESKTOP_STRIP_SHOT,
            "stripFullscreen": words::DESKTOP_STRIP_FULLSCREEN,
            "stripBigPicture": words::DESKTOP_BIG_PICTURE_LABEL,
            "drawerTabs": words::DESKTOP_DRAWER_TABS,
            "quickSaveLabel": words::DESKTOP_QUICK_SAVE_LABEL,
            "quickLoadLabel": words::DESKTOP_QUICK_LOAD_LABEL,
            "slotPrefix": words::DESKTOP_SLOT_PREFIX,
            "emptySlotLabel": words::DESKTOP_EMPTY_SLOT_LABEL,
            "rewindNowLabel": words::DESKTOP_REWIND_AVAILABLE,
            "noRewindLabel": words::DESKTOP_NO_REWIND_LABEL,
            "masterCheatsLabel": words::DESKTOP_MASTER_CHEATS_LABEL,
            "noCheatsLabel": words::DESKTOP_NO_CHEATS_LABEL,
            "shadersHeading": words::DESKTOP_SHADERS_HEADING,
            "noDisplayRowsLabel": words::DESKTOP_NO_DISPLAY_ROWS_LABEL,
            "speedLabel": words::DESKTOP_SPEED_LABEL,
            "speeds": [
                { "percent": 25, "label": "25%" },
                { "percent": 100, "label": "100%" },
                { "percent": 300, "label": "300%" },
                { "percent": 0, "label": words::DESKTOP_SPEED_MAX_LABEL }
            ],
            "swapPlayersLabel": words::DESKTOP_SWAP_PLAYERS_LABEL,
            "restartLabel": words::DESKTOP_RESTART_LABEL,
            "quitGameLabel": words::DESKTOP_QUIT_GAME_LABEL
        }),
    );
    merge(
        &mut map,
        json!({
            "settingsFilterPlaceholder": words::DESKTOP_SETTINGS_FILTER_PLACEHOLDER,
            "settingsHeading": words::DESKTOP_SETTINGS_HEADING,
            "toolsHeading": words::DESKTOP_TOOLS_HEADING,
            "modifiedOnlyLabel": words::DESKTOP_MODIFIED_ONLY_LABEL,
            "backLabel": words::DESKTOP_BACK_LABEL,
            "themesHeading": words::DESKTOP_THEMES_HEADING,
            "themesSubtitle": words::DESKTOP_THEMES_SUBTITLE,
            "useThemeLabel": words::DESKTOP_USE_THEME_LABEL,
            "inUseLabel": words::DESKTOP_IN_USE_LABEL,
            "dualFaceBadge": words::DESKTOP_DUAL_FACE_BADGE,
            "bigPictureBadge": words::DESKTOP_BIG_PICTURE_BADGE,
            "esdeBadge": words::DESKTOP_ESDE_BADGE,
            "navObjectNames": ["desktopNavLibrary", "desktopNavTable", "desktopNavSettings", "desktopNavDebug"],
            "allKey": "all",
            "sep": " · ",
            "percent": "%",
            "batteryPrefix": "BAT ",
            "checkThemeLabel": words::DESKTOP_CHECK_THEME_LABEL,
            "toolsList": [
                { "key": "cores", "label": words::HOME_PLACES[4] },
                { "key": "shaders", "label": words::DESKTOP_STRIP_SHADERS },
                { "key": "packages", "label": words::HOME_PLACES[2] },
                { "key": "scraper", "label": words::HOME_PLACES[1] },
                { "key": "library", "label": words::DESKTOP_LIBRARY_MANAGER_LABEL },
                { "key": "themes", "label": words::DESKTOP_THEMES_HEADING },
                { "key": "debug", "label": words::DESKTOP_SYSTEM_DEBUG_LABEL }
            ],
            "aboutDetailHeading": words::DESKTOP_ABOUT_DETAIL_HEADING,
            "statusHints": words::DESKTOP_STATUS_HINTS,
            "icons": {
                "search": "M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0 -14M16.5 16.5L21 21",
                "heart": "M12 20s-7-4.5-9-9a5 5 0 0 1 9-3a5 5 0 0 1 9 3c-2 4.5-9 9-9 9z",
                "play": "M7 5l12 7l-12 7z",
                "pause": "M7 5h3v14H7zM14 5h3v14h-3z",
                "chevronLeft": "M15 6l-6 6l6 6",
                "chevronRight": "M9 6l6 6l-6 6",
                "check": "M5 12l4.5 4.5L19 7",
                "close": "M6 6l12 12M18 6l-12 12",
                "folder": "M3 6h6l2 2h10v10H3z",
                "sidebar": "M4 5h16v14H4zM9 5v14",
                "inspector": "M4 5h16v14H4zM15 5v14"
            }
        }),
    );
    Value::Object(map).to_string()
}
