//! The S-CPU's side of the machine: the master clock and its line events, the access speeds, open bus, WRAM and its
//! port, and the I/O decode, from fullsnes ("SNES Memory Map", "SNES Timings") and anomie's open-bus document.
//! Devices later stages build are stubs here. See VenusRT_Native.md §12.

use crate::apu::smp::Smp;
use crate::cart::{Cartridge, Region, Slot};
use crate::cpu::{Bus, pin};
use crate::ppu::{Beam, Ppu};
use crate::scpu::Devices;

pub const LINE: u16 = 1364;
/// The refresh's start, H=133.5 in dots, and its length (fullsnes, "SNES Timing H/V Events").
pub const REFRESH_AT: u16 = 534;
pub const REFRESH: u16 = 40;
pub const VBLANK_LINE: u16 = 225;
/// Where line 225's NMI flag and /NMI line take effect, in the bus's end-of-cycle frame (VenusRT_Disputes.md D-8).
pub const NMI_AT: u16 = 6;

/// The master clock and where it stands in the frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Timing {
    pub clock: u64,
    pub line: u16,
    pub line_clock: u16,
    pub field: bool,
    pub frame: u64,
    pub pal: bool,
    pub refreshed: bool,
    pub vblank: bool,
    pub nmi_flag: bool,
    /// $4200 bits 4-5, HTIME and VTIME, and $4211's flag the comparator sets.
    pub irq_mode: u8,
    pub htime: u16,
    pub vtime: u16,
    pub irq_flag: bool,
    /// Set when line 225 reaches H=74.5, for the auto-joypad read to start (anomie's timing document).
    pub joypad_due: bool,
    /// HDMA's init on line 0 and its transfer on this line are done.
    pub hdma_init_done: bool,
    pub hdma_line_done: bool,
    /// The line clock of the next thing a cycle must stop for: an event of this line, or its end. A cycle that ends
    /// before it only moves the clock (VenusRT_Plan.md §5.2's scheduler). Zero until first scheduled; not in the state.
    pub next_event: u16,
    /// SETINI bit 0, which the line count turns on; the register is the PPU's, so this is not in the state.
    pub interlace: bool,
}

/// Where in a line the H comparator fires for an HTIME: 14 clocks past the dot, the two long dots counted, and HTIME
/// 0 at 10 clocks, which is 1374 past the previous line's dot 0 (anomie's timing document).
pub fn irq_point(htime: u16) -> u16 {
    if htime == 0 {
        return 10;
    }
    14 + 4 * htime + if htime > 323 { 2 } else { 0 } + if htime > 327 { 2 } else { 0 }
}

/// Where the flag and the CPU's line take effect in the bus's end-of-cycle frame: four clocks after the flag's point.
pub fn irq_line_point(htime: u16) -> u16 {
    irq_point(htime) + 4
}

pub const JOYPAD_AT: u16 = 298;
/// Where in line 0 the 65C816's first cycle begins, the master clock's zero: 132 clocks in (D-6).
pub const POWER_ON_AT: u16 = 132;
pub const HDMA_INIT_AT: u16 = 24;
pub const HDMA_AT: u16 = 278 * 4;
/// The first cycle start that can see H-blank for the line's HDMA, three clocks before its middle (D-40).
pub const HDMA_SEEN_FROM: u16 = 1097;

impl Timing {
    /// 1364 master clocks, but 1360 for line 240 of field 1 at 60 Hz without interlace.
    #[inline]
    pub fn line_length(&self) -> u16 {
        if !self.pal && !self.interlace && self.field && self.line == 240 { LINE - 4 } else { LINE }
    }

    pub fn lines(&self) -> u16 {
        // Interlaced frames with the field flag clear have a line more (anomie's timing document, "Clocks & Refresh").
        (if self.pal { 312 } else { 262 }) + (self.interlace && !self.field) as u16
    }

    #[inline]
    pub fn advance(&mut self, clocks: u16) {
        let mut left = clocks;
        while left > 0 {
            let len = self.line_length();
            let step = left.min(len - self.line_clock);
            let (from, to) = (self.line_clock, self.line_clock + step);
            if self.irq_mode != 0 {
                self.compare(from, to, len);
            }
            if self.line == VBLANK_LINE && from < JOYPAD_AT && JOYPAD_AT <= to {
                self.joypad_due = true;
            }
            if self.line == VBLANK_LINE && from < NMI_AT && NMI_AT <= to {
                self.nmi_flag = true;
            }
            self.clock += step as u64;
            self.line_clock = to;
            left -= step;
            if self.line_clock >= len {
                self.line_clock = 0;
                self.next_line();
            }
        }
    }

    /// The H/V comparator over the clocks (from, to] of this line; a point past the line's end falls in the next.
    fn compare(&mut self, from: u16, to: u16, len: u16) {
        let h = if self.irq_mode == 2 { 0 } else { self.htime };
        // No IRQ for dot 153 on the short line or on a frame's last line (anomie's timing document).
        if h > 339 || (h == 153 && (len != LINE || self.line == self.lines() - 1)) {
            return;
        }
        let at = irq_line_point(h);
        // A point past its line's end falls in the next line, but not over a frame's end or the short line's (D-20).
        if at >= len && (self.line == 0 || (self.line == 241 && !self.pal && !self.interlace && self.field)) {
            return;
        }
        let (at, v) = if at >= len { (at - len, self.line - 1) } else { (at, self.line) };
        let line_matches = self.irq_mode == 1 || v == self.vtime;
        if line_matches && from < at && at <= to {
            self.irq_flag = true;
        }
    }

