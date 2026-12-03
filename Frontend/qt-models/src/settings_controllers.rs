//! Settings ▸ Controllers' own pages (EmuSen_Qt.md §7.7.H; EmuSen_Input.md §8.9, §10.5, §10.6; Mistress's
//! `SettingsScreen.Controllers` and `.Keys`): Players, Profiles and a profile's page, Hotkeys, and the bindings page with
//! the console's controller drawn, for the pad or the keyboard. Every word is the description's (`controllers` in
//! `data/settings_screen.json`); the seats are the pads' reader's; the bindings are Endymion's models (`bindings.rs`),
//! a map chosen by Endymion's `bindings_choose`.

use crate::bindings::{pad_words, Bindings, Choice, File};
use crate::consoles::Console;
use crate::controllers;
use crate::settings::{Outcome, Page, Pane, Preview, Row, SettingsView};
use crate::tools::Tone;
use emusen_kit_core::settings::RowKind;
use emusen_qt_endymion::seats::{Ask, Connected, Player};
use emusen_qt_endymion::hotkeys::Hotkey;
use serde_json::{json, Value};

/// The seats and the pads connected, as the pads' reader last gave them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seated {
    pub players: Vec<Player>,
    pub pads: Vec<Connected>,
    /// Endymion's stick deadzone, past which a stick's direction is held.
    pub deadzone: f64,
}

/// Default Guide-button chord assignments per global hotkey action.
pub fn default_hotkey_chords() -> std::collections::BTreeMap<String, String> {
    [
        ("FastForward", "Guide + R2"),
        ("Rewind", "Guide + L2"),
        ("SaveState", "Guide + Up"),
        ("LoadState", "Guide + Down"),
        ("TogglePause", "Guide + Start"),
        ("ToggleFullscreen", "None"),
        ("ExitToLibrary", "Guide + Back"),
        ("Screenshot", "Guide + R1"),
        ("FrameAdvance", "Guide + Right"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect()
}

const GUIDE_CHORD_CHOICES: [&str; 10] = [
    "Guide + Up",
    "Guide + Down",
    "Guide + Left",
    "Guide + Right",
    "Guide + L1",
    "Guide + R1",
    "Guide + L2",
    "Guide + R2",
    "Guide + Start",
    "None",
];

/// Active controller focus zone on the Eclipse 2.0 Controllers workspace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaneZone {
    SideNav,
    #[default]
    Main,
}

/// Interactive item in the Controllers left sidebar, in visual top-to-bottom order.
#[derive(Clone, Debug, PartialEq, Eq)]
enum SideItem {
    Sub(&'static str, usize),
    Mode(bool),
    Profile(String, usize),
    NewProfile,
    Player(u32, usize),
    Console(String, usize),
}

/// The bindings page's state: console, profile, player, focus zone, cursors, and mode flags.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Binding {
    pub console: String,
    pub profile: String,
    pub player: u32,
    pub focus: usize,
    pub capturing: bool,
    pub testing: bool,
    pub keys: bool,
    pub sub: String,
    pub variant: String,
    pub wizard: bool,
    pub show_all_seats: bool,
    pub zone: PaneZone,
    pub side_cursor: usize,
    pub players_cursor: usize,
    pub hotkeys_cursor: usize,
    pub tester_cursor: usize,
}

/// Endymion's choice of a player's map (`bindings_choose`) and 24-control bindings (`bindings_bound`).
pub trait Chooser: Send + Sync {
    fn choose(&self, gamepad: &Value, profiles: &Value, console: &str, player: u32, profile: Option<&str>, game: Option<&str>) -> Result<Choice, String>;
    fn bound(&self, console: &str, player: u32) -> Result<[i32; 24], String>;
    /// The name a game is known by in a console's profiles, from its path: Endymion's.
    fn game_key(&self, path: &str) -> Result<String, String>;
    /// Each control's word in the binding files, with the button it is or the stick's axis and way: Endymion's.
    fn controls(&self) -> &[ControlWord];
}

/// A control as the binding files name it (`emusen_endymion_bindings_controls`): its word, and the core's button it is
/// or the axis a stick's direction pushes and which way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ControlWord {
    pub word: String,
    pub button: Option<u32>,
    pub axis: Option<u32>,
    pub toward: i32,
}

impl ControlWord {
    /// Endymion's answer read into words; an entry with no word is passed over here and said where a control needs it
    /// (`unworded`, EmuSen_Qt.md §7.7.H8).
    pub fn read(answer: &Value) -> Vec<ControlWord> {
        let number = |e: &Value, k: &str| e[k].as_u64().map(|n| n as u32);
        answer.as_array().into_iter().flatten().filter_map(|e| {
            Some(ControlWord { word: e["word"].as_str()?.to_owned(), button: number(e, "button"), axis: number(e, "axis"), toward: e["toward"].as_i64().unwrap_or(0) as i32 })
        }).collect()
    }
}

/// The words for a map Endymion could not choose (`bindings_choose`), said as the program's other failures are.
pub fn unchosen(why: &str) -> String {
    format!("The controller's bindings could not be chosen: {why}")
}

/// The words for the pad's bindings Endymion could not give (`bindings_bound`).
pub fn unbound(why: &str) -> String {
    format!("The pad's bindings could not be read: {why}")
}

/// The words for a game Endymion could not name in the profiles (`bindings_game_key`).
pub fn unnamed(why: &str) -> String {
    format!("The game's profile could not be stored: {why}")
}

/// The words for a control the binding files have no word for (`bindings_controls`), so nothing is written for it.
pub fn unworded(control: &str) -> String {
    format!("The binding files have no word for the control {control}, so its key could not be stored")
}

/// Bit positions in the 64-bit pad mask for triggers (30..31) and stick directions (32..39).
pub const LEFT_TRIGGER_BIT: u64 = 1u64 << 30;
pub const RIGHT_TRIGGER_BIT: u64 = 1u64 << 31;
pub const LEFT_STICK_UP_BIT: u64 = 1u64 << 32;
pub const LEFT_STICK_DOWN_BIT: u64 = 1u64 << 33;
pub const LEFT_STICK_LEFT_BIT: u64 = 1u64 << 34;
pub const LEFT_STICK_RIGHT_BIT: u64 = 1u64 << 35;
pub const RIGHT_STICK_UP_BIT: u64 = 1u64 << 36;
pub const RIGHT_STICK_DOWN_BIT: u64 = 1u64 << 37;
pub const RIGHT_STICK_LEFT_BIT: u64 = 1u64 << 38;
pub const RIGHT_STICK_RIGHT_BIT: u64 = 1u64 << 39;

/// What the drawing shows: the drawing file (empty for the generic one), the controls, the words on each label, the
/// control focused and those held, and the strip over it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub drawing: String,
    pub controls: Vec<String>,
    pub texts: Vec<String>,
    pub focus: i32,
    pub held: Vec<String>,
    /// How far each control is pushed, 0 to 1, in the controls' order; empty while the tester does not run.
    pub pushes: Vec<f64>,
    pub tabs: Vec<String>,
    pub caption: String,
    /// What a reader calls the drawing.
    pub name: String,
}

/// What a typed answer is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    NewProfile { console: String, from: String },
    Rename { console: String, profile: String },
    SearchParameters,
    ScrapeUser,
    ScrapePassword,
}

fn fill(line: &str, names: &[(&str, &str)]) -> String {
    names.iter().fold(line.to_owned(), |l, (name, value)| l.replace(&format!("{{{name}}}"), value))
}

impl SettingsView {
    pub(crate) fn cw(&self, name: &str) -> String {
        self.description_at(&["controllers", "words", name]).as_str().unwrap_or_default().to_owned()
    }

    /// The consoles with an engine and a pad, in the order Consoles lists them.
    pub fn pad_consoles(&self) -> Vec<&Console> {
        self.read.consoles.consoles.iter().filter(|c| c.runs() && !controllers::controls(&c.controllers).is_empty()).collect()
    }

    /// The console of the game running, by its system, from the program's facts.
    pub(crate) fn running_console(&self) -> Option<String> {
        let system = self.facts["system"].as_str().filter(|s| !s.is_empty())?;
        self.read.consoles.consoles.iter().find(|c| c.systems.iter().any(|s| s == system)).map(|c| c.console.clone())
    }

    /// The console Profiles and the bindings page open on: the one stepped to, else the game running's, else the first.
    pub fn pad_console(&self) -> Option<String> {
        let consoles: Vec<String> = self.pad_consoles().iter().map(|c| c.console.clone()).collect();
        if let Some(chosen) = self.stepped_console.as_ref().filter(|c| consoles.contains(c)) {
            return Some(chosen.clone());
        }
        self.running_console().filter(|r| consoles.contains(r)).or_else(|| consoles.first().cloned())
    }

    pub(crate) fn console_name(&self, console: &str) -> String {
        self.read.consoles.console(console).map_or_else(|| console.to_owned(), |c| c.name.clone())
    }

    pub(crate) fn controls_of(&self, console: &str) -> Vec<String> {
        self.read.consoles.console(console).map(|c| controllers::controls(&c.controllers)).unwrap_or_default()
    }

    /// A control in words: a button by its name, a stick's direction by the description's words for it.
    fn control_words(&self, control: &str) -> String {
        self.description_at(&["controllers", "sticks", control]).as_str().map_or_else(|| control.to_owned(), str::to_owned)
    }

    fn players_of(&self, console: &str) -> u32 {
        self.read.consoles.console(console).map_or(1, |c| controllers::players(&c.controllers))
    }

    /// The map a player plays with in a profile, as Endymion chooses it; its failure in words.
    fn choice(&self, console: &str, player: u32, profile: &str) -> Result<Choice, String> {
        let b = &self.read.bindings;
        match &self.chooser {
            Some(chooser) => chooser.choose(&b.gamepad, &b.profiles, console, player, Some(profile), None).map_err(|e| unchosen(&e)),
            None => Ok(Choice { profile: profile.to_owned(), map_player: 1 }),
        }
    }

    /// What Endymion failed to give the page or the card as they stand, in words; none where nothing failed.
    pub fn controllers_problem(&self) -> Option<String> {
        let page = self.binding.as_ref().filter(|b| !b.keys && matches!(self.page(), Some(Page::Bindings))).and_then(|b| self.choice(&b.console, b.player, &b.profile).err());
        page.or_else(|| self.running_game().and_then(|(c, g)| self.game_profile(&c, &g).err()))
    }

    /// Whether the description hides a row of Galaxia's ("row", "AppSettings Key") or a hotkey ("hotkey", its action):
    /// one that would only save, until the tester's ruling named beside it is built (EmuSen_Qt.md §7.7.H).
    pub(crate) fn hidden(&self, kind: &str, name: &str) -> bool {
        self.description_at(&["controllers", "hidden"]).as_array().into_iter().flatten().any(|h| h[kind] == name)
    }

