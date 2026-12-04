//! The debugger's hooks: `emusen_native::debug::Hooks`, the tables and logs every Rust core shares, and what MarsRT's
//! observed loop keeps beside them, the return that waits for its delay slot and the observed frame's clock. Nothing here
//! calls the host; a frame that meets a table ends early with a reason. See Mars_Native.md §6.5 and §7.3.

use std::collections::VecDeque;
use std::ops::{Deref, DerefMut};

use emusen_native::core::{HwEvent, TraceRecord};
pub use emusen_native::debug::{Call, LOG_CAPACITY, MAX_DEPTH, Range, Write, cdl, disasm, flag, hw_event, kind, raster, stop, trace_cfg, trace_rec};

/// Tracked CDL spaces: RDRAM, DMEM, IMEM, PIF_RAM, ROM.
pub const CDL_SPACES: usize = 5;
/// Maximum hardware events retained per frame.
pub const MAX_HW_EVENTS: usize = 65_536;

/// The processors' coverage widths: the CPU's a 24-bit address, as C#'s `CoverageRegistry` keeps it, the signal processor's
/// its 4 KB IMEM.
pub const WIDTHS: [u32; 2] = [24, 12];
/// The CPU's bitmap, one bit per 24-bit address.
pub const COVERAGE_BYTES: usize = 1 << 21;

#[derive(Clone, Debug)]
pub struct Hooks {
    pub shared: emusen_native::debug::Hooks,
    /// A `jr ra` ran; the pop waits for its delay slot, as C#'s `_returnAfterSlot`.
    pub return_after_slot: bool,
    /// The frame an observed loop is inside, so a stop the host resumes from does not start the frame's clock again.
    pub frame_open: bool,
    pub frame_start: i64,
    pub frame_fields: i64,
    /// Detail word returned by debug_run_frame on raster halts.
    pub stop_detail: u64,
    /// Trace processor bitmask (bit 0 = CPU, bit 1 = RSP).
    pub trace_mask: u32,
    /// Trace config flags (EMUSEN_TRACE_CFG_*).
    pub trace_flags: u32,
    /// Buffered instruction trace records.
    pub trace_log: VecDeque<TraceRecord>,
    /// Per-step trace memory flags recorded while executing one instruction.
    pub step_mem_flags: u32,
    pub step_mem_addr: u64,
    pub step_mem_value: u64,
    pub step_mem_space: u8,
    /// Per-step trace control-transfer flags recorded while executing one instruction.
    pub step_ctrl_flags: u32,
    /// Armed hardware event categories (EMUSEN_HW_EVENT_*).
    pub event_categories: u32,
    /// Armed raster halt scanline (raster::NONE or raster::ANY or >= 0).
    pub stop_scanline: i32,
    /// Armed raster halt dot (raster::NONE or >= 0).
    pub stop_dot: i32,
    /// Last (frame, scanline, dot) target fired, preventing duplicate halts on resume.
    pub last_raster_hit: Option<(u64, i32, i32)>,
    /// Completed previous frame's hardware events.
    pub events_last: Vec<HwEvent>,
    /// In-progress current frame's hardware events.
    pub events_current: Vec<HwEvent>,
    /// Per-space CDL arm state.
    pub cdl_armed: [bool; CDL_SPACES],
    /// True when any CDL space is armed.
    pub cdl_any: bool,
    /// Per-space 8-bit CDL bitmaps.
    pub cdl_maps: [Vec<u8>; CDL_SPACES],
    /// Pending CDL target bits (JUMP_TARGET / SUB_ENTRY) applied to the next fetched instruction.
    pub pending_target_cdl: u8,
}

impl Default for Hooks {
    fn default() -> Self {
        Hooks {
            shared: emusen_native::debug::Hooks::new(&WIDTHS),
            return_after_slot: false,
            frame_open: false,
            frame_start: 0,
            frame_fields: 0,
            stop_detail: 0,
            trace_mask: 0,
            trace_flags: 0,
            trace_log: VecDeque::new(),
            step_mem_flags: 0,
            step_mem_addr: 0,
            step_mem_value: 0,
            step_mem_space: 0xFF,
            step_ctrl_flags: 0,
            event_categories: 0,
            stop_scanline: raster::NONE,
            stop_dot: raster::NONE,
            last_raster_hit: None,
            events_last: Vec::new(),
            events_current: Vec::new(),
            cdl_armed: [false; CDL_SPACES],
            cdl_any: false,
            cdl_maps: std::array::from_fn(|_| Vec::new()),
            pending_target_cdl: 0,
        }
    }
}

