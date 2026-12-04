//! C#'s `MemoryBus`: the CPU's address decode, OAM DMA and the per-cycle clock of everything the CPU drives. See Moon_Memory.md §1.

use std::collections::HashMap;

use super::{Board, Controller};
use crate::Skip;
use crate::apu::Apu;
use crate::debug::DebugState;
use crate::model::Model;
use crate::ppu::Ppu;
use crate::state::{StateReader, StateResult, StateWriter};
use emusen_native::debug::{Hooks, cdl, hw_event, hw_event_flag, kind, trace_cfg, trace_rec};

pub const RAM_SIZE: usize = 0x0800;
pub const OAM_DMA_REGISTER: u16 = 0x4014;
pub const DOTS_PER_CPU_CYCLE: i32 = 3;

/// The spaces a reported store/load is logged under, matching `v1::SPACES` and register windows.
pub const SPACE_RAM: u32 = 0;
pub const SPACE_PRG_ROM: u32 = 1;
pub const SPACE_PRG_RAM: u32 = 2;
pub const SPACE_CHR: u32 = 3;
pub const SPACE_CIRAM: u32 = 4;
pub const SPACE_CPU_BUS: u32 = 7;
pub const SPACE_PPU_REGISTERS: u32 = 8;
pub const SPACE_APU_REGISTERS: u32 = 9;

/// Game Genie's table: per patched CPU address, 256 entries of `0x100 | patched` or 0, one per original byte.
pub type RomPatches = HashMap<u16, Box<[u16; 256]>>;

#[derive(Clone, Debug, PartialEq)]
pub struct MemoryBus {
    pub open_bus: u8,
    pub pending_dma_cycles: i32,
    pub ram: [u8; RAM_SIZE],
    pub stolen_cycles: i32,

    pub board: Skip<Board>,
    pub ppu: Skip<Ppu>,
    pub apu: Skip<Apu>,
    pub controller1: Skip<Controller>,
    pub controller2: Skip<Controller>,
    pub mapper_clocks_on_cpu: Skip<bool>,
    pub rom_patches: Skip<Option<Box<RomPatches>>>,
    pub oam_dma_pending: Skip<bool>,
    pub oam_dma_page: Skip<u8>,
    pub last_read_cycle: Skip<i64>,
    pub last_read_address: Skip<u16>,
    pub strobe_latch: Skip<bool>,
    pub strobe_out: Skip<bool>,
    /// `InternalBus`: the 2A03's internal data bus.
    pub internal_bus: Skip<u8>,
    /// C#'s `Cpu.Cycles`, which the CPU stamps here at each cycle's start.
    pub cpu_cycles: Skip<i64>,
    /// The debugger's tables and logs, which only the `Observed` view of this bus writes.
    pub hooks: Skip<Box<Hooks>>,
    /// The v1.20 trace, hardware-event, raster-halt, and CDL state, preserved across reset and state load.
    pub debug: Skip<Box<DebugState>>,
    /// The 2A07's clock: one CPU cycle in five takes a fourth dot, the cycle `dot_phase` counts to (Moon_PAL.md §4.1).
    pub long_cycles: Skip<bool>,
    /// Cycles since the last long one, 0 to 4; written in a PAL state's tail.
    pub dot_phase: Skip<u8>,
    /// The 2A07 halts for DMA only on an instruction's first cycle (Moon_PAL.md §6).
    pub dma_on_first_cycle: Skip<bool>,
}

