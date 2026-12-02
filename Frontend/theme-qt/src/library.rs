//! `Library`, the library as a theme reads it (EmuSen_Qt.md §3.2): the consoles, Home's places, the three shelves, the
//! recent and favourite games, and any console's or place's games, each a read-only list fed by the host from the view.

use crate::glue::ffi;
use crate::rows::qobject::ThemeRows;
use crate::view::{self, Row};
use core::pin::Pin;
use cxx_qt::casting::Upcast;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QStringList};
use emusen_qt_models::console_list::{Order, OrderV2, ORDERS, ORDERS_V2, SHOWS, SHOWS_V2};
use cxx_qt_lib::QList;
use emusen_qt_models::library::{LibraryView, FAVOURITES, RECENT};
use emusen_qt_models::words;
use std::collections::HashMap;
use std::rc::Rc;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qlist.h");
        type QList_f64 = cxx_qt_lib::QList<f64>;
        include!("emusen-theme-qt/src/rows.cxxqt.h");
        type ThemeRows = crate::rows::qobject::ThemeRows;
        include!("emusen-theme-qt/src/session.cxxqt.h");
        type QQuickItem = crate::session::qobject::QQuickItem;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element = "Library"]
        #[qml_singleton]
        #[qproperty(*mut ThemeRows, consoles, READ, CONSTANT)]
        #[qproperty(*mut ThemeRows, places, READ, CONSTANT)]
        #[qproperty(*mut ThemeRows, shelves, READ, CONSTANT)]
        #[qproperty(*mut ThemeRows, recent, READ, CONSTANT)]
        #[qproperty(*mut ThemeRows, favourites, READ, CONSTANT)]
        #[qproperty(*mut ThemeRows, collections, READ, CONSTANT)]
        #[qproperty(*mut ThemeRows, shelf, READ, CONSTANT)]
        /// The program's top sections (1.8), and the key of the one shown, empty where the screen shown is none.
        #[qproperty(*mut ThemeRows, sections, READ, CONSTANT)]
        #[qproperty(QString, section, READ, NOTIFY)]
        /// The installed cores, each once in the systems table's order (`key`), and the library's games as All counts them (1.10).
        #[qproperty(*mut ThemeRows, cores, READ, CONSTANT)]
        #[qproperty(i32, game_count, cxx_name = "gameCount", READ, NOTIFY)]
        /// Distinct installed native and libretro core counts and PlayVideos toggle (1.28).
        #[qproperty(i32, native_core_count, cxx_name = "nativeCoreCount", READ, NOTIFY)]
        #[qproperty(i32, libretro_core_count, cxx_name = "libretroCoreCount", READ, NOTIFY)]
        #[qproperty(bool, play_videos, cxx_name = "playVideos", READ, NOTIFY)]
        /// Live Home hero preview video item, active state, position and duration in ms (1.28).
        #[qproperty(*mut QQuickItem, preview_frame, cxx_name = "previewFrame", READ, NOTIFY)]
        #[qproperty(bool, preview_showing, cxx_name = "previewShowing", READ, NOTIFY)]
        #[qproperty(f64, preview_position, cxx_name = "previewPosition", READ, NOTIFY)]
        #[qproperty(f64, preview_duration, cxx_name = "previewDuration", READ, NOTIFY)]
        /// Moves each time a picture's hues have been read and each time the library is fed, so a binding on `artHues` asks again.
        #[qproperty(i32, art_hues_read, cxx_name = "artHuesRead", READ, NOTIFY)]
        type ThemeLibrary = super::ThemeLibraryRust;
    }

    unsafe extern "RustQt" {
        /// The games of a console's id or a place's (`all`, `favourites`, `recent`), the same list each time it is asked.
        #[qinvokable]
        #[cxx_name = "gamesOf"]
        fn games_of(self: Pin<&mut ThemeLibrary>, id: &QString) -> *mut ThemeRows;

        /// Every game whose title holds the words, one list that each search refills.
        #[qinvokable]
        fn search(self: Pin<&mut ThemeLibrary>, words: &QString) -> *mut ThemeRows;
        /// The first `count` games of `gamesOf(id)`, the same list each time it is asked: a fan or a preview of a section.
        #[qinvokable]
        #[cxx_name = "firstOf"]
        fn first_of(self: Pin<&mut ThemeLibrary>, id: &QString, count: i32) -> *mut ThemeRows;
        /// The consoles a chip shows in an order, each maker's together, by name as plates show them (EmuSen_Qt.md §3.4.9).
        #[qinvokable]
        #[cxx_name = "consolesBy"]
        fn consoles_by(self: Pin<&mut ThemeLibrary>, show: i32, order: i32, shortened: &QStringList) -> *mut ThemeRows;
        /// Consoles filtered by Eclipse 2.0 chips and sorted flat globally (1.29).
        #[qinvokable]
        #[cxx_name = "consolesV2By"]
        fn consoles_v2_by(self: Pin<&mut ThemeLibrary>, show: i32, order: i32, shortened: &QStringList) -> *mut ThemeRows;

        /// The hues of a game's art (its hero, else its cover), most prominent first, at most `most`, in degrees; none
        /// while they are read off the GUI thread (`artHuesRead` moves when they are) and for art with no colour or none.
        #[qinvokable]
        #[cxx_name = "artHues"]
        fn art_hues(self: Pin<&mut ThemeLibrary>, key: &QString, most: i32) -> QList_f64;
    }

    impl cxx_qt::Initialize for ThemeLibrary {}
    impl cxx_qt::Threading for ThemeLibrary {}
}

