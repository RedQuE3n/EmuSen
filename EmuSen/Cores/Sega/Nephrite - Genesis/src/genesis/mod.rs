//! The Genesis: the 68000 and the Z80 on one master clock with the VDP's lines, the 68000's memory map, the Z80's
//! bus and its window onto the 68000's, BUSREQ and RESET, TMSS, and the interrupts. Charles MacDonald's "Sega Genesis
//! hardware notes" §1-§2 is the map; Nephrite_Plan.md §5.1 and §5.3 the scheduling; Nephrite_Native.md §9 the record.

pub(crate) mod cart;
pub(crate) mod debugger;
pub(crate) mod eeprom;
pub mod fifo_records;
pub(in crate::genesis) mod fm;
pub(crate) mod header;
pub(crate) mod io;
mod lfo_tables;
pub(crate) mod render;
pub mod sound;
pub(in crate::genesis) mod vdp;
pub mod ym2612;
#[cfg(test)]
mod board_bus;
#[cfg(test)]
mod board_chip;
#[cfg(test)]
mod board_fm;
#[cfg(test)]
mod board_reads;
#[cfg(test)]
mod board_rows;
#[cfg(test)]
pub(crate) mod pictures;
#[cfg(test)]
pub(crate) mod programs;
#[cfg(test)]
mod sounds;
#[cfg(test)]
mod voices;

use beryl_m68k::{Access, Bus as MainBusTrait, M68000, Observer, Size, Step, Unobserved};
use beryl_z80::{Bus as Z80BusTrait, Z80};
use emusen_native::{StateReader, StateWriter, Truncated};

use crate::genesis::cart::Cart;
use crate::interface::{Answer, Attachment, Bare};
use crate::genesis::io::Io;
use crate::genesis::sound::Sound;
use crate::genesis::vdp::{LINE, Vdp};

/// The Genesis's memories by their space ids, from its range (Nephrite_Plan.md §4.3); 0 and 1 are its buses
/// (`debugger.rs`).
pub const WRAM_ID: u32 = 2;
pub const Z80RAM_ID: u32 = 3;
pub const VRAM_ID: u32 = 4;
pub const CRAM_ID: u32 = 5;
pub const VSRAM_ID: u32 = 6;
pub const SRAM_ID: u32 = 7;
pub const ROM_ID: u32 = 8;

/// Master clocks a 68000 clock, and a Z80 T-state.
pub(in crate::genesis) const M68K: u64 = 7;
/// Where the VDP stands when the 68000 starts, as the board's does: the line, and master clocks into it. The 68000's
/// cycles start `START` master clocks after that line's, and everything placed against the 68000 counts from there
/// (Nephrite_Disputes.md D-26).
pub(in crate::genesis) const START_LINE: u32 = 159;
pub(crate) const START: u64 = 745;
/// The bus's refresh, every 128 of the 68000's clocks from power-on, placed where the board has it against the 68000's
/// start, the request before that start pending at its first access: the first access at or after one waits two clocks
/// if it is to the cartridge's area, and passes it without a wait if it is anywhere else (Nephrite_Disputes.md D-2).
pub(in crate::genesis) const REFRESH: u64 = 128 * M68K;
pub(in crate::genesis) const REFRESH_FIRST: u64 = START + 889 - REFRESH;
pub(in crate::genesis) const REFRESH_WAIT: u64 = 2 * M68K;
/// A cycle to the Z80's area that starts one to six of the 68000's clocks after a refresh's request waits a clock
/// more, after its strobe on the Z80's bus (Nephrite_Disputes.md D-2).
pub(in crate::genesis) const REFRESH_Z80_LATE: std::ops::RangeInclusive<u64> = M68K..=6 * M68K;
/// The main RAM's refresh (D-2): first requested at `RAM_REFRESH_FIRST`, then `RAM_REFRESH_AFTER` after each one
/// is done. A RAM access within `RAM_REFRESH_WINDOW` of a request waits three clocks while it is done; with none, it
/// is done at the window's end without a wait.
pub(in crate::genesis) const RAM_REFRESH_FIRST: u64 = START + 1428;
pub(in crate::genesis) const RAM_REFRESH_AFTER: u64 = 806;
pub(in crate::genesis) const RAM_REFRESH_WINDOW: u64 = 133;
pub(in crate::genesis) const RAM_REFRESH_WAIT: u64 = 3 * M68K;
/// An access to the Z80's area, `$A00000`-`$A0FFFF`, takes the 68000 a clock more than four, and its strobe on the
/// Z80's bus ends four clocks before the 68000's cycle does; the reset line moves as early in a write to `$A11200`
/// (Nephrite_Disputes.md D-14, D-19).
pub(in crate::genesis) const Z80_AREA_WAIT: u64 = M68K;
/// A write held for a full FIFO: its DTACK falls 4 master clocks after the slot that frees an entry, and the 68000's
/// cycle ends on the first of its own clocks at least 24 after that slot (Nephrite_Disputes.md D-26).
pub(in crate::genesis) const FIFO_RELEASE: u64 = 24;
/// The VDP takes an access to its control port, and gives the status and the HV counter, this many master clocks
/// before the 68000's cycle ends; the data port at the end (D-26).
pub(in crate::genesis) const HV_LATE: u64 = 14;
/// A bus refresh requested while a write is held is done in the hold, the bus its own for `REFRESH_BUSY` master clocks
/// from its request: a cartridge access starting before then waits until it ends, two clocks at most (D-26).
pub(in crate::genesis) const REFRESH_BUSY: u64 = 126;
pub(in crate::genesis) const Z80_AREA_LEAD: u64 = 4 * M68K;
pub(in crate::genesis) const Z80_T: u64 = 15;
/// The Z80's INT, raised with the vertical interrupt, held for one line (argued: a pulse the Z80 misses with
/// interrupts disabled, as MacDonald says).
pub(in crate::genesis) const Z80_INT: u64 = LINE;
/// A Z80 access through its window onto the 68000's bus: master clocks the Z80 waits (2.75 T) and the 68000 loses
/// (9.5 clocks, 66.5 rounded down), measured means (Nephrite_Disputes.md D-1).
pub(in crate::genesis) const WINDOW_Z80_WAIT: u64 = 41;
pub(in crate::genesis) const WINDOW_68K_STALL: u64 = 66;

/// Master clocks between a transfer's reads of the 68000's bus, and from its command to its first read (the board's
/// pins and its transfer sweeps, with VDPFIFOTesting's wait states; Nephrite_Disputes.md D-11).
pub(in crate::genesis) const DMA_FETCH: u64 = 20;
pub(in crate::genesis) const DMA_START: u64 = 88;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Event {
    Line,
    Slot,
    Fetch,
    Vint,
}

/// The model: its version register's low nibble, and whether it has TMSS (from version 1); and whether it is a model
/// 2, whose sound is the YM3438 in the ASIC and its own output circuit, where a model 1 has the discrete YM2612 and
/// its filter (Nephrite_Disputes.md D-27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub overseas: bool,
    pub pal: bool,
    pub version: u8,
    pub model2: bool,
}

impl Model {
    pub(in crate::genesis) fn tmss(self) -> bool {
        self.version != 0
    }
}

/// Everything on the buses but the two processors.
pub struct Hw {
    pub(crate) clock: u64,
    pub(crate) cart: Cart,
    pub(crate) io: Io,
    pub vdp: Vdp,
    pub wram: Vec<u8>,
    pub(crate) zram: Vec<u8>,
    /// The Z80's window: bits 23-15 of the 68000 address its $8000-$FFFF reach.
    pub(in crate::genesis) z80_bank: u16,
    /// BUSREQ asked by the 68000, and the Z80 held in reset.
    pub(in crate::genesis) z80_busreq: bool,
    pub(in crate::genesis) z80_reset: bool,
    /// The master clock the Z80 has reached, and the end of its INT pulse.
    pub(in crate::genesis) z80_clock: u64,
    pub(in crate::genesis) z80_int: (u64, u64),
    /// The line being drawn and where it began.
    pub line: u32,
    pub(in crate::genesis) line_begun: u64,
    vint_at: Option<u64>,
    pub(in crate::genesis) frame_done: bool,
    pub(crate) model: Model,
    /// TMSS: the VDP unlocked by "SEGA" at `$A14000`, and the bytes written there.
    pub(in crate::genesis) tmss_unlocked: bool,
    tmss: [u8; 4],
    /// The machine has locked up: a TMSS console's VDP touched before unlocking, as the hardware hangs.
    pub(in crate::genesis) locked_up: bool,
    /// Master clocks the 68000 owes the Z80's window, paid at its next access.
    stall: u64,
    /// The master clock the 68000 started at, the origin of its clock's edges.
    start: u64,
    /// The clocks the next cartridge access waits for a bus refresh still being done from a held write.
    refresh_owed: u64,
    /// The clock a cycle to the Z80's area waits after its strobe, this cycle.
    area_late: u64,
    /// The master clocks of the next refresh of the bus and of the main RAM, each paid by the 68000's next access
    /// it applies to (Nephrite_Disputes.md D-2).
    pub(in crate::genesis) refresh_at: u64,
    pub(in crate::genesis) ram_refresh_at: u64,
    /// The last word the 68000 read in program space: the next instruction, which an unmapped read returns.
    pub(in crate::genesis) prefetch: u16,
    /// Whether this frame's picture is drawn at all (the sprite pass runs either way); the VDP holds the picture.
    pub(crate) draw: bool,
    /// The YM2612 and the PSG, and their mix.
    pub sound: Sound,
}

/// The Genesis with `A` attached, `Bare` for nothing.
pub(crate) struct Genesis<A = Bare> {
    pub(crate) cpu: M68000,
    pub(crate) z80: Z80,
    pub(crate) hw: Wired<A>,
}

/// The master clock's rate, a fraction in Hz.
pub const fn master_hz(pal: bool) -> (u64, u64) {
    if pal { (53_203_425, 1) } else { (4_725_000_000, 88) }
}

impl Genesis {
    #[cfg(test)]
    pub(in crate::genesis) fn new(cart: Cart, model: Model) -> Genesis {
        Genesis::with(cart, model, Bare)
    }
}

impl<A: Attachment> Genesis<A> {
    /// A Genesis with `att` attached, at power-on: the 68000's reset reads its vectors through the attachment's map.
    pub(crate) fn with(cart: Cart, model: Model, att: A) -> Genesis<A> {
        let jcart = cart.jcart;
        let hw = Hw {
            clock: START,
            cart,
            io: Io::new(model.overseas, model.pal, model.version),
            vdp: Vdp::new(model.pal),
            wram: vec![0; 0x1_0000],
            zram: vec![0; 0x2000],
            z80_bank: 0,
            z80_busreq: false,
            z80_reset: true,
            z80_clock: 0,
            z80_int: (0, 0),
            line: START_LINE,
            line_begun: 0,
            vint_at: None,
            frame_done: false,
            model,
            tmss_unlocked: false,
            tmss: [0; 4],
            locked_up: false,
            stall: 0,
            start: START,
            refresh_owed: 0,
            area_late: 0,
            refresh_at: REFRESH_FIRST,
            ram_refresh_at: RAM_REFRESH_FIRST,
            prefetch: 0,
            draw: true,
            sound: if model.pal { Sound::new(53_203_425, 1, !model.model2) } else { Sound::new(4_725_000_000, 88, !model.model2) },
        };
        let mut g = Genesis { cpu: M68000::new(), z80: Z80::new(), hw: Wired { dev: hw, att } };
        g.hw.io.jcart = jcart;
        // The version register's bit 5 reads 0 with an expansion unit, the Sega CD, attached (plutiedev's "Sub CPU in mode 1").
        if A::EXPANSION {
            g.hw.io.version &= !0x20;
        }
        // The debugger's numbers: each processor's, and the bus its stores are reported in (crate::genesis::debugger).
        (g.cpu.processor, g.cpu.space) = (0, crate::genesis::debugger::M68KBUS_ID);
        (g.z80.processor, g.z80.space) = (1, crate::genesis::debugger::Z80BUS_ID);
        // The VDP is part-way through its frame: the line the 68000 starts on, begun at 0, as a line's start makes it.
        g.hw.vdp.line_start(START_LINE);
        (g.hw.vdp.cur_line, g.hw.vdp.cur_line_start) = (START_LINE, 0);
        g.hw.vdp.latch_line(START_LINE as usize);
        g.hw.vdp.size_frame();
        g.hw.z80_clock = START;
        // The YM2612 is held with the Z80 from power-on, its sample cycle where the board's is (Nephrite_Disputes.md D-19).
        let ym = &mut g.hw.sound.ym;
        let po = START + crate::genesis::ym2612::POWER_ON;
        (ym.held, ym.next, ym.timers_next, ym.held_at) = (true, po, po, po);
        g.cpu.reset(&mut MainBus(&mut g.hw));
        g
    }

    /// One frame: the 68000 instruction by instruction, the VDP's line events, the attachment and the Z80 caught up
    /// after each.
    pub(crate) fn run_frame(&mut self) {
        self.hw.vdp.draw = self.hw.draw;
        loop {
            self.step_main(&mut Unobserved);
            self.hw.catch_up(&mut self.z80, &mut Unobserved);
            if std::mem::take(&mut self.hw.frame_done) {
                break;
            }
        }
    }

