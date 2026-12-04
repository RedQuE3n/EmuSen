//! The game picture's feed (EmuSen_Qt.md §1.8): the newest frame a frame thread handed over, advanced into a Serenity
//! chain and drawn in place on the render thread, where `GamePicture` asks for it; and each swap's time, the display
//! clock the frame thread paces by. Chains are compiled off the render thread and swapped in on it without stalling.

use emusen_kit_qt::picture::{Feed, Picture};
use emusen_platform_client::diag::{self, builder_phase, ThreadPhase, ThreadRole};
use emusen_platform_client::serenity::{Chain, Device};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

fn current_os_tid() -> u64 {
    #[cfg(target_os = "linux")]
    {
        let tid = unsafe { libc::syscall(libc::SYS_gettid) };
        if tid > 0 {
            return tid as u64;
        }
    }
    0
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a frame's picture lies: its pixels in `Frame::rgba`, the newest picture a machine took through its lend on the
/// device, or a slot of the machine's ring; a lend or a ring is the platform library's, by its address.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Pixels,
    Lent(usize),
    Ring { ring: usize, slot: u32, value: u64 },
}

/// One frame: its picture's shape and where it lies; its pixel buffer is kept and refilled, never made per frame.
#[derive(Default)]
pub struct Frame {
    pub rgba: Vec<u8>,
    pub width: i32,
    pub height: i32,
    pub row_repeat: i32,
    pub serial: u64,
    pub source: Source,
}

/// What the render thread counted, read by anyone.
#[derive(Default)]
pub struct Counts {
    /// Swaps seen.
    pub swaps: AtomicU64,
    /// Frames handed over by a frame thread.
    pub handed: AtomicU64,
    /// Frames handed over and drawn.
    pub shown: AtomicU64,
    /// Of those, the frames drawn from a machine's lend and from its ring.
    pub shown_lent: AtomicU64,
    pub shown_ring: AtomicU64,
    /// The core's serial of the frame drawn last, which a read-back of the picture is compared with.
    pub shown_serial: AtomicU64,
    /// Frames handed over that a newer one replaced before any draw.
    pub dropped: AtomicU64,
    /// Swaps while running at which no new frame had come since the last.
    pub repeated: AtomicU64,
    /// The last swap's time, steady-clock nanoseconds.
    pub last_swap: AtomicI64,
}

/// Pending frame slot and clear request shared between frame and render threads.
#[derive(Default)]
struct Newest {
    frame: Frame,
    pending: bool,
    clear: bool,
}

/// What the frame thread and the render thread share.
struct Shared {
    /// The newest frame handed over and not yet drawn.
    newest: Mutex<Newest>,
    /// Incremented when `withdraw` or `clear_current` cancels pending draws.
    clear_epoch: AtomicU64,
    /// The swaps and the frames taken by a draw, for a frame thread to wait on, with their one condition.
    swaps: Mutex<u64>,
    taken: Mutex<u64>,
    swapped: Condvar,
    counts: Counts,
    /// Whether a frame thread is running, for `repeated`.
    running: AtomicBool,
    /// Held by a draw from taking the newest frame to its end, so a withdrawal can wait it out.
    drawing: Mutex<()>,
    /// Off-render-thread chain compiler and ready-chain handoff.
    builder: Arc<Builder>,
    /// The folder built-in filters' presets are written under.
    presets: PathBuf,
    /// Parameter values asked for over the chain's own, set by the next draw without building it again.
    live: Mutex<Vec<(String, f32)>>,
    /// The parameters the chain drawn last declares, by id, for a lever to know whether it is set live.
    declared: Mutex<Vec<String>>,
    /// Active OS thread ID currently inside `draw()`, or `0` when idle.
    drawing_tid: AtomicU64,
}

fn publish_feed_diag(shared: &Shared) {
    let c = &shared.counts;
    diag::set_feed_state(
        c.swaps.load(Ordering::Relaxed),
        c.handed.load(Ordering::Relaxed),
        c.shown.load(Ordering::Relaxed),
        c.dropped.load(Ordering::Relaxed),
        c.repeated.load(Ordering::Relaxed),
        c.last_swap.load(Ordering::Relaxed),
        shared.drawing_tid.load(Ordering::Relaxed),
        shared.builder.phase.load(Ordering::Relaxed),
    );
}

