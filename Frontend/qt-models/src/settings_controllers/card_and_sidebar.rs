//! Pause-card controller rows and Eclipse Controllers workspace sidebar/sub-tab actions.

use super::{fill, unchosen, unnamed, Binding, PaneZone, SideItem};
use crate::settings::{Outcome, Page, SettingsView};
use emusen_qt_endymion::seats::Ask;
use serde_json::{json, Value};

/// A row of the Pause Card's Game Options ▸ Controllers (EmuSen_Interface.md §20.3), with its pane's words, as the card draws it.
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
    pub(super) fn running_game(&self) -> Option<(String, String)> {
        let game = self.facts["game"].as_str().filter(|g| !g.is_empty())?.to_owned();
        Some((self.running_console()?, game))
    }

    /// The profile the running game plays with, as Endymion resolves it; its failure in words.
    pub(super) fn game_profile(&self, console: &str, game: &str) -> Result<String, String> {
        let b = &self.read.bindings;
        match &self.chooser {
            Some(c) => c.choose(&b.gamepad, &b.profiles, console, 1, None, Some(game)).map(|choice| choice.profile).map_err(|e| unchosen(&e)),
            None => Ok(b.console_default(console)),
        }
    }

    /// The card's page: each player the console's ports hold (two at least) with the pad they play on, the game's profile, the drawing, and the swap (Mistress's `GameControllerRows`).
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
    pub(super) fn eclipse_control_label(&self, drawing: &emusen_kit_core::controller::Drawing, control: &str) -> String {
        if let Some(region) = drawing.region(control) {
            if !region.name.is_empty() && region.name != control {
                return region.name.clone();
            }
        }
        self.control_words(control)
    }

    /// Visible interactive items in the Controllers left sidebar, in top-to-bottom visual order.
    pub(super) fn side_items(&self, b: &Binding) -> Vec<SideItem> {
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

    pub(super) fn app_setting(&self, reference: &str, fallback: &str) -> String {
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
}
