//! The JSON shapes emusen_crystal.h names, as typed records read by serde. Keys a later minor adds are skipped until a
//! record names them; a key the header gives as possibly null is an `Option`. The header's comment on each call is the
//! record's definition (EmuSen_Qt.md §1.1.1).

use serde::Deserialize;
use serde_json::Value;

/// A session's id; 0 names the current session.
pub type SessionId = u32;

/// One row of `systems`: the systems table's keys, then the runtime's; a system only an engine names has the table's
/// keys at their defaults.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SystemRow {
    pub id: String,
    pub name: String,
    pub console: String,
    pub manufacturer: String,
    pub release_year: i32,
    pub extensions: Vec<String>,
    pub cheat_systems: Vec<String>,
    pub openvgdb_systems: Vec<String>,
    pub cover_aspect: f64,
    pub esde_system: String,
    pub esde_full_name: String,
    pub self_delimiting_images: bool,
    pub attached_to: Option<String>,
    pub screenscraper_system: Option<u32>,
    pub display_name: String,
    pub firmware_name: Option<String>,
    pub cheat_space: Option<String>,
    pub media: Vec<Medium>,
    pub byte_order: Option<String>,
    pub libretro_databases: Vec<String>,
    pub libretro_systemids: Vec<String>,
    pub firmware_note: Option<String>,
    pub rumble: bool,
    pub look: Look,
    pub engines: Vec<String>,
    pub starts_empty: bool,
    pub core: Option<CoreOf>,
    pub controllers: Controllers,
}

/// A save medium as the console's manager names it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Medium {
    pub id: String,
    pub title: String,
    pub noun: String,
}

/// How a console is drawn: its hue, its body and a planet's features.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Look {
    pub hue: f64,
    pub body: String,
    pub palette: Vec<String>,
    pub craters: f64,
    pub bands: f64,
    pub cap: f64,
    pub moons: u32,
}

/// The engine's facts riding on a system's row or a shelf: the names `core <name>` knows it by.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CoreOf {
    pub names: Vec<String>,
    pub display_name: String,
    pub console: String,
    pub extensions: Vec<String>,
}

/// A console's pad: the canonical controls and axes, its most ports and each player's controller.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Controllers {
    pub buttons: Vec<u32>,
    pub axes: Vec<u32>,
    pub ports: u32,
    pub players: Vec<Option<String>>,
}

/// One row of `sessions`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct SessionRow {
    pub id: SessionId,
    pub engine: String,
    pub current: bool,
}

/// One of the library's shelves.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Shelf {
    pub name: String,
    pub label: String,
    pub system: String,
    pub esde_system: String,
    pub esde_full_name: String,
    pub core: CoreOf,
}

/// One engine discovery found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Engine {
    pub name: String,
    pub id: String,
    pub version: String,
    pub systems: Vec<String>,
    pub available: bool,
    pub report: Option<String>,
    pub trust: Option<String>,
}

/// One core library found, unloaded, with what the player's approval shows.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CoreRow {
    pub library: Option<String>,
    pub sidecar: Option<String>,
    pub sha256: Option<String>,
    pub abi: Option<Value>,
    pub development: Option<bool>,
    pub engine: Option<String>,
    pub report: Option<String>,
    pub directory: Option<String>,
    pub trust: Option<String>,
    pub name: Option<String>,
    pub authors: Vec<String>,
    pub license: Option<String>,
    pub systems: Vec<String>,
    pub libretro: Option<LibretroCore>,
    pub firmware: Option<String>,
}

/// An installed libretro core on a row of `cores`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LibretroCore {
    pub folder: String,
    pub file: String,
    pub sha256: String,
    pub corename: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub license: Option<String>,
    pub authors: Vec<String>,
    pub source: Option<String>,
    pub build: Option<String>,
    pub trust: Option<String>,
}

/// What opens a file and with which engine, as `open` would.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Route {
    pub system: Option<String>,
    pub console: Option<String>,
    pub engine: Option<String>,
    pub reason: Option<String>,
    pub cartridge: Option<Value>,
    pub shelf: Option<String>,
    pub waiting_default: Option<WaitingDefault>,
    pub default_held: Option<WaitingDefault>,
}

/// A system's default libretro core that waits for approval, or is held; `reason` only when held.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct WaitingDefault {
    pub stem: String,
    pub sha256: String,
    pub reason: Option<String>,
}

