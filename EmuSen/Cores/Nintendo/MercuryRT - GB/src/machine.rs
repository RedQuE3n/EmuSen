//! C#'s `MercuryCore`: the machine, and its state in the C# core's own format. See Mercury_Native.md §3.1.

use crate::Skip;
use crate::cpu::{Cpu, IllegalOpcode};
use crate::debug::{DebugState, Hooks, ObservedBus, StepTrace, TraceRecord, new_hooks, predict_read_addresses, stop, trace_cfg};
use crate::memory::bus::MemoryBus;
use crate::memory::cartridge::{Cartridge, RomError};
use crate::state::{StateError, StateReader, StateResult, StateWriter};

pub const CPU_CLOCK_HZ: i64 = 4_194_304;
pub const CYCLES_PER_FRAME: i64 = 70_224;

/// "MERC" little-endian, then the format version - see EmuSen_Save_States.md §3.
pub const STATE_MAGIC: u32 = 0x4352_454D;
pub const STATE_VERSION: i32 = 11;
/// Version 8 adds the mixer after the walks; earlier versions still load, the mixer kept (Mercury_Native.md §10).
const MIXER_IN_STATE: i32 = 8;
/// The oldest version a load still reads, its retired fields read and dropped (Mercury_Native.md §9.3).
pub const OLDEST_READABLE_VERSION: i32 = 5;
/// The first version to name its console before the walks (Mercury_Model.md §5).
pub const CONSOLE_IN_HEADER: i32 = 7;

/// C#'s `GbModel`: which console a cartridge runs on; Auto follows its header (Mercury_Model.md §1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Model {
    #[default]
    Auto,
    GameBoy,
    GameBoyColor,
}

impl Model {
    /// The C ABI's number, in C#'s enum order; anything else is refused.
    pub fn from_u32(v: u32) -> Option<Model> {
        [Model::Auto, Model::GameBoy, Model::GameBoyColor].get(v as usize).copied()
    }

    /// C#'s `MercuryCore.ConsoleFor`: true for a Game Boy Color.
    pub fn console_for(self, cart: &Cartridge) -> bool {
        match self {
            Model::GameBoy => false,
            Model::GameBoyColor => true,
            Model::Auto => cart.is_cgb(),
        }
    }
}

/// `run_frame_debug`'s flags, emusen-native's `debug::run`: the first step runs unchecked, as the one a halt stopped in front of does.
pub const RUN_UNCHECKED: u32 = emusen_native::debug::run::UNCHECKED;
/// ... and the frame is the one the last call stopped inside, its budget kept, rather than a new call of `RunFrame`.
pub const RUN_CONTINUING: u32 = emusen_native::debug::run::CONTINUE;

#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub total_frames: i64,
    pub cycles_into_frame: i64,
    pub cpu: Cpu,
    pub bus: MemoryBus,
    /// The debugger's tables and logs; in no state, so a load keeps them - see Mercury_Native.md §8.5.
    pub hooks: Skip<Box<Hooks>>,
    /// Host-side v1.20 debug state (trace, HW events, raster halt, CDL, frame timing); never serialized.
    pub debug: Skip<Box<DebugState>>,
}

impl Machine {
    /// `MercuryCore.LoadRom` after the file is read: the board, then the machine on the chosen console.
    pub fn load_rom(image: Vec<u8>, model: Model) -> Result<Machine, RomError> {
        let (cart, mapper) = Cartridge::from_image(image)?;
        let cgb_hardware = model.console_for(&cart);
        Ok(Machine::build(cart, mapper, cgb_hardware, None))
    }

