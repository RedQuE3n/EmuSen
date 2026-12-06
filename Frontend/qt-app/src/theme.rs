//! `ThemeFeed`: cxx-qt bridge handing `EmuSen.Theme` views to the active theme engine and relaying `Actions` back to the window (EmuSen_Qt.md §3.5.2).

mod actions;
mod catalog_feed;
mod surface_feed;

pub use actions::{carried, Carried};

use actions::Sink;
use core::pin::Pin;
use cxx_qt::casting::Upcast;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString, QStringList};
use emusen_kit_qt::kinds::Variant;
use emusen_qt_models::collections_eclipse::qobject::CollectionsEclipseModel;
use emusen_qt_models::desktop::qobject::DesktopModel;
use emusen_qt_models::game_model::qobject::GameModel;
use emusen_qt_models::game_page_model::qobject::GamePageModel;
use emusen_qt_models::library_model::qobject::{LibraryModel, QAbstractListModel};
use emusen_qt_models::session_model::qobject::SessionModel;
use emusen_qt_models::settings_model::qobject::SettingsModel;
use emusen_qt_models::themes_model::qobject::ThemesModel;
use emusen_qt_models::tools_hub::qobject::ToolsHubModel;
use emusen_qt_models::{themes, words};
use emusen_theme_host::host::qobject::Role;
use emusen_theme_qt::host;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::Sender;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("emusen-theme-host/src/host.cxxqt.h");
        type ThemeHost = emusen_theme_host::host::qobject::ThemeHost;
        include!("emusen-theme-qt/src/session.cxxqt.h");
        type QQuickItem = emusen_theme_qt::session::qobject::QQuickItem;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// The host whose engine is fed; the window's `ThemeHost`.
        #[qproperty(*mut ThemeHost, host)]
        /// The pads connected, their glyphs' family, and the time as Home's status line says it: `Device`.
        #[qproperty(i32, controllers)]
        #[qproperty(i32, family)]
        #[qproperty(QString, clock)]
        /// The time in the machine's own short form: `Device.shortTime`.
        #[qproperty(QString, short_time, cxx_name = "shortTime")]
        /// The machine's battery, 0 to 100 or -1 for none, and whether it charges: `Device.battery` and `charging`.
        #[qproperty(i32, battery)]
        #[qproperty(bool, charging)]
        /// Reduced motion, as the window binds the kit's tokens.
        #[qproperty(bool, reduced_motion, cxx_name = "reducedMotion")]
        /// Swap A and B in menus, as the window binds its own PadRouter, for the engine's (EmuSen_Qt.md §7.7.H3).
        #[qproperty(bool, swap)]
        /// The program's clock's time, in seconds since 1970, 0 for the wall clock: the theme's `Words.now`.
        #[qproperty(i64, now)]
        /// Whether the window shows Settings and the game's page, so a theme's calls are taken only on the screen shown.
        #[qproperty(bool, settings_shown, cxx_name = "settingsShown")]
        #[qproperty(bool, page_shown, cxx_name = "pageShown")]
        /// The key of the program's section shown (`Screens.section`): the theme's `Library.section`.
        #[qproperty(QString, shown_section, cxx_name = "shownSection")]
        /// A splash that enters Home shown, and its time in ms: the theme's `Splash` (1.10).
        #[qproperty(bool, splash_shown, cxx_name = "splashShown")]
        #[qproperty(f64, splash_time, cxx_name = "splashTime")]
        /// The hand-over's length in ms after Home whole, the theme's `Splash.ease` (1.10).
        #[qproperty(f64, splash_ease, cxx_name = "splashEase")]
        #[qproperty(bool, splash_moonrise, cxx_name = "splashMoonrise")]
        #[qproperty(bool, big_screen, cxx_name = "bigScreen")]
        #[qproperty(i32, variant)]
        #[qproperty(QString, tone)]
        type ThemeFeed = super::ThemeFeedRust;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// Where the reference theme's package lives in the program's resources.
        #[qproperty(QString, reference, READ, CONSTANT)]
        /// Each built-in theme's `theme.json`, in `themes::BUILT_IN`'s order, for the Themes tab's rows.
        #[qproperty(QStringList, manifests, READ, CONSTANT)]
        type BuiltInThemes = super::BuiltInThemesRust;
    }

    extern "RustQt" {
        /// Merges updated settings cover stores into `current` without disturbing unrelated stores.
        #[qinvokable]
        #[cxx_name = "refreshCoverStores"]
        fn refresh_cover_stores(self: &BuiltInThemes, library: &QString, current: &QStringList) -> QStringList;
    }

    unsafe extern "RustQt" {
        /// The library's view and Home's lines, after each read of the library: the window's `LibraryModel`.
        #[qinvokable]
        #[cxx_name = "showLibrary"]
        unsafe fn show_library(self: Pin<&mut ThemeFeed>, library: *mut QObject);

        /// The suspended game: its file, whether it runs, when it was paused (s since 1970, 0 for not), and its picture.
        #[qinvokable]
        #[cxx_name = "showSession"]
        unsafe fn show_session(self: Pin<&mut ThemeFeed>, game: &QString, running: bool, paused_at: f64, frame: *mut QQuickItem);

        /// The Games section grid (`GameModel`), its key, and whether search, keyboard, and List card are open.
        #[qinvokable]
        #[cxx_name = "showBrowse"]
        unsafe fn show_browse(self: Pin<&mut ThemeFeed>, games: *mut QObject, section: &QString, searching: bool, typing: bool, list_open: bool);

        /// Settings as the window's SettingsModel holds it, for a theme that draws Settings (EmuSen_Qt.md §3.2, `Settings`).
        #[qinvokable]
        #[cxx_name = "showSettings"]
        unsafe fn show_settings(self: Pin<&mut ThemeFeed>, settings: *mut QObject);

        /// The game's page as the window's GamePageModel holds it, for a theme that draws the page (§3.2, `Page`).
        #[qinvokable]
        #[cxx_name = "showPage"]
        unsafe fn show_page(self: Pin<&mut ThemeFeed>, page: *mut QObject);

        /// Desktop Workspace, Themes, Tools, Collections, and live Session feeds (1.23).
        #[qinvokable]
        #[cxx_name = "showDesktop"]
        unsafe fn show_desktop(self: Pin<&mut ThemeFeed>, desktop: *mut QObject);
        #[qinvokable]
        #[cxx_name = "showThemes"]
        unsafe fn show_themes(self: Pin<&mut ThemeFeed>, themes: *mut QObject);
        #[qinvokable]
        #[cxx_name = "showTools"]
        unsafe fn show_tools(self: Pin<&mut ThemeFeed>, tools: *mut QObject);
        #[qinvokable]
        #[cxx_name = "showCollections"]
        unsafe fn show_collections(self: Pin<&mut ThemeFeed>, collections: *mut QObject);
        #[qinvokable]
        #[cxx_name = "showSessionLive"]
        unsafe fn show_session_live(self: Pin<&mut ThemeFeed>, session: *mut QObject);

        /// Feeds the live Home hero video preview stage item and playback clock into Library (1.28).
        #[qinvokable]
        #[cxx_name = "showHomePreview"]
        unsafe fn show_home_preview(self: Pin<&mut ThemeFeed>, frame: *mut QQuickItem, showing: bool, position: f64, duration: f64);

        /// The host's engine as it is now: its `Actions` carried by this feed, and everything shown so far shown again.
        #[qinvokable]
        fn attach(self: Pin<&mut ThemeFeed>);

        /// A pad's button down or up, for the theme's engine's router.
        #[qinvokable]
        fn push(self: Pin<&mut ThemeFeed>, button: i32, down: bool);

        /// The theme's `Actions`, each as the window carries it out: a game played by its file.
        #[qsignal]
        fn played(self: Pin<&mut ThemeFeed>, game: QString);
        /// The suspended game chosen: it resumes.
        #[qsignal]
        fn resumed(self: Pin<&mut ThemeFeed>);
        /// One of Home's places, by its index in Home's order.
        #[qsignal]
        #[cxx_name = "placeChosen"]
        fn place_chosen(self: Pin<&mut ThemeFeed>, index: i32);
        /// A console's or a shelf's grid, by its key.
        #[qsignal]
        fn opened(self: Pin<&mut ThemeFeed>, key: QString);
        /// One of the program's sections, by its key.
        #[qsignal]
        #[cxx_name = "sectionOpened"]
        fn section_opened(self: Pin<&mut ThemeFeed>, key: QString);
        /// B that the theme's screen did not keep.
        #[qsignal]
        fn backed(self: Pin<&mut ThemeFeed>);
        /// A screen's declared action, by the help bar's key (`emusen_qt_models::help`).
        #[qsignal]
        fn acted(self: Pin<&mut ThemeFeed>, key: QString);
        /// A step or a choice of the List card's, by its action's key (`emusen_qt_models::list_card`), for the grid to carry out.
        #[qsignal]
        fn listed(self: Pin<&mut ThemeFeed>, key: QString);
        /// The game the theme's focus is on, by its file.
        #[qsignal]
        fn focused(self: Pin<&mut ThemeFeed>, game: QString);
        /// The row of Choose a console the theme's focus is on, by its index in the library's rows.
        #[qsignal]
        fn selected(self: Pin<&mut ThemeFeed>, index: i32);
        /// A game's favourite turned, by its file.
        #[qsignal]
        fn favourite(self: Pin<&mut ThemeFeed>, game: QString);
        #[qsignal]
        #[cxx_name = "bigScreenRequested"]
        fn big_screen_requested(self: Pin<&mut ThemeFeed>, big_screen: bool);
        #[qsignal]
        #[cxx_name = "desktopDoorRequested"]
        fn desktop_door_requested(self: Pin<&mut ThemeFeed>, key: QString);
        #[qsignal]
        #[cxx_name = "toolRequested"]
        fn tool_requested(self: Pin<&mut ThemeFeed>, key: QString);
        #[qsignal]
        #[cxx_name = "fullScreenToggleRequested"]
        fn full_screen_toggle_requested(self: Pin<&mut ThemeFeed>);
        #[qsignal]
        #[cxx_name = "desktopLibraryRequested"]
        fn desktop_library_requested(self: Pin<&mut ThemeFeed>);
        #[qsignal]
        #[cxx_name = "desktopShadersRequested"]
        fn desktop_shaders_requested(self: Pin<&mut ThemeFeed>);
        #[qsignal]
        #[cxx_name = "desktopDebugRequested"]
        fn desktop_debug_requested(self: Pin<&mut ThemeFeed>);
        #[qsignal]
        #[cxx_name = "splashSkipped"]
        fn splash_skipped(self: Pin<&mut ThemeFeed>);
        #[qsignal]
        #[cxx_name = "freshPlayed"]
        fn fresh_played(self: Pin<&mut ThemeFeed>, game: QString);
        #[qsignal]
        #[cxx_name = "consoleStarted"]
        fn console_started(self: Pin<&mut ThemeFeed>, key: QString);
    }

    impl cxx_qt::Initialize for ThemeFeed {}
    impl cxx_qt::Threading for ThemeFeed {}
}

