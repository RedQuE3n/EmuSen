//! VenusRT on the stable core ABI, version 1: `Core` over the machine and `core_exports!`, its only exports since
//! 2026-10-18. See EmuSen_CoreAPI.md §18.6, VenusRT_Native.md §31 and EmuSen_Backend.md §19.9.

use emusen_native::core::*;

use crate::machine::{DSP_RATE, Machine};
use crate::state::STATE_VERSION;

/// An image shorter than one 32 KiB bank after any copier header.
pub const STATUS_IMAGE_TOO_SHORT: i32 = -9;

/// The space names, in id order; `CpuBus` and `WRAM` are the SNES system pack's, which its cheat codecs target.
pub const SPACES: [&str; 8] = ["CpuBus", "IO", "WRAM", "VRAM", "CGRAM", "OAM", "SRAM", "APURAM"];

/// The chips' spaces, ids 8 to 14, listed for a cartridge that has the chip (`spaces::GSURAM` and on).
pub const CHIP_SPACES: [&str; 7] = ["GSURAM", "GSUBUS", "SA1IRAM", "BWRAM", "SA1BUS", "DSPRAM", "DSPPRG"];

/// The pad's bits as `set_buttons` takes them: bit n is `PadButton` n.
const BUTTONS: [(Control, &str); 12] = [
    (Control::B, "B"),
    (Control::Y, "Y"),
    (Control::Select, "Select"),
    (Control::Start, "Start"),
    (Control::Up, "Up"),
    (Control::Down, "Down"),
    (Control::Left, "Left"),
    (Control::Right, "Right"),
    (Control::A, "A"),
    (Control::X, "X"),
    (Control::L, "L"),
    (Control::R, "R"),
];

/// The SA-1 catch-up setting's key and its values, instructions between catch-ups; "1" is the exact default.
pub const SA1_CATCH_UP: &str = "sa1_catch_up";
const SA1_BOUNDS: [(&str, &str); 3] = [
    ("1", "After every S-CPU instruction (exact)"),
    ("4", "Every 4 S-CPU instructions"),
    ("16", "Every 16 S-CPU instructions"),
];

/// The setting's value as the machine's bound, or None outside the schema's choices.
fn sa1_bound(value: &str) -> Option<u32> {
    SA1_BOUNDS.iter().find(|c| c.0 == value).and_then(|c| c.0.parse().ok())
}

/// Master clocks a second over a frame's: NTSC 236,250,000/11 Hz over 357,366 (262 lines of 1,364 with the short
/// line every other frame), PAL 21,281,370 Hz over 425,568 (312 lines).
const NTSC_FRAME: (u64, u64) = (236_250_000, 11 * 357_366);
const PAL_FRAME: (u64, u64) = (21_281_370, 425_568);

/// The NEC DSP images a cartridge can ask for, as `Cartridge::nec_firmware` names them, with the chip's name.
const NEC_CHIPS: [(&str, u64, &str); 7] = [
    ("dsp1", 8_192, "DSP-1"),
    ("dsp1b", 8_192, "DSP-1B"),
    ("dsp2", 8_192, "DSP-2"),
    ("dsp3", 8_192, "DSP-3"),
    ("dsp4", 8_192, "DSP-4"),
    ("st010", 53_248, "ST010"),
    ("st011", 53_248, "ST011"),
];

/// A NEC DSP cartridge's firmware as file 2, whole or as its program and data in files 2 and 3; `stem` and `size` as
/// `Cartridge::nec_firmware` names them. Never required: without it VenusRT runs its replacement, or the game without
/// its chip (VenusRT_DspHle.md §7.2). The label is the row's name on the firmware page (EmuSen_Settings_Reference.md
/// §4.89).
fn dsp(stem: &str, size: u64) -> Firmware {
    let chip = NEC_CHIPS.iter().find(|c| c.0 == stem).map_or(stem, |c| c.2);
    Firmware {
        which: 2,
        name: format!("{stem}.rom"),
        label: format!("{chip} cartridge chip"),
        size,
        required: false,
        parts: vec![vec![format!("{stem}.rom")], vec![format!("{stem}.program.rom"), format!("{stem}.data.rom")]],
        replacement: Some(replacement(stem)),
        md5: Vec::new(),
        need: stem.into(),
    }
}

/// The SPC700's boot program as file 1, never required: without it VenusRT runs its own (D-38, VenusRT_Native.md §35).
fn boot() -> Firmware {
    Firmware {
        which: 1,
        name: "spc700.rom".into(),
        label: "SNES sound chip start-up".into(),
        size: 64,
        required: false,
        parts: vec![vec!["spc700.rom".into()]],
        replacement: Some(Replacement::Accuracy {
            cost: "Games may start a fraction of a second later. Without the image, VenusRT's own boot program runs: a program reading $FFC0-$FFFF with the boot ROM mapped sees other bytes than a console's, and the upload handshake can take some cycles more (VenusRT_Native.md §35.3, §64).".into(),
        }),
        md5: Vec::new(),
        need: String::new(),
    }
}

/// What running without the image costs, chip by chip (VenusRT_DspHle.md §5.5). The first sentence is the summary the
/// firmware page shows alone, in a player's words; the rest is the detail.
fn replacement(stem: &str) -> Replacement {
    let without = |chip: &str| Replacement::None { cost: format!("VenusRT has no replacement for the {chip} yet: without the image the game runs without its chip.") };
    match stem {
        "dsp1" | "dsp1b" => {
            let first = if stem == "dsp1" { "Pilotwings plays close to how it does with your own file." } else { "Games play close to how they do with your own file, but Lock On draws no ground." };
            Replacement::Accuracy {
                cost: format!("{first} Without the image, VenusRT's open replacement for the DSP-1 runs: its ports as the chip's, Multiply, Radius, Range, the memory test and the ROM version exact, and every other command a game gives within a few units, so Super Mario Kart and the racing and baseball games play as with the image; a view tilted past about 80 degrees takes the chip's own branch, so Pilotwings' level flight draws its ground as with the image, but Lock On draws no ground (VenusRT_Native.md §52)."),
            }
        }
        "dsp2" => Replacement::Accuracy {
            cost: "Dungeon Master plays as it does with your own file. Without the image, VenusRT's open replacement for the DSP-2 runs: every command Dungeon Master gives answers as the chip does, to the cycle, and the game runs as with the image; the data ROM transfer gives zeros, the scaling command's timing is estimated, and counts beyond the chip's buffers are not reproduced (VenusRT_Native.md §42).".into(),
        },
        "st010" => Replacement::Accuracy {
            cost: "F1 ROC II plays as it does with your own file, with the other cars a little off their lines. Without the image, VenusRT's open replacement for the ST010 runs: its mailbox to the cycle, the sort, scale, distance and multiply commands exact, the angle command and the driver simulation exact but where a bearing falls on two entries of the chip's angle table, and the rotation and raster commands within one unit where the chip's sine table departs from its formula, so F1 ROC II's road is drawn as with the image and its opponents keep the image's lines within a few units; the battery file is the same on both (VenusRT_Native.md §43, §54, §57).".into(),
        },
        "dsp3" => without("DSP-3"),
        "dsp4" => Replacement::Accuracy {
            cost: "Top Gear 3000's menus work, but its races stay black. Without the image, VenusRT's open replacement for the DSP-4 runs its protocol and multiply command, but not the road and scenery commands, so Top Gear 3000 runs its menus as with the image but its race screen stays black (VenusRT_Native.md §48.3).".into(),
        },
        _ => without("ST011"),
    }
}

impl Machine {
    /// What follows a frame: the cheat pokes, then the battery RAM compared with the copy the host last saved.
    fn frame_end(&mut self) {
        for &[space, address, value, compare] in &self.pokes {
            let now = match space {
                0 => self.sys.read_value(address & 0xFF_FFFF, false),
                _ => self.sys.wram.get(address as usize & 0x1_FFFF).copied(),
            };
            if compare != flags::NO_COMPARE && now != Some(compare as u8) {
                continue;
            }
            match space {
                0 => self.sys.poke(address & 0xFF_FFFF, value as u8),
                _ => self.sys.wram[address as usize & 0x1_FFFF] = value as u8,
            }
        }
        self.refresh_st_battery();
        if self.sys.cart.header.battery() && !self.battery_changed && *self.battery_bytes() != *self.battery_copy {
            self.battery_changed = true;
            emit(event::BATTERY, 0, 0);
        }
    }

    /// The debugger's processors, named as its commands' scope words name them: the S-CPU, the SPC700 and the
    /// cartridge's own, if it has one.
    fn processors(&self) -> Vec<Processor> {
        use crate::debugger::{CPU_REGISTERS, Chip, DSP_REGISTERS, GSU_REGISTERS, SPC_REGISTERS};
        let named = |r: &[(&str, u32)]| r.iter().map(|&(n, b)| (n.to_owned(), b)).collect::<Vec<_>>();
        let mut list = vec![
            Processor { id: 0, name: "CPU".into(), pc_bits: 24, registers: named(&CPU_REGISTERS), code_space: Some(0) },
            Processor { id: 1, name: "SPC".into(), pc_bits: 16, registers: named(&SPC_REGISTERS), code_space: Some(7) },
        ];
        match self.chip() {
            Some(Chip::Sa1) => list.push(Processor { id: 2, name: "SA1".into(), pc_bits: 24, registers: named(&CPU_REGISTERS), code_space: Some(crate::spaces::SA1BUS) }),
            Some(Chip::Gsu) => list.push(Processor { id: 2, name: "GSU".into(), pc_bits: 24, registers: named(&GSU_REGISTERS), code_space: Some(crate::spaces::GSUBUS) }),
            Some(Chip::Dsp) => list.push(Processor { id: 2, name: "DSP".into(), pc_bits: 16, registers: named(&DSP_REGISTERS), code_space: Some(crate::spaces::DSPPRG) }),
            None => {}
        }
        list
    }

    /// An ST010 or ST011's battery-backed RAM, the cartridge's save (fullsnes: "680000h-6FFFFFh ST010/ST011 On-chip
    /// Battery-backed RAM"), read out byte by byte as the S-CPU sees it; empty for any other cartridge.
    fn refresh_st_battery(&mut self) {
        if let Some((dsp, _)) = self.sys.cart.dsp.as_mut().filter(|(d, _)| d.st()) {
            let n = 2 * dsp.ram().len();
            self.st_battery.resize(n, 0);
            for (i, b) in self.st_battery.iter_mut().enumerate() {
                *b = dsp.host_read(crate::chips::necdsp::Port::Ram(i), false);
            }
        }
    }