    /// `MercuryCore.Build`: the bus, then both resets, in C#'s order; a rebuild for a state keeps the host's side of the old machine.
    fn build(cart: Cartridge, mapper: crate::memory::mappers::Mapper, cgb_hardware: bool, old: Option<&MemoryBus>) -> Machine {
        let mut bus = MemoryBus::new(cart, mapper, cgb_hardware);
        let mut cpu = Cpu::default();
        bus.reset();
        if *bus.dmg_compat {
            cpu.reset_for_compatibility(crate::ppu::compat::hand_off_checksum(&bus.cart.rom));
        } else {
            cpu.reset(*bus.cgb);
        }
        // C#'s SetSampleRate(44100), divided in doubles, powf giving .NET's Math.Pow to the bit (Mercury_Native.md §9.1, EmuSen_Backend.md §17.2 L5).
        let cycles_per_sample = CPU_CLOCK_HZ as f64 / 44_100.0;
        bus.apu.set_sample_rate(cycles_per_sample, crate::apu::HIGH_PASS_SEED.powf(cycles_per_sample));
        if let Some(old) = old {
            bus.apu.set_sample_rate(old.apu.mixer.cycles_per_sample, old.apu.mixer.charge_factor);
            bus.apu.mixer.channel_muted = old.apu.mixer.channel_muted;
            bus.apu.mixer.samples.set_limit(old.apu.mixer.samples.limit());
            bus.joypad = old.joypad;
            bus.rom_patches = old.rom_patches.clone();
            bus.ppu.skip_rendering = old.ppu.skip_rendering;
        }
        Machine { total_frames: 0, cycles_into_frame: 0, cpu, bus, hooks: Skip(Box::new(new_hooks())), debug: Skip(Box::new(DebugState::new())) }
    }

    /// True while the machine is a Game Boy Color, whatever its cartridge.
    pub fn cgb_hardware(&self) -> bool {
        *self.bus.cgb_hardware
    }

    /// `MercuryCore.RunFrame` without its debugger seams: until the PPU completes a frame, or a budget for an LCD that is off.
    pub fn run_frame(&mut self) -> Result<(), IllegalOpcode> {
        let started = std::time::Instant::now();
        let res = self.run_frame_inner();
        self.debug.last_frame_ns = started.elapsed().as_nanos().min(i64::MAX as u128) as i64;
        res
    }

    fn run_frame_inner(&mut self) -> Result<(), IllegalOpcode> {
        let budget = if self.bus.double_speed { CYCLES_PER_FRAME * 2 } else { CYCLES_PER_FRAME };
        while self.cycles_into_frame < budget {
            let (ie, iflags) = (self.bus.interrupt_enable, self.bus.interrupt_flags);
            let (cycles, serviced) = self.cpu.step(&mut self.bus, ie, iflags)?;
            if serviced >= 0 {
                self.bus.interrupt_flags &= !(1u8 << serviced);
            }
            let stall = self.bus.take_pending_stall();
            if stall > 0 {
                self.bus.tick(stall);
            }
            self.cycles_into_frame += (cycles + stall) as i64;
            if self.bus.ppu.frame_complete {
                self.bus.ppu.frame_complete = false;
                self.cycles_into_frame = 0;
                self.total_frames += 1;
                return Ok(());
            }
        }
        self.cycles_into_frame -= budget;
        self.total_frames += 1;
        Ok(())
    }

    /// `MercuryCore.RunFrame` with its seams: before each step the tables are asked, and a frame that meets one returns the reasons
    /// (`debug::stop`) with the machine at a step boundary; zero is the frame's end. What it records goes to the hooks' logs.
    pub fn run_frame_debug(&mut self, flags: u32) -> Result<u32, IllegalOpcode> {
        let mut detail = 0u64;
        self.run_frame_debug_detail(flags, &mut detail)
    }

    /// Observed frame step returning stop reasons and filling `detail` on raster halts.
    pub fn run_frame_debug_detail(&mut self, flags: u32, detail: &mut u64) -> Result<u32, IllegalOpcode> {
        let started = std::time::Instant::now();
        let res = self.run_frame_debug_inner(flags, detail);
        self.debug.last_frame_ns = started.elapsed().as_nanos().min(i64::MAX as u128) as i64;
        res
    }

