//! Graphics/audio/object probes, DianaSh CLI, and hex pad operations for `DebugWorkbenchModel`.

use super::{qobject, HEX_PAD_KEYS};
use crate::debug_workbench::{
    parse_addr, probe_audio_at, probe_bp_at, probe_dma_at, probe_gfx_command, probe_palette, probe_palette_swatch,
    probe_sprite, probe_tile_at, probe_tilemap_at, probe_unit_reg, probe_vector_at, probe_watch_at, watch_probe,
    CliEntry, LiveDebugSource,
};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_crystal_client::service_flags::READ_ONLY;

impl qobject::DebugWorkbenchModel {
    pub fn set_cli_typing(mut self: Pin<&mut Self>, typing: bool) {
        if self.cli_typing != typing {
            if typing && self.keyboard_purpose.is_empty() {
                self.as_mut().rust_mut().keyboard_purpose = QString::from("cli");
                self.as_mut().keyboard_purpose_changed();
            }
            self.as_mut().rust_mut().cli_typing = typing;
            self.as_mut().cli_typing_changed();
            self.as_mut().update_help();
        }
    }

    pub fn set_cli_draft(mut self: Pin<&mut Self>, draft: QString) {
        if self.cli_draft != draft {
            self.as_mut().rust_mut().cli_draft = draft;
            self.as_mut().cli_draft_changed();
        }
    }

    pub fn open_keyboard(mut self: Pin<&mut Self>, purpose: &QString, initial_text: &QString) {
        let p = purpose.to_string();
        let prompt = match p.as_str() {
            "traceFilter" => "Condition expression (e.g. A == 0xFF)",
            "memSearch" => "Search pattern (e.g. A9 ?? 8D or HERO)",
            _ => "Enter DianaSh command (spaces, regs, mem WRAM 0 32, sysinfo)...",
        };
        {
            let mut r = self.as_mut().rust_mut();
            r.keyboard_purpose = QString::from(p.as_str());
            r.keyboard_prompt = QString::from(prompt);
            r.cli_draft = initial_text.clone();
        }
        self.as_mut().keyboard_purpose_changed();
        self.as_mut().keyboard_prompt_changed();
        self.as_mut().cli_draft_changed();
        self.as_mut().set_cli_typing(true);
    }

    pub fn finish_cli_typing(mut self: Pin<&mut Self>, kept: bool, text: &QString) {
        let purpose = self.keyboard_purpose.to_string();
        self.as_mut().rust_mut().keyboard_purpose = QString::from("cli");
        self.as_mut().rust_mut().keyboard_prompt = QString::from("Enter DianaSh command (spaces, regs, mem WRAM 0 32, sysinfo)...");
        self.as_mut().keyboard_purpose_changed();
        self.as_mut().keyboard_prompt_changed();
        self.as_mut().set_cli_typing(false);
        if !kept {
            return;
        }
        match purpose.as_str() {
            "traceFilter" => self.trace_set_condition(text),
            "memSearch" => self.run_mem_search(text),
            _ => {
                if !text.is_empty() {
                    self.run_cli(text);
                }
            }
        }
    }

    pub fn set_tile_bpp(mut self: Pin<&mut Self>, bpp: i32) {
        if matches!(bpp, 1 | 2 | 4 | 8) {
            self.as_mut().rust_mut().state.tile_bpp = bpp as u32;
            self.refresh();
        }
    }

    pub fn set_tile_palette(mut self: Pin<&mut Self>, bank: i32) {
        if bank >= 0 {
            self.as_mut().rust_mut().state.tile_palette = bank as usize;
            self.refresh();
        }
    }

    pub fn set_tile_zoom(mut self: Pin<&mut Self>, zoom: i32) {
        if matches!(zoom, 1 | 2 | 4 | 8) {
            self.as_mut().rust_mut().state.tile_zoom = zoom as u32;
            self.refresh();
        }
    }