/// The built-in themes' places in the resources (`emusen_qt_models::themes::BUILT_IN`) and their manifests.
pub struct BuiltInThemesRust {
    reference: QString,
    manifests: QStringList,
}

impl Default for BuiltInThemesRust {
    fn default() -> Self {
        let manifests: QList<QString> = themes::BUILT_IN
            .iter()
            .map(|id| {
                let mut manifest = QString::default();
                let file = QString::from(format!("{}theme.json", themes::built_in_folder(id)).as_str());
                // Read through Qt, as the host reads any package, since the folder is in the resources.
                emusen_theme_host::sandbox::ffi::sandbox_read(&file, &mut manifest);
                manifest
            })
            .collect();
        BuiltInThemesRust {
            reference: QString::from(crate::reference_theme().as_str()),
            manifests: QStringList::from(&manifests),
        }
    }
}

impl qobject::BuiltInThemes {
    pub fn refresh_cover_stores(&self, library: &QString, current: &QStringList) -> QStringList {
        let lib = library.to_string();
        if lib.is_empty() {
            return current.clone();
        }
        let cur: Vec<String> = current.iter().map(|s| s.to_string()).collect();
        let Some(fresh) = crate::start::cover_stores_update(std::path::Path::new(&lib), &cur) else {
            return current.clone();
        };
        let mut out = QList::<QString>::default();
        fresh.iter().for_each(|s| out.append(QString::from(s.as_str())));
        QStringList::from(&out)
    }
}

