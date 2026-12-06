use super::qobject;
use super::state::list;
use crate::eclipse_list_model::json_to_variant;
use crate::settings::Outcome;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString, QVariant};

impl qobject::SettingsModel {
    /// The settings the pads act on handed to the pads' reader, once read (Mistress's `SaveApp`: deadzone, stickdpad, mirror).
    pub(super) fn settle_pads(mut self: Pin<&mut Self>) {
        // SAFETY: the address is PadReader.gamePads, whose reader outlives the screens.
        let pads = unsafe { emusen_qt_endymion::game::GamePads::at(self.game_pads) };
        if let Some(words) = crate::pads_reach::settle(&self.view, pads.as_deref()) {
            self.as_mut().said(words);
        }
    }


    /// The bindings page's drawing from the view.
    pub(super) fn draw(mut self: Pin<&mut Self>) {
        let drawn = self.view.drawn();
        let shown = drawn.is_some();
        let d = drawn.unwrap_or_default();
        let (listening, listening_pad, testing) = (self.view.listening(), self.view.listening_pad(), self.view.testing());
        let hold = self.view.tester_hold_ms();
        let card = serde_json::Value::Array(self.view.game_rows().iter().map(|g| g.to_json()).collect()).to_string();
        let card_settings = self.as_mut().rust_mut().view.card_rows().to_json().to_string();
        let pad_board = self.as_mut().rust_mut().view.pad_board();
        let bindings_keys = pad_board.as_ref().and_then(|v| v["keys"].as_bool()).unwrap_or(false);
        let bindings_from_card = pad_board.as_ref().and_then(|v| v["fromCard"].as_bool()).unwrap_or(false);
        let (pad_svg, pad_focus, pad_header_focus, pad_left_scroll_y, pad_right_scroll_y, pad_left_rows, pad_right_rows, pad_meta_json, bindings_pad) =
            split_pad_board(pad_board.as_ref());
        let mut scalar_dirty = false;
        let mut rows_dirty = false;
        let mut meta_variant = None;
        {
            let mut r = self.as_mut().rust_mut();
            r.bindings_shown = shown;
            r.bindings_keys = bindings_keys;
            r.bindings_from_card = bindings_from_card;
            r.bindings_pad = QString::from(bindings_pad.as_str());
            if r.pad_meta_json != pad_meta_json {
                r.pad_meta_json = pad_meta_json;
                meta_variant = Some(json_to_variant(&r.pad_meta_json));
            }
            if let Some(mv) = meta_variant {
                r.pad_meta = mv;
            }
            let svg_q = QString::from(pad_svg.as_str());
            if r.pad_svg != svg_q || r.pad_focus != pad_focus || r.pad_header_focus != pad_header_focus || (r.pad_left_scroll_y - pad_left_scroll_y).abs() > 1e-6 || (r.pad_right_scroll_y - pad_right_scroll_y).abs() > 1e-6 {
                r.pad_svg = svg_q;
                r.pad_focus = pad_focus;
                r.pad_header_focus = pad_header_focus;
                r.pad_left_scroll_y = pad_left_scroll_y;
                r.pad_right_scroll_y = pad_right_scroll_y;
                scalar_dirty = true;
            }
            let left_q = QString::from(pad_left_rows.as_str());
            let right_q = QString::from(pad_right_rows.as_str());
            if r.pad_left_rows != left_q || r.pad_right_rows != right_q {
                r.pad_left_rows = left_q;
                r.pad_right_rows = right_q;
                rows_dirty = true;
            }
            r.drawing = QString::from(d.drawing.as_str());
            r.drawing_controls = list(d.controls.into_iter());
            r.drawing_texts = list(d.texts.into_iter());
            r.drawing_focus = d.focus;
            r.drawing_held = list(d.held.into_iter());
            r.drawing_pushes = QVariant::from(&d.pushes.iter().copied().collect::<QList<f64>>());
            r.tester_back = r.tester_back && testing;
            r.tester_hold_ms = hold;
            r.binding_tabs = list(d.tabs.into_iter());
            r.binding_caption = QString::from(d.caption.as_str());
            r.listening = listening;
            r.listening_pad = listening_pad;
            r.testing = testing;
            r.card_controllers = QString::from(card.as_str());
            r.card_settings = QString::from(card_settings.as_str());
        }
        let problem = self.view.controllers_problem();
        if let Some(words) = problem {
            self.as_mut().said(words);
        }
        if rows_dirty {
            self.as_mut().pad_rows_changed();
        }
        if scalar_dirty {
            self.as_mut().pad_scalar_changed();
        }
        self.drawn();
    }

