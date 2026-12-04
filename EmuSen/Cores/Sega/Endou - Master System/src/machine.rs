//! The machine (Endou_Native.md §9.6, §10, §11, §12): Beryl's Z80 on the bus, run a frame of the master clock at a time,
//! the Pause button's edge on NMI at the frame's start, the VDP's picture in the console's colours or on the Game Gear's
//! LCD (`gg`), the PSG's samples queued for the host, and the spaces a host reads.

use std::time::Instant;

use beryl_sms_vdp::Vdp;
use beryl_sn76489::Sn76489;
use beryl_z80::{Step, Z80};
use emusen_native::debug::{Hooks, cdl, kind, raster, run, stop, trace_cfg, trace_rec};
use emusen_native::samples::SampleQueue;

use crate::board::{Board, identify};
use crate::boot::Boot;
use crate::bus::Bus;
use crate::cart::Cartridge;
use crate::gg::{self, Shrink};
use crate::io::PAUSE;
use crate::media::{Console, Market, Media};
use crate::model::Model;
use crate::sound::Sound;
use beryl_sms_colours::{SMS_COLOURS, SMS1_COLOURS, TMS_COLOURS};

/// The Z80's bus, a view numbered 0 as the plan numbers it, so that ids never move (Endou_Plan.md §4.3).
pub const Z80BUS_ID: u32 = 0;
pub const RAM_ID: u32 = 1;
pub const VRAM_ID: u32 = 2;
pub const CRAM_ID: u32 = 3;
pub const ROM_ID: u32 = 4;
pub const CARTRAM_ID: u32 = 5;
pub const BIOS_ID: u32 = 6;

pub const CRAM: usize = 32;

/// The output rate (`sound::RATE`).
pub const AUDIO_RATE: i32 = crate::sound::RATE as i32;

/// Z80 clocks a line, and lines a frame [D: `msvdp.txt` §1; Endou_Plan.md §5.1].
pub const LINE: u64 = 228;
pub const NTSC_LINES: u64 = 262;
pub const PAL_LINES: u64 = 313;

/// A frame as the master clock over 15 makes it: 228 Z80 cycles a line, 262 lines NTSC and 313 PAL, from 53.693175
/// and 53.203424 MHz (Endou_Plan.md §5.1, Endou_Native.md §2.4).
pub const NTSC_FRAME: (u64, u64) = (53_693_175, 15 * LINE * NTSC_LINES);
pub const PAL_FRAME: (u64, u64) = (53_203_424, 15 * LINE * PAL_LINES);

/// Mode 4's picture and the 315-5246's tallest: 256 by 192, at most 256 by 240.
pub const WIDTH: u32 = 256;
pub const HEIGHT: u32 = 192;
pub const MAX_HEIGHT: u32 = 240;

pub struct Machine {
    pub media: Media,
    pub market: Market,
    /// What the console ran before the game: none, the open boot program or the player's BIOS.
    pub boot: Boot,
    /// The CRC-32 of the BIOS's image, 0 for none, which a state is held to.
    pub bios_crc: u32,
    pub cpu: Z80,
    pub bus: Bus,
    pub frames: i64,
    /// The bus clock at which the frame being run ends.
    pub frame_end: u64,
    /// Whether the Pause button was held at the last frame's start, so that a press is one edge.
    pub pause_held: bool,
    /// The last picture in RGBA, `width` by `height` of it in use.
    pub picture: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The Game Gear's LCD in a Master System cartridge's mode; none on another console.
    pub lcd: Option<Box<Shrink>>,
    pub skip: bool,
    pub pads: [u32; 2],
    /// The samples made and not yet drained, the oldest dropped past the host's limit.
    pub audio: SampleQueue,
    /// The debugger's tables and logs (`debug`).
    pub hooks: Hooks,
    /// Non-serialized v1.20 trace, hardware events, and CDL state.
    pub debug: crate::debug::DebugState,
    /// Last frame phase durations in nanoseconds: Run, Picture, Audio.
    pub phases_ns: [i64; 3],
    /// A frame a debugger's stop left open, which the next run goes on with.
    pub debug_open: bool,
}

