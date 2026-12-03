//! Pure Rust state, dynamic capability discovery, visual synthesizers, and probe logic for Core Debug.

use crate::debug_pictures::{SPRITE_ATLAS_COLS, SPRITE_CELL_SIZE};
use emusen_crystal_client::consts::{RUN_RESUME, RUN_STEP, RUN_STEP_OUT, RUN_STEP_OVER, RUN_TO_FRAME, WATCH_WRITE};
use emusen_crystal_client::shapes::{AudioPeek, SessionId};
use emusen_crystal_client::{Runtime, SessionService};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

const TELEMETRY_VIDEO: u32 = 1;
const TELEMETRY_APU: u32 = 2;
const TELEMETRY_COPROCESSOR: u32 = 3;

/// Memory page size displayed in the hex viewer.
pub const MEMORY_PAGE_BYTES: usize = 256;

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

/// Maps any panel/sub-tab id to one of the 6 Eclipse 2.0 Left Rail tool groups.
pub fn tool_for_tab(tab: &str) -> &'static str {
    match tab {
        "telemetry" => "telemetry",
        "cli" => "cli",
        "cpu" | "breakpoints" | "profile" => "cpu",
        "memory" | "freezes" => "memory",
        "tilemaps" | "tiles" | "sprites" | "palettes" | "gfx" | "ppu" => "ppu",
        "audio" | "dma" | "units" => "audio",
        _ => "telemetry",
    }
}

/// Tab descriptor dynamically generated from active session capabilities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebugTab {
    pub id: String,
    pub label: String,
    pub supported: bool,
    pub reason: Option<String>,
}

/// Left Rail tool group descriptor for the 3-column Eclipse 2.0 layout.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolGroup {
    pub id: String,
    pub section: String,
    pub label: String,
    pub short_label: String,
    pub supported: bool,
    pub default_tab: String,
    pub sub_tabs: Vec<DebugTab>,
}

/// Pinned or hovered hardware object displayed in the Object Inspector.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectProbe {
    pub kind: String,
    pub title: String,
    pub space: String,
    pub addr: u32,
    pub addr_hex: String,
    #[serde(default)]
    pub alt_space: String,
    #[serde(default)]
    pub alt_addr: u32,
    #[serde(default)]
    pub alt_addr_hex: String,
    #[serde(default)]
    pub alt_label: String,
    pub physical_text: String,
    pub byte_len: u32,
    pub summary: String,
    #[serde(default)]
    pub swatch_css: String,
    #[serde(default)]
    pub preview_url: String,
    #[serde(default)]
    pub preview_tile: Option<u32>,
    #[serde(default)]
    pub preview_palette: usize,
    #[serde(default)]
    pub preview_sprite: Option<usize>,
    pub details: Vec<(String, String)>,
}

/// One 16-byte row in the Memory Hex viewer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HexRow {
    pub addr: u32,
    pub addr_hex: String,
    pub bytes: Vec<Option<u8>>,
    pub hex_cells: Vec<String>,
    pub ascii: String,
}

/// One CLI command and response pair in the DianaSh REPL log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliEntry {
    pub command: String,
    pub output: String,
    pub ok: bool,
}

/// Persistent workbench state held by `DebugWorkbenchModel`.
#[derive(Clone, Debug)]
pub struct WorkbenchState {
    pub active_tab: String,
    pub tool_subtabs: HashMap<String, String>,
    pub selected_space: String,
    pub memory_addr: u32,
    pub memory_cursor: usize,
    pub selected_cpu: u32,
    pub disasm_addr: Option<u32>,
    pub disasm_cursor: usize,
    pub tile_space: String,
    pub tile_bpp: u32,
    pub tile_palette: usize,
    pub tile_zoom: u32,
    pub tile_cols: u32,
    pub tile_cursor: (u32, u32),
    pub tilemap_space: String,
    pub tilemap_base: u32,
    pub tilemap_cols: u32,
    pub tilemap_rows: u32,
    pub tilemap_cursor: (u32, u32),
    pub tilemap_layer: usize,
    pub sprite_space: String,
    pub palette_space: String,
    pub gfx_space: String,
    pub selected_gfx_view: String,
    pub gfx_cmd_cursor: usize,
    pub sprite_cursor: usize,
    pub palette_cursor: usize,
    pub palette_swatch_cursor: usize,
    pub audio_cursor: usize,
    pub dma_cursor: usize,
    pub vector_cursor: usize,
    pub unit_cursor: usize,
    pub bp_cursor: usize,
    pub watch_cursor: usize,
    pub freeze_cursor: usize,
    pub probe: Option<ObjectProbe>,
    pub cli_history: Vec<CliEntry>,
    pub serial: u64,
}

impl Default for WorkbenchState {
    fn default() -> Self {
        WorkbenchState {
            active_tab: "telemetry".to_owned(),
            tool_subtabs: HashMap::new(),
            selected_space: String::new(),
            memory_addr: 0,
            memory_cursor: 0,
            selected_cpu: 0,
            disasm_addr: None,
            disasm_cursor: 0,
            tile_space: String::new(),
            tile_bpp: 4,
            tile_palette: 0,
            tile_zoom: 2,
            tile_cols: 16,
            tile_cursor: (0, 0),
            tilemap_space: String::new(),
            tilemap_base: 0,
            tilemap_cols: 32,
            tilemap_rows: 32,
            tilemap_cursor: (0, 0),
            tilemap_layer: 0,
            sprite_space: String::new(),
            palette_space: String::new(),
            gfx_space: String::new(),
            selected_gfx_view: String::new(),
            gfx_cmd_cursor: 0,
            sprite_cursor: 0,
            palette_cursor: 0,
            palette_swatch_cursor: 0,
            audio_cursor: 0,
            dma_cursor: 0,
            vector_cursor: 0,
            unit_cursor: 0,
            bp_cursor: 0,
            watch_cursor: 0,
            freeze_cursor: 0,
            probe: None,
            cli_history: Vec::new(),
            serial: 1,
        }
    }
}

/// Parses a hex address or value string (`$1A40`, `0x1A40`, `1A40`).
pub fn parse_addr(text: &str) -> Option<u32> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .or_else(|| trimmed.strip_prefix('$'))
        .unwrap_or(trimmed);
    u32::from_str_radix(hex, 16).ok()
}

/// Formats a byte buffer into 16-byte aligned hex rows.
pub fn format_hex_rows(base: u32, data: &[u8], valid_len: usize) -> Vec<HexRow> {
    let mut rows = Vec::new();
    let mut offset = 0usize;
    while offset < data.len() {
        let row_addr = base.wrapping_add(offset as u32);
        let mut bytes = Vec::with_capacity(16);
        let mut hex_cells = Vec::with_capacity(16);
        let mut ascii = String::with_capacity(16);
        for col in 0..16 {
            let idx = offset + col;
            if idx < valid_len && idx < data.len() {
                let b = data[idx];
                bytes.push(Some(b));
                hex_cells.push(format!("{b:02X}"));
                ascii.push(if (0x20..0x7F).contains(&b) { b as char } else { '.' });
            } else {
                bytes.push(None);
                hex_cells.push("--".to_owned());
                ascii.push(' ');
            }
        }
        rows.push(HexRow { addr: row_addr, addr_hex: format!("{row_addr:06X}"), bytes, hex_cells, ascii });
        offset += 16;
    }
    rows
}

fn has_valid_packed_image(bytes: &Option<Vec<u8>>) -> bool {
    let Some(buf) = bytes.as_ref() else { return false };
    let Some((w, h)) = buf.get(..8).map(|b| (i32::from_le_bytes([b[0], b[1], b[2], b[3]]), i32::from_le_bytes([b[4], b[5], b[6], b[7]]))) else {
        return false;
    };
    crate::pictures::checked_rgba_len(w, h).and_then(|n| 8usize.checked_add(n)).is_some_and(|need| buf.len() >= need)
}

fn format_disasm_entries(raw: Vec<Value>, pc: Option<u32>, bp_addrs: &[u64]) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let bytes_hex = item
                .get("bytes")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_u64).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            let is_pc = pc.is_some_and(|p| u64::from(p) == addr);
            let has_bp = bp_addrs.contains(&addr);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("rowIndex".into(), json!(i));
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("bytesHex".into(), json!(bytes_hex));
                obj.insert("isPc".into(), json!(is_pc));
                obj.insert("hasBp".into(), json!(has_bp));
            }
            item
        })
        .collect()
}

fn format_register_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let val = item.get("value").and_then(Value::as_u64).unwrap_or(0);
            let bits = item.get("bits").and_then(Value::as_u64).unwrap_or(16).clamp(4, 64) as usize;
            let width = bits.div_ceil(4);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("valueHex".into(), json!(format!("0x{val:0width$X}")));
            }
            item
        })
        .collect()
}

fn format_sprite_entries(raw: Vec<Value>, serial: u64, has_atlas: bool) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let idx = item.get("index").and_then(Value::as_u64).unwrap_or(i as u64);
            let x = item.get("x").and_then(Value::as_i64).unwrap_or(0);
            let y = item.get("y").and_then(Value::as_i64).unwrap_or(0);
            let w = item.get("width").and_then(Value::as_i64).unwrap_or(8);
            let h = item.get("height").and_then(Value::as_i64).unwrap_or(8);
            let tile = item.get("tile").and_then(Value::as_u64).unwrap_or(0);
            let pal = item.get("palette").and_then(Value::as_i64).unwrap_or(0);
            let oam_addr = item.get("oam_addr").and_then(Value::as_u64);
            let oam_space = item.get("oam_space").and_then(Value::as_str).unwrap_or("").to_owned();
            let tile_addr = item.get("tile_addr").and_then(Value::as_u64);
            let tile_space = item.get("tile_space").and_then(Value::as_str).unwrap_or("").to_owned();
            let oam_text = oam_addr.map(|a| if oam_space.is_empty() { format!("OAM 0x{a:04X}") } else { format!("{oam_space} 0x{a:04X}") }).unwrap_or_default();
            let tile_text = tile_addr.map(|a| if tile_space.is_empty() { format!("Tile 0x{a:04X}") } else { format!("{tile_space} 0x{a:04X}") }).unwrap_or_default();
            let addr_summary = match (oam_text.is_empty(), tile_text.is_empty()) {
                (false, false) => format!("{oam_text} · {tile_text}"),
                (false, true) => oam_text.clone(),
                (true, false) => tile_text.clone(),
                (true, true) => String::new(),
            };
            let visible_on_screen = x > -w && x < 256 && y > -h && y < 240;
            let thumb_url = if has_atlas { format!("image://debug/{serial}/sprite/{i}") } else { String::new() };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("listIndex".into(), json!(i));
                obj.insert("indexText".into(), json!(format!("#{idx:03}")));
                obj.insert("coordsText".into(), json!(format!("({x}, {y})  {w}×{h}")));
                obj.insert("tileHex".into(), json!(format!("0x{tile:03X} · P{pal}")));
                obj.insert("oamAddrText".into(), json!(oam_text));
                obj.insert("tileAddrText".into(), json!(tile_text));
                obj.insert("addrSummary".into(), json!(addr_summary));
                obj.insert("onScreen".into(), json!(visible_on_screen));
                obj.insert("thumbUrl".into(), json!(thumb_url));
                obj.insert("summary".into(), json!(format!("#{idx:03}  ({x},{y}) {w}×{h}  0x{tile:03X}")));
            }
            item
        })
        .collect()
}

fn parse_palette_rgba(palette: &Value) -> Vec<[u8; 4]> {
    palette
        .get("colors")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|c| {
                    let ch = c.as_array();
                    let r = ch.and_then(|a| a.first()).and_then(Value::as_u64).unwrap_or(0) as u8;
                    let g = ch.and_then(|a| a.get(1)).and_then(Value::as_u64).unwrap_or(0) as u8;
                    let b = ch.and_then(|a| a.get(2)).and_then(Value::as_u64).unwrap_or(0) as u8;
                    [r, g, b, 255]
                })
                .collect()
        })
        .unwrap_or_default()
}

fn format_palette_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let idx = item.get("index").and_then(Value::as_u64).unwrap_or(i as u64);
            let swatches: Vec<Value> = parse_palette_rgba(&item)
                .into_iter()
                .enumerate()
                .map(|(ci, [r, g, b, _])| {
                    let css = format!("#{r:02X}{g:02X}{b:02X}");
                    let bgr555 = ((u16::from(b >> 3)) << 10) | ((u16::from(g >> 3)) << 5) | u16::from(r >> 3);
                    json!({ "index": ci, "bank": i, "css": css, "hexText": css, "bgr555": format!("0x{bgr555:04X}") })
                })
                .collect();
            let count = swatches.len();
            if let Some(obj) = item.as_object_mut() {
                obj.insert("bankIndex".into(), json!(i));
                obj.insert("title".into(), json!(format!("Palette #{idx}")));
                obj.insert("countText".into(), json!(format!("{count} colors")));
                obj.insert("swatches".into(), Value::Array(swatches));
            }
            item
        })
        .collect()
}

fn format_bp_entries(raw: Vec<Value>, is_data: bool) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let id = item.get("id").and_then(Value::as_u64).unwrap_or(0);
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let end = item.get("end").and_then(Value::as_u64).unwrap_or(addr);
            let space = item.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
            let kind = item.get("kind").and_then(Value::as_str).unwrap_or(if is_data { "WRITE" } else { "EXEC" }).to_owned();
            let condition = item.get("condition").and_then(Value::as_str).unwrap_or("").to_owned();
            let log_expr = item.get("log").and_then(Value::as_str).unwrap_or("").to_owned();
            let enabled = item.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            let tag = if enabled { "ON" } else { "OFF" };
            let range = if end > addr { format!("0x{addr:06X}-0x{end:06X}") } else { format!("0x{addr:06X}") };
            let mut summary = if is_data && !space.is_empty() {
                format!("DBP #{id}  {kind} {space} {range}  [{tag}]")
            } else {
                format!("BP #{id}  {range}  [{tag}]")
            };
            if !condition.is_empty() {
                summary.push_str(&format!("  if {condition}"));
            } else if !log_expr.is_empty() {
                summary.push_str(&format!("  log {log_expr}"));
            }
            if let Some(obj) = item.as_object_mut() {
                obj.insert("isData".into(), json!(is_data));
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("rangeHex".into(), json!(range));
                obj.insert("kindText".into(), json!(kind));
                obj.insert("conditionText".into(), json!(condition));
                obj.insert("logText".into(), json!(log_expr));
                obj.insert("tag".into(), json!(tag));
                obj.insert("summary".into(), json!(summary));
            }
            item
        })
        .collect()
}

fn format_watch_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let space = item.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let len = item.get("length").and_then(Value::as_u64).unwrap_or(1);
            let kind = item.get("kind").and_then(Value::as_str).unwrap_or("W").to_owned();
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("summary".into(), json!(format!("{space} 0x{addr:06X} ({len}B · {kind})")));
            }
            item
        })
        .collect()
}

/// Formats `crystal` call_stack rows (`source`/`target`/`kind`/`frame`) with legacy fallback.
pub fn format_stack_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let source = item.get("source").and_then(Value::as_u64);
            let target = item.get("target").and_then(Value::as_u64);
            let legacy_addr = item.get("address").and_then(Value::as_u64);
            let name = item.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let frame = item.get("frame").and_then(Value::as_i64);
            let kind_num = item.get("kind").and_then(Value::as_i64).unwrap_or(0);
            let kind_label = match kind_num {
                0 => "CALL",
                1 => "NMI",
                2 => "IRQ",
                3 => "BRK",
                4 => "COP",
                _ => "FRAME",
            };
            let (addr, summary) = match (source, target) {
                (Some(src), Some(tgt)) => {
                    let frame_sfx = frame.map(|f| format!("  F#{f}")).unwrap_or_default();
                    let s = format!("#{i}  {kind_label}  0x{src:06X} -> 0x{tgt:06X}{frame_sfx}");
                    (if tgt != 0 { tgt } else { src }, s)
                }
                _ => {
                    let a = legacy_addr.or(target).or(source).unwrap_or(0);
                    let s = if name.is_empty() { format!("#{i}  0x{a:06X}") } else { format!("#{i}  0x{a:06X}  {name}") };
                    (a, s)
                }
            };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addr".into(), json!(addr));
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                if let Some(src) = source {
                    obj.insert("sourceHex".into(), json!(format!("0x{src:06X}")));
                }
                if let Some(tgt) = target {
                    obj.insert("targetHex".into(), json!(format!("0x{tgt:06X}")));
                }
                obj.insert("kindLabel".into(), json!(kind_label));
                obj.insert("summary".into(), json!(summary));
            }
            item
        })
        .collect()
}

/// Formats `crystal` DMA rows (`index`/`destination`/`destination_name`/`source`/`size`/`hdma`).
pub fn format_dma_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let ch = item.get("index").or_else(|| item.get("channel")).and_then(Value::as_u64).unwrap_or(i as u64);
            let src = item.get("source").and_then(Value::as_u64).unwrap_or(0);
            let dst = item.get("destination").or_else(|| item.get("dest")).and_then(Value::as_u64).unwrap_or(0);
            let dst_name = item.get("destination_name").and_then(Value::as_str).unwrap_or("").to_owned();
            let size = item.get("size").or_else(|| item.get("count")).and_then(Value::as_u64).unwrap_or(0);
            let hdma = item.get("hdma").and_then(Value::as_bool).unwrap_or(false);
            let general = item.get("general").and_then(Value::as_bool).unwrap_or(false);
            let mode = if hdma { "HDMA" } else if general { "DMA" } else { "IDLE" };
            let dst_text = if dst_name.is_empty() { format!("0x{dst:06X}") } else { format!("{dst_name} (0x{dst:04X})") };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("channelIndex".into(), json!(ch));
                obj.insert("sourceHex".into(), json!(format!("0x{src:06X}")));
                obj.insert("destHex".into(), json!(format!("0x{dst:06X}")));
                obj.insert("destText".into(), json!(dst_text));
                obj.insert("sizeHex".into(), json!(format!("0x{size:X}")));
                obj.insert("modeText".into(), json!(mode));
                obj.insert("summary".into(), json!(format!("CH{ch} [{mode}]  0x{src:06X} -> {dst_text} (0x{size:X})")));
            }
            item
        })
        .collect()
}

