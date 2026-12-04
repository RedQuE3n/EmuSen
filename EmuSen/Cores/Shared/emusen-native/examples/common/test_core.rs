// The test cores' machine, included by each example with its own capability set; see EmuSen_CoreAPI.md §18.1 and §19.

use emusen_native::core::*;
use emusen_native::ffi::{self, StateMachine};

/// A state of another core, or a short one.
#[derive(Debug, PartialEq, Eq)]
pub enum StateError {
    Foreign,
    Truncated,
    TooSmall,
    WrongMedia,
    OldHost,
}

impl ffi::Status for StateError {
    fn status(&self) -> i32 {
        match self {
            StateError::Foreign => status::FOREIGN,
            StateError::Truncated => status::TRUNCATED,
            StateError::TooSmall => status::BUFFER_TOO_SMALL,
            StateError::WrongMedia => status::WRONG_MEDIA,
            StateError::OldHost => STATUS_OLD_HOST,
        }
    }
}

/// Seeded faults for the conformance kit's own tests: each machine differs from the last, and a truncated state loads.
pub const FAULT_MACHINES_DIFFER: u64 = 1;
pub const FAULT_TAKES_TRUNCATED_STATE: u64 = 2;
/// Not a fault for an open image format: any non-empty image is taken as the payload whole.
pub const LENIENT_IMAGES: u64 = 4;
/// Seeded faults for the kit's C9 and C12-C15: an "exact" setting that changes the state, a refusal of any host but
/// version 1.0, an info document that changes from call to call, a read-only space that takes writes, and an observed
/// frame whose sound differs from the plain one.
pub const FAULT_EXACT_SETTING_CHANGES_STATE: u64 = 8;
pub const FAULT_ONLY_HOST_1_0: u64 = 16;
pub const FAULT_INFO_DRIFTS: u64 = 32;
pub const FAULT_READ_ONLY_WRITABLE: u64 = 64;
pub const FAULT_OBSERVED_FRAME_DIFFERS: u64 = 128;
/// Seeded fault for the kit's C17: a machine reading an image its host lent runs otherwise than one reading its copy.
pub const FAULT_LENT_RUN_DIFFERS: u64 = 256;
/// Seeded fault for the kit's C18: the drive names a place past its image's end.
pub const FAULT_NAMES_PAST_THE_IMAGE: u64 = 512;
/// Not a fault, since 1.5: after a load the picture of the next `SETTLE_FRAMES` frames is drawn otherwise, as an
/// enhancement redrawing from the machine would, and machine info's `state.picture_settles` says so.
pub const SETTLES: u64 = 1024;
/// Seeded faults for the kit's rule of settling pictures (§28.10): the picture after a load never settles; it differs
/// without being declared; the sound differs while it settles; and a bound past the maximum is declared.
pub const FAULT_NEVER_SETTLES: u64 = 2048;
pub const FAULT_SETTLES_UNDECLARED: u64 = 4096;
pub const FAULT_SOUND_DIFFERS_WHILE_SETTLING: u64 = 8192;
pub const FAULT_SETTLES_PAST_THE_MAXIMUM: u64 = 16384;
/// For the kit's deadline on progress: each frame takes `SLOW_FRAME_MS`; and the tenth frame of an image whose payload
/// begins with `HANGING_IMAGE` never ends.
pub const SLOW_FRAMES: u64 = 32768;
pub const FAULT_HANGS: u64 = 65536;
pub const SETTLE_FRAMES: u32 = 3;
pub const SLOW_FRAME_MS: u64 = 4;
pub const HANGING_IMAGE: u8 = 0xEE;
/// Not a fault, since 1.6: an image whose payload begins with `CARTRIDGE` is a cartridge, whose machine lists no drive
/// although the library claims MEDIA, as a cartridge console beside its disc attachment does (EmuSen_CoreAPI.md §6.26).
pub const CARTRIDGE: u8 = 0xCA;
/// Not a fault, since 1.7: an image whose payload begins with `CARD` has a card in its slot, battery file 1, removable,
/// which no state holds, so that a load leaves it as it stands (EmuSen_CoreAPI.md §6.27).
pub const CARD: u8 = 0xCD;
/// Seeded fault for the kit's C19: a load under `CREATE_SHARED_REMOVABLE` rolls the card back to blank, and marks it
/// changed, as a core that keeps its card in its state and puts it back would.
pub const FAULT_CARD_ROLLED_BACK: u64 = 1 << 20;
/// Not a fault, since 1.8: an image whose payload begins with `CONSOLE_MEMORY` has memory inside the console, battery
/// file 2, of kind console, which no state holds either (EmuSen_CoreAPI.md §6.28).
pub const CONSOLE_MEMORY: u8 = 0xCE;
/// Seeded faults for the kit's C19 and C14 (since 1.8): a load under `CREATE_SHARED_CONSOLE` rolls the console's memory
/// back to blank and marks it changed; and core info gives file 2 the card's medium, which disagrees in kind and
/// extension, and port 7, which no machine lists.
pub const FAULT_CONSOLE_ROLLED_BACK: u64 = 1 << 21;
pub const FAULT_MEDIUM_DISAGREES: u64 = 1 << 22;
/// Seeded faults for the kit's C16 and C18 on a machine that lists no drive: a media call taken, a media call answered
/// with a status of the fault band, and a place named for the drive the machine does not list.
pub const FAULT_DRIVELESS_ACCEPTS: u64 = 131072;
pub const FAULT_DRIVELESS_FAULTS: u64 = 262144;
pub const FAULT_DRIVELESS_NAMES_PLACES: u64 = 524288;
/// Seeded fault for the kit's C20 (since 1.9): a picture answered as on the device by a machine nobody lent one, which
/// the host would then read from a buffer that does not exist (EmuSen_CoreAPI.md §6.29). Without it the test core,
/// which draws on no device, answers that every picture is in `frame_copy`.
pub const FAULT_DEVICE_PICTURE_UNLENT: u64 = 1 << 23;
/// Not a fault, since 2026-11-01: an image whose payload begins with `PAINTED` draws the libretro test core's picture,
/// `PAINTED_WIDTH` by `PAINTED_HEIGHT`, and an includer whose `PAINTER` paints hands it on the lent device, so that the
/// ring and `DEVICE_PICTURE` are measured on one picture (EmuSen_LibretroHost.md §10f).
pub const PAINTED: u8 = 0xD1;
pub const PAINTED_WIDTH: i32 = 320;
pub const PAINTED_HEIGHT: i32 = 240;

/// What paints a picture on a lent device: the picture uploaded and its frame record, `value` counting the pictures.
pub trait Paint {
    fn hand(&mut self, picture: &[u8], width: u32, height: u32) -> Result<DeviceFrame, i32>;
}

