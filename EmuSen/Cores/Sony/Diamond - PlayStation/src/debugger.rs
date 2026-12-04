//! The debugger (Diamond_Plan.md §4.7, stage 12): the R3000A observed through `Observer` in a frame of its own, which
//! stops where the host's tables say; the call stack, stores and loads reported in the bus and in the memory they land in,
//! coverage and the profile kept in the shared hooks; the R3000A's and the GTE's registers; code disassembled by
//! emusen-mips with the GTE's names. The plain frame never meets any of it. Diamond_Debugger.md records each rule.

use std::collections::VecDeque;
use std::time::Instant;

use blackmoon_r3000::{Observer, Step};
pub use blackmoon_r3000::reference;
use emusen_mips::disassemble;
use emusen_native::core::{HwEvent, Instruction, RasterPos, TraceRecord, UNIT_FIRST_ID, Unit, status};
use emusen_native::debug::{Hooks, cdl, cdl_cfg, cdl_write, disasm, hw_event, hw_events, kind, raster, run, stop, trace_cfg, trace_rec};

use crate::bus::{BIOS_BYTES, Reached, reached};
use crate::machine::{BIOS_ID, Machine, RAM_ID, SCRATCH_ID, side_load, step_on};
use crate::spu::reg as spu_reg;

/// Hardware unit IDs for PlayStation 1 subsystems.
pub const GPU_UNIT: u32 = UNIT_FIRST_ID;
pub const SPU_UNIT: u32 = UNIT_FIRST_ID + 1;
pub const CDROM_UNIT: u32 = UNIT_FIRST_ID + 2;
pub const DMA_UNIT: u32 = UNIT_FIRST_ID + 3;
pub const TIMERS_UNIT: u32 = UNIT_FIRST_ID + 4;
pub const IRQ_UNIT: u32 = UNIT_FIRST_ID + 5;
pub const MDEC_UNIT: u32 = UNIT_FIRST_ID + 6;
/// Tracked CDL spaces indexed by space ID 1..=5 (RAM, SCRATCH, VRAM, SPURAM, BIOS).
const CDL_SLOTS: usize = 6;
/// Maximum hardware events retained per frame.
const MAX_HW_EVENTS: usize = 65_536;

/// The processor's address space as a space, at the id the plan reserved for it (Diamond_Plan.md §4.3).
pub const R3000BUS_ID: u32 = 0;
pub const R3000BUS_SIZE: i64 = 1 << 32;

/// The processors' numbers in machine info: the R3000A, whose breakpoints the shared hooks keep, and the GTE, which runs
/// no program of its own and is listed for its registers.
pub const R3000: u32 = 0;
pub const GTE: u32 = 1;

/// Coverage's width: the host's registry keeps 24 bits of address, so the mirrors of an address in KUSEG, KSEG0 and
/// KSEG1 share one bit, and the BIOS's code falls at C00000h.
pub const COVERAGE_BITS: u32 = 24;

/// Where code in a memory space runs, for a listing's branch and jump targets: RAM and the scratchpad in KSEG0, the BIOS
/// in KSEG1, as the processor reaches them; any other space at its own offsets.
fn runs_at(space: u32) -> u32 {
    match space {
        RAM_ID => 0x8000_0000,
        SCRATCH_ID => 0x9F80_0000,
        BIOS_ID => 0xBFC0_0000,
        _ => 0,
    }
}

/// The hooks the host pushes its tables into, the frame a stop left open, and the two events that land only once a
/// delay slot has run.
pub struct Debugger {
    pub hooks: Hooks,
    pub open: bool,
    pub stopped: u32,
    pub stop_detail: u64,
    /// A `jr ra` whose delay slot has not yet run; its return is noted after the slot, as MarsRT's is.
    returning: bool,
    /// A call whose delay slot has not yet run; an exception taken in the slot abandons it, since EPC is the call's.
    calling: bool,
    /// Trace processor bitmask (bit 0 = R3000).
    pub trace_mask: u32,
    /// Trace config flags (EMUSEN_TRACE_CFG_*).
    pub trace_flags: u32,
    /// Buffered instruction trace records.
    pub trace_log: VecDeque<TraceRecord>,
    /// Armed hardware event categories (EMUSEN_HW_EVENT_*).
    pub event_categories: u32,
    /// Armed raster halt scanline (raster::NONE, raster::ANY, or >= 0).
    pub stop_scanline: i32,
    /// Armed raster halt dot (raster::NONE or >= 0).
    pub stop_dot: i32,
    /// Last (frame, scanline, dot) target fired, preventing duplicate halts on resume.
    pub last_raster_hit: Option<(u64, i32, i32)>,
    /// Completed previous frame's hardware events.
    pub events_last: Vec<HwEvent>,
    /// In-progress current frame's hardware events.
    pub events_current: Vec<HwEvent>,
    /// Per-space CDL arm state (indexed by space ID 0..6; 1..=5 trackable).
    pub cdl_armed: [bool; CDL_SLOTS],
    /// True when any CDL space is armed.
    pub cdl_any: bool,
    /// Per-space 8-bit CDL bitmaps.
    pub cdl_maps: [Vec<u8>; CDL_SLOTS],
    /// Accumulated CPU phase nanoseconds for the currently open debug frame.
    frame_cpu_ns: u64,
}

impl Default for Debugger {
    fn default() -> Debugger {
        Debugger::new()
    }
}

impl Debugger {
    pub fn new() -> Debugger {
        Debugger {
            hooks: Hooks::new(&[COVERAGE_BITS, 0]),
            open: false,
            stopped: R3000,
            stop_detail: 0,
            returning: false,
            calling: false,
            trace_mask: 0,
            trace_flags: 0,
            trace_log: VecDeque::new(),
            event_categories: 0,
            stop_scanline: raster::NONE,
            stop_dot: raster::NONE,
            last_raster_hit: None,
            events_last: Vec::new(),
            events_current: Vec::new(),
            cdl_armed: [false; CDL_SLOTS],
            cdl_any: false,
            cdl_maps: std::array::from_fn(|_| Vec::new()),
            frame_cpu_ns: 0,
        }
    }

    /// A state loaded: the open frame and the events in flight belong to the machine that was.
    pub fn close(&mut self) {
        self.open = false;
        self.returning = false;
        self.calling = false;
        self.last_raster_hit = None;
        self.frame_cpu_ns = 0;
        self.events_current.clear();
        self.hooks.data_pending = false;
        self.hooks.interrupt_taken = false;
    }

    fn mark_cdl(&mut self, space: usize, offset: usize, len: usize, bits: u32) {
        if space < CDL_SLOTS && self.cdl_armed[space] {
            let map = &mut self.cdl_maps[space];
            let end = offset.saturating_add(len).min(map.len());
            for b in &mut map[offset.min(end)..end] {
                *b |= bits as u8;
            }
        }
    }

    fn push_event(&mut self, category: u32, scanline: i32, dot: i32, address: u32, value: u32, pc: u32, channel: u8, width: u8) {
        if self.event_categories & category != 0 && self.events_current.len() < MAX_HW_EVENTS {
            self.events_current.push(HwEvent {
                size: std::mem::size_of::<HwEvent>() as u32,
                category,
                scanline,
                dot,
                address,
                value,
                pc,
                processor: R3000 as u8,
                channel,
                width,
                flags: 0,
            });
        }
    }

    fn check_raster(&mut self, prev_field: u64, prev: &RasterPos, cur_field: u64, cur: &RasterPos) -> u32 {
        let (sl, dot) = (self.stop_scanline, self.stop_dot);
        if sl == raster::NONE || (sl >= 0 && sl as u32 >= cur.total_scanlines) || (dot >= 0 && dot as u32 >= cur.dots_per_scanline) {
            return stop::FRAME;
        }
        let outcome = match (sl, dot) {
            (raster::ANY, d) if d >= 0 => {
                let delta = if prev_field == cur_field { cur.scanline as i64 - prev.scanline as i64 } else { prev.total_scanlines as i64 - prev.scanline as i64 + cur.scanline as i64 };
                let hit = delta > 1 || (delta == 1 && (prev.dot < d || cur.dot >= d)) || (delta == 0 && prev.dot < d && cur.dot >= d);
                let key = if delta == 1 && prev.dot < d && cur.dot < d { (prev_field, prev.scanline, d) } else { (cur_field, cur.scanline, d) };
                hit.then_some((stop::DOT, key))
            }
            (s, d) if s >= 0 && (d == raster::NONE || d >= 0) => {
                let width = prev.dots_per_scanline.max(cur.dots_per_scanline).max(1) as i64;
                let linear = |l: i32, x: i32| l as i64 * width + x as i64;
                let goal = linear(s, d.max(0));
                let (p0, p1) = (linear(prev.scanline, prev.dot), linear(cur.scanline, cur.dot));
                let prev_hit = prev_field != cur_field && p0 < goal && goal < prev.total_scanlines as i64 * width;
                let crossed = if prev_field == cur_field { p0 < goal && p1 >= goal } else { prev_hit || p1 >= goal };
                let why = if d == raster::NONE { stop::SCANLINE } else { stop::SCANLINE | stop::DOT };
                crossed.then_some((why, (if prev_hit { prev_field } else { cur_field }, s, d)))
            }
            _ => None,
        };
        if let Some((why, key)) = outcome {
            if self.last_raster_hit != Some(key) {
                self.last_raster_hit = Some(key);
                return why;
            }
        }
        stop::FRAME
    }
}

/// Maps a 32-bit R3000 bus address to a concrete CDL space and byte offset when trackable.
fn cdl_target_of(address: u32, window: u32) -> Option<(usize, usize)> {
    match reached(address, window) {
        Some(Reached::Ram(at)) => Some((RAM_ID as usize, at as usize)),
        Some(Reached::Scratch(at)) => Some((SCRATCH_ID as usize, at as usize)),
        None => {
            let p = address & 0x1FFF_FFFF;
            if (0x1FC0_0000..0x1FC0_0000 + BIOS_BYTES as u32).contains(&p) {
                Some((BIOS_ID as usize, (p - 0x1FC0_0000) as usize))
            } else {
                None
            }
        }
    }
}

/// Classifies a PlayStation I/O access into an EMUSEN_HW_EVENT_* category and optional DMA channel.
fn classify_io_event(address: u32, write: bool) -> (u32, u8) {
    let p = address & 0x1FFF_FFFF;
    if !(0x1F80_1000..=0x1F80_1FFF).contains(&p) {
        return (0, 0xFF);
    }
    let off = p & 0xFFF;
    if !write {
        return if matches!(off, 0x810..=0x817) { (hw_event::PPU_READ, 0xFF) } else { (0, 0xFF) };
    }
    match off {
        0x810..=0x813 => (hw_event::GPU_CMD, 0xFF),
        0x814..=0x817 => (hw_event::PPU_WRITE, 0xFF),
        0x080..=0x0EF => (hw_event::DMA, ((off - 0x080) >> 4) as u8),
        0x0F0..=0x0F7 => (hw_event::DMA, 0xFF),
        0x070..=0x077 => (hw_event::IRQ, 0xFF),
        0xC00..=0xFFF => (hw_event::APU, 0xFF),
        0x800..=0x803 => (hw_event::MAPPER, 0xFF),
        0x820..=0x827 => (hw_event::COPROCESSOR, 0xFF),
        _ => (0, 0xFF),
    }
}

