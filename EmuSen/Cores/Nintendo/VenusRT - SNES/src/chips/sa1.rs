//! The SA-1, from fullsnes ("SNES Cart SA-1" and its chapters): a second 65816 on the cartridge's own bus, with the
//! 2 KiB I-RAM, BW-RAM (banks 40-4F for the S-CPU, 40-5F for the SA-1, absindx's tests 155-162) and its bitmap view, the MMC's ROM banks, the two sides' interrupts and vectors, the H/V timer,
//! normal and character-conversion DMA, the arithmetic unit and the variable-length bit reader. It runs behind the
//! S-CPU and is caught up after each S-CPU instruction and before each S-CPU access to it. See VenusRT_Native.md §25.

use crate::cart::mirror;
use crate::cpu::{Bus, Cpu, Interrupt, flag};

/// The registers' writers, by fullsnes's "Side" column.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Snes,
    Sa1,
}

/// SA-1 bus cycles in master clocks: 10.74 MHz, BW-RAM at half that (fullsnes's DMA rates).
const FAST: u64 = 2;
const BWRAM: u64 = 4;

/// The board's memories, as the referee's decode names them for contention (D-36).
pub const ROM: u8 = 1;
pub const BW: u8 = 2;
pub const IRAM: u8 = 3;
/// The SA-1's accesses kept for holds that arrive after it ran past them.
const LOG: usize = 16;

#[derive(Clone, Debug)]
pub struct Sa1 {
    pub cpu: Cpu,
    pub iram: Box<[u8]>,
    /// Master clocks the SA-1 has run, against the S-CPU's.
    pub clock: u64,
    /// D-36: the S-CPU's holds on a memory (from, to, which) ahead of the SA-1, the SA-1's own accesses past the
    /// catch-up's target, and that target.
    holds: std::collections::VecDeque<(u64, u64, u8)>,
    log: Vec<(u64, u64, u8)>,
    horizon: u64,
    /// The debugger's seam, fitted for an observed frame only; not in the state.
    pub probe: Option<Box<crate::probe::Probe>>,
    /// Each bank's ROM window for the SA-1's reads, (first offset, last offset, base), and the ROM length it was built
    /// for, `usize::MAX` when the MMC has changed since; derived from the MMC, so not in the state.
    rom_banks: Box<[(u16, u16, u32); 256]>,
    rom_banks_for: usize,
    /// The SA-1's own data bus, which unmapped reads return (absindx's RAM-protection notes).
    pub mdr: u8,
    pub ccnt: u8,
    pub sie: u8,
    /// SFR: the message, the vector selects and the two interrupts to the S-CPU.
    pub sfr: u8,
    pub scnt: u8,
    /// CFR: the message from the S-CPU and the four interrupts to the SA-1.
    pub cfr: u8,
    pub cie: u8,
    pub nmi_pending: bool,
    pub reset_pending: bool,
    pub crv: u16,
    pub cnv: u16,
    pub civ: u16,
    pub snv: u16,
    pub siv: u16,
    pub tmc: u8,
    pub hcmp: u16,
    pub vcmp: u16,
    /// The timer's zero, in master clocks, and the dots counted to the last check.
    pub timer_zero: u64,
    pub timer_seen: u64,
    pub hlatch: u16,
    pub vlatch: u16,
    pub pal: bool,
    pub mmc: [u8; 4],
    pub bmaps: u8,
    pub bmap: u8,
    pub sbwe: u8,
    pub cbwe: u8,
    pub bwpa: u8,
    pub siwp: u8,
    pub ciwp: u8,
    pub bbf: u8,
    pub dcnt: u8,
    pub cdma: u8,
    pub sda: u32,
    pub dda: u32,
    pub dtc: u16,
    pub brf: [u8; 16],
    /// Character conversion 2's next row, and conversion 1's next byte of the stream the S-CPU reads.
    pub row: u8,
    pub char1: Option<u32>,
    pub mcnt: u8,
    pub ma: u16,
    pub mb: u16,
    pub mr: u64,
    pub overflow: bool,
    pub vbd: u8,
    pub vda: u32,
    pub vbit: u32,
}

impl Sa1 {
    pub fn new(pal: bool) -> Sa1 {
        Sa1 {
            // Power-on SL is $FF, so the first release's three stack cycles leave S at $01FC as a console does (D-49).
            cpu: Cpu { s: 0x01FF, ..Cpu::default() },
            iram: vec![0; 0x800].into(),
            clock: 0,
            holds: std::collections::VecDeque::new(),
            log: Vec::new(),
            horizon: 0,
            probe: None,
            rom_banks: Box::new([(1, 0, 0); 256]),
            rom_banks_for: usize::MAX,
            mdr: 0,
            ccnt: 0x20,
            sie: 0,
            sfr: 0,
            scnt: 0,
            cfr: 0,
            cie: 0,
            nmi_pending: false,
            reset_pending: false,
            crv: 0,
            cnv: 0,
            civ: 0,
            snv: 0,
            siv: 0,
            tmc: 0,
            hcmp: 0,
            vcmp: 0,
            timer_zero: 0,
            timer_seen: 0,
            hlatch: 0,
            vlatch: 0,
            pal,
            mmc: [0, 1, 2, 3],
            bmaps: 0,
            bmap: 0,
            sbwe: 0,
            cbwe: 0,
            bwpa: 0xFF,
            siwp: 0,
            ciwp: 0,
            bbf: 0,
            dcnt: 0,
            cdma: 0,
            sda: 0,
            dda: 0,
            dtc: 0,
            brf: [0; 16],
            row: 0,
            char1: None,
            mcnt: 0,
            ma: 0,
            mb: 0,
            mr: 0,
            overflow: false,
            vbd: 0,
            vda: 0,
            vbit: 0,
        }
    }

    /// The S-CPU's IRQ line from the cartridge: the SA-1's and the character-conversion interrupt, where enabled.
    pub fn snes_irq(&self) -> bool {
        self.sfr & self.sie & 0xA0 != 0
    }

    fn sa1_irq(&self) -> bool {
        self.cfr & self.cie & 0xE0 != 0
    }

