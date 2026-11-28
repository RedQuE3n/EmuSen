//! The N64's debugger views, decoded from the spaces, registers and units any engine of the console publishes: each
//! space's code listed by the processor that runs it, the physical map a processor's address lands in, and the summary's
//! lines. Moved from MarsRT's shim (`MarsRtDebugTarget`, `MarsDebugSpaces`), which they match (EmuSen_Backend.md §18.7,
//! §18.10).

use super::disasm::{decode, decode_rsp};
use crate::debug::{GfxCommandEntry, GfxCommandView, Memory, Reference, find, register};

/// One listed instruction: its address, its four bytes, mnemonic, operands and the address it names.
pub struct Listed {
    pub address: u32,
    pub bytes: [u8; 4],
    pub mnemonic: String,
    pub operands: String,
    pub reference: Option<(Reference, u32)>,
}

/// One word of a space, decoded by the processor that runs code there, at the address that processor sees it at: the signal
/// processor for IMEM and DMEM, the VR4300 for RDRAM (through KSEG0), the ROM (through KSEG1's cartridge window), PIF RAM
/// and its own view.
pub fn decode_in(space: &str, word: u32, at: u32) -> (String, String, Option<(Reference, u32)>) {
    let is = |name: &str| space.eq_ignore_ascii_case(&name);
    if is("IMEM") || is("DMEM") {
        decode_rsp(word, at & 0xFFC)
    } else if is("RDRAM") {
        decode(word, 0x8000_0000 | at)
    } else if is("ROM") {
        decode(word, 0xB000_0000u32.wrapping_add(at))
    } else if is("PIFRAM") {
        decode(word, 0xBFC0_07C0u32.wrapping_add(at))
    } else {
        decode(word, at)
    }
}

/// `count` words of `space` from `address` rounded down to a word, each read big-endian and decoded where it lies.
pub fn disassemble(m: &mut dyn Memory, space: &str, address: i32, count: i32) -> Vec<Listed> {
    let start = address & !3;
    let addresses: Vec<i32> = (0..count.max(0)).flat_map(|i| (0..4).map(move |b| start.wrapping_add(4 * i + b))).collect();
    let bytes = m.batch(space, &addresses);
    bytes
        .chunks_exact(4)
        .enumerate()
        .map(|(i, b)| {
            let at = start.wrapping_add(4 * i as i32) as u32;
            let (mnemonic, operands, reference) = decode_in(space, u32::from_be_bytes([b[0], b[1], b[2], b[3]]), at);
            Listed { address: at, bytes: [b[0], b[1], b[2], b[3]], mnemonic, operands, reference }
        })
        .collect()
}

/// Which memory a physical address names, given the RDRAM installed, or the register block it falls in, which is not
/// addressable: the name, the offset and whether a space of that name holds it (`Mars_Memory.md` §2).
pub fn physical(physical: u32, rdram_length: i64) -> (&'static str, i32, bool) {
    const RDRAM_REGISTERS: u32 = 0x03F0_0000;
    const SP_DMEM: u32 = 0x0400_0000;
    const SP_REGISTERS: u32 = 0x0404_0000;
    const SP_MEM_SIZE: u32 = 0x1000;
    const CART_DOMAIN2_ADDRESS1: u32 = 0x0500_0000;
    const CART_DOMAIN2_ADDRESS2: u32 = 0x0800_0000;
    const CART_DOMAIN1_ADDRESS2: u32 = 0x1000_0000;
    const PIF_ROM: u32 = 0x1FC0_0000;
    const PIF_RAM: u32 = 0x1FC0_07C0;
    const PIF_RAM_SIZE: u32 = 64;
    if (physical as i64) < rdram_length {
        return ("RDRAM", physical as i32, true);
    }
    if physical < RDRAM_REGISTERS {
        return ("RDRAM (not installed)", physical as i32, false);
    }
    if physical < SP_DMEM {
        return ("RDRAM registers", (physical - RDRAM_REGISTERS) as i32, false);
    }
    if physical < SP_REGISTERS {
        let local = (physical - SP_DMEM) % (2 * SP_MEM_SIZE);
        return if local < SP_MEM_SIZE { ("DMEM", local as i32, true) } else { ("IMEM", (local - SP_MEM_SIZE) as i32, true) };
    }
    if physical < CART_DOMAIN2_ADDRESS1 {
        return ("interface registers", physical as i32, false);
    }
    if physical < CART_DOMAIN2_ADDRESS2 {
        return ("64DD", physical as i32, false);
    }
    if physical < CART_DOMAIN1_ADDRESS2 {
        return ("save chip", (physical - CART_DOMAIN2_ADDRESS2) as i32, false);
    }
    if (PIF_RAM..PIF_RAM + PIF_RAM_SIZE).contains(&physical) {
        return ("PIFRAM", (physical - PIF_RAM) as i32, true);
    }
    if physical < PIF_ROM {
        return ("ROM", (physical - CART_DOMAIN1_ADDRESS2) as i32, true);
    }
    ("PIF ROM", (physical - PIF_ROM) as i32, false)
}

