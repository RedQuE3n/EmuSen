//! The debugger's view of the machine (Endou_Native.md §15): the Z80's observer, its bus as a space read without side
//! effects, its code listed by `beryl-z80`'s disassembler, and the parts that run no code as units: the VDP, the PSG,
//! the cartridge's board, the I/O chip's two ports and, on the consoles that carry one, the FM unit (Endou_Native.md
//! §16.8).

use std::collections::VecDeque;

use beryl_sms_vdp::timing::{DOTS, LINE_CLOCKS, PIXEL_0_DOT};
use beryl_z80::Bus as Z80BusTrait;
use emusen_native::core::{HwEvent, Instruction, RasterPos, TraceRecord, UNIT_FIRST_ID, Unit, status};
use emusen_native::debug::{Hooks, Observer, cdl, cdl_cfg, cdl_write, disasm, hw_event, hw_event_flag, kind, raster, stop, trace_cfg};

use crate::board::Mapper;
use crate::bus::{Bus, VDP_PER_Z80};
use crate::machine::{CRAM_ID, Machine, VRAM_ID, Z80BUS_ID};
use crate::model::FmUnit;

/// The Z80's bus as a space: 64 KiB.
pub const Z80BUS_SIZE: usize = 1 << 16;

pub const VDP: u32 = UNIT_FIRST_ID;
pub const PSG: u32 = UNIT_FIRST_ID + 1;
pub const BOARD: u32 = UNIT_FIRST_ID + 2;
pub const IO: u32 = UNIT_FIRST_ID + 3;
pub const FM: u32 = UNIT_FIRST_ID + 4;

/// The FM unit's registers: the address latch, port $F2, the rhythm register, the tone register's eight bytes, then
/// each channel's F-number, block, key, sustain, instrument and volume.
const FM_NAMES: [&str; 65] = [
    "Address", "Control", "Rhythm", "User0", "User1", "User2", "User3", "User4", "User5", "User6", "User7",
    "Fnum0", "Fnum1", "Fnum2", "Fnum3", "Fnum4", "Fnum5", "Fnum6", "Fnum7", "Fnum8",
    "Block0", "Block1", "Block2", "Block3", "Block4", "Block5", "Block6", "Block7", "Block8",
    "Key0", "Key1", "Key2", "Key3", "Key4", "Key5", "Key6", "Key7", "Key8",
    "Sus0", "Sus1", "Sus2", "Sus3", "Sus4", "Sus5", "Sus6", "Sus7", "Sus8",
    "Inst0", "Inst1", "Inst2", "Inst3", "Inst4", "Inst5", "Inst6", "Inst7", "Inst8",
    "Vol0", "Vol1", "Vol2", "Vol3", "Vol4", "Vol5", "Vol6", "Vol7", "Vol8",
];

/// Watch observer for Z80 debug steps, tracking stops, stores, calls, and returns.
pub struct Watch<'a> {
    pub hooks: &'a mut Hooks,
    pub unchecked: bool,
    pub call_kind: Option<(u32, u32)>,
    pub did_return: bool,
}

impl Observer for Watch<'_> {
    fn before(&mut self, _processor: usize, pc: u32) -> u32 {
        if !std::mem::take(&mut self.unchecked) {
            let why = self.hooks.stop_before(pc);
            if why != stop::FRAME {
                return why;
            }
        }
        self.hooks.record(pc);
        stop::FRAME
    }

    fn wrote(&mut self, _space: u32, address: u32, value: u8, pc: u32) {
        if self.hooks.writes {
            self.hooks.note_write(Z80BUS_ID, address & 0xFFFF, value, pc);
        }
    }

    fn called(&mut self, source: u32, target: u32, k: u32) {
        self.call_kind = Some((k, target));
        self.hooks.note_call(source, target, k);
    }

    fn returned(&mut self) {
        self.did_return = true;
        self.hooks.note_return();
    }
}

/// Default instruction trace ring capacity in records.
pub const TRACE_CAPACITY: usize = 4096;
/// Maximum hardware events retained per frame.
pub const MAX_HW_EVENTS: usize = 16_384;
/// Number of address spaces indexed by Endou space IDs 0..=6.
pub const SPACE_COUNT: usize = 7;

/// Non-serialized v1.20 debugger state kept across reset and state load.
#[derive(Clone, Debug)]
pub struct DebugState {
    pub trace_mask: u32,
    pub trace_flags: u32,
    pub trace_ring: VecDeque<TraceRecord>,
    pub trace_cap: usize,
    pub event_categories: u32,
    pub stop_scanline: i32,
    pub stop_dot: i32,
    pub events_last: Vec<HwEvent>,
    pub events_cur: Vec<HwEvent>,
    pub cdl_armed: [bool; SPACE_COUNT],
    pub cdl_any: bool,
    pub cdl_maps: [Vec<u8>; SPACE_COUNT],
}

impl Default for DebugState {
    fn default() -> Self {
        Self {
            trace_mask: 0,
            trace_flags: 0,
            trace_ring: VecDeque::new(),
            trace_cap: TRACE_CAPACITY,
            event_categories: 0,
            stop_scanline: raster::NONE,
            stop_dot: raster::NONE,
            events_last: Vec::new(),
            events_cur: Vec::new(),
            cdl_armed: [false; SPACE_COUNT],
            cdl_any: false,
            cdl_maps: std::array::from_fn(|_| Vec::new()),
        }
    }
}

