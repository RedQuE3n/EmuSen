//! Trace, CDL, hardware events, memory search, MMIO, and inspector actions for `DebugWorkbenchModel`.

use super::qobject;
use crate::debug_workbench::{
    build_debug_artifact_path, compute_mmio_field_toggle, format_search_matches, probe_hw_event_at,
    probe_hw_event_near, probe_mmio_reg, probe_trace_at, MEM_SEARCH_KINDS,
};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_crystal_client::service_flags::READ_ONLY;
use serde_json::{json, Value};

impl qobject::DebugWorkbenchModel {
    fn debug_artifact_path(&self, name: &str, ext: &str) -> String {
        build_debug_artifact_path(&self.platform_library.to_string(), &self.system_label.to_string(), name, ext)
    }

    pub fn trace_toggle_arm(self: Pin<&mut Self>) {
        let armed = self.last_doc["trace"]["armed"].as_bool().unwrap_or(false);
        let cpu = self.state.selected_cpu;
        let cond = self.state.trace_condition.clone();
        self.apply_service_op(|svc, sid| {
            if armed {
                svc.trace_disarm(sid).map_err(|e| e.to_string())
            } else {
                let cond_opt = (!cond.trim().is_empty()).then_some(cond.as_str());
                svc.trace_arm(sid, &[cpu], Some(4096), cond_opt, true, true).map_err(|e| e.to_string())
            }
        });
    }

    pub fn trace_clear(self: Pin<&mut Self>) {
        self.apply_service_op(|svc, sid| svc.trace_clear(sid).map_err(|e| e.to_string()));
    }

    pub fn trace_set_condition(mut self: Pin<&mut Self>, expr: &QString) {
        let cond = expr.to_string().trim().to_owned();
        self.as_mut().rust_mut().state.trace_condition = cond.clone();
        let armed = self.last_doc["trace"]["armed"].as_bool().unwrap_or(false);
        if armed {
            let cpu = self.state.selected_cpu;
            self.apply_service_op(|svc, sid| {
                let cond_opt = (!cond.is_empty()).then_some(cond.as_str());
                svc.trace_arm(sid, &[cpu], Some(4096), cond_opt, true, true).map_err(|e| e.to_string())
            });
        } else {
            self.refresh();
        }
    }

    pub fn trace_toggle_stream(mut self: Pin<&mut Self>) {
        let streaming = self.last_doc["trace"]["streaming"].as_bool().unwrap_or(false);
        let path = if streaming { None } else { Some(self.debug_artifact_path("stream", "trace")) };
        if let Some(ref p) = path {
            self.as_mut().rust_mut().state.trace_stream_path = p.clone();
        }
        self.apply_service_op(|svc, sid| svc.trace_stream(sid, path.as_deref()).map_err(|e| e.to_string()));
    }

    pub fn trace_export(mut self: Pin<&mut Self>) {
        let path = self.debug_artifact_path("export", "trace");
        self.as_mut().rust_mut().state.trace_last_export = path.clone();
        self.apply_service_op(|svc, sid| svc.trace_export(sid, &path, None).map(drop).map_err(|e| e.to_string()));
    }

