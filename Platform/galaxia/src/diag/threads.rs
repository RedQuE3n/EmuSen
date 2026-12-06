//! Thread slot registry, RAII phase guards, flight-recorder appends, and subsystem probes.

use super::layout::{
    CrystalGateState, DiagSharedPage, EventKind, Level, Subsystem, ThreadPhase, ThreadRole, ThreadSlot,
};
use super::runtime::{
    CURRENT_TOKEN, current_os_tid, decode_token, encode_token, ensure_page, mono_now_ns, read_atomic_str,
    write_atomic_bytes,
};
use super::snapshot::read_self_comm;
use super::{FLIGHT_RING_MASK, run_flags, slot_state};
use std::cell::Cell;
use std::sync::atomic::{Ordering, fence};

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

pub(super) fn crystal_gate_run_state_into(gate: &CrystalGateState, session_id: u32, frame_tid: u64, flags: u32, now_ns: u64) {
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
