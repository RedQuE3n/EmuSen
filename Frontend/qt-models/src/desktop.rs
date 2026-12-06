//! Reference Desktop Mode view model (`EmuSen.Models` 1.0): chrome strings, view state, multi-select, and real data projections.

use crate::library::LibraryView;
use core::pin::Pin;
use cxx_qt_lib::{QString, QStringList};
use std::collections::BTreeMap;

#[path = "desktop/types_chrome.rs"]
mod types_chrome;
#[path = "desktop/workspace.rs"]
mod workspace;
#[path = "desktop/playing_settings.rs"]
mod playing_settings;
#[path = "desktop/actions.rs"]
mod actions;

pub use playing_settings::project_playing;
pub use types_chrome::{
    chrome_json, CachedInspector, DesktopConsole, DesktopFilter, DesktopGame, DesktopPlace, DesktopPlayingCheat, DesktopPlayingConsoleOption, DesktopPlayingData, DesktopPlayingRewindMark,
    DesktopPlayingSlot, DesktopProjection, DesktopSort, DesktopState, DesktopStateEntry, DesktopWorkspaceData, SessionSnapshot,
};
pub use workspace::{project_desktop, project_workspace};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("emusen-qt-models/src/library_model.cxxqt.h");
        type LibraryModel = crate::library_model::qobject::LibraryModel;
        include!("emusen-qt-models/src/session_model.cxxqt.h");
        type SessionModel = crate::session_model::qobject::SessionModel;
        include!("emusen-qt-models/src/settings_model.cxxqt.h");
        type SettingsModel = crate::settings_model::qobject::SettingsModel;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(*mut LibraryModel, library)]
        #[qproperty(*mut SessionModel, session)]
        #[qproperty(*mut SettingsModel, settings)]
        #[qproperty(QString, theme_name, cxx_name = "themeName")]
        #[qproperty(bool, has_game, cxx_name = "hasGame")]
        #[qproperty(bool, game_paused, cxx_name = "gamePaused")]
        #[qproperty(bool, game_shown, cxx_name = "gameShown")]
        #[qproperty(bool, full_screen, cxx_name = "fullScreen")]
        #[qproperty(i32, controllers)]
        #[qproperty(QString, clock_text, cxx_name = "clockText")]
        #[qproperty(i32, battery)]
        #[qproperty(i32, view, READ, WRITE = set_view, NOTIFY)]
        #[qproperty(bool, sidebar_open, cxx_name = "sidebarOpen", READ, WRITE = set_sidebar_open, NOTIFY)]
        #[qproperty(bool, inspector_open, cxx_name = "inspectorOpen", READ, WRITE = set_inspector_open, NOTIFY)]
        #[qproperty(bool, drawer_open, cxx_name = "drawerOpen", READ, WRITE = set_drawer_open, NOTIFY)]
        #[qproperty(i32, drawer_tab, cxx_name = "drawerTab", READ, WRITE = set_drawer_tab, NOTIFY)]
        #[qproperty(bool, debug_docked, cxx_name = "debugDocked", READ, WRITE = set_debug_docked, NOTIFY)]
        #[qproperty(QString, console_key, cxx_name = "consoleKey", READ, WRITE = set_console_key, NOTIFY)]
        #[qproperty(QString, filter_key, cxx_name = "filterKey", READ, WRITE = set_filter_key, NOTIFY)]
        #[qproperty(QString, search_query, cxx_name = "searchQuery", READ, WRITE = set_search_query, NOTIFY)]
        #[qproperty(QString, console_filter, cxx_name = "consoleFilter", READ, WRITE = set_console_filter, NOTIFY)]
        #[qproperty(i32, console_scope, cxx_name = "consoleScope", READ, WRITE = set_console_scope, NOTIFY)]
        #[qproperty(i32, sort_index, cxx_name = "sortIndex", READ, WRITE = set_sort_index, NOTIFY)]
        #[qproperty(bool, sort_ascending, cxx_name = "sortAscending", READ, WRITE = set_sort_ascending, NOTIFY)]
        #[qproperty(QString, selected_key, cxx_name = "selectedKey", READ, WRITE = set_selected_key, NOTIFY)]
        #[qproperty(QStringList, marked_keys, cxx_name = "markedKeys", READ, NOTIFY)]
        #[qproperty(i32, marked_count, cxx_name = "markedCount", READ, NOTIFY)]
        #[qproperty(bool, all_marked, cxx_name = "allMarked", READ, NOTIFY)]
        #[qproperty(i32, settings_tool_index, cxx_name = "settingsToolIndex", READ, NOTIFY)]
        #[qproperty(QString, settings_filter, cxx_name = "settingsFilter", READ, WRITE = set_settings_filter, NOTIFY)]
        #[qproperty(bool, settings_modified_only, cxx_name = "settingsModifiedOnly", READ, WRITE = set_settings_modified_only, NOTIFY)]
        #[qproperty(QString, chrome_json, cxx_name = "chromeJson", READ, CONSTANT)]
        #[qproperty(QString, consoles_json, cxx_name = "consolesJson", READ, NOTIFY)]
        #[qproperty(QString, games_json, cxx_name = "gamesJson", READ, NOTIFY)]
        #[qproperty(QString, inspector_json, cxx_name = "inspectorJson", READ, NOTIFY)]
        #[qproperty(QString, playing_json, cxx_name = "playingJson", READ, NOTIFY)]
        #[qproperty(QString, settings_json, cxx_name = "settingsJson", READ, NOTIFY)]
        #[qproperty(QString, status_text, cxx_name = "statusText", READ, NOTIFY)]
        #[qproperty(QString, mode_badge, cxx_name = "modeBadge", READ, NOTIFY)]
        #[qproperty(QString, status_summary, cxx_name = "statusSummary", READ, NOTIFY)]
        type DesktopModel = super::DesktopModelRust;
    }

    extern "RustQt" {
        #[cxx_name = "setView"]
        fn set_view(self: Pin<&mut DesktopModel>, view: i32);

        #[cxx_name = "setSidebarOpen"]
        fn set_sidebar_open(self: Pin<&mut DesktopModel>, open: bool);

        #[cxx_name = "setInspectorOpen"]
        fn set_inspector_open(self: Pin<&mut DesktopModel>, open: bool);

        #[cxx_name = "setDrawerOpen"]
        fn set_drawer_open(self: Pin<&mut DesktopModel>, open: bool);

        #[cxx_name = "setDrawerTab"]
        fn set_drawer_tab(self: Pin<&mut DesktopModel>, tab: i32);

        #[cxx_name = "setDebugDocked"]
        fn set_debug_docked(self: Pin<&mut DesktopModel>, open: bool);

        #[cxx_name = "setConsoleKey"]
        fn set_console_key(self: Pin<&mut DesktopModel>, key: QString);

        #[cxx_name = "setFilterKey"]
        fn set_filter_key(self: Pin<&mut DesktopModel>, key: QString);

        #[cxx_name = "setSearchQuery"]
        fn set_search_query(self: Pin<&mut DesktopModel>, query: QString);

        #[cxx_name = "setConsoleFilter"]
        fn set_console_filter(self: Pin<&mut DesktopModel>, filter: QString);

        #[cxx_name = "setConsoleScope"]
        fn set_console_scope(self: Pin<&mut DesktopModel>, scope: i32);

        #[cxx_name = "setSortIndex"]
        fn set_sort_index(self: Pin<&mut DesktopModel>, index: i32);

        #[cxx_name = "setSortAscending"]
        fn set_sort_ascending(self: Pin<&mut DesktopModel>, ascending: bool);

        #[cxx_name = "setSelectedKey"]
        fn set_selected_key(self: Pin<&mut DesktopModel>, key: QString);

        #[cxx_name = "setSettingsFilter"]
        fn set_settings_filter(self: Pin<&mut DesktopModel>, filter: QString);

        #[cxx_name = "setSettingsModifiedOnly"]
        fn set_settings_modified_only(self: Pin<&mut DesktopModel>, modified: bool);

        #[qinvokable]
        #[cxx_name = "toggleSidebar"]
        fn toggle_sidebar(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "toggleInspector"]
        fn toggle_inspector(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "toggleDrawer"]
        fn toggle_drawer(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "openDrawerTab"]
        fn open_drawer_tab(self: Pin<&mut DesktopModel>, tab: i32);

        #[qinvokable]
        #[cxx_name = "toggleDebugDocked"]
        fn toggle_debug_docked(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "selectConsole"]
        fn select_console(self: Pin<&mut DesktopModel>, key: &QString);

        #[qinvokable]
        #[cxx_name = "stepSort"]
        fn step_sort(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "sortByColumn"]
        fn sort_by_column(self: Pin<&mut DesktopModel>, column: i32);

        #[qinvokable]
        #[cxx_name = "selectGame"]
        fn select_game(self: Pin<&mut DesktopModel>, path: &QString);

        #[qinvokable]
        #[cxx_name = "jumpLetter"]
        fn jump_letter(self: &DesktopModel, letter: &QString) -> i32;

        #[qinvokable]
        #[cxx_name = "markToggle"]
        fn mark_toggle(self: Pin<&mut DesktopModel>, path: &QString);

        #[qinvokable]
        #[cxx_name = "markAll"]
        fn mark_all(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "clearMarked"]
        fn clear_marked(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "batchFavourite"]
        fn batch_favourite(self: Pin<&mut DesktopModel>, on: bool);

        #[qinvokable]
        #[cxx_name = "toggleSelectedFavourite"]
        fn toggle_selected_favourite(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "openSelectedFolder"]
        fn open_selected_folder(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "openConsoleOptions"]
        fn open_console_options(self: Pin<&mut DesktopModel>, key: &QString);

        #[qinvokable]
        #[cxx_name = "selectSettingsSection"]
        fn select_settings_section(self: Pin<&mut DesktopModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "openSettingsTool"]
        fn open_settings_tool(self: Pin<&mut DesktopModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "settingsBack"]
        fn settings_back(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "settingsChoose"]
        fn settings_choose(self: Pin<&mut DesktopModel>, row: i32);

        #[qinvokable]
        #[cxx_name = "settingsStep"]
        fn settings_step(self: Pin<&mut DesktopModel>, row: i32, by: i32);

        #[qinvokable]
        #[cxx_name = "settingsSlide"]
        fn settings_slide(self: Pin<&mut DesktopModel>, row: i32, amount: f64);

        #[qinvokable]
        #[cxx_name = "settingsFocus"]
        fn settings_focus(self: Pin<&mut DesktopModel>, row: i32);

        #[qinvokable]
        #[cxx_name = "handleSettingsDoor"]
        fn handle_settings_door(self: Pin<&mut DesktopModel>, name: &QString);

        #[qinvokable]
        #[cxx_name = "openDebug"]
        fn open_debug(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "syncDebugScreen"]
        fn sync_debug_screen(self: Pin<&mut DesktopModel>, active: bool);

        #[qinvokable]
        #[cxx_name = "closeDebug"]
        fn close_debug(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        #[cxx_name = "clearFilters"]
        fn clear_filters(self: Pin<&mut DesktopModel>);

        #[qinvokable]
        fn refresh(self: Pin<&mut DesktopModel>);

        #[qsignal]
        #[cxx_name = "openFolderRequested"]
        fn open_folder_requested(self: Pin<&mut DesktopModel>, path: QString);

        #[qsignal]
        #[cxx_name = "launchRequested"]
        fn launch_requested(self: Pin<&mut DesktopModel>, path: QString);

        #[qsignal]
        #[cxx_name = "launchFromRequested"]
        fn launch_from_requested(self: Pin<&mut DesktopModel>, path: QString, state: QString);

        #[qsignal]
        #[cxx_name = "resumeRequested"]
        fn resume_requested(self: Pin<&mut DesktopModel>);

        #[qsignal]
        #[cxx_name = "pageRequested"]
        fn page_requested(self: Pin<&mut DesktopModel>, path: QString);

        #[qsignal]
        #[cxx_name = "doorRequested"]
        fn door_requested(self: Pin<&mut DesktopModel>, name: QString);

        #[qsignal]
        #[cxx_name = "toggleFullScreenRequested"]
        fn toggle_full_screen_requested(self: Pin<&mut DesktopModel>);
    }

    impl cxx_qt::Initialize for DesktopModel {}
    impl cxx_qt::Threading for DesktopModel {}
}

