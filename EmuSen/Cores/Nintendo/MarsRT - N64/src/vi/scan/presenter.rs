//! The deferred walk's thread: one job at a time, handed over and back by a state word, never shared. See Mars_Native.md §5.6.5.

use std::cell::UnsafeCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release, SeqCst};
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use super::bands::Bands;
use super::{Capture, Job, Rasters, SharedPictures, Walker, compose_from};

/// One deferred scan: what it walks, over what, into which raster and frame; everything it touches travels with it.
pub(super) struct Work {
    pub job: Option<Job>,
    pub capture: Capture,
    pub rasters: Rasters,
    pub walker: Walker,
    pub frame: Vec<u8>,
    pub rows: usize,
    pub serrate: bool,
    pub repeat_rows: bool,
    pub average: i32,
    /// The device's part: whether the raster is the device's while it averages, what the last walk showed, and the device's pictures to wait for (Mars_Gpu.md §14, §15).
    pub device_raster: bool,
    pub shown_from_device: bool,
    pub pictures: SharedPictures,
    pub shown: (u32, u32, u32),
    pub fault: Option<String>,
    /// How long the presenter took over it, walk and composition.
    pub nanos: i64,
    /// How many bands the walk is split into (Mars_Native.md §6.11).
    pub bands: usize,
    /// How many it was split into, zero when nothing was walked here.
    pub walked_in: usize,
    #[cfg(test)]
    pub hold: super::Hold,
}

impl Work {
    /// `Walk` over the capture, or the device's picture, then `Compose`, as the pool item of `PresentDeferred` runs them.
    fn run(&mut self, pool: &mut Bands) {
        pool.last = 0;
        if let Some(job) = self.job {
            let averaging = super::effective_averaging(job.scale(), self.average);
            if self.capture.device_scanned && !self.device_raster && averaging == 1 {
                let pictures = self.pictures.as_deref().expect("a device scanned");
                self.shown_from_device = false;
                self.shown = super::walk_device_and_compose(pool, self.bands, &mut self.rasters, &job, self.rows, self.serrate, self.repeat_rows, pictures, &mut self.frame);
                self.walked_in = pool.last;
                return;
            }
            let scaled = (job.scale() > 1).then(|| self.capture.scaled_view());
            #[cfg(test)]
            let hold = self.hold.clone();
            #[cfg(not(test))]
            let hold = ();
            self.shown_from_device = super::walk(&mut self.walker, Some((pool, self.bands, hold)), &mut self.rasters, &job, self.capture.view(), scaled, self.capture.device_scanned, self.device_raster, self.pictures.as_deref());
        }
        self.walked_in = pool.last;
        self.shown = compose_from(&mut self.rasters, self.rows, self.serrate, self.repeat_rows, self.average, self.shown_from_device, self.pictures.as_deref(), &mut self.frame, Some((pool, self.bands)));
    }
}

const IDLE: u32 = 0;
const SUBMITTED: u32 = 1;
const DONE: u32 = 2;
const STOP: u32 = 3;

/// The job's slot: the machine's thread owns it at `IDLE` and `DONE`, the presenter at `SUBMITTED`; each hands it over with a Release.
struct Slot {
    state: AtomicU32,
    waiting: AtomicBool,
    done_lock: Mutex<()>,
    done_cv: Condvar,
    work: UnsafeCell<Option<Box<Work>>>,
}

// SAFETY: `work` is touched only by the side `state` names, after an Acquire of the other side's Release.
unsafe impl Sync for Slot {}

pub(super) struct Presenter {
    slot: Arc<Slot>,
    thread: Option<JoinHandle<()>>,
    out: bool,
    /// The joins that found the job unfinished, and how long they waited for it.
    pub waits: i64,
    pub waited_nanos: i64,
}

impl Presenter {
    pub fn start() -> Presenter {
        let slot = Arc::new(Slot { state: AtomicU32::new(IDLE), waiting: AtomicBool::new(false), done_lock: Mutex::new(()), done_cv: Condvar::new(), work: UnsafeCell::new(None) });
        let theirs = slot.clone();
        let thread = thread::Builder::new().name("MarsRT presenter".into()).spawn(move || serve(&theirs)).expect("the presenter thread could not start");
        Presenter { slot, thread: Some(thread), out: false, waits: 0, waited_nanos: 0 }
    }

    pub fn submit(&mut self, work: Box<Work>) {
        assert!(!self.out, "a deferred walk is already out");
        // SAFETY: the slot is this thread's at IDLE, until the Release below hands it over.
        unsafe { *self.slot.work.get() = Some(work) };
        self.slot.state.store(SUBMITTED, Release);
        self.out = true;
        if let Some(t) = &self.thread {
            t.thread().unpark();
        }
    }

    /// The job out, once finished; none when none is out.
    pub fn take(&mut self) -> Option<Box<Work>> {
        if !self.out {
            return None;
        }
        if self.slot.state.load(Acquire) != DONE {
            let started = Instant::now();
            for _ in 0..64 {
                if self.slot.state.load(Acquire) == DONE {
                    break;
                }
                std::hint::spin_loop();
            }
            if self.slot.state.load(Acquire) != DONE {
                let mut guard = self.slot.done_lock.lock().unwrap_or_else(|e| e.into_inner());
                self.slot.waiting.store(true, SeqCst);
                while self.slot.state.load(SeqCst) != DONE {
                    guard = self.slot.done_cv.wait(guard).unwrap_or_else(|e| e.into_inner());
                }
                self.slot.waiting.store(false, Relaxed);
            }
            self.waits += 1;
            self.waited_nanos += started.elapsed().as_nanos() as i64;
        }
        // SAFETY: at DONE the slot is this thread's again, after the Acquire above.
        let work = unsafe { (*self.slot.work.get()).take() };
        self.slot.state.store(IDLE, Relaxed);
        self.out = false;
        work
    }

    pub fn busy(&self) -> bool {
        self.out
    }
}

impl Drop for Presenter {
    fn drop(&mut self) {
        let _ = self.take();
        self.slot.state.store(STOP, Release);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

fn serve(slot: &Slot) {
    let mut pool = Bands::default();
    loop {
        match slot.state.load(Acquire) {
            SUBMITTED => {
                // SAFETY: at SUBMITTED the slot is this thread's, after the Acquire above.
                let mut work = unsafe { (*slot.work.get()).take() }.expect("a submitted slot holds its job");
                let started = Instant::now();
                if let Err(panic) = catch_unwind(AssertUnwindSafe(|| work.run(&mut pool))) {
                    let message = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()));
                    work.fault = Some(message.unwrap_or_default());
                }
                work.nanos = started.elapsed().as_nanos() as i64;
                // SAFETY: still this thread's until the Release below.
                unsafe { *slot.work.get() = Some(work) };
                slot.state.store(DONE, SeqCst);
                if slot.waiting.load(SeqCst) {
                    let _guard = slot.done_lock.lock().unwrap_or_else(|e| e.into_inner());
                    slot.done_cv.notify_one();
                }
            }
            STOP => return,
            _ => thread::park(),
        }
    }
}