/// An includer's painter for a lent device, `None` where the lend does not suit it.
pub type MakePainter = fn(&DeviceLend) -> Option<Box<dyn Paint>>;
/// Seeded fault for the kit's C21 (since 1.10): the raw picture's first value one more than the frame's pixel, so that
/// the palette the core declares no longer draws its own frame (EmuSen_CoreAPI.md §6.30).
pub const FAULT_RAW_DISAGREES: u64 = 1 << 24;
/// Seeded fault for the kit's C7 (EmuSen_CoreAPI.md §28.14): from frame `STATE_LOST_FROM` on, each picture's red adds a
/// byte of the frame before that no state holds, as a woven picture's other field does, so that only a machine given a
/// state there by another shows it wrong, for one frame; a machine loading its own state does not see it.
pub const FAULT_STATE_LOST_LATE: u64 = 1 << 25;
pub const STATE_LOST_FROM: i64 = 90;
/// Seeded fault for the kit's C22 (since 1.11): a machine started empty reports a disc in its drive.
pub const FAULT_EMPTY_LOADED: u64 = 1 << 26;
/// Seeded fault for the kit's C23 (since 1.12): the boot ROM's checksum a digit short, which the schema's pattern lets by.
pub const FAULT_MD5_SHORT: u64 = 1 << 27;
/// Not a fault: an image whose payload begins with `UNLOGGED_INTERRUPT` stops an observed frame for an interrupt every fourth
/// frame with no call logged, as a core whose loop dispatches interrupts outside its call log does (MarsRT's); the host
/// notes it from the stop reason (EmuSen_CoreAPI.md §6.14).
pub const UNLOGGED_INTERRUPT: u8 = 0x16;
/// Not a fault: an image whose payload begins with `HELPER` has a second processor, "Helper", whose breakpoints are
/// refused, so that it cannot halt (EmuSen_CoreAPI.md §6.14).
pub const HELPER: u8 = 0xC2;
/// Seeded faults for core ABI 1.13's items (EmuSen_CoreAPI.md §6.33-§6.38): the unit answering one register short
/// (C14); a counter of kind `total` that moves at each read (C14); `frame_info.lines` not dividing the height (C6); a
/// controller's presence taken on a port machine info does not list (C14); the core's pokes applied at the end of a
/// frame it says holds them (C14); and a translation that answers otherwise at each call (C15).
pub const FAULT_UNIT_SHORT: u64 = 1 << 28;
pub const FAULT_TELEMETRY_MOVES: u64 = 1 << 29;
pub const FAULT_LINES_UNEVEN: u64 = 1 << 30;
pub const FAULT_PRESENCE_ANY_PORT: u64 = 1 << 31;
pub const FAULT_POKES_WHILE_HELD: u64 = 1 << 32;
pub const FAULT_TRANSLATE_UNSTABLE: u64 = 1 << 33;
/// Seeded fault for core ABI 1.14's byte order (EmuSen_CoreAPI.md §6.39): ROM's order, stated by a core claiming anything, spelt `Big` (C14).
pub const FAULT_BYTE_ORDER_MISSPELT: u64 = 1 << 34;
/// Not a fault, since 1.15: core info lists a second system, `TEST2`, and a machine reports the system a host routed its
/// image to, `test` where it named none (EmuSen_CoreAPI.md §6.40).
pub const TWO_SYSTEMS: u64 = 1 << 35;
pub const TEST2: &str = "test2";
/// Seeded faults for core ABI 1.15's routed system (C24): named `TEST2`, the machine reports `test`, its own choice, yet
/// runs otherwise than the unnamed one; named `test`, the system chosen unnamed, it runs otherwise; and the image named
/// as `test` is refused although it is taken unnamed.
pub const FAULT_ROUTED_HALF_KEPT: u64 = 1 << 36;
pub const FAULT_ROUTED_RUNS_OTHERWISE: u64 = 1 << 37;
pub const FAULT_ROUTED_OWN_REFUSED: u64 = 1 << 38;
/// Not a fault, since 1.15: under `TWO_SYSTEMS` the machine is `create`'s whatever system is named, as a core whose own
/// rule tells its systems apart may make it (EmuSen_CoreAPI.md §6.40).
pub const KEEPS_ITS_RULE: u64 = 1 << 39;
/// Seeded fault for core ABI 1.17's outputs (EmuSen_CoreAPI.md §6.42): an `OUTPUT` raised for port 0's output 5, which
/// machine info does not declare (C6).
pub const FAULT_OUTPUT_UNDECLARED: u64 = 1 << 40;
/// Seeded fault for the kit's corpus form (EmuSen_CoreAPI.md §28.21): under a host of minor 99 a refused state is
/// refused with `STATUS_OLD_HOST`, which `status_text` does not answer. Only C12 plays that host, so C11 sees the code
/// only where C12's statuses reach it.
pub const FAULT_OLD_HOST_UNANSWERED: u64 = 1 << 41;
/// Not a fault: the one system is the PlayStation's table id, `psx`, so a host whose systems table names it starts that
/// console with nothing in it on this core (the client fixture's console core).
pub const AS_PLAYSTATION: u64 = 1 << 42;

/// The one system's id: `test`, or `psx` under `AS_PLAYSTATION`.
fn system_id() -> &'static str {
    if faults() & AS_PLAYSTATION != 0 { "psx" } else { "test" }
}

/// The pad's buttons: A and Turbo, and under `AS_PLAYSTATION` B, Start and the d-pad besides, so a host's B, Start and
/// d-pad reach it.
fn buttons() -> Vec<Button> {
    let mut buttons = vec![Button { bit: 0, control: Some(Control::A), label: "A".into() }, Button { bit: 1, control: None, label: "Turbo".into() }];
    if faults() & AS_PLAYSTATION != 0 {
        buttons.extend([Button { bit: 2, control: Some(Control::B), label: "B".into() }, Button { bit: 3, control: Some(Control::Start), label: "Start".into() }]);
        let dpad = [(Control::Up, "Up"), (Control::Down, "Down"), (Control::Left, "Left"), (Control::Right, "Right")];
        buttons.extend(dpad.into_iter().zip(4..).map(|((control, label), bit)| Button { bit, control: Some(control), label: label.into() }));
    }
    buttons
}

/// The pad's stick, none under `AS_PLAYSTATION` (since 2026-11-12): the PlayStation's first pad is digital, so a host
/// may stand the left stick in for its d-pad.
fn axes() -> Vec<AxisControl> {
    if faults() & AS_PLAYSTATION != 0 {
        return Vec::new();
    }
    vec![AxisControl { axis: Axis::LeftX as u32, control: Some(Axis::LeftX), trigger: false, label: "Stick".into() }]
}

/// The picture's blue under `AS_PLAYSTATION`, by the button of the first pad held, so a host sees which button reaches
/// the console in the picture: A 0x40, Turbo 0x60, B 0xFF, Start 0xA0, Up 0x80, Down 0x90, Left 0xC0, Right 0xE0, the
/// highest bit held telling; none with none held, and none for every other build. Its green is the same reading of the
/// second port's pad (since 2026-11-12), so a host's routing to port 1 is seen too.
pub const PRESSED_BLUES: [u8; 8] = [0x40, 0x60, 0xFF, 0xA0, 0x80, 0x90, 0xC0, 0xE0];

