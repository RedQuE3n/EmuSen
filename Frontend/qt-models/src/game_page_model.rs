//! `GamePageModel`, a game's page as a QAbstractListModel (EmuSen_Qt.md §7.8): game_page.rs's content (the section's
//! rows or tiles) with the roles the kit's page frame reads, the hero, the facts and the Overview as properties, and the
//! actions as plain data for `PageActionModel`, the frame's action list. A read runs off the GUI thread and comes back
//! through qt_thread().queue; a change is saved through the source at once and the game read again.

use crate::clients::ClientSource;
use crate::game_page::GamePage;
use crate::help_model::shown_screen;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};
use emusen_platform_client::library::GameFile;
use std::sync::Arc;

mod interact;
mod items;
mod jobs;

pub use items::{ActionItem, Item, PageActionModelRust};
use items::list;
use jobs::Pending;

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
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        /// The platform library and the cores folder, as LibraryModel opens the clients with.
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary")]
        #[qproperty(QString, cores)]
        /// The game's file as LibraryModel.gameFile gives it; the page is read each time it changes.
        #[qproperty(QString, game)]
        /// The part of the page a new game opens at (`cheats`, Screens.pageAt); empty for its Overview.
        #[qproperty(QString, opens_at, cxx_name = "opensAt")]
        #[qproperty(bool, ready, READ, NOTIFY)]
        #[qproperty(QString, title, READ, NOTIFY)]
        #[qproperty(QString, facts, READ, NOTIFY)]
        /// Pictures and the clip as URLs; empty for none.
        #[qproperty(QString, cover, READ, NOTIFY)]
        #[qproperty(QString, hero, READ, NOTIFY)]
        #[qproperty(QString, clip, READ, NOTIFY)]
        #[qproperty(f64, clip_volume, cxx_name = "clipVolume", READ, NOTIFY)]
        #[qproperty(f64, cover_aspect, cxx_name = "coverAspect", READ, NOTIFY)]
        #[qproperty(QString, cover_name, cxx_name = "coverName", READ, NOTIFY)]
        #[qproperty(QStringList, sections, READ, CONSTANT)]
        /// The section shown, which the strip's shoulders and clicks choose.
        #[qproperty(i32, section)]
        /// What the section shows: 0 the Overview's words and picture, 1 tiles, 2 rows.
        #[qproperty(i32, shows, READ, NOTIFY)]
        #[qproperty(QString, words, READ, NOTIFY)]
        #[qproperty(QString, picture, READ, NOTIFY)]
        /// The actions as plain data, PageActionModel's `actions`.
        #[qproperty(QString, actions, READ, NOTIFY)]
        /// The help bar's screen (HelpModel's numbers) for what `focus` names.
        #[qproperty(i32, help, READ, NOTIFY)]
        #[qproperty(QString, problem, READ, NOTIFY)]
        /// A question asked before a change that cannot be undone, in the kit's Question's parts.
        #[qproperty(bool, asking, READ, NOTIFY)]
        #[qproperty(QString, question_title, cxx_name = "questionTitle", READ, NOTIFY)]
        #[qproperty(QStringList, question_sentences, cxx_name = "questionSentences", READ, NOTIFY)]
        #[qproperty(QStringList, question_choices, cxx_name = "questionChoices", READ, NOTIFY)]
        #[qproperty(i32, question_back, cxx_name = "questionBack", READ, NOTIFY)]
        /// Preview picture URL for Eclipse's circular delete-state dialog (board #14).
        #[qproperty(QString, question_picture, cxx_name = "questionPicture", READ, NOTIFY)]
        /// Whether Eclipse dialog wording is active on questions asked by this page.
        #[qproperty(bool, eclipse)]
        /// The scraper's test seam, the `test` member of its settings as JSON (a loopback server and its root); empty for
        /// ScreenScraper itself.
        #[qproperty(QString, scraper_test, cxx_name = "scraperTest")]
        /// This page's scrape as the service's progress words it: idle, running, done, stopped or cancelled.
        #[qproperty(QString, scrape_state, cxx_name = "scrapeState", READ, NOTIFY)]
        /// The media viewer: whether it is open, what it shows (0 a picture, 1 a clip, 2 the manual's page), its file as
        /// a URL, its caption, the manual's page, zoom steps and pan steps, and its help bar's screen.
        #[qproperty(bool, viewing, READ, NOTIFY)]
        #[qproperty(i32, view_kind, cxx_name = "viewKind", READ, NOTIFY)]
        #[qproperty(QString, view_source, cxx_name = "viewSource", READ, NOTIFY)]
        /// The game's PDF manual as a URL, the last viewer's once it closes; empty for none.
        #[qproperty(QString, view_manual, cxx_name = "viewManual", READ, NOTIFY)]
        #[qproperty(QString, view_caption, cxx_name = "viewCaption", READ, NOTIFY)]
        #[qproperty(i32, view_page, cxx_name = "viewPage", READ, NOTIFY)]
        #[qproperty(i32, view_zoom, cxx_name = "viewZoom", READ, NOTIFY)]
        #[qproperty(i32, view_pan_x, cxx_name = "viewPanX", READ, NOTIFY)]
        #[qproperty(i32, view_pan_y, cxx_name = "viewPanY", READ, NOTIFY)]
        #[qproperty(i32, view_help, cxx_name = "viewHelp", READ, NOTIFY)]
        /// Words typed for a detail of Edit Details: whether they are asked, the question's title, and the words it starts from.
        #[qproperty(bool, typing, READ, NOTIFY)]
        #[qproperty(QString, typing_title, cxx_name = "typingTitle", READ, NOTIFY)]
        #[qproperty(QString, typing_start, cxx_name = "typingStart", READ, NOTIFY)]
        /// Whether Details' Cover art is shown, its cards the model's tiles.
        #[qproperty(bool, cover_art, cxx_name = "coverArt", READ, NOTIFY)]
        /// Cover art's title and the way back above it.
        #[qproperty(QString, cover_title, cxx_name = "coverTitle", READ, CONSTANT)]
        #[qproperty(QString, cover_trail, cxx_name = "coverTrail", READ, NOTIFY)]
        /// The tabs a theme's game screen draws, as flags (`ThemeScreen.pageSections`, `Tab::flag`); 0 where it names none.
        #[qproperty(i32, theme_sections, cxx_name = "themeSections")]
        /// The deeper pages a theme's game screen draws, as flags (`ThemeScreen.pageSubpages`, `Subpage::flag`).
        #[qproperty(i32, theme_subpages, cxx_name = "themeSubpages")]
        /// Whether the theme's screen draws the page as it stands; else the program's page is shown (EmuSen_Qt.md §3.2).
        #[qproperty(bool, theme_draws, cxx_name = "themeDraws", READ, NOTIFY)]
        type GamePageModel = super::GamePageModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_override]
        fn data(self: &GamePageModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &GamePageModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &GamePageModel, parent: &QModelIndex) -> i32;

        /// The game read again.
        #[qinvokable]
        fn refresh(self: Pin<&mut GamePageModel>);

        /// A on an action, by its index.
        #[qinvokable]
        fn act(self: Pin<&mut GamePageModel>, index: i32) -> bool;

        /// Left (-1) or Right (+1) on an action: whether it stepped its value (Resume's states); else the focus moves on.
        #[qinvokable]
        #[cxx_name = "stepAction"]
        fn step_action(self: Pin<&mut GamePageModel>, index: i32, by: i32) -> bool;

        /// A on a row or a tile of the content: whether it did anything.
        #[qinvokable]
        fn choose(self: Pin<&mut GamePageModel>, index: i32) -> bool;

        /// Left or Right on a row of the content: whether it did anything.
        #[qinvokable]
        fn step(self: Pin<&mut GamePageModel>, index: i32, by: i32) -> bool;

        /// One of Eclipse's tabs chosen, by its place among `tabs` (R-20261116-29): whether there was one.
        #[qinvokable]
        #[cxx_name = "chooseTab"]
        fn choose_tab(self: Pin<&mut GamePageModel>, index: i32) -> bool;

        /// A help bar's declared action: the page answers Y, the heart, itself, and passes every other on.
        #[qinvokable]
        fn declared(self: Pin<&mut GamePageModel>, key: &QString) -> bool;

        /// Where an item stands among its list: "2 of 8".
        #[qinvokable]
        fn place(self: &GamePageModel, index: i32, count: i32) -> QString;

        /// A declared action the screens answer (Start).
        #[qsignal]
        fn passed(self: Pin<&mut GamePageModel>, key: QString);

        /// The question answered, by the answer's index: the second makes the change asked about.
        #[qinvokable]
        fn answer(self: Pin<&mut GamePageModel>, index: i32) -> bool;

        /// A detail of the game was edited: the library reads its names again.
        #[qsignal]
        fn edited(self: Pin<&mut GamePageModel>);

        /// The game was hidden from the library: the page closes.
        #[qsignal]
        fn hidden(self: Pin<&mut GamePageModel>);

        /// The media viewer or the keyboard closed: the page takes the focus back from it.
        #[qsignal]
        fn returned(self: Pin<&mut GamePageModel>);

        /// B with nothing of the page's own to go back from: the page is left.
        #[qsignal]
        fn left(self: Pin<&mut GamePageModel>);

        /// The question was answered: the page takes the focus back from it.
        #[qsignal]
        fn answered(self: Pin<&mut GamePageModel>);

        /// The focus moved: an action's index, else -1 and the content's index; the help bar follows it.
        #[qinvokable]
        fn focus(self: Pin<&mut GamePageModel>, action: i32, content: i32);

        /// The focus told moved, though the help may not have.
        #[qsignal]
        #[cxx_name = "focusMoved"]
        fn focus_moved(self: Pin<&mut GamePageModel>);

        /// B on the page: Edit Details goes back to Details (true); else the page is the screens' to leave.
        #[qinvokable]
        fn back(self: Pin<&mut GamePageModel>) -> bool;

        /// A key on the media viewer: whether it was the viewer's.
        #[qinvokable]
        #[cxx_name = "viewKey"]
        fn view_key(self: Pin<&mut GamePageModel>, key: i32, modifiers: i32) -> bool;

        /// The manual's page count, as Qt PDF read it.
        #[qinvokable]
        #[cxx_name = "viewPages"]
        fn view_pages(self: Pin<&mut GamePageModel>, pages: i32);

        /// The media viewer closed.
        #[qinvokable]
        #[cxx_name = "viewClose"]
        fn view_close(self: Pin<&mut GamePageModel>);

        /// The words typed for the detail asked, or none for a question let go; the detail is saved at once.
        #[qinvokable]
        fn typed(self: Pin<&mut GamePageModel>, kept: bool, words: &QString);

        /// The game is to start, from a state's file where one is named.
        #[qsignal]
        fn played(self: Pin<&mut GamePageModel>, path: QString, state: QString);

        /// The folder holding the game's file, for the program's one folder action (`Folders.open`).
        #[qsignal]
        #[cxx_name = "openFolder"]
        fn open_folder(self: Pin<&mut GamePageModel>, path: QString);
    }

    unsafe extern "RustQt" {
        #[inherit]
        #[cxx_name = "beginResetModel"]
        fn begin_reset_model(self: Pin<&mut GamePageModel>);

        #[inherit]
        #[cxx_name = "endResetModel"]
        fn end_reset_model(self: Pin<&mut GamePageModel>);

        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(self: Pin<&mut GamePageModel>, top_left: &QModelIndex, bottom_right: &QModelIndex, roles: &QVector_i32);

        #[inherit]
        fn index(self: &GamePageModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        /// GamePageModel's `actions`.
        #[qproperty(QString, actions)]
        type PageActionModel = super::PageActionModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_override]
        fn data(self: &PageActionModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &PageActionModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &PageActionModel, parent: &QModelIndex) -> i32;
    }

    unsafe extern "RustQt" {
        #[inherit]
        #[cxx_name = "beginResetModel"]
        fn begin_reset_model(self: Pin<&mut PageActionModel>);

        #[inherit]
        #[cxx_name = "endResetModel"]
        fn end_reset_model(self: Pin<&mut PageActionModel>);

        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(self: Pin<&mut PageActionModel>, top_left: &QModelIndex, bottom_right: &QModelIndex, roles: &QVector_i32);

        #[inherit]
        fn index(self: &PageActionModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qvector.h");
        type QVector_i32 = cxx_qt_lib::QVector<i32>;
    }

    impl cxx_qt::Threading for GamePageModel {}
    impl cxx_qt::Initialize for GamePageModel {}
    impl cxx_qt::Initialize for PageActionModel {}
}

