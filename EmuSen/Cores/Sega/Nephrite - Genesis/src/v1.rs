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
mod tests {
    use super::*;
    use crate::media::cartridge;

    fn ports(m: &Machine) -> Vec<String> {
        m.machine_info().ports.iter().map(|p| p.controller.clone().unwrap()).collect()
    }

    fn set(m: &mut Machine, a: &str, b: &str) {
        m.set_settings(&Settings::from_pairs(vec![("pad1".into(), a.into()), ("pad2".into(), b.into())])).unwrap();
    }

    fn create(image: &[u8], files: Vec<emusen_native::abi::File<'_>>) -> Result<Machine, i32> {
        Machine::create(&Create { image, settings: Settings::default(), files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None })
    }

    // The debugger's two processors and their buses through the ABI: listed, sized, read without side effects, refused a write (Nephrite_Native.md §41).
    #[test]
    fn the_processors_and_their_buses_reach_the_host() {
        let mut m = create(&cartridge("SEGA GENESIS", "JUE", None), vec![]).unwrap();
        let info = m.machine_info();
        assert_eq!(info.processors.iter().map(|p| (p.name.as_str(), p.pc_bits, p.registers.len(), p.code_space)).collect::<Vec<_>>(), [("M68K", 24, 20, Some(0)), ("Z80", 16, 18, Some(1))]);
        assert_eq!(info.state.loads_from, [16, 17, 18, 19, 20]);
        assert_eq!(info.spaces.iter().filter(|s| s.view).map(|s| (s.name.as_str(), s.read_only)).collect::<Vec<_>>(), [("M68KBUS", true), ("Z80BUS", true)]);
        assert_eq!((Core::space_size(&m, 0), Core::space_size(&m, 1)), (Ok(1 << 24), Ok(1 << 16)));
        let mut out = [0u8; 16];
        Core::space_read(&mut m, 0, 0x100, &mut out).unwrap();
        assert_eq!(&out, b"SEGA GENESIS    ");
        Core::space_read(&mut m, 1, 0xFFF8, &mut out).unwrap();
        assert_eq!(out[8..], [0; 8], "past the bus's end reads zero");
        assert_eq!(Core::space_write(&mut m, 0, 0xFF_0000, &[1]), Err(status::READ_ONLY));
        assert_eq!(Core::debug_registers(&m, 0).map(|r| r.len()), Ok(20));
        assert_eq!(Core::debug_disassemble(&mut m, 2, 0, 0, 1).map(|l| l.len()), Err(status::NOT_SUPPORTED));
        assert_eq!(Core::debug_disassemble(&mut m, 0, 0, 0x100, 1).map(|l| l.len()), Ok(1));
    }

    #[test]
    fn the_stub_reports_each_system_and_a_blank_picture() {
        let mut md = create(&cartridge("SEGA GENESIS", "JUE", None), vec![]).unwrap();
        let info = md.machine_info();
        assert_eq!((info.system.as_str(), info.region, info.frame_rate), ("md", Some(Region::Ntsc), NTSC_FRAME));
        assert_eq!(info.spaces.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["M68KBUS", "Z80BUS", "WRAM", "Z80RAM", "VRAM", "CRAM", "VSRAM", "ROM"]);
        assert_eq!(info.spaces.iter().filter_map(|s| Some((s.name.as_str(), s.byte_order?))).collect::<Vec<_>>(), [("Z80BUS", "little"), ("Z80RAM", "little")], "the Z80's words, and the system's order elsewhere (Nephrite_Native.md §66.5)");
        assert!(md.frame().chunks(4).all(|p| p == [0, 0, 0, 255]) && md.frame().len() == 320 * 224 * 4);

        let pal = create(&cartridge("SEGA MEGA DRIVE", "E", None), vec![]).unwrap();
        assert_eq!((pal.machine_info().region, pal.machine_info().frame_rate), (Some(Region::Pal), PAL_FRAME));

        assert!(Machine::firmware_for(&cartridge("SEGA GENESIS", "U", None)).is_empty());
        #[cfg(feature = "s32x")]
        {
            let s32x = create(&cartridge("SEGA 32X", "U", None), vec![]).unwrap();
            assert_eq!(s32x.machine_info().system, "32x");
            assert_eq!(Machine::firmware_for(&cartridge("SEGA 32X", "U", None)).len(), 3);
        }
        #[cfg(feature = "mcd")]
        {
            let mut iso = vec![0u8; 0x8000];
            iso[..14].copy_from_slice(crate::mcd::DISC_SIGNATURE);
            iso[0x1F0] = b'E';
            let mcd = create(&iso, vec![]).unwrap();
            let info = mcd.machine_info();
            assert_eq!((info.system.as_str(), info.region), ("mcd", Some(Region::Pal)));
            assert_eq!(info.battery[0].suffix, ".brm");
            assert_eq!(Machine::firmware_for(&iso)[0].name, "bios_CD_E.bin");
            assert_eq!(info.firmware, vec![(CD_BIOS_E, FirmwareSource::Replacement)]);
            // With only another market's BIOS given, that one boots, and machine info names it.
            let bios = vec![0u8; 0x2_0000];
            let mcd = create(&iso, vec![emusen_native::abi::File { which: CD_BIOS_U, data: &bios }]).unwrap();
            assert_eq!(mcd.machine_info().firmware, vec![(CD_BIOS_U, FirmwareSource::File)]);
            let mcd = create(&iso, vec![emusen_native::abi::File { which: CD_BIOS_U, data: &bios }, emusen_native::abi::File { which: CD_BIOS_E, data: &bios }]).unwrap();
            assert_eq!(mcd.machine_info().firmware, vec![(CD_BIOS_E, FirmwareSource::File)]);
        }
    }

    #[test]
    fn the_rates_are_the_documented_clocks_over_a_frame() {
        let hz = |(n, d): (u64, u64)| n as f64 / d as f64;
        assert!((hz(NTSC_FRAME) - 59.9227).abs() < 1e-4, "{}", hz(NTSC_FRAME));
        assert!((hz(PAL_FRAME) - 49.7015).abs() < 1e-4, "{}", hz(PAL_FRAME));
    }