/// The physical map read with the size of the engine's RDRAM space.
pub fn physical_in(m: &dyn Memory, address: u32) -> (&'static str, i32, bool) {
    physical(address, find(m, "RDRAM").map_or(0, |s| s.size as i64))
}

/// The summary's lines the console gives: the VR4300's PC, SP and RA, and the VI's origin, width and sync from the
/// engine's `video` unit named VI, where it lists one; none without the processor's three registers.
pub fn summary(registers: &[(String, u64)], vi: Option<&[(String, u64)]>) -> Option<String> {
    let (pc, sp, ra) = (register(registers, "PC")?, register(registers, "sp")?, register(registers, "ra")?);
    let mut text = format!("CPU  PC={pc:016X} SP={sp:016X} RA={ra:016X}");
    if let Some(vi) = vi
        && let (Some(origin), Some(width), Some(sync)) = (register(vi, "ORIGIN"), register(vi, "WIDTH"), register(vi, "V_SYNC"))
    {
        text.push_str(&format!("\nVI   ORIGIN={:08X} WIDTH={} V_SYNC={}", origin as u32, width as u32, sync as u32));
    }
    Some(text)
}

fn expand5(c: u16) -> u8 {
    (((c as u32) << 3) | ((c as u32) >> 2)) as u8
}

fn rdp_opcode_info(op: u8) -> Option<(&'static str, usize)> {
    Some(match op {
        0xC8..=0xCF => ("TRIANGLE", 4),
        0xE4 => ("TEX_RECT", 2),
        0xE5 => ("TEX_RECT_FLIP", 2),
        0xE6 => ("SYNC_LOAD", 1),
        0xE7 => ("SYNC_PIPE", 1),
        0xE8 => ("SYNC_TILE", 1),
        0xE9 => ("SYNC_FULL", 1),
        0xEA => ("SET_KEY_GB", 1),
        0xEB => ("SET_KEY_R", 1),
        0xEC => ("SET_CONVERT", 1),
        0xED => ("SET_SCISSOR", 1),
        0xEE => ("SET_PRIM_DEPTH", 1),
        0xEF => ("SET_OTHER_MODES", 1),
        0xF0 => ("LOAD_TLUT", 1),
        0xF2 => ("SET_TILE_SIZE", 1),
        0xF3 => ("LOAD_BLOCK", 1),
        0xF4 => ("LOAD_TILE", 1),
        0xF5 => ("SET_TILE", 1),
        0xF6 => ("FILL_RECT", 1),
        0xF7 => ("SET_FILL_COLOR", 1),
        0xF8 => ("SET_FOG_COLOR", 1),
        0xF9 => ("SET_BLEND_COLOR", 1),
        0xFA => ("SET_PRIM_COLOR", 1),
        0xFB => ("SET_ENV_COLOR", 1),
        0xFC => ("SET_COMBINE", 1),
        0xFD => ("SET_TEX_IMAGE", 1),
        0xFE => ("SET_Z_IMAGE", 1),
        0xFF => ("SET_COLOR_IMAGE", 1),
        _ => return None,
    })
}