/// The live Home hero preview video stage as last reported by ThemeHost.
#[derive(Clone)]
struct HomePreview {
    frame: *mut qobject::QQuickItem,
    showing: bool,
    position: f64,
    duration: f64,
}

/// The suspended game as the window last showed it.
#[derive(Clone)]
struct Shown {
    game: String,
    running: bool,
    paused_at: f64,
    frame: *mut qobject::QQuickItem,
}

/// The section as the window last showed it.
#[derive(Clone)]
struct Section {
    games: *const GameModel,
    key: String,
    searching: bool,
    typing: bool,
    list_open: bool,
}

struct FactsRequest {
    source: std::sync::Arc<dyn emusen_qt_models::library::LibrarySource>,
    game: emusen_platform_client::library::GameFile,
    seconds: i64,
    qt: cxx_qt::CxxQtThread<qobject::ThemeFeed>,
}

/// The feed's state: the window's host and models, and what it last showed.
pub struct ThemeFeedRust {
    host: *mut qobject::ThemeHost,
    library: *const LibraryModel,
    /// The window's Settings and page models, which a theme's screens read and act through.
    settings: *mut SettingsModel,
    page: *mut GamePageModel,
    desktop: *mut DesktopModel,
    themes_model: *mut ThemesModel,
    tools_hub: *mut ToolsHubModel,
    collections_model: *mut CollectionsEclipseModel,
    session_model: *mut SessionModel,
    /// A feed of Settings or of the page queued and not yet run, so the changes of one press feed once.
    settings_queued: bool,
    page_queued: bool,
    desktop_queued: bool,
    themes_queued: bool,
    tools_queued: bool,
    collections_queued: bool,
    session_live_queued: bool,
    pictures_served_gen: Cell<i32>,
    home_preview: Option<HomePreview>,
    session: Option<Shown>,
    section: Option<Section>,
    settings_shown: bool,
    page_shown: bool,
    controllers: i32,
    family: i32,
    clock: QString,
    short_time: QString,
    battery: i32,
    charging: bool,
    reduced_motion: bool,
    swap: bool,
    now: i64,
    /// The game whose facts were last asked for, so a read that comes back for another is dropped.
    facts_for: RefCell<String>,
    facts_worker: RefCell<Option<(Sender<FactsRequest>, std::thread::JoinHandle<()>)>>,
    library_gen: Cell<u64>,
    library_rev: Cell<i32>,
    browse_key: RefCell<Option<(i32, u64, i32, String, i64)>>,
    rebuilding_browse: Cell<bool>,
    in_hand: Rc<RefCell<String>>,
    shown_section: QString,
    splash_shown: bool,
    splash_time: f64,
    splash_ease: f64,
    splash_moonrise: bool,
    big_screen: bool,
    variant: i32,
    tone: QString,
    /// The engine's `Splash` and the generation it was found in, looked up again only in a new engine: fed every frame, a name's lookup allocates.
    splash: Cell<(i32, *mut emusen_theme_qt::splash::qobject::ThemeSplash)>,
    /// The feed as the sink sees it, emptied when the feed goes, so a sink that outlives it takes nothing.
    me: Rc<Cell<*mut qobject::ThemeFeed>>,
}

