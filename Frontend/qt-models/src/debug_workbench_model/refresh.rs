//! Refresh loop, lifecycle wiring, tab navigation, and footer help for `DebugWorkbenchModel`.

use super::{qobject, HEX_PAD_KEYS};
use crate::debug_pictures::{self, DebugImageSource};
use crate::debug_workbench::{
    collect_workbench, probe_stack_event_at, probe_stack_thread_at, tool_for_tab, LiveDebugSource,
};
use crate::help::pair_of;
use core::pin::Pin;
use cxx_qt::casting::Upcast;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use emusen_crystal_client::service_flags::READ_ONLY;
use emusen_crystal_client::shapes::SessionId;
use emusen_crystal_client::Runtime;
use emusen_kit_core::input::UiButton;
use emusen_platform_client::dianash::{DianashConfig, DianashShell};
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::sync::PoisonError;

fn help_row(button: UiButton, label: &str) -> Value {
    json!({
        "button": button.index() as i32,
        "label": label,
        "pair": pair_of(button).map_or(-1, |b| b.index() as i32),
    })
}

pub(super) fn build_footer_help(zone: i32, tab: &str, hex_pad: bool, cli_typing: bool, cpu_sub_pane: u8, writable_regs: bool) -> String {
    let entries = if hex_pad {
        vec![
            help_row(UiButton::Accept, "Press Key"),
            help_row(UiButton::Back, "Cancel"),
            help_row(UiButton::Screensaver, "Backspace"),
            help_row(UiButton::Search, "Clear"),
            help_row(UiButton::Menu, "Apply"),
        ]
    } else if cli_typing {
        vec![
            help_row(UiButton::Accept, "Key"),
            help_row(UiButton::Back, "Cancel"),
            help_row(UiButton::Search, "Space"),
            help_row(UiButton::Screensaver, "Run"),
        ]
    } else if zone == 0 {
        vec![
            help_row(UiButton::Accept, "Open Panel"),
            help_row(UiButton::Back, "Close"),
            help_row(UiButton::Screensaver, "Toggle Live"),
            help_row(UiButton::Search, "Quick CLI"),
            help_row(UiButton::PageUp, "Tools"),
            help_row(UiButton::Menu, "Pause / Run"),
        ]
    } else if zone == 2 {
        vec![
            help_row(UiButton::Accept, "Trigger Action"),
            help_row(UiButton::Back, "Stage"),
            help_row(UiButton::Screensaver, "Jump Mem"),
            help_row(UiButton::Search, "Freeze"),
            help_row(UiButton::PageUp, "Inspector Mode"),
        ]
    } else {
        let primary = match tab {
            "cpu" if cpu_sub_pane == 1 => {
                if writable_regs { "Edit Reg" } else { "Inspect Reg" }
            }
            "cpu" => "Toggle BP",
            "memory" => "Poke Byte",
            "units" => "Toggle Bit",
            "audio" => "Mute / Unmute",
            "cli" => "Type Command",
            "stack" => "Inspect Row",
            _ => "Inspect / Pin",
        };
        let west = match tab {
            "stack" => "Dump Diagnostics",
            _ => "View in Mem",
        };
        let secondary = match tab {
            "memory" => "Seek Hex",
            "cpu" | "breakpoints" => "Add BP",
            "stack" => "Refresh",
            _ => "Watch Addr",
        };
        vec![
            help_row(UiButton::Accept, primary),
            help_row(UiButton::Back, "Rail"),
            help_row(UiButton::Screensaver, west),
            help_row(UiButton::Search, secondary),
            help_row(UiButton::PageUp, "Tools"),
            help_row(UiButton::Menu, "Pause / Run"),
        ]
    };
    Value::Array(entries).to_string()
}