    /// The emulator's actions in the screen's order, each with its words: those of the description that Endymion's
    /// hotkeys have, then any other it has, by its own name; none the description hides.
    fn actions(&self) -> Vec<(String, String)> {
        let known: Vec<String> = self.read.bindings.actions().into_iter().filter(|a| !self.hidden("hotkey", a)).collect();
        let mut out: Vec<(String, String)> = self
            .description_at(&["controllers", "actions"])
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|pair| Some((pair[0].as_str()?.to_owned(), pair[1].as_str()?.to_owned())))
            .filter(|(a, _)| known.contains(a))
            .collect();
        out.extend(known.into_iter().filter(|a| !out.iter().any(|(o, _)| o == a)).map(|a| (a.clone(), a)).collect::<Vec<_>>());
        out
    }

    fn action_words(&self, action: &str) -> String {
        self.actions().into_iter().find(|(a, _)| a == action).map_or_else(|| action.to_owned(), |(_, w)| w)
    }

    /// The rows of Controllers' own pages.
    pub(crate) fn controller_entries(&self, page: &Page) -> Option<Vec<Value>> {
        Some(match page {
            Page::Players => {
                let mut rows: Vec<Value> = (0..self.seats.pads.len()).map(|i| json!({ "id": format!("pad{i}"), "pad": i })).collect();
                for p in self.seats.players.iter().filter(|p| p.kept && p.pad.is_some()) {
                    rows.push(json!({ "id": format!("kept{}", p.player), "kept": p.player }));
                }
                let group = self.cw("players_group");
                if let Some(models) = self.read.rows.as_object() {
                    for (model, list) in models {
                        for row in list.as_array().into_iter().flatten().filter(|r| r["group"] == group.as_str()) {
                            let key = row["key"].as_str().unwrap_or_default();
                            if self.hidden("row", &format!("{model} {key}")) {
                                continue;
                            }
                            rows.push(json!({ "id": key.to_lowercase(), "row": format!("{model} {key}") }));
                        }
                    }
                }
                rows
            }
            Page::Profiles => {
                let Some(console) = self.pad_console() else { return Some(Vec::new()) };
                let mut rows = vec![json!({ "id": "pconsole", "pconsole": true })];
                rows.extend(self.read.bindings.profiles(&console).into_iter().map(|p| json!({ "id": format!("profile:{p}"), "profile": p })));
                rows.push(json!({ "id": "newprofile", "newprofile": true }));
                rows
            }
            Page::Profile(..) => ["pbindings", "pdefault", "prename", "pdelete"].iter().map(|k| json!({ "id": k, *k: true })).collect(),
            Page::Hotkeys => self.actions().into_iter().map(|(a, _)| json!({ "id": format!("hk:{a}"), "hotkey": a })).collect(),
            Page::Bindings => Vec::new(),
            _ => return None,
        })
    }

    /// Whether a section row of the description is shown: none the description hides, and Rumble where a console's
    /// games drive a motor (the game running's console, else any).
    pub(crate) fn controller_shown(&self, entry: &Value) -> bool {
        if entry["row"].as_str().is_some_and(|r| self.hidden("row", r)) {
            return false;
        }
        if entry["controllers"] != "rumble" {
            return true;
        }
        let shaking: Vec<&Console> = self.read.consoles.consoles.iter().filter(|c| c.rumble).collect();
        match self.running_console() {
            Some(running) => shaking.iter().any(|c| c.console == running),
            None => !shaking.is_empty(),
        }
    }

    fn profile_page(&self) -> Option<(String, String)> {
        match self.page()? {
            Page::Profile(c, p) => Some((c.clone(), p.clone())),
            _ => None,
        }
    }

    /// A row of Controllers' own that the description alone does not resolve.
    pub(crate) fn controller_row(&self, entry: &Value) -> Option<Row> {
        let id = entry["id"].as_str().unwrap_or_default().to_owned();
        let row = |label: String, value: String, kind: RowKind, held: bool| Some(Row { id: id.clone(), label, value, kind, held, marked: false, code: false });
        let label = || entry["label"].as_str().unwrap_or_default().to_owned();
        match entry["controllers"].as_str() {
            Some("players") => {
                let set = self.seats.players.iter().filter(|p| p.pad.is_some()).count();
                let count = set.max(self.seats_shown());
                return row(label(), fill(&self.cw("players_value"), &[("set", &set.to_string()), ("count", &count.to_string())]), RowKind::Opens, false);
            }
            Some("bindings" | "keys") => return row(label(), String::new(), RowKind::Opens, self.pad_console().is_none()),
            Some("profiles") => {
                let console = self.pad_console();
                let value = console.as_ref().map_or_else(|| self.read.bindings.default_profile.clone(), |c| self.read.bindings.console_default(c));
                return row(label(), value, RowKind::Opens, console.is_none());
            }
            Some("hotkeys") => return row(label(), String::new(), RowKind::Opens, false),
            Some("tester") => return row(label(), "Live Test".to_owned(), RowKind::Opens, false),
            Some("reset") => return row(label(), String::new(), RowKind::Action, false),
            _ => {}
        }
        if let Some(i) = entry["pad"].as_u64() {
            let pad = self.seats.pads.get(i as usize)?;
            let value = self.player_words(pad.player);
            return row(pad.name.clone(), if pad.pressed { format!("{}{value}", self.cw("pressed")) } else { value }, RowKind::Steps, false);
        }
        if let Some(n) = entry["kept"].as_u64() {
            let p = self.seats.players.iter().find(|p| p.player == n as usize)?;
            let label = fill(&self.cw("kept_label"), &[("n", &n.to_string()), ("pad", p.pad.as_deref().unwrap_or_default())]);
            return row(label, self.cw("forget"), RowKind::Action, false);
        }
        if entry["pconsole"] == true {
            return row(self.cw("console_label"), self.pad_console().map(|c| self.console_name(&c)).unwrap_or_default(), RowKind::Steps, false);
        }
        if let Some(profile) = entry["profile"].as_str() {
            let console = self.pad_console()?;
            let value = if self.read.bindings.console_default(&console) == profile { self.cw("starts") } else { String::new() };
            return row(profile.to_owned(), value, RowKind::Opens, false);
        }
        if entry["newprofile"] == true {
            return row(self.cw("new_label"), String::new(), RowKind::Asks, false);
        }
        if let Some((console, profile)) = self.profile_page() {
            let is_default = *profile == self.read.bindings.default_profile;
            let chosen = self.read.bindings.console_default(&console) == profile;
            for (key, words, kind, held, value) in [
                ("pbindings", "pbindings_label", RowKind::Opens, false, String::new()),
                ("pdefault", "pdefault_label", RowKind::Action, chosen, if chosen { self.cw("chosen") } else { String::new() }),
                ("prename", "rename_label", RowKind::Asks, is_default, String::new()),
                ("pdelete", "delete_label", RowKind::Action, is_default, String::new()),
            ] {
                if entry[key] == true {
                    return row(self.cw(words), value, kind, held);
                }
            }
        }
        if let Some(action) = entry["hotkey"].as_str() {
            return row(self.action_words(action), self.hotkey_value(action), RowKind::Action, false);
        }
        None
    }

    /// How many seats the Players row and page count at least (the description's, Mistress's four).
    pub(crate) fn seats_shown(&self) -> usize {
        (self.description_at(&["controllers", "seats_shown"]).as_u64().unwrap_or(0) as usize).max(self.seats.players.len())
    }

    fn player_words(&self, player: usize) -> String {
        if player == 0 { self.cw("none") } else { fill(&self.cw("player"), &[("n", &player.to_string())]) }
    }

    /// The consoles whose controls are bound to a key, by name, of those with a pad.
    fn consoles_holding(&self, key: &str) -> Vec<String> {
        let consoles: Vec<(String, Vec<String>)> = self.pad_consoles().iter().map(|c| (c.console.clone(), controllers::controls(&c.controllers))).collect();
        self.read.bindings.consoles_holding(key, &consoles).into_iter().map(|c| self.console_name(c)).collect()
    }

    fn hotkey_value(&self, action: &str) -> String {
        if self.listening.as_deref() == Some(action) {
            return self.cw("hotkey_listening");
        }
        let Some(key) = self.read.bindings.hotkey(action) else { return self.cw("hotkey_unbound") };
        let twice = self.actions().iter().filter(|(a, _)| self.read.bindings.hotkey(a).as_deref() == Some(key.as_str())).count() > 1;
        if twice || !self.consoles_holding(&key).is_empty() { fill(&self.cw("hotkey_clash"), &[("key", &key)]) } else { key }
    }

    /// The Players seat summary lines and muted free/hint lines (`profile_on_kept` keeps the profile mark on kept pads for the reference theme).
    pub(crate) fn players_summary(&self, profile_on_kept: bool) -> (String, Vec<String>, Vec<String>) {
        let profile = self.pad_console().map(|c| fill(&self.cw("profile_mark"), &[("profile", &self.read.bindings.console_default(&c))])).unwrap_or_default();
        let mut lines: Vec<String> = self
            .seats
            .players
            .iter()
            .filter_map(|p| {
                let pad = p.pad.as_ref()?;
                let base = fill(&self.cw("players_line"), &[("n", &p.player.to_string()), ("pad", pad)]);
                let tail = if p.kept && !profile_on_kept {
                    self.cw("kept_mark")
                } else if p.kept {
                    format!("{}{profile}", self.cw("kept_mark"))
                } else {
                    profile.clone()
                };
                Some(format!("{base}{tail}"))
            })
            .collect();
        let free: Vec<String> = (1..=self.seats_shown()).filter(|n| self.seats.players.iter().all(|p| p.player != *n || p.pad.is_none())).map(|n| n.to_string()).collect();
        let mut muted = Vec::new();
        if !free.is_empty() {
            muted.push(fill(&self.cw("free"), &[("list", &free.join(&self.cw("and")))]));
        }
        muted.push(self.cw("players_muted"));
        let sentence = if lines.is_empty() { String::new() } else { lines.remove(0) };
        (sentence, lines, muted)
    }

    /// The pane of a row of Controllers' own, or of the bindings page.
    pub(crate) fn controller_pane(&self, entry: Option<&Value>) -> Option<Pane> {
        if let Some(b) = &self.binding {
            return Some(self.binding_pane(b));
        }
        let entry = entry?;
        let said = |sentence: String, muted: Vec<String>| Some(Pane { sentence, muted, ..Pane::default() });
        match entry["controllers"].as_str() {
            Some("players") => {
                let (sentence, lines, muted) = self.players_summary(true);
                return Some(Pane { sentence, lines, muted, tones: vec![Tone::Text], ..Pane::default() });
            }
            Some("profiles") => {
                let Some(console) = self.pad_console() else { return said(self.cw("no_console"), Vec::new()) };
                let n = self.read.bindings.profiles(&console).len();
                let count = crate::words::counted(n, &self.cw("profile"), &self.cw("profiles"));
                let line = fill(&self.cw("profiles_line"), &[("console", &self.console_name(&console)), ("count", &count), ("chosen", &self.read.bindings.console_default(&console))]);
                return said(line, vec![self.cw("profiles_muted")]);
            }
            Some("rumble") => {
                let value = self.app_value("Rumble");
                let by = &entry["pane"]["by_value"];
                let sentence = by[if value == "true" { "On" } else { "Off" }].as_str().unwrap_or_default().to_owned();
                let mut names: Vec<String> = Vec::new();
                for c in self.read.consoles.consoles.iter().filter(|c| c.rumble) {
                    if !names.contains(&c.name) {
                        names.push(c.name.clone());
                    }
                }
                return said(sentence, vec![fill(&self.cw("rumble_muted"), &[("names", &names.join(", "))])]);
            }
            _ => {}
        }
        if let Some(i) = entry["pad"].as_u64() {
            let pad = self.seats.pads.get(i as usize)?;
            return said(self.cw(if pad.player == 0 { "pad_none" } else { "pad_seated" }), Vec::new());
        }
        if entry.get("kept").is_some() {
            return said(self.cw("kept_hint"), Vec::new());
        }
        if entry["pconsole"] == true {
            return said(self.cw("console_hint"), Vec::new());
        }
        if let Some(profile) = entry["profile"].as_str() {
            let console = self.pad_console()?;
            let name = self.console_name(&console);
            let chosen = self.read.bindings.console_default(&console) == profile;
            let line = fill(&self.cw(if chosen { "starts_line" } else { "kept_line" }), &[("profile", profile), ("console", &name)]);
            return said(line, vec![self.cw("profile_muted")]);
        }
        if entry["newprofile"] == true {
            let console = self.pad_console()?;
            return said(fill(&self.cw("new_hint"), &[("chosen", &self.read.bindings.console_default(&console)), ("console", &self.console_name(&console))]), Vec::new());
        }
        if let Some((console, profile)) = self.profile_page() {
            let names = [("console", self.console_name(&console)), ("profile", profile.clone())];
            let names: Vec<(&str, &str)> = names.iter().map(|(k, v)| (*k, v.as_str())).collect();
            let is_default = *profile == self.read.bindings.default_profile;
            for (key, words) in [
                ("pbindings", "pbindings_hint"),
                ("pdefault", "pdefault_hint"),
                ("prename", if is_default { "rename_default" } else { "rename_hint" }),
                ("pdelete", if is_default { "delete_default" } else { "delete_hint" }),
            ] {
                if entry[key] == true {
                    return said(fill(&self.cw(words), &names), Vec::new());
                }
            }
        }
        if let Some(action) = entry["hotkey"].as_str() {
            return Some(self.hotkey_pane(action));
        }
        None
    }

    fn app_value(&self, key: &str) -> String {
        match &self.read.app[key] {
            Value::Bool(b) => b.to_string(),
            Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }

    fn hotkey_pane(&self, action: &str) -> Pane {
        let mut lines = Vec::new();
        let mut tones = vec![Tone::Text];
        let held = Hotkey::named(action).is_some_and(Hotkey::held);
        let sentence = self.cw(if held { "hotkey_held" } else { "hotkey_press" });
        if self.listening.as_deref() == Some(action) {
            lines.push(format!("{} {}", self.cw("listening_mark"), self.cw("hotkey_listen")));
            tones.push(Tone::Attention);
        } else if let Some(key) = self.read.bindings.hotkey(action) {
            lines.push(fill(&self.cw("bound_key"), &[("key", &key)]));
            tones.push(Tone::Text);
            for console in self.consoles_holding(&key) {
                lines.push(format!("{} {}", self.cw("warning_mark"), fill(&self.cw("hotkey_conflict"), &[("console", &console), ("key", &key)])));
                tones.push(Tone::Attention);
            }
        } else {
            lines.push(self.cw("no_key"));
            tones.push(Tone::Text);
        }
        Pane { sentence, lines, muted: vec![self.cw("hotkey_muted")], tones, ..Pane::default() }
    }

    /// Left or Right on a row of Controllers' own.
    pub(crate) fn controller_step(&mut self, entry: &Value, by: i32) -> Option<Outcome> {
        if let Some(i) = entry["pad"].as_u64() {
            let pad = self.seats.pads.get(i as usize)?.clone();
            let count = self.seats_shown().max(pad.player) + 1;
            let player = (pad.player as i64 + i64::from(by)).rem_euclid(count as i64) as usize;
            return Some(Outcome::Seat(Ask::Move { key: pad.key, player }));
        }
        if entry["pconsole"] == true {
            let consoles: Vec<String> = self.pad_consoles().iter().map(|c| c.console.clone()).collect();
            let at = self.pad_console().and_then(|c| consoles.iter().position(|x| *x == c)).unwrap_or(0);
            self.stepped_console = consoles.get((at as i64 + i64::from(by)).rem_euclid(consoles.len().max(1) as i64) as usize).cloned();
            return Some(Outcome::Shown);
        }
        None
    }

    /// A on a row of Controllers' own.
    pub(crate) fn controller_choose(&mut self, entry: &Value, index: usize) -> Option<Outcome> {
        let label = self.controller_row(entry).map(|r| r.label).unwrap_or_default();
        match entry["controllers"].as_str() {
            Some("players") => return Some(self.open(Page::Players, label, index)),
            Some("bindings") => return Some(self.open_bindings(None, false, label, index)),
            Some("keys") => return Some(self.open_bindings(None, true, label, index)),
            Some("profiles") if self.pad_console().is_some() => return Some(self.open(Page::Profiles, label, index)),
            Some("hotkeys") => return Some(self.open(Page::Hotkeys, label, index)),
            Some("tester") => return Some(self.open_tester(label, index)),
            Some("reset") => return Some(Outcome::Bindings(self.read.bindings.reset_all())),
            // Rumble is a Galaxia switch shown only where a console shakes: A turns it as A turns every switch.
            Some("rumble") => {}
            Some(_) => return Some(Outcome::Nothing),
            None => {}
        }
        if entry.get("pad").is_some() || entry["pconsole"] == true {
            return self.controller_step(entry, 1);
        }
        if let Some(n) = entry["kept"].as_u64() {
            return Some(Outcome::Seat(Ask::Forget { player: n as usize }));
        }
        if let Some(profile) = entry["profile"].as_str() {
            let console = self.pad_console()?;
            return Some(self.open(Page::Profile(console, profile.to_owned()), profile.to_owned(), index));
        }
        if entry["newprofile"] == true {
            let console = self.pad_console()?;
            let from = self.read.bindings.console_default(&console);
            let prompt = fill(&self.cw("new_prompt"), &[("console", &self.console_name(&console))]);
            return Some(Outcome::Type { title: self.cw("new_title"), prompt, start: String::new(), typed: Typed::NewProfile { console, from } });
        }
        if let Some((console, profile)) = self.profile_page() {
            if entry["pbindings"] == true {
                return Some(self.open_bindings(Some((console, profile)), false, self.cw("bindings_title"), index));
            }
            if entry["pdefault"] == true {
                return Some(Outcome::Bindings(vec![self.read.bindings.choose_default(&console, &profile)]));
            }
            if *profile == self.read.bindings.default_profile {
                return Some(Outcome::Nothing);
            }
            if entry["prename"] == true {
                let prompt = fill(&self.cw("rename_prompt"), &[("profile", &profile)]);
                return Some(Outcome::Type { title: self.cw("rename_label"), prompt, start: profile.clone(), typed: Typed::Rename { console, profile } });
            }
            if entry["pdelete"] == true {
                let file = self.read.bindings.delete(&console, &profile);
                self.back();
                return Some(Outcome::Bindings(vec![file]));
            }
        }
        if let Some(action) = entry["hotkey"].as_str() {
            self.listening = if self.listening.as_deref() == Some(action) { None } else { Some(action.to_owned()) };
            return Some(Outcome::Shown);
        }
        None
    }

    /// A typed answer taken: profile actions, shader parameter search, or ScreenScraper sign-in steps.
    pub fn typed(&mut self, typed: &Typed, words: &str) -> Outcome {
        let trimmed = words.trim();
        match typed {
            Typed::SearchParameters => {
                self.param_search = trimmed.to_owned();
                return Outcome::Shown;
            }
            Typed::ScrapeUser => {
                if trimmed.is_empty() {
                    self.scrape.pending_user = None;
                    return Outcome::Nothing;
                }
                self.scrape.pending_user = Some(trimmed.to_owned());
                return Outcome::Type { title: "Log in".to_owned(), prompt: "Your ScreenScraper password.".to_owned(), start: String::new(), typed: Typed::ScrapePassword };
            }
            Typed::ScrapePassword => {
                let user = self.scrape.pending_user.take();
                return match user {
                    Some(user) if !words.is_empty() => Outcome::ScrapeSignIn { user, password: words.to_owned() },
                    _ => Outcome::Nothing,
                };
            }
            _ => {}
        }
        if trimmed.is_empty() {
            return Outcome::Nothing;
        }
        match typed {
            Typed::NewProfile { console, from } => Outcome::Bindings(vec![self.read.bindings.create(console, trimmed, from)]),
            Typed::Rename { console, profile } => {
                let file = self.read.bindings.rename(console, profile, trimmed);
                if let Some(last) = self.pages.last_mut() {
                    if last.0 == Page::Profile(console.clone(), profile.clone()) {
                        *last = (Page::Profile(console.clone(), trimmed.to_owned()), trimmed.to_owned(), last.2);
                    }
                }
                Outcome::Bindings(vec![file])
            }
            Typed::SearchParameters | Typed::ScrapeUser | Typed::ScrapePassword => Outcome::Nothing,
        }
    }

    /// The bindings page opened on a console's profile, or on the pad console's own, its first control focused.
    fn open_bindings(&mut self, on: Option<(String, String)>, keys: bool, label: String, index: usize) -> Outcome {
        let Some((console, profile)) = on.or_else(|| self.pad_console().map(|c| (c.clone(), self.read.bindings.console_default(&c)))) else {
            return Outcome::Nothing;
        };
        let variant = Self::default_variant_for(&console).to_owned();
        self.pad_scroll = [0, 0];
        self.header_focus = -1;
        self.binding = Some(Binding {
            console,
            profile,
            player: 1,
            focus: 0,
            capturing: false,
            testing: false,
            keys,
            sub: "bindings".to_owned(),
            variant,
            wizard: false,
            show_all_seats: false,
            zone: PaneZone::Main,
            side_cursor: 1,
            players_cursor: 0,
            hotkeys_cursor: 0,
            tester_cursor: 0,
        });
        let title = if keys { self.cw("keys_title") } else { label };
        self.open(Page::Bindings, title, index)
    }

    /// Opens the Controllers workspace directly on the Input & Rumble Tester subview.
    fn open_tester(&mut self, label: String, index: usize) -> Outcome {
        let console = self.pad_console().unwrap_or_else(|| "SNES".to_owned());
        let profile = self.read.bindings.console_default(&console);
        let variant = Self::default_variant_for(&console).to_owned();
        self.pad_scroll = [0, 0];
        self.header_focus = -1;
        self.held.clear();
        self.pushes.clear();
        self.keys_held.clear();
        self.binding = Some(Binding {
            console,
            profile,
            player: 1,
            focus: 0,
            capturing: false,
            testing: true,
            keys: false,
            sub: "tester".to_owned(),
            variant,
            wizard: false,
            show_all_seats: false,
            zone: PaneZone::Main,
            side_cursor: 3,
            players_cursor: 0,
            hotkeys_cursor: 0,
            tester_cursor: 0,
        });
        self.open(Page::Bindings, label, index)
    }

    /// Default layout variant key for consoles with switchable controller variants.
    pub(crate) fn default_variant_for(console: &str) -> &'static str {
        let lower = console.to_ascii_lowercase();
        if lower.contains("genesis") || lower.contains("mega drive") || lower == "md" {
            "md6"
        } else if lower.contains("playstation") && !lower.contains("2") || lower == "psx" || lower == "ps1" {
            "psx_ds"
        } else {
            ""
        }
    }

    /// Switchable controller variants for a console, if any (`(key, label)` pairs).
    pub(crate) fn variants_for(console: &str) -> &'static [(&'static str, &'static str)] {
        let lower = console.to_ascii_lowercase();
        if lower.contains("genesis") || lower.contains("mega drive") || lower == "md" {
            &[("md6", "6-Btn"), ("md3", "3-Btn")]
        } else if lower.contains("playstation") && !lower.contains("2") || lower == "psx" || lower == "ps1" {
            &[("psx_ds", "DualShock"), ("psx_digital", "Digital")]
        } else {
            &[]
        }
    }

    /// Controls visible for the active console and layout variant (filters 3-Btn Genesis / Digital PS1).
    pub(crate) fn variant_controls(&self, console: &str, variant: &str) -> Vec<String> {
        let all = self.controls_of(console);
        match variant {
            "md3" => all.into_iter().filter(|c| !matches!(c.as_str(), "X" | "Y" | "Z" | "Mode" | "L" | "R")).collect(),
            "psx_digital" => all.into_iter().filter(|c| !c.starts_with("Left") && !c.starts_with("Right") && c != "L3" && c != "R3").collect(),
            _ => all,
        }
    }

    /// The bindings page closed with its page, or a listening row's press let go: whether B was taken here.
    pub(crate) fn controller_back(&mut self) -> Option<bool> {
        if self.listening.take().is_some() {
            return Some(true);
        }
        let b = self.binding.as_mut()?;
        if b.capturing {
            b.capturing = false;
            b.wizard = false;
            return Some(true);
        }
        if b.testing && b.sub != "tester" {
            b.testing = false;
            self.held.clear();
            self.pushes.clear();
            self.keys_held.clear();
            return Some(true);
        }
        None
    }

    /// The help bar the bindings page and Hotkeys take.
    pub(crate) fn controller_help(&self) -> Option<crate::help::Screen> {
        use crate::help::Screen;
        if self.listening.is_some() {
            return Some(Screen::SettingsListening);
        }
        if matches!(self.page(), Some(Page::Hotkeys)) {
            return Some(Screen::SettingsHotkeys);
        }
        let b = self.binding.as_ref().filter(|_| matches!(self.page(), Some(Page::Bindings)))?;
        Some(if b.capturing {
            Screen::SettingsListening
        } else if b.testing {
            Screen::SettingsTesting
        } else if b.keys {
            Screen::SettingsKeys
        } else if self.players_of(&b.console) > 1 {
            Screen::SettingsBindings
        } else {
            Screen::SettingsBindingsOne
        })
    }

    /// The focused control of the bindings page.
    fn focused_control(&self) -> Option<String> {
        let b = self.binding.as_ref()?;
        self.variant_controls(&b.console, &b.variant).get(b.focus).cloned()
    }

    /// A control's pad binding in words; L2 and R2 fall back to their trigger and sticks default to physical axes.
    fn bound_pad(&self, b: &Binding, control: &str) -> Option<String> {
        let file_ctrl = self.file_control(control)?;
        let bound = self
            .choice(&b.console, b.player, &b.profile)
            .ok()
            .and_then(|choice| self.read.bindings.bound(&b.console, &choice, &file_ctrl))
            .map(|w| pad_words(&w));
        let trigger = self.description_at(&["controllers", "triggers", control]).as_str().map(|w| self.cw(w));
        match (bound, trigger) {
            (Some(b), Some(t)) if b != t => Some(fill(&self.cw("trigger_or"), &[("pad", &b), ("trigger", &t)])),
            (b, t) => b.or(t),
        }
    }

    fn binding_pane(&self, b: &Binding) -> Pane {
        let console = self.console_name(&b.console);
        if b.testing {
            let held: Vec<String> = self.held.iter().map(|c| self.control_words(c)).collect();
            let line = if held.is_empty() { self.cw("press_anything") } else { fill(&self.cw("held"), &[("list", &held.join(", "))]) };
            let player = fill(&self.cw("player"), &[("n", &b.player.to_string())]);
            return Pane {
                preview: Preview::Heading,
                caption: self.cw("testing"),
                sentence: format!("{console} · {player}"),
                lines: vec![line],
                muted: vec![self.cw("testing_muted")],
                tones: vec![Tone::Muted, Tone::Text],
                ..Pane::default()
            };
        }
        let Some(control) = self.focused_control() else {
            return Pane { sentence: fill(&self.cw("no_controls"), &[("console", &console)]), ..Pane::default() };
        };
        let name = self.control_words(&control);
        let mut lines = Vec::new();
        let mut tones = vec![Tone::Muted];
        let mut muted = Vec::new();
        let sentence = if b.keys {
            if b.capturing {
                lines.push(format!("{} {}", self.cw("listening_mark"), fill(&self.cw("listen_key"), &[("control", &name)])));
                tones.push(Tone::Attention);
            } else {
                lines.push(self.file_control(&control).and_then(|w| self.read.bindings.key(&b.console, &w)).map_or_else(|| self.cw("no_key"), |k| fill(&self.cw("bound_key"), &[("key", &k)])));
                tones.push(Tone::Text);
                muted.push(self.cw("keys_muted"));
            }
            format!("{console} · {} · {name}", self.cw("keyboard_tab"))
        } else {
            let player = (b.player > 1).then(|| fill(&self.cw("player"), &[("n", &b.player.to_string())]));
            let profile = (b.profile != self.read.bindings.default_profile).then(|| b.profile.clone());
            let place: Vec<String> = [Some(console.clone()), profile, player, Some(name.clone())].into_iter().flatten().collect();
            if b.capturing {
                lines.push(format!("{} {}", self.cw("listening_mark"), fill(&self.cw("listen_pad"), &[("control", &name)])));
                tones.push(Tone::Attention);
            } else {
                let words = match self.bound_pad(b, &control) {
                    Some(pad) if pad.ends_with(&self.cw("left_trigger")) || pad.ends_with(&self.cw("right_trigger")) => fill(&self.cw("bound_trigger"), &[("pad", &pad)]),
                    Some(pad) => fill(&self.cw("bound_button"), &[("pad", &pad)]),
                    None => self.cw("not_bound"),
                };
                lines.push(words);
                tones.push(Tone::Text);
            }
            if !b.capturing {
                muted.push(self.cw("pad_muted"));
            }
            place.join(" · ")
        };
        if let Some(conflict) = self.conflict_words(&b.console) {
            lines.push(format!("{} {conflict}", self.cw("warning_mark")));
            tones.push(Tone::Attention);
        }
        Pane { preview: Preview::Heading, caption: name, sentence, lines, muted, tones, ..Pane::default() }
    }

    /// The word the binding files give a control the drawing names by the core's button or a stick's way (Endymion's
    /// `bindings_controls`); none where Endymion names no such control.
    fn file_control(&self, control: &str) -> Option<String> {
        let words = self.chooser.as_ref().map_or(&[][..], |c| c.controls());
        let found = match controllers::control_number(control) {
            Some(n) => words.iter().find(|w| w.button == Some(n)),
            None => controllers::stick_way(control).and_then(|(axis, toward)| words.iter().find(|w| w.axis == Some(axis) && w.toward == toward)),
        };
        found.map(|w| w.word.clone())
    }

    fn conflict_words(&self, console: &str) -> Option<String> {
        let controls: Vec<(String, String)> = self.controls_of(console).into_iter().filter_map(|c| Some((self.file_control(&c)?, self.control_words(&c)))).collect();
        let found = self.read.bindings.conflicts(console, &controls, &self.actions());
        if found.is_empty() {
            return None;
        }
        let list: Vec<String> = found.iter().map(|(k, owners)| fill(&self.cw("clash"), &[("key", k), ("owners", &owners.join(&self.cw("and")))])).collect();
        Some(fill(&self.cw("conflict"), &[("console", &self.console_name(console)), ("list", &list.join("; "))]))
    }

    /// What the bindings page's drawing shows: the console's controller for the player, its controls, and each one's
    /// binding on its label.
    pub fn drawn(&self) -> Option<Drawn> {
        let b = self.binding.as_ref().filter(|_| matches!(self.page(), Some(Page::Bindings)))?;
        let console = self.read.consoles.console(&b.console)?;
        let controls = controllers::controls(&console.controllers);
        let drawing = controllers::drawing_on(console, b.player).unwrap_or_default().to_owned();
        let choice = self.choice(&b.console, b.player, &b.profile).ok();
        let texts = controls
            .iter()
            .map(|c| {
                if b.keys {
                    self.file_control(c).and_then(|w| self.read.bindings.key(&b.console, &w)).unwrap_or_default()
                } else {
                    self.file_control(c)
                        .and_then(|w| {
                            let bound = choice.as_ref().and_then(|ch| self.read.bindings.bound(&b.console, ch, &w))?;
                            (!controllers::is_button(c) && pad_words(&bound) == pad_words(&w))
                                .then(String::new)
                                .or_else(|| Some(pad_words(&bound)))
                        })
                        .unwrap_or_default()
                }
            })
            .collect();
        let first = if b.keys { self.cw("keyboard_tab") } else { fill(&self.cw("player"), &[("n", &b.player.to_string())]) };
        let consoles: Vec<&Console> = self.pad_consoles();
        let at = consoles.iter().position(|c| c.console == b.console).unwrap_or(0);
        let mut tabs = vec![first];
        tabs.extend(consoles[at..].iter().chain(consoles[..at].iter()).map(|c| c.name.clone()));
        Some(Drawn {
            drawing,
            controls,
            texts,
            focus: if b.testing { -1 } else { b.focus as i32 },
            held: self.held.clone(),
            pushes: if b.testing { self.pushes.clone() } else { Vec::new() },
            tabs,
            caption: self.cw("caption"),
            name: String::new(),
        })
    }

    /// Whether the bindings page is shown.
    pub fn binding_open(&self) -> bool {
        self.binding.is_some() && matches!(self.page(), Some(Page::Bindings))
    }

    /// A press or stick tilt newly active while listening: bits 0..27 map to SDL buttons, 30..=39 to triggers/sticks.
    pub fn heard_down(&mut self, down: u64) -> Outcome {
        if down == 0 {
            return Outcome::Nothing;
        }
        if down & LEFT_TRIGGER_BIT != 0 {
            return self.heard_pad(Some(30), Some("L2"));
        }
        if down & RIGHT_TRIGGER_BIT != 0 {
            return self.heard_pad(Some(31), Some("R2"));
        }
        let bit = down.trailing_zeros() as i32;
        if (0..27).contains(&bit) || (32..=39).contains(&bit) {
            return self.heard_pad(Some(bit), None);
        }
        Outcome::Nothing
    }

    /// What the tester lights: controls held via keyboard or via the player's pad across all 24 bound controls.
    pub fn held_from(&self, seated: &Seated) -> Result<Vec<String>, String> {
        let Some(b) = self.binding.as_ref().filter(|b| b.testing) else { return Ok(Vec::new()) };
        let pad = self.tester_pad(seated, b.player);
        let bound = match (pad, self.chooser.as_ref()) {
            (Some(_), Some(chooser)) => chooser.bound(&b.console, b.player).map_err(|e| unbound(&e))?,
            _ => [-1; 24],
        };
        let code_active = |pad: &Connected, code: i32| -> bool {
            match code {
                0..=26 => pad.buttons & (1u32 << code) != 0,
                30 => pad.buttons & (LEFT_TRIGGER_BIT as u32) != 0,
                31 => pad.buttons & (RIGHT_TRIGGER_BIT as u32) != 0,
                32 => -pad.axes[1] > seated.deadzone,
                33 => pad.axes[1] > seated.deadzone,
                34 => -pad.axes[0] > seated.deadzone,
                35 => pad.axes[0] > seated.deadzone,
                36 => -pad.axes[3] > seated.deadzone,
                37 => pad.axes[3] > seated.deadzone,
                38 => -pad.axes[2] > seated.deadzone,
                39 => pad.axes[2] > seated.deadzone,
                _ => false,
            }
        };
        let mut held = Vec::new();
        for control in self.controls_of(&b.console) {
            let by_key = self.file_control(&control).and_then(|w| self.read.bindings.key(&b.console, &w)).is_some_and(|k| self.keys_held.iter().any(|h| h.eq_ignore_ascii_case(&k)));
            let by_pad = pad.is_some_and(|pad| {
                let code = controllers::control_index(&control).and_then(|i| bound.get(i).copied()).unwrap_or(-1);
                let active = code_active(pad, code);
                if controllers::is_button(&control) {
                    active
                        || (code < 30 && control == "L2" && pad.buttons & (LEFT_TRIGGER_BIT as u32) != 0)
                        || (code < 30 && control == "R2" && pad.buttons & (RIGHT_TRIGGER_BIT as u32) != 0)
                } else if code >= 0 {
                    active
                } else {
                    false
                }
            });
            if by_key || by_pad {
                held.push(control);
            }
        }
        Ok(held)
    }

    /// How far the tester sees each control pushed, in the controls' order: a stick's directions by the page's player's
    /// stick, so the drawing's knob stands where the stick does; every other control 0.
    pub fn pushes_from(&self, seated: &Seated) -> Vec<f64> {
        let Some(b) = self.binding.as_ref().filter(|b| b.testing) else { return Vec::new() };
        let pad = self.tester_pad(seated, b.player);
        self.controls_of(&b.console).iter().map(|c| pad.map_or(0.0, |p| controllers::stick_push(c, &p.axes))).collect()
    }

    /// The pad seated as a player, if one is connected there.
    fn tester_pad<'a>(&self, seated: &'a Seated, player: u32) -> Option<&'a Connected> {
        seated.pads.iter().find(|p| p.player == player as usize)
    }

    /// A key down or up on the keyboard while the tester runs, by the binding files' word for it: what is held then;
    /// Endymion's failure to give the pad's bindings in words, nothing lit.
    pub fn tester_key(&mut self, word: &str, down: bool) -> Result<bool, String> {
        if !self.testing() {
            return Ok(false);
        }
        self.keys_held.retain(|k| !k.eq_ignore_ascii_case(word));
        if down {
            self.keys_held.push(word.to_owned());
        }
        let seated = self.seats.clone();
        let held = self.held_from(&seated);
        self.held = held.clone().unwrap_or_default();
        held.map(|_| true)
    }

    /// A direction on the bindings page (`dx`, `dy`, one of the four): the nearest declared control that way on the
    /// drawing, as Mistress's page moved; false, and the focus kept, where nothing lies that way.
    pub fn binding_move(&mut self, dx: i32, dy: i32) -> bool {
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing && !b.testing) else { return false };
        let controls = self.controls_of(&b.console);
        let file = self.read.consoles.console(&b.console).and_then(|c| controllers::drawing_on(c, b.player));
        let (drawing, _) = emusen_kit_core::controller::drawing_for(file, &controls);
        let Some(next) = emusen_kit_core::controller::toward(&drawing, &controls, b.focus, f64::from(dx), f64::from(dy)) else { return false };
        if let Some(b) = self.binding.as_mut() {
            b.focus = next;
        }
        true
    }

    /// A control focused by the pointer.
    pub fn binding_focus(&mut self, index: usize) -> bool {
        let count = self.binding.as_ref().map(|b| self.variant_controls(&b.console, &b.variant).len()).unwrap_or(0);
        match self.binding.as_mut().filter(|b| !b.capturing && !b.testing && index < count) {
            Some(b) => {
                b.focus = index;
                self.header_focus = -1;
                true
            }
            None => false,
        }
    }

    /// Whether the Controllers workspace is currently on the Button & Key Mapping sub-view.
    pub fn binding_on_mapping(&self) -> bool {
        self.binding.as_ref().is_some_and(|b| !b.testing && (b.sub.is_empty() || b.sub == "bindings"))
    }

    /// Steps focus sequentially across the displayed variant mapping rows (`-1` up, `+1` down).
    pub fn binding_list_step(&mut self, dy: i32) -> bool {
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing && !b.testing) else { return false };
        let count = self.variant_controls(&b.console, &b.variant).len();
        let next = if dy < 0 {
            b.focus.checked_sub(1)
        } else if dy > 0 && b.focus + 1 < count {
            Some(b.focus + 1)
        } else {
            None
        };
        next.is_some_and(|idx| self.binding_focus(idx))
    }

    /// Directional move on Eclipse pad pages, stepping into `#12` header pills above top controls.
    pub fn binding_step(&mut self, dx: i32, dy: i32) -> bool {
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing && !b.testing).cloned() else { return false };
        if self.header_focus >= 0 {
            if dy > 0 {
                self.header_focus = -1;
                return true;
            }
            let count = (self.players_of(&b.console).max(1) + 1) as i32;
            if dx != 0 && !b.keys {
                self.header_focus = (self.header_focus + dx).rem_euclid(count);
                return true;
            }
            return false;
        }
        if self.binding_move(dx, dy) {
            return true;
        }
        if !b.keys && dy < 0 {
            self.header_focus = 0;
            return true;
        }
        false
    }

    /// Activates the focused `#12` header pill or starts binding capture on the focused control.
    pub fn binding_enter(&mut self) -> (bool, bool) {
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing && !b.testing).cloned() else { return (false, false) };
        if self.header_focus >= 0 && !b.keys {
            let max_players = self.players_of(&b.console).max(1) as i32;
            let changed = if self.header_focus < max_players {
                self.binding_player((self.header_focus + 1) as u32)
            } else {
                self.binding_shoulder(1)
            };
            return (changed, false);
        }
        (false, self.binding_accept())
    }

    /// The shoulders on the bindings page: the console before or after, its own default profile, its first control.
    pub fn binding_shoulder(&mut self, by: i32) -> bool {
        let consoles: Vec<String> = self.pad_consoles().iter().map(|c| c.console.clone()).collect();
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing && !b.testing) else { return false };
        let at = consoles.iter().position(|c| *c == b.console).unwrap_or(0);
        let Some(next) = consoles.get((at as i64 + i64::from(by)).rem_euclid(consoles.len().max(1) as i64) as usize).cloned() else { return false };
        let profile = self.read.bindings.console_default(&next);
        let players = self.players_of(&next).max(1);
        let variant = Self::default_variant_for(&next).to_owned();
        let b = self.binding.as_mut().expect("a bindings page");
        *b = Binding {
            player: b.player.min(players),
            profile,
            console: next,
            focus: 0,
            capturing: false,
            testing: false,
            keys: b.keys,
            sub: b.sub.clone(),
            variant,
            wizard: false,
            show_all_seats: b.show_all_seats,
            zone: b.zone,
            side_cursor: b.side_cursor,
            players_cursor: b.players_cursor,
            hotkeys_cursor: b.hotkeys_cursor,
            tester_cursor: b.tester_cursor,
        };
        self.pad_scroll = [0, 0];
        true
    }

    /// Selects a player seat (`1..=players`) on Controller bindings (`#12`), supporting 4+ player consoles.
    pub fn binding_player(&mut self, player: u32) -> bool {
        let Some(b) = self.binding.as_ref().filter(|b| !b.keys && !b.capturing && !b.testing) else { return false };
        let max = self.players_of(&b.console).max(1);
        if player < 1 || player > max || b.player == player {
            return false;
        }
        if let Some(page) = self.binding.as_mut() {
            page.player = player;
        }
        true
    }

    /// Cycles player seat across `1..=max_players` (`+1` RT forward, `-1` LT backward) in Gamepad mode.
    pub fn binding_step_player(&mut self, by: i32) -> bool {
        let Some(b) = self.binding.as_ref().filter(|b| !b.keys && !b.capturing && !b.testing) else { return false };
        let max = self.players_of(&b.console).max(1);
        if max <= 1 {
            return false;
        }
        let next = ((i64::from(b.player) - 1 + i64::from(by)).rem_euclid(i64::from(max)) + 1) as u32;
        self.binding_player(next)
    }

    /// Switches Controller bindings or Keyboard keys directly to `console`.
    pub fn binding_console(&mut self, console: &str) -> bool {
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing && !b.testing) else { return false };
        if b.console == console || !self.pad_consoles().iter().any(|c| c.console == console) {
            return false;
        }
        let profile = self.read.bindings.console_default(console);
        let players = self.players_of(console).max(1);
        let variant = Self::default_variant_for(console).to_owned();
        let b = self.binding.as_mut().expect("a bindings page");
        *b = Binding {
            player: b.player.min(players),
            profile,
            console: console.to_owned(),
            focus: 0,
            capturing: false,
            testing: false,
            keys: b.keys,
            sub: b.sub.clone(),
            variant,
            wizard: false,
            show_all_seats: b.show_all_seats,
            zone: b.zone,
            side_cursor: b.side_cursor,
            players_cursor: b.players_cursor,
            hotkeys_cursor: b.hotkeys_cursor,
            tester_cursor: b.tester_cursor,
        };
        self.pad_scroll = [0, 0];
        self.header_focus = -1;
        true
    }

    /// Switches the Controllers 3-col workspace subview (`"players"`, `"bindings"`, `"hotkeys"`, `"tester"`).
    pub fn binding_set_sub(&mut self, sub: &str) -> bool {
        let Some(b) = self.binding.as_mut() else { return false };
        let target = match sub {
            "players" | "bindings" | "hotkeys" | "tester" => sub,
            _ => return false,
        };
        b.capturing = false;
        b.wizard = false;
        self.listening = None;
        b.sub = target.to_owned();
        b.testing = target == "tester";
        if !b.testing {
            self.held.clear();
            self.pushes.clear();
            self.keys_held.clear();
        }
        true
    }

    /// Switches between Gamepad (`false`) and Keyboard (`true`) mapping modes in the Controllers workspace.
    pub fn binding_set_mode(&mut self, keys: bool) -> bool {
        let Some(b) = self.binding.as_mut().filter(|b| !b.capturing) else { return false };
        b.keys = keys;
        b.sub = "bindings".to_owned();
        b.testing = false;
        b.focus = 0;
        b.wizard = false;
        self.pad_scroll = [0, 0];
        self.header_focus = -1;
        true
    }

    /// Switches the controller hardware variant (e.g. Genesis `md6`/`md3`, PS1 `psx_ds`/`psx_digital`).
    pub fn binding_set_variant(&mut self, variant: &str) -> bool {
        let Some(console) = self.binding.as_ref().map(|b| b.console.clone()) else { return false };
        let allowed = Self::variants_for(&console);
        if !allowed.iter().any(|(k, _)| *k == variant) {
            return false;
        }
        let count = self.variant_controls(&console, variant).len();
        if let Some(b) = self.binding.as_mut() {
            b.variant = variant.to_owned();
            if b.focus >= count {
                b.focus = 0;
            }
            b.capturing = false;
            b.wizard = false;
        }
        true
    }

    /// Selects a named profile for the active console in the Controllers workspace.
    pub fn binding_set_profile(&mut self, name: &str) -> bool {
        let Some(console) = self.binding.as_ref().map(|b| b.console.clone()) else { return false };
        if !self.read.bindings.profiles(&console).iter().any(|p| p == name) {
            return false;
        }
        if let Some(b) = self.binding.as_mut() {
            b.profile = name.to_owned();
            b.capturing = false;
            b.wizard = false;
        }
        true
    }

    /// Prompts for a new profile name cloned from the active console profile.
    pub fn binding_new_profile(&mut self) -> Outcome {
        let Some(b) = self.binding.as_ref() else { return Outcome::Nothing };
        let console = b.console.clone();
        let from = b.profile.clone();
        let prompt = fill(&self.cw("new_prompt"), &[("console", &self.console_name(&console))]);
        Outcome::Type { title: self.cw("new_title"), prompt, start: String::new(), typed: Typed::NewProfile { console, from } }
    }

    /// Makes the currently selected profile the console's default profile.
    pub fn binding_make_default_profile(&mut self) -> Outcome {
        let Some(b) = self.binding.as_ref() else { return Outcome::Nothing };
        let (console, profile) = (b.console.clone(), b.profile.clone());
        Outcome::Bindings(vec![self.read.bindings.choose_default(&console, &profile)])
    }

    /// Deletes the currently selected non-default profile and switches back to the console default.
    pub fn binding_delete_profile(&mut self) -> Outcome {
        let Some(b) = self.binding.as_ref() else { return Outcome::Nothing };
        if b.profile == self.read.bindings.default_profile {
            return Outcome::Nothing;
        }
        let (console, profile) = (b.console.clone(), b.profile.clone());
        let file = self.read.bindings.delete(&console, &profile);
        let fallback = self.read.bindings.console_default(&console);
        if let Some(page) = self.binding.as_mut() {
            page.profile = fallback;
        }
        Outcome::Bindings(vec![file])
    }

    /// Starts Step-Through rebind wizard from the first control of the active console.
    pub fn binding_start_wizard(&mut self) -> bool {
        let Some(b) = self.binding.as_ref().filter(|b| !b.testing).cloned() else { return false };
        let controls = self.variant_controls(&b.console, &b.variant);
        if controls.is_empty() {
            return false;
        }
        if let Some(page) = self.binding.as_mut() {
            page.focus = 0;
            page.zone = PaneZone::Main;
            page.capturing = true;
            page.wizard = true;
        }
        true
    }

    /// Resets all controls for the active console/mode back to defaults.
    pub fn binding_reset_all(&mut self) -> Outcome {
        let Some(b) = self.binding.clone() else { return Outcome::Nothing };
        if let Some(page) = self.binding.as_mut() {
            page.capturing = false;
            page.wizard = false;
        }
        let controls = self.variant_controls(&b.console, &b.variant);
        let mut files = Vec::new();
        if b.keys {
            for c in &controls {
                if let Some(word) = self.file_control(c) {
                    let f = self.read.bindings.reset_key(&b.console, &word);
                    if !files.contains(&f) {
                        files.push(f);
                    }
                }
            }
        } else if let Ok(choice) = self.choice(&b.console, b.player, &b.profile) {
            for c in &controls {
                if let Some(word) = self.file_control(c) {
                    let f = self.read.bindings.reset_button(&b.console, b.player, &choice, &word);
                    if !files.contains(&f) {
                        files.push(f);
                    }
                }
            }
        }
        if files.is_empty() {
            Outcome::Bindings(self.read.bindings.reset_all())
        } else {
            Outcome::Bindings(files)
        }
    }

    /// Toggles expanded Players 5-8 seats in the Players & Seats subview.
    pub fn binding_toggle_all_seats(&mut self) -> bool {
        let Some(b) = self.binding.as_mut() else { return false };
        b.show_all_seats = !b.show_all_seats;
        true
    }

    /// Cycles the connected controller on `seat` to the next player seat (1..=8).
    pub fn binding_swap_seat(&mut self, seat: usize) -> Outcome {
        let max_seats = if self.binding.as_ref().is_some_and(|b| b.show_all_seats) { 8 } else { 4 };
        if let Some(pad) = self.seats.pads.iter().find(|p| p.player == seat).cloned() {
            let next = (seat % max_seats) + 1;
            return Outcome::Seat(Ask::Move { key: pad.key, player: next });
        }
        if let Some(pad) = self.seats.pads.first().cloned() {
            return Outcome::Seat(Ask::Move { key: pad.key, player: seat.clamp(1, 8) });
        }
        Outcome::Nothing
    }

    /// Forgets a disconnected controller's reserved seat.
    pub fn binding_forget_seat(&mut self, seat: usize) -> Outcome {
        Outcome::Seat(Ask::Forget { player: seat.clamp(1, 8) })
    }

    /// Steps KeyboardPlayer setting (1..=8) from the Players & Seats subview.
    pub fn binding_step_keyboard_player(&mut self, by: i32) -> Outcome {
        let cur = self.app_setting("AppSettings KeyboardPlayer", "1").parse::<i32>().unwrap_or(1);
        let next = ((cur - 1 + by).rem_euclid(8)) + 1;
        crate::settings::set_at(&mut self.read.app, "KeyboardPlayer", json!(next));
        Outcome::Saved(crate::settings::Model::App, self.read.app.clone())
    }

    /// Begins listening for a new keyboard key for global hotkey `action`.
    pub fn binding_listen_hotkey(&mut self, action: &str) -> bool {
        if !self.actions().iter().any(|(a, _)| a == action) {
            return false;
        }
        self.listening = if self.listening.as_deref() == Some(action) { None } else { Some(action.to_owned()) };
        true
    }

    /// Cycles the Guide-button chord for global hotkey `action`, or cycles GuideChords mode when `action == "__mode__"`.
    pub fn binding_cycle_hotkey_chord(&mut self, action: &str) -> bool {
        if action == "__mode__" {
            let cur = self.app_setting("AppSettings GuideChords", "Auto");
            let next = match cur.as_str() {
                "Auto" => "On",
                "On" => "Off",
                _ => "Auto",
            };
            self.read.app["GuideChords"] = json!(next);
            return true;
        }
        if !self.actions().iter().any(|(a, _)| a == action) {
            return false;
        }
        let cur = self.hotkey_chords.get(action).map(String::as_str).unwrap_or("None");
        let idx = GUIDE_CHORD_CHOICES.iter().position(|c| *c == cur).unwrap_or(GUIDE_CHORD_CHOICES.len() - 1);
        let next = GUIDE_CHORD_CHOICES[(idx + 1) % GUIDE_CHORD_CHOICES.len()];
        self.hotkey_chords.insert(action.to_owned(), next.to_owned());
        true
    }

    /// Resets global hotkeys and Guide-button chords to defaults.
    pub fn binding_reset_hotkeys(&mut self) -> Outcome {
        self.listening = None;
        self.hotkey_chords = default_hotkey_chords();
        self.read.bindings.hotkeys = self.read.bindings.hotkey_defaults.clone();
        Outcome::Bindings(vec![File::Hotkeys])
    }

    /// Steps which player seat is under inspection in the Input & Rumble Tester.
    pub fn binding_step_tester_seat(&mut self) -> bool {
        let Some(console) = self.binding.as_ref().map(|b| b.console.clone()) else { return false };
        let max_p = self.players_of(&console).max(4);
        if let Some(b) = self.binding.as_mut() {
            b.player = (b.player % max_p) + 1;
            return true;
        }
        false
    }

    /// Records a haptic motor test pulse request (`"Strong"` or `"Weak"`) when rumble is enabled.
    pub fn binding_test_rumble(&mut self, motor: &str) -> bool {
        if self.app_setting("AppSettings Rumble", "true") != "true" {
            return false;
        }
        let m = if motor.eq_ignore_ascii_case("weak") { "Weak" } else { "Strong" };
        self.last_rumble_test = format!("{m} motor test pulse [Planned]");
        true
    }

    /// Navigates among Players (0), Buttons (1), Keyboard keys (2), Hotkeys (3), and Profiles (4).
    pub fn binding_nav(&mut self, tab: i32) -> bool {
        if self.from_card {
            return false;
        }
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing && !b.testing && matches!(self.page(), Some(Page::Bindings))).cloned() else {
            return false;
        };
        let rows: Vec<(String, usize, String)> = self.description_at(&["sections"])[0]["rows"]
            .as_array()
            .map(|list| {
                list.iter()
                    .enumerate()
                    .filter_map(|(i, r)| {
                        let key = r["controllers"].as_str()?.to_owned();
                        let label = self.controller_row(r).map(|row| row.label).unwrap_or_default();
                        Some((key, i, label))
                    })
                    .collect()
            })
            .unwrap_or_default();
        match tab {
            1 | 2 => {
                let want_keys = tab == 2;
                if b.keys == want_keys {
                    return false;
                }
                let title = self.cw(if want_keys { "keys_title" } else { "bindings_title" });
                if let Some(page) = self.binding.as_mut() {
                    page.keys = want_keys;
                    page.focus = 0;
                }
                if let Some(last) = self.pages.last_mut() {
                    last.1 = title;
                }
                self.pad_scroll = [0, 0];
                self.header_focus = -1;
                true
            }
            0 | 3 | 4 => {
                let (key, page) = match tab {
                    0 => ("players", Page::Players),
                    3 => ("hotkeys", Page::Hotkeys),
                    _ => ("profiles", Page::Profiles),
                };
                let (at, label) = rows.iter().find(|(k, _, _)| k == key).map_or((0, String::new()), |(_, i, l)| (*i, l.clone()));
                self.stepped_console = Some(b.console);
                self.binding = None;
                self.pad_scroll = [0, 0];
                self.header_focus = -1;
                self.choose_section(0);
                self.pages = vec![(page, label, at)];
                self.focused_row = 0;
                true
            }
            _ => false,
        }
    }

    /// Steps across the five controller sub-navigation tabs (`Players`..`Profiles`) on `#12`.
    pub fn binding_page_step(&mut self, by: i32) -> bool {
        let Some(b) = self.binding.as_ref() else { return false };
        let cur = if b.keys { 2 } else { 1 };
        self.binding_nav((cur + by).rem_euclid(5))
    }

    /// Returns directly to the Controllers settings root when clicking Settings in the header breadcrumb.
    pub fn binding_settings(&mut self) -> bool {
        if self.from_card || self.binding.as_ref().is_none_or(|b| b.capturing || b.testing) {
            return false;
        }
        self.binding = None;
        self.pad_scroll = [0, 0];
        self.header_focus = -1;
        self.choose_section(0);
        self.pages.clear();
        true
    }

    /// A on the bindings page: listens for a press or stick tilt for any control in both Gamepad and Keyboard modes.
    pub fn binding_accept(&mut self) -> bool {
        if self.focused_control().is_none() {
            return false;
        }
        let Some(b) = self.binding.as_mut().filter(|b| !b.testing) else { return false };
        b.capturing = true;
        true
    }

    /// One of the page's declared actions: Y resets, X clears or steps player, Select toggles tester.
    pub fn binding_act(&mut self, action: &str) -> Outcome {
        let Some(control) = self.focused_control() else { return Outcome::Nothing };
        let Some(b) = self.binding.clone().filter(|b| !b.capturing) else { return Outcome::Nothing };
        match action {
            crate::help::RESET if b.keys => match self.file_control(&control) {
                Some(word) => Outcome::Bindings(vec![self.read.bindings.reset_key(&b.console, &word)]),
                None => Outcome::Failed(unworded(&control)),
            },
            crate::help::RESET => match (self.file_control(&control), self.choice(&b.console, b.player, &b.profile)) {
                (Some(word), Ok(choice)) => Outcome::Bindings(vec![self.read.bindings.reset_button(&b.console, b.player, &choice, &word)]),
                (None, _) => Outcome::Failed(unworded(&control)),
                (_, Err(words)) => Outcome::Failed(words),
            },
            crate::help::CLEAR if b.keys => match self.file_control(&control) {
                Some(word) => Outcome::Bindings(vec![self.read.bindings.clear_key(&b.console, &word)]),
                None => Outcome::Failed(unworded(&control)),
            },
            crate::help::CLEAR => match (self.file_control(&control), self.choice(&b.console, b.player, &b.profile)) {
                (Some(word), Ok(choice)) => Outcome::Bindings(vec![self.read.bindings.unbind(&b.console, b.player, &choice, &word)]),
                (None, _) => Outcome::Failed(unworded(&control)),
                (_, Err(words)) => Outcome::Failed(words),
            },
            crate::help::PLAYER if !b.keys => {
                let players = self.players_of(&b.console);
                if let Some(page) = self.binding.as_mut() {
                    page.player = page.player % players + 1;
                }
                Outcome::Shown
            }
            crate::help::TEST if !b.keys => {
                if let Some(page) = self.binding.as_mut() {
                    page.testing = !page.testing;
                }
                self.held.clear();
                self.pushes.clear();
                self.keys_held.clear();
                Outcome::Shown
            }
            _ => Outcome::Nothing,
        }
    }

    /// Advances Step-Through wizard to the next control, or finishes the wizard when done.
    fn advance_wizard(&mut self) {
        let Some(b) = self.binding.as_ref().filter(|b| b.wizard).cloned() else { return };
        let controls = self.variant_controls(&b.console, &b.variant);
        let next = (b.focus + 1 < controls.len()).then_some(b.focus + 1);
        if let Some(page) = self.binding.as_mut() {
            if let Some(idx) = next {
                page.focus = idx;
                page.capturing = true;
            } else {
                page.capturing = false;
                page.wizard = false;
            }
        }
    }

    /// Gamepad input heard while listening (SDL button 0..26, trigger 30..31, or stick direction 32..39).
    pub fn heard_pad(&mut self, pad: Option<i32>, trigger: Option<&str>) -> Outcome {
        let Some(control) = self.focused_control() else { return Outcome::Nothing };
        let Some(b) = self.binding.clone().filter(|b| b.capturing && !b.keys) else { return Outcome::Nothing };
        if let Some(page) = self.binding.as_mut() {
            page.capturing = false;
        }
        let Some(file_ctrl) = self.file_control(&control) else { return Outcome::Failed(unworded(&control)) };
        let choice = match self.choice(&b.console, b.player, &b.profile) {
            Ok(choice) => choice,
            Err(words) => return Outcome::Failed(words),
        };
        let outcome = match (pad, trigger) {
            // A trigger pulled for L2 or R2 binds it alone, as the trigger is always read (EmuSen_Input.md §7.3).
            (_, Some(t)) if t == control => Outcome::Bindings(vec![self.read.bindings.unbind(&b.console, b.player, &choice, &file_ctrl)]),
            (Some(button), _) => Outcome::Bindings(vec![self.read.bindings.rebind(&b.console, b.player, &choice, &file_ctrl, button)]),
            _ => Outcome::Shown,
        };
        if b.wizard && matches!(outcome, Outcome::Bindings(_)) {
            self.advance_wizard();
        }
        outcome
    }

    /// The key heard while the keyboard's page or a hotkey listens, in the binding files' word for it; none for Escape,
    /// which cancels.
    pub fn heard_key(&mut self, key: Option<&str>) -> Outcome {
        if let Some(action) = self.listening.take() {
            return match key {
                Some(k) => Outcome::Bindings(self.read.bindings.rebind_hotkey(&action, k)),
                None => Outcome::Shown,
            };
        }
        let Some(control) = self.focused_control() else { return Outcome::Nothing };
        let Some(b) = self.binding.clone().filter(|b| b.capturing && b.keys) else { return Outcome::Nothing };
        if let Some(page) = self.binding.as_mut() {
            page.capturing = false;
            if key.is_none() {
                page.wizard = false;
            }
        }
        let outcome = match key {
            Some(k) => match self.file_control(&control) {
                Some(word) => Outcome::Bindings(self.read.bindings.rebind_key(&b.console, &word, k)),
                None => Outcome::Failed(unworded(&control)),
            },
            None => Outcome::Shown,
        };
        if b.wizard && key.is_some() && matches!(outcome, Outcome::Bindings(_)) {
            self.advance_wizard();
        }
        outcome
    }

    /// X on a hotkey's row: its key cleared.
    pub fn clear_hotkey(&mut self, index: usize) -> Outcome {
        let entries = self.controller_entries(&Page::Hotkeys).unwrap_or_default();
        match entries.get(index).and_then(|e| e["hotkey"].as_str()) {
            Some(action) if matches!(self.page(), Some(Page::Hotkeys)) => Outcome::Bindings(vec![self.read.bindings.clear_hotkey(action)]),
            _ => Outcome::Nothing,
        }
    }

    /// Whether a press is listened for, so the keyboard's keys are the page's.
    pub fn listening(&self) -> bool {
        self.listening.is_some() || self.binding.as_ref().is_some_and(|b| b.capturing && matches!(self.page(), Some(Page::Bindings)))
    }

    /// Whether the pad's page listens for a gamepad's button.
    pub fn listening_pad(&self) -> bool {
        self.binding.as_ref().is_some_and(|b| b.capturing && !b.keys && matches!(self.page(), Some(Page::Bindings)))
    }

    /// How long B is held to leave the tester, since a short press of B is a button being tried.
    pub fn tester_hold_ms(&self) -> i32 {
        self.description_at(&["controllers", "tester_hold_ms"]).as_i64().map_or(0, |ms| ms as i32)
    }

    /// Whether the tester runs.
    pub fn testing(&self) -> bool {
        self.binding.as_ref().is_some_and(|b| b.testing && matches!(self.page(), Some(Page::Bindings)))
    }

    /// The bindings models saved: the files a change touched.
    pub fn bindings_files(files: &[File]) -> Vec<u32> {
        files.iter().map(|f| match f {
            File::Keys => emusen_platform_client::bindings::consts::KEYS,
            File::Gamepad => emusen_platform_client::bindings::consts::GAMEPAD,
            File::Profiles => emusen_platform_client::bindings::consts::PROFILES,
            File::Hotkeys => emusen_platform_client::bindings::consts::HOTKEYS,
        }).collect()
    }

    /// The model of a file, as it stands.
    pub fn bindings_model(bindings: &Bindings, file: File) -> &Value {
        match file {
            File::Keys => &bindings.keys,
            File::Gamepad => &bindings.gamepad,
            File::Profiles => &bindings.profiles,
            File::Hotkeys => &bindings.hotkeys,
        }
    }
}

