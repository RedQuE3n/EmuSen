//! The debugger's frame: the machine's loop with the shared hooks asked before each S-CPU step, calls and stores
//! noted after it, and the SPC700 and the cartridge's processor caught up after every S-CPU instruction so that
//! their probes see each step. A frame that meets a table stops with its reasons and stays open. Nothing here runs
//! in a plain frame. See VenusRT_Native.md §36.

use std::collections::VecDeque;

use emusen_native::core::{HwEvent, RasterPos, TraceRecord, UNIT_FIRST_ID, Unit, status};
use emusen_native::debug::{cdl, cdl_cfg, cdl_write, disasm, hw_event, hw_events, kind, raster, run, stop, trace_cfg, trace_rec};

use crate::bus::BusObs;
use crate::machine::Machine;
use crate::probe::Probe;

/// The cartridge's processor, the debugger's processor 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    Sa1,
    Gsu,
    Dsp,
}

pub const UNIT_PPU: u32 = UNIT_FIRST_ID;
pub const UNIT_APU: u32 = UNIT_FIRST_ID + 1;
pub const UNIT_DMA: u32 = UNIT_FIRST_ID + 2;
pub const UNIT_CPU_IO: u32 = UNIT_FIRST_ID + 3;

/// PPU unit register descriptors matching `Platform/systems/src/snes/views.rs` and ABI v1.20 §4.2.
pub const PPU_UNIT_REGS: [(&str, u32); 51] = [
    ("INIDISP", 8), ("OBSEL", 8), ("BGMODE", 8), ("MOSAIC", 8),
    ("BG1SC", 8), ("BG2SC", 8), ("BG3SC", 8), ("BG4SC", 8),
    ("BG12NBA", 8), ("BG34NBA", 8),
    ("BG1HOFS", 16), ("BG1VOFS", 16), ("BG2HOFS", 16), ("BG2VOFS", 16),
    ("BG3HOFS", 16), ("BG3VOFS", 16), ("BG4HOFS", 16), ("BG4VOFS", 16),
    ("VMAIN", 8), ("VMADD", 16), ("M7SEL", 8),
    ("M7A", 16), ("M7B", 16), ("M7C", 16), ("M7D", 16), ("M7X", 16), ("M7Y", 16),
    ("CGADD", 8),
    ("W12SEL", 8), ("W34SEL", 8), ("WOBJSEL", 8),
    ("WH0", 8), ("WH1", 8), ("WH2", 8), ("WH3", 8), ("WBGLOG", 8), ("WOBJLOG", 8),
    ("TM", 8), ("TS", 8), ("TMW", 8), ("TSW", 8),
    ("CGWSEL", 8), ("CGADSUB", 8), ("COLDATA", 8), ("SETINI", 8), ("OAMADD", 16),
    ("STAT77", 8), ("STAT78", 8), ("Scanline", 16), ("Dot", 16), ("Field", 1),
];

pub const APU_UNIT_REGS: [(&str, u32); 33] = [
    ("TEST", 8), ("CONTROL", 8), ("DSPADDR", 8), ("DSPDATA", 8),
    ("CPUIO0", 8), ("CPUIO1", 8), ("CPUIO2", 8), ("CPUIO3", 8),
    ("APUIO0", 8), ("APUIO1", 8), ("APUIO2", 8), ("APUIO3", 8),
    ("T0TARGET", 8), ("T1TARGET", 8), ("T2TARGET", 8),
    ("T0OUT", 4), ("T1OUT", 4), ("T2OUT", 4),
    ("MVOLL", 8), ("MVOLR", 8), ("EVOLL", 8), ("EVOLR", 8),
    ("KON", 8), ("KOFF", 8), ("FLG", 8), ("ENDX", 8),
    ("EFB", 8), ("PMON", 8), ("NON", 8), ("EON", 8), ("DIR", 8), ("ESA", 8), ("EDL", 8),
];

pub const DMA_UNIT_REGS: [(&str, u32); 43] = [
    ("MDMAEN", 8), ("HDMAEN", 8), ("HDMAActive", 8),
    ("DMAP0", 8), ("DMAP1", 8), ("DMAP2", 8), ("DMAP3", 8), ("DMAP4", 8), ("DMAP5", 8), ("DMAP6", 8), ("DMAP7", 8),
    ("BBAD0", 8), ("BBAD1", 8), ("BBAD2", 8), ("BBAD3", 8), ("BBAD4", 8), ("BBAD5", 8), ("BBAD6", 8), ("BBAD7", 8),
    ("A1T0", 24), ("A1T1", 24), ("A1T2", 24), ("A1T3", 24), ("A1T4", 24), ("A1T5", 24), ("A1T6", 24), ("A1T7", 24),
    ("DAS0", 16), ("DAS1", 16), ("DAS2", 16), ("DAS3", 16), ("DAS4", 16), ("DAS5", 16), ("DAS6", 16), ("DAS7", 16),
    ("NTRL0", 8), ("NTRL1", 8), ("NTRL2", 8), ("NTRL3", 8), ("NTRL4", 8), ("NTRL5", 8), ("NTRL6", 8), ("NTRL7", 8),
];

pub const CPU_IO_UNIT_REGS: [(&str, u32); 13] = [
    ("NMITIMEN", 8), ("WRIO", 8), ("HTIME", 9), ("VTIME", 9), ("MEMSEL", 8),
    ("RDNMI", 8), ("TIMEUP", 8), ("HVBJOY", 8), ("RDDIV", 16), ("RDMPY", 16),
    ("WMADD", 17), ("JOY1", 16), ("JOY2", 16),
];

/// Persistent v1.20 debugger configuration and buffers kept across reset and state_load.
#[derive(Clone, Debug)]
pub struct DebugV120 {
    pub trace_mask: u32,
    pub trace_flags: u32,
    pub trace_queue: VecDeque<TraceRecord>,
    pub event_categories: u32,
    pub stop_scanline: i32,
    pub stop_dot: i32,
    pub last_events: Vec<HwEvent>,
    pub current_events: Vec<HwEvent>,
    pub cdl_armed: [bool; 8],
    pub cdl_maps: [Vec<u8>; 8],
    pub phase_ns: i64,
}

impl Default for DebugV120 {
    fn default() -> Self {
        Self {
            trace_mask: 0,
            trace_flags: 0,
            trace_queue: VecDeque::new(),
            event_categories: 0,
            stop_scanline: raster::NONE,
            stop_dot: raster::NONE,
            last_events: Vec::new(),
            current_events: Vec::new(),
            cdl_armed: [false; 8],
            cdl_maps: Default::default(),
            phase_ns: 0,
        }
    }
}

/// Checks whether stepping from `(f0, l0, d0)` to `(f1, l1, d1)` reached the armed raster target.
fn raster_crossed(before: (u64, u16, u16), after: (u64, u16, u16), lines_before: u16, stop_scanline: i32, stop_dot: i32) -> u32 {
    if stop_scanline == raster::NONE {
        return 0;
    }
    if stop_dot != raster::NONE && (stop_dot < 0 || stop_dot >= 340) {
        return 0;
    }
    if stop_scanline == raster::ANY {
        if stop_dot == raster::NONE {
            return 0;
        }
        let td = stop_dot;
        let bd = before.2 as i32;
        let ad = after.2 as i32;
        let lines_elapsed = if before.0 == after.0 {
            (after.1 as i64) - (before.1 as i64)
        } else {
            (lines_before as i64 - before.1 as i64) + (after.1 as i64)
        };
        let hit = match lines_elapsed {
            0 => bd < td && ad >= td,
            1 => bd < td || ad >= td,
            _ => true,
        };
        return if hit { stop::DOT } else { 0 };
    }
    if stop_scanline < 0 {
        return 0;
    }
    let pos = |l: i64, d: i64| l * 512 + d;
    let td = if stop_dot == raster::NONE { 0 } else { stop_dot as i64 };
    let target = pos(stop_scanline as i64, td);
    let b = pos(before.1 as i64, before.2 as i64);
    let a = pos(after.1 as i64, after.2 as i64);
    let frame_end = pos(lines_before as i64, 0);
    let hit = if before.0 == after.0 {
        b < target && a >= target
    } else {
        (b < target && target < frame_end) || a >= target
    };
    if !hit {
        0
    } else if stop_dot == raster::NONE {
        stop::SCANLINE
    } else {
        stop::SCANLINE | stop::DOT
    }
}

