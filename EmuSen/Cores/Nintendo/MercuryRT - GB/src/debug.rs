//! Debugger state and observed bus for MercuryRT: hooks, trace ring, hardware events, raster halts, and CDL.

use std::collections::VecDeque;

pub use emusen_native::core::{HwEvent, RasterPos, TraceRecord};
pub use emusen_native::debug::{Call, Hooks, Range, Read, Write, cdl, cdl_cfg, cdl_write, flag, hw_event, hw_event_flag, hw_events, kind, range, raster, stop, trace_cfg, trace_rec};

use crate::cpu::{Cpu, CpuBus, FLAG_C, FLAG_Z};
use crate::memory::bus::{MemoryBus, VRAM_BANK_SIZE};

/// One bit for each of the CPU's 64K addresses: coverage's width for processor 0.
pub const COVERAGE_WIDTH: u32 = 16;

/// Upper bound on hardware events buffered in a single frame.
const MAX_FRAME_EVENTS: usize = 131_072;

/// The hooks a machine starts with: one processor, 64K addresses.
pub fn new_hooks() -> Hooks {
    Hooks::new(&[COVERAGE_WIDTH])
}

/// Host-side v1.20 debug state kept outside save states and preserved across resets and state loads.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugState {
    pub last_frame_ns: i64,
    pub trace_mask: u32,
    pub trace_flags: u32,
    pub trace_queue: VecDeque<TraceRecord>,
    pub event_categories: u32,
    pub stop_scanline: i32,
    pub stop_dot: i32,
    pub raster_pending: bool,
    pub current_events: Vec<HwEvent>,
    pub last_events: Vec<HwEvent>,
    pub cdl_armed: [bool; 5],
    pub cdl_maps: [Vec<u8>; 5],
    pub cdl_any: bool,
}

impl Default for DebugState {
    fn default() -> Self {
        Self::new()
    }
}

impl DebugState {
    pub fn new() -> Self {
        DebugState {
            last_frame_ns: 0,
            trace_mask: 0,
            trace_flags: 0,
            trace_queue: VecDeque::new(),
            event_categories: 0,
            stop_scanline: raster::NONE,
            stop_dot: raster::NONE,
            raster_pending: false,
            current_events: Vec::new(),
            last_events: Vec::new(),
            cdl_armed: [false; 5],
            cdl_maps: Default::default(),
            cdl_any: false,
        }
    }

    /// Maps trackable space ids (`ROM=0, VRAM=1, CARTRAM=2, WRAM=3, HRAM=5`) to CDL array slots.
    #[inline(always)]
    pub fn cdl_slot(space: u32) -> Option<usize> {
        match space {
            0 => Some(0),
            1 => Some(1),
            2 => Some(2),
            3 => Some(3),
            5 => Some(4),
            _ => None,
        }
    }

    pub fn refresh_cdl_any(&mut self) {
        self.cdl_any = self.cdl_armed.iter().any(|&a| a);
    }

    /// Resizes any allocated CDL bitmaps after a console-mode rebuild on state load.
    pub fn sync_cdl_sizes(&mut self, sizes: [usize; 5]) {
        for (i, &size) in sizes.iter().enumerate() {
            if !self.cdl_maps[i].is_empty() || self.cdl_armed[i] {
                self.cdl_maps[i].resize(size, 0);
            }
        }
    }

    #[inline(always)]
    pub fn cdl_vram_mut(&mut self) -> Option<&mut [u8]> {
        self.cdl_armed[1].then_some(self.cdl_maps[1].as_mut_slice())
    }

    #[inline(always)]
    pub fn mark_cdl(&mut self, space: u32, offset: u32, bit: u8) {
        if let Some(slot) = Self::cdl_slot(space)
            && self.cdl_armed[slot]
            && let Some(cell) = self.cdl_maps[slot].get_mut(offset as usize)
        {
            *cell |= bit;
        }
    }

