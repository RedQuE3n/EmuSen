//! The S-CPU's devices: DMA and HDMA, NMI and the H/V IRQ, the multiply and divide unit, and the joypad ports, from
//! fullsnes ("SNES DMA Transfers", "SNES Maths Multiply/Divide", "SNES Controllers I/O Ports") and anomie's timing
//! document for their timing. See VenusRT_Native.md §13.

use crate::bus::{HDMA_AT, HDMA_INIT_AT, POWER_ON_AT, REFRESH, REFRESH_AT, System, irq_line_point};
/// The run's last step, which only ends it: 8 clocks, where anomie's documents give ~18 (D-40).
const HDMA_OVERHEAD: u16 = 8;
/// The clock a cycle's middle must reach for the cycle to see H-blank, as the console's HDMA tables fix it (D-40).
const HBLANK_AT: u16 = 1100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Math {
    #[default]
    Idle,
    Multiply,
    Divide,
}

#[derive(Clone, Debug, Default)]
pub struct Devices {
    pub nmitimen: u8,
    /// The CPU's NMI input as last seen, and the edge it latched; the machine takes the NMI between instructions.
    pub nmi_seen: bool,
    pub nmi_pending: bool,
    pub wrmpya: u8,
    pub wrmpyb: u8,
    pub wrdiv: u16,
    pub wrdivb: u8,
    pub rddiv: u16,
    pub rdmpy: u16,
    pub math: Math,
    /// The unit's internal shifter: WRMPYB moving left for a product, WRDIVB moving right for a quotient.
    pub shifter: u32,
    pub math_step: u8,
    /// The step the write that started the unit does not take.
    pub math_fresh: bool,
    /// $420B's channels waiting for their pause, and the CPU cycles until it.
    pub dma_pending: u8,
    pub dma_wait: u8,
    pub hdma_active: u8,
    pub hdma_transfer: u8,
    /// The line's run: 1 when a cycle saw H-blank with a channel enabled, 2 a cycle later with the channels it runs (D-40).
    pub hdma_stage: u8,
    pub hdma_sel: u8,
    /// $4218-$421F, the auto-read's busy end, the manual strobe and the two ports' shift registers.
    pub joy: [u16; 4],
    pub joy_busy_until: u64,
    pub strobe: bool,
    pub shift: [u16; 2],
    pub pads: [u16; 2],
    /// The interrupt lines as the final cycle of the instruction found them, which is what the CPU's check sees.
    pub nmi_at_cycle: bool,
    pub irq_at_cycle: bool,
    /// An NMI edge a $4200 write made, which the check at the very next cycle's start does not see (D-8).
    pub nmi_hold: bool,
    /// True only inside a $4200 write; not in the state.
    pub writing_nmitimen: bool,
}

/// The B-bus addresses of a DMA unit's bytes, by its mode.
const UNIT: [&[u8]; 8] = [&[0], &[0, 1], &[0, 0], &[0, 0, 1, 1], &[0, 1, 2, 3], &[0, 1, 0, 1], &[0, 0], &[0, 0, 1, 1]];

/// A pad's buttons in `PadButton` order, as the serial order puts them: B first into bit 15 (fullsnes's table).
pub fn serial(buttons: u16) -> u16 {
    (0..12).fold(0, |w, i| if buttons & (1 << i) != 0 { w | (0x8000 >> i) } else { w })
}

impl System {
    fn reg(&self, channel: usize, r: usize) -> u8 {
        self.io[0x300 + channel * 16 + r]
    }

    fn set_reg(&mut self, channel: usize, r: usize, v: u8) {
        self.io[0x300 + channel * 16 + r] = v;
    }

    fn reg16(&self, channel: usize, r: usize) -> u16 {
        self.reg(channel, r) as u16 | (self.reg(channel, r + 1) as u16) << 8
    }

    fn set_reg16(&mut self, channel: usize, r: usize, v: u16) {
        self.set_reg(channel, r, v as u8);
        self.set_reg(channel, r + 1, (v >> 8) as u8);
    }

