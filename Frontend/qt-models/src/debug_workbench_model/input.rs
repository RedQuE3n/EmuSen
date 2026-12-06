//! Gamepad, keyboard, and action dispatch for `DebugWorkbenchModel`.

use super::qobject;
use crate::debug_workbench::{probe_hw_event_near, MEMORY_PAGE_BYTES};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_kit_core::input::UiButton;

impl qobject::DebugWorkbenchModel {
    pub fn handle_action(mut self: Pin<&mut Self>, key: &QString) {
        if self.hex_pad_open {
            match key.to_string().as_str() {
                "backspace" => self.hex_pad_press(16),
                "clear" => self.hex_pad_press(17),
                "apply" => self.close_hex_pad(true),
                _ => {}
            }
            return;
        }
        match key.to_string().as_str() {
            "previous" => {
                if self.focus_zone == 2 {
                    let next = self.inspector_mode - 1;
                    self.as_mut().set_inspector_mode(next);
                } else {
                    self.as_mut().step_tab(-1);
                }
            }
            "next" => {
                if self.focus_zone == 2 {
                    let next = self.inspector_mode + 1;
                    self.as_mut().set_inspector_mode(next);
                } else {
                    self.as_mut().step_tab(1);
                }
            }
            "memory" => {
                if self.focus_zone == 0 {
                    let next = !self.auto_refresh;
                    self.as_mut().set_auto_refresh(next);
                } else if self.state.active_tab == "stack" {
                    self.as_mut().dump_stack_diagnostics();
                } else {
                    self.as_mut().jump_to_object_memory();
                }
            }
            "inspect" => {
                if self.focus_zone == 0 {
                    self.as_mut().select_tool(&QString::from("cli"));
                } else if self.focus_zone == 2 {
                    self.as_mut().freeze_object_address();
                } else if self.state.active_tab == "stack" {
                    self.as_mut().refresh();
                } else if self.state.active_tab == "memory" {
                    let cur = self.last_doc["memoryCursor"]["addrHex"].as_str().unwrap_or("0").to_owned();
                    self.as_mut().open_hex_pad(&QString::from("memSeek"), &QString::from(cur.as_str()));
                } else if self.state.active_tab == "cpu" || self.state.active_tab == "breakpoints" {
                    let cur = self.last_doc["pcHex"].as_str().unwrap_or("").to_owned();
                    self.as_mut().open_hex_pad(&QString::from("bpAdd"), &QString::from(cur.as_str()));
                } else {
                    self.as_mut().watch_object_address();
                }
            }
            "subPrev" => self.as_mut().step_sub_tab(-1),
            "subNext" => self.as_mut().step_sub_tab(1),
            "runToggle" => self.as_mut().toggle_pause_resume(),
            "stepOnce" => self.as_mut().context_single_step(),
            _ => {}
        }
    }

    pub fn handle_back(mut self: Pin<&mut Self>) {
        if self.hex_pad_open {
            self.close_hex_pad(false);
        } else if self.cli_typing {
            self.set_cli_typing(false);
        } else if self.focus_zone == 2 {
            self.set_focus_zone(1);
        } else if self.focus_zone == 1 {
            self.set_focus_zone(0);
        } else {
            self.back_requested();
        }
    }