/// A row of the Pause Card's Game Options ▸ Controllers (EmuSen_Interface.md §20.3), with its pane's words, as the card
/// draws it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameRow {
    pub key: String,
    pub label: String,
    pub value: String,
    pub steps: bool,
    pub opens: bool,
    pub dimmed: bool,
    pub section_end: bool,
    pub sentence: String,
    pub muted: String,
    pub muted_eclipse: String,
}

impl GameRow {
    pub fn to_json(&self) -> Value {
        json!({ "key": self.key, "label": self.label, "value": self.value, "steps": self.steps, "opens": self.opens,
                "dimmed": self.dimmed, "sectionEnd": self.section_end, "sentence": self.sentence, "muted": self.muted, "mutedEclipse": self.muted_eclipse })
    }

    /// The rows as `SettingsModel.cardControllers` gives them.
    pub fn list(v: &Value) -> Vec<GameRow> {
        let text = |r: &Value, k: &str| r[k].as_str().unwrap_or_default().to_owned();
        v.as_array()
            .into_iter()
            .flatten()
            .map(|r| GameRow {
                key: text(r, "key"),
                label: text(r, "label"),
                value: text(r, "value"),
                steps: r["steps"] == true,
                opens: r["opens"] == true,
                dimmed: r["dimmed"] == true,
                section_end: r["sectionEnd"] == true,
                sentence: text(r, "sentence"),
                muted: text(r, "muted"),
                muted_eclipse: text(r, "mutedEclipse"),
            })
            .collect()
    }
}

