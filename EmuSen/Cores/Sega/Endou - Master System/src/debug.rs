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
mod tests {
    use super::*;
    use crate::machine::{CARTRAM_ID, RAM_ID, ROM_ID};
    use crate::media::{Market, Media};
    use crate::model::Model;
    use emusen_native::debug::{drain_coverage, drain_profile, flag, kind, run};
    use emusen_native::ffi::StateMachine;

    const RESUME: u32 = run::UNCHECKED | run::CONTINUE;

    /// The frame interrupt on, its handler at $38 reading the status and returning; a loop that calls a routine counting
    /// in $C000 through HL. The labels are the assembler's.
    const CALLS: &str = "
        di
        jp main
        org $38
irq:    push af
        in a,($BF)
        pop af
        ei
        ret
        org $66
nmi:    retn
main:   im 1
        ld sp,$DFF0
        ld a,$20
        out ($BF),a
        ld a,$81
        out ($BF),a
        ld a,$9F
        out ($7F),a
        ei
loop:   call count
        jr loop
count:  ld hl,$C000
        inc (hl)
        ret
";

    struct Program {
        machine: Machine,
        labels: std::collections::BTreeMap<String, i64>,
    }

    impl Program {
        fn at(&self, label: &str) -> u32 {
            self.labels[label] as u32
        }
    }

    /// The source at $0000 in a 32 KiB export cartridge with Sega's header, or of `banks` banks on Sega's mapper, run
    /// from reset on a Master System II with no BIOS.
    fn program(source: &str, banks: usize) -> Program {
        let code = beryl_z80::asm::assemble(source, 0).unwrap();
        let mut rom = crate::media::sample::cartridge(banks * 0x4000, 4);
        rom[..code.bytes.len()].copy_from_slice(&code.bytes);
        let media = Media::read(&rom).unwrap();
        Program { machine: Machine::new(media, Market::Americas, Model::Sms2, &rom), labels: code.symbols }
    }

    fn state(m: &Machine) -> Vec<u8> {
        let mut v = vec![0; m.state_size()];
        let n = m.save_state(&mut v).unwrap();
        v.truncate(n);
        v
    }

    fn sound(m: &mut Machine) -> Vec<i16> {
        let mut out = vec![0; 8192];
        let n = m.audio.drain(&mut out, usize::MAX);
        out.truncate(n);
        out
    }

    fn run_out(m: &mut Machine) -> u32 {
        let mut stops = 0;
        while m.run_frame_debug(RESUME) != 0 {
            stops += 1;
        }
        stops
    }

    // The kit's C15 on the core: every table armed with nothing to hit gives the plain frame's state, picture and sound.
    #[test]
    fn an_armed_frame_with_nothing_to_hit_is_the_plain_frame() {
        let (mut a, mut b) = (program(CALLS, 2).machine, program(CALLS, 2).machine);
        b.hooks.configure(flag::CALLS | flag::WRITES | flag::PROFILING | 1 << flag::COVERAGE, i32::MIN, -1);
        b.hooks.set_breakpoints(&[-2, -2]);
        b.hooks.set_ranges(0, &[RAM_ID, 0, 0x1FFF, Z80BUS_ID, 0, 0xFFFF]);
        b.hooks.set_ranges(1, &[RAM_ID, 0x1FF0, 0x1FF0]);
        for _ in 0..4 {
            a.advance();
            assert_eq!(b.run_frame_debug(0), 0);
            let (sa, sb) = (sound(&mut a), sound(&mut b));
            assert_eq!((state(&b), b.frame_bytes(), sb), (state(&a), a.frame_bytes(), sa));
            b.hooks.writes_log.clear();
            b.hooks.calls_log.clear();
        }
        let mut covered = 0;
        assert!(drain_coverage(&mut b.hooks, 0, &mut vec![0; 1 << 13], &mut covered) > 0 && covered > 0);
    }

    // A breakpoint stops in front of its instruction with the frame left open, and an unchecked resume runs past it once.
    #[test]
    fn a_breakpoint_stops_in_front_of_its_instruction() {
        let p = program(CALLS, 2);
        let (count, mut m) = (p.at("count"), p.machine);
        m.hooks.set_breakpoints(&[count as i32, count as i32]);
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!((m.cpu.regs.pc as u32, m.frames, m.debug_open), (count, 0, true));
        let before = m.bus.ram[0];
        assert_eq!(m.run_frame_debug(RESUME), stop::BREAKPOINT);
        assert_eq!((m.cpu.regs.pc as u32, m.bus.ram[0]), (count, before.wrapping_add(1)), "one pass of the routine between the stops");
        assert_eq!(m.frames, 0, "the frame stays open");
    }

