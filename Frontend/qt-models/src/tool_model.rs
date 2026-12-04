//! `ToolModel`: one tool's screen on Qt for the kit's `ToolScreen` (EmuSen_Qt.md §1.2.2): `Tool` over the source the
//! `tool` property names, its words, rows and columns as properties and plain-data lists for `RowsModel`, its cards and
//! its question, and the pad's and the pointer's asks as invokables. Jobs are pulled by `poll`, which the screen's timer
//! calls while `busy`; nothing is pushed.

use crate::tools::cores::backend::{Backend, Clients, Scripted};
use crate::tools::cores::{Cores, Host};
use crate::tools::{Source, Tool};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QString, QStringList, QUrl, QVariant};
use serde_json::{json, Value};
use std::sync::Arc;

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

fn text(value: &Value) -> QString {
    QString::from(value.to_string().as_str())
}

/// The Cores source over the back end, or over the world a file holds.
fn cores_source(platform_library: &str, cores: &str, world: &str) -> Result<Box<dyn Source>, String> {
    let backend: Box<dyn Backend> = if world.is_empty() {
        let platform = emusen_platform_client::Platform::load(platform_library).map_err(|e| e.to_string())?;
        let config = crate::clients::runtime_config(&platform, cores)?;
        let api = emusen_crystal_client::Api::load(platform_library).map_err(|e| e.to_string())?;
        let runtime = crate::clients::runtime(&api, &config)?.0;
        Box::new(Clients { runtime, platform })
    } else {
        Box::new(Scripted::open(world)?)
    };
    Ok(Box::new(Cores::new(backend, Host::default())))
}

/// The Scraper over the clients, its runs given the scraper's test seam where `test` names one.
fn scraper_source(platform_library: &str, cores: &str, test: &str) -> Result<Box<dyn Source>, String> {
    let source = Arc::new(crate::clients::source_for(platform_library, cores)?);
    Ok(Box::new(crate::tools::scraper::Scraper::new(source, serde_json::from_str(test).ok())))
}

/// Cheats over the clients, its database downloaded from `url` where one is named.
fn cheats_source(platform_library: &str, cores: &str, url: &str) -> Result<Box<dyn Source>, String> {
    let url = Some(url.to_owned()).filter(|u| !u.is_empty());
    Ok(Box::new(crate::tools::cheats::Cheats::new(Arc::new(crate::clients::source_for(platform_library, cores)?), url)))
}

/// The tool of jobs of `key`, its jobs started by the platform library's tools, or from the world a file holds.
fn jobs_source(platform_library: &str, cores: &str, world: &str, key: &str) -> Result<Box<dyn Source>, String> {
    let starter: crate::tools::jobs::Starter = if world.is_empty() {
        let platform = emusen_platform_client::Platform::load(platform_library).map_err(|e| e.to_string())?;
        Box::new(move |request| crate::tools::cores::backend::platform_job(&platform, request))
    } else {
        let scripted = Scripted::open(world)?;
        Box::new(move |request| scripted.start(request))
    };
    let mut jobs = crate::tools::jobs::Jobs::new(key, starter).ok_or_else(|| format!("{key} is no tool of jobs"))?;
    if world.is_empty()
        && matches!(key, crate::tools::jobs::LIBRARY_TOOL | crate::tools::jobs::PACKAGES_TOOL | crate::tools::jobs::COMPRESSED_TOOL)
    {
        jobs.attach_client(platform_library, cores);
    }
    Ok(Box::new(jobs))
}

macro_rules! put {
    ($model:expr, $field:ident, $value:expr, $signal:ident) => {{
        let value = $value;
        if $model.$field != value {
            $model.as_mut().rust_mut().$field = value;
            $model.as_mut().$signal();
        }
    }};
}