pub(super) fn build_action_lines(hex_pad: bool) -> String {
    if hex_pad {
        "backspace Screensaver\nclear Search\napply Menu\n".to_owned()
    } else {
        "previous PageUp\nnext PageDown\nsubPrev First\nsubNext Last\ninspect Search\nmemory Screensaver\nrunToggle Menu\nstepOnce Options\n".to_owned()
    }
}

pub(super) fn build_hex_pad_keys_json() -> String {
    let items: Vec<Value> = HEX_PAD_KEYS
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let kind = if i < 16 { "hex" } else if i == 19 { "apply" } else if i == 18 { "cancel" } else { "edit" };
            json!({ "index": i, "label": label, "kind": kind })
        })
        .collect();
    Value::Array(items).to_string()
}

fn json_array_str(val: Option<&Value>) -> QString {
    match val {
        Some(v @ Value::Array(_)) => QString::from(v.to_string().as_str()),
        _ => QString::from("[]"),
    }
}

impl qobject::DebugWorkbenchModel {
    pub(super) fn attach_peer_guards(self: Pin<&mut Self>, is_session: bool) {
        if is_session {
            if let Some(sess) = unsafe { self.session.as_ref() } {
                debug_pictures::ffi::watch_peer(self.as_ref().get_ref().upcast(), sess.upcast(), true);
            }
        } else if let Some(tel) = unsafe { self.telemetry.as_ref() } {
            debug_pictures::ffi::watch_peer(self.as_ref().get_ref().upcast(), tel.upcast(), false);
        }
    }

    pub fn clear_session_if(mut self: Pin<&mut Self>, ptr_hex: &QString) {
        if u64::from_str_radix(&ptr_hex.to_string(), 16).ok() == Some((self.session as usize) as u64) {
            {
                let mut r = self.as_mut().rust_mut();
                r.session = std::ptr::null_mut();
                *r.shown.lock().unwrap_or_else(PoisonError::into_inner) = None;
            }
            self.refresh();
        }
    }

    pub fn clear_telemetry_if(mut self: Pin<&mut Self>, ptr_hex: &QString) {
        if u64::from_str_radix(&ptr_hex.to_string(), 16).ok() == Some((self.telemetry as usize) as u64) {
            self.as_mut().rust_mut().telemetry = std::ptr::null_mut();
        }
    }

    /// Writes a full stack diagnostics bundle to Galaxia's canonical Logs directory and surfaces the path.
    pub fn dump_stack_diagnostics(mut self: Pin<&mut Self>) {
        let lib_path = self.platform_library.to_string();
        let platform = emusen_platform_client::diag::attached_platform()
            .or_else(|| (!lib_path.is_empty()).then(|| Platform::load(&lib_path).ok()).flatten());
        let target = platform
            .as_ref()
            .and_then(|p| p.directory(emusen_platform_client::galaxia::consts::DIR_LOGS).ok().flatten())
            .map(|dir| {
                let _ = std::fs::create_dir_all(&dir);
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                dir.join(format!("stack-diag-{ts}-{}.json", std::process::id()))
            });
        match emusen_platform_client::diag::dump_file(target.as_deref()) {
            Ok(Some(written)) => {
                self.as_mut().rust_mut().state.stack_last_dump = written;
                self.as_mut().set_problem_text("");
                self.refresh();
            }
            Ok(None) => self.as_mut().set_problem_text("Stack diagnostics are not initialized."),
            Err(err) => self.as_mut().set_problem_text(&format!("Dump Diagnostics failed: {err}")),
        }
    }

    pub fn select_stack_thread(mut self: Pin<&mut Self>, index: i32) {
        let idx = index.max(0) as usize;
        let probe = probe_stack_thread_at(&self.last_doc, idx);
        {
            let mut r = self.as_mut().rust_mut();
            r.state.stack_pane = 0;
            r.state.stack_thread_cursor = idx;
            if probe.is_some() {
                r.state.probe = probe;
            }
        }
        self.refresh();
    }

