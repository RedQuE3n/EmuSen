//! MoonRT on the core ABI v1, its only interface since its shim retired: the console's facts its C# shim held are its
//! descriptors, units and exports here. See EmuSen_CoreAPI.md §13.1, §22 and EmuSen_Backend.md §23.

use std::time::Instant;

use emusen_native::core::{
    self as v1, Battery, Button, Choice, Control, Controller, Create, Effect, Firmware, FrameInfo, HwEvent, Info, Instruction, MachineInfo, Port, Processor, RasterPos, RawEncoding,
    RawFrame, Region, Scope, Setting, SettingKind, Space, StateFormat, System, TraceRecord, Video, caps, status,
};

use super::{BATTERY_SPACE, STATUS_NOT_INES, STATUS_PRG_TRUNCATED, STATUS_UNSUPPORTED_BOARD, build_rom_patches, fault_status};
use crate::machine::{LoadError, Machine, OLDEST_READABLE_VERSION, SAMPLE_RATE, STATE_VERSION};
use crate::memory::cartridge::{Cartridge, RomError};
use crate::model::Model;
use crate::ppu::render::NES_PALETTE;
use crate::ppu::{FRAME_BYTES, SCREEN_HEIGHT, SCREEN_WIDTH};
use crate::state::STATUS_OTHER_MODEL;

/// The setting that chooses the console, read at create: the header's, or one console for every game (Moon_PAL.md §3).
pub const REGION_KEY: &str = "region";
pub const REGION_AUTO: &str = "auto";
pub const REGIONS: [(&str, &str, Model); 3] = [("nes.ntsc", "NTSC NES", Model::Ntsc), ("nes.pal", "PAL NES", Model::Pal), ("nes.dendy", "Dendy", Model::Dendy)];

fn region_setting() -> Setting {
    let mut choices = vec![Choice { value: REGION_AUTO.into(), label: "From the cartridge".into(), help: None }];
    choices.extend(REGIONS.iter().map(|&(value, label, _)| Choice { value: value.into(), label: label.into(), help: None }));
    Setting {
        key: REGION_KEY.into(),
        label: "Region".into(),
        help: "The console a game runs on, which sets its speed and the picture's rate: the NTSC NES at 60 frames a second, the PAL NES at 50, and the Dendy, a famiclone, at 50 with the NTSC NES's sound. From the cartridge, a game runs as the console its NES 2.0 header names, and an older iNES header, which has no reliable mark, as the NTSC NES. A game made for one console runs too fast, too slow or wrongly on another. Takes effect when a game is next loaded.".into(),
        kind: SettingKind::Choice(choices),
        default: REGION_AUTO.into(),
        scope: Scope::Create,
        category: Some("Console".into()),
        effect: Effect::None,
        advanced: false,
        hidden: false,
        restart: true,
    }
}

/// The console the setting asks for, the header's where it says `auto` or nothing.
pub fn chosen_model(setting: Option<&str>, image: &[u8]) -> Model {
    REGIONS.iter().find(|r| Some(r.0) == setting).map_or_else(|| Cartridge::header_model(image), |r| r.2)
}

/// `MoonMachine.SpaceNames`, numbered as the ABI numbers them.
const SPACES: [&str; 8] = ["RAM", "PRGROM", "PRGRAM", "CHR", "CIRAM", "OAM", "PALETTE", "CPUBUS"];

/// The CPU's bus, and the two register windows the core logs stores under: `$2000`-`$2007` and `$4000`-`$401F` read and
/// written through it, so with the bus's side effects (EmuSen_Backend.md §19.3.3, D15).
const CPU_BUS: u32 = 7;
const PPU_REGISTERS: (u32, &str, i32, i32) = (crate::memory::bus::SPACE_PPU_REGISTERS, "PPUREG", 0x2000, 8);
const APU_REGISTERS: (u32, &str, i32, i32) = (crate::memory::bus::SPACE_APU_REGISTERS, "APUREG", 0x4000, 0x20);

