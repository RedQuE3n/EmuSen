//! Safe wrappers for Platform ABI v53 stack diagnostics and flight-recorder exports.

use crate::error::Result;
use crate::out::{json, string};
use crate::platform::Platform;
use crate::raw;
use serde_json::Value;
use std::cell::Cell;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;

/// Default diagnostics initialization flags (shared page, watchdog thread, and signal hooks).
pub const INIT_DEFAULT: u32 = 0;
/// Disables the background stall watchdog thread during initialization.
pub const INIT_NO_WATCHDOG: u32 = 1 << 8;
/// Disables POSIX signal handler installation during initialization.
pub const INIT_NO_SIGNALS: u32 = 1 << 9;

/// Window state bitflags recorded in the shared diagnostics header.
pub mod window_flags {
    pub const ACTIVE: u32 = 1 << 0;
    pub const FULLSCREEN: u32 = 1 << 1;
    pub const BIG_SCREEN: u32 = 1 << 2;
    pub const BACKGROUND: u32 = 1 << 3;
    pub const SPLASH: u32 = 1 << 4;
    pub const DEBUG_OPEN: u32 = 1 << 5;
}

/// Shader builder pipeline phase values for `set_feed_state`.
pub mod builder_phase {
    pub const IDLE: u32 = 0;
    pub const QUEUED: u32 = 1;
    pub const BUILDING: u32 = 2;
    pub const READY: u32 = 3;
}