    pub fn select_stack_event(mut self: Pin<&mut Self>, index: i32) {
        let idx = index.max(0) as usize;
        let probe = probe_stack_event_at(&self.last_doc, idx);
        {
            let mut r = self.as_mut().rust_mut();
            r.state.stack_pane = 1;
            r.state.stack_event_cursor = idx;
            if probe.is_some() {
                r.state.probe = probe;
            }
        }
        self.refresh();
    }

    pub fn clear_problem(mut self: Pin<&mut Self>) {
        self.as_mut().set_problem_text("");
    }

    pub(super) fn active_runtime_session(&self) -> (Option<(Runtime, SessionId)>, bool) {
        let Some(sess_ptr) = (unsafe { self.session.as_ref() }) else { return (None, false) };
        let shown = sess_ptr.shown_handle();
        let pair = shown.lock().unwrap_or_else(PoisonError::into_inner).clone();
        (pair, *sess_ptr.paused())
    }

    pub(super) fn active_code_space(&self) -> String {
        self.last_doc["processors"]
            .as_array()
            .and_then(|arr| arr.iter().find(|p| p["index"].as_u64() == Some(u64::from(self.state.selected_cpu))))
            .and_then(|p| p["code_space"].as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| self.state.selected_space.clone())
    }

    fn sync_shown_provider(mut self: Pin<&mut Self>) {
        let pair = unsafe { self.session.as_ref() }.and_then(|s| s.shown_handle().lock().unwrap_or_else(PoisonError::into_inner).clone());
        let r = self.as_mut().rust_mut();
        *r.shown.lock().unwrap_or_else(PoisonError::into_inner) = pair;
    }

    fn ensure_pictures_served(mut self: Pin<&mut Self>) {
        if !self.served {
            let served = debug_pictures::ffi::debug_serve(
                self.as_ref().get_ref().upcast(),
                &QString::from(debug_pictures::NAME),
                DebugImageSource::new(self.shown.clone(), self.buffers.clone()),
            );
            self.as_mut().rust_mut().served = served;
        }
    }

    pub fn serve_pictures_on(&self, object: &cxx_qt::QObject) -> bool {
        debug_pictures::ffi::debug_serve(
            object,
            &QString::from(debug_pictures::NAME),
            DebugImageSource::new(self.shown.clone(), self.buffers.clone()),
        )
    }

    pub(super) fn set_problem_text(mut self: Pin<&mut Self>, msg: &str) {
        let next = QString::from(msg);
        if self.problem != next {
            self.as_mut().rust_mut().problem = next;
            self.as_mut().problem_changed();
        }
    }

    pub(super) fn update_help(mut self: Pin<&mut Self>) {
        let writable_regs = self.last_doc["writableRegisters"].as_bool().unwrap_or(false);
        let next_help = QString::from(
            build_footer_help(self.focus_zone, &self.state.active_tab, self.hex_pad_open, self.cli_typing, self.state.cpu_sub_pane, writable_regs)
                .as_str(),
        );
        let next_act = QString::from(build_action_lines(self.hex_pad_open).as_str());
        if self.footer_help != next_help {
            self.as_mut().rust_mut().footer_help = next_help;
            self.as_mut().footer_help_changed();
        }
        if self.action_lines != next_act {
            self.as_mut().rust_mut().action_lines = next_act;
            self.as_mut().action_lines_changed();
        }
    }

    pub(super) fn ensure_shell(mut self: Pin<&mut Self>) -> bool {
        let path = self.platform_library.to_string();
        if path.is_empty() {
            self.as_mut().set_problem_text("DianaSh shell unavailable (no platformLibrary).");
            return false;
        }
        if self.shell.is_some() && self.shell_path == path {
            return true;
        }
        let platform = match Platform::load(&path) {
            Ok(p) => p,
            Err(err) => {
                self.as_mut().set_problem_text(&err.to_string());
                return false;
            }
        };
        let cfg = DianashConfig { sessions: false, interactive: false, root: None, budget_ms: 500 };
        match DianashShell::new(platform, Some(cfg)) {
            Ok(sh) => {
                self.as_mut().rust_mut().shell = Some(sh);
                self.as_mut().rust_mut().shell_path = path;
                true
            }
            Err(err) => {
                self.as_mut().set_problem_text(&err.to_string());
                false
            }
        }
    }