    /// One byte between the buses, with DMA's own decode: the B-bus at $21xx, the A-bus never at $2100-$21FF,
    /// $4300-$437F or $420B/$420C, which read open bus and drop writes (fullsnes's DMA notes).
    fn move_byte(&mut self, a_address: u32, b: u8, to_b: bool) {
        let b_address = 0x2100 | b as u32;
        let a_blocked = a_address & 0x40_0000 == 0 && matches!(a_address as u16, 0x2100..=0x21FF | 0x4300..=0x437F | 0x420B | 0x420C);
        // WRAM cannot be on both buses at once: its port is not reached, and a read of it writes $00 (D-18).
        let a_is_wram = (a_address >> 16) & 0xFE == 0x7E || (a_address & 0x40_0000 == 0 && a_address as u16 <= 0x1FFF);
        if b == 0x80 && a_is_wram {
            if !to_b {
                self.write_value(a_address, 0);
            }
            return;
        }
        if !a_blocked {
            let at = self.timing.clock;
            self.hold_sa1(a_address, at + 4, at + 8);
        }
        if to_b {
            let v = if a_blocked { self.mdr } else { self.read_value(a_address, true).unwrap_or(self.mdr) };
            self.mdr = v;
            if self.obs.is_some() && !a_blocked {
                self.note_bus_read(a_address, v, false);
            }
            self.write_value(b_address, v);
        } else {
            let v = self.read_value(b_address, true).unwrap_or(self.mdr);
            self.mdr = v;
            if self.obs.is_some() {
                self.note_bus_read(b_address, v, false);
            }
            if !a_blocked {
                self.write_value(a_address, v);
            }
        }
    }

    /// The pause around a transfer: to a multiple of 8 master clocks first, then to a whole cycle of the speed the CPU
    /// resumes at, counted from the pause's start (anomie's DMA timing).
    fn align_before(&mut self) -> u64 {
        let start = self.timing.clock;
        // The DMA clock counts its 8-clock steps from the first frame's line 0, 132 clocks before the clock's zero (D-6).
        let to8 = 8 - ((start + POWER_ON_AT as u64) % 8) as u16;
        self.advance_paused(to8);
        start
    }

    fn align_after(&mut self, start: u64, resume: u16) {
        let elapsed = (self.timing.clock - start) as u16;
        let r = resume.max(1);
        let pad = r - (elapsed % r);
        self.advance_paused(pad);
    }

    /// Time with the CPU paused: the clock and its line events, but no math step and no CPU-side events.
    fn advance_paused(&mut self, clocks: u16) {
        self.timing.advance(clocks);
        self.after_clock();
    }

    fn run_dma(&mut self, resume: u16) {
        let start = self.align_before();
        self.advance_paused(8);
        for channel in 0..8 {
            if self.dev.dma_pending & (1 << channel) == 0 {
                continue;
            }
            self.advance_paused(8);
            let params = self.reg(channel, 0);
            let b = self.reg(channel, 1);
            let bank = (self.reg(channel, 4) as u32) << 16;
            let mut address = self.reg16(channel, 2);
            let mut count = self.reg16(channel, 5);
            if self.obs.is_some() {
                let beam = self.beam();
                if let Some(obs) = self.obs.as_mut() {
                    obs.in_dma = true;
                    obs.in_hdma = false;
                    obs.dma_channel = channel as u8;
                    if obs.event_categories & emusen_native::debug::hw_event::DMA != 0 {
                        obs.events.push(emusen_native::core::HwEvent {
                            size: std::mem::size_of::<emusen_native::core::HwEvent>() as u32,
                            category: emusen_native::debug::hw_event::DMA,
                            scanline: beam.line as i32,
                            dot: beam.dot as i32,
                            address: 0x2100 | b as u32,
                            value: if count == 0 { 0x10000 } else { count as u32 },
                            pc: bank | address as u32,
                            processor: 0xFF,
                            channel: channel as u8,
                            width: 1,
                            flags: 0,
                        });
                    }
                }
            }
            let unit = UNIT[(params & 7) as usize];
            let step: i32 = match (params >> 3) & 3 {
                0 => 1,
                2 => -1,
                _ => 0,
            };
            let mut i = 0usize;
            let mut killed = false;
            loop {
                // The registers hold the DMA's progress as each byte moves, for an HDMA that takes the channel (D-17).
                self.set_reg16(channel, 2, address);
                self.set_reg16(channel, 5, count);
                self.hdma_if_due(resume);
                if self.dev.dma_pending & (1 << channel) == 0 {
                    killed = true;
                    break;
                }
                if !self.timing.refreshed && self.timing.line_clock >= REFRESH_AT {
                    self.timing.refreshed = true;
                    self.advance_paused(REFRESH);
                }
                self.move_byte(bank | address as u32, b.wrapping_add(unit[i % unit.len()]), params & 0x80 == 0);
                self.advance_paused(8);
                address = (address as i32 + step) as u16;
                count = count.wrapping_sub(1);
                i += 1;
                if count == 0 {
                    break;
                }
            }
            if !killed {
                self.set_reg16(channel, 2, address);
                self.set_reg16(channel, 5, 0);
            }
        }
        if let Some(obs) = self.obs.as_mut() {
            obs.in_dma = false;
            obs.in_hdma = false;
            obs.dma_channel = 0xFF;
        }
        self.dev.dma_pending = 0;
        self.io[0x20B] = 0;
        self.align_after(start, resume);
    }

