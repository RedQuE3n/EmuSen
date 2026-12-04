//! `PauseModel`, the Pause Card's page as a QAbstractListModel (EmuSen_Qt.md §7.1 step 7, §7.3): pause.rs's card put
//! on Qt, its rows, words, pane and help bar; a row chosen or stepped, a declared action, B or a shoulder answered by
//! pause.rs's rule, and what the session must do said as a signal, so QML writes no words and no logic.

use crate::eclipse_list_model::json_to_variant;
use crate::help_model::shown_screen;
use crate::reel::RewindWindow;
use crate::row_roles;
use crate::pause::{self, Card, Facts, Outcome, Page};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant, QVector};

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
        include!("cxx-qt-lib/qvector.h");
        type QVector_i32 = cxx_qt_lib::QVector<i32>;
        include!("emusen-qt-models/src/settings_model.cxxqt.h");
        type SettingsModel = crate::settings_model::qobject::SettingsModel;
    }

    /// The card's pages.
    #[qenum(PauseModel)]
    enum PausePage {
        First,
        SaveSlots,
        LoadSlots,
        Leave,
        Reel,
        Ask,
        Options,
        Disc,
        Cards,
        Drawer,
        Controllers,
        Cheats,
        Display,
        Sound,
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        #[qproperty(PausePage, page, READ, NOTIFY)]
        /// The game's name, the first page's title.
        #[qproperty(QString, game)]
        /// The session's facts as plain data (`SessionModel.cardFacts`).
        #[qproperty(QString, facts)]
        /// The game's system as the library keys it, from the facts, for `shelf`.
        #[qproperty(QString, system, READ, NOTIFY)]
        /// The console's games in the library (`LibraryModel.gamesOf(system)`), for Change Disc.
        #[qproperty(QString, shelf)]
        /// Game Options ▸ Controllers' rows as Settings' description gives them (`SettingsModel.cardControllers`).
        #[qproperty(QString, controllers)]
        /// Game Options ▸ Display's or Sound's rows as Settings' description gives them (`SettingsModel.cardSettings`).
        #[qproperty(QString, settings)]
        #[qproperty(QString, title, READ, NOTIFY)]
        #[qproperty(QString, breadcrumb, READ, NOTIFY)]
        /// The row focused; a page opens on its own.
        #[qproperty(i32, current, READ, NOTIFY)]
        /// The context pane for the row focused, as plain data (pause.rs's `Pane`), read by `PaneModel`.
        #[qproperty(QString, pane, READ, NOTIFY)]
        /// The help bar the page shows, a `HelpModel` screen.
        #[qproperty(i32, help_screen, cxx_name = "helpScreen", READ, NOTIFY)]
        /// Whether Eclipse Pause Card wording, dividers and help bar are active.
        #[qproperty(bool, eclipse)]
        /// The running game's console display name for Eclipse's PAUSED breadcrumb.
        #[qproperty(QString, console)]
        /// Question sentence shown under the heading on Eclipse Pause Ask and Display pages.
        #[qproperty(QString, subtitle, READ, NOTIFY)]
        /// Bottom-right live preview pill text on Eclipse Pause Display.
        #[qproperty(QString, badge, READ, NOTIFY)]
        /// Footer row position ("4 of 8") for Eclipse Pause Card.
        #[qproperty(QString, position_line, cxx_name = "positionLine", READ, NOTIFY)]
        #[qproperty(i32, cheat_search_hits, cxx_name = "cheatSearchHits")]
        #[qproperty(i32, cheat_search_frozen, cxx_name = "cheatSearchFrozen")]
        #[qproperty(bool, cheat_search_active, cxx_name = "cheatSearchActive")]
        #[qproperty(QVariant, quick_strip, cxx_name = "quickStrip", READ, NOTIFY)]
        #[qproperty(QVariant, drawer_labels, cxx_name = "drawerLabels", READ, NOTIFY)]
        #[qproperty(QVariant, rewind_window, cxx_name = "rewindWindow", READ, NOTIFY)]
        #[qproperty(bool, rewind_window_open, cxx_name = "rewindWindowOpen", READ, NOTIFY)]
        #[qproperty(*mut SettingsModel, settings_model, cxx_name = "settingsModel")]
        #[qproperty(QString, shaders_tool_key, cxx_name = "shadersToolKey", READ, CONSTANT)]
        type PauseModel = super::PauseModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_override]
        fn data(self: &PauseModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &PauseModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &PauseModel, parent: &QModelIndex) -> i32;

        /// The card opened: its first page, on Resume.
        #[qinvokable]
        fn open(self: Pin<&mut PauseModel>);

        /// A row chosen, by its index on the page.
        #[qinvokable]
        fn choose(self: Pin<&mut PauseModel>, index: i32);

        /// A declared action, by its key (help.rs).
        #[qinvokable]
        fn act(self: Pin<&mut PauseModel>, key: &QString);

        /// The row focused moved to `index`.
        #[qinvokable]
        #[cxx_name = "focusRow"]
        fn focus_row(self: Pin<&mut PauseModel>, index: i32);

        /// Left (-1) or Right (+1) on a row; `held` for a held repeat.
        #[qinvokable]
        fn step(self: Pin<&mut PauseModel>, index: i32, by: i32, held: bool);

        /// A key the focused row did not take: the shoulders and triggers, as their Qt keys, stride the reel.
        #[qinvokable]
        fn key(self: Pin<&mut PauseModel>, key: i32);

        /// B on the page.
        #[qinvokable]
        fn back(self: Pin<&mut PauseModel>);

        #[qinvokable]
        #[cxx_name = "stepQuickStrip"]
        fn step_quick_strip(self: Pin<&mut PauseModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "quickSaveSlot"]
        fn quick_save_slot(self: Pin<&mut PauseModel>, slot: u32);

        #[qinvokable]
        #[cxx_name = "quickLoadSlot"]
        fn quick_load_slot(self: Pin<&mut PauseModel>, slot: u32);

        #[qinvokable]
        #[cxx_name = "openRewindWindow"]
        fn open_rewind_window(self: Pin<&mut PauseModel>);

        #[qinvokable]
        #[cxx_name = "closeRewindWindow"]
        fn close_rewind_window(self: Pin<&mut PauseModel>);

        #[qinvokable]
        #[cxx_name = "stepRewindWindow"]
        fn step_rewind_window(self: Pin<&mut PauseModel>, delta: i32, holding: bool);

        #[qinvokable]
        #[cxx_name = "strideRewindWindow"]
        fn stride_rewind_window(self: Pin<&mut PauseModel>, delta: i32, to_end: bool);

        #[qinvokable]
        #[cxx_name = "selectRewindIndex"]
        fn select_rewind_index(self: Pin<&mut PauseModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "setRewindHolding"]
        fn set_rewind_holding(self: Pin<&mut PauseModel>, holding: bool);

        #[qinvokable]
        #[cxx_name = "commitRewindWindow"]
        fn commit_rewind_window(self: Pin<&mut PauseModel>);

        #[qinvokable]
        #[cxx_name = "saveRewindToSlot"]
        fn save_rewind_to_slot(self: Pin<&mut PauseModel>);

        #[qinvokable]
        #[cxx_name = "openLoadSlots"]
        fn open_load_slots(self: Pin<&mut PauseModel>);

        #[qinvokable]
        #[cxx_name = "openShaders"]
        fn open_shaders(self: Pin<&mut PauseModel>);

        /// The card closes and the game is to resume once it is gone.
        #[qsignal]
        fn resumed(self: Pin<&mut PauseModel>);

        /// Back to the library, the game kept suspended.
        #[qsignal]
        fn library(self: Pin<&mut PauseModel>);

        /// The slot Save and Load act on, chosen.
        #[qsignal]
        #[cxx_name = "slotChosen"]
        fn slot_chosen(self: Pin<&mut PauseModel>, slot: u32);

        /// The game's speed, chosen, in percent of its own.
        #[qsignal]
        #[cxx_name = "speedChosen"]
        fn speed_chosen(self: Pin<&mut PauseModel>, percent: u32);

        /// The slot to save; the card closes.
        #[qsignal]
        #[cxx_name = "saveAsked"]
        fn save_asked(self: Pin<&mut PauseModel>, slot: u32);

        /// The slot to load; the card closes.
        #[qsignal]
        #[cxx_name = "loadAsked"]
        fn load_asked(self: Pin<&mut PauseModel>, slot: u32);

        /// The moment to return the game to, by its frame; the card closes.
        #[qsignal]
        #[cxx_name = "rewindAsked"]
        fn rewind_asked(self: Pin<&mut PauseModel>, frame: u64);

        /// Restart Game answered Yes: the game starts again; the card closes.
        #[qsignal]
        #[cxx_name = "restartAsked"]
        fn restart_asked(self: Pin<&mut PauseModel>);

        /// Quit Game answered Yes: the game closes and the library comes back.
        #[qsignal]
        #[cxx_name = "quitGameAsked"]
        fn quit_game_asked(self: Pin<&mut PauseModel>);

        /// X: the picture on show saved as a screenshot; the card stays.
        #[qsignal]
        #[cxx_name = "screenshotAsked"]
        fn screenshot_asked(self: Pin<&mut PauseModel>);

        /// Quit EmuSen answered Yes: the game closes, then the program.
        #[qsignal]
        #[cxx_name = "quitAsked"]
        fn quit_asked(self: Pin<&mut PauseModel>);

        /// The game's own disc of that index to put in; the card closes.
        #[qsignal]
        #[cxx_name = "discAsked"]
        fn disc_asked(self: Pin<&mut PauseModel>, index: u32);

        /// Another game's disc to put in, by its file; the card closes.
        #[qsignal]
        #[cxx_name = "insertAsked"]
        fn insert_asked(self: Pin<&mut PauseModel>, path: QString);

        /// The tray to open with no disc in; the card closes.
        #[qsignal]
        #[cxx_name = "ejectAsked"]
        fn eject_asked(self: Pin<&mut PauseModel>);

        /// Players 1 and 2 to swap; the card closes.
        #[qsignal]
        #[cxx_name = "swapAsked"]
        fn swap_asked(self: Pin<&mut PauseModel>);

        /// A console's setting to store: a card's mode or slot on Memory Cards; the card stays.
        #[qsignal]
        #[cxx_name = "settingAsked"]
        fn setting_asked(self: Pin<&mut PauseModel>, key: QString, value: QString);

        /// A row of Controllers' page stepped (`by` ±1) or chosen (`by` 0), for `SettingsModel.cardAct`.
        #[qsignal]
        #[cxx_name = "controllersAsked"]
        fn controllers_asked(self: Pin<&mut PauseModel>, index: i32, by: i32);

        /// The game's cheat at `index` of its list switched on or off, for `SessionModel.switchCheat`.
        #[qsignal]
        #[cxx_name = "cheatAsked"]
        fn cheat_asked(self: Pin<&mut PauseModel>, index: i32, on: bool);
        #[qsignal]
        #[cxx_name = "masterCheatsAsked"]
        fn master_cheats_asked(self: Pin<&mut PauseModel>, on: bool);
        /// Eclipse Pause Cheats commits all staged cheat switches and master state atomically.
        #[qsignal]
        #[cxx_name = "applyCheatsAsked"]
        fn apply_cheats_asked(self: Pin<&mut PauseModel>, enabled_json: QString, master: bool);
        /// The Pause Card's Cheats page asks to open the full Cheats tool.
        #[qsignal]
        #[cxx_name = "cheatsToolAsked"]
        fn cheats_tool_asked(self: Pin<&mut PauseModel>);

        /// Display's or Sound's page (`page`, "display" or "sound") turned to, for `SettingsModel.cardOpen` with the
        /// running console.
        #[qsignal]
        #[cxx_name = "settingsPageAsked"]
        fn settings_page_asked(self: Pin<&mut PauseModel>, page: QString, system: QString);

        /// A row of Display's or Sound's page stepped (`by` ±1) or chosen (`by` 0), for `SettingsModel.cardSettingsAct`.
        #[qsignal]
        #[cxx_name = "settingsAsked"]
        fn settings_asked(self: Pin<&mut PauseModel>, index: i32, by: i32);

        /// B on a page a door of Display's opened, for `SettingsModel.cardBack`.
        #[qsignal]
        #[cxx_name = "settingsBackAsked"]
        fn settings_back_asked(self: Pin<&mut PauseModel>);

        #[qsignal]
        #[cxx_name = "rewindWindowAsked"]
        fn rewind_window_asked(self: Pin<&mut PauseModel>);

        #[qsignal]
        #[cxx_name = "cheatSearchAsked"]
        fn cheat_search_asked(self: Pin<&mut PauseModel>);

        #[qsignal]
        #[cxx_name = "systemDebugAsked"]
        fn system_debug_asked(self: Pin<&mut PauseModel>);

        #[qsignal]
        #[cxx_name = "coreOptionsAsked"]
        fn core_options_asked(self: Pin<&mut PauseModel>);

        #[qsignal]
        #[cxx_name = "shadersAsked"]
        fn shaders_asked(self: Pin<&mut PauseModel>);
    }

    unsafe extern "RustQt" {
        #[inherit]
        #[cxx_name = "beginResetModel"]
        fn begin_reset_model(self: Pin<&mut PauseModel>);

        #[inherit]
        #[cxx_name = "endResetModel"]
        fn end_reset_model(self: Pin<&mut PauseModel>);

        #[inherit]
        fn index(self: &PauseModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(self: Pin<&mut PauseModel>, top_left: &QModelIndex, bottom_right: &QModelIndex, roles: &QVector_i32);
    }

    impl cxx_qt::Initialize for PauseModel {}
}