    fn next_line(&mut self) {
        self.line += 1;
        self.refreshed = false;
        self.hdma_line_done = false;
        if self.line == VBLANK_LINE {
            self.vblank = true;
        }
        if self.line == self.lines() {
            self.line = 0;
            self.field = !self.field;
            self.frame += 1;
            self.vblank = false;
            self.nmi_flag = false;
            self.hdma_init_done = false;
        }
    }

    /// The earliest of this line's pending events and its end.
    pub fn schedule(&mut self) {
        let mut next = self.line_length();
        if !self.refreshed {
            next = next.min(REFRESH_AT);
        }
        if self.line == 0 && !self.hdma_init_done {
            next = next.min(HDMA_INIT_AT);
        }
        if self.line < VBLANK_LINE && !self.hdma_line_done {
            next = next.min(HDMA_SEEN_FROM);
        }
        if self.line == VBLANK_LINE && JOYPAD_AT > self.line_clock {
            next = next.min(JOYPAD_AT);
        }
        if self.line == VBLANK_LINE && NMI_AT > self.line_clock {
            next = next.min(NMI_AT);
        }
        if self.irq_mode != 0 {
            let h = if self.irq_mode == 2 { 0 } else { self.htime };
            if h <= 339 {
                let at = irq_line_point(h);
                let at = if at >= self.line_length() { at - self.line_length() } else { at };
                if at > self.line_clock {
                    next = next.min(at);
                }
            }
        }
        self.next_event = next;
    }

    pub fn hblank(&self) -> bool {
        self.line_clock >= 274 * 4 || self.line_clock < 4
    }
}

/// Optional per-step debugger observation buffer; None in plain frames for zero overhead.
#[derive(Clone, Debug, Default)]
pub struct BusObs {
    pub record_reads: bool,
    pub reads: Vec<(u32, u32, u8)>,
    pub trace_mem: bool,
    pub last_mem: Option<(u8, u32, u64, u32)>,
    pub event_categories: u32,
    pub events: Vec<emusen_native::core::HwEvent>,
    pub cdl_cpu_bus: bool,
    pub cdl_wram: bool,
    pub cdl_vram: bool,
    pub cdl_sram: bool,
    pub cdl_marks: Vec<(u8, u32, u8)>,
    pub cur_pc: u32,
    pub in_dma: bool,
    pub in_hdma: bool,
    pub dma_channel: u8,
}

/// What the CPU's bus reaches: the cartridge, WRAM, the I/O registers and the master clock.
#[derive(Clone, Debug)]
pub struct System {
    pub cart: Cartridge,
    pub wram: Box<[u8]>,
    pub wram_address: u32,
    /// The data bus's last value, which an unmapped read returns (anomie's MDR).
    pub mdr: u8,
    /// $420D bit 0: banks $80-$FF's ROM at 6 master clocks instead of 8.
    pub fast_rom: bool,
    pub timing: Timing,
    /// $4200-$43FF as last written, for the devices later steps build.
    pub io: Box<[u8]>,
    pub ppu: Ppu,
    /// The line the PPU last finished, so that it is told of every line's end.
    pub ppu_line: u16,
    pub dev: Devices,
    /// The sound unit, run behind the S-CPU and caught up at a port access and the frame's end.
    pub apu: Smp,
    /// CPU writes to $2100-$43FF since power-on, which the header's reset-handler evidence counts; not in the state.
    pub io_writes: u32,
    /// The cartridge's IRQ line to the S-CPU (the SA-1's), as last caught up.
    pub cart_irq: bool,
    /// ROM patches as a Game Genie makes them, (address, value, compare or `u32::MAX`); the host's, not in the state.
    pub patches: Vec<(u32, u8, u32)>,
    /// The S-CPU's and DMA's stores as (space, offset, value) while a debugger watches them; not in the state.
    pub stores: Option<Vec<(u32, u32, u8)>>,
    /// Active v1.20 bus observation buffer (reads, trace mem, hw events, CDL); None in plain frames.
    pub obs: Option<Box<BusObs>>,
    /// The SA-1 catch-up setting: caught up after every `sa1_every`th S-CPU instruction outside the board's accesses,
    /// 1 being every instruction, and the instructions since the last catch-up; the host's and zero at every frame's
    /// end, so neither is in the state (VenusRT_Native.md §58).
    pub sa1_every: u32,
    pub sa1_since: u32,
}

impl System {
    /// D-36: an S-CPU cycle holds the SA-1 off the memory its address selects over master clocks `from..to`.
    #[inline]
    pub fn hold_sa1(&mut self, address: u32, from: u64, to: u64) {
        if let Some(sa1) = self.cart.sa1.as_mut() {
            let kind = crate::chips::sa1::Sa1::snes_kind(address);
            if kind != 0 {
                sa1.hold(from, to, kind);
            }
        }
    }

    /// The CPU cycle of `clocks` ending now: held from the clock after SYSCLK rises, 3 into the cycle, to its end.
    #[inline]
    fn hold_cycle(&mut self, address: u32, clocks: u16) {
        if self.cart.sa1.is_some() {
            let end = self.timing.clock;
            self.hold_sa1(address, end - clocks as u64 + 3, end);
        }
    }