/// The lists, each the singleton's child, and the view they were last fed from.
pub struct ThemeLibraryRust {
    consoles: *mut ThemeRows,
    places: *mut ThemeRows,
    shelves: *mut ThemeRows,
    recent: *mut ThemeRows,
    /// `recent` less the suspended game, which Continue holds.
    shelf: *mut ThemeRows,
    suspended: String,
    favourites: *mut ThemeRows,
    collections: *mut ThemeRows,
    sections: *mut ThemeRows,
    section: QString,
    cores: *mut ThemeRows,
    game_count: i32,
    native_core_count: i32,
    libretro_core_count: i32,
    play_videos: bool,
    preview_frame: *mut qobject::QQuickItem,
    preview_showing: bool,
    preview_position: f64,
    preview_duration: f64,
    held_now: i64,
    games: HashMap<String, *mut ThemeRows>,
    firsts: HashMap<(String, usize), *mut ThemeRows>,
    listed: HashMap<(usize, usize, Vec<String>), *mut ThemeRows>,
    listed_v2: HashMap<(usize, usize, Vec<String>), *mut ThemeRows>,
    found: *mut ThemeRows,
    words: String,
    view: LibraryView,
    /// Home's lines as last fed, and the places the host would decline.
    lines: Vec<(String, bool)>,
    declined: Vec<String>,
    art_hues_read: i32,
    scan_gen: u64,
    /// Cached hues keyed by `(path, count)` with last scan generation and file mtime checked off the GUI thread.
    hues: HashMap<(String, usize), CachedHues>,
    reader: Option<std::sync::mpsc::Sender<AskHues>>,
    url_filter: Option<Rc<dyn Fn(String) -> String>>,
}

struct CachedHues {
    gen: u64,
    modified: Option<std::time::SystemTime>,
    hues: Vec<f64>,
}

struct AskHues {
    path: String,
    most: usize,
    gen: u64,
    prev_modified: Option<std::time::SystemTime>,
}

impl Default for ThemeLibraryRust {
    fn default() -> Self {
        let none = std::ptr::null_mut();
        ThemeLibraryRust {
            consoles: none,
            places: none,
            shelves: none,
            recent: none,
            shelf: none,
            suspended: String::new(),
            favourites: none,
            collections: none,
            sections: none,
            section: QString::default(),
            cores: none,
            game_count: 0,
            native_core_count: 0,
            libretro_core_count: 0,
            play_videos: true,
            preview_frame: std::ptr::null_mut(),
            preview_showing: false,
            preview_position: 0.0,
            preview_duration: 0.0,
            held_now: 0,
            games: HashMap::new(),
            firsts: HashMap::new(),
            listed: HashMap::new(),
            listed_v2: HashMap::new(),
            found: none,
            words: String::new(),
            view: LibraryView::empty(),
            lines: Vec::new(),
            declined: Vec::new(),
            art_hues_read: 0,
            scan_gen: 1,
            hues: HashMap::new(),
            reader: None,
            url_filter: None,
        }
    }
}

