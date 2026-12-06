//! Lock-free 64 KiB MAP_SHARED stack diagnostics, 512-entry seqlock flight recorder, and 3-layer watchdog.

mod layout;
mod report;
mod runtime;
mod snapshot;
mod threads;
#[cfg(test)]
mod tests;

pub use layout::{
    AudioDiagState, CrashBreadcrumb, CrystalGateState, DiagHeader, DiagSharedPage, DiagSubsystemState, EventKind,
    FlightEntry, Level, PictureFeedState, Subsystem, ThreadPhase, ThreadRole, ThreadSlot,
};
pub use report::{
    DiagFileEntry, SelfTestReport, dump_to_file, file_entries_to_json, filter_events, format_events_text,
    format_locks_text, format_status_text, format_threads_text, list_diag_files, read_best_in, read_ebdf_file,
    read_json_dump, read_pid_in, run_selftest, snapshot_to_json,
};
pub use runtime::{
    current_os_tid, diag_dir, init, install_panic_breadcrumb_hook, is_file_mapped, live_ebdf_path, mono_now_ns,
    notify_watchdog_dump, page, reinstall_panic_breadcrumb_hook, rotate_and_prune_dir, set_stall_threshold_ms,
    stall_threshold_ms, start_watchdog, unix_now_ms, write_crash_breadcrumb_raw,
};
pub use snapshot::{
    AudioSnapshot, CrashBreadcrumbSnapshot, CrystalGateSnapshot, DiagSnapshot, FlightEventSnapshot,
    PictureFeedSnapshot, StallDiagnosis, ThreadSnapshot, UiStateSnapshot, detect_stalls, read_flight_events,
    snapshot_current, snapshot_from_page,
};
pub use threads::{
    PhaseGuard, ThreadGuard, crystal_gate_acquired, crystal_gate_frame_done, crystal_gate_in_frame,
    crystal_gate_pending, crystal_gate_released, crystal_gate_run_state, ensure_current_thread, os_comm_name,
    phase_guard, record, record_into, record_raw, register_thread, set_audio_state, set_current_crystal_tid,
    set_current_phase, set_feed_state, set_thread_phase, set_ui_state, spawn_comm, spawn_named, spawn_scoped_named,
    touch_current_heartbeat, try_spawn_comm, unregister_thread,
};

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
