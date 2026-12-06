//! `ToolModel`: one tool's screen on Qt for the kit's `ToolScreen` (EmuSen_Qt.md §1.2.2): `Tool` over the source the
//! `tool` property names, its words, rows and columns as properties and plain-data lists for `RowsModel`, its cards and
//! its question, and the pad's and the pointer's asks as invokables. Jobs are pulled by `poll`, which the screen's timer
//! calls while `busy`; nothing is pushed.

use crate::tools::{Source, Tool};
use core::pin::Pin;
use cxx_qt_lib::{QList, QString, QStringList, QUrl, QVariant};

macro_rules! put {
    ($model:expr, $field:ident, $value:expr, $signal:ident) => {{
        let value = $value;
        if $model.$field != value {
            $model.as_mut().rust_mut().$field = value;
            $model.as_mut().$signal();
        }
    }};
}

mod ops;
mod view;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    /// The tools a screen shows.
    #[qenum(ToolModel)]
    enum Tool {
        NoTool,
        Cores,
        /// A tool of jobs (tools/jobs.rs), the Scraper (tools/scraper.rs) or Cheats (tools/cheats.rs), named by `jobs`.
        Jobs,
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(Tool, tool)]
        /// The tool of jobs shown, the Scraper or Cheats, by its key, while `tool` is Jobs.
        #[qproperty(QString, jobs)]
        /// The scraper's test seam, its settings' `test` member as JSON (a loopback server and its root); empty for
        /// ScreenScraper itself.
        #[qproperty(QString, scraper_test, cxx_name = "scraperTest")]
        /// The address Cheats downloads the cheat database from in place of the header's; empty for the header's.
        #[qproperty(QString, cheats_url, cxx_name = "cheatsUrl")]
        /// The game path Cheats opens focused on; empty lets Cheats pick its own overview game.
        #[qproperty(QString, cheats_game, cxx_name = "cheatsGame")]
        /// The currently running session's game path so Cheats shows live-session application.
        #[qproperty(QString, session_game, cxx_name = "sessionGame")]
        /// Whether the running session's master cheat switch is active.
        #[qproperty(bool, master_cheats, cxx_name = "masterCheats")]
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary")]
        /// The runtime's cores folder, as the library's; empty for the installation's own.
        #[qproperty(QString, cores)]
        /// A file holding a world in place of the back end's, as the recordings script theirs; empty for the back end.
        #[qproperty(QString, world)]
        #[qproperty(bool, eclipse)]
        #[qproperty(QString, console_counts, cxx_name = "consoleCounts")]
        /// Whether the screen is shown: it reads everything anew each time this turns on.
        #[qproperty(bool, open)]
        #[qproperty(bool, busy, READ, NOTIFY)]
        /// Why the back end could not be opened; empty when it was.
        #[qproperty(QString, problem, READ, NOTIFY)]
        #[qproperty(QString, title, READ, NOTIFY)]
        #[qproperty(QString, facts, READ, NOTIFY)]
        #[qproperty(QStringList, sections, READ, NOTIFY)]
        #[qproperty(QString, section, READ, NOTIFY)]
        #[qproperty(QString, columns, READ, NOTIFY)]
        #[qproperty(QString, rows, READ, NOTIFY)]
        #[qproperty(i32, current, READ, NOTIFY)]
        #[qproperty(QString, search_text, cxx_name = "searchText", READ, NOTIFY)]
        /// The search box takes words from the docked keyboard.
        #[qproperty(bool, searching, READ, NOTIFY)]
        /// While searching, the keys hold the focus; the shoulders give it to the rows and back.
        #[qproperty(bool, search_keys, cxx_name = "searchKeys", READ, NOTIFY)]
        #[qproperty(QString, search_hint, cxx_name = "searchHint", READ, CONSTANT)]
        #[qproperty(QString, apply_label, cxx_name = "applyLabel", READ, CONSTANT)]
        #[qproperty(QString, pane_title, cxx_name = "paneTitle", READ, NOTIFY)]
        #[qproperty(QString, pane_caption, cxx_name = "paneCaption", READ, NOTIFY)]
        #[qproperty(QString, sentences, READ, NOTIFY)]
        #[qproperty(QString, summary, READ, NOTIFY)]
        #[qproperty(i32, summary_tone, cxx_name = "summaryTone", READ, NOTIFY)]
        #[qproperty(f64, progress, READ, NOTIFY)]
        #[qproperty(bool, apply_enabled, cxx_name = "applyEnabled", READ, NOTIFY)]
        #[qproperty(f64, meter, READ, NOTIFY)]
        #[qproperty(QString, meter_words, cxx_name = "meterWords", READ, NOTIFY)]
        /// The help bar's entries (`button`, `label`, `pair`) and the screen's declared actions.
        #[qproperty(QString, help, READ, NOTIFY)]
        #[qproperty(QString, action_lines, cxx_name = "actionLines", READ, NOTIFY)]
        /// The card over the screen: a row's page or the List card.
        #[qproperty(bool, card_open, cxx_name = "cardOpen", READ, NOTIFY)]
        #[qproperty(QString, card_title, cxx_name = "cardTitle", READ, NOTIFY)]
        #[qproperty(QString, card_breadcrumb, cxx_name = "cardBreadcrumb", READ, NOTIFY)]
        #[qproperty(QString, card_rows, cxx_name = "cardRows", READ, NOTIFY)]
        #[qproperty(i32, card_current, cxx_name = "cardCurrent", READ, NOTIFY)]
        #[qproperty(QStringList, card_pane_lines, cxx_name = "cardPaneLines", READ, NOTIFY)]
        #[qproperty(QStringList, card_pane_muted, cxx_name = "cardPaneMuted", READ, NOTIFY)]
        #[qproperty(QString, card_pane_status, cxx_name = "cardPaneStatus", READ, NOTIFY)]
        #[qproperty(bool, card_pane_status_ok, cxx_name = "cardPaneStatusOk", READ, NOTIFY)]
        #[qproperty(QString, card_position_line, cxx_name = "cardPositionLine", READ, NOTIFY)]
        #[qproperty(QString, card_detail_label, cxx_name = "cardDetailLabel", READ, NOTIFY)]
        #[qproperty(QString, card_detail_value, cxx_name = "cardDetailValue", READ, NOTIFY)]
        #[qproperty(QString, eclipse_cores, cxx_name = "eclipseCores", READ, NOTIFY)]
        #[qproperty(QString, eclipse_help, cxx_name = "eclipseHelp", READ, NOTIFY)]
        #[qproperty(i32, eclipse_screen, cxx_name = "eclipseScreen", READ, NOTIFY)]
        #[qproperty(QVariant, eclipse_state, cxx_name = "eclipseState", READ, NOTIFY)]
        #[qproperty(QString, eclipse_rows_json, cxx_name = "eclipseRowsJson", READ, NOTIFY)]
        #[qproperty(QString, eclipse_aux_rows_json, cxx_name = "eclipseAuxRowsJson", READ, NOTIFY)]
        #[qproperty(i32, eclipse_focused_index, cxx_name = "eclipseFocusedIndex", READ, NOTIFY)]
        #[qproperty(i32, eclipse_focused_zone, cxx_name = "eclipseFocusedZone", READ, NOTIFY)]
        #[qproperty(i32, eclipse_filter_index, cxx_name = "eclipseFilterIndex", READ, NOTIFY)]
        #[qproperty(i32, eclipse_aux_index, cxx_name = "eclipseAuxIndex", READ, NOTIFY)]
        #[qproperty(QString, eclipse_focused_key, cxx_name = "eclipseFocusedKey", READ, NOTIFY)]
        #[qproperty(QString, eclipse_counter, cxx_name = "eclipseCounter", READ, NOTIFY)]
        #[qproperty(bool, file_catching, cxx_name = "fileCatching")]
        #[qproperty(bool, file_waiting, cxx_name = "fileWaiting", READ, NOTIFY)]
        #[qproperty(QString, file_asked, cxx_name = "fileAsked", READ, NOTIFY)]
        #[qproperty(QString, file_answer, cxx_name = "fileAnswer")]
        #[qproperty(QString, file_dialog_title, cxx_name = "fileDialogTitle", READ, NOTIFY)]
        #[qproperty(QUrl, file_dialog_folder, cxx_name = "fileDialogFolder", READ, NOTIFY)]
        #[qproperty(QStringList, file_dialog_filters, cxx_name = "fileDialogFilters", READ, NOTIFY)]
        #[qproperty(i32, file_dialog_mode, cxx_name = "fileDialogMode", READ, NOTIFY)]
        #[qproperty(QString, file_dialog_default_suffix, cxx_name = "fileDialogDefaultSuffix", READ, NOTIFY)]
        /// The question over the screen: the plan, or one the tool asks.
        #[qproperty(bool, asking, READ, NOTIFY)]
        #[qproperty(QString, question_title, cxx_name = "questionTitle", READ, NOTIFY)]
        #[qproperty(QStringList, question_sentences, cxx_name = "questionSentences", READ, NOTIFY)]
        #[qproperty(QString, question_caption, cxx_name = "questionCaption", READ, NOTIFY)]
        #[qproperty(QStringList, question_choices, cxx_name = "questionChoices", READ, NOTIFY)]
        #[qproperty(i32, question_back, cxx_name = "questionBack", READ, NOTIFY)]
        /// Reference-UI text prompt over a tool screen (e.g. ScreenScraper login).
        #[qproperty(bool, typing, READ, NOTIFY)]
        #[qproperty(QString, typing_title, cxx_name = "typingTitle", READ, NOTIFY)]
        #[qproperty(QString, typing_prompt, cxx_name = "typingPrompt", READ, NOTIFY)]
        #[qproperty(bool, typing_secret, cxx_name = "typingSecret", READ, NOTIFY)]
        type ToolModel = super::ToolModelRust;
    }

    extern "RustQt" {
        /// The list's focus moved to a row.
        #[qinvokable]
        fn focus(self: Pin<&mut ToolModel>, index: i32);
        /// A on a row.
        #[qinvokable]
        fn activate(self: Pin<&mut ToolModel>, index: i32);
        /// The strip's section chosen by its label.
        #[qinvokable]
        #[cxx_name = "chooseSection"]
        fn choose_section(self: Pin<&mut ToolModel>, label: &QString);
        #[qinvokable]
        fn search(self: Pin<&mut ToolModel>, words: &QString);
        /// The screen's declared action by its key: X's page, Select's List card, Start's plan.
        #[qinvokable]
        fn act(self: Pin<&mut ToolModel>, key: &QString);
        /// While searching, the focus went to the keys (true) or the rows (false) by other means than the shoulders: the pointer.
        #[qinvokable]
        #[cxx_name = "keysFocused"]
        fn keys_focused(self: Pin<&mut ToolModel>, keys: bool);
        /// The docked keyboard closed, its words kept.
        #[qinvokable]
        #[cxx_name = "endSearch"]
        fn end_search(self: Pin<&mut ToolModel>);
        /// Start, or a click on Apply: the plan.
        #[qinvokable]
        fn apply(self: Pin<&mut ToolModel>);
        /// The question answered by the choice's index; -1 for none.
        #[qinvokable]
        fn answer(self: Pin<&mut ToolModel>, index: i32);
        #[qinvokable]
        #[cxx_name = "cardFocus"]
        fn card_focus(self: Pin<&mut ToolModel>, index: i32);
        #[qinvokable]
        #[cxx_name = "cardChoose"]
        fn card_choose(self: Pin<&mut ToolModel>, index: i32);
        #[qinvokable]
        #[cxx_name = "cardStep"]
        fn card_step(self: Pin<&mut ToolModel>, index: i32, by: i32);
        #[qinvokable]
        #[cxx_name = "cardBack"]
        fn card_back(self: Pin<&mut ToolModel>);
        /// The running job's events taken, as the screen's timer asks.
        #[qinvokable]
        fn poll(self: Pin<&mut ToolModel>);
        #[qinvokable]
        #[cxx_name = "eclipseChooseFilter"]
        fn eclipse_choose_filter(self: Pin<&mut ToolModel>, key: &QString);
        #[qinvokable]
        #[cxx_name = "eclipseToggleView"]
        fn eclipse_toggle_view(self: Pin<&mut ToolModel>);
        #[qinvokable]
        #[cxx_name = "eclipseFocusConsole"]
        fn eclipse_focus_console(self: Pin<&mut ToolModel>, console: &QString);
        #[qinvokable]
        #[cxx_name = "eclipseFocusCore"]
        fn eclipse_focus_core(self: Pin<&mut ToolModel>, key: &QString);
        #[qinvokable]
        #[cxx_name = "eclipseFocusZone"]
        fn eclipse_focus_zone(self: Pin<&mut ToolModel>, zone: &QString);
        #[qinvokable]
        #[cxx_name = "eclipseFocusZoneCode"]
        fn eclipse_focus_zone_code(self: Pin<&mut ToolModel>, code: i32);
        #[qinvokable]
        #[cxx_name = "eclipseAct"]
        fn eclipse_act(self: Pin<&mut ToolModel>, action: &QString, key: &QString);
        #[qinvokable]
        #[cxx_name = "eclipseActCode"]
        fn eclipse_act_code(self: Pin<&mut ToolModel>, code: i32, key: &QString);
        #[qinvokable]
        #[cxx_name = "eclipseActionKey"]
        fn eclipse_action_key(self: Pin<&mut ToolModel>, key: &QString);
        #[qinvokable]
        #[cxx_name = "eclipseNavigate"]
        fn eclipse_navigate(self: Pin<&mut ToolModel>, dir: &QString);
        #[qinvokable]
        #[cxx_name = "eclipseNav"]
        fn eclipse_nav(self: Pin<&mut ToolModel>, code: i32);
        /// Updates an Eclipse form text field value from the docked keyboard or text box.
        #[qinvokable]
        #[cxx_name = "eclipseSetField"]
        fn eclipse_set_field(self: Pin<&mut ToolModel>, field: i32, text: &QString);
        #[qinvokable]
        fn typed(self: Pin<&mut ToolModel>, kept: bool, words: &QString);
        #[qinvokable]
        #[cxx_name = "typingDisplay"]
        fn typing_display(self: &ToolModel, words: &QString, secret: bool) -> QString;
        #[qinvokable]
        #[cxx_name = "addPatchUrl"]
        fn add_patch_url(self: Pin<&mut ToolModel>, url: &QUrl);
        #[qinvokable]
        #[cxx_name = "addPatchPath"]
        fn add_patch_path(self: Pin<&mut ToolModel>, path: &QString);
        #[qinvokable]
        #[cxx_name = "cancelPatchFile"]
        fn cancel_patch_file(self: Pin<&mut ToolModel>);
        /// Native patch file dialog requested by Eclipse Packages.
        #[qsignal]
        #[cxx_name = "choosePatchFile"]
        fn choose_patch_file(self: Pin<&mut ToolModel>);
        /// A card or the docked keyboard over the screen closed, so the list takes the keys back.
        #[qsignal]
        #[cxx_name = "listFocused"]
        fn list_focused(self: Pin<&mut ToolModel>);
        /// The docked keyboard opened over the screen, so it takes the keys.
        #[qsignal]
        #[cxx_name = "searchOpened"]
        fn search_opened(self: Pin<&mut ToolModel>);
        /// A destination of the host's, by its key (a console's settings, its firmware).
        #[qsignal]
        #[cxx_name = "hostAsked"]
        fn host_asked(self: Pin<&mut ToolModel>, key: QString);
        /// A folder to show in the system's file manager, through the program's one action for it (`Folders`).
        #[qsignal]
        #[cxx_name = "openFolder"]
        fn open_folder(self: Pin<&mut ToolModel>, path: QString);
        /// A run ended that changed the library (the Scraper's), so the library is read again.
        #[qsignal]
        #[cxx_name = "libraryChanged"]
        fn library_changed(self: Pin<&mut ToolModel>);
        /// Eclipse Cheats saved changes to `path`, so a running session for that game reloads cheats.
        #[qsignal]
        #[cxx_name = "cheatsChanged"]
        fn cheats_changed(self: Pin<&mut ToolModel>, path: QString);
        /// Eclipse Cheats toggled the master switch, so a running session applies the master state.
        #[qsignal]
        #[cxx_name = "cheatsMasterToggled"]
        fn cheats_master_toggled(self: Pin<&mut ToolModel>, on: bool);
        /// Eclipse Cores asked to open full-screen Core Settings for a console/core pair.
        #[qsignal]
        #[cxx_name = "coreOptionsAsked"]
        fn core_options_asked(self: Pin<&mut ToolModel>, system: QString, core_name: QString);
    }

    impl cxx_qt::Initialize for ToolModel {}
    impl cxx_qt::Threading for ToolModel {}
}

