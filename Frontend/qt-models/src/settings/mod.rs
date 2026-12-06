//! The Settings screen as plain data (EmuSen_Qt.md §7.7, EmuSen_Interface.md §2.7): the six sections and their pages, each row from the screen's description (`data/settings_screen.json`) and, for a key's row, Galaxia's settings rows (EmuSen_Galaxia.md §3.15), the one path a core's `settings_schema` rows take too. No row is written in code: the description says where a row stands and what a door opens, the rows say a key's words and values, and the models hold what is chosen. Tested without Qt over a fake source.

mod consoles_applied;
mod navigation;
mod pane;
mod rows_actions;

pub use consoles_applied::{guide_chords_on, unread_deadzone, unread_keyboard_player};

use crate::consoles::{self, Console, ConsoleRead};
use crate::tools::Tone;
use crate::display::{self, Edge};
use crate::{cards, firmware, schema, words};
use emusen_kit_core::glyph::PadFamily;
use emusen_kit_core::settings::RowKind;
use emusen_qt_endymion::game::PadSettings;
use emusen_kit_core::tokens::text_scale_of;
use serde_json::{json, Value};

/// The screen's description: sections, their rows in order, the doors' words and the panes.
pub const DESCRIPTION: &str = include_str!("../../data/settings_screen.json");

/// A settings model a row's key belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// `AppSettings`, the settings file.
    App,
    /// `GraphicsConfig`, its file by Galaxia's number, with each console's keys in its `Consoles` map.
    Graphics,
}

/// What the screen reads and writes: Galaxia's rows and models, Serenity's catalogue of screens and filters, and the machine's sound devices.
pub trait SettingsSource {
    fn rows(&self) -> Result<Value, String>;
    fn load(&self, model: Model) -> Result<Value, String>;
    fn save(&self, model: Model, document: &Value) -> Result<(), String>;
    fn catalogue(&self) -> Result<Value, String>;
    fn outputs(&self) -> Vec<String>;
    /// EmuSen's own folders a row may open, by Galaxia's names for them (`firmware`).
    fn folders(&self) -> std::collections::BTreeMap<String, String>;
    /// The shader pack's presets, by their paths in its folder (Galaxia's `DIR_SHADERS`).
    fn pack(&self) -> Vec<String> {
        Vec::new()
    }
    /// The parameters a pack preset's passes declare, merged, the preset's own values as their initial ones, each as Serenity's readers give a parameter.
    fn preset_parameters(&self, _path: &str) -> Result<Vec<Value>, String> {
        Ok(Vec::new())
    }
    /// The newest screenshot the player took, of any game, as a file's path (`screenshots::newest`).
    fn shot(&self) -> Option<String> {
        None
    }
}

/// One read of everything the screen shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    pub rows: Value,
    pub app: Value,
    pub graphics: Value,
    pub catalogue: Value,
    pub outputs: Vec<String>,
    pub folders: std::collections::BTreeMap<String, String>,
    /// The consoles and what their engines declare, read through the runtime (EmuSen_Qt.md §7.7.E).
    pub consoles: ConsoleRead,
    /// Endymion's four binding models (EmuSen_Qt.md §7.7.H).
    pub bindings: crate::bindings::Bindings,
    /// The shader pack's presets, by their paths in its folder.
    pub pack: Vec<String>,
    /// The parameters of each pack preset a console draws with, by the value its `ScreenFilter` holds, or why they could not be read.
    pub levers: std::collections::BTreeMap<String, Result<Vec<Value>, String>>,
    /// The newest screenshot's path, for a picture preview with no game suspended.
    pub shot: Option<String>,
}

/// Reads the source once; a model with no file yet reads as null, and its keys show their defaults.
pub fn read(source: &dyn SettingsSource) -> Result<Read, String> {
    read_with(source, true)
}

/// Reads the source once, enumerating audio output devices only when `include_outputs` is true.
pub fn read_with(source: &dyn SettingsSource, include_outputs: bool) -> Result<Read, String> {
    let graphics = source.load(Model::Graphics)?;
    let levers = crate::settings_shaders::chosen_presets(&graphics).into_iter().map(|stored| {
        let read = source.preset_parameters(crate::display::pack_preset(&stored).unwrap_or_default());
        (stored, read)
    });
    Ok(Read {
        rows: source.rows()?,
        app: source.load(Model::App)?,
        levers: levers.collect(),
        graphics,
        catalogue: source.catalogue()?,
        outputs: if include_outputs { source.outputs() } else { Vec::new() },
        folders: source.folders(),
        consoles: ConsoleRead::default(),
        bindings: crate::bindings::Bindings::default(),
        pack: source.pack(),
        shot: source.shot(),
    })
}