    /// A ROM offset for a CPU address, by the MMC's banks (fullsnes, "Memory Control"): LoROM 00-3F/80-BF and HiROM
    /// C0-FF in four 1 MiB regions.
    pub fn rom_offset(&self, address: u32, size: usize) -> Option<usize> {
        let bank = (address >> 16) as usize;
        let offset = address as usize & 0xFFFF;
        let at = if bank & 0x40 == 0 && offset >= 0x8000 {
            let region = ((bank >> 5) & 1) | ((bank >> 6) & 2);
            let reg = self.mmc[region];
            let block = if reg & 0x80 != 0 { (reg & 7) as usize } else { region };
            block << 20 | (bank & 0x1F) << 15 | (offset & 0x7FFF)
        } else if bank >= 0xC0 {
            let block = (self.mmc[(bank >> 4) & 3] & 7) as usize;
            block << 20 | (bank & 0x0F) << 16 | offset
        } else {
            return None;
        };
        Some(mirror(at, size))
    }

    /// The per-bank table of `rom_offset` for the SA-1's ROM reads, where a bank's window is linear in the ROM; the
    /// vectors the SA-1 supplies in bank 00 and 80 stay outside it (VenusRT_Native.md §58).
    fn build_rom_banks(&mut self, size: usize) {
        self.rom_banks_for = size;
        for bank in 0..256u32 {
            let (lo, hi) = match bank {
                0x00 | 0x80 => (0x8000, 0xFFE9),
                _ if bank & 0x40 == 0 => (0x8000, 0xFFFF),
                0xC0..=0xFF => (0x0000, 0xFFFF),
                _ => (1, 0),
            };
            let window = |a: u16| self.rom_offset(bank << 16 | a as u32, size);
            self.rom_banks[bank as usize] = match (window(lo), window(hi)) {
                (Some(first), Some(last)) if size % 0x1_0000 == 0 && lo <= hi && last.wrapping_sub(first) == (hi - lo) as usize => {
                    (lo, hi, (first as u32).wrapping_sub(lo as u32))
                }
                _ => (1, 0, 0),
            };
        }
    }

    fn bw_size_mask(bw: &[u8]) -> Option<usize> {
        if bw.is_empty() { None } else { Some(bw.len().next_power_of_two() - 1) }
    }

    /// Whether a write to BW-RAM offset `at` is allowed: outside BWPA's protected start it always is; inside, while
    /// either side's write enable is set (absindx's tests 35 and 38), BWPA's size capped at the 256 KiB space.
    fn bw_writable(&self, at: usize) -> bool {
        let size = (256usize << (self.bwpa & 0x0F)).min(0x4_0000);
        at >= size || (self.sbwe | self.cbwe) & 0x80 != 0
    }

    /// The bitmap view of BW-RAM (fullsnes, BBF): 2- or 4-bit pixels, the leftmost in the low bits.
    fn bitmap_read(&self, bw: &[u8], i: usize) -> u8 {
        let Some(mask) = Self::bw_size_mask(bw) else { return self.mdr };
        if self.bbf & 0x80 != 0 {
            (bw[(i >> 2) & mask & (bw.len() - 1)] >> ((i & 3) * 2)) & 3
        } else {
            (bw[(i >> 1) & mask & (bw.len() - 1)] >> ((i & 1) * 4)) & 15
        }
    }

    fn bitmap_write(&mut self, bw: &mut [u8], i: usize, v: u8) {
        let Some(mask) = Self::bw_size_mask(bw) else { return };
        let n = bw.len() - 1;
        if self.bbf & 0x80 != 0 {
            let s = (i & 3) * 2;
            let b = &mut bw[(i >> 2) & mask & n];
            *b = (*b & !(3 << s)) | ((v & 3) << s);
        } else {
            let s = (i & 1) * 4;
            let b = &mut bw[(i >> 1) & mask & n];
            *b = (*b & !(15 << s)) | ((v & 15) << s);
        }
    }

    fn bw_index(bw: &[u8], at: usize) -> Option<usize> {
        Self::bw_size_mask(bw).map(|m| (at & m) % bw.len())
    }

    /// Whether an S-CPU address is the cartridge's under the SA-1: its I/O, I-RAM, BW-RAM and ROM.
    pub fn snes_maps(address: u32) -> bool {
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if bank & 0x40 == 0 {
            matches!(offset, 0x2200..=0x23FF | 0x3000..=0x37FF | 0x6000..=0xFFFF)
        } else {
            matches!(bank, 0x40..=0x4F) || bank >= 0xC0
        }
    }

    /// The SA-1's own view of an address, for the debugger: I-RAM, BW-RAM and its bitmap view, ROM and the vectors it
    /// supplies; its I/O and unmapped addresses read as its data bus stands, and nothing is changed.
    pub fn peek(&self, address: u32, rom: &[u8], bw: &[u8]) -> u8 {
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        let open = self.mdr;
        if bank & 0x40 == 0 {
            match offset {
                0x0000..=0x07FF | 0x3000..=0x37FF => self.iram[(offset & 0x7FF) as usize],
                0x6000..=0x7FFF if self.bmap & 0x80 != 0 => self.bitmap_read(bw, ((self.bmap & 0x7F) as usize) << 13 | (offset as usize - 0x6000)),
                0x6000..=0x7FFF => Self::bw_index(bw, ((self.bmap & 0x1F) as usize) << 13 | (offset as usize - 0x6000)).map_or(open, |i| bw[i]),
                0x8000..=0xFFFF => match (bank & 0x7F, offset) {
                    (0x00, 0xFFEA) => self.cnv as u8,
                    (0x00, 0xFFEB) => (self.cnv >> 8) as u8,
                    (0x00, 0xFFEE) => self.civ as u8,
                    (0x00, 0xFFEF) => (self.civ >> 8) as u8,
                    (0x00, 0xFFFC) => self.crv as u8,
                    (0x00, 0xFFFD) => (self.crv >> 8) as u8,
                    _ => self.rom_offset(address, rom.len()).map_or(open, |o| rom[o]),
                },
                _ => open,
            }
        } else if bank <= 0x5F {
            Self::bw_index(bw, address as usize & 0x3_FFFF).map_or(open, |i| bw[i])
        } else if (0x60..=0x6F).contains(&bank) {
            self.bitmap_read(bw, address as usize & 0xF_FFFF)
        } else if bank >= 0xC0 {
            self.rom_offset(address, rom.len()).map_or(open, |o| rom[o])
        } else {
            open
        }
    }

    /// The memory an S-CPU address selects, by the referee's decode of the address alone (D-36); 0 for none.
    pub fn snes_kind(address: u32) -> u8 {
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if bank & 0x40 == 0 {
            match offset {
                0x3000..=0x37FF => IRAM,
                0x6000..=0x7FFF => BW,
                0x8000..=0xFFFF => ROM,
                _ => 0,
            }
        } else if bank <= 0x4F {
            BW
        } else if bank >= 0xC0 {
            ROM
        } else {
            0
        }
    }

