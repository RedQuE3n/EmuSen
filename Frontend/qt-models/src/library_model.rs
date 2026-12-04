//! `LibraryModel`, the library's navigation as a QAbstractListModel (EmuSen_Qt.md §1.2.1): library.rs's rows put on
//! Qt. A refresh runs off the GUI thread and comes back through qt_thread().queue, the one way in.

use crate::clients::ClientSource;
use crate::esde_shelves::Metadata;
use crate::esde_texts::EsdeTexts;
use crate::library::{games_of_at, refresh, refresh_with, splash_worlds, LibrarySource, LibraryView, Refreshed, ALL};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant};
use std::collections::HashSet;
use std::sync::Arc;

#[cxx_qt::bridge]
pub mod qobject {
    // Declared once in the crate, here: cxx-qt emits an upcast shim per declaration (EmuSen_Kit.md §7.6).
    unsafe extern "C++Qt" {
        include!(<QtCore/QAbstractListModel>);
        #[qobject]
        type QAbstractListModel;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    /// The roles, from 0 as cxx-qt numbers them (§10.4); QML reads them by name.
    #[qenum(LibraryModel)]
    enum Role {
        Kind,
        Key,
        Name,
        Count,
        Hue,
        Body,
        Maker,
        Year,
        Engine,
        World,
        FullName,
        Status,
        Facts,
        EngineName,
        Libretro,
        CountWords,
        EngineMark,
        Heading,
        Fan,
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(i32, selected_index, cxx_name = "selectedIndex", READ, NOTIFY)]
        #[qproperty(QString, selected_key, cxx_name = "selectedKey", READ, NOTIFY)]
        #[qproperty(QString, problem, READ, NOTIFY)]
        #[qproperty(bool, loading, READ, NOTIFY)]
        #[qproperty(i32, revision, READ, NOTIFY)]
        #[qproperty(bool, favourites_first, cxx_name = "favouritesFirst", READ, NOTIFY)]
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary")]
        #[qproperty(QString, splash_worlds, cxx_name = "splashWorlds", READ, NOTIFY)]
        #[qproperty(i32, splash_planets, cxx_name = "splashPlanets", READ, NOTIFY)]
        #[qproperty(QString, splash_caption, cxx_name = "splashCaption", READ, NOTIFY)]
        #[qproperty(QString, summary, READ, NOTIFY)]
        #[qproperty(i32, places, READ, NOTIFY)]
        #[qproperty(QString, recent, READ, NOTIFY)]
        /// The game last played, by its path; empty where none was.
        #[qproperty(QString, last_played, cxx_name = "lastPlayed", READ, NOTIFY)]
        /// The player's collections as the List card's Filter page lists them: `[{"key", "name", "members"}]`.
        #[qproperty(QString, collections, READ, NOTIFY)]
        #[qproperty(QString, cores)]
        #[qproperty(QString, tool_summaries, cxx_name = "toolSummaries")]
        #[qproperty(bool, dark)]
        #[qproperty(QString, home_lines, cxx_name = "homeLines", READ, NOTIFY)]
        /// The consoles that start with nothing in them, as Start Console lists them (home_card::Startable, as JSON).
        #[qproperty(QString, startable, READ, NOTIFY)]
        /// Whether the grid sorts by the scraper's facts (Year, Rating), so a refresh reads every game's metadata for the
        /// own look too; turned on, the library is read again with them (EmuSen_Qt.md §7.9).
        #[qproperty(bool, by_facts, cxx_name = "byFacts", READ, WRITE = set_by_facts, NOTIFY)]
        /// Whether an ES-DE theme is the library's look: `LibraryStyle` is Theme and `BigPictureTheme` names one.
        #[qproperty(bool, themed, READ, NOTIFY)]
        /// The ES-DE view's settings, shelves, media index and media presence as text (esde_shelves.rs), each written at a
        /// refresh; the three library texts are "[]" and "{}" while the own look is shown.
        #[qproperty(QString, esde_settings, cxx_name = "esdeSettings", READ, NOTIFY)]
        #[qproperty(QString, esde_shelves, cxx_name = "esdeShelves", READ, NOTIFY)]
        #[qproperty(QString, esde_media, cxx_name = "esdeMedia", READ, NOTIFY)]
        #[qproperty(QString, esde_presence, cxx_name = "esdePresence", READ, NOTIFY)]
        /// The theme's system folders, one a line, which the painter sets once the theme is read: a custom collection
        /// the theme styles is then a system of its own.
        #[qproperty(QString, esde_theme_folders, cxx_name = "esdeThemeFolders")]
        /// Opt-in flag set by the application binary to download missing curated console art packs in the background.
        #[qproperty(bool, fetch_packs, cxx_name = "fetchPacks")]
        type LibraryModel = super::LibraryModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_override]
        fn data(self: &LibraryModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &LibraryModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &LibraryModel, parent: &QModelIndex) -> i32;

        /// Reads the source again off the GUI thread; the selection is kept by its key.
        #[qinvokable]
        fn refresh(self: Pin<&mut LibraryModel>);

        /// The settings read again after the library's look was stored: the ES-DE view's settings alone while a theme
        /// stays the look, nothing while none is, else a refresh, which builds or drops the theme's texts.
        #[qinvokable]
        fn restyle(self: Pin<&mut LibraryModel>);

        #[cxx_name = "setByFacts"]
        fn set_by_facts(self: Pin<&mut LibraryModel>, value: bool);

        /// A game's title from its path, for a game the library does not hold (one opened by its file).
        #[qinvokable]
        #[cxx_name = "titleOf"]
        fn title_of(self: &LibraryModel, path: &QString) -> QString;

        /// A game's scraped cover URL from the current library catalog, or empty when none is found.
        #[qinvokable]
        #[cxx_name = "coverOf"]
        fn cover_of(self: &LibraryModel, path: &QString) -> QString;

        /// The facts Settings' panes name, as SettingsModel.facts reads them: every game counted, each system's, and the running game's title.
        #[qinvokable]
        #[cxx_name = "settingsFacts"]
        fn settings_facts(self: &LibraryModel, running: &QString) -> QString;

        /// A row's heading on the grid, by its key: a shelf's short name, a console's name; empty for no row.
        #[qinvokable]
        #[cxx_name = "headingOf"]
        fn heading_of(self: &LibraryModel, key: &QString) -> QString;

        /// A game's console's name from its path, as its facts begin; empty for a game the library does not hold.
        #[qinvokable]
        #[cxx_name = "consoleOf"]
        fn console_of(self: &LibraryModel, path: &QString) -> QString;

