//! Shared-page lifecycle, clock/TID primitives, signal/panic handlers, and watchdog loop.

use super::layout::{DiagSharedPage, EventKind, Level, Subsystem, ThreadRole, zero_page};
use super::report::{write_latest_json, write_stall_and_latest};
use super::snapshot::{detect_stalls, snapshot_current};
use super::threads::{ThreadGuard, record, touch_current_heartbeat};
use super::{
    DEFAULT_STALL_THRESHOLD_MS, DIAG_INIT_NO_SIGNALS, DIAG_INIT_NO_WATCHDOG, DIAG_MAGIC, DIAG_PAGE_SIZE, DIAG_VERSION,
    MAX_RETAINED_FILES, THREAD_SLOT_COUNT, WATCHDOG_TICK_MS,
};
use std::cell::Cell;
use std::ffi::c_void;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU64, AtomicU8, Ordering, fence};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static FALLBACK_PAGE: DiagSharedPage = zero_page();
static ACTIVE_PAGE_PTR: AtomicPtr<DiagSharedPage> = AtomicPtr::new(std::ptr::null_mut());
static PAGE_INIT: OnceLock<PageStorage> = OnceLock::new();
static WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);
static SIGNALS_INSTALLED: Once = Once::new();
static PANIC_HOOK_INSTALLED: Once = Once::new();
static PANIC_HOOK_LOCK: Mutex<()> = Mutex::new(());
static PIPE_RD: AtomicI32 = AtomicI32::new(-1);
static PIPE_WR: AtomicI32 = AtomicI32::new(-1);
pub(super) static DUMP_SEQ: AtomicU64 = AtomicU64::new(0);
static STALL_THRESHOLD_MS: AtomicU64 = AtomicU64::new(DEFAULT_STALL_THRESHOLD_MS);
pub(super) static LAST_DUMP_PATH: Mutex<Option<String>> = Mutex::new(None);

#[cfg(target_os = "linux")]
pub(super) const FATAL_SIGNALS: [libc::c_int; 5] = [libc::SIGABRT, libc::SIGSEGV, libc::SIGBUS, libc::SIGFPE, libc::SIGILL];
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
    pub(super) static CURRENT_TOKEN: Cell<u64> = const { Cell::new(0) };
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

pub(super) fn write_atomic_bytes<const N: usize>(dst: &[AtomicU8; N], src: &[u8]) -> usize {
    let n = src.len().min(N);
    for (i, b) in src[..n].iter().enumerate() {
        dst[i].store(*b, Ordering::Relaxed);
    }
    for slot in &dst[n..] {
        slot.store(0, Ordering::Relaxed);
    }
    n
}

pub(super) fn read_atomic_str<const N: usize>(src: &[AtomicU8; N], max_len: Option<usize>) -> String {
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

pub(super) fn encode_token(slot_idx: usize, generation: u32) -> u64 {
    ((u64::from(generation)) << 16) | ((slot_idx as u64) + 1)
}

pub(super) fn decode_token(token: u64) -> Option<(usize, u32)> {
    let low = (token & 0xFFFF) as usize;
    if low == 0 || low > THREAD_SLOT_COUNT {
        return None;
    }
    Some((low - 1, (token >> 16) as u32))
}

pub(super) fn init_page_fields(page: &DiagSharedPage) {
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

pub(super) fn process_alive(pid: u32) -> bool {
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

pub(super) fn parse_pid_from_name(name: &str, prefix: &str, suffix: &str) -> Option<u32> {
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

pub(super) fn prune_matching(dir: &Path, prefix: &str, suffix: &str, keep: usize) {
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

pub(super) fn ensure_page() -> &'static DiagSharedPage {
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
pub(super) extern "C" fn handle_sigusr1(_sig: libc::c_int) {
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