impl Default for ThemeFeedRust {
    fn default() -> Self {
        ThemeFeedRust {
            host: std::ptr::null_mut(),
            library: std::ptr::null(),
            settings: std::ptr::null_mut(),
            page: std::ptr::null_mut(),
            desktop: std::ptr::null_mut(),
            themes_model: std::ptr::null_mut(),
            tools_hub: std::ptr::null_mut(),
            collections_model: std::ptr::null_mut(),
            session_model: std::ptr::null_mut(),
            settings_queued: false,
            page_queued: false,
            desktop_queued: false,
            themes_queued: false,
            tools_queued: false,
            collections_queued: false,
            session_live_queued: false,
            pictures_served_gen: Cell::new(-1),
            home_preview: None,
            session: None,
            section: None,
            settings_shown: false,
            page_shown: false,
            controllers: 0,
            family: 0,
            clock: QString::default(),
            short_time: QString::default(),
            battery: -1,
            charging: false,
            reduced_motion: false,
            swap: false,
            now: 0,
            facts_for: RefCell::new(String::new()),
            facts_worker: RefCell::new(None),
            library_gen: Cell::new(0),
            library_rev: Cell::new(-1),
            browse_key: RefCell::new(None),
            rebuilding_browse: Cell::new(false),
            in_hand: Rc::new(RefCell::new(String::new())),
            shown_section: QString::default(),
            splash_shown: false,
            splash_time: 0.0,
            splash_ease: 0.0,
            splash_moonrise: false,
            big_screen: true,
            variant: Variant::Dark.repr,
            tone: QString::from("night"),
            splash: Cell::new((-1, std::ptr::null_mut())),
            me: Rc::new(Cell::new(std::ptr::null_mut())),
        }
    }
}

