//! PPU tile atlas, tilemap layers, sprite atlas, GFX pipeline views, and HW event viewer collectors.

use super::formatters::{format_hw_event_entries, format_palette_entries, format_sprite_entries};
use super::synth::{
    bytes_per_tile_for_bpp, synthesize_probe_preview, synthesize_sprite_atlas, synthesize_tile_atlas_with_palette,
    synthesize_tilemap_render,
};
use super::{space_named, DebugSource, WorkbenchState, HW_EVENT_CATEGORIES};
use serde_json::{json, Value};

pub(super) struct TileAtlasPrep {
    pub bpp_choices: Vec<u64>,
    pub synth_tile_atlas: Option<(Vec<u8>, i32, i32)>,
    pub tile_bytes_per_tile: u32,
    pub tile_rows: u32,
    pub has_tile_pixels: bool,
}

pub(super) struct PpuGfxCollected {
    pub sprite_atlas: Option<(Vec<u8>, i32, i32)>,
    pub sprite_atlas_url: String,
    pub sprites_fmt: Vec<Value>,
    pub palettes_fmt: Vec<Value>,
    pub tilemap_render: Option<(Vec<u8>, i32, i32)>,
    pub layer_summaries: Vec<Value>,
    pub tilemap_probe: Value,
    pub probe_preview: Option<(Vec<u8>, i32, i32)>,
    pub tile_image_url: String,
    pub tilemap_image_url: String,
    pub palette_image_url: String,
    pub frame_image_url: String,
    pub live_frame_url: String,
    pub gfx_views: Vec<Value>,
    pub gfx_label: String,
    pub gfx_kind: String,
    pub gfx_view_space: String,
    pub gfx_title: String,
    pub gfx_summary: String,
    pub gfx_entries: Vec<Value>,
    pub gfx_image_url: String,
    pub gfx_image: Option<(Vec<u8>, i32, i32)>,
    pub hw_events_canvas: Option<(Vec<u8>, i32, i32)>,
    pub hw_events_doc: Value,
    pub hw_events_image_url: String,
}

pub(super) fn prepare_tile_atlas(
    src: &dyn DebugSource,
    state: &mut WorkbenchState,
    spaces: &[Value],
    palettes: &[Value],
    debug_caps: Option<&Value>,
    packed_tile_sheet: Option<&Vec<u8>>,
    has_tile_sheet: bool,
) -> TileAtlasPrep {
    if let Some(dc) = debug_caps {
        let cap_tile_spaces: Vec<&str> = dc
            .get("tile_spaces")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        if cap_tile_spaces.is_empty() {
            state.tile_space.clear();
        } else if state.tile_space.is_empty() || !cap_tile_spaces.iter().any(|s| s.eq_ignore_ascii_case(&state.tile_space)) {
            state.tile_space = cap_tile_spaces[0].to_owned();
        }
    } else if state.tile_space.is_empty() || space_named(spaces, &[&state.tile_space]).is_none() {
        state.tile_space = space_named(spaces, &["CHR", "VRAM"]).unwrap_or("").to_owned();
    }
    if state.tilemap_space.is_empty() || space_named(spaces, &[&state.tilemap_space]).is_none() {
        state.tilemap_space = space_named(spaces, &["VRAM", "CIRAM", "NAMETABLE"]).unwrap_or("").to_owned();
    }
    state.sprite_space = space_named(spaces, &["OAM", "SPRAM", "SPRITES"]).unwrap_or("").to_owned();
    state.palette_space = space_named(spaces, &["CGRAM", "PALETTE", "CRAM", "PAL"]).unwrap_or("").to_owned();
    state.gfx_space = space_named(spaces, &["VRAM", "TMEM", "FRAMEBUFFER", "RDRAM"]).unwrap_or("").to_owned();

    let bpp_choices: Vec<u64> = debug_caps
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
        if let Some(buf) = packed_tile_sheet {
            if let Some(b) = buf.get(4..8) {
                let h = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                tile_rows = ((h / 8).max(1)) as u32;
            }
        }
    }
    let mut has_tile_pixels = false;
    if state.active_tab == "tiles" && !has_tile_sheet && !state.tile_space.is_empty() {
        if let Some((rgba, w, h, bpt)) =
            synthesize_tile_atlas_with_palette(src, &state.tile_space, state.tile_bpp, state.tile_cols, 128, palettes, state.tile_palette)
        {
            has_tile_pixels = true;
            tile_bytes_per_tile = bpt;
            tile_rows = ((h / 8).max(1)) as u32;
            synth_tile_atlas = Some((rgba, w, h));
        }
    } else if !state.tile_space.is_empty() {
        has_tile_pixels = src.tile_pixels(&state.tile_space, 0, state.tile_bpp).is_ok_and(|px| px.len() >= 64);
    }

    TileAtlasPrep { bpp_choices, synth_tile_atlas, tile_bytes_per_tile, tile_rows, has_tile_pixels }
}

