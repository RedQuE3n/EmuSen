//! The machine: the 65816 over the system bus, run a frame at a time by the master clock. The PPU, APU and the
//! S-CPU's other devices come with later stages; their memories are kept for the spaces and the state.

use emusen_native::SampleQueue;

use crate::bus::System;
use crate::cart::Cartridge;
use crate::cpu::{Cpu, Interrupt};
use crate::state::{STATE_MAGIC, STATE_VERSION, StateError, StateReader, StateResult, StateWriter, VENUS_MAGIC, VENUS_STATE_WORDS};

pub const SCREEN_WIDTH: usize = 256;
pub const SCREEN_HEIGHT: usize = 224;
pub const FRAME_BYTES: usize = SCREEN_WIDTH * SCREEN_HEIGHT * 4;
/// The S-DSP's output rate, nominal (VenusRT_Plan.md §5.3).
pub const DSP_RATE: i32 = 32_000;


/// The memory spaces by id, named as C# Venus's debug target names them (VenusRT_Plan.md §4.7).
pub const SPACE_NAMES: [&str; 8] = ["CpuBus", "IO", "WRAM", "VRAM", "CGRAM", "OAM", "SRAM", "APURAM"];

/// An image shorter than one 32 KiB bank, after any copier header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageTooShort(pub usize);

#[derive(Clone)]
pub struct Machine {
    pub cpu: Cpu,
    pub sys: System,
    /// B, Y, Select, Start, Up, Down, Left, Right, A, X, L, R from bit 0, per port; not in the state.
    pub pads: [u16; 2],
    pub samples: SampleQueue,
    /// The I flag the last interrupt check saw.
    pub i_checked: bool,
    /// WAI has just ended: the line that ended it is taken without waiting for another instruction's check.
    pub woke: bool,
    /// When set, every instruction and interrupt in the reference probe's 24-byte record; not in the state.
    pub trace: Option<Vec<u8>>,
    /// The battery RAM as the host last saved it, and whether it has changed since; not in the state.
    pub battery_copy: Vec<u8>,
    pub battery_changed: bool,
    /// An ST010 or ST011's on-chip RAM as the S-CPU reads it at $68:0000, the cartridge's battery; not in the state.
    pub st_battery: Vec<u8>,
    /// The host's cheat pokes, (space, address, value, compare), applied at each frame's end; not in the state.
    pub pokes: Vec<[u32; 4]>,
    /// The debugger's tables and logs, the frame it left open, the processor it last stopped on, the breakpoints of
    /// processors 1 and 2, and what the last step took (0 an instruction, 1 NMI, 2 IRQ); none of it in the state.
    pub hooks: emusen_native::debug::Hooks,
    pub debug_open: Option<u64>,
    pub debug_stopped: u32,
    pub debug_breakpoints: [Vec<(i32, i32)>; 2],
    pub took: u8,
    /// v1.20 trace, hardware events, raster stops, CDL bitmaps, and frame phase timing; not in the state.
    pub debug_v120: crate::debugger::DebugV120,
}

impl Machine {
    /// The cartridge from the image, and the CPU through its reset sequence (fullsnes: H=0, V=0 after /RESET).
    pub fn load_rom(image: &[u8]) -> Result<Machine, ImageTooShort> {
        let cart = Cartridge::new(image).ok_or(ImageTooShort(image.len()))?;
        Ok(Machine::with_cartridge(cart))
    }

    /// Fits a NEC DSP from its firmware image (8,192 or 53,248 bytes), mapped where the header's board puts it.
    pub fn attach_dsp(&mut self, firmware: &[u8]) -> bool {
        let Some(dsp) = crate::chips::necdsp::NecDsp::from_firmware(firmware) else { return false };
        let map = self.sys.cart.dsp_map(dsp.st);
        self.sys.cart.dsp = Some((crate::chips::dspengine::DspEngine::Lle(dsp), map));
        true
    }

    /// The player's SPC700 boot image in place of VenusRT's own program, from power-on (`EmuSen_Firmware.md` §0).
    pub fn attach_boot(&mut self, image: [u8; 64]) {
        self.sys.apu = crate::apu::smp::Smp::with_boot(self.sys.timing.pal, Some(image));
    }

    /// Fits VenusRT's open replacement for the program the cartridge names, where one exists (VenusRT_DspHle.md §7.1).
    pub fn attach_replacement(&mut self) -> bool {
        let Some(program) = self.sys.cart.nec_firmware().and_then(|(stem, _)| crate::chips::dsphle::Program::for_stem(stem)) else { return false };
        self.attach_replacement_as(program)
    }

    /// The replacement for `program` in the cartridge's DSP slot, whichever chip the cartridge names; for the oracle.
    pub fn attach_replacement_as(&mut self, program: crate::chips::dsphle::Program) -> bool {
        if self.sys.cart.nec_firmware().is_none() {
            return false;
        }
        let dsp = crate::chips::dspengine::DspEngine::replacement(program);
        let map = self.sys.cart.dsp_map(dsp.st());
        self.sys.cart.dsp = Some((dsp, map));
        true
    }

