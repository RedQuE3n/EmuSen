//! Diamond on the core ABI v1: `Core` over the machine. The descriptors are the console's facts of Diamond_Plan.md §4;
//! Diamond_Native.md §2 records what the stub answers. The exports are `diamond-v1`'s, which holds this machine with its
//! enhancements (Diamond_Enhancements.md §24.1).

use emusen_native::abi::Region;
use emusen_native::core::pads::{self, PLAYSTATION};
use emusen_native::core::spaces;
use emusen_native::core::*;

use crate::bus::BIOS_BYTES;
use crate::kernel::{self, Kernel};
use crate::card::CARD_BYTES;
use crate::debugger::{R3000, R3000BUS_ID, R3000BUS_SIZE};
use crate::machine::{AUDIO_RATE, Config, Gpu, MAX_HEIGHT, MAX_WIDTH, Machine, RAM_ID, SCRATCH_ID, SPACES, WIDTH};
use crate::media::{Market, Media, Refusal};
use crate::state::STATE_VERSION;

/// An image that is neither a PS-EXE nor a PlayStation disc.
pub const STATUS_NOT_PLAYSTATION: i32 = -9;
/// A PS-EXE shorter than its header says.
pub const STATUS_EXE_TRUNCATED: i32 = -10;
/// A cue sheet whose track files were not all passed beside it.
pub const STATUS_TRACKS_MISSING: i32 = -11;
/// A sheet or a disc image that emusen-disc cannot read.
pub const STATUS_BAD_DISC: i32 = -12;

/// The first companion file of an image set, the header's `EMUSEN_FILE_MEDIA` since 1.1: file `MEDIA_FILE + n` is the
/// sheet's nth file, then an `.sbi` found beside the image (EmuSen_CoreAPI_Extensions.md §2.4).
pub const MEDIA_FILE: u32 = flags::FILE_MEDIA;

pub use crate::pad::{DUALSHOCK, PAD};

fn controllers() -> Vec<Controller> {
    vec![
        Controller { id: PAD.into(), label: "Digital Controller".into(), ports: vec![0, 1], buttons: pads::buttons(&PLAYSTATION[..14]), axes: Vec::new() },
        Controller {
            id: DUALSHOCK.into(),
            label: "DualShock".into(),
            ports: vec![0, 1],
            buttons: { let mut b: Vec<Button> = pads::buttons(&PLAYSTATION); b.push(Button { bit: 16, control: None, label: "Analog".into() }); b },
            axes: pads::playstation_sticks(),
        },
    ]
}

/// File numbers of the BIOS by market (Diamond_Plan.md §5.9); 0 is the battery.
pub const BIOS_JAPAN: u32 = 1;
pub const BIOS_AMERICAS: u32 = 2;
pub const BIOS_EUROPE: u32 = 3;

const BIOS_COST: &str = "Most games start and save as on a console. A game that relies on an undocumented kernel call, reads the kernel's code, or depends on its exact timing may behave differently, and the start-up screen is EmuSen's own. Games that use the console's own text characters show the Latin letters, digits and common punctuation in EmuSen's own font and a box for every other character (mostly Japanese ones), as EmuSen does not carry Sony's fonts.";

pub fn bios(market: Market) -> Firmware {
    let (which, name, label) = match market {
        Market::Japan => (BIOS_JAPAN, "scph5500.bin", "The Japanese PlayStation's BIOS"),
        Market::Americas => (BIOS_AMERICAS, "scph5501.bin", "The American PlayStation's BIOS"),
        Market::Europe => (BIOS_EUROPE, "scph5502.bin", "The European PlayStation's BIOS"),
    };
    Firmware { which, name: name.into(), label: label.into(), size: BIOS_BYTES as u64, required: false, parts: vec![vec![name.into()]], replacement: Some(Replacement::Accuracy { cost: BIOS_COST.into() }), md5: Vec::new(), need: "bios".into() }
}

