use super::qobject;
use crate::cheat_search_logic::{
    build_list_command, build_search_command, parse_freeze_list, parse_mem_rows, parse_memfind_hits, parse_pointer_hits, parse_search_list,
    parse_search_summary, parse_writers, shell_quote, CliLogEntry, SpaceOption,
};
use crate::cheats::List as CheatList;
use crate::eclipse_list_model::json_to_variant;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_crystal_client::consts;
use emusen_platform_client::dianash::{DianashConfig, DianashShell};

impl qobject::CheatSearchModel {
    pub(super) fn ensure_shell(mut self: Pin<&mut Self>) -> bool {
        if self.session.is_null() {
            self.as_mut().detach_session();
            return false;
        }
        let session_ptr = self.session;
        let active = unsafe { Pin::new_unchecked(&mut *session_ptr) }.active_session_service();
        let (path, title, console) = unsafe { &*session_ptr }.active_session_context();
        let Some((platform, service, serial)) = active else {
            self.as_mut().detach_session();
            return false;
        };
        let already_attached =
            self.attached_serial == Some(serial) && self.attached_game == path && self.shell.is_some();
        if already_attached {
            let mut r = self.as_mut().rust_mut();
            r.state.game_path = path;
            r.state.game_title = title;
            r.state.console_id = console;
            return true;
        }
        self.as_mut().detach_session();
        let cfg = DianashConfig { sessions: false, interactive: false, root: None, budget_ms: 5000 };
        let Ok(shell) = DianashShell::new(platform.clone(), Some(cfg)) else {
            self.as_mut().rust_mut().state.error_text = "Failed to initialize DianaSh engine.".to_string();
            return false;
        };
        if let Err(e) = unsafe { shell.attach_session(serial, service.raw_session_services().cast()) } {
            self.as_mut().rust_mut().state.error_text = e.to_string();
            return false;
        }
        let spaces_res = service.spaces(serial);
        let raw_spaces = match spaces_res {
            Ok(list) => list,
            Err(e) => {
                self.as_mut().rust_mut().state.error_text = e.to_string();
                Vec::new()
            }
        };
        let spaces = raw_spaces
            .into_iter()
            .map(|s| SpaceOption {
                name: s.name,
                size: s.size.max(0) as u64,
                writable: s.writable,
                side_effects: s.side_effects,
                byte_order: s.byte_order,
            })
            .collect();
        let cheats_count = match CheatList::of(&platform, &console, &path) {
            Ok(list_opt) => list_opt.map_or(0, |l| l.switches().into_iter().filter(|c| c.on).count()),
            Err(e) => {
                self.as_mut().rust_mut().state.error_text = e;
                0
            }
        };
        let mut r = self.as_mut().rust_mut();
        r.state.game_path = path.clone();
        r.state.game_title = title;
        r.state.console_id = console;
        r.state.saved_cheats_count = cheats_count;
        r.state.set_spaces(spaces);
        r.shell = Some(shell);
        r.service = Some(service);
        r.platform = Some(platform);
        r.attached_serial = Some(serial);
        r.attached_game = path;
        true
    }

    fn detach_session(mut self: Pin<&mut Self>) {
        let mut r = self.as_mut().rust_mut();
        r.shell = None;
        r.service = None;
        r.platform = None;
        r.attached_serial = None;
        r.attached_game.clear();
        r.state.reset_scan_state();
        r.state.freezes.clear();
        r.state.spaces.clear();
        r.state.space.clear();
        r.state.game_path.clear();
        r.state.game_title.clear();
        r.state.console_id.clear();
        r.state.saved_cheats_count = 0;
        r.state.pad_open = false;
    }