    /// Runs the cartridge's processor (the SA-1 or the GSU) to the S-CPU's clock and takes its IRQ line.
    #[inline]
    pub fn catch_up_sa1(&mut self) {
        self.sa1_since = 0;
        let clock = self.timing.clock;
        let c = &mut self.cart;
        if let Some(sa1) = c.sa1.as_mut() {
            sa1.run_to(clock, &c.rom, &mut c.sram);
            self.cart_irq = sa1.snes_irq();
        } else if let Some(gsu) = c.gsu.as_mut() {
            gsu.run_to(clock, &c.rom, &mut c.sram);
            self.cart_irq = gsu.snes_irq();
        }
    }

    pub fn new(cart: Cartridge) -> System {
        let pal = cart.header.region() == Region::Pal;
        System {
            cart,
            wram: vec![0; 0x20000].into(),
            wram_address: 0,
            mdr: 0,
            fast_rom: false,
            timing: Timing { pal, line_clock: POWER_ON_AT, ..Timing::default() },
            io: {
                // WRIO is all ones at power-on, which is what lets $2137 latch the counters (fullsnes).
                let mut io = vec![0u8; 0x400];
                io[0x201] = 0xFF;
                io.into()
            },
            ppu: Ppu::default(),
            ppu_line: 0,
            dev: Devices::default(),
            apu: Smp::new(pal),
            io_writes: 0,
            cart_irq: false,
            patches: Vec::new(),
            stores: None,
            obs: None,
            sa1_every: 1,
            sa1_since: 0,
        }
    }

    /// Master clocks a CPU access to `address` takes (fullsnes, "SNES Memory Map" and MEMSEL).
    #[inline]
    pub fn speed(&self, address: u32) -> u16 {
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if bank & 0x40 == 0 {
            match offset {
                0x0000..=0x1FFF => 8,
                0x2000..=0x3FFF => 6,
                0x4000..=0x41FF => 12,
                0x4200..=0x5FFF => 6,
                0x6000..=0x7FFF => 8,
                _ => if bank & 0x80 != 0 && self.fast_rom { 6 } else { 8 },
            }
        } else if bank & 0x80 != 0 && self.fast_rom {
            6
        } else {
            8
        }
    }

    /// A CPU cycle: first whatever pauses the CPU at its boundary (HDMA, DMA, the refresh at the first boundary past
    /// H=133.5), then the cycle's own clocks.
    #[inline]
    fn clock_cycle(&mut self, clocks: u16) {
        self.dev.nmi_at_cycle = self.dev.nmi_pending && !self.dev.nmi_hold;
        self.dev.nmi_hold = false;
        self.dev.irq_at_cycle = self.timing.irq_flag || self.cart_irq;
        let t = &mut self.timing;
        if t.line_clock + clocks < t.next_event && self.dev.dma_wait == 0 {
            t.line_clock += clocks;
            t.clock += clocks as u64;
            return;
        }
        self.before_cycle(clocks);
        self.timing.advance(clocks);
        self.after_clock();
        self.timing.schedule();
    }

    /// Where the raster stands: the line, and the dot of the line's clock with the two long dots counted.
    pub fn beam(&self) -> Beam {
        self.beam_at(self.timing.line_clock)
    }

    /// The beam at a clock of the current line; a clock before the line's start is the previous line's end.
    pub fn beam_at(&self, clock: u16) -> Beam {
        let t = &self.timing;
        if clock >= LINE {
            let previous = if t.line == 0 { t.lines() - 1 } else { t.line - 1 };
            let c = clock.wrapping_add(LINE);
            return Beam { line: previous, dot: Self::dot_of(c, LINE), vblank: previous >= VBLANK_LINE, field: t.field, pal: t.pal };
        }
        Beam { line: t.line, dot: Self::dot_of(clock, t.line_length()), vblank: t.vblank, field: t.field, pal: t.pal }
    }

    fn dot_of(c: u16, len: u16) -> u16 {
        if len != LINE || c < 1292 {
            c / 4
        } else if c < 1298 {
            323
        } else if c < 1310 {
            324 + (c - 1298) / 4
        } else if c < 1316 {
            327
        } else {
            328 + (c - 1316) / 4
        }
    }

    /// A write from outside the machine (a cheat's poke, the debugger) to the CPU's bus: it lands where the bus would
    /// take it in memory (WRAM, the cartridge's RAM, an ST01x's RAM, the SA-1's I-RAM and BW-RAM under their protection,
    /// the GSU's RAM when the GSU does not own it) and is dropped elsewhere, touching no register, the MDR or a coprocessor's clock.
    pub fn poke(&mut self, address: u32, value: u8) {
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if bank & 0xFE == 0x7E || (bank & 0x40 == 0 && offset < 0x2000) {
            let at = if bank & 0xFE == 0x7E { address & 0x1FFFF } else { offset as u32 };
            self.wram[at as usize] = value;
            return;
        }
        let c = &mut self.cart;
        if c.obc1.is_some() && crate::chips::obc1::Obc1::snes_maps(address) {
            if !(0x7FF0..=0x7FF7).contains(&offset) {
                if let Some(b) = c.sram.get_mut(offset as usize - 0x6000) {
                    *b = value;
                }
            }
            return;
        }
        if let Some(gsu) = c.gsu.as_mut() {
            if crate::chips::gsu::Gsu::snes_maps(address) {
                if bank & 0x40 != 0 || offset >= 0x6000 {
                    gsu.snes_write(address, value, &c.rom, &mut c.sram);
                }
                return;
            }
        }
        if let Some(sa1) = c.sa1.as_mut() {
            if crate::chips::sa1::Sa1::snes_maps(address) {
                if !(bank & 0x40 == 0 && (0x2200..=0x23FF).contains(&offset)) {
                    sa1.snes_write(address, value, &c.rom, &mut c.sram);
                }
                return;
            }
        }
        match c.decode(address) {
            Some(Slot::Sram(i)) => c.sram[i] = value,
            Some(Slot::Dsp(port @ crate::chips::necdsp::Port::Ram(_))) => {
                if let Some((dsp, _)) = c.dsp.as_mut() {
                    dsp.host_write(port, value);
                }
            }
            _ => {}
        }
    }

