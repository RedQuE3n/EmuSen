//! Pure Rust state, dynamic capability discovery, visual synthesizers, and probe logic for Core Debug.

mod catalog;
mod collect;
mod collect_cpu;
mod collect_ppu;
mod formatters;
mod probes;
mod source;
mod stack_health;
mod synth;
#[cfg(test)]
mod tests;

pub use catalog::{build_tabs, build_tool_groups, keys_json, labels_json, ops_json, parse_core_counters, parse_core_phases};
pub use collect::{collect_view, collect_workbench, CollectedView};
pub use formatters::{
    compute_mmio_field_toggle, format_dma_entries, format_hex_rows, format_hex_rows_annotated, format_mmio_entries,
    format_search_matches, format_stack_entries, format_vector_entries,
};
pub use probes::{
    probe_audio_at, probe_bp_at, probe_disasm_at, probe_dma_at, probe_gfx_command, probe_hw_event_at,
    probe_hw_event_near, probe_memory_at, probe_mmio_reg, probe_palette, probe_palette_swatch, probe_register_at,
    probe_sprite, probe_tile_at, probe_tilemap_at, probe_trace_at, probe_unit_reg, probe_vector_at, probe_watch_at,
};
pub use source::{dispatch_diag_op, dispatch_run_op, watch_probe, DebugSource, LiveDebugSource};
pub use stack_health::{format_stack_health, probe_stack_event_at, probe_stack_thread_at};
pub use synth::{
    bytes_per_tile_for_bpp, synthesize_audio_scope, synthesize_audio_scope_samples, synthesize_probe_preview,
    synthesize_sprite_atlas, synthesize_tile_atlas, synthesize_tile_atlas_with_palette, synthesize_tilemap_render,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
#[cfg(test)]
use stack_health::{format_delta_us, insert_stack_health_from};
use std::collections::HashMap;

const TELEMETRY_VIDEO: u32 = 1;
const TELEMETRY_APU: u32 = 2;
const TELEMETRY_COPROCESSOR: u32 = 3;

const CDL_EXEC_OPCODE: u8 = 0x01;
const CDL_EXEC_OPERAND: u8 = 0x02;
const CDL_DATA_READ: u8 = 0x04;
const CDL_DATA_WRITE: u8 = 0x08;
const CDL_SUB_ENTRY: u8 = 0x20;
const CDL_DRAWN_PPU: u8 = 0x40;
const CDL_PCM_AUDIO: u8 = 0x80;

/// Hardware event category bits, short display labels, and canvas accent colors.
pub const HW_EVENT_CATEGORIES: &[(u32, &str, &str)] = &[
    (1, "PPU W", "#F59E0B"),
    (2, "PPU R", "#FBBF24"),
    (4, "VRAM", "#38BDF8"),
    (8, "PAL", "#E879F9"),
    (16, "OAM", "#FB7185"),
    (32, "DMA", "#A78BFA"),
    (64, "IRQ", "#EF4444"),
    (128, "NMI", "#F43F5E"),
    (256, "APU", "#34D399"),
    (512, "MAP", "#2DD4BF"),
    (1024, "GPU", "#60A5FA"),
    (2048, "COP", "#C084FC"),
];

/// Supported memory search kinds and UI labels.
pub const MEM_SEARCH_KINDS: &[(&str, &str)] = &[
    ("hex", "HEX"),
    ("u8", "U8"),
    ("u16le", "U16 LE"),
    ("u16be", "U16 BE"),
    ("u32le", "U32 LE"),
    ("u32be", "U32 BE"),
    ("ascii", "ASCII"),
    ("relative", "REL"),
];

/// Memory page size displayed in the hex viewer.
pub const MEMORY_PAGE_BYTES: usize = 256;


/// Maps any panel/sub-tab id to one of the 6 Eclipse 2.0 Left Rail tool groups.
pub fn tool_for_tab(tab: &str) -> &'static str {
    match tab {
        "telemetry" | "stack" => "telemetry",
        "cli" => "cli",
        "cpu" | "breakpoints" | "profile" | "trace" => "cpu",
        "memory" | "freezes" => "memory",
        "tilemaps" | "tiles" | "sprites" | "palettes" | "gfx" | "ppu" | "events" => "ppu",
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
    #[serde(default)]
    pub cell_bgs: Vec<String>,
    #[serde(default)]
    pub cell_fgs: Vec<String>,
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
    pub disasm_hint: String,
    pub cpu_sub_pane: u8,
    pub reg_cursor: usize,
    pub trace_cursor: usize,
    pub trace_condition: String,
    pub trace_stream_path: String,
    pub trace_last_export: String,
    pub cdl_space: String,
    pub cdl_last_path: String,
    pub hw_events_which: u32,
    pub hw_events_mask: u32,
    pub hw_events_backdrop: bool,
    pub hw_events_cursor: (i32, i32),
    pub hw_events_selected_idx: usize,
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
    pub tilemap_rendered_mode: bool,
    pub tilemap_show_scroll: bool,
    pub tilemap_show_sprites: bool,
    pub tilemap_show_grid: bool,
    pub mem_search_kind: String,
    pub mem_search_pattern: String,
    pub mem_search_matches: Vec<Value>,
    pub mem_search_total: u64,
    pub mem_search_truncated: bool,
    pub mem_search_cursor: usize,
    pub mem_heatmap_enabled: bool,
    pub mem_cdl_overlay_enabled: bool,
    pub mmio_group: String,
    pub mmio_cursor: usize,
    pub mmio_field_cursor: usize,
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
    pub stack_pane: u8,
    pub stack_thread_cursor: usize,
    pub stack_event_cursor: usize,
    pub stack_last_dump: String,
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
            disasm_hint: "auto".to_owned(),
            cpu_sub_pane: 0,
            reg_cursor: 0,
            trace_cursor: 0,
            trace_condition: String::new(),
            trace_stream_path: String::new(),
            trace_last_export: String::new(),
            cdl_space: String::new(),
            cdl_last_path: String::new(),
            hw_events_which: 0,
            hw_events_mask: 0x0FFF,
            hw_events_backdrop: true,
            hw_events_cursor: (0, 0),
            hw_events_selected_idx: 0,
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
            tilemap_rendered_mode: true,
            tilemap_show_scroll: true,
            tilemap_show_sprites: false,
            tilemap_show_grid: false,
            mem_search_kind: "hex".to_owned(),
            mem_search_pattern: String::new(),
            mem_search_matches: Vec::new(),
            mem_search_total: 0,
            mem_search_truncated: false,
            mem_search_cursor: 0,
            mem_heatmap_enabled: false,
            mem_cdl_overlay_enabled: false,
            mmio_group: String::new(),
            mmio_cursor: 0,
            mmio_field_cursor: 0,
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
            stack_pane: 0,
            stack_thread_cursor: 0,
            stack_event_cursor: 0,
            stack_last_dump: String::new(),
            probe: None,
            cli_history: Vec::new(),
            serial: 1,
        }
    }
}