    pub(super) fn set_platform_library(mut self: Pin<&mut Self>, path: QString) {
        if self.platform_library != path {
            self.as_mut().rust_mut().platform_library = path;
            self.as_mut().rust_mut().shell = None;
            self.as_mut().rust_mut().shell_path.clear();
            self.as_mut().platform_library_changed();
            self.refresh();
        }
    }

    pub(super) fn set_open(mut self: Pin<&mut Self>, open: bool) {
        if self.open != open {
            self.as_mut().rust_mut().open = open;
            self.as_mut().open_changed();
            emusen_platform_client::diag::update_window_flag(emusen_platform_client::diag::window_flags::DEBUG_OPEN, open);
            emusen_platform_client::diag::record(
                emusen_platform_client::diag::Subsystem::Ui,
                emusen_platform_client::diag::Level::Info,
                emusen_platform_client::diag::EventKind::UiScreen,
                u64::from(open),
                0,
                if open { "debug_workbench_open" } else { "debug_workbench_close" },
            );
        }
    }

    pub(super) fn set_auto_refresh(mut self: Pin<&mut Self>, auto_refresh: bool) {
        if self.auto_refresh != auto_refresh {
            self.as_mut().rust_mut().auto_refresh = auto_refresh;
            self.as_mut().auto_refresh_changed();
            self.refresh();
        }
    }

    pub(super) fn set_active_tab(self: Pin<&mut Self>, tab: QString) {
        self.select_tab(&tab);
    }

    pub fn set_focus_zone(mut self: Pin<&mut Self>, zone: i32) {
        let clamped = zone.clamp(0, 2);
        if self.focus_zone != clamped {
            self.as_mut().rust_mut().focus_zone = clamped;
            self.as_mut().focus_zone_changed();
            self.as_mut().update_help();
        }
    }