    pub fn select_trace_row(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let rows = self.last_doc["trace"]["rows"].as_array().cloned().unwrap_or_default();
        let cs = self.active_code_space();
        let mut st = self.state.clone();
        probe_trace_at(&mut st, &rows, index as usize, &cs);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn cdl_toggle_arm(self: Pin<&mut Self>) {
        let sp = self.state.cdl_space.clone();
        if sp.is_empty() {
            return;
        }
        let armed = self.last_doc["cdl"]["armed"].as_bool().unwrap_or(false);
        self.apply_service_op(|svc, sid| {
            if armed { svc.cdl_disarm(sid, &sp) } else { svc.cdl_arm(sid, &sp) }.map_err(|e| e.to_string())
        });
    }

    pub fn cdl_clear(self: Pin<&mut Self>) {
        let sp = self.state.cdl_space.clone();
        if sp.is_empty() {
            return;
        }
        self.apply_service_op(|svc, sid| svc.cdl_clear(sid, &sp).map_err(|e| e.to_string()));
    }

    pub fn cdl_save(mut self: Pin<&mut Self>) {
        let sp = self.state.cdl_space.clone();
        if sp.is_empty() {
            return;
        }
        let path = self.debug_artifact_path(&sp, "cdl");
        self.as_mut().rust_mut().state.cdl_last_path = path.clone();
        self.apply_service_op(|svc, sid| svc.cdl_export(sid, &sp, Some(&path)).map(drop).map_err(|e| e.to_string()));
    }

    pub fn cdl_load(self: Pin<&mut Self>) {
        let sp = self.state.cdl_space.clone();
        if sp.is_empty() {
            return;
        }
        let path = if self.state.cdl_last_path.is_empty() {
            self.debug_artifact_path(&sp, "cdl")
        } else {
            self.state.cdl_last_path.clone()
        };
        self.apply_service_op(|svc, sid| svc.cdl_import(sid, &sp, &path, true).map_err(|e| e.to_string()));
    }

    pub fn hw_events_toggle_arm(self: Pin<&mut Self>) {
        let armed = self.last_doc["hwEvents"]["armed"].as_bool().unwrap_or(false);
        let mask = self.state.hw_events_mask;
        self.apply_service_op(|svc, sid| {
            if armed { svc.hw_events_disarm(sid) } else { svc.hw_events_arm(sid, mask) }.map_err(|e| e.to_string())
        });
    }

    pub fn hw_events_toggle_category(mut self: Pin<&mut Self>, bit: i32) {
        if bit <= 0 {
            return;
        }
        let next = self.state.hw_events_mask ^ (bit as u32);
        self.as_mut().rust_mut().state.hw_events_mask = next;
        let armed = self.last_doc["hwEvents"]["armed"].as_bool().unwrap_or(false);
        if armed {
            self.apply_service_op(|svc, sid| svc.hw_events_arm(sid, next).map_err(|e| e.to_string()));
        } else {
            self.refresh();
        }
    }

    pub fn hw_events_toggle_which(mut self: Pin<&mut Self>) {
        let next = if self.state.hw_events_which == 0 { 1 } else { 0 };
        self.as_mut().rust_mut().state.hw_events_which = next;
        self.refresh();
    }

    pub fn hw_events_toggle_backdrop(mut self: Pin<&mut Self>) {
        let next = !self.state.hw_events_backdrop;
        self.as_mut().rust_mut().state.hw_events_backdrop = next;
        self.refresh();
    }

    pub fn probe_hw_event_at_norm(mut self: Pin<&mut Self>, norm_x: f64, norm_y: f64) {
        let dots = self.last_doc["hwEvents"]["dotsPerScanline"].as_i64().unwrap_or(341).max(1) as f64;
        let lines = self.last_doc["hwEvents"]["totalScanlines"].as_i64().unwrap_or(262).max(1) as f64;
        let dot = (norm_x.clamp(0.0, 1.0) * (dots - 1.0)).round() as i32;
        let sl = (norm_y.clamp(0.0, 1.0) * (lines - 1.0)).round() as i32;
        let events = self.last_doc["hwEvents"]["events"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_hw_event_near(&mut st, &events, dot, sl);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_hw_event(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let events = self.last_doc["hwEvents"]["events"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_hw_event_at(&mut st, &events, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn toggle_tilemap_rendered(mut self: Pin<&mut Self>) {
        let next = !self.state.tilemap_rendered_mode;
        self.as_mut().rust_mut().state.tilemap_rendered_mode = next;
        self.refresh();
    }

    pub fn toggle_tilemap_scroll(mut self: Pin<&mut Self>) {
        let next = !self.state.tilemap_show_scroll;
        self.as_mut().rust_mut().state.tilemap_show_scroll = next;
        self.refresh();
    }

    pub fn toggle_tilemap_sprites(mut self: Pin<&mut Self>) {
        let next = !self.state.tilemap_show_sprites;
        self.as_mut().rust_mut().state.tilemap_show_sprites = next;
        self.refresh();
    }

    pub fn toggle_tilemap_grid(mut self: Pin<&mut Self>) {
        let next = !self.state.tilemap_show_grid;
        self.as_mut().rust_mut().state.tilemap_show_grid = next;
        self.refresh();
    }

    pub fn cycle_mem_search_kind(mut self: Pin<&mut Self>) {
        let cur = MEM_SEARCH_KINDS.iter().position(|(k, _)| *k == self.state.mem_search_kind).unwrap_or(0);
        let (next_k, _) = MEM_SEARCH_KINDS[(cur + 1) % MEM_SEARCH_KINDS.len()];
        self.as_mut().rust_mut().state.mem_search_kind = next_k.to_owned();
        self.refresh();
    }

    pub fn run_mem_search(mut self: Pin<&mut Self>, pattern: &QString) {
        let pat = pattern.to_string().trim().to_owned();
        if pat.is_empty() {
            self.clear_mem_search();
            return;
        }
        let space = self.state.selected_space.clone();
        let kind = self.state.mem_search_kind.clone();
        if space.is_empty() {
            self.as_mut().set_problem_text("No memory space selected.");
            return;
        }
        let result = match self.active_runtime_session().0 {
            Some((rt, sid)) => match rt.session_service(sid, READ_ONLY) {
                Ok(svc) => svc
                    .space_search_json(sid, &json!({ "space": space, "kind": kind, "pattern": pat, "limit": 256 }))
                    .map_err(|e| e.to_string()),
                Err(err) => Err(err.to_string()),
            },
            None => Err("No active emulation session.".to_owned()),
        };
        match result {
            Ok(val) => {
                let raw = val.get("matches").and_then(Value::as_array).cloned().unwrap_or_default();
                let total = val.get("total_matches").and_then(Value::as_u64).unwrap_or(raw.len() as u64);
                let truncated = val.get("truncated").and_then(Value::as_bool).unwrap_or(false);
                let fmt = format_search_matches(raw, &space);
                {
                    let mut r = self.as_mut().rust_mut();
                    r.state.mem_search_pattern = pat;
                    r.state.mem_search_matches = fmt;
                    r.state.mem_search_total = total;
                    r.state.mem_search_truncated = truncated;
                    r.state.mem_search_cursor = 0;
                }
                self.as_mut().set_problem_text("");
            }
            Err(err) => self.as_mut().set_problem_text(&err),
        }
        self.refresh();
    }

    pub fn clear_mem_search(mut self: Pin<&mut Self>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.state.mem_search_pattern.clear();
            r.state.mem_search_matches.clear();
            r.state.mem_search_total = 0;
            r.state.mem_search_truncated = false;
            r.state.mem_search_cursor = 0;
        }
        self.refresh();
    }

    pub fn select_mem_search_match(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let idx = index as usize;
        if let Some(m) = self.state.mem_search_matches.get(idx).cloned() {
            self.as_mut().rust_mut().state.mem_search_cursor = idx;
            if let Some(addr_hex) = m.get("addrHex").and_then(Value::as_str) {
                self.seek_memory(&QString::from(addr_hex));
            }
        }
    }

    pub fn toggle_mem_heatmap(mut self: Pin<&mut Self>) {
        let next = !self.state.mem_heatmap_enabled;
        self.as_mut().rust_mut().state.mem_heatmap_enabled = next;
        let sp = self.state.selected_space.clone();
        if next && !sp.is_empty() {
            self.apply_service_op(|svc, sid| svc.counters_arm(sid, &sp, None).map_err(|e| e.to_string()));
        } else {
            self.refresh();
        }
    }

    pub fn toggle_mem_cdl_overlay(mut self: Pin<&mut Self>) {
        let next = !self.state.mem_cdl_overlay_enabled;
        self.as_mut().rust_mut().state.mem_cdl_overlay_enabled = next;
        self.refresh();
    }

    pub fn select_mmio_group(mut self: Pin<&mut Self>, group: &QString) {
        let next = group.to_string();
        {
            let mut r = self.as_mut().rust_mut();
            r.state.mmio_group = next;
            r.state.mmio_cursor = 0;
        }
        self.refresh();
    }

    pub fn select_mmio_reg(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let regs = self.last_doc["mmio"]["registers"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        if st.mmio_cursor != index as usize {
            st.mmio_field_cursor = 0;
        }
        probe_mmio_reg(&mut st, &regs, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn toggle_mmio_field(mut self: Pin<&mut Self>, reg_index: i32, field_index: i32) {
        if reg_index < 0 || field_index < 0 {
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.state.mmio_cursor = reg_index as usize;
            r.state.mmio_field_cursor = field_index as usize;
        }
        let regs = self.last_doc["mmio"]["registers"].as_array().cloned().unwrap_or_default();
        let Some(reg) = regs.get(reg_index as usize) else { return };
        let Some((unit_id, unit_reg, next_val)) = compute_mmio_field_toggle(reg, field_index as usize) else {
            self.as_mut().set_problem_text("Selected MMIO register is read-only or not backed by a writable unit.");
            return;
        };
        self.apply_service_op(|svc, sid| svc.set_register(sid, unit_id, &unit_reg, next_val).map_err(|e| e.to_string()));
    }

    pub fn trigger_inspector_action(mut self: Pin<&mut Self>, index: i32) {
        match index {
            0 => self.jump_to_object_memory(),
            1 => {
                let cur_hex = self.state.probe.as_ref().map(|p| format!("{:X}", p.addr)).unwrap_or_default();
                if self.state.probe.as_ref().is_some_and(|p| !p.space.is_empty()) {
                    self.open_hex_pad(&QString::from("memPoke"), &QString::from(""));
                } else {
                    self.open_hex_pad(&QString::from("memSeek"), &QString::from(cur_hex.as_str()));
                }
            }
            2 => self.freeze_object_address(),
            3 => self.watch_object_address(),
            4 => {
                if let Some(probe) = self.state.probe.clone() {
                    self.toggle_breakpoint(&QString::from(format!("{:X}", probe.addr).as_str()));
                }
            }
            _ => {}
        }
    }
}