/// The session as a front end shows it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SessionInfo {
    pub id: SessionId,
    pub engine: String,
    pub system: String,
    pub console: String,
    pub game: Option<Game>,
    pub run: String,
    pub halted: Option<Halted>,
    pub ports: Vec<Port>,
    pub buttons: Vec<u32>,
    pub axes: Vec<u32>,
    pub discs: Discs,
    pub picture: Picture,
    pub frame_rate_hz: f64,
    pub total_frames: u64,
    pub state_version: Option<u32>,
    pub rewind_capture: Option<bool>,
    pub rewind_withheld: Option<String>,
    pub notices: Notices,
    pub state: Option<StateFormat>,
    pub television_standard: Option<String>,
}

/// The game a session runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Game {
    pub path: String,
    pub name: String,
}

/// Where a halt stopped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Halted {
    #[serde(deserialize_with = "deserialize_processor")]
    pub processor: String,
    pub address: u64,
}

pub(crate) fn deserialize_processor<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct ProcessorVisitor;

    impl<'de> serde::de::Visitor<'de> for ProcessorVisitor {
        type Value = String;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a processor name string or integer id")
        }

        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(v.to_owned())
        }

        fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
            Ok(v)
        }

        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(v.to_string())
        }

        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
            u64::try_from(v)
                .map(|n| n.to_string())
                .map_err(|_| E::invalid_value(serde::de::Unexpected::Signed(v), &self))
        }
    }

    deserializer.deserialize_any(ProcessorVisitor)
}

pub(crate) fn deserialize_opt_processor<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct OptProcessorVisitor;

    impl<'de> serde::de::Visitor<'de> for OptProcessorVisitor {
        type Value = Option<String>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("null, a processor name string, or a non-negative integer id")
        }

        fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_some<D2: serde::Deserializer<'de>>(self, deserializer: D2) -> Result<Self::Value, D2::Error> {
            deserialize_processor(deserializer).map(Some)
        }
    }

    deserializer.deserialize_option(OptProcessorVisitor)
}

/// A port and the controller in it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Port {
    pub port: u32,
    pub controller: Option<String>,
}

/// The session's discs; `index` is none with no disc in the drive, which the runtime writes as -1 (a console started
/// empty, a disc taken out). Any other index below zero is not read: `index` is none and `unread_index` holds it, and
/// the rest of the answer is read as written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "DiscsAnswer")]
pub struct Discs {
    pub count: u32,
    pub index: Option<u32>,
    pub unread_index: Option<i64>,
    pub can_change: bool,
    pub lid_open: bool,
}

/// The discs as the runtime writes them, before the index is read.
#[derive(Default, Deserialize)]
#[serde(default)]
struct DiscsAnswer {
    count: u32,
    index: Option<i64>,
    can_change: bool,
    lid_open: bool,
}

impl From<DiscsAnswer> for Discs {
    fn from(a: DiscsAnswer) -> Discs {
        let read = match a.index {
            None | Some(EMPTY_DRIVE) => Ok(None),
            Some(i) => u32::try_from(i).map(Some).map_err(|_| i),
        };
        Discs { count: a.count, index: read.unwrap_or(None), unread_index: read.err(), can_change: a.can_change, lid_open: a.lid_open }
    }
}

/// The index the runtime writes for a drive with no disc in it.
const EMPTY_DRIVE: i64 = -1;

/// The picture's shape.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub width: i32,
    pub height: i32,
    pub row_repeat: i32,
}

/// The words a session carries for the player, each possibly none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Notices {
    pub engine: Option<String>,
    pub firmware: Option<String>,
    pub media: Option<String>,
}

/// The machine's state format and the versions it loads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StateFormat {
    pub format: Option<String>,
    pub version: Option<u32>,
    pub loads_from: Vec<u32>,
}

/// One row of a console's settings schema.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SettingRow {
    pub key: String,
    pub label: String,
    pub hint: Option<String>,
    pub kind: String,
    pub default: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub choices: Option<Vec<String>>,
    pub choice_labels: Option<Vec<String>>,
    pub group: Option<String>,
    pub category: Option<String>,
    pub effect: Option<String>,
    pub note: Option<String>,
    pub shown_with: Option<ShownWith>,
    /// The running engine holds the value, its note saying why.
    pub locked: bool,
}

