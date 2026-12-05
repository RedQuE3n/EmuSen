//! The deferred walk in bands of rows, one on the presenter and the rest on helper threads, each band a walker of its own. See Mars_Native.md §6.11.

use std::cell::UnsafeCell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};

use super::walker::{Pass, Walker};
use super::{Job, Picture, Rasters, View, box_average, compose_band, write_device_and_compose_band, write_device_picture_band};

/// `Vi.MinimumBandRows`: a band shorter than this is not worth its hand-over.
const MINIMUM_BAND_ROWS: i32 = 32;
const MAXIMUM_BANDS: usize = 8;

/// `Vi.Bands`: a quarter of the processors, one to four, as C# takes it; `EMUSEN_MARSRT_SCAN_BANDS` sets it for a process, one to eight.
pub fn default_bands() -> usize {
    static BANDS: OnceLock<usize> = OnceLock::new();
    *BANDS.get_or_init(|| {
        if let Some(n) = std::env::var("EMUSEN_MARSRT_SCAN_BANDS").ok().and_then(|v| v.parse::<usize>().ok()) {
            return n.clamp(1, MAXIMUM_BANDS);
        }
        (thread::available_parallelism().map_or(1, |n| n.get()) / 4).clamp(1, 4)
    })
}

const IDLE: u32 = 0;
const SUBMITTED: u32 = 1;
const DONE: u32 = 2;
const STOP: u32 = 3;

/// One band's payload, holding disjoint slices kept alive by the presenter until `DONE`.
enum Kind {
    Walk {
        pass: *const Pass<'static>,
        chunk: *mut u8,
        len: usize,
        at: usize,
        length: usize,
        from: i32,
        to: i32,
    },
    DevicePicture {
        picture: Picture,
        chunk: *mut u8,
        len: usize,
        at: usize,
        length: usize,
        raster_width: i32,
        words: *const u32,
        words_len: usize,
        from: i32,
        to: i32,
    },
    DeviceAndCompose {
        picture: Picture,
        raster_chunk: *mut u8,
        frame_chunk: *mut u8,
        row_bytes: usize,
        repeat: usize,
        words: *const u32,
        words_len: usize,
        y_from: usize,
        y_to: usize,
    },
    BoxAverage {
        source: *const u8,
        source_len: usize,
        source_width: usize,
        side: usize,
        into: *mut u8,
        into_len: usize,
    },
    Compose {
        raster: *const u8,
        frame: *mut u8,
        row_bytes: usize,
        repeat: usize,
        rows: usize,
    },
}

/// One band handed to a helper, alive until the helper signals `DONE`.
struct Task {
    kind: Kind,
    /// A test's hold: the helper waits here, before its rows, until the flag is set.
    #[cfg(test)]
    hold: Option<Arc<std::sync::atomic::AtomicBool>>,
}

/// A helper's slot: the presenter owns it at `IDLE` and `DONE`, the helper at `SUBMITTED`; each hands it over with a Release.
struct Slot {
    state: AtomicU32,
    task: UnsafeCell<Option<Task>>,
    fault: UnsafeCell<Option<Box<dyn std::any::Any + Send>>>,
}

// SAFETY: `task` and `fault` are touched only by the side `state` names, after an Acquire of the other side's Release; the pointers in a task
// name the presenter's pass and a raster chunk no other band holds, both alive until the presenter has seen `DONE`.
unsafe impl Sync for Slot {}
unsafe impl Send for Slot {}

struct Helper {
    slot: Arc<Slot>,
    thread: Option<JoinHandle<()>>,
}

/// The presenter's helpers, started as a walk first asks for them and stopped with the presenter.
#[derive(Default)]
pub(super) struct Bands {
    helpers: Vec<Helper>,
    /// How many bands the last walk took.
    pub last: usize,
}

/// A band the presenter waits for, for tests: which band, and the flag that releases it.
#[cfg(test)]
pub(super) type Hold = Option<(usize, Arc<std::sync::atomic::AtomicBool>)>;

impl Bands {
    fn band_count(rows: i32, count: usize) -> usize {
        (rows / MINIMUM_BAND_ROWS).clamp(1, count.clamp(1, MAXIMUM_BANDS) as i32) as usize
    }