    pub fn set_inspector_mode(mut self: Pin<&mut Self>, mode: i32) {
        let clamped = mode.rem_euclid(3);
        if self.inspector_mode != clamped {
            self.as_mut().rust_mut().inspector_mode = clamped;
            self.as_mut().inspector_mode_changed();
        }
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().ensure_pictures_served();
        self.as_mut().sync_shown_provider();
        let (pair, paused) = self.active_runtime_session();
        let auto = self.auto_refresh;
        let collected = match pair {
            Some((rt, sid)) => match rt.session_service(sid, READ_ONLY) {
                Ok(svc) => {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    let mut st = self.state.clone();
                    let res = collect_workbench(Some(&src), &mut st, paused, auto);
                    self.as_mut().rust_mut().state = st;
                    res
                }
                Err(err) => {
                    self.as_mut().set_problem_text(&err.to_string());
                    let mut st = self.state.clone();
                    let res = collect_workbench(None, &mut st, paused, auto);
                    self.as_mut().rust_mut().state = st;
                    res
                }
            },
            None => {
                let mut st = self.state.clone();
                let res = collect_workbench(None, &mut st, paused, auto);
                self.as_mut().rust_mut().state = st;
                res
            }
        };
        // Sync core breakpoint halt back into SessionModel via queued invoke to avoid re-entrant &mut aliasing.
        if collected.core_halted && !paused {
            if let Some(s) = unsafe { self.session.as_ref() } {
                let _ = s.qt_thread().queue(|s| s.pause());
            }
        }
        let doc = collected.doc;
        let has_sess = doc["hasSession"].as_bool().unwrap_or(false);
        let tm_layer_key = format!("gfx_tilemap_{}", self.state.tilemap_layer);
        {
            let mut guard = self.buffers.lock().unwrap_or_else(PoisonError::into_inner);
            if !has_sess {
                guard.retain(|k, _| !k.starts_with("gfx_tilemap_"));
            } else if let Some(ref tm_buf) = collected.tilemap_render {
                guard.insert(tm_layer_key, tm_buf.clone());
            } else {
                guard.remove(&tm_layer_key);
            }
            for (key, maybe) in [
                ("tile_atlas", collected.tile_atlas),
                ("tilemap_render", collected.tilemap_render),
                ("sprite_atlas", collected.sprite_atlas),
                ("probe_preview", collected.probe_preview),
                ("audio_scope", collected.audio_scope),
                ("gfx_view", collected.gfx_image),
                ("hw_events", collected.hw_events_canvas),
            ] {
                if let Some(buf) = maybe {
                    guard.insert(key.to_owned(), buf);
                } else {
                    guard.remove(key);
                }
            }
        }
        let sys_lbl = doc["system"].as_str().unwrap_or("").to_owned();
        let core_lbl = doc["engine"].as_str().unwrap_or("").to_owned();
        let active_id = doc["activeTab"].as_str().unwrap_or("telemetry").to_owned();
        let active_tool_id = doc["activeTool"].as_str().unwrap_or("telemetry").to_owned();
        let active_idx = doc["tabs"]
            .as_array()
            .and_then(|arr| arr.iter().position(|t| t["id"].as_str() == Some(active_id.as_str())))
            .unwrap_or(0) as i32;
        let rail_idx = doc["tools"]
            .as_array()
            .and_then(|arr| arr.iter().position(|t| t["id"].as_str() == Some(active_tool_id.as_str())))
            .unwrap_or(0) as i32;

        let next_disasm = if !has_sess || active_tool_id == "cpu" { json_array_str(doc.get("disasm")) } else { self.disasm_rows_json.clone() };
        let next_mem = if !has_sess || active_tool_id == "memory" { json_array_str(doc.get("memoryRows")) } else { self.memory_rows_json.clone() };
        let next_regs = if !has_sess || active_tool_id == "cpu" { json_array_str(doc.get("registers")) } else { self.registers_rows_json.clone() };
        let next_stack = if !has_sess || active_tool_id == "cpu" { json_array_str(doc.get("callStack")) } else { self.call_stack_rows_json.clone() };
        let next_sprites = if !has_sess || active_tool_id == "ppu" { json_array_str(doc.get("sprites")) } else { self.sprites_rows_json.clone() };
        let next_palettes = if !has_sess || active_tool_id == "ppu" { json_array_str(doc.get("palettes")) } else { self.palettes_rows_json.clone() };
        let next_audio = if !has_sess || active_tool_id == "audio" { json_array_str(doc.get("audioChannels")) } else { self.audio_rows_json.clone() };
        let next_dma = if !has_sess || active_tool_id == "audio" { json_array_str(doc.get("dmaChannels")) } else { self.dma_rows_json.clone() };
        let next_vectors = if !has_sess || active_tool_id == "audio" { json_array_str(doc.get("vectors")) } else { self.vectors_rows_json.clone() };
        let next_units = if !has_sess || active_id == "units" { json_array_str(doc.get("hwUnits")) } else { self.units_rows_json.clone() };
        let next_bps = if !has_sess || active_tool_id == "cpu" { json_array_str(doc.get("breakpoints").and_then(|b| b.get("all"))) } else { self.breakpoints_rows_json.clone() };
        let next_watches = json_array_str(doc.get("watches"));
        let next_freezes = if !has_sess || active_tool_id == "memory" { json_array_str(doc.get("freezes")) } else { self.freezes_rows_json.clone() };
        let next_labels = if !has_sess || active_tool_id == "memory" || active_tool_id == "cpu" { json_array_str(doc.get("labelsList")) } else { self.labels_rows_json.clone() };
        let next_profile = if !has_sess || active_id == "profile" { json_array_str(doc.get("profile").and_then(|p| p.get("entries"))) } else { self.profile_rows_json.clone() };
        let next_cli = json_array_str(doc.get("cliHistory"));
        let next_gfx_cmds = if !has_sess || active_id == "gfx" { json_array_str(doc.get("gfxView").and_then(|g| g.get("entries"))) } else { self.gfx_commands_rows_json.clone() };
        let next_trace = if !has_sess || active_id == "trace" { json_array_str(doc.get("trace").and_then(|t| t.get("rows"))) } else { self.trace_rows_json.clone() };
        let next_hw_events = if !has_sess || active_id == "events" { json_array_str(doc.get("hwEvents").and_then(|e| e.get("events"))) } else { self.hw_events_rows_json.clone() };
        let next_mem_search = if !has_sess || active_tool_id == "memory" { json_array_str(doc.get("memSearch").and_then(|s| s.get("matches"))) } else { self.mem_search_rows_json.clone() };
        let next_mmio = if !has_sess || active_id == "units" { json_array_str(doc.get("mmio").and_then(|m| m.get("registers"))) } else { self.mmio_rows_json.clone() };
        let next_stack_health = QString::from(doc.get("stackHealth").map_or_else(|| "{}".to_owned(), Value::to_string).as_str());
        let next_stack_threads = if active_id == "stack" { json_array_str(doc.get("stackThreads")) } else { self.stack_threads_rows_json.clone() };
        let next_stack_events = if active_id == "stack" { json_array_str(doc.get("stackEvents")) } else { self.stack_events_rows_json.clone() };
        let doc_str = QString::from(doc.to_string().as_str());

        let changed_has = self.has_session != has_sess;
        let changed_sys = self.system_label.to_string() != sys_lbl;
        let changed_core = self.core_label.to_string() != core_lbl;
        let changed_tab = self.active_tab.to_string() != active_id;
        let changed_tool = self.active_tool.to_string() != active_tool_id;
        let changed_idx = self.active_tab_index != active_idx;
        let changed_rail = self.rail_cursor != rail_idx;
        let changed_view = self.view_json != doc_str;
        let c_disasm = self.disasm_rows_json != next_disasm;
        let c_mem = self.memory_rows_json != next_mem;
        let c_regs = self.registers_rows_json != next_regs;
        let c_stack = self.call_stack_rows_json != next_stack;
        let c_sprites = self.sprites_rows_json != next_sprites;
        let c_palettes = self.palettes_rows_json != next_palettes;
        let c_audio = self.audio_rows_json != next_audio;
        let c_dma = self.dma_rows_json != next_dma;
        let c_vectors = self.vectors_rows_json != next_vectors;
        let c_units = self.units_rows_json != next_units;
        let c_bps = self.breakpoints_rows_json != next_bps;
        let c_watches = self.watches_rows_json != next_watches;
        let c_freezes = self.freezes_rows_json != next_freezes;
        let c_labels = self.labels_rows_json != next_labels;
        let c_profile = self.profile_rows_json != next_profile;
        let c_cli = self.cli_rows_json != next_cli;
        let c_gfx_cmds = self.gfx_commands_rows_json != next_gfx_cmds;
        let c_trace = self.trace_rows_json != next_trace;
        let c_hw_events = self.hw_events_rows_json != next_hw_events;
        let c_mem_search = self.mem_search_rows_json != next_mem_search;
        let c_mmio = self.mmio_rows_json != next_mmio;
        let c_stack_health = self.stack_health_json != next_stack_health;
        let c_stack_threads = self.stack_threads_rows_json != next_stack_threads;
        let c_stack_events = self.stack_events_rows_json != next_stack_events;

        {
            let mut r = self.as_mut().rust_mut();
            r.last_doc = doc;
            r.last_mem_buf = collected.mem_buf;
            r.has_session = has_sess;
            r.system_label = QString::from(sys_lbl.as_str());
            r.core_label = QString::from(core_lbl.as_str());
            r.active_tab = QString::from(active_id.as_str());
            r.active_tool = QString::from(active_tool_id.as_str());
            r.active_tab_index = active_idx;
            r.rail_cursor = rail_idx;
            if changed_view {
                r.view_json = doc_str;
            }
            if c_disasm { r.disasm_rows_json = next_disasm; }
            if c_mem { r.memory_rows_json = next_mem; }
            if c_regs { r.registers_rows_json = next_regs; }
            if c_stack { r.call_stack_rows_json = next_stack; }
            if c_sprites { r.sprites_rows_json = next_sprites; }
            if c_palettes { r.palettes_rows_json = next_palettes; }
            if c_audio { r.audio_rows_json = next_audio; }
            if c_dma { r.dma_rows_json = next_dma; }
            if c_vectors { r.vectors_rows_json = next_vectors; }
            if c_units { r.units_rows_json = next_units; }
            if c_bps { r.breakpoints_rows_json = next_bps; }
            if c_watches { r.watches_rows_json = next_watches; }
            if c_freezes { r.freezes_rows_json = next_freezes; }
            if c_labels { r.labels_rows_json = next_labels; }
            if c_profile { r.profile_rows_json = next_profile; }
            if c_cli { r.cli_rows_json = next_cli; }
            if c_gfx_cmds { r.gfx_commands_rows_json = next_gfx_cmds; }
            if c_trace { r.trace_rows_json = next_trace; }
            if c_hw_events { r.hw_events_rows_json = next_hw_events; }
            if c_mem_search { r.mem_search_rows_json = next_mem_search; }
            if c_mmio { r.mmio_rows_json = next_mmio; }
            if c_stack_health { r.stack_health_json = next_stack_health; }
            if c_stack_threads { r.stack_threads_rows_json = next_stack_threads; }
            if c_stack_events { r.stack_events_rows_json = next_stack_events; }
        }
        if changed_has { self.as_mut().has_session_changed(); }
        if changed_sys { self.as_mut().system_label_changed(); }
        if changed_core { self.as_mut().core_label_changed(); }
        if changed_tab { self.as_mut().active_tab_changed(); }
        if changed_tool { self.as_mut().active_tool_changed(); }
        if changed_idx { self.as_mut().active_tab_index_changed(); }
        if changed_rail { self.as_mut().rail_cursor_changed(); }
        if c_disasm { self.as_mut().disasm_rows_json_changed(); }
        if c_mem { self.as_mut().memory_rows_json_changed(); }
        if c_regs { self.as_mut().registers_rows_json_changed(); }
        if c_stack { self.as_mut().call_stack_rows_json_changed(); }
        if c_sprites { self.as_mut().sprites_rows_json_changed(); }
        if c_palettes { self.as_mut().palettes_rows_json_changed(); }
        if c_audio { self.as_mut().audio_rows_json_changed(); }
        if c_dma { self.as_mut().dma_rows_json_changed(); }
        if c_vectors { self.as_mut().vectors_rows_json_changed(); }
        if c_units { self.as_mut().units_rows_json_changed(); }
        if c_bps { self.as_mut().breakpoints_rows_json_changed(); }
        if c_watches { self.as_mut().watches_rows_json_changed(); }
        if c_freezes { self.as_mut().freezes_rows_json_changed(); }
        if c_labels { self.as_mut().labels_rows_json_changed(); }
        if c_profile { self.as_mut().profile_rows_json_changed(); }
        if c_cli { self.as_mut().cli_rows_json_changed(); }
        if c_gfx_cmds { self.as_mut().gfx_commands_rows_json_changed(); }
        if c_trace { self.as_mut().trace_rows_json_changed(); }
        if c_hw_events { self.as_mut().hw_events_rows_json_changed(); }
        if c_mem_search { self.as_mut().mem_search_rows_json_changed(); }
        if c_mmio { self.as_mut().mmio_rows_json_changed(); }
        if c_stack_health { self.as_mut().stack_health_json_changed(); }
        if c_stack_threads { self.as_mut().stack_threads_rows_json_changed(); }
        if c_stack_events { self.as_mut().stack_events_rows_json_changed(); }
        if changed_view { self.as_mut().view_json_changed(); }
        self.as_mut().update_help();
    }

