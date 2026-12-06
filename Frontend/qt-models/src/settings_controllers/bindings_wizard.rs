//! Profile management, sequential binding wizard, hotkey capture, and bindings file helpers.

use super::{default_hotkey_chords, fill, unworded, PaneZone, Typed, GUIDE_CHORD_CHOICES};
use crate::bindings::{Bindings, File};
use crate::settings::{Outcome, Page, SettingsView};
use emusen_qt_endymion::seats::Ask;
use serde_json::{json, Value};

impl SettingsView {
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

    /// The key heard while the keyboard's page or a hotkey listens, in the binding files' word for it; none for Escape, which cancels.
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