    // Stops through a frame, each resumed, leave it as a plain one makes it: the devices brought to time at each stop change nothing.
    #[test]
    fn a_frame_stopped_and_resumed_is_the_plain_frame() {
        let p = program(CALLS, 2);
        let (count, irq) = (p.at("count"), p.at("irq"));
        let (mut a, mut b) = (program(CALLS, 2).machine, p.machine);
        b.hooks.set_breakpoints(&[count as i32, count as i32, irq as i32, irq as i32]);
        for _ in 0..3 {
            a.advance();
            assert!(run_out(&mut b) > 100);
            let (sa, sb) = (sound(&mut a), sound(&mut b));
            assert_eq!((state(&b), b.frame_bytes(), sb), (state(&a), a.frame_bytes(), sa));
        }
    }

    // A stop brings the VDP and the PSG to the bus's time, so a unit read there is the present's: a seeded fault that left them behind passed every test (Endou_Native.md §15.8).
    #[test]
    fn a_stop_brings_every_device_to_its_time() {
        let p = program(CALLS, 2);
        let (count, mut m) = (p.at("count"), p.machine);
        m.hooks.set_breakpoints(&[count as i32, count as i32]);
        for _ in 0..300 {
            assert_eq!(m.run_frame_debug(RESUME), stop::BREAKPOINT);
        }
        let (vdp, psg) = (unit_values(&m, VDP).unwrap(), m.bus.sound.ticks);
        m.bus.settle();
        assert_eq!((unit_values(&m, VDP).unwrap(), m.bus.sound.ticks), (vdp, psg));
        assert!((1..200).contains(&m.bus.vdp.line), "mid-frame: line {}", m.bus.vdp.line);
    }

    // EACH stops in front of every instruction, and each unchecked resume moves the machine by one.
    #[test]
    fn each_stops_in_front_of_every_instruction() {
        let p = program(CALLS, 2);
        let (looping, count, mut m) = (p.at("loop"), p.at("count"), p.machine);
        m.hooks.configure(flag::EACH, i32::MIN, -1);
        assert_eq!(m.run_frame_debug(0), stop::EACH);
        let mut seen = Vec::new();
        for _ in 0..16 {
            seen.push(m.cpu.regs.pc as u32);
            assert_eq!(m.run_frame_debug(RESUME), stop::EACH);
        }
        let start = seen.iter().position(|&pc| pc == looping).unwrap();
        assert_eq!(&seen[start..start + 5], [looping, count, count + 3, count + 4, looping + 3], "CALL, LD HL, INC (HL), RET, JR");
    }

    // A CALL pushes and RET pops; a depth target steps out of the routine; the frame interrupt stops in front of its handler with an IRQ in the log, and Pause's NMI with an NMI.
    #[test]
    fn the_call_stack_follows_calls_interrupts_and_returns() {
        let p = program(CALLS, 2);
        let (looping, count, irq, nmi, mut m) = (p.at("loop"), p.at("count"), p.at("irq"), p.at("nmi"), p.machine);
        m.hooks.configure(flag::CALLS, i32::MIN, -1);
        m.hooks.set_breakpoints(&[count as i32 + 3, count as i32 + 3]);
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!(m.hooks.stack, [(looping, count)]);
        m.hooks.set_breakpoints(&[]);
        m.hooks.configure(flag::CALLS, 0, -1);
        assert_eq!(m.run_frame_debug(RESUME), stop::DEPTH);
        assert_eq!((m.cpu.regs.pc as u32, m.hooks.stack.len()), (looping + 3, 0), "out of the routine at the JR");
        m.hooks.configure(flag::CALLS | flag::INTERRUPTS, i32::MIN, -1);
        assert_eq!(m.run_frame_debug(RESUME), stop::INTERRUPT);
        assert_eq!(m.cpu.regs.pc as u32, irq);
        let top = *m.hooks.calls_log.last().unwrap();
        assert_eq!((top.kind, top.target), (kind::IRQ, irq));
        while m.run_frame_debug(RESUME) != 0 {}
        m.pads[0] = crate::io::PAUSE as u32;
        assert_eq!(m.run_frame_debug(0), stop::INTERRUPT);
        let top = *m.hooks.calls_log.last().unwrap();
        assert_eq!((top.kind, top.target, m.cpu.regs.pc as u32), (kind::NMI, nmi, nmi));
    }

    // A watch logs the routine's store on the bus and in work RAM with the storing instruction's address; a data breakpoint stops in front of the next instruction.
    #[test]
    fn watches_and_data_breakpoints_see_stores_on_the_bus_and_in_ram() {
        let p = program(CALLS, 2);
        let (count, mut m) = (p.at("count"), p.machine);
        m.hooks.configure(flag::WRITES, i32::MIN, -1);
        m.hooks.set_ranges(0, &[RAM_ID, 0, 0, Z80BUS_ID, 0xC000, 0xC000]);
        assert_eq!(m.run_frame_debug(0), 0);
        let log = std::mem::take(&mut m.hooks.writes_log);
        let ram: Vec<_> = log.iter().filter(|w| w.space == RAM_ID).collect();
        assert!(!ram.is_empty() && ram.iter().all(|w| (w.address, w.pc) == (0, count + 3)));
        assert_eq!(ram.last().unwrap().value, m.bus.ram[0] as u32);
        assert_eq!(log.iter().filter(|w| w.space == Z80BUS_ID && w.address == 0xC000).count(), ram.len(), "the same stores on the bus");
        assert!(log.iter().all(|w| w.space != CARTRAM_ID));
        m.hooks.set_ranges(0, &[]);
        m.hooks.set_ranges(1, &[RAM_ID, 0, 0]);
        assert_eq!(m.run_frame_debug(0), stop::DATA);
        assert_eq!(m.cpu.regs.pc as u32, count + 4, "in front of the RET after the store");
        assert!(!m.bus.watch && m.bus.landed.is_empty(), "the bus reports nothing between debugged frames");
    }