impl Machine {
    /// A machine for the image, its cartridge the bytes after any copier's header, on the board the image names.
    pub fn new(media: Media, market: Market, model: Model, image: &[u8]) -> Machine {
        let rom = image[media.skipped..].to_vec();
        let board = identify(&rom, media.console);
        Machine::with_board(media, market, model, board, rom)
    }

    /// A machine with no BIOS, the cartridge run from reset.
    pub fn with_board(media: Media, market: Market, model: Model, board: Board, rom: Vec<u8>) -> Machine {
        Machine::with_boot(media, market, model, board, rom, Boot::None, Vec::new())
    }

    /// A machine whose BIOS slot holds `bios`, the open boot program's image or the player's, run from reset; with
    /// `Boot::None`, none.
    pub fn with_boot(media: Media, market: Market, model: Model, board: Board, rom: Vec<u8>, boot: Boot, bios: Vec<u8>) -> Machine {
        let pal = market == Market::Europe && model.has_pal();
        let (num, _) = if pal { PAL_FRAME } else { NTSC_FRAME };
        let sound = Sound::with_fm(Sn76489::new(model.psg()), model.fm(), num, 15);
        let mut vdp = Vdp::new(model.vdp(), pal);
        vdp.gg_mode = model.is_game_gear() && media.gg_mode();
        let (width, height) = if !model.is_game_gear() { (WIDTH, HEIGHT) } else if vdp.gg_mode { (gg::WIDTH, gg::WINDOW_HEIGHT) } else { (gg::WIDTH, gg::PANEL_HEIGHT) };
        let lcd = (model.is_game_gear() && !vdp.gg_mode).then(Box::default);
        let bios = if boot == Boot::None { Vec::new() } else { bios };
        let bios_crc = if bios.is_empty() { 0 } else { crate::board::crc32(&bios) };
        let bus = Bus::with_bios(model, Cartridge::new(board, rom), model.ram(), sound, vdp, bios);
        Machine {
            media,
            market,
            boot,
            bios_crc,
            cpu: Z80::power_on(),
            bus,
            frames: 0,
            frame_end: 0,
            pause_held: false,
            picture: [0, 0, 0, 255].repeat((WIDTH * MAX_HEIGHT) as usize),
            width,
            height,
            lcd,
            skip: false,
            pads: [0; 2],
            audio: SampleQueue::default(),
            hooks: Hooks::new(&[16]),
            debug: crate::debug::DebugState::default(),
            phases_ns: [0; 3],
            debug_open: false,
        }
    }

    pub fn console(&self) -> Console {
        self.media.console
    }

    pub fn model(&self) -> Model {
        self.bus.model
    }

    pub fn pal(&self) -> bool {
        self.bus.vdp.pal
    }

    pub fn frame_rate(&self) -> (u64, u64) {
        if self.pal() { PAL_FRAME } else { NTSC_FRAME }
    }

    /// Z80 clocks a frame: 59,736 NTSC, 71,364 PAL.
    pub fn frame_clocks(&self) -> u64 {
        LINE * if self.pal() { PAL_LINES } else { NTSC_LINES }
    }

    /// Whether the console has CRAM: every one but the SG-1000, whose TMS9918A has none.
    pub fn has_cram(&self) -> bool {
        self.model() != Model::Sg1000
    }

    /// The controller ports: two, the Game Gear's one.
    pub fn ports(&self) -> u32 {
        if self.model().is_game_gear() { 1 } else { 2 }
    }

    /// CRAM's bytes: 32, or the Game Gear's 64 in its own mode.
    pub fn cram_len(&self) -> usize {
        if self.bus.vdp.gg_mode { 2 * CRAM } else { CRAM }
    }

