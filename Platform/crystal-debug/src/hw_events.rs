//! Hardware event logging, raster beam position, raster halt targets, and RGBA raster canvas rendering.

use emusen_core_host::Machine;
use emusen_native::core::caps;
use emusen_native::core::sys::{HwEvent, RasterPos};
use emusen_native::debug::{hw_event, raster};

/// Snapshot of hardware event arming state and current raster coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HwEventsStatus {
    pub supported: bool,
    pub armed: bool,
    pub categories: u32,
    pub stop_scanline: i32,
    pub stop_dot: i32,
    pub raster: RasterPos,
}

/// Non-destructive hardware event snapshot for a frame buffer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HwEventsSnapshot {
    pub which: u32,
    pub raster: RasterPos,
    pub events: Vec<HwEvent>,
}

/// Manages `DEBUG_EVENTS` category arming, raster halt targets, snapshots, and RGBA canvas rendering.
pub struct HwEventsTracker {
    categories: u32,
    stop_scanline: i32,
    stop_dot: i32,
}

impl Default for HwEventsTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl HwEventsTracker {
    pub fn new() -> Self {
        Self { categories: 0, stop_scanline: raster::NONE, stop_dot: raster::NONE }
    }

    pub fn is_armed(&self) -> bool {
        self.categories != 0 || self.stop_scanline != raster::NONE || self.stop_dot != raster::NONE
    }

    pub fn categories(&self) -> u32 {
        self.categories
    }

    pub fn stop_scanline(&self) -> i32 {
        self.stop_scanline
    }

    pub fn stop_dot(&self) -> i32 {
        self.stop_dot
    }

    /// Arms or updates hardware event logging categories while preserving any pending raster stop.
    pub fn arm(&mut self, machine: &mut Machine, categories: u32) -> Result<(), (i32, String)> {
        if !machine.library().claims(caps::DEBUG_EVENTS) {
            return Err((-1103, "This core does not support hardware event logging.".to_string()));
        }
        machine
            .debug_set_events(categories, self.stop_scanline, self.stop_dot)
            .map_err(|code| (code, machine.words(i64::from(code))))?;
        self.categories = categories;
        Ok(())
    }

    /// Disarms hardware event categories while preserving any pending raster stop.
    pub fn disarm(&mut self, machine: &mut Machine) -> Result<(), (i32, String)> {
        self.categories = 0;
        if machine.library().claims(caps::DEBUG_EVENTS) {
            machine
                .debug_set_events(0, self.stop_scanline, self.stop_dot)
                .map_err(|code| (code, machine.words(i64::from(code))))?;
        }
        Ok(())
    }

    /// Arms a one-shot hardware raster stop target (`scanline`, `dot`) on `DEBUG_EVENTS` cores.
    pub fn arm_raster_stop(&mut self, machine: &mut Machine, scanline: i32, dot: i32) -> Result<(), (i32, String)> {
        if !machine.library().claims(caps::DEBUG_EVENTS) {
            return Err((-1103, "This core does not support hardware raster stepping.".to_string()));
        }
        machine
            .debug_set_events(self.categories, scanline, dot)
            .map_err(|code| (code, machine.words(i64::from(code))))?;
        self.stop_scanline = scanline;
        self.stop_dot = dot;
        Ok(())
    }

    /// Clears any one-shot raster stop target after a raster halt completes or run resumes.
    pub fn clear_raster_stop(&mut self, machine: &mut Machine) {
        if self.stop_scanline == raster::NONE && self.stop_dot == raster::NONE {
            return;
        }
        self.stop_scanline = raster::NONE;
        self.stop_dot = raster::NONE;
        if machine.library().claims(caps::DEBUG_EVENTS) {
            let _ = machine.debug_set_events(self.categories, raster::NONE, raster::NONE);
        }
    }

    /// Re-pushes active event categories and raster targets to the core.
    pub fn sync_to_machine(&self, machine: &mut Machine) {
        if self.is_armed() && machine.library().claims(caps::DEBUG_EVENTS) {
            let _ = machine.debug_set_events(self.categories, self.stop_scanline, self.stop_dot);
        }
    }

