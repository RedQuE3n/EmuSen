//! The debugger's view of the Genesis: its two processors with their registers, the two buses as spaces read without
//! side effects, and each processor's watch; the machine composes them and disassembles each processor's code from its
//! bus (Nephrite_Native.md §41).

use std::collections::{BTreeMap, VecDeque};

use beryl_m68k::{Access, Bus as M68kBusTrait, M68000, Size};
use beryl_z80::{Bus as Z80BusTrait, Z80 as Z80Cpu};
use emusen_native::core::{HwEvent, RasterPos, TraceRecord, UNIT_FIRST_ID, Unit, status};
use emusen_native::debug::{Hooks, Observer, cdl, cdl_cfg, cdl_write, disasm, hw_event, hw_events, raster, stop, trace_cfg};

use crate::genesis::vdp::{Dma, LINE};
use crate::genesis::{CRAM_ID, Hw, VRAM_ID, VSRAM_ID, WRAM_ID, Z80RAM_ID};

/// The 68000's bus and the Z80's, as the plan numbers them so that ids never move (Nephrite_Plan.md §4.3).
pub(crate) const M68KBUS_ID: u32 = 0;
pub(crate) const Z80BUS_ID: u32 = 1;
pub(crate) const M68KBUS_SIZE: usize = 1 << 24;
pub(crate) const Z80BUS_SIZE: usize = 1 << 16;

/// The processors' numbers: the 68000 is processor 0, whose breakpoints the shared hooks keep.
pub(crate) const M68K: u32 = 0;
pub(crate) const Z80: u32 = 1;

pub(crate) const M68K_REGISTERS: [(&str, u32); 20] = [
    ("D0", 32), ("D1", 32), ("D2", 32), ("D3", 32), ("D4", 32), ("D5", 32), ("D6", 32), ("D7", 32),
    ("A0", 32), ("A1", 32), ("A2", 32), ("A3", 32), ("A4", 32), ("A5", 32), ("A6", 32), ("A7", 32),
    ("PC", 32), ("SR", 16), ("USP", 32), ("SSP", 32),
];

/// The Z80's list is `beryl-z80`'s, which Endou's debugger reads too (Beryl_Z80.md §9).
pub(crate) use beryl_z80::REGISTERS as Z80_REGISTERS;

/// Hardware unit IDs for Genesis subsystems (from UNIT_FIRST_ID = 256).
pub(crate) const VDP_UNIT: u32 = UNIT_FIRST_ID;
pub(crate) const YM2612_UNIT: u32 = UNIT_FIRST_ID + 1;
pub(crate) const PSG_UNIT: u32 = UNIT_FIRST_ID + 2;
pub(crate) const DMA_UNIT: u32 = UNIT_FIRST_ID + 3;
pub(crate) const Z80CTL_UNIT: u32 = UNIT_FIRST_ID + 4;

/// Default instruction trace capacity and per-frame hardware event cap.
pub(crate) const TRACE_CAP: usize = 4096;
pub(crate) const MAX_EVENTS: usize = 16_384;
const FAST_SPACES: usize = 9;

/// The 68000's observer in the observed frame: records steps, stores, calls, and returns.
pub(in crate::genesis) struct MainWatch<'a> {
    pub hooks: &'a mut Hooks,
    pub call_kind: Option<(u32, u32)>,
    pub did_return: bool,
}

impl Observer for MainWatch<'_> {
    fn before(&mut self, _processor: usize, pc: u32) -> u32 {
        self.hooks.record(pc & 0xFF_FFFF);
        stop::FRAME
    }
    fn wrote(&mut self, _space: u32, address: u32, value: u8, pc: u32) {
        if self.hooks.writes {
            let (a, pc) = (address & 0xFF_FFFF, pc & 0xFF_FFFF);
            self.hooks.note_write(M68KBUS_ID, a, value, pc);
            match a {
                0xE0_0000..=0xFF_FFFF => self.hooks.note_write(WRAM_ID, a & 0xFFFF, value, pc),
                0xA0_0000..=0xA0_3FFF => self.hooks.note_write(Z80RAM_ID, a & 0x1FFF, value, pc),
                _ => {}
            }
        }
    }
    fn called(&mut self, source: u32, target: u32, kind: u32) {
        self.call_kind = Some((kind, target & 0xFF_FFFF));
        self.hooks.note_call(source & 0xFF_FFFF, target & 0xFF_FFFF, kind);
    }
    fn returned(&mut self) {
        self.did_return = true;
        self.hooks.note_return();
    }
}

/// The Z80's observer: breakpoints, coverage, stores, and call/return tags for tracing.
pub(in crate::genesis) struct Z80Watch<'a> {
    pub(in crate::genesis) hooks: &'a mut Hooks,
    pub(in crate::genesis) breakpoints: &'a [(i32, i32)],
    pub(in crate::genesis) skip: &'a mut bool,
    pub(in crate::genesis) call_kind: Option<(u32, u32)>,
    pub(in crate::genesis) did_return: bool,
}

impl Observer for Z80Watch<'_> {
    fn before(&mut self, processor: usize, pc: u32) -> u32 {
        if !std::mem::take(self.skip) && self.breakpoints.iter().any(|&(a, b)| (pc as i32) >= a && (pc as i32) <= b) {
            return stop::BREAKPOINT;
        }
        self.hooks.record_on(processor, pc);
        stop::FRAME
    }
    fn wrote(&mut self, _space: u32, address: u32, value: u8, pc: u32) {
        if self.hooks.writes {
            self.hooks.note_write(Z80BUS_ID, address & 0xFFFF, value, pc);
            if address & 0xFFFF < 0x4000 {
                self.hooks.note_write(Z80RAM_ID, address & 0x1FFF, value, pc);
            }
        }
    }
    fn called(&mut self, _source: u32, target: u32, kind: u32) {
        self.call_kind = Some((kind, target & 0xFFFF));
    }
    fn returned(&mut self) {
        self.did_return = true;
    }
}

/// Non-serialized v1.20 debugger state for Nephrite, preserved across state load.
pub(crate) struct DebugState {
    pub trace_mask: u32,
    pub trace_flags: u32,
    pub trace_ring: VecDeque<TraceRecord>,
    pub trace_cap: usize,
    pub event_categories: u32,
    pub stop_scanline: i32,
    pub stop_dot: i32,
    pub events_last: Vec<HwEvent>,
    pub events_cur: Vec<HwEvent>,
    pub cdl_fast_armed: [bool; FAST_SPACES],
    pub cdl_fast: [Vec<u8>; FAST_SPACES],
    pub cdl_extra: BTreeMap<u32, (bool, Vec<u8>)>,
    pub cdl_any: bool,
    pub last_z80_read: Option<(u32, u32)>,
    pub last_m68k_read: Option<(u32, u32)>,
}

impl Default for DebugState {
    fn default() -> Self {
        Self {
            trace_mask: 0,
            trace_flags: 0,
            trace_ring: VecDeque::new(),
            trace_cap: TRACE_CAP,
            event_categories: 0,
            stop_scanline: raster::NONE,
            stop_dot: raster::NONE,
            events_last: Vec::new(),
            events_cur: Vec::new(),
            cdl_fast_armed: [false; FAST_SPACES],
            cdl_fast: std::array::from_fn(|_| Vec::new()),
            cdl_extra: BTreeMap::new(),
            cdl_any: false,
            last_z80_read: None,
            last_m68k_read: None,
        }
    }
}

impl DebugState {
    /// Arms or disarms instruction trace capture for M68K (bit 0) and/or Z80 (bit 1).
    pub(crate) fn set_trace(&mut self, processor_mask: u32, flags: u32) {
        if flags & trace_cfg::CLEAR != 0 {
            self.trace_ring.clear();
        }
        self.trace_mask = processor_mask;
        self.trace_flags = flags & (trace_cfg::MEMORY | trace_cfg::REGISTERS);
        if processor_mask != 0 && self.trace_ring.capacity() < self.trace_cap {
            self.trace_ring.reserve(self.trace_cap - self.trace_ring.len());
        }
    }

    /// Copies up to `dst.len()` oldest buffered trace records out of the ring.
    pub(crate) fn pop_trace(&mut self, dst: &mut [TraceRecord]) -> usize {
        let take = dst.len().min(self.trace_ring.len());
        for (out, rec) in dst[..take].iter_mut().zip(self.trace_ring.drain(..take)) {
            *out = rec;
        }
        take
    }