    #[inline(always)]
    pub fn needs_tick_observed(&self) -> bool {
        self.stop_scanline != raster::NONE || (self.event_categories & hw_event::DMA != 0) || self.cdl_any
    }

    #[inline(always)]
    pub fn check_raster_hit(&mut self, ly: u8, dot: i32) {
        if self.stop_scanline == raster::NONE {
            return;
        }
        let hit = match (self.stop_scanline, self.stop_dot) {
            (s, d) if s >= 0 && d == raster::NONE => ly as i32 == s && dot == 0,
            (s, d) if s >= 0 && d >= 0 => ly as i32 == s && dot == d,
            (s, d) if s == raster::ANY && d >= 0 => dot == d,
            _ => false,
        };
        if hit {
            self.raster_pending = true;
        }
    }

    pub fn raster_stop_bits(&self) -> u32 {
        match (self.stop_scanline, self.stop_dot) {
            (s, d) if s >= 0 && d == raster::NONE => stop::SCANLINE,
            (s, d) if s >= 0 && d >= 0 => stop::SCANLINE | stop::DOT,
            (s, d) if s == raster::ANY && d >= 0 => stop::DOT,
            _ => stop::FRAME,
        }
    }

    pub fn swap_frame_events(&mut self) {
        std::mem::swap(&mut self.last_events, &mut self.current_events);
        self.current_events.clear();
    }

    #[inline(always)]
    pub fn push_event(&mut self, event: HwEvent) {
        if self.current_events.len() < MAX_FRAME_EVENTS {
            self.current_events.push(event);
        }
    }

    pub(crate) fn note_hdma_block(&mut self, bus: &MemoryBus, src: u16, dst: u16, blocks: i32) {
        if self.event_categories & hw_event::DMA != 0 {
            self.push_event(HwEvent {
                size: std::mem::size_of::<HwEvent>() as u32,
                category: hw_event::DMA,
                scanline: bus.ppu.ly as i32,
                dot: bus.ppu.dot,
                address: 0x8000 | (dst & 0x1FFF) as u32,
                value: blocks as u32,
                pc: src as u32,
                processor: 0xFF,
                channel: 1,
                width: 16,
                flags: hw_event_flag::HDMA as u8,
            });
        }
        if self.cdl_any {
            self.mark_hdma_cdl(bus, src, dst, 16);
        }
    }

    fn mark_hdma_cdl(&mut self, bus: &MemoryBus, mut src: u16, mut dst: u16, bytes: usize) {
        let bank_off = (bus.vram_bank as usize).wrapping_mul(VRAM_BANK_SIZE);
        for _ in 0..bytes {
            if let Some((space, offset)) = bus.reported_read_space(src) {
                self.mark_cdl(space, offset, cdl::DATA_READ as u8);
            }
            let vram_off = bank_off.wrapping_add((dst & 0x1FFF) as usize);
            self.mark_cdl(1, vram_off as u32, cdl::DATA_WRITE as u8);
            src = src.wrapping_add(1);
            dst = dst.wrapping_add(1) & 0x1FFF;
        }
    }
}

/// Per-instruction trace accumulator filled by `ObservedBus` during `Cpu::step`.
#[derive(Default)]
pub struct StepTrace {
    pub active: bool,
    pub record_mem: bool,
    pub insn_bytes: [u8; 8],
    pub insn_len: u8,
    pub flags: u32,
    pub mem_addr: u64,
    pub mem_value: u64,
    pub mem_space: u8,
    pub mem_reads: u8,
    pub mem_writes: u8,
}

impl StepTrace {
    pub fn new(active: bool, record_mem: bool) -> Self {
        StepTrace {
            active,
            record_mem,
            mem_space: 0xFF,
            ..StepTrace::default()
        }
    }

    #[inline(always)]
    fn push_byte(&mut self, byte: u8) {
        if self.active && (self.insn_len as usize) < self.insn_bytes.len() {
            self.insn_bytes[self.insn_len as usize] = byte;
            self.insn_len += 1;
        }
    }

