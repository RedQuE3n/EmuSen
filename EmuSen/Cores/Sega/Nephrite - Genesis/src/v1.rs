//! Nephrite on the core ABI v1: `Core` over the stage 0 machine, and `core_exports!`. The descriptors are the
//! console's facts of Nephrite_Plan.md §4; Nephrite_Native.md §2 records what the stub answers.

use emusen_native::abi::Region;
use emusen_native::core::*;

use crate::genesis::Model;
use crate::genesis::io::Plug;
#[cfg(feature = "mcd")]
use crate::mcd::SaveMemory;
#[cfg(feature = "mcd")]
use crate::mcd::frontend::{BENEATH_KEY, BENEATH_VALUE, beneath_setting, ram_cart_setting};
use crate::machine::{HEIGHT, Machine, WIDTH, default_model};
use crate::media::{Media, System, cartridge_bytes};
use crate::genesis::debugger::{M68KBUS_ID, M68KBUS_SIZE, Z80BUS_ID, Z80BUS_SIZE};
use crate::state::{STATE_VERSION, STATUS_OTHER_SYSTEM};

/// An image too short for a cartridge's vector table and header.
pub const STATUS_IMAGE_TOO_SHORT: i32 = -9;
pub const MIN_IMAGE: usize = 0x200;

/// The output rate, the step synthesisers' (`sound.rs`).
pub const AUDIO_RATE: i32 = crate::genesis::sound::RATE as i32;

/// Master clocks a second over a frame's (argued, Nephrite_Native.md §2.3): NTSC 15 times the colour subcarrier,
/// 4,725,000,000/88 Hz, over 262 lines of 3,420; PAL 12 times 4.43361875 MHz over 313 lines.
pub const NTSC_FRAME: (u64, u64) = (crate::genesis::master_hz(false).0, crate::genesis::master_hz(false).1 * 262 * 3420);
pub const PAL_FRAME: (u64, u64) = (crate::genesis::master_hz(true).0, crate::genesis::master_hz(true).1 * 313 * 3420);

/// The pad's bits in the order the hardware's two reads deliver them, then the six-button pad's four; each with its
/// canonical control (Nephrite_Plan.md §4.2).
const BUTTONS: [(u32, Control, &str); 12] = [
    (0, Control::Up, "Up"),
    (1, Control::Down, "Down"),
    (2, Control::Left, "Left"),
    (3, Control::Right, "Right"),
    (6, Control::Y, "A"),
    (4, Control::B, "B"),
    (5, Control::A, "C"),
    (10, Control::L, "X"),
    (9, Control::X, "Y"),
    (8, Control::R, "Z"),
    (7, Control::Start, "Start"),
    (11, Control::Select, "Mode"),
];

fn pad(id: &str, label: &str, six: bool) -> Controller {
    Controller {
        id: id.into(),
        label: label.into(),
        ports: (0..crate::genesis::io::PADS as u32).collect(),
        buttons: BUTTONS.iter().filter(|b| six || b.0 < 8).map(|&(bit, c, l)| Button { bit, control: Some(c), label: l.into() }).collect(),
        axes: Vec::new(),
    }
}

/// The settings that choose each port's pad, read at create and between frames.
pub const PAD_KEYS: [&str; 2] = ["pad1", "pad2"];

/// What a port's setting may hold: the value, its words, the plug and whether the pads are six-button ones. The 4
/// Way Play plugs into both ports, so it is port 1's choice alone.
pub const PLUGS: [(&str, &str, Plug, bool); 6] = [
    ("md.pad3", "3-Button Control Pad", Plug::Pad, false),
    ("md.pad6", "6-Button Arcade Pad", Plug::Pad, true),
    ("md.teamplayer3", "Team Player with 3-Button Control Pads", Plug::TeamPlayer, false),
    ("md.teamplayer6", "Team Player with 6-Button Arcade Pads", Plug::TeamPlayer, true),
    ("md.4way3", "4 Way Play with 3-Button Control Pads", Plug::FourWay, false),
    ("md.4way6", "4 Way Play with 6-Button Arcade Pads", Plug::FourWay, true),
];

fn pad_setting(port: usize) -> Setting {
    Setting {
        key: PAD_KEYS[port].into(),
        label: format!("Port {} controller", port + 1),
        help: "What is plugged into the port. A pad: Sega's three-button Control Pad, or the six-button Arcade Pad, which a game reads through the same port and which some games use for X, Y, Z and Mode. Or an adapter for four players, for the games made for it: Sega's Team Player, which most four-player games read, or on port 1 Electronic Arts' 4 Way Play, which takes both ports and which Electronic Arts' games read. The players are counted from port 1's pads on.".into(),
        kind: SettingKind::Choice(PLUGS.iter().filter(|p| port == 0 || p.2 != Plug::FourWay).map(|&(value, label, _, _)| Choice { value: value.into(), label: label.into(), help: None }).collect()),
        default: "md.pad3".into(),
        scope: Scope::Run,
        category: Some("Controllers".into()),
        effect: Effect::None,
        advanced: false,
        hidden: false,
        restart: false,
    }
}

