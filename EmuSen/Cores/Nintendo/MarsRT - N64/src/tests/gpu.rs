//! The device's picture at a multiple against the processor's at the same multiple, byte for byte: C#'s `MarsGpuRasteriserTests` on
//! MarsRT, over the direct path as those tests take it and through the interface as a game reaches it. Every test stands down
//! with no Vulkan device, which is a CI runner's case. See Mars_Gpu.md §5, §13, §14 and §15, and Mars_Native.md §6.4.

use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::machine::Machine;
use crate::memory::bus::RDRAM_SIZE;
use crate::memory::bus_access::map::DP_COMMAND_BASE;
use crate::rdp::gpu::{GpuDevice, GpuRasteriser};
use crate::rdp::{Rdp, RdpMemory};
use crate::vi::scan::Scanout;

const FRAMEBUFFER: u32 = 0x0020_0000;
const SECOND: u32 = 0x0030_0000;
const DEPTH_BUFFER: u32 = 0x0028_0000;
const TEXTURE_SOURCE: u32 = 0x0004_0000;
const WIDTH: u32 = 320;
const ROWS: u32 = 240;
const FILL_CYCLE: u64 = (0x2F << 56) | (3 << 52);
const VI_BASE: u32 = 0x0440_0000;
const CURRENT_LINE: u32 = 4;
const SERRATED: u32 = 1 << 6;
const GAMMA_ON: u32 = 1 << 3;
const DIVOT_ON: u32 = 1 << 4;
const DITHER_FILTER: u32 = 1 << 16;

/// The Vulkan devices a GPU test runs on (first ranked device, or all when `EMUSEN_MARS_GPU_TEST_DEVICES=all`).
fn devices() -> Vec<String> {
    let names = GpuDevice::device_names();
    assert!(!names.is_empty(), "Vulkan hardware device required");
    if std::env::var("EMUSEN_MARS_GPU_TEST_DEVICES").is_ok_and(|v| v == "all") { names } else { names[..1].to_vec() }
}

fn rasteriser(name: &str, scale: usize) -> GpuRasteriser {
    let device = GpuDevice::try_create(Some(name)).unwrap_or_else(|report| panic!("{report}"));
    GpuRasteriser::try_create(device, RDRAM_SIZE * scale * scale).unwrap_or_else(|(_, report)| panic!("{report}"))
}

fn next(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    *state >> 8
}

fn pick(state: &mut u32, from: &[i32]) -> i32 {
    from[(next(state) % from.len() as u32) as usize]
}

fn color_image(address: u32, size: u64, width: u32) -> u64 {
    (0x3F << 56) | (size << 51) | (((width - 1) as u64) << 32) | address as u64
}

fn fill_color(color: u32) -> u64 {
    (0x37 << 56) | color as u64
}

/// Quarter pixels, so that edges fall inside pixels.
fn scissor(left: u32, top: u32, right: u32, bottom: u32) -> u64 {
    (0x2D << 56) | ((left as u64) << 44) | ((top as u64) << 32) | ((right as u64) << 12) | bottom as u64
}

fn fill_rectangle(left: u32, top: u32, right: u32, bottom: u32) -> u64 {
    (0x36 << 56) | ((right as u64) << 44) | ((bottom as u64) << 32) | ((left as u64) << 12) | top as u64
}

fn edge(x: f64, slope: f64) -> u64 {
    (((x * 65536.0).round_ties_even() as i32 as u32 as u64) << 32) | ((slope.clamp(-8192.0, 8191.0) * 65536.0).round_ties_even() as i32 as u32 as u64)
}

/// `Triangle`: a shaded, depth-tested triangle from three corners; its shade and depth words are a seed's.
fn triangle(corners: [(f64, f64); 3], s: &mut u32) -> Vec<u64> {
    const ID: u32 = 0x0D;
    let mut sorted = corners;
    sorted.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    let (top, middle, bottom) = (sorted[0], sorted[1], sorted[2]);
    let major = if bottom.1 > top.1 { (bottom.0 - top.0) / (bottom.1 - top.1) } else { 0.0 };
    let upper = if middle.1 > top.1 { (middle.0 - top.0) / (middle.1 - top.1) } else { 0.0 };
    let lower = if bottom.1 > middle.1 { (bottom.0 - middle.0) / (bottom.1 - middle.1) } else { 0.0 };
    let (yh, ym, yl) = ((top.1 * 4.0).floor() as i32, (middle.1 * 4.0).floor() as i32, (bottom.1 * 4.0).floor() as i32);
    let row_top = top.1.floor();
    let (xh, xm, xl) = (top.0 + major * (row_top - top.1), top.0 + upper * (row_top - top.1), middle.0 + lower * (ym as f64 / 4.0 - middle.1));
    let major_on_left = middle.0 > top.0 + major * (middle.1 - top.1);

    let mut words = vec![0u64; crate::rdp::command_length(ID) as usize];
    words[0] = ((ID as u64) << 56) | if major_on_left { 1 << 55 } else { 0 } | (((yl & 0x3FFF) as u64) << 32) | (((ym & 0x3FFF) as u64) << 16) | (yh & 0x3FFF) as u64;
    words[1] = edge(xl, lower);
    words[2] = edge(xh, major);
    words[3] = edge(xm, upper);
    for word in &mut words[4..12] {
        *word = (((next(s) & 0x007F_FFFF) as u64) << 32) | (next(s) & 0x0003_FFFF) as u64;
    }
    words[12] = (((0x1000 + (next(s) & 0xFFFF)) as u64) << 48) | (((next(s) & 0xFFFF) as u64) << 32) | (((next(s) & 0x3FF) as u64) << 16) | (next(s) & 0xFFFF) as u64;
    words[13] = (((next(s) & 0x3FF) as u64) << 48) | (((next(s) & 0xFFFF) as u64) << 32) | (next(s) & 0x03FF_FFFF) as u64;
    words
}

#[allow(clippy::too_many_arguments)]
fn combine_words(a: i32, b: i32, c: i32, d: i32, aa: i32, ab: i32, ac: i32, ad: i32, second: [i32; 8]) -> u64 {
    let [a2, b2, c2, d2, aa2, ab2, ac2, ad2] = second;
    let high = ((a << 20) | (c << 15) | (aa << 12) | (ac << 9) | (a2 << 5) | c2) as u32 as u64;
    let low = ((b << 28) | (b2 << 24) | (aa2 << 21) | (ac2 << 18) | (d << 15) | (ab << 12) | (ad << 9) | (d2 << 6) | (ab2 << 3) | ad2) as u32 as u64;
    (0x3C << 56) | (high << 32) | low
}

/// `Combine`: both cycles alike, from the inputs the device has: no previous pixel's result, no texel, no level of detail (Mars_Gpu.md §6).
fn combine(s: &mut u32) -> u64 {
    let (a, b) = (pick(s, &[3, 4, 5, 6, 7, 15]), pick(s, &[3, 4, 5, 6, 7, 15]));
    let (c, d) = (pick(s, &[3, 4, 5, 6, 10, 11, 12, 14, 15, 31]), pick(s, &[3, 4, 5, 6, 7]));
    let (aa, ab, ac, ad) = (pick(s, &[3, 4, 5, 6, 7]), pick(s, &[3, 4, 5, 6, 7]), pick(s, &[3, 4, 5, 6, 7]), pick(s, &[3, 4, 5, 6, 7]));
    combine_words(a, b, c, d, aa, ab, ac, ad, [a, b, c, d, aa, ab, ac, ad])
}

fn keyed_combine(c: i32) -> u64 {
    let (a, b, d, alpha) = (4, 15, 7, 6);
    combine_words(a, b, c, d, alpha, alpha, alpha, alpha, [a, b, c, d, alpha, alpha, alpha, alpha])
}

/// `TwoCycleCombine`: the first cycle never reads the combiner's previous result, the pixel before; the second may and should.
fn two_cycle_combine(s: &mut u32) -> u64 {
    let (a1, b1) = (pick(s, &[1, 2, 3, 4, 5, 6, 7]), pick(s, &[1, 2, 3, 4, 5, 7]));
    let (c1, d1) = (pick(s, &[1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 31]), pick(s, &[1, 2, 3, 4, 5, 6, 7]));
    let (aa1, ab1) = (pick(s, &[1, 2, 3, 4, 5, 6, 7]), pick(s, &[1, 2, 3, 4, 5, 7]));
    let (ac1, ad1) = (pick(s, &[0, 1, 2, 3, 4, 5, 6, 7]), pick(s, &[1, 2, 3, 4, 5, 6, 7]));
    let (a2, b2) = (pick(s, &[0, 1, 2, 3, 4, 5, 6, 7]), pick(s, &[0, 1, 2, 3, 4, 5, 7]));
    let (c2, d2) = (pick(s, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 31]), pick(s, &[0, 1, 2, 3, 4, 5, 6, 7]));
    let (aa2, ab2) = (pick(s, &[0, 1, 2, 3, 4, 5, 6, 7]), pick(s, &[0, 1, 2, 3, 4, 5, 7]));
    let (ac2, ad2) = (pick(s, &[0, 1, 2, 3, 4, 5, 6, 7]), pick(s, &[0, 1, 2, 3, 4, 5, 6, 7]));
    combine_words(a1, b1, c1, d1, aa1, ab1, ac1, ad1, [a2, b2, c2, d2, aa2, ab2, ac2, ad2])
}

/// `TexturedCombine`: selectors that read the texels and the level of detail.
fn textured_combine(s: &mut u32) -> u64 {
    let (a, b) = (pick(s, &[1, 2, 3, 4, 5, 6, 7]), pick(s, &[1, 2, 3, 4, 5, 7]));
    let (c, d) = (pick(s, &[1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 31]), pick(s, &[1, 2, 3, 4, 5, 6, 7]));
    let (aa, ab) = (pick(s, &[1, 2, 3, 4, 5, 6, 7]), pick(s, &[1, 2, 3, 4, 5, 7]));
    let (ac, ad) = (pick(s, &[0, 1, 2, 3, 4, 5, 6, 7]), pick(s, &[1, 2, 3, 4, 5, 6, 7]));
    combine_words(a, b, c, d, aa, ab, ac, ad, [a, b, c, d, aa, ab, ac, ad])
}

/// `OneCycleModes`: everything below the cycle type a seed's; the first blend's second alpha never memory alpha, a carry the device declines.
fn one_cycle_modes(s: &mut u32, two_cycle: bool) -> u64 {
    let mut modes = (0x2F << 56) | (((next(s) & 3) as u64) << 38) | (((next(s) & 3) as u64) << 36);
    if next(s).is_multiple_of(3) {
        modes |= 1 << 40;
    }
    let first_second_alpha = if two_cycle { pick(s, &[0, 2, 3]) as u64 } else { (next(s) & 3) as u64 };
    modes |= (((next(s) & 3) as u64) << 30) | (((next(s) & 3) as u64) << 26) | (((next(s) & 3) as u64) << 22) | (first_second_alpha << 18);
    if two_cycle {
        modes |= (1 << 52) | (((next(s) & 3) as u64) << 28) | (((next(s) & 3) as u64) << 24) | (((next(s) & 3) as u64) << 20) | (((next(s) & 3) as u64) << 16);
    }
    modes | (next(s) & 0x7FFF) as u64
}

fn colors(list: &mut Vec<u64>, s: &mut u32) {
    for id in [0x38u64, 0x39, 0x3A, 0x3B, 0x2C, 0x2E] {
        list.push((id << 56) | (((next(s) & 0xFF_FFFF) as u64) << 32) | ((next(s) as u64) << 8) | (next(s) & 0xFF) as u64);
    }
}

fn cleared(size: u64) -> Vec<u64> {
    vec![
        FILL_CYCLE,
        (0x3E << 56) | DEPTH_BUFFER as u64,
        color_image(DEPTH_BUFFER, 2, WIDTH),
        scissor(0, 0, WIDTH * 4, ROWS * 4),
        fill_color(0xFFFC_FFFC),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
        color_image(FRAMEBUFFER, size, WIDTH),
        fill_color(0x2109_8421),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
    ]
}

/// `Shaded`: depth and picture cleared, then seventy-two triangles over and past the image, each under modes, colours and a combiner of its own.
fn shaded(seed: u32, size: u64, keyed: bool, two_cycle: bool) -> Vec<u64> {
    let mut s = seed;
    let mut list = cleared(size);
    for _ in 0..72 {
        if keyed {
            list.push((0x2F << 56) | (((next(&mut s) & 3) as u64) << 38) | (1 << 40) | (1 << 22) | (1 << 14));
            list.push(keyed_combine(pick(&mut s, &[10, 12, 15])));
        } else {
            list.push(one_cycle_modes(&mut s, two_cycle));
            list.push(if two_cycle { two_cycle_combine(&mut s) } else { combine(&mut s) });
        }
        colors(&mut list, &mut s);
        let width_mask: u32 = if next(&mut s).is_multiple_of(2) { 0x3 } else { 0xFFF };
        list.push((0x2A << 56) | (((next(&mut s) & width_mask) as u64) << 44) | (((next(&mut s) & width_mask) as u64) << 32) | ((next(&mut s) as u64) << 8) | (next(&mut s) & 0xFF) as u64);
        list.push((0x2B << 56) | (((next(&mut s) & width_mask) as u64) << 16) | (next(&mut s) & 0xFFFF) as u64);
        let mut corner = |extent: u32| (next(&mut s) % (extent + 60)) as i32 as f64 - 30.0 + (next(&mut s) & 3) as f64 / 4.0;
        let c = [(corner(WIDTH), corner(ROWS)), (corner(WIDTH), corner(ROWS)), (corner(WIDTH), corner(ROWS))];
        list.extend(triangle(c, &mut s));
    }
    list
}

/// `Small`: a frame's worth of small triangles, which is what a game's list looks like.
fn small(seed: u32, triangles: usize) -> Vec<u64> {
    let mut s = seed;
    let mut list = shaded(seed, 2, false, false)[..9].to_vec();
    for i in 0..triangles {
        if i.is_multiple_of(16) {
            list.push(one_cycle_modes(&mut s, false));
            list.push(combine(&mut s));
        }
        let (cx, cy) = ((next(&mut s) % WIDTH) as f64, (next(&mut s) % ROWS) as f64);
        let mut near = |c: f64| c + (next(&mut s) % 40) as i32 as f64 - 20.0 + (next(&mut s) & 3) as f64 / 4.0;
        let c = [(near(cx), near(cy)), (near(cx), near(cy)), (near(cx), near(cy))];
        list.extend(triangle(c, &mut s));
    }
    list
}

fn pack(v: [i32; 4], shift: u32) -> u64 {
    ((((v[0] >> shift) & 0xFFFF) as u32 as u64) << 48) | ((((v[1] >> shift) & 0xFFFF) as u32 as u64) << 32) | ((((v[2] >> shift) & 0xFFFF) as u32 as u64) << 16) | ((v[3] >> shift) & 0xFFFF) as u32 as u64
}

/// `TexturedTriangle`: a triangle carrying shade, texture and depth, its coordinates swept through the divider's shifts by `mode` and `index`.
fn textured_triangle(corners: [(f64, f64); 3], mode: i32, tile: u64, index: usize, max_level: u64, s: &mut u32) -> Vec<u64> {
    let shaded = triangle(corners, s);
    let mut words = vec![0u64; crate::rdp::command_length(0x0F) as usize];
    words[..12].copy_from_slice(&shaded[..12]);
    words[0] = (words[0] & !(0xFF << 56)) | (0x0F << 56) | (tile << 48) | (max_level << 51);
    words[20] = shaded[12];
    words[21] = shaded[13];

    let (mut value, mut dx, mut de, mut dy) = ([0i32; 4], [0i32; 4], [0i32; 4], [0i32; 4]);
    let kind: i32 = if mode == 0 { -1 } else if mode == 1 { 0 } else { 1 + (index % 3) as i32 };
    if kind <= 1 {
        let w: i32 = if kind < 0 { 1 } else { 1 << (index % 14) };
        let start = if w <= 1 { 0 } else { (next(s) % (if kind == 0 { w } else { w * 8 }) as u32) as i32 };
        let step = ((w << 16) >> 8).max(1);
        for c in 0..2 {
            value[c] = if kind < 0 { (((next(s) % 32) << 21) as i32) | (next(s) & 0x1F_FFFF) as i32 } else { (start << 16) | (next(s) & 0xFFFF) as i32 };
            dx[c] = if kind < 0 { (next(s) & 0x3_FFFF) as i32 - 0x2_0000 } else { step - (next(s) % (2 * step) as u32) as i32 };
            de[c] = if kind < 0 { (next(s) & 0x3_FFFF) as i32 - 0x2_0000 } else { step - (next(s) % (2 * step) as u32) as i32 };
            dy[c] = if kind < 0 { (next(s) & 0x3_FFFF) as i32 - 0x2_0000 } else { step - (next(s) % (2 * step) as u32) as i32 };
        }
        value[2] = if kind < 0 { 0 } else { (w << 16) | (next(s) & 0xFFFF) as i32 };
        let w_step = ((w << 16) >> 10).max(1);
        let w_delta = if kind < 0 { 0 } else { w_step - (next(s) % (2 * w_step) as u32) as i32 };
        (dx[2], de[2], dy[2]) = (w_delta, w_delta, w_delta);
    } else {
        let low = (next(s) & 0xFFFF) as i32;
        for c in 0..2 {
            value[c] = (((next(s) % 32) << 21) as i32) | (next(s) & 0x1F_FFFF) as i32;
            dx[c] = (next(s) & 0x3_FFFF) as i32 - 0x2_0000;
            de[c] = (next(s) & 0x3_FFFF) as i32 - 0x2_0000;
            dy[c] = (next(s) & 0x3_FFFF) as i32 - 0x2_0000;
        }
        value[2] = if kind == 2 { (((next(s) & 3) << 16) as i32) | low } else { 0xFFFF_0000u32 as i32 | low };
        let delta = (next(s) & 0x1FFF) as i32 - 0x1000;
        (dx[2], de[2], dy[2]) = (delta, delta, delta);
    }
    (words[12], words[14]) = (pack(value, 16), pack(value, 0));
    (words[13], words[15]) = (pack(dx, 16), pack(dx, 0));
    (words[16], words[18]) = (pack(de, 16), pack(de, 0));
    (words[17], words[19]) = (pack(dy, 16), pack(dy, 0));
    words
}