    pub fn card_act(mut self: Pin<&mut Self>, index: i32, by: i32) {
        let outcome = self.as_mut().rust_mut().view.game_act(index.max(0) as usize, by);
        let opened = matches!(&outcome, Outcome::Door(d) if d == crate::settings_controllers::CARD_BINDINGS);
        if opened {
            self.as_mut().shown(true);
        }
        self.outcome(outcome);
    }

    pub fn card_open(mut self: Pin<&mut Self>, page: &QString, console: &QString) {
        let Some(page) = crate::settings_card::CardPage::of(&page.to_string()) else { return };
        self.as_mut().rust_mut().view.card_open(page, &console.to_string());
        self.draw();
    }

    pub fn card_settings_act(mut self: Pin<&mut Self>, index: i32, by: i32) -> bool {
        let outcome = self.as_mut().rust_mut().view.card_settings_act(index.max(0) as usize, by);
        let parts = match &outcome {
            Outcome::All(all) => all.clone(),
            one => vec![one.clone()],
        };
        // A lever is set on the picture's chain by itself (`lever`); any other display setting stored reads it again.
        let picture = parts.iter().any(|o| matches!(o, Outcome::Saved(crate::settings::Model::Graphics, _)))
            && !parts.iter().any(|o| matches!(o, Outcome::Lever { .. }));
        self.outcome(outcome);
        picture
    }

    pub fn card_back(mut self: Pin<&mut Self>) {
        if self.as_mut().rust_mut().view.card_back() {
            self.draw();
        }
    }

    pub fn typed(mut self: Pin<&mut Self>, words: &QString) {
        let Some(typed) = self.as_mut().rust_mut().typed_for.take() else { return };
        if self.shaders_shown && matches!(typed, crate::settings_controllers::Typed::SearchParameters) {
            let is_params = self.shaders_search_is_params;
            {
                let mut r = self.as_mut().rust_mut();
                r.type_asked = r.type_asked.wrapping_add(1);
                r.typing = false;
                r.typing_secret = false;
                r.shaders_search_is_params = false;
            }
            self.as_mut().asked();
            if is_params {
                self.shaders_set_param_search(words);
            } else {
                self.shaders_apply_search(words.to_string());
            }
            return;
        }
        let outcome = self.as_mut().rust_mut().view.typed(&typed, &words.to_string());
        if !matches!(outcome, Outcome::Type { .. }) {
            {
                let mut r = self.as_mut().rust_mut();
                r.type_asked = r.type_asked.wrapping_add(1);
                r.typing = false;
                r.typing_secret = false;
            }
            self.as_mut().asked();
        }
        self.outcome(outcome);
    }

    /// Encodes a connected pad's buttons (0..31) and stick deflections past 0.55 (32..=39) into one u64 mask.
    pub(super) fn pad_mask(p: &emusen_qt_endymion::seats::Connected) -> u64 {
        let mut m = u64::from(p.buttons);
        const T: f64 = 0.55;
        if p.axes[1] < -T { m |= 1u64 << 32; }
        if p.axes[1] > T { m |= 1u64 << 33; }
        if p.axes[0] < -T { m |= 1u64 << 34; }
        if p.axes[0] > T { m |= 1u64 << 35; }
        if p.axes[3] < -T { m |= 1u64 << 36; }
        if p.axes[3] > T { m |= 1u64 << 37; }
        if p.axes[2] < -T { m |= 1u64 << 38; }
        if p.axes[2] > T { m |= 1u64 << 39; }
        m
    }