/// A row as the frame draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub label: String,
    pub value: String,
    pub kind: RowKind,
    pub held: bool,
    /// The choice in force on a page of choices.
    pub marked: bool,
    /// Its value is a code, a folder's path or the version, drawn in the codes' face (EmuSen_Kit.md §7.117).
    pub code: bool,
}

/// What the pane holds over its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Preview {
    #[default]
    None,
    /// The picture of the game, named by its caption (drawn from piece J on).
    Picture,
    /// A meter of the row's share.
    Meter,
    /// The two variants side by side.
    Variants,
    /// A line at each text size.
    Sizes,
    /// The focused control's name, large, as the bindings page's pane begins (its words are the caption).
    Heading,
    /// The help bar's face buttons as they are drawn now (from EmuSen.Theme 1.12).
    Buttons,
    /// Library's ROM folder count block (from EmuSen.Theme 1.14, R-20261116-22).
    Folder,
    /// EmuSen's About eclipse mark (from EmuSen.Theme 1.14, R-20261116-22).
    Mark,
    /// Scraping's toggle chips in the About panel (from EmuSen.Theme 1.14, R-20261116-22).
    Chips,
}

impl Preview {
    /// Its number as the screens read it: 0 none, 1 picture, 2 meter, 3 variants, 4 sizes, 5 heading, 6 buttons, 7 folder, 8 mark, 9 chips.
    pub fn number(self) -> i32 {
        match self {
            Preview::None => 0,
            Preview::Picture => 1,
            Preview::Meter => 2,
            Preview::Variants => 3,
            Preview::Sizes => 4,
            Preview::Heading => 5,
            Preview::Buttons => 6,
            Preview::Folder => 7,
            Preview::Mark => 8,
            Preview::Chips => 9,
        }
    }
}

/// The focused row's pane: the sentence, plain lines after it, muted lines after those, and the preview.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pane {
    pub sentence: String,
    pub lines: Vec<String>,
    pub muted: Vec<String>,
    pub preview: Preview,
    pub caption: String,
    pub meter: f64,
    /// A line and its scale for each text size, or the two variants' names.
    pub samples: Vec<(String, f64)>,
    /// The sentence's tone, then each plain line's, by what it says.
    pub tones: Vec<Tone>,
    /// A picture preview's newest screenshot, a file's path; empty for none or another preview.
    pub shot: String,
}

/// What a press asked for, beyond the rows read again.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Nothing,
    /// A value changed: the model's whole document, to be saved.
    Saved(Model, Value),
    /// A page opened under the section.
    Opened,
    /// The rows' values changed in place, as a card chosen on the card manager's page: read again, the focus kept.
    Shown,
    /// A door to another screen, by its name in the description.
    Door(String),
    /// A console's setting stored through the runtime, or forgotten with none; the rows already show it.
    Set { console: String, key: String, value: Option<String> },
    /// A new card made at a path through the card manager; the consoles are read again after.
    NewCard(String),
    /// The consoles read again, as after a file is put in a firmware folder.
    Reread,
    /// A folder shown in the system's file manager.
    OpenFolder(String),
    /// One of the card manager's changes (`CARDS_COPY`, `_MOVE`, `_DELETE`, `_IMPORT`) and its arguments; its words are told back through `cards_said`, and the consoles read again.
    Cards { op: u32, args: Value },
    /// A folder to choose in the system's folder dialog, for a key (`Model Key`), starting at the folder it holds.
    ChooseFolder { key: String, start: String },
    /// Several at once, in order: a console reset forgets its keys and its picture.
    All(Vec<Outcome>),
    /// One of Endymion's binding files changed, to be saved and read again (EmuSen_Qt.md §7.7.H).
    Bindings(Vec<crate::bindings::File>),
    /// An ask of the seats, for the pads' reader.
    Seat(emusen_qt_endymion::seats::Ask),
    /// Words to type for a page: the question's title, its prompt and the words it starts with.
    Type { title: String, prompt: String, start: String, typed: crate::settings_controllers::Typed },
    /// Nothing done, and the words of what failed, said as the program's other failures are (EmuSen_Qt.md §7.9).
    Failed(String),
    /// A lever of a console's shader moved, already saved: the picture of a game of that console follows it at once.
    Lever { console: String, id: String, value: f32 },
    /// Themes inside Settings: use a checked theme, check a package, or step an active ES-DE theme choice.
    UseTheme(String),
    ThemeCheck(String),
    ThemeStepChoice { choice: usize, by: i32 },
    /// Scraping account and run actions handled through emusen.scrape.
    ScrapeRefresh,
    ScrapeSignIn { user: String, password: String },
    ScrapeSignOut,
    ScrapeCheck,
    ScrapeResume,
    ScrapeCancel,
    /// Sound test cue requested for the active output device.
    TestCue(String),
}