/// Every format and size a tile can name.
fn formats() -> Vec<(u64, u64)> {
    (0..5).flat_map(|f| (0..4).map(move |z| (f, z))).collect()
}

/// `Textured`: a tile loaded from a sixteen-bit image and read under a format and size of its own, and triangles over it.
fn textured(seed: u32, mode: i32, two_cycle: bool) -> Vec<u64> {
    let mut s = seed;
    let mut list = cleared(2);
    list.push((0x3D << 56) | (2 << 51) | (63 << 32) | TEXTURE_SOURCE as u64);
    let formats = formats();
    for i in 0..formats.len() * 3 {
        let (format, size) = formats[i % formats.len()];
        let tile = (next(&mut s) % 7) as u64;
        let line = 4 + (next(&mut s) & 7) as u64;
        let memory = (next(&mut s) % 3) as u64 * 64;
        let (shift_s, shift_t) = ((next(&mut s) % 16) as u64, (next(&mut s) % 16) as u64);
        let (mask_s, mask_t) = ((next(&mut s) % 11) as u64, (next(&mut s) % 11) as u64);
        let wraps = next(&mut s) as u64;
        list.push(
            (0x35 << 56)
                | (format << 53)
                | (size << 51)
                | (line << 41)
                | (memory << 32)
                | (tile << 24)
                | (((next(&mut s) & 0xF) as u64) << 20)
                | ((wraps & 1) << 19)
                | ((wraps & 2) << 17)
                | (mask_t << 14)
                | (shift_t << 10)
                | ((wraps & 4) << 7)
                | ((wraps & 8) << 5)
                | (mask_s << 4)
                | shift_s,
        );
        list.push((0x34 << 56) | (tile << 24) | ((31 << 2) << 12) | (31 << 2));
        list.push((0x35 << 56) | (2 << 51) | (0x100 << 32) | (7 << 24));
        list.push((0x30 << 56) | (7 << 24) | (((255u64) << 2) << 12));

        let low = if mode == 1 { next(&mut s) & 0x7FEE } else { next(&mut s) & 0x7FFF } as u64;
        let cycles = if two_cycle {
            (1 << 52) | (((next(&mut s) & 3) as u64) << 28) | (((next(&mut s) & 3) as u64) << 24) | (((next(&mut s) & 3) as u64) << 20) | (((next(&mut s) & 3) as u64) << 16)
        } else {
            0
        };
        let mut modes = cycles | (0x2F << 56) | (((next(&mut s) & 3) as u64) << 38) | (((next(&mut s) & 3) as u64) << 36) | if mode == 0 { 0 } else { 1 << 51 };
        modes |= ((next(&mut s) & 1) as u64) << 43;
        for bit in [45u32, 47, 46, 44, 48, 49, 50] {
            modes |= ((next(&mut s) & 1) as u64) << bit;
        }
        for bit in [30u32, 26, 22] {
            modes |= ((next(&mut s) & 3) as u64) << bit;
        }
        modes |= (if two_cycle { pick(&mut s, &[0, 2, 3]) as u64 } else { (next(&mut s) & 3) as u64 }) << 18;
        list.push(modes | low);
        list.push(if two_cycle { two_cycle_combine(&mut s) } else { textured_combine(&mut s) });
        colors(&mut list, &mut s);

        // One primitive of each list carries no texture coordinates at all: a w of zero is a state the divider reaches and random values do not.
        if i == formats.len() && mode != 0 {
            let mut degenerate = textured_triangle([(10.0, 10.0), (300.0, 40.0), (40.0, 200.0)], 2, tile, i, 0, &mut s);
            for word in &mut degenerate[12..20] {
                *word = 0;
            }
            list.extend(degenerate);
        }
        let (cx, cy) = ((next(&mut s) % WIDTH) as f64, (next(&mut s) % ROWS) as f64);
        let mut near = |c: f64| c + (next(&mut s) % 90) as i32 as f64 - 45.0 + (next(&mut s) & 3) as f64 / 4.0;
        let c = [(near(cx), near(cy)), (near(cx), near(cy)), (near(cx), near(cy))];
        list.extend(textured_triangle(c, mode, tile, i, (next(&mut s) & 7) as u64, &mut s));
    }
    list
}

/// `Copied`: copy-mode rectangles over every tile format, some flipped, some reaching texel rows far past the tile.
fn copied(seed: u32) -> Vec<u64> {
    copied_into(seed, 2, WIDTH, WIDTH * 4)
}

fn copied_into(seed: u32, image_size: u64, width: u32, scissor_right: u32) -> Vec<u64> {
    let mut s = seed;
    let mut list = vec![
        FILL_CYCLE,
        color_image(FRAMEBUFFER, image_size, width),
        scissor(0, 0, scissor_right, ROWS * 4),
        fill_color(0x2109_8421),
        fill_rectangle(0, 0, width * 4 - 4, ROWS * 4 - 4),
        (0x3D << 56) | (2 << 51) | (63 << 32) | TEXTURE_SOURCE as u64,
        (0x35 << 56) | (2 << 51) | (0x100 << 32) | (7 << 24),
        (0x30 << 56) | (7 << 24) | (((255u64) << 2) << 12),
    ];
    let formats = formats();
    for i in 0..formats.len() * 3 {
        let (format, size) = formats[i % formats.len()];
        let tile = (i % 7) as u64;
        let line = if i % 4 == 3 { 0x40 + (next(&mut s) % 0x1C0) as u64 } else { 8 + (i % 3) as u64 };
        let wraps = next(&mut s) as u64;
        list.push(
            (0x35 << 56)
                | (format << 53)
                | (size << 51)
                | (line << 41)
                | (((i % 3) as u64 * 64) << 32)
                | (tile << 24)
                | (((next(&mut s) & 0xF) as u64) << 20)
                | ((wraps & 1) << 19)
                | ((wraps & 2) << 17)
                | (((next(&mut s) % 11) as u64) << 14)
                | (((next(&mut s) % 16) as u64) << 10)
                | ((wraps & 4) << 7)
                | ((wraps & 8) << 5)
                | (((next(&mut s) % 11) as u64) << 4)
                | (next(&mut s) % 16) as u64,
        );
        list.push((0x34 << 56) | (tile << 24) | ((31 << 2) << 12) | (31 << 2));
        let mut modes = (0x2F << 56) | (2 << 52) | (next(&mut s) & 3) as u64;
        for bit in [47u32, 46, 51, 48, 50, 49] {
            modes |= ((next(&mut s) & 1) as u64) << bit;
        }
        list.push(modes);
        list.push((0x3A << 56) | (((next(&mut s) & 0xFF_FFFF) as u64) << 32) | ((next(&mut s) as u64) << 8) | (next(&mut s) & 0xFF) as u64);
        let (left, top) = ((next(&mut s) % (scissor_right - 160)) as u64, (next(&mut s) % (ROWS * 4 - 120)) as u64);
        let (right, bottom) = (left + 16 + (next(&mut s) % 180) as u64, top + 8 + (next(&mut s) % 110) as u64);
        let id: u64 = if i & 1 == 0 { 0x24 } else { 0x25 };
        list.push((id << 56) | (right << 44) | (bottom << 32) | (tile << 24) | (left << 12) | top);
        let far = i % 3 == 1;
        let (s_start, t_start) = ((next(&mut s) % if far { 0x8000 } else { 1024 }) as u64, (next(&mut s) % if far { 0x8000 } else { 1024 }) as u64);
        let dsdx: u16 = match i % 3 {
            0 => 4 << 10,
            1 => 1 << 10,
            _ => (next(&mut s) & 0x1FFF) as u16,
        };
        let dtdy: u16 = if i % 3 == 2 { (next(&mut s) & 0x1FFF) as u16 } else { 1 << 10 };
        list.push((s_start << 48) | (t_start << 32) | ((dsdx as u64) << 16) | dtdy as u64);
    }
    list.push(0x29 << 56);
    list
}

/// `Fills`: overlapping rectangles in colours whose halves and low bits differ, into a sixteen-bit image and then a thirty-two-bit one.
fn fills(seed: u32, scissor_right: u32) -> Vec<u64> {
    let mut s = seed;
    let mut list = vec![FILL_CYCLE, color_image(FRAMEBUFFER, 2, WIDTH), scissor(0, 0, scissor_right, ROWS * 4), fill_color(0x1357_2468), fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4)];
    for (image, size) in [(SECOND, 3u64), (FRAMEBUFFER, 2), (SECOND, 3)] {
        list.push(color_image(image, size, WIDTH));
        list.push(scissor(next(&mut s) % 40, next(&mut s) % 40, scissor_right - next(&mut s) % 40, ROWS * 4 - next(&mut s) % 40));
        for _ in 0..60 {
            let (left, top) = (next(&mut s) % (WIDTH * 4), next(&mut s) % (ROWS * 4));
            list.push(fill_color(next(&mut s).wrapping_mul(2).wrapping_add(next(&mut s) & 1)));
            list.push(fill_rectangle(left, top, (left + next(&mut s) % 600).min(0xFFF), (top + next(&mut s) % 400).min(0xFFF)));
        }
    }
    list
}

/// Overlapping 8-bit (and 4-bit) fills, copies, and shaded 1/2-cycle triangles, including odd-aligned/odd-width targets.
fn eight_bit_scene(seed: u32, address: u32, size: u64, width: u32) -> Vec<u64> {
    let mut s = seed;
    let mut list = vec![
        FILL_CYCLE,
        (0x3E << 56) | DEPTH_BUFFER as u64,
        color_image(DEPTH_BUFFER, 2, width),
        scissor(0, 0, width * 4, ROWS * 4),
        fill_color(0xFFFC_FFFC),
        fill_rectangle(0, 0, width * 4 - 4, ROWS * 4 - 4),
        color_image(address, size, width),
        fill_color(0x1357_2469),
        fill_rectangle(0, 0, width * 4 - 4, ROWS * 4 - 4),
    ];
    for _ in 0..48 {
        let (left, top) = (next(&mut s) % (width * 4), next(&mut s) % (ROWS * 4));
        list.push(fill_color(next(&mut s).wrapping_mul(2).wrapping_add(next(&mut s) & 1)));
        list.push(fill_rectangle(left, top, (left + next(&mut s) % 240).min(width * 4 - 1), (top + next(&mut s) % 160).min(ROWS * 4 - 1)));
    }
    for two_cycle in [false, true] {
        for _ in 0..36 {
            list.push(one_cycle_modes(&mut s, two_cycle));
            list.push(if two_cycle { two_cycle_combine(&mut s) } else { combine(&mut s) });
            colors(&mut list, &mut s);
            let mut corner = |extent: u32| (next(&mut s) % (extent + 40)) as i32 as f64 - 20.0 + (next(&mut s) & 3) as f64 / 4.0;
            list.extend(triangle([(corner(width), corner(ROWS)), (corner(width), corner(ROWS)), (corner(width), corner(ROWS))], &mut s));
        }
    }
    list
}

/// Two-cycle textured triangles with convert_one enabled (intra-pixel parallel path).
fn convert_one_scene(seed: u32) -> Vec<u64> {
    let mut list = textured(seed, 1, true);
    for word in &mut list {
        if (*word >> 56) == 0x2F && ((*word >> 52) & 3) == 1 {
            *word |= 1 << 41;
        }
    }
    list
}

/// Textured two-cycle triangles with COMBINED carry in cycle 1 and first_blend second_alpha == 1 (exercises beyond-span next_row LOD).
fn textured_carry_scene(seed: u32) -> Vec<u64> {
    let mut s = seed;
    let mut list = textured(seed, 1, true);
    for word in &mut list {
        match *word >> 56 {
            0x2F if ((*word >> 52) & 3) == 1 => {
                if next(&mut s).is_multiple_of(2) {
                    *word = (*word & !(3 << 18)) | (1 << 18);
                }
            }
            0x3C => {
                let (a1, b1) = (pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]), pick(&mut s, &[0, 1, 2, 3, 4, 5, 7]));
                let (c1, d1) = (pick(&mut s, &[0, 1, 2, 3, 4, 5, 7, 8, 9, 13, 14, 15]), pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]));
                let (aa1, ab1) = (pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]), pick(&mut s, &[0, 1, 2, 3, 4, 5, 7]));
                let (ac1, ad1) = (pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]), pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]));
                let second = [
                    pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]),
                    pick(&mut s, &[0, 1, 2, 3, 4, 5, 7]),
                    pick(&mut s, &[0, 1, 2, 3, 4, 5, 7, 8, 9, 13, 14, 15]),
                    pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]),
                    pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]),
                    pick(&mut s, &[0, 1, 2, 3, 4, 5, 7]),
                    pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]),
                    pick(&mut s, &[0, 1, 2, 3, 4, 5, 6, 7]),
                ];
                *word = combine_words(a1, b1, c1, d1, aa1, ab1, ac1, ad1, second);
            }
            _ => {}
        }
    }
    list
}

/// Carry-dependent one-cycle and two-cycle triangles (COMBINED carry, first_blend second_alpha == 1, and color==depth overlap) interleaved with parallel draws.
fn carry_scene(seed: u32, size: u64) -> Vec<u64> {
    let mut s = seed;
    let mut list = cleared(size);
    for i in 0..64 {
        let two_cycle = i % 2 == 1;
        let carry = i % 3 != 0;
        let mut modes = one_cycle_modes(&mut s, two_cycle);
        if two_cycle && carry && i % 4 == 1 {
            modes = (modes & !(3 << 18)) | (1 << 18);
        }
        if carry && i % 7 == 0 {
            list.push((0x3E << 56) | FRAMEBUFFER as u64);
        } else {
            list.push((0x3E << 56) | DEPTH_BUFFER as u64);
        }
        list.push(modes);
        if carry {
            let sel = |s: &mut u32| pick(s, &[0, 3, 4, 5, 6, 7]);
            let c_sel = |s: &mut u32| pick(s, &[0, 3, 4, 5, 7, 10, 11, 12, 14, 15]);
            let a_sel = |s: &mut u32| pick(s, &[0, 3, 4, 5, 6, 7]);
            let (a1, b1, c1, d1) = (sel(&mut s), sel(&mut s), c_sel(&mut s), sel(&mut s));
            let (aa1, ab1, ac1, ad1) = (a_sel(&mut s), a_sel(&mut s), pick(&mut s, &[3, 4, 5, 6, 7]), a_sel(&mut s));
            let second = if two_cycle { [sel(&mut s), sel(&mut s), c_sel(&mut s), sel(&mut s), a_sel(&mut s), a_sel(&mut s), pick(&mut s, &[3, 4, 5, 6, 7]), a_sel(&mut s)] } else { [a1, b1, c1, d1, aa1, ab1, ac1, ad1] };
            list.push(combine_words(a1, b1, c1, d1, aa1, ab1, ac1, ad1, second));
        } else {
            list.push(if two_cycle { two_cycle_combine(&mut s) } else { combine(&mut s) });
        }
        colors(&mut list, &mut s);
        let mut corner = |extent: u32| (next(&mut s) % (extent + 60)) as i32 as f64 - 30.0 + (next(&mut s) & 3) as f64 / 4.0;
        list.extend(triangle([(corner(WIDTH), corner(ROWS)), (corner(WIDTH), corner(ROWS)), (corner(WIDTH), corner(ROWS))], &mut s));
    }
    list
}