fn pressed_blue(pad: u32) -> u8 {
    if faults() & AS_PLAYSTATION == 0 {
        return 0;
    }
    (0..PRESSED_BLUES.len()).rev().find(|bit| pad & (1 << bit) != 0).map_or(0, |bit| PRESSED_BLUES[bit])
}
/// The status of that fault, a core's own code that no text names.
pub const STATUS_OLD_HOST: i32 = -1999;
/// Not a fault, since 1.13: an image whose payload begins with `HELD_CHEATS` holds the cheats at the end of every
/// fourth frame, its own pokes and a host's, as a console whose cheat device holds off does (EmuSen_CoreAPI.md §6.37).
pub const HELD_CHEATS: u8 = 0xC4;
/// Not a fault, since 2026-11-04: an image whose payload begins with `SLOW_SNAPSHOT` takes `SLOW_SNAPSHOT_MS` to save
/// its state, longer than a frame, so that a host's rule for a snapshot longer than a frame can be held through its API.
pub const SLOW_SNAPSHOT: u8 = 0x5D;
pub const SLOW_SNAPSHOT_MS: u64 = 40;
/// Not a fault, since 2026-11-10: an image whose payload begins with `MOTOR_CONSOLE` reports `MOTOR_SYSTEM`, a console
/// whose games drive a motor, so a host's rumble gate opens by the systems table (EmuSen_Input.md §9.2).
pub const MOTOR_CONSOLE: u8 = 0x64;
pub const MOTOR_SYSTEM: &str = "n64";
/// Not a fault, since 2026-11-10: an image whose payload begins with `TWO_PADS` has a controller in port 1 as well, so a
/// host's routing of a second port (its presence in RAM's `ABSENT` byte) can be seen.
pub const TWO_PADS: u8 = 0x22;
/// The test core's one unit (since 1.13): the timer, its count and the frames it has run.
pub const TIMER_UNIT: u32 = 256;
/// RAM's byte whose bit n says port n has no controller (`PRESENCE`, since 1.13), kept in the state as a console keeps it.
const ABSENT: usize = 5;
/// A made-up checksum the boot ROM entry lists, so that C23 has one to check; no image has it on purpose.
const BOOT_MD5: &str = "00112233445566778899aabbccddeeff";
/// The included faults, narrowed to the bits of `EMUSEN_TEST_CORE_FAULTS` when that is set, so each can be shown alone.
fn faults() -> u64 {
    static MASK: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    TEST_FAULTS & *MASK.get_or_init(|| std::env::var("EMUSEN_TEST_CORE_FAULTS").ok().and_then(|v| v.parse().ok()).unwrap_or(u64::MAX))
}
static INFO_CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static MADE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The core's own refusal of an image: an empty one.
pub const STATUS_EMPTY_IMAGE: i32 = -9;
/// An image is this magic, a little-endian u16 payload length, and the payload.
pub const IMAGE_MAGIC: &[u8; 4] = b"V1TC";

/// A well-formed image around `payload`.
pub fn image(payload: &[u8]) -> Vec<u8> {
    let mut v = IMAGE_MAGIC.to_vec();
    v.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    v.extend_from_slice(payload);
    v
}

fn payload(image: &[u8]) -> Result<&[u8], i32> {
    if image.is_empty() {
        return Err(STATUS_EMPTY_IMAGE);
    }
    if faults() & LENIENT_IMAGES != 0 && (image.len() < 6 || &image[..4] != IMAGE_MAGIC) {
        return Ok(image);
    }
    if image.len() < 6 || &image[..4] != IMAGE_MAGIC {
        detail("not a test core image");
        return Err(status::BAD_IMAGE);
    }
    let n = u16::from_le_bytes([image[4], image[5]]) as usize;
    image.get(6..6 + n).ok_or_else(|| {
        detail("the image is truncated");
        status::BAD_IMAGE
    })
}
const MAGIC: &[u8; 4] = b"TST1";
const SNAP: &[u8; 4] = b"TSN1";

pub struct TestCore {
    frames: i64,
    ram: [u8; 256],
    sram: [u8; 16],
    sram_dirty: bool,
    pads: [u32; 2],
    axis: f64,
    wide: bool,
    rate: i32,
    pending_rate: i32,
    /// Samples at the front of the queue made at `old_rate`, before the last change.
    old: usize,
    old_rate: i32,
    samples: Vec<i16>,
    limit: usize,
    picture: Vec<u8>,
    skip: bool,
    mutes: u32,
    patches: Vec<u32>,
    pokes: Vec<u32>,
    hooks: Hooks,
    threads: u8,
    /// MEDIA's drive: a fingerprint of the disc in it, 0 for none, and its lid.
    disc: u32,
    lid_open: bool,
    /// Whether the image is a cartridge (`CARTRIDGE`), so that the machine has no drive.
    cartridge: bool,
    /// The image, kept past create and read a byte a frame: lent by a host that lends it, a copy otherwise (BORROW).
    rom: Kept,
    /// Frames after a load whose picture is still drawn otherwise (`SETTLES`).
    settling: u32,
    /// The card in its slot (`CARD`), whether it changed since saved, and whether the host keeps it apart.
    card: Option<[u8; 16]>,
    card_dirty: bool,
    shared_removable: bool,
    /// The console's own memory (`CONSOLE_MEMORY`), whether it changed since saved, and whether the host keeps it apart.
    memory: Option<[u8; 16]>,
    memory_dirty: bool,
    shared_console: bool,
    /// Whether the host lent a device, which this core keeps but draws nothing on (since 1.9).
    lent: bool,
    /// `PAINTED`: whether the picture is the libretro test core's, its painter on the lent device, and this frame's record.
    painted: bool,
    /// `SLOW_SNAPSHOT`: whether a state takes longer than a frame to save.
    slow_snapshot: bool,
    painter: Option<Box<dyn Paint>>,
    handed: Option<DeviceFrame>,
    /// `RAW_PICTURE` (since 1.10): the encodings kept, and the red byte of each pixel of the last frame drawn while
    /// `x-test.red` was, or `None` for a frame drawn without it.
    raw_mask: u64,
    raw: Option<Vec<u8>>,
    /// The last frame's count, kept out of the state (`FAULT_STATE_LOST_LATE`).
    held: u8,
    /// `UNLOGGED_INTERRUPT`: whether interrupts stop the observed frame, and the frame the last one was raised in.
    unlogged_interrupts: bool,
    interrupted: i64,
    /// `HELPER`: the second processor listed.
    helper: bool,
    /// Port 1 holds a controller too (`TWO_PADS`).
    two_pads: bool,
    /// `HELD_CHEATS`: whether every fourth frame holds the cheats, and whether the last frame did.
    holds: bool,
    cheats_held: bool,
    /// Reads of `telemetry` and of `debug_translate`, which their seeded faults answer by.
    reads: std::cell::Cell<i64>,
    /// The system machine info reports: `test`, or under `TWO_SYSTEMS` the one a host routed the image to.
    system: &'static str,
    /// `FAULT_OLD_HOST_UNANSWERED` on C12's host of minor 99.
    old_host: bool,
    /// Since 1.20: instruction trace, hardware event, raster stop, and CDL state kept across reset and state_load.
    trace_mask: u32,
    trace_flags: u32,
    trace_queue: std::collections::VecDeque<TraceRecord>,
    event_categories: u32,
    stop_scanline: i32,
    stop_dot: i32,
    last_events: Vec<HwEvent>,
    current_events: Vec<HwEvent>,
    cdl_armed: bool,
    cdl_ram: Vec<u8>,
}

/// The test core's one encoding of its picture before the palette: each pixel's red byte (EmuSen_CoreAPI.md §6.30).
pub const RAW_ENCODING: &str = "x-test.red";

/// Where each frame's byte of the kept image lands in RAM, so that the state and its digests follow what was read.
const ROM_BYTE: usize = 254;

/// Whether this build of the test core claims MEDIA, which adds the drive to its state.
const MEDIA: bool = TEST_CAPABILITIES & caps::MEDIA != 0;

/// FNV-1a of a disc's payload, never 0, so that 0 can mean an empty drive.
fn fingerprint(payload: &[u8]) -> u32 {
    payload.iter().fold(0x811C_9DC5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193)).max(1)
}