use qobject::PausePage;

pub struct PauseModelRust {
    page: PausePage,
    game: QString,
    facts: QString,
    system: QString,
    shelf: QString,
    controllers: QString,
    settings: QString,
    title: QString,
    breadcrumb: QString,
    current: i32,
    pane: QString,
    help_screen: i32,
    eclipse: bool,
    console: QString,
    subtitle: QString,
    badge: QString,
    position_line: QString,
    cheat_search_hits: i32,
    cheat_search_frozen: i32,
    cheat_search_active: bool,
    quick_strip: QVariant,
    quick_strip_json: String,
    drawer_labels: QVariant,
    drawer_labels_json: String,
    rewind_window: QVariant,
    rewind_window_open: bool,
    settings_model: *mut qobject::SettingsModel,
    shaders_tool_key: QString,
    window_reel: Option<RewindWindow>,
    card: Card,
    rows: Vec<pause::Row>,
    /// The page and the count of the rows the view holds, so a value's change is a data change and a page's a reset.
    rows_of: Option<(Page, usize)>,
}

impl Default for PauseModelRust {
    fn default() -> Self {
        let card = Card::default();
        let rows = card.rows();
        let quick_strip_json = card.quick_strip_json().to_string();
        let quick_strip = json_to_variant(&quick_strip_json);
        let drawer_labels_json = card.drawer_labels_json().to_string();
        let drawer_labels = json_to_variant(&drawer_labels_json);
        PauseModelRust {
            page: PausePage::First,
            game: QString::default(),
            facts: QString::default(),
            system: QString::default(),
            shelf: QString::default(),
            controllers: QString::default(),
            settings: QString::default(),
            title: QString::default(),
            breadcrumb: QString::default(),
            current: 0,
            pane: QString::from(card.pane().to_json().as_str()),
            help_screen: shown_screen(card.help()),
            eclipse: false,
            console: QString::default(),
            subtitle: QString::default(),
            badge: QString::default(),
            position_line: QString::from(card.position_line().as_str()),
            cheat_search_hits: 0,
            cheat_search_frozen: 0,
            cheat_search_active: false,
            quick_strip,
            quick_strip_json,
            drawer_labels,
            drawer_labels_json,
            rewind_window: QVariant::default(),
            rewind_window_open: false,
            settings_model: core::ptr::null_mut(),
            shaders_tool_key: QString::from("shaders"),
            window_reel: None,
            card,
            rows,
            rows_of: None,
        }
    }
}