/// The key and value a setting means something only with.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct ShownWith {
    pub key: String,
    pub value: String,
}

/// A firmware file a game needs and the library does not hold.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FirmwareNeed {
    pub core: String,
    pub chip: Option<String>,
    pub file: String,
    pub size: u64,
    pub purpose: Option<String>,
    pub alternate_names: Vec<String>,
    pub parts: Option<Value>,
    pub required: bool,
    pub replacement: Option<Replacement>,
    /// The entry as the runtime wrote it, which `firmware_install` takes back.
    #[serde(skip)]
    pub request: Value,
}

/// What an open replacement does in place of a firmware file, and its cost.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Replacement {
    pub effect: Option<String>,
    pub cost: Option<String>,
}

/// Each discovered system's firmware.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FirmwareOverview {
    pub folder: String,
    pub folders: Vec<String>,
    pub systems: Vec<FirmwareSystem>,
}

/// One system of the overview.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FirmwareSystem {
    pub name: String,
    pub engine: Option<String>,
    pub items: Vec<FirmwareItem>,
}

/// One firmware file of the overview.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FirmwareItem {
    pub label: String,
    pub file: String,
    pub size: u64,
    pub present: bool,
    pub wrong_size: bool,
    pub effect: Option<String>,
    pub cost: Option<String>,
    pub found_in: Option<String>,
    pub wrong_size_in: Option<String>,
}

/// Each firmware file a system's engines declare, and whether the library holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FirmwareStatus {
    pub system: String,
    pub firmware: Vec<FirmwareFile>,
}

/// One file of a system's firmware status; `status` is "present", "missing" or "not_needed".
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct FirmwareFile {
    pub label: String,
    pub file: String,
    pub required: bool,
    pub status: String,
    pub need: String,
}

impl FirmwareFile {
    /// The status of a file the player's folders hold.
    pub const PRESENT: &'static str = "present";
    /// The status of a required file not found.
    pub const MISSING: &'static str = "missing";

    pub fn present(&self) -> bool {
        self.status == Self::PRESENT
    }

    pub fn missing(&self) -> bool {
        self.status == Self::MISSING
    }
}

/// The cheat codecs' catalogue and each system's pair.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CheatCodecs {
    pub codecs: Vec<CheatCodec>,
    pub systems: Vec<CheatPair>,
}

/// One cheat codec; `kind` is "RamPoke" or "RomPatch".
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CheatCodec {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub space: Option<String>,
}

/// A system's automatic and explicit codec.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CheatPair {
    pub id: String,
    pub auto: Option<String>,
    pub explicit: Option<String>,
}

/// A code's answers from one codec; each part a refusal's words where the codec refused it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CheatDecode {
    pub can: Value,
    pub decode: Value,
    pub compare: Value,
    pub writes: Value,
}

/// One state slot, 0 the resume state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StateSlot {
    pub slot: u32,
    pub path: String,
    pub exists: bool,
    pub saved_at: Option<String>,
}

/// The record states.db keeps of a state file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct StateRecord {
    pub console: Option<String>,
    pub core: Option<String>,
    pub state_version: Option<u32>,
    pub build: Option<String>,
    pub saved_at: Option<String>,
    pub rom_file: Option<String>,
    pub rom_md5: Option<String>,
    pub rom_bytes: Option<u64>,
}

/// The rewind history.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RewindReel {
    pub enabled: bool,
    pub interval_frames: u32,
    pub budget_bytes: u64,
    pub depth: u32,
    pub buffered_bytes: u64,
    pub snapshot_bytes: u64,
    pub seconds: f64,
    pub moments: Vec<Moment>,
}

/// One moment of the history, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Moment {
    pub frame: u64,
    pub core_frames: u64,
    pub picture: Option<Picture>,
}

/// The session's save media.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SaveMedia {
    pub notice: Option<String>,
    pub media: Vec<SaveMedium>,
}

/// One medium of a session; `kind` "removable" or "console", `mode` "game", "shared" or "named".
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SaveMedium {
    pub medium: String,
    pub title: String,
    pub noun: String,
    pub extension: String,
    pub kind: String,
    pub mode: String,
    pub slots: Vec<SaveSlot>,
}

/// A slot of a medium and its file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SaveSlot {
    pub label: String,
    pub name: String,
    pub path: String,
}