fn rdp_details(op: u8, w0: u32, w1: u32) -> String {
    match op {
        0xFD | 0xFE | 0xFF => {
            let fmt = (w0 >> 21) & 7;
            let siz = (w0 >> 19) & 3;
            let width = (w0 & 0x3FF) + 1;
            let addr = w1 & 0x00FF_FFFF;
            format!("fmt={fmt} siz={siz} width={width} addr=0x{addr:06X}")
        }
        0xED => {
            let ulx = (w0 >> 14) & 0x3FF;
            let uly = (w0 >> 2) & 0x3FF;
            let lrx = (w1 >> 14) & 0x3FF;
            let lry = (w1 >> 2) & 0x3FF;
            format!("({ulx},{uly})..({lrx},{lry})")
        }
        0xF6 => {
            let lrx = (w0 >> 14) & 0x3FF;
            let lry = (w0 >> 2) & 0x3FF;
            let ulx = (w1 >> 14) & 0x3FF;
            let uly = (w1 >> 2) & 0x3FF;
            format!("({ulx},{uly})..({lrx},{lry})")
        }
        0xF5 => format!("fmt={} siz={} line={} tmem=0x{:03X} tile={}", (w0 >> 21) & 7, (w0 >> 19) & 3, (w0 >> 9) & 0x1FF, w0 & 0x1FF, (w1 >> 24) & 7),
        0xF7 => format!("color=0x{w1:08X}"),
        _ => format!("w0=0x{w0:08X} w1=0x{w1:08X}"),
    }
}

fn scan_rdp_slice(bytes: &[u8], space: &str, base_addr: u32, out: &mut Vec<GfxCommandEntry>) {
    let mut off = 0usize;
    while off + 8 <= bytes.len() && out.len() < 64 {
        let w0 = u32::from_be_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
        let w1 = u32::from_be_bytes([bytes[off + 4], bytes[off + 5], bytes[off + 6], bytes[off + 7]]);
        let op = (w0 >> 24) as u8;
        if let Some((name, words)) = rdp_opcode_info(op) {
            let next_off = off + words * 8;
            let neighbor_ok = if out.is_empty() {
                next_off + 8 <= bytes.len() && {
                    let nw = u32::from_be_bytes([bytes[next_off], bytes[next_off + 1], bytes[next_off + 2], bytes[next_off + 3]]);
                    rdp_opcode_info((nw >> 24) as u8).is_some()
                }
            } else {
                true
            };
            if neighbor_ok {
                out.push(GfxCommandEntry {
                    index: out.len() as u32,
                    addr: base_addr.wrapping_add(off as u32),
                    space: space.to_string(),
                    opcode: format!("0x{op:02X}"),
                    name: name.to_string(),
                    details: rdp_details(op, w0, w1),
                });
                off = next_off;
                continue;
            }
        }
        off += 8;
    }
}

/// Decodes N64 RDP commands from DMEM OSTask / RDRAM FIFO buffers.
pub fn rdp_commands(m: &mut dyn Memory) -> Option<GfxCommandView> {
    let rdram = find(m, "RDRAM").cloned();
    let dmem = find(m, "DMEM").cloned();
    if rdram.is_none() && dmem.is_none() {
        return None;
    }
    let mut entries = Vec::new();
    if let Some(dmem_sp) = dmem.as_ref().filter(|s| s.size >= 0x1000) {
        let buf = m.run(&dmem_sp.name, 0x1000);
        let task_type = u32::from_be_bytes([buf[0xFC0], buf[0xFC1], buf[0xFC2], buf[0xFC3]]);
        let out_ptr = u32::from_be_bytes([buf[0xFE8], buf[0xFE9], buf[0xFEA], buf[0xFEB]]) & 0x00FF_FFFF;
        if task_type == 1 && out_ptr != 0 {
            if let Some(rd_sp) = rdram.as_ref().filter(|s| (out_ptr as i32) < s.size) {
                let len = ((rd_sp.size - out_ptr as i32) as usize).min(4096);
                let addrs: Vec<i32> = (0..len as i32).map(|i| out_ptr as i32 + i).collect();
                let slice = m.batch(&rd_sp.name, &addrs);
                scan_rdp_slice(&slice, &rd_sp.name, out_ptr, &mut entries);
            }
        }
        if entries.is_empty() {
            scan_rdp_slice(&buf, &dmem_sp.name, 0, &mut entries);
        }
    }
    if entries.is_empty() {
        if let Some(rd_sp) = rdram.as_ref().filter(|s| s.size >= 16) {
            let len = (rd_sp.size as usize).min(65536);
            let slice = m.run(&rd_sp.name, len);
            scan_rdp_slice(&slice, &rd_sp.name, 0, &mut entries);
        }
    }
    let summary = format!("{} RDP command(s) decoded", entries.len());
    Some(GfxCommandView { view: "n64_rdp".into(), title: "N64 RDP Command Stream".into(), summary, entries })
}