    /// What a candidate header's reset handler does in its first `instructions`: its writes to the I/O registers,
    /// and whether it ran into BRK, COP, STP or an opcode fetched from nothing (VenusRT_Disputes.md, D-4).
    pub fn reset_evidence(rom: &[u8], header: crate::cart::Header, instructions: u32) -> (u32, bool) {
        let mut m = Machine::with_cartridge(Cartridge::with_header(rom, header));
        for _ in 0..instructions {
            let at = ((m.cpu.pbr as u32) << 16) | m.cpu.pc as u32;
            let opcode = m.sys.read_value(at, false);
            if matches!(opcode, None | Some(0x00 | 0x02 | 0xDB)) {
                return (m.sys.io_writes, true);
            }
            m.step();
        }
        (m.sys.io_writes, false)
    }

    pub fn with_cartridge(cart: Cartridge) -> Machine {
        let mut m = Machine {
            cpu: Cpu::default(),
            sys: System::new(cart),
            pads: [0; 2],
            samples: SampleQueue::default(),
            i_checked: true,
            woke: false,
            trace: None,
            battery_copy: Vec::new(),
            battery_changed: false,
            st_battery: Vec::new(),
            pokes: Vec::new(),
            hooks: emusen_native::debug::Hooks::new(&[24, 16, 24]),
            debug_open: None,
            debug_stopped: 0,
            debug_breakpoints: [Vec::new(), Vec::new()],
            took: 0,
            debug_v120: crate::debugger::DebugV120::default(),
        };
        // The datasheet leaves SL uninitialised at power-on; $02 puts S at $01FF after the reset's three stack cycles.
        m.cpu.s = 0x0102;
        m.cpu.interrupt(&mut m.sys, Interrupt::Reset);
        m
    }

    /// The console's reset button. /RESET reaches the S-CPU, the PPUs, the S-SMP (fullsnes: "The SPC and DSP chips are
    /// started via same /RESET") and the cartridge's chips, which start again as at power-on, H=0 and V=0 included;
    /// the memories keep what they held: WRAM, VRAM, CGRAM, OAM, the APU's RAM, the cartridge's RAM, the SA-1's
    /// I-RAM, and a NEC DSP its firmware. The frame count carries on.
    pub fn reset(&mut self) {
        let old = &mut self.sys;
        let mut m = Machine::with_cartridge(Cartridge::with_header(&old.cart.rom, old.cart.header.clone()));
        m.sys.cart.sram.copy_from_slice(&old.cart.sram);
        m.sys.wram.copy_from_slice(&old.wram);
        m.sys.ppu.vram.copy_from_slice(&old.ppu.vram);
        m.sys.ppu.cgram.copy_from_slice(&old.ppu.cgram);
        m.sys.ppu.oam.copy_from_slice(&old.ppu.oam);
        if let Some((mut dsp, map)) = old.cart.dsp.take() {
            dsp.reset();
            m.sys.cart.dsp = Some((dsp, map));
        }
        if let (Some(a), Some(b)) = (&old.cart.sa1, m.sys.cart.sa1.as_mut()) {
            b.iram.copy_from_slice(&a.iram);
        }
        m.sys.apu = crate::apu::smp::Smp::with_boot(old.timing.pal, old.apu.boot_file.then_some(old.apu.boot));
        m.sys.apu.dsp.mute_mask = old.apu.dsp.mute_mask;
        m.sys.apu.ram.copy_from_slice(&old.apu.ram);
        m.sys.timing.frame = old.timing.frame;
        m.sys.patches = std::mem::take(&mut old.patches);
        m.pads = self.pads;
        m.samples = std::mem::take(&mut self.samples);
        m.trace = self.trace.take();
        m.battery_copy = std::mem::take(&mut self.battery_copy);
        m.battery_changed = self.battery_changed;
        m.st_battery = std::mem::take(&mut self.st_battery);
        m.pokes = std::mem::take(&mut self.pokes);
        m.hooks = self.hooks.clone();
        m.debug_breakpoints = std::mem::take(&mut self.debug_breakpoints);
        m.debug_v120 = std::mem::take(&mut self.debug_v120);
        *self = m;
    }

    pub fn total_frames(&self) -> i64 {
        self.sys.timing.frame as i64
    }

    /// To the next frame's first line.
    pub fn run_frame(&mut self) {
        let frame = self.sys.timing.frame;
        while self.sys.timing.frame == frame {
            self.step();
        }
        self.finish_frame();
    }

    /// The frame's end: every processor caught up to the S-CPU, and the frame's samples taken.
    pub(crate) fn finish_frame(&mut self) {
        self.sys.apu.run_to(self.sys.timing.clock);
        if let Some((dsp, _)) = self.sys.cart.dsp.as_mut() {
            dsp.run_to(self.sys.timing.clock);
        }
        self.sys.catch_up_sa1();
        for pair in self.sys.apu.out.chunks_exact(2) {
            self.samples.push_pair(pair[0], pair[1]);
        }
        self.sys.apu.out.clear();
    }

    /// Steps one S-CPU instruction or interrupt on the plain zero-overhead bus.
    pub fn step(&mut self) {
        self.step_inner::<false>();
    }

    /// Steps one S-CPU instruction or interrupt through `ObsBus` for debugger observation.
    pub(crate) fn step_observed(&mut self) {
        self.step_inner::<true>();
    }