    /// A read's value, or None where nothing drives the bus. `side_effects` false is the debugger's look.
    #[inline]
    pub fn read_value(&mut self, address: u32, side_effects: bool) -> Option<u8> {
        let v = self.read_bus(address, side_effects);
        if self.patches.is_empty() { v } else { self.patched(address, v) }
    }

    /// A read the cartridge answers, through the ROM patches: WRAM and the I/O page are the console's, which a
    /// Game Genie between the console and the cartridge cannot reach.
    #[cold]
    fn patched(&self, address: u32, v: Option<u8>) -> Option<u8> {
        let (bank, offset) = ((address >> 16) as u8, address as u16);
        if bank & 0xFE == 0x7E || (bank & 0x40 == 0 && offset < 0x6000) {
            return v;
        }
        for &(at, value, compare) in &self.patches {
            if at == address & 0xFF_FFFF && (compare == u32::MAX || v == Some(compare as u8)) {
                return Some(value);
            }
        }
        v
    }

    fn read_bus(&mut self, address: u32, side_effects: bool) -> Option<u8> {
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if let Some(obc1) = &self.cart.obc1 {
            if crate::chips::obc1::Obc1::snes_maps(address) {
                return obc1.read(offset - 0x6000, &self.cart.sram);
            }
        }
        if self.cart.gsu.is_some() && crate::chips::gsu::Gsu::snes_maps(address) {
            if side_effects {
                self.catch_up_sa1();
            }
            let c = &mut self.cart;
            let v = c.gsu.as_mut()?.snes_read(address, &c.rom, &c.sram);
            if side_effects {
                self.cart_irq = c.gsu.as_ref().is_some_and(|g| g.snes_irq());
            }
            return v;
        }
        if self.cart.sa1.is_some() && crate::chips::sa1::Sa1::snes_maps(address) {
            if side_effects {
                self.catch_up_sa1();
            }
            let c = &mut self.cart;
            let v = c.sa1.as_mut()?.snes_read(address, &c.rom, &c.sram, side_effects);
            return v;
        }
        if bank & 0xFE == 0x7E {
            return Some(self.wram[(address & 0x1FFFF) as usize]);
        }
        if bank & 0x40 == 0 {
            match offset {
                0x0000..=0x1FFF => return Some(self.wram[offset as usize]),
                0x2180 => {
                    let v = self.wram[self.wram_address as usize];
                    if side_effects {
                        self.wram_address = (self.wram_address + 1) & 0x1FFFF;
                    }
                    return Some(v);
                }
                0x2100..=0x213F => {
                    let beam = if offset == 0x2137 { self.beam_at(self.timing.line_clock.wrapping_sub(4)) } else { self.beam() };
                    return self.ppu.read(offset as u8, beam, self.io[0x201], side_effects);
                }
                0x2140..=0x217F => {
                    if side_effects {
                        self.apu.run_to(self.timing.clock);
                    }
                    let clock = self.timing.clock;
                    return Some(self.apu.cpu_read((offset & 3) as usize, clock));
                }
                0x2000..=0x3FFF => return None,
                0x4210 => {
                    let v = (if self.timing.nmi_flag { 0x80 } else { 0 }) | (self.mdr & 0x70) | 0x02;
                    // A read ending before HC=10 of line 225 leaves the flag set (D-8).
                    let held = self.timing.line == VBLANK_LINE && self.timing.line_clock < NMI_AT + 4;
                    if side_effects && !held {
                        self.timing.nmi_flag = false;
                        self.after_clock();
                    }
                    return Some(v);
                }
                0x4016 | 0x4017 | 0x4211..=0x421F => return self.read_scpu(offset, side_effects),
                0x4300..=0x437F if offset & 0x0F <= 0x0B => return Some(self.io[(offset - 0x4000) as usize]),
                0x4000..=0x5FFF => return None,
                0x6000..=0x7FFF if !matches!(self.cart.decode(address), Some(_)) => return None,
                _ => {}
            }
        }
        match self.cart.decode(address)? {
            Slot::Rom(i) => Some(self.cart.rom[i]),
            Slot::Sram(i) => Some(self.cart.sram[i]),
            Slot::Dsp(port) => {
                let clock = self.timing.clock;
                let (dsp, _) = self.cart.dsp.as_mut()?;
                if side_effects {
                    dsp.run_to(clock);
                }
                Some(dsp.host_read(port, side_effects))
            }
        }
    }

