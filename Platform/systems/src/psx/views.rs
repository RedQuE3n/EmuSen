//! PlayStation 1 debugger views: 1024x512 15-bit VRAM image decode and GP0 ordering-table inspection.

use crate::debug::{GfxCommandEntry, GfxCommandView, Memory, find};

pub const VRAM_WIDTH: i32 = 1024;
pub const VRAM_HEIGHT: i32 = 512;
pub const VRAM_BYTES: usize = (VRAM_WIDTH * VRAM_HEIGHT * 2) as usize;

fn expand5(c: u16) -> u8 {
    (((c as u32) << 3) | ((c as u32) >> 2)) as u8
}

/// Decodes PlayStation 1024x512 little-endian BGR555 VRAM into packed RGBA8888 pixel rows.
pub fn vram_image(m: &mut dyn Memory) -> Option<(Vec<u8>, i32, i32)> {
    let vram = find(m, "VRAM").filter(|s| s.size >= VRAM_BYTES as i32)?.clone();
    let bytes = m.run(&vram.name, VRAM_BYTES);
    if bytes.len() < VRAM_BYTES {
        return None;
    }
    let mut rgba = vec![0u8; (VRAM_WIDTH as usize) * (VRAM_HEIGHT as usize) * 4];
    for i in 0..(VRAM_WIDTH as usize * VRAM_HEIGHT as usize) {
        let px = u16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]);
        let o = i * 4;
        rgba[o] = expand5(px & 0x1F);
        rgba[o + 1] = expand5((px >> 5) & 0x1F);
        rgba[o + 2] = expand5((px >> 10) & 0x1F);
        rgba[o + 3] = 255;
    }
    Some((rgba, VRAM_WIDTH, VRAM_HEIGHT))
}

fn gp0_info(op: u8) -> Option<(&'static str, usize)> {
    Some(match op {
        0x00 => ("NOP", 1),
        0x01 => ("CLEAR_CACHE", 1),
        0x02 => ("FILL_RECT", 3),
        0x1F => ("IRQ1", 1),
        0x20..=0x3F => {
            let quad = (op & 0x08) != 0;
            let tex = (op & 0x04) != 0;
            let gouraud = (op & 0x10) != 0;
            let verts = if quad { 4 } else { 3 };
            let words = 1 + verts + (if tex { verts } else { 0 }) + (if gouraud { verts - 1 } else { 0 });
            (if quad { "QUAD" } else { "TRI" }, words)
        }
        0x40..=0x5F if (op & 0x08) == 0 => {
            let gouraud = (op & 0x10) != 0;
            ("LINE", if gouraud { 4 } else { 3 })
        }
        0x60..=0x7F => {
            let tex = (op & 0x04) != 0;
            let var_size = (op & 0x18) == 0;
            ("SPRITE_RECT", 2 + usize::from(tex) + usize::from(var_size))
        }
        0x80..=0x9F => ("VRAM_COPY", 4),
        0xE1 => ("DRAW_MODE", 1),
        0xE2 => ("TEX_WINDOW", 1),
        0xE3 => ("DRAW_AREA_TL", 1),
        0xE4 => ("DRAW_AREA_BR", 1),
        0xE5 => ("DRAW_OFFSET", 1),
        0xE6 => ("MASK_BIT", 1),
        _ => return None,
    })
}

fn read_u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

fn format_gp0_details(op: u8, tag: u32, w0: u32, next_w: Option<u32>) -> String {
    let next = tag & 0x00FF_FFFF;
    let rgb = w0 & 0x00FF_FFFF;
    match op {
        0x20..=0x7F => match next_w {
            Some(xy) => format!("rgb=0x{rgb:06X} xy=({},{}) next=0x{next:06X}", (xy & 0xFFFF) as i16, (xy >> 16) as i16),
            None => format!("rgb=0x{rgb:06X} next=0x{next:06X}"),
        },
        0xE1..=0xE6 => format!("val=0x{rgb:06X} next=0x{next:06X}"),
        _ => format!("arg=0x{rgb:06X} next=0x{next:06X}"),
    }
}