        /// A game's file as the scan found it, for its page: `{"path", "system", "package"}`; empty for a game the
        /// library does not hold.
        #[qinvokable]
        #[cxx_name = "gameFile"]
        fn game_file(self: &LibraryModel, path: &QString) -> QString;

        /// The Home card's facts as plain data (home_card.rs): the suspended game by its path, or the console started empty
        /// by its name, and the words of its pause, whether Steam's Game Mode holds the session, the consoles that start
        /// empty (`startable`) and the tools' summaries (`toolSummaries`), each passed in, so a binding on it follows them.
        #[qinvokable]
        #[cxx_name = "homeCardFacts"]
        fn home_card_facts(self: &LibraryModel, suspended: &QString, console: &QString, paused: &QString, game_mode: bool, startable: &QString, tools: &QString) -> QString;

        /// Eclipse Home Card facts including total game count, focused game, suspended console and thumbnail.
        #[qinvokable]
        #[cxx_name = "eclipseHomeCardFacts"]
        fn eclipse_home_card_facts(self: &LibraryModel, suspended: &QString, console: &QString, paused: &QString, game_mode: bool, startable: &QString, tools: &QString, in_hand: &QString) -> QString;

        /// Records the game at `path` as started now, then reads the games again, so Recent and Continue lead with it.
        #[qinvokable]
        fn started(self: Pin<&mut LibraryModel>, path: &QString);

        /// Records `seconds` of play of the game at `path` under the player's limit of `max_hours` (Play time counted up
        /// to), then reads the games again, so its page and the sorts show the time.
        #[qinvokable]
        fn played(self: Pin<&mut LibraryModel>, path: &QString, seconds: f64, max_hours: i32);

        /// Turns the game at `path` a favourite or back, then reads the games again, as the ES-DE view's favourite asks.
        #[qinvokable]
        #[cxx_name = "toggleFavourite"]
        fn toggle_favourite(self: Pin<&mut LibraryModel>, path: &QString);

        /// The games a row leads to, as GameModel reads them: a JSON array, one object a game, written at the refresh.
        #[qinvokable]
        #[cxx_name = "gamesOf"]
        fn games_of(self: &LibraryModel, key: &QString) -> QString;

        /// The row of a key, or -1.
        #[qinvokable]
        #[cxx_name = "indexOf"]
        fn index_of(self: &LibraryModel, key: &QString) -> i32;

        /// Selects a row; false where there is none.
        #[qinvokable]
        fn select(self: Pin<&mut LibraryModel>, index: i32) -> bool;

        /// Into a folder entry of a shelf's gamelist, the entry as the shelves' text gives it; false for any other.
        #[qinvokable]
        #[cxx_name = "esdeEnter"]
        fn esde_enter(self: Pin<&mut LibraryModel>, shelf: &QString, entry: &QString) -> bool;

        /// Up a level of a shelf's gamelist; false at its top, where B is the view's.
        #[qinvokable]
        #[cxx_name = "esdeLeave"]
        fn esde_leave(self: Pin<&mut LibraryModel>, shelf: &QString) -> bool;

        /// The List card's facts for a shelf's gamelist, the entry at `focused` selected (list_card.rs).
        #[qinvokable]
        #[cxx_name = "esdeListFacts"]
        fn esde_list_facts(self: &LibraryModel, shelf: &QString, focused: i32) -> QString;

        /// One of the List card's actions on a shelf's gamelist; the entry to select after it.
        #[qinvokable]
        #[cxx_name = "esdeListAct"]
        fn esde_list_act(self: Pin<&mut LibraryModel>, shelf: &QString, action: &QString, focused: i32) -> i32;

        /// A game's description by its file, which the shelves' text leaves out; empty for none.
        #[qinvokable]
        #[cxx_name = "esdeDescription"]
        fn esde_description(self: &LibraryModel, file: &QString) -> QString;

        /// The search's words over every gamelist.
        #[qinvokable]
        #[cxx_name = "esdeSearch"]
        fn esde_search(self: Pin<&mut LibraryModel>, words: &QString);

        /// Fetches game metadata once in the background when not yet loaded by `byFacts`.
        #[qinvokable]
        #[cxx_name = "ensureMetadata"]
        fn ensure_metadata(self: Pin<&mut LibraryModel>);

        /// Creates a user collection in games.db and refreshes the library.
        #[qinvokable]
        #[cxx_name = "createCollection"]
        fn create_collection(self: Pin<&mut LibraryModel>, name: &QString);

        /// Renames a user collection in games.db and refreshes the library.
        #[qinvokable]
        #[cxx_name = "renameCollection"]
        fn rename_collection(self: Pin<&mut LibraryModel>, id: i64, name: &QString);

        /// Deletes a user collection in games.db and refreshes the library.
        #[qinvokable]
        #[cxx_name = "deleteCollection"]
        fn delete_collection(self: Pin<&mut LibraryModel>, id: i64);

        /// Emitted when cached or catalog game metadata updates.
        #[qsignal]
        #[cxx_name = "metadataChanged"]
        fn metadata_changed(self: Pin<&mut LibraryModel>);

        /// Emitted when a collection mutation is refused (for example a duplicate name).
        #[qsignal]
        #[cxx_name = "collectionProblem"]
        fn collection_problem(self: Pin<&mut LibraryModel>, message: QString);
    }

    unsafe extern "RustQt" {
        #[inherit]
        #[cxx_name = "beginResetModel"]
        fn begin_reset_model(self: Pin<&mut LibraryModel>);

        #[inherit]
        #[cxx_name = "endResetModel"]
        fn end_reset_model(self: Pin<&mut LibraryModel>);
    }

    impl cxx_qt::Threading for LibraryModel {}
    impl cxx_qt::Initialize for LibraryModel {}
}

use qobject::Role;

/// The model's state: the view, its source, and the properties QML reads.
pub struct LibraryModelRust {
    selected_index: i32,
    selected_key: QString,
    problem: QString,
    loading: bool,
    revision: i32,
    favourites_first: bool,
    platform_library: QString,
    splash_worlds: QString,
    splash_planets: i32,
    splash_caption: QString,
    summary: QString,
    /// How many rows are places; they come first.
    places: i32,
    /// The recently played games as GameModel reads them, the most recent first.
    recent: QString,
    last_played: QString,
    collections: QString,
    /// The cores directory the runtime scans; empty for the installation's own.
    cores: QString,
    /// The tools' summaries as Home shows them, `{"scraper": {"brief", "attention"}, ...}`; empty until a tool says.
    tool_summaries: QString,
    /// Whether the dark variant is shown, for the Settings place's line.
    dark: bool,
    /// Home's places' second lines as a JSON array of `{"status", "attention"}`.
    home_lines: QString,
    startable: QString,
    by_facts: bool,
    themed: bool,
    esde_settings: QString,
    esde_shelves: QString,
    esde_media: QString,
    esde_presence: QString,
    esde_theme_folders: QString,
    fetch_packs: bool,
    packs_fetched: bool,
    view: LibraryView,
    source: Option<Arc<dyn LibrarySource>>,
    client: Option<Arc<ClientSource>>,
    extra_metadata: Vec<(String, Metadata)>,
    metadata_asking: bool,
    metadata_games: usize,
}