    /// The 68000's turn: a transfer's hold, a halted machine's time, or one instruction or exception.
    #[inline(always)]
    fn step_main<O: Observer>(&mut self, o: &mut O) {
        if self.hw.vdp.bus_dma() {
            // A transfer's hold that a frame's end interrupted.
            self.hw.dma_hold();
        } else if self.hw.locked_up || self.cpu.halted {
            self.hw.clock += 4 * M68K;
        } else {
            let _: Step = self.cpu.step_observed(&mut MainBus(&mut self.hw), o);
        }
    }

    /// Whether the 68000's next turn runs an instruction, the only turn a debugger stops in front of.
    fn main_runs_instruction(&self) -> bool {
        !self.hw.vdp.bus_dma() && !self.hw.locked_up && !self.cpu.halted && !self.cpu.stopped
    }

    /// Observed frame loop supporting v1.20 trace, HW events, raster halt, CDL, and read breaks.
    pub(crate) fn run_frame_observed(
        &mut self,
        hooks: &mut emusen_native::debug::Hooks,
        z80_breakpoints: &[(i32, i32)],
        skip: Option<u32>,
        dbg: &mut crate::genesis::debugger::DebugState,
        detail: &mut u64,
    ) -> (u32, u32) {
        use crate::genesis::debugger::{
            M68KBUS_ID, MainWatch, Z80BUS_ID, build_trace, check_m68k_read_ahead, check_raster_cross, m68k_reg_snapshot, note_irq_event, raster_dot,
        };
        use emusen_native::debug::{cdl, kind, raster, stop, trace_cfg, trace_rec};
        self.hw.vdp.draw = self.hw.draw;
        let (mut skip_main, mut skip_z80) = (skip == Some(0), skip == Some(1));
        let m68k_trace = dbg.trace_mask & 1 != 0;
        let z80_trace = dbg.trace_mask & 2 != 0;
        let trace_flags = dbg.trace_flags;
        let raster_armed = dbg.stop_scanline != raster::NONE;
        let read_watch = hooks.reads && !hooks.read_watch_ranges.is_empty();
        let read_break = hooks.reads && !hooks.read_break_ranges.is_empty();
        let cdl_on = dbg.cdl_any;
        let track_main_mem = read_watch || cdl_on || (m68k_trace && trace_flags & trace_cfg::MEMORY != 0);
        let track_z80_mem = read_watch || cdl_on || (z80_trace && trace_flags & trace_cfg::MEMORY != 0);
        loop {
            let prev_raster = if raster_armed {
                let (l, d, _) = raster_dot(&self.hw);
                (l, d)
            } else {
                (0, 0)
            };
            let why_z80 = self.hw.catch_up_observed(&mut self.z80, hooks, z80_breakpoints, &mut skip_z80, dbg, z80_trace, trace_flags, read_watch, read_break, track_z80_mem);
            if why_z80 != 0 {
                return (why_z80, 1);
            }
            if std::mem::take(&mut self.hw.frame_done) {
                return (0, 0);
            }
            if raster_armed {
                let (l, d, dots) = raster_dot(&self.hw);
                let rwhy = check_raster_cross(prev_raster, (l, d), self.hw.vdp.lines() as i32, dots, dbg.stop_scanline, dbg.stop_dot);
                if rwhy != 0 {
                    *detail = ((l as u32 as u64) << 32) | (d as u32 as u64);
                    return (rwhy, 0);
                }
            }
            let runs_insn = self.main_runs_instruction();
            if runs_insn && m68k_trace && dbg.trace_ring.len() >= dbg.trace_cap {
                return (stop::RING, 0);
            }
            let pc = self.cpu.regs.pc & 0xFF_FFFF;
            if runs_insn && !std::mem::take(&mut skip_main) {
                let mut why = hooks.stop_before(pc);
                let no_exc = self.cpu.trace_pending.is_none() && self.cpu.move_sample.is_none();
                if no_exc && read_break && self.hw.vdp.level() <= ((self.cpu.regs.sr >> 8) & 7) as u8 && check_m68k_read_ahead(&self.cpu, &self.hw, hooks) {
                    why |= stop::READ;
                }
                if why != 0 {
                    return (why, 0);
                }
            }
            let pre_clock = self.hw.clock;
            let pre_beam = if m68k_trace {
                let (l, d, _) = raster_dot(&self.hw);
                (l, d)
            } else {
                (0, 0)
            };
            let pre_regs = if m68k_trace && trace_flags & trace_cfg::REGISTERS != 0 { Some(m68k_reg_snapshot(&self.cpu.regs)) } else { None };
            let pre_raster = if raster_armed {
                let (l, d, _) = raster_dot(&self.hw);
                (l, d)
            } else {
                (0, 0)
            };
            let mut insn_bytes = [0u8; 8];
            if m68k_trace && runs_insn {
                for i in 0..8u32 {
                    insn_bytes[i as usize] = self.hw.peek_m68k(pc.wrapping_add(i));
                }
            }
            let (step, call_kind, did_return, reads, read_count, writes, write_count, prog_words) = if self.hw.vdp.bus_dma() {
                self.hw.dma_hold();
                (Step::Halted, None, false, [(0, 0); 16], 0, [(0, 0); 16], 0, 0u8)
            } else if self.hw.locked_up || self.cpu.halted {
                self.hw.clock += 4 * M68K;
                (Step::Halted, None, false, [(0, 0); 16], 0, [(0, 0); 16], 0, 0u8)
            } else {
                let (pc_rel_skip, pc_rel_words) = crate::genesis::debugger::m68k_pc_rel_plan(self.cpu.regs.prefetch[0], self.cpu.regs.prefetch[1]);
                let mut watch = MainWatch { hooks, call_kind: None, did_return: false };
                let mut dbus = DebugMainBus {
                    hw: &mut self.hw,
                    dbg,
                    pc,
                    track_mem: track_main_mem,
                    reads: [(0, 0); 16],
                    read_count: 0,
                    writes: [(0, 0); 16],
                    write_count: 0,
                    prog_words: 0,
                    pc_rel_skip,
                    pc_rel_words,
                };
                let s = self.cpu.step_observed(&mut dbus, &mut watch);
                (s, watch.call_kind, watch.did_return, dbus.reads, dbus.read_count, dbus.writes, dbus.write_count, dbus.prog_words)
            };
            let next_pc = self.cpu.regs.pc & 0xFF_FFFF;
            let full_len = if runs_insn && matches!(step, Step::Instruction | Step::Stopped) {
                let seq = next_pc.wrapping_sub(pc);
                if matches!(seq, 2 | 4 | 6 | 8 | 10) { seq as u8 } else { (prog_words.clamp(1, 5)) * 2 }
            } else {
                0
            };
            if read_watch || cdl_on {
                for &(ra, rv) in &reads[..read_count] {
                    if read_watch {
                        hooks.note_read(M68KBUS_ID, ra, rv, pc);
                    }
                    if cdl_on {
                        dbg.mark_cdl(M68KBUS_ID, ra, cdl::DATA_READ as u8);
                    }
                    if let Some((sp, off)) = self.hw.resolve_m68k(ra) {
                        if read_watch {
                            hooks.note_read(sp, off, rv, pc);
                        }
                        if cdl_on {
                            dbg.mark_cdl(sp, off, cdl::DATA_READ as u8);
                        }
                    }
                }
            }
            if cdl_on {
                if full_len > 0 {
                    dbg.mark_cdl(M68KBUS_ID, pc, cdl::EXEC_OPCODE as u8);
                    if let Some((sp, off)) = self.hw.resolve_m68k(pc) {
                        dbg.mark_cdl(sp, off, cdl::EXEC_OPCODE as u8);
                    }
                    for i in 1..full_len as u32 {
                        let ea = (pc + i) & 0xFF_FFFF;
                        dbg.mark_cdl(M68KBUS_ID, ea, cdl::EXEC_OPERAND as u8);
                        if let Some((sp, off)) = self.hw.resolve_m68k(ea) {
                            dbg.mark_cdl(sp, off, cdl::EXEC_OPERAND as u8);
                        }
                    }
                    for &(wa, _) in &writes[..write_count] {
                        dbg.mark_cdl(M68KBUS_ID, wa, cdl::DATA_WRITE as u8);
                        if let Some((sp, off)) = self.hw.resolve_m68k(wa) {
                            dbg.mark_cdl(sp, off, cdl::DATA_WRITE as u8);
                        }
                    }
                    if let Some((_, target)) = call_kind {
                        dbg.mark_cdl(M68KBUS_ID, target, cdl::SUB_ENTRY as u8);
                        if let Some((sp, off)) = self.hw.resolve_m68k(target) {
                            dbg.mark_cdl(sp, off, cdl::SUB_ENTRY as u8);
                        }
                    } else if !did_return && next_pc != ((pc + full_len as u32) & 0xFF_FFFF) {
                        dbg.mark_cdl(M68KBUS_ID, next_pc, cdl::JUMP_TARGET as u8);
                        if let Some((sp, off)) = self.hw.resolve_m68k(next_pc) {
                            dbg.mark_cdl(sp, off, cdl::JUMP_TARGET as u8);
                        }
                    }
                } else if let Step::Exception(_) = step {
                    dbg.mark_cdl(M68KBUS_ID, next_pc, cdl::SUB_ENTRY as u8);
                    if let Some((sp, off)) = self.hw.resolve_m68k(next_pc) {
                        dbg.mark_cdl(sp, off, cdl::SUB_ENTRY as u8);
                    }
                }
            }
            if let Step::Exception(vec_num) = step {
                if (25..=31).contains(&vec_num) {
                    note_irq_event(dbg, &self.hw, 0, vec_num as u32, next_pc);
                }
            }
            if m68k_trace && (full_len > 0 || matches!(step, Step::Exception(_))) {
                let mut tflags = 0u32;
                if matches!(step, Step::Exception(_)) {
                    tflags |= trace_rec::INTERRUPT;
                } else if let Some((ck, _)) = call_kind {
                    tflags |= if ck >= kind::IRQ { trace_rec::INTERRUPT } else { trace_rec::CALL | trace_rec::BRANCH_TAKEN };
                } else if did_return {
                    tflags |= trace_rec::RETURN | trace_rec::BRANCH_TAKEN;
                } else if next_pc != ((pc + full_len as u32) & 0xFF_FFFF) {
                    tflags |= trace_rec::BRANCH_TAKEN;
                }
                let mem = if trace_flags & trace_cfg::MEMORY != 0 {
                    if write_count > 0 {
                        let (wa, wv) = writes[0];
                        let (val, mflag) = if write_count >= 4 && writes[1].0 == wa + 1 && writes[2].0 == wa + 2 && writes[3].0 == wa + 3 {
                            (((wv as u64) << 24) | ((writes[1].1 as u64) << 16) | ((writes[2].1 as u64) << 8) | writes[3].1 as u64, trace_rec::MEM_WRITE | trace_rec::MEM_32)
                        } else if write_count >= 2 && writes[1].0 == wa + 1 {
                            (((wv as u64) << 8) | writes[1].1 as u64, trace_rec::MEM_WRITE | trace_rec::MEM_16)
                        } else {
                            (wv as u64, trace_rec::MEM_WRITE)
                        };
                        let (sp, off) = self.hw.resolve_m68k(wa).unwrap_or((M68KBUS_ID, wa));
                        Some((sp as u8, off as u64, val, mflag))
                    } else if read_count > 0 {
                        let (ra, rv) = reads[0];
                        let (val, mflag) = if read_count >= 4 && reads[1].0 == ra + 1 && reads[2].0 == ra + 2 && reads[3].0 == ra + 3 {
                            (((rv as u64) << 24) | ((reads[1].1 as u64) << 16) | ((reads[2].1 as u64) << 8) | reads[3].1 as u64, trace_rec::MEM_READ | trace_rec::MEM_32)
                        } else if read_count >= 2 && reads[1].0 == ra + 1 {
                            (((rv as u64) << 8) | reads[1].1 as u64, trace_rec::MEM_READ | trace_rec::MEM_16)
                        } else {
                            (rv as u64, trace_rec::MEM_READ)
                        };
                        let (sp, off) = self.hw.resolve_m68k(ra).unwrap_or((M68KBUS_ID, ra));
                        Some((sp as u8, off as u64, val, mflag))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let (rec_pc, rec_len) = if matches!(step, Step::Exception(_)) { (next_pc as u64, 0) } else { (pc as u64, full_len.min(8)) };
                dbg.trace_ring.push_back(build_trace(0, tflags, pre_clock, rec_pc, pre_beam.0, pre_beam.1, rec_len, insn_bytes, mem, pre_regs));
            }
            if raster_armed {
                let (l, d, dots) = raster_dot(&self.hw);
                let rwhy = check_raster_cross(pre_raster, (l, d), self.hw.vdp.lines() as i32, dots, dbg.stop_scanline, dbg.stop_dot);
                if rwhy != 0 {
                    *detail = ((l as u32 as u64) << 32) | (d as u32 as u64);
                    return (rwhy, 0);
                }
            }
            let _ = Z80BUS_ID;
        }
    }
}

impl Hw {
    /// The first external slot of the present line after `after`.
    fn next_slot(&self, after: u64) -> Option<u64> {
        let off = after.saturating_sub(self.line_begun);
        let slots = self.vdp.slots(self.line);
        let i = slots.partition_point(|&m| (m as u64) <= off);
        slots.get(i).map(|&m| self.line_begun + m as u64)
    }

    /// A 68000 access to the main RAM about to begin: the RAM's refresh, if one has been requested by now.
    fn ram_refresh(&mut self) {
        let at = self.clock;
        if at >= self.ram_refresh_at {
            if at - self.ram_refresh_at >= RAM_REFRESH_WINDOW {
                let period = RAM_REFRESH_WINDOW + RAM_REFRESH_AFTER;
                let missed = (at - self.ram_refresh_at - RAM_REFRESH_WINDOW) / period + 1;
                self.ram_refresh_at = self.ram_refresh_at.saturating_add(missed.saturating_mul(period));
            }
            if self.ram_refresh_at <= at {
                self.clock += RAM_REFRESH_WAIT;
                self.ram_refresh_at = at + RAM_REFRESH_AFTER;
            }
        }
    }

    /// A device on `port` driving TH, as a light gun does: the external interrupt when the port enables it.
    pub fn device_th(&mut self, port: usize, th: bool) {
        if self.io.device_th(port, th) {
            let (line, dot) = (self.line, self.dot());
            self.vdp.external(line, dot);
        }
    }

    /// Where the control port is read in the 68000's cycle: `HV_LATE` before the cycle ends, in the line before when
    /// that falls before the line's start (Nephrite_Disputes.md D-26).
    fn hv_point(&self) -> (u32, u64) {
        let t = self.clock - HV_LATE;
        if t >= self.line_begun {
            (self.line, t.saturating_sub(self.line_begun).min(LINE - 1))
        } else {
            let line = if self.line == 0 { self.vdp.lines() - 1 } else { self.line - 1 };
            (line, LINE - (self.line_begun - t))
        }
    }

    pub(in crate::genesis) fn dot(&self) -> u64 {
        self.clock.saturating_sub(self.line_begun).min(LINE - 1)
    }

    /// Whether the 68000 holds the Z80's bus: requested, and the Z80 out of reset.
    fn has_z80_bus(&self) -> bool {
        self.z80_busreq && !self.z80_reset
    }

    /// An unmapped byte: nothing drives the bus, which keeps the word last fetched, the next instruction's, so its
    /// high byte at an even address and its low byte at an odd one. Measured on the board (Nephrite_Disputes.md D-29);
    /// MacDonald's notes §1, note 1, have the low byte zero.
    fn open8(&self, a: u32) -> u8 {
        if a & 1 == 0 { (self.prefetch >> 8) as u8 } else { self.prefetch as u8 }
    }

    fn set_z80_reset(&mut self, held: bool) {
        if self.z80_reset && !held {
            self.z80_clock = self.clock;
        }
        if self.z80_reset != held {
            self.sound.ym_reset(held, self.clock - Z80_AREA_LEAD);
        }
        self.z80_reset = held;
    }

    fn tmss_write(&mut self, a: u32, v: u8) {
        if !self.model.tmss() {
            return;
        }
        self.tmss[(a & 3) as usize] = v;
        self.tmss_unlocked = &self.tmss == b"SEGA";
    }

    /// A TMSS console's VDP before "SEGA" is written: the hardware locks up, and so does the machine here.
    fn vdp_locked(&mut self) -> bool {
        if self.model.tmss() && !self.tmss_unlocked {
            self.locked_up = true;
        }
        self.locked_up
    }

    /// MacDonald's rule for the VDP's mirrors: bits 21, 22 and 23 set as `110`, and bits 15-17 and 5-7 clear.
    fn vdp_valid(a: u32) -> bool {
        a & 0xE7_00E0 == 0xC0_0000
    }

    fn window_address(&self, a: u16) -> u32 {
        (self.z80_bank as u32) << 15 | (a as u32 & 0x7FFF)
    }
}

/// The Genesis's own devices with the attachment beside them: everything the 68000's and the Z80's buses reach, one
/// type for each configuration, so that each is compiled apart and reached through one pointer (Nephrite_Attachments.md
/// §4). It reads as the devices themselves.
pub(crate) struct Wired<A> {
    pub(crate) dev: Hw,
    pub(crate) att: A,
}

impl<A> std::ops::Deref for Wired<A> {
    type Target = Hw;
    #[inline(always)]
    fn deref(&self) -> &Hw {
        &self.dev
    }
}

impl<A> std::ops::DerefMut for Wired<A> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Hw {
        &mut self.dev
    }
}

impl<A: Attachment> Wired<A> {
    /// What the attachment answers at a byte or a word, None where the Genesis's own map does.
    #[inline(always)]
    fn asked8(&mut self, a: u32) -> Option<u8> {
        match self.att.read8(a, self.dev.clock) {
            Answer::Pass => None,
            Answer::Open => Some(self.dev.open8(a)),
            Answer::Value(v) => Some(v),
        }
    }

