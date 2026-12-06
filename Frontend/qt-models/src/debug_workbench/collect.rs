//! Workbench snapshot orchestration combining CPU, Memory, PPU/GFX, Audio/Bus/MMIO, and Stack Health views.

use super::catalog::{build_tabs, build_tool_groups, keys_json, labels_json, ops_json, parse_core_counters, parse_core_phases};
use super::collect_cpu::{collect_cpu_trace, collect_memory_cdl};
use super::collect_ppu::{collect_ppu_gfx, prepare_tile_atlas};
use super::formatters::{format_dma_entries, format_mmio_entries, format_unit_reg_entries, format_vector_entries};
use super::stack_health::insert_stack_health;
use super::synth::{has_valid_packed_image, synthesize_audio_scope_samples};
use super::{
    space_named, tool_for_tab, DebugSource, DebugTab, ToolGroup, WorkbenchState, TELEMETRY_APU, TELEMETRY_COPROCESSOR,
    TELEMETRY_VIDEO,
};
use serde_json::{json, Value};

/// Snapshot document plus optional synthesized image buffers for `image://debug/`.
pub struct CollectedView {
    pub doc: Value,
    pub tile_atlas: Option<(Vec<u8>, i32, i32)>,
    pub tilemap_render: Option<(Vec<u8>, i32, i32)>,
    pub sprite_atlas: Option<(Vec<u8>, i32, i32)>,
    pub probe_preview: Option<(Vec<u8>, i32, i32)>,
    pub audio_scope: Option<(Vec<u8>, i32, i32)>,
    pub gfx_image: Option<(Vec<u8>, i32, i32)>,
    pub hw_events_canvas: Option<(Vec<u8>, i32, i32)>,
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

fn collect_idle_view(state: &mut WorkbenchState, paused: bool, auto_refresh: bool) -> CollectedView {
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
    doc.insert("memSearch".into(), json!({ "kind": state.mem_search_kind, "kindLabel": "HEX", "pattern": "", "total": 0, "truncated": false, "statusText": "", "matches": [], "cursor": 0 }));
    doc.insert("memOverlays".into(), json!({ "heatmap": false, "cdl": false, "canCdl": false }));
    doc.insert("processors".into(), json!([]));
    doc.insert("selectedCpu".into(), json!(0));
    doc.insert("writableRegisters".into(), json!(false));
    doc.insert("cpuSubPane".into(), json!(0));
    doc.insert("regCursor".into(), json!(0));
    doc.insert("disasmHints".into(), json!(["auto"]));
    doc.insert("disasmHint".into(), json!("auto"));
    doc.insert("disasmHintLabel".into(), json!("Mode: AUTO"));
    doc.insert("pcHex".into(), json!(""));
    doc.insert("disasmCursor".into(), json!(0));
    doc.insert("registers".into(), json!([]));
    doc.insert("disasm".into(), json!([]));
    doc.insert("callStack".into(), json!([]));
    doc.insert("trace".into(), json!({ "supported": false, "armed": false, "buffered": 0, "total": 0, "condition": "", "conditionLabel": "", "streaming": false, "statusText": "", "cursor": 0, "rows": [] }));
    doc.insert("cdl".into(), json!({ "supported": false, "armed": false, "space": "", "coverageText": "", "spaces": [] }));
    doc.insert("hwEvents".into(), json!({ "supported": false, "armed": false, "which": 0, "backdrop": true, "categoriesMask": 0x0FFF, "categories": [], "rasterText": "", "crosshairX": 0.0, "crosshairY": 0.0, "imageUrl": "", "cursor": 0, "events": [] }));
    doc.insert("sprites".into(), json!([]));
    doc.insert("palettes".into(), json!([]));
    doc.insert("tilemapLayers".into(), json!([]));
    doc.insert("selectedTilemapLayer".into(), json!(0));
    doc.insert("tilemap".into(), json!({ "cells": [], "cols": 0, "rows": 0, "gridCols": 1, "stride": 0, "renderUrl": "", "hasRendered": false, "renderedMode": true, "showScroll": true, "showSprites": false, "showGrid": false }));
    doc.insert("audioChannels".into(), json!([]));
    doc.insert("audioPeek".into(), json!({ "available": false, "rate": 0, "peak": 0.0, "samples": 0, "imageUrl": "" }));
    doc.insert("dmaChannels".into(), json!([]));
    doc.insert("vectors".into(), json!([]));
    doc.insert("hwUnits".into(), json!([]));
    doc.insert("mmio".into(), json!({ "supported": false, "system": "", "selectedGroup": "", "groups": [], "cursor": 0, "fieldCursor": 0, "registers": [] }));
    doc.insert("corePhases".into(), json!([]));
    doc.insert("coreCounters".into(), json!([]));
    insert_stack_health(&mut doc, state);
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
    doc.insert("hwEventsImageUrl".into(), json!(""));
    doc.insert("cliHistory".into(), json!(state.cli_history));
    doc.insert("headerBadge".into(), json!("Telemetry"));
    doc.insert("runBadge".into(), json!("IDLE"));
    doc.insert("bppChoices".into(), json!([1, 2, 4, 8]));
    doc.insert("keys".into(), keys_json());
    doc.insert("ops".into(), ops_json());
    doc.insert("labels".into(), labels_json());
    doc.insert("eraseIcon".into(), json!(crate::search_eclipse::ERASE_ICON));
    CollectedView {
        doc: Value::Object(doc),
        tile_atlas: None,
        tilemap_render: None,
        sprite_atlas: None,
        probe_preview: None,
        audio_scope: None,
        gfx_image: None,
        hw_events_canvas: None,
        core_halted: false,
        mem_buf: Vec::new(),
    }
}

struct UnitsMmioPre {
    hw_units: Vec<Value>,
    mmio_groups: Vec<String>,
    has_mmio_schema: bool,
    mmio_rows: Vec<Value>,
}

fn collect_units_mmio(src: &dyn DebugSource, state: &WorkbenchState, debug_caps: Option<&Value>, caps: &[String]) -> UnitsMmioPre {
    let mut hw_units = Vec::new();
    let mut mmio_groups: Vec<String> = debug_caps
        .and_then(|dc| dc.get("mmio_groups").and_then(Value::as_array))
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    let has_mmio_schema = debug_caps.and_then(|dc| dc.get("has_mmio_schema").and_then(Value::as_bool)).unwrap_or(false)
        || caps.iter().any(|c| c == "mmio");
    let mut mmio_rows = Vec::new();
    if state.active_tab == "units" {
        let group_opt = (!state.mmio_group.is_empty()).then_some(state.mmio_group.as_str());
        if let Ok(Some(mmio_val)) = src.mmio_registers(group_opt) {
            if let Some(arr) = mmio_val.get("groups").and_then(Value::as_array) {
                mmio_groups = arr.iter().filter_map(Value::as_str).map(str::to_owned).collect();
            }
            if let Some(regs) = mmio_val.get("registers").and_then(Value::as_array) {
                mmio_rows = format_mmio_entries(regs.clone());
            }
        }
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
    UnitsMmioPre { hw_units, mmio_groups, has_mmio_schema, mmio_rows }
}

struct AudioBusMmioCollected {
    core_phases: Vec<Value>,
    core_counters: Vec<Value>,
    audio_scope: Option<(Vec<u8>, i32, i32)>,
    audio_peek_doc: Value,
    dma_fmt: Vec<Value>,
    vectors_fmt: Vec<Value>,
    hw_units: Vec<Value>,
    mmio_doc: Value,
}

#[allow(clippy::too_many_arguments)]
fn collect_audio_bus_mmio(
    src: &dyn DebugSource,
    state: &mut WorkbenchState,
    spaces: &[Value],
    dma_channels: Vec<Value>,
    vectors: Vec<Value>,
    code_space: Option<&str>,
    big_endian: bool,
    serial: u64,
    need_telemetry: bool,
    units_mmio: UnitsMmioPre,
    system: &str,
) -> AudioBusMmioCollected {
    // Core frame phases and telemetry counters (strict v1.6 TELEMETRY_PHASES / TELEMETRY_COUNTERS arrays).
    let core_phases = if need_telemetry { parse_core_phases(src.telemetry_phases().ok().flatten()) } else { Vec::new() };
    let core_counters = if need_telemetry { parse_core_counters(src.telemetry_counters().ok().flatten()) } else { Vec::new() };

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

    let dma_fmt = format_dma_entries(dma_channels);
    let vec_space = code_space.or_else(|| space_named(spaces, &["CPUBUS", "BUS", "Z80BUS", "M68KBUS", "ROM", "WRAM"]));
    let vectors_fmt = format_vector_entries(vectors, Some(src), vec_space, big_endian);

    let UnitsMmioPre { hw_units, mmio_groups, has_mmio_schema, mmio_rows } = units_mmio;
    if !mmio_rows.is_empty() {
        state.mmio_cursor = state.mmio_cursor.min(mmio_rows.len() - 1);
        let flen = mmio_rows[state.mmio_cursor].get("fields").and_then(Value::as_array).map_or(0, Vec::len);
        state.mmio_field_cursor = if flen > 0 { state.mmio_field_cursor.min(flen - 1) } else { 0 };
    } else {
        state.mmio_cursor = 0;
        state.mmio_field_cursor = 0;
    }
    let mmio_doc = json!({
        "supported": has_mmio_schema || !mmio_rows.is_empty(),
        "system": system,
        "selectedGroup": state.mmio_group,
        "groups": mmio_groups,
        "cursor": state.mmio_cursor,
        "fieldCursor": state.mmio_field_cursor,
        "registers": mmio_rows,
    });

    AudioBusMmioCollected { core_phases, core_counters, audio_scope, audio_peek_doc, dma_fmt, vectors_fmt, hw_units, mmio_doc }
}

/// Builds a tab-lazy workbench snapshot JSON plus synthesized PPU/Audio/GFX RGBA buffers.
pub fn collect_workbench(
    source: Option<&dyn DebugSource>,
    state: &mut WorkbenchState,
    paused: bool,
    auto_refresh: bool,
) -> CollectedView {
    let Some(src) = source else {
        return collect_idle_view(state, paused, auto_refresh);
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
    let palettes = src.palettes().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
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

    let tile_prep = prepare_tile_atlas(src, state, &spaces, &palettes, debug_caps.as_ref(), packed_tile_sheet.as_ref(), has_tile_sheet);

    let tabs = build_tabs(
        true,
        has_tile_sheet,
        tile_prep.has_tile_pixels,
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

    let units_mmio = collect_units_mmio(src, state, debug_caps.as_ref(), &caps);
    let tools = build_tool_groups(true, &architecture, &tabs, &caps, !units_mmio.hw_units.is_empty() || units_mmio.has_mmio_schema);
    let valid_tab = tabs.iter().any(|t| t.id == state.active_tab)
        || tools.iter().any(|g| g.sub_tabs.iter().any(|s| s.id == state.active_tab));
    if !valid_tab {
        state.active_tab = "telemetry".to_owned();
    }
    let active_tool = tool_for_tab(&state.active_tab);
    state.tool_subtabs.insert(active_tool.to_owned(), state.active_tab.clone());
    let sub_tabs = tools.iter().find(|g| g.id == active_tool).map(|g| g.sub_tabs.clone()).unwrap_or_default();

    let can_cdl = debug_caps.as_ref().and_then(|dc| dc.get("can_cdl").and_then(Value::as_bool)).unwrap_or(false)
        || caps.iter().any(|c| c == "cdl");
    let can_trace = debug_caps.as_ref().and_then(|dc| dc.get("can_trace").and_then(Value::as_bool)).unwrap_or(false)
        || caps.iter().any(|c| c == "trace");
    let can_hw_events = debug_caps.as_ref().and_then(|dc| dc.get("can_hw_events").and_then(Value::as_bool)).unwrap_or(false)
        || caps.iter().any(|c| c == "hw_events");
    let has_rendered_tilemaps = debug_caps.as_ref().and_then(|dc| dc.get("has_rendered_tilemaps").and_then(Value::as_bool)).unwrap_or(false);

    let mem = collect_memory_cdl(src, state, &spaces, need_mem, can_cdl);
    let cpu = collect_cpu_trace(src, state, &spaces, &processors, debug_caps.as_ref(), active_tool, need_cpu, can_cdl, can_trace);

    state.serial = state.serial.wrapping_add(1);
    let serial = state.serial;
    let audio_bus = collect_audio_bus_mmio(
        src,
        state,
        &spaces,
        dma_channels,
        vectors,
        cpu.code_space,
        big_endian,
        serial,
        need_telemetry,
        units_mmio,
        &system,
    );
    let ppu = collect_ppu_gfx(
        src,
        state,
        debug_caps.as_ref(),
        sprites,
        &palettes,
        tilemap_layers_raw.as_ref(),
        tilemap_stride,
        need_ppu,
        has_tile_sheet,
        tile_prep.synth_tile_atlas.is_some(),
        has_palette_swatch,
        has_rendered_tilemaps,
        can_hw_events,
        serial,
    );

    let active_tab_entry = tabs.iter().find(|t| t.id == state.active_tab).or_else(|| sub_tabs.iter().find(|t| t.id == state.active_tab));
    let panel_notice = active_tab_entry.and_then(|t| if !t.supported { t.reason.clone() } else { None }).unwrap_or_default();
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
    doc.insert("selectedSpaceSideEffects".into(), json!(mem.side_effects));
    doc.insert("memoryAddrHex".into(), json!(format!("{:06X}", state.memory_addr)));
    doc.insert("memorySeekLabel".into(), json!(format!("Seek {:06X}", state.memory_addr)));
    doc.insert("memoryRows".into(), json!(mem.mem_rows));
    doc.insert("memoryCursor".into(), json!(mem.memory_cursor));
    doc.insert("memSearch".into(), mem.mem_search_doc);
    doc.insert("memOverlays".into(), mem.mem_overlays_doc);
    doc.insert("processors".into(), json!(processors));
    doc.insert("selectedCpu".into(), json!(state.selected_cpu));
    doc.insert("writableRegisters".into(), json!(cpu.writable_registers));
    doc.insert("cpuSubPane".into(), json!(state.cpu_sub_pane));
    doc.insert("regCursor".into(), json!(state.reg_cursor));
    doc.insert("disasmHints".into(), json!(cpu.disasm_hints));
    doc.insert("disasmHint".into(), json!(state.disasm_hint));
    doc.insert("disasmHintLabel".into(), json!(cpu.disasm_hint_label));
    doc.insert("pcHex".into(), json!(cpu.pc.map(|v| format!("0x{v:06X}")).unwrap_or_default()));
    doc.insert("disasmCursor".into(), json!(state.disasm_cursor));
    doc.insert("registers".into(), json!(cpu.registers));
    doc.insert("disasm".into(), json!(cpu.disasm));
    doc.insert("callStack".into(), json!(cpu.call_stack));
    doc.insert("trace".into(), cpu.trace_doc);
    doc.insert("cdl".into(), cpu.cdl_doc);
    doc.insert("hwEvents".into(), ppu.hw_events_doc);
    doc.insert("sprites".into(), json!(ppu.sprites_fmt));
    doc.insert("maxSprites".into(), json!(max_sprites));
    doc.insert("spriteCursor".into(), json!(state.sprite_cursor));
    doc.insert("palettes".into(), json!(ppu.palettes_fmt));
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
            "rows": tile_prep.tile_rows,
            "bytesPerTile": tile_prep.tile_bytes_per_tile,
            "cursorCol": state.tile_cursor.0,
            "cursorRow": state.tile_cursor.1,
        }),
    );
    doc.insert("tilemapLayers".into(), json!(ppu.layer_summaries));
    doc.insert("selectedTilemapLayer".into(), json!(state.tilemap_layer));
    doc.insert("tilemap".into(), json!(ppu.tilemap_probe));
    doc.insert("audioChannels".into(), json!(audio_channels));
    doc.insert("audioCursor".into(), json!(state.audio_cursor));
    doc.insert("audioPeek".into(), json!(audio_bus.audio_peek_doc));
    doc.insert("dmaChannels".into(), json!(audio_bus.dma_fmt));
    doc.insert("dmaCursor".into(), json!(state.dma_cursor));
    doc.insert("vectors".into(), json!(audio_bus.vectors_fmt));
    doc.insert("vectorCursor".into(), json!(state.vector_cursor));
    doc.insert("hwUnits".into(), json!(audio_bus.hw_units));
    doc.insert("unitCursor".into(), json!(state.unit_cursor));
    doc.insert("mmio".into(), audio_bus.mmio_doc);
    doc.insert("corePhases".into(), json!(audio_bus.core_phases));
    doc.insert("coreCounters".into(), json!(audio_bus.core_counters));
    insert_stack_health(&mut doc, state);
    doc.insert("breakpoints".into(), json!(cpu.breakpoints));
    doc.insert("bpCursor".into(), json!(state.bp_cursor));
    doc.insert("watches".into(), json!(cpu.watches));
    doc.insert("watchCursor".into(), json!(state.watch_cursor));
    doc.insert("freezes".into(), json!(cpu.freezes));
    doc.insert("freezeCursor".into(), json!(state.freeze_cursor));
    doc.insert("labelsList".into(), json!(cpu.labels_list));
    doc.insert("coverage".into(), json!(cpu.coverage_doc));
    doc.insert("profile".into(), json!(cpu.profile_doc));
    doc.insert("gfxViews".into(), json!(ppu.gfx_views));
    doc.insert("selectedGfxView".into(), json!(state.selected_gfx_view));
    doc.insert("gfxCmdCursor".into(), json!(state.gfx_cmd_cursor));
    doc.insert(
        "gfxView".into(),
        json!({
            "id": state.selected_gfx_view,
            "label": ppu.gfx_label,
            "kind": ppu.gfx_kind,
            "isCommands": ppu.gfx_kind == "commands",
            "hasSummary": !ppu.gfx_summary.is_empty(),
            "space": ppu.gfx_view_space,
            "title": ppu.gfx_title,
            "summary": ppu.gfx_summary,
            "entries": ppu.gfx_entries,
            "imageUrl": ppu.gfx_image_url,
        }),
    );
    doc.insert("gfxMeta".into(), json!({ "space": ppu.gfx_view_space, "frameText": format!("Frame #{frame}") }));
    doc.insert("inspector".into(), json!(state.probe));
    doc.insert("tileImageUrl".into(), json!(ppu.tile_image_url));
    doc.insert("tilemapImageUrl".into(), json!(ppu.tilemap_image_url));
    doc.insert("spriteAtlasUrl".into(), json!(ppu.sprite_atlas_url));
    doc.insert("paletteImageUrl".into(), json!(ppu.palette_image_url));
    doc.insert("frameImageUrl".into(), json!(if ppu.gfx_kind == "image" && !ppu.gfx_image_url.is_empty() { ppu.gfx_image_url } else { ppu.frame_image_url }));
    doc.insert("liveFrameUrl".into(), json!(ppu.live_frame_url));
    doc.insert("hwEventsImageUrl".into(), json!(ppu.hw_events_image_url));
    doc.insert("cliHistory".into(), json!(state.cli_history));
    doc.insert("headerBadge".into(), json!(header_badge));
    doc.insert("runBadge".into(), json!(run_badge));
    doc.insert("bppChoices".into(), json!(tile_prep.bpp_choices));
    doc.insert("keys".into(), keys_json());
    doc.insert("ops".into(), ops_json());
    doc.insert("labels".into(), labels_json());
    doc.insert("eraseIcon".into(), json!(crate::search_eclipse::ERASE_ICON));
    CollectedView {
        doc: Value::Object(doc),
        tile_atlas: tile_prep.synth_tile_atlas,
        tilemap_render: ppu.tilemap_render,
        sprite_atlas: ppu.sprite_atlas,
        probe_preview: ppu.probe_preview,
        audio_scope: audio_bus.audio_scope,
        gfx_image: ppu.gfx_image,
        hw_events_canvas: ppu.hw_events_canvas,
        core_halted,
        mem_buf: mem.mem_buf,
    }
}
