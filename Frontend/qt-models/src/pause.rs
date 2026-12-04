//! The Pause Card's pages as plain data (EmuSen_Interface.md §2.8, §18.5, §20; EmuSen_Qt.md §7.1 step 7, §7.3): the
//! card's state (`Card`), its rows and words from the facts the running session gives, its context pane, and what a
//! choice, a step, B or a shoulder does. No Qt here; `PauseModel` puts it on Qt. The rows and words are Mistress's
//! (`GameMenuRows`, `LeaveRows`, `ReelRows`, `PauseCardPane`), so the two front ends say the same.

use crate::card;
use crate::cards;
use crate::cheats::{on_words, Switch};
use crate::help::Screen;
use crate::library::GameRow;
use crate::reel::{self, Reel};
use crate::settings_card::{CardPage, CardRows};
use emusen_crystal_client::shapes::{RewindReel, SessionInfo};
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};

/// A page of the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    First,
    SaveSlots,
    LoadSlots,
    Leave,
    /// Rewind's reel (§20.1).
    Reel,
    /// Game Options (§18.5, Mistress's `GameOptionsRows`).
    Options,
    /// Change Disc (§20.2): the game's own discs, the console's other games, the tray.
    Disc,
    /// Game Options ▸ Memory Cards (§18.5): the console's cards, the same description as Settings' (`cards.rs`).
    Cards,
    /// A medium's drawer of cards, by its place among the media, from Memory Cards' Cards row.
    Drawer(usize),
    /// One of Leave's questions, on the card form's question page (`card::question`).
    Ask(Ask),
    /// Game Options ▸ Controllers (§20.3): a page of Settings' one description (`settings_controllers::game_rows`).
    Controllers,
    /// Game Options ▸ Cheats: the game's own list, each cheat a switch (cheats.rs).
    Cheats,
    /// Game Options ▸ Display and Sound: Settings' own rows for the running game (`settings_card.rs`).
    Settings(CardPage),
}

/// Leave's questions, each asked before an end (Mistress's `LeaveRows`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Restart,
    QuitGame,
    QuitEmuSen,
}

impl Ask {
    /// The row on Leave that asks it.
    fn key(self) -> &'static str {
        match self {
            Ask::Restart => RESTART,
            Ask::QuitGame => QUIT_GAME,
            Ask::QuitEmuSen => QUIT_EMUSEN,
        }
    }

    /// The question as the card form's question page: its title, its sentence, No then Yes.
    fn page(self) -> card::Page {
        match self {
            Ask::Restart => card::question("Restart Game?", "The game starts again from the beginning. Progress since your last save is lost."),
            Ask::QuitGame => card::question("Quit Game?", "The game closes and the library comes back."),
            Ask::QuitEmuSen => card::question("Quit EmuSen?", "The game closes, then EmuSen."),
        }
    }
}

/// The slots Save and Load step through.
pub const SLOTS: u32 = 8;
/// Save and Load State's hotkeys with no game open, in Mistress's words (MainWindow.axaml.cs:686, 718).
pub const NO_GAME_SAVE: &str = "Save State: no ROM loaded";
pub const NO_GAME_LOAD: &str = "Load State: no ROM loaded";

/// The speeds the Speed row steps through, in percent of the game's own; 0 is unthrottled (Mistress's `StepSpeed`).
pub const SPEEDS: [u32; 3] = [25, 100, 300];

/// One state slot as the pane shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlotFact {
    pub slot: u32,
    pub exists: bool,
    /// When it was saved, worded in the player's time ("Sun 8 Nov, 21:42"); empty where nothing is saved.
    pub when: String,
    /// Its picture's address, empty for none.
    pub picture: String,
}

/// What the session says the card's words are made from.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    /// The slot Save and Load act on, 1 to 8.
    pub slot: u32,
    /// Slots 1 to 8, as far as they were read.
    pub slots: Vec<SlotFact>,
    /// Short slot timestamps for Eclipse Pause Card, keyed by slot number (EclipsePause:51).
    pub slot_when: std::collections::BTreeMap<u32, String>,
    /// Why Rewind cannot open, where it cannot.
    pub rewind_why: Option<String>,
    /// How far back the reel reaches, in seconds.
    pub rewind_seconds: f64,
    /// The frames of the reel's moments that hold a picture, oldest first.
    pub held: Vec<u64>,
    /// The session's frame count: the present.
    pub now: u64,
    /// The game's frames a second.
    pub hz: f64,
    /// The game's speed, in percent of its own; 0 unthrottled.
    pub speed: u32,
    /// The address the session's pictures are served under, ending in a slash ("image://session/3/").
    pub pictures: String,
    /// The game's file, its system as the library keys it, and its discs as the runtime says.
    pub path: String,
    pub system: String,
    pub discs: DiscFacts,
    /// Whether player 2 has a pad, so Swap Players is offered.
    pub second_player: bool,
    /// The console's cards, their schema rows and the values the console holds.
    pub cards: CardFacts,
    /// The game's own cheats, in its list's order.
    pub cheats: Vec<Switch>,
    /// Whether the session's master cheat switch is enabled.
    pub master_cheats: bool,
    /// Active shader display name for the Pause Drawer top-right badge.
    pub active_shader: String,
    /// Friendly active core name for the Pause Drawer subtitle.
    pub active_core: String,
}

/// The running console's cards as the card manager lists them, with the schema's rows for their mode and slots.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardFacts {
    pub console: String,
    pub media: Vec<cards::Medium>,
    pub schema: Vec<emusen_crystal_client::shapes::SettingRow>,
    pub values: std::collections::BTreeMap<String, String>,
}

impl CardFacts {
    pub fn value(&self, key: &str) -> String {
        self.values.get(key).cloned().or_else(|| self.schema.iter().find(|r| r.key == key).and_then(|r| r.default.clone())).unwrap_or_default()
    }

    pub fn rows(&self) -> Vec<cards::Row> {
        cards::rows(&self.media, &self.schema, &|k| self.value(k), true)
    }

    fn to_json(&self) -> Value {
        json!({ "console": self.console, "media": self.media.iter().map(cards::Medium::to_json).collect::<Vec<_>>(),
                "schema": crate::schema::to_json(&self.schema), "values": self.values })
    }

    fn from_json(v: &Value) -> CardFacts {
        CardFacts {
            console: v["console"].as_str().unwrap_or_default().to_owned(),
            media: cards::media(&v["media"]),
            schema: serde_json::from_value(v["schema"].clone()).unwrap_or_default(),
            values: serde_json::from_value(v["values"].clone()).unwrap_or_default(),
        }
    }
}

/// The session's drive (Mistress's `Discs`): how many discs the game has, the one in, and whether it can change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiscFacts {
    pub count: u32,
    pub index: Option<u32>,
    /// The runtime named a disc in the drive by an index this program cannot read.
    pub unread: bool,
    pub can_change: bool,
    pub lid_open: bool,
}

impl Default for Facts {
    fn default() -> Self {
        Facts {
            slot: 1,
            slots: Vec::new(),
            slot_when: std::collections::BTreeMap::new(),
            rewind_why: None,
            rewind_seconds: 0.0,
            held: Vec::new(),
            now: 0,
            hz: 60.0,
            speed: 100,
            pictures: String::new(),
            path: String::new(),
            system: String::new(),
            discs: DiscFacts::default(),
            second_player: false,
            cards: CardFacts::default(),
            cheats: Vec::new(),
            master_cheats: true,
            active_shader: String::new(),
            active_core: String::new(),
        }
    }
}

impl Facts {
    /// The facts as plain data, the way they cross from `SessionModel` to `PauseModel`.
    pub fn to_json(&self) -> String {
        let slots: Vec<Value> =
            self.slots.iter().map(|s| json!({ "slot": s.slot, "exists": s.exists, "when": s.when, "picture": s.picture })).collect();
        json!({ "slot": self.slot, "slots": slots, "slotWhen": self.slot_when, "rewindWhy": self.rewind_why, "rewindSeconds": self.rewind_seconds,
                "held": self.held, "now": self.now, "hz": self.hz, "speed": self.speed, "pictures": self.pictures,
                "path": self.path, "system": self.system, "secondPlayer": self.second_player, "cards": self.cards.to_json(),
                "cheats": self.cheats.iter().map(|c| json!({ "description": c.description, "on": c.on })).collect::<Vec<_>>(),
                "masterCheats": self.master_cheats,
                "activeShader": self.active_shader,
                "activeCore": self.active_core,
                "discs": { "count": self.discs.count, "index": self.discs.index, "unread": self.discs.unread, "canChange": self.discs.can_change, "lidOpen": self.discs.lid_open } })
        .to_string()
    }

