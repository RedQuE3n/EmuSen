//! Lock-free 64 KiB MAP_SHARED stack diagnostics, 512-entry seqlock flight recorder, and 3-layer watchdog.

use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::mem::{align_of, offset_of, size_of};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU16, AtomicU32, AtomicU64, AtomicU8, Ordering, fence};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const DIAG_MAGIC: [u8; 8] = *b"EMUDIAG1";
pub const DIAG_VERSION: u32 = 1;
pub const DIAG_PAGE_SIZE: usize = 65_536;
pub const THREAD_SLOT_COUNT: usize = 64;
pub const FLIGHT_RING_COUNT: usize = 512;
pub const FLIGHT_RING_MASK: usize = FLIGHT_RING_COUNT - 1;
pub const MAX_RETAINED_FILES: usize = 16;
pub const DEFAULT_STALL_THRESHOLD_MS: u64 = 2_000;
pub const WATCHDOG_TICK_MS: i32 = 250;

pub const DIAG_INIT_DEFAULT: u32 = 0;
pub const DIAG_INIT_NO_WATCHDOG: u32 = 1 << 8;
pub const DIAG_INIT_NO_SIGNALS: u32 = 1 << 9;

pub const DIAG_SERVICE: &str = "emusen.diag";
pub const DIAG_SERVICE_MAJOR: u32 = 1;
pub const DIAG_SERVICE_MINOR: u32 = 0;

/// C ABI service table exposed to DianaSh modules as `emusen.diag` v1.0.
#[repr(C)]
pub struct DiagServiceV1 {
    pub size: u32,
    pub snapshot: unsafe extern "C" fn(flags: u32, out: *mut u8, len: usize) -> i64,
    pub dump_file: unsafe extern "C" fn(path: *const u8, path_len: usize, out: *mut u8, len: usize) -> i64,
    pub selftest: unsafe extern "C" fn(out: *mut u8, len: usize) -> i64,
}

pub mod window_flags {
    pub const ACTIVE: u32 = 1 << 0;
    pub const FULLSCREEN: u32 = 1 << 1;
    pub const BIG_SCREEN: u32 = 1 << 2;
    pub const BACKGROUND: u32 = 1 << 3;
    pub const SPLASH: u32 = 1 << 4;
    pub const DEBUG_OPEN: u32 = 1 << 5;
}

pub mod run_flags {
    pub const PAUSED: u32 = 1 << 0;
    pub const HALTED: u32 = 1 << 1;
    pub const RUN_REQ: u32 = 1 << 2;
    pub const CLOSED: u32 = 1 << 3;
}

pub mod slot_state {
    pub const FREE: u32 = 0;
    pub const ACTIVE: u32 = 1;
    pub const DEAD: u32 = 2;
}

pub mod builder_phase {
    pub const IDLE: u32 = 0;
    pub const QUEUED: u32 = 1;
    pub const BUILDING: u32 = 2;
    pub const READY: u32 = 3;

    pub fn name(value: u32) -> &'static str {
        match value {
            IDLE => "IDLE",
            QUEUED => "QUEUED",
            BUILDING => "BUILDING",
            READY => "READY",
            _ => "UNKNOWN",
        }
    }
}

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

const fn zero_page() -> DiagSharedPage {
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

static FALLBACK_PAGE: DiagSharedPage = zero_page();
static ACTIVE_PAGE_PTR: AtomicPtr<DiagSharedPage> = AtomicPtr::new(std::ptr::null_mut());
static PAGE_INIT: OnceLock<PageStorage> = OnceLock::new();
static WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);
static SIGNALS_INSTALLED: Once = Once::new();
static PANIC_HOOK_INSTALLED: Once = Once::new();
static PANIC_HOOK_LOCK: Mutex<()> = Mutex::new(());
static PIPE_RD: AtomicI32 = AtomicI32::new(-1);
static PIPE_WR: AtomicI32 = AtomicI32::new(-1);
static DUMP_SEQ: AtomicU64 = AtomicU64::new(0);
static STALL_THRESHOLD_MS: AtomicU64 = AtomicU64::new(DEFAULT_STALL_THRESHOLD_MS);
static LAST_DUMP_PATH: Mutex<Option<String>> = Mutex::new(None);

#[cfg(target_os = "linux")]
const FATAL_SIGNALS: [libc::c_int; 5] = [libc::SIGABRT, libc::SIGSEGV, libc::SIGBUS, libc::SIGFPE, libc::SIGILL];
#[cfg(target_os = "linux")]
static mut OLD_FATAL_ACTIONS: [libc::sigaction; 5] = unsafe { std::mem::zeroed() };

struct PageStorage {
    ptr: *const DiagSharedPage,
    live_path: Option<PathBuf>,
    mapped: bool,
}

unsafe impl Send for PageStorage {}
unsafe impl Sync for PageStorage {}

thread_local! {
    static CURRENT_TOKEN: Cell<u64> = const { Cell::new(0) };
    static IN_PANIC_BREADCRUMB: Cell<bool> = const { Cell::new(false) };
}

/// System-wide CLOCK_MONOTONIC nanoseconds, shared across processes on the same host.
pub fn mono_now_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) } == 0 {
            return (ts.tv_sec as u64).saturating_mul(1_000_000_000).saturating_add(ts.tv_nsec as u64);
        }
    }
    static EPOCH: OnceLock<std::time::Instant> = OnceLock::new();
    EPOCH.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64
}

/// Current UNIX epoch time in milliseconds.
pub fn unix_now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Current OS thread ID (`gettid` on Linux).
pub fn current_os_tid() -> u64 {
    #[cfg(target_os = "linux")]
    {
        let tid = unsafe { libc::syscall(libc::SYS_gettid) };
        if tid > 0 {
            return tid as u64;
        }
    }
    0
}

/// Directory holding live/crashed `.ebdf` files and atomic `.json` dumps.
pub fn diag_dir() -> PathBuf {
    if let Some(custom) = std::env::var_os("EMUSEN_DIAG_DIR") {
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
    }
    dirs::cache_dir()
        .unwrap_or_else(|| crate::tree::user_home().join(".cache"))
        .join("emusen")
        .join("diag")
}

fn write_atomic_bytes<const N: usize>(dst: &[AtomicU8; N], src: &[u8]) -> usize {
    let n = src.len().min(N);
    for (i, b) in src[..n].iter().enumerate() {
        dst[i].store(*b, Ordering::Relaxed);
    }
    for slot in &dst[n..] {
        slot.store(0, Ordering::Relaxed);
    }
    n
}

fn read_atomic_str<const N: usize>(src: &[AtomicU8; N], max_len: Option<usize>) -> String {
    let limit = max_len.unwrap_or(N).min(N);
    let mut buf = Vec::with_capacity(limit);
    for atom in &src[..limit] {
        let b = atom.load(Ordering::Relaxed);
        if b == 0 {
            break;
        }
        buf.push(b);
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn encode_token(slot_idx: usize, generation: u32) -> u64 {
    ((u64::from(generation)) << 16) | ((slot_idx as u64) + 1)
}

fn decode_token(token: u64) -> Option<(usize, u32)> {
    let low = (token & 0xFFFF) as usize;
    if low == 0 || low > THREAD_SLOT_COUNT {
        return None;
    }
    Some((low - 1, (token >> 16) as u32))
}

fn init_page_fields(page: &DiagSharedPage) {
    let pid = std::process::id();
    let unix_ms = unix_now_ms();
    let mono_ns = mono_now_ns();
    page.header.version.store(DIAG_VERSION, Ordering::Relaxed);
    page.header.pid.store(pid, Ordering::Relaxed);
    page.header.start_unix_ms.store(unix_ms, Ordering::Relaxed);
    page.header.start_mono_ns.store(mono_ns, Ordering::Relaxed);
    page.header.watchdog_beat_ns.store(mono_ns, Ordering::Relaxed);
    let tag = format!("emusen-platform-{}", env!("CARGO_PKG_VERSION"));
    write_atomic_bytes(&page.header.build_tag, tag.as_bytes());
    fence(Ordering::Release);
    write_atomic_bytes(&page.header.magic, &DIAG_MAGIC);
}

fn process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        if Path::new(&format!("/proc/{pid}")).exists() {
            return true;
        }
        let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
        rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
    #[cfg(not(target_os = "linux"))]
    {
        pid == std::process::id()
    }
}

fn parse_pid_from_name(name: &str, prefix: &str, suffix: &str) -> Option<u32> {
    name.strip_prefix(prefix)?.strip_suffix(suffix)?.parse::<u32>().ok()
}

/// Preserves stale `live-<dead_pid>.ebdf` runs as `crashed-<pid>.ebdf` and prunes to `MAX_RETAINED_FILES`.
pub fn rotate_and_prune_dir(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let my_pid = std::process::id();
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(name) = fname.to_str() else { continue };
        if let Some(pid) = parse_pid_from_name(name, "live-", ".ebdf") {
            if pid != my_pid && !process_alive(pid) {
                let dst = dir.join(format!("crashed-{pid}.ebdf"));
                let _ = fs::rename(entry.path(), dst);
            }
        }
    }
    prune_matching(dir, "crashed-", ".ebdf", MAX_RETAINED_FILES);
    prune_matching(dir, "stall-", ".json", MAX_RETAINED_FILES);
}

fn prune_matching(dir: &Path, prefix: &str, suffix: &str, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut files: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let s = name.to_str()?;
            if !s.starts_with(prefix) || !s.ends_with(suffix) {
                return None;
            }
            let mtime = e.metadata().ok()?.modified().unwrap_or(UNIX_EPOCH);
            Some((mtime, e.path()))
        })
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in files.into_iter().skip(keep) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(target_os = "linux")]
fn map_shared_page(path: &Path) -> Option<*mut DiagSharedPage> {
    use std::os::unix::io::AsRawFd;
    let file = OpenOptions::new().create(true).read(true).write(true).truncate(true).open(path).ok()?;
    let fd = file.as_raw_fd();
    if unsafe { libc::ftruncate(fd, DIAG_PAGE_SIZE as libc::off_t) } != 0 {
        return None;
    }
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            DIAG_PAGE_SIZE,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        )
    };
    if ptr == libc::MAP_FAILED || ptr.is_null() {
        return None;
    }
    unsafe { std::ptr::write_bytes(ptr as *mut u8, 0, DIAG_PAGE_SIZE) };
    Some(ptr as *mut DiagSharedPage)
}

#[cfg(not(target_os = "linux"))]
fn map_shared_page(_path: &Path) -> Option<*mut DiagSharedPage> {
    None
}

fn ensure_page() -> &'static DiagSharedPage {
    let storage = PAGE_INIT.get_or_init(|| {
        let dir = diag_dir();
        let _ = fs::create_dir_all(&dir);
        rotate_and_prune_dir(&dir);
        let live_path = dir.join(format!("live-{}.ebdf", std::process::id()));
        if let Some(mapped) = map_shared_page(&live_path) {
            let page = unsafe { &*mapped };
            init_page_fields(page);
            ACTIVE_PAGE_PTR.store(mapped, Ordering::Release);
            PageStorage { ptr: mapped, live_path: Some(live_path), mapped: true }
        } else {
            let ptr = &FALLBACK_PAGE as *const DiagSharedPage as *mut DiagSharedPage;
            init_page_fields(&FALLBACK_PAGE);
            ACTIVE_PAGE_PTR.store(ptr, Ordering::Release);
            PageStorage { ptr, live_path: None, mapped: false }
        }
    });
    unsafe { &*storage.ptr }
}

/// Active `DiagSharedPage` reference for lock-free probes.
pub fn page() -> &'static DiagSharedPage {
    ensure_page()
}