    fn run_frame_debug_inner(&mut self, flags: u32, detail: &mut u64) -> Result<u32, IllegalOpcode> {
        let Machine { cpu, bus, hooks, debug, cycles_into_frame, total_frames } = self;
        let hooks: &mut Hooks = hooks;
        let debug: &mut DebugState = debug;
        if flags & RUN_CONTINUING == 0 {
            hooks.budget = if bus.double_speed { CYCLES_PER_FRAME * 2 } else { CYCLES_PER_FRAME };
        }
        let budget = hooks.budget;
        let mut unchecked = flags & RUN_UNCHECKED != 0;
        while *cycles_into_frame < budget {
            let (ie, iflags) = (bus.interrupt_enable, bus.interrupt_flags);
            let pending = (ie & iflags & 0x1F) != 0;
            if !unchecked {
                let mut why = hooks.stop_before(cpu.pc as u32);
                if debug.trace_mask & 1 != 0 && debug.trace_queue.len() >= hooks.capacity {
                    why |= stop::RING;
                }
                if debug.raster_pending {
                    debug.raster_pending = false;
                    why |= debug.raster_stop_bits();
                }
                if hooks.reads && !hooks.read_break_ranges.is_empty() && !(cpu.halted && !pending) && !(cpu.ime && pending) {
                    let (addrs, count) = predict_read_addresses(cpu, bus);
                    for &addr in &addrs[..count] {
                        if let Some((space, offset)) = bus.reported_read_space(addr)
                            && hooks.note_read_ahead(space, offset, bus.peek(addr), cpu.pc as u32)
                        {
                            why |= stop::READ;
                        }
                    }
                }
                if why != stop::FRAME {
                    if why & (stop::SCANLINE | stop::DOT) != 0 && why & (stop::DATA | stop::INTERRUPT | stop::READ) == 0 {
                        *detail = ((bus.ppu.ly as u32 as u64) << 32) | (bus.ppu.dot as u32 as u64);
                    }
                    return Ok(why);
                }
            } else {
                debug.raster_pending = false;
            }
            unchecked = false;

            let will_trace = debug.trace_mask & 1 != 0 && !(cpu.halted && !pending);
            let pre_cycle = cpu.cycles as u64;
            let pre_pc = cpu.pc;
            let pre_ly = bus.ppu.ly as i32;
            let pre_dot = bus.ppu.dot;
            let (reg_count, reg_indices, regs) = if will_trace && debug.trace_flags & trace_cfg::REGISTERS != 0 {
                (
                    7u8,
                    [0, 1, 2, 3, 4, 5, 6, 0],
                    [cpu.a as u64, cpu.f as u64, cpu.bc() as u64, cpu.de() as u64, cpu.hl() as u64, cpu.sp as u64, cpu.pc as u64, 0],
                )
            } else {
                (0u8, [0u8; 8], [0u64; 8])
            };
            let mut step_trace = StepTrace::new(will_trace, debug.trace_flags & trace_cfg::MEMORY != 0);

            hooks.record(cpu.pc as u32);
            let write_mark = hooks.writes_log.len();
            let read_mark = hooks.reads_log.len();
            let stepped = cpu.step(&mut ObservedBus { bus, hooks, debug, trace: &mut step_trace, insn_pc: pre_pc }, ie, iflags);
            hooks.stamp(write_mark, cpu.last_instruction_pc as u32);
            for r in &mut hooks.reads_log[read_mark..] {
                r.pc = cpu.last_instruction_pc as u32;
            }
            let (cycles, serviced) = stepped?;
            if serviced >= 0 {
                bus.interrupt_flags &= !(1u8 << serviced);
            }
            if will_trace {
                debug.trace_queue.push_back(TraceRecord {
                    size: std::mem::size_of::<TraceRecord>() as u32,
                    flags: step_trace.flags,
                    cycle: pre_cycle,
                    pc: pre_pc as u64,
                    mem_addr: step_trace.mem_addr,
                    mem_value: step_trace.mem_value,
                    scanline: pre_ly,
                    dot: pre_dot,
                    disasm_flags: 0,
                    processor: 0,
                    insn_len: step_trace.insn_len,
                    reg_count,
                    mem_space: step_trace.mem_space,
                    insn_bytes: step_trace.insn_bytes,
                    reg_indices,
                    regs,
                });
            }
            let stall = bus.take_pending_stall();
            if stall > 0 {
                if debug.needs_tick_observed() {
                    bus.tick_observed(stall, debug);
                } else {
                    bus.tick(stall);
                }
            }
            *cycles_into_frame += (cycles + stall) as i64;
            if bus.ppu.frame_complete {
                bus.ppu.frame_complete = false;
                *cycles_into_frame = 0;
                *total_frames += 1;
                debug.swap_frame_events();
                return Ok(stop::FRAME);
            }
        }
        *cycles_into_frame -= budget;
        *total_frames += 1;
        debug.swap_frame_events();
        Ok(stop::FRAME)
    }