impl TestCore {
    /// The machine for `body`, or with nothing in its drive when `empty` (since 1.11, `starts_empty`).
    fn make(r: &Create<'_>, body: &[u8], empty: bool) -> Result<TestCore, i32> {
        if faults() & FAULT_ONLY_HOST_1_0 != 0 && r.host_abi_version != 1 << 16 {
            detail("this core runs only on a host of core ABI 1.0");
            return Err(status::NOT_SUPPORTED);
        }
        let mut ram = [0u8; 256];
        ram[0] = r.settings.get("Ram").and_then(|v| v.parse().ok()).unwrap_or(0);
        ram[1..].iter_mut().zip(body).for_each(|(d, s)| *d = *s);
        if faults() & FAULT_MACHINES_DIFFER != 0 {
            ram[255] = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let mut sram = [0u8; 16];
        let mut card = (body.first() == Some(&CARD)).then_some([0u8; 16]);
        let mut memory = (body.first() == Some(&CONSOLE_MEMORY)).then_some([0u8; 16]);
        for f in &r.files {
            match f.which {
                0 => sram.iter_mut().zip(f.data).for_each(|(d, s)| *d = *s),
                1 => card.iter_mut().for_each(|c| c.iter_mut().zip(f.data).for_each(|(d, s)| *d = *s)),
                2 => memory.iter_mut().for_each(|c| c.iter_mut().zip(f.data).for_each(|(d, s)| *d = *s)),
                16 => {}
                _ => {
                    detail(&format!("file {} is not this core's", f.which));
                    return Err(status::BAD_FILE);
                }
            }
        }
        log(Level::Info, "test", &format!("created with {} bytes", body.len()));
        let mut m = TestCore {
            frames: 0,
            ram,
            sram,
            sram_dirty: false,
            pads: [0; 2],
            axis: 0.0,
            wide: r.settings.get("Wide") == Some("true"),
            rate: 32000,
            pending_rate: 32000,
            old: 0,
            old_rate: 32000,
            samples: Vec::new(),
            limit: 1 << 16,
            picture: Vec::new(),
            skip: false,
            mutes: 0,
            patches: Vec::new(),
            pokes: Vec::new(),
            hooks: Hooks::new(&[8]),
            threads: r.settings.get("Threads").and_then(|v| v.parse().ok()).unwrap_or(1),
            disc: if empty && faults() & FAULT_EMPTY_LOADED == 0 { 0 } else { fingerprint(body) },
            lid_open: false,
            cartridge: body.first() == Some(&CARTRIDGE),
            rom: keep(r.image),
            settling: 0,
            card,
            card_dirty: false,
            shared_removable: r.shared_removable,
            memory,
            memory_dirty: false,
            shared_console: r.shared_console,
            lent: r.device.is_some(),
            painted: body.first() == Some(&PAINTED),
            slow_snapshot: body.first() == Some(&SLOW_SNAPSHOT),
            painter: r.device.as_ref().filter(|_| body.first() == Some(&PAINTED)).and_then(|d| PAINTER.and_then(|make| make(d))),
            handed: None,
            raw_mask: 0,
            raw: None,
            held: 0,
            unlogged_interrupts: body.first() == Some(&UNLOGGED_INTERRUPT),
            interrupted: -1,
            helper: body.first() == Some(&HELPER),
            two_pads: body.first() == Some(&TWO_PADS),
            holds: body.first() == Some(&HELD_CHEATS),
            cheats_held: false,
            reads: std::cell::Cell::new(0),
            system: if body.first() == Some(&MOTOR_CONSOLE) { MOTOR_SYSTEM } else { system_id() },
            old_host: faults() & FAULT_OLD_HOST_UNANSWERED != 0 && r.host_abi_version == (1 << 16) | 99,
            trace_mask: 0,
            trace_flags: 0,
            trace_queue: std::collections::VecDeque::new(),
            event_categories: 0,
            stop_scanline: emusen_native::debug::raster::NONE,
            stop_dot: emusen_native::debug::raster::NONE,
            last_events: Vec::new(),
            current_events: Vec::new(),
            cdl_armed: false,
            cdl_ram: Vec::new(),
        };
        m.draw();
        Ok(m)
    }

    fn info_of(&self) -> MachineInfo {
        MachineInfo {
            system: self.system.into(),
            region: Some(Region::Ntsc),
            frame_rate: (60, 1),
            video: if self.painted {
                Video { base_width: PAINTED_WIDTH as u32, base_height: PAINTED_HEIGHT as u32, max_width: PAINTED_WIDTH as u32, max_height: PAINTED_HEIGHT as u32, aspect: (4, 3), formats: vec![pixel::RGBA8888] }
            } else {
                Video { base_width: 8, base_height: 4, max_width: 16, max_height: 4, aspect: (4, 3), formats: vec![pixel::RGBA8888] }
            },
            audio: Audio { rate: self.rate, channels: vec!["Tone".into()] },
            ports: vec![Port { port: 0, controller: Some("test.pad".into()) }, Port { port: 1, controller: self.two_pads.then(|| "test.pad".into()) }],
            spaces: vec![Space { cheats: true, ..Space::new(0, "RAM") }, Space { read_only: true, byte_order: (TEST_CAPABILITIES != 0).then(|| if faults() & FAULT_BYTE_ORDER_MISSPELT != 0 { "Big" } else { BYTE_ORDER_BIG }), ..Space::new(1, "ROM") }],
            processors: std::iter::once(Processor { id: 0, name: "Counter".into(), pc_bits: 8, registers: vec![("F".into(), 64)], code_space: None })
                .chain(self.helper.then(|| Processor { id: 1, name: "Helper".into(), pc_bits: 8, registers: Vec::new(), code_space: None }))
                .collect(),
            battery: std::iter::once(Battery::game(0, ".srm")).chain(self.card.map(|_| Battery::removable(1, ".card"))).chain(self.memory.map(|_| Battery::console(2, ".mem"))).collect(),
            state: StateFormat { format: "TST1".into(), version: 1, loads_from: vec![1] },
            phases: vec!["count".into()],
            patches: Some((0, 0xFF)),
            skip_rendering_state_neutral: true,
            firmware: Vec::new(),
        }
    }

    /// Drive 0 is the one drive, which a cartridge's machine lacks; the faults answer otherwise for it.
    fn has_drive(&self, drive: u32) -> Result<(), i32> {
        match drive {
            0 if self.cartridge && faults() & FAULT_DRIVELESS_FAULTS != 0 => Err(status::FAULT_BASE - 1),
            0 if !self.cartridge || faults() & FAULT_DRIVELESS_ACCEPTS != 0 => Ok(()),
            _ => Err(status::NO_SUCH_DRIVE),
        }
    }

    fn width(&self) -> i32 {
        if self.painted { PAINTED_WIDTH } else if self.wide { 16 } else { 8 }
    }

    fn height(&self) -> i32 {
        if self.painted { PAINTED_HEIGHT } else { 4 }
    }

    /// `PAINTED`: the libretro test core's picture of frame n, its lives falling every 60 frames from 3 and back to 3 after 0.
    fn paint(&mut self) {
        let (w, h) = (PAINTED_WIDTH as u32, PAINTED_HEIGHT as u32);
        let lives = 3 - ((self.frames / 60) % 4) as u32;
        let (frame, pad) = (self.frames as u64, self.pads[0] as u8);
        self.picture.resize((w * h * 4) as usize, 0);
        for (i, p) in self.picture.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as u32 % w, i as u32 / w);
            p.copy_from_slice(&[(x as u64 + frame) as u8, (y * 2 + lives * 40) as u8, pad ^ (x >> 3) as u8, 0xFF]);
        }
        self.raw = None;
    }

    fn draw(&mut self) {
        if self.painted {
            return self.paint();
        }
        let n = (self.width() * 4) as usize;
        let green = if self.settling > 0 { 0x80 } else { pressed_blue(self.pads[1]) };
        let late = if faults() & FAULT_STATE_LOST_LATE != 0 && self.frames >= STATE_LOST_FROM { self.held } else { 0 };
        let blue = pressed_blue(self.pads[0]);
        self.picture = (0..n).flat_map(|i| [(self.frames as u8).wrapping_add(i as u8).wrapping_add(late), green, blue, 255]).collect();
        self.raw = (self.raw_mask & 1 != 0).then(|| {
            let mut red: Vec<u8> = self.picture.chunks_exact(4).map(|p| p[0]).collect();
            red[0] = red[0].wrapping_add((faults() & FAULT_RAW_DISAGREES != 0) as u8);
            red
        });
    }
}

