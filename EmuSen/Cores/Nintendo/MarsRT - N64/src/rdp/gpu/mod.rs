//! The multiple's shading on a compute device: the host walks and bins rows, the device shades them, with the C# path's five SPIR-V
//! binaries byte for byte, its 64 by 1 tiles, its pending walk and its device average. C#'s `GpuRasteriser.cs`. See Mars_Gpu.md §5, §13,
//! §14 and §15, and Mars_Native.md §6.4.

mod record;

use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicU64, AtomicUsize};
use std::sync::atomic::Ordering::{Acquire, Release};
use std::sync::{Arc, Condvar, Mutex};

#[cfg(test)]
use emusen_gpu::Submission;
use emusen_gpu::{Commands, GpuBuffer, GpuProgram, Handed, PictureOut, Where};
pub use emusen_gpu::{AHEAD, GpuDevice, Lent, Pending};

/// The compiled shaders beside the crate, compiled from the `.comp` beside each, which WiseMan holds equal - see Mars_Gpu.md §2.
pub mod shaders {
    pub const SHADE: &[u8] = include_bytes!("../../../shaders/shade.spv");
    pub const SCAN: &[u8] = include_bytes!("../../../shaders/scan.spv");
    pub const CLEAR: &[u8] = include_bytes!("../../../shaders/clear.spv");
    pub const AVERAGE: &[u8] = include_bytes!("../../../shaders/average.spv");
    pub const ADD: &[u8] = include_bytes!("../../../shaders/add.spv");
}

pub const TILE_WIDTH: usize = 64;
pub const TILE_HEIGHT: usize = 1;
/// Maximum serial pixels per single-invocation dispatch so no batch approaches GPU watchdog timeouts.
const SERIAL_BATCH_PIXELS: usize = 65_536;
const PAST_Z_ZERO: u32 = u32::MAX - 2;
const PAST_Z_FIFTEEN: u32 = u32::MAX - 1;
const PAST_Z_STORED: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PendingPastZ {
    #[default]
    Stored,
    Copy(u32),
    Zero,
    Fifteen,
}
pub const PRIMITIVE_WORDS: usize = 80;
pub const ROW_WORDS: usize = 25;
/// A snapshot of four kilobytes of texture memory packed two 16-bit words per u32, plus eight 4-word tiles.
pub const TEXTURE_MEMORY_WORDS: usize = 1024;
pub const TILE_WORDS: usize = 32;
pub const MAX_SPANS: usize = 65535;
const ARENA_FLUSH_BYTES: usize = 4 << 20;
/// Largest possible N64 RGBA output frame (640*4 by 576*4 pixels).
const MAX_DEVICE_PICTURE_BYTES: u64 = (640 * 4 * 576 * 4 * 4) as u64;

pub const SCAN_WIDE: u32 = 1;
pub const SCAN_RESAMPLE: u32 = 2;
pub const SCAN_DIVOT: u32 = 4;
pub const SCAN_DITHER: u32 = 8;
pub const SCAN_GAMMA: u32 = 16;
pub const SCAN_RASTER: u32 = 32;

/// `shade.comp`'s push constants, in its order.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Push {
    image_word: u32,
    width: u32,
    pixel_words: u32,
    memory_words: u32,
    tile_x0: u32,
    tile_y0: u32,
    tiles_wide: u32,
    tiles_high: u32,
    image_odd: u32,
    row_count: u32,
    past_z_word: u32,
    prim_base: u32,
    row_base: u32,
    tile_off_base: u32,
    tile_row_base: u32,
    tmem_base: u32,
    tile_base: u32,
}

/// What the VI's walk needs to know about one scan, as `scan.comp` reads it (Mars_Gpu.md §13), and where it lands in the raster at the
/// multiple for a walk into it (§15).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ScanParameters {
    pub origin: u32,
    pub width: u32,
    pub source_bytes: u32,
    pub flags: u32,
    pub start_x: u32,
    pub step_x: u32,
    pub start_y: u32,
    pub step_y: u32,
    pub rows: u32,
    pub columns: u32,
    pub anti_alias: u32,
    pub raster_pixels: u32,
    pub line_base: u32,
    pub stride: u32,
    pub first_column: i32,
    pub last_column: i32,
    pub unused: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ClearPush {
    count: u32,
    pixels: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AveragePush {
    width: u32,
    side: u32,
    columns: u32,
    rows: u32,
    repeat: u32,
    alpha_or: u32,
}

/// One device-resident picture slot and its timeline sync metadata.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HandedPicture {
    pub buffer: u64,
    pub ready: u64,
    pub slot: usize,
    pub value: u64,
    pub width: u32,
    pub height: u32,
}

/// Batch, serial-carry, and scan counters for the GPU rasteriser.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counters {
    pub flushes: i64,
    pub serial_flushes: i64,
    pub rows_shaded: i64,
    pub serial_rows_shaded: i64,
    pub primitives_not_shaded: i64,
    pub columns_past_the_width: i64,
    pub scans: i64,
}

/// Host and device twins of one input, grown together.
#[derive(Default)]
struct Staged {
    host: Option<GpuBuffer>,
    device: Option<GpuBuffer>,
}

/// What last read a staging slot's inputs and its descriptor set of the shading program, and so must finish before the slot is staged again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Held {
    #[default]
    Free,
    Ahead,
    Pending,
}

/// A picture the device wrote into a host buffer, read by the presenter's thread once the pending submission is done.
#[derive(Default)]
pub struct HostPicture {
    buffer: Option<GpuBuffer>,
    pixels: usize,
}

/// What the presenter's thread reaches: the pending submission to wait for, host pictures, and lent device picture handoff.
pub struct Pictures {
    pub pending: Arc<Pending>,
    pub scanned: [Mutex<HostPicture>; 2],
    scanned_slot: AtomicUsize,
    pub averaged: Mutex<HostPicture>,
    pub readback: Mutex<HostPicture>,
    device_picture: Mutex<Option<HandedPicture>>,
    told: AtomicU64,
    asked: AtomicU64,
    submitted: AtomicU64,
    sleep: Mutex<()>,
    woken: Condvar,
}

impl Pictures {
    fn new(pending: Arc<Pending>) -> Pictures {
        Pictures {
            pending,
            scanned: [Mutex::new(HostPicture::default()), Mutex::new(HostPicture::default())],
            scanned_slot: AtomicUsize::new(0),
            averaged: Mutex::new(HostPicture::default()),
            readback: Mutex::new(HostPicture::default()),
            device_picture: Mutex::new(None),
            told: AtomicU64::new(0),
            asked: AtomicU64::new(0),
            submitted: AtomicU64::new(0),
            sleep: Mutex::new(()),
            woken: Condvar::new(),
        }
    }

    /// Records the newest timeline value told to the host so `PictureOut` waits on `done` before reusing its slot.
    pub fn tell(&self, value: u64) {
        self.told.fetch_max(value, Release);
    }

