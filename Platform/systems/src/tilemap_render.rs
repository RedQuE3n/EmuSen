//! Rendered pixel-accurate RGBA8888 tilemap compositor with scroll viewport, OAM sprite boxes, and tile grid overlays.

use crate::debug::{Memory, TilemapLayer, Unit, find, register, unit};
use crate::{gb, nes, sms, snes};

/// Parsed `"tilemap:<index>[?scroll=1&sprites=1&grid=1]"` view query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TilemapQuery {
    pub index: usize,
    pub scroll: bool,
    pub sprites: bool,
    pub grid: bool,
}

/// Parses a `gfx_view` id of the form `"tilemap:<index>"` with optional `?scroll=1&sprites=1&grid=1` flags.
pub fn parse_query(view: &str) -> Option<TilemapQuery> {
    let rest = view.strip_prefix("tilemap:")?;
    let (idx_part, query_part) = rest.split_once('?').unwrap_or((rest, ""));
    let index = idx_part.parse::<usize>().ok()?;
    let mut scroll = false;
    let mut sprites = false;
    let mut grid = false;
    for pair in query_part.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, "1"));
        let on = !matches!(v, "0" | "false" | "off" | "no");
        match k {
            "scroll" => scroll = on,
            "sprites" => sprites = on,
            "grid" => grid = on,
            _ => {}
        }
    }
    Some(TilemapQuery { index, scroll, sprites, grid })
}

/// Returns true if `system` supports rendered composite tilemaps.
pub fn supports_system(system: &str) -> bool {
    matches!(system, "nes" | "snes" | "gb" | "gbc" | "sms" | "sg1000" | "md" | "mcd" | "32x")
}

/// Renders one composite tilemap layer as `(rgba, width, height)` for `"tilemap:<index>[?scroll=...&sprites=...&grid=...]"`.
pub fn render_tilemap(system: &str, memory: &mut dyn Memory, units: &[Unit], query: TilemapQuery) -> Option<(Vec<u8>, i32, i32)> {
    match system {
        "nes" => render_nes(memory, units, query),
        "snes" => render_snes(memory, units, query),
        "gb" | "gbc" => render_gb(memory, units, query),
        "sms" | "sg1000" => render_sms(memory, units, system, query),
        "md" | "mcd" | "32x" => render_genesis(memory, units, query),
        _ => None,
    }
}

fn render_nes(memory: &mut dyn Memory, units: &[Unit], q: TilemapQuery) -> Option<(Vec<u8>, i32, i32)> {
    let layers = nes::views::tilemap_layers(memory, units);
    let layer = layers.get(q.index)?;
    let chr = find(memory, nes::views::CHR).filter(|s| s.size > 0)?.name.clone();
    let pals = nes::views::palettes(memory);
    let mut rgba = composite_layer(layer, (256, 240), |tile_idx| {
        let addr = layer.tile_base.wrapping_add(tile_idx.wrapping_mul(16)) as i32;
        nes::views::decode_tile_pixels(memory, &chr, addr, 2).unwrap_or_else(|_| vec![0; 64])
    }, |pal_idx, color_idx| lookup_color(&pals, pal_idx as usize, color_idx as usize));

    let (w, h) = ((layer.cols * 8) as usize, (layer.rows * 8) as usize);
    apply_overlays(&mut rgba, w, h, layer, (256, 240), q, || {
        nes::views::sprites(memory, units)
            .into_iter()
            .map(|s| (s.1, s.2, s.3, s.4))
            .collect()
    });
    Some((rgba, w as i32, h as i32))
}

