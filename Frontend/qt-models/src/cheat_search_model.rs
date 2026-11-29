//! `CheatSearchModel`: Qt view model bridging `CheatSearchState` to `SessionService` and `DianashShell`.

use crate::cheat_search_logic::{
    self, build_cheat_from_freeze_command, build_cheat_poke_command, build_freeze_add_command, build_list_command,
    build_search_command, build_write_command, parse_freeze_list, parse_mem_rows, parse_memfind_hits,
    parse_pointer_hits, parse_search_list, parse_search_summary, parse_watch_summary, parse_writers, shell_quote,
    CheatSearchState, CliLogEntry, SpaceOption,
};
use crate::cheats::List as CheatList;
use crate::eclipse_list_model::json_to_variant;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QVariant};
use emusen_crystal_client::{consts, SessionService};
use emusen_platform_client::dianash::{DianashConfig, DianashShell};
use emusen_platform_client::Platform;
use std::sync::Arc;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("emusen-qt-models/src/session_model.cxxqt.h");
        type SessionModel = crate::session_model::qobject::SessionModel;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(*mut SessionModel, session)]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        #[qproperty(bool, shown, READ, NOTIFY)]
        #[qproperty(i32, hit_count, cxx_name = "hitCount", READ, NOTIFY)]
        #[qproperty(i32, frozen_count, cxx_name = "frozenCount", READ, NOTIFY)]
        #[qproperty(bool, has_search, cxx_name = "hasSearch", READ, NOTIFY)]
        #[qproperty(bool, busy, READ, NOTIFY)]
        #[qproperty(QString, error_text, cxx_name = "errorText", READ, NOTIFY)]
        type CheatSearchModel = super::CheatSearchModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        fn open(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        fn close(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "syncSession"]
        fn sync_session(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "handleAction"]
        fn handle_action(self: Pin<&mut CheatSearchModel>, key: &QString);

        #[qinvokable]
        #[cxx_name = "setMode"]
        fn set_mode(self: Pin<&mut CheatSearchModel>, mode: &QString);

        #[qinvokable]
        #[cxx_name = "setModeKind"]
        fn set_mode_kind(self: Pin<&mut CheatSearchModel>, kind: i32);

        #[qinvokable]
        #[cxx_name = "setOp"]
        fn set_op(self: Pin<&mut CheatSearchModel>, op: &QString);

        #[qinvokable]
        #[cxx_name = "setWidth"]
        fn set_width(self: Pin<&mut CheatSearchModel>, width: i32);

        #[qinvokable]
        #[cxx_name = "setSign"]
        fn set_sign(self: Pin<&mut CheatSearchModel>, sign: &QString);

        #[qinvokable]
        #[cxx_name = "setSignKind"]
        fn set_sign_kind(self: Pin<&mut CheatSearchModel>, kind: i32);

        #[qinvokable]
        #[cxx_name = "setBase"]
        fn set_base(self: Pin<&mut CheatSearchModel>, base: &QString);

        #[qinvokable]
        #[cxx_name = "setBaseKind"]
        fn set_base_kind(self: Pin<&mut CheatSearchModel>, kind: i32);

        #[qinvokable]
        #[cxx_name = "toggleAligned"]
        fn toggle_aligned(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "cycleEndian"]
        fn cycle_endian(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "cycleSpace"]
        fn cycle_space(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "toggleShowAllSpaces"]
        fn toggle_show_all_spaces(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "setValueText"]
        fn set_value_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setHiText"]
        fn set_hi_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setAobText"]
        fn set_aob_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setPtrTargetText"]
        fn set_ptr_target_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setPtrMaxOffText"]
        fn set_ptr_max_off_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "nudgeValue"]
        fn nudge_value(self: Pin<&mut CheatSearchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "togglePad"]
        fn toggle_pad(self: Pin<&mut CheatSearchModel>, target: &QString);

        #[qinvokable]
        #[cxx_name = "togglePadKind"]
        fn toggle_pad_kind(self: Pin<&mut CheatSearchModel>, kind: i32);

        #[qinvokable]
        #[cxx_name = "pressPadKey"]
        fn press_pad_key(self: Pin<&mut CheatSearchModel>, key: &QString);

        #[qinvokable]
        #[cxx_name = "runScan"]
        fn run_scan(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "undoScan"]
        fn undo_scan(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "resetScan"]
        fn reset_scan(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "advancePlay"]
        fn advance_play(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "selectAddress"]
        fn select_address(self: Pin<&mut CheatSearchModel>, addr_hex: &QString, val: &QString);

        #[qinvokable]
        #[cxx_name = "selectHit"]
        fn select_hit(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "openPoke"]
        fn open_poke(self: Pin<&mut CheatSearchModel>, addr_hex: &QString, current_val: &QString);

        #[qinvokable]
        #[cxx_name = "openPokeHit"]
        fn open_poke_hit(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "cancelPoke"]
        fn cancel_poke(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "setPokeText"]
        fn set_poke_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "applyPoke"]
        fn apply_poke(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "freezeAddress"]
        fn freeze_address(self: Pin<&mut CheatSearchModel>, addr_hex: &QString, val: &QString);

        #[qinvokable]
        #[cxx_name = "toggleFreeze"]
        fn toggle_freeze(self: Pin<&mut CheatSearchModel>, addr_hex: &QString, current_val: &QString);

        #[qinvokable]
        #[cxx_name = "toggleFreezeHit"]
        fn toggle_freeze_hit(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "stepFreezeValue"]
        fn step_freeze_value(self: Pin<&mut CheatSearchModel>, freeze_id: i64, delta: i32);

        #[qinvokable]
        #[cxx_name = "removeFreeze"]
        fn remove_freeze(self: Pin<&mut CheatSearchModel>, freeze_id: i64);

        #[qinvokable]
        #[cxx_name = "graduateFreeze"]
        fn graduate_freeze(self: Pin<&mut CheatSearchModel>, freeze_id: i64, keep_freeze: bool);

        #[qinvokable]
        #[cxx_name = "stepFreezeIndex"]
        fn step_freeze_index(self: Pin<&mut CheatSearchModel>, index: i32, delta: i32);

        #[qinvokable]
        #[cxx_name = "removeFreezeIndex"]
        fn remove_freeze_index(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "graduateFreezeIndex"]
        fn graduate_freeze_index(self: Pin<&mut CheatSearchModel>, index: i32, keep_freeze: bool);

        #[qinvokable]
        #[cxx_name = "selectRomHit"]
        fn select_rom_hit(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "startWatch"]
        fn start_watch(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "refreshWatch"]
        fn refresh_watch(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "clearWatch"]
        fn clear_watch(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "runRomScan"]
        fn run_rom_scan(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "setRightTab"]
        fn set_right_tab(self: Pin<&mut CheatSearchModel>, tab: &QString);

        #[qinvokable]
        #[cxx_name = "setRightTabIndex"]
        fn set_right_tab_index(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "setSaveTitle"]
        fn set_save_title(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setSaveNotes"]
        fn set_save_notes(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "toggleSaveEnable"]
        fn toggle_save_enable(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "saveToYours"]
        fn save_to_yours(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "setCliInput"]
        fn set_cli_input(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "runCli"]
        fn run_cli(self: Pin<&mut CheatSearchModel>, cmd: &QString);

        #[qsignal]
        #[cxx_name = "cheatsSaved"]
        fn cheats_saved(self: Pin<&mut CheatSearchModel>);

        #[qsignal]
        #[cxx_name = "backRequested"]
        fn back_requested(self: Pin<&mut CheatSearchModel>);

        #[qsignal]
        #[cxx_name = "resumeRequested"]
        fn resume_requested(self: Pin<&mut CheatSearchModel>);
    }

    impl cxx_qt::Initialize for CheatSearchModel {}
}