    #[test]
    fn a_short_image_is_refused_and_the_battery_file_is_read() {
        assert_eq!(create(&[0u8; 100], vec![]).err(), Some(STATUS_IMAGE_TOO_SHORT));
        let mut ra = [0u8; 12];
        ra[..4].copy_from_slice(&[b'R', b'A', 0xF8, 0x20]);
        ra[4..8].copy_from_slice(&0x20_0001u32.to_be_bytes());
        ra[8..12].copy_from_slice(&0x20_3FFFu32.to_be_bytes());
        let save = vec![0xA5u8; 8192];
        let m = create(&cartridge("SEGA GENESIS", "U", Some(ra)), vec![emusen_native::abi::File { which: 0, data: &save }]).unwrap();
        assert!(m.battery(0).unwrap().0.iter().skip(1).step_by(2).take(8192).eq(save.iter()), "the save RAM's odd lane, by address");
        assert_eq!(m.machine_info().battery[0].suffix, ".srm");
        assert_eq!(create(&cartridge("SEGA GENESIS", "U", None), vec![emusen_native::abi::File { which: 10, data: &save }]).err(), Some(status::BAD_FILE));
    }

    #[test]
    fn the_rom_is_read_only_and_the_pads_keep_unchanged_bits() {
        let mut m = create(&cartridge("SEGA GENESIS", "U", None), vec![]).unwrap();
        assert_eq!(m.space_write(crate::machine::ROM_ID, 0, &[1]), Err(status::READ_ONLY));
        m.set_buttons(0, 0b1010, 0b1111).unwrap();
        m.set_buttons(0, 0b0001, 0b0001).unwrap();
        assert_eq!(m.pads[0], 0b1011);
        assert_eq!((m.set_buttons(7, 1, 1), m.set_buttons(8, 1, 1)), (Ok(()), Err(status::NO_SUCH_PORT)), "eight pads at the most, a Team Player on each port");
    }