    /// Returns the newest device-resident picture once the recorder has submitted it, without waiting for the GPU fence.
    pub fn handed_picture(&self) -> Option<HandedPicture> {
        self.wait_submitted();
        *self.device_picture.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Reads the on-demand host readback of a device-resident picture once the recorder has completed it.
    pub fn readback(&self, read: impl FnOnce(&[u8])) {
        self.wait_submitted();
        let picture = self.readback.lock().unwrap_or_else(|e| e.into_inner());
        read(picture.buffer.as_ref().map_or(&[][..], |b| &b.slice::<u8>()[..picture.pixels]));
    }

    /// One more piece of device work handed to the device's thread, which the pictures now wait for; the machine's thread's alone.
    pub fn ask(&self) {
        self.asked.fetch_add(1, Release);
    }

    /// The device's thread has submitted one piece of the work handed to it; the lock taken between the count and the notice keeps a sleeper from missing it.
    pub fn submit(&self) {
        self.submitted.fetch_add(1, Release);
        self.wake();
    }

    /// Nothing handed over will be submitted, since the device's thread has ended or failed: a reader goes on, and the fault is raised elsewhere.
    pub fn abandon(&self) {
        self.submitted.fetch_max(self.asked.load(Acquire), Release);
        self.wake();
    }

    fn wake(&self) {
        drop(self.sleep.lock().unwrap_or_else(|e| e.into_inner()));
        self.woken.notify_all();
    }

    /// Returns once every piece of work handed to the device's thread so far has been submitted.
    pub fn wait_submitted(&self) {
        let asked = self.asked.load(Acquire);
        if self.submitted.load(Acquire) >= asked {
            return;
        }
        let mut sleeping = self.sleep.lock().unwrap_or_else(|e| e.into_inner());
        while self.submitted.load(Acquire) < asked {
            sleeping = self.woken.wait(sleeping).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// `ScannedPicture`: the last scan's picture, one word a pixel, once the device's thread has submitted it and the device has finished it.
    pub fn scanned(&self, read: impl FnOnce(&[u32])) {
        self.wait_submitted();
        self.pending.wait();
        let slot = self.scanned_slot.load(Acquire);
        let picture = self.scanned[slot].lock().unwrap_or_else(|e| e.into_inner());
        read(picture.buffer.as_ref().map_or(&[][..], |b| &b.slice::<u32>()[..picture.pixels]));
    }

    /// `AveragedRaster`: the averaged raster, once the device's thread has submitted it and the device has finished it.
    pub fn averaged(&self, read: impl FnOnce(&[u32])) {
        self.wait_submitted();
        self.pending.wait();
        let picture = self.averaged.lock().unwrap_or_else(|e| e.into_inner());
        read(picture.buffer.as_ref().map_or(&[][..], |b| &b.slice::<u32>()[..picture.pixels]));
    }
}

/// A scan's device work, carried to the drain's device thread and run there at the target word.
pub enum DeviceWork {
    Scan(ScanParameters),
    Raster { width: usize, height: usize, side: usize, seed: Vec<u8>, clear: bool, spans: Vec<u32>, walk: bool, scan: ScanParameters, compose: Option<(usize, usize)> },
    HandPicture { width: u32, height: u32 },
    ReadbackPicture { slot: usize, bytes: usize },
}

impl DeviceWork {
    pub fn run(&self, gpu: &mut GpuRasteriser) {
        match self {
            DeviceWork::Scan(scan) => gpu.scan_out(scan),
            DeviceWork::Raster { width, height, side, seed, clear, spans, walk, scan, compose } => gpu.scan_into_raster_composed(*width, *height, *side, seed, *clear, spans, *walk, scan, *compose),
            DeviceWork::HandPicture { width, height } => gpu.hand_device_picture(*width, *height),
            DeviceWork::ReadbackPicture { slot, bytes } => gpu.read_back_picture(*slot, *bytes),
        }
    }
}

/// A host-lent Vulkan device and its `PictureOut` parked across `1x` or `Gpu=false` round-trips so timelines never reset.
pub struct ParkedLent {
    device: Option<GpuDevice>,
    picture_out: Option<PictureOut>,
    picture_slot: usize,
    told: u64,
}

impl Drop for ParkedLent {
    fn drop(&mut self) {
        if let (Some(device), Some(out)) = (self.device.as_ref(), self.picture_out.take()) {
            out.destroy(device);
        }
    }
}

pub struct GpuRasteriser {
    device: ManuallyDrop<GpuDevice>,
    released: bool,
    device_taken: bool,
    shade: GpuProgram,
    shade_serial: GpuProgram,
    scan: GpuProgram,
    clear: GpuProgram,
    average: GpuProgram,
    memory: GpuBuffer,
    divide: GpuBuffer,
    memory_words: u32,

    primitives: Vec<u32>,
    rows: Vec<u32>,
    tile_offsets: Vec<u32>,
    tile_cursor: Vec<u32>,
    tile_rows: Vec<u32>,
    texture_memory: Vec<u32>,
    tiles: Vec<u32>,
    primitive_count: usize,
    row_count: usize,
    texture_memory_count: usize,
    tile_count: usize,

    image_word: u32,
    image_odd: u32,
    width: u32,
    pixel_words: u32,
    depth_word: u32,
    depth_ranges: Vec<(u32, u64, u64)>,
    serial: bool,
    serial_pixels: usize,
    last_shaded_row: Option<(usize, i32, i32, bool, bool, u32)>,
    batch_post_past_z: Option<PendingPastZ>,
    pending_past_z: PendingPastZ,
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,

    /// One host/device staging arena per `AHEAD` slot holding all passes of a submission.
    arenas: [Staged; AHEAD],
    arena_align_words: usize,
    pending_passes: Vec<Pass>,
    arena_slot: Option<usize>,
    arena_words: usize,
    pending_serial_pixels: usize,
    held: [Held; AHEAD],
    slot: usize,
    last_ahead_slot: usize,
    scanned_slot: usize,
    /// The submission each slot was last recorded into, as the recording says, for the tests' check that a slot is never staged while it is read.
    #[cfg(test)]
    readers: Mutex<[Submission; AHEAD]>,
    readback: Option<GpuBuffer>,
    raster: Option<GpuBuffer>,
    averaged: Option<GpuBuffer>,
    spans: Option<GpuBuffer>,
    raster_width: usize,
    raster_height: usize,
    averaged_pixels: usize,
    picture_out: Option<PictureOut>,
    picture_slot: usize,
    pictures: Arc<Pictures>,

    pub counters: Counters,
}

/// A normalised w's top six bits pick a reciprocal and a slope, as `Rdp.BuildDivideTable` builds them (Mars_Gpu.md §7.2).
fn build_divide_table() -> Vec<i32> {
    let reciprocal_point = |segment: i32| -> i32 { if segment == 6 { 0x3A83 } else { (0x10_0000 as f64 / (64.0 + segment as f64)).round_ties_even() as i32 } };
    (0..0x8000i32)
        .map(|w| {
            let mut k = 1;
            while k <= 14 && ((w << k) & 0x8000) == 0 {
                k += 1;
            }
            let shift = k - 1;
            let normalised = (w << shift) & 0x3FFF;
            let fraction = (normalised & 0xFF) << 2;
            let segment = normalised >> 8;
            let point = reciprocal_point(segment);
            let slope = reciprocal_point(segment + 1) - point;
            shift | (((((slope * fraction) >> 10) + point) & 0x7FFF) << 4)
        })
        .collect()
}

fn round_up(bytes: u64) -> u64 {
    bytes.max(1).next_power_of_two()
}

impl GpuRasteriser {
    /// Creates a rasteriser over `scaled_rdram_bytes` on a standalone or unhanded device.
    #[allow(clippy::result_large_err)]
    pub fn try_create(device: GpuDevice, scaled_rdram_bytes: usize) -> Result<GpuRasteriser, (GpuDevice, String)> {
        GpuRasteriser::try_create_with_done(device, scaled_rdram_bytes, None)
    }

    /// Creates a rasteriser, allocating shared `PictureOut` slots when `device` is lent and `done` is provided.
    #[allow(clippy::result_large_err)]
    pub fn try_create_with_done(device: GpuDevice, scaled_rdram_bytes: usize, done: Option<u64>) -> Result<GpuRasteriser, (GpuDevice, String)> {
        let bytes = (scaled_rdram_bytes as u64 / 2 + 1) * 4;
        if bytes > device.max_buffer_bytes() {
            let report = format!("{} binds {} MB at most and the memory at this multiple is {} MB", device.name(), device.max_buffer_bytes() >> 20, bytes >> 20);
            return Err((device, report));
        }
        let picture_out = if device.is_lent() && done.is_some() {
            match PictureOut::new(&device, MAX_DEVICE_PICTURE_BYTES, done) {
                Ok(out) => Some(out),
                Err(e) => {
                    let report = format!("{}: {e}", device.name());
                    return Err((device, report));
                }
            }
        } else {
            None
        };
        match GpuRasteriser::new(&device, (scaled_rdram_bytes / 2) as u32, picture_out, 0, 0) {
            Ok(make) => Ok(make(device)),
            Err((picture_out, e)) => {
                if let Some(out) = picture_out {
                    out.destroy(&device);
                }
                let report = format!("{}: {e}", device.name());
                Err((device, report))
            }
        }
    }

    /// Re-opens a rasteriser on a previously parked lent device, preserving `PictureOut` and its timeline state.
    #[allow(clippy::result_large_err)]
    pub fn try_create_from_parked(mut parked: ParkedLent, scaled_rdram_bytes: usize) -> Result<GpuRasteriser, (ParkedLent, String)> {
        let bytes = (scaled_rdram_bytes as u64 / 2 + 1) * 4;
        let max_bytes = parked.device.as_ref().expect("parked device").max_buffer_bytes();
        if bytes > max_bytes {
            let report = format!("{} binds {} MB at most and the memory at this multiple is {} MB", parked.device.as_ref().expect("parked device").name(), max_bytes >> 20, bytes >> 20);
            return Err((parked, report));
        }
        let device = parked.device.take().expect("parked device");
        let picture_out = parked.picture_out.take();
        let (picture_slot, told) = (parked.picture_slot, parked.told);
        match GpuRasteriser::new(&device, (scaled_rdram_bytes / 2) as u32, picture_out, picture_slot, told) {
            Ok(make) => Ok(make(device)),
            Err((picture_out, e)) => {
                let report = format!("{}: {e}", device.name());
                Err((ParkedLent { device: Some(device), picture_out, picture_slot, told }, report))
            }
        }
    }

    #[allow(clippy::type_complexity, clippy::result_large_err)]
    fn new(device: &GpuDevice, memory_words: u32, picture_out: Option<PictureOut>, picture_slot: usize, told: u64) -> Result<Box<dyn FnOnce(GpuDevice) -> GpuRasteriser>, (Option<PictureOut>, String)> {
        let build = || -> Result<_, String> {
            let memory = device.create_buffer((memory_words as u64 + 1) * 4, Where::Device)?;
            let shade = device.create_program_specialised(shaders::SHADE, 8, size_of::<Push>(), AHEAD, &[(0, 0), (1, TILE_WIDTH as u32)])?;
            let shade_serial = device.create_program_specialised(shaders::SHADE, 8, size_of::<Push>(), AHEAD, &[(0, 1), (1, 1)])?;
            let scan = device.create_program(shaders::SCAN, 2, 68)?;
            let clear = device.create_program(shaders::CLEAR, 2, 8)?;
            let average = device.create_program(shaders::AVERAGE, 2, size_of::<AveragePush>())?;

            // The reciprocals perspective division reads are a table of the host's, uploaded once: their construction rounds in floating point.
            let table = build_divide_table();
            let staged = device.create_buffer(table.len() as u64 * 4, Where::Host)?;
            staged.slice_mut::<i32>()[..table.len()].copy_from_slice(&table);
            let divide = device.create_buffer(table.len() as u64 * 4, Where::Device)?;
            device.submit(|c| c.copy(&staged, &divide, 0, 0, 0));
            device.destroy_buffer(staged);
            let pictures = Arc::new(Pictures::new(device.pending()));
            pictures.tell(told);
            let arena_align_words = (device.min_storage_buffer_offset_alignment().max(4) / 4) as usize;
            Ok((memory, shade, shade_serial, scan, clear, average, divide, pictures, arena_align_words))
        };
        let (memory, shade, shade_serial, scan, clear, average, divide, pictures, arena_align_words) = match build() {
            Ok(parts) => parts,
            Err(e) => return Err((picture_out, e)),
        };

        Ok(Box::new(move |device: GpuDevice| {
            let mut made = GpuRasteriser {
                device: ManuallyDrop::new(device),
                released: false,
                device_taken: false,
                shade,
                shade_serial,
                scan,
                clear,
                average,
                memory,
                divide,
                memory_words,
                primitives: vec![0; PRIMITIVE_WORDS * 256],
                rows: vec![0; ROW_WORDS * 4096],
                tile_offsets: vec![0; 1],
                tile_cursor: Vec::new(),
                tile_rows: vec![0; 4096],
                texture_memory: vec![0; TEXTURE_MEMORY_WORDS * 8],
                tiles: vec![0; TILE_WORDS * 64],
                primitive_count: 0,
                row_count: 0,
                texture_memory_count: 0,
                tile_count: 0,
                image_word: 0,
                image_odd: 0,
                width: 0,
                pixel_words: 0,
                depth_word: 0,
                depth_ranges: Vec::new(),
                serial: false,
                serial_pixels: 0,
                last_shaded_row: None,
                batch_post_past_z: None,
                pending_past_z: PendingPastZ::Stored,
                min_x: i32::MAX,
                min_y: i32::MAX,
                max_x: i32::MIN,
                max_y: i32::MIN,
                arenas: Default::default(),
                arena_align_words,
                pending_passes: Vec::new(),
                arena_slot: None,
                arena_words: 0,
                pending_serial_pixels: 0,
                held: [Held::Free; AHEAD],
                slot: 0,
                last_ahead_slot: 0,
                scanned_slot: 0,
                #[cfg(test)]
                readers: Mutex::new([Submission::Now; AHEAD]),
                readback: None,
                raster: None,
                averaged: None,
                spans: None,
                raster_width: 0,
                raster_height: 0,
                averaged_pixels: 0,
                picture_out,
                picture_slot,
                pictures,
                counters: Counters::default(),
            };
            made.clear();
            made
        }))
    }

    pub fn device_name(&self) -> &str {
        self.device.name()
    }

    pub fn memory_words(&self) -> u32 {
        self.memory_words
    }

    /// True when this rasteriser publishes device-resident pictures on a lent Vulkan device.
    pub fn on_device(&self) -> bool {
        self.picture_out.as_ref().is_some_and(PictureOut::on_device)
    }

    /// Live Vulkan buffer and program count on the underlying device, for leak checks in tests.
    #[cfg(test)]
    pub fn tally(&self) -> emusen_gpu::Tally {
        self.device.tally()
    }

    /// Reallocates only the scaled RDRAM buffer when the scale changes, preserving `PictureOut` and its timeline.
    pub fn resize_memory(&mut self, scaled_rdram_bytes: usize) -> Result<(), String> {
        let bytes = (scaled_rdram_bytes as u64 / 2 + 1) * 4;
        if bytes > self.device.max_buffer_bytes() {
            return Err(format!("{} binds {} MB at most and the memory at this multiple is {} MB", self.device.name(), self.device.max_buffer_bytes() >> 20, bytes >> 20));
        }
        self.device.wait_for_pending();
        self.pending_finished();
        for slot in 0..AHEAD {
            self.device.wait_ahead(slot);
            self.held[slot] = Held::Free;
        }
        let memory = self.device.create_buffer(bytes, Where::Device).map_err(|e| format!("{}: {e}", self.device.name()))?;
        let old = std::mem::replace(&mut self.memory, memory);
        self.device.destroy_buffer(old);
        self.memory_words = (scaled_rdram_bytes / 2) as u32;
        *self.pictures.device_picture.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.clear();
        Ok(())
    }

    /// What the presenter's thread holds to read the device's pictures.
    pub fn pictures(&self) -> Arc<Pictures> {
        self.pictures.clone()
    }

    /// `Clear`: the memory emptied, as the shadow is when a state is read.
    pub fn clear(&mut self) {
        self.reset_batch();
        self.pending_passes.clear();
        self.arena_slot = None;
        self.arena_words = 0;
        self.pending_serial_pixels = 0;
        self.pending_past_z = PendingPastZ::Stored;
        self.device.submit(|c| c.fill(&self.memory, 0));
    }

    /// `Image`: the image the rows that follow are drawn into; a change of image seals the current pass.
    pub fn image(&mut self, address: u32, width: i32, pixel_bytes: i32) {
        let words = (pixel_bytes / 2) as u32;
        let word = address >> 1;
        let odd = if words == 0 { address & 1 } else { 0 };
        if word == self.image_word && odd == self.image_odd && width as u32 == self.width && words == self.pixel_words {
            return;
        }
        self.finish_pass();
        self.image_word = word;
        self.image_odd = odd;
        self.width = width as u32;
        self.pixel_words = words;
    }

    /// `DepthImage`: recorded per primitive in `p[75]`, so disjoint depth switches do not split the batch.
    pub fn depth_image(&mut self, address: u32) {
        self.depth_word = address >> 1;
    }

    /// Seals the open parallel pass when a shifted depth origin overlaps a prior depth range in this pass.
    pub fn depth_range(&mut self, min_row: i32, max_row: i32) {
        if self.serial || min_row > max_row || max_row < 0 || self.width == 0 {
            return;
        }
        let w = self.width as u64;
        let z_from = self.depth_word as u64 + min_row.max(0) as u64 * w;
        let z_to = self.depth_word as u64 + (max_row as u64 + 1) * w;
        if self.depth_ranges.iter().any(|&(dw, from, to)| dw != self.depth_word && z_from < to && from < z_to) {
            self.finish_pass();
        }
        if let Some(entry) = self.depth_ranges.iter_mut().find(|(dw, _, _)| *dw == self.depth_word) {
            entry.1 = entry.1.min(z_from);
            entry.2 = entry.2.max(z_to);
        } else {
            self.depth_ranges.push((self.depth_word, z_from, z_to));
        }
    }

    /// Switches between parallel tile shading and sequential carry shading, sealing any open pass first.
    pub fn set_serial(&mut self, serial: bool) {
        if self.serial != serial || (serial && self.serial_pixels >= SERIAL_BATCH_PIXELS) {
            self.finish_pass();
            self.serial = serial;
        }
    }

    /// `Primitive`: a primitive's record for the caller to fill; its index is what its rows name.
    pub fn primitive(&mut self) -> (usize, &mut [u32]) {
        if (self.primitive_count + 1) * PRIMITIVE_WORDS > self.primitives.len() {
            self.primitives.resize(self.primitives.len() * 2, 0);
        }
        let index = self.primitive_count;
        self.primitive_count += 1;
        let record = &mut self.primitives[index * PRIMITIVE_WORDS..(index + 1) * PRIMITIVE_WORDS];
        (index, record)
    }

    /// `Row`: a row's record with its first four words set; serial batches keep full spans past the image width.
    #[allow(clippy::too_many_arguments)]
    pub fn row(&mut self, primitive: usize, y: i32, left: i32, right: i32, shaded: bool, major_on_left: bool, depth_compare: bool) -> Option<&mut [u32]> {
        if y < 0 || right < left {
            return None;
        }
        if !self.serial {
            let (shown_left, shown_right) = (left.max(0), right.min(self.width as i32 - 1));
            if shown_right < shown_left {
                if shaded {
                    let last_x = if major_on_left { right } else { left };
                    let next = if depth_compare {
                        let z = self.depth_word.wrapping_add(y.wrapping_mul(self.width as i32).wrapping_add(last_x) as u32);
                        if z < self.memory_words { PendingPastZ::Copy(z) } else { PendingPastZ::Zero }
                    } else {
                        PendingPastZ::Fifteen
                    };
                    self.last_shaded_row = None;
                    if self.row_count > 0 {
                        self.batch_post_past_z = Some(next);
                    } else {
                        self.pending_past_z = next;
                    }
                }
                return None;
            }
            self.min_x = self.min_x.min(shown_left);
            self.max_x = self.max_x.max(shown_right);
            self.min_y = self.min_y.min(y);
            self.max_y = self.max_y.max(y);
        }
        if (self.row_count + 1) * ROW_WORDS > self.rows.len() {
            self.rows.resize(self.rows.len() * 2, 0);
        }
        let index = self.row_count;
        self.row_count += 1;
        if self.serial {
            self.serial_pixels += (right - left + 1) as usize;
        } else if shaded {
            let last_x = if major_on_left { right } else { left };
            self.last_shaded_row = Some((index, y, last_x, major_on_left, depth_compare, self.depth_word));
            self.batch_post_past_z = None;
            self.pending_past_z = PendingPastZ::Stored;
        }
        let record = &mut self.rows[index * ROW_WORDS..(index + 1) * ROW_WORDS];
        record[0] = primitive as u32;
        record[1] = y as u32;
        record[2] = left as u32;
        record[3] = right as u32;
        Some(record)
    }

    /// `TextureMemory`: the snapshot the primitives that follow sample, packed two 16-bit big-endian words per u32.
    pub fn texture_memory(&mut self, memory: &[u8], changed: bool) -> u32 {
        if !changed && self.texture_memory_count > 0 {
            return (self.texture_memory_count - 1) as u32;
        }
        if (self.texture_memory_count + 1) * TEXTURE_MEMORY_WORDS > self.texture_memory.len() {
            self.texture_memory.resize(self.texture_memory.len() * 2, 0);
        }
        let at = self.texture_memory_count * TEXTURE_MEMORY_WORDS;
        for (dst, chunk) in self.texture_memory[at..at + TEXTURE_MEMORY_WORDS].iter_mut().zip(memory.chunks_exact(4)) {
            *dst = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]).rotate_left(16);
        }
        self.texture_memory_count += 1;
        (self.texture_memory_count - 1) as u32
    }

    /// `Tiles`: the index of the tile set the primitives that follow use, and the set's words to fill when it is a new one.
    pub fn tiles(&mut self, changed: bool) -> (u32, Option<&mut [u32]>) {
        if !changed && self.tile_count > 0 {
            return ((self.tile_count - 1) as u32, None);
        }
        if (self.tile_count + 1) * TILE_WORDS > self.tiles.len() {
            self.tiles.resize(self.tiles.len() * 2, 0);
        }
        let index = self.tile_count;
        self.tile_count += 1;
        (index as u32, Some(&mut self.tiles[index * TILE_WORDS..(index + 1) * TILE_WORDS]))
    }

    fn reset_batch(&mut self) {
        self.primitive_count = 0;
        self.row_count = 0;
        self.texture_memory_count = 0;
        self.tile_count = 0;
        self.serial_pixels = 0;
        self.depth_ranges.clear();
        self.last_shaded_row = None;
        self.batch_post_past_z = None;
        (self.min_x, self.min_y) = (i32::MAX, i32::MAX);
        (self.max_x, self.max_y) = (i32::MIN, i32::MIN);
    }

    /// `Bin`: rows into the tiles they touch, in draw order; 8-bit images bin by word pair (128 pixels per tile).
    fn bin(&mut self, tile_x0: i32, tile_y0: i32, tiles_wide: i32, tiles_high: i32) -> usize {
        let tiles = (tiles_wide * tiles_high) as usize;
        if self.tile_offsets.len() < tiles + 1 {
            self.tile_offsets = vec![0; tiles + 1];
        }
        self.tile_offsets[..tiles + 1].fill(0);
        let width = self.width as i32;
        let tw = if self.pixel_words == 0 { TILE_WIDTH as i32 * 2 } else { TILE_WIDTH as i32 };
        let th = TILE_HEIGHT as i32;

        for r in 0..self.row_count {
            let at = r * ROW_WORDS;
            let slot = (self.rows[at + 1] as i32 / th - tile_y0) * tiles_wide - tile_x0;
            let (from, to) = ((self.rows[at + 2] as i32).max(0) / tw, (self.rows[at + 3] as i32).min(width - 1) / tw);
            for t in from..=to {
                self.tile_offsets[(slot + t + 1) as usize] += 1;
            }
        }
        for t in 0..tiles {
            self.tile_offsets[t + 1] += self.tile_offsets[t];
        }
        let total = self.tile_offsets[tiles] as usize;
        if self.tile_rows.len() < total {
            self.tile_rows = vec![0; total.max(self.tile_rows.len() * 2)];
        }

        // Placed from each tile's start with a cursor, which the offsets are restored from afterwards.
        self.tile_cursor.clear();
        self.tile_cursor.extend_from_slice(&self.tile_offsets[..tiles]);
        for r in 0..self.row_count {
            let at = r * ROW_WORDS;
            let slot = (self.rows[at + 1] as i32 / th - tile_y0) * tiles_wide - tile_x0;
            let (from, to) = ((self.rows[at + 2] as i32).max(0) / tw, (self.rows[at + 3] as i32).min(width - 1) / tw);
            for t in from..=to {
                let c = &mut self.tile_cursor[(slot + t) as usize];
                self.tile_rows[*c as usize] = r as u32;
                *c += 1;
            }
        }
        total
    }

    fn ensure_arena_slot(&mut self) -> usize {
        if let Some(slot) = self.arena_slot {
            return slot;
        }
        let slot = self.slot;
        self.free(slot);
        #[cfg(test)]
        {
            let reader = self.readers.lock().unwrap_or_else(|e| e.into_inner())[slot];
            assert!(self.device.finished(reader), "slot {slot} staged while {reader:?}, which reads it, is still out");
        }
        self.arena_slot = Some(slot);
        self.arena_words = 0;
        slot
    }

    fn append_arena(&mut self, slot: usize, counts: [usize; 6]) -> [u32; 6] {
        let align = self.arena_align_words;
        let mut cursor = self.arena_words;
        let mut bases = [0u32; 6];
        for (i, &count) in counts.iter().enumerate() {
            cursor = (cursor + align - 1) & !(align - 1);
            bases[i] = cursor as u32;
            cursor += count.max(1);
        }
        let needed_bytes = (cursor.max(1) as u64) * 4;
        let staged = &mut self.arenas[slot];
        if staged.host.as_ref().is_none_or(|h| h.bytes() < needed_bytes) {
            let new_host = self.device.create_buffer(round_up(needed_bytes), Where::Host).expect("a staging arena");
            if let Some(old_host) = staged.host.take() {
                if self.arena_words > 0 {
                    new_host.slice_mut::<u32>()[..self.arena_words].copy_from_slice(&old_host.slice::<u32>()[..self.arena_words]);
                }
                self.device.destroy_buffer(old_host);
            }
            staged.host = Some(new_host);
        }
        let dst = staged.host.as_ref().expect("staged").slice_mut::<u32>();
        let sources: [&[u32]; 6] = [&self.primitives, &self.rows, &self.tile_offsets, &self.tile_rows, &self.texture_memory, &self.tiles];
        for (i, &count) in counts.iter().enumerate() {
            let base = bases[i] as usize;
            if count > 0 {
                dst[base..base + count].copy_from_slice(&sources[i][..count]);
            } else {
                dst[base] = 0;
            }
        }
        self.arena_words = cursor;
        bases
    }

    fn ensure_arena_device(&mut self, slot: usize, words: usize) {
        let bytes = words.max(1) as u64 * 4;
        let staged = &mut self.arenas[slot];
        if staged.device.as_ref().is_none_or(|d| d.bytes() < bytes) {
            if let Some(old) = staged.device.take() {
                self.device.destroy_buffer(old);
            }
            staged.device = Some(self.device.create_buffer(round_up(bytes), Where::Device).expect("a device arena"));
        }
    }

    /// `Flush`: everything recorded is submitted to be shaded, without waiting for it (Mars_Performance.md §42).
    pub fn flush(&mut self) {
        self.finish_pass();
        self.submit_passes();
    }

    fn submit_passes(&mut self) {
        if let Some(staged) = self.take_staged() {
            let (device, this) = (&self.device, &*self);
            device.submit_ahead(staged.slot, |c| this.record_passes(c, &staged));
            self.held[staged.slot] = Held::Ahead;
            self.last_ahead_slot = staged.slot;
        }
    }

    fn take_staged(&mut self) -> Option<StagedSubmission> {
        if self.pending_passes.is_empty() {
            return None;
        }
        let slot = self.arena_slot.take().expect("arena slot");
        let words = self.arena_words;
        self.arena_words = 0;
        self.pending_serial_pixels = 0;
        self.slot = (slot + 1) % AHEAD;
        self.ensure_arena_device(slot, words);
        let passes = std::mem::take(&mut self.pending_passes);
        Some(StagedSubmission { slot, words, passes })
    }

    /// The slot's inputs and descriptor set free to be written: its last submission, flushed or pending, has finished.
    fn free(&mut self, slot: usize) {
        match self.held[slot] {
            Held::Ahead => {
                self.device.wait_ahead(slot);
                self.held[slot] = Held::Free;
            }
            Held::Pending => {
                self.device.wait_for_pending();
                self.pending_finished();
            }
            Held::Free => {}
        }
    }

    /// Whether the last flush's submission has finished; the tests' look, which waits for nothing.
    #[cfg(test)]
    pub fn last_flush_finished(&self) -> bool {
        self.device.finished(Submission::Ahead(self.last_ahead_slot))
    }

    /// The pending submission has finished, so no slot is held by it any longer.
    fn pending_finished(&mut self) {
        for (slot, held) in self.held.iter_mut().enumerate() {
            let _ = slot;
            if *held == Held::Pending {
                *held = Held::Free;
                #[cfg(test)]
                {
                    self.readers.lock().unwrap_or_else(|e| e.into_inner())[slot] = Submission::Now;
                }
            }
        }
    }

    /// Seals the currently open pass into the active staging arena, auto-submitting if the arena exceeds its cap.
    fn finish_pass(&mut self) {
        if self.row_count == 0 {
            self.reset_batch();
            return;
        }
        let slot = self.ensure_arena_slot();
        let serial = self.serial;
        let pre_copy_past_z = match self.pending_past_z {
            PendingPastZ::Copy(z) => {
                self.pending_past_z = PendingPastZ::Stored;
                Some(z)
            }
            _ => None,
        };
        let (tile_x0, tile_y0, tiles_wide, tiles_high, counts, past_z_word, post_copy_past_z) = if serial {
            let counts = [self.primitive_count * PRIMITIVE_WORDS, self.row_count * ROW_WORDS, 0, 0, self.texture_memory_count * TEXTURE_MEMORY_WORDS, self.tile_count * TILE_WORDS];
            let past_z_word = match self.pending_past_z {
                PendingPastZ::Zero => PAST_Z_ZERO,
                PendingPastZ::Fifteen => PAST_Z_FIFTEEN,
                _ => PAST_Z_STORED,
            };
            self.pending_past_z = PendingPastZ::Stored;
            (0i32, 0i32, 1i32, 1i32, counts, past_z_word, None)
        } else {
            let mut post_copy_past_z = None;
            if let Some(post) = self.batch_post_past_z.take() {
                match post {
                    PendingPastZ::Copy(z) => {
                        post_copy_past_z = Some(z);
                        self.pending_past_z = PendingPastZ::Stored;
                    }
                    other => self.pending_past_z = other,
                }
            } else if let Some((row_idx, y, last_x, major_on_left, depth_compare, depth_word)) = self.last_shaded_row {
                if last_x >= self.width as i32 && major_on_left && depth_compare {
                    let z = depth_word.wrapping_add(y.wrapping_mul(self.width as i32).wrapping_add(last_x) as u32);
                    if z < self.memory_words {
                        post_copy_past_z = Some(z);
                        self.pending_past_z = PendingPastZ::Stored;
                    } else {
                        self.pending_past_z = PendingPastZ::Zero;
                    }
                } else {
                    self.rows[row_idx * ROW_WORDS + 24] |= 1 << 5;
                    self.pending_past_z = PendingPastZ::Stored;
                }
            }
            let tw = if self.pixel_words == 0 { TILE_WIDTH as i32 * 2 } else { TILE_WIDTH as i32 };
            let (tile_x0, tile_y0) = (self.min_x / tw, self.min_y / TILE_HEIGHT as i32);
            let (tiles_wide, tiles_high) = (self.max_x / tw - tile_x0 + 1, self.max_y / TILE_HEIGHT as i32 - tile_y0 + 1);
            let listed = self.bin(tile_x0, tile_y0, tiles_wide, tiles_high);
            let counts = [
                self.primitive_count * PRIMITIVE_WORDS,
                self.row_count * ROW_WORDS,
                (tiles_wide * tiles_high) as usize + 1,
                listed,
                self.texture_memory_count * TEXTURE_MEMORY_WORDS,
                self.tile_count * TILE_WORDS,
            ];
            (tile_x0, tile_y0, tiles_wide, tiles_high, counts, PAST_Z_STORED, post_copy_past_z)
        };
        let bases = self.append_arena(slot, counts);
        let push = Push {
            image_word: self.image_word,
            width: self.width,
            pixel_words: self.pixel_words,
            memory_words: self.memory_words,
            tile_x0: tile_x0 as u32,
            tile_y0: tile_y0 as u32,
            tiles_wide: tiles_wide as u32,
            tiles_high: tiles_high as u32,
            image_odd: self.image_odd,
            row_count: self.row_count as u32,
            past_z_word,
            prim_base: bases[0],
            row_base: bases[1],
            tile_off_base: bases[2],
            tile_row_base: bases[3],
            tmem_base: bases[4],
            tile_base: bases[5],
        };
        self.counters.flushes += 1;
        self.counters.rows_shaded += self.row_count as i64;
        if serial {
            self.counters.serial_flushes += 1;
            self.counters.serial_rows_shaded += self.row_count as i64;
            self.pending_serial_pixels += self.serial_pixels;
        }
        self.pending_passes.push(Pass { push, serial, pre_copy_past_z, post_copy_past_z });
        self.reset_batch();
        if self.arena_words * 4 >= ARENA_FLUSH_BYTES || self.pending_serial_pixels >= SERIAL_BATCH_PIXELS {
            self.submit_passes();
        }
    }

    /// Records one staging arena copy plus all batched shading passes in draw order.
    fn record_passes(&self, c: &mut Commands, staged: &StagedSubmission) {
        #[cfg(test)]
        {
            self.readers.lock().unwrap_or_else(|e| e.into_inner())[staged.slot] = c.submission();
        }
        let arena = &self.arenas[staged.slot];
        let host = arena.host.as_ref().expect("staged");
        let device = arena.device.as_ref().expect("staged");
        c.copy_raw(host, device, staged.words.max(1) as u64 * 4, 0, 0);
        c.barrier();
        let (mut bound_parallel, mut bound_serial) = (false, false);
        let buffers = [&self.memory, device, device, device, device, device, device, &self.divide];
        for pass in &staged.passes {
            if let Some(z) = pass.pre_copy_past_z {
                c.copy(&self.memory, &self.memory, 4, z as u64 * 4, self.memory_words as u64 * 4);
            }
            if pass.serial {
                if !bound_serial {
                    c.dispatch_in(&self.shade_serial, staged.slot, &buffers, &pass.push, 1, 1, 1);
                    bound_serial = true;
                } else {
                    c.dispatch_again(&self.shade_serial, staged.slot, &pass.push, 1, 1, 1);
                }
            } else if !bound_parallel {
                c.dispatch_in(&self.shade, staged.slot, &buffers, &pass.push, pass.push.tiles_wide, pass.push.tiles_high, 1);
                bound_parallel = true;
            } else {
                c.dispatch_again(&self.shade, staged.slot, &pass.push, pass.push.tiles_wide, pass.push.tiles_high, 1);
            }
            if let Some(z) = pass.post_copy_past_z {
                c.copy(&self.memory, &self.memory, 4, z as u64 * 4, self.memory_words as u64 * 4);
            }
        }
    }

    /// `Read`: the device's words from one byte address for so many bytes, laid into the shadow's two arrays as the CPU path would have left them.
    pub fn read(&mut self, address: usize, bytes: usize, rdram: &mut [u8], hidden: &mut [u8]) {
        self.flush();
        let first_word = address >> 1;
        let words = ((bytes + 1) >> 1).min((self.memory_words as usize).saturating_sub(first_word));
        if words == 0 {
            return;
        }
        if self.readback.as_ref().is_none_or(|r| r.bytes() < words as u64 * 4) {
            if let Some(r) = self.readback.take() {
                self.device.destroy_buffer(r);
            }
            self.readback = Some(self.device.create_buffer(round_up(words as u64 * 4), Where::Host).expect("a readback buffer"));
        }
        let readback = self.readback.as_ref().expect("readback");
        self.device.submit(|c| c.copy(&self.memory, readback, words as u64 * 4, first_word as u64 * 4, 0));
        let read = &readback.slice::<u32>()[..words];
        for (i, &value) in read.iter().enumerate() {
            let word = first_word + i;
            rdram[word * 2] = (value >> 8) as u8;
            rdram[word * 2 + 1] = value as u8;
            hidden[word] = (value >> 16) as u8;
        }
    }

    /// `ScanOut`: batched shading passes and direct host scan submitted without waiting; `Pictures::scanned` waits for them.
    pub fn scan_out(&mut self, scan: &ScanParameters) {
        self.finish_pass();
        let staged = self.take_staged();
        self.device.wait_for_pending();
        self.pending_finished();

        let pixels = (scan.rows as usize) * (scan.columns as usize);
        let bytes = pixels.max(1) as u64 * 4;
        let pic_slot = self.scanned_slot ^ 1;
        {
            let mut scanned = self.pictures.scanned[pic_slot].lock().unwrap_or_else(|e| e.into_inner());
            if scanned.buffer.as_ref().is_none_or(|h| h.bytes() < bytes) {
                if let Some(h) = scanned.buffer.take() {
                    self.device.destroy_buffer(h);
                }
                scanned.buffer = Some(self.device.create_buffer(round_up(bytes), Where::Host).expect("a scan buffer"));
            }
            scanned.pixels = pixels;
            let mut push = *scan;
            push.source_bytes = self.memory_words * 2;
            let host = scanned.buffer.as_ref().expect("scan");
            let (groups_x, groups_y) = (push.columns.div_ceil(8), push.rows.div_ceil(8));
            let this = &*self;
            self.device.submit_pending(|c| {
                if let Some(staged) = &staged {
                    this.record_passes(c, staged);
                }
                c.dispatch(&this.scan, &[&this.memory, host], &push, groups_x, groups_y, 1);
            });
            self.pictures.scanned_slot.store(pic_slot, Release);
        }
        self.scanned_slot = pic_slot;
        if let Some(staged) = &staged {
            self.held[staged.slot] = Held::Pending;
        }
        self.counters.scans += 1;
    }

    pub fn holds_raster(&self, width: usize, height: usize) -> bool {
        self.raster.is_some() && self.raster_width == width && self.raster_height == height
    }

    /// `ScanIntoRaster`: clears spans, walks into the device raster, and reads back the averaged host raster.
    #[allow(clippy::too_many_arguments)]
    pub fn scan_into_raster(&mut self, width: usize, height: usize, side: usize, seed: &[u8], clear: bool, spans: &[u32], walk: bool, scan: &ScanParameters) {
        self.scan_into_raster_composed(width, height, side, seed, clear, spans, walk, scan, None);
    }

    /// Runs `clear`/`scan`/`average` over the device raster, handing directly to `PictureOut` when `compose` is `Some` on a lent device.
    #[allow(clippy::too_many_arguments)]
    pub fn scan_into_raster_composed(&mut self, width: usize, height: usize, side: usize, seed: &[u8], clear: bool, spans: &[u32], walk: bool, scan: &ScanParameters, compose: Option<(usize, usize)>) {
        assert!(spans.len() <= MAX_SPANS * 2, "at most {MAX_SPANS} spans a submission");
        let staged = if walk {
            self.finish_pass();
            self.take_staged()
        } else {
            None
        };
        self.device.wait_for_pending();
        self.pending_finished();

        let pixels = width * height;
        let columns = width / side;
        let fresh = !self.holds_raster(width, height);
        if fresh {
            if let Some(r) = self.raster.take() {
                self.device.destroy_buffer(r);
            }
            self.raster = Some(self.device.create_buffer(pixels as u64 * 4, Where::Device).expect("a raster"));
            self.raster_width = width;
            self.raster_height = height;
        }
        let seeded = (fresh && seed.len() == pixels * 4).then(|| {
            let buffer = self.device.create_buffer(pixels as u64 * 4, Where::Host).expect("a seed");
            buffer.slice_mut::<u8>()[..seed.len()].copy_from_slice(seed);
            buffer
        });
        if self.spans.as_ref().is_none_or(|s| s.bytes() < spans.len().max(1) as u64 * 4) {
            if let Some(s) = self.spans.take() {
                self.device.destroy_buffer(s);
            }
            self.spans = Some(self.device.create_buffer(round_up(spans.len().max(2) as u64 * 4), Where::Host).expect("a span list"));
        }
        self.spans.as_ref().expect("spans").slice_mut::<u32>()[..spans.len()].copy_from_slice(spans);

        let mut push = *scan;
        push.source_bytes = self.memory_words * 2;
        push.flags |= SCAN_RASTER;
        push.raster_pixels = pixels as u32;
        let cleared = ClearPush { count: (spans.len() / 2) as u32, pixels: pixels as u32 };

        if let Some((compose_rows, repeat)) = compose.filter(|_| self.on_device()) {
            let raster = self.raster.as_ref().expect("raster");
            let mut seeded_done = false;
            if let Some(seeded) = seeded {
                self.device.submit(|c| c.copy(&seeded, raster, pixels as u64 * 4, 0, 0));
                self.device.destroy_buffer(seeded);
                seeded_done = true;
            }
            let out_rows = compose_rows * repeat;
            let out_pixels = columns * out_rows;
            let out_bytes = (out_pixels.max(1) as u64) * 4;
            if compose_rows > 0 && self.averaged.as_ref().is_none_or(|a| a.bytes() < out_bytes) {
                if let Some(a) = self.averaged.take() {
                    self.device.destroy_buffer(a);
                }
                self.averaged = Some(self.device.create_buffer(round_up(out_bytes), Where::Device).expect("a composed picture"));
            }
            if compose_rows > 0 {
                self.averaged_pixels = out_pixels;
            }
            let out = self.picture_out.as_ref().expect("on device");
            out.tell(self.pictures.told.load(Acquire));
            let slot = self.picture_slot ^ 1;
            let averaging = AveragePush { width: width as u32, side: side as u32, columns: columns as u32, rows: compose_rows as u32, repeat: repeat as u32, alpha_or: 0xFF00_0000 };
            let raster = self.raster.as_ref().expect("raster");
            let listed = self.spans.as_ref().expect("spans");
            let averaged = self.averaged.as_ref();
            let mut handed = Handed::default();
            let this = &*self;
            self.device.submit_pending(|c| {
                this.record_raster_update(c, raster, listed, None, fresh && !seeded_done, clear, &cleared, walk, staged.as_ref(), &push);
                if compose_rows > 0 {
                    let averaged = averaged.expect("averaged");
                    c.dispatch(&this.average, &[raster, averaged], &averaging, (columns as u32).div_ceil(8), (compose_rows as u32).div_ceil(8), 1);
                    handed = out.hand(c, averaged, out_bytes, slot);
                }
            });
            if compose_rows > 0 {
                self.picture_slot = slot;
                let info = HandedPicture {
                    buffer: out.slot(slot).raw(),
                    ready: out.ready().expect("on device").raw(),
                    slot,
                    value: handed.value,
                    width: columns as u32,
                    height: out_rows as u32,
                };
                *self.pictures.device_picture.lock().unwrap_or_else(|e| e.into_inner()) = Some(info);
            }
            if let Some(staged) = &staged {
                self.held[staged.slot] = Held::Pending;
            }
            if walk {
                self.counters.scans += 1;
            }
            return;
        }

        let rows = height / side;
        let mut averaged_host = self.pictures.averaged.lock().unwrap_or_else(|e| e.into_inner());
        if self.averaged.is_none() || averaged_host.buffer.is_none() || self.averaged_pixels != columns * rows {
            if let Some(a) = self.averaged.take() {
                self.device.destroy_buffer(a);
            }
            if let Some(h) = averaged_host.buffer.take() {
                self.device.destroy_buffer(h);
            }
            self.averaged_pixels = columns * rows;
            self.averaged = Some(self.device.create_buffer(self.averaged_pixels.max(1) as u64 * 4, Where::Device).expect("an averaged raster"));
            averaged_host.buffer = Some(self.device.create_buffer(self.averaged_pixels.max(1) as u64 * 4, Where::Host).expect("an averaged raster"));
        }
        averaged_host.pixels = self.averaged_pixels;

        let averaging = AveragePush { width: width as u32, side: side as u32, columns: columns as u32, rows: rows as u32, repeat: 1, alpha_or: 0 };
        let raster = self.raster.as_ref().expect("raster");
        let averaged = self.averaged.as_ref().expect("averaged");
        let host = averaged_host.buffer.as_ref().expect("averaged");
        let listed = self.spans.as_ref().expect("spans");
        let this = &*self;
        self.device.submit_pending(|c| {
            this.record_raster_update(c, raster, listed, seeded.as_ref(), fresh, clear, &cleared, walk, staged.as_ref(), &push);
            c.dispatch(&this.average, &[raster, averaged], &averaging, (columns as u32).div_ceil(8), (rows as u32).div_ceil(8), 1);
            c.copy(averaged, host, (columns * rows) as u64 * 4, 0, 0);
        });
        drop(averaged_host);
        if let Some(staged) = &staged {
            self.held[staged.slot] = Held::Pending;
        }

        // The seed's host copy is read by the submission, so it goes when that has finished.
        if let Some(seeded) = seeded {
            self.device.wait_for_pending();
            self.device.destroy_buffer(seeded);
        }
        if walk {
            self.counters.scans += 1;
        }
    }

    /// Records seed/clear/span-clear and optional shading+scan passes into the persistent device raster.
    #[allow(clippy::too_many_arguments)]
    fn record_raster_update(&self, c: &mut Commands, raster: &GpuBuffer, listed: &GpuBuffer, seeded: Option<&GpuBuffer>, fresh: bool, clear: bool, cleared: &ClearPush, walk: bool, staged: Option<&StagedSubmission>, push: &ScanParameters) {
        if let Some(seeded) = seeded {
            c.copy(seeded, raster, push.raster_pixels as u64 * 4, 0, 0);
        } else if fresh {
            c.fill(raster, 0);
        }
        if clear {
            c.fill(raster, 0);
        }
        if cleared.count > 0 {
            c.dispatch(&self.clear, &[raster, listed], cleared, cleared.count, 1, 1);
        }
        if walk {
            if let Some(staged) = staged {
                self.record_passes(c, staged);
            }
            c.dispatch(&self.scan, &[&self.memory, raster], push, push.columns.div_ceil(8), push.rows.div_ceil(8), 1);
        }
    }

    /// Hands the already-composed VRAM picture into the next `PictureOut` slot on unchanged repeat frames.
    pub fn hand_device_picture(&mut self, width: u32, height: u32) {
        let bytes = (width as u64) * (height as u64) * 4;
        if !self.on_device() || bytes == 0 || self.averaged.as_ref().is_none_or(|a| a.bytes() < bytes) {
            return;
        }
        self.device.wait_for_pending();
        self.pending_finished();
        let out = self.picture_out.as_ref().expect("on device");
        let averaged = self.averaged.as_ref().expect("averaged");
        out.tell(self.pictures.told.load(Acquire));
        let slot = self.picture_slot ^ 1;
        let mut handed = Handed::default();
        self.device.submit_pending(|c| {
            handed = out.hand(c, averaged, bytes, slot);
        });
        let info = HandedPicture {
            buffer: out.slot(slot).raw(),
            ready: out.ready().expect("on device").raw(),
            slot,
            value: handed.value,
            width,
            height,
        };
        self.picture_slot = slot;
        *self.pictures.device_picture.lock().unwrap_or_else(|e| e.into_inner()) = Some(info);
    }

    /// Copies a device-resident `PictureOut` slot back to host memory on demand for `Core::frame`.
    pub fn read_back_picture(&mut self, slot: usize, bytes: usize) {
        if !self.on_device() {
            return;
        }
        self.device.wait_for_pending();
        self.pending_finished();
        let copy_bytes = (bytes as u64).max(4);
        let mut readback = self.pictures.readback.lock().unwrap_or_else(|e| e.into_inner());
        if readback.buffer.as_ref().is_none_or(|b| b.bytes() < copy_bytes) {
            if let Some(old) = readback.buffer.take() {
                self.device.destroy_buffer(old);
            }
            readback.buffer = Some(self.device.create_buffer(round_up(copy_bytes), Where::Host).expect("a picture readback"));
        }
        readback.pixels = bytes;
        let out = self.picture_out.as_ref().expect("on device");
        let host = readback.buffer.as_ref().expect("readback");
        self.device.submit(|c| c.copy(out.slot(slot), host, copy_bytes, 0, 0));
    }
    /// Tears down rasteriser buffers and programs while keeping a lent `GpuDevice` and `PictureOut` alive for reuse.
    pub fn into_parked(mut self) -> Option<ParkedLent> {
        if !self.on_device() {
            return None;
        }
        self.release_resources();
        let picture_out = self.picture_out.take();
        let picture_slot = self.picture_slot;
        let told = self.pictures.told.load(Acquire);
        self.device_taken = true;
        // SAFETY: `device` is taken once here and `Drop` skips dropping it when `device_taken` is true.
        let device = unsafe { ManuallyDrop::take(&mut self.device) };
        Some(ParkedLent { device: Some(device), picture_out, picture_slot, told })
    }

    fn release_resources(&mut self) {
        if self.released {
            return;
        }
        self.released = true;
        self.device.wait_for_pending();
        for slot in 0..AHEAD {
            self.device.wait_ahead(slot);
        }
        for buffer in [self.raster.take(), self.averaged.take(), self.spans.take(), self.readback.take()].into_iter().flatten() {
            self.device.destroy_buffer(buffer);
        }
        for staged in &mut self.arenas {
            for buffer in [staged.host.take(), staged.device.take()].into_iter().flatten() {
                self.device.destroy_buffer(buffer);
            }
        }
        for picture in [&self.pictures.scanned[0], &self.pictures.scanned[1], &self.pictures.averaged, &self.pictures.readback] {
            if let Some(buffer) = picture.lock().unwrap_or_else(|e| e.into_inner()).buffer.take() {
                self.device.destroy_buffer(buffer);
            }
        }
        // SAFETY: each program and core buffer is destroyed once here, before `self.device` drops.
        unsafe {
            let (shade, shade_serial) = (std::ptr::read(&self.shade), std::ptr::read(&self.shade_serial));
            let (scan, clear, average) = (std::ptr::read(&self.scan), std::ptr::read(&self.clear), std::ptr::read(&self.average));
            let (memory, divide) = (std::ptr::read(&self.memory), std::ptr::read(&self.divide));
            self.device.destroy_program(shade);
            self.device.destroy_program(shade_serial);
            self.device.destroy_program(scan);
            self.device.destroy_program(clear);
            self.device.destroy_program(average);
            self.device.destroy_buffer(memory);
            self.device.destroy_buffer(divide);
        }
    }
}

/// One sealed pass inside a batched submission: its push constants, serial flag, and optional past-Z copies.
struct Pass {
    push: Push,
    serial: bool,
    pre_copy_past_z: Option<u32>,
    post_copy_past_z: Option<u32>,
}

/// One arena slot and its list of sealed passes ready to record into a single submission.
struct StagedSubmission {
    slot: usize,
    words: usize,
    passes: Vec<Pass>,
}

impl Drop for GpuRasteriser {
    fn drop(&mut self) {
        self.release_resources();
        if let Some(out) = self.picture_out.take() {
            out.destroy(&self.device);
        }
        if !self.device_taken {
            // SAFETY: `device` was not moved into `ParkedLent` and all resources above are destroyed.
            unsafe { ManuallyDrop::drop(&mut self.device) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The five binaries are whole words with the SPIR-V magic, so nothing here can have changed a shader.
    #[test]
    fn the_shaders_are_the_csharp_paths_binaries() {
        for (name, bytes) in [("shade", shaders::SHADE), ("scan", shaders::SCAN), ("clear", shaders::CLEAR), ("average", shaders::AVERAGE), ("add", shaders::ADD)] {
            assert!(bytes.len() % 4 == 0 && bytes.len() > 20, "{name}");
            assert_eq!(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]), 0x0723_0203, "{name}: the SPIR-V magic");
        }
    }

    /// The divide table as `Rdp.BuildDivideTable` builds it: the first, a middle and the last entry, and every shift in range.
    #[test]
    fn the_divide_table_is_the_hosts() {
        let table = build_divide_table();
        assert_eq!(table.len(), 0x8000);
        assert_eq!(table[0] & 0xF, 14);
        assert_eq!(table[0x4000] & 0xF, 0);
        assert_eq!(table[0x4000] >> 4, 0x4000);
        assert!(table.iter().all(|&t| (t & 0xF) <= 14));
    }
}