    /// Which path the SPC700's boot program and the cartridge's NEC DSP, if it has one, run on, for machine info.
    fn firmware_sources(&self) -> Vec<(u32, FirmwareSource)> {
        let boot = (1, if self.sys.apu.boot_file { FirmwareSource::File } else { FirmwareSource::Replacement });
        if !self.sys.cart.wants_dsp() && self.sys.cart.dsp.is_none() {
            return vec![boot];
        }
        let source = match self.sys.cart.dsp.as_ref().map(|(d, _)| d.tag()) {
            Some(0) => FirmwareSource::File,
            Some(_) => FirmwareSource::Replacement,
            None => FirmwareSource::Absent,
        };
        vec![boot, (2, source)]
    }

    /// The battery file's bytes: the ST01x's RAM, or the cartridge's RAM.
    fn battery_bytes(&self) -> &[u8] {
        if self.st_battery.is_empty() { &self.sys.cart.sram } else { &self.st_battery }
    }
}

impl Core for Machine {
    const CAPABILITIES: u64 = caps::RESET
        | caps::SNAPSHOT
        | caps::BATTERY_DIRTY
        | caps::ROM_PATCHES
        | caps::CHEAT_POKES
        | caps::SETTINGS
        | caps::AUDIO_PEEK
        | caps::MUTES
        | caps::PHASES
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
        Info {
            id: "venusrt".into(),
            name: "VenusRT".into(),
            display_name: Some("VenusRT (Rust)".into()),
            version: env!("CARGO_PKG_VERSION").into(),
            license: "GPL-3.0-or-later".into(),
            authors: vec!["EmuSen".into()],
            description: Some("The SNES in Rust, written from hardware documents and graded by test ROMs. Its SPC700 boot program is its own, so no firmware file is needed, and the player's spc700.rom is used in its place when present. With its own program, a program reading $FFC0-$FFFF with the boot ROM mapped sees other bytes than a console's, and the boot handshake's timing can differ by some cycles.".into()),
            systems: vec![System {
                id: "snes".into(),
                name: "Super Nintendo Entertainment System".into(),
                extensions: vec![".smc".into(), ".sfc".into()],
                regions: vec![Region::Ntsc, Region::Pal],
                controllers: vec![Controller {
                    id: "snes.pad".into(),
                    label: "SNES Controller".into(),
                    ports: vec![0, 1],
                    buttons: BUTTONS.iter().enumerate().map(|(bit, &(c, label))| Button { bit: bit as u32, control: Some(c), label: label.into() }).collect(),
                    axes: Vec::new(),
                }],
                firmware: std::iter::once(boot()).chain(NEC_CHIPS.iter().map(|&(stem, size, _)| dsp(stem, size))).collect(),
                development: false,
            }],
            deterministic: true,
            ..Info::default()
        }
    }

    /// The SA-1 catch-up bound, plan Q3's first lever, exact by default (VenusRT_Native.md §58).
    fn settings_schema() -> Vec<Setting> {
        vec![Setting {
            key: SA1_CATCH_UP.into(),
            label: "SA-1 catch-up".into(),
            help: "How often the SA-1, the second processor in Super Mario RPG, Kirby Super Star and other SA-1 games, is brought level with the console's own CPU while that CPU works outside the cartridge. Whenever the CPU touches the cartridge it is brought level at once, whatever this says.".into(),
            kind: SettingKind::Choice(SA1_BOUNDS.iter().map(|&(v, l)| Choice { value: v.into(), label: l.into(), help: None }).collect()),
            default: "1".into(),
            scope: Scope::Run,
            category: Some("Performance".into()),
            effect: Effect::Accuracy {
                cost: "The SA-1 can fall up to 4 or 16 instructions of the console's CPU behind it. Its interrupt to that CPU can arrive that much later, and the two processors' contention for ROM and BW-RAM inside that span is timed differently from the console's. Some games' internal state then differs from the exact setting's at some frames, though the pictures measured were the same. It saves about 3% of the time of Super Mario RPG's heaviest scene, and nothing in games without an SA-1.".into(),
                accurate: "1".into(),
            },
            advanced: true,
            hidden: false,
            restart: false,
        }]
    }

    fn set_settings(&mut self, settings: &Settings) -> Result<(), i32> {
        if let Some(v) = settings.get(SA1_CATCH_UP) {
            self.sys.sa1_every = sa1_bound(v).ok_or(status::BAD_SETTING)?;
        }
        Ok(())
    }

    fn firmware_for(image: &[u8]) -> Vec<Firmware> {
        // The headers' scores alone first: only an image with a NEC DSP's chipset among its candidates is loaded whole.
        let rom = if image.len() % 1024 == 512 { &image[512..] } else { image };
        if !crate::cart::candidates(rom).iter().any(|h| matches!(h.chipset, 0x03..=0x05 | 0xF6)) {
            return vec![boot()];
        }
        match crate::cart::Cartridge::new(image).and_then(|c| c.nec_firmware()) {
            Some((stem, size)) => vec![boot(), dsp(stem, size)],
            None => vec![boot()],
        }
    }

    fn status_text(code: i32) -> Option<String> {
        match code {
            STATUS_IMAGE_TOO_SHORT => Some("the image is shorter than one 32 KiB bank after any copier header".into()),
            crate::state::STATUS_OTHER_DSP_ENGINE => Some("the state was saved with the other NEC DSP engine: the player's image against VenusRT's replacement".into()),
            _ => None,
        }
    }

    fn create(request: &Create<'_>) -> Result<Self, i32> {
        let mut m = open(request.image, &request.files)?;
        if let (Some((dsp, _)), Some(file)) = (m.sys.cart.dsp.as_mut().filter(|(d, _)| d.st()), request.files.iter().find(|f| f.which == 0)) {
            for (i, &b) in file.data.iter().enumerate().take(2 * dsp.ram().len()) {
                dsp.host_write(crate::chips::necdsp::Port::Ram(i), b);
            }
        }
        m.refresh_st_battery();
        m.battery_copy = m.battery_bytes().to_vec();
        <Machine as Core>::set_settings(&mut m, &request.settings)?;
        Ok(m)
    }

    fn machine_info(&self) -> MachineInfo {
        let pal = self.sys.timing.pal;
        MachineInfo {
            system: "snes".into(),
            region: Some(if pal { Region::Pal } else { Region::Ntsc }),
            frame_rate: if pal { PAL_FRAME } else { NTSC_FRAME },
            video: Video { base_width: 256, base_height: 224, max_width: 512, max_height: 448, aspect: (4, 3), formats: vec![pixel::RGBA8888] },
            audio: Audio { rate: DSP_RATE, channels: (0..8).map(|i| format!("Voice {i}")).collect() },
            ports: vec![Port { port: 0, controller: Some("snes.pad".into()) }, Port { port: 1, controller: Some("snes.pad".into()) }],
            spaces: SPACES
                .iter()
                .chain(&CHIP_SPACES)
                .enumerate()
                .filter(|&(id, _)| id < SPACES.len() || self.chip_space_size(id as u32).is_some())
                .map(|(id, &name)| Space {
                    read_only: matches!(name, "IO" | "GSUBUS" | "SA1BUS" | "DSPPRG"),
                    cheats: matches!(name, "CpuBus" | "WRAM"),
                    reports_stores: matches!(name, "CpuBus" | "WRAM" | "SRAM" | "APURAM"),
                    reports_loads: matches!(name, "CpuBus" | "WRAM" | "SRAM" | "APURAM"),
                    ..Space::new(id as u32, name)
                })
                .collect(),
            processors: self.processors(),
            battery: vec![Battery::game(0, ".srm")],
            state: StateFormat { format: "VNRT".into(), version: STATE_VERSION as i64, loads_from: vec![17, 18, 19, 20, 21, STATE_VERSION as i64] },
            phases: vec!["emulate".into()],
            patches: Some((0, 0xFF_FFFF)),
            skip_rendering_state_neutral: true,
            firmware: self.firmware_sources(),
        }
    }

    fn reset(&mut self) -> Result<(), i32> {
        Machine::reset(self);
        Ok(())
    }

    /// The frame, with nothing of the debugger's fitted, then what follows every frame.
    fn advance(&mut self, _detail: &mut u64) -> Result<(), i32> {
        let start = std::time::Instant::now();
        self.disarm();
        self.run_frame();
        self.frame_end();
        self.debug_v120.phase_ns = start.elapsed().as_nanos().min(i64::MAX as u128) as i64;
        Ok(())
    }

    fn set_options(&mut self, flags: u32) {
        self.sys.ppu.skip = flags & 1 != 0;
    }

    fn frame_count(&self) -> i64 {
        self.total_frames()
    }

    fn phases(&self) -> Vec<i64> {
        vec![self.debug_v120.phase_ns]
    }

    fn frame_info(&self) -> FrameInfo {
        FrameInfo { aspect_num: 4, aspect_den: 3, ..FrameInfo::rgba(self.sys.ppu.frame_width as i32, self.sys.ppu.frame_height as i32) }
    }

    fn frame(&mut self) -> &[u8] {
        self.sys.ppu.picture()
    }

    fn audio_rate(&self) -> i32 {
        DSP_RATE
    }

    fn audio_buffered(&self) -> usize {
        self.samples.len()
    }

    fn drain_audio(&mut self, out: &mut [i16], max_frames: usize) -> usize {
        self.samples.drain(out, max_frames)
    }

    fn set_audio_limit(&mut self, samples: usize) {
        self.samples.set_limit(samples);
    }

    fn peek_audio(&self, out: &mut [i16]) -> usize {
        self.samples.peek(out)
    }

    fn set_mutes(&mut self, mask: u32) -> Result<(), i32> {
        self.sys.apu.dsp.mute_mask = mask as u8;
        Ok(())
    }

    fn set_buttons(&mut self, port: u32, mask: u32, changed: u32) -> Result<(), i32> {
        if port > 1 {
            return Err(status::NO_SUCH_PORT);
        }
        if let Some(pad) = self.pads.get_mut(port as usize) {
            *pad = (*pad & !(changed as u16)) | (mask as u16 & changed as u16 & 0x0FFF);
        }
        Ok(())
    }

    fn space_size(&self, space: u32) -> Result<i64, i32> {
        Ok(match space {
            0 => 0x100_0000,
            1 => self.sys.io.len() as i64,
            2 => self.sys.wram.len() as i64,
            3 => 2 * self.sys.ppu.vram.len() as i64,
            4 => 2 * self.sys.ppu.cgram.len() as i64,
            5 => self.sys.ppu.oam.len() as i64,
            6 => match self.sys.cart.dsp.as_ref().filter(|(d, _)| d.st()) {
                Some((dsp, _)) => 2 * dsp.ram().len() as i64,
                None => self.sys.cart.sram.len() as i64,
            },
            7 => self.sys.apu.ram.len() as i64,
            _ => return self.chip_space_size(space).ok_or(status::NO_SUCH_SPACE),
        })
    }

    /// CpuBus is read as the CPU would see it, but with no side effect and open bus as the MDR stands; past a
    /// space's end reads zero.
    fn space_read(&mut self, space: u32, address: u32, out: &mut [u8]) -> Result<(), i32> {
        for (i, b) in out.iter_mut().enumerate() {
            let a = address as usize + i;
            *b = match space {
                0 => self.sys.read_value(a as u32 & 0xFF_FFFF, false).unwrap_or(self.sys.mdr),
                1 => self.sys.io.get(a).copied().unwrap_or(0),
                2 => self.sys.wram.get(a).copied().unwrap_or(0),
                3 => self.sys.ppu.vram.get(a / 2).map_or(0, |w| w.to_le_bytes()[a & 1]),
                4 => self.sys.ppu.cgram.get(a / 2).map_or(0, |w| w.to_le_bytes()[a & 1]),
                5 => self.sys.ppu.oam.get(a).copied().unwrap_or(0),
                6 => match self.st_ram() {
                    Some(dsp) if a < 2 * dsp.ram().len() => dsp.host_read(crate::chips::necdsp::Port::Ram(a), false),
                    Some(_) => 0,
                    None => self.sys.cart.sram.get(a).copied().unwrap_or(0),
                },
                7 => self.sys.apu.ram.get(a).copied().unwrap_or(0),
                _ => self.chip_space_read(space, a).ok_or(status::NO_SUCH_SPACE)?,
            };
        }
        Ok(())
    }

    /// Past a space's end is dropped; CpuBus lands where the bus would take a write in memory (`System::poke`), and
    /// IO is not written from outside.
    fn space_write(&mut self, space: u32, address: u32, data: &[u8]) -> Result<(), i32> {
        for (i, &b) in data.iter().enumerate() {
            let a = address as usize + i;
            let slot = match space {
                0 => {
                    self.sys.poke(a as u32 & 0xFF_FFFF, b);
                    continue;
                }
                1 => return Err(status::READ_ONLY),
                2 => self.sys.wram.get_mut(a),
                3 | 4 => {
                    let words = if space == 3 { &mut self.sys.ppu.vram } else { &mut self.sys.ppu.cgram };
                    if let Some(w) = words.get_mut(a / 2) {
                        let mut bytes = w.to_le_bytes();
                        bytes[a & 1] = b;
                        *w = u16::from_le_bytes(bytes);
                    }
                    continue;
                }
                5 => self.sys.ppu.oam.get_mut(a),
                6 => {
                    if let Some(dsp) = self.st_ram() {
                        if a < 2 * dsp.ram().len() {
                            dsp.host_write(crate::chips::necdsp::Port::Ram(a), b);
                        }
                        continue;
                    }
                    self.sys.cart.sram.get_mut(a)
                }
                7 => self.sys.apu.ram.get_mut(a),
                _ => {
                    self.chip_space_write(space, a, b)?;
                    continue;
                }
            };
            if let Some(slot) = slot {
                *slot = b;
            }
        }
        Ok(())
    }

    fn battery(&self, which: u32) -> Result<(&[u8], u32), i32> {
        if which != 0 {
            return Err(status::BAD_FILE);
        }
        let cart = &self.sys.cart;
        let bytes = if !self.st_battery.is_empty() { &self.st_battery[..] } else if cart.header.battery() { &cart.sram[..] } else { &[] };
        Ok((bytes, flags::BATTERY_TRACKED | if self.battery_changed { flags::BATTERY_CHANGED } else { 0 }))
    }

    fn battery_saved(&mut self, which: u32) -> Result<(), i32> {
        if which != 0 {
            return Err(status::BAD_FILE);
        }
        self.battery_copy = self.battery_bytes().to_vec();
        self.battery_changed = false;
        Ok(())
    }

    /// The generated snapshot is the full state, which `state_load` reads for either kind.
    fn snapshot_size(&self) -> usize {
        self.state_size()
    }

    fn save_snapshot(&mut self, out: &mut [u8]) -> Result<usize, i32> {
        self.save_state(out).map_err(|e| emusen_native::ffi::Status::status(&e))
    }

    fn snapshot_layout(&self) -> String {
        self.layout()
    }

    fn set_rom_patches(&mut self, triples: &[u32]) -> Result<(), i32> {
        self.sys.patches = triples.chunks_exact(3).map(|t| (t[0] & 0xFF_FFFF, t[1] as u8, t[2])).collect();
        Ok(())
    }

    fn debug_hooks(&mut self) -> Option<&mut Hooks> {
        Some(&mut self.hooks)
    }

    /// Processor 0's breakpoints live in the hooks; the SPC700's and the cartridge processor's go to their probes.
    fn debug_breakpoints(&mut self, processor: u32, pairs: &[i32]) -> Result<(), i32> {
        match processor {
            0 => self.hooks.set_breakpoints(pairs),
            1 | 2 if processor == 1 || self.chip().is_some() => self.debug_breakpoints[processor as usize - 1] = pairs.chunks_exact(2).map(|p| (p[0], p[1])).collect(),
            _ => return Err(status::NOT_SUPPORTED),
        }
        Ok(())
    }

    fn debug_run_frame(&mut self, flags: u32, detail: &mut u64) -> Result<u32, i32> {
        let start = std::time::Instant::now();
        let (why, finished) = self.run_frame_debug_ex(flags, detail);
        if finished {
            self.frame_end();
        }
        self.debug_v120.phase_ns = start.elapsed().as_nanos().min(i64::MAX as u128) as i64;
        Ok(why)
    }

    fn debug_stopped(&self) -> u32 {
        self.debug_stopped
    }

    fn units(&self) -> Vec<Unit> {
        self.debug_units()
    }

    emusen_native::debug_forwarders!();

    fn debug_disassemble(&mut self, processor: u32, space: u32, address: u32, count: u32) -> Result<Vec<Instruction>, i32> {
        self.debug_disassemble_ex(processor, space, address, count, 0)
    }

    fn debug_set_register(&mut self, processor: u32, index: u32, value: u64) -> Result<(), i32> {
        self.debug_set_register_value(processor, index, value)
    }

    /// The instruction set is the space's where the space is a processor's own, else `processor`'s; honors 65816 overrides.
    fn debug_disassemble_ex(&mut self, processor: u32, space: u32, address: u32, count: u32, mode_flags: u32) -> Result<Vec<Instruction>, i32> {
        use crate::debugger::Chip;
        use crate::disasm::{gsu, spc700, upd77c25, w65816};
        use crate::spaces::{BWRAM, DSPPRG, GSUBUS, GSURAM, SA1BUS, SA1IRAM};
        use emusen_native::debug::disasm;
        #[derive(Clone, Copy, PartialEq)]
        enum Isa {
            Cpu,
            Sa1,
            Spc,
            Gsu,
            Dsp,
        }
        <Machine as Core>::space_size(self, space)?;
        let chip = self.chip();
        let isa = match (space, processor, chip) {
            (7, _, _) => Isa::Spc,
            (GSURAM | GSUBUS, _, _) => Isa::Gsu,
            (SA1BUS | SA1IRAM | BWRAM, _, _) => Isa::Sa1,
            (DSPPRG, _, _) => Isa::Dsp,
            (_, 1, _) => Isa::Spc,
            (_, 2, Some(Chip::Sa1)) => Isa::Sa1,
            (_, 2, Some(Chip::Gsu)) => Isa::Gsu,
            (_, 2, Some(Chip::Dsp)) => Isa::Dsp,
            (_, 0, _) => Isa::Cpu,
            _ => return Err(status::NOT_SUPPORTED),
        };
        const W65816_FLAGS: u32 = disasm::M8 | disasm::M16 | disasm::X8 | disasm::X16 | disasm::EMU;
        if mode_flags != 0 {
            if !matches!(isa, Isa::Cpu | Isa::Sa1)
                || mode_flags & !W65816_FLAGS != 0
                || (mode_flags & disasm::M8 != 0 && mode_flags & disasm::M16 != 0)
                || (mode_flags & disasm::X8 != 0 && mode_flags & disasm::X16 != 0)
            {
                return Err(status::NOT_SUPPORTED);
            }
        }
        let cpu = match (isa, self.sys.cart.sa1.as_ref()) {
            (Isa::Sa1, Some(s)) => s.cpu,
            _ => self.cpu,
        };
        let mut widths = w65816::Widths { m: cpu.e || cpu.p & 0x20 != 0, x: cpu.e || cpu.p & 0x10 != 0, e: cpu.e };
        if mode_flags & disasm::EMU != 0 {
            widths = w65816::Widths { m: true, x: true, e: true };
        } else if mode_flags != 0 {
            if mode_flags & (disasm::M16 | disasm::X16) != 0 {
                widths.e = false;
            }
            if mode_flags & disasm::M8 != 0 {
                widths.m = true;
            } else if mode_flags & disasm::M16 != 0 {
                widths.m = false;
            }
            if mode_flags & disasm::X8 != 0 {
                widths.x = true;
            } else if mode_flags & disasm::X16 != 0 {
                widths.x = false;
            }
        }
        let mut prefix = match self.sys.cart.gsu.as_ref() {
            Some(g) if Machine::debug_pc(self, 2) == Some(address as u64) => gsu::Prefix { alt: g.alt, b: g.b },
            _ => gsu::Prefix::default(),
        };
        let st = self.sys.cart.dsp.as_ref().is_some_and(|(d, _)| d.st());
        // The SPC700's code at $FFC0-$FFFF is the boot program while CONTROL maps it, whatever the RAM beneath holds.
        let boot = space == 7 && isa == Isa::Spc && self.sys.apu.control & 0x80 != 0;
        let machine = std::cell::RefCell::new(self);
        let read = |a: u32| {
            if boot && (0xFFC0..=0xFFFF).contains(&a) {
                return machine.borrow().sys.apu.boot[(a - 0xFFC0) as usize];
            }
            let mut byte = [0u8];
            let _ = <Machine as Core>::space_read(&mut **machine.borrow_mut(), space, a, &mut byte);
            byte[0]
        };
        let mut list = Vec::new();
        let mut at = address;
        for _ in 0..count.min(4096) {
            let i = match isa {
                Isa::Cpu | Isa::Sa1 => w65816::decode(&read, at, &mut widths, cpu.dbr),
                Isa::Spc => spc700::decode(&read, at),
                Isa::Gsu => gsu::decode(&read, at, &mut prefix),
                Isa::Dsp => upd77c25::decode(&read, at, st),
            };
            let n = i.bytes.len() as u32;
            at = match isa {
                Isa::Spc | Isa::Dsp => i.address.wrapping_add(n),
                _ => (at & 0xFF_0000) | (at.wrapping_add(n) & 0xFFFF),
            };
            list.push(i);
        }
        Ok(list)
    }

    fn debug_set_trace(&mut self, processor_mask: u32, flags: u32) -> Result<(), i32> {
        use emusen_native::debug::trace_cfg;
        if flags & !trace_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let valid_mask = if self.chip().is_some() { 0b111 } else { 0b011 };
        if processor_mask & !valid_mask != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        if flags & trace_cfg::CLEAR != 0 {
            self.debug_v120.trace_queue.clear();
        }
        self.debug_v120.trace_mask = processor_mask;
        self.debug_v120.trace_flags = flags & !trace_cfg::CLEAR;
        Ok(())
    }

    fn debug_trace_waiting(&self) -> Result<usize, i32> {
        Ok(self.debug_v120.trace_queue.len())
    }

    fn debug_trace_drain(&mut self, out: &mut [TraceRecord]) -> Result<usize, i32> {
        let n = out.len().min(self.debug_v120.trace_queue.len());
        for slot in &mut out[..n] {
            *slot = self.debug_v120.trace_queue.pop_front().unwrap();
        }
        Ok(n)
    }

    fn debug_set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        use emusen_native::debug::{hw_event, raster};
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
        self.debug_v120.event_categories = categories;
        self.debug_v120.stop_scanline = stop_scanline;
        self.debug_v120.stop_dot = stop_dot;
        Ok(())
    }

    fn debug_events(&self, which: u32) -> Result<&[HwEvent], i32> {
        self.debug_events_slice(which)
    }

    fn debug_raster(&self) -> Result<RasterPos, i32> {
        Ok(self.debug_raster_pos())
    }

    fn debug_set_cdl(&mut self, space: u32, flags: u32) -> Result<(), i32> {
        self.debug_set_cdl_space(space, flags)
    }

    fn debug_cdl_read(&self, space: u32) -> Result<&[u8], i32> {
        self.debug_cdl_slice(space)
    }

    fn debug_cdl_write(&mut self, space: u32, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        self.debug_cdl_write_space(space, address, data, mode)
    }

    /// Pokes in CpuBus (space 0) and WRAM (space 2), the spaces machine info marks for cheats.
    fn set_cheat_pokes(&mut self, quads: &[u32]) -> Result<(), i32> {
        if quads.chunks_exact(4).any(|q| q[0] != 0 && q[0] != 2) {
            detail("cheat pokes reach CpuBus and WRAM only");
            return Err(status::NO_SUCH_SPACE);
        }
        self.pokes = quads.chunks_exact(4).map(|q| [q[0], q[1], q[2], q[3]]).collect();
        Ok(())
    }
}

