//! Debug data source abstraction, live `SessionService` adapter, and run/diagnostic dispatchers.

use super::ObjectProbe;
use emusen_crystal_client::consts::{
    RUN_RESUME, RUN_STEP, RUN_STEP_OUT, RUN_STEP_OVER, RUN_TO_DOT, RUN_TO_FRAME, RUN_TO_SCANLINE, WATCH_WRITE,
};
use emusen_crystal_client::shapes::{AudioPeek, SessionId};
use emusen_crystal_client::{Runtime, SessionService};
use serde_json::{json, Value};

/// Abstraction over a running session's debug surface so logic is unit-testable without Qt or live cores.
pub trait DebugSource {
    fn info_json(&self) -> Result<Value, String>;
    fn spaces(&self) -> Result<Value, String>;
    fn space_read(&self, space: &str, addr: u32, out: &mut [u8]) -> Result<(), String>;
    fn space_write(&self, space: &str, addr: u32, data: &[u8]) -> Result<(), String>;
    fn resolve_physical(&self, addr: u32) -> Result<Option<Value>, String>;
    fn processors(&self) -> Result<Value, String>;
    fn registers(&self, cpu: u32) -> Result<Value, String>;
    fn set_register(&self, cpu: u32, name: &str, value: u64) -> Result<(), String>;
    fn disassemble(&self, cpu: u32, space: Option<&str>, addr: u32, count: u32) -> Result<Value, String>;
    fn halt_state(&self, cpu: u32) -> Result<Value, String>;
    fn call_stack(&self, cpu: u32, count: u32) -> Result<Value, String>;
    fn bp_list(&self, cpu: u32) -> Result<Value, String>;
    fn bp_add(&self, cpu: u32, addr: u32) -> Result<i64, String>;
    fn bp_remove(&self, cpu: u32, id: u32) -> Result<(), String>;
    fn watch_list(&self) -> Result<Value, String>;
    fn watch_add(&self, space: &str, addr: u32, len: u32, kind: u32) -> Result<i64, String>;
    fn watch_remove(&self, id: u32) -> Result<(), String>;
    fn sprites(&self) -> Result<Value, String>;
    fn palettes(&self) -> Result<Value, String>;
    fn audio_channels(&self) -> Result<Value, String>;
    fn set_channel_muted(&self, ch: u32, muted: bool) -> Result<(), String>;
    fn dma_channels(&self) -> Result<Value, String>;
    fn vectors(&self) -> Result<Value, String>;
    fn tilemap_entry(&self, space: &str, addr: u32) -> Result<Value, String>;
    fn tile_pixels(&self, space: &str, addr: u32, bpp: u32) -> Result<Vec<u8>, String>;
    fn tile_sheet(&self) -> Result<Option<Vec<u8>>, String>;
    fn palette_swatch(&self) -> Result<Option<Vec<u8>>, String>;
    fn run_control(&self, op: u32, cpu: u32, arg: i64) -> Result<i64, String>;
    fn debug_caps(&self) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn tilemap_layers(&self) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn gfx_view(&self, _view: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }
    fn bp_add_spec(&self, cpu: u32, spec: &Value) -> Result<i64, String> {
        let addr = spec.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
        self.bp_add(cpu, addr)
    }
    fn bp_add_data(&self, _cpu: u32, _spec: &Value) -> Result<i64, String> {
        Err("Data breakpoints not supported by this source.".into())
    }
    fn bp_set_enabled(&self, _cpu: u32, _id: u32, _enabled: bool) -> Result<(), String> {
        Err("Breakpoint toggle not supported by this source.".into())
    }
    fn freezes(&self) -> Result<Value, String> {
        Ok(json!([]))
    }
    fn freeze_add(&self, _space: &str, _addr: u32, _value: u32) -> Result<i64, String> {
        Err("Freezes not supported by this source.".into())
    }
    fn freeze_add_wide(&self, space: &str, addr: u32, value: u64, _width: u32, _big_endian: bool) -> Result<i64, String> {
        self.freeze_add(space, addr, (value & 0xFF) as u32)
    }
    fn freeze_remove(&self, _id: u32) -> Result<(), String> {
        Err("Freezes not supported by this source.".into())
    }
    fn labels(&self) -> Result<Value, String> {
        Ok(json!([]))
    }
    fn label_add(&self, _addr: u32, _name: &str, _comment: Option<&str>) -> Result<(), String> {
        Err("Labels not supported by this source.".into())
    }
    fn label_remove(&self, _name: Option<&str>, _addr: u32) -> Result<(), String> {
        Err("Labels not supported by this source.".into())
    }
    fn coverage_status(&self, _cpu: u32) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn profile_status(&self, _cpu: u32) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn profile_hottest(&self, _cpu: u32, _limit: u32) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn units_json(&self) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn telemetry_phases(&self) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn telemetry_counters(&self) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn telemetry_kind(&self, _kind: u32) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn audio_peek(&self) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }
    fn audio_peek_samples(&self) -> Result<Option<AudioPeek>, String> {
        Ok(None)
    }
    fn disassemble_ex(&self, cpu: u32, space: Option<&str>, addr: u32, count: u32, _hints: &[String]) -> Result<Value, String> {
        self.disassemble(cpu, space, addr, count)
    }
    fn trace_status(&self) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn trace_tail(&self, _count: u32, _offset: u32, _processor: Option<u32>) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn hw_events_status(&self) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn hw_events_snapshot(&self, _which: u32, _categories: Option<u32>, _limit: Option<u32>) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn hw_events_canvas(&self, _which: u32, _categories: Option<u32>, _backdrop: bool) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }
    fn cdl_status(&self, _space: Option<&str>) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn cdl_slice(&self, _space: &str, _addr: u32, _len: u32) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }
    fn counters_status(&self) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn counters_slice(&self, _addr: u32, _len: u32) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn mmio_registers(&self, _group: Option<&str>) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn space_search(&self, _space: &str, _kind: &str, _pattern: &str, _limit: u32) -> Result<Option<Value>, String> {
        Ok(None)
    }
}

