//! MercuryRT on the core ABI v1, the host's only way to it since B4 retired its C# shim and the pre-stable interface.
//! See EmuSen_CoreAPI.md §13.1, §23, EmuSen_Backend.md §17.

use emusen_native::core::{
    self as v1, Battery, Button, Choice, Control, Controller, Create, Effect, FrameInfo, HwEvent, Info, Instruction, MachineInfo, Port, Processor, RasterPos,
    Reference, Region, Scope, Setting, SettingKind, Space, StateFormat, System, TraceRecord, UNIT_FIRST_ID, Unit, Video, caps, status,
};

use super::{BATTERY_SPACE, SCREEN_HEIGHT, SCREEN_WIDTH, STATUS_ILLEGAL_OPCODE, STATUS_TOO_SHORT, STATUS_UNKNOWN_MODEL, STATUS_UNSUPPORTED_BOARD, build_rom_patches};
use crate::cpu::{FLAG_C, FLAG_H, FLAG_N, FLAG_Z};
use crate::debug::{DebugState, Hooks, cdl_cfg, cdl_write, hw_event, hw_events, raster, trace_cfg};
use crate::machine::{CPU_CLOCK_HZ, CYCLES_PER_FRAME, Machine, Model, OLDEST_READABLE_VERSION, STATE_VERSION};
use crate::memory::cartridge::RomError;
use crate::ppu::{PpuMode, timing::{CYCLES_PER_SCANLINE, TOTAL_SCANLINES}};

/// The spaces, numbered as the ABI numbers them: the cartridge's ROM is read only, as the shim's target showed it, and so are the colour
/// palette RAM's two halves after CPUBUS (EmuSen_Backend.md §17.2 D5).
const SPACES: [&str; 9] = ["ROM", "VRAM", "CARTRAM", "WRAM", "OAM", "HRAM", "CPUBUS", "BGPAL", "OBJPAL"];

/// The CPU's registers as `debug_registers(0)` gives them: the debugger's order, names and widths (EmuSen_Backend.md §17.2 D1).
const REGISTERS: [(&str, u32); 16] = [
    ("A", 8),
    ("F", 8),
    ("BC", 16),
    ("DE", 16),
    ("HL", 16),
    ("SP", 16),
    ("PC", 16),
    ("Z", 1),
    ("N", 1),
    ("H", 1),
    ("C", 1),
    ("IME", 1),
    ("HALT", 1),
    ("IE", 8),
    ("IF", 8),
    ("Cycles", 64),
];

/// The units' ids, from 256, in machine info's order; HDMA is listed only in colour mode (EmuSen_Backend.md §17.2 D2, D3, D6, D7).
const PPU: u32 = UNIT_FIRST_ID;
const APU: u32 = UNIT_FIRST_ID + 1;
const TIMER: u32 = UNIT_FIRST_ID + 2;
const PULSE1: u32 = UNIT_FIRST_ID + 3;
const PULSE2: u32 = UNIT_FIRST_ID + 4;
const WAVE: u32 = UNIT_FIRST_ID + 5;
const NOISE: u32 = UNIT_FIRST_ID + 6;
const HDMA: u32 = UNIT_FIRST_ID + 7;

/// The PPU's registers as the debugger printed them: STAT as the CPU reads it; the colour mode's five after.
const PPU_REGISTERS: [(&str, u32); 14] = [
    ("LCDC", 8),
    ("STAT", 8),
    ("SCY", 8),
    ("SCX", 8),
    ("LY", 8),
    ("LYC", 8),
    ("BGP", 8),
    ("OBP0", 8),
    ("OBP1", 8),
    ("WY", 8),
    ("WX", 8),
    ("Mode", 2),
    ("Dot", 16),
    ("WindowLine", 8),
];
const COLOUR_REGISTERS: [(&str, u32); 5] = [("VBK", 1), ("SVBK", 3), ("BCPS", 8), ("OCPS", 8), ("KEY1", 8)];
const APU_TAIL: [(&str, u32); 2] = [("Power", 1), ("SeqStep", 3)];
const TIMER_REGISTERS: [(&str, u32); 4] = [("DIV", 8), ("TIMA", 8), ("TMA", 8), ("TAC", 8)];
const PULSE_REGISTERS: [(&str, u32); 6] = [("Enabled", 1), ("Dac", 1), ("Duty", 2), ("Freq", 11), ("Vol", 4), ("Len", 8)];
const SWEEP_REGISTERS: [(&str, u32); 3] = [("SweepPeriod", 3), ("SweepShift", 3), ("SweepNegate", 1)];
const WAVE_REGISTERS: [(&str, u32); 5] = [("Enabled", 1), ("Dac", 1), ("Freq", 11), ("Vol", 2), ("Len", 9)];
const NOISE_REGISTERS: [(&str, u32); 7] = [("Enabled", 1), ("Dac", 1), ("Shift", 4), ("Div", 3), ("Short", 1), ("Vol", 4), ("Len", 8)];
const HDMA_REGISTERS: [(&str, u32); 4] = [("BlocksLeft", 8), ("HBlank", 1), ("Source", 16), ("Destination", 16)];