fn render_snes(memory: &mut dyn Memory, units: &[Unit], q: TilemapQuery) -> Option<(Vec<u8>, i32, i32)> {
    let layers = snes::views::tilemap_layers(memory, units);
    let layer = layers.get(q.index)?;
    let vram = find(memory, snes::views::VRAM).filter(|s| s.size > 0)?.name.clone();
    let pals = snes::views::palettes(memory);
    let bytes_per_tile = (layer.bpp * 8).max(16);
    let bpp = layer.bpp as i32;
    let mut rgba = composite_layer(layer, (256, 224), |tile_idx| {
        let addr = (layer.tile_base.wrapping_add(tile_idx.wrapping_mul(bytes_per_tile)) & 0xFFFF) as i32;
        snes::views::decode_tile_pixels(memory, &vram, addr, bpp).unwrap_or_else(|_| vec![0; 64])
    }, |pal_idx, color_idx| {
        if bpp == 2 {
            let flat = (pal_idx as usize) * 4 + (color_idx as usize);
            lookup_color(&pals, flat / 16, flat % 16)
        } else if bpp == 8 {
            lookup_color(&pals, (color_idx as usize) / 16, (color_idx as usize) % 16)
        } else {
            lookup_color(&pals, pal_idx as usize, color_idx as usize)
        }
    });

    let (w, h) = ((layer.cols * 8) as usize, (layer.rows * 8) as usize);
    apply_overlays(&mut rgba, w, h, layer, (256, 224), q, Vec::new);
    Some((rgba, w as i32, h as i32))
}

fn render_gb(memory: &mut dyn Memory, units: &[Unit], q: TilemapQuery) -> Option<(Vec<u8>, i32, i32)> {
    let layers = gb::views::tilemap_layers(memory, units);
    let layer = layers.get(q.index)?;
    let vram = find(memory, gb::views::VRAM).filter(|s| s.size > 0)?.name.clone();
    let pals = gb::views::palettes(memory, units);
    let signed_mode = layer.tile_base != 0;
    let mut rgba = composite_layer(layer, (160, 144), |tile_idx| {
        let addr = if signed_mode {
            let signed = (tile_idx as u8) as i8 as i32;
            0x1000 + signed * 16
        } else {
            (tile_idx * 16) as i32
        };
        gb::views::decode_tile_pixels(memory, &vram, addr, 2).unwrap_or_else(|_| vec![0; 64])
    }, |pal_idx, color_idx| lookup_color(&pals, pal_idx as usize, color_idx as usize));

    let (w, h) = ((layer.cols * 8) as usize, (layer.rows * 8) as usize);
    apply_overlays(&mut rgba, w, h, layer, (160, 144), q, || {
        gb::views::sprites(memory, units)
            .into_iter()
            .map(|s| (s.1, s.2, s.3, s.4))
            .collect()
    });
    Some((rgba, w as i32, h as i32))
}

fn render_sms(memory: &mut dyn Memory, units: &[Unit], system: &str, q: TilemapQuery) -> Option<(Vec<u8>, i32, i32)> {
    let layers = sms::views::tilemap_layers(memory, units, system);
    let layer = layers.get(q.index)?;
    let vram = find(memory, sms::views::VRAM).filter(|s| s.size > 0)?.name.clone();
    let pals = sms::views::palettes(memory, units);
    let bpp = layer.bpp as i32;
    let bytes_per_tile = if bpp == 1 { 8 } else { 32 };
    let mut rgba = composite_layer(layer, (256, 192), |tile_idx| {
        let addr = (layer.tile_base.wrapping_add(tile_idx.wrapping_mul(bytes_per_tile)) & 0x3FFF) as i32;
        sms::views::decode_tile_pixels(memory, &vram, addr, bpp, system).unwrap_or_else(|_| vec![0; 64])
    }, |pal_idx, color_idx| lookup_color(&pals, pal_idx as usize, color_idx as usize));

    let (w, h) = ((layer.cols * 8) as usize, (layer.rows * 8) as usize);
    apply_overlays(&mut rgba, w, h, layer, (256, 192), q, || {
        sms::views::sprites(memory, units, system)
            .into_iter()
            .map(|s| (s.1, s.2, s.3, s.4))
            .collect()
    });
    Some((rgba, w as i32, h as i32))
}

