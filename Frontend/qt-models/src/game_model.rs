//! `GameModel`, a list of games as a QAbstractListModel (EmuSen_Qt.md §7.1): the grid's cells, Home's shelf and Choose a
//! console's fan, each set from LibraryModel's `gamesOf` as plain data, read off the GUI thread and taken back through
//! qt_thread().queue, so a list of thousands never stops the screens.

use crate::library::GameRow;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel = crate::library_model::qobject::QAbstractListModel;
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
    #[qenum(GameModel)]
    enum GameRole {
        Path,
        System,
        Title,
        Hue,
        Favourite,
        Cover,
        Facts,
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(QString, games)]
        #[qproperty(QString, leave_out, cxx_name = "leaveOut")]
        #[qproperty(i32, count, READ, NOTIFY)]
        #[qproperty(i32, revision, READ, NOTIFY)]
        /// The grid's section by its row's key and its name; empty for a list shown as given (Home's shelf, the fan).
        #[qproperty(QString, section)]
        #[qproperty(QString, section_name, cxx_name = "sectionName")]
        /// The search's words: the section's games whose title holds them (EmuSen_Interface.md §18.1).
        #[qproperty(QString, search)]
        /// The focused row, whose letter the List card's Jump to names.
        #[qproperty(i32, focused)]
        /// The consoles that start with nothing in them (LibraryModel.startable), which the List card's Start Console lists.
        #[qproperty(QString, startable)]
        /// The player's collections (LibraryModel.collections), which the List card's Filter page lists and narrows to.
        #[qproperty(QString, collections)]
        /// The count beside the section's name: "8 games", or "1 of 8 games" where narrowed.
        #[qproperty(QString, count_line, cxx_name = "countLine", READ, NOTIFY)]
        /// The List card's facts as plain data (list_card.rs).
        #[qproperty(QString, list_facts, cxx_name = "listFacts", READ, NOTIFY)]
        /// Whether the sort needs the scraper's facts (Year, Rating), which the library then reads (LibraryModel.byFacts).
        #[qproperty(bool, by_facts, cxx_name = "byFacts", READ, NOTIFY)]
        /// Whether favourites are sorted before non-favourites in the grid.
        #[qproperty(bool, favourites_first, cxx_name = "favouritesFirst")]
        /// How many times `collections` was read into its rows: once for each change of it, never for a focus or a read.
        #[qproperty(i32, collections_read, cxx_name = "collectionsRead", READ, NOTIFY)]
        type GameModel = super::GameModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_override]
        fn data(self: &GameModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &GameModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &GameModel, parent: &QModelIndex) -> i32;

        /// A game's title by its row; empty where there is none.
        #[qinvokable]
        #[cxx_name = "titleAt"]
        fn title_at(self: &GameModel, row: i32) -> QString;

        /// A game's path by its row; empty where there is none.
        #[qinvokable]
        #[cxx_name = "pathAt"]
        fn path_at(self: &GameModel, row: i32) -> QString;

        /// A game's cover as a URL by its row; empty where it has none.
        #[qinvokable]
        #[cxx_name = "coverAt"]
        fn cover_at(self: &GameModel, row: i32) -> QString;

        /// A game's hero art as a URL by its row, else its cover's; empty where it has neither (EmuSen_Qt.md §7.1, step 6).
        #[qinvokable]
        #[cxx_name = "heroAt"]
        fn hero_at(self: &GameModel, row: i32) -> QString;

        /// A game's console's name by its row; empty where there is none.
        #[qinvokable]
        #[cxx_name = "consoleAt"]
        fn console_at(self: &GameModel, row: i32) -> QString;

        /// The row of the game at `path`; -1 where it is not in the list.
        #[qinvokable]
        #[cxx_name = "rowOf"]
        fn row_of(self: &GameModel, path: &QString) -> i32;

        /// A game's facts by its row: its console and when it was last played.
        #[qinvokable]
        #[cxx_name = "factsAt"]
        fn facts_at(self: &GameModel, row: i32) -> QString;

        /// A game's console's hue by its row; -1 where there is none.
        #[qinvokable]
        #[cxx_name = "hueAt"]
        fn hue_at(self: &GameModel, row: i32) -> f64;
        /// A List card's action carried out on the listing (list_card.rs): a sort or a letter stepped, a random game, a
        /// filter chosen. Gives the row to focus: the focused row where the action moves none.
        #[qinvokable]
        #[cxx_name = "listAct"]
        fn list_act(self: Pin<&mut GameModel>, action: &QString) -> i32;
        /// Records the next focus target before toggling favourite status on `path`.
        #[qinvokable]
        #[cxx_name = "noteFavouriteToggle"]
        fn note_favourite_toggle(self: Pin<&mut GameModel>, path: &QString);
        /// Resets focus to row 0 on fresh Grid entry even when the section key did not change.
        #[qinvokable]
        #[cxx_name = "resetFocus"]
        fn reset_focus(self: Pin<&mut GameModel>);
        /// B on the grid: the search cleared, else the section's favourites; with neither, `passedBack`.
        #[qinvokable]
        fn back(self: Pin<&mut GameModel>);
        /// B found nothing of the listing's to clear: the grid goes back a screen.
        #[qsignal]
        #[cxx_name = "passedBack"]
        fn passed_back(self: Pin<&mut GameModel>);
    }

    unsafe extern "RustQt" {
        #[inherit]
        #[cxx_name = "beginResetModel"]
        fn begin_reset_model(self: Pin<&mut GameModel>);

        #[inherit]
        #[cxx_name = "endResetModel"]
        fn end_reset_model(self: Pin<&mut GameModel>);
    }

    impl cxx_qt::Initialize for GameModel {}
    impl cxx_qt::Threading for GameModel {}
}

