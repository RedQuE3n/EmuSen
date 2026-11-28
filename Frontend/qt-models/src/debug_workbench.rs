//! Pure Rust state, dynamic capability discovery, hex/disasm formatting, and probe logic for Core Debug.

use emusen_crystal_client::consts::{RUN_STEP, RUN_STEP_OUT, RUN_STEP_OVER, RUN_TO_FRAME, WATCH_WRITE};
use emusen_crystal_client::shapes::SessionId;
use emusen_crystal_client::{Runtime, SessionService};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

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
}

/// Tab descriptor dynamically generated from active session capabilities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebugTab {
    pub id: String,
    pub label: String,
    pub supported: bool,
    pub reason: Option<String>,
}

/// Pinned or hovered hardware object displayed in the Object Inspector.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectProbe {
    pub kind: String,
    pub title: String,
    pub space: String,
    pub addr: u32,
    pub addr_hex: String,
    pub physical_text: String,
    pub byte_len: u32,
    pub summary: String,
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
    pub selected_space: String,
    pub memory_addr: u32,
    pub memory_cursor: usize,
    pub selected_cpu: u32,
    pub disasm_addr: Option<u32>,
    pub tile_space: String,
    pub tile_bpp: u32,
    pub tile_cols: u32,
    pub tile_cursor: (u32, u32),
    pub tilemap_space: String,
    pub tilemap_base: u32,
    pub tilemap_cols: u32,
    pub tilemap_rows: u32,
    pub tilemap_cursor: (u32, u32),
    pub sprite_space: String,
    pub palette_space: String,
    pub gfx_space: String,
    pub sprite_cursor: usize,
    pub palette_cursor: usize,
    pub audio_cursor: usize,
    pub bp_cursor: usize,
    pub probe: Option<ObjectProbe>,
    pub cli_history: Vec<CliEntry>,
    pub serial: u64,
}

impl Default for WorkbenchState {
    fn default() -> Self {
        WorkbenchState {
            active_tab: "telemetry".to_owned(),
            selected_space: String::new(),
            memory_addr: 0,
            memory_cursor: 0,
            selected_cpu: 0,
            disasm_addr: None,
            tile_space: String::new(),
            tile_bpp: 4,
            tile_cols: 16,
            tile_cursor: (0, 0),
            tilemap_space: String::new(),
            tilemap_base: 0,
            tilemap_cols: 32,
            tilemap_rows: 32,
            tilemap_cursor: (0, 0),
            sprite_space: String::new(),
            palette_space: String::new(),
            gfx_space: String::new(),
            sprite_cursor: 0,
            palette_cursor: 0,
            audio_cursor: 0,
            bp_cursor: 0,
            probe: None,
            cli_history: Vec::new(),
            serial: 1,
        }
    }
}

/// Parses a hex or decimal address string (`$1A40`, `0x1A40`, `1A40`).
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

fn format_disasm_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let bytes_hex = item
                .get("bytes")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_u64).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("bytesHex".into(), json!(bytes_hex));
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

fn format_sprite_entries(raw: Vec<Value>) -> Vec<Value> {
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
            if let Some(obj) = item.as_object_mut() {
                obj.insert("indexText".into(), json!(format!("#{idx:03}")));
                obj.insert("coordsText".into(), json!(format!("({x}, {y})  {w}×{h}")));
                obj.insert("tileHex".into(), json!(format!("0x{tile:03X} · P{pal}")));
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
                    json!({ "index": ci, "css": css, "hexText": css })
                })
                .collect();
            let count = swatches.len();
            if let Some(obj) = item.as_object_mut() {
                obj.insert("title".into(), json!(format!("Palette #{idx}")));
                obj.insert("countText".into(), json!(format!("{count} colors")));
                obj.insert("swatches".into(), Value::Array(swatches));
            }
            item
        })
        .collect()
}

fn format_bp_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let id = item.get("id").and_then(Value::as_u64).unwrap_or(0);
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let enabled = item.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            let tag = if enabled { "ON" } else { "OFF" };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("summary".into(), json!(format!("BP #{id}  0x{addr:06X}  [{tag}]")));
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
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("summary".into(), json!(format!("{space} 0x{addr:06X} ({len}B)")));
            }
            item
        })
        .collect()
}