/// A page open under a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    /// A group of Galaxia's rows.
    Group(String),
    /// A console's page, by the console's stored name.
    Console(String),
    /// A console's engines as a page of choices (EmuSen_Interface.md §18.11).
    Engine(String),
    Firmware(String),
    Cards(String),
    /// A medium's drawer of cards, by the console and the medium.
    Drawer(String, String),
    /// The card manager's page of a medium: a card chosen and the saves on it (Mistress's Memory Cards window).
    Saves(String, String),
    /// A save on the chosen card, by its id: copy, move or delete it.
    Save(String, String, String),
    /// The question before a save is deleted, by the save's id.
    Delete(String, String, String),
    /// Controllers ▸ Players, Profiles, a console's profile, Hotkeys, and the bindings page (EmuSen_Qt.md §7.7.H).
    Players,
    Profiles,
    Profile(String, String),
    Hotkeys,
    Bindings,
    /// The consoles, each opening its Shaders page or, with `levers`, its Shader levers page.
    ShaderConsoles { levers: bool },
    /// A console's shaders as a page of choices: the recent ones, the built-in filters and the pack's presets.
    Shaders(String),
    /// A console's shader's levers, each a slider or a row of its named values.
    Levers(String),
    /// A console's pack shader parameters with search and reset (board #60, R-20261116-22).
    ShaderParams(String),
    /// Library -> Themes inside Settings when Eclipse draws Settings (board #61, R-20261116-24).
    Themes,
    /// Library -> Scraping (account and run) inside Settings (board #62, R-20261116-24).
    ScrapeRun,
    /// Sound ▸ Output: the machine's audio devices as a page of choices (R-20261116-22).
    Output,
    /// EmuSen ▸ About: release version, ABI versions, stack telemetry, and open-source notices.
    About,
}

impl Page {
    fn console(&self) -> Option<&str> {
        match self {
            Page::Group(_) | Page::Players | Page::Profiles | Page::Profile(..) | Page::Hotkeys | Page::Bindings | Page::ShaderConsoles { .. } | Page::Themes | Page::ScrapeRun | Page::Output | Page::About => None,
            Page::Shaders(c) | Page::Levers(c) | Page::ShaderParams(c) => Some(c),
            Page::Console(c) | Page::Engine(c) | Page::Firmware(c) | Page::Cards(c) | Page::Drawer(c, _) => Some(c),
            Page::Saves(c, _) | Page::Save(c, _, _) | Page::Delete(c, _, _) => Some(c),
        }
    }
}