/// Formats interrupt vector rows and resolves missing target words from bus memory when readable.
pub fn format_vector_entries(raw: Vec<Value>, src: Option<&dyn DebugSource>, code_space: Option<&str>, big_endian: bool) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let name = item.get("name").and_then(Value::as_str).unwrap_or("VEC").to_owned();
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
            let width = item.get("width").and_then(Value::as_u64).unwrap_or(2).clamp(1, 4) as usize;
            let mode = item.get("mode").and_then(Value::as_str).unwrap_or("").to_owned();
            let resolved_target = item.get("target").and_then(Value::as_u64).or_else(|| {
                let (source, space) = (src?, code_space?);
                let mut buf = [0u8; 4];
                source.space_read(space, addr, &mut buf[..width]).ok()?;
                let val = match (width, big_endian) {
                    (1, _) => u64::from(buf[0]),
                    (2, false) => u64::from(u16::from_le_bytes([buf[0], buf[1]])),
                    (2, true) => u64::from(u16::from_be_bytes([buf[0], buf[1]])),
                    (3, false) => u64::from(buf[0]) | (u64::from(buf[1]) << 8) | (u64::from(buf[2]) << 16),
                    (3, true) => (u64::from(buf[0]) << 16) | (u64::from(buf[1]) << 8) | u64::from(buf[2]),
                    (4, false) => u64::from(u32::from_le_bytes(buf)),
                    (4, true) => u64::from(u32::from_be_bytes(buf)),
                    _ => return None,
                };
                Some(val)
            });
            let mode_sfx = if mode.is_empty() { String::new() } else { format!(" [{mode}]") };
            let (target_val, target_hex, summary) = match resolved_target {
                Some(t) => (t, format!("0x{t:06X}"), format!("{name}  0x{addr:04X} -> 0x{t:06X}{mode_sfx}")),
                None => (0, String::new(), format!("{name}  0x{addr:04X}{mode_sfx}")),
            };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:04X}")));
                obj.insert("target".into(), json!(target_val));
                obj.insert("targetHex".into(), json!(target_hex));
                obj.insert("summary".into(), json!(summary));
            }
            item
        })
        .collect()
}

fn format_freeze_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let id = item.get("id").and_then(Value::as_u64).unwrap_or(0);
            let space = item.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let val = item.get("value").and_then(Value::as_u64).unwrap_or(0);
            let width = item.get("width").and_then(Value::as_u64).unwrap_or(1);
            let blocked = item.get("blocked").and_then(Value::as_u64).unwrap_or(0);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("valueHex".into(), json!(format!("0x{val:02X}")));
                obj.insert("summary".into(), json!(format!("#{id}  {space} 0x{addr:06X} = 0x{val:02X} ({width}B · {blocked} hits)")));
            }
            item
        })
        .collect()
}

fn format_label_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let name = item.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let comment = item.get("comment").and_then(Value::as_str).unwrap_or("").to_owned();
            let summary = if comment.is_empty() { format!("0x{addr:06X}  {name}") } else { format!("0x{addr:06X}  {name}  ; {comment}") };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("summary".into(), json!(summary));
            }
            item
        })
        .collect()
}

fn format_profile_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let inst = item.get("instructions").and_then(Value::as_i64).unwrap_or(0);
            let calls = item.get("calls").and_then(Value::as_i64).unwrap_or(0);
            let pct = item.get("percent").and_then(Value::as_f64).unwrap_or(0.0);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("rank".into(), json!(i + 1));
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("percentText".into(), json!(format!("{pct:.1}%")));
                obj.insert("summary".into(), json!(format!("#{:02}  0x{addr:06X}  {pct:5.1}%  ({inst} ins · {calls} calls)", i + 1)));
            }
            item
        })
        .collect()
}

fn format_unit_reg_entries(unit_name: &str, raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let name = item.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let val = item.get("value").and_then(Value::as_u64).unwrap_or(0);
            let bits = item.get("bits").and_then(Value::as_u64).unwrap_or(8).clamp(4, 64) as usize;
            let width = bits.div_ceil(4);
            let hex = format!("0x{val:0width$X}");
            let bin = if bits <= 16 { format!("{val:0bits$b}") } else { String::new() };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("unit".into(), json!(unit_name));
                obj.insert("valueHex".into(), json!(hex));
                obj.insert("binText".into(), json!(bin));
                obj.insert("summary".into(), json!(format!("{unit_name}.{name}  {hex}")));
            }
            item
        })
        .collect()
}

fn space_named<'a>(spaces: &'a [Value], candidates: &[&str]) -> Option<&'a str> {
    for want in candidates {
        if let Some(found) = spaces.iter().filter_map(|s| s.get("name").and_then(Value::as_str)).find(|n| n.eq_ignore_ascii_case(want)) {
            return Some(found);
        }
    }
    None
}

/// Builds dynamic workbench tabs strictly from exposed capabilities and spaces.
#[allow(clippy::too_many_arguments)]
pub fn build_tabs(
    has_session: bool,
    has_tile_sheet: bool,
    has_tile_pixels: bool,
    tilemap_stride: i64,
    max_sprites: i64,
    sprite_count: usize,
    palette_count: usize,
    has_palette_swatch: bool,
    spaces: &[Value],
    processors: &[Value],
    audio_count: usize,
    dma_count: usize,
    vector_count: usize,
    caps: &[String],
    debug_caps: Option<&Value>,
) -> Vec<DebugTab> {
    let mut tabs = vec![DebugTab { id: "telemetry".into(), label: "Telemetry".into(), supported: true, reason: None }];
    if !has_session {
        tabs.push(DebugTab { id: "cli".into(), label: "DianaSh CLI".into(), supported: true, reason: None });
        return tabs;
    }
    let unexposed = || Some("Not exposed by active core".to_owned());
    let has_tile_space = space_named(spaces, &["CHR", "VRAM"]).is_some();
    let tiles_ok = if let Some(dc) = debug_caps {
        !dc.get("tile_spaces").and_then(Value::as_array).is_none_or(Vec::is_empty) || has_tile_sheet || has_tile_pixels
    } else {
        has_tile_sheet || has_tile_pixels || (tilemap_stride > 0 && has_tile_space)
    };
    tabs.push(DebugTab { id: "tiles".into(), label: "Tiles".into(), supported: tiles_ok, reason: (!tiles_ok).then(unexposed).flatten() });

    let sprites_ok = if let Some(dc) = debug_caps {
        dc.get("has_oam_addr").and_then(Value::as_bool).unwrap_or(false) || max_sprites > 0 || sprite_count > 0
    } else {
        max_sprites > 0 || sprite_count > 0
    };
    tabs.push(DebugTab { id: "sprites".into(), label: "Sprites".into(), supported: sprites_ok, reason: (!sprites_ok).then(unexposed).flatten() });

    let tilemaps_ok = if let Some(dc) = debug_caps {
        dc.get("tilemap_layers").and_then(Value::as_u64).unwrap_or(0) > 0
    } else {
        tilemap_stride > 0 && space_named(spaces, &["VRAM", "CIRAM", "NAMETABLE"]).is_some()
    };
    tabs.push(DebugTab { id: "tilemaps".into(), label: "Tilemaps".into(), supported: tilemaps_ok, reason: (!tilemaps_ok).then(unexposed).flatten() });

    let palettes_ok = palette_count > 0 || has_palette_swatch;
    tabs.push(DebugTab { id: "palettes".into(), label: "Palettes".into(), supported: palettes_ok, reason: (!palettes_ok).then(unexposed).flatten() });

    let gfx_ok = if let Some(dc) = debug_caps {
        !dc.get("gfx_views").and_then(Value::as_array).is_none_or(Vec::is_empty)
    } else {
        space_named(spaces, &["VRAM", "TMEM", "FRAMEBUFFER", "RDRAM"]).is_some()
    };
    tabs.push(DebugTab { id: "gfx".into(), label: "VRAM / GFX".into(), supported: gfx_ok, reason: (!gfx_ok).then(unexposed).flatten() });

    let cpu_ok = !processors.is_empty();
    tabs.push(DebugTab { id: "cpu".into(), label: "CPU & Regs".into(), supported: cpu_ok, reason: (!cpu_ok).then(unexposed).flatten() });

    let mem_ok = !spaces.is_empty();
    tabs.push(DebugTab { id: "memory".into(), label: "Memory".into(), supported: mem_ok, reason: (!mem_ok).then(unexposed).flatten() });

    let audio_ok = audio_count > 0 || dma_count > 0 || vector_count > 0;
    tabs.push(DebugTab { id: "audio".into(), label: "Audio & DMA".into(), supported: audio_ok, reason: (!audio_ok).then(unexposed).flatten() });

    let bp_ok = !processors.is_empty() && caps.iter().any(|c| c == "breakpoints" || c == "watches");
    tabs.push(DebugTab { id: "breakpoints".into(), label: "BP & Watch".into(), supported: bp_ok, reason: (!bp_ok).then(unexposed).flatten() });

    tabs.push(DebugTab { id: "cli".into(), label: "DianaSh CLI".into(), supported: true, reason: None });
    tabs
}

/// Groups flat capabilities into the 6 Eclipse 2.0 Left Rail tools with `LT`/`RT` sub-tabs.
pub fn build_tool_groups(has_session: bool, architecture: &str, tabs: &[DebugTab], caps: &[String], has_units: bool) -> Vec<ToolGroup> {
    let find = |id: &str| tabs.iter().find(|t| t.id == id).cloned();
    let sup = |id: &str| find(id).is_some_and(|t| t.supported);
    let mk = |id: &str, label: &str, supported: bool| DebugTab {
        id: id.into(),
        label: label.into(),
        supported,
        reason: (!supported).then(|| "Not exposed by active core".to_owned()),
    };

    let mut groups = vec![
        ToolGroup {
            id: "telemetry".into(),
            section: "HOST & SHELL".into(),
            label: "System & Telemetry".into(),
            short_label: "Telemetry".into(),
            supported: true,
            default_tab: "telemetry".into(),
            sub_tabs: vec![mk("telemetry", "System & Core", true)],
        },
        ToolGroup {
            id: "cli".into(),
            section: "HOST & SHELL".into(),
            label: "DianaSh Console".into(),
            short_label: "DianaSh".into(),
            supported: true,
            default_tab: "cli".into(),
            sub_tabs: vec![mk("cli", "Console REPL", true)],
        },
    ];

    let cpu_ok = has_session && sup("cpu");
    let bp_ok = has_session && sup("breakpoints");
    let prof_ok = has_session && cpu_ok && caps.iter().any(|c| c == "coverage" || c == "call_stack");
    groups.push(ToolGroup {
        id: "cpu".into(),
        section: "EXECUTION & BUS".into(),
        label: "CPU & Disassembly".into(),
        short_label: "CPU".into(),
        supported: cpu_ok || bp_ok,
        default_tab: "cpu".into(),
        sub_tabs: vec![
            mk("cpu", "Disasm & Regs", cpu_ok),
            mk("breakpoints", "Breakpoints", bp_ok),
            mk("profile", "Coverage & Profile", prof_ok),
        ],
    });

    let mem_ok = has_session && sup("memory");
    let frz_ok = has_session && mem_ok && caps.iter().any(|c| c == "freezes" || c == "labels");
    groups.push(ToolGroup {
        id: "memory".into(),
        section: "EXECUTION & BUS".into(),
        label: "Memory Hex".into(),
        short_label: "Memory".into(),
        supported: mem_ok,
        default_tab: "memory".into(),
        sub_tabs: vec![
            mk("memory", "Hex & Poke", mem_ok),
            mk("freezes", "Freezes & Labels", frz_ok || mem_ok),
        ],
    });

    let ppu_subs = if architecture == "vram3d" {
        vec![
            mk("gfx", "VRAM / GPU", has_session && sup("gfx")),
            mk("palettes", "Palettes", has_session && sup("palettes")),
        ]
    } else {
        vec![
            mk("tilemaps", "Tilemaps", has_session && sup("tilemaps")),
            mk("tiles", "Tiles", has_session && sup("tiles")),
            mk("sprites", "Sprites", has_session && sup("sprites")),
            mk("palettes", "Palettes", has_session && sup("palettes")),
            mk("gfx", "VRAM / Display", has_session && sup("gfx")),
        ]
    };
    let ppu_ok = ppu_subs.iter().any(|s| s.supported);
    let ppu_default = ppu_subs.iter().find(|s| s.supported).map_or_else(|| ppu_subs[0].id.clone(), |s| s.id.clone());
    groups.push(ToolGroup {
        id: "ppu".into(),
        section: "VIDEO / GPU".into(),
        label: if architecture == "vram3d" { "GPU / VRAM Viewer".into() } else { "PPU / VRAM Viewer".into() },
        short_label: "PPU / GFX".into(),
        supported: ppu_ok,
        default_tab: ppu_default,
        sub_tabs: ppu_subs,
    });

    let aud_ok = has_session && sup("audio");
    let audio_any = aud_ok || (has_session && has_units);
    groups.push(ToolGroup {
        id: "audio".into(),
        section: "AUDIO & IO".into(),
        label: "Audio, DMA & Regs".into(),
        short_label: "Audio & IO".into(),
        supported: audio_any,
        default_tab: "audio".into(),
        sub_tabs: vec![
            mk("audio", "Mixer & Scopes", aud_ok),
            mk("dma", "DMA & Vectors", aud_ok),
            mk("units", "HW Units", has_session && (has_units || aud_ok)),
        ],
    });

    groups
}

/// Bytes per 8x8 tile for a given bit depth.
pub fn bytes_per_tile_for_bpp(bpp: u32) -> u32 {
    match bpp {
        1 => 8,
        2 => 16,
        4 => 32,
        8 => 64,
        _ => 32,
    }
}

fn palette_color_for(pal_colors: &[[u8; 4]], cidx: usize, transparent_zero: bool) -> [u8; 4] {
    if transparent_zero && cidx == 0 {
        return [0, 0, 0, 0];
    }
    if !pal_colors.is_empty() {
        pal_colors[cidx % pal_colors.len()]
    } else {
        let shade = ((cidx * 17).min(255)) as u8;
        [shade, shade, shade, 255]
    }
}

/// Decodes a grid of 8x8 tiles via `tile_pixels` + `palettes` into an RGBA8888 buffer.
pub fn synthesize_tile_atlas(
    source: &dyn DebugSource,
    space: &str,
    bpp: u32,
    cols: u32,
    max_tiles: u32,
    palettes: &[Value],
) -> Option<(Vec<u8>, i32, i32, u32)> {
    synthesize_tile_atlas_with_palette(source, space, bpp, cols, max_tiles, palettes, 0)
}

/// Decodes a grid of 8x8 tiles using the selected palette bank index.
pub fn synthesize_tile_atlas_with_palette(
    source: &dyn DebugSource,
    space: &str,
    bpp: u32,
    cols: u32,
    max_tiles: u32,
    palettes: &[Value],
    palette_bank: usize,
) -> Option<(Vec<u8>, i32, i32, u32)> {
    let bytes_per_tile = bytes_per_tile_for_bpp(bpp);
    let pal_colors = palettes.get(palette_bank).or_else(|| palettes.first()).map(parse_palette_rgba).unwrap_or_default();

    let mut tiles: Vec<Vec<u8>> = Vec::new();
    for i in 0..max_tiles {
        let addr = i * bytes_per_tile;
        let Ok(px) = source.tile_pixels(space, addr, bpp) else { break };
        if px.len() < 64 {
            break;
        }
        tiles.push(px);
    }
    if tiles.is_empty() {
        return None;
    }
    let cols = cols.max(1);
    let rows = (tiles.len() as u32).div_ceil(cols);
    let width = (cols * 8) as usize;
    let height = (rows * 8) as usize;
    let mut rgba = vec![0u8; width * height * 4];
    for (idx, tile) in tiles.iter().enumerate() {
        let tx = (idx as u32 % cols) as usize * 8;
        let ty = (idx as u32 / cols) as usize * 8;
        for py in 0..8 {
            for px in 0..8 {
                let cidx = tile[py * 8 + px] as usize;
                let color = palette_color_for(&pal_colors, cidx, false);
                let dst = ((ty + py) * width + (tx + px)) * 4;
                rgba[dst..dst + 4].copy_from_slice(&color);
            }
        }
    }
    Some((rgba, width as i32, height as i32, bytes_per_tile))
}

