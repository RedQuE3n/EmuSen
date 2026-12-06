//! CPU, memory, breakpoint, watch, freeze, label, and run-control operations for `DebugWorkbenchModel`.

use super::qobject;
use crate::debug_workbench::{
    dispatch_diag_op, dispatch_run_op, parse_addr, parse_hex_u64, probe_disasm_at, probe_memory_at, probe_register_at,
    LiveDebugSource, MEMORY_PAGE_BYTES,
};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use emusen_crystal_client::service_flags::READ_ONLY;
use emusen_crystal_client::shapes::SessionId;
use serde_json::{json, Value};

impl qobject::DebugWorkbenchModel {
    pub fn select_space(mut self: Pin<&mut Self>, name: &QString) {
        let next = name.to_string();
        if !next.is_empty() {
            let rearm_heatmap = self.state.mem_heatmap_enabled;
            {
                let mut r = self.as_mut().rust_mut();
                r.state.selected_space = next.clone();
                r.state.memory_addr = 0;
                r.state.memory_cursor = 0;
                r.state.mem_search_matches.clear();
                r.state.mem_search_total = 0;
                r.state.mem_search_truncated = false;
                r.state.mem_search_cursor = 0;
            }
            if rearm_heatmap {
                self.as_mut().apply_service_op(|svc, sid| svc.counters_arm(sid, &next, None).map_err(|e| e.to_string()));
            } else {
                self.as_mut().refresh();
            }
            self.as_mut().sync_memory_probe();
        }
    }

    pub(super) fn sync_memory_probe(mut self: Pin<&mut Self>) {
        let mem = self.last_mem_buf.clone();
        let off = self.state.memory_cursor;
        let pair = self.active_runtime_session().0;
        let mut st = self.state.clone();
        match pair {
            Some((rt, sid)) => {
                if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    probe_memory_at(Some(&src), &mut st, &mem, off);
                } else {
                    probe_memory_at(None, &mut st, &mem, off);
                }
            }
            None => probe_memory_at(None, &mut st, &mem, off),
        }
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn seek_memory(mut self: Pin<&mut Self>, addr_hex: &QString) {
        if let Some(addr) = parse_addr(&addr_hex.to_string()) {
            {
                let mut r = self.as_mut().rust_mut();
                r.state.memory_addr = addr & !0xF;
                r.state.memory_cursor = (addr & 0xF) as usize;
            }
            self.as_mut().refresh();
            self.as_mut().sync_memory_probe();
        }
    }

    pub fn step_memory_page(mut self: Pin<&mut Self>, delta: i32) {
        let step = (MEMORY_PAGE_BYTES as i64) * i64::from(delta);
        let cur = i64::from(self.state.memory_addr);
        let next = (cur + step).max(0) as u32;
        self.as_mut().rust_mut().state.memory_addr = next;
        self.as_mut().refresh();
        self.as_mut().sync_memory_probe();
    }

    pub fn select_memory_cursor(mut self: Pin<&mut Self>, offset: i32) {
        let clamped = (offset.max(0) as usize).min(MEMORY_PAGE_BYTES - 1);
        self.as_mut().rust_mut().state.memory_cursor = clamped;
        self.as_mut().sync_memory_probe();
    }