    #[inline(always)]
    fn asked16(&mut self, a: u32) -> Option<u16> {
        match self.att.read16(a, self.dev.clock) {
            Answer::Pass => None,
            Answer::Open => Some(self.dev.prefetch),
            Answer::Value(v) => Some(v),
        }
    }

    /// The VDP's slots, the line starts and the vertical interrupt up to `to`, in the order they fall.
    fn run_vdp(&mut self, to: u64) {
        loop {
            let next_line = self.line_begun + LINE;
            let mut t = next_line;
            let mut kind = Event::Line;
            if self.vdp.busy()
                && let Some(s) = self.next_slot(self.vdp.time)
                && s < t
            {
                (t, kind) = (s, Event::Slot);
            }
            if self.vdp.dma_fetch().is_some() {
                let f = self.vdp.fetch_at.max(self.vdp.time);
                if f < t {
                    (t, kind) = (f, Event::Fetch);
                }
            }
            if let Some(v) = self.vint_at.filter(|&v| v < t || (v == t && kind == Event::Line)) {
                (t, kind) = (v, Event::Vint);
            }
            if t > to {
                self.vdp.time = self.vdp.time.max(to);
                return;
            }
            self.vdp.time = t;
            if kind == Event::Fetch {
                let a = self.vdp.dma_fetch().expect("a transfer with room");
                let w = self.dma_read(a);
                self.vdp.dma_fetched(w);
                self.vdp.fetch_at = t + DMA_FETCH;
            } else if kind == Event::Slot {
                self.vdp.slot();
            } else if kind == Event::Vint {
                // The field changes with the frame interrupt, at H $001 (the board's odd flag, D-12).
                self.vdp.field_start();
                self.vint_at = None;
                self.vdp.vint_pending = true;
                self.z80_int = (t, t + Z80_INT);
            } else {
                self.dev.vdp.line_end(self.dev.line as usize);
                self.line_begun = next_line;
                self.line += 1;
                // A frame shortened under its current line (V30 cleared on an NTSC board) ends at once.
                if self.line >= self.vdp.lines() {
                    self.line = 0;
                    self.frame_done = true;
                }
                self.dev.vdp.line_start(self.dev.line);
                (self.vdp.cur_line, self.vdp.cur_line_start) = (self.line, self.line_begun);
                let line = self.line as usize;
                self.vdp.latch_line(line);
                if self.line == self.vdp.vint_line() {
                    self.vint_at = Some(self.line_begun + self.vdp.timing().vint);
                }
            }
        }
    }

    /// The 68000 held until `done`: the clock moved slot by slot.
    fn vdp_wait(&mut self, done: fn(&Vdp) -> bool) {
        self.run_vdp(self.clock);
        while !done(&self.vdp) {
            let next = self.next_slot(self.vdp.time).unwrap_or(self.line_begun + LINE);
            self.clock = self.clock.max(next);
            self.run_vdp(self.clock);
        }
    }

    /// One step of the 68000's hold during a transfer: the clock to the transfer's next bus read or slot.
    fn dma_hold(&mut self) {
        self.run_vdp(self.clock);
        let slot = self.next_slot(self.vdp.time).unwrap_or(self.line_begun + LINE);
        let next = if self.vdp.dma_fetch().is_some() { slot.min(self.vdp.fetch_at.max(self.vdp.time + 1)) } else { slot };
        self.clock = self.clock.max(next);
    }

    /// A word a transfer reads from the 68000's bus; the VDP's own addresses give nothing. An attachment may answer a
    /// transfer apart from the 68000, as the Sega CD's Word RAM does a word late.
    fn dma_read(&mut self, a: u32) -> u16 {
        if (0xC0_0000..=0xDF_FFFF).contains(&(a & 0xFF_FFFF)) {
            return 0;
        }
        let a = a & 0xFF_FFFE;
        match self.att.transfer16(a, self.dev.clock) {
            Answer::Pass => self.read16(a),
            Answer::Open => self.dev.prefetch,
            Answer::Value(v) => v,
        }
    }