fn format_stack_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let name = item.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let summary = if name.is_empty() { format!("#{i}  0x{addr:06X}") } else { format!("#{i}  0x{addr:06X}  {name}") };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("summary".into(), json!(summary));
            }
            item
        })
        .collect()
}

fn format_dma_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let ch = item.get("channel").and_then(Value::as_u64).unwrap_or(i as u64);
            let src = item.get("source").and_then(Value::as_u64).unwrap_or(0);
            let dst = item.get("dest").and_then(Value::as_u64).unwrap_or(0);
            let cnt = item.get("count").and_then(Value::as_u64).unwrap_or(0);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("summary".into(), json!(format!("DMA {ch}  0x{src:06X} -> 0x{dst:06X} (0x{cnt:X})")));
            }
            item
        })
        .collect()
}

fn format_vector_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let name = item.get("name").and_then(Value::as_str).unwrap_or("VEC").to_owned();
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let target = item.get("target").and_then(Value::as_u64).unwrap_or(0);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("summary".into(), json!(format!("{name}  0x{addr:04X} -> 0x{target:06X}")));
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

/// Builds dynamic workbench tabs strictly from exposed capabilities and spaces (never hardcoded system switches).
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
) -> Vec<DebugTab> {
    let mut tabs = vec![DebugTab { id: "telemetry".into(), label: "Telemetry".into(), supported: true, reason: None }];
    if !has_session {
        tabs.push(DebugTab { id: "cli".into(), label: "DianaSh CLI".into(), supported: true, reason: None });
        return tabs;
    }
    let unexposed = || Some("Not exposed by active core".to_owned());
    let has_tile_space = space_named(spaces, &["CHR", "VRAM"]).is_some();
    let tiles_ok = has_tile_sheet || has_tile_pixels || (tilemap_stride > 0 && has_tile_space);
    tabs.push(DebugTab { id: "tiles".into(), label: "Tiles".into(), supported: tiles_ok, reason: (!tiles_ok).then(unexposed).flatten() });

    let sprites_ok = max_sprites > 0 || sprite_count > 0;
    tabs.push(DebugTab { id: "sprites".into(), label: "Sprites".into(), supported: sprites_ok, reason: (!sprites_ok).then(unexposed).flatten() });

    let tilemaps_ok = tilemap_stride > 0 && space_named(spaces, &["VRAM", "CIRAM", "NAMETABLE"]).is_some();
    tabs.push(DebugTab { id: "tilemaps".into(), label: "Tilemaps".into(), supported: tilemaps_ok, reason: (!tilemaps_ok).then(unexposed).flatten() });

    let palettes_ok = palette_count > 0 || has_palette_swatch;
    tabs.push(DebugTab { id: "palettes".into(), label: "Palettes".into(), supported: palettes_ok, reason: (!palettes_ok).then(unexposed).flatten() });

    let gfx_ok = space_named(spaces, &["VRAM", "TMEM", "FRAMEBUFFER", "RDRAM"]).is_some();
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

/// Decodes a grid of 8x8 tiles via `tile_pixels` + `palettes` into an RGBA8888 buffer when `tile_sheet` is absent.
pub fn synthesize_tile_atlas(
    source: &dyn DebugSource,
    space: &str,
    bpp: u32,
    cols: u32,
    max_tiles: u32,
    palettes: &[Value],
) -> Option<(Vec<u8>, i32, i32, u32)> {
    let bytes_per_tile = match bpp {
        1 => 8u32,
        2 => 16u32,
        4 => 32u32,
        8 => 64u32,
        _ => 32u32,
    };
    let pal_colors = palettes.first().map(parse_palette_rgba).unwrap_or_default();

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
                let color = if !pal_colors.is_empty() {
                    pal_colors[cidx % pal_colors.len()]
                } else {
                    let shade = ((cidx * 17).min(255)) as u8;
                    [shade, shade, shade, 255]
                };
                let dst = ((ty + py) * width + (tx + px)) * 4;
                rgba[dst..dst + 4].copy_from_slice(&color);
            }
        }
    }
    Some((rgba, width as i32, height as i32, bytes_per_tile))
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
        "cpu": "cpu",
        "memory": "memory",
        "audio": "audio",
        "breakpoints": "breakpoints",
        "cli": "cli"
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
        ("title", "System Telemetry & Core Debug"),
        ("noSessionTitle", "No active emulation session"),
        ("noSessionHint", "Launch any game or open an empty console to inspect live hardware. System telemetry remains live."),
        ("unexposed", "Not exposed by active core"),
        ("inspectorHeading", "Object Inspector"),
        ("noProbe", "Select or hover a tile, sprite, palette swatch, or memory byte to inspect its space and byte address."),
        ("spaceLabel", "Space"),
        ("addrLabel", "Byte Addr"),
        ("physLabel", "Physical"),
        ("jumpMemBtn", "View in Mem"),
        ("watchBtn", "Watch Writes"),
        ("refreshBtn", "Refresh"),
        ("autoRefreshOn", "Auto 1Hz: On"),
        ("autoRefreshOff", "Auto 1Hz: Off"),
        ("fullViewBtn", "Full Workbench"),
        ("dockCloseBtn", "Hide Debug"),
        ("backBtn", "Back"),
        ("pauseBtn", "Pause"),
        ("resumeBtn", "Resume"),
        ("stepBtn", "Step"),
        ("stepOverBtn", "Step Over"),
        ("stepOutBtn", "Step Out"),
        ("stepFrameBtn", "Frame"),
        ("haltedBadge", "HALTED"),
        ("runningBadge", "RUNNING"),
        ("idleBadge", "IDLE"),
        ("memorySpaceLabel", "Memory Space"),
        ("memoryAddrPlaceholder", "Hex address (e.g. 0000)"),
        ("seekBtn", "Go"),
        ("prevPageBtn", "◀ -256B"),
        ("nextPageBtn", "+256B ▶"),
        ("writePlaceholder", "Byte / value hex"),
        ("writeBtn", "Write"),
        ("cursorHeading", "Cursor Decode"),
        ("cpuLabel", "Processor"),
        ("regsHeading", "Registers"),
        ("disasmHeading", "Disassembly"),
        ("stackHeading", "Call Stack"),
        ("spritesHeading", "Sprites / OAM"),
        ("palettesHeading", "Palettes"),
        ("tilemapHeading", "Tilemap Probe"),
        ("gfxHeading", "VRAM / Graphics Output"),
        ("audioHeading", "Audio Channels"),
        ("dmaHeading", "DMA Channels"),
        ("vectorsHeading", "Interrupt Vectors"),
        ("bpHeading", "Breakpoints"),
        ("watchHeading", "Data Watches"),
        ("addBpBtn", "+ BP at Addr"),
        ("bpPlaceholder", "BP hex address (e.g. 8000)"),
        ("toggleBpBtn", "Toggle BP"),
        ("watchSpacePlaceholder", "Space (e.g. WRAM)"),
        ("watchAddrPlaceholder", "Watch hex address"),
        ("addWatchBtn", "+ Watch"),
        ("regNamePlaceholder", "Reg"),
        ("regValPlaceholder", "Hex value"),
        ("setRegBtn", "Set Reg"),
        ("cliPlaceholder", "Enter DianaSh command (e.g. spaces, regs, mem WRAM 0 32, sysinfo)..."),
        ("cliRunBtn", "Run"),
        ("keyboardBtn", "Keyboard"),
        ("muteOn", "Muted"),
        ("muteOff", "Active"),
        ("removeBtn", "Remove"),
        ("dismissBtn", "Dismiss"),
        ("tileBppLabel", "BPP"),
        ("colLabel", "Col"),
        ("rowLabel", "Row"),
        ("noDataLabel", "No entries exposed for this view."),
    ];
    let map: serde_json::Map<String, Value> = entries.into_iter().map(|(k, v)| (k.to_owned(), Value::String(v.to_owned()))).collect();
    Value::Object(map)
}