/// The R3000A's observer for one step of the debugger's frame.
struct Watch<'a> {
    hooks: &'a mut Hooks,
    /// The step runs unasked, as the host's resume past a stop asks.
    skip: bool,
    /// The RAM the bus maps, for reporting a store in RAM's own space.
    window: u32,
    /// Whether the step made a call or a return.
    called: bool,
    returned: bool,
    /// A call is open whose delay slot this step runs.
    abandon: bool,
    /// Read-ahead bytes when read data breakpoints are armed.
    ahead: Option<(u32, u32, [u8; 4])>,
    /// True when the trace buffer has reached capacity before this step.
    ring_full: bool,
    /// Capture effective memory access address and LE value for trace/events.
    capture_mem: bool,
    mem_addr: u32,
    mem_value: u32,
    mem_width: u8,
    mem_write: bool,
    /// CDL tracking state borrowed directly from the debugger.
    cdl_any: bool,
    cdl_armed: [bool; CDL_SLOTS],
    cdl_maps: &'a mut [Vec<u8>; CDL_SLOTS],
}

impl Watch<'_> {
    /// A byte of a load, in the bus at its address and in RAM or the scratchpad at the offset it lands at.
    fn in_spaces(window: u32, address: u32, mut note: impl FnMut(u32, u32)) {
        note(R3000BUS_ID, address);
        match reached(address, window) {
            Some(Reached::Ram(at)) => note(RAM_ID, at),
            Some(Reached::Scratch(at)) => note(SCRATCH_ID, at),
            None => {}
        }
    }

    fn note_cdl_byte(&mut self, address: u32, bit: u32) {
        if self.cdl_any {
            if let Some((sp, off)) = cdl_target_of(address, self.window) {
                if self.cdl_armed[sp] {
                    if let Some(slot) = self.cdl_maps[sp].get_mut(off) {
                        *slot |= bit as u8;
                    }
                }
            }
        }
    }
}

impl Observer for Watch<'_> {
    #[inline(always)]
    fn before(&mut self, _processor: usize, pc: u32) -> u32 {
        if !std::mem::take(&mut self.skip) {
            let mut why = self.hooks.stop_before(pc);
            if self.ring_full {
                why |= stop::RING;
            }
            if let Some((first, count, bytes)) = self.ahead {
                for i in 0..count {
                    let (hooks, value) = (&mut *self.hooks, bytes[i as usize]);
                    Self::in_spaces(self.window, first.wrapping_add(i), |space, at| {
                        if hooks.note_read_ahead(space, at, value, pc) {
                            why |= stop::READ;
                        }
                    });
                }
            }
            if why != stop::FRAME {
                return why;
            }
        }
        self.hooks.record(pc);
        stop::FRAME
    }

    fn wrote(&mut self, _space: u32, address: u32, value: u8, pc: u32) {
        if self.hooks.writes {
            self.hooks.note_write(R3000BUS_ID, address, value, pc);
            match reached(address, self.window) {
                Some(Reached::Ram(at)) => self.hooks.note_write(RAM_ID, at, value, pc),
                Some(Reached::Scratch(at)) => self.hooks.note_write(SCRATCH_ID, at, value, pc),
                None => {}
            }
        }
        if self.capture_mem {
            if self.mem_width == 0 {
                self.mem_addr = address;
                self.mem_value = value as u32;
                self.mem_width = 1;
                self.mem_write = true;
            } else if self.mem_write && self.mem_width < 4 {
                self.mem_value |= (value as u32) << (8 * self.mem_width as u32);
                self.mem_width += 1;
            }
        }
        self.note_cdl_byte(address, cdl::DATA_WRITE);
    }

    fn read(&mut self, _space: u32, address: u32, value: u8, pc: u32) {
        if self.hooks.reads {
            let hooks = &mut *self.hooks;
            Self::in_spaces(self.window, address, |space, at| hooks.note_read(space, at, value, pc));
        }
        if self.capture_mem {
            if self.mem_width == 0 {
                self.mem_addr = address;
                self.mem_value = value as u32;
                self.mem_width = 1;
                self.mem_write = false;
            } else if !self.mem_write && self.mem_width < 4 {
                self.mem_value |= (value as u32) << (8 * self.mem_width as u32);
                self.mem_width += 1;
            }
        }
        self.note_cdl_byte(address, cdl::DATA_READ);
    }

    fn called(&mut self, source: u32, target: u32, k: u32) {
        if k == kind::CALL {
            self.called = true;
        } else if std::mem::take(&mut self.abandon) {
            self.hooks.note_return();
        }
        self.hooks.note_call(source, target, k);
    }

    fn returned(&mut self) {
        self.returned = true;
    }
}

/// R3000 register indices snapshotted in trace records (v0, v1, a0, a1, t0, t1, sp, ra).
const TRACE_REG_INDICES: [u8; 8] = [2, 3, 4, 5, 8, 9, 29, 31];

impl Machine {
    /// Current video beam position and frame dimensions.
    pub fn debug_raster(&self) -> RasterPos {
        self.board.video.raster_pos(self.board.now, self.frames as u64, !self.board.gpu.display.blanked)
    }

    /// Runs the frame through the observed loop, stopping on breakpoints, watches, ring full, or raster targets.
    pub fn run_frame_debug(&mut self, flags: u32) -> u32 {
        if !self.debug.open {
            self.board.field_done = false;
            self.debug.open = true;
            self.debug.frame_cpu_ns = 0;
        }
        self.debug.stop_detail = 0;
        let cpu_t0 = Instant::now();
        let mut skip = flags & run::UNCHECKED != 0;
        while !self.board.field_done {
            side_load(&mut self.cpu, &mut self.board, &mut self.exe);
            let window = self.board.ram_window();
            let trace_on = self.debug.trace_mask & 1 != 0;
            let trace_mem = trace_on && self.debug.trace_flags & trace_cfg::MEMORY != 0;
            let trace_regs = trace_on && self.debug.trace_flags & trace_cfg::REGISTERS != 0;
            let events_on = self.debug.event_categories != 0;
            let raster_armed = self.debug.stop_scanline != raster::NONE;
            let prev_raster = if raster_armed { Some((self.board.video.field_line, self.debug_raster())) } else { None };
            let pc = self.cpu.regs.pc;
            let pre_cycles = self.board.now;
            let pre_word = if trace_on { self.board.peek_code(pc).unwrap_or_else(|| self.board.peek_word(pc)) } else { 0 };
            let pre_regs = if trace_regs { TRACE_REG_INDICES.map(|idx| self.cpu.regs.r[idx as usize] as u64) } else { [0; 8] };
            let was_slot = self.cpu.regs.branch.slot;
            let d = &mut self.debug;
            let ahead = if !skip && d.hooks.reads && !d.hooks.read_break_ranges.is_empty() {
                let b = &self.board;
                b.peek_code(pc).and_then(|word| self.cpu.load_ahead(word)).map(|(first, count)| (first, count, std::array::from_fn(|i| b.peek(first.wrapping_add(i as u32)))))
            } else {
                None
            };
            let ring_full = trace_on && d.trace_log.len() >= d.hooks.capacity.max(1);
            let mut w = Watch {
                hooks: &mut d.hooks,
                skip,
                window,
                called: false,
                returned: false,
                abandon: d.calling,
                ahead,
                ring_full,
                capture_mem: trace_mem || events_on,
                mem_addr: 0,
                mem_value: 0,
                mem_width: 0,
                mem_write: false,
                cdl_any: d.cdl_any,
                cdl_armed: d.cdl_armed,
                cdl_maps: &mut d.cdl_maps,
            };
            let step = if self.board.gpu.layer.moves() {
                step_on::<_, crate::layer::Layered>(&mut self.cpu, &mut self.board, &mut self.exe, self.kernel, &mut w)
            } else {
                step_on::<_, crate::layer::Plain>(&mut self.cpu, &mut self.board, &mut self.exe, self.kernel, &mut w)
            };
            let (called, returned, mem_addr, mem_value, mem_width, mem_write) = (w.called, w.returned, w.mem_addr, w.mem_value, w.mem_width, w.mem_write);
            skip = false;
            match step {
                Step::Observed(why) => {
                    d.stopped = R3000;
                    d.frame_cpu_ns = d.frame_cpu_ns.saturating_add(cpu_t0.elapsed().as_nanos() as u64);
                    return why;
                }
                Step::Exception(_) => {
                    d.returning = false;
                    d.calling = false;
                    if d.cdl_any {
                        if let Some((sp, off)) = cdl_target_of(self.cpu.regs.pc, window) {
                            d.mark_cdl(sp, off, 1, cdl::JUMP_TARGET | cdl::SUB_ENTRY);
                        }
                    }
                    if events_on {
                        let rp = self.board.video.raster_pos(self.board.now, self.frames as u64, !self.board.gpu.display.blanked);
                        d.push_event(hw_event::IRQ, rp.scanline, rp.dot, self.cpu.regs.pc, self.cpu.regs.cause, pc, 0xFF, 0);
                    }
                }
                Step::Instruction => {
                    if std::mem::take(&mut d.returning) {
                        d.hooks.note_return();
                    }
                    let slot = self.cpu.regs.branch.slot;
                    if returned {
                        if slot {
                            d.returning = true;
                        } else {
                            d.hooks.note_return();
                        }
                    }
                    d.calling = called && slot;
                    if d.cdl_any {
                        if let Some((sp, off)) = cdl_target_of(pc, window) {
                            d.mark_cdl(sp, off, 1, cdl::EXEC_OPCODE);
                            d.mark_cdl(sp, off + 1, 3, cdl::EXEC_OPERAND);
                        }
                        if !was_slot && slot && self.cpu.regs.branch.taken {
                            if let Some((sp, off)) = cdl_target_of(self.cpu.regs.branch.target, window) {
                                let bits = if called { cdl::JUMP_TARGET | cdl::SUB_ENTRY } else { cdl::JUMP_TARGET };
                                d.mark_cdl(sp, off, 1, bits);
                            }
                        }
                    }
                }
            }
            if events_on && mem_width > 0 {
                let (cat, ch) = classify_io_event(mem_addr, mem_write);
                if cat != 0 {
                    let rp = self.board.video.raster_pos(self.board.now, self.frames as u64, !self.board.gpu.display.blanked);
                    self.debug.push_event(cat, rp.scanline, rp.dot, mem_addr, mem_value, pc, ch, mem_width);
                }
            }
            if trace_on {
                let rp = self.board.video.raster_pos(pre_cycles, self.frames as u64, !self.board.gpu.display.blanked);
                let mut rec_flags = 0u32;
                if matches!(step, Step::Exception(_)) {
                    rec_flags |= trace_rec::INTERRUPT;
                } else {
                    if !was_slot && self.cpu.regs.branch.slot && self.cpu.regs.branch.taken {
                        rec_flags |= trace_rec::BRANCH_TAKEN;
                    }
                    if called {
                        rec_flags |= trace_rec::CALL;
                    }
                    if returned {
                        rec_flags |= trace_rec::RETURN;
                    }
                }
                if trace_mem && mem_width > 0 {
                    rec_flags |= if mem_write { trace_rec::MEM_WRITE } else { trace_rec::MEM_READ };
                    rec_flags |= match mem_width {
                        2 => trace_rec::MEM_16,
                        3 | 4 => trace_rec::MEM_32,
                        _ => 0,
                    };
                }
                let raw = pre_word.to_le_bytes();
                self.debug.trace_log.push_back(TraceRecord {
                    size: std::mem::size_of::<TraceRecord>() as u32,
                    flags: rec_flags,
                    cycle: pre_cycles,
                    pc: pc as u64,
                    mem_addr: if trace_mem && mem_width > 0 { mem_addr as u64 } else { 0 },
                    mem_value: if trace_mem && mem_width > 0 { mem_value as u64 } else { 0 },
                    scanline: rp.scanline,
                    dot: rp.dot,
                    disasm_flags: disasm::AUTO,
                    processor: R3000 as u8,
                    insn_len: 4,
                    reg_count: if trace_regs { 8 } else { 0 },
                    mem_space: if trace_mem && mem_width > 0 { R3000BUS_ID as u8 } else { 0xFF },
                    insn_bytes: [raw[0], raw[1], raw[2], raw[3], 0, 0, 0, 0],
                    reg_indices: if trace_regs { TRACE_REG_INDICES } else { [0; 8] },
                    regs: pre_regs,
                });
            }
            if let Some((prev_field, prev_rp)) = prev_raster {
                let cur_field = self.board.video.field_line;
                let cur_rp = self.debug_raster();
                let rwhy = self.debug.check_raster(prev_field, &prev_rp, cur_field, &cur_rp);
                if rwhy != stop::FRAME {
                    self.debug.stopped = R3000;
                    self.debug.stop_detail = ((cur_rp.scanline as u32 as u64) << 32) | (cur_rp.dot as u32 as u64);
                    self.debug.frame_cpu_ns = self.debug.frame_cpu_ns.saturating_add(cpu_t0.elapsed().as_nanos() as u64);
                    return rwhy;
                }
            }
        }
        let cpu_ns = self.debug.frame_cpu_ns.saturating_add(cpu_t0.elapsed().as_nanos() as u64) as i64;
        self.debug.frame_cpu_ns = 0;
        let spu_t0 = Instant::now();
        self.board.sync_spu();
        let spu_ns = spu_t0.elapsed().as_nanos() as i64;
        if self.debug.cdl_armed[3] && !self.board.gpu.display.blanked {
            let d = &self.board.gpu.display;
            let sx = (d.start & 0x3FF) as usize;
            let sy = ((d.start >> 10) & 0x1FF) as usize;
            let bpp = if self.board.video.mode & (1 << 4) != 0 { 3usize } else { 2usize };
            let row_bytes = (d.width as usize * bpp).min(2048);
            for row in 0..d.height as usize {
                let off = ((sy + row) & 0x1FF) * 2048 + ((sx * 2) & 0x7FF);
                self.debug.mark_cdl(3, off, row_bytes.min(2048 - (off & 0x7FF)), cdl::DRAWN_PPU);
            }
        }
        if self.debug.cdl_armed[4] {
            let mask = self.board.spu.ram.len() - 1;
            for i in 0..self.board.spu.voices.len() {
                let v = &self.board.spu.voices[i];
                if v.envelope.level > 0 {
                    let off = (v.address as usize) & mask;
                    self.debug.mark_cdl(4, off, 16, cdl::PCM_AUDIO);
                }
            }
        }
        self.phases = [cpu_ns, spu_ns];
        self.frames += 1;
        std::mem::swap(&mut self.debug.events_last, &mut self.debug.events_current);
        self.debug.events_current.clear();
        self.debug.open = false;
        self.debug.stopped = R3000;
        stop::FRAME
    }