/// The 2A03's registers as `debug_registers` gives them: the six, P's six flags broken out, and the cycle count.
const REGISTERS: [(&str, u32); 13] =
    [("A", 8), ("X", 8), ("Y", 8), ("S", 8), ("PC", 16), ("P", 8), ("N", 1), ("V", 1), ("D", 1), ("I", 1), ("Z", 1), ("C", 1), ("Cycles", 64)];

/// A register window's space, its first CPU address and its length; `None` for any other space.
fn window(space: u32) -> Option<(i32, i32)> {
    [PPU_REGISTERS, APU_REGISTERS].iter().find(|w| w.0 == space).map(|w| (w.2, w.3))
}

/// A byte of a space as a host reads it: a register window's through the CPU's bus, past its end 0.
fn space_byte(m: &mut Machine, space: u32, address: i32) -> u8 {
    match window(space) {
        Some((base, length)) => {
            if (0..length).contains(&address) { m.read_space(CPU_BUS, base + address) } else { 0 }
        }
        None => m.read_space(space, address),
    }
}

/// The registered name of the PPU's picture before the palette (EmuSen_CoreAPI.md §6.30).
pub const RAW_NES_PPU: &str = "nes.ppu";

/// The pad's bits, `NesButton`'s numbering, in `MoonCore.PadButtons`' order, the order a bindings screen shows them.
const PAD: [(u32, Control, &str); 8] = [
    (4, Control::Up, "Up"),
    (5, Control::Down, "Down"),
    (6, Control::Left, "Left"),
    (7, Control::Right, "Right"),
    (2, Control::Select, "Select"),
    (3, Control::Start, "Start"),
    (1, Control::B, "B"),
    (0, Control::A, "A"),
];

impl v1::Core for Machine {
    const CAPABILITIES: u64 = caps::RESET
        | caps::PHASES
        | caps::AUDIO_PEEK
        | caps::MUTES
        | caps::ROM_PATCHES
        | caps::DEBUG
        | caps::DEBUG_STACK
        | caps::RAW_PICTURE
        | caps::DEBUG_REGISTERS
        | caps::DEBUG_DISASSEMBLE
        | caps::DEBUG_READS
        | caps::DEBUG_SET_REGISTER
        | caps::DEBUG_DISASSEMBLE_EX
        | caps::DEBUG_TRACE
        | caps::DEBUG_EVENTS
        | caps::DEBUG_CDL;

    fn info() -> Info {
        Info {
            id: "moonrt".into(),
            name: "MoonRT".into(),
            display_name: Some("MoonRT (Rust)".into()),
            version: env!("CARGO_PKG_VERSION").into(),
            license: "GPL-3.0-or-later".into(),
            authors: vec!["EmuSen".into()],
            description: Some("A Rust port of Moon, the project's NES core, exact against it in state, picture and sound.".into()),
            systems: vec![System {
                id: "nes".into(),
                name: "Nintendo Entertainment System".into(),
                extensions: vec![".nes".into()],
                regions: vec![Region::Ntsc, Region::Pal],
                controllers: vec![Controller {
                    id: "nes.pad".into(),
                    label: "Controller".into(),
                    ports: vec![0, 1],
                    buttons: PAD.iter().map(|&(bit, control, label)| Button { bit, control: Some(control), label: label.into() }).collect(),
                    axes: Vec::new(),
                }],
                firmware: Vec::<Firmware>::new(),
                development: false,
            }],
            deterministic: true,
            accuracy: Some(v1::Accuracy { measured_with: "defaults".into(), suite: "Moon (C#), the reference it is graded against".into(), notes: String::new() }),
            ..Info::default()
        }
    }

    fn settings_schema() -> Vec<Setting> {
        vec![region_setting()]
    }

    fn status_text(code: i32) -> Option<String> {
        let words = match code {
            STATUS_OTHER_MODEL => "a state saved on another console, the NTSC NES, the PAL NES or the Dendy, than the one this game runs on",
            STATUS_NOT_INES => "not an iNES image",
            STATUS_UNSUPPORTED_BOARD => "a mapper no board implements",
            STATUS_PRG_TRUNCATED => "a header claiming more PRG than the file holds",
            c if c == fault_status(crate::Fault::IndexOutOfRange) => "an index outside an array",
            c if c == fault_status(crate::Fault::DivideByZero) => "a division by zero",
            c if c == fault_status(crate::Fault::ArgumentOutOfRange) => "a clock running backwards",
            _ => return None,
        };
        Some(words.to_owned())
    }