    /// Observed Z80 catch-up loop supporting trace, HW events, CDL, and read breakpoints.
    #[allow(clippy::too_many_arguments)]
    fn catch_up_observed(
        &mut self,
        z80: &mut Z80,
        hooks: &mut emusen_native::debug::Hooks,
        z80_breakpoints: &[(i32, i32)],
        skip_z80: &mut bool,
        dbg: &mut crate::genesis::debugger::DebugState,
        z80_trace: bool,
        trace_flags: u32,
        read_watch: bool,
        read_break: bool,
        track_mem: bool,
    ) -> u32 {
        use crate::genesis::debugger::{Z80BUS_ID, Z80Watch, build_trace, check_z80_read_ahead, note_irq_event, raster_dot, z80_op_bytes, z80_reg_snapshot};
        use emusen_native::debug::{cdl, stop, trace_cfg, trace_rec};
        self.run_vdp(self.clock);
        self.att.run_to(self.dev.clock);
        if self.z80_reset {
            reset_z80(z80);
        }
        if self.z80_reset || self.z80_busreq {
            self.z80_clock = self.z80_clock.max(self.clock);
            return 0;
        }
        let cdl_on = dbg.cdl_any;
        let need_len = read_break || track_mem || z80_trace || cdl_on;
        while self.z80_clock < self.clock && !self.z80_busreq {
            if z80_trace && dbg.trace_ring.len() >= dbg.trace_cap {
                return stop::RING;
            }
            let at = z80.regs.pc as u32;
            let (from, to) = self.z80_int;
            let int_due = z80.regs.iff1 && !z80.regs.ei_pending && (from..to).contains(&self.z80_clock);
            let will_exec = !int_due && !z80.halted;
            let insn_len = if need_len && will_exec { z80_op_bytes(self, at as u16) } else { 0 };
            if will_exec && !*skip_z80 && read_break && check_z80_read_ahead(z80, self, hooks, insn_len) {
                return stop::READ;
            }
            let pre_clock = self.z80_clock;
            let pre_beam = if z80_trace {
                let (l, d, _) = raster_dot(self);
                (l, d)
            } else {
                (0, 0)
            };
            let pre_regs = if z80_trace && trace_flags & trace_cfg::REGISTERS != 0 { Some(z80_reg_snapshot(&z80.regs)) } else { None };
            let mut insn_bytes = [0u8; 8];
            if z80_trace && will_exec {
                for i in 0..insn_len as usize {
                    insn_bytes[i] = self.peek_z80((at as u16).wrapping_add(i as u16));
                }
            }
            let (step, call_kind, did_return, reads, read_count, writes, write_count) = {
                let mut watch = Z80Watch { hooks, breakpoints: z80_breakpoints, skip: skip_z80, call_kind: None, did_return: false };
                let mut dbus = DebugZ80Bus {
                    hw: self,
                    dbg,
                    pc: at,
                    fetch_left: insn_len,
                    track_mem,
                    reads: [(0, 0); 8],
                    read_count: 0,
                    writes: [(0, 0); 8],
                    write_count: 0,
                };
                let s = z80.step_observed(&mut dbus, &mut watch);
                (s, watch.call_kind, watch.did_return, dbus.reads, dbus.read_count, dbus.writes, dbus.write_count)
            };
            if let beryl_z80::Step::Observed(why) = step {
                return why;
            }
            if read_watch || cdl_on {
                for &(ra, rv) in &reads[..read_count] {
                    if read_watch {
                        hooks.note_read(Z80BUS_ID, ra as u32, rv, at);
                    }
                    if cdl_on {
                        dbg.mark_cdl(Z80BUS_ID, ra as u32, cdl::DATA_READ as u8);
                    }
                    if let Some((sp, off)) = self.resolve_z80(ra) {
                        if read_watch {
                            hooks.note_read(sp, off, rv, at);
                        }
                        if cdl_on {
                            dbg.mark_cdl(sp, off, cdl::DATA_READ as u8);
                        }
                    }
                }
            }
            let next_pc = z80.regs.pc as u32;
            if cdl_on {
                if will_exec {
                    dbg.mark_cdl(Z80BUS_ID, at, cdl::EXEC_OPCODE as u8);
                    if let Some((sp, off)) = self.resolve_z80(at as u16) {
                        dbg.mark_cdl(sp, off, cdl::EXEC_OPCODE as u8);
                    }
                    for i in 1..insn_len as u16 {
                        let ea = (at as u16).wrapping_add(i);
                        dbg.mark_cdl(Z80BUS_ID, ea as u32, cdl::EXEC_OPERAND as u8);
                        if let Some((sp, off)) = self.resolve_z80(ea) {
                            dbg.mark_cdl(sp, off, cdl::EXEC_OPERAND as u8);
                        }
                    }
                    for &(wa, _) in &writes[..write_count] {
                        dbg.mark_cdl(Z80BUS_ID, wa as u32, cdl::DATA_WRITE as u8);
                        if let Some((sp, off)) = self.resolve_z80(wa) {
                            dbg.mark_cdl(sp, off, cdl::DATA_WRITE as u8);
                        }
                    }
                    if let Some((_, target)) = call_kind {
                        dbg.mark_cdl(Z80BUS_ID, target, cdl::SUB_ENTRY as u8);
                        if let Some((sp, off)) = self.resolve_z80(target as u16) {
                            dbg.mark_cdl(sp, off, cdl::SUB_ENTRY as u8);
                        }
                    } else if !did_return && next_pc != ((at + insn_len as u32) & 0xFFFF) {
                        dbg.mark_cdl(Z80BUS_ID, next_pc, cdl::JUMP_TARGET as u8);
                        if let Some((sp, off)) = self.resolve_z80(next_pc as u16) {
                            dbg.mark_cdl(sp, off, cdl::JUMP_TARGET as u8);
                        }
                    }
                } else if let beryl_z80::Step::Interrupt(_) = step {
                    dbg.mark_cdl(Z80BUS_ID, next_pc, cdl::SUB_ENTRY as u8);
                    if let Some((sp, off)) = self.resolve_z80(next_pc as u16) {
                        dbg.mark_cdl(sp, off, cdl::SUB_ENTRY as u8);
                    }
                }
            }
            if let beryl_z80::Step::Interrupt(k) = step {
                note_irq_event(dbg, self, 1, k, next_pc);
            }
            if z80_trace && (will_exec || matches!(step, beryl_z80::Step::Interrupt(_))) {
                let mut tflags = 0u32;
                if matches!(step, beryl_z80::Step::Interrupt(_)) {
                    tflags |= trace_rec::INTERRUPT;
                } else if call_kind.is_some() {
                    tflags |= trace_rec::CALL | trace_rec::BRANCH_TAKEN;
                } else if did_return {
                    tflags |= trace_rec::RETURN | trace_rec::BRANCH_TAKEN;
                } else if next_pc != ((at + insn_len as u32) & 0xFFFF) {
                    tflags |= trace_rec::BRANCH_TAKEN;
                }
                let mem = if trace_flags & trace_cfg::MEMORY != 0 {
                    if write_count > 0 {
                        let (wa, wv) = writes[0];
                        let (sp, off) = self.resolve_z80(wa).unwrap_or((Z80BUS_ID, wa as u32));
                        Some((sp as u8, off as u64, wv as u64, trace_rec::MEM_WRITE))
                    } else if read_count > 0 {
                        let (ra, rv) = reads[0];
                        let (sp, off) = self.resolve_z80(ra).unwrap_or((Z80BUS_ID, ra as u32));
                        Some((sp as u8, off as u64, rv as u64, trace_rec::MEM_READ))
                    } else {
                        None
                    }
                } else {
                    None
                };
                let (rec_pc, rec_len) = if matches!(step, beryl_z80::Step::Interrupt(_)) { (next_pc as u64, 0) } else { (at as u64, insn_len) };
                dbg.trace_ring.push_back(build_trace(1, tflags, pre_clock, rec_pc, pre_beam.0, pre_beam.1, rec_len, insn_bytes, mem, pre_regs));
            }
        }
        0
    }

    /// The line events up to the present, then the Z80 to the same time.
    /// The VDP and the Z80 brought up to the 68000; an observer's stop ends it early with its reasons, else zero.
    #[inline(always)]
    fn catch_up<O: Observer>(&mut self, z80: &mut Z80, o: &mut O) -> u32 {
        self.run_vdp(self.clock);
        self.att.run_to(self.dev.clock);
        if self.z80_reset {
            reset_z80(z80);
        }
        if self.z80_reset || self.z80_busreq {
            self.z80_clock = self.z80_clock.max(self.clock);
            return 0;
        }
        let mut bus = Z80Bus(self);
        while bus.0.z80_clock < bus.0.clock && !bus.0.z80_busreq {
            if let beryl_z80::Step::Observed(why) = z80.step_observed(&mut bus, o) {
                return why;
            }
        }
        0
    }

    // ---- the 68000's map

    fn read8(&mut self, a: u32) -> u8 {
        let a = a & 0xFF_FFFF;
        match a {
            _ if let Some(v) = self.asked8(a) => v,
            0x00_0000..=0x3F_FFFF if self.io.jcart && crate::genesis::io::JCART_ADDRESSES.contains(&(a & !1)) => {
                let w = self.io.jcart_read(self.clock);
                if a & 1 == 0 { (w >> 8) as u8 } else { w as u8 }
            }
            0x00_0000..=0x3F_FFFF if self.cart.answers(a) => self.cart.read8(a),
            0xA0_0000..=0xA0_FFFF => {
                if self.has_z80_bus() {
                    self.z80_space_read(a as u16 & 0x7FFF, self.clock - Z80_AREA_LEAD - self.area_late)
                } else {
                    self.open8(a)
                }
            }
            0xA1_0000..=0xA1_001F => self.io.read(a, self.clock),
            0xA1_1100 => (self.open8(a) & 0xFE) | (!self.has_z80_bus()) as u8,
            0xC0_0000..=0xDF_FFFF => self.vdp_read8(a),
            0xE0_0000..=0xFF_FFFF => self.wram[a as usize & 0xFFFF],
            _ => self.open8(a),
        }
    }

    fn read16(&mut self, a: u32) -> u16 {
        let a = a & 0xFF_FFFE;
        match a {
            _ if let Some(v) = self.asked16(a) => v,
            0x00_0000..=0x3F_FFFF if self.io.jcart && crate::genesis::io::JCART_ADDRESSES.contains(&a) => self.io.jcart_read(self.clock),
            0x00_0000..=0x3F_FFFF if self.cart.answers(a) => self.cart.read16(a),
            0xA0_0000..=0xA0_FFFF if self.has_z80_bus() => {
                let b = self.read8(a) as u16;
                b << 8 | b
            }
            0xA1_0000..=0xA1_001F => {
                let b = self.io.read(a, self.clock) as u16;
                b << 8 | b
            }
            0xA1_1100 => (self.prefetch & !0x0100) | ((!self.has_z80_bus()) as u16) << 8,
            0xC0_0000..=0xDF_FFFF => self.vdp_read16(a),
            0xE0_0000..=0xFF_FFFF => (self.wram[a as usize & 0xFFFF] as u16) << 8 | self.wram[(a as usize & 0xFFFF) | 1] as u16,
            _ => self.prefetch,
        }
    }

    fn write8(&mut self, a: u32, v: u8) {
        let a = a & 0xFF_FFFF;
        match a {
            _ if self.att.write(a, (v as u16) << 8 | v as u16, if a & 1 == 0 { 0xFF00 } else { 0x00FF }, self.dev.clock) => {}
            // A byte reaches the J-Cart's TH on the odd address's lane only (argued: the games write words).
            0x00_0000..=0x3F_FFFF if self.io.jcart && crate::genesis::io::JCART_ADDRESSES.contains(&(a & !1)) => {
                if a & 1 != 0 {
                    self.dev.io.jcart_write(v as u16, self.dev.clock);
                }
            }
            0x00_0000..=0x3F_FFFF => self.cart.write8(a, v),
            0xA0_0000..=0xA0_FFFF => {
                if self.has_z80_bus() {
                    self.z80_space_write(a as u16 & 0x7FFF, v, self.clock - Z80_AREA_LEAD - self.area_late);
                }
            }
            0xA1_0000..=0xA1_001F => self.dev.io.write(a, v, self.dev.clock),
            0xA1_1100 => self.z80_busreq = v & 1 != 0,
            0xA1_1200 => self.set_z80_reset(v & 1 == 0),
            0xA1_30F0..=0xA1_30FF => self.cart.register(a, v),
            0xA1_4000..=0xA1_4003 => self.tmss_write(a, v),
            0xC0_0000..=0xDF_FFFF => self.vdp_write(a, (v as u16) << 8 | v as u16, self.clock),
            0xE0_0000..=0xFF_FFFF => self.wram[a as usize & 0xFFFF] = v,
            _ => {}
        }
    }

    fn write16(&mut self, a: u32, v: u16) {
        let a = a & 0xFF_FFFE;
        match a {
            _ if self.att.write(a, v, 0xFFFF, self.dev.clock) => {}
            0xA0_0000..=0xA0_FFFF => self.write8(a, (v >> 8) as u8),
            0xA1_1100 | 0xA1_1200 => self.write8(a, (v >> 8) as u8),
            0xC0_0000..=0xDF_FFFF => self.vdp_write(a, v, self.clock),
            0xE0_0000..=0xFF_FFFF => {
                self.wram[a as usize & 0xFFFF] = (v >> 8) as u8;
                self.wram[(a as usize & 0xFFFF) | 1] = v as u8;
            }
            0x00_0000..=0x3F_FFFF if self.io.jcart && crate::genesis::io::JCART_ADDRESSES.contains(&a) => self.dev.io.jcart_write(v, self.dev.clock),
            0x00_0000..=0x3F_FFFF => self.cart.write16(a, v),
            _ => {
                self.write8(a, (v >> 8) as u8);
                self.write8(a | 1, v as u8);
            }
        }
    }

    fn vdp_read16(&mut self, a: u32) -> u16 {
        if !Hw::vdp_valid(a) || self.vdp_locked() {
            return 0;
        }
        self.run_vdp(self.clock);
        if a & 0x1E < 4 {
            self.vdp_wait(Vdp::read_ready);
        }
        let (line, dot) = self.hv_point();
        match a & 0x1E {
            0x00 | 0x02 => self.vdp.read_data(),
            0x04 | 0x06 => (self.vdp.status(line, dot) & 0x03FF) | (self.prefetch & 0xFC00),
            0x08..=0x0E => self.vdp.hv(line, dot),
            _ => self.prefetch,
        }
    }

    fn vdp_read8(&mut self, a: u32) -> u8 {
        let w = self.vdp_read16(a & !1);
        if a & 1 == 0 { (w >> 8) as u8 } else { w as u8 }
    }

    /// A write to the VDP's ports at master clock `t`, the clock of the processor making it; the PSG at `$10`-`$17`
    /// takes the low byte.
    fn vdp_write(&mut self, a: u32, v: u16, t: u64) {
        if !Hw::vdp_valid(a) || self.vdp_locked() {
            return;
        }
        if (0x10..=0x17).contains(&(a & 0x1F)) {
            self.sound.psg_write(v as u8, t);
            return;
        }
        // The control port is taken where the HV counter is read, the data port at the cycle's end (D-26).
        self.run_vdp(if a & 0x1E >= 4 { self.clock - HV_LATE } else { self.clock });
        match a & 0x1E {
            0x00 | 0x02 => {
                let held = self.vdp.fifo_full();
                self.vdp_wait(|v| !v.fifo_full());
                if held {
                    self.clock += FIFO_RELEASE;
                    let next = self.start + (self.clock - self.start).div_ceil(M68K) * M68K;
                    while self.refresh_at < next {
                        let late = (self.refresh_at + REFRESH_BUSY).saturating_sub(next);
                        if late >= REFRESH_WAIT {
                            break;
                        }
                        (self.refresh_owed, self.refresh_at) = (late, self.refresh_at + REFRESH);
                    }
                }
                self.vdp.data(v);
            }
            0x04 | 0x06 => {
                let latch = self.vdp.regs[0] & 2;
                let was = self.vdp.bus_dma();
                self.vdp.control(v);
                self.vdp.fetch_at = self.clock;
                if !was && self.vdp.bus_dma() {
                    self.vdp.fetch_at += DMA_START;
                }
                if latch == 0 && self.vdp.regs[0] & 2 != 0 {
                    let (line, dot) = (self.line, self.dot());
                    self.vdp.latch_hv(line, dot);
                }
                // The 68000 is held from the write that started a transfer, but the hold yields at the frame's end
                // and goes on between instructions, so that a frame ends where its last line does.
                while self.vdp.bus_dma() && !self.frame_done {
                    self.dma_hold();
                    self.run_vdp(self.clock);
                }
            }
            _ => {}
        }
    }

    // ---- the Z80's space, as both processors reach it