    /// The address of the instruction the R3000A stands in front of; the GTE's is 0, since it runs no program.
    pub fn debug_pc(&self, processor: u32) -> Option<u64> {
        match processor {
            R3000 => Some(self.cpu.regs.pc as u64),
            GTE => Some(0),
            _ => None,
        }
    }

    /// PlayStation hardware register units exposed to machine info and debug_registers.
    pub fn units(&self) -> Vec<Unit> {
        let reg = |name: &str, bits: u32| (name.to_owned(), bits);
        let mut dma_regs = vec![reg("DPCR", 32), reg("DICR", 32)];
        for n in 0..7 {
            dma_regs.push(reg(&format!("D{n}_MADR"), 24));
            dma_regs.push(reg(&format!("D{n}_BCR"), 32));
            dma_regs.push(reg(&format!("D{n}_CHCR"), 32));
        }
        let mut timer_regs = Vec::with_capacity(9);
        for n in 0..3 {
            timer_regs.push(reg(&format!("T{n}_COUNT"), 16));
            timer_regs.push(reg(&format!("T{n}_MODE"), 16));
            timer_regs.push(reg(&format!("T{n}_TARGET"), 16));
        }
        vec![
            Unit {
                id: GPU_UNIT,
                name: "GPU".into(),
                kind: "video".into(),
                registers: vec![
                    reg("GPUSTAT", 32),
                    reg("GPUREAD", 32),
                    reg("TEXPAGE", 24),
                    reg("TEXWIN", 24),
                    reg("DRAW_TL", 24),
                    reg("DRAW_BR", 24),
                    reg("DRAW_OFF", 24),
                    reg("MASK_BIT", 24),
                    reg("DISP_START", 24),
                    reg("DISP_MODE", 8),
                    reg("DMA_DIR", 2),
                ],
            },
            Unit {
                id: SPU_UNIT,
                name: "SPU".into(),
                kind: "audio".into(),
                registers: vec![
                    reg("SPUCNT", 16),
                    reg("SPUSTAT", 16),
                    reg("MVOL_L", 16),
                    reg("MVOL_R", 16),
                    reg("EVOL_L", 16),
                    reg("EVOL_R", 16),
                    reg("KON", 24),
                    reg("KOFF", 24),
                    reg("PMON", 24),
                    reg("NON", 24),
                    reg("EON", 24),
                    reg("ENDX", 24),
                    reg("IRQA", 16),
                    reg("TSA", 16),
                    reg("CDVOL_L", 16),
                    reg("CDVOL_R", 16),
                ],
            },
            Unit {
                id: CDROM_UNIT,
                name: "CDROM".into(),
                kind: "cdrom".into(),
                registers: vec![
                    reg("STATUS", 8),
                    reg("INDEX", 2),
                    reg("HINTMSK", 5),
                    reg("HINTSTS", 5),
                    reg("MODE", 8),
                    reg("SECTOR", 32),
                    reg("STAT", 8),
                ],
            },
            Unit { id: DMA_UNIT, name: "DMA".into(), kind: "dma".into(), registers: dma_regs },
            Unit { id: TIMERS_UNIT, name: "Timers".into(), kind: "timer".into(), registers: timer_regs },
            Unit { id: IRQ_UNIT, name: "IRQ".into(), kind: "irq".into(), registers: vec![reg("I_STAT", 11), reg("I_MASK", 11)] },
            Unit {
                id: MDEC_UNIT,
                name: "MDEC".into(),
                kind: "mdec".into(),
                registers: vec![reg("MDEC_STATUS", 32), reg("MDEC_CTRL", 32), reg("MDEC_COUNT", 16), reg("MDEC_REMAINING", 32)],
            },
        ]
    }

    /// Reads processor or hardware unit register values in machine info's declared order.
    pub fn debug_registers(&self, processor: u32) -> Option<Vec<i64>> {
        let b = &self.board;
        match processor {
            R3000 => {
                let r = &self.cpu.regs;
                let mut v: Vec<i64> = r.r.iter().map(|&x| x as i64).collect();
                v.extend([r.hi, r.lo, r.pc, r.sr, r.cause, r.epc, r.bad_vaddr, r.tar, r.dcic, r.bpc, r.bda, r.bpcm, r.bdam].map(|x| x as i64));
                Some(v)
            }
            GTE => Some((0..64).map(|n| b.gte.register(n) as i64).collect()),
            GPU_UNIT => {
                let g = &b.gpu;
                let stat = g.status_peek(&b.video, b.now);
                Some(vec![
                    stat as i64,
                    g.latch as i64,
                    (g.env[0] & 0xFF_FFFF) as i64,
                    (g.env[1] & 0xFF_FFFF) as i64,
                    (g.env[2] & 0xFF_FFFF) as i64,
                    (g.env[3] & 0xFF_FFFF) as i64,
                    (g.env[4] & 0xFF_FFFF) as i64,
                    (g.env[5] & 0xFF_FFFF) as i64,
                    (g.display.start & 0xFF_FFFF) as i64,
                    (b.video.mode & 0xFF) as i64,
                    (g.dma_direction & 3) as i64,
                ])
            }
            SPU_UNIT => {
                let s = &b.spu;
                let pair24 = |lo: usize| ((s.regs[lo] as u32) | ((s.regs[lo + 1] as u32) << 16)) & 0xFF_FFFF;
                Some(vec![
                    s.regs[spu_reg::ATTR] as i64,
                    s.status() as i64,
                    s.regs[spu_reg::MVOL] as i64,
                    s.regs[spu_reg::MVOL + 1] as i64,
                    s.regs[spu_reg::EVOL] as i64,
                    s.regs[spu_reg::EVOL + 1] as i64,
                    (s.key_on & 0xFF_FFFF) as i64,
                    (s.key_off & 0xFF_FFFF) as i64,
                    pair24(spu_reg::PMON) as i64,
                    pair24(spu_reg::NON) as i64,
                    pair24(spu_reg::EON) as i64,
                    (s.endx & 0xFF_FFFF) as i64,
                    s.regs[spu_reg::IRQA] as i64,
                    s.regs[spu_reg::TSA] as i64,
                    s.regs[spu_reg::AVOL] as i64,
                    s.regs[spu_reg::AVOL + 1] as i64,
                ])
            }
            CDROM_UNIT => {
                let c = &b.cdrom;
                Some(vec![
                    c.status() as i64,
                    (c.index & 3) as i64,
                    (c.mask & 0x1F) as i64,
                    (c.flags & 0x1F) as i64,
                    c.mode as i64,
                    c.position as i64,
                    c.stat() as i64,
                ])
            }
            DMA_UNIT => {
                let mut v = Vec::with_capacity(23);
                v.push(b.dma.dpcr as i64);
                v.push(b.dma.dicr as i64);
                for ch in &b.dma.ch {
                    v.push((ch.madr & 0xFF_FFFF) as i64);
                    v.push(ch.bcr as i64);
                    v.push(ch.chcr as i64);
                }
                Some(v)
            }
            TIMERS_UNIT => {
                let mut timers = b.timers.clone();
                let mut v = Vec::with_capacity(9);
                for n in 0..3 {
                    timers.sync(n, &b.video, b.now);
                    let t = &timers.t[n];
                    v.push((t.count & 0xFFFF) as i64);
                    v.push((t.mode & 0xFFFF) as i64);
                    v.push((t.target & 0xFFFF) as i64);
                }
                Some(v)
            }
            IRQ_UNIT => Some(vec![(b.irq.stat & 0x7FF) as i64, (b.irq.mask & 0x7FF) as i64]),
            MDEC_UNIT => Some(vec![b.mdec.status() as i64, b.mdec.enables as i64, b.mdec.count as i64, b.mdec.remaining as i64]),
            _ => None,
        }
    }