/// The session service's own reading of a session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ServiceInfo {
    pub id: SessionId,
    pub engine: String,
    pub system: String,
    pub byte_order: String,
    pub frame: u64,
    pub max_sprites: Option<u32>,
    pub tilemap_entry_stride: Option<u32>,
    pub halted: bool,
    pub paused: bool,
    pub capabilities: Vec<String>,
}

/// One memory space as `emusen_session_v1::spaces` reports it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SpaceInfo {
    pub name: String,
    pub size: i32,
    pub writable: bool,
    pub side_effects: bool,
    pub byte_order: String,
}

/// A session's cheat codecs as its table answers them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SessionCodecs {
    pub auto: Option<CheatCodec>,
    pub explicit: Option<CheatCodec>,
    pub systems: Vec<String>,
}

/// One hardware graphics or pipeline view exposed by `debug_caps`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct GfxViewInfo {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub width: u32,
    pub height: u32,
    pub space: String,
}

/// Active session architecture and debug view capabilities (`debug_caps`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DebugCaps {
    pub architecture: String,
    pub system: String,
    pub tile_spaces: Vec<String>,
    pub tile_bpps: Vec<u32>,
    pub tilemap_layers: u32,
    pub has_oam_addr: bool,
    pub has_tile_addr: bool,
    pub can_set_register: bool,
    pub can_disassemble_ex: bool,
    pub disasm_hints: Vec<String>,
    pub can_trace: bool,
    pub can_hw_events: bool,
    pub can_cdl: bool,
    pub has_mmio_schema: bool,
    pub mmio_groups: Vec<String>,
    pub has_rendered_tilemaps: bool,
    pub gfx_views: Vec<GfxViewInfo>,
}

/// Trace ring status returned by `EMUSEN_SESSION_TRACE_STATUS`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TraceStatus {
    pub supported: bool,
    pub armed: bool,
    pub processor_mask: u32,
    pub capacity: u64,
    pub buffered: u64,
    pub total_recorded: u64,
    pub streaming_path: Option<String>,
    pub condition: Option<String>,
}

/// One decoded instruction row returned by `EMUSEN_SESSION_TRACE_TAIL`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TraceRow {
    pub seq: u64,
    pub cycle: u64,
    pub scanline: i32,
    pub dot: i32,
    pub processor: u32,
    pub cpu_name: String,
    pub pc: u64,
    pub pc_text: String,
    pub bytes_text: String,
    pub mnemonic: String,
    pub operands: String,
    pub label: Option<String>,
    pub regs_text: String,
    pub mem_text: String,
    pub flags: u32,
}

/// Paged trace tail response returned by `EMUSEN_SESSION_TRACE_TAIL`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TraceTail {
    pub total: u64,
    pub rows: Vec<TraceRow>,
}

/// Current beam position and frame raster dimensions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RasterPos {
    pub frame: u64,
    pub scanline: i32,
    pub dot: i32,
    pub total_scanlines: u32,
    pub dots_per_scanline: u32,
    pub flags: u32,
}

/// Hardware event logger status returned by `EMUSEN_SESSION_HW_EVENTS_STATUS`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HwEventsStatus {
    pub supported: bool,
    pub armed: bool,
    pub categories: u32,
    pub stop_scanline: i32,
    pub stop_dot: i32,
    pub raster: RasterPos,
}

/// One recorded hardware/raster event in `EMUSEN_SESSION_HW_EVENTS_SNAPSHOT`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HwEvent {
    pub category: u32,
    pub category_name: String,
    pub scanline: i32,
    pub dot: i32,
    pub address: u32,
    pub value: u32,
    pub pc: u32,
    pub processor: u32,
    pub channel: u32,
    pub width: u32,
    pub flags: u32,
}

/// Frame hardware event snapshot returned by `EMUSEN_SESSION_HW_EVENTS_SNAPSHOT`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct HwEventsSnapshot {
    pub which: u32,
    pub raster: RasterPos,
    pub events: Vec<HwEvent>,
}

/// Per-space 8-bit CDL classification summary.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CdlSpaceStatus {
    pub space: String,
    pub size: u64,
    pub armed: bool,
    pub code_bytes: u64,
    pub data_bytes: u64,
    pub drawn_bytes: u64,
    pub pcm_bytes: u64,
    pub unreached_bytes: u64,
    pub sub_entries: u64,
    pub jump_targets: u64,
}