use qobject::GameRole;

/// A cover's file as the URL an Image reads; empty for none, and existing URL schemes pass through unchanged.
pub fn cover_url(file: &str) -> String {
    if file.is_empty() {
        String::new()
    } else if file.starts_with("file:") || file.starts_with("qrc:") || file.starts_with("image:") {
        file.to_owned()
    } else {
        cxx_qt_lib::QUrl::from_local_file(&QString::from(file)).to_string()
    }
}

/// Target focus resolved once the next async read replaces `rows`.
enum FocusAfterRead {
    Row(i32),
    Path { path: String, fallback_row: usize },
}

/// The model's state: the games as given and as read.
pub struct GameModelRust {
    games: QString,
    /// A game's path the list leaves out: the suspended game, which Continue holds, on Home's shelf.
    leave_out: QString,
    count: i32,
    /// Counts the reads, announced after each, so a binding on a row's words sees the new rows.
    revision: i32,
    rows: Vec<GameRow>,
    /// Counts the reads asked for, so only the newest read's rows are taken.
    asked: u64,
    section: QString,
    section_name: QString,
    search: QString,
    focused: i32,
    startable: QString,
    collections: QString,
    count_line: QString,
    list_facts: QString,
    by_facts: bool,
    favourites_first: bool,
    /// The sort, global as Mistress's is, and the sections narrowed to their favourites, each keeping its own.
    sort: usize,
    favourites_in: std::collections::HashSet<String>,
    /// The sections narrowed to the games never played (R-20261115-10).
    not_played_in: std::collections::HashSet<String>,
    /// Extra quick filters keyed by section (packaged, patched, multidisc, missing).
    quick_filter_in: std::collections::HashMap<String, String>,
    /// The sections narrowed to a collection, by the collection's key.
    collection_in: std::collections::HashMap<String, String>,
    /// The sections narrowed to a genre, by genre filter string.
    genre_in: std::collections::HashMap<String, String>,
    /// The collections as `collections` last gave them, each with its members as a set, made once per change of it.
    listed: Vec<(crate::list_card::Listed, std::sync::Arc<std::collections::BTreeSet<String>>)>,
    collections_read: i32,
    /// What the last read found: the section's count and each letter's first row in the shown list.
    read: Read,
    pending_focus: Option<FocusAfterRead>,
    last_focused_path: Option<String>,
}