/// Maps a 24-bit S-CPU address to WRAM and SRAM offsets if applicable.
fn bus_spaces(sys: &crate::bus::System, addr: u32) -> (Option<u32>, Option<u32>) {
    let a = addr & 0xFF_FFFF;
    let (bank, off) = ((a >> 16) as u8, a as u16);
    let wram = if bank & 0xFE == 0x7E {
        Some(a & 0x1_FFFF)
    } else if bank & 0x40 == 0 && off < 0x2000 {
        Some(off as u32)
    } else {
        None
    };
    let sram = match sys.cart.decode(a) {
        Some(crate::cart::Slot::Sram(i)) => Some(i as u32),
        _ => None,
    };
    (wram, sram)
}

impl Machine {
    pub fn chip(&self) -> Option<Chip> {
        let c = &self.sys.cart;
        if c.sa1.is_some() {
            Some(Chip::Sa1)
        } else if c.gsu.is_some() {
            Some(Chip::Gsu)
        } else if c.dsp.as_ref().is_some_and(|(d, _)| d.lle().is_some()) {
            Some(Chip::Dsp)
        } else {
            None
        }
    }

    /// Hardware units (PPU, APU, DMA, CPU-IO) for `Core::units`.
    pub fn debug_units(&self) -> Vec<Unit> {
        let named = |r: &[(&str, u32)]| r.iter().map(|&(n, b)| (n.to_owned(), b)).collect();
        vec![
            Unit { id: UNIT_PPU, name: "PPU".into(), kind: "video".into(), registers: named(&PPU_UNIT_REGS) },
            Unit { id: UNIT_APU, name: "APU".into(), kind: "audio".into(), registers: named(&APU_UNIT_REGS) },
            Unit { id: UNIT_DMA, name: "DMA".into(), kind: "dma".into(), registers: named(&DMA_UNIT_REGS) },
            Unit { id: UNIT_CPU_IO, name: "CPU-IO".into(), kind: "io".into(), registers: named(&CPU_IO_UNIT_REGS) },
        ]
    }

    /// Reads a hardware unit's registers in `debug_units()` order.
    pub fn unit_registers(&self, unit_id: u32) -> Option<Vec<i64>> {
        match unit_id {
            UNIT_PPU => {
                let p = &self.sys.ppu;
                let beam = self.sys.beam();
                let stat77 = (if p.time_over { 0x80 } else { 0 }) | (if p.range_over { 0x40 } else { 0 }) | (p.ppu1_mdr & 0x10) | 0x01;
                let stat78 = (if beam.field { 0x80 } else { 0 }) | (if p.latched { 0x40 } else { 0 }) | (p.ppu2_mdr & 0x20) | (if beam.pal { 0x10 } else { 0 }) | 0x03;
                Some(vec![
                    p.regs[0x00] as i64, p.regs[0x01] as i64, p.regs[0x05] as i64, p.regs[0x06] as i64,
                    p.regs[0x07] as i64, p.regs[0x08] as i64, p.regs[0x09] as i64, p.regs[0x0A] as i64,
                    p.regs[0x0B] as i64, p.regs[0x0C] as i64,
                    p.hofs[0] as i64, p.vofs[0] as i64, p.hofs[1] as i64, p.vofs[1] as i64,
                    p.hofs[2] as i64, p.vofs[2] as i64, p.hofs[3] as i64, p.vofs[3] as i64,
                    p.regs[0x15] as i64, p.vram_address as i64, p.regs[0x1A] as i64,
                    p.m7[0] as i64, p.m7[1] as i64, p.m7[2] as i64, p.m7[3] as i64, p.m7[4] as i64, p.m7[5] as i64,
                    p.cgram_address as i64,
                    p.regs[0x23] as i64, p.regs[0x24] as i64, p.regs[0x25] as i64,
                    p.regs[0x26] as i64, p.regs[0x27] as i64, p.regs[0x28] as i64, p.regs[0x29] as i64, p.regs[0x2A] as i64, p.regs[0x2B] as i64,
                    p.regs[0x2C] as i64, p.regs[0x2D] as i64, p.regs[0x2E] as i64, p.regs[0x2F] as i64,
                    p.regs[0x30] as i64, p.regs[0x31] as i64, p.regs[0x32] as i64, p.regs[0x33] as i64, p.oam_address as i64,
                    stat77 as i64, stat78 as i64, beam.line as i64, beam.dot as i64, beam.field as i64,
                ])
            }
            UNIT_APU => {
                let a = &self.sys.apu;
                let d = &a.dsp.regs;
                Some(vec![
                    a.test as i64, a.control as i64, a.dsp_address as i64, a.dsp.read(a.dsp_address) as i64,
                    a.to_apu[0] as i64, a.to_apu[1] as i64, a.to_apu[2] as i64, a.to_apu[3] as i64,
                    a.to_cpu[0] as i64, a.to_cpu[1] as i64, a.to_cpu[2] as i64, a.to_cpu[3] as i64,
                    a.timers[0].divider as i64, a.timers[1].divider as i64, a.timers[2].divider as i64,
                    a.timers[0].out as i64, a.timers[1].out as i64, a.timers[2].out as i64,
                    d[0x0C] as i64, d[0x1C] as i64, d[0x2C] as i64, d[0x3C] as i64,
                    d[0x4C] as i64, d[0x5C] as i64, d[0x6C] as i64, d[0x7C] as i64,
                    d[0x0D] as i64, d[0x2D] as i64, d[0x3D] as i64, d[0x4D] as i64, d[0x5D] as i64, d[0x6D] as i64, d[0x7D] as i64,
                ])
            }
            UNIT_DMA => {
                let io = &self.sys.io;
                let mut v = Vec::with_capacity(43);
                v.extend([io[0x20B] as i64, io[0x20C] as i64, self.sys.dev.hdma_active as i64]);
                for c in 0..8 {
                    v.push(io[0x300 + c * 16] as i64);
                }
                for c in 0..8 {
                    v.push(io[0x301 + c * 16] as i64);
                }
                for c in 0..8 {
                    let b = 0x300 + c * 16;
                    v.push(((io[b + 4] as i64) << 16) | ((io[b + 3] as i64) << 8) | io[b + 2] as i64);
                }
                for c in 0..8 {
                    let b = 0x300 + c * 16;
                    v.push(((io[b + 6] as i64) << 8) | io[b + 5] as i64);
                }
                for c in 0..8 {
                    v.push(io[0x30A + c * 16] as i64);
                }
                Some(v)
            }
            UNIT_CPU_IO => {
                let t = &self.sys.timing;
                let d = &self.sys.dev;
                let rdnmi = (if t.nmi_flag { 0x80 } else { 0 }) | (self.sys.mdr & 0x70) | 0x02;
                let timeup = (if t.irq_flag { 0x80 } else { 0 }) | (self.sys.mdr & 0x7F);
                let busy = t.clock < d.joy_busy_until;
                let hvbjoy = (if t.vblank { 0x80 } else { 0 }) | (if t.hblank() { 0x40 } else { 0 }) | (self.sys.mdr & 0x3E) | busy as u8;
                Some(vec![
                    d.nmitimen as i64, self.sys.io[0x201] as i64, t.htime as i64, t.vtime as i64, self.sys.io[0x20D] as i64,
                    rdnmi as i64, timeup as i64, hvbjoy as i64, d.rddiv as i64, d.rdmpy as i64,
                    self.sys.wram_address as i64, d.joy[0] as i64, d.joy[1] as i64,
                ])
            }
            _ => None,
        }
    }