    /// Validates categories and raster coordinates before arming hardware events.
    pub(crate) fn arm_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        let raster_ok = (stop_scanline == raster::NONE && stop_dot == raster::NONE)
            || (stop_scanline == raster::ANY && stop_dot >= 0)
            || (stop_scanline >= 0 && (stop_dot == raster::NONE || stop_dot >= 0));
        if categories & !hw_event::ALL != 0 || !raster_ok {
            return Err(status::NOT_SUPPORTED);
        }
        self.set_events(categories, stop_scanline, stop_dot);
        Ok(())
    }

    /// Arms or disarms hardware event logging and raster halt coordinates.
    pub(crate) fn set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) {
        self.event_categories = categories;
        self.stop_scanline = stop_scanline;
        self.stop_dot = stop_dot;
        if categories == 0 {
            self.events_cur.clear();
        }
    }

    /// Swaps current-frame events into last-frame snapshot and clears current buffer.
    pub(crate) fn rotate_events(&mut self) {
        if self.event_categories != 0 || !self.events_cur.is_empty() || !self.events_last.is_empty() {
            std::mem::swap(&mut self.events_last, &mut self.events_cur);
            self.events_cur.clear();
        }
    }

    /// Appends one hardware event if its category is enabled and within cap.
    #[inline]
    pub(crate) fn push_hw(&mut self, ev: HwEvent) {
        if self.event_categories & ev.category != 0 && self.events_cur.len() < MAX_EVENTS {
            self.events_cur.push(ev);
        }
    }

    /// Returns slice of recorded hardware events for LAST_FRAME or CURRENT_FRAME.
    pub(crate) fn events_slice(&self, which: u32) -> Result<&[HwEvent], i32> {
        match which {
            hw_events::LAST_FRAME => Ok(&self.events_last),
            hw_events::CURRENT_FRAME => Ok(&self.events_cur),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    /// Marks CDL bit flags for one address in a space if that space is armed.
    #[inline]
    pub(crate) fn mark_cdl(&mut self, space: u32, addr: u32, bits: u8) {
        let idx = space as usize;
        if idx < FAST_SPACES {
            if self.cdl_fast_armed[idx] {
                if let Some(cell) = self.cdl_fast[idx].get_mut(addr as usize) {
                    *cell |= bits;
                }
            }
        } else if let Some((armed, map)) = self.cdl_extra.get_mut(&space) {
            if *armed {
                if let Some(cell) = map.get_mut(addr as usize) {
                    *cell |= bits;
                }
            }
        }
    }

    /// Configures CDL tracking for a validated space and size.
    pub(crate) fn set_cdl(&mut self, space: u32, size: usize, flags: u32) {
        let arm = flags & cdl_cfg::ARM != 0;
        let clr = flags & cdl_cfg::CLEAR != 0;
        let idx = space as usize;
        if idx < FAST_SPACES {
            if clr {
                self.cdl_fast[idx].fill(0);
            }
            self.cdl_fast_armed[idx] = arm;
            if arm && self.cdl_fast[idx].len() != size {
                self.cdl_fast[idx].resize(size, 0);
            }
        } else {
            let entry = self.cdl_extra.entry(space).or_insert_with(|| (false, Vec::new()));
            if clr {
                entry.1.fill(0);
            }
            entry.0 = arm;
            if arm && entry.1.len() != size {
                entry.1.resize(size, 0);
            }
        }
        self.cdl_any = self.cdl_fast_armed.iter().any(|&a| a) || self.cdl_extra.values().any(|(a, _)| *a);
    }

    /// Returns CDL bitmap slice for a validated space (empty if never allocated).
    pub(crate) fn read_cdl(&self, space: u32) -> &[u8] {
        let idx = space as usize;
        if idx < FAST_SPACES {
            &self.cdl_fast[idx]
        } else {
            self.cdl_extra.get(&space).map_or(&[], |(_, v)| v.as_slice())
        }
    }

    /// Overwrites or bitwise-ORs CDL bytes into a validated space, allocating lazily.
    pub(crate) fn write_cdl(&mut self, space: u32, size: usize, address: u32, data: &[u8], mode: u32) -> usize {
        let idx = space as usize;
        let buf = if idx < FAST_SPACES {
            &mut self.cdl_fast[idx]
        } else {
            &mut self.cdl_extra.entry(space).or_insert_with(|| (false, Vec::new())).1
        };
        if buf.len() != size {
            buf.resize(size, 0);
        }
        let start = address as usize;
        if start >= size || data.is_empty() {
            return 0;
        }
        let n = data.len().min(size - start);
        let dst = &mut buf[start..start + n];
        if mode == cdl_write::OR {
            for (d, &s) in dst.iter_mut().zip(&data[..n]) {
                *d |= s;
            }
        } else {
            dst.copy_from_slice(&data[..n]);
        }
        n
    }
}

/// Computes current Genesis VDP (scanline, dot, dots_per_scanline) without mutating hardware.
pub(crate) fn raster_dot(hw: &Hw) -> (i32, i32, u32) {
    let dots = if hw.vdp.h40() { 420u32 } else { 342u32 };
    let dot = ((hw.dot() * dots as u64) / LINE) as i32;
    (hw.line as i32, dot.min(dots as i32 - 1), dots)
}

/// Builds `RasterPos` for the Genesis VDP beam state.
pub(crate) fn raster_pos(hw: &Hw, frames: i64) -> RasterPos {
    let (scanline, dot, dots) = raster_dot(hw);
    let mut flags = 0u32;
    if hw.line >= hw.vdp.vint_line() {
        flags |= raster::VBLANK;
    }
    if hw.vdp.timing().hblank(hw.dot()) {
        flags |= raster::HBLANK;
    }
    if hw.vdp.interlace != 0 && hw.vdp.odd {
        flags |= raster::ODD_FIELD;
    }
    if hw.vdp.display() {
        flags |= raster::DISPLAY_ENABLED;
    }
    RasterPos {
        size: std::mem::size_of::<RasterPos>() as u32,
        flags,
        frame: frames as u64,
        scanline,
        dot,
        total_scanlines: hw.vdp.lines(),
        dots_per_scanline: dots,
    }
}

/// Tests whether advancing beam position from `prev` to `cur` crossed the armed raster target.
pub(crate) fn check_raster_cross(prev: (i32, i32), cur: (i32, i32), total: i32, dots: u32, stop_line: i32, stop_dot: i32) -> u32 {
    if stop_line == raster::NONE || prev == cur {
        return 0;
    }
    let target_dot = if stop_dot == raster::NONE { 0 } else { stop_dot };
    if target_dot < 0 || target_dot >= dots as i32 || (stop_line >= 0 && stop_line >= total) {
        return 0;
    }
    let (l0, d0) = prev;
    let (l1, d1) = cur;
    let line_ok = |l: i32| stop_line == raster::ANY || stop_line == l;
    let crossed = if l0 == l1 {
        line_ok(l0) && d0 < target_dot && target_dot <= d1
    } else {
        let mut hit = (line_ok(l0) && d0 < target_dot) || (line_ok(l1) && target_dot <= d1);
        if !hit {
            let mut l = (l0 + 1) % total;
            while l != l1 {
                if line_ok(l) {
                    hit = true;
                    break;
                }
                l = (l + 1) % total;
            }
        }
        hit
    };
    if !crossed {
        return 0;
    }
    match (stop_line, stop_dot) {
        (raster::ANY, _) => stop::DOT,
        (_, raster::NONE) => stop::SCANLINE,
        _ => stop::SCANLINE | stop::DOT,
    }
}

/// Returns `(skip_fetches, data_words)` for PC-relative word/long operand reads in program space.
pub(in crate::genesis) fn m68k_pc_rel_plan(ir: u16, ext0: u16) -> (u8, u8) {
    let ea = ir & 0o77;
    if ea != 0o72 && ea != 0o73 {
        return (0, 0);
    }
    match ir >> 12 {
        0x2 => (1, 2),
        0x3 => (1, 1),
        0x4 => match ir & 0xFFC0 {
            0x44C0 | 0x46C0 => (1, 1),
            0x4C80 => (2, ext0.count_ones() as u8),
            0x4CC0 => (2, (ext0.count_ones() as u8).saturating_mul(2)),
            _ if (ir & 0xF1C0) == 0x4180 => (1, 1),
            _ => (0, 0),
        },
        0x8 | 0xC => {
            if (ir & 0x00C0) == 0x00C0 {
                (1, 1)
            } else if (ir & 0x0100) == 0 {
                match (ir >> 6) & 3 {
                    1 => (1, 1),
                    2 => (1, 2),
                    _ => (0, 0),
                }
            } else {
                (0, 0)
            }
        }
        0x9 | 0xB | 0xD => {
            if (ir & 0x00C0) == 0x00C0 {
                (1, if ir & 0x0100 != 0 { 2 } else { 1 })
            } else if (ir & 0x0100) == 0 {
                match (ir >> 6) & 3 {
                    1 => (1, 1),
                    2 => (1, 2),
                    _ => (0, 0),
                }
            } else {
                (0, 0)
            }
        }
        _ => (0, 0),
    }
}

/// Side-effect-free M68000 bus for pre-execution READ_BREAK detection.
struct ProbeM68kBus<'a> {
    hw: &'a Hw,
    reads: [(u32, u8); 16],
    read_count: usize,
    overlay: [(u32, u8); 8],
    overlay_count: usize,
    pc_rel_skip: u8,
    pc_rel_words: u8,
}