/// The card's Bindings: the door that opens Settings' drawing page over the card.
pub const CARD_BINDINGS: &str = "cardBindings";
/// The card's Swap Players, which the card's own Swap carries out.
pub const SWAP: &str = "gswap";

impl SettingsView {
    fn card_word(&self, name: &str) -> String {
        self.description_at(&["controllers", "card", name]).as_str().unwrap_or_default().to_owned()
    }

    /// The game's console and file while one runs.
    fn running_game(&self) -> Option<(String, String)> {
        let game = self.facts["game"].as_str().filter(|g| !g.is_empty())?.to_owned();
        Some((self.running_console()?, game))
    }

    /// The profile the running game plays with, as Endymion resolves it; its failure in words.
    fn game_profile(&self, console: &str, game: &str) -> Result<String, String> {
        let b = &self.read.bindings;
        match &self.chooser {
            Some(c) => c.choose(&b.gamepad, &b.profiles, console, 1, None, Some(game)).map(|choice| choice.profile).map_err(|e| unchosen(&e)),
            None => Ok(b.console_default(console)),
        }
    }

    /// The card's page: each player the console's ports hold (two at least) with the pad they play on, the game's
    /// profile, the drawing, and the swap (Mistress's `GameControllerRows`).
    pub fn game_rows(&self) -> Vec<GameRow> {
        let mut rows = Vec::new();
        let running = self.running_game();
        let players = running.as_ref().map_or(1, |(c, _)| self.players_of(c)).max(2);
        // A failure leaves the rows without a profile; `controllers_problem` says it (EmuSen_Qt.md §7.7.H8).
        let profile = running.as_ref().and_then(|(c, g)| self.game_profile(c, g).ok());
        let profile_words = profile.as_ref().map(|p| fill(&self.card_word("seat_profile"), &[("profile", p)])).unwrap_or_default();
        for p in 1..=players as usize {
            let n = p.to_string();
            let seat = self.seats.players.iter().find(|s| s.player == p);
            let value = match seat {
                Some(s) if s.kept => fill(&self.card_word("away"), &[("pad", s.pad.as_deref().unwrap_or_default())]),
                Some(s) => s.pad.clone().unwrap_or_else(|| self.cw("none")),
                None => self.cw("none"),
            };
            let sentence = match seat.and_then(|s| s.pad.as_ref()).filter(|_| !seat.is_some_and(|s| s.kept)) {
                Some(pad) => fill(&self.card_word("seat_line"), &[("n", &n), ("pad", pad), ("profile", &profile_words)]),
                None => fill(&self.card_word("seat_nobody"), &[("n", &n)]),
            };
            rows.push(GameRow {
                key: format!("seat{p}"),
                label: fill(&self.card_word("player_label"), &[("n", &n)]),
                value,
                steps: true,
                sentence,
                muted: self.card_word("seat_muted"),
                muted_eclipse: fill(&self.card_word("player_hint"), &[("n", &n)]),
                ..GameRow::default()
            });
        }
        if let (Some((console, _)), Some(profile)) = (&running, &profile) {
            let names = [("console", self.console_name(console)), ("profile", profile.clone())];
            let names: Vec<(&str, &str)> = names.iter().map(|(k, v)| (*k, v.as_str())).collect();
            rows.push(GameRow {
                key: "gprofile".into(),
                label: self.card_word("profile_label"),
                value: profile.clone(),
                steps: true,
                sentence: fill(&self.card_word("profile_line"), &names),
                muted: self.card_word("profile_muted"),
                ..GameRow::default()
            });
            rows.push(GameRow {
                key: "gbindings".into(),
                label: self.card_word("bindings_label"),
                opens: true,
                section_end: true,
                sentence: fill(&self.card_word("bindings_line"), &names),
                muted: self.card_word("bindings_muted"),
                ..GameRow::default()
            });
        }
        let second = self.seats.players.iter().any(|s| s.player == 2 && s.pad.is_some() && !s.kept);
        rows.push(GameRow { key: SWAP.into(), label: self.card_word("swap_label"), dimmed: !second, sentence: self.card_word("swap_hint"), ..GameRow::default() });
        rows
    }