    // Sega's mapper with its RAM in slot 2: a store at $8000 is reported in CARTRAM at its offset, and not in work RAM.
    #[test]
    fn a_store_in_the_cartridge_s_ram_is_reported_there() {
        let p = program("    ld a,$08\n    ld ($FFFC),a\n    ld a,$5A\n    ld ($8001),a\n    halt\n", 4);
        let mut m = p.machine;
        assert!(m.bus.cart.ram.len() > 0);
        m.hooks.configure(flag::WRITES, i32::MIN, -1);
        m.hooks.set_ranges(0, &[CARTRAM_ID, 0, 0x7FFF, RAM_ID, 0, 0x1FFF]);
        assert_eq!(m.run_frame_debug(0), 0);
        let log: Vec<_> = m.hooks.writes_log.iter().map(|w| (w.space, w.address, w.value, w.pc)).collect();
        assert_eq!(log, [(RAM_ID, 0x1FFC, 0x08, 2), (CARTRAM_ID, 1, 0x5A, 7)], "$FFFC lands in work RAM's copy, $8001 in the cartridge's RAM");
    }

    // Coverage marks each instruction run and nothing else; the profile charges the routine's three instructions to it.
    #[test]
    fn coverage_and_the_profile_charge_what_ran() {
        let p = program(CALLS, 2);
        let (looping, count, mut m) = (p.at("loop"), p.at("count"), p.machine);
        m.hooks.configure(flag::CALLS | flag::PROFILING | 1 << flag::COVERAGE, i32::MIN, -1);
        assert_eq!(m.run_frame_debug(0), 0);
        let mut bits = vec![0u8; 1 << 13];
        let mut n = 0;
        drain_coverage(&mut m.hooks, 0, &mut bits, &mut n);
        let hit = |at: u32| bits[(at >> 3) as usize] >> (at & 7) & 1 != 0;
        assert!([0, 1, looping, looping + 3, count, count + 3, count + 4].iter().all(|&at| hit(at)));
        assert!(!hit(count + 1) && !hit(looping + 1) && !hit(0x66), "operand bytes and the NMI's handler never ran");
        let mut pairs = vec![0i64; 64];
        let k = drain_profile(&mut m.hooks, &mut pairs);
        let routine = pairs[..2 * k].chunks(2).find(|p| p[0] == count as i64).map(|p| p[1]).unwrap();
        let calls = m.hooks.calls_log.iter().filter(|c| c.target == count && c.kind == kind::CALL).count() as i64;
        assert!(calls > 0 && (3 * calls - 3..=3 * calls).contains(&routine), "three instructions a call, the frame's last perhaps unfinished: {routine} for {calls}");
    }