impl cxx_qt::Initialize for qobject::PauseModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().on_game_changed(|model| model.shown()).release();
        self.as_mut().on_console_changed(|model| model.shown()).release();
        self.as_mut()
            .on_eclipse_changed(|mut model| {
                let on = model.eclipse;
                model.as_mut().rust_mut().card.eclipse = on;
                model.shown();
            })
            .release();
        self.as_mut()
            .on_cheat_search_hits_changed(|mut model| {
                let v = model.cheat_search_hits.max(0) as usize;
                model.as_mut().rust_mut().card.cheat_search_hits = v;
                model.shown();
            })
            .release();
        self.as_mut()
            .on_cheat_search_frozen_changed(|mut model| {
                let v = model.cheat_search_frozen.max(0) as usize;
                model.as_mut().rust_mut().card.cheat_search_frozen = v;
                model.shown();
            })
            .release();
        self.as_mut()
            .on_cheat_search_active_changed(|mut model| {
                let v = model.cheat_search_active;
                model.as_mut().rust_mut().card.cheat_search_active = v;
                model.shown();
            })
            .release();
        self.as_mut().on_facts_changed(|mut model| {
            let facts = Facts::from_json(&model.facts.to_string());
            let system = QString::from(&facts.system);
            model.as_mut().rust_mut().card.take_facts(facts);
            if model.system != system {
                model.as_mut().rust_mut().system = system;
                model.as_mut().system_changed();
            }
            model.shown();
        })
        .release();
        self.as_mut()
            .on_controllers_changed(|mut model| {
                // The program's own JSON, serde_json's of SettingsModel.cardControllers, which reads back whole (EmuSen_Qt.md §7.7.H8).
                let rows = serde_json::from_str::<serde_json::Value>(&model.controllers.to_string()).unwrap_or_default();
                model.as_mut().rust_mut().card.controllers = crate::settings_controllers::GameRow::list(&rows);
                model.shown();
            })
            .release();
        self.as_mut()
            .on_settings_changed(|mut model| {
                let rows = crate::settings_card::CardRows::from_json(&model.settings.to_string());
                if model.as_mut().rust_mut().card.take_settings(rows) {
                    model.turned();
                } else {
                    model.shown();
                }
            })
            .release();
        self.on_shelf_changed(|mut model| {
            let mut shelf = crate::games::from_json(&model.shelf.to_string());
            shelf.iter_mut().for_each(|g| g.cover = crate::game_model::cover_url(&g.cover));
            model.as_mut().rust_mut().card.shelf = shelf;
            model.shown();
        })
        .release();
    }
}