impl qobject::ToolModel {
    fn opened(mut self: Pin<&mut Self>) {
        if !self.open {
            return;
        }
        let jobs = self.jobs.to_string();
        if self.tool == Shown::Jobs && self.shown_jobs != jobs {
            let mut rust = self.as_mut().rust_mut();
            let was = std::mem::replace(&mut rust.shown_jobs, jobs.clone());
            if let Some(tool) = rust.shown.take() {
                rust.parked.insert(was, tool);
            }
            rust.shown = rust.parked.remove(&jobs);
        }
        if self.shown.is_none() {
            let made = match self.tool {
                Shown::Cores => cores_source(&self.platform_library.to_string(), &self.cores.to_string(), &self.world.to_string()),
                Shown::Jobs if jobs == crate::home_card::CHEATS => cheats_source(&self.platform_library.to_string(), &self.cores.to_string(), &self.cheats_url.to_string()),
                Shown::Jobs if jobs == crate::home_card::SCRAPER => scraper_source(&self.platform_library.to_string(), &self.cores.to_string(), &self.scraper_test.to_string()),
                Shown::Jobs => jobs_source(&self.platform_library.to_string(), &self.cores.to_string(), &self.world.to_string(), &jobs),
                _ => Err("no tool is named".to_owned()),
            };
            match made {
                Ok(source) => {
                    let e = self.eclipse;
                    let counts = crate::tools::cores::eclipse::parse_console_counts(&self.console_counts.to_string());
                    let mut tool = Tool::new(source);
                    tool.set_eclipse(e);
                    tool.set_console_counts(counts);
                    self.as_mut().rust_mut().shown = Some(tool);
                }
                Err(words) => put!(self, problem, QString::from(words.as_str()), problem_changed),
            }
        }
        self.as_mut().apply_eclipse_state(true);
    }

    fn apply_eclipse_state(mut self: Pin<&mut Self>, refresh: bool) {
        let e = self.eclipse;
        let counts = crate::tools::cores::eclipse::parse_console_counts(&self.console_counts.to_string());
        let cheats_game = self.cheats_game.to_string();
        let session_game = self.session_game.to_string();
        let master_on = self.master_cheats;
        let is_open = self.open;
        if let Some(tool) = self.as_mut().rust_mut().shown.as_mut() {
            tool.set_eclipse(e);
            tool.set_console_counts(counts);
            if refresh || !is_open {
                tool.eclipse_set_cheats_target_no_refresh(&cheats_game, &session_game, master_on);
                if refresh {
                    tool.refresh();
                }
            } else {
                tool.eclipse_set_cheats_target(&cheats_game, &session_game, master_on);
            }
        }
        self.fill();
    }

    fn sync_eclipse(self: Pin<&mut Self>) {
        self.apply_eclipse_state(false);
    }

    /// A change asked by QML, made after the event that asked, so one press is never answered by the card it closed and
    /// the screen under it, and no signal of a fill calls back into the model while it fills (as `Screens` does).
    fn with(self: Pin<&mut Self>, change: impl FnOnce(&mut Tool<Box<dyn Source>>) -> Option<String> + Send + 'static) {
        let _ = self.qt_thread().queue(move |model| model.change(change));
    }