macro_rules! diag_u32_enum {
    ($(#[$meta:meta])* pub enum $name:ident { $($variant:ident => $val:expr),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u32)]
        pub enum $name {
            $($variant = $val,)*
        }

        impl $name {
            /// Returns the ABI v53 `u32` wire discriminant for this variant.
            pub const fn code(self) -> u32 {
                self as u32
            }
        }
    };
}

diag_u32_enum! {
    /// Logical role assigned to a registered OS thread.
    pub enum ThreadRole {
        Unknown => 0,
        QtGui => 1,
        QtRender => 2,
        SessionFrame => 3,
        SessionJob => 4,
        SerenityBuilder => 5,
        PadReader => 6,
        AudioWorker => 7,
        TelemetrySampler => 8,
        LibraryWorker => 9,
        ThemeWorker => 10,
        ConfigWorker => 11,
        UiWorker => 12,
        ToolWorker => 13,
        ScrapeWorker => 14,
        DianashExec => 15,
        Watchdog => 16,
        CrystalWorker => 17,
    }
}

diag_u32_enum! {
    /// Zero-allocation hot-path phase markers recorded in a thread's shared slot.
    pub enum ThreadPhase {
        Idle => 0,
        Running => 1,
        PausedWait => 2,
        WaitingSwap => 3,
        WaitingDeviceTaken => 4,
        WaitingCrystalGate => 5,
        InCoreRunFrame => 6,
        InAudioDrain => 7,
        InRewind => 8,
        InStateSave => 9,
        InStateLoad => 10,
        InResumeSave => 11,
        InPictureWithdraw => 12,
        ClosingJoin => 13,
        QtRenderDraw => 14,
        ShaderCompile => 15,
        DiskIo => 16,
        NetIo => 17,
        SqlBusyWait => 18,
        ShellCommand => 19,
    }
}

diag_u32_enum! {
    /// Subsystem tag attached to flight-recorder entries.
    pub enum Subsystem {
        General => 0,
        Thread => 1,
        Crystal => 2,
        Picture => 3,
        Audio => 4,
        Ui => 5,
        Serenity => 6,
        Library => 7,
        Scrape => 8,
        Dianash => 9,
        Watchdog => 10,
    }
}

diag_u32_enum! {
    /// Severity level attached to flight-recorder entries.
    pub enum Level {
        Trace => 0,
        Debug => 1,
        Info => 2,
        Warn => 3,
        Error => 4,
        Fatal => 5,
    }
}

diag_u32_enum! {
    /// Event kind identifier attached to flight-recorder entries.
    pub enum EventKind {
        Generic => 0,
        ThreadSpawn => 1,
        ThreadExit => 2,
        PhaseChange => 3,
        StallDetected => 4,
        StallRecovered => 5,
        DumpWritten => 6,
        SignalReceived => 7,
        Panic => 8,
        GateWait => 9,
        UiScreen => 10,
        SelfTest => 11,
    }
}

static ACTIVE: OnceLock<Arc<Platform>> = OnceLock::new();
static UI_SHOWN: AtomicU32 = AtomicU32::new(0);
static UI_PREV: AtomicU32 = AtomicU32::new(0);
static UI_FLAGS: AtomicU32 = AtomicU32::new(0);

struct PassiveSlot(Cell<u64>);

impl Drop for PassiveSlot {
    fn drop(&mut self) {
        let token = self.0.replace(0);
        if token != 0 {
            if let Some(platform) = ACTIVE.get() {
                let _ = platform.diag_thread_unregister(token);
            }
            let _ = CURRENT_TOKEN.try_with(|c| {
                if c.get() == token {
                    c.set(0);
                }
            });
        }
    }
}

thread_local! {
    static CURRENT_TOKEN: Cell<u64> = const { Cell::new(0) };
    static CURRENT_PHASE: Cell<(ThreadPhase, u64)> = const { Cell::new((ThreadPhase::Running, 0)) };
    static PASSIVE_SLOT: PassiveSlot = const { PassiveSlot(Cell::new(0)) };
    static PASSIVE_TRIED: Cell<bool> = const { Cell::new(false) };
}

/// Attaches the loaded `Platform` library for process-wide diagnostics calls.
pub fn attach(platform: &Arc<Platform>) {
    let _ = ACTIVE.set(Arc::clone(platform));
}

/// Returns a clone of the attached `Platform` handle, if one has been loaded.
pub fn attached_platform() -> Option<Arc<Platform>> {
    ACTIVE.get().cloned()
}

/// Returns whether a loaded `Platform` library is attached for diagnostics.
pub fn is_attached() -> bool {
    ACTIVE.get().is_some()
}

/// Strips NUL bytes and truncates `name` to a non-empty UTF-8 Linux `comm` of at most 15 bytes.
pub fn os_comm_name(name: &str) -> String {
    let clean: String = name.chars().filter(|&c| c != '\0').collect();
    if clean.is_empty() {
        return "emusen".to_owned();
    }
    if clean.len() <= 15 {
        return clean;
    }
    let mut end = 15;
    while end > 0 && !clean.is_char_boundary(end) {
        end -= 1;
    }
    if end == 0 { "emusen".to_owned() } else { clean[..end].to_owned() }
}

/// Initializes Platform diagnostics, or no-ops cleanly if no platform library is loaded.
pub fn init(flags: u32) -> Result<()> {
    let Some(platform) = ACTIVE.get() else { return Ok(()) };
    platform.diag_init(flags)
}

/// Registers the calling thread in a Platform diagnostics slot, returning `0` when unavailable.
pub fn register_thread(name: &str, role: ThreadRole) -> u64 {
    let Some(platform) = ACTIVE.get() else { return 0 };
    let token = platform.diag_thread_register(name, role).unwrap_or(0);
    if token != 0 {
        let _ = CURRENT_TOKEN.try_with(|c| c.set(token));
        let _ = CURRENT_PHASE.try_with(|c| c.set((ThreadPhase::Running, 0)));
    }
    token
}

/// Lazily registers a passive thread (such as Qt GUI or render threads) at most once with exit cleanup.
pub fn ensure_current_thread(name: &str, role: ThreadRole) -> u64 {
    let existing = CURRENT_TOKEN.try_with(Cell::get).unwrap_or(0);
    if existing != 0 {
        return existing;
    }
    if PASSIVE_TRIED.try_with(Cell::get).unwrap_or(true) {
        return 0;
    }
    if ACTIVE.get().is_none() {
        return 0;
    }
    let _ = PASSIVE_TRIED.try_with(|tried| tried.set(true));
    let token = register_thread(name, role);
    if token != 0 && PASSIVE_SLOT.try_with(|s| s.0.set(token)).is_err() {
        if let Some(platform) = ACTIVE.get() {
            let _ = platform.diag_thread_unregister(token);
        }
        let _ = CURRENT_TOKEN.try_with(|c| {
            if c.get() == token {
                c.set(0);
            }
        });
        return 0;
    }
    token
}

fn resolve_phase_token() -> u64 {
    let token = CURRENT_TOKEN.try_with(Cell::get).unwrap_or(0);
    if token != 0 || PASSIVE_TRIED.try_with(Cell::get).unwrap_or(true) {
        return token;
    }
    let current = std::thread::current();
    ensure_current_thread(current.name().unwrap_or("frontend"), ThreadRole::Unknown)
}

/// Updates an explicit thread slot token's phase and argument.
pub fn set_thread_phase(token: u64, phase: ThreadPhase, arg: u64) -> bool {
    if token == 0 {
        return false;
    }
    let Some(platform) = ACTIVE.get() else { return false };
    platform.diag_thread_phase(token, phase, arg).is_ok()
}

/// Releases a previously registered thread slot token.
pub fn unregister_thread(token: u64) -> bool {
    if token == 0 {
        return false;
    }
    let Some(platform) = ACTIVE.get() else { return false };
    let ok = platform.diag_thread_unregister(token).is_ok();
    let _ = CURRENT_TOKEN.try_with(|c| {
        if c.get() == token {
            c.set(0);
            let _ = PASSIVE_TRIED.try_with(|tried| tried.set(false));
        }
    });
    let _ = PASSIVE_SLOT.try_with(|s| {
        if s.0.get() == token {
            s.0.set(0);
        }
    });
    ok
}

/// Updates the calling thread's phase, lazily registering passive threads at most once when attached.
pub fn set_phase(phase: ThreadPhase, arg: u64) {
    if ACTIVE.get().is_none() {
        return;
    }
    let token = resolve_phase_token();
    if token != 0 {
        let _ = set_thread_phase(token, phase, arg);
        let _ = CURRENT_PHASE.try_with(|c| c.set((phase, arg)));
    }
}

/// RAII guard unregistering a thread slot on normal return or unwind.
pub struct ThreadGuard {
    token: u64,
}

impl ThreadGuard {
    /// Registers the calling thread and returns a guard that unregisters it on drop.
    pub fn register(name: &str, role: ThreadRole) -> Self {
        let _ = PASSIVE_TRIED.try_with(|tried| tried.set(true));
        Self { token: register_thread(name, role) }
    }

    /// Returns the active Platform slot token, or `0` when diagnostics are unattached.
    pub fn token(&self) -> u64 {
        self.token
    }

    /// Updates this guard's thread slot phase and argument.
    pub fn set_phase(&self, phase: ThreadPhase, arg: u64) {
        if self.token != 0 {
            let _ = set_thread_phase(self.token, phase, arg);
            let _ = CURRENT_PHASE.try_with(|c| c.set((phase, arg)));
        }
    }
}

impl Drop for ThreadGuard {
    fn drop(&mut self) {
        if self.token != 0 {
            let _ = unregister_thread(self.token);
            self.token = 0;
        } else {
            let _ = PASSIVE_TRIED.try_with(|tried| tried.set(false));
        }
    }
}

/// RAII phase scope guard restoring the calling thread's previous phase on drop.
pub struct PhaseGuard {
    prev: Option<(u64, ThreadPhase, u64)>,
}

impl Drop for PhaseGuard {
    fn drop(&mut self) {
        if let Some((token, phase, arg)) = self.prev.take() {
            let _ = set_thread_phase(token, phase, arg);
            let _ = CURRENT_PHASE.try_with(|c| c.set((phase, arg)));
        }
    }
}

/// Enters `phase` on the calling thread and restores the previous phase when dropped.
pub fn phase_guard(phase: ThreadPhase, arg: u64) -> PhaseGuard {
    if ACTIVE.get().is_none() {
        return PhaseGuard { prev: None };
    }
    let token = resolve_phase_token();
    if token == 0 {
        return PhaseGuard { prev: None };
    }
    let (prev_phase, prev_arg) = CURRENT_PHASE.try_with(Cell::get).unwrap_or((ThreadPhase::Running, 0));
    let _ = set_thread_phase(token, phase, arg);
    let _ = CURRENT_PHASE.try_with(|c| c.set((phase, arg)));
    PhaseGuard { prev: Some((token, prev_phase, prev_arg)) }
}

/// Spawns a thread deriving its `<= 15 B` OS `comm` from `name` and attaching a `ThreadGuard`.
pub fn spawn_named<T: Send + 'static>(name: impl Into<String>, role: ThreadRole, body: impl FnOnce() -> T + Send + 'static) -> JoinHandle<T> {
    let slot_name = name.into();
    let short_comm = os_comm_name(&slot_name);
    try_spawn_comm(&short_comm, slot_name, role, body).expect("spawn_named failed")
}