    /// `MercuryCore.ReadSpace` by number: ROM, VRAM, CARTRAM, WRAM, OAM, HRAM, CPUBUS through the real decode, then the two halves of palette RAM.
    pub fn read_space(&mut self, space: u32, address: i32) -> u8 {
        let bus = &mut self.bus;
        match space {
            0 => usize::try_from(address).ok().and_then(|a| bus.cart.rom.get(a)).copied().unwrap_or(0xFF),
            1 => bus.vram[wrap(address, bus.vram.len())],
            2 => {
                if bus.cart.ram.is_empty() {
                    0xFF
                } else {
                    bus.cart.ram[wrap(address, bus.cart.ram.len())]
                }
            }
            3 => bus.wram[wrap(address, bus.wram.len())],
            4 => bus.oam[wrap(address, bus.oam.len())],
            5 => bus.high_ram[wrap(address, bus.high_ram.len())],
            6 => bus.read((address & 0xFFFF) as u16),
            7 => bus.ppu.bg_palette_ram[wrap(address, bus.ppu.bg_palette_ram.len())],
            8 => bus.ppu.obj_palette_ram[wrap(address, bus.ppu.obj_palette_ram.len())],
            _ => 0,
        }
    }

    /// `MercuryCore.WriteSpace`: ROM is the cartridge mask, and a debug write must not corrupt the image.
    pub fn write_space(&mut self, space: u32, address: i32, value: u8) {
        let bus = &mut self.bus;
        match space {
            1 => {
                let i = wrap(address, bus.vram.len());
                bus.vram[i] = value;
            }
            2 => {
                if !bus.cart.ram.is_empty() {
                    let i = wrap(address, bus.cart.ram.len());
                    bus.cart.ram[i] = value;
                }
            }
            3 => {
                let i = wrap(address, bus.wram.len());
                bus.wram[i] = value;
            }
            4 => bus.oam[wrap(address, 0xA0)] = value,
            5 => bus.high_ram[wrap(address, 0x7F)] = value,
            // C#'s CPUBUS write is `Bus.Write`, which its observer hears whoever calls it: a cheat's poke, the debugger's.
            6 => {
                let address = (address & 0xFFFF) as u16;
                let reported = if self.hooks.writes { bus.reported_space(address) } else { None };
                bus.write(address, value);
                if let Some((space, offset)) = reported {
                    self.hooks.note_write(space, offset, value, self.cpu.last_instruction_pc as u32);
                }
            }
            _ => {}
        }
    }

    pub fn space_size(&self, space: u32) -> usize {
        match space {
            0 => self.bus.cart.rom.len(),
            1 => self.bus.vram.len(),
            2 => self.bus.cart.ram.len(),
            3 => self.bus.wram.len(),
            4 => 0xA0,
            5 => 0x7F,
            6 => 0x10000,
            7 | 8 => crate::ppu::PALETTE_RAM_SIZE,
            _ => 0,
        }
    }

    /// `MercuryCore.SaveState`: the header, then the cartridge, its board, the CPU and the bus, each walked as C# walks it.
    pub fn write_state(&self, w: &mut StateWriter) {
        w.u32("Magic", STATE_MAGIC);
        w.i32("Version", STATE_VERSION);
        w.bool("Console", *self.bus.cgb_hardware);
        w.i64("TotalFrames", self.total_frames);
        w.i64("_cyclesIntoFrame", self.cycles_into_frame);
        w.group("Cart", |w| self.bus.cart.write_state(w));
        w.group("Mapper", |w| self.bus.mapper.write_state(w));
        w.group("Cpu", |w| crate::state::State::write_state(&self.cpu, w));
        w.group("Bus", |w| self.bus.write_state(w));
        w.group("Bus.Apu", |w| self.bus.apu.mixer.write_state(w));
        w.group("Bus", |w| self.bus.write_tail(w));
    }

