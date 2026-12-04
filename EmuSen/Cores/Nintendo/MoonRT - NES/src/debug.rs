//! Debugger v1.20 state for MoonRT: trace queue, hardware events, raster halt, and 8-bit CDL bitmaps.

use std::collections::VecDeque;

use emusen_native::core::{HwEvent, RasterPos, TraceRecord, status};
use emusen_native::debug::{cdl, cdl_cfg, cdl_write, hw_event, hw_events, raster, stop, trace_cfg};

/// Maximum hardware events retained per frame to bound memory on degenerate loops.
pub const MAX_EVENTS_PER_FRAME: usize = 65_536;

/// CDL space slots mapped to MoonRT space ids: RAM(0), PRGROM(1), PRGRAM(2), CHR(3), CIRAM(4).
pub const CDL_SPACE_COUNT: usize = 5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CdlSlot {
    pub armed: bool,
    pub bits: Vec<u8>,
}

/// Per-instruction scratch collected while an observed 6502 instruction runs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepTrace {
    pub flags: u32,
    pub mem_addr: u64,
    pub mem_value: u64,
    pub mem_space: u8,
}

/// All v1.20 debug configuration and buffers, skipped in save states and preserved across reset/load.
#[derive(Clone, Debug, PartialEq)]
pub struct DebugState {
    pub trace_armed: bool,
    pub trace_flags: u32,
    pub trace_queue: VecDeque<TraceRecord>,
    pub step_trace: StepTrace,
    pub current_pc: u16,

    pub event_categories: u32,
    pub stop_scanline: i32,
    pub stop_dot: i32,
    pub raster_stop_pending: u32,
    pub current_events: Vec<HwEvent>,
    pub last_events: Vec<HwEvent>,

    pub cdl: [CdlSlot; CDL_SPACE_COUNT],
    pub cdl_cpu_armed: bool,
    pub cdl_ppu_armed: bool,
}

impl Default for DebugState {
    fn default() -> Self {
        DebugState {
            trace_armed: false,
            trace_flags: 0,
            trace_queue: VecDeque::new(),
            step_trace: StepTrace { flags: 0, mem_addr: 0, mem_value: 0, mem_space: 0xFF },
            current_pc: 0,
            event_categories: 0,
            stop_scanline: raster::NONE,
            stop_dot: raster::NONE,
            raster_stop_pending: 0,
            current_events: Vec::new(),
            last_events: Vec::new(),
            cdl: std::array::from_fn(|_| CdlSlot::default()),
            cdl_cpu_armed: false,
            cdl_ppu_armed: false,
        }
    }
}

impl DebugState {
    /// Whether the PPU must run its dot-by-dot observed loop (raster halt or PPU CDL armed).
    #[inline(always)]
    pub fn needs_ppu_observed(&self) -> bool {
        self.stop_scanline != raster::NONE || self.cdl_ppu_armed
    }

    #[inline(always)]
    pub fn raster_armed(&self) -> bool {
        self.stop_scanline != raster::NONE
    }

    /// Configures instruction tracing for processor 0.
    pub fn set_trace(&mut self, processor_mask: u32, flags: u32) -> Result<(), i32> {
        if flags & !trace_cfg::ALL != 0 || processor_mask & !1 != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        if flags & trace_cfg::CLEAR != 0 {
            self.trace_queue.clear();
        }
        self.trace_armed = (processor_mask & 1) != 0;
        self.trace_flags = flags & !trace_cfg::CLEAR;
        Ok(())
    }

    pub fn trace_waiting(&self) -> usize {
        self.trace_queue.len()
    }

    pub fn trace_drain(&mut self, out: &mut [TraceRecord]) -> usize {
        let n = out.len().min(self.trace_queue.len());
        for slot in &mut out[..n] {
            if let Some(rec) = self.trace_queue.pop_front() {
                *slot = rec;
            }
        }
        n
    }

    #[inline(always)]
    pub fn begin_step_trace(&mut self, pc: u16) {
        self.current_pc = pc;
        self.step_trace = StepTrace { flags: 0, mem_addr: 0, mem_value: 0, mem_space: 0xFF };
    }