    /// Snapshots currently held buttons and sticks so listening requires a fresh press or tilt.
    pub(super) fn snapshot_pressed(mut self: Pin<&mut Self>) {
        // SAFETY: the address is PadReader.gamePads, whose reader outlives the screens.
        let Some(pads) = (unsafe { emusen_qt_endymion::game::GamePads::at(self.game_pads) }) else { return };
        let now: Vec<(u64, u64)> = pads.connected().iter().map(|p| (p.key, Self::pad_mask(p))).collect();
        self.as_mut().rust_mut().pressed = now;
    }

    pub fn seats_changed(mut self: Pin<&mut Self>) {
        // SAFETY: the address is PadReader.gamePads, whose reader outlives the screens.
        let Some(pads) = (unsafe { emusen_qt_endymion::game::GamePads::at(self.game_pads) }) else { return };
        let seated = crate::settings_controllers::Seated { players: pads.players(), pads: pads.connected(), deadzone: pads.stick_deadzone() };
        let before = std::mem::take(&mut self.as_mut().rust_mut().pressed);
        let now: Vec<(u64, u64)> = seated.pads.iter().map(|p| (p.key, Self::pad_mask(p))).collect();
        self.as_mut().rust_mut().pressed = now.clone();
        let fresh = now.iter().find_map(|(key, mask)| {
            let was = before.iter().find(|(k, _)| k == key).map_or(0, |(_, m)| *m);
            let down = mask & !was;
            (down != 0).then_some(down)
        });
        let (held, pushes) = (self.view.held_from(&seated), self.view.pushes_from(&seated));
        let held = match held {
            Ok(held) => held,
            Err(words) => {
                self.as_mut().said(words);
                Vec::new()
            }
        };
        {
            let mut r = self.as_mut().rust_mut();
            r.view.seats = seated;
            r.view.held = held;
            r.view.pushes = pushes;
        }
        if let (true, Some(down)) = (self.view.listening_pad(), fresh) {
            let outcome = self.as_mut().rust_mut().view.heard_down(down);
            self.outcome(outcome);
            return;
        }
        self.shown(false);
    }

    pub fn binding_move(mut self: Pin<&mut Self>, dx: i32, dy: i32) {
        if self.as_mut().rust_mut().view.binding_move(dx, dy) {
            self.shown(false);
        }
    }

    pub fn binding_focus(mut self: Pin<&mut Self>, index: i32) {
        if self.as_mut().rust_mut().view.binding_focus(index.max(0) as usize) {
            self.shown(false);
        }
    }

    pub fn binding_accept(mut self: Pin<&mut Self>) {
        if self.as_mut().rust_mut().view.binding_accept() {
            // Snapshot held buttons and sticks so listening requires a fresh input.
            self.as_mut().snapshot_pressed();
            self.shown(false);
        }
    }

    pub fn binding_player(mut self: Pin<&mut Self>, player: i32) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_player(player.max(0) as u32);
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_step_player(mut self: Pin<&mut Self>, by: i32) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_step_player(by);
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_console(mut self: Pin<&mut Self>, console: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_console(&console.to_string());
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_nav(mut self: Pin<&mut Self>, tab: i32) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_nav(tab);
        if changed {
            self.shown(true);
        }
        changed
    }