impl MemoryBus {
    pub fn new(board: Board, ppu: Ppu, apu: Apu) -> Self {
        let clocks = board.mapper.clocks_on_cpu_cycle();
        MemoryBus {
            open_bus: 0,
            pending_dma_cycles: 0,
            ram: [0; RAM_SIZE],
            stolen_cycles: 0,
            board: Skip(board),
            ppu: Skip(ppu),
            apu: Skip(apu),
            controller1: Skip(Controller::default()),
            controller2: Skip(Controller::default()),
            mapper_clocks_on_cpu: Skip(clocks),
            rom_patches: Skip(None),
            oam_dma_pending: Skip(false),
            oam_dma_page: Skip(0),
            last_read_cycle: Skip(-2),
            last_read_address: Skip(0),
            strobe_latch: Skip(false),
            strobe_out: Skip(false),
            internal_bus: Skip(0),
            cpu_cycles: Skip(0),
            hooks: Skip(Box::new(Hooks::new(&[16]))),
            debug: Skip(Box::new(DebugState::default())),
            long_cycles: Skip(false),
            dot_phase: Skip(0),
            dma_on_first_cycle: Skip(false),
        }
    }

    /// The console's clocks for the CPU, the PPU and the APU; the APU's samples stay at `sample_rate`.
    pub fn set_model(&mut self, model: Model, sample_rate: i32) {
        *self.long_cycles = model.long_cycles();
        *self.dot_phase = 0;
        *self.dma_on_first_cycle = model.dma_on_first_cycle();
        self.ppu.set_model(model);
        self.apu.set_model(model, sample_rate);
    }

    /// One CPU cycle's first two dots and everything else clocked from the CPU; returns the IRQ level, in C#'s order.
    #[inline(always)]
    pub fn tick(&mut self) -> bool {
        self.ppu.step(DOTS_PER_CPU_CYCLE - 1, &mut self.board);
        if *self.long_cycles {
            self.long_cycle_dot();
        }
        self.apu.step(1);
        if *self.mapper_clocks_on_cpu {
            self.board.mapper.on_cpu_cycle();
        }
        if *self.strobe_latch != *self.strobe_out && !self.apu.is_get_cycle() {
            *self.strobe_out = *self.strobe_latch;
            self.controller1.set_strobe(*self.strobe_out);
            self.controller2.set_strobe(*self.strobe_out);
        }
        self.irq_level()
    }

    /// The fourth dot of every fifth cycle, before the access as NES_MiSTer places it (Moon_PAL.md §4.1).
    #[inline(always)]
    fn long_cycle_dot(&mut self) {
        *self.dot_phase += 1;
        if *self.dot_phase == 5 {
            *self.dot_phase = 0;
            self.ppu.step(1, &mut self.board);
        }
    }

    /// `EndCycle`: the cycle's third dot after its access; returns /NMI's level.
    #[inline(always)]
    pub fn end_cycle(&mut self) -> bool {
        self.ppu.step(1, &mut self.board);
        self.ppu.nmi_output()
    }

    /// Observed variant of `tick` that steps PPU dot-by-dot when raster halt or PPU CDL is armed.
    #[inline(always)]
    pub fn tick_observed(&mut self) -> bool {
        if !self.debug.needs_ppu_observed() {
            return self.tick();
        }
        self.ppu.step_observed(DOTS_PER_CPU_CYCLE - 1, &mut self.board, &mut self.debug);
        if *self.long_cycles {
            *self.dot_phase += 1;
            if *self.dot_phase == 5 {
                *self.dot_phase = 0;
                self.ppu.step_observed(1, &mut self.board, &mut self.debug);
            }
        }
        self.apu.step(1);
        if *self.mapper_clocks_on_cpu {
            self.board.mapper.on_cpu_cycle();
        }
        if *self.strobe_latch != *self.strobe_out && !self.apu.is_get_cycle() {
            *self.strobe_out = *self.strobe_latch;
            self.controller1.set_strobe(*self.strobe_out);
            self.controller2.set_strobe(*self.strobe_out);
        }
        self.irq_level()
    }

    /// Observed variant of `end_cycle` that steps PPU dot-by-dot when raster halt or PPU CDL is armed.
    #[inline(always)]
    pub fn end_cycle_observed(&mut self) -> bool {
        if !self.debug.needs_ppu_observed() {
            return self.end_cycle();
        }
        self.ppu.step_observed(1, &mut self.board, &mut self.debug);
        self.ppu.nmi_output()
    }