    /// Returns arming status and current raster beam position.
    pub fn status(&self, machine: &Machine) -> HwEventsStatus {
        let supported = machine.library().claims(caps::DEBUG_EVENTS);
        let raster = if supported { machine.debug_raster().unwrap_or_default() } else { RasterPos::default() };
        HwEventsStatus {
            supported,
            armed: self.categories != 0,
            categories: self.categories,
            stop_scanline: self.stop_scanline,
            stop_dot: self.stop_dot,
            raster,
        }
    }

    /// Reads a non-destructive snapshot of events from `which` (0 = last frame, 1 = current frame).
    pub fn snapshot(&self, machine: &Machine, which: u32, categories_filter: Option<u32>, limit: Option<usize>) -> Result<HwEventsSnapshot, (i32, String)> {
        if !machine.library().claims(caps::DEBUG_EVENTS) {
            return Err((-1103, "This core does not support hardware event logging.".to_string()));
        }
        let raster = machine.debug_raster().map_err(|c| (c, machine.words(i64::from(c))))?;
        let total = machine.debug_events_count(which).map_err(|c| (c, machine.words(i64::from(c))))?;
        let mut raw = vec![HwEvent::default(); total];
        if total > 0 {
            let got = machine.debug_events(which, &mut raw).map_err(|c| (c, machine.words(i64::from(c))))?;
            raw.truncate(got.min(total));
        }
        let mut events: Vec<HwEvent> = raw
            .into_iter()
            .filter(|e| categories_filter.is_none_or(|mask| (e.category & mask) != 0))
            .collect();
        if let Some(lim) = limit {
            events.truncate(lim);
        }
        Ok(HwEventsSnapshot { which, raster, events })
    }
}

/// Returns the human-readable category label for a single `EMUSEN_HW_EVENT_*` bit.
pub fn category_name(bit: u32) -> &'static str {
    match bit {
        hw_event::PPU_WRITE => "ppu_write",
        hw_event::PPU_READ => "ppu_read",
        hw_event::VRAM_WRITE => "vram_write",
        hw_event::PALETTE_WRITE => "palette_write",
        hw_event::OAM_WRITE => "oam_write",
        hw_event::DMA => "dma",
        hw_event::IRQ => "irq",
        hw_event::NMI => "nmi",
        hw_event::APU => "apu",
        hw_event::MAPPER => "mapper",
        hw_event::GPU_CMD => "gpu_cmd",
        hw_event::COPROCESSOR => "coprocessor",
        _ => "unknown",
    }
}

/// Returns the RGBA8888 marker color for a hardware event category bit.
pub fn category_color(bit: u32) -> [u8; 4] {
    match bit {
        hw_event::PPU_WRITE => [245, 179, 66, 255],
        hw_event::PPU_READ => [78, 205, 196, 255],
        hw_event::VRAM_WRITE => [80, 220, 120, 255],
        hw_event::PALETTE_WRITE => [235, 95, 225, 255],
        hw_event::OAM_WRITE => [175, 115, 255, 255],
        hw_event::DMA => [85, 165, 255, 255],
        hw_event::IRQ => [255, 95, 85, 255],
        hw_event::NMI => [255, 45, 45, 255],
        hw_event::APU => [65, 195, 165, 255],
        hw_event::MAPPER => [255, 140, 60, 255],
        hw_event::GPU_CMD => [165, 235, 70, 255],
        hw_event::COPROCESSOR => [250, 230, 80, 255],
        _ => [220, 220, 220, 255],
    }
}

