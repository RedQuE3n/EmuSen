//! Eclipse 2.0 Controllers 3-column workspace board and SVG callout projection.

use super::{fill, Binding, PaneZone, SideItem};
use crate::controllers;
use crate::settings::{Page, SettingsView};
use emusen_qt_endymion::hotkeys::Hotkey;
use serde_json::{json, Value};

impl SettingsView {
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