/// Path to the live MAP_SHARED `.ebdf` file if mapped, or `None` when using the BSS fallback.
pub fn live_ebdf_path() -> Option<PathBuf> {
    let _ = ensure_page();
    PAGE_INIT.get().and_then(|s| s.live_path.clone())
}

/// Whether the process diagnostics page is backed by a `MAP_SHARED` file.
pub fn is_file_mapped() -> bool {
    let _ = ensure_page();
    PAGE_INIT.get().is_some_and(|s| s.mapped)
}

/// Initializes diagnostics page, optional watchdog thread, and signal/panic handlers.
pub fn init(flags: u32) -> i32 {
    let _ = ensure_page();
    if flags & DIAG_INIT_NO_SIGNALS == 0 {
        install_signal_handlers();
        install_panic_breadcrumb_hook();
    }
    if flags & DIAG_INIT_NO_WATCHDOG == 0 {
        start_watchdog();
    }
    0
}

/// Updates stall threshold in milliseconds (primarily for tests).
pub fn set_stall_threshold_ms(ms: u64) {
    STALL_THRESHOLD_MS.store(ms.max(50), Ordering::Relaxed);
}

pub fn stall_threshold_ms() -> u64 {
    STALL_THRESHOLD_MS.load(Ordering::Relaxed)
}

fn ensure_self_pipe() -> Option<(i32, i32)> {
    #[cfg(target_os = "linux")]
    {
        let rd = PIPE_RD.load(Ordering::Acquire);
        let wr = PIPE_WR.load(Ordering::Acquire);
        if rd >= 0 && wr >= 0 {
            return Some((rd, wr));
        }
        let mut fds = [-1i32; 2];
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } != 0 {
            return None;
        }
        if PIPE_RD.compare_exchange(-1, fds[0], Ordering::AcqRel, Ordering::Acquire).is_ok() {
            PIPE_WR.store(fds[1], Ordering::Release);
            Some((fds[0], fds[1]))
        } else {
            unsafe {
                libc::close(fds[0]);
                libc::close(fds[1]);
            }
            Some((PIPE_RD.load(Ordering::Acquire), PIPE_WR.load(Ordering::Acquire)))
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

#[cfg(target_os = "linux")]
struct ErrnoGuard(libc::c_int);

#[cfg(target_os = "linux")]
impl ErrnoGuard {
    #[inline(always)]
    unsafe fn save() -> Self {
        Self(unsafe { *libc::__errno_location() })
    }
}

#[cfg(target_os = "linux")]
impl Drop for ErrnoGuard {
    #[inline(always)]
    fn drop(&mut self) {
        unsafe { *libc::__errno_location() = self.0 };
    }
}

#[cfg(target_os = "linux")]
extern "C" fn handle_sigusr1(_sig: libc::c_int) {
    let _errno = unsafe { ErrnoGuard::save() };
    let fd = PIPE_WR.load(Ordering::Relaxed);
    if fd >= 0 {
        let byte: u8 = b'U';
        let _ = unsafe { libc::write(fd, (&byte as *const u8).cast::<c_void>(), 1) };
    }
}

#[cfg(target_os = "linux")]
fn write_u64_ascii(dst: &mut [u8], pos: &mut usize, mut val: u64) {
    let mut tmp = [0u8; 20];
    let mut n = 0usize;
    if val == 0 {
        tmp[0] = b'0';
        n = 1;
    } else {
        while val > 0 {
            tmp[n] = b'0' + (val % 10) as u8;
            val /= 10;
            n += 1;
        }
    }
    while n > 0 && *pos < dst.len() {
        n -= 1;
        dst[*pos] = tmp[n];
        *pos += 1;
    }
}

#[cfg(target_os = "linux")]
fn write_str_ascii(dst: &mut [u8], pos: &mut usize, s: &[u8]) {
    for &b in s {
        if *pos >= dst.len() {
            break;
        }
        dst[*pos] = b;
        *pos += 1;
    }
}

/// Writes a crash breadcrumb directly into the active shared page with zero heap allocation.
pub fn write_crash_breadcrumb_raw(signal: u32, text: &[u8]) {
    let ptr = ACTIVE_PAGE_PTR.load(Ordering::Acquire);
    if ptr.is_null() {
        return;
    }
    let page = unsafe { &*ptr };
    let tid = current_os_tid();
    let now = mono_now_ns();
    page.header.panic_state.store(if signal == 0 { 1 } else { 2 }, Ordering::Relaxed);
    page.crash.signal.store(signal, Ordering::Relaxed);
    page.crash.os_tid.store(tid, Ordering::Relaxed);
    page.crash.mono_ns.store(now, Ordering::Relaxed);
    let written = write_atomic_bytes(&page.crash.text, text);
    page.crash.len.store(written as u32, Ordering::Relaxed);
    page.crash.seq.fetch_add(1, Ordering::Release);
}

#[cfg(target_os = "linux")]
extern "C" fn handle_fatal_signal(sig: libc::c_int, info: *mut libc::siginfo_t, uctx: *mut c_void) {
    let saved_errno = unsafe { ErrnoGuard::save() };
    let ptr = ACTIVE_PAGE_PTR.load(Ordering::Acquire);
    if !ptr.is_null() {
        let page = unsafe { &*ptr };
        let mut buf = [0u8; 256];
        let mut pos = 0usize;
        write_str_ascii(&mut buf, &mut pos, b"fatal_signal=");
        write_u64_ascii(&mut buf, &mut pos, sig.max(0) as u64);
        write_str_ascii(&mut buf, &mut pos, b" tid=");
        write_u64_ascii(&mut buf, &mut pos, current_os_tid());
        write_str_ascii(&mut buf, &mut pos, b" screen=");
        write_u64_ascii(&mut buf, &mut pos, u64::from(page.header.shown_screen.load(Ordering::Relaxed)));
        write_str_ascii(&mut buf, &mut pos, b" gate_owner=");
        write_u64_ascii(&mut buf, &mut pos, page.subsystems.crystal_gate.owner_tid.load(Ordering::Relaxed));
        write_str_ascii(&mut buf, &mut pos, b" gate_pending=");
        write_u64_ascii(&mut buf, &mut pos, u64::from(page.subsystems.crystal_gate.pending_waiters.load(Ordering::Relaxed)));
        write_crash_breadcrumb_raw(sig.max(0) as u32, &buf[..pos]);
    }
    drop(saved_errno);
    if let Some(idx) = FATAL_SIGNALS.iter().position(|&s| s == sig) {
        let old = unsafe { OLD_FATAL_ACTIONS[idx] };
        let handler = old.sa_sigaction;
        if handler != 0 && handler != libc::SIG_DFL && handler != libc::SIG_IGN {
            if (old.sa_flags & libc::SA_SIGINFO) != 0 {
                let f: extern "C" fn(libc::c_int, *mut libc::siginfo_t, *mut c_void) = unsafe { std::mem::transmute(handler) };
                f(sig, info, uctx);
                return;
            }
            let f: extern "C" fn(libc::c_int) = unsafe { std::mem::transmute(handler) };
            f(sig);
            return;
        }
    }
    unsafe {
        let mut dfl: libc::sigaction = std::mem::zeroed();
        dfl.sa_sigaction = libc::SIG_DFL;
        libc::sigemptyset(&mut dfl.sa_mask);
        libc::sigaction(sig, &dfl, std::ptr::null_mut());
        libc::raise(sig);
    }
}

fn install_signal_handlers() {
    SIGNALS_INSTALLED.call_once(|| {
        #[cfg(target_os = "linux")]
        {
            let _ = ensure_self_pipe();
            unsafe {
                let mut sa: libc::sigaction = std::mem::zeroed();
                sa.sa_sigaction = handle_sigusr1 as *const () as usize;
                sa.sa_flags = libc::SA_RESTART | libc::SA_ONSTACK;
                libc::sigemptyset(&mut sa.sa_mask);
                libc::sigaction(libc::SIGUSR1, &sa, std::ptr::null_mut());

                let mut fatal: libc::sigaction = std::mem::zeroed();
                fatal.sa_sigaction = handle_fatal_signal as *const () as usize;
                fatal.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK | libc::SA_RESETHAND | libc::SA_NODEFER;
                libc::sigemptyset(&mut fatal.sa_mask);
                for (idx, &sig) in FATAL_SIGNALS.iter().enumerate() {
                    let old_ptr = std::ptr::addr_of_mut!(OLD_FATAL_ACTIONS[idx]);
                    libc::sigaction(sig, &fatal, old_ptr);
                }
            }
        }
    });
}

fn panic_summary(info: &std::panic::PanicHookInfo<'_>) -> String {
    if let Some(s) = info.payload().downcast_ref::<&str>() {
        return (*s).to_owned();
    }
    if let Some(s) = info.payload().downcast_ref::<String>() {
        return s.clone();
    }
    format!("{info}")
}

fn chain_panic_breadcrumb_hook() {
    let _lock = PANIC_HOOK_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let already = IN_PANIC_BREADCRUMB.with(|f| f.replace(true));
        if !already {
            let msg = format!("panic: {info}");
            let brief = panic_summary(info);
            write_crash_breadcrumb_raw(0, msg.as_bytes());
            record(Subsystem::General, Level::Fatal, EventKind::Panic, current_os_tid(), 0, brief.as_bytes());
        }
        prev(info);
        if !already {
            IN_PANIC_BREADCRUMB.with(|f| f.set(false));
        }
    }));
}

/// Chains a panic breadcrumb writer onto the currently installed panic hook once.
pub fn install_panic_breadcrumb_hook() {
    PANIC_HOOK_INSTALLED.call_once(chain_panic_breadcrumb_hook);
}

/// Re-chains the panic breadcrumb hook after another subsystem calls `std::panic::set_hook`.
pub fn reinstall_panic_breadcrumb_hook() {
    chain_panic_breadcrumb_hook();
}

/// Triggers an asynchronous watchdog dump via the self-pipe.
pub fn notify_watchdog_dump() -> bool {
    #[cfg(target_os = "linux")]
    {
        let fd = PIPE_WR.load(Ordering::Acquire);
        if fd >= 0 {
            let byte: u8 = b'D';
            return unsafe { libc::write(fd, (&byte as *const u8).cast::<c_void>(), 1) } == 1;
        }
    }
    false
}

/// Starts the independent `emusen-diag-wd` watchdog thread once per process.
pub fn start_watchdog() {
    let _ = ensure_page();
    let _ = ensure_self_pipe();
    if WATCHDOG_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new().name("emusen-diag-wd".into()).spawn(|| {
        let _guard = ThreadGuard::register("emusen-diag-wd", ThreadRole::Watchdog);
        watchdog_loop();
    });
    if spawned.is_err() {
        WATCHDOG_STARTED.store(false, Ordering::Release);
    }
}