    pub fn handle_pad_button(mut self: Pin<&mut Self>, button: qobject::PadButton, _repeat: bool) {
        let Some(btn) = emusen_kit_qt::kinds::ui_button(button) else { return };
        if self.cli_typing {
            return;
        }
        match btn {
            UiButton::Menu => self.as_mut().toggle_pause_resume(),
            UiButton::Options => self.as_mut().context_single_step(),
            UiButton::PageUp => self.as_mut().handle_action(&QString::from("previous")),
            UiButton::PageDown => self.as_mut().handle_action(&QString::from("next")),
            UiButton::First => self.as_mut().step_sub_tab(-1),
            UiButton::Last => self.as_mut().step_sub_tab(1),
            UiButton::Screensaver => {
                let key = if self.hex_pad_open { "backspace" } else { "memory" };
                self.as_mut().handle_action(&QString::from(key));
            }
            UiButton::Search => {
                let key = if self.hex_pad_open { "clear" } else { "inspect" };
                self.as_mut().handle_action(&QString::from(key));
            }
            UiButton::Up => { self.as_mut().handle_key(0x0100_0013, 0); }
            UiButton::Down => { self.as_mut().handle_key(0x0100_0015, 0); }
            UiButton::Left => { self.as_mut().handle_key(0x0100_0012, 0); }
            UiButton::Right => { self.as_mut().handle_key(0x0100_0014, 0); }
            UiButton::Accept => { self.as_mut().handle_key(0x0100_0004, 0); }
            UiButton::Back => { self.as_mut().handle_key(0x0100_0000, 0); }
            _ => {}
        }
    }