    /// Writes a processor or hardware unit register, enforcing READ_ONLY and bit-width masking.
    pub fn debug_set_register(&mut self, processor: u32, index: u32, value: u64) -> Result<(), i32> {
        let v32 = value as u32;
        match processor {
            R3000 => match index {
                0 | 38 | 39 => Err(status::READ_ONLY),
                1..=31 => {
                    self.cpu.regs.r[index as usize] = v32;
                    Ok(())
                }
                32 => {
                    self.cpu.regs.hi = v32;
                    Ok(())
                }
                33 => {
                    self.cpu.regs.lo = v32;
                    Ok(())
                }
                34 => {
                    self.cpu.regs.pc = v32;
                    self.cpu.regs.branch = Default::default();
                    self.debug.calling = false;
                    self.debug.returning = false;
                    Ok(())
                }
                35 => {
                    self.cpu.regs.sr = v32;
                    Ok(())
                }
                36 => {
                    self.cpu.regs.cause = v32;
                    Ok(())
                }
                37 => {
                    self.cpu.regs.epc = v32;
                    Ok(())
                }
                40 => {
                    self.cpu.regs.dcic = v32;
                    Ok(())
                }
                41 => {
                    self.cpu.regs.bpc = v32;
                    Ok(())
                }
                42 => {
                    self.cpu.regs.bda = v32;
                    Ok(())
                }
                43 => {
                    self.cpu.regs.bpcm = v32;
                    Ok(())
                }
                44 => {
                    self.cpu.regs.bdam = v32;
                    Ok(())
                }
                _ => Err(status::NOT_SUPPORTED),
            },
            GTE => match index {
                29 | 31 => Err(status::READ_ONLY),
                0..=31 => {
                    self.board.gte.set_data(index as u8, v32);
                    Ok(())
                }
                32..=63 => {
                    self.board.gte.set_control((index - 32) as u8, v32);
                    Ok(())
                }
                _ => Err(status::NOT_SUPPORTED),
            },
            GPU_UNIT => match index {
                0 | 1 => Err(status::READ_ONLY),
                2..=7 => {
                    self.board.gpu.env[(index - 2) as usize] = v32 & 0xFF_FFFF;
                    Ok(())
                }
                8 => {
                    self.board.gpu.display.start = v32 & 0xFF_FFFF;
                    Ok(())
                }
                9 => {
                    self.board.sync_timers();
                    self.board.gpu.gp1(0x0800_0000 | (v32 & 0xFF), &mut self.board.video, self.board.now);
                    self.board.timers.rebase(&self.board.video, self.board.now);
                    self.board.schedule();
                    Ok(())
                }
                10 => {
                    self.board.gpu.dma_direction = v32 & 3;
                    self.board.wake_gpu_dma();
                    self.board.dma_kick();
                    self.board.schedule();
                    Ok(())
                }
                _ => Err(status::NOT_SUPPORTED),
            },
            SPU_UNIT => {
                if matches!(index, 1 | 11) {
                    return Err(status::READ_ONLY);
                }
                if index > 15 {
                    return Err(status::NOT_SUPPORTED);
                }
                self.board.sync_spu();
                let s = &mut self.board.spu;
                let set24 = |regs: &mut [u16; 512], lo: usize, val: u32| {
                    let m = val & 0xFF_FFFF;
                    regs[lo] = m as u16;
                    regs[lo + 1] = (m >> 16) as u16;
                };
                match index {
                    0 => s.regs[spu_reg::ATTR] = v32 as u16,
                    2 => s.regs[spu_reg::MVOL] = v32 as u16,
                    3 => s.regs[spu_reg::MVOL + 1] = v32 as u16,
                    4 => s.regs[spu_reg::EVOL] = v32 as u16,
                    5 => s.regs[spu_reg::EVOL + 1] = v32 as u16,
                    6 => s.key_on = v32 & 0xFF_FFFF,
                    7 => s.key_off = v32 & 0xFF_FFFF,
                    8 => set24(&mut s.regs, spu_reg::PMON, v32),
                    9 => set24(&mut s.regs, spu_reg::NON, v32),
                    10 => set24(&mut s.regs, spu_reg::EON, v32),
                    12 => s.regs[spu_reg::IRQA] = v32 as u16,
                    13 => s.regs[spu_reg::TSA] = v32 as u16,
                    14 => s.regs[spu_reg::AVOL] = v32 as u16,
                    15 => s.regs[spu_reg::AVOL + 1] = v32 as u16,
                    _ => unreachable!(),
                }
                self.board.wake_spu_dma();
                self.board.dma_kick();
                self.board.schedule();
                Ok(())
            }
            CDROM_UNIT => {
                if matches!(index, 0 | 5 | 6) {
                    return Err(status::READ_ONLY);
                }
                if index > 6 {
                    return Err(status::NOT_SUPPORTED);
                }
                self.board.sync_cdrom();
                match index {
                    1 => self.board.cdrom.index = (v32 & 3) as u8,
                    2 => self.board.cdrom.mask = (v32 & 0x1F) as u8,
                    3 => self.board.cdrom.flags = (v32 & 0x1F) as u8,
                    4 => self.board.cdrom.mode = v32 as u8,
                    _ => unreachable!(),
                }
                self.board.cd_irq();
                self.board.schedule();
                Ok(())
            }
            DMA_UNIT => {
                if index > 22 {
                    return Err(status::NOT_SUPPORTED);
                }
                match index {
                    0 => self.board.dma.dpcr = v32,
                    1 => self.board.dma.dicr = v32,
                    2..=22 => {
                        let ch = ((index - 2) / 3) as usize;
                        match (index - 2) % 3 {
                            0 => self.board.dma.ch[ch].madr = v32 & 0xFF_FFFF,
                            1 => self.board.dma.ch[ch].bcr = v32,
                            _ => self.board.dma.ch[ch].chcr = v32,
                        }
                    }
                    _ => unreachable!(),
                }
                self.board.dma_kick();
                self.board.schedule();
                Ok(())
            }
            TIMERS_UNIT => {
                if index >= 9 {
                    return Err(status::NOT_SUPPORTED);
                }
                let n = (index / 3) as usize;
                let _ = self.board.timers.sync(n, &self.board.video, self.board.now);
                match index % 3 {
                    0 => self.board.timers.write_count(n, v32 & 0xFFFF),
                    1 => {
                        let blank = if n == 0 { self.board.video.in_hblank_at(self.board.now) } else { self.board.video.in_vblank_at(self.board.now) };
                        let watched = self.board.wants_hblank();
                        self.board.timers.write_mode(n, &self.board.video, self.board.now, v32 & 0xFFFF, blank);
                        if !watched && self.board.wants_hblank() {
                            self.board.video.skip_hblanks(self.board.now);
                        }
                    }
                    _ => self.board.timers.write_target(n, v32 & 0xFFFF),
                }
                self.board.schedule();
                Ok(())
            }
            IRQ_UNIT => match index {
                0 => {
                    self.board.irq.stat = v32 & 0x7FF;
                    Ok(())
                }
                1 => {
                    self.board.irq.mask = v32 & 0x7FF;
                    Ok(())
                }
                _ => Err(status::NOT_SUPPORTED),
            },
            MDEC_UNIT => match index {
                0 | 2 | 3 => Err(status::READ_ONLY),
                1 => {
                    self.board.mdec.enables = v32 & 0x6000_0000;
                    self.board.dma_kick();
                    self.board.schedule();
                    Ok(())
                }
                _ => Err(status::NOT_SUPPORTED),
            },
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    /// Disassembles with mode override flags; R3000A only accepts AUTO (0).
    pub fn debug_disassemble_ex(&self, processor: u32, space: u32, address: u32, count: u32, flags: u32) -> Result<Vec<Instruction>, i32> {
        if flags != disasm::AUTO || processor != R3000 {
            return Err(status::NOT_SUPPORTED);
        }
        self.debug_disassemble(processor, space, address, count).ok_or(status::NO_SUCH_SPACE)
    }

    /// Arms instruction tracing on R3000 (bit 0) and optionally clears or enables memory/register capture.
    pub fn debug_set_trace(&mut self, processor_mask: u32, flags: u32) -> Result<(), i32> {
        if processor_mask & !3 != 0 || flags & !trace_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        if flags & trace_cfg::CLEAR != 0 {
            self.debug.trace_log.clear();
        }
        self.debug.trace_mask = processor_mask;
        self.debug.trace_flags = flags & !trace_cfg::CLEAR;
        Ok(())
    }

    /// Queued trace record count without draining.
    pub fn debug_trace_waiting(&self) -> usize {
        self.debug.trace_log.len()
    }

    /// Drains queued trace records into `out`, returning the count copied.
    pub fn debug_trace_drain(&mut self, out: &mut [TraceRecord]) -> usize {
        let n = out.len().min(self.debug.trace_log.len());
        for slot in &mut out[..n] {
            *slot = self.debug.trace_log.pop_front().unwrap();
        }
        n
    }

    /// Arms hardware event categories and raster halt targets after validating geometry bounds.
    pub fn debug_set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        let known_cats = hw_event::PPU_WRITE
            | hw_event::PPU_READ
            | hw_event::VRAM_WRITE
            | hw_event::PALETTE_WRITE
            | hw_event::OAM_WRITE
            | hw_event::DMA
            | hw_event::IRQ
            | hw_event::NMI
            | hw_event::APU
            | hw_event::MAPPER
            | hw_event::GPU_CMD
            | hw_event::COPROCESSOR;
        if categories & !known_cats != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        if stop_scanline < raster::ANY || stop_dot < raster::NONE {
            return Err(status::NOT_SUPPORTED);
        }
        if (stop_scanline == raster::NONE && stop_dot >= 0) || (stop_scanline == raster::ANY && stop_dot == raster::NONE) {
            return Err(status::NOT_SUPPORTED);
        }
        self.debug.event_categories = categories;
        self.debug.stop_scanline = stop_scanline;
        self.debug.stop_dot = stop_dot;
        self.debug.last_raster_hit = None;
        Ok(())
    }

    /// Non-destructive slice of hardware events for LAST_FRAME or CURRENT_FRAME.
    pub fn debug_events(&self, which: u32) -> Result<&[HwEvent], i32> {
        match which {
            hw_events::LAST_FRAME => Ok(&self.debug.events_last),
            hw_events::CURRENT_FRAME => Ok(&self.debug.events_current),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    /// Validates a CDL space ID and returns its backing byte length if trackable.
    fn cdl_space_len(&self, space: u32) -> Result<usize, i32> {
        if space != R3000BUS_ID && self.space(space).is_none() {
            return Err(status::NO_SUCH_SPACE);
        }
        if !(RAM_ID..=BIOS_ID).contains(&space) {
            return Err(status::NOT_SUPPORTED);
        }
        Ok(self.space(space).unwrap().len())
    }

    /// Arms, disarms, or clears 8-bit Code/Data Logger tracking for a concrete memory space.
    pub fn debug_set_cdl(&mut self, space: u32, flags: u32) -> Result<(), i32> {
        if space != R3000BUS_ID && self.space(space).is_none() {
            return Err(status::NO_SUCH_SPACE);
        }
        if flags & !cdl_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let len = self.cdl_space_len(space)?;
        let idx = space as usize;
        let arm = flags & cdl_cfg::ARM != 0;
        let clear = flags & cdl_cfg::CLEAR != 0;
        if (arm || clear) && self.debug.cdl_maps[idx].len() != len {
            self.debug.cdl_maps[idx].resize(len, 0);
        }
        if clear {
            self.debug.cdl_maps[idx].fill(0);
        }
        self.debug.cdl_armed[idx] = arm;
        self.debug.cdl_any = self.debug.cdl_armed.iter().any(|&a| a);
        Ok(())
    }

    /// Returns the CDL bitmap slice for a concrete space (empty if never armed or written).
    pub fn debug_cdl_read(&self, space: u32) -> Result<&[u8], i32> {
        let _ = self.cdl_space_len(space)?;
        Ok(&self.debug.cdl_maps[space as usize])
    }

    /// Applies SET or OR CDL bytes at `address` in a concrete space, returning bytes applied.
    pub fn debug_cdl_write(&mut self, space: u32, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        if mode != cdl_write::SET && mode != cdl_write::OR {
            return Err(status::NOT_SUPPORTED);
        }
        let len = self.cdl_space_len(space)?;
        let idx = space as usize;
        if self.debug.cdl_maps[idx].len() != len {
            self.debug.cdl_maps[idx].resize(len, 0);
        }
        let start = address as usize;
        if start >= len || data.is_empty() {
            return Ok(0);
        }
        let count = data.len().min(len - start);
        let dst = &mut self.debug.cdl_maps[idx][start..start + count];
        if mode == cdl_write::SET {
            dst.copy_from_slice(&data[..count]);
        } else {
            for (d, &s) in dst.iter_mut().zip(&data[..count]) {
                *d |= s;
            }
        }
        Ok(count)
    }

    /// The word at `address` of a space as a listing reads it: the bus by `peek`, a memory by its bytes ($FF past its end).
    fn listed_word(&self, space: u32, address: u32) -> Option<u32> {
        if space == R3000BUS_ID {
            return Some(self.board.peek_word(address));
        }
        let m = self.space(space)?;
        Some(u32::from_le_bytes(std::array::from_fn(|i| m.get(address as usize + i).copied().unwrap_or(0xFF))))
    }

    /// Disassembles `count` R3000A instructions from `address` of `space` with static call/read/write references.
    pub fn debug_disassemble(&self, processor: u32, space: u32, address: u32, count: u32) -> Option<Vec<Instruction>> {
        if processor != R3000 {
            return None;
        }
        self.listed_word(space, 0)?;
        let dialect = blackmoon_r3000::dialect(Some(&blackmoon_gte::COPROCESSOR));
        let base = runs_at(space);
        let mut out = Vec::with_capacity(count.min(4096) as usize);
        let mut at = address & !3;
        for _ in 0..count {
            let word = self.listed_word(space, at)?;
            let pc = base.wrapping_add(at);
            let text = disassemble(word, pc, &dialect).to_string();
            let (mnemonic, operands) = text.split_once(' ').unwrap_or((&text, ""));
            out.push(Instruction { address: at, bytes: word.to_le_bytes().to_vec(), mnemonic: mnemonic.into(), operands: operands.into(), reference: reference(word, pc) });
            at = at.wrapping_add(4);
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::tests::{machine_for, program};
    use crate::media::Market;
    use emusen_native::core::Reference;
    use emusen_native::debug::{flag, range};
    use emusen_native::ffi::StateMachine;

    /// A loop at 80010034h that calls a routine at 80010100h through JAL, JALR and BGEZAL, the routine storing a count in RAM and the scratchpad
    /// and running a GTE command; with `irq`, the vertical blank's interrupt on and a handler that acknowledges it.
    fn calls(irq: bool) -> String {
        let sr = if irq { "0x0401" } else { "0x0000" };
        format!(
            "lui sp, 0x801F\nlui s0, 0x8002\nlui s1, 0x1F80\nlui t0, 0x0000\nori t0, t0, 1\nsw t0, 0x1074(s1)\nlui t0, 0x4000\nori t0, t0, {sr}\nmtc0 t0, SR\nlui t0, 0x0012\nori t0, t0, 0x3456\nmtc2 t0, VXY0\nctc2 t0, TRX
loop: jal routine\nnop\nlui t9, 0x8001\nori t9, t9, 0x0100\njalr t9\nnop\nbgezal zero, routine\nnop\nj loop\nnop\n{}
routine: lw t1, 0(s0)\nnop\naddiu t1, t1, 1\nsw t1, 0(s0)\nsb t1, 0x10(s1)\nrtps\njr ra\nnop",
            "nop\n".repeat(41)
        )
    }

    /// The handler at 80000080h: I_STAT acknowledged, then back to EPC with RFE in the jump's delay slot.
    const HANDLER: &str = "
        lui k0, 0x1F80
        sw zero, 0x1070(k0)
        mfc0 k0, EPC
        nop
        jr k0
        rfe";

    fn machine(irq: bool) -> Machine {
        let mut m = machine_for(&program(&calls(irq)), Market::Americas);
        let handler = emusen_mips::assemble(HANDLER, 0x8000_0080, &blackmoon_r3000::dialect(None)).unwrap();
        for (i, w) in handler.iter().enumerate() {
            m.board.ram[0x80 + 4 * i..0x84 + 4 * i].copy_from_slice(&w.to_le_bytes());
        }
        assert_eq!(m.debug_disassemble(R3000, R3000BUS_ID, 0x8001_0100, 1).unwrap()[0].mnemonic, "lw", "the routine is at 80010100h");
        m
    }

    fn state(m: &Machine) -> Vec<u8> {
        let mut v = vec![0; m.state_size()];
        let n = m.save_state(&mut v).unwrap();
        v.truncate(n);
        v
    }

    fn arm(m: &mut Machine, flags: u32) {
        m.debug.hooks.configure(flags, i32::MIN, -1);
    }

    /// Runs the open frame to its end, each stop continued and a full log drained, as the host does; the stops for
    /// any other reason.
    fn run_out(m: &mut Machine, mut flags: u32) -> u32 {
        let mut stops = 0;
        loop {
            match m.run_frame_debug(flags) {
                stop::FRAME => return stops,
                stop::RING => drain(m),
                _ => stops += 1,
            }
            flags = run::UNCHECKED;
        }
    }

    fn drain(m: &mut Machine) {
        m.debug.hooks.calls_log.clear();
        m.debug.hooks.writes_log.clear();
        m.debug.hooks.reads_log.clear();
    }

    /// The pc of each stop under `flags` from a stop at `at`, `n` times.
    fn stops(m: &mut Machine, n: usize) -> Vec<u32> {
        (0..n)
            .map(|_| {
                assert_ne!(m.run_frame_debug(run::UNCHECKED), stop::FRAME);
                m.cpu.regs.pc
            })
            .collect()
    }

    fn stop_at(m: &mut Machine, pc: u32) {
        m.debug.hooks.set_breakpoints(&[pc as i32, pc as i32]);
        let why = m.run_frame_debug(0);
        assert_eq!((why, m.cpu.regs.pc), (stop::BREAKPOINT, pc));
        m.debug.hooks.set_breakpoints(&[]);
    }

    /// The kit's C15 in the crate: every table armed with nothing to hit, and a frame stopped before every instruction,
    /// give the plain frames' state, picture and sound, with the vertical blank interrupting calls in flight.
    #[test]
    fn an_armed_frame_with_nothing_to_hit_is_the_plain_frame() {
        let (mut plain, mut armed, mut stepped) = (machine(true), machine(true), machine(true));
        arm(&mut armed, flag::CALLS | flag::WRITES | flag::READS | flag::PROFILING | 1 << flag::COVERAGE);
        armed.debug.hooks.set_breakpoints(&[-2, -2]);
        armed.debug.hooks.set_ranges(0, &[RAM_ID, 0x1F_FFFC, 0x1F_FFFF, R3000BUS_ID, 0xFFFF_FFF0, 0xFFFF_FFFF]);
        armed.debug.hooks.set_ranges(1, &[SCRATCH_ID, 0x3FF, 0x3FF]);
        armed.debug.hooks.set_ranges(range::READ_WATCH, &[RAM_ID, 0x1F_FFFC, 0x1F_FFFF, R3000BUS_ID, 0xFFFF_FFF0, 0xFFFF_FFFF]);
        armed.debug.hooks.set_ranges(range::READ_BREAK, &[SCRATCH_ID, 0x3FF, 0x3FF]);
        arm(&mut stepped, flag::EACH | flag::CALLS);
        let mut steps = 0;
        for frame in 0..6 {
            plain.advance();
            assert_eq!(run_out(&mut armed, 0), 0, "frame {frame} stopped");
            drain(&mut armed);
            steps += run_out(&mut stepped, 0);
            drain(&mut stepped);
            for m in [&armed, &stepped] {
                assert_eq!(state(&plain), state(m), "frame {frame}");
                assert_eq!(plain.board.gpu.display.frame(), m.board.gpu.display.frame());
                assert_eq!(plain.board.spu.out.len(), m.board.spu.out.len());
            }
        }
        assert!(steps > 100_000, "{steps} stops");
        assert!(armed.debug.hooks.coverage[0].as_ref().unwrap().covered > 0 && !armed.debug.hooks.profile.is_empty());
    }

    /// A breakpoint stops in front of its instruction with nothing run, and a resume past it runs one pass of the loop.
    #[test]
    fn a_breakpoint_halts_in_front_of_its_instruction_and_resumes() {
        let mut m = machine(false);
        m.advance();
        m.debug.hooks.set_breakpoints(&[0x8001_0108u32 as i32, 0x8001_0108u32 as i32]);
        let (count, now) = (m.board.ram_word(0x20000), m.board.now);
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
        assert_eq!((m.debug_pc(R3000), m.debug.stopped), (Some(0x8001_0108), R3000));
        let held = state(&m);
        assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT, "asked again, the same stop");
        assert_eq!(held, state(&m), "a stop runs nothing");
        assert_eq!(m.run_frame_debug(run::UNCHECKED), stop::BREAKPOINT);
        assert_eq!((m.cpu.regs.pc, m.board.ram_word(0x20000)), (0x8001_0108, count + 1), "the routine's next call, this one's store run");
        assert!(m.board.now > now);
        m.debug.hooks.set_breakpoints(&[]);
        assert_eq!(m.run_frame_debug(run::UNCHECKED), stop::FRAME);
        assert_eq!(m.frames, 2);
    }

    /// `EACH` stops before each instruction in order: through a JAL, its delay slot and into the routine.
    #[test]
    fn each_stops_in_front_of_every_instruction_in_order() {
        let mut m = machine(false);
        m.advance();
        stop_at(&mut m, 0x8001_0034);
        arm(&mut m, flag::EACH | flag::CALLS);
        let r = 0x8001_0100;
        assert_eq!(stops(&mut m, 10), [0x8001_0038, r, r + 4, r + 8, r + 12, r + 16, r + 20, r + 24, r + 28, 0x8001_003C]);
    }

    /// The call stack: a JAL's call with its source and target, its return once the JR's delay slot has run, and the
    /// depth targets that make step over and step out.
    #[test]
    fn the_call_stack_follows_the_calls_and_steps_over_and_out_of_them() {
        let mut m = machine(false);
        m.advance();
        stop_at(&mut m, 0x8001_0034);
        arm(&mut m, flag::CALLS | flag::EACH);
        drain(&mut m);
        stops(&mut m, 1);
        assert_eq!((m.debug.hooks.depth(), m.debug.hooks.stack[0]), (1, (0x8001_0034, 0x8001_0100)), "pushed at the JAL");
        stops(&mut m, 8);
        assert_eq!((m.cpu.regs.pc, m.debug.hooks.depth()), (0x8001_011C, 1), "still in the routine in the JR's delay slot");
        stops(&mut m, 1);
        assert_eq!((m.cpu.regs.pc, m.debug.hooks.depth()), (0x8001_003C, 0), "returned once the slot ran");

        m.debug.hooks.configure(flag::CALLS, i32::MIN, -1);
        let count = m.board.ram_word(0x20000);
        stop_at(&mut m, 0x8001_0044);
        m.debug.hooks.configure(flag::CALLS, 0, -1);
        assert_eq!(m.run_frame_debug(run::UNCHECKED), stop::DEPTH);
        assert_eq!((m.cpu.regs.pc, m.board.ram_word(0x20000)), (0x8001_004C, count + 1), "stepped over the JALR, the routine run whole");

        m.debug.hooks.configure(flag::CALLS, i32::MIN, -1);
        stop_at(&mut m, 0x8001_010C);
        assert_eq!(m.debug.hooks.depth(), 1);
        m.debug.hooks.configure(flag::CALLS, 0, -1);
        assert_eq!(m.run_frame_debug(run::UNCHECKED), stop::DEPTH);
        assert_eq!(m.cpu.regs.pc, 0x8001_0054, "stepped out of the BGEZAL's call to the instruction after its slot");
        let calls: Vec<_> = m.debug.hooks.calls_log.iter().filter(|c| c.kind == kind::CALL).map(|c| (c.source, c.target)).collect();
        assert!(calls.contains(&(0x8001_0044, 0x8001_0100)) && calls.contains(&(0x8001_004C, 0x8001_0100)), "{calls:x?}");
    }

    /// An interrupt is an IRQ frame, from the interrupted instruction to the vector, and RFE in the JR's slot ends it; an
    /// interrupt taken in a call's delay slot abandons the call, which runs again after it, so the depth stays exact.
    #[test]
    fn interrupts_push_and_rfe_pops_and_a_call_interrupted_in_its_slot_is_abandoned() {
        let mut m = machine(true);
        arm(&mut m, flag::CALLS | flag::INTERRUPTS);
        let (mut handled, mut in_slot) = (0, 0);
        for _ in 0..240 {
            loop {
                let why = m.run_frame_debug(run::UNCHECKED);
                if why == stop::FRAME {
                    break;
                }
                if why == stop::RING {
                    drain(&mut m);
                    continue;
                }
                assert_eq!((why, m.cpu.regs.pc), (stop::INTERRUPT, 0x8000_0080));
                let top = *m.debug.hooks.stack.last().unwrap();
                assert_eq!(top.1, 0x8000_0080);
                assert!(m.debug.hooks.depth() <= 2, "{:x?}", m.debug.hooks.stack);
                if m.cpu.regs.cause & 1 << 31 != 0 && [0x8001_0034, 0x8001_0044, 0x8001_004C].contains(&m.cpu.regs.epc) {
                    in_slot += 1;
                    assert_eq!(m.debug.hooks.depth(), 1, "the call in flight abandoned");
                }
                handled += 1;
            }
        }
        assert!(handled >= 200 && in_slot > 0, "{handled} interrupts, {in_slot} in a call's slot");
        assert_eq!(m.debug.hooks.unmatched_returns, 0);
        arm(&mut m, flag::CALLS);
        stop_at(&mut m, 0x8001_0034);
        assert_eq!(m.debug.hooks.depth(), 0);
    }

    /// Stores are reported byte by byte with the storing instruction: in the bus at the address stored to, and in RAM or
    /// the scratchpad at the offset it lands at; a data breakpoint stops in front of the next instruction, the store run.
    #[test]
    fn watches_see_stores_in_the_bus_and_in_the_memory_they_land_in() {
        let mut m = machine(false);
        m.advance();
        arm(&mut m, flag::WRITES);
        m.debug.hooks.set_ranges(0, &[RAM_ID, 0x20000, 0x20003, SCRATCH_ID, 0x10, 0x10, R3000BUS_ID, 0x8002_0000, 0x8002_0000]);
        run_out(&mut m, 0);
        let (count, scratch) = (m.board.ram_word(0x20000), m.board.scratch[0x10] as u32);
        let log = &m.debug.hooks.writes_log;
        let last = |space: u32| log.iter().rev().find(|w| w.space == space).copied().unwrap();
        assert_eq!((last(RAM_ID).address, last(RAM_ID).value, last(RAM_ID).pc), (0x20003, count >> 24, 0x8001_010C));
        assert_eq!((last(SCRATCH_ID).address, last(SCRATCH_ID).value, last(SCRATCH_ID).pc), (0x10, scratch, 0x8001_0110));
        assert_eq!((last(R3000BUS_ID).address, last(R3000BUS_ID).value), (0x8002_0000, count & 0xFF));
        let (words, bytes) = (log.iter().filter(|w| w.space == RAM_ID).count(), log.iter().filter(|w| w.space == SCRATCH_ID).count());
        assert!(words == 4 * bytes || words == 4 * bytes + 4, "a word stored for each byte, the frame ending between them or not: {words} {bytes}");

        m.debug.hooks.set_ranges(1, &[SCRATCH_ID, 0x10, 0x10]);
        assert_eq!(m.run_frame_debug(0), stop::DATA);
        assert_eq!((m.cpu.regs.pc, m.board.scratch[0x10] as u32), (0x8001_0114, m.board.ram_word(0x20000) & 0xFF));
    }

    /// A loop at 80010010h whose loads read RAM and the scratchpad in every width: LW, LBU, LWL and LWR of two bytes each,
    /// LH, and LWC2 into VXY0, then a count stored back; RAM 80020004h-8002000Bh and the scratchpad's 10h hold constants.
    fn loads() -> Machine {
        let source = "lui s0, 0x8002\nlui s1, 0x1F80\nlui t0, 0x4000\nmtc0 t0, SR
loop: lw t1, 0(s0)\nlbu t2, 0x10(s1)\nlwl t3, 0x5(s0)\nlwr t3, 0x6(s0)\nlh t4, 0x22(s1)\nlwc2 VXY0, 0x8(s0)\naddiu t1, t1, 1\nsw t1, 0(s0)\nsb t1, 0x22(s1)\nj loop\nnop";
        let mut m = machine_for(&program(source), Market::Americas);
        m.board.ram[0x2_0004..0x2_000C].copy_from_slice(&[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]);
        m.board.scratch[0x10] = 0x5A;
        m
    }

    /// Loads are reported byte by byte once read, with the loading instruction: in the bus at the address read, and in RAM
    /// or the scratchpad at the offset it lands at; LWL and LWR at the bytes of the word they reach, LWC2 at its word.
    #[test]
    fn read_watches_see_loads_in_the_bus_ram_and_the_scratchpad() {
        let mut m = loads();
        arm(&mut m, flag::READS);
        m.debug.hooks.set_ranges(range::READ_WATCH, &[RAM_ID, 0x2_0000, 0x2_000B, SCRATCH_ID, 0x10, 0x10, SCRATCH_ID, 0x22, 0x23, R3000BUS_ID, 0x8002_0000, 0x8002_0003]);
        m.debug.hooks.capacity = 1 << 24;
        assert_eq!(run_out(&mut m, 0), 0);
        let log = m.debug.hooks.reads_log.clone();
        assert!(log.iter().all(|r| r.kind == range::READ_WATCH));
        let at = |pc: u32, space: u32, n: usize| -> Vec<(u32, u32)> { log.iter().filter(|r| r.pc == pc && r.space == space).map(|r| (r.address, r.value)).take(n).collect() };
        let base = 0x8001_0010;
        assert_eq!(at(base + 8, RAM_ID, 2), [(0x2_0004, 0x11), (0x2_0005, 0x22)], "LWL at 80020005h reads the word's first two bytes");
        assert_eq!(at(base + 12, RAM_ID, 2), [(0x2_0006, 0x33), (0x2_0007, 0x44)], "LWR at 80020006h reads its last two");
        assert_eq!(at(base + 20, RAM_ID, 4), [(0x2_0008, 0x55), (0x2_0009, 0x66), (0x2_000A, 0x77), (0x2_000B, 0x88)], "LWC2");
        assert_eq!(at(base + 4, SCRATCH_ID, 1), [(0x10, 0x5A)]);
        assert_eq!(at(base + 16, SCRATCH_ID, 2).iter().map(|r| r.0).collect::<Vec<_>>(), [0x22, 0x23]);
        let words: Vec<u32> = log.iter().filter(|r| r.pc == base && r.space == RAM_ID).collect::<Vec<_>>().chunks(4).map(|c| c.iter().enumerate().fold(0, |w, (i, r)| w | r.value << (8 * i))).collect();
        assert!(words.len() > 1000 && words.windows(2).all(|p| p[1] == p[0] + 1), "each pass's LW reads the count the last one stored");
        let bus: Vec<_> = log.iter().filter(|r| r.space == R3000BUS_ID).map(|r| (r.address - 0x8000_0000, r.value, r.pc)).collect();
        let ram: Vec<_> = log.iter().filter(|r| r.space == RAM_ID && r.address < 0x2_0004).map(|r| (r.address, r.value, r.pc)).collect();
        assert_eq!(bus, ram, "the bus's watch and RAM's name the same loads");
        assert_eq!(m.debug_registers(GTE).unwrap()[0], 0x8877_6655, "the LWC2 ran");
    }

    /// A read data breakpoint stops in front of the load with nothing of it run, logging each byte it covers with the
    /// value its space holds there; asked again it stops again, and resumed the load runs. In the bus or in RAM it names
    /// the bytes LWL and LWR reach, not the words around them.
    #[test]
    fn a_read_data_breakpoint_halts_in_front_of_the_load_and_resumes() {
        let mut m = loads();
        m.advance();
        arm(&mut m, flag::READS);
        m.debug.hooks.set_ranges(range::READ_BREAK, &[SCRATCH_ID, 0x22, 0x22]);
        assert_eq!(m.run_frame_debug(0), stop::READ);
        assert_eq!(m.cpu.regs.pc, 0x8001_0020, "in front of the LH");
        let (held, now, value) = (state(&m), m.board.now, m.board.scratch[0x22] as u32);
        assert_eq!(m.run_frame_debug(0), stop::READ, "asked again, the same stop");
        assert_eq!((held, now), (state(&m), m.board.now), "a stop runs nothing");
        let logged: Vec<_> = m.debug.hooks.reads_log.iter().map(|r| (r.space, r.address, r.value, r.pc, r.kind)).collect();
        assert_eq!(logged, [(SCRATCH_ID, 0x22, value, 0x8001_0020, range::READ_BREAK); 2]);
        drain(&mut m);
        assert_eq!(m.run_frame_debug(run::UNCHECKED), stop::READ);
        assert_eq!(m.cpu.regs.pc, 0x8001_0020, "the next pass's LH");
        assert!(m.board.now > now);
        assert_eq!(m.cpu.regs.r[12] as u16, u16::from_le_bytes([value as u8, m.board.scratch[0x23]]), "the load ran once resumed");

        for (space, address, pc) in [(R3000BUS_ID, 0x8002_0006, 0x8001_001C), (R3000BUS_ID, 0x8002_0005, 0x8001_0018), (RAM_ID, 0x2_0005, 0x8001_0018), (RAM_ID, 0x2_000B, 0x8001_0024)] {
            m.debug.hooks.set_ranges(range::READ_BREAK, &[space, address, address]);
            drain(&mut m);
            assert_eq!((m.run_frame_debug(run::UNCHECKED), m.cpu.regs.pc), (stop::READ, pc), "{space} {address:08X}");
            assert_eq!(m.debug.hooks.reads_log.len(), 1, "{space} {address:08X}");
        }
        m.debug.hooks.set_ranges(range::READ_BREAK, &[R3000BUS_ID, 0xA002_0005, 0xA002_0005]);
        assert_eq!(run_out(&mut m, run::UNCHECKED), 0, "KSEG1's mirror is another bus address than the KSEG0 the loop reads");
    }

    /// Coverage marks each address that ran, KSEG0's at its 24 bits, and the profile charges the routine its instructions.
    #[test]
    fn coverage_and_the_profile_record_what_ran() {
        let mut m = machine(false);
        m.advance();
        arm(&mut m, flag::CALLS | flag::PROFILING | 1 << flag::COVERAGE);
        run_out(&mut m, 0);
        let c = m.debug.hooks.coverage[0].as_ref().unwrap();
        let ran = |a: u32| c.bits[(a as usize & 0xFF_FFFF) >> 3] & 1 << (a & 7) != 0;
        assert!((0x8001_0100..0x8001_0120).step_by(4).all(ran) && (0x8001_0034..=0x8001_0058).step_by(4).all(ran));
        assert!(!ran(0x8001_005C) && !ran(0x8001_0101) && !ran(0x8001_0000), "the word after the loop, a byte inside a word, the start-up");
        let covered = c.covered;
        m.debug.hooks.flush();
        let (routine, outside) = (m.debug.hooks.charged(0x8001_0100), m.debug.hooks.charged(0));
        assert_eq!(m.debug.hooks.profile.len(), 2);
        assert_eq!(routine + outside, covered, "every instruction charged once");
        // A pass is seven instructions outside and three calls of nine: the routine's eight and the call's delay slot.
        let ratio = routine as f64 / outside as f64;
        assert!((ratio - 27.0 / 7.0).abs() < 0.01, "{routine} {outside}");
    }

    /// The registers in machine info's order, the R3000A's and the GTE's, as the processor and the engine hold them.
    #[test]
    fn the_registers_are_the_processors_and_the_gtes() {
        let mut m = machine(false);
        m.advance();
        let r = m.debug_registers(R3000).unwrap();
        assert_eq!(r.len(), blackmoon_r3000::DEBUG_REGISTERS.len());
        assert_eq!((r[16], r[29], r[34], r[35]), (0x8002_0000, 0x801F_0000, m.cpu.regs.pc as i64, m.cpu.regs.sr as i64));
        let g = m.debug_registers(GTE).unwrap();
        assert_eq!(g.len(), 64);
        assert_eq!((g[0], g[32 + 5]), (0x0012_3456, 0x0012_3456), "VXY0 and TRX as the program set them");
        assert_eq!(g, (0..64).map(|n| m.board.gte.register(n) as i64).collect::<Vec<_>>());
        assert!(m.debug_registers(2).is_none() && m.debug_pc(2).is_none());
        assert_eq!(m.debug_pc(GTE), Some(0));
    }

    /// The listing reads the bus as the processor would, RAM's offsets as code there runs, GTE commands and registers by
    /// their names, and the static references the bytes give.
    #[test]
    fn code_lists_from_the_bus_and_from_ram_with_the_gtes_names() {
        let m = machine(false);
        let text = |v: Vec<Instruction>| v.iter().map(|i| format!("{} {}", i.mnemonic, i.operands).trim().to_owned()).collect::<Vec<_>>();
        let bus = m.debug_disassemble(R3000, R3000BUS_ID, 0x8001_0034, 3).unwrap();
        assert_eq!(text(bus.clone()), ["jal 0x80010100", "nop", "lui t9, 0x8001"]);
        assert_eq!(bus[0].reference, Some((Reference::Call, 0x8001_0100)));
        assert_eq!(text(m.debug_disassemble(R3000, RAM_ID, 0x1_0034, 3).unwrap()), text(bus));
        assert_eq!(m.debug_disassemble(R3000, RAM_ID, 0x1_0036, 1).unwrap()[0].address, 0x1_0034, "a word's boundary");
        assert_eq!(text(m.debug_disassemble(R3000, R3000BUS_ID, 0x8001_002C, 2).unwrap()), ["mtc2 t0, VXY0", "ctc2 t0, TRX"]);
        assert_eq!(text(m.debug_disassemble(R3000, R3000BUS_ID, 0x8001_0114, 1).unwrap()), ["rtps"]);
        let bgezal = &m.debug_disassemble(R3000, R3000BUS_ID, 0x8001_004C, 1).unwrap()[0];
        assert_eq!((bgezal.mnemonic.as_str(), bgezal.reference), ("bgezal", Some((Reference::Call, 0x8001_0100))));
        assert_eq!(reference(0xAC08_1070, 0), Some((Reference::Write, 0x1070)), "sw t0, 0x1070(zero)");
        assert_eq!(reference(0x8C08_FFF0, 0), Some((Reference::Read, 0xFFFF_FFF0)));
        assert_eq!(m.debug_disassemble(R3000, R3000BUS_ID, 0x1F80_1070, 1).unwrap()[0].bytes, [0xFF; 4], "the ports are not read");
        assert!(m.debug_disassemble(GTE, R3000BUS_ID, 0, 1).is_none() && m.debug_disassemble(R3000, 99, 0, 1).is_none());
    }

    /// A state loaded while a frame is stopped closes it: the next frame is a whole one, as the plain run's.
    #[test]
    fn a_state_loaded_at_a_stop_starts_a_whole_frame() {
        let (mut m, mut plain) = (machine(false), machine(false));
        m.advance();
        plain.advance();
        let saved = state(&m);
        stop_at(&mut m, 0x8001_0100);
        m.load_state(&saved).unwrap();
        assert!(!m.debug.open);
        assert_eq!(run_out(&mut m, 0), 0);
        plain.advance();
        assert_eq!(state(&plain), state(&m));
    }

    #[test]
    fn v120_units_and_set_register_enforce_read_only_and_bit_widths() {
        let mut m = machine(false);
        let units = m.units();
        let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["GPU", "SPU", "CDROM", "DMA", "Timers", "IRQ", "MDEC"]);
        for u in &units {
            let vals = m.debug_registers(u.id).expect("unit registers");
            assert_eq!(vals.len(), u.registers.len(), "unit {}", u.name);
        }
        let find_reg = |unit_name: &str, reg_name: &str| -> (u32, u32) {
            let u = units.iter().find(|u| u.name == unit_name).unwrap();
            let idx = u.registers.iter().position(|r| r.0 == reg_name).unwrap() as u32;
            (u.id, idx)
        };
        for (u, r) in [("GPU", "GPUSTAT"), ("DMA", "DICR"), ("DMA", "D2_CHCR"), ("DMA", "D6_CHCR"), ("IRQ", "I_STAT"), ("IRQ", "I_MASK"), ("SPU", "SPUCNT")] {
            let _ = find_reg(u, r);
        }
        assert_eq!(m.debug_set_register(R3000, 0, 1), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(R3000, 38, 1), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(R3000, 39, 1), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(R3000, 2, 0xDEAD_BEEF_1234_5678), Ok(()));
        assert_eq!(m.debug_registers(R3000).unwrap()[2], 0x1234_5678);
        assert_eq!(m.debug_set_register(R3000, 99, 0), Err(status::NOT_SUPPORTED));
        assert_eq!(m.debug_set_register(GTE, 29, 1), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(GTE, 31, 1), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(GTE, 0, 0x00AA_00BB), Ok(()));
        assert_eq!(m.debug_registers(GTE).unwrap()[0], 0x00AA_00BB);
        let (gpu, gpustat) = find_reg("GPU", "GPUSTAT");
        let (_, dma_dir) = find_reg("GPU", "DMA_DIR");
        assert_eq!(m.debug_set_register(gpu, gpustat, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(gpu, dma_dir, 0xFF), Ok(()));
        assert_eq!(m.debug_registers(gpu).unwrap()[dma_dir as usize], 3);
        let (irq, imask) = find_reg("IRQ", "I_MASK");
        assert_eq!(m.debug_set_register(irq, imask, 0xFFFF), Ok(()));
        assert_eq!(m.debug_registers(irq).unwrap()[imask as usize], 0x7FF);
        let (dma, d2_madr) = find_reg("DMA", "D2_MADR");
        assert_eq!(m.debug_set_register(dma, d2_madr, 0xFF12_3456), Ok(()));
        assert_eq!(m.debug_registers(dma).unwrap()[d2_madr as usize], 0x0012_3456);
        let (spu, spustat) = find_reg("SPU", "SPUSTAT");
        let (_, spucnt) = find_reg("SPU", "SPUCNT");
        assert_eq!(m.debug_set_register(spu, spustat, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(spu, spucnt, 0x1_C001), Ok(()));
        assert_eq!(m.debug_registers(spu).unwrap()[spucnt as usize], 0xC001);
        let (cd, cd_status) = find_reg("CDROM", "STATUS");
        let (_, cd_idx) = find_reg("CDROM", "INDEX");
        assert_eq!(m.debug_set_register(cd, cd_status, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(cd, cd_idx, 0xFF), Ok(()));
        assert_eq!(m.debug_registers(cd).unwrap()[cd_idx as usize], 3);
        let (tmr, t0_cnt) = find_reg("Timers", "T0_COUNT");
        assert_eq!(m.debug_set_register(tmr, t0_cnt, 0x1234_5678), Ok(()));
        assert_eq!(m.debug_registers(tmr).unwrap()[t0_cnt as usize], 0x5678);
        let (mdec, mdec_stat) = find_reg("MDEC", "MDEC_STATUS");
        assert_eq!(m.debug_set_register(mdec, mdec_stat, 0), Err(status::READ_ONLY));
        assert_eq!(m.debug_set_register(999, 0, 0), Err(status::NOT_SUPPORTED));
    }

    #[test]
    fn v120_disassemble_ex_and_trace_with_ring_stop() {
        let mut m = machine(false);
        let base = m.debug_disassemble(R3000, R3000BUS_ID, 0x8001_0034, 4).unwrap();
        let ex = m.debug_disassemble_ex(R3000, R3000BUS_ID, 0x8001_0034, 4, disasm::AUTO).unwrap();
        assert_eq!(base.len(), ex.len());
        assert_eq!(base[0].mnemonic, ex[0].mnemonic);
        assert_eq!(m.debug_disassemble_ex(R3000, R3000BUS_ID, 0x8001_0034, 1, 1 << 31).unwrap_err(), status::NOT_SUPPORTED);
        assert_eq!(m.debug_disassemble_ex(GTE, R3000BUS_ID, 0, 1, disasm::AUTO).unwrap_err(), status::NOT_SUPPORTED);

        assert_eq!(m.debug_set_trace(1 << 2, 0), Err(status::NOT_SUPPORTED));
        assert_eq!(m.debug_set_trace(1, 1 << 31), Err(status::NOT_SUPPORTED));
        m.debug.hooks.capacity = 32;
        assert_eq!(m.debug_set_trace(1, trace_cfg::CLEAR | trace_cfg::MEMORY | trace_cfg::REGISTERS), Ok(()));
        assert_eq!(m.run_frame_debug(0), stop::RING);
        assert_eq!(m.debug_trace_waiting(), 32);
        let mut buf = vec![TraceRecord::default(); 64];
        let drained = m.debug_trace_drain(&mut buf);
        assert_eq!(drained, 32);
        assert_eq!(m.debug_trace_waiting(), 0);
        assert!(buf[..drained].iter().all(|r| r.size == std::mem::size_of::<TraceRecord>() as u32 && r.insn_len == 4 && r.reg_count == 8));
        assert!(buf[..drained].iter().any(|r| r.flags & trace_rec::CALL != 0));
        assert!(buf[..drained].iter().any(|r| r.flags & trace_rec::MEM_WRITE != 0));
        assert!(buf[..drained].iter().any(|r| r.flags & trace_rec::MEM_READ != 0));
        assert_eq!(m.debug_set_trace(0, trace_cfg::CLEAR), Ok(()));
    }

    #[test]
    fn v120_events_raster_halt_bounds_and_non_retrigger() {
        let mut m = machine(true);
        let geom = m.debug_raster();
        assert!(geom.total_scanlines >= 262 && geom.dots_per_scanline >= 256);
        assert_eq!(m.debug_set_events(0, raster::NONE, 1), Err(status::NOT_SUPPORTED));
        assert_eq!(m.debug_set_events(0, raster::ANY, raster::NONE), Err(status::NOT_SUPPORTED));
        assert_eq!(m.debug_set_events(1 << 31, raster::NONE, raster::NONE), Err(status::NOT_SUPPORTED));
        assert_eq!(m.debug_set_events(0, geom.total_scanlines as i32, raster::NONE), Ok(()));
        assert_eq!(m.run_frame_debug(0), stop::FRAME);
        assert_eq!(m.debug_set_events(0, 10, geom.dots_per_scanline as i32), Ok(()));
        assert_eq!(m.run_frame_debug(0), stop::FRAME);

        let before_hit = state(&m);
        assert_eq!(m.debug_set_events(hw_event::IRQ, 100, 40), Ok(()));
        let why = m.run_frame_debug(0);
        assert_eq!(why, stop::SCANLINE | stop::DOT);
        let rp = m.debug_raster();
        assert_eq!(rp.scanline, 100);
        assert!(rp.dot >= 40);
        assert_eq!(m.debug.stop_detail, ((rp.scanline as u32 as u64) << 32) | (rp.dot as u32 as u64));
        assert_eq!(m.run_frame_debug(0), stop::FRAME, "resuming past raster halt must not retrigger");
        assert!(!m.debug_events(hw_events::LAST_FRAME).unwrap().is_empty());
        assert_eq!(m.debug_events(99), Err(status::NOT_SUPPORTED));

        m.load_state(&before_hit).unwrap();
        assert!(m.debug_events(hw_events::CURRENT_FRAME).unwrap().is_empty());
        assert_eq!(m.run_frame_debug(0), stop::SCANLINE | stop::DOT, "load_state must clear last_raster_hit");
        assert_eq!(m.run_frame_debug(0), stop::FRAME);

        assert_eq!(m.debug_set_events(0, raster::ANY, 20), Ok(()));
        assert_eq!(m.run_frame_debug(0), stop::DOT);
        assert_eq!(m.debug_set_events(0, raster::NONE, raster::NONE), Ok(()));
    }

    fn arm_spu_voice(m: &mut Machine, fill: u8) {
        m.board.spu.ram[0x1000] = 0x00;
        m.board.spu.ram[0x1001] = 0x02;
        m.board.spu.ram[0x1002..0x1010].fill(fill);
        for &(reg, val) in &[(0x180, 0x3FFF), (0x182, 0x3FFF), (0x1AA, 0xC000), (0x000, 0x3FFF), (0x002, 0x3FFF), (0x004, 0x1000), (0x006, 0x0200), (0x008, 0x00FF), (0x00A, 0x0000), (0x188, 0x0001)] {
            m.board.spu.write16(reg, val, 0);
        }
    }

    #[test]
    fn v120_cdl_tracks_code_data_targets_and_supports_set_or() {
        let mut m = machine(false);
        assert_eq!(m.debug_set_cdl(u32::MAX, 0), Err(status::NO_SUCH_SPACE));
        assert_eq!(m.debug_set_cdl(R3000BUS_ID, 1 << 31), Err(status::NOT_SUPPORTED));
        assert_eq!(m.debug_set_cdl(R3000BUS_ID, cdl_cfg::ARM), Err(status::NOT_SUPPORTED));
        assert_eq!(m.debug_set_cdl(crate::machine::TTY_ID, cdl_cfg::ARM), Err(status::NOT_SUPPORTED));

        m.board.gpu.display.blanked = false;
        arm_spu_voice(&mut m, 0x55);

        assert_eq!(m.debug_set_cdl(RAM_ID, cdl_cfg::ARM | cdl_cfg::CLEAR), Ok(()));
        assert_eq!(m.debug_set_cdl(SCRATCH_ID, cdl_cfg::ARM | cdl_cfg::CLEAR), Ok(()));
        assert_eq!(m.debug_set_cdl(3, cdl_cfg::ARM | cdl_cfg::CLEAR), Ok(()));
        assert_eq!(m.debug_set_cdl(4, cdl_cfg::ARM | cdl_cfg::CLEAR), Ok(()));
        assert_eq!(run_out(&mut m, 0), 0);
        let ram_cdl = m.debug_cdl_read(RAM_ID).unwrap();
        assert_eq!(ram_cdl[0x1_0100] & cdl::EXEC_OPCODE as u8, cdl::EXEC_OPCODE as u8);
        assert_eq!(ram_cdl[0x1_0101] & cdl::EXEC_OPERAND as u8, cdl::EXEC_OPERAND as u8);
        assert_eq!(ram_cdl[0x1_0100] & cdl::SUB_ENTRY as u8, cdl::SUB_ENTRY as u8);
        assert_eq!(ram_cdl[0x1_0100] & cdl::JUMP_TARGET as u8, cdl::JUMP_TARGET as u8);
        assert_eq!(ram_cdl[0x2_0000] & (cdl::DATA_READ | cdl::DATA_WRITE) as u8, (cdl::DATA_READ | cdl::DATA_WRITE) as u8);
        let scratch_cdl = m.debug_cdl_read(SCRATCH_ID).unwrap();
        assert_eq!(scratch_cdl[0x10] & cdl::DATA_WRITE as u8, cdl::DATA_WRITE as u8);
        assert!(m.debug_cdl_read(3).unwrap().iter().any(|&b| b & cdl::DRAWN_PPU as u8 != 0));
        assert!(m.debug_cdl_read(4).unwrap().iter().any(|&b| b & cdl::PCM_AUDIO as u8 != 0));

        assert_eq!(m.debug_cdl_write(SCRATCH_ID, 0x20, &[0x05, 0x0A], cdl_write::SET), Ok(2));
        assert_eq!(m.debug_cdl_write(SCRATCH_ID, 0x20, &[0x10, 0x01], cdl_write::OR), Ok(2));
        assert_eq!(&m.debug_cdl_read(SCRATCH_ID).unwrap()[0x20..0x22], &[0x15, 0x0B]);
        assert_eq!(m.debug_set_cdl(SCRATCH_ID, cdl_cfg::CLEAR), Ok(()));
        assert!(m.debug_cdl_read(SCRATCH_ID).unwrap().iter().all(|&b| b == 0));

        m.cpu.regs.branch.slot = true;
        m.cpu.regs.branch.taken = true;
        m.cpu.regs.branch.target = 0x8001_0100;
        m.debug_set_register(R3000, 34, 0x8001_0034).unwrap();
        assert!(!m.cpu.regs.branch.slot && !m.cpu.regs.branch.taken);
        assert_ne!(m.debug_registers(TIMERS_UNIT).unwrap()[0], 0);
        m.debug_set_register(TIMERS_UNIT, 0, 0x1234).unwrap();
        assert_eq!(m.debug_registers(TIMERS_UNIT).unwrap()[0], 0x1234);
        m.debug_set_register(GPU_UNIT, 9, 1 << 3).unwrap();
        assert!(m.debug_raster().total_scanlines >= 312);
    }

    #[test]
    fn v120_phases_audio_peek_mutes_invariance_and_load_state_preservation() {
        use emusen_native::core::{Core as AbiCore, caps};
        let mut unmuted = machine(false);
        let mut muted = machine(false);
        assert_eq!(Machine::CAPABILITIES & (caps::PHASES | caps::AUDIO_PEEK | caps::MUTES | caps::DEBUG_SET_REGISTER | caps::DEBUG_DISASSEMBLE_EX | caps::DEBUG_TRACE | caps::DEBUG_EVENTS | caps::DEBUG_CDL | caps::DEBUG_READS), caps::PHASES | caps::AUDIO_PEEK | caps::MUTES | caps::DEBUG_SET_REGISTER | caps::DEBUG_DISASSEMBLE_EX | caps::DEBUG_TRACE | caps::DEBUG_EVENTS | caps::DEBUG_CDL | caps::DEBUG_READS);
        let info = AbiCore::machine_info(&unmuted);
        assert_eq!(info.audio.channels.len(), 26);
        assert_eq!(info.phases, ["cpu", "spu"]);
        assert_eq!(unmuted.state_size(), 5_267_532);

        for m in [&mut unmuted, &mut muted] {
            arm_spu_voice(m, 0x77);
        }
        AbiCore::set_mutes(&mut muted, 1).unwrap();
        let mut detail = 0u64;
        AbiCore::advance(&mut unmuted, &mut detail).unwrap();
        AbiCore::advance(&mut muted, &mut detail).unwrap();

        assert_eq!(state(&unmuted), state(&muted), "host mutes must not perturb serialized save state");
        let buffered = AbiCore::audio_buffered(&unmuted);
        assert!(buffered > 0);
        let mut peeked = vec![0i16; buffered];
        assert_eq!(AbiCore::peek_audio(&unmuted, &mut peeked), buffered);
        let mut drained = vec![0i16; buffered];
        assert_eq!(AbiCore::drain_audio(&mut unmuted, &mut drained, buffered / 2), buffered);
        assert_eq!(peeked, drained);
        assert!(drained.iter().any(|&s| s != 0), "unmuted voice must produce non-zero PCM");
        let muted_len = AbiCore::audio_buffered(&muted);
        let mut muted_pcm = vec![0i16; muted_len];
        AbiCore::drain_audio(&mut muted, &mut muted_pcm, muted_len / 2);
        assert!(muted_pcm.iter().all(|&s| s == 0), "muted voice must silence host output");
        assert_eq!(AbiCore::phases(&unmuted).len(), 2);

        let mut plain = machine(true);
        let mut dbg = machine(true);
        dbg.debug_set_trace(1, trace_cfg::MEMORY | trace_cfg::REGISTERS).unwrap();
        dbg.debug_set_events(hw_event::IRQ | hw_event::PPU_WRITE | hw_event::DMA, raster::NONE, raster::NONE).unwrap();
        dbg.debug_set_cdl(RAM_ID, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
        dbg.debug.hooks.capacity = 1 << 20;
        let saved = state(&dbg);
        dbg.load_state(&saved).unwrap();
        assert_eq!(dbg.debug.trace_mask, 1);
        assert_eq!(dbg.debug.event_categories, hw_event::IRQ | hw_event::PPU_WRITE | hw_event::DMA);
        assert!(dbg.debug.cdl_armed[RAM_ID as usize]);

        plain.advance();
        assert_eq!(run_out(&mut dbg, 0), 0);
        assert_eq!(state(&plain), state(&dbg));
        assert_eq!(plain.board.gpu.display.frame(), dbg.board.gpu.display.frame());
        let mut p_pcm = vec![0i16; plain.board.spu.out.len()];
        let mut d_pcm = vec![0i16; dbg.board.spu.out.len()];
        plain.board.spu.out.peek(&mut p_pcm);
        dbg.board.spu.out.peek(&mut d_pcm);
        assert_eq!(p_pcm, d_pcm);
    }
}