impl Default for GameModelRust {
    fn default() -> Self {
        GameModelRust {
            games: QString::default(),
            leave_out: QString::default(),
            count: 0,
            revision: 0,
            rows: Vec::new(),
            asked: 0,
            section: QString::default(),
            section_name: QString::default(),
            search: QString::default(),
            focused: 0,
            startable: QString::default(),
            collections: QString::default(),
            count_line: QString::default(),
            list_facts: QString::default(),
            by_facts: false,
            favourites_first: true,
            sort: 0,
            favourites_in: std::collections::HashSet::new(),
            not_played_in: std::collections::HashSet::new(),
            quick_filter_in: std::collections::HashMap::new(),
            collection_in: std::collections::HashMap::new(),
            genre_in: std::collections::HashMap::new(),
            listed: Vec::new(),
            collections_read: 0,
            read: Read::default(),
            pending_focus: None,
            last_focused_path: None,
        }
    }
}

/// What a read finds beside the rows, off the GUI thread.
#[derive(Clone, Debug, Default)]
pub struct Read {
    pub all: usize,
    pub letters: Vec<(String, usize)>,
    /// The Filter page's choices, each counted over the section's games (`listing::choices`).
    pub choices: Vec<crate::listing::Choice>,
    /// Distinct genres over the section's games (`listing::genres`).
    pub genres: Vec<crate::listing::Choice>,
}

impl cxx_qt::Initialize for qobject::GameModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().on_games_changed(|model| model.read()).release();
        self.as_mut().on_leave_out_changed(|model| model.read()).release();
        self.as_mut()
            .on_section_changed(|mut model| {
                {
                    let mut m = model.as_mut().rust_mut();
                    m.pending_focus = Some(FocusAfterRead::Row(0));
                    m.last_focused_path = None;
                }
                model.read();
            })
            .release();
        self.as_mut().on_section_name_changed(|model| model.said()).release();
        self.as_mut()
            .on_search_changed(|mut model| {
                model.as_mut().rust_mut().pending_focus = Some(FocusAfterRead::Row(0));
                model.read();
            })
            .release();
        self.as_mut().on_favourites_first_changed(|model| model.read()).release();
        self.as_mut().on_startable_changed(|model| model.said()).release();
        self.as_mut().on_collections_changed(|model| model.collections_given()).release();
        self.on_focused_changed(|mut model| {
            if let Some(path) = model.at(model.focused).map(|g| g.path.clone()) {
                model.as_mut().rust_mut().last_focused_path = Some(path);
            }
            model.said();
        })
        .release();
    }
}