/// The setting that chooses the console's region, read at create: the cartridge's header, or a console of one market.
pub const REGION_KEY: &str = "region";

/// Each region's version register: overseas (bit 7) and PAL (bit 6).
pub const REGIONS: [(&str, &str, bool, bool); 4] = [
    ("md.us", "Americas (NTSC)", true, false),
    ("md.eu", "Europe (PAL)", true, true),
    ("md.jp", "Japan (NTSC)", false, false),
    ("md.asia", "Asia (PAL)", false, true),
];

fn region_setting() -> Setting {
    let mut choices = vec![Choice { value: "auto".into(), label: "From the cartridge".into(), help: None }];
    choices.extend(REGIONS.iter().map(|&(value, label, _, _)| Choice { value: value.into(), label: label.into(), help: None }));
    Setting {
        key: REGION_KEY.into(),
        label: "Region".into(),
        help: "The console's market, which a game reads from its version register and which sets the picture's rate: 60 frames a second for NTSC, 50 for PAL. From the cartridge, a game runs as the first console its header allows of an American, a Japanese and a European one. A game that checks its market may refuse the others. Takes effect when a game is next loaded.".into(),
        kind: SettingKind::Choice(choices),
        default: "auto".into(),
        scope: Scope::Create,
        category: Some("Console".into()),
        effect: Effect::None,
        advanced: false,
        hidden: false,
        restart: true,
    }
}

/// The model's market as the region setting asks for it, the header's where it says `auto` or nothing.
pub fn region_model(model: Model, setting: Option<&str>) -> Model {
    match REGIONS.iter().find(|r| Some(r.0) == setting) {
        Some(&(_, _, overseas, pal)) => Model { overseas, pal, ..model },
        None => model,
    }
}

/// The setting that chooses the console's model, read at create.
pub const MODEL_KEY: &str = "model";

fn model_setting() -> Setting {
    Setting {
        key: MODEL_KEY.into(),
        label: "Console model".into(),
        help: "The console the game runs on. A model 1 has the discrete YM2612, whose converter gives quiet sounds their grain, and a soft output filter; a model 2 has the YM3438 inside its main chip, clean at low levels, and a brighter, steeper filter. Takes effect when a game is next loaded.".into(),
        kind: SettingKind::Choice(vec![
            Choice { value: "md.model1".into(), label: "Model 1".into(), help: None },
            Choice { value: "md.model2".into(), label: "Model 2".into(), help: None },
        ]),
        default: "md.model1".into(),
        scope: Scope::Create,
        category: Some("Console".into()),
        effect: Effect::None,
        advanced: false,
        hidden: false,
        restart: true,
    }
}

impl Machine {
    /// Each player's pad in order, true a six-button one: port 1's pads, then port 2's unless the 4 Way Play has it.
    pub fn pad_kinds(&self) -> Vec<bool> {
        let [(a, six_a), (b, six_b)] = self.plugged;
        let mut kinds = vec![six_a; crate::genesis::io::pads_of(a)];
        if a != Plug::FourWay {
            kinds.extend(vec![six_b; crate::genesis::io::pads_of(b)]);
        }
        // A J-Cart's two three-button pads follow, where they fit (§48).
        if self.hw().cart.jcart && kinds.len() + 2 <= crate::genesis::io::PADS {
            kinds.extend([false, false]);
        }
        kinds
    }

    fn apply_pads(&mut self, settings: &Settings) {
        for (port, key) in PAD_KEYS.iter().enumerate() {
            if let Some(&(_, _, plug, six)) = settings.get(key).and_then(|v| PLUGS.iter().find(|p| p.0 == v)) {
                self.plugged[port] = (if port == 1 && plug == Plug::FourWay { Plug::Pad } else { plug }, six);
            }
        }
    }
}

fn controllers() -> Vec<Controller> {
    vec![pad("md.pad3", "3-Button Control Pad", false), pad("md.pad6", "6-Button Arcade Pad", true)]
}

/// File numbers of the firmware (Nephrite_Plan.md §5.6); 0 is the battery.
pub const TMSS: u32 = 1;
pub const CD_BIOS_U: u32 = 2;
pub const CD_BIOS_E: u32 = 3;
pub const CD_BIOS_J: u32 = 4;
pub const S32X_68K: u32 = 5;
pub const S32X_MASTER: u32 = 6;
pub const S32X_SLAVE: u32 = 7;
/// Sonic & Knuckles' lock-on: the player's cartridge on top, and the cartridge's second, 256 KiB ROM.
pub const LOCK_ON: u32 = 8;
pub const SK_PATCH: u32 = 9;
/// The Sega CD's backup RAM cartridge's battery file; 1 being the TMSS ROM's, it takes the next free number.
pub const RAM_CART: u32 = 10;

/// The backup RAM of a Sega CD beneath a cartridge (mode 1): the cartridge's save RAM keeps file 0 (Nephrite_Attachments.md
/// Q8).
pub const MODE1_BRAM: u32 = 11;

/// The battery file of each of the Sega CD's save memories: the backup RAM inside it file 0, its cartridge 10.
#[cfg(feature = "mcd")]
fn save_file(memory: SaveMemory) -> u32 {
    match memory {
        SaveMemory::Backup => 0,
        SaveMemory::Cartridge => RAM_CART,
    }
}