    /// $0000-$7FFF of the Z80's space at master clock `t`, the clock of the processor reaching it: its RAM, the
    /// YM2612's four ports, the bank register, the VDP.
    fn z80_space_read(&mut self, a: u16, t: u64) -> u8 {
        match a {
            0x0000..=0x3FFF => self.zram[a as usize & 0x1FFF],
            0x4000..=0x5FFF => self.sound.ym_read(a & 3, t),
            0x7F00..=0x7F1F => {
                let w = self.vdp_read16(0xC0_0000 | (a as u32 & 0x1E));
                if a & 1 == 0 { (w >> 8) as u8 } else { w as u8 }
            }
            _ => 0xFF,
        }
    }

    fn z80_space_write(&mut self, a: u16, v: u8, t: u64) {
        match a {
            0x0000..=0x3FFF => self.zram[a as usize & 0x1FFF] = v,
            0x4000..=0x5FFF => self.sound.ym_write(a & 3, v, t),
            0x6000..=0x60FF => self.z80_bank = (self.z80_bank >> 1) | ((v as u16 & 1) << 8),
            0x7F00..=0x7F1F => self.vdp_write(0xC0_0000 | (a as u32 & 0x1F), (v as u16) << 8 | v as u16, t),
            _ => {}
        }
    }
}

/// RESET held: the Z80's state as its reset leaves it (PC, I, R, the flip-flops and the mode cleared; AF and SP set).
fn reset_z80(z80: &mut Z80) {
    let g = &mut z80.regs;
    (g.pc, g.i, g.r, g.iff1, g.iff2, g.im, g.ei_pending) = (0, 0, 0, false, false, 0, false);
    (g.af, g.sp) = (0xFFFF, 0xFFFF);
    z80.halted = false;
}

/// The 68000's bus: four clocks an access, after any stall the Z80's window left it.
pub(in crate::genesis) struct MainBus<'a, A>(pub &'a mut Wired<A>);

impl<A: Attachment> MainBus<'_, A> {
    /// A bus cycle to `a`: any refresh's wait that has come due, the Z80 area's extra clock, then four clocks.
    fn cycle(&mut self, a: u32) {
        let hw = &mut self.0.dev;
        let a = a & 0xFF_FFFF;
        // A wait on the VDP ends on one of the 68000's own clocks.
        hw.clock = hw.start + (hw.clock - hw.start).div_ceil(M68K) * M68K;
        let owed = std::mem::take(&mut hw.refresh_owed);
        if a < 0x80_0000 {
            hw.clock += owed;
        }
        if hw.clock >= hw.refresh_at {
            if a < 0x80_0000 {
                hw.clock += REFRESH_WAIT;
            }
            hw.refresh_at += (hw.clock - hw.refresh_at) / REFRESH * REFRESH + REFRESH;
        }
        if a >= 0xE0_0000 {
            hw.ram_refresh();
        }
        let z80 = (0xA0_0000..=0xA0_FFFF).contains(&a);
        let last = hw.refresh_at.checked_sub(REFRESH);
        hw.area_late = if z80 && last.is_some_and(|r| REFRESH_Z80_LATE.contains(&(hw.clock - r))) { M68K } else { 0 };
        let area = if z80 { Z80_AREA_WAIT } else { 0 };
        hw.clock += 4 * M68K + area + hw.area_late + std::mem::take(&mut hw.stall);
    }
}

impl<A: Attachment> MainBusTrait for MainBus<'_, A> {
    fn read(&mut self, a: Access) -> u16 {
        self.cycle(a.address);
        let v = match a.size {
            Size::Word => self.0.read16(a.address),
            Size::Byte => self.0.read8(a.address) as u16,
        };
        if a.function & 3 == 2 && a.size == Size::Word {
            self.0.prefetch = v;
        }
        v
    }

    fn write(&mut self, a: Access, v: u16) {
        self.cycle(a.address);
        match a.size {
            Size::Word => self.0.write16(a.address, v),
            Size::Byte => self.0.write8(a.address, v as u8),
        }
    }

    fn idle(&mut self, clocks: u32) {
        self.0.clock += clocks as u64 * M68K;
    }

    fn interrupt_level(&mut self) -> u8 {
        // Asked within an instruction too, by a MOVE before its store: the VDP as it stands at this clock.
        self.0.run_vdp(self.0.clock);
        self.0.vdp.level()
    }

    fn acknowledge(&mut self, _level: u8) -> Option<u8> {
        self.0.vdp.acknowledge();
        None
    }
}

/// Instrumented M68000 bus used exclusively inside `run_frame_observed`.
struct DebugMainBus<'a, A> {
    hw: &'a mut Wired<A>,
    dbg: &'a mut crate::genesis::debugger::DebugState,
    pc: u32,
    track_mem: bool,
    reads: [(u32, u8); 16],
    read_count: usize,
    writes: [(u32, u8); 16],
    write_count: usize,
    prog_words: u8,
    pc_rel_skip: u8,
    pc_rel_words: u8,
}

impl<A: Attachment> DebugMainBus<'_, A> {
    fn emit_hw(&mut self, category: u32, address: u32, value: u32, width: u8, flags: u8) {
        if self.dbg.event_categories & category == 0 {
            return;
        }
        let (scanline, dot, _) = crate::genesis::debugger::raster_dot(self.hw);
        self.dbg.push_hw(emusen_native::core::HwEvent {
            size: std::mem::size_of::<emusen_native::core::HwEvent>() as u32,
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

impl<A: Attachment> MainBusTrait for DebugMainBus<'_, A> {
    fn read(&mut self, a: Access) -> u16 {
        let v = MainBus(self.hw).read(a);
        let addr = a.address & 0xFF_FFFF;
        let is_data = match a.function & 3 {
            1 => true,
            2 if a.size == Size::Byte => true,
            2 => {
                if self.pc_rel_skip > 0 {
                    self.pc_rel_skip -= 1;
                    self.prog_words = self.prog_words.saturating_add(1);
                    false
                } else if self.pc_rel_words > 0 {
                    self.pc_rel_words -= 1;
                    true
                } else {
                    self.prog_words = self.prog_words.saturating_add(1);
                    false
                }
            }
            _ => false,
        };
        if is_data {
            if self.track_mem {
                match a.size {
                    Size::Byte => {
                        if self.read_count < self.reads.len() {
                            self.reads[self.read_count] = (addr, v as u8);
                            self.read_count += 1;
                        }
                    }
                    Size::Word => {
                        let ea = addr & 0xFF_FFFE;
                        if self.read_count + 2 <= self.reads.len() {
                            self.reads[self.read_count] = (ea, (v >> 8) as u8);
                            self.reads[self.read_count + 1] = (ea | 1, v as u8);
                            self.read_count += 2;
                        }
                    }
                }
            }
            if self.dbg.cdl_any {
                if let Some(src) = self.hw.resolve_m68k(addr) {
                    self.dbg.last_m68k_read = Some(src);
                }
            }
            if (0xC0_0000..=0xDF_FFFF).contains(&addr) && Hw::vdp_valid(addr) {
                let w = if a.size == Size::Word { 2 } else { 1 };
                self.emit_hw(emusen_native::debug::hw_event::PPU_READ, addr, v as u32, w, 0);
            }
        }
        v
    }

    fn write(&mut self, a: Access, v: u16) {
        use emusen_native::debug::{cdl, hw_event, hw_event_flag};
        let addr = a.address & 0xFF_FFFF;
        let is_vdp = (0xC0_0000..=0xDF_FFFF).contains(&addr) && Hw::vdp_valid(addr);
        let port = addr & 0x1E;
        let was_pending = self.hw.vdp.pending;
        let vdp_code = self.hw.vdp.code & 0x0F;
        let vdp_addr = self.hw.vdp.address as u32;
        let dma_launch = if is_vdp
            && !(0x10..=0x17).contains(&(addr & 0x1F))
            && (port == 4 || port == 6)
            && was_pending
            && self.hw.vdp.regs[1] & 0x10 != 0
            && v & 0x0080 != 0
        {
            let mode = self.hw.vdp.regs[23] >> 6;
            let src = ((self.hw.vdp.regs[23] as u32 & 0x7F) << 17) | ((self.hw.vdp.regs[22] as u32) << 9) | ((self.hw.vdp.regs[21] as u32) << 1);
            let len = ((self.hw.vdp.regs[20] as u32) << 8) | self.hw.vdp.regs[19] as u32;
            Some((mode, src, if len == 0 { 0x1_0000 } else { len }))
        } else {
            None
        };
        let ym_dac_write = (0xA0_4000..=0xA0_5FFF).contains(&addr)
            && self.hw.has_z80_bus()
            && (addr & 1 != 0)
            && self.hw.sound.ym.part == 0
            && self.hw.sound.ym.address == 0x2A;
        MainBus(self.hw).write(a, v);
        let width = if a.size == Size::Word { 2u8 } else { 1u8 };
        if self.track_mem {
            match a.size {
                Size::Byte => {
                    if self.write_count < self.writes.len() {
                        self.writes[self.write_count] = (addr, v as u8);
                        self.write_count += 1;
                    }
                }
                Size::Word => {
                    let ea = addr & 0xFF_FFFE;
                    if self.write_count + 2 <= self.writes.len() {
                        self.writes[self.write_count] = (ea, (v >> 8) as u8);
                        self.writes[self.write_count + 1] = (ea | 1, v as u8);
                        self.write_count += 2;
                    }
                }
            }
        }
        if ym_dac_write && self.dbg.cdl_any {
            if let Some((sp, off)) = self.dbg.last_m68k_read {
                self.dbg.mark_cdl(sp, off, cdl::PCM_AUDIO as u8);
            }
        }
        if is_vdp {
            if (0x10..=0x17).contains(&(addr & 0x1F)) {
                self.emit_hw(hw_event::APU, addr, (v & 0xFF) as u32, 1, 0);
            } else {
                let flags = if (port == 4 || port == 6) && was_pending { hw_event_flag::LATCH_SECOND as u8 } else { 0 };
                self.emit_hw(hw_event::PPU_WRITE, addr, v as u32, width, flags);
                if port == 0 || port == 2 {
                    match vdp_code {
                        1 => {
                            let off = vdp_addr & 0xFFFE;
                            self.emit_hw(hw_event::VRAM_WRITE, off, v as u32, 2, 0);
                            self.dbg.mark_cdl(VRAM_ID, off, cdl::DATA_WRITE as u8);
                            self.dbg.mark_cdl(VRAM_ID, off | 1, cdl::DATA_WRITE as u8);
                            let sat = ((self.hw.vdp.regs[5] & if self.hw.vdp.h40() { 0x7E } else { 0x7F }) as u32) << 9;
                            if off.wrapping_sub(sat) < 640 {
                                self.emit_hw(hw_event::OAM_WRITE, off.wrapping_sub(sat), v as u32, 2, 0);
                            }
                        }
                        3 => {
                            let off = vdp_addr & 0x7E;
                            self.emit_hw(hw_event::PALETTE_WRITE, off, v as u32, 2, 0);
                            self.dbg.mark_cdl(CRAM_ID, off, cdl::DATA_WRITE as u8);
                            self.dbg.mark_cdl(CRAM_ID, off | 1, cdl::DATA_WRITE as u8);
                        }
                        5 => {
                            let off = vdp_addr & 0x7E;
                            if off < 80 {
                                self.emit_hw(hw_event::VRAM_WRITE, off, v as u32, 2, 0);
                                self.dbg.mark_cdl(VSRAM_ID, off, cdl::DATA_WRITE as u8);
                                self.dbg.mark_cdl(VSRAM_ID, off | 1, cdl::DATA_WRITE as u8);
                            }
                        }
                        _ => {}
                    }
                }
                if let Some((mode, src, words)) = dma_launch {
                    self.emit_hw(hw_event::DMA, src, words, 2, 0);
                    if self.dbg.cdl_any && mode <= 1 {
                        let base = src & 0xFE_0000;
                        for i in 0..words.min(0x1_0000) {
                            let s = base | (src.wrapping_add(i * 2) & 0x1_FFFF);
                            self.dbg.mark_cdl(crate::genesis::debugger::M68KBUS_ID, s, cdl::DATA_READ as u8);
                            self.dbg.mark_cdl(crate::genesis::debugger::M68KBUS_ID, s | 1, cdl::DATA_READ as u8);
                            if let Some((sp, off)) = self.hw.resolve_m68k(s) {
                                self.dbg.mark_cdl(sp, off, cdl::DATA_READ as u8);
                                self.dbg.mark_cdl(sp, off + 1, cdl::DATA_READ as u8);
                            }
                        }
                    }
                }
            }
        } else if (0xA0_4000..=0xA0_5FFF).contains(&addr) && self.hw.has_z80_bus() {
            self.emit_hw(hw_event::APU, addr, v as u32, width, 0);
        } else if matches!(addr, 0xA1_1100 | 0xA1_1200 | 0xA1_30F0..=0xA1_30FF | 0xA1_4000..=0xA1_4003) {
            self.emit_hw(hw_event::MAPPER, addr, v as u32, width, 0);
        }
    }

    fn idle(&mut self, clocks: u32) {
        MainBus(self.hw).idle(clocks);
    }

    fn interrupt_level(&mut self) -> u8 {
        MainBus(self.hw).interrupt_level()
    }

    fn acknowledge(&mut self, level: u8) -> Option<u8> {
        MainBus(self.hw).acknowledge(level)
    }
}

/// Instrumented Z80 bus used exclusively inside `catch_up_observed`.
struct DebugZ80Bus<'a, A> {
    hw: &'a mut Wired<A>,
    dbg: &'a mut crate::genesis::debugger::DebugState,
    pc: u32,
    fetch_left: u8,
    track_mem: bool,
    reads: [(u16, u8); 8],
    read_count: usize,
    writes: [(u16, u8); 8],
    write_count: usize,
}

impl<A: Attachment> DebugZ80Bus<'_, A> {
    fn emit_hw(&mut self, category: u32, address: u32, value: u32) {
        if self.dbg.event_categories & category == 0 {
            return;
        }
        let (scanline, dot, _) = crate::genesis::debugger::raster_dot(self.hw);
        self.dbg.push_hw(emusen_native::core::HwEvent {
            size: std::mem::size_of::<emusen_native::core::HwEvent>() as u32,
            category,
            scanline,
            dot,
            address,
            value,
            pc: self.pc,
            processor: 1,
            channel: 0xFF,
            width: 1,
            flags: 0,
        });
    }
}