/// Parallel shaded draw clipped at right == width, followed by a DEPTH_BUFFER clear, then a 2-cycle first_blend.second_alpha == 1 carry draw.
fn past_z_across_depth_clear_scene(seed: u32) -> Vec<u64> {
    let mut s = seed;
    let mut list = vec![
        FILL_CYCLE,
        (0x3E << 56) | DEPTH_BUFFER as u64,
        color_image(DEPTH_BUFFER, 2, WIDTH),
        scissor(0, 0, WIDTH * 4, ROWS * 4),
        fill_color(0x4000_4000),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
        color_image(FRAMEBUFFER, 2, WIDTH),
        fill_color(0x2109_8421),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
    ];
    // Parallel 1-cycle depth-compared draw with major_on_left touching right == WIDTH (reads depth at x == WIDTH, stored_encoded == 0).
    list.push((0x2F << 56) | (1 << 4) | (1 << 6) | (1 << 14));
    list.push(combine(&mut s));
    colors(&mut list, &mut s);
    list.extend(triangle([(WIDTH as f64 - 40.0, 10.0), (WIDTH as f64 + 20.0, 40.0), (WIDTH as f64 - 20.0, 90.0)], &mut s));
    // Overwrite DEPTH_BUFFER with 0xFFFF_FFFF (stored_encoded == 0xF) before the carry draw.
    list.extend([
        FILL_CYCLE,
        color_image(DEPTH_BUFFER, 2, WIDTH),
        fill_color(0xFFFF_FFFF),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
        color_image(FRAMEBUFFER, 2, WIDTH),
    ]);
    // Two-cycle draw with first_blend.second_alpha == 1, depth_compare, image_read, and force_blend reading carried past_stored_encoded.
    let two_cycle_carry = (0x2F << 56) | (1 << 52) | (1 << 18) | (1 << 14) | (1 << 6) | (1 << 4) | (1 << 3);
    list.push(two_cycle_carry);
    list.push(two_cycle_combine(&mut s));
    colors(&mut list, &mut s);
    list.extend(triangle([(20.0, 20.0), (140.0, 40.0), (50.0, 120.0)], &mut s));
    // Off-screen right-edge shaded triangle (left == WIDTH, right == WIDTH, row_count == 0) -> DEPTH_BUFFER clear -> carry draw.
    list.extend([
        FILL_CYCLE,
        color_image(DEPTH_BUFFER, 2, WIDTH),
        fill_color(0x1002_1002),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
        color_image(FRAMEBUFFER, 2, WIDTH),
    ]);
    list.push((0x2F << 56) | (1 << 4) | (1 << 6) | (1 << 14));
    list.push(combine(&mut s));
    colors(&mut list, &mut s);
    list.extend(triangle([(WIDTH as f64 + 1.0, 10.0), (WIDTH as f64 + 20.0, 40.0), (WIDTH as f64 + 5.0, 80.0)], &mut s));
    list.extend([
        FILL_CYCLE,
        color_image(DEPTH_BUFFER, 2, WIDTH),
        fill_color(0xFFFC_FFFC),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
        color_image(FRAMEBUFFER, 2, WIDTH),
    ]);
    list.push(two_cycle_carry);
    list.push(two_cycle_combine(&mut s));
    colors(&mut list, &mut s);
    list.extend(triangle([(150.0, 30.0), (260.0, 60.0), (180.0, 140.0)], &mut s));
    list
}

/// The same bytes under both processors, since a load reads the machine's own memory at either multiple.
fn seed_texture_source(rdram: &mut [u8]) {
    let mut s = 0x00C0_FFEEu32;
    for at in (0..0x4000usize).step_by(4) {
        let word = (next(&mut s) << 8) | (next(&mut s) & 0xFF);
        rdram[TEXTURE_SOURCE as usize + at..TEXTURE_SOURCE as usize + at + 4].copy_from_slice(&word.to_be_bytes());
    }
}

/// `OnTheCpu`: the list on a processor at the multiple, over a shadow of its own.
fn on_the_cpu(list: &[u64], scale: usize) -> (Vec<u8>, Vec<u8>) {
    let mut rdram = vec![0u8; RDRAM_SIZE];
    seed_texture_source(&mut rdram);
    let (mut frame, mut hidden) = (vec![0u8; RDRAM_SIZE * scale * scale], vec![0u8; RDRAM_SIZE / 2 * scale * scale]);
    let mut processor = Rdp::new_scaled(&Rdp::default(), scale as i32);
    let mut memory = RdpMemory::scaled(&mut frame, &mut hidden, &rdram);
    for &word in list {
        processor.accept(word, &mut memory);
    }
    (frame, hidden)
}

/// `OnTheDevice`: the same, the processor recording for the device, and the device's memory read back whole.
fn on_the_device(gpu: &mut GpuRasteriser, list: &[u64], scale: usize) -> (Vec<u8>, Vec<u8>) {
    let mut rdram = vec![0u8; RDRAM_SIZE];
    seed_texture_source(&mut rdram);
    let (mut frame, mut hidden) = (vec![0u8; RDRAM_SIZE * scale * scale], vec![0u8; RDRAM_SIZE / 2 * scale * scale]);
    let mut processor = Rdp::new_scaled(&Rdp::default(), scale as i32);
    processor.shade_on_device(true);
    {
        let mut memory = RdpMemory::scaled(&mut frame, &mut hidden, &rdram).with_gpu(gpu as *mut GpuRasteriser);
        for &word in list {
            processor.accept(word, &mut memory);
        }
    }
    gpu.read(0, frame.len(), &mut frame, &mut hidden);
    (frame, hidden)
}

fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    a.iter().zip(b).position(|(x, y)| x != y).or((a.len() != b.len()).then_some(a.len().min(b.len())))
}

fn assert_identical(cpu: &(Vec<u8>, Vec<u8>), device: &(Vec<u8>, Vec<u8>), where_: &str) {
    if let Some(at) = first_difference(&cpu.0, &device.0) {
        panic!("{where_}: byte {at:X} is {:02X} on the device and {:02X} on the CPU", device.0.get(at).copied().unwrap_or(0), cpu.0.get(at).copied().unwrap_or(0));
    }
    if let Some(at) = first_difference(&cpu.1, &device.1) {
        panic!("{where_}: hidden bits of word {at:X} differ");
    }
}

/// `The_device_is_never_given_the_machines_own_picture`: only a processor at a multiple shades on the device.
#[test]
fn the_device_is_never_given_the_machine_s_own_picture() {
    let mut processor = Rdp::default();
    let refused = catch_unwind(AssertUnwindSafe(|| processor.shade_on_device(true))).is_err();
    assert!(refused, "a processor at one took the device");
    assert!(!processor.scaled());
}

/// The five binaries are the files on disk, byte for byte: a rebuilt shader there is a rebuild here, and nothing else can change one.
#[test]
fn the_shaders_are_the_csharp_path_s_files_byte_for_byte() {
    use crate::rdp::gpu::shaders;
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/shaders");
    for (name, bytes) in [("shade", shaders::SHADE), ("scan", shaders::SCAN), ("clear", shaders::CLEAR), ("average", shaders::AVERAGE), ("add", shaders::ADD)] {
        let on_disk = std::fs::read(format!("{folder}/{name}.spv")).unwrap_or_else(|e| panic!("{name}.spv: {e}"));
        assert!(on_disk == bytes, "{name}.spv differs from the binary this library carries");
    }
}

/// `At_one_the_device_setting_changes_nothing_and_holds_no_device`.
#[test]
fn at_one_the_device_setting_changes_nothing_and_holds_no_device() {
    let through = |gpu: bool| {
        let mut m = machine(1, gpu, 1);
        hand(&mut m, &shaded(0x5151_0101, 2, false, false), 0x0010_0000);
        (m.bus.rdram.to_vec(), m.bus.rdram_hidden.to_vec(), m.bus.dp.gpu_report().to_string(), m.bus.dp.multiple.can_scan_out())
    };
    let off = through(false);
    let on = through(true);
    assert_eq!(off.2, "off");
    assert_eq!(on.2, "off at one");
    assert!(!on.3);
    assert!(off.0 == on.0, "the machine's own memory changed with the device setting at one");
    assert!(off.1 == on.1);
}

// Through the interface, as a game reaches the device.

fn hand(m: &mut Machine, list: &[u64], at: u32) {
    for (i, &word) in list.iter().enumerate() {
        m.bus.write64(at + i as u32 * 8, word);
    }
    m.bus.write32(DP_COMMAND_BASE, at);
    m.bus.write32(DP_COMMAND_BASE + 4, at + list.len() as u32 * 8);
    m.join_rdp();
}

fn machine(scale: i32, gpu: bool, workers: usize) -> Machine {
    let mut m = Machine::new(RDRAM_SIZE).unwrap();
    let mut s = 0x00C0_FFEEu32;
    for at in (0..0x4000u32).step_by(4) {
        m.bus.write32(TEXTURE_SOURCE + at, (next(&mut s) << 8) | (next(&mut s) & 0xFF));
    }
    m.set_scale(scale);
    m.set_gpu(gpu);
    if workers > 1 {
        m.set_verify_rdp(true);
        m.set_rdp_workers(workers);
        m.set_threaded_rdp(true);
    }
    m
}

fn shadow(m: &mut Machine) -> (Vec<u8>, Vec<u8>) {
    let len = m.bus.dp.multiple.rdram.len() as u32;
    m.bus.dp.read_back_scaled(0, len);
    (m.bus.dp.multiple.rdram.to_vec(), m.bus.dp.multiple.hidden.to_vec())
}

mod vulkan_gpu {
    use super::*;

    /// `Fills_on_the_device_are_the_fills_on_the_cpu_byte_for_byte`.
    #[test]
    fn fills_on_the_device_are_the_fills_on_the_processor_byte_for_byte() {
        for name in devices() {
            for scale in [2usize, 3, 4] {
                let mut gpu = rasteriser(&name, scale);
                for seed in [1u32, 2, 3] {
                    gpu.clear();
                    let list = fills(seed, WIDTH * 4);
                    let cpu = on_the_cpu(&list, scale);
                    assert!(cpu.0.iter().any(|&b| b != 0));
                    assert_identical(&cpu, &on_the_device(&mut gpu, &list, scale), &format!("seed {seed} at {scale}x on {name}"));
                }
                assert_eq!(gpu.counters.columns_past_the_width, 0);
                assert_eq!(gpu.counters.primitives_not_shaded, 0);
                assert!(gpu.counters.flushes >= 12, "four images a list should end four batches a list, and {} were flushed", gpu.counters.flushes);
                eprintln!("{name} at {scale}x: {} rows in {} flushes", gpu.counters.rows_shaded, gpu.counters.flushes);
            }
        }
    }

    /// `Shaded_depth_tested_triangles_on_the_device_are_the_cpus_byte_for_byte`: one and two cycles, sixteen and thirty-two bits, keyed.
    #[test]
    fn shaded_depth_tested_triangles_on_the_device_are_the_processor_s_byte_for_byte() {
        for name in devices() {
            for scale in [2usize, 3, 4] {
                let mut gpu = rasteriser(&name, scale);
                for (seed, size, keyed, two_cycle) in [
                    (0x1111_2222u32, 2u64, false, false),
                    (0x3333_4444, 3, false, false),
                    (0x5555_6666, 2, false, false),
                    (0x7777_8888, 2, true, false),
                    (0x9999_AAAA, 3, true, false),
                    (0xBBBB_CCCC, 2, false, true),
                    (0xDDDD_EEEE, 3, false, true),
                    (0x1357_9BDF, 2, false, true),
                ] {
                    gpu.clear();
                    let list = shaded(seed, size, keyed, two_cycle);
                    let cpu = on_the_cpu(&list, scale);
                    assert_identical(&cpu, &on_the_device(&mut gpu, &list, scale), &format!("seed {seed:08X}, {}-bit, {} cycle, at {scale}x on {name}", if size == 2 { 16 } else { 32 }, if two_cycle { "two" } else { "one" }));
                }
                assert_eq!(gpu.counters.primitives_not_shaded, 0);
                assert_eq!(gpu.counters.columns_past_the_width, 0);
                eprintln!("{name} at {scale}x: {} rows in {} flushes", gpu.counters.rows_shaded, gpu.counters.flushes);
            }
        }
    }

    /// `Point_sampled_textures_on_the_device_are_the_cpus_byte_for_byte`: no perspective, the divider in its range, and at its edges.
    #[test]
    fn textures_on_the_device_are_the_processor_s_byte_for_byte() {
        for name in devices() {
            for scale in [2usize, 3, 4] {
                let mut gpu = rasteriser(&name, scale);
                for (seed, mode, two_cycle) in [(0x0BAD_F00Du32, 0, false), (0x1234_ABCD, 1, false), (0x5EED_1234, 2, false), (0x2468_ACE0, 1, false), (0x0FED_CBA9, 0, true), (0x7531_ECA8, 1, true), (0xFACE_B00C, 2, true)] {
                    gpu.clear();
                    let list = textured(seed, mode, two_cycle);
                    let cpu = on_the_cpu(&list, scale);
                    assert!(cpu.0[FRAMEBUFFER as usize * scale * scale..].iter().take(WIDTH as usize * ROWS as usize * 2 * scale * scale).any(|&b| b != 0x21));
                    assert_identical(&cpu, &on_the_device(&mut gpu, &list, scale), &format!("seed {seed:08X}, mode {mode}, {} cycle, at {scale}x on {name}", if two_cycle { "two" } else { "one" }));
                }
                assert_eq!(gpu.counters.primitives_not_shaded, 0);
                eprintln!("{name} at {scale}x: {} rows in {} flushes", gpu.counters.rows_shaded, gpu.counters.flushes);
            }
        }
    }

    /// `Copy_mode_rectangles_on_the_device_are_the_cpus_byte_for_byte`.
    #[test]
    fn copy_mode_rectangles_on_the_device_are_the_processor_s_byte_for_byte() {
        for name in devices() {
            for scale in [2usize, 3, 4] {
                let mut gpu = rasteriser(&name, scale);
                for seed in [0xC0B1_0001u32, 0xC0B1_0002, 0xC0B1_0003] {
                    gpu.clear();
                    let list = copied(seed);
                    let cpu = on_the_cpu(&list, scale);
                    assert_identical(&cpu, &on_the_device(&mut gpu, &list, scale), &format!("seed {seed:08X} at {scale}x on {name}"));
                }
                assert_eq!(gpu.counters.primitives_not_shaded, 0);
                eprintln!("{name} at {scale}x: {} rows in {} flushes", gpu.counters.rows_shaded, gpu.counters.flushes);
            }
        }
    }

    /// A scissor wider than the image wraps into the next row identically to the CPU via SERIAL_CARRY.
    #[test]
    fn a_scissor_wider_than_the_image_wraps_identically_to_the_processor() {
        for name in devices() {
            for scale in [2usize, 3] {
                let mut gpu = rasteriser(&name, scale);
                let fill_list = fills(4, (WIDTH + 16) * 4);
                let copy_list = copied_into(0xC0B1_0009, 2, WIDTH, (WIDTH + 16) * 4);
                let mut shade_list = shaded(0x5151_ABCD, 2, false, false);
                shade_list[3] = scissor(0, 0, (WIDTH + 16) * 4, ROWS * 4);
                for (label, list) in [("fills", fill_list), ("copy", copy_list), ("shaded", shade_list)] {
                    gpu.clear();
                    let cpu = on_the_cpu(&list, scale);
                    assert_identical(&cpu, &on_the_device(&mut gpu, &list, scale), &format!("past_width {label} at {scale}x on {name}"));
                }
                assert_eq!(gpu.counters.primitives_not_shaded, 0);
                assert_eq!(gpu.counters.columns_past_the_width, 0);
                assert!(gpu.counters.serial_flushes > 0);
            }
        }
    }

    /// Eight-bit and four-bit color images (fill, copy, 1-cycle, 2-cycle, even and odd widths/addresses) match the CPU byte for byte.
    #[test]
    fn eight_bit_images_on_the_device_are_the_processor_s_byte_for_byte() {
        for name in devices() {
            for scale in [2usize, 3, 4] {
                let mut gpu = rasteriser(&name, scale);
                for (label, list) in [
                    ("8-bit aligned", eight_bit_scene(0x8B17_0001, FRAMEBUFFER, 1, WIDTH)),
                    ("8-bit copy", copied_into(0x8B17_C0B1, 1, WIDTH, WIDTH * 4)),
                    ("8-bit odd width+addr", eight_bit_scene(0x8B17_0DD3, FRAMEBUFFER + 1, 1, 319)),
                    ("4-bit image", eight_bit_scene(0x4B17_0002, FRAMEBUFFER, 0, WIDTH)),
                    ("4-bit copy", copied_into(0x4B17_C0B1, 0, WIDTH, WIDTH * 4)),
                ] {
                    gpu.clear();
                    let cpu = on_the_cpu(&list, scale);
                    assert_identical(&cpu, &on_the_device(&mut gpu, &list, scale), &format!("{label} at {scale}x on {name}"));
                }
                assert_eq!(gpu.counters.primitives_not_shaded, 0);
                assert_eq!(gpu.counters.columns_past_the_width, 0);
            }
        }
    }