    fn change(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Tool<Box<dyn Source>>) -> Option<String>) {
        let is_file_host = |h: &str| {
            matches!(
                h,
                crate::tools::CHOOSE_PATCH_FILE | crate::tools::CHEATS_LOAD_CHT_FILE | crate::tools::CHEATS_SAVE_CHT_FILE
            )
        };
        let (host, lib_dirty, file_dialog, cheats_dirty, master_dirty) = {
            let mut rust = self.as_mut().rust_mut();
            let Some(tool) = rust.shown.as_mut() else { return };
            let host = change(tool);
            let lib_dirty = tool.source.take_library_changed();
            let dlg = host.as_deref().filter(|h| is_file_host(h)).and_then(|h| tool.eclipse_file_dialog(h));
            let cheats_dirty = tool.source.take_cheats_changed();
            let master_dirty = tool.source.take_master_changed();
            (host, lib_dirty, dlg, cheats_dirty, master_dirty)
        };
        self.as_mut().fill();
        if lib_dirty {
            self.as_mut().library_changed();
        }
        if let Some(path) = cheats_dirty {
            self.as_mut().cheats_changed(QString::from(path.as_str()));
        }
        if let Some(on) = master_dirty {
            self.as_mut().rust_mut().master_cheats = on;
            self.as_mut().master_cheats_changed();
            self.as_mut().cheats_master_toggled(on);
        }
        if let Some(h) = host.as_deref().filter(|h| is_file_host(h)) {
            self.as_mut().rust_mut().active_file_host = h.to_owned();
            let spec = file_dialog.unwrap_or_default();
            let qtitle = QString::from(spec.title.as_str());
            let qfolder = QString::from(spec.folder.as_str());
            let url = if spec.folder.is_empty() {
                QUrl::default()
            } else {
                QUrl::from(&crate::folders::ffi::url_of(&qfolder))
            };
            let qfilters = list(&spec.filters);
            let mode = i32::from(spec.save_mode);
            let qsuffix = QString::from(spec.default_suffix.as_str());
            put!(self, file_dialog_title, qtitle, file_dialog_title_changed);
            put!(self, file_dialog_folder, url, file_dialog_folder_changed);
            put!(self, file_dialog_filters, qfilters, file_dialog_filters_changed);
            put!(self, file_dialog_mode, mode, file_dialog_mode_changed);
            put!(self, file_dialog_default_suffix, qsuffix, file_dialog_default_suffix_changed);
            if self.file_catching {
                put!(self, file_asked, qfolder, file_asked_changed);
                put!(self, file_waiting, true, file_waiting_changed);
                self.as_mut().take_file_answer();
            } else {
                self.as_mut().choose_patch_file();
            }
            return;
        }
        if let Some(rest) = host.as_deref().and_then(|k| k.strip_prefix(crate::tools::cores::CORE_OPTIONS_PREFIX)) {
            let (sys, core) = rest.split_once(':').unwrap_or((rest, ""));
            self.as_mut().core_options_asked(QString::from(sys), QString::from(core));
        } else if let Some(path) = host.as_deref().and_then(|k| k.strip_prefix(crate::tools::cores::OPEN_FOLDER)) {
            self.as_mut().open_folder(QString::from(path));
        } else if let Some(key) = host.as_deref() {
            self.as_mut().host_asked(QString::from(key));
        }
    }

    pub fn focus(self: Pin<&mut Self>, index: i32) {
        if self.filling {
            return;
        }
        self.with(move |t| {
            t.set_focus(index.max(0) as usize);
            None
        });
    }

    pub fn activate(self: Pin<&mut Self>, index: i32) {
        self.with(move |t| t.activate(index.max(0) as usize));
    }

    pub fn choose_section(self: Pin<&mut Self>, label: &QString) {
        let label = label.to_string();
        self.with(move |t| {
            t.choose_section(&label);
            None
        });
    }

    pub fn search(self: Pin<&mut Self>, words: &QString) {
        let words = words.to_string();
        self.with(move |t| {
            t.set_search(&words);
            None
        });
    }

    pub fn act(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.with(move |t| {
            match key.as_str() {
                crate::tools::MORE => t.more(),
                crate::tools::LIST => t.list(),
                crate::tools::APPLY => t.apply(),
                other => {
                    t.shoulder(other);
                }
            }
            None
        });
    }

    /// At once, not after the event: the focus has already moved, and a later press must find the state it left.
    pub fn keys_focused(self: Pin<&mut Self>, keys: bool) {
        self.change(move |t| {
            t.focus_keys(keys);
            None
        });
    }

    pub fn end_search(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.end_search();
            None
        });
    }

    pub fn apply(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.apply();
            None
        });
    }

    pub fn answer(self: Pin<&mut Self>, index: i32) {
        self.with(move |t| {
            t.answer(index);
            None
        });
    }

    pub fn card_focus(self: Pin<&mut Self>, index: i32) {
        self.with(move |t| {
            t.card_focus(index.max(0) as usize);
            None
        });
    }

    pub fn card_choose(self: Pin<&mut Self>, index: i32) {
        self.with(move |t| t.card_choose(index.max(0) as usize));
    }

    pub fn card_step(self: Pin<&mut Self>, index: i32, by: i32) {
        self.with(move |t| {
            t.card_step(index.max(0) as usize, by);
            None
        });
    }

    pub fn card_back(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.card_back();
            None
        });
    }

    pub fn poll(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.poll();
            None
        });
    }

    pub fn eclipse_choose_filter(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.with(move |t| {
            t.eclipse_choose_filter(&key);
            None
        });
    }

    pub fn eclipse_toggle_view(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.eclipse_toggle_view();
            None
        });
    }

    pub fn eclipse_focus_console(self: Pin<&mut Self>, console: &QString) {
        let console = console.to_string();
        self.with(move |t| {
            t.eclipse_focus_console(&console);
            None
        });
    }

    pub fn eclipse_focus_core(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.with(move |t| {
            t.eclipse_focus_core(&key);
            None
        });
    }

    pub fn eclipse_focus_zone(self: Pin<&mut Self>, zone: &QString) {
        let zone = zone.to_string();
        self.with(move |t| {
            t.eclipse_focus_zone(&zone);
            None
        });
    }

    pub fn eclipse_focus_zone_code(self: Pin<&mut Self>, code: i32) {
        self.with(move |t| {
            t.eclipse_focus_zone_code(code);
            None
        });
    }

    pub fn eclipse_act(self: Pin<&mut Self>, action: &QString, key: &QString) {
        let action = action.to_string();
        let key = key.to_string();
        self.with(move |t| t.eclipse_act(&action, (!key.is_empty()).then_some(key.as_str())));
    }

    pub fn eclipse_act_code(self: Pin<&mut Self>, code: i32, key: &QString) {
        let key = key.to_string();
        self.with(move |t| t.eclipse_act_code(code, (!key.is_empty()).then_some(key.as_str())));
    }

    pub fn eclipse_action_key(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.with(move |t| t.eclipse_action_key(&key));
    }

    pub fn eclipse_navigate(self: Pin<&mut Self>, dir: &QString) {
        let dir = dir.to_string();
        self.with(move |t| t.eclipse_navigate(&dir));
    }

    pub fn eclipse_nav(self: Pin<&mut Self>, code: i32) {
        self.with(move |t| t.eclipse_nav(code));
    }

    pub fn eclipse_set_field(self: Pin<&mut Self>, field: i32, text: &QString) {
        let text = text.to_string();
        self.with(move |t| {
            t.eclipse_set_field(field, &text);
            None
        });
    }

    pub fn typed(self: Pin<&mut Self>, kept: bool, words: &QString) {
        let words = words.to_string();
        self.with(move |t| {
            t.typed(kept, &words);
            None
        });
    }

    pub fn typing_display(&self, words: &QString, secret: bool) -> QString {
        if !secret {
            return words.clone();
        }
        QString::from("\u{2022}".repeat(words.to_string().chars().count()).as_str())
    }

    pub fn add_patch_url(self: Pin<&mut Self>, url: &QUrl) {
        let path = crate::folders::ffi::path_of_url(url).to_string();
        if path.is_empty() {
            self.cancel_patch_file();
            return;
        }
        let host = self.active_file_host.clone();
        self.with(move |t| {
            t.eclipse_file_chosen(&host, Some(&path));
            None
        });
    }

    pub fn add_patch_path(mut self: Pin<&mut Self>, path: &QString) {
        let path = path.to_string();
        put!(self, file_waiting, false, file_waiting_changed);
        if path.is_empty() {
            self.cancel_patch_file();
            return;
        }
        let host = self.active_file_host.clone();
        self.with(move |t| {
            t.eclipse_file_chosen(&host, Some(&path));
            None
        });
    }

    pub fn cancel_patch_file(mut self: Pin<&mut Self>) {
        put!(self, file_waiting, false, file_waiting_changed);
        let host = self.active_file_host.clone();
        self.with(move |t| {
            t.eclipse_file_chosen(&host, None);
            None
        });
    }

    fn take_file_answer(mut self: Pin<&mut Self>) {
        if self.file_catching && self.file_waiting && !self.file_answer.is_empty() {
            let answer = self.file_answer.clone();
            put!(self, file_answer, QString::default(), file_answer_changed);
            self.as_mut().add_patch_path(&answer);
        }
    }
    /// Every property read again from the tool's description.
    fn fill(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().filling = true;
        self.as_mut().put();
        self.as_mut().rust_mut().filling = false;
    }

    fn put(mut self: Pin<&mut Self>) {
        let Some(tool) = self.shown.as_ref() else { return };
        let source = &tool.source;
        let title = QString::from(source.title());
        let facts = text(&Value::Array(source.facts().iter().map(|f| json!({ "words": f.words, "tone": f.tone as i32 })).collect()));
        let sections = source.sections();
        let section = QString::from(sections.get(tool.section()).map(|s| s.1.as_str()).unwrap_or_default());
        let section_labels = list(&sections.into_iter().map(|s| s.1).collect::<Vec<_>>());
        let titles: Vec<&str> = source.columns().iter().map(|c| c.title).collect();
        let columns = text(&Value::Array(
            source
                .columns()
                .iter()
                .enumerate()
                .map(|(at, c)| json!({ "key": format!("c{at}"), "toneKey": format!("t{at}"), "shortKey": if c.gives_way { format!("s{at}") } else { String::new() }, "title": c.title, "fill": c.fill, "least": c.least, "trailing": c.trailing }))
                .collect(),
        ));
        let rows = text(&Value::Array(
            tool.rows()
                .iter()
                .map(|item| {
                    let heard: Vec<String> = item.cells.iter().zip(&titles).map(|(c, t)| format!("{t}: {}", c.words)).collect();
                    let mut row = json!({ "key": item.key, "name": heard.join(", ") });
                    for (at, cell) in item.cells.iter().enumerate() {
                        row[format!("c{at}")] = json!(cell.words);
                        row[format!("t{at}")] = json!(cell.tone as i32);
                        row[format!("s{at}")] = json!(cell.short.as_deref().unwrap_or(&cell.words));
                    }
                    row
                })
                .collect(),
        ));
        let current = tool.focus().map_or(-1, |at| at as i32);
        let search_text = QString::from(tool.search());
        let searching = tool.searching();
        let search_keys = tool.search_keys();
        let action_lines = QString::from(tool.action_lines().as_str());
        let pane = tool.pane();
        let sentences = text(&Value::Array(pane.sentences.iter().map(|s| json!({ "words": s.words, "tone": s.tone as i32 })).collect()));
        let bar = tool.bar();
        let help = text(&Value::Array(
            tool.help()
                .iter()
                .map(|(button, label, _)| json!({ "button": button.index() as i32, "label": label, "pair": crate::help::pair_of(*button).map_or(-1, |b| b.index() as i32) }))
                .collect(),
        ));
        let card = tool.card();
        let (card_title, card_breadcrumb, card_rows, card_current, pane_lines, pane_muted, pane_status, pane_status_ok, position_line) = match &card {
            Some((title, breadcrumb, rows, at)) => {
                let shown: Vec<Value> = rows
                    .iter()
                    .map(|r| json!({ "key": r.key, "label": r.label, "value": r.value, "steps": r.steps, "opens": r.opens, "sectionEnd": r.section_end, "dimmed": false }))
                    .collect();
                let pane = rows.get(*at).map(|r| &r.pane);
                let lines = pane.map(|p| p.lines.as_slice()).unwrap_or(&[]);
                (
                    QString::from(title.as_str()),
                    QString::from(breadcrumb.as_str()),
                    text(&Value::Array(shown)),
                    *at as i32,
                    list(&lines.iter().map(|l| l.0.clone()).collect::<Vec<_>>()),
                    list(&lines.iter().map(|l| l.1.clone()).collect::<Vec<_>>()),
                    QString::from(pane.map(|p| p.status.as_str()).unwrap_or_default()),
                    pane.is_some_and(|p| p.status_ok),
                    QString::from(crate::words::position_line(*at, rows.len()).as_str()),
                )
            }
            // With no card the focused row is none, so a card's first row is a change the card's list follows.
            None => (QString::default(), QString::default(), QString::from("[]"), -1, QStringList::default(), QStringList::default(), QString::default(), false, QString::default()),
        };
        let (detail_label, detail_value) = tool
            .card_detail_pane()
            .map_or_else(|| (QString::default(), QString::default()), |(l, v)| (QString::from(l.as_str()), QString::from(v.as_str())));
        let eclipse_view = tool.eclipse_view();
        let eclipse_cores = QString::from(eclipse_view.as_ref().map_or_else(|| "{}".to_owned(), ToString::to_string).as_str());
        let eclipse_help = QString::from(
            eclipse_view
                .as_ref()
                .and_then(|v| v.get("footerHelp"))
                .map_or_else(|| "[]".to_owned(), ToString::to_string)
                .as_str(),
        );
        let eclipse_screen = if !self.eclipse { 0 } else if self.tool == Shown::Cores { 1 } else { source.eclipse_screen_code() };
        let split = split_eclipse_view(eclipse_screen, eclipse_view.as_ref());
        let question = tool.question().cloned();
        let prompt = tool.typing();
        let source_problem = tool.problem();
        let busy = source.running();
        let changed_library = self.busy && !busy && source.changes_library();
        let apply_enabled = tool.can_apply();
        put!(self, title, title, title_changed);
        put!(self, facts, facts, facts_changed);
        put!(self, sections, section_labels, sections_changed);
        put!(self, section, section, section_changed);
        put!(self, columns, columns, columns_changed);
        put!(self, rows, rows, rows_changed);
        put!(self, current, current, current_changed);
        put!(self, search_text, search_text, search_text_changed);
        let typed = self.searching && !searching;
        let opened = !self.searching && searching;
        put!(self, searching, searching, searching_changed);
        put!(self, search_keys, search_keys, search_keys_changed);
        put!(self, action_lines, action_lines, action_lines_changed);
        put!(self, pane_title, QString::from(pane.title.as_str()), pane_title_changed);
        put!(self, pane_caption, QString::from(pane.caption.as_str()), pane_caption_changed);
        put!(self, sentences, sentences, sentences_changed);
        put!(self, summary, QString::from(bar.line.words.as_str()), summary_changed);
        put!(self, summary_tone, bar.line.tone as i32, summary_tone_changed);
        put!(self, progress, bar.progress.unwrap_or(-1.0), progress_changed);
        put!(self, apply_enabled, apply_enabled, apply_enabled_changed);
        put!(self, meter, bar.meter, meter_changed);
        put!(self, meter_words, QString::from(bar.meter_words.as_str()), meter_words_changed);
        put!(self, help, help, help_changed);
        put!(self, card_title, card_title, card_title_changed);
        put!(self, card_breadcrumb, card_breadcrumb, card_breadcrumb_changed);
        put!(self, card_rows, card_rows, card_rows_changed);
        put!(self, card_current, card_current, card_current_changed);
        put!(self, card_pane_lines, pane_lines, card_pane_lines_changed);
        put!(self, card_pane_muted, pane_muted, card_pane_muted_changed);
        put!(self, card_pane_status, pane_status, card_pane_status_changed);
        put!(self, card_pane_status_ok, pane_status_ok, card_pane_status_ok_changed);
        put!(self, card_position_line, position_line, card_position_line_changed);
        put!(self, card_detail_label, detail_label, card_detail_label_changed);
        put!(self, card_detail_value, detail_value, card_detail_value_changed);
        put!(self, eclipse_cores, eclipse_cores, eclipse_cores_changed);
        put!(self, eclipse_help, eclipse_help, eclipse_help_changed);
        put!(self, eclipse_screen, eclipse_screen, eclipse_screen_changed);
        if self.eclipse_state_json != split.state_json {
            let next_state = crate::eclipse_list_model::json_to_variant(&split.state_json);
            self.as_mut().rust_mut().eclipse_state_json = split.state_json;
            self.as_mut().rust_mut().eclipse_state = next_state;
            self.as_mut().eclipse_state_changed();
        }
        let next_rows = QString::from(split.rows_json.as_str());
        let next_aux = QString::from(split.aux_rows_json.as_str());
        let rows_changed = self.eclipse_rows_json != next_rows;
        let aux_changed = self.eclipse_aux_rows_json != next_aux;
        put!(self, eclipse_rows_json, next_rows, eclipse_rows_json_changed);
        put!(self, eclipse_aux_rows_json, next_aux, eclipse_aux_rows_json_changed);
        put!(self, eclipse_focused_index, split.focused_index, eclipse_focused_index_changed);
        if rows_changed && self.eclipse_focused_index == split.focused_index {
            self.as_mut().eclipse_focused_index_changed();
        }
        put!(self, eclipse_focused_zone, split.focused_zone, eclipse_focused_zone_changed);
        put!(self, eclipse_filter_index, split.filter_index, eclipse_filter_index_changed);
        put!(self, eclipse_aux_index, split.aux_index, eclipse_aux_index_changed);
        if aux_changed && self.eclipse_aux_index == split.aux_index {
            self.as_mut().eclipse_aux_index_changed();
        }
        put!(self, eclipse_focused_key, QString::from(split.focused_key.as_str()), eclipse_focused_key_changed);
        put!(self, eclipse_counter, QString::from(split.counter.as_str()), eclipse_counter_changed);
        let closed = self.card_open && card.is_none();
        put!(self, card_open, card.is_some(), card_open_changed);
        if let Some(err) = source_problem {
            self.as_mut().rust_mut().source_problem_shown = true;
            put!(self, problem, QString::from(err.as_str()), problem_changed);
        } else if self.source_problem_shown {
            self.as_mut().rust_mut().source_problem_shown = false;
            put!(self, problem, QString::default(), problem_changed);
        }
        let closed_typing = self.typing && prompt.is_none();
        match prompt {
            Some((title, sub, secret)) => {
                put!(self, typing_title, QString::from(title.as_str()), typing_title_changed);
                put!(self, typing_prompt, QString::from(sub.as_str()), typing_prompt_changed);
                put!(self, typing_secret, secret, typing_secret_changed);
                put!(self, typing, true, typing_changed);
            }
            None => put!(self, typing, false, typing_changed),
        }
        let closed_asking = self.asking && question.is_none();
        match &question {
            Some(q) => {
                put!(self, question_title, QString::from(q.title.as_str()), question_title_changed);
                put!(self, question_sentences, list(&q.sentences), question_sentences_changed);
                put!(self, question_caption, QString::from(q.caption.as_str()), question_caption_changed);
                put!(self, question_choices, list(&q.choices), question_choices_changed);
                put!(self, question_back, crate::question::back_index(&q), question_back_changed);
                put!(self, asking, true, asking_changed);
            }
            None => put!(self, asking, false, asking_changed),
        }
        // A card or question closed leaves the focus back with the list/grid.
        if ((closed || closed_asking || closed_typing) && card.is_none() && question.is_none() && !self.typing && !search_keys) || typed {
            self.as_mut().list_focused();
        }
        if opened {
            self.as_mut().search_opened();
        }
        put!(self, busy, busy, busy_changed);
        if changed_library {
            self.as_mut().library_changed();
        }
    }
}