    pub fn handle_key(mut self: Pin<&mut Self>, key: i32, modifiers: i32) -> bool {
        const KEY_LEFT: i32 = 0x0100_0012;
        const KEY_UP: i32 = 0x0100_0013;
        const KEY_RIGHT: i32 = 0x0100_0014;
        const KEY_DOWN: i32 = 0x0100_0015;
        const KEY_PAGE_UP: i32 = 0x0100_0016;
        const KEY_PAGE_DOWN: i32 = 0x0100_0017;
        const KEY_RETURN: i32 = 0x0100_0004;
        const KEY_ENTER: i32 = 0x0100_0005;
        const KEY_ESCAPE: i32 = 0x0100_0000;
        const KEY_BACKSPACE: i32 = 0x0100_0003;
        const KEY_BRACKET_LEFT: i32 = 0x5B;
        const KEY_BRACKET_RIGHT: i32 = 0x5D;
        const KEY_F5: i32 = 0x0100_0034;
        const KEY_F9: i32 = 0x0100_0038;
        const KEY_F10: i32 = 0x0100_0039;
        const MOD_SHIFT: i32 = 0x0200_0000;
        const MOD_CTRL: i32 = 0x0400_0000;

        if self.hex_pad_open {
            match key {
                KEY_ESCAPE => {
                    self.as_mut().close_hex_pad(false);
                    return true;
                }
                KEY_BACKSPACE => {
                    self.as_mut().hex_pad_press(16);
                    return true;
                }
                KEY_RETURN | KEY_ENTER => {
                    let cur = self.hex_pad_cursor;
                    self.as_mut().hex_pad_press(cur);
                    return true;
                }
                KEY_LEFT | KEY_RIGHT | KEY_UP | KEY_DOWN => {
                    let col = self.hex_pad_cursor % 4;
                    let row = self.hex_pad_cursor / 4;
                    let (nc, nr) = match key {
                        KEY_LEFT => ((col + 3) % 4, row),
                        KEY_RIGHT => ((col + 1) % 4, row),
                        KEY_UP => (col, (row + 4) % 5),
                        _ => (col, (row + 1) % 5),
                    };
                    let next = nr * 4 + nc;
                    self.as_mut().rust_mut().hex_pad_cursor = next;
                    self.as_mut().hex_pad_cursor_changed();
                    return true;
                }
                0x30..=0x39 => {
                    self.as_mut().hex_pad_press(key - 0x30);
                    return true;
                }
                0x41..=0x46 => {
                    self.as_mut().hex_pad_press(10 + (key - 0x41));
                    return true;
                }
                _ => return true,
            }
        }

        // Global execution shortcuts
        match key {
            KEY_F5 => {
                self.as_mut().toggle_pause_resume();
                return true;
            }
            KEY_F10 => {
                let op = if modifiers & MOD_SHIFT != 0 { "stepOver" } else { "step" };
                self.as_mut().run_control(&QString::from(op));
                return true;
            }
            KEY_F9 => {
                if let Some(probe) = self.state.probe.clone() {
                    self.as_mut().toggle_breakpoint(&QString::from(format!("{:X}", probe.addr).as_str()));
                    return true;
                }
            }
            KEY_BRACKET_LEFT => {
                self.as_mut().step_sub_tab(-1);
                return true;
            }
            KEY_BRACKET_RIGHT => {
                self.as_mut().step_sub_tab(1);
                return true;
            }
            KEY_PAGE_UP => {
                if modifiers & MOD_CTRL != 0 && self.state.active_tab == "memory" {
                    self.as_mut().step_memory_page(-1);
                } else if modifiers & MOD_CTRL != 0 && self.state.active_tab == "cpu" {
                    self.as_mut().step_disasm(-1);
                } else {
                    self.as_mut().handle_action(&QString::from("previous"));
                }
                return true;
            }
            KEY_PAGE_DOWN => {
                if modifiers & MOD_CTRL != 0 && self.state.active_tab == "memory" {
                    self.as_mut().step_memory_page(1);
                } else if modifiers & MOD_CTRL != 0 && self.state.active_tab == "cpu" {
                    self.as_mut().step_disasm(1);
                } else {
                    self.as_mut().handle_action(&QString::from("next"));
                }
                return true;
            }
            KEY_ESCAPE | KEY_BACKSPACE => {
                match self.focus_zone {
                    2 => self.as_mut().set_focus_zone(1),
                    1 => self.as_mut().set_focus_zone(0),
                    _ => self.as_mut().back_requested(),
                }
                return true;
            }
            _ => {}
        }

        // Zone 0: Left Tool Rail
        if self.focus_zone == 0 {
            match key {
                KEY_UP => {
                    self.as_mut().step_tab(-1);
                    return true;
                }
                KEY_DOWN => {
                    self.as_mut().step_tab(1);
                    return true;
                }
                KEY_RIGHT => {
                    self.as_mut().set_focus_zone(1);
                    return true;
                }
                KEY_RETURN | KEY_ENTER => {
                    if self.state.active_tab == "cli" && !self.cli_typing {
                        self.as_mut().set_cli_typing(true);
                    } else {
                        self.as_mut().set_focus_zone(1);
                    }
                    return true;
                }
                _ => return false,
            }
        }

        // Zone 2: Right Context Inspector
        if self.focus_zone == 2 {
            match key {
                KEY_LEFT => {
                    self.as_mut().set_focus_zone(1);
                    return true;
                }
                KEY_UP => {
                    let next = (self.inspector_cursor - 1).max(0);
                    if self.inspector_cursor != next {
                        self.as_mut().rust_mut().inspector_cursor = next;
                        self.as_mut().inspector_cursor_changed();
                    }
                    return true;
                }
                KEY_DOWN => {
                    let next = (self.inspector_cursor + 1).min(4);
                    if self.inspector_cursor != next {
                        self.as_mut().rust_mut().inspector_cursor = next;
                        self.as_mut().inspector_cursor_changed();
                    }
                    return true;
                }
                KEY_RETURN | KEY_ENTER => {
                    let idx = self.inspector_cursor;
                    self.as_mut().trigger_inspector_action(idx);
                    return true;
                }
                _ => return false,
            }
        }

        // Zone 1: Center Interactive Stage
        match key {
            KEY_LEFT | KEY_RIGHT | KEY_UP | KEY_DOWN => {
                let (dx, dy) = match key {
                    KEY_LEFT => (-1i32, 0i32),
                    KEY_RIGHT => (1, 0),
                    KEY_UP => (0, -1),
                    _ => (0, 1),
                };
                match self.state.active_tab.as_str() {
                    "telemetry" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                        } else if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                        } else if dy != 0 {
                            self.as_mut().telemetry_scroll_requested(dy * 96);
                        }
                        true
                    }
                    "stack" => {
                        if dx < 0 {
                            if self.state.stack_pane == 1 {
                                let idx = self.state.stack_thread_cursor as i32;
                                self.as_mut().select_stack_thread(idx);
                            } else {
                                self.as_mut().set_focus_zone(0);
                            }
                            return true;
                        }
                        if dx > 0 {
                            if self.state.stack_pane == 0 {
                                let idx = self.state.stack_event_cursor as i32;
                                self.as_mut().select_stack_event(idx);
                            } else {
                                self.as_mut().set_focus_zone(2);
                            }
                            return true;
                        }
                        if self.state.stack_pane == 0 {
                            let len = self.last_doc["stackThreads"].as_array().map_or(0, Vec::len);
                            if len > 0 {
                                let next = (self.state.stack_thread_cursor as i32 + dy).clamp(0, len as i32 - 1);
                                self.as_mut().select_stack_thread(next);
                            }
                        } else {
                            let len = self.last_doc["stackEvents"].as_array().map_or(0, Vec::len);
                            if len > 0 {
                                let next = (self.state.stack_event_cursor as i32 + dy).clamp(0, len as i32 - 1);
                                self.as_mut().select_stack_event(next);
                            }
                        }
                        true
                    }
                    "tiles" => {
                        let (cx, cy) = self.state.tile_cursor;
                        let cols = self.state.tile_cols.max(1);
                        if dx < 0 && cx == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && cx + 1 >= cols {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let nc = (cx as i32 + dx).clamp(0, cols as i32 - 1);
                        let nr = (cy as i32 + dy).max(0);
                        self.as_mut().probe_tile(nc, nr);
                        true
                    }
                    "tilemaps" => {
                        let (cx, cy) = self.state.tilemap_cursor;
                        if dx < 0 && cx == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && cx + 1 >= self.state.tilemap_cols {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let nc = (cx as i32 + dx).clamp(0, self.state.tilemap_cols as i32 - 1);
                        let nr = (cy as i32 + dy).clamp(0, self.state.tilemap_rows as i32 - 1);
                        self.as_mut().probe_tilemap(nc, nr);
                        true
                    }
                    "sprites" => {
                        if dx < 0 && self.state.sprite_cursor % 4 == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && self.state.sprite_cursor % 4 == 3 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["sprites"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.sprite_cursor as i32 + dy * 4 + dx).clamp(0, len as i32 - 1);
                            self.as_mut().select_sprite(next);
                        }
                        true
                    }
                    "palettes" => {
                        let banks = self.last_doc["palettes"].as_array().map_or(0, Vec::len);
                        if banks > 0 {
                            let cur_b = self.state.palette_cursor.min(banks - 1);
                            let sw_len = self.last_doc["palettes"][cur_b]["swatches"].as_array().map_or(1, Vec::len);
                            if dx < 0 && self.state.palette_swatch_cursor == 0 {
                                self.as_mut().set_focus_zone(0);
                                return true;
                            }
                            if dx > 0 && self.state.palette_swatch_cursor + 1 >= sw_len {
                                self.as_mut().set_focus_zone(2);
                                return true;
                            }
                            let nb = (cur_b as i32 + dy).clamp(0, banks as i32 - 1);
                            let ns = (self.state.palette_swatch_cursor as i32 + dx).clamp(0, sw_len as i32 - 1);
                            self.as_mut().select_palette_swatch(nb, ns);
                        }
                        true
                    }
                    "gfx" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["gfxView"]["entries"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.gfx_cmd_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_gfx_command(next);
                        }
                        true
                    }
                    "memory" => {
                        let col = self.state.memory_cursor % 16;
                        if dx < 0 && col == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && col == 15 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let raw_next = self.state.memory_cursor as i32 + dx + dy * 16;
                        if raw_next < 0 {
                            if self.state.memory_addr >= 16 {
                                self.as_mut().rust_mut().state.memory_addr = self.state.memory_addr.saturating_sub(16);
                                self.as_mut().rust_mut().state.memory_cursor = col;
                                self.as_mut().refresh();
                                self.as_mut().sync_memory_probe();
                            }
                        } else if raw_next >= MEMORY_PAGE_BYTES as i32 {
                            self.as_mut().rust_mut().state.memory_addr = self.state.memory_addr.saturating_add(16);
                            self.as_mut().rust_mut().state.memory_cursor = MEMORY_PAGE_BYTES - 16 + col;
                            self.as_mut().refresh();
                            self.as_mut().sync_memory_probe();
                        } else {
                            self.as_mut().select_memory_cursor(raw_next);
                        }
                        true
                    }
                    "cpu" => {
                        let regs_len = self.last_doc["registers"].as_array().map_or(0, Vec::len);
                        if self.state.cpu_sub_pane == 1 && regs_len > 0 {
                            if dx < 0 {
                                let cur = self.state.disasm_cursor as i32;
                                self.as_mut().select_disasm_row(cur);
                                return true;
                            }
                            if dx > 0 {
                                self.as_mut().set_focus_zone(2);
                                return true;
                            }
                            if dy != 0 {
                                let next = (self.state.reg_cursor as i32 + dy).clamp(0, regs_len as i32 - 1);
                                self.as_mut().select_register(next);
                            }
                            return true;
                        }
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            if regs_len > 0 {
                                let cur = self.state.reg_cursor.min(regs_len - 1) as i32;
                                self.as_mut().select_register(cur);
                            } else {
                                self.as_mut().set_focus_zone(2);
                            }
                            return true;
                        }
                        let len = self.last_doc["disasm"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let raw_next = self.state.disasm_cursor as i32 + dy;
                            if raw_next < 0 {
                                self.as_mut().step_disasm(-1);
                            } else if raw_next >= len as i32 {
                                self.as_mut().step_disasm(1);
                            } else {
                                self.as_mut().select_disasm_row(raw_next);
                            }
                        }
                        true
                    }
                    "breakpoints" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["breakpoints"]["all"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.bp_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_breakpoint(next);
                        }
                        true
                    }
                    "audio" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["audioChannels"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.audio_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_audio_channel(next);
                        }
                        true
                    }
                    "dma" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["dmaChannels"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.dma_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_dma(next);
                        } else {
                            let vlen = self.last_doc["vectors"].as_array().map_or(0, Vec::len);
                            if vlen > 0 {
                                let next = (self.state.vector_cursor as i32 + dy).clamp(0, vlen as i32 - 1);
                                self.as_mut().select_vector(next);
                            }
                        }
                        true
                    }
                    "units" => {
                        let mlen = self.last_doc["mmio"]["registers"].as_array().map_or(0, Vec::len);
                        let flen = self.last_doc["mmio"]["registers"]
                            .as_array()
                            .and_then(|a| a.get(self.state.mmio_cursor))
                            .and_then(|r| r["fields"].as_array())
                            .map_or(0, Vec::len);
                        if dx < 0 {
                            if mlen > 0 && flen > 0 && self.state.mmio_field_cursor > 0 {
                                self.as_mut().rust_mut().state.mmio_field_cursor -= 1;
                                self.as_mut().refresh();
                            } else {
                                self.as_mut().set_focus_zone(0);
                            }
                            return true;
                        }
                        if dx > 0 {
                            if mlen > 0 && flen > 0 && self.state.mmio_field_cursor + 1 < flen {
                                self.as_mut().rust_mut().state.mmio_field_cursor += 1;
                                self.as_mut().refresh();
                            } else {
                                self.as_mut().set_focus_zone(2);
                            }
                            return true;
                        }
                        if mlen > 0 {
                            let next = (self.state.mmio_cursor as i32 + dy).clamp(0, mlen as i32 - 1);
                            self.as_mut().select_mmio_reg(next);
                        } else {
                            let len = self.last_doc["hwUnits"].as_array().map_or(0, Vec::len);
                            if len > 0 {
                                let next = (self.state.unit_cursor as i32 + dy).clamp(0, len as i32 - 1);
                                self.as_mut().select_unit_reg(next);
                            }
                        }
                        true
                    }
                    "trace" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["trace"]["rows"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.trace_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_trace_row(next);
                        }
                        true
                    }
                    "events" => {
                        let (cx, cy) = self.state.hw_events_cursor;
                        let dots = self.last_doc["hwEvents"]["dotsPerScanline"].as_i64().unwrap_or(341).max(1) as i32;
                        let lines = self.last_doc["hwEvents"]["totalScanlines"].as_i64().unwrap_or(262).max(1) as i32;
                        if dx < 0 && cx == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && cx + 8 >= dots {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let nd = (cx + dx * 8).clamp(0, dots - 1);
                        let ns = (cy + dy * 4).clamp(0, lines - 1);
                        let events = self.last_doc["hwEvents"]["events"].as_array().cloned().unwrap_or_default();
                        let mut st = self.state.clone();
                        probe_hw_event_near(&mut st, &events, nd, ns);
                        self.as_mut().rust_mut().state = st;
                        self.as_mut().refresh();
                        true
                    }
                    "cli" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                        } else if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                        } else if dy != 0 {
                            self.as_mut().recall_cli_history(dy);
                        }
                        true
                    }
                    _ => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        false
                    }
                }
            }
            KEY_RETURN | KEY_ENTER => match self.state.active_tab.as_str() {
                "stack" => {
                    if self.state.stack_pane == 0 {
                        let idx = self.state.stack_thread_cursor as i32;
                        self.as_mut().select_stack_thread(idx);
                    } else {
                        let idx = self.state.stack_event_cursor as i32;
                        self.as_mut().select_stack_event(idx);
                    }
                    true
                }
                "tiles" => {
                    let (cx, cy) = self.state.tile_cursor;
                    self.as_mut().probe_tile(cx as i32, cy as i32);
                    true
                }
                "tilemaps" => {
                    let (cx, cy) = self.state.tilemap_cursor;
                    self.as_mut().probe_tilemap(cx as i32, cy as i32);
                    true
                }
                "memory" => {
                    self.as_mut().open_hex_pad(&QString::from("memPoke"), &QString::from(""));
                    true
                }
                "cpu" => {
                    if self.state.cpu_sub_pane == 1 || self.state.probe.as_ref().is_some_and(|p| p.kind == "register") {
                        if self.last_doc["writableRegisters"].as_bool().unwrap_or(false) {
                            self.as_mut().open_register_write(-1);
                        } else {
                            let cur = self.state.reg_cursor as i32;
                            self.as_mut().select_register(cur);
                        }
                    } else if let Some(addr) = self.last_doc["disasm"].as_array().and_then(|a| a.get(self.state.disasm_cursor)).and_then(|r| r["address"].as_u64()) {
                        self.as_mut().toggle_breakpoint(&QString::from(format!("{addr:X}").as_str()));
                    }
                    true
                }
                "units" => {
                    let cur = self.state.mmio_cursor as i32;
                    let f_cur = self.state.mmio_field_cursor as i32;
                    let has_mmio = self.last_doc["mmio"]["registers"].as_array().is_some_and(|a| !a.is_empty());
                    if has_mmio {
                        self.as_mut().toggle_mmio_field(cur, f_cur);
                    }
                    true
                }
                "trace" => {
                    self.as_mut().trace_toggle_arm();
                    true
                }
                "events" => {
                    self.as_mut().hw_events_toggle_arm();
                    true
                }
                "audio" => {
                    let ch = self.last_doc["audioChannels"]
                        .as_array()
                        .and_then(|a| a.get(self.state.audio_cursor))
                        .and_then(|c| c["index"].as_i64())
                        .unwrap_or(self.state.audio_cursor as i64) as i32;
                    self.as_mut().toggle_channel_mute(ch);
                    true
                }
                "cli" if !self.cli_typing => {
                    self.as_mut().set_cli_typing(true);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }
}