    pub fn select_tab(mut self: Pin<&mut Self>, id: &QString) {
        let next = id.to_string();
        if !next.is_empty() && self.state.active_tab != next {
            if next != "cli" {
                self.as_mut().set_cli_typing(false);
            }
            let tool = tool_for_tab(&next).to_owned();
            {
                let mut r = self.as_mut().rust_mut();
                r.state.active_tab = next.clone();
                r.state.tool_subtabs.insert(tool, next);
            }
            self.refresh();
        }
    }

    pub fn select_tool(mut self: Pin<&mut Self>, id: &QString) {
        let tool_id = id.to_string();
        let tools = self.last_doc.get("tools").and_then(Value::as_array).cloned().unwrap_or_default();
        let Some(group) = tools.iter().find(|g| g["id"].as_str() == Some(tool_id.as_str())) else {
            return;
        };
        let remembered = self.state.tool_subtabs.get(&tool_id).cloned();
        let sub_valid = remembered.as_ref().is_some_and(|r| {
            group["sub_tabs"].as_array().is_some_and(|arr| arr.iter().any(|s| s["id"].as_str() == Some(r.as_str())))
        });
        let next_tab = if sub_valid {
            remembered.unwrap()
        } else {
            group["default_tab"].as_str().unwrap_or(&tool_id).to_owned()
        };
        self.select_tab(&QString::from(next_tab.as_str()));
    }