    // The registers are beryl-z80's list; the units are the VDP, the PSG, the board and the I/O chip, each answered with its count, and the id past them refused.
    #[test]
    fn the_registers_and_units_answer_as_machine_info_names_them() {
        use emusen_native::core::Core;
        let mut m = program(CALLS, 2).machine;
        m.advance();
        let info = m.machine_info();
        assert_eq!(info.processors[0].registers.len(), 18);
        assert_eq!((info.processors[0].registers[11].0.as_str(), info.processors[0].code_space), ("PC", Some(Z80BUS_ID)));
        let r = m.debug_registers(0).unwrap();
        assert_eq!((r[10], r[11], r[15]), (m.cpu.regs.sp as i64, m.cpu.regs.pc as i64, 1), "SP, PC and IM 1");
        let units = m.units();
        assert_eq!(units.iter().map(|u| (u.id, u.name.as_str(), u.kind.as_str())).collect::<Vec<_>>(), [(256, "VDP", "video"), (257, "PSG", "audio"), (258, "Board", "cartridge"), (259, "IO", "io")]);
        for u in &units {
            assert_eq!(m.debug_registers(u.id).unwrap().len(), u.registers.len(), "{}", u.name);
        }
        assert_eq!(m.debug_registers(260), Err(emusen_native::core::status::NOT_SUPPORTED));
        let value = |id: u32, name: &str| m.debug_registers(id).unwrap()[units.iter().find(|u| u.id == id).unwrap().registers.iter().position(|r| r.0 == name).unwrap()];
        assert_eq!((value(VDP, "R1"), value(VDP, "Variant"), value(VDP, "Lines")), (0x20, 2, 192));
        assert_eq!((value(PSG, "Volume0"), value(PSG, "Latch")), (0xF, 1), "the latch byte $9F: tone 0's attenuation, silent");
        assert_eq!((value(BOARD, "Mapper"), value(IO, "MemoryControl")), (0, 0xAB));
        let request = emusen_native::core::Create { image: &[], settings: Default::default(), files: Vec::new(), pixel_formats: 1, host_abi_version: emusen_native::core::sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None };
        let empty = Machine::create_empty("sms", &request).unwrap();
        assert_eq!(empty.units().iter().map(|u| u.name.as_str()).collect::<Vec<_>>(), ["VDP", "PSG", "IO"], "an empty slot has no board, a seeded fault's listing of one passed every test (Endou_Native.md §15.8)");
        assert_eq!(empty.debug_registers(BOARD), Err(emusen_native::core::status::NOT_SUPPORTED));
        let sg = Machine::new(Media::read(&[0u8; 0x2000]).unwrap(), Market::Japan, Model::Sg1000, &[0u8; 0x2000]);
        assert_eq!(sg.units().iter().map(|u| u.name.as_str()).collect::<Vec<_>>(), ["VDP", "PSG", "Board"], "the SG-1000 has no ports $3E and $3F");
        assert_eq!(sg.debug_registers(VDP).unwrap()[sg.units()[0].registers.iter().position(|r| r.0 == "Variant").unwrap()], 4);
        // A console with an FM unit lists it last, its registers as the chip and port $F2 hold them (Endou_Native.md §16.8).
        let image = crate::programs::images::image(&crate::programs::images::OPLL);
        let mut fm = Machine::new(Media::read(&image).unwrap(), Market::Japan, Model::JapaneseSms, &image);
        for _ in 0..30 {
            fm.advance();
        }
        let units = fm.units();
        assert_eq!(units.iter().map(|u| (u.id, u.name.as_str(), u.kind.as_str())).collect::<Vec<_>>()[4], (FM, "FM", "audio"));
        let regs = fm.debug_registers(FM).unwrap();
        let at = |name: &str| units[4].registers.iter().position(|r| r.0 == name).unwrap();
        assert_eq!(regs.len(), 65);
        assert_eq!((regs[at("Control")], regs[at("User0")], regs[at("Fnum0")], regs[at("Block0")], regs[at("Key0")]), (1, 0x21, 0x120, 4, 1), "the program's first voice");
    }