fn named(list: &[(&str, u32)]) -> Vec<(String, u32)> {
    list.iter().map(|&(n, b)| (n.to_owned(), b)).collect()
}

fn unit(id: u32, name: &str, kind: &str, registers: Vec<(String, u32)>) -> Unit {
    Unit { id, name: name.into(), kind: kind.into(), registers }
}

/// The sound registers `$FF10`-`$FF26` by their addresses, as the CPU reads them.
fn sound_names() -> Vec<(String, u32)> {
    (0xFF10..=0xFF26u16).map(|a| (format!("${a:04X}"), 8)).collect()
}

fn pulse_values(p: &crate::apu::channels::PulseChannel, sweep: bool) -> Vec<i64> {
    let mut v = vec![p.enabled as i64, p.dac_enabled as i64, p.duty as i64, p.frequency as i64, p.envelope.volume as i64, p.length.counter as i64];
    if sweep {
        v.extend([p.sweep_period as i64, p.sweep_shift as i64, p.sweep_negate as i64]);
    }
    v
}

fn set_pulse_reg(p: &mut crate::apu::channels::PulseChannel, sweep: bool, index: u32, value: u64) -> Result<(), i32> {
    match index {
        0 => p.enabled = value & 1 != 0,
        1 => p.dac_enabled = value & 1 != 0,
        2 => p.duty = (value & 3) as i32,
        3 => p.frequency = (value & 0x7FF) as i32,
        4 => p.envelope.volume = (value & 0x0F) as i32,
        5 => p.length.counter = (value & 0xFF) as i32,
        6 if sweep => p.sweep_period = (value & 7) as i32,
        7 if sweep => p.sweep_shift = (value & 7) as i32,
        8 if sweep => p.sweep_negate = value & 1 != 0,
        _ => return Err(status::NOT_SUPPORTED),
    }
    Ok(())
}

/// The pad's bits (right, left, up, down, A, B, select, start) in `MercuryCore.PadButtons`' order, the order a bindings screen shows them.
const PAD: [(u32, Control, &str); 8] = [
    (2, Control::Up, "Up"),
    (3, Control::Down, "Down"),
    (1, Control::Left, "Left"),
    (0, Control::Right, "Right"),
    (4, Control::A, "A"),
    (5, Control::B, "B"),
    (6, Control::Select, "Select"),
    (7, Control::Start, "Start"),
];

/// `MercuryCore.ModelKey` and its values, as frontends already store them.
const MODEL_KEY: &str = "Model";
const MODELS: [(&str, Model); 3] = [("Auto", Model::Auto), ("Game Boy", Model::GameBoy), ("Game Boy Color", Model::GameBoyColor)];

fn pad() -> Controller {
    Controller {
        id: "gb.pad".into(),
        label: "Controller".into(),
        ports: vec![0],
        buttons: PAD.iter().map(|&(bit, control, label)| Button { bit, control: Some(control), label: label.into() }).collect(),
        axes: Vec::new(),
    }
}

impl v1::Core for Machine {
    const CAPABILITIES: u64 = caps::PHASES
        | caps::AUDIO_PEEK
        | caps::MUTES
        | caps::ROM_PATCHES
        | caps::DEBUG
        | caps::DEBUG_STACK
        | caps::DEBUG_REGISTERS
        | caps::DEBUG_DISASSEMBLE
        | caps::DEBUG_READS
        | caps::DEBUG_SET_REGISTER
        | caps::DEBUG_DISASSEMBLE_EX
        | caps::DEBUG_TRACE
        | caps::DEBUG_EVENTS
        | caps::DEBUG_CDL;