    /// Left or Right (`by` ±1), or A (`by` 0), on a row of the card's page.
    pub fn game_act(&mut self, index: usize, by: i32) -> Outcome {
        let Some(row) = self.game_rows().into_iter().nth(index) else { return Outcome::Nothing };
        if let Some(p) = row.key.strip_prefix("seat").and_then(|p| p.parse::<usize>().ok()) {
            // None, then each pad connected; Left and Right seat the next one as this player.
            let pads = self.seats.pads.clone();
            let at = pads.iter().position(|c| c.player == p).map_or(0, |i| i + 1);
            let next = (at as i64 + i64::from(if by == 0 { 1 } else { by })).rem_euclid(pads.len() as i64 + 1) as usize;
            return match next {
                0 => pads.iter().find(|c| c.player == p).map_or(Outcome::Nothing, |c| Outcome::Seat(Ask::Move { key: c.key, player: 0 })),
                n => Outcome::Seat(Ask::Move { key: pads[n - 1].key, player: p }),
            };
        }
        let Some((console, game)) = self.running_game() else { return Outcome::Nothing };
        match row.key.as_str() {
            "gprofile" => {
                let profiles = self.read.bindings.profiles(&console);
                let now = match self.game_profile(&console, &game) {
                    Ok(now) => now,
                    Err(words) => return Outcome::Failed(words),
                };
                let at = profiles.iter().position(|p| *p == now).unwrap_or(0);
                let next = profiles[(at as i64 + i64::from(if by == 0 { 1 } else { by })).rem_euclid(profiles.len() as i64) as usize].clone();
                let own = (next != self.read.bindings.console_default(&console)).then_some(next.as_str());
                let Some(key) = self.chooser.as_ref().map(|c| c.game_key(&game)) else { return Outcome::Nothing };
                match key {
                    Ok(key) => Outcome::Bindings(vec![self.read.bindings.set_game_profile(&console, &key, own)]),
                    Err(e) => Outcome::Failed(unnamed(&e)),
                }
            }
            "gbindings" if by == 0 => match self.open_card_bindings(&console) {
                Ok(()) => Outcome::Door(CARD_BINDINGS.into()),
                Err(words) => Outcome::Failed(words),
            },
            SWAP if by == 0 && !row.dimmed => Outcome::Door(SWAP.into()),
            _ => Outcome::Nothing,
        }
    }