/// A list's rows replaced; a null list is none.
fn fill(list: *mut ThemeRows, rows: Vec<Row>) {
    // Safety: every list is the singleton's child, made in `made` and alive as long as the singleton.
    if let Some(list) = unsafe { list.as_mut() } {
        unsafe { Pin::new_unchecked(list) }.replace(rows);
    }
}

fn fill_games(list: *mut ThemeRows, mut rows: Vec<Row>, filter: Option<&dyn Fn(String) -> String>) {
    if let Some(map) = filter {
        view::map_game_urls(&mut rows, map);
    }
    fill(list, rows);
}

fn fill_consoles(list: *mut ThemeRows, mut rows: Vec<Row>, filter: Option<&dyn Fn(String) -> String>) {
    if let Some(map) = filter {
        view::map_console_urls(&mut rows, map);
    }
    fill(list, rows);
}

fn fill_shelves(list: *mut ThemeRows, mut rows: Vec<Row>, filter: Option<&dyn Fn(String) -> String>) {
    if let Some(map) = filter {
        view::map_shelf_urls(&mut rows, map);
    }
    fill(list, rows);
}

/// Only name-order sorts depend on shortened plate keys; other orders share one cache slot.
fn normalize_shortened(by_name: bool, shortened: &QStringList) -> Vec<String> {
    if !by_name {
        return Vec::new();
    }
    let mut short: Vec<String> = QList::<QString>::from(shortened).iter().map(|k| k.to_string()).collect();
    short.sort();
    short.dedup();
    short
}

impl cxx_qt::Initialize for qobject::ThemeLibrary {
    fn initialize(mut self: Pin<&mut Self>) {
        let consoles = self.as_mut().made(&view::CONSOLE_ROLES);
        let places = self.as_mut().made(&view::PLACE_ROLES);
        let shelves = self.as_mut().made(&view::SHELF_ROLES);
        let recent = self.as_mut().made(&view::GAME_ROLES);
        let shelf = self.as_mut().made(&view::GAME_ROLES);
        let favourites = self.as_mut().made(&view::GAME_ROLES);
        let collections = self.as_mut().made(&view::COLLECTION_ROLES);
        let found = self.as_mut().made(&view::GAME_ROLES);
        let sections = self.as_mut().made(&view::SECTION_ROLES);
        let cores = self.as_mut().made(&view::CORE_ROLES);
        fill(sections, view::sections());
        let mut me = self.as_mut().rust_mut();
        me.consoles = consoles;
        me.places = places;
        me.shelves = shelves;
        me.recent = recent;
        me.shelf = shelf;
        me.favourites = favourites;
        me.collections = collections;
        me.found = found;
        me.sections = sections;
        me.cores = cores;
        drop(me);
        self.show(&LibraryView::empty(), "[]");
    }
}

/// First non-empty art path for hue extraction: hero, cover, miximage, box3d, then state snapshot.
pub fn art_hue_path(game: &emusen_qt_models::library::GameRow) -> &str {
    [&game.hero, &game.cover, &game.miximage, &game.box3d, &game.state_picture]
        .into_iter()
        .find(|p| !p.is_empty())
        .map(String::as_str)
        .unwrap_or("")
}