    // The bus reads as the Z80 sees it, mirrors and all, with no side effect, and takes no write.
    #[test]
    fn the_bus_reads_as_the_z80_sees_it_and_changes_nothing() {
        use emusen_native::core::Core;
        let mut m = program(CALLS, 2).machine;
        m.advance();
        m.bus.ram[0x10] = 0xAB;
        let before = state(&m);
        let mut out = [0u8; 4];
        m.space_read(Z80BUS_ID, 0xC010, &mut out[..1]).unwrap();
        m.space_read(Z80BUS_ID, 0xE010, &mut out[1..2]).unwrap();
        m.space_read(Z80BUS_ID, 0xFFFF, &mut out[2..4]).unwrap();
        assert_eq!(out, [0xAB, 0xAB, m.bus.ram[0x1FFF], m.bus.cart.rom[0]], "work RAM, its mirror, and the wrap to $0000");
        assert_eq!(state(&m), before);
        assert_eq!((m.space_size(Z80BUS_ID), m.space_write(Z80BUS_ID, 0xC000, &[1])), (Ok(0x10000), Err(emusen_native::core::status::READ_ONLY)));
        let info = m.machine_info();
        let bus = &info.spaces[0];
        assert_eq!((bus.id, bus.name.as_str(), bus.read_only, bus.view, bus.reports_stores), (Z80BUS_ID, "Z80BUS", true, true, true));
        assert_eq!(info.spaces.iter().filter(|s| s.reports_stores).map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Z80BUS", "RAM"]);
    }

    // The code reads in the Z80's instruction set on the bus, and in the ROM at its offsets past 64 KiB.
    #[test]
    fn the_code_lists_on_the_bus_and_in_a_space_at_its_offsets() {
        use emusen_native::core::Core;
        let p = program(CALLS, 16);
        let (main, mut m) = (p.at("main"), p.machine);
        let text = |list: Vec<Instruction>| list.iter().map(|i| (i.address, format!("{} {}", i.mnemonic, i.operands).trim().to_owned())).collect::<Vec<_>>();
        assert_eq!(text(Core::debug_disassemble(&mut m, 0, Z80BUS_ID, 0, 2).unwrap()), [(0, "DI".to_owned()), (1, format!("JP ${main:04X}"))]);
        m.bus.cart.rom[0x1_FFFE..0x2_0001].copy_from_slice(&[0x3E, 0x05, 0xC9]);
        assert_eq!(text(Core::debug_disassemble(&mut m, 0, ROM_ID, 0x1_FFFE, 2).unwrap()), [(0x1_FFFE, "LD A,$05".to_owned()), (0x2_0000, "RET".to_owned())]);
        assert_eq!(Core::debug_disassemble(&mut m, 0, Z80BUS_ID, 0xFFFF, 2).unwrap()[1].address, 0, "the bus wraps");
        assert_eq!(Core::debug_disassemble(&mut m, 1, Z80BUS_ID, 0, 1).err(), Some(emusen_native::core::status::NOT_SUPPORTED));
        assert_eq!(Core::debug_disassemble(&mut m, 0, 99, 0, 1).err(), Some(emusen_native::core::status::NO_SUCH_SPACE));
        assert_eq!(Core::debug_disassemble(&mut m, 0, Z80BUS_ID, 0, 10_000).unwrap().len(), 4096);
    }

    #[test]
    fn debug_set_register_masks_widths_and_rejects_read_only() {
        use emusen_native::core::Core;
        let mut m = program(CALLS, 4).machine;
        m.debug_set_register(0, 0, 0x1_ABCD).unwrap();
        m.debug_set_register(0, 11, 0x9_1234).unwrap();
        m.debug_set_register(0, 15, 0xFF).unwrap();
        m.debug_set_register(0, 16, 0xFE).unwrap();
        assert_eq!((m.cpu.regs.af, m.cpu.regs.pc, m.cpu.regs.im, m.cpu.regs.iff1), (0xABCD, 0x1234, 3, false));
        assert_eq!(m.debug_set_register(0, 18, 0), Err(status::NOT_SUPPORTED));
        assert_eq!(m.debug_set_register(1, 0, 0), Err(status::NOT_SUPPORTED));

        m.debug_set_register(VDP, 0, 0x1_24).unwrap();
        m.debug_set_register(VDP, 13, 0xFFFF).unwrap();
        m.debug_set_register(VDP, 14, 0xFF).unwrap();
        assert_eq!((m.bus.vdp.regs[0], m.bus.vdp.address, m.bus.vdp.code), (0x24, 0x3FFF, 3));
        assert_eq!(m.debug_set_register(VDP, 11, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(VDP, 20, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(VDP, 25, 0), Err(status::NOT_SUPPORTED));

        m.debug_set_register(PSG, 0, 0xFFF).unwrap();
        m.debug_set_register(PSG, 3, 0xFF).unwrap();
        m.debug_set_register(PSG, 4, 0xFF).unwrap();
        assert_eq!((m.bus.sound.psg.tone[0], m.bus.sound.psg.noise, m.bus.sound.psg.volume[0]), (0x3FF, 7, 0x0F));

        m.debug_set_register(BOARD, 4, 3).unwrap();
        assert_eq!(m.bus.cart.slots[2], 3 * 0x4000);
        assert_eq!(m.debug_set_register(BOARD, 0, 0), Err(status::READ_ONLY));
        m.debug_set_register(IO, 0, 0x1_55).unwrap();
        assert_eq!(m.bus.memory_control, 0x55);

        let image = crate::programs::images::image(&crate::programs::images::OPLL);
        let mut fm = Machine::new(Media::read(&image).unwrap(), Market::Japan, Model::JapaneseSms, &image);
        fm.debug_set_register(FM, 11, 0x3FF).unwrap();
        fm.debug_set_register(FM, 29, 0xFF).unwrap();
        fm.debug_set_register(FM, 56, 0xFF).unwrap();
        let vals = fm.debug_registers(FM).unwrap();
        assert_eq!((vals[11], vals[29], vals[56]), (0x1FF, 1, 0x0F));
    }

    #[test]
    fn debug_disassemble_ex_honours_auto_and_refuses_other_flags() {
        use emusen_native::core::Core;
        let mut m = program(CALLS, 2).machine;
        let key = |list: Vec<Instruction>| list.into_iter().map(|i| (i.address, i.bytes, i.mnemonic, i.operands)).collect::<Vec<_>>();
        let plain = key(Core::debug_disassemble(&mut m, 0, Z80BUS_ID, 0, 3).unwrap());
        let ex = key(Core::debug_disassemble_ex(&mut m, 0, Z80BUS_ID, 0, 3, disasm::AUTO).unwrap());
        assert_eq!(plain, ex);
        assert_eq!(Core::debug_disassemble_ex(&mut m, 0, Z80BUS_ID, 0, 1, disasm::M8).err(), Some(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_disassemble_ex(&mut m, 1, Z80BUS_ID, 0, 1, disasm::AUTO).err(), Some(status::NOT_SUPPORTED));
    }

    #[test]
    fn debug_reads_watch_and_side_effect_free_read_ahead_break() {
        use emusen_native::debug::range;
        let src = "
            di
            ld a,$42
            ld ($C010),a
            xor a
        rd: ld a,($C010)
            inc a
            ld ($C011),a
            halt
        ";
        let p = program(src, 2);
        let rd_pc = p.at("rd");
        let mut m = p.machine;
        m.hooks.configure(flag::READS, i32::MIN, -1);
        m.hooks.set_ranges(range::READ_WATCH, &[RAM_ID, 0x10, 0x10, Z80BUS_ID, 0xC010, 0xC010]);
        assert_eq!(m.run_frame_debug(0), 0);
        let ram_reads: Vec<_> = m.hooks.reads_log.iter().filter(|r| r.space == RAM_ID).collect();
        assert_eq!(ram_reads.len(), 1);
        assert_eq!((ram_reads[0].address, ram_reads[0].value, ram_reads[0].pc, ram_reads[0].kind), (0x10, 0x42, rd_pc, range::READ_WATCH));
        assert_eq!(m.hooks.reads_log.iter().filter(|r| r.space == Z80BUS_ID).count(), 1);

        let mut m2 = program(src, 2).machine;
        m2.hooks.configure(flag::READS, i32::MIN, -1);
        m2.hooks.set_ranges(range::READ_BREAK, &[RAM_ID, 0x10, 0x10]);
        assert_eq!(m2.run_frame_debug(0), stop::READ);
        assert_eq!((m2.cpu.regs.pc as u32, m2.cpu.regs.af >> 8), (rd_pc, 0), "stopped before load ran");
        assert_eq!(m2.hooks.reads_log.len(), 1);
        assert_eq!((m2.hooks.reads_log[0].value, m2.hooks.reads_log[0].kind), (0x42, range::READ_BREAK));
        assert_eq!(m2.run_frame_debug(RESUME), 0);
        assert_eq!(m2.bus.ram[0x11], 0x43);
    }

    #[test]
    fn debug_trace_records_stream_and_stops_cleanly_on_ring_full() {
        use emusen_native::core::Core;
        use emusen_native::debug::trace_rec;
        let mut a = program(CALLS, 2).machine;
        let mut b = program(CALLS, 2).machine;
        b.debug.trace_cap = 32;
        b.debug_set_trace(1, trace_cfg::MEMORY | trace_cfg::REGISTERS | trace_cfg::CLEAR).unwrap();
        let mut drained = Vec::new();
        let mut ring_stops = 0u32;
        let mut why = b.run_frame_debug_with(0, &mut 0);
        while why != 0 {
            assert_eq!(why, stop::RING);
            ring_stops += 1;
            let waiting = b.debug_trace_waiting().unwrap();
            assert_eq!(waiting, 32);
            let mut chunk = vec![TraceRecord::default(); waiting];
            let n = b.debug_trace_drain(&mut chunk).unwrap();
            assert_eq!(n, waiting);
            drained.extend(chunk);
            why = b.run_frame_debug_with(RESUME, &mut 0);
        }
        let rem = b.debug_trace_waiting().unwrap();
        if rem > 0 {
            let mut chunk = vec![TraceRecord::default(); rem];
            let n = b.debug_trace_drain(&mut chunk).unwrap();
            drained.extend(&chunk[..n]);
        }
        a.advance();
        assert!(ring_stops > 10);
        assert!(drained.iter().any(|r| r.flags & trace_rec::CALL != 0));
        assert!(drained.iter().any(|r| r.flags & trace_rec::RETURN != 0));
        assert!(drained.iter().any(|r| r.flags & trace_rec::MEM_WRITE != 0));
        assert!(drained.iter().any(|r| r.flags & trace_rec::INTERRUPT != 0));
        assert!(drained.iter().all(|r| r.reg_count == 8 && r.scanline >= 0 && r.dot >= 0));
        let (sa, sb) = (sound(&mut a), sound(&mut b));
        assert_eq!((state(&b), b.frame_bytes(), sb), (state(&a), a.frame_bytes(), sa));
    }

    #[test]
    fn debug_events_raster_and_exact_halt_without_retrigger() {
        use emusen_native::core::Core;
        use emusen_native::debug::hw_events;
        let src = "
            di
            ld sp,$DFF0
            ld a,$00
            out ($BF),a
            ld a,$40
            out ($BF),a
            ld a,$55
            out ($BE),a
            ld a,$00
            out ($BF),a
            ld a,$C0
            out ($BF),a
            ld a,$3F
            out ($BE),a
            ld a,$90
            out ($7F),a
            ld a,$01
            ld ($FFFF),a
            in a,($BF)
        lp: jr lp
        ";
        let mut m = program(src, 4).machine;
        let all = hw_event::PPU_WRITE | hw_event::PPU_READ | hw_event::VRAM_WRITE | hw_event::PALETTE_WRITE | hw_event::APU | hw_event::MAPPER;
        m.debug_set_events(all, 40, raster::NONE).unwrap();
        let mut detail = 0u64;
        assert_eq!(m.run_frame_debug_with(0, &mut detail), stop::SCANLINE);
        let rp = m.debug_raster().unwrap();
        assert_eq!((rp.scanline, rp.total_scanlines, rp.dots_per_scanline), (40, 262, 342));
        assert_eq!(detail, ((rp.scanline as u64) << 32) | (rp.dot as u64));
        assert!(!m.debug_events(hw_events::CURRENT_FRAME).unwrap().is_empty());
        assert_eq!(m.run_frame_debug_with(RESUME, &mut detail), 0, "resume does not retrigger scanline 40");
        let evs = m.debug_events(hw_events::LAST_FRAME).unwrap();
        assert!(evs.iter().any(|e| e.category == hw_event::PPU_WRITE && e.flags as u32 & hw_event_flag::LATCH_SECOND != 0));
        assert!(evs.iter().any(|e| e.category == hw_event::VRAM_WRITE && e.value == 0x55));
        assert!(evs.iter().any(|e| e.category == hw_event::PALETTE_WRITE && e.value == 0x3F));
        assert!(evs.iter().any(|e| e.category == hw_event::PPU_READ));
        assert!(evs.iter().any(|e| e.category == hw_event::APU && e.value == 0x90));
        assert!(evs.iter().any(|e| e.category == hw_event::MAPPER && e.address == 0xFFFF));

        m.debug_set_events(0, 50, 120).unwrap();
        assert_eq!(m.run_frame_debug_with(0, &mut detail), stop::SCANLINE | stop::DOT);
        let rp2 = m.debug_raster().unwrap();
        assert!(rp2.scanline == 50 && rp2.dot >= 120);
        assert_eq!(m.run_frame_debug_with(RESUME, &mut detail), 0, "non-retriggering resume");

        m.debug_set_events(0, raster::ANY, 100).unwrap();
        assert_eq!(m.run_frame_debug_with(0, &mut detail), stop::DOT);
        let l1 = m.debug_raster().unwrap().scanline;
        assert_eq!(m.run_frame_debug_with(RESUME, &mut detail), stop::DOT);
        let l2 = m.debug_raster().unwrap().scanline;
        assert_ne!(l1, l2, "ANY scanline advances to next scanline's dot");
    }

    #[test]
    fn debug_cdl_tracks_code_data_ppu_and_write_modes() {
        use emusen_native::core::Core;
        let src = "
            di
            ld sp,$DFF0
            ld a,$04
            out ($BF),a
            ld a,$80
            out ($BF),a
            ld a,$40
            out ($BF),a
            ld a,$81
            out ($BF),a
            ld a,$0E
            out ($BF),a
            ld a,$82
            out ($BF),a
            ld a,$7E
            out ($BF),a
            ld a,$85
            out ($BF),a
            ld a,$00
            out ($BF),a
            ld a,$40
            out ($BF),a
            ld a,$AA
            out ($BE),a
            ld a,$00
            out ($BF),a
            ld a,$C0
            out ($BF),a
            ld a,$3F
            out ($BE),a
        go: call sub
            jr go
        sub: ld a,($C000)
            inc a
            ld ($C000),a
            ret
        ";
        let p = program(src, 2);
        let (go, sub) = (p.at("go") as usize, p.at("sub") as usize);
        let mut m = p.machine;
        for sp in [Z80BUS_ID, RAM_ID, VRAM_ID, CRAM_ID, ROM_ID] {
            m.debug_set_cdl(sp, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
        }
        assert_eq!(m.run_frame_debug(0), 0);
        let rom_cdl = m.debug_cdl_read(ROM_ID).unwrap();
        assert!(rom_cdl[go] & cdl::EXEC_OPCODE as u8 != 0);
        assert!(rom_cdl[go + 1] & cdl::EXEC_OPERAND as u8 != 0);
        assert!(rom_cdl[go] & cdl::JUMP_TARGET as u8 != 0);
        assert!(rom_cdl[sub] & cdl::SUB_ENTRY as u8 != 0);
        let ram_cdl = m.debug_cdl_read(RAM_ID).unwrap();
        assert_eq!(ram_cdl[0] & (cdl::DATA_READ | cdl::DATA_WRITE) as u8, (cdl::DATA_READ | cdl::DATA_WRITE) as u8);
        let vram_cdl = m.debug_cdl_read(VRAM_ID).unwrap();
        assert!(vram_cdl[0] & cdl::DATA_WRITE as u8 != 0);
        assert!(vram_cdl[0] & cdl::DRAWN_PPU as u8 != 0);
        let cram_cdl = m.debug_cdl_read(CRAM_ID).unwrap();
        assert!(cram_cdl[0] & cdl::DATA_WRITE as u8 != 0);
        assert!(cram_cdl[0] & cdl::DRAWN_PPU as u8 != 0);

        assert_eq!(m.debug_cdl_write(RAM_ID, 4, &[0x05], cdl_write::SET).unwrap(), 1);
        assert_eq!(m.debug_cdl_write(RAM_ID, 4, &[0x10], cdl_write::OR).unwrap(), 1);
        assert_eq!(m.debug_cdl_read(RAM_ID).unwrap()[4], 0x15);
        m.debug_set_cdl(RAM_ID, 0).unwrap();
        assert_eq!(m.debug_cdl_read(RAM_ID).unwrap()[4], 0x15, "disarm preserves bitmap");
    }

    #[test]
    fn phases_audio_peek_mutes_and_debug_config_survive_state_load() {
        use emusen_native::core::Core;
        let image = crate::programs::images::image(&crate::programs::images::VOICES);
        let media = Media::read(&image).unwrap();
        let mut a = Machine::new(media.clone(), Market::Americas, Model::Sms2, &image);
        let mut b = Machine::new(media, Market::Americas, Model::Sms2, &image);
        b.debug_set_trace(1, trace_cfg::MEMORY | trace_cfg::REGISTERS).unwrap();
        b.debug_set_events(hw_event::PPU_WRITE | hw_event::APU, raster::NONE, raster::NONE).unwrap();
        b.debug_set_cdl(ROM_ID, cdl_cfg::ARM).unwrap();
        b.hooks.configure(flag::CALLS | flag::WRITES | flag::READS | flag::PROFILING | 1 << flag::COVERAGE, i32::MIN, -1);
        for _ in 0..3 {
            a.advance();
            while b.run_frame_debug(RESUME) != 0 {
                let n = b.debug_trace_waiting().unwrap();
                let mut tmp = vec![TraceRecord::default(); n];
                b.debug_trace_drain(&mut tmp).unwrap();
            }
            let n = b.debug_trace_waiting().unwrap();
            let mut tmp = vec![TraceRecord::default(); n];
            b.debug_trace_drain(&mut tmp).unwrap();
            let mut peeked = vec![0i16; a.audio_buffered()];
            let pn = a.peek_audio(&mut peeked);
            assert_eq!(pn, peeked.len());
            let drained_a = sound(&mut a);
            let drained_b = sound(&mut b);
            assert_eq!(peeked, drained_a);
            assert_eq!((state(&b), b.frame_bytes(), drained_b), (state(&a), a.frame_bytes(), drained_a));
        }
        assert_eq!(a.phases().len(), 3);
        assert!(a.phases().iter().all(|&ns| ns >= 0));

        let saved = state(&b);
        b.set_mutes(0x0F).unwrap();
        b.load_state(&saved).unwrap();
        assert_eq!((b.debug.trace_mask, b.debug.event_categories, b.debug.cdl_armed[ROM_ID as usize], b.bus.sound.mutes), (1, hw_event::PPU_WRITE | hw_event::APU, true, 0x0F));
        for i in 0..20 {
            a.advance();
            b.advance();
            let _ = sound(&mut a);
            let s = sound(&mut b);
            if i > 0 {
                assert!(s.iter().all(|&x| x == 0), "all PSG channels muted on frame {i}");
            }
        }
        assert_eq!(state(&b), state(&a), "muting preserves bit-exact save state");
        b.debug_set_events(0, 999, 0).unwrap();
        assert_eq!(b.run_frame_debug(0), 0, "out-of-range scanline never halts");
        b.debug_set_events(0, 10, 999).unwrap();
        assert_eq!(b.run_frame_debug(0), 0, "out-of-range dot never halts");
        assert_eq!(b.debug_set_trace(1 << 2, 0), Err(status::NOT_SUPPORTED));
        assert_eq!(b.debug_set_events(0, raster::ANY, raster::NONE), Err(status::NOT_SUPPORTED));
        assert_eq!(b.debug_set_cdl(99, cdl_cfg::ARM), Err(status::NO_SUCH_SPACE));
        assert_eq!(b.debug_cdl_write(RAM_ID, 0, &[1], 2), Err(status::NOT_SUPPORTED));
    }

    #[test]
    fn reports_loads_vdp_io_raster_halt_and_sega_bank_shift_remap() {
        use emusen_native::core::Core;
        // Space reports_loads metadata covers Z80BUS, ROM, RAM, CARTRAM, BIOS and excludes VRAM/CRAM.
        let p = program("di\nloop: in a,($7E)\n in a,($BF)\n jp loop\n", 2);
        let mut m = p.machine;
        let info = m.machine_info();
        for sp in &info.spaces {
            let expect = matches!(sp.id, Z80BUS_ID | ROM_ID | RAM_ID | CARTRAM_ID) || sp.name == "BIOS";
            assert_eq!(sp.reports_loads, expect, "space {} reports_loads", sp.name);
        }
        // Scanline halt still triggers when stepped Z80 instructions perform VDP port I/O catching up VDP.
        m.debug_set_events(0, 12, raster::NONE).unwrap();
        let mut detail = 0u64;
        let why = m.run_frame_debug_with(0, &mut detail);
        assert_eq!(why, stop::SCANLINE);
        assert_eq!((detail >> 32) as i32, 12);
        assert_eq!(crossed_raster(262, (10, 100), (14, 20), 12, raster::NONE), stop::SCANLINE);

        // Sega $FFFC bank-shift via BOARD Control register immediately remaps slots with shift applied.
        let mut big = vec![0u8; 32 * 0x4000];
        for bank in 0..32usize {
            big[bank * 0x4000 + 0x10] = bank as u8;
        }
        let media = Media::read(&big).unwrap();
        let mut s = Machine::new(media, Market::Americas, Model::Sms2, &big);
        assert_eq!(s.bus.peek(0x4010), 1);
        set_register(&mut s, BOARD, 1, 1).unwrap();
        assert_eq!(s.bus.peek(0x4010), 0x19, "shift +$18 applied to slot 1");
        set_register(&mut s, BOARD, 3, 2).unwrap();
        assert_eq!(s.bus.peek(0x4010), 0x1A, "Bank1 write preserves active shift");
    }
}