    /// A CPU cycle's start: the init when due, and the line's run two cycles after the cycle whose middle saw H-blank
    /// with a channel enabled, with the channels enabled at the cycle between (D-40).
    fn hdma_at_cycle(&mut self, clocks: u16) {
        let t = &self.timing;
        if t.line == 0 && !t.hdma_init_done && t.line_clock >= HDMA_INIT_AT {
            self.hdma_init(clocks);
        }
        if self.timing.line >= 225 || self.timing.hdma_line_done {
            return;
        }
        match self.dev.hdma_stage {
            0 if self.timing.line_clock + 3 >= HBLANK_AT => {
                if self.dev.hdma_active & self.io[0x20C] != 0 {
                    self.dev.hdma_stage = 1;
                } else {
                    self.timing.hdma_line_done = true;
                }
            }
            1 => {
                self.dev.hdma_stage = 2;
                self.dev.hdma_sel = self.io[0x20C];
            }
            2 => {
                self.dev.hdma_stage = 0;
                let sel = self.dev.hdma_sel;
                self.hdma_line_of(clocks, sel);
            }
            _ => {}
        }
    }

    fn hdma_if_due(&mut self, resume: u16) {
        let t = &self.timing;
        if t.line == 0 && !t.hdma_init_done && t.line_clock >= HDMA_INIT_AT {
            self.hdma_init(resume);
        }
        let t = &self.timing;
        if t.line < 225 && !t.hdma_line_done && t.line_clock >= HDMA_AT {
            self.hdma_line(resume);
        }
    }

    /// The next entry of a channel's table: the line counter, and for indirect HDMA the data pointer.
    fn hdma_load(&mut self, channel: usize) -> u16 {
        let bank = (self.reg(channel, 4) as u32) << 16;
        let mut table = self.reg16(channel, 8);
        let ntrl = self.read_value(bank | table as u32, true).unwrap_or(self.mdr);
        table = table.wrapping_add(1);
        self.set_reg(channel, 0xA, ntrl);
        let mut cost = 0;
        if self.reg(channel, 0) & 0x40 != 0 && ntrl != 0 {
            let lo = self.read_value(bank | table as u32, true).unwrap_or(self.mdr);
            let hi = self.read_value(bank | table.wrapping_add(1) as u32, true).unwrap_or(self.mdr);
            table = table.wrapping_add(2);
            self.set_reg(channel, 5, lo);
            self.set_reg(channel, 6, hi);
            cost = 16;
        } else if self.reg(channel, 0) & 0x40 != 0 {
            // A terminator still loads the pointer's high byte, with the low byte cleared (D-14).
            let hi = self.read_value(bank | table as u32, true).unwrap_or(self.mdr);
            table = table.wrapping_add(1);
            self.set_reg(channel, 5, 0);
            self.set_reg(channel, 6, hi);
            cost = 8;
        }
        self.set_reg16(channel, 8, table);
        if ntrl == 0 {
            self.dev.hdma_active &= !(1 << channel);
        }
        self.dev.hdma_transfer |= 1 << channel;
        cost
    }