    /// `MoonCore.LoadRom` from an image as the console chosen, then the battery save written into PRG RAM, clipped to it, for a
    /// cartridge whose header claims a battery; another's file 0 is left unread (EmuSen_Backend.md §19.6, C1).
    fn create(r: &Create<'_>) -> Result<Self, i32> {
        let model = chosen_model(r.settings.get(REGION_KEY), r.image);
        let mut m = Machine::load_rom_as(r.image, model).map_err(|e| match e {
            LoadError::Rom(RomError::NotInes) => STATUS_NOT_INES,
            LoadError::Rom(RomError::PrgTruncated) => STATUS_PRG_TRUNCATED,
            LoadError::Rom(RomError::UnsupportedMapper(n)) => {
                v1::detail(&format!("mapper {n} is not implemented"));
                STATUS_UNSUPPORTED_BOARD
            }
            LoadError::Fault(f) => fault_status(f),
        })?;
        for file in &r.files {
            if file.which != 0 {
                v1::detail(&format!("file {} is not one MoonRT takes", file.which));
                return Err(status::BAD_FILE);
            }
            if !*m.bus.board.cart.has_battery {
                continue;
            }
            let length = m.space_size(BATTERY_SPACE).min(file.data.len());
            for (i, &b) in file.data[..length].iter().enumerate() {
                m.write_space(BATTERY_SPACE, i as i32, b);
            }
        }
        crate::take_fault();
        Ok(m)
    }

    fn machine_info(&self) -> MachineInfo {
        let battery = *self.bus.board.cart.has_battery && !self.bus.board.cart.prg_ram.is_empty();
        MachineInfo {
            system: "nes".into(),
            region: Some(if *self.model == Model::Ntsc { Region::Ntsc } else { Region::Pal }),
            frame_rate: self.model.frame_rate(),
            video: Video { base_width: SCREEN_WIDTH as u32, base_height: SCREEN_HEIGHT as u32, max_width: SCREEN_WIDTH as u32, max_height: SCREEN_HEIGHT as u32, aspect: (4, 3), formats: Vec::new() },
            audio: v1::Audio { rate: SAMPLE_RATE, channels: ["Pulse 1", "Pulse 2", "Triangle", "Noise", "DMC"].map(String::from).to_vec() },
            ports: vec![Port { port: 0, controller: Some("nes.pad".into()) }, Port { port: 1, controller: Some("nes.pad".into()) }],
            spaces: SPACES
                .iter()
                .enumerate()
                .map(|(id, &name)| Space {
                    cheats: id == 0,
                    read_only: id == 1,
                    side_effects: id == 7,
                    reports_stores: matches!(id, 0 | 2 | 7),
                    reports_loads: matches!(id, 0 | 1 | 2 | 7),
                    ..Space::new(id as u32, name)
                })
                .chain([PPU_REGISTERS, APU_REGISTERS].iter().map(|w| Space { side_effects: true, reports_stores: true, reports_loads: true, ..Space::new(w.0, w.1) }))
                .collect(),
            processors: vec![Processor {
                id: 0,
                name: "CPU".into(),
                pc_bits: 16,
                registers: REGISTERS.iter().map(|&(name, bits)| (name.to_owned(), bits)).collect(),
                code_space: None,
            }],
            battery: if battery { vec![Battery::game(0, ".srm")] } else { Vec::new() },
            state: StateFormat { format: "MOON".into(), version: self.state_version() as i64, loads_from: (OLDEST_READABLE_VERSION..=STATE_VERSION).map(i64::from).collect() },
            phases: vec!["frame".into()],
            patches: Some((0x4020, 0xFFFF)),
            skip_rendering_state_neutral: false,
            firmware: Vec::new(),
        }
    }

    fn reset(&mut self) -> Result<(), i32> {
        Machine::reset(self).map_err(fault_status)
    }