struct DrawingDiagGuard<'a> {
    shared: &'a Shared,
    _phase: diag::PhaseGuard,
}

impl<'a> DrawingDiagGuard<'a> {
    fn enter(shared: &'a Shared) -> Self {
        shared.drawing_tid.store(current_os_tid(), Ordering::Relaxed);
        let phase = diag::phase_guard(ThreadPhase::QtRenderDraw, 0);
        publish_feed_diag(shared);
        Self { shared, _phase: phase }
    }
}

impl Drop for DrawingDiagGuard<'_> {
    fn drop(&mut self) {
        self.shared.drawing_tid.store(0, Ordering::Relaxed);
        publish_feed_diag(self.shared);
    }
}

/// A preset document and the uniforms the chain is given over the preset's values.
#[derive(Clone, Debug, Default, PartialEq)]
struct Through {
    preset: Vec<u8>,
    uniforms: Vec<(String, f32)>,
}

/// The render thread's own: the chain and the frame it last advanced from.
struct Render {
    through: Through,
    chain: Option<Chain>,
    generation: u64,
    /// The chain's parameters and the values it was last given, in its order.
    values: Vec<(String, f32)>,
    current: Frame,
    advanced: bool,
    /// Whether `current` came since it was last advanced into a chain, so a chain built again over it counts no new frame.
    fresh: bool,
    fresh_since_swap: bool,
    problem: Option<String>,
}

/// Coalescing queue for off-render-thread chain builds; displaced chains retire to the render thread.
struct BuilderQueue<C> {
    last_queued: Option<Through>,
    pending: Option<Through>,
    building: Option<Through>,
    ready: Option<(Through, std::result::Result<(C, Vec<(String, f32)>), String>)>,
    retired: Vec<C>,
    has_worker: bool,
    stop: bool,
}

impl<C> BuilderQueue<C> {
    fn new(initial: &Through) -> Self {
        let initial = (!initial.preset.is_empty()).then(|| initial.clone());
        Self { last_queued: initial.clone(), pending: initial, building: None, ready: None, retired: Vec::new(), has_worker: false, stop: false }
    }

    fn enqueue(&mut self, next: Through) -> bool {
        if next.preset.is_empty() || self.last_queued.as_ref() == Some(&next) {
            return false;
        }
        self.last_queued = Some(next.clone());
        self.pending = Some(next);
        true
    }

    fn take_next(&mut self) -> Option<Through> {
        let next = self.pending.take()?;
        self.building = Some(next.clone());
        Some(next)
    }

    fn finish(&mut self, target: Through, result: std::result::Result<(C, Vec<(String, f32)>), String>) {
        self.building = None;
        if let Some((_, Ok((old, _)))) = self.ready.take() {
            self.retired.push(old);
        }
        self.ready = Some((target, result));
    }

    fn take_for_render(&mut self, swap_allowed: bool) -> (Vec<C>, Option<(Through, std::result::Result<(C, Vec<(String, f32)>), String>)>) {
        let retired = std::mem::take(&mut self.retired);
        let ready = if swap_allowed { self.ready.take() } else { None };
        (retired, ready)
    }
}

struct Builder {
    device: Arc<Device>,
    state: Mutex<BuilderQueue<Chain>>,
    wake: Condvar,
    phase: AtomicU32,
}

fn builder_loop(builder: Arc<Builder>) {
    loop {
        let target = {
            let mut st = locked(&builder.state);
            loop {
                if st.stop {
                    return;
                }
                if let Some(next) = st.take_next() {
                    builder.phase.store(builder_phase::BUILDING, Ordering::Relaxed);
                    break next;
                }
                if st.ready.is_none() {
                    builder.phase.store(builder_phase::IDLE, Ordering::Relaxed);
                }
                diag::set_phase(ThreadPhase::Idle, 0);
                st = builder.wake.wait(st).unwrap_or_else(PoisonError::into_inner);
            }
        };
        diag::set_phase(ThreadPhase::ShaderCompile, 0);
        let result = build(&builder.device, &target).map_err(|e| e.to_string());
        let mut st = locked(&builder.state);
        st.finish(target, result);
        builder.phase.store(
            if st.pending.is_some() { builder_phase::QUEUED } else { builder_phase::READY },
            Ordering::Relaxed,
        );
        builder.wake.notify_all();
    }
}