impl StateMachine for TestCore {
    type Error = StateError;

    fn load_state(&mut self, data: &[u8]) -> Result<(), StateError> {
        if self.old_host && (data.len() < self.state_size() || (&data[..4] != MAGIC && &data[..4] != SNAP)) {
            return Err(StateError::OldHost);
        }
        if data.len() < 4 || (&data[..4] != MAGIC && &data[..4] != SNAP) {
            return Err(StateError::Foreign);
        }
        if data.len() < self.state_size() {
            if faults() & FAULT_TAKES_TRUNCATED_STATE == 0 || data.len() < 12 {
                return Err(StateError::Truncated);
            }
            self.frames = i64::from_le_bytes(data[4..12].try_into().unwrap());
            return Ok(());
        }
        if MEDIA && u32::from_le_bytes(data[268..272].try_into().unwrap()) != self.disc {
            return Err(StateError::WrongMedia);
        }
        self.frames = i64::from_le_bytes(data[4..12].try_into().unwrap());
        self.ram.copy_from_slice(&data[12..268]);
        if MEDIA {
            self.lid_open = data[272] != 0;
        }
        if faults() & (SETTLES | FAULT_NEVER_SETTLES | FAULT_SETTLES_UNDECLARED | FAULT_SOUND_DIFFERS_WHILE_SETTLING) != 0 {
            self.settling = SETTLE_FRAMES;
        }
        if let Some(card) = &mut self.card
            && self.shared_removable
            && faults() & FAULT_CARD_ROLLED_BACK != 0
        {
            *card = [0; 16];
            self.card_dirty = true;
        }
        if let Some(memory) = &mut self.memory
            && self.shared_console
            && faults() & FAULT_CONSOLE_ROLLED_BACK != 0
        {
            *memory = [0; 16];
            self.memory_dirty = true;
        }
        self.draw();
        Ok(())
    }

    fn state_size(&self) -> usize {
        4 + 8 + 256 + if MEDIA { 5 } else { 0 }
    }

    fn save_state(&self, out: &mut [u8]) -> Result<usize, StateError> {
        if self.slow_snapshot {
            std::thread::sleep(std::time::Duration::from_millis(SLOW_SNAPSHOT_MS));
        }
        let n = self.state_size();
        let out = out.get_mut(..n).ok_or(StateError::TooSmall)?;
        out[..4].copy_from_slice(MAGIC);
        out[4..12].copy_from_slice(&self.frames.to_le_bytes());
        out[12..268].copy_from_slice(&self.ram);
        if MEDIA {
            out[268..272].copy_from_slice(&self.disc.to_le_bytes());
            out[272] = self.lid_open as u8;
        }
        Ok(n)
    }

    fn layout(&self) -> String {
        let drive = if MEDIA { "268 4 uint Disc\n272 1 bool Lid\n" } else { "" };
        format!("0 4 magic Magic\n4 8 long Frames\n12 256 byte[] Ram\n{drive}")
    }
}

fn setting(key: &str, kind: SettingKind, default: &str, scope: Scope, effect: Effect) -> Setting {
    Setting { key: key.into(), label: key.into(), help: format!("The test core's {key}."), kind, default: default.into(), scope, category: None, effect, advanced: false, hidden: false, restart: false }
}

impl Core for TestCore {
    const CAPABILITIES: u64 = TEST_CAPABILITIES;

