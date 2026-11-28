//! `DebugWorkbenchModel`: Qt QObject bridging dynamic Core Debug, `image://debug/`, `DianashShell`, and Telemetry.

use crate::debug_pictures::{self, Buffers, DebugImageSource};
use crate::debug_workbench::{
    collect_view, collect_workbench, dispatch_run_op, parse_addr, probe_gfx_command, probe_palette, probe_sprite, probe_tile_at,
    probe_tilemap_at, watch_probe, CliEntry, LiveDebugSource, WorkbenchState, MEMORY_PAGE_BYTES,
};
use crate::help::pair_of;
use crate::pictures::Shown;
use core::pin::Pin;
use cxx_qt::casting::Upcast;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_crystal_client::service_flags::READ_ONLY;
use emusen_crystal_client::shapes::SessionId;
use emusen_crystal_client::Runtime;
use emusen_kit_core::input::UiButton;
use emusen_platform_client::dianash::{DianashConfig, DianashShell};
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("emusen-qt-models/src/session_model.cxxqt.h");
        type SessionModel = crate::session_model::qobject::SessionModel;
        include!("emusen-qt-models/src/sys_telemetry.cxxqt.h");
        type SysTelemetryModel = crate::sys_telemetry::qobject::SysTelemetryModel;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary", READ, WRITE = set_platform_library, NOTIFY)]
        #[qproperty(*mut SessionModel, session)]
        #[qproperty(*mut SysTelemetryModel, telemetry)]
        #[qproperty(bool, open, READ, WRITE = set_open, NOTIFY)]
        #[qproperty(bool, auto_refresh, cxx_name = "autoRefresh", READ, WRITE = set_auto_refresh, NOTIFY)]
        #[qproperty(QString, active_tab, cxx_name = "activeTab", READ, WRITE = set_active_tab, NOTIFY)]
        #[qproperty(i32, active_tab_index, cxx_name = "activeTabIndex", READ, NOTIFY)]
        #[qproperty(bool, has_session, cxx_name = "hasSession", READ, NOTIFY)]
        #[qproperty(QString, system_label, cxx_name = "systemLabel", READ, NOTIFY)]
        #[qproperty(QString, core_label, cxx_name = "coreLabel", READ, NOTIFY)]
        #[qproperty(QString, view_json, cxx_name = "viewJson", READ, NOTIFY)]
        #[qproperty(QString, empty_object_json, cxx_name = "emptyObjectJson", READ, CONSTANT)]
        #[qproperty(QString, footer_help, cxx_name = "footerHelp", READ, NOTIFY)]
        #[qproperty(QString, action_lines, cxx_name = "actionLines", READ, CONSTANT)]
        #[qproperty(QString, typing_action_lines, cxx_name = "typingActionLines", READ, CONSTANT)]
        #[qproperty(QString, cli_output, cxx_name = "cliOutput", READ, NOTIFY)]
        #[qproperty(bool, cli_typing, cxx_name = "cliTyping", READ, WRITE = set_cli_typing, NOTIFY)]
        #[qproperty(QString, problem, READ, NOTIFY)]
        type DebugWorkbenchModel = super::DebugWorkbenchRust;

        #[cxx_name = "setPlatformLibrary"]
        fn set_platform_library(self: Pin<&mut DebugWorkbenchModel>, path: QString);

        #[cxx_name = "setOpen"]
        fn set_open(self: Pin<&mut DebugWorkbenchModel>, open: bool);

        #[cxx_name = "setAutoRefresh"]
        fn set_auto_refresh(self: Pin<&mut DebugWorkbenchModel>, auto_refresh: bool);

        #[cxx_name = "setActiveTab"]
        fn set_active_tab(self: Pin<&mut DebugWorkbenchModel>, tab: QString);

        #[cxx_name = "setCliTyping"]
        fn set_cli_typing(self: Pin<&mut DebugWorkbenchModel>, typing: bool);

        #[qinvokable]
        fn refresh(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "selectTab"]
        fn select_tab(self: Pin<&mut DebugWorkbenchModel>, id: &QString);

        #[qinvokable]
        #[cxx_name = "stepTab"]
        fn step_tab(self: Pin<&mut DebugWorkbenchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "selectSpace"]
        fn select_space(self: Pin<&mut DebugWorkbenchModel>, name: &QString);

        #[qinvokable]
        #[cxx_name = "seekMemory"]
        fn seek_memory(self: Pin<&mut DebugWorkbenchModel>, addr_hex: &QString);

        #[qinvokable]
        #[cxx_name = "stepMemoryPage"]
        fn step_memory_page(self: Pin<&mut DebugWorkbenchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "selectMemoryCursor"]
        fn select_memory_cursor(self: Pin<&mut DebugWorkbenchModel>, offset: i32);

        #[qinvokable]
        #[cxx_name = "writeMemory"]
        fn write_memory(self: Pin<&mut DebugWorkbenchModel>, addr_hex: &QString, value_hex: &QString, width: i32);

        #[qinvokable]
        #[cxx_name = "selectCpu"]
        fn select_cpu(self: Pin<&mut DebugWorkbenchModel>, cpu: i32);

        #[qinvokable]
        #[cxx_name = "stepDisasm"]
        fn step_disasm(self: Pin<&mut DebugWorkbenchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "setRegister"]
        fn set_register(self: Pin<&mut DebugWorkbenchModel>, name: &QString, value_hex: &QString);

        #[qinvokable]
        #[cxx_name = "runControl"]
        fn run_control(self: Pin<&mut DebugWorkbenchModel>, op: &QString);

        #[qinvokable]
        #[cxx_name = "toggleBreakpoint"]
        fn toggle_breakpoint(self: Pin<&mut DebugWorkbenchModel>, addr_hex: &QString);

        #[qinvokable]
        #[cxx_name = "addWatch"]
        fn add_watch(self: Pin<&mut DebugWorkbenchModel>, space: &QString, addr_hex: &QString, length: i32);

        #[qinvokable]
        #[cxx_name = "removeWatch"]
        fn remove_watch(self: Pin<&mut DebugWorkbenchModel>, id: i32);

        #[qinvokable]
        #[cxx_name = "setTileBpp"]
        fn set_tile_bpp(self: Pin<&mut DebugWorkbenchModel>, bpp: i32);

        #[qinvokable]
        #[cxx_name = "probeTile"]
        fn probe_tile(self: Pin<&mut DebugWorkbenchModel>, col: i32, row: i32);

        #[qinvokable]
        #[cxx_name = "probeTilemap"]
        fn probe_tilemap(self: Pin<&mut DebugWorkbenchModel>, col: i32, row: i32);

        #[qinvokable]
        #[cxx_name = "selectTilemapLayer"]
        fn select_tilemap_layer(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectGfxView"]
        fn select_gfx_view(self: Pin<&mut DebugWorkbenchModel>, id: &QString);

        #[qinvokable]
        #[cxx_name = "selectGfxCommand"]
        fn select_gfx_command(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectSprite"]
        fn select_sprite(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectPalette"]
        fn select_palette(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "jumpToObjectMemory"]
        fn jump_to_object_memory(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "jumpToObjectAltMemory"]
        fn jump_to_object_alt_memory(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "watchObjectAddress"]
        fn watch_object_address(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "toggleChannelMute"]
        fn toggle_channel_mute(self: Pin<&mut DebugWorkbenchModel>, channel: i32);

        #[qinvokable]
        #[cxx_name = "runCli"]
        fn run_cli(self: Pin<&mut DebugWorkbenchModel>, line: &QString);

        #[qinvokable]
        #[cxx_name = "finishCliTyping"]
        fn finish_cli_typing(self: Pin<&mut DebugWorkbenchModel>, kept: bool, text: &QString);

        #[qinvokable]
        #[cxx_name = "handleKey"]
        fn handle_key(self: Pin<&mut DebugWorkbenchModel>, key: i32, modifiers: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "handleAction"]
        fn handle_action(self: Pin<&mut DebugWorkbenchModel>, key: &QString);

        #[qinvokable]
        #[cxx_name = "clearProblem"]
        fn clear_problem(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "clearSessionIf"]
        fn clear_session_if(self: Pin<&mut DebugWorkbenchModel>, ptr_hex: &QString);

        #[qinvokable]
        #[cxx_name = "clearTelemetryIf"]
        fn clear_telemetry_if(self: Pin<&mut DebugWorkbenchModel>, ptr_hex: &QString);

        #[qsignal]
        #[cxx_name = "backRequested"]
        fn back_requested(self: Pin<&mut DebugWorkbenchModel>);

        #[qsignal]
        #[cxx_name = "fullViewRequested"]
        fn full_view_requested(self: Pin<&mut DebugWorkbenchModel>);

        #[qsignal]
        #[cxx_name = "dockCloseRequested"]
        fn dock_close_requested(self: Pin<&mut DebugWorkbenchModel>);
    }

    impl cxx_qt::Initialize for DebugWorkbenchModel {}
    impl cxx_qt::Threading for DebugWorkbenchModel {}
}

pub struct DebugWorkbenchRust {
    platform_library: QString,
    session: *mut qobject::SessionModel,
    telemetry: *mut qobject::SysTelemetryModel,
    open: bool,
    auto_refresh: bool,
    active_tab: QString,
    active_tab_index: i32,
    has_session: bool,
    system_label: QString,
    core_label: QString,
    view_json: QString,
    empty_object_json: QString,
    footer_help: QString,
    action_lines: QString,
    typing_action_lines: QString,
    cli_output: QString,
    cli_typing: bool,
    problem: QString,
    state: WorkbenchState,
    buffers: Buffers,
    shown: Shown,
    served: bool,
    shell: Option<DianashShell>,
    shell_path: String,
    last_doc: Value,
}

fn help_row(button: UiButton, label: &str) -> Value {
    json!({
        "button": button.index() as i32,
        "label": label,
        "pair": pair_of(button).map_or(-1, |b| b.index() as i32),
    })
}

fn build_footer_help() -> String {
    let entries = vec![
        help_row(UiButton::Accept, "Inspect / Pin"),
        help_row(UiButton::Back, "Back"),
        help_row(UiButton::Screensaver, "View in Mem"),
        help_row(UiButton::Search, "Watch Addr"),
        help_row(UiButton::PageUp, "Panels"),
    ];
    Value::Array(entries).to_string()
}

impl Default for DebugWorkbenchRust {
    fn default() -> Self {
        let mut state = WorkbenchState::default();
        let (doc, _) = collect_view(None, &mut state, false, false);
        DebugWorkbenchRust {
            platform_library: QString::default(),
            session: std::ptr::null_mut(),
            telemetry: std::ptr::null_mut(),
            open: false,
            auto_refresh: false,
            active_tab: QString::from(state.active_tab.as_str()),
            active_tab_index: 0,
            has_session: false,
            system_label: QString::default(),
            core_label: QString::default(),
            view_json: QString::from(doc.to_string().as_str()),
            empty_object_json: QString::from("{}"),
            footer_help: QString::from(build_footer_help().as_str()),
            action_lines: QString::from("previous PageUp\nnext PageDown\ninspect Search\nmemory Screensaver\n"),
            typing_action_lines: QString::from("space Search\ndone Screensaver\n"),
            cli_output: QString::default(),
            cli_typing: false,
            problem: QString::default(),
            state,
            buffers: Arc::new(Mutex::new(HashMap::new())),
            shown: Arc::new(Mutex::new(None)),
            served: false,
            shell: None,
            shell_path: String::new(),
            last_doc: doc,
        }
    }
}

impl cxx_qt::Initialize for qobject::DebugWorkbenchModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().attach_peer_guards(true);
        self.as_mut().attach_peer_guards(false);
        self.as_mut()
            .on_session_changed(|mut m| {
                m.as_mut().attach_peer_guards(true);
                m.refresh();
            })
            .release();
        self.as_mut().on_telemetry_changed(|m| m.attach_peer_guards(false)).release();
        self.as_mut()
            .on_open_changed(|m| {
                if *m.open() {
                    m.refresh();
                }
            })
            .release();
    }
}