fn watchdog_loop() {
    let page = ensure_page();
    let mut was_stalled = false;
    let mut last_stall_dump_ns = 0u64;
    loop {
        let mut requested_signal = false;
        let mut requested_manual = false;
        #[cfg(target_os = "linux")]
        {
            let rd = PIPE_RD.load(Ordering::Acquire);
            if rd >= 0 {
                let mut pfd = libc::pollfd { fd: rd, events: libc::POLLIN, revents: 0 };
                let rc = unsafe { libc::poll(&mut pfd, 1, WATCHDOG_TICK_MS) };
                if rc > 0 && (pfd.revents & libc::POLLIN) != 0 {
                    let mut buf = [0u8; 64];
                    loop {
                        let n = unsafe { libc::read(rd, buf.as_mut_ptr().cast::<c_void>(), buf.len()) };
                        if n <= 0 {
                            break;
                        }
                        for &b in &buf[..n as usize] {
                            if b == b'U' {
                                requested_signal = true;
                            } else if b == b'D' {
                                requested_manual = true;
                            }
                        }
                    }
                }
            } else {
                std::thread::sleep(Duration::from_millis(WATCHDOG_TICK_MS as u64));
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            std::thread::sleep(Duration::from_millis(WATCHDOG_TICK_MS as u64));
        }

        let now = mono_now_ns();
        page.header.watchdog_beat_ns.store(now, Ordering::Relaxed);
        touch_current_heartbeat(now);

        if requested_signal || requested_manual {
            let kind = if requested_signal { EventKind::SignalReceived } else { EventKind::DumpWritten };
            let tag = if requested_signal { b"SIGUSR1 dump".as_slice() } else { b"watchdog dump".as_slice() };
            record(Subsystem::Watchdog, Level::Info, kind, now, 0, tag);
            let snap = snapshot_current(0);
            let _ = write_latest_json(&snap);
            DUMP_SEQ.fetch_add(1, Ordering::Release);
        }

        let threshold = stall_threshold_ms();
        let stalls = detect_stalls(page, now, threshold);
        if !stalls.is_empty() {
            let cooldown_ns = 10_000_000_000u64;
            if !was_stalled || now.saturating_sub(last_stall_dump_ns) >= cooldown_ns {
                was_stalled = true;
                last_stall_dump_ns = now;
                let seq = page.header.stall_seq.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
                let first = &stalls[0];
                record(
                    Subsystem::Watchdog,
                    Level::Warn,
                    EventKind::StallDetected,
                    first.os_tid,
                    first.duration_ms,
                    first.detail.as_bytes(),
                );
                let snap = snapshot_current(0);
                let _ = write_stall_and_latest(&snap, seq);
                DUMP_SEQ.fetch_add(1, Ordering::Release);
            }
        } else if was_stalled {
            was_stalled = false;
            record(Subsystem::Watchdog, Level::Info, EventKind::StallRecovered, now, 0, b"stall cleared");
        }
    }
}

/// Registers the calling thread in a lock-free `ThreadSlot` and returns a positive slot token.
pub fn register_thread(name: &str, role: ThreadRole) -> u64 {
    let page = ensure_page();
    let tid = current_os_tid();
    let now = mono_now_ns();
    for (idx, slot) in page.threads.iter().enumerate() {
        if slot.state.compare_exchange(slot_state::FREE, slot_state::DEAD, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            let generation = slot.generation.fetch_add(1, Ordering::AcqRel).wrapping_add(1).max(1);
            slot.os_tid.store(tid, Ordering::Relaxed);
            slot.crystal_tid.store(0, Ordering::Relaxed);
            slot.role.store(role as u32, Ordering::Relaxed);
            slot.phase.store(ThreadPhase::Running as u32, Ordering::Relaxed);
            slot.heartbeat_ns.store(now, Ordering::Relaxed);
            slot.phase_since_ns.store(now, Ordering::Relaxed);
            slot.phase_arg.store(0, Ordering::Relaxed);
            slot.transitions.store(1, Ordering::Relaxed);
            let nlen = write_atomic_bytes(&slot.name, name.as_bytes());
            slot.name_len.store(nlen as u32, Ordering::Relaxed);
            slot.state.store(slot_state::ACTIVE, Ordering::Release);
            let token = encode_token(idx, generation);
            CURRENT_TOKEN.with(|c| c.set(token));
            record(Subsystem::Thread, Level::Info, EventKind::ThreadSpawn, tid, role as u64, name.as_bytes());
            return token;
        }
    }
    0
}

/// Ensures the calling thread has a `ThreadSlot`, lazily registering passive/OS threads.
pub fn ensure_current_thread() -> u64 {
    let existing = CURRENT_TOKEN.with(Cell::get);
    if existing != 0 && is_token_active(existing) {
        return existing;
    }
    let name = std::thread::current()
        .name()
        .map(str::to_owned)
        .or_else(|| read_self_comm(current_os_tid()))
        .unwrap_or_else(|| format!("tid-{}", current_os_tid()));
    register_thread(&name, ThreadRole::Unknown)
}

fn is_token_active(token: u64) -> bool {
    let Some((idx, generation)) = decode_token(token) else { return false };
    let slot = &ensure_page().threads[idx];
    slot.state.load(Ordering::Acquire) == slot_state::ACTIVE && slot.generation.load(Ordering::Acquire) == generation
}

fn write_slot_phase(slot: &ThreadSlot, phase: ThreadPhase, arg: u64) {
    let now = mono_now_ns();
    slot.phase.store(ThreadPhase::Running as u32, Ordering::Relaxed);
    fence(Ordering::Release);
    slot.phase_arg.store(arg, Ordering::Relaxed);
    slot.phase_since_ns.store(now, Ordering::Relaxed);
    slot.heartbeat_ns.store(now, Ordering::Relaxed);
    slot.transitions.fetch_add(1, Ordering::Relaxed);
    slot.phase.store(phase as u32, Ordering::Release);
}

/// Updates a registered thread slot's phase, arg, and heartbeat atomically.
pub fn set_thread_phase(token: u64, phase: ThreadPhase, arg: u64) -> bool {
    let Some((idx, generation)) = decode_token(token) else { return false };
    let slot = &ensure_page().threads[idx];
    if slot.state.load(Ordering::Acquire) != slot_state::ACTIVE || slot.generation.load(Ordering::Acquire) != generation {
        return false;
    }
    write_slot_phase(slot, phase, arg);
    true
}

/// Updates a registered thread slot's heartbeat without altering its phase.
pub fn touch_current_heartbeat(now_ns: u64) {
    let token = CURRENT_TOKEN.with(Cell::get);
    let Some((idx, generation)) = decode_token(token) else { return };
    let slot = &ensure_page().threads[idx];
    if slot.state.load(Ordering::Acquire) == slot_state::ACTIVE && slot.generation.load(Ordering::Acquire) == generation {
        slot.heartbeat_ns.store(now_ns, Ordering::Relaxed);
    }
}

/// Associates a Crystal thread id with the calling thread's slot.
pub fn set_current_crystal_tid(crystal_tid: u64) {
    let token = ensure_current_thread();
    let Some((idx, generation)) = decode_token(token) else { return };
    let slot = &ensure_page().threads[idx];
    if slot.state.load(Ordering::Acquire) == slot_state::ACTIVE && slot.generation.load(Ordering::Acquire) == generation {
        slot.crystal_tid.store(crystal_tid, Ordering::Relaxed);
    }
}

/// Sets the calling thread's phase and returns the previous phase for RAII restoration.
pub fn set_current_phase(phase: ThreadPhase, arg: u64) -> Option<(u64, ThreadPhase, u64)> {
    let token = ensure_current_thread();
    let (idx, generation) = decode_token(token)?;
    let slot = &ensure_page().threads[idx];
    if slot.state.load(Ordering::Acquire) != slot_state::ACTIVE || slot.generation.load(Ordering::Acquire) != generation {
        return None;
    }
    let prev_phase = ThreadPhase::from_u32(slot.phase.load(Ordering::Relaxed)).unwrap_or(ThreadPhase::Running);
    let prev_arg = slot.phase_arg.load(Ordering::Relaxed);
    write_slot_phase(slot, phase, arg);
    Some((token, prev_phase, prev_arg))
}

/// Unregisters a thread slot and logs `ThreadExit` into the flight recorder.
pub fn unregister_thread(token: u64) -> bool {
    let Some((idx, generation)) = decode_token(token) else { return false };
    let slot = &ensure_page().threads[idx];
    if slot.generation.load(Ordering::Acquire) != generation {
        return false;
    }
    if slot.state.compare_exchange(slot_state::ACTIVE, slot_state::DEAD, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return false;
    }
    let tid = slot.os_tid.load(Ordering::Relaxed);
    let role = slot.role.load(Ordering::Relaxed);
    let nlen = slot.name_len.load(Ordering::Relaxed) as usize;
    let name = read_atomic_str(&slot.name, Some(nlen));
    record(Subsystem::Thread, Level::Info, EventKind::ThreadExit, tid, u64::from(role), name.as_bytes());
    slot.state.store(slot_state::FREE, Ordering::Release);
    CURRENT_TOKEN.with(|c| {
        if c.get() == token {
            c.set(0);
        }
    });
    true
}

/// RAII thread registration guard that marks the slot `FREE` on normal return or unwind.
pub struct ThreadGuard {
    token: u64,
}

impl ThreadGuard {
    pub fn register(name: &str, role: ThreadRole) -> Self {
        Self { token: register_thread(name, role) }
    }

    pub fn token(&self) -> u64 {
        self.token
    }

    pub fn set_phase(&self, phase: ThreadPhase, arg: u64) {
        let _ = set_thread_phase(self.token, phase, arg);
    }
}

impl Drop for ThreadGuard {
    fn drop(&mut self) {
        if self.token != 0 {
            let _ = unregister_thread(self.token);
        }
    }
}

/// RAII phase scope guard restoring the calling thread's prior phase on drop.
pub struct PhaseGuard {
    prev: Option<(u64, ThreadPhase, u64)>,
}

impl Drop for PhaseGuard {
    fn drop(&mut self) {
        if let Some((token, phase, arg)) = self.prev {
            let _ = set_thread_phase(token, phase, arg);
        }
    }
}

/// Enters `phase` on the calling thread and restores the previous phase when dropped.
pub fn phase_guard(phase: ThreadPhase, arg: u64) -> PhaseGuard {
    PhaseGuard { prev: set_current_phase(phase, arg) }
}

/// Truncates `name` to a valid UTF-8 Linux OS `comm` of at most 15 bytes.
pub fn os_comm_name(name: &str) -> String {
    if name.len() <= 15 {
        return name.to_owned();
    }
    let mut end = 15;
    while end > 0 && !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_owned()
}

/// Spawns a thread with OS `comm` (`<= 15 B`) and full `ThreadSlot` name protected by `ThreadGuard`.
pub fn spawn_named<F, T>(name: impl Into<String>, role: ThreadRole, f: F) -> std::thread::JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let full = name.into();
    let comm = os_comm_name(&full);
    spawn_comm(comm, full, role, f)
}

/// Spawns a thread with explicit `<= 15 B` OS `comm` and full `ThreadSlot` name.
pub fn spawn_comm<F, T>(comm: impl AsRef<str>, full_name: impl Into<String>, role: ThreadRole, f: F) -> std::thread::JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    try_spawn_comm(comm, full_name, role, f).expect("failed to spawn thread")
}

/// Fallible variant of `spawn_comm` returning `io::Result`.
pub fn try_spawn_comm<F, T>(comm: impl AsRef<str>, full_name: impl Into<String>, role: ThreadRole, f: F) -> std::io::Result<std::thread::JoinHandle<T>>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let comm = os_comm_name(comm.as_ref());
    let full = full_name.into();
    std::thread::Builder::new().name(comm).spawn(move || {
        let _guard = ThreadGuard::register(&full, role);
        f()
    })
}

/// Spawns a scoped thread with OS `comm` (`<= 15 B`) and `ThreadGuard`.
pub fn spawn_scoped_named<'scope, 'env, F, T>(
    scope: &'scope std::thread::Scope<'scope, 'env>,
    comm: impl AsRef<str>,
    full_name: impl Into<String>,
    role: ThreadRole,
    f: F,
) -> std::io::Result<std::thread::ScopedJoinHandle<'scope, T>>
where
    F: FnOnce() -> T + Send + 'scope,
    T: Send + 'scope,
{
    let comm = os_comm_name(comm.as_ref());
    let full = full_name.into();
    std::thread::Builder::new().name(comm).spawn_scoped(scope, move || {
        let _guard = ThreadGuard::register(&full, role);
        f()
    })
}