    /// V=0, H=6: every enabled channel reloads its table and first entry (anomie: ~18 clocks, 8 a direct channel,
    /// 24 an indirect one).
    fn hdma_init(&mut self, resume: u16) {
        self.timing.hdma_init_done = true;
        let enabled = self.io[0x20C];
        // No channel has ended yet; one enabled later in the frame transfers at once only if an init ran (fullsnes's
        // two cases of HDMA started mid-frame).
        self.dev.hdma_active = 0xFF;
        self.dev.hdma_transfer = if enabled == 0 { 0 } else { 0xFF };
        if enabled == 0 {
            return;
        }
        // The init takes its channels from a general DMA in progress or pending (D-17).
        self.dev.dma_pending &= !enabled;
        let start = self.align_before();
        self.advance_paused(HDMA_OVERHEAD);
        for channel in 0..8 {
            if enabled & (1 << channel) == 0 {
                continue;
            }
            let reload = self.reg16(channel, 2);
            self.set_reg16(channel, 8, reload);
            let cost = self.hdma_load(channel);
            self.advance_paused(8 + cost);
        }
        self.align_after(start, resume);
    }

    /// H=278 of a visible line: every transferring channel's unit, channel 0 first, then every active channel's counter,
    /// each step 8 clocks and a byte landing at its step's end (D-40, the referee's two phases).
    fn hdma_line(&mut self, resume: u16) {
        let sel = self.io[0x20C];
        self.hdma_line_of(resume, sel);
    }

    fn hdma_line_of(&mut self, resume: u16, sel: u8) {
        self.timing.hdma_line_done = true;
        self.dev.hdma_stage = 0;
        let active = self.dev.hdma_active & sel;
        if active == 0 {
            return;
        }
        let start = self.align_before();
        self.advance_paused(HDMA_OVERHEAD);
        for channel in 0..8 {
            if active & (1 << channel) == 0 {
                continue;
            }
            self.dev.dma_pending &= !(1 << channel);
            if self.dev.hdma_transfer & (1 << channel) != 0 {
                let params = self.reg(channel, 0);
                let b = self.reg(channel, 1);
                let indirect = params & 0x40 != 0;
                if self.obs.is_some() {
                    let beam = self.beam();
                    let src = if indirect {
                        ((self.reg(channel, 7) as u32) << 16) | self.reg16(channel, 5) as u32
                    } else {
                        ((self.reg(channel, 4) as u32) << 16) | self.reg16(channel, 8) as u32
                    };
                    if let Some(obs) = self.obs.as_mut() {
                        obs.in_dma = true;
                        obs.in_hdma = true;
                        obs.dma_channel = channel as u8;
                        if obs.event_categories & emusen_native::debug::hw_event::DMA != 0 {
                            obs.events.push(emusen_native::core::HwEvent {
                                size: std::mem::size_of::<emusen_native::core::HwEvent>() as u32,
                                category: emusen_native::debug::hw_event::DMA,
                                scanline: beam.line as i32,
                                dot: beam.dot as i32,
                                address: 0x2100 | b as u32,
                                value: UNIT[(params & 7) as usize].len() as u32,
                                pc: src,
                                processor: 0xFF,
                                channel: channel as u8,
                                width: UNIT[(params & 7) as usize].len() as u8,
                                flags: emusen_native::debug::hw_event_flag::HDMA as u8,
                            });
                        }
                    }
                }
                for &offset in UNIT[(params & 7) as usize] {
                    let a = if indirect {
                        let at = self.reg16(channel, 5);
                        self.set_reg16(channel, 5, at.wrapping_add(1));
                        ((self.reg(channel, 7) as u32) << 16) | at as u32
                    } else {
                        let at = self.reg16(channel, 8);
                        self.set_reg16(channel, 8, at.wrapping_add(1));
                        ((self.reg(channel, 4) as u32) << 16) | at as u32
                    };
                    self.advance_paused(8);
                    self.move_byte(a, b.wrapping_add(offset), params & 0x80 == 0);
                }
                if let Some(obs) = self.obs.as_mut() {
                    obs.in_dma = false;
                    obs.in_hdma = false;
                    obs.dma_channel = 0xFF;
                }
            }
        }
        for channel in 0..8 {
            if active & (1 << channel) == 0 {
                continue;
            }
            self.advance_paused(8);
            // The whole byte is decremented, so $00 becomes 127 lines with repeat and $80 127 without (D-39).
            let ntrl = self.reg(channel, 0xA).wrapping_sub(1);
            self.set_reg(channel, 0xA, ntrl);
            if ntrl & 0x80 != 0 { self.dev.hdma_transfer |= 1 << channel } else { self.dev.hdma_transfer &= !(1 << channel) }
            if ntrl & 0x7F == 0 {
                let cost = self.hdma_load(channel);
                self.advance_paused(cost);
            }
        }
        self.align_after(start, resume);
    }