impl qobject::DebugWorkbenchModel {
    fn attach_peer_guards(self: Pin<&mut Self>, is_session: bool) {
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

    pub fn clear_problem(mut self: Pin<&mut Self>) {
        self.as_mut().set_problem_text("");
    }
    fn active_runtime_session(&self) -> (Option<(Runtime, SessionId)>, bool) {
        let Some(sess_ptr) = (unsafe { self.session.as_ref() }) else { return (None, false) };
        let shown = sess_ptr.shown_handle();
        let pair = shown.lock().unwrap_or_else(PoisonError::into_inner).clone();
        (pair, *sess_ptr.paused())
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

    fn set_problem_text(mut self: Pin<&mut Self>, msg: &str) {
        let next = QString::from(msg);
        if self.problem != next {
            self.as_mut().rust_mut().problem = next;
            self.as_mut().problem_changed();
        }
    }

    fn ensure_shell(mut self: Pin<&mut Self>) -> bool {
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

    fn set_platform_library(mut self: Pin<&mut Self>, path: QString) {
        if self.platform_library != path {
            self.as_mut().rust_mut().platform_library = path;
            self.as_mut().rust_mut().shell = None;
            self.as_mut().rust_mut().shell_path.clear();
            self.as_mut().platform_library_changed();
            self.refresh();
        }
    }

    fn set_open(mut self: Pin<&mut Self>, open: bool) {
        if self.open != open {
            self.as_mut().rust_mut().open = open;
            self.as_mut().open_changed();
        }
    }

    fn set_auto_refresh(mut self: Pin<&mut Self>, auto_refresh: bool) {
        if self.auto_refresh != auto_refresh {
            self.as_mut().rust_mut().auto_refresh = auto_refresh;
            self.as_mut().auto_refresh_changed();
            self.refresh();
        }
    }

    fn set_active_tab(self: Pin<&mut Self>, tab: QString) {
        self.select_tab(&tab);
    }

    pub fn set_cli_typing(mut self: Pin<&mut Self>, typing: bool) {
        if self.cli_typing != typing {
            self.as_mut().rust_mut().cli_typing = typing;
            self.as_mut().cli_typing_changed();
        }
    }

    pub fn finish_cli_typing(mut self: Pin<&mut Self>, kept: bool, text: &QString) {
        self.as_mut().set_cli_typing(false);
        if kept && !text.is_empty() {
            self.run_cli(text);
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
        let doc = collected.doc;
        {
            let mut guard = self.buffers.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(buf) = collected.tile_atlas {
                guard.insert("tile_atlas".to_owned(), buf);
            } else {
                guard.remove("tile_atlas");
            }
            if let Some(buf) = collected.gfx_image {
                guard.insert("gfx_view".to_owned(), buf);
            } else {
                guard.remove("gfx_view");
            }
        }
        let has_sess = doc["hasSession"].as_bool().unwrap_or(false);
        let sys_lbl = doc["system"].as_str().unwrap_or("").to_owned();
        let core_lbl = doc["engine"].as_str().unwrap_or("").to_owned();
        let active_id = doc["activeTab"].as_str().unwrap_or("telemetry").to_owned();
        let active_idx = doc["tabs"]
            .as_array()
            .and_then(|arr| arr.iter().position(|t| t["id"].as_str() == Some(active_id.as_str())))
            .unwrap_or(0) as i32;
        let doc_str = doc.to_string();
        let changed_has = self.has_session != has_sess;
        let changed_sys = self.system_label.to_string() != sys_lbl;
        let changed_core = self.core_label.to_string() != core_lbl;
        let changed_tab = self.active_tab.to_string() != active_id;
        let changed_idx = self.active_tab_index != active_idx;
        {
            let mut r = self.as_mut().rust_mut();
            r.last_doc = doc;
            r.has_session = has_sess;
            r.system_label = QString::from(sys_lbl.as_str());
            r.core_label = QString::from(core_lbl.as_str());
            r.active_tab = QString::from(active_id.as_str());
            r.active_tab_index = active_idx;
            r.view_json = QString::from(doc_str.as_str());
        }
        if changed_has {
            self.as_mut().has_session_changed();
        }
        if changed_sys {
            self.as_mut().system_label_changed();
        }
        if changed_core {
            self.as_mut().core_label_changed();
        }
        if changed_tab {
            self.as_mut().active_tab_changed();
        }
        if changed_idx {
            self.as_mut().active_tab_index_changed();
        }
        self.as_mut().view_json_changed();
    }

    pub fn select_tab(mut self: Pin<&mut Self>, id: &QString) {
        let next = id.to_string();
        if !next.is_empty() && self.state.active_tab != next {
            if next != "cli" {
                self.as_mut().set_cli_typing(false);
            }
            self.as_mut().rust_mut().state.active_tab = next;
            self.refresh();
        }
    }

    pub fn step_tab(mut self: Pin<&mut Self>, delta: i32) {
        let tabs = self.last_doc.get("tabs").and_then(Value::as_array).cloned().unwrap_or_default();
        if tabs.is_empty() {
            return;
        }
        let cur = tabs.iter().position(|t| t["id"].as_str() == Some(self.state.active_tab.as_str())).unwrap_or(0) as i32;
        let next = (cur + delta).rem_euclid(tabs.len() as i32) as usize;
        if let Some(id) = tabs.get(next).and_then(|t| t["id"].as_str()) {
            if id != "cli" {
                self.as_mut().set_cli_typing(false);
            }
            self.as_mut().rust_mut().state.active_tab = id.to_owned();
            self.refresh();
        }
    }

    pub fn select_space(mut self: Pin<&mut Self>, name: &QString) {
        let next = name.to_string();
        if !next.is_empty() {
            self.as_mut().rust_mut().state.selected_space = next;
            self.as_mut().rust_mut().state.memory_addr = 0;
            self.as_mut().rust_mut().state.memory_cursor = 0;
            self.refresh();
        }
    }

    pub fn seek_memory(mut self: Pin<&mut Self>, addr_hex: &QString) {
        if let Some(addr) = parse_addr(&addr_hex.to_string()) {
            self.as_mut().rust_mut().state.memory_addr = addr & !0xF;
            self.as_mut().rust_mut().state.memory_cursor = (addr & 0xF) as usize;
            self.refresh();
        }
    }

    pub fn step_memory_page(mut self: Pin<&mut Self>, delta: i32) {
        let step = (MEMORY_PAGE_BYTES as i64) * i64::from(delta);
        let cur = i64::from(self.state.memory_addr);
        let next = (cur + step).max(0) as u32;
        self.as_mut().rust_mut().state.memory_addr = next;
        self.refresh();
    }

    pub fn select_memory_cursor(mut self: Pin<&mut Self>, offset: i32) {
        let clamped = (offset.max(0) as usize).min(MEMORY_PAGE_BYTES - 1);
        self.as_mut().rust_mut().state.memory_cursor = clamped;
        self.refresh();
    }

    fn apply_service_op<F>(mut self: Pin<&mut Self>, op: F)
    where
        F: FnOnce(&emusen_crystal_client::SessionService, SessionId) -> Result<(), String>,
    {
        let res = match self.active_runtime_session().0 {
            Some((rt, sid)) => match rt.session_service(sid, 0) {
                Ok(svc) => op(&svc, sid),
                Err(err) => Err(err.to_string()),
            },
            None => Err("No active emulation session.".to_owned()),
        };
        match res {
            Ok(()) => self.as_mut().set_problem_text(""),
            Err(err) => self.as_mut().set_problem_text(&err),
        }
        self.refresh();
    }

    pub fn write_memory(mut self: Pin<&mut Self>, addr_hex: &QString, value_hex: &QString, width: i32) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid hex address.");
            return;
        };
        let Some(val) = parse_addr(&value_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid hex value.");
            return;
        };
        let space = self.state.selected_space.clone();
        if space.is_empty() {
            self.as_mut().set_problem_text("No memory space selected.");
            return;
        }
        let w = match width {
            2 | 4 => width as usize,
            _ => 1,
        };
        let bytes = val.to_le_bytes();
        self.apply_service_op(|svc, sid| svc.space_write(sid, &space, addr, &bytes[..w]).map_err(|e| e.to_string()));
    }

    pub fn select_cpu(mut self: Pin<&mut Self>, cpu: i32) {
        if cpu >= 0 {
            self.as_mut().rust_mut().state.selected_cpu = cpu as u32;
            self.as_mut().rust_mut().state.disasm_addr = None;
            self.refresh();
        }
    }

    pub fn step_disasm(mut self: Pin<&mut Self>, delta: i32) {
        let base = self.state.disasm_addr.or_else(|| parse_addr(self.last_doc["pcHex"].as_str().unwrap_or("0"))).unwrap_or(0);
        let next = if delta < 0 { base.saturating_sub((-delta * 16) as u32) } else { base.saturating_add((delta * 16) as u32) };
        self.as_mut().rust_mut().state.disasm_addr = Some(next);
        self.refresh();
    }

    pub fn set_register(mut self: Pin<&mut Self>, name: &QString, value_hex: &QString) {
        let reg = name.to_string();
        if reg.trim().is_empty() {
            self.as_mut().set_problem_text("Register name required.");
            return;
        }
        let Some(val) = parse_addr(&value_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid hex register value.");
            return;
        };
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| svc.set_register(sid, cpu, &reg, u64::from(val)).map_err(|e| e.to_string()));
    }

    pub fn run_control(mut self: Pin<&mut Self>, op: &QString) {
        let op_str = op.to_string();
        if op_str == "pause" {
            if let Some(s) = unsafe { self.session.as_mut() } {
                unsafe { Pin::new_unchecked(s) }.pause();
            }
            self.refresh();
            return;
        }
        if op_str == "resume" {
            if let Some(s) = unsafe { self.session.as_mut() } {
                unsafe { Pin::new_unchecked(s) }.resume();
            }
            self.refresh();
            return;
        }
        match self.active_runtime_session().0 {
            Some((rt, sid)) => {
                if let Err(err) = dispatch_run_op(&rt, sid, &op_str, self.state.selected_cpu) {
                    self.as_mut().set_problem_text(&err);
                } else {
                    self.as_mut().set_problem_text("");
                }
            }
            None => self.as_mut().set_problem_text("No active emulation session."),
        }
        self.refresh();
    }

    pub fn toggle_breakpoint(mut self: Pin<&mut Self>, addr_hex: &QString) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid breakpoint hex address.");
            return;
        };
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| {
            let list = svc.bp_list(sid, cpu).map_err(|e| e.to_string())?;
            let existing = list["code"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|bp| bp["address"].as_u64() == Some(u64::from(addr)))
                .and_then(|bp| bp["id"].as_u64());
            if let Some(id) = existing {
                svc.bp_remove(sid, cpu, id as u32).map_err(|e| e.to_string())
            } else {
                svc.bp_add(sid, cpu, &json!({ "address": addr, "end": addr })).map(drop).map_err(|e| e.to_string())
            }
        });
    }

    pub fn add_watch(mut self: Pin<&mut Self>, space: &QString, addr_hex: &QString, length: i32) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid watch hex address.");
            return;
        };
        let sp = space.to_string();
        let target_space = if sp.trim().is_empty() { self.state.selected_space.clone() } else { sp };
        if target_space.is_empty() {
            self.as_mut().set_problem_text("No addressable memory space selected.");
            return;
        }
        self.apply_service_op(|svc, sid| {
            svc.watch_add(sid, &target_space, addr, length.max(1) as u32, emusen_crystal_client::consts::WATCH_WRITE)
                .map(drop)
                .map_err(|e| e.to_string())
        });
    }

    pub fn remove_watch(mut self: Pin<&mut Self>, id: i32) {
        if id < 0 {
            self.as_mut().set_problem_text("Invalid watch id.");
            return;
        }
        self.apply_service_op(|svc, sid| svc.watch_remove(sid, id as u32).map_err(|e| e.to_string()));
    }

    pub fn set_tile_bpp(mut self: Pin<&mut Self>, bpp: i32) {
        if matches!(bpp, 1 | 2 | 4 | 8) {
            self.as_mut().rust_mut().state.tile_bpp = bpp as u32;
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
            self.as_mut().rust_mut().state.selected_gfx_view = next;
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

    pub fn jump_to_object_memory(mut self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        if probe.space.is_empty() {
            self.as_mut().set_problem_text("No addressable memory space exposed for this object.");
            return;
        }
        self.as_mut().rust_mut().state.selected_space = probe.space;
        self.as_mut().rust_mut().state.memory_addr = probe.addr & !0xF;
        self.as_mut().rust_mut().state.memory_cursor = (probe.addr & 0xF) as usize;
        self.as_mut().rust_mut().state.active_tab = "memory".to_owned();
        self.as_mut().set_problem_text("");
        self.refresh();
    }

    pub fn jump_to_object_alt_memory(mut self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        if probe.alt_space.is_empty() {
            self.as_mut().set_problem_text("No tile memory space exposed for this sprite.");
            return;
        }
        self.as_mut().rust_mut().state.selected_space = probe.alt_space;
        self.as_mut().rust_mut().state.memory_addr = probe.alt_addr & !0xF;
        self.as_mut().rust_mut().state.memory_cursor = (probe.alt_addr & 0xF) as usize;
        self.as_mut().rust_mut().state.active_tab = "memory".to_owned();
        self.as_mut().set_problem_text("");
        self.refresh();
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

    pub fn handle_action(mut self: Pin<&mut Self>, key: &QString) {
        match key.to_string().as_str() {
            "previous" => self.as_mut().step_tab(-1),
            "next" => self.as_mut().step_tab(1),
            "memory" => self.as_mut().jump_to_object_memory(),
            "inspect" => self.as_mut().watch_object_address(),
            _ => {}
        }
    }

    pub fn handle_key(mut self: Pin<&mut Self>, key: i32, _modifiers: i32) -> bool {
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

        match key {
            KEY_PAGE_UP => {
                self.as_mut().step_tab(-1);
                true
            }
            KEY_PAGE_DOWN => {
                self.as_mut().step_tab(1);
                true
            }
            KEY_ESCAPE | KEY_BACKSPACE => {
                self.as_mut().back_requested();
                true
            }
            KEY_LEFT | KEY_RIGHT | KEY_UP | KEY_DOWN => {
                let (dx, dy) = match key {
                    KEY_LEFT => (-1i32, 0i32),
                    KEY_RIGHT => (1, 0),
                    KEY_UP => (0, -1),
                    _ => (0, 1),
                };
                match self.state.active_tab.as_str() {
                    "tiles" => {
                        let (cx, cy) = self.state.tile_cursor;
                        let cols = self.state.tile_cols.max(1);
                        let nc = (cx as i32 + dx).clamp(0, cols as i32 - 1);
                        let nr = (cy as i32 + dy).max(0);
                        self.as_mut().probe_tile(nc, nr);
                        true
                    }
                    "tilemaps" => {
                        let (cx, cy) = self.state.tilemap_cursor;
                        let nc = (cx as i32 + dx).clamp(0, self.state.tilemap_cols as i32 - 1);
                        let nr = (cy as i32 + dy).clamp(0, self.state.tilemap_rows as i32 - 1);
                        self.as_mut().probe_tilemap(nc, nr);
                        true
                    }
                    "sprites" => {
                        let len = self.last_doc["sprites"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.sprite_cursor as i32 + dy + dx).clamp(0, len as i32 - 1);
                            self.as_mut().select_sprite(next);
                        }
                        true
                    }
                    "palettes" => {
                        let len = self.last_doc["palettes"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.palette_cursor as i32 + dy + dx).clamp(0, len as i32 - 1);
                            self.as_mut().select_palette(next);
                        }
                        true
                    }
                    "memory" => {
                        let next = (self.state.memory_cursor as i32 + dx + dy * 16).clamp(0, (MEMORY_PAGE_BYTES - 1) as i32);
                        self.as_mut().select_memory_cursor(next);
                        true
                    }
                    "audio" => {
                        let len = self.last_doc["audioChannels"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.audio_cursor as i32 + dy + dx).clamp(0, len as i32 - 1) as usize;
                            if next != self.state.audio_cursor {
                                self.as_mut().rust_mut().state.audio_cursor = next;
                                self.refresh();
                            }
                        }
                        true
                    }
                    _ => false,
                }
            }
            KEY_RETURN | KEY_ENTER => {
                match self.state.active_tab.as_str() {
                    "tiles" => {
                        let (cx, cy) = self.state.tile_cursor;
                        self.as_mut().probe_tile(cx as i32, cy as i32);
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
                }
            }
            _ => false,
        }
    }
}
