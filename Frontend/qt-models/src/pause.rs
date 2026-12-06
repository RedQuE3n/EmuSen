//! The Pause Card's pages as plain data (EmuSen_Interface.md §2.8, §18.5, §20; EmuSen_Qt.md §7.1 step 7, §7.3): the
//! card's state (`Card`), its rows and words from the facts the running session gives, its context pane, and what a
//! choice, a step, B or a shoulder does. No Qt here; `PauseModel` puts it on Qt. The rows and words are Mistress's
//! (`GameMenuRows`, `LeaveRows`, `ReelRows`, `PauseCardPane`), so the two front ends say the same.

use crate::card;
use crate::cards;
use crate::cheats::{on_words, Switch};
use crate::library::GameRow;
use crate::reel::{self, Reel};
use crate::settings_card::{CardPage, CardRows};

mod actions;
mod facts;
mod pane;

pub use facts::{
    facts_of, fps_words, guide_chord, rewind_value, slot_value, speed_value, CardFacts, DiscFacts, Facts, SlotFact, ADVANCED, DISC_SENTENCE,
    EJECT_SENTENCE, EMPTY, FAST_FORWARD, NO_GAME_LOAD, NO_GAME_SAVE, PAUSED, SLOTS, SPEEDS, SWAPPED, UNREAD_DISC,
};
pub use pane::{Pane, PaneKind, Tile};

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
    pub(super) fn key(self) -> &'static str {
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

    pub(super) fn display_mode(&self) -> Option<&str> {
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

    pub(super) fn key_at(&self, index: usize) -> Option<&'static str> {
        self.rows().get(index).map(|r| r.key)
    }

    /// The game's title: its file name without the extension, as the library titles it; a console started with nothing
    /// in it by its session's name (Mistress's `RunningGameTitle`).
    pub(super) fn own_title(&self) -> String {
        if self.facts.path.is_empty() && !self.facts.cards.console.is_empty() {
            return crate::session::console_session_name(&self.facts.cards.console);
        }
        crate::library::title_of(&self.facts.path)
    }

    /// The console's other games on Change Disc's page, the running game left out.
    pub fn others(&self) -> Vec<&GameRow> {
        self.shelf.iter().filter(|g| g.path != self.facts.path).collect()
    }

    pub(super) fn own_discs(&self) -> u32 {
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

}