use qobject::Tool as Shown;

pub struct ToolModelRust {
    tool: Shown,
    jobs: QString,
    scraper_test: QString,
    cheats_url: QString,
    cheats_game: QString,
    session_game: QString,
    master_cheats: bool,
    platform_library: QString,
    cores: QString,
    world: QString,
    eclipse: bool,
    console_counts: QString,
    open: bool,
    busy: bool,
    problem: QString,
    source_problem_shown: bool,
    title: QString,
    facts: QString,
    sections: QStringList,
    section: QString,
    columns: QString,
    rows: QString,
    current: i32,
    search_text: QString,
    searching: bool,
    search_keys: bool,
    search_hint: QString,
    apply_label: QString,
    pane_title: QString,
    pane_caption: QString,
    sentences: QString,
    summary: QString,
    summary_tone: i32,
    progress: f64,
    apply_enabled: bool,
    meter: f64,
    meter_words: QString,
    help: QString,
    action_lines: QString,
    card_open: bool,
    card_title: QString,
    card_breadcrumb: QString,
    card_rows: QString,
    card_current: i32,
    card_pane_lines: QStringList,
    card_pane_muted: QStringList,
    card_pane_status: QString,
    card_pane_status_ok: bool,
    card_position_line: QString,
    card_detail_label: QString,
    card_detail_value: QString,
    eclipse_cores: QString,
    eclipse_help: QString,
    eclipse_screen: i32,
    eclipse_state: QVariant,
    eclipse_state_json: String,
    eclipse_rows_json: QString,
    eclipse_aux_rows_json: QString,
    eclipse_focused_index: i32,
    eclipse_focused_zone: i32,
    eclipse_filter_index: i32,
    eclipse_aux_index: i32,
    eclipse_focused_key: QString,
    eclipse_counter: QString,
    file_catching: bool,
    file_waiting: bool,
    file_asked: QString,
    file_answer: QString,
    file_dialog_title: QString,
    file_dialog_folder: QUrl,
    file_dialog_filters: QStringList,
    file_dialog_mode: i32,
    file_dialog_default_suffix: QString,
    active_file_host: String,
    asking: bool,
    question_title: QString,
    question_sentences: QStringList,
    question_caption: QString,
    question_choices: QStringList,
    question_back: i32,
    typing: bool,
    typing_title: QString,
    typing_prompt: QString,
    typing_secret: bool,
    shown: Option<Tool<Box<dyn Source>>>,
    /// The key of the tool of jobs shown, and the others opened before, kept with their running jobs and last runs.
    shown_jobs: String,
    parked: std::collections::HashMap<String, Tool<Box<dyn Source>>>,
    /// While the properties are put, the list's own moves (a reset's, or following `current`) are not the player's.
    filling: bool,
}