    fn info() -> Info {
        Info {
            id: TEST_ID.into(),
            name: TEST_NAME.into(),
            display_name: Some(format!("{TEST_NAME} (test)")),
            version: "1.0.0".into(),
            license: "GPL-3.0-or-later".into(),
            authors: vec!["EmuSen".into()],
            description: Some(if faults() & FAULT_INFO_DRIFTS != 0 {
                format!("A counter, asked {:08} times.", INFO_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
            } else {
                "A counter that exercises every export of the core ABI.".into()
            }),
            systems: vec![System {
                id: system_id().into(),
                name: "Test system".into(),
                extensions: vec![".tst".into()],
                regions: vec![Region::Ntsc],
                controllers: vec![Controller {
                    id: "test.pad".into(),
                    label: "Controller".into(),
                    ports: vec![0, 1],
                    buttons: buttons(),
                    axes: axes(),
                }],
                firmware: vec![Firmware {
                    which: 16,
                    name: "boot.rom".into(),
                    label: "Boot ROM".into(),
                    size: 64,
                    required: false,
                    parts: vec![],
                    replacement: None,
                    md5: vec![if faults() & FAULT_MD5_SHORT != 0 { BOOT_MD5[..31].into() } else { BOOT_MD5.into() }],
                    need: String::new(),
                }],
                development: false,
            }]
            .into_iter()
            .flat_map(|test| {
                let second = (faults() & TWO_SYSTEMS != 0).then(|| System { id: TEST2.into(), name: "Second test system".into(), extensions: vec![".tst2".into()], firmware: Vec::new(), ..test.clone() });
                std::iter::once(test).chain(second)
            })
            .collect(),
            deterministic: true,
            accuracy: Some(Accuracy { measured_with: "defaults".into(), suite: "the crate's tests".into(), notes: String::new() }),
            ..Info::default()
        }
    }

    fn settings_schema() -> Vec<Setting> {
        vec![
            setting("Wide", SettingKind::Switch, "false", Scope::Run, Effect::Enhancement { cost: "Twice the pixels.".into(), hardware: "false".into() }),
            setting("Rate", SettingKind::Choice(vec![Choice { value: "32000".into(), label: "32 kHz".into(), help: None }, Choice { value: "48000".into(), label: "48 kHz".into(), help: None }]), "32000", Scope::Run, Effect::None),
            setting("Ram", SettingKind::Count { min: 1, max: 255, step: 1 }, "7", Scope::Create, Effect::None),
            setting("Threads", SettingKind::Count { min: 1, max: 4, step: 1 }, "1", Scope::Run, Effect::Exact),
        ]
    }

    fn firmware_for(image: &[u8]) -> Vec<Firmware> {
        if payload(image).ok().and_then(|p| p.first()) == Some(&0xB0) { Self::info().systems[0].firmware.clone() } else { Vec::new() }
    }

    fn status_text(code: i32) -> Option<String> {
        (code == STATUS_EMPTY_IMAGE).then(|| "the image is empty".to_owned())
    }

    fn create(r: &Create<'_>) -> Result<Self, i32> {
        TestCore::make(r, payload(r.image)?, false)
    }

    /// Under `TWO_SYSTEMS` the machine is the system named, a seeded fault apart; else `create`'s, as the default makes it.
    fn create_as(system: &str, r: &Create<'_>) -> Result<Self, i32> {
        let mut m = TestCore::create(r)?;
        if faults() & TWO_SYSTEMS == 0 || faults() & KEEPS_ITS_RULE != 0 {
            return Ok(m);
        }
        if system == "test" && faults() & FAULT_ROUTED_OWN_REFUSED != 0 {
            detail("the image was named as the system it is");
            return Err(status::BAD_IMAGE);
        }
        if (system == "test" && faults() & FAULT_ROUTED_RUNS_OTHERWISE != 0) || (system == TEST2 && faults() & FAULT_ROUTED_HALF_KEPT != 0) {
            m.ram[2] ^= 0x5A;
        }
        if system == TEST2 && faults() & FAULT_ROUTED_HALF_KEPT == 0 {
            m.system = TEST2;
        }
        Ok(m)
    }

    fn starts_empty(system: &str) -> bool {
        system == system_id()
    }

    fn create_empty(_system: &str, r: &Create<'_>) -> Result<Self, i32> {
        TestCore::make(r, &[], true)
    }

    fn machine_info(&self) -> MachineInfo {
        self.info_of()
    }

    fn reset(&mut self) -> Result<(), i32> {
        self.frames = 0;
        self.draw();
        Ok(())
    }

    fn advance(&mut self, _detail: &mut u64) -> Result<(), i32> {
        if faults() & SLOW_FRAMES != 0 {
            std::thread::sleep(std::time::Duration::from_millis(SLOW_FRAME_MS));
        }
        if faults() & FAULT_HANGS != 0 && self.ram[1] == HANGING_IMAGE && self.frames == 10 {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
        self.frames += 1;
        self.ram[2] = self.ram[2].wrapping_add(1);
        if faults() & FAULT_OUTPUT_UNDECLARED != 0 {
            emit(event::OUTPUT, 5, 100);
        }
        if !self.rom.is_empty() {
            let differs = faults() & FAULT_LENT_RUN_DIFFERS != 0 && self.rom.is_lent();
            self.ram[ROM_BYTE] = self.rom[self.frames as usize % self.rom.len()] ^ differs as u8;
            if MEDIA && (!self.cartridge || faults() & FAULT_DRIVELESS_NAMES_PLACES != 0) {
                // The drive names the byte the next frame reads, as a drive names where its head is going (1.4).
                let past = if faults() & FAULT_NAMES_PAST_THE_IMAGE != 0 { self.rom.len() } else { 0 };
                seek(0, None, ((self.frames as usize + 1) % self.rom.len() + past) as u64);
            }
        }
        if faults() & FAULT_EXACT_SETTING_CHANGES_STATE != 0 {
            self.ram[4] = self.ram[4].wrapping_add(self.threads.wrapping_sub(1));
        }
        if self.pads[0] & 1 != 0 {
            self.ram[3] = self.ram[3].wrapping_add(1);
            self.sram[0] = self.sram[0].wrapping_add(1);
            self.sram_dirty = true;
            emit(event::BATTERY, 0, 0);
        }
        self.cheats_held = self.holds && self.frames % 4 == 0;
        for q in self.pokes.chunks_exact(4).filter(|_| !self.cheats_held || faults() & FAULT_POKES_WHILE_HELD != 0) {
            if q[0] == 0 && (q[3] == flags::NO_COMPARE || self.ram[q[1] as usize & 0xFF] as u32 == q[3]) {
                self.ram[q[1] as usize & 0xFF] = q[2] as u8;
            }
        }
        if self.pending_rate != self.rate {
            (self.old, self.old_rate) = (self.samples.len(), self.rate);
            self.rate = self.pending_rate;
        }
        let tone = if self.mutes & 1 != 0 { 0 } else if self.settling > 0 && faults() & FAULT_SOUND_DIFFERS_WHILE_SETTLING != 0 { 999 } else { 1000 };
        for _ in 0..(self.rate / 60) {
            if self.samples.len() + 2 > self.limit {
                self.samples.drain(..2);
                self.old = self.old.saturating_sub(2);
            }
            self.samples.extend_from_slice(&[tone, -tone]);
        }
        self.handed = None;
        if !self.skip {
            self.draw();
            if let Some(p) = self.painter.as_mut() {
                self.handed = Some(p.hand(&self.picture, PAINTED_WIDTH as u32, PAINTED_HEIGHT as u32)?);
            }
        }
        self.held = self.frames as u8;
        if self.settling > 0 && faults() & FAULT_NEVER_SETTLES == 0 {
            self.settling -= 1;
        }
        Ok(())
    }

    fn picture_settles(&self) -> u32 {
        match faults() {
            f if f & FAULT_SETTLES_PAST_THE_MAXIMUM != 0 => PICTURE_SETTLES_MAX + 1,
            f if f & (SETTLES | FAULT_NEVER_SETTLES | FAULT_SOUND_DIFFERS_WHILE_SETTLING) != 0 => SETTLE_FRAMES,
            _ => 0,
        }
    }

    fn present(&mut self) -> Result<(), i32> {
        Ok(())
    }

    fn set_options(&mut self, flags: u32) {
        self.skip = flags & 1 != 0;
    }

    fn frame_count(&self) -> i64 {
        self.frames
    }

    fn phases(&self) -> Vec<i64> {
        vec![1000]
    }

    fn frame_info(&self) -> FrameInfo {
        let lines = if faults() & FAULT_LINES_UNEVEN != 0 { 3 } else if self.wide { 2 } else { 0 };
        let flags = if self.cheats_held { flags::FRAME_CHEATS_HELD } else { 0 };
        FrameInfo { serial: self.frames, aspect_num: 4, aspect_den: 3, lines, flags, ..FrameInfo::rgba(self.width(), self.height()) }
    }

    fn frame(&mut self) -> &[u8] {
        &self.picture
    }

    fn frame_device(&mut self) -> Result<Option<DeviceFrame>, i32> {
        if !self.lent && faults() & FAULT_DEVICE_PICTURE_UNLENT != 0 {
            return Ok(Some(DeviceFrame { format: pixel::RGBA8888, buffer: 0xDEAD, width: self.width(), height: 4, stride: self.width() * 4, ready: 0xBEEF, value: self.frames as u64, ..DeviceFrame::default() }));
        }
        Ok(self.handed)
    }

    fn raw_encodings(&self) -> Vec<RawEncoding> {
        vec![RawEncoding { encoding: RAW_ENCODING.into(), element: 1, max_width: 16, max_height: 4, palette: (0..256).map(|v| v << 16).collect() }]
    }

    fn raw_select(&mut self, mask: u64) -> Result<(), i32> {
        self.raw_mask = mask;
        Ok(())
    }

    fn raw_frame(&self, raw: u32) -> Result<Option<(RawFrame, &[u8])>, i32> {
        if raw != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        Ok(self.raw.as_deref().map(|v| (RawFrame::packed(1, self.width(), 4), v)))
    }

    fn audio_rate(&self) -> i32 {
        if self.old > 0 { self.old_rate } else { self.rate }
    }

    fn audio_buffered(&self) -> usize {
        self.samples.len()
    }

    fn drain_audio(&mut self, out: &mut [i16], max_frames: usize) -> usize {
        let available = if self.old > 0 { self.old } else { self.samples.len() };
        let n = (out.len() / 2).min(max_frames).min(available / 2) * 2;
        out[..n].copy_from_slice(&self.samples[..n]);
        self.samples.drain(..n);
        self.old = self.old.saturating_sub(n);
        n
    }

    fn set_audio_limit(&mut self, samples: usize) {
        self.limit = samples.max(2);
    }

    fn peek_audio(&self, out: &mut [i16]) -> usize {
        let n = out.len().min(self.samples.len());
        out[..n].copy_from_slice(&self.samples[..n]);
        self.samples.len()
    }

    fn set_mutes(&mut self, mask: u32) -> Result<(), i32> {
        self.mutes = mask;
        Ok(())
    }

    fn set_buttons(&mut self, port: u32, mask: u32, changed: u32) -> Result<(), i32> {
        let pad = self.pads.get_mut(port as usize).ok_or(status::NO_SUCH_PORT)?;
        *pad = (*pad & !changed) | (mask & changed);
        Ok(())
    }

    fn set_axis(&mut self, port: u32, axis: u32, value: f64) -> Result<(), i32> {
        if port != 0 || axis != Axis::LeftX as u32 {
            return Err(status::NOT_SUPPORTED);
        }
        self.axis = value.clamp(-1.0, 1.0);
        Ok(())
    }

    fn snapshot_size(&self) -> usize {
        self.state_size()
    }

    fn save_snapshot(&mut self, out: &mut [u8]) -> Result<usize, i32> {
        let n = self.save_state(out).map_err(|e| ffi::Status::status(&e))?;
        out[..4].copy_from_slice(SNAP);
        Ok(n)
    }

    fn snapshot_layout(&self) -> String {
        self.layout().replace("magic Magic", "magic Snapshot")
    }

    fn space_size(&self, space: u32) -> Result<i64, i32> {
        match space {
            0 => Ok(256),
            1 => Ok(0),
            _ => Err(status::NO_SUCH_SPACE),
        }
    }

    fn space_read(&mut self, space: u32, address: u32, out: &mut [u8]) -> Result<(), i32> {
        self.space_size(space)?;
        for (i, b) in out.iter_mut().enumerate() {
            *b = *self.ram.get(address as usize + i).unwrap_or(&0);
        }
        Ok(())
    }

    fn space_write(&mut self, space: u32, address: u32, data: &[u8]) -> Result<(), i32> {
        match space {
            0 => {
                for (i, &b) in data.iter().enumerate() {
                    if let Some(d) = self.ram.get_mut(address as usize + i) {
                        *d = b;
                    }
                }
                Ok(())
            }
            1 if faults() & FAULT_READ_ONLY_WRITABLE != 0 => Ok(()),
            1 => Err(status::READ_ONLY),
            _ => Err(status::NO_SUCH_SPACE),
        }
    }

    fn battery(&self, which: u32) -> Result<(&[u8], u32), i32> {
        match (which, &self.card) {
            (0, _) => Ok((&self.sram, flags::BATTERY_TRACKED | self.sram_dirty as u32)),
            (1, Some(card)) => Ok((card, flags::BATTERY_TRACKED | self.card_dirty as u32)),
            (2, _) if self.memory.is_some() => Ok((self.memory.as_ref().unwrap(), flags::BATTERY_TRACKED | self.memory_dirty as u32)),
            _ => Err(status::BAD_FILE),
        }
    }

    fn battery_saved(&mut self, which: u32) -> Result<(), i32> {
        match which {
            1 => self.card_dirty = false,
            2 => self.memory_dirty = false,
            _ => self.sram_dirty = false,
        }
        Ok(())
    }

    fn set_rom_patches(&mut self, triples: &[u32]) -> Result<(), i32> {
        self.patches = triples.to_vec();
        Ok(())
    }

    fn set_cheat_pokes(&mut self, quads: &[u32]) -> Result<(), i32> {
        self.pokes = quads.to_vec();
        Ok(())
    }

    fn set_settings(&mut self, s: &Settings) -> Result<(), i32> {
        if let Some(v) = s.get("Wide") {
            self.wide = v == "true";
            self.draw();
        }
        if let Some(v) = s.get("Rate") {
            self.pending_rate = v.parse().unwrap_or(32000);
        }
        if let Some(v) = s.get("Threads") {
            self.threads = v.parse().unwrap_or(1);
        }
        Ok(())
    }

    fn setting_notes(&self) -> Vec<(String, String)> {
        if self.wide { vec![("Wide".into(), "The picture is drawn twice as wide.".into())] } else { Vec::new() }
    }

    fn debug_hooks(&mut self) -> Option<&mut Hooks> {
        Some(&mut self.hooks)
    }

    /// One step is one frame here: checked before it unless the host says it has already decided to run it.
    fn debug_run_frame(&mut self, flags: u32, detail: &mut u64) -> Result<u32, i32> {
        use emusen_native::debug::{cdl, hw_event, raster, run, stop, trace_cfg, trace_rec};
        let pc = self.frames as u32 & 0xFF;
        if flags & run::UNCHECKED == 0 {
            let why = self.hooks.stop_before(pc);
            if why != 0 {
                return Ok(why);
            }
            if self.stop_scanline != raster::NONE {
                let (line, dot, bits) = if self.stop_scanline == raster::ANY {
                    (0u32, self.stop_dot as u32, stop::DOT)
                } else if self.stop_dot == raster::NONE {
                    (self.stop_scanline as u32, 0u32, stop::SCANLINE)
                } else {
                    (self.stop_scanline as u32, self.stop_dot as u32, stop::SCANLINE | stop::DOT)
                };
                *detail = ((line as u64) << 32) | (dot as u64);
                return Ok(bits);
            }
        }
        if self.unlogged_interrupts && self.hooks.interrupts && self.frames % 4 == 3 && self.interrupted != self.frames {
            self.interrupted = self.frames;
            return Ok(stop::INTERRUPT);
        }
        if self.trace_mask & 1 != 0 {
            let byte = self.ram[pc as usize];
            let mut rec = TraceRecord {
                size: std::mem::size_of::<TraceRecord>() as u32,
                cycle: self.frames.max(0) as u64,
                pc: pc as u64,
                scanline: 0,
                dot: 0,
                processor: 0,
                insn_len: 1,
                mem_space: 0xFF,
                ..TraceRecord::default()
            };
            rec.insn_bytes[0] = byte;
            if self.trace_flags & trace_cfg::MEMORY != 0 {
                rec.flags |= trace_rec::MEM_READ;
                rec.mem_addr = pc as u64;
                rec.mem_value = byte as u64;
                rec.mem_space = 0;
            }
            if self.trace_flags & trace_cfg::REGISTERS != 0 {
                rec.reg_count = 1;
                rec.reg_indices[0] = 0;
                rec.regs[0] = self.frames as u64;
            }
            self.trace_queue.push_back(rec);
        }
        if self.cdl_armed {
            if self.cdl_ram.is_empty() {
                self.cdl_ram.resize(256, 0);
            }
            self.cdl_ram[pc as usize] |= cdl::EXEC_OPCODE as u8;
        }
        self.hooks.record(pc);
        let before = self.samples.len();
        self.advance(detail)?;
        if self.event_categories != 0 {
            self.current_events.clear();
            if self.event_categories & hw_event::PPU_WRITE != 0 {
                self.current_events.push(HwEvent {
                    size: std::mem::size_of::<HwEvent>() as u32,
                    category: hw_event::PPU_WRITE,
                    scanline: 1,
                    dot: 2,
                    address: 0x2000,
                    value: self.frames as u32,
                    pc,
                    processor: 0,
                    channel: 0xFF,
                    width: 1,
                    flags: 0,
                });
            }
            self.last_events = self.current_events.clone();
        }
        if faults() & FAULT_OBSERVED_FRAME_DIFFERS != 0 {
            self.samples.truncate(before);
        }
        Ok(0)
    }

    fn debug_pc(&self, processor: u32) -> Option<u64> {
        (processor == 0).then_some(self.frames as u64 & 0xFF)
    }

    fn debug_registers(&self, processor: u32) -> Result<Vec<i64>, i32> {
        match processor {
            0 => Ok(vec![self.frames]),
            TIMER_UNIT if faults() & FAULT_UNIT_SHORT != 0 => Ok(vec![self.ram[2] as i64]),
            TIMER_UNIT => Ok(vec![self.ram[2] as i64, self.frames]),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    fn units(&self) -> Vec<Unit> {
        vec![Unit { id: TIMER_UNIT, name: "Timer".into(), kind: "timer".into(), registers: vec![("Count".into(), 8), ("Frames".into(), 64)] }]
    }

    fn ring_lend(&mut self, ring: Option<&Ring>) -> Result<(), i32> {
        // A counter with no device: every ring is on a card it does not hold (EmuSen_CoreAPI.md §6.43).
        if ring.is_some() { Err(status::NOT_SUPPORTED) } else { Ok(()) }
    }

    fn frame_ring(&mut self) -> Result<Option<RingFrame>, i32> {
        Ok(None)
    }

    fn outputs(&self) -> Vec<Output> {
        vec![Output { port: 0, output: 0, kind: OutputKind::StrongMotor, label: "Motor".into() }, Output { port: 0, output: 1, kind: OutputKind::Light, label: "Lamp".into() }]
    }

    fn output_level(&self, port: u32, output: u32) -> u16 {
        match (port, output) {
            (0, 0) => (self.frames as u64).wrapping_mul(997) as u16,
            (0, 1) => if self.frames % 4 < 2 { 0xFFFF } else { 0 },
            _ => 0,
        }
    }

    fn counters(&self) -> Vec<Counter> {
        let counter = |name: &str, label: &str, unit: &str, kind: &str| Counter { name: name.into(), label: label.into(), unit: unit.into(), kind: kind.into() };
        vec![counter("test.frames", "Frames run", "frames", "total"), counter("test.samples", "Samples waiting", "samples", "level")]
    }

    fn telemetry(&self, out: &mut [i64]) -> usize {
        let moved = if faults() & FAULT_TELEMETRY_MOVES != 0 { self.reads.replace(self.reads.get() + 1) + 1 } else { 0 };
        for (o, v) in out.iter_mut().zip([self.frames + moved, self.samples.len() as i64]) {
            *o = v;
        }
        2
    }

    fn set_present(&mut self, port: u32, present: bool) -> Result<(), i32> {
        if port >= 2 && faults() & FAULT_PRESENCE_ANY_PORT == 0 {
            return Err(status::NO_SUCH_PORT);
        }
        let bit = 1u8 << (port % 8);
        self.ram[ABSENT] = if present { self.ram[ABSENT] & !bit } else { self.ram[ABSENT] | bit };
        Ok(())
    }

    fn debug_translate(&self, processor: u32, address: u32) -> Result<Option<u32>, i32> {
        if processor != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        let skew = if faults() & FAULT_TRANSLATE_UNSTABLE != 0 { (self.reads.replace(self.reads.get() + 1) & 1) as u32 } else { 0 };
        Ok((address < 0x1_0000).then_some((address & 0xFF) + skew))
    }

    fn battery_files(system: &str) -> Option<Vec<Battery>> {
        let inside = Battery::console(2, ".mem").label("Inside the console");
        let inside = if faults() & FAULT_MEDIUM_DISAGREES != 0 { inside.medium("test.card").port(7) } else { inside.medium("test.memory") };
        (system == system_id()).then(|| vec![Battery::game(0, ".srm"), Battery::removable(1, ".card").medium("test.card").label("Card slot"), inside])
    }

    fn drives(&self) -> Vec<Drive> {
        if self.cartridge {
            return Vec::new();
        }
        vec![Drive { drive: 0, label: "Test drive".into(), kind: "cd".into(), lid_open: self.lid_open, loaded: self.disc != 0 }]
    }

    fn media_lid(&mut self, drive: u32, open: bool) -> Result<(), i32> {
        self.has_drive(drive)?;
        self.lid_open = open;
        Ok(())
    }

    fn media_insert(&mut self, drive: u32, insert: &Insert<'_>) -> Result<(), i32> {
        self.has_drive(drive)?;
        if !self.lid_open && !insert.restore {
            return Err(status::LID_CLOSED);
        }
        (self.disc, self.rom) = match insert.image {
            None => (0, Kept::default()),
            Some(image) => (fingerprint(payload(image)?), keep(image)),
        };
        Ok(())
    }

    fn debug_disassemble(&mut self, processor: u32, space: u32, address: u32, count: u32) -> Result<Vec<Instruction>, i32> {
        self.debug_disassemble_ex(processor, space, address, count, 0)
    }

    fn debug_set_register(&mut self, processor: u32, index: u32, value: u64) -> Result<(), i32> {
        match (processor, index) {
            (0, 0) => {
                self.frames = value as i64;
                Ok(())
            }
            (TIMER_UNIT, 0) => {
                self.ram[2] = (value & 0xFF) as u8;
                Ok(())
            }
            (TIMER_UNIT, 1) => Err(status::READ_ONLY),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    fn debug_disassemble_ex(&mut self, processor: u32, space: u32, address: u32, count: u32, flags: u32) -> Result<Vec<Instruction>, i32> {
        if processor != 0 || space != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        Ok((0..count)
            .map(|i| {
                let a = address.wrapping_add(i);
                let b = *self.ram.get(a as usize).unwrap_or(&0);
                let operands = if flags == 0 { format!("${b:02X}") } else { format!("${b:02X} ;f={flags:#x}") };
                Instruction { address: a, bytes: vec![b], mnemonic: "DB".into(), operands, reference: (b == 0x20).then_some((Reference::Call, b as u32)) }
            })
            .collect())
    }

    fn debug_set_trace(&mut self, processor_mask: u32, flags: u32) -> Result<(), i32> {
        if flags & emusen_native::debug::trace_cfg::CLEAR != 0 {
            self.trace_queue.clear();
        }
        self.trace_mask = processor_mask;
        self.trace_flags = flags & !emusen_native::debug::trace_cfg::CLEAR;
        Ok(())
    }

    fn debug_trace_waiting(&self) -> Result<usize, i32> {
        Ok(self.trace_queue.len())
    }

    fn debug_trace_drain(&mut self, out: &mut [TraceRecord]) -> Result<usize, i32> {
        let n = out.len().min(self.trace_queue.len());
        for slot in &mut out[..n] {
            *slot = self.trace_queue.pop_front().unwrap();
        }
        Ok(n)
    }

    fn debug_set_events(&mut self, categories: u32, stop_scanline: i32, stop_dot: i32) -> Result<(), i32> {
        self.event_categories = categories;
        self.stop_scanline = stop_scanline;
        self.stop_dot = stop_dot;
        Ok(())
    }

    fn debug_events(&self, which: u32) -> Result<&[HwEvent], i32> {
        match which {
            emusen_native::debug::hw_events::LAST_FRAME => Ok(&self.last_events),
            emusen_native::debug::hw_events::CURRENT_FRAME => Ok(&self.current_events),
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    fn debug_raster(&self) -> Result<RasterPos, i32> {
        Ok(RasterPos {
            size: std::mem::size_of::<RasterPos>() as u32,
            flags: emusen_native::debug::raster::DISPLAY_ENABLED,
            frame: self.frames.max(0) as u64,
            scanline: 0,
            dot: 0,
            total_scanlines: 262,
            dots_per_scanline: 341,
        })
    }

    fn debug_set_cdl(&mut self, space: u32, flags: u32) -> Result<(), i32> {
        if space != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        if flags & emusen_native::debug::cdl_cfg::CLEAR != 0 {
            self.cdl_ram.fill(0);
        }
        self.cdl_armed = flags & emusen_native::debug::cdl_cfg::ARM != 0;
        if self.cdl_armed && self.cdl_ram.is_empty() {
            self.cdl_ram.resize(256, 0);
        }
        Ok(())
    }

    fn debug_cdl_read(&self, space: u32) -> Result<&[u8], i32> {
        if space != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        Ok(&self.cdl_ram)
    }

    fn debug_cdl_write(&mut self, space: u32, address: u32, data: &[u8], mode: u32) -> Result<usize, i32> {
        if space != 0 {
            return Err(status::NOT_SUPPORTED);
        }
        if self.cdl_ram.is_empty() {
            self.cdl_ram.resize(256, 0);
        }
        let start = address as usize;
        if start >= self.cdl_ram.len() {
            return Ok(0);
        }
        let n = data.len().min(self.cdl_ram.len() - start);
        if mode == emusen_native::debug::cdl_write::OR {
            for (d, &s) in self.cdl_ram[start..start + n].iter_mut().zip(&data[..n]) {
                *d |= s;
            }
        } else {
            self.cdl_ram[start..start + n].copy_from_slice(&data[..n]);
        }
        Ok(n)
    }
}