    /// Intra-pixel T_CONVERT_ONE runs in parallel and cross-pixel COMBINED/past-Z carries run in SERIAL_CARRY, matching the CPU byte for byte.
    #[test]
    fn convert_one_and_serial_carry_on_the_device_are_the_processor_s_byte_for_byte() {
        for name in devices() {
            for scale in [2usize, 3, 4] {
                let mut gpu = rasteriser(&name, scale);
                let convert_list = convert_one_scene(0xC047_0001);
                let cpu_convert = on_the_cpu(&convert_list, scale);
                assert_identical(&cpu_convert, &on_the_device(&mut gpu, &convert_list, scale), &format!("convert_one at {scale}x on {name}"));
                assert_eq!(gpu.counters.primitives_not_shaded, 0);
                assert_eq!(gpu.counters.serial_flushes, 0, "convert_one must stay on the parallel path");

                for (seed, size) in [(0xCA11_0001u32, 2u64), (0xCA11_0002, 3), (0xCA11_0003, 1)] {
                    gpu.clear();
                    let list = carry_scene(seed, size);
                    let cpu = on_the_cpu(&list, scale);
                    assert_identical(&cpu, &on_the_device(&mut gpu, &list, scale), &format!("carry seed {seed:08X} size {size} at {scale}x on {name}"));
                }
                gpu.clear();
                let tex_carry = textured_carry_scene(0xCA11_7E57);
                assert_identical(&on_the_cpu(&tex_carry, scale), &on_the_device(&mut gpu, &tex_carry, scale), &format!("textured carry at {scale}x on {name}"));
                gpu.clear();
                let past_z_clear = past_z_across_depth_clear_scene(0x9A57_2C1E);
                assert_identical(&on_the_cpu(&past_z_clear, scale), &on_the_device(&mut gpu, &past_z_clear, scale), &format!("past_z across depth clear at {scale}x on {name}"));
                assert_eq!(gpu.counters.primitives_not_shaded, 0);
                assert!(gpu.counters.serial_flushes > 0);
            }
        }
    }

    /// `The_interface_draws_the_multiple_on_the_device_as_it_does_on_the_cpu`: the same lists through the interface with the device on and off leave the same shadow, threaded or not.
    #[test]
    fn the_interface_draws_the_multiple_on_the_device_as_it_does_on_the_processor() {
        assert!(!devices().is_empty(), "Vulkan hardware device required");
        for (scale, workers) in [(2, 1), (2, 3), (3, 4), (4, 1)] {
            let through = |gpu: bool| {
                let mut m = machine(scale, gpu, workers);
                for list in [shaded(0x2222_7777, 2, false, false), textured(0x3333_8888, 1, false), shaded(0x4444_9999, 2, false, true), copied(0xC0B1_0007)] {
                    hand(&mut m, &list, 0x0010_0000);
                }
                assert!(m.bus.dp.scaled_drawn(), "nothing was drawn at the multiple");
                let report = m.bus.dp.gpu_report().to_string();
                (shadow(&mut m), report)
            };
            let (cpu, _) = through(false);
            let (device, report) = through(true);
            assert!(!report.contains("Vulkan"), "{report}");
            assert_identical(&cpu, &device, &format!("{scale}x with {workers} workers on {report}"));
            eprintln!("{scale}x with {workers} workers on {report}: identical");
        }
    }

#[allow(clippy::too_many_arguments)]
fn vi_registers(kind: u32, antialias: u32, width: u32, step_x: u32, step_y: u32, left: u32, columns: u32, top: u32, rows: u32, bias_x: u32, bias_y: u32) -> [u32; 14] {
    let mut r = [0u32; 14];
    r[0] = (kind & 3) | ((antialias & 3) << 8);
    r[1] = FRAMEBUFFER;
    r[2] = width;
    r[6] = 525;
    r[9] = ((left & 0x3FF) << 16) | ((left + columns) & 0x3FF);
    r[10] = ((top & 0x3FF) << 16) | ((top + rows * 2) & 0x3FF);
    r[12] = ((bias_x & 0xFFF) << 16) | (step_x & 0xFFF);
    r[13] = ((bias_y & 0xFFF) << 16) | (step_y & 0xFFF);
    r
}

fn with(mut r: [u32; 14], control: u32, sync: u32) -> [u32; 14] {
    r[0] |= control;
    r[6] = sync;
    r
}

fn program(m: &mut Machine, registers: &[u32; 14]) {
    for (i, &word) in registers.iter().enumerate() {
        m.bus.write32(VI_BASE + i as u32 * 4, word);
    }
}

/// One scan, at once or deferred and then joined, and the frame it shows.
fn scan(m: &mut Machine, out: &mut Scanout, deferred: bool) -> Vec<u8> {
    if deferred {
        m.present(out);
        m.join_presentation(out);
    } else {
        m.present_now(out);
    }
    out.frame.clone()
}

fn assert_same_frame(cpu: &[u8], device: &[u8], where_: &str) {
    assert_eq!(cpu.len(), device.len(), "{where_}: the frames differ in size");
    if let Some(at) = first_difference(cpu, device) {
        panic!("{where_}: byte {at} is {:02X} on the device and {:02X} on the CPU (pixel {}, channel {})", device[at], cpu[at], at / 4, at % 4);
    }
}

/// `The_scan_out_on_the_device_is_the_cpus_byte_for_byte`: every filter the VI has, over sixteen- and thirty-two-bit frame buffers, at once and deferred.
#[test]
fn the_scan_out_on_the_device_is_the_processor_s_byte_for_byte() {
    let _ = devices();
    let modes: [([u32; 14], u64); 13] = [
        (vi_registers(3, 0, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), 3),
        (vi_registers(3, 1, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), 3),
        (with(vi_registers(3, 0, 320, 0x400, 0x400, 108, 320, 34, 240, 0, 0), DITHER_FILTER | DIVOT_ON, 525), 3),
        (with(vi_registers(3, 1, 320, 0x2AB, 0x155, 108, 320, 34, 200, 0x80, 0x40), DIVOT_ON | GAMMA_ON, 525), 3),
        (vi_registers(2, 0, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), 2),
        (vi_registers(2, 1, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), 2),
        (vi_registers(2, 2, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), 2),
        (vi_registers(2, 3, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), 2),
        (with(vi_registers(2, 0, 320, 0x400, 0x400, 108, 320, 34, 240, 0, 0), DITHER_FILTER, 525), 2),
        (with(vi_registers(2, 1, 320, 0x400, 0x400, 108, 320, 34, 240, 0, 0), DIVOT_ON, 525), 2),
        (with(vi_registers(2, 0, 320, 0x2AB, 0x155, 108, 320, 34, 200, 0x80, 0x40), DITHER_FILTER | DIVOT_ON | GAMMA_ON, 525), 2),
        (with(vi_registers(2, 1, 320, 0x200, 0x355, 108, 640, 44, 288, 0, 0), DITHER_FILTER | DIVOT_ON, 625), 2),
        (with(vi_registers(2, 0, 320, 0x333, 0x2CC, 100, 400, 30, 260, 0x155, 0x0AA), GAMMA_ON, 525), 2),
    ];
    for scale in [2, 3, 4] {
        for deferred in [false, true] {
            let through = |gpu: bool, workers: usize, registers: &[u32; 14], size: u64| {
                let mut m = machine(scale, gpu, workers);
                m.set_deferred(deferred);
                hand(&mut m, &shaded(0x7E57_5CA2, size, false, false), 0x0010_0000);
                program(&mut m, registers);
                let mut out = Scanout::default();
                scan(&mut m, &mut out, deferred)
            };
            for (i, (registers, size)) in modes.iter().enumerate() {
                let cpu = through(false, 1, registers, *size);
                assert!(cpu.iter().any(|&b| b != 0));
                // Unthreaded, and on a drain whose leader runs the scan (Mars_Native.md §6.15).
                for workers in [1, 3] {
                    let device = through(true, workers, registers, *size);
                    assert_same_frame(&cpu, &device, &format!("mode {i} at {scale}x {} on {workers} workers", if deferred { "deferred" } else { "immediate" }));
                }
            }
        }
    }
}

/// `Averaging_on_the_device_is_the_cpus_scan_after_scan`: the average over a raster the device keeps, through borders, fades, blanks, fields and repeats (Mars_Gpu.md §15).
#[test]
fn averaging_on_the_device_is_the_processor_s_scan_after_scan() {
    let _ = devices();
    let bordered = with(vi_registers(2, 0, 320, 0x200, 0x400, 124, 600, 34, 240, 0, 0), DITHER_FILTER | DIVOT_ON, 525);
    let shorter = with(vi_registers(2, 0, 320, 0x200, 0x400, 124, 600, 34, 200, 0, 0), DITHER_FILTER | DIVOT_ON, 525);
    let interlaced = with(vi_registers(2, 1, 320, 0x200, 0x200, 108, 640, 34, 240, 0, 0), SERRATED | DIVOT_ON, 525);
    let blank = vi_registers(0, 0, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0);
    let blank_smaller = vi_registers(0, 0, 320, 0x200, 0x400, 124, 600, 34, 200, 0, 0);
    let blank_bordered = with(vi_registers(0, 0, 320, 0x200, 0x400, 124, 600, 34, 240, 0, 0), DITHER_FILTER | DIVOT_ON, 525);
    let no_signal = vi_registers(2, 0, 320, 0x200, 0x400, 108, 0, 34, 240, 0, 0);
    let off_the_edge = vi_registers(2, 0, 320, 0x200, 0x400, 808, 100, 34, 240, 0, 0);
    let wide = with(vi_registers(3, 0, 320, 0x200, 0x400, 116, 620, 34, 240, 0, 0), GAMMA_ON, 525);
    let steps: [(&[u32; 14], u32, bool); 23] = [
        (&bordered, 0, false),
        (&bordered, 0, false),
        (&shorter, 0, false),
        (&shorter, 0, true),
        (&shorter, 0, false),
        (&interlaced, 0, false),
        (&interlaced, 1, false),
        (&interlaced, 0, true),
        (&interlaced, 1, false),
        (&blank_smaller, 0, false),
        (&bordered, 0, false),
        (&bordered, 0, false),
        (&blank_bordered, 0, false),
        (&off_the_edge, 0, false),
        (&blank, 0, false),
        (&blank, 0, false),
        (&bordered, 0, false),
        (&no_signal, 0, false),
        (&no_signal, 0, false),
        (&bordered, 0, true),
        (&wide, 0, false),
        (&wide, 0, false),
        (&bordered, 0, false),
    ];
    // Every scan walked, as C# walks them with SkipRepeatedScans off, and repeats skipped, where MarsRT still walks one over an edited raster (§6.4.4).
    // Each again on a drain of three, whose leader runs the device's clears, walks and averages (Mars_Native.md §6.15).
    let cases = [(2, 2, false, true), (4, 2, false, true), (4, 4, false, true), (2, 2, true, true), (4, 2, true, true), (4, 4, true, true), (2, 2, true, false), (4, 4, true, false)];
    for (scale, side, deferred, walk_repeats, workers) in cases.iter().flat_map(|&(a, b, c, d)| [(a, b, c, d, 1), (a, b, c, d, 3)]) {
        let make = |gpu: bool| {
            let mut m = machine(scale, gpu, if gpu { workers } else { 1 });
            m.set_deferred(deferred);
            hand(&mut m, &shaded(0x7E57_5CA2, 2, false, false), 0x0010_0000);
            let mut out = Scanout::default();
            out.average = side;
            out.walk_repeats = walk_repeats;
            (m, out)
        };
        let (mut cpu, mut cpu_out) = make(false);
        let (mut device, mut device_out) = make(true);
        assert!(device.bus.dp.multiple.can_scan_out());
        let mut seed = 0x0DDF_00D5u32;
        let step = |m: &mut Machine, out: &mut Scanout, step: &(&[u32; 14], u32, bool), scene: u32| {
            if step.2 {
                hand(m, &shaded(scene, 2, false, false), 0x0011_0000);
            }
            program(m, step.0);
            m.bus.write32(VI_BASE + CURRENT_LINE * 4, step.1);
            scan(m, out, deferred)
        };
        for (k, s) in steps.iter().enumerate() {
            if s.2 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            }
            let (expected, actual) = (step(&mut cpu, &mut cpu_out, s, seed), step(&mut device, &mut device_out, s, seed));
            assert_same_frame(&expected, &actual, &format!("{scale}x averaged by {side}, {}, walking repeats {walk_repeats}, {workers} workers, step {k}", if deferred { "deferred" } else { "immediate" }));
        }
        assert!(device_out.repeated_captures > 0 || !deferred, "some scan repeats the one before it, which is the repeat's own path");
        eprintln!("{scale}x by {side} {}: {} repeated captures", if deferred { "deferred" } else { "immediate" }, device_out.repeated_captures);
    }
}

/// `Averaging_moved_onto_the_device_keeps_the_raster_the_processor_made`: turned on between interlaced fields, the device's raster starts as the processor's.
#[test]
fn averaging_moved_onto_the_device_keeps_the_raster_the_processor_made() {
    let _ = devices();
    let interlaced = with(vi_registers(2, 1, 320, 0x200, 0x200, 108, 640, 34, 240, 0, 0), SERRATED | DIVOT_ON, 525);
    let covered = |seed: u32| {
        let mut list = vec![FILL_CYCLE, color_image(FRAMEBUFFER, 2, WIDTH), scissor(0, 0, WIDTH * 4, ROWS * 4), fill_color(0x2468_1357), fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4)];
        list.extend(shaded(seed, 2, false, false));
        list
    };
    for deferred in [false, true] {
        let make = || {
            let mut m = machine(2, false, 1);
            m.set_deferred(deferred);
            hand(&mut m, &covered(0x7E57_5CA2), 0x0010_0000);
            let mut out = Scanout::default();
            out.average = 2;
            (m, out)
        };
        let (mut cpu, mut cpu_out) = make();
        let (mut device, mut device_out) = make();
        let field = |m: &mut Machine, out: &mut Scanout, line: u32| {
            program(m, &interlaced);
            m.bus.write32(VI_BASE + CURRENT_LINE * 4, line);
            scan(m, out, deferred)
        };
        for line in 0..3 {
            assert!(field(&mut cpu, &mut cpu_out, line & 1) == field(&mut device, &mut device_out, line & 1));
        }
        device.set_gpu(true);
        assert!(device.bus.dp.multiple.can_scan_out());
        hand(&mut cpu, &covered(0x0DDF_00D5), 0x0011_0000);
        hand(&mut device, &covered(0x0DDF_00D5), 0x0011_0000);
        for line in 1..4 {
            let (expected, actual) = (field(&mut cpu, &mut cpu_out, line & 1), field(&mut device, &mut device_out, line & 1));
            assert_same_frame(&expected, &actual, &format!("{}, field {line} after the device came on", if deferred { "deferred" } else { "immediate" }));
        }
    }
}

/// `A_walk_left_pending_shows_the_frame_it_captured`: what reaches the device after the capture, a frame or a state read, must not reach the picture the walk shows (Mars_Gpu.md §14).
#[test]
fn a_walk_left_pending_shows_the_frame_it_captured() {
    let _ = devices();
    for scale in [2, 4] {
        for (state_read_between, workers) in [(false, 1), (true, 1), (false, 3), (true, 3)] {
            let through = |gpu: bool| {
                let mut m = machine(scale, gpu, if gpu { workers } else { 1 });
                m.set_deferred(true);
                hand(&mut m, &shaded(0x7E57_5CA2, 2, false, false), 0x0010_0000);
                program(&mut m, &with(vi_registers(2, 0, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), DITHER_FILTER | DIVOT_ON, 525));
                let snapshot = state_read_between.then(|| m.save_state_vec(true).unwrap());
                let mut out = Scanout::default();
                m.present(&mut out);
                if let Some(snapshot) = snapshot {
                    m.restore_state(&snapshot).unwrap();
                } else {
                    hand(&mut m, &shaded(0x0DDF_00D5, 2, false, false), 0x0011_0000);
                    m.bus.dp.read_back_scaled(0, 4);
                }
                m.join_presentation(&mut out);
                out.frame.clone()
            };
            let (cpu, device) = (through(false), through(true));
            assert!(cpu.iter().any(|&b| b != 0));
            assert_same_frame(&cpu, &device, &format!("at {scale}x with {} between, {workers} workers", if state_read_between { "a state read" } else { "a frame drawn" }));
        }
    }
}

/// `A_repeated_capture_walked_again_on_the_device_is_the_cpus`: with every scan walked, a repeat reuses the device's picture only while nothing has replaced it.
#[test]
fn a_repeated_capture_walked_again_on_the_device_is_the_processor_s() {
    let _ = devices();
    for scale in [2, 4] {
        for (scanned_between, workers) in [(false, 1), (true, 1), (false, 3), (true, 3)] {
            let through = |gpu: bool| {
                let mut m = machine(scale, gpu, if gpu { workers } else { 1 });
                m.set_deferred(true);
                hand(&mut m, &shaded(0x7E57_5CA2, 2, false, false), 0x0010_0000);
                let registers = vi_registers(2, 0, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0);
                program(&mut m, &registers);
                let mut out = Scanout::default();
                out.walk_repeats = true;
                let first = scan(&mut m, &mut out, true);
                if scanned_between {
                    program(&mut m, &with(vi_registers(2, 1, 320, 0x400, 0x400, 108, 320, 34, 240, 0, 0), DIVOT_ON, 525));
                    assert!(m.present_now(&mut out).walked);
                    program(&mut m, &registers);
                }
                let before = out.repeated_captures;
                let second = scan(&mut m, &mut out, true);
                (first, second, out.repeated_captures > before)
            };
            let (cpu, device) = (through(false), through(true));
            assert!(cpu.2 && device.2, "the second capture repeats the first on both paths");
            assert!(cpu.0 == cpu.1);
            assert_same_frame(&cpu.1, &device.1, &format!("at {scale}x{} the repeated walk, {workers} workers", if scanned_between { " with a scan between" } else { "" }));
        }
    }
}

