use super::qobject;
use crate::cheat_search_logic::{
    self, build_cheat_from_freeze_command, build_cheat_poke_command, build_freeze_add_command, build_write_command, parse_memfind_hits,
    parse_watch_summary, shell_quote,
};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

impl qobject::CheatSearchModel {
    pub fn select_address(mut self: Pin<&mut Self>, addr_hex: &QString, val: &QString) {
        let addr = addr_hex.to_string();
        let v = val.to_string();
        {
            let mut r = self.as_mut().rust_mut();
            r.state.selected_addr = Some(addr.clone());
            r.state.selected_val = v;
            r.state.poke_open = false;
            r.state.poke_text.clear();
            if r.state.save_title.is_empty() {
                r.state.save_title = format!("Cheat {addr}");
            }
        }
        self.as_mut().refresh_inspect_data();
        self.publish();
    }

    pub fn select_hit(self: Pin<&mut Self>, index: i32) {
        let Some(hit) = self.state.hits.get(index.max(0) as usize).cloned() else { return };
        self.select_address(&QString::from(hit.addr_hex.as_str()), &QString::from(hit.value.as_str()));
    }

    pub fn open_poke(mut self: Pin<&mut Self>, addr_hex: &QString, current_val: &QString) {
        let addr = addr_hex.to_string();
        let cur = current_val.to_string();
        let mut r = self.as_mut().rust_mut();
        r.state.selected_addr = Some(addr.clone());
        r.state.selected_val = cur.clone();
        r.state.poke_open = true;
        r.state.poke_addr = addr;
        r.state.poke_text = cur;
        self.publish();
    }

    pub fn open_poke_hit(self: Pin<&mut Self>, index: i32) {
        let Some(hit) = self.state.hits.get(index.max(0) as usize).cloned() else { return };
        self.open_poke(&QString::from(hit.addr_hex.as_str()), &QString::from(hit.value.as_str()));
    }

    pub fn cancel_poke(mut self: Pin<&mut Self>) {
        let mut r = self.as_mut().rust_mut();
        r.state.poke_open = false;
        r.state.poke_text.clear();
        self.publish();
    }

    pub fn set_poke_text(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().state.poke_text = text.to_string();
        self.publish();
    }