pub struct GamePageModelRust {
    platform_library: QString,
    cores: QString,
    game: QString,
    opens_at: QString,
    ready: bool,
    title: QString,
    facts: QString,
    cover: QString,
    hero: QString,
    clip: QString,
    clip_volume: f64,
    cover_aspect: f64,
    cover_name: QString,
    sections: QStringList,
    section: i32,
    shows: i32,
    words: QString,
    picture: QString,
    actions: QString,
    help: i32,
    problem: QString,
    asking: bool,
    question_title: QString,
    question_sentences: QStringList,
    question_choices: QStringList,
    question_back: i32,
    question_picture: QString,
    eclipse: bool,
    /// What the question asks about.
    pending: Option<Pending>,
    page: GamePage,
    file: GameFile,
    items: Vec<Item>,
    /// The focus as last told: an action's index or none, and the content's index.
    focus: (Option<usize>, usize),
    /// How deep the page is in telling QML of a change; a focus told meanwhile is kept, and applied once it has finished.
    telling: u32,
    /// The clients, opened on the first read and kept.
    source: Option<Arc<ClientSource>>,
    asked: u64,
    scraper_test: QString,
    scrape_state: QString,
    viewing: bool,
    cover_art: bool,
    cover_title: QString,
    cover_trail: QString,
    view_kind: i32,
    view_source: QString,
    view_manual: QString,
    view_caption: QString,
    view_page: i32,
    view_zoom: i32,
    view_pan_x: i32,
    view_pan_y: i32,
    view_help: i32,
    /// The viewer while it is open.
    viewer: Option<emusen_esde::scene::Viewer>,
    typing: bool,
    typing_title: QString,
    typing_start: QString,
    /// The detail the typed words are for.
    typing_for: Option<&'static str>,
    /// The next read follows the page's own choice of its cover, so the new cover is no other game's and the content
    /// keeps its focus.
    cover_chosen: bool,
    /// Set to ask the package's job running to stop.
    job_stop: Option<Arc<std::sync::atomic::AtomicBool>>,
    scrape_search_seq: u64,
    theme_sections: i32,
    theme_subpages: i32,
    theme_draws: bool,
}