/// Live `SessionService` implementation of `DebugSource`.
pub struct LiveDebugSource<'a> {
    pub service: &'a SessionService,
    pub session: SessionId,
}

impl<'a> DebugSource for LiveDebugSource<'a> {
    fn info_json(&self) -> Result<Value, String> {
        self.service.info_json(self.session).map_err(|e| e.to_string())
    }
    fn spaces(&self) -> Result<Value, String> {
        self.service.spaces_json(self.session).map_err(|e| e.to_string())
    }
    fn space_read(&self, space: &str, addr: u32, out: &mut [u8]) -> Result<(), String> {
        self.service.space_read(self.session, space, addr, out).map_err(|e| e.to_string())
    }
    fn space_write(&self, space: &str, addr: u32, data: &[u8]) -> Result<(), String> {
        self.service.space_write(self.session, space, addr, data).map_err(|e| e.to_string())
    }
    fn resolve_physical(&self, addr: u32) -> Result<Option<Value>, String> {
        self.service.resolve_physical(self.session, addr).map_err(|e| e.to_string())
    }
    fn processors(&self) -> Result<Value, String> {
        self.service.processors(self.session).map_err(|e| e.to_string())
    }
    fn registers(&self, cpu: u32) -> Result<Value, String> {
        self.service.registers(self.session, cpu).map_err(|e| e.to_string())
    }
    fn set_register(&self, cpu: u32, name: &str, value: u64) -> Result<(), String> {
        self.service.set_register(self.session, cpu, name, value).map_err(|e| e.to_string())
    }
    fn disassemble(&self, cpu: u32, space: Option<&str>, addr: u32, count: u32) -> Result<Value, String> {
        self.service.disassemble(self.session, cpu, space, addr, count, None).map_err(|e| e.to_string())
    }
    fn halt_state(&self, cpu: u32) -> Result<Value, String> {
        self.service.halt_state(self.session, cpu).map_err(|e| e.to_string())
    }
    fn call_stack(&self, cpu: u32, count: u32) -> Result<Value, String> {
        self.service.call_stack(self.session, cpu, count).map_err(|e| e.to_string())
    }
    fn bp_list(&self, cpu: u32) -> Result<Value, String> {
        self.service.bp_list(self.session, cpu).map_err(|e| e.to_string())
    }
    fn bp_add(&self, cpu: u32, addr: u32) -> Result<i64, String> {
        self.service.bp_add(self.session, cpu, &json!({ "address": addr, "end": addr })).map_err(|e| e.to_string())
    }
    fn bp_add_spec(&self, cpu: u32, spec: &Value) -> Result<i64, String> {
        self.service.bp_add(self.session, cpu, spec).map_err(|e| e.to_string())
    }
    fn bp_add_data(&self, cpu: u32, spec: &Value) -> Result<i64, String> {
        self.service.bp_add_data(self.session, cpu, spec).map_err(|e| e.to_string())
    }
    fn bp_set_enabled(&self, cpu: u32, id: u32, enabled: bool) -> Result<(), String> {
        self.service.bp_set_enabled(self.session, cpu, id, enabled).map_err(|e| e.to_string())
    }
    fn bp_remove(&self, cpu: u32, id: u32) -> Result<(), String> {
        self.service.bp_remove(self.session, cpu, id).map_err(|e| e.to_string())
    }
    fn watch_list(&self) -> Result<Value, String> {
        self.service.watch_list(self.session).map_err(|e| e.to_string())
    }
    fn watch_add(&self, space: &str, addr: u32, len: u32, kind: u32) -> Result<i64, String> {
        self.service.watch_add(self.session, space, addr, len, kind).map_err(|e| e.to_string())
    }
    fn watch_remove(&self, id: u32) -> Result<(), String> {
        self.service.watch_remove(self.session, id).map_err(|e| e.to_string())
    }
    fn sprites(&self) -> Result<Value, String> {
        self.service.sprites(self.session).map_err(|e| e.to_string())
    }
    fn palettes(&self) -> Result<Value, String> {
        self.service.palettes(self.session).map_err(|e| e.to_string())
    }
    fn audio_channels(&self) -> Result<Value, String> {
        self.service.audio_channels(self.session).map_err(|e| e.to_string())
    }
    fn set_channel_muted(&self, ch: u32, muted: bool) -> Result<(), String> {
        self.service.set_channel_muted(self.session, ch, muted).map_err(|e| e.to_string())
    }
    fn dma_channels(&self) -> Result<Value, String> {
        self.service.dma_channels(self.session).map_err(|e| e.to_string())
    }
    fn vectors(&self) -> Result<Value, String> {
        self.service.vectors(self.session).map_err(|e| e.to_string())
    }
    fn tilemap_entry(&self, space: &str, addr: u32) -> Result<Value, String> {
        self.service.tilemap_entry(self.session, space, addr).map_err(|e| e.to_string())
    }
    fn tile_pixels(&self, space: &str, addr: u32, bpp: u32) -> Result<Vec<u8>, String> {
        self.service.tile_pixels(self.session, space, addr, bpp).map_err(|e| e.to_string())
    }
    fn tile_sheet(&self) -> Result<Option<Vec<u8>>, String> {
        self.service.tile_sheet(self.session).map_err(|e| e.to_string())
    }
    fn palette_swatch(&self) -> Result<Option<Vec<u8>>, String> {
        self.service.palette_swatch(self.session).map_err(|e| e.to_string())
    }
    fn run_control(&self, op: u32, cpu: u32, arg: i64) -> Result<i64, String> {
        self.service.run_control(self.session, op, cpu, arg).map_err(|e| e.to_string())
    }
    fn debug_caps(&self) -> Result<Option<Value>, String> {
        if self.service.has_debug_caps() {
            self.service.debug_caps_json(self.session).map(Some).map_err(|e| e.to_string())
        } else {
            Ok(None)
        }
    }
    fn tilemap_layers(&self) -> Result<Option<Value>, String> {
        if self.service.has_tilemap_layers() {
            self.service.tilemap_layers(self.session).map(Some).map_err(|e| e.to_string())
        } else {
            Ok(None)
        }
    }
    fn gfx_view(&self, view: &str) -> Result<Option<Vec<u8>>, String> {
        if self.service.has_gfx_view() {
            self.service.gfx_view(self.session, view).map_err(|e| e.to_string())
        } else {
            Ok(None)
        }
    }
    fn freezes(&self) -> Result<Value, String> {
        self.service.freeze_list(self.session).map_err(|e| e.to_string())
    }
    fn freeze_add(&self, space: &str, addr: u32, value: u32) -> Result<i64, String> {
        self.service.freeze_add(self.session, space, addr, value).map_err(|e| e.to_string())
    }
    fn freeze_add_wide(&self, space: &str, addr: u32, value: u64, width: u32, big_endian: bool) -> Result<i64, String> {
        self.service.freeze_add_wide(self.session, space, addr, value, width, big_endian).map_err(|e| e.to_string())
    }
    fn freeze_remove(&self, id: u32) -> Result<(), String> {
        self.service.freeze_remove(self.session, id).map_err(|e| e.to_string())
    }
    fn labels(&self) -> Result<Value, String> {
        self.service.label_list(self.session).map_err(|e| e.to_string())
    }
    fn label_add(&self, addr: u32, name: &str, comment: Option<&str>) -> Result<(), String> {
        self.service.label_add(self.session, addr, name, comment).map_err(|e| e.to_string())
    }
    fn label_remove(&self, name: Option<&str>, addr: u32) -> Result<(), String> {
        self.service.label_remove(self.session, name, addr).map_err(|e| e.to_string())
    }
    fn coverage_status(&self, cpu: u32) -> Result<Option<Value>, String> {
        match self.service.coverage_status(self.session, cpu) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Ok(None),
        }
    }
    fn profile_status(&self, cpu: u32) -> Result<Option<Value>, String> {
        match self.service.profile_status(self.session, cpu) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Ok(None),
        }
    }
    fn profile_hottest(&self, cpu: u32, limit: u32) -> Result<Option<Value>, String> {
        match self.service.profile_hottest(self.session, cpu, Some(limit)) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Ok(None),
        }
    }
    fn units_json(&self) -> Result<Option<Value>, String> {
        match self.service.units_json(self.session) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Ok(None),
        }
    }
    fn telemetry_phases(&self) -> Result<Option<Value>, String> {
        match self.service.telemetry_phases_json(self.session) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Ok(None),
        }
    }
    fn telemetry_counters(&self) -> Result<Option<Value>, String> {
        match self.service.telemetry_counters_json(self.session) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Ok(None),
        }
    }
    fn telemetry_kind(&self, kind: u32) -> Result<Option<Value>, String> {
        match self.service.telemetry(self.session, kind) {
            Ok(v) => Ok(Some(v)),
            Err(_) => Ok(None),
        }
    }
    fn audio_peek(&self) -> Result<Option<Vec<u8>>, String> {
        self.service.audio_peek(self.session).map_err(|e| e.to_string())
    }
    fn audio_peek_samples(&self) -> Result<Option<AudioPeek>, String> {
        self.service.audio_peek_samples(self.session).map_err(|e| e.to_string())
    }
    fn disassemble_ex(&self, cpu: u32, space: Option<&str>, addr: u32, count: u32, hints: &[String]) -> Result<Value, String> {
        let refs: Vec<&str> = hints.iter().map(String::as_str).collect();
        self.service.disassemble_ex(self.session, cpu, space, addr, count, &refs).map_err(|e| e.to_string())
    }
    fn trace_status(&self) -> Result<Option<Value>, String> {
        if self.service.has_trace_op() {
            Ok(self.service.trace_status_json(self.session).ok())
        } else {
            Ok(None)
        }
    }
    fn trace_tail(&self, count: u32, offset: u32, processor: Option<u32>) -> Result<Option<Value>, String> {
        if self.service.has_trace_op() {
            Ok(self.service.trace_tail_json(self.session, count, offset, processor).ok())
        } else {
            Ok(None)
        }
    }
    fn hw_events_status(&self) -> Result<Option<Value>, String> {
        if self.service.has_hw_events_op() {
            Ok(self.service.hw_events_status_json(self.session).ok())
        } else {
            Ok(None)
        }
    }
    fn hw_events_snapshot(&self, which: u32, categories: Option<u32>, limit: Option<u32>) -> Result<Option<Value>, String> {
        if self.service.has_hw_events_op() {
            Ok(self.service.hw_events_snapshot_json(self.session, which, categories, limit).ok())
        } else {
            Ok(None)
        }
    }
    fn hw_events_canvas(&self, which: u32, categories: Option<u32>, backdrop: bool) -> Result<Option<Vec<u8>>, String> {
        if self.service.has_hw_events_op() {
            Ok(self.service.hw_events_canvas(self.session, which, categories, backdrop).ok())
        } else {
            Ok(None)
        }
    }
    fn cdl_status(&self, space: Option<&str>) -> Result<Option<Value>, String> {
        if self.service.has_cdl_op() {
            Ok(self.service.cdl_status_json(self.session, space).ok())
        } else {
            Ok(None)
        }
    }
    fn cdl_slice(&self, space: &str, addr: u32, len: u32) -> Result<Option<Vec<u8>>, String> {
        if self.service.has_cdl_op() {
            Ok(self.service.cdl_slice(self.session, space, addr, len).ok())
        } else {
            Ok(None)
        }
    }
    fn counters_status(&self) -> Result<Option<Value>, String> {
        Ok(self.service.counters_status(self.session).ok())
    }
    fn counters_slice(&self, addr: u32, len: u32) -> Result<Option<Value>, String> {
        Ok(self.service.counters_slice_json(self.session, addr, len).ok())
    }
    fn mmio_registers(&self, group: Option<&str>) -> Result<Option<Value>, String> {
        if self.service.has_mmio_registers() {
            Ok(self.service.mmio_registers_json(self.session, group).ok())
        } else {
            Ok(None)
        }
    }
    fn space_search(&self, space: &str, kind: &str, pattern: &str, limit: u32) -> Result<Option<Value>, String> {
        if self.service.has_space_search() {
            self.service
                .space_search_json(self.session, &json!({ "space": space, "kind": kind, "pattern": pattern, "limit": limit }))
                .map(Some)
                .map_err(|e| e.to_string())
        } else {
            Ok(None)
        }
    }
}