/// Battery files: the card in port 1's slot (or its multitap's slot A), and port 2's; the BIOS takes 1-3.
pub const CARD_FILES: [u32; 2] = [0, 4];
pub const CARD_SUFFIXES: [&str; 2] = [".mcr", ".2.mcr"];
/// The cards' medium and their slots' words in core info (since 1.8).
pub const CARD_MEDIUM: &str = "psx.card";
pub const CARD_LABELS: [&str; 2] = ["Slot 1", "Slot 2"];

/// The extensions the core opens, the system pack's checked subset: the programs, a cue sheet with its tracks, an
/// `.iso`, a lone raw track and a CHD; the pack's `.m3u` the runtime expands and never passes (Diamond_Players.md §2).
pub const EXTENSIONS: [&str; 6] = [".psexe", ".psx", ".cue", ".bin", ".iso", ".chd"];

/// The settings, read at create; none changes what the stub computes but the region's rate and the ports.
pub const REGION_KEY: &str = "region";
pub const GPU_KEY: &str = "gpu";
pub const PAD_KEYS: [&str; 2] = ["pad1", "pad2"];
pub const TAP_KEYS: [&str; 2] = ["tap1", "tap2"];
pub const CARD_KEYS: [&str; 2] = ["card1", "card2"];
pub const MULTITAP: &str = "multitap";
pub const CARD: &str = "card";

pub const REGIONS: [(&str, &str, Market); 3] = [("psx.jp", "Japan (NTSC)", Market::Japan), ("psx.us", "Americas (NTSC)", Market::Americas), ("psx.eu", "Europe (PAL)", Market::Europe)];
pub const GPUS: [(&str, &str, Gpu); 2] = [("psx.gpu208", "208-pin GPU (later consoles)", Gpu::Pin208), ("psx.gpu160", "160-pin GPU (early consoles)", Gpu::Pin160)];
pub const PLUGS: [(&str, &str); 3] = [(DUALSHOCK, "DualShock"), (PAD, "Digital Controller"), ("none", "Nothing")];