    pub fn binding_page_step(mut self: Pin<&mut Self>, by: i32) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_page_step(by);
        if changed {
            self.shown(true);
        }
        changed
    }

    pub fn binding_settings(mut self: Pin<&mut Self>) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_settings();
        if changed {
            self.shown(true);
        }
        changed
    }

    pub fn binding_pad_button(mut self: Pin<&mut Self>, button: qobject::PadButton, repeat: bool) -> bool {
        use emusen_kit_core::input::UiButton;
        let Some(ui) = emusen_kit_qt::kinds::ui_button(button) else { return false };
        if !self.view.binding_open() {
            return false;
        }
        if self.view.listening() && !self.view.listening_pad() {
            if !repeat && ui == UiButton::Back {
                self.back();
            }
            return true;
        }
        if !repeat && matches!(ui, UiButton::PageUp | UiButton::PageDown) && self.view.binding_on_mapping() {
            let by = if ui == UiButton::PageUp { -1 } else { 1 };
            return self.shoulder(by);
        }
        if !repeat && matches!(ui, UiButton::First | UiButton::Last) {
            let by = if ui == UiButton::First { -1 } else { 1 };
            if self.view.binding_on_mapping() && !self.bindings_keys {
                return self.binding_step_player(by);
            }
            if self.view.binding_sub() == "tester" {
                return self.binding_step_tester_seat();
            }
        }
        if self.view.binding_in_side() {
            match ui {
                UiButton::Up | UiButton::Down => {
                    let dy = if ui == UiButton::Up { -1 } else { 1 };
                    if self.as_mut().rust_mut().view.binding_side_step(dy) {
                        self.shown(false);
                    }
                    return true;
                }
                UiButton::Right => {
                    if self.as_mut().rust_mut().view.binding_focus_main() {
                        self.shown(false);
                    }
                    return true;
                }
                UiButton::Left => return true,
                UiButton::Accept if !repeat => {
                    let outcome = self.as_mut().rust_mut().view.binding_side_accept();
                    return self.outcome(outcome);
                }
                UiButton::Back if !repeat => {
                    self.back();
                    return true;
                }
                _ => return true,
            }
        }
        if self.view.binding_on_mapping() {
            match ui {
                UiButton::Up | UiButton::Down => {
                    let dy = if ui == UiButton::Up { -1 } else { 1 };
                    if self.as_mut().rust_mut().view.binding_list_step(dy) {
                        self.shown(false);
                    }
                    return true;
                }
                UiButton::Left => {
                    if self.as_mut().rust_mut().view.binding_focus_side() {
                        self.shown(false);
                    }
                    return true;
                }
                UiButton::Right => return true,
                UiButton::Accept if !repeat => {
                    if self.as_mut().rust_mut().view.binding_accept() {
                        self.as_mut().snapshot_pressed();
                        self.shown(false);
                    }
                    return true;
                }
                UiButton::Back if !repeat => {
                    self.back();
                    return true;
                }
                UiButton::Search if !repeat => {
                    let outcome = self.as_mut().rust_mut().view.binding_act(crate::help::RESET);
                    return self.outcome(outcome);
                }
                UiButton::Screensaver if !repeat => {
                    let outcome = self.as_mut().rust_mut().view.binding_act(crate::help::CLEAR);
                    return self.outcome(outcome);
                }
                _ => return false,
            }
        }
        let dir = match ui {
            UiButton::Left => Some((-1, 0)),
            UiButton::Right => Some((1, 0)),
            UiButton::Up => Some((0, -1)),
            UiButton::Down => Some((0, 1)),
            _ => None,
        };
        if let Some((dx, dy)) = dir {
            let outcome = self.as_mut().rust_mut().view.binding_sub_step(dx, dy);
            return self.outcome(outcome);
        }
        if repeat {
            return false;
        }
        match ui {
            UiButton::Accept => {
                let outcome = self.as_mut().rust_mut().view.binding_sub_accept();
                self.outcome(outcome)
            }
            UiButton::Back => {
                self.back();
                true
            }
            UiButton::Search => {
                let outcome = self.as_mut().rust_mut().view.binding_sub_act(crate::help::RESET);
                self.outcome(outcome)
            }
            UiButton::Screensaver => {
                let outcome = self.as_mut().rust_mut().view.binding_sub_act(crate::help::CLEAR);
                self.outcome(outcome)
            }
            _ => false,
        }
    }

    pub fn binding_set_sub(mut self: Pin<&mut Self>, sub: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_set_sub(&sub.to_string());
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_set_mode(mut self: Pin<&mut Self>, keys: bool) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_set_mode(keys);
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_set_variant(mut self: Pin<&mut Self>, variant: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_set_variant(&variant.to_string());
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_set_profile(mut self: Pin<&mut Self>, name: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_set_profile(&name.to_string());
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_new_profile(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.binding_new_profile();
        self.outcome(outcome);
    }

    pub fn binding_make_default_profile(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.binding_make_default_profile();
        self.outcome(outcome);
    }

    pub fn binding_delete_profile(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.binding_delete_profile();
        self.outcome(outcome);
    }

    pub fn binding_start_wizard(mut self: Pin<&mut Self>) -> bool {
        let started = self.as_mut().rust_mut().view.binding_start_wizard();
        if started {
            self.as_mut().snapshot_pressed();
            self.shown(false);
        }
        started
    }

    pub fn binding_reset_all(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.binding_reset_all();
        self.outcome(outcome);
    }

    pub fn binding_toggle_all_seats(mut self: Pin<&mut Self>) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_toggle_all_seats();
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_swap_seat(mut self: Pin<&mut Self>, seat: i32) {
        let outcome = self.as_mut().rust_mut().view.binding_swap_seat(seat.max(1) as usize);
        self.outcome(outcome);
    }

    pub fn binding_forget_seat(mut self: Pin<&mut Self>, seat: i32) {
        let outcome = self.as_mut().rust_mut().view.binding_forget_seat(seat.max(1) as usize);
        self.outcome(outcome);
    }

    pub fn binding_step_keyboard_player(mut self: Pin<&mut Self>, by: i32) {
        let outcome = self.as_mut().rust_mut().view.binding_step_keyboard_player(by);
        self.outcome(outcome);
    }

    pub fn binding_listen_hotkey(mut self: Pin<&mut Self>, action: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_listen_hotkey(&action.to_string());
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_cycle_hotkey_chord(mut self: Pin<&mut Self>, action: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_cycle_hotkey_chord(&action.to_string());
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_reset_hotkeys(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.binding_reset_hotkeys();
        self.outcome(outcome);
    }

    pub fn binding_step_tester_seat(mut self: Pin<&mut Self>) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_step_tester_seat();
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn binding_test_rumble(mut self: Pin<&mut Self>, motor: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.binding_test_rumble(&motor.to_string());
        if changed {
            self.shown(false);
        }
        changed
    }

    pub fn act(mut self: Pin<&mut Self>, key: &QString) {
        let words = key.to_string();
        let outcome = if self.view.binding_open() {
            self.as_mut().rust_mut().view.binding_act(&words)
        } else if words == crate::help::CLEAR {
            let focused = self.focused.max(0) as usize;
            self.as_mut().rust_mut().view.clear_hotkey(focused)
        } else if words == crate::help::CHECK {
            let focused = self.focused.max(0) as usize;
            self.view.check_focused_theme(focused)
        } else {
            Outcome::Nothing
        };
        if outcome == Outcome::Nothing {
            self.passed(key.clone());
            return;
        }
        self.outcome(outcome);
    }

    pub fn pad_pressed(self: Pin<&mut Self>, button: qobject::PadButton) {
        if emusen_kit_qt::kinds::ui_button(button) == Some(emusen_kit_core::input::UiButton::Back) {
            self.back();
        }
    }

    pub fn heard_key(mut self: Pin<&mut Self>, key: i32, modifiers: i32) -> bool {
        if self.view.testing() {
            return self.tester_key(key, modifiers, true);
        }
        if !self.view.listening() || self.view.listening_pad() {
            return false;
        }
        let outcome = match emusen_qt_endymion::keys::heard(key, modifiers) {
            emusen_qt_endymion::keys::Heard::Nothing => return true,
            emusen_qt_endymion::keys::Heard::Escape => self.as_mut().rust_mut().view.heard_key(None),
            emusen_qt_endymion::keys::Heard::Key(word) => self.as_mut().rust_mut().view.heard_key(Some(word)),
        };
        self.outcome(outcome);
        true
    }

    pub fn released_key(self: Pin<&mut Self>, key: i32, modifiers: i32) -> bool {
        self.view.testing() && self.tester_key(key, modifiers, false)
    }

    /// A key down or up while the tester runs: Escape stops it, any other key lights what it is bound to.
    pub(super) fn tester_key(mut self: Pin<&mut Self>, key: i32, modifiers: i32, down: bool) -> bool {
        match emusen_qt_endymion::keys::heard(key, modifiers) {
            emusen_qt_endymion::keys::Heard::Nothing => {}
            emusen_qt_endymion::keys::Heard::Escape if down => {
                self.as_mut().back();
            }
            emusen_qt_endymion::keys::Heard::Escape => {}
            emusen_qt_endymion::keys::Heard::Key(word) => {
                match self.as_mut().rust_mut().view.tester_key(word, down) {
                    Ok(true) => self.shown(false),
                    Ok(false) => {}
                    Err(words) => {
                        self.as_mut().said(words);
                        self.shown(false);
                    }
                }
            }
        }
        true
    }

    pub fn tester_button(mut self: Pin<&mut Self>, button: qobject::PadButton, down: bool, swap: bool) -> bool {
        if self.view.themed_settings && self.view.eclipse {
            return true;
        }
        let back = emusen_kit_qt::kinds::ui_button(button).map(|b| b.swapped(swap)) == Some(emusen_kit_core::input::UiButton::Back);
        let held = back && down && self.view.testing();
        if back && self.tester_back != held {
            self.as_mut().rust_mut().tester_back = held;
            self.as_mut().drawn();
        }
        !down
    }

}

fn strip_pad_volatile(arr: Option<&serde_json::Value>) -> String {
    let Some(items) = arr.and_then(serde_json::Value::as_array) else {
        return "[]".to_owned();
    };
    let mut clean = Vec::with_capacity(items.len());
    for item in items {
        let mut copy = item.clone();
        if let Some(map) = copy.as_object_mut() {
            map.remove("focused");
            map.remove("held");
        }
        clean.push(copy);
    }
    serde_json::Value::Array(clean).to_string()
}

fn split_pad_board(pad_board: Option<&serde_json::Value>) -> (String, i32, i32, f64, f64, String, String, String, String) {
    let Some(v) = pad_board else {
        return (String::new(), 0, -1, 0.0, 0.0, "[]".to_owned(), "[]".to_owned(), "{}".to_owned(), String::new());
    };
    let svg = v["svg"].as_str().unwrap_or_default().to_owned();
    let focus = v["focus"].as_i64().unwrap_or(0) as i32;
    let header_focus = v["headerFocus"].as_i64().unwrap_or(-1) as i32;
    let left_y = v["leftScrollY"].as_f64().unwrap_or(0.0);
    let right_y = v["rightScrollY"].as_f64().unwrap_or(0.0);
    let left_rows = strip_pad_volatile(v.get("left"));
    let right_rows = strip_pad_volatile(v.get("right"));
    let mut meta = v.clone();
    if let Some(m) = meta.as_object_mut() {
        for volatile_key in ["svg", "focus", "headerFocus", "leftScrollY", "rightScrollY", "left", "right"] {
            m.remove(volatile_key);
        }
    }
    (svg, focus, header_focus, left_y, right_y, left_rows, right_rows, meta.to_string(), v.to_string())
}