impl ProbeM68kBus<'_> {
    fn peek(&self, a: u32) -> u8 {
        let a = a & 0xFF_FFFF;
        for &(oa, ov) in self.overlay[..self.overlay_count].iter().rev() {
            if oa == a {
                return ov;
            }
        }
        self.hw.peek_m68k(a)
    }

    fn note_read(&mut self, a: u32, v: u8) {
        if self.read_count < self.reads.len() {
            self.reads[self.read_count] = (a & 0xFF_FFFF, v);
            self.read_count += 1;
        }
    }

    fn classify_data(&mut self, access: Access) -> bool {
        match access.function & 3 {
            1 => true,
            2 if access.size == Size::Byte => true,
            2 => {
                if self.pc_rel_skip > 0 {
                    self.pc_rel_skip -= 1;
                    false
                } else if self.pc_rel_words > 0 {
                    self.pc_rel_words -= 1;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

impl M68kBusTrait for ProbeM68kBus<'_> {
    fn read(&mut self, access: Access) -> u16 {
        let is_data = self.classify_data(access);
        match access.size {
            Size::Byte => {
                let b = self.peek(access.address);
                if is_data {
                    self.note_read(access.address, b);
                }
                b as u16
            }
            Size::Word => {
                let a = access.address & 0xFF_FFFE;
                let (hi, lo) = (self.peek(a), self.peek(a | 1));
                if is_data {
                    self.note_read(a, hi);
                    self.note_read(a | 1, lo);
                }
                ((hi as u16) << 8) | lo as u16
            }
        }
    }

    fn write(&mut self, access: Access, value: u16) {
        match access.size {
            Size::Byte => {
                if self.overlay_count < self.overlay.len() {
                    self.overlay[self.overlay_count] = (access.address & 0xFF_FFFF, value as u8);
                    self.overlay_count += 1;
                }
            }
            Size::Word => {
                let a = access.address & 0xFF_FFFE;
                if self.overlay_count + 2 <= self.overlay.len() {
                    self.overlay[self.overlay_count] = (a, (value >> 8) as u8);
                    self.overlay[self.overlay_count + 1] = (a | 1, value as u8);
                    self.overlay_count += 2;
                }
            }
        }
    }

    fn idle(&mut self, _clocks: u32) {}
    fn interrupt_level(&mut self) -> u8 {
        0
    }
    fn acknowledge(&mut self, _level: u8) -> Option<u8> {
        None
    }
}

/// Checks if the next M68000 instruction reads any byte inside a READ_BREAK range.
pub(in crate::genesis) fn check_m68k_read_ahead(cpu: &M68000, hw: &Hw, hooks: &mut Hooks) -> bool {
    let (pc_rel_skip, pc_rel_words) = m68k_pc_rel_plan(cpu.regs.prefetch[0], cpu.regs.prefetch[1]);
    let mut probe = cpu.clone();
    let mut pbus = ProbeM68kBus { hw, reads: [(0, 0); 16], read_count: 0, overlay: [(0, 0); 8], overlay_count: 0, pc_rel_skip, pc_rel_words };
    probe.step(&mut pbus);
    let pc = cpu.regs.pc & 0xFF_FFFF;
    let mut hit = false;
    for &(addr, val) in &pbus.reads[..pbus.read_count] {
        if hooks.note_read_ahead(M68KBUS_ID, addr, val, pc) {
            hit = true;
        }
        if let Some((sp, off)) = hw.resolve_m68k(addr) {
            if hooks.note_read_ahead(sp, off, val, pc) {
                hit = true;
            }
        }
    }
    hit
}

/// Lookup table of unprefixed Z80 instruction lengths encoded as 1..=3.
const Z80_LEN: [u8; 256] = {
    let mut t = [1u8; 256];
    let two = [0x06, 0x0E, 0x10, 0x16, 0x18, 0x1E, 0x20, 0x26, 0x28, 0x2E, 0x30, 0x36, 0x38, 0x3E, 0xC6, 0xCE, 0xD3, 0xD6, 0xDB, 0xDE, 0xE6, 0xEE, 0xF6, 0xFE];
    let three = [0x01, 0x11, 0x21, 0x22, 0x2A, 0x31, 0x32, 0x3A, 0xC2, 0xC3, 0xC4, 0xCA, 0xCC, 0xCD, 0xD2, 0xD4, 0xDA, 0xDC, 0xE2, 0xE4, 0xEA, 0xEC, 0xF2, 0xF4, 0xFA, 0xFC];
    let mut i = 0;
    while i < two.len() { t[two[i]] = 2; i += 1; }
    i = 0;
    while i < three.len() { t[three[i]] = 3; i += 1; }
    t
};

/// Computes Z80 opcode + operand length at `pc` using compact lookup table.
pub(in crate::genesis) fn z80_op_bytes(hw: &Hw, pc: u16) -> u8 {
    let mut n = 0u16;
    let mut indexed = false;
    while n < 7 {
        let b = hw.peek_z80(pc.wrapping_add(n));
        if b == 0xDD || b == 0xFD {
            indexed = true;
            n += 1;
            continue;
        }
        if b == 0xCB {
            return (n + 2 + indexed as u16).min(8) as u8;
        }
        if b == 0xED {
            let b2 = hw.peek_z80(pc.wrapping_add(n + 1));
            let w = if (b2 & 0xC7) == 0x43 { 4 } else { 2 };
            return (n + w).min(8) as u8;
        }
        let hl_indirect = indexed && (b != 0x76 && ((b & 0xC7) == 0x46 || (b & 0xF8) == 0x70 || (b & 0xC7) == 0x86) || matches!(b, 0x34..=0x36));
        return (n + Z80_LEN[b as usize] as u16 + hl_indirect as u16).min(8) as u8;
    }
    8
}

/// Side-effect-free Z80 probe bus for Genesis sound CPU READ_BREAK detection.
struct ProbeZ80Bus<'a> {
    hw: &'a Hw,
    fetch_left: u8,
    reads: [u16; 8],
    read_count: usize,
}

impl Z80BusTrait for ProbeZ80Bus<'_> {
    fn fetch(&mut self, address: u16, _refresh: u16) -> u8 {
        self.fetch_left = self.fetch_left.saturating_sub(1);
        self.hw.peek_z80(address)
    }
    fn read(&mut self, address: u16) -> u8 {
        if self.fetch_left > 0 {
            self.fetch_left -= 1;
        } else if self.read_count < self.reads.len() {
            self.reads[self.read_count] = address;
            self.read_count += 1;
        }
        self.hw.peek_z80(address)
    }
    fn write(&mut self, _address: u16, _value: u8) {}
    fn input(&mut self, _port: u16) -> u8 {
        0xFF
    }
    fn output(&mut self, _port: u16, _value: u8) {}
    fn idle(&mut self, _t: u32) {}
    fn int_line(&mut self) -> bool {
        false
    }
    fn nmi_edge(&mut self) -> bool {
        false
    }
    fn acknowledge(&mut self) -> u8 {
        0xFF
    }
}

/// Checks if the next Z80 instruction reads any byte inside a READ_BREAK range.
pub(in crate::genesis) fn check_z80_read_ahead(z80: &Z80Cpu, hw: &Hw, hooks: &mut Hooks, insn_len: u8) -> bool {
    let mut probe = z80.clone();
    let mut pbus = ProbeZ80Bus { hw, fetch_left: insn_len, reads: [0; 8], read_count: 0 };
    probe.step(&mut pbus);
    let pc = z80.regs.pc as u32;
    let mut hit = false;
    for &addr in &pbus.reads[..pbus.read_count] {
        let val = hw.peek_z80(addr);
        if hooks.note_read_ahead(Z80BUS_ID, addr as u32, val, pc) {
            hit = true;
        }
        if let Some((sp, off)) = hw.resolve_z80(addr) {
            if hooks.note_read_ahead(sp, off, val, pc) {
                hit = true;
            }
        }
    }
    hit
}

/// Snapshots 8 primary registers for M68K (D0..D3, A0, A1, A7, SR) or Z80 (AF..SP, PC).
pub(in crate::genesis) fn m68k_reg_snapshot(r: &beryl_m68k::Registers) -> ([u8; 8], [u64; 8]) {
    ([0, 1, 2, 3, 8, 9, 15, 17], [r.d[0] as u64, r.d[1] as u64, r.d[2] as u64, r.d[3] as u64, r.a[0] as u64, r.a[1] as u64, r.a[7] as u64, r.sr as u64])
}

/// Snapshots 8 primary Z80 registers for trace records.
pub(in crate::genesis) fn z80_reg_snapshot(r: &beryl_z80::Registers) -> ([u8; 8], [u64; 8]) {
    ([0, 1, 2, 3, 8, 9, 10, 11], [r.af as u64, r.bc as u64, r.de as u64, r.hl as u64, r.ix as u64, r.iy as u64, r.sp as u64, r.pc as u64])
}

/// Marks active Genesis VDP plane, sprite, tile, CRAM, and VSRAM bytes as DRAWN_PPU in CDL.
pub(crate) fn mark_drawn_ppu(hw: &Hw, dbg: &mut DebugState) {
    let vram_on = dbg.cdl_fast_armed[VRAM_ID as usize];
    let cram_on = dbg.cdl_fast_armed[CRAM_ID as usize];
    let vsram_on = dbg.cdl_fast_armed[VSRAM_ID as usize];
    if (!vram_on && !cram_on && !vsram_on) || !hw.draw || !hw.vdp.display() {
        return;
    }
    let vdp = &hw.vdp;
    let mark_tile = |dbg: &mut DebugState, tile: u32| {
        let base = (tile & 0x7FF) * 32;
        for b in 0..32u32 {
            dbg.mark_cdl(VRAM_ID, (base + b) & 0xFFFF, cdl::DRAWN_PPU as u8);
        }
    };
    let mut pal_used = 0u8;
    if vdp.regs[1] & 4 != 0 {
        let cols = match vdp.regs[16] & 3 {
            1 => 64u32,
            3 => 128u32,
            _ => 32u32,
        };
        let rows = match (vdp.regs[16] >> 4) & 3 {
            1 => 64u32,
            3 => 128u32,
            _ => 32u32,
        };
        let cells = (cols * rows).min(4096);
        let plane_a = ((vdp.regs[2] as u32 & 0x38) << 10) & 0xFFFF;
        let plane_b = ((vdp.regs[4] as u32 & 0x07) << 13) & 0xFFFF;
        for base in [plane_a, plane_b] {
            for i in 0..cells {
                let addr = (base + i * 2) & 0xFFFF;
                let w = ((vdp.vram[addr as usize] as u16) << 8) | vdp.vram[(addr as usize + 1) & 0xFFFF] as u16;
                if vram_on {
                    dbg.mark_cdl(VRAM_ID, addr, cdl::DRAWN_PPU as u8);
                    dbg.mark_cdl(VRAM_ID, (addr + 1) & 0xFFFF, cdl::DRAWN_PPU as u8);
                    mark_tile(dbg, (w & 0x7FF) as u32);
                }
                pal_used |= 1 << ((w >> 13) & 3);
            }
        }
        let sat_base = ((vdp.regs[5] as u32 & if vdp.h40() { 0x7E } else { 0x7F }) << 9) & 0xFFFF;
        let max_spr = if vdp.h40() { 80u32 } else { 64u32 };
        let mut idx = 0u32;
        for _ in 0..max_spr {
            let entry = (sat_base + idx * 8) & 0xFFFF;
            let size_link = vdp.vram[(entry as usize + 2) & 0xFFFF];
            let next_link = vdp.vram[(entry as usize + 3) & 0xFFFF] & 0x7F;
            let attr = ((vdp.vram[(entry as usize + 4) & 0xFFFF] as u16) << 8) | vdp.vram[(entry as usize + 5) & 0xFFFF] as u16;
            if vram_on {
                for b in 0..8u32 {
                    dbg.mark_cdl(VRAM_ID, (entry + b) & 0xFFFF, cdl::DRAWN_PPU as u8);
                }
                let sw = ((size_link >> 2) & 3) as u32 + 1;
                let sh = (size_link & 3) as u32 + 1;
                let t0 = (attr & 0x7FF) as u32;
                for t in 0..(sw * sh) {
                    mark_tile(dbg, t0 + t);
                }
            }
            pal_used |= 1 << ((attr >> 13) & 3);
            if next_link == 0 || next_link as u32 >= max_spr {
                break;
            }
            idx = next_link as u32;
        }
        if cram_on {
            for pal in 0..4u32 {
                if pal_used & (1 << pal) != 0 {
                    for b in 0..32u32 {
                        dbg.mark_cdl(CRAM_ID, pal * 32 + b, cdl::DRAWN_PPU as u8);
                    }
                }
            }
        }
        if vsram_on {
            let cols_v = if vdp.regs[11] & 4 != 0 { 40u32 } else { 2u32 };
            for b in 0..(cols_v * 2) {
                dbg.mark_cdl(VSRAM_ID, b, cdl::DRAWN_PPU as u8);
            }
        }
    }
}

type RegList = Vec<(&'static str, u32, i64)>;

const VDP_REG_NAMES: [&str; 24] = [
    "Reg00", "Reg01", "Reg02", "Reg03", "Reg04", "Reg05", "Reg06", "Reg07",
    "Reg08", "Reg09", "Reg0A", "Reg0B", "Reg0C", "Reg0D", "Reg0E", "Reg0F",
    "Reg10", "Reg11", "Reg12", "Reg13", "Reg14", "Reg15", "Reg16", "Reg17",
];

const YM_CH_NAMES: [&str; 30] = [
    "Freq0", "Freq1", "Freq2", "Freq3", "Freq4", "Freq5",
    "Block0", "Block1", "Block2", "Block3", "Block4", "Block5",
    "Algo0", "Algo1", "Algo2", "Algo3", "Algo4", "Algo5",
    "Fb0", "Fb1", "Fb2", "Fb3", "Fb4", "Fb5",
    "Pan0", "Pan1", "Pan2", "Pan3", "Pan4", "Pan5",
];

/// Builds a Genesis hardware unit's name, kind, and live register snapshot.
fn hw_unit(hw: &Hw, id: u32) -> Option<(&'static str, &'static str, RegList)> {
    Some(match id {
        VDP_UNIT => {
            let v = &hw.vdp;
            let mut r: RegList = VDP_REG_NAMES.iter().enumerate().map(|(i, &n)| (n, 8, v.regs[i] as i64)).collect();
            let status = v.status_peek(hw.line, hw.dot());
            r.extend([
                ("Status", 16, status as i64),
                ("Address", 16, v.address as i64),
                ("Code", 6, (v.code & 0x3F) as i64),
                ("Pending", 1, v.pending as i64),
                ("Line", 9, hw.line as i64),
                ("Lines", 10, v.lines() as i64),
                ("H40", 1, v.h40() as i64),
                ("Display", 1, v.display() as i64),
                ("VIntPending", 1, v.vint_pending as i64),
                ("HIntPending", 1, v.hint_pending as i64),
                ("HIntCounter", 8, v.hint_counter as i64),
                ("FifoCount", 3, v.fifo_count as i64),
                ("Interlace", 2, v.interlace as i64),
                ("OddField", 1, v.odd as i64),
                ("ReadBuf", 16, v.read_buf as i64),
            ]);
            ("VDP", "video", r)
        }
        YM2612_UNIT => {
            let y = &hw.sound.ym;
            let timer_a = ((y.regs[0][0x24] as u16) << 2) | (y.regs[0][0x25] & 3) as u16;
            let mut r: RegList = vec![
                ("Address", 8, y.address as i64),
                ("Part", 1, y.part as i64),
                ("Status", 8, y.read(0, hw.clock) as i64),
                ("Lfo", 4, (y.regs[0][0x22] & 0x0F) as i64),
                ("TimerA", 10, timer_a as i64),
                ("TimerB", 8, y.regs[0][0x26] as i64),
                ("TimerCtrl", 8, y.control as i64),
                ("DacData", 8, y.regs[0][0x2A] as i64),
                ("DacEnable", 1, ((y.regs[0][0x2B] >> 7) & 1) as i64),
                ("KeyOn", 8, y.regs[0][0x28] as i64),
                ("Held", 1, y.held as i64),
            ];
            let mut ch_vals: Vec<(u32, i64)> = Vec::with_capacity(30);
            for ch in 0..6 {
                let (p, c) = (ch / 3, ch % 3);
                ch_vals.push((11, (y.regs[p][0xA0 + c] as i64) | ((y.regs[p][0xA4 + c] as i64 & 7) << 8)));
            }
            for ch in 0..6 {
                let (p, c) = (ch / 3, ch % 3);
                ch_vals.push((3, ((y.regs[p][0xA4 + c] >> 3) & 7) as i64));
            }
            for ch in 0..6 {
                let (p, c) = (ch / 3, ch % 3);
                ch_vals.push((3, (y.regs[p][0xB0 + c] & 7) as i64));
            }
            for ch in 0..6 {
                let (p, c) = (ch / 3, ch % 3);
                ch_vals.push((3, ((y.regs[p][0xB0 + c] >> 3) & 7) as i64));
            }
            for ch in 0..6 {
                let (p, c) = (ch / 3, ch % 3);
                ch_vals.push((2, ((y.regs[p][0xB4 + c] >> 6) & 3) as i64));
            }
            r.extend(YM_CH_NAMES.iter().zip(ch_vals).map(|(&n, (b, v))| (n, b, v)));
            ("YM2612", "audio", r)
        }
        PSG_UNIT => {
            let p = &hw.sound.psg;
            let mut regs = Vec::with_capacity(9);
            for (name, &val) in ["Tone0", "Tone1", "Tone2"].into_iter().zip(&p.tone) {
                regs.push((name, 10, val as i64));
            }
            regs.push(("Noise", 3, p.noise as i64));
            for (name, &val) in ["Volume0", "Volume1", "Volume2", "Volume3"].into_iter().zip(&p.volume) {
                regs.push((name, 4, val as i64));
            }
            regs.push(("Latch", 3, p.latch as i64));
            ("PSG", "audio", regs)
        }
        DMA_UNIT => {
            let v = &hw.vdp;
            let (mode, rem) = match v.dma {
                Dma::None => (0, 0),
                Dma::Bus { left, .. } => (1, left),
                Dma::FillWait => (2, 0),
                Dma::Fill { left, .. } => (3, left),
                Dma::Copy { left, .. } => (4, left),
            };
            let length = ((v.regs[20] as u32) << 8) | v.regs[19] as u32;
            let source = ((v.regs[23] as u32 & 0x7F) << 17) | ((v.regs[22] as u32) << 9) | ((v.regs[21] as u32) << 1);
            ("DMA", "dma", vec![
                ("Active", 1, (mode != 0) as i64),
                ("Mode", 3, mode),
                ("Length", 16, length as i64),
                ("Source", 24, source as i64),
                ("SourceMode", 2, ((v.regs[23] >> 6) & 3) as i64),
                ("Remaining", 17, rem as i64),
            ])
        }
        Z80CTL_UNIT => ("Bus", "bus", vec![
            ("Z80BusReq", 16, (hw.z80_busreq as i64) << 8),
            ("Reset", 1, hw.z80_reset as i64),
            ("Bank", 9, (hw.z80_bank & 0x1FF) as i64),
            ("Version", 8, hw.io.version as i64),
            ("TmssUnlocked", 1, hw.tmss_unlocked as i64),
            ("IoData1", 8, hw.io.data[0] as i64),
            ("IoData2", 8, hw.io.data[1] as i64),
            ("IoCtrl1", 8, hw.io.ctrl[0] as i64),
            ("IoCtrl2", 8, hw.io.ctrl[1] as i64),
        ]),
        _ => return None,
    })
}

/// Lists all Genesis hardware units in ascending ID order.
pub(crate) fn units(hw: &Hw) -> Vec<Unit> {
    (VDP_UNIT..=Z80CTL_UNIT)
        .filter_map(|id| {
            hw_unit(hw, id).map(|(name, kind, r)| Unit {
                id,
                name: name.to_owned(),
                kind: kind.to_owned(),
                registers: r.into_iter().map(|(n, bits, _)| (n.to_owned(), bits)).collect(),
            })
        })
        .collect()
}

/// Reads register values for a Genesis hardware unit.
pub(crate) fn unit_values(hw: &Hw, id: u32) -> Option<Vec<i64>> {
    hw_unit(hw, id).map(|(_, _, r)| r.into_iter().map(|(_, _, v)| v).collect())
}

/// Writes register `index` on M68K (0), Z80 (1), or a Genesis hardware unit (256..=260).
pub(crate) fn set_register(cpu: &mut M68000, z80: &mut Z80Cpu, hw: &mut Hw, processor: u32, index: u32, value: u64) -> Result<(), i32> {
    match processor {
        M68K => {
            let r = &mut cpu.regs;
            match index {
                0..=7 => r.d[index as usize] = value as u32,
                8..=15 => r.a[(index - 8) as usize] = value as u32,
                16 => {
                    let pc = value as u32;
                    r.pc = pc;
                    let a = pc & 0xFF_FFFE;
                    r.prefetch[0] = ((hw.peek_m68k(a) as u16) << 8) | hw.peek_m68k(a.wrapping_add(1)) as u16;
                    let b = a.wrapping_add(2) & 0xFF_FFFE;
                    r.prefetch[1] = ((hw.peek_m68k(b) as u16) << 8) | hw.peek_m68k(b.wrapping_add(1)) as u16;
                }
                17 => {
                    let was_sup = r.supervisor();
                    r.sr = value as u16;
                    if r.supervisor() != was_sup {
                        std::mem::swap(&mut r.a[7], &mut r.other_sp);
                    }
                }
                18 => {
                    if r.supervisor() {
                        r.other_sp = value as u32;
                    } else {
                        r.a[7] = value as u32;
                    }
                }
                19 => {
                    if r.supervisor() {
                        r.a[7] = value as u32;
                    } else {
                        r.other_sp = value as u32;
                    }
                }
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        Z80 => {
            let r = &mut z80.regs;
            let pairs = [&mut r.af, &mut r.bc, &mut r.de, &mut r.hl, &mut r.af_, &mut r.bc_, &mut r.de_, &mut r.hl_, &mut r.ix, &mut r.iy, &mut r.sp, &mut r.pc];
            if let Some(slot) = pairs.into_iter().nth(index as usize) {
                *slot = value as u16;
                return Ok(());
            }
            match index {
                12 => r.i = value as u8,
                13 => r.r = value as u8,
                14 => r.wz = value as u16,
                15 => r.im = (value & 3) as u8,
                16 => r.iff1 = (value & 1) != 0,
                17 => r.iff2 = (value & 1) != 0,
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        VDP_UNIT => {
            let v = &mut hw.vdp;
            match index {
                0..=23 => {
                    v.regs[index as usize] = value as u8;
                    if index == 0 {
                        v.palette_dirty = true;
                    }
                }
                24 | 28 | 29 | 30 | 31 | 35 | 36 | 37 => return Err(status::READ_ONLY),
                25 => v.address = value as u16,
                26 => v.code = (value & 0x3F) as u8,
                27 => v.pending = (value & 1) != 0,
                32 => v.vint_pending = (value & 1) != 0,
                33 => v.hint_pending = (value & 1) != 0,
                34 => v.hint_counter = value as u8,
                38 => v.read_buf = value as u16,
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        YM2612_UNIT => {
            let y = &mut hw.sound.ym;
            match index {
                0 => y.address = value as u8,
                1 => y.part = (value & 1) as u8,
                2 | 10 => return Err(status::READ_ONLY),
                3 => y.regs[0][0x22] = (value & 0x0F) as u8,
                4 => {
                    let v = (value & 0x3FF) as u16;
                    y.regs[0][0x24] = (v >> 2) as u8;
                    y.regs[0][0x25] = (v & 3) as u8;
                }
                5 => y.regs[0][0x26] = value as u8,
                6 => y.control = value as u8,
                7 => y.regs[0][0x2A] = value as u8,
                8 => y.regs[0][0x2B] = (y.regs[0][0x2B] & !0x80) | (((value & 1) as u8) << 7),
                9 => y.regs[0][0x28] = value as u8,
                11..=16 => {
                    let ch = (index - 11) as usize;
                    let (p, c) = (ch / 3, ch % 3);
                    let f = value & 0x7FF;
                    y.regs[p][0xA0 + c] = f as u8;
                    y.regs[p][0xA4 + c] = (y.regs[p][0xA4 + c] & !7) | ((f >> 8) as u8 & 7);
                }
                17..=22 => {
                    let ch = (index - 17) as usize;
                    let (p, c) = (ch / 3, ch % 3);
                    y.regs[p][0xA4 + c] = (y.regs[p][0xA4 + c] & !0x38) | (((value & 7) as u8) << 3);
                }
                23..=28 => {
                    let ch = (index - 23) as usize;
                    let (p, c) = (ch / 3, ch % 3);
                    y.regs[p][0xB0 + c] = (y.regs[p][0xB0 + c] & !7) | (value as u8 & 7);
                }
                29..=34 => {
                    let ch = (index - 29) as usize;
                    let (p, c) = (ch / 3, ch % 3);
                    y.regs[p][0xB0 + c] = (y.regs[p][0xB0 + c] & !0x38) | (((value & 7) as u8) << 3);
                }
                35..=40 => {
                    let ch = (index - 35) as usize;
                    let (p, c) = (ch / 3, ch % 3);
                    y.regs[p][0xB4 + c] = (y.regs[p][0xB4 + c] & !0xC0) | (((value & 3) as u8) << 6);
                }
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        PSG_UNIT => {
            let p = &mut hw.sound.psg;
            match index {
                0..=2 => p.tone[index as usize] = (value & 0x3FF) as u16,
                3 => p.noise = (value & 7) as u8,
                4..=7 => p.volume[(index - 4) as usize] = (value & 0x0F) as u8,
                8 => p.latch = (value & 7) as u8,
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        DMA_UNIT => {
            let v = &mut hw.vdp;
            match index {
                0 | 1 | 5 => return Err(status::READ_ONLY),
                2 => {
                    let len = value as u16;
                    v.regs[19] = len as u8;
                    v.regs[20] = (len >> 8) as u8;
                }
                3 => {
                    let src = (value as u32) & 0xFF_FFFE;
                    v.regs[21] = (src >> 1) as u8;
                    v.regs[22] = (src >> 9) as u8;
                    v.regs[23] = (v.regs[23] & 0x80) | ((src >> 17) as u8 & 0x7F);
                }
                4 => v.regs[23] = (v.regs[23] & 0x3F) | (((value & 3) as u8) << 6),
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        Z80CTL_UNIT => match index {
            0 => {
                hw.z80_busreq = (value & 0x0101) != 0;
                Ok(())
            }
            1 => {
                hw.z80_reset = (value & 1) != 0;
                Ok(())
            }
            2 => {
                hw.z80_bank = (value & 0x1FF) as u16;
                Ok(())
            }
            3 | 4 => Err(status::READ_ONLY),
            5 => {
                hw.io.data[0] = value as u8;
                Ok(())
            }
            6 => {
                hw.io.data[1] = value as u8;
                Ok(())
            }
            7 => {
                hw.io.ctrl[0] = value as u8;
                Ok(())
            }
            8 => {
                hw.io.ctrl[1] = value as u8;
                Ok(())
            }
            _ => Err(status::NOT_SUPPORTED),
        },
        _ => Err(status::NOT_SUPPORTED),
    }
}

/// Emits an IRQ hardware event for M68K or Z80 when armed.
pub(in crate::genesis) fn note_irq_event(dbg: &mut DebugState, hw: &Hw, processor: u8, vector: u32, pc: u32) {
    if dbg.event_categories & hw_event::IRQ == 0 {
        return;
    }
    let (scanline, dot, _) = raster_dot(hw);
    dbg.push_hw(HwEvent {
        size: std::mem::size_of::<HwEvent>() as u32,
        category: hw_event::IRQ,
        scanline,
        dot,
        address: vector,
        value: vector,
        pc,
        processor,
        channel: 0xFF,
        width: 0,
        flags: 0,
    });
}

/// Builds a `TraceRecord` for M68K (0) or Z80 (1).
#[allow(clippy::too_many_arguments)]
pub(in crate::genesis) fn build_trace(
    processor: u8,
    flags: u32,
    cycle: u64,
    pc: u64,
    scanline: i32,
    dot: i32,
    insn_len: u8,
    insn_bytes: [u8; 8],
    mem: Option<(u8, u64, u64, u32)>,
    regs: Option<([u8; 8], [u64; 8])>,
) -> TraceRecord {
    let (mem_space, mem_addr, mem_value, mem_flags) = mem.unwrap_or((0xFF, 0, 0, 0));
    let (reg_count, reg_indices, reg_vals) = match regs {
        Some((idx, vals)) => (8, idx, vals),
        None => (0, [0; 8], [0; 8]),
    };
    TraceRecord {
        size: std::mem::size_of::<TraceRecord>() as u32,
        flags: flags | mem_flags,
        cycle,
        pc,
        mem_addr,
        mem_value,
        scanline,
        dot,
        disasm_flags: disasm::AUTO,
        processor,
        insn_len,
        reg_count,
        mem_space,
        insn_bytes,
        reg_indices,
        regs: reg_vals,
    }
}

/// The spaces a store is reported in: the two buses, and the RAMs a store through either lands in.
pub(crate) fn reports_stores(space: u32) -> bool {
    matches!(space, M68KBUS_ID | Z80BUS_ID | crate::genesis::WRAM_ID | crate::genesis::Z80RAM_ID)
}

/// Returns true for spaces whose reads are reported via `DEBUG_READS`.
pub(crate) fn reports_loads(space: u32) -> bool {
    matches!(space, M68KBUS_ID | Z80BUS_ID | crate::genesis::ROM_ID | crate::genesis::SRAM_ID | crate::genesis::WRAM_ID | crate::genesis::Z80RAM_ID)
}

/// A space's byte order where it is not the system's (core ABI 1.14): the Z80's RAM and bus hold its words low byte first.
/// The bus's bank window, `$8000` up, shows the 68000's space, whose own words read right through `M68KBUS` (Nephrite_Native.md §66.5).
pub(crate) fn byte_order(space: u32) -> Option<&'static str> {
    matches!(space, Z80BUS_ID | crate::genesis::Z80RAM_ID).then_some(emusen_native::core::BYTE_ORDER_LITTLE)
}

impl Hw {
    /// A byte of the 68000's space as a debugger reads it: the cartridge, the Z80's RAM and the 68000's RAM as the bus
    /// gives them; the ports, whose reads change what they read, and unmapped addresses as $FF.
    pub(crate) fn peek_m68k(&self, a: u32) -> u8 {
        let a = a & 0xFF_FFFF;
        match a {
            0x00_0000..=0x3F_FFFF if self.cart.answers(a) => self.cart.read8(a),
            0xA0_0000..=0xA0_3FFF => self.zram[a as usize & 0x1FFF],
            0xE0_0000..=0xFF_FFFF => self.wram[a as usize & 0xFFFF],
            _ => 0xFF,
        }
    }

    /// A byte of the Z80's space as a debugger reads it: its RAM, and through the bank window the 68000's space; the
    /// YM2612, the bank register, the PSG and the VDP as $FF.
    pub(crate) fn peek_z80(&self, a: u16) -> u8 {
        match a {
            0x0000..=0x3FFF => self.zram[a as usize & 0x1FFF],
            0x8000..=0xFFFF => {
                let at = (self.z80_bank as u32) << 15 | (a as u32 & 0x7FFF);
                if (0xA0_0000..=0xA0_FFFF).contains(&at) { 0xFF } else { self.peek_m68k(at) }
            }
            _ => 0xFF,
        }
    }

    /// Resolves a 68000 address to its backing (space_id, offset) without side effects.
    pub(in crate::genesis) fn resolve_m68k(&self, a: u32) -> Option<(u32, u32)> {
        let a = a & 0xFF_FFFF;
        match a {
            0x00_0000..=0x3F_FFFF => self.cart.resolve_read(a),
            0xA0_0000..=0xA0_3FFF => Some((Z80RAM_ID, a & 0x1FFF)),
            0xE0_0000..=0xFF_FFFF => Some((WRAM_ID, a & 0xFFFF)),
            _ => None,
        }
    }

    /// Resolves a Z80 address to its backing (space_id, offset) without side effects.
    pub(in crate::genesis) fn resolve_z80(&self, a: u16) -> Option<(u32, u32)> {
        match a {
            0x0000..=0x3FFF => Some((Z80RAM_ID, (a & 0x1FFF) as u32)),
            0x8000..=0xFFFF => {
                let at = ((self.z80_bank as u32) << 15) | (a as u32 & 0x7FFF);
                if (0xA0_0000..=0xA0_FFFF).contains(&at) { None } else { self.resolve_m68k(at) }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::Machine;
    use crate::media::Media;

    fn w(words: &[u16]) -> Vec<u8> {
        words.iter().flat_map(|x| x.to_be_bytes()).collect()
    }

    /// A cartridge whose code sets D0, D1 and A0, calls a routine at $300 and loops.
    fn machine() -> Machine {
        let mut r = vec![0xFFu8; 0x1_0000];
        r[0..8].copy_from_slice(&w(&[0x00FF, 0xFE00, 0x0000, 0x0200]));
        r[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
        let code = w(&[0x7005, 0x223C, 0x1234, 0x5678, 0x41F9, 0x00FF, 0x0000, 0x4EB9, 0x0000, 0x0300, 0x60FE]);
        r[0x200..0x200 + code.len()].copy_from_slice(&code);
        r[0x300..0x302].copy_from_slice(&w(&[0x4E75]));
        let mut m = Machine::new(&r, Media::read(&r));
        m.advance();
        m
    }

    /// A 68000 that calls a routine at $300 in a loop, the routine counting in D2; a Z80 out of reset that counts in A
    /// and jumps back, from its RAM.
    fn looping() -> Machine {
        let mut r = vec![0xFFu8; 0x1_0000];
        r[0..8].copy_from_slice(&w(&[0x00FF, 0xFE00, 0x0000, 0x0200]));
        r[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
        r[0x200..0x20C].copy_from_slice(&w(&[0x7005, 0x4EB9, 0x0000, 0x0300, 0x60F8, 0x4E71]));
        r[0x300..0x304].copy_from_slice(&w(&[0x5282, 0x4E75]));
        let mut m = Machine::new(&r, Media::read(&r));
        m.hw_mut().zram[..4].copy_from_slice(&[0x3C, 0xC3, 0x00, 0x00]);
        (m.hw_mut().z80_reset, m.hw_mut().z80_busreq) = (false, false);
        m
    }

    fn state(m: &Machine) -> Vec<u8> {
        use emusen_native::ffi::StateMachine;
        let mut v = vec![0; m.state_size()];
        let n = m.save_state(&mut v).unwrap();
        v.truncate(n);
        v
    }

    fn run_out(m: &mut Machine) -> u32 {
        let mut stops = 0;
        while m.run_frame_debug(emusen_native::debug::run::UNCHECKED | emusen_native::debug::run::CONTINUE) != 0 {
            stops += 1;
        }
        stops
    }

    // Every table armed with nothing to hit gives the plain frame, picture and state (the kit's C15, on both processors).
    #[test]
    fn an_armed_frame_with_nothing_to_hit_is_the_plain_frame() {
        use emusen_native::debug::flag;
        let (mut a, mut b) = (looping(), looping());
        b.hooks.configure(flag::CALLS | flag::WRITES | flag::PROFILING | 1 << flag::COVERAGE | 1 << (flag::COVERAGE + 1), i32::MIN, -1);
        b.hooks.set_breakpoints(&[-2, -2]);
        b.z80_breakpoints = vec![(-2, -2)];
        for _ in 0..3 {
            a.advance();
            assert_eq!(b.run_frame_debug(0), 0);
            assert_eq!((state(&b), &b.picture), (state(&a), &a.picture));
        }
        let mut covered = 0;
        assert!(emusen_native::debug::drain_coverage(&mut b.hooks, 1, &mut vec![0; 1 << 13], &mut covered) > 0 && covered > 0, "the Z80's steps are recorded");
        assert!(b.hooks.calls_log.iter().any(|c| c.target == 0x300), "the 68000's calls are logged");
    }

    // A 68000 breakpoint stops in front of its instruction on processor 0, and an unchecked resume runs past it.
    #[test]
    fn a_68000_breakpoint_stops_in_front_of_its_instruction() {
        let mut m = looping();
        m.hooks.set_breakpoints(&[0x300, 0x300]);
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!((m.debug_stopped, m.debug_pc(M68K)), (M68K, Some(0x300)));
        let d2 = m.cpu().regs.d[2];
        assert_eq!(m.run_frame_debug(emusen_native::debug::run::UNCHECKED | emusen_native::debug::run::CONTINUE), stop::BREAKPOINT);
        assert_eq!((m.debug_pc(M68K), m.cpu().regs.d[2]), (Some(0x300), d2 + 1), "one pass of the routine between the stops");
        assert_eq!(m.frames, 0, "the frame stays open");
    }

    // A Z80 breakpoint stops in front of its instruction on processor 1, the 68000 left where it was, and resumes the same way.
    #[test]
    fn a_z80_breakpoint_stops_in_front_of_its_instruction() {
        let mut m = looping();
        m.z80_breakpoints = vec![(1, 1)];
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!((m.debug_stopped, m.debug_pc(Z80)), (Z80, Some(1)));
        let (a, main_pc) = (m.z80().regs.af >> 8, m.debug_pc(M68K));
        assert_eq!(m.run_frame_debug(emusen_native::debug::run::UNCHECKED | emusen_native::debug::run::CONTINUE), stop::BREAKPOINT);
        assert_eq!((m.debug_stopped, m.debug_pc(Z80), m.z80().regs.af >> 8), (Z80, Some(1), (a + 1) & 0xFF));
        assert!(m.hw().z80_clock <= m.hw().clock, "the Z80 stopped behind the 68000");
        let _ = main_pc;
    }

    // Stops on either processor, each resumed, leave the frame as a plain one makes it: the Z80 finishes its turn first.
    #[test]
    fn a_frame_stopped_and_resumed_is_the_plain_frame() {
        let (mut a, mut b) = (looping(), looping());
        b.hooks.set_breakpoints(&[0x300, 0x300]);
        b.z80_breakpoints = vec![(0, 0)];
        for _ in 0..2 {
            a.advance();
            assert!(run_out(&mut b) > 100);
            assert_eq!((state(&b), &b.picture), (state(&a), &a.picture));
        }
    }

    // EACH stops in front of every 68000 instruction, and each unchecked step moves the machine by one.
    #[test]
    fn each_stops_in_front_of_every_68000_instruction() {
        use emusen_native::debug::{flag, run};
        let mut m = looping();
        m.hooks.configure(flag::EACH, i32::MIN, -1);
        assert_eq!(m.run_frame_debug(0), stop::EACH);
        let mut seen = Vec::new();
        for _ in 0..6 {
            seen.push(m.debug_pc(M68K).unwrap());
            assert_eq!(m.run_frame_debug(run::UNCHECKED | run::CONTINUE), stop::EACH);
        }
        let start = seen.iter().position(|&p| p == 0x300).unwrap();
        assert_eq!(&seen[start..start + 4], [0x300, 0x302, 0x208, 0x202], "ADDQ, RTS, BRA, JSR");
    }

    /// The vertical interrupt on, then a call in a loop to a routine that counts in D2 and stores it at $FF0020; the
    /// interrupt's handler returns at once. The Z80 counts in A and stores it at $0100 of its RAM.
    fn calls() -> Machine {
        let mut r = vec![0xFFu8; 0x1_0000];
        r[0..8].copy_from_slice(&w(&[0x00FF, 0xFE00, 0x0000, 0x0200]));
        r[0x78..0x7C].copy_from_slice(&w(&[0x0000, 0x0400]));
        r[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
        let main = w(&[0x33FC, 0x8164, 0x00C0, 0x0004, 0x027C, 0xF8FF, 0x4EB9, 0x0000, 0x0300, 0x60F8]);
        r[0x200..0x200 + main.len()].copy_from_slice(&main);
        r[0x300..0x30A].copy_from_slice(&w(&[0x5282, 0x13C2, 0x00FF, 0x0020, 0x4E75]));
        r[0x400..0x402].copy_from_slice(&w(&[0x4E73]));
        let mut m = Machine::new(&r, Media::read(&r));
        m.hw_mut().zram[..7].copy_from_slice(&[0x3C, 0x32, 0x00, 0x01, 0xC3, 0x00, 0x00]);
        (m.hw_mut().z80_reset, m.hw_mut().z80_busreq) = (false, false);
        m
    }

    const RESUME: u32 = emusen_native::debug::run::UNCHECKED | emusen_native::debug::run::CONTINUE;

    // A step on the Z80, as the host asks it (a breakpoint over its whole space), stops in front of each instruction it runs, in order, on processor 1.
    #[test]
    fn a_z80_step_stops_in_front_of_each_of_its_instructions() {
        let mut m = calls();
        m.z80_breakpoints = vec![(0, i32::MAX)];
        let mut seen = Vec::new();
        let mut why = m.run_frame_debug(0);
        for _ in 0..9 {
            assert_eq!((why, m.debug_stopped), (stop::BREAKPOINT, Z80));
            seen.push(m.debug_pc(Z80).unwrap());
            why = m.run_frame_debug(RESUME);
        }
        assert_eq!(seen, [0, 1, 4, 0, 1, 4, 0, 1, 4], "INC A, LD (nn),A, JP");
        assert_eq!(m.hw().zram[0x100] as u16, m.z80().regs.af >> 8, "the third store has run, the third JP not");
    }

    // Stepping the 68000 while the Z80 is the one stopped finishes the Z80's catch-up first; a frame stepped through on both is the plain frame.
    #[test]
    fn a_frame_stepped_on_both_processors_is_the_plain_frame() {
        use emusen_native::debug::flag;
        let (mut a, mut b) = (calls(), calls());
        a.advance();
        b.z80_breakpoints = vec![(0, i32::MAX)];
        assert_eq!(b.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!(b.debug_stopped, Z80);
        b.z80_breakpoints.clear();
        b.hooks.configure(flag::EACH, i32::MIN, -1);
        let mut steps = 0;
        let mut why = b.run_frame_debug(RESUME);
        assert_eq!((why, b.debug_stopped), (stop::EACH, M68K));
        assert!(b.hw().z80_clock >= b.hw().clock, "the Z80's catch-up finished before the 68000 was asked");
        while why != 0 {
            steps += 1;
            if steps % 50 == 0 {
                b.z80_breakpoints = vec![(0, i32::MAX)];
            } else if b.debug_stopped == Z80 {
                b.z80_breakpoints.clear();
            }
            why = b.run_frame_debug(RESUME);
        }
        assert!(steps > 1000);
        assert_eq!((state(&b), &b.picture), (state(&a), &a.picture));
    }

    // The call stack: a JSR pushes a call, the interrupt an IRQ frame, RTS and RTE pop; a depth target steps out of the routine.
    #[test]
    fn the_call_stack_follows_calls_interrupts_and_returns() {
        use emusen_native::debug::{flag, kind};
        let mut m = calls();
        m.hooks.configure(flag::CALLS, i32::MIN, -1);
        m.hooks.set_breakpoints(&[0x302, 0x302]);
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!(m.hooks.stack, [(0x20C, 0x300)]);
        m.hooks.set_breakpoints(&[]);
        m.hooks.configure(flag::CALLS, 0, -1);
        assert_eq!(m.run_frame_debug(RESUME), stop::DEPTH);
        assert_eq!((m.debug_pc(M68K), m.hooks.stack.len()), (Some(0x212), 0), "out of the routine at the BRA");
        m.hooks.configure(flag::CALLS | flag::INTERRUPTS, i32::MIN, -1);
        assert_eq!(m.run_frame_debug(RESUME), stop::INTERRUPT);
        assert_eq!(m.debug_pc(M68K), Some(0x400));
        let top = *m.hooks.calls_log.last().unwrap();
        assert_eq!((top.kind, top.target), (kind::IRQ, 0x400));
        assert_eq!(m.hooks.stack.last().map(|f| f.1), Some(0x400));
        let depth = m.hooks.stack.len();
        m.hooks.configure(flag::CALLS | flag::EACH, i32::MIN, -1);
        assert_eq!(m.run_frame_debug(RESUME), stop::EACH);
        assert_eq!(m.hooks.stack.len(), depth - 1, "RTE pops the interrupt's frame");
    }

    // A write watch logs the routine's store in WRAM and on the bus, with the storing instruction's address; a data breakpoint stops in front of the 68000's next instruction.
    #[test]
    fn watches_and_data_breakpoints_see_each_processors_stores() {
        use emusen_native::debug::flag;
        use crate::genesis::{WRAM_ID, Z80RAM_ID};
        let mut m = calls();
        m.hooks.configure(flag::WRITES, i32::MIN, -1);
        m.hooks.set_ranges(0, &[WRAM_ID, 0x20, 0x20, M68KBUS_ID, 0xFF_0020, 0xFF_0020, Z80RAM_ID, 0x100, 0x100]);
        assert_eq!(m.run_frame_debug(0), 0);
        let log = std::mem::take(&mut m.hooks.writes_log);
        let main: Vec<_> = log.iter().filter(|w| w.space == WRAM_ID).collect();
        assert!(!main.is_empty());
        assert!(main.iter().all(|w| (w.address, w.pc) == (0x20, 0x302)));
        assert_eq!(main.last().unwrap().value, m.cpu().regs.d[2] & 0xFF);
        assert_eq!(log.iter().filter(|w| w.space == M68KBUS_ID).count(), main.len(), "the same stores on the bus");
        assert!(log.iter().any(|w| w.space == Z80RAM_ID && w.address == 0x100 && w.pc == 1), "the Z80's store");
        m.hooks.set_ranges(0, &[]);
        m.hooks.set_ranges(1, &[WRAM_ID, 0x20, 0x20]);
        assert_eq!(m.run_frame_debug(0), stop::DATA);
        assert_eq!((m.debug_stopped, m.debug_pc(M68K)), (M68K, Some(0x308)), "in front of the RTS after the store");
    }

    // Coverage is each processor's over its own width, and the profile charges the routine's instructions to it.
    #[test]
    fn coverage_is_per_processor_and_the_profile_charges_the_routine() {
        use emusen_native::debug::{drain_coverage, drain_profile, flag};
        let mut m = calls();
        m.hooks.configure(flag::CALLS | flag::PROFILING | 1 << flag::COVERAGE | 1 << (flag::COVERAGE + 1), i32::MIN, -1);
        assert_eq!(m.run_frame_debug(0), 0);
        let (mut main, mut z80) = (vec![0u8; 1 << 21], vec![0u8; 1 << 13]);
        let (mut a, mut b) = (0, 0);
        drain_coverage(&mut m.hooks, 0, &mut main, &mut a);
        drain_coverage(&mut m.hooks, 1, &mut z80, &mut b);
        let hit = |bits: &[u8], at: u32| bits[(at >> 3) as usize] >> (at & 7) & 1 != 0;
        assert!(a > 0 && b > 0);
        assert!([0x20C, 0x212, 0x300, 0x302, 0x308].iter().all(|&at| hit(&main, at)) && !hit(&main, 0x304));
        assert!([0, 1, 4].iter().all(|&at| hit(&z80, at)) && !hit(&z80, 2));
        let mut pairs = vec![0i64; 64];
        let n = drain_profile(&mut m.hooks, &mut pairs);
        let routine = pairs[..2 * n].chunks(2).find(|p| p[0] == 0x300).map(|p| p[1]).unwrap();
        let calls = m.hooks.calls_log.iter().filter(|c| c.target == 0x300).count() as i64;
        assert!(calls > 0 && (3 * calls - 2..=3 * calls).contains(&routine), "three instructions a call, the frame's last call perhaps unfinished: {routine} for {calls}");
    }

    #[test]
    fn each_processors_registers_are_its_lists_in_order() {
        let m = machine();
        let ps = m.processors();
        assert_eq!(ps.iter().map(|p| (p.id, p.name.as_str(), p.code_space)).collect::<Vec<_>>(), [(0, "M68K", Some(0)), (1, "Z80", Some(1))]);
        let r = m.debug_registers(M68K).unwrap();
        assert_eq!(r.len(), ps[0].registers.len());
        let cpu = &m.cpu().regs;
        assert_eq!((r[0], r[1], r[8], r[15]), (5, 0x1234_5678, 0xFF_0000, cpu.a[7] as i64));
        assert_eq!((r[16], r[17], r[19]), (cpu.pc as i64, cpu.sr as i64, cpu.a[7] as i64), "PC, SR, and SSP in supervisor mode");
        assert_eq!(m.debug_pc(M68K), Some(0x214));
        let z = m.debug_registers(Z80).unwrap();
        assert_eq!(z.len(), ps[1].registers.len());
        assert_eq!((z[11], z[15]), (m.z80().regs.pc as i64, m.z80().regs.im as i64));
        assert_eq!((m.debug_registers(2), m.debug_pc(2)), (None, None));
    }

    #[test]
    fn the_buses_read_as_the_processors_see_them_and_their_ports_are_not_touched() {
        let mut m = machine();
        let hw = m.hw_mut();
        hw.wram[0x10] = 0xAB;
        hw.zram[5] = 0x77;
        assert_eq!((hw.peek_m68k(0xFF_0010), hw.peek_m68k(0xE0_0010), hw.peek_m68k(0x200)), (0xAB, 0xAB, 0x70));
        assert_eq!((hw.peek_m68k(0xA0_0005), hw.peek_m68k(0xA0_2005), hw.peek_m68k(0xA0_4000)), (0x77, 0x77, 0xFF));
        assert_eq!((hw.peek_z80(5), hw.peek_z80(0x2005), hw.peek_z80(0x4000), hw.peek_z80(0x8200)), (0x77, 0x77, 0xFF, 0x70));
        hw.z80_bank = 0x1FE;
        assert_eq!(hw.peek_z80(0x8010), 0xAB, "the bank window onto the 68000's RAM");
        let before = hw.vdp.regs_state();
        assert_eq!((hw.peek_m68k(0xC0_0004), hw.peek_m68k(0xA1_0003), hw.peek_m68k(0x50_0000)), (0xFF, 0xFF, 0xFF));
        assert_eq!(hw.vdp.regs_state(), before);
        let mut out = [0u8; 4];
        m.read_bus(M68KBUS_ID, 0xFF_FFFE, &mut out);
        assert_eq!(out[..2], [m.hw().wram[0xFFFE], m.hw().wram[0xFFFF]]);
        assert_eq!(out[2], m.hw().peek_m68k(0), "the bus wraps at 16 MiB");
    }

    #[test]
    fn each_processors_code_reads_in_its_own_instruction_set() {
        let mut m = machine();
        let list = m.debug_disassemble(M68K, M68KBUS_ID, 0x200, 6).unwrap();
        let text: Vec<(u32, String)> = list.iter().map(|i| (i.address, format!("{} {}", i.mnemonic, i.operands).trim().to_owned())).collect();
        assert_eq!(text, [
            (0x200, "MOVEQ #$5,D0".to_owned()),
            (0x202, "MOVE.L #$12345678,D1".to_owned()),
            (0x208, "LEA $00FF0000.L,A0".to_owned()),
            (0x20E, "JSR $00000300.L".to_owned()),
            (0x214, "BRA.S $000214".to_owned()),
            (0x216, "DC.W $FFFF".to_owned()),
        ]);
        m.hw_mut().zram[..5].copy_from_slice(&[0x3E, 0x05, 0xC3, 0x34, 0x12]);
        for space in [Z80BUS_ID, crate::genesis::Z80RAM_ID] {
            let z: Vec<String> = m.debug_disassemble(Z80, space, 0, 2).unwrap().iter().map(|i| format!("{} {}", i.mnemonic, i.operands)).collect();
            assert_eq!(z, ["LD A,$05", "JP $1234"], "space {space}");
        }
        assert_eq!(m.debug_disassemble(M68K, crate::genesis::ROM_ID, 0x20E, 1).unwrap()[0].bytes, [0x4E, 0xB9, 0, 0, 3, 0]);
        assert!(m.debug_disassemble(M68K, 99, 0, 1).is_none());
    }

    fn sound_frames(m: &mut Machine) -> Vec<i16> {
        let len = m.audio.len();
        let mut out = vec![0i16; len];
        let n = m.audio.drain(&mut out, len / 2);
        out.truncate(n * 2);
        out
    }

    /// Cartridge with VDP display/VRAM/CRAM/SAT/DMA, PSG tone, YM2612 DAC write, WRAM read/write, and Z80 read loop.
    fn rich_program() -> Machine {
        let mut r = vec![0xFFu8; 0x1_0000];
        r[0..8].copy_from_slice(&w(&[0x00FF, 0xFE00, 0x0000, 0x0200]));
        r[0x78..0x7C].copy_from_slice(&w(&[0x0000, 0x0400]));
        r[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
        r[0x500..0x520].fill(0x11);
        r[0x600] = 0xE0;
        let main = w(&[
            // Enable Mode 5 display + V-int + DMA, set plane/SAT bases, write CRAM[0] & VRAM[0], trigger ROM->VRAM DMA.
            0x33FC, 0x8004, 0x00C0, 0x0004,
            0x33FC, 0x8174, 0x00C0, 0x0004,
            0x33FC, 0x8230, 0x00C0, 0x0004,
            0x33FC, 0x8407, 0x00C0, 0x0004,
            0x33FC, 0x8578, 0x00C0, 0x0004,
            0x33FC, 0x8C81, 0x00C0, 0x0004,
            0x33FC, 0x8F02, 0x00C0, 0x0004,
            // Write CRAM[0] = 0x0EEE via 2-word control latch + data write.
            0x23FC, 0xC000, 0x0000, 0x00C0, 0x0004,
            0x33FC, 0x0EEE, 0x00C0, 0x0000,
            // Write VRAM[0xF000] (SAT) = 0x0080.
            0x23FC, 0x7000, 0x0003, 0x00C0, 0x0004,
            0x33FC, 0x0080, 0x00C0, 0x0000,
            // ROM->VRAM DMA of 4 words from $000500 to VRAM $0020.
            0x33FC, 0x9304, 0x00C0, 0x0004,
            0x33FC, 0x9400, 0x00C0, 0x0004,
            0x33FC, 0x9580, 0x00C0, 0x0004,
            0x33FC, 0x9602, 0x00C0, 0x0004,
            0x33FC, 0x9700, 0x00C0, 0x0004,
            0x33FC, 0x4020, 0x00C0, 0x0004,
            0x33FC, 0x0080, 0x00C0, 0x0004,
            // Start PSG tone 0 at audible frequency and full volume.
            0x13FC, 0x008E, 0x00C0, 0x0011,
            0x13FC, 0x000F, 0x00C0, 0x0011,
            0x13FC, 0x0090, 0x00C0, 0x0011,
            // Request Z80 bus, enable YM2612 DAC ($2B = $80), load PCM byte from ROM $0600, write $2A, release bus.
            0x33FC, 0x0100, 0x00A1, 0x1100,
            0x33FC, 0x0100, 0x00A1, 0x1200,
            0x13FC, 0x002B, 0x00A0, 0x4000,
            0x13FC, 0x0080, 0x00A0, 0x4001,
            0x13FC, 0x002A, 0x00A0, 0x4000,
            0x1039, 0x0000, 0x0600,
            0x13C0, 0x00A0, 0x4001,
            0x33FC, 0x0000, 0x00A1, 0x1100,
            // Unmask interrupts and loop calling $300.
            0x027C, 0xF8FF,
            0x4EB9, 0x0000, 0x0300,
            0x60F8,
        ]);
        r[0x200..0x200 + main.len()].copy_from_slice(&main);
        // Subroutine at $300: read WRAM $FF0040 into D0, increment, write back, return.
        r[0x300..0x310].copy_from_slice(&w(&[
            0x1039, 0x00FF, 0x0040,
            0x5200,
            0x13C0, 0x00FF, 0x0040,
            0x4E75,
        ]));
        r[0x400..0x402].copy_from_slice(&w(&[0x4E73]));
        let mut m = Machine::new(&r, Media::read(&r));
        m.hw_mut().wram[0x40] = 0x10;
        m.hw_mut().zram[0x120] = 0x42;
        // Z80: LD A,($0120); INC A; LD ($0120),A; JP $0000
        m.hw_mut().zram[..10].copy_from_slice(&[0x3A, 0x20, 0x01, 0x3C, 0x32, 0x20, 0x01, 0xC3, 0x00, 0x00]);
        (m.hw_mut().z80_reset, m.hw_mut().z80_busreq, m.hw_mut().sound.ym.held) = (false, false, false);
        m
    }

    #[test]
    fn units_and_debug_set_register_cover_cpus_and_hardware_units() {
        use emusen_native::core::Core;
        let mut m = machine();
        let us = m.debug_units();
        let names: Vec<(u32, &str)> = us.iter().map(|u| (u.id, u.name.as_str())).collect();
        assert_eq!(names, [(VDP_UNIT, "VDP"), (YM2612_UNIT, "YM2612"), (PSG_UNIT, "PSG"), (DMA_UNIT, "DMA"), (Z80CTL_UNIT, "Bus")]);
        for u in &us {
            assert_eq!(m.debug_registers(u.id).unwrap().len(), u.registers.len(), "unit {}", u.name);
        }
        // VDP uses uppercase hex Reg00..Reg17 and Bus exposes 16-bit Z80BusReq at bit 8.
        let vdp_regs = &us[0].registers;
        assert_eq!((vdp_regs[10].0.as_str(), vdp_regs[11].0.as_str(), vdp_regs[12].0.as_str(), vdp_regs[16].0.as_str(), vdp_regs[23].0.as_str()), ("Reg0A", "Reg0B", "Reg0C", "Reg10", "Reg17"));
        assert_eq!(us[4].registers[0], ("Z80BusReq".to_owned(), 16));
        m.debug_set_register(Z80CTL_UNIT, 0, 0x0100).unwrap();
        assert_eq!(m.debug_registers(Z80CTL_UNIT).unwrap()[0], 0x0100);
        m.debug_set_register(Z80CTL_UNIT, 0, 0).unwrap();
        assert_eq!(m.debug_registers(Z80CTL_UNIT).unwrap()[0], 0);
        m.debug_set_register(Z80CTL_UNIT, 0, 1).unwrap();
        assert_eq!(m.debug_registers(Z80CTL_UNIT).unwrap()[0], 0x0100);
        // Space reports_loads metadata matches readable spaces.
        for sp in &m.machine_info().spaces {
            let expect = matches!(sp.id, M68KBUS_ID | Z80BUS_ID | crate::genesis::ROM_ID | crate::genesis::SRAM_ID | WRAM_ID | Z80RAM_ID);
            assert_eq!(sp.reports_loads, expect, "space {} reports_loads", sp.name);
        }
        // M68K register writes: D0, PC (reloads prefetch), SR (swaps USP/SSP), USP/SSP.
        m.debug_set_register(M68K, 0, 0x1_ABCD_EF01).unwrap();
        assert_eq!(m.debug_registers(M68K).unwrap()[0], 0xABCD_EF01);
        m.debug_set_register(M68K, 18, 0x00FF_1234).unwrap();
        assert_eq!(m.debug_registers(M68K).unwrap()[18], 0x00FF_1234);
        m.debug_set_register(M68K, 17, 0x0000).unwrap();
        assert_eq!(m.debug_registers(M68K).unwrap()[15], 0x00FF_1234, "clearing S swaps USP into A7");
        m.debug_set_register(M68K, 16, 0x0000_0202).unwrap();
        assert_eq!(m.debug_pc(M68K), Some(0x202));
        assert_eq!(m.debug_set_register(M68K, 99, 0), Err(status::NOT_SUPPORTED));
        // Z80 register writes with bit-width masking.
        m.debug_set_register(Z80, 0, 0x1_1234).unwrap();
        m.debug_set_register(Z80, 15, 0xFF).unwrap();
        m.debug_set_register(Z80, 16, 0xFE).unwrap();
        let zr = m.debug_registers(Z80).unwrap();
        assert_eq!((zr[0], zr[15], zr[16]), (0x1234, 3, 0));
        assert_eq!(m.debug_set_register(Z80, 99, 0), Err(status::NOT_SUPPORTED));
        // VDP unit writes and READ_ONLY rejection.
        m.debug_set_register(VDP_UNIT, 1, 0x174).unwrap();
        m.debug_set_register(VDP_UNIT, 25, 0x1_2345).unwrap();
        m.debug_set_register(VDP_UNIT, 26, 0xFF).unwrap();
        let vr = m.debug_registers(VDP_UNIT).unwrap();
        assert_eq!((vr[1], vr[25], vr[26]), (0x74, 0x2345, 0x3F));
        assert_eq!(m.debug_set_register(VDP_UNIT, 24, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(VDP_UNIT, 28, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(VDP_UNIT, 30, 0), Err(status::READ_ONLY));
        // YM2612, PSG, DMA, Z80-Ctl writes and READ_ONLY checks.
        m.debug_set_register(YM2612_UNIT, 4, 0xFFF).unwrap();
        assert_eq!(m.debug_registers(YM2612_UNIT).unwrap()[4], 0x3FF);
        assert_eq!(m.debug_set_register(YM2612_UNIT, 2, 0), Err(status::READ_ONLY));
        m.debug_set_register(PSG_UNIT, 0, 0xFFF).unwrap();
        m.debug_set_register(PSG_UNIT, 4, 0xFF).unwrap();
        let pr = m.debug_registers(PSG_UNIT).unwrap();
        assert_eq!((pr[0], pr[4]), (0x3FF, 0x0F));
        assert_eq!(m.debug_set_register(DMA_UNIT, 0, 1), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(DMA_UNIT, 1, 1), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(DMA_UNIT, 5, 1), Err(status::READ_ONLY));
        m.debug_set_register(DMA_UNIT, 2, 0x1234).unwrap();
        m.debug_set_register(DMA_UNIT, 3, 0x12_3457).unwrap();
        let dr = m.debug_registers(DMA_UNIT).unwrap();
        assert_eq!((dr[2], dr[3]), (0x1234, 0x12_3456));
        m.debug_set_register(Z80CTL_UNIT, 2, 0x3FF).unwrap();
        assert_eq!(m.debug_registers(Z80CTL_UNIT).unwrap()[2], 0x1FF);
        assert_eq!(m.debug_set_register(Z80CTL_UNIT, 3, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(Z80CTL_UNIT, 4, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(999, 0, 0), Err(status::NOT_SUPPORTED));
    }

    #[test]
    fn disassemble_ex_matches_base_and_rejects_unknown_flags() {
        let m = machine();
        let base = m.debug_disassemble(M68K, M68KBUS_ID, 0x200, 4).unwrap();
        let ex = m.debug_disassemble_ex(M68K, M68KBUS_ID, 0x200, 4, disasm::AUTO).unwrap();
        assert_eq!(ex.len(), base.len());
        for (a, b) in base.iter().zip(&ex) {
            assert_eq!((a.address, &a.bytes, &a.mnemonic, &a.operands), (b.address, &b.bytes, &b.mnemonic, &b.operands));
        }
        assert_eq!(m.debug_disassemble_ex(M68K, M68KBUS_ID, 0x200, 1, disasm::M8).err(), Some(status::NOT_SUPPORTED));
        assert_eq!(m.debug_disassemble_ex(99, M68KBUS_ID, 0x200, 1, disasm::AUTO).err(), Some(status::NOT_SUPPORTED));
        assert_eq!(m.debug_disassemble_ex(M68K, 99, 0x200, 1, disasm::AUTO).err(), Some(status::NO_SUCH_SPACE));
    }

    #[test]
    fn debug_reads_watch_and_read_ahead_work_on_m68k_and_z80() {
        use emusen_native::debug::flag;
        let (mut a, mut b) = (rich_program(), rich_program());
        a.advance();
        // READ_WATCH on both WRAM (M68K) and Z80RAM (Z80).
        b.hooks.configure(flag::READS, i32::MIN, -1);
        b.hooks.set_ranges(2, &[WRAM_ID, 0x40, 0x40, Z80RAM_ID, 0x120, 0x120]);
        assert_eq!(b.run_frame_debug(0), 0);
        let log = std::mem::take(&mut b.hooks.reads_log);
        assert!(log.iter().any(|r| r.space == WRAM_ID && r.address == 0x40 && r.pc == 0x300), "M68K read logged");
        assert!(log.iter().any(|r| r.space == Z80RAM_ID && r.address == 0x120 && r.pc == 0), "Z80 read logged");
        assert_eq!((state(&b), &b.picture), (state(&a), &a.picture));

        // READ_BREAK on M68K halts BEFORE MOVE.B $FF0040.L, D0 executes.
        let mut c = rich_program();
        c.hooks.configure(flag::READS, i32::MIN, -1);
        c.hooks.set_ranges(3, &[WRAM_ID, 0x40, 0x40]);
        assert_eq!(c.run_frame_debug(0), stop::READ);
        assert_eq!((c.debug_stopped, c.debug_pc(M68K)), (M68K, Some(0x300)));
        assert_eq!(c.cpu().regs.d[0] & 0xFF, 0xE0, "D0 still holds prior PCM value before load executes");
        assert_eq!(c.run_frame_debug(RESUME), stop::READ);
        assert_eq!((c.debug_stopped, c.debug_pc(M68K)), (M68K, Some(0x300)));
        assert_eq!(c.cpu().regs.d[0] & 0xFF, 0x11, "previous iteration loaded and incremented $10 -> $11");

        // READ_BREAK on Z80 halts BEFORE LD A,($0120) executes.
        let mut d = rich_program();
        d.hooks.configure(flag::READS, i32::MIN, -1);
        d.hooks.set_ranges(3, &[Z80RAM_ID, 0x120, 0x120]);
        assert_eq!(d.run_frame_debug(0), stop::READ);
        assert_eq!((d.debug_stopped, d.debug_pc(Z80)), (Z80, Some(0)));
        assert_eq!(d.z80().regs.af >> 8, 0, "A untouched before LD A,($0120) executes");
        assert_eq!(d.run_frame_debug(RESUME), stop::READ);
        assert_eq!((d.debug_stopped, d.debug_pc(Z80)), (Z80, Some(0)));
        assert_eq!(d.z80().regs.af >> 8, 0x43, "one full Z80 iteration incremented $42 -> $43");
    }

    #[test]
    fn debug_trace_captures_m68k_and_z80_and_stops_on_full_ring() {
        use emusen_native::core::Core;
        use emusen_native::debug::trace_rec;
        let (mut a, mut b) = (calls(), calls());
        a.advance();
        b.debug.trace_cap = 32;
        b.debug_set_trace(0b11, trace_cfg::MEMORY | trace_cfg::REGISTERS | trace_cfg::CLEAR).unwrap();
        let mut all = Vec::new();
        let mut ring_stops = 0usize;
        let mut detail = 0u64;
        let mut why = b.run_frame_debug_with(0, &mut detail);
        while why != 0 {
            assert_eq!(why, stop::RING);
            ring_stops += 1;
            let n = b.debug_trace_waiting().unwrap();
            assert_eq!(n, 32);
            let mut chunk = vec![TraceRecord::default(); n];
            let got = b.debug_trace_drain(&mut chunk).unwrap();
            all.extend_from_slice(&chunk[..got]);
            why = b.run_frame_debug_with(RESUME, &mut detail);
        }
        let rem = b.debug_trace_waiting().unwrap();
        let mut tail = vec![TraceRecord::default(); rem];
        let got = b.debug_trace_drain(&mut tail).unwrap();
        all.extend_from_slice(&tail[..got]);
        assert!(ring_stops > 10, "small ring forces multiple stop::RING pauses");
        assert!(all.iter().any(|r| r.processor == 0 && r.flags & trace_rec::CALL != 0 && r.reg_count == 8 && r.insn_len > 0));
        assert!(all.iter().any(|r| r.processor == 0 && r.flags & trace_rec::RETURN != 0));
        assert!(all.iter().any(|r| r.processor == 0 && r.flags & trace_rec::INTERRUPT != 0));
        assert!(all.iter().any(|r| r.processor == 0 && r.flags & trace_rec::MEM_WRITE != 0));
        assert!(all.iter().any(|r| r.processor == 1 && r.flags & trace_rec::MEM_WRITE != 0 && r.reg_count == 8));
        assert_eq!((state(&b), &b.picture), (state(&a), &a.picture));
    }

    #[test]
    fn debug_events_and_raster_halts_work_and_resume_cleanly() {
        use emusen_native::core::Core;
        use emusen_native::debug::hw_event_flag;
        let mut m = rich_program();
        let cats = hw_event::PPU_WRITE | hw_event::VRAM_WRITE | hw_event::PALETTE_WRITE | hw_event::OAM_WRITE | hw_event::DMA | hw_event::IRQ | hw_event::APU | hw_event::MAPPER;
        m.debug_set_events(cats, raster::NONE, raster::NONE).unwrap();
        assert_eq!(m.run_frame_debug(0), 0);
        assert!(m.debug_events(hw_events::CURRENT_FRAME).unwrap().is_empty(), "rotated at frame end");
        let evs = m.debug_events(hw_events::LAST_FRAME).unwrap();
        for cat in [hw_event::PPU_WRITE, hw_event::VRAM_WRITE, hw_event::PALETTE_WRITE, hw_event::OAM_WRITE, hw_event::DMA, hw_event::IRQ, hw_event::APU, hw_event::MAPPER] {
            assert!(evs.iter().any(|e| e.category == cat), "missing hw event category {cat}");
        }
        assert!(evs.iter().any(|e| e.category == hw_event::PPU_WRITE && e.flags & hw_event_flag::LATCH_SECOND as u8 != 0));
        let pos = m.debug_raster().unwrap();
        assert_eq!((pos.total_scanlines, pos.dots_per_scanline), (262, 420));
        assert!(pos.flags & raster::DISPLAY_ENABLED != 0);

        // Exact (scanline, dot) halt with non-retriggering resume.
        m.debug_set_events(0, 40, 120).unwrap();
        let mut detail = 0u64;
        let why = m.run_frame_debug_with(0, &mut detail);
        assert_eq!(why, stop::SCANLINE | stop::DOT);
        let p = m.debug_raster().unwrap();
        assert_eq!(detail, ((p.scanline as u64) << 32) | (p.dot as u64));
        assert_eq!(p.scanline, 40);
        assert!(p.dot >= 120);
        assert_eq!(m.run_frame_debug_with(RESUME, &mut detail), 0, "resume completes frame without retriggering");

        // Any-scanline dot halt.
        m.debug_set_events(0, raster::ANY, 200).unwrap();
        assert_eq!(m.run_frame_debug_with(0, &mut detail), stop::DOT);
        // Out-of-range scanline/dot targets never halt.
        m.debug_set_events(0, 999, 0).unwrap();
        assert_eq!(m.run_frame_debug_with(RESUME, &mut detail), 0);
        m.debug_set_events(0, 10, 999).unwrap();
        assert_eq!(m.run_frame_debug_with(0, &mut detail), 0);
    }

    #[test]
    fn debug_cdl_classifies_code_data_dma_ppu_and_pcm_audio() {
        use crate::genesis::ROM_ID;
        use emusen_native::core::Core;
        let mut m = rich_program();
        for sp in [M68KBUS_ID, Z80BUS_ID, ROM_ID, WRAM_ID, Z80RAM_ID, VRAM_ID, CRAM_ID, VSRAM_ID] {
            m.debug_set_cdl(sp, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
        }
        assert_eq!(m.run_frame_debug(0), 0);
        let rom = m.debug_cdl_read(ROM_ID).unwrap();
        assert!(rom[0x200] & cdl::EXEC_OPCODE as u8 != 0);
        assert!(rom[0x202] & cdl::EXEC_OPERAND as u8 != 0);
        assert!(rom[0x300] & cdl::SUB_ENTRY as u8 != 0);
        assert!(rom[0x500] & cdl::DATA_READ as u8 != 0, "DMA source marked DATA_READ");
        assert!(rom[0x600] & cdl::PCM_AUDIO as u8 != 0, "YM2612 DAC source marked PCM_AUDIO");
        let wram = m.debug_cdl_read(WRAM_ID).unwrap();
        assert_eq!(wram[0x40] & (cdl::DATA_READ | cdl::DATA_WRITE) as u8, (cdl::DATA_READ | cdl::DATA_WRITE) as u8);
        let zram = m.debug_cdl_read(Z80RAM_ID).unwrap();
        assert!(zram[0] & cdl::EXEC_OPCODE as u8 != 0);
        assert!(zram[0] & cdl::JUMP_TARGET as u8 != 0);
        assert_eq!(zram[0x120] & (cdl::DATA_READ | cdl::DATA_WRITE) as u8, (cdl::DATA_READ | cdl::DATA_WRITE) as u8);
        let vram = m.debug_cdl_read(VRAM_ID).unwrap();
        assert!(vram[0xF000] & cdl::DATA_WRITE as u8 != 0);
        assert!(vram[0xF000] & cdl::DRAWN_PPU as u8 != 0);
        let cram = m.debug_cdl_read(CRAM_ID).unwrap();
        assert!(cram[0] & cdl::DATA_WRITE as u8 != 0);
        assert!(cram[0] & cdl::DRAWN_PPU as u8 != 0);
        let vsram = m.debug_cdl_read(VSRAM_ID).unwrap();
        assert!(vsram[0] & cdl::DRAWN_PPU as u8 != 0);

        assert_eq!(m.debug_cdl_write(WRAM_ID, 8, &[0x03], cdl_write::SET).unwrap(), 1);
        assert_eq!(m.debug_cdl_write(WRAM_ID, 8, &[0x10], cdl_write::OR).unwrap(), 1);
        assert_eq!(m.debug_cdl_read(WRAM_ID).unwrap()[8], 0x13);
        m.debug_set_cdl(WRAM_ID, 0).unwrap();
        assert_eq!(m.debug_cdl_read(WRAM_ID).unwrap()[8], 0x13, "disarm preserves bitmap");
    }

    #[test]
    fn phases_audio_peek_mutes_and_invariance_across_state_load() {
        use crate::genesis::ROM_ID;
        use emusen_native::core::Core;
        use emusen_native::debug::flag;
        use emusen_native::ffi::StateMachine;
        let (mut a, mut b) = (rich_program(), rich_program());
        b.debug_set_trace(0b11, trace_cfg::MEMORY | trace_cfg::REGISTERS).unwrap();
        b.debug_set_events(hw_event::ALL, raster::NONE, raster::NONE).unwrap();
        b.debug_set_cdl(ROM_ID, cdl_cfg::ARM).unwrap();
        b.hooks.configure(flag::CALLS | flag::WRITES | flag::READS | flag::PROFILING | 1 << flag::COVERAGE | 1 << (flag::COVERAGE + 1), i32::MIN, -1);
        let mut scratch = vec![TraceRecord::default(); 4096];
        for _ in 0..3 {
            a.advance();
            let mut detail = 0u64;
            loop {
                let stop_bits = b.run_frame_debug_with(RESUME, &mut detail);
                while b.debug_trace_waiting().unwrap() > 0 {
                    let got = b.debug_trace_drain(&mut scratch).unwrap();
                    assert!(got > 0);
                }
                if stop_bits == 0 {
                    break;
                }
            }
            let mut peeked = vec![0i16; a.audio_buffered()];
            assert_eq!(a.peek_audio(&mut peeked), peeked.len());
            let (sa, sb) = (sound_frames(&mut a), sound_frames(&mut b));
            assert_eq!(peeked, sa);
            assert_eq!((state(&b), &b.picture, sb), (state(&a), &a.picture, sa));
        }
        assert_eq!(a.phases().len(), 3);
        assert!(a.phases().iter().all(|&ns| ns >= 0));

        // Muting silences host output while keeping serialized state bit-exact, and survives load_state.
        let saved = state(&b);
        b.set_mutes(0x3FF).unwrap();
        b.load_state(&saved).unwrap();
        assert_eq!((b.debug.trace_mask, b.debug.event_categories, b.debug.cdl_fast_armed[ROM_ID as usize], b.hw().sound.mutes), (0b11, hw_event::ALL, true, 0x3FF));
        let mut unmuted_peak = 0i32;
        for i in 0..20 {
            a.advance();
            b.advance();
            let sa = sound_frames(&mut a);
            let sb = sound_frames(&mut b);
            unmuted_peak = unmuted_peak.max(sa.iter().map(|&x| (x as i32).abs()).max().unwrap_or(0));
            if i >= 10 {
                assert!(sb.iter().all(|&x| (x as i32).abs() <= 2), "all FM+PSG channels muted on frame {i}");
            }
        }
        assert!(unmuted_peak > 500, "unmuted reference actually produced audio ({unmuted_peak})");
        assert_eq!(state(&b), state(&a), "muting preserves bit-exact save state");

        // Direct Core validation checks.
        assert_eq!(b.debug_set_trace(1 << 8, 0), Err(status::NOT_SUPPORTED));
        assert_eq!(b.debug_set_trace(1, 1 << 10), Err(status::NOT_SUPPORTED));
        assert_eq!(b.debug_set_events(1 << 20, raster::NONE, raster::NONE), Err(status::NOT_SUPPORTED));
        assert_eq!(b.debug_set_events(0, raster::ANY, raster::NONE), Err(status::NOT_SUPPORTED));
        assert_eq!(b.debug_set_cdl(99, cdl_cfg::ARM), Err(status::NO_SUCH_SPACE));
        assert_eq!(b.debug_cdl_write(WRAM_ID, 0, &[1], 2), Err(status::NOT_SUPPORTED));
    }

    #[test]
    fn m68k_ten_byte_instructions_and_pc_relative_reads_classify_accurately() {
        use crate::genesis::ROM_ID;
        use emusen_native::core::Core;
        use emusen_native::debug::{flag, trace_rec};
        let mut rom = vec![0xFFu8; 0x1_0000];
        rom[0..8].copy_from_slice(&w(&[0x00FF, 0xFE00, 0x0000, 0x0200]));
        rom[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
        // 10-byte MOVE.L ($200), MOVEQ ($20A), LEA(PC) ($20C), MOVE.B/W/L(PC) ($210/$214/$218), BRA.S ($21C).
        let code = w(&[
            0x23FC, 0x1234, 0x5678, 0x00FF, 0x0040,
            0x7400,
            0x41FA, 0x0022,
            0x103A, 0x001E,
            0x323A, 0x001C,
            0x263B, 0x201A,
            0x60FE,
        ]);
        rom[0x200..0x200 + code.len()].copy_from_slice(&code);
        rom[0x230] = 0x5A;
        rom[0x232..0x234].copy_from_slice(&0xBEEFu16.to_be_bytes());
        rom[0x234..0x238].copy_from_slice(&0xCAFE_BABEu32.to_be_bytes());

        // Verify 10-byte instruction CDL + trace, and PC-relative READ_WATCH + CDL + trace.
        let mut m = Machine::new(&rom, Media::read(&rom));
        m.debug_set_cdl(ROM_ID, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
        m.debug_set_trace(1, trace_cfg::MEMORY | trace_cfg::CLEAR).unwrap();
        m.hooks.configure(flag::READS, i32::MIN, -1);
        m.hooks.set_ranges(2, &[ROM_ID, 0x230, 0x237]);
        m.hooks.set_breakpoints(&[0x21C, 0x21C]);
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!((m.cpu().regs.d[0] & 0xFF, m.cpu().regs.d[1] & 0xFFFF, m.cpu().regs.d[3]), (0x5A, 0xBEEF, 0xCAFE_BABE));
        let cdl_rom = m.debug_cdl_read(ROM_ID).unwrap();
        assert!(cdl_rom[0x200] & cdl::EXEC_OPCODE as u8 != 0);
        for off in 0x201..0x20A {
            assert!(cdl_rom[off] & cdl::EXEC_OPERAND as u8 != 0, "missing EXEC_OPERAND at {off:#x}");
        }
        assert_eq!(cdl_rom[0x20A] & cdl::JUMP_TARGET as u8, 0, "10-byte fallthrough must not mark JUMP_TARGET");
        for off in [0x230usize, 0x232, 0x233, 0x234, 0x235, 0x236, 0x237] {
            assert!(cdl_rom[off] & cdl::DATA_READ as u8 != 0, "PC-rel DATA_READ missing at {off:#x}");
        }
        let reads = &m.hooks.reads_log;
        assert!(reads.iter().any(|r| r.space == ROM_ID && r.address == 0x230 && r.pc == 0x210));
        assert!(reads.iter().any(|r| r.space == ROM_ID && r.address == 0x232 && r.pc == 0x214));
        assert!(reads.iter().any(|r| r.space == ROM_ID && r.address == 0x234 && r.pc == 0x218));
        assert!(!reads.iter().any(|r| r.pc == 0x20C), "LEA must not log a data read");
        let n = m.debug_trace_waiting().unwrap();
        let mut recs = vec![TraceRecord::default(); n];
        m.debug_trace_drain(&mut recs).unwrap();
        let ten = recs.iter().find(|r| r.pc == 0x200).unwrap();
        assert_eq!(ten.insn_len, 8, "10-byte instruction clamps TraceRecord::insn_len to 8");
        assert_eq!(ten.flags & trace_rec::BRANCH_TAKEN, 0, "10-byte sequential fallthrough is not a branch");
        assert!(recs.iter().any(|r| r.pc == 0x210 && r.flags & trace_rec::MEM_READ != 0 && r.mem_addr == 0x230));
        assert!(recs.iter().any(|r| r.pc == 0x214 && r.flags & trace_rec::MEM_READ != 0 && r.mem_addr == 0x232));
        assert!(recs.iter().any(|r| r.pc == 0x218 && r.flags & trace_rec::MEM_READ != 0 && r.mem_addr == 0x234));

        // Verify READ_BREAK halts BEFORE PC-relative word load executes.
        let mut rbreak = Machine::new(&rom, Media::read(&rom));
        rbreak.hooks.configure(flag::READS, i32::MIN, -1);
        rbreak.hooks.set_ranges(3, &[ROM_ID, 0x232, 0x233]);
        assert_eq!(rbreak.run_frame_debug(0), stop::READ);
        assert_eq!(rbreak.debug_pc(M68K), Some(0x214));
        assert_eq!(rbreak.cpu().regs.d[1], 0, "D1 untouched before PC-rel word load executes");
        rbreak.hooks.set_breakpoints(&[0x218, 0x218]);
        assert_eq!(rbreak.run_frame_debug(RESUME), stop::BREAKPOINT);
        assert_eq!(rbreak.cpu().regs.d[1] & 0xFFFF, 0xBEEF);
    }
}