/// `After_a_state_is_read_the_device_holds_what_the_cpu_path_holds`: a state read empties the memory at the multiple on the device as in the shadow (Mars_Gpu.md §14.3).
#[test]
fn after_a_state_is_read_the_device_holds_what_the_processor_path_holds() {
    let _ = devices();
    for (shaded_before_the_state, workers) in [(false, 1), (true, 1), (false, 3), (true, 3)] {
        let through = |gpu: bool| {
            let mut m = machine(2, gpu, if gpu { workers } else { 1 });
            assert_eq!(gpu, m.bus.dp.multiple.can_scan_out());
            hand(&mut m, &shaded(0x51A7_E000, 2, false, false), 0x0010_0000);
            if shaded_before_the_state {
                m.bus.dp.read_back_scaled(0, 4);
            }
            let snapshot = m.save_state_vec(true).unwrap();
            m.restore_state(&snapshot).unwrap();
            assert_eq!(gpu, m.bus.dp.multiple.can_scan_out(), "the device did not outlive the state read");
            assert_eq!(gpu, m.bus.dp.gpu_report() != "off", "the report did not outlive the state read: {}", m.bus.dp.gpu_report());
            hand(&mut m, &[FILL_CYCLE, color_image(FRAMEBUFFER, 2, WIDTH), scissor(0, 0, WIDTH * 4, ROWS * 4), fill_color(0x1357_2468), fill_rectangle(0, 0, 255, 127)], 0x0011_0000);
            shadow(&mut m)
        };
        let cpu = through(false);
        assert!(cpu.0.iter().any(|&b| b != 0));
        assert_identical(&cpu, &through(true), &format!("after a state is read, {} before it, {workers} workers", if shaded_before_the_state { "shaded" } else { "recorded" }));
    }
}

// The scan's device work on the drain's leader (Mars_Native.md §6.15).

/// The words of a list written and handed over, without joining the drain.
fn hand_only(m: &mut Machine, list: &[u64], at: u32) {
    for (i, &word) in list.iter().enumerate() {
        m.bus.write64(at + i as u32 * 8, word);
    }
    m.bus.write32(DP_COMMAND_BASE, at);
    m.bus.write32(DP_COMMAND_BASE + 4, at + list.len() as u32 * 8);
}

/// The whole sixteen-bit picture at `FRAMEBUFFER`, a pixel of the device's memory a pixel of the scan.
fn whole_picture(scale: u32) -> crate::rdp::gpu::ScanParameters {
    crate::rdp::gpu::ScanParameters { origin: FRAMEBUFFER * scale * scale, width: WIDTH * scale, step_x: 1 << 10, step_y: 1 << 10, rows: ROWS * scale, columns: WIDTH * scale, anti_alias: 3, ..Default::default() }
}

/// The device work handed to the leader runs after every word handed before it and before every word handed after it, as the scan at
/// once does: the words and the scan are handed over while the workers stand, so none has run when the scan is asked for.
#[test]
fn the_leader_runs_a_scan_after_the_words_handed_before_it_and_before_those_handed_after() {
    let _ = devices();
    // The last word before the scan fills one rectangle and the first after it another, in the same colour, over a cleared picture.
    let before = [FILL_CYCLE, color_image(FRAMEBUFFER, 2, WIDTH), scissor(0, 0, WIDTH * 4, ROWS * 4), fill_color(0x0843_0843), fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4), fill_color(0xF83F_F83F), fill_rectangle(40 * 4, 30 * 4, 120 * 4, 90 * 4)];
    let after = [fill_rectangle(160 * 4, 120 * 4, 240 * 4, 180 * 4)];
    for (scale, workers) in [(2, 1), (2, 3), (4, 4)] {
        let run = |threaded: bool| {
            let mut m = Machine::new(RDRAM_SIZE).unwrap();
            m.set_scale(scale as i32);
            m.set_gpu(true);
            if threaded {
                m.set_verify_rdp(true);
                m.set_rdp_workers(workers);
                m.set_threaded_rdp(true);
                m.bus.dp.threads.as_ref().unwrap().hold();
            }
            hand_only(&mut m, &before, 0x0010_0000);
            m.bus.dp.scan_out(&whole_picture(scale));
            hand_only(&mut m, &after, 0x0011_0000);
            if threaded {
                assert!(m.bus.dp.threads.as_ref().unwrap().pending() > 0, "the words ran before the scan was asked for");
                m.bus.dp.threads.as_ref().unwrap().resume();
            }
            let mut words = Vec::new();
            m.bus.dp.multiple.pictures().expect("a device").scanned(|w| words = w.to_vec());
            m.join_rdp();
            words
        };
        let (at_once, on_the_leader) = (run(false), run(true));
        let pixel = |x: u32, y: u32| at_once[(y * scale * WIDTH * scale + x * scale) as usize];
        assert!(pixel(80, 60) != pixel(200, 150) && pixel(200, 150) == pixel(10, 10), "the scan at once shows the first rectangle and not the second");
        let at = at_once.iter().zip(&on_the_leader).position(|(a, b)| a != b);
        assert!(at.is_none() && at_once.len() == on_the_leader.len(), "{scale}x on {workers} workers: the leader's scan differs from the scan at once at pixel {at:?}");
    }
}

/// A test's hold on the leader's device work, let go from another thread after a while.
fn let_go_later(m: &Machine, millis: u64) -> std::thread::JoinHandle<()> {
    let release = m.bus.dp.threads.as_ref().expect("a drain").hold_device();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(millis));
        release();
    })
}

/// A picture read while the leader has not yet run the scan it was handed waits for it, at once and deferred: the leader is held short
/// of its device work for fifty milliseconds while the machine's thread, or the presenter, reads the picture.
#[test]
fn a_picture_read_before_the_leader_has_run_its_scan_waits_for_the_scan() {
    let _ = devices();
    let registers = with(vi_registers(2, 0, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), DITHER_FILTER | DIVOT_ON, 525);
    for (scale, deferred, average) in [(2, true, 1), (2, false, 1), (4, true, 1), (4, true, 2), (4, false, 4)] {
        let through = |workers: usize| {
            let mut m = machine(scale, true, workers);
            m.set_deferred(deferred);
            hand(&mut m, &shaded(0x7E57_5CA2, 2, false, false), 0x0010_0000);
            program(&mut m, &registers);
            let mut out = Scanout::default();
            out.average = average;
            let held = (workers > 1).then(|| let_go_later(&m, 50));
            let frame = scan(&mut m, &mut out, deferred);
            if let Some(held) = held {
                held.join().unwrap();
            }
            frame
        };
        let (unthreaded, on_the_leader) = (through(1), through(3));
        assert!(unthreaded.iter().any(|&b| b != 0));
        assert_same_frame(&unthreaded, &on_the_leader, &format!("{scale}x averaged by {average}, {}", if deferred { "deferred" } else { "at once" }));
    }
}

/// The drain stopped, restarted or replaced by a state read while the leader owes a deferred scan: the scan runs first, and the walk
/// out shows it. The leader is held short of it for a hundred milliseconds while the machine's thread makes the change.
#[test]
fn a_drain_stopped_while_its_leader_owes_a_scan_runs_the_scan_first() {
    let _ = devices();
    let registers = with(vi_registers(2, 0, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), DITHER_FILTER | DIVOT_ON, 525);
    for change in ["unthreaded", "two workers", "a state read"] {
        let through = |workers: usize| {
            let mut m = machine(2, true, workers);
            m.set_deferred(true);
            hand(&mut m, &shaded(0x7E57_5CA2, 2, false, false), 0x0010_0000);
            program(&mut m, &registers);
            let snapshot = m.save_state_vec(true).unwrap();
            let mut out = Scanout::default();
            let held = (workers > 1).then(|| let_go_later(&m, 100));
            m.present(&mut out);
            match change {
                "unthreaded" => m.set_threaded_rdp(false),
                "two workers" => m.set_rdp_workers(2),
                _ => m.restore_state(&snapshot).unwrap(),
            }
            if let Some(held) = held {
                held.join().unwrap();
            }
            m.join_presentation(&mut out);
            out.frame.clone()
        };
        let (unthreaded, on_the_leader) = (through(1), through(3));
        assert!(unthreaded.iter().any(|&b| b != 0));
        assert_same_frame(&unthreaded, &on_the_leader, &format!("{change} while the leader owes the scan"));
    }
}

/// The device read back straight after a scan was handed to the leader, no word between: the read's join waits for the leader's scan,
/// or the two threads meet in the device; an equality cannot see that, ThreadSanitizer can (Mars_Native.md §6.15).
#[test]
fn a_read_back_straight_after_a_scan_waits_for_the_leader_s_scan() {
    let _ = devices();
    let registers = with(vi_registers(2, 0, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), DITHER_FILTER | DIVOT_ON, 525);
    let through = |workers: usize| {
        let mut m = machine(2, true, workers);
        m.set_deferred(true);
        let mut out = Scanout::default();
        let mut shadows = Vec::new();
        for scene in 0..8u32 {
            hand(&mut m, &shaded(0x7E57_5CA2 ^ scene, 2, false, false), 0x0010_0000);
            program(&mut m, &registers);
            m.present(&mut out);
            m.bus.dp.read_back_scaled(FRAMEBUFFER * 4, WIDTH * 2 * 4 * 16);
            shadows.push(m.bus.dp.multiple.rdram[(FRAMEBUFFER * 4) as usize..(FRAMEBUFFER * 4 + WIDTH * 2 * 4 * 16) as usize].to_vec());
        }
        m.join_presentation(&mut out);
        (shadows, out.frame.clone())
    };
    let (unthreaded, on_the_leader) = (through(1), through(3));
    assert!(unthreaded.0 == on_the_leader.0, "the shadow read back differs");
    assert_same_frame(&unthreaded.1, &on_the_leader.1, "the last scan");
}

/// A join returns only once the leader has run every scan handed to it, so the device is the machine's thread's again after it: the
/// leader is held short of the scan while the join is asked, with no word left to run, and the device's own count of scans is read.
#[test]
fn a_join_waits_for_the_scans_handed_to_the_leader() {
    let _ = devices();
    let mut m = machine(2, true, 3);
    hand(&mut m, &shaded(0x7E57_5CA2, 2, false, false), 0x0010_0000);
    let scans = |m: &Machine| m.bus.dp.multiple.gpu.as_ref().expect("a device").counters.scans;
    let before = scans(&m);
    let held = let_go_later(&m, 50);
    m.bus.dp.scan_out(&whole_picture(2));
    m.join_rdp();
    let after = scans(&m);
    held.join().unwrap();
    assert_eq!(after, before + 1, "the join returned before the leader ran the scan it was handed");
}

// The device's processor behind the native ones (Mars_Performance.md §41).

/// A machine at a multiple on the device, its list on a drain of `workers`, even of one.
fn drained(scale: i32, workers: usize) -> Machine {
    let mut m = machine(scale, true, 1);
    m.set_verify_rdp(true);
    m.set_rdp_workers(workers);
    m.set_threaded_rdp(true);
    m
}

/// A test's hold on the device's processor, let go from another thread after a while.
fn let_behind_go_later(m: &Machine, millis: u64) -> std::thread::JoinHandle<()> {
    let release = m.bus.dp.threads.as_ref().expect("a drain").hold_behind();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(millis));
        release();
    })
}

fn behind(m: &Machine) -> i64 {
    m.bus.dp.threads.as_ref().map_or(0, |t| t.behind())
}

/// The device's processor held behind while the native ones load a texture, draw with it, draw over it later in the same list, and
/// the processor stores over it too: its loads, replayed from the native ones', are what the list at once loaded.
#[test]
fn the_device_s_processor_behind_replays_the_loads_the_native_ones_read() {
    let _ = devices();
    let mut list = textured(0x3333_8888, 1, false);
    list.extend([FILL_CYCLE, color_image(TEXTURE_SOURCE, 2, 64), scissor(0, 0, 64 * 4, 32 * 4), fill_color(0x1234_5678), fill_rectangle(0, 0, 63 * 4, 31 * 4)]);
    list.extend(textured(0x4444_9999, 1, false));
    for (scale, workers) in [(2, 1), (2, 3), (4, 4)] {
        let through = |threaded: bool| {
            let mut m = if threaded { drained(scale, workers) } else { machine(scale, true, 1) };
            let held = threaded.then(|| m.bus.dp.threads.as_ref().unwrap().hold_behind());
            hand_only(&mut m, &list, 0x0010_0000);
            for at in (0..0x4000u32).step_by(4) {
                m.bus.write32(TEXTURE_SOURCE + at, 0xDEAD_BEEF ^ at);
            }
            if let Some(release) = held {
                assert!(behind(&m) > 0, "the device's processor had caught up, so nothing was replayed");
                release();
            }
            m.join_rdp();
            shadow(&mut m)
        };
        assert_identical(&through(false), &through(true), &format!("{scale}x on {workers} workers, the device's processor behind"));
    }
}

/// A read of bytes the native processors have drawn does not wait for the device's processor, which reads no RDRAM: held for three
/// hundred milliseconds, it is still behind when the read returns, and the read sees the fill.
#[test]
fn a_read_of_what_the_native_processors_drew_does_not_wait_for_the_device_s_processor() {
    let _ = devices();
    let mut m = drained(2, 3);
    let released = let_behind_go_later(&m, 300);
    hand_only(&mut m, &cleared(2), 0x0010_0000);
    let started = std::time::Instant::now();
    let pixel = m.bus.read32(FRAMEBUFFER + 100 * WIDTH * 2);
    let waited = started.elapsed();
    let still = behind(&m);
    released.join().unwrap();
    m.join_rdp();
    assert_eq!(pixel, 0x2109_8421, "the read did not see the fill");
    assert!(still > 0, "the device's processor had caught up, so nothing was tested");
    assert!(waited < std::time::Duration::from_millis(200), "the read waited {waited:?}, for the device's processor");
}

/// A join, a stop and a state's write each wait for the device's processor behind, which is held for a hundred milliseconds; after
/// each the words are all its, and the picture is the list at once's.
#[test]
fn a_join_a_stop_and_a_state_wait_for_the_device_s_processor_behind() {
    let _ = devices();
    let list = shaded(0x7E57_5CA2, 2, false, false);
    let at_once = {
        let mut m = machine(2, true, 1);
        hand_only(&mut m, &list, 0x0010_0000);
        shadow(&mut m)
    };
    for change in ["a join", "a stop", "a state's write"] {
        let mut m = drained(2, 3);
        let released = let_behind_go_later(&m, 100);
        hand_only(&mut m, &list, 0x0010_0000);
        match change {
            "a join" => m.join_rdp(),
            "a stop" => m.set_threaded_rdp(false),
            _ => drop(m.save_state_vec(false).unwrap()),
        }
        let left = behind(&m);
        released.join().unwrap();
        assert_eq!(left, 0, "{change} returned with the device's processor {left} words behind");
        assert_identical(&at_once, &shadow(&mut m), &format!("after {change}"));
    }
}

/// More loads than the leader keeps, handed over while the device's processor is held for a hundred milliseconds: the leader waits
/// for it rather than overwrite a load it has not replayed, and its picture is the list at once's.
#[test]
fn the_leader_waits_for_the_device_s_processor_when_every_kept_load_is_unread() {
    let _ = devices();
    // One clear, then ten lists' loads and triangles over each other, so that every load's texels can reach the picture.
    let mut list = cleared(2);
    for seed in 0..10u32 {
        list.extend(&textured(0x5151_0000 + seed, 1, false)[cleared(2).len()..]);
    }
    let at_once = {
        let mut m = machine(2, true, 1);
        hand_only(&mut m, &list, 0x0010_0000);
        shadow(&mut m)
    };
    let mut m = drained(2, 3);
    let released = let_behind_go_later(&m, 100);
    hand_only(&mut m, &list, 0x0010_0000);
    released.join().unwrap();
    assert_identical(&at_once, &shadow(&mut m), "more loads than the leader keeps");
}

/// A list longer than the ring, handed over while the device's processor is held: the ring waits for it, so no word it has still to
/// run is overwritten, and its picture is the list at once's.
#[test]
fn the_ring_waits_for_the_device_s_processor_behind() {
    let _ = devices();
    let mut s = 0x0BAD_F11Du32;
    let mut list = cleared(2);
    while list.len() < (1 << 16) + 4096 {
        let (x, y) = (next(&mut s) % (WIDTH - 16), next(&mut s) % (ROWS - 16));
        list.push(fill_color(next(&mut s)));
        list.push(fill_rectangle(x * 4, y * 4, (x + 1 + next(&mut s) % 15) * 4, (y + 1 + next(&mut s) % 15) * 4));
    }
    let at_once = {
        let mut m = machine(2, true, 1);
        hand_only(&mut m, &list, 0x0010_0000);
        shadow(&mut m)
    };
    let mut m = drained(2, 3);
    let released = let_behind_go_later(&m, 200);
    hand_only(&mut m, &list, 0x0010_0000);
    released.join().unwrap();
    assert_identical(&at_once, &shadow(&mut m), "a list longer than the ring");
}