    /// Settings' drawing page for a console as the only page, from the card: B closes Settings back to the card.
    pub fn open_card_bindings(&mut self, console: &str) -> Result<(), String> {
        let profile = match self.running_game() {
            Some((c, g)) => self.game_profile(&c, &g)?,
            None => self.read.bindings.console_default(console),
        };
        self.choose_section(0);
        self.pad_scroll = [0, 0];
        self.header_focus = -1;
        let variant = Self::default_variant_for(console).to_owned();
        self.binding = Some(Binding {
            console: console.to_owned(),
            profile,
            player: 1,
            focus: 0,
            capturing: false,
            testing: false,
            keys: false,
            sub: "bindings".to_owned(),
            variant,
            wizard: false,
            show_all_seats: false,
            zone: PaneZone::Main,
            side_cursor: 1,
            players_cursor: 0,
            hotkeys_cursor: 0,
            tester_cursor: 0,
        });
        self.pages.push((Page::Bindings, self.cw("bindings_title"), 0));
        self.from_card = true;
        Ok(())
    }

    /// Console-specific label from the controller drawing region when distinct from the canonical id.
    fn eclipse_control_label(&self, drawing: &emusen_kit_core::controller::Drawing, control: &str) -> String {
        if let Some(region) = drawing.region(control) {
            if !region.name.is_empty() && region.name != control {
                return region.name.clone();
            }
        }
        self.control_words(control)
    }

    /// Visible interactive items in the Controllers left sidebar, in top-to-bottom visual order.
    fn side_items(&self, b: &Binding) -> Vec<SideItem> {
        let mut items = Vec::new();
        let active_sub = if b.testing { "tester" } else if b.sub.is_empty() { "bindings" } else { b.sub.as_str() };
        if !self.from_card {
            for (idx, id) in ["players", "bindings", "hotkeys", "tester"].into_iter().enumerate() {
                items.push(SideItem::Sub(id, idx));
            }
        }
        if active_sub == "bindings" {
            items.push(SideItem::Mode(false));
            items.push(SideItem::Mode(true));
            if !b.keys {
                for (i, p) in self.read.bindings.profiles(&b.console).into_iter().enumerate() {
                    items.push(SideItem::Profile(p, i));
                }
                items.push(SideItem::NewProfile);
                let max_p = self.players_of(&b.console).max(1);
                for (i, p) in (1..=max_p).enumerate() {
                    items.push(SideItem::Player(p, i));
                }
            }
            for (i, c) in self.pad_consoles().into_iter().enumerate() {
                items.push(SideItem::Console(c.console.clone(), i));
            }
        }
        items
    }

    /// Whether focus is currently inside the Controllers left sidebar.
    pub fn binding_in_side(&self) -> bool {
        self.binding.as_ref().is_some_and(|b| b.zone == PaneZone::SideNav)
    }

    /// Active subview key (`"players"`, `"bindings"`, `"hotkeys"`, `"tester"`).
    pub fn binding_sub(&self) -> String {
        let Some(b) = self.binding.as_ref() else { return String::new() };
        if b.testing { "tester".to_owned() } else if b.sub.is_empty() { "bindings".to_owned() } else { b.sub.clone() }
    }