    pub fn apply_poke(mut self: Pin<&mut Self>) {
        let addr = self.state.poke_addr.clone();
        let val = self.state.poke_text.clone();
        let cmd = match build_write_command(&self.state, &addr, &val) {
            Ok(c) => c,
            Err(e) => {
                self.as_mut().rust_mut().state.error_text = e;
                self.publish();
                return;
            }
        };
        match self.as_mut().run_cmd(&cmd, true) {
            Ok(_) => {
                let mut r = self.as_mut().rust_mut();
                r.state.poke_open = false;
                r.state.poke_text.clear();
                r.state.selected_val = val.clone();
                r.state.notice_text = format!("Poked {addr} = {val}");
                r.state.error_text.clear();
                self.as_mut().refresh_hits_if_active();
                self.as_mut().refresh_inspect_data();
            }
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
        self.publish();
    }

    pub fn freeze_address(mut self: Pin<&mut Self>, addr_hex: &QString, val: &QString) {
        let addr = addr_hex.to_string();
        let v = val.to_string();
        let val_opt = (!v.trim().is_empty()).then_some(v.as_str());
        let cmd = build_freeze_add_command(&self.state, &addr, val_opt);
        match self.as_mut().run_cmd(&cmd, true) {
            Ok(_) => {
                self.as_mut().rust_mut().state.notice_text = format!("Froze {addr}");
                self.as_mut().rust_mut().state.error_text.clear();
                self.as_mut().refresh_freezes();
            }
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
        self.publish();
    }

    pub fn toggle_freeze(self: Pin<&mut Self>, addr_hex: &QString, current_val: &QString) {
        let addr = addr_hex.to_string();
        if let Some(existing) = self.state.freezes.iter().find(|f| f.addr_hex == addr).map(|f| f.id) {
            self.remove_freeze(existing as i64);
        } else {
            self.freeze_address(addr_hex, current_val);
        }
    }

    pub fn toggle_freeze_hit(self: Pin<&mut Self>, index: i32) {
        let Some(hit) = self.state.hits.get(index.max(0) as usize).cloned() else { return };
        self.toggle_freeze(&QString::from(hit.addr_hex.as_str()), &QString::from(hit.value.as_str()));
    }

    pub fn step_freeze_value(mut self: Pin<&mut Self>, freeze_id: i64, delta: i32) {
        let Some(f) = self.state.freezes.iter().find(|f| f.id == freeze_id.max(0) as u64).cloned() else {
            return;
        };
        let max_val: i64 = match f.width {
            1 => i64::from(u8::MAX),
            2 => i64::from(u16::MAX),
            _ => i64::from(u32::MAX),
        };
        let next = (f.value as i64 + i64::from(delta)).clamp(0, max_val) as u64;
        if next == f.value {
            return;
        }
        let qspace = shell_quote(&f.space);
        let order = if f.big_endian { "--be" } else { "--le" };
        if let Err(e) = self.as_mut().run_cmd(&format!("freeze remove 0x{:X} --json", f.id), false) {
            self.as_mut().rust_mut().state.error_text = e;
            self.publish();
            return;
        }
        let cmd = format!("freeze add {qspace} {} {next} -w {} {order} --dec --json", f.addr_hex, f.width);
        if let Err(e) = self.as_mut().run_cmd(&cmd, true) {
            let restore = format!("freeze add {qspace} {} {} -w {} {order} --dec --json", f.addr_hex, f.value, f.width);
            let _ = self.as_mut().run_cmd(&restore, false);
            self.as_mut().rust_mut().state.error_text = e;
        } else {
            self.as_mut().rust_mut().state.error_text.clear();
        }
        self.as_mut().refresh_freezes();
        self.publish();
    }

    pub fn remove_freeze(mut self: Pin<&mut Self>, freeze_id: i64) {
        let id = freeze_id.max(0) as u64;
        match self.as_mut().run_cmd(&format!("freeze remove 0x{id:X} --json"), true) {
            Ok(_) => {
                self.as_mut().rust_mut().state.error_text.clear();
                self.as_mut().refresh_freezes();
            }
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
        self.publish();
    }

    fn save_exported_cheat_cmd(mut self: Pin<&mut Self>, cmd: &str, notice: String) {
        match self.as_mut().run_cmd(cmd, true) {
            Ok(out) => {
                let id = serde_json::from_str::<serde_json::Value>(&out).ok().and_then(|v| v["id"].as_i64());
                if id.is_some() {
                    match self.as_mut().persist_exported_cheats(id) {
                        Ok(()) => {
                            let mut r = self.as_mut().rust_mut();
                            r.state.notice_text = notice;
                            r.state.error_text.clear();
                        }
                        Err(e) => self.as_mut().rust_mut().state.error_text = e,
                    }
                } else {
                    self.as_mut().rust_mut().state.error_text = out;
                }
            }
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
    }

    pub fn graduate_freeze(mut self: Pin<&mut Self>, freeze_id: i64, keep_freeze: bool) {
        let title = self.state.save_title.clone();
        let cmd = build_cheat_from_freeze_command(freeze_id.max(0) as u64, keep_freeze, &title);
        self.as_mut().save_exported_cheat_cmd(&cmd, "Promoted freeze to Yours Cheats.".to_string());
        self.as_mut().refresh_freezes();
        self.publish();
    }

    pub fn step_freeze_index(self: Pin<&mut Self>, index: i32, delta: i32) {
        let Some(id) = self.state.freezes.get(index.max(0) as usize).map(|f| f.id) else { return };
        self.step_freeze_value(id as i64, delta);
    }

    pub fn remove_freeze_index(self: Pin<&mut Self>, index: i32) {
        let Some(id) = self.state.freezes.get(index.max(0) as usize).map(|f| f.id) else { return };
        self.remove_freeze(id as i64);
    }

    pub fn graduate_freeze_index(self: Pin<&mut Self>, index: i32, keep_freeze: bool) {
        let Some(id) = self.state.freezes.get(index.max(0) as usize).map(|f| f.id) else { return };
        self.graduate_freeze(id as i64, keep_freeze);
    }

    pub fn select_rom_hit(self: Pin<&mut Self>, index: i32) {
        let Some(hit) = self.state.rom_hits.get(index.max(0) as usize).cloned() else { return };
        self.select_address(&QString::from(hit.addr_hex.as_str()), &QString::from(hit.bytes_text.as_str()));
    }

    pub fn start_watch(mut self: Pin<&mut Self>) {
        let Some(addr) = self.state.selected_addr.clone() else {
            self.as_mut().rust_mut().state.error_text = "Select an address first.".to_string();
            self.publish();
            return;
        };
        if let Some(old_id) = self.state.watch_id {
            if let Err(e) = self.as_mut().run_cmd(&format!("watch remove 0x{old_id:X}"), false) {
                self.as_mut().rust_mut().state.error_text = e;
                self.publish();
                return;
            }
        }
        let qspace = shell_quote(&self.state.space);
        let width = self.state.width;
        let cmd = format!("watch add {qspace} {addr} {width} write --json");
        match self.as_mut().run_cmd(&cmd, true) {
            Ok(out) => {
                let id = serde_json::from_str::<serde_json::Value>(&out).ok().and_then(|v| v["id"].as_u64());
                let mut r = self.as_mut().rust_mut();
                r.state.watch_id = id;
                r.state.watch_hits.clear();
                if id.is_some() {
                    r.state.notice_text = "Watchpoint armed. Resume briefly, then Refresh Watch.".to_string();
                    r.state.error_text.clear();
                } else {
                    r.state.error_text = out;
                }
            }
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
        self.publish();
    }

    pub fn refresh_watch(mut self: Pin<&mut Self>) {
        let Some(id) = self.state.watch_id else { return };
        match self.as_mut().run_cmd(&format!("watch summary 0x{id:X} --json"), false) {
            Ok(out) => match parse_watch_summary(&out) {
                Ok(hits) => {
                    let mut r = self.as_mut().rust_mut();
                    r.state.watch_hits = hits;
                    r.state.error_text.clear();
                }
                Err(e) => self.as_mut().rust_mut().state.error_text = e,
            },
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
        self.as_mut().refresh_inspect_data();
        self.publish();
    }

    pub fn clear_watch(mut self: Pin<&mut Self>) {
        if let Some(id) = self.state.watch_id {
            if let Err(e) = self.as_mut().run_cmd(&format!("watch remove 0x{id:X}"), true) {
                self.as_mut().rust_mut().state.error_text = e;
                self.publish();
                return;
            }
        }
        let mut r = self.as_mut().rust_mut();
        r.state.watch_id = None;
        r.state.watch_hits.clear();
        r.state.error_text.clear();
        self.publish();
    }

    pub fn run_rom_scan(mut self: Pin<&mut Self>) {
        let Some(rom) = self.state.spaces.iter().find(|s| !s.writable && !s.side_effects).map(|s| s.name.clone()) else {
            self.as_mut().rust_mut().state.error_text = "No read-only ROM space exposed for this core.".to_string();
            self.publish();
            return;
        };
        let cleaned: String = self.state.aob_text.split_whitespace().collect();
        if cleaned.len() < 2 {
            self.as_mut().rust_mut().state.error_text = "Enter hex bytes to search in ROM.".to_string();
            self.publish();
            return;
        }
        let qrom = shell_quote(&rom);
        let cmd = format!("memfind {qrom} {cleaned} 50 --json");
        match self.as_mut().run_cmd(&cmd, true) {
            Ok(out) => match parse_memfind_hits(&out) {
                Ok((_count, hits)) => {
                    let mut r = self.as_mut().rust_mut();
                    r.state.rom_hits = hits
                        .into_iter()
                        .map(|h| cheat_search_logic::RomHitRow { addr_hex: h.addr_hex, bytes_text: h.aob_bytes })
                        .collect();
                    r.state.error_text.clear();
                }
                Err(e) => self.as_mut().rust_mut().state.error_text = e,
            },
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
        self.publish();
    }

    pub fn set_right_tab(mut self: Pin<&mut Self>, tab: &QString) {
        let t = tab.to_string();
        if matches!(t.as_str(), "save" | "inspect" | "cli") {
            self.as_mut().rust_mut().state.right_tab = t.clone();
            if t == "inspect" {
                self.as_mut().refresh_inspect_data();
            }
            self.publish();
        }
    }

    pub fn set_right_tab_index(self: Pin<&mut Self>, index: i32) {
        let t = match index {
            1 => "inspect",
            2 => "cli",
            _ => "save",
        };
        self.set_right_tab(&QString::from(t));
    }

    pub fn set_save_title(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().state.save_title = text.to_string();
        self.publish();
    }

    pub fn set_save_notes(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().state.save_notes = text.to_string();
        self.publish();
    }

    pub fn toggle_save_enable(mut self: Pin<&mut Self>) {
        let next = !self.state.save_enable;
        self.as_mut().rust_mut().state.save_enable = next;
        self.publish();
    }

    pub fn save_to_yours(mut self: Pin<&mut Self>) {
        let Some(addr) = self.state.selected_addr.clone() else {
            self.as_mut().rust_mut().state.error_text = "Select a candidate address first.".to_string();
            self.publish();
            return;
        };
        let val = if !self.state.poke_text.trim().is_empty() {
            self.state.poke_text.clone()
        } else {
            self.state.selected_val.clone()
        };
        let title = self.state.save_title.clone();
        let cmd = match build_cheat_poke_command(&self.state, &addr, &val, &title) {
            Ok(c) => c,
            Err(e) => {
                self.as_mut().rust_mut().state.error_text = e;
                self.publish();
                return;
            }
        };
        self.as_mut().save_exported_cheat_cmd(&cmd, format!("Saved cheat for {addr}."));
        self.publish();
    }

    pub fn set_cli_input(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().state.cli_input = text.to_string();
        self.publish();
    }

    pub fn run_cli(mut self: Pin<&mut Self>, cmd: &QString) {
        let raw = cmd.to_string();
        let line = if raw.trim().is_empty() { self.state.cli_input.clone() } else { raw };
        let trimmed = line.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let res = self.as_mut().run_cmd(&trimmed, true);
        let mut r = self.as_mut().rust_mut();
        r.state.cli_input.clear();
        if let Err(e) = res {
            r.state.error_text = e;
        } else {
            r.state.error_text.clear();
        }
        self.as_mut().refresh_freezes();
        self.as_mut().refresh_hits_if_active();
        self.publish();
    }
}