/// Calls a coverage or profile mutation op (`arm`, `disarm`, `clear`) via `SessionService` v1.6.
pub fn dispatch_diag_op(svc: &SessionService, sid: SessionId, cpu: u32, kind: &str, action: &str) -> Result<(), String> {
    let k = kind.to_ascii_lowercase();
    let a = action.to_ascii_lowercase();
    if k.contains("coverage") {
        match a.as_str() {
            "arm" => svc.coverage_set_armed(sid, cpu, true).map_err(|e| e.to_string()),
            "disarm" => svc.coverage_set_armed(sid, cpu, false).map_err(|e| e.to_string()),
            "clear" => svc.coverage_clear(sid, cpu).map_err(|e| e.to_string()),
            _ => Err(format!("Unknown coverage action: {action}")),
        }
    } else if k.contains("profile") {
        match a.as_str() {
            "arm" => svc.profile_set_armed(sid, cpu, true).map_err(|e| e.to_string()),
            "disarm" => svc.profile_set_armed(sid, cpu, false).map_err(|e| e.to_string()),
            "clear" => svc.profile_clear(sid, cpu).map_err(|e| e.to_string()),
            _ => Err(format!("Unknown profile action: {action}")),
        }
    } else {
        Err(format!("Unknown diagnostic target: {kind}"))
    }
}