    fn read_state(&mut self, r: &mut StateReader, version: i32) -> StateResult {
        r.set_version(version);
        // Older states were made on the console the header chose; a state from the other console rebuilds the machine as that one.
        let cgb_hardware = if version >= CONSOLE_IN_HEADER { r.bool()? } else { self.bus.cart.is_cgb() };
        if cgb_hardware != *self.bus.cgb_hardware {
            let (cart, mapper) = Cartridge::from_image(self.bus.cart.rom.to_vec()).expect("an image a machine was built from builds again");
            let mut rebuilt = Machine::build(cart, mapper, cgb_hardware, Some(&self.bus));
            std::mem::swap(&mut rebuilt.hooks, &mut self.hooks);
            std::mem::swap(&mut rebuilt.debug, &mut self.debug);
            let sizes = [rebuilt.bus.cart.rom.len(), rebuilt.bus.vram.len(), rebuilt.bus.cart.ram.len(), rebuilt.bus.wram.len(), 0x7F];
            rebuilt.debug.sync_cdl_sizes(sizes);
            *self = rebuilt;
        }
        self.debug.raster_pending = false;
        self.total_frames = r.i64()?; // TotalFrames
        self.cycles_into_frame = r.i64()?; // _cyclesIntoFrame
        if !(0..=CYCLES_PER_FRAME * 2).contains(&self.cycles_into_frame) {
            return Err(StateError::Corrupt);
        }
        self.bus.cart.read_state(r)?;
        self.bus.mapper.read_state(r, &mut self.bus.cart)?;
        crate::state::State::read_state(&mut self.cpu, r)?;
        self.bus.read_state(r)?;
        // Before version 8 the mixer was not in the state: it keeps what it held, as it did then.
        if version >= MIXER_IN_STATE {
            self.bus.apu.mixer.read_state(r)?;
        }
        // Fields an older version lacks start clear: no DMA start pending, no subtraction made.
        self.bus.read_tail(r, version)?;
        *self.bus.cpu_halted = self.cpu.halted;
        Ok(())
    }
}

/// C#'s `((address % size) + size) % size`, zero for an empty space.
fn wrap(address: i32, size: usize) -> usize {
    if size == 0 { 0 } else { address.rem_euclid(size as i32) as usize }
}


impl emusen_native::ffi::StateMachine for Machine {
    type Error = StateError;
    /// A state made on the other console changes machine info's system, which the v1 host is told (EmuSen_CoreAPI.md §6.19, §26); a failed load changes nothing.
    fn load_state(&mut self, data: &[u8]) -> StateResult {
        let console = self.cgb_hardware();
        let r = emusen_native::shell::load_state_into(self, data, STATE_MAGIC, |v| (OLDEST_READABLE_VERSION..=STATE_VERSION).contains(&v), Machine::read_state);
        if self.cgb_hardware() != console {
            emusen_native::core::emit(emusen_native::core::event::MACHINE_INFO, 0, 0);
        }
        r
    }
    emusen_native::state_write_methods!(write_state);
}

#[cfg(test)]
mod tests {
    use super::*;
    use emusen_native::ffi::{StateMachine, Status};
    use crate::memory::cartridge::{HEADER_CHECKSUM_ADDRESS, header_checksum};

    fn rom(kind: u8, ram_code: u8, cgb: u8) -> Vec<u8> {
        let mut rom = vec![0u8; 0x8000];
        rom[0x0143] = cgb;
        rom[0x0147] = kind;
        rom[0x0149] = ram_code;
        rom[HEADER_CHECKSUM_ADDRESS] = header_checksum(&rom);
        rom
    }

    fn save(m: &Machine) -> Vec<u8> {
        let mut out = vec![0u8; m.state_size()];
        assert_eq!(m.save_state(&mut out), Ok(out.len()));
        out
    }