impl Deref for Hooks {
    type Target = emusen_native::debug::Hooks;
    fn deref(&self) -> &Self::Target {
        &self.shared
    }
}

impl DerefMut for Hooks {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.shared
    }
}

impl Hooks {
    /// The CPU's flags set at once, the depths and the signal processor's coverage left as they stand.
    pub fn configure(&mut self, calls: bool, writes: bool, interrupts: bool, each: bool, coverage: bool, profiling: bool) {
        let bit = |on: bool, b: u32| if on { b } else { 0 };
        let rsp = self.shared.coverage.get(1).is_some_and(Option::is_some);
        let flags = bit(calls, flag::CALLS)
            | bit(writes, flag::WRITES)
            | bit(interrupts, flag::INTERRUPTS)
            | bit(each, flag::EACH)
            | bit(profiling, flag::PROFILING)
            | bit(coverage, 1 << flag::COVERAGE)
            | bit(rsp, 1 << (flag::COVERAGE + 1));
        let (target, guard) = (self.depth_target, self.depth_guard);
        self.shared.configure(flags, target, guard);
        self.settle_flags();
    }

    /// A return still waiting for its slot is dropped once calls are no longer tracked, so it cannot pop a frame later.
    pub fn settle_flags(&mut self) {
        if !self.shared.calls {
            self.return_after_slot = false;
        }
    }

    /// `CallObserver`: pushed as the call executes, so its delay slot is already a frame deeper.
    #[inline(never)]
    pub fn note_call(&mut self, source: u64, target: u64) {
        self.shared.note_call(source as u32, target as u32, kind::CALL);
    }

    /// What the observed loop records before each instruction: the coverage bit and the profiler's count.
    #[inline(always)]
    pub fn record(&mut self, pc: u64) {
        self.shared.record(pc as u32);
    }

    /// Why the loop should stop before the instruction at `pc`, every reason that holds; the one-shot reasons are consumed.
    #[inline(always)]
    pub fn stop_before(&mut self, pc: u64) -> u32 {
        let mut why = self.shared.stop_before(pc as u32);
        if self.trace_mask != 0 && self.trace_log.len() >= self.shared.capacity {
            why |= stop::RING;
        }
        why
    }

    /// Clears transient mid-frame hook state after loading a save state and resizes RDRAM CDL if needed.
    pub fn clear_transient_on_load(&mut self, rdram_bytes: usize) {
        self.frame_open = false;
        self.return_after_slot = false;
        self.last_raster_hit = None;
        self.pending_target_cdl = 0;
        self.events_current.clear();
        self.shared.data_pending = false;
        self.shared.interrupt_taken = false;
        let idx = crate::ffi::space::RDRAM as usize;
        if !self.cdl_maps[idx].is_empty() && self.cdl_maps[idx].len() != rdram_bytes {
            self.cdl_maps[idx].resize(rdram_bytes, 0);
        }
    }

    /// Resets per-instruction trace staging fields before one hooked CPU step.
    #[inline(always)]
    pub fn begin_step_trace(&mut self) {
        self.step_mem_flags = 0;
        self.step_mem_addr = 0;
        self.step_mem_value = 0;
        self.step_mem_space = 0xFF;
        self.step_ctrl_flags = 0;
    }

    /// Records a memory access for the active instruction's trace record.
    #[inline(always)]
    pub fn note_trace_mem(&mut self, write: bool, size: u32, addr: u64, value: u64, space: u8) {
        let rw = if write { trace_rec::MEM_WRITE } else { trace_rec::MEM_READ };
        let w = match size {
            2 => trace_rec::MEM_16,
            4 => trace_rec::MEM_32,
            8 => trace_rec::MEM_64,
            _ => 0,
        };
        self.step_mem_flags = rw | w;
        self.step_mem_addr = addr;
        self.step_mem_value = value;
        self.step_mem_space = space;
    }

    /// Appends a hardware event to the current frame buffer if its category is armed.
    #[inline(never)]
    pub fn push_hw_event(&mut self, category: u32, scanline: i32, dot: i32, address: u32, value: u32, pc: u32, processor: u8, channel: u8, width: u8) {
        if self.event_categories & category == 0 || self.events_current.len() >= MAX_HW_EVENTS {
            return;
        }
        self.events_current.push(HwEvent {
            size: std::mem::size_of::<HwEvent>() as u32,
            category,
            scanline,
            dot,
            address,
            value,
            pc,
            processor,
            channel,
            width,
            flags: 0,
        });
    }