    /// The memory an SA-1 address selects (D-36); 0 for its I/O, open bus and internal cycles.
    fn sa1_kind(address: u32) -> u8 {
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if bank & 0x40 == 0 {
            match offset {
                0x0000..=0x07FF | 0x3000..=0x37FF => IRAM,
                0x6000..=0x7FFF => BW,
                0x8000..=0xFFFF => ROM,
                _ => 0,
            }
        } else if bank <= 0x6F {
            BW
        } else if bank >= 0xC0 {
            ROM
        } else {
            0
        }
    }

    /// D-36: the S-CPU holds memory `kind` over master clocks `from..to`. The S-CPU never waits: an SA-1 access
    /// already run into the hold is moved past it, with everything the SA-1 did after; one still ahead waits there.
    pub fn hold(&mut self, from: u64, to: u64, kind: u8) {
        let hit = self.log.iter().filter(|e| e.2 == kind && e.0 < to && from < e.1).map(|e| e.0).min();
        if let Some(start) = hit {
            let late = to - start;
            for e in self.log.iter_mut().filter(|e| e.0 >= start) {
                (e.0, e.1) = (e.0 + late, e.1 + late);
            }
            self.clock += late;
        }
        self.log.retain(|e| e.1 > from);
        if to > self.clock {
            self.holds.push_back((from, to, kind));
        }
    }

    /// An SA-1 access of `cost` clocks to memory `kind`, started past any S-CPU hold on it; BW-RAM's two cycles
    /// restart when a hold falls between them.
    fn access(&mut self, kind: u8, cost: u64) {
        let mut at = self.clock;
        if kind != 0 {
            // A hold ended before the SA-1's clock can delay nothing it does from here on.
            while self.holds.front().is_some_and(|h| h.1 <= at) {
                self.holds.pop_front();
            }
            while let Some(h) = self.holds.iter().find(|h| h.2 == kind && h.0 < at + cost && at < h.1) {
                at = h.1;
            }
            if at + cost > self.horizon {
                if self.log.len() == LOG {
                    self.log.remove(0);
                }
                self.log.push((at, at + cost, kind));
            }
        }
        self.clock = at + cost;
    }

    /// The S-CPU's read of a cartridge address, or None where nothing drives the bus.
    pub fn snes_read(&mut self, address: u32, rom: &[u8], bw: &[u8], side_effects: bool) -> Option<u8> {
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if bank & 0x40 == 0 {
            match offset {
                0x2200..=0x23FF => match offset {
                    0x2300 => Some(self.sfr),
                    0x230E => Some(VERSION),
                    _ => None,
                },
                0x3000..=0x37FF => Some(self.iram[(offset & 0x7FF) as usize]),
                0x6000..=0x7FFF => {
                    let at = ((self.bmaps & 0x1F) as usize) << 13 | (offset as usize - 0x6000);
                    Self::bw_index(bw, at).map(|i| bw[i])
                }
                _ => {
                    let v = match (bank & 0x7F, offset) {
                        (0x00, 0xFFEA) if self.scnt & 0x10 != 0 => self.snv as u8,
                        (0x00, 0xFFEB) if self.scnt & 0x10 != 0 => (self.snv >> 8) as u8,
                        (0x00, 0xFFEE) if self.scnt & 0x40 != 0 => self.siv as u8,
                        (0x00, 0xFFEF) if self.scnt & 0x40 != 0 => (self.siv >> 8) as u8,
                        _ => rom[self.rom_offset(address, rom.len())?],
                    };
                    Some(v)
                }
            }
        } else if bank <= 0x4F {
            if let Some(n) = self.char1 {
                if side_effects {
                    self.char1 = Some(n + 1);
                }
                return Some(self.char1_byte(bw, n));
            }
            Self::bw_index(bw, address as usize & 0x3_FFFF).map(|i| bw[i])
        } else {
            Some(rom[self.rom_offset(address, rom.len())?])
        }
    }

    pub fn snes_write(&mut self, address: u32, value: u8, rom: &[u8], bw: &mut [u8]) {
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if bank & 0x40 == 0 {
            match offset {
                0x2200..=0x23FF => self.io_write(Side::Snes, offset, value, rom, bw),
                0x3000..=0x37FF => {
                    if self.siwp & (1 << ((offset >> 8) & 7)) != 0 {
                        self.iram[(offset & 0x7FF) as usize] = value;
                    }
                }
                0x6000..=0x7FFF => {
                    let at = ((self.bmaps & 0x1F) as usize) << 13 | (offset as usize - 0x6000);
                    self.bw_store(bw, at, value);
                }
                _ => {}
            }
        } else if bank <= 0x4F {
            self.bw_store(bw, address as usize & 0x3_FFFF, value);
        }
    }

    fn bw_store(&mut self, bw: &mut [u8], at: usize, value: u8) {
        if let Some(i) = Self::bw_index(bw, at) {
            if self.bw_writable(at) {
                bw[i] = value;
            }
        }
    }

    /// One byte of character conversion 1's output: the bitmap at SDA, CDMA's width in characters and depth,
    /// read out as bitplaned tiles in order (fullsnes, "Character Conversion 1").
    fn char1_byte(&self, bw: &[u8], n: u32) -> u8 {
        let bpp = [8u32, 4, 2, 8][(self.cdma & 3) as usize];
        let width = 1u32 << ((self.cdma >> 2) & 7).min(5);
        let per_tile = 8 * bpp;
        let (tile, b) = (n / per_tile, n % per_tile);
        let (pair, y, odd) = (b / 16, (b % 16) / 2, b % 2);
        let plane = pair * 2 + odd;
        let row = (tile / width) * 8 + y;
        let stride = width * 8 * bpp;
        let mut out = 0u8;
        for px in 0..8 {
            let x = (tile % width) * 8 + px;
            let bit = row * stride + x * bpp;
            let at = self.sda as usize + (bit / 8) as usize;
            let byte = Self::bw_index(bw, at).map_or(0, |i| bw[i]);
            let value = (byte >> (bit % 8)) as u32 & ((1 << bpp) - 1).min(0xFF);
            out |= (((value >> plane) & 1) as u8) << (7 - px);
        }
        out
    }