pub struct DesktopModelRust {
    pub(super) library: *mut qobject::LibraryModel,
    pub(super) session: *mut qobject::SessionModel,
    pub(super) settings: *mut qobject::SettingsModel,
    pub(super) theme_name: QString,
    pub(super) has_game: bool,
    pub(super) game_paused: bool,
    pub(super) game_shown: bool,
    pub(super) full_screen: bool,
    pub(super) controllers: i32,
    pub(super) clock_text: QString,
    pub(super) battery: i32,
    pub(super) view: i32,
    pub(super) sidebar_open: bool,
    pub(super) inspector_open: bool,
    pub(super) drawer_open: bool,
    pub(super) drawer_tab: i32,
    pub(super) debug_docked: bool,
    pub(super) console_key: QString,
    pub(super) filter_key: QString,
    pub(super) search_query: QString,
    pub(super) console_filter: QString,
    pub(super) console_scope: i32,
    pub(super) sort_index: i32,
    pub(super) sort_ascending: bool,
    pub(super) selected_key: QString,
    pub(super) marked_keys: QStringList,
    pub(super) marked_count: i32,
    pub(super) all_marked: bool,
    pub(super) settings_tool_index: i32,
    pub(super) settings_filter: QString,
    pub(super) settings_modified_only: bool,
    pub(super) chrome_json: QString,
    pub(super) consoles_json: QString,
    pub(super) games_json: QString,
    pub(super) inspector_json: QString,
    pub(super) playing_json: QString,
    pub(super) settings_json: QString,
    pub(super) status_text: QString,
    pub(super) mode_badge: QString,
    pub(super) status_summary: QString,
    pub(super) state: DesktopState,
    pub(super) visible_paths: Vec<String>,
    pub(super) state_counts: BTreeMap<String, usize>,
    pub(super) counts_sig: Option<(usize, bool, String, bool)>,
    pub(super) cached: Option<CachedInspector>,
    pub(super) asking_path: String,
    pub(super) debug_return_view: i32,
}