struct SplitEclipseView {
    state_json: String,
    rows_json: String,
    aux_rows_json: String,
    focused_index: i32,
    focused_zone: i32,
    filter_index: i32,
    aux_index: i32,
    focused_key: String,
    counter: String,
}

impl Default for SplitEclipseView {
    fn default() -> Self {
        SplitEclipseView {
            state_json: "{}".to_owned(),
            rows_json: "[]".to_owned(),
            aux_rows_json: "[]".to_owned(),
            focused_index: -1,
            focused_zone: 0,
            filter_index: 0,
            aux_index: -1,
            focused_key: String::new(),
            counter: String::new(),
        }
    }
}

fn take_i32(map: &mut serde_json::Map<String, Value>, key: &str, fallback: i32) -> i32 {
    map.remove(key).and_then(|v| v.as_i64()).map_or(fallback, |n| n as i32)
}

fn take_str(map: &mut serde_json::Map<String, Value>, key: &str) -> String {
    map.remove(key).and_then(|v| match v { Value::String(s) => Some(s), _ => None }).unwrap_or_default()
}

fn strip_focused_rows(val: Option<Value>) -> Vec<Value> {
    let Some(Value::Array(mut arr)) = val else { return Vec::new() };
    for item in &mut arr {
        if let Value::Object(ref mut obj) = item {
            obj.remove("focused");
        }
    }
    arr
}

