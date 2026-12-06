use super::Outcome;
use crate::cards;
use crate::cheats::Switch;
use crate::reel;
use emusen_crystal_client::shapes::{RewindReel, SessionInfo};
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};

/// The slots Save and Load step through.
pub const SLOTS: u32 = 8;
/// Save State's hotkey with no game open, in Mistress's words (MainWindow.axaml.cs:686).
pub const NO_GAME_SAVE: &str = "Save State: no ROM loaded";
/// Load State's hotkey with no game open, in Mistress's words (MainWindow.axaml.cs:718).
pub const NO_GAME_LOAD: &str = "Load State: no ROM loaded";

/// The speeds the Speed row steps through, in percent of the game's own; 0 is unthrottled (Mistress's `StepSpeed`).
pub const SPEEDS: [u32; 3] = [25, 100, 300];

/// An own disc's value where the runtime named the disc in the drive by an index this program cannot read.
pub const UNREAD_DISC: &str = "Not known";

/// What a slot with nothing in it, or a picture not to be had, says.
pub const EMPTY: &str = "Empty";
const NOT_KEPT: &str = "not kept for this engine";
const NOTHING_YET: &str = "nothing to go back to yet";

/// What Swap Players says once done. Mistress names each player's pad; the pads' names do not reach the session yet.
pub const SWAPPED: &str = "Players 1 and 2 swapped";

/// Said as a Frame Advance holds the game after its frame, as Mistress's status line said it.
pub const ADVANCED: &str = "Paused: advanced one frame";

/// The status line while the game is held.
pub const PAUSED: &str = "Paused";

/// Said as the Fast Forward hotkey goes down, as Mistress's `Notify` said it.
pub const FAST_FORWARD: &str = "Fast forward";

/// What A does on Change Disc, as Mistress says it (`DiscSentence`).
pub const DISC_SENTENCE: &str = "A swaps to this disc, as the console sees it.";
/// What A does on the eject row.
pub const EJECT_SENTENCE: &str = "A takes the disc out and leaves none in, as the console sees it.";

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

    pub(super) fn slot_fact(&self, slot: u32) -> Option<&SlotFact> {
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

/// Builds rewind and drive facts from the runtime's paused session info and optional reel.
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

/// The frame rate over the game, in whole frames a second.
pub fn fps_words(fps: f64) -> String {
    format!("{} FPS", fps.round())
}

/// Maps a Guide button chord to the matching running-game pause outcome (EmuSen_BigPicture.md §48.7).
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

pub(super) fn capitalize_first(text: &str) -> String {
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