    pub(super) fn run_cmd(mut self: Pin<&mut Self>, cmd: &str, record_cli: bool) -> Result<String, String> {
        if !self.as_mut().ensure_shell() {
            return Err("No active game session.".to_string());
        }
        let Some(serial) = self.attached_serial else {
            return Err("No active game session.".to_string());
        };
        let Some(shell) = self.shell.as_ref() else {
            return Err("DianaSh shell is not attached.".to_string());
        };
        let res = shell.run(serial, cmd);
        let mut r = self.as_mut().rust_mut();
        r.state.last_cmd = cmd.to_string();
        match res {
            Ok((_submit, code, out)) => {
                let trimmed = out.trim().to_string();
                let ok = code == 0;
                if record_cli {
                    r.state.cli_log.push(CliLogEntry { cmd: cmd.to_string(), output: trimmed.clone(), ok });
                    if r.state.cli_log.len() > 60 {
                        let drop_n = r.state.cli_log.len() - 60;
                        r.state.cli_log.drain(0..drop_n);
                    }
                }
                if ok { Ok(trimmed) } else { Err(trimmed) }
            }
            Err(e) => {
                let msg = e.to_string();
                if record_cli {
                    r.state.cli_log.push(CliLogEntry { cmd: cmd.to_string(), output: msg.clone(), ok: false });
                }
                Err(msg)
            }
        }
    }

    pub(super) fn publish(mut self: Pin<&mut Self>) {
        let payload = self.state.to_json().to_string();
        let variant = json_to_variant(&payload);
        let hit_count = self.state.hit_count as i32;
        let frozen_count = self.state.freezes.len() as i32;
        let has_search = self.state.has_search;
        let shown = self.state.open;
        let err = QString::from(self.state.error_text.as_str());
        {
            let mut r = self.as_mut().rust_mut();
            r.view = variant;
            r.hit_count = hit_count;
            r.frozen_count = frozen_count;
            r.has_search = has_search;
            r.shown = shown;
            r.error_text = err;
        }
        self.as_mut().view_changed();
        self.as_mut().hit_count_changed();
        self.as_mut().frozen_count_changed();
        self.as_mut().has_search_changed();
        self.as_mut().shown_changed();
        self.as_mut().error_text_changed();
    }