impl Default for GamePageModelRust {
    fn default() -> Self {
        let page = GamePage::default();
        GamePageModelRust {
            platform_library: QString::default(),
            cores: QString::default(),
            game: QString::default(),
            opens_at: QString::default(),
            ready: false,
            title: QString::default(),
            facts: QString::default(),
            cover: QString::default(),
            hero: QString::default(),
            clip: QString::default(),
            clip_volume: 1.0,
            cover_aspect: crate::library::COVER_SHAPE,
            cover_name: QString::default(),
            sections: list(page.sections().into_iter()),
            section: 0,
            shows: 0,
            words: QString::default(),
            picture: QString::default(),
            actions: QString::default(),
            help: shown_screen(crate::help::Screen::GamePage),
            problem: QString::default(),
            asking: false,
            question_title: QString::default(),
            question_sentences: QStringList::default(),
            question_choices: QStringList::default(),
            question_back: -1,
            question_picture: QString::default(),
            eclipse: false,
            pending: None,
            page,
            file: GameFile::default(),
            items: Vec::new(),
            focus: (Some(0), 0),
            telling: 0,
            source: None,
            asked: 0,
            scraper_test: QString::default(),
            scrape_state: QString::from("idle"),
            viewing: false,
            cover_art: false,
            cover_title: QString::from(crate::game_page::COVER_ART),
            cover_trail: QString::default(),
            view_kind: 0,
            view_source: QString::default(),
            view_manual: QString::default(),
            view_caption: QString::default(),
            view_page: 0,
            view_zoom: 0,
            view_pan_x: 0,
            view_pan_y: 0,
            view_help: shown_screen(crate::help::Screen::GamePageViewer),
            viewer: None,
            typing: false,
            typing_title: QString::default(),
            typing_start: QString::default(),
            typing_for: None,
            cover_chosen: false,
            job_stop: None,
            scrape_search_seq: 0,
            theme_sections: 0,
            theme_subpages: 0,
            theme_draws: true,
        }
    }
}