    /// Writes a processor or hardware unit register, rejecting read-only fields with `status::READ_ONLY`.
    pub fn debug_set_register_value(&mut self, processor: u32, index: u32, value: u64) -> Result<(), i32> {
        fn set_65816(c: &mut crate::cpu::Cpu, index: u32, value: u64) -> Result<(), i32> {
            match index {
                0 => c.a = value as u16,
                1 => { c.x = value as u16; c.settle(); }
                2 => { c.y = value as u16; c.settle(); }
                3 => { c.s = value as u16; c.settle(); }
                4 => c.d = value as u16,
                5 => c.pbr = value as u8,
                6 => c.pc = value as u16,
                7 => c.dbr = value as u8,
                8 => { c.p = value as u8; c.settle(); }
                9 => { c.e = (value & 1) != 0; c.settle(); }
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        match processor {
            0 => set_65816(&mut self.cpu, index, value),
            1 => {
                let s = &mut self.sys.apu.cpu;
                match index {
                    0 => s.a = value as u8,
                    1 => s.x = value as u8,
                    2 => s.y = value as u8,
                    3 => s.sp = value as u8,
                    4 => s.pc = value as u16,
                    5 => s.psw = value as u8,
                    _ => return Err(status::NOT_SUPPORTED),
                }
                self.sys.apu.invalidate_peek();
                Ok(())
            }
            2 => match self.chip() {
                Some(Chip::Sa1) => {
                    let s = self.sys.cart.sa1.as_mut().ok_or(status::NOT_SUPPORTED)?;
                    set_65816(&mut s.cpu, index, value)
                }
                Some(Chip::Gsu) => {
                    let g = self.sys.cart.gsu.as_mut().ok_or(status::NOT_SUPPORTED)?;
                    match index {
                        0..=15 => g.r[index as usize] = value as u16,
                        16 => g.sfr = value as u16,
                        17 => g.pbr = value as u8,
                        18 => g.rombr = value as u8,
                        19 => g.rambr = (value & 1) as u8,
                        20 => return Err(status::READ_ONLY),
                        21 => g.scbr = value as u8,
                        22 => g.scmr = value as u8,
                        23 => g.colr = value as u8,
                        24 => g.por = value as u8,
                        25 => g.cfgr = value as u8,
                        26 => g.clsr = (value & 1) as u8,
                        _ => return Err(status::NOT_SUPPORTED),
                    }
                    Ok(())
                }
                Some(Chip::Dsp) => {
                    let d = self.sys.cart.dsp.as_mut().and_then(|(d, _)| d.lle_mut()).ok_or(status::NOT_SUPPORTED)?;
                    match index {
                        0 => d.pc = value as u16,
                        1 => d.rp = value as u16,
                        2 => d.dp = value as u16,
                        3 => d.sp = value as u8,
                        4 => d.k = value as u16,
                        5 => d.l = value as u16,
                        6 => d.a = value as u16,
                        7 => d.b = value as u16,
                        8 => d.tr = value as u16,
                        9 => d.trb = value as u16,
                        10 => d.sr = value as u16,
                        11 => d.dr = value as u16,
                        12 => d.so = value as u16,
                        13 => d.si = value as u16,
                        _ => return Err(status::NOT_SUPPORTED),
                    }
                    Ok(())
                }
                None => Err(status::NOT_SUPPORTED),
            },
            UNIT_PPU => {
                let p = &mut self.sys.ppu;
                match index {
                    0 => p.regs[0x00] = value as u8,
                    1 => p.regs[0x01] = value as u8,
                    2 => p.regs[0x05] = value as u8,
                    3 => p.regs[0x06] = value as u8,
                    4 => p.regs[0x07] = value as u8,
                    5 => p.regs[0x08] = value as u8,
                    6 => p.regs[0x09] = value as u8,
                    7 => p.regs[0x0A] = value as u8,
                    8 => p.regs[0x0B] = value as u8,
                    9 => p.regs[0x0C] = value as u8,
                    10 => p.hofs[0] = value as u16,
                    11 => p.vofs[0] = value as u16,
                    12 => p.hofs[1] = value as u16,
                    13 => p.vofs[1] = value as u16,
                    14 => p.hofs[2] = value as u16,
                    15 => p.vofs[2] = value as u16,
                    16 => p.hofs[3] = value as u16,
                    17 => p.vofs[3] = value as u16,
                    18 => p.regs[0x15] = value as u8,
                    19 => p.vram_address = value as u16,
                    20 => p.regs[0x1A] = value as u8,
                    21 => p.m7[0] = value as u16,
                    22 => p.m7[1] = value as u16,
                    23 => p.m7[2] = value as u16,
                    24 => p.m7[3] = value as u16,
                    25 => p.m7[4] = value as u16,
                    26 => p.m7[5] = value as u16,
                    27 => p.cgram_address = value as u8,
                    28 => p.regs[0x23] = value as u8,
                    29 => p.regs[0x24] = value as u8,
                    30 => p.regs[0x25] = value as u8,
                    31 => p.regs[0x26] = value as u8,
                    32 => p.regs[0x27] = value as u8,
                    33 => p.regs[0x28] = value as u8,
                    34 => p.regs[0x29] = value as u8,
                    35 => p.regs[0x2A] = value as u8,
                    36 => p.regs[0x2B] = value as u8,
                    37 => p.regs[0x2C] = value as u8,
                    38 => p.regs[0x2D] = value as u8,
                    39 => p.regs[0x2E] = value as u8,
                    40 => p.regs[0x2F] = value as u8,
                    41 => p.regs[0x30] = value as u8,
                    42 => p.regs[0x31] = value as u8,
                    43 => p.regs[0x32] = value as u8,
                    44 => {
                        p.regs[0x33] = value as u8;
                        self.sys.timing.interlace = value & 1 != 0;
                    }
                    45 => p.oam_address = (value as u16) & 0x3FF,
                    46..=50 => return Err(status::READ_ONLY),
                    _ => return Err(status::NOT_SUPPORTED),
                }
                Ok(())
            }
            UNIT_APU => {
                let a = &mut self.sys.apu;
                match index {
                    0 => { a.test = value as u8; a.gate_test = value as u8; }
                    1 => a.control = value as u8,
                    2 => a.dsp_address = value as u8,
                    3 => a.dsp.write(a.dsp_address, value as u8),
                    4..=7 => a.to_apu[(index - 4) as usize] = value as u8,
                    8..=11 => a.to_cpu[(index - 8) as usize] = value as u8,
                    12..=14 => a.timers[(index - 12) as usize].divider = value as u8,
                    15..=17 => return Err(status::READ_ONLY),
                    18 => a.dsp.write(0x0C, value as u8),
                    19 => a.dsp.write(0x1C, value as u8),
                    20 => a.dsp.write(0x2C, value as u8),
                    21 => a.dsp.write(0x3C, value as u8),
                    22 => a.dsp.write(0x4C, value as u8),
                    23 => a.dsp.write(0x5C, value as u8),
                    24 => a.dsp.write(0x6C, value as u8),
                    25 => return Err(status::READ_ONLY),
                    26 => a.dsp.write(0x0D, value as u8),
                    27 => a.dsp.write(0x2D, value as u8),
                    28 => a.dsp.write(0x3D, value as u8),
                    29 => a.dsp.write(0x4D, value as u8),
                    30 => a.dsp.write(0x5D, value as u8),
                    31 => a.dsp.write(0x6D, value as u8),
                    32 => a.dsp.write(0x7D, value as u8),
                    _ => return Err(status::NOT_SUPPORTED),
                }
                a.invalidate_peek();
                Ok(())
            }
            UNIT_DMA => {
                let io = &mut self.sys.io;
                match index {
                    0 => io[0x20B] = value as u8,
                    1 => io[0x20C] = value as u8,
                    2 => return Err(status::READ_ONLY),
                    3..=10 => io[0x300 + (index as usize - 3) * 16] = value as u8,
                    11..=18 => io[0x301 + (index as usize - 11) * 16] = value as u8,
                    19..=26 => {
                        let b = 0x300 + (index as usize - 19) * 16;
                        io[b + 2] = value as u8;
                        io[b + 3] = (value >> 8) as u8;
                        io[b + 4] = (value >> 16) as u8;
                    }
                    27..=34 => {
                        let b = 0x300 + (index as usize - 27) * 16;
                        io[b + 5] = value as u8;
                        io[b + 6] = (value >> 8) as u8;
                    }
                    35..=42 => io[0x30A + (index as usize - 35) * 16] = value as u8,
                    _ => return Err(status::NOT_SUPPORTED),
                }
                Ok(())
            }
            UNIT_CPU_IO => {
                match index {
                    0 => {
                        self.sys.dev.nmitimen = value as u8;
                        self.sys.timing.irq_mode = ((value as u8) >> 4) & 3;
                        self.sys.io[0x200] = value as u8;
                        self.sys.timing.schedule();
                    }
                    1 => self.sys.io[0x201] = value as u8,
                    2 => {
                        self.sys.timing.htime = (value as u16) & 0x1FF;
                        self.sys.io[0x207] = value as u8;
                        self.sys.io[0x208] = ((value >> 8) as u8) & 1;
                        self.sys.timing.schedule();
                    }
                    3 => {
                        self.sys.timing.vtime = (value as u16) & 0x1FF;
                        self.sys.io[0x209] = value as u8;
                        self.sys.io[0x20A] = ((value >> 8) as u8) & 1;
                        self.sys.timing.schedule();
                    }
                    4 => {
                        self.sys.fast_rom = value & 1 != 0;
                        self.sys.io[0x20D] = value as u8;
                    }
                    5..=9 | 11..=12 => return Err(status::READ_ONLY),
                    10 => self.sys.wram_address = (value as u32) & 0x1_FFFF,
                    _ => return Err(status::NOT_SUPPORTED),
                }
                Ok(())
            }
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    /// Configures 8-bit CDL tracking on supported spaces (CpuBus=0, WRAM=2, VRAM=3, SRAM=6, APURAM=7).
    pub fn debug_set_cdl_space(&mut self, space: u32, flags: u32) -> Result<(), i32> {
        if flags & !cdl_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let size = <Machine as emusen_native::core::Core>::space_size(self, space)? as usize;
        if !matches!(space, 0 | 2 | 3 | 6 | 7) {
            return Err(status::NOT_SUPPORTED);
        }
        let idx = space as usize;
        if flags & cdl_cfg::CLEAR != 0 {
            self.debug_v120.cdl_maps[idx].fill(0);
            if space == 3 {
                if let Some(v) = self.sys.ppu.vram_cdl.as_mut() {
                    v.fill(0);
                }
            }
        }
        let armed = flags & cdl_cfg::ARM != 0;
        self.debug_v120.cdl_armed[idx] = armed;
        if armed && self.debug_v120.cdl_maps[idx].len() < size {
            self.debug_v120.cdl_maps[idx].resize(size, 0);
        }
        Ok(())
    }

    /// Returns the CDL bitmap slice for `space` (empty if never armed or written).
    pub fn debug_cdl_slice(&self, space: u32) -> Result<&[u8], i32> {
        <Machine as emusen_native::core::Core>::space_size(self, space)?;
        if !matches!(space, 0 | 2 | 3 | 6 | 7) {
            return Err(status::NOT_SUPPORTED);
        }
        Ok(&self.debug_v120.cdl_maps[space as usize])
    }

    /// Writes or ORs `data` into `space`'s CDL bitmap, lazily allocating it to the space's size.
    pub fn debug_cdl_write_space(&mut self, space: u32, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        if mode > cdl_write::OR {
            return Err(status::NOT_SUPPORTED);
        }
        let size = <Machine as emusen_native::core::Core>::space_size(self, space)? as usize;
        if !matches!(space, 0 | 2 | 3 | 6 | 7) {
            return Err(status::NOT_SUPPORTED);
        }
        let map = &mut self.debug_v120.cdl_maps[space as usize];
        if map.len() < size {
            map.resize(size, 0);
        }
        let start = address as usize;
        if start >= map.len() {
            return Ok(0);
        }
        let n = data.len().min(map.len() - start);
        if mode == cdl_write::OR {
            for (d, &s) in map[start..start + n].iter_mut().zip(&data[..n]) {
                *d |= s;
            }
        } else {
            map[start..start + n].copy_from_slice(&data[..n]);
        }
        Ok(n)
    }

    /// Returns the current PPU raster position and frame dimensions.
    pub fn debug_raster_pos(&self) -> RasterPos {
        let beam = self.sys.beam();
        let t = &self.sys.timing;
        let mut rflags = 0u32;
        if t.vblank {
            rflags |= raster::VBLANK;
        }
        if t.hblank() {
            rflags |= raster::HBLANK;
        }
        if t.field {
            rflags |= raster::ODD_FIELD;
        }
        if !self.sys.ppu.forced_blank() {
            rflags |= raster::DISPLAY_ENABLED;
        }
        RasterPos {
            size: std::mem::size_of::<RasterPos>() as u32,
            flags: rflags,
            frame: t.frame,
            scanline: beam.line as i32,
            dot: beam.dot as i32,
            total_scanlines: t.lines() as u32,
            dots_per_scanline: 340,
        }
    }

    /// Processor 1's probe, the SPC700's, or processor 2's, the cartridge's.
    fn probe_slot(&mut self, processor: u32) -> Option<&mut Option<Box<Probe>>> {
        let c = &mut self.sys.cart;
        match processor {
            1 => Some(&mut self.sys.apu.probe),
            2 => {
                if let Some(s) = c.sa1.as_mut() {
                    Some(&mut s.probe)
                } else if let Some(g) = c.gsu.as_mut() {
                    Some(&mut g.probe)
                } else {
                    c.dsp.as_mut().and_then(|(d, _)| d.lle_mut()).map(|d| &mut d.probe)
                }
            }
            _ => None,
        }
    }

    /// Fits each probe and bus observer the active tables ask for and removes the others.
    fn arm(&mut self, resume: u32) {
        let trace_flags = self.debug_v120.trace_flags;
        for n in 1..=2u32 {
            let breakpoints = self.debug_breakpoints[n as usize - 1].clone();
            let coverage = self.hooks.coverage.get(n as usize).is_some_and(Option::is_some);
            let stores = n == 1 && self.hooks.writes;
            let reads = n == 1 && self.hooks.reads;
            let trace = self.debug_v120.trace_mask & (1u32 << n) != 0;
            let cdl_on = n == 1 && self.debug_v120.cdl_armed[7];
            let Some(slot) = self.probe_slot(n) else { continue };
            if breakpoints.is_empty() && !coverage && !stores && !reads && !trace && !cdl_on {
                *slot = None;
                continue;
            }
            let p = slot.get_or_insert_with(Default::default);
            p.breakpoints = breakpoints;
            p.coverage = coverage;
            p.halted = None;
            p.resume = resume == n;
            p.trace = trace;
            p.trace_flags = trace_flags;
            p.cdl = cdl_on;
            if !stores {
                p.stores = None;
            } else if p.stores.is_none() {
                p.stores = Some(Vec::new());
            }
            if !reads {
                p.reads = None;
            } else if p.reads.is_none() {
                p.reads = Some(Vec::new());
            }
        }
        if !self.hooks.writes {
            self.sys.stores = None;
        } else if self.sys.stores.is_none() {
            self.sys.stores = Some(Vec::new());
        }
        let need_obs = self.hooks.reads
            || (self.debug_v120.trace_mask & 1 != 0 && self.debug_v120.trace_flags & trace_cfg::MEMORY != 0)
            || self.debug_v120.event_categories != 0
            || self.debug_v120.cdl_armed[0]
            || self.debug_v120.cdl_armed[2]
            || self.debug_v120.cdl_armed[3]
            || self.debug_v120.cdl_armed[6];
        if !need_obs {
            self.sys.obs = None;
        } else {
            let o = self.sys.obs.get_or_insert_with(|| Box::new(BusObs::default()));
            o.record_reads = self.hooks.reads;
            o.trace_mem = self.debug_v120.trace_mask & 1 != 0 && self.debug_v120.trace_flags & trace_cfg::MEMORY != 0;
            o.event_categories = self.debug_v120.event_categories;
            o.cdl_cpu_bus = self.debug_v120.cdl_armed[0];
            o.cdl_wram = self.debug_v120.cdl_armed[2];
            o.cdl_vram = self.debug_v120.cdl_armed[3];
            o.cdl_sram = self.debug_v120.cdl_armed[6];
            o.dma_channel = 0xFF;
            o.in_dma = false;
            o.in_hdma = false;
        }
        if self.debug_v120.cdl_armed[3] {
            if self.sys.ppu.vram_cdl.is_none() {
                self.sys.ppu.vram_cdl = Some(vec![0u8; 0x1_0000].into_boxed_slice());
            }
        } else {
            self.sys.ppu.vram_cdl = None;
        }
        if self.debug_v120.cdl_armed[7] {
            if self.sys.apu.dsp.cdl_pcm.is_none() {
                self.sys.apu.dsp.cdl_pcm = Some(Vec::new());
            }
        } else {
            self.sys.apu.dsp.cdl_pcm = None;
        }
    }

    /// A plain frame runs with no probe or bus observer fitted and no frame of the debugger's left open.
    pub fn disarm(&mut self) {
        if self.debug_open.is_none()
            && self.sys.stores.is_none()
            && self.sys.obs.is_none()
            && self.sys.ppu.vram_cdl.is_none()
            && self.sys.apu.dsp.cdl_pcm.is_none()
            && self.sys.apu.probe.is_none()
            && self.chip_unprobed()
        {
            return;
        }
        for n in 1..=2 {
            if let Some(slot) = self.probe_slot(n) {
                *slot = None;
            }
        }
        self.sys.stores = None;
        self.sys.obs = None;
        self.sys.ppu.vram_cdl = None;
        self.sys.apu.dsp.cdl_pcm = None;
        self.debug_open = None;
    }

    fn chip_unprobed(&self) -> bool {
        let c = &self.sys.cart;
        c.sa1.as_ref().is_none_or(|s| s.probe.is_none()) && c.gsu.as_ref().is_none_or(|g| g.probe.is_none()) && c.dsp.as_ref().and_then(|(d, _)| d.lle()).is_none_or(|d| d.probe.is_none())
    }

    /// Flushes VRAM DRAWN_PPU and DSP PCM_AUDIO CDL marks into `debug_v120.cdl_maps`.
    fn flush_hw_cdl(&mut self) {
        if self.debug_v120.cdl_armed[3] {
            if let Some(vram) = self.sys.ppu.vram_cdl.as_mut() {
                let dst = &mut self.debug_v120.cdl_maps[3];
                if dst.len() < vram.len() {
                    dst.resize(vram.len(), 0);
                }
                for (d, s) in dst.iter_mut().zip(vram.iter_mut()) {
                    if *s != 0 {
                        *d |= *s;
                        *s = 0;
                    }
                }
            }
        }
        if self.debug_v120.cdl_armed[7] {
            if let Some(pcm) = self.sys.apu.dsp.cdl_pcm.as_mut() {
                let dst = &mut self.debug_v120.cdl_maps[7];
                if dst.len() < 0x1_0000 {
                    dst.resize(0x1_0000, 0);
                }
                for addr in pcm.drain(..) {
                    dst[addr as usize] |= cdl::PCM_AUDIO as u8;
                }
            }
        }
    }

    /// Checks whether the next 65C816 instruction at `pc` will load from a `READ_BREAK` range.
    #[cold]
    fn check_read_ahead(&mut self, pc: u32) -> bool {
        let opcode = self.sys.read_value(pc, false).unwrap_or(self.sys.mdr);
        let read_byte = |sys: &mut crate::bus::System, a: u32| sys.read_value(a & 0xFF_FFFF, false).unwrap_or(sys.mdr);
        let at = |off: u32| (pc & 0xFF_0000) | (pc.wrapping_add(off) & 0xFFFF);
        let b1 = read_byte(&mut self.sys, at(1));
        let b2 = read_byte(&mut self.sys, at(2));
        let b3 = read_byte(&mut self.sys, at(3));
        let c = self.cpu;
        let m16 = !c.e && c.p & 0x20 == 0;
        let x16 = !c.e && c.p & 0x10 == 0;
        let read_u16 = |sys: &mut crate::bus::System, a: u32| -> u16 {
            let lo = read_byte(sys, a) as u16;
            let hi = read_byte(sys, (a & 0xFF_0000) | (a.wrapping_add(1) & 0xFFFF)) as u16;
            lo | (hi << 8)
        };
        let dbr = (c.dbr as u32) << 16;
        let dp = c.d.wrapping_add(b1 as u16) as u32;
        let dpx = c.d.wrapping_add(b1 as u16).wrapping_add(c.x) as u32;
        let dpy = c.d.wrapping_add(b1 as u16).wrapping_add(c.y) as u32;
        let abs = ((b2 as u32) << 8) | b1 as u32;
        let long = ((b3 as u32) << 16) | abs;
        let sr = c.s.wrapping_add(b1 as u16) as u32;
        let (ea, wide): (Option<u32>, bool) = match opcode {
            // ALU loads / RMW on A (wide = m16)
            0x05 | 0x25 | 0x45 | 0x65 | 0xA5 | 0xC5 | 0xE5 | 0x24 | 0x04 | 0x14 | 0x06 | 0x26 | 0x46 | 0x66 | 0xC6 | 0xE6 => (Some(dp), m16),
            0x15 | 0x35 | 0x55 | 0x75 | 0xB5 | 0xD5 | 0xF5 | 0x34 | 0x16 | 0x36 | 0x56 | 0x76 | 0xD6 | 0xF6 => (Some(dpx), m16),
            0x0D | 0x2D | 0x4D | 0x6D | 0xAD | 0xCD | 0xED | 0x2C | 0x0C | 0x1C | 0x0E | 0x2E | 0x4E | 0x6E | 0xCE | 0xEE => (Some(dbr | abs), m16),
            0x1D | 0x3D | 0x5D | 0x7D | 0xBD | 0xDD | 0xFD | 0x3C | 0x1E | 0x3E | 0x5E | 0x7E | 0xDE | 0xFE => (Some((dbr | abs).wrapping_add(c.x as u32) & 0xFF_FFFF), m16),
            0x19 | 0x39 | 0x59 | 0x79 | 0xB9 | 0xD9 | 0xF9 => (Some((dbr | abs).wrapping_add(c.y as u32) & 0xFF_FFFF), m16),
            0x0F | 0x2F | 0x4F | 0x6F | 0xAF | 0xCF | 0xEF => (Some(long), m16),
            0x1F | 0x3F | 0x5F | 0x7F | 0xBF | 0xDF | 0xFF => (Some(long.wrapping_add(c.x as u32) & 0xFF_FFFF), m16),
            0x03 | 0x23 | 0x43 | 0x63 | 0xA3 | 0xC3 | 0xE3 => (Some(sr), m16),
            0x12 | 0x32 | 0x52 | 0x72 | 0xB2 | 0xD2 | 0xF2 => (Some(dbr | read_u16(&mut self.sys, dp) as u32), m16),
            0x01 | 0x21 | 0x41 | 0x61 | 0xA1 | 0xC1 | 0xE1 => (Some(dbr | read_u16(&mut self.sys, dpx) as u32), m16),
            0x11 | 0x31 | 0x51 | 0x71 | 0xB1 | 0xD1 | 0xF1 => (Some((dbr | read_u16(&mut self.sys, dp) as u32).wrapping_add(c.y as u32) & 0xFF_FFFF), m16),
            0x07 | 0x27 | 0x47 | 0x67 | 0xA7 | 0xC7 | 0xE7 => {
                let lo = read_u16(&mut self.sys, dp) as u32;
                let bk = read_byte(&mut self.sys, (dp.wrapping_add(2)) & 0xFFFF) as u32;
                (Some((bk << 16) | lo), m16)
            }
            0x17 | 0x37 | 0x57 | 0x77 | 0xB7 | 0xD7 | 0xF7 => {
                let lo = read_u16(&mut self.sys, dp) as u32;
                let bk = read_byte(&mut self.sys, (dp.wrapping_add(2)) & 0xFFFF) as u32;
                (Some(((bk << 16) | lo).wrapping_add(c.y as u32) & 0xFF_FFFF), m16)
            }
            0x13 | 0x33 | 0x53 | 0x73 | 0xB3 | 0xD3 | 0xF3 => (Some((dbr | read_u16(&mut self.sys, sr) as u32).wrapping_add(c.y as u32) & 0xFF_FFFF), m16),
            // Index loads / compares (wide = x16)
            0xA4 | 0xA6 | 0xC4 | 0xE4 => (Some(dp), x16),
            0xB4 => (Some(dpx), x16),
            0xB6 => (Some(dpy), x16),
            0xAC | 0xAE | 0xCC | 0xEC => (Some(dbr | abs), x16),
            0xBC => (Some((dbr | abs).wrapping_add(c.x as u32) & 0xFF_FFFF), x16),
            0xBE => (Some((dbr | abs).wrapping_add(c.y as u32) & 0xFF_FFFF), x16),
            _ => (None, false),
        };
        let Some(first) = ea else { return false };
        let count = if wide { 2 } else { 1 };
        let mut hit = false;
        for i in 0..count {
            let addr = first.wrapping_add(i) & 0xFF_FFFF;
            let val = read_byte(&mut self.sys, addr);
            let (wram, sram) = bus_spaces(&self.sys, addr);
            if self.hooks.note_read_ahead(0, addr, val, pc) {
                hit = true;
            }
            if let Some(w) = wram {
                if self.hooks.note_read_ahead(2, w, val, pc) {
                    hit = true;
                }
            }
            if let Some(s) = sram {
                if self.hooks.note_read_ahead(6, s, val, pc) {
                    hit = true;
                }
            }
        }
        hit
    }

    /// The frame through the observed loop: returns `(stop_reasons, frame_finished)` and writes raster `detail`.
    pub fn run_frame_debug_ex(&mut self, flags: u32, detail: &mut u64) -> (u32, bool) {
        let mut unchecked = flags & run::UNCHECKED != 0;
        let resumed = if unchecked { self.debug_stopped } else { 0 };
        self.arm(resumed);
        if resumed != 0 {
            unchecked = false;
        }
        let frame = *self.debug_open.get_or_insert(self.sys.timing.frame);
        let trace_cpu = self.debug_v120.trace_mask & 1 != 0;
        let trace_regs = self.debug_v120.trace_flags & trace_cfg::REGISTERS != 0;
        let cdl_cpu = self.debug_v120.cdl_armed[0];
        let cdl_wram = self.debug_v120.cdl_armed[2];
        let cdl_sram = self.debug_v120.cdl_armed[6];
        let raster_armed = self.debug_v120.stop_scanline != raster::NONE;
        while self.sys.timing.frame == frame {
            let pc = self.cpu.pc_address();
            if !unchecked {
                let mut why = self.hooks.stop_before(pc);
                if self.debug_v120.trace_mask != 0 && self.debug_v120.trace_queue.len() >= self.hooks.capacity {
                    why |= stop::RING;
                }
                if self.hooks.reads && !self.hooks.read_break_ranges.is_empty() && !(self.cpu.waiting || self.cpu.stopped) {
                    if self.check_read_ahead(pc) {
                        why |= stop::READ;
                    }
                }
                if why != stop::FRAME {
                    self.flush_hw_cdl();
                    self.debug_stopped = 0;
                    return (why, false);
                }
            }
            unchecked = false;
            self.hooks.record(pc);
            let idle = self.cpu.waiting || self.cpu.stopped;
            let beam_before = self.sys.beam();
            let lines_before = self.sys.timing.lines();
            let frame_before = self.sys.timing.frame;
            let clock_before = self.sys.timing.clock;
            let cpu_before = self.cpu;
            let opcode = self.sys.read_value(pc, false).unwrap_or(self.sys.mdr);
            let mut insn_bytes = [0u8; 8];
            let mut insn_len = 0usize;
            if !idle && (trace_cpu || cdl_cpu || cdl_wram || cdl_sram) {
                let mut w = crate::disasm::w65816::Widths { m: cpu_before.e || cpu_before.p & 0x20 != 0, x: cpu_before.e || cpu_before.p & 0x10 != 0, e: cpu_before.e };
                let sys_ref = std::cell::RefCell::new(&mut self.sys);
                let insn = crate::disasm::w65816::decode(
                    &|a| {
                        let mut s = sys_ref.borrow_mut();
                        s.read_value(a, false).unwrap_or(s.mdr)
                    },
                    pc,
                    &mut w,
                    cpu_before.dbr,
                );
                insn_len = insn.bytes.len().min(8);
                insn_bytes[..insn_len].copy_from_slice(&insn.bytes[..insn_len]);
            }
            if let Some(obs) = self.sys.obs.as_mut() {
                obs.cur_pc = pc;
                obs.last_mem = None;
            }
            self.took = 0;
            self.step_observed();
            let new_pc = self.cpu.pc_address();
            self.note_flow(pc, opcode, idle);
            if let Some(log) = self.sys.stores.as_mut() {
                for (space, at, value) in log.drain(..) {
                    self.hooks.note_write(space, at, value, pc);
                }
            }
            let mut trace_mem = None;
            if let Some(obs) = self.sys.obs.as_mut() {
                if obs.record_reads {
                    for (space, at, value) in obs.reads.drain(..) {
                        self.hooks.note_read(space, at, value, pc);
                    }
                }
                trace_mem = obs.last_mem.take();
                if !obs.events.is_empty() {
                    self.debug_v120.current_events.append(&mut obs.events);
                }
                if !obs.cdl_marks.is_empty() {
                    for (space, at, bits) in obs.cdl_marks.drain(..) {
                        if let Some(map) = self.debug_v120.cdl_maps.get_mut(space as usize) {
                            if let Some(slot) = map.get_mut(at as usize) {
                                *slot |= bits;
                            }
                        }
                    }
                }
            }
            // Emit NMI / IRQ hardware events when armed.
            if self.debug_v120.event_categories != 0 && self.took != 0 {
                let cat = if self.took == 1 { hw_event::NMI } else { hw_event::IRQ };
                if self.debug_v120.event_categories & cat != 0 {
                    self.debug_v120.current_events.push(HwEvent {
                        size: std::mem::size_of::<HwEvent>() as u32,
                        category: cat,
                        scanline: beam_before.line as i32,
                        dot: beam_before.dot as i32,
                        address: new_pc,
                        value: 0,
                        pc,
                        processor: 0,
                        channel: 0xFF,
                        width: 0,
                        flags: 0,
                    });
                }
            }
            // Apply S-CPU instruction fetch and control-flow CDL marks.
            if !idle && (cdl_cpu || cdl_wram || cdl_sram) {
                let next_seq = (pc & 0xFF_0000) | (pc.wrapping_add(insn_len as u32) & 0xFFFF);
                let mark = |maps: &mut [Vec<u8>; 8], sys: &crate::bus::System, addr: u32, bits: u8| {
                    let (wram, sram) = bus_spaces(sys, addr);
                    if cdl_cpu {
                        if let Some(s) = maps[0].get_mut((addr & 0xFF_FFFF) as usize) {
                            *s |= bits;
                        }
                    }
                    if cdl_wram {
                        if let Some(w) = wram {
                            if let Some(s) = maps[2].get_mut(w as usize) {
                                *s |= bits;
                            }
                        }
                    }
                    if cdl_sram {
                        if let Some(sr) = sram {
                            if let Some(s) = maps[6].get_mut(sr as usize) {
                                *s |= bits;
                            }
                        }
                    }
                };
                if self.took != 0 {
                    mark(&mut self.debug_v120.cdl_maps, &self.sys, new_pc, cdl::SUB_ENTRY as u8);
                } else {
                    mark(&mut self.debug_v120.cdl_maps, &self.sys, pc, cdl::EXEC_OPCODE as u8);
                    for i in 1..insn_len as u32 {
                        let op_a = (pc & 0xFF_0000) | (pc.wrapping_add(i) & 0xFFFF);
                        mark(&mut self.debug_v120.cdl_maps, &self.sys, op_a, cdl::EXEC_OPERAND as u8);
                    }
                    if matches!(opcode, 0x20 | 0x22 | 0xFC | 0x00 | 0x02) {
                        mark(&mut self.debug_v120.cdl_maps, &self.sys, new_pc, cdl::SUB_ENTRY as u8);
                    } else if matches!(opcode, 0x10 | 0x30 | 0x50 | 0x70 | 0x90 | 0xB0 | 0xD0 | 0xF0 | 0x80 | 0x82 | 0x4C | 0x5C | 0x6C | 0x7C | 0xDC)
                        && new_pc != next_seq
                    {
                        mark(&mut self.debug_v120.cdl_maps, &self.sys, new_pc, cdl::JUMP_TARGET as u8);
                    }
                }
            }
            // Record S-CPU trace entry when armed.
            if trace_cpu && (!idle || self.took != 0) {
                let next_seq = (pc & 0xFF_0000) | (pc.wrapping_add(insn_len as u32) & 0xFFFF);
                let mut tflags = 0u32;
                if self.took != 0 || matches!(opcode, 0x00 | 0x02) {
                    tflags |= trace_rec::INTERRUPT;
                } else {
                    if matches!(opcode, 0x20 | 0x22 | 0xFC) {
                        tflags |= trace_rec::CALL;
                    }
                    if matches!(opcode, 0x60 | 0x6B | 0x40) {
                        tflags |= trace_rec::RETURN;
                    }
                    if matches!(opcode, 0x10 | 0x30 | 0x50 | 0x70 | 0x90 | 0xB0 | 0xD0 | 0xF0 | 0x80 | 0x82 | 0x4C | 0x5C | 0x6C | 0x7C | 0xDC)
                        && new_pc != next_seq
                    {
                        tflags |= trace_rec::BRANCH_TAKEN;
                    }
                }
                let df = if cpu_before.e {
                    disasm::EMU
                } else {
                    (if cpu_before.p & 0x20 != 0 { disasm::M8 } else { disasm::M16 })
                        | (if cpu_before.p & 0x10 != 0 { disasm::X8 } else { disasm::X16 })
                };
                let mut rec = TraceRecord {
                    size: std::mem::size_of::<TraceRecord>() as u32,
                    flags: tflags,
                    cycle: clock_before,
                    pc: pc as u64,
                    scanline: beam_before.line as i32,
                    dot: beam_before.dot as i32,
                    disasm_flags: df,
                    processor: 0,
                    insn_len: if self.took != 0 { 0 } else { insn_len as u8 },
                    mem_space: 0xFF,
                    insn_bytes: if self.took != 0 { [0; 8] } else { insn_bytes },
                    ..TraceRecord::default()
                };
                if let Some((sp, addr, val, mf)) = trace_mem {
                    rec.flags |= mf;
                    rec.mem_space = sp;
                    rec.mem_addr = addr as u64;
                    rec.mem_value = val;
                }
                if trace_regs {
                    rec.reg_count = 8;
                    rec.reg_indices = [0, 1, 2, 3, 4, 5, 7, 8];
                    rec.regs = [
                        cpu_before.a as u64, cpu_before.x as u64, cpu_before.y as u64, cpu_before.s as u64,
                        cpu_before.d as u64, cpu_before.pbr as u64, cpu_before.dbr as u64, cpu_before.p as u64,
                    ];
                }
                self.debug_v120.trace_queue.push_back(rec);
            }
            if let Some((n, reason)) = self.observe_others() {
                self.flush_hw_cdl();
                self.debug_stopped = n;
                return (reason, false);
            }
            if raster_armed {
                let beam_after = self.sys.beam();
                let frame_after = self.sys.timing.frame;
                let rwhy = raster_crossed(
                    (frame_before, beam_before.line, beam_before.dot),
                    (frame_after, beam_after.line, beam_after.dot),
                    lines_before,
                    self.debug_v120.stop_scanline,
                    self.debug_v120.stop_dot,
                );
                if rwhy != 0 {
                    self.flush_hw_cdl();
                    let finished = frame_after != frame;
                    if finished {
                        self.debug_open = None;
                        self.finish_frame();
                        self.debug_v120.last_events = std::mem::take(&mut self.debug_v120.current_events);
                    }
                    self.debug_stopped = 0;
                    *detail = ((beam_after.line as u64) << 32) | (beam_after.dot as u64);
                    return (rwhy, finished);
                }
            }
        }
        self.debug_open = None;
        self.finish_frame();
        self.flush_hw_cdl();
        self.debug_v120.last_events = std::mem::take(&mut self.debug_v120.current_events);
        (stop::FRAME, true)
    }

    /// Compatibility wrapper returning only stop reasons for existing tests.
    pub fn run_frame_debug(&mut self, flags: u32) -> u32 {
        let mut detail = 0u64;
        self.run_frame_debug_ex(flags, &mut detail).0
    }

    /// A call, a return or an interrupt the step just taken made, as the call stack records them.
    fn note_flow(&mut self, pc: u32, opcode: u8, idle: bool) {
        let target = self.cpu.pc_address();
        match self.took {
            1 => self.hooks.note_call(pc, target, kind::NMI),
            2 => self.hooks.note_call(pc, target, kind::IRQ),
            _ if idle => {}
            _ => match opcode {
                0x20 | 0x22 | 0xFC => self.hooks.note_call(pc, target, kind::CALL),
                0x60 | 0x6B | 0x40 => self.hooks.note_return(),
                0x00 => self.hooks.note_call(pc, target, kind::BRK),
                0x02 => self.hooks.note_call(pc, target, kind::COP),
                _ => {}
            },
        }
    }

    /// Catches up SPC700 and DSP probes, drains their observations, and returns any halting processor and reason.
    fn observe_others(&mut self) -> Option<(u32, u32)> {
        let clock = self.sys.timing.clock;
        self.sys.apu.run_to(clock);
        if let Some((dsp, _)) = self.sys.cart.dsp.as_mut() {
            dsp.run_to(clock);
        }
        let mut halted = None;
        for n in 1..=2u32 {
            let Some(Some(p)) = self.probe_slot(n) else { continue };
            let steps = std::mem::take(&mut p.steps);
            let stores = p.stores.as_mut().map(std::mem::take).unwrap_or_default();
            let reads = p.reads.as_mut().map(std::mem::take).unwrap_or_default();
            let traces = std::mem::take(&mut p.trace_records);
            let cdl_marks = std::mem::take(&mut p.cdl_marks);
            if p.halted.is_some() && halted.is_none() {
                halted = Some((n, stop::BREAKPOINT));
            }
            for pc in steps {
                self.hooks.record_on(n as usize, pc);
            }
            for (at, value, pc) in stores {
                self.hooks.note_write(7, at, value, pc);
            }
            for (at, value, pc) in reads {
                self.hooks.note_read(7, at, value, pc);
            }
            for rec in traces {
                self.debug_v120.trace_queue.push_back(rec);
            }
            if n == 1 && !cdl_marks.is_empty() {
                let dst = &mut self.debug_v120.cdl_maps[7];
                if dst.len() < 0x1_0000 {
                    dst.resize(0x1_0000, 0);
                }
                for (at, bits) in cdl_marks {
                    if let Some(slot) = dst.get_mut(at as usize) {
                        *slot |= bits;
                    }
                }
            }
        }
        halted
    }

    /// Returns a slice of hardware events for `LAST_FRAME` or `CURRENT_FRAME`.
    pub fn debug_events_slice(&self, which: u32) -> Result<&[HwEvent], i32> {
        match which {
            hw_events::LAST_FRAME => Ok(&self.debug_v120.last_events),
            hw_events::CURRENT_FRAME => Ok(&self.debug_v120.current_events),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    /// The address of the step `processor` stands in front of, in the space its breakpoints and disassembly use.
    pub fn debug_pc(&self, processor: u32) -> Option<u64> {
        let c = &self.sys.cart;
        match processor {
            0 => Some(self.cpu.pc_address() as u64),
            1 => Some(self.sys.apu.cpu.pc as u64),
            2 => match self.chip()? {
                Chip::Sa1 => c.sa1.as_ref().map(|s| ((s.cpu.pbr as u64) << 16) | s.cpu.pc as u64),
                Chip::Gsu => c.gsu.as_ref().map(|g| ((g.pbr as u64) << 16) | g.pipe_at as u64),
                Chip::Dsp => c.dsp.as_ref()?.0.lle().map(|d| d.pc as u64 * 3),
            },
            _ => None,
        }
    }

    /// A processor's or hardware unit's registers, in `register_names` / `debug_units` order.
    pub fn debug_registers(&self, processor: u32) -> Option<Vec<i64>> {
        if processor >= UNIT_FIRST_ID {
            return self.unit_registers(processor);
        }
        let cpu = |c: &crate::cpu::Cpu| vec![c.a as i64, c.x as i64, c.y as i64, c.s as i64, c.d as i64, c.pbr as i64, c.pc as i64, c.dbr as i64, c.p as i64, c.e as i64];
        let c = &self.sys.cart;
        match processor {
            0 => Some(cpu(&self.cpu)),
            1 => {
                let s = &self.sys.apu.cpu;
                Some(vec![s.a as i64, s.x as i64, s.y as i64, s.sp as i64, s.pc as i64, s.psw as i64])
            }
            2 => match self.chip()? {
                Chip::Sa1 => c.sa1.as_ref().map(|s| cpu(&s.cpu)),
                Chip::Gsu => c.gsu.as_ref().map(|g| {
                    let mut v: Vec<i64> = g.r.iter().map(|&r| r as i64).collect();
                    v.extend([g.sfr as i64, g.pbr as i64, g.rombr as i64, g.rambr as i64, g.cbr as i64, g.scbr as i64, g.scmr as i64, g.colr as i64, g.por as i64, g.cfgr as i64, g.clsr as i64]);
                    v
                }),
                Chip::Dsp => c.dsp.as_ref()?.0.lle().map(|d| vec![d.pc as i64, d.rp as i64, d.dp as i64, d.sp as i64, d.k as i64, d.l as i64, d.a as i64, d.b as i64, d.tr as i64, d.trb as i64, d.sr as i64, d.dr as i64, d.so as i64, d.si as i64]),
            },
            _ => None,
        }
    }
}

/// The 65C816's registers as the debugger lists them, for the S-CPU and the SA-1.
pub const CPU_REGISTERS: [(&str, u32); 10] = [("A", 16), ("X", 16), ("Y", 16), ("S", 16), ("D", 16), ("PB", 8), ("PC", 16), ("DB", 8), ("P", 8), ("E", 1)];
pub const SPC_REGISTERS: [(&str, u32); 6] = [("A", 8), ("X", 8), ("Y", 8), ("SP", 8), ("PC", 16), ("PSW", 8)];
pub const GSU_REGISTERS: [(&str, u32); 27] = [
    ("R0", 16), ("R1", 16), ("R2", 16), ("R3", 16), ("R4", 16), ("R5", 16), ("R6", 16), ("R7", 16), ("R8", 16), ("R9", 16), ("R10", 16), ("R11", 16), ("R12", 16),
    ("R13", 16), ("R14", 16), ("R15", 16), ("SFR", 16), ("PBR", 8), ("ROMBR", 8), ("RAMBR", 8), ("CBR", 16), ("SCBR", 8), ("SCMR", 8), ("COLR", 8), ("POR", 8),
    ("CFGR", 8), ("CLSR", 8),
];
pub const DSP_REGISTERS: [(&str, u32); 14] = [("PC", 16), ("RP", 16), ("DP", 16), ("SP", 8), ("K", 16), ("L", 16), ("A", 16), ("B", 16), ("TR", 16), ("TRB", 16), ("SR", 16), ("DR", 16), ("SO", 16), ("SI", 16)];

#[cfg(test)]
mod tests {
    use super::*;
    use emusen_native::ffi::StateMachine;
    use emusen_native::debug::{flag, Range};

    /// LoROM: JSR $8010 in a loop; the routine stores $5A at $7E0020 and returns. The SPC700 waits in its boot program.
    fn machine() -> Machine {
        let mut image = crate::machine::tests::rom(&[0x20, 0x10, 0x80, 0x80, 0xFB]);
        image[0x10..0x16].copy_from_slice(&[0xA9, 0x5A, 0x8D, 0x20, 0x00, 0x60]);
        let mut m = Machine::load_rom(&image).unwrap();
        m.run_frame();
        m
    }

    fn state(m: &Machine) -> Vec<u8> {
        let mut v = vec![0; m.state_size()];
        m.save_state(&mut v).unwrap();
        v
    }

    // A breakpoint stops in front of its instruction and nothing has run; the unchecked resume passes it.
    #[test]
    fn a_breakpoint_stops_before_its_instruction_and_a_resume_passes_it() {
        let mut m = machine();
        m.hooks.set_breakpoints(&[0x8010, 0x8010]);
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!((m.debug_stopped, m.debug_pc(0)), (0, Some(0x8010)));
        let frame = m.total_frames();
        assert_eq!(m.run_frame_debug(run::UNCHECKED | run::CONTINUE), stop::BREAKPOINT);
        assert_eq!((m.debug_pc(0), m.total_frames()), (Some(0x8010), frame));
        m.hooks.set_breakpoints(&[]);
        assert_eq!(m.run_frame_debug(run::UNCHECKED | run::CONTINUE), stop::FRAME);
        assert_eq!(m.total_frames(), frame + 1);
    }

    // EACH stops before every instruction; calls and returns are logged with their addresses, a watched store with
    // its instruction's, and coverage marks what ran.
    #[test]
    fn steps_calls_stores_and_coverage_are_reported() {
        let mut m = machine();
        m.hooks.configure(flag::EACH | flag::CALLS | flag::WRITES | (1 << flag::COVERAGE), i32::MIN, -1);
        m.hooks.watch_ranges = vec![Range { space: 2, start: 0x20, end: 0x20 }];
        let mut seen = Vec::new();
        for _ in 0..12 {
            assert_eq!(m.run_frame_debug(run::UNCHECKED | run::CONTINUE) & stop::EACH, stop::EACH);
            seen.push(m.debug_pc(0).unwrap());
        }
        assert!(seen.windows(4).any(|w| w == [0x8010, 0x8012, 0x8015, 0x8003]), "{seen:X?}");
        assert!(m.hooks.calls_log.iter().any(|c| (c.kind, c.source, c.target) == (kind::CALL, 0x8000, 0x8010)));
        assert!(m.hooks.calls_log.iter().any(|c| c.kind == kind::RETURN));
        assert!(m.hooks.writes_log.iter().any(|w| (w.space, w.address, w.value, w.pc) == (2, 0x20, 0x5A, 0x8012)));
        let bits = &m.hooks.coverage[0].as_ref().unwrap().bits;
        assert!(bits[0x8010 >> 3] & 1 != 0 && bits[0x8000 >> 3] & 1 != 0 && bits[0x9000 >> 3] == 0);
    }

    // The SPC700's breakpoint, on the boot program's wait for $CC, stops the frame on processor 1 in front of its
    // instruction, and its resume passes it.
    #[test]
    fn the_spc700_stops_at_its_breakpoint() {
        let mut m = machine();
        m.debug_breakpoints[0] = vec![(0xFFD2, 0xFFD2)];
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!((m.debug_stopped, m.debug_pc(1)), (1, Some(0xFFD2)));
        let cycles = m.sys.apu.cycles;
        assert_eq!(m.run_frame_debug(run::UNCHECKED | run::CONTINUE), stop::BREAKPOINT);
        assert!(m.sys.apu.cycles > cycles && m.debug_stopped == 1);
        m.debug_breakpoints[0].clear();
        assert_eq!(m.run_frame_debug(run::UNCHECKED | run::CONTINUE), stop::FRAME);
    }

    // Every table armed and nothing hit: the machine is where a plain run leaves it.
    #[test]
    fn an_armed_frame_with_nothing_to_hit_is_a_plain_frame() {
        let (mut plain, mut armed) = (machine(), machine());
        armed.hooks.configure(flag::CALLS | flag::WRITES | flag::INTERRUPTS | flag::PROFILING | (7 << flag::COVERAGE), i32::MIN, -1);
        armed.hooks.watch_ranges = vec![Range { space: 2, start: 0, end: 0x1FFFF }, Range { space: 7, start: 0, end: 0xFFFF }];
        armed.debug_breakpoints[0] = vec![(0x1234, 0x1234)];
        for _ in 0..5 {
            plain.run_frame();
            while armed.run_frame_debug(run::CONTINUE) != stop::FRAME {
                armed.hooks.writes_log.clear();
                armed.hooks.calls_log.clear();
            }
            assert_eq!(state(&plain), state(&armed));
        }
        assert!(armed.hooks.coverage[1].as_ref().unwrap().covered > 0);
    }
}