impl Default for LibraryModelRust {
    fn default() -> Self {
        LibraryModelRust {
            selected_index: -1,
            selected_key: QString::default(),
            problem: QString::default(),
            loading: false,
            revision: 0,
            favourites_first: true,
            platform_library: QString::default(),
            splash_worlds: QString::default(),
            splash_planets: 0,
            splash_caption: QString::default(),
            summary: QString::default(),
            places: 0,
            recent: QString::default(),
            last_played: QString::default(),
            collections: QString::default(),
            cores: QString::default(),
            tool_summaries: QString::default(),
            dark: true,
            home_lines: QString::from("[]"),
            startable: QString::from("[]"),
            by_facts: false,
            themed: false,
            esde_settings: QString::default(),
            esde_shelves: QString::from("[]"),
            esde_media: QString::from("{}"),
            esde_presence: QString::from("{}"),
            esde_theme_folders: QString::default(),
            fetch_packs: false,
            packs_fetched: false,
            view: LibraryView::empty(),
            source: None,
            client: None,
            extra_metadata: Vec::new(),
            metadata_asking: false,
            metadata_games: 0,
        }
    }
}

impl cxx_qt::Initialize for qobject::LibraryModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().publish();
        self.as_mut().on_platform_library_changed(|model| model.connect()).release();
        self.as_mut().on_fetch_packs_changed(|model| model.maybe_fetch_packs()).release();
        self.as_mut().on_tool_summaries_changed(|model| model.publish()).release();
        self.as_mut().on_dark_changed(|model| model.publish()).release();
        self.as_mut()
            .on_esde_theme_folders_changed(|mut model| {
                let folders = model.esde_theme_folders.to_string().lines().map(str::to_owned).filter(|l| !l.is_empty()).collect();
                model.as_mut().rust_mut().view.gamelists.theme_folders = folders;
                model.rewrite();
            })
            .release();
    }
}

impl qobject::LibraryModel {
    /// The whole view as last read, for a host that curates it (an EmuSen theme's `Library`, EmuSen_Qt.md §3.2).
    pub fn view(&self) -> &LibraryView {
        &self.view
    }