    fn info() -> Info {
        let system = |id: &str, name: &str, ext: &str| System {
            id: id.into(),
            name: name.into(),
            extensions: vec![ext.into()],
            regions: vec![Region::Ntsc],
            controllers: vec![pad()],
            firmware: Vec::new(),
            development: false,
        };
        Info {
            id: "mercuryrt".into(),
            name: "MercuryRT".into(),
            display_name: Some("MercuryRT (Rust)".into()),
            version: env!("CARGO_PKG_VERSION").into(),
            license: "GPL-3.0-or-later".into(),
            authors: vec!["EmuSen".into()],
            description: Some("A Rust port of Mercury, the project's Game Boy and Game Boy Color core, exact against it in state, picture and sound.".into()),
            systems: vec![system("gb", "Game Boy", ".gb"), system("gbc", "Game Boy Color", ".gbc")],
            deterministic: true,
            accuracy: Some(v1::Accuracy { measured_with: "defaults".into(), suite: "Mercury (C#), the reference it is graded against".into(), notes: String::new() }),
            ..Info::default()
        }
    }

    fn settings_schema() -> Vec<Setting> {
        vec![Setting {
            key: MODEL_KEY.into(),
            label: "Model".into(),
            help: "Which console a game runs on. Auto follows the cartridge: a Game Boy Color game on a Game Boy Color, the rest on a Game Boy. Game Boy runs every game on a Game Boy: a colour game in its own monochrome mode, and a game made only for the Color shows whatever that game shows a Game Boy. Game Boy Color runs every game on a Game Boy Color: a Game Boy game in the colours the Color's start-up picks for it from its title. Takes effect when a game is next loaded; a save state resumes on the console it was made on.".into(),
            kind: SettingKind::Choice(MODELS.iter().map(|&(v, _)| Choice { value: v.into(), label: v.into(), help: None }).collect()),
            default: "Auto".into(),
            scope: Scope::Create,
            category: Some("System".into()),
            effect: Effect::None,
            advanced: false,
            hidden: false,
            restart: true,
        }]
    }

    /// File 0 for both systems: a host passes it at the first create, and `create` keeps it only on a board with a battery.
    fn battery_files(_system: &str) -> Option<Vec<Battery>> {
        Some(vec![Battery::game(0, ".srm")])
    }

    fn status_text(code: i32) -> Option<String> {
        let words = match code {
            STATUS_TOO_SHORT => "an image shorter than the 336-byte header",
            STATUS_UNSUPPORTED_BOARD => "a cartridge type no board implements",
            STATUS_UNKNOWN_MODEL => "a model that is not Auto, Game Boy or Game Boy Color",
            STATUS_ILLEGAL_OPCODE => "an opcode no SM83 has",
            _ => return None,
        };
        Some(words.to_owned())
    }

    /// `MercuryCore.LoadRom` on the console the Model setting names, then the battery save written into cartridge RAM, clipped to it, where the board keeps one.
    fn create(r: &Create<'_>) -> Result<Self, i32> {
        let chosen = r.settings.get(MODEL_KEY).unwrap_or("Auto");
        let model = MODELS.iter().find(|m| m.0 == chosen).map(|m| m.1).ok_or(STATUS_UNKNOWN_MODEL)?;
        let mut m = Machine::load_rom(r.image.to_vec(), model).map_err(|e| match e {
            RomError::TooShort(_) => STATUS_TOO_SHORT,
            RomError::UnsupportedType(kind) => {
                v1::detail(&format!("cartridge type ${kind:02X} is not implemented"));
                STATUS_UNSUPPORTED_BOARD
            }
        })?;
        for file in &r.files {
            if file.which != 0 {
                v1::detail(&format!("file {} is not one MercuryRT takes", file.which));
                return Err(status::BAD_FILE);
            }
            if !(*m.bus.cart.has_battery && !m.bus.cart.ram.is_empty()) {
                continue;
            }
            let length = m.space_size(BATTERY_SPACE).min(file.data.len());
            for (i, &b) in file.data[..length].iter().enumerate() {
                m.write_space(BATTERY_SPACE, i as i32, b);
            }
        }
        Ok(m)
    }

