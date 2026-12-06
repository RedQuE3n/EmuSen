//! Shared-page layout types, enums, and compile-time ABI assertions for stack diagnostics.

use super::{DIAG_PAGE_SIZE, FLIGHT_RING_COUNT, THREAD_SLOT_COUNT, slot_state};
use std::mem::{align_of, offset_of, size_of};
use std::sync::atomic::{AtomicU16, AtomicU32, AtomicU64, AtomicU8};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ThreadRole {
    Unknown = 0,
    QtGui = 1,
    QtRender = 2,
    SessionFrame = 3,
    SessionJob = 4,
    SerenityBuilder = 5,
    PadReader = 6,
    AudioWorker = 7,
    TelemetrySampler = 8,
    LibraryWorker = 9,
    ThemeWorker = 10,
    ConfigWorker = 11,
    UiWorker = 12,
    ToolWorker = 13,
    ScrapeWorker = 14,
    DianashExec = 15,
    Watchdog = 16,
    CrystalWorker = 17,
}

impl ThreadRole {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::QtGui,
            2 => Self::QtRender,
            3 => Self::SessionFrame,
            4 => Self::SessionJob,
            5 => Self::SerenityBuilder,
            6 => Self::PadReader,
            7 => Self::AudioWorker,
            8 => Self::TelemetrySampler,
            9 => Self::LibraryWorker,
            10 => Self::ThemeWorker,
            11 => Self::ConfigWorker,
            12 => Self::UiWorker,
            13 => Self::ToolWorker,
            14 => Self::ScrapeWorker,
            15 => Self::DianashExec,
            16 => Self::Watchdog,
            17 => Self::CrystalWorker,
            _ => Self::Unknown,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::QtGui => "QtGui",
            Self::QtRender => "QtRender",
            Self::SessionFrame => "SessionFrame",
            Self::SessionJob => "SessionJob",
            Self::SerenityBuilder => "SerenityBuilder",
            Self::PadReader => "PadReader",
            Self::AudioWorker => "AudioWorker",
            Self::TelemetrySampler => "TelemetrySampler",
            Self::LibraryWorker => "LibraryWorker",
            Self::ThemeWorker => "ThemeWorker",
            Self::ConfigWorker => "ConfigWorker",
            Self::UiWorker => "UiWorker",
            Self::ToolWorker => "ToolWorker",
            Self::ScrapeWorker => "ScrapeWorker",
            Self::DianashExec => "DianashExec",
            Self::Watchdog => "Watchdog",
            Self::CrystalWorker => "CrystalWorker",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ThreadPhase {
    Idle = 0,
    Running = 1,
    PausedWait = 2,
    WaitingSwap = 3,
    WaitingDeviceTaken = 4,
    WaitingCrystalGate = 5,
    InCoreRunFrame = 6,
    InAudioDrain = 7,
    InRewind = 8,
    InStateSave = 9,
    InStateLoad = 10,
    InResumeSave = 11,
    InPictureWithdraw = 12,
    ClosingJoin = 13,
    QtRenderDraw = 14,
    ShaderCompile = 15,
    DiskIo = 16,
    NetIo = 17,
    SqlBusyWait = 18,
    ShellCommand = 19,
}

impl ThreadPhase {
    pub fn from_u32(v: u32) -> Option<Self> {
        Some(match v {
            0 => Self::Idle,
            1 => Self::Running,
            2 => Self::PausedWait,
            3 => Self::WaitingSwap,
            4 => Self::WaitingDeviceTaken,
            5 => Self::WaitingCrystalGate,
            6 => Self::InCoreRunFrame,
            7 => Self::InAudioDrain,
            8 => Self::InRewind,
            9 => Self::InStateSave,
            10 => Self::InStateLoad,
            11 => Self::InResumeSave,
            12 => Self::InPictureWithdraw,
            13 => Self::ClosingJoin,
            14 => Self::QtRenderDraw,
            15 => Self::ShaderCompile,
            16 => Self::DiskIo,
            17 => Self::NetIo,
            18 => Self::SqlBusyWait,
            19 => Self::ShellCommand,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Running => "Running",
            Self::PausedWait => "PausedWait",
            Self::WaitingSwap => "WaitingSwap",
            Self::WaitingDeviceTaken => "WaitingDeviceTaken",
            Self::WaitingCrystalGate => "WaitingCrystalGate",
            Self::InCoreRunFrame => "InCoreRunFrame",
            Self::InAudioDrain => "InAudioDrain",
            Self::InRewind => "InRewind",
            Self::InStateSave => "InStateSave",
            Self::InStateLoad => "InStateLoad",
            Self::InResumeSave => "InResumeSave",
            Self::InPictureWithdraw => "InPictureWithdraw",
            Self::ClosingJoin => "ClosingJoin",
            Self::QtRenderDraw => "QtRenderDraw",
            Self::ShaderCompile => "ShaderCompile",
            Self::DiskIo => "DiskIo",
            Self::NetIo => "NetIo",
            Self::SqlBusyWait => "SqlBusyWait",
            Self::ShellCommand => "ShellCommand",
        }
    }

    pub fn is_stall_watched(self) -> bool {
        matches!(self, Self::ClosingJoin | Self::InPictureWithdraw | Self::WaitingCrystalGate)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Subsystem {
    General = 0,
    Thread = 1,
    Crystal = 2,
    Picture = 3,
    Audio = 4,
    Ui = 5,
    Serenity = 6,
    Library = 7,
    Scrape = 8,
    Dianash = 9,
    Watchdog = 10,
}

impl Subsystem {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Thread,
            2 => Self::Crystal,
            3 => Self::Picture,
            4 => Self::Audio,
            5 => Self::Ui,
            6 => Self::Serenity,
            7 => Self::Library,
            8 => Self::Scrape,
            9 => Self::Dianash,
            10 => Self::Watchdog,
            _ => Self::General,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Thread => "thread",
            Self::Crystal => "crystal",
            Self::Picture => "picture",
            Self::Audio => "audio",
            Self::Ui => "ui",
            Self::Serenity => "serenity",
            Self::Library => "library",
            Self::Scrape => "scrape",
            Self::Dianash => "dianash",
            Self::Watchdog => "watchdog",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Level {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
    Fatal = 5,
}

impl Level {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Trace,
            1 => Self::Debug,
            2 => Self::Info,
            3 => Self::Warn,
            4 => Self::Error,
            _ => Self::Fatal,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
            Self::Fatal => "FATAL",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum EventKind {
    Generic = 0,
    ThreadSpawn = 1,
    ThreadExit = 2,
    PhaseChange = 3,
    StallDetected = 4,
    StallRecovered = 5,
    DumpWritten = 6,
    SignalReceived = 7,
    Panic = 8,
    GateWait = 9,
    UiScreen = 10,
    SelfTest = 11,
}

impl EventKind {
    pub fn from_u16(v: u16) -> Self {
        match v {
            1 => Self::ThreadSpawn,
            2 => Self::ThreadExit,
            3 => Self::PhaseChange,
            4 => Self::StallDetected,
            5 => Self::StallRecovered,
            6 => Self::DumpWritten,
            7 => Self::SignalReceived,
            8 => Self::Panic,
            9 => Self::GateWait,
            10 => Self::UiScreen,
            11 => Self::SelfTest,
            _ => Self::Generic,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::ThreadSpawn => "thread_spawn",
            Self::ThreadExit => "thread_exit",
            Self::PhaseChange => "phase_change",
            Self::StallDetected => "stall_detected",
            Self::StallRecovered => "stall_recovered",
            Self::DumpWritten => "dump_written",
            Self::SignalReceived => "signal_received",
            Self::Panic => "panic",
            Self::GateWait => "gate_wait",
            Self::UiScreen => "ui_screen",
            Self::SelfTest => "selftest",
        }
    }
}

#[repr(C, align(64))]
pub struct DiagHeader {
    pub magic: [AtomicU8; 8],
    pub version: AtomicU32,
    pub pid: AtomicU32,
    pub start_unix_ms: AtomicU64,
    pub start_mono_ns: AtomicU64,
    pub watchdog_beat_ns: AtomicU64,
    pub stall_seq: AtomicU32,
    pub panic_state: AtomicU32,
    pub shown_screen: AtomicU32,
    pub prev_screen: AtomicU32,
    pub window_flags: AtomicU32,
    pub _pad0: AtomicU32,
    pub flight_write_idx: AtomicU64,
    pub build_tag: [AtomicU8; 64],
    pub _reserved: [AtomicU8; 120],
}

#[repr(C, align(64))]
pub struct CrystalGateState {
    pub session_id: AtomicU32,
    pub pending_waiters: AtomicU32,
    pub run_flags: AtomicU32,
    pub _pad: AtomicU32,
    pub frame_tid: AtomicU64,
    pub in_frame_tid: AtomicU64,
    pub owner_tid: AtomicU64,
    pub total_frames: AtomicU64,
    pub last_frame_ns: AtomicU64,
    pub max_gate_wait_ns: AtomicU64,
}

#[repr(C, align(64))]
pub struct PictureFeedState {
    pub swaps: AtomicU64,
    pub handed: AtomicU64,
    pub shown: AtomicU64,
    pub dropped: AtomicU64,
    pub repeated: AtomicU64,
    pub last_swap_ns: AtomicU64,
    pub drawing_tid: AtomicU64,
    pub waiting_taken_target: AtomicU64,
    pub builder_phase: AtomicU32,
    pub _pad: [AtomicU8; 60],
}

#[repr(C, align(64))]
pub struct AudioDiagState {
    pub sample_rate: AtomicU32,
    pub device_open: AtomicU32,
    pub queued_frames: AtomicU64,
    pub target_frames: AtomicU64,
    pub submitted_frames: AtomicU64,
    pub _pad: [AtomicU8; 32],
}

#[repr(C, align(64))]
pub struct DiagSubsystemState {
    pub crystal_gate: CrystalGateState,
    pub picture_feed: PictureFeedState,
    pub audio: AudioDiagState,
}

#[repr(C, align(64))]
pub struct ThreadSlot {
    pub state: AtomicU32,
    pub generation: AtomicU32,
    pub os_tid: AtomicU64,
    pub crystal_tid: AtomicU64,
    pub role: AtomicU32,
    pub phase: AtomicU32,
    pub heartbeat_ns: AtomicU64,
    pub phase_since_ns: AtomicU64,
    pub phase_arg: AtomicU64,
    pub transitions: AtomicU64,
    pub name: [AtomicU8; 48],
    pub name_len: AtomicU32,
    pub _pad: [AtomicU8; 12],
}

#[repr(C)]
pub struct FlightEntry {
    pub seq: AtomicU64,
    pub mono_ns: AtomicU64,
    pub os_tid: AtomicU32,
    pub subsystem: AtomicU8,
    pub level: AtomicU8,
    pub kind: AtomicU16,
    pub arg_a: AtomicU64,
    pub arg_b: AtomicU64,
    pub msg: [AtomicU8; 56],
}

#[repr(C, align(64))]
pub struct CrashBreadcrumb {
    pub seq: AtomicU32,
    pub signal: AtomicU32,
    pub os_tid: AtomicU64,
    pub mono_ns: AtomicU64,
    pub len: AtomicU32,
    pub _pad: AtomicU32,
    pub text: [AtomicU8; 7648],
}

#[repr(C, align(64))]
pub struct DiagSharedPage {
    pub header: DiagHeader,
    pub subsystems: DiagSubsystemState,
    pub threads: [ThreadSlot; THREAD_SLOT_COUNT],
    pub flight: [FlightEntry; FLIGHT_RING_COUNT],
    pub crash: CrashBreadcrumb,
}

const _: () = assert!(size_of::<DiagHeader>() == 256);
const _: () = assert!(size_of::<CrystalGateState>() == 64);
const _: () = assert!(size_of::<PictureFeedState>() == 128);
const _: () = assert!(size_of::<AudioDiagState>() == 64);
const _: () = assert!(size_of::<DiagSubsystemState>() == 256);
const _: () = assert!(size_of::<ThreadSlot>() == 128);
const _: () = assert!(align_of::<ThreadSlot>() == 64);
const _: () = assert!(size_of::<FlightEntry>() == 96);
const _: () = assert!(size_of::<CrashBreadcrumb>() == 7680);
const _: () = assert!(size_of::<DiagSharedPage>() == DIAG_PAGE_SIZE);
const _: () = assert!(align_of::<DiagSharedPage>() == 64);
const _: () = assert!(offset_of!(DiagSharedPage, header) == 0x0000);
const _: () = assert!(offset_of!(DiagSharedPage, subsystems) == 0x0100);
const _: () = assert!(offset_of!(DiagSharedPage, threads) == 0x0200);
const _: () = assert!(offset_of!(DiagSharedPage, flight) == 0x2200);
const _: () = assert!(offset_of!(DiagSharedPage, crash) == 0xE200);

const fn zero_bytes<const N: usize>() -> [AtomicU8; N] {
    [const { AtomicU8::new(0) }; N]
}

const fn zero_slot() -> ThreadSlot {
    ThreadSlot {
        state: AtomicU32::new(slot_state::FREE),
        generation: AtomicU32::new(0),
        os_tid: AtomicU64::new(0),
        crystal_tid: AtomicU64::new(0),
        role: AtomicU32::new(0),
        phase: AtomicU32::new(0),
        heartbeat_ns: AtomicU64::new(0),
        phase_since_ns: AtomicU64::new(0),
        phase_arg: AtomicU64::new(0),
        transitions: AtomicU64::new(0),
        name: zero_bytes(),
        name_len: AtomicU32::new(0),
        _pad: zero_bytes(),
    }
}

const fn zero_flight() -> FlightEntry {
    FlightEntry {
        seq: AtomicU64::new(0),
        mono_ns: AtomicU64::new(0),
        os_tid: AtomicU32::new(0),
        subsystem: AtomicU8::new(0),
        level: AtomicU8::new(0),
        kind: AtomicU16::new(0),
        arg_a: AtomicU64::new(0),
        arg_b: AtomicU64::new(0),
        msg: zero_bytes(),
    }
}

pub(super) const fn zero_page() -> DiagSharedPage {
    DiagSharedPage {
        header: DiagHeader {
            magic: zero_bytes(),
            version: AtomicU32::new(0),
            pid: AtomicU32::new(0),
            start_unix_ms: AtomicU64::new(0),
            start_mono_ns: AtomicU64::new(0),
            watchdog_beat_ns: AtomicU64::new(0),
            stall_seq: AtomicU32::new(0),
            panic_state: AtomicU32::new(0),
            shown_screen: AtomicU32::new(0),
            prev_screen: AtomicU32::new(0),
            window_flags: AtomicU32::new(0),
            _pad0: AtomicU32::new(0),
            flight_write_idx: AtomicU64::new(0),
            build_tag: zero_bytes(),
            _reserved: zero_bytes(),
        },
        subsystems: DiagSubsystemState {
            crystal_gate: CrystalGateState {
                session_id: AtomicU32::new(0),
                pending_waiters: AtomicU32::new(0),
                run_flags: AtomicU32::new(0),
                _pad: AtomicU32::new(0),
                frame_tid: AtomicU64::new(0),
                in_frame_tid: AtomicU64::new(0),
                owner_tid: AtomicU64::new(0),
                total_frames: AtomicU64::new(0),
                last_frame_ns: AtomicU64::new(0),
                max_gate_wait_ns: AtomicU64::new(0),
            },
            picture_feed: PictureFeedState {
                swaps: AtomicU64::new(0),
                handed: AtomicU64::new(0),
                shown: AtomicU64::new(0),
                dropped: AtomicU64::new(0),
                repeated: AtomicU64::new(0),
                last_swap_ns: AtomicU64::new(0),
                drawing_tid: AtomicU64::new(0),
                waiting_taken_target: AtomicU64::new(0),
                builder_phase: AtomicU32::new(0),
                _pad: zero_bytes(),
            },
            audio: AudioDiagState {
                sample_rate: AtomicU32::new(0),
                device_open: AtomicU32::new(0),
                queued_frames: AtomicU64::new(0),
                target_frames: AtomicU64::new(0),
                submitted_frames: AtomicU64::new(0),
                _pad: zero_bytes(),
            },
        },
        threads: [const { zero_slot() }; THREAD_SLOT_COUNT],
        flight: [const { zero_flight() }; FLIGHT_RING_COUNT],
        crash: CrashBreadcrumb {
            seq: AtomicU32::new(0),
            signal: AtomicU32::new(0),
            os_tid: AtomicU64::new(0),
            mono_ns: AtomicU64::new(0),
            len: AtomicU32::new(0),
            _pad: AtomicU32::new(0),
            text: zero_bytes(),
        },
    }
}