    /// The source the view was read from, for a host that reads one game's facts off the GUI thread; none before a read.
    pub fn source(&self) -> Option<Arc<dyn LibrarySource>> {
        self.source.clone()
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = self.view.rows.rows().get(index.row() as usize) else {
            return QVariant::default();
        };
        let text = |s: &str| QVariant::from(&QString::from(s));
        match (Role { repr: role }) {
            Role::Kind => text(row.kind.map_or("", |k| k.name())),
            Role::Key => text(&row.key),
            Role::Name => text(&row.name),
            Role::Count => QVariant::from(&(row.count as i32)),
            Role::Hue => QVariant::from(&row.hue),
            Role::Body => text(&row.body),
            Role::Maker => text(&row.maker),
            Role::Year => QVariant::from(&row.year),
            Role::Engine => text(&row.engine),
            Role::World => text(&row.world),
            Role::FullName => text(&row.full_name),
            Role::Status => text(&row.status),
            Role::Facts => text(&row.facts),
            Role::EngineName => text(&row.engine_name),
            Role::Libretro => QVariant::from(&row.libretro),
            Role::CountWords => text(&crate::words::games(row.count)),
            Role::EngineMark => text(&row.engine_mark),
            Role::Heading => text(&row.heading),
            Role::Fan => text(&row.fan),
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        let names = [
            (Role::Kind, "kind"),
            (Role::Key, "key"),
            (Role::Name, "name"),
            (Role::Count, "count"),
            (Role::Hue, "hue"),
            (Role::Body, "body"),
            (Role::Maker, "maker"),
            (Role::Year, "year"),
            (Role::Engine, "engine"),
            (Role::World, "world"),
            (Role::FullName, "fullName"),
            (Role::Status, "status"),
            (Role::Facts, "facts"),
            (Role::EngineName, "engineName"),
            (Role::Libretro, "libretro"),
            (Role::CountWords, "countWords"),
            (Role::EngineMark, "engineMark"),
            (Role::Heading, "heading"),
            (Role::Fan, "fan"),
        ];
        for (role, name) in names {
            roles.insert(role.repr, QByteArray::from(name));
        }
        roles
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.view.rows.rows().len() as i32
    }

    pub fn set_by_facts(mut self: Pin<&mut Self>, value: bool) {
        if self.by_facts == value {
            return;
        }
        self.as_mut().rust_mut().by_facts = value;
        self.as_mut().by_facts_changed();
        // The facts read once are kept by every later refresh while wanted; the own look reads them now.
        if value && !self.view.esde_settings.themed {
            self.refresh();
        }
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        let Some(source) = self.source.clone() else { return };
        self.as_mut().show_loading(true);
        let (qt, gamelists, by_facts) = (self.qt_thread(), self.view.gamelists.clone(), self.by_facts);
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:refresh", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let refreshed = refresh_with(source.as_ref(), &gamelists, by_facts);
            let texts = texts_of(&refreshed);
            let _ = qt.queue(move |model| model.apply(None, refreshed, texts));
        });
    }

    pub fn restyle(self: Pin<&mut Self>) {
        let Some(source) = self.source.clone() else { return };
        let (qt, was) = (self.qt_thread(), self.view.esde_settings.themed);
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:restyle", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let settings = source.settings();
            let now = settings.as_ref().ok().map(|s| crate::esde_shelves::settings_of(s).themed);
            let _ = qt.queue(move |model| match (was, now, settings) {
                (true, Some(true), Ok(settings)) => model.restyled(settings),
                (false, Some(false), Ok(settings)) => model.apply_settings(settings),
                (false, Some(false), Err(_)) => {}
                _ => model.refresh(),
            });
        });
    }

    /// Updates cached settings and `favouritesFirst` when staying off ES-DE theme mode.
    fn apply_settings(mut self: Pin<&mut Self>, settings: serde_json::Value) {
        let fav_first = favourites_first_of(&settings);
        let fav_changed = self.favourites_first != fav_first;
        {
            let mut m = self.as_mut().rust_mut();
            m.view.catalog.settings = settings;
            if fav_changed {
                m.favourites_first = fav_first;
            }
        }
        if fav_changed {
            self.favourites_first_changed();
        }
    }

    /// The ES-DE view's settings as `restyle` read them, the theme staying the look.
    fn restyled(mut self: Pin<&mut Self>, settings: serde_json::Value) {
        let esde = crate::esde_shelves::settings_of(&settings);
        let changed = esde.text != self.view.esde_settings.text;
        let fav_first = favourites_first_of(&settings);
        let fav_changed = self.favourites_first != fav_first;
        {
            let mut m = self.as_mut().rust_mut();
            let m = &mut *m;
            if changed {
                m.esde_settings = QString::from(esde.text.as_str());
            }
            if fav_changed {
                m.favourites_first = fav_first;
            }
            m.view.esde_settings = esde;
            m.view.catalog.settings = settings;
        }
        if fav_changed {
            self.as_mut().favourites_first_changed();
        }
        self.announce_esde([changed, false, false, false]);
    }

    /// Metadata from the catalog when loaded, or from background `ensureMetadata`.
    pub fn effective_metadata(&self) -> &[(String, Metadata)] {
        if !self.view.catalog.metadata.is_empty() {
            &self.view.catalog.metadata
        } else {
            &self.extra_metadata
        }
    }

    pub fn ensure_metadata(mut self: Pin<&mut Self>) {
        if self.loading || !self.view.catalog.metadata.is_empty() || self.metadata_asking {
            return;
        }
        let games_len = self.view.catalog.games.len();
        if games_len == 0 || (!self.extra_metadata.is_empty() && self.metadata_games == games_len) {
            return;
        }
        let Some(source) = self.source.clone() else { return };
        self.as_mut().rust_mut().metadata_asking = true;
        let games = self.view.catalog.games.clone();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:metadata", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let loaded = source.metadata(&games).unwrap_or_default();
            let _ = qt.queue(move |mut model| {
                let mut m = model.as_mut().rust_mut();
                m.extra_metadata = loaded;
                m.metadata_games = games_len;
                m.metadata_asking = false;
                model.as_mut().metadata_changed();
            });
        });
    }

    pub fn create_collection(self: Pin<&mut Self>, name: &QString) {
        let trimmed = name.to_string().trim().to_owned();
        if !trimmed.is_empty() {
            let at = crate::words::utc(crate::words::now());
            self.change_collection(serde_json::json!({ "op": "create_collection", "name": trimmed, "at": at }), true);
        }
    }

    pub fn rename_collection(self: Pin<&mut Self>, id: i64, name: &QString) {
        let trimmed = name.to_string().trim().to_owned();
        if !trimmed.is_empty() {
            self.change_collection(serde_json::json!({ "op": "rename_collection", "id": id, "name": trimmed }), true);
        }
    }

    pub fn delete_collection(self: Pin<&mut Self>, id: i64) {
        self.change_collection(serde_json::json!({ "op": "delete_collection", "id": id }), false);
    }

    fn change_collection(self: Pin<&mut Self>, op: serde_json::Value, check_duplicate: bool) {
        let (Some(client), Some(source)) = (self.client.clone(), self.source.clone()) else { return };
        let (qt, gamelists, by_facts) = (self.qt_thread(), self.view.gamelists.clone(), self.by_facts);
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:collection", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let answer = match client.library.change(&op) {
                Ok(v) => v,
                Err(why) => {
                    let msg = QString::from(why.to_string().as_str());
                    let _ = qt.queue(move |model| model.collection_problem(msg));
                    return;
                }
            };
            if check_duplicate && (answer.is_null() || answer == serde_json::Value::Bool(false)) {
                let _ = qt.queue(move |model| model.collection_problem(QString::from("A collection with that name already exists.")));
                return;
            }
            let refreshed = refresh_with(source.as_ref(), &gamelists, by_facts);
            let texts = texts_of(&refreshed);
            let _ = qt.queue(move |model| model.apply(None, refreshed, texts));
        });
    }

    pub fn heading_of(&self, key: &QString) -> QString {
        let key = key.to_string();
        if let Some(id) = key.strip_prefix("collection:").and_then(|s| s.parse::<i64>().ok()) {
            let name = self.view.catalog.collections.iter().find(|c| c.id == id).map_or("", |c| c.name.as_str());
            return QString::from(name);
        }
        if let Some(genre) = key.strip_prefix("genre:") {
            return QString::from(genre);
        }
        self.view.rows.rows().iter().find(|r| r.key == key).map_or_else(QString::default, |r| QString::from(r.heading.as_str()))
    }

    pub fn console_of(&self, path: &QString) -> QString {
        QString::from(self.view.console_of(&path.to_string()).as_str())
    }

    pub fn game_file(&self, path: &QString) -> QString {
        let path = path.to_string();
        let Some(g) = self.view.catalog.games.iter().find(|g| g.path == path) else { return QString::default() };
        QString::from(serde_json::json!({ "path": g.path, "system": g.system, "package": g.package }).to_string().as_str())
    }

    pub fn title_of(&self, path: &QString) -> QString {
        QString::from(crate::library::title_of(&path.to_string()).as_str())
    }

    pub fn cover_of(&self, path: &QString) -> QString {
        let path = path.to_string();
        let art = self.view.catalog.covers.iter().find(|(p, _)| *p == path).map_or("", |(_, f)| f.as_str());
        QString::from(crate::game_model::cover_url(art).as_str())
    }

    pub fn settings_facts(&self, running: &QString) -> QString {
        let running = running.to_string();
        let title = if running.is_empty() { String::new() } else { crate::library::title_of(&running) };
        let mut systems = serde_json::Map::new();
        for game in &self.view.catalog.games {
            let system = game.system.clone().unwrap_or_default();
            let n = systems.get(&system).and_then(serde_json::Value::as_u64).unwrap_or(0) + 1;
            systems.insert(system, n.into());
        }
        // The running game's path and system, which Settings ▸ Controllers opens on (EmuSen_Qt.md §7.7.H).
        let system = self.view.catalog.games.iter().find(|g| g.path == running).and_then(|g| g.system.clone()).unwrap_or_default();
        // The game last played and its cheats, which Settings' Cheats opens or is held without.
        let last = self.view.catalog.recent.first().cloned().unwrap_or_default();
        let facts = serde_json::json!({ "games": self.view.catalog.games.len(), "running": title, "systems": systems, "game": running, "system": system,
            "last": last, "lastCheats": self.view.catalog.last_cheats });
        QString::from(facts.to_string().as_str())
    }

    pub fn home_card_facts(&self, suspended: &QString, console: &QString, paused: &QString, game_mode: bool, startable: &QString, tools: &QString) -> QString {
        let suspended = suspended.to_string();
        let (startable, tools, unread) = crate::home_card::read_lists(&startable.to_string(), &tools.to_string());
        let facts = crate::home_card::Facts {
            suspended: if !suspended.is_empty() {
                crate::library::title_of(&suspended)
            } else if !console.is_empty() {
                crate::session::console_session_name(&console.to_string())
            } else {
                String::new()
            },
            paused: paused.to_string(),
            game_mode,
            startable,
            tools,
            unread,
            ..crate::home_card::Facts::default()
        };
        QString::from(facts.to_json().as_str())
    }

    pub fn eclipse_home_card_facts(&self, suspended: &QString, console: &QString, paused: &QString, game_mode: bool, startable: &QString, tools: &QString, in_hand: &QString) -> QString {
        let suspended = suspended.to_string();
        let console = console.to_string();
        let in_hand = in_hand.to_string();
        let (startable, tools, unread) = crate::home_card::read_lists(&startable.to_string(), &tools.to_string());
        let (suspended_name, suspended_console, suspended_picture) = if !suspended.is_empty() {
            let art = self.view.catalog.heroes.iter().chain(self.view.catalog.covers.iter()).find(|(p, _)| *p == suspended).map_or("", |(_, f)| f.as_str());
            (crate::library::title_of(&suspended), self.view.console_of(&suspended), crate::game_model::cover_url(art))
        } else if !console.is_empty() {
            (crate::session::console_session_name(&console), console, String::new())
        } else {
            (String::new(), String::new(), String::new())
        };
        let facts = crate::home_card::Facts {
            suspended: suspended_name,
            suspended_console,
            suspended_picture,
            paused: paused.to_string(),
            total_games: self.view.catalog.games.len(),
            in_hand: if in_hand.is_empty() { String::new() } else { crate::library::title_of(&in_hand) },
            search: true,
            game_mode,
            startable,
            tools,
            unread,
            ..crate::home_card::Facts::default()
        };
        QString::from(facts.to_json().as_str())
    }

    pub fn started(mut self: Pin<&mut Self>, path: &QString) {
        let Some(source) = self.source.clone() else { return };
        self.as_mut().show_loading(true);
        let (qt, path, gamelists, by_facts) = (self.qt_thread(), path.to_string(), self.view.gamelists.clone(), self.by_facts);
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:started", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let refreshed = source.started(&path).and_then(|()| refresh_with(source.as_ref(), &gamelists, by_facts));
            let texts = texts_of(&refreshed);
            let _ = qt.queue(move |model| model.apply(None, refreshed, texts));
        });
    }

    pub fn played(self: Pin<&mut Self>, path: &QString, seconds: f64, max_hours: i32) {
        let Some(source) = self.source.clone() else { return };
        let (qt, path, gamelists, by_facts) = (self.qt_thread(), path.to_string(), self.view.gamelists.clone(), self.by_facts);
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:played", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let refreshed = source.played_for(&path, seconds, max_hours).and_then(|_| refresh_with(source.as_ref(), &gamelists, by_facts));
            let texts = texts_of(&refreshed);
            let _ = qt.queue(move |model| model.apply(None, refreshed, texts));
        });
    }

    pub fn toggle_favourite(self: Pin<&mut Self>, path: &QString) {
        let Some(source) = self.source.clone() else { return };
        let (qt, path, gamelists, by_facts) = (self.qt_thread(), path.to_string(), self.view.gamelists.clone(), self.by_facts);
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:favourite", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let refreshed = source.toggle_favourite(&path).and_then(|()| refresh_with(source.as_ref(), &gamelists, by_facts));
            let texts = texts_of(&refreshed);
            let _ = qt.queue(move |model| model.apply(None, refreshed, texts));
        });
    }

    /// Toggles favourites for a batch of game paths on a single worker thread and refreshes once.
    pub fn batch_favourite(self: Pin<&mut Self>, paths: Vec<String>, on: bool) {
        if paths.is_empty() {
            return;
        }
        let Some(source) = self.source.clone() else { return };
        let games = self.view.catalog.games.clone();
        let (qt, gamelists, by_facts) = (self.qt_thread(), self.view.gamelists.clone(), self.by_facts);
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:batch-fav", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let refreshed = source.favourites(&games).and_then(|favs| {
                let fav_set: HashSet<String> = favs.into_iter().collect();
                for path in paths {
                    if fav_set.contains(&path) != on {
                        source.toggle_favourite(&path)?;
                    }
                }
                refresh_with(source.as_ref(), &gamelists, by_facts)
            });
            let texts = texts_of(&refreshed);
            let _ = qt.queue(move |model| model.apply(None, refreshed, texts));
        });
    }

    /// Adds a batch of game paths to a user collection on a single worker thread and refreshes once.
    pub fn batch_add_to_collection(self: Pin<&mut Self>, collection_id: i64, paths: Vec<String>) {
        if paths.is_empty() {
            return;
        }
        let (Some(client), Some(source)) = (self.client.clone(), self.source.clone()) else { return };
        let (qt, gamelists, by_facts) = (self.qt_thread(), self.view.gamelists.clone(), self.by_facts);
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:batch-col", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            for path in paths {
                if let Err(why) = client.library.change(&serde_json::json!({ "op": "add_to_collection", "id": collection_id, "path": path })) {
                    let msg = QString::from(why.to_string().as_str());
                    let _ = qt.queue(move |model| model.collection_problem(msg));
                    return;
                }
            }
            let refreshed = refresh_with(source.as_ref(), &gamelists, by_facts);
            let texts = texts_of(&refreshed);
            let _ = qt.queue(move |model| model.apply(None, refreshed, texts));
        });
    }

    pub fn games_of(&self, key: &QString) -> QString {
        let key = key.to_string();
        if let Some(id) = key.strip_prefix("collection:").and_then(|s| s.parse::<i64>().ok()) {
            let members: HashSet<&str> = self
                .view
                .catalog
                .collections
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.members.iter().map(String::as_str).collect())
                .unwrap_or_default();
            let rows: Vec<_> = games_of_at(ALL, &self.view.systems, &self.view.catalog, crate::words::now())
                .into_iter()
                .filter(|g| members.contains(g.path.as_str()))
                .collect();
            return QString::from(crate::games::to_json(&rows).as_str());
        }
        if let Some(genre) = key.strip_prefix("genre:") {
            let paths: HashSet<&str> = self
                .effective_metadata()
                .iter()
                .filter(|(_, m)| m.get("genre").is_some_and(|g| g.trim().eq_ignore_ascii_case(genre)))
                .map(|(p, _)| p.as_str())
                .collect();
            let rows: Vec<_> = games_of_at(ALL, &self.view.systems, &self.view.catalog, crate::words::now())
                .into_iter()
                .filter(|g| paths.contains(g.path.as_str()))
                .collect();
            return QString::from(crate::games::to_json(&rows).as_str());
        }
        QString::from(self.view.games_text(&key))
    }

    pub fn index_of(&self, key: &QString) -> i32 {
        let key = key.to_string();
        self.view.rows.rows().iter().position(|r| r.key == key).map_or(-1, |i| i as i32)
    }

    pub fn select(mut self: Pin<&mut Self>, index: i32) -> bool {
        let taken = index >= 0 && self.as_mut().rust_mut().view.rows.select(index as usize);
        self.publish();
        taken
    }

    pub fn esde_enter(mut self: Pin<&mut Self>, shelf: &QString, entry: &QString) -> bool {
        let Ok(entry) = crate::esde_shelves::EsdeGame::from_text(&entry.to_string()) else { return false };
        let Some(found) = self.view.esde_state.shelf(&shelf.to_string()).cloned() else { return false };
        let entered = self.as_mut().rust_mut().view.gamelists.enter(&found, &entry);
        if entered {
            self.rewrite();
        }
        entered
    }

    pub fn esde_leave(mut self: Pin<&mut Self>, shelf: &QString) -> bool {
        let Some(found) = self.view.esde_state.shelf(&shelf.to_string()).cloned() else { return false };
        let left = self.as_mut().rust_mut().view.gamelists.leave(&found);
        if left {
            self.rewrite();
        }
        left
    }

    pub fn esde_list_facts(&self, shelf: &QString, focused: i32) -> QString {
        let console = self.view.startable_on_shelf(&shelf.to_string());
        let facts = self.view.esde_state.summaries.get(&shelf.to_string()).map(|s| crate::list_card::esde_facts(s, focused.max(0) as usize, console.as_ref()));
        QString::from(facts.unwrap_or(serde_json::Value::Null).to_string().as_str())
    }

    pub fn esde_list_act(mut self: Pin<&mut Self>, shelf: &QString, action: &QString, focused: i32) -> i32 {
        use crate::list_card::{action_of, EVERY_GAME, FAVOURITES_ONLY, JUMP, RANDOM, SORT};
        let name = shelf.to_string();
        let (Some(found), Some(summary)) = (self.view.esde_state.shelf(&name).cloned(), self.view.esde_state.summaries.get(&name).cloned()) else { return focused };
        let at = focused.max(0) as usize;
        let settings = self.view.esde_state.base.settings.clone();
        match action_of(&action.to_string()) {
            (SORT, by) => {
                self.as_mut().rust_mut().view.gamelists.step_sort(&found, &settings, by);
                self.rewrite();
                0
            }
            (FAVOURITES_ONLY | EVERY_GAME, _) => {
                let on = action.to_string() == FAVOURITES_ONLY;
                self.as_mut().rust_mut().view.gamelists.favourites_only(&found, on);
                self.rewrite();
                0
            }
            (JUMP, by) => {
                let here = summary.entry_letters.get(at).cloned().unwrap_or_default();
                crate::listing::jump_letter(&summary.letters, &here, by).map_or(focused, |row| row as i32)
            }
            (RANDOM, _) => {
                let draw = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as u64);
                crate::gamelists::random_index(summary.entry_letters.len(), at, draw) as i32
            }
            _ => focused,
        }
    }

    pub fn esde_description(&self, file: &QString) -> QString {
        QString::from(self.view.esde_state.description_of(&file.to_string()).unwrap_or(""))
    }

    pub fn esde_search(mut self: Pin<&mut Self>, words: &QString) {
        self.as_mut().rust_mut().view.gamelists.search = words.to_string();
        self.rewrite();
    }

    /// The ES-DE texts written again from what the last refresh read, off the GUI thread, after a choice of a gamelist.
    fn rewrite(self: Pin<&mut Self>) {
        if !self.view.esde_settings.themed {
            return;
        }
        let (qt, base, gamelists) = (self.qt_thread(), self.view.esde_state.base.clone(), self.view.gamelists.clone());
        let settings = self.view.esde_settings.clone();
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:rewrite", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let (esde, state) = crate::esde_shelves::build(base, &gamelists);
            let texts = EsdeTexts::of(&settings, &esde);
            let _ = qt.queue(move |model| model.apply_esde(esde, state, texts));
        });
    }

    /// A rewrite's texts applied on the GUI thread, each announced when it changed.
    fn apply_esde(mut self: Pin<&mut Self>, esde: crate::esde_shelves::Esde, state: crate::esde_shelves::EsdeState, texts: EsdeTexts) {
        let old = &self.view.esde;
        let changed = [false, old.shelves != esde.shelves, old.media != esde.media, old.presence != esde.presence];
        let EsdeTexts([_, shelves, media, presence]) = texts;
        {
            let mut m = self.as_mut().rust_mut();
            let m = &mut *m;
            m.view.esde = esde;
            m.view.esde_state = state;
            for ((slot, text), c) in [&mut m.esde_shelves, &mut m.esde_media, &mut m.esde_presence].into_iter().zip([shelves, media, presence]).zip(&changed[1..]) {
                if *c {
                    *slot = text;
                }
            }
        }
        self.announce_esde(changed);
    }

    /// Opens the clients once the platform library is named, then refreshes, off the GUI thread.
    fn connect(mut self: Pin<&mut Self>) {
        let library = self.platform_library.to_string();
        if library.is_empty() {
            return;
        }
        self.as_mut().show_loading(true);
        let cores = self.cores.to_string();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:connect", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let (source, client, refreshed): (Option<Arc<dyn LibrarySource>>, Option<Arc<ClientSource>>, Refreshed) =
                match crate::clients::source_for(&library, &cores) {
                    Ok(client) => {
                        let client = Arc::new(client);
                        let source: Arc<dyn LibrarySource> = client.clone();
                        // The systems come before the scan, so Moonrise's planets do not wait for the games.
                        if let Ok(systems) = source.systems() {
                            let worlds = splash_worlds(&systems);
                            let _ = qt.queue(move |model| model.show_splash(worlds));
                        }
                        // An ES-DE theme's view is shown from a first read, the metadata and media following (§4.15).
                        let themed = source.settings().is_ok_and(|s| crate::esde_shelves::settings_of(&s).themed);
                        if themed {
                            let (first, shown, c) = (refresh(&crate::library::FirstLook(source.as_ref())), source.clone(), client.clone());
                            let texts = texts_of(&first);
                            let _ = qt.queue(move |model| model.apply_with_client(Some(shown), Some(c), first, texts));
                        }
                        let refreshed = refresh(source.as_ref());
                        (Some(source), Some(client), refreshed)
                    }
                    Err(words) => (None, None, Err(words)),
                };
            let texts = texts_of(&refreshed);
            let _ = qt.queue(move |model| model.apply_with_client(source, client, refreshed, texts));
        });
    }

    fn apply(self: Pin<&mut Self>, source: Option<Arc<dyn LibrarySource>>, refreshed: Refreshed, texts: Option<EsdeTexts>) {
        self.apply_with_client(source, None, refreshed, texts);
    }

    /// A refresh's answer applied on the GUI thread: the rows reset with the selection kept, the properties published.
    fn apply_with_client(mut self: Pin<&mut Self>, source: Option<Arc<dyn LibrarySource>>, client: Option<Arc<ClientSource>>, refreshed: Refreshed, texts: Option<EsdeTexts>) {
        if source.is_some() {
            self.as_mut().rust_mut().source = source;
        }
        if client.is_some() {
            self.as_mut().rust_mut().client = client;
        }
        let rows_change = refreshed.is_ok();
        if rows_change {
            self.as_mut().begin_reset_model();
        }
        let changed = {
            let mut m = self.as_mut().rust_mut();
            let m = &mut *m;
            if rows_change && m.view.catalog.games.len() != m.metadata_games {
                m.extra_metadata.clear();
                m.metadata_games = 0;
            }
            let shown = [&mut m.esde_settings, &mut m.esde_shelves, &mut m.esde_media, &mut m.esde_presence];
            crate::esde_texts::take(&mut m.view, shown, refreshed, texts)
        };
        if rows_change {
            self.as_mut().end_reset_model();
        }
        self.as_mut().announce_esde(changed);
        self.as_mut().show_loading(false);
        self.as_mut().publish();
        if rows_change {
            let next_rev = self.revision.wrapping_add(1);
            self.as_mut().rust_mut().revision = next_rev;
            self.as_mut().revision_changed();
        }
        self.as_mut().maybe_fetch_packs();
        if rows_change {
            self.metadata_changed();
        }
    }

    /// Spawns a one-shot background download for curated console art when opted in and below pack version 3.
    fn maybe_fetch_packs(mut self: Pin<&mut Self>) {
        if !self.fetch_packs || self.packs_fetched {
            return;
        }
        let Some(client) = self.client.clone() else { return };
        self.as_mut().rust_mut().packs_fetched = true;
        let Ok(Some(media_dir)) = client.platform.directory(emusen_platform_client::galaxia::consts::DIR_MEDIA) else {
            return;
        };
        let target_dir = media_dir.join("consoles");
        if local_pack_version(&target_dir).is_some_and(|v| v >= 3) {
            return;
        }
        let platform = client.platform.clone();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-lib-work", "library-worker:art-pack", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            if fetch_console_art_pack(&platform, &target_dir) {
                let _ = qt.queue(|model| model.refresh());
            }
        });
    }

    /// The ES-DE view's texts that changed and whether it is shown, announced after a refresh and never on a step, since
    /// the shelves' text grows with the library.
    fn announce_esde(mut self: Pin<&mut Self>, changed: [bool; 4]) {
        if changed[0] {
            self.as_mut().esde_settings_changed();
        }
        if changed[1] {
            self.as_mut().esde_shelves_changed();
        }
        if changed[2] {
            self.as_mut().esde_media_changed();
        }
        if changed[3] {
            self.as_mut().esde_presence_changed();
        }
        let themed = self.view.esde_settings.themed;
        if self.themed != themed {
            self.as_mut().rust_mut().themed = themed;
            self.themed_changed();
        }
    }

    /// Moonrise's worlds, one line each, and its caption, from the systems.
    fn show_splash(mut self: Pin<&mut Self>, worlds: Vec<String>) {
        let caption = QString::from(crate::words::splash_caption(worlds.len()));
        let planets = worlds.len() as i32;
        self.as_mut().rust_mut().splash_worlds = QString::from(worlds.join("\n"));
        self.as_mut().splash_worlds_changed();
        self.as_mut().rust_mut().splash_planets = planets;
        self.as_mut().splash_planets_changed();
        self.as_mut().rust_mut().splash_caption = caption;
        self.splash_caption_changed();
    }

    /// Whether a refresh is running, as a read-only property.
    fn show_loading(mut self: Pin<&mut Self>, loading: bool) {
        if self.loading != loading {
            self.as_mut().rust_mut().loading = loading;
            self.loading_changed();
        }
    }

    /// The selection and the problem as read-only properties, each announced when it changed.
    fn publish(mut self: Pin<&mut Self>) {
        let index = self.view.rows.selected().map_or(-1, |i| i as i32);
        let key = QString::from(self.view.rows.selected_key().unwrap_or(""));
        let problem = QString::from(self.view.problem.as_str());
        let summary = QString::from(self.view.summary().as_str());
        let places = self.view.rows.rows().iter().filter(|r| r.kind == Some(crate::library::Kind::Place)).count() as i32;
        if self.places != places {
            self.as_mut().rust_mut().places = places;
            self.as_mut().places_changed();
        }
        let recent = QString::from(self.view.games_text(crate::library::RECENT));
        if self.recent != recent {
            self.as_mut().rust_mut().recent = recent;
            self.as_mut().recent_changed();
        }
        let last = QString::from(self.view.catalog.recent.first().map_or("", String::as_str));
        if self.last_played != last {
            self.as_mut().rust_mut().last_played = last;
            self.as_mut().last_played_changed();
        }
        let collections = QString::from(crate::list_card::collections_text(&self.view.catalog.collections).as_str());
        if self.collections != collections {
            self.as_mut().rust_mut().collections = collections;
            self.as_mut().collections_changed();
        }
        let tools = serde_json::from_str(&self.tool_summaries.to_string()).unwrap_or(serde_json::Value::Null);
        let settings = crate::words::settings_line(self.dark, &self.view.catalog.settings);
        let lines: Vec<serde_json::Value> = crate::words::home_lines(self.view.catalog.games.len(), &tools, &settings)
            .into_iter()
            .map(|(status, attention)| serde_json::json!({ "status": status, "attention": attention }))
            .collect();
        let home_lines = QString::from(serde_json::Value::Array(lines).to_string().as_str());
        if self.home_lines != home_lines {
            self.as_mut().rust_mut().home_lines = home_lines;
            self.as_mut().home_lines_changed();
        }
        let startable = QString::from(serde_json::to_string(&self.view.startable()).unwrap_or_else(|_| "[]".into()).as_str());
        if self.startable != startable {
            self.as_mut().rust_mut().startable = startable;
            self.as_mut().startable_changed();
        }
        if self.summary != summary {
            self.as_mut().rust_mut().summary = summary;
            self.as_mut().summary_changed();
        }
        if self.selected_index != index {
            self.as_mut().rust_mut().selected_index = index;
            self.as_mut().selected_index_changed();
        }
        if self.selected_key != key {
            self.as_mut().rust_mut().selected_key = key;
            self.as_mut().selected_key_changed();
        }
        let favourites_first = favourites_first_of(&self.view.catalog.settings);
        if self.favourites_first != favourites_first {
            self.as_mut().rust_mut().favourites_first = favourites_first;
            self.as_mut().favourites_first_changed();
        }
        if self.problem != problem {
            self.as_mut().rust_mut().problem = problem;
            self.problem_changed();
        }
    }
}