/// Spawns a thread with an explicit `<= 15 B` OS `comm`, full `ThreadSlot` name, and `ThreadGuard`.
pub fn spawn_comm<T: Send + 'static>(
    comm: impl AsRef<str>,
    slot_name: impl Into<String>,
    role: ThreadRole,
    body: impl FnOnce() -> T + Send + 'static,
) -> JoinHandle<T> {
    try_spawn_comm(comm, slot_name, role, body).expect("spawn_comm failed")
}

/// Fallible variant of `spawn_comm` returning `io::Result<JoinHandle<T>>`.
pub fn try_spawn_comm<T: Send + 'static>(
    comm: impl AsRef<str>,
    slot_name: impl Into<String>,
    role: ThreadRole,
    body: impl FnOnce() -> T + Send + 'static,
) -> std::io::Result<JoinHandle<T>> {
    let os_name = os_comm_name(comm.as_ref());
    let clean_slot: String = slot_name.into().chars().filter(|&c| c != '\0').collect();
    let registered = if clean_slot.is_empty() { "emusen-worker".to_owned() } else { clean_slot };
    std::thread::Builder::new().name(os_name).spawn(move || {
        let _thread_guard = ThreadGuard::register(&registered, role);
        body()
    })
}

/// Appends one UTF-8 message event to the Platform flight recorder, or no-ops if unattached.
pub fn record(subsystem: Subsystem, level: Level, kind: EventKind, a: u64, b: u64, msg: &str) {
    record_bytes(subsystem, level, kind, a, b, msg.as_bytes());
}