    /// The S-CPU's or the SA-1's write to $2200-$23FF, each register taking only its side's writes.
    fn io_write(&mut self, side: Side, reg: u16, v: u8, rom: &[u8], bw: &mut [u8]) {
        let snes = matches!(reg, 0x2200..=0x2208 | 0x2220..=0x2224 | 0x2226 | 0x2228 | 0x2229);
        let both = matches!(reg, 0x2231..=0x2237);
        if !both && (snes != (side == Side::Snes)) {
            return;
        }
        match reg {
            0x2200 => {
                self.cfr = (self.cfr & 0xF0) | (v & 0x0F);
                if v & 0x80 != 0 {
                    self.cfr |= 0x80;
                }
                if v & 0x10 != 0 {
                    self.cfr |= 0x10;
                    if self.cie & 0x10 != 0 {
                        self.nmi_pending = true;
                    }
                }
                if self.ccnt & 0x20 != 0 && v & 0x20 == 0 {
                    self.reset_pending = true;
                }
                if v & 0x20 != 0 {
                    // D-34: holding the SA-1 in reset clears its I-RAM write protection (absindx's test 221).
                    self.ciwp = 0;
                }
                self.ccnt = v;
            }
            0x2201 => self.sie = v,
            0x2202 => self.sfr &= !(v & 0xA0),
            0x2203 => set_byte16(&mut self.crv, 0, v),
            0x2204 => set_byte16(&mut self.crv, 1, v),
            0x2205 => set_byte16(&mut self.cnv, 0, v),
            0x2206 => set_byte16(&mut self.cnv, 1, v),
            0x2207 => set_byte16(&mut self.civ, 0, v),
            0x2208 => set_byte16(&mut self.civ, 1, v),
            0x2209 => {
                self.scnt = v;
                self.sfr = (self.sfr & 0xA0) | (v & 0x5F);
                if v & 0x80 != 0 {
                    self.sfr |= 0x80;
                }
            }
            0x220A => self.cie = v,
            0x220B => {
                self.cfr &= !(v & 0xF0);
                if v & 0x10 != 0 {
                    self.nmi_pending = false;
                }
            }
            0x220C => set_byte16(&mut self.snv, 0, v),
            0x220D => set_byte16(&mut self.snv, 1, v),
            0x220E => set_byte16(&mut self.siv, 0, v),
            0x220F => set_byte16(&mut self.siv, 1, v),
            0x2210 => self.tmc = v,
            0x2211 => {
                self.timer_zero = self.clock;
                self.timer_seen = 0;
            }
            0x2212 => self.hcmp = (self.hcmp & 0x100) | v as u16,
            0x2213 => self.hcmp = (self.hcmp & 0xFF) | ((v as u16 & 1) << 8),
            0x2214 => self.vcmp = (self.vcmp & 0x100) | v as u16,
            0x2215 => self.vcmp = (self.vcmp & 0xFF) | ((v as u16 & 1) << 8),
            0x2220..=0x2223 => {
                self.mmc[(reg - 0x2220) as usize] = v;
                self.rom_banks_for = usize::MAX;
            }
            0x2224 => self.bmaps = v,
            0x2225 => self.bmap = v,
            0x2226 => self.sbwe = v,
            0x2227 => self.cbwe = v,
            0x2228 => self.bwpa = v,
            0x2229 => self.siwp = v,
            0x222A => self.ciwp = v,
            0x2230 => {
                self.dcnt = v;
                if v & 0x20 == 0 || v & 0x80 == 0 {
                    self.row = 0;
                }
            }
            0x2231 => {
                self.cdma = v & 0x1F;
                if v & 0x80 != 0 {
                    self.char1 = None;
                }
            }
            0x2232 => set_byte24(&mut self.sda, 0, v),
            0x2233 => set_byte24(&mut self.sda, 1, v),
            0x2234 => set_byte24(&mut self.sda, 2, v),
            0x2235 => set_byte24(&mut self.dda, 0, v),
            0x2236 => {
                set_byte24(&mut self.dda, 1, v);
                if self.dcnt & 0x20 != 0 && self.dcnt & 0x10 != 0 {
                    // Character conversion 1 starts on DDA; its first character is ready for the S-CPU at once.
                    self.char1 = Some(0);
                    self.sfr |= 0x20;
                } else if self.dcnt & 0xA4 == 0x80 {
                    self.dma(rom, bw);
                }
            }
            0x2237 => {
                set_byte24(&mut self.dda, 2, v);
                if self.dcnt & 0xA4 == 0x84 {
                    self.dma(rom, bw);
                }
            }
            0x2238 => set_byte16(&mut self.dtc, 0, v),
            0x2239 => set_byte16(&mut self.dtc, 1, v),
            0x223F => self.bbf = v,
            0x2240..=0x224F => {
                self.brf[(reg - 0x2240) as usize] = v;
                if self.dcnt & 0xB0 == 0xA0 && (reg == 0x2247 || reg == 0x224F) {
                    self.char2_row(if reg == 0x2247 { 0 } else { 8 });
                }
            }
            0x2250 => {
                self.mcnt = v;
                if v & 2 != 0 {
                    self.mr = 0;
                    self.overflow = false;
                }
            }
            0x2251 => set_byte16(&mut self.ma, 0, v),
            0x2252 => set_byte16(&mut self.ma, 1, v),
            0x2253 => set_byte16(&mut self.mb, 0, v),
            0x2254 => {
                set_byte16(&mut self.mb, 1, v);
                self.arithmetic();
            }
            0x2258 => {
                self.vbd = v;
                if v & 0x80 == 0 {
                    self.vbit += self.vlen();
                }
            }
            0x2259 => set_byte24(&mut self.vda, 0, v),
            0x225A => set_byte24(&mut self.vda, 1, v),
            0x225B => {
                set_byte24(&mut self.vda, 2, v);
                self.vbit = 0;
            }
            _ => {}
        }
    }

    fn vlen(&self) -> u32 {
        match self.vbd & 0x0F {
            0 => 16,
            n => n as u32,
        }
    }

    /// The 16 bits at the variable-length reader's position, ROM read through the SA-1's map.
    fn vdp(&self, rom: &[u8]) -> u16 {
        let byte = |k: u32| self.rom_offset(self.vda.wrapping_add(k) & 0xFF_FFFF, rom.len()).map_or(0, |o| rom[o]) as u32;
        let at = self.vbit / 8;
        let word = byte(at) | byte(at + 1) << 8 | byte(at + 2) << 16;
        (word >> (self.vbit % 8)) as u16
    }