    #[inline(always)]
    fn note_read(&mut self, addr: u16, value: u8, space: u8) {
        if !self.active || !self.record_mem {
            return;
        }
        self.flags |= trace_rec::MEM_READ;
        if self.mem_reads == 0 {
            self.mem_addr = addr as u64;
            self.mem_value = value as u64;
            self.mem_space = space;
        } else if self.mem_reads == 1 && addr as u64 == self.mem_addr.wrapping_add(1) {
            self.flags |= trace_rec::MEM_16;
            self.mem_value |= (value as u64) << 8;
        }
        self.mem_reads = self.mem_reads.saturating_add(1);
    }

    #[inline(always)]
    fn note_write(&mut self, addr: u16, value: u8, space: u8) {
        if !self.active || !self.record_mem {
            return;
        }
        self.flags |= trace_rec::MEM_WRITE;
        if self.mem_writes == 0 {
            self.mem_addr = addr as u64;
            self.mem_value = value as u64;
            self.mem_space = space;
        } else if self.mem_writes == 1 {
            if addr as u64 == self.mem_addr.wrapping_add(1) {
                self.flags |= trace_rec::MEM_16;
                self.mem_value |= (value as u64) << 8;
            } else if (addr as u64).wrapping_add(1) == self.mem_addr {
                self.flags |= trace_rec::MEM_16;
                self.mem_addr = addr as u64;
                self.mem_value = (self.mem_value << 8) | value as u64;
            }
        }
        self.mem_writes = self.mem_writes.saturating_add(1);
    }
}

/// Predicts the 0..=2 data bus addresses the instruction at `cpu.pc` will load, without side effects.
pub fn predict_read_addresses(cpu: &Cpu, bus: &MemoryBus) -> ([u16; 2], usize) {
    let pc = cpu.pc;
    let op = bus.peek(pc);
    let mut out = [0u16; 2];
    match op {
        0x40..=0x7F if op != 0x76 && (op & 7) == 6 => {
            out[0] = cpu.hl();
            (out, 1)
        }
        0x80..=0xBF if (op & 7) == 6 => {
            out[0] = cpu.hl();
            (out, 1)
        }
        0x0A => {
            out[0] = cpu.bc();
            (out, 1)
        }
        0x1A => {
            out[0] = cpu.de();
            (out, 1)
        }
        0x2A | 0x3A | 0x34 | 0x35 => {
            out[0] = cpu.hl();
            (out, 1)
        }
        0xC1 | 0xD1 | 0xE1 | 0xF1 | 0xC9 | 0xD9 => {
            out[0] = cpu.sp;
            out[1] = cpu.sp.wrapping_add(1);
            (out, 2)
        }
        0xC0 if cpu.f & FLAG_Z == 0 => {
            out[0] = cpu.sp;
            out[1] = cpu.sp.wrapping_add(1);
            (out, 2)
        }
        0xC8 if cpu.f & FLAG_Z != 0 => {
            out[0] = cpu.sp;
            out[1] = cpu.sp.wrapping_add(1);
            (out, 2)
        }
        0xD0 if cpu.f & FLAG_C == 0 => {
            out[0] = cpu.sp;
            out[1] = cpu.sp.wrapping_add(1);
            (out, 2)
        }
        0xD8 if cpu.f & FLAG_C != 0 => {
            out[0] = cpu.sp;
            out[1] = cpu.sp.wrapping_add(1);
            (out, 2)
        }
        0xF0 => {
            out[0] = 0xFF00 | bus.peek(pc.wrapping_add(1)) as u16;
            (out, 1)
        }
        0xF2 => {
            out[0] = 0xFF00 | cpu.c as u16;
            (out, 1)
        }
        0xFA => {
            let lo = bus.peek(pc.wrapping_add(1)) as u16;
            let hi = bus.peek(pc.wrapping_add(2)) as u16;
            out[0] = lo | (hi << 8);
            (out, 1)
        }
        0xCB => {
            let cb = bus.peek(pc.wrapping_add(1));
            if (cb & 7) == 6 {
                out[0] = cpu.hl();
                (out, 1)
            } else {
                (out, 0)
            }
        }
        _ => (out, 0),
    }
}