    #[test]
    fn the_descriptors_are_valid_and_every_system_has_both_pads() {
        let info = Machine::info();
        let built = [("md", true), ("mcd", cfg!(feature = "mcd")), ("32x", cfg!(feature = "s32x"))];
        assert_eq!(info.systems.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), built.iter().filter(|b| b.1).map(|b| b.0).collect::<Vec<_>>());
        for s in &info.systems {
            assert_eq!(s.controllers.iter().map(|c| c.buttons.len()).collect::<Vec<_>>(), [8, 12]);
            assert!(s.firmware.iter().all(|f| !f.required));
        }
    }

    /// ROM_PATCHES: a patch answers every read of the cartridge at its address, a compare only where the board's byte is
    /// it; clearing them gives the board's bytes back. The range is the cartridge port's, on the Genesis alone.
    #[test]
    fn rom_patches_answer_for_the_cartridge_port() {
        let mut m = create(&cartridge("SEGA GENESIS", "U", None), vec![]).unwrap();
        assert_eq!(m.machine_info().patches, Some((0, 0x3F_FFFF)));
        let board = m.hw().cart.read16(0x100);
        assert_eq!(board, u16::from_be_bytes(*b"SE"));
        m.set_rom_patches(&[0x100, 0x12, sys::flags::NO_COMPARE, 0x101, 0x34, b'E' as u32, 0x102, 0x56, 0x00]).unwrap();
        assert_eq!((m.hw().cart.read16(0x100), m.hw().cart.read8(0x102)), (0x1234, b'G'));
        m.set_rom_patches(&[]).unwrap();
        assert_eq!(m.hw().cart.read16(0x100), board);
        #[cfg(feature = "s32x")]
        assert_eq!(create(&cartridge("SEGA 32X", "U", None), vec![]).unwrap().machine_info().patches, None);
    }

    /// The region setting chooses the version register's market and the picture's rate at create; `auto` is the header's.
    #[test]
    fn the_region_setting_chooses_the_market_and_the_rate() {
        let image = cartridge("SEGA GENESIS", "U", None);
        let made = |region: &str| Machine::create(&Create { image: &image, settings: Settings::from_pairs(vec![(REGION_KEY.into(), region.into())]), files: vec![], pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None }).unwrap();
        for (region, overseas, pal) in [("auto", true, false), ("md.us", true, false), ("md.eu", true, true), ("md.jp", false, false), ("md.asia", false, true)] {
            let m = made(region);
            let version = m.hw().io.read(0xA1_0001, 0);
            assert_eq!((version >> 7 & 1 != 0, version >> 6 & 1 != 0), (overseas, pal), "{region}");
            assert_eq!(m.machine_info().frame_rate, if pal { PAL_FRAME } else { NTSC_FRAME }, "{region}");
        }
        // From the cartridge: the first of the Americas, Japan and Europe the header allows (the plan's Q6).
        for (header, overseas, pal) in [("JUE", true, false), ("U", true, false), ("JU", true, false), ("UE", true, false), ("J", false, false), ("JE", false, false), ("E", true, true), ("", true, false)] {
            let m = create(&cartridge("SEGA GENESIS", header, None), vec![]).unwrap();
            let version = m.hw().io.read(0xA1_0001, 0);
            assert_eq!((version >> 7 & 1 != 0, version >> 6 & 1 != 0), (overseas, pal), "a header of {header:?}");
        }
        assert!(Machine::settings_schema().iter().all(|s| s.check().is_ok()));
        assert!(Machine::settings_schema().iter().filter(|s| [MODEL_KEY, REGION_KEY].contains(&s.key.as_str())).all(|s| matches!(s.scope, Scope::Create)));
    }

    /// A save RAM's battery file is Genesis Plus GX's: 64 KiB, each byte at its address less the RAM's even start, `$FF`
    /// between; it round-trips, and the one-lane form BlastEm writes, and PicoDrive's range in both lanes, are read too
    /// (Nephrite_Native.md §33).
    #[test]
    fn a_battery_file_is_genesis_plus_gxs_and_the_other_forms_are_read() {
        let mut ra = [0u8; 12];
        ra[..4].copy_from_slice(&[b'R', b'A', 0xF8, 0x20]);
        ra[4..8].copy_from_slice(&0x20_0001u32.to_be_bytes());
        ra[8..12].copy_from_slice(&0x20_03FFu32.to_be_bytes());
        let image = cartridge("SEGA GENESIS", "U", Some(ra));
        let made = |file: &[u8]| create(&image, vec![emusen_native::abi::File { which: 0, data: file }]).unwrap();
        let lane: Vec<u8> = (0..512u32).map(|i| (i * 7 + 3) as u8).collect();
        let mut gpgx = vec![0xFFu8; 0x1_0000];
        lane.iter().enumerate().for_each(|(i, &b)| gpgx[2 * i + 1] = b);
        let m = made(&lane);
        assert_eq!(m.battery(0).unwrap().0, &gpgx[..]);
        assert_eq!(made(m.battery(0).unwrap().0).battery(0).unwrap().0, &gpgx[..]);
        let mut pico = vec![0u8; 1024];
        lane.iter().enumerate().for_each(|(i, &b)| pico[2 * i + 1] = b);
        assert_eq!(made(&pico).battery(0).unwrap().0, &gpgx[..]);
        let mut m = made(&lane);
        assert_eq!(m.hw().cart.read8(0x20_0003), lane[1]);
        m.space_write(crate::machine::SRAM_ID, 1, &[0x5A]).unwrap();
        assert_eq!(m.battery(0).unwrap().0[3], 0x5A);
        let state = { let mut b = vec![0; m.state_size()]; let n = m.save_state(&mut b).unwrap(); b.truncate(n); b };
        m.space_write(crate::machine::SRAM_ID, 1, &[0x00]).unwrap();
        m.load_state(&state).unwrap();
        assert_eq!(m.battery(0).unwrap().0[3], 0x5A);
    }

    /// A save RAM on both lanes from an odd start, as Tecmo Super Bowl's header declares it, is filed by address too.
    #[test]
    fn a_two_lane_save_ram_is_filed_by_address() {
        let mut ra = [0u8; 12];
        ra[..4].copy_from_slice(&[b'R', b'A', 0xE0, 0x20]);
        ra[4..8].copy_from_slice(&0x20_0001u32.to_be_bytes());
        ra[8..12].copy_from_slice(&0x20_3FFFu32.to_be_bytes());
        let image = cartridge("SEGA GENESIS", "U", Some(ra));
        let mut m = create(&image, vec![]).unwrap();
        m.space_write(crate::machine::SRAM_ID, 0, &[0x10, 0x11]).unwrap();
        let file = m.battery(0).unwrap().0.to_vec();
        assert_eq!((file.len(), file[0], file[1], file[2], file[3]), (0x1_0000, 0xFF, 0x10, 0x11, 0xFF));
        let again = create(&image, vec![emusen_native::abi::File { which: 0, data: &file }]).unwrap();
        assert_eq!(again.battery(0).unwrap().0, &file[..]);
    }

    /// Madden NFL 98's serial on a header that declares no save RAM: the machine has the battery and its file, the odd
    /// bytes from `$200001` hold what is written with no register set, and the even bytes are the ROM's (§46.2).
    #[test]
    fn a_cartridge_whose_header_omits_its_save_ram_has_it_by_its_serial() {
        let mut image = cartridge("SEGA GENESIS", "U", None);
        assert!(create(&image, vec![]).unwrap().machine_info().battery.is_empty(), "a serial not listed has none");
        image[0x180..0x18E].copy_from_slice(b"GM T-172196-00");
        let mut m = create(&image, vec![]).unwrap();
        assert_eq!(m.machine_info().battery[0].suffix, ".srm");
        let under = m.hw().cart.read8(0x20_0000);
        assert_eq!(m.hw().cart.read8(0x20_46B5), 0xFF, "empty, where the game finds no table");
        m.hw_mut().cart.write8(0x20_0001, 0x44);
        m.hw_mut().cart.write8(0x20_FFFF, 0x4A);
        m.hw_mut().cart.write8(0x20_0000, 0x99);
        assert_eq!((m.hw().cart.read8(0x20_0001), m.hw().cart.read8(0x20_FFFF), m.hw().cart.read8(0x20_0000)), (0x44, 0x4A, under));
        m.refresh_battery_file();
        let file = m.battery(0).unwrap().0;
        assert_eq!((file.len(), file[1], file[0xFFFF]), (0x1_0000, 0x44, 0x4A));
    }

    /// The model setting chooses the sound chip and the output circuit at create: model 1 unless model 2 is asked for.
    #[test]
    fn the_model_setting_chooses_the_sound_chip_and_circuit() {
        let image = cartridge("SEGA GENESIS", "U", None);
        let made = |settings: Vec<(String, String)>| Machine::create(&Create { image: &image, settings: Settings::from_pairs(settings), files: vec![], pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None }).unwrap();
        let sound = |m: &Machine| (m.hw().sound.ym.discrete, m.hw().sound.circuit);
        assert_eq!(sound(&made(vec![])), (true, crate::genesis::sound::Circuit::MODEL1));
        assert_eq!(sound(&made(vec![(MODEL_KEY.into(), "md.model1".into())])), (true, crate::genesis::sound::Circuit::MODEL1));
        assert_eq!(sound(&made(vec![(MODEL_KEY.into(), "md.model2".into())])), (false, crate::genesis::sound::Circuit::MODEL2));
    }

    #[test]
    fn the_pad_settings_choose_each_ports_controller() {
        assert!(Machine::settings_schema().iter().all(|s| s.check().is_ok()));
        let image = cartridge("SEGA GENESIS", "U", None);
        let settings = Settings::from_pairs(vec![("pad2".into(), "md.pad6".into())]);
        let mut m = Machine::create(&Create { image: &image, settings, files: vec![], pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None }).unwrap();
        assert_eq!(ports(&m), ["md.pad3", "md.pad6"]);
        m.set_settings(&Settings::from_pairs(vec![("pad1".into(), "md.pad6".into()), ("pad2".into(), "md.pad3".into())])).unwrap();
        assert_eq!(ports(&m), ["md.pad6", "md.pad3"]);
        m.advance();
        assert!(m.hw().io.pads[0].six && !m.hw().io.pads[1].six);
    }

    // A J-Cart's two three-button pads follow the console ports' pads in machine info and take those players' buttons, where they fit (Nephrite_Native.md §48).
    #[test]
    fn a_j_cart_adds_two_players_after_the_ports() {
        let mut image = cartridge("SEGA GENESIS", "U", None);
        image[0x180..0x18E].copy_from_slice(b"GM T-120096-50");
        let mut m = create(&image, vec![]).unwrap();
        assert_eq!(ports(&m), ["md.pad3"; 4]);
        set(&mut m, "md.pad6", "md.pad6");
        assert_eq!(ports(&m), ["md.pad6", "md.pad6", "md.pad3", "md.pad3"]);
        for port in 0..4 {
            Core::set_buttons(&mut m, port, 1 << port, u32::MAX).unwrap();
        }
        m.advance();
        assert_eq!(m.hw().io.pads.map(|p| (p.buttons, p.six))[..5], [(1, true), (2, true), (4, false), (8, false), (0, false)]);
        set(&mut m, "md.teamplayer3", "md.pad3");
        assert_eq!(ports(&m).len(), 7);
        set(&mut m, "md.teamplayer3", "md.teamplayer3");
        assert_eq!(ports(&m).len(), 8, "no room for the J-Cart's two");
    }

    // A port may hold an adapter: the players are port 1's pads and then port 2's, each of its port's kind, and every player's buttons reach its pad (Nephrite_Native.md §44).
    #[test]
    fn the_pad_settings_plug_in_the_adapters_and_number_the_players() {
        use crate::genesis::io::Plug;
        let schema = Machine::settings_schema();
        let choices = |key: &str| match &schema.iter().find(|s| s.key == key).unwrap().kind {
            SettingKind::Choice(c) => c.iter().map(|c| c.value.clone()).collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        assert_eq!(choices("pad1"), ["md.pad3", "md.pad6", "md.teamplayer3", "md.teamplayer6", "md.4way3", "md.4way6"]);
        assert_eq!(choices("pad2"), ["md.pad3", "md.pad6", "md.teamplayer3", "md.teamplayer6"]);
        let image = cartridge("SEGA GENESIS", "U", None);
        let mut m = create(&image, vec![]).unwrap();
        set(&mut m, "md.teamplayer6", "md.pad3");
        assert_eq!(ports(&m), ["md.pad6", "md.pad6", "md.pad6", "md.pad6", "md.pad3"]);
        assert!(m.setting_notes().is_empty());
        set(&mut m, "md.pad6", "md.teamplayer3");
        assert_eq!(ports(&m), ["md.pad6", "md.pad3", "md.pad3", "md.pad3", "md.pad3"]);
        for port in 0..5 {
            Core::set_buttons(&mut m, port, 1 << port, u32::MAX).unwrap();
        }
        m.advance();
        let io = &m.hw().io;
        assert_eq!((io.plugs, io.pad_count()), ([Plug::Pad, Plug::TeamPlayer], 5));
        assert_eq!(io.pads.map(|p| (p.buttons, p.six))[..6], [(1, true), (2, false), (4, false), (8, false), (16, false), (0, false)]);
        set(&mut m, "md.teamplayer3", "md.teamplayer6");
        assert_eq!(ports(&m).len(), 8);
        set(&mut m, "md.4way3", "md.pad6");
        assert_eq!(ports(&m), ["md.pad3"; 4]);
        assert_eq!(m.setting_notes().iter().map(|n| n.0.as_str()).collect::<Vec<_>>(), ["pad2"]);
        m.advance();
        assert_eq!(m.hw().io.plugs[0], Plug::FourWay);
        set(&mut m, "md.pad3", "md.4way3");
        assert_eq!(ports(&m), ["md.pad3", "md.pad3"], "the 4 Way Play is port 1's choice alone");
        assert_eq!(Core::set_buttons(&mut m, 8, 1, 1), Err(status::NO_SUCH_PORT));
    }

    /// A Sega CD disc of `sectors` 2,048-byte sectors whose system area names `title`.
    #[cfg(feature = "mcd")]
    fn disc_image(title: &str, sectors: usize) -> Vec<u8> {
        let mut d = vec![0u8; sectors * 2048];
        d[..16].copy_from_slice(b"SEGADISCSYSTEM  ");
        d[0x100..0x110].copy_from_slice(b"SEGA MEGA DRIVE ");
        d[0x120..0x120 + title.len()].copy_from_slice(title.as_bytes());
        d[0x1F0] = b'U';
        d
    }

    // A disc through create: the Sega CD's machine with its drive, memories, battery files and state, and its refusals (Nephrite_Native.md §53).
    #[cfg(feature = "mcd")]
    #[test]
    fn a_disc_makes_a_sega_cds_machine() {
        let iso = disc_image("A", 40);
        let mut m = create(&iso, vec![]).unwrap();
        let info = m.machine_info();
        assert_eq!(info.system, "mcd");
        assert_eq!(info.state.loads_from, [20]);
        assert_eq!(info.battery.iter().map(|b| (b.which, b.suffix.as_str())).collect::<Vec<_>>(), [(0, ".brm")]);
        for name in ["PRGRAM", "WORDRAM", "PCMRAM", "BRAM"] {
            assert!(info.spaces.iter().any(|s| s.name == name), "{name}");
        }
        assert_eq!(m.drives().len(), 1);
        for _ in 0..3 {
            Core::advance(&mut m, &mut 0).unwrap();
        }
        // A state round trips, and is refused over another disc and over a Genesis state's version.
        let mut st = vec![0; m.state_size()];
        m.save_state(&mut st).unwrap();
        let mut same = create(&iso, vec![]).unwrap();
        same.load_state(&st).unwrap();
        assert_eq!(same.frames, 3);
        let mut other = create(&disc_image("B", 41), vec![]).unwrap();
        assert_eq!(emusen_native::ffi::Status::status(&other.load_state(&st).unwrap_err()), status::WRONG_MEDIA);
        let mut old = st.clone();
        old[4..8].copy_from_slice(&19i32.to_le_bytes());
        assert_eq!(emusen_native::ffi::Status::status(&same.load_state(&old).unwrap_err()), emusen_native::ffi::status::VERSION);
        // The tray: a disc changes only with it open.
        let insert = |image: &'static [u8]| Insert { image: Some(image), files: Vec::new(), restore: false };
        let b: &'static [u8] = Box::leak(disc_image("B", 41).into_boxed_slice());
        assert_eq!(m.media_insert(0, &insert(b)).err(), Some(status::LID_CLOSED));
        m.media_lid(0, true).unwrap();
        assert!(m.drives()[0].lid_open);
        m.media_insert(0, &insert(b)).unwrap();
        m.media_lid(0, false).unwrap();
        other.load_state(&{
            let mut s = vec![0; m.state_size()];
            m.save_state(&mut s).unwrap();
            s
        })
        .unwrap();
        // Not a disc: a sheet whose track is no Sega CD's.
        let bad = create(b"FILE \"a.bin\" BINARY\nTRACK 01 MODE1/2048\nINDEX 01 00:00:00\n", vec![emusen_native::abi::File { which: MEDIA_FILE, data: &vec![0u8; 2048 * 4] }]);
        assert_eq!(bad.err(), Some(STATUS_BAD_DISC));
    }

    // A disc's machine with its RAM cartridge, the layout pinned as the cartridge's is, before the attachment interface (Nephrite_Attachments.md §7.1).
    #[cfg(feature = "mcd")]
    #[test]
    fn a_disc_machines_layout_is_pinned() {
        let iso = disc_image("A", 40);
        let m = Machine::create(&Create { image: &iso, settings: Settings::parse(b"ramcart=mcd.ramcart").unwrap(), files: vec![], pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None }).unwrap();
        assert_eq!(
            m.layout(),
            concat!(
                "0 4 u32 Magic\n4 4 i32 Version\n8 1 u8 System\n9 8 i64 Frames\n17 65536 u8[65536] WRAM\n",
                "65553 8192 u8[8192] Z80RAM\n73745 65536 u8[65536] VRAM\n139281 128 u8[128] CRAM\n",
                "139409 80 u8[80] VSRAM\n139489 524288 u8[524288] PRGRAM\n663777 262144 u8[262144] WORDRAM\n",
                "925921 65536 u8[65536] PCMRAM\n991457 8192 u8[8192] BRAM\n999649 131072 u8[131072] CARTRAM\n",
                "1130721 32 u32[8] M68000.D\n1130753 32 u32[8] M68000.A\n1130785 4 u32 M68000.OtherSp\n",
                "1130789 2 u16 M68000.Sr\n1130791 4 u32 M68000.Pc\n1130795 4 u16[2] M68000.Prefetch\n",
                "1130799 1 bool M68000.Stopped\n1130800 1 bool M68000.Halted\n1130801 1 u8 M68000.LastLevel\n",
                "1130802 1 bool M68000.TracePending\n1130803 4 u32 M68000.TraceResume\n1130807 8 u16[4] Z80.Main\n",
                "1130815 8 u16[4] Z80.Alternate\n1130823 4 u16[2] Z80.Index\n1130827 2 u16 Z80.Sp\n",
                "1130829 2 u16 Z80.Pc\n1130831 1 u8 Z80.I\n1130832 1 u8 Z80.R\n1130833 2 u16 Z80.Wz\n",
                "1130835 1 u8 Z80.Q\n1130836 1 bool Z80.P\n1130837 1 bool Z80.Iff1\n1130838 1 bool Z80.Iff2\n",
                "1130839 1 u8 Z80.Im\n1130840 1 bool Z80.EiPending\n1130841 1 bool Z80.Halted\n",
                "1130842 24 u8[24] VdpRegisters\n1130866 5 bool[5] VdpLatches\n1130871 4 u32 HvLatch\n",
                "1130875 1 u8 VdpCode\n1130876 2 u16 VdpAddress\n1130878 1 u8 VdpLineCounter\n",
                "1130879 24 u16[12] VdpFifo\n1130903 2 u8[2] VdpFifoPointers\n1130905 32 u64[4] VdpFifoReady\n",
                "1130937 264 u64[33] VdpLanding\n1131201 2 u16 VdpReadBuffer\n1131203 32 u64[4] VdpDma\n",
                "1131235 16 u64[2] VdpTimes\n1131251 320 u8[320] SpriteCache\n1131571 3 bool[3] SpriteFlags\n",
                "1131574 2 u16 VscrollLatch\n1131576 2 u8[2] Field\n1131578 320 u8[320] SpriteLineBuffer\n",
                "1131898 80 u8[80] LineVsram\n1131978 4 u16[2] LineHscroll\n1131982 2 u8[2] LineWindow\n",
                "1131984 4 u16[2] OpenLine\n1131988 640 u8[640] OpenLineSprites\n1132628 80 u8[80] OpenLineVsram\n",
                "1132708 4 u16[2] OpenLineScroll\n1132712 2 u8[2] OpenLineWindow\n1132714 4 u16[2] FrameSize\n",
                "1132718 3 u8[3] IoData\n1132721 3 u8[3] IoCtrl\n1132724 3 u8[3] IoTx\n1132727 3 u8[3] IoSctrl\n",
                "1132730 8 bool[8] PadTh\n1132738 8 u8[8] PadFalls\n1132746 64 u64[8] PadLastFall\n",
                "1132810 6 u8[6] Taps\n1132816 1 u8 SramRegister\n1132817 1 bool Mapper\n",
                "1132818 8 u8[8] MapperPages\n1132826 80 u64[10] Clocks\n1132906 4 u32 Line\n1132910 2 u16 Z80Bank\n",
                "1132912 2 u16 OpenBus\n1132914 4 bool[4] Lines\n1132918 4 u8[4] Tmss\n",
                "1132922 256 u8[256] Sound.Part0\n1133178 256 u8[256] Sound.Part1\n",
                "1133434 6 u8[6] Sound.AddressPartFlags\n1133440 4 u16[2] Sound.Counters\n",
                "1133444 24 u64[3] Sound.Times\n1133468 8 i32[2] Sound.Out\n1133476 24 i32[6] Sound.Channels\n",
                "1133500 5 u8[5] Sound.Timers\n1133505 40 u64[5] Sound.TimersAndCounts\n",
                "1133545 1024 u64[128] Sound.Writes\n1134569 32 u64[4] Sound.Csm\n",
                "1134601 1056 u64[132] Sound.FmOperators\n1135657 24 bool[24] Sound.FmKeys\n",
                "1135681 16 u64[2] Sound.FmEnvelope\n1135697 4 u8[4] Sound.FmLatches\n1135701 3 u8[3] Sound.FmLfo\n",
                "1135704 31 bool[31] Sound.FmSsgKeys\n1135735 48 u16[24] Sound.FmShown\n1135783 6 u16[3] Sound.Tone\n",
                "1135789 4 u8[4] Sound.Volume\n1135793 3 u8[3] Sound.NoiseLatchStereo\n",
                "1135796 8 u16[4] Sound.Counter\n1135804 4 bool[4] Sound.Bit\n1135808 2 u16 Sound.Shift\n",
                "1135810 16 u64[2] Sound.PsgTimeAndTime\n1135826 80 i32[20] Sound.Lines\n",
                "1135906 8 i32[2] Sound.Level\n1135914 24 u64[3] Sound.Sum\n1135938 1024 u64[128] Sound.Pending\n",
                "1136962 8 i32[2] Sound.Level\n1136970 24 u64[3] Sound.Sum\n1136994 1024 u64[128] Sound.Pending\n",
                "1138018 88 u64[11] Sound.Circuit\n1138106 160 u64[20] Sound.CircuitSides\n",
                "1138266 32 u32[8] SubCpu.D\n1138298 32 u32[8] SubCpu.A\n1138330 4 u32 SubCpu.OtherSp\n",
                "1138334 2 u16 SubCpu.Sr\n1138336 4 u32 SubCpu.Pc\n1138340 4 u16[2] SubCpu.Prefetch\n",
                "1138344 1 bool SubCpu.Stopped\n1138345 1 bool SubCpu.Halted\n1138346 1 u8 SubCpu.LastLevel\n",
                "1138347 1 bool SubCpu.TracePending\n1138348 4 u32 SubCpu.TraceResume\n1138352 8 u64 SubClock\n",
                "1138360 3 bool[3] GateLines\n1138363 11 u8[11] GateBytes\n1138374 4 u16[2] GateWords\n",
                "1138378 16 u16[8] Commands\n1138394 16 u16[8] Statuses\n1138410 32 u64[4] GateTimes\n",
                "1138442 5 u8[5] WordRamSwitches\n1138447 1 bool SubParked\n1138448 4 u32 SubOwed\n",
                "1138452 0 u64[0] SubOwedWrites\n1138452 36 u8[36] PcmBytes\n1138488 32 u16[16] PcmWords\n",
                "1138520 32 u32[8] PcmAddresses\n1138552 8 u64 PcmNext\n1138560 16 u64[2] PcmLowPass\n",
                "1138576 4 u32 PcmQueued\n1138580 0 u64[0] PcmQueue\n1138580 2 u16 Fader\n",
                "1138582 28 u32[7] DriveMode\n1138610 40 u64[5] DriveWords\n1138650 20 u8[20] DriveNibbles\n",
                "1138670 4 bool[4] DriveFlags\n1138674 2 u8[2] DriveReport\n1138676 16384 u8[16384] CdcBuffer\n",
                "1155060 5 u8[5] CdcBytes\n1155065 10 u16[5] CdcCounters\n1155075 8 u8[8] CdcHeader\n",
                "1155083 6 bool[6] CdcFlags\n1155089 24 u64[3] CdcTimes\n1155113 8 i32[2] Cdda.Level\n",
                "1155121 24 u64[3] Cdda.Sum\n1155145 1024 u64[128] Cdda.Pending\n1156169 20 i32[5] Cdda.MixLevels\n",
                "1156189 32 u64[4] Cdda.Deemphasis\n1156221 32 i32[8] Cdda.CddaHistory\n",
                "1156253 4 u32 Cdda.CddaQueued\n1156257 0 u64[0] Cdda.CddaQueue\n1156257 1 bool CartWritable\n",
                "1156258 5 u8[5] AsicBytes\n1156263 8 u16[4] AsicWords\n1156271 24 u64[3] AsicTimes\n",
                "1156295 8 u64 DiscFingerprint\n",
            )
        );
    }

    // Each part lists its spaces from its own range of ids, so that an id never moves between systems (Nephrite_Attachments.md §3.5).
    #[cfg(feature = "mcd")]
    #[test]
    fn each_part_lists_its_spaces_in_its_range() {
        use crate::interface::{AttachmentView, GENESIS_SPACES, MCD_SPACES};
        let iso = disc_image("A", 40);
        let m = Machine::create(&Create { image: &iso, settings: Settings::parse(b"ramcart=mcd.ramcart").unwrap(), files: vec![], pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None }).unwrap();
        let mut sega_cd = Vec::new();
        m.mcd().unwrap().spaces(&mut sega_cd);
        assert_eq!(sega_cd.iter().map(|s| s.name).collect::<Vec<_>>(), ["PRGRAM", "WORDRAM", "PCMRAM", "BRAM", "CARTRAM"]);
        assert!(sega_cd.iter().all(|s| MCD_SPACES.contains(&s.id)));
        assert!(m.spaces().iter().filter(|s| !sega_cd.contains(s)).all(|s| GENESIS_SPACES.contains(&s.id)));
    }

    // The backup RAM cartridge: plugged in by its setting, its bytes the second battery file, loaded at create.
    #[cfg(feature = "mcd")]
    #[test]
    fn the_ram_cartridge_is_a_setting_and_a_battery_file() {
        let iso = disc_image("A", 40);
        let settings = Settings::parse(b"ramcart=mcd.ramcart").unwrap();
        let mut crm = vec![0u8; 0x2_0000];
        crm[7] = 0x5A;
        let brm = vec![0x11u8; 0x2000];
        let m = Machine::create(&Create { image: &iso, settings, files: vec![emusen_native::abi::File { which: 0, data: &brm }, emusen_native::abi::File { which: RAM_CART, data: &crm }], pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None }).unwrap();
        let info = m.machine_info();
        assert_eq!(info.battery.iter().map(|b| (b.which, b.suffix.as_str())).collect::<Vec<_>>(), [(0, ".brm"), (RAM_CART, ".crm")]);
        assert_eq!(m.battery(RAM_CART).unwrap().0[7], 0x5A);
        assert_eq!(m.battery(0).unwrap().0[0], 0x11);
        assert!(info.spaces.iter().any(|s| s.name == "CARTRAM"));
        assert_eq!(Machine::battery_files("mcd").unwrap().len(), 2);
    }

    /// Since core ABI 1.8 (EmuSen_SaveMedia.md §7.3): the backup RAM is the console's and the cartridge removable, each
    /// a slot of its medium; made with the host's flags, a state load leaves both as they stand, made without them it
    /// puts the state's back, as before.
    #[cfg(feature = "mcd")]
    #[test]
    fn the_backup_ram_and_the_cartridge_are_kept_apart_under_the_flags() {
        let listed: Vec<(u32, BatteryKind, Option<String>, Option<String>)> = Machine::battery_files("mcd").unwrap().into_iter().map(|b| (b.which, b.kind, b.medium, b.label)).collect();
        assert_eq!(listed, [(0, BatteryKind::Console, Some("mcd.backup".into()), Some("Inside the console".into())), (RAM_CART, BatteryKind::Removable, Some("mcd.ramcart".into()), Some("Cartridge slot".into()))]);
        let iso = disc_image("A", 40);
        let made = |brm: &[u8], crm: &[u8], apart: bool| {
            let files = vec![emusen_native::abi::File { which: 0, data: brm }, emusen_native::abi::File { which: RAM_CART, data: crm }];
            Machine::create(&Create { image: &iso, settings: Settings::parse(b"ramcart=mcd.ramcart").unwrap(), files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: apart, shared_console: apart, device: None }).unwrap()
        };
        assert_eq!(made(&[0; 0x2000], &[0; 0x2_0000], false).machine_info().battery.iter().map(|b| b.kind).collect::<Vec<_>>(), [BatteryKind::Console, BatteryKind::Removable]);
        for apart in [false, true] {
            let mut a = made(&[0x11; 0x2000], &[0x22; 0x2_0000], apart);
            Machine::advance(&mut a);
            let mut state = vec![0u8; a.state_size()];
            let n = a.save_state(&mut state).unwrap();
            let mut b = made(&[0x33; 0x2000], &[0x44; 0x2_0000], apart);
            b.load_state(&state[..n]).unwrap();
            let (brm, crm) = (b.battery(0).unwrap().0[5], b.battery(RAM_CART).unwrap().0[5]);
            assert_eq!((brm, crm), if apart { (0x33, 0x44) } else { (0x11, 0x22) }, "apart {apart}: the files after the load");
        }
    }

    /// Mode 1 (Nephrite_OpenBios.md §11): a cartridge with the Sega CD beneath it, by the Create setting; a machine of
    /// the Genesis's system with the drive, the Sega CD's BIOS named (the open one without the player's), the backup
    /// RAM file 11 beside the cartridge's file 0, and a state of its own system byte that a plain Genesis refuses.
    #[cfg(feature = "mcd")]
    #[test]
    fn a_cartridge_takes_the_sega_cd_beneath_it_by_its_setting() {
        let image = cartridge("SEGA GENESIS", "U", None);
        let brm = vec![0x5Au8; 0x2000];
        let made = |settings: &[u8], files: Vec<emusen_native::abi::File<'_>>| Machine::create(&Create { image: &image, settings: Settings::parse(settings).unwrap(), files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None });
        let mut m = made(b"mcd_beneath=mcd.beneath", vec![emusen_native::abi::File { which: MODE1_BRAM, data: &brm }]).unwrap();
        assert!(m.mcd().is_some_and(|s| s.mode1()));
        let info = m.machine_info();
        assert_eq!(info.system, "md");
        assert_eq!(info.battery.iter().map(|b| (b.which, b.suffix.as_str())).collect::<Vec<_>>(), [(MODE1_BRAM, ".brm")]);
        assert_eq!(info.firmware, vec![(CD_BIOS_U, FirmwareSource::Replacement)]);
        assert_eq!(m.drives().len(), 1);
        assert_eq!(m.battery(MODE1_BRAM).unwrap().0[0], 0x5A);
        Machine::advance(&mut m);
        let mut state = vec![0u8; m.state_size()];
        let n = m.save_state(&mut state).unwrap();
        assert_eq!(state[8], 3, "mode 1's system byte");
        m.load_state(&state[..n]).unwrap();
        let mut plain = made(b"", vec![]).unwrap();
        assert!(plain.mcd().is_none());
        assert_eq!(plain.load_state(&state[..n]), Err(crate::state::StateError::OtherSystem(3)));
        assert!(made(b"", vec![emusen_native::abi::File { which: MODE1_BRAM, data: &brm }]).unwrap().mcd().is_none(), "file 11 without the Sega CD beneath, taken and unused");
        assert_eq!(Machine::battery_files("md").unwrap().iter().map(|b| b.which).collect::<Vec<_>>(), [0, MODE1_BRAM]);
    }

    #[test]
    fn ffi_v120_debug_and_audio_exports_work() {
        use emusen_native::debug::{cdl, cdl_cfg, cdl_write, disasm, hw_event, hw_events, raster, stop, trace_cfg};
        let cap = unsafe { emusen_core_capabilities() };
        for bit in [
            caps::AUDIO_PEEK,
            caps::MUTES,
            caps::PHASES,
            caps::DEBUG_READS,
            caps::DEBUG_SET_REGISTER,
            caps::DEBUG_DISASSEMBLE_EX,
            caps::DEBUG_TRACE,
            caps::DEBUG_EVENTS,
            caps::DEBUG_CDL,
        ] {
            assert!(cap & bit != 0, "missing capability bit {bit:#x}");
        }
        let mut rom = cartridge("SEGA MEGA DRIVE ", "U", None);
        rom[0..8].copy_from_slice(&[0x00, 0xFF, 0xFE, 0x00, 0x00, 0x00, 0x02, 0x00]);
        rom[0x200..0x204].copy_from_slice(&[0x70, 0x05, 0x60, 0xFE]);
        let mut req: sys::CreateParams = unsafe { std::mem::zeroed() };
        req.size = std::mem::size_of::<sys::CreateParams>() as u32;
        req.host_abi_version = sys::ABI_VERSION;
        req.image = rom.as_ptr();
        req.image_len = rom.len();
        req.file_size = std::mem::size_of::<sys::FileEntry>();
        req.pixel_formats = 1;
        let mut st = 0;
        let m = unsafe { emusen_core_create(&req, &mut st) };
        assert!(!m.is_null() && st == 0);
        unsafe {
            assert_eq!(emusen_core_debug_set_register(m, 0, 0, 0x1234_5678), 0);
            assert_eq!(emusen_core_debug_set_register(m, 256, 24, 0), status::READ_ONLY);
            let (mut proc_id, mut pc, mut detail) = (0u32, 0u64, 0u64);
            assert_eq!(emusen_core_advance(m, &mut detail), 0);
            let mut dis_buf = vec![0u8; 512];
            assert!(emusen_core_debug_disassemble_ex(m, 0, M68KBUS_ID, 0x200, 2, disasm::AUTO, dis_buf.as_mut_ptr(), dis_buf.len()) > 0);
            assert_eq!(emusen_core_debug_disassemble_ex(m, 0, M68KBUS_ID, 0x200, 1, disasm::M8, dis_buf.as_mut_ptr(), dis_buf.len()), status::NOT_SUPPORTED as i64);
            assert_eq!(emusen_core_debug_set_trace(m, 1, trace_cfg::MEMORY | trace_cfg::REGISTERS | trace_cfg::CLEAR), 0);
            assert_eq!(emusen_core_debug_set_events(m, hw_event::PPU_WRITE, 20, 40), 0);
            assert_eq!(emusen_core_debug_set_cdl(m, crate::genesis::ROM_ID, cdl_cfg::ARM | cdl_cfg::CLEAR), 0);
            let mut why = emusen_core_debug_run_frame(m, 0, &mut proc_id, &mut pc, &mut detail) as u32;
            while why == stop::RING {
                let waiting = emusen_core_debug_trace(m, std::ptr::null_mut(), 0, std::mem::size_of::<TraceRecord>());
                assert!(waiting > 0);
                let mut recs = vec![TraceRecord::default(); waiting as usize];
                assert_eq!(emusen_core_debug_trace(m, recs.as_mut_ptr(), recs.len(), std::mem::size_of::<TraceRecord>()), waiting);
                why = emusen_core_debug_run_frame(m, emusen_native::debug::run::CONTINUE | emusen_native::debug::run::UNCHECKED, &mut proc_id, &mut pc, &mut detail) as u32;
            }
            assert_eq!(why, stop::SCANLINE | stop::DOT);
            let mut rp = RasterPos { size: std::mem::size_of::<RasterPos>() as u32, ..RasterPos::default() };
            assert_eq!(emusen_core_debug_raster(m, &mut rp), 0);
            assert_eq!((rp.scanline, rp.total_scanlines), (20, 262));
            let waiting = emusen_core_debug_trace(m, std::ptr::null_mut(), 0, std::mem::size_of::<TraceRecord>());
            assert!(waiting > 0);
            let mut recs = vec![TraceRecord::default(); (waiting as usize).min(16)];
            assert!(emusen_core_debug_trace(m, recs.as_mut_ptr(), recs.len(), std::mem::size_of::<TraceRecord>()) > 0);
            assert!(emusen_core_debug_events(m, hw_events::CURRENT_FRAME, std::ptr::null_mut(), 0, std::mem::size_of::<HwEvent>()) >= 0);
            let mut cdl_byte = [0u8; 1];
            assert_eq!(emusen_core_debug_cdl_read(m, crate::genesis::ROM_ID, 0x202, cdl_byte.as_mut_ptr(), 1), 1);
            assert!(cdl_byte[0] & cdl::EXEC_OPCODE as u8 != 0);
            assert_eq!(emusen_core_debug_cdl_write(m, crate::genesis::WRAM_ID, 0, [0x04u8].as_ptr(), 1, cdl_write::SET), 1);
            assert_eq!(emusen_core_set_mutes(m, 0x3FF), 0);
            assert_eq!(emusen_core_debug_set_events(m, 0, raster::NONE, raster::NONE), 0);
            assert_eq!(emusen_core_debug_set_trace(m, 0, trace_cfg::CLEAR), 0);
            assert_eq!(emusen_core_advance(m, &mut detail), 0);
            let mut phases = [0i64; 3];
            assert_eq!(emusen_core_phases(m, phases.as_mut_ptr(), phases.len()), 3);
            let mut peek = [0i16; 64];
            assert!(emusen_core_audio_peek(m, peek.as_mut_ptr(), peek.len() / 2) > 0);
            assert_eq!(emusen_core_free(m), 0);
        }
    }
}
