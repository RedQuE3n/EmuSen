//! 2C02/2C07 dot-by-dot PPU frame timing, VRAM bus fetch schedule, and scroll register updates.

use super::{Ppu, VISIBLE_SCANLINES};
use crate::debug::DebugState;
use crate::memory::Board;

pub const LAST_DOT: i32 = 340;

impl Ppu {
    #[inline(always)]
    pub fn step(&mut self, dots: i32, board: &mut Board) {
        for _ in 0..dots {
            self.step_dot::<false>(board, None);
        }
    }

    #[inline(never)]
    pub fn step_observed(&mut self, dots: i32, board: &mut Board, debug: &mut DebugState) {
        for _ in 0..dots {
            self.step_dot::<true>(board, Some(debug));
        }
    }

    #[inline(always)]
    fn step_dot<const OBSERVED: bool>(&mut self, board: &mut Board, mut debug: Option<&mut DebugState>) {
        self.ppu_clock = self.ppu_clock.wrapping_add(1);
        if self.cycle >= LAST_DOT {
            self.advance_scanline();
            if OBSERVED {
                if let Some(d) = debug.as_deref_mut() {
                    d.check_raster_dot(self.scanline, self.cycle);
                }
            }
            return;
        }
        self.cycle += 1;
        if OBSERVED {
            if let Some(d) = debug.as_deref_mut() {
                d.check_raster_dot(self.scanline, self.cycle);
            }
        }
        if self.scanline < VISIBLE_SCANLINES {
            self.visible_scanline_dot::<OBSERVED>(board, debug);
        } else if self.scanline == self.timing.vblank_scanline {
            if self.cycle == 1 {
                if !self.suppress_v_blank {
                    self.status |= 0x80;
                }
                self.suppress_v_blank = false;
            }
        } else if self.scanline == self.timing.pre_render_scanline {
            self.pre_render_scanline_dot(board);
        }
    }

    fn advance_scanline(&mut self) {
        self.cycle = 0;
        self.scanline = self.scanline.wrapping_add(1);
        if self.scanline > self.timing.pre_render_scanline {
            self.scanline = 0;
            self.frame_count = self.frame_count.wrapping_add(1);
            self.frame_complete = true;
            self.decay_open_bus();
        }
    }

    #[inline(always)]
    fn visible_scanline_dot<const OBSERVED: bool>(&mut self, board: &mut Board, debug: Option<&mut DebugState>) {
        self.drive_bus_fetch(board);
        if self.cycle <= 256 && (self.status & 0x40) == 0 {
            let pixel_x = self.cycle - 1;
            let sprite0_x = self.oam[3] as i32;
            if pixel_x >= sprite0_x && pixel_x < sprite0_x + 8 {
                self.detect_sprite0_hit(board);
            }
        }
        match self.cycle {
            256 => {
                self.render_scanline::<OBSERVED>(self.scanline, board, debug);
                if self.rendering_enabled() {
                    self.increment_y();
                }
            }
            257 => {
                if self.rendering_enabled() {
                    self.copy_horizontal();
                }
                self.render_v = self.v;
            }
            _ => {}
        }
    }

    fn pre_render_scanline_dot(&mut self, board: &mut Board) {
        if self.cycle == 1 {
            self.status &= !0xE0;
        }
        self.drive_bus_fetch(board);
        match self.cycle {
            256 if self.rendering_enabled() => self.increment_y(),
            257 => {
                if self.rendering_enabled() {
                    self.copy_horizontal();
                }
                self.render_v = self.v;
            }
            280..=304 if self.rendering_enabled() => {
                self.copy_vertical();
                self.render_v = self.v;
            }
            338 => {
                *self.skip_last_dot = self.timing.skips_odd_dot && self.rendering_enabled() && (self.frame_count & 1) != 0;
            }
            339 if *self.skip_last_dot => {
                self.cycle = LAST_DOT;
            }
            _ => {}
        }
    }

    /// Drives the 2C02 pattern/nametable fetch sequence on the PPU address bus so A12-sensitive mappers observe hardware edges.
    #[inline(always)]
    fn drive_bus_fetch(&mut self, board: &mut Board) {
        if !self.rendering_enabled() {
            return;
        }
        match self.cycle {
            1..=256 | 321..=336 => self.drive_bg_tile_fetch(board),
            257..=320 => {
                self.drive_sprite_tile_fetch(board);
                self.oam_address = 0;
            }
            337 | 339 => self.set_bus_address(nametable_addr(self.v), board),
            _ => {}
        }
    }

    #[inline(always)]
    fn drive_bg_tile_fetch(&mut self, board: &mut Board) {
        let v = self.v;
        match self.cycle & 0x07 {
            1 => self.set_bus_address(nametable_addr(v), board),
            3 => self.set_bus_address(attribute_addr(v), board),
            5 | 7 => self.set_bus_address((self.background_pattern_base() as u16) | ((v >> 12) & 0x07), board),
            0 => {
                let mut next = v;
                increment_coarse_x(&mut next);
                self.v = next;
            }
            _ => {}
        }
    }

    #[inline(always)]
    fn drive_sprite_tile_fetch(&mut self, board: &mut Board) {
        let v = self.v;
        match (self.cycle - 257) & 0x07 {
            0 => self.set_bus_address(nametable_addr(v), board),
            2 => self.set_bus_address(attribute_addr(v), board),
            4 | 6 => {
                let base = self.sprite_pattern_base_for_line();
                self.set_bus_address((base | 0x08) as u16, board);
            }
            _ => {}
        }
    }

    /// In 8x16 sprite mode each tile's LSB chooses the pattern table and empty sprite slots fetch tile $FF ($1000).
    fn sprite_pattern_base_for_line(&self) -> i32 {
        if !self.sprites_are_8x16() {
            return self.sprite_pattern_base();
        }
        let count = *self.sprite_count as usize;
        if count < 8 {
            return 0x1000;
        }
        let any_upper = self.sprite_indices[..count]
            .iter()
            .any(|&idx| (self.oam[(idx * 4 + 1) as usize] & 0x01) != 0);
        if any_upper { 0x1000 } else { 0 }
    }

    #[inline(always)]
    pub(super) fn set_bus_address(&mut self, address: u16, board: &mut Board) {
        self.bus_address = address;
        board.mapper.on_ppu_address(address, self.ppu_clock);
    }
}

#[inline(always)]
fn nametable_addr(v: u16) -> u16 {
    0x2000 | (v & 0x0FFF)
}

#[inline(always)]
fn attribute_addr(v: u16) -> u16 {
    0x23C0 | (v & 0x0C00) | ((v >> 4) & 0x38) | ((v >> 2) & 0x07)
}

#[inline(always)]
pub(super) fn increment_coarse_x(v: &mut u16) {
    if (*v & 0x001F) == 0x001F {
        *v = (*v & !0x001F) ^ 0x0400;
    } else {
        *v = v.wrapping_add(1);
    }
}