/// Genesis VDP rendered tilemap hook (Plane A = 0, Plane B = 1) ready for Phase 3 Nephrite VRAM/CRAM/VDP units.
fn render_genesis(memory: &mut dyn Memory, units: &[Unit], q: TilemapQuery) -> Option<(Vec<u8>, i32, i32)> {
    if q.index > 1 {
        return None;
    }
    let vram = find(memory, "VRAM").filter(|s| s.size >= 0x10000)?.name.clone();
    let cram = find(memory, "CRAM").filter(|s| s.size >= 128)?.name.clone();
    let vdp = unit(units, "VDP");
    let reg = |name: &str| vdp.and_then(|u| register(&u.registers, name)).unwrap_or(0) as u32;
    let size_reg = reg("Reg10");
    let dims = |bits: u32| match bits & 3 {
        1 => 64u32,
        3 => 128u32,
        _ => 32u32,
    };
    let cols = dims(size_reg);
    let rows = dims(size_reg >> 4);
    let base_addr = if q.index == 0 { (reg("Reg02") & 0x38) << 10 } else { (reg("Reg04") & 0x07) << 13 };

    let cram_bytes = memory.run(&cram, 128);
    let mut pals: Vec<(i32, Vec<(u8, u8, u8)>)> = Vec::with_capacity(4);
    for p in 0..4usize {
        let mut colors = Vec::with_capacity(16);
        for c in 0..16usize {
            let off = (p * 16 + c) * 2;
            let w = u16::from_be_bytes([cram_bytes[off], cram_bytes[off + 1]]);
            let r = (((w >> 1) & 7) * 255 / 7) as u8;
            let g = (((w >> 5) & 7) * 255 / 7) as u8;
            let b = (((w >> 9) & 7) * 255 / 7) as u8;
            colors.push((r, g, b));
        }
        pals.push((p as i32, colors));
    }

    let vram_bytes = memory.run(&vram, 0x10000);
    let w = (cols * 8) as usize;
    let h = (rows * 8) as usize;
    let mut rgba = vec![0u8; w * h * 4];
    for row in 0..rows {
        for col in 0..cols {
            let off = (base_addr as usize + ((row * cols + col) as usize) * 2) & 0xFFFE;
            let entry = u16::from_be_bytes([vram_bytes[off], vram_bytes[off + 1]]);
            let tile = usize::from(entry & 0x7FF);
            let flip_x = entry & 0x0800 != 0;
            let flip_y = entry & 0x1000 != 0;
            let pal = usize::from((entry >> 13) & 3);
            let tile_base = (tile * 32) & 0xFFE0;
            for py in 0..8usize {
                let sy = if flip_y { 7 - py } else { py };
                for px in 0..8usize {
                    let sx = if flip_x { 7 - px } else { px };
                    let byte = vram_bytes[(tile_base + sy * 4 + sx / 2) & 0xFFFF];
                    let color_idx = usize::from(if sx & 1 == 0 { byte >> 4 } else { byte & 0x0F });
                    let (r, g, b) = lookup_color(&pals, pal, color_idx);
                    let dst = (((row as usize) * 8 + py) * w + (col as usize) * 8 + px) * 4;
                    rgba[dst..dst + 4].copy_from_slice(&[r, g, b, 255]);
                }
            }
        }
    }
    let dummy_layer = TilemapLayer {
        index: q.index as u32,
        name: if q.index == 0 { "Plane A".into() } else { "Plane B".into() },
        space: vram,
        base_addr,
        cols,
        rows,
        bpp: 4,
        stride: 2,
        scroll_x: 0,
        scroll_y: 0,
        enabled: true,
        tile_base: 0,
        entries: Vec::new(),
    };
    apply_overlays(&mut rgba, w, h, &dummy_layer, (320, 224), q, Vec::new);
    Some((rgba, w as i32, h as i32))
}