/// A feed `GamePicture` names by its address, and the handle a frame thread hands frames to.
pub struct PictureFeed {
    feed: Box<Feed>,
    context: Box<Context>,
    builder_thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for PictureFeed {
    fn drop(&mut self) {
        {
            let mut st = locked(&self.context.shared.builder.state);
            st.stop = true;
            self.context.shared.builder.wake.notify_all();
        }
        if let Some(handle) = self.builder_thread.take() {
            let _ = handle.join();
        }
    }
}

struct Context {
    // Dropped before `shared` so `render.chain` releases Vulkan resources before `builder.device`.
    render: Mutex<Render>,
    shared: Arc<Shared>,
}

/// The frame thread's side: hand a frame over, wait for a swap.
#[derive(Clone)]
pub struct Handoff {
    shared: Arc<Shared>,
}

impl PictureFeed {
    /// A feed drawing through `preset` (a document Serenity's preset readers give) on `device`; the presets of the
    /// filters asked for later are written under `presets`.
    pub fn new(device: Arc<Device>, preset: Vec<u8>, presets: PathBuf) -> PictureFeed {
        let through = Through { preset, uniforms: Vec::new() };
        let initial_phase = if through.preset.is_empty() { builder_phase::IDLE } else { builder_phase::QUEUED };
        let builder = Arc::new(Builder {
            device,
            state: Mutex::new(BuilderQueue::new(&through)),
            wake: Condvar::new(),
            phase: AtomicU32::new(initial_phase),
        });
        let worker_builder = builder.clone();
        let builder_thread = diag::try_spawn_comm("emu-shd-build", "serenity-builder", ThreadRole::SerenityBuilder, move || builder_loop(worker_builder)).ok();
        locked(&builder.state).has_worker = builder_thread.is_some();
        let shared = Arc::new(Shared {
            newest: Mutex::default(),
            clear_epoch: AtomicU64::new(0),
            swaps: Mutex::new(0),
            taken: Mutex::new(0),
            swapped: Condvar::new(),
            counts: Counts::default(),
            running: AtomicBool::new(false),
            drawing: Mutex::new(()),
            builder,
            presets,
            live: Mutex::default(),
            declared: Mutex::default(),
            drawing_tid: AtomicU64::new(0),
        });
        let render = Render {
            through,
            chain: None,
            generation: 0,
            values: Vec::new(),
            current: Frame::default(),
            advanced: false,
            fresh: false,
            fresh_since_swap: false,
            problem: None,
        };
        let context = Box::new(Context { render: Mutex::new(render), shared });
        let pointer = std::ptr::from_ref::<Context>(&context).cast_mut().cast::<c_void>();
        let feed = Box::new(Feed { context: pointer, draw, swapped });
        PictureFeed { feed, context, builder_thread }
    }

    /// The number `GamePicture.feed` takes.
    pub fn address(&self) -> u64 {
        self.feed.address()
    }

    pub fn handoff(&self) -> Handoff {
        Handoff { shared: self.context.shared.clone() }
    }

    /// The device the feed draws on, which the window adopted.
    pub fn device(&self) -> Arc<Device> {
        self.context.shared.builder.device.clone()
    }

    /// The hand-off and the device of the feed a `GamePicture.feed` number names: the one way a QML-made model reaches
    /// the picture the window adopted, since QML hands an element no Rust value (EmuSen_Qt.md §1.8.2).
    ///
    /// # Safety
    /// `address` is zero or a live `PictureFeed`'s `address()`.
    pub unsafe fn at(address: u64) -> Option<(Handoff, Arc<Device>)> {
        let feed = unsafe { (address as *const Feed).as_ref() }?;
        let context = unsafe { &*feed.context.cast::<Context>() };
        Some((Handoff { shared: context.shared.clone() }, context.shared.builder.device.clone()))
    }

    pub fn counts(&self) -> &Counts {
        &self.context.shared.counts
    }

    /// The last failure the render thread met, if any.
    pub fn problem(&self) -> Option<String> {
        locked(&self.context.render).problem.clone()
    }
}

impl Handoff {
    /// The frame thread's newest frame: its buffer swapped with the one waiting, so neither side copies or allocates.
    pub fn hand_over(&self, frame: &mut Frame) {
        let mut newest = locked(&self.shared.newest);
        self.shared.counts.handed.fetch_add(1, Ordering::Relaxed);
        if newest.pending {
            self.shared.counts.dropped.fetch_add(1, Ordering::Relaxed);
        }
        std::mem::swap(&mut newest.frame, frame);
        newest.pending = true;
        newest.clear = false;
    }