/// Synthesizes a full RGBA pixel tilemap canvas (`cols*8 x rows*8`) from `tilemap_layers` + `tile_pixels` + `palettes`.
pub fn synthesize_tilemap_render(
    source: &dyn DebugSource,
    layer: &Value,
    tile_space: &str,
    default_bpp: u32,
    palettes: &[Value],
) -> Option<(Vec<u8>, i32, i32)> {
    if tile_space.is_empty() {
        return None;
    }
    let cols = (layer.get("cols").and_then(Value::as_u64).unwrap_or(32).clamp(1, 64)) as usize;
    let rows = (layer.get("rows").and_then(Value::as_u64).unwrap_or(32).clamp(1, 64)) as usize;
    let entries = layer.get("entries").and_then(Value::as_array)?;
    if entries.is_empty() {
        return None;
    }
    let bpp = layer.get("bpp").and_then(Value::as_u64).map(|b| b as u32).filter(|b| matches!(b, 1 | 2 | 4 | 8)).unwrap_or(default_bpp);
    let bpt = bytes_per_tile_for_bpp(bpp);
    let tile_base = layer.get("tile_base").and_then(Value::as_u64).unwrap_or(0) as u32;
    let pal_banks: Vec<Vec<[u8; 4]>> = palettes.iter().map(parse_palette_rgba).collect();
    let width = cols * 8;
    let height = rows * 8;
    let mut rgba = vec![0u8; width * height * 4];
    let mut tile_cache: HashMap<u32, Option<Vec<u8>>> = HashMap::new();
    let mut rendered_any = false;

    for row in 0..rows {
        for col in 0..cols {
            let idx = row * cols + col;
            let Some(entry) = entries.get(idx) else { continue };
            let tile_idx = entry.get("tile").and_then(Value::as_u64).unwrap_or(0) as u32;
            let pal_idx = entry.get("palette").and_then(Value::as_u64).unwrap_or(0) as usize;
            let flip_x = entry.get("flip_x").and_then(Value::as_bool).unwrap_or(false);
            let flip_y = entry.get("flip_y").and_then(Value::as_bool).unwrap_or(false);
            let tile_addr = tile_base.wrapping_add(tile_idx.saturating_mul(bpt));
            let tile_px = tile_cache.entry(tile_addr).or_insert_with(|| {
                source.tile_pixels(tile_space, tile_addr, bpp).ok().filter(|p| p.len() >= 64)
            });
            let Some(px_data) = tile_px.as_ref() else { continue };
            rendered_any = true;
            let pal_colors = pal_banks.get(pal_idx % pal_banks.len().max(1)).map(Vec::as_slice).unwrap_or(&[]);
            for py in 0..8 {
                let sy = if flip_y { 7 - py } else { py };
                for px in 0..8 {
                    let sx = if flip_x { 7 - px } else { px };
                    let cidx = px_data[sy * 8 + sx] as usize;
                    let color = palette_color_for(pal_colors, cidx, false);
                    let dst = ((row * 8 + py) * width + (col * 8 + px)) * 4;
                    rgba[dst..dst + 4].copy_from_slice(&color);
                }
            }
        }
    }
    rendered_any.then_some((rgba, width as i32, height as i32))
}

/// Synthesizes a sprite thumbnail atlas (`16x16` cells) from `sprites` + `tile_pixels` + `palettes`.
pub fn synthesize_sprite_atlas(
    source: &dyn DebugSource,
    sprites: &[Value],
    default_tile_space: &str,
    default_bpp: u32,
    palettes: &[Value],
) -> Option<(Vec<u8>, i32, i32)> {
    if sprites.is_empty() {
        return None;
    }
    let count = sprites.len().min(128);
    let cols = SPRITE_ATLAS_COLS as usize;
    let cell = SPRITE_CELL_SIZE as usize;
    let rows = count.div_ceil(cols).max(1);
    let width = cols * cell;
    let height = rows * cell;
    let mut rgba = vec![0u8; width * height * 4];
    let pal_banks: Vec<Vec<[u8; 4]>> = palettes.iter().map(parse_palette_rgba).collect();
    let bpt = bytes_per_tile_for_bpp(default_bpp);
    let mut tile_cache: HashMap<(String, u32), Option<Vec<u8>>> = HashMap::new();
    let mut rendered_any = false;

    for (i, sp) in sprites.iter().take(count).enumerate() {
        let sp_space = sp.get("tile_space").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(default_tile_space);
        if sp_space.is_empty() {
            continue;
        }
        let tile = sp.get("tile").and_then(Value::as_u64).unwrap_or(0) as u32;
        let base_addr = sp.get("tile_addr").and_then(Value::as_u64).map(|a| a as u32).unwrap_or_else(|| tile.saturating_mul(bpt));
        let sw = (sp.get("width").and_then(Value::as_i64).unwrap_or(8).clamp(8, 16) as usize) / 8;
        let sh = (sp.get("height").and_then(Value::as_i64).unwrap_or(8).clamp(8, 16) as usize) / 8;
        let pal_idx = sp.get("palette").and_then(Value::as_u64).unwrap_or(0) as usize;
        let flip_x = sp.get("flip_x").and_then(Value::as_bool).unwrap_or(false);
        let flip_y = sp.get("flip_y").and_then(Value::as_bool).unwrap_or(false);
        let pal_colors = pal_banks.get(pal_idx % pal_banks.len().max(1)).map(Vec::as_slice).unwrap_or(&[]);

        let cell_x = (i % cols) * cell;
        let cell_y = (i / cols) * cell;
        let off_x = (cell - sw * 8) / 2;
        let off_y = (cell - sh * 8) / 2;

        for ty in 0..sh {
            let sty = if flip_y { sh - 1 - ty } else { ty };
            for tx in 0..sw {
                let stx = if flip_x { sw - 1 - tx } else { tx };
                let t_addr = base_addr.wrapping_add(((sty * sw + stx) as u32).saturating_mul(bpt));
                let key = (sp_space.to_owned(), t_addr);
                let tile_px = tile_cache.entry(key).or_insert_with(|| {
                    source.tile_pixels(sp_space, t_addr, default_bpp).ok().filter(|p| p.len() >= 64)
                });
                let Some(px_data) = tile_px.as_ref() else { continue };
                rendered_any = true;
                for py in 0..8 {
                    let sy = if flip_y { 7 - py } else { py };
                    for px in 0..8 {
                        let sx = if flip_x { 7 - px } else { px };
                        let cidx = px_data[sy * 8 + sx] as usize;
                        let color = palette_color_for(pal_colors, cidx, true);
                        let dx = cell_x + off_x + tx * 8 + px;
                        let dy = cell_y + off_y + ty * 8 + py;
                        let dst = (dy * width + dx) * 4;
                        rgba[dst..dst + 4].copy_from_slice(&color);
                    }
                }
            }
        }
    }
    rendered_any.then_some((rgba, width as i32, height as i32))
}

/// Synthesizes an `8x8` RGBA preview image for the currently probed tile or tilemap cell.
pub fn synthesize_probe_preview(
    source: &dyn DebugSource,
    space: &str,
    tile_addr: u32,
    bpp: u32,
    palettes: &[Value],
    palette_bank: usize,
) -> Option<(Vec<u8>, i32, i32)> {
    if space.is_empty() {
        return None;
    }
    let px_data = source.tile_pixels(space, tile_addr, bpp).ok().filter(|p| p.len() >= 64)?;
    let pal_colors = palettes.get(palette_bank).or_else(|| palettes.first()).map(parse_palette_rgba).unwrap_or_default();
    let mut rgba = vec![0u8; 64 * 4];
    for py in 0..8 {
        for px in 0..8 {
            let color = palette_color_for(&pal_colors, px_data[py * 8 + px] as usize, false);
            let dst = (py * 8 + px) * 4;
            rgba[dst..dst + 4].copy_from_slice(&color);
        }
    }
    Some((rgba, 8, 8))
}

/// Renders an oscilloscope waveform RGBA image from decoded `AudioPeek` PCM samples.
pub fn synthesize_audio_scope_samples(rate: u32, samples: &[i16]) -> Option<((Vec<u8>, i32, i32), u32, f32, usize)> {
    if samples.is_empty() {
        return None;
    }
    let mut peak = 0i32;
    for &s in samples {
        peak = peak.max(i32::from(s).abs());
    }
    let (w, h) = (480usize, 96usize);
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let grid_y = y == h / 2 || y == h / 4 || y == (3 * h) / 4;
        for x in 0..w {
            let dst = (y * w + x) * 4;
            if grid_y {
                rgba[dst..dst + 4].copy_from_slice(&[55, 68, 92, 160]);
            } else {
                rgba[dst..dst + 4].copy_from_slice(&[14, 18, 28, 255]);
            }
        }
    }
    let mut prev_y = h / 2;
    for x in 0..w {
        let idx = (x * samples.len()) / w;
        let s = f32::from(samples[idx.min(samples.len() - 1)]) / 32768.0;
        let y = (((1.0 - s) * 0.5) * (h as f32 - 2.0)).clamp(1.0, (h - 2) as f32) as usize;
        let (y0, y1) = (prev_y.min(y), prev_y.max(y));
        for yy in y0..=y1 {
            let dst = (yy * w + x) * 4;
            rgba[dst..dst + 4].copy_from_slice(&[245, 194, 107, 255]);
        }
        prev_y = y;
    }
    Some(((rgba, w as i32, h as i32), rate, peak as f32 / 32768.0, samples.len()))
}

/// Renders an oscilloscope waveform RGBA image from `audio_peek` (`[rate_u32_le, i16_samples...]`).
pub fn synthesize_audio_scope(raw: &[u8]) -> Option<((Vec<u8>, i32, i32), u32, f32, usize)> {
    if raw.len() < 8 {
        return None;
    }
    let rate = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let samples: Vec<i16> = raw[4..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    synthesize_audio_scope_samples(rate, &samples)
}

/// Strictly parses `TELEMETRY_PHASES` JSON arrays (`[{name, ms, percent, budget_ms}]`).
pub fn parse_core_phases(raw: Option<Value>) -> Vec<Value> {
    let Some(Value::Array(arr)) = raw else { return Vec::new() };
    arr.into_iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let name = obj.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())?;
            let ms = obj.get("ms").and_then(Value::as_f64);
            let pct = obj.get("percent").and_then(Value::as_f64);
            let budget_ms = obj.get("budget_ms").and_then(Value::as_f64).unwrap_or(0.0);
            if ms.is_none() && pct.is_none() {
                return None;
            }
            let ms_val = ms.unwrap_or(0.0);
            let pct_val = pct.unwrap_or_else(|| if budget_ms > 0.0 { (ms_val / budget_ms) * 100.0 } else { 0.0 });
            let percent_text = if ms_val > 0.0 {
                format!("{ms_val:.2} ms · {pct_val:.1}%")
            } else {
                format!("{pct_val:.1}%")
            };
            Some(json!({
                "name": name,
                "ms": ms_val,
                "percent": pct_val,
                "budget_ms": budget_ms,
                "percentText": percent_text,
                "ratio": (pct_val / 100.0).clamp(0.0, 1.0),
            }))
        })
        .collect()
}

/// Strictly parses `TELEMETRY_COUNTERS` JSON arrays (`[{name, label, unit, kind, value}]`).
pub fn parse_core_counters(raw: Option<Value>) -> Vec<Value> {
    let Some(Value::Array(arr)) = raw else { return Vec::new() };
    arr.into_iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let name = obj.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())?;
            let label = obj.get("label").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(name);
            let unit = obj.get("unit").and_then(Value::as_str).map(str::trim).unwrap_or("");
            let value = obj.get("value").and_then(Value::as_i64)?;
            let value_text = if unit.is_empty() { format!("{value}") } else { format!("{value} {unit}") };
            Some(json!({
                "name": name,
                "label": label,
                "unit": unit,
                "value": value,
                "valueText": value_text,
            }))
        })
        .collect()
}

/// Static keys and operation ids used by QML bindings without literal strings.
pub fn keys_json() -> Value {
    json!({
        "telemetry": "telemetry",
        "tiles": "tiles",
        "sprites": "sprites",
        "tilemaps": "tilemaps",
        "palettes": "palettes",
        "gfx": "gfx",
        "ppu": "ppu",
        "cpu": "cpu",
        "memory": "memory",
        "freezes": "freezes",
        "audio": "audio",
        "dma": "dma",
        "units": "units",
        "breakpoints": "breakpoints",
        "profile": "profile",
        "cli": "cli",
        "memSeek": "memSeek",
        "memPoke": "memPoke",
        "bpAdd": "bpAdd",
        "watchAdd": "watchAdd",
        "disasmSeek": "disasmSeek",
        "freezeVal": "freezeVal",
    })
}

/// Static run control operation ids used by QML bindings without literal strings.
pub fn ops_json() -> Value {
    json!({
        "pause": "pause",
        "resume": "resume",
        "step": "step",
        "stepOver": "stepOver",
        "stepOut": "stepOut",
        "stepFrame": "stepFrame"
    })
}

/// Static UI labels owned in Rust so `DebugEclipse.qml` and `DesktopDebug.qml` contain zero literal words.
pub fn labels_json() -> Value {
    let entries = [
        ("title", "System & Core Debug"),
        ("noSessionTitle", "No active emulation session"),
        ("noSessionHint", "Launch any game or open an empty console to inspect live hardware. System telemetry remains live."),
        ("unexposed", "Not exposed by active core"),
        ("inspectorHeading", "Context Inspector"),
        ("inspectorTab", "Inspector"),
        ("watchesTab", "Watches"),
        ("quickCliTab", "Quick CLI"),
        ("noProbe", "Select a tile, tilemap cell, sprite, swatch, instruction, or byte to inspect."),
        ("spaceLabel", "Space"),
        ("addrLabel", "Address"),
        ("physLabel", "Physical"),
        ("jumpMemBtn", "Jump Mem"),
        ("pokeBtn", "Poke"),
        ("freezeBtn", "Freeze"),
        ("watchBtn", "Watch R/W"),
        ("toggleBpBtn", "Toggle BP"),
        ("goPcBtn", "Go to PC"),
        ("seekBtn", "Seek"),
        ("refreshBtn", "Refresh"),
        ("autoRefreshOn", "Live: On"),
        ("autoRefreshOff", "Live: Off"),
        ("fullViewBtn", "Full Workbench"),
        ("dockCloseBtn", "Hide Debug"),
        ("backBtn", "Back"),
        ("pauseBtn", "Pause"),
        ("resumeBtn", "Resume"),
        ("stepBtn", "Step"),
        ("stepOverBtn", "Over"),
        ("stepOutBtn", "Out"),
        ("stepFrameBtn", "+1F"),
        ("haltedBadge", "HALTED"),
        ("runningBadge", "RUNNING"),
        ("idleBadge", "IDLE"),
        ("miniScreenLabel", "LIVE FRAME"),
        ("memorySpaceLabel", "Space"),
        ("memoryAddrPlaceholder", "Hex address (e.g. 0000)"),
        ("prevPageBtn", "◀ -256B"),
        ("nextPageBtn", "+256B ▶"),
        ("writePlaceholder", "Hex value"),
        ("writeBtn", "Poke"),
        ("cursorHeading", "Cursor Decode"),
        ("cpuLabel", "CPU"),
        ("regsHeading", "Registers"),
        ("disasmHeading", "Disassembly"),
        ("stackHeading", "Call Stack"),
        ("spritesHeading", "Sprites / OAM"),
        ("palettesHeading", "Palettes"),
        ("tilemapHeading", "Tilemap Canvas"),
        ("gfxHeading", "VRAM / Graphics Output"),
        ("audioHeading", "Audio Mixer"),
        ("scopeHeading", "Live Waveform (AUDIO_PEEK)"),
        ("dmaHeading", "DMA Channels"),
        ("vectorsHeading", "Interrupt Vectors"),
        ("unitsHeading", "Hardware Units"),
        ("bpHeading", "Breakpoints"),
        ("dataBpHeading", "Data Breakpoints"),
        ("watchHeading", "Watches"),
        ("freezesHeading", "Memory Freezes"),
        ("labelsHeading", "Symbol Labels"),
        ("coverageHeading", "Execution Coverage"),
        ("profileHeading", "Exclusive Profiler"),
        ("corePhasesHeading", "Core Frame Phases"),
        ("corePhasesEmpty", "No frame phase timing reported by active core."),
        ("coreCountersHeading", "Core Counters"),
        ("addBpBtn", "+ Code BP"),
        ("addDataBpBtn", "+ Data BP"),
        ("bpPlaceholder", "BP hex address (e.g. 8000)"),
        ("watchSpacePlaceholder", "Space (e.g. WRAM)"),
        ("watchAddrPlaceholder", "Watch hex address"),
        ("addWatchBtn", "+ Watch"),
        ("regNamePlaceholder", "Reg"),
        ("regValPlaceholder", "Hex value"),
        ("setRegBtn", "Set Reg"),
        ("cliPlaceholder", "Enter DianaSh command (spaces, regs, mem WRAM 0 32, sysinfo)..."),
        ("cliRunBtn", "Run"),
        ("keyboardBtn", "Keyboard"),
        ("hexPadApply", "Apply"),
        ("hexPadCancel", "Cancel"),
        ("hexPadClear", "Clear"),
        ("hexPadBack", "⌫"),
        ("muteOn", "Muted"),
        ("muteOff", "Active"),
        ("removeBtn", "Remove"),
        ("enableBtn", "Enable"),
        ("disableBtn", "Disable"),
        ("armBtn", "Arm"),
        ("disarmBtn", "Disarm"),
        ("clearBtn", "Clear"),
        ("dismissBtn", "Dismiss"),
        ("tileBppLabel", "BPP"),
        ("paletteBankLabel", "Pal"),
        ("zoomLabel", "Zoom"),
        ("colLabel", "Col"),
        ("rowLabel", "Row"),
        ("noDataLabel", "No entries exposed for this view."),
        ("layersLabel", "Layer"),
        ("gfxViewsLabel", "Hardware View"),
        ("scrollLabel", "Scroll"),
        ("tileJumpBtn", "View Tile Mem"),
        ("noCommandsLabel", "No pipeline commands recorded."),
        ("oamAddrLabel", "OAM Addr"),
        ("tileAddrLabel", "Tile Addr"),
        ("screenPreviewLabel", "Screen Layout (256×240)"),
        ("u8Label", "u8 / i8"),
        ("u16LeLabel", "u16 LE"),
        ("u16BeLabel", "u16 BE"),
        ("u32LeLabel", "u32 LE"),
        ("u32BeLabel", "u32 BE"),
        ("bpGutterMark", "●"),
        ("pcGutterMark", "▶"),
    ];
    let map: serde_json::Map<String, Value> = entries.into_iter().map(|(k, v)| (k.to_owned(), Value::String(v.to_owned()))).collect();
    Value::Object(map)
}

/// Snapshot document plus optional synthesized image buffers for `image://debug/`.
pub struct CollectedView {
    pub doc: Value,
    pub tile_atlas: Option<(Vec<u8>, i32, i32)>,
    pub tilemap_render: Option<(Vec<u8>, i32, i32)>,
    pub sprite_atlas: Option<(Vec<u8>, i32, i32)>,
    pub probe_preview: Option<(Vec<u8>, i32, i32)>,
    pub audio_scope: Option<(Vec<u8>, i32, i32)>,
    pub gfx_image: Option<(Vec<u8>, i32, i32)>,
    pub core_halted: bool,
    pub mem_buf: Vec<u8>,
}