/// Returns true if `address` is a PPU / CGB video control register.
#[inline(always)]
fn is_ppu_reg(address: u16, cgb: bool, dmg_compat: bool) -> bool {
    match address {
        0xFF40..=0xFF45 | 0xFF47..=0xFF4B => true,
        0xFF4F | 0xFF68..=0xFF6C if cgb => true,
        0xFF4F | 0xFF68 | 0xFF6A if dmg_compat => true,
        _ => false,
    }
}

/// Maps an APU register address (`$FF10..$FF3F`) to its channel index, or `0xFF` for master control.
#[inline(always)]
fn apu_channel(address: u16) -> u8 {
    match address {
        0xFF10..=0xFF14 => 0,
        0xFF16..=0xFF19 => 1,
        0xFF1A..=0xFF1E | 0xFF30..=0xFF3F => 2,
        0xFF20..=0xFF23 => 3,
        _ => 0xFF,
    }
}

/// The bus as the observed step sees it: forwards every access to `MemoryBus` and records hooks, trace, HW events, and CDL.
pub struct ObservedBus<'a> {
    pub bus: &'a mut MemoryBus,
    pub hooks: &'a mut Hooks,
    pub debug: &'a mut DebugState,
    pub trace: &'a mut StepTrace,
    pub insn_pc: u16,
}

impl ObservedBus<'_> {
    #[inline(always)]
    fn make_event(&self, category: u32, address: u32, value: u32, channel: u8, width: u8, flags: u8) -> HwEvent {
        HwEvent {
            size: std::mem::size_of::<HwEvent>() as u32,
            category,
            scanline: self.bus.ppu.ly as i32,
            dot: self.bus.ppu.dot,
            address,
            value,
            pc: self.insn_pc as u32,
            processor: 0,
            channel,
            width,
            flags,
        }
    }
}