impl qobject::GameModel {
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = self.rows.get(index.row() as usize) else {
            return QVariant::default();
        };
        let text = |s: &str| QVariant::from(&QString::from(s));
        match (GameRole { repr: role }) {
            GameRole::Path => text(&row.path),
            GameRole::System => text(&row.system),
            GameRole::Title => text(&row.title),
            GameRole::Hue => QVariant::from(&row.hue),
            GameRole::Favourite => QVariant::from(&row.favourite),
            GameRole::Cover => text(&cover_url(&row.cover)),
            GameRole::Facts => text(&row.facts),
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        let names = [
            (GameRole::Path, "path"),
            (GameRole::System, "system"),
            (GameRole::Title, "title"),
            (GameRole::Hue, "hue"),
            (GameRole::Favourite, "favourite"),
            (GameRole::Cover, "cover"),
            (GameRole::Facts, "facts"),
        ];
        for (role, name) in names {
            roles.insert(role.repr, QByteArray::from(name));
        }
        roles
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    /// The rows as shown, for a host that curates them (an EmuSen theme's `Browse`, EmuSen_Qt.md §3.2).
    pub fn rows(&self) -> &[GameRow] {
        &self.rows
    }

    fn at(&self, row: i32) -> Option<&GameRow> {
        usize::try_from(row).ok().and_then(|i| self.rows.get(i))
    }

    pub fn title_at(&self, row: i32) -> QString {
        self.at(row).map_or_else(QString::default, |g| QString::from(g.title.as_str()))
    }

    pub fn path_at(&self, row: i32) -> QString {
        self.at(row).map_or_else(QString::default, |g| QString::from(g.path.as_str()))
    }

    pub fn cover_at(&self, row: i32) -> QString {
        self.at(row).map_or_else(QString::default, |g| QString::from(cover_url(&g.cover).as_str()))
    }

    pub fn hero_at(&self, row: i32) -> QString {
        let art = |g: &GameRow| cover_url(if g.hero.is_empty() { &g.cover } else { &g.hero });
        self.at(row).map_or_else(QString::default, |g| QString::from(art(g).as_str()))
    }

    pub fn console_at(&self, row: i32) -> QString {
        self.at(row).map_or_else(QString::default, |g| QString::from(g.console.as_str()))
    }

    pub fn row_of(&self, path: &QString) -> i32 {
        let path = path.to_string();
        self.rows.iter().position(|g| g.path == path).map_or(-1, |i| i as i32)
    }

    pub fn facts_at(&self, row: i32) -> QString {
        self.at(row).map_or_else(QString::default, |g| QString::from(g.facts.as_str()))
    }

    pub fn hue_at(&self, row: i32) -> f64 {
        self.at(row).map_or(-1.0, |g| g.hue)
    }

    /// The collections text read once into the collections and their members' sets, then the games read with them.
    fn collections_given(mut self: Pin<&mut Self>) {
        let listed = crate::list_card::collections_of(&self.collections.to_string()).into_iter().map(|c| {
            let members = std::sync::Arc::new(c.members.iter().cloned().collect());
            (c, members)
        });
        self.as_mut().rust_mut().listed = listed.collect();
        self.as_mut().rust_mut().collections_read += 1;
        self.as_mut().collections_read_changed();
        self.read();
    }

    /// The games text read into rows off the GUI thread; the newest read's rows are taken, the model reset once.
    fn read(mut self: Pin<&mut Self>) {
        let (text, leave_out) = (self.games.to_string(), self.leave_out.to_string());
        let (section, listing) = (self.section.to_string(), self.listing());
        let collections: Vec<crate::list_card::Listed> = self.listed.iter().map(|(c, _)| c.clone()).collect();
        let asked = self.asked.wrapping_add(1);
        self.as_mut().rust_mut().asked = asked;
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-ui-io", "game-model-worker", emusen_platform_client::diag::ThreadRole::UiWorker, move || {
            let rows = crate::games::without(crate::games::from_json(&text), &leave_out);
            let (rows, read) = if section.is_empty() {
                let all = rows.len();
                (rows, Read { all, letters: Vec::new(), choices: Vec::new(), genres: Vec::new() })
            } else {
                let shown = crate::listing::shown(&rows, &section, &listing);
                let letters = crate::listing::letter_rows_for(&shown, &section, &listing);
                let choices = crate::listing::choices(&rows, &section, &collections);
                let genres = crate::listing::genres(&rows);
                (shown, Read { all: rows.len(), letters, choices, genres })
            };
            let _ = qt.queue(move |model| model.take(asked, rows, read));
        });
    }

    /// The listing the section is read with now.
    fn listing(&self) -> crate::listing::Listing {
        let section = self.section.to_string();
        let collection = self.collection().map(|(_, members)| members.clone());
        let genre = self.genre_in.get(&section).cloned().unwrap_or_default();
        let quick = self.quick_filter_in.get(&section).map(String::as_str).unwrap_or("");
        crate::listing::Listing {
            sort: self.sort,
            favourites_first: self.favourites_first,
            favourites_only: self.favourites_in.contains(&section),
            not_played: self.not_played_in.contains(&section),
            packaged_only: quick == crate::listing::PACKAGED,
            patched_only: quick == crate::listing::PATCHED,
            multidisc_only: quick == crate::listing::MULTIDISC,
            missing_media_only: quick == crate::listing::MISSING_MEDIA,
            search: self.search.to_string(),
            genre,
            collection,
        }
    }

    /// The collection the section is narrowed to, while it still is one of the player's.
    fn collection(&self) -> Option<&(crate::list_card::Listed, std::sync::Arc<std::collections::BTreeSet<String>>)> {
        let key = self.collection_in.get(&self.section.to_string())?;
        self.listed.iter().find(|(c, _)| &c.key == key)
    }

    pub fn list_act(mut self: Pin<&mut Self>, action: &QString) -> i32 {
        use crate::list_card::{action_of, EVERY_GAME, FAVOURITES_ONLY, JUMP, NOT_PLAYED, RANDOM, SORT};
        let action = action.to_string();
        let section = self.section.to_string();
        match action_of(&action) {
            (SORT, by) => {
                let sort = crate::listing::step_sort(self.sort, by);
                self.as_mut().rust_mut().sort = sort;
                let by_facts = crate::listing::by_facts(sort);
                if self.by_facts != by_facts {
                    self.as_mut().rust_mut().by_facts = by_facts;
                    self.as_mut().by_facts_changed();
                }
                self.as_mut().rust_mut().pending_focus = Some(FocusAfterRead::Row(0));
                self.read();
                0
            }
            (JUMP, by) => {
                let here = self.at(self.focused).map(|g| crate::listing::letter(&g.title)).unwrap_or_default();
                crate::listing::jump_letter(&self.read.letters, &here, by).map_or(self.focused, |row| row as i32)
            }
            (RANDOM, _) if !self.rows.is_empty() => {
                let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize);
                (nanos % self.rows.len()) as i32
            }
            (FAVOURITES_ONLY, _) => {
                self.as_mut().rust_mut().collection_in.remove(&section);
                self.as_mut().rust_mut().not_played_in.remove(&section);
                self.as_mut().rust_mut().quick_filter_in.remove(&section);
                self.as_mut().rust_mut().favourites_in.insert(section);
                self.as_mut().rust_mut().pending_focus = Some(FocusAfterRead::Row(0));
                self.read();
                0
            }
            (NOT_PLAYED, _) => {
                self.as_mut().rust_mut().collection_in.remove(&section);
                self.as_mut().rust_mut().favourites_in.remove(&section);
                self.as_mut().rust_mut().quick_filter_in.remove(&section);
                self.as_mut().rust_mut().not_played_in.insert(section);
                self.as_mut().rust_mut().pending_focus = Some(FocusAfterRead::Row(0));
                self.read();
                0
            }
            (key @ (crate::listing::PACKAGED | crate::listing::PATCHED | crate::listing::MULTIDISC | crate::listing::MISSING_MEDIA), _) => {
                self.as_mut().rust_mut().collection_in.remove(&section);
                self.as_mut().rust_mut().favourites_in.remove(&section);
                self.as_mut().rust_mut().not_played_in.remove(&section);
                self.as_mut().rust_mut().quick_filter_in.insert(section, key.to_owned());
                self.as_mut().rust_mut().pending_focus = Some(FocusAfterRead::Row(0));
                self.read();
                0
            }
            (EVERY_GAME, _) => {
                self.as_mut().rust_mut().collection_in.remove(&section);
                self.as_mut().rust_mut().not_played_in.remove(&section);
                self.as_mut().rust_mut().favourites_in.remove(&section);
                self.as_mut().rust_mut().quick_filter_in.remove(&section);
                self.as_mut().rust_mut().pending_focus = Some(FocusAfterRead::Row(0));
                self.read();
                0
            }
            (key, _) if crate::list_card::is_collection(key) => {
                self.as_mut().rust_mut().favourites_in.remove(&section);
                self.as_mut().rust_mut().not_played_in.remove(&section);
                self.as_mut().rust_mut().quick_filter_in.remove(&section);
                self.as_mut().rust_mut().collection_in.insert(section, key.to_owned());
                self.as_mut().rust_mut().pending_focus = Some(FocusAfterRead::Row(0));
                self.read();
                0
            }
            _ => self.focused,
        }
    }

    pub fn note_favourite_toggle(mut self: Pin<&mut Self>, path: &QString) {
        let path = path.to_string();
        let Some(idx) = self.rows.iter().position(|g| g.path == path) else { return };
        let listing = self.listing();
        let sec = self.section.to_string();
        let next = if !self.rows[idx].favourite
            && listing.favourites_first
            && sec != crate::library::FAVOURITES
            && sec != crate::library::RECENT
            && !listing.favourites_only
        {
            if idx + 1 < self.rows.len() {
                FocusAfterRead::Path { path: self.rows[idx + 1].path.clone(), fallback_row: idx + 1 }
            } else if idx > 0 {
                FocusAfterRead::Path { path: self.rows[idx - 1].path.clone(), fallback_row: idx }
            } else {
                FocusAfterRead::Row(0)
            }
        } else {
            FocusAfterRead::Row(idx as i32)
        };
        self.as_mut().rust_mut().pending_focus = Some(next);
    }

    pub fn reset_focus(mut self: Pin<&mut Self>) {
        let next = if self.rows.is_empty() { -1 } else { 0 };
        let changed = {
            let mut m = self.as_mut().rust_mut();
            m.pending_focus = Some(FocusAfterRead::Row(0));
            m.last_focused_path = m.rows.first().map(|g| g.path.clone());
            let c = m.focused != next;
            m.focused = next;
            c
        };
        if changed {
            self.as_mut().focused_changed();
        } else {
            self.said();
        }
    }

    pub fn back(mut self: Pin<&mut Self>) {
        let section = self.section.to_string();
        if !self.search.is_empty() {
            self.as_mut().set_search(QString::default());
        } else if self.as_mut().rust_mut().favourites_in.remove(&section)
            | self.as_mut().rust_mut().not_played_in.remove(&section)
            | self.as_mut().rust_mut().quick_filter_in.remove(&section).is_some()
            | self.as_mut().rust_mut().collection_in.remove(&section).is_some()
            | self.as_mut().rust_mut().genre_in.remove(&section).is_some()
        {
            self.as_mut().rust_mut().pending_focus = Some(FocusAfterRead::Row(0));
            self.read();
        } else {
            self.passed_back();
        }
    }

    /// The count and the List card's facts said again from the last read and the focus.
    fn said(mut self: Pin<&mut Self>) {
        let listing = self.listing();
        let count = crate::listing::count_line(self.read.all, self.rows.len(), listing.narrowed());
        let letter = self.at(self.focused).or(self.rows.first()).map_or_else(|| "#".to_owned(), |g| crate::listing::letter(&g.title));
        let facts = serde_json::json!({
            "section": self.section_name.to_string(),
            "count": count,
            "sort": crate::listing::Sort::at(self.sort).words(),
            "filter": self.filter_words(),
            "filters": self.read.choices,
            "collections": self.listed.iter().map(|(c, _)| serde_json::json!({ "key": c.key, "name": c.name })).collect::<Vec<_>>(),
            "letter": letter,
            "letters": self.read.letters.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join(" "),
            "favouritesSection": self.section.to_string() == crate::library::FAVOURITES,
            "startable": serde_json::from_str::<serde_json::Value>(&self.startable.to_string()).unwrap_or(serde_json::Value::Null),
        })
        .to_string();
        let (count, facts) = (QString::from(count.as_str()), QString::from(facts.as_str()));
        if self.count_line != count {
            self.as_mut().rust_mut().count_line = count;
            self.as_mut().count_line_changed();
        }
        if self.list_facts != facts {
            self.as_mut().rust_mut().list_facts = facts;
            self.list_facts_changed();
        }
    }

    /// The Filter page's choice in force: a collection's key, quick filter, or every game.
    pub fn filter_key(&self) -> String {
        let section = self.section.to_string();
        match self.collection() {
            Some((c, _)) => c.key.clone(),
            None if self.favourites_in.contains(&section) => crate::list_card::FAVOURITES_ONLY.to_owned(),
            None if self.not_played_in.contains(&section) => crate::list_card::NOT_PLAYED.to_owned(),
            None => self.quick_filter_in.get(&section).cloned().unwrap_or_else(|| crate::list_card::EVERY_GAME.to_owned()),
        }
    }

    /// The filter in force as the List card's first page says it; none for every game.
    fn filter_words(&self) -> String {
        match self.filter_key().as_str() {
            crate::list_card::EVERY_GAME => String::new(),
            crate::list_card::FAVOURITES_ONLY => crate::words::FAVOURITES_FILTER.to_owned(),
            crate::list_card::NOT_PLAYED => crate::words::NOT_PLAYED.to_owned(),
            crate::listing::PACKAGED => crate::listing::PACKAGED_LABEL.to_owned(),
            crate::listing::PATCHED => crate::listing::PATCHED_LABEL.to_owned(),
            crate::listing::MULTIDISC => crate::listing::MULTIDISC_LABEL.to_owned(),
            crate::listing::MISSING_MEDIA => crate::listing::MISSING_MEDIA_LABEL.to_owned(),
            _ => self.collection().map(|(c, _)| c.name.clone()).unwrap_or_default(),
        }
    }

    /// The Filter page's choices as the last read counted them.
    pub fn choices(&self) -> &[crate::listing::Choice] {
        &self.read.choices
    }

    /// Distinct genres in the current section (`listing::genres`).
    pub fn genres(&self) -> &[crate::listing::Choice] {
        &self.read.genres
    }

    /// Active genre filter key for the current section; empty when unfiltered.
    pub fn genre_filter(&self) -> String {
        self.genre_in.get(&self.section.to_string()).cloned().unwrap_or_default()
    }

    /// Sets the active genre filter for the current section ("all" or empty clears it).
    pub fn set_genre(mut self: Pin<&mut Self>, genre: &str) -> bool {
        let trimmed = genre.trim();
        let next = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("all") { String::new() } else { trimmed.to_owned() };
        let section = self.section.to_string();
        if next.is_empty() {
            self.as_mut().rust_mut().genre_in.remove(&section);
        } else {
            self.as_mut().rust_mut().genre_in.insert(section, next);
        }
        self.as_mut().rust_mut().pending_focus = Some(FocusAfterRead::Row(0));
        self.read();
        true
    }

    /// Steps the active genre filter across `self.read.genres` by `by`, wrapping at ends.
    pub fn step_genre(self: Pin<&mut Self>, by: i32) -> bool {
        if self.read.genres.is_empty() {
            return false;
        }
        let cur = self.genre_filter();
        let at = self.read.genres.iter().position(|g| g.key.eq_ignore_ascii_case(&cur)).unwrap_or(0) as i32;
        let next_idx = (at + by).rem_euclid(self.read.genres.len() as i32) as usize;
        let next = self.read.genres[next_idx].key.clone();
        self.set_genre(&next)
    }

    /// The sort in force, in the List card's words.
    pub fn sort_words(&self) -> &'static str {
        crate::listing::Sort::at(self.sort).words()
    }

    /// Whether the active sort orders ascending.
    pub fn sort_ascending(&self) -> bool {
        crate::listing::Sort::at(self.sort).ascending()
    }

    /// The shown games' first letters in order, and the focused game's.
    pub fn letters(&self) -> (Vec<String>, String) {
        let letters = self.read.letters.iter().map(|(l, _)| l.clone()).collect();
        (letters, self.at(self.focused).map(|g| crate::listing::letter(&g.title)).unwrap_or_default())
    }

    /// What the list says with nothing in it (R-20261115-13).
    pub fn empty_words(&self) -> &'static str {
        crate::listing::empty_words(&self.section.to_string(), self.listing().narrowed())
    }

    fn take(mut self: Pin<&mut Self>, asked: u64, rows: Vec<GameRow>, read: Read) {
        if self.asked != asked {
            return;
        }
        let next_focused = if rows.is_empty() {
            let _ = self.as_mut().rust_mut().pending_focus.take();
            -1
        } else {
            match self.as_mut().rust_mut().pending_focus.take() {
                Some(FocusAfterRead::Row(r)) => r.clamp(0, rows.len() as i32 - 1),
                Some(FocusAfterRead::Path { path, fallback_row }) => {
                    rows.iter().position(|g| g.path == path).unwrap_or_else(|| fallback_row.min(rows.len() - 1)) as i32
                }
                None => {
                    if let Some(idx) = self.last_focused_path.as_deref().and_then(|p| rows.iter().position(|g| g.path == p)) {
                        idx as i32
                    } else if self.focused < 0 {
                        0
                    } else {
                        self.focused.clamp(0, rows.len() as i32 - 1)
                    }
                }
            }
        };
        self.as_mut().rust_mut().read = read;
        let count = rows.len() as i32;
        let count_changed = self.count != count;
        let focused_changed = self.focused != next_focused;
        let revision = self.revision.wrapping_add(1);
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().rows = rows;
        self.as_mut().end_reset_model();
        {
            let mut m = self.as_mut().rust_mut();
            m.count = count;
            m.focused = next_focused;
            m.revision = revision;
            if let Some(row) = usize::try_from(next_focused).ok().and_then(|i| m.rows.get(i)) {
                m.last_focused_path = Some(row.path.clone());
            }
        }
        if count_changed {
            self.as_mut().count_changed();
        }
        if focused_changed {
            self.as_mut().focused_changed();
        }
        self.as_mut().revision_changed();
        self.said();
    }
}