    /// The facts read back; what is missing keeps its default.
    pub fn from_json(text: &str) -> Facts {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let d = Facts::default();
        let words = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let slots = v["slots"].as_array().map_or_else(Vec::new, |a| {
            a.iter()
                .map(|s| SlotFact {
                    slot: s["slot"].as_u64().unwrap_or(0) as u32,
                    exists: s["exists"].as_bool().unwrap_or(false),
                    when: words(&s["when"]),
                    picture: words(&s["picture"]),
                })
                .collect()
        });
        Facts {
            slot: v["slot"].as_u64().map_or(d.slot, |n| n as u32),
            slots,
            slot_when: serde_json::from_value(v["slotWhen"].clone()).unwrap_or_default(),
            rewind_why: v["rewindWhy"].as_str().map(str::to_string),
            rewind_seconds: v["rewindSeconds"].as_f64().unwrap_or(d.rewind_seconds),
            held: v["held"].as_array().map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_u64).collect()),
            now: v["now"].as_u64().unwrap_or(d.now),
            hz: v["hz"].as_f64().unwrap_or(d.hz),
            speed: v["speed"].as_u64().map_or(d.speed, |n| n as u32),
            pictures: words(&v["pictures"]),
            path: words(&v["path"]),
            system: words(&v["system"]),
            discs: DiscFacts {
                count: v["discs"]["count"].as_u64().unwrap_or(0) as u32,
                index: v["discs"]["index"].as_u64().map(|i| i as u32),
                unread: v["discs"]["unread"].as_bool().unwrap_or(false),
                can_change: v["discs"]["canChange"].as_bool().unwrap_or(false),
                lid_open: v["discs"]["lidOpen"].as_bool().unwrap_or(false),
            },
            second_player: v["secondPlayer"].as_bool().unwrap_or(false),
            cards: CardFacts::from_json(&v["cards"]),
            cheats: v["cheats"].as_array().map_or_else(Vec::new, |a| {
                a.iter().map(|c| Switch { description: words(&c["description"]), on: c["on"].as_bool().unwrap_or(false) }).collect()
            }),
            master_cheats: v["masterCheats"].as_bool().unwrap_or(true),
            active_shader: words(&v["activeShader"]),
            active_core: words(&v["activeCore"]),
        }
    }

    /// Whether the slot Save and Load act on holds a state.
    pub fn saved(&self) -> bool {
        self.slot_fact(self.slot).is_some_and(|s| s.exists)
    }

    fn slot_fact(&self, slot: u32) -> Option<&SlotFact> {
        self.slots.iter().find(|s| s.slot == slot)
    }

    /// The reel's picture of the moment at `frame`, or of the present.
    pub fn moment_picture(&self, mark: &reel::Mark) -> String {
        if self.pictures.is_empty() {
            String::new()
        } else if mark.now {
            format!("{}now", self.pictures)
        } else {
            format!("{}reel/{}", self.pictures, mark.frame)
        }
    }
}

/// The rewind facts from the runtime's reads of a paused session, as Mistress reads them (`RewindUnavailable`,
/// `RewindHeld`, `ReelOf`); `reel` is none where it could not be read. The slots, the speed and the pictures' address
/// are the session model's to fill.
pub fn facts_of(info: &SessionInfo, reel: Option<&RewindReel>) -> Facts {
    let rewind_why = if info.rewind_capture != Some(true) {
        Some(info.rewind_withheld.clone().unwrap_or_else(|| NOT_KEPT.to_string()))
    } else if reel.is_none_or(|r| r.snapshot_bytes == 0) {
        Some(NOTHING_YET.to_string())
    } else {
        None
    };
    let rewind_seconds = match (reel.map(|r| r.moments.as_slice()), info.frame_rate_hz) {
        (Some([first, .., last]), hz) if hz > 0.0 => (last.frame - first.frame) as f64 / hz,
        _ => 0.0,
    };
    let held = reel.map_or_else(Vec::new, |r| r.moments.iter().filter(|m| m.picture.is_some()).map(|m| m.frame).collect());
    let hz = if info.frame_rate_hz > 0.0 { info.frame_rate_hz } else { 60.0 };
    let d = &info.discs;
    let discs = DiscFacts { count: d.count, index: d.index, unread: d.unread_index.is_some(), can_change: d.can_change, lid_open: d.lid_open };
    let path = info.game.as_ref().map(|g| g.path.clone()).unwrap_or_default();
    Facts { rewind_why, rewind_seconds, held, now: info.total_frames, hz, path, system: info.system.clone(), discs, ..Facts::default() }
}

/// An own disc's value where the runtime named the disc in the drive by an index this program cannot read.
pub const UNREAD_DISC: &str = "Not known";

/// What a slot with nothing in it, or a picture not to be had, says.
pub const EMPTY: &str = "Empty";
const NOT_KEPT: &str = "not kept for this engine";
const NOTHING_YET: &str = "nothing to go back to yet";

/// One row: its key (what a choice of it does), its words, and how it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub key: &'static str,
    pub label: String,
    pub value: String,
    /// Left and Right step its value: drawn ◂ value ▸.
    pub steps: bool,
    /// A choice of it turns to a page of its own: drawn ▸.
    pub opens: bool,
    /// The last row of a section, its rule drawn lighter.
    pub section_end: bool,
    /// Greyed: a hint, chosen to no effect.
    pub dimmed: bool,
}

fn row(key: &'static str, label: &str, value: String) -> Row {
    Row { key, label: label.to_string(), value, steps: false, opens: false, section_end: false, dimmed: false }
}

pub const RESUME: &str = "resume";
pub const SCREENSHOT: &str = "screenshot";
pub const REWIND: &str = "rewind";
pub const SAVE: &str = "save";
pub const LOAD: &str = "load";
pub const SLOT_PICK: &str = "slotPick";
pub const MASTER_CHEATS: &str = "masterCheats";
pub const APPLY_CHEATS: &str = "applyCheats";
pub const SPEED: &str = "speed";
pub const LEAVE: &str = "leave";
pub const LIBRARY: &str = "library";
pub const RESTART: &str = "restart";
pub const QUIT_GAME: &str = "quitGame";
pub const QUIT_EMUSEN: &str = "quitEmuSen";
pub const GO_BACK: &str = "goBack";
pub const MOMENT: &str = "moment";
pub const HOLD: &str = "hold";
pub const OPTIONS: &str = "options";
pub const CHANGE_DISC: &str = "changeDisc";
pub const SWAP: &str = "swapPlayers";
pub const CHEATS: &str = "cheats";
pub const CONTROLLERS: &str = "controllers";
pub const DISPLAY: &str = "display";
pub const SOUND: &str = "sound";
pub const MEMORY_CARDS: &str = "memoryCards";
/// A row of Memory Cards' page, each found by its place on the page.
pub const MEMORY_CARD: &str = "memoryCard";
/// A disc of the game's own, another game of the console, and the tray, on Change Disc's page.
pub const OWN_DISC: &str = "ownDisc";
pub const OTHER_DISC: &str = "otherDisc";
pub const TRAY: &str = "tray";

/// A row of Controllers' page, each found by its place on the page.
pub const CONTROLLER: &str = "controller";
/// A cheat of Cheats' page, each found by its place on the page.
pub const CHEAT: &str = "cheat";
/// Eclipse's live in-game cheat search overlay.
pub const CHEAT_SEARCH: &str = "cheatSearch";
/// Eclipse's link from Pause Cheats to the Cheats tool.
pub const MANAGE_CHEATS: &str = "manageCheats";
/// Eclipse's System Telemetry & Dynamic Core Debug entry in Pause -> Game Options.
pub const SYSTEM_DEBUG: &str = "systemDebug";
/// Eclipse's full-screen Core Options entry in Pause Quick Menu and Game Options.
pub const CORE_OPTIONS: &str = "coreOptions";
/// A row of Display's or Sound's page, each found by its place on the page.
pub const SETTING: &str = "setting";

/// What Swap Players says once done. Mistress names each player's pad; the pads' names do not reach the session yet.
pub const SWAPPED: &str = "Players 1 and 2 swapped";

/// Said as a Frame Advance holds the game after its frame, as Mistress's status line said it.
pub const ADVANCED: &str = "Paused: advanced one frame";

/// The status line while the game is held.
pub const PAUSED: &str = "Paused";

/// The frame rate over the game, in whole frames a second.
pub fn fps_words(fps: f64) -> String {
    format!("{} FPS", fps.round())
}

/// Said as the Fast Forward hotkey goes down, as Mistress's `Notify` said it.
pub const FAST_FORWARD: &str = "Fast forward";

/// What A does on Change Disc, as Mistress says it (`DiscSentence`).
pub const DISC_SENTENCE: &str = "A swaps to this disc, as the console sees it.";
/// What A does on the eject row.
pub const EJECT_SENTENCE: &str = "A takes the disc out and leaves none in, as the console sees it.";

/// What Guide held with a button asks of the running game (EmuSen_BigPicture.md §48.7): Up saves to the slot, Down
/// loads it, the right shoulder takes a screenshot; the kit says only which button was chorded.
pub fn guide_chord(button: UiButton, slot: u32) -> Outcome {
    match button {
        UiButton::Up => Outcome::Save(slot),
        UiButton::Down => Outcome::Load(slot),
        UiButton::PageDown => Outcome::Screenshot,
        UiButton::Options | UiButton::Back => Outcome::RewindWindow,
        _ => Outcome::Nothing,
    }
}

/// The slot Save and Load act on, and whether anything is in it (Mistress's `SlotValue`).
pub fn slot_value(slot: u32, saved: bool) -> String {
    if saved { format!("Slot {slot}") } else { format!("Slot {slot} (Empty)") }
}

/// The Rewind row's value: why it cannot open, else the whole seconds the reel holds, else nothing.
pub fn rewind_value(facts: &Facts) -> String {
    match &facts.rewind_why {
        Some(why) => why.clone(),
        None if facts.rewind_seconds >= 1.0 => format!("{} s", facts.rewind_seconds.floor()),
        None => String::new(),
    }
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The Speed row's value (Mistress's `DescribeSpeed`).
pub fn speed_value(percent: u32) -> String {
    if percent == 0 { "unthrottled".to_string() } else { format!("{percent}%") }
}