/// A disc's companions, as the host numbers a sheet's files (EmuSen_CoreAPI.md §6.23).
pub const MEDIA_FILE: u32 = flags::FILE_MEDIA;
/// An image that is no disc this core reads, in a sheet, a CHD or 2,048-byte sectors.
pub const STATUS_BAD_DISC: i32 = -11;

/// The disc an image and its companions make, kept with `keep`, which borrows where the host lends them (BORROW), and
/// what it is read from its system area.
#[cfg(feature = "mcd")]
fn open_disc(image: &[u8], files: &[emusen_native::abi::File<'_>]) -> Result<(crate::mcd::cdd::Disc, Media), i32> {
    let mut companions: Vec<(u32, &[u8])> = files.iter().filter(|f| f.which >= MEDIA_FILE).map(|f| (f.which, f.data)).collect();
    companions.sort_by_key(|c| c.0);
    let companions = companions.into_iter().map(|c| keep(c.1)).collect();
    // A sheet's text is parsed and dropped, so only a lone image is kept.
    let kept = if emusen_disc::is_sheet(image) { Kept::from(image.to_vec()) } else { keep(image) };
    let mut disc = crate::mcd::open_disc(kept, companions).map_err(|e| {
        detail(&e.to_string());
        STATUS_BAD_DISC
    })?;
    let media = Media::read(&crate::mcd::system_area(&mut disc));
    if media.system != System::Mcd {
        detail("the disc's first data sector does not begin with SEGADISCSYSTEM");
        return Err(STATUS_BAD_DISC);
    }
    Ok((disc, media))
}

/// A market's Sega CD BIOS as file 2, 3 or 4.
#[cfg(feature = "mcd")]
fn cd_bios(region: char) -> Firmware {
    let which = match region {
        'J' => CD_BIOS_J,
        'E' => CD_BIOS_E,
        _ => CD_BIOS_U,
    };
    crate::mcd::frontend::bios_firmware(region, which)
}

/// The Sega CD BIOS a machine boots, by file number: its market's `mine` when given, else another market's in the order
/// U, E, J; None for Nephrite's own (Nephrite_Native.md §49.2, §65).
#[cfg(feature = "mcd")]
fn chosen_bios(mine: u32, given: &[u32]) -> Option<u32> {
    [mine, CD_BIOS_U, CD_BIOS_E, CD_BIOS_J].into_iter().find(|w| given.contains(w))
}

/// The boot ROM's bytes for a create's files: the chosen BIOS, else Nephrite's own (Nephrite_OpenBios.md).
#[cfg(feature = "mcd")]
fn boot_rom(mine: u32, files: &[emusen_native::abi::File<'_>]) -> Vec<u8> {
    let given: Vec<u32> = files.iter().map(|f| f.which).collect();
    chosen_bios(mine, &given).and_then(|w| files.iter().find(|f| f.which == w)).map_or_else(|| crate::mcd::bios::OPEN_BIOS.to_vec(), |f| f.data.to_vec())
}

/// Machine info's firmware for a Sega CD: the BIOS that booted, the player's file or Nephrite's own.
#[cfg(feature = "mcd")]
fn booted_bios(mine: u32, given: &[u32]) -> Vec<(u32, FirmwareSource)> {
    chosen_bios(mine, given).map_or(vec![(mine, FirmwareSource::Replacement)], |w| vec![(w, FirmwareSource::File)])
}

fn firmware(which: u32, name: &str, label: &str, size: u64, cost: &str) -> Firmware {
    Firmware { which, name: name.into(), label: label.into(), size, required: false, parts: vec![vec![name.into()]], replacement: Some(Replacement::None { cost: cost.into() }), md5: Vec::new(), need: String::new() }
}

fn tmss() -> Firmware {
    firmware(TMSS, "bios_MD.bin", "The Genesis's TMSS boot ROM (2,048 bytes)", 2048,
        "Without the image Nephrite runs as a console without TMSS, as the first Genesis and Mega Drive models were: licensed games start the same, without the licence screen.")
}

#[cfg(feature = "s32x")]
fn s32x_boot() -> Vec<Firmware> {
    crate::s32x::boot_firmware([S32X_68K, S32X_MASTER, S32X_SLAVE])
}

/// The files Sonic & Knuckles takes beside its own image: the player's cartridges, not firmware; a combined image
/// carries them already.
fn lock_on_files() -> Vec<Firmware> {
    let cart = |which, name: &str, label: &str, size| Firmware {
        which,
        name: name.into(),
        label: label.into(),
        size,
        required: false,
        parts: vec![vec![name.into()]],
        replacement: Some(Replacement::None { cost: "Without it Sonic & Knuckles runs alone, as the cartridge does with nothing on top.".into() }),
        md5: Vec::new(),
        need: String::new(),
    };
    vec![
        cart(LOCK_ON, "lockon.bin", "The cartridge locked on top of Sonic & Knuckles", 0x20_0000),
        cart(SK_PATCH, "sk2chip.bin", "Sonic & Knuckles' second ROM, for Sonic 2 on top (262,144 bytes)", 0x4_0000),
    ]
}

fn takes_lock_on(media: &Media, image_len: usize) -> bool {
    media.header.as_ref().is_some_and(|h| h.serial.starts_with(crate::genesis::cart::LOCK_ON_SERIAL)) && image_len <= 0x20_0000
}

/// A system whose games do not run yet is marked in development, so that no host offers it (EmuSen_CoreAPI.md §27.4).
fn system(id: &str, name: &str, extensions: &[&str], firmware: Vec<Firmware>, development: bool) -> emusen_native::core::System {
    emusen_native::core::System {
        id: id.into(),
        name: name.into(),
        extensions: extensions.iter().map(|&e| e.into()).collect(),
        regions: vec![Region::Ntsc, Region::Pal],
        controllers: controllers(),
        firmware,
        development,
    }
}

/// The extensions each system claims (Nephrite_Plan.md §4.1); a `.bin` disc image is told from a cartridge by its
/// contents.
pub const MD_EXTENSIONS: [&str; 4] = [".md", ".gen", ".bin", ".smd"];
#[cfg(feature = "mcd")]
pub const MCD_EXTENSIONS: [&str; 3] = [".iso", ".cue", ".chd"];
#[cfg(feature = "s32x")]
pub const S32X_EXTENSIONS: [&str; 1] = crate::s32x::EXTENSIONS;

/// The systems the library reports: the Genesis's, and each attachment's built.
fn systems() -> Vec<emusen_native::core::System> {
    #[allow(unused_mut)]
    let mut v = vec![system("md", "Sega Genesis / Mega Drive", &MD_EXTENSIONS, vec![tmss()], false)];
    #[cfg(feature = "mcd")]
    v.push(system("mcd", "Sega CD / Mega-CD", &MCD_EXTENSIONS, vec![tmss(), cd_bios('U'), cd_bios('E'), cd_bios('J')], false));
    #[cfg(feature = "s32x")]
    v.push(system("32x", "Sega 32X", &S32X_EXTENSIONS, [vec![tmss()], s32x_boot()].concat(), true));
    v
}

impl Core for Machine {
    const CAPABILITIES: u64 = caps::AUDIO_PEEK
        | caps::MUTES
        | caps::PHASES
        | caps::ROM_PATCHES
        | caps::SETTINGS
        | caps::SETTING_NOTES
        | caps::DEBUG
        | caps::DEBUG_STACK
        | caps::DEBUG_REGISTERS
        | caps::DEBUG_DISASSEMBLE
        | caps::DEBUG_READS
        | caps::BORROW
        | caps::MEDIA
        | caps::DEBUG_SET_REGISTER
        | caps::DEBUG_DISASSEMBLE_EX
        | caps::DEBUG_TRACE
        | caps::DEBUG_EVENTS
        | caps::DEBUG_CDL;

    fn info() -> Info {
        Info {
            id: "nephrite".into(),
            name: "Nephrite".into(),
            display_name: Some("Nephrite".into()),
            version: env!("CARGO_PKG_VERSION").into(),
            license: "GPL-3.0-or-later".into(),
            authors: vec!["EmuSen".into()],
            description: Some("The Sega Genesis / Mega Drive in Rust, with the Sega CD and the 32X as its attachments, written from hardware documents and graded by test ROMs. It runs the Genesis's two processors, buses, cartridges, pads, picture and sound, the PSG and the YM2612 with each model's output; the Sega CD and the 32X are still to come.".into()),
            systems: systems(),
            deterministic: true,
            ..Info::default()
        }
    }

    fn firmware_for(image: &[u8]) -> Vec<Firmware> {
        #[cfg(feature = "mcd")]
        if emusen_disc::is_sheet(image) || image.starts_with(emusen_disc::disc::CHD_MAGIC) {
            return vec![cd_bios('U'), cd_bios('E'), cd_bios('J')];
        }
        let image = &*cartridge_bytes(image);
        let media = Media::read(image);
        match media.system {
            System::Md if takes_lock_on(&media, image.len()) => lock_on_files(),
            System::Md => Vec::new(),
            #[cfg(feature = "mcd")]
            System::Mcd => vec![cd_bios(media.bios_region())],
            #[cfg(feature = "s32x")]
            System::S32x => s32x_boot(),
        }
    }

    fn settings_schema() -> Vec<Setting> {
        #[allow(unused_mut)]
        let mut v = vec![model_setting(), region_setting(), pad_setting(0), pad_setting(1)];
        #[cfg(feature = "mcd")]
        v.extend([ram_cart_setting(), beneath_setting()]);
        v
    }

    fn status_text(code: i32) -> Option<String> {
        match code {
            STATUS_IMAGE_TOO_SHORT => Some("the image is shorter than the 512 bytes of a cartridge's vector table and header".into()),
            STATUS_OTHER_SYSTEM => Some("the state was saved by Nephrite running another of its systems".into()),
            #[cfg(feature = "mcd")]
            STATUS_BAD_DISC => Some("the cue sheet, CHD or image could not be read as a Sega CD disc".into()),
            _ => None,
        }
    }

    /// The Sega CD's backup RAM, the console's own memory, and its RAM cartridge, a removable one, each a slot of its
    /// medium since core ABI 1.8 (EmuSen_SaveMedia.md §7.3).
    #[cfg(feature = "mcd")]
    fn battery_files(system: &str) -> Option<Vec<Battery>> {
        match system {
            "mcd" => Some([SaveMemory::Backup, SaveMemory::Cartridge].map(|k| crate::mcd::frontend::battery(k, save_file(k))).into()),
            // A cartridge's save RAM, and the backup RAM of a Sega CD beneath it (mode 1).
            "md" => Some(vec![Battery::game(0, ".srm"), crate::mcd::frontend::battery(SaveMemory::Backup, MODE1_BRAM)]),
            _ => None,
        }
    }

    fn create(request: &Create<'_>) -> Result<Self, i32> {
        #[cfg(feature = "mcd")]
        if crate::mcd::is_disc(request.image) {
            return Machine::create_disc(request);
        }
        if request.image.len() < MIN_IMAGE {
            detail(&format!("the image is {} bytes; a cartridge's vectors and header take 512", request.image.len()));
            return Err(STATUS_IMAGE_TOO_SHORT);
        }
        #[cfg(feature = "mcd")]
        let beneath = request.settings.get(BENEATH_KEY) == Some(BENEATH_VALUE);
        // File 11, the backup RAM of a Sega CD beneath, is core info's for every cartridge, and read only with one.
        if let Some(f) = request.files.iter().find(|f| f.which > SK_PATCH && f.which < MEDIA_FILE && f.which != MODE1_BRAM) {
            detail(&format!("file {} is not one Nephrite names", f.which));
            return Err(status::BAD_FILE);
        }
        let image = cartridge_bytes(request.image);
        let media = Media::read(&image);
        let model = region_model(Model { model2: request.settings.get(MODEL_KEY) == Some("md.model2"), ..default_model(&media) }, request.settings.get(REGION_KEY));
        // A disc's boot ROM: its market's file, else any of the three given (Nephrite_Native.md §49.2).
        #[cfg(not(feature = "mcd"))]
        let bios = None;
        #[cfg(feature = "mcd")]
        let bios = (media.system == System::Mcd).then(|| boot_rom(cd_bios(media.bios_region()).which, &request.files));
        #[cfg(feature = "mcd")]
        let mut m = if beneath && media.system == System::Md {
            // Mode 1: the market's BIOS where given, any of the three else, Nephrite's own without one.
            let region = if model.pal { 'E' } else if model.overseas { 'U' } else { 'J' };
            let bios = boot_rom(cd_bios(region).which, &request.files);
            let mut m = Machine::with_cd_beneath(&image, media, model, bios, None);
            if let Some(f) = request.files.iter().find(|f| f.which == MODE1_BRAM) {
                m.mcd_mut().expect("the Sega CD beneath").load_save_memory(SaveMemory::Backup, f.data);
            }
            m
        } else {
            Machine::with_bios(&image, media, model, bios)
        };
        #[cfg(not(feature = "mcd"))]
        let mut m = Machine::with_bios(&image, media, model, bios);
        m.apply_pads(&request.settings);
        if let Some(top) = request.files.iter().find(|f| f.which == LOCK_ON) {
            let patch = request.files.iter().find(|f| f.which == SK_PATCH).map_or(Vec::new(), |f| f.data.to_vec());
            m.hw_mut().cart.lock_on(cartridge_bytes(top.data).into_owned(), patch);
        }
        m.firmware = request.files.iter().filter(|f| f.which != 0).map(|f| f.which).collect();
        if let (Some(id), Some(file)) = (m.battery_id(), request.files.iter().find(|f| f.which == 0)) {
            if id == crate::machine::SRAM_ID {
                m.hw_mut().cart.load_battery(file.data);
            } else {
                let bytes = m.bytes_mut(id).expect("the battery's memory");
                let n = bytes.len().min(file.data.len());
                bytes[..n].copy_from_slice(&file.data[..n]);
            }
        }
        m.refresh_battery_file();
        Ok(m)
    }

    fn machine_info(&self) -> MachineInfo {
        let pal = self.hw().model.pal;
        let named = |which: u32| (which, if self.firmware.contains(&which) { FirmwareSource::File } else { FirmwareSource::Absent });
        MachineInfo {
            system: self.media.system.id().into(),
            region: Some(if pal { Region::Pal } else { Region::Ntsc }),
            frame_rate: if pal { PAL_FRAME } else { NTSC_FRAME },
            video: Video { base_width: WIDTH, base_height: HEIGHT, max_width: 320, max_height: 480, aspect: (4, 3), formats: vec![pixel::RGBA8888] },
            audio: Audio {
                rate: AUDIO_RATE,
                channels: ["FM 1", "FM 2", "FM 3", "FM 4", "FM 5", "FM 6", "PSG Tone 1", "PSG Tone 2", "PSG Tone 3", "PSG Noise"].into_iter().map(String::from).collect(),
            },
            ports: self.pad_kinds().iter().enumerate().map(|(p, &six)| Port { port: p as u32, controller: Some(if six { "md.pad6" } else { "md.pad3" }.into()) }).collect(),
            spaces: self.spaces().iter().map(|m| Space { read_only: m.read_only, cheats: m.name == "WRAM", view: m.id <= crate::genesis::debugger::Z80BUS_ID, reports_stores: crate::genesis::debugger::reports_stores(m.id), reports_loads: crate::genesis::debugger::reports_loads(m.id), byte_order: crate::genesis::debugger::byte_order(m.id), ..Space::new(m.id, m.name) }).collect(),
            processors: self.processors(),
            battery: self.batteries(),
            state: StateFormat { format: "NPHR".into(), version: STATE_VERSION as i64, loads_from: (self.oldest_state_version()..=STATE_VERSION).map(i64::from).collect() },
            phases: vec!["Run".into(), "Audio".into(), "Picture".into()],
            patches: (self.media.system == System::Md).then_some((0, 0x3F_FFFF)),
            skip_rendering_state_neutral: true,
            firmware: match self.media.system {
                #[cfg(feature = "mcd")]
                System::Md if self.mcd().is_some() => {
                    let pal = self.hw().model.pal;
                    let region = if pal { 'E' } else if self.hw().model.overseas { 'U' } else { 'J' };
                    booted_bios(cd_bios(region).which, &self.firmware)
                }
                System::Md if takes_lock_on(&self.media, self.hw().cart.rom.len()) => vec![named(LOCK_ON), named(SK_PATCH)],
                System::Md => Vec::new(),
                #[cfg(feature = "mcd")]
                System::Mcd => booted_bios(cd_bios(self.media.bios_region()).which, &self.firmware),
                #[cfg(feature = "s32x")]
                System::S32x => vec![named(S32X_68K), named(S32X_MASTER), named(S32X_SLAVE)],
            },
        }
    }

    fn advance(&mut self, _detail: &mut u64) -> Result<(), i32> {
        Machine::advance(self);
        Ok(())
    }

    fn set_options(&mut self, flags: u32) {
        self.skip = flags & emusen_native::core::flags::OPTION_SKIP_RENDERING != 0;
    }

    fn frame_count(&self) -> i64 {
        self.frames
    }

    fn phases(&self) -> Vec<i64> {
        self.phases_ns.to_vec()
    }

    fn frame_info(&self) -> FrameInfo {
        let f = &self.hw().vdp.frame;
        if self.picture.len() == f.width * f.height * 4 { FrameInfo::rgba(f.width as i32, f.height as i32) } else { FrameInfo::rgba(WIDTH as i32, HEIGHT as i32) }
    }

    fn frame(&mut self) -> &[u8] {
        &self.picture
    }

    fn audio_rate(&self) -> i32 {
        AUDIO_RATE
    }

    fn audio_buffered(&self) -> usize {
        self.audio.len()
    }

    fn drain_audio(&mut self, out: &mut [i16], max_frames: usize) -> usize {
        self.audio.drain(out, max_frames)
    }

    fn set_audio_limit(&mut self, samples: usize) {
        self.audio.set_limit(samples);
    }

    fn peek_audio(&self, out: &mut [i16]) -> usize {
        self.audio.peek(out)
    }

    fn set_mutes(&mut self, mask: u32) -> Result<(), i32> {
        self.hw_mut().sound.set_mutes(mask);
        Ok(())
    }

    fn set_settings(&mut self, settings: &Settings) -> Result<(), i32> {
        let before = self.pad_kinds();
        self.apply_pads(settings);
        // The ports' pads are machine info's, so a host that keeps it reads it again.
        if self.pad_kinds() != before {
            emit(event::MACHINE_INFO, 0, 0);
        }
        Ok(())
    }

    /// The 4 Way Play takes both ports, so port 2's choice is not used while port 1 holds it.
    fn setting_notes(&self) -> Vec<(String, String)> {
        match self.plugged[0].0 {
            Plug::FourWay => vec![(PAD_KEYS[1].into(), "The 4 Way Play on port 1 plugs into both ports, so port 2's controller is not used.".into())],
            _ => Vec::new(),
        }
    }

    fn set_buttons(&mut self, port: u32, mask: u32, changed: u32) -> Result<(), i32> {
        let p = self.pads.get_mut(port as usize).ok_or(status::NO_SUCH_PORT)?;
        *p = (*p & !changed) | (mask & changed);
        Ok(())
    }

    fn space_size(&self, space: u32) -> Result<i64, i32> {
        match space {
            M68KBUS_ID => Ok(M68KBUS_SIZE as i64),
            Z80BUS_ID => Ok(Z80BUS_SIZE as i64),
            _ => self.bytes(space).map(|m| m.len() as i64).ok_or(status::NO_SUCH_SPACE),
        }
    }

    fn space_read(&mut self, space: u32, address: u32, out: &mut [u8]) -> Result<(), i32> {
        if space == M68KBUS_ID || space == Z80BUS_ID {
            let size = if space == M68KBUS_ID { M68KBUS_SIZE } else { Z80BUS_SIZE };
            let n = out.len().min(size.saturating_sub(address as usize));
            self.read_bus(space, address, &mut out[..n]);
            out[n..].fill(0);
            return Ok(());
        }
        emusen_native::core::spaces::read_bytes(self.bytes(space).ok_or(status::NO_SUCH_SPACE)?, address, out);
        Ok(())
    }

    fn space_write(&mut self, space: u32, address: u32, data: &[u8]) -> Result<(), i32> {
        if self.spaces().iter().any(|s| s.id == space && s.read_only) {
            return Err(status::READ_ONLY);
        }
        emusen_native::core::spaces::write_bytes(self.bytes_mut(space).ok_or(status::NO_SUCH_SPACE)?, address, data);
        self.refresh_battery_file();
        Ok(())
    }

    /// `ROM_PATCHES`: the Game Genie's patches on the cartridge port, compared with the board's byte when a compare is given.
    fn set_rom_patches(&mut self, triples: &[u32]) -> Result<(), i32> {
        self.hw_mut().cart.patches = triples.chunks_exact(3).map(|t| (t[0] & 0x3F_FFFF, t[1] as u8, t[2])).collect();
        Ok(())
    }

    fn debug_hooks(&mut self) -> Option<&mut emusen_native::debug::Hooks> {
        Some(&mut self.hooks)
    }

    /// The 68000's breakpoints are the shared hooks'; the Z80's the core's own.
    fn debug_breakpoints(&mut self, processor: u32, pairs: &[i32]) -> Result<(), i32> {
        match processor {
            crate::genesis::debugger::M68K => self.hooks.set_breakpoints(pairs),
            crate::genesis::debugger::Z80 => self.z80_breakpoints = pairs.chunks_exact(2).map(|p| (p[0], p[1])).collect(),
            _ => return Err(status::NOT_SUPPORTED),
        }
        Ok(())
    }

    fn debug_run_frame(&mut self, flags: u32, detail: &mut u64) -> Result<u32, i32> {
        Ok(self.run_frame_debug_with(flags, detail))
    }

    fn debug_stopped(&self) -> u32 {
        self.debug_stopped
    }

    fn units(&self) -> Vec<Unit> {
        self.debug_units()
    }

    emusen_native::debug_forwarders!(processor, processor > crate::genesis::debugger::Z80);

    fn debug_set_register(&mut self, processor: u32, index: u32, value: u64) -> Result<(), i32> {
        Machine::debug_set_register(self, processor, index, value)
    }

    fn debug_disassemble_ex(&mut self, processor: u32, space: u32, address: u32, count: u32, flags: u32) -> Result<Vec<Instruction>, i32> {
        Machine::debug_disassemble_ex(self, processor, space, address, count, flags)
    }

    fn debug_set_trace(&mut self, processor_mask: u32, flags: u32) -> Result<(), i32> {
        if flags & !emusen_native::debug::trace_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        if processor_mask != 0 {
            let procs = self.processors();
            for bit in 0..32u32 {
                if processor_mask & (1u32 << bit) != 0 && !procs.iter().any(|p| p.id == bit) {
                    return Err(status::NOT_SUPPORTED);
                }
            }
        }
        self.debug.set_trace(processor_mask, flags);
        Ok(())
    }

    fn debug_trace_waiting(&self) -> Result<usize, i32> {
        Ok(self.debug.trace_ring.len())
    }

    fn debug_trace_drain(&mut self, out: &mut [TraceRecord]) -> Result<usize, i32> {
        Ok(self.debug.pop_trace(out))
    }

    fn debug_set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        self.debug.arm_events(categories, stop_scanline, stop_dot)
    }

    fn debug_events(&self, which: u32) -> Result<&[HwEvent], i32> {
        self.debug.events_slice(which)
    }

    fn debug_raster(&self) -> Result<RasterPos, i32> {
        Ok(crate::genesis::debugger::raster_pos(self.hw(), self.frames))
    }

    fn debug_set_cdl(&mut self, space: u32, flags: u32) -> Result<(), i32> {
        let size = self.space_size(space)? as usize;
        if flags & !emusen_native::debug::cdl_cfg::ALL != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        self.debug.set_cdl(space, size, flags);
        Ok(())
    }

    fn debug_cdl_read(&self, space: u32) -> Result<&[u8], i32> {
        self.space_size(space)?;
        Ok(self.debug.read_cdl(space))
    }

    fn debug_cdl_write(&mut self, space: u32, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        let size = self.space_size(space)? as usize;
        if mode > emusen_native::debug::cdl_write::OR {
            return Err(status::NOT_SUPPORTED);
        }
        Ok(self.debug.write_cdl(space, size, address, data, mode))
    }

    fn battery(&self, which: u32) -> Result<(&[u8], u32), i32> {
        match (which, self.battery_id()) {
            (0, Some(_)) => Ok((self.battery_bytes().expect("the battery's memory"), 0)),
            (0, None) => Ok((&[], 0)),
            #[cfg(feature = "mcd")]
            (RAM_CART, _) if self.media.system == System::Mcd => Ok((self.mcd().and_then(|m| m.save_memory(SaveMemory::Cartridge)).unwrap_or(&[]), 0)),
            #[cfg(feature = "mcd")]
            (MODE1_BRAM, _) if self.media.system == System::Md && self.mcd().is_some() => Ok((self.mcd().and_then(|m| m.save_memory(SaveMemory::Backup)).unwrap_or(&[]), 0)),
            _ => Err(status::BAD_FILE),
        }
    }

    /// Without the Sega CD built no machine has a drive, and a media call names none (EmuSen_CoreAPI.md §6.26).
    #[cfg(not(feature = "mcd"))]
    fn media_lid(&mut self, _drive: u32, _open: bool) -> Result<(), i32> {
        Err(status::NO_SUCH_DRIVE)
    }

    #[cfg(not(feature = "mcd"))]
    fn media_insert(&mut self, _drive: u32, _insert: &Insert<'_>) -> Result<(), i32> {
        Err(status::NO_SUCH_DRIVE)
    }

    #[cfg(feature = "mcd")]
    fn drives(&self) -> Vec<Drive> {
        match self.mcd() {
            Some(m) => vec![m.drive()],
            None => Vec::new(),
        }
    }

    /// The tray, opened or closed as the player would: the drive stops; closed, it reads its disc's TOC again.
    #[cfg(feature = "mcd")]
    fn media_lid(&mut self, drive: u32, open: bool) -> Result<(), i32> {
        self.mcd_mut().filter(|m| drive == m.drive().drive).ok_or(status::NO_SUCH_DRIVE)?.set_lid(open);
        Ok(())
    }

    #[cfg(feature = "mcd")]
    fn media_insert(&mut self, drive: u32, insert: &Insert<'_>) -> Result<(), i32> {
        let open = self.mcd().filter(|m| drive == m.drive().drive).ok_or(status::NO_SUCH_DRIVE)?.lid_open();
        if !open && !insert.restore {
            detail("the Sega CD's tray is closed; open it before changing the disc");
            return Err(status::LID_CLOSED);
        }
        let disc = match insert.image {
            None => None,
            Some(image) => Some(open_disc(image, &insert.files)?.0),
        };
        self.mcd_mut().expect("the drive").insert(disc);
        Ok(())
    }
}

impl Machine {
    /// A disc's machine: the disc opened from the image and its companions, the region's BIOS as the boot ROM when
    /// given (any of the three else), the RAM cartridge as the setting asks, the battery files loaded.
    #[cfg(feature = "mcd")]
    fn create_disc(request: &Create<'_>) -> Result<Machine, i32> {
        if let Some(f) = request.files.iter().find(|f| f.which > RAM_CART && f.which < MEDIA_FILE) {
            detail(&format!("file {} is not one Nephrite names", f.which));
            return Err(status::BAD_FILE);
        }
        let (disc, media) = open_disc(request.image, &request.files)?;
        let kept_apart = crate::machine::KeptApart { cartridge: request.shared_removable, backup: request.shared_console };
        let model = region_model(Model { model2: request.settings.get(MODEL_KEY) == Some("md.model2"), ..default_model(&media) }, request.settings.get(REGION_KEY));
        let bios = boot_rom(cd_bios(media.bios_region()).which, &request.files);
        let mut m = Machine::with_disc(media, model, Some(bios), Some(disc));
        m.kept_apart = kept_apart;
        m.apply_pads(&request.settings);
        m.firmware = request.files.iter().filter(|f| (TMSS..=S32X_SLAVE).contains(&f.which)).map(|f| f.which).collect();
        let s = m.mcd_mut().expect("a disc's Sega CD");
        s.apply_settings(&request.settings);
        for f in request.files.iter() {
            if let Some(&k) = [SaveMemory::Backup, SaveMemory::Cartridge].iter().find(|&&k| save_file(k) == f.which) {
                s.load_save_memory(k, f.data);
            }
        }
        Ok(m)
    }

    /// The battery files machine info names: the save RAM's, or the Sega CD's backup RAM and its cartridge's.
    fn batteries(&self) -> Vec<Battery> {
        #[cfg(feature = "mcd")]
        if self.media.system == System::Md && self.mcd().is_some() {
            let srm = self.battery_id().map(|_| Battery::game(0, ".srm"));
            return srm.into_iter().chain([crate::mcd::frontend::battery(SaveMemory::Backup, MODE1_BRAM)]).collect();
        }
        #[cfg(feature = "mcd")]
        if let Some(m) = self.mcd() {
            return m.save_memories().into_iter().map(|k| crate::mcd::frontend::battery(k, save_file(k))).collect();
        }
        self.battery_id().map(|_| Battery::game(0, ".srm")).into_iter().collect()
    }
}

emusen_native::core_exports!(
    Machine;
    phases,
    audio_peek,
    mutes,
    rom_patches,
    settings,
    setting_notes,
    debug,
    debug_stack,
    debug_registers,
    debug_disassemble,
    debug_reads,
    media,
    debug_set_register,
    debug_disassemble_ex,
    debug_trace,
    debug_events,
    debug_cdl,
);

#[cfg(test)]
#[path = "v1_tests.rs"]
mod tests;
