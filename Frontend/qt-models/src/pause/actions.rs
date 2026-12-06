use super::{
    Ask, Card, Facts, Outcome, Page, APPLY_CHEATS, CHANGE_DISC, CHEAT, CHEATS, CHEAT_SEARCH, CONTROLLER, CONTROLLERS, CORE_OPTIONS, DISPLAY, GO_BACK,
    HOLD, LEAVE, LIBRARY, LOAD, MANAGE_CHEATS, MASTER_CHEATS, MEMORY_CARD, MEMORY_CARDS, MOMENT, OPTIONS, OTHER_DISC, OWN_DISC, QUIT_EMUSEN, QUIT_GAME,
    RESTART, RESUME, REWIND, SAVE, SCREENSHOT, SETTING, SLOTS, SLOT_PICK, SOUND, SPEED, SPEEDS, SWAP, SYSTEM_DEBUG, TRAY,
};
use crate::card;
use crate::cards;
use crate::cheats::Switch;
use crate::help::Screen;
use crate::reel::{self, Reel};
use crate::settings_card::{CardPage, CardRows};
use emusen_kit_core::input::UiButton;

impl Card {
    /// The card opened: its first page, on Resume.
    pub fn open(&mut self) {
        self.clear_staged_cheats();
        self.turn(Page::First, 0);
    }

    pub(super) fn clear_staged_cheats(&mut self) {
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

    pub(super) fn turn(&mut self, page: Page, at: usize) {
        if self.page != page {
            self.clear_staged_cheats();
        }
        self.page = page;
        self.current = at;
        if page != Page::Reel {
            self.reel = None;
        }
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

    /// Steps the reel by 5 s on shoulders or to the ends on triggers.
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

    /// Display's or Sound's rows, once Settings has read them for the page shown: none while they are another page's.
    pub(super) fn settings_rows(&self) -> &[crate::settings_controllers::GameRow] {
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

    /// Steps the inline Quick State Strip bank between Slots 1-3, 4-6, and 7-8.
    pub fn quick_strip_step(&mut self, delta: i32) {
        let bases = [1u32, 4, 7];
        let at = bases.iter().position(|&b| b == self.quick_strip_base).unwrap_or(0) as i32;
        let next = (at + delta).rem_euclid(bases.len() as i32) as usize;
        self.quick_strip_base = bases[next];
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
}