/// Appends one event to the wait-free 512-entry Vyukov seqlock flight recorder.
pub fn record(subsystem: Subsystem, level: Level, kind: EventKind, arg_a: u64, arg_b: u64, msg: &[u8]) {
    let page = ensure_page();
    record_into(page, subsystem as u8, level as u8, kind as u16, arg_a, arg_b, msg);
}

/// Raw numeric event append used by the C ABI.
pub fn record_raw(subsystem: u8, level: u8, kind: u16, arg_a: u64, arg_b: u64, msg: &[u8]) {
    let page = ensure_page();
    record_into(page, subsystem, level, kind, arg_a, arg_b, msg);
}

pub fn record_into(page: &DiagSharedPage, subsystem: u8, level: u8, kind: u16, arg_a: u64, arg_b: u64, msg: &[u8]) {
    let idx = page.header.flight_write_idx.fetch_add(1, Ordering::Relaxed);
    let slot = &page.flight[(idx as usize) & FLIGHT_RING_MASK];
    let writing_seq = (idx << 1).wrapping_add(1);
    let commit_seq = (idx << 1).wrapping_add(2);
    slot.seq.store(writing_seq, Ordering::Relaxed);
    fence(Ordering::Release);
    slot.mono_ns.store(mono_now_ns(), Ordering::Relaxed);
    slot.os_tid.store(current_os_tid() as u32, Ordering::Relaxed);
    slot.subsystem.store(subsystem, Ordering::Relaxed);
    slot.level.store(level, Ordering::Relaxed);
    slot.kind.store(kind, Ordering::Relaxed);
    slot.arg_a.store(arg_a, Ordering::Relaxed);
    slot.arg_b.store(arg_b, Ordering::Relaxed);
    write_atomic_bytes(&slot.msg, msg);
    let _ = slot.seq.compare_exchange(writing_seq, commit_seq, Ordering::Release, Ordering::Relaxed);
}

/// Updates UI screen and window state flags in the header.
pub fn set_ui_state(shown_screen: u32, prev_screen: u32, window_flags: u32) {
    let page = ensure_page();
    let old = page.header.shown_screen.swap(shown_screen, Ordering::Relaxed);
    page.header.prev_screen.store(prev_screen, Ordering::Relaxed);
    page.header.window_flags.store(window_flags, Ordering::Relaxed);
    if old != shown_screen {
        record(Subsystem::Ui, Level::Info, EventKind::UiScreen, u64::from(shown_screen), u64::from(window_flags), b"screen_change");
    }
}

/// Updates PictureFeed counters and active drawing thread state.
#[allow(clippy::too_many_arguments)]
pub fn set_feed_state(
    swaps: u64,
    handed: u64,
    shown: u64,
    dropped: u64,
    repeated: u64,
    last_swap_ns: u64,
    drawing_tid: u64,
    waiting_taken_target: u64,
    builder_phase: u32,
) {
    let feed = &ensure_page().subsystems.picture_feed;
    feed.swaps.store(swaps, Ordering::Relaxed);
    feed.handed.store(handed, Ordering::Relaxed);
    feed.shown.store(shown, Ordering::Relaxed);
    feed.dropped.store(dropped, Ordering::Relaxed);
    feed.repeated.store(repeated, Ordering::Relaxed);
    feed.last_swap_ns.store(last_swap_ns, Ordering::Relaxed);
    feed.drawing_tid.store(drawing_tid, Ordering::Relaxed);
    feed.waiting_taken_target.store(waiting_taken_target, Ordering::Relaxed);
    feed.builder_phase.store(builder_phase, Ordering::Relaxed);
}

/// Updates Audio sink telemetry counters.
pub fn set_audio_state(sample_rate: u32, queued_frames: u64, target_frames: u64, submitted_frames: u64, device_open: bool) {
    let audio = &ensure_page().subsystems.audio;
    audio.sample_rate.store(sample_rate, Ordering::Relaxed);
    audio.queued_frames.store(queued_frames, Ordering::Relaxed);
    audio.target_frames.store(target_frames, Ordering::Relaxed);
    audio.submitted_frames.store(submitted_frames, Ordering::Relaxed);
    audio.device_open.store(u32::from(device_open), Ordering::Relaxed);
}

fn ensure_gate_session(gate: &CrystalGateState, session_id: u32, now_ns: u64) {
    let prev = gate.session_id.swap(session_id, Ordering::AcqRel);
    if prev != session_id {
        gate.total_frames.store(0, Ordering::Relaxed);
        gate.last_frame_ns.store(now_ns, Ordering::Release);
    }
}

/// Updates Crystal gate waiter count on entry/exit.
pub fn crystal_gate_pending(session_id: u32, pending: u32) {
    let gate = &ensure_page().subsystems.crystal_gate;
    ensure_gate_session(gate, session_id, mono_now_ns());
    gate.pending_waiters.store(pending, Ordering::Relaxed);
}

/// Records Crystal gate ownership and max observed wait latency.
pub fn crystal_gate_acquired(session_id: u32, crystal_tid: u64, os_tid: u64, pending: u32, wait_ns: u64) {
    let gate = &ensure_page().subsystems.crystal_gate;
    ensure_gate_session(gate, session_id, mono_now_ns());
    gate.owner_tid.store(if os_tid != 0 { os_tid } else { crystal_tid }, Ordering::Relaxed);
    gate.pending_waiters.store(pending, Ordering::Relaxed);
    gate.max_gate_wait_ns.fetch_max(wait_ns, Ordering::Relaxed);
    set_current_crystal_tid(crystal_tid);
}

/// Clears Crystal gate ownership when `Held` drops.
pub fn crystal_gate_released(session_id: u32) {
    let gate = &ensure_page().subsystems.crystal_gate;
    if gate.session_id.load(Ordering::Relaxed) == session_id {
        gate.owner_tid.store(0, Ordering::Release);
    }
}

/// Records which thread is inside `Session::frame`.
pub fn crystal_gate_in_frame(session_id: u32, os_tid: u64) {
    let gate = &ensure_page().subsystems.crystal_gate;
    ensure_gate_session(gate, session_id, mono_now_ns());
    gate.in_frame_tid.store(os_tid, Ordering::Release);
}

fn crystal_gate_run_state_into(gate: &CrystalGateState, session_id: u32, frame_tid: u64, flags: u32, now_ns: u64) {
    ensure_gate_session(gate, session_id, now_ns);
    if frame_tid != 0 {
        gate.frame_tid.store(frame_tid, Ordering::Relaxed);
    }
    let old_flags = gate.run_flags.swap(flags, Ordering::AcqRel);
    const STOPPED: u32 = run_flags::PAUSED | run_flags::HALTED | run_flags::CLOSED;
    if (old_flags & STOPPED) != 0 && (flags & STOPPED) == 0 {
        gate.last_frame_ns.store(now_ns, Ordering::Release);
    }
}

/// Records frame thread identity and run flags (`PAUSED|HALTED|RUN_REQ|CLOSED`).
pub fn crystal_gate_run_state(session_id: u32, frame_tid: u64, flags: u32) {
    let gate = &ensure_page().subsystems.crystal_gate;
    crystal_gate_run_state_into(gate, session_id, frame_tid, flags, mono_now_ns());
}