fn composite_layer(
    layer: &TilemapLayer,
    _screen: (usize, usize),
    mut decode_tile: impl FnMut(u32) -> Vec<u8>,
    lookup: impl Fn(u32, u8) -> (u8, u8, u8),
) -> Vec<u8> {
    let w = (layer.cols * 8) as usize;
    let h = (layer.rows * 8) as usize;
    let mut rgba = vec![0u8; w * h * 4];
    for entry in &layer.entries {
        let pixels = decode_tile(entry.tile);
        if pixels.len() < 64 {
            continue;
        }
        let x0 = (entry.col * 8) as usize;
        let y0 = (entry.row * 8) as usize;
        for py in 0..8usize {
            let sy = if entry.flip_y { 7 - py } else { py };
            for px in 0..8usize {
                let sx = if entry.flip_x { 7 - px } else { px };
                let color_idx = pixels[sy * 8 + sx];
                let (r, g, b) = lookup(entry.palette, color_idx);
                let dst = ((y0 + py) * w + (x0 + px)) * 4;
                if dst + 4 <= rgba.len() {
                    rgba[dst..dst + 4].copy_from_slice(&[r, g, b, 255]);
                }
            }
        }
    }
    rgba
}

fn lookup_color(pals: &[(i32, Vec<(u8, u8, u8)>)], pal_idx: usize, color_idx: usize) -> (u8, u8, u8) {
    if let Some((_, colors)) = pals.get(pal_idx) {
        if let Some(&rgb) = colors.get(color_idx) {
            return rgb;
        }
    }
    let shade = ((color_idx & 0x0F) * 17) as u8;
    (shade, shade, shade)
}

fn blend_pixel(rgba: &mut [u8], w: usize, h: usize, x: usize, y: usize, color: [u8; 4]) {
    if x >= w || y >= h {
        return;
    }
    let o = (y * w + x) * 4;
    let a = u16::from(color[3]);
    let inv = 255 - a;
    rgba[o] = ((u16::from(rgba[o]) * inv + u16::from(color[0]) * a) / 255) as u8;
    rgba[o + 1] = ((u16::from(rgba[o + 1]) * inv + u16::from(color[1]) * a) / 255) as u8;
    rgba[o + 2] = ((u16::from(rgba[o + 2]) * inv + u16::from(color[2]) * a) / 255) as u8;
    rgba[o + 3] = 255;
}

fn draw_wrapping_rect(rgba: &mut [u8], w: usize, h: usize, x0: i32, y0: i32, rw: usize, rh: usize, color: [u8; 4]) {
    if w == 0 || h == 0 || rw == 0 || rh == 0 {
        return;
    }
    let rx = x0.rem_euclid(w as i32) as usize;
    let ry = y0.rem_euclid(h as i32) as usize;
    let top = ry;
    let bottom = (ry + rh - 1) % h;
    let left = rx;
    let right = (rx + rw - 1) % w;
    for dx in 0..rw {
        let x = (rx + dx) % w;
        blend_pixel(rgba, w, h, x, top, color);
        blend_pixel(rgba, w, h, x, bottom, color);
    }
    for dy in 0..rh {
        let y = (ry + dy) % h;
        blend_pixel(rgba, w, h, left, y, color);
        blend_pixel(rgba, w, h, right, y, color);
    }
}