    fn machine_info(&self) -> MachineInfo {
        let battery = *self.bus.cart.has_battery && !self.bus.cart.ram.is_empty();
        MachineInfo {
            system: if self.cgb_hardware() { "gbc" } else { "gb" }.into(),
            region: None,
            frame_rate: (CPU_CLOCK_HZ as u64, CYCLES_PER_FRAME as u64),
            video: Video { base_width: SCREEN_WIDTH as u32, base_height: SCREEN_HEIGHT as u32, max_width: SCREEN_WIDTH as u32, max_height: SCREEN_HEIGHT as u32, aspect: (10, 9), formats: Vec::new() },
            audio: v1::Audio { rate: 44100, channels: ["Pulse 1", "Pulse 2", "Wave", "Noise"].map(String::from).to_vec() },
            ports: vec![Port { port: 0, controller: Some("gb.pad".into()) }],
            spaces: SPACES
                .iter()
                .enumerate()
                .map(|(id, &name)| Space {
                    cheats: id == 3,
                    side_effects: id == 6,
                    reports_stores: (1..=5).contains(&id),
                    reports_loads: (0..=5).contains(&id),
                    read_only: id == 0 || id >= 7,
                    ..Space::new(id as u32, name)
                })
                .collect(),
            processors: vec![Processor { id: 0, name: "CPU".into(), pc_bits: 16, registers: REGISTERS.iter().map(|&(n, b)| (n.to_owned(), b)).collect(), code_space: None }],
            battery: if battery { vec![Battery::game(0, ".srm")] } else { Vec::new() },
            state: StateFormat { format: "MERC".into(), version: STATE_VERSION as i64, loads_from: (OLDEST_READABLE_VERSION..=STATE_VERSION).map(i64::from).collect() },
            phases: vec!["frame".into()],
            patches: Some((0, 0x7FFF)),
            skip_rendering_state_neutral: false,
            firmware: Vec::new(),
        }
    }

    fn advance(&mut self, detail: &mut u64) -> Result<(), i32> {
        self.run_frame().map_err(|e| {
            *detail = ((e.opcode as u64) << 16) | e.pc as u64;
            v1::detail(&format!("opcode ${:02X} at ${:04X} is no SM83's", e.opcode, e.pc));
            STATUS_ILLEGAL_OPCODE
        })
    }

    fn set_options(&mut self, flags: u32) {
        *self.bus.ppu.skip_rendering = flags & 1 != 0;
    }

    fn frame_count(&self) -> i64 {
        self.total_frames
    }

    fn phases(&self) -> Vec<i64> {
        vec![self.debug.last_frame_ns]
    }

    fn frame_info(&self) -> FrameInfo {
        FrameInfo { aspect_num: 10, aspect_den: 9, ..FrameInfo::rgba(SCREEN_WIDTH, SCREEN_HEIGHT) }
    }

    fn frame(&mut self) -> &[u8] {
        &self.bus.ppu.frame_rgba
    }