    /// Side-effect-free read for read-ahead breakpoints and trace instruction capture.
    pub fn peek(&self, address: u16) -> u8 {
        if address < 0x2000 {
            self.ram[(address & 0x07FF) as usize]
        } else if address < 0x4000 {
            let p = &*self.ppu;
            match address & 0x07 {
                2 => (p.status & 0xE0) | (p.open_bus & 0x1F),
                4 => p.oam[p.oam_address as usize],
                7 => {
                    let vram = p.v & 0x3FFF;
                    if vram >= 0x3F00 {
                        let raw = p.palette_ram[crate::ppu::palette_offset(vram)];
                        let pal = if p.grayscale() { raw & 0x30 } else { raw };
                        (p.open_bus & 0xC0) | (pal & 0x3F)
                    } else {
                        p.read_buffer
                    }
                }
                _ => p.open_bus,
            }
        } else if address == 0x4015 {
            let a = &*self.apu;
            let mut value = 0u8;
            if a.pulse1.length_counter > 0 { value |= 0x01; }
            if a.pulse2.length_counter > 0 { value |= 0x02; }
            if a.triangle.length_counter > 0 { value |= 0x04; }
            if a.noise.length_counter > 0 { value |= 0x08; }
            if a.dmc.active() { value |= 0x10; }
            if *a.frame_irq_readable { value |= 0x40; }
            if a.dmc.irq_pending { value |= 0x80; }
            value | (*self.internal_bus & 0x20)
        } else if address < 0x6000 {
            self.open_bus
        } else if let Some((space, offset)) = self.board.mapper.prg_space_offset(&self.board.cart, address) {
            let value = if space == SPACE_PRG_ROM {
                self.board.cart.prg_rom[offset]
            } else {
                self.board.cart.prg_ram[offset]
            };
            match &*self.rom_patches {
                Some(table) => match table.get(&address) {
                    Some(entries) if entries[value as usize] != 0 => entries[value as usize] as u8,
                    _ => value,
                },
                None => value,
            }
        } else {
            0
        }
    }

    /// Resolves a CPU address into a CDL-tracked physical `(space, offset)` if applicable.
    #[inline(always)]
    pub fn cdl_cpu_target(&self, address: u16) -> Option<(u32, usize)> {
        if address < 0x2000 {
            Some((SPACE_RAM, (address & 0x07FF) as usize))
        } else if address >= 0x4020 {
            self.board.mapper.prg_space_offset(&self.board.cart, address)
        } else {
            None
        }
    }

    /// Resolves a CPU address into a physical `(space, offset)` for read watches and read breakpoints.
    #[inline(always)]
    pub fn read_space_offset(&self, address: u16) -> Option<(u32, u32)> {
        match address {
            0x0000..=0x1FFF => Some((SPACE_RAM, (address & 0x07FF) as u32)),
            0x2000..=0x3FFF => Some((SPACE_PPU_REGISTERS, (address & 0x07) as u32)),
            0x4000..=0x401F => Some((SPACE_APU_REGISTERS, (address - 0x4000) as u32)),
            0x4020..=0xFFFF => self.board.mapper.prg_space_offset(&self.board.cart, address).map(|(s, o)| (s, o as u32)),
        }
    }