fn walk_ot_chain(bytes: &[u8], space: &str, start: usize, min_addr: usize) -> Vec<GfxCommandEntry> {
    let mut entries = Vec::new();
    let mut cur = start;
    let mut hops = 0usize;
    while cur + 4 <= bytes.len() && hops < 64 {
        let tag = read_u32_le(bytes, cur);
        let count = (tag >> 24) as usize;
        let next = (tag & 0x00FF_FFFF) as usize;
        if count > 0 && cur + 4 + count * 4 <= bytes.len() {
            let w0 = read_u32_le(bytes, cur + 4);
            let op = (w0 >> 24) as u8;
            if let Some((name, expected)) = gp0_info(op) {
                if expected == count {
                    let xy = (count >= 2).then(|| read_u32_le(bytes, cur + 8));
                    entries.push(GfxCommandEntry {
                        index: entries.len() as u32,
                        addr: cur as u32,
                        space: space.to_string(),
                        opcode: format!("0x{op:02X}"),
                        name: name.to_string(),
                        details: format_gp0_details(op, tag, w0, xy),
                    });
                }
            }
        }
        if next == 0x00FF_FFFF || next == cur || next < min_addr || (next & 3) != 0 || next + 4 > bytes.len() {
            break;
        }
        cur = next;
        hops += 1;
    }
    entries
}

/// Scans PlayStation RAM for Ordering Table GP0 command packets.
pub fn gp0_commands(m: &mut dyn Memory) -> Option<GfxCommandView> {
    let ram = find(m, "RAM").filter(|s| s.size >= 16)?.clone();
    let scan_len = (ram.size as usize).min(0x0020_0000);
    let bytes = m.run(&ram.name, scan_len);
    let min_addr = if scan_len > 0x0002_0000 { 0x0001_0000 } else { 0 };
    let mut best = Vec::new();
    let mut off = min_addr;
    while off + 8 <= bytes.len() {
        let tag = read_u32_le(&bytes, off);
        let count = (tag >> 24) as usize;
        let next = (tag & 0x00FF_FFFF) as usize;
        if count > 0 && count <= 16 && off + 4 + count * 4 <= bytes.len() && (next == 0x00FF_FFFF || (next >= min_addr && (next & 3) == 0 && next < bytes.len())) {
            let w0 = read_u32_le(&bytes, off + 4);
            let op = (w0 >> 24) as u8;
            if gp0_info(op).is_some_and(|(_, expected)| expected == count) {
                let chain = walk_ot_chain(&bytes, &ram.name, off, min_addr);
                if chain.len() > best.len() {
                    best = chain;
                    if best.len() >= 16 {
                        break;
                    }
                }
            }
        }
        off += 4;
    }
    let summary = format!("{} GP0 ordering-table packet(s) in {}", best.len(), ram.name);
    Some(GfxCommandView { view: "ps1_gp0_ot".into(), title: "PS1 GP0 Ordering Table".into(), summary, entries: best })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::debug::Space;

    struct Mem(Vec<Space>, Vec<Vec<u8>>);
    impl Memory for Mem {
        fn spaces(&self) -> &[Space] {
            &self.0
        }
        fn read(&mut self, space: &str, address: i32) -> u8 {
            let i = self.0.iter().position(|s| s.name == space).unwrap();
            self.1[i].get(address as usize).copied().unwrap_or(0)
        }
    }

    #[test]
    fn decodes_ps1_vram_and_gp0_ordering_table() {
        let mut vram = vec![0u8; VRAM_BYTES];
        vram[0..2].copy_from_slice(&0x001Fu16.to_le_bytes());
        vram[2..4].copy_from_slice(&0x03E0u16.to_le_bytes());
        let mut ram = vec![0u8; 256];
        // Node 0 at 0x00 -> 3-word flat triangle, next = 0x20.
        ram[0..4].copy_from_slice(&(0x0400_0020u32).to_le_bytes());
        ram[4..8].copy_from_slice(&0x20FF_0080u32.to_le_bytes());
        ram[8..12].copy_from_slice(&0x0020_0010u32.to_le_bytes());
        // Node 1 at 0x20 -> 1-word DrawMode, end = 0xFFFFFF.
        ram[0x20..0x24].copy_from_slice(&(0x01FF_FFFFu32).to_le_bytes());
        ram[0x24..0x28].copy_from_slice(&0xE100_040Au32.to_le_bytes());
        let mut m = Mem(
            vec![
                Space { name: "VRAM".into(), size: VRAM_BYTES as i32, side_effects: false },
                Space { name: "RAM".into(), size: 256, side_effects: false },
            ],
            vec![vram, ram],
        );
        let (rgba, w, h) = vram_image(&mut m).unwrap();
        assert_eq!((w, h), (1024, 512));
        assert_eq!(&rgba[0..8], &[255, 0, 0, 255, 0, 255, 0, 255]);
        let ot = gp0_commands(&mut m).unwrap();
        assert_eq!(ot.entries.len(), 2);
        assert_eq!((ot.entries[0].opcode.as_str(), ot.entries[0].name.as_str()), ("0x20", "TRI"));
        assert_eq!((ot.entries[1].opcode.as_str(), ot.entries[1].name.as_str()), ("0xE1", "DRAW_MODE"));
    }
}