    /// Moves controller focus into the Left Sidebar, placing the cursor on a valid interactive item.
    pub fn binding_focus_side(&mut self) -> bool {
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing).cloned() else { return false };
        let items = self.side_items(&b);
        if items.is_empty() {
            return false;
        }
        let cursor = if b.zone == PaneZone::Main {
            let sub = self.binding_sub();
            items
                .iter()
                .position(|it| matches!(it, SideItem::Sub(s, _) if *s == sub))
                .unwrap_or_else(|| b.side_cursor.min(items.len() - 1))
        } else {
            b.side_cursor.min(items.len() - 1)
        };
        if let Some(page) = self.binding.as_mut() {
            page.zone = PaneZone::SideNav;
            page.side_cursor = cursor;
        }
        true
    }

    /// Returns controller focus from the Left Sidebar back to the Main pane.
    pub fn binding_focus_main(&mut self) -> bool {
        let Some(page) = self.binding.as_mut().filter(|b| !b.capturing && b.zone == PaneZone::SideNav) else { return false };
        page.zone = PaneZone::Main;
        true
    }

    /// Steps the Left Sidebar cursor up (`-1`) or down (`+1`) across all visible sidebar items.
    pub fn binding_side_step(&mut self, dy: i32) -> bool {
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing && b.zone == PaneZone::SideNav).cloned() else { return false };
        let len = self.side_items(&b).len();
        if len == 0 {
            return false;
        }
        let cur = b.side_cursor.min(len - 1);
        let next = if dy < 0 {
            cur.checked_sub(1)
        } else if dy > 0 && cur + 1 < len {
            Some(cur + 1)
        } else {
            None
        };
        let Some(idx) = next else { return false };
        if let Some(page) = self.binding.as_mut() {
            page.side_cursor = idx;
        }
        true
    }

    /// Activates the focused interactive item in the Left Sidebar.
    pub fn binding_side_accept(&mut self) -> Outcome {
        let Some(b) = self.binding.as_ref().filter(|b| !b.capturing && b.zone == PaneZone::SideNav).cloned() else {
            return Outcome::Nothing;
        };
        let items = self.side_items(&b);
        let Some(item) = items.get(b.side_cursor.min(items.len().saturating_sub(1))).cloned() else {
            return Outcome::Nothing;
        };
        match item {
            SideItem::Sub(sub, _) => {
                if self.binding_set_sub(sub) {
                    let count = self.binding.as_ref().map(|b| self.side_items(b).len()).unwrap_or(0);
                    if let Some(page) = self.binding.as_mut() {
                        if count > 0 {
                            page.side_cursor = page.side_cursor.min(count - 1);
                        }
                    }
                    Outcome::Shown
                } else {
                    Outcome::Nothing
                }
            }
            SideItem::Mode(keys) => {
                if self.binding_set_mode(keys) {
                    let count = self.binding.as_ref().map(|b| self.side_items(b).len()).unwrap_or(0);
                    if let Some(page) = self.binding.as_mut() {
                        if count > 0 {
                            page.side_cursor = page.side_cursor.min(count - 1);
                        }
                    }
                    Outcome::Shown
                } else {
                    Outcome::Nothing
                }
            }
            SideItem::Profile(name, _) => {
                if self.binding_set_profile(&name) { Outcome::Shown } else { Outcome::Nothing }
            }
            SideItem::NewProfile => self.binding_new_profile(),
            SideItem::Player(p, _) => {
                if self.binding_player(p) { Outcome::Shown } else { Outcome::Nothing }
            }
            SideItem::Console(key, _) => {
                if self.binding_console(&key) {
                    let count = self.binding.as_ref().map(|b| self.side_items(b).len()).unwrap_or(0);
                    if let Some(page) = self.binding.as_mut() {
                        if count > 0 {
                            page.side_cursor = page.side_cursor.min(count - 1);
                        }
                    }
                    Outcome::Shown
                } else {
                    Outcome::Nothing
                }
            }
        }
    }

    /// Directional navigation in Main pane for Players & Seats (0), Hotkeys (2), and Tester (3).
    pub fn binding_sub_step(&mut self, dx: i32, dy: i32) -> Outcome {
        let sub = self.binding_sub();
        match sub.as_str() {
            "players" => {
                let count = if self.binding.as_ref().is_some_and(|b| b.show_all_seats) { 8 } else { 4 };
                if dx < 0 {
                    return if self.binding_focus_side() { Outcome::Shown } else { Outcome::Nothing };
                }
                if let Some(page) = self.binding.as_mut() {
                    let cur = page.players_cursor.min(count - 1);
                    let next = if dy < 0 {
                        cur.checked_sub(1)
                    } else if dy > 0 && cur + 1 < count {
                        Some(cur + 1)
                    } else if dx > 0 && cur + 1 < count {
                        Some(cur + 1)
                    } else {
                        None
                    };
                    if let Some(idx) = next {
                        page.players_cursor = idx;
                        return Outcome::Shown;
                    }
                }
                Outcome::Nothing
            }
            "hotkeys" => {
                if dx < 0 {
                    return if self.binding_focus_side() { Outcome::Shown } else { Outcome::Nothing };
                }
                let actions = self.actions();
                if actions.is_empty() {
                    return Outcome::Nothing;
                }
                if dx > 0 {
                    let cur = self.binding.as_ref().map_or(0, |b| b.hotkeys_cursor).min(actions.len() - 1);
                    return if self.binding_cycle_hotkey_chord(&actions[cur].0) { Outcome::Shown } else { Outcome::Nothing };
                }
                if let Some(page) = self.binding.as_mut() {
                    let cur = page.hotkeys_cursor.min(actions.len() - 1);
                    let next = if dy < 0 {
                        cur.checked_sub(1)
                    } else if dy > 0 && cur + 1 < actions.len() {
                        Some(cur + 1)
                    } else {
                        None
                    };
                    if let Some(idx) = next {
                        page.hotkeys_cursor = idx;
                        return Outcome::Shown;
                    }
                }
                Outcome::Nothing
            }
            "tester" => {
                if dx < 0 {
                    return if self.binding_focus_side() { Outcome::Shown } else { Outcome::Nothing };
                }
                if dx > 0 {
                    return if self.binding_step_tester_seat() { Outcome::Shown } else { Outcome::Nothing };
                }
                if let Some(page) = self.binding.as_mut() {
                    let cur = page.tester_cursor.min(2);
                    let next = if dy < 0 {
                        cur.checked_sub(1)
                    } else if dy > 0 && cur < 2 {
                        Some(cur + 1)
                    } else {
                        None
                    };
                    if let Some(idx) = next {
                        page.tester_cursor = idx;
                        return Outcome::Shown;
                    }
                }
                Outcome::Nothing
            }
            _ => Outcome::Nothing,
        }
    }

    /// Accept (A) action in Main pane for Players & Seats (0), Hotkeys (2), and Tester (3).
    pub fn binding_sub_accept(&mut self) -> Outcome {
        let sub = self.binding_sub();
        match sub.as_str() {
            "players" => {
                let seat = self.binding.as_ref().map_or(0, |b| b.players_cursor) + 1;
                let reserved = self.seats.players.iter().any(|s| s.player == seat && s.kept && s.pad.is_some());
                if reserved {
                    self.binding_forget_seat(seat)
                } else {
                    self.binding_swap_seat(seat)
                }
            }
            "hotkeys" => {
                let actions = self.actions();
                let cur = self.binding.as_ref().map_or(0, |b| b.hotkeys_cursor);
                let Some((action, _)) = actions.get(cur) else { return Outcome::Nothing };
                if self.binding_listen_hotkey(action) { Outcome::Shown } else { Outcome::Nothing }
            }
            "tester" => {
                let cur = self.binding.as_ref().map_or(0, |b| b.tester_cursor);
                let changed = match cur {
                    0 => self.binding_step_tester_seat(),
                    1 => self.binding_test_rumble("Strong"),
                    _ => self.binding_test_rumble("Weak"),
                };
                if changed { Outcome::Shown } else { Outcome::Nothing }
            }
            _ => Outcome::Nothing,
        }
    }

    /// Clear (X) or Reset (Y) action in Main pane for Players & Seats (0) and Hotkeys (2).
    pub fn binding_sub_act(&mut self, action: &str) -> Outcome {
        let sub = self.binding_sub();
        match (sub.as_str(), action) {
            ("hotkeys", crate::help::CLEAR) => {
                let actions = self.actions();
                let cur = self.binding.as_ref().map_or(0, |b| b.hotkeys_cursor);
                match actions.get(cur) {
                    Some((id, _)) => Outcome::Bindings(vec![self.read.bindings.clear_hotkey(id)]),
                    None => Outcome::Nothing,
                }
            }
            ("hotkeys", crate::help::RESET) => self.binding_reset_hotkeys(),
            ("players", crate::help::CLEAR) => if self.binding_toggle_all_seats() { Outcome::Shown } else { Outcome::Nothing },
            ("players", crate::help::RESET) => self.binding_step_keyboard_player(1),
            _ => Outcome::Nothing,
        }
    }

    fn app_setting(&self, reference: &str, fallback: &str) -> String {
        self.keyed(&json!({ "row": reference }))
            .and_then(|k| self.stored(&k).into_iter().next())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                reference
                    .strip_prefix("AppSettings ")
                    .and_then(|field| crate::settings::at(&self.read.app, field).map(crate::settings::text_of))
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| fallback.to_owned())
    }

    /// Computes Eclipse 2.0 Controllers 3-column workspace model (Players, Mapping, Hotkeys, Tester) plus SVG diagram.
    pub fn pad_board(&mut self) -> Option<Value> {
        let b = self.binding.as_ref().filter(|_| matches!(self.page(), Some(Page::Bindings)))?.clone();
        let (controls, file, cname) = {
            let console = self.read.consoles.console(&b.console)?;
            let ctrls = self.variant_controls(&b.console, &b.variant);
            (ctrls, controllers::drawing_on(console, b.player).map(str::to_owned), console.name.clone())
        };
        let (drawing, _) = emusen_kit_core::controller::drawing_for(file.as_deref(), &controls);
        let scale = f64::min(640.0 / drawing.width.max(1.0), 440.0 / drawing.height.max(1.0));
        let (pad_w, pad_h) = (drawing.width * scale, drawing.height * scale);
        let (pad_x, pad_y) = (520.0 - pad_w / 2.0, 260.0 - pad_h / 2.0);
        let focused = controls.get(b.focus).filter(|_| !b.testing).cloned();
        let lit = |i: usize| {
            let control = &drawing.regions[i].control;
            emusen_kit_core::controller::Lit { focused: focused.as_ref() == Some(control), held: self.held.contains(control) }
        };
        let pushes: Vec<f64> = if b.testing { self.pushes.clone() } else { Vec::new() };
        let push = |control: &str| controls.iter().position(|c| c == control).and_then(|i| pushes.get(i)).copied().unwrap_or(0.0);
        let knobs = |k: usize| drawing.sticks.get(k).map_or((0.0, 0.0), |s| emusen_kit_core::controller::knob(s, &push));
        let painted = emusen_kit_core::controller::paints(&drawing, &lit, &knobs, "#F6E7D8");
        let svg = if drawing.width > 0.0 {
            emusen_kit_core::controller::data_url("image/svg+xml;utf8", &emusen_kit_core::controller::svg(&drawing, &painted))
        } else {
            String::new()
        };
        let mut left_items: Vec<(usize, f64, f64)> = Vec::new();
        let mut right_items: Vec<(usize, f64, f64)> = Vec::new();
        for (i, c) in controls.iter().enumerate() {
            let (cx, cy) = drawing.region(c).map_or((drawing.width / 2.0, drawing.height / 2.0), |r| r.shape.bounds().centre());
            let (ax, ay) = (pad_x + cx * scale, pad_y + cy * scale);
            if cx < drawing.width / 2.0 { left_items.push((i, ax, ay)); } else { right_items.push((i, ax, ay)); }
        }
        left_items.sort_by(|a, c| a.2.round().total_cmp(&c.2.round()).then(a.1.total_cmp(&c.1)));
        right_items.sort_by(|a, c| a.2.round().total_cmp(&c.2.round()).then(c.1.total_cmp(&a.1)));
        let (left_slot, left_over, left_h, left_scroll_y, left_cards) = self.pad_column(&b, &controls, &left_items, true, pad_x, b.focus, self.pad_scroll[0]);
        let (right_slot, right_over, right_h, right_scroll_y, right_cards) = self.pad_column(&b, &controls, &right_items, false, pad_x + pad_w, b.focus, self.pad_scroll[1]);
        self.pad_scroll = [left_slot, right_slot];
        let side_items = self.side_items(&b);
        let side_focused = b.zone == PaneZone::SideNav && !side_items.is_empty();
        let side_cursor = if side_items.is_empty() { 0 } else { b.side_cursor.min(side_items.len() - 1) };
        let focused_side = side_focused.then(|| side_items[side_cursor].clone());
        let (side_focused_kind, side_focused_idx) = match &focused_side {
            Some(SideItem::Sub(_, i)) => (1, *i),
            Some(SideItem::Mode(_)) => (2, 0),
            Some(SideItem::Profile(_, i)) => (3, *i),
            Some(SideItem::NewProfile) => (4, 0),
            Some(SideItem::Player(_, i)) => (5, *i),
            Some(SideItem::Console(_, i)) => (6, *i),
            None => (0, 0),
        };
        let max_players = self.players_of(&b.console).max(1);
        let players: Vec<Value> = (1..=max_players)
            .map(|p| {
                let pad_name = self
                    .seats
                    .pads
                    .iter()
                    .find(|s| s.player == p as usize)
                    .map(|s| s.name.as_str())
                    .filter(|n| !n.is_empty())
                    .or_else(|| self.seats.players.iter().find(|s| s.player == p as usize && !s.kept).and_then(|s| s.pad.as_deref()))
                    .unwrap_or("None");
                let is_foc = matches!(focused_side, Some(SideItem::Player(fp, _)) if fp == p);
                json!({
                    "player": p,
                    "number": p,
                    "tabLabel": format!("Player {p}"),
                    "label": format!("Player {p} · {pad_name}"),
                    "short": format!("P{p}"),
                    "active": p == b.player,
                    "focused": is_foc,
                })
            })
            .collect();
        let consoles = self.pad_consoles();
        let at = consoles.iter().position(|c| c.console == b.console).unwrap_or(0);
        let pill_of = |c: &&crate::consoles::Console| {
            let engine = crate::clients::engine_shown(&c.engine(), &self.read.consoles.cores);
            let planet = crate::settings_shown::planet_of(&engine.name, engine.libretro, c.runs());
            let cnt = controllers::controls(&c.controllers).len();
            let is_foc = matches!(&focused_side, Some(SideItem::Console(k, _)) if k == &c.console);
            json!({ "key": c.console, "name": c.name, "planet": planet, "count": cnt, "active": c.console == b.console, "focused": is_foc })
        };
        let console_pills: Vec<Value> = consoles[at..].iter().chain(consoles[..at].iter()).map(pill_of).collect();
        let all_consoles: Vec<Value> = consoles.iter().map(pill_of).collect();
        let default_prof = self.read.bindings.console_default(&b.console);
        let profiles: Vec<Value> = self
            .read
            .bindings
            .profiles(&b.console)
            .into_iter()
            .map(|p| {
                let is_foc = matches!(&focused_side, Some(SideItem::Profile(name, _)) if name == &p);
                json!({ "name": p, "isDefault": p == default_prof, "active": p == b.profile, "deletable": p != self.read.bindings.default_profile, "focused": is_foc })
            })
            .collect();
        let variants: Vec<Value> = Self::variants_for(&b.console)
            .iter()
            .map(|(k, lbl)| json!({ "key": *k, "label": *lbl, "active": b.variant == *k }))
            .collect();
        let group_of = |c: &str| {
            if c.starts_with("Up") || c.starts_with("Down") || c.starts_with("Left") && !c.starts_with("LeftX") && !c.starts_with("LeftY") || c.starts_with("Right") && !c.starts_with("RightX") && !c.starts_with("RightY") {
                "D-Pad"
            } else if matches!(c, "Start" | "Select" | "Mode" | "Guide") {
                "System"
            } else if matches!(c, "L" | "R" | "L1" | "R1" | "L2" | "R2" | "Z") {
                "Shoulders & Triggers"
            } else if c.starts_with("LeftX") || c.starts_with("LeftY") || c.starts_with("RightX") || c.starts_with("RightY") || c == "L3" || c == "R3" {
                "Analog Sticks"
            } else {
                "Face Buttons"
            }
        };
        let control_rows: Vec<Value> = controls
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let name = self.eclipse_control_label(&drawing, c);
                let group = group_of(c);
                let bound = if b.keys {
                    if b.capturing && i == b.focus {
                        "Press Key…".to_owned()
                    } else {
                        self.file_control(c).and_then(|w| self.read.bindings.key(&b.console, &w)).unwrap_or_else(|| "Unbound".to_owned())
                    }
                } else if b.capturing && i == b.focus {
                    "Press Input…".to_owned()
                } else {
                    self.bound_pad(&b, c).unwrap_or_else(|| "Unbound".to_owned())
                };
                let clash = b.keys
                    && self
                        .file_control(c)
                        .and_then(|w| self.read.bindings.key(&b.console, &w))
                        .is_some_and(|k| self.read.bindings.hotkey_of(&k).is_some());
                json!({
                    "index": i,
                    "id": c,
                    "label": name,
                    "group": group,
                    "bound": bound,
                    "focused": b.zone == PaneZone::Main && i == b.focus,
                    "listening": b.capturing && i == b.focus,
                    "clash": clash,
                    "bindable": true,
                })
            })
            .collect();
        let seat_count: usize = if b.show_all_seats { 8 } else { 4 };
        let players_cursor = b.players_cursor.min(seat_count.saturating_sub(1));
        let players_seats: Vec<Value> = (1..=seat_count)
            .map(|seat| {
                let conn = self.seats.pads.iter().find(|p| p.player == seat);
                let slot = self.seats.players.iter().find(|p| p.player == seat);
                let connected = conn.is_some();
                let reserved = !connected && slot.is_some_and(|s| s.kept && s.pad.is_some());
                let pressed = conn.is_some_and(|p| p.pressed);
                let device_name = conn
                    .map(|p| p.name.clone())
                    .or_else(|| slot.and_then(|s| s.pad.clone()))
                    .unwrap_or_else(|| "Waiting for controller plug-in".to_owned());
                let status_label = if connected {
                    if pressed { "Pressed now" } else { "Connected" }
                } else if reserved {
                    "Reserved seat"
                } else {
                    "Empty"
                };
                json!({
                    "seat": seat,
                    "seatTitle": format!("Player {seat}"),
                    "short": format!("P{seat}"),
                    "connected": connected,
                    "reserved": reserved,
                    "pressed": pressed,
                    "focused": b.zone == PaneZone::Main && (seat - 1) == players_cursor,
                    "statusLabel": status_label,
                    "deviceName": device_name,
                })
            })
            .collect();
        let actions = self.actions();
        let hotkeys_cursor = b.hotkeys_cursor.min(actions.len().saturating_sub(1));
        let hotkeys_list: Vec<Value> = actions
            .into_iter()
            .enumerate()
            .map(|(idx, (action, label))| {
                let held_mode = Hotkey::named(&action).is_some_and(Hotkey::held);
                let key_val = self.read.bindings.hotkey(&action).unwrap_or_else(|| "Unbound".to_owned());
                let clash = self.read.bindings.hotkey(&action).is_some_and(|k| !self.consoles_holding(&k).is_empty());
                let chord = self.hotkey_chords.get(&action).cloned().unwrap_or_else(|| "None".to_owned());
                json!({
                    "id": action,
                    "label": label,
                    "mode": if held_mode { "Held" } else { "Edge" },
                    "key": key_val,
                    "chord": chord,
                    "focused": b.zone == PaneZone::Main && idx == hotkeys_cursor,
                    "listening": self.listening.as_deref() == Some(action.as_str()),
                    "clash": clash,
                })
            })
            .collect();
        let dz = self.app_setting("AppSettings StickDeadzone", "0.5").parse::<f64>().unwrap_or(0.5);
        let tester_pad = self.tester_pad(&self.seats, b.player);
        let (lx, ly, rx, ry) = tester_pad.map_or((0.0, 0.0, 0.0, 0.0), |p| {
            (
                p.axes.first().copied().unwrap_or(0.0),
                p.axes.get(1).copied().unwrap_or(0.0),
                p.axes.get(2).copied().unwrap_or(0.0),
                p.axes.get(3).copied().unwrap_or(0.0),
            )
        });
        let dz_pct = (dz * 100.0).round() as i32;
        let rumble_enabled = self.app_setting("AppSettings Rumble", "true") == "true";
        let l_active = (lx * lx + ly * ly).sqrt() > dz;
        let r_active = (rx * rx + ry * ry).sqrt() > dz;
        let tester = json!({
            "seat": b.player,
            "seatLabel": format!("Seat: Player {} ◀▶", b.player),
            "lx": lx,
            "ly": ly,
            "rx": rx,
            "ry": ry,
            "leftCoords": format!("X: {lx:+.2} · Y: {ly:+.2}"),
            "rightCoords": format!("X: {rx:+.2} · Y: {ry:+.2}"),
            "leftDeadzoneLine": format!("Deadzone: {dz_pct}% · {}", if l_active { "Active" } else { "Inside Deadzone" }),
            "rightDeadzoneLine": format!("Deadzone: {dz_pct}% · {}", if r_active { "Active" } else { "Inside Deadzone" }),
            "leftActive": l_active,
            "rightActive": r_active,
            "deadzone": dz,
            "deadzonePct": dz_pct,
            "held": self.held,
            "rumbleEnabled": rumble_enabled,
            "rumblePill": format!("Rumble: {}", if rumble_enabled { "On" } else { "Off" }),
            "lastRumbleTest": self.last_rumble_test,
            "focusedIndex": if b.zone == PaneZone::Main { b.tester_cursor.min(2) as i32 } else { -1 },
        });
        let active_sub = if b.testing { "tester" } else if b.sub.is_empty() { "bindings" } else { b.sub.as_str() };
        let sub_index: i32 = match active_sub {
            "players" => 0,
            "hotkeys" => 2,
            "tester" => 3,
            _ => 1,
        };
        let side_nav = vec![
            json!({ "id": "players", "label": "Players & Seats (1–8)", "active": sub_index == 0, "focused": matches!(focused_side, Some(SideItem::Sub("players", _))) }),
            json!({ "id": "bindings", "label": "Button & Key Mapping", "active": sub_index == 1, "focused": matches!(focused_side, Some(SideItem::Sub("bindings", _))) }),
            json!({ "id": "hotkeys", "label": "Global Hotkeys", "active": sub_index == 2, "focused": matches!(focused_side, Some(SideItem::Sub("hotkeys", _))) }),
            json!({ "id": "tester", "label": "Input & Rumble Tester", "active": sub_index == 3, "focused": matches!(focused_side, Some(SideItem::Sub("tester", _))) }),
        ];
        let tester_buttons = vec![
            json!({ "label": "A", "bit": 0 }), json!({ "label": "B", "bit": 1 }),
            json!({ "label": "X", "bit": 2 }), json!({ "label": "Y", "bit": 3 }),
            json!({ "label": "L1", "bit": 4 }), json!({ "label": "R1", "bit": 5 }),
            json!({ "label": "Select", "bit": 6 }), json!({ "label": "Start", "bit": 7 }),
            json!({ "label": "D-Up", "bit": 8 }), json!({ "label": "D-Down", "bit": 9 }),
            json!({ "label": "D-Left", "bit": 10 }), json!({ "label": "D-Right", "bit": 11 }),
        ];
        let kb_player = self.app_setting("AppSettings KeyboardPlayer", "1").parse::<i32>().unwrap_or(1);
        let kb_seats: Vec<Value> = [1, 2, 3, 4].iter().map(|s| json!({ "seat": *s, "label": format!("P{s}"), "active": *s == kb_player })).collect();
        let connected_n = self.seats.pads.len();
        let prompt_type = self.app_setting("AppSettings ControllerType", "Automatic");
        let guide_chords_mode = self.app_setting("AppSettings GuideChords", "Auto");
        let ui_a = json!({
            "crumbSub": match sub_index { 0 => "Players", 2 => "Hotkeys", 3 => "Tester", _ => "Mapping" },
            "backOverview": "← Controllers Overview",
            "setupHeading": "CONTROLLER SETUP",
            "gamepadTab": "Gamepad",
            "keyboardTab": "Keyboard",
            "profileHeading": format!("PROFILE ({})", profiles.len()),
            "startsBadge": "● Starts",
            "newBtn": "+ New",
            "defaultBtn": "Default",
            "delBtn": "Del",
            "seatHeading": format!("PLAYER SEAT (MAX {max_players})"),
            "allConsolesHeading": "ALL CONSOLES",
            "connectedPill": format!("{connected_n} {} Connected", if connected_n == 1 { "Controller" } else { "Controllers" }),
            "promptsPill": format!("Prompts: {prompt_type}"),
            "deadzonePill": format!("Deadzone: {dz_pct}%"),
            "mappingSubline": if b.keys { "Keyboard Map · Shared across seats".to_owned() } else { format!("Player {} · Profile: {}", b.player, b.profile) },
            "wizardStop": "Stop Wizard",
            "wizardStart": "Step-Through Wizard",
            "resetAll": "Reset All",
            "colControl": "CONSOLE CONTROL",
            "colInput": if b.keys { "KEYBOARD KEY" } else { "HOST PAD INPUT" },
            "colAction": "ACTION",
            "listeningDots": "Listening…",
            "rebindBtn": "Rebind",
            "resetBtn": "Reset",
        });
        let ui_b = json!({
            "playersTitle": "Players & Seats",
            "playersSubtitle": "Manage active controller seats, reconnect reservations, and keyboard player routing.",
            "seatsShow8": "Show All 8 Seats",
            "seatsShow4": "Show Seats 1–4",
            "kbAssignLabel": "Keyboard Player Assignment",
            "swapP1": "Swap with P1",
            "forgetSeat": "Forget Seat",
            "hotkeysTitle": "Global Hotkeys & Guide Chords",
            "hotkeysSubtitle": "Single-key desktop shortcuts and controller Guide-chord combinations active in every core.",
            "guideChordsPill": format!("Guide Chords: {guide_chords_mode} ◀▶"),
            "resetHotkeys": "Reset Hotkeys",
            "hkColAction": "ACTION",
            "hkColKey": "KEYBOARD KEY",
            "hkColChord": "GUIDE CHORD (CLICK TO CYCLE)",
            "hkClashWarn": "⚠ Key also used in a console Keyboard Map",
            "testerTitle": "Input & Rumble Tester",
            "testerSubtitle": "Live host analog vector scopes, deadzone ring calibration, digital switch matrix, and haptic motors.",
            "leftStickTitle": "Left Analog Stick",
            "rightStickTitle": "Right Analog Stick",
            "matrixHeading": "DIGITAL SWITCH MATRIX",
            "motorsHeading": "HAPTIC MOTORS",
            "plannedBadge": "Planned",
            "motorsDisabledHint": "Rumble is currently Off in Controller Settings.",
            "strongMotorBtn": "Test Strong Motor (Low-Freq) [Planned]",
            "weakMotorBtn": "Test Weak Motor (High-Freq) [Planned]",
            "strongKey": "Strong",
            "weakKey": "Weak",
            "clearAct": "clear",
            "resetAct": "reset",
            "guideModeKey": "__mode__",
            "helpBack": "Back",
            "helpNav": "Navigate",
            "helpRebind": "Rebind",
            "helpClear": "Clear",
            "helpReset": "Reset",
            "helpConsole": "Console",
            "helpPlayer": "Player",
        });
        let mut ui_map = match ui_a { Value::Object(m) => m, _ => unreachable!() };
        if let Value::Object(m) = ui_b { ui_map.extend(m); }
        let control = controls.get(b.focus).cloned().unwrap_or_default();
        let name = self.eclipse_control_label(&drawing, &control);
        let current_binding = if b.keys {
            self.file_control(&control).and_then(|w| self.read.bindings.key(&b.console, &w)).unwrap_or_else(|| "Unbound".to_owned())
        } else {
            self.bound_pad(&b, &control).unwrap_or_else(|| "Unbound".to_owned())
        };
        let rebind_modal = json!({
            "open": b.capturing,
            "console": &cname,
            "controlLabel": &name,
            "controlGroup": group_of(&control),
            "currentLabel": "Current Binding",
            "currentBinding": current_binding,
            "prompt": if b.keys { "Press the new key on your keyboard…" } else { "Press the new button, trigger, or stick direction on your controller…" },
            "hint": if b.keys { "Press Escape to keep the current binding." } else { "Waiting 5 seconds or pressing Escape keeps the current binding." },
            "cancelBtn": "Cancel",
            "wizardStep": if b.wizard { format!("Step {} of {}", b.focus + 1, controls.len()) } else { String::new() },
        });
        let (detail_heading, detail_subline, detail_counter, detail_line1, detail_line2, detail_muted, detail_conflict) = if controls.is_empty() {
            (fill(&self.cw("no_controls"), &[("console", &cname)]), String::new(), String::new(), String::new(), String::new(), String::new(), String::new())
        } else if !b.keys {
            let counter = format!("{} of {}", b.focus + 1, controls.len());
            let (head, sub) = if b.capturing {
                (format!("Press the button for {name} on the pad."), "Nothing pressed in five seconds, or Escape on the keyboard, leaves it as it was.".to_owned())
            } else if let Some(pad) = self.bound_pad(&b, &control) {
                (format!("{pad} on your pad presses {name} on the {cname}"), "Press A to change it, then the button you want.".to_owned())
            } else {
                (self.cw("not_bound"), "Press A to change it, then the button you want.".to_owned())
            };
            (head, sub, counter, String::new(), String::new(), String::new(), String::new())
        } else {
            let line1 = format!("{cname} · {} · {name}", self.cw("keyboard_tab"));
            let line2 = if b.capturing {
                format!("{} {}", self.cw("listening_mark"), fill(&self.cw("listen_key"), &[("control", &name)]))
            } else {
                self.file_control(&control)
                    .and_then(|w| self.read.bindings.key(&b.console, &w))
                    .map_or_else(|| self.cw("no_key"), |k| fill(&self.cw("bound_key"), &[("key", &k)]))
            };
            let muted = if b.capturing { String::new() } else { self.cw("keys_muted") };
            let conflict = self.conflict_words(&b.console).map(|c| format!("{} {c}", self.cw("warning_mark"))).unwrap_or_default();
            (name, String::new(), String::new(), line1, line2, muted, conflict)
        };
        let whole = vec![
            json!({ "name": "Swap A and B", "value": self.word(if self.app_setting("AppSettings SwapPadButtons", "false") == "true" { "on" } else { "off" }) }),
            json!({ "name": "Left stick as the D-pad", "value": self.word(if self.app_setting("AppSettings AnalogStickAsDpad", "true") == "true" { "on" } else { "off" }) }),
            json!({ "name": "Stick dead zone", "value": format!("{}%", (dz * 100.0).round() as i32) }),
            json!({ "name": "Rumble", "value": if self.app_setting("AppSettings Rumble", "true") == "true" { "On, where a game asks".to_owned() } else { self.word("off") } }),
        ];
        let mut out = match json!({
            "sub": active_sub,
            "subIndex": sub_index,
            "sideNav": side_nav,
            "testerButtons": tester_buttons,
            "kbSeats": kb_seats,
            "ui": Value::Object(ui_map),
            "mode": if b.keys { "key" } else { "pad" },
            "keys": b.keys,
            "fromCard": self.from_card,
            "focus": b.focus,
            "headerFocus": if b.keys { -1 } else { self.header_focus },
            "capturing": b.capturing,
            "wizard": b.wizard,
            "showAllSeats": b.show_all_seats,
            "maxPlayers": max_players,
            "connectedCount": connected_n,
            "promptType": prompt_type,
            "deadzonePct": dz_pct,
            "guideChordsMode": guide_chords_mode,
            "keyboardPlayer": kb_player,
            "crumbSettings": "Settings & Tools",
            "crumbSlash": "/",
            "crumbControllers": "Controllers",
            "forWord": "For",
            "profilePre": "in the profile",
            "keyboardLabel": self.cw("keyboard_tab"),
            "navTabs": ["Players", "Buttons", "Keyboard keys", "Hotkeys", "Profiles"],
            "navActive": if b.keys { 2 } else { 1 },
            "players": players,
            "playersSeats": players_seats,
            "console": cname,
            "consoleKey": b.console,
            "profile": b.profile,
            "profiles": profiles,
            "variants": variants,
            "activeVariant": b.variant,
        }) {
            Value::Object(map) => map,
            _ => unreachable!(),
        };
        if let Value::Object(focus_map) = json!({
            "zone": if side_focused { "side" } else { "main" },
            "sideFocused": side_focused,
            "sideCursor": side_cursor,
            "sideFocusedKind": side_focused_kind,
            "sideFocusedIdx": side_focused_idx,
            "modePadFocused": matches!(focused_side, Some(SideItem::Mode(false))),
            "modeKeyFocused": matches!(focused_side, Some(SideItem::Mode(true))),
            "newProfileFocused": matches!(focused_side, Some(SideItem::NewProfile)),
        }) {
            out.extend(focus_map);
        }
        if let Value::Object(rest) = json!({
            "consolePills": console_pills,
            "allConsoles": all_consoles,
            "controlsList": control_rows,
            "controlCount": controls.len(),
            "hotkeysList": hotkeys_list,
            "tester": tester,
            "caption": self.cw("caption"),
            "svg": svg,
            "padX": pad_x,
            "padY": pad_y,
            "padW": pad_w,
            "padH": pad_h,
            "leftScroll": left_over,
            "leftContentHeight": left_h,
            "leftScrollY": left_scroll_y,
            "left": left_cards,
            "rightScroll": right_over,
            "rightContentHeight": right_h,
            "rightScrollY": right_scroll_y,
            "right": right_cards,
            "detailHeading": detail_heading,
            "detailSubline": detail_subline,
            "detailCounter": detail_counter,
            "detailLine1": detail_line1,
            "detailLine2": detail_line2,
            "detailMuted": detail_muted,
            "detailConflict": detail_conflict,
            "rebindModal": rebind_modal,
            "whole": whole,
        }) {
            out.extend(rest);
        }
        Some(Value::Object(out))
    }

    fn pad_column(&self, b: &Binding, controls: &[String], items: &[(usize, f64, f64)], left: bool, pad_edge: f64, focused: usize, mut slot: usize) -> (usize, bool, f64, f64, Vec<Value>) {
        let n = items.len();
        if n == 0 {
            return (0, false, 520.0, 0.0, Vec::new());
        }
        let mut ys = Vec::with_capacity(n);
        let (overflow, content_h, scroll_y) = if n <= 8 {
            slot = 0;
            let mut cy: Vec<f64> = items.iter().map(|(_, _, ay)| ay.clamp(32.0, 488.0)).collect();
            for k in 1..n { cy[k] = cy[k].max(cy[k - 1] + 62.0); }
            cy[n - 1] = cy[n - 1].min(488.0);
            for k in (0..n - 1).rev() { cy[k] = cy[k].min(cy[k + 1] - 62.0); }
            cy[0] = cy[0].max(32.0);
            for k in 1..n { cy[k] = cy[k].max(cy[k - 1] + 62.0); }
            for c in cy { ys.push(c - 28.0); }
            (false, 520.0, 0.0)
        } else {
            for k in 0..n { ys.push(4.0 + (k as f64) * 62.0); }
            slot = slot.min(n - 8);
            if let Some(pos) = items.iter().position(|(i, _, _)| *i == focused) {
                if pos < slot { slot = pos; } else if pos >= slot + 8 { slot = pos - 7; }
            }
            let ch = (n as f64) * 62.0 + 2.0;
            let sy = ((slot as f64) * 62.0).min((ch - 520.0).max(0.0));
            (true, ch, sy)
        };
        let cards = items
            .iter()
            .enumerate()
            .map(|(k, &(index, ax, ay))| {
                let c = &controls[index];
                let name = self.control_words(c);
                let binding = if b.keys {
                    if b.capturing && index == focused {
                        "Press a key…".to_owned()
                    } else {
                        self.file_control(c).and_then(|w| self.read.bindings.key(&b.console, &w)).unwrap_or_else(|| "Not bound".to_owned())
                    }
                } else if b.capturing && index == focused {
                    "Press a button…".to_owned()
                } else {
                    self.bound_pad(b, c).unwrap_or_else(|| "Not bound".to_owned())
                };
                let (left_text, right_text) = if left { (binding, name) } else { (name, binding) };
                let frac = if n > 1 { k as f64 / (n - 1) as f64 } else { 0.5 };
                let elbow_x = if left {
                    let hi = (pad_edge - 14.0).clamp(56.0, 184.0);
                    (hi - frac * (hi - 40.0)).min(ax)
                } else {
                    let lo = (pad_edge + 14.0).clamp(856.0, 984.0);
                    (lo + frac * (1000.0 - lo)).max(ax)
                };
                let side = if left { "left" } else { "right" };
                let leader_side = if left { "Left" } else { "Right" };
                json!({
                    "index": index,
                    "left": left_text,
                    "right": right_text,
                    "cardName": format!("{side}Card.{k}"),
                    "ringName": format!("{side}CardRing.{k}"),
                    "fillName": format!("{side}CardFill.{k}"),
                    "leftName": format!("{side}CardLeft.{k}"),
                    "rightName": format!("{side}CardRight.{k}"),
                    "leaderName": format!("leader{leader_side}.{k}"),
                    "leaderFocusedName": format!("leaderFocused{leader_side}.{k}"),
                    "y": ys[k],
                    "ax": ax,
                    "ay": ay,
                    "elbowX": elbow_x,
                    "focused": (b.keys || self.header_focus < 0) && index == focused,
                    "held": self.held.contains(c),
                })
            })
            .collect();
        (slot, overflow, content_h, scroll_y, cards)
    }
}