    pub fn step_tab(mut self: Pin<&mut Self>, delta: i32) {
        let tools = self.last_doc.get("tools").and_then(Value::as_array).cloned().unwrap_or_default();
        if !tools.is_empty() {
            let cur_tool = tool_for_tab(&self.state.active_tab);
            let cur = tools.iter().position(|t| t["id"].as_str() == Some(cur_tool)).unwrap_or(0) as i32;
            let len = tools.len() as i32;
            let mut next = (cur + delta).rem_euclid(len);
            for _ in 0..len {
                if tools[next as usize]["supported"].as_bool().unwrap_or(false) {
                    break;
                }
                next = (next + if delta >= 0 { 1 } else { -1 }).rem_euclid(len);
            }
            if let Some(id) = tools.get(next as usize).and_then(|t| t["id"].as_str()) {
                self.select_tool(&QString::from(id));
                return;
            }
        }
        let tabs = self.last_doc.get("tabs").and_then(Value::as_array).cloned().unwrap_or_default();
        if tabs.is_empty() {
            return;
        }
        let cur = tabs.iter().position(|t| t["id"].as_str() == Some(self.state.active_tab.as_str())).unwrap_or(0) as i32;
        let next = (cur + delta).rem_euclid(tabs.len() as i32) as usize;
        if let Some(id) = tabs.get(next).and_then(|t| t["id"].as_str()) {
            self.select_tab(&QString::from(id));
        }
    }

    pub fn step_sub_tab(mut self: Pin<&mut Self>, delta: i32) {
        let subs = self.last_doc.get("subTabs").and_then(Value::as_array).cloned().unwrap_or_default();
        if subs.len() <= 1 {
            return;
        }
        let cur = subs.iter().position(|t| t["id"].as_str() == Some(self.state.active_tab.as_str())).unwrap_or(0) as i32;
        let len = subs.len() as i32;
        let next = (cur + delta).rem_euclid(len) as usize;
        if let Some(id) = subs.get(next).and_then(|t| t["id"].as_str()) {
            self.select_tab(&QString::from(id));
        }
    }
}