/// The screen: the description, the last read, the section and the pages open under it.
#[derive(Clone)]
pub struct SettingsView {
    description: Value,
    pub read: Read,
    pub section: usize,
    /// The pages open, outermost first, each with the label of the row that opened it and that row's index.
    pub(crate) pages: Vec<(Page, String, usize)>,
    /// The program's facts a pane names: `games`, the games in the library; `running`, the game's title.
    pub facts: Value,
    /// The card manager's page: the card chosen and the card a save goes to, by path, and the last change's words.
    pub(crate) chosen_card: Option<String>,
    pub(crate) target_card: Option<String>,
    pub(crate) said: String,
    /// The seats and the pads connected, as the pads' reader gave them (EmuSen_Qt.md §7.7.H).
    pub seats: crate::settings_controllers::Seated,
    /// Endymion's choice of a player's map, over the platform library.
    pub chooser: Option<std::sync::Arc<dyn crate::settings_controllers::Chooser>>,
    /// The controls the tester sees held, how far each is pushed (a stick's directions), and the keys held, by the binding files' words.
    pub held: Vec<String>,
    pub pushes: Vec<f64>,
    pub keys_held: Vec<String>,
    pub(crate) stepped_console: Option<String>,
    pub(crate) binding: Option<crate::settings_controllers::Binding>,
    /// The hotkey whose row listens for a key.
    pub(crate) listening: Option<String>,
    /// Opened from the Pause Card on its drawing page: B leaves Settings for the card.
    pub(crate) from_card: bool,
    /// The Pause Card's Display or Sound, Settings' rows read under a section and pages of its own (settings_card.rs).
    pub(crate) card: crate::settings_card::CardPlace,
    /// True while resolving Pause Card rows (`settings_card.rs`) so `pause_only` entries stay hidden from Settings.
    pub(crate) in_card_scope: bool,
    /// Whether Consoles' list is narrowed to consoles holding at least one game (board #27, R-20261116-22).
    pub(crate) consoles_with_games: bool,
    /// Active console maker filter on Consoles (`"All"`, `"Nintendo"`, `"Sony"`, `"Sega"`).
    pub(crate) consoles_maker: String,
    /// Count and last status note for Sound Audio Pipeline test cue triggers.
    pub sound_test_cue_count: u32,
    pub sound_test_cue_notice: String,
    /// Active system filter for the 3-column Memory Cards & Saves workbench (`"all"`, `"psx"`, `"ps2"`, `"n64"`, `"mcd"`).
    pub(crate) saves_system_filter: String,
    /// Whether the 3-column Memory Cards & Saves workbench is open via Tools -> Memory Cards.
    pub(crate) saves_workbench_open: bool,
    /// Selected console/medium key inside the 3-column Memory Cards & Saves workbench.
    pub(crate) saves_workbench_console: String,
    pub(crate) saves_workbench_medium: String,
    /// Pending destructive confirmation action in the Memory Cards workbench (`"format"`, `"delete:<id>"`, or empty).
    pub(crate) saves_confirm_action: String,
    /// Per-hotkey Guide chord assignments for the Controllers Hotkeys workspace.
    pub(crate) hotkey_chords: std::collections::BTreeMap<String, String>,
    /// Last haptic motor pulse requested inside Input & Rumble Tester.
    pub(crate) last_rumble_test: String,
    /// Whether an EmuSen theme (Eclipse) currently draws Settings, enabling board-projected Settings pages.
    pub themed_settings: bool,
    /// Whether the built-in Eclipse theme is active (synced from `SettingsModel.eclipseShaders`).
    pub eclipse: bool,
    /// Current case-insensitive parameter filter on Page::ShaderParams (board #60).
    pub param_search: String,
    /// Installed themes listing for Page::Themes (board #61).
    pub themes: Option<crate::themes::Listing>,
    /// Active kind tab on Page::Themes (EmuSen or ES-DE, board #61).
    pub theme_kind: crate::themes::Kind,
    /// Live ScreenScraper account, queue, run and quota state for Page::ScrapeRun (board #62).
    pub scrape: crate::settings_scrape::ScrapeState,
    /// Focused row index kept in sync by SettingsModel for focus-dependent help bars (Page::Themes).
    pub focused_row: usize,
    /// First visible card slot on the left and right Eclipse pad columns when > 8 controls overflow.
    pub(crate) pad_scroll: [usize; 2],
    /// Focused header pill on `#12` (`0..=max_players`), or `-1` when focus is in the pad diagram.
    pub(crate) header_focus: i32,
}

impl Default for SettingsView {
    fn default() -> Self {
        SettingsView::new()
    }
}

/// A stored value as text: a string as it is, a number by its value, a switch as `true` or `false`.
pub(crate) fn text_of(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.as_f64().map(|f| if f.fract() == 0.0 { format!("{f:.0}") } else { f.to_string() }).unwrap_or_default(),
        _ => String::new(),
    }
}

/// Whether a stored text is a choice's value: numbers by value, so 1.0 is "1"; anything else exactly.
fn same(stored: &str, choice: &str) -> bool {
    match (stored.parse::<f64>(), choice.parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() < 1e-9,
        _ => stored == choice,
    }
}