    fn advance(&mut self, _detail: &mut u64) -> Result<(), i32> {
        let start = Instant::now();
        self.bus.ppu.begin_raw(!*self.frame_open);
        let ran = self.run_frame().map_err(fault_status);
        self.bus.ppu.end_raw();
        *self.last_frame_ns = start.elapsed().as_nanos().min(i64::MAX as u128) as i64;
        ran
    }

    fn set_options(&mut self, flags: u32) {
        *self.bus.ppu.skip_rendering = flags & 1 != 0;
    }

    fn frame_count(&self) -> i64 {
        self.total_frames
    }

    fn phases(&self) -> Vec<i64> {
        vec![*self.last_frame_ns]
    }

    fn frame_info(&self) -> FrameInfo {
        FrameInfo { aspect_num: 4, aspect_den: 3, ..FrameInfo::rgba(SCREEN_WIDTH as i32, SCREEN_HEIGHT as i32) }
    }

    fn frame(&mut self) -> &[u8] {
        debug_assert_eq!(self.bus.ppu.frame_rgba.len(), FRAME_BYTES);
        &self.bus.ppu.frame_rgba
    }

    fn raw_encodings(&self) -> Vec<RawEncoding> {
        let palette = (0..512).map(|v| (v & 0x3F) * 3).map(|i| (NES_PALETTE[i] as u32) << 16 | (NES_PALETTE[i + 1] as u32) << 8 | NES_PALETTE[i + 2] as u32).collect();
        vec![RawEncoding { encoding: RAW_NES_PPU.into(), element: 2, max_width: SCREEN_WIDTH as u32, max_height: SCREEN_HEIGHT as u32, palette }]
    }

    fn raw_select(&mut self, mask: u64) -> Result<(), i32> {
        self.bus.ppu.select_raw(mask & 1 != 0);
        Ok(())
    }

    fn raw_frame(&self, raw: u32) -> Result<Option<(RawFrame, &[u8])>, i32> {
        if raw != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        Ok(self.bus.ppu.raw_picture().map(|values| (RawFrame::packed(2, SCREEN_WIDTH as i32, SCREEN_HEIGHT as i32), values)))
    }

    fn audio_rate(&self) -> i32 {
        SAMPLE_RATE
    }

    fn audio_buffered(&self) -> usize {
        self.bus.apu.mixer.samples.len()
    }

    fn drain_audio(&mut self, out: &mut [i16], max_frames: usize) -> usize {
        self.bus.apu.drain(out, max_frames)
    }

    fn set_audio_limit(&mut self, samples: usize) {
        self.bus.apu.mixer.samples.set_limit(samples);
    }

    fn peek_audio(&self, out: &mut [i16]) -> usize {
        self.bus.apu.mixer.samples.peek(out)
    }

    fn set_mutes(&mut self, mask: u32) -> Result<(), i32> {
        for (i, muted) in self.bus.apu.mixer.channel_muted.iter_mut().enumerate() {
            *muted = mask & (1 << i) != 0;
        }
        Ok(())
    }

    /// Port 0 is pad 1 and every other port pad 2, as `MoonCore.SetButton` has it.
    fn set_buttons(&mut self, port: u32, mask: u32, changed: u32) -> Result<(), i32> {
        let pad = if port == 0 { &mut *self.bus.controller1 } else { &mut *self.bus.controller2 };
        pad.state = (pad.state & !(changed as u8)) | (mask as u8 & changed as u8);
        Ok(())
    }

    fn space_size(&self, space: u32) -> Result<i64, i32> {
        match window(space) {
            Some((_, length)) => Ok(length as i64),
            None if (space as usize) < SPACES.len() => Ok(Machine::space_size(self, space) as i64),
            None => Err(status::NO_SUCH_SPACE),
        }
    }

    fn space_read(&mut self, space: u32, address: u32, out: &mut [u8]) -> Result<(), i32> {
        for (i, b) in out.iter_mut().enumerate() {
            *b = space_byte(self, space, (address as i32).wrapping_add(i as i32));
        }
        Ok(())
    }