fn shown_page(page: Page) -> PausePage {
    match page {
        Page::First => PausePage::First,
        Page::SaveSlots => PausePage::SaveSlots,
        Page::LoadSlots => PausePage::LoadSlots,
        Page::Leave => PausePage::Leave,
        Page::Reel => PausePage::Reel,
        Page::Ask(_) => PausePage::Ask,
        Page::Options => PausePage::Options,
        Page::Disc => PausePage::Disc,
        Page::Cards => PausePage::Cards,
        Page::Drawer(_) => PausePage::Drawer,
        Page::Controllers => PausePage::Controllers,
        Page::Cheats => PausePage::Cheats,
        Page::Settings(crate::settings_card::CardPage::Display) => PausePage::Display,
        Page::Settings(crate::settings_card::CardPage::Sound) => PausePage::Sound,
    }
}

impl qobject::PauseModel {
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let shown = self.rows.get(index.row() as usize).map(|r| row_roles::Shown {
            key: r.key,
            label: &r.label,
            value: &r.value,
            steps: r.steps,
            opens: r.opens,
            section_end: r.section_end,
            dimmed: r.dimmed,
            icon: "",
        });
        row_roles::data(shown, role)
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        row_roles::role_names()
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    pub fn open(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().card.open();
        self.turned();
    }