    /// Before a CPU cycle of `clocks`: HDMA, the refresh, and a DMA whose pause has come.
    pub(crate) fn before_cycle(&mut self, clocks: u16) {
        self.hdma_at_cycle(clocks);
        if self.dev.dma_pending != 0 && self.dev.dma_wait > 0 {
            self.dev.dma_wait -= 1;
            if self.dev.dma_wait == 0 {
                self.run_dma(clocks);
                self.hdma_if_due(clocks);
            }
        }
        if !self.timing.refreshed && self.timing.line_clock >= REFRESH_AT {
            self.timing.refreshed = true;
            self.advance_paused(REFRESH);
        }
    }

    /// After any advance of the clock: the NMI edge, the joypad read's start, the vblank end of HDMA.
    pub(crate) fn after_clock(&mut self) {
        self.ppu.field = self.timing.field;
        while self.ppu_line != self.timing.line {
            // The frame the PPU's line is in may be the one before, a line longer or shorter than this one.
            let wrapped = self.timing.line < self.ppu_line;
            let last = if wrapped { 261 + (self.ppu_line > 261) as u16 } else { self.timing.lines() - 1 };
            let next = if self.ppu_line >= last { 0 } else { self.ppu_line + 1 };
            self.ppu.end_line(self.ppu_line, next);
            self.ppu_line = next;
        }
        let nmi = self.timing.nmi_flag && self.dev.nmitimen & 0x80 != 0;
        if nmi && !self.dev.nmi_seen {
            self.dev.nmi_pending = true;
            self.dev.nmi_hold = self.dev.writing_nmitimen;
        }
        self.dev.nmi_seen = nmi;
        if self.timing.vblank {
            self.dev.hdma_active = 0;
        }
        if self.timing.joypad_due {
            self.timing.joypad_due = false;
            if self.dev.nmitimen & 1 != 0 {
                for p in 0..2 {
                    self.dev.joy[p] = serial(self.dev.pads[p]);
                }
                self.dev.joy[2] = 0;
                self.dev.joy[3] = 0;
                self.dev.shift = [0xFFFF; 2];
                self.dev.joy_busy_until = self.timing.clock + 4224;
            }
        }
    }

    /// One CPU cycle's step of the unit, which the CPU clock drives (fullsnes), between a read's sampling and a write's
    /// latch in the same cycle, as jonasquinn's `muldiv_tests` notes and timing tests describe it: a product adds the shifter to RDMPY when RDDIV's low bit is set and shifts RDDIV right; a quotient
    /// shifts the divisor right, takes it from RDMPY when it fits and shifts the bit into RDDIV.
    pub(crate) fn math_tick(&mut self) {
        if self.dev.math_fresh {
            self.dev.math_fresh = false;
            return;
        }
        let d = &mut self.dev;
        match d.math {
            Math::Idle => return,
            Math::Multiply => {
                if d.rddiv & 1 != 0 {
                    d.rdmpy = d.rdmpy.wrapping_add(d.shifter as u16);
                }
                d.shifter <<= 1;
                d.rddiv >>= 1;
            }
            Math::Divide => {
                d.shifter >>= 1;
                let fits = d.rdmpy as u32 >= d.shifter;
                if fits {
                    d.rdmpy = (d.rdmpy as u32 - d.shifter) as u16;
                }
                d.rddiv = (d.rddiv << 1) | fits as u16;
            }
        }
        d.math_step += 1;
        if d.math_step == if d.math == Math::Multiply { 8 } else { 16 } {
            d.math = Math::Idle;
        }
    }