/// Builds a complete workbench snapshot JSON (and optional tile atlas buffer) from a `DebugSource`.
pub fn collect_view(
    source: Option<&dyn DebugSource>,
    state: &mut WorkbenchState,
    paused: bool,
    auto_refresh: bool,
) -> (Value, Option<(Vec<u8>, i32, i32)>) {
    let collected = collect_workbench(source, state, paused, auto_refresh);
    (collected.doc, collected.tile_atlas)
}

#[allow(clippy::too_many_arguments)]
fn insert_workbench_nav(
    doc: &mut serde_json::Map<String, Value>,
    frame_text: &str,
    tabs: &[DebugTab],
    tools: &[ToolGroup],
    active_tool: &str,
    sub_tabs: &[DebugTab],
    active_tab: &str,
    panel_notice: &str,
) {
    doc.insert("frameText".into(), json!(frame_text));
    doc.insert("tabs".into(), json!(tabs));
    doc.insert("tools".into(), json!(tools));
    doc.insert("activeTool".into(), json!(active_tool));
    doc.insert("subTabs".into(), json!(sub_tabs));
    doc.insert("activeTab".into(), json!(active_tab));
    doc.insert("panelNotice".into(), json!(panel_notice));
}

/// Builds a tab-lazy workbench snapshot JSON plus synthesized PPU/Audio/GFX RGBA buffers.
pub fn collect_workbench(
    source: Option<&dyn DebugSource>,
    state: &mut WorkbenchState,
    paused: bool,
    auto_refresh: bool,
) -> CollectedView {
    let Some(src) = source else {
        state.selected_space.clear();
        state.tile_space.clear();
        state.tilemap_space.clear();
        state.sprite_space.clear();
        state.palette_space.clear();
        state.gfx_space.clear();
        state.selected_gfx_view.clear();
        state.tilemap_layer = 0;
        state.probe = None;
        let tabs = build_tabs(false, false, false, 0, 0, 0, 0, false, &[], &[], 0, 0, 0, &[], None);
        let tools = build_tool_groups(false, "generic", &tabs, &[], false);
        if !tabs.iter().any(|t| t.id == state.active_tab) {
            state.active_tab = "telemetry".to_owned();
        }
        let active_tool = tool_for_tab(&state.active_tab);
        let sub_tabs = tools.iter().find(|g| g.id == active_tool).map(|g| g.sub_tabs.clone()).unwrap_or_default();
        let mut doc = serde_json::Map::new();
        doc.insert("hasSession".into(), json!(false));
        doc.insert("paused".into(), json!(paused));
        doc.insert("halted".into(), json!(false));
        doc.insert("autoRefresh".into(), json!(auto_refresh));
        doc.insert("architecture".into(), json!("generic"));
        doc.insert("system".into(), json!(""));
        doc.insert("engine".into(), json!(""));
        doc.insert("byteOrder".into(), json!("little"));
        doc.insert("frame".into(), json!(0));
        insert_workbench_nav(
            &mut doc,
            "IDLE",
            &tabs,
            &tools,
            active_tool,
            &sub_tabs,
            &state.active_tab,
            "No active emulation session — launch any game or open an empty console to inspect live hardware.",
        );
        doc.insert("spaces".into(), json!([]));
        doc.insert("selectedSpace".into(), json!(""));
        doc.insert("memoryAddrHex".into(), json!("000000"));
        doc.insert("memorySeekLabel".into(), json!("Seek 000000"));
        doc.insert("memoryRows".into(), json!([]));
        doc.insert("memoryCursor".into(), json!({}));
        doc.insert("processors".into(), json!([]));
        doc.insert("selectedCpu".into(), json!(0));
        doc.insert("writableRegisters".into(), json!(false));
        doc.insert("pcHex".into(), json!(""));
        doc.insert("disasmCursor".into(), json!(0));
        doc.insert("registers".into(), json!([]));
        doc.insert("disasm".into(), json!([]));
        doc.insert("callStack".into(), json!([]));
        doc.insert("sprites".into(), json!([]));
        doc.insert("palettes".into(), json!([]));
        doc.insert("tilemapLayers".into(), json!([]));
        doc.insert("selectedTilemapLayer".into(), json!(0));
        doc.insert("tilemap".into(), json!({ "cells": [], "cols": 0, "rows": 0, "gridCols": 1, "stride": 0, "renderUrl": "" }));
        doc.insert("audioChannels".into(), json!([]));
        doc.insert("audioPeek".into(), json!({ "available": false, "rate": 0, "peak": 0.0, "samples": 0, "imageUrl": "" }));
        doc.insert("dmaChannels".into(), json!([]));
        doc.insert("vectors".into(), json!([]));
        doc.insert("hwUnits".into(), json!([]));
        doc.insert("corePhases".into(), json!([]));
        doc.insert("coreCounters".into(), json!([]));
        doc.insert("breakpoints".into(), json!({ "code": [], "data": [], "all": [] }));
        doc.insert("watches".into(), json!([]));
        doc.insert("freezes".into(), json!([]));
        doc.insert("labelsList".into(), json!([]));
        doc.insert("coverage".into(), json!({ "available": false, "armed": false, "percentText": "" }));
        doc.insert("profile".into(), json!({ "available": false, "profiling": false, "entries": [] }));
        doc.insert("gfxViews".into(), json!([]));
        doc.insert("selectedGfxView".into(), json!(""));
        doc.insert("gfxCmdCursor".into(), json!(0));
        doc.insert(
            "gfxView".into(),
            json!({
                "id": "", "label": "", "kind": "image", "isCommands": false, "hasSummary": false,
                "width": 0, "height": 0, "space": "", "title": "", "summary": "", "entries": [], "imageUrl": ""
            }),
        );
        doc.insert("inspector".into(), json!(state.probe));
        doc.insert("tileImageUrl".into(), json!(""));
        doc.insert("tilemapImageUrl".into(), json!(""));
        doc.insert("spriteAtlasUrl".into(), json!(""));
        doc.insert("paletteImageUrl".into(), json!(""));
        doc.insert("frameImageUrl".into(), json!(""));
        doc.insert("liveFrameUrl".into(), json!(""));
        doc.insert("cliHistory".into(), json!(state.cli_history));
        doc.insert("headerBadge".into(), json!("Telemetry"));
        doc.insert("runBadge".into(), json!("IDLE"));
        doc.insert("bppChoices".into(), json!([1, 2, 4, 8]));
        doc.insert("keys".into(), keys_json());
        doc.insert("ops".into(), ops_json());
        doc.insert("labels".into(), labels_json());
        doc.insert("eraseIcon".into(), json!(crate::search_eclipse::ERASE_ICON));
        return CollectedView {
            doc: Value::Object(doc),
            tile_atlas: None,
            tilemap_render: None,
            sprite_atlas: None,
            probe_preview: None,
            audio_scope: None,
            gfx_image: None,
            core_halted: false,
            mem_buf: Vec::new(),
        };
    };

    let info = src.info_json().unwrap_or_else(|_| json!({}));
    let debug_caps = src.debug_caps().ok().flatten();
    let system = info.get("system").and_then(Value::as_str).unwrap_or("").to_owned();
    let engine = info.get("engine").and_then(Value::as_str).unwrap_or("").to_owned();
    let byte_order = info.get("byte_order").and_then(Value::as_str).unwrap_or("little").to_owned();
    let big_endian = byte_order.eq_ignore_ascii_case("big");
    let frame = info.get("frame").and_then(Value::as_u64).unwrap_or(0);
    let max_sprites = info.get("max_sprites").and_then(Value::as_i64).unwrap_or(0);
    let tilemap_stride = info.get("tilemap_entry_stride").and_then(Value::as_i64).unwrap_or(0);
    let caps: Vec<String> = info
        .get("capabilities")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();

    let spaces = src.spaces().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let processors = src.processors().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    if !processors.is_empty() && !processors.iter().any(|p| p.get("index").and_then(Value::as_u64) == Some(u64::from(state.selected_cpu))) {
        state.selected_cpu = processors[0].get("index").and_then(Value::as_u64).unwrap_or(0) as u32;
    }
    let halt_info = if !processors.is_empty() { src.halt_state(state.selected_cpu).ok() } else { None };
    let core_halted = info.get("halted").and_then(Value::as_bool).unwrap_or(false)
        || halt_info.as_ref().is_some_and(|h| {
            let req = h.get("requested").and_then(Value::as_str).unwrap_or("");
            let broke = !h.get("last_break").and_then(Value::as_str).unwrap_or("").is_empty()
                || !h.get("last_data_break").and_then(Value::as_str).unwrap_or("").is_empty();
            broke && req != "resume"
        });
    let effective_paused = paused || core_halted;

    let active_tool_now = tool_for_tab(&state.active_tab);
    let need_ppu = active_tool_now == "ppu";
    let need_cpu = active_tool_now == "cpu" || state.active_tab == "tiles";
    let need_mem = active_tool_now == "memory" || state.active_tab == "tiles";
    let need_audio = active_tool_now == "audio";
    let need_telemetry = active_tool_now == "telemetry";

    let sprites_doc = if need_ppu || max_sprites > 0 { src.sprites().unwrap_or_else(|_| json!({ "sprites": [] })) } else { json!({ "sprites": [] }) };
    let sprites = sprites_doc.get("sprites").and_then(Value::as_array).cloned().unwrap_or_default();
    let palettes = if need_ppu || state.active_tab == "telemetry" {
        src.palettes().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
    } else {
        src.palettes().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
    };
    let audio_channels = src.audio_channels().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let dma_channels = if need_audio || caps.iter().any(|c| c == "dma_channels") {
        src.dma_channels().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
    } else {
        Vec::new()
    };
    let vectors = if need_audio || caps.iter().any(|c| c == "vectors") {
        src.vectors().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
    } else {
        Vec::new()
    };
    let tilemap_layers_raw = if need_ppu {
        src.tilemap_layers().ok().flatten().and_then(|v| v.as_array().cloned())
    } else {
        None
    };

    let packed_tile_sheet = if state.active_tab == "tiles" { src.tile_sheet().ok().flatten() } else { None };
    let has_tile_sheet = has_valid_packed_image(&packed_tile_sheet);
    let packed_pal_swatch = if state.active_tab == "palettes" { src.palette_swatch().ok().flatten() } else { None };
    let has_palette_swatch = has_valid_packed_image(&packed_pal_swatch);

    if let Some(dc) = debug_caps.as_ref() {
        let cap_tile_spaces: Vec<&str> = dc.get("tile_spaces").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        if cap_tile_spaces.is_empty() {
            state.tile_space.clear();
        } else if state.tile_space.is_empty() || !cap_tile_spaces.iter().any(|s| s.eq_ignore_ascii_case(&state.tile_space)) {
            state.tile_space = cap_tile_spaces[0].to_owned();
        }
    } else if state.tile_space.is_empty() || space_named(&spaces, &[&state.tile_space]).is_none() {
        state.tile_space = space_named(&spaces, &["CHR", "VRAM"]).unwrap_or("").to_owned();
    }
    if state.tilemap_space.is_empty() || space_named(&spaces, &[&state.tilemap_space]).is_none() {
        state.tilemap_space = space_named(&spaces, &["VRAM", "CIRAM", "NAMETABLE"]).unwrap_or("").to_owned();
    }
    state.sprite_space = space_named(&spaces, &["OAM", "SPRAM", "SPRITES"]).unwrap_or("").to_owned();
    state.palette_space = space_named(&spaces, &["CGRAM", "PALETTE", "CRAM", "PAL"]).unwrap_or("").to_owned();
    state.gfx_space = space_named(&spaces, &["VRAM", "TMEM", "FRAMEBUFFER", "RDRAM"]).unwrap_or("").to_owned();

    let bpp_choices: Vec<u64> = debug_caps
        .as_ref()
        .and_then(|dc| dc.get("tile_bpps").and_then(Value::as_array))
        .map(|a| a.iter().filter_map(Value::as_u64).collect::<Vec<_>>())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec![1, 2, 4, 8]);
    if !bpp_choices.contains(&u64::from(state.tile_bpp)) {
        state.tile_bpp = bpp_choices[0] as u32;
    }
    if !palettes.is_empty() {
        state.tile_palette = state.tile_palette.min(palettes.len() - 1);
    } else {
        state.tile_palette = 0;
    }

    // Tab-lazy tile atlas synthesis: only synthesize 128 tiles when Tiles tab is active.
    let mut synth_tile_atlas = None;
    let mut tile_bytes_per_tile = bytes_per_tile_for_bpp(state.tile_bpp);
    let mut tile_rows = 8u32;
    if has_tile_sheet {
        if let Some(buf) = packed_tile_sheet.as_ref() {
            if let Some(b) = buf.get(4..8) {
                let h = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                tile_rows = ((h / 8).max(1)) as u32;
            }
        }
    }
    let mut has_tile_pixels = false;
    if state.active_tab == "tiles" && !has_tile_sheet && !state.tile_space.is_empty() {
        if let Some((rgba, w, h, bpt)) =
            synthesize_tile_atlas_with_palette(src, &state.tile_space, state.tile_bpp, state.tile_cols, 128, &palettes, state.tile_palette)
        {
            has_tile_pixels = true;
            tile_bytes_per_tile = bpt;
            tile_rows = ((h / 8).max(1)) as u32;
            synth_tile_atlas = Some((rgba, w, h));
        }
    } else if !state.tile_space.is_empty() {
        has_tile_pixels = src.tile_pixels(&state.tile_space, 0, state.tile_bpp).is_ok_and(|px| px.len() >= 64);
    }

    let tabs = build_tabs(
        true,
        has_tile_sheet,
        has_tile_pixels,
        tilemap_stride,
        max_sprites,
        sprites.len(),
        palettes.len(),
        has_palette_swatch,
        &spaces,
        &processors,
        audio_channels.len(),
        dma_channels.len(),
        vectors.len(),
        &caps,
        debug_caps.as_ref(),
    );
    let architecture = debug_caps
        .as_ref()
        .and_then(|dc| dc.get("architecture").and_then(Value::as_str))
        .unwrap_or("generic")
        .to_owned();

    // Hardware unit registers (only fetched on units sub-tab; uses SessionService v1.6 units_json first).
    let mut hw_units = Vec::new();
    if state.active_tab == "units" {
        if let Ok(Some(Value::Array(units))) = src.units_json() {
            for unit in units {
                let uname = unit.get("name").and_then(Value::as_str).unwrap_or("Unit");
                if let Some(regs) = unit.get("registers").and_then(Value::as_array) {
                    hw_units.extend(format_unit_reg_entries(uname, regs.clone()));
                }
            }
        }
        if hw_units.is_empty() {
            for (kind, name) in [
                (TELEMETRY_VIDEO, "Video"),
                (TELEMETRY_APU, "APU"),
                (TELEMETRY_COPROCESSOR, "Coproc"),
            ] {
                if let Ok(Some(Value::Array(regs))) = src.telemetry_kind(kind) {
                    hw_units.extend(format_unit_reg_entries(name, regs));
                }
            }
        }
    }
    let tools = build_tool_groups(true, &architecture, &tabs, &caps, !hw_units.is_empty());
    let valid_tab = tabs.iter().any(|t| t.id == state.active_tab)
        || tools.iter().any(|g| g.sub_tabs.iter().any(|s| s.id == state.active_tab));
    if !valid_tab {
        state.active_tab = "telemetry".to_owned();
    }
    let active_tool = tool_for_tab(&state.active_tab);
    state.tool_subtabs.insert(active_tool.to_owned(), state.active_tab.clone());
    let sub_tabs = tools.iter().find(|g| g.id == active_tool).map(|g| g.sub_tabs.clone()).unwrap_or_default();

    // Memory page read
    if state.selected_space.is_empty() || !spaces.iter().any(|s| s.get("name").and_then(Value::as_str) == Some(state.selected_space.as_str())) {
        state.selected_space = spaces
            .iter()
            .find(|s| !s.get("side_effects").and_then(Value::as_bool).unwrap_or(false))
            .or_else(|| spaces.first())
            .and_then(|s| s.get("name").and_then(Value::as_str))
            .unwrap_or("")
            .to_owned();
    }
    let selected_space_info = spaces.iter().find(|s| s.get("name").and_then(Value::as_str) == Some(state.selected_space.as_str()));
    let side_effects = selected_space_info.and_then(|s| s.get("side_effects").and_then(Value::as_bool)).unwrap_or(false);
    let space_size = selected_space_info.and_then(|s| s.get("size").and_then(Value::as_u64)).unwrap_or(0);
    let mut mem_buf = vec![0u8; MEMORY_PAGE_BYTES];
    let mem_rows = if need_mem && !state.selected_space.is_empty() && !side_effects {
        let max_read = if space_size > 0 && u64::from(state.memory_addr) < space_size {
            ((space_size - u64::from(state.memory_addr)) as usize).min(MEMORY_PAGE_BYTES)
        } else if space_size == 0 {
            MEMORY_PAGE_BYTES
        } else {
            0
        };
        if max_read > 0 && src.space_read(&state.selected_space, state.memory_addr, &mut mem_buf[..max_read]).is_ok() {
            format_hex_rows(state.memory_addr, &mem_buf, max_read)
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let cursor_idx = state.memory_cursor.min(MEMORY_PAGE_BYTES.saturating_sub(1));
    let cursor_addr = state.memory_addr.wrapping_add(cursor_idx as u32);
    let b0 = mem_buf.get(cursor_idx).copied().unwrap_or(0);
    let b1 = mem_buf.get(cursor_idx + 1).copied().unwrap_or(0);
    let b2 = mem_buf.get(cursor_idx + 2).copied().unwrap_or(0);
    let b3 = mem_buf.get(cursor_idx + 3).copied().unwrap_or(0);
    let memory_cursor = json!({
        "offset": cursor_idx,
        "addr": cursor_addr,
        "addrHex": format!("{cursor_addr:06X}"),
        "u8": format!("0x{b0:02X} ({b0} / {})", b0 as i8),
        "u16le": format!("0x{:04X}", u16::from_le_bytes([b0, b1])),
        "u16be": format!("0x{:04X}", u16::from_be_bytes([b0, b1])),
        "u32le": format!("0x{:08X}", u32::from_le_bytes([b0, b1, b2, b3])),
        "u32be": format!("0x{:08X}", u32::from_be_bytes([b0, b1, b2, b3])),
    });
    if state.active_tab == "memory" && !mem_rows.is_empty() && state.probe.as_ref().is_none_or(|p| p.kind == "memory") {
        probe_memory_at(Some(src), state, &mem_buf, cursor_idx);
    }

    // CPU, disassembly, call stack, breakpoints, coverage, and profiler
    let active_cpu_obj = processors.iter().find(|p| p.get("index").and_then(Value::as_u64) == Some(u64::from(state.selected_cpu)));
    let pc = active_cpu_obj.and_then(|p| p.get("pc").and_then(Value::as_u64)).map(|v| v as u32);
    let code_space = active_cpu_obj.and_then(|p| p.get("code_space").and_then(Value::as_str));
    let writable_registers = active_cpu_obj.and_then(|p| p.get("writable_registers").and_then(Value::as_bool)).unwrap_or(false);

    let mut breakpoints = if !processors.is_empty() && (need_cpu || state.active_tab == "breakpoints") {
        src.bp_list(state.selected_cpu).unwrap_or_else(|_| json!({ "code": [], "data": [] }))
    } else {
        json!({ "code": [], "data": [] })
    };
    let mut bp_code_addrs = Vec::new();
    let mut bp_all = Vec::new();
    if let Some(obj) = breakpoints.as_object_mut() {
        let code_bps = format_bp_entries(obj.get("code").and_then(Value::as_array).cloned().unwrap_or_default(), false);
        for bp in &code_bps {
            if let Some(a) = bp.get("address").and_then(Value::as_u64) {
                bp_code_addrs.push(a);
            }
        }
        let data_bps = format_bp_entries(obj.get("data").and_then(Value::as_array).cloned().unwrap_or_default(), true);
        bp_all.extend(code_bps.iter().cloned());
        bp_all.extend(data_bps.iter().cloned());
        obj.insert("code".into(), Value::Array(code_bps));
        obj.insert("data".into(), Value::Array(data_bps));
        obj.insert("all".into(), Value::Array(bp_all));
    }
    let registers = if need_cpu && !processors.is_empty() {
        format_register_entries(src.registers(state.selected_cpu).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };
    let disasm_start = state.disasm_addr.or(pc).unwrap_or(0);
    let disasm = if need_cpu && !processors.is_empty() {
        format_disasm_entries(
            src.disassemble(state.selected_cpu, code_space, disasm_start, 32).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default(),
            pc,
            &bp_code_addrs,
        )
    } else {
        Vec::new()
    };
    let call_stack = if need_cpu && !processors.is_empty() {
        format_stack_entries(src.call_stack(state.selected_cpu, 16).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };
    let watches = format_watch_entries(src.watch_list().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default());
    let freezes = if active_tool == "memory" {
        format_freeze_entries(src.freezes().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };
    let labels_list = if active_tool == "memory" || active_tool == "cpu" {
        format_label_entries(src.labels().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };

    // Coverage & Profiler status (CPU / Profile)
    let coverage_doc = if active_tool == "cpu" && !processors.is_empty() {
        match src.coverage_status(state.selected_cpu).ok().flatten() {
            Some(v) => {
                let armed = v.get("armed").and_then(Value::as_bool).unwrap_or(false);
                let covered = v.get("covered").or_else(|| v.get("unique")).and_then(Value::as_u64).unwrap_or(0);
                let total = v.get("total").or_else(|| v.get("instructions")).and_then(Value::as_u64).unwrap_or(0);
                let pct = v.get("percent").and_then(Value::as_f64).unwrap_or_else(|| {
                    if total > 0 { (covered as f64 / total as f64) * 100.0 } else { 0.0 }
                });
                json!({
                    "available": true,
                    "armed": armed,
                    "covered": covered,
                    "total": total,
                    "percent": pct,
                    "percentText": format!("{pct:.1}% ({covered} PCs)"),
                })
            }
            None => json!({ "available": false, "armed": false, "percentText": "" }),
        }
    } else {
        json!({ "available": false, "armed": false, "percentText": "" })
    };
    let profile_doc = if state.active_tab == "profile" && !processors.is_empty() {
        let st_opt = src.profile_status(state.selected_cpu).ok().flatten();
        let hot = src.profile_hottest(state.selected_cpu, 32).ok().flatten().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        json!({
            "available": st_opt.is_some(),
            "profiling": st_opt.as_ref().and_then(|v| v.get("profiling").and_then(Value::as_bool)).unwrap_or(false),
            "instructions": st_opt.as_ref().and_then(|v| v.get("instructions").and_then(Value::as_i64)).unwrap_or(0),
            "depth": st_opt.as_ref().and_then(|v| v.get("depth").and_then(Value::as_i64)).unwrap_or(0),
            "entries": format_profile_entries(hot),
        })
    } else {
        json!({ "available": false, "profiling": false, "entries": [] })
    };

    // Core frame phases & telemetry counters (strict v1.6 TELEMETRY_PHASES / TELEMETRY_COUNTERS arrays).
    let core_phases = if need_telemetry { parse_core_phases(src.telemetry_phases().ok().flatten()) } else { Vec::new() };
    let core_counters = if need_telemetry { parse_core_counters(src.telemetry_counters().ok().flatten()) } else { Vec::new() };

    // Audio oscilloscope (Audio tab)
    state.serial = state.serial.wrapping_add(1);
    let serial = state.serial;
    let mut audio_scope = None;
    let audio_peek_doc = if state.active_tab == "audio" {
        if let Ok(Some(peek)) = src.audio_peek_samples() {
            if let Some((buf, rate, peak, count)) = synthesize_audio_scope_samples(peek.sample_rate, &peek.samples) {
                audio_scope = Some(buf);
                json!({
                    "available": true,
                    "rate": rate,
                    "rateText": format!("{rate} Hz"),
                    "peak": peak,
                    "peakText": format!("{:.0}%", (peak * 100.0).min(100.0)),
                    "samples": count,
                    "imageUrl": format!("image://debug/{serial}/audio_scope"),
                })
            } else {
                json!({ "available": false, "rate": 0, "peak": 0.0, "samples": 0, "imageUrl": "" })
            }
        } else {
            json!({ "available": false, "rate": 0, "peak": 0.0, "samples": 0, "imageUrl": "" })
        }
    } else {
        json!({ "available": false, "rate": 0, "peak": 0.0, "samples": 0, "imageUrl": "" })
    };

    // Sprite atlas synthesis (Sprites tab)
    let sprite_atlas = if state.active_tab == "sprites" {
        synthesize_sprite_atlas(src, &sprites, &state.tile_space, state.tile_bpp, &palettes)
    } else {
        None
    };
    let sprite_atlas_url = if sprite_atlas.is_some() { format!("image://debug/{serial}/sprite_atlas") } else { String::new() };
    let sprites_fmt = format_sprite_entries(sprites, serial, sprite_atlas.is_some());
    let palettes_fmt = format_palette_entries(palettes.clone());
    let dma_fmt = format_dma_entries(dma_channels);
    let vec_space = code_space.or_else(|| space_named(&spaces, &["CPUBUS", "BUS", "Z80BUS", "M68KBUS", "ROM", "WRAM"]));
    let vectors_fmt = format_vector_entries(vectors, Some(src), vec_space, big_endian);

    // Tilemap layers + full RGBA rendered tilemap synthesis
    let mut tilemap_render = None;
    let mut layer_summaries = Vec::new();
    let tilemap_probe = if let Some(layers) = tilemap_layers_raw.as_ref().filter(|l| !l.is_empty()) {
        state.tilemap_layer = state.tilemap_layer.min(layers.len().saturating_sub(1));
        for (idx, l) in layers.iter().enumerate() {
            let li = l.get("index").and_then(Value::as_u64).unwrap_or(idx as u64);
            let name = l.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let space = l.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
            let base = l.get("base_addr").and_then(Value::as_u64).unwrap_or(0);
            let cols = l.get("cols").and_then(Value::as_u64).unwrap_or(32);
            let rows = l.get("rows").and_then(Value::as_u64).unwrap_or(32);
            let bpp = l.get("bpp").and_then(Value::as_u64).unwrap_or(4);
            let sx = l.get("scroll_x").and_then(Value::as_i64).unwrap_or(0);
            let sy = l.get("scroll_y").and_then(Value::as_i64).unwrap_or(0);
            let enabled = l.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            layer_summaries.push(json!({
                "index": li,
                "name": name,
                "label": name,
                "space": space,
                "baseHex": format!("0x{base:04X}"),
                "cols": cols,
                "rows": rows,
                "bpp": bpp,
                "scrollX": sx,
                "scrollY": sy,
                "scrollText": format!("({sx}, {sy})"),
                "enabled": enabled,
            }));
        }
        let active = &layers[state.tilemap_layer];
        let l_space = active.get("space").and_then(Value::as_str).unwrap_or(&state.tilemap_space).to_owned();
        let l_base = active.get("base_addr").and_then(Value::as_u64).unwrap_or(0) as u32;
        let l_cols = active.get("cols").and_then(Value::as_u64).unwrap_or(32).max(1) as u32;
        let l_rows = active.get("rows").and_then(Value::as_u64).unwrap_or(32).max(1) as u32;
        let l_stride = active.get("stride").and_then(Value::as_u64).unwrap_or(tilemap_stride.max(1) as u64).max(1) as u32;
        let sx = active.get("scroll_x").and_then(Value::as_i64).unwrap_or(0);
        let sy = active.get("scroll_y").and_then(Value::as_i64).unwrap_or(0);
        state.tilemap_space = l_space.clone();
        state.tilemap_base = l_base;
        state.tilemap_cols = l_cols;
        state.tilemap_rows = l_rows;
        state.tilemap_cursor.0 = state.tilemap_cursor.0.min(l_cols.saturating_sub(1));
        state.tilemap_cursor.1 = state.tilemap_cursor.1.min(l_rows.saturating_sub(1));
        if state.active_tab == "tilemaps" {
            tilemap_render = synthesize_tilemap_render(src, active, &state.tile_space, state.tile_bpp, &palettes);
        }
        let entries = active.get("entries").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
        let grid_cols = l_cols.min(16);
        let grid_rows = l_rows.min(16);
        let mut cells = Vec::with_capacity((grid_cols * grid_rows) as usize);
        for row in 0..grid_rows {
            for col in 0..grid_cols {
                let idx = (row * l_cols + col) as usize;
                if let Some(e) = entries.get(idx) {
                    let addr = e.get("addr").and_then(Value::as_u64).unwrap_or(u64::from(l_base));
                    let tile = e.get("tile").and_then(Value::as_u64).unwrap_or(0);
                    let pal = e.get("palette").and_then(Value::as_u64).unwrap_or(0);
                    let fx = e.get("flip_x").and_then(Value::as_bool).unwrap_or(false);
                    let fy = e.get("flip_y").and_then(Value::as_bool).unwrap_or(false);
                    let pri = e.get("priority").and_then(Value::as_bool).unwrap_or(false);
                    let flags_str = format!("{}{}{}", if pri { "P" } else { "" }, if fx { "H" } else { "" }, if fy { "V" } else { "" });
                    let text = if flags_str.is_empty() { format!("{tile:03X} p{pal}") } else { format!("{tile:03X} p{pal} {flags_str}") };
                    cells.push(json!({ "col": col, "row": row, "addr": addr, "addrHex": format!("0x{addr:04X}"), "tile": tile, "palette": pal, "text": text }));
                }
            }
        }
        let cell_offset = state.tilemap_cursor.1.saturating_mul(l_cols).saturating_add(state.tilemap_cursor.0).saturating_mul(l_stride);
        let cell_addr = l_base.wrapping_add(cell_offset);
        let cur_idx = (state.tilemap_cursor.1 * l_cols + state.tilemap_cursor.0) as usize;
        let cur_text = entries.get(cur_idx).map(|e| {
            let tile = e.get("tile").and_then(Value::as_u64).unwrap_or(0);
            let pal = e.get("palette").and_then(Value::as_u64).unwrap_or(0);
            format!("Tile 0x{tile:03X} · Pal {pal}")
        }).unwrap_or_default();
        let render_url = if tilemap_render.is_some() { format!("image://debug/{serial}/tilemap_render") } else { String::new() };
        let (pw, ph) = tilemap_render.as_ref().map_or((l_cols * 8, l_rows * 8), |(_, w, h)| (*w as u32, *h as u32));
        json!({
            "space": l_space,
            "baseHex": format!("0x{l_base:06X}"),
            "cols": l_cols,
            "rows": l_rows,
            "pixelW": pw,
            "pixelH": ph,
            "viewportW": 256,
            "viewportH": 224,
            "scrollX": sx,
            "scrollY": sy,
            "gridCols": grid_cols,
            "stride": l_stride,
            "scrollText": format!("({sx}, {sy})"),
            "cursorCol": state.tilemap_cursor.0,
            "cursorRow": state.tilemap_cursor.1,
            "cellAddr": cell_addr,
            "cellAddrHex": format!("0x{cell_addr:06X}"),
            "text": cur_text,
            "renderUrl": render_url,
            "cells": cells,
        })
    } else if need_ppu && tilemap_stride > 0 && !state.tilemap_space.is_empty() {
        let s = tilemap_stride as u32;
        let cell_offset = state.tilemap_cursor.1.saturating_mul(state.tilemap_cols).saturating_add(state.tilemap_cursor.0).saturating_mul(s);
        let cell_addr = state.tilemap_base.wrapping_add(cell_offset);
        let decoded = src.tilemap_entry(&state.tilemap_space, cell_addr).ok();
        let mut cells = Vec::new();
        for row in 0..8u32 {
            for col in 0..8u32 {
                let addr = state.tilemap_base.wrapping_add((row * state.tilemap_cols + col) * s);
                let text = src
                    .tilemap_entry(&state.tilemap_space, addr)
                    .ok()
                    .and_then(|d| d.get("text").and_then(Value::as_str).map(str::to_owned))
                    .unwrap_or_else(|| format!("({col},{row})"));
                cells.push(json!({ "col": col, "row": row, "addrHex": format!("0x{addr:06X}"), "text": text }));
            }
        }
        json!({
            "space": state.tilemap_space,
            "baseHex": format!("0x{:06X}", state.tilemap_base),
            "cols": state.tilemap_cols,
            "rows": state.tilemap_rows,
            "pixelW": state.tilemap_cols * 8,
            "pixelH": state.tilemap_rows * 8,
            "viewportW": 256,
            "viewportH": 224,
            "scrollX": 0,
            "scrollY": 0,
            "gridCols": 8,
            "stride": tilemap_stride,
            "scrollText": "",
            "cursorCol": state.tilemap_cursor.0,
            "cursorRow": state.tilemap_cursor.1,
            "cellAddr": cell_addr,
            "cellAddrHex": format!("0x{cell_addr:06X}"),
            "text": decoded.as_ref().and_then(|d| d.get("text").and_then(Value::as_str)).unwrap_or(""),
            "renderUrl": "",
            "cells": cells,
        })
    } else {
        json!({ "stride": 0, "cols": 0, "rows": 0, "gridCols": 1, "text": "", "renderUrl": "", "cells": [] })
    };

    // Synthesize zoomed 8x Inspector preview for probed Tile / Tilemap / Sprite
    let mut probe_preview = None;
    if let Some(ref mut probe) = state.probe {
        if let Some(tile_addr) = probe.preview_tile {
            let p_space = if !probe.alt_space.is_empty() { &probe.alt_space } else { &state.tile_space };
            if let Some(buf) = synthesize_probe_preview(src, p_space, tile_addr, state.tile_bpp, &palettes, probe.preview_palette) {
                probe_preview = Some(buf);
                probe.preview_url = format!("image://debug/{serial}/probe_preview");
            }
        } else if let Some(sp_idx) = probe.preview_sprite {
            if sprite_atlas.is_some() {
                probe.preview_url = format!("image://debug/{serial}/sprite/{sp_idx}");
            }
        }
    }

    let active_tab_entry = tabs.iter().find(|t| t.id == state.active_tab)
        .or_else(|| sub_tabs.iter().find(|t| t.id == state.active_tab));
    let panel_notice = active_tab_entry.and_then(|t| if !t.supported { t.reason.clone() } else { None }).unwrap_or_default();

    let tile_image_url = if has_tile_sheet {
        format!("image://debug/{serial}/tile_sheet")
    } else if synth_tile_atlas.is_some() {
        format!("image://debug/{serial}/tile_atlas")
    } else {
        String::new()
    };
    let tilemap_image_url = if tilemap_render.is_some() { format!("image://debug/{serial}/tilemap_render") } else { String::new() };
    let palette_image_url = if has_palette_swatch { format!("image://debug/{serial}/palette_swatch") } else { String::new() };
    let frame_image_url = format!("image://debug/{serial}/frame");
    let live_frame_url = format!("image://debug/{serial}/live_frame");

    // Hardware graphics / pipeline views (only decoded when GFX tab is active)
    let gfx_views: Vec<Value> = debug_caps
        .as_ref()
        .and_then(|dc| dc.get("gfx_views").and_then(Value::as_array).cloned())
        .unwrap_or_else(|| {
            if state.gfx_space.is_empty() {
                Vec::new()
            } else {
                vec![json!({ "id": "framebuffer", "label": "Display Output", "kind": "image", "width": 0, "height": 0, "space": state.gfx_space })]
            }
        });
    if !gfx_views.iter().any(|v| v.get("id").and_then(Value::as_str) == Some(state.selected_gfx_view.as_str())) {
        state.selected_gfx_view = gfx_views.first().and_then(|v| v.get("id").and_then(Value::as_str)).unwrap_or("").to_owned();
    }
    let active_gfx_desc = gfx_views.iter().find(|v| v.get("id").and_then(Value::as_str) == Some(state.selected_gfx_view.as_str()));
    let gfx_kind = active_gfx_desc.and_then(|v| v.get("kind").and_then(Value::as_str)).unwrap_or("image").to_owned();
    let gfx_label = active_gfx_desc.and_then(|v| v.get("label").and_then(Value::as_str)).unwrap_or("").to_owned();
    let gfx_view_space = active_gfx_desc.and_then(|v| v.get("space").and_then(Value::as_str)).unwrap_or(&state.gfx_space).to_owned();
    let mut gfx_image = None;
    let mut gfx_title = gfx_label.clone();
    let mut gfx_summary = String::new();
    let mut gfx_entries = Vec::new();
    let mut gfx_image_url = if state.selected_gfx_view == "framebuffer" || state.selected_gfx_view.is_empty() {
        frame_image_url.clone()
    } else {
        String::new()
    };
    if state.active_tab == "gfx" && !state.selected_gfx_view.is_empty() {
        if let Ok(Some(raw_view)) = src.gfx_view(&state.selected_gfx_view) {
            if gfx_kind == "commands" {
                if let Ok(parsed) = serde_json::from_slice::<Value>(&raw_view) {
                    if let Some(t) = parsed.get("title").and_then(Value::as_str) {
                        gfx_title = t.to_owned();
                    }
                    gfx_summary = parsed.get("summary").and_then(Value::as_str).unwrap_or("").to_owned();
                    gfx_entries = parsed
                        .get("entries")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .map(|e| {
                                    let idx = e.get("index").and_then(Value::as_u64).unwrap_or(0);
                                    let addr = e.get("addr").and_then(Value::as_u64).unwrap_or(0);
                                    let space = e.get("space").and_then(Value::as_str).unwrap_or("");
                                    let op = e.get("opcode").and_then(Value::as_str).unwrap_or("");
                                    let name = e.get("name").and_then(Value::as_str).unwrap_or("");
                                    let details = e.get("details").and_then(Value::as_str).unwrap_or("");
                                    json!({
                                        "index": idx,
                                        "addr": addr,
                                        "addrHex": format!("0x{addr:06X}"),
                                        "space": space,
                                        "opcode": op,
                                        "name": name,
                                        "details": details,
                                        "summary": format!("#{idx:02}  0x{addr:06X}  {op} {name}  {details}"),
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                }
            } else if let Some(unpacked) = crate::pictures::unpack_rgba(raw_view) {
                gfx_image = Some(unpacked);
                gfx_image_url = format!("image://debug/{serial}/gfx_view");
            }
        }
    }

    let header_badge = if system.is_empty() {
        engine.clone()
    } else if engine.is_empty() {
        system.clone()
    } else {
        format!("{system} · {engine}")
    };
    let run_badge = if effective_paused { "HALTED" } else { "RUNNING" };
    let mut doc = serde_json::Map::new();
    doc.insert("hasSession".into(), json!(true));
    doc.insert("paused".into(), json!(effective_paused));
    doc.insert("halted".into(), json!(core_halted));
    doc.insert("autoRefresh".into(), json!(auto_refresh));
    doc.insert("architecture".into(), json!(architecture));
    doc.insert("system".into(), json!(system));
    doc.insert("engine".into(), json!(engine));
    doc.insert("byteOrder".into(), json!(byte_order));
    doc.insert("frame".into(), json!(frame));
    let frame_text = format!("{run_badge} · F#{frame}");
    insert_workbench_nav(&mut doc, &frame_text, &tabs, &tools, active_tool, &sub_tabs, &state.active_tab, &panel_notice);
    doc.insert("spaces".into(), json!(spaces));
    doc.insert("selectedSpace".into(), json!(state.selected_space));
    doc.insert("selectedSpaceSideEffects".into(), json!(side_effects));
    doc.insert("memoryAddrHex".into(), json!(format!("{:06X}", state.memory_addr)));
    doc.insert("memorySeekLabel".into(), json!(format!("Seek {:06X}", state.memory_addr)));
    doc.insert("memoryRows".into(), json!(mem_rows));
    doc.insert("memoryCursor".into(), json!(memory_cursor));
    doc.insert("processors".into(), json!(processors));
    doc.insert("selectedCpu".into(), json!(state.selected_cpu));
    doc.insert("writableRegisters".into(), json!(writable_registers));
    doc.insert("pcHex".into(), json!(pc.map(|v| format!("0x{v:06X}")).unwrap_or_default()));
    doc.insert("disasmCursor".into(), json!(state.disasm_cursor));
    doc.insert("registers".into(), json!(registers));
    doc.insert("disasm".into(), json!(disasm));
    doc.insert("callStack".into(), json!(call_stack));
    doc.insert("sprites".into(), json!(sprites_fmt));
    doc.insert("maxSprites".into(), json!(max_sprites));
    doc.insert("spriteCursor".into(), json!(state.sprite_cursor));
    doc.insert("palettes".into(), json!(palettes_fmt));
    doc.insert("paletteCursor".into(), json!(state.palette_cursor));
    doc.insert("paletteSwatchCursor".into(), json!(state.palette_swatch_cursor));
    doc.insert(
        "tileConfig".into(),
        json!({
            "space": state.tile_space,
            "bpp": state.tile_bpp,
            "bppSuffix": " BPP",
            "palette": state.tile_palette,
            "paletteLabel": format!("Pal {}", state.tile_palette),
            "paletteCount": palettes.len(),
            "zoom": state.tile_zoom,
            "cols": state.tile_cols,
            "rows": tile_rows,
            "bytesPerTile": tile_bytes_per_tile,
            "cursorCol": state.tile_cursor.0,
            "cursorRow": state.tile_cursor.1,
        }),
    );
    doc.insert("tilemapLayers".into(), json!(layer_summaries));
    doc.insert("selectedTilemapLayer".into(), json!(state.tilemap_layer));
    doc.insert("tilemap".into(), json!(tilemap_probe));
    doc.insert("audioChannels".into(), json!(audio_channels));
    doc.insert("audioCursor".into(), json!(state.audio_cursor));
    doc.insert("audioPeek".into(), json!(audio_peek_doc));
    doc.insert("dmaChannels".into(), json!(dma_fmt));
    doc.insert("dmaCursor".into(), json!(state.dma_cursor));
    doc.insert("vectors".into(), json!(vectors_fmt));
    doc.insert("vectorCursor".into(), json!(state.vector_cursor));
    doc.insert("hwUnits".into(), json!(hw_units));
    doc.insert("unitCursor".into(), json!(state.unit_cursor));
    doc.insert("corePhases".into(), json!(core_phases));
    doc.insert("coreCounters".into(), json!(core_counters));
    doc.insert("breakpoints".into(), json!(breakpoints));
    doc.insert("bpCursor".into(), json!(state.bp_cursor));
    doc.insert("watches".into(), json!(watches));
    doc.insert("watchCursor".into(), json!(state.watch_cursor));
    doc.insert("freezes".into(), json!(freezes));
    doc.insert("freezeCursor".into(), json!(state.freeze_cursor));
    doc.insert("labelsList".into(), json!(labels_list));
    doc.insert("coverage".into(), json!(coverage_doc));
    doc.insert("profile".into(), json!(profile_doc));
    doc.insert("gfxViews".into(), json!(gfx_views));
    doc.insert("selectedGfxView".into(), json!(state.selected_gfx_view));
    doc.insert("gfxCmdCursor".into(), json!(state.gfx_cmd_cursor));
    doc.insert(
        "gfxView".into(),
        json!({
            "id": state.selected_gfx_view,
            "label": gfx_label,
            "kind": gfx_kind,
            "isCommands": gfx_kind == "commands",
            "hasSummary": !gfx_summary.is_empty(),
            "space": gfx_view_space,
            "title": gfx_title,
            "summary": gfx_summary,
            "entries": gfx_entries,
            "imageUrl": gfx_image_url,
        }),
    );
    doc.insert("gfxMeta".into(), json!({ "space": gfx_view_space, "frameText": format!("Frame #{frame}") }));
    doc.insert("inspector".into(), json!(state.probe));
    doc.insert("tileImageUrl".into(), json!(tile_image_url));
    doc.insert("tilemapImageUrl".into(), json!(tilemap_image_url));
    doc.insert("spriteAtlasUrl".into(), json!(sprite_atlas_url));
    doc.insert("paletteImageUrl".into(), json!(palette_image_url));
    doc.insert("frameImageUrl".into(), json!(if gfx_kind == "image" && !gfx_image_url.is_empty() { gfx_image_url } else { frame_image_url }));
    doc.insert("liveFrameUrl".into(), json!(live_frame_url));
    doc.insert("cliHistory".into(), json!(state.cli_history));
    doc.insert("headerBadge".into(), json!(header_badge));
    doc.insert("runBadge".into(), json!(run_badge));
    doc.insert("bppChoices".into(), json!(bpp_choices));
    doc.insert("keys".into(), keys_json());
    doc.insert("ops".into(), ops_json());
    doc.insert("labels".into(), labels_json());
    doc.insert("eraseIcon".into(), json!(crate::search_eclipse::ERASE_ICON));
    CollectedView {
        doc: Value::Object(doc),
        tile_atlas: synth_tile_atlas,
        tilemap_render,
        sprite_atlas,
        probe_preview,
        audio_scope,
        gfx_image,
        core_halted,
        mem_buf,
    }
}

/// Probes the byte at `offset` in the current Memory Hex page and populates `state.probe`.
pub fn probe_memory_at(source: Option<&dyn DebugSource>, state: &mut WorkbenchState, mem_buf: &[u8], offset: usize) {
    let idx = offset.min(MEMORY_PAGE_BYTES.saturating_sub(1));
    state.memory_cursor = idx;
    let addr = state.memory_addr.wrapping_add(idx as u32);
    let b0 = mem_buf.get(idx).copied().unwrap_or(0);
    let b1 = mem_buf.get(idx + 1).copied().unwrap_or(0);
    let b2 = mem_buf.get(idx + 2).copied().unwrap_or(0);
    let b3 = mem_buf.get(idx + 3).copied().unwrap_or(0);
    let ascii = if (0x20..0x7F).contains(&b0) { format!("'{}'", b0 as char) } else { ".".to_owned() };
    let phys = resolve_physical_text(source, addr);
    state.probe = Some(ObjectProbe {
        kind: "memory".into(),
        title: format!("{} 0x{addr:06X}", state.selected_space),
        space: state.selected_space.clone(),
        addr,
        addr_hex: format!("0x{addr:06X}"),
        physical_text: phys,
        byte_len: 1,
        summary: format!("0x{b0:02X} ({b0} / {})  {ascii}", b0 as i8),
        details: vec![
            ("u8 / i8".into(), format!("0x{b0:02X} ({b0} / {})", b0 as i8)),
            ("Binary".into(), format!("{b0:08b}")),
            ("u16 LE / BE".into(), format!("0x{:04X} / 0x{:04X}", u16::from_le_bytes([b0, b1]), u16::from_be_bytes([b0, b1]))),
            ("u32 LE".into(), format!("0x{:08X}", u32::from_le_bytes([b0, b1, b2, b3]))),
            ("u32 BE".into(), format!("0x{:08X}", u32::from_be_bytes([b0, b1, b2, b3]))),
            ("ASCII".into(), ascii),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes a disassembly instruction row and populates `state.probe`.
pub fn probe_disasm_at(source: Option<&dyn DebugSource>, state: &mut WorkbenchState, disasm: &[Value], code_space: &str, idx: usize) {
    state.disasm_cursor = idx;
    let Some(row) = disasm.get(idx) else { return };
    let addr = row.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let bytes = row.get("bytesHex").and_then(Value::as_str).unwrap_or("").to_owned();
    let mnem = row.get("mnemonic").and_then(Value::as_str).unwrap_or("").to_owned();
    let ops = row.get("operands").and_then(Value::as_str).unwrap_or("").to_owned();
    let has_bp = row.get("hasBp").and_then(Value::as_bool).unwrap_or(false);
    let phys = resolve_physical_text(source, addr);
    state.probe = Some(ObjectProbe {
        kind: "disasm".into(),
        title: format!("{mnem} {ops}").trim().to_owned(),
        space: code_space.to_owned(),
        addr,
        addr_hex: format!("0x{addr:06X}"),
        physical_text: phys,
        byte_len: 1,
        summary: format!("0x{addr:06X}  {bytes}"),
        details: vec![
            ("Opcode".into(), bytes),
            ("Instruction".into(), format!("{mnem} {ops}").trim().to_owned()),
            ("Breakpoint".into(), if has_bp { "Armed".into() } else { "None".into() }),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes an audio channel entry and populates `state.probe`.
pub fn probe_audio_at(state: &mut WorkbenchState, channels: &[Value], idx: usize) {
    state.audio_cursor = idx;
    let Some(ch) = channels.get(idx) else { return };
    let num = ch.get("index").and_then(Value::as_u64).unwrap_or(idx as u64);
    let name = ch.get("name").and_then(Value::as_str).unwrap_or("Channel").to_owned();
    let muted = ch.get("muted").and_then(Value::as_bool).unwrap_or(false);
    let mut details = vec![
        ("Channel".into(), format!("#{num}")),
        ("Status".into(), if muted { "Muted".into() } else { "Active".into() }),
    ];
    if let Some(freq) = ch.get("frequency").and_then(Value::as_f64) {
        details.push(("Frequency".into(), format!("{freq:.1} Hz")));
    }
    if let Some(vol) = ch.get("volume").and_then(Value::as_f64) {
        details.push(("Volume".into(), format!("{vol:.0}%")));
    }
    state.probe = Some(ObjectProbe {
        kind: "audio".into(),
        title: name,
        summary: if muted { "Muted".into() } else { "Active".into() },
        details,
        ..ObjectProbe::default()
    });
}

/// Probes a DMA channel row and populates `state.probe`.
pub fn probe_dma_at(state: &mut WorkbenchState, dmas: &[Value], idx: usize, default_space: &str) {
    state.dma_cursor = idx;
    let Some(d) = dmas.get(idx) else { return };
    let ch = d.get("channelIndex").or_else(|| d.get("index")).and_then(Value::as_u64).unwrap_or(idx as u64);
    let src = d.get("source").and_then(Value::as_u64).unwrap_or(0) as u32;
    let dst = d.get("destination").and_then(Value::as_u64).unwrap_or(0) as u32;
    let dst_text = d.get("destText").and_then(Value::as_str).unwrap_or("").to_owned();
    let size = d.get("size").and_then(Value::as_u64).unwrap_or(0) as u32;
    let mode = d.get("modeText").and_then(Value::as_str).unwrap_or("DMA").to_owned();
    state.probe = Some(ObjectProbe {
        kind: "dma".into(),
        title: format!("DMA Channel #{ch}"),
        space: default_space.to_owned(),
        addr: src,
        addr_hex: format!("0x{src:06X}"),
        alt_space: default_space.to_owned(),
        alt_addr: dst,
        alt_addr_hex: format!("0x{dst:06X}"),
        alt_label: "Destination".into(),
        byte_len: size.max(1),
        summary: format!("{mode} · 0x{size:X} bytes"),
        details: vec![
            ("Mode".into(), mode),
            ("Source".into(), format!("0x{src:06X}")),
            ("Destination".into(), dst_text),
            ("Transfer Size".into(), format!("0x{size:X} ({size} B)")),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes an interrupt vector row and populates `state.probe`.
pub fn probe_vector_at(state: &mut WorkbenchState, vectors: &[Value], idx: usize, code_space: &str) {
    state.vector_cursor = idx;
    let Some(v) = vectors.get(idx) else { return };
    let name = v.get("name").and_then(Value::as_str).unwrap_or("VEC").to_owned();
    let addr = v.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let target = v.get("target").and_then(Value::as_u64).unwrap_or(0) as u32;
    let mode = v.get("mode").and_then(Value::as_str).unwrap_or("").to_owned();
    let jump_addr = if target != 0 { target } else { addr };
    state.probe = Some(ObjectProbe {
        kind: "vector".into(),
        title: format!("Vector {name}"),
        space: code_space.to_owned(),
        addr: jump_addr,
        addr_hex: format!("0x{jump_addr:06X}"),
        alt_space: code_space.to_owned(),
        alt_addr: addr,
        alt_addr_hex: format!("0x{addr:04X}"),
        alt_label: "Vector Slot".into(),
        byte_len: 2,
        summary: format!("0x{addr:04X} -> 0x{target:06X}"),
        details: vec![
            ("Vector Slot".into(), format!("0x{addr:04X}")),
            ("Handler PC".into(), format!("0x{target:06X}")),
            ("Mode".into(), if mode.is_empty() { "Native".into() } else { mode }),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes a breakpoint row and populates `state.probe`.
pub fn probe_bp_at(state: &mut WorkbenchState, bps: &[Value], idx: usize, code_space: &str) {
    state.bp_cursor = idx;
    let Some(bp) = bps.get(idx) else { return };
    let id = bp.get("id").and_then(Value::as_u64).unwrap_or(0);
    let addr = bp.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let space = bp.get("space").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(code_space).to_owned();
    let kind = bp.get("kindText").and_then(Value::as_str).unwrap_or("EXEC").to_owned();
    let enabled = bp.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    let cond = bp.get("conditionText").and_then(Value::as_str).unwrap_or("").to_owned();
    let mut details = vec![
        ("Type".into(), kind.clone()),
        ("Status".into(), if enabled { "Enabled".into() } else { "Disabled".into() }),
    ];
    if !cond.is_empty() {
        details.push(("Condition".into(), cond));
    }
    state.probe = Some(ObjectProbe {
        kind: "breakpoint".into(),
        title: format!("Breakpoint #{id}"),
        space,
        addr,
        addr_hex: format!("0x{addr:06X}"),
        byte_len: 1,
        summary: format!("{kind} · 0x{addr:06X}"),
        details,
        ..ObjectProbe::default()
    });
}

/// Probes a watch row and populates `state.probe`.
pub fn probe_watch_at(state: &mut WorkbenchState, watches: &[Value], idx: usize) {
    state.watch_cursor = idx;
    let Some(w) = watches.get(idx) else { return };
    let id = w.get("id").and_then(Value::as_u64).unwrap_or(0);
    let space = w.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
    let addr = w.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let len = w.get("length").and_then(Value::as_u64).unwrap_or(1) as u32;
    state.probe = Some(ObjectProbe {
        kind: "watch".into(),
        title: format!("Watch #{id}"),
        space: space.clone(),
        addr,
        addr_hex: format!("0x{addr:06X}"),
        byte_len: len,
        summary: format!("{space} 0x{addr:06X} ({len}B)"),
        details: vec![
            ("Space".into(), space),
            ("Length".into(), format!("{len} bytes")),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes a hardware unit register row and populates `state.probe`.
pub fn probe_unit_reg(state: &mut WorkbenchState, units: &[Value], idx: usize) {
    state.unit_cursor = idx;
    let Some(u) = units.get(idx) else { return };
    let unit = u.get("unit").and_then(Value::as_str).unwrap_or("HW").to_owned();
    let name = u.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
    let hex = u.get("valueHex").and_then(Value::as_str).unwrap_or("0x00").to_owned();
    let bin = u.get("binText").and_then(Value::as_str).unwrap_or("").to_owned();
    let mut details = vec![("Unit".into(), unit.clone()), ("Value".into(), hex.clone())];
    if !bin.is_empty() {
        details.push(("Bits".into(), bin));
    }
    state.probe = Some(ObjectProbe {
        kind: "unit_reg".into(),
        title: format!("{unit}.{name}"),
        summary: hex,
        details,
        ..ObjectProbe::default()
    });
}

/// Probes a tile in the tile atlas and populates `state.probe` with its space and byte address.
pub fn probe_tile_at(source: Option<&dyn DebugSource>, state: &mut WorkbenchState, col: u32, row: u32) {
    state.tile_cursor = (col, row);
    let bpt = bytes_per_tile_for_bpp(state.tile_bpp);
    let idx = row.saturating_mul(state.tile_cols.max(1)).saturating_add(col);
    let addr = idx.saturating_mul(bpt);
    let space = state.tile_space.clone();
    let phys = resolve_physical_text(source, addr);
    state.probe = Some(ObjectProbe {
        kind: "tile".into(),
        title: format!("Tile #{idx}"),
        space,
        addr,
        addr_hex: format!("0x{addr:06X}"),
        physical_text: phys,
        byte_len: bpt,
        summary: format!("{}bpp · {bpt} bytes · ({col}, {row})", state.tile_bpp),
        preview_tile: Some(addr),
        preview_palette: state.tile_palette,
        details: vec![
            ("Tile Index".into(), format!("#{idx} (0x{idx:03X})")),
            ("Format".into(), format!("{} bpp", state.tile_bpp)),
            ("Size".into(), format!("{bpt} bytes")),
            ("Grid".into(), format!("col {col}, row {row}")),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes a tilemap cell `(col, row)` and populates `state.probe`.
pub fn probe_tilemap_at(source: Option<&dyn DebugSource>, state: &mut WorkbenchState, col: u32, row: u32, stride: u32) {
    state.tilemap_cursor = (col, row);
    let s = stride.max(1);
    let addr = state.tilemap_base.wrapping_add(row.saturating_mul(state.tilemap_cols).saturating_add(col).saturating_mul(s));
    let space = state.tilemap_space.clone();
    let decoded = if space.is_empty() { None } else { source.and_then(|src| src.tilemap_entry(&space, addr).ok()) };
    let text = decoded.as_ref().and_then(|v| v.get("text").and_then(Value::as_str)).unwrap_or("").to_owned();
    let phys = resolve_physical_text(source, addr);
    let mut tile_addr_opt = None;
    let mut pal_idx = state.tile_palette;
    if let Some(src) = source {
        if let Ok(Some(Value::Array(layers))) = src.tilemap_layers() {
            if let Some(layer) = layers.get(state.tilemap_layer) {
                let cols = layer.get("cols").and_then(Value::as_u64).unwrap_or(u64::from(state.tilemap_cols)).max(1) as u32;
                let bpp = layer.get("bpp").and_then(Value::as_u64).map(|b| b as u32).unwrap_or(state.tile_bpp);
                let tbase = layer.get("tile_base").and_then(Value::as_u64).unwrap_or(0) as u32;
                if let Some(e) = layer.get("entries").and_then(Value::as_array).and_then(|a| a.get((row * cols + col) as usize)) {
                    let tile = e.get("tile").and_then(Value::as_u64).unwrap_or(0) as u32;
                    pal_idx = e.get("palette").and_then(Value::as_u64).unwrap_or(0) as usize;
                    tile_addr_opt = Some(tbase.wrapping_add(tile.saturating_mul(bytes_per_tile_for_bpp(bpp))));
                }
            }
        }
    }
    state.probe = Some(ObjectProbe {
        kind: "tilemap".into(),
        title: format!("Map Cell ({col}, {row})"),
        space,
        addr,
        addr_hex: format!("0x{addr:06X}"),
        alt_space: if tile_addr_opt.is_some() { state.tile_space.clone() } else { String::new() },
        alt_addr: tile_addr_opt.unwrap_or(0),
        alt_addr_hex: tile_addr_opt.map(|a| format!("0x{a:06X}")).unwrap_or_default(),
        alt_label: if tile_addr_opt.is_some() { "Tile VRAM".into() } else { String::new() },
        physical_text: phys,
        byte_len: s,
        summary: if text.is_empty() { format!("Stride {s}B · Pal {pal_idx}") } else { text.clone() },
        preview_tile: tile_addr_opt,
        preview_palette: pal_idx,
        details: vec![
            ("Cell".into(), format!("({col}, {row})")),
            ("Stride".into(), format!("{s} bytes")),
            ("Decoded".into(), text),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes sprite `idx` from the last sprite list and populates `state.probe`.
pub fn probe_sprite(state: &mut WorkbenchState, sprites: &[Value], idx: usize) {
    state.sprite_cursor = idx;
    let Some(s) = sprites.get(idx) else { return };
    let index = s.get("index").and_then(Value::as_u64).unwrap_or(idx as u64);
    let x = s.get("x").and_then(Value::as_i64).unwrap_or(0);
    let y = s.get("y").and_then(Value::as_i64).unwrap_or(0);
    let w = s.get("width").and_then(Value::as_i64).unwrap_or(8);
    let h = s.get("height").and_then(Value::as_i64).unwrap_or(8);
    let tile = s.get("tile").and_then(Value::as_u64).unwrap_or(0);
    let pal = s.get("palette").and_then(Value::as_i64).unwrap_or(0);
    let prio = s.get("priority").and_then(Value::as_i64).unwrap_or(0);
    let oam_addr = s.get("oam_addr").and_then(Value::as_u64).map(|v| v as u32).unwrap_or_else(|| (index as u32).saturating_mul(4));
    let oam_space = s.get("oam_space").and_then(Value::as_str).filter(|v| !v.is_empty()).unwrap_or(&state.sprite_space).to_owned();
    let tile_addr_opt = s.get("tile_addr").and_then(Value::as_u64).map(|v| v as u32);
    let tile_space = s.get("tile_space").and_then(Value::as_str).filter(|v| !v.is_empty()).unwrap_or(&state.tile_space).to_owned();
    let (alt_space, alt_addr, alt_addr_hex, alt_label) = match tile_addr_opt {
        Some(a) if !tile_space.is_empty() => (tile_space, a, format!("0x{a:06X}"), "Tile Memory".to_owned()),
        _ => (String::new(), 0, String::new(), String::new()),
    };
    let mut details = vec![
        ("Position".into(), format!("({x}, {y})")),
        ("Size".into(), format!("{w}×{h}")),
        ("Tile".into(), format!("0x{tile:03X}")),
        ("Palette / Prio".into(), format!("Pal {pal} · Prio {prio}")),
        ("OAM Addr".into(), if oam_space.is_empty() { format!("0x{oam_addr:04X}") } else { format!("{oam_space} 0x{oam_addr:04X}") }),
    ];
    if let Some(ta) = tile_addr_opt {
        let label = if alt_space.is_empty() { format!("0x{ta:06X}") } else { format!("{alt_space} 0x{ta:06X}") };
        details.push(("Tile Addr".into(), label));
    }
    state.probe = Some(ObjectProbe {
        kind: "sprite".into(),
        title: format!("Sprite #{index}"),
        space: oam_space,
        addr: oam_addr,
        addr_hex: format!("0x{oam_addr:04X}"),
        alt_space,
        alt_addr,
        alt_addr_hex,
        alt_label,
        physical_text: String::new(),
        byte_len: 4,
        summary: format!("({x}, {y}) · {w}×{h} · Tile 0x{tile:03X} · Pal {pal}"),
        preview_sprite: Some(idx),
        preview_tile: tile_addr_opt,
        preview_palette: pal.max(0) as usize,
        details,
        ..ObjectProbe::default()
    });
}

/// Probes a pipeline command entry (PS1 GP0 / N64 RDP) and populates `state.probe`.
pub fn probe_gfx_command(state: &mut WorkbenchState, entries: &[Value], idx: usize) {
    state.gfx_cmd_cursor = idx;
    let Some(e) = entries.get(idx) else { return };
    let cmd_idx = e.get("index").and_then(Value::as_u64).unwrap_or(idx as u64);
    let addr = e.get("addr").and_then(Value::as_u64).unwrap_or(0) as u32;
    let space = e.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
    let op = e.get("opcode").and_then(Value::as_str).unwrap_or("");
    let name = e.get("name").and_then(Value::as_str).unwrap_or("CMD");
    let details_txt = e.get("details").and_then(Value::as_str).unwrap_or("").to_owned();
    state.probe = Some(ObjectProbe {
        kind: "gfx_cmd".into(),
        title: format!("Cmd #{cmd_idx} · {name}"),
        space,
        addr,
        addr_hex: format!("0x{addr:06X}"),
        byte_len: 4,
        summary: if op.is_empty() { name.to_owned() } else { format!("{op} · {name}") },
        details: vec![
            ("Opcode".into(), op.to_owned()),
            ("Operation".into(), name.to_owned()),
            ("Args".into(), details_txt),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes palette bank `idx` (defaulting to swatch 0) and populates `state.probe`.
pub fn probe_palette(state: &mut WorkbenchState, palettes: &[Value], idx: usize) {
    probe_palette_swatch(state, palettes, idx, 0);
}

/// Probes individual palette swatch `(bank_idx, color_idx)` and populates `state.probe`.
pub fn probe_palette_swatch(state: &mut WorkbenchState, palettes: &[Value], bank_idx: usize, color_idx: usize) {
    state.palette_cursor = bank_idx;
    let Some(p) = palettes.get(bank_idx) else { return };
    let pal_idx = p.get("index").and_then(Value::as_u64).unwrap_or(bank_idx as u64);
    let colors = parse_palette_rgba(p);
    let clamped_ci = if colors.is_empty() { 0 } else { color_idx.min(colors.len() - 1) };
    state.palette_swatch_cursor = clamped_ci;
    let stride = if state.palette_space.eq_ignore_ascii_case("PALETTE") { 1u32 } else { 2u32 };
    let base = (pal_idx as u32).saturating_mul((colors.len() as u32).max(1) * stride);
    let addr = base.saturating_add((clamped_ci as u32).saturating_mul(stride));
    let [r, g, b, _] = colors.get(clamped_ci).copied().unwrap_or([0, 0, 0, 255]);
    let css = format!("#{r:02X}{g:02X}{b:02X}");
    let bgr555 = ((u16::from(b >> 3)) << 10) | ((u16::from(g >> 3)) << 5) | u16::from(r >> 3);
    state.probe = Some(ObjectProbe {
        kind: "palette".into(),
        title: format!("Palette #{pal_idx} · Color #{clamped_ci}"),
        space: state.palette_space.clone(),
        addr,
        addr_hex: format!("0x{addr:04X}"),
        physical_text: String::new(),
        byte_len: stride,
        summary: format!("{css} · RGB({r},{g},{b}) · BGR555 0x{bgr555:04X}"),
        swatch_css: css.clone(),
        details: vec![
            ("Palette Bank".into(), format!("#{pal_idx} ({} colors)", colors.len())),
            ("Color Index".into(), format!("#{clamped_ci}")),
            ("RGB888".into(), format!("{css} ({r}, {g}, {b})")),
            ("Native 15-bit".into(), format!("0x{bgr555:04X}")),
        ],
        ..ObjectProbe::default()
    });
}

fn resolve_physical_text(source: Option<&dyn DebugSource>, addr: u32) -> String {
    let Some(src) = source else { return String::new() };
    let Ok(Some(v)) = src.resolve_physical(addr) else { return String::new() };
    let space = v.get("space").and_then(Value::as_str).unwrap_or("");
    let offset = v.get("offset").and_then(Value::as_u64).unwrap_or(0);
    if space.is_empty() { String::new() } else { format!("{space} + 0x{offset:06X}") }
}

/// Executes a step/run control op (`resume`, `step`, `stepOver`, `stepOut`, `stepFrame`) via `SessionService`.
pub fn dispatch_run_op(rt: &Runtime, sid: SessionId, op: &str, cpu: u32) -> Result<(), String> {
    let svc = rt.session_service(sid, 0).map_err(|e| e.to_string())?;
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

/// Installs a write watch on `probe`.
pub fn watch_probe(src: &dyn DebugSource, probe: &ObjectProbe, _cpu: u32) -> Result<i64, String> {
    if probe.space.is_empty() {
        return Err("No addressable memory space exposed for this object.".to_owned());
    }
    src.watch_add(&probe.space, probe.addr, probe.byte_len.max(1), WATCH_WRITE)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeDebug {
        has_tiles: bool,
        has_sprites: bool,
        has_palettes: bool,
        stride: i64,
        spaces: Vec<Value>,
        processors: Vec<Value>,
        ram: Vec<u8>,
        caps_json: Option<Value>,
        layers_json: Option<Value>,
        sprite_list: Option<Value>,
        gfx_views_data: Vec<(&'static str, Vec<u8>)>,
        stack_rows: Vec<Value>,
        dma_rows: Vec<Value>,
        vector_rows: Vec<Value>,
    }

    impl Default for FakeDebug {
        fn default() -> Self {
            Self {
                has_tiles: false,
                has_sprites: false,
                has_palettes: false,
                stride: 0,
                spaces: vec![json!({ "name": "WRAM", "size": 512, "writable": true, "side_effects": false })],
                processors: vec![],
                ram: (0..=255u8).collect(),
                caps_json: None,
                layers_json: None,
                sprite_list: None,
                gfx_views_data: vec![],
                stack_rows: vec![],
                dma_rows: vec![],
                vector_rows: vec![],
            }
        }
    }

    impl DebugSource for FakeDebug {
        fn info_json(&self) -> Result<Value, String> {
            Ok(json!({
                "system": if self.processors.is_empty() { "libretro" } else { "snes" },
                "engine": if self.processors.is_empty() { "Libretro" } else { "Venus" },
                "byte_order": "little",
                "frame": 42,
                "max_sprites": if self.has_sprites { 128 } else { 0 },
                "tilemap_entry_stride": self.stride,
                "capabilities": if self.processors.is_empty() { vec!["freezes"] } else { vec!["breakpoints", "watches", "dma_channels", "vectors"] },
            }))
        }
        fn spaces(&self) -> Result<Value, String> {
            Ok(Value::Array(self.spaces.clone()))
        }
        fn space_read(&self, _space: &str, addr: u32, out: &mut [u8]) -> Result<(), String> {
            let start = (addr as usize).min(self.ram.len());
            let n = out.len().min(self.ram.len() - start);
            out[..n].copy_from_slice(&self.ram[start..start + n]);
            Ok(())
        }
        fn space_write(&self, _space: &str, _addr: u32, _data: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn resolve_physical(&self, addr: u32) -> Result<Option<Value>, String> {
            Ok(Some(json!({ "space": "ROM", "offset": addr, "addressable": true })))
        }
        fn processors(&self) -> Result<Value, String> {
            Ok(Value::Array(self.processors.clone()))
        }
        fn registers(&self, _cpu: u32) -> Result<Value, String> {
            Ok(json!([{ "name": "PC", "value": 0x8000, "bits": 16 }]))
        }
        fn set_register(&self, _cpu: u32, _name: &str, _value: u64) -> Result<(), String> {
            Ok(())
        }
        fn disassemble(&self, _cpu: u32, _space: Option<&str>, addr: u32, _count: u32) -> Result<Value, String> {
            Ok(json!([{ "address": addr, "bytes": [0xEA], "mnemonic": "NOP", "operands": "" }]))
        }
        fn halt_state(&self, _cpu: u32) -> Result<Value, String> {
            Ok(json!({}))
        }
        fn call_stack(&self, _cpu: u32, _count: u32) -> Result<Value, String> {
            Ok(Value::Array(self.stack_rows.clone()))
        }
        fn bp_list(&self, _cpu: u32) -> Result<Value, String> {
            Ok(json!({ "code": [], "data": [] }))
        }
        fn bp_add(&self, _cpu: u32, _addr: u32) -> Result<i64, String> {
            Ok(1)
        }
        fn bp_remove(&self, _cpu: u32, _id: u32) -> Result<(), String> {
            Ok(())
        }
        fn watch_list(&self) -> Result<Value, String> {
            Ok(json!([]))
        }
        fn watch_add(&self, _space: &str, _addr: u32, _len: u32, _kind: u32) -> Result<i64, String> {
            Ok(1)
        }
        fn watch_remove(&self, _id: u32) -> Result<(), String> {
            Ok(())
        }
        fn sprites(&self) -> Result<Value, String> {
            if let Some(ref s) = self.sprite_list {
                Ok(s.clone())
            } else if self.has_sprites {
                Ok(json!({ "sprites": [{ "index": 0, "x": 10, "y": 20, "width": 8, "height": 8, "tile": 5, "palette": 1, "priority": 2, "flip_x": false, "flip_y": false }] }))
            } else {
                Ok(json!({ "sprites": [] }))
            }
        }
        fn palettes(&self) -> Result<Value, String> {
            if self.has_palettes {
                Ok(json!([{ "index": 0, "colors": [[0, 0, 0], [255, 255, 255]] }]))
            } else {
                Ok(json!([]))
            }
        }
        fn audio_channels(&self) -> Result<Value, String> {
            Ok(json!([]))
        }
        fn set_channel_muted(&self, _ch: u32, _muted: bool) -> Result<(), String> {
            Ok(())
        }
        fn dma_channels(&self) -> Result<Value, String> {
            Ok(Value::Array(self.dma_rows.clone()))
        }
        fn vectors(&self) -> Result<Value, String> {
            Ok(Value::Array(self.vector_rows.clone()))
        }
        fn tilemap_entry(&self, _space: &str, _addr: u32) -> Result<Value, String> {
            Ok(json!({ "stride": self.stride, "text": "tile=$012 pal=3" }))
        }
        fn tile_pixels(&self, _space: &str, addr: u32, _bpp: u32) -> Result<Vec<u8>, String> {
            if self.has_tiles && addr < 1024 { Ok(vec![1; 64]) } else { Ok(vec![]) }
        }
        fn tile_sheet(&self) -> Result<Option<Vec<u8>>, String> {
            Ok(None)
        }
        fn palette_swatch(&self) -> Result<Option<Vec<u8>>, String> {
            Ok(None)
        }
        fn run_control(&self, _op: u32, _cpu: u32, _arg: i64) -> Result<i64, String> {
            Ok(0)
        }
        fn debug_caps(&self) -> Result<Option<Value>, String> {
            Ok(self.caps_json.clone())
        }
        fn tilemap_layers(&self) -> Result<Option<Value>, String> {
            Ok(self.layers_json.clone())
        }
        fn gfx_view(&self, view: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(self.gfx_views_data.iter().find(|(id, _)| *id == view).map(|(_, data)| data.clone()))
        }
    }

    #[test]
    fn idle_session_keeps_telemetry_and_cli_and_honest_notice() {
        let mut st = WorkbenchState::default();
        let (doc, atlas) = collect_view(None, &mut st, false, false);
        assert!(atlas.is_none());
        assert_eq!(doc["hasSession"], false);
        assert_eq!(doc["tabs"].as_array().unwrap().len(), 2);
        assert_eq!(doc["tabs"][0]["id"], "telemetry");
        assert!(doc["panelNotice"].as_str().unwrap().contains("No active emulation session"));
    }

    #[test]
    fn libretro_fallback_marks_ppu_cpu_unexposed_while_keeping_memory_live() {
        let fake = FakeDebug::default();
        let mut st = WorkbenchState { active_tab: "tiles".into(), ..WorkbenchState::default() };
        let (doc, _) = collect_view(Some(&fake), &mut st, true, false);
        assert_eq!(doc["hasSession"], true);
        assert_eq!(doc["panelNotice"], "Not exposed by active core");
        let tabs = doc["tabs"].as_array().unwrap();
        let mem = tabs.iter().find(|t| t["id"] == "memory").unwrap();
        let cpu = tabs.iter().find(|t| t["id"] == "cpu").unwrap();
        assert_eq!(mem["supported"], true);
        assert_eq!(cpu["supported"], false);
        assert_eq!(cpu["reason"], "Not exposed by active core");
        assert!(!doc["memoryRows"].as_array().unwrap().is_empty());
    }

    #[test]
    fn tile_atlas_synthesis_and_probe_produce_exact_byte_address() {
        let fake = FakeDebug {
            has_tiles: true,
            has_sprites: true,
            has_palettes: true,
            stride: 2,
            spaces: vec![json!({ "name": "VRAM", "size": 65536, "writable": true, "side_effects": false })],
            processors: vec![json!({ "index": 0, "name": "CPU", "pc": 0x8000, "writable_registers": false })],
            ..FakeDebug::default()
        };
        let mut st = WorkbenchState { active_tab: "tiles".into(), ..WorkbenchState::default() };
        let (doc, atlas) = collect_view(Some(&fake), &mut st, true, false);
        assert!(atlas.is_some());
        assert!(doc["tileImageUrl"].as_str().unwrap().starts_with("image://debug/"));
        probe_tile_at(Some(&fake), &mut st, 3, 1);
        let probe = st.probe.as_ref().unwrap();
        assert_eq!(probe.space, "VRAM");
        assert_eq!(probe.addr, (16 + 3) * 32);
        assert_eq!(probe.physical_text, "ROM + 0x000260");
        assert!(!probe.details.is_empty());
        assert!(!doc["tilemap"]["cells"].as_array().unwrap().is_empty());
        assert_eq!(doc["palettes"][0]["swatches"].as_array().unwrap().len(), 2);
        assert_eq!(doc["registers"][0]["valueHex"], "0x8000");
        assert_eq!(doc["disasm"][0]["addrHex"], "0x008000");
        assert_eq!(doc["writableRegisters"], false);

        let wram_only = FakeDebug::default();
        let (_, _) = collect_view(Some(&wram_only), &mut st, true, false);
        assert!(st.tile_space.is_empty());
        assert!(st.tilemap_space.is_empty());
        st.tile_space = "CHR".into();
        let (_, _) = collect_view(None, &mut st, false, false);
        assert!(st.tile_space.is_empty());
    }

    #[test]
    fn stack_dma_vector_schemas_and_memory_probe_decode_correctly() {
        let mut ram = vec![0u8; 64];
        ram[0x10] = 0x34;
        ram[0x11] = 0x12;
        ram[0x12] = 0x78;
        ram[0x13] = 0x56;
        let fake = FakeDebug {
            spaces: vec![json!({ "name": "WRAM", "size": 64, "writable": true, "side_effects": false })],
            processors: vec![json!({ "index": 0, "name": "CPU", "code_space": "WRAM", "pc": 0x0010, "writable_registers": false })],
            ram,
            stack_rows: vec![json!({ "source": 0x8010, "target": 0x8200, "kind": 0, "frame": 120 })],
            dma_rows: vec![json!({ "index": 2, "general": true, "hdma": false, "source": 0x7E2000, "destination": 0x2118, "destination_name": "VMDATAL", "size": 0x400 })],
            vector_rows: vec![json!({ "name": "NMI", "address": 0x0010, "width": 2, "mode": "Native" })],
            ..FakeDebug::default()
        };
        let mut st = WorkbenchState { active_tab: "cpu".into(), ..WorkbenchState::default() };
        let cv_cpu = collect_workbench(Some(&fake), &mut st, true, false);
        assert_eq!(cv_cpu.doc["callStack"][0]["sourceHex"], "0x008010");
        assert_eq!(cv_cpu.doc["callStack"][0]["targetHex"], "0x008200");
        assert!(cv_cpu.doc["callStack"][0]["summary"].as_str().unwrap().contains("0x008010 -> 0x008200"));

        st.active_tab = "audio".into();
        let cv_aud = collect_workbench(Some(&fake), &mut st, true, false);
        assert_eq!(cv_aud.doc["dmaChannels"][0]["sourceHex"], "0x7E2000");
        assert_eq!(cv_aud.doc["dmaChannels"][0]["sizeHex"], "0x400");
        assert!(cv_aud.doc["dmaChannels"][0]["summary"].as_str().unwrap().contains("VMDATAL"));
        assert_eq!(cv_aud.doc["vectors"][0]["target"], 0x1234);
        assert!(cv_aud.doc["vectors"][0]["summary"].as_str().unwrap().contains("0x001234"));

        st.active_tab = "memory".into();
        st.memory_addr = 0;
        st.memory_cursor = 0x10;
        let cv_mem = collect_workbench(Some(&fake), &mut st, true, false);
        let probe = st.probe.as_ref().expect("memory probe populated");
        assert_eq!(probe.kind, "memory");
        assert_eq!(probe.addr, 0x10);
        assert!(probe.summary.contains("0x34"));
        assert_eq!(cv_mem.doc["memoryCursor"]["u16le"], "0x1234");
    }

    fn pack_test_rgba(w: u32, h: u32, fill: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + (w as usize) * (h as usize) * 4);
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        for _ in 0..(w as usize * h as usize) {
            out.extend_from_slice(&fill);
        }
        out
    }

    #[test]
    fn tilemap_layers_render_rgba_and_sprite_atlas_thumbnails() {
        let fake = FakeDebug {
            has_tiles: true,
            has_sprites: true,
            has_palettes: true,
            stride: 2,
            spaces: vec![
                json!({ "name": "VRAM", "size": 65536, "writable": true, "side_effects": false }),
                json!({ "name": "OAM", "size": 544, "writable": true, "side_effects": false }),
            ],
            caps_json: Some(json!({
                "architecture": "2d_tile",
                "tile_spaces": ["VRAM"],
                "tilemap_layers": 2,
                "has_oam_addr": true,
                "gfx_views": [{ "id": "framebuffer", "label": "Display Output", "kind": "image", "space": "VRAM" }],
            })),
            layers_json: Some(json!([
                { "index": 0, "name": "BG1", "space": "VRAM", "base_addr": 0x0000, "cols": 2, "rows": 2, "scroll_x": 4, "scroll_y": 8,
                  "entries": [
                    { "col": 0, "row": 0, "addr": 0x0000, "tile": 1, "palette": 0 },
                    { "col": 1, "row": 0, "addr": 0x0002, "tile": 2, "palette": 1 },
                  ] },
                { "index": 1, "name": "BG2", "space": "VRAM", "base_addr": 0x1000, "cols": 2, "rows": 2, "scroll_x": 12, "scroll_y": 0,
                  "entries": [
                    { "col": 0, "row": 0, "addr": 0x1000, "tile": 9, "palette": 3 },
                  ] },
            ])),
            sprite_list: Some(json!({
                "sprites": [{
                    "index": 4, "x": 30, "y": 40, "width": 16, "height": 16, "tile": 1, "palette": 0, "priority": 1,
                    "oam_addr": 0x0010, "oam_space": "OAM", "tile_addr": 0x0020, "tile_space": "VRAM"
                }]
            })),
            ..FakeDebug::default()
        };
        let mut st = WorkbenchState { active_tab: "tilemaps".into(), ..WorkbenchState::default() };
        let cv0 = collect_workbench(Some(&fake), &mut st, true, false);
        assert_eq!(cv0.doc["tilemapLayers"].as_array().unwrap().len(), 2);
        assert_eq!(cv0.doc["tilemapLayers"][0]["label"], "BG1");
        assert_eq!(cv0.doc["tilemap"]["scrollText"], "(4, 8)");
        assert_eq!(cv0.doc["tilemap"]["cells"][1]["text"], "002 p1");
        let (tm_rgba, tm_w, tm_h) = cv0.tilemap_render.expect("rendered RGBA tilemap");
        assert_eq!((tm_w, tm_h), (16, 16));
        assert_eq!(tm_rgba.len(), 16 * 16 * 4);
        assert!(cv0.doc["tilemapImageUrl"].as_str().unwrap().ends_with("/tilemap_render"));

        st.tilemap_layer = 1;
        let cv1 = collect_workbench(Some(&fake), &mut st, true, false);
        assert_eq!(cv1.doc["tilemap"]["baseHex"], "0x001000");
        assert_eq!(cv1.doc["tilemap"]["scrollText"], "(12, 0)");

        st.active_tab = "sprites".into();
        let cv_sp = collect_workbench(Some(&fake), &mut st, true, false);
        let (_, sp_w, sp_h) = cv_sp.sprite_atlas.expect("synthesized sprite atlas");
        assert_eq!((sp_w, sp_h), (256, 16));
        assert!(cv_sp.doc["sprites"][0]["thumbUrl"].as_str().unwrap().ends_with("/sprite/0"));
        let sprites = cv_sp.doc["sprites"].as_array().unwrap();
        probe_sprite(&mut st, sprites, 0);
        let probe = st.probe.as_ref().unwrap();
        assert_eq!(probe.space, "OAM");
        assert_eq!(probe.addr, 0x0010);
        assert_eq!(probe.alt_space, "VRAM");
        assert_eq!(probe.alt_addr, 0x0020);
    }

    fn make_vram3d_fake(spaces: Vec<Value>, gfx_views: Vec<Value>, gfx_views_data: Vec<(&'static str, Vec<u8>)>) -> FakeDebug {
        FakeDebug {
            spaces,
            caps_json: Some(json!({
                "architecture": "vram3d",
                "tile_spaces": [],
                "tilemap_layers": 0,
                "has_oam_addr": false,
                "gfx_views": gfx_views,
            })),
            gfx_views_data,
            ..FakeDebug::default()
        }
    }

    fn tab_supported(cv: &CollectedView, id: &str) -> bool {
        cv.doc["tabs"].as_array().unwrap().iter().find(|t| t["id"] == id).unwrap()["supported"].as_bool().unwrap()
    }

    #[test]
    fn n64_vram3d_caps_exposes_tmem_and_rdp_commands() {
        let rdp_json = serde_json::to_vec(&json!({
            "title": "N64 RDP Pipeline",
            "summary": "2 queued commands",
            "entries": [
                { "index": 0, "addr": 0x001000, "space": "RDRAM", "opcode": "0xE4", "name": "TEX_RECT", "details": "(0,0)->(32,32)" }
            ]
        }))
        .unwrap();
        let fake = make_vram3d_fake(
            vec![
                json!({ "name": "RDRAM", "size": 4194304, "writable": true, "side_effects": false }),
                json!({ "name": "TMEM", "size": 4096, "writable": true, "side_effects": false }),
            ],
            vec![
                json!({ "id": "n64_tmem", "label": "TMEM 4 KB", "kind": "image", "width": 64, "height": 32, "space": "TMEM" }),
                json!({ "id": "n64_rdp", "label": "RDP Commands", "kind": "commands", "space": "RDRAM" }),
            ],
            vec![("n64_tmem", pack_test_rgba(64, 32, [0x11, 0x22, 0x33, 0xFF])), ("n64_rdp", rdp_json)],
        );
        let mut st = WorkbenchState { active_tab: "gfx".into(), ..WorkbenchState::default() };
        let cv = collect_workbench(Some(&fake), &mut st, true, false);
        assert_eq!(cv.doc["architecture"], "vram3d");
        assert!(!tab_supported(&cv, "tiles"));
        assert!(!tab_supported(&cv, "tilemaps"));
        assert!(tab_supported(&cv, "gfx"));
        assert_eq!(cv.doc["selectedGfxView"], "n64_tmem");
        assert_eq!(cv.doc["gfxView"]["isCommands"], false);
        let (_, gw, gh) = cv.gfx_image.unwrap();
        assert_eq!((gw, gh), (64, 32));

        st.selected_gfx_view = "n64_rdp".into();
        let cv_cmd = collect_workbench(Some(&fake), &mut st, true, false);
        assert!(cv_cmd.gfx_image.is_none());
        assert_eq!(cv_cmd.doc["gfxView"]["isCommands"], true);
        assert_eq!(cv_cmd.doc["gfxView"]["entries"][0]["name"], "TEX_RECT");
        probe_gfx_command(&mut st, cv_cmd.doc["gfxView"]["entries"].as_array().unwrap(), 0);
        let probe = st.probe.as_ref().unwrap();
        assert_eq!(probe.space, "RDRAM");
        assert_eq!(probe.addr, 0x001000);
    }

    #[test]
    fn ps1_vram_1024x512_and_gp0_ot_commands_without_2d_tile_tabs() {
        let gp0_json = serde_json::to_vec(&json!({
            "title": "PS1 GP0 Ordering Table",
            "summary": "1 command packet",
            "entries": [
                { "index": 0, "addr": 0x004000, "space": "RAM", "opcode": "0x2C", "name": "POLY_FT4", "details": "texpage=5" }
            ]
        }))
        .unwrap();
        let fake = make_vram3d_fake(
            vec![
                json!({ "name": "RAM", "size": 2097152, "writable": true, "side_effects": false }),
                json!({ "name": "VRAM", "size": 1048576, "writable": true, "side_effects": false }),
            ],
            vec![
                json!({ "id": "ps1_vram", "label": "VRAM 1024×512", "kind": "image", "width": 1024, "height": 512, "space": "VRAM" }),
                json!({ "id": "ps1_gp0_ot", "label": "GP0 Ordering Table", "kind": "commands", "space": "RAM" }),
            ],
            vec![("ps1_vram", pack_test_rgba(1024, 512, [0x40, 0x80, 0xC0, 0xFF])), ("ps1_gp0_ot", gp0_json)],
        );
        let mut st = WorkbenchState { active_tab: "gfx".into(), ..WorkbenchState::default() };
        let cv = collect_workbench(Some(&fake), &mut st, true, false);
        assert!(!tab_supported(&cv, "tiles"));
        assert!(!tab_supported(&cv, "tilemaps"));
        assert!(!tab_supported(&cv, "sprites"));
        let (_, w, h) = cv.gfx_image.unwrap();
        assert_eq!((w, h), (1024, 512));

        st.selected_gfx_view = "ps1_gp0_ot".into();
        let cv_ot = collect_workbench(Some(&fake), &mut st, true, false);
        assert_eq!(cv_ot.doc["gfxView"]["isCommands"], true);
        assert_eq!(cv_ot.doc["gfxView"]["entries"][0]["opcode"], "0x2C");
    }

    #[test]
    fn core_phases_and_counters_parse_strictly_without_spurious_keys() {
        // Non-array objects or entries missing timing fields must be ignored cleanly.
        assert!(parse_core_phases(Some(json!({ "count": 0 }))).is_empty());
        assert!(parse_core_phases(Some(json!([{ "name": "count" }]))).is_empty());
        let phases = parse_core_phases(Some(json!([
            { "name": "CPU", "ms": 5.0, "percent": 25.0, "budget_ms": 20.0 },
            { "name": "PPU", "ms": 2.0, "percent": 10.0, "budget_ms": 20.0 }
        ])));
        assert_eq!(phases.len(), 2);
        assert_eq!(phases[0]["name"], "CPU");
        assert_eq!(phases[0]["percentText"], "5.00 ms · 25.0%");

        let counters = parse_core_counters(Some(json!([
            { "name": "dma_bytes", "label": "DMA Bytes", "unit": "B", "kind": "delta", "value": 512 }
        ])));
        assert_eq!(counters.len(), 1);
        assert_eq!(counters[0]["label"], "DMA Bytes");
        assert_eq!(counters[0]["valueText"], "512 B");
    }
}