impl<A: Attachment> Z80BusTrait for DebugZ80Bus<'_, A> {
    fn fetch(&mut self, address: u16, refresh: u16) -> u8 {
        self.fetch_left = self.fetch_left.saturating_sub(1);
        Z80Bus(self.hw).fetch(address, refresh)
    }

    fn read(&mut self, address: u16) -> u8 {
        let v = Z80Bus(self.hw).read(address);
        if self.fetch_left > 0 {
            self.fetch_left -= 1;
        } else {
            if self.track_mem && self.read_count < self.reads.len() {
                self.reads[self.read_count] = (address, v);
                self.read_count += 1;
            }
            if self.dbg.cdl_any {
                if let Some(src) = self.hw.resolve_z80(address) {
                    self.dbg.last_z80_read = Some(src);
                }
            }
        }
        v
    }

    fn write(&mut self, address: u16, value: u8) {
        use emusen_native::debug::{cdl, hw_event};
        let dac_write = (0x4000..=0x5FFF).contains(&address)
            && (address & 1 != 0)
            && self.hw.sound.ym.part == 0
            && self.hw.sound.ym.address == 0x2A;
        Z80Bus(self.hw).write(address, value);
        if self.track_mem && self.write_count < self.writes.len() {
            self.writes[self.write_count] = (address, value);
            self.write_count += 1;
        }
        if dac_write && self.dbg.cdl_any {
            if let Some((sp, off)) = self.dbg.last_z80_read {
                self.dbg.mark_cdl(sp, off, cdl::PCM_AUDIO as u8);
            }
        }
        match address {
            0x4000..=0x5FFF => self.emit_hw(hw_event::APU, address as u32, value as u32),
            0x6000..=0x60FF => self.emit_hw(hw_event::MAPPER, address as u32, value as u32),
            0x7F10..=0x7F17 => self.emit_hw(hw_event::APU, address as u32, value as u32),
            0x7F00..=0x7F1F => self.emit_hw(hw_event::PPU_WRITE, address as u32, value as u32),
            _ => {}
        }
    }

    fn input(&mut self, port: u16) -> u8 {
        Z80Bus(self.hw).input(port)
    }
    fn output(&mut self, port: u16, value: u8) {
        Z80Bus(self.hw).output(port, value);
    }
    fn idle(&mut self, t: u32) {
        Z80Bus(self.hw).idle(t);
    }
    fn int_line(&mut self) -> bool {
        Z80Bus(self.hw).int_line()
    }
    fn nmi_edge(&mut self) -> bool {
        Z80Bus(self.hw).nmi_edge()
    }
    fn acknowledge(&mut self) -> u8 {
        Z80Bus(self.hw).acknowledge()
    }
}

/// The Z80's bus: its T-states on the master clock, and the window that reaches the 68000's.
pub(in crate::genesis) struct Z80Bus<'a, A>(pub &'a mut Wired<A>);

impl<A: Attachment> Z80Bus<'_, A> {
    fn t(&mut self, n: u32) {
        self.0.z80_clock += n as u64 * Z80_T;
    }

    fn read_any(&mut self, a: u16) -> u8 {
        if a < 0x8000 {
            let t = self.0.z80_clock;
            return self.0.z80_space_read(a, t);
        }
        self.0.z80_clock += WINDOW_Z80_WAIT;
        self.0.stall += WINDOW_68K_STALL;
        let addr = self.0.window_address(a);
        if (0xA0_0000..=0xA0_FFFF).contains(&addr) { 0xFF } else { self.0.read8(addr) }
    }

    fn write_any(&mut self, a: u16, v: u8) {
        if a < 0x8000 {
            let t = self.0.z80_clock;
            return self.0.z80_space_write(a, v, t);
        }
        self.0.z80_clock += WINDOW_Z80_WAIT;
        self.0.stall += WINDOW_68K_STALL;
        let addr = self.0.window_address(a);
        if !(0xA0_0000..=0xA0_FFFF).contains(&addr) {
            self.0.write8(addr, v);
        }
    }
}

impl<A: Attachment> Z80BusTrait for Z80Bus<'_, A> {
    fn fetch(&mut self, address: u16, _refresh: u16) -> u8 {
        self.t(4);
        self.read_any(address)
    }
    fn read(&mut self, address: u16) -> u8 {
        self.t(3);
        self.read_any(address)
    }
    fn write(&mut self, address: u16, value: u8) {
        self.t(3);
        self.write_any(address, value)
    }
    fn input(&mut self, _port: u16) -> u8 {
        self.t(4);
        0xFF
    }
    fn output(&mut self, _port: u16, _value: u8) {
        self.t(4);
    }
    fn idle(&mut self, t: u32) {
        self.t(t);
    }
    fn int_line(&mut self) -> bool {
        let (from, to) = self.0.z80_int;
        (from..to).contains(&self.0.z80_clock)
    }
    fn nmi_edge(&mut self) -> bool {
        false
    }
    fn acknowledge(&mut self) -> u8 {
        self.t(6);
        0xFF
    }
}

/// A DMA in four words: its kind, then its source, length and data or byte.
fn dma_words(d: crate::genesis::vdp::Dma) -> [u64; 4] {
    use crate::genesis::vdp::Dma;
    match d {
        Dma::None => [0, 0, 0, 0],
        Dma::Bus { source, left } => [1, source as u64, left as u64, 0],
        Dma::FillWait => [2, 0, 0, 0],
        Dma::Fill { data, left, started } => [3, started as u64, left as u64, data as u64],
        Dma::Copy { source, left, byte } => [4, source as u64, left as u64, byte.map_or(u64::MAX, u64::from)],
    }
}

fn dma_from(d: [u64; 4]) -> crate::genesis::vdp::Dma {
    use crate::genesis::vdp::Dma;
    match d[0] {
        1 => Dma::Bus { source: d[1] as u32 & 0xFF_FFFE, left: d[2] as u32 },
        2 => Dma::FillWait,
        3 => Dma::Fill { data: d[3] as u16, left: d[2] as u32, started: d[1] != 0 },
        4 => Dma::Copy { source: d[1] as u16, left: d[2] as u32, byte: (d[3] != u64::MAX).then_some(d[3] as u8) },
        _ => Dma::None,
    }
}

/// The words that have left the FIFO and not yet reached memory, at most 16: their count, then each one's time and
/// itself (code, the half-written flag, address and data).
const LANDING_WORDS: usize = 1 + 2 * 16;

fn landing_words(q: &std::collections::VecDeque<(u64, crate::genesis::vdp::Entry)>) -> [u64; LANDING_WORDS] {
    let mut w = [0u64; LANDING_WORDS];
    w[0] = q.len().min(16) as u64;
    for (i, (ready, e)) in q.iter().take(16).enumerate() {
        w[1 + 2 * i] = *ready;
        w[2 + 2 * i] = e.code as u64 | (e.half as u64) << 8 | (e.address as u64) << 16 | (e.data as u64) << 32;
    }
    w
}

fn landing_from(w: &[u64; LANDING_WORDS]) -> std::collections::VecDeque<(u64, crate::genesis::vdp::Entry)> {
    (0..(w[0] as usize).min(16))
        .map(|i| {
            let p = w[2 + 2 * i];
            (w[1 + 2 * i], crate::genesis::vdp::Entry { code: p as u8, half: p >> 8 & 1 != 0, address: (p >> 16) as u16, data: (p >> 32) as u16 })
        })
        .collect()
}

/// The line being drawn when a state was taken: its number plus one (0 for none) and how far it was drawn, its sprite
/// pixels and its latched scroll and window values, and the picture's size as the frame's line 0 took it. Its pixels
/// are not kept, being the picture's and not the machine's (a state must not depend on whether frames were drawn); a
/// loaded state draws them again from itself.
pub(in crate::genesis) struct OpenLine {
    open: [u16; 2],
    sprites: Vec<u8>,
    latch: (Vec<u8>, (u16, u16), [u8; 2]),
    /// None in a version 16 state, which did not hold it: the registers' size is taken, as line 0 would have read it.
    size: Option<[u16; 2]>,
}

/// Everything of the Genesis a state holds beyond its memories, read whole before any of it is applied.
pub(crate) struct Saved {
    cpu: M68000,
    z80: Z80,
    vdp: crate::genesis::vdp::VdpRegs,
    sat_cache: Vec<u8>,
    line_scroll: (Vec<u8>, (u16, u16)),
    line_window: [u8; 2],
    open_line: OpenLine,
    write_path: ([u64; 4], std::collections::VecDeque<(u64, crate::genesis::vdp::Entry)>),
    sound: Sound,
    sprite_buffer: Vec<u8>,
    io: crate::genesis::io::IoRegs,
    sram_reg: u8,
    /// None in a version 16 state, which did not hold it: the board is left idle.
    eeprom: Option<[u16; 11]>,
    banks: Option<[u8; 8]>,
    clock: u64,
    z80_clock: u64,
    z80_int: (u64, u64),
    line: u32,
    line_begun: u64,
    vint_at: Option<u64>,
    z80_bank: u16,
    prefetch: u16,
    z80_busreq: bool,
    z80_reset: bool,
    tmss_unlocked: bool,
    tmss: [u8; 4],
    locked_up: bool,
    stall: u64,
    refresh_owed: u64,
    refresh_at: u64,
    ram_refresh_at: u64,
}

impl<A> Genesis<A> {
    pub(crate) fn write_state(&self, w: &mut StateWriter) {
        use emusen_native::State;
        w.group("M68000", |w| self.cpu.write_state(w));
        w.group("Z80", |w| self.z80.write_state(w));
        let h = &self.hw;
        let v = h.vdp.regs_state();
        w.bytes("VdpRegisters", &v.regs);
        w.bools("VdpLatches", &[v.pending, v.read_ready, v.vint_pending, v.hint_pending, v.ext_pending]);
        w.u32("HvLatch", v.hv_latch.map_or(u32::MAX, u32::from));
        w.u8("VdpCode", v.code);
        w.u16("VdpAddress", v.address);
        w.u8("VdpLineCounter", v.hint_counter);
        let fifo: Vec<u16> = v.fifo.iter().flat_map(|e| [e.code as u16 | (e.half as u16) << 8, e.address, e.data]).collect();
        w.u16s("VdpFifo", &fifo);
        w.bytes("VdpFifoPointers", &[v.fifo_count, v.fifo_next]);
        w.u64s("VdpFifoReady", &h.vdp.fifo_at);
        w.u64s("VdpLanding", &landing_words(&h.vdp.landing));
        w.u16("VdpReadBuffer", v.read_buf);
        w.u64s("VdpDma", &dma_words(v.dma));
        w.u64s("VdpTimes", &[v.time, v.fetch_at]);
        w.bytes("SpriteCache", &h.vdp.sat_cache);
        w.bools("SpriteFlags", &v.sprite_flags);
        w.u16("VscrollLatch", v.vscroll_latch);
        w.bytes("Field", &[v.interlace, v.odd as u8]);
        w.bytes("SpriteLineBuffer", &h.vdp.sprite_buffer);
        w.bytes("LineVsram", &h.vdp.line_vsram);
        w.u16s("LineHscroll", &[h.vdp.line_hscroll.0, h.vdp.line_hscroll.1]);
        w.bytes("LineWindow", &h.vdp.line_window);
        w.u16s("OpenLine", &[h.vdp.open.map_or(0, |l| l as u16 + 1), h.vdp.span_x as u16]);
        w.bytes("OpenLineSprites", &h.vdp.span_sprites);
        w.bytes("OpenLineVsram", &h.vdp.span_latch.0);
        w.u16s("OpenLineScroll", &[h.vdp.span_latch.1.0, h.vdp.span_latch.1.1]);
        w.bytes("OpenLineWindow", &h.vdp.span_latch.2);
        // The size line 0 gave the frame, which a state taken after it and the width changed since cannot work out (Nephrite_Native.md §39).
        w.u16s("FrameSize", &[h.vdp.frame.width as u16, h.vdp.frame.height as u16]);
        let io = h.io.regs_state();
        w.bytes("IoData", &io.data);
        w.bytes("IoCtrl", &io.ctrl);
        w.bytes("IoTx", &io.tx);
        w.bytes("IoSctrl", &io.sctrl);
        w.bools("PadTh", &io.th);
        w.bytes("PadFalls", &io.falls);
        w.u64s("PadLastFall", &io.last_fall);
        w.bytes("Taps", &io.taps);
        w.u8("SramRegister", h.cart.sram_reg);
        w.bool("Mapper", h.cart.banks.is_some());
        w.bytes("MapperPages", &h.cart.banks.unwrap_or_default());
        if let Some(e) = &h.cart.eeprom {
            // A transfer under way when the state was taken (Nephrite_Native.md §39); the board's bytes are its SRAM space.
            w.u16s("EepromTransfer", &e.protocol());
        }
        w.u64s("Clocks", &[h.clock, h.z80_clock, h.z80_int.0, h.z80_int.1, h.line_begun, h.vint_at.unwrap_or(u64::MAX), h.stall, h.refresh_at, h.ram_refresh_at, h.refresh_owed]);
        w.u32("Line", h.line);
        w.u16("Z80Bank", h.z80_bank);
        w.u16("OpenBus", h.prefetch);
        w.bools("Lines", &[h.z80_busreq, h.z80_reset, h.tmss_unlocked, h.locked_up]);
        w.bytes("Tmss", &h.tmss);
        w.group("Sound", |w| h.sound.write_state(w));
    }