impl DebugState {
    /// Arms or disarms instruction tracing on Endou's Z80.
    pub fn set_trace(&mut self, processor_mask: u32, flags: u32) {
        if flags & trace_cfg::CLEAR != 0 {
            self.trace_ring.clear();
        }
        self.trace_mask = processor_mask;
        self.trace_flags = flags & (trace_cfg::MEMORY | trace_cfg::REGISTERS);
        if processor_mask != 0 && self.trace_ring.capacity() < self.trace_cap {
            self.trace_ring.reserve(self.trace_cap - self.trace_ring.len());
        }
    }

    /// Validates and arms instruction tracing on Endou's Z80 (processor 0 only).
    pub fn configure_trace(&mut self, processor_mask: u32, flags: u32) -> Result<(), i32> {
        if processor_mask & !1 != 0 || flags & !trace_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        self.set_trace(processor_mask, flags);
        Ok(())
    }

    /// Drains up to `out.len()` buffered trace records into `out`.
    pub fn drain_trace(&mut self, out: &mut [TraceRecord]) -> usize {
        let count = out.len().min(self.trace_ring.len());
        for dst in &mut out[..count] {
            *dst = self.trace_ring.pop_front().expect("checked len");
        }
        count
    }

    /// Arms or disarms hardware event logging and raster halt targets.
    pub fn set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) {
        self.event_categories = categories;
        self.stop_scanline = stop_scanline;
        self.stop_dot = stop_dot;
        if categories == 0 {
            self.events_cur.clear();
        }
    }

    /// Validates categories and raster coordinates before arming hardware events.
    pub fn configure_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        let bad_raster = match stop_scanline {
            raster::NONE => stop_dot != raster::NONE,
            raster::ANY => stop_dot < 0,
            s if s >= 0 => stop_dot < 0 && stop_dot != raster::NONE,
            _ => true,
        };
        if categories & !hw_event::ALL != 0 || bad_raster {
            return Err(status::NOT_SUPPORTED);
        }
        self.set_events(categories, stop_scanline, stop_dot);
        Ok(())
    }

    /// Returns recorded events for LAST_FRAME or CURRENT_FRAME.
    pub fn events_for(&self, which: u32) -> Result<&[HwEvent], i32> {
        match which {
            emusen_native::debug::hw_events::LAST_FRAME => Ok(&self.events_last),
            emusen_native::debug::hw_events::CURRENT_FRAME => Ok(&self.events_cur),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    /// Rotates current-frame hardware events into last-frame buffer at frame end.
    pub fn end_frame(&mut self) {
        if self.event_categories != 0 || !self.events_cur.is_empty() || !self.events_last.is_empty() {
            std::mem::swap(&mut self.events_last, &mut self.events_cur);
            self.events_cur.clear();
        }
    }

    /// Appends a hardware event to the current frame if its category is armed.
    #[inline]
    pub fn push_event(&mut self, ev: HwEvent) {
        if self.event_categories & ev.category != 0 && self.events_cur.len() < MAX_HW_EVENTS {
            self.events_cur.push(ev);
        }
    }

    /// Marks CDL bits for a single byte if that space is currently armed.
    #[inline]
    pub fn mark_cdl(&mut self, space: u32, addr: u32, bits: u8) {
        let idx = space as usize;
        if idx < SPACE_COUNT && self.cdl_armed[idx] {
            if let Some(cell) = self.cdl_maps[idx].get_mut(addr as usize) {
                *cell |= bits;
            }
        }
    }

    /// Configures CDL tracking for a validated space and its byte length.
    pub fn set_cdl(&mut self, space: u32, size: usize, flags: u32) {
        let idx = space as usize;
        if flags & cdl_cfg::CLEAR != 0 {
            self.cdl_maps[idx].fill(0);
        }
        let arm = flags & cdl_cfg::ARM != 0;
        self.cdl_armed[idx] = arm;
        if arm && self.cdl_maps[idx].len() != size {
            self.cdl_maps[idx].resize(size, 0);
        }
        self.cdl_any = self.cdl_armed.iter().any(|&a| a);
    }

    /// Writes or ORs CDL bytes into a validated space, allocating lazily if needed.
    pub fn write_cdl(&mut self, space: u32, size: usize, address: u32, data: &[u8], mode: u32) -> usize {
        let idx = space as usize;
        if self.cdl_maps[idx].len() != size {
            self.cdl_maps[idx].resize(size, 0);
        }
        let start = address as usize;
        if start >= size || data.is_empty() {
            return 0;
        }
        let n = data.len().min(size - start);
        let dst = &mut self.cdl_maps[idx][start..start + n];
        if mode == cdl_write::OR {
            for (d, &s) in dst.iter_mut().zip(&data[..n]) {
                *d |= s;
            }
        } else {
            dst.copy_from_slice(&data[..n]);
        }
        n
    }

    /// Validates flags and configures CDL tracking for a space.
    pub fn configure_cdl(&mut self, space: u32, size: usize, flags: u32) -> Result<(), i32> {
        if flags & !cdl_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        self.set_cdl(space, size, flags);
        Ok(())
    }

    /// Validates write mode and applies CDL bytes to a space.
    pub fn apply_cdl(&mut self, space: u32, size: usize, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        if mode > cdl_write::OR {
            return Err(status::NOT_SUPPORTED);
        }
        Ok(self.write_cdl(space, size, address, data, mode))
    }
}

/// Computes current VDP (scanline, dot) at `z80_clock` without mutating VDP state.
pub fn beam_at(vdp: &beryl_sms_vdp::Vdp, z80_clock: u64) -> (i32, i32) {
    let vdp_clock = z80_clock.saturating_mul(VDP_PER_Z80);
    let delta = vdp_clock.saturating_sub(vdp.line_start);
    let total = vdp.lines() as u64;
    let line = ((vdp.line as u64 + delta / LINE_CLOCKS) % total) as i32;
    let dot = ((delta % LINE_CLOCKS) / 2) as i32;
    (line, dot)
}

/// Returns current raster beam position and frame geometry for `emusen_core_debug_raster`.
pub fn raster_pos(m: &Machine) -> RasterPos {
    let vdp = &m.bus.vdp;
    let (scanline, dot) = beam_at(vdp, m.bus.clock);
    let mut flags = 0u32;
    if scanline as u32 >= vdp.active_lines() {
        flags |= raster::VBLANK;
    }
    if (dot as u32) < PIXEL_0_DOT || (dot as u32) >= PIXEL_0_DOT + 256 {
        flags |= raster::HBLANK;
    }
    if vdp.regs[1] & 0x40 != 0 {
        flags |= raster::DISPLAY_ENABLED;
    }
    RasterPos {
        size: std::mem::size_of::<RasterPos>() as u32,
        flags,
        frame: m.frames as u64,
        scanline,
        dot,
        total_scanlines: vdp.lines(),
        dots_per_scanline: DOTS,
    }
}

/// Checks whether advancing from pre-step beam `pre` to post-step `cur` crossed the armed raster target.
pub fn crossed_raster(total: i32, pre: (i32, i32), cur: (i32, i32), stop_scanline: i32, stop_dot: i32) -> u32 {
    if stop_scanline == raster::NONE || pre == cur {
        return 0;
    }
    let want_dot = if stop_dot == raster::NONE { 0 } else { stop_dot };
    if !(0..DOTS as i32).contains(&want_dot) || (stop_scanline >= 0 && stop_scanline >= total) {
        return 0;
    }
    let matches_line = |line: i32| stop_scanline == raster::ANY || line == stop_scanline;
    let reached = if pre.0 == cur.0 {
        matches_line(pre.0) && pre.1 < want_dot && want_dot <= cur.1
    } else {
        let ends = (matches_line(pre.0) && pre.1 < want_dot) || (matches_line(cur.0) && want_dot <= cur.1);
        ends || (1..total).map(|k| (pre.0 + k) % total).take_while(|&l| l != cur.0).any(matches_line)
    };
    if !reached {
        return 0;
    }
    if stop_scanline == raster::ANY {
        stop::DOT
    } else if stop_dot == raster::NONE {
        stop::SCANLINE
    } else {
        stop::SCANLINE | stop::DOT
    }
}

/// Computes Z80 instruction byte length at `pc` without heap allocations.
pub fn z80_insn_len(peek: impl Fn(u16) -> u8, pc: u16) -> u8 {
    let mut off = 0u16;
    let mut idx = false;
    loop {
        if off >= 7 {
            return 8;
        }
        let op = peek(pc.wrapping_add(off));
        match op {
            0xDD | 0xFD => {
                idx = true;
                off += 1;
            }
            0xCB => return (off + if idx { 3 } else { 2 }).min(8) as u8,
            0xED => {
                let op2 = peek(pc.wrapping_add(off + 1));
                let extra = matches!(op2, 0x43 | 0x4B | 0x53 | 0x5B | 0x63 | 0x6B | 0x73 | 0x7B);
                return (off + if extra { 4 } else { 2 }).min(8) as u8;
            }
            _ => {
                let base = match op {
                    0x01 | 0x11 | 0x21 | 0x22 | 0x2A | 0x31 | 0x32 | 0x3A | 0xC2 | 0xC3 | 0xC4 | 0xCA | 0xCC | 0xCD | 0xD2 | 0xD4 | 0xDA | 0xDC | 0xE2 | 0xE4 | 0xEA | 0xEC | 0xF2 | 0xF4 | 0xFA | 0xFC => 3,
                    0x06 | 0x0E | 0x10 | 0x16 | 0x18 | 0x1E | 0x20 | 0x26 | 0x28 | 0x2E | 0x30 | 0x36 | 0x38 | 0x3E | 0xC6 | 0xCE | 0xD3 | 0xD6 | 0xDB | 0xDE | 0xE6 | 0xEE | 0xF6 | 0xFE => 2,
                    _ => 1,
                };
                let disp = idx && matches!(op, 0x34 | 0x35 | 0x36 | 0x46 | 0x4E | 0x56 | 0x5E | 0x66 | 0x6E | 0x70..=0x75 | 0x77 | 0x7E | 0x86 | 0x8E | 0x96 | 0x9E | 0xA6 | 0xAE | 0xB6 | 0xBE);
                return (off + base + disp as u16).min(8) as u8;
            }
        }
    }
}

/// Side-effect-free Z80 probe bus used for read-ahead data-breakpoint detection.
struct ProbeBus<'a> {
    bus: &'a Bus,
    fetch_left: u8,
    reads: [u16; 8],
    read_count: usize,
    overlay: [(u16, u8); 4],
    overlay_count: usize,
}