    /// A store as the debugger's spaces name it: the bus address always, and the WRAM or cartridge RAM byte it lands in.
    #[cold]
    fn note_store(&mut self, address: u32, value: u8) {
        let (bank, offset) = ((address >> 16) as u8, address as u16);
        let wram = if bank & 0xFE == 0x7E {
            Some(address & 0x1_FFFF)
        } else if bank & 0x40 == 0 && offset < 0x2000 {
            Some(offset as u32)
        } else if bank & 0x40 == 0 && offset == 0x2180 {
            Some(self.wram_address)
        } else {
            None
        };
        let sram = match self.cart.decode(address) {
            Some(Slot::Sram(i)) => Some(i as u32),
            _ => None,
        };
        if let Some(log) = self.stores.as_mut() {
            log.push((0, address & 0xFF_FFFF, value));
            if let Some(at) = wram {
                log.push((2, at, value));
            }
            if let Some(at) = sram {
                log.push((6, at, value));
            }
        }
    }

    /// Records v1.20 read watches, trace memory, CDL data-read bits, and PPU/APU read events.
    #[cold]
    pub(crate) fn note_bus_read(&mut self, address: u32, value: u8, is_fetch: bool) {
        use emusen_native::core::HwEvent;
        use emusen_native::debug::{cdl, hw_event, trace_rec};
        let addr = address & 0xFF_FFFF;
        let (bank, offset) = ((addr >> 16) as u8, addr as u16);
        let wram = if bank & 0xFE == 0x7E {
            Some(addr & 0x1_FFFF)
        } else if bank & 0x40 == 0 && offset < 0x2000 {
            Some(offset as u32)
        } else {
            None
        };
        let sram = match self.cart.decode(addr) {
            Some(Slot::Sram(i)) => Some(i as u32),
            _ => None,
        };
        let beam = self.beam();
        let Some(obs) = self.obs.as_mut() else { return };
        if !is_fetch {
            if obs.record_reads {
                obs.reads.push((0, addr, value));
                if let Some(at) = wram {
                    obs.reads.push((2, at, value));
                }
                if let Some(at) = sram {
                    obs.reads.push((6, at, value));
                }
            }
            if obs.trace_mem && !obs.in_dma {
                match obs.last_mem {
                    Some((sp, prev_a, prev_v, f)) if f == trace_rec::MEM_READ && prev_a.wrapping_add(1) == addr => {
                        obs.last_mem = Some((sp, prev_a, prev_v | ((value as u64) << 8), trace_rec::MEM_READ | trace_rec::MEM_16));
                    }
                    None => {
                        obs.last_mem = Some((0, addr, value as u64, trace_rec::MEM_READ));
                    }
                    _ => {}
                }
            }
            if obs.cdl_cpu_bus {
                obs.cdl_marks.push((0, addr, cdl::DATA_READ as u8));
            }
            if obs.cdl_wram {
                if let Some(at) = wram {
                    obs.cdl_marks.push((2, at, cdl::DATA_READ as u8));
                }
            }
            if obs.cdl_sram {
                if let Some(at) = sram {
                    obs.cdl_marks.push((6, at, cdl::DATA_READ as u8));
                }
            }
        }
        if obs.event_categories != 0 && bank & 0x40 == 0 {
            let proc_id = if obs.in_dma { 0xFF } else { 0 };
            let ch = if obs.in_dma { obs.dma_channel } else { 0xFF };
            let ev_flags = if obs.in_hdma { emusen_native::debug::hw_event_flag::HDMA as u8 } else { 0 };
            if (0x2100..=0x213F).contains(&offset) && obs.event_categories & hw_event::PPU_READ != 0 {
                obs.events.push(HwEvent {
                    size: std::mem::size_of::<HwEvent>() as u32,
                    category: hw_event::PPU_READ,
                    scanline: beam.line as i32,
                    dot: beam.dot as i32,
                    address: offset as u32,
                    value: value as u32,
                    pc: obs.cur_pc,
                    processor: proc_id,
                    channel: ch,
                    width: 1,
                    flags: ev_flags,
                });
            } else if (0x2140..=0x217F).contains(&offset) && obs.event_categories & hw_event::APU != 0 {
                obs.events.push(HwEvent {
                    size: std::mem::size_of::<HwEvent>() as u32,
                    category: hw_event::APU,
                    scanline: beam.line as i32,
                    dot: beam.dot as i32,
                    address: offset as u32,
                    value: value as u32,
                    pc: obs.cur_pc,
                    processor: proc_id,
                    channel: ch,
                    width: 1,
                    flags: ev_flags,
                });
            }
        }
    }

