//! Settings ▸ Controllers' own pages (EmuSen_Qt.md §7.7.H; EmuSen_Input.md §8.9, §10.5, §10.6; Mistress's `SettingsScreen.Controllers` and `.Keys`): Players, Profiles and a profile's page, Hotkeys, and the bindings page with the console's controller drawn, for the pad or the keyboard. Every word is the description's (`controllers` in `data/settings_screen.json`); the seats are the pads' reader's; the bindings are Endymion's models (`bindings.rs`), a map chosen by Endymion's `bindings_choose`.

use crate::bindings::Choice;
use crate::consoles::Console;
use crate::controllers;
use crate::settings::{Outcome, Page, Pane, Row, SettingsView};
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

pub(super) const GUIDE_CHORD_CHOICES: [&str; 10] = [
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
pub(super) enum SideItem {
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

/// A control as the binding files name it (`emusen_endymion_bindings_controls`): its word, and the core's button it is or the axis a stick's direction pushes and which way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ControlWord {
    pub word: String,
    pub button: Option<u32>,
    pub axis: Option<u32>,
    pub toward: i32,
}

impl ControlWord {
    /// Endymion's answer read into words; an entry with no word is passed over here and said where a control needs it (`unworded`, EmuSen_Qt.md §7.7.H8).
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

/// What the drawing shows: the drawing file (empty for the generic one), the controls, the words on each label, the control focused and those held, and the strip over it.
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

pub(super) fn fill(line: &str, names: &[(&str, &str)]) -> String {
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
    pub(super) fn control_words(&self, control: &str) -> String {
        self.description_at(&["controllers", "sticks", control]).as_str().map_or_else(|| control.to_owned(), str::to_owned)
    }

    pub(super) fn players_of(&self, console: &str) -> u32 {
        self.read.consoles.console(console).map_or(1, |c| controllers::players(&c.controllers))
    }

    /// The map a player plays with in a profile, as Endymion chooses it; its failure in words.
    pub(super) fn choice(&self, console: &str, player: u32, profile: &str) -> Result<Choice, String> {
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

    /// Whether the description hides a row of Galaxia's ("row", "AppSettings Key") or a hotkey ("hotkey", its action): one that would only save, until the tester's ruling named beside it is built (EmuSen_Qt.md §7.7.H).
    pub(crate) fn hidden(&self, kind: &str, name: &str) -> bool {
        self.description_at(&["controllers", "hidden"]).as_array().into_iter().flatten().any(|h| h[kind] == name)
    }

    /// The emulator's actions in the screen's order, each with its words: those of the description that Endymion's hotkeys have, then any other it has, by its own name; none the description hides.
    pub(super) fn actions(&self) -> Vec<(String, String)> {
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

    /// Whether a section row of the description is shown: none the description hides, and Rumble where a console's games drive a motor (the game running's console, else any).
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
    pub(super) fn consoles_holding(&self, key: &str) -> Vec<String> {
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
}

mod bindings_editor;
mod bindings_wizard;
mod card_and_sidebar;
mod pad_board;

pub use card_and_sidebar::{GameRow, CARD_BINDINGS, SWAP};