/// Appends one raw byte event to the Platform flight recorder, or no-ops if unattached.
pub fn record_bytes(subsystem: Subsystem, level: Level, kind: EventKind, a: u64, b: u64, msg: &[u8]) {
    let Some(platform) = ACTIVE.get() else { return };
    let _ = platform.diag_record(subsystem, level, kind, a, b, msg);
}

fn merge_screen_flags(current: u32, big_screen: bool, debug_open: bool) -> u32 {
    let mut flags = (current & !(window_flags::BIG_SCREEN | window_flags::DEBUG_OPEN)) | window_flags::ACTIVE;
    if big_screen {
        flags |= window_flags::BIG_SCREEN;
    }
    if debug_open {
        flags |= window_flags::DEBUG_OPEN;
    }
    flags
}

/// Updates active UI screen indices and window flags in the shared diagnostics header.
pub fn set_ui_state(shown_screen: u32, prev_screen: u32, window_flags: u32) {
    UI_SHOWN.store(shown_screen, Ordering::Relaxed);
    UI_PREV.store(prev_screen, Ordering::Relaxed);
    UI_FLAGS.store(window_flags, Ordering::Relaxed);
    let Some(platform) = ACTIVE.get() else { return };
    let _ = platform.diag_set_ui_state(shown_screen, prev_screen, window_flags);
}

/// Updates active UI screens while preserving existing window flags such as `FULLSCREEN`.
pub fn set_ui_screen(shown_screen: u32, prev_screen: u32, big_screen: bool, debug_open: bool) {
    UI_SHOWN.store(shown_screen, Ordering::Relaxed);
    UI_PREV.store(prev_screen, Ordering::Relaxed);
    let prev = UI_FLAGS
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |cur| Some(merge_screen_flags(cur, big_screen, debug_open)))
        .unwrap_or(0);
    let flags = merge_screen_flags(prev, big_screen, debug_open);
    let Some(platform) = ACTIVE.get() else { return };
    let _ = platform.diag_set_ui_state(shown_screen, prev_screen, flags);
}

/// Sets or clears one bit in the shared diagnostics window flags while preserving current screens.
pub fn update_window_flag(flag: u32, enabled: bool) {
    let flags = if enabled {
        UI_FLAGS.fetch_or(flag, Ordering::Relaxed) | flag
    } else {
        UI_FLAGS.fetch_and(!flag, Ordering::Relaxed) & !flag
    };
    let Some(platform) = ACTIVE.get() else { return };
    let _ = platform.diag_set_ui_state(UI_SHOWN.load(Ordering::Relaxed), UI_PREV.load(Ordering::Relaxed), flags);
}