    fn run_bands(&mut self, bands: usize, mut task_for: impl FnMut(usize) -> Task, own: impl FnOnce()) {
        while self.helpers.len() < bands - 1 {
            self.helpers.push(Helper::start(self.helpers.len() + 1));
        }
        let mut tasks: [Option<Task>; MAXIMUM_BANDS] = [const { None }; MAXIMUM_BANDS];
        for (slot, b) in tasks[..bands - 1].iter_mut().zip(1..bands) {
            *slot = Some(task_for(b));
        }
        for (helper, slot) in self.helpers[..bands - 1].iter_mut().zip(&mut tasks[..bands - 1]) {
            helper.submit(slot.take().expect("prepared band task"));
        }
        let mine = catch_unwind(AssertUnwindSafe(own));
        let mut fault = mine.err();
        for helper in &mut self.helpers[..bands - 1] {
            if let Some(panic) = helper.wait() {
                fault.get_or_insert(panic);
            }
        }
        if let Some(panic) = fault {
            resume_unwind(panic);
        }
    }

    fn split_raster<'a>(raster: &'a mut [u8], bands: usize, mut byte_start: impl FnMut(usize) -> usize) -> (&'a mut [u8], [usize; MAXIMUM_BANDS + 1], [(*mut u8, usize); MAXIMUM_BANDS]) {
        let length = raster.len();
        let mut starts = [0usize; MAXIMUM_BANDS + 1];
        for (b, slot) in starts.iter_mut().enumerate().take(bands + 1) {
            *slot = if b == 0 { 0 } else if b == bands { length } else { byte_start(b) };
        }
        let (own, mut rest) = raster.split_at_mut(starts[1]);
        let mut helper_chunks = [(std::ptr::null_mut::<u8>(), 0usize); MAXIMUM_BANDS];
        for b in 1..bands {
            let (chunk, tail) = rest.split_at_mut(starts[b + 1] - starts[b]);
            helper_chunks[b - 1] = (chunk.as_mut_ptr(), chunk.len());
            rest = tail;
        }
        (own, starts, helper_chunks)
    }

    /// `Vi.Walk`'s bands: the rows split into `count` runs, the first walked here and each other on a helper, and every one finished before this returns.
    #[allow(clippy::too_many_arguments)]
    pub fn walk(&mut self, walker: &mut Walker, count: usize, job: &Job, view: View, scaled: Option<View>, rasters: &mut Rasters, #[cfg(test)] hold: Hold) {
        let pass = Pass::new(job, view, scaled);
        let rows = pass.picture.rows;
        let bands = Self::band_count(rows, count);
        self.last = bands;
        if bands == 1 {
            walker.walk(job, view, scaled, rasters);
            return;
        }
        rasters.output_scale = job.scale();
        let raster = rasters.at(job.scale());
        let length = raster.len();

        // Band b is rows [rows·b/n, rows·(b+1)/n), and its chunk starts at its first row's line, where the band before it stops writing.
        let first_row = |b: usize| (rows as i64 * b as i64 / bands as i64) as i32;
        let (own, starts, helper_chunks) = Self::split_raster(raster, bands, |b| (pass.line(first_row(b)) * 4).clamp(0, length as i64) as usize);

        // SAFETY: the pass outlives every task, since each helper is waited for in `run_bands` before this frame returns or unwinds.
        let erased = (&pass as *const Pass).cast::<Pass<'static>>();
        self.run_bands(
            bands,
            |b| {
                let (chunk, len) = helper_chunks[b - 1];
                Task {
                    kind: Kind::Walk { pass: erased, chunk, len, at: starts[b], length, from: first_row(b), to: first_row(b + 1) },
                    #[cfg(test)]
                    hold: hold.as_ref().filter(|(band, _)| *band == b).map(|(_, flag)| flag.clone()),
                }
            },
            || walker.band(&pass, own, 0, length, 0, first_row(1)),
        );
    }

    /// Writes the device's scanned picture into disjoint raster row bands across helpers.
    pub fn write_device_picture(&mut self, count: usize, picture: &Picture, raster: &mut [u8], raster_width: i32, words: &[u32]) {
        let splittable = picture.stride > 0 && picture.columns <= picture.stride;
        let bands = if splittable { Self::band_count(picture.rows, count) } else { 1 };
        self.last = bands;
        let length = raster.len();
        if bands == 1 {
            write_device_picture_band(picture, raster, 0, length, raster_width, words, 0, picture.rows);
            return;
        }
        let first_row = |b: usize| (picture.rows as i64 * b as i64 / bands as i64) as i32;
        let line = |row: i32| picture.top as i64 * picture.stride as i64 + picture.left as i64 + if picture.lower { raster_width as i64 } else { 0 } + picture.stride as i64 * row as i64;
        let (own, starts, helper_chunks) = Self::split_raster(raster, bands, |b| (line(first_row(b)) * 4).clamp(0, length as i64) as usize);
        let (picture_val, words_ptr, words_len) = (*picture, words.as_ptr(), words.len());
        self.run_bands(
            bands,
            |b| {
                let (chunk, len) = helper_chunks[b - 1];
                Task {
                    kind: Kind::DevicePicture { picture: picture_val, chunk, len, at: starts[b], length, raster_width, words: words_ptr, words_len, from: first_row(b), to: first_row(b + 1) },
                    #[cfg(test)]
                    hold: None,
                }
            },
            || write_device_picture_band(&picture_val, own, 0, length, raster_width, words, 0, first_row(1)),
        );
    }

    /// Writes the device's picture into `raster` and composes `compose_rows` into `frame` in one banded pass.
    #[allow(clippy::too_many_arguments)]
    pub fn write_device_and_compose(&mut self, count: usize, picture: &Picture, raster: &mut [u8], raster_width: usize, words: &[u32], compose_rows: usize, repeat: usize, frame: &mut [u8]) {
        let row_bytes = raster_width * 4;
        let bands = Self::band_count(compose_rows as i32, count);
        self.last = bands;
        if bands == 1 {
            write_device_and_compose_band(picture, &mut raster[..compose_rows * row_bytes], frame, row_bytes, repeat, words, 0, compose_rows);
        } else {
            let first_y = |b: usize| compose_rows * b / bands;
            let own_rows = first_y(1);
            let (own_raster, mut raster_rest) = raster[..compose_rows * row_bytes].split_at_mut(own_rows * row_bytes);
            let (own_frame, mut frame_rest) = frame.split_at_mut(own_rows * repeat * row_bytes);
            let mut helper_pairs = [(std::ptr::null_mut::<u8>(), std::ptr::null_mut::<u8>()); MAXIMUM_BANDS];
            for b in 1..bands {
                let rows = first_y(b + 1) - first_y(b);
                let (rc, rt) = raster_rest.split_at_mut(rows * row_bytes);
                let (fc, ft) = frame_rest.split_at_mut(rows * repeat * row_bytes);
                helper_pairs[b - 1] = (rc.as_mut_ptr(), fc.as_mut_ptr());
                raster_rest = rt;
                frame_rest = ft;
            }
            let (picture_val, words_ptr, words_len) = (*picture, words.as_ptr(), words.len());
            self.run_bands(
                bands,
                |b| {
                    let (raster_chunk, frame_chunk) = helper_pairs[b - 1];
                    Task {
                        kind: Kind::DeviceAndCompose { picture: picture_val, raster_chunk, frame_chunk, row_bytes, repeat, words: words_ptr, words_len, y_from: first_y(b), y_to: first_y(b + 1) },
                        #[cfg(test)]
                        hold: None,
                    }
                },
                || write_device_and_compose_band(&picture_val, own_raster, own_frame, row_bytes, repeat, words, 0, own_rows),
            );
        }
        // Write any picture rows that fall below `compose_rows` into the raster without touching `frame`.
        let step = picture.stride as usize / raster_width;
        let first_pic_y = picture.top as usize * step + picture.lower as usize;
        if picture.rows > 0 && first_pic_y + (picture.rows as usize - 1) * step >= compose_rows {
            let tail_row = if compose_rows <= first_pic_y { 0 } else { (compose_rows - first_pic_y).div_ceil(step) };
            if (tail_row as i32) < picture.rows {
                let length = raster.len();
                write_device_picture_band(picture, raster, 0, length, raster_width as i32, words, tail_row as i32, picture.rows);
            }
        }
    }

    /// Averages `source` into `into` across output-row bands.
    pub fn box_average(&mut self, count: usize, source: &[u8], source_width: usize, side: usize, into: &mut [u8]) {
        let width = source_width / side;
        let lines = into.len() / (width * 4);
        let src_line_bytes = side * source_width * 4;
        let dst_line_bytes = width * 4;
        let source = &source[..lines * src_line_bytes];
        let bands = Self::band_count(lines as i32, count);
        if bands == 1 {
            box_average(source, source_width, side, into);
            return;
        }
        let first_line = |b: usize| lines * b / bands;
        let own_lines = first_line(1);
        let (own, mut into_rest) = into.split_at_mut(own_lines * dst_line_bytes);
        let mut helper_chunks = [(std::ptr::null_mut::<u8>(), 0usize); MAXIMUM_BANDS];
        for b in 1..bands {
            let n = first_line(b + 1) - first_line(b);
            let (chunk, tail) = into_rest.split_at_mut(n * dst_line_bytes);
            helper_chunks[b - 1] = (chunk.as_mut_ptr(), chunk.len());
            into_rest = tail;
        }
        self.run_bands(
            bands,
            |b| {
                let y0 = first_line(b);
                let y1 = first_line(b + 1);
                let src = &source[y0 * src_line_bytes..y1 * src_line_bytes];
                let (into_ptr, into_len) = helper_chunks[b - 1];
                Task {
                    kind: Kind::BoxAverage { source: src.as_ptr(), source_len: src.len(), source_width, side, into: into_ptr, into_len },
                    #[cfg(test)]
                    hold: None,
                }
            },
            || box_average(&source[..own_lines * src_line_bytes], source_width, side, own),
        );
    }

    /// Composes `rows` raster lines into `frame` with opaque alpha across disjoint row bands.
    pub fn compose(&mut self, count: usize, raster: &[u8], frame: &mut [u8], row_bytes: usize, repeat: usize, rows: usize) {
        let (raster, frame) = (&raster[..rows * row_bytes], &mut frame[..rows * repeat * row_bytes]);
        let bands = Self::band_count(rows as i32, count);
        if bands == 1 {
            compose_band(raster, frame, row_bytes, repeat, rows);
            return;
        }
        let first_row = |b: usize| rows * b / bands;
        let own_rows = first_row(1);
        let (own, mut frame_rest) = frame.split_at_mut(own_rows * repeat * row_bytes);
        let mut helper_chunks = [std::ptr::null_mut::<u8>(); MAXIMUM_BANDS];
        for b in 1..bands {
            let n = first_row(b + 1) - first_row(b);
            let (chunk, tail) = frame_rest.split_at_mut(n * repeat * row_bytes);
            helper_chunks[b - 1] = chunk.as_mut_ptr();
            frame_rest = tail;
        }
        self.run_bands(
            bands,
            |b| {
                let r0 = first_row(b);
                let r1 = first_row(b + 1);
                let src = &raster[r0 * row_bytes..r1 * row_bytes];
                Task {
                    kind: Kind::Compose { raster: src.as_ptr(), frame: helper_chunks[b - 1], row_bytes, repeat, rows: r1 - r0 },
                    #[cfg(test)]
                    hold: None,
                }
            },
            || compose_band(&raster[..own_rows * row_bytes], own, row_bytes, repeat, own_rows),
        );
    }
}

