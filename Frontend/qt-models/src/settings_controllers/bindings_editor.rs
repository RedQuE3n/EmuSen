//! Bindings editor, controller tester, focus/navigation, and drawing state for Settings ▸ Controllers.

use super::{fill, unbound, Binding, Drawn, PaneZone, Seated, LEFT_TRIGGER_BIT, RIGHT_TRIGGER_BIT};
use crate::bindings::pad_words;
use crate::consoles::Console;
use crate::controllers;
use crate::settings::{Outcome, Page, Pane, Preview, SettingsView};
use crate::tools::Tone;
use emusen_qt_endymion::seats::Connected;

impl SettingsView {
    /// The bindings page opened on a console's profile, or on the pad console's own, its first control focused.
    pub(super) fn open_bindings(&mut self, on: Option<(String, String)>, keys: bool, label: String, index: usize) -> Outcome {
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
    pub(super) fn open_tester(&mut self, label: String, index: usize) -> Outcome {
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
    pub(super) fn focused_control(&self) -> Option<String> {
        let b = self.binding.as_ref()?;
        self.variant_controls(&b.console, &b.variant).get(b.focus).cloned()
    }

    /// A control's pad binding in words; L2 and R2 fall back to their trigger and sticks default to physical axes.
    pub(super) fn bound_pad(&self, b: &Binding, control: &str) -> Option<String> {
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

    pub(super) fn binding_pane(&self, b: &Binding) -> Pane {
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

    /// The word the binding files give a control the drawing names by the core's button or a stick's way (Endymion's `bindings_controls`); none where Endymion names no such control.
    pub(super) fn file_control(&self, control: &str) -> Option<String> {
        let words = self.chooser.as_ref().map_or(&[][..], |c| c.controls());
        let found = match controllers::control_number(control) {
            Some(n) => words.iter().find(|w| w.button == Some(n)),
            None => controllers::stick_way(control).and_then(|(axis, toward)| words.iter().find(|w| w.axis == Some(axis) && w.toward == toward)),
        };
        found.map(|w| w.word.clone())
    }

    pub(super) fn conflict_words(&self, console: &str) -> Option<String> {
        let controls: Vec<(String, String)> = self.controls_of(console).into_iter().filter_map(|c| Some((self.file_control(&c)?, self.control_words(&c)))).collect();
        let found = self.read.bindings.conflicts(console, &controls, &self.actions());
        if found.is_empty() {
            return None;
        }
        let list: Vec<String> = found.iter().map(|(k, owners)| fill(&self.cw("clash"), &[("key", k), ("owners", &owners.join(&self.cw("and")))])).collect();
        Some(fill(&self.cw("conflict"), &[("console", &self.console_name(console)), ("list", &list.join("; "))]))
    }

    /// What the bindings page's drawing shows: the console's controller for the player, its controls, and each one's binding on its label.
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

    /// How far the tester sees each control pushed, in the controls' order: a stick's directions by the page's player's stick, so the drawing's knob stands where the stick does; every other control 0.
    pub fn pushes_from(&self, seated: &Seated) -> Vec<f64> {
        let Some(b) = self.binding.as_ref().filter(|b| b.testing) else { return Vec::new() };
        let pad = self.tester_pad(seated, b.player);
        self.controls_of(&b.console).iter().map(|c| pad.map_or(0.0, |p| controllers::stick_push(c, &p.axes))).collect()
    }

    /// The pad seated as a player, if one is connected there.
    pub(super) fn tester_pad<'a>(&self, seated: &'a Seated, player: u32) -> Option<&'a Connected> {
        seated.pads.iter().find(|p| p.player == player as usize)
    }

    /// A key down or up on the keyboard while the tester runs, by the binding files' word for it: what is held then; Endymion's failure to give the pad's bindings in words, nothing lit.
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

    /// A direction on the bindings page (`dx`, `dy`, one of the four): the nearest declared control that way on the drawing, as Mistress's page moved; false, and the focus kept, where nothing lies that way.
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
}