    /// The sound CPU's ports as its boot ROM presents them (fullsnes, "Uploader"): $BBAA until the CPU's $CC kick on
    /// port 0, then each port as last written, which is the boot ROM's acknowledge on port 0. Stage 4 replaces this.

    /// $4016-$4017 and $4200-$421F as the CPU reads them, or None for open bus.
    pub(crate) fn read_scpu(&mut self, offset: u16, side_effects: bool) -> Option<u8> {
        Some(match offset {
            0x4016 | 0x4017 => {
                let p = (offset & 1) as usize;
                let bit = (self.dev.shift[p] >> 15) as u8;
                if side_effects && !self.dev.strobe {
                    self.dev.shift[p] = (self.dev.shift[p] << 1) | 1;
                }
                let fixed = if p == 1 { 0x1C } else { 0 };
                (self.mdr & 0xE0) | fixed | bit
            }
            0x4211 => {
                let v = (if self.timing.irq_flag { 0x80 } else { 0 }) | (self.mdr & 0x7F);
                // A read ending within four clocks of the flag's setting leaves it set (D-10).
                let t = &self.timing;
                let h = if t.irq_mode == 2 { 0 } else { t.htime };
                let at = crate::bus::irq_line_point(h) % t.line_length();
                let held = t.irq_mode != 0 && t.line_clock >= at && t.line_clock < at + 4;
                if side_effects && !held {
                    self.timing.irq_flag = false;
                }
                v
            }
            0x4212 => {
                let busy = self.timing.clock < self.dev.joy_busy_until;
                (if self.timing.vblank { 0x80 } else { 0 }) | (if self.timing.hblank() { 0x40 } else { 0 }) | (self.mdr & 0x3E) | busy as u8
            }
            0x4214 => self.dev.rddiv as u8,
            0x4215 => (self.dev.rddiv >> 8) as u8,
            0x4216 => self.dev.rdmpy as u8,
            0x4217 => (self.dev.rdmpy >> 8) as u8,
            0x4218..=0x421F => {
                let w = self.dev.joy[((offset - 0x4218) / 2) as usize];
                if offset & 1 == 0 { w as u8 } else { (w >> 8) as u8 }
            }
            _ => return None,
        })
    }