/// Parses a hex address or value string (`$1A40`, `0x1A40`, `1A40`).
pub fn parse_addr(text: &str) -> Option<u32> {
    parse_hex_u64(text).and_then(|v| u32::try_from(v).ok())
}

/// Parses a 64-bit hex value string (`$FFFFFFFF80000040`, `0x1A40`, `1A40`).
pub fn parse_hex_u64(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .or_else(|| trimmed.strip_prefix('$'))
        .unwrap_or(trimmed);
    u64::from_str_radix(hex, 16).ok()
}

/// Sanitizes a path component to `[A-Za-z0-9._-]`, stripping traversal and path separators.
pub fn sanitize_artifact_component(raw: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    while out.contains("..") {
        out = out.replace("..", "_");
    }
    let trimmed = out.trim_matches(|c| c == '.' || c == '_' || c == '-');
    if trimmed.is_empty() { fallback.to_owned() } else { trimmed.to_owned() }
}

/// Resolves the Galaxia-backed debug artifact output directory (`DIR_LOGS/debug` or `DIR_HOME/debug`).
pub fn resolve_debug_artifact_dir(platform_library: &str) -> std::path::PathBuf {
    use emusen_platform_client::galaxia::consts::{DIR_HOME, DIR_LOGS};
    use emusen_platform_client::Platform;
    let dir = if !platform_library.is_empty() {
        if let Ok(platform) = Platform::load(platform_library) {
            platform
                .directory(DIR_LOGS)
                .ok()
                .flatten()
                .or_else(|| platform.directory(DIR_HOME).ok().flatten())
                .map(|p| p.join("debug"))
        } else {
            None
        }
    } else {
        None
    }
    .unwrap_or_else(|| crate::themes::user_cache_root().join("debug"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Builds a sanitized Galaxia-backed file path for `.trace` and `.cdl` debug artifacts.
pub fn build_debug_artifact_path(platform_library: &str, system_label: &str, name: &str, ext: &str) -> String {
    let tag = sanitize_artifact_component(system_label, "session");
    let stem = sanitize_artifact_component(name, "artifact");
    let suffix = sanitize_artifact_component(ext, "dat");
    resolve_debug_artifact_dir(platform_library)
        .join(format!("emusen-{tag}-{stem}.{suffix}"))
        .to_string_lossy()
        .into_owned()
}

fn space_named<'a>(spaces: &'a [Value], candidates: &[&str]) -> Option<&'a str> {
    for want in candidates {
        if let Some(found) = spaces.iter().filter_map(|s| s.get("name").and_then(Value::as_str)).find(|n| n.eq_ignore_ascii_case(want)) {
            return Some(found);
        }
    }
    None
}