#[allow(clippy::too_many_arguments)]
fn collect_tilemaps(
    src: &dyn DebugSource,
    state: &mut WorkbenchState,
    tilemap_layers_raw: Option<&Vec<Value>>,
    palettes: &[Value],
    tilemap_stride: i64,
    need_ppu: bool,
    has_rendered_tilemaps: bool,
    serial: u64,
) -> (Option<(Vec<u8>, i32, i32)>, Vec<Value>, Value) {
    let mut tilemap_render = None;
    let mut layer_summaries = Vec::new();
    let tilemap_probe = if let Some(layers) = tilemap_layers_raw.filter(|l| !l.is_empty()) {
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
        let mut used_rendered_tilemap = false;
        if state.active_tab == "tilemaps" {
            if has_rendered_tilemaps && state.tilemap_rendered_mode {
                let q = format!(
                    "tilemap:{}?scroll={}&sprites={}&grid={}",
                    state.tilemap_layer,
                    u8::from(state.tilemap_show_scroll),
                    u8::from(state.tilemap_show_sprites),
                    u8::from(state.tilemap_show_grid),
                );
                tilemap_render = src.gfx_view(&q).ok().flatten().and_then(crate::pictures::unpack_rgba);
                used_rendered_tilemap = tilemap_render.is_some();
            }
            if tilemap_render.is_none() {
                tilemap_render = synthesize_tilemap_render(src, active, &state.tile_space, state.tile_bpp, palettes);
            }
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
        let render_url = if used_rendered_tilemap {
            format!("image://debug/{serial}/gfx_tilemap_{}", state.tilemap_layer)
        } else if tilemap_render.is_some() {
            format!("image://debug/{serial}/tilemap_render")
        } else {
            String::new()
        };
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
            "hasRendered": has_rendered_tilemaps,
            "renderedMode": state.tilemap_rendered_mode,
            "showScroll": state.tilemap_show_scroll,
            "showSprites": state.tilemap_show_sprites,
            "showGrid": state.tilemap_show_grid,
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
    (tilemap_render, layer_summaries, tilemap_probe)
}

fn collect_hw_events(
    src: &dyn DebugSource,
    state: &mut WorkbenchState,
    can_hw_events: bool,
    serial: u64,
) -> (Option<(Vec<u8>, i32, i32)>, Value) {
    let mut hw_events_canvas = None;
    let hw_events_doc = if state.active_tab == "events" {
        let st = src.hw_events_status().ok().flatten();
        let supported = st.as_ref().and_then(|v| v.get("supported").and_then(Value::as_bool)).unwrap_or(can_hw_events);
        let armed = st.as_ref().and_then(|v| v.get("armed").and_then(Value::as_bool)).unwrap_or(false);
        let snap = if supported {
            src.hw_events_snapshot(state.hw_events_which, Some(state.hw_events_mask), Some(512)).ok().flatten()
        } else {
            None
        };
        let raster = snap
            .as_ref()
            .and_then(|s| s.get("raster"))
            .or_else(|| st.as_ref().and_then(|s| s.get("raster")))
            .cloned()
            .unwrap_or_else(|| json!({}));
        let total_sl = raster.get("total_scanlines").and_then(Value::as_u64).unwrap_or(262).max(1) as i32;
        let dots_per_sl = raster.get("dots_per_scanline").and_then(Value::as_u64).unwrap_or(341).max(1) as i32;
        let cur_sl = raster.get("scanline").and_then(Value::as_i64).unwrap_or(0);
        let cur_dot = raster.get("dot").and_then(Value::as_i64).unwrap_or(0);
        state.hw_events_cursor.0 = state.hw_events_cursor.0.clamp(0, dots_per_sl - 1);
        state.hw_events_cursor.1 = state.hw_events_cursor.1.clamp(0, total_sl - 1);
        let events_fmt = snap
            .as_ref()
            .and_then(|s| s.get("events").and_then(Value::as_array).cloned())
            .map(format_hw_event_entries)
            .unwrap_or_default();
        if !events_fmt.is_empty() {
            state.hw_events_selected_idx = state.hw_events_selected_idx.min(events_fmt.len() - 1);
        } else {
            state.hw_events_selected_idx = 0;
        }
        if supported {
            hw_events_canvas = src
                .hw_events_canvas(state.hw_events_which, Some(state.hw_events_mask), state.hw_events_backdrop)
                .ok()
                .flatten()
                .and_then(crate::pictures::unpack_rgba);
        }
        let img_url = if hw_events_canvas.is_some() { format!("image://debug/{serial}/hw_events") } else { String::new() };
        let cats: Vec<Value> = HW_EVENT_CATEGORIES
            .iter()
            .map(|(bit, label, color)| {
                json!({
                    "bit": bit,
                    "label": label,
                    "color": color,
                    "active": (state.hw_events_mask & *bit) != 0,
                })
            })
            .collect();
        let raster_text = format!(
            "Beam L{cur_sl:03}:{cur_dot:03} ({dots_per_sl}×{total_sl}) · Crosshair L{:03}:{:03} · {} events",
            state.hw_events_cursor.1,
            state.hw_events_cursor.0,
            events_fmt.len()
        );
        json!({
            "supported": supported,
            "armed": armed,
            "which": state.hw_events_which,
            "backdrop": state.hw_events_backdrop,
            "categoriesMask": state.hw_events_mask,
            "categories": cats,
            "totalScanlines": total_sl,
            "dotsPerScanline": dots_per_sl,
            "cursorDot": state.hw_events_cursor.0,
            "cursorScanline": state.hw_events_cursor.1,
            "crosshairX": (state.hw_events_cursor.0 as f64 / dots_per_sl as f64).clamp(0.0, 1.0),
            "crosshairY": (state.hw_events_cursor.1 as f64 / total_sl as f64).clamp(0.0, 1.0),
            "rasterText": raster_text,
            "imageUrl": img_url,
            "cursor": state.hw_events_selected_idx,
            "events": events_fmt,
        })
    } else {
        json!({
            "supported": can_hw_events,
            "armed": false,
            "which": state.hw_events_which,
            "backdrop": state.hw_events_backdrop,
            "categoriesMask": state.hw_events_mask,
            "categories": [],
            "totalScanlines": 262,
            "dotsPerScanline": 341,
            "cursorDot": state.hw_events_cursor.0,
            "cursorScanline": state.hw_events_cursor.1,
            "crosshairX": 0.0,
            "crosshairY": 0.0,
            "rasterText": "",
            "imageUrl": "",
            "cursor": 0,
            "events": [],
        })
    };
    (hw_events_canvas, hw_events_doc)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_ppu_gfx(
    src: &dyn DebugSource,
    state: &mut WorkbenchState,
    debug_caps: Option<&Value>,
    sprites: Vec<Value>,
    palettes: &[Value],
    tilemap_layers_raw: Option<&Vec<Value>>,
    tilemap_stride: i64,
    need_ppu: bool,
    has_tile_sheet: bool,
    has_synth_tile_atlas: bool,
    has_palette_swatch: bool,
    has_rendered_tilemaps: bool,
    can_hw_events: bool,
    serial: u64,
) -> PpuGfxCollected {
    // Sprite atlas synthesis (Sprites tab).
    let sprite_atlas = if state.active_tab == "sprites" {
        synthesize_sprite_atlas(src, &sprites, &state.tile_space, state.tile_bpp, palettes)
    } else {
        None
    };
    let sprite_atlas_url = if sprite_atlas.is_some() { format!("image://debug/{serial}/sprite_atlas") } else { String::new() };
    let sprites_fmt = format_sprite_entries(sprites, serial, sprite_atlas.is_some());
    let palettes_fmt = format_palette_entries(palettes.to_vec());

    // Tilemap layers and full RGBA rendered tilemap synthesis.
    let (tilemap_render, layer_summaries, tilemap_probe) =
        collect_tilemaps(src, state, tilemap_layers_raw, palettes, tilemap_stride, need_ppu, has_rendered_tilemaps, serial);

    // Synthesize zoomed 8x Inspector preview for probed Tile / Tilemap / Sprite.
    let mut probe_preview = None;
    if let Some(ref mut probe) = state.probe {
        if let Some(tile_addr) = probe.preview_tile {
            let p_space = if !probe.alt_space.is_empty() { &probe.alt_space } else { &state.tile_space };
            if let Some(buf) = synthesize_probe_preview(src, p_space, tile_addr, state.tile_bpp, palettes, probe.preview_palette) {
                probe_preview = Some(buf);
                probe.preview_url = format!("image://debug/{serial}/probe_preview");
            }
        } else if let Some(sp_idx) = probe.preview_sprite {
            if sprite_atlas.is_some() {
                probe.preview_url = format!("image://debug/{serial}/sprite/{sp_idx}");
            }
        }
    }

    let tile_image_url = if has_tile_sheet {
        format!("image://debug/{serial}/tile_sheet")
    } else if has_synth_tile_atlas {
        format!("image://debug/{serial}/tile_atlas")
    } else {
        String::new()
    };
    let tilemap_image_url = tilemap_probe
        .get("renderUrl")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| if tilemap_render.is_some() { format!("image://debug/{serial}/tilemap_render") } else { String::new() });
    let palette_image_url = if has_palette_swatch { format!("image://debug/{serial}/palette_swatch") } else { String::new() };
    let frame_image_url = format!("image://debug/{serial}/frame");
    let live_frame_url = format!("image://debug/{serial}/live_frame");

    // Hardware graphics / pipeline views (only decoded when GFX tab is active).
    let gfx_views: Vec<Value> = debug_caps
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

    let (hw_events_canvas, hw_events_doc) = collect_hw_events(src, state, can_hw_events, serial);
    let hw_events_image_url = hw_events_doc.get("imageUrl").and_then(Value::as_str).unwrap_or("").to_owned();

    PpuGfxCollected {
        sprite_atlas,
        sprite_atlas_url,
        sprites_fmt,
        palettes_fmt,
        tilemap_render,
        layer_summaries,
        tilemap_probe,
        probe_preview,
        tile_image_url,
        tilemap_image_url,
        palette_image_url,
        frame_image_url,
        live_frame_url,
        gfx_views,
        gfx_label,
        gfx_kind,
        gfx_view_space,
        gfx_title,
        gfx_summary,
        gfx_entries,
        gfx_image_url,
        gfx_image,
        hw_events_canvas,
        hw_events_doc,
        hw_events_image_url,
    }
}