impl cxx_qt::Initialize for qobject::GamePageModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut()
            .on_game_changed(|mut model| {
                // A new game opens on its Overview, the focus on Play (EmuSen_Interface.md §4 screen 3).
                model.as_mut().rust_mut().page.section = 0;
                model.as_mut().rust_mut().page.editing = false;
                model.as_mut().rust_mut().page.cheating = false;
                model.as_mut().rust_mut().page.cropping = false;
                model.as_mut().rust_mut().page.packaging = false;
                model.as_mut().rust_mut().page.covering = false;
                model.as_mut().rust_mut().page.scraping_pick = false;
                model.as_mut().rust_mut().page.scrape_status = crate::game_page::ScrapeStatus::Searching;
                model.as_mut().rust_mut().page.scrape_query.clear();
                let seq = model.scrape_search_seq.wrapping_add(1);
                model.as_mut().rust_mut().scrape_search_seq = seq;
                model.as_mut().rust_mut().page.run = None;
                model.as_mut().rust_mut().page.job = None;
                model.as_mut().rust_mut().focus = (Some(0), 0);
                let at = model.opens_at.to_string();
                model.as_mut().rust_mut().page.open_at(&at);
                if model.page.cheating {
                    model.as_mut().rust_mut().focus = (None, 0);
                }
                model.as_mut().view_close();
                let section = model.page.section as i32;
                if model.section != section {
                    model.as_mut().telling(|mut model| {
                        model.as_mut().rust_mut().section = section;
                        model.section_changed();
                    });
                }
                model.refresh();
            })
            .release();
        self.as_mut().on_theme_sections_changed(|model| model.helped()).release();
        self.as_mut().on_theme_subpages_changed(|model| model.helped()).release();
        self.as_mut()
            .on_eclipse_changed(|mut model| {
                let eclipse = model.eclipse;
                if model.page.eclipse != eclipse {
                    model.as_mut().rust_mut().page.eclipse = eclipse;
                    model.shown(true);
                }
            })
            .release();
        self.on_section_changed(|mut model| {
            let section = model.section.max(0) as usize;
            if model.page.section != section {
                model.as_mut().rust_mut().page.choose_section(section);
                model.as_mut().rust_mut().focus = (Some(0), 0);
                model.shown(true);
            }
        })
        .release();
    }
}