/// Updates PictureFeed counters, drawing thread id, and shader builder phase in shared diagnostics.
#[allow(clippy::too_many_arguments)]
pub fn set_feed_state(
    swaps: u64,
    handed: u64,
    shown: u64,
    dropped: u64,
    repeated: u64,
    last_swap_ns: i64,
    drawing_tid: u64,
    builder_phase: u32,
) {
    let Some(platform) = ACTIVE.get() else { return };
    let _ = platform.diag_set_feed_state(swaps, handed, shown, dropped, repeated, last_swap_ns, drawing_tid, builder_phase);
}

/// Reads the live JSON diagnostics snapshot, returning `Ok(None)` when unattached.
pub fn snapshot(flags: u32) -> Result<Option<Value>> {
    let Some(platform) = ACTIVE.get() else { return Ok(None) };
    platform.diag_snapshot(flags).map(Some)
}

/// Writes a full JSON diagnostic bundle to `path` (or default), returning `Ok(None)` when unattached.
pub fn dump_file(path: Option<&Path>) -> Result<Option<String>> {
    let Some(platform) = ACTIVE.get() else { return Ok(None) };
    platform.diag_dump_file(path).map(Some)
}

impl Platform {
    /// Initializes the Platform diagnostics page, watchdog, and signal hooks (`emusen_diag_init`).
    pub fn diag_init(&self, flags: u32) -> Result<()> {
        self.status(unsafe { self.lib.emusen_diag_init(flags) }.into()).map(drop)
    }

    /// Registers the calling thread in Platform diagnostics (`emusen_diag_thread_register`).
    pub fn diag_thread_register(&self, name: &str, role: ThreadRole) -> Result<u64> {
        let token = self.status(unsafe { self.lib.emusen_diag_thread_register(name.as_ptr(), name.len(), role as u32) })?;
        Ok(token as u64)
    }

    /// Updates a registered thread slot's phase (`emusen_diag_thread_phase`).
    pub fn diag_thread_phase(&self, slot_token: u64, phase: ThreadPhase, arg: u64) -> Result<()> {
        self.status(unsafe { self.lib.emusen_diag_thread_phase(slot_token, phase as u32, arg) }.into()).map(drop)
    }

    /// Releases a registered thread slot (`emusen_diag_thread_unregister`).
    pub fn diag_thread_unregister(&self, slot_token: u64) -> Result<()> {
        self.status(unsafe { self.lib.emusen_diag_thread_unregister(slot_token) }.into()).map(drop)
    }

    /// Appends one entry to the Platform flight recorder (`emusen_diag_record`).
    pub fn diag_record(&self, subsystem: Subsystem, level: Level, kind: EventKind, a: u64, b: u64, msg: &[u8]) -> Result<()> {
        let (ptr, len) = if msg.is_empty() { (std::ptr::null(), 0) } else { (msg.as_ptr(), msg.len()) };
        self.status(unsafe { self.lib.emusen_diag_record(subsystem as u32, level as u32, kind as u32, a, b, ptr, len) }.into())
            .map(drop)
    }

    /// Updates the UI screen and window flags in shared diagnostics (`emusen_diag_set_ui_state`).
    pub fn diag_set_ui_state(&self, shown_screen: u32, prev_screen: u32, window_flags: u32) -> Result<()> {
        self.status(unsafe { self.lib.emusen_diag_set_ui_state(shown_screen, prev_screen, window_flags) }.into())
            .map(drop)
    }

    /// Updates PictureFeed telemetry in shared diagnostics (`emusen_diag_set_feed_state`).
    #[allow(clippy::too_many_arguments)]
    pub fn diag_set_feed_state(
        &self,
        swaps: u64,
        handed: u64,
        shown: u64,
        dropped: u64,
        repeated: u64,
        last_swap_ns: i64,
        drawing_tid: u64,
        builder_phase: u32,
    ) -> Result<()> {
        self.status(
            unsafe {
                self.lib
                    .emusen_diag_set_feed_state(swaps, handed, shown, dropped, repeated, last_swap_ns, drawing_tid, builder_phase)
            }
            .into(),
        )
        .map(drop)
    }

