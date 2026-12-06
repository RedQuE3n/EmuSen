//! The tool screen as plain data (EmuSen_Interface.md §15.2–15.6, §16; EmuSen_Qt.md §1.2.2): what `ToolModel` puts on
//! the kit's `ToolScreen` for any tool, the `Source` each tool implements, and `Tool`, which holds what every tool's
//! screen holds the same way (the section, the filter, the sort, the search, the focus, the marks, the open card and
//! the question). Cores is one source; `jobs` another, the tools that are lists of the platform library's jobs; `scraper`
//! the third, the Scraper's runs; `cheats` the cheat database and the library's games it has files for.
//! No Qt here.

pub mod cheats;
pub mod cheats_eclipse;
pub mod cores;
pub mod jobs;
pub mod library_eclipse;
pub mod packages_eclipse;
pub mod scraper;
pub mod scraper_eclipse;

#[path = "common/eclipse.rs"]
mod eclipse;
#[path = "common/screen.rs"]
mod screen;

pub(crate) use eclipse::{
    eclipse_aside_line, eclipse_columns, eclipse_console_lookup, eclipse_detail_pane,
    eclipse_filter, eclipse_format_size, eclipse_help_entry, eclipse_move_row, eclipse_row,
    eclipse_step_filter, eclipse_step_row_up, eclipse_table_help, eclipse_trail,
};
pub use screen::{
    plan_question, Asked, Card, Entry, Tool, APPLY, APPLY_LABEL, FILTER, LIST, MORE, SEARCH,
    SEARCH_HINT, SORT,
};

use crate::card::Row as CardRow;
use crate::question::Question;

/// The colour words take by what they say: the kit's `Tones`, in its order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Text,
    Muted,
    Strong,
    Accent,
    Success,
    Attention,
    Error,
}

/// Words and their tone: a header's fact, a pane's sentence, a cell; a cell of a column that gives way has short words
/// too, shown where its whole ones do not fit (EmuSen_Kit.md §7.106).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub words: String,
    pub tone: Tone,
    pub short: Option<String>,
}

impl Words {
    pub fn new(words: impl Into<String>, tone: Tone) -> Words {
        Words { words: words.into(), tone, short: None }
    }

    /// A cell's whole words and the short words that stand for them where they do not fit.
    pub fn giving_way(words: impl Into<String>, short: impl Into<String>) -> Words {
        Words { short: Some(short.into()), ..Words::text(words) }
    }

    pub fn text(words: impl Into<String>) -> Words {
        Words::new(words, Tone::Text)
    }
}

/// A column of the list: its title as a reader hears it, a fill's weight (0 for its words' width), its least width in
/// design units, whether its words stand at its right, and whether it gives way first, its cells' short words shown
/// where their whole ones do not fit (EmuSen_Kit.md §7.106).
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub title: &'static str,
    pub fill: f64,
    pub least: f64,
    pub trailing: bool,
    pub gives_way: bool,
}

/// One row of a source: its key across refreshes, a cell for each column, the sections and filters it is listed under
/// besides All, the words a search finds it by, and its value for each sort after the source's own order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub key: String,
    pub cells: Vec<Words>,
    pub sections: Vec<String>,
    pub filters: Vec<String>,
    pub search: String,
    pub sorts: Vec<String>,
}

/// A mark a row can be given, by its key and the word the plan says it with (`install`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub key: String,
    pub label: String,
}

/// The apply bar: its line and its tone, the share done while a job runs (none when nothing runs), and the space meter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bar {
    pub line: Words,
    pub progress: Option<f64>,
    pub meter: f64,
    pub meter_words: String,
}

/// The pane beside the list: the focused row's title, its caption, and its sentences.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pane {
    pub title: String,
    pub caption: String,
    pub sentences: Vec<Words>,
}

/// A row's one action on A, named in the help bar (`Install…`), by its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub key: String,
    pub label: String,
}

impl Action {
    pub fn new(key: &str, label: &str) -> Action {
        Action { key: key.to_owned(), label: label.to_owned() }
    }
}