    pub(crate) fn write_scpu(&mut self, offset: u16, value: u8) {
        match offset {
            0x4016 => {
                let strobe = value & 1 != 0;
                if strobe || self.dev.strobe {
                    self.dev.shift = [serial(self.dev.pads[0]), serial(self.dev.pads[1])];
                }
                self.dev.strobe = strobe;
            }
            0x4200 => {
                self.dev.writing_nmitimen = true;
                self.dev.nmitimen = value;
                // V-IRQ selected on its own line, past its point, is raised by the write (D-21).
                let t = &mut self.timing;
                if (value >> 4) & 3 == 2 && t.irq_mode != 2 && t.line == t.vtime && t.line_clock >= irq_line_point(0) {
                    t.irq_flag = true;
                }
                self.timing.irq_mode = (value >> 4) & 3;
                if self.timing.irq_mode == 0 {
                    self.timing.irq_flag = false;
                }
                self.after_clock();
                self.dev.writing_nmitimen = false;
            }
            0x4202 => self.dev.wrmpya = value,
            0x4203 => {
                self.dev.wrmpyb = value;
                self.dev.rdmpy = 0;
                if self.dev.math != Math::Multiply {
                    self.dev.rddiv = (value as u16) << 8 | self.dev.wrmpya as u16;
                    self.dev.shifter = value as u32;
                    self.dev.math = Math::Multiply;
                    self.dev.math_step = 0;
                }
            }
            0x4204 => self.dev.wrdiv = (self.dev.wrdiv & 0xFF00) | value as u16,
            0x4205 => self.dev.wrdiv = (self.dev.wrdiv & 0x00FF) | (value as u16) << 8,
            0x4206 => {
                self.dev.wrdivb = value;
                self.dev.rdmpy = self.dev.wrdiv;
                if self.dev.math != Math::Divide {
                    self.dev.shifter = (value as u32) << 16;
                    self.dev.math = Math::Divide;
                    self.dev.math_step = 0;
                }
            }
            0x4207 => self.timing.htime = (self.timing.htime & 0x100) | value as u16,
            0x4208 => self.timing.htime = (self.timing.htime & 0xFF) | ((value as u16 & 1) << 8),
            0x4209 => self.timing.vtime = (self.timing.vtime & 0x100) | value as u16,
            0x420A => self.timing.vtime = (self.timing.vtime & 0xFF) | ((value as u16 & 1) << 8),
            0x420B => {
                if value != 0 {
                    self.dev.dma_pending = value;
                    self.dev.dma_wait = 2;
                }
            }
            _ => {}
        }
        if (0x4200..=0x421F).contains(&offset) {
            self.io[(offset - 0x4000) as usize] = value;
        }
        self.timing.schedule();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cart::Cartridge;
    use crate::cpu::{Bus, pin};

    fn system() -> System {
        let mut rom = vec![0u8; 0x8000];
        rom[0x7FD5] = 0x20;
        System::new(Cartridge::new(&rom).unwrap())
    }

    // fullsnes: eight cycles a product, sixteen a quotient, division by zero giving $FFFF and the dividend.
    #[test]
    fn the_unit_finishes_in_its_documented_cycles() {
        let mut s = system();
        for (r, v) in [(0x4202, 200u8), (0x4203, 201)] {
            s.write(r, v, pin::VDA);
        }
        for _ in 0..7 {
            s.idle(0, 0);
        }
        assert_ne!(s.read_scpu(0x4216, false).unwrap() as u16 | (s.read_scpu(0x4217, false).unwrap() as u16) << 8, 40200);
        s.idle(0, 0);
        assert_eq!(s.read_scpu(0x4216, false).unwrap() as u16 | (s.read_scpu(0x4217, false).unwrap() as u16) << 8, 40200);
        for (r, v) in [(0x4204, 0x39u8), (0x4205, 0x30), (0x4206, 0)] {
            s.write(r, v, pin::VDA);
        }
        for _ in 0..16 {
            s.idle(0, 0);
        }
        assert_eq!((s.dev.rddiv, s.dev.rdmpy), (0xFFFF, 0x3039));
        for (r, v) in [(0x4204, 0x39u8), (0x4205, 0x30), (0x4206, 7)] {
            s.write(r, v, pin::VDA);
        }
        for _ in 0..16 {
            s.idle(0, 0);
        }
        assert_eq!((s.dev.rddiv, s.dev.rdmpy), (12345 / 7, 12345 % 7));
    }

    #[test]
    fn a_dma_moves_its_bytes_one_cycle_after_the_write_and_costs_eight_a_byte() {
        let mut s = system();
        for i in 0..4 {
            s.wram[0x100 + i] = 0x10 + i as u8;
        }
        // To OAM's port: WRAM cannot be DMA's source and, through $2180, its destination at once (D-18).
        for (r, v) in [(0x2100u32, 0x80u8), (0x4300, 0x00), (0x4301, 0x04), (0x4302, 0x00), (0x4303, 0x01), (0x4304, 0x7E), (0x4305, 4), (0x4306, 0)] {
            s.write(r, v, pin::VDA);
        }
        s.write(0x420B, 1, pin::VDA);
        let before = s.timing.clock;
        s.idle(0, 0);
        assert_eq!(s.ppu.oam[1], 0);
        s.idle(0, 0);
        assert_eq!(&s.ppu.oam[0..4], &[0x10, 0x11, 0x12, 0x13]);
        let paused = s.timing.clock - before - 12;
        assert!((48..=48 + 14).contains(&paused), "{paused}");
        assert_eq!((s.io[0x305], s.io[0x306], s.io[0x302], s.io[0x303]), (0, 0, 0x04, 0x01));
        // The same bytes to WRAM's own port: the count runs out and nothing arrives, the port's address unmoved.
        for (r, v) in [(0x4301u32, 0x80u8), (0x4302, 0x00), (0x4305, 4), (0x2181, 0x00), (0x2182, 0x02), (0x2183, 0)] {
            s.write(r, v, pin::VDA);
        }
        s.write(0x420B, 1, pin::VDA);
        s.idle(0, 0);
        s.idle(0, 0);
        assert_eq!((&s.wram[0x200..0x204], s.wram_address, s.io[0x305]), (&[0u8; 4][..], 0x200, 0));
    }

    // D-39 and D-40: a channel enabled mid-frame runs two cycles after the cycle that saw H-blank, its $00 becoming $FF.
    #[test]
    fn a_line_run_comes_two_cycles_after_hblank_and_decrements_the_whole_counter() {
        let mut s = system();
        for (r, v) in [(0x4300u32, 0x00u8), (0x4301, 0x21), (0x4304, 0x7E), (0x4308, 0x00), (0x4309, 0x01), (0x430A, 0x00)] {
            s.write(r, v, pin::VDA);
        }
        while s.timing.line != 10 {
            s.idle(0, 0);
        }
        s.write(0x420C, 1, pin::VDA);
        let mut starts = Vec::new();
        while s.io[0x30A] == 0 {
            starts.push(s.timing.line_clock);
            s.idle(0, 0);
        }
        let seen = starts.iter().position(|&c| c + 3 >= HBLANK_AT).unwrap();
        assert_eq!(starts.len(), seen + 3, "{starts:?}");
        assert_eq!((s.io[0x30A], s.dev.hdma_transfer & 1, s.io[0x308]), (0xFF, 1, 0x00));
    }

    #[test]
    fn the_nmi_flag_sets_at_hc_6_of_line_225_and_an_early_read_leaves_it() {
        // D-8, in the bus's end-of-cycle frame: test_nmi's flag at HC=2 and line at HC=6, read four clocks early.
        let mut s = system();
        s.write(0x4200, 0x80, pin::VDA);
        while s.timing.line != 225 {
            s.idle(0, 0);
        }
        s.timing.line_clock = 4;
        assert!(!s.timing.nmi_flag);
        s.idle(0, 0);
        assert!(s.timing.nmi_flag && s.dev.nmi_pending);
        s.timing.line_clock = 8;
        assert_eq!(s.read_value(0x4210, true).unwrap() & 0x80, 0x80);
        assert!(s.timing.nmi_flag);
        s.timing.line_clock = 10;
        assert_eq!(s.read_value(0x4210, true).unwrap() & 0x80, 0x80);
        assert!(!s.timing.nmi_flag);
    }

    #[test]
    fn the_comparator_raises_the_irq_flag_at_htime_and_vtime() {
        let mut s = system();
        for (r, v) in [(0x4207u32, 100u8), (0x4208, 0), (0x4209, 3), (0x420A, 0), (0x4200, 0x30)] {
            s.write(r, v, pin::VDA);
        }
        while !s.timing.irq_flag {
            s.idle(0, 0);
        }
        assert_eq!(s.timing.line, 3);
        // D-10: the flag and the line four clocks after anomie's 14+4H, a read within four clocks of it not clearing it.
        assert!((18 + 400..18 + 400 + 6).contains(&s.timing.line_clock), "{}", s.timing.line_clock);
        s.timing.line_clock = 418;
        assert_eq!(s.read_scpu(0x4211, true).unwrap() & 0x80, 0x80);
        assert!(s.timing.irq_flag);
        s.timing.line_clock = 422;
        assert_eq!(s.read_scpu(0x4211, true).unwrap() & 0x80, 0x80);
        assert!(!s.timing.irq_flag);
    }

    #[test]
    fn the_joypad_is_read_at_vblank_and_shifted_by_hand() {
        let mut s = system();
        s.dev.pads[0] = 1 | 1 << 8;
        s.write(0x4200, 1, pin::VDA);
        while s.timing.line != 226 {
            s.idle(0, 0);
        }
        assert_eq!(s.dev.joy[0], 0x8080);
        s.write(0x4016, 1, pin::VDA);
        s.write(0x4016, 0, pin::VDA);
        let bits: Vec<u8> = (0..17).map(|_| s.read(0x4016, pin::VDA) & 1).collect();
        assert_eq!(&bits[..9], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!(bits[16], 1);
    }
}