    pub fn probe_tile(mut self: Pin<&mut Self>, col: i32, row: i32) {
        let (c, r) = (col.max(0) as u32, row.max(0) as u32);
        let pair = self.active_runtime_session().0;
        let mut st = self.state.clone();
        match pair {
            Some((rt, sid)) => {
                if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    probe_tile_at(Some(&src), &mut st, c, r);
                } else {
                    probe_tile_at(None, &mut st, c, r);
                }
            }
            None => probe_tile_at(None, &mut st, c, r),
        }
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn probe_tilemap(mut self: Pin<&mut Self>, col: i32, row: i32) {
        let (c, r) = (col.max(0) as u32, row.max(0) as u32);
        let stride = self.last_doc["tilemap"]["stride"].as_u64().unwrap_or(2) as u32;
        let pair = self.active_runtime_session().0;
        let mut st = self.state.clone();
        match pair {
            Some((rt, sid)) => {
                if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    probe_tilemap_at(Some(&src), &mut st, c, r, stride);
                } else {
                    probe_tilemap_at(None, &mut st, c, r, stride);
                }
            }
            None => probe_tilemap_at(None, &mut st, c, r, stride),
        }
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_tilemap_layer(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        self.as_mut().rust_mut().state.tilemap_layer = index as usize;
        self.refresh();
    }

    pub fn select_gfx_view(mut self: Pin<&mut Self>, id: &QString) {
        let next = id.to_string();
        if !next.is_empty() {
            {
                let mut r = self.as_mut().rust_mut();
                r.state.selected_gfx_view = next;
                r.state.gfx_cmd_cursor = 0;
            }
            self.refresh();
        }
    }