    fn space_write(&mut self, space: u32, address: u32, data: &[u8]) -> Result<(), i32> {
        let window = window(space);
        if window.is_none() && space as usize >= SPACES.len() {
            return Err(status::NO_SUCH_SPACE);
        }
        if space == 1 {
            return Err(status::READ_ONLY);
        }
        for (i, &b) in data.iter().enumerate() {
            let at = (address as i32).wrapping_add(i as i32);
            match window {
                Some((base, length)) if (0..length).contains(&at) => self.write_space(CPU_BUS, base + at, b),
                Some(_) => {}
                None => self.write_space(space, at, b),
            }
        }
        Ok(())
    }

    fn battery(&self, which: u32) -> Result<(&[u8], u32), i32> {
        if which != 0 {
            return Err(status::BAD_FILE);
        }
        let cart = &self.bus.board.cart;
        Ok((if *cart.has_battery { &cart.prg_ram[..] } else { &[] }, 0))
    }

    fn set_rom_patches(&mut self, triples: &[u32]) -> Result<(), i32> {
        *self.bus.rom_patches = build_rom_patches(triples);
        Ok(())
    }

    fn debug_hooks(&mut self) -> Option<&mut emusen_native::debug::Hooks> {
        Some(&mut self.bus.hooks)
    }

    fn debug_run_frame(&mut self, flags: u32, detail: &mut u64) -> Result<u32, i32> {
        let start = Instant::now();
        self.bus.ppu.begin_raw(!*self.frame_open);
        let stopped = self.run_frame_debug(flags, detail).map_err(fault_status);
        if stopped == Ok(emusen_native::debug::stop::FRAME) || *self.frame_complete {
            self.bus.ppu.end_raw();
        }
        *self.last_frame_ns = start.elapsed().as_nanos().min(i64::MAX as u128) as i64;
        stopped
    }

    fn debug_pc(&self, processor: u32) -> Option<u64> {
        (processor == 0).then_some(self.cpu.pc as u64)
    }

    /// The PPU, the APU, its channels, the board and the cartridge, by the ids from 256 (EmuSen_CoreAPI.md §6.33).
    fn units(&self) -> Vec<v1::Unit> {
        super::units::units(self)
    }

    /// `REGISTERS`' values, read from the CPU itself: what the shim's target read out of a saved state (EmuSen_DianaSh.md Q28).
    fn debug_registers(&self, processor: u32) -> Result<Vec<i64>, i32> {
        if processor != 0 {
            return super::units::registers(self, processor).ok_or(status::NOT_SUPPORTED);
        }
        let c = &self.cpu;
        let mut values = vec![c.a as i64, c.x as i64, c.y as i64, c.s as i64, c.pc as i64, c.p as i64];
        values.extend([7, 6, 3, 2, 1, 0].map(|bit| ((c.p >> bit) & 1) as i64));
        values.push(c.cycles);
        Ok(values)
    }

    /// The shared 6502 table over the bytes a host would read, each instruction's opcode read and then its bytes, as the
    /// shim's target read them (EmuSen_Backend.md §19.3.3, D10).
    fn debug_disassemble(&mut self, processor: u32, space: u32, address: u32, count: u32) -> Result<Vec<Instruction>, i32> {
        if processor != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        <Machine as v1::Core>::space_size(self, space)?;
        let mut list = Vec::new();
        let mut pc = address as i32;
        for _ in 0..count.min(4096) {
            let opcode = space_byte(self, space, pc);
            let length = emusen_6502::length_of(opcode);
            let bytes: Vec<u8> = (0..length as i32).map(|b| space_byte(self, space, pc.wrapping_add(b))).collect();
            let (low, high) = (bytes.get(1).copied().unwrap_or(0), bytes.get(2).copied().unwrap_or(0));
            let operand = match length {
                2 => low as i32,
                3 => low as i32 | (high as i32) << 8,
                _ => -1,
            };
            let reference = if operand < 0 { None } else { emusen_6502::classify(bytes[0], operand) };
            list.push(Instruction {
                address: pc as u32,
                bytes,
                mnemonic: emusen_6502::mnemonic_of(opcode).to_owned(),
                operands: emusen_6502::format_operand(opcode, pc, low, high),
                reference: reference.map(|(kind, target)| {
                    let kind = match kind {
                        emusen_6502::Reference::Call => v1::Reference::Call,
                        emusen_6502::Reference::Read => v1::Reference::Read,
                        emusen_6502::Reference::Write => v1::Reference::Write,
                    };
                    (kind, target as u32)
                }),
            });
            pc = pc.wrapping_add(length as i32);
        }
        crate::take_fault();
        Ok(list)
    }