    /// Observed CPU bus read: emits `PPU_READ` events and `$2007` VRAM/CHR/CIRAM `DATA_READ` CDL bits.
    #[inline(always)]
    pub fn read_observed(&mut self, address: u16) -> u8 {
        if !(0x2000..0x4000).contains(&address) || (self.debug.event_categories == 0 && !self.debug.cdl_ppu_armed) {
            return self.read(address);
        }
        let reg = address & 0x07;
        let vram_addr = self.ppu.v & 0x3FFF;
        let value = self.read(address);
        if reg == 7 && self.debug.cdl_ppu_armed && vram_addr < 0x3F00 {
            if vram_addr < 0x2000 {
                if let Some(off) = self.board.mapper.chr_space_offset(&self.board.cart, vram_addr) {
                    self.debug.mark_cdl(SPACE_CHR, off, cdl::DATA_READ as u8);
                }
            } else if self.board.mapper.supplies_nametables() {
                if let Some(off) = self.board.mapper.nametable_chr_offset(&self.board.cart, vram_addr) {
                    self.debug.mark_cdl(SPACE_CHR, off, cdl::DATA_READ as u8);
                }
            } else {
                let off = self.ppu.nametable_offset(vram_addr, &self.board);
                self.debug.mark_cdl(SPACE_CIRAM, off, cdl::DATA_READ as u8);
            }
        }
        if self.debug.event_categories & hw_event::PPU_READ != 0 {
            let (sl, dot, pc) = (self.ppu.scanline, self.ppu.cycle, self.debug.current_pc as u32);
            self.debug.push_event(hw_event::PPU_READ, sl, dot, (0x2000 | reg) as u32, value as u32, pc, 0, 0xFF, 1, 0);
        }
        value
    }

    #[inline(always)]
    pub fn irq_level(&self) -> bool {
        self.apu.irq_asserted() || self.board.mapper.irq_pending()
    }

    /// `MemoryBus.Read`.
    #[inline(always)]
    pub fn read(&mut self, address: u16) -> u8 {
        let value = if address < 0x2000 {
            self.ram[(address & 0x07FF) as usize]
        } else if address < 0x4000 {
            self.ppu.read_register((address & 0x07) as i32, &mut self.board)
        } else if address == 0x4015 {
            let status = self.apu.read_status() | (*self.internal_bus & 0x20);
            *self.internal_bus = status;
            return status;
        } else if address == 0x4016 {
            let clock = !self.held_read(address);
            (self.open_bus & 0xE0) | self.controller1.read(clock)
        } else if address == 0x4017 {
            let clock = !self.held_read(address);
            (self.open_bus & 0xE0) | self.controller2.read(clock)
        } else if address < 0x6000 {
            self.open_bus
        } else {
            let value = self.board.mapper.read_prg(&self.board.cart, address);
            match &*self.rom_patches {
                Some(table) => match table.get(&address) {
                    Some(entries) if entries[value as usize] != 0 => entries[value as usize] as u8,
                    _ => value,
                },
                None => value,
            }
        };
        self.open_bus = value;
        *self.internal_bus = value;
        value
    }

    /// `HeldRead`: a pad clocks once for reads of it on consecutive cycles.
    fn held_read(&mut self, address: u16) -> bool {
        let cycle = *self.cpu_cycles;
        let held = address == *self.last_read_address && cycle == self.last_read_cycle.wrapping_add(1);
        *self.last_read_address = address;
        *self.last_read_cycle = cycle;
        held
    }

    /// `DmaPending`.
    #[inline(always)]
    pub fn dma_pending(&self) -> bool {
        *self.oam_dma_pending || self.apu.dmc.dma_requested()
    }

    /// `DmaRead`: the 2A03's registers answer only while the halted CPU's address is in $4000-$401F, chosen by this address's low five bits.
    pub fn dma_read(&mut self, address: u16, halted: u16, for_oam: bool) -> u8 {
        let undriven = (0x4000..0x6000).contains(&address);
        let internal_before = *self.internal_bus;
        let value = if undriven { self.open_bus } else { self.read(address) };
        if !(0x4000..0x4020).contains(&halted) {
            if undriven {
                *self.internal_bus = value;
            }
            return value;
        }
        let register = 0x4000 | (address & 0x1F);
        if register == 0x4015 {
            let status = self.apu.read_status() | (internal_before & 0x20);
            *self.internal_bus = status;
            if undriven {
                self.open_bus = status;
            }
            return if undriven || for_oam { status } else { value };
        }
        if register == 0x4016 || register == 0x4017 {
            let clock = !self.held_read(register);
            let bit = if register == 0x4016 { self.controller1.read(clock) } else { self.controller2.read(clock) };
            let merged = (value & 0xE0) | bit;
            self.open_bus = merged;
            *self.internal_bus = merged;
            return if for_oam && !undriven { value } else { merged };
        }
        if undriven {
            *self.internal_bus = value;
        }
        value
    }