impl<'a> ProbeBus<'a> {
    fn peek_with_overlay(&self, a: u16) -> u8 {
        for &(oa, ov) in self.overlay[..self.overlay_count].iter().rev() {
            if oa == a {
                return ov;
            }
        }
        self.bus.peek(a)
    }
}

impl Z80BusTrait for ProbeBus<'_> {
    fn fetch(&mut self, address: u16, _refresh: u16) -> u8 {
        self.fetch_left = self.fetch_left.saturating_sub(1);
        self.peek_with_overlay(address)
    }

    fn read(&mut self, address: u16) -> u8 {
        if self.fetch_left > 0 {
            self.fetch_left -= 1;
        } else if self.read_count < self.reads.len() {
            self.reads[self.read_count] = address;
            self.read_count += 1;
        }
        self.peek_with_overlay(address)
    }

    fn write(&mut self, address: u16, value: u8) {
        if self.overlay_count < self.overlay.len() {
            self.overlay[self.overlay_count] = (address, value);
            self.overlay_count += 1;
        }
    }

    fn input(&mut self, _port: u16) -> u8 {
        0xFF
    }

    fn output(&mut self, _port: u16, _value: u8) {}
    fn idle(&mut self, _t_states: u32) {}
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

/// Checks if the next Z80 instruction reads any byte inside a READ_BREAK range without mutating state.
pub fn check_read_ahead(cpu: &beryl_z80::Z80, bus: &Bus, hooks: &mut Hooks, insn_len: u8) -> bool {
    let mut probe_cpu = cpu.clone();
    let mut probe_bus = ProbeBus { bus, fetch_left: insn_len, reads: [0; 8], read_count: 0, overlay: [(0, 0); 4], overlay_count: 0 };
    probe_cpu.step(&mut probe_bus);
    let pc = cpu.regs.pc as u32;
    let mut hit = false;
    for &addr in &probe_bus.reads[..probe_bus.read_count] {
        let val = bus.peek(addr);
        if hooks.note_read_ahead(Z80BUS_ID, addr as u32, val, pc) {
            hit = true;
        }
        if let Some((sp, off)) = bus.resolve_read(addr) {
            if hooks.note_read_ahead(sp, off, val, pc) {
                hit = true;
            }
        }
    }
    hit
}

