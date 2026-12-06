//! RGBA image synthesizers for tile atlases, tilemaps, sprite atlases, probe previews, and audio scopes.

use super::formatters::parse_palette_rgba;
use super::DebugSource;
use crate::debug_pictures::{SPRITE_ATLAS_COLS, SPRITE_CELL_SIZE};
use serde_json::Value;
use std::collections::HashMap;

pub(super) fn has_valid_packed_image(bytes: &Option<Vec<u8>>) -> bool {
    let Some(buf) = bytes.as_ref() else { return false };
    let Some((w, h)) = buf.get(..8).map(|b| (i32::from_le_bytes([b[0], b[1], b[2], b[3]]), i32::from_le_bytes([b[4], b[5], b[6], b[7]]))) else {
        return false;
    };
    crate::pictures::checked_rgba_len(w, h).and_then(|n| 8usize.checked_add(n)).is_some_and(|need| buf.len() >= need)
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