impl Drop for ThemeFeedRust {
    fn drop(&mut self) {
        self.me.set(std::ptr::null_mut());
        if let Some((tx, handle)) = self.facts_worker.borrow_mut().take() {
            drop(tx);
            let _ = handle.join();
        }
    }
}

/// Casts a QObject pointer to a list model `T` (Safety: `object` is a `T` or null).
unsafe fn model<T: Upcast<QAbstractListModel>>(object: *mut cxx_qt::QObject) -> *const T {
    unsafe { T::from_base_ptr(object as *const QAbstractListModel) }
}

unsafe fn qobj_model<T: Upcast<cxx_qt::QObject>>(object: *mut cxx_qt::QObject) -> *mut T {
    unsafe { T::from_base_ptr(object as *const cxx_qt::QObject) as *mut T }
}

impl cxx_qt::Initialize for qobject::ThemeFeed {
    fn initialize(mut self: Pin<&mut Self>) {
        // Safety: the address is only read back through the sink's cell, which the feed empties as it goes.
        let me = unsafe { self.as_mut().get_unchecked_mut() } as *mut qobject::ThemeFeed;
        self.rust().me.set(me);
        self.as_mut().on_host_changed(|feed| feed.attach()).release();
        self.as_mut().on_controllers_changed(|feed| feed.feed_device()).release();
        self.as_mut().on_family_changed(|feed| feed.feed_device()).release();
        self.as_mut().on_clock_changed(|feed| feed.feed_device()).release();
        self.as_mut().on_short_time_changed(|feed| feed.feed_device()).release();
        self.as_mut().on_battery_changed(|feed| feed.feed_device()).release();
        self.as_mut().on_charging_changed(|feed| feed.feed_device()).release();
        self.as_mut()
            .on_big_screen_changed(|feed| {
                feed.feed_device();
                feed.feed_tokens();
            })
            .release();
        self.as_mut().on_variant_changed(|feed| feed.feed_tokens()).release();
        self.as_mut().on_tone_changed(|feed| feed.feed_tokens()).release();
        self.as_mut().on_reduced_motion_changed(|feed| feed.feed_motion()).release();
        self.as_mut().on_swap_changed(|feed| feed.feed_swap()).release();
        self.as_mut().on_shown_section_changed(|feed| feed.feed_section()).release();
        self.as_mut().on_splash_shown_changed(|feed| feed.feed_splash()).release();
        self.as_mut().on_splash_time_changed(|feed| feed.feed_splash()).release();
        self.as_mut().on_splash_ease_changed(|feed| feed.feed_splash()).release();
        self.as_mut().on_splash_moonrise_changed(|feed| feed.feed_splash()).release();
        self.as_mut().on_now_changed(|feed| {
            feed.feed_words();
            feed.feed_library();
            feed.feed_browse();
        })
        .release();
    }
}