impl qobject::ThemeLibrary {
    pub fn art_hues(mut self: Pin<&mut Self>, key: &QString, most: i32) -> cxx_qt_lib::QList<f64> {
        let mut out = cxx_qt_lib::QList::<f64>::default();
        let Some(game) = self.view.game(&key.to_string()) else { return out };
        let path = art_hue_path(&game).to_owned();
        if path.is_empty() || most <= 0 {
            return out;
        }
        let most = most as usize;
        let gen = self.scan_gen;
        let cache_key = (path.clone(), most);
        let prev_modified = if let Some(cached) = self.hues.get(&cache_key) {
            cached.hues.iter().for_each(|h| out.append(*h));
            if cached.gen == gen {
                return out;
            }
            cached.modified
        } else {
            self.as_mut().rust_mut().hues.insert(cache_key.clone(), CachedHues { gen, modified: None, hues: Vec::new() });
            None
        };
        if let Some(entry) = self.as_mut().rust_mut().hues.get_mut(&cache_key) {
            entry.gen = gen;
        }
        if self.reader.is_none() {
            let (send, take) = std::sync::mpsc::channel::<AskHues>();
            let qt = self.qt_thread();
            std::thread::spawn(move || {
                for asked in take {
                    let modified = std::fs::metadata(&asked.path).and_then(|m| m.modified()).ok();
                    if asked.prev_modified.is_some() && modified == asked.prev_modified {
                        continue;
                    }
                    let hues = emusen_qt_models::art_hues::hues_of_file(&asked.path, asked.most);
                    let sent = qt.queue(move |mut library| {
                        let key = (asked.path, asked.most);
                        let changed = library.hues.get(&key).is_none_or(|c| c.hues != hues);
                        library.as_mut().rust_mut().hues.insert(key, CachedHues { gen: asked.gen, modified, hues });
                        if changed {
                            let read = library.art_hues_read.wrapping_add(1);
                            library.as_mut().rust_mut().art_hues_read = read;
                            library.as_mut().art_hues_read_changed();
                        }
                    });
                    // The library is gone: nothing is left to read for.
                    if sent.is_err() {
                        break;
                    }
                }
            });
            self.as_mut().rust_mut().reader = Some(send);
        }
        if let Some(reader) = &self.reader {
            let _ = reader.send(AskHues { path, most, gen, prev_modified });
        }
        out
    }

