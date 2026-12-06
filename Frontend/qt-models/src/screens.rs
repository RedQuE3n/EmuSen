//! `Screens`: which of the program's screens is shown and which row the grid opened, so the screens switch by calls,
//! never by logic in QML (EmuSen_Qt.md §7.1). `step` is the whole rule; the bridge only puts it on Qt, after the event
//! that asked, so one press is never answered by the screen it left and the screen it opened.

use crate::help::HOME;
use core::pin::Pin;
use cxx_qt_lib::QString;

mod ops;
mod rules;
#[cfg(test)]
mod tests;

pub use rules::{
    console_options, eclipse_neighbour_shelf, library_of, neighbour_shelf, page_origin, page_step, quick_menu_step, search_shoulder, step, step_at,
    step_for_face, step_for_face_at, step_in, step_in_look, step_in_look_at, tool_back, tool_screen, Ask, Shown, CARD_BINDINGS, CHEATS,
    CORES_PLACE, GAME_PAGE, LIST, POWER_PLACE, QUICK_MENU, SEARCH, SETTINGS_PLACE, THEMES, TO_GRID,
};

/// A top section of the program: key, nav name, target screen, optional grid/card key, and optional List card page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub key: &'static str,
    pub name: &'static str,
    pub screen: Shown,
    pub at: Option<&'static str>,
    pub page: Option<&'static str>,
}