    /// The spaces in id order: (id, name, read-only). An empty cartridge slot has no ROM, a console without a BIOS run no
    /// BIOS.
    pub fn spaces(&self) -> Vec<(u32, &'static str, bool)> {
        let mut s = vec![(RAM_ID, "RAM", false), (VRAM_ID, "VRAM", false)];
        if self.has_cram() {
            s.push((CRAM_ID, "CRAM", false));
        }
        if !self.bus.cart.rom.is_empty() {
            s.push((ROM_ID, "ROM", true));
        }
        if !self.bus.cart.ram.is_empty() {
            s.push((CARTRAM_ID, "CARTRAM", false));
        }
        if !self.bus.bios.is_empty() {
            s.push((BIOS_ID, "BIOS", true));
        }
        s
    }

    pub fn space(&self, id: u32) -> Option<&[u8]> {
        let b = &self.bus;
        Some(match id {
            RAM_ID => &b.ram,
            VRAM_ID => &b.vdp.vram,
            CRAM_ID if self.has_cram() => &b.vdp.cram[..self.cram_len()],
            ROM_ID if !b.cart.rom.is_empty() => &b.cart.rom,
            CARTRAM_ID if !b.cart.ram.is_empty() => &b.cart.ram,
            BIOS_ID if !b.bios.is_empty() => &b.bios,
            _ => return None,
        })
    }

    /// A writable space; the ROM is none.
    pub fn space_mut(&mut self, id: u32) -> Option<&mut [u8]> {
        let (sms, cram) = (self.has_cram(), self.cram_len());
        let b = &mut self.bus;
        Some(match id {
            RAM_ID => &mut b.ram,
            VRAM_ID => &mut b.vdp.vram,
            CRAM_ID if sms => &mut b.vdp.cram[..cram],
            CARTRAM_ID if !b.cart.ram.is_empty() => {
                b.cart.dirty = true;
                &mut b.cart.ram
            }
            _ => return None,
        })
    }

    /// One frame: plain unobserved execution with per-phase timing.
    pub fn advance(&mut self) {
        if !std::mem::take(&mut self.debug_open) {
            self.begin_frame();
        }
        let t0 = Instant::now();
        while self.bus.clock < self.frame_end {
            self.cpu.step(&mut self.bus);
        }
        self.bus.settle();
        let run_ns = t0.elapsed().as_nanos() as i64;
        self.finish_frame(run_ns, false);
    }

    /// Runs the frame through the observed loop, returning stop reasons.
    pub fn run_frame_debug(&mut self, flags: u32) -> u32 {
        self.run_frame_debug_with(flags, &mut 0)
    }