    pub(super) fn apply_service_op<F>(mut self: Pin<&mut Self>, op: F)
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
        let big = self.last_doc["byteOrder"].as_str().is_some_and(|s| s.eq_ignore_ascii_case("big"));
        let bytes = if big {
            match w {
                2 => {
                    let b = (val as u16).to_be_bytes();
                    [b[0], b[1], 0, 0]
                }
                4 => val.to_be_bytes(),
                _ => [val as u8, 0, 0, 0],
            }
        } else {
            val.to_le_bytes()
        };
        self.apply_service_op(|svc, sid| svc.space_write(sid, &space, addr, &bytes[..w]).map_err(|e| e.to_string()));
    }

    pub fn select_cpu(mut self: Pin<&mut Self>, cpu: i32) {
        if cpu >= 0 {
            {
                let mut r = self.as_mut().rust_mut();
                r.state.selected_cpu = cpu as u32;
                r.state.disasm_addr = None;
                r.state.disasm_cursor = 0;
            }
            self.refresh();
        }
    }

    pub fn select_disasm_row(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let disasm = self.last_doc["disasm"].as_array().cloned().unwrap_or_default();
        let code_space = self.active_code_space();
        let pair = self.active_runtime_session().0;
        let mut st = self.state.clone();
        st.cpu_sub_pane = 0;
        match pair {
            Some((rt, sid)) => {
                if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    probe_disasm_at(Some(&src), &mut st, &disasm, &code_space, index as usize);
                } else {
                    probe_disasm_at(None, &mut st, &disasm, &code_space, index as usize);
                }
            }
            None => probe_disasm_at(None, &mut st, &disasm, &code_space, index as usize),
        }
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn step_disasm(mut self: Pin<&mut Self>, delta: i32) {
        let base = self.state.disasm_addr.or_else(|| parse_addr(self.last_doc["pcHex"].as_str().unwrap_or("0"))).unwrap_or(0);
        let next = if delta < 0 { base.saturating_sub((-delta * 16) as u32) } else { base.saturating_add((delta * 16) as u32) };
        self.as_mut().rust_mut().state.disasm_addr = Some(next);
        self.refresh();
    }

    pub fn go_to_pc(mut self: Pin<&mut Self>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.state.disasm_addr = None;
            r.state.disasm_cursor = 0;
        }
        self.refresh();
    }

    pub fn set_register(mut self: Pin<&mut Self>, name: &QString, value_hex: &QString) {
        if !self.last_doc["writableRegisters"].as_bool().unwrap_or(false) {
            self.as_mut().set_problem_text("Active core exposes read-only registers.");
            return;
        }
        let reg = name.to_string();
        if reg.trim().is_empty() {
            self.as_mut().set_problem_text("Register name required.");
            return;
        }
        let Some(val) = parse_hex_u64(&value_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid hex register value.");
            return;
        };
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| svc.set_register(sid, cpu, &reg, val).map_err(|e| e.to_string()));
    }

    pub fn run_control(mut self: Pin<&mut Self>, op: &QString) {
        let op_str = op.to_string();
        if op_str == "pause" {
            if let Some(s) = unsafe { self.session.as_ref() } {
                let _ = s.qt_thread().queue(|s| s.pause());
            } else {
                self.refresh();
            }
            return;
        }
        if op_str == "resume" {
            if let Some((rt, sid)) = self.active_runtime_session().0 {
                let _ = dispatch_run_op(&rt, sid, "resume", self.state.selected_cpu);
            }
            if let Some(s) = unsafe { self.session.as_ref() } {
                let _ = s.qt_thread().queue(|s| s.resume());
            } else {
                self.refresh();
            }
            return;
        }
        let (pair, paused) = self.active_runtime_session();
        let mut stepped_async = false;
        match pair {
            Some((rt, sid)) => {
                if let Err(err) = dispatch_run_op(&rt, sid, &op_str, self.state.selected_cpu) {
                    self.as_mut().set_problem_text(&err);
                } else {
                    self.as_mut().set_problem_text("");
                    // Wake paused frame thread to run one step frame and emit `debugStepped` -> `refresh()`.
                    if paused {
                        if let Some(s) = unsafe { self.session.as_ref() } {
                            stepped_async = s.request_debug_step();
                        }
                    }
                }
            }
            None => self.as_mut().set_problem_text("No active emulation session."),
        }
        if !stepped_async {
            self.refresh();
        }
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

    pub fn toggle_breakpoint_enabled(mut self: Pin<&mut Self>, id: i32, enabled: bool) {
        if id < 0 {
            return;
        }
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| svc.bp_set_enabled(sid, cpu, id as u32, enabled).map_err(|e| e.to_string()));
    }

    pub fn remove_breakpoint(self: Pin<&mut Self>, id: i32) {
        if id < 0 {
            return;
        }
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| svc.bp_remove(sid, cpu, id as u32).map_err(|e| e.to_string()));
    }

    pub fn add_data_breakpoint(mut self: Pin<&mut Self>, space: &QString, addr_hex: &QString, kind: &QString) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid data breakpoint hex address.");
            return;
        };
        let sp = space.to_string();
        let target_space = if sp.trim().is_empty() { self.state.selected_space.clone() } else { sp };
        if target_space.is_empty() {
            self.as_mut().set_problem_text("No memory space selected.");
            return;
        }
        let kind_str = kind.to_string();
        let mode = if kind_str.is_empty() { "write" } else { kind_str.as_str() };
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| {
            svc.bp_add_data(sid, cpu, &json!({ "space": target_space, "address": addr, "end": addr, "kind": mode }))
                .map(drop)
                .map_err(|e| e.to_string())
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

    pub fn add_freeze(mut self: Pin<&mut Self>, space: &QString, addr_hex: &QString, value_hex: &QString) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid freeze hex address.");
            return;
        };
        let Some(val) = parse_addr(&value_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid freeze hex value.");
            return;
        };
        let sp = space.to_string();
        let target_space = if sp.trim().is_empty() { self.state.selected_space.clone() } else { sp };
        if target_space.is_empty() {
            self.as_mut().set_problem_text("No memory space selected.");
            return;
        }
        let big_endian = self.last_doc["byteOrder"].as_str() == Some("big");
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            use crate::debug_workbench::DebugSource;
            if val <= 0xFF {
                src.freeze_add(&target_space, addr, val).map(drop)
            } else {
                let width = if val <= 0xFFFF { 2 } else { 4 };
                src.freeze_add_wide(&target_space, addr, u64::from(val), width, big_endian).map(drop)
            }
        });
    }

    pub fn remove_freeze(mut self: Pin<&mut Self>, id: i32) {
        if id < 0 {
            return;
        }
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            use crate::debug_workbench::DebugSource;
            src.freeze_remove(id as u32)
        });
    }

    pub fn add_label(mut self: Pin<&mut Self>, addr_hex: &QString, name: &QString, comment: &QString) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid label hex address.");
            return;
        };
        let label_name = name.to_string();
        let trimmed = label_name.trim();
        if trimmed.is_empty() {
            self.as_mut().set_problem_text("Label name cannot be empty.");
            return;
        }
        let comment_str = comment.to_string();
        let comment_opt = (!comment_str.trim().is_empty()).then_some(comment_str.trim());
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            use crate::debug_workbench::DebugSource;
            src.label_add(addr, trimmed, comment_opt)
        });
    }

    pub fn remove_label(self: Pin<&mut Self>, name: &QString, addr_hex: &QString) {
        let label_name = name.to_string();
        let name_opt = (!label_name.trim().is_empty()).then_some(label_name.trim());
        let addr = parse_addr(&addr_hex.to_string()).unwrap_or(0);
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            use crate::debug_workbench::DebugSource;
            src.label_remove(name_opt, addr)
        });
    }

    pub fn freeze_object_address(mut self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        if probe.space.is_empty() {
            self.as_mut().set_problem_text("No addressable space to freeze.");
            return;
        }
        let mut cur_val = 0u8;
        if let Some((rt, sid)) = self.active_runtime_session().0 {
            if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                let mut b = [0u8; 1];
                if svc.space_read(sid, &probe.space, probe.addr, &mut b).is_ok() {
                    cur_val = b[0];
                }
            }
        }
        let sp = QString::from(probe.space.as_str());
        let addr_q = QString::from(format!("{:X}", probe.addr).as_str());
        let val_q = QString::from(format!("{cur_val:02X}").as_str());
        self.add_freeze(&sp, &addr_q, &val_q);
    }

    pub fn diag_op(self: Pin<&mut Self>, kind: &QString, action: &QString) {
        let k = kind.to_string();
        let a = action.to_string();
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| dispatch_diag_op(svc, sid, cpu, &k, &a));
    }

    pub fn cycle_disasm_hint(mut self: Pin<&mut Self>) {
        let hints: Vec<String> = self.last_doc["disasmHints"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();
        if hints.len() <= 1 {
            return;
        }
        let cur = hints.iter().position(|h| h.eq_ignore_ascii_case(&self.state.disasm_hint)).unwrap_or(0);
        let next = hints[(cur + 1) % hints.len()].clone();
        self.as_mut().rust_mut().state.disasm_hint = next;
        self.refresh();
    }

    pub fn select_disasm_hint(mut self: Pin<&mut Self>, hint: &QString) {
        let next = hint.to_string();
        if !next.is_empty() {
            self.as_mut().rust_mut().state.disasm_hint = next;
            self.refresh();
        }
    }

    pub fn select_register(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let regs = self.last_doc["registers"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        st.cpu_sub_pane = 1;
        probe_register_at(&mut st, &regs, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn open_register_write(mut self: Pin<&mut Self>, index: i32) {
        if !self.last_doc["writableRegisters"].as_bool().unwrap_or(false) {
            self.as_mut().set_problem_text("Active core exposes read-only registers.");
            return;
        }
        let regs = self.last_doc["registers"].as_array().cloned().unwrap_or_default();
        let idx = if index < 0 { self.state.reg_cursor } else { index as usize };
        let Some(r) = regs.get(idx) else { return };
        let name = r.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
        let cur_hex = r.get("valueHex").and_then(Value::as_str).unwrap_or("").to_owned();
        if name.is_empty() {
            return;
        }
        self.as_mut().rust_mut().state.cpu_sub_pane = 1;
        self.as_mut().rust_mut().state.reg_cursor = idx;
        self.as_mut().rust_mut().hex_pad_reg_name = name;
        self.open_hex_pad(&QString::from("regWrite"), &QString::from(cur_hex.as_str()));
    }

    pub(super) fn toggle_pause_resume(self: Pin<&mut Self>) {
        let paused = self.last_doc["paused"].as_bool().unwrap_or(false);
        let op = if paused { "resume" } else { "pause" };
        self.run_control(&QString::from(op));
    }

    pub(super) fn context_single_step(self: Pin<&mut Self>) {
        let op = match self.state.active_tab.as_str() {
            "cpu" | "breakpoints" | "profile" => "step",
            _ => "stepFrame",
        };
        self.run_control(&QString::from(op));
    }
}