/// A member of a model by its key, a nested model's as `Model.Field`. A key's stored text in the two models, by its `Model Key` as the description's `applies` names it; none where the name is not one.
pub fn applied_in(description: &Value, app: &Value, graphics: &Value, name: &str) -> Option<String> {
    let (model, key) = description["applies"][name].as_str().or_else(|| description["applies"][name][0].as_str())?.split_once(' ')?;
    Some(at(document_of(model, app, graphics), key).map(text_of).unwrap_or_default())
}

/// Whether that stored text is the value `applies` names beside the key.
pub fn applies_as_in(description: &Value, app: &Value, graphics: &Value, name: &str) -> bool {
    let wanted = text_of(&description["applies"][name][1]);
    applied_in(description, app, graphics, name).is_some_and(|v| v == wanted)
}

/// The model a `Model Key` names: graphics.json's for `GraphicsConfig` and its consoles, else the app's.
fn document_of<'a>(model: &str, app: &'a Value, graphics: &'a Value) -> &'a Value {
    if model.starts_with("GraphicsConfig") { graphics } else { app }
}

pub(crate) fn at<'a>(document: &'a Value, key: &str) -> Option<&'a Value> {
    key.split('.').try_fold(document, |v, part| v.get(part))
}

pub(crate) fn set_at(document: &mut Value, key: &str, value: Value) {
    let mut here = document;
    let parts: Vec<&str> = key.split('.').collect();
    for part in &parts[..parts.len() - 1] {
        if !here.get(*part).is_some_and(Value::is_object) {
            here[*part] = json!({});
        }
        here = &mut here[*part];
    }
    if !here.is_object() {
        *here = json!({});
    }
    here[parts[parts.len() - 1]] = value;
}

/// A text written back in the stored value's own type, so a share stays a number and a switch a boolean.
fn typed(old: Option<&Value>, kind: &str, text: &str) -> Value {
    match old {
        _ if kind == "switch" => Value::Bool(text == "true"),
        Some(Value::Number(n)) if n.is_f64() => text.parse::<f64>().map_or(json!(text), |f| json!(f)),
        Some(Value::Number(_)) => text.parse::<i64>().map(|i| json!(i)).or_else(|_| text.parse::<f64>().map(|f| json!(f))).unwrap_or(json!(text)),
        Some(Value::Bool(_)) => Value::Bool(text == "true"),
        _ => json!(text),
    }
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().map(|a| a.iter().map(text_of).collect()).unwrap_or_default()
}

/// A pane's `{choices}`: each choice's words up to a comma, each once, joined by " · " (EmuSen_Qt.md §3.4.11).
pub fn choice_heads(choices: &[(String, String)]) -> String {
    let mut heads: Vec<&str> = Vec::new();
    for (_, words) in choices {
        let head = words.split(", ").next().unwrap_or_default();
        if !heads.contains(&head) {
            heads.push(head);
        }
    }
    heads.join(" · ")
}

/// A step through `n` values from `at` by `by`, round from either end.
pub(crate) fn wrapped(at: usize, by: i32, n: usize) -> usize {
    (at as i64 + i64::from(by)).rem_euclid(n as i64) as usize
}

/// A key's row resolved: its model, its row of Galaxia's, and the consoles it is set for (none: the model's own key).
pub(crate) struct Keyed<'a> {
    model: &'a str,
    pub(crate) row: &'a Value,
    consoles: Vec<String>,
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qt_7_7_group_chips_page_exposes_chip_start_and_summary() {
        let mut view = SettingsView::new();
        view.read.rows = serde_json::from_str(include_str!("../../../../Platform/galaxia/data/frontend_settings.json")).unwrap();
        view.read.app = json!({"Scraping": true});
        view.pages.push((Page::Group("Scraping".into()), "Scraping".into(), 0));
        let start = view.chip_start().expect("chip_start locates the Scraping chips");
        assert_eq!(view.rows()[start..].len(), 11);
        let chips_pane = view.pane(0);
        assert_eq!(chips_pane.preview, Preview::Chips);
        assert_eq!(chips_pane.caption, "What is fetched");
        assert_eq!(chips_pane.muted, ["9 of 11 kinds. Each is its own switch; move right from the rows to reach them."]);
    }
}