/// What the card asks of the session or the window after a press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing changed.
    Nothing,
    /// The page, its rows or its pane changed.
    Shown,
    /// The card closes and the game resumes once it is gone.
    Resume,
    /// Home, the game kept suspended behind it.
    Library,
    /// The slot Save and Load act on, chosen.
    Slot(u32),
    /// The game's speed, chosen.
    Speed(u32),
    /// The slot saved, and the card closed.
    Save(u32),
    /// The slot loaded, and the card closed.
    Load(u32),
    /// The game returned to the moment at that frame, and the card closed.
    RewindTo(u64),
    /// The game started again from the beginning, and the card closed.
    Restart,
    /// The game closed and the library shown.
    QuitGame,
    /// The game closed, then the program.
    QuitEmuSen,
    /// The picture on show saved as a screenshot; the card stays.
    Screenshot,
    /// The game's own disc of that index put in, and the card closed.
    ChangeDisc(u32),
    /// The console's other game at that place on Change Disc's page put in (`Card::other`), and the card closed.
    InsertDisc(usize),
    /// The tray opened with no disc in, and the card closed.
    Eject,
    /// Players 1 and 2 swapped, and the card closed.
    SwapPlayers,
    /// A console's setting stored, a card's mode or slot; it goes in when the game next starts.
    Setting { key: String, value: String },
    /// A row of Controllers' page stepped (`by` ±1) or chosen (`by` 0), for Settings' description to carry out.
    Controllers { index: usize, by: i32 },
    /// The game's cheat at that place of its list switched on or off; the card stays.
    Cheat { index: usize, on: bool },
    /// The session's master cheat switch flipped; the card stays.
    MasterCheats(bool),
    /// Eclipse Pause Cheats staged a toggle locally without mutating the running session yet.
    Staged,
    /// Eclipse Pause Cheats committed all staged cheat switches and master state atomically.
    ApplyCheats { enabled: Vec<bool>, master: bool },
    /// Eclipse Pause Cheats' link to open the full Cheats tool.
    ManageCheats,
    /// Eclipse dedicated Rewind Preview Window opened.
    RewindWindow,
    /// Eclipse in-game Cheat Search workbench opened.
    CheatSearch,
    /// Eclipse System & Debug workbench opened while paused.
    SystemDebug,
    /// Eclipse full-screen Core Settings opened while paused.
    CoreOptions,
    /// Display's or Sound's page turned to, for Settings to read its rows for the running console.
    SettingsPage { page: CardPage, console: String },
    /// A row of Display's or Sound's page stepped (`by` ±1) or chosen (`by` 0), for Settings to carry out.
    Settings { index: usize, by: i32 },
    /// B on a page a door of Display's opened, for Settings to close.
    SettingsBack,
}

/// The context pane's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneKind {
    None,
    /// The reel's newest pictures, on the Rewind row.
    Reel,
    /// The focused moment and the strip, on the reel's page.
    Moment,
    /// The slots, on Save and Load.
    Slots,
    /// A disc's cover with its name and what A does, on Change Disc.
    Cover,
    /// A sentence alone.
    Sentence,
    /// Five-bar volume meter over sentence and muted lines, on Eclipse Pause Sound (Volume).
    Meter,
    /// Visual memory card tiles over a sentence, on Eclipse Pause Memory Cards Drawer.
    Drawer,
}

impl PaneKind {
    pub fn name(self) -> &'static str {
        match self {
            PaneKind::None => "none",
            PaneKind::Reel => "reel",
            PaneKind::Moment => "moment",
            PaneKind::Slots => "slots",
            PaneKind::Cover => "cover",
            PaneKind::Sentence => "sentence",
            PaneKind::Meter => "meter",
            PaneKind::Drawer => "drawer",
        }
    }
}

/// A picture of the pane with its words under it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    /// Its picture's address; empty for none, drawn as the empty slot.
    pub picture: String,
    pub name: String,
    pub when: String,
    pub ringed: bool,
}

/// The context pane: a large picture where it has one, a row of tiles, a sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pane {
    pub kind: PaneKind,
    pub big: String,
    pub tiles: Vec<Tile>,
    pub sentence: String,
    /// The words beside a cover: the disc's name.
    pub title: String,
    /// A muted line under the sentence (Controllers' page, as Mistress's pane's second line).
    pub muted: String,
    /// Filled bar count (0..=5) on Eclipse Pause Sound (Volume).
    pub bars: u8,
    pub slot_header: String,
    pub slot_hint: String,
    pub selected_label: String,
    pub slot_occupied: String,
}

impl Pane {
    fn none() -> Pane {
        Pane {
            kind: PaneKind::None,
            big: String::new(),
            tiles: Vec::new(),
            sentence: String::new(),
            title: String::new(),
            muted: String::new(),
            bars: 0,
            slot_header: String::new(),
            slot_hint: String::new(),
            selected_label: String::new(),
            slot_occupied: String::new(),
        }
    }

    /// The pane as plain data, the way it crosses from `PauseModel` to `PaneModel`.
    pub fn to_json(&self) -> String {
        let tiles: Vec<Value> = self
            .tiles
            .iter()
            .map(|t| json!({ "picture": t.picture, "name": t.name, "when": t.when, "ringed": t.ringed }))
            .collect();
        json!({
            "kind": self.kind.name(),
            "big": self.big,
            "tiles": tiles,
            "sentence": self.sentence,
            "title": self.title,
            "muted": self.muted,
            "bars": self.bars,
            "blank": EMPTY,
            "slotHeader": self.slot_header,
            "slotHint": self.slot_hint,
            "selectedLabel": self.selected_label,
            "slotOccupied": self.slot_occupied,
        })
        .to_string()
    }
}

/// The card: its page, the row focused, the reel while its page is open, and the session's facts.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub page: Page,
    pub current: usize,
    pub reel: Option<Reel>,
    pub facts: Facts,
    /// The console's games in the library, as `LibraryModel.gamesOf` lists them for the game's system.
    pub shelf: Vec<GameRow>,
    /// Controllers' rows, as Settings' description gives them (`SettingsModel.cardControllers`).
    pub controllers: Vec<crate::settings_controllers::GameRow>,
    /// Display's or Sound's rows, as Settings' description gives them (`SettingsModel.cardSettings`).
    pub settings: CardRows,
    /// Whether Eclipse Pause Card breadcrumbs, dividers, subtitle and help bar are active.
    pub eclipse: bool,
    pub cheat_search_hits: usize,
    pub cheat_search_frozen: usize,
    pub cheat_search_active: bool,
    pub quick_strip_base: u32,
    pub staged_cheats: Option<Vec<Switch>>,
    pub staged_master_cheats: Option<bool>,
}

impl Default for Card {
    fn default() -> Self {
        Card {
            page: Page::First,
            current: 0,
            reel: None,
            facts: Facts::default(),
            shelf: Vec::new(),
            controllers: Vec::new(),
            settings: CardRows::default(),
            eclipse: false,
            cheat_search_hits: 0,
            cheat_search_frozen: 0,
            cheat_search_active: false,
            quick_strip_base: 1,
            staged_cheats: None,
            staged_master_cheats: None,
        }
    }
}

impl Card {
    /// The card opened: its first page, on Resume.
    pub fn open(&mut self) {
        self.clear_staged_cheats();
        self.turn(Page::First, 0);
    }

    fn clear_staged_cheats(&mut self) {
        self.staged_cheats = None;
        self.staged_master_cheats = None;
    }

    /// Replaces the card's session facts, clearing staged cheat edits unless dirty on `Page::Cheats`.
    pub fn take_facts(&mut self, facts: Facts) {
        self.facts = facts;
        if self.page != Page::Cheats || !self.cheats_dirty() {
            self.clear_staged_cheats();
        }
    }

    pub fn effective_cheats(&self) -> &[Switch] {
        self.staged_cheats.as_deref().unwrap_or(&self.facts.cheats)
    }

    pub fn effective_master_cheats(&self) -> bool {
        self.staged_master_cheats.unwrap_or(self.facts.master_cheats)
    }