pub struct CheatSearchModelRust {
    session: *mut crate::session_model::qobject::SessionModel,
    view: QVariant,
    shown: bool,
    hit_count: i32,
    frozen_count: i32,
    has_search: bool,
    busy: bool,
    error_text: QString,
    // Drop shell before service and platform so the attached session pointer always stays valid.
    shell: Option<DianashShell>,
    service: Option<SessionService>,
    platform: Option<Arc<Platform>>,
    attached_serial: Option<u32>,
    attached_game: String,
    state: CheatSearchState,
}

impl Default for CheatSearchModelRust {
    fn default() -> Self {
        let state = CheatSearchState::default();
        let view = json_to_variant(&state.to_json().to_string());
        Self {
            session: std::ptr::null_mut(),
            view,
            shown: false,
            hit_count: 0,
            frozen_count: 0,
            has_search: false,
            busy: false,
            error_text: QString::default(),
            shell: None,
            service: None,
            platform: None,
            attached_serial: None,
            attached_game: String::new(),
            state,
        }
    }
}

impl cxx_qt::Initialize for qobject::CheatSearchModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().on_session_changed(|m| m.sync_session()).release();
    }
}

impl qobject::CheatSearchModel {
    fn ensure_shell(mut self: Pin<&mut Self>) -> bool {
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

    fn run_cmd(mut self: Pin<&mut Self>, cmd: &str, record_cli: bool) -> Result<String, String> {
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

    fn publish(mut self: Pin<&mut Self>) {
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

    fn refresh_freezes(mut self: Pin<&mut Self>) {
        match self.as_mut().run_cmd("freeze list --json", false) {
            Ok(out) => match parse_freeze_list(&out) {
                Ok(list) => self.as_mut().rust_mut().state.freezes = list,
                Err(e) => self.as_mut().rust_mut().state.error_text = e,
            },
            Err(e) => self.as_mut().rust_mut().state.error_text = e,
        }
    }

    fn refresh_hits_if_active(mut self: Pin<&mut Self>) {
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

    fn refresh_inspect_data(mut self: Pin<&mut Self>) {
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

    fn persist_exported_cheats(mut self: Pin<&mut Self>, new_id: Option<i64>) -> Result<(), String> {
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