    #[test]
    fn a_state_round_trips_through_every_board() {
        for (kind, ram, cgb) in [(0x00, 0, 0), (0x03, 2, 0), (0x06, 0, 0xC0), (0x10, 3, 0x80), (0x1E, 4, 0)] {
            let mut m = Machine::load_rom(rom(kind, ram, cgb), Model::Auto).unwrap();
            m.bus.cart.ram.iter_mut().enumerate().for_each(|(i, b)| *b = i as u8);
            m.bus.ppu.scx = 7;
            let state = save(&m);
            let mut back = Machine::load_rom(rom(kind, ram, cgb), Model::Auto).unwrap();
            back.load_state(&state).unwrap();
            assert_eq!(save(&back), state);
        }
    }

    fn offset_of(layout: &str, path: &str) -> usize {
        let line = layout.lines().find(|l| l.ends_with(&format!(" {path}"))).unwrap_or_else(|| panic!("{path} not in {layout}"));
        line.split(' ').next().unwrap().parse().unwrap()
    }

    /// A version-5 state as C# wrote it, from this machine's current one: the path after each RAM, two more copies, each with its own fill, and no mixer.
    fn version_5(m: &Machine, path: &str, fills: [u8; 3]) -> Vec<u8> {
        let (v6, layout) = (save(m), m.layout());
        let copy = |fill: u8, class: bool| {
            let mut bytes = if class { vec![1u8] } else { vec![] };
            bytes.extend(std::iter::repeat_n(fill, m.bus.cart.ram.len()));
            bytes.push(path.len() as u8);
            bytes.extend(path.as_bytes());
            bytes
        };
        let (cart_ram, mapper_at, bus_at) = (offset_of(&layout, "Cart.Ram"), offset_of(&layout, "Mapper._ramEnabled"), offset_of(&layout, "Bus._divCounter"));
        let console = offset_of(&layout, "Console");
        let mut v5 = [&v6[..console], &v6[console + 1..cart_ram]].concat();
        v5[4] = 5;
        v5.extend(copy(fills[0], false));
        v5.extend(&v6[cart_ram + m.bus.cart.ram.len()..mapper_at]);
        v5.extend(copy(fills[1], true));
        v5.extend(&v6[mapper_at..bus_at]);
        v5.extend(copy(fills[2], true));
        v5.extend(&v6[bus_at..offset_of(&layout, "Bus.Apu._cycleFraction")]);
        v5
    }

    #[test]
    fn version_6_writes_the_cartridge_once_and_version_5s_three_copies_read_with_the_last_standing() {
        let mut m = Machine::load_rom(rom(0x03, 2, 0), Model::Auto).unwrap();
        m.bus.ppu.scx = 9;
        let layout = m.layout();
        assert_eq!(layout.lines().filter(|l| l.contains("Ram") && l.contains("u8[8192]")).count(), 1, "{layout}");
        assert!(!layout.contains("_savePath") && !layout.contains("_cart"), "{layout}");

        let v5 = version_5(&m, "/tmp/π/x.srm", [0x11, 0x22, 0xAB]);
        let mut back = Machine::load_rom(rom(0x03, 2, 0), Model::Auto).unwrap();
        back.load_state(&v5).unwrap();
        assert!(back.bus.cart.ram.iter().all(|&b| b == 0xAB));
        assert_eq!(back.bus.ppu.scx, 9);
        m.bus.cart.ram.fill(0xAB);
        assert_eq!(save(&back), save(&m));

        let before = back.clone();
        assert_eq!(back.load_state(&v5[..v5.len() - 1]).map_err(|e| e.status()), Err(-2));
        assert_eq!(back, before);
    }