    /// fullsnes, "Arithmetic Maths": a signed product, a signed quotient with an unsigned remainder, or a 40-bit
    /// running sum of products; division by zero gives zeros.
    fn arithmetic(&mut self) {
        let a = self.ma as i16 as i64;
        match self.mcnt & 3 {
            0 => self.mr = (a * self.mb as i16 as i64) as u64 & 0xFF_FFFF_FFFF,
            1 => {
                let b = self.mb as i64;
                if b == 0 {
                    self.mr = 0;
                } else {
                    let (q, r) = (a.div_euclid(b), a.rem_euclid(b));
                    self.mr = ((r as u64 & 0xFFFF) << 16) | (q as u64 & 0xFFFF);
                }
            }
            _ => {
                let sum = ((self.mr << 24) as i64 >> 24) + a * self.mb as i16 as i64;
                self.overflow |= !(-(1i64 << 39)..(1i64 << 39)).contains(&sum);
                self.mr = sum as u64 & 0xFF_FFFF_FFFF;
            }
        }
    }

    /// Character conversion 2: the eight pixels just written, bitplaned into row `row` of the I-RAM buffer's tile.
    fn char2_row(&mut self, half: usize) {
        let bpp = [8usize, 4, 2, 8][(self.cdma & 3) as usize];
        let per_tile = 8 * bpp;
        let tile = (self.row as usize / 8) & 1;
        let y = self.row as usize % 8;
        let base = (self.dda as usize & 0x7FF) + tile * per_tile;
        for plane in 0..bpp {
            let mut byte = 0u8;
            for x in 0..8 {
                byte |= ((self.brf[half + x] >> plane) & 1) << (7 - x);
            }
            self.iram[(base + (plane / 2) * 16 + y * 2 + (plane % 2)) & 0x7FF] = byte;
        }
        self.row = (self.row + 1) % 16;
    }

    /// Normal DMA (fullsnes, "DMA Transfers"): DTC bytes from ROM, BW-RAM or I-RAM to I-RAM or BW-RAM, the SA-1's
    /// clock charged at the transfer's rate, and the DMA interrupt raised at its end.
    fn dma(&mut self, rom: &[u8], bw: &mut [u8]) {
        let source = self.dcnt & 3;
        let to_bw = self.dcnt & 4 != 0;
        for k in 0..self.dtc as u32 {
            let v = match source {
                0 => self.rom_offset((self.sda + k) & 0xFF_FFFF, rom.len()).map_or(0, |o| rom[o]),
                1 => Self::bw_index(bw, ((self.sda + k) & 0x3_FFFF) as usize).map_or(0, |i| bw[i]),
                _ => self.iram[((self.sda + k) & 0x7FF) as usize],
            };
            if to_bw {
                if let Some(i) = Self::bw_index(bw, ((self.dda + k) & 0x3_FFFF) as usize) {
                    bw[i] = v;
                }
            } else {
                self.iram[((self.dda + k) & 0x7FF) as usize] = v;
            }
        }
        self.clock += self.dtc as u64 * if source == 0 && !to_bw { FAST } else { BWRAM };
        self.cfr |= 0x20;
    }

    /// The H/V timer's interrupt: whether a match was passed since the last check (fullsnes, "Timer"; HCNT and VCNT
    /// read as compare values, as fullsnes argues they must be).
    fn timer_check(&mut self) {
        if self.tmc & 3 == 0 {
            return;
        }
        let dots = (self.clock - self.timer_zero) / 4;
        let seen = self.timer_seen;
        self.timer_seen = dots;
        let (width, lines) = if self.tmc & 0x80 != 0 { (512u64, 512u64) } else { (341, if self.pal { 312 } else { 262 }) };
        let (period, phase) = match self.tmc & 3 {
            1 => (width, self.hcmp as u64),
            2 => (width * lines, self.vcmp as u64 * width),
            _ => (width * lines, self.vcmp as u64 * width + self.hcmp as u64),
        };
        let passed = |d: u64| (d + period - phase % period) / period;
        if dots > seen && passed(dots) > passed(seen) {
            self.cfr |= 0x40;
        }
    }

    fn counters(&self) -> (u16, u16) {
        let dots = (self.clock - self.timer_zero) / 4;
        let (width, lines) = if self.tmc & 0x80 != 0 { (512u64, 512u64) } else { (341, if self.pal { 312 } else { 262 }) };
        ((dots % width) as u16, ((dots / width) % lines) as u16)
    }

    /// Runs the SA-1 until its clock reaches `target`; held in reset or by CCNT's wait it only lets time pass.
    pub fn run_to(&mut self, target: u64, rom: &[u8], bw: &mut [u8]) {
        self.horizon = target;
        self.run_until(target, rom, bw);
        self.holds.retain(|h| h.1 > self.clock);
    }