/// Renders an RGBA8888 raster event canvas with optional dimmed framebuffer backdrop and beam crosshair.
pub fn render_canvas(raster: &RasterPos, events: &[HwEvent], backdrop: Option<(&[u8], usize, usize)>) -> (Vec<u8>, i32, i32) {
    let w = (if raster.dots_per_scanline > 0 { raster.dots_per_scanline } else { 341 }).clamp(1, 1024) as usize;
    let h = (if raster.total_scanlines > 0 { raster.total_scanlines } else { 262 }).clamp(1, 1024) as usize;
    let mut rgba = vec![0u8; w * h * 4];

    for y in 0..h {
        let is_vblank_band = y >= (h * 9 / 10);
        for x in 0..w {
            let is_hblank_band = x >= (w * 3 / 4);
            let grid = (x % 32 == 0) || (y % 16 == 0);
            let base = if is_vblank_band || is_hblank_band {
                if grid { [30, 32, 42, 255] } else { [20, 22, 30, 255] }
            } else if grid {
                [38, 42, 54, 255]
            } else {
                [28, 31, 40, 255]
            };
            let o = (y * w + x) * 4;
            rgba[o..o + 4].copy_from_slice(&base);
        }
    }

    if let Some((fb, fw, fh)) = backdrop {
        if fw > 0 && fh > 0 && fb.len() >= fw * fh * 4 {
            let max_y = fh.min(h);
            let max_x = fw.min(w);
            for y in 0..max_y {
                for x in 0..max_x {
                    let src = (y * fw + x) * 4;
                    let dst = (y * w + x) * 4;
                    rgba[dst] = fb[src] / 2;
                    rgba[dst + 1] = fb[src + 1] / 2;
                    rgba[dst + 2] = fb[src + 2] / 2;
                    rgba[dst + 3] = 255;
                }
            }
        }
    }

    if raster.scanline >= 0 && (raster.scanline as usize) < h {
        let sy = raster.scanline as usize;
        for x in 0..w {
            let o = (sy * w + x) * 4;
            rgba[o] = rgba[o].saturating_add(70);
            rgba[o + 1] = rgba[o + 1].saturating_add(70);
            rgba[o + 2] = rgba[o + 2].saturating_add(30);
        }
    }
    if raster.dot >= 0 && (raster.dot as usize) < w {
        let sx = raster.dot as usize;
        for y in 0..h {
            let o = (y * w + sx) * 4;
            rgba[o] = rgba[o].saturating_add(70);
            rgba[o + 1] = rgba[o + 1].saturating_add(70);
            rgba[o + 2] = rgba[o + 2].saturating_add(30);
        }
    }

    for ev in events {
        if ev.scanline < 0 || ev.dot < 0 {
            continue;
        }
        let cx = ev.dot as isize;
        let cy = ev.scanline as isize;
        let color = category_color(ev.category);
        for dy in -1..=1isize {
            for dx in -1..=1isize {
                let px = cx + dx;
                let py = cy + dy;
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let o = (py as usize * w + px as usize) * 4;
                    rgba[o..o + 4].copy_from_slice(&color);
                }
            }
        }
    }

    (rgba, w as i32, h as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_renders_backdrop_crosshair_and_event_markers() {
        let raster = RasterPos {
            size: 32,
            flags: raster::DISPLAY_ENABLED,
            frame: 5,
            scanline: 10,
            dot: 20,
            total_scanlines: 64,
            dots_per_scanline: 80,
        };
        let ev = HwEvent {
            size: 32,
            category: hw_event::PPU_WRITE,
            scanline: 12,
            dot: 30,
            address: 0x2000,
            value: 0x80,
            pc: 0x8000,
            processor: 0,
            channel: 0xFF,
            width: 1,
            flags: 0,
        };
        let fb = vec![100u8; 32 * 32 * 4];
        let (rgba, w, h) = render_canvas(&raster, &[ev], Some((&fb, 32, 32)));
        assert_eq!((w, h), (80, 64));
        assert_eq!(rgba.len(), 80 * 64 * 4);
        let at_ev = (12 * 80 + 30) * 4;
        assert_eq!(&rgba[at_ev..at_ev + 4], &category_color(hw_event::PPU_WRITE));
        let at_backdrop = (2 * 80 + 2) * 4;
        assert_eq!(&rgba[at_backdrop..at_backdrop + 4], &[50, 50, 50, 255]);
    }
}