impl Default for DesktopModelRust {
    fn default() -> Self {
        let state = DesktopState::default();
        let empty_counts = BTreeMap::new();
        let proj = project_desktop(&LibraryView::empty(), &[], &state, &SessionSnapshot::default(), &empty_counts, None, "EmuSen", 0);
        DesktopModelRust {
            library: std::ptr::null_mut(),
            session: std::ptr::null_mut(),
            settings: std::ptr::null_mut(),
            theme_name: QString::from("EmuSen"),
            has_game: false,
            game_paused: false,
            game_shown: false,
            full_screen: false,
            controllers: 0,
            clock_text: QString::default(),
            battery: -1,
            view: state.view,
            sidebar_open: state.sidebar_open,
            inspector_open: state.inspector_open,
            drawer_open: state.drawer_open,
            drawer_tab: state.drawer_tab,
            debug_docked: state.debug_docked,
            console_key: QString::from(state.console_key.as_str()),
            filter_key: QString::from(state.filter_key.as_str()),
            search_query: QString::default(),
            console_filter: QString::default(),
            console_scope: state.console_scope,
            sort_index: state.sort_index,
            sort_ascending: state.sort_ascending,
            selected_key: QString::default(),
            marked_keys: QStringList::default(),
            marked_count: 0,
            all_marked: false,
            settings_tool_index: state.settings_tool_index,
            settings_filter: QString::default(),
            settings_modified_only: state.settings_modified_only,
            chrome_json: QString::from(chrome_json().as_str()),
            consoles_json: QString::from(proj.consoles_json.as_str()),
            games_json: QString::from(proj.games_json.as_str()),
            inspector_json: QString::from(proj.inspector_json.as_str()),
            playing_json: QString::from(proj.playing_json.as_str()),
            settings_json: QString::from(playing_settings::build_settings_json(None, "", -1).as_str()),
            status_text: QString::from(proj.status_text.as_str()),
            mode_badge: QString::from(proj.mode_badge.as_str()),
            status_summary: QString::from(proj.status_summary.as_str()),
            state,
            visible_paths: proj.visible_paths,
            state_counts: empty_counts,
            counts_sig: None,
            cached: None,
            asking_path: String::new(),
            debug_return_view: 0,
        }
    }
}

impl cxx_qt::Initialize for qobject::DesktopModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().on_library_changed(|m| m.refresh()).release();
        self.as_mut().on_session_changed(|m| m.refresh()).release();
        self.as_mut().on_settings_changed(|m| m.refresh()).release();
        self.as_mut().on_theme_name_changed(|m| m.refresh()).release();
        self.as_mut().on_has_game_changed(|m| m.refresh()).release();
        self.as_mut().on_game_paused_changed(|m| m.refresh()).release();
        self.as_mut().on_game_shown_changed(|m| m.refresh()).release();
        self.as_mut().on_full_screen_changed(|m| m.refresh()).release();
        self.as_mut().on_controllers_changed(|m| m.refresh()).release();
    }
}