    #[inline]
    fn step_inner<const OBS: bool>(&mut self) {
        self.sys.dev.pads = self.pads;
        // What the check saw is taken, though the final cycle cleared or disabled the line (D-10).
        let irq = self.sys.dev.irq_at_cycle;
        let nmi = self.sys.dev.nmi_at_cycle && self.sys.dev.nmi_pending;
        if self.cpu.waiting {
            if self.sys.dev.nmi_pending || self.sys.timing.irq_flag || self.sys.cart_irq {
                self.cpu.waiting = false;
                self.woke = true;
                let at = ((self.cpu.pbr as u32) << 16) | self.cpu.pc as u32;
                if OBS {
                    let mut bus = crate::bus::ObsBus(&mut self.sys);
                    crate::cpu::Bus::idle(&mut bus, at, 0);
                    crate::cpu::Bus::idle(&mut bus, at, 0);
                } else {
                    crate::cpu::Bus::idle(&mut self.sys, at, 0);
                    crate::cpu::Bus::idle(&mut self.sys, at, 0);
                }
            } else {
                if OBS {
                    self.cpu.step(&mut crate::bus::ObsBus(&mut self.sys));
                } else {
                    self.cpu.step(&mut self.sys);
                }
                self.instruction_end();
                return;
            }
        }
        if nmi || (self.sys.dev.nmi_pending && self.woke) {
            self.sys.dev.nmi_pending = false;
            self.record(0, 1);
            if OBS {
                self.cpu.interrupt(&mut crate::bus::ObsBus(&mut self.sys), Interrupt::Nmi);
            } else {
                self.cpu.interrupt(&mut self.sys, Interrupt::Nmi);
            }
            self.i_checked = true;
            self.woke = false;
            return;
        }
        if (irq || (self.woke && (self.sys.timing.irq_flag || self.sys.cart_irq))) && !self.i_checked && !self.cpu.stopped {
            self.record(0, 2);
            if OBS {
                self.cpu.interrupt(&mut crate::bus::ObsBus(&mut self.sys), Interrupt::Irq);
            } else {
                self.cpu.interrupt(&mut self.sys, Interrupt::Irq);
            }
            self.i_checked = true;
            self.woke = false;
            return;
        }
        self.woke = false;
        let at = ((self.cpu.pbr as u32) << 16) | self.cpu.pc as u32;
        let opcode = self.sys.read_value(at, false).unwrap_or(self.sys.mdr);
        let before = self.cpu.p & crate::cpu::flag::I != 0;
        self.record(opcode, 0);
        let clock = self.sys.timing.clock;
        if OBS {
            self.cpu.step(&mut crate::bus::ObsBus(&mut self.sys));
        } else {
            self.cpu.step(&mut self.sys);
        }
        self.instruction_end();
        if let Some(t) = &mut self.trace {
            let n = t.len();
            t[n - 4..].copy_from_slice(&((self.sys.timing.clock - clock) as u32).to_le_bytes());
        }
        let after = self.cpu.p & crate::cpu::flag::I != 0;
        self.i_checked = if matches!(opcode, 0x58 | 0x78 | 0x28 | 0xC2 | 0xE2) { before } else { after };
    }

    /// An S-CPU instruction's end: the cartridge's processor caught up, or with an SA-1 under a catch-up bound, every
    /// `sa1_every`th instruction; the debugger's observed frames always catch up (VenusRT_Native.md §58).
    #[inline]
    fn instruction_end(&mut self) {
        let s = &mut self.sys;
        if s.sa1_every > 1 && self.debug_open.is_none() && s.cart.sa1.is_some() {
            s.sa1_since += 1;
            if s.sa1_since < s.sa1_every {
                return;
            }
        }
        s.catch_up_sa1();
    }

    /// The probe's CPU trace record (EmuSen_Debugging_Tools_Reference_v5.md §3.40): address, opcode, kind, A, X, Y, S, D,
    /// DBR, P, E, and the instruction's master clocks, filled in after it.
    fn record(&mut self, opcode: u8, kind: u8) {
        self.took = kind;
        let c = self.cpu;
        if let Some(t) = &mut self.trace {
            let pc = ((c.pbr as u32) << 16) | c.pc as u32;
            t.extend_from_slice(&pc.to_le_bytes());
            t.extend_from_slice(&[opcode, kind]);
            for v in [c.a, c.x, c.y, c.s, c.d] {
                t.extend_from_slice(&v.to_le_bytes());
            }
            t.extend_from_slice(&[c.dbr, c.p, c.e as u8, 0, 0, 0, 0, 0]);
        }
    }