/// The program's four top sections in nav order (R-20261128-7).
pub const SECTIONS: [Section; 4] = [
    Section { key: HOME, name: crate::words::HOME_SECTION, screen: Shown::Home, at: None, page: None },
    Section { key: "library", name: crate::words::LIBRARY_SECTION, screen: Shown::Grid, at: Some(crate::library::ALL), page: None },
    Section {
        key: "collections",
        name: crate::words::COLLECTIONS_SECTION,
        screen: Shown::List,
        at: Some(crate::library::ALL),
        page: Some(crate::list_card::FILTER),
    },
    Section { key: "settings", name: crate::words::SETTINGS_TITLE, screen: Shown::Settings, at: None, page: None },
];

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("emusen-qt-models/src/library_model.cxxqt.h");
        type LibraryModel = crate::library_model::qobject::LibraryModel;
        include!("emusen-qt-models/src/settings_model.cxxqt.h");
        type SettingsModel = crate::settings_model::qobject::SettingsModel;
    }

    /// The program's screens.
    #[qenum(Screens)]
    enum Screen {
        Home,
        Consoles,
        Grid,
        Game,
        Pause,
        HomeCard,
        List,
        Search,
        SearchGrid,
        Esde,
        Themes,
        Settings,
        Cores,
        Page,
        Tool,
        Collections,
        Tools,
        Debug,
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(Screen, shown, READ, NOTIFY)]
        #[qproperty(QString, key, READ, NOTIFY)]
        #[qproperty(bool, game_running, cxx_name = "gameRunning")]
        /// The page the Home card opens at, by its key.
        #[qproperty(QString, page, READ, NOTIFY)]
        /// The screen the Home card was opened over, which it returns to under Eclipse.
        #[qproperty(Screen, home_card_origin, cxx_name = "homeCardOrigin", READ, NOTIFY)]
        /// Whether the grid shows a game, so the keyboard's shoulders have covers to move to.
        #[qproperty(bool, found)]
        /// Whether an ES-DE theme is the library's look (LibraryModel.themed): its view stands for the library's screens.
        #[qproperty(bool, themed)]
        /// Whether Big Picture face is active; false allows Desktop launch and Game Page transitions from any Desktop screen.
        #[qproperty(bool, big_screen, cxx_name = "bigScreen")]
        /// Whether Eclipse chrome is active (Kit.Tokens.coronaRim > 0).
        #[qproperty(bool, eclipse)]
        /// The tool of jobs the tool screen shows, by its key.
        #[qproperty(QString, tool, READ, NOTIFY)]
        /// The game last played (LibraryModel.lastPlayed), whose page Settings' Cheats opens.
        #[qproperty(QString, last_played, cxx_name = "lastPlayed")]
        /// The game a door opened a page for, the game in hand's page where empty; and the part of the page it opened
        /// at (`cheats`), empty for the page's first.
        #[qproperty(QString, page_game, cxx_name = "pageGame", READ, NOTIFY)]
        #[qproperty(QString, page_at, cxx_name = "pageAt", READ, NOTIFY)]
        /// The console whose page Settings opens at, asked for from Choose a console; empty where Settings opens at its start.
        #[qproperty(QString, settings_at, cxx_name = "settingsAt", READ, NOTIFY)]
        /// Settings target opened from Tools (`"themes"`, `"cards"`, or `"shaders"`), cleared when leaving Settings.
        #[qproperty(QString, settings_tool, cxx_name = "settingsTool", READ, NOTIFY)]
        /// True when Settings was opened specifically for Tools -> Shaders.
        #[qproperty(bool, settings_shaders_tool, cxx_name = "settingsShadersTool", READ, NOTIFY)]
        /// The page the List card opens at, a section's (crate::sections), empty for its first.
        #[qproperty(QString, list_page, cxx_name = "listPage", READ, NOTIFY)]
        /// The key of the program's section the shown screen is (crate::sections), empty for a screen that is none.
        #[qproperty(QString, section, READ, NOTIFY)]
        /// The game shown on Home when opening its page without a specific grid path.
        #[qproperty(QString, in_hand, cxx_name = "inHand")]
        /// The running session's game path when opening Cheats from Pause Card.
        #[qproperty(QString, pause_game, cxx_name = "pauseGame")]
        /// The game path passed to the Cheats tool; empty opens the library overview.
        #[qproperty(QString, cheats_game, cxx_name = "cheatsGame", READ, NOTIFY)]
        /// Library model used to step adjacent game shelves on Grid screens.
        #[qproperty(*mut LibraryModel, library_model, cxx_name = "libraryModel")]
        /// Settings model targeted by Tools -> Themes / Memory cards navigation.
        #[qproperty(*mut SettingsModel, settings_model, cxx_name = "settingsModel")]
        type Screens = super::ScreensRust;
    }

    extern "RustQt" {
        /// One of Home's places, by its index.
        #[qinvokable]
        fn place(self: Pin<&mut Screens>, index: i32);
        /// A row chosen on Choose a console: its grid.
        #[qinvokable]
        fn open(self: Pin<&mut Screens>, key: &QString);
        /// B that the shown screen did not keep.
        #[qinvokable]
        fn back(self: Pin<&mut Screens>);
        /// Opens the Cheats tool from the active screen context without hardcoding an action string in QML.
        #[qinvokable]
        #[cxx_name = "openCheats"]
        fn open_cheats(self: Pin<&mut Screens>);
        /// A screen's declared action, by its key.
        #[qinvokable]
        fn act(self: Pin<&mut Screens>, key: &QString);
        /// A game chosen, or Continue: the game's screen.
        #[qinvokable]
        fn play(self: Pin<&mut Screens>);
        /// The suspended game shown again and resumed: a library's Continue, or Exit to Library's key over the library.
        #[qinvokable]
        fn resume(self: Pin<&mut Screens>);
        /// The menu chord over the game: the Pause Card.
        #[qinvokable]
        fn menu(self: Pin<&mut Screens>);
        /// The Pause Card's Back to Library: Home over the suspended game.
        #[qinvokable]
        fn library(self: Pin<&mut Screens>);
        /// The game closed: leaves Game or Pause even when `gameRunning` was already false.
        #[qinvokable]
        fn closed(self: Pin<&mut Screens>);
        /// A card closed by B on its first page or by Start.
        #[qinvokable]
        fn close(self: Pin<&mut Screens>);
        /// Start at the ES-DE theme's view: the Home card at its first page, as ES-DE's Start opens its menu.
        #[qinvokable]
        fn home(self: Pin<&mut Screens>);
        /// Select at the ES-DE theme's view, its options: the List card.
        #[qinvokable]
        fn list(self: Pin<&mut Screens>);
        /// The game failed to open or stopped on a failure: returns to the screen that launched it.
        #[qinvokable]
        fn failed(self: Pin<&mut Screens>);
        /// Marks the active game session as genuinely started after prompt resolution.
        #[qinvokable]
        #[cxx_name = "markPlaying"]
        fn mark_playing(self: Pin<&mut Screens>);
        /// Applies pending Tools -> Settings target (`themes` or `cards`) once Settings is ready.
        #[qinvokable]
        #[cxx_name = "applySettingsTool"]
        fn apply_settings_tool(self: Pin<&mut Screens>);
        /// Closes Tools-opened Settings when Back pops above its entry page.
        #[qinvokable]
        #[cxx_name = "checkToolsSettingsTrail"]
        fn check_tools_settings_trail(self: Pin<&mut Screens>);
        /// The search's focus taken by its keys or its covers.
        #[qinvokable]
        #[cxx_name = "keysFocused"]
        fn keys_focused(self: Pin<&mut Screens>, keys: bool);
        /// One of the program's sections chosen on a nav, by its key: its screen.
        #[qinvokable]
        #[cxx_name = "openSection"]
        fn open_section(self: Pin<&mut Screens>, key: &QString);
        /// Steps to the previous (-1) or next (+1) section from a nav-bearing screen.
        #[qinvokable]
        #[cxx_name = "stepSection"]
        fn step_section(self: Pin<&mut Screens>, delta: i32);
        /// Opens a game's page directly by its ROM path.
        #[qinvokable]
        #[cxx_name = "openGame"]
        fn open_game(self: Pin<&mut Screens>, path: &QString);
        /// Opens a Settings tool or game door triggered from Desktop Settings.
        #[qinvokable]
        #[cxx_name = "openDesktopDoor"]
        fn open_desktop_door(self: Pin<&mut Screens>, key: &QString);
        /// Opens a Tool suite screen triggered from Desktop Mode.
        #[qinvokable]
        #[cxx_name = "openTool"]
        fn open_tool_screen(self: Pin<&mut Screens>, key: &QString);
        /// Leaves `Debug` when Desktop Mode switches away from the Debug view.
        #[qinvokable]
        #[cxx_name = "exitDebugIf"]
        fn exit_debug_if(self: Pin<&mut Screens>, desktop_debug: bool);
        /// Quit EmuSen answered Yes: the program ends.
        #[qsignal]
        fn quit(self: Pin<&mut Screens>);
        /// The Home card's Continue or resume(): the suspended game resumes as its screen is shown.
        #[qsignal]
        fn resumed(self: Pin<&mut Screens>);
        /// Start Console's row chosen: the console starts with nothing in it, by its key.
        #[qsignal]
        #[cxx_name = "consoleStarted"]
        fn console_started(self: Pin<&mut Screens>, key: QString);
        /// Eclipse Power dialog row chosen: Sleep, Restart, Shut down, or Back to the desktop, by its key.
        #[qsignal]
        #[cxx_name = "powerAsked"]
        fn power_asked(self: Pin<&mut Screens>, key: QString);
        /// Grid entered fresh from outside Game/Pause/Page/List/Search/HomeCard, so grid focus resets to row 0.
        #[qsignal]
        #[cxx_name = "gridEnteredFresh"]
        fn grid_entered_fresh(self: Pin<&mut Screens>);
    }

    impl cxx_qt::Threading for Screens {}
    impl cxx_qt::Initialize for Screens {}
}