    /// Records v1.20 trace memory, CDL data-write bits, and hardware events before a bus write mutates state.
    #[cold]
    fn note_bus_write(&mut self, address: u32, value: u8) {
        use emusen_native::core::HwEvent;
        use emusen_native::debug::{cdl, hw_event, hw_event_flag, trace_rec};
        let addr = address & 0xFF_FFFF;
        let (bank, offset) = ((addr >> 16) as u8, addr as u16);
        let wram = if bank & 0xFE == 0x7E {
            Some(addr & 0x1_FFFF)
        } else if bank & 0x40 == 0 && offset < 0x2000 {
            Some(offset as u32)
        } else if bank & 0x40 == 0 && offset == 0x2180 {
            Some(self.wram_address)
        } else {
            None
        };
        let sram = match self.cart.decode(addr) {
            Some(Slot::Sram(i)) => Some(i as u32),
            _ => None,
        };
        let beam = self.beam();
        let vram_open = self.ppu.vram_open(beam);
        let vram_byte = (self.ppu.vram_index() * 2 + (offset == 0x2119) as usize) as u32;
        let cgram_second = self.ppu.cgram_second;
        let cgram_byte = (self.ppu.cgram_address as u32) * 2 + cgram_second as u32;
        let oam_addr = (self.ppu.oam_address & 0x3FF) as u32;
        let is_cop = (self.cart.obc1.is_some() && crate::chips::obc1::Obc1::snes_maps(addr))
            || (self.cart.gsu.is_some() && crate::chips::gsu::Gsu::snes_maps(addr))
            || (self.cart.sa1.is_some() && crate::chips::sa1::Sa1::snes_maps(addr))
            || matches!(self.cart.decode(addr), Some(Slot::Dsp(_)));
        let Some(obs) = self.obs.as_mut() else { return };
        if obs.trace_mem && !obs.in_dma {
            match obs.last_mem {
                Some((sp, prev_a, prev_v, f)) if f == trace_rec::MEM_WRITE && prev_a.wrapping_add(1) == addr => {
                    obs.last_mem = Some((sp, prev_a, prev_v | ((value as u64) << 8), trace_rec::MEM_WRITE | trace_rec::MEM_16));
                }
                None | Some((_, _, _, trace_rec::MEM_READ)) => {
                    obs.last_mem = Some((0, addr, value as u64, trace_rec::MEM_WRITE));
                }
                _ => {}
            }
        }
        if obs.cdl_cpu_bus {
            obs.cdl_marks.push((0, addr, cdl::DATA_WRITE as u8));
        }
        if obs.cdl_wram {
            if let Some(at) = wram {
                obs.cdl_marks.push((2, at, cdl::DATA_WRITE as u8));
            }
        }
        if obs.cdl_sram {
            if let Some(at) = sram {
                obs.cdl_marks.push((6, at, cdl::DATA_WRITE as u8));
            }
        }
        if obs.cdl_vram && bank & 0x40 == 0 && (offset == 0x2118 || offset == 0x2119) && vram_open {
            obs.cdl_marks.push((3, vram_byte, cdl::DATA_WRITE as u8));
        }
        if obs.event_categories != 0 {
            let proc_id = if obs.in_dma { 0xFF } else { 0 };
            let ch = if obs.in_dma { obs.dma_channel } else { 0xFF };
            let base_flags = if obs.in_hdma { hw_event_flag::HDMA as u8 } else { 0 };
            if bank & 0x40 == 0 && (0x2100..=0x213F).contains(&offset) {
                let mut f = base_flags;
                if (offset == 0x2118 || offset == 0x2119) && !vram_open {
                    f |= hw_event_flag::IGNORED as u8;
                }
                if offset == 0x2122 && cgram_second {
                    f |= hw_event_flag::LATCH_SECOND as u8;
                }
                if obs.event_categories & hw_event::PPU_WRITE != 0 {
                    obs.events.push(HwEvent {
                        size: std::mem::size_of::<HwEvent>() as u32,
                        category: hw_event::PPU_WRITE,
                        scanline: beam.line as i32,
                        dot: beam.dot as i32,
                        address: offset as u32,
                        value: value as u32,
                        pc: obs.cur_pc,
                        processor: proc_id,
                        channel: ch,
                        width: 1,
                        flags: f,
                    });
                }
                if (offset == 0x2118 || offset == 0x2119) && obs.event_categories & hw_event::VRAM_WRITE != 0 {
                    obs.events.push(HwEvent {
                        size: std::mem::size_of::<HwEvent>() as u32,
                        category: hw_event::VRAM_WRITE,
                        scanline: beam.line as i32,
                        dot: beam.dot as i32,
                        address: vram_byte,
                        value: value as u32,
                        pc: obs.cur_pc,
                        processor: proc_id,
                        channel: ch,
                        width: 1,
                        flags: f,
                    });
                } else if offset == 0x2122 && obs.event_categories & hw_event::PALETTE_WRITE != 0 {
                    obs.events.push(HwEvent {
                        size: std::mem::size_of::<HwEvent>() as u32,
                        category: hw_event::PALETTE_WRITE,
                        scanline: beam.line as i32,
                        dot: beam.dot as i32,
                        address: cgram_byte,
                        value: value as u32,
                        pc: obs.cur_pc,
                        processor: proc_id,
                        channel: ch,
                        width: 1,
                        flags: f,
                    });
                } else if offset == 0x2104 && obs.event_categories & hw_event::OAM_WRITE != 0 {
                    obs.events.push(HwEvent {
                        size: std::mem::size_of::<HwEvent>() as u32,
                        category: hw_event::OAM_WRITE,
                        scanline: beam.line as i32,
                        dot: beam.dot as i32,
                        address: oam_addr,
                        value: value as u32,
                        pc: obs.cur_pc,
                        processor: proc_id,
                        channel: ch,
                        width: 1,
                        flags: base_flags,
                    });
                }
            } else if bank & 0x40 == 0 && (0x2140..=0x217F).contains(&offset) && obs.event_categories & hw_event::APU != 0 {
                obs.events.push(HwEvent {
                    size: std::mem::size_of::<HwEvent>() as u32,
                    category: hw_event::APU,
                    scanline: beam.line as i32,
                    dot: beam.dot as i32,
                    address: offset as u32,
                    value: value as u32,
                    pc: obs.cur_pc,
                    processor: proc_id,
                    channel: ch,
                    width: 1,
                    flags: base_flags,
                });
            } else if is_cop && obs.event_categories & hw_event::COPROCESSOR != 0 {
                obs.events.push(HwEvent {
                    size: std::mem::size_of::<HwEvent>() as u32,
                    category: hw_event::COPROCESSOR,
                    scanline: beam.line as i32,
                    dot: beam.dot as i32,
                    address: addr,
                    value: value as u32,
                    pc: obs.cur_pc,
                    processor: proc_id,
                    channel: ch,
                    width: 1,
                    flags: base_flags,
                });
            }
        }
    }