/// The stop-or-go measurement of Mars_Gpu.md §6.5 on MarsRT, by hand with `EMUSEN_MARS_GPU_BENCH=1`: not a test of anything.
#[test]
#[ignore = "manual GPU benchmark; run with EMUSEN_MARS_GPU_BENCH=1"]
fn bench_shading_at_a_multiple_on_the_processor_and_on_the_device() {
    let name = devices().into_iter().next().expect("Vulkan hardware device required");
    for scale in [2usize, 4] {
        let mut gpu = rasteriser(&name, scale);
        for (what, list) in [("72 large", shaded(0x1111_2222, 2, false, false)), ("2000 small", small(0x2222_3333, 2000))] {
            let (mut cpu, mut total) = (Vec::new(), Vec::new());
            for _ in 0..9 {
                let started = std::time::Instant::now();
                on_the_cpu(&list, scale);
                cpu.push(started.elapsed().as_secs_f64() * 1e3);
                let started = std::time::Instant::now();
                on_the_device(&mut gpu, &list, scale);
                total.push(started.elapsed().as_secs_f64() * 1e3);
            }
            let median = |v: &mut Vec<f64>| {
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                v[v.len() / 2]
            };
            eprintln!("{scale}x, {what}: CPU one worker {:.1} ms; device {:.1} ms including the readback of the whole memory", median(&mut cpu), median(&mut total));
        }
    }
}

/// Lists recorded for the device one after another, each ended by a flush or by a scan as the case asks, then read back whole.
fn recorded_in_turn(gpu: &mut GpuRasteriser, lists: &[Vec<u64>], scale: usize, scan_every: usize) -> ((Vec<u8>, Vec<u8>), usize) {
    let mut rdram = vec![0u8; RDRAM_SIZE];
    seed_texture_source(&mut rdram);
    let (mut frame, mut hidden) = (vec![0u8; RDRAM_SIZE * scale * scale], vec![0u8; RDRAM_SIZE / 2 * scale * scale]);
    let mut processor = Rdp::new_scaled(&Rdp::default(), scale as i32);
    processor.shade_on_device(true);
    let mut returned_early = 0;
    for (i, list) in lists.iter().enumerate() {
        {
            let mut memory = RdpMemory::scaled(&mut frame, &mut hidden, &rdram).with_gpu(gpu as *mut GpuRasteriser);
            for &word in list {
                processor.accept(word, &mut memory);
            }
        }
        if scan_every > 0 && i % scan_every == scan_every - 1 {
            gpu.scan_out(&whole_picture(scale as u32));
        } else {
            gpu.flush();
            returned_early += !gpu.last_flush_finished() as usize;
        }
    }
    gpu.read(0, frame.len(), &mut frame, &mut hidden);
    gpu.pictures().scanned(|_| {});
    ((frame, hidden), returned_early)
}

/// A flush returns while the device shades its batch: of twelve heavy batches at four at least one is still out when its flush returns,
/// and the picture is the processor's byte for byte (Mars_Performance.md §42).
#[test]
fn a_flush_returns_while_the_device_shades_and_the_picture_is_the_processor_s() {
    for name in devices() {
        let scale = 4;
        let mut gpu = rasteriser(&name, scale);
        let lists: Vec<Vec<u64>> = (0..12u32).map(|i| if i % 3 == 2 { textured(0x7100 + i, 1, false) } else { shaded(0x6100 + i, 2, false, i % 2 == 1) }).collect();
        let (device, returned_early) = recorded_in_turn(&mut gpu, &lists, scale, 0);
        assert!(returned_early > 0, "on {name} every flush had finished when it returned, so the flush waited for the device");
        assert_identical(&on_the_cpu(&lists.concat(), scale), &device, &format!("twelve batches ahead at {scale}x on {name}"));
        eprintln!("{name}: {returned_early} of 12 flushes returned before the device had shaded them");
    }
}

/// How a step's list ends: a flush, a scan out, or a scan into the raster the device averages.
#[derive(Clone, Copy, Debug)]
enum End {
    Flush,
    Scan,
    Raster,
}

/// Lists recorded one after another, each ended as its step says, then read back whole once the scans have finished.
fn recorded_in_steps(gpu: &mut GpuRasteriser, steps: &[(Vec<u64>, End)], scale: usize) -> (Vec<u8>, Vec<u8>) {
    let mut rdram = vec![0u8; RDRAM_SIZE];
    seed_texture_source(&mut rdram);
    let (mut frame, mut hidden) = (vec![0u8; RDRAM_SIZE * scale * scale], vec![0u8; RDRAM_SIZE / 2 * scale * scale]);
    let mut processor = Rdp::new_scaled(&Rdp::default(), scale as i32);
    processor.shade_on_device(true);
    for (list, end) in steps {
        {
            let mut memory = RdpMemory::scaled(&mut frame, &mut hidden, &rdram).with_gpu(gpu as *mut GpuRasteriser);
            for &word in list {
                processor.accept(word, &mut memory);
            }
        }
        match end {
            End::Flush => gpu.flush(),
            End::Scan => gpu.scan_out(&whole_picture(scale as u32)),
            End::Raster => {
                let (width, height) = (640 * scale, 480 * scale);
                let mut picture = whole_picture(scale as u32);
                (picture.stride, picture.first_column, picture.last_column) = (width as u32, 0, picture.columns as i32);
                gpu.scan_into_raster(width, height, 2, &[], false, &[], true, &picture);
            }
        }
    }
    gpu.read(0, frame.len(), &mut frame, &mut hidden);
    gpu.pictures().scanned(|_| {});
    gpu.pictures().averaged(|_| {});
    (frame, hidden)
}

/// A slot is staged again only once every submission that read it, flushed or sent with a scan, has finished: a heavy list then two small
/// ones, so the slot comes round while the heavy batch is likely still out, which the rasteriser's check fails (Mars_Performance.md §42).
#[test]
fn a_slot_is_staged_again_only_once_the_submissions_that_read_it_have_finished() {
    for name in devices() {
        for scale in [2usize, 4] {
            let mut gpu = rasteriser(&name, scale);
            for (case, ends) in [[End::Scan, End::Flush, End::Flush], [End::Flush, End::Scan, End::Flush], [End::Raster, End::Flush, End::Flush], [End::Flush, End::Raster, End::Flush]].iter().enumerate() {
                gpu.clear();
                let steps: Vec<(Vec<u64>, End)> = (0..4u32)
                    .flat_map(|round| {
                        let seed = 0x8100 + case as u32 * 16 + round;
                        [(shaded(seed, 2, round % 2 == 0, false), ends[0]), (small(seed, 2)[9..].to_vec(), ends[1]), (small(seed + 8, 2)[9..].to_vec(), ends[2])]
                    })
                    .collect();
                let lists: Vec<u64> = steps.iter().flat_map(|(l, _)| l.iter().copied()).collect();
                let device = recorded_in_steps(&mut gpu, &steps, scale);
                assert_identical(&on_the_cpu(&lists, scale), &device, &format!("{ends:?} at {scale}x on {name}"));
            }
        }
    }
}

/// A scan of `FRAMEBUFFER` runs without waiting for later pending draws targeting the disjoint `SECOND` buffer.
#[test]
fn disjoint_device_scan_runs_before_pending_draws_on_another_buffer() {
    let _ = devices();
    let fb_list = shaded(0x7E57_5CA2, 2, false, false);
    let second_list = vec![FILL_CYCLE, color_image(SECOND, 2, WIDTH), scissor(0, 0, WIDTH * 4, ROWS * 4), fill_color(0xF83F_F83F), fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4)];
    let registers = with(vi_registers(2, 0, 320, 0x200, 0x400, 108, 640, 34, 240, 0, 0), DITHER_FILTER | DIVOT_ON, 525);

    let expected = {
        let mut cpu = machine(2, false, 1);
        hand(&mut cpu, &fb_list, 0x0010_0000);
        program(&mut cpu, &registers);
        let mut out = Scanout::default();
        scan(&mut cpu, &mut out, false)
    };

    let mut m = drained(2, 3);
    m.set_deferred(true);
    hand(&mut m, &fb_list, 0x0010_0000);
    m.join_rdp();

    // Hold the device recorder before handing over draws to `SECOND`, then present `FRAMEBUFFER`.
    let release = m.bus.dp.threads.as_ref().unwrap().hold_behind();
    hand_only(&mut m, &second_list, 0x0011_0000);
    assert!(behind(&m) > 0, "recorder already drained SECOND before scan");

    program(&mut m, &registers);
    let mut out = Scanout::default();
    let frame = scan(&mut m, &mut out, true);
    let still_behind = behind(&m);
    release();
    m.join_rdp();

    assert!(still_behind > 0, "disjoint scan waited for SECOND draws (behind={still_behind})");
    assert_same_frame(&expected, &frame, "disjoint FRAMEBUFFER scan while SECOND is pending");
}

/// Averaged device scans skip unchanged repeat frames while remaining bit-exact across border expiry and blank transitions.
#[test]
fn averaged_device_scan_skips_unchanged_repeats_and_matches_cpu_bit_for_bit() {
    let _ = devices();
    let tall = with(vi_registers(2, 1, 320, 0x200, 0x400, 128, 560, 44, 200, 0, 0), DIVOT_ON, 525);
    let short = with(vi_registers(2, 1, 320, 0x200, 0x400, 128, 560, 44, 120, 0, 0), DIVOT_ON, 525);
    let blank = vi_registers(0, 3, 320, 0x200, 0x400, 128, 560, 44, 120, 0, 0);
    let list = shaded(0x5A1E_AA22, 2, false, false);

    for (scale, average) in [(2, 2), (4, 2)] {
        let make = |gpu: bool| {
            let mut m = machine(scale, gpu, if gpu { 3 } else { 1 });
            m.set_deferred(true);
            hand(&mut m, &list, 0x0010_0000);
            let mut out = Scanout::default();
            out.average = average;
            (m, out)
        };
        let (mut cpu, mut cpu_out) = make(false);
        let (mut dev, mut dev_out) = make(true);
        assert!(dev.bus.dp.multiple.can_scan_out());

        let sequence = [&tall, &tall, &tall, &tall, &short, &short, &short, &short, &short, &blank, &tall, &tall, &tall];
        for (step, regs) in sequence.iter().enumerate() {
            program(&mut cpu, regs);
            program(&mut dev, regs);
            let expected = scan(&mut cpu, &mut cpu_out, true);
            let actual = scan(&mut dev, &mut dev_out, true);
            assert_same_frame(&expected, &actual, &format!("{scale}x aa={average} repeat skip step {step}"));
        }
        assert!(dev_out.repeated_scans >= 4, "{scale}x aa={average}: expected skipped repeat scans, got {}", dev_out.repeated_scans);
    }
}

/// GPU scaled scanout falls back to 1x when CPU overwrites the entire framebuffer and resumes scaled GPU on the next RDP draw.
#[test]
fn gpu_scanout_falls_back_on_cpu_framebuffer_and_resumes_on_rdp_draw() {
    let _ = devices();
    let list = shaded(0x3344_5566, 2, false, false);
    let registers = vi_registers(2, 3, WIDTH, 0x200, 0x400, 108, 640, 34, ROWS, 0, 0);
    for average in [1, 2] {
        let mut m = drained(2, 3);
        m.set_deferred(true);
        let mut out = Scanout::default();
        out.average = average;
        hand(&mut m, &list, 0x0010_0000);
        program(&mut m, &registers);
        let first = scan(&mut m, &mut out, true);
        assert_eq!(out.width, if average == 2 { 640 } else { 1280 });
        assert_eq!(out.shown_from_device(), average == 2);

        for off in (0..WIDTH * ROWS * 2).step_by(4) {
            m.bus.write32(FRAMEBUFFER + off, 0x003F_003F);
        }
        let fallback = scan(&mut m, &mut out, true);
        assert_eq!(out.width, 640, "average={average}: CPU framebuffer must fall back to 1x");
        assert!(!out.shown_from_device(), "average={average}: 1x fallback must not show stale device raster");
        let center = (120 * 640 + 320) * 4;
        assert!(fallback[center + 2] > 200 && fallback[center] < 20, "average={average}: 1x fallback must show live CPU blue pixels");

        hand(&mut m, &list, 0x0011_0000);
        let resumed = scan(&mut m, &mut out, true);
        assert_eq!(out.width, if average == 2 { 640 } else { 1280 });
        assert_eq!(out.shown_from_device(), average == 2);
        assert_same_frame(&first, &resumed, &format!("average={average}: resumed GPU frame must match initial RDP frame"));
    }
}

/// Switching depth images mid-frame does not flush the batch and matches the CPU byte for byte.
#[test]
fn depth_image_change_stays_in_one_batch_and_matches_processor() {
    let mut s = 0xD3B7_0001u32;
    let mut list = vec![
        FILL_CYCLE,
        color_image(DEPTH_BUFFER, 2, WIDTH),
        scissor(0, 0, WIDTH * 4, ROWS * 4),
        fill_color(0xFFFC_FFFC),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
        color_image(SECOND, 2, WIDTH),
        fill_color(0x8000_8000),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
        color_image(FRAMEBUFFER, 2, WIDTH),
        fill_color(0x2109_8421),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
    ];
    for i in 0..24 {
        let depth = if i % 2 == 0 { DEPTH_BUFFER } else { SECOND };
        list.push((0x3E << 56) | depth as u64);
        list.push((0x2F << 56) | (1 << 4) | (1 << 5) | (1 << 6) | (1 << 14));
        list.push(combine(&mut s));
        colors(&mut list, &mut s);
        let mut corner = |extent: u32| (next(&mut s) % extent) as f64 + (next(&mut s) & 3) as f64 / 4.0;
        list.extend(triangle([(corner(WIDTH), corner(ROWS)), (corner(WIDTH), corner(ROWS)), (corner(WIDTH), corner(ROWS))], &mut s));
    }
    for name in devices() {
        let mut gpu = rasteriser(&name, 2);
        let cpu = on_the_cpu(&list, 2);
        let device = on_the_device(&mut gpu, &list, 2);
        assert_identical(&cpu, &device, &format!("mid-batch depth_image switch on {name}"));
        assert_eq!(gpu.counters.flushes, 3, "only the three color images should seal passes, not 24 depth_image changes");
    }
}

/// Decoupled recorder handles direct loads, partial palette loads, and render-to-texture hazard loads bit-identically.
#[test]
fn decoupled_recorder_handles_direct_and_hazard_loads_with_partial_tmem() {
    let _ = devices();
    let mut list = textured(0xA1B2_C3D4, 1, false);
    // Small 16-entry palette load into upper TMEM followed by a render-to-texture overwrite and reload.
    list.push((0x35 << 56) | (2 << 51) | (0x100 << 32) | (7 << 24));
    list.push((0x30 << 56) | (7 << 24) | ((15u64 << 2) << 12));
    list.extend([FILL_CYCLE, color_image(TEXTURE_SOURCE, 2, 64), scissor(0, 0, 64 * 4, 32 * 4), fill_color(0x55AA_33CC), fill_rectangle(0, 0, 63 * 4, 31 * 4)]);
    list.extend(textured(0xE5F6_0718, 1, true));
    let expected = {
        let mut m = machine(2, true, 1);
        hand(&mut m, &list, 0x0010_0000);
        shadow(&mut m)
    };
    for workers in [1usize, 4] {
        let mut m = drained(2, workers);
        hand(&mut m, &list, 0x0010_0000);
        assert_identical(&expected, &shadow(&mut m), &format!("decoupled recorder on {workers} workers"));
    }
}

/// Shifting depth_image to an overlapping Z range mid-pass inserts a pass barrier and matches the CPU byte for byte.
#[test]
fn overlapping_shifted_depth_image_mid_pass_matches_processor() {
    let mut s = 0x541F_7D00u32;
    let shifted = DEPTH_BUFFER + 16 * WIDTH * 2;
    let mut list = vec![
        FILL_CYCLE,
        color_image(DEPTH_BUFFER, 2, WIDTH),
        scissor(0, 0, WIDTH * 4, ROWS * 4),
        fill_color(0xFFFC_FFFC),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
        color_image(FRAMEBUFFER, 2, WIDTH),
        fill_color(0x2109_8421),
        fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4),
    ];
    for i in 0..24 {
        let depth = if i % 2 == 0 { DEPTH_BUFFER } else { shifted };
        list.push((0x3E << 56) | depth as u64);
        list.push((0x2F << 56) | (1 << 4) | (1 << 5) | (1 << 6) | (1 << 14));
        list.push(combine(&mut s));
        colors(&mut list, &mut s);
        let mut corner = |extent: u32| (next(&mut s) % extent) as f64 + (next(&mut s) & 3) as f64 / 4.0;
        list.extend(triangle([(corner(WIDTH), corner(ROWS)), (corner(WIDTH), corner(ROWS)), (corner(WIDTH), corner(ROWS))], &mut s));
    }
    for name in devices() {
        for scale in [2usize, 3] {
            let mut gpu = rasteriser(&name, scale);
            let cpu = on_the_cpu(&list, scale);
            let device = on_the_device(&mut gpu, &list, scale);
            assert_identical(&cpu, &device, &format!("overlapping shifted depth_image at {scale}x on {name}"));
            assert!(gpu.counters.flushes > 3, "overlapping shifted depth_image must seal passes ({} flushes)", gpu.counters.flushes);
        }
    }
}