emusen_native::core_exports!(
    Machine;
    reset,
    audio_peek,
    mutes,
    phases,
    rom_patches,
    cheat_pokes,
    settings,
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

/// The machine from the image and the files: the battery save is file 0, clipped to the cartridge's RAM; file 1 is the
/// player's SPC700 boot image in place of VenusRT's own program (D-38); file 2 is a NEC DSP's firmware, 8,192 or 53,248
/// bytes, for a cartridge whose header names one, or its program with file 3 its data (6,144 and 2,048, or 49,152 and 4,096).
fn open(image: &[u8], files: &[File<'_>]) -> Result<Machine, i32> {
    let mut m = Machine::load_rom(image).map_err(|_| STATUS_IMAGE_TOO_SHORT)?;
    // File 1 is the player's SPC700 boot image, used in place of VenusRT's own program (D-38).
    if let Some(f) = files.iter().find(|f| f.which == 1) {
        m.attach_boot(f.data.try_into().map_err(|_| status::BAD_FILE)?);
    }
    // File 2 is the DSP's firmware whole, or its program with file 3 its data.
    let program = files.iter().find(|f| f.which == 2).map(|f| f.data);
    let data = files.iter().find(|f| f.which == 3).map(|f| f.data);
    let firmware: Option<Vec<u8>> = match (program, data) {
        (Some(p), Some(d)) => Some([p, d].concat()),
        (Some(p), None) => Some(p.to_vec()),
        (None, Some(_)) => return Err(status::BAD_FILE),
        (None, None) => None,
    };
    match firmware {
        Some(f) if !m.attach_dsp(&f) => return Err(status::BAD_FILE),
        Some(_) => {}
        None if m.sys.cart.wants_dsp() => {
            m.attach_replacement();
        }
        None => {}
    }
    for file in files {
        if file.which > 3 {
            return Err(status::BAD_FILE);
        }
        if file.which != 0 {
            continue;
        }
        let sram = &mut m.sys.cart.sram;
        let n = sram.len().min(file.data.len());
        sram[..n].copy_from_slice(&file.data[..n]);
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_refuses_what_it_cannot_take_and_the_spaces_reach_the_machine() {
        let image = crate::machine::tests::rom(&[0x80, 0xFE]);
        assert_eq!(open(&image[..0x4000], &[]).err(), Some(STATUS_IMAGE_TOO_SHORT));
        assert_eq!(open(&image, &[File { which: 1, data: &[0; 63] }]).err(), Some(status::BAD_FILE));
        assert!(open(&image, &[File { which: 1, data: &[0; 64] }]).unwrap().sys.apu.boot_file);
        assert_eq!(open(&image, &[File { which: 2, data: &[1] }]).err(), Some(status::BAD_FILE));
        assert_eq!(open(&image, &[File { which: 4, data: &[1] }]).err(), Some(status::BAD_FILE));
        let mut m = open(&image, &[File { which: 0, data: &[1, 2] }]).unwrap();
        assert_eq!(m.sys.apu.cpu.pc, 0xFFC0);
        assert_eq!(Core::space_size(&m, 0), Ok(0x100_0000));
        assert_eq!(Core::space_size(&m, 6), Ok(0));
        assert_eq!(Core::space_size(&m, 8), Err(status::NO_SUCH_SPACE));
        Core::space_write(&mut m, 2, 0x1234, &[7]).unwrap();
        let mut b = [0u8; 2];
        Core::space_read(&mut m, 0, 0x7E_1234, &mut b[..1]).unwrap();
        Core::space_read(&mut m, 0, 0x00_8000, &mut b[1..]).unwrap();
        assert_eq!(b, [7, 0x80]);
        Core::space_write(&mut m, 3, 0xFFFF, &[9]).unwrap();
        Core::space_read(&mut m, 3, 0xFFFF, &mut b[..1]).unwrap();
        assert_eq!(b[0], 9);
        Core::set_buttons(&mut m, 1, 0xFFFF, 0xFFFF).unwrap();
        assert_eq!(m.pads, [0, 0x0FFF]);
    }

    fn machine() -> Machine {
        let mut image = crate::machine::tests::rom(&[0x80, 0xFE]);
        (image[0x7FD6], image[0x7FD8]) = (0x02, 0x03);
        let request = Create { image: &image, settings: Settings::default(), files: Vec::new(), pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None };
        <Machine as Core>::create(&request).unwrap()
    }

    fn state(m: &Machine) -> Vec<u8> {
        let mut v = vec![0; m.state_size()];
        m.save_state(&mut v).unwrap();
        v
    }

    fn named(title: &[u8], chipset: u8) -> Vec<String> {
        let mut image = crate::machine::tests::rom(&[]);
        image[0x7FC0..0x7FD5].fill(b' ');
        image[0x7FC0..0x7FC0 + title.len()].copy_from_slice(title);
        image[0x7FD6] = chipset;
        <Machine as Core>::firmware_for(&image).iter().map(|f| format!("{} {} {}", f.which, f.name, f.size)).collect()
    }

    // The NEC DSP named from the header and title by fullsnes's list of games; nothing for a game without one (D-38).
    #[test]
    fn the_firmware_is_named_from_the_header_and_title() {
        assert_eq!(named(b"SUPER MARIO WORLD", 0x02), ["1 spc700.rom 64"]);
        assert_eq!(named(b"PILOTWINGS", 0x03), ["1 spc700.rom 64", "2 dsp1.rom 8192"]);
        assert_eq!(named(b"SUPER MARIO KART", 0x05)[1], "2 dsp1b.rom 8192");
        assert_eq!(named(b"DUNGEON MASTER", 0x03)[1], "2 dsp2.rom 8192");
        assert_eq!(named(b"TOP GEAR 3000", 0x03)[1], "2 dsp4.rom 8192");
        assert_eq!(named(b"F1 ROC II", 0xF6)[1], "2 st010.rom 53248");
        assert_eq!(named(b"MORITA SHOGI", 0xF6)[1], "2 st011.rom 53248");
        assert!(<Machine as Core>::info().systems[0].firmware.iter().all(|f| f.which >= 1));
    }

    // Core info lists the boot program and each NEC chip a cartridge can name, as the firmware page shows them
    // (EmuSen_Settings_Reference.md §4.89): a row a game's own answer repeats, and a cost that opens on one sentence.
    #[test]
    fn core_info_lists_every_image_a_game_can_name_with_a_summary_first() {
        let listed = <Machine as Core>::info().systems[0].firmware.clone();
        let names: Vec<&str> = listed.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["spc700.rom", "dsp1.rom", "dsp1b.rom", "dsp2.rom", "dsp3.rom", "dsp4.rom", "st010.rom", "st011.rom"]);
        for (title, chipset) in [(&b"PILOTWINGS"[..], 0x03), (b"SUPER MARIO KART", 0x05), (b"DUNGEON MASTER", 0x03), (b"SD GUNDAM GX", 0x03), (b"TOP GEAR 3000", 0x03), (b"F1 ROC II", 0xF6), (b"MORITA SHOGI", 0xF6)] {
            let mut image = crate::machine::tests::rom(&[]);
            image[0x7FC0..0x7FD5].fill(b' ');
            image[0x7FC0..0x7FC0 + title.len()].copy_from_slice(title);
            image[0x7FD6] = chipset;
            for asked in <Machine as Core>::firmware_for(&image) {
                let row = listed.iter().find(|f| f.name == asked.name).expect("a game's image is in core info");
                assert_eq!((&row.label, row.size, &row.parts, &row.replacement), (&asked.label, asked.size, &asked.parts, &asked.replacement));
            }
        }
        for f in &listed {
            match f.replacement.as_ref().unwrap() {
                Replacement::Accuracy { cost } => {
                    let first = cost.split(". ").next().unwrap();
                    assert!(first.len() < 100 && !first.contains("VenusRT") && !first.contains('$') && cost.len() > first.len() + 2, "{}: {first}", f.name);
                }
                Replacement::None { cost } => assert!(cost.contains("no replacement"), "{}", f.name),
                Replacement::Exact => {}
            }
        }
    }

    // The SA-1 catch-up setting: exact by default, refused outside its choices, and under a bound the SA-1 left behind
    // while the S-CPU runs from WRAM, caught up at the frame's end and on every instruction of a debugger's frame.
    #[test]
    fn the_sa1_catch_up_bound_defers_only_outside_the_board_and_the_debugger() {
        for s in <Machine as Core>::settings_schema() {
            s.check().unwrap();
        }
        // LDA #$80, STA $0000, LDA #$FE, STA $0001, JMP $0000: a BRA to itself in WRAM.
        let mut image = crate::machine::tests::rom(&[0xA9, 0x80, 0x8D, 0x00, 0x00, 0xA9, 0xFE, 0x8D, 0x01, 0x00, 0x4C, 0x00, 0x00]);
        (image[0x7FD5], image[0x7FD6], image[0x7FD8]) = (0x23, 0x34, 0x03);
        let make = |text: &[u8]| <Machine as Core>::create(&Create { image: &image, settings: Settings::parse(text).unwrap(), files: Vec::new(), pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None });
        assert_eq!(make(b"").unwrap().sys.sa1_every, 1);
        assert_eq!(make(b"sa1_catch_up=3").err(), Some(status::BAD_SETTING));
        let lag = |m: &mut Machine| {
            while m.cpu.pc >= 0x8000 {
                m.step();
            }
            for _ in 0..3 {
                m.step();
            }
            m.sys.timing.clock - m.sys.cart.sa1.as_ref().unwrap().clock.min(m.sys.timing.clock)
        };
        assert_eq!(lag(&mut make(b"sa1_catch_up=1").unwrap()), 0);
        let mut bound = make(b"sa1_catch_up=16").unwrap();
        assert!(lag(&mut bound) > 0);
        bound.run_frame();
        assert!(bound.sys.cart.sa1.as_ref().unwrap().clock >= bound.sys.timing.clock && bound.sys.sa1_since == 0);
        bound.debug_open = Some(bound.sys.timing.frame);
        assert_eq!(lag(&mut bound), 0);
        <Machine as Core>::set_settings(&mut bound, &Settings::parse(b"sa1_catch_up=4").unwrap()).unwrap();
        assert_eq!(bound.sys.sa1_every, 4);
    }

    // A DSP's firmware whole as file 2, or as its program in file 2 and its data in file 3; the data alone is refused.
    #[test]
    fn a_dsp_firmware_comes_whole_or_in_two_parts() {
        let mut image = crate::machine::tests::rom(&[0x80, 0xFE]);
        image[0x7FD6] = 0x03;
        let (program, data) = (vec![0u8; 6_144], vec![0u8; 2_048]);
        let make = |files: Vec<File<'_>>| <Machine as Core>::create(&Create { image: &image, settings: Settings::default(), files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None });
        let whole = [program.as_slice(), data.as_slice()].concat();
        assert!(make(vec![File { which: 2, data: &whole }]).unwrap().sys.cart.dsp.is_some());
        assert!(make(vec![File { which: 2, data: &program }, File { which: 3, data: &data }]).unwrap().sys.cart.dsp.is_some());
        assert_eq!(make(vec![File { which: 3, data: &data }]).err(), Some(status::BAD_FILE));
    }

    fn dsp_cartridge(title: &[u8], chipset: u8) -> Vec<u8> {
        let mut image = crate::machine::tests::rom(&[0x80, 0xFE]);
        image[0x7FC0..0x7FD5].fill(b' ');
        image[0x7FC0..0x7FC0 + title.len()].copy_from_slice(title);
        image[0x7FD6] = chipset;
        image
    }

    fn create(image: &[u8], files: Vec<File<'_>>) -> Result<Machine, i32> {
        <Machine as Core>::create(&Create { image, settings: Settings::default(), files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None })
    }

    // VenusRT_DspHle.md §7: no file is required, each entry names its replacement's effect, and create picks the
    // engine from whether file 2 came; machine info says which path runs.
    #[test]
    fn a_dsp_game_runs_without_its_image_on_the_replacement_or_without_its_chip() {
        for title in [&b"SUPER MARIO KART"[..], b"PILOTWINGS", b"DUNGEON MASTER", b"TOP GEAR 3000"] {
            let list = <Machine as Core>::firmware_for(&dsp_cartridge(title, 0x03));
            assert!(list.iter().all(|f| !f.required && f.replacement.is_some()));
            let doc = emusen_native::core::desc::firmware_json(&list);
            assert_eq!(emusen_core_schema::validate(emusen_native::core::schema::FIRMWARE, &doc), Vec::<String>::new());
        }
        assert!(matches!(<Machine as Core>::firmware_for(&dsp_cartridge(b"TOP GEAR 3000", 0x03))[1].replacement, Some(Replacement::Accuracy { .. })));
        assert!(<Machine as Core>::info().systems[0].firmware.iter().all(|f| !f.required && f.replacement.is_some()));
        let kart = create(&dsp_cartridge(b"SUPER MARIO KART", 0x05), Vec::new()).unwrap();
        assert_eq!(kart.sys.cart.dsp.as_ref().map(|(d, _)| d.tag()), Some(1));
        assert_eq!(Core::machine_info(&kart).firmware, vec![(1, FirmwareSource::Replacement), (2, FirmwareSource::Replacement)]);
        assert!(!Core::machine_info(&kart).processors.iter().any(|p| p.name == "DSP"));
        let image = vec![0u8; 8192];
        let lle = create(&dsp_cartridge(b"SUPER MARIO KART", 0x05), vec![File { which: 2, data: &image }]).unwrap();
        assert_eq!(Core::machine_info(&lle).firmware, vec![(1, FirmwareSource::Replacement), (2, FirmwareSource::File)]);
        let tg = create(&dsp_cartridge(b"TOP GEAR 3000", 0x03), Vec::new()).unwrap();
        assert_eq!(tg.sys.cart.dsp.as_ref().map(|(d, _)| d.tag()), Some(1));
        assert_eq!(Core::machine_info(&tg).firmware, vec![(1, FirmwareSource::Replacement), (2, FirmwareSource::Replacement)]);
        let gundam = create(&dsp_cartridge(b"SD GUNDAM GX", 0x03), Vec::new()).unwrap();
        assert!(gundam.sys.cart.dsp.is_none());
        assert_eq!(Core::machine_info(&gundam).firmware, vec![(1, FirmwareSource::Replacement), (2, FirmwareSource::Absent)]);
        assert_eq!(Core::machine_info(&machine()).firmware, vec![(1, FirmwareSource::Replacement)]);
    }

    // EmuSen_Firmware.md §0: a 64-byte file 1 is the player's boot image, mapped at $FFC0-$FFFF in place of VenusRT's
    // own program and kept across reset; a synthetic image here, which parks the SPC700 at its own vector.
    #[test]
    fn the_players_boot_image_replaces_the_open_program() {
        let mut image = [0u8; 64];
        image[0] = 0x2F;
        image[1] = 0xFE;
        (image[62], image[63]) = (0xC0, 0xFF);
        let rom = crate::machine::tests::rom(&[0x80, 0xFE]);
        let mut m = create(&rom, vec![File { which: 1, data: &image }]).unwrap();
        assert_eq!(Core::machine_info(&m).firmware, vec![(1, FirmwareSource::File)]);
        Core::advance(&mut m, &mut 0).unwrap();
        assert_eq!(m.sys.apu.cpu.pc, 0xFFC0, "the image's loop at its vector");
        let mut b = [0u8; 2];
        Core::space_read(&mut m, 0, 0x2140, &mut b).unwrap();
        assert_ne!(b, [0xAA, 0xBB], "VenusRT's own program would have signalled ready");
        Core::reset(&mut m).unwrap();
        assert!(m.sys.apu.boot_file && m.sys.apu.boot == image);
        assert!(!create(&rom, Vec::new()).unwrap().sys.apu.boot_file);
    }

    // VenusRT_Native.md §43: the ST010's battery file is its RAM on either engine, so a file one engine wrote is the
    // RAM the other runs from; the image's engine runs only with an image (EMUSEN_VENUSRT_FIRMWARE).
    #[test]
    fn the_st010_battery_file_reads_alike_on_either_engine() {
        let cart = dsp_cartridge(b"F1 ROC II", 0xF6);
        let file: Vec<u8> = (0..4096u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        let hle = create(&cart, vec![File { which: 0, data: &file }]).unwrap();
        assert_eq!(hle.sys.cart.dsp.as_ref().map(|(d, _)| d.tag()), Some(1));
        assert_eq!(hle.battery_bytes(), &file[..]);
        let Some(image) = crate::chips::dsporacle::firmware("st010") else { return };
        let lle = create(&cart, vec![File { which: 0, data: hle.battery_bytes() }, File { which: 2, data: &image }]).unwrap();
        assert_eq!(lle.sys.cart.dsp.as_ref().map(|(d, _)| d.tag()), Some(0));
        assert_eq!(lle.battery_bytes(), hle.battery_bytes());
        let again = create(&cart, vec![File { which: 0, data: lle.battery_bytes() }]).unwrap();
        assert_eq!(again.battery_bytes(), &file[..]);
    }

    // VenusRT_Native.md §48.1: version 20 is stage 8's; a replacement's state from before 21 is refused with VERSION,
    // since its layout cannot be told from that version alone.
    #[test]
    fn a_replacement_state_before_version_21_is_refused() {
        let cart = dsp_cartridge(b"DUNGEON MASTER", 0x03);
        let mut m = create(&cart, Vec::new()).unwrap();
        Core::advance(&mut m, &mut 0).unwrap();
        let mut old = state(&m);
        old[4..8].copy_from_slice(&20i32.to_le_bytes());
        let err = m.load_state(&old).unwrap_err();
        assert_eq!(emusen_native::ffi::Status::status(&err), emusen_native::ffi::status::VERSION);
    }

    // VenusRT_Native.md §49.5: the DSP-1 replacement's state gained the projection at 22, so one of 21 is refused.
    #[test]
    fn a_dsp1_replacement_state_before_version_22_is_refused() {
        let cart = dsp_cartridge(b"SUPER MARIO KART", 0x05);
        let mut m = create(&cart, Vec::new()).unwrap();
        Core::advance(&mut m, &mut 0).unwrap();
        let mut old = state(&m);
        old[4..8].copy_from_slice(&21i32.to_le_bytes());
        let err = m.load_state(&old).unwrap_err();
        assert_eq!(emusen_native::ffi::Status::status(&err), emusen_native::ffi::status::VERSION);
    }

    // A state names the engine that wrote it, and the other engine refuses it with its own status.
    #[test]
    fn a_state_is_refused_by_the_other_dsp_engine() {
        let cart = dsp_cartridge(b"SUPER MARIO KART", 0x05);
        let mut hle = create(&cart, Vec::new()).unwrap();
        Core::advance(&mut hle, &mut 0).unwrap();
        let saved = state(&hle);
        assert!(hle.layout().contains(" Coprocessor.DspEngine\n") && hle.layout().contains(" Coprocessor.DspHle\n"), "{}", hle.layout());
        let mut again = create(&cart, Vec::new()).unwrap();
        again.load_state(&saved).unwrap();
        assert_eq!(state(&again), saved);
        let image = vec![0u8; 8192];
        let mut lle = create(&cart, vec![File { which: 2, data: &image }]).unwrap();
        let err = lle.load_state(&saved).unwrap_err();
        assert_eq!(emusen_native::ffi::Status::status(&err), crate::state::STATUS_OTHER_DSP_ENGINE);
        assert!(<Machine as Core>::status_text(crate::state::STATUS_OTHER_DSP_ENGINE).is_some());
    }

    // RESET: the CPU at its vector again, the memories and the frame count kept.
    #[test]
    fn reset_starts_the_machine_again_and_keeps_its_memories() {
        let mut m = machine();
        for _ in 0..3 {
            Core::advance(&mut m, &mut 0).unwrap();
        }
        m.sys.wram[0x100] = 0x42;
        m.sys.cart.sram[3] = 0x24;
        m.sys.apu.ram[0x400] = 0x99;
        Core::reset(&mut m).unwrap();
        assert_eq!((m.cpu.pbr, m.cpu.pc, m.cpu.e), (0, 0x8000, true));
        assert_eq!((m.sys.wram[0x100], m.sys.cart.sram[3], m.sys.apu.ram[0x400], Core::frame_count(&m)), (0x42, 0x24, 0x99, 3));
        Core::advance(&mut m, &mut 0).unwrap();
        assert_eq!(Core::frame_count(&m), 4);
    }

    // BATTERY_DIRTY: a change to the battery RAM is reported until the host says it saved it.
    #[test]
    fn a_battery_change_is_tracked_until_saved() {
        let mut m = machine();
        Core::advance(&mut m, &mut 0).unwrap();
        assert_eq!(Core::battery(&m, 0).unwrap().1, flags::BATTERY_TRACKED);
        Core::space_write(&mut m, 0, 0x70_0001, &[1]).unwrap();
        Core::advance(&mut m, &mut 0).unwrap();
        assert_eq!(Core::battery(&m, 0).unwrap().1, flags::BATTERY_TRACKED | flags::BATTERY_CHANGED);
        Core::battery_saved(&mut m, 0).unwrap();
        Core::advance(&mut m, &mut 0).unwrap();
        assert_eq!(Core::battery(&m, 0).unwrap().1, flags::BATTERY_TRACKED);
    }

    // ROM_PATCHES: a patch answers for the cartridge, with or without its compare value, never for WRAM.
    #[test]
    fn rom_patches_answer_for_the_cartridge_only() {
        let mut m = machine();
        Core::set_rom_patches(&mut m, &[0x00_8001, 0x55, flags::NO_COMPARE, 0x00_8002, 0x66, 0x12, 0x7E_0000, 0x77, flags::NO_COMPARE]).unwrap();
        assert_eq!(m.sys.read_value(0x00_8001, false), Some(0x55));
        assert_eq!(m.sys.read_value(0x80_8001, false), Some(0xFE));
        assert_eq!(m.sys.read_value(0x00_8002, false), Some(0xEA));
        assert_eq!(m.sys.read_value(0x7E_0000, false), Some(0));
        Core::set_rom_patches(&mut m, &[]).unwrap();
        assert_eq!(m.sys.read_value(0x00_8001, false), Some(0xFE));
    }

    // CHEAT_POKES: applied at each frame's end, a compare value holding a poke until the byte matches it.
    #[test]
    fn cheat_pokes_land_at_the_frames_end() {
        let mut m = machine();
        Core::set_cheat_pokes(&mut m, &[2, 0x10, 0x63, flags::NO_COMPARE, 0, 0x7E_0011, 0x64, 0x01, 0, 0x70_0002, 0x65, flags::NO_COMPARE]).unwrap();
        Core::advance(&mut m, &mut 0).unwrap();
        assert_eq!((m.sys.wram[0x10], m.sys.wram[0x11], m.sys.cart.sram[2]), (0x63, 0, 0x65));
        assert_eq!(Core::set_cheat_pokes(&mut m, &[3, 0, 0, flags::NO_COMPARE]), Err(status::NO_SUCH_SPACE));
    }

    // An ST010's battery is its on-chip RAM, read from file 0 and reported byte by byte as the S-CPU sees it at $68:0000.
    #[test]
    fn an_st01x_battery_is_its_on_chip_ram() {
        let mut image = crate::machine::tests::rom(&[0x80, 0xFE]);
        image[0x7FD6] = 0xF6;
        let firmware = vec![0u8; 53_248];
        let saved: Vec<u8> = (0..4096).map(|i| (i * 5 + 1) as u8).collect();
        let files = vec![File { which: 0, data: &saved }, File { which: 2, data: &firmware }];
        let mut m = <Machine as Core>::create(&Create { image: &image, settings: Settings::default(), files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None }).unwrap();
        assert_eq!(Core::battery(&m, 0).unwrap(), (&saved[..], flags::BATTERY_TRACKED));
        assert_eq!(m.sys.read_value(0x68_0003, false), Some(saved[3]));
        Core::space_write(&mut m, 0, 0x68_0003, &[0xEE]).unwrap();
        Core::advance(&mut m, &mut 0).unwrap();
        let (bytes, f) = Core::battery(&m, 0).unwrap();
        assert_eq!((bytes[3], f), (0xEE, flags::BATTERY_TRACKED | flags::BATTERY_CHANGED));
    }

    // DEBUG_DISASSEMBLE: the space picks the instruction set where it is a processor's own, else the processor does.
    #[test]
    fn disassembly_goes_by_the_space_and_the_processor() {
        let mut m = machine();
        let text = |m: &mut Machine, processor: u32, space: u32, at: u32| {
            Core::debug_disassemble(m, processor, space, at, 2).map(|l| l.iter().map(|i| format!("{:06X} {} {}", i.address, i.mnemonic, i.operands).trim_end().to_owned()).collect::<Vec<_>>())
        };
        assert_eq!(text(&mut m, 0, 0, 0x00_8000).unwrap(), ["008000 BRA $8000", "008002 NOP"]);
        Core::space_write(&mut m, 7, 0x0200, &[0xE8, 0x12, 0x3F, 0x00, 0x03]).unwrap();
        assert_eq!(text(&mut m, 0, 7, 0x0200).unwrap(), ["000200 MOV A,#$12", "000202 CALL !$0300"]);
        assert_eq!(text(&mut m, 1, 7, 0xFFC0).unwrap()[0], "00FFC0 MOV X,#$EF");
        Core::space_write(&mut m, 2, 0x0100, &[0xE8, 0x12, 0xEA]).unwrap();
        assert_eq!(text(&mut m, 0, 2, 0x0100).unwrap(), ["000100 INX", "000101 ORA ($EA)"]);
        assert_eq!(text(&mut m, 1, 2, 0x0100).unwrap()[0], "000100 MOV A,#$12");
        assert_eq!(text(&mut m, 2, 2, 0x0100), Err(status::NOT_SUPPORTED));
        assert_eq!(text(&mut m, 0, 99, 0), Err(status::NO_SUCH_SPACE));
    }

    // SNAPSHOT: the full state under kind 1.
    #[test]
    fn the_snapshot_is_the_state() {
        let mut m = machine();
        Core::advance(&mut m, &mut 0).unwrap();
        let mut snap = vec![0; Core::snapshot_size(&m)];
        assert_eq!(Core::save_snapshot(&mut m, &mut snap), Ok(snap.len()));
        assert_eq!(snap, state(&m));
    }

    // A cheat's CpuBus poke lands in WRAM through its mirror and in the cartridge's SRAM; one at an I/O register, the
    // APU's ports or ROM changes nothing in the state.
    #[test]
    fn cpu_bus_pokes_land_in_memory_and_nowhere_else() {
        let mut m = machine();
        Core::space_write(&mut m, 0, 0x00_1234, &[7]).unwrap();
        Core::space_write(&mut m, 0, 0x70_0010, &[9]).unwrap();
        Core::space_write(&mut m, 0, 0x7F_0001, &[5]).unwrap();
        assert_eq!((m.sys.wram[0x1234], m.sys.cart.sram[0x10], m.sys.wram[0x1_0001]), (7, 9, 5));
        let before = state(&m);
        for a in [0x00_2100u32, 0x00_2140, 0x00_4200, 0x00_420B, 0x00_4300, 0x00_8000, 0x80_FFFF] {
            Core::space_write(&mut m, 0, a, &[0xFF]).unwrap();
        }
        assert_eq!(state(&m), before);
        let info = m.machine_info();
        assert_eq!((info.spaces[0].name.as_str(), info.spaces[2].name.as_str()), ("CpuBus", "WRAM"));
        assert!(info.spaces[0].cheats && info.spaces[2].cheats && info.spaces[1].read_only);
    }

    #[test]
    fn units_and_debug_set_register_cover_cpu_spc_and_ppu_registers() {
        use crate::debugger::{UNIT_APU, UNIT_CPU_IO, UNIT_DMA, UNIT_PPU};
        let mut m = machine();
        let units = Core::units(&m);
        let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["PPU", "APU", "DMA", "CPU-IO"]);
        for u in &units {
            assert_eq!(Core::debug_registers(&m, u.id).unwrap().len(), u.registers.len(), "{}", u.name);
        }
        let ppu = units.iter().find(|u| u.name == "PPU").unwrap();
        for required in [
            "INIDISP", "OBSEL", "BGMODE", "BG1SC", "BG2SC", "BG3SC", "BG4SC", "BG12NBA", "BG34NBA",
            "BG1HOFS", "BG1VOFS", "BG2HOFS", "BG2VOFS", "BG3HOFS", "BG3VOFS", "BG4HOFS", "BG4VOFS",
            "TM", "TS", "CGWSEL", "CGADSUB",
        ] {
            assert!(ppu.registers.iter().any(|(n, _)| n == required), "missing PPU reg {required}");
        }
        // CPU and SPC register writes with width masking.
        Core::debug_set_register(&mut m, 0, 0, 0x1_2345).unwrap();
        assert_eq!(Core::debug_registers(&m, 0).unwrap()[0], 0x2345);
        Core::debug_set_register(&mut m, 1, 0, 0x1AB).unwrap();
        assert_eq!(Core::debug_registers(&m, 1).unwrap()[0], 0xAB);
        // PPU unit register write and read-only rejection.
        let bgmode_idx = ppu.registers.iter().position(|(n, _)| n == "BGMODE").unwrap() as u32;
        let tm_idx = ppu.registers.iter().position(|(n, _)| n == "TM").unwrap() as u32;
        let hofs_idx = ppu.registers.iter().position(|(n, _)| n == "BG1HOFS").unwrap() as u32;
        let stat77_idx = ppu.registers.iter().position(|(n, _)| n == "STAT77").unwrap() as u32;
        Core::debug_set_register(&mut m, UNIT_PPU, bgmode_idx, 0x09).unwrap();
        Core::debug_set_register(&mut m, UNIT_PPU, tm_idx, 0x15).unwrap();
        Core::debug_set_register(&mut m, UNIT_PPU, hofs_idx, 0x123).unwrap();
        let ppu_vals = Core::debug_registers(&m, UNIT_PPU).unwrap();
        assert_eq!((ppu_vals[bgmode_idx as usize], ppu_vals[tm_idx as usize], ppu_vals[hofs_idx as usize]), (0x09, 0x15, 0x123));
        assert_eq!(Core::debug_set_register(&mut m, UNIT_PPU, stat77_idx, 0), Err(status::READ_ONLY));
        assert_eq!(Core::debug_set_register(&mut m, UNIT_APU, 15, 0), Err(status::READ_ONLY));
        assert_eq!(Core::debug_set_register(&mut m, UNIT_DMA, 2, 0), Err(status::READ_ONLY));
        assert_eq!(Core::debug_set_register(&mut m, UNIT_CPU_IO, 5, 0), Err(status::READ_ONLY));
        assert_eq!(Core::debug_set_register(&mut m, 99, 0, 0), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_set_register(&mut m, UNIT_PPU, 999, 0), Err(status::NOT_SUPPORTED));
    }

    #[test]
    fn disassemble_ex_honors_65816_width_overrides_and_refuses_invalid_flags() {
        use emusen_native::debug::disasm;
        // LDA #$1234 (A9 34 12) + LDX #$5678 (A2 78 56) in WRAM.
        let mut m = machine();
        Core::space_write(&mut m, 2, 0x0100, &[0xA9, 0x34, 0x12, 0xA2, 0x78, 0x56]).unwrap();
        let m8 = Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 1, disasm::M8).unwrap();
        assert_eq!((m8[0].bytes.len(), m8[0].operands.as_str()), (2, "#$34"));
        let m16x16 = Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 2, disasm::M16 | disasm::X16).unwrap();
        assert_eq!((m16x16[0].bytes.len(), m16x16[0].operands.as_str()), (3, "#$1234"));
        assert_eq!((m16x16[1].bytes.len(), m16x16[1].operands.as_str()), (3, "#$5678"));
        let emu = Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 1, disasm::EMU).unwrap();
        assert_eq!((emu[0].bytes.len(), emu[0].operands.as_str()), (2, "#$34"));
        assert_eq!(Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 1, disasm::M8 | disasm::M16).err(), Some(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 1, disasm::ARM).err(), Some(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_disassemble_ex(&mut m, 1, 7, 0xFFC0, 1, disasm::M8).err(), Some(status::NOT_SUPPORTED));
    }

    #[test]
    fn trace_ring_captures_cpu_and_spc_with_stop_ring_and_memory_regs() {
        use emusen_native::debug::{run, stop, trace_cfg, trace_rec};
        // JSR $8010; BRA $8000 / $8010: LDA #$5A; STA $0020; RTS
        let mut image = crate::machine::tests::rom(&[0x20, 0x10, 0x80, 0x80, 0xFB]);
        image[0x10..0x16].copy_from_slice(&[0xA9, 0x5A, 0x8D, 0x20, 0x00, 0x60]);
        let mut m = create(&image, Vec::new()).unwrap();
        m.hooks.capacity = 32;
        Core::debug_set_trace(&mut m, 0b11, trace_cfg::CLEAR | trace_cfg::MEMORY | trace_cfg::REGISTERS).unwrap();
        let mut detail = 0;
        let why = Core::debug_run_frame(&mut m, 0, &mut detail).unwrap();
        assert_ne!(why & stop::RING, 0, "trace ring should stop frame when full");
        let waiting = Core::debug_trace_waiting(&m).unwrap();
        assert!(waiting >= 32, "waiting={waiting}");
        let mut recs = vec![TraceRecord::default(); waiting];
        let drained = Core::debug_trace_drain(&mut m, &mut recs).unwrap();
        assert_eq!(drained, waiting);
        assert_eq!(Core::debug_trace_waiting(&m).unwrap(), 0);
        assert!(recs.iter().any(|r| r.processor == 0 && r.pc == 0x8000 && (r.flags & trace_rec::CALL != 0) && r.reg_count == 8 && r.scanline >= 0 && r.dot >= 0));
        assert!(recs.iter().any(|r| r.processor == 0 && r.pc == 0x8012 && (r.flags & trace_rec::MEM_WRITE != 0) && r.mem_addr == 0x0020 && r.mem_value == 0x5A));
        assert!(recs.iter().any(|r| r.processor == 1), "SPC700 records should be captured");
        // Verify trace config persists across reset.
        Core::reset(&mut m).unwrap();
        let why2 = Core::debug_run_frame(&mut m, run::UNCHECKED, &mut detail).unwrap();
        assert_ne!(why2 & stop::RING, 0);
    }

    #[test]
    fn hw_events_and_raster_stops_halt_at_exact_scanline_and_dot() {
        use emusen_native::debug::{hw_event, hw_events, raster, run, stop};
        // Write INIDISP=$0F, VMAIN=$80, VRAM=$1234, CGRAM=$001F, OAM=$42, APUIO0=$CC, then loop.
        let prog = [
            0xA9, 0x8F, 0x8D, 0x00, 0x21, // INIDISP = forced blank
            0xA9, 0x80, 0x8D, 0x15, 0x21, // VMAIN = $80
            0xA9, 0x34, 0x8D, 0x18, 0x21, // VMDATAL
            0xA9, 0x12, 0x8D, 0x19, 0x21, // VMDATAH
            0x9C, 0x21, 0x21, 0xA9, 0x1F, 0x8D, 0x22, 0x21, 0x9C, 0x22, 0x21, // CGDATA
            0xA9, 0x42, 0x8D, 0x04, 0x21, // OAMDATA
            0xA9, 0xCC, 0x8D, 0x40, 0x21, // APUIO0
            0xA9, 0x0F, 0x8D, 0x00, 0x21, // INIDISP = display on
            0x80, 0xFE, // BRA $
        ];
        let mut m = create(&crate::machine::tests::rom(&prog), Vec::new()).unwrap();
        let all = hw_event::PPU_WRITE | hw_event::VRAM_WRITE | hw_event::PALETTE_WRITE | hw_event::OAM_WRITE | hw_event::APU;
        // Stop at scanline 20, dot 100.
        Core::debug_set_events(&mut m, all, 20, 100).unwrap();
        let mut detail = 0;
        let why = Core::debug_run_frame(&mut m, 0, &mut detail).unwrap();
        assert_eq!(why, stop::SCANLINE | stop::DOT);
        let rpos = Core::debug_raster(&m).unwrap();
        assert_eq!((rpos.scanline, rpos.total_scanlines, rpos.dots_per_scanline), (20, 262, 340));
        assert!(rpos.dot >= 100 && rpos.dot < 140, "dot={}", rpos.dot);
        assert_eq!(detail, ((rpos.scanline as u64) << 32) | (rpos.dot as u64));
        assert!(rpos.flags & raster::DISPLAY_ENABLED != 0);
        let cur = Core::debug_events(&m, hw_events::CURRENT_FRAME).unwrap();
        assert!(cur.iter().any(|e| e.category == hw_event::PPU_WRITE && e.address == 0x2100));
        assert!(cur.iter().any(|e| e.category == hw_event::VRAM_WRITE));
        assert!(cur.iter().any(|e| e.category == hw_event::PALETTE_WRITE));
        assert!(cur.iter().any(|e| e.category == hw_event::OAM_WRITE));
        assert!(cur.iter().any(|e| e.category == hw_event::APU));
        // Stop at scanline 40 (dot = NONE), then any scanline dot 200, then finish frame.
        Core::debug_set_events(&mut m, all, 40, raster::NONE).unwrap();
        let why2 = Core::debug_run_frame(&mut m, run::CONTINUE, &mut detail).unwrap();
        assert_eq!(why2, stop::SCANLINE);
        assert_eq!(Core::debug_raster(&m).unwrap().scanline, 40);
        Core::debug_set_events(&mut m, all, raster::ANY, 200).unwrap();
        let why3 = Core::debug_run_frame(&mut m, run::CONTINUE, &mut detail).unwrap();
        assert_eq!(why3, stop::DOT);
        assert!(Core::debug_raster(&m).unwrap().dot >= 200);
        Core::debug_set_events(&mut m, all, raster::NONE, raster::NONE).unwrap();
        assert_eq!(Core::debug_run_frame(&mut m, run::CONTINUE, &mut detail).unwrap(), stop::FRAME);
        assert!(!Core::debug_events(&m, hw_events::LAST_FRAME).unwrap().is_empty());
        assert!(Core::debug_events(&m, hw_events::CURRENT_FRAME).unwrap().is_empty());
    }

    #[test]
    fn cdl_tracks_code_data_vram_drawn_and_supports_read_write() {
        use emusen_native::debug::{cdl, cdl_cfg, cdl_write, stop};
        // JSR $8020; BRA $8000 / $8020: LDA #$01; STA $212C; LDA #$0F; STA $2100; LDA $0030; STA $0031; RTS
        let mut image = crate::machine::tests::rom(&[0x20, 0x20, 0x80, 0x80, 0xFB]);
        image[0x20..0x33].copy_from_slice(&[
            0xA9, 0x01, 0x8D, 0x2C, 0x21, // TM = BG1
            0xA9, 0x0F, 0x8D, 0x00, 0x21, // INIDISP = $0F
            0xAD, 0x30, 0x00, // LDA $0030
            0x8D, 0x31, 0x00, // STA $0031
            0x60, // RTS
            0xEA, 0xEA,
        ]);
        let mut m = create(&image, Vec::new()).unwrap();
        Core::debug_set_cdl(&mut m, 0, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
        Core::debug_set_cdl(&mut m, 2, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
        Core::debug_set_cdl(&mut m, 3, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
        Core::debug_set_cdl(&mut m, 7, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
        assert_eq!(Core::debug_set_cdl(&mut m, 1, cdl_cfg::ARM), Err(status::NOT_SUPPORTED));
        let mut detail = 0;
        assert_eq!(Core::debug_run_frame(&mut m, 0, &mut detail).unwrap(), stop::FRAME);
        let bus_cdl = Core::debug_cdl_read(&m, 0).unwrap();
        assert_ne!(bus_cdl[0x8000] & cdl::EXEC_OPCODE as u8, 0);
        assert_ne!(bus_cdl[0x8001] & cdl::EXEC_OPERAND as u8, 0);
        assert_ne!(bus_cdl[0x8020] & cdl::SUB_ENTRY as u8, 0);
        assert_ne!(bus_cdl[0x8000] & cdl::JUMP_TARGET as u8, 0);
        let wram_cdl = Core::debug_cdl_read(&m, 2).unwrap();
        assert_ne!(wram_cdl[0x30] & cdl::DATA_READ as u8, 0);
        assert_ne!(wram_cdl[0x31] & cdl::DATA_WRITE as u8, 0);
        let vram_cdl = Core::debug_cdl_read(&m, 3).unwrap();
        assert!(vram_cdl.iter().any(|&b| b & cdl::DRAWN_PPU as u8 != 0), "BG1 rendering should mark VRAM DRAWN_PPU");
        let apu_cdl = Core::debug_cdl_read(&m, 7).unwrap();
        assert!(apu_cdl.iter().any(|&b| b & cdl::EXEC_OPCODE as u8 != 0), "SPC700 should mark APURAM EXEC_OPCODE");
        // Test cdl_write SET and OR modes.
        assert_eq!(Core::debug_cdl_write(&mut m, 2, 0x100, &[0x04], cdl_write::SET).unwrap(), 1);
        assert_eq!(Core::debug_cdl_write(&mut m, 2, 0x100, &[0x08], cdl_write::OR).unwrap(), 1);
        assert_eq!(Core::debug_cdl_read(&m, 2).unwrap()[0x100], 0x0C);
    }

    #[test]
    fn debug_reads_audio_peek_mutes_phases_and_state_invariance() {
        use emusen_native::debug::{flag, range, run, stop};
        // LDA $0040; STA $0041; BRA $8000
        let prog = [0xAD, 0x40, 0x00, 0x8D, 0x41, 0x00, 0x80, 0xF8];
        let img = crate::machine::tests::rom(&prog);
        let (mut plain, mut dbg) = (create(&img, Vec::new()).unwrap(), create(&img, Vec::new()).unwrap());
        plain.sys.wram[0x40] = 0x77;
        dbg.sys.wram[0x40] = 0x77;
        // Read breakpoint stops BEFORE LDA $0040 runs (A is not yet $77).
        dbg.hooks.configure(flag::READS, i32::MIN, -1);
        dbg.hooks.set_ranges(range::READ_WATCH, &[2, 0x40, 0x40]);
        dbg.hooks.set_ranges(range::READ_BREAK, &[2, 0x40, 0x40]);
        let mut detail = 0;
        let why = Core::debug_run_frame(&mut dbg, 0, &mut detail).unwrap();
        assert_eq!(why, stop::READ);
        assert_eq!(dbg.cpu.pc, 0x8000);
        assert_eq!(dbg.cpu.a & 0xFF, 0);
        assert!(dbg.hooks.reads_log.iter().any(|r| r.space == 2 && r.address == 0x40 && r.value == 0x77 && r.kind == range::READ_BREAK));
        // Clear read break, keep read watch, finish frame and verify state matches plain advance.
        dbg.hooks.set_ranges(range::READ_BREAK, &[]);
        assert_eq!(Core::debug_run_frame(&mut dbg, run::UNCHECKED | run::CONTINUE, &mut detail).unwrap(), stop::FRAME);
        assert!(dbg.hooks.reads_log.iter().any(|r| r.space == 2 && r.address == 0x40 && r.kind == range::READ_WATCH));
        Core::advance(&mut plain, &mut detail).unwrap();
        assert_eq!(state(&plain), state(&dbg));
        // PHASES and AUDIO_PEEK (non-destructive).
        assert_eq!(Core::phases(&plain).len(), 1);
        assert!(Core::phases(&plain)[0] >= 0);
        let buffered = Core::audio_buffered(&plain);
        assert!(buffered > 0);
        let mut peeked = vec![0i16; 64];
        assert_eq!(Core::peek_audio(&plain, &mut peeked), buffered);
        assert_eq!(Core::audio_buffered(&plain), buffered);
        // MUTES silences voice 0 output.
        let mut m = create(&crate::machine::tests::rom(&[0x80, 0xFE]), Vec::new()).unwrap();
        Core::advance(&mut m, &mut detail).unwrap();
        let a = &mut m.sys.apu;
        a.ram[0x100..0x104].copy_from_slice(&[0x00, 0x02, 0x00, 0x02]);
        a.ram[0x200] = 0xC3;
        a.ram[0x201..0x209].fill(0x77);
        for (r, v) in [(0x5D, 1), (0x00, 0x7F), (0x01, 0x7F), (0x03, 0x10), (0x07, 0x7F), (0x0C, 0x7F), (0x1C, 0x7F), (0x6C, 0x20), (0x4C, 1)] {
            a.dsp.write(r, v);
        }
        let mut muted = m.clone();
        Core::set_mutes(&mut muted, 0x01).unwrap();
        for _ in 0..3 {
            Core::advance(&mut m, &mut detail).unwrap();
            Core::advance(&mut muted, &mut detail).unwrap();
        }
        let mut loud_buf = vec![0i16; Core::audio_buffered(&m)];
        let mut mute_buf = vec![0i16; Core::audio_buffered(&muted)];
        Core::peek_audio(&m, &mut loud_buf);
        Core::peek_audio(&muted, &mut mute_buf);
        assert!(loud_buf.iter().any(|&s| s.abs() > 100));
        assert!(mute_buf.iter().all(|&s| s == 0));
        assert_eq!(state(&m), state(&muted), "set_mutes must not alter serialized DSP state");
    }

    #[test]
    fn raster_out_of_range_targets_never_trigger_false_halts() {
        use emusen_native::debug::{raster, stop};
        let mut m = create(&crate::machine::tests::rom(&[0x80, 0xFE]), Vec::new()).unwrap();
        let mut detail = 0;
        for (line, dot) in [(300, raster::NONE), (65546, raster::NONE), (10, 340), (10, 65600), (raster::ANY, 340)] {
            Core::debug_set_events(&mut m, 0, line, dot).unwrap();
            for _ in 0..2 {
                assert_eq!(Core::debug_run_frame(&mut m, 0, &mut detail).unwrap(), stop::FRAME, "target ({line}, {dot})");
            }
        }
    }

    #[test]
    fn spc700_read_watches_exclude_opcode_fetches_and_capture_data_loads() {
        use emusen_native::debug::{flag, range, stop};
        let mut m = create(&crate::machine::tests::rom(&[0x80, 0xFE]), Vec::new()).unwrap();
        // SPC700 at $0200: MOV A, $50 (E4 50); BRA $0200 (2F FC).
        m.sys.apu.ram[0x0200..0x0204].copy_from_slice(&[0xE4, 0x50, 0x2F, 0xFC]);
        m.sys.apu.ram[0x0050] = 0xAB;
        m.sys.apu.cpu.pc = 0x0200;
        m.sys.apu.invalidate_peek();
        m.hooks.configure(flag::READS, i32::MIN, -1);
        m.hooks.set_ranges(range::READ_WATCH, &[7, 0x0000, 0xFFFF]);
        let mut detail = 0;
        assert_eq!(Core::debug_run_frame(&mut m, 0, &mut detail).unwrap(), stop::FRAME);
        assert!(m.hooks.reads_log.iter().any(|r| r.space == 7 && r.address == 0x50 && r.value == 0xAB && r.pc == 0x0200));
        assert!(!m.hooks.reads_log.iter().any(|r| r.space == 7 && (0x0200..=0x0203).contains(&r.address)));
    }

    #[test]
    fn coprocessor_only_trace_hits_stop_ring_and_preserves_state() {
        use emusen_native::debug::{run, stop, trace_cfg};
        let img = crate::machine::tests::rom(&[0x80, 0xFE]);
        let (mut plain, mut dbg) = (create(&img, Vec::new()).unwrap(), create(&img, Vec::new()).unwrap());
        dbg.hooks.capacity = 16;
        Core::debug_set_trace(&mut dbg, 0b10, trace_cfg::CLEAR | trace_cfg::REGISTERS).unwrap();
        let mut detail = 0;
        let mut stops = 0usize;
        let mut total_recs = 0usize;
        loop {
            let why = Core::debug_run_frame(&mut dbg, if stops == 0 { 0 } else { run::CONTINUE }, &mut detail).unwrap();
            let waiting = Core::debug_trace_waiting(&dbg).unwrap();
            if waiting > 0 {
                let mut buf = vec![TraceRecord::default(); waiting];
                let n = Core::debug_trace_drain(&mut dbg, &mut buf).unwrap();
                assert!(buf[..n].iter().all(|r| r.processor == 1));
                total_recs += n;
            }
            if why == stop::FRAME {
                break;
            }
            assert_ne!(why & stop::RING, 0, "unexpected stop reason {why:#x}");
            stops += 1;
            if stops >= 4 {
                Core::debug_set_trace(&mut dbg, 0, trace_cfg::CLEAR).unwrap();
            }
        }
        assert!(stops >= 1 && total_recs >= 16);
        Core::advance(&mut plain, &mut detail).unwrap();
        assert_eq!(state(&plain), state(&dbg));
    }

    #[test]
    fn direct_core_v120_validation_matches_ffi_status_codes() {
        use emusen_native::debug::{cdl_cfg, cdl_write, raster};
        let mut m = create(&crate::machine::tests::rom(&[0x80, 0xFE]), Vec::new()).unwrap();
        assert_eq!(Core::debug_set_cdl(&mut m, 99, cdl_cfg::ARM), Err(status::NO_SUCH_SPACE));
        assert_eq!(Core::debug_cdl_read(&m, 99), Err(status::NO_SUCH_SPACE));
        assert_eq!(Core::debug_cdl_write(&mut m, 99, 0, &[1], cdl_write::SET), Err(status::NO_SUCH_SPACE));
        assert_eq!(Core::debug_set_cdl(&mut m, 1, cdl_cfg::ARM), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_cdl_read(&m, 1), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_cdl_write(&mut m, 1, 0, &[1], cdl_write::SET), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_set_cdl(&mut m, 0, 0x8000), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_cdl_write(&mut m, 0, 0, &[1], 99), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_set_trace(&mut m, 0b100, 0), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_set_trace(&mut m, 0b001, 0x8000), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_set_events(&mut m, 0x8000_0000, raster::NONE, raster::NONE), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_set_events(&mut m, 0, raster::NONE, 10), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_set_events(&mut m, 0, raster::ANY, raster::NONE), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_set_events(&mut m, 0, -5, 0), Err(status::NOT_SUPPORTED));
    }
}