    /// Moves current-frame hardware events into the completed last-frame snapshot.
    pub fn swap_events_frame(&mut self) {
        if self.event_categories != 0 || !self.events_current.is_empty() {
            std::mem::swap(&mut self.events_last, &mut self.events_current);
            self.events_current.clear();
        }
    }

    /// Marks `len` bytes at `offset` in `space`'s CDL bitmap with `bits` if armed.
    #[inline(always)]
    pub fn mark_cdl(&mut self, space: usize, offset: usize, len: usize, bits: u8) {
        if space < CDL_SPACES && self.cdl_armed[space] {
            let map = &mut self.cdl_maps[space];
            let end = offset.saturating_add(len).min(map.len());
            for b in &mut map[offset.min(end)..end] {
                *b |= bits;
            }
        }
    }

    /// Marks a 4-byte fetched instruction in `space`'s CDL bitmap.
    #[inline(always)]
    pub fn mark_cdl_exec(&mut self, space: usize, offset: usize) {
        if space < CDL_SPACES && self.cdl_armed[space] {
            let map = &mut self.cdl_maps[space];
            if offset < map.len() {
                map[offset] |= cdl::EXEC_OPCODE as u8;
            }
            for i in 1..4 {
                if offset + i < map.len() {
                    map[offset + i] |= cdl::EXEC_OPERAND as u8;
                }
            }
        }
    }

    /// Checks whether moving from `prev` to `cur` reached the armed raster target without re-triggering.
    pub fn check_raster_stop(&mut self, prev: &emusen_native::core::RasterPos, cur: &emusen_native::core::RasterPos) -> u32 {
        let target_sl = self.stop_scanline;
        if target_sl == raster::NONE {
            return stop::FRAME;
        }
        let target_dot = self.stop_dot;
        if target_dot >= 0 && (target_dot as u32) >= cur.dots_per_scanline {
            return stop::FRAME;
        }
        if target_sl >= 0 && (target_sl as u32) >= cur.total_scanlines {
            return stop::FRAME;
        }
        let same_frame = prev.frame == cur.frame;
        let hit = if target_sl == raster::ANY && target_dot >= 0 {
            let lines_elapsed = if same_frame {
                cur.scanline as i64 - prev.scanline as i64
            } else {
                (prev.total_scanlines as i64 - prev.scanline as i64) + cur.scanline as i64
            };
            let crossed = match lines_elapsed {
                0 => prev.dot < target_dot && cur.dot >= target_dot,
                1 => prev.dot < target_dot || cur.dot >= target_dot,
                n => n > 1,
            };
            let key = if lines_elapsed == 1 && prev.dot < target_dot && cur.dot < target_dot {
                (prev.frame, prev.scanline, target_dot)
            } else {
                (cur.frame, cur.scanline, target_dot)
            };
            crossed.then_some((stop::DOT, key))
        } else if target_sl >= 0 && (target_dot == raster::NONE || target_dot >= 0) {
            let stride = prev.dots_per_scanline.max(cur.dots_per_scanline).max(1) as i64;
            let eff_dot = if target_dot == raster::NONE { 0 } else { target_dot as i64 };
            let target = target_sl as i64 * stride + eff_dot;
            let before = prev.scanline as i64 * stride + prev.dot as i64;
            let after = cur.scanline as i64 * stride + cur.dot as i64;
            let wrap_end = prev.total_scanlines as i64 * stride;
            let on_prev = !same_frame && before < target && target < wrap_end;
            let crossed = if same_frame { before < target && after >= target } else { on_prev || after >= target };
            let reason = if target_dot == raster::NONE { stop::SCANLINE } else { stop::SCANLINE | stop::DOT };
            let key = (if on_prev { prev.frame } else { cur.frame }, target_sl, target_dot);
            crossed.then_some((reason, key))
        } else {
            None
        };
        if let Some((reason, key)) = hit
            && self.last_raster_hit != Some(key)
        {
            self.last_raster_hit = Some(key);
            return reason;
        }
        stop::FRAME
    }

    /// `Breakpoint.Covers` on the address as C# holds it, a signed 32-bit integer.
    pub fn covers(&self, pc: u64) -> bool {
        self.shared.covers(pc as u32)
    }