/// Code/Data Logger status returned by `EMUSEN_SESSION_CDL_STATUS`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CdlStatus {
    pub supported: bool,
    pub spaces: Vec<CdlSpaceStatus>,
}

/// Access counter and recency viewport slice returned by `EMUSEN_SESSION_COUNTERS_SLICE`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CountersSlice {
    pub space: String,
    pub frame: u64,
    pub reads: Vec<u64>,
    pub writes: Vec<u64>,
    pub executes: Vec<u64>,
    pub write_age: Vec<i32>,
    pub read_age: Vec<i32>,
}

/// One decoded bitfield of an MMIO register.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MmioField {
    pub name: String,
    pub msb: u8,
    pub lsb: u8,
    pub raw: u64,
    pub text: String,
    pub kind: String,
}

/// One decoded MMIO/hardware unit register returned by `mmio_registers`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MmioRegister {
    pub group: String,
    pub address: u32,
    pub addr_text: String,
    pub name: String,
    pub label: String,
    pub bits: u8,
    pub access: String,
    pub value: u64,
    pub available: bool,
    pub unit_id: Option<u32>,
    pub unit_name: Option<String>,
    pub unit_reg: Option<String>,
    pub writable: bool,
    pub fields: Vec<MmioField>,
}

/// Structured MMIO bitfield response returned by `mmio_registers`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MmioRegisters {
    pub system: String,
    pub groups: Vec<String>,
    pub registers: Vec<MmioRegister>,
}

/// One memory search match returned by `space_search`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SpaceSearchMatch {
    pub address: u32,
    pub bytes: Vec<u8>,
    pub preview: String,
    pub context: String,
}

/// Memory search response returned by `space_search`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct SpaceSearchResult {
    pub space: String,
    pub total_matches: u64,
    pub truncated: bool,
    pub matches: Vec<SpaceSearchMatch>,
}

/// Decoded `audio_peek` buffer: sample rate in Hz and interleaved PCM samples.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AudioPeek {
    pub sample_rate: u32,
    pub samples: Vec<i16>,
}

/// One register entry returned by processor or hardware unit snapshots.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RegisterValue {
    pub name: String,
    pub value: u64,
    pub bits: u32,
}

/// One structured hardware unit snapshot returned by `TELEMETRY_UNITS`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct UnitInfo {
    pub id: u32,
    pub name: String,
    pub kind: String,
    pub label: Option<String>,
    pub writable_registers: bool,
    pub registers: Vec<RegisterValue>,
}

/// One core telemetry counter returned by `TELEMETRY_COUNTERS`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TelemetryCounter {
    pub name: String,
    pub label: String,
    pub unit: String,
    pub kind: String,
    pub value: i64,
}

/// One frame timing phase returned by `TELEMETRY_PHASES`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TelemetryPhase {
    pub name: String,
    pub ms: f64,
    pub percent: f64,
    pub budget_ms: f64,
}

#[cfg(test)]
mod tests {
    use super::{Discs, Halted, SessionInfo};

    #[test]
    fn an_empty_drive_is_no_index() {
        let read = |text: &str| serde_json::from_str::<Discs>(text).unwrap().index;
        assert_eq!(read(r#"{"count":0,"index":-1}"#), None);
        assert_eq!(read(r#"{"count":2,"index":1}"#), Some(1));
        assert_eq!(read(r#"{"count":0}"#), None);
        let other = serde_json::from_str::<Discs>(r#"{"count":2,"index":-2,"can_change":true}"#).expect("the rest of the answer read");
        assert_eq!((other.index, other.unread_index, other.count, other.can_change), (None, Some(-2), 2, true), "only the runtime's -1 is an empty drive");
        assert_eq!(serde_json::from_str::<Discs>(r#"{"count":0,"index":-1}"#).unwrap().unread_index, None);
    }

    #[test]
    fn halted_accepts_string_and_integer_processor() {
        let named: SessionInfo = serde_json::from_str(r#"{"halted":{"processor":"cpu","address":32768}}"#).unwrap();
        assert_eq!(named.halted, Some(Halted { processor: "cpu".into(), address: 32768 }));
        let indexed: SessionInfo = serde_json::from_str(r#"{"halted":{"processor":0,"address":32768}}"#).unwrap();
        assert_eq!(indexed.halted, Some(Halted { processor: "0".into(), address: 32768 }));
    }
}