    /// Clears pending and retained frames so closed sessions never render stale frames.
    pub fn clear_current(&self) {
        {
            let mut newest = locked(&self.shared.newest);
            newest.pending = false;
            newest.frame.source = Source::Pixels;
            newest.frame.width = 0;
            newest.frame.height = 0;
            newest.clear = true;
        }
        self.shared.clear_epoch.fetch_add(1, Ordering::Release);
        let _st = locked(&self.shared.builder.state);
        self.shared.builder.wake.notify_all();
    }

    /// Clears pending and retained frames and waits out any active draw so machine resources may be freed.
    pub fn withdraw(&self) {
        self.clear_current();
        drop(locked(&self.shared.drawing));
    }

    /// Waits for the next swap after `seen`, at most `bound`; the swaps' count.
    pub fn wait_swap(&self, seen: u64, bound: Duration) -> u64 {
        let swaps = locked(&self.shared.swaps);
        let (swaps, _) = self.shared.swapped.wait_timeout_while(swaps, bound, |n| *n <= seen).unwrap_or_else(PoisonError::into_inner);
        *swaps
    }

    /// Waits until a draw has taken more than `seen` frames, at most `bound`; the frames taken.
    pub fn wait_taken(&self, seen: u64, bound: Duration) -> u64 {
        let taken = locked(&self.shared.taken);
        let (taken, _) = self.shared.swapped.wait_timeout_while(taken, bound, |n| *n <= seen).unwrap_or_else(PoisonError::into_inner);
        *taken
    }

    pub fn taken(&self) -> u64 {
        *locked(&self.shared.taken)
    }

    pub fn swaps(&self) -> u64 {
        *locked(&self.shared.swaps)
    }

    /// Swaps, frames drawn, frames dropped and swaps repeated, so far.
    pub fn counted(&self) -> [u64; 4] {
        let c = &self.shared.counts;
        [
            c.swaps.load(Ordering::Relaxed),
            c.shown.load(Ordering::Relaxed),
            c.dropped.load(Ordering::Relaxed),
            c.repeated.load(Ordering::Relaxed),
        ]
    }

    /// Frames drawn so far.
    pub fn shown(&self) -> u64 {
        self.shared.counts.shown.load(Ordering::Relaxed)
    }

    pub fn last_swap(&self) -> i64 {
        self.shared.counts.last_swap.load(Ordering::Relaxed)
    }

    /// The picture drawn through `preset` from the next draw, `uniforms` set over the preset's values; nothing changes
    /// when it is what the chain draws through already. A picture from a ring, whose slot is given back once drawn, is
    /// drawn through it from the next frame (EmuSen_Qt.md §1.8.10).
    pub fn draw_through(&self, preset: Vec<u8>, uniforms: Vec<(String, f32)>) {
        let mut st = locked(&self.shared.builder.state);
        if st.enqueue(Through { preset, uniforms }) {
            self.shared.builder.phase.store(builder_phase::QUEUED, Ordering::Relaxed);
            self.shared.builder.wake.notify_all();
        }
    }

    /// A parameter of the chain drawn set to `value` from the next draw, with no chain built again: false, and nothing
    /// asked, when the chain declares no parameter `id` (EmuSen_Qt.md §1.8.10).
    pub fn set_value(&self, id: &str, value: f32) -> bool {
        if !locked(&self.shared.declared).iter().any(|d| d == id) {
            return false;
        }
        let mut live = locked(&self.shared.live);
        live.retain(|(d, _)| d != id);
        live.push((id.to_owned(), value));
        true
    }

    /// The parameters the chain drawn last declares, by id.
    pub fn declared(&self) -> Vec<String> {
        locked(&self.shared.declared).clone()
    }

    /// The folder the filters' presets are written under.
    pub fn presets(&self) -> &Path {
        &self.shared.presets
    }