/// Instrumented Z80 bus wrapper used exclusively inside `run_frame_debug`.
pub(crate) struct DebugBus<'a> {
    pub bus: &'a mut Bus,
    pub dbg: &'a mut DebugState,
    pub has_cram: bool,
    pub cram_len: usize,
    pub pc: u32,
    pub fetch_left: u8,
    pub track_mem: bool,
    pub reads: [(u16, u8); 8],
    pub read_count: usize,
    pub writes: [(u16, u8); 8],
    pub write_count: usize,
}

impl DebugBus<'_> {
    fn emit_hw(&mut self, category: u32, address: u32, value: u32, width: u8, flags: u8) {
        if self.dbg.event_categories & category == 0 {
            return;
        }
        let (scanline, dot) = beam_at(&self.bus.vdp, self.bus.clock);
        self.dbg.push_event(HwEvent {
            size: std::mem::size_of::<HwEvent>() as u32,
            category,
            scanline,
            dot,
            address,
            value,
            pc: self.pc,
            processor: 0,
            channel: 0xFF,
            width,
            flags,
        });
    }
}

impl Z80BusTrait for DebugBus<'_> {
    fn fetch(&mut self, address: u16, refresh: u16) -> u8 {
        self.fetch_left = self.fetch_left.saturating_sub(1);
        self.bus.fetch(address, refresh)
    }

    fn read(&mut self, address: u16) -> u8 {
        let v = self.bus.read(address);
        if self.fetch_left > 0 {
            self.fetch_left -= 1;
        } else if self.track_mem && self.read_count < self.reads.len() {
            self.reads[self.read_count] = (address, v);
            self.read_count += 1;
        }
        v
    }

    fn write(&mut self, address: u16, value: u8) {
        self.bus.write(address, value);
        if self.track_mem && self.write_count < self.writes.len() {
            self.writes[self.write_count] = (address, value);
            self.write_count += 1;
        }
        if self.dbg.event_categories & hw_event::MAPPER != 0 {
            let mapper_hit = match self.bus.cart.board.mapper {
                Mapper::Sega | Mapper::SegaEeprom => address >= 0xFFFC,
                Mapper::Codemasters => address < 0xC000 && !(address >= 0xA000 && self.bus.cart.regs[2] & 0x80 != 0 && !self.bus.cart.ram.is_empty()),
                _ => false,
            };
            if mapper_hit {
                self.emit_hw(hw_event::MAPPER, address as u32, value as u32, 1, 0);
            }
        }
    }

    fn input(&mut self, port: u16) -> u8 {
        let v = self.bus.input(port);
        let p = port as u8;
        if self.dbg.event_categories & hw_event::PPU_READ != 0 && (p >> 6 == 2 || (p >> 6 == 1 && self.bus.model.has_counters())) {
            self.emit_hw(hw_event::PPU_READ, p as u32, v as u32, 1, 0);
        }
        v
    }

    fn output(&mut self, port: u16, value: u8) {
        let p = port as u8;
        let was_second = self.bus.vdp.second;
        let vdp_code = self.bus.vdp.code;
        let vdp_addr = self.bus.vdp.address;
        self.bus.output(port, value);
        match p >> 6 {
            0 if self.bus.vdp.gg_mode && p == 6 => self.emit_hw(hw_event::APU, p as u32, value as u32, 1, 0),
            0 if !self.bus.vdp.gg_mode && self.bus.model.has_control_ports() && p & 1 == 0 => {
                self.emit_hw(hw_event::MAPPER, p as u32, value as u32, 1, 0);
            }
            1 => self.emit_hw(hw_event::APU, p as u32, value as u32, 1, 0),
            2 => {
                let flags = if p & 1 != 0 && was_second { hw_event_flag::LATCH_SECOND as u8 } else { 0 };
                self.emit_hw(hw_event::PPU_WRITE, p as u32, value as u32, 1, flags);
                if p & 1 == 0 {
                    if vdp_code == 3 && self.has_cram {
                        let off = (vdp_addr as usize & (self.cram_len - 1)) as u32;
                        self.emit_hw(hw_event::PALETTE_WRITE, off, value as u32, 1, 0);
                        self.dbg.mark_cdl(CRAM_ID, off, cdl::DATA_WRITE as u8);
                    } else {
                        let off = (vdp_addr & 0x3FFF) as u32;
                        self.emit_hw(hw_event::VRAM_WRITE, off, value as u32, 1, 0);
                        self.dbg.mark_cdl(VRAM_ID, off, cdl::DATA_WRITE as u8);
                    }
                }
            }
            3 if self.bus.model.fm().is_some() && matches!(p, 0xF0..=0xF2) => {
                self.emit_hw(hw_event::APU, p as u32, value as u32, 1, 0);
            }
            _ => {}
        }
    }

    fn idle(&mut self, t_states: u32) {
        self.bus.idle(t_states);
    }

    fn int_line(&mut self) -> bool {
        self.bus.int_line()
    }

    fn nmi_edge(&mut self) -> bool {
        self.bus.nmi_edge()
    }

    fn acknowledge(&mut self) -> u8 {
        self.bus.acknowledge()
    }
}