/// Builds a complete workbench snapshot JSON (and optionally decoded tile atlas buffer) from a `DebugSource`.
pub fn collect_view(
    source: Option<&dyn DebugSource>,
    state: &mut WorkbenchState,
    paused: bool,
    auto_refresh: bool,
) -> (Value, Option<(Vec<u8>, i32, i32)>) {
    let Some(src) = source else {
        state.selected_space.clear();
        state.tile_space.clear();
        state.tilemap_space.clear();
        state.sprite_space.clear();
        state.palette_space.clear();
        state.gfx_space.clear();
        state.probe = None;
        let tabs = build_tabs(false, false, false, 0, 0, 0, 0, false, &[], &[], 0, 0, 0, &[]);
        if !tabs.iter().any(|t| t.id == state.active_tab) {
            state.active_tab = "telemetry".to_owned();
        }
        let doc = json!({
            "hasSession": false,
            "paused": paused,
            "autoRefresh": auto_refresh,
            "system": "",
            "engine": "",
            "byteOrder": "little",
            "frame": 0,
            "tabs": tabs,
            "activeTab": state.active_tab,
            "panelNotice": "No active emulation session — launch any game or open an empty console to inspect live hardware.",
            "spaces": [],
            "selectedSpace": "",
            "memoryRows": [],
            "memoryCursor": {},
            "processors": [],
            "selectedCpu": 0,
            "registers": [],
            "disasm": [],
            "callStack": [],
            "sprites": [],
            "palettes": [],
            "tilemap": { "cells": [], "cols": 0, "rows": 0, "stride": 0 },
            "audioChannels": [],
            "dmaChannels": [],
            "vectors": [],
            "breakpoints": { "code": [], "data": [] },
            "watches": [],
            "inspector": state.probe,
            "tileImageUrl": "",
            "paletteImageUrl": "",
            "frameImageUrl": "",
            "cliHistory": state.cli_history,
            "headerBadge": "Telemetry",
            "runBadge": "IDLE",
            "bppChoices": [1, 2, 4, 8],
            "keys": keys_json(),
            "ops": ops_json(),
            "labels": labels_json(),
        });
        return (doc, None);
    };

    let info = src.info_json().unwrap_or_else(|_| json!({}));
    let system = info.get("system").and_then(Value::as_str).unwrap_or("").to_owned();
    let engine = info.get("engine").and_then(Value::as_str).unwrap_or("").to_owned();
    let byte_order = info.get("byte_order").and_then(Value::as_str).unwrap_or("little").to_owned();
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
    let sprites_doc = src.sprites().unwrap_or_else(|_| json!({ "sprites": [] }));
    let sprites = sprites_doc.get("sprites").and_then(Value::as_array).cloned().unwrap_or_default();
    let palettes = src.palettes().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let audio_channels = src.audio_channels().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let dma_channels = src.dma_channels().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let vectors = src.vectors().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();

    let packed_tile_sheet = src.tile_sheet().ok().flatten();
    let has_tile_sheet = has_valid_packed_image(&packed_tile_sheet);
    let packed_pal_swatch = src.palette_swatch().ok().flatten();
    let has_palette_swatch = has_valid_packed_image(&packed_pal_swatch);

    if state.tile_space.is_empty() || space_named(&spaces, &[&state.tile_space]).is_none() {
        state.tile_space = space_named(&spaces, &["CHR", "VRAM"]).unwrap_or("").to_owned();
    }
    if state.tilemap_space.is_empty() || space_named(&spaces, &[&state.tilemap_space]).is_none() {
        state.tilemap_space = space_named(&spaces, &["VRAM", "CIRAM", "NAMETABLE"]).unwrap_or("").to_owned();
    }
    state.sprite_space = space_named(&spaces, &["OAM", "SPRAM", "SPRITES"]).unwrap_or("").to_owned();
    state.palette_space = space_named(&spaces, &["CGRAM", "PALETTE", "CRAM", "PAL"]).unwrap_or("").to_owned();
    state.gfx_space = space_named(&spaces, &["VRAM", "TMEM", "FRAMEBUFFER", "RDRAM"]).unwrap_or("").to_owned();

    let mut synth_tile_atlas = None;
    let mut tile_bytes_per_tile = match state.tile_bpp {
        1 => 8u32,
        2 => 16u32,
        4 => 32u32,
        8 => 64u32,
        _ => 32u32,
    };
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
    if !has_tile_sheet && !state.tile_space.is_empty() {
        if let Some((rgba, w, h, bpt)) = synthesize_tile_atlas(src, &state.tile_space, state.tile_bpp, state.tile_cols, 128, &palettes) {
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
    );
    if !tabs.iter().any(|t| t.id == state.active_tab) {
        state.active_tab = "telemetry".to_owned();
    }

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
    let mem_rows = if !state.selected_space.is_empty() && !side_effects {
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
        "u8": format!("0x{b0:02X} ({b0})"),
        "u16le": format!("0x{:04X}", u16::from_le_bytes([b0, b1])),
        "u16be": format!("0x{:04X}", u16::from_be_bytes([b0, b1])),
        "u32le": format!("0x{:08X}", u32::from_le_bytes([b0, b1, b2, b3])),
        "u32be": format!("0x{:08X}", u32::from_be_bytes([b0, b1, b2, b3])),
    });

    // CPU & disassembly & breakpoints
    if !processors.is_empty() && !processors.iter().any(|p| p.get("index").and_then(Value::as_u64) == Some(u64::from(state.selected_cpu))) {
        state.selected_cpu = processors[0].get("index").and_then(Value::as_u64).unwrap_or(0) as u32;
    }
    let active_cpu_obj = processors.iter().find(|p| p.get("index").and_then(Value::as_u64) == Some(u64::from(state.selected_cpu)));
    let pc = active_cpu_obj.and_then(|p| p.get("pc").and_then(Value::as_u64)).map(|v| v as u32);
    let code_space = active_cpu_obj.and_then(|p| p.get("code_space").and_then(Value::as_str));
    let registers = if !processors.is_empty() {
        format_register_entries(src.registers(state.selected_cpu).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };
    let disasm_start = state.disasm_addr.or(pc).unwrap_or(0);
    let disasm = if !processors.is_empty() {
        format_disasm_entries(src.disassemble(state.selected_cpu, code_space, disasm_start, 24).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };
    let call_stack = if !processors.is_empty() {
        format_stack_entries(src.call_stack(state.selected_cpu, 16).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };
    let mut breakpoints = if !processors.is_empty() {
        src.bp_list(state.selected_cpu).unwrap_or_else(|_| json!({ "code": [], "data": [] }))
    } else {
        json!({ "code": [], "data": [] })
    };
    if let Some(obj) = breakpoints.as_object_mut() {
        let code_bps = obj.get("code").and_then(Value::as_array).cloned().unwrap_or_default();
        obj.insert("code".into(), Value::Array(format_bp_entries(code_bps)));
        let data_bps = obj.get("data").and_then(Value::as_array).cloned().unwrap_or_default();
        obj.insert("data".into(), Value::Array(format_bp_entries(data_bps)));
    }
    let watches = format_watch_entries(src.watch_list().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default());
    let sprites_fmt = format_sprite_entries(sprites);
    let palettes_fmt = format_palette_entries(palettes);
    let dma_fmt = format_dma_entries(dma_channels);
    let vectors_fmt = format_vector_entries(vectors);

    // Tilemap cell probe around cursor plus sampled window cells.
    let tilemap_probe = if tilemap_stride > 0 && !state.tilemap_space.is_empty() {
        let s = tilemap_stride as u32;
        let cell_offset = (state.tilemap_cursor.1 * state.tilemap_cols + state.tilemap_cursor.0) * s;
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
            "stride": tilemap_stride,
            "cursorCol": state.tilemap_cursor.0,
            "cursorRow": state.tilemap_cursor.1,
            "cellAddr": cell_addr,
            "cellAddrHex": format!("0x{cell_addr:06X}"),
            "text": decoded.as_ref().and_then(|d| d.get("text").and_then(Value::as_str)).unwrap_or(""),
            "cells": cells,
        })
    } else {
        json!({ "stride": 0, "text": "", "cells": [] })
    };

    let active_tab_entry = tabs.iter().find(|t| t.id == state.active_tab);
    let panel_notice = active_tab_entry.and_then(|t| if !t.supported { t.reason.clone() } else { None }).unwrap_or_default();

    state.serial = state.serial.wrapping_add(1);
    let serial = state.serial;
    let tile_image_url = if has_tile_sheet {
        format!("image://debug/{serial}/tile_sheet")
    } else if synth_tile_atlas.is_some() {
        format!("image://debug/{serial}/tile_atlas")
    } else {
        String::new()
    };
    let palette_image_url = if has_palette_swatch { format!("image://debug/{serial}/palette_swatch") } else { String::new() };
    let frame_image_url = format!("image://debug/{serial}/frame");

    let header_badge = if system.is_empty() {
        engine.clone()
    } else if engine.is_empty() {
        system.clone()
    } else {
        format!("{system} · {engine}")
    };
    let mut doc = serde_json::Map::new();
    doc.insert("hasSession".into(), json!(true));
    doc.insert("paused".into(), json!(paused));
    doc.insert("autoRefresh".into(), json!(auto_refresh));
    doc.insert("system".into(), json!(system));
    doc.insert("engine".into(), json!(engine));
    doc.insert("byteOrder".into(), json!(byte_order));
    doc.insert("frame".into(), json!(frame));
    doc.insert("tabs".into(), json!(tabs));
    doc.insert("activeTab".into(), json!(state.active_tab));
    doc.insert("panelNotice".into(), json!(panel_notice));
    doc.insert("spaces".into(), json!(spaces));
    doc.insert("selectedSpace".into(), json!(state.selected_space));
    doc.insert("selectedSpaceSideEffects".into(), json!(side_effects));
    doc.insert("memoryAddrHex".into(), json!(format!("{:06X}", state.memory_addr)));
    doc.insert("memoryRows".into(), json!(mem_rows));
    doc.insert("memoryCursor".into(), json!(memory_cursor));
    doc.insert("processors".into(), json!(processors));
    doc.insert("selectedCpu".into(), json!(state.selected_cpu));
    doc.insert("pcHex".into(), json!(pc.map(|v| format!("0x{v:06X}")).unwrap_or_default()));
    doc.insert("registers".into(), json!(registers));
    doc.insert("disasm".into(), json!(disasm));
    doc.insert("callStack".into(), json!(call_stack));
    doc.insert("sprites".into(), json!(sprites_fmt));
    doc.insert("maxSprites".into(), json!(max_sprites));
    doc.insert("spriteCursor".into(), json!(state.sprite_cursor));
    doc.insert("palettes".into(), json!(palettes_fmt));
    doc.insert("paletteCursor".into(), json!(state.palette_cursor));
    doc.insert(
        "tileConfig".into(),
        json!({
            "space": state.tile_space,
            "bpp": state.tile_bpp,
            "cols": state.tile_cols,
            "rows": tile_rows,
            "bytesPerTile": tile_bytes_per_tile,
            "cursorCol": state.tile_cursor.0,
            "cursorRow": state.tile_cursor.1,
        }),
    );
    doc.insert("tilemap".into(), json!(tilemap_probe));
    doc.insert("audioChannels".into(), json!(audio_channels));
    doc.insert("audioCursor".into(), json!(state.audio_cursor));
    doc.insert("dmaChannels".into(), json!(dma_fmt));
    doc.insert("vectors".into(), json!(vectors_fmt));
    doc.insert("breakpoints".into(), json!(breakpoints));
    doc.insert("watches".into(), json!(watches));
    doc.insert("gfxMeta".into(), json!({ "space": state.gfx_space, "frameText": format!("Frame #{frame}") }));
    doc.insert("inspector".into(), json!(state.probe));
    doc.insert("tileImageUrl".into(), json!(tile_image_url));
    doc.insert("paletteImageUrl".into(), json!(palette_image_url));
    doc.insert("frameImageUrl".into(), json!(frame_image_url));
    doc.insert("cliHistory".into(), json!(state.cli_history));
    doc.insert("headerBadge".into(), json!(header_badge));
    doc.insert("runBadge".into(), json!(if paused { "HALTED" } else { "RUNNING" }));
    doc.insert("bppChoices".into(), json!([1, 2, 4, 8]));
    doc.insert("keys".into(), keys_json());
    doc.insert("ops".into(), ops_json());
    doc.insert("labels".into(), labels_json());
    (Value::Object(doc), synth_tile_atlas)
}

/// Probes a tile in the tile atlas and populates `state.probe` with its space and byte address.
pub fn probe_tile_at(source: Option<&dyn DebugSource>, state: &mut WorkbenchState, col: u32, row: u32) {
    state.tile_cursor = (col, row);
    let bpt = match state.tile_bpp {
        1 => 8u32,
        2 => 16u32,
        4 => 32u32,
        8 => 64u32,
        _ => 32u32,
    };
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
        details: vec![
            ("Tile Index".into(), format!("#{idx} (0x{idx:03X})")),
            ("Format".into(), format!("{} bpp", state.tile_bpp)),
            ("Size".into(), format!("{bpt} bytes")),
            ("Grid".into(), format!("col {col}, row {row}")),
        ],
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
    state.probe = Some(ObjectProbe {
        kind: "tilemap".into(),
        title: format!("Map Cell ({col}, {row})"),
        space,
        addr,
        addr_hex: format!("0x{addr:06X}"),
        physical_text: phys,
        byte_len: s,
        summary: if text.is_empty() { format!("Stride {s}B") } else { text.clone() },
        details: vec![
            ("Cell".into(), format!("({col}, {row})")),
            ("Stride".into(), format!("{s} bytes")),
            ("Decoded".into(), text),
        ],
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
    let oam_addr = (index as u32).saturating_mul(4);
    state.probe = Some(ObjectProbe {
        kind: "sprite".into(),
        title: format!("Sprite #{index}"),
        space: state.sprite_space.clone(),
        addr: oam_addr,
        addr_hex: format!("0x{oam_addr:04X}"),
        physical_text: String::new(),
        byte_len: 4,
        summary: format!("({x}, {y}) · {w}×{h} · Tile 0x{tile:03X} · Pal {pal}"),
        details: vec![
            ("Position".into(), format!("({x}, {y})")),
            ("Size".into(), format!("{w}×{h}")),
            ("Tile".into(), format!("0x{tile:03X}")),
            ("Palette / Prio".into(), format!("Pal {pal} · Prio {prio}")),
        ],
    });
}

/// Probes palette entry `idx` and populates `state.probe`.
pub fn probe_palette(state: &mut WorkbenchState, palettes: &[Value], idx: usize) {
    state.palette_cursor = idx;
    let Some(p) = palettes.get(idx) else { return };
    let pal_idx = p.get("index").and_then(Value::as_u64).unwrap_or(idx as u64);
    let colors = p.get("colors").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
    let addr = (pal_idx as u32).saturating_mul((colors as u32).max(1) * 2);
    state.probe = Some(ObjectProbe {
        kind: "palette".into(),
        title: format!("Palette #{pal_idx}"),
        space: state.palette_space.clone(),
        addr,
        addr_hex: format!("0x{addr:04X}"),
        physical_text: String::new(),
        byte_len: ((colors as u32).max(1)) * 2,
        summary: format!("{colors} colors"),
        details: vec![
            ("Palette Bank".into(), format!("#{pal_idx}")),
            ("Swatches".into(), format!("{colors} colors")),
        ],
    });
}

fn resolve_physical_text(source: Option<&dyn DebugSource>, addr: u32) -> String {
    let Some(src) = source else { return String::new() };
    let Ok(Some(v)) = src.resolve_physical(addr) else { return String::new() };
    let space = v.get("space").and_then(Value::as_str).unwrap_or("");
    let offset = v.get("offset").and_then(Value::as_u64).unwrap_or(0);
    if space.is_empty() { String::new() } else { format!("{space} + 0x{offset:06X}") }
}

/// Executes a step/run control op (`step`, `stepOver`, `stepOut`, `stepFrame`) via `SessionService`.
pub fn dispatch_run_op(rt: &Runtime, sid: SessionId, op: &str, cpu: u32) -> Result<(), String> {
    let svc = rt.session_service(sid, 0).map_err(|e| e.to_string())?;
    let code = match op {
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
                "capabilities": if self.processors.is_empty() { vec!["freezes"] } else { vec!["breakpoints", "watches"] },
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
            Ok(json!([]))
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
            if self.has_sprites {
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
            Ok(json!([]))
        }
        fn vectors(&self) -> Result<Value, String> {
            Ok(json!([]))
        }
        fn tilemap_entry(&self, _space: &str, _addr: u32) -> Result<Value, String> {
            Ok(json!({ "stride": self.stride, "text": "tile=$012 pal=3" }))
        }
        fn tile_pixels(&self, _space: &str, addr: u32, _bpp: u32) -> Result<Vec<u8>, String> {
            if self.has_tiles && addr < 64 { Ok(vec![1; 64]) } else { Ok(vec![]) }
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
            processors: vec![json!({ "index": 0, "name": "CPU", "pc": 0x8000 })],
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

        // Revalidate and clear tile/tilemap spaces when switching cores or closing session.
        let wram_only = FakeDebug::default();
        let (_, _) = collect_view(Some(&wram_only), &mut st, true, false);
        assert!(st.tile_space.is_empty());
        assert!(st.tilemap_space.is_empty());
        st.tile_space = "CHR".into();
        let (_, _) = collect_view(None, &mut st, false, false);
        assert!(st.tile_space.is_empty());
    }
}