    /// The state of `version`, 16 to 18: 16 lacks `FrameSize` and `EepromTransfer` (Nephrite_Native.md §39.4), and 16
    /// and 17 hold two pads where 18 holds eight and the taps (§44.4).
    pub(crate) fn read_state(&self, r: &mut StateReader, version: i32) -> Result<Saved, Truncated> {
        use emusen_native::State;
        let mut cpu = self.cpu.clone();
        cpu.read_state(r)?;
        let mut z80 = self.z80.clone();
        z80.read_state(r)?;
        let mut v = crate::genesis::vdp::VdpRegs::default();
        r.bytes(&mut v.regs)?;
        let mut latches = [false; 5];
        r.bools(&mut latches)?;
        [v.pending, v.read_ready, v.vint_pending, v.hint_pending, v.ext_pending] = latches;
        let latch = r.u32()?;
        v.hv_latch = (latch != u32::MAX).then_some(latch as u16);
        v.code = r.u8()?;
        v.address = r.u16()?;
        v.hint_counter = r.u8()?;
        let mut fifo = [0u16; 12];
        r.u16s(&mut fifo)?;
        for (e, f) in v.fifo.iter_mut().zip(fifo.chunks(3)) {
            *e = crate::genesis::vdp::Entry { code: f[0] as u8, half: f[0] >> 8 != 0, address: f[1], data: f[2] };
        }
        let mut p = [0u8; 2];
        r.bytes(&mut p)?;
        [v.fifo_count, v.fifo_next] = [p[0].min(4), p[1] & 3];
        let mut fifo_at = [0u64; 4];
        r.u64s(&mut fifo_at)?;
        let mut landing = [0u64; LANDING_WORDS];
        r.u64s(&mut landing)?;
        v.read_buf = r.u16()?;
        let mut d = [0u64; 4];
        r.u64s(&mut d)?;
        v.dma = dma_from(d);
        let mut times = [0u64; 2];
        r.u64s(&mut times)?;
        [v.time, v.fetch_at] = times;
        let mut cache = vec![0u8; 320];
        r.bytes(&mut cache)?;
        r.bools(&mut v.sprite_flags)?;
        v.vscroll_latch = r.u16()?;
        let mut field = [0u8; 2];
        r.bytes(&mut field)?;
        (v.interlace, v.odd) = (field[0] & 3, field[1] != 0);
        let mut sprite_buffer = vec![0u8; 320];
        r.bytes(&mut sprite_buffer)?;
        let mut line_vsram = vec![0u8; 80];
        r.bytes(&mut line_vsram)?;
        let mut hs = [0u16; 2];
        r.u16s(&mut hs)?;
        let mut line_window = [0u8; 2];
        r.bytes(&mut line_window)?;
        let mut open = [0u16; 2];
        r.u16s(&mut open)?;
        let mut sprites = vec![0u8; 2 * crate::genesis::render::MAX_W];
        r.bytes(&mut sprites)?;
        let mut span_vsram = vec![0u8; 80];
        r.bytes(&mut span_vsram)?;
        let mut span_scroll = [0u16; 2];
        r.u16s(&mut span_scroll)?;
        let mut span_window = [0u8; 2];
        r.bytes(&mut span_window)?;
        let size = if version >= 17 {
            let mut size = [0u16; 2];
            r.u16s(&mut size)?;
            Some(size)
        } else {
            None
        };
        let mut io = crate::genesis::io::IoRegs::default();
        r.bytes(&mut io.data)?;
        r.bytes(&mut io.ctrl)?;
        r.bytes(&mut io.tx)?;
        r.bytes(&mut io.sctrl)?;
        // Before version 18 a state held the two ports' pads alone (Nephrite_Native.md §44.4): the others are at rest.
        let held = if version >= 18 { crate::genesis::io::PADS } else { 2 };
        io.th = [true; crate::genesis::io::PADS];
        r.bools(&mut io.th[..held])?;
        r.bytes(&mut io.falls[..held])?;
        r.u64s(&mut io.last_fall[..held])?;
        io.taps = [1, 1, 0, 1, 1, 0];
        if version >= 18 {
            r.bytes(&mut io.taps)?;
        }
        let sram_reg = r.u8()?;
        let mapper = r.bool()?;
        let mut pages = [0u8; 8];
        r.bytes(&mut pages)?;
        let eeprom = if self.hw.cart.eeprom.is_some() && version >= 17 {
            let mut e = [0u16; 11];
            r.u16s(&mut e)?;
            Some(e)
        } else {
            None
        };
        let mut c = [0u64; 10];
        r.u64s(&mut c)?;
        let line = r.u32()?;
        let z80_bank = r.u16()?;
        let prefetch = r.u16()?;
        let mut lines = [false; 4];
        r.bools(&mut lines)?;
        let mut tmss = [0u8; 4];
        r.bytes(&mut tmss)?;
        let mut sound = self.hw.sound.clone();
        sound.read_state(r)?;
        Ok(Saved {
            sound,
            cpu,
            z80,
            vdp: v,
            sat_cache: cache,
            line_scroll: (line_vsram, (hs[0], hs[1])),
            line_window,
            open_line: OpenLine { open, sprites, latch: (span_vsram, (span_scroll[0], span_scroll[1]), span_window), size },
            write_path: (fifo_at, landing_from(&landing)),
            sprite_buffer,
            io,
            sram_reg,
            eeprom,
            banks: mapper.then_some(pages),
            clock: c[0],
            z80_clock: c[1],
            z80_int: (c[2], c[3]),
            line_begun: c[4],
            vint_at: (c[5] != u64::MAX).then_some(c[5]),
            stall: c[6],
            refresh_owed: c[9],
            refresh_at: c[7],
            ram_refresh_at: c[8],
            line,
            z80_bank,
            prefetch,
            z80_busreq: lines[0],
            z80_reset: lines[1],
            tmss_unlocked: lines[2],
            locked_up: lines[3],
            tmss,
        })
    }

    pub(crate) fn check_state(&self, s: &Saved) -> bool {
        let saved_lines = crate::genesis::vdp::Vdp::lines_for(self.hw.vdp.pal, s.vdp.regs[1], s.vdp.interlace, s.vdp.odd);
        let o = &s.open_line;
        if o.open[0] != 0 && (o.open[0] as usize - 1) >= saved_lines as usize {
            return false;
        }
        if o.open[1] as usize > crate::genesis::render::MAX_W {
            return false;
        }
        if let Some(size) = o.size
            && (size[0] as usize > crate::genesis::render::MAX_W || size[1] as usize > crate::genesis::render::MAX_H)
        {
            return false;
        }
        if s.line >= saved_lines {
            return false;
        }
        if let Some(p) = s.eeprom {
            if p[0] > 2 || p[5] > 8 || p[8] > 7 {
                return false;
            }
            if let Some(e) = &self.hw.cart.eeprom
                && p[7] > e.size_mask()
            {
                return false;
            }
        }
        true
    }