    fn run_until(&mut self, target: u64, rom: &[u8], bw: &mut [u8]) {
        if self.rom_banks_for != rom.len() {
            self.build_rom_banks(rom.len());
        }
        // The CPU is taken out once for the whole run, the bus reaching every other field (VenusRT_Native.md §58).
        let mut cpu = self.cpu;
        while self.clock < target {
            if self.ccnt & 0x60 != 0 {
                self.clock = target;
                self.timer_check();
                break;
            }
            let mut want_trace = false;
            let mut trace_flags = 0u32;
            if let Some(p) = self.probe.as_mut() {
                if p.before((cpu.pbr as u32) << 16 | cpu.pc as u32) {
                    break;
                }
                want_trace = p.trace;
                trace_flags = p.trace_flags;
            }
            let (pc_before, cycle_before, regs_before, insn_bytes, insn_len, disasm_flags) = if want_trace {
                use emusen_native::debug::disasm;
                let pc24 = ((cpu.pbr as u32) << 16) | cpu.pc as u32;
                let mut w = crate::disasm::w65816::Widths { m: cpu.e || cpu.p & 0x20 != 0, x: cpu.e || cpu.p & 0x10 != 0, e: cpu.e };
                let insn = crate::disasm::w65816::decode(&|a| self.peek(a, rom, bw), pc24, &mut w, cpu.dbr);
                let mut bytes = [0u8; 8];
                let len = insn.bytes.len().min(8);
                bytes[..len].copy_from_slice(&insn.bytes[..len]);
                let df = if cpu.e { disasm::EMU } else { (if cpu.p & 0x20 != 0 { disasm::M8 } else { disasm::M16 }) | (if cpu.p & 0x10 != 0 { disasm::X8 } else { disasm::X16 }) };
                let regs = [cpu.a as u64, cpu.x as u64, cpu.y as u64, cpu.s as u64, cpu.d as u64, cpu.pbr as u64, cpu.dbr as u64, cpu.p as u64];
                (pc24, self.clock, regs, bytes, len as u8, df)
            } else {
                (0, 0, [0; 8], [0; 8], 0, 0)
            };
            {
                let mut bus = Sa1Bus { s: self, rom, bw };
                if bus.s.reset_pending {
                    bus.s.reset_pending = false;
                    cpu.interrupt(&mut bus, Interrupt::Reset);
                } else if bus.s.nmi_pending {
                    bus.s.nmi_pending = false;
                    cpu.interrupt(&mut bus, Interrupt::Nmi);
                } else if bus.s.sa1_irq() && (cpu.p & flag::I == 0 || cpu.waiting) {
                    if cpu.p & flag::I == 0 {
                        cpu.interrupt(&mut bus, Interrupt::Irq);
                    } else {
                        cpu.waiting = false;
                    }
                } else {
                    cpu.step(&mut bus);
                }
            }
            if want_trace {
                if let Some(p) = self.probe.as_mut() {
                    let mut rec = emusen_native::core::TraceRecord {
                        size: std::mem::size_of::<emusen_native::core::TraceRecord>() as u32,
                        cycle: cycle_before,
                        pc: pc_before as u64,
                        scanline: -1,
                        dot: -1,
                        disasm_flags,
                        processor: 2,
                        insn_len,
                        mem_space: 0xFF,
                        insn_bytes,
                        ..Default::default()
                    };
                    if trace_flags & emusen_native::debug::trace_cfg::REGISTERS != 0 {
                        rec.reg_count = 8;
                        rec.reg_indices = [0, 1, 2, 3, 4, 5, 7, 8];
                        rec.regs = regs_before;
                    }
                    p.trace_records.push(rec);
                }
            }
            self.timer_check();
        }
        self.cpu = cpu;
    }

    /// The state beyond the I-RAM, which travels beside it.
    pub fn pack(&self) -> Vec<u8> {
        let c = &self.cpu;
        let mut o = Vec::new();
        for v in [c.a, c.x, c.y, c.s, c.d, c.pc, self.crv, self.cnv, self.civ, self.snv, self.siv, self.hcmp, self.vcmp, self.hlatch, self.vlatch, self.dtc, self.ma, self.mb] {
            o.extend(v.to_le_bytes());
        }
        o.extend([c.dbr, c.pbr, c.p, c.e as u8, c.waiting as u8, c.stopped as u8, self.mdr, self.ccnt, self.sie, self.sfr, self.scnt, self.cfr, self.cie]);
        o.extend([self.nmi_pending as u8, self.reset_pending as u8, self.tmc, self.bmaps, self.bmap, self.sbwe, self.cbwe, self.bwpa, self.siwp, self.ciwp, self.bbf]);
        o.extend([self.dcnt, self.cdma, self.row, self.mcnt, self.overflow as u8, self.vbd, self.char1.is_some() as u8]);
        o.extend(self.mmc);
        o.extend(self.brf);
        for v in [self.clock, self.timer_zero, self.timer_seen, self.mr] {
            o.extend(v.to_le_bytes());
        }
        for v in [self.sda, self.dda, self.vda, self.vbit, self.char1.unwrap_or(0)] {
            o.extend(v.to_le_bytes());
        }
        o.extend_from_slice(&self.iram);
        o.push(self.log.len() as u8);
        for k in 0..LOG {
            let (from, to, kind) = self.log.get(k).copied().unwrap_or_default();
            o.extend(from.to_le_bytes());
            o.extend(to.to_le_bytes());
            o.push(kind);
        }
        o
    }

    pub fn unpack(&mut self, d: &[u8]) {
        let w = |i: usize| u16::from_le_bytes([d[i * 2], d[i * 2 + 1]]);
        let c = &mut self.cpu;
        (c.a, c.x, c.y, c.s, c.d, c.pc) = (w(0), w(1), w(2), w(3), w(4), w(5));
        (self.crv, self.cnv, self.civ, self.snv, self.siv, self.hcmp, self.vcmp) = (w(6), w(7), w(8), w(9), w(10), w(11), w(12));
        (self.hlatch, self.vlatch, self.dtc, self.ma, self.mb) = (w(13), w(14), w(15), w(16), w(17));
        let b = &d[36..];
        (c.dbr, c.pbr, c.p, c.e, c.waiting, c.stopped) = (b[0], b[1], b[2], b[3] != 0, b[4] != 0, b[5] != 0);
        (self.mdr, self.ccnt, self.sie, self.sfr, self.scnt, self.cfr, self.cie) = (b[6], b[7], b[8], b[9], b[10], b[11], b[12]);
        (self.nmi_pending, self.reset_pending, self.tmc, self.bmaps, self.bmap, self.sbwe) = (b[13] != 0, b[14] != 0, b[15], b[16], b[17], b[18]);
        (self.cbwe, self.bwpa, self.siwp, self.ciwp, self.bbf) = (b[19], b[20], b[21], b[22], b[23]);
        (self.dcnt, self.cdma, self.row, self.mcnt, self.overflow, self.vbd) = (b[24], b[25], b[26] % 16, b[27], b[28] != 0, b[29]);
        let char1 = b[30] != 0;
        self.mmc.copy_from_slice(&b[31..35]);
        self.brf.copy_from_slice(&b[35..51]);
        let q = |i: usize| u64::from_le_bytes(b[51 + i * 8..59 + i * 8].try_into().expect("eight bytes"));
        (self.clock, self.timer_zero, self.timer_seen, self.mr) = (q(0), q(1), q(2), q(3));
        let l = |i: usize| u32::from_le_bytes(b[83 + i * 4..87 + i * 4].try_into().expect("four bytes"));
        (self.sda, self.dda, self.vda, self.vbit) = (l(0), l(1), l(2), l(3));
        self.char1 = char1.then_some(l(4));
        self.iram.copy_from_slice(&b[103..103 + 0x800]);
        let g = &b[103 + 0x800..];
        let q = |i: usize| u64::from_le_bytes(g[i..i + 8].try_into().expect("eight bytes"));
        self.log = (0..(g[0] as usize).min(LOG)).map(|k| (q(1 + k * 17), q(9 + k * 17), g[17 + k * 17])).collect();
        self.holds.clear();
        self.rom_banks_for = usize::MAX;
    }
}