impl CpuBus for ObservedBus<'_> {
    #[inline(always)]
    fn fetch_opcode(&mut self, address: u16) -> u8 {
        let value = self.bus.read(address);
        self.trace.push_byte(value);
        if self.debug.cdl_any
            && let Some((space, offset)) = self.bus.reported_read_space(address)
        {
            self.debug.mark_cdl(space, offset, cdl::EXEC_OPCODE as u8);
        }
        value
    }

    #[inline(always)]
    fn fetch_operand(&mut self, address: u16) -> u8 {
        let value = self.bus.read(address);
        self.trace.push_byte(value);
        if self.debug.cdl_any
            && let Some((space, offset)) = self.bus.reported_read_space(address)
        {
            self.debug.mark_cdl(space, offset, cdl::EXEC_OPERAND as u8);
        }
        value
    }

    #[inline(always)]
    fn read(&mut self, address: u16) -> u8 {
        let value = self.bus.read(address);
        let mapped = if self.hooks.reads || self.debug.cdl_any || (self.trace.active && self.trace.record_mem) {
            self.bus.reported_read_space(address)
        } else {
            None
        };
        if self.hooks.reads
            && let Some((space, offset)) = mapped
        {
            self.hooks.note_read(space, offset, value, 0);
        }
        if self.debug.cdl_any
            && let Some((space, offset)) = mapped
        {
            self.debug.mark_cdl(space, offset, cdl::DATA_READ as u8);
        }
        if self.debug.event_categories & hw_event::PPU_READ != 0 && is_ppu_reg(address, *self.bus.cgb, *self.bus.dmg_compat) {
            let ev = self.make_event(hw_event::PPU_READ, address as u32, value as u32, 0xFF, 1, 0);
            self.debug.push_event(ev);
        }
        if self.trace.active && self.trace.record_mem {
            let space = mapped.map_or(6u8, |(s, _)| s as u8);
            self.trace.note_read(address, value, space);
        }
        value
    }

    #[inline(always)]
    fn write(&mut self, address: u16, data: u8) {
        let reported = if self.hooks.writes { self.bus.reported_space(address) } else { None };
        let cdl_target = if self.debug.cdl_any { self.bus.reported_write_cdl_space(address) } else { None };
        let cats = self.debug.event_categories;
        let vram_ok = if cats != 0 && (0x8000..0xA000).contains(&address) { self.bus.vram_accessible() } else { true };
        let oam_ok = if cats != 0 && (0xFE00..0xFEA0).contains(&address) { self.bus.oam_accessible() } else { true };
        let pal_busy = if cats != 0 && *self.bus.cgb && matches!(address, 0xFF69 | 0xFF6B) { self.bus.ppu.palette_ram_busy() } else { false };
        let pal_idx = if cats != 0 && *self.bus.cgb {
            match address {
                0xFF69 => self.bus.ppu.bg_palette_index & 0x3F,
                0xFF6B => self.bus.ppu.obj_palette_index & 0x3F,
                _ => 0xFF,
            }
        } else {
            0xFF
        };
        let gdma_cdl = if self.debug.cdl_any && address == 0xFF55 && *self.bus.cgb && data & 0x80 == 0 && !(self.bus.hdma_is_h_blank_driven && self.bus.hdma_blocks_left > 0) {
            Some((self.bus.hdma_source, self.bus.hdma_destination, ((data & 0x7F) as usize + 1) * 16))
        } else {
            None
        };

        self.bus.write(address, data);

        if let Some((space, offset)) = reported {
            self.hooks.note_write(space, offset, data, 0);
        }
        if self.debug.cdl_any {
            if let Some((space, offset)) = cdl_target {
                self.debug.mark_cdl(space, offset, cdl::DATA_WRITE as u8);
            }
            if let Some((src, dst, bytes)) = gdma_cdl {
                self.debug.mark_hdma_cdl(self.bus, src, dst, bytes);
            }
        }
        if cats != 0 {
            self.log_write_events(address, data, cats, vram_ok, oam_ok, pal_busy, pal_idx);
        }
        if self.trace.active && self.trace.record_mem {
            let space = reported.or(cdl_target).or_else(|| self.bus.reported_space(address)).map_or(6u8, |(s, _)| s as u8);
            self.trace.note_write(address, data, space);
        }
    }

    #[inline(always)]
    fn tick(&mut self, cycles: i32) {
        if self.debug.needs_tick_observed() {
            self.bus.tick_observed(cycles, self.debug);
        } else {
            self.bus.tick(cycles);
        }
    }

    fn stop(&mut self) {
        self.bus.stop()
    }

    fn pending_interrupts(&self) -> u8 {
        crate::cpu::CpuBus::pending_interrupts(&*self.bus)
    }

    fn set_halted(&mut self, halted: bool) {
        crate::cpu::CpuBus::set_halted(self.bus, halted)
    }

    fn note_call(&mut self, source: u16, target: u16, call_kind: u32) {
        self.hooks.note_call(source as u32, target as u32, call_kind);
        if self.debug.cdl_any
            && let Some((space, offset)) = self.bus.reported_read_space(target)
        {
            self.debug.mark_cdl(space, offset, cdl::SUB_ENTRY as u8);
        }
        if call_kind == kind::IRQ {
            if self.trace.active {
                self.trace.flags |= trace_rec::INTERRUPT;
            }
            if self.debug.event_categories & hw_event::IRQ != 0 {
                let channel = match target {
                    0x0040 => 0,
                    0x0048 => 1,
                    0x0050 => 2,
                    0x0058 => 3,
                    0x0060 => 4,
                    _ => 0xFF,
                };
                self.debug.push_event(HwEvent {
                    size: std::mem::size_of::<HwEvent>() as u32,
                    category: hw_event::IRQ,
                    scanline: self.bus.ppu.ly as i32,
                    dot: self.bus.ppu.dot,
                    address: target as u32,
                    value: target as u32,
                    pc: source as u32,
                    processor: 0,
                    channel,
                    width: 0,
                    flags: 0,
                });
            }
        } else if self.trace.active {
            self.trace.flags |= trace_rec::CALL;
        }
    }

    fn note_return(&mut self) {
        self.hooks.note_return();
        if self.trace.active {
            self.trace.flags |= trace_rec::RETURN;
        }
    }

    fn note_branch(&mut self, target: u16) {
        if self.trace.active {
            self.trace.flags |= trace_rec::BRANCH_TAKEN;
        }
        if self.debug.cdl_any
            && let Some((space, offset)) = self.bus.reported_read_space(target)
        {
            self.debug.mark_cdl(space, offset, cdl::JUMP_TARGET as u8);
        }
    }
}