fn split_eclipse_view(screen: i32, view: Option<&Value>) -> SplitEclipseView {
    let mut out = SplitEclipseView::default();
    let Some(Value::Object(src)) = view else { return out };
    let mut map = src.clone();
    map.remove("footerHelp");

    match screen {
        1 => {
            let cards = map.remove("cards").unwrap_or_else(|| json!([]));
            out.rows_json = cards.to_string();
            out.focused_index = take_i32(&mut map, "focusedConsoleIndex", -1);
            out.focused_zone = take_i32(&mut map, "focusZoneCode", 1);
            out.filter_index = take_i32(&mut map, "focusedTopIndex", 0);
            out.focused_key = take_str(&mut map, "focusedAsideKey");
            map.remove("focusZone");
            map.remove("focusedConsole");
            map.remove("focusedAsideIndex");
            map.remove("asideKeys");
            let empty_installed = map.get("labels").and_then(|l| l.get("emptyInstalled")).and_then(Value::as_str).unwrap_or_default().to_owned();
            let mut aux_rows: Vec<Value> = Vec::new();
            if let Some(Value::Object(ref mut aside)) = map.get_mut("aside") {
                out.counter = take_str(aside, "footerSummary");
                let inst_h = take_str(aside, "installedHeading");
                let avail_h = take_str(aside, "availableHeading");
                let note = take_str(aside, "note");
                let installed = match aside.remove("installed") { Some(Value::Array(a)) => a, _ => Vec::new() };
                let available = match aside.remove("available") { Some(Value::Array(a)) => a, _ => Vec::new() };
                if !inst_h.is_empty() {
                    aux_rows.push(json!({ "kind": 0, "text": inst_h, "objectName": "asideInstalledHeading", "first": true }));
                }
                if installed.is_empty() && !empty_installed.is_empty() {
                    aux_rows.push(json!({ "kind": 1, "text": empty_installed }));
                }
                for (i, mut row) in installed.into_iter().enumerate() {
                    if let Value::Object(ref mut obj) = row {
                        let key_match = obj.get("key").and_then(Value::as_str) == Some(out.focused_key.as_str());
                        obj.insert("kind".into(), json!(2));
                        obj.insert("coreIndex".into(), json!(i));
                        obj.insert("objectName".into(), json!(format!("asideCore.{i}")));
                        if out.focused_zone == 2 && key_match {
                            out.aux_index = aux_rows.len() as i32;
                        }
                    }
                    aux_rows.push(row);
                }
                if !avail_h.is_empty() {
                    aux_rows.push(json!({ "kind": 0, "text": avail_h, "objectName": "asideAvailableHeading", "first": false }));
                }
                for (i, mut row) in available.into_iter().enumerate() {
                    if let Value::Object(ref mut obj) = row {
                        let key_match = obj.get("key").and_then(Value::as_str) == Some(out.focused_key.as_str());
                        obj.insert("kind".into(), json!(3));
                        obj.insert("availIndex".into(), json!(i));
                        obj.insert("objectName".into(), json!(format!("asideAvail.{i}")));
                        if out.focused_zone == 2 && key_match {
                            out.aux_index = aux_rows.len() as i32;
                        }
                    }
                    aux_rows.push(row);
                }
                if !note.is_empty() {
                    aux_rows.push(json!({ "kind": 4, "text": note, "objectName": "asideNote" }));
                }
            }
            out.aux_rows_json = Value::Array(aux_rows).to_string();
            out.state_json = Value::Object(map).to_string();
        }
        2..=4 | 9 => {
            let rows = strip_focused_rows(map.remove("rows"));
            out.rows_json = Value::Array(rows).to_string();
            out.focused_index = take_i32(&mut map, "focusedIndex", -1);
            out.focused_zone = take_i32(&mut map, "focusedZone", 1);
            out.filter_index = take_i32(&mut map, "focusedFilterIndex", 0);
            out.aux_index = take_i32(&mut map, "focusedToggleIndex", 0);
            out.focused_key = take_str(&mut map, "focusedAsideKey");
            out.counter = take_str(&mut map, "counter");
            out.state_json = Value::Object(map).to_string();
        }
        5 => {
            let rows = strip_focused_rows(map.remove("rows"));
            out.focused_index = take_i32(&mut map, "focusedIndex", -1);
            out.focused_zone = take_i32(&mut map, "focusZone", 1);
            out.counter = take_str(&mut map, "positionText");
            if out.focused_index >= 0 {
                if let Some(row) = rows.get(out.focused_index as usize) {
                    out.focused_key = row.get("key").and_then(Value::as_str).unwrap_or_default().to_owned();
                }
            }
            out.rows_json = Value::Array(rows).to_string();
            out.state_json = Value::Object(map).to_string();
        }
        8 => {
            let orig_idx = take_i32(&mut map, "focusedOrigIndex", -1);
            map.remove("focusedVisualIndex");
            map.remove("focusedRowY");
            out.focused_zone = take_i32(&mut map, "zoneCode", 3);
            out.aux_index = take_i32(&mut map, "browseCursor", 0);
            out.counter = take_str(&mut map, "positionCounter");
            out.focused_key = if orig_idx >= 0 { orig_idx.to_string() } else { String::new() };
            map.remove("masterFocused");
            if let Some(Value::Object(ref mut db)) = map.get_mut("dbCard") {
                db.remove("browseFocused");
                db.remove("updateFocused");
                db.remove("pruneFocused");
            }
            if let Some(Value::Object(ref mut add)) = map.get_mut("addCard") {
                add.remove("focused");
            }
            let groups = match map.remove("groups") { Some(Value::Array(a)) => a, _ => Vec::new() };
            let mut flat_rows: Vec<Value> = Vec::new();
            for (gi, g) in groups.into_iter().enumerate() {
                if let Value::Object(mut gobj) = g {
                    let title = gobj.remove("title").unwrap_or_else(|| json!(""));
                    let object_name = gobj.remove("objectName").unwrap_or_else(|| json!(""));
                    flat_rows.push(json!({ "kind": 0, "title": title, "objectName": object_name, "first": gi == 0 }));
                    for mut row in strip_focused_rows(gobj.remove("rows")) {
                        if let Value::Object(ref mut robj) = row {
                            robj.insert("kind".into(), json!(1));
                            if robj.get("origIndex").and_then(Value::as_i64) == Some(i64::from(orig_idx)) {
                                out.focused_index = flat_rows.len() as i32;
                            }
                        }
                        flat_rows.push(row);
                    }
                }
            }
            out.rows_json = Value::Array(flat_rows).to_string();
            out.aux_rows_json = Value::Array(strip_focused_rows(map.remove("browseRows"))).to_string();
            out.state_json = Value::Object(map).to_string();
        }
        _ => {}
    }
    out
}