/// Byte `i` of a 16-bit register, as the S-CPU and the SA-1 write them a byte at a time.
fn set_byte16(r: &mut u16, i: u32, v: u8) {
    *r = (*r & !(0xFF << (i * 8))) | (v as u16) << (i * 8);
}

/// Byte `i` of a 24-bit address register.
fn set_byte24(r: &mut u32, i: u32, v: u8) {
    *r = (*r & !(0xFF << (i * 8))) | (v as u32) << (i * 8);
}

/// $230E's version code. fullsnes knows none; the chip is the RF5A123, and the value is VenusRT's choice until a
/// test ROM says otherwise (D-33).
const VERSION: u8 = 0x23;

/// The SA-1's view of the cartridge (fullsnes, "Memory Map (SA-1 Side)").
struct Sa1Bus<'a> {
    s: &'a mut Sa1,
    rom: &'a [u8],
    bw: &'a mut [u8],
}

impl Sa1Bus<'_> {
    fn load(&mut self, address: u32) -> (u8, u64) {
        let s = &mut *self.s;
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        let open = s.mdr;
        let (v, cost) = if bank & 0x40 == 0 {
            match offset {
                0x0000..=0x07FF => (s.iram[offset as usize], FAST),
                0x3000..=0x37FF => (s.iram[(offset & 0x7FF) as usize], FAST),
                0x2200..=0x23FF => {
                    let v = match offset {
                        0x2301 => s.cfr,
                        0x2302 => {
                            let (h, v) = s.counters();
                            (s.hlatch, s.vlatch) = (h, v);
                            h as u8
                        }
                        0x2303 => (s.hlatch >> 8) as u8,
                        0x2304 => s.vlatch as u8,
                        0x2305 => (s.vlatch >> 8) as u8,
                        0x2306..=0x230A => (s.mr >> ((offset - 0x2306) * 8)) as u8,
                        0x230B => (s.overflow as u8) << 7 | (open & 0x7F),
                        0x230C => s.vdp(self.rom) as u8,
                        0x230D => {
                            let v = (s.vdp(self.rom) >> 8) as u8;
                            if s.vbd & 0x80 != 0 {
                                s.vbit += s.vlen();
                            }
                            v
                        }
                        _ => open,
                    };
                    (v, FAST)
                }
                0x6000..=0x7FFF => {
                    if s.bmap & 0x80 != 0 {
                        let i = ((s.bmap & 0x7F) as usize) << 13 | (offset as usize - 0x6000);
                        (s.bitmap_read(self.bw, i), BWRAM)
                    } else {
                        let at = ((s.bmap & 0x1F) as usize) << 13 | (offset as usize - 0x6000);
                        (Sa1::bw_index(self.bw, at).map_or(open, |i| self.bw[i]), BWRAM)
                    }
                }
                0x8000..=0xFFFF => {
                    let v = match (bank & 0x7F, offset) {
                        (0x00, 0xFFEA) => s.cnv as u8,
                        (0x00, 0xFFEB) => (s.cnv >> 8) as u8,
                        (0x00, 0xFFEE) => s.civ as u8,
                        (0x00, 0xFFEF) => (s.civ >> 8) as u8,
                        (0x00, 0xFFFC) => s.crv as u8,
                        (0x00, 0xFFFD) => (s.crv >> 8) as u8,
                        _ => s.rom_offset(address, self.rom.len()).map_or(open, |o| self.rom[o]),
                    };
                    (v, FAST)
                }
                _ => (open, FAST),
            }
        } else if bank <= 0x5F {
            (Sa1::bw_index(self.bw, address as usize & 0x3_FFFF).map_or(open, |i| self.bw[i]), BWRAM)
        } else if (0x60..=0x6F).contains(&bank) {
            (s.bitmap_read(self.bw, address as usize & 0xF_FFFF), BWRAM)
        } else if bank >= 0xC0 {
            (s.rom_offset(address, self.rom.len()).map_or(open, |o| self.rom[o]), FAST)
        } else {
            (open, FAST)
        };
        (v, cost)
    }

    fn store(&mut self, address: u32, value: u8) -> u64 {
        let s = &mut *self.s;
        let bank = (address >> 16) as u8;
        let offset = address as u16;
        if bank & 0x40 == 0 {
            match offset {
                0x0000..=0x07FF | 0x3000..=0x37FF => {
                    if s.ciwp & (1 << ((offset >> 8) & 7)) != 0 {
                        s.iram[(offset & 0x7FF) as usize] = value;
                    }
                    FAST
                }
                0x2200..=0x23FF => {
                    s.io_write(Side::Sa1, offset, value, self.rom, self.bw);
                    FAST
                }
                0x6000..=0x7FFF => {
                    if s.bmap & 0x80 != 0 {
                        let i = ((s.bmap & 0x7F) as usize) << 13 | (offset as usize - 0x6000);
                        s.bitmap_write(self.bw, i, value);
                    } else {
                        let at = ((s.bmap & 0x1F) as usize) << 13 | (offset as usize - 0x6000);
                        s.bw_store(self.bw, at, value);
                    }
                    BWRAM
                }
                _ => FAST,
            }
        } else if bank <= 0x5F {
            s.bw_store(self.bw, address as usize & 0x3_FFFF, value);
            BWRAM
        } else if (0x60..=0x6F).contains(&bank) {
            s.bitmap_write(self.bw, address as usize & 0xF_FFFF, value);
            BWRAM
        } else {
            FAST
        }
    }
}