    /// Captures the live stack diagnostics JSON snapshot (`emusen_diag_snapshot`).
    pub fn diag_snapshot(&self, flags: u32) -> Result<Value> {
        let bytes = self
            .read(|out, out_len| unsafe { self.lib.emusen_diag_snapshot(flags, out, out_len) })?
            .unwrap_or_default();
        json("diag_snapshot", &bytes)
    }

    /// Dumps a full diagnostic JSON bundle to `path` or the default directory (`emusen_diag_dump_file`).
    pub fn diag_dump_file(&self, path: Option<&Path>) -> Result<String> {
        let validated = match path {
            Some(p) => {
                let s = p.to_str().ok_or_else(|| {
                    crate::error::status(raw::EMUSEN_PLATFORM_BAD_STRING, "diagnostic dump path is not valid UTF-8".to_owned())
                })?;
                if s.contains('\0') {
                    return Err(crate::error::status(
                        raw::EMUSEN_PLATFORM_BAD_STRING,
                        "diagnostic dump path contains NUL".to_owned(),
                    ));
                }
                Some(s)
            }
            None => None,
        };
        let (ptr, len) = validated.map_or((std::ptr::null(), 0), |s| (s.as_ptr(), s.len()));
        let bytes = self
            .read(|out, out_len| unsafe { self.lib.emusen_diag_dump_file(ptr, len, out, out_len) })?
            .unwrap_or_default();
        string("diag_dump_file", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_comm_name_strips_nuls_and_truncates_to_fifteen_utf8_bytes() {
        assert_eq!(os_comm_name("emu-frame"), "emu-frame");
        assert_eq!(os_comm_name("123456789012345"), "123456789012345");
        assert_eq!(os_comm_name("1234567890123456789"), "123456789012345");
        assert_eq!(os_comm_name("emu\0-frame"), "emu-frame");
        assert_eq!(os_comm_name("\0\0"), "emusen");
        assert_eq!(os_comm_name(""), "emusen");
        // Multi-byte UTF-8 boundary: 14 ASCII bytes + 2-byte char must truncate cleanly to 14 bytes.
        let wide = format!("{}é", "a".repeat(14));
        assert_eq!(os_comm_name(&wide), "a".repeat(14));
        assert!(os_comm_name(&wide).len() <= 15);
    }

    #[test]
    fn unattached_diag_wrappers_gracefully_noop_and_set_os_comm() {
        assert!(!is_attached());
        assert!(attached_platform().is_none());
        assert!(init(INIT_DEFAULT).is_ok());
        assert_eq!(register_thread("unit-noop", ThreadRole::UiWorker), 0);
        set_phase(ThreadPhase::Running, 1);
        let _guard = phase_guard(ThreadPhase::DiskIo, 2);
        record(Subsystem::Ui, Level::Info, EventKind::Generic, 1, 2, "noop");
        set_ui_state(1, 0, window_flags::ACTIVE | window_flags::FULLSCREEN);
        set_ui_screen(2, 1, true, false);
        assert_eq!(UI_FLAGS.load(Ordering::Relaxed), window_flags::ACTIVE | window_flags::FULLSCREEN | window_flags::BIG_SCREEN);
        update_window_flag(window_flags::DEBUG_OPEN, true);
        assert_eq!(
            UI_FLAGS.load(Ordering::Relaxed),
            window_flags::ACTIVE | window_flags::FULLSCREEN | window_flags::BIG_SCREEN | window_flags::DEBUG_OPEN
        );
        update_window_flag(window_flags::DEBUG_OPEN, false);
        assert_eq!(UI_FLAGS.load(Ordering::Relaxed), window_flags::ACTIVE | window_flags::FULLSCREEN | window_flags::BIG_SCREEN);
        set_feed_state(1, 1, 1, 0, 0, 100, 0, builder_phase::IDLE);
        assert_eq!(snapshot(0).unwrap(), None);
        assert_eq!(dump_file(None).unwrap(), None);

        let seen = spawn_named("very-long-frontend\0-worker-name", ThreadRole::UiWorker, || {
            std::thread::current().name().unwrap_or_default().to_owned()
        })
        .join()
        .unwrap();
        assert_eq!(seen, "very-long-front");
        assert!(seen.len() <= 15);
    }
}