/// Reads `BigPictureCollections.FavoritesFirst` from settings JSON, defaulting to true.
fn favourites_first_of(settings: &serde_json::Value) -> bool {
    settings.get("BigPictureCollections").and_then(|c| c.get("FavoritesFirst")).and_then(|v| v.as_bool()).unwrap_or(true)
}

/// Base URL for the curated Eclipse console slice artwork pack.
const CONSOLE_ART_PACK_BASE: &str = "https://raw.githubusercontent.com/RedQuE3n/emusen-themes/main/packs/eclipse-console-art";

/// Extracts safe relative filenames from a console art pack manifest JSON.
pub fn parse_console_art_pack_files(manifest: &serde_json::Value) -> Vec<String> {
    let Some(consoles) = manifest.get("consoles").and_then(serde_json::Value::as_object) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for (id, entry) in consoles {
        let name = entry.get("file").and_then(serde_json::Value::as_str).map(str::to_owned).unwrap_or_else(|| format!("{id}.png"));
        if !name.is_empty() && !name.contains('/') && !name.contains('\\') && name != "." && name != ".." {
            files.push(name);
        }
    }
    files
}

/// Returns the installed console art pack version if manifest.json and every listed image exist on disk.
pub fn local_pack_version(target_dir: &std::path::Path) -> Option<u64> {
    let bytes = std::fs::read(target_dir.join("manifest.json")).ok()?;
    let manifest = serde_json::from_slice::<serde_json::Value>(&bytes).ok()?;
    let files = parse_console_art_pack_files(&manifest);
    if files.is_empty() || !files.iter().all(|f| target_dir.join(f).is_file()) {
        return None;
    }
    manifest.get("version").and_then(|v| v.as_u64()).or(Some(1))
}