    pub fn forget_last_read(&mut self) {
        *self.last_read_cycle = -2;
    }

    /// `MemoryBus.Write`; `cpu_cycles` is what C# stamps from `Cpu.Cycles`. Returns the IRQ level when an OAM DMA set it.
    #[inline(always)]
    pub fn write(&mut self, address: u16, data: u8, cpu_cycles: i64) -> Option<bool> {
        self.write_unobserved(address, data, cpu_cycles)
    }

    /// A store the debugger hears, as C#'s bus reports one to its write observer.
    pub fn write_reported(&mut self, address: u16, data: u8, cpu_cycles: i64) -> Option<bool> {
        let irq = self.write_unobserved(address, data, cpu_cycles);
        self.report_write(address, data);
        irq
    }

    /// Observed CPU store: handles write hooks, trace memory capture, CDL writes, and hardware events.
    pub fn write_observed(&mut self, address: u16, data: u8, cpu_cycles: i64) -> Option<bool> {
        let any_v120 = self.debug.event_categories != 0 || self.debug.trace_armed || self.debug.cdl_cpu_armed || self.debug.cdl_ppu_armed;
        if !any_v120 {
            return if self.hooks.writes { self.write_reported(address, data, cpu_cycles) } else { self.write_unobserved(address, data, cpu_cycles) };
        }
        let is_ppu = (0x2000..0x4000).contains(&address);
        let reg = address & 0x07;
        let latch_second = is_ppu && (reg == 5 || reg == 6) && self.ppu.write_toggle;
        let oam_addr = self.ppu.oam_address;
        let vram_addr = self.ppu.v & 0x3FFF;
        let (sl, dot) = (self.ppu.scanline, self.ppu.cycle);
        let irq = self.write_unobserved(address, data, cpu_cycles);
        if self.hooks.writes {
            self.report_write(address, data);
        }
        if self.debug.trace_armed && (self.debug.trace_flags & trace_cfg::MEMORY != 0) {
            self.debug.step_trace.flags |= trace_rec::MEM_WRITE;
            self.debug.step_trace.mem_addr = address as u64;
            self.debug.step_trace.mem_value = data as u64;
            self.debug.step_trace.mem_space = SPACE_CPU_BUS as u8;
        }
        if self.debug.cdl_cpu_armed {
            if address < 0x2000 {
                self.debug.mark_cdl(SPACE_RAM, (address & 0x07FF) as usize, cdl::DATA_WRITE as u8);
            } else if (0x4020..0x8000).contains(&address) {
                if let Some((SPACE_PRG_RAM, off)) = self.board.mapper.prg_space_offset(&self.board.cart, address) {
                    self.debug.mark_cdl(SPACE_PRG_RAM, off, cdl::DATA_WRITE as u8);
                }
            }
        }
        if is_ppu && reg == 7 && self.debug.cdl_ppu_armed {
            if vram_addr < 0x2000 && *self.board.cart.chr_is_ram {
                if let Some(off) = self.board.mapper.chr_space_offset(&self.board.cart, vram_addr) {
                    self.debug.mark_cdl(SPACE_CHR, off, cdl::DATA_WRITE as u8);
                }
            } else if (0x2000..0x3F00).contains(&vram_addr) && !self.board.mapper.supplies_nametables() {
                let off = self.ppu.nametable_offset(vram_addr, &self.board);
                self.debug.mark_cdl(SPACE_CIRAM, off, cdl::DATA_WRITE as u8);
            }
        }
        if self.debug.event_categories != 0 {
            let pc = self.debug.current_pc as u32;
            if is_ppu {
                let flags = if latch_second { hw_event_flag::LATCH_SECOND as u8 } else { 0 };
                self.debug.push_event(hw_event::PPU_WRITE, sl, dot, (0x2000 | reg) as u32, data as u32, pc, 0, 0xFF, 1, flags);
                if reg == 4 {
                    self.debug.push_event(hw_event::OAM_WRITE, sl, dot, oam_addr as u32, data as u32, pc, 0, 0xFF, 1, 0);
                } else if reg == 7 {
                    let cat = if vram_addr >= 0x3F00 { hw_event::PALETTE_WRITE } else { hw_event::VRAM_WRITE };
                    self.debug.push_event(cat, sl, dot, vram_addr as u32, data as u32, pc, 0, 0xFF, 1, 0);
                }
            } else if address == OAM_DMA_REGISTER {
                self.debug.push_event(hw_event::DMA, sl, dot, address as u32, data as u32, pc, 0, 0, 1, 0);
            } else if (0x4000..=0x4013).contains(&address) || address == 0x4015 || address == 0x4017 {
                self.debug.push_event(hw_event::APU, sl, dot, address as u32, data as u32, pc, 0, 0xFF, 1, 0);
            } else if address >= 0x8000 {
                self.debug.push_event(hw_event::MAPPER, sl, dot, address as u32, data as u32, pc, 0, 0xFF, 1, 0);
            }
        }
        irq
    }