    pub fn choose(mut self: Pin<&mut Self>, index: i32) {
        let outcome = self.as_mut().rust_mut().card.choose(index.max(0) as usize);
        self.answer(outcome);
    }

    pub fn act(mut self: Pin<&mut Self>, key: &QString) {
        let outcome = self.as_mut().rust_mut().card.act(&key.to_string());
        self.answer(outcome);
    }

    pub fn focus_row(mut self: Pin<&mut Self>, index: i32) {
        if self.as_mut().rust_mut().card.focus(index.max(0) as usize) == Outcome::Shown {
            self.as_mut().rust_mut().current = index;
            self.as_mut().current_changed();
            self.described();
        }
    }

    pub fn step(mut self: Pin<&mut Self>, index: i32, by: i32, held: bool) {
        let outcome = self.as_mut().rust_mut().card.step(index.max(0) as usize, by, held);
        self.answer(outcome);
    }

    pub fn key(mut self: Pin<&mut Self>, key: i32) {
        let Some(button) = emusen_kit_qt::qt_keys::press_of(key, 0) else { return };
        let outcome = self.as_mut().rust_mut().card.shoulder(button);
        self.answer(outcome);
    }

    pub fn back(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().card.back();
        self.answer(outcome);
    }

    fn answer(mut self: Pin<&mut Self>, outcome: Outcome) {
        match outcome {
            Outcome::Nothing => {}
            Outcome::Shown => {
                if shown_page(self.card.page) != self.page || self.card.current as i32 != self.current {
                    self.turned();
                } else {
                    self.shown();
                }
            }
            Outcome::Resume => self.as_mut().resumed(),
            Outcome::Library => self.as_mut().library(),
            Outcome::Slot(slot) => self.as_mut().slot_chosen(slot),
            Outcome::Speed(percent) => self.as_mut().speed_chosen(percent),
            Outcome::Save(slot) => {
                self.as_mut().save_asked(slot);
                self.as_mut().resumed();
            }
            Outcome::Load(slot) => {
                self.as_mut().load_asked(slot);
                self.as_mut().resumed();
            }
            Outcome::RewindTo(frame) => {
                self.as_mut().rewind_asked(frame);
                self.as_mut().resumed();
            }
            Outcome::Restart => {
                self.as_mut().restart_asked();
                self.as_mut().resumed();
            }
            Outcome::QuitGame => self.as_mut().quit_game_asked(),
            Outcome::QuitEmuSen => self.as_mut().quit_asked(),
            Outcome::Screenshot => self.as_mut().screenshot_asked(),
            Outcome::ChangeDisc(index) => {
                self.as_mut().disc_asked(index);
                self.as_mut().resumed();
            }
            Outcome::InsertDisc(at) => {
                let path = self.card.others().get(at).map(|g| QString::from(&g.path)).unwrap_or_default();
                self.as_mut().insert_asked(path);
                self.as_mut().resumed();
            }
            Outcome::Eject => {
                self.as_mut().eject_asked();
                self.as_mut().resumed();
            }
            Outcome::SwapPlayers => {
                self.as_mut().swap_asked();
                self.as_mut().resumed();
            }
            Outcome::Setting { key, value } => {
                self.as_mut().setting_asked(QString::from(key.as_str()), QString::from(value.as_str()));
                self.shown();
            }
            Outcome::Controllers { index, by } => self.as_mut().controllers_asked(index as i32, by),
            Outcome::Cheat { index, on } => {
                self.as_mut().cheat_asked(index as i32, on);
                self.shown();
            }
            Outcome::MasterCheats(on) => {
                self.as_mut().master_cheats_asked(on);
                self.shown();
            }
            Outcome::Staged => self.shown(),
            Outcome::ApplyCheats { enabled, master } => {
                self.as_mut().shown();
                let json = serde_json::to_string(&enabled).unwrap_or_else(|_| "[]".to_owned());
                self.as_mut().apply_cheats_asked(QString::from(json.as_str()), master);
            }
            Outcome::ManageCheats => self.as_mut().cheats_tool_asked(),
            Outcome::RewindWindow => {
                self.as_mut().open_rewind_window();
                self.as_mut().rewind_window_asked();
            }
            Outcome::CheatSearch => self.as_mut().cheat_search_asked(),
            Outcome::SystemDebug => self.as_mut().system_debug_asked(),
            Outcome::CoreOptions => self.as_mut().core_options_asked(),
            Outcome::SettingsPage { page, console } => {
                self.as_mut().turned();
                self.settings_page_asked(QString::from(page.key()), QString::from(console.as_str()));
            }
            Outcome::Settings { index, by } => self.settings_asked(index as i32, by),
            Outcome::SettingsBack => self.settings_back_asked(),
        }
    }