    fn audio_rate(&self) -> i32 {
        44100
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

    /// `Apu.Peek`, which the debugger's audio view reads (Mercury_Native.md §12.3).
    fn peek_audio(&self, out: &mut [i16]) -> usize {
        self.bus.apu.mixer.samples.peek(out)
    }

    fn set_mutes(&mut self, mask: u32) -> Result<(), i32> {
        for (i, muted) in self.bus.apu.mixer.channel_muted.iter_mut().enumerate() {
            *muted = mask & (1 << i) != 0;
        }
        Ok(())
    }

    /// Port 0 alone; another port is ignored, as `MercuryCore.SetButton` ignores it.
    fn set_buttons(&mut self, port: u32, mask: u32, changed: u32) -> Result<(), i32> {
        self.press(port, mask, changed)
    }

    fn space_size(&self, space: u32) -> Result<i64, i32> {
        if space as usize >= SPACES.len() {
            return Err(status::NO_SUCH_SPACE);
        }
        Ok(Machine::space_size(self, space) as i64)
    }

    fn space_read(&mut self, space: u32, address: u32, out: &mut [u8]) -> Result<(), i32> {
        for (i, b) in out.iter_mut().enumerate() {
            *b = self.read_space(space, (address as i32).wrapping_add(i as i32));
        }
        Ok(())
    }

    fn space_write(&mut self, space: u32, address: u32, data: &[u8]) -> Result<(), i32> {
        if space as usize >= SPACES.len() {
            return Err(status::NO_SUCH_SPACE);
        }
        if space == 0 || space >= 7 {
            return Err(status::READ_ONLY);
        }
        for (i, &b) in data.iter().enumerate() {
            self.write_space(space, (address as i32).wrapping_add(i as i32), b);
        }
        Ok(())
    }

    fn battery(&self, which: u32) -> Result<(&[u8], u32), i32> {
        if which != 0 {
            return Err(status::BAD_FILE);
        }
        let cart = &self.bus.cart;
        Ok((if *cart.has_battery { &cart.ram[..] } else { &[] }, 0))
    }

    fn set_rom_patches(&mut self, triples: &[u32]) -> Result<(), i32> {
        *self.bus.rom_patches = build_rom_patches(triples);
        Ok(())
    }

    fn debug_hooks(&mut self) -> Option<&mut Hooks> {
        Some(&mut self.hooks)
    }

    fn debug_run_frame(&mut self, flags: u32, detail: &mut u64) -> Result<u32, i32> {
        self.run_frame_debug_detail(flags, detail).map_err(|e| {
            *detail = ((e.opcode as u64) << 16) | e.pc as u64;
            v1::detail(&format!("opcode ${:02X} at ${:04X} is no SM83's", e.opcode, e.pc));
            STATUS_ILLEGAL_OPCODE
        })
    }

    fn debug_pc(&self, processor: u32) -> Option<u64> {
        (processor == 0).then_some(self.cpu.pc as u64)
    }

    /// The PPU, the APU, the timer, the four channels, and HDMA in colour mode.
    fn units(&self) -> Vec<Unit> {
        let colour = *self.bus.cgb;
        let ppu = if colour { named(&[&PPU_REGISTERS[..], &COLOUR_REGISTERS[..]].concat()) } else { named(&PPU_REGISTERS) };
        let mut units = vec![
            unit(PPU, "PPU", "video", ppu),
            unit(APU, "APU", "audio", [sound_names(), named(&APU_TAIL)].concat()),
            unit(TIMER, "Timer", "timer", named(&TIMER_REGISTERS)),
            unit(PULSE1, "Pulse 1", "channel", named(&[&PULSE_REGISTERS[..], &SWEEP_REGISTERS[..]].concat())),
            unit(PULSE2, "Pulse 2", "channel", named(&PULSE_REGISTERS)),
            unit(WAVE, "Wave", "channel", named(&WAVE_REGISTERS)),
            unit(NOISE, "Noise", "channel", named(&NOISE_REGISTERS)),
        ];
        if colour {
            units.push(unit(HDMA, "HDMA", "dma", named(&HDMA_REGISTERS)));
        }
        units
    }

    /// The CPU's sixteen in `REGISTERS`' order, each as the state holds it; a unit's in its own order.
    fn debug_registers(&self, processor: u32) -> Result<Vec<i64>, i32> {
        let (bus, apu) = (&self.bus, &self.bus.apu);
        let io = |a: u16| bus.read_io(a) as i64;
        match processor {
            0 => {}
            PPU => {
                let p = &bus.ppu;
                let mut v = vec![p.lcdc as i64, io(0xFF41), p.scy as i64, p.scx as i64, p.ly as i64, p.lyc as i64, p.bgp as i64, p.obp0 as i64, p.obp1 as i64, p.wy as i64, p.wx as i64];
                v.extend([p.mode_i32() as i64, p.dot as i64, p.window_line as i64]);
                if *bus.cgb {
                    v.extend([bus.vram_bank as i64, bus.wram_bank as i64, io(0xFF68), io(0xFF6A), if bus.double_speed { 0x80 } else { 0 }]);
                }
                return Ok(v);
            }
            APU => {
                let mut v: Vec<i64> = (0xFF10..=0xFF26u16).map(io).collect();
                v.extend([apu.powered_on as i64, apu.sequencer_step as i64]);
                return Ok(v);
            }
            TIMER => return Ok(vec![(bus.div_counter >> 8) as i64, bus.tima as i64, bus.tma as i64, bus.tac as i64]),
            PULSE1 => return Ok(pulse_values(&apu.pulse1, true)),
            PULSE2 => return Ok(pulse_values(&apu.pulse2, false)),
            WAVE => {
                let w = &apu.wave;
                return Ok(vec![w.enabled as i64, w.dac_enabled as i64, w.frequency as i64, w.volume_code as i64, w.length.counter as i64]);
            }
            NOISE => {
                let n = &apu.noise;
                return Ok(vec![n.enabled as i64, n.dac_enabled as i64, n.clock_shift as i64, n.divisor_code as i64, n.short_mode as i64, n.envelope.volume as i64, n.length.counter as i64]);
            }
            HDMA if *bus.cgb => return Ok(vec![bus.hdma_blocks_left as i64, bus.hdma_is_h_blank_driven as i64, bus.hdma_source as i64, bus.hdma_destination as i64]),
            _ => return Err(status::NOT_SUPPORTED),
        }
        let (c, f) = (&self.cpu, self.cpu.f as i64);
        Ok(vec![
            c.a as i64,
            f,
            c.bc() as i64,
            c.de() as i64,
            c.hl() as i64,
            c.sp as i64,
            c.pc as i64,
            (f >> 7) & 1,
            (f >> 6) & 1,
            (f >> 5) & 1,
            (f >> 4) & 1,
            c.ime as i64,
            c.halted as i64,
            self.bus.interrupt_enable as i64,
            self.bus.interrupt_flags as i64,
            c.cycles,
        ])
    }

    /// `count` instructions from `address`, each byte read as `space_read` reads it, decoded by `silvermillennium-sm83`.
    fn debug_disassemble(&mut self, processor: u32, space: u32, address: u32, count: u32) -> Result<Vec<Instruction>, i32> {
        if processor != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        if space as usize >= SPACES.len() {
            return Err(status::NO_SUCH_SPACE);
        }
        let mut out = Vec::new();
        if Machine::space_size(self, space) == 0 {
            return Ok(out);
        }
        let mut pc = address;
        for _ in 0..count {
            let opcode = self.read_space(space, pc as i32);
            let length = silvermillennium_sm83::length_of(opcode);
            let bytes: Vec<u8> = (0..length as u32).map(|b| self.read_space(space, pc.wrapping_add(b) as i32)).collect();
            let (low, high) = (bytes.get(1).copied().unwrap_or(0), bytes.get(2).copied().unwrap_or(0));
            let operand = match length {
                2 => low as i32,
                3 => low as i32 | (high as i32) << 8,
                _ => -1,
            };
            let reference = silvermillennium_sm83::classify(opcode, operand, pc as i32).map(|(k, t)| {
                let kind = match k {
                    silvermillennium_sm83::Reference::Call => Reference::Call,
                    silvermillennium_sm83::Reference::Read => Reference::Read,
                    silvermillennium_sm83::Reference::Write => Reference::Write,
                };
                (kind, t as u32)
            });
            out.push(Instruction {
                address: pc,
                mnemonic: silvermillennium_sm83::mnemonic_of(opcode, low),
                operands: silvermillennium_sm83::format_operand(opcode, pc as i32, low, high),
                bytes,
                reference,
            });
            pc = pc.wrapping_add(length as u32);
        }
        Ok(out)
    }

    fn debug_set_register(&mut self, processor: u32, index: u32, value: u64) -> Result<(), i32> {
        match processor {
            0 => match index {
                0 => self.cpu.a = (value & 0xFF) as u8,
                1 => self.cpu.f = (value & 0xF0) as u8,
                2 => self.cpu.set_bc((value & 0xFFFF) as u16),
                3 => self.cpu.set_de((value & 0xFFFF) as u16),
                4 => self.cpu.set_hl((value & 0xFFFF) as u16),
                5 => self.cpu.sp = (value & 0xFFFF) as u16,
                6 => self.cpu.pc = (value & 0xFFFF) as u16,
                7..=10 => {
                    let mask = [FLAG_Z, FLAG_N, FLAG_H, FLAG_C][(index - 7) as usize];
                    if value & 1 != 0 {
                        self.cpu.f |= mask;
                    } else {
                        self.cpu.f &= !mask;
                    }
                }
                11 => {
                    self.cpu.ime = value & 1 != 0;
                    self.cpu.ime_scheduled = false;
                }
                12 => {
                    let h = value & 1 != 0;
                    self.cpu.halted = h;
                    *self.bus.cpu_halted = h;
                }
                13 => self.bus.interrupt_enable = (value & 0xFF) as u8,
                14 => self.bus.interrupt_flags = (value & 0x1F) as u8,
                15 => return Err(status::READ_ONLY),
                _ => return Err(status::NOT_SUPPORTED),
            },
            PPU => match index {
                0 => self.bus.ppu.write_lcdc((value & 0xFF) as u8, &mut self.bus.interrupt_flags),
                1 => self.bus.ppu.write_stat((value & 0xFF) as u8, &mut self.bus.interrupt_flags),
                2 => self.bus.ppu.scy = (value & 0xFF) as u8,
                3 => self.bus.ppu.scx = (value & 0xFF) as u8,
                4 | 11 | 12 | 13 => return Err(status::READ_ONLY),
                5 => self.bus.ppu.write_lyc((value & 0xFF) as u8, &mut self.bus.interrupt_flags),
                6 => self.bus.ppu.bgp = (value & 0xFF) as u8,
                7 => self.bus.ppu.obp0 = (value & 0xFF) as u8,
                8 => self.bus.ppu.obp1 = (value & 0xFF) as u8,
                9 => self.bus.ppu.wy = (value & 0xFF) as u8,
                10 => self.bus.ppu.wx = (value & 0xFF) as u8,
                14 if *self.bus.cgb => self.bus.vram_bank = (value & 1) as i32,
                15 if *self.bus.cgb => self.bus.wram_bank = (value & 7) as i32,
                16 if *self.bus.cgb => self.bus.ppu.write_bg_palette_index((value & 0xFF) as u8),
                17 if *self.bus.cgb => self.bus.ppu.write_obj_palette_index((value & 0xFF) as u8),
                18 if *self.bus.cgb => {
                    self.bus.speed_switch_armed = value & 1 != 0;
                    self.bus.double_speed = value & 0x80 != 0;
                }
                _ => return Err(status::NOT_SUPPORTED),
            },
            APU => match index {
                0..=22 => self.bus.apu.write_register(0xFF10 + index as u16, (value & 0xFF) as u8),
                23 => self.bus.apu.write_register(0xFF26, if value & 1 != 0 { 0x80 } else { 0x00 }),
                24 => return Err(status::READ_ONLY),
                _ => return Err(status::NOT_SUPPORTED),
            },
            TIMER => match index {
                0 => self.bus.div_counter = ((value & 0xFF) as u16) << 8,
                1 => self.bus.tima = (value & 0xFF) as u8,
                2 => self.bus.tma = (value & 0xFF) as u8,
                3 => self.bus.tac = (value & 0x07) as u8,
                _ => return Err(status::NOT_SUPPORTED),
            },
            PULSE1 => return set_pulse_reg(&mut self.bus.apu.pulse1, true, index, value),
            PULSE2 => return set_pulse_reg(&mut self.bus.apu.pulse2, false, index, value),
            WAVE => match index {
                0 => self.bus.apu.wave.enabled = value & 1 != 0,
                1 => self.bus.apu.wave.dac_enabled = value & 1 != 0,
                2 => self.bus.apu.wave.frequency = (value & 0x7FF) as i32,
                3 => self.bus.apu.wave.volume_code = (value & 3) as i32,
                4 => self.bus.apu.wave.length.counter = (value & 0x1FF) as i32,
                _ => return Err(status::NOT_SUPPORTED),
            },
            NOISE => match index {
                0 => self.bus.apu.noise.enabled = value & 1 != 0,
                1 => self.bus.apu.noise.dac_enabled = value & 1 != 0,
                2 => self.bus.apu.noise.clock_shift = (value & 0x0F) as i32,
                3 => self.bus.apu.noise.divisor_code = (value & 0x07) as i32,
                4 => self.bus.apu.noise.short_mode = value & 1 != 0,
                5 => self.bus.apu.noise.envelope.volume = (value & 0x0F) as i32,
                6 => self.bus.apu.noise.length.counter = (value & 0xFF) as i32,
                _ => return Err(status::NOT_SUPPORTED),
            },
            HDMA if *self.bus.cgb => match index {
                0 => self.bus.hdma_blocks_left = (value & 0xFF) as i32,
                1 => self.bus.hdma_is_h_blank_driven = value & 1 != 0,
                2 => self.bus.hdma_source = (value & 0xFFFF) as u16,
                3 => self.bus.hdma_destination = (value & 0x1FFF) as u16,
                _ => return Err(status::NOT_SUPPORTED),
            },
            _ => return Err(status::NOT_SUPPORTED),
        }
        Ok(())
    }

    fn debug_disassemble_ex(&mut self, processor: u32, space: u32, address: u32, count: u32, flags: u32) -> Result<Vec<Instruction>, i32> {
        if flags != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        self.debug_disassemble(processor, space, address, count)
    }

    fn debug_set_trace(&mut self, processor_mask: u32, flags: u32) -> Result<(), i32> {
        if flags & !trace_cfg::ALL != 0 || processor_mask & !1 != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        if flags & trace_cfg::CLEAR != 0 {
            self.debug.trace_queue.clear();
        }
        self.debug.trace_mask = processor_mask;
        self.debug.trace_flags = flags & !trace_cfg::CLEAR;
        Ok(())
    }

    fn debug_trace_waiting(&self) -> Result<usize, i32> {
        Ok(self.debug.trace_queue.len())
    }

    fn debug_trace_drain(&mut self, out: &mut [TraceRecord]) -> Result<usize, i32> {
        let n = out.len().min(self.debug.trace_queue.len());
        for slot in &mut out[..n] {
            *slot = self.debug.trace_queue.pop_front().unwrap();
        }
        Ok(n)
    }

    fn debug_set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        if categories & !hw_event::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let valid_raster = match stop_scanline {
            raster::NONE => stop_dot == raster::NONE,
            raster::ANY => stop_dot >= 0,
            s if s >= 0 => stop_dot == raster::NONE || stop_dot >= 0,
            _ => false,
        };
        if !valid_raster {
            return Err(status::NOT_SUPPORTED);
        }
        self.debug.event_categories = categories;
        self.debug.stop_scanline = stop_scanline;
        self.debug.stop_dot = stop_dot;
        self.debug.raster_pending = false;
        Ok(())
    }