    /// Configures hardware event categories and raster halt targets.
    pub fn set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        if categories & !hw_event::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let valid = match stop_scanline {
            raster::NONE => stop_dot == raster::NONE,
            raster::ANY => stop_dot >= 0,
            s if s >= 0 => stop_dot == raster::NONE || stop_dot >= 0,
            _ => false,
        };
        if !valid {
            return Err(status::NOT_SUPPORTED);
        }
        self.event_categories = categories;
        self.stop_scanline = stop_scanline;
        self.stop_dot = stop_dot;
        self.raster_stop_pending = 0;
        Ok(())
    }

    pub fn events(&self, which: u32) -> Result<&[HwEvent], i32> {
        match which {
            hw_events::LAST_FRAME => Ok(&self.last_events),
            hw_events::CURRENT_FRAME => Ok(&self.current_events),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    /// Appends one hardware event if its category is armed and the frame cap allows.
    #[inline(always)]
    pub fn push_event(&mut self, category: u32, scanline: i32, dot: i32, address: u32, value: u32, pc: u32, processor: u8, channel: u8, width: u8, flags: u8) {
        if self.event_categories & category == 0 || self.current_events.len() >= MAX_EVENTS_PER_FRAME {
            return;
        }
        self.current_events.push(HwEvent {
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
            flags,
        });
    }

    /// Swaps the completed frame's events into `last_events` and clears `current_events`.
    pub fn on_frame_complete(&mut self) {
        if self.event_categories != 0 || !self.current_events.is_empty() {
            std::mem::swap(&mut self.last_events, &mut self.current_events);
            self.current_events.clear();
        }
    }

    /// Checks whether the newly entered PPU `(scanline, dot)` matches the armed raster stop target.
    #[inline(always)]
    pub fn check_raster_dot(&mut self, scanline: i32, dot: i32) {
        if self.stop_scanline == raster::NONE {
            return;
        }
        if self.stop_scanline == raster::ANY {
            if dot == self.stop_dot {
                self.raster_stop_pending |= stop::DOT;
            }
        } else if scanline == self.stop_scanline {
            if self.stop_dot == raster::NONE {
                if dot == 0 {
                    self.raster_stop_pending |= stop::SCANLINE;
                }
            } else if dot == self.stop_dot {
                self.raster_stop_pending |= stop::SCANLINE | stop::DOT;
            }
        }
    }

    /// Builds a `RasterPos` snapshot from current PPU and model state.
    pub fn raster_pos(frame: u64, scanline: i32, dot: i32, total_scanlines: u32, vblank_line: i32, pre_render_line: i32, rendering: bool) -> RasterPos {
        let mut flags = 0u32;
        if (scanline > vblank_line && scanline < pre_render_line) || (scanline == vblank_line && dot >= 1) {
            flags |= raster::VBLANK;
        }
        if dot == 0 || dot >= 257 {
            flags |= raster::HBLANK;
        }
        if rendering {
            flags |= raster::DISPLAY_ENABLED;
        }
        RasterPos {
            size: std::mem::size_of::<RasterPos>() as u32,
            flags,
            frame,
            scanline,
            dot,
            total_scanlines,
            dots_per_scanline: 341,
        }
    }

    fn refresh_cdl_flags(&mut self) {
        self.cdl_cpu_armed = self.cdl[0].armed || self.cdl[1].armed || self.cdl[2].armed;
        self.cdl_ppu_armed = self.cdl[3].armed || self.cdl[4].armed;
    }

    /// Configures 8-bit CDL tracking for a supported space with known byte size.
    pub fn set_cdl(&mut self, space: u32, size: usize, flags: u32) -> Result<(), i32> {
        if flags & !cdl_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let slot = self.cdl.get_mut(space as usize).ok_or(status::NOT_SUPPORTED)?;
        if size == 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let arm = flags & cdl_cfg::ARM != 0;
        let clear = flags & cdl_cfg::CLEAR != 0;
        if arm && slot.bits.len() != size {
            slot.bits.resize(size, 0);
        }
        if clear {
            slot.bits.fill(0);
        }
        slot.armed = arm;
        self.refresh_cdl_flags();
        Ok(())
    }

    pub fn cdl_read(&self, space: u32, size: usize) -> Result<&[u8], i32> {
        if size == 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let slot = self.cdl.get(space as usize).ok_or(status::NOT_SUPPORTED)?;
        Ok(&slot.bits)
    }

    pub fn cdl_write(&mut self, space: u32, size: usize, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        if mode > cdl_write::OR || size == 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let slot = self.cdl.get_mut(space as usize).ok_or(status::NOT_SUPPORTED)?;
        if slot.bits.len() != size {
            slot.bits.resize(size, 0);
        }
        let start = address as usize;
        if start >= slot.bits.len() || data.is_empty() {
            return Ok(0);
        }
        let n = data.len().min(slot.bits.len() - start);
        if mode == cdl_write::SET {
            slot.bits[start..start + n].copy_from_slice(&data[..n]);
        } else {
            for (dst, &src) in slot.bits[start..start + n].iter_mut().zip(&data[..n]) {
                *dst |= src;
            }
        }
        Ok(n)
    }

    /// Marks `bits` at `offset` in `space` if that space is CDL-armed.
    #[inline(always)]
    pub fn mark_cdl(&mut self, space: u32, offset: usize, bits: u8) {
        if let Some(slot) = self.cdl.get_mut(space as usize) {
            if slot.armed {
                if let Some(byte) = slot.bits.get_mut(offset) {
                    *byte |= bits;
                }
            }
        }
    }

    #[inline(always)]
    pub fn mark_ppu_drawn(&mut self, space: u32, offset: usize) {
        self.mark_cdl(space, offset, cdl::DRAWN_PPU as u8);
    }
}