    /// The card on a page and row it turned to: a page turn changes the rows, the title and the way back, nothing else.
    fn turned(mut self: Pin<&mut Self>) {
        let at = self.card.current as i32;
        let page = shown_page(self.card.page);
        if self.page != page {
            self.as_mut().rust_mut().page = page;
            self.as_mut().page_changed();
        }
        self.as_mut().rust_mut().current = at;
        self.as_mut().shown();
        self.as_mut().rust_mut().card.current = at as usize;
        self.as_mut().rust_mut().current = at;
        // Said on every turn, so a view moves to it even where the number is the same as the page before's.
        self.as_mut().current_changed();
    }

    /// The page's rows and words read again from the card.
    fn shown(mut self: Pin<&mut Self>) {
        let game = self.game.to_string();
        let rows = self.card.rows();
        let now = (self.card.page, rows.len());
        if self.rows_of != Some(now) {
            self.as_mut().begin_reset_model();
            {
                let mut r = self.as_mut().rust_mut();
                r.rows = rows;
                r.rows_of = Some(now);
            }
            self.as_mut().end_reset_model();
        } else {
            self.as_mut().rust_mut().rows = rows;
            if now.1 > 0 {
                let (first, last) = (self.index(0, 0, &QModelIndex::default()), self.index(now.1 as i32 - 1, 0, &QModelIndex::default()));
                self.as_mut().data_changed(&first, &last, &QVector::<i32>::default());
            }
        }
        let console = self.console.to_string();
        let title = QString::from(self.card.title(&game).as_str());
        let breadcrumb = QString::from(self.card.breadcrumb_for(&game, &console).as_str());
        let subtitle = QString::from(self.card.subtitle_for(&console).as_str());
        let badge = QString::from(self.card.badge(&game).as_str());
        if self.title != title {
            self.as_mut().rust_mut().title = title;
            self.as_mut().title_changed();
        }
        if self.breadcrumb != breadcrumb {
            self.as_mut().rust_mut().breadcrumb = breadcrumb;
            self.as_mut().breadcrumb_changed();
        }
        if self.subtitle != subtitle {
            self.as_mut().rust_mut().subtitle = subtitle;
            self.as_mut().subtitle_changed();
        }
        if self.badge != badge {
            self.as_mut().rust_mut().badge = badge;
            self.as_mut().badge_changed();
        }
        self.described();
    }