/// Records completion of an emulated frame.
pub fn crystal_gate_frame_done(session_id: u32, total_frames: u64, now_ns: u64) {
    let gate = &ensure_page().subsystems.crystal_gate;
    ensure_gate_session(gate, session_id, now_ns);
    gate.total_frames.store(total_frames, Ordering::Relaxed);
    gate.last_frame_ns.store(now_ns, Ordering::Release);
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StallDiagnosis {
    pub kind: String,
    pub thread_name: String,
    pub os_tid: u64,
    pub phase: String,
    pub duration_ms: u64,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiStateSnapshot {
    pub shown_screen: u32,
    pub prev_screen: u32,
    pub window_flags: u32,
    pub window_flag_names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrystalGateSnapshot {
    pub session_id: u32,
    pub frame_tid: u64,
    pub in_frame_tid: u64,
    pub owner_tid: u64,
    pub owner_name: Option<String>,
    pub pending_waiters: u32,
    pub run_flags: u32,
    pub run_flag_names: Vec<String>,
    pub total_frames: u64,
    pub frame_age_ms: Option<u64>,
    pub max_gate_wait_ms: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureFeedSnapshot {
    pub swaps: u64,
    pub handed: u64,
    pub shown: u64,
    pub dropped: u64,
    pub repeated: u64,
    pub last_swap_age_ms: Option<u64>,
    pub drawing_tid: u64,
    pub drawing_name: Option<String>,
    pub waiting_taken_target: u64,
    pub builder_phase: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioSnapshot {
    pub sample_rate: u32,
    pub queued_frames: u64,
    pub target_frames: u64,
    pub submitted_frames: u64,
    pub device_open: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadSnapshot {
    pub slot: Option<u32>,
    pub registered: bool,
    pub os_tid: u64,
    pub crystal_tid: u64,
    pub name: String,
    pub os_comm: Option<String>,
    pub role: String,
    pub phase: String,
    pub in_phase_ms: Option<u64>,
    pub heartbeat_age_ms: Option<u64>,
    pub phase_arg: u64,
    pub transitions: u64,
    pub os_state: Option<String>,
    pub wchan: Option<String>,
    pub utime_ticks: Option<u64>,
    pub stime_ticks: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlightEventSnapshot {
    pub seq: u64,
    pub mono_ns: u64,
    pub delta_us: u64,
    pub os_tid: u32,
    pub subsystem: String,
    pub level: String,
    pub kind: String,
    pub arg_a: u64,
    pub arg_b: u64,
    pub msg: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrashBreadcrumbSnapshot {
    pub seq: u32,
    pub signal: u32,
    pub os_tid: u64,
    pub mono_ns: u64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DiagSnapshot {
    pub schema: u32,
    pub source: String,
    pub health: String,
    pub stalls: Vec<StallDiagnosis>,
    pub pid: u32,
    pub alive: bool,
    pub start_unix_ms: u64,
    pub uptime_ms: u64,
    pub watchdog_age_ms: Option<u64>,
    pub stall_seq: u32,
    pub panic_state: u32,
    pub build_tag: String,
    pub ui: UiStateSnapshot,
    pub crystal_gate: CrystalGateSnapshot,
    pub picture_feed: PictureFeedSnapshot,
    pub audio: AudioSnapshot,
    pub threads: Vec<ThreadSnapshot>,
    pub events: Vec<FlightEventSnapshot>,
    pub crash: Option<CrashBreadcrumbSnapshot>,
    pub last_dump_path: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct ProcTaskInfo {
    comm: Option<String>,
    state: Option<String>,
    wchan: Option<String>,
    utime: Option<u64>,
    stime: Option<u64>,
}

fn read_self_comm(tid: u64) -> Option<String> {
    if tid == 0 {
        return None;
    }
    fs::read_to_string(format!("/proc/self/task/{tid}/comm")).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

fn parse_proc_task_stat(text: &str) -> (Option<String>, Option<u64>, Option<u64>) {
    let Some(close) = text.rfind(')') else { return (None, None, None) };
    let mut fields = text[close + 1..].split_whitespace();
    let state = fields.next().map(str::to_owned);
    // After `)`, field 0 is state (stat field 3), utime is stat field 14 (index 11), stime is 15 (index 12).
    let utime = fields.nth(10).and_then(|s| s.parse::<u64>().ok());
    let stime = fields.next().and_then(|s| s.parse::<u64>().ok());
    (state, utime, stime)
}

fn read_proc_tasks(proc_root: &Path, pid: u32) -> BTreeMap<u64, ProcTaskInfo> {
    let mut out = BTreeMap::new();
    let task_dir = if pid == std::process::id() && proc_root == Path::new("/proc") {
        proc_root.join("self/task")
    } else {
        proc_root.join(pid.to_string()).join("task")
    };
    let Ok(entries) = fs::read_dir(&task_dir) else { return out };
    for entry in entries.flatten() {
        let Ok(tid) = entry.file_name().to_string_lossy().parse::<u64>() else { continue };
        let path = entry.path();
        let comm = fs::read_to_string(path.join("comm")).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        let (state, utime, stime) = fs::read_to_string(path.join("stat"))
            .ok()
            .map_or((None, None, None), |s| parse_proc_task_stat(&s));
        let wchan = fs::read_to_string(path.join("wchan")).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        out.insert(tid, ProcTaskInfo { comm, state, wchan, utime, stime });
    }
    out
}

fn decode_window_flags(flags: u32) -> Vec<String> {
    let mut out = Vec::new();
    for (bit, name) in [
        (window_flags::ACTIVE, "ACTIVE"),
        (window_flags::FULLSCREEN, "FULLSCREEN"),
        (window_flags::BIG_SCREEN, "BIG_SCREEN"),
        (window_flags::BACKGROUND, "BACKGROUND"),
        (window_flags::SPLASH, "SPLASH"),
        (window_flags::DEBUG_OPEN, "DEBUG_OPEN"),
    ] {
        if flags & bit != 0 {
            out.push(name.to_owned());
        }
    }
    out
}

fn decode_run_flags(flags: u32) -> Vec<String> {
    let mut out = Vec::new();
    for (bit, name) in [
        (run_flags::PAUSED, "PAUSED"),
        (run_flags::HALTED, "HALTED"),
        (run_flags::RUN_REQ, "RUN_REQ"),
        (run_flags::CLOSED, "CLOSED"),
    ] {
        if flags & bit != 0 {
            out.push(name.to_owned());
        }
    }
    out
}

/// Evaluates automatic stall rules directly against a `DiagSharedPage`.
pub fn detect_stalls(page: &DiagSharedPage, now_mono_ns: u64, threshold_ms: u64) -> Vec<StallDiagnosis> {
    let threshold_ns = threshold_ms.saturating_mul(1_000_000);
    let mut stalls = Vec::new();
    let mut session_frame_active = None::<(u64, String, ThreadPhase)>;

    for slot in &page.threads {
        if slot.state.load(Ordering::Acquire) != slot_state::ACTIVE {
            continue;
        }
        let os_tid = slot.os_tid.load(Ordering::Relaxed);
        let role = ThreadRole::from_u32(slot.role.load(Ordering::Relaxed));
        let phase_raw = slot.phase.load(Ordering::Acquire);
        let phase = ThreadPhase::from_u32(phase_raw).unwrap_or(ThreadPhase::Idle);
        let since = slot.phase_since_ns.load(Ordering::Relaxed);
        fence(Ordering::Acquire);
        if slot.phase.load(Ordering::Relaxed) != phase_raw {
            continue;
        }
        let nlen = slot.name_len.load(Ordering::Relaxed) as usize;
        let name = read_atomic_str(&slot.name, Some(nlen));
        if role == ThreadRole::SessionFrame {
            session_frame_active = Some((os_tid, name.clone(), phase));
        }
        if phase.is_stall_watched() && since != 0 && now_mono_ns > since {
            let elapsed_ns = now_mono_ns - since;
            if elapsed_ns >= threshold_ns {
                let duration_ms = elapsed_ns / 1_000_000;
                stalls.push(StallDiagnosis {
                    kind: "phase_deadlock".to_owned(),
                    thread_name: name.clone(),
                    os_tid,
                    phase: phase.name().to_owned(),
                    duration_ms,
                    detail: format!("{name} stuck in {} for {duration_ms}ms", phase.name()),
                });
            }
        }
    }

    let gate = &page.subsystems.crystal_gate;
    let flags = gate.run_flags.load(Ordering::Acquire);
    let last_frame = gate.last_frame_ns.load(Ordering::Acquire);
    if let Some((os_tid, name, phase)) = session_frame_active {
        let paused_or_halted = (flags & (run_flags::PAUSED | run_flags::HALTED | run_flags::CLOSED)) != 0;
        if !paused_or_halted && last_frame != 0 && now_mono_ns > last_frame {
            let elapsed_ns = now_mono_ns - last_frame;
            if elapsed_ns >= threshold_ns {
                let duration_ms = elapsed_ns / 1_000_000;
                stalls.push(StallDiagnosis {
                    kind: "frame_stall".to_owned(),
                    thread_name: name.clone(),
                    os_tid,
                    phase: phase.name().to_owned(),
                    duration_ms,
                    detail: format!("{name} unpaused frame stall for {duration_ms}ms (phase={})", phase.name()),
                });
            }
        }
    }
    stalls
}

/// Reads all committed flight-recorder entries using the wait-free Vyukov seqlock protocol.
pub fn read_flight_events(page: &DiagSharedPage) -> Vec<FlightEventSnapshot> {
    let mut raw = Vec::new();
    for entry in &page.flight {
        for _ in 0..4 {
            let s1 = entry.seq.load(Ordering::Acquire);
            if s1 == 0 {
                break;
            }
            if (s1 & 1) != 0 {
                std::hint::spin_loop();
                continue;
            }
            let mono_ns = entry.mono_ns.load(Ordering::Relaxed);
            let os_tid = entry.os_tid.load(Ordering::Relaxed);
            let subsystem = entry.subsystem.load(Ordering::Relaxed);
            let level = entry.level.load(Ordering::Relaxed);
            let kind = entry.kind.load(Ordering::Relaxed);
            let arg_a = entry.arg_a.load(Ordering::Relaxed);
            let arg_b = entry.arg_b.load(Ordering::Relaxed);
            let msg = read_atomic_str(&entry.msg, None);
            fence(Ordering::Acquire);
            let s2 = entry.seq.load(Ordering::Relaxed);
            if s1 == s2 {
                raw.push((s1, mono_ns, os_tid, subsystem, level, kind, arg_a, arg_b, msg));
                break;
            }
        }
    }
    raw.sort_by_key(|e| e.0);
    let mut out = Vec::with_capacity(raw.len());
    let mut prev_ns = None::<u64>;
    for (seq, mono_ns, os_tid, subsystem, level, kind, arg_a, arg_b, msg) in raw {
        let delta_us = prev_ns.map_or(0, |p| mono_ns.saturating_sub(p) / 1_000);
        prev_ns = Some(mono_ns);
        out.push(FlightEventSnapshot {
            seq,
            mono_ns,
            delta_us,
            os_tid,
            subsystem: Subsystem::from_u8(subsystem).name().to_owned(),
            level: Level::from_u8(level).name().to_owned(),
            kind: EventKind::from_u16(kind).name().to_owned(),
            arg_a,
            arg_b,
            msg,
        });
    }
    out
}

/// Captures a complete `DiagSnapshot` from any `DiagSharedPage` (live or `O_RDONLY` mapped).
pub fn snapshot_from_page(
    page: &DiagSharedPage,
    proc_root: &Path,
    now_mono_ns: u64,
    threshold_ms: u64,
    source: &str,
) -> DiagSnapshot {
    let pid = page.header.pid.load(Ordering::Acquire);
    let alive = process_alive(pid);
    let start_unix_ms = page.header.start_unix_ms.load(Ordering::Relaxed);
    let start_mono_ns = page.header.start_mono_ns.load(Ordering::Relaxed);
    let wd_beat = page.header.watchdog_beat_ns.load(Ordering::Acquire);
    let ref_now = if alive && now_mono_ns >= start_mono_ns {
        now_mono_ns
    } else {
        wd_beat.max(start_mono_ns)
    };
    let stall_seq = page.header.stall_seq.load(Ordering::Acquire);
    let panic_state = page.header.panic_state.load(Ordering::Acquire);
    let shown_screen = page.header.shown_screen.load(Ordering::Relaxed);
    let prev_screen = page.header.prev_screen.load(Ordering::Relaxed);
    let wflags = page.header.window_flags.load(Ordering::Relaxed);
    let build_tag = read_atomic_str(&page.header.build_tag, None);

    let mut proc_tasks = if alive { read_proc_tasks(proc_root, pid) } else { BTreeMap::new() };
    let mut tid_names: HashMap<u64, String> = HashMap::new();
    let mut threads = Vec::new();

    for (idx, slot) in page.threads.iter().enumerate() {
        if slot.state.load(Ordering::Acquire) != slot_state::ACTIVE {
            continue;
        }
        let os_tid = slot.os_tid.load(Ordering::Relaxed);
        let crystal_tid = slot.crystal_tid.load(Ordering::Relaxed);
        let role = ThreadRole::from_u32(slot.role.load(Ordering::Relaxed));
        let phase = ThreadPhase::from_u32(slot.phase.load(Ordering::Relaxed)).unwrap_or(ThreadPhase::Idle);
        let hb = slot.heartbeat_ns.load(Ordering::Relaxed);
        let since = slot.phase_since_ns.load(Ordering::Relaxed);
        let phase_arg = slot.phase_arg.load(Ordering::Relaxed);
        let transitions = slot.transitions.load(Ordering::Relaxed);
        let nlen = slot.name_len.load(Ordering::Relaxed) as usize;
        let name = read_atomic_str(&slot.name, Some(nlen));
        if os_tid != 0 {
            tid_names.insert(os_tid, name.clone());
        }
        if crystal_tid != 0 {
            tid_names.entry(crystal_tid).or_insert_with(|| name.clone());
        }
        let pinfo = proc_tasks.remove(&os_tid);
        threads.push(ThreadSnapshot {
            slot: Some(idx as u32),
            registered: true,
            os_tid,
            crystal_tid,
            name,
            os_comm: pinfo.as_ref().and_then(|p| p.comm.clone()),
            role: role.name().to_owned(),
            phase: phase.name().to_owned(),
            in_phase_ms: (since != 0).then(|| ref_now.saturating_sub(since) / 1_000_000),
            heartbeat_age_ms: (hb != 0).then(|| ref_now.saturating_sub(hb) / 1_000_000),
            phase_arg,
            transitions,
            os_state: pinfo.as_ref().and_then(|p| p.state.clone()),
            wchan: pinfo.as_ref().and_then(|p| p.wchan.clone()),
            utime_ticks: pinfo.as_ref().and_then(|p| p.utime),
            stime_ticks: pinfo.as_ref().and_then(|p| p.stime),
        });
    }

    for (os_tid, pinfo) in proc_tasks {
        let name = pinfo.comm.clone().unwrap_or_else(|| format!("tid-{os_tid}"));
        tid_names.entry(os_tid).or_insert_with(|| name.clone());
        threads.push(ThreadSnapshot {
            slot: None,
            registered: false,
            os_tid,
            crystal_tid: 0,
            name,
            os_comm: pinfo.comm,
            role: "Unregistered".to_owned(),
            phase: "Unknown".to_owned(),
            in_phase_ms: None,
            heartbeat_age_ms: None,
            phase_arg: 0,
            transitions: 0,
            os_state: pinfo.state,
            wchan: pinfo.wchan,
            utime_ticks: pinfo.utime,
            stime_ticks: pinfo.stime,
        });
    }

    let gate = &page.subsystems.crystal_gate;
    let owner_tid = gate.owner_tid.load(Ordering::Acquire);
    let last_frame = gate.last_frame_ns.load(Ordering::Acquire);
    let rflags = gate.run_flags.load(Ordering::Acquire);
    let crystal_gate = CrystalGateSnapshot {
        session_id: gate.session_id.load(Ordering::Relaxed),
        frame_tid: gate.frame_tid.load(Ordering::Relaxed),
        in_frame_tid: gate.in_frame_tid.load(Ordering::Acquire),
        owner_tid,
        owner_name: (owner_tid != 0).then(|| tid_names.get(&owner_tid).cloned().unwrap_or_else(|| format!("tid-{owner_tid}"))),
        pending_waiters: gate.pending_waiters.load(Ordering::Acquire),
        run_flags: rflags,
        run_flag_names: decode_run_flags(rflags),
        total_frames: gate.total_frames.load(Ordering::Relaxed),
        frame_age_ms: (last_frame != 0).then(|| ref_now.saturating_sub(last_frame) / 1_000_000),
        max_gate_wait_ms: gate.max_gate_wait_ns.load(Ordering::Relaxed) as f64 / 1_000_000.0,
    };

    let feed = &page.subsystems.picture_feed;
    let drawing_tid = feed.drawing_tid.load(Ordering::Relaxed);
    let last_swap = feed.last_swap_ns.load(Ordering::Relaxed);
    let picture_feed = PictureFeedSnapshot {
        swaps: feed.swaps.load(Ordering::Relaxed),
        handed: feed.handed.load(Ordering::Relaxed),
        shown: feed.shown.load(Ordering::Relaxed),
        dropped: feed.dropped.load(Ordering::Relaxed),
        repeated: feed.repeated.load(Ordering::Relaxed),
        last_swap_age_ms: (last_swap != 0).then(|| ref_now.saturating_sub(last_swap) / 1_000_000),
        drawing_tid,
        drawing_name: (drawing_tid != 0).then(|| tid_names.get(&drawing_tid).cloned().unwrap_or_else(|| format!("tid-{drawing_tid}"))),
        waiting_taken_target: feed.waiting_taken_target.load(Ordering::Relaxed),
        builder_phase: builder_phase::name(feed.builder_phase.load(Ordering::Relaxed)).to_owned(),
    };

    let audio_raw = &page.subsystems.audio;
    let audio = AudioSnapshot {
        sample_rate: audio_raw.sample_rate.load(Ordering::Relaxed),
        queued_frames: audio_raw.queued_frames.load(Ordering::Relaxed),
        target_frames: audio_raw.target_frames.load(Ordering::Relaxed),
        submitted_frames: audio_raw.submitted_frames.load(Ordering::Relaxed),
        device_open: audio_raw.device_open.load(Ordering::Relaxed) != 0,
    };

    let stalls = detect_stalls(page, ref_now, threshold_ms);
    let events = read_flight_events(page);

    let crash_seq = page.crash.seq.load(Ordering::Acquire);
    let crash = (crash_seq > 0).then(|| {
        let clen = page.crash.len.load(Ordering::Relaxed) as usize;
        CrashBreadcrumbSnapshot {
            seq: crash_seq,
            signal: page.crash.signal.load(Ordering::Relaxed),
            os_tid: page.crash.os_tid.load(Ordering::Relaxed),
            mono_ns: page.crash.mono_ns.load(Ordering::Relaxed),
            text: read_atomic_str(&page.crash.text, Some(clen)),
        }
    });

    let health = if panic_state != 0 || crash.is_some() {
        "CRASHED"
    } else if !stalls.is_empty() {
        "STALLED"
    } else {
        "HEALTHY"
    }
    .to_owned();

    let last_dump_path = if pid == std::process::id() {
        LAST_DUMP_PATH.lock().unwrap_or_else(|p| p.into_inner()).clone()
    } else {
        None
    };

    DiagSnapshot {
        schema: 1,
        source: source.to_owned(),
        health,
        stalls,
        pid,
        alive,
        start_unix_ms,
        uptime_ms: ref_now.saturating_sub(start_mono_ns) / 1_000_000,
        watchdog_age_ms: (wd_beat != 0).then(|| ref_now.saturating_sub(wd_beat) / 1_000_000),
        stall_seq,
        panic_state,
        build_tag,
        ui: UiStateSnapshot { shown_screen, prev_screen, window_flags: wflags, window_flag_names: decode_window_flags(wflags) },
        crystal_gate,
        picture_feed,
        audio,
        threads,
        events,
        crash,
        last_dump_path,
    }
}

/// Captures a snapshot of the current process's live diagnostics page.
pub fn snapshot_current(_flags: u32) -> DiagSnapshot {
    let page = ensure_page();
    snapshot_from_page(page, Path::new("/proc"), mono_now_ns(), stall_threshold_ms(), "live")
}

fn write_atomic_json(path: &Path, snap: &DiagSnapshot) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_vec_pretty(snap).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let tmp = path.with_extension(format!("json.tmp.{}.{}", std::process::id(), mono_now_ns()));
    let mut file = OpenOptions::new().create(true).write(true).truncate(true).open(&tmp)?;
    file.write_all(&body)?;
    file.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(())
}

fn write_latest_json(snap: &DiagSnapshot) -> std::io::Result<PathBuf> {
    let path = diag_dir().join("latest.json");
    write_atomic_json(&path, snap)?;
    *LAST_DUMP_PATH.lock().unwrap_or_else(|p| p.into_inner()) = Some(path.to_string_lossy().into_owned());
    Ok(path)
}

fn write_stall_and_latest(snap: &DiagSnapshot, stall_seq: u32) -> std::io::Result<PathBuf> {
    let dir = diag_dir();
    let stall_path = dir.join(format!("stall-{}-{}-{stall_seq}.json", unix_now_ms(), snap.pid));
    write_atomic_json(&stall_path, snap)?;
    let _ = write_atomic_json(&dir.join("latest.json"), snap);
    prune_matching(&dir, "stall-", ".json", MAX_RETAINED_FILES);
    *LAST_DUMP_PATH.lock().unwrap_or_else(|p| p.into_inner()) = Some(stall_path.to_string_lossy().into_owned());
    Ok(stall_path)
}

/// Writes a full diagnostic bundle to `path` (or `~/.cache/emusen/diag/latest.json` when `None`).
pub fn dump_to_file(path: Option<&Path>) -> std::io::Result<PathBuf> {
    let snap = snapshot_current(0);
    let target = match path {
        Some(p) => p.to_path_buf(),
        None => diag_dir().join("latest.json"),
    };
    write_atomic_json(&target, &snap)?;
    *LAST_DUMP_PATH.lock().unwrap_or_else(|p| p.into_inner()) = Some(target.to_string_lossy().into_owned());
    record(Subsystem::Watchdog, Level::Info, EventKind::DumpWritten, snap.threads.len() as u64, snap.events.len() as u64, target.to_string_lossy().as_bytes());
    Ok(target)
}

/// Reads an `.ebdf` shared page `O_RDONLY` without `ptrace` (works on deadlocked or `SIGSTOP`ped targets).
pub fn read_ebdf_file(path: &Path) -> Result<DiagSnapshot, String> {
    let file = File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    let meta = file.metadata().map_err(|e| format!("failed to stat {}: {e}", path.display()))?;
    if (meta.len() as usize) < DIAG_PAGE_SIZE {
        return Err(format!("{} is too small ({} bytes, expected {DIAG_PAGE_SIZE})", path.display(), meta.len()));
    }
    let mmap = unsafe { memmap2::Mmap::map(&file) }.map_err(|e| format!("failed to mmap {}: {e}", path.display()))?;
    if mmap.as_ptr() as usize % align_of::<DiagSharedPage>() != 0 {
        return Err(format!("{} mapping is not 64-byte aligned", path.display()));
    }
    let page = unsafe { &*(mmap.as_ptr().cast::<DiagSharedPage>()) };
    let mut magic = [0u8; 8];
    for (i, atom) in page.header.magic.iter().enumerate() {
        magic[i] = atom.load(Ordering::Acquire);
    }
    if magic != DIAG_MAGIC {
        return Err(format!("{} has invalid magic {:?}", path.display(), String::from_utf8_lossy(&magic)));
    }
    let version = page.header.version.load(Ordering::Acquire);
    if version != DIAG_VERSION {
        return Err(format!("{} has unsupported version {version} (expected {DIAG_VERSION})", path.display()));
    }
    let source = format!("ebdf:{}", path.display());
    Ok(snapshot_from_page(page, Path::new("/proc"), mono_now_ns(), DEFAULT_STALL_THRESHOLD_MS, &source))
}

/// Reads a JSON diagnostic dump written by the watchdog or `stack dump`.
pub fn read_json_dump(path: &Path) -> Result<DiagSnapshot, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let mut snap: DiagSnapshot = serde_json::from_str(&text).map_err(|e| format!("invalid diag json {}: {e}", path.display()))?;
    snap.source = format!("json:{}", path.display());
    Ok(snap)
}

/// Describes a diagnostic artifact present in the diag cache directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagFileEntry {
    pub kind: String,
    pub pid: Option<u32>,
    pub alive: bool,
    pub path: String,
}

/// Lists all `.ebdf` and `.json` files in `dir`, newest first.
pub fn list_diag_files(dir: &Path) -> Vec<DiagFileEntry> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut items: Vec<(SystemTime, DiagFileEntry)> = Vec::new();
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(name) = fname.to_str() else { continue };
        let mtime = entry.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(UNIX_EPOCH);
        let path = entry.path().to_string_lossy().into_owned();
        if let Some(pid) = parse_pid_from_name(name, "live-", ".ebdf") {
            items.push((mtime, DiagFileEntry { kind: "live".into(), pid: Some(pid), alive: process_alive(pid), path }));
        } else if let Some(pid) = parse_pid_from_name(name, "crashed-", ".ebdf") {
            items.push((mtime, DiagFileEntry { kind: "crashed".into(), pid: Some(pid), alive: false, path }));
        } else if name == "latest.json" {
            items.push((mtime, DiagFileEntry { kind: "latest".into(), pid: None, alive: false, path }));
        } else if name.starts_with("stall-") && name.ends_with(".json") {
            items.push((mtime, DiagFileEntry { kind: "stall".into(), pid: None, alive: false, path }));
        }
    }
    items.sort_by(|a, b| b.0.cmp(&a.0));
    items.into_iter().map(|(_, e)| e).collect()
}

/// Reads diagnostics for a specific PID (`live-<pid>.ebdf`, falling back to `crashed-<pid>.ebdf`).
pub fn read_pid_in(dir: &Path, pid: u32) -> Result<DiagSnapshot, String> {
    let live = dir.join(format!("live-{pid}.ebdf"));
    if live.exists() {
        return read_ebdf_file(&live);
    }
    let crashed = dir.join(format!("crashed-{pid}.ebdf"));
    if crashed.exists() {
        return read_ebdf_file(&crashed);
    }
    Err(format!("no diagnostics file for pid {pid} in {}", dir.display()))
}

/// Reads the most relevant diagnostics source in `dir`: live process `.ebdf`, else newest crashed `.ebdf`, else `latest.json`.
pub fn read_best_in(dir: &Path, prefer_latest_json: bool) -> Result<DiagSnapshot, String> {
    let latest = dir.join("latest.json");
    if prefer_latest_json && latest.exists() {
        return read_json_dump(&latest);
    }
    let files = list_diag_files(dir);
    if let Some(live) = files.iter().find(|e| e.kind == "live" && e.alive) {
        return read_ebdf_file(Path::new(&live.path));
    }
    if let Some(crashed) = files.iter().find(|e| e.kind == "crashed" || e.kind == "live") {
        return read_ebdf_file(Path::new(&crashed.path));
    }
    if latest.exists() {
        return read_json_dump(&latest);
    }
    Err(format!("no diagnostics files found in {}", dir.display()))
}

/// Non-destructive watchdog, seqlock, and `SIGUSR1` self-pipe self-test result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfTestReport {
    pub passed: bool,
    pub mapped: bool,
    pub ebdf_path: Option<String>,
    pub flight_roundtrip: bool,
    pub watchdog_alive: bool,
    pub sigusr1_dump_ok: bool,
    pub dump_path: Option<String>,
    pub detail: String,
}

/// Runs a non-destructive verification of shared page mapping, seqlock ring, watchdog, and `SIGUSR1`.
pub fn run_selftest() -> SelfTestReport {
    init(DIAG_INIT_DEFAULT);
    let page = ensure_page();
    let tag = format!("selftest-{}", mono_now_ns());
    record(Subsystem::Watchdog, Level::Info, EventKind::SelfTest, 0x5E1F, 1, tag.as_bytes());
    let events = read_flight_events(page);
    let flight_roundtrip = events.iter().any(|e| e.kind == "selftest" && e.msg == tag);

    let beat_before = page.header.watchdog_beat_ns.load(Ordering::Acquire);
    let dump_before = DUMP_SEQ.load(Ordering::Acquire);

    #[cfg(target_os = "linux")]
    let signaled = unsafe { libc::kill(std::process::id() as libc::pid_t, libc::SIGUSR1) } == 0;
    #[cfg(not(target_os = "linux"))]
    let signaled = notify_watchdog_dump();

    let mut sigusr1_dump_ok = false;
    let mut watchdog_alive = false;
    if signaled {
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(25));
            let beat_now = page.header.watchdog_beat_ns.load(Ordering::Acquire);
            if beat_now > beat_before {
                watchdog_alive = true;
            }
            if DUMP_SEQ.load(Ordering::Acquire) > dump_before {
                sigusr1_dump_ok = true;
                watchdog_alive = true;
                break;
            }
        }
    }
    let latest_path = diag_dir().join("latest.json");
    if sigusr1_dump_ok && !latest_path.exists() {
        sigusr1_dump_ok = false;
    }
    let passed = flight_roundtrip && watchdog_alive && sigusr1_dump_ok;
    let detail = if passed {
        "shared page, seqlock flight ring, watchdog heartbeat, and SIGUSR1 self-pipe dump verified".to_owned()
    } else {
        format!("selftest incomplete: flight={flight_roundtrip} watchdog={watchdog_alive} sigusr1={sigusr1_dump_ok}")
    };
    SelfTestReport {
        passed,
        mapped: is_file_mapped(),
        ebdf_path: live_ebdf_path().map(|p| p.to_string_lossy().into_owned()),
        flight_roundtrip,
        watchdog_alive,
        sigusr1_dump_ok,
        dump_path: latest_path.exists().then(|| latest_path.to_string_lossy().into_owned()),
        detail,
    }
}

/// Serializes a `DiagSnapshot` as pretty JSON.
pub fn snapshot_to_json(snap: &DiagSnapshot) -> Result<String, String> {
    serde_json::to_string_pretty(snap).map_err(|e| format!("failed to serialize diag snapshot: {e}"))
}

/// Serializes discovered diagnostic file entries as pretty JSON.
pub fn file_entries_to_json(entries: &[DiagFileEntry]) -> Result<String, String> {
    serde_json::to_string_pretty(entries).map_err(|e| format!("failed to serialize diag file list: {e}"))
}

/// Formats one-screen `stack status` text from a `DiagSnapshot`.
pub fn format_status_text(snap: &DiagSnapshot) -> String {
    let mut lines = Vec::new();
    let alive = if snap.alive { "alive" } else { "exited" };
    lines.push(format!(
        "Stack Health: {}  PID: {} ({alive})  Uptime: {}ms  Stalls: {}  Source: {}",
        snap.health, snap.pid, snap.uptime_ms, snap.stall_seq, snap.source
    ));
    let flags = if snap.ui.window_flag_names.is_empty() { "NONE".to_owned() } else { snap.ui.window_flag_names.join("|") };
    lines.push(format!(
        "UI: screen={} (prev={})  WindowFlags: {}  WatchdogAge: {}",
        snap.ui.shown_screen,
        snap.ui.prev_screen,
        flags,
        snap.watchdog_age_ms.map_or_else(|| "N/A".to_owned(), |ms| format!("{ms}ms"))
    ));
    let gate = &snap.crystal_gate;
    lines.push(format!(
        "CrystalGate: session={}  frames={}  frame_age={}  owner={}  pending={}  max_wait={:.2}ms",
        gate.session_id,
        gate.total_frames,
        gate.frame_age_ms.map_or_else(|| "N/A".to_owned(), |ms| format!("{ms}ms")),
        gate.owner_name.as_deref().unwrap_or("none"),
        gate.pending_waiters,
        gate.max_gate_wait_ms
    ));
    let audio = &snap.audio;
    lines.push(format!(
        "Audio: {}Hz  queued={}/{}  submitted={}  open={}",
        audio.sample_rate, audio.queued_frames, audio.target_frames, audio.submitted_frames, audio.device_open
    ));
    if let Some(dump) = &snap.last_dump_path {
        lines.push(format!("Last Dump: {dump}"));
    }
    for stall in &snap.stalls {
        lines.push(format!("STALL [{}]: {}", stall.kind, stall.detail));
    }
    if let Some(crash) = &snap.crash {
        lines.push(format!("CRASH [sig={} tid={}]: {}", crash.signal, crash.os_tid, crash.text));
    }
    lines.join("\n")
}

/// Formats `stack threads` table from a `DiagSnapshot`.
pub fn format_threads_text(snap: &DiagSnapshot) -> String {
    let mut lines = vec![format!(
        "{:<8} {:<24} {:<16} {:<18} {:<11} {:<10} {:<4} {}",
        "TID", "NAME", "ROLE", "PHASE", "IN_PHASE_MS", "HB_AGE_MS", "OS", "WCHAN"
    )];
    for t in &snap.threads {
        lines.push(format!(
            "{:<8} {:<24} {:<16} {:<18} {:<11} {:<10} {:<4} {}",
            t.os_tid,
            t.name,
            t.role,
            t.phase,
            t.in_phase_ms.map_or_else(|| "-".to_owned(), |v| v.to_string()),
            t.heartbeat_age_ms.map_or_else(|| "-".to_owned(), |v| v.to_string()),
            t.os_state.as_deref().unwrap_or("-"),
            t.wchan.as_deref().unwrap_or("-"),
        ));
    }
    lines.join("\n")
}

/// Formats `stack locks` summary from a `DiagSnapshot`.
pub fn format_locks_text(snap: &DiagSnapshot) -> String {
    let g = &snap.crystal_gate;
    let f = &snap.picture_feed;
    let a = &snap.audio;
    let rflags = if g.run_flag_names.is_empty() { "RUNNING".to_owned() } else { g.run_flag_names.join("|") };
    [
        format!(
            "CrystalGate: session={}  owner={} ({})  in_frame={}  frame_tid={}  pending={}  flags={}  max_wait={:.2}ms",
            g.session_id,
            g.owner_name.as_deref().unwrap_or("none"),
            g.owner_tid,
            g.in_frame_tid,
            g.frame_tid,
            g.pending_waiters,
            rflags,
            g.max_gate_wait_ms
        ),
        format!(
            "PictureFeed: swaps={}  handed={}  shown={}  dropped={}  repeated={}  drawing={} ({})  waiting_taken={}  builder={}  swap_age={}",
            f.swaps,
            f.handed,
            f.shown,
            f.dropped,
            f.repeated,
            f.drawing_name.as_deref().unwrap_or("none"),
            f.drawing_tid,
            f.waiting_taken_target,
            f.builder_phase,
            f.last_swap_age_ms.map_or_else(|| "N/A".to_owned(), |ms| format!("{ms}ms"))
        ),
        format!(
            "AudioSink: sample_rate={}Hz  queued={}/{}  submitted={}  device_open={}",
            a.sample_rate, a.queued_frames, a.target_frames, a.submitted_frames, a.device_open
        ),
    ]
    .join("\n")
}

/// Filters and formats the chronological tail of flight-recorder events.
pub fn filter_events<'a>(snap: &'a DiagSnapshot, count: usize, subsystem: Option<&str>) -> Vec<&'a FlightEventSnapshot> {
    let filtered: Vec<&FlightEventSnapshot> = snap
        .events
        .iter()
        .filter(|e| subsystem.is_none_or(|sub| e.subsystem.eq_ignore_ascii_case(sub)))
        .collect();
    let keep = count.min(filtered.len());
    filtered[filtered.len() - keep..].to_vec()
}

pub fn format_events_text(events: &[&FlightEventSnapshot]) -> String {
    if events.is_empty() {
        return "No flight-recorder events.".to_owned();
    }
    let mut lines = Vec::with_capacity(events.len() + 1);
    lines.push(format!("{:<8} {:<10} {:<8} {:<10} {:<6} {:<15} {}", "SEQ", "DELTA", "TID", "SUB", "LVL", "KIND", "MSG"));
    for e in events {
        let delta = if e.delta_us >= 1_000 {
            format!("+{:.2}ms", e.delta_us as f64 / 1_000.0)
        } else {
            format!("+{}us", e.delta_us)
        };
        lines.push(format!(
            "{:<8} {:<10} {:<8} {:<10} {:<6} {:<15} {} (a={} b={})",
            e.seq, delta, e.os_tid, e.subsystem, e.level, e.kind, e.msg, e.arg_a, e.arg_b
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn shared_page_layout_matches_spec_exactly() {
        assert_eq!(size_of::<DiagSharedPage>(), 65_536);
        assert_eq!(align_of::<DiagSharedPage>(), 64);
        assert_eq!(offset_of!(DiagSharedPage, header), 0x0000);
        assert_eq!(offset_of!(DiagSharedPage, subsystems), 0x0100);
        assert_eq!(offset_of!(DiagSharedPage, threads), 0x0200);
        assert_eq!(offset_of!(DiagSharedPage, flight), 0x2200);
        assert_eq!(offset_of!(DiagSharedPage, crash), 0xE200);
        assert_eq!(size_of::<ThreadSlot>(), 128);
        assert_eq!(size_of::<FlightEntry>(), 96);
        assert_eq!(size_of::<CrashBreadcrumb>(), 7_680);
    }

    #[test]
    fn seqlock_flight_ring_handles_concurrent_writers_without_tearing() {
        let page = Arc::new(zero_page());
        init_page_fields(&page);
        let done = Arc::new(AtomicBool::new(false));
        let mut writers = Vec::new();
        for w in 0..4u64 {
            let p = Arc::clone(&page);
            writers.push(std::thread::spawn(move || {
                for i in 0..400u64 {
                    let msg = format!("w{w}-{i}");
                    record_into(&p, Subsystem::Crystal as u8, Level::Info as u8, EventKind::Generic as u16, w, i, msg.as_bytes());
                }
            }));
        }
        let reader_page = Arc::clone(&page);
        let reader_done = Arc::clone(&done);
        let reader = std::thread::spawn(move || {
            let mut verified = 0usize;
            while !reader_done.load(Ordering::Acquire) {
                for ev in read_flight_events(&reader_page) {
                    let expected = format!("w{}-{}", ev.arg_a, ev.arg_b);
                    assert_eq!(ev.msg, expected, "seqlock read tore payload fields");
                    verified += 1;
                }
            }
            verified
        });
        for h in writers {
            h.join().unwrap();
        }
        done.store(true, Ordering::Release);
        let _ = reader.join().unwrap();
        let final_events = read_flight_events(&page);
        assert_eq!(final_events.len(), FLIGHT_RING_COUNT);
        for pair in final_events.windows(2) {
            assert!(pair[0].seq < pair[1].seq);
        }
        for ev in final_events {
            assert_eq!(ev.msg, format!("w{}-{}", ev.arg_a, ev.arg_b));
        }
    }

    #[test]
    fn spawn_comm_sets_os_name_and_cleans_up_slot_on_exit_and_panic() {
        let _ = ensure_page();
        let handle = spawn_comm("emu-test-worker-too-long", "test-worker:alpha", ThreadRole::ToolWorker, || {
            let tid = current_os_tid();
            let comm = read_self_comm(tid).unwrap_or_default();
            let snap = snapshot_current(0);
            let found = snap.threads.iter().any(|t| t.registered && t.name == "test-worker:alpha" && t.role == "ToolWorker");
            (comm, found)
        });
        let (comm, found) = handle.join().unwrap();
        assert!(comm.len() <= 15, "comm must fit 15 bytes: {comm}");
        assert_eq!(comm, "emu-test-worker");
        assert!(found);

        let after = snapshot_current(0);
        assert!(!after.threads.iter().any(|t| t.registered && t.name == "test-worker:alpha"));

        let panic_handle = spawn_named("panic-worker-slot", ThreadRole::UiWorker, || {
            panic!("intentional unwind check");
        });
        assert!(panic_handle.join().is_err());
        let after_panic = snapshot_current(0);
        assert!(!after_panic.threads.iter().any(|t| t.registered && t.name == "panic-worker-slot"));
    }

    #[test]
    fn detect_stalls_flags_frame_and_deadlock_phases() {
        let page = zero_page();
        init_page_fields(&page);
        let base = 10_000_000_000u64;
        let slot = &page.threads[0];
        slot.state.store(slot_state::ACTIVE, Ordering::Release);
        slot.generation.store(1, Ordering::Relaxed);
        slot.os_tid.store(4242, Ordering::Relaxed);
        slot.role.store(ThreadRole::SessionFrame as u32, Ordering::Relaxed);
        slot.phase.store(ThreadPhase::InCoreRunFrame as u32, Ordering::Relaxed);
        slot.phase_since_ns.store(base, Ordering::Relaxed);
        let n = write_atomic_bytes(&slot.name, b"session-frame:1");
        slot.name_len.store(n as u32, Ordering::Relaxed);
        page.subsystems.crystal_gate.last_frame_ns.store(base, Ordering::Release);
        page.subsystems.crystal_gate.run_flags.store(0, Ordering::Release);

        assert!(detect_stalls(&page, base + 1_500_000_000, 2_000).is_empty());
        let frame_stalls = detect_stalls(&page, base + 2_500_000_000, 2_000);
        assert_eq!(frame_stalls.len(), 1);
        assert_eq!(frame_stalls[0].kind, "frame_stall");

        page.subsystems.crystal_gate.run_flags.store(run_flags::PAUSED, Ordering::Release);
        assert!(detect_stalls(&page, base + 5_000_000_000, 2_000).is_empty());

        for phase in [ThreadPhase::ClosingJoin, ThreadPhase::InPictureWithdraw, ThreadPhase::WaitingCrystalGate] {
            slot.phase.store(phase as u32, Ordering::Relaxed);
            slot.phase_since_ns.store(base, Ordering::Relaxed);
            let stalls = detect_stalls(&page, base + 2_200_000_000, 2_000);
            assert_eq!(stalls.len(), 1);
            assert_eq!(stalls[0].kind, "phase_deadlock");
            assert_eq!(stalls[0].phase, phase.name());
        }
    }

    #[test]
    fn selftest_and_out_of_band_ebdf_reader_verify_sigusr1_and_proc_enrichment() {
        let report = run_selftest();
        assert!(report.passed, "selftest failed: {report:?}");
        assert!(report.flight_roundtrip);
        assert!(report.watchdog_alive);
        assert!(report.sigusr1_dump_ok);
        let path = report.ebdf_path.expect("linux process maps live .ebdf");
        let snap = read_ebdf_file(Path::new(&path)).expect("O_RDONLY ebdf read must succeed");
        assert_eq!(snap.pid, std::process::id());
        assert!(snap.alive);
        assert!(snap.threads.iter().any(|t| t.name == "emusen-diag-wd" && t.os_state.is_some()));
        assert!(snap.events.iter().any(|e| e.kind == "selftest"));
        let dump = report.dump_path.expect("SIGUSR1 must produce latest.json");
        let json_snap = read_json_dump(Path::new(&dump)).expect("latest.json must parse");
        assert_eq!(json_snap.pid, std::process::id());
    }

    #[test]
    fn watchdog_detects_synthetic_closing_join_stall_and_writes_dump() {
        init(DIAG_INIT_DEFAULT);
        set_stall_threshold_ms(100);
        let page = ensure_page();
        let before_seq = page.header.stall_seq.load(Ordering::Acquire);
        let guard = ThreadGuard::register("synthetic-stall-gui", ThreadRole::QtGui);
        guard.set_phase(ThreadPhase::ClosingJoin, 77);
        let mut detected = false;
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(50));
            if page.header.stall_seq.load(Ordering::Acquire) > before_seq {
                detected = true;
                break;
            }
        }
        drop(guard);
        set_stall_threshold_ms(DEFAULT_STALL_THRESHOLD_MS);
        assert!(detected, "watchdog did not detect synthetic ClosingJoin stall");
        let snap = snapshot_current(0);
        assert!(snap.events.iter().any(|e| e.kind == "stall_detected" && e.msg.contains("ClosingJoin")));
    }

    #[test]
    fn seqlock_lap_guard_prevents_stale_writer_from_clobbering_newer_seq() {
        let page = zero_page();
        init_page_fields(&page);
        let slot = &page.flight[0];
        let old_writing = 1u64;
        let old_commit = 2u64;
        let newer_commit = 1026u64;
        slot.seq.store(newer_commit, Ordering::Release);
        assert!(slot.seq.compare_exchange(old_writing, old_commit, Ordering::Release, Ordering::Relaxed).is_err());
        assert_eq!(slot.seq.load(Ordering::Acquire), newer_commit);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn sigusr1_preserves_errno_and_handlers_use_sa_onstack() {
        init(DIAG_INIT_DEFAULT);
        unsafe {
            let mut cur: libc::sigaction = std::mem::zeroed();
            assert_eq!(libc::sigaction(libc::SIGUSR1, std::ptr::null(), &mut cur), 0);
            assert_ne!(cur.sa_flags & libc::SA_ONSTACK, 0, "SIGUSR1 must set SA_ONSTACK");
            for &sig in &FATAL_SIGNALS {
                let mut fcur: libc::sigaction = std::mem::zeroed();
                assert_eq!(libc::sigaction(sig, std::ptr::null(), &mut fcur), 0);
                assert_ne!(fcur.sa_flags & libc::SA_ONSTACK, 0, "fatal signal {sig} must set SA_ONSTACK");
                assert_ne!(fcur.sa_flags & libc::SA_SIGINFO, 0, "fatal signal {sig} must set SA_SIGINFO");
            }
            *libc::__errno_location() = libc::ENOENT;
            handle_sigusr1(libc::SIGUSR1);
            assert_eq!(*libc::__errno_location(), libc::ENOENT, "handle_sigusr1 must preserve errno");
        }
    }

    #[test]
    fn crystal_gate_unpause_and_session_switch_refresh_last_frame_ns() {
        let page = zero_page();
        init_page_fields(&page);
        let t0 = 10_000_000_000u64;
        let slot = &page.threads[0];
        slot.state.store(slot_state::ACTIVE, Ordering::Release);
        slot.generation.store(1, Ordering::Relaxed);
        slot.os_tid.store(5050, Ordering::Relaxed);
        slot.role.store(ThreadRole::SessionFrame as u32, Ordering::Relaxed);
        slot.phase.store(ThreadPhase::InCoreRunFrame as u32, Ordering::Release);
        slot.phase_since_ns.store(t0, Ordering::Relaxed);
        let n = write_atomic_bytes(&slot.name, b"session-frame:1");
        slot.name_len.store(n as u32, Ordering::Relaxed);

        let gate = &page.subsystems.crystal_gate;
        crystal_gate_run_state_into(gate, 1, 5050, 0, t0);
        gate.total_frames.store(120, Ordering::Relaxed);
        gate.last_frame_ns.store(t0, Ordering::Release);

        // Pause for 5 seconds, then unpause: last_frame_ns must refresh so no false frame_stall fires.
        crystal_gate_run_state_into(gate, 1, 5050, run_flags::PAUSED, t0 + 100_000_000);
        let t_unpause = t0 + 5_000_000_000;
        crystal_gate_run_state_into(gate, 1, 5050, 0, t_unpause);
        assert_eq!(gate.last_frame_ns.load(Ordering::Acquire), t_unpause);
        assert!(detect_stalls(&page, t_unpause + 100_000_000, 2_000).is_empty());

        // Close session 1, then start session 2 after 5 seconds: total_frames resets and last_frame_ns refreshes.
        crystal_gate_run_state_into(gate, 1, 5050, run_flags::CLOSED, t_unpause + 100_000_000);
        let t_sess2 = t_unpause + 5_000_000_000;
        crystal_gate_run_state_into(gate, 2, 5050, 0, t_sess2);
        assert_eq!(gate.total_frames.load(Ordering::Relaxed), 0);
        assert_eq!(gate.last_frame_ns.load(Ordering::Acquire), t_sess2);
        assert!(detect_stalls(&page, t_sess2 + 100_000_000, 2_000).is_empty());
    }

    #[test]
    fn phase_transition_does_not_trigger_false_deadlock_on_stale_timestamp() {
        let _ = ensure_page();
        let guard = ThreadGuard::register("phase-tear-check", ThreadRole::QtGui);
        let (idx, _) = decode_token(guard.token()).unwrap();
        let slot = &ensure_page().threads[idx];
        // Simulate a thread that sat Idle for 10 seconds before entering ClosingJoin.
        slot.phase.store(ThreadPhase::Idle as u32, Ordering::Release);
        slot.phase_since_ns.store(mono_now_ns().saturating_sub(10_000_000_000), Ordering::Relaxed);
        guard.set_phase(ThreadPhase::ClosingJoin, 1);
        let stalls = detect_stalls(ensure_page(), mono_now_ns(), 2_000);
        assert!(!stalls.iter().any(|s| s.thread_name == "phase-tear-check"), "stale Idle timestamp leaked into ClosingJoin: {stalls:?}");
    }

    #[test]
    fn reinstall_panic_breadcrumb_hook_writes_once_when_double_chained() {
        let _ = ensure_page();
        install_panic_breadcrumb_hook();
        reinstall_panic_breadcrumb_hook();
        reinstall_panic_breadcrumb_hook();
        let h = spawn_named("panic-once-check", ThreadRole::UiWorker, || {
            panic!("breadcrumb-once-check");
        });
        assert!(h.join().is_err());
        let events = read_flight_events(ensure_page());
        let count = events.iter().filter(|e| e.kind == "panic" && e.msg.contains("breadcrumb-once-check")).count();
        assert_eq!(count, 1, "double-chained panic hook must record breadcrumb exactly once");
    }

    #[test]
    fn stale_ebdf_rotation_preserves_crashed_and_prunes_to_sixteen() {
        let dir = std::env::temp_dir().join(format!("galaxia-diag-prune-{}-{}", std::process::id(), mono_now_ns()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("live-99999999.ebdf"), vec![0u8; 64]).unwrap();
        for i in 0..20 {
            let p = dir.join(format!("crashed-{i}.ebdf"));
            fs::write(&p, vec![0u8; 32]).unwrap();
        }
        rotate_and_prune_dir(&dir);
        assert!(!dir.join("live-99999999.ebdf").exists());
        let crashed_count = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("crashed-"))
            .count();
        assert_eq!(crashed_count, MAX_RETAINED_FILES);
        let _ = fs::remove_dir_all(&dir);
    }
}