    /// `WriteObserver.OnWrite` as C#'s `MemoryBus.Write` calls it, after the store; `$4014` and `$4016` are not reported.
    #[cold]
    #[inline(never)]
    fn report_write(&mut self, address: u16, data: u8) {
        let (space, offset) = match address {
            0x0000..=0x1FFF => (SPACE_RAM, address & 0x07FF),
            0x2000..=0x3FFF => (SPACE_PPU_REGISTERS, address & 0x07),
            OAM_DMA_REGISTER | 0x4016 => return,
            0x4000..=0x401F => (SPACE_APU_REGISTERS, address - 0x4000),
            0x4020..=0x7FFF => (SPACE_PRG_RAM, address & 0x1FFF),
            _ => return,
        };
        self.hooks.note_write(space, offset as u32, data, 0);
    }

    #[inline(always)]
    fn write_unobserved(&mut self, address: u16, data: u8, cpu_cycles: i64) -> Option<bool> {
        self.open_bus = data;
        *self.internal_bus = data;
        if address < 0x2000 {
            self.ram[(address & 0x07FF) as usize] = data;
            return None;
        }
        if address < 0x4000 {
            self.ppu.write_register((address & 0x07) as i32, data, &mut self.board);
            return None;
        }
        if address == OAM_DMA_REGISTER {
            *self.oam_dma_page = data;
            *self.oam_dma_pending = true;
            return None;
        }
        if address == 0x4016 {
            *self.strobe_latch = (data & 0x01) != 0;
            return None;
        }
        if address < 0x4020 {
            self.apu.write_register(address, data);
            return None;
        }
        let board = &mut *self.board;
        board.cart.cpu_cycle = cpu_cycles;
        board.mapper.write_prg(&mut board.cart, address, data);
        None
    }

    #[inline(always)]
    pub fn take_pending_dma_cycles(&mut self) -> i32 {
        std::mem::take(&mut self.pending_dma_cycles)
    }

    #[inline(always)]
    pub fn take_stolen_cycles(&mut self) -> i32 {
        std::mem::take(&mut self.stolen_cycles)
    }

    pub fn reset(&mut self) {
        self.ram.fill(0);
        self.soft_reset();
    }

    /// The RESET line leaves work RAM alone - see Moon_Core.md §6.
    pub fn soft_reset(&mut self) {
        self.pending_dma_cycles = 0;
        *self.oam_dma_pending = false;
        *self.last_read_cycle = -2;
        *self.internal_bus = 0;
        *self.strobe_latch = false;
        *self.strobe_out = false;
        self.open_bus = 0;
        self.controller1.reset();
        self.controller2.reset();
    }