    /// The pane, position counter and help bar for the row focused.
    fn described(mut self: Pin<&mut Self>) {
        let pane = QString::from(self.card.pane().to_json().as_str());
        if self.pane != pane {
            self.as_mut().rust_mut().pane = pane;
            self.as_mut().pane_changed();
        }
        let help = shown_screen(self.card.help());
        if self.help_screen != help {
            self.as_mut().rust_mut().help_screen = help;
            self.as_mut().help_screen_changed();
        }
        let position = QString::from(self.card.position_line().as_str());
        if self.position_line != position {
            self.as_mut().rust_mut().position_line = position;
            self.as_mut().position_line_changed();
        }
        let strip_json = self.card.quick_strip_json().to_string();
        if self.quick_strip_json != strip_json {
            let strip = json_to_variant(&strip_json);
            self.as_mut().rust_mut().quick_strip_json = strip_json;
            self.as_mut().rust_mut().quick_strip = strip;
            self.as_mut().quick_strip_changed();
        }
        let console = self.console.to_string();
        let labels_json = self.card.drawer_labels_for(&console).to_string();
        if self.drawer_labels_json != labels_json {
            let labels = json_to_variant(&labels_json);
            self.as_mut().rust_mut().drawer_labels_json = labels_json;
            self.as_mut().rust_mut().drawer_labels = labels;
            self.as_mut().drawer_labels_changed();
        }
    }

    pub fn open_load_slots(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().card.open_load_slots();
        self.turned();
    }