    /// One byte of a store, as `IWriteObserver.OnWrite` would receive it: logged where a watch or a data breakpoint covers it.
    #[inline(never)]
    pub fn note_write(&mut self, space: u32, address: u32, value: u8, pc: u64) {
        self.shared.note_write(space, address, value, pc as u32);
    }

    /// The CPU's coverage bitmap while it is armed.
    pub fn coverage_bits(&mut self) -> Option<&mut [u8]> {
        self.shared.coverage.first_mut().and_then(Option::as_mut).map(|c| &mut c.bits[..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_return_with_nothing_open_is_counted_and_the_depth_never_goes_negative() {
        let mut h = Hooks::default();
        h.configure(true, false, false, false, false, false);
        h.note_return();
        assert_eq!((h.depth(), h.unmatched_returns), (0, 1));
        h.note_call(0x10, 0x20);
        h.note_return();
        assert_eq!((h.depth(), h.unmatched_returns), (0, 1));
        assert_eq!(h.calls_log.len(), 3);
    }

    #[test]
    fn the_stack_stops_growing_at_the_cap_and_its_returns_still_pop() {
        let mut h = Hooks::default();
        h.configure(true, false, false, false, false, false);
        for i in 0..MAX_DEPTH as u64 + 3 {
            h.note_call(i, i);
        }
        assert_eq!(h.depth(), MAX_DEPTH);
        h.note_return();
        assert_eq!(h.depth(), MAX_DEPTH - 1);
    }

    #[test]
    fn a_breakpoint_range_compares_as_the_signed_int_the_registry_keeps() {
        let mut h = Hooks::default();
        h.breakpoints.push((0xA400_0040u32 as i32, 0xA400_0048u32 as i32));
        assert!(h.covers(0xFFFF_FFFF_A400_0044));
        assert!(!h.covers(0xFFFF_FFFF_A400_004C));
        assert!(!h.covers(0x0000_0044));
    }

    #[test]
    fn the_profile_charges_each_run_to_the_routine_open_while_it_ran() {
        let mut h = Hooks::default();
        h.configure(true, false, false, false, false, true);
        h.record(0);
        h.record(0);
        h.note_call(0x100, 0x200);
        h.record(0);
        h.note_return();
        h.record(0);
        h.flush();
        assert_eq!(h.profile, [(0, 3), (0x200, 1)]);
    }

    #[test]
    fn a_stop_consumes_its_one_shot_reasons_and_reports_every_reason_at_once() {
        let mut h = Hooks::default();
        h.configure(true, false, false, true, false, false);
        h.data_pending = true;
        h.interrupt_taken = true;
        assert_eq!(h.stop_before(0), stop::EACH | stop::DATA | stop::INTERRUPT);
        assert_eq!(h.stop_before(0), stop::EACH);
        h.each = false;
        h.depth_target = 0;
        assert_eq!(h.stop_before(0), stop::DEPTH);
        h.note_call(1, 2);
        assert_eq!(h.stop_before(0), stop::FRAME);
    }

    #[test]
    fn a_write_is_logged_where_a_range_covers_it_and_only_a_break_range_stops() {
        let mut h = Hooks::default();
        h.watch_ranges.push(Range { space: 0, start: 0x10, end: 0x13 });
        h.break_ranges.push(Range { space: 1, start: 0x20, end: 0x20 });
        h.note_write(0, 0x13, 7, 0xA400_0040);
        assert_eq!(h.writes_log.len(), 1);
        assert!(!h.data_pending);
        h.note_write(0, 0x14, 7, 0);
        assert_eq!(h.writes_log.len(), 1);
        h.note_write(1, 0x20, 9, 0);
        assert_eq!(h.writes_log.len(), 2);
        assert!(h.data_pending);
        assert_eq!(h.writes_log[0], Write { space: 0, address: 0x13, value: 7, pc: 0xA400_0040 });
    }

    #[test]
    fn configure_keeps_the_signal_processor_s_coverage_and_drops_a_waiting_return_with_calls_off() {
        let mut h = Hooks::default();
        h.shared.configure(1 << (flag::COVERAGE + 1), i32::MIN, -1);
        h.configure(true, false, false, false, true, false);
        assert!(h.coverage[1].is_some() && h.coverage_bits().is_some_and(|b| b.len() == COVERAGE_BYTES));
        h.return_after_slot = true;
        h.configure(false, false, false, false, false, false);
        assert!(!h.return_after_slot && h.coverage[0].is_none() && h.coverage[1].is_some());
    }
}