fn apply_overlays(
    rgba: &mut [u8],
    w: usize,
    h: usize,
    layer: &TilemapLayer,
    screen: (usize, usize),
    q: TilemapQuery,
    sprites_fn: impl FnOnce() -> Vec<(i32, i32, i32, i32)>,
) {
    if q.grid {
        let grid_color = [255, 255, 255, 64];
        for y in 0..h {
            for x in 0..w {
                if x % 8 == 0 || y % 8 == 0 {
                    blend_pixel(rgba, w, h, x, y, grid_color);
                }
            }
        }
    }
    if q.scroll {
        let vw = screen.0.min(w);
        let vh = screen.1.min(h);
        draw_wrapping_rect(rgba, w, h, layer.scroll_x, layer.scroll_y, vw, vh, [80, 220, 255, 220]);
    }
    if q.sprites {
        let box_color = [255, 110, 80, 220];
        for (sx, sy, sw, sh) in sprites_fn() {
            if sw > 0 && sh > 0 {
                let wx = layer.scroll_x.wrapping_add(sx);
                let wy = layer.scroll_y.wrapping_add(sy);
                draw_wrapping_rect(rgba, w, h, wx, wy, sw as usize, sh as usize, box_color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debug::TestMem;

    #[test]
    fn parse_query_handles_plain_and_overlay_flags() {
        assert_eq!(parse_query("tilemap:0"), Some(TilemapQuery { index: 0, scroll: false, sprites: false, grid: false }));
        assert_eq!(parse_query("tilemap:2?scroll=1&sprites=1&grid=0"), Some(TilemapQuery { index: 2, scroll: true, sprites: true, grid: false }));
        assert_eq!(parse_query("ps1_vram"), None);
    }

    #[test]
    fn renders_nes_snes_gb_sms_and_genesis_tilemaps_with_overlays() {
        let mut ciram = vec![0u8; 0x800];
        ciram[0] = 1;
        let mut chr = vec![0u8; 0x2000];
        chr[16..24].fill(0xFF);
        let mut pal = vec![0u8; 32];
        pal[1] = 0x16;
        let mut nes_mem = TestMem::from_slices(&[("CIRAM", ciram), ("CHR", chr), ("PALETTE", pal), ("OAM", vec![0xFF; 256])]);
        let nes_units = [Unit { name: "PPU".into(), kind: "video".into(), registers: vec![("PPUCTRL".into(), 0), ("PPUMASK".into(), 0x08), ("PPUSCROLLX".into(), 16), ("PPUSCROLLY".into(), 8)] }];
        let (rgba, w, h) = render_tilemap("nes", &mut nes_mem, &nes_units, parse_query("tilemap:0?scroll=1&grid=1").unwrap()).unwrap();
        assert_eq!((w, h), (256, 240));
        assert_eq!(rgba.len(), 256 * 240 * 4);
        assert_ne!(&rgba[4..8], &[0, 0, 0, 255]);

        let mut snes_vram = vec![0u8; 0x10000];
        snes_vram[0] = 0x01;
        snes_vram[32] = 0xFF;
        let mut cgram = vec![0u8; 512];
        cgram[2] = 0x1F;
        let mut snes_mem = TestMem::from_slices(&[("VRAM", snes_vram), ("CGRAM", cgram)]);
        let (srgba, sw, sh) = render_tilemap("snes", &mut snes_mem, &[], parse_query("tilemap:0?scroll=1").unwrap()).unwrap();
        assert_eq!((sw, sh), (256, 256));
        assert_eq!(srgba.len(), 256 * 256 * 4);

        let mut gb_vram = vec![0u8; 0x2000];
        gb_vram[0x1800] = 1;
        gb_vram[16] = 0xFF;
        let mut gb_mem = TestMem::from_slices(&[("VRAM", gb_vram), ("OAM", vec![0; 160])]);
        let gb_units = [Unit { name: "PPU".into(), kind: "video".into(), registers: vec![("LCDC".into(), 0x91), ("BGP".into(), 0xE4)] }];
        let (grgba, gw, gh) = render_tilemap("gb", &mut gb_mem, &gb_units, parse_query("tilemap:0?sprites=1").unwrap()).unwrap();
        assert_eq!((gw, gh), (256, 256));
        assert_eq!(grgba.len(), 256 * 256 * 4);

        let sms_vram = vec![0u8; 0x4000];
        let mut sms_mem = TestMem::from_slices(&[("VRAM", sms_vram), ("CRAM", vec![0x3F; 32])]);
        let (mrgba, mw, mh) = render_tilemap("sms", &mut sms_mem, &[], parse_query("tilemap:0").unwrap()).unwrap();
        assert_eq!((mw, mh), (256, 224));
        assert_eq!(mrgba.len(), 256 * 224 * 4);

        let md_vram = vec![0u8; 0x10000];
        let mut md_cram = vec![0u8; 128];
        md_cram[1] = 0x0E;
        let mut md_mem = TestMem::from_slices(&[("VRAM", md_vram), ("CRAM", md_cram)]);
        let (drgba, dw, dh) = render_tilemap("md", &mut md_mem, &[], parse_query("tilemap:0?scroll=1").unwrap()).unwrap();
        assert_eq!((dw, dh), (256, 256));
        assert_eq!(drgba.len(), 256 * 256 * 4);
    }
}