/// Calling snapshot hold/pause while worker 0 is blocked on a full load queue drains cleanly without deadlocking.
#[test]
fn pause_while_kept_loads_full_drains_without_deadlocking() {
    let _ = devices();
    let mut list = cleared(2);
    for seed in 0..10u32 {
        list.extend(&textured(0x5252_0000 + seed, 1, false)[cleared(2).len()..]);
    }
    let at_once = {
        let mut m = machine(2, true, 1);
        hand_only(&mut m, &list, 0x0010_0000);
        shadow(&mut m)
    };
    let mut m = drained(2, 3);
    let released = let_behind_go_later(&m, 100);
    hand_only(&mut m, &list, 0x0010_0000);
    // Give worker 0 time to fill the 1024-slot kept-load queue before pausing for a snapshot.
    std::thread::sleep(std::time::Duration::from_millis(30));
    let snapshot = m.save_state_vec(true).expect("snapshot during full load queue must not deadlock");
    assert!(!snapshot.is_empty());
    released.join().unwrap();
    m.join_rdp();
    assert_identical(&at_once, &shadow(&mut m), "after snapshot pause with full load queue");
}

/// Minimal raw Vulkan 1.2 lender for verifying MarsRT's `DEVICE_PICTURE` without extra crate deps.
mod raw_vk {
    use std::ffi::{CStr, c_char, c_int, c_void};
    use std::ptr::{null, null_mut};

    pub type Gipa = unsafe extern "C" fn(usize, *const c_char) -> Option<unsafe extern "C" fn()>;
    type Gdpa = unsafe extern "C" fn(usize, *const c_char) -> Option<unsafe extern "C" fn()>;

    #[cfg(target_os = "linux")]
    unsafe extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        fn dlclose(handle: *mut c_void) -> c_int;
    }

    #[repr(C)]
    struct AppInfo { s: u32, next: *const c_void, app: *const c_char, app_v: u32, eng: *const c_char, eng_v: u32, api: u32 }
    #[repr(C)]
    struct InstInfo { s: u32, next: *const c_void, flags: u32, app: *const AppInfo, lc: u32, l: *const *const c_char, ec: u32, e: *const *const c_char }
    #[repr(C)]
    struct PhysProps { api: u32, driver: u32, vendor: u32, dev: u32, kind: u32, _rest: [u64; 128] }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct QfProps { flags: u32, count: u32, ts: u32, gran: [u32; 3] }
    #[repr(C)]
    struct QueueInfo { s: u32, next: *const c_void, flags: u32, family: u32, count: u32, prio: *const f32 }
    #[repr(C)]
    struct TlFeat { s: u32, next: *mut c_void, timeline: u32 }
    #[repr(C)]
    struct DevInfo { s: u32, next: *const c_void, flags: u32, qc: u32, q: *const QueueInfo, lc: u32, l: *const *const c_char, ec: u32, e: *const *const c_char, feat: *const c_void }
    #[repr(C)]
    struct PoolInfo { s: u32, next: *const c_void, flags: u32, family: u32 }
    #[repr(C)]
    struct CmdAlloc { s: u32, next: *const c_void, pool: u64, level: u32, count: u32 }
    #[repr(C)]
    struct CmdBegin { s: u32, next: *const c_void, flags: u32, inh: *const c_void }
    #[repr(C)]
    struct FenceInfo { s: u32, next: *const c_void, flags: u32 }
    #[repr(C)]
    struct SemType { s: u32, next: *const c_void, kind: u32, init: u64 }
    #[repr(C)]
    struct SemInfo { s: u32, next: *const c_void, flags: u32 }
    #[repr(C)]
    struct SemSig { s: u32, next: *const c_void, sem: u64, val: u64 }
    #[repr(C)]
    struct BufInfo { s: u32, next: *const c_void, flags: u32, size: u64, usage: u32, mode: u32, qfc: u32, qf: *const u32 }
    #[repr(C)]
    #[derive(Default)]
    struct MemReq { size: u64, align: u64, bits: u32 }
    #[repr(C)]
    struct MemAlloc { s: u32, next: *const c_void, size: u64, idx: u32 }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct MemType { flags: u32, heap: u32 }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct MemHeap { size: u64, flags: u32 }
    #[repr(C)]
    struct MemProps { tc: u32, types: [MemType; 32], hc: u32, heaps: [MemHeap; 16] }
    #[repr(C)]
    struct BufCopy { src: u64, dst: u64, size: u64 }
    #[repr(C)]
    struct Barrier { s: u32, next: *const c_void, src: u32, dst: u32 }
    #[repr(C)]
    struct TlSubmit { s: u32, next: *const c_void, wc: u32, wv: *const u64, sc: u32, sv: *const u64 }
    #[repr(C)]
    struct Submit { s: u32, next: *const c_void, wc: u32, ws: *const u64, wm: *const u32, cc: u32, cb: *const usize, sc: u32, ss: *const u64 }

    unsafe fn inst_fn<T>(gipa: Gipa, inst: usize, name: &CStr) -> T {
        let f = unsafe { gipa(inst, name.as_ptr()) }.unwrap_or_else(|| panic!("missing {name:?}"));
        unsafe { std::mem::transmute_copy(&f) }
    }

    unsafe fn dev_fn<T>(gdpa: Gdpa, dev: usize, name: &CStr) -> T {
        let f = unsafe { gdpa(dev, name.as_ptr()) }.unwrap_or_else(|| panic!("missing {name:?}"));
        unsafe { std::mem::transmute_copy(&f) }
    }

    pub struct TestLender {
        lib: *mut c_void,
        gipa: Gipa,
        gdpa: Gdpa,
        instance: usize,
        physical: usize,
        device: usize,
        api: u32,
        host_family: u32,
        host_queue: usize,
        lent_family: u32,
        lent_index: u32,
        pool: u64,
        cmd: usize,
        fence: u64,
        done: u64,
        released: u64,
        memory: MemProps,
    }

    impl TestLender {
        pub fn new() -> Self {
            unsafe {
                let lib = dlopen(c"libvulkan.so.1".as_ptr(), 1);
                assert!(!lib.is_null(), "libvulkan.so.1 required");
                let raw = dlsym(lib, c"vkGetInstanceProcAddr".as_ptr());
                assert!(!raw.is_null(), "vkGetInstanceProcAddr");
                let gipa: Gipa = std::mem::transmute(raw);
                let create_inst: unsafe extern "C" fn(*const InstInfo, *const c_void, *mut usize) -> i32 = inst_fn(gipa, 0, c"vkCreateInstance");
                let app = AppInfo { s: 0, next: null(), app: null(), app_v: 0, eng: null(), eng_v: 0, api: (1 << 22) | (2 << 12) };
                let ii = InstInfo { s: 1, next: null(), flags: 0, app: &app, lc: 0, l: null(), ec: 0, e: null() };
                let mut instance = 0usize;
                assert_eq!(create_inst(&ii, null(), &mut instance), 0);

                let enum_pd: unsafe extern "C" fn(usize, *mut u32, *mut usize) -> i32 = inst_fn(gipa, instance, c"vkEnumeratePhysicalDevices");
                let get_props: unsafe extern "C" fn(usize, *mut PhysProps) = inst_fn(gipa, instance, c"vkGetPhysicalDeviceProperties");
                let get_qf: unsafe extern "C" fn(usize, *mut u32, *mut QfProps) = inst_fn(gipa, instance, c"vkGetPhysicalDeviceQueueFamilyProperties");
                let get_mem: unsafe extern "C" fn(usize, *mut MemProps) = inst_fn(gipa, instance, c"vkGetPhysicalDeviceMemoryProperties");
                let create_dev: unsafe extern "C" fn(usize, *const DevInfo, *const c_void, *mut usize) -> i32 = inst_fn(gipa, instance, c"vkCreateDevice");
                let gdpa: Gdpa = inst_fn(gipa, instance, c"vkGetDeviceProcAddr");

                let mut n = 0u32;
                assert_eq!(enum_pd(instance, &mut n, null_mut()), 0);
                let mut gpus = vec![0usize; n as usize];
                assert_eq!(enum_pd(instance, &mut n, gpus.as_mut_ptr()), 0);
                gpus.sort_by_key(|&p| {
                    let mut pr: PhysProps = std::mem::zeroed();
                    get_props(p, &mut pr);
                    pr.kind != 2
                });
                let (physical, api, host_family, lent_family, lent_index) = gpus
                    .into_iter()
                    .find_map(|p| {
                        let mut pr: PhysProps = std::mem::zeroed();
                        get_props(p, &mut pr);
                        if (pr.api >> 22) == 1 && ((pr.api >> 12) & 0x3FF) < 2 {
                            return None;
                        }
                        let mut qn = 0u32;
                        get_qf(p, &mut qn, null_mut());
                        let mut qf = vec![QfProps::default(); qn as usize];
                        get_qf(p, &mut qn, qf.as_mut_ptr());
                        let host = qf.iter().position(|q| (q.flags & 3) == 3)?;
                        let (lf, li) = qf
                            .iter()
                            .enumerate()
                            .find(|&(i, q)| i != host && (q.flags & 2) != 0)
                            .map(|(i, _)| (i as u32, 0))
                            .or_else(|| (qf[host].count > 1).then_some((host as u32, 1)))?;
                        Some((p, pr.api, host as u32, lf, li))
                    })
                    .expect("Vulkan 1.2 device with a second compute queue");

                let prio = [1.0f32, 1.0];
                let mut qinfos = vec![QueueInfo { s: 2, next: null(), flags: 0, family: host_family, count: if lent_family == host_family { 2 } else { 1 }, prio: prio.as_ptr() }];
                if lent_family != host_family {
                    qinfos.push(QueueInfo { s: 2, next: null(), flags: 0, family: lent_family, count: 1, prio: prio.as_ptr() });
                }
                let mut tl = TlFeat { s: 1_000_207_000, next: null_mut(), timeline: 1 };
                let di = DevInfo { s: 3, next: (&mut tl as *mut TlFeat).cast(), flags: 0, qc: qinfos.len() as u32, q: qinfos.as_ptr(), lc: 0, l: null(), ec: 0, e: null(), feat: null() };
                let mut device = 0usize;
                assert_eq!(create_dev(physical, &di, null(), &mut device), 0);

                let get_q: unsafe extern "C" fn(usize, u32, u32, *mut usize) = dev_fn(gdpa, device, c"vkGetDeviceQueue");
                let mut host_queue = 0usize;
                get_q(device, host_family, 0, &mut host_queue);
                let create_pool: unsafe extern "C" fn(usize, *const PoolInfo, *const c_void, *mut u64) -> i32 = dev_fn(gdpa, device, c"vkCreateCommandPool");
                let mut pool = 0u64;
                assert_eq!(create_pool(device, &PoolInfo { s: 39, next: null(), flags: 2, family: host_family }, null(), &mut pool), 0);
                let alloc_cb: unsafe extern "C" fn(usize, *const CmdAlloc, *mut usize) -> i32 = dev_fn(gdpa, device, c"vkAllocateCommandBuffers");
                let mut cmd = 0usize;
                assert_eq!(alloc_cb(device, &CmdAlloc { s: 40, next: null(), pool, level: 0, count: 1 }, &mut cmd), 0);
                let create_fence: unsafe extern "C" fn(usize, *const FenceInfo, *const c_void, *mut u64) -> i32 = dev_fn(gdpa, device, c"vkCreateFence");
                let mut fence = 0u64;
                assert_eq!(create_fence(device, &FenceInfo { s: 8, next: null(), flags: 0 }, null(), &mut fence), 0);
                let create_sem: unsafe extern "C" fn(usize, *const SemInfo, *const c_void, *mut u64) -> i32 = dev_fn(gdpa, device, c"vkCreateSemaphore");
                let st = SemType { s: 1_000_207_002, next: null(), kind: 1, init: 0 };
                let mut done = 0u64;
                assert_eq!(create_sem(device, &SemInfo { s: 9, next: (&st as *const SemType).cast(), flags: 0 }, null(), &mut done), 0);
                let mut memory: MemProps = std::mem::zeroed();
                get_mem(physical, &mut memory);
                TestLender { lib, gipa, gdpa, instance, physical, device, api, host_family, host_queue, lent_family, lent_index, pool, cmd, fence, done, released: 0, memory }
            }
        }

        pub fn lend(&self) -> emusen_native::core::DeviceLend {
            emusen_native::core::DeviceLend {
                size: std::mem::size_of::<emusen_native::core::DeviceLend>() as u32,
                api_version: self.api,
                // SAFETY: ABI carries vkGetInstanceProcAddr as an opaque C function pointer.
                get_instance_proc_addr: Some(unsafe { std::mem::transmute::<Gipa, unsafe extern "C" fn()>(self.gipa) }),
                instance: self.instance as u64,
                physical_device: self.physical as u64,
                device: self.device as u64,
                queue_family: self.lent_family,
                queue_index: self.lent_index,
                host_queue_family: self.host_family,
                reserved: 0,
                done: self.done,
            }
        }

        pub fn read(&mut self, df: &emusen_native::core::DeviceFrame, release: bool) -> Vec<u8> {
            unsafe {
                let bytes = (df.height as u64) * (df.stride as u64);
                let create_buf: unsafe extern "C" fn(usize, *const BufInfo, *const c_void, *mut u64) -> i32 = dev_fn(self.gdpa, self.device, c"vkCreateBuffer");
                let get_req: unsafe extern "C" fn(usize, u64, *mut MemReq) = dev_fn(self.gdpa, self.device, c"vkGetBufferMemoryRequirements");
                let alloc_mem: unsafe extern "C" fn(usize, *const MemAlloc, *const c_void, *mut u64) -> i32 = dev_fn(self.gdpa, self.device, c"vkAllocateMemory");
                let bind_mem: unsafe extern "C" fn(usize, u64, u64, u64) -> i32 = dev_fn(self.gdpa, self.device, c"vkBindBufferMemory");
                let map_mem: unsafe extern "C" fn(usize, u64, u64, u64, u32, *mut *mut c_void) -> i32 = dev_fn(self.gdpa, self.device, c"vkMapMemory");
                let unmap_mem: unsafe extern "C" fn(usize, u64) = dev_fn(self.gdpa, self.device, c"vkUnmapMemory");
                let destroy_buf: unsafe extern "C" fn(usize, u64, *const c_void) = dev_fn(self.gdpa, self.device, c"vkDestroyBuffer");
                let free_mem: unsafe extern "C" fn(usize, u64, *const c_void) = dev_fn(self.gdpa, self.device, c"vkFreeMemory");
                let reset_cb: unsafe extern "C" fn(usize, u32) -> i32 = dev_fn(self.gdpa, self.device, c"vkResetCommandBuffer");
                let begin_cb: unsafe extern "C" fn(usize, *const CmdBegin) -> i32 = dev_fn(self.gdpa, self.device, c"vkBeginCommandBuffer");
                let copy_buf: unsafe extern "C" fn(usize, u64, u64, u32, *const BufCopy) = dev_fn(self.gdpa, self.device, c"vkCmdCopyBuffer");
                let barrier: unsafe extern "C" fn(usize, u32, u32, u32, u32, *const Barrier, u32, *const c_void, u32, *const c_void) = dev_fn(self.gdpa, self.device, c"vkCmdPipelineBarrier");
                let end_cb: unsafe extern "C" fn(usize) -> i32 = dev_fn(self.gdpa, self.device, c"vkEndCommandBuffer");
                let submit_q: unsafe extern "C" fn(usize, u32, *const Submit, u64) -> i32 = dev_fn(self.gdpa, self.device, c"vkQueueSubmit");
                let wait_f: unsafe extern "C" fn(usize, u32, *const u64, u32, u64) -> i32 = dev_fn(self.gdpa, self.device, c"vkWaitForFences");
                let reset_f: unsafe extern "C" fn(usize, u32, *const u64) -> i32 = dev_fn(self.gdpa, self.device, c"vkResetFences");

                let mut buf = 0u64;
                assert_eq!(create_buf(self.device, &BufInfo { s: 12, next: null(), flags: 0, size: bytes.max(4), usage: 2, mode: 0, qfc: 0, qf: null() }, null(), &mut buf), 0);
                let mut req = MemReq::default();
                get_req(self.device, buf, &mut req);
                let idx = (0..self.memory.tc).find(|&i| (req.bits & (1 << i)) != 0 && (self.memory.types[i as usize].flags & 6) == 6).expect("host mem");
                let mut mem = 0u64;
                assert_eq!(alloc_mem(self.device, &MemAlloc { s: 5, next: null(), size: req.size, idx }, null(), &mut mem), 0);
                assert_eq!(bind_mem(self.device, buf, mem, 0), 0);
                let mut mapped = null_mut();
                assert_eq!(map_mem(self.device, mem, 0, u64::MAX, 0, &mut mapped), 0);

                assert_eq!(reset_cb(self.cmd, 0), 0);
                assert_eq!(begin_cb(self.cmd, &CmdBegin { s: 42, next: null(), flags: 1, inh: null() }), 0);
                copy_buf(self.cmd, df.buffer, buf, 1, &BufCopy { src: df.offset, dst: 0, size: bytes.max(4) });
                barrier(self.cmd, 0x1000, 0x4000, 0, 1, &Barrier { s: 46, next: null(), src: 0x1000, dst: 0x2000 }, 0, null(), 0, null());
                assert_eq!(end_cb(self.cmd), 0);
                let next_done = df.value.max(self.released);
                let (wv, sv) = ([df.value], [next_done]);
                let tl = TlSubmit { s: 1_000_207_003, next: null(), wc: 1, wv: wv.as_ptr(), sc: u32::from(release), sv: if release { sv.as_ptr() } else { null() } };
                let (ws, wm, cb, ss) = ([df.ready], [0x1000u32], [self.cmd], [self.done]);
                let sub = Submit { s: 4, next: (&tl as *const TlSubmit).cast(), wc: 1, ws: ws.as_ptr(), wm: wm.as_ptr(), cc: 1, cb: cb.as_ptr(), sc: u32::from(release), ss: if release { ss.as_ptr() } else { null() } };
                assert_eq!(submit_q(self.host_queue, 1, &sub, self.fence), 0);
                assert_eq!(wait_f(self.device, 1, &self.fence, 1, 5_000_000_000), 0);
                assert_eq!(reset_f(self.device, 1, &self.fence), 0);
                if release {
                    self.released = next_done;
                }
                let out = std::slice::from_raw_parts(mapped.cast::<u8>(), bytes as usize).to_vec();
                unmap_mem(self.device, mem);
                destroy_buf(self.device, buf, null());
                free_mem(self.device, mem, null());
                out
            }
        }

        pub fn signal_done(&mut self, value: u64) {
            if value <= self.released {
                return;
            }
            unsafe {
                let sig: unsafe extern "C" fn(usize, *const SemSig) -> i32 = dev_fn(self.gdpa, self.device, c"vkSignalSemaphore");
                assert_eq!(sig(self.device, &SemSig { s: 1_000_207_005, next: null(), sem: self.done, val: value }), 0);
            }
            self.released = value;
        }
    }

    impl Drop for TestLender {
        fn drop(&mut self) {
            unsafe {
                let wait_idle: unsafe extern "C" fn(usize) -> i32 = dev_fn(self.gdpa, self.device, c"vkDeviceWaitIdle");
                let destroy_sem: unsafe extern "C" fn(usize, u64, *const c_void) = dev_fn(self.gdpa, self.device, c"vkDestroySemaphore");
                let destroy_fence: unsafe extern "C" fn(usize, u64, *const c_void) = dev_fn(self.gdpa, self.device, c"vkDestroyFence");
                let destroy_pool: unsafe extern "C" fn(usize, u64, *const c_void) = dev_fn(self.gdpa, self.device, c"vkDestroyCommandPool");
                let destroy_dev: unsafe extern "C" fn(usize, *const c_void) = dev_fn(self.gdpa, self.device, c"vkDestroyDevice");
                let destroy_inst: unsafe extern "C" fn(usize, *const c_void) = inst_fn(self.gipa, self.instance, c"vkDestroyInstance");
                let _ = wait_idle(self.device);
                destroy_sem(self.device, self.done, null());
                destroy_fence(self.device, self.fence, null());
                destroy_pool(self.device, self.pool, null());
                destroy_dev(self.device, null());
                destroy_inst(self.instance, null());
                dlclose(self.lib);
            }
        }
    }
}