    /// A list of the singleton's own with `roles`.
    fn made(self: Pin<&mut Self>, roles: &'static [&'static str]) -> *mut ThemeRows {
        let list = ffi::new_rows(self.upcast_pin());
        // Safety: the list was just made, a child of this singleton.
        if let Some(rows) = unsafe { list.as_mut() } {
            unsafe { Pin::new_unchecked(rows) }.set_roles(roles);
        }
        list
    }

    /// Installs a host URL filter applied to game cover and hero URLs in exposed rows.
    pub fn set_url_filter(mut self: Pin<&mut Self>, filter: Option<Rc<dyn Fn(String) -> String>>) {
        self.as_mut().rust_mut().url_filter = filter;
    }

    /// Current clock instant, using held test timestamp when set.
    fn effective_now(&self) -> i64 {
        if self.held_now > 0 { self.held_now } else { words::now() }
    }

    /// Feeds the live Home hero video preview stage from the trusted host.
    pub fn show_preview(mut self: Pin<&mut Self>, frame: *mut qobject::QQuickItem, showing: bool, position: f64, duration: f64) {
        if self.preview_frame != frame {
            self.as_mut().rust_mut().preview_frame = frame;
            self.as_mut().preview_frame_changed();
        }
        if self.preview_showing != showing {
            self.as_mut().rust_mut().preview_showing = showing;
            self.as_mut().preview_showing_changed();
        }
        if self.preview_position != position {
            self.as_mut().rust_mut().preview_position = position;
            self.as_mut().preview_position_changed();
        }
        if self.preview_duration != duration {
            self.as_mut().rust_mut().preview_duration = duration;
            self.as_mut().preview_duration_changed();
        }
    }

    /// The host's feed: the library's view and Home's lines as the library model publishes them (`homeLines`).
    pub fn show(self: Pin<&mut Self>, view: &LibraryView, home_lines: &str) {
        let now = self.effective_now();
        self.show_at(view, home_lines, now);
    }

    /// Deterministic host feed at `now` seconds since 1970 (0 falls back to wall clock).
    pub fn show_at(mut self: Pin<&mut Self>, view: &LibraryView, home_lines: &str, now: i64) {
        self.as_mut().rust_mut().held_now = now;
        let now = if now > 0 { now } else { words::now() };
        let filter_rc = self.url_filter.clone();
        let filter = filter_rc.as_deref();
        fill_consoles(self.consoles, view::consoles(view), filter);
        fill(self.cores, view::cores(view));
        let games = view::game_count(view);
        if self.game_count != games {
            self.as_mut().rust_mut().game_count = games;
            self.as_mut().game_count_changed();
        }
        let native = view.catalog.native_cores.min(i32::MAX as usize) as i32;
        if self.native_core_count != native {
            self.as_mut().rust_mut().native_core_count = native;
            self.as_mut().native_core_count_changed();
        }
        let libretro = view.catalog.libretro_cores.min(i32::MAX as usize) as i32;
        if self.libretro_core_count != libretro {
            self.as_mut().rust_mut().libretro_core_count = libretro;
            self.as_mut().libretro_core_count_changed();
        }
        let play_videos = view.catalog.play_videos;
        if self.play_videos != play_videos {
            self.as_mut().rust_mut().play_videos = play_videos;
            self.as_mut().play_videos_changed();
        }
        let lines = view::lines_of(home_lines);
        fill(self.places, view::places(view, &lines, &self.declined));
        fill_shelves(self.shelves, view::shelves(view), filter);
        fill_games(self.recent, view::games_of(view, RECENT, now), filter);
        fill_games(self.shelf, view::shelf(view, &self.suspended, now), filter);
        fill_games(self.favourites, view::games_of(view, FAVOURITES, now), filter);
        // The own look's view reads no collections yet (§3.2 as built), so the list stays empty.
        fill(self.collections, view::collections(view));
        for (id, list) in &self.games {
            fill_games(*list, view::games_of(view, id, now), filter);
        }
        for ((id, count), list) in &self.firsts {
            fill_games(*list, view::first_of(view, id, *count, now), filter);
        }
        fill_games(self.found, view::search(view, &self.words, now), filter);
        for ((show, order, short), list) in &self.listed {
            fill_consoles(*list, view::consoles_listed(view, SHOWS[*show], ORDERS[*order], short), filter);
        }
        for ((show, order, short), list) in &self.listed_v2 {
            fill_consoles(*list, view::consoles_v2_listed(view, SHOWS_V2[*show], ORDERS_V2[*order], short), filter);
        }
        // The own look reads the rows, the systems and the catalog alone; the lists' texts and the ES-DE state are not copied (EmuSen_Qt.md §4.15).
        self.as_mut().rust_mut().view = LibraryView { rows: view.rows.clone(), cored: view.cored.clone(), systems: view.systems.clone(), catalog: view.catalog.clone(), ..LibraryView::default() };
        self.as_mut().rust_mut().lines = lines;
        // Bump generation and notify so art overwritten between refreshes is re-checked off the GUI thread.
        let gen = self.scan_gen.wrapping_add(1).max(1);
        self.as_mut().rust_mut().scan_gen = gen;
        let read = self.art_hues_read.wrapping_add(1);
        self.as_mut().rust_mut().art_hues_read = read;
        self.as_mut().art_hues_read_changed();
    }

    /// The host's feed of the places whose `openPlace` it would decline, by key; their rows are not `available`.
    pub fn show_declined(mut self: Pin<&mut Self>, keys: &[String]) {
        if self.declined != keys {
            self.as_mut().rust_mut().declined = keys.to_vec();
            fill(self.places, view::places(&self.view, &self.lines, keys));
        }
    }

    /// The host's feed of the shown screen's section, by its key; empty for a screen that is none.
    pub fn show_section(mut self: Pin<&mut Self>, key: &str) {
        let key = QString::from(key);
        if self.section != key {
            self.as_mut().rust_mut().section = key;
            self.as_mut().section_changed();
        }
    }

    /// The host's feed of the suspended game's file, which the shelf leaves out; empty for none.
    pub fn show_suspended(mut self: Pin<&mut Self>, key: &str) {
        if self.suspended != key {
            let filter = self.url_filter.clone();
            let now = self.effective_now();
            self.as_mut().rust_mut().suspended = key.to_owned();
            fill_games(self.shelf, view::shelf(&self.view, key, now), filter.as_deref());
        }
    }

    pub fn games_of(mut self: Pin<&mut Self>, id: &QString) -> *mut ThemeRows {
        let id = id.to_string();
        if let Some(list) = self.games.get(&id) {
            return *list;
        }
        let filter = self.url_filter.clone();
        let now = self.effective_now();
        let list = self.as_mut().made(&view::GAME_ROLES);
        fill_games(list, view::games_of(&self.view, &id, now), filter.as_deref());
        self.as_mut().rust_mut().games.insert(id, list);
        list
    }

    pub fn first_of(mut self: Pin<&mut Self>, id: &QString, count: i32) -> *mut ThemeRows {
        let key = (id.to_string(), count.max(0) as usize);
        if let Some(list) = self.firsts.get(&key) {
            return *list;
        }
        let filter = self.url_filter.clone();
        let now = self.effective_now();
        let list = self.as_mut().made(&view::GAME_ROLES);
        fill_games(list, view::first_of(&self.view, &key.0, key.1, now), filter.as_deref());
        self.as_mut().rust_mut().firsts.insert(key, list);
        list
    }

    pub fn consoles_by(mut self: Pin<&mut Self>, show: i32, order: i32, shortened: &QStringList) -> *mut ThemeRows {
        let (show, order) = (show.clamp(0, SHOWS.len() as i32 - 1) as usize, order.clamp(0, ORDERS.len() as i32 - 1) as usize);
        let key = (show, order, normalize_shortened(ORDERS[order] == Order::Name, shortened));
        if let Some(list) = self.listed.get(&key) {
            return *list;
        }
        let filter = self.url_filter.clone();
        let list = self.as_mut().made(&view::CONSOLE_ROLES);
        fill_consoles(list, view::consoles_listed(&self.view, SHOWS[key.0], ORDERS[key.1], &key.2), filter.as_deref());
        self.as_mut().rust_mut().listed.insert(key, list);
        list
    }

    pub fn consoles_v2_by(mut self: Pin<&mut Self>, show: i32, order: i32, shortened: &QStringList) -> *mut ThemeRows {
        let (show, order) = (show.clamp(0, SHOWS_V2.len() as i32 - 1) as usize, order.clamp(0, ORDERS_V2.len() as i32 - 1) as usize);
        let key = (show, order, normalize_shortened(ORDERS_V2[order] == OrderV2::Name, shortened));
        if let Some(list) = self.listed_v2.get(&key) {
            return *list;
        }
        let filter = self.url_filter.clone();
        let list = self.as_mut().made(&view::CONSOLE_ROLES);
        fill_consoles(list, view::consoles_v2_listed(&self.view, SHOWS_V2[key.0], ORDERS_V2[key.1], &key.2), filter.as_deref());
        self.as_mut().rust_mut().listed_v2.insert(key, list);
        list
    }

    pub fn search(mut self: Pin<&mut Self>, words: &QString) -> *mut ThemeRows {
        let words = words.to_string();
        let filter = self.url_filter.clone();
        let now = self.effective_now();
        fill_games(self.found, view::search(&self.view, &words, now), filter.as_deref());
        self.as_mut().rust_mut().words = words;
        self.found
    }

    /// The list of a property, for the host's tests of what it fed.
    pub fn list(&self, name: &str) -> Option<&ThemeRows> {
        let list = match name {
            "consoles" => self.consoles,
            "places" => self.places,
            "shelves" => self.shelves,
            "recent" => self.recent,
            "shelf" => self.shelf,
            "favourites" => self.favourites,
            "collections" => self.collections,
            "sections" => self.sections,
            _ => return None,
        };
        // Safety: as `fill`.
        unsafe { list.as_ref() }
    }
}