impl qobject::ThemeFeed {
    /// The theme's engine, or none while no theme is loaded.
    fn engine(&self) -> Option<Pin<&mut cxx_qt::QObject>> {
        // Safety: the host is the window's, alive as long as the feed it is handed to.
        let host = unsafe { self.host.as_ref() }?;
        unsafe { host.engine().as_mut() }.map(|e| unsafe { Pin::new_unchecked(e) })
    }

    fn library(&self) -> Option<&LibraryModel> {
        // Safety: the library model is the window's, alive as long as the feed.
        unsafe { self.library.as_ref() }
    }

    /// Whether the host's theme draws a role, so a view no screen reads is never made in its engine.
    fn draws(&self, role: Role) -> bool {
        // Safety: the host is the window's, alive as long as the feed it is handed to.
        unsafe { self.host.as_ref() }.is_some_and(|h| h.provides(role))
    }

    fn draws_any_desktop(&self) -> bool {
        self.draws(Role::DesktopLibrary) || self.draws(Role::DesktopTable) || self.draws(Role::DesktopPlaying) || self.draws(Role::DesktopSettings)
    }

    /// Whether a theme's call of Settings is taken: the theme draws Settings or DesktopSettings and the window shows it.
    fn settings_taken(&self) -> bool {
        self.settings_shown && self.draws(if self.big_screen { Role::Settings } else { Role::DesktopSettings })
    }

    fn page_taken(&self) -> bool {
        self.page_shown && self.draws(Role::Game)
    }

    /// Now, held or the wall clock's.
    fn at(&self) -> i64 {
        if self.now > 0 { self.now } else { words::now() }
    }

    /// Proxies out-of-store regular image files through the host's `image://thumb/<id>` provider.
    fn thumb_or_url(&self, url: String) -> String {
        surface_feed::proxy_thumb_url(unsafe { self.host.as_ref() }, url)
    }

    pub fn attach(self: Pin<&mut Self>) {
        let sink = Sink { feed: self.me.clone(), in_hand: self.in_hand.clone(), chip_return: 0 };
        if let Some(actions) = self.engine().and_then(host::actions) {
            actions.set_sink(Some(Box::new(sink)));
        }
        self.feed_words();
        self.feed_motion();
        self.feed_swap();
        self.feed_tokens();
        self.feed_device();
        self.feed_splash();
        self.feed_library();
        self.feed_home_preview();
        self.feed_section();
        self.feed_session();
        self.feed_browse();
        self.feed_settings();
        self.feed_page();
        self.feed_desktop();
        self.feed_themes();
        self.feed_tools();
        self.feed_collections();
        self.feed_session_live();
    }

    pub fn push(self: Pin<&mut Self>, button: i32, down: bool) {
        if let Some(router) = self.engine().and_then(host::pad_router) {
            router.push(emusen_kit_qt::kinds::PadButton { repr: button }, down);
        }
    }
}

pub(crate) fn host_overrides(host: *const qobject::ThemeHost, big_screen: bool) -> Vec<(bool, String, String)> {
    let Some(host) = (unsafe { host.as_ref() }) else { return Vec::new() };
    let mut overrides = host.overrides();
    if !big_screen {
        for (light, name, value) in host.desktop_overrides() {
            if let Some(slot) = overrides.iter_mut().find(|(l, n, _)| *l == light && *n == name) {
                slot.2 = value;
            } else {
                overrides.push((light, name, value));
            }
        }
    }
    overrides
}