impl Default for ToolModelRust {
    fn default() -> Self {
        ToolModelRust {
            tool: Shown::NoTool,
            jobs: QString::default(),
            scraper_test: QString::default(),
            cheats_url: QString::default(),
            cheats_game: QString::default(),
            session_game: QString::default(),
            master_cheats: true,
            platform_library: QString::default(),
            cores: QString::default(),
            world: QString::default(),
            eclipse: false,
            console_counts: QString::default(),
            open: false,
            busy: false,
            problem: QString::default(),
            source_problem_shown: false,
            title: QString::default(),
            facts: QString::from("[]"),
            sections: QStringList::default(),
            section: QString::default(),
            columns: QString::from("[]"),
            rows: QString::from("[]"),
            current: -1,
            search_text: QString::default(),
            searching: false,
            search_keys: false,
            search_hint: QString::from(crate::tools::SEARCH_HINT),
            apply_label: QString::from(crate::tools::APPLY_LABEL),
            pane_title: QString::default(),
            pane_caption: QString::default(),
            sentences: QString::from("[]"),
            summary: QString::default(),
            summary_tone: 0,
            progress: -1.0,
            apply_enabled: false,
            meter: 0.0,
            meter_words: QString::default(),
            help: QString::from("[]"),
            action_lines: QString::default(),
            card_open: false,
            card_title: QString::default(),
            card_breadcrumb: QString::default(),
            card_rows: QString::from("[]"),
            card_current: 0,
            card_pane_lines: QStringList::default(),
            card_pane_muted: QStringList::default(),
            card_pane_status: QString::default(),
            card_pane_status_ok: false,
            card_position_line: QString::default(),
            card_detail_label: QString::default(),
            card_detail_value: QString::default(),
            eclipse_cores: QString::from("{}"),
            eclipse_help: QString::from("[]"),
            eclipse_screen: 0,
            eclipse_state: crate::eclipse_list_model::json_to_variant("{}"),
            eclipse_state_json: "{}".to_owned(),
            eclipse_rows_json: QString::from("[]"),
            eclipse_aux_rows_json: QString::from("[]"),
            eclipse_focused_index: -1,
            eclipse_focused_zone: 0,
            eclipse_filter_index: 0,
            eclipse_aux_index: -1,
            eclipse_focused_key: QString::default(),
            eclipse_counter: QString::default(),
            file_catching: false,
            file_waiting: false,
            file_asked: QString::default(),
            file_answer: QString::default(),
            file_dialog_title: QString::from("Choose a patch file"),
            file_dialog_folder: QUrl::default(),
            file_dialog_filters: list(&["Patches (*.ips *.bps *.ups)".to_owned(), "All files (*)".to_owned()]),
            file_dialog_mode: 0,
            file_dialog_default_suffix: QString::default(),
            active_file_host: String::new(),
            asking: false,
            question_title: QString::default(),
            question_sentences: QStringList::default(),
            question_caption: QString::default(),
            question_choices: QStringList::default(),
            question_back: -1,
            typing: false,
            typing_title: QString::default(),
            typing_prompt: QString::default(),
            typing_secret: false,
            shown: None,
            shown_jobs: String::new(),
            parked: std::collections::HashMap::new(),
            filling: false,
        }
    }
}

impl cxx_qt::Initialize for qobject::ToolModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().on_open_changed(|model| model.opened()).release();
        self.as_mut().on_eclipse_changed(|model| model.sync_eclipse()).release();
        self.as_mut().on_file_answer_changed(|model| model.take_file_answer()).release();
        self.as_mut().on_console_counts_changed(|model| model.sync_eclipse()).release();
        self.as_mut().on_cheats_game_changed(|model| model.sync_eclipse()).release();
        self.as_mut().on_session_game_changed(|model| model.sync_eclipse()).release();
        self.on_master_cheats_changed(|model| model.sync_eclipse()).release();
    }
}

fn list(words: &[String]) -> QStringList {
    let items: QList<QString> = words.iter().map(|w| QString::from(w.as_str())).collect();
    QStringList::from(&items)
}