impl Helper {
    fn start(index: usize) -> Helper {
        let slot = Arc::new(Slot { state: AtomicU32::new(IDLE), task: UnsafeCell::new(None), fault: UnsafeCell::new(None) });
        let theirs = slot.clone();
        let thread = thread::Builder::new().name(format!("MarsRT scan band {index}")).spawn(move || serve(&theirs)).expect("a scan band's thread could not start");
        Helper { slot, thread: Some(thread) }
    }

    fn submit(&mut self, task: Task) {
        // SAFETY: the slot is the presenter's at IDLE, until the Release below hands it over.
        unsafe { *self.slot.task.get() = Some(task) };
        self.slot.state.store(SUBMITTED, Release);
        if let Some(t) = &self.thread {
            t.thread().unpark();
        }
    }

    /// The band finished: its panic, if it raised one.
    fn wait(&mut self) -> Option<Box<dyn std::any::Any + Send>> {
        let mut spins = 0u32;
        while self.slot.state.load(Acquire) != DONE {
            if spins < 64 {
                std::hint::spin_loop();
            } else {
                thread::yield_now();
            }
            spins = spins.saturating_add(1);
        }
        // SAFETY: at DONE the slot is the presenter's again, after the Acquire above.
        let fault = unsafe { (*self.slot.fault.get()).take() };
        self.slot.state.store(IDLE, Relaxed);
        fault
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.slot.state.store(STOP, Release);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

fn serve(slot: &Slot) {
    let mut walker = Walker::default();
    let mut spins = 0u32;
    loop {
        match slot.state.load(Acquire) {
            SUBMITTED => {
                // SAFETY: at SUBMITTED the slot is this thread's, after the Acquire above.
                let task = unsafe { (*slot.task.get()).take() }.expect("a submitted band holds its task");
                #[cfg(test)]
                if let Some(flag) = &task.hold {
                    while !flag.load(Acquire) {
                        thread::yield_now();
                    }
                }
                let ran = catch_unwind(AssertUnwindSafe(|| match task.kind {
                    Kind::Walk { pass, chunk, len, at, length, from, to } => {
                        // SAFETY: the presenter keeps the pass alive and this chunk unshared until DONE.
                        let (pass, chunk) = unsafe { (&*pass, std::slice::from_raw_parts_mut(chunk, len)) };
                        walker.band(pass, chunk, at, length, from, to);
                    }
                    Kind::DevicePicture { picture, chunk, len, at, length, raster_width, words, words_len, from, to } => {
                        // SAFETY: the presenter keeps words and this raster chunk alive and disjoint until DONE.
                        let (chunk, words) = unsafe { (std::slice::from_raw_parts_mut(chunk, len), std::slice::from_raw_parts(words, words_len)) };
                        write_device_picture_band(&picture, chunk, at, length, raster_width, words, from, to);
                    }
                    Kind::DeviceAndCompose { picture, raster_chunk, frame_chunk, row_bytes, repeat, words, words_len, y_from, y_to } => {
                        let rows = y_to - y_from;
                        // SAFETY: the presenter keeps words, raster_chunk and frame_chunk alive and disjoint until DONE.
                        let (rc, fc, words) = unsafe {
                            (
                                std::slice::from_raw_parts_mut(raster_chunk, rows * row_bytes),
                                std::slice::from_raw_parts_mut(frame_chunk, rows * repeat * row_bytes),
                                std::slice::from_raw_parts(words, words_len),
                            )
                        };
                        write_device_and_compose_band(&picture, rc, fc, row_bytes, repeat, words, y_from, y_to);
                    }
                    Kind::BoxAverage { source, source_len, source_width, side, into, into_len } => {
                        // SAFETY: the presenter keeps source and into alive and disjoint until DONE.
                        let (src, dst) = unsafe { (std::slice::from_raw_parts(source, source_len), std::slice::from_raw_parts_mut(into, into_len)) };
                        box_average(src, source_width, side, dst);
                    }
                    Kind::Compose { raster, frame, row_bytes, repeat, rows } => {
                        // SAFETY: the presenter keeps raster and frame alive and disjoint until DONE.
                        let (src, dst) = unsafe { (std::slice::from_raw_parts(raster, rows * row_bytes), std::slice::from_raw_parts_mut(frame, rows * repeat * row_bytes)) };
                        compose_band(src, dst, row_bytes, repeat, rows);
                    }
                }));
                // The test's flag goes before the slot is handed back, so nothing of the task outlives the band.
                #[cfg(test)]
                drop(task);
                // SAFETY: still this thread's until the Release below.
                unsafe { *slot.fault.get() = ran.err() };
                slot.state.store(DONE, Release);
                spins = 64;
            }
            STOP => return,
            _ if spins > 0 => {
                spins -= 1;
                std::hint::spin_loop();
            }
            _ => thread::park(),
        }
    }
}