/// Host action keys for native Open/Save file dialogs driven by Eclipse tools.
pub const CHOOSE_PATCH_FILE: &str = crate::tools::packages_eclipse::CHOOSE_PATCH_FILE;
pub const CHEATS_LOAD_CHT_FILE: &str = "cheats:loadChtFile";
pub const CHEATS_SAVE_CHT_FILE: &str = "cheats:saveChtFile";

/// Descriptor for a native Open or Save file dialog requested by an Eclipse tool.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileDialogSpec {
    pub title: String,
    pub folder: String,
    pub filters: Vec<String>,
    pub save_mode: bool,
    pub default_suffix: String,
}

/// What a source's action asks of the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Nothing more than the source's own change, which the next view shows.
    Done,
    /// A question, answered to the source by the key it gave.
    Ask(Question, String),
    /// The row marked with the mark of this key; with `true` the plan is asked at once.
    Mark(String, bool),
    /// The row's mark taken away.
    Unmark,
    /// A page of rows turned to in the open card, under a title.
    Page(String, Vec<CardRow>),
    /// A destination of the host's by its key (a console's settings, the firmware page), which this screen does not hold.
    Host(String),
}

/// One tool's content: its rows, words and actions. Everything a source returns is plain data; `Tool` asks for it again
/// after each change, so a source holds only its own facts.
pub trait Source {
    /// The header's title and the word the shoulders step by (`Console`).
    fn title(&self) -> &str;
    fn section_word(&self) -> &str;
    fn columns(&self) -> Vec<Column>;
    /// Every row in the source's own order.
    fn items(&self) -> Vec<Item>;
    /// The strip's sections, All first, by key and label; All alone for a tool with none of its own.
    fn sections(&self) -> Vec<(String, String)> {
        vec![("all".to_owned(), "All".to_owned())]
    }
    /// The List card's filters and sorts, by key and label, All and the source's own order first; those alone by default.
    fn filters(&self) -> Vec<(String, String)> {
        vec![("all".to_owned(), "All".to_owned())]
    }
    fn sorts(&self) -> Vec<(String, String)> {
        vec![("own".to_owned(), "Tool's order".to_owned())]
    }
    /// The header's facts; none by default.
    fn facts(&self) -> Vec<Words> {
        Vec::new()
    }
    /// The pane for the focused row, or the overview with none; `section` is the strip's key.
    fn pane(&self, key: Option<&str>) -> Pane;
    /// The bar with nothing marked: a job's progress, the last outcome, or none.
    fn bar(&self) -> Bar;
    /// A row's one action on A; none leaves A idle.
    fn action(&self, key: &str) -> Option<Action>;
    /// The rows of a row's page under X, each where it applies.
    fn page(&self, key: &str, marked: Option<&Mark>) -> Vec<CardRow>;
    /// The List card's own rows after Search, Filter and Sort; none by default.
    fn list_rows(&self) -> Vec<CardRow> {
        Vec::new()
    }
    /// A row's marks; none by default, for a tool whose rows are not marked and planned.
    fn marks_for(&self, _key: &str) -> Vec<Mark> {
        Vec::new()
    }
    /// The bar's line and the plan's question for the marked rows, by key; a tool with no marks has neither to say.
    fn summary(&self, _marked: &[(String, Mark)]) -> String {
        String::new()
    }
    fn plan(&self, _marked: &[(String, Mark)]) -> Question {
        plan_question(self.title(), &[])
    }
    /// The marked rows' jobs started, once the plan is answered Yes; nothing by default.
    fn apply(&mut self, _marked: &[(String, Mark)]) {}
    /// An action by its key, on a row (A, a page's row) or on none (the List card's rows); `section` is the strip's key.
    fn act(&mut self, action: &str, key: Option<&str>, section: &str) -> Effect;
    /// A question the source asked, answered: `yes` for the answer that does the thing.
    fn answer(&mut self, asked: &str, yes: bool);
    /// Read everything anew, as the screen opens.
    fn refresh(&mut self);
    /// A running job's events taken; true when anything changed, so the view is read again.
    fn poll(&mut self) -> bool;
    /// Whether a job runs, so no row offers an action and no plan is made.
    fn running(&self) -> bool;
    /// The row a run or an approval acted on, to be focused when the list is shown afresh; taken once.
    fn acted_on(&mut self) -> Option<String>;
    /// A row of a row's page stepped by Left or Right (or A, by one): the page's rows again, none where it does not step.
    fn step(&mut self, _key: &str, _item: &str, _by: i32) -> Option<Vec<CardRow>> {
        None
    }
    /// A row's action on A while a job runs (Stop on the running job's row); none by default.
    fn running_action(&self, _key: &str) -> Option<Action> {
        None
    }
    /// Whether rows are marked and applied as a plan; a tool whose rows each start at once has no Apply.
    fn plans(&self) -> bool {
        true
    }
    /// Whether a run's end leaves the library changed, so the library is read again.
    fn changes_library(&self) -> bool {
        false
    }
    /// Enables Eclipse styling and board projection where supported.
    fn set_eclipse(&mut self, _eclipse: bool) {}
    /// Optional console game-count map (`console -> count`).
    fn set_console_counts(&mut self, _counts: std::collections::HashMap<String, usize>) {}
    /// Optional Eclipse card breadcrumb override for a page's key.
    fn card_breadcrumb(&self, _key: &str) -> Option<String> {
        None
    }
    /// Optional Eclipse label/value pair for `#73` Details pane rendering.
    fn card_detail_pane(&self, _rows: &[CardRow], _at: usize) -> Option<(String, String)> {
        None
    }
    /// Serialized `#10` Eclipse board projection JSON when Eclipse mode is active.
    fn eclipse_view(&self) -> Option<serde_json::Value> {
        None
    }
    fn eclipse_choose_filter(&mut self, _key: &str) {}
    fn eclipse_toggle_view(&mut self) {}
    /// Optional Reference-UI text prompt (`(title, prompt, secret)`) and submitted result handler.
    fn typing_prompt(&self) -> Option<(String, String, bool)> {
        None
    }
    fn submit_typed(&mut self, _kept: bool, _text: &str) {}
    fn problem(&self) -> Option<String> {
        None
    }
    fn eclipse_focus_console(&mut self, _console: &str) {}
    fn eclipse_focus_core(&mut self, _key: &str) {}
    fn eclipse_focus_zone(&mut self, _zone: &str) {}
    fn eclipse_focus_zone_code(&mut self, _code: i32) {}
    fn eclipse_act(&mut self, _action: &str, _key: Option<&str>) -> Effect {
        Effect::Done
    }
    fn eclipse_act_code(&mut self, _code: i32, _key: Option<&str>) -> Effect {
        Effect::Done
    }
    fn eclipse_action_key(&mut self, _key: &str) -> Effect {
        Effect::Done
    }
    fn eclipse_navigate(&mut self, _dir: &str) -> Effect {
        Effect::Done
    }
    fn eclipse_nav(&mut self, _code: i32) -> Effect {
        Effect::Done
    }
    /// Eclipse search text update from the docked keyboard.
    fn set_eclipse_search(&mut self, _words: &str) {}
    /// Returns true once when a synchronous Eclipse edit changed games.db.
    fn take_library_changed(&mut self) -> bool {
        false
    }
    /// Sets the requested game, running session game, and master switch for `#21` Cheats.
    fn eclipse_set_cheats_target(&mut self, _game: &str, _session_game: &str, _master_on: bool) {}
    /// Sets `#21` Cheats target state without kicking off a refresh (used right before an explicit refresh).
    fn eclipse_set_cheats_target_no_refresh(&mut self, game: &str, session_game: &str, master_on: bool) {
        self.eclipse_set_cheats_target(game, session_game, master_on);
    }
    /// Updates an interactive form text field inside an Eclipse overlay.
    fn eclipse_set_field(&mut self, _field: i32, _text: &str) {}
    /// Returns the modified game's path once when Eclipse Cheats saves changes.
    fn take_cheats_changed(&mut self) -> Option<String> {
        None
    }
    /// Returns the new master cheat state once when toggled on Eclipse Cheats.
    fn take_master_changed(&mut self) -> Option<bool> {
        None
    }
    /// Eclipse screen selector (0=none, 1=cores, 2=scraper, 3=scrapeStatus, 4=libraryManager, 5=pkgLib, 6=pkgLayers, 7=pkgPage, 8=cheats).
    fn eclipse_screen_code(&self) -> i32 {
        0
    }
    /// Optional custom action_lines for Eclipse screens whose Frame routes extra pad buttons.
    fn eclipse_action_lines(&self) -> Option<String> {
        None
    }
    /// Delivers a chosen file path (or cancellation) to Eclipse screens that asked for one.
    fn eclipse_patch_chosen(&mut self, _path: Option<&str>) {}
    /// Optional start folder and name filters for the Eclipse patch file dialog.
    fn eclipse_patch_dialog(&self) -> Option<(String, Vec<String>)> {
        None
    }
    /// Generalized file dialog descriptor for Eclipse tools (defaults to the patch dialog).
    fn eclipse_file_dialog(&self, _host_action: &str) -> Option<FileDialogSpec> {
        self.eclipse_patch_dialog().map(|(folder, filters)| FileDialogSpec {
            title: "Choose a patch file".to_owned(),
            folder,
            filters,
            save_mode: false,
            default_suffix: String::new(),
        })
    }
    /// Generalized chosen-file callback for Eclipse tools (defaults to the patch callback).
    fn eclipse_file_chosen(&mut self, _host_action: &str, path: Option<&str>) {
        self.eclipse_patch_chosen(path);
    }
    /// Takes a queued confirmation question raised by an asynchronous worker on poll.
    fn take_pending_question(&mut self) -> Option<(Question, String)> {
        None
    }
}