    #[test]
    fn a_game_boy_cartridge_on_the_color_gets_the_boot_roms_registers_and_palettes() {
        let mut image = rom(0x00, 0, 0);
        (image[0x14B], image[0x134]) = (0x01, 0x70);
        image[HEADER_CHECKSUM_ADDRESS] = header_checksum(&image);
        let m = Machine::load_rom(image.clone(), Model::GameBoyColor).unwrap();
        assert!(*m.bus.dmg_compat && *m.bus.cgb_hardware && !*m.bus.cgb);
        assert_eq!((m.cpu.af(), m.cpu.bc(), m.cpu.de(), m.cpu.hl()), (0x1180, 0x7000, 0x0008, 0x007C));
        let words = |ram: &[u8]| ram.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>();
        let expected_num = crate::ppu::compat::palette_number(&image);
        assert_eq!(expected_num, 5);
        let [bg, obj0, obj1] = crate::ppu::compat::for_number(expected_num);
        assert_eq!(words(&m.bus.ppu.bg_palette_ram[..8]), bg);
        assert_eq!(words(&m.bus.ppu.obj_palette_ram[..16]), [obj0[0], obj0[1], obj0[2], obj0[3], obj1[0], obj1[1], obj1[2], obj1[3]]);
        assert_ne!(bg, crate::ppu::compat::for_number(0)[0]);
        assert_eq!((m.bus.ppu.read_bg_palette_index(), m.bus.ppu.read_obj_palette_index()), (0xC8, 0xD0));
        let dmg = Machine::load_rom(image, Model::Auto).unwrap();
        assert!(!*dmg.bus.cgb_hardware && dmg.bus.vram.len() == 0x2000);
    }

    #[test]
    fn a_state_from_the_other_console_rebuilds_the_machine_as_that_console() {
        let mut colour = Machine::load_rom(rom(0x03, 2, 0), Model::GameBoyColor).unwrap();
        colour.bus.ppu.scx = 3;
        *colour.bus.joypad = crate::memory::bus::Joypad { a: true, ..Default::default() };
        let state = save(&colour);
        let mut mono = Machine::load_rom(rom(0x03, 2, 0), Model::Auto).unwrap();
        *mono.bus.joypad = crate::memory::bus::Joypad { start: true, ..Default::default() };
        mono.load_state(&state).unwrap();
        assert!(mono.cgb_hardware() && *mono.bus.dmg_compat && mono.bus.wram.len() == 0x8000);
        assert!(mono.bus.joypad.start && !mono.bus.joypad.a, "the loader's held buttons are kept, as a load keeps them");
        assert_eq!(save(&mono), state);
    }

    #[test]
    fn a_state_that_is_not_mercurys_or_is_cut_short_changes_nothing() {
        let mut m = Machine::load_rom(rom(0x00, 0, 0), Model::Auto).unwrap();
        let state = save(&m);
        let before = m.clone();
        assert_eq!(m.load_state(&state[..state.len() - 1]).map_err(|e| e.status()), Err(-2));
        assert_eq!(m.load_state(&[0x4D, 0x41, 0x52, 0x54, 5, 0, 0, 0]).map_err(|e| e.status()), Err(-3));
        let mut wrong = state.clone();
        wrong[4] = 4;
        assert_eq!(m.load_state(&wrong).map_err(|e| e.status()), Err(-4));
        wrong[4] = (STATE_VERSION + 1) as u8;
        assert_eq!(m.load_state(&wrong).map_err(|e| e.status()), Err(-4));
        assert_eq!(m, before);
    }

    #[test]
    fn corrupt_cycles_or_mapper_fields_are_rejected_without_mutating_machine() {
        let m = Machine::load_rom(rom(0x03, 2, 0), Model::Auto).unwrap();
        let state = save(&m);
        let layout = m.layout();
        let offset_of = |suffix: &str| -> usize {
            let line = layout.lines().find(|l| l.ends_with(suffix)).unwrap_or_else(|| panic!("missing {suffix}"));
            line.split(' ').next().unwrap().parse().unwrap()
        };
        let mut target = Machine::load_rom(rom(0x03, 2, 0), Model::Auto).unwrap();
        target.total_frames = 55;
        let off_cycles = offset_of("_cyclesIntoFrame");
        let mut bad = state.clone();
        bad[off_cycles..off_cycles + 8].copy_from_slice(&(-1i64).to_le_bytes());
        assert_eq!(target.load_state(&bad), Err(StateError::Corrupt));
        let off_bank1 = offset_of("Mapper._bank1");
        let mut bad_bank = state;
        bad_bank[off_bank1..off_bank1 + 4].copy_from_slice(&0x20i32.to_le_bytes());
        assert_eq!(target.load_state(&bad_bank), Err(StateError::Corrupt));
        assert_eq!(target.total_frames, 55);
    }
}