/// Decodes N64 TMEM (or active texture source) into a 64x32 RGBA8888 preview image.
pub fn tmem_image(m: &mut dyn Memory) -> Option<(Vec<u8>, i32, i32)> {
    const W: usize = 64;
    const H: usize = 32;
    let bytes = if let Some(tmem) = find(m, "TMEM").filter(|s| s.size >= 4096).cloned() {
        m.run(&tmem.name, 4096)
    } else if let Some(rdram) = find(m, "RDRAM").filter(|s| s.size >= 4096).cloned() {
        let mut tex_addr = 0u32;
        if let Some(cmd) = rdp_commands(m) {
            if let Some(found) = cmd.entries.iter().rev().find(|e| e.opcode == "0xFD") {
                if let Some(hex) = found.details.split("addr=0x").nth(1) {
                    tex_addr = u32::from_str_radix(hex.trim(), 16).unwrap_or(0);
                }
            }
        }
        let start = if (tex_addr as i32) + 4096 <= rdram.size { tex_addr as i32 } else { 0 };
        let addrs: Vec<i32> = (0..4096).map(|i| start + i).collect();
        m.batch(&rdram.name, &addrs)
    } else if let Some(dmem) = find(m, "DMEM").filter(|s| s.size >= 4096).cloned() {
        m.run(&dmem.name, 4096)
    } else {
        return None;
    };
    let mut rgba = vec![0u8; W * H * 4];
    for i in 0..(W * H) {
        let w = u16::from_be_bytes([bytes[i * 2], bytes[i * 2 + 1]]);
        let o = i * 4;
        rgba[o] = expand5((w >> 11) & 0x1F);
        rgba[o + 1] = expand5((w >> 6) & 0x1F);
        rgba[o + 2] = expand5((w >> 1) & 0x1F);
        rgba[o + 3] = 255;
    }
    Some((rgba, W as i32, H as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_space_is_listed_by_its_own_processor_at_its_own_address() {
        assert_eq!(decode_in("rdram", 0x1000_FFFF, 0x40).1, "0x80000040");
        assert_eq!(decode_in("IMEM", 0x1000_FFFF, 0x1040).1, "0x040");
        assert_eq!(decode_in("ROM", 0x0800_0000, 0x10).1, "0xB0000000");
        assert_eq!(decode_in("CPU", 0x1000_FFFF, 0xA400_0040).1, "0xA4000040");
    }

    #[test]
    fn the_physical_map_names_memories_and_register_blocks() {
        assert_eq!(physical(0x100, 8 << 20), ("RDRAM", 0x100, true));
        assert_eq!(physical(0x0050_0000, 4 << 20), ("RDRAM (not installed)", 0x0050_0000, false));
        assert_eq!(physical(0x0400_1010, 4 << 20), ("IMEM", 0x10, true));
        assert_eq!(physical(0x1FC0_07C4, 4 << 20), ("PIFRAM", 4, true));
        assert_eq!(physical(0x1000_0040, 4 << 20), ("ROM", 0x40, true));
        assert_eq!(physical(0x1FC0_0000, 4 << 20), ("PIF ROM", 0, false));
    }

    #[test]
    fn the_summary_reads_the_vi_from_its_unit() {
        let registers = vec![("PC".to_string(), 0xFFFF_FFFF_A400_0040u64), ("sp".into(), 0xA400_1FF0), ("ra".into(), 0x10)];
        let vi = vec![("ORIGIN".to_string(), 0x0010_0000u64), ("WIDTH".into(), 640), ("V_SYNC".into(), 525)];
        assert_eq!(
            summary(&registers, Some(&vi)).unwrap(),
            "CPU  PC=FFFFFFFFA4000040 SP=00000000A4001FF0 RA=0000000000000010\nVI   ORIGIN=00100000 WIDTH=640 V_SYNC=525"
        );
        assert_eq!(summary(&registers, None).unwrap(), "CPU  PC=FFFFFFFFA4000040 SP=00000000A4001FF0 RA=0000000000000010");
        assert_eq!(summary(&registers[..2], Some(&vi)), None);
    }
}