    pub fn cheats_pending_count(&self) -> usize {
        let mut count = usize::from(self.effective_master_cheats() != self.facts.master_cheats);
        if let Some(staged) = self.staged_cheats.as_ref() {
            for (s, f) in staged.iter().zip(self.facts.cheats.iter()) {
                if s.on != f.on {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn cheats_dirty(&self) -> bool {
        self.cheats_pending_count() > 0
    }

    fn cheat_slot_at(&self, row_index: usize) -> Option<usize> {
        let rows = self.rows();
        if rows.get(row_index)?.key != CHEAT {
            return None;
        }
        Some(rows[..row_index].iter().filter(|r| r.key == CHEAT).count())
    }

    fn turn(&mut self, page: Page, at: usize) {
        if self.page != page {
            self.clear_staged_cheats();
        }
        self.page = page;
        self.current = at;
        if page != Page::Reel {
            self.reel = None;
        }
    }

    /// The page's rows. The first page holds Mistress's seven, with Change Disc where the game's drive can change and Swap
    /// Players where player 2 has a pad and the page has room for it, before Game Options' section (§48.3).
    pub fn rows(&self) -> Vec<Row> {
        let facts = &self.facts;
        match self.page {
            Page::First => {
                let slot = slot_value(facts.slot, facts.saved());
                let occupied = (1..=SLOTS).filter(|s| facts.slot_fact(*s).is_some_and(|f| f.exists)).count();
                let mut rows = if self.eclipse {
                    let cheat_badge = if self.cheat_search_active || self.cheat_search_frozen > 0 {
                        format!(
                            "{} · {}",
                            crate::words::counted(self.cheat_search_hits, "Hit", "Hits"),
                            crate::words::counted(self.cheat_search_frozen, "Frozen", "Frozen")
                        )
                    } else {
                        "Search".to_string()
                    };
                    let rewind_disabled = facts.rewind_why.is_some() || reel::marks_of(&facts.held, facts.now, facts.hz).len() < 2;
                    let rewind_badge = if facts.rewind_why.is_some() { "Unavailable".to_string() } else { rewind_value(facts) };
                    vec![
                        row(RESUME, "Resume", String::new()),
                        Row { steps: true, opens: true, ..row(SAVE, "Save State", "All 8".to_string()) },
                        Row { steps: true, opens: true, ..row(LOAD, "Load State", format!("{occupied} Ready")) },
                        Row { opens: true, dimmed: rewind_disabled, ..row(REWIND, "Rewind", rewind_badge) },
                        Row { opens: true, ..row(CHEAT_SEARCH, "Cheat Search", cheat_badge) },
                        Row { steps: true, ..row(SPEED, "Speed", speed_value(facts.speed)) },
                        Row { section_end: true, ..row(SCREENSHOT, "Take Screenshot", "Capture".to_string()) },
                    ]
                } else {
                    vec![
                        row(RESUME, "Resume", String::new()),
                        Row { dimmed: facts.rewind_why.is_some(), ..row(REWIND, "Rewind", rewind_value(facts)) },
                        Row { steps: true, ..row(SAVE, "Save State", slot.clone()) },
                        Row { steps: true, dimmed: !facts.saved(), ..row(LOAD, "Load State", slot) },
                        Row { steps: true, ..row(SPEED, "Speed", speed_value(facts.speed)) },
                    ]
                };
                if facts.discs.can_change {
                    rows.push(Row { opens: true, ..row(CHANGE_DISC, "Change Disc", String::new()) });
                } else if facts.second_player {
                    rows.push(row(SWAP, "Swap Players 1 and 2", String::new()));
                }
                if !self.eclipse {
                    if let Some(last) = rows.last_mut() {
                        last.section_end = true;
                    }
                } else {
                    rows.push(Row { opens: true, ..row(CORE_OPTIONS, "Core Options", String::new()) });
                }
                rows.push(Row { opens: true, ..row(OPTIONS, "Game Options", String::new()) });
                rows.push(Row { opens: true, ..row(LEAVE, "Leave", String::new()) });
                rows
            }
            Page::SaveSlots | Page::LoadSlots => {
                let is_load = self.page == Page::LoadSlots;
                (1..=SLOTS)
                    .map(|slot| {
                        let fact = facts.slot_fact(slot);
                        let exists = fact.is_some_and(|f| f.exists);
                        let when = if exists {
                            facts
                                .slot_when
                                .get(&slot)
                                .filter(|w| !w.is_empty())
                                .cloned()
                                .or_else(|| fact.map(|f| f.when.clone()))
                                .unwrap_or_default()
                        } else {
                            EMPTY.to_string()
                        };
                        Row { dimmed: is_load && !exists, ..row(SLOT_PICK, &format!("Slot {slot}"), when) }
                    })
                    .collect()
            }
            Page::Options => {
                let mut rows = Vec::new();
                // A game with no cheats has no Cheats row, as on its game page (decided by the tester, 2026-11-13).
                if !facts.cheats.is_empty() {
                    rows.push(Row { opens: true, ..row(CHEATS, "Cheats", String::new()) });
                }
                rows.extend([
                    Row { opens: true, ..row(CONTROLLERS, "Controllers", String::new()) },
                    Row { opens: true, ..row(DISPLAY, "Display", String::new()) },
                    Row { opens: true, ..row(SOUND, "Sound", String::new()) },
                ]);
                if facts.discs.can_change {
                    rows.push(Row { opens: true, ..row(MEMORY_CARDS, "Memory Cards", String::new()) });
                }
                if self.eclipse {
                    rows.push(Row { opens: true, ..row(CORE_OPTIONS, "Core Options", String::new()) });
                    rows.push(Row { opens: true, ..row(SYSTEM_DEBUG, "System & Debug", String::new()) });
                }
                rows
            }
            Page::Disc => self.disc_rows(),
            Page::Cheats => {
                let mut rows = Vec::new();
                if self.eclipse {
                    let pending = self.cheats_pending_count();
                    let apply_label = if pending > 0 { format!("Apply Cheats ({pending})") } else { "Apply Cheats".to_owned() };
                    rows.push(Row { steps: true, ..row(MASTER_CHEATS, "Master Cheats Switch", on_words(self.effective_master_cheats()).to_owned()) });
                    rows.push(Row { section_end: true, ..row(APPLY_CHEATS, &apply_label, String::new()) });
                    let cheats = self.effective_cheats();
                    let last_cheat = cheats.len().saturating_sub(1);
                    rows.extend(cheats.iter().enumerate().map(|(i, c)| Row {
                        steps: true,
                        section_end: !cheats.is_empty() && i == last_cheat,
                        ..row(CHEAT, &c.description, on_words(c.on).to_owned())
                    }));
                    rows.push(Row { opens: true, ..row(CHEAT_SEARCH, "Search for cheats…", String::new()) });
                    rows.push(Row { opens: true, ..row(MANAGE_CHEATS, "All cheats…", String::new()) });
                } else {
                    rows.extend(facts.cheats.iter().map(|c| Row { steps: true, ..row(CHEAT, &c.description, on_words(c.on).to_owned()) }));
                }
                rows
            }
            Page::Controllers => self
                .controllers
                .iter()
                .map(|r| Row { steps: r.steps, opens: r.opens, dimmed: r.dimmed, section_end: self.eclipse && r.section_end, ..row(CONTROLLER, &r.label, r.value.clone()) })
                .collect(),
            Page::Settings(_) => self
                .settings_rows()
                .iter()
                .map(|r| Row { steps: r.steps, opens: r.opens, dimmed: r.dimmed, ..row(SETTING, &r.label, r.value.clone()) })
                .collect(),
            Page::Cards => {
                let raw = self.facts.cards.rows();
                raw.iter()
                    .enumerate()
                    .map(|(i, r)| {
                        let slot_end = matches!(r.part, cards::Part::Slot(_)) && raw.get(i + 1).is_some_and(|n| !matches!(n.part, cards::Part::Slot(_)));
                        Row { steps: r.steps, opens: r.opens, dimmed: r.held, section_end: self.eclipse && slot_end, ..row(MEMORY_CARD, &r.label, r.value.clone()) }
                    })
                    .collect()
            }
            Page::Drawer(at) => self
                .facts
                .cards
                .media
                .get(at)
                .map(cards::drawer_rows)
                .unwrap_or_default()
                .into_iter()
                .map(|r| row(MEMORY_CARD, &r.label, r.value))
                .collect(),
            Page::Leave => vec![
                Row { section_end: self.eclipse, ..row(LIBRARY, "Back to Library", String::new()) },
                row(RESTART, "Restart Game...", String::new()),
                row(QUIT_GAME, "Quit Game...", String::new()),
                row(QUIT_EMUSEN, "Quit EmuSen...", String::new()),
            ],
            Page::Ask(ask) => ask
                .page()
                .rows
                .iter()
                .map(|r| row(if r.key == card::YES { card::YES } else { card::NO }, &r.label, String::new()))
                .collect(),
            Page::Reel => {
                let reel = self.reel.as_ref();
                let label = reel.and_then(Reel::focused).map(reel::Mark::label).unwrap_or_default();
                vec![
                    row(GO_BACK, &reel.map(Reel::go_back_words).unwrap_or_default(), String::new()),
                    Row { steps: true, ..row(MOMENT, "Moment", label) },
                    Row { dimmed: true, ..row(HOLD, "Hold ◂ to scrub", String::new()) },
                ]
            }
        }
    }

    /// The game's name the card is titled by: the library's title of it, else its own (a console started empty has no
    /// game the library names).
    fn named(&self, game: &str) -> String {
        if game.is_empty() { self.own_title() } else { game.to_owned() }
    }

    /// The page's title over its rows: the game's on the first, the page's own name on the others.
    pub fn title(&self, game: &str) -> String {
        match self.page {
            Page::First => self.named(game),
            Page::SaveSlots => "Save State (8 Slots)".to_string(),
            Page::LoadSlots => "Load State (8 Slots)".to_string(),
            Page::Leave => "Leave".to_string(),
            Page::Reel => "Rewind".to_string(),
            Page::Options => "Game Options".to_string(),
            Page::Disc => "Change Disc".to_string(),
            Page::Cards => "Memory Cards".to_string(),
            Page::Controllers => "Controllers".to_string(),
            Page::Cheats => "Cheats".to_string(),
            Page::Settings(_) if !self.settings.title.is_empty() => self.settings.title.clone(),
            Page::Settings(CardPage::Display) => "Display".to_string(),
            Page::Settings(CardPage::Sound) => "Sound".to_string(),
            Page::Drawer(at) => self.facts.cards.media.get(at).map(|m| format!("{}s", m.title)).unwrap_or_default(),
            Page::Ask(ask) => ask.page().title,
        }
    }

    /// The way back under a page's title: the game, on every page but the first.
    pub fn breadcrumb(&self, game: &str) -> String {
        match self.page {
            Page::First => String::new(),
            Page::Ask(ask) => ask.page().breadcrumb,
            _ => self.named(game),
        }
    }

    /// Breadcrumb for the active theme: Eclipse's PAUSED or subpage trail, or reference breadcrumb.
    pub fn breadcrumb_for(&self, game: &str, console: &str) -> String {
        if !self.eclipse {
            return self.breadcrumb(game);
        }
        let sys = if !console.is_empty() { console } else { &self.facts.cards.console };
        let title = self.named(game);
        match self.page {
            Page::First => crate::words::line(&[PAUSED, sys]),
            Page::SaveSlots | Page::LoadSlots | Page::Options | Page::Leave | Page::Ask(_) | Page::Disc | Page::Reel => crate::words::line(&[PAUSED, sys, &title]),
            Page::Controllers | Page::Cards | Page::Cheats => crate::words::line(&[&title, "Game Options"]),
            Page::Settings(_) if self.settings.title.is_empty() => crate::words::line(&[&title, "Game Options"]),
            Page::Settings(CardPage::Display) => crate::words::line(&[&title, "Display"]),
            Page::Settings(CardPage::Sound) => crate::words::line(&[&title, "Sound"]),
            Page::Drawer(_) => crate::words::line(&[&title, "Memory Cards"]),
        }
    }

    fn display_mode(&self) -> Option<&str> {
        let rows = self.settings_rows();
        for key in ["shader", "crtprofile", "screen"] {
            if let Some(r) = rows.iter().find(|r| r.key == key && !r.value.is_empty()) {
                return Some(r.value.as_str());
            }
        }
        None
    }

    /// Question or live shader subtitle shown under the heading on Eclipse Pause Ask and Display pages.
    pub fn subtitle_for(&self, console: &str) -> String {
        match self.page {
            Page::Ask(ask) if self.eclipse => ask.page().breadcrumb,
            Page::Settings(CardPage::Display) if self.eclipse && self.settings.title.is_empty() => {
                let sys = if !console.is_empty() { console } else { &self.facts.cards.console };
                let Some(mode) = self.display_mode() else { return String::new() };
                if !sys.is_empty() {
                    format!("The {sys}'s active shader, drawn on the paused frame behind the card: {mode}.")
                } else {
                    format!("Drawn on the paused frame behind the card: {mode}.")
                }
            }
            _ => String::new(),
        }
    }

    /// Question or shader subtitle using the facts' console name.
    pub fn subtitle(&self) -> String {
        self.subtitle_for("")
    }

    /// Bottom-right live preview pill text on Eclipse Pause Display ("Tower Set · Balanced").
    pub fn badge(&self, game: &str) -> String {
        if !self.eclipse || self.page != Page::Settings(CardPage::Display) || !self.settings.title.is_empty() {
            return String::new();
        }
        let Some(mode) = self.display_mode() else { return String::new() };
        crate::words::line(&[&self.named(game), mode])
    }

    /// Footer row position ("4 of 8") for Eclipse Pause Card.
    pub fn position_line(&self) -> String {
        crate::words::position_line(self.current, self.rows().len())
    }

    fn key_at(&self, index: usize) -> Option<&'static str> {
        self.rows().get(index).map(|r| r.key)
    }

    /// The row focused moved.
    pub fn focus(&mut self, index: usize) -> Outcome {
        if index == self.current || index >= self.rows().len() {
            return Outcome::Nothing;
        }
        self.current = index;
        Outcome::Shown
    }

    /// A row chosen by its index on the page.
    pub fn choose(&mut self, index: usize) -> Outcome {
        self.current = index.min(self.rows().len().saturating_sub(1));
        match self.key_at(index) {
            Some(key) => self.act(key),
            None => Outcome::Nothing,
        }
    }

    /// A row's or a declared action's key acted on (help.rs's `resume`).
    pub fn act(&mut self, key: &str) -> Outcome {
        match key {
            RESUME => {
                self.clear_staged_cheats();
                Outcome::Resume
            }
            SCREENSHOT => Outcome::Screenshot,
            REWIND if self.eclipse => {
                if self.facts.rewind_why.is_some() || reel::marks_of(&self.facts.held, self.facts.now, self.facts.hz).len() < 2 {
                    Outcome::Nothing
                } else {
                    Outcome::RewindWindow
                }
            }
            REWIND => self.open_reel(),
            CHEAT_SEARCH if self.eclipse => Outcome::CheatSearch,
            SAVE if self.eclipse => {
                let at = self.facts.slot.saturating_sub(1).min(SLOTS - 1) as usize;
                self.turn(Page::SaveSlots, at);
                Outcome::Shown
            }
            LOAD if self.eclipse => {
                let at = self.facts.slot.saturating_sub(1).min(SLOTS - 1) as usize;
                self.turn(Page::LoadSlots, at);
                Outcome::Shown
            }
            SAVE => Outcome::Save(self.facts.slot),
            LOAD if self.facts.saved() => Outcome::Load(self.facts.slot),
            SLOT_PICK => {
                let slot = (self.current as u32 + 1).clamp(1, SLOTS);
                match self.page {
                    Page::SaveSlots => Outcome::Save(slot),
                    Page::LoadSlots if self.facts.slot_fact(slot).is_some_and(|f| f.exists) => Outcome::Load(slot),
                    _ => Outcome::Nothing,
                }
            }
            SPEED => self.step_speed(1),
            LEAVE => {
                self.turn(Page::Leave, 0);
                Outcome::Shown
            }
            OPTIONS => {
                self.turn(Page::Options, 0);
                Outcome::Shown
            }
            CHEATS if self.page == Page::Options && !self.facts.cheats.is_empty() => {
                self.turn(Page::Cheats, 0);
                Outcome::Shown
            }
            MASTER_CHEATS if self.eclipse && self.page == Page::Cheats => {
                self.staged_master_cheats = Some(!self.effective_master_cheats());
                Outcome::Staged
            }
            APPLY_CHEATS if self.eclipse && self.page == Page::Cheats => self.commit_staged_cheats(),
            CHEAT if self.page == Page::Cheats => {
                let Some(slot) = self.cheat_slot_at(self.current) else { return Outcome::Nothing };
                self.toggle_cheat_slot(slot)
            }
            MANAGE_CHEATS if self.eclipse && self.page == Page::Cheats => Outcome::ManageCheats,
            CONTROLLERS if self.page == Page::Options => {
                self.turn(Page::Controllers, 0);
                Outcome::Shown
            }
            CONTROLLER if self.page == Page::Controllers => match self.controllers.get(self.current) {
                Some(r) if r.key == crate::settings_controllers::SWAP => if r.dimmed { Outcome::Nothing } else { Outcome::SwapPlayers },
                Some(_) => Outcome::Controllers { index: self.current, by: 0 },
                None => Outcome::Nothing,
            },
            DISPLAY | SOUND if self.page == Page::Options => {
                let page = if key == DISPLAY { CardPage::Display } else { CardPage::Sound };
                self.turn(Page::Settings(page), 0);
                Outcome::SettingsPage { page, console: self.facts.cards.console.clone() }
            }
            SETTING if matches!(self.page, Page::Settings(_)) => match self.settings_rows().get(self.current) {
                Some(r) if !r.dimmed => Outcome::Settings { index: self.current, by: 0 },
                _ => Outcome::Nothing,
            },
            MEMORY_CARDS if self.page == Page::Options => {
                self.turn(Page::Cards, 0);
                Outcome::Shown
            }
            SYSTEM_DEBUG if self.eclipse && self.page == Page::Options => Outcome::SystemDebug,
            CORE_OPTIONS if self.eclipse => Outcome::CoreOptions,
            MEMORY_CARD if self.page == Page::Cards => self.open_drawer(self.current),
            CHANGE_DISC if self.facts.discs.can_change => {
                self.turn(Page::Disc, 0);
                Outcome::Shown
            }
            SWAP => Outcome::SwapPlayers,
            OWN_DISC | OTHER_DISC | TRAY if self.page == Page::Disc => self.put_in(self.current),
            LIBRARY => Outcome::Library,
            RESTART | QUIT_GAME | QUIT_EMUSEN if self.page == Page::Leave => {
                let ask = match key {
                    RESTART => Ask::Restart,
                    QUIT_GAME => Ask::QuitGame,
                    _ => Ask::QuitEmuSen,
                };
                self.turn(Page::Ask(ask), 0);
                Outcome::Shown
            }
            card::YES => match self.page {
                Page::Ask(Ask::Restart) => Outcome::Restart,
                Page::Ask(Ask::QuitGame) => Outcome::QuitGame,
                Page::Ask(Ask::QuitEmuSen) => Outcome::QuitEmuSen,
                _ => Outcome::Nothing,
            },
            card::NO => self.back(),
            GO_BACK => match self.reel.as_ref().and_then(Reel::focused) {
                Some(m) if !m.now => Outcome::RewindTo(m.frame),
                _ => Outcome::Resume,
            },
            _ => Outcome::Nothing,
        }
    }

    /// The reel's page, on its first stop before the present; nothing where Rewind cannot open.
    fn open_reel(&mut self) -> Outcome {
        if self.facts.rewind_why.is_some() {
            return Outcome::Nothing;
        }
        match Reel::open(reel::marks_of(&self.facts.held, self.facts.now, self.facts.hz)) {
            Some(r) => {
                self.turn(Page::Reel, 0);
                self.reel = Some(r);
                Outcome::Shown
            }
            None => Outcome::Nothing,
        }
    }

    /// Left (-1) or Right (+1) on a row; `held` for a held repeat.
    pub fn step(&mut self, index: usize, by: i32, held: bool) -> Outcome {
        match self.key_at(index) {
            Some(SAVE | LOAD) => Outcome::Slot((self.facts.slot as i64 - 1 + by as i64).rem_euclid(SLOTS as i64) as u32 + 1),
            Some(SPEED) => self.step_speed(by),
            Some(MEMORY_CARD) => self.step_card(index, by),
            Some(MASTER_CHEATS) if self.eclipse => {
                self.staged_master_cheats = Some(!self.effective_master_cheats());
                Outcome::Staged
            }
            Some(CHEAT) => {
                let Some(slot) = self.cheat_slot_at(index) else { return Outcome::Nothing };
                self.toggle_cheat_slot(slot)
            }
            Some(CONTROLLER) if self.controllers.get(index).is_some_and(|r| r.steps) => Outcome::Controllers { index, by },
            Some(SETTING) if self.settings_rows().get(index).is_some_and(|r| r.steps) => Outcome::Settings { index, by },
            Some(MOMENT | GO_BACK | HOLD) => self.reel_moved(|r| r.step(by, held)),
            _ => Outcome::Nothing,
        }
    }

    /// A shoulder or a trigger on the reel's page, as Mistress's reel takes them: the left shoulder 5 s further back, the
    /// right 5 s nearer, the left trigger the oldest moment, the right the present.
    pub fn shoulder(&mut self, button: UiButton) -> Outcome {
        match button {
            UiButton::PageUp => self.stride(1, false),
            UiButton::PageDown => self.stride(-1, false),
            UiButton::First => self.stride(1, true),
            UiButton::Last => self.stride(-1, true),
            _ => Outcome::Nothing,
        }
    }

    /// A shoulder (+1 further back) or a trigger (`end`) on the reel's page.
    pub fn stride(&mut self, back: i32, end: bool) -> Outcome {
        if self.page != Page::Reel {
            return Outcome::Nothing;
        }
        self.reel_moved(|r| if end { r.end(back) } else { r.stride(back) })
    }

    fn reel_moved(&mut self, change: impl FnOnce(&mut Reel)) -> Outcome {
        let Some(reel) = self.reel.as_mut() else { return Outcome::Nothing };
        let before = reel.at;
        change(reel);
        if reel.at == before { Outcome::Nothing } else { Outcome::Shown }
    }

    fn step_speed(&self, by: i32) -> Outcome {
        let at = SPEEDS.iter().position(|&s| s == self.facts.speed).unwrap_or(1) as i64;
        let to = SPEEDS[(at + by as i64).clamp(0, SPEEDS.len() as i64 - 1) as usize];
        if to == self.facts.speed { Outcome::Nothing } else { Outcome::Speed(to) }
    }

    /// B: back to the first page on the row that opened the page, or, on the first page, the game resumed.
    pub fn back(&mut self) -> Outcome {
        let (to, from) = match self.page {
            Page::First => return Outcome::Resume,
            Page::SaveSlots => (Page::First, SAVE),
            Page::LoadSlots => (Page::First, LOAD),
            Page::Leave => (Page::First, LEAVE),
            Page::Reel => (Page::First, REWIND),
            Page::Options => (Page::First, OPTIONS),
            Page::Disc => (Page::First, CHANGE_DISC),
            Page::Cards => (Page::Options, MEMORY_CARDS),
            Page::Controllers => (Page::Options, CONTROLLERS),
            Page::Cheats => (Page::Options, CHEATS),
            Page::Settings(_) if !self.settings.title.is_empty() => return Outcome::SettingsBack,
            Page::Settings(CardPage::Display) => (Page::Options, DISPLAY),
            Page::Settings(CardPage::Sound) => (Page::Options, SOUND),
            Page::Drawer(_) => (Page::Cards, MEMORY_CARD),
            Page::Ask(ask) => (Page::Leave, ask.key()),
        };
        let drawer = match self.page {
            Page::Drawer(at) => self.facts.cards.rows().iter().position(|r| r.part == cards::Part::Drawer && self.facts.cards.media.get(at).is_some_and(|m| m.medium == r.medium)),
            _ => None,
        };
        self.turn(to, 0);
        self.current = drawer.unwrap_or_else(|| self.rows().iter().position(|r| r.key == from).unwrap_or(0));
        Outcome::Shown
    }

    /// The help bar the page shows: Eclipse adds ◀ ▶ Value on stepped subpage rows.
    pub fn help(&self) -> Screen {
        match (self.page, self.key_at(self.current)) {
            (Page::First, Some(SAVE | LOAD)) if !self.eclipse => Screen::PauseSlots,
            (Page::First, _) => Screen::Pause,
            (Page::Reel, _) => Screen::PauseReel,
            (Page::Disc, _) => Screen::PauseDisc,
            (Page::Cheats, _) if self.eclipse => Screen::PauseCheats,
            _ if self.eclipse && self.rows().get(self.current).is_some_and(|r| r.steps) => Screen::PausePageValue,
            _ => Screen::PausePage,
        }
    }

    /// The context pane for the row focused (Mistress's `UpdateCardPane`).
    pub fn pane(&self) -> Pane {
        if self.eclipse {
            return Pane::none();
        }
        match (self.page, self.key_at(self.current)) {
            (Page::Reel, _) => self.moment_pane(),
            (Page::First, Some(REWIND)) => self.reel_pane(),
            (Page::First, Some(CHEAT_SEARCH)) if self.eclipse => Pane {
                kind: PaneKind::Sentence,
                sentence: "Scan memory while paused, poke or freeze addresses, and save cheats.".to_string(),
                ..Pane::none()
            },
            (Page::First, Some(key @ (SAVE | LOAD))) => self.slots_pane(key == LOAD),
            (Page::Disc, _) => self.disc_pane(),
            (Page::Cards, _) => self.cards_pane(),
            (Page::Controllers, _) => match self.controllers.get(self.current) {
                Some(r) => Pane {
                    kind: PaneKind::Sentence,
                    sentence: r.sentence.clone(),
                    muted: if self.eclipse && !r.muted_eclipse.is_empty() { r.muted_eclipse.clone() } else { r.muted.clone() },
                    ..Pane::none()
                },
                None => Pane::none(),
            },
            (Page::Drawer(at), _) if self.eclipse => self.drawer_pane(at),
            (Page::Drawer(_), _) => Pane { kind: PaneKind::Sentence, sentence: cards::DRAWER_CARD.to_owned(), ..Pane::none() },
            (Page::Settings(page), _) => {
                if self.eclipse && page == CardPage::Display && self.settings.title.is_empty() {
                    return Pane::none();
                }
                match self.settings_rows().get(self.current) {
                    Some(r) if self.eclipse && page == CardPage::Sound && r.key == "volume" => {
                        let pct = r.value.trim_end_matches('%').parse::<u8>().unwrap_or(0).min(100);
                        Pane { kind: PaneKind::Meter, bars: (pct + 19) / 20, sentence: r.sentence.clone(), muted: r.muted.clone(), ..Pane::none() }
                    }
                    Some(r) => Pane { kind: PaneKind::Sentence, sentence: r.sentence.clone(), muted: r.muted.clone(), ..Pane::none() },
                    None => Pane::none(),
                }
            }
            _ => Pane::none(),
        }
    }

    /// Display's or Sound's rows, once Settings has read them for the page shown: none while they are another page's.
    fn settings_rows(&self) -> &[crate::settings_controllers::GameRow] {
        match self.page {
            Page::Settings(page) if self.settings.page == page.key() => &self.settings.rows,
            _ => &[],
        }
    }

    /// Settings' rows for Display or Sound taken: a page a door opened or closed puts the focus where Settings says.
    pub fn take_settings(&mut self, rows: CardRows) -> bool {
        let turned = rows.title != self.settings.title || rows.page != self.settings.page;
        self.settings = rows;
        if turned && matches!(self.page, Page::Settings(_)) {
            self.current = self.settings.focus;
        }
        self.current = self.current.min(self.rows().len().saturating_sub(1));
        turned
    }

    /// A card row's words, kept split into sentence and muted on Eclipse.
    fn cards_pane(&self) -> Pane {
        let facts = &self.facts.cards;
        let Some(row) = facts.rows().into_iter().nth(self.current) else { return Pane::none() };
        let words = cards::pane(&facts.media, &row, &facts.schema, &|k| facts.value(k), &facts.console, true);
        if self.eclipse {
            Pane { kind: PaneKind::Sentence, sentence: words.lines.join(" "), muted: words.muted.join(" "), ..Pane::none() }
        } else {
            let sentence = words.lines.into_iter().chain(words.muted).collect::<Vec<_>>().join(" ");
            Pane { kind: PaneKind::Sentence, sentence, ..Pane::none() }
        }
    }

    /// Up to three sliding drawer card tiles centered around the focused card on Eclipse Pause Drawer.
    fn drawer_pane(&self, at: usize) -> Pane {
        let Some(medium) = self.facts.cards.media.get(at) else {
            return Pane { kind: PaneKind::Sentence, sentence: cards::DRAWER_CARD.to_owned(), ..Pane::none() };
        };
        let drawer = medium.drawer();
        let first = if drawer.len() <= 3 { 0 } else { (self.current as isize - 1).clamp(0, drawer.len() as isize - 3) as usize };
        let tiles = drawer
            .iter()
            .enumerate()
            .skip(first)
            .take(3)
            .map(|(i, c)| Tile { name: c.label.clone(), ringed: i == self.current, ..Tile::default() })
            .collect();
        Pane { kind: PaneKind::Drawer, tiles, sentence: cards::DRAWER_CARD.to_owned(), ..Pane::none() }
    }

    /// A, Left or Right on a cheat: staged in Eclipse until Apply Cheats, immediate in Reference.
    fn toggle_cheat_slot(&mut self, index: usize) -> Outcome {
        if !self.eclipse {
            return self.switch(index);
        }
        let staged = self.staged_cheats.get_or_insert_with(|| self.facts.cheats.clone());
        let Some(cheat) = staged.get_mut(index) else { return Outcome::Nothing };
        cheat.on = !cheat.on;
        Outcome::Staged
    }

    /// Commits staged Eclipse cheat switches and master state into facts and returns `Outcome::ApplyCheats`.
    fn commit_staged_cheats(&mut self) -> Outcome {
        let enabled: Vec<bool> = self.effective_cheats().iter().map(|c| c.on).collect();
        let master = match self.staged_master_cheats {
            Some(m) => m,
            None if !self.facts.master_cheats && enabled.iter().any(|&on| on) => true,
            None => self.facts.master_cheats,
        };
        for (c, &on) in self.facts.cheats.iter_mut().zip(enabled.iter()) {
            c.on = on;
        }
        self.facts.master_cheats = master;
        self.clear_staged_cheats();
        Outcome::ApplyCheats { enabled, master }
    }

    /// A, Left or Right on a cheat: turned the other way, in the card's facts at once and in the game by the outcome.
    fn switch(&mut self, index: usize) -> Outcome {
        let Some(cheat) = self.facts.cheats.get_mut(index) else { return Outcome::Nothing };
        cheat.on = !cheat.on;
        Outcome::Cheat { index, on: cheat.on }
    }

    /// A on a Memory Cards row: the drawer's page on a Cards row, else the mode or the slot one step on.
    fn open_drawer(&mut self, index: usize) -> Outcome {
        let rows = self.facts.cards.rows();
        let Some(row) = rows.get(index) else { return Outcome::Nothing };
        if row.part != cards::Part::Drawer {
            return self.step_card(index, 1);
        }
        let at = self.facts.cards.media.iter().position(|m| m.medium == row.medium).unwrap_or(0);
        self.turn(Page::Drawer(at), 0);
        Outcome::Shown
    }

    /// Left or Right on a card's mode or slot: the console's setting one step on.
    fn step_card(&mut self, index: usize, by: i32) -> Outcome {
        let facts = &self.facts.cards;
        let Some(row) = facts.rows().into_iter().nth(index) else { return Outcome::Nothing };
        match cards::step(&row, &facts.schema, &|k| facts.value(k), by) {
            Some((key, value)) => {
                self.facts.cards.values.insert(key.clone(), value.clone());
                Outcome::Setting { key, value }
            }
            None => Outcome::Nothing,
        }
    }

    fn reel_pane(&self) -> Pane {
        let facts = &self.facts;
        if let Some(why) = &facts.rewind_why {
            return Pane { kind: PaneKind::Reel, sentence: format!("Rewind: {why}"), ..Pane::none() };
        }
        let newest = facts.held.last().copied().unwrap_or(0);
        let start = facts.held.len().saturating_sub(3);
        let tiles = facts.held[start..]
            .iter()
            .map(|&frame| {
                let mark = reel::Mark { frame, seconds_back: (newest - frame) as f64 / facts.hz, now: false };
                Tile { picture: facts.moment_picture(&mark), name: reel::ago(mark.seconds_back), ..Tile::default() }
            })
            .collect();
        Pane { kind: PaneKind::Reel, tiles, sentence: reel::held_words(facts.rewind_seconds), ..Pane::none() }
    }

    fn moment_pane(&self) -> Pane {
        let Some(reel) = self.reel.as_ref() else { return Pane::none() };
        let Some(focused) = reel.focused() else { return Pane::none() };
        let tiles = reel
            .strip()
            .into_iter()
            .map(|i| {
                let mark = &reel.marks[i];
                Tile { picture: self.facts.moment_picture(mark), name: mark.short(), ringed: i == reel.at, ..Tile::default() }
            })
            .collect();
        Pane { kind: PaneKind::Moment, big: self.facts.moment_picture(focused), tiles, sentence: reel.sentence(), ..Pane::none() }
    }

    /// Three slots with the current one among them, as near the middle as the ends allow, and what A does to it.
    fn slots_pane(&self, load: bool) -> Pane {
        let facts = &self.facts;
        let current = facts.slot;
        let first = (current as i64 - 2).clamp(0, SLOTS as i64 - 3) as u32 + 1;
        let tiles = (first..first + 3)
            .map(|slot| {
                let fact = facts.slot_fact(slot);
                let saved = fact.is_some_and(|f| f.exists);
                let when = if saved {
                    self.eclipse
                        .then(|| facts.slot_when.get(&slot).filter(|w| !w.is_empty()).cloned())
                        .flatten()
                        .or_else(|| fact.map(|f| f.when.clone()))
                        .unwrap_or_default()
                } else {
                    EMPTY.to_string()
                };
                Tile {
                    picture: fact.filter(|_| saved).map(|f| f.picture.clone()).unwrap_or_default(),
                    name: format!("Slot {slot}"),
                    when,
                    ringed: slot == current,
                }
            })
            .collect();
        let last = first + 2;
        let occupied = (1..=SLOTS).filter(|slot| facts.slot_fact(*slot).is_some_and(|f| f.exists)).count();
        let saved = facts.saved();
        let sentence = if self.eclipse {
            match (load, saved) {
                (true, true) => format!("Press A to load Slot {current} immediately."),
                (true, false) => format!("Slot {current} is empty."),
                (false, true) => format!("Press A to save to Slot {current}, replacing it."),
                (false, false) => format!("Press A to save to Slot {current} immediately."),
            }
        } else {
            match (load, saved) {
                (true, true) => format!("A loads Slot {current}."),
                (true, false) => format!("Slot {current} is empty."),
                (false, true) => format!("A saves to Slot {current}, replacing it."),
                (false, false) => format!("A saves to Slot {current}."),
            }
        };
        let (slot_header, slot_hint, selected_label, slot_occupied) = if self.eclipse {
            (
                format!("{} · SLOTS {first}\u{2013}{last} OF {SLOTS}", if load { "LOAD STATE PREVIEW" } else { "SAVE STATE PREVIEW" }),
                format!("{} steps slot", crate::words::KEY_PAIR),
                "SELECTED".to_owned(),
                format!("{occupied} of {SLOTS} slots occupied"),
            )
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };
        Pane { kind: PaneKind::Slots, tiles, sentence, slot_header, slot_hint, selected_label, slot_occupied, ..Pane::none() }
    }

    /// The game's title: its file name without the extension, as the library titles it; a console started with nothing
    /// in it by its session's name (Mistress's `RunningGameTitle`).
    fn own_title(&self) -> String {
        if self.facts.path.is_empty() && !self.facts.cards.console.is_empty() {
            return crate::session::console_session_name(&self.facts.cards.console);
        }
        crate::library::title_of(&self.facts.path)
    }

    /// The console's other games on Change Disc's page, the running game left out.
    pub fn others(&self) -> Vec<&GameRow> {
        self.shelf.iter().filter(|g| g.path != self.facts.path).collect()
    }

    fn own_discs(&self) -> u32 {
        if self.facts.path.is_empty() { 0 } else { self.facts.discs.count.max(1) }
    }

    /// Change Disc's rows (Mistress's `ChangeDiscRows`): the game's own discs, the one in marked, then the console's other
    /// games, then the tray while a disc is in.
    fn disc_rows(&self) -> Vec<Row> {
        let discs = self.facts.discs;
        let title = self.own_title();
        let mut rows: Vec<Row> = (0..self.own_discs())
            .map(|i| {
                let name = if discs.count > 1 { format!("{title} (Disc {})", i + 1) } else { title.clone() };
                let inserted = discs.index == Some(i) && !discs.lid_open;
                row(OWN_DISC, &name, if inserted { "Inserted".to_string() } else if discs.unread { UNREAD_DISC.to_string() } else { String::new() })
            })
            .collect();
        let own = rows.len();
        rows.extend(self.others().into_iter().map(|g| row(OTHER_DISC, &g.title, String::new())));
        let has_tray = discs.index.is_some() || discs.unread;
        if has_tray {
            rows.push(row(TRAY, "Eject disc", String::new()));
        }
        if self.eclipse {
            if own > 0 && rows.len() > own {
                rows[own - 1].section_end = true;
            }
            if has_tray && rows.len() >= 2 {
                let before_tray = rows.len() - 2;
                rows[before_tray].section_end = true;
            }
        }
        rows
    }

    /// A row of Change Disc chosen: the own disc of that place unless it is in, another game, or the tray.
    fn put_in(&self, index: usize) -> Outcome {
        let own = self.own_discs() as usize;
        let others = self.others().len();
        let discs = self.facts.discs;
        match index {
            i if i < own && (discs.index != Some(i as u32) || discs.lid_open) => Outcome::ChangeDisc(i as u32),
            i if i < own => Outcome::Resume,
            i if i < own + others => Outcome::InsertDisc(i - own),
            _ => Outcome::Eject,
        }
    }

    /// Change Disc's pane: the focused disc's cover, its name and what A does; the tray's sentence.
    fn disc_pane(&self) -> Pane {
        let own = self.own_discs() as usize;
        let others = self.others();
        let discs = self.facts.discs;
        let i = self.current;
        let cover = |path: &str| self.shelf.iter().find(|g| g.path == path).map(|g| g.cover.clone()).unwrap_or_default();
        let (big, name, sentence) = if i < own {
            let title = self.own_title();
            let said = if discs.count > 1 { format!("{title}, Disc {} of {}", i + 1, discs.count) } else { title };
            let inserted = discs.index == Some(i as u32) && !discs.lid_open;
            (cover(&self.facts.path), said, if inserted { "In the console now. B goes back." } else { DISC_SENTENCE })
        } else if let Some(game) = others.get(i - own) {
            (game.cover.clone(), game.title.clone(), DISC_SENTENCE)
        } else {
            let sentence = EJECT_SENTENCE.to_string();
            return Pane { kind: PaneKind::Sentence, sentence, ..Pane::none() };
        };
        Pane { kind: PaneKind::Cover, big, title: name, sentence: sentence.to_string(), ..Pane::none() }
    }

    /// Steps the inline Quick State Strip bank between Slots 1-3, 4-6, and 7-8.
    pub fn quick_strip_step(&mut self, delta: i32) {
        let bases = [1u32, 4, 7];
        let at = bases.iter().position(|&b| b == self.quick_strip_base).unwrap_or(0) as i32;
        let next = (at + delta).rem_euclid(bases.len() as i32) as usize;
        self.quick_strip_base = bases[next];
    }

    /// Quick State Strip JSON for the left-docked Eclipse Pause Drawer.
    pub fn quick_strip_json(&self) -> Value {
        let base = if matches!(self.quick_strip_base, 1 | 4 | 7) { self.quick_strip_base } else { 1 };
        let last = (base + 2).min(SLOTS);
        let slots: Vec<Value> = (base..=last)
            .map(|slot| {
                let fact = self.facts.slot_fact(slot);
                let exists = fact.is_some_and(|f| f.exists);
                let when = if exists {
                    self.facts
                        .slot_when
                        .get(&slot)
                        .filter(|w| !w.is_empty())
                        .cloned()
                        .or_else(|| fact.map(|f| f.when.clone()))
                        .unwrap_or_default()
                } else {
                    EMPTY.to_string()
                };
                let picture = fact.filter(|_| exists).map(|f| f.picture.clone()).unwrap_or_default();
                json!({
                    "slot": slot,
                    "label": format!("Slot {slot}"),
                    "caption": format!("Slot {slot} · {when}"),
                    "exists": exists,
                    "when": when,
                    "picture": picture,
                    "selected": slot == self.facts.slot,
                })
            })
            .collect();
        json!({
            "visible": self.eclipse && self.page == Page::First,
            "header": format!("Quick State Strip (Slots {base}\u{2013}{last})"),
            "rangeLabel": format!("Slots {base}\u{2013}{last}"),
            "saveLabel": "Save",
            "loadLabel": "Load",
            "emptyLabel": EMPTY,
            "base": base,
            "slots": slots,
        })
    }

    /// Opens the 8-slot Load State grid directly (used by Resume's Pick State Slot).
    pub fn open_load_slots(&mut self) {
        let at = self.facts.slot.saturating_sub(1).min(SLOTS - 1) as usize;
        self.turn(Page::LoadSlots, at);
    }

    /// Picks the first empty slot (1..=8), falling back to the active slot.
    pub fn first_free_slot(&self) -> u32 {
        (1..=SLOTS).find(|slot| !self.facts.slot_fact(*slot).is_some_and(|f| f.exists)).unwrap_or(self.facts.slot.clamp(1, SLOTS))
    }

    /// Localized static labels and inline subpage metadata for the Eclipse Pause Drawer chrome.
    pub fn drawer_labels_for(&self, console: &str) -> Value {
        let page_kind = match self.page {
            Page::First => "first",
            Page::SaveSlots => "saveSlots",
            Page::LoadSlots => "loadSlots",
            Page::Options => "options",
            Page::Cheats => "cheats",
            Page::Controllers => "controllers",
            Page::Settings(CardPage::Display) => "display",
            Page::Settings(CardPage::Sound) => "sound",
            Page::Disc => "disc",
            Page::Cards => "cards",
            Page::Drawer(_) => "drawer",
            Page::Leave => "leave",
            Page::Ask(_) => "ask",
            Page::Reel => "reel",
        };
        let back_label = match self.page {
            Page::First => "",
            Page::Cheats | Page::Controllers | Page::Settings(_) | Page::Cards => "← Options",
            Page::Drawer(_) => "← Cards",
            Page::Ask(_) => "← Leave",
            _ => "← Back",
        };
        let is_save = self.page == Page::SaveSlots;
        let slots_grid: Vec<Value> = if matches!(self.page, Page::SaveSlots | Page::LoadSlots) {
            (1..=SLOTS)
                .map(|slot| {
                    let fact = self.facts.slot_fact(slot);
                    let exists = fact.is_some_and(|f| f.exists);
                    let when = if exists {
                        self.facts
                            .slot_when
                            .get(&slot)
                            .filter(|w| !w.is_empty())
                            .cloned()
                            .or_else(|| fact.map(|f| f.when.clone()))
                            .unwrap_or_default()
                    } else if is_save {
                        "Click to Save".to_string()
                    } else {
                        EMPTY.to_string()
                    };
                    let picture = fact.filter(|_| exists).map(|f| f.picture.clone()).unwrap_or_default();
                    json!({
                        "slot": slot,
                        "label": format!("Slot {slot}"),
                        "emptyText": format!("Empty Slot {slot}"),
                        "exists": exists,
                        "when": when,
                        "picture": picture,
                        "selected": slot == self.facts.slot,
                        "disabled": !is_save && !exists,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let sys = if !console.is_empty() { console } else { &self.facts.cards.console };
        let sys_tag = if sys.is_empty() { self.facts.system.to_uppercase() } else { sys.to_string() };
        let shader_tag = self
            .display_mode()
            .map(str::to_owned)
            .or_else(|| (!self.facts.active_shader.is_empty()).then(|| self.facts.active_shader.clone()))
            .unwrap_or_else(|| "Serenity CRT".to_string());
        let is_pause_root = self.eclipse && self.page == Page::First;
        let is_cheats_page = self.eclipse && self.page == Page::Cheats;
        let cheats_pending = if is_cheats_page { self.cheats_pending_count() } else { 0 };
        let is_display_page = self.eclipse && self.page == Page::Settings(CardPage::Display) && self.settings.title.is_empty();
        let open_shaders_label = if sys_tag.is_empty() {
            "Open Shaders \u{203a}".to_string()
        } else {
            format!("Open Shaders ({sys_tag}) \u{203a}")
        };
        let row_meta: Vec<Value> = self
            .rows()
            .iter()
            .map(|r| {
                let is_toggle = r.steps && (r.value == "On" || r.value == "Off");
                let toggle_on = r.value == "On";
                let percent = if r.steps {
                    r.value
                        .strip_suffix('%')
                        .and_then(|s| s.parse::<f64>().ok())
                        .filter(|v| (0.0..=100.0).contains(v))
                        .map_or(-1.0, |v| (v / 100.0).clamp(0.0, 1.0))
                } else {
                    -1.0
                };
                let description: std::borrow::Cow<'static, str> = if is_pause_root {
                    match r.key {
                        REWIND => match self.facts.rewind_why.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
                            Some(why) => std::borrow::Cow::Owned(capitalize_first(why)),
                            None => std::borrow::Cow::Borrowed("Preview captured states & scrub timeline"),
                        },
                        CHEAT_SEARCH => std::borrow::Cow::Borrowed("Find HP, gold, or timers in live console RAM"),
                        SPEED => std::borrow::Cow::Borrowed("Step 25% / 100% / 300% fast forward"),
                        SCREENSHOT => std::borrow::Cow::Borrowed("Save current frame to Game Media"),
                        CHANGE_DISC => std::borrow::Cow::Borrowed("Swap discs, insert another game, or eject"),
                        SWAP => std::borrow::Cow::Borrowed("Swap controller assignments for Player 1 and 2"),
                        CORE_OPTIONS => std::borrow::Cow::Borrowed("Configure active core settings, categories & hints"),
                        OPTIONS => std::borrow::Cow::Borrowed("Cheats, Controllers, Display Levers, Sound"),
                        LEAVE => std::borrow::Cow::Borrowed("Back to Library, Restart, or Quit EmuSen"),
                        _ => std::borrow::Cow::Borrowed(""),
                    }
                } else if is_cheats_page && r.key == APPLY_CHEATS {
                    if cheats_pending > 0 {
                        std::borrow::Cow::Owned(format!(
                            "{cheats_pending} unapplied change{} \u{00B7} Press A or Y to apply",
                            if cheats_pending == 1 { "" } else { "s" }
                        ))
                    } else {
                        std::borrow::Cow::Borrowed("All cheat switches synced with running game")
                    }
                } else {
                    std::borrow::Cow::Borrowed("")
                };
                json!({
                    "isToggle": is_toggle,
                    "toggleOn": toggle_on,
                    "percent": percent,
                    "description": description,
                    "isDanger": is_pause_root && r.key == LEAVE,
                    "isPrimaryAction": (is_pause_root && r.key == RESUME) || (is_cheats_page && r.key == APPLY_CHEATS),
                    "isCompactPair": is_pause_root && matches!(r.key, SAVE | LOAD),
                })
            })
            .collect();
        let close_hint = if is_cheats_page { "[Y] Apply Cheats  \u{00B7}  [B] Back" } else { "[B] Close Pause Menu" };
        let auto_save_label = if is_cheats_page {
            if cheats_pending > 0 { "Pending Apply" } else { "Cheats Synced" }
        } else {
            "Auto-Save Enabled"
        };
        json!({
            "quickMenuTag": shader_tag,
            "quickMenuEyebrow": "QUICK MENU",
            "closeHint": close_hint,
            "autoSaveLabel": auto_save_label,
            "pendingApply": is_cheats_page && cheats_pending > 0,
            "pageKind": page_kind,
            "isPauseRoot": is_pause_root,
            "isDisplayPage": is_display_page,
            "openShadersLabel": open_shaders_label,
            "isSlotGrid": matches!(self.page, Page::SaveSlots | Page::LoadSlots),
            "isControllers": self.page == Page::Controllers,
            "showBack": self.page != Page::First,
            "backLabel": back_label,
            "slotsGrid": slots_grid,
            "rowMeta": row_meta,
            "ctrlOverlayTitle": if sys_tag.is_empty() { "LIVE CONSOLE BINDINGS OVERLAY".to_string() } else { format!("LIVE CONSOLE BINDINGS OVERLAY ({sys_tag})") },
            "ctrlSystem": self.facts.system,
            "ctrlSilhouettePath": "M 58 24 C 95 16 225 16 262 24 C 296 32 312 66 306 108 C 300 144 274 160 246 152 C 218 144 202 126 160 126 C 118 126 102 144 74 152 C 46 160 20 144 14 108 C 8 66 24 32 58 24 Z",
            "ctrlButtons": [
                { "x": 208, "y": 54, "lbl": "Y" },
                { "x": 232, "y": 76, "lbl": "B" },
                { "x": 256, "y": 54, "lbl": "A" },
                { "x": 232, "y": 32, "lbl": "X" },
                { "x": 64, "y": 14, "lbl": "L" },
                { "x": 224, "y": 14, "lbl": "R" },
                { "x": 144, "y": 76, "lbl": "ST" }
            ],
            "speedLabel": speed_value(self.facts.speed),
            "masterCheats": self.effective_master_cheats(),
        })
    }

    /// Localized static labels for the Eclipse Pause Drawer chrome.
    pub fn drawer_labels_json(&self) -> Value {
        self.drawer_labels_for("")
    }
}