use qobject::Screen;

pub struct ScreensRust {
    shown: Screen,
    key: QString,
    /// Whether the program's game runs: a game that starts is shown, and when it stops its screen gives way to Home.
    game_running: bool,
    page: QString,
    home_card_origin: Screen,
    found: bool,
    themed: bool,
    big_screen: bool,
    eclipse: bool,
    tool: QString,
    last_played: QString,
    page_game: QString,
    page_at: QString,
    section: QString,
    /// The screen a game's page was opened over.
    page_origin: Shown,
    /// The screen Cores or the Themes tab was opened over.
    tool_origin: Option<Shown>,
    /// Settings opened over the Pause Card, whose B returns to it.
    over_card: bool,
    /// Settings opened from Tools, whose B returns to it.
    over_tools: bool,
    settings_at: QString,
    settings_tool: QString,
    settings_shaders_tool: bool,
    tool_trail_depth: usize,
    list_page: QString,
    /// Settings opened at a console's page from Choose a console, whose B returns to it.
    over_consoles: bool,
    /// Grid opened from Collections, whose B returns to Collections.
    grid_origin: Option<Shown>,
    /// Screen Search was opened over.
    search_origin: Option<Shown>,
    /// Screen that launched the current game session, restored on exit, library return, or cancel.
    play_origin: Option<Shown>,
    /// Active Grid console/shelf key recorded when launching from `Shown::Grid`.
    play_origin_key: String,
    /// Whether the active launch actually started playing beyond launch/resume prompts.
    play_started: bool,
    in_hand: QString,
    pause_game: QString,
    cheats_game: QString,
    library_model: *mut qobject::LibraryModel,
    settings_model: *mut qobject::SettingsModel,
}

impl Default for ScreensRust {
    fn default() -> Self {
        ScreensRust {
            shown: Screen::Home,
            key: QString::default(),
            game_running: false,
            page: QString::default(),
            home_card_origin: Screen::Home,
            found: false,
            themed: false,
            big_screen: true,
            eclipse: false,
            tool: QString::default(),
            last_played: QString::default(),
            page_game: QString::default(),
            page_at: QString::default(),
            section: QString::from(SECTIONS[0].key),
            page_origin: Shown::Home,
            tool_origin: None,
            over_card: false,
            over_tools: false,
            settings_at: QString::default(),
            settings_tool: QString::default(),
            settings_shaders_tool: false,
            tool_trail_depth: 0,
            list_page: QString::default(),
            over_consoles: false,
            grid_origin: None,
            search_origin: None,
            play_origin: None,
            play_origin_key: String::new(),
            play_started: false,
            in_hand: QString::default(),
            pause_game: QString::default(),
            cheats_game: QString::default(),
            library_model: std::ptr::null_mut(),
            settings_model: std::ptr::null_mut(),
        }
    }
}

impl cxx_qt::Initialize for qobject::Screens {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut()
            .on_game_running_changed(|screens| {
                let ask = if screens.game_running { Ask::Play } else { Ask::Closed };
                screens.ask(ask);
            })
            .release();
        self.as_mut()
            .on_big_screen_changed(|screens| {
                emusen_platform_client::diag::update_window_flag(
                    emusen_platform_client::diag::window_flags::BIG_SCREEN,
                    screens.big_screen,
                );
            })
            .release();
        self.on_themed_changed(|screens| screens.ask(Ask::Restyled)).release();
    }
}