    fn debug_events(&self, which: u32) -> Result<&[HwEvent], i32> {
        match which {
            hw_events::LAST_FRAME => Ok(&self.debug.last_events),
            hw_events::CURRENT_FRAME => Ok(&self.debug.current_events),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    fn debug_raster(&self) -> Result<RasterPos, i32> {
        let p = &self.bus.ppu;
        let mut flags = 0u32;
        if p.ly >= 144 {
            flags |= raster::VBLANK;
        }
        if p.is_mode(PpuMode::HBlank) {
            flags |= raster::HBLANK;
        }
        if p.lcd_enabled() {
            flags |= raster::DISPLAY_ENABLED;
        }
        Ok(RasterPos {
            size: std::mem::size_of::<RasterPos>() as u32,
            flags,
            frame: self.total_frames.max(0) as u64,
            scanline: p.ly as i32,
            dot: p.dot,
            total_scanlines: TOTAL_SCANLINES as u32,
            dots_per_scanline: CYCLES_PER_SCANLINE as u32,
        })
    }

    fn debug_set_cdl(&mut self, space: u32, flags: u32) -> Result<(), i32> {
        if space as usize >= SPACES.len() {
            return Err(status::NO_SUCH_SPACE);
        }
        if flags & !cdl_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let Some(slot) = DebugState::cdl_slot(space) else {
            return Err(status::NOT_SUPPORTED);
        };
        if flags & cdl_cfg::CLEAR != 0 {
            self.debug.cdl_maps[slot].fill(0);
        }
        let armed = flags & cdl_cfg::ARM != 0;
        self.debug.cdl_armed[slot] = armed;
        if armed {
            let size = Machine::space_size(self, space);
            self.debug.cdl_maps[slot].resize(size, 0);
        }
        self.debug.refresh_cdl_any();
        Ok(())
    }

    fn debug_cdl_read(&self, space: u32) -> Result<&[u8], i32> {
        if space as usize >= SPACES.len() {
            return Err(status::NO_SUCH_SPACE);
        }
        let Some(slot) = DebugState::cdl_slot(space) else {
            return Err(status::NOT_SUPPORTED);
        };
        Ok(&self.debug.cdl_maps[slot])
    }

    fn debug_cdl_write(&mut self, space: u32, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        if space as usize >= SPACES.len() {
            return Err(status::NO_SUCH_SPACE);
        }
        if mode > cdl_write::OR {
            return Err(status::NOT_SUPPORTED);
        }
        let Some(slot) = DebugState::cdl_slot(space) else {
            return Err(status::NOT_SUPPORTED);
        };
        let size = Machine::space_size(self, space);
        if self.debug.cdl_maps[slot].len() != size {
            self.debug.cdl_maps[slot].resize(size, 0);
        }
        let start = address as usize;
        if start >= size {
            return Ok(0);
        }
        let n = data.len().min(size - start);
        if mode == cdl_write::OR {
            for (d, &s) in self.debug.cdl_maps[slot][start..start + n].iter_mut().zip(&data[..n]) {
                *d |= s;
            }
        } else {
            self.debug.cdl_maps[slot][start..start + n].copy_from_slice(&data[..n]);
        }
        Ok(n)
    }
}

emusen_native::core_exports!(
    Machine;
    phases,
    audio_peek,
    mutes,
    rom_patches,
    debug,
    debug_stack,
    debug_registers,
    debug_disassemble,
    debug_reads,
    debug_set_register,
    debug_disassemble_ex,
    debug_trace,
    debug_events,
    debug_cdl,
);