use raw_vk::TestLender;

fn core_with_settings(settings: &str, device: Option<emusen_native::core::DeviceLend>) -> crate::ffi::Core {
    use emusen_native::core as v1;
    let mut image = vec![0u8; 0x2000];
    image[..4].copy_from_slice(&[0x80, 0x37, 0x12, 0x40]);
    let resolved = v1::exports::resolve(&crate::ffi::v1::schema(), settings.as_bytes(), true, true).unwrap();
    let req = v1::Create { image: &image, settings: resolved, files: Vec::new(), pixel_formats: 1, host_abi_version: 0x1_0009, shared_removable: false, shared_console: false, device };
    let mut core = <crate::ffi::Core as v1::Core>::create(&req).expect("create core");
    let mut s = 0x00C0_FFEEu32;
    for at in (0..0x4000u32).step_by(4) {
        core.machine.bus.write32(TEXTURE_SOURCE + at, (next(&mut s) << 8) | (next(&mut s) & 0xFF));
    }
    core
}

/// Lent-device create, live scale/GPU round-trips, paused readback, and teardown leave zero leaked Vulkan objects.
#[test]
fn lent_device_create_resize_and_drop_has_zero_leaks() {
    use emusen_native::core::Core as V1Core;
    let _ = devices();
    let mut lender = TestLender::new();
    let regs = with(vi_registers(2, 0, WIDTH, 0x200, 0x400, 108, 640, 34, ROWS, 0, 0), DITHER_FILTER | DIVOT_ON, 525);
    let list = shaded(0x1E27_0001, 2, false, false);
    let tally = {
        let mut core = core_with_settings("RenderScale=2\nGpu=true\nThreadedRdp=true\nRdpWorkers=2\nDeferredPresentation=true", Some(lender.lend()));
        assert!(core.machine.bus.dp.multiple.on_device());
        let tally = core.machine.bus.dp.multiple.gpu.as_ref().unwrap().tally();
        hand(&mut core.machine, &list, 0x0010_0000);
        program(&mut core.machine, &regs);
        core.present();
        let df2 = core.frame_device().unwrap().expect("2x device frame");
        assert_eq!((df2.width, df2.height), (1280, 480));
        let px2 = lender.read(&df2, true);

        // Switching scale while paused syncs the prior device frame into `frame()` before the next `present()`.
        let s3 = emusen_native::core::Settings::parse(b"RenderScale=3\n").unwrap();
        core.set_settings(&s3).unwrap();
        assert!(core.machine.bus.dp.multiple.on_device());
        assert!(core.frame_device().unwrap().is_none(), "paused after resize must not return stale device frame");
        assert_eq!(core.frame(), px2.as_slice(), "paused frame() after resize must match prior 2x frame");
        hand(&mut core.machine, &list, 0x0010_0000);
        core.present();
        let df3 = core.frame_device().unwrap().expect("3x device frame");
        assert!(df3.value > df2.value, "timeline value must stay monotonic across live resize");
        assert_eq!((df3.width, df3.height), (1920, 720));
        let px3 = lender.read(&df3, true);
        assert_eq!(px3, core.frame());

        // 2x/3x -> 1x -> 2x parks PictureOut so timeline values stay strictly monotonic.
        let s1 = emusen_native::core::Settings::parse(b"RenderScale=1\n").unwrap();
        core.set_settings(&s1).unwrap();
        assert!(!core.machine.bus.dp.multiple.on_device());
        assert!(core.machine.bus.dp.multiple.parked_lent.is_some());
        assert!(core.frame_device().unwrap().is_none());
        let s2 = emusen_native::core::Settings::parse(b"RenderScale=2\n").unwrap();
        core.set_settings(&s2).unwrap();
        assert!(core.machine.bus.dp.multiple.on_device());
        assert!(core.machine.bus.dp.multiple.parked_lent.is_none());
        hand(&mut core.machine, &list, 0x0010_0000);
        core.present();
        let df_back = core.frame_device().unwrap().expect("2x after 1x device frame");
        assert!(df_back.value > df3.value, "timeline value must stay monotonic across 3x -> 1x -> 2x");
        assert_eq!((df_back.width, df_back.height), (1280, 480));
        let px_back = lender.read(&df_back, true);
        assert_eq!(px_back, core.frame());

        // Gpu=true -> false -> true parks PictureOut so timeline values stay strictly monotonic.
        let gpu_off = emusen_native::core::Settings::parse(b"Gpu=false\n").unwrap();
        core.set_settings(&gpu_off).unwrap();
        assert!(!core.machine.bus.dp.multiple.on_device());
        assert!(core.machine.bus.dp.multiple.parked_lent.is_some());
        assert!(core.frame_device().unwrap().is_none());
        let gpu_on = emusen_native::core::Settings::parse(b"Gpu=true\n").unwrap();
        core.set_settings(&gpu_on).unwrap();
        assert!(core.machine.bus.dp.multiple.on_device());
        assert!(core.machine.bus.dp.multiple.parked_lent.is_none());
        hand(&mut core.machine, &list, 0x0010_0000);
        core.present();
        let df_gpu_back = core.frame_device().unwrap().expect("2x after Gpu=false device frame");
        assert!(df_gpu_back.value > df_back.value, "timeline value must stay monotonic across Gpu=true -> false -> true");
        let px_gpu_back = lender.read(&df_gpu_back, true);

        // `load_state` under `OPTION_SKIP_RENDERING` syncs the prior device frame before forgetting `device_picture`.
        let mut state = vec![0u8; emusen_native::core::StateMachine::state_size(&core)];
        let state_len = emusen_native::core::StateMachine::save_state(&core, &mut state).unwrap();
        core.set_options(emusen_native::core::flags::OPTION_SKIP_RENDERING);
        emusen_native::core::StateMachine::load_state(&mut core, &state[..state_len]).unwrap();
        assert!(core.frame_device().unwrap().is_none());
        assert_eq!(core.frame(), px_gpu_back.as_slice(), "skip_rendering load_state must preserve prior frame()");
        tally
    };
    assert_eq!(tally.count(), 0, "lent GpuRasteriser leaked Vulkan objects on drop");
    lender.signal_done(1000);
    let tally2 = {
        let mut core2 = core_with_settings("RenderScale=2\nGpu=true\nThreadedRdp=false\nDeferredPresentation=false", Some(lender.lend()));
        assert!(core2.machine.bus.dp.multiple.on_device());
        let tally2 = core2.machine.bus.dp.multiple.gpu.as_ref().unwrap().tally();
        let gpu_off = emusen_native::core::Settings::parse(b"Gpu=false\n").unwrap();
        core2.set_settings(&gpu_off).unwrap();
        assert!(core2.machine.bus.dp.multiple.parked_lent.is_some());
        tally2
    };
    assert_eq!(tally2.count(), 0, "parked lent PictureOut leaked Vulkan objects on drop");
}

/// Lent `frame_device` buffer pixels match CPU readback and CPU scaled reference bit-for-bit across scales, AA, and `repeat_rows`.
#[test]
fn lent_device_frame_device_matches_frame_and_cpu_across_modes() {
    use emusen_native::core::Core as V1Core;
    let _ = devices();
    let list = shaded(0xD371_C300, 2, false, false);
    let regs = with(vi_registers(2, 0, WIDTH, 0x200, 0x400, 108, 640, 34, ROWS, 0, 0), DITHER_FILTER | DIVOT_ON, 525);
    for &(scale, aa, expected_w, repeat_rows) in &[(2, "Off", 1280, false), (3, "Off", 1920, false), (2, "2x", 1280, false), (2, "Off", 1280, true), (2, "2x", 1280, true)] {
        for threaded in [false, true] {
            let mut lender = TestLender::new();
            let cfg_cpu = format!("RenderScale={scale}\nAntialiasing={aa}\nGpu=false\nThreadedRdp=false\nDeferredPresentation=false");
            let cfg_gpu = format!("RenderScale={scale}\nAntialiasing={aa}\nGpu=true\nThreadedRdp={threaded}\nRdpWorkers=2\nDeferredPresentation=true");
            let mut reference = core_with_settings(&cfg_cpu, None);
            let mut lent = core_with_settings(&cfg_gpu, Some(lender.lend()));
            reference.scanout.repeat_rows = repeat_rows;
            lent.scanout.repeat_rows = repeat_rows;
            assert!(lent.machine.bus.dp.multiple.on_device());

            hand(&mut reference.machine, &list, 0x0010_0000);
            program(&mut reference.machine, &regs);
            reference.present();
            let expected = reference.frame().to_vec();

            hand(&mut lent.machine, &list, 0x0010_0000);
            program(&mut lent.machine, &regs);
            lent.present();
            let df = lent.frame_device().unwrap().expect("device frame");
            let expected_h = 240 * (expected_w / 640) * if repeat_rows { 2 } else { 1 };
            assert_eq!((df.width, df.height, df.stride), (expected_w, expected_h, expected_w * 4));
            assert_eq!(lent.frame_info().row_repeat, if repeat_rows { 1 } else { 2 });
            let on_dev = lender.read(&df, true);
            assert_same_frame(&expected, &on_dev, &format!("scale={scale} aa={aa} repeat={repeat_rows} threaded={threaded} device vs cpu"));
            assert_same_frame(&expected, lent.frame(), &format!("scale={scale} aa={aa} repeat={repeat_rows} threaded={threaded} frame() vs cpu"));

            // Repeat frame skips shader work while advancing timeline value monotonically with identical pixels.
            lent.present();
            let df_rep = lent.frame_device().unwrap().expect("repeat device frame");
            assert!(df_rep.value > df.value);
            assert!(lent.scanout.repeated_scans >= 1, "scale={scale} aa={aa} repeat={repeat_rows} threaded={threaded}: expected repeat skip");
            let on_dev_rep = lender.read(&df_rep, true);
            assert_same_frame(&expected, &on_dev_rep, &format!("scale={scale} aa={aa} repeat={repeat_rows} threaded={threaded} repeat"));
        }
    }
}

/// Holding one lent `DeviceFrame` across two subsequent presents neither overwrites its slot nor deadlocks.
#[test]
fn lent_device_two_advance_hold_preserves_picture_without_deadlock() {
    use emusen_native::core::Core as V1Core;
    let _ = devices();
    let mut lender = TestLender::new();
    let mut core = core_with_settings("RenderScale=2\nGpu=true\nThreadedRdp=true\nRdpWorkers=2\nDeferredPresentation=true", Some(lender.lend()));
    let regs = vi_registers(2, 3, WIDTH, 0x200, 0x400, 108, 640, 34, ROWS, 0, 0);
    program(&mut core.machine, &regs);
    let solid = |color: u32| vec![FILL_CYCLE, color_image(FRAMEBUFFER, 2, WIDTH), scissor(0, 0, WIDTH * 4, ROWS * 4), fill_color(color), fill_rectangle(0, 0, WIDTH * 4 - 4, ROWS * 4 - 4)];

    hand(&mut core.machine, &solid(0xF801_F801), 0x0010_0000);
    core.present();
    let df0 = core.frame_device().unwrap().expect("frame 0");
    let expected0 = core.frame().to_vec();

    hand(&mut core.machine, &solid(0x07C1_07C1), 0x0010_0000);
    core.present();
    let df1 = core.frame_device().unwrap().expect("frame 1");
    let pic1 = lender.read(&df1, false);
    assert_eq!(pic1, core.frame());
    assert_ne!(pic1, expected0);

    // Frame 2 reuses slot 0 and must return without waiting for `done >= df0.value`.
    hand(&mut core.machine, &solid(0x003F_003F), 0x0010_0000);
    core.present();
    let df2 = core.frame_device().unwrap().expect("frame 2");
    std::thread::sleep(std::time::Duration::from_millis(50));
    let held0 = lender.read(&df0, true);
    assert_eq!(held0, expected0, "held slot 0 was overwritten before done signaled");
    let pic2 = lender.read(&df2, true);
    assert_eq!(pic2, core.frame());
    assert_ne!(pic2, expected0);
    assert_ne!(pic2, pic1);
}

/// Lent `frame_device` returns `None` seamlessly on 1x boot and G5 CPU-written fallback, then resumes on RDP draw.
#[test]
fn lent_device_falls_back_to_host_frame_on_cpu_framebuffer_and_resumes() {
    use emusen_native::core::Core as V1Core;
    let _ = devices();
    let list = shaded(0xFA11_BAC0, 2, false, false);
    let regs = vi_registers(2, 3, WIDTH, 0x200, 0x400, 108, 640, 34, ROWS, 0, 0);
    for aa in ["Off", "2x"] {
        let mut lender = TestLender::new();
        let cfg = format!("RenderScale=2\nAntialiasing={aa}\nGpu=true\nThreadedRdp=true\nRdpWorkers=2\nDeferredPresentation=true");
        let mut core = core_with_settings(&cfg, Some(lender.lend()));
        program(&mut core.machine, &regs);

        // Before the first RDP draw, shown_scale is 1 so frame_device returns None.
        core.present();
        assert!(core.frame_device().unwrap().is_none(), "aa={aa}: before first RDP draw must use host frame");
        assert_eq!(core.frame_info().width, 640);

        hand(&mut core.machine, &list, 0x0010_0000);
        core.present();
        let df1 = core.frame_device().unwrap().expect("scaled RDP device frame");
        assert_eq!(df1.width, 1280);
        let first = lender.read(&df1, true);
        assert_eq!(first, core.frame());

        // CPU overwrites every page of FRAMEBUFFER: G5 triggers 1x host fallback.
        for off in (0..WIDTH * ROWS * 2).step_by(4) {
            core.machine.bus.write32(FRAMEBUFFER + off, 0x003F_003F);
        }
        core.present();
        assert!(core.frame_device().unwrap().is_none(), "aa={aa}: CPU framebuffer must fall back to host frame");
        assert_eq!(core.frame_info().width, 640);
        let fallback = core.frame();
        let center = (120 * 640 + 320) * 4;
        assert!(fallback[center + 2] > 200 && fallback[center] < 20, "aa={aa}: fallback must show live CPU blue pixels");

        // Next RDP draw seamlessly resumes zero-copy device output.
        hand(&mut core.machine, &list, 0x0011_0000);
        core.present();
        let df2 = core.frame_device().unwrap().expect("resumed device frame");
        assert!(df2.value > df1.value);
        assert_eq!(df2.width, 1280);
        let resumed = lender.read(&df2, true);
        assert_same_frame(&first, &resumed, &format!("aa={aa}: resumed device frame vs initial"));
    }
}
}