    /// Runs the frame through the observed loop with full v1.20 instrumentation and stop detail.
    pub fn run_frame_debug_with(&mut self, flags: u32, detail: &mut u64) -> u32 {
        use crate::debug::{DebugBus, Watch, beam_at, check_read_ahead, crossed_raster, make_trace_record, note_interrupt_event, z80_insn_len, z80_reg_snapshot};
        if !std::mem::take(&mut self.debug_open) {
            self.begin_frame();
        }
        let t0 = Instant::now();
        self.bus.watch = self.hooks.writes || self.debug.cdl_any;
        let has_cram = self.has_cram();
        let cram_len = self.cram_len();
        let mut unchecked = flags & run::UNCHECKED != 0;
        let trace_on = self.debug.trace_mask & 1 != 0;
        let trace_flags = self.debug.trace_flags;
        let events_on = self.debug.event_categories != 0;
        let raster_armed = self.debug.stop_scanline != raster::NONE;
        let cdl_on = self.debug.cdl_any;
        let read_watch_on = self.hooks.reads && !self.hooks.read_watch_ranges.is_empty();
        let read_break_on = self.hooks.reads && !self.hooks.read_break_ranges.is_empty();
        let track_mem = read_watch_on || cdl_on || (trace_on && trace_flags & trace_cfg::MEMORY != 0);
        let need_len = read_break_on || track_mem || trace_on || cdl_on;
        while self.bus.clock < self.frame_end {
            if trace_on && self.debug.trace_ring.len() >= self.debug.trace_cap {
                self.bus.watch = false;
                self.bus.settle();
                self.debug_open = true;
                return stop::RING;
            }
            let at = self.cpu.regs.pc as u32;
            let nmi_due = self.bus.nmi;
            let int_due = !nmi_due && self.cpu.regs.iff1 && !self.cpu.regs.ei_pending && {
                self.bus.catch_up_vdp();
                self.bus.vdp.irq()
            };
            let will_exec = !nmi_due && !int_due && !self.cpu.halted;
            let insn_len = if need_len && will_exec { z80_insn_len(|a| self.bus.peek(a), at as u16) } else { 0 };
            if will_exec && !unchecked && read_break_on && check_read_ahead(&self.cpu, &self.bus, &mut self.hooks, insn_len) {
                let why = self.hooks.stop_before(at) | stop::READ;
                self.bus.watch = false;
                self.bus.settle();
                self.debug_open = true;
                return why;
            }
            let prev_clock = self.bus.clock;
            let pre_beam = if trace_on || raster_armed { beam_at(&self.bus.vdp, prev_clock) } else { (0, 0) };
            let pre_regs = if trace_on && trace_flags & trace_cfg::REGISTERS != 0 { Some(z80_reg_snapshot(&self.cpu.regs)) } else { None };
            let mut insn_bytes = [0u8; 8];
            if trace_on && will_exec {
                for i in 0..insn_len as usize {
                    insn_bytes[i] = self.bus.peek((at as u16).wrapping_add(i as u16));
                }
            }
            let (step, reads, read_count, writes, write_count, call_kind, did_return) = {
                let mut watch = Watch { hooks: &mut self.hooks, unchecked, call_kind: None, did_return: false };
                let mut dbus = DebugBus {
                    bus: &mut self.bus,
                    dbg: &mut self.debug,
                    has_cram,
                    cram_len,
                    pc: at,
                    fetch_left: insn_len,
                    track_mem,
                    reads: [(0, 0); 8],
                    read_count: 0,
                    writes: [(0, 0); 8],
                    write_count: 0,
                };
                let s = self.cpu.step_observed(&mut dbus, &mut watch);
                unchecked = watch.unchecked;
                (s, dbus.reads, dbus.read_count, dbus.writes, dbus.write_count, watch.call_kind, watch.did_return)
            };
            for (space, offset, value) in self.bus.landed.drain(..) {
                if self.hooks.writes {
                    self.hooks.note_write(space, offset, value, at);
                }
                if cdl_on {
                    self.debug.mark_cdl(space, offset, cdl::DATA_WRITE as u8);
                }
            }
            if let Step::Observed(why) = step {
                self.bus.watch = false;
                self.bus.settle();
                self.debug_open = true;
                return why;
            }
            if read_watch_on || cdl_on {
                for &(ra, rv) in &reads[..read_count] {
                    if read_watch_on {
                        self.hooks.note_read(Z80BUS_ID, ra as u32, rv, at);
                    }
                    if cdl_on {
                        self.debug.mark_cdl(Z80BUS_ID, ra as u32, cdl::DATA_READ as u8);
                    }
                    if let Some((sp, off)) = self.bus.resolve_read(ra) {
                        if read_watch_on {
                            self.hooks.note_read(sp, off, rv, at);
                        }
                        if cdl_on {
                            self.debug.mark_cdl(sp, off, cdl::DATA_READ as u8);
                        }
                    }
                }
            }
            if cdl_on {
                if will_exec {
                    self.debug.mark_cdl(Z80BUS_ID, at, cdl::EXEC_OPCODE as u8);
                    if let Some((sp, off)) = self.bus.resolve_read(at as u16) {
                        self.debug.mark_cdl(sp, off, cdl::EXEC_OPCODE as u8);
                    }
                    for i in 1..insn_len as u16 {
                        let ea = (at as u16).wrapping_add(i);
                        self.debug.mark_cdl(Z80BUS_ID, ea as u32, cdl::EXEC_OPERAND as u8);
                        if let Some((sp, off)) = self.bus.resolve_read(ea) {
                            self.debug.mark_cdl(sp, off, cdl::EXEC_OPERAND as u8);
                        }
                    }
                    for &(wa, _) in &writes[..write_count] {
                        self.debug.mark_cdl(Z80BUS_ID, wa as u32, cdl::DATA_WRITE as u8);
                    }
                    if let Some((_, target)) = call_kind {
                        self.debug.mark_cdl(Z80BUS_ID, target & 0xFFFF, cdl::SUB_ENTRY as u8);
                        if let Some((sp, off)) = self.bus.resolve_read(target as u16) {
                            self.debug.mark_cdl(sp, off, cdl::SUB_ENTRY as u8);
                        }
                    } else if !did_return {
                        let next_pc = self.cpu.regs.pc as u32;
                        let seq_pc = (at.wrapping_add(insn_len as u32)) & 0xFFFF;
                        if next_pc != seq_pc {
                            self.debug.mark_cdl(Z80BUS_ID, next_pc, cdl::JUMP_TARGET as u8);
                            if let Some((sp, off)) = self.bus.resolve_read(next_pc as u16) {
                                self.debug.mark_cdl(sp, off, cdl::JUMP_TARGET as u8);
                            }
                        }
                    }
                } else if let Step::Interrupt(_) = step {
                    let handler = self.cpu.regs.pc as u32;
                    self.debug.mark_cdl(Z80BUS_ID, handler, cdl::SUB_ENTRY as u8);
                    if let Some((sp, off)) = self.bus.resolve_read(handler as u16) {
                        self.debug.mark_cdl(sp, off, cdl::SUB_ENTRY as u8);
                    }
                }
            }
            if let Step::Interrupt(irq_kind) = step {
                if events_on {
                    note_interrupt_event(&mut self.debug, &self.bus.vdp, self.bus.clock, self.cpu.regs.pc as u32, irq_kind);
                }
            }
            if trace_on && (will_exec || matches!(step, Step::Interrupt(_))) {
                let mut tflags = 0u32;
                if matches!(step, Step::Interrupt(_)) {
                    tflags |= trace_rec::INTERRUPT;
                } else if let Some((ck, _)) = call_kind {
                    tflags |= if ck >= kind::IRQ { trace_rec::INTERRUPT } else { trace_rec::CALL | trace_rec::BRANCH_TAKEN };
                } else if did_return {
                    tflags |= trace_rec::RETURN | trace_rec::BRANCH_TAKEN;
                } else if self.cpu.regs.pc as u32 != ((at.wrapping_add(insn_len as u32)) & 0xFFFF) {
                    tflags |= trace_rec::BRANCH_TAKEN;
                }
                let mem = if trace_flags & trace_cfg::MEMORY != 0 {
                    if write_count > 0 {
                        let (wa, wv) = writes[0];
                        let (val, mflag) = if write_count >= 2 && writes[1].0 == wa.wrapping_add(1) {
                            ((wv as u64) | ((writes[1].1 as u64) << 8), trace_rec::MEM_WRITE | trace_rec::MEM_16)
                        } else {
                            (wv as u64, trace_rec::MEM_WRITE)
                        };
                        let (sp, off) = self.bus.resolve_read(wa).unwrap_or((Z80BUS_ID, wa as u32));
                        Some((sp as u8, off as u64, val, mflag))
                    } else if read_count > 0 {
                        let (ra, rv) = reads[0];
                        let (val, mflag) = if read_count >= 2 && reads[1].0 == ra.wrapping_add(1) {
                            ((rv as u64) | ((reads[1].1 as u64) << 8), trace_rec::MEM_READ | trace_rec::MEM_16)
                        } else {
                            (rv as u64, trace_rec::MEM_READ)
                        };
                        let (sp, off) = self.bus.resolve_read(ra).unwrap_or((Z80BUS_ID, ra as u32));
                        Some((sp as u8, off as u64, val, mflag))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let (rec_pc, rec_len) = if matches!(step, Step::Interrupt(_)) { (self.cpu.regs.pc, 0) } else { (at as u16, insn_len) };
                self.debug.trace_ring.push_back(make_trace_record(tflags, prev_clock, rec_pc, pre_beam.0, pre_beam.1, rec_len, insn_bytes, mem, pre_regs));
            }
            if raster_armed {
                let post_beam = beam_at(&self.bus.vdp, self.bus.clock);
                let rwhy = crossed_raster(self.bus.vdp.lines() as i32, pre_beam, post_beam, self.debug.stop_scanline, self.debug.stop_dot);
                if rwhy != 0 {
                    self.bus.watch = false;
                    self.bus.settle();
                    self.debug_open = true;
                    *detail = ((post_beam.0 as u32 as u64) << 32) | (post_beam.1 as u32 as u64);
                    return rwhy;
                }
            }
        }
        self.bus.watch = false;
        self.bus.settle();
        let run_ns = t0.elapsed().as_nanos() as i64;
        self.finish_frame(run_ns, true);
        stop::FRAME
    }

    /// What a frame takes at its start: the drawing switch, a Pause press as an NMI edge, the pads, and its end.
    fn begin_frame(&mut self) {
        self.bus.vdp.skip = self.skip;
        // In the Game Gear's own mode Start is port $00's bit 7, not NMI (Endou_Plan.md §2.1, Jadeite_Native.md §9.2).
        let pause = self.pads[0] as u8 & PAUSE != 0 && !self.bus.vdp.gg_mode;
        if pause && !self.pause_held {
            self.bus.nmi = true;
        }
        self.pause_held = pause;
        self.bus.io.pads = [self.pads[0] as u8, self.pads[1] as u8];
        self.frame_end += self.frame_clocks();
    }

    /// Finalizes picture, audio, phase timings, and optional debug frame rotation.
    fn finish_frame(&mut self, run_ns: i64, observed: bool) {
        if observed && self.debug.cdl_any {
            crate::debug::mark_drawn_ppu(self);
        }
        let t_pic = Instant::now();
        if !self.skip {
            self.take_picture();
        }
        let pic_ns = t_pic.elapsed().as_nanos() as i64;
        let t_aud = Instant::now();
        let audio = &mut self.audio;
        self.bus.sound.take(self.bus.clock, |l, r| audio.push_pair(l, r));
        let aud_ns = t_aud.elapsed().as_nanos() as i64;
        self.phases_ns = [run_ns, pic_ns, aud_ns];
        if observed {
            self.debug.end_frame();
        }
        self.frames += 1;
    }

    /// The VDP's colour codes in the console's colours: the 315-5124's or the 315-5246's 64 (Endou_Disputes.md D-1), or
    /// the TMS9918A's 16 (D-11); on the Game Gear its LCD's picture (`gg`).
    fn take_picture(&mut self) {
        let vdp = &self.bus.vdp;
        if self.model().is_game_gear() {
            match self.lcd.as_mut() {
                Some(lcd) => lcd.draw(vdp.picture(), vdp.height, vdp.border(), &mut self.picture),
                None => gg::window(vdp.picture(), vdp.height, &mut self.picture),
            }
            return;
        }
        self.height = vdp.height;
        let (colours, mask): (&[[u8; 4]], usize) = match self.model().vdp() {
            beryl_sms_vdp::Variant::SMS1 => (&SMS1_COLOURS, 0x3F),
            beryl_sms_vdp::Variant::TMS9918A => (&TMS_COLOURS, 0x0F),
            _ => (&SMS_COLOURS, 0x3F),
        };
        for (out, &e) in self.picture.as_chunks_mut::<4>().0.iter_mut().zip(vdp.picture()) {
            out.copy_from_slice(&colours[e as usize & mask]);
        }
    }

    /// The picture's bytes in use.
    pub fn frame_bytes(&self) -> &[u8] {
        &self.picture[..(self.width * self.height) as usize * 4]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::sample::cartridge;

    fn machine(image: &[u8], market: Market) -> Machine {
        let media = Media::read(image).unwrap();
        let model = if media.console == Console::Sg1000 { Model::Sg1000 } else { Model::Sms2 };
        Machine::new(media, market, model, image)
    }

    #[test]
    fn the_rates_are_the_master_clock_over_a_frame() {
        let hz = |(n, d): (u64, u64)| n as f64 / d as f64;
        assert!((hz(NTSC_FRAME) - 59.922743).abs() < 1e-6, "{}", hz(NTSC_FRAME));
        assert!((hz(PAL_FRAME) - 49.701459).abs() < 1e-6, "{}", hz(PAL_FRAME));
        assert_eq!((machine(&cartridge(0x8000, 4), Market::Americas).frame_clocks(), machine(&cartridge(0x8000, 4), Market::Europe).frame_clocks()), (59_736, 71_364));
    }

    /// Ten seconds of frames make ten seconds of samples, to the one the synthesiser holds back and the instruction a
    /// frame overruns by; the queue's bound drops the oldest.
    #[test]
    fn a_seconds_frames_make_a_seconds_samples() {
        for market in [Market::Americas, Market::Europe] {
            let mut m = machine(&cartridge(0x8000, 4), market);
            let (num, den) = m.frame_rate();
            let frames = (num * 10 / den) as i64;
            let mut made = 0usize;
            let mut out = vec![0i16; 4096];
            for _ in 0..frames {
                m.advance();
                made += m.audio.drain(&mut out, usize::MAX) / 2;
            }
            let want = AUDIO_RATE as f64 * frames as f64 * den as f64 / num as f64;
            assert!((made as f64 - want).abs() < 2.0, "{made} for {want}");
            m.audio.set_limit(1000);
            m.advance();
            m.advance();
            assert_eq!(m.audio.len(), 1000, "the bound drops the oldest");
        }
    }

    #[test]
    fn each_console_has_its_memories_and_its_psg() {
        let sms = machine(&cartridge(0x8000, 4), Market::Americas);
        assert_eq!(sms.spaces(), [(RAM_ID, "RAM", false), (VRAM_ID, "VRAM", false), (CRAM_ID, "CRAM", false), (ROM_ID, "ROM", true)]);
        assert_eq!([RAM_ID, VRAM_ID, CRAM_ID, ROM_ID].map(|i| sms.space(i).unwrap().len()), [0x2000, 0x4000, 32, 0x8000]);
        let sg = machine(&[0x00; 0x2000], Market::Japan);
        assert_eq!(sg.spaces().iter().map(|s| (s.1, sg.space(s.0).unwrap().len())).collect::<Vec<_>>(), [("RAM", 0x400), ("VRAM", 0x4000), ("ROM", 0x2000)]);
        assert_eq!((sms.bus.sound.psg.variant, sg.bus.sound.psg.variant), (beryl_sn76489::Variant::SEGA, beryl_sn76489::Variant::DISCRETE));
        assert!(sms.frame_bytes().chunks(4).all(|p| p == [0, 0, 0, 255]) && sms.frame_bytes().len() == 256 * 192 * 4);
        assert_eq!(sms.cpu.regs, Z80::power_on().regs);
        let big = machine(&cartridge(0x20000, 4), Market::Americas);
        assert_eq!((big.spaces().last().copied(), big.space(CARTRAM_ID).map(<[u8]>::len)), (Some((CARTRAM_ID, "CARTRAM", false)), Some(0x8000)));
    }

    #[test]
    fn a_frame_runs_the_frame_s_clocks_and_carries_the_overshoot() {
        let mut m = machine(&cartridge(0x8000, 4), Market::Americas);
        m.advance();
        let first = m.bus.clock;
        assert!((59_736..59_736 + 23).contains(&first), "{first}");
        m.advance();
        assert!(m.bus.clock - 2 * 59_736 < 23, "{}", m.bus.clock);
        assert_eq!(m.frames, 2);
    }
}