    /// Whether a frame thread runs, so that a swap with no new frame counts as a repeat.
    pub fn set_running(&self, running: bool) {
        self.shared.running.store(running, Ordering::Relaxed);
    }
}

/// Waits for `serenity-builder` outside `drawing` and `render`, waking early if `clear_epoch` advances.
fn wait_for_ready<C>(
    state: &Mutex<BuilderQueue<C>>,
    wake: &Condvar,
    clear_epoch: &AtomicU64,
    start_epoch: u64,
    running: bool,
    no_chain: bool,
    initial_through: Option<Through>,
) {
    let mut st = locked(state);
    if let Some(through) = initial_through {
        if st.ready.is_none() && st.pending.is_none() && st.building.is_none() && st.enqueue(through) {
            wake.notify_all();
        }
    }
    let cancelled = || clear_epoch.load(Ordering::Acquire) != start_epoch;
    let should_wait = !st.stop
        && !cancelled()
        && (st.pending.is_some() || st.building.is_some())
        && (!running || (no_chain && st.ready.is_none()));
    let _shader_wait = should_wait.then(|| diag::phase_guard(ThreadPhase::ShaderCompile, 0));
    if !running {
        st = wake
            .wait_while(st, |s| !s.stop && !cancelled() && (s.pending.is_some() || s.building.is_some()))
            .unwrap_or_else(PoisonError::into_inner);
    } else if no_chain && st.ready.is_none() {
        st = wake
            .wait_while(st, |s| !s.stop && !cancelled() && s.ready.is_none() && (s.pending.is_some() || s.building.is_some()))
            .unwrap_or_else(PoisonError::into_inner);
    }
    drop(st);
}

/// `Feed::draw`: the newest frame advanced into the chain, the chain made first if it is not, every pass drawn.
extern "C" fn draw(context: *mut c_void, width: i32, height: i32, out: *mut Picture) -> i32 {
    diag::ensure_current_thread("qt-render", ThreadRole::QtRender);
    // SAFETY: the context is the feed's own, alive while an item names the feed.
    let context = unsafe { &*context.cast::<Context>() };
    // Wait for shader builds before acquiring `drawing` or holding `render` across compilation.
    let plan = {
        let start_epoch = context.shared.clear_epoch.load(Ordering::Acquire);
        let render = locked(&context.render);
        let newest = locked(&context.shared.newest);
        let has_frame = if newest.pending {
            newest.frame.width > 0
        } else if newest.clear {
            false
        } else {
            render.current.width > 0
        };
        if !has_frame {
            None
        } else {
            let swap_allowed = newest.pending || !(matches!(render.current.source, Source::Ring { .. }) && render.advanced);
            let need_initial = render.chain.is_none() && render.problem.is_none() && !render.through.preset.is_empty();
            Some((start_epoch, swap_allowed, render.chain.is_none(), need_initial.then(|| render.through.clone())))
        }
    };
    if let Some((start_epoch, true, no_chain, initial_through)) = plan {
        let builder = &context.shared.builder;
        let running = context.shared.running.load(Ordering::Relaxed);
        let has_worker = locked(&builder.state).has_worker;
        if !has_worker {
            let target = {
                let mut st = locked(&builder.state);
                if st.pending.is_some() || (no_chain && st.ready.is_none() && initial_through.is_some()) {
                    st.take_next().or(initial_through)
                } else {
                    None
                }
            };
            if let Some(target) = target {
                let _shader_build = diag::phase_guard(ThreadPhase::ShaderCompile, 0);
                let result = build(&builder.device, &target).map_err(|e| e.to_string());
                locked(&builder.state).finish(target, result);
            }
        } else {
            wait_for_ready(&builder.state, &builder.wake, &context.shared.clear_epoch, start_epoch, running, no_chain, initial_through);
        }
    }
    let _drawing = locked(&context.shared.drawing);
    let _draw_diag = DrawingDiagGuard::enter(&context.shared);
    let mut render = locked(&context.render);
    let render = &mut *render;
    {
        let mut newest = locked(&context.shared.newest);
        if newest.clear {
            newest.clear = false;
            render.current.source = Source::Pixels;
            render.current.width = 0;
            render.current.height = 0;
            render.advanced = false;
            render.fresh = false;
        }
        if newest.pending {
            std::mem::swap(&mut newest.frame, &mut render.current);
            newest.pending = false;
            render.advanced = false;
            render.fresh = true;
            *locked(&context.shared.taken) += 1;
            context.shared.swapped.notify_all();
        }
    }
    if render.current.width <= 0 {
        return 0;
    }
    let ring = matches!(render.current.source, Source::Ring { .. });
    let swap_allowed = !(ring && render.advanced);
    let (retired, ready) = locked(&context.shared.builder.state).take_for_render(swap_allowed);
    drop(retired);
    if let Some((built_through, built)) = ready {
        match built {
            Ok((chain, values)) => {
                *locked(&context.shared.declared) = values.iter().map(|(id, _)| id.clone()).collect();
                locked(&context.shared.live).clear();
                render.chain = Some(chain);
                render.through = built_through;
                render.values = values;
                render.generation = render.generation.wrapping_add(1);
                render.advanced = false;
                render.problem = None;
            }
            Err(e) => {
                render.through = built_through;
                render.problem = Some(e);
                if render.chain.is_none() {
                    return -1;
                }
            }
        }
    }
    let Some(chain) = render.chain.as_mut() else {
        return if render.problem.is_some() { -1 } else { 0 };
    };
    let live = std::mem::take(&mut *locked(&context.shared.live));
    if !live.is_empty() {
        for (id, value) in live {
            if let Some(held) = render.values.iter_mut().find(|(d, _)| *d == id) {
                held.1 = value;
            }
        }
        let values: Vec<f32> = render.values.iter().map(|(_, v)| *v).collect();
        if let Err(e) = chain.set_parameters(&values) {
            render.problem = Some(e.to_string());
        }
    }
    if !render.advanced {
        if let Err(e) = advance(chain, &render.current) {
            // A picture that would not advance is not tried again, so no later draw reads a lend or ring it named.
            render.current.width = 0;
            render.problem = Some(e.to_string());
            return -1;
        }
        render.advanced = true;
        if !std::mem::take(&mut render.fresh) {
            return show(chain, width, height, render.generation, out, &mut render.problem);
        }
        render.fresh_since_swap = true;
        let counts = &context.shared.counts;
        counts.shown.fetch_add(1, Ordering::Relaxed);
        counts.shown_serial.store(render.current.serial, Ordering::Relaxed);
        match render.current.source {
            Source::Lent(_) => counts.shown_lent.fetch_add(1, Ordering::Relaxed),
            Source::Ring { .. } => counts.shown_ring.fetch_add(1, Ordering::Relaxed),
            Source::Pixels => 0,
        };
    }
    show(chain, width, height, render.generation, out, &mut render.problem)
}

/// The chain for a preset, its uniforms set over the preset's values where its passes declare them, and the values
/// it was given.
fn build(device: &Arc<Device>, through: &Through) -> emusen_platform_client::Result<(Chain, Vec<(String, f32)>)> {
    let mut chain = Chain::new(device, &through.preset)?;
    let mut parameters = chain.parameters()?;
    if parameters.iter().any(|(id, _)| through.uniforms.iter().any(|(u, _)| u == id)) {
        for (id, value) in &mut parameters {
            if let Some((_, given)) = through.uniforms.iter().find(|(u, _)| u == id) {
                *value = *given;
            }
        }
        let values: Vec<f32> = parameters.iter().map(|(_, v)| *v).collect();
        chain.set_parameters(&values)?;
    }
    Ok((chain, parameters))
}

/// Every pass drawn for a view of `width` by `height`, the picture handed to GamePicture.
fn show(chain: &mut Chain, width: i32, height: i32, generation: u64, out: *mut Picture, problem: &mut Option<String>) -> i32 {
    match chain.draw(width, height) {
        Ok(drawn) => {
            // SAFETY: GamePicture passes its own picture to fill.
            unsafe {
                *out = Picture {
                    image: drawn.image,
                    width: drawn.width,
                    height: drawn.height,
                    format: drawn.format,
                    layout: drawn.layout,
                    generation,
                }
            };
            1
        }
        Err(e) => {
            *problem = Some(e.to_string());
            -1
        }
    }
}

/// A frame into the chain from where its picture lies.
fn advance(chain: &mut Chain, frame: &Frame) -> emusen_platform_client::Result<()> {
    match frame.source {
        Source::Pixels => chain.advance(&frame.rgba, frame.width, frame.height, frame.row_repeat),
        // SAFETY: the frame thread names a lend or ring of its machine and frees the machine only after `withdraw`.
        Source::Lent(lend) => NonNull::new(lend as *mut c_void).map_or(Ok(()), |lend| unsafe { chain.advance_lent(lend) }.map(drop)),
        Source::Ring { ring, slot, value } => NonNull::new(ring as *mut c_void)
            .map_or(Ok(()), |ring| unsafe { chain.advance_ring(ring, slot, value, frame.width, frame.height) }),
    }
}

/// `Feed::swapped`: the display clock's tick, counted, and a frame thread waiting on it woken.
extern "C" fn swapped(context: *mut c_void, nanoseconds: i64) {
    // SAFETY: as in `draw`.
    let context = unsafe { &*context.cast::<Context>() };
    let shared = &context.shared;
    shared.counts.swaps.fetch_add(1, Ordering::Relaxed);
    shared.counts.last_swap.store(nanoseconds, Ordering::Relaxed);
    {
        let mut render = locked(&context.render);
        if shared.running.load(Ordering::Relaxed) && !std::mem::take(&mut render.fresh_since_swap) {
            shared.counts.repeated.fetch_add(1, Ordering::Relaxed);
        }
    }
    *locked(&shared.swaps) += 1;
    publish_feed_diag(shared);
    shared.swapped.notify_all();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn through(name: &[u8]) -> Through {
        Through { preset: name.to_vec(), uniforms: Vec::new() }
    }

    #[test]
    fn builder_queue_coalesces_retires_unconsumed_and_defers_ring_swap() {
        let a = through(b"a");
        let b = through(b"b");
        let c = through(b"c");
        let mut q: BuilderQueue<u32> = BuilderQueue::new(&a);
        assert!(!q.enqueue(a.clone()), "identical preset is not re-queued");
        assert_eq!(q.take_next(), Some(a.clone()));
        assert!(q.enqueue(b.clone()));
        assert!(q.enqueue(c.clone()), "rapid updates coalesce to the newest preset");
        assert!(q.enqueue(a.clone()), "switching back to an earlier preset still queues");
        q.finish(a.clone(), Ok((1, Vec::new())));
        assert_eq!(q.take_next(), Some(a.clone()));
        q.finish(a.clone(), Ok((2, Vec::new())));
        let (retired, blocked) = q.take_for_render(false);
        assert_eq!(retired, vec![1], "displaced unconsumed chain retires to render thread");
        assert!(blocked.is_none(), "ring frame swap waits until next frame arrives");
        let (retired2, ready) = q.take_for_render(true);
        assert!(retired2.is_empty());
        assert!(matches!(ready, Some((t, Ok((2, _)))) if t == a));
    }

    #[test]
    fn builder_queue_rejects_empty_preset_and_tracks_worker_flag() {
        let empty = through(b"");
        let mut q: BuilderQueue<u32> = BuilderQueue::new(&empty);
        assert!(!q.has_worker);
        assert_eq!(q.take_next(), None);
        assert!(!q.enqueue(empty));
        q.has_worker = true;
        let valid = through(b"preset");
        assert!(q.enqueue(valid.clone()));
        assert_eq!(q.take_next(), Some(valid.clone()));
        assert_eq!(q.building, Some(valid.clone()));
        q.finish(valid, Ok((7, Vec::new())));
        assert_eq!(q.building, None);
        assert!(q.ready.is_some());
    }

    #[test]
    fn builder_wait_wakes_immediately_on_clear_epoch_without_blocking() {
        let preset = through(b"slow-crt");
        let mut q: BuilderQueue<u32> = BuilderQueue::new(&preset);
        q.has_worker = true;
        assert_eq!(q.take_next(), Some(preset));
        let state = Arc::new(Mutex::new(q));
        let wake = Arc::new(Condvar::new());
        let clear_epoch = Arc::new(AtomicU64::new(0));
        let entered = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));

        let worker = std::thread::spawn({
            let (state, wake, clear_epoch, entered, done) = (state.clone(), wake.clone(), clear_epoch.clone(), entered.clone(), done.clone());
            move || {
                entered.store(true, Ordering::Release);
                wait_for_ready(&state, &wake, &clear_epoch, 0, false, true, None);
                done.store(true, Ordering::Release);
            }
        });
        while !entered.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(15));
        assert!(!done.load(Ordering::Acquire), "draw waits while shader is compiling");

        let started = std::time::Instant::now();
        clear_epoch.fetch_add(1, Ordering::Release);
        {
            let _guard = locked(&state);
            wake.notify_all();
        }
        worker.join().unwrap();
        assert!(done.load(Ordering::Acquire));
        assert!(started.elapsed() < Duration::from_millis(250), "clear_epoch cancels wait promptly");
    }
}