/// Marks active VDP name table, sprite table, tile patterns, and CRAM entries as DRAWN_PPU in CDL.
pub fn mark_drawn_ppu(m: &mut Machine) {
    let vram_on = m.debug.cdl_armed[VRAM_ID as usize];
    let cram_on = m.debug.cdl_armed[CRAM_ID as usize];
    if (!vram_on && !cram_on) || m.skip || m.bus.vdp.regs[1] & 0x40 == 0 {
        return;
    }
    let vdp = &m.bus.vdp;
    let active = vdp.active_lines();
    if vdp.mode4() {
        let rows = if active > 192 { 32u32 } else { 28u32 };
        let nt_base = if active > 192 { ((vdp.regs[2] as u32 & 0x0C) << 10) | 0x0700 } else { (vdp.regs[2] as u32 & 0x0E) << 10 };
        let mut cram_used = 0u32;
        for i in 0..(32 * rows) {
            let entry_addr = (nt_base + i * 2) & 0x3FFF;
            let lo = vdp.vram[entry_addr as usize] as u16;
            let hi = vdp.vram[((entry_addr + 1) & 0x3FFF) as usize] as u16;
            let w = lo | (hi << 8);
            if vram_on {
                m.debug.mark_cdl(VRAM_ID, entry_addr, cdl::DRAWN_PPU as u8);
                m.debug.mark_cdl(VRAM_ID, (entry_addr + 1) & 0x3FFF, cdl::DRAWN_PPU as u8);
                let tile_base = ((w & 0x1FF) as u32) * 32;
                for b in 0..32u32 {
                    m.debug.mark_cdl(VRAM_ID, (tile_base + b) & 0x3FFF, cdl::DRAWN_PPU as u8);
                }
            }
            cram_used |= 1 << ((w >> 11) & 1);
        }
        let sat_base = ((vdp.regs[5] as u32 & 0x7E) << 7) & 0x3FFF;
        let spr_h = if vdp.regs[1] & 2 != 0 { 2u32 } else { 1u32 };
        let spr_tile_hi = ((vdp.regs[6] as u32 & 4) << 6) & 0x100;
        for i in 0..64u32 {
            let y_addr = (sat_base + i) & 0x3FFF;
            let y = vdp.vram[y_addr as usize];
            if vram_on {
                m.debug.mark_cdl(VRAM_ID, y_addr, cdl::DRAWN_PPU as u8);
            }
            if active == 192 && y == 0xD0 {
                break;
            }
            let xn_addr = (sat_base + 0x80 + i * 2) & 0x3FFF;
            let tile = (vdp.vram[((xn_addr + 1) & 0x3FFF) as usize] as u32 | spr_tile_hi) & if spr_h == 2 { !1 } else { !0 };
            if vram_on {
                m.debug.mark_cdl(VRAM_ID, xn_addr, cdl::DRAWN_PPU as u8);
                m.debug.mark_cdl(VRAM_ID, (xn_addr + 1) & 0x3FFF, cdl::DRAWN_PPU as u8);
                for b in 0..(32 * spr_h) {
                    m.debug.mark_cdl(VRAM_ID, (tile * 32 + b) & 0x3FFF, cdl::DRAWN_PPU as u8);
                }
            }
            cram_used |= 2;
        }
        if cram_on {
            let stride = if vdp.gg_mode { 2u32 } else { 1u32 };
            for pal in 0..2u32 {
                if cram_used & (1 << pal) != 0 {
                    for c in 0..(16 * stride) {
                        m.debug.mark_cdl(CRAM_ID, pal * 16 * stride + c, cdl::DRAWN_PPU as u8);
                    }
                }
            }
        }
    } else if vram_on {
        let nt_base = ((vdp.regs[2] as u32 & 0x0F) << 10) & 0x3FFF;
        let pg_base = ((vdp.regs[4] as u32 & 0x07) << 11) & 0x3FFF;
        for i in 0..768u32 {
            let entry_addr = (nt_base + i) & 0x3FFF;
            let tile = vdp.vram[entry_addr as usize] as u32;
            m.debug.mark_cdl(VRAM_ID, entry_addr, cdl::DRAWN_PPU as u8);
            for b in 0..8u32 {
                m.debug.mark_cdl(VRAM_ID, (pg_base + tile * 8 + b) & 0x3FFF, cdl::DRAWN_PPU as u8);
            }
        }
    }
}