/// Executes a step/run control op (`resume`, `step`, `stepOver`, `stepOut`, `stepFrame`, `stepScanline`, `stepDot`).
pub fn dispatch_run_op(rt: &Runtime, sid: SessionId, op: &str, cpu: u32) -> Result<(), String> {
    let svc = rt.session_service(sid, 0).map_err(|e| e.to_string())?;
    match op {
        "stepScanline" => {
            let next_sl = if svc.has_hw_events_op() {
                if let Ok(st) = svc.hw_events_status(sid) {
                    let total = st.raster.total_scanlines.max(1) as i32;
                    let cur = st.raster.scanline.max(0);
                    (cur + 1) % total
                } else {
                    0
                }
            } else {
                0
            };
            svc.run_control(sid, RUN_TO_SCANLINE, cpu, i64::from(next_sl)).map(drop).map_err(|e| e.to_string())
        }
        "stepDot" => {
            let (next_sl, next_dot) = if svc.has_hw_events_op() {
                if let Ok(st) = svc.hw_events_status(sid) {
                    let total_sl = st.raster.total_scanlines.max(1) as i32;
                    let dots = st.raster.dots_per_scanline.max(1) as i32;
                    let cur_sl = st.raster.scanline.max(0);
                    let cur_dot = st.raster.dot.max(0);
                    if cur_dot + 1 >= dots { ((cur_sl + 1) % total_sl, 0) } else { (cur_sl, cur_dot + 1) }
                } else {
                    (-2, 1)
                }
            } else {
                (-2, 1)
            };
            let arg = (i64::from(next_sl) << 32) | i64::from(next_dot as u32);
            svc.run_control(sid, RUN_TO_DOT, cpu, arg).map(drop).map_err(|e| e.to_string())
        }
        _ => {
            let code = match op {
                "resume" => RUN_RESUME,
                "step" => RUN_STEP,
                "stepOver" => RUN_STEP_OVER,
                "stepOut" => RUN_STEP_OUT,
                "stepFrame" => RUN_TO_FRAME,
                _ => return Err(format!("Unknown run control op: {op}")),
            };
            let arg: i64 = match code {
                RUN_STEP => 1,
                RUN_TO_FRAME => svc.info_json(sid).ok().and_then(|v| v["frame"].as_u64()).unwrap_or(0).saturating_add(1) as i64,
                _ => 0,
            };
            svc.run_control(sid, code, cpu, arg).map(drop).map_err(|e| e.to_string())
        }
    }
}

/// Installs a write watch on `probe`.
pub fn watch_probe(src: &dyn DebugSource, probe: &ObjectProbe, _cpu: u32) -> Result<i64, String> {
    if probe.space.is_empty() {
        return Err("No addressable memory space exposed for this object.".to_owned());
    }
    src.watch_add(&probe.space, probe.addr, probe.byte_len.max(1), WATCH_WRITE)
}