    pub fn open_shaders(self: Pin<&mut Self>) {
        // Safety: settings_model is bound to the window's live SettingsModel in PauseCard.qml.
        if let Some(settings) = unsafe { self.settings_model.as_mut() }.map(|p| unsafe { Pin::new_unchecked(p) }) {
            settings.open_shaders_door();
        }
        self.shaders_asked();
    }

    pub fn step_quick_strip(mut self: Pin<&mut Self>, delta: i32) {
        self.as_mut().rust_mut().card.quick_strip_step(delta);
        self.described();
    }

    pub fn quick_save_slot(mut self: Pin<&mut Self>, slot: u32) {
        self.as_mut().slot_chosen(slot);
        self.as_mut().save_asked(slot);
        self.as_mut().resumed();
    }

    pub fn quick_load_slot(mut self: Pin<&mut Self>, slot: u32) {
        if self.card.facts.slots.iter().any(|s| s.slot == slot && s.exists) {
            self.as_mut().slot_chosen(slot);
            self.as_mut().load_asked(slot);
            self.as_mut().resumed();
        }
    }

    pub fn open_rewind_window(mut self: Pin<&mut Self>) {
        if self.card.facts.rewind_why.is_some() {
            return;
        }
        let Some(win) = RewindWindow::open(&self.card.facts.held, self.card.facts.now, self.card.facts.hz) else {
            return;
        };
        self.as_mut().rust_mut().window_reel = Some(win);
        self.as_mut().rust_mut().rewind_window_open = true;
        self.as_mut().rewind_window_open_changed();
        self.publish_rewind_window();
    }

    pub fn close_rewind_window(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().window_reel = None;
        if self.rewind_window_open {
            self.as_mut().rust_mut().rewind_window_open = false;
            self.as_mut().rewind_window_open_changed();
        }
    }

    pub fn step_rewind_window(mut self: Pin<&mut Self>, delta: i32, holding: bool) {
        if let Some(win) = self.as_mut().rust_mut().window_reel.as_mut() {
            win.step(delta, holding);
        }
        self.publish_rewind_window();
    }

    pub fn stride_rewind_window(mut self: Pin<&mut Self>, delta: i32, to_end: bool) {
        if let Some(win) = self.as_mut().rust_mut().window_reel.as_mut() {
            win.stride(delta, to_end);
        }
        self.publish_rewind_window();
    }

    pub fn select_rewind_index(mut self: Pin<&mut Self>, index: i32) {
        if let Some(win) = self.as_mut().rust_mut().window_reel.as_mut() {
            win.select(index.max(0) as usize);
        }
        self.publish_rewind_window();
    }

    pub fn set_rewind_holding(mut self: Pin<&mut Self>, holding: bool) {
        if let Some(win) = self.as_mut().rust_mut().window_reel.as_mut() {
            win.set_holding(holding);
        }
        self.publish_rewind_window();
    }

    pub fn commit_rewind_window(mut self: Pin<&mut Self>) {
        let frame = self.window_reel.as_ref().and_then(RewindWindow::selected_frame);
        self.as_mut().close_rewind_window();
        match frame {
            Some(f) => {
                self.as_mut().rewind_asked(f);
                self.as_mut().resumed();
            }
            None => self.as_mut().resumed(),
        }
    }

    pub fn save_rewind_to_slot(mut self: Pin<&mut Self>) {
        let frame = self.window_reel.as_ref().and_then(RewindWindow::selected_frame);
        let slot = self.card.first_free_slot();
        self.as_mut().close_rewind_window();
        if let Some(f) = frame {
            self.as_mut().rewind_asked(f);
        }
        self.as_mut().slot_chosen(slot);
        self.as_mut().save_asked(slot);
        self.as_mut().resumed();
    }

    fn publish_rewind_window(mut self: Pin<&mut Self>) {
        let payload = match self.window_reel.as_ref() {
            Some(win) => {
                let title = self.title.to_string();
                let name = if title.is_empty() { self.game.to_string() } else { title };
                win.to_json(&self.card.facts.pictures, &name, self.card.facts.hz).to_string()
            }
            None => r#"{"open":false}"#.to_string(),
        };
        let v = json_to_variant(&payload);
        self.as_mut().rust_mut().rewind_window = v;
        self.as_mut().rewind_window_changed();
    }
}