    pub fn select_gfx_command(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let entries = self.last_doc["gfxView"]["entries"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_gfx_command(&mut st, &entries, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_sprite(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let sprites = self.last_doc["sprites"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_sprite(&mut st, &sprites, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_palette(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let palettes = self.last_doc["palettes"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_palette(&mut st, &palettes, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_palette_swatch(mut self: Pin<&mut Self>, bank: i32, color_idx: i32) {
        if bank < 0 || color_idx < 0 {
            return;
        }
        let palettes = self.last_doc["palettes"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_palette_swatch(&mut st, &palettes, bank as usize, color_idx as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_audio_channel(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let channels = self.last_doc["audioChannels"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_audio_at(&mut st, &channels, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_dma(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let dmas = self.last_doc["dmaChannels"].as_array().cloned().unwrap_or_default();
        let sp = self.state.selected_space.clone();
        let mut st = self.state.clone();
        probe_dma_at(&mut st, &dmas, index as usize, &sp);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_vector(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let vecs = self.last_doc["vectors"].as_array().cloned().unwrap_or_default();
        let cs = self.active_code_space();
        let mut st = self.state.clone();
        probe_vector_at(&mut st, &vecs, index as usize, &cs);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_unit_reg(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let units = self.last_doc["hwUnits"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_unit_reg(&mut st, &units, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_breakpoint(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let bps = self.last_doc["breakpoints"]["all"].as_array().cloned().unwrap_or_default();
        let cs = self.active_code_space();
        let mut st = self.state.clone();
        probe_bp_at(&mut st, &bps, index as usize, &cs);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_watch(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let watches = self.last_doc["watches"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_watch_at(&mut st, &watches, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn jump_to_object_memory(mut self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        if probe.space.is_empty() {
            self.as_mut().set_problem_text("No addressable memory space exposed for this object.");
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.state.selected_space = probe.space;
            r.state.memory_addr = probe.addr & !0xF;
            r.state.memory_cursor = (probe.addr & 0xF) as usize;
            r.state.active_tab = "memory".to_owned();
            r.state.tool_subtabs.insert("memory".to_owned(), "memory".to_owned());
        }
        self.as_mut().set_problem_text("");
        self.as_mut().refresh();
        self.as_mut().sync_memory_probe();
    }

    pub fn jump_to_object_alt_memory(mut self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        if probe.alt_space.is_empty() {
            self.as_mut().set_problem_text("No alternate memory space exposed for this object.");
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.state.selected_space = probe.alt_space;
            r.state.memory_addr = probe.alt_addr & !0xF;
            r.state.memory_cursor = (probe.alt_addr & 0xF) as usize;
            r.state.active_tab = "memory".to_owned();
            r.state.tool_subtabs.insert("memory".to_owned(), "memory".to_owned());
        }
        self.as_mut().set_problem_text("");
        self.as_mut().refresh();
        self.as_mut().sync_memory_probe();
    }

    pub fn watch_object_address(self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            watch_probe(&src, &probe, cpu).map(drop)
        });
    }

    pub fn toggle_channel_mute(self: Pin<&mut Self>, channel: i32) {
        if channel < 0 {
            return;
        }
        let channels = self.last_doc["audioChannels"].as_array().cloned().unwrap_or_default();
        let cur_muted = channels
            .iter()
            .find(|c| c["index"].as_i64() == Some(i64::from(channel)))
            .and_then(|c| c["muted"].as_bool())
            .unwrap_or(false);
        self.apply_service_op(|svc, sid| svc.set_channel_muted(sid, channel as u32, !cur_muted).map_err(|e| e.to_string()));
    }

    pub fn run_cli(mut self: Pin<&mut Self>, line: &QString) {
        let cmd = line.to_string();
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return;
        }
        // Clear CLI draft immediately on submit and reset history recall cursor.
        self.as_mut().rust_mut().cli_history_idx = None;
        self.as_mut().set_cli_draft(QString::default());
        if !self.as_mut().ensure_shell() {
            let msg = if self.problem.is_empty() { "DianaSh shell unavailable.".to_owned() } else { self.problem.to_string() };
            self.as_mut().rust_mut().state.cli_history.push(CliEntry { command: trimmed.to_owned(), output: msg, ok: false });
            self.refresh();
            return;
        }
        let svc = match self.active_runtime_session().0 {
            Some((rt, sid)) => match rt.session_service(sid, 0) {
                Ok(s) => Some(s),
                Err(err) => {
                    self.as_mut().set_problem_text(&err.to_string());
                    None
                }
            },
            None => None,
        };
        let (ok, output) = {
            let Some(shell) = self.shell.as_ref() else { return };
            let attached = if let Some(ref s) = svc {
                match unsafe { shell.attach_session(0, s.raw_session_services().cast()) } {
                    Ok(()) => Ok(()),
                    Err(err) => Err(err.to_string()),
                }
            } else {
                Ok(())
            };
            match attached {
                Err(err) => (false, err),
                Ok(()) => {
                    let res = shell.run(0, trimmed);
                    if svc.is_some() {
                        let _ = unsafe { shell.attach_session(0, std::ptr::null()) };
                    }
                    match res {
                        Ok((_, code, out)) => (code == 0, out.trim_end().to_owned()),
                        Err(e) => (false, e.to_string()),
                    }
                }
            }
        };
        let entry = CliEntry { command: trimmed.to_owned(), output: output.clone(), ok };
        {
            let mut r = self.as_mut().rust_mut();
            r.state.cli_history.push(entry);
            if r.state.cli_history.len() > 40 {
                r.state.cli_history.remove(0);
            }
            r.cli_output = QString::from(output.as_str());
        }
        self.as_mut().cli_output_changed();
        self.refresh();
    }

    pub fn recall_cli_history(mut self: Pin<&mut Self>, delta: i32) {
        let len = self.state.cli_history.len();
        if len == 0 {
            return;
        }
        let next_idx = match self.cli_history_idx {
            None => {
                if delta < 0 { Some(len - 1) } else { None }
            }
            Some(cur) => {
                if delta < 0 {
                    Some(cur.saturating_sub(1))
                } else if cur + 1 < len {
                    Some(cur + 1)
                } else {
                    None
                }
            }
        };
        self.as_mut().rust_mut().cli_history_idx = next_idx;
        let text = next_idx.and_then(|i| self.state.cli_history.get(i)).map_or_else(String::new, |e| e.command.clone());
        self.set_cli_draft(QString::from(text.as_str()));
    }

    pub fn open_hex_pad(mut self: Pin<&mut Self>, purpose: &QString, initial_hex: &QString) {
        let p = purpose.to_string();
        let (title, max_len) = match p.as_str() {
            "memSeek" => ("Seek Memory Address".to_owned(), 8usize),
            "memPoke" => ("Poke Byte / Value".to_owned(), 8usize),
            "bpAdd" => ("Toggle Code Breakpoint".to_owned(), 8usize),
            "watchAdd" => ("Add Data Watch Address".to_owned(), 8usize),
            "disasmSeek" => ("Seek Disassembly PC".to_owned(), 8usize),
            "freezeVal" => ("Freeze Byte Value".to_owned(), 2usize),
            "regWrite" => {
                let rn = if self.hex_pad_reg_name.is_empty() { "Register".to_owned() } else { self.hex_pad_reg_name.clone() };
                (format!("Write Register {rn}"), 16usize)
            }
            _ => ("Enter Hex Value".to_owned(), 8usize),
        };
        let init: String = initial_hex
            .to_string()
            .trim_start_matches("0x")
            .trim_start_matches("0X")
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .take(max_len)
            .collect::<String>()
            .to_uppercase();
        {
            let mut r = self.as_mut().rust_mut();
            r.hex_pad_purpose = p;
            r.hex_pad_title = QString::from(title.as_str());
            r.hex_pad_value = QString::from(init.as_str());
            r.hex_pad_max_len = max_len;
            r.hex_pad_cursor = 0;
            r.hex_pad_open = true;
        }
        self.as_mut().hex_pad_title_changed();
        self.as_mut().hex_pad_value_changed();
        self.as_mut().hex_pad_cursor_changed();
        self.as_mut().hex_pad_open_changed();
        self.as_mut().update_help();
    }

    pub fn hex_pad_press(mut self: Pin<&mut Self>, index: i32) {
        if !self.hex_pad_open || !(0..20).contains(&index) {
            return;
        }
        if self.hex_pad_cursor != index {
            self.as_mut().rust_mut().hex_pad_cursor = index;
            self.as_mut().hex_pad_cursor_changed();
        }
        match index {
            0..=15 => {
                let mut cur = self.hex_pad_value.to_string();
                if cur.len() < self.hex_pad_max_len {
                    cur.push_str(HEX_PAD_KEYS[index as usize]);
                    self.as_mut().rust_mut().hex_pad_value = QString::from(cur.as_str());
                    self.as_mut().hex_pad_value_changed();
                }
            }
            16 => {
                let mut cur = self.hex_pad_value.to_string();
                if cur.pop().is_some() {
                    self.as_mut().rust_mut().hex_pad_value = QString::from(cur.as_str());
                    self.as_mut().hex_pad_value_changed();
                }
            }
            17 => {
                if !self.hex_pad_value.is_empty() {
                    self.as_mut().rust_mut().hex_pad_value = QString::default();
                    self.as_mut().hex_pad_value_changed();
                }
            }
            18 => self.close_hex_pad(false),
            19 => self.close_hex_pad(true),
            _ => {}
        }
    }

    pub fn close_hex_pad(mut self: Pin<&mut Self>, apply: bool) {
        if !self.hex_pad_open {
            return;
        }
        let purpose = self.hex_pad_purpose.clone();
        let val = self.hex_pad_value.clone();
        self.as_mut().rust_mut().hex_pad_open = false;
        self.as_mut().hex_pad_open_changed();
        self.as_mut().update_help();
        if !apply || val.is_empty() {
            return;
        }
        match purpose.as_str() {
            "memSeek" => self.seek_memory(&val),
            "memPoke" => {
                let addr_hex = self.last_doc["memoryCursor"]["addrHex"].as_str().unwrap_or("0").to_owned();
                let digits = val.to_string().len();
                let width = if digits > 4 { 4 } else if digits > 2 { 2 } else { 1 };
                self.write_memory(&QString::from(addr_hex.as_str()), &val, width);
            }
            "bpAdd" => self.toggle_breakpoint(&val),
            "watchAdd" => {
                let sp = QString::from(self.state.selected_space.as_str());
                self.add_watch(&sp, &val, 1);
            }
            "disasmSeek" => {
                if let Some(addr) = parse_addr(&val.to_string()) {
                    self.as_mut().rust_mut().state.disasm_addr = Some(addr);
                    self.as_mut().rust_mut().state.disasm_cursor = 0;
                    self.refresh();
                }
            }
            "freezeVal" => {
                if let Some(probe) = self.state.probe.clone() {
                    let sp = QString::from(probe.space.as_str());
                    let a = QString::from(format!("{:X}", probe.addr).as_str());
                    self.add_freeze(&sp, &a, &val);
                }
            }
            "regWrite" => {
                let reg_name = self.hex_pad_reg_name.clone();
                if !reg_name.is_empty() {
                    self.set_register(&QString::from(reg_name.as_str()), &val);
                }
            }
            _ => {}
        }
    }
}