    pub fn write_state(&self, w: &mut StateWriter) {
        w.u8("OpenBus", self.open_bus);
        w.i32("PendingDmaCycles", self.pending_dma_cycles);
        w.bytes("Ram", &self.ram);
        w.i32("StolenCycles", self.stolen_cycles);
    }

    pub fn read_state(&mut self, r: &mut StateReader) -> StateResult {
        self.open_bus = r.u8()?; // OpenBus
        self.pending_dma_cycles = r.i32()?; // PendingDmaCycles
        r.bytes(&mut self.ram)?; // Ram
        self.stolen_cycles = r.i32()?; // StolenCycles
        Ok(())
    }
}

/// The bus as the CPU drives it. The plain frame's view is `Plain`, in which the hooks' seams are empty and compile away;
/// the observed frame's is `Observed`, which notes stores, loads, calls, returns, trace, events, and CDL.
pub trait CpuBus: std::ops::DerefMut<Target = MemoryBus> {
    fn bus_read(&mut self, address: u16) -> u8;
    fn tick_cycle(&mut self) -> bool;
    fn end_bus_cycle(&mut self) -> bool;
    fn store(&mut self, address: u16, data: u8, cpu_cycles: i64) -> Option<bool>;
    #[inline(always)]
    fn note_data_read(&mut self, _address: u16, _value: u8) {}
    #[inline(always)]
    fn note_branch(&mut self, _target: u16) {}
    #[inline(always)]
    fn note_call(&mut self, _source: u16, _target: u16, _kind: u32) {}
    #[inline(always)]
    fn note_return(&mut self) {}
    #[inline(always)]
    fn note_oam_dma_read(&mut self, _address: u16, _value: u8) {}
    #[inline(always)]
    fn note_dmc_dma(&mut self, _address: u16, _value: u8) {}
}

pub struct Plain<'a>(pub &'a mut MemoryBus);
pub struct Observed<'a>(pub &'a mut MemoryBus);

impl std::ops::Deref for Plain<'_> {
    type Target = MemoryBus;
    #[inline(always)]
    fn deref(&self) -> &MemoryBus {
        self.0
    }
}

impl std::ops::DerefMut for Plain<'_> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut MemoryBus {
        self.0
    }
}

impl CpuBus for Plain<'_> {
    #[inline(always)]
    fn bus_read(&mut self, address: u16) -> u8 {
        self.0.read(address)
    }

    #[inline(always)]
    fn tick_cycle(&mut self) -> bool {
        self.0.tick()
    }

    #[inline(always)]
    fn end_bus_cycle(&mut self) -> bool {
        self.0.end_cycle()
    }

    #[inline(always)]
    fn store(&mut self, address: u16, data: u8, cpu_cycles: i64) -> Option<bool> {
        self.0.write_unobserved(address, data, cpu_cycles)
    }
}

impl std::ops::Deref for Observed<'_> {
    type Target = MemoryBus;
    #[inline(always)]
    fn deref(&self) -> &MemoryBus {
        self.0
    }
}

impl std::ops::DerefMut for Observed<'_> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut MemoryBus {
        self.0
    }
}