/// An enhancement's values: a switch, off the hardware's, or a choice whose first value is the hardware's.
pub enum Values {
    Switch,
    Choice(&'static [(&'static str, &'static str)]),
}

/// An enhancement as the schema declares it (Diamond_Enhancements.md §5): its key and words, its values and what it
/// costs in a player's words. Its setting is in the console's "Enhancements" group with `effect: enhancement`, the
/// hardware's value its default by construction, and is applied between frames.
pub struct Enhancement {
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub cost: &'static str,
    pub values: Values,
}

pub const ENHANCEMENTS_CATEGORY: &str = "Enhancements";

impl Enhancement {
    pub fn setting(&self) -> Setting {
        let (kind, hardware) = match self.values {
            Values::Switch => (SettingKind::Switch, "false"),
            Values::Choice(values) => (SettingKind::Choice(values.iter().map(|&(v, l)| Choice::new(v, l)).collect()), values.first().map_or("", |v| v.0)),
        };
        Setting {
            key: self.key.into(),
            label: self.label.into(),
            help: self.help.into(),
            kind,
            default: hardware.into(),
            scope: Scope::Run,
            category: Some(ENHANCEMENTS_CATEGORY.into()),
            effect: Effect::Enhancement { cost: self.cost.into(), hardware: hardware.into() },
            advanced: false,
            hidden: false,
            restart: false,
        }
    }
}

fn schema() -> Vec<Setting> {
    let mut regions = vec![Choice::new("auto", "From the disc or program")];
    regions.extend(Choice::rows(REGIONS.iter().map(|&(v, l, _)| (v, l))));
    vec![
        Setting::create_choice(REGION_KEY, "Region", "The console's market, which sets the picture's rate, 60 frames a second for NTSC and 50 for PAL, and which BIOS the console has. From the disc, a game runs as a console of the market its licence text names; a program that names none runs as an American console. Takes effect when a game is next loaded.", regions, "auto", "Console"),
        Setting::create_choice(GPU_KEY, "Graphics chip", "Which of the two GPU families the console has: the 208-pin chip of the later consoles, or the 160-pin chip of the first ones, which differ in a few drawing details that some programs can tell apart. Takes effect when a game is next loaded.", GPUS.iter().map(|&(v, l, _)| Choice::new(v, l)).collect(), GPUS[0].0, "Console"),
        Setting::create_choice(PAD_KEYS[0], "Port 1 controller", "What is plugged into the port: a DualShock, which starts in digital mode and answers as the digital pad until it is switched, so every game accepts it; or Sony's first, digital controller. Takes effect when a game is next loaded.", Choice::plugs(&PLUGS, 0), DUALSHOCK, "Controllers"),
        Setting::create_choice(PAD_KEYS[1], "Port 2 controller", "What is plugged into the port: a DualShock, Sony's digital controller, or nothing. Takes effect when a game is next loaded.", Choice::plugs(&PLUGS, 1), DUALSHOCK, "Controllers"),
        Setting::create_choice(TAP_KEYS[0], "Port 1 multitap", "A multitap on port 1, so that four controllers of the port's kind are plugged in; only games made for it look for the others. Takes effect when a game is next loaded.", vec![Choice::new("none", "None"), Choice::new(MULTITAP, "Multitap")], "none", "Controllers"),
        Setting::create_choice(TAP_KEYS[1], "Port 2 multitap", "A multitap on port 2, which a few games need instead of port 1's. Takes effect when a game is next loaded.", vec![Choice::new("none", "None"), Choice::new(MULTITAP, "Multitap")], "none", "Controllers"),
        Setting::create_choice(CARD_KEYS[0], "Memory card in slot 1", "A memory card in slot 1, kept for this game beside its file; with none, the game finds no card and saves nothing. Takes effect when a game is next loaded.", vec![Choice::new(CARD, "Memory card"), Choice::new("none", "None")], CARD, "Memory cards"),
        Setting::create_choice(CARD_KEYS[1], "Memory card in slot 2", "A second memory card in slot 2, kept for this game beside the first. Takes effect when a game is next loaded.", vec![Choice::new("none", "None"), Choice::new(CARD, "Memory card")], "none", "Memory cards"),
    ]
}

fn market_of(media: &Media, setting: Option<&str>) -> Market {
    REGIONS.iter().find(|r| Some(r.0) == setting).map_or(media.market.unwrap_or(Market::Americas), |r| r.2)
}

/// The disc an image and its companions make, or the status and words of its refusal, as at create.
/// The image and its companions are kept with `keep`, which borrows where the host lends them (BORROW).
fn open_disc(image: &[u8], files: &[emusen_native::abi::File<'_>]) -> Result<(crate::medium::Opened<Kept>, Media), i32> {
    let mut companions: Vec<(u32, &[u8])> = files.iter().filter(|f| f.which >= MEDIA_FILE).map(|f| (f.which, f.data)).collect();
    companions.sort_by_key(|c| c.0);
    let companions: Vec<Kept> = companions.into_iter().map(|c| keep(c.1)).collect();
    // A program is no disc and keeps nothing here; a sheet's text is parsed and dropped, so only a lone image is kept.
    let kept = if image.starts_with(crate::media::EXE_MAGIC) || crate::medium::is_sheet(image) { Kept::from(image.to_vec()) } else { keep(image) };
    match crate::medium::open(kept, companions) {
        Ok(crate::medium::Opened::Program) => Ok((crate::medium::Opened::Program, Media::read(image).map_err(|_| STATUS_NOT_PLAYSTATION)?)),
        Ok(crate::medium::Opened::Disc(d, m)) => Ok((crate::medium::Opened::Disc(d, m.clone()), m)),
        Ok(crate::medium::Opened::Audio(d)) => Ok((crate::medium::Opened::Audio(d), Media { kind: crate::media::Kind::Disc { raw: true }, market: None })),
        Err(crate::medium::DiscRefusal::Media(Refusal::Truncated { needs, has })) => {
            detail(&format!("the PS-EXE is {has} bytes; its header and the size it states take {needs}"));
            Err(STATUS_EXE_TRUNCATED)
        }
        Err(crate::medium::DiscRefusal::Media(Refusal::NotPlayStation)) => {
            detail(&format!("the {}-byte image is neither a PS-EXE nor a PlayStation disc", image.len()));
            Err(STATUS_NOT_PLAYSTATION)
        }
        Err(crate::medium::DiscRefusal::Missing { needs, has }) => {
            detail(&format!("the cue sheet names {needs} track files and {has} were given"));
            Err(STATUS_TRACKS_MISSING)
        }
        Err(crate::medium::DiscRefusal::Bad(words)) => {
            detail(&words);
            Err(STATUS_BAD_DISC)
        }
    }
}

pub use crate::cdrom::DRIVE;

impl Core for Machine {
    const CAPABILITIES: u64 = caps::RESET
        | caps::PHASES
        | caps::AUDIO_PEEK
        | caps::MUTES
        | caps::AXES
        | caps::BATTERY_DIRTY
        | caps::DEBUG
        | caps::DEBUG_STACK
        | caps::DEBUG_REGISTERS
        | caps::DEBUG_DISASSEMBLE
        | caps::DEBUG_READS
        | caps::MEDIA
        | caps::BORROW
        | caps::DEBUG_SET_REGISTER
        | caps::DEBUG_DISASSEMBLE_EX
        | caps::DEBUG_TRACE
        | caps::DEBUG_EVENTS
        | caps::DEBUG_CDL;

    fn info() -> Info {
        Info {
            id: "diamond".into(),
            name: "Diamond".into(),
            display_name: Some("Diamond".into()),
            version: env!("CARGO_PKG_VERSION").into(),
            license: "GPL-3.0-or-later".into(),
            authors: vec!["EmuSen".into()],
            description: Some("The Sony PlayStation in Rust, written from hardware documents and graded by test programs. At this stage the processor, the GTE, memory, timers, interrupts, DMA, the GPU, the CD-ROM drive, the SPU and the MDEC run a program or a disc with its picture and its sound, the controllers and memory cards answer on SIO0, and the disc in the drive changes through its lid.".into()),
            systems: vec![emusen_native::core::System {
                id: "psx".into(),
                name: "Sony PlayStation".into(),
                extensions: EXTENSIONS.iter().map(|&e| e.into()).collect(),
                regions: vec![Region::Ntsc, Region::Pal],
                controllers: controllers(),
                firmware: vec![bios(Market::Japan), bios(Market::Americas), bios(Market::Europe)],
                development: false,
            }],
            deterministic: true,
            ..Info::default()
        }
    }

    fn settings_schema() -> Vec<Setting> {
        schema()
    }

    /// Both cards' files, whatever the settings: a card's file given for an empty slot is ignored. Each is removable,
    /// a card the player carries, which a state load leaves when the host keeps it apart (Diamond_Cards.md §6); since
    /// 1.8 each is a slot of the medium `psx.card`, labelled by its slot (EmuSen_SaveMedia.md §7.1).
    fn battery_files(system: &str) -> Option<Vec<Battery>> {
        (system == "psx").then(|| (0..2).map(|n| Battery::removable(CARD_FILES[n], CARD_SUFFIXES[n]).medium(CARD_MEDIUM).label(CARD_LABELS[n])).collect())
    }

    fn firmware_for(image: &[u8]) -> Vec<Firmware> {
        if crate::medium::is_sheet(image) {
            return vec![bios(Market::Japan), bios(Market::Americas), bios(Market::Europe)];
        }
        match Media::read(image) {
            Ok(m) => vec![bios(market_of(&m, None))],
            Err(_) => match crate::medium::open(image, Vec::new()) {
                Ok(crate::medium::Opened::Disc(_, m)) => vec![bios(market_of(&m, None))],
                _ => Vec::new(),
            },
        }
    }

    fn status_text(code: i32) -> Option<String> {
        match code {
            STATUS_NOT_PLAYSTATION => Some("the image is neither a PS-EXE (\"PS-X EXE\" at its start) nor a PlayStation disc (the licence text in sector 4 of its system area)".into()),
            STATUS_EXE_TRUNCATED => Some("the PS-EXE is shorter than its header and the size it states".into()),
            STATUS_TRACKS_MISSING => Some("the cue sheet names track files that were not given beside it".into()),
            STATUS_BAD_DISC => Some("the cue sheet or the disc image could not be read as a compact disc".into()),
            _ => None,
        }
    }

    fn create(request: &Create<'_>) -> Result<Self, i32> {
        let (media, disc) = match open_disc(request.image, &request.files)? {
            (crate::medium::Opened::Program, m) => (m, None),
            (crate::medium::Opened::Disc(d, _), m) => (m, Some(d)),
            (crate::medium::Opened::Audio(_), _) => {
                detail("an audio disc is no game: start the PlayStation with no disc and put it in the drive");
                return Err(STATUS_NOT_PLAYSTATION);
            }
        };
        Machine::make(request, media, disc)
    }

    /// Diamond_Shell.md §1.2: the console powers on with an empty drive and its kernel finds no disc.
    fn starts_empty(system: &str) -> bool {
        system == "psx"
    }

    /// With no disc to name the market, the player's BIOS that was given names it (the Americas', then Europe's, then
    /// Japan's), else the Americas; the Region setting overrules either (Diamond_Shell.md §1.2).
    fn create_empty(_system: &str, request: &Create<'_>) -> Result<Self, i32> {
        let given = |m: Market| request.files.iter().any(|f| f.which == bios(m).which && f.data.len() == BIOS_BYTES);
        let market = [Market::Americas, Market::Europe, Market::Japan].into_iter().find(|&m| given(m));
        Machine::make(request, Media { kind: crate::media::Kind::Empty, market }, None)
    }

    fn machine_info(&self) -> MachineInfo {
        let which = bios(self.config.market).which;
        let registers = |names: &[&str]| names.iter().map(|&n| (n.to_owned(), 32)).collect();
        MachineInfo {
            system: "psx".into(),
            region: Some(if self.pal() { Region::Pal } else { Region::Ntsc }),
            frame_rate: self.frame_rate(),
            video: Video { base_width: WIDTH, base_height: self.height(), max_width: MAX_WIDTH, max_height: MAX_HEIGHT, aspect: (4, 3), formats: vec![pixel::RGBA8888] },
            audio: Audio {
                rate: AUDIO_RATE,
                channels: (0..24)
                    .map(|n| format!("Voice {n}"))
                    .chain(["CD Audio".into(), "Reverb".into()])
                    .collect(),
            },
            ports: self.host_ports().into_iter().map(|(p, kind)| Port { port: p, controller: kind.map(Into::into) }).collect(),
            spaces: std::iter::once(Space { read_only: true, reports_stores: true, reports_loads: true, view: true, ..Space::new(R3000BUS_ID, "R3000BUS") })
                .chain(SPACES.iter().map(|&(id, name, _, read_only)| Space { read_only, cheats: id == RAM_ID, reports_stores: id == RAM_ID || id == SCRATCH_ID, reports_loads: id == RAM_ID || id == SCRATCH_ID, ..Space::new(id, name) }))
                .collect(),
            processors: vec![
                Processor { id: R3000, name: "R3000".into(), pc_bits: 32, registers: registers(&blackmoon_r3000::DEBUG_REGISTERS), code_space: Some(R3000BUS_ID) },
                Processor { id: 1, name: "GTE".into(), pc_bits: 0, registers: registers(&[blackmoon_gte::DATA_REGISTERS, blackmoon_gte::CONTROL_REGISTERS].concat()), code_space: None },
            ],
            battery: (0..2).filter(|&n| self.card_in(n).is_some()).map(|n| Battery::removable(CARD_FILES[n], CARD_SUFFIXES[n])).collect(),
            state: StateFormat { format: "DMND".into(), version: STATE_VERSION as i64, loads_from: crate::state::LOADS_FROM.iter().map(|&v| v as i64).collect() },
            phases: vec!["cpu".into(), "spu".into()],
            patches: None,
            skip_rendering_state_neutral: false,
            firmware: vec![(
                which,
                match self.kernel {
                    Kernel::Player => FirmwareSource::File,
                    Kernel::Open => FirmwareSource::Replacement,
                    Kernel::None => FirmwareSource::Absent,
                },
            )],
        }
    }

    fn settle(&mut self) {
        Machine::settle(self);
    }

    fn reset(&mut self) -> Result<(), i32> {
        Machine::reset(self);
        Ok(())
    }

    fn advance(&mut self, _detail: &mut u64) -> Result<(), i32> {
        Machine::advance(self);
        self.report_cards();
        Ok(())
    }

    fn debug_hooks(&mut self) -> Option<&mut emusen_native::debug::Hooks> {
        Some(&mut self.debug.hooks)
    }

    /// The R3000A's breakpoints are the shared hooks'; the GTE runs no program to stop in.
    fn debug_breakpoints(&mut self, processor: u32, pairs: &[i32]) -> Result<(), i32> {
        match processor {
            R3000 => {
                self.debug.hooks.set_breakpoints(pairs);
                Ok(())
            }
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    fn debug_run_frame(&mut self, flags: u32, detail: &mut u64) -> Result<u32, i32> {
        let why = self.run_frame_debug(flags);
        *detail = self.debug.stop_detail;
        if why == 0 {
            self.report_cards();
        }
        Ok(why)
    }

    fn debug_stopped(&self) -> u32 {
        self.debug.stopped
    }

    fn units(&self) -> Vec<Unit> {
        Machine::units(self)
    }

    emusen_native::debug_forwarders!(processor, processor != R3000);

    fn set_options(&mut self, flags: u32) {
        self.skip = flags & emusen_native::core::flags::OPTION_SKIP_RENDERING != 0;
    }

    fn debug_set_register(&mut self, processor: u32, index: u32, value: u64) -> Result<(), i32> {
        Machine::debug_set_register(self, processor, index, value)
    }

    fn frame_count(&self) -> i64 {
        self.frames
    }

    fn debug_disassemble_ex(&mut self, processor: u32, space: u32, address: u32, count: u32, flags: u32) -> Result<Vec<Instruction>, i32> {
        Machine::debug_disassemble_ex(self, processor, space, address, count, flags)
    }

    fn phases(&self) -> Vec<i64> {
        self.phases.to_vec()
    }

    fn debug_set_trace(&mut self, processor_mask: u32, flags: u32) -> Result<(), i32> {
        Machine::debug_set_trace(self, processor_mask, flags)
    }

    fn frame_info(&self) -> FrameInfo {
        let d = &self.board.gpu.display;
        FrameInfo { aspect_num: 4, aspect_den: 3, ..FrameInfo::rgba(d.width as i32, d.height as i32) }
    }

    fn debug_trace_waiting(&self) -> Result<usize, i32> {
        Ok(self.debug.trace_log.len())
    }

    fn frame(&mut self) -> &[u8] {
        self.board.gpu.display.frame()
    }

    fn debug_trace_drain(&mut self, out: &mut [TraceRecord]) -> Result<usize, i32> {
        Ok(Machine::debug_trace_drain(self, out))
    }

    fn audio_rate(&self) -> i32 {
        AUDIO_RATE
    }

    fn debug_set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        Machine::debug_set_events(self, categories, stop_scanline, stop_dot)
    }

    fn audio_buffered(&self) -> usize {
        self.board.spu.out.len()
    }

    fn debug_events(&self, which: u32) -> Result<&[HwEvent], i32> {
        Machine::debug_events(self, which)
    }

    fn drain_audio(&mut self, out: &mut [i16], max_frames: usize) -> usize {
        self.board.spu.out.drain(out, max_frames)
    }

    fn debug_raster(&self) -> Result<RasterPos, i32> {
        Ok(self.board.video.raster_pos(self.board.now, self.frames as u64, !self.board.gpu.display.blanked))
    }

    fn debug_set_cdl(&mut self, space: u32, flags: u32) -> Result<(), i32> {
        Machine::debug_set_cdl(self, space, flags)
    }

    fn set_audio_limit(&mut self, samples: usize) {
        self.board.spu.out.set_limit(samples);
    }

    fn debug_cdl_read(&self, space: u32) -> Result<&[u8], i32> {
        Machine::debug_cdl_read(self, space)
    }

    fn peek_audio(&self, out: &mut [i16]) -> usize {
        self.board.spu.out.peek(out)
    }

    fn debug_cdl_write(&mut self, space: u32, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        Machine::debug_cdl_write(self, space, address, data, mode)
    }

    fn set_mutes(&mut self, mask: u32) -> Result<(), i32> {
        self.board.spu.mutes = mask;
        Ok(())
    }

    fn set_buttons(&mut self, port: u32, mask: u32, changed: u32) -> Result<(), i32> {
        if port >= 8 {
            return Err(status::NO_SUCH_PORT);
        }
        if let Some(c) = self.board.sio0.controller(port as usize) {
            let held = c.buttons();
            c.set_buttons((held & !changed) | (mask & changed));
        }
        Ok(())
    }

    fn set_axis(&mut self, port: u32, axis: u32, value: f64) -> Result<(), i32> {
        if port >= 8 {
            return Err(status::NO_SUCH_PORT);
        }
        if let Some(c) = self.board.sio0.controller(port as usize) {
            c.set_axis(axis, value);
        }
        Ok(())
    }

    fn space_size(&self, space: u32) -> Result<i64, i32> {
        if space == R3000BUS_ID {
            return Ok(R3000BUS_SIZE);
        }
        self.space(space).map(|m| m.len() as i64).ok_or(status::NO_SUCH_SPACE)
    }

    fn space_read(&mut self, space: u32, address: u32, out: &mut [u8]) -> Result<(), i32> {
        if space == R3000BUS_ID {
            for (i, b) in out.iter_mut().enumerate() {
                *b = self.board.peek(address.wrapping_add(i as u32));
            }
            return Ok(());
        }
        spaces::read_bytes(self.space(space).ok_or(status::NO_SUCH_SPACE)?, address, out);
        Ok(())
    }

    fn space_write(&mut self, space: u32, address: u32, data: &[u8]) -> Result<(), i32> {
        if space == R3000BUS_ID {
            return Err(status::READ_ONLY);
        }
        if self.space(space).is_none() {
            return Err(status::NO_SUCH_SPACE);
        }
        spaces::write_bytes(self.space_mut(space).ok_or(status::READ_ONLY)?, address, data);
        Ok(())
    }

    fn battery_saved(&mut self, which: u32) -> Result<(), i32> {
        let n = CARD_FILES.iter().position(|&w| w == which).ok_or(status::BAD_FILE)?;
        let c = self.board.sio0.card(n).ok_or(status::BAD_FILE)?;
        c.changed = false;
        self.card_reported[n] = false;
        Ok(())
    }

    fn drives(&self) -> Vec<Drive> {
        let c = &self.board.cdrom;
        vec![Drive { drive: DRIVE, label: "CD-ROM drive".into(), kind: "cd".into(), lid_open: c.lid_open, loaded: c.disc.is_some() }]
    }

    fn media_lid(&mut self, drive: u32, open: bool) -> Result<(), i32> {
        if drive != DRIVE {
            return Err(status::NO_SUCH_DRIVE);
        }
        self.set_lid(open, None);
        Ok(())
    }

    fn media_insert(&mut self, drive: u32, insert: &Insert<'_>) -> Result<(), i32> {
        if drive != DRIVE {
            return Err(status::NO_SUCH_DRIVE);
        }
        if !self.board.cdrom.lid_open && !insert.restore {
            detail("the CD-ROM drive's lid is closed; open it before changing the disc");
            return Err(status::LID_CLOSED);
        }
        let disc = match insert.image {
            None => None,
            Some(image) => match open_disc(image, &insert.files)? {
                (crate::medium::Opened::Disc(d, _), _) | (crate::medium::Opened::Audio(d), _) => Some(*d),
                (crate::medium::Opened::Program, _) => {
                    detail("a PS-EXE is a program, not a disc; it goes in no drive");
                    return Err(STATUS_NOT_PLAYSTATION);
                }
            },
        };
        self.change_disc(disc);
        Ok(())
    }

    fn battery(&self, which: u32) -> Result<(&[u8], u32), i32> {
        if let Some(n) = CARD_FILES.iter().position(|&w| w == which)
            && let Some(c) = self.card_in(n)
        {
            return Ok((&c.data, flags::BATTERY_TRACKED | if c.changed { flags::BATTERY_CHANGED } else { 0 }));
        }
        match which {
            0 => Ok((&[], 0)),
            _ => Err(status::BAD_FILE),
        }
    }
}

impl Machine {
    /// The machine for `media`, with `disc` in its drive or none: the files checked, the settings read, the kernel
    /// chosen (the player's BIOS of the market where given, else the open kernel), the cards and the multitaps.
    fn make(request: &Create<'_>, media: Media, disc: Option<Box<crate::medium::Disc>>) -> Result<Machine, i32> {
        let request_files: Vec<_> = request.files.iter().filter(|f| f.which < MEDIA_FILE).collect();
        if let Some(f) = request_files.iter().find(|f| f.which > BIOS_EUROPE && !CARD_FILES.contains(&f.which)) {
            detail(&format!("file {} is not one Diamond names", f.which));
            return Err(status::BAD_FILE);
        }
        if let Some(f) = request_files.iter().find(|f| !CARD_FILES.contains(&f.which) && f.data.len() != BIOS_BYTES) {
            detail(&format!("file {} is {} bytes; a BIOS is {BIOS_BYTES}", f.which, f.data.len()));
            return Err(status::BAD_FILE);
        }
        if let Some(f) = request_files.iter().find(|f| CARD_FILES.contains(&f.which) && !f.data.is_empty() && f.data.len() != CARD_BYTES) {
            detail(&format!("file {} is {} bytes; a memory card is {CARD_BYTES}", f.which, f.data.len()));
            return Err(status::BAD_FILE);
        }
        let s = &request.settings;
        let config = Config { market: market_of(&media, s.get(REGION_KEY)), gpu: GPUS.iter().find(|g| Some(g.0) == s.get(GPU_KEY)).map_or(Gpu::Pin208, |g| g.2) };
        let port = |key: &str| PLUGS.iter().find(|p| p.0 == s.get(key).unwrap_or(DUALSHOCK) && p.0 != "none").map(|p| p.0);
        let players = request.files.iter().find(|f| f.which == bios(config.market).which).map(|f| (f.data, Kernel::Player));
        let rom = players.or_else(|| kernel::open_kernel().map(|k| (k, Kernel::Open)));
        let mut m = Machine::new(media, config, [port(PAD_KEYS[0]), port(PAD_KEYS[1])], request.image, rom);
        m.firmware = request_files.iter().filter(|f| !CARD_FILES.contains(&f.which)).map(|f| f.which).collect();
        m.cards_apart = request.shared_removable;
        if let Some(d) = disc {
            m.insert_disc(*d);
        }
        for n in 0..2 {
            if s.get(CARD_KEYS[n]).unwrap_or(if n == 0 { CARD } else { "none" }) == CARD {
                let data = request.files.iter().find(|f| f.which == CARD_FILES[n] && !f.data.is_empty()).map(|f| f.data);
                m.insert_card(n, data);
            }
            if s.get(TAP_KEYS[n]) == Some(MULTITAP) {
                m.plug_multitap(n);
            }
        }
        Ok(m)
    }

    /// A changed card reported to the host once until it saves it, after each whole frame.
    fn report_cards(&mut self) {
        for (n, &which) in CARD_FILES.iter().enumerate() {
            if self.card_in(n).is_some_and(|c| c.changed) && !self.card_reported[n] {
                self.card_reported[n] = true;
                emit(event::BATTERY, which as i64, 0);
            }
        }
    }
}


#[cfg(test)]
#[path = "v1_tests.rs"]
mod tests;