    pub(crate) fn write_value(&mut self, address: u32, value: u8) {
        if self.stores.is_some() {
            self.note_store(address, value);
        }
        if self.obs.is_some() {
            self.note_bus_write(address, value);
        }
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if self.cart.obc1.is_some() && crate::chips::obc1::Obc1::snes_maps(address) {
            let c = &mut self.cart;
            if let Some(obc1) = c.obc1.as_mut() {
                obc1.write(offset - 0x6000, value, &mut c.sram);
            }
            return;
        }
        if self.cart.gsu.is_some() && crate::chips::gsu::Gsu::snes_maps(address) {
            self.catch_up_sa1();
            let c = &mut self.cart;
            if let Some(gsu) = c.gsu.as_mut() {
                gsu.snes_write(address, value, &c.rom, &mut c.sram);
                self.cart_irq = gsu.snes_irq();
            }
            return;
        }
        if self.cart.sa1.is_some() && crate::chips::sa1::Sa1::snes_maps(address) {
            self.catch_up_sa1();
            let c = &mut self.cart;
            if let Some(sa1) = c.sa1.as_mut() {
                sa1.snes_write(address, value, &c.rom, &mut c.sram);
                self.cart_irq = sa1.snes_irq();
            }
            return;
        }
        if bank & 0xFE == 0x7E {
            self.wram[(address & 0x1FFFF) as usize] = value;
            return;
        }
        if bank & 0x40 == 0 {
            if (0x2100..0x4400).contains(&offset) {
                self.io_writes += 1;
            }
            match offset {
                0x0000..=0x1FFF => {
                    self.wram[offset as usize] = value;
                    return;
                }
                0x2100..=0x213F => {
                    let beam = self.beam();
                    self.ppu.write(offset as u8, value, beam);
                    self.timing.interlace = self.ppu.regs[0x33] & 1 != 0;
                }
                0x4201 => {
                    // Bit 7 falling latches the counters, as a read of $2137 does (fullsnes, OPHCT).
                    if self.io[0x201] & 0x80 != 0 && value & 0x80 == 0 {
                        let beam = self.beam();
                        self.ppu.latch(beam);
                    }
                    self.io[0x201] = value;
                }
                0x2180 => {
                    self.wram[self.wram_address as usize] = value;
                    self.wram_address = (self.wram_address + 1) & 0x1FFFF;
                }
                0x2140..=0x217F => {
                    self.apu.run_to(self.timing.clock);
                    let clock = self.timing.clock;
                    self.apu.cpu_write((offset & 3) as usize, value, clock);
                }
                0x2181 => self.wram_address = (self.wram_address & 0x1FF00) | value as u32,
                0x2182 => self.wram_address = (self.wram_address & 0x100FF) | (value as u32) << 8,
                0x2183 => self.wram_address = (self.wram_address & 0x0FFFF) | ((value as u32 & 1) << 16),
                0x420D => {
                    self.fast_rom = value & 1 != 0;
                    self.io[0x20D] = value;
                }
                0x4016 | 0x4200 | 0x4202..=0x420B => self.write_scpu(offset, value),
                0x4000..=0x43FF => self.io[(offset - 0x4000) as usize] = value,
                _ => {}
            }
            if offset < 0x8000 && !(0x6000..0x8000).contains(&offset) {
                return;
            }
        }
        match self.cart.decode(address) {
            Some(Slot::Sram(i)) => self.cart.sram[i] = value,
            Some(Slot::Dsp(port)) => {
                let clock = self.timing.clock;
                if let Some((dsp, _)) = self.cart.dsp.as_mut() {
                    dsp.run_to(clock);
                    dsp.host_write(port, value);
                }
            }
            _ => {}
        }
    }
}

impl Bus for System {
    #[inline]
    fn read(&mut self, address: u32, pins: u8) -> u8 {
        let clocks = self.speed(address);
        self.clock_cycle(clocks);
        self.hold_cycle(address, clocks);
        let v = self.read_value(address, true).unwrap_or(self.mdr);
        self.mdr = v;
        if self.obs.is_some() {
            self.note_bus_read(address, v, pins & pin::VPA != 0);
        }
        self.math_tick();
        v
    }

    /// A write with neither VDA nor VPA selects no memory: an internal cycle, which leaves the MDR alone too.
    #[inline]
    fn write(&mut self, address: u32, value: u8, pins: u8) {
        if pins & (pin::VDA | pin::VPA) == 0 {
            self.clock_cycle(6);
            self.hold_cycle(address, 6);
            self.math_tick();
            return;
        }
        let clocks = self.speed(address);
        self.clock_cycle(clocks);
        self.hold_cycle(address, clocks);
        self.math_tick();
        self.mdr = value;
        self.write_value(address, value);
    }