    pub(crate) fn apply_state(&mut self, s: Saved) {
        self.cpu = s.cpu;
        self.z80 = s.z80;
        let h = &mut self.hw;
        h.vdp.set_regs_state(s.vdp);
        h.sound = s.sound;
        h.vdp.sat_cache = s.sat_cache;
        (h.vdp.line_vsram, h.vdp.line_hscroll) = s.line_scroll;
        h.vdp.line_window = s.line_window;
        (h.vdp.fifo_at, h.vdp.landing) = s.write_path;
        let o = s.open_line;
        (h.vdp.open, h.vdp.span_x) = ((o.open[0] != 0).then(|| o.open[0] as usize - 1), o.open[1] as usize);
        (h.vdp.span_sprites, h.vdp.span_latch) = (o.sprites, o.latch);
        match o.size {
            Some(size) => (h.vdp.frame.width, h.vdp.frame.height) = (size[0] as usize, size[1] as usize),
            None => h.vdp.size_frame(),
        }
        h.vdp.redraw_open_line();
        h.vdp.sprite_buffer = s.sprite_buffer;
        h.io.set_regs_state(s.io);
        h.cart.sram_reg = s.sram_reg;
        if let Some(e) = h.cart.eeprom.as_mut() {
            e.set_protocol(s.eeprom.unwrap_or(crate::genesis::eeprom::Eeprom::IDLE));
        }
        if h.cart.banks.is_some() {
            h.cart.banks = s.banks;
        }
        (h.clock, h.z80_clock, h.z80_int, h.line, h.line_begun, h.vint_at) = (s.clock, s.z80_clock, s.z80_int, s.line, s.line_begun, s.vint_at);
        (h.vdp.cur_line, h.vdp.cur_line_start) = (h.line, h.line_begun);
        h.prefetch = s.prefetch;
        (h.z80_bank, h.z80_busreq, h.z80_reset, h.tmss_unlocked, h.tmss, h.locked_up, h.stall, h.refresh_owed) =
            (s.z80_bank, s.z80_busreq, s.z80_reset, s.tmss_unlocked, s.tmss, s.locked_up, s.stall, s.refresh_owed);
        (h.refresh_at, h.ram_refresh_at) = (s.refresh_at, s.ram_refresh_at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_on_th_raises_level_2_and_latches_the_hv_counter() {
        let mut rom = vec![0u8; 0x400];
        rom[0..8].copy_from_slice(&[0, 0xFF, 0, 0, 0, 0, 2, 0]);
        let mut g = Genesis::new(Cart::new(rom, None, "SEGA GENESIS", ""), Model { overseas: true, pal: false, version: 0, model2: false });
        let hw = &mut g.hw;
        hw.vdp.regs[0] = 2;
        hw.vdp.regs[11] = 8;
        hw.device_th(0, false);
        assert_eq!(hw.vdp.level(), 0, "TH an input but the port's interrupt off");
        hw.io.write(0xA1_0009, 0x80, 0);
        hw.clock = 5 * LINE + 1000;
        hw.line = 5;
        hw.line_begun = 5 * LINE;
        hw.device_th(0, true);
        assert_eq!(hw.vdp.level(), 2);
        let latched = hw.vdp.hv(5, 1000);
        assert_eq!(hw.vdp.hv(100, 3000), latched, "the counter holds what TH latched");
        hw.vdp.acknowledge();
        assert_eq!(hw.vdp.level(), 0);
    }

    /// An attachment that answers one word apart to a transfer and to the 68000, as the Sega CD's Word RAM does.
    struct Apart;

    impl Attachment for Apart {
        fn read8(&mut self, _: u32, _: u64) -> Answer<u8> {
            Answer::Pass
        }
        fn read16(&mut self, a: u32, _: u64) -> Answer<u16> {
            if a == 0x20_0002 { Answer::Value(0x0304) } else { Answer::Pass }
        }
        fn transfer16(&mut self, a: u32, _: u64) -> Answer<u16> {
            if a == 0x20_0002 { Answer::Value(0x0102) } else { Answer::Pass }
        }
        fn write(&mut self, _: u32, _: u16, _: u16, _: u64) -> bool {
            false
        }
        fn run_to(&mut self, _: u64) {}
        fn sound(&mut self, _: u64) -> Option<&mut crate::interface::Steps> {
            None
        }
    }

    // The VDP's transfer asks the attachment's transfer, the 68000 its read, and both fall to the Genesis's map where it passes (Nephrite_Native.md §57).
    #[test]
    fn a_transfer_asks_the_attachment_apart_from_the_68000() {
        let model = Model { overseas: true, pal: false, version: 0, model2: false };
        let mut g = Genesis::with(Cart::new(vec![0x5Au8; 0x400], None, "SEGA GENESIS", ""), model, Apart);
        let hw = &mut g.hw;
        assert_eq!((hw.dma_read(0x20_0002), hw.read16(0x20_0002)), (0x0102, 0x0304));
        assert_eq!((hw.dma_read(0x00_0100), hw.read16(0x00_0100)), (0x5A5A, 0x5A5A), "the cartridge's, through the Genesis's map");
    }

    // The J-Cart's word at both its addresses, as Micro Machines 2 and Genesis Plus GX read it with players 3 and 4 holding Up and Right (Nephrite_Native.md §48.2).
    #[test]
    fn a_j_cart_gives_players_3_and_4_and_reads_back_th() {
        let model = Model { overseas: true, pal: false, version: 0, model2: false };
        let mut g = Genesis::new(Cart::new(vec![0u8; 0x10_0000], None, "SEGA GENESIS", "GM T-120096-50"), model);
        let hw = &mut g.hw;
        assert_eq!((hw.io.jcart, hw.io.players()), (true, 4));
        (hw.io.pads[2].buttons, hw.io.pads[3].buttons) = (1, 8);
        for at in crate::genesis::io::JCART_ADDRESSES {
            hw.write16(at, 0);
            assert_eq!((hw.read16(at), hw.read8(at), hw.read8(at + 1)), (0x33B2, 0x33, 0xB2), "{at:06X}, TH low");
            hw.write16(at, 0xFFFF);
            assert_eq!(hw.read16(at), 0x37FE, "{at:06X}, TH high");
        }
        hw.write8(0x38_FFFE, 0);
        assert_eq!(hw.read16(0x38_FFFE) & 0x40, 0x40, "a byte to the even address leaves TH");
        hw.write8(0x38_FFFF, 0);
        assert_eq!(hw.read16(0x38_FFFE), 0x33B2);
        let other = Genesis::new(Cart::new(vec![0x5Au8; 0x10_0000], None, "SEGA GENESIS", "GM T-120086-50"), model);
        assert_eq!((other.hw.io.players(), other.hw.cart.read16(0x38_FFFE)), (2, 0x5A5A), "a cartridge without one reads its ROM there");
    }

    // Nephrite_Disputes.md D-29: a place nothing answers at gives the word last fetched, both bytes; $A11100 its bit 0 too.
    #[test]
    fn an_unmapped_read_is_the_word_last_fetched() {
        let mut g = Genesis::new(Cart::new(vec![0u8; 0x400], None, "SEGA GENESIS", ""), Model { overseas: true, pal: false, version: 0, model2: false });
        let hw = &mut g.hw;
        hw.prefetch = 0x0801;
        assert_eq!((hw.read16(0x40_0000), hw.read8(0xA1_3000), hw.read8(0xA1_3001)), (0x0801, 0x08, 0x01));
        assert_eq!((hw.read16(0xA1_1100), hw.read8(0xA1_1101)), (0x0901, 0x01), "the Z80 running: bit 0 set");
        hw.z80_busreq = true;
        hw.z80_reset = false;
        assert_eq!(hw.read16(0xA1_1100), 0x0801, "the bus granted: bit 0 clear");
    }

    /// `mdboard.py`'s RAM loops, from the 68000's start as on the board: the start of each instruction's last read of
    /// the cartridge, which is its prefetch, made when the instruction ends.
    fn loop_fetches(name: &str, words: &[u16], count: usize) -> Vec<u32> {
        let mut code = vec![0x47F9, 0x00FF, 0x0100];
        for _ in 0..count {
            code.extend_from_slice(words);
        }
        code.push(0x60FE);
        let image = crate::genesis::pictures::program(&[0x8004, 0x8104, 0x8F02], &[], &code);
        let board = crate::genesis::board_bus::LOOPS.iter().find(|l| l.name == name).unwrap();
        let fnv = image.iter().fold(0x811C_9DC5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193));
        assert_eq!(fnv, board.image, "{name}: the program is not the one the board ran");
        let mut m = crate::machine::Machine::new(&image, crate::media::Media::read(&image));
        // The board's times count from its first cartridge read's strobe, which the refresh pending at the 68000's start
        // holds 14 master clocks after the first bus cycle, itself 98 into Nephrite's start.
        #[allow(irrefutable_let_patterns)]
        let crate::machine::Fitted::Md(g) = &mut m.fitted else { unreachable!("a cartridge") };
        let end = 0x222 + 2 * (words.len() * count) as u32;
        let mut ends = Vec::new();
        while g.cpu.regs.pc < end {
            let pc = g.cpu.regs.pc;
            let _: Step = g.cpu.step(&mut MainBus(&mut g.hw));
            if pc >= 0x222 {
                ends.push((g.hw.clock - START - 98 - REFRESH_WAIT - 4 * M68K) as u32);
            }
        }
        ends
    }

    /// The refreshes against the board (D-2): in loops of RAM reads, every instruction ends when the board's does.
    #[test]
    fn ram_loops_keep_the_boards_time_through_both_refreshes() {
        for (name, words, count) in [("ram-reads", &[0x3013][..], 400), ("ram-longs", &[0x2013][..], 300), ("ram-reads-3", &[0x3013, 0x4E71, 0x4E71, 0x4E71][..], 400)] {
            let board = &crate::genesis::board_bus::LOOPS.iter().find(|l| l.name == name).unwrap().fetches;
            let ends = loop_fetches(name, words, count);
            let last = *board.last().unwrap();
            let wrong: Vec<u32> = ends.iter().copied().filter(|t| *t < last && !board.contains(t)).collect();
            assert!(wrong.is_empty(), "{name}: {} of {} instructions end off the board's reads, the first at {:?}", wrong.len(), ends.len(), wrong.first());
        }
        // Six NOPs between reads: the board's one late refresh, a wait of four clocks where the rule gives three, at 2,366.
        let board = &crate::genesis::board_bus::LOOPS.iter().find(|l| l.name == "ram-reads-6").unwrap().fetches;
        let ends = loop_fetches("ram-reads-6", &[0x3013, 0x4E71, 0x4E71, 0x4E71, 0x4E71, 0x4E71, 0x4E71], 228);
        let first_wrong = ends.iter().find(|t| !board.contains(t));
        assert_eq!(first_wrong, Some(&2415), "ram-reads-6 keeps the board's time until its four-clock wait");
    }

    /// `mdboard.py rom-loop`: `add.w (a0)+,d1; cmp.l a0,d0; bcc.s`, 24 clocks by the manual, over the cartridge or the
    /// main RAM; each round's length in clocks, counted.
    fn rom_loop(base: u32) -> std::collections::BTreeMap<u64, usize> {
        let w = |v: &[u16]| v.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<u8>>();
        let mut r = vec![0xFFu8; 0x2000];
        r[0..8].copy_from_slice(&w(&[0x00FF, 0xFE00, 0x0000, 0x0200]));
        r[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
        let end = base + 0xFFFE;
        r[0x200..0x218].copy_from_slice(&w(&[0x46FC, 0x2700, 0x207C, (base >> 16) as u16, base as u16, 0x203C, (end >> 16) as u16, end as u16, 0x7200, 0xD258, 0xB088, 0x64FA]));
        let mut m = crate::machine::Machine::new(&r, crate::media::Media::read(&r));
        #[allow(irrefutable_let_patterns)]
        let crate::machine::Fitted::Md(g) = &mut m.fitted else { unreachable!("a cartridge") };
        let mut times = Vec::new();
        while times.len() < 4000 {
            let pc = g.cpu.regs.pc;
            let _: Step = g.cpu.step(&mut MainBus(&mut g.hw));
            if pc == 0x212 {
                times.push(g.hw.clock);
            }
        }
        let mut rounds = std::collections::BTreeMap::new();
        for p in times.windows(2).skip(10) {
            *rounds.entry((p[1] - p[0]) / M68K).or_insert(0) += 1;
        }
        rounds
    }

    /// D-2's first measurement, which the refreshes' rules were not fitted to: on the board 19.1% of the cartridge's
    /// rounds take 26 clocks, and of the RAM's 13.0% take 26, 16.2% 27 and 3.8% 29, the rest 24.
    #[test]
    fn the_refreshes_cost_the_boards_share_of_rounds() {
        let share = |rounds: &std::collections::BTreeMap<u64, usize>, k: u64| 100.0 * *rounds.get(&k).unwrap_or(&0) as f64 / rounds.values().sum::<usize>() as f64;
        let cartridge = rom_loop(0x1000);
        assert_eq!(cartridge.keys().copied().collect::<Vec<_>>(), [24, 26]);
        assert!((share(&cartridge, 26) - 19.1).abs() < 1.0, "{cartridge:?}");
        let ram = rom_loop(0xFF_0000);
        assert_eq!(ram.keys().copied().collect::<Vec<_>>(), [24, 26, 27, 29]);
        for (k, board) in [(26, 13.0), (27, 16.2), (29, 3.8)] {
            assert!((share(&ram, k) - board).abs() < 1.0, "{k} clocks: {ram:?}");
        }
    }

    #[test]
    fn corrupt_state_fields_are_rejected_and_ram_refresh_jumps_in_constant_time() {
        use emusen_native::ffi::StateMachine;
        let rom = crate::media::cartridge("SEGA GENESIS", "U", None);
        let mut m = crate::machine::Machine::new(&rom, crate::media::Media::read(&rom));
        let mut raw = vec![0u8; m.state_size()];
        m.save_state(&mut raw).unwrap();
        let (mut r, version) = emusen_native::shell::open_state(&raw, crate::state::STATE_MAGIC, |_| true).unwrap();
        let _ = r.u8().unwrap();
        let _ = r.i64().unwrap();
        for space in m.spaces().into_iter().filter(|s| !s.read_only) {
            let mut skip = vec![0u8; m.bytes(space.id).unwrap().len()];
            r.bytes(&mut skip).unwrap();
        }
        #[allow(irrefutable_let_patterns)]
        let crate::machine::Fitted::Md(g) = &mut m.fitted else { unreachable!("a cartridge") };
        let mut s = g.read_state(&mut r, version).unwrap();
        assert!(g.check_state(&s));

        let orig_open = s.open_line.open;
        s.open_line.open = [400, 0];
        assert!(!g.check_state(&s));
        s.open_line.open = [1, 321];
        assert!(!g.check_state(&s));
        s.open_line.open = orig_open;

        let orig_size = s.open_line.size;
        s.open_line.size = Some([321, 240]);
        assert!(!g.check_state(&s));
        s.open_line.size = orig_size;

        let orig_line = s.line;
        s.line = 400;
        assert!(!g.check_state(&s));
        s.line = orig_line;

        s.eeprom = Some([0, 0, 0, 0, 0, 9, 0, 0, 0, 0, 0]);
        assert!(!g.check_state(&s));

        g.hw.ram_refresh_at = 0;
        g.hw.clock = 10_000_000_000_000;
        g.hw.ram_refresh();
        assert!(g.hw.ram_refresh_at > g.hw.clock);
    }

    #[test]
    fn saved_vdp_mode_governs_line_validation_across_mode_transitions() {
        use emusen_native::ffi::StateMachine;
        let rom = crate::media::cartridge("SEGA GENESIS", "U", None);
        let save_with = |reg1: u8, interlace: u8, odd: bool, line: u32| -> Vec<u8> {
            let mut m = crate::machine::Machine::new(&rom, crate::media::Media::read(&rom));
            m.hw_mut().vdp.regs[1] = reg1;
            m.hw_mut().vdp.interlace = interlace;
            m.hw_mut().vdp.odd = odd;
            m.hw_mut().line = line;
            let mut raw = vec![0u8; m.state_size()];
            m.save_state(&mut raw).unwrap();
            raw
        };

        // (a) Valid NTSC odd-field interlace (line 262) and V30 (line 400) load into a 262-line machine.
        let mut target = crate::machine::Machine::new(&rom, crate::media::Media::read(&rom));
        assert_eq!(target.hw().vdp.lines(), 262);
        let odd_interlace = save_with(0, 1, true, 262);
        target.load_state(&odd_interlace).unwrap();
        assert_eq!(target.hw().line, 262);

        let mut target262 = crate::machine::Machine::new(&rom, crate::media::Media::read(&rom));
        let v30 = save_with(0x0C, 0, false, 400);
        target262.load_state(&v30).unwrap();
        assert_eq!(target262.hw().line, 400);

        // (b) Corrupt 262-line state (line 300) is rejected when loaded into a 512-line machine.
        let corrupt_262 = save_with(0, 0, false, 300);
        let mut target512 = crate::machine::Machine::new(&rom, crate::media::Media::read(&rom));
        target512.hw_mut().vdp.regs[1] |= 0x0C;
        assert_eq!(target512.hw().vdp.lines(), 512);
        assert!(matches!(target512.load_state(&corrupt_262), Err(crate::state::StateError::Corrupt)));
    }
}