    fn debug_set_register(&mut self, processor: u32, index: u32, value: u64) -> Result<(), i32> {
        if processor != 0 {
            return super::units::set_register(self, processor, index, value);
        }
        match index {
            0 => self.cpu.a = (value & 0xFF) as u8,
            1 => self.cpu.x = (value & 0xFF) as u8,
            2 => self.cpu.y = (value & 0xFF) as u8,
            3 => self.cpu.s = (value & 0xFF) as u8,
            4 => self.cpu.pc = (value & 0xFFFF) as u16,
            5 => self.cpu.p = (value & 0xFF) as u8,
            6..=11 => {
                let bit = [7, 6, 3, 2, 1, 0][(index - 6) as usize];
                self.cpu.set_flag(1u8 << bit, (value & 1) != 0);
            }
            12 => return Err(status::READ_ONLY),
            _ => return Err(status::NOT_SUPPORTED),
        }
        Ok(())
    }

    fn debug_disassemble_ex(&mut self, processor: u32, space: u32, address: u32, count: u32, flags: u32) -> Result<Vec<Instruction>, i32> {
        if flags != emusen_native::debug::disasm::AUTO {
            return Err(status::NOT_SUPPORTED);
        }
        self.debug_disassemble(processor, space, address, count)
    }

    fn debug_set_trace(&mut self, processor_mask: u32, flags: u32) -> Result<(), i32> {
        self.bus.debug.set_trace(processor_mask, flags)
    }

    fn debug_trace_waiting(&self) -> Result<usize, i32> {
        Ok(self.bus.debug.trace_waiting())
    }

    fn debug_trace_drain(&mut self, out: &mut [TraceRecord]) -> Result<usize, i32> {
        Ok(self.bus.debug.trace_drain(out))
    }

    fn debug_set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        self.bus.debug.set_events(categories, stop_scanline, stop_dot)
    }

    fn debug_events(&self, which: u32) -> Result<&[HwEvent], i32> {
        self.bus.debug.events(which)
    }

    fn debug_raster(&self) -> Result<RasterPos, i32> {
        let p = &*self.bus.ppu;
        Ok(crate::debug::DebugState::raster_pos(
            self.total_frames as u64,
            p.scanline,
            p.cycle,
            self.model.scanlines() as u32,
            p.timing.vblank_scanline,
            p.timing.pre_render_scanline,
            p.rendering_enabled(),
        ))
    }

    fn debug_set_cdl(&mut self, space: u32, flags: u32) -> Result<(), i32> {
        let size = <Machine as v1::Core>::space_size(self, space)? as usize;
        self.bus.debug.set_cdl(space, size, flags)
    }

    fn debug_cdl_read(&self, space: u32) -> Result<&[u8], i32> {
        let size = <Machine as v1::Core>::space_size(self, space)? as usize;
        self.bus.debug.cdl_read(space, size)
    }

    fn debug_cdl_write(&mut self, space: u32, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        let size = <Machine as v1::Core>::space_size(self, space)? as usize;
        self.bus.debug.cdl_write(space, size, address, data, mode)
    }

    fn end_call() {
        crate::take_fault();
    }
}

emusen_native::core_exports!(
    Machine;
    reset,
    phases,
    audio_peek,
    mutes,
    rom_patches,
    debug,
    debug_stack,
    raw_picture,
    debug_registers,
    debug_disassemble,
    debug_reads,
    debug_set_register,
    debug_disassemble_ex,
    debug_trace,
    debug_events,
    debug_cdl,
);

#[cfg(test)]
#[path = "v1_tests.rs"]
mod tests;