/// A source chosen while the program runs, as `ToolModel` holds one.
impl Source for Box<dyn Source> {
    fn title(&self) -> &str {
        (**self).title()
    }
    fn section_word(&self) -> &str {
        (**self).section_word()
    }
    fn columns(&self) -> Vec<Column> {
        (**self).columns()
    }
    fn items(&self) -> Vec<Item> {
        (**self).items()
    }
    fn sections(&self) -> Vec<(String, String)> {
        (**self).sections()
    }
    fn filters(&self) -> Vec<(String, String)> {
        (**self).filters()
    }
    fn sorts(&self) -> Vec<(String, String)> {
        (**self).sorts()
    }
    fn facts(&self) -> Vec<Words> {
        (**self).facts()
    }
    fn pane(&self, key: Option<&str>) -> Pane {
        (**self).pane(key)
    }
    fn bar(&self) -> Bar {
        (**self).bar()
    }
    fn action(&self, key: &str) -> Option<Action> {
        (**self).action(key)
    }
    fn page(&self, key: &str, marked: Option<&Mark>) -> Vec<CardRow> {
        (**self).page(key, marked)
    }
    fn list_rows(&self) -> Vec<CardRow> {
        (**self).list_rows()
    }
    fn marks_for(&self, key: &str) -> Vec<Mark> {
        (**self).marks_for(key)
    }
    fn summary(&self, marked: &[(String, Mark)]) -> String {
        (**self).summary(marked)
    }
    fn plan(&self, marked: &[(String, Mark)]) -> Question {
        (**self).plan(marked)
    }
    fn apply(&mut self, marked: &[(String, Mark)]) {
        (**self).apply(marked)
    }
    fn act(&mut self, action: &str, key: Option<&str>, section: &str) -> Effect {
        (**self).act(action, key, section)
    }
    fn answer(&mut self, asked: &str, yes: bool) {
        (**self).answer(asked, yes)
    }
    fn refresh(&mut self) {
        (**self).refresh()
    }
    fn poll(&mut self) -> bool {
        (**self).poll()
    }
    fn running(&self) -> bool {
        (**self).running()
    }
    fn acted_on(&mut self) -> Option<String> {
        (**self).acted_on()
    }
    fn step(&mut self, key: &str, item: &str, by: i32) -> Option<Vec<CardRow>> {
        (**self).step(key, item, by)
    }
    fn running_action(&self, key: &str) -> Option<Action> {
        (**self).running_action(key)
    }
    fn plans(&self) -> bool {
        (**self).plans()
    }
    fn changes_library(&self) -> bool {
        (**self).changes_library()
    }
    fn typing_prompt(&self) -> Option<(String, String, bool)> {
        (**self).typing_prompt()
    }
    fn submit_typed(&mut self, kept: bool, text: &str) {
        (**self).submit_typed(kept, text);
    }
    fn problem(&self) -> Option<String> {
        (**self).problem()
    }
    fn set_eclipse(&mut self, eclipse: bool) {
        (**self).set_eclipse(eclipse)
    }
    fn set_console_counts(&mut self, counts: std::collections::HashMap<String, usize>) {
        (**self).set_console_counts(counts)
    }
    fn card_breadcrumb(&self, key: &str) -> Option<String> {
        (**self).card_breadcrumb(key)
    }
    fn card_detail_pane(&self, rows: &[CardRow], at: usize) -> Option<(String, String)> {
        (**self).card_detail_pane(rows, at)
    }
    fn eclipse_view(&self) -> Option<serde_json::Value> {
        (**self).eclipse_view()
    }
    fn eclipse_choose_filter(&mut self, key: &str) {
        (**self).eclipse_choose_filter(key)
    }
    fn eclipse_toggle_view(&mut self) {
        (**self).eclipse_toggle_view()
    }
    fn eclipse_focus_console(&mut self, console: &str) {
        (**self).eclipse_focus_console(console)
    }
    fn eclipse_focus_core(&mut self, key: &str) {
        (**self).eclipse_focus_core(key)
    }
    fn eclipse_focus_zone(&mut self, zone: &str) {
        (**self).eclipse_focus_zone(zone)
    }
    fn eclipse_focus_zone_code(&mut self, code: i32) {
        (**self).eclipse_focus_zone_code(code)
    }
    fn eclipse_act(&mut self, action: &str, key: Option<&str>) -> Effect {
        (**self).eclipse_act(action, key)
    }
    fn eclipse_act_code(&mut self, code: i32, key: Option<&str>) -> Effect {
        (**self).eclipse_act_code(code, key)
    }
    fn eclipse_action_key(&mut self, key: &str) -> Effect {
        (**self).eclipse_action_key(key)
    }
    fn eclipse_navigate(&mut self, dir: &str) -> Effect {
        (**self).eclipse_navigate(dir)
    }
    fn eclipse_nav(&mut self, code: i32) -> Effect {
        (**self).eclipse_nav(code)
    }
    fn set_eclipse_search(&mut self, words: &str) {
        (**self).set_eclipse_search(words)
    }
    fn take_library_changed(&mut self) -> bool {
        (**self).take_library_changed()
    }
    fn eclipse_set_cheats_target(&mut self, game: &str, session_game: &str, master_on: bool) {
        (**self).eclipse_set_cheats_target(game, session_game, master_on)
    }
    fn eclipse_set_cheats_target_no_refresh(&mut self, game: &str, session_game: &str, master_on: bool) {
        (**self).eclipse_set_cheats_target_no_refresh(game, session_game, master_on)
    }
    fn eclipse_set_field(&mut self, field: i32, text: &str) {
        (**self).eclipse_set_field(field, text)
    }
    fn take_cheats_changed(&mut self) -> Option<String> {
        (**self).take_cheats_changed()
    }
    fn take_master_changed(&mut self) -> Option<bool> {
        (**self).take_master_changed()
    }
    fn eclipse_screen_code(&self) -> i32 {
        (**self).eclipse_screen_code()
    }
    fn eclipse_action_lines(&self) -> Option<String> {
        (**self).eclipse_action_lines()
    }
    fn eclipse_patch_chosen(&mut self, path: Option<&str>) {
        (**self).eclipse_patch_chosen(path)
    }
    fn eclipse_patch_dialog(&self) -> Option<(String, Vec<String>)> {
        (**self).eclipse_patch_dialog()
    }
    fn eclipse_file_dialog(&self, host_action: &str) -> Option<FileDialogSpec> {
        (**self).eclipse_file_dialog(host_action)
    }
    fn eclipse_file_chosen(&mut self, host_action: &str, path: Option<&str>) {
        (**self).eclipse_file_chosen(host_action, path)
    }
    fn take_pending_question(&mut self) -> Option<(Question, String)> {
        (**self).take_pending_question()
    }
}