impl Bus for Sa1Bus<'_> {
    #[inline]
    fn read(&mut self, address: u32, _pins: u8) -> u8 {
        let (lo, hi, base) = self.s.rom_banks[(address >> 16) as usize & 0xFF];
        let offset = address as u16;
        if (lo..=hi).contains(&offset) {
            let v = self.rom[base.wrapping_add(offset as u32) as usize];
            self.s.mdr = v;
            self.s.access(ROM, FAST);
            return v;
        }
        let (v, cost) = self.load(address);
        self.s.mdr = v;
        self.s.access(Sa1::sa1_kind(address), cost);
        v
    }

    fn write(&mut self, address: u32, value: u8, pins: u8) {
        if pins & (crate::cpu::pin::VDA | crate::cpu::pin::VPA) == 0 {
            self.s.clock += FAST;
            return;
        }
        self.s.mdr = value;
        let cost = self.store(address, value);
        self.s.access(Sa1::sa1_kind(address), cost);
    }

    fn idle(&mut self, _address: u32, _pins: u8) {
        self.s.clock += FAST;
    }

    fn halted(&mut self) {
        self.s.clock += FAST;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // D-36: an SA-1 access to the memory the S-CPU holds waits for the hold's end, one to another memory does not,
    // and one the SA-1 already ran into a later hold is moved past it.
    #[test]
    fn an_scpu_hold_delays_the_sa1_on_that_memory_only() {
        let mut s = Sa1::new(false);
        s.hold(3, 8, ROM);
        s.access(ROM, FAST);
        assert_eq!(s.clock, 2);
        s.access(ROM, FAST);
        assert_eq!(s.clock, 10);
        s.access(IRAM, FAST);
        assert_eq!(s.clock, 12);
        s.horizon = 12;
        s.access(ROM, FAST);
        s.hold(13, 16, ROM);
        assert_eq!(s.clock, 18);
        s.access(BW, BWRAM);
        s.hold(19, 22, BW);
        assert_eq!(s.clock, 26);
    }

    // fullsnes, "Memory Control": LoROM banks use their region's 1 MiB block until bit 7 maps another; HiROM always
    // follows the register.
    #[test]
    fn the_mmc_maps_rom_by_region() {
        let mut s = Sa1::new(false);
        let size = 0x40_0000;
        assert_eq!(s.rom_offset(0x00_8000, size), Some(0));
        assert_eq!(s.rom_offset(0x20_8000, size), Some(0x10_0000));
        assert_eq!(s.rom_offset(0xC1_0000, size), Some(0x1_0000));
        s.mmc[0] = 0x83;
        assert_eq!(s.rom_offset(0x01_8000, size), Some(0x30_8000));
        s.mmc[2] = 0x01;
        assert_eq!(s.rom_offset(0xE0_1234, size), Some(0x10_1234));
    }

    // The per-bank ROM table gives what `rom_offset` gives wherever it claims a window, for any MMC setting and size.
    #[test]
    fn the_rom_bank_table_agrees_with_the_mmc_decode() {
        let mut s = Sa1::new(false);
        for size in [0x10_0000usize, 0x30_0000, 0x40_0000, 0x50_0000, 0x18_8000] {
            for mmc in [[0, 1, 2, 3], [0x83, 0x80, 5, 0x81], [7, 6, 0x85, 2]] {
                s.mmc = mmc;
                s.build_rom_banks(size);
                for bank in 0..256u32 {
                    let (lo, hi, base) = s.rom_banks[bank as usize];
                    for offset in (lo as u32..=hi as u32).step_by(0x3FF).chain([lo as u32, hi as u32]).filter(|_| lo <= hi) {
                        let at = bank << 16 | offset;
                        assert_eq!(Some(base.wrapping_add(offset) as usize), s.rom_offset(at, size), "{size:X} {mmc:?} {at:06X}");
                    }
                    assert!(lo > hi || size % 0x1_0000 == 0);
                }
            }
        }
    }

    // fullsnes, "Arithmetic Maths": a signed product, a signed quotient and an unsigned remainder, and the running sum.
    #[test]
    fn the_arithmetic_unit_multiplies_divides_and_sums() {
        let mut s = Sa1::new(false);
        let (rom, mut bw) = (vec![0u8; 0x8000], vec![0u8; 0x2000]);
        for (r, v) in [(0x2250, 0), (0x2251, 0xFE), (0x2252, 0xFF), (0x2253, 3), (0x2254, 0)] {
            s.io_write(Side::Sa1, r, v, &rom, &mut bw);
        }
        assert_eq!(s.mr, 0xFF_FFFF_FFFA);
        for (r, v) in [(0x2250, 1), (0x2251, 0xF9), (0x2252, 0xFF), (0x2253, 2), (0x2254, 0)] {
            s.io_write(Side::Sa1, r, v, &rom, &mut bw);
        }
        assert_eq!(s.mr & 0xFFFF_FFFF, 1 << 16 | 0xFFFC);
        for (r, v) in [(0x2250, 2), (0x2251, 10), (0x2252, 0), (0x2253, 10), (0x2254, 0), (0x2254, 0)] {
            s.io_write(Side::Sa1, r, v, &rom, &mut bw);
        }
        assert_eq!(s.mr, 200);
    }

    // Character conversion 2 at 2 bits: a row of pixels becomes the tile row's two bitplanes in I-RAM.
    #[test]
    fn character_conversion_two_bitplanes_a_row() {
        let mut s = Sa1::new(false);
        let (rom, mut bw) = (vec![0u8; 0x8000], vec![0u8; 0x2000]);
        for (r, v) in [(0x2230, 0xA0), (0x2231, 2), (0x2235, 0x00), (0x2236, 0x01)] {
            s.io_write(Side::Sa1, r, v, &rom, &mut bw);
        }
        for x in 0..8u16 {
            s.io_write(Side::Sa1, 0x2240 + x, [3, 0, 1, 2, 0, 0, 0, 1][x as usize], &rom, &mut bw);
        }
        assert_eq!((s.iram[0x100], s.iram[0x101]), (0b1010_0001, 0b1001_0000));
    }

    // D-49: a reset's three stack cycles take S down by three in page 1 and load nothing, from the power-on SL of $FF
    // and from wherever S stood, which a console shows as $01FC both times (absindx's SA1RamProtectionTest).
    #[test]
    fn the_sa1_reset_takes_s_down_by_three() {
        let mut s = Sa1::new(false);
        let (mut rom, mut bw) = (vec![0xEAu8; 0x8000], vec![0u8; 0x2000]);
        rom[..2].copy_from_slice(&[0x80, 0xFE]);
        let release = |s: &mut Sa1, rom: &[u8], bw: &mut [u8]| {
            for (r, v) in [(0x2203, 0x00), (0x2204, 0x80), (0x2200, 0x20), (0x2200, 0x00)] {
                s.io_write(Side::Snes, r, v, rom, bw);
            }
            let target = s.clock + 1000;
            s.run_until(target, rom, bw);
        };
        release(&mut s, &rom, &mut bw);
        assert_eq!((s.cpu.pc, s.cpu.s), (0x8000, 0x01FC));
        s.cpu.s = 0x01FF;
        release(&mut s, &rom, &mut bw);
        assert_eq!(s.cpu.s, 0x01FC);
    }
}