fn download_pack_bytes(platform: &Arc<emusen_platform_client::Platform>, url: &str, timeout_ms: u64) -> Option<Vec<u8>> {
    use emusen_platform_client::net::{Download, State};
    let download = Download::start(platform, &serde_json::json!({ "url": url, "timeout_ms": timeout_ms })).ok()?;
    let mut state = download.wait(1000);
    while state == State::Running {
        state = download.wait(1000);
    }
    if state != State::Done {
        return None;
    }
    download.body().ok().flatten().filter(|b| !b.is_empty())
}

fn write_file_atomic(dest: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let part = std::path::PathBuf::from(format!("{}.part", dest.display()));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, dest)
}

/// Downloads or upgrades curated console slice artwork into `target_dir`, returning true if any image was written.
fn fetch_console_art_pack(platform: &Arc<emusen_platform_client::Platform>, target_dir: &std::path::Path) -> bool {
    let manifest_url = format!("{CONSOLE_ART_PACK_BASE}/manifest.json");
    let Some(manifest_bytes) = download_pack_bytes(platform, &manifest_url, 15_000) else {
        return false;
    };
    let Ok(manifest) = serde_json::from_slice::<serde_json::Value>(&manifest_bytes) else {
        return false;
    };
    let files = parse_console_art_pack_files(&manifest);
    if files.is_empty() || std::fs::create_dir_all(target_dir).is_err() {
        return false;
    }
    let remote_version = manifest.get("version").and_then(|v| v.as_u64()).unwrap_or(1);
    let skip_existing = local_pack_version(target_dir).is_some_and(|v| v >= remote_version);
    let mut downloaded_any = false;
    let mut all_present = true;
    for file in &files {
        let dest = target_dir.join(file);
        if skip_existing && dest.is_file() {
            continue;
        }
        let url = format!("{CONSOLE_ART_PACK_BASE}/{file}");
        if let Some(bytes) = download_pack_bytes(platform, &url, 20_000) {
            if write_file_atomic(&dest, &bytes).is_ok() {
                downloaded_any = true;
            } else {
                all_present = false;
            }
        } else {
            all_present = false;
        }
    }
    if all_present {
        let _ = write_file_atomic(&target_dir.join("manifest.json"), &manifest_bytes);
    }
    downloaded_any
}