impl CpuBus for Observed<'_> {
    #[inline(always)]
    fn bus_read(&mut self, address: u16) -> u8 {
        self.0.read_observed(address)
    }

    #[inline(always)]
    fn tick_cycle(&mut self) -> bool {
        self.0.tick_observed()
    }

    #[inline(always)]
    fn end_bus_cycle(&mut self) -> bool {
        self.0.end_cycle_observed()
    }

    #[inline(always)]
    fn store(&mut self, address: u16, data: u8, cpu_cycles: i64) -> Option<bool> {
        self.0.write_observed(address, data, cpu_cycles)
    }

    #[inline(always)]
    fn note_data_read(&mut self, address: u16, value: u8) {
        if self.0.hooks.reads && !self.0.hooks.read_watch_ranges.is_empty() {
            let pc = self.0.debug.current_pc as u32;
            if let Some((space, offset)) = self.0.read_space_offset(address) {
                self.0.hooks.note_read(space, offset, value, pc);
            }
            self.0.hooks.note_read(SPACE_CPU_BUS, address as u32, value, pc);
        }
        if self.0.debug.trace_armed && (self.0.debug.trace_flags & trace_cfg::MEMORY != 0) {
            self.0.debug.step_trace.flags |= trace_rec::MEM_READ;
            self.0.debug.step_trace.mem_addr = address as u64;
            self.0.debug.step_trace.mem_value = value as u64;
            self.0.debug.step_trace.mem_space = SPACE_CPU_BUS as u8;
        }
        if self.0.debug.cdl_cpu_armed {
            if let Some((space, off)) = self.0.cdl_cpu_target(address) {
                self.0.debug.mark_cdl(space, off, cdl::DATA_READ as u8);
            }
        }
    }

    #[inline(always)]
    fn note_branch(&mut self, target: u16) {
        if self.0.debug.trace_armed {
            self.0.debug.step_trace.flags |= trace_rec::BRANCH_TAKEN;
        }
        if self.0.debug.cdl_cpu_armed {
            if let Some((space, off)) = self.0.cdl_cpu_target(target) {
                self.0.debug.mark_cdl(space, off, cdl::JUMP_TARGET as u8);
            }
        }
    }

    fn note_call(&mut self, source: u16, target: u16, k: u32) {
        self.0.hooks.note_call(source as u32, target as u32, k);
        if self.0.debug.trace_armed {
            self.0.debug.step_trace.flags |= if k == kind::CALL { trace_rec::CALL } else { trace_rec::INTERRUPT };
        }
        if self.0.debug.event_categories != 0 {
            let (sl, dot) = (self.0.ppu.scanline, self.0.ppu.cycle);
            if k == kind::NMI {
                self.0.debug.push_event(hw_event::NMI, sl, dot, crate::cpu::NMI_VECTOR as u32, target as u32, source as u32, 0, 0xFF, 0, 0);
            } else if k == kind::IRQ {
                self.0.debug.push_event(hw_event::IRQ, sl, dot, crate::cpu::IRQ_VECTOR as u32, target as u32, source as u32, 0, 0xFF, 0, 0);
            }
        }
        if self.0.debug.cdl_cpu_armed {
            if let Some((space, off)) = self.0.cdl_cpu_target(target) {
                self.0.debug.mark_cdl(space, off, cdl::SUB_ENTRY as u8);
            }
        }
    }

    fn note_return(&mut self) {
        self.0.hooks.note_return();
        if self.0.debug.trace_armed {
            self.0.debug.step_trace.flags |= trace_rec::RETURN;
        }
    }

    #[inline(always)]
    fn note_oam_dma_read(&mut self, address: u16, _value: u8) {
        if self.0.debug.cdl_cpu_armed {
            if let Some((space, off)) = self.0.cdl_cpu_target(address) {
                self.0.debug.mark_cdl(space, off, cdl::DATA_READ as u8);
            }
        }
    }

    #[inline(always)]
    fn note_dmc_dma(&mut self, address: u16, value: u8) {
        if self.0.debug.cdl_cpu_armed {
            if let Some((space, off)) = self.0.cdl_cpu_target(address) {
                self.0.debug.mark_cdl(space, off, cdl::PCM_AUDIO as u8);
            }
        }
        if self.0.debug.event_categories & hw_event::DMA != 0 {
            let (sl, dot) = (self.0.ppu.scanline, self.0.ppu.cycle);
            self.0.debug.push_event(hw_event::DMA, sl, dot, address as u32, value as u32, address as u32, 0xFF, 1, 1, 0);
        }
    }
}