/// Writes register `index` of processor 0 (Z80) or a hardware unit (>= 256), masked to its width.
pub fn set_register(m: &mut Machine, processor: u32, index: u32, value: u64) -> Result<(), i32> {
    match processor {
        0 => {
            let r = &mut m.cpu.regs;
            match index {
                0 => r.af = value as u16,
                1 => r.bc = value as u16,
                2 => r.de = value as u16,
                3 => r.hl = value as u16,
                4 => r.af_ = value as u16,
                5 => r.bc_ = value as u16,
                6 => r.de_ = value as u16,
                7 => r.hl_ = value as u16,
                8 => r.ix = value as u16,
                9 => r.iy = value as u16,
                10 => r.sp = value as u16,
                11 => r.pc = value as u16,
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
        VDP => {
            let v = &mut m.bus.vdp;
            match index {
                0..=10 => v.regs[index as usize] = value as u8,
                11 | 18 | 20 | 21 | 22 | 23 | 24 => return Err(status::READ_ONLY),
                12 => v.line_flag = (value & 1) != 0,
                13 => v.address = (value & 0x3FFF) as u16,
                14 => v.code = (value & 3) as u8,
                15 => v.second = (value & 1) != 0,
                16 => v.buffer = value as u8,
                17 => v.line_counter = value as u8,
                19 => v.h_latch = value as u8,
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        PSG => {
            let p = &mut m.bus.sound.psg;
            match index {
                0..=2 => p.tone[index as usize] = (value & 0x3FF) as u16,
                3 => p.noise = (value & 7) as u8,
                4..=7 => p.volume[(index - 4) as usize] = (value & 0x0F) as u8,
                8 => p.latch = (value & 7) as u8,
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        BOARD if !m.bus.cart.rom.is_empty() => {
            let c = &mut m.bus.cart;
            match index {
                0 | 5 | 6 => return Err(status::READ_ONLY),
                1..=4 => {
                    c.regs[(index - 1) as usize] = value as u8;
                    c.remap();
                }
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        IO if m.model().has_control_ports() => match index {
            0 => {
                m.bus.memory_control = value as u8;
                Ok(())
            }
            1 => {
                m.bus.io.control = value as u8;
                Ok(())
            }
            _ => Err(status::NOT_SUPPORTED),
        },
        FM => {
            let Some(f) = m.bus.sound.fm.as_mut() else { return Err(status::NOT_SUPPORTED) };
            let r = &mut f.chip.regs;
            match index {
                0 => f.chip.address = value as u8,
                1 => f.control = (value as u8) & if f.unit == FmUnit::AddOn { 1 } else { 3 },
                2 => r[0x0E] = (r[0x0E] & !0x3F) | (value as u8 & 0x3F),
                3..=10 => r[(index - 3) as usize] = value as u8,
                11..=19 => {
                    let c = (index - 11) as usize;
                    let v = value & 0x1FF;
                    r[0x10 + c] = v as u8;
                    r[0x20 + c] = (r[0x20 + c] & !1) | ((v >> 8) as u8 & 1);
                }
                20..=28 => {
                    let c = (index - 20) as usize;
                    r[0x20 + c] = (r[0x20 + c] & !0x0E) | (((value & 7) as u8) << 1);
                }
                29..=37 => {
                    let c = (index - 29) as usize;
                    r[0x20 + c] = (r[0x20 + c] & !0x10) | (((value & 1) as u8) << 4);
                }
                38..=46 => {
                    let c = (index - 38) as usize;
                    r[0x20 + c] = (r[0x20 + c] & !0x20) | (((value & 1) as u8) << 5);
                }
                47..=55 => {
                    let c = (index - 47) as usize;
                    r[0x30 + c] = (r[0x30 + c] & 0x0F) | (((value & 0x0F) as u8) << 4);
                }
                56..=64 => {
                    let c = (index - 56) as usize;
                    r[0x30 + c] = (r[0x30 + c] & 0xF0) | (value as u8 & 0x0F);
                }
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        _ => Err(status::NOT_SUPPORTED),
    }
}

/// Disassembles Z80 code with v1.20 mode flags; only `disasm::AUTO` applies to Z80.
pub fn disassemble_ex(m: &Machine, processor: u32, space: u32, address: u32, count: u32, flags: u32) -> Result<Vec<Instruction>, i32> {
    if processor != 0 || flags != disasm::AUTO {
        return Err(status::NOT_SUPPORTED);
    }
    m.debug_disassemble(space, address, count).ok_or(status::NO_SUCH_SPACE)
}

/// Builds a Z80 trace record from pre-execution snapshot and observed step metadata.
#[allow(clippy::too_many_arguments)]
pub fn make_trace_record(
    flags: u32,
    cycle: u64,
    pc: u16,
    scanline: i32,
    dot: i32,
    insn_len: u8,
    insn_bytes: [u8; 8],
    mem: Option<(u8, u64, u64, u32)>,
    regs: Option<[u64; 8]>,
) -> TraceRecord {
    let (mem_space, mem_addr, mem_value, mem_flags) = mem.unwrap_or((0xFF, 0, 0, 0));
    let (reg_count, reg_indices, reg_vals) = match regs {
        Some(vals) => (8, [0, 1, 2, 3, 8, 9, 10, 11], vals),
        None => (0, [0; 8], [0; 8]),
    };
    TraceRecord {
        size: std::mem::size_of::<TraceRecord>() as u32,
        flags: flags | mem_flags,
        cycle,
        pc: pc as u64,
        mem_addr,
        mem_value,
        scanline,
        dot,
        disasm_flags: disasm::AUTO,
        processor: 0,
        insn_len,
        reg_count,
        mem_space,
        insn_bytes,
        reg_indices,
        regs: reg_vals,
    }
}

/// Snapshots the primary 8 Z80 registers (AF, BC, DE, HL, IX, IY, SP, PC).
#[inline]
pub fn z80_reg_snapshot(r: &beryl_z80::Registers) -> [u64; 8] {
    [r.af as u64, r.bc as u64, r.de as u64, r.hl as u64, r.ix as u64, r.iy as u64, r.sp as u64, r.pc as u64]
}

/// Emits an IRQ or NMI hardware event when armed.
pub fn note_interrupt_event(dbg: &mut DebugState, vdp: &beryl_sms_vdp::Vdp, z80_clock: u64, pc: u32, irq_kind: u32) {
    let cat = if irq_kind == kind::NMI { hw_event::NMI } else { hw_event::IRQ };
    if dbg.event_categories & cat == 0 {
        return;
    }
    let (scanline, dot) = beam_at(vdp, z80_clock);
    dbg.push_event(HwEvent {
        size: std::mem::size_of::<HwEvent>() as u32,
        category: cat,
        scanline,
        dot,
        address: pc,
        value: irq_kind,
        pc,
        processor: 0,
        channel: 0xFF,
        width: 0,
        flags: 0,
    });
}

/// The spaces whose stores are reported: the bus, and the two RAMs a store through it lands in.
pub fn reports_stores(space: u32) -> bool {
    matches!(space, Z80BUS_ID | crate::machine::RAM_ID | crate::machine::CARTRAM_ID)
}

/// Returns true for spaces whose reads are reported via `DEBUG_READS`.
pub fn reports_loads(space: u32) -> bool {
    matches!(space, Z80BUS_ID | crate::machine::ROM_ID | crate::machine::RAM_ID | crate::machine::CARTRAM_ID | crate::machine::BIOS_ID)
}

/// The board's number as the `Board` unit's `Mapper` register gives it, which the `sms` pack names (Endou_Native.md §15.4).
pub fn mapper_number(m: Mapper) -> i64 {
    match m {
        Mapper::Plain => 0,
        Mapper::Sega => 1,
        Mapper::Codemasters => 2,
        Mapper::SgRam => 3,
        Mapper::SegaEeprom => 4,
    }
}

type Registers = Vec<(&'static str, u32, i64)>;

/// One unit's name, kind and registers with their values, read from the part that holds it; none for an id the machine
/// has no unit for. Machine info's list and `debug_registers` both read it, so the two cannot disagree.
fn unit(m: &Machine, id: u32) -> Option<(&'static str, &'static str, Registers)> {
    let b = &m.bus;
    Some(match id {
        VDP => {
            let v = &b.vdp;
            let mut r: Registers = (0..11).map(|i| (["R0", "R1", "R2", "R3", "R4", "R5", "R6", "R7", "R8", "R9", "R10"][i], 8, v.regs[i] as i64)).collect();
            let low = if v.variant.tms { v.fifth & 0x1F } else { 0 };
            let status = (v.frame_flag as u8) << 7 | (v.overflow as u8) << 6 | (v.collision as u8) << 5 | low;
            r.extend([
                ("Status", 8, status as i64),
                ("LineFlag", 1, v.line_flag as i64),
                ("Address", 14, v.address as i64),
                ("Code", 2, v.code as i64),
                ("Second", 1, v.second as i64),
                ("Buffer", 8, v.buffer as i64),
                ("LineCounter", 8, v.line_counter as i64),
                ("VCounter", 8, v.read_v() as i64),
                ("HLatch", 8, v.h_latch as i64),
                ("Line", 9, v.line as i64),
                ("Lines", 8, v.active_lines() as i64),
                ("Mode4", 1, v.mode4() as i64),
                ("IRQ", 1, v.irq() as i64),
                ("Variant", 3, v.variant.id as i64),
            ]);
            ("VDP", "video", r)
        }
        PSG => {
            let p = &b.sound.psg;
            ("PSG", "audio", vec![
                ("Tone0", 10, p.tone[0] as i64),
                ("Tone1", 10, p.tone[1] as i64),
                ("Tone2", 10, p.tone[2] as i64),
                ("Noise", 3, p.noise as i64),
                ("Volume0", 4, p.volume[0] as i64),
                ("Volume1", 4, p.volume[1] as i64),
                ("Volume2", 4, p.volume[2] as i64),
                ("Volume3", 4, p.volume[3] as i64),
                ("Latch", 3, p.latch as i64),
            ])
        }
        BOARD if !b.cart.rom.is_empty() => {
            let c = &b.cart;
            ("Board", "cartridge", vec![
                ("Mapper", 2, mapper_number(c.board.mapper)),
                ("Control", 8, c.regs[0] as i64),
                ("Bank0", 8, c.regs[1] as i64),
                ("Bank1", 8, c.regs[2] as i64),
                ("Bank2", 8, c.regs[3] as i64),
                ("Ram", 16, c.ram.len() as i64),
                ("Battery", 1, c.board.battery as i64),
            ])
        }
        IO if m.model().has_control_ports() => ("IO", "io", vec![("MemoryControl", 8, b.memory_control as i64), ("IoControl", 8, b.io.control as i64)]),
        FM => {
            let f = b.sound.fm.as_ref()?;
            let r = &f.chip.regs;
            let mut v: Vec<(u32, i64)> = vec![(8, f.chip.address as i64), (2, f.control as i64), (6, (r[0x0E] & 0x3F) as i64)];
            v.extend(r[..8].iter().map(|&x| (8, x as i64)));
            v.extend((0..9).map(|c| (9, (r[0x10 + c] as i64) | ((r[0x20 + c] as i64 & 1) << 8))));
            v.extend((0..9).map(|c| (3, (r[0x20 + c] as i64 >> 1) & 7)));
            v.extend((0..9).map(|c| (1, (r[0x20 + c] as i64 >> 4) & 1)));
            v.extend((0..9).map(|c| (1, (r[0x20 + c] as i64 >> 5) & 1)));
            v.extend((0..9).map(|c| (4, r[0x30 + c] as i64 >> 4)));
            v.extend((0..9).map(|c| (4, r[0x30 + c] as i64 & 0x0F)));
            ("FM", "audio", FM_NAMES.iter().zip(v).map(|(&n, (bits, x))| (n, bits, x)).collect())
        }
        _ => return None,
    })
}

/// Machine info's `units`, in id order: those the machine has.
pub fn units(m: &Machine) -> Vec<Unit> {
    (VDP..=FM)
        .filter_map(|id| unit(m, id).map(|(name, kind, r)| Unit { id, name: name.to_owned(), kind: kind.to_owned(), registers: r.into_iter().map(|(n, bits, _)| (n.to_owned(), bits)).collect() }))
        .collect()
}

/// A unit's values in its registers' order, or none for an id the machine has no unit for.
pub fn unit_values(m: &Machine, id: u32) -> Option<Vec<i64>> {
    unit(m, id).map(|(_, _, r)| r.into_iter().map(|(_, _, v)| v).collect())
}

impl Machine {
    /// A byte of a space as a debugger reads it: the bus as the Z80 would read it, with no side effect; past a space's end 0.
    pub fn debug_byte(&self, space: u32, address: u32) -> Option<u8> {
        if space == Z80BUS_ID {
            return Some(self.bus.peek(address as u16));
        }
        self.space(space).map(|m| m.get(address as usize).copied().unwrap_or(0))
    }

    /// `count` instructions from `address` of a space, at most 4,096, decoded by `beryl-z80`: on the bus at the Z80's
    /// addresses, in another space at its offsets; none for a space the machine has not.
    pub fn debug_disassemble(&self, space: u32, address: u32, count: u32) -> Option<Vec<Instruction>> {
        self.debug_byte(space, 0)?;
        let mut out = Vec::with_capacity(count.min(4096) as usize);
        let mut at = if space == Z80BUS_ID { address & 0xFFFF } else { address };
        for _ in 0..count.min(4096) {
            let base = at;
            // The decoder counts in the Z80's 16 bits; each byte is read at its distance from the instruction's start.
            let read = |a: u16| self.debug_byte(space, if space == Z80BUS_ID { a as u32 } else { base.wrapping_add(a.wrapping_sub(base as u16) as u32) }).unwrap_or(0);
            let mut i = beryl_z80::disasm::disassemble(&read, base as u16);
            i.address = base;
            at = base.wrapping_add(i.bytes.len().max(1) as u32);
            if space == Z80BUS_ID {
                at &= 0xFFFF;
            }
            out.push(i);
        }
        Some(out)
    }
}

#[cfg(test)]
#[path = "debug_tests.rs"]
mod tests;