    pub(super) fn refresh_freezes(mut self: Pin<&mut Self>) {
        match self.as_mut().run_cmd("freeze list --json", false) {
            Ok(out) => match parse_freeze_list(&out) {
                Ok(list) => self.as_mut().rust_mut().state.freezes = list,
                Err(e) => self.as_mut().rust_mut().state.error_text = e,
            },
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
    }

    pub(super) fn refresh_hits_if_active(mut self: Pin<&mut Self>) {
        if self.state.has_search && self.state.mode == "value" {
            let cmd = build_list_command(&self.state);
            match self.as_mut().run_cmd(&cmd, false) {
                Ok(out) => match parse_search_list(&out) {
                    Ok((total, can_undo, hits)) => {
                        let mut r = self.as_mut().rust_mut();
                        r.state.hit_count = total;
                        r.state.can_undo = can_undo;
                        r.state.hits = hits;
                    }
                    Err(e) => self.as_mut().rust_mut().state.error_text = e,
                },
                Err(e) => self.as_mut().rust_mut().state.error_text = e,
            }
        }
    }

    pub(super) fn refresh_inspect_data(mut self: Pin<&mut Self>) {
        let Some(addr) = self.state.selected_addr.clone() else { return };
        let space = self.state.space.clone();
        if space.is_empty() {
            return;
        }
        let qspace = shell_quote(&space);
        match self.as_mut().run_cmd(&format!("mem {qspace} {addr} 64 --json"), false) {
            Ok(out) => match parse_mem_rows(&out) {
                Ok(rows) => self.as_mut().rust_mut().state.mem_rows = rows,
                Err(e) => self.as_mut().rust_mut().state.error_text = e,
            },
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
        match self.as_mut().run_cmd(&format!("writers {qspace} {addr} --json"), false) {
            Ok(out) => match parse_writers(&out) {
                Ok((supported, advice, matches)) => {
                    let mut r = self.as_mut().rust_mut();
                    r.state.writers_supported = supported;
                    r.state.writers_advice = advice;
                    r.state.writer_matches = matches;
                }
                Err(e) => self.as_mut().rust_mut().state.error_text = e,
            },
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
    }

    pub(super) fn persist_exported_cheats(mut self: Pin<&mut Self>, new_id: Option<i64>) -> Result<(), String> {
        let (Some(platform), Some(serial)) = (self.platform.clone(), self.attached_serial) else {
            return Err("No active session for saving cheats.".to_string());
        };
        if self.service.is_none() {
            return Err("No active session for saving cheats.".to_string());
        }
        if let Some(id) = new_id.filter(|_| !self.state.save_enable) {
            self.as_mut().run_cmd(&format!("cheat disable 0x{:X}", id.max(0)), false)?;
        }
        let exported = self
            .service
            .as_ref()
            .ok_or_else(|| "No active session for saving cheats.".to_string())?
            .cheat_op(serial, consts::CHEAT_EXPORT, &serde_json::json!({}))
            .map_err(|e| e.to_string())?;
        let Some(mut list) = CheatList::of(&platform, &self.state.console_id, &self.state.game_path)? else {
            return Err("Could not resolve cheat list file for this game.".to_string());
        };
        if exported.get("Cheats").is_some_and(serde_json::Value::is_array) {
            list.file = exported;
        }
        list.save(&platform)?;
        let active_count = list.switches().into_iter().filter(|c| c.on).count();
        self.as_mut().rust_mut().state.saved_cheats_count = active_count;
        self.as_mut().cheats_saved();
        Ok(())
    }

    pub fn open(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().state.open = true;
        self.as_mut().rust_mut().state.error_text.clear();
        self.as_mut().rust_mut().state.notice_text.clear();
        if self.as_mut().ensure_shell() {
            self.as_mut().refresh_freezes();
            self.as_mut().refresh_hits_if_active();
        }
        self.publish();
    }

    pub fn close(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().state.open = false;
        self.as_mut().rust_mut().state.pad_open = false;
        self.as_mut().rust_mut().state.poke_open = false;
        self.publish();
    }

    pub fn sync_session(mut self: Pin<&mut Self>) {
        if self.as_mut().ensure_shell() {
            self.as_mut().refresh_freezes();
        }
        self.publish();
    }

    pub fn handle_action(self: Pin<&mut Self>, key: &QString) {
        match key.to_string().as_str() {
            "togglePad" => {
                let kind = match self.state.mode.as_str() {
                    "aob" => 2,
                    "pointer" => 3,
                    _ if self.state.poke_open => 5,
                    _ => 0,
                };
                self.toggle_pad_kind(kind);
            }
            "resumeGame" => self.resume_requested(),
            _ => {}
        }
    }

    pub fn set_mode(mut self: Pin<&mut Self>, mode: &QString) {
        self.as_mut().rust_mut().state.set_mode(&mode.to_string());
        self.as_mut().rust_mut().state.error_text.clear();
        self.publish();
    }

    pub fn set_mode_kind(self: Pin<&mut Self>, kind: i32) {
        let m = match kind {
            1 => "aob",
            2 => "pointer",
            _ => "value",
        };
        self.set_mode(&QString::from(m));
    }

    pub fn set_op(mut self: Pin<&mut Self>, op: &QString) {
        self.as_mut().rust_mut().state.set_op(&op.to_string());
        self.publish();
    }

    pub fn set_width(mut self: Pin<&mut Self>, width: i32) {
        self.as_mut().rust_mut().state.set_width(width.max(1) as u32);
        self.publish();
    }

    pub fn set_sign(mut self: Pin<&mut Self>, sign: &QString) {
        self.as_mut().rust_mut().state.set_sign(&sign.to_string());
        self.publish();
    }

    pub fn set_sign_kind(self: Pin<&mut Self>, kind: i32) {
        let s = match kind {
            1 => "signed",
            2 => "float",
            _ => "unsigned",
        };
        self.set_sign(&QString::from(s));
    }

    pub fn set_base(mut self: Pin<&mut Self>, base: &QString) {
        self.as_mut().rust_mut().state.set_base(&base.to_string());
        self.as_mut().refresh_hits_if_active();
        self.publish();
    }

    pub fn set_base_kind(self: Pin<&mut Self>, kind: i32) {
        let b = if kind == 1 { "hex" } else { "dec" };
        self.set_base(&QString::from(b));
    }

    pub fn toggle_aligned(mut self: Pin<&mut Self>) {
        let next = !self.state.aligned;
        self.as_mut().rust_mut().state.aligned = next;
        self.publish();
    }

    pub fn cycle_endian(mut self: Pin<&mut Self>) {
        let next = if self.state.endian == "be" { "le" } else { "be" };
        self.as_mut().rust_mut().state.endian = next.to_string();
        self.publish();
    }

    pub fn cycle_space(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().state.cycle_space();
        self.publish();
    }

    pub fn toggle_show_all_spaces(mut self: Pin<&mut Self>) {
        let next = !self.state.show_all_spaces;
        self.as_mut().rust_mut().state.show_all_spaces = next;
        self.publish();
    }

    pub fn set_value_text(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().state.value_text = text.to_string();
        self.publish();
    }

    pub fn set_hi_text(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().state.hi_text = text.to_string();
        self.publish();
    }

    pub fn set_aob_text(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().state.aob_text = text.to_string();
        self.publish();
    }

    pub fn set_ptr_target_text(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().state.ptr_target_text = text.to_string();
        self.publish();
    }

    pub fn set_ptr_max_off_text(mut self: Pin<&mut Self>, text: &QString) {
        self.as_mut().rust_mut().state.ptr_max_off_text = text.to_string();
        self.publish();
    }

    pub fn nudge_value(mut self: Pin<&mut Self>, delta: i32) {
        self.as_mut().rust_mut().state.nudge_value(i64::from(delta));
        self.publish();
    }

    pub fn toggle_pad(mut self: Pin<&mut Self>, target: &QString) {
        let tgt = target.to_string();
        let mut r = self.as_mut().rust_mut();
        if tgt.is_empty() || tgt == r.state.pad_target {
            r.state.pad_open = !r.state.pad_open;
        } else {
            r.state.pad_target = tgt;
            r.state.pad_open = true;
        }
        self.publish();
    }

    pub fn toggle_pad_kind(self: Pin<&mut Self>, kind: i32) {
        let t = match kind {
            1 => "hi",
            2 => "aob",
            3 => "ptrTarget",
            4 => "ptrMaxOff",
            5 => "poke",
            _ => "value",
        };
        self.toggle_pad(&QString::from(t));
    }

    pub fn press_pad_key(mut self: Pin<&mut Self>, key: &QString) {
        self.as_mut().rust_mut().state.press_pad_key(&key.to_string());
        self.publish();
    }

    fn apply_search_summary_result(
        mut self: Pin<&mut Self>,
        res: Result<String, String>,
        advance_round: bool,
        was_search: bool,
    ) {
        match res {
            Ok(out) => match parse_search_summary(&out) {
                Ok((total, can_undo)) => {
                    let list_cmd = build_list_command(&self.state);
                    let list_res = self.as_mut().run_cmd(&list_cmd, false);
                    let mut r = self.as_mut().rust_mut();
                    r.state.hit_count = total;
                    r.state.can_undo = can_undo;
                    if advance_round {
                        r.state.has_search = true;
                        r.state.scan_round += 1;
                        r.state.history.push(total);
                        if r.state.history.len() > 8 {
                            r.state.history.remove(0);
                        }
                        if !was_search && r.state.op == "unknown" {
                            r.state.op = "changed".to_string();
                        }
                    } else {
                        r.state.scan_round = r.state.scan_round.saturating_sub(1);
                        r.state.history.pop();
                    }
                    match list_res {
                        Ok(list_out) => match parse_search_list(&list_out) {
                            Ok((_t, _u, hits)) => r.state.hits = hits,
                            Err(e) => r.state.error_text = e,
                        },
                        Err(e) => r.state.error_text = e,
                    }
                }
                Err(e) => self.as_mut().rust_mut().state.error_text = e,
            },
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
    }

    pub fn run_scan(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().state.error_text.clear();
        self.as_mut().rust_mut().state.notice_text.clear();
        let cmd = match build_search_command(&self.state) {
            Ok(c) => c,
            Err(e) => {
                self.as_mut().rust_mut().state.error_text = e;
                self.publish();
                return;
            }
        };
        let was_search = self.state.has_search;
        let mode = self.state.mode.clone();
        let res = self.as_mut().run_cmd(&cmd, true);
        if mode == "value" {
            self.as_mut().apply_search_summary_result(res, true, was_search);
        } else {
            match res {
                Ok(out) if mode == "aob" => match parse_memfind_hits(&out) {
                    Ok((count, hits)) => {
                        let mut r = self.as_mut().rust_mut();
                        r.state.hit_count = count;
                        r.state.hits = hits;
                        r.state.has_search = true;
                        r.state.scan_round += 1;
                    }
                    Err(e) => self.as_mut().rust_mut().state.error_text = e,
                },
                Ok(out) => match parse_pointer_hits(&out) {
                    Ok((total, hits)) => {
                        let mut r = self.as_mut().rust_mut();
                        r.state.hit_count = total;
                        r.state.hits = hits;
                        r.state.has_search = true;
                        r.state.scan_round += 1;
                    }
                    Err(e) => self.as_mut().rust_mut().state.error_text = e,
                },
                Err(e) => self.as_mut().rust_mut().state.error_text = e,
            }
        }
        self.as_mut().refresh_freezes();
        self.publish();
    }

    pub fn undo_scan(mut self: Pin<&mut Self>) {
        let res = self.as_mut().run_cmd("search undo --json", true);
        self.as_mut().apply_search_summary_result(res, false, true);
        self.publish();
    }

    pub fn reset_scan(mut self: Pin<&mut Self>) {
        let res = self.as_mut().run_cmd("search reset --json", true);
        let mut r = self.as_mut().rust_mut();
        r.state.reset_scan_state();
        r.state.notice_text.clear();
        match res {
            Ok(_) => r.state.error_text.clear(),
            Err(e) => r.state.error_text = e,
        }
        self.publish();
    }

    pub fn advance_play(mut self: Pin<&mut Self>) {
        if !self.as_mut().ensure_shell() {
            self.as_mut().rust_mut().state.error_text = "No active game session.".to_string();
            self.publish();
            return;
        }
        let stepped = match (self.service.as_ref(), self.attached_serial) {
            (Some(svc), Some(serial)) => {
                let cur = svc.info(serial).map(|i| i.frame).unwrap_or(0);
                svc.run_control(serial, consts::RUN_TO_FRAME, 0, cur.saturating_add(120) as i64).map(drop).map_err(|e| e.to_string())
            }
            _ => Err("No active game session.".to_string()),
        };
        match stepped {
            Ok(()) => {
                self.as_mut().rust_mut().state.error_text.clear();
                self.as_mut().rust_mut().state.notice_text = "Advanced +2s gameplay · Live RAM refreshed.".to_string();
            }
            Err(e) => {
                self.as_mut().rust_mut().state.error_text = e;
            }
        }
        self.as_mut().refresh_freezes();
        self.as_mut().refresh_hits_if_active();
        self.as_mut().refresh_inspect_data();
        self.publish();
    }
}