impl ObservedBus<'_> {
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn log_write_events(&mut self, address: u16, data: u8, cats: u32, vram_ok: bool, oam_ok: bool, pal_busy: bool, pal_idx: u8) {
        match address {
            0x0000..0x8000 if cats & hw_event::MAPPER != 0 => {
                let ev = self.make_event(hw_event::MAPPER, address as u32, data as u32, 0xFF, 1, 0);
                self.debug.push_event(ev);
            }
            0x8000..0xA000 if cats & hw_event::VRAM_WRITE != 0 => {
                let flags = if vram_ok { 0 } else { hw_event_flag::IGNORED as u8 };
                let ev = self.make_event(hw_event::VRAM_WRITE, self.bus.vram_offset(address) as u32, data as u32, 0xFF, 1, flags);
                self.debug.push_event(ev);
            }
            0xFE00..0xFEA0 if cats & hw_event::OAM_WRITE != 0 => {
                let flags = if oam_ok { 0 } else { hw_event_flag::IGNORED as u8 };
                let ev = self.make_event(hw_event::OAM_WRITE, (address - 0xFE00) as u32, data as u32, 0xFF, 1, flags);
                self.debug.push_event(ev);
            }
            0xFF10..=0xFF26 | 0xFF30..=0xFF3F if cats & hw_event::APU != 0 => {
                let ev = self.make_event(hw_event::APU, address as u32, data as u32, apu_channel(address), 1, 0);
                self.debug.push_event(ev);
            }
            0xFF46 if cats & hw_event::DMA != 0 => {
                let ev = self.make_event(hw_event::DMA, 0xFF46, data as u32, 0, 1, 0);
                self.debug.push_event(ev);
            }
            0xFF55 if *self.bus.cgb && cats & hw_event::DMA != 0 => {
                let flags = if data & 0x80 != 0 { hw_event_flag::HDMA as u8 } else { 0 };
                let ev = self.make_event(hw_event::DMA, 0xFF55, data as u32, 1, 1, flags);
                self.debug.push_event(ev);
            }
            _ => {
                let cgb = *self.bus.cgb;
                let compat = *self.bus.dmg_compat;
                if cats & hw_event::PPU_WRITE != 0 && is_ppu_reg(address, cgb, compat) {
                    let flags = if pal_busy { hw_event_flag::IGNORED as u8 } else { 0 };
                    let ev = self.make_event(hw_event::PPU_WRITE, address as u32, data as u32, pal_idx, 1, flags);
                    self.debug.push_event(ev);
                }
                if cats & hw_event::PALETTE_WRITE != 0 && (matches!(address, 0xFF47..=0xFF49) || (cgb && matches!(address, 0xFF69 | 0xFF6B))) {
                    let flags = if pal_busy { hw_event_flag::IGNORED as u8 } else { 0 };
                    let ev = self.make_event(hw_event::PALETTE_WRITE, address as u32, data as u32, pal_idx, 1, flags);
                    self.debug.push_event(ev);
                }
            }
        }
    }
}