/// A refresh's ES-DE texts as QStrings, made on the thread that read them.
fn texts_of(refreshed: &Refreshed) -> Option<EsdeTexts> {
    refreshed.as_ref().ok().map(|read| EsdeTexts::of(&read.esde_settings, &read.esde))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_of_returns_catalog_cover_url_or_empty() {
        let dir = std::env::temp_dir().join(format!("emusen-lib-cover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cover = dir.join("Aurora.png");
        let qml = dir.join("LibCoverScene.qml");
        std::fs::write(&qml, "import QtQuick\nimport EmuSen.Models\nWindow {\n    LibraryModel { id: lib; objectName: \"lib\" }\n}\n").unwrap();
        let mut harness = emusen_qt_test::Harness::new();
        let mut scene = harness.load(&format!("file://{}", qml.display()), 320, 240);
        let ptr = scene.object("lib");
        assert!(!ptr.is_null());
        let mut lib = unsafe { Pin::new_unchecked(&mut *(ptr as *mut qobject::LibraryModel)) };
        assert_eq!(lib.cover_of(&QString::from("/roms/snes/Aurora.sfc")).to_string(), "");
        lib.as_mut().rust_mut().view.catalog.covers.push(("/roms/snes/Aurora.sfc".to_owned(), cover.to_string_lossy().into_owned()));
        let url = lib.cover_of(&QString::from("/roms/snes/Aurora.sfc")).to_string();
        assert!(url.starts_with("file://") && url.ends_with("/Aurora.png"), "got {url}");
        assert_eq!(lib.cover_of(&QString::from("/roms/snes/Other.sfc")).to_string(), "");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