    pub fn vram_bytes(&self) -> Vec<u8> {
        self.sys.ppu.vram.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    pub fn cgram_bytes(&self) -> Vec<u8> {
        self.sys.ppu.cgram.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    fn write_state(&self, w: &mut StateWriter) {
        let c = &self.cpu;
        let t = &self.sys.timing;
        w.u32("Magic", STATE_MAGIC);
        w.i32("Version", STATE_VERSION);
        w.group("Cpu", |w| {
            for (n, v) in [("A", c.a), ("X", c.x), ("Y", c.y), ("S", c.s), ("D", c.d), ("PC", c.pc)] {
                w.u16(n, v);
            }
            w.u8("DBR", c.dbr);
            w.u8("PBR", c.pbr);
            w.u8("P", c.p);
            w.bool("E", c.e);
            w.bool("Waiting", c.waiting);
            w.bool("Stopped", c.stopped);
        });
        w.group("Timing", |w| {
            w.u64("Clock", t.clock);
            w.u16("Line", t.line);
            w.u16("LineClock", t.line_clock);
            w.bool("Field", t.field);
            w.u64("Frame", t.frame);
            w.bool("Refreshed", t.refreshed);
            w.bool("VBlank", t.vblank);
            w.bool("NmiFlag", t.nmi_flag);
            w.u8("IrqMode", t.irq_mode);
            w.u16("HTime", t.htime);
            w.u16("VTime", t.vtime);
            w.bool("IrqFlag", t.irq_flag);
            w.bool("JoypadDue", t.joypad_due);
            w.bool("HdmaInitDone", t.hdma_init_done);
            w.bool("HdmaLineDone", t.hdma_line_done);
        });
        let d = &self.sys.dev;
        w.group("Devices", |w| {
            w.u8("Nmitimen", d.nmitimen);
            w.bool("NmiSeen", d.nmi_seen);
            w.bool("NmiPending", d.nmi_pending);
            w.bool("IChecked", self.i_checked);
            for (n, v) in [("WrMpyA", d.wrmpya), ("WrMpyB", d.wrmpyb), ("WrDivB", d.wrdivb)] {
                w.u8(n, v);
            }
            for (n, v) in [("WrDiv", d.wrdiv), ("RdDiv", d.rddiv), ("RdMpy", d.rdmpy)] {
                w.u16(n, v);
            }
            w.u8("Math", d.math as u8);
            w.u32("Shifter", d.shifter);
            w.u8("MathStep", d.math_step);
            w.bool("MathFresh", d.math_fresh);
            for (n, v) in [("DmaPending", d.dma_pending), ("DmaWait", d.dma_wait), ("HdmaActive", d.hdma_active), ("HdmaTransfer", d.hdma_transfer)] {
                w.u8(n, v);
            }
            w.u8("HdmaStage", d.hdma_stage);
            w.u8("HdmaSel", d.hdma_sel);
            w.u16s("Joy", &d.joy);
            w.u64("JoyBusyUntil", d.joy_busy_until);
            w.bool("Strobe", d.strobe);
            w.u16s("Shift", &d.shift);
            w.bool("NmiAtCycle", d.nmi_at_cycle);
            w.bool("NmiHold", d.nmi_hold);
            w.bool("IrqAtCycle", d.irq_at_cycle);
            w.bool("Woke", self.woke);
        });
        let a = &self.sys.apu;
        w.group("Apu", |w| {
            w.u16("Pc", a.cpu.pc);
            w.u8("A", a.cpu.a);
            w.u8("X", a.cpu.x);
            w.u8("Y", a.cpu.y);
            w.u8("Sp", a.cpu.sp);
            w.u8("Psw", a.cpu.psw);
            w.bool("Stopped", a.cpu.stopped);
            w.u8("Test", a.test);
            w.u8("Control", a.control);
            w.u8("DspAddress", a.dsp_address);
            w.bytes("Dsp", &a.dsp.regs);
            let mut core = [0u8; crate::apu::dsp::PACKED_BYTES];
            a.dsp.pack(&mut core);
            w.bytes("DspCore", &core);
            w.bytes("ToApu", &a.to_apu);
            w.bytes("ToCpu", &a.to_cpu);
            w.bytes("PortQueues", &a.pack_ports());
            w.bytes("Aux", &a.aux);
            for (i, t) in a.timers.iter().enumerate() {
                w.bytes(["Timer0", "Timer1", "Timer2"][i], &[t.divider, t.stage, t.out]);
            }
            w.u64("Cycles", a.cycles);
            w.u16s("Prescale", &a.prescale);
        });
        if let Some((dsp, _)) = &self.sys.cart.dsp {
            w.group("Coprocessor", |w| {
                w.u8("DspEngine", dsp.tag());
                w.bytes(if dsp.tag() == 0 { "NecDsp" } else { "DspHle" }, &dsp.pack());
            });
        }
        if let Some(sa1) = &self.sys.cart.sa1 {
            w.group("Coprocessor", |w| {
                w.bytes("Sa1", &sa1.pack());
                w.bool("CartIrq", self.sys.cart_irq);
            });
        }
        if let Some(obc1) = &self.sys.cart.obc1 {
            w.group("Coprocessor", |w| w.bytes("Obc1", &obc1.regs));
        }
        if let Some(gsu) = &self.sys.cart.gsu {
            w.group("Coprocessor", |w| {
                w.bytes("Gsu", &gsu.pack());
                w.bool("CartIrq", self.sys.cart_irq);
            });
        }
        w.group("Bus", |w| {
            w.u8("Mdr", self.sys.mdr);
            w.u32("WramAddress", self.sys.wram_address);
            w.bool("FastRom", self.sys.fast_rom);
            w.bytes("Io", &self.sys.io);
            w.u16("PpuLine", self.sys.ppu_line);
        });
        let p = &self.sys.ppu;
        w.group("Ppu", |w| {
            w.bytes("Regs", &p.regs);
            w.u16("VramAddress", p.vram_address);
            w.u16("VramBuffer", p.vram_buffer);
            w.u8("CgramAddress", p.cgram_address);
            w.bool("CgramSecond", p.cgram_second);
            w.u8("CgramLow", p.cgram_low);
            w.u16("OamReload", p.oam_reload);
            w.bool("OamRotation", p.oam_rotation);
            w.u16("OamAddress", p.oam_address);
            w.u8("OamLow", p.oam_low);
            w.u16s("Hofs", &p.hofs);
            w.u16s("Vofs", &p.vofs);
            w.u8("BgOld", p.bg_old);
            w.u16("Ophct", p.ophct);
            w.u16("Opvct", p.opvct);
            w.bool("OphSecond", p.oph_second);
            w.bool("OpvSecond", p.opv_second);
            w.bool("Latched", p.latched);
            w.u8("Ppu1Mdr", p.ppu1_mdr);
            w.u8("Ppu2Mdr", p.ppu2_mdr);
            w.u16("Drawn", p.drawn);
            w.bool("RangeOver", p.range_over);
            w.bool("TimeOver", p.time_over);
            w.bytes("Fixed", &p.fixed);
            w.u8("MosaicRow", p.mosaic_row);
            w.u8("MosaicSize", p.mosaic_size);
            w.u16s("Mode7", &p.m7);
            w.u8("Mode7Old", p.m7_old);
        });
        w.bytes("Wram", &self.sys.wram);
        w.u16s("Vram", &p.vram);
        w.u16s("Cgram", &p.cgram);
        w.bytes("Oam", &p.oam);
        w.bytes("ApuRam", &self.sys.apu.ram);
        w.bytes("Sram", &self.sys.cart.sram);
    }

    fn read_state(&mut self, r: &mut StateReader, version: i32) -> StateResult {
        r.set_version(version);
        let c = &mut self.cpu;
        for v in [&mut c.a, &mut c.x, &mut c.y, &mut c.s, &mut c.d, &mut c.pc] {
            *v = r.u16()?;
        }
        c.dbr = r.u8()?;
        c.pbr = r.u8()?;
        c.p = r.u8()?;
        c.e = r.bool()?;
        c.waiting = r.bool()?;
        c.stopped = r.bool()?;
        let t = &mut self.sys.timing;
        t.clock = r.u64()?;
        t.line = r.u16()?;
        t.line_clock = r.u16()?;
        t.field = r.bool()?;
        t.frame = r.u64()?;
        t.refreshed = r.bool()?;
        t.vblank = r.bool()?;
        t.nmi_flag = r.bool()?;
        t.irq_mode = r.u8()? & 3;
        t.htime = r.u16()? & 0x1FF;
        t.vtime = r.u16()? & 0x1FF;
        t.irq_flag = r.bool()?;
        t.joypad_due = r.bool()?;
        t.hdma_init_done = r.bool()?;
        t.hdma_line_done = r.bool()?;
        let d = &mut self.sys.dev;
        d.nmitimen = r.u8()?;
        d.nmi_seen = r.bool()?;
        d.nmi_pending = r.bool()?;
        self.i_checked = r.bool()?;
        let d = &mut self.sys.dev;
        d.wrmpya = r.u8()?;
        d.wrmpyb = r.u8()?;
        d.wrdivb = r.u8()?;
        d.wrdiv = r.u16()?;
        d.rddiv = r.u16()?;
        d.rdmpy = r.u16()?;
        d.math = match r.u8()? {
            1 => crate::scpu::Math::Multiply,
            2 => crate::scpu::Math::Divide,
            _ => crate::scpu::Math::Idle,
        };
        d.shifter = r.u32()?;
        d.math_step = r.u8()?.min(16);
        d.math_fresh = r.bool()?;
        d.dma_pending = r.u8()?;
        d.dma_wait = r.u8()?;
        d.hdma_active = r.u8()?;
        d.hdma_transfer = r.u8()?;
        // Version 20 keeps a line's HDMA run between the cycle that saw H-blank and the run (D-40).
        if version >= 20 {
            d.hdma_stage = r.u8()?.min(2);
            d.hdma_sel = r.u8()?;
        } else {
            (d.hdma_stage, d.hdma_sel) = (0, 0);
        }
        r.u16s(&mut d.joy)?;
        d.joy_busy_until = r.u64()?;
        d.strobe = r.bool()?;
        r.u16s(&mut d.shift)?;
        d.nmi_at_cycle = r.bool()?;
        d.nmi_hold = r.bool()?;
        d.irq_at_cycle = r.bool()?;
        self.woke = r.bool()?;
        let a = &mut self.sys.apu;
        a.cpu.pc = r.u16()?;
        a.cpu.a = r.u8()?;
        a.cpu.x = r.u8()?;
        a.cpu.y = r.u8()?;
        a.cpu.sp = r.u8()?;
        a.cpu.psw = r.u8()?;
        a.cpu.stopped = r.bool()?;
        a.test = r.u8()?;
        a.control = r.u8()?;
        a.dsp_address = r.u8()?;
        r.bytes(&mut a.dsp.regs)?;
        let mut core = [0u8; crate::apu::dsp::PACKED_BYTES];
        r.bytes(&mut core)?;
        a.dsp.unpack(&core);
        a.out.clear();
        r.bytes(&mut a.to_apu)?;
        r.bytes(&mut a.to_cpu)?;
        let mut queues = [0u8; crate::apu::smp::PORT_BYTES];
        r.bytes(&mut queues)?;
        a.unpack_ports(&queues);
        r.bytes(&mut a.aux)?;
        for t in a.timers.iter_mut() {
            let mut b = [0u8; 3];
            r.bytes(&mut b)?;
            *t = crate::apu::smp::Timer { divider: b[0], stage: b[1], out: b[2] & 0x0F };
        }
        a.cycles = r.u64()?;
        r.u16s(&mut a.prescale)?;
        a.prescale = [a.prescale[0] % 384, a.prescale[1] % 48];
        a.gate_test = a.test;
        if let Some((dsp, _)) = self.sys.cart.dsp.as_mut() {
            // Version 17 had no tag, and only the low-level path.
            let saved = if version == 17 { 0 } else { r.u8()? };
            if saved != dsp.tag() {
                return Err(StateError::DspEngine { saved, running: dsp.tag() });
            }
            // Before 21 the replacement kept no DSP-2, ST010 or attitude state, and before 22 no DSP-1 projection
            // (VenusRT_Native.md §44.2, §48.1, §49.5).
            if saved == 1 && (version < 21 || version < 22 && dsp.dsp1_replacement()) {
                return Err(StateError::Version(version));
            }
            let mut packed = dsp.pack();
            r.bytes(&mut packed)?;
            dsp.unpack(&packed);
        }
        if let Some(sa1) = self.sys.cart.sa1.as_mut() {
            let mut packed = sa1.pack();
            r.bytes(&mut packed)?;
            sa1.unpack(&packed);
            self.sys.cart_irq = r.bool()?;
        }
        if let Some(obc1) = self.sys.cart.obc1.as_mut() {
            r.bytes(&mut obc1.regs)?;
        }
        if let Some(gsu) = self.sys.cart.gsu.as_mut() {
            let mut packed = gsu.pack();
            r.bytes(&mut packed)?;
            gsu.unpack(&packed);
            self.sys.cart_irq = r.bool()?;
        }
        self.sys.mdr = r.u8()?;
        self.sys.wram_address = r.u32()? & 0x1FFFF;
        self.sys.fast_rom = r.bool()?;
        r.bytes(&mut self.sys.io)?;
        self.sys.ppu_line = r.u16()?;
        let p = &mut self.sys.ppu;
        r.bytes(&mut p.regs)?;
        p.vram_address = r.u16()?;
        p.vram_buffer = r.u16()?;
        p.cgram_address = r.u8()?;
        p.cgram_second = r.bool()?;
        p.cgram_low = r.u8()?;
        p.oam_reload = r.u16()? & 0x1FF;
        p.oam_rotation = r.bool()?;
        p.oam_address = r.u16()? & 0x3FF;
        p.oam_low = r.u8()?;
        r.u16s(&mut p.hofs)?;
        r.u16s(&mut p.vofs)?;
        p.bg_old = r.u8()?;
        p.ophct = r.u16()?;
        p.opvct = r.u16()?;
        p.oph_second = r.bool()?;
        p.opv_second = r.bool()?;
        p.latched = r.bool()?;
        p.ppu1_mdr = r.u8()?;
        p.ppu2_mdr = r.u8()?;
        p.drawn = r.u16()?.min(256);
        p.range_over = r.bool()?;
        p.time_over = r.bool()?;
        r.bytes(&mut p.fixed)?;
        for c in p.fixed.iter_mut() {
            *c &= 0x1F;
        }
        p.mosaic_row = r.u8()? & 0x0F;
        p.mosaic_size = (r.u8()?).clamp(1, 16);
        r.u16s(&mut p.m7)?;
        p.m7_old = r.u8()?;
        let interlace = p.regs[0x33] & 1 != 0;
        r.bytes(&mut self.sys.wram)?;
        r.u16s(&mut p.vram)?;
        r.u16s(&mut p.cgram)?;
        r.bytes(&mut p.oam)?;
        r.bytes(&mut self.sys.apu.ram)?;
        r.bytes(&mut self.sys.cart.sram)?;
        self.sys.timing.interlace = interlace;
        let expected_apu = self.sys.timing.clock as u128 * self.sys.apu.ratio.0 as u128 / self.sys.apu.ratio.1 as u128;
        if self.sys.timing.line >= self.sys.timing.lines()
            || self.sys.timing.line_clock >= self.sys.timing.line_length()
            || expected_apu.abs_diff(self.sys.apu.cycles as u128) > 1_000_000
        {
            return Err(StateError::Corrupt);
        }
        self.sys.timing.schedule();
        self.debug_open = None;
        Ok(())
    }
}

impl emusen_native::ffi::StateMachine for Machine {
    type Error = StateError;
    /// A failed load changes nothing.
    fn load_state(&mut self, data: &[u8]) -> StateResult {
        let r = emusen_native::shell::load_state_into(self, data, STATE_MAGIC, |v| (17..=STATE_VERSION).contains(&v), Machine::read_state);
        // A state with C# Venus's magic is named as its engine's (VenusRT_Plan.md §4.5).
        if r == Err(StateError::Foreign(VENUS_MAGIC)) {
            emusen_native::core::detail(VENUS_STATE_WORDS);
        }
        r
    }
    emusen_native::state_write_methods!(write_state);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use emusen_native::ffi::StateMachine;

    /// A LoROM image whose reset runs `program` at $00:8000.
    pub fn rom(program: &[u8]) -> Vec<u8> {
        let mut image = vec![0xEAu8; 0x8000];
        image[..program.len()].copy_from_slice(program);
        image[0x7FC0..0x7FD5].copy_from_slice(b"VENUSRT MACHINE TEST ");
        image[0x7FD5] = 0x20;
        image[0x7FDC..0x7FE0].copy_from_slice(&[0xFF, 0xFF, 0x00, 0x00]);
        image[0x7FFC] = 0x00;
        image[0x7FFD] = 0x80;
        image
    }

    fn save(m: &Machine) -> Vec<u8> {
        let mut out = vec![0u8; m.state_size()];
        assert_eq!(m.save_state(&mut out), Ok(out.len()));
        out
    }

    #[test]
    fn a_copier_header_is_dropped_and_a_short_image_refused() {
        let mut copier = vec![0u8; 512];
        copier.extend(rom(&[]));
        assert_eq!(Machine::load_rom(&copier).unwrap().sys.cart.rom.len(), 0x8000);
        assert_eq!(Machine::load_rom(&[0; 0x7FFF]).err(), Some(ImageTooShort(0x7FFF)));
    }

    #[test]
    fn reset_takes_the_vector_and_a_frame_is_the_master_clock_s() {
        let mut m = Machine::load_rom(&rom(&[0x80, 0xFE])).unwrap();
        assert_eq!((m.cpu.pbr, m.cpu.pc, m.cpu.e), (0, 0x8000, true));
        m.run_frame();
        m.run_frame();
        assert_eq!(m.total_frames(), 2);
        assert!(m.sys.timing.clock >= 2 * 262 * 1364 - 4 - crate::bus::POWER_ON_AT as u64);
    }

    // Version 4: the CPU, the clock, the bus and the S-CPU's devices; the listing is its record (plan §5.6).
    #[test]
    fn the_version_17_layout_is_pinned() {
        let m = Machine::load_rom(&rom(&[])).unwrap();
        let layout = m.layout();
        assert!(layout.starts_with("0 4 u32 Magic\n4 4 i32 Version\n8 2 u16 Cpu.A\n"), "{layout}");
        assert!(layout.contains(" u64 Timing.Clock\n") && layout.contains(" u8[1024] Bus.Io\n") && layout.contains(" u16[32768] Vram\n"), "{layout}");
        assert!(layout.contains(" u8[64] Ppu.Regs\n") && layout.contains(" u16[256] Cgram\n"), "{layout}");
        assert_eq!(layout.lines().count(), 117, "{layout}");
        assert_eq!(m.state_size(), 265_371);
        assert_eq!(&save(&m)[..4], b"VNRT");
    }

    #[test]
    fn a_state_round_trips_and_a_refused_one_changes_nothing() {
        let mut m = Machine::load_rom(&rom(&[0xEE, 0x00, 0x10, 0x80, 0xFB])).unwrap();
        m.run_frame();
        let state = save(&m);
        let mut back = Machine::load_rom(&rom(&[0xEE, 0x00, 0x10, 0x80, 0xFB])).unwrap();
        back.load_state(&state).unwrap();
        assert_eq!(save(&back), state);
        back.run_frame();
        m.run_frame();
        assert_eq!(save(&back), save(&m));
        let mut venus = state.clone();
        venus[..4].copy_from_slice(&VENUS_MAGIC.to_le_bytes());
        assert_eq!(back.load_state(&venus), Err(StateError::Foreign(VENUS_MAGIC)));
        assert!(matches!(back.load_state(&state[..state.len() - 1]), Err(StateError::Truncated { .. })));
        emusen_native::shell::assert_header_refusals(&mut back, &state);
    }

    // A NEC DSP's registers and RAM travel in the state, in a group only its cartridges have.
    #[test]
    fn a_dsp_cartridges_state_round_trips() {
        let mut image = rom(&[0xAD, 0x00, 0xC0, 0x80, 0xFB]);
        image[0x7FC0 + 0x16] = 0x03;
        let mut m = Machine::load_rom(&image).unwrap();
        let mut firmware = vec![0u8; 8192];
        firmware[3..6].copy_from_slice(&[0xC0, 0x00, 0xC0]);
        assert!(m.attach_dsp(&firmware));
        m.run_frame();
        assert!(m.layout().contains(" Coprocessor.NecDsp\n"), "{}", m.layout());
        let state = save(&m);
        let mut back = Machine::load_rom(&image).unwrap();
        back.attach_dsp(&firmware);
        back.load_state(&state).unwrap();
        assert_eq!(save(&back), state);
        back.run_frame();
        m.run_frame();
        assert_eq!(save(&back), save(&m));
    }

    #[test]
    fn a_skipped_picture_leaves_the_machine_as_a_drawn_one_does() {
        // Draws through the ports and feeds every readable PPU port back into the machine, frame after frame.
        let program = [
            0xE2, 0x20, 0xA9, 0x0F, 0x8D, 0x00, 0x21, 0xA9, 0x01, 0x8D, 0x2C, 0x21, // SEP #$20; INIDISP=$0F; TM=1
            0x9C, 0x21, 0x21, 0xA9, 0x1F, 0x8D, 0x22, 0x21, 0x9C, 0x22, 0x21, // colour 0 = red
            0xA9, 0x80, 0x8D, 0x15, 0x21, // VMAIN: step on the high byte
            0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0x0D, 0x21, 0x8D, 0x18, 0x21, // loop: latch; OPHCT to scroll and VRAM
            0xAD, 0x3D, 0x21, 0x8D, 0x19, 0x21, 0xAD, 0x39, 0x21, 0x09, 0x1F, 0x8D, 0x22, 0x21, // OPVCT to VRAM; VRAM read to CGRAM
            0xAD, 0x3F, 0x21, 0x8D, 0x04, 0x21, 0xAD, 0x38, 0x21, 0x8D, 0x00, 0x10, // STAT78 to OAM; OAM read to WRAM
            0xE6, 0x10, 0xA5, 0x10, 0x8D, 0x00, 0x21, 0x80, 0xD1, // brightness and forced blank from a counter
        ];
        let mut drawn = Machine::load_rom(&rom(&program)).unwrap();
        let mut skipped = Machine::load_rom(&rom(&program)).unwrap();
        skipped.sys.ppu.skip = true;
        for frame in 0..6 {
            drawn.run_frame();
            skipped.run_frame();
            assert_eq!(save(&drawn), save(&skipped), "frame {frame}");
        }
        assert!(drawn.sys.ppu.picture().chunks_exact(4).any(|px| px[..3] != [0, 0, 0]));
        assert!(skipped.sys.ppu.picture().chunks_exact(4).all(|px| px[..3] == [0, 0, 0]));
        assert!(drawn.sys.ppu.vram.iter().any(|&w| w != 0) && drawn.sys.ppu.oam.iter().any(|&b| b != 0));
    }

    /// A machine idling on a LoROM loop whose S-DSP plays voice 0 at full volume on the left only, from a looping BRR block.
    fn left_only() -> Machine {
        let mut m = Machine::load_rom(&rom(&[0x80, 0xFE])).unwrap();
        m.run_frame();
        let a = &mut m.sys.apu;
        a.ram[0x100..0x104].copy_from_slice(&[0x00, 0x02, 0x00, 0x02]);
        a.ram[0x200] = 0xC3;
        a.ram[0x201..0x209].fill(0x77);
        for (r, v) in [(0x5D, 1), (0x00, 0x7F), (0x01, 0x00), (0x03, 0x10), (0x07, 0x7F), (0x0C, 0x7F), (0x1C, 0x7F), (0x6C, 0x20), (0x4C, 1)] {
            a.dsp.write(r, v);
        }
        m.samples.clear();
        m.samples.set_limit(1 << 20);
        m
    }

    fn drain(m: &mut Machine) -> Vec<i16> {
        let mut out = vec![0i16; m.samples.len()];
        let n = out.len() / 2;
        m.samples.drain(&mut out, n);
        out
    }

    // VenusRT_Native.md §69: a frame's end between the DSP's cycles 26 and 27 neither drops the left sample nor swaps the next frame's channels.
    #[test]
    fn every_stereo_sample_reaches_the_queue_whole_and_in_its_channels() {
        let mut m = left_only();
        let (start, first, mut torn) = (m.sys.apu.cycles, m.sys.apu.dsp.step as u64, 0);
        for _ in 0..300 {
            m.run_frame();
            torn += (m.sys.apu.dsp.step == 27) as u32;
        }
        let out = drain(&mut m);
        assert!(torn > 0, "no frame ended between cycles 26 and 27");
        assert!(out.chunks_exact(2).any(|p| p[0] > 0x1000), "the left channel is silent");
        assert_eq!(out.chunks_exact(2).filter(|p| p[1] != 0).count(), 0, "left samples in the right channel");
        let (ran, to_27) = (m.sys.apu.cycles - start, (27 + 32 - first) % 32);
        assert_eq!(out.len() as u64 / 2, (ran + 31 - to_27) / 32, "a sample lost");
    }

    // A state saved between cycles 26 and 27 carries the left sample, so the loaded machine sounds the same pair.
    #[test]
    fn a_state_saved_between_the_left_and_right_samples_keeps_the_pair() {
        let mut m = left_only();
        while m.sys.apu.dsp.step != 27 {
            m.run_frame();
        }
        drain(&mut m);
        let mut back = Machine::load_rom(&rom(&[0x80, 0xFE])).unwrap();
        back.load_state(&save(&m)).unwrap();
        back.samples.set_limit(1 << 20);
        m.run_frame();
        back.run_frame();
        assert_eq!(drain(&mut back), drain(&mut m));
    }

    #[test]
    fn corrupt_timing_line_or_apu_lag_is_rejected_without_mutating_machine() {
        let m = Machine::load_rom(&rom(&[0x80, 0xFE])).unwrap();
        let mut s = save(&m);
        let mut w = StateWriter::layout();
        m.write_state(&mut w);
        let text = w.into_layout();
        let offset_of = |name: &str| -> usize {
            let line = text.lines().find(|l| l.ends_with(name)).unwrap_or_else(|| panic!("missing {name}"));
            line.split(' ').next().unwrap().parse().unwrap()
        };
        let off_line = offset_of("Timing.Line");
        let off_clock = offset_of("Timing.LineClock");
        let mut target = Machine::load_rom(&rom(&[0x80, 0xFE])).unwrap();
        target.sys.timing.frame = 77;
        s[off_line..off_line + 2].copy_from_slice(&500u16.to_le_bytes());
        assert_eq!(target.load_state(&s), Err(StateError::Corrupt));
        assert_eq!(target.sys.timing.frame, 77);
        s = save(&m);
        s[off_clock..off_clock + 2].copy_from_slice(&2000u16.to_le_bytes());
        assert_eq!(target.load_state(&s), Err(StateError::Corrupt));
        assert_eq!(target.sys.timing.frame, 77);
    }
}