    #[inline]
    fn idle(&mut self, address: u32, _pins: u8) {
        self.clock_cycle(6);
        self.hold_cycle(address, 6);
        self.math_tick();
    }

    /// An internal cycle that still strobes a B-bus register's read, the byte dropped and the MDR kept (D-24).
    #[inline]
    fn implied_cycle(&mut self, address: u32, _pins: u8) {
        self.clock_cycle(6);
        self.hold_cycle(address, 6);
        if address & 0x40_FF00 == 0x2100 {
            let _ = self.read_value(address, true);
        }
        self.math_tick();
    }

    fn halted(&mut self) {
        self.clock_cycle(6);
        self.math_tick();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(map_mode: u8) -> System {
        let mut rom = vec![0u8; 0x10_0000];
        let at = if map_mode & 1 == 1 { 0xFFC0 } else { 0x7FC0 };
        rom[at + 0x15] = map_mode;
        rom[at + 0x16] = 0x02;
        rom[at + 0x18] = 0x03;
        rom[at + 0x1C..at + 0x20].copy_from_slice(&[0xFF, 0xFF, 0x00, 0x00]);
        System::new(Cartridge::new(&rom).unwrap())
    }

    // fullsnes's table, region by region, and MEMSEL moving only banks $80-$FF's ROM.
    #[test]
    fn each_region_takes_its_documented_master_clocks() {
        let mut s = system(0x20);
        let table = [(0x00_0000, 8), (0x00_1FFF, 8), (0x00_2100, 6), (0x00_3FFF, 6), (0x00_4016, 12), (0x00_41FF, 12), (0x00_4200, 6), (0x00_5FFF, 6),
            (0x00_6000, 8), (0x00_8000, 8), (0x80_8000, 8), (0x40_0000, 8), (0x7E_0000, 8), (0xC0_0000, 8), (0x80_0000, 8)];
        for (a, c) in table {
            assert_eq!(s.speed(a), c, "{a:06X}");
        }
        s.write(0x00_420D, 1, pin::VDA);
        for (a, c) in [(0x80_8000, 6), (0xC0_0000, 6), (0xFF_FFFF, 6), (0x00_8000, 8), (0x40_0000, 8), (0x7F_0000, 8), (0x80_1000, 8), (0x80_6000, 8)] {
            assert_eq!(s.speed(a), c, "{a:06X} with FastROM");
        }
    }

    #[test]
    fn a_line_holds_one_refresh_and_a_field_one_short_line() {
        let mut s = system(0x20);
        let mut refreshes = 0;
        let start_of = |s: &System| s.timing.clock - s.timing.line_clock as u64;
        while s.timing.frame < 1 {
            s.idle(0, 0);
        }
        let one = start_of(&s);
        while s.timing.frame < 3 {
            let before = s.timing.refreshed;
            s.idle(0, 0);
            refreshes += (!before && s.timing.refreshed) as u32;
        }
        assert_eq!(start_of(&s) - one, 2 * 262 * LINE as u64 - 4);
        assert_eq!(refreshes, 2 * 262);
    }

    #[test]
    fn open_bus_is_the_last_value_and_the_wram_port_increments() {
        let mut s = system(0x20);
        s.write(0x7E_1234, 0x5A, pin::VDA);
        assert_eq!(s.read(0x00_5000, pin::VDA), 0x5A);
        assert_eq!(s.read(0x00_1234, pin::VDA), 0x5A);
        for (r, v) in [(0x2181, 0x34), (0x2182, 0x12), (0x2183, 0x00)] {
            s.write(r, v, pin::VDA);
        }
        assert_eq!(s.read(0x00_2180, pin::VDA), 0x5A);
        s.write(0x00_2180, 0xA5, pin::VDA);
        assert_eq!(s.wram[0x1235], 0xA5);
        s.write(0x00_1000, 0x77, 0);
        assert_eq!((s.wram[0x1000], s.mdr), (0, 0xA5));
        s.write(0x70_0010, 0x42, pin::VDA);
        assert_eq!(s.read(0xF0_0010, pin::VDA), 0x42);
    }

    // D-24: CLC's second cycle at $2180 advances the WRAM port, in 6 clocks, leaving the MDR; ROM and the interrupt's cycle read nothing.
    #[test]
    fn an_implied_instructions_internal_cycle_reads_a_b_bus_register() {
        let mut s = system(0x20);
        s.write(0x00_2181, 0x10, pin::VDA);
        s.wram[0x10] = 0x99;
        s.mdr = 0x3C;
        let clock = s.timing.clock;
        s.implied_cycle(0x80_2180, 0);
        assert_eq!((s.wram_address, s.mdr, s.timing.clock - clock), (0x11, 0x3C, 6));
        s.idle(0x00_2180, 0);
        s.implied_cycle(0x40_2180, 0);
        s.implied_cycle(0x00_8180, 0);
        assert_eq!(s.wram_address, 0x11);
        let mut cpu = crate::cpu::Cpu { pc: 0x2180, p: 0x34, e: true, s: 0x1FF, ..Default::default() };
        cpu.execute(&mut s, 0x18);
        assert_eq!(s.wram_address, 0x12);
    }
}
