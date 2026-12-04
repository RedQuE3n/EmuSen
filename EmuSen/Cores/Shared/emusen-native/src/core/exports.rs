//! The bodies of `core_exports!`, generic over the core so that dispatch stays static. Each takes the raw C
//! arguments; the safety contract of every function is the header's for its export.
#![allow(clippy::missing_safety_doc)]

use std::ffi::c_char;
use std::mem::size_of;
use std::sync::Arc;

use super::lend::{self, Lend, Loan};
use super::outbox::{Inner, Outbox, Route, library_log};
use super::sys::{CreateParams, DeviceFrame, DeviceLend, Event, FileEntry, FrameInfo, HwEvent, Machine, RasterPos, RawFrame, RingFrame, RingImage, RingLend, TraceRecord, caps, event, flags, kind, status};
use super::{Core, Create, File, Insert, Settings, SettingKind, desc};
use crate::debug;
use crate::ffi::{Status, copy_text, input};

/// One machine: the core, its queues, and what the crate last saw of it to raise events on change.
pub struct Instance<T> {
    pub core: T,
    pub outbox: Outbox,
    seen: Seen,
    /// The loans standing, each by the drive whose disc it lent (BORROW, §6.24).
    loans: Vec<(u32, Arc<Loan>)>,
    /// Since 1.17: each declared output as (port, output, level last raised, -1 for none), made when machine info is read.
    outputs: std::cell::RefCell<Vec<(u32, u32, i32)>>,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Seen {
    width: i32,
    height: i32,
    rate: i32,
    sizes: [i64; 2],
}

const NULL: i32 = status::NULL;

unsafe fn mutable<'a, T>(m: *mut Machine) -> Option<&'a mut Instance<T>> {
    unsafe { (m as *mut Instance<T>).as_mut() }
}

unsafe fn shared<'a, T>(m: *const Machine) -> Option<&'a Instance<T>> {
    unsafe { (m as *const Instance<T>).as_ref() }
}

unsafe fn slice_mut<'a, U>(p: *mut U, len: usize) -> &'a mut [U] {
    if p.is_null() || len == 0 { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(p, len) } }
}

unsafe fn slice<'a, U>(p: *const U, len: usize) -> &'a [U] {
    if p.is_null() || len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, len) } }
}

/// Copies `values` up to `len` into `out`; their whole count.
unsafe fn copy_values<U: Copy>(values: &[U], out: *mut U, len: usize) -> i64 {
    let out = unsafe { slice_mut(out, len) };
    let n = values.len().min(out.len());
    out[..n].copy_from_slice(&values[..n]);
    values.len() as i64
}

/// The words for a code shared by every core, or `None` for one of the core's band.
pub fn shared_words(code: i32) -> Option<String> {
    let text = match code {
        0 => "success",
        status::NULL => "a null machine or buffer",
        status::TRUNCATED => "the state ended early",
        status::FOREIGN => "not this core's state",
        status::STATE_VERSION => "a state version this core does not read",
        status::BAD_STRING => "a string length the state format refuses",
        status::BUFFER_TOO_SMALL => "the buffer is too small",
        status::NOT_SUPPORTED => "not supported",
        status::NO_SUCH_SPACE => "no such memory space",
        status::READ_ONLY => "the memory space is read-only",
        status::UNKNOWN_SETTING => "a setting this core does not have",
        status::BAD_SETTING => "a setting value outside its domain",
        status::NO_SUCH_PORT => "no such controller port",
        status::BAD_FILE => "a file this core cannot use",
        status::BAD_STRUCT => "a structure smaller than its version 1.0 size",
        status::BAD_IMAGE => "an image this core cannot run",
        status::LID_CLOSED => "the drive's lid is closed",
        status::WRONG_MEDIA => "the drive holds another disc than the state was made with",
        status::NO_SUCH_DRIVE => "no such drive",
        status::NOT_EXPECTED => "the library serves other bytes than the approved build",
        status::FAULT_BASE => "an unexpected core fault",
        c if (status::FAULT_BASE - 63..=status::FAULT_BASE - 1).contains(&c) => return Some(format!("a reproduced .NET exception, kind {}", status::FAULT_BASE - c)),
        _ => return None,
    };
    Some(text.to_owned())
}

fn words<T: Core>(code: i32) -> String {
    T::status_text(code).or_else(|| shared_words(code)).unwrap_or_else(|| format!("status {code}"))
}

/// Records the outcome of a call: a failure's words as the last error, and a `LOG` event for new records.
fn settle_call<T: Core>(o: &mut Inner, r: Option<i32>) {
    let detail = o.detail.take();
    if let Some(code) = r {
        o.last_error = detail.unwrap_or_else(|| words::<T>(code));
    }
    o.announce();
}

/// A call that may change the machine: routed to its outbox, `end_call` after, its failure recorded.
fn call<T: Core, R>(inst: &mut Instance<T>, f: impl FnOnce(&mut T) -> Result<R, i32>) -> Result<R, i32> {
    let Instance { core, outbox, .. } = inst;
    let r = {
        let _route = Route::to(outbox);
        let r = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(core))) {
            Ok(r) => r,
            Err(payload) => {
                outbox.borrow_mut().detail = Some(crate::ffi::panic_message(payload));
                Err(status::FAULT_BASE)
            }
        };
        T::end_call();
        r
    };
    settle_call::<T>(&mut outbox.borrow_mut(), r.as_ref().err().copied());
    r
}

/// A call that only reads the machine.
fn look<'a, T: Core, R>(inst: &'a Instance<T>, f: impl FnOnce(&'a T) -> Result<R, i32>) -> Result<R, i32> {
    let r = {
        let _route = Route::to(&inst.outbox);
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&inst.core))) {
            Ok(r) => r,
            Err(payload) => {
                inst.outbox.borrow_mut().detail = Some(crate::ffi::panic_message(payload));
                Err(status::FAULT_BASE)
            }
        }
    };
    settle_call::<T>(&mut inst.outbox.borrow_mut(), r.as_ref().err().copied());
    r
}

fn status_of(r: Result<(), i32>) -> i32 {
    r.map_or_else(|e| e, |()| 0)
}

fn measure<T: Core>(core: &T) -> Seen {
    let f = core.frame_info();
    let snapshot = if T::CAPABILITIES & caps::SNAPSHOT != 0 { core.snapshot_size() as i64 } else { 0 };
    Seen { width: f.width, height: f.height, rate: core.audio_rate(), sizes: [core.state_size() as i64, snapshot] }
}

/// After a call that may change what the host has read: an event for each change. State sizes are measured only
/// where they may change (§6.9).
fn observe<T: Core>(inst: &mut Instance<T>, state: bool) {
    let core = &inst.core;
    let f = core.frame_info();
    let rate = core.audio_rate();
    let mut o = inst.outbox.borrow_mut();
    if (f.width, f.height) != (inst.seen.width, inst.seen.height) {
        o.push_event(event::GEOMETRY, f.width as i64, f.height as i64);
        (inst.seen.width, inst.seen.height) = (f.width, f.height);
    }
    if rate != inst.seen.rate {
        o.push_event(event::AUDIO_RATE, rate as i64, 0);
        inst.seen.rate = rate;
    }
    if state {
        let now = measure(core).sizes;
        for (k, (&n, &was)) in now.iter().zip(&inst.seen.sizes).enumerate() {
            if n != was {
                o.push_event(event::STATE_SIZE, n, k as i64);
            }
        }
        inst.seen.sizes = now;
    }
    for (port, output, last) in inst.outputs.borrow_mut().iter_mut() {
        let level = core.output_level(*port, *output) as i32;
        if level != *last {
            o.push_event(event::OUTPUT, ((*port as i64) << 32) | *output as i64, level as i64);
            *last = level;
        }
    }
    o.announce();
}

/// Settings text checked against the schema: every key known, every value in its domain, no key twice, and no
/// create-scope key unless `create`. With `fill`, every key absent takes its default.
pub fn resolve(schema: &[super::Setting], text: &[u8], create: bool, fill: bool) -> Result<Settings, (i32, String)> {
    let given = Settings::parse(text).map_err(|e| (e, "a settings line is not key=value UTF-8".to_owned()))?;
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (key, value) in given.pairs() {
        let Some(s) = schema.iter().find(|s| s.key == key) else {
            return Err((status::UNKNOWN_SETTING, format!("no setting {key}")));
        };
        if pairs.iter().any(|(k, _)| k == key) {
            return Err((status::BAD_SETTING, format!("{key} given twice")));
        }
        if !create && s.scope == super::Scope::Create {
            return Err((status::BAD_SETTING, format!("{key} is read only when a game is loaded")));
        }
        if !s.accepts(value) {
            let domain = match &s.kind {
                SettingKind::Switch => "true or false".to_owned(),
                SettingKind::Count { min, max, .. } => format!("a whole number from {min} to {max}"),
                SettingKind::Choice(c) => c.iter().map(|c| c.value.as_str()).collect::<Vec<_>>().join(", "),
                SettingKind::Text => "one line of text".to_owned(),
            };
            return Err((status::BAD_SETTING, format!("{key}={value} is not {domain}")));
        }
        pairs.push((key.to_owned(), value.to_owned()));
    }
    if fill {
        for s in schema {
            if !pairs.iter().any(|(k, _)| *k == s.key) {
                pairs.push((s.key.clone(), s.default.clone()));
            }
        }
    }
    Ok(Settings::from_pairs(pairs))
}

/// A refusal's words into create's error buffer: at most `len - 1` bytes, cut at a character boundary, then NUL.
unsafe fn write_error(out: *mut u8, len: usize, text: &str) {
    if out.is_null() || len == 0 {
        return;
    }
    let mut n = text.len().min(len - 1);
    while !text.is_char_boundary(n) {
        n -= 1;
    }
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), out, n);
        *out.add(n) = 0;
    }
}

// ---- A core's own extensions ---------------------------------------------------------------------------------

/// The core behind a machine handle `create` returned, for a core's own extension exports (§4.7 of
/// EmuSen_CoreAPI.md); `None` for null. No route is set, so the extension raises no events and writes no last error.
///
/// # Safety
/// `machine` must be null or a live handle this library's `create` returned for a machine of type `T`.
pub unsafe fn core_of<'a, T: Core>(machine: *const Machine) -> Option<&'a T> {
    unsafe { shared::<T>(machine) }.map(|inst| &inst.core)
}

/// [`core_of`], mutable.
///
/// # Safety
/// As [`core_of`], and no other reference to the machine may be live.
pub unsafe fn core_of_mut<'a, T: Core>(machine: *mut Machine) -> Option<&'a mut T> {
    unsafe { mutable::<T>(machine) }.map(|inst| &mut inst.core)
}

// ---- Library-level -------------------------------------------------------------------------------------------

pub unsafe fn abi_version<T: Core>() -> u32 {
    super::sys::ABI_VERSION
}

pub unsafe fn capabilities<T: Core>() -> u64 {
    T::CAPABILITIES
}

pub unsafe fn info<T: Core>(out: *mut u8, len: usize) -> i64 {
    unsafe { copy_text(&desc::info_json(&T::info(), T::CAPABILITIES, &T::battery_files, &T::battery_families, &T::starts_empty), out, len) }
}

pub unsafe fn settings_schema<T: Core>(out: *mut u8, len: usize) -> i64 {
    unsafe { copy_text(&desc::settings_json(&T::settings_schema()), out, len) }
}

pub unsafe fn firmware_for<T: Core>(image: *const u8, image_len: usize, out: *mut u8, len: usize) -> i64 {
    let list = T::firmware_for(unsafe { input(image, image_len) });
    unsafe { copy_text(&desc::firmware_json(&list), out, len) }
}

pub unsafe fn status_text<T: Core>(code: i32, out: *mut u8, len: usize) -> i64 {
    match T::status_text(code).or_else(|| shared_words(code)) {
        Some(text) => unsafe { copy_text(&text, out, len) },
        None => status::NOT_SUPPORTED as i64,
    }
}

pub unsafe fn set_crash_log<T: Core>(path: *const c_char) -> i32 {
    unsafe { crate::abi::install_crash_log(&T::info().name, path) }
}

pub unsafe fn log_drain<T: Core>(machine: *mut Machine, out: *mut u8, len: usize) -> i64 {
    let drain = |q: &mut super::outbox::LogQueue| if out.is_null() { q.waiting() as i64 } else { q.drain(unsafe { slice_mut(out, len) }) as i64 };
    match unsafe { mutable::<T>(machine) } {
        None => drain(&mut library_log()),
        Some(inst) => {
            let mut o = inst.outbox.borrow_mut();
            let n = drain(&mut o.log);
            if o.log.is_empty() {
                o.announced = false;
            }
            n
        }
    }
}

/// A host's struct as far as both sides know it (§4.2): refused when shorter than `least`, its 1.0 size; else the
/// first `min(size, ours)` bytes, the rest zero, which is what an absent field means.
unsafe fn prefix<S: Copy>(given: *const S, least: usize) -> Result<S, i32> {
    if given.is_null() {
        return Err(status::NULL);
    }
    // SAFETY: every struct of the interface begins with `size`, and the host gave at least those four bytes.
    let size = unsafe { (given as *const u32).read_unaligned() } as usize;
    if size < least {
        return Err(status::BAD_STRUCT);
    }
    let mut ours = std::mem::MaybeUninit::<S>::zeroed();
    // SAFETY: the host gave `size` bytes; no more than our own struct holds are copied, and every struct read this
    // way is integers and pointers, for which zero is a value.
    unsafe {
        std::ptr::copy_nonoverlapping(given as *const u8, ours.as_mut_ptr() as *mut u8, size.min(size_of::<S>()));
        Ok(ours.assume_init())
    }
}

/// What a call lends when its flag is set and the core claims `BORROW`: the image and the files from `FILE_MEDIA` up.
fn lent<'a, T: Core>(flag: bool, image: &'a [u8], files: &[File<'a>]) -> Option<Lend> {
    (flag && T::CAPABILITIES & caps::BORROW != 0).then(|| Lend::open(std::iter::once(image).chain(files.iter().filter(|f| f.which >= flags::FILE_MEDIA).map(|f| f.data))))
}

/// The host's array of `count` files of `size` bytes each, at least 1.0's, as slices, and since 1.16 the names of the
/// named files among them; a named file with no name or a name a host may not store is `BAD_FILE`.
unsafe fn file_list<'a>(files: *const FileEntry, count: usize, size: usize) -> Result<(Vec<File<'a>>, Vec<(u32, String)>), i32> {
    if count == 0 {
        return Ok((Vec::new(), Vec::new()));
    }
    if files.is_null() {
        super::detail("file_count is non-zero with a null files pointer");
        return Err(status::NULL);
    }
    if size < FileEntry::SIZE_1_0 || count.checked_mul(size).is_none() {
        return Err(status::BAD_STRUCT);
    }
    let mut list = Vec::with_capacity(count);
    let mut names = Vec::new();
    for i in 0..count {
        let mut f = std::mem::MaybeUninit::<FileEntry>::zeroed();
        // SAFETY: the host gave `count` elements of `size` bytes, each at least 1.0's; no more than ours is copied, and
        // a field past the host's element reads as zero, which is "absent".
        let f = unsafe {
            std::ptr::copy_nonoverlapping((files as *const u8).add(i * size), f.as_mut_ptr() as *mut u8, size.min(size_of::<FileEntry>()));
            f.assume_init()
        };
        if super::request::is_named(f.which) {
            match unsafe { super::request::text(f.name) } {
                Some(Ok(name)) if super::request::valid_name(&name) => names.push((f.which, name)),
                _ => {
                    super::detail(&format!("named file {} has no name a host may store", f.which));
                    return Err(status::BAD_FILE);
                }
            }
        }
        list.push(File { which: f.which, data: unsafe { input(f.data, f.len) } });
    }
    Ok((list, names))
}

/// Since 1.16: the image's path for a core claiming `IMAGE_PATH`, where the host gave one in UTF-8.
unsafe fn image_path_of<T: Core>(path: *const std::ffi::c_char) -> Option<String> {
    if T::CAPABILITIES & caps::IMAGE_PATH == 0 {
        return None;
    }
    unsafe { super::request::text(path) }.and_then(Result::ok)
}

// ---- Lifecycle ----------------------------------------------------------------------------------------------

/// Since 1.11: the system an image of no bytes asks for, which core info must say starts empty; else `BAD_IMAGE`.
unsafe fn empty_system<T: Core>(system: *const std::ffi::c_char) -> Result<String, i32> {
    let refuse = |why: String| {
        super::detail(&why);
        status::BAD_IMAGE
    };
    if system.is_null() {
        return Err(refuse("the image is empty and no system was named to start empty".into()));
    }
    // SAFETY: the host passes a NUL-terminated string valid for the call.
    let id = unsafe { std::ffi::CStr::from_ptr(system) }.to_str().map_err(|_| refuse("the system's id is not UTF-8".into()))?;
    if !T::info().systems.iter().any(|s| s.id == id) {
        return Err(refuse(format!("the image is empty and {id} is not a system of this core")));
    }
    if !T::starts_empty(id) {
        return Err(refuse(format!("the image is empty and {id} does not start with nothing in it")));
    }
    Ok(id.to_owned())
}

/// Since 1.15: the system a host routed an image to, `None` where it named none; one core info does not list, or one
/// not UTF-8, is `BAD_IMAGE` (EmuSen_CoreAPI.md §6.40).
unsafe fn routed_system<T: Core>(system: *const std::ffi::c_char) -> Result<Option<String>, i32> {
    if system.is_null() {
        return Ok(None);
    }
    let refuse = |why: String| {
        super::detail(&why);
        status::BAD_IMAGE
    };
    // SAFETY: the host passes a NUL-terminated string valid for the call.
    let id = unsafe { std::ffi::CStr::from_ptr(system) }.to_str().map_err(|_| refuse("the system's id is not UTF-8".into()))?;
    if !T::info().systems.iter().any(|s| s.id == id) {
        return Err(refuse(format!("the image was routed to {id}, which is not a system of this core")));
    }
    Ok(Some(id.to_owned()))
}

/// Which create a request reaches: an empty console, a routed system's machine, or the core's own choice.
enum Made {
    Empty(String),
    Routed(String),
    Chosen,
}

pub unsafe fn create<T: Core>(params: *const CreateParams, status_out: *mut i32) -> *mut Machine {
    let outbox = Outbox::default();
    let mut error: (*mut u8, usize) = (std::ptr::null_mut(), 0);
    let made = {
        let _route = Route::to(&outbox);
        let r = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let p = unsafe { prefix(params, CreateParams::SIZE_1_0) }?;
            error = (p.error, p.error_len);
            if p.file_count > 0 && p.files.is_null() {
                super::detail("file_count is non-zero with a null files pointer");
                return Err(status::NULL);
            }
            if p.file_count > 0 && p.file_size < FileEntry::SIZE_1_0 {
                return Err(status::BAD_STRUCT);
            }
            let (files, names) = unsafe { file_list(p.files, p.file_count, p.file_size) }?;
            let extras = super::request::Request { image_path: unsafe { image_path_of::<T>(p.image_path) }, names };
            let settings = resolve(&T::settings_schema(), unsafe { input(p.settings, p.settings_len) }, true, true).map_err(|(code, why)| {
                super::detail(&why);
                code
            })?;
            // A lend reaches only a core that claims the bit, and only whole: a struct shorter than 1.9's is no lend.
            let device = match (T::CAPABILITIES & caps::DEVICE_PICTURE != 0, p.device.is_null()) {
                (true, false) => {
                    let lend = unsafe { prefix(p.device, size_of::<DeviceLend>()) }?;
                    (lend.get_instance_proc_addr.is_some() && lend.device != 0).then_some(lend)
                }
                _ => None,
            };
            let request = Create { image: unsafe { input(p.image, p.image_len) }, settings, files, pixel_formats: p.pixel_formats | 1, host_abi_version: p.host_abi_version, shared_removable: p.flags & flags::CREATE_SHARED_REMOVABLE != 0, shared_console: p.flags & flags::CREATE_SHARED_CONSOLE != 0, device };
            let which = match request.image.is_empty() {
                true => Made::Empty(unsafe { empty_system::<T>(p.system) }?),
                false => unsafe { routed_system::<T>(p.system) }?.map_or(Made::Chosen, Made::Routed),
            };
            let lend = lent::<T>(p.flags & flags::CREATE_LENT != 0 && !matches!(which, Made::Empty(_)), request.image, &request.files);
            let made = super::request::with(extras, || match &which {
                Made::Empty(system) => T::create_empty(system, &request),
                Made::Routed(system) => T::create_as(system, &request),
                Made::Chosen => T::create(&request),
            });
            let loan = lend.map(Lend::close);
            match (made, loan) {
                (Ok(core), loan) => Ok((core, loan)),
                (Err(code), loan) => {
                    if let Some(loan) = loan {
                        lend::ended(loan, &T::info().name, "after a create it refused");
                    }
                    Err(code)
                }
            }
        })) {
            Ok(r) => r,
            Err(payload) => {
                super::detail(&crate::ffi::panic_message(payload));
                Err(status::FAULT_BASE)
            }
        };
        T::end_call();
        r
    };
    let (machine, code) = match made {
        Ok((core, loan)) => {
            let seen = measure(&core);
            let drive = core.drives().first().map_or(0, |d| d.drive);
            let inst = Box::new(Instance { core, outbox, seen, loans: loan.map(|l| (drive, l)).into_iter().collect(), outputs: Default::default() });
            inst.outbox.borrow_mut().announce();
            (Box::into_raw(inst) as *mut Machine, 0)
        }
        Err(code) => {
            let mut o = outbox.into_inner();
            let text = o.detail.take().unwrap_or_else(|| words::<T>(code));
            unsafe { write_error(error.0, error.1, &text) };
            library_log().append(&mut o.log);
            (std::ptr::null_mut(), code)
        }
    };
    if let Some(s) = unsafe { status_out.as_mut() } {
        *s = code;
    }
    machine
}

pub unsafe fn free<T: Core>(machine: *mut Machine) -> i32 {
    if machine.is_null() {
        return NULL;
    }
    let inst = unsafe { Box::from_raw(machine as *mut Instance<T>) };
    let Instance { core, outbox, loans, .. } = *inst;
    drop(core);
    for (_, loan) in loans {
        lend::ended(loan, &T::info().name, "at free");
    }
    library_log().append(&mut outbox.into_inner().log);
    0
}

pub unsafe fn reset<T: Core>(machine: *mut Machine) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let r = call(inst, |c| c.reset());
    observe(inst, true);
    status_of(r)
}

pub unsafe fn machine_info<T: Core>(machine: *const Machine, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    let core = &inst.core;
    let measured = desc::Measured {
        space_size: &|id| core.space_size(id).ok(),
        battery_len: &|which| core.battery(which).ok().map(|(d, _)| d.len() as i64),
        capabilities: T::CAPABILITIES,
        picture_settles: core.picture_settles(),
        raw: &if T::CAPABILITIES & caps::RAW_PICTURE != 0 { core.raw_encodings() } else { Vec::new() },
        units: &if T::CAPABILITIES & caps::DEBUG_REGISTERS != 0 { core.units() } else { Vec::new() },
        telemetry: &if T::CAPABILITIES & caps::TELEMETRY != 0 { core.counters() } else { Vec::new() },
        named: &core.named_files(),
        audio_rate_exact: core.audio_rate_exact(),
        snapshot_offered: core.snapshot_offered(),
        outputs: &[],
    };
    let outputs = core.outputs();
    let drives = if T::CAPABILITIES & caps::MEDIA != 0 { core.drives() } else { Vec::new() };
    let text = desc::machine_info_json(&core.machine_info(), &desc::Measured { outputs: &outputs, ..measured }, &drives);
    *inst.outputs.borrow_mut() = outputs.iter().map(|o| (o.port, o.output, -1)).collect();
    unsafe { copy_text(&text, out, len) }
}

pub unsafe fn last_error<T: Core>(machine: *const Machine, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    unsafe { copy_text(&inst.outbox.borrow().last_error, out, len) }
}

// ---- A frame -------------------------------------------------------------------------------------------------

pub unsafe fn advance<T: Core>(machine: *mut Machine, detail: *mut u64) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let mut word = 0u64;
    let r = call(inst, |c| c.advance(&mut word));
    observe(inst, false);
    if let Some(d) = unsafe { detail.as_mut() } {
        *d = word;
    }
    status_of(r)
}

pub unsafe fn present<T: Core>(machine: *mut Machine) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let r = call(inst, |c| c.present());
    observe(inst, false);
    status_of(r)
}

pub unsafe fn set_options<T: Core>(machine: *mut Machine, bits: u32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    status_of(call(inst, |c| {
        c.set_options(bits & flags::OPTION_SKIP_RENDERING);
        Ok(())
    }))
}

pub unsafe fn frame_count<T: Core>(machine: *const Machine) -> i64 {
    unsafe { shared::<T>(machine) }.map_or(NULL as i64, |i| i.core.frame_count())
}

pub unsafe fn phases<T: Core>(machine: *const Machine, out: *mut i64, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    unsafe { copy_values(&inst.core.phases(), out, len) }
}

pub unsafe fn events<T: Core>(machine: *mut Machine, out: *mut Event, count: usize, event_size: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    let mut o = inst.outbox.borrow_mut();
    if out.is_null() {
        return o.events.len() as i64;
    }
    if event_size < size_of::<Event>() {
        return status::BAD_STRUCT as i64;
    }
    let n = count.min(o.events.len());
    for (i, e) in o.events.drain(..n).enumerate() {
        // SAFETY: element i of `count`, `event_size` bytes each; `size` is the host's and is not written.
        unsafe {
            let at = (out as *mut u8).add(i * event_size);
            std::ptr::copy_nonoverlapping((&e as *const Event as *const u8).add(4), at.add(4), size_of::<Event>() - 4);
        }
    }
    n as i64
}

// ---- Picture -------------------------------------------------------------------------------------------------

pub unsafe fn frame_info<T: Core>(machine: *const Machine, out: *mut FrameInfo) -> i32 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL };
    if out.is_null() {
        return NULL;
    }
    let size = unsafe { std::ptr::read_unaligned(out as *const u32) } as usize;
    if size < FrameInfo::SIZE_1_0 {
        return status::BAD_STRUCT;
    }
    let mut f = inst.core.frame_info();
    if T::CAPABILITIES & caps::FRAME_SERIAL == 0 {
        f.serial = inst.core.frame_count();
    }
    if T::CAPABILITIES & caps::ROW_REPEAT == 0 {
        f.row_repeat = 1;
    }
    // Everything after `size` that both sides know (since 1.13 a host's struct of 56 bytes has no `lines`); `size` stays the host's.
    unsafe { std::ptr::copy_nonoverlapping((&f as *const FrameInfo as *const u8).add(4), (out as *mut u8).add(4), size.min(size_of::<FrameInfo>()) - 4) };
    0
}

/// 1 with the frame's picture on the device, 0 when `frame_copy` has it (since 1.9, `DEVICE_PICTURE`).
pub unsafe fn frame_device<T: Core>(machine: *mut Machine, out: *mut DeviceFrame) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    if out.is_null() {
        return NULL;
    }
    if (unsafe { std::ptr::read_unaligned(out as *const u32) } as usize) < size_of::<DeviceFrame>() {
        return status::BAD_STRUCT;
    }
    match inst.core.frame_device() {
        Ok(Some(f)) => {
            // Everything after `size`, which stays the host's.
            unsafe { std::ptr::copy_nonoverlapping((&f as *const DeviceFrame as *const u8).add(4), (out as *mut u8).add(4), size_of::<DeviceFrame>() - 4) };
            1
        }
        Ok(None) => 0,
        Err(code) => code,
    }
}

/// The host's ring (since 1.18, `DEVICE_RING`), its images read at the element size the host gives; a null ring withdraws it.
pub unsafe fn ring_lend<T: Core>(machine: *mut Machine, ring: *const RingLend) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let Some(r) = (unsafe { ring.as_ref() }) else { return status_of(call(inst, |c| c.ring_lend(None))) };
    if (r.size as usize) < size_of::<RingLend>() || (r.count > 0 && (r.images.is_null() || r.image_size < size_of::<RingImage>() || (r.count as usize).checked_mul(r.image_size).is_none())) {
        return status::BAD_STRUCT;
    }
    let images = (0..r.count as usize).map(|i| unsafe { std::ptr::read_unaligned((r.images as *const u8).add(i * r.image_size) as *const RingImage) }).collect();
    let given = super::Ring { images, ready: r.ready, done: r.done, device_uuid: r.device_uuid, driver_uuid: r.driver_uuid };
    status_of(call(inst, |c| c.ring_lend(Some(&given))))
}

/// The frame's picture in the ring (since 1.18): 1 with `out` filled but its size, 0 where it is not there.
pub unsafe fn frame_ring<T: Core>(machine: *mut Machine, out: *mut RingFrame) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    if out.is_null() {
        return NULL;
    }
    if (unsafe { std::ptr::read_unaligned(out as *const u32) } as usize) < size_of::<RingFrame>() {
        return status::BAD_STRUCT;
    }
    match call(inst, |c| c.frame_ring()) {
        Ok(Some(f)) => {
            unsafe { std::ptr::copy_nonoverlapping((&f as *const RingFrame as *const u8).add(4), (out as *mut u8).add(4), size_of::<RingFrame>() - 4) };
            1
        }
        Ok(None) => 0,
        Err(code) => code,
    }
}

/// Keeps the encodings of `mask` from the next advance (since 1.10, `RAW_PICTURE`); a bit past the list changes nothing.
pub unsafe fn raw_select<T: Core>(machine: *mut Machine, mask: u64) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let listed = inst.core.raw_encodings().len();
    if listed < 64 && mask >> listed != 0 {
        return status::NOT_SUPPORTED;
    }
    status_of(call(inst, |c| c.raw_select(mask)))
}

/// 1 with the shape of the frame's raw picture in encoding `raw`, 0 when the frame has none (since 1.10).
pub unsafe fn raw_info<T: Core>(machine: *const Machine, raw: u32, out: *mut RawFrame) -> i32 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL };
    if out.is_null() {
        return NULL;
    }
    if (unsafe { std::ptr::read_unaligned(out as *const u32) } as usize) < size_of::<RawFrame>() {
        return status::BAD_STRUCT;
    }
    let (f, answer) = match inst.core.raw_frame(raw) {
        Ok(Some((f, values))) => (RawFrame { bytes: values.len() as i64, ..f }, 1),
        Ok(None) => (RawFrame::default(), 0),
        Err(code) => return code,
    };
    // Everything after `size`, which stays the host's.
    unsafe { std::ptr::copy_nonoverlapping((&f as *const RawFrame as *const u8).add(4), (out as *mut u8).add(4), size_of::<RawFrame>() - 4) };
    answer
}

/// The frame's raw picture in encoding `raw`, copied out; 0 bytes when it has none (since 1.10).
pub unsafe fn raw_copy<T: Core>(machine: *const Machine, raw: u32, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    match inst.core.raw_frame(raw) {
        Ok(Some((_, values))) => unsafe { copy_values(values, out, len) },
        Ok(None) => 0,
        Err(code) => code as i64,
    }
}

/// The picture copied out; a core may make it here, as one whose frame is on a ring reads it back (EmuSen_CoreAPI.md §6.43).
pub unsafe fn frame_copy<T: Core>(machine: *const Machine, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine as *mut Machine) }) else { return NULL as i64 };
    unsafe { copy_values(inst.core.frame(), out, len) }
}

// ---- Sound ---------------------------------------------------------------------------------------------------

pub unsafe fn audio_rate<T: Core>(machine: *const Machine) -> i32 {
    unsafe { shared::<T>(machine) }.map_or(NULL, |i| i.core.audio_rate())
}

pub unsafe fn audio_buffered<T: Core>(machine: *const Machine) -> i64 {
    unsafe { shared::<T>(machine) }.map_or(NULL as i64, |i| i.core.audio_buffered() as i64)
}

pub unsafe fn audio_drain<T: Core>(machine: *mut Machine, out: *mut i16, len: usize, max_frames: i64, rate: *mut i32) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    let now = inst.core.audio_rate();
    if let Some(r) = unsafe { rate.as_mut() } {
        *r = now;
    }
    if out.is_null() {
        return inst.core.audio_buffered() as i64;
    }
    if max_frames <= 0 {
        return 0;
    }
    let n = inst.core.drain_audio(unsafe { slice_mut(out, len) }, max_frames as usize);
    let after = inst.core.audio_rate();
    if after != inst.seen.rate {
        inst.outbox.borrow_mut().push_event(event::AUDIO_RATE, after as i64, 0);
        inst.seen.rate = after;
    }
    n as i64
}

pub unsafe fn set_audio_limit<T: Core>(machine: *mut Machine, samples: u64) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    inst.core.set_audio_limit(samples as usize);
    0
}

pub unsafe fn audio_peek<T: Core>(machine: *const Machine, out: *mut i16, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    inst.core.peek_audio(unsafe { slice_mut(out, len) }) as i64
}

pub unsafe fn set_mutes<T: Core>(machine: *mut Machine, mask: u32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    status_of(call(inst, |c| c.set_mutes(mask)))
}

// ---- Input ---------------------------------------------------------------------------------------------------

pub unsafe fn set_buttons<T: Core>(machine: *mut Machine, port: u32, mask: u32, changed: u32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    status_of(inst.core.set_buttons(port, mask, changed))
}

pub unsafe fn set_axis<T: Core>(machine: *mut Machine, port: u32, axis: u32, value: f64) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    status_of(call(inst, |c| c.set_axis(port, axis, value)))
}

// ---- State ---------------------------------------------------------------------------------------------------

fn kind_size<T: Core>(core: &T, k: u32) -> Result<usize, i32> {
    match k {
        kind::FULL => Ok(core.state_size()),
        kind::SNAPSHOT if T::CAPABILITIES & caps::SNAPSHOT != 0 && core.snapshot_offered() => Ok(core.snapshot_size()),
        _ => Err(status::NOT_SUPPORTED),
    }
}

pub unsafe fn state_size<T: Core>(machine: *const Machine, k: u32) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    look(inst, |c| kind_size(c, k)).map_or_else(|e| e as i64, |n| n as i64)
}

pub unsafe fn state_save<T: Core>(machine: *mut Machine, k: u32, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    let query = out.is_null();
    let out = unsafe { slice_mut(out, len) };
    call(inst, |c| {
        let size = kind_size(c, k)?;
        if query {
            return Ok(size);
        }
        c.settle();
        match k {
            kind::FULL => c.save_state(out).map_err(|e| e.status()),
            _ => c.save_snapshot(out),
        }
    })
    .map_or_else(|e| e as i64, |n| n as i64)
}

pub unsafe fn state_load<T: Core>(machine: *mut Machine, data: *const u8, len: usize) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let r = call(inst, |c| c.load_state(unsafe { input(data, len) }).map_err(|e| e.status()));
    observe(inst, true);
    status_of(r)
}

pub unsafe fn state_layout<T: Core>(machine: *const Machine, k: u32, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    let text = look(inst, |c| {
        kind_size(c, k)?;
        Ok(if k == kind::FULL { c.layout() } else { c.snapshot_layout() })
    });
    match text {
        Ok(t) => unsafe { copy_text(&t, out, len) },
        Err(e) => e as i64,
    }
}

// ---- Memory and battery --------------------------------------------------------------------------------------

pub unsafe fn space_size<T: Core>(machine: *const Machine, space: u32) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    look(inst, |c| c.space_size(space)).unwrap_or_else(|e| e as i64)
}

pub unsafe fn space_read<T: Core>(machine: *mut Machine, space: u32, address: u32, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    call(inst, |c| {
        c.space_size(space)?;
        if !out.is_null() {
            c.space_read(space, address, unsafe { slice_mut(out, len) })?;
        }
        Ok(len as i64)
    })
    .unwrap_or_else(|e| e as i64)
}

pub unsafe fn space_write<T: Core>(machine: *mut Machine, space: u32, address: u32, data: *const u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    call(inst, |c| c.space_write(space, address, unsafe { input(data, len) }).map(|()| len as i64)).unwrap_or_else(|e| e as i64)
}

pub unsafe fn battery<T: Core>(machine: *const Machine, which: u32, out: *mut u8, len: usize, bits: *mut u32) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    match look(inst, |c| c.battery(which)) {
        Ok((data, f)) => {
            if let Some(b) = unsafe { bits.as_mut() } {
                *b = f;
            }
            unsafe { copy_values(data, out, len) }
        }
        Err(e) => e as i64,
    }
}

pub unsafe fn battery_saved<T: Core>(machine: *mut Machine, which: u32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    status_of(call(inst, |c| c.battery_saved(which)))
}

// ---- Cheats and settings -------------------------------------------------------------------------------------

unsafe fn checked_words<'a, U>(ptr: *const U, count: usize, stride: usize) -> Result<&'a [U], i32> {
    if count > 0 && ptr.is_null() {
        return Err(NULL);
    }
    let Some(len) = count.checked_mul(stride) else { return Err(status::BAD_STRUCT) };
    Ok(unsafe { slice(ptr, len) })
}

pub unsafe fn set_rom_patches<T: Core>(machine: *mut Machine, triples: *const u32, count: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    let words = match unsafe { checked_words(triples, count, 3) } {
        Ok(w) => w,
        Err(e) => return e as i64,
    };
    call(inst, |c| c.set_rom_patches(words)).map_or_else(|e| e as i64, |()| count as i64)
}

pub unsafe fn set_cheat_pokes<T: Core>(machine: *mut Machine, quads: *const u32, count: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    let words = match unsafe { checked_words(quads, count, 4) } {
        Ok(w) => w,
        Err(e) => return e as i64,
    };
    call(inst, |c| c.set_cheat_pokes(words)).map_or_else(|e| e as i64, |()| count as i64)
}

pub unsafe fn set_settings<T: Core>(machine: *mut Machine, text: *const u8, len: usize) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let text = unsafe { input(text, len) };
    let r = call(inst, |c| {
        let settings = resolve(&T::settings_schema(), text, false, false).map_err(|(code, why)| {
            super::detail(&why);
            code
        })?;
        c.set_settings(&settings)
    });
    observe(inst, true);
    status_of(r)
}

pub unsafe fn setting_notes<T: Core>(machine: *const Machine, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    unsafe { copy_text(&desc::notes_json(&inst.core.setting_notes()), out, len) }
}

// ---- Media (since 1.1) ---------------------------------------------------------------------------------------

pub unsafe fn media_lid<T: Core>(machine: *mut Machine, drive: u32, open: u32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    if open > 1 {
        return status::NOT_SUPPORTED;
    }
    let r = call(inst, |c| c.media_lid(drive, open == 1));
    observe(inst, true);
    status_of(r)
}

pub unsafe fn media_insert<T: Core>(machine: *mut Machine, drive: u32, media: *const super::sys::Media) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let m = match unsafe { prefix(media, std::mem::offset_of!(super::sys::Media, image_path)) } {
        Ok(m) => m,
        Err(code) => return code,
    };
    if m.file_count > 0 && m.file_size < FileEntry::SIZE_1_0 {
        return status::BAD_STRUCT;
    }
    let (files, names) = match unsafe { file_list(m.files, m.file_count, m.file_size) } {
        Ok(f) => f,
        Err(code) => return code,
    };
    let insert = Insert { image: if m.image.is_null() { None } else { Some(unsafe { input(m.image, m.image_len) }) }, files, restore: m.flags & flags::MEDIA_RESTORE != 0 };
    let extras = super::request::Request { image_path: unsafe { image_path_of::<T>(m.image_path) }, names };
    let lend = insert.image.and_then(|image| lent::<T>(m.flags & flags::MEDIA_LENT != 0, image, &insert.files));
    let r = super::request::with(extras, || call(inst, |c| c.media_insert(drive, &insert)));
    let loan = lend.map(Lend::close);
    let name = || T::info().name;
    match r {
        // The drive's earlier disc is gone from the core, so its loan ends; the new disc's stands in its place.
        Ok(()) => {
            while let Some(at) = inst.loans.iter().position(|l| l.0 == drive) {
                lend::ended(inst.loans.swap_remove(at).1, &name(), "after an insert replaced that disc");
            }
            inst.loans.extend(loan.map(|l| (drive, l)));
        }
        Err(_) => {
            if let Some(loan) = loan {
                lend::ended(loan, &name(), "after an insert it refused");
            }
        }
    }
    observe(inst, true);
    status_of(r)
}

// ---- Telemetry and presence (since 1.13) ----------------------------------------------------------------------

/// `TELEMETRY`: the counters' values in machine info's order, `min(len, count)` copied; their count. Never allocates.
pub unsafe fn telemetry<T: Core>(machine: *const Machine, out: *mut i64, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    inst.core.telemetry(unsafe { slice_mut(out, len) }) as i64
}

/// `PRESENCE`: a controller in `port` (1) or none (0); any other value is refused before the core sees it.
pub unsafe fn set_present<T: Core>(machine: *mut Machine, port: u32, present: u32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    if present > 1 {
        return status::NOT_SUPPORTED;
    }
    status_of(call(inst, |c| c.set_present(port, present == 1)))
}

// ---- Debug ---------------------------------------------------------------------------------------------------

fn hooks<'a, T: Core + 'a>(machine: *mut Machine) -> Result<&'a mut debug::Hooks, i32> {
    let inst = unsafe { mutable::<T>(machine) }.ok_or(NULL)?;
    inst.core.debug_hooks().ok_or(status::NOT_SUPPORTED)
}

pub unsafe fn debug_set<T: Core>(machine: *mut Machine, bits: u32, depth_target: i32, depth_guard: i32) -> i32 {
    hooks::<T>(machine).map_or_else(|e| e, |h| {
        h.configure(bits, depth_target, depth_guard);
        0
    })
}

pub unsafe fn debug_set_stack<T: Core>(machine: *mut Machine, pairs: *const u32, count: usize) -> i32 {
    let h = match hooks::<T>(machine) {
        Ok(h) => h,
        Err(e) => return e,
    };
    let values = match unsafe { checked_words(pairs, count, 2) } {
        Ok(v) => v,
        Err(e) => return e,
    };
    h.set_stack(&values.chunks_exact(2).map(|p| (p[0], p[1])).collect::<Vec<_>>());
    0
}

pub unsafe fn debug_set_breakpoints<T: Core>(machine: *mut Machine, processor: u32, pairs: *const i32, count: usize) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let values = match unsafe { checked_words(pairs, count, 2) } {
        Ok(v) => v,
        Err(e) => return e,
    };
    status_of(call(inst, |c| c.debug_breakpoints(processor, values)))
}

pub unsafe fn debug_set_ranges<T: Core>(machine: *mut Machine, which: u32, triples: *const u32, count: usize) -> i32 {
    let h = match hooks::<T>(machine) {
        Ok(h) => h,
        Err(e) => return e,
    };
    let values = match unsafe { checked_words(triples, count, 3) } {
        Ok(v) => v,
        Err(e) => return e,
    };
    let known = which <= debug::range::BREAK || (T::CAPABILITIES & caps::DEBUG_READS != 0 && which <= debug::range::READ_BREAK);
    if known && h.set_ranges(which, values) { 0 } else { status::NOT_SUPPORTED }
}

pub unsafe fn debug_run_frame<T: Core>(machine: *mut Machine, bits: u32, processor: *mut u32, pc: *mut u64, detail: *mut u64) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    let mut word = 0u64;
    let r = call(inst, |c| c.debug_run_frame(bits, &mut word));
    observe(inst, false);
    let stopped = inst.core.debug_stopped();
    if let Some(p) = unsafe { processor.as_mut() } {
        *p = stopped;
    }
    if let Some(p) = unsafe { pc.as_mut() } {
        *p = inst.core.debug_pc(stopped).unwrap_or(0);
    }
    if let Some(d) = unsafe { detail.as_mut() } {
        *d = word;
    }
    r.map_or_else(|e| e, |why| why as i32)
}

pub unsafe fn debug_writes<T: Core>(machine: *mut Machine, out: *mut u32, len: usize) -> i64 {
    hooks::<T>(machine).map_or_else(|e| e as i64, |h| debug::drain(&mut h.writes_log, unsafe { slice_mut(out, len) }, |w: &debug::Write| [w.space, w.address, w.value, w.pc]) as i64)
}

pub unsafe fn debug_reads<T: Core>(machine: *mut Machine, out: *mut u32, len: usize) -> i64 {
    hooks::<T>(machine).map_or_else(|e| e as i64, |h| debug::drain(&mut h.reads_log, unsafe { slice_mut(out, len) }, |r: &debug::Read| [r.space, r.address, r.value, r.pc, r.kind]) as i64)
}

pub unsafe fn debug_calls<T: Core>(machine: *mut Machine, out: *mut u32, len: usize) -> i64 {
    hooks::<T>(machine).map_or_else(|e| e as i64, |h| debug::drain(&mut h.calls_log, unsafe { slice_mut(out, len) }, |c: &debug::Call| [c.kind, c.source, c.target]) as i64)
}

pub unsafe fn debug_profile<T: Core>(machine: *mut Machine, out: *mut i64, len: usize) -> i64 {
    hooks::<T>(machine).map_or_else(|e| e as i64, |h| debug::drain_profile(h, unsafe { slice_mut(out, len) }) as i64)
}

pub unsafe fn debug_coverage<T: Core>(machine: *mut Machine, processor: u32, out: *mut u8, len: usize, recorded: *mut i64) -> i64 {
    hooks::<T>(machine).map_or_else(|e| e as i64, |h| {
        let mut n = 0i64;
        let r = debug::drain_coverage(h, processor as usize, unsafe { slice_mut(out, len) }, &mut n);
        if let Some(p) = unsafe { recorded.as_mut() } {
            *p = n;
        }
        r as i64
    })
}

pub unsafe fn debug_counters<T: Core>(machine: *mut Machine, out: *mut i64, len: usize) -> i64 {
    hooks::<T>(machine).map_or_else(|e| e as i64, |h| unsafe { copy_values(&h.counters(), out, len) })
}

pub unsafe fn debug_pc<T: Core>(machine: *const Machine, processor: u32, pc: *mut u64) -> i32 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL };
    match inst.core.debug_pc(processor) {
        Some(v) => {
            if let Some(p) = unsafe { pc.as_mut() } {
                *p = v;
            }
            0
        }
        None => status::NOT_SUPPORTED,
    }
}

pub unsafe fn debug_registers<T: Core>(machine: *const Machine, processor: u32, out: *mut i64, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    match look(inst, |c| c.debug_registers(processor)) {
        Ok(values) => unsafe { copy_values(&values, out, len) },
        Err(e) => e as i64,
    }
}

/// `DEBUG_TRANSLATE` (since 1.13): 1 with the bus address written, 0 where nothing maps it, or a status.
pub unsafe fn debug_translate<T: Core>(machine: *const Machine, processor: u32, address: u32, bus: *mut u32) -> i32 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL };
    match look(inst, |c| c.debug_translate(processor, address)) {
        Ok(Some(at)) => {
            if let Some(b) = unsafe { bus.as_mut() } {
                *b = at;
            }
            1
        }
        Ok(None) => 0,
        Err(e) => e,
    }
}

pub unsafe fn debug_disassemble<T: Core>(machine: *mut Machine, processor: u32, space: u32, address: u32, count: u32, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    match call(inst, |c| c.debug_disassemble(processor, space, address, count)) {
        Ok(list) => unsafe { copy_text(&desc::disassembly_json(&list), out, len) },
        Err(e) => e as i64,
    }
}

/// `DEBUG_SET_REGISTER` (since 1.20): writes register `index` of processor or unit `processor`.
pub unsafe fn debug_set_register<T: Core>(machine: *mut Machine, processor: u32, index: u32, value: u64) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    status_of(call(inst, |c| c.debug_set_register(processor, index, value)))
}

/// `DEBUG_DISASSEMBLE_EX` (since 1.20): disassembles with `EMUSEN_DISASM_*` mode overrides.
pub unsafe fn debug_disassemble_ex<T: Core>(machine: *mut Machine, processor: u32, space: u32, address: u32, count: u32, mode_flags: u32, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    if mode_flags & !debug::disasm::ALL != 0 {
        return status::NOT_SUPPORTED as i64;
    }
    match call(inst, |c| c.debug_disassemble_ex(processor, space, address, count, mode_flags)) {
        Ok(list) => unsafe { copy_text(&desc::disassembly_json(&list), out, len) },
        Err(e) => e as i64,
    }
}

/// `DEBUG_TRACE` (since 1.20): arms instruction tracing by `processor_mask` and `EMUSEN_TRACE_CFG_*` flags.
pub unsafe fn debug_set_trace<T: Core>(machine: *mut Machine, processor_mask: u32, trace_flags: u32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    if trace_flags & !debug::trace_cfg::ALL != 0 {
        return status::NOT_SUPPORTED;
    }
    status_of(call(inst, |c| {
        if processor_mask != 0 {
            let procs = c.machine_info().processors;
            for bit in 0..32u32 {
                if processor_mask & (1u32 << bit) != 0 && !procs.iter().any(|p| p.id == bit) {
                    return Err(status::NOT_SUPPORTED);
                }
            }
        }
        c.debug_set_trace(processor_mask, trace_flags)
    }))
}

/// `DEBUG_TRACE` (since 1.20): drains up to `count` trace records at stride `record_size`, or returns waiting count if `out` is null.
pub unsafe fn debug_trace<T: Core>(machine: *mut Machine, out: *mut TraceRecord, count: usize, record_size: usize) -> i64 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL as i64 };
    if out.is_null() {
        return look(inst, |c| c.debug_trace_waiting()).map_or_else(|e| e as i64, |n| n as i64);
    }
    if record_size < size_of::<TraceRecord>() || count.checked_mul(record_size).is_none() {
        return status::BAD_STRUCT as i64;
    }
    let waiting = match look(inst, |c| c.debug_trace_waiting()) {
        Ok(w) => w,
        Err(e) => return e as i64,
    };
    let n = count.min(waiting);
    if n == 0 {
        return 0;
    }
    let mut buf = vec![TraceRecord::default(); n];
    let copied = match call(inst, |c| c.debug_trace_drain(&mut buf)) {
        Ok(c) => c.min(n),
        Err(e) => return e as i64,
    };
    for (i, rec) in buf[..copied].iter().enumerate() {
        unsafe {
            let at = (out as *mut u8).add(i * record_size);
            std::ptr::copy_nonoverlapping((rec as *const TraceRecord as *const u8).add(4), at.add(4), size_of::<TraceRecord>() - 4);
        }
    }
    copied as i64
}

/// `DEBUG_EVENTS` (since 1.20): arms hardware event logging and raster halt targets.
pub unsafe fn debug_set_events<T: Core>(machine: *mut Machine, categories: u32, stop_scanline: i32, stop_dot: i32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    if categories & !debug::hw_event::ALL != 0 {
        return status::NOT_SUPPORTED;
    }
    let valid_raster = match stop_scanline {
        debug::raster::NONE => stop_dot == debug::raster::NONE,
        debug::raster::ANY => stop_dot >= 0,
        s if s >= 0 => stop_dot == debug::raster::NONE || stop_dot >= 0,
        _ => false,
    };
    if !valid_raster {
        return status::NOT_SUPPORTED;
    }
    status_of(call(inst, |c| c.debug_set_events(categories, stop_scanline, stop_dot)))
}

/// `DEBUG_EVENTS` (since 1.20): copies min(count, total) hardware events from `which` at stride `event_size`, returning total count.
pub unsafe fn debug_events<T: Core>(machine: *const Machine, which: u32, out: *mut HwEvent, count: usize, event_size: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    if which > debug::hw_events::CURRENT_FRAME {
        return status::NOT_SUPPORTED as i64;
    }
    if !out.is_null() && (event_size < size_of::<HwEvent>() || count.checked_mul(event_size).is_none()) {
        return status::BAD_STRUCT as i64;
    }
    match look(inst, |c| c.debug_events(which)) {
        Ok(events) => {
            if !out.is_null() {
                let n = count.min(events.len());
                for (i, ev) in events[..n].iter().enumerate() {
                    unsafe {
                        let at = (out as *mut u8).add(i * event_size);
                        std::ptr::copy_nonoverlapping((ev as *const HwEvent as *const u8).add(4), at.add(4), size_of::<HwEvent>() - 4);
                    }
                }
            }
            events.len() as i64
        }
        Err(e) => e as i64,
    }
}

/// `DEBUG_EVENTS` (since 1.20): writes the current raster position and frame dimensions into `out`.
pub unsafe fn debug_raster<T: Core>(machine: *const Machine, out: *mut RasterPos) -> i32 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL };
    if out.is_null() {
        return NULL;
    }
    if (unsafe { std::ptr::read_unaligned(out as *const u32) } as usize) < size_of::<RasterPos>() {
        return status::BAD_STRUCT;
    }
    match look(inst, |c| c.debug_raster()) {
        Ok(pos) => {
            unsafe { std::ptr::copy_nonoverlapping((&pos as *const RasterPos as *const u8).add(4), (out as *mut u8).add(4), size_of::<RasterPos>() - 4) };
            0
        }
        Err(e) => e,
    }
}

/// `DEBUG_CDL` (since 1.20): configures 8-bit Code/Data Logger tracking on `space`.
pub unsafe fn debug_set_cdl<T: Core>(machine: *mut Machine, space: u32, cdl_flags: u32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    if cdl_flags & !debug::cdl_cfg::ALL != 0 {
        return status::NOT_SUPPORTED;
    }
    status_of(call(inst, |c| {
        c.space_size(space)?;
        c.debug_set_cdl(space, cdl_flags)
    }))
}

/// `DEBUG_CDL` (since 1.20): copies min(len, cdl_size - address) CDL bytes from `space`, or returns total size when `out` is null.
pub unsafe fn debug_cdl_read<T: Core>(machine: *const Machine, space: u32, address: u32, out: *mut u8, len: usize) -> i64 {
    let Some(inst) = (unsafe { shared::<T>(machine) }) else { return NULL as i64 };
    match look(inst, |c| {
        c.space_size(space)?;
        c.debug_cdl_read(space)
    }) {
        Ok(bitmap) => {
            if out.is_null() {
                return bitmap.len() as i64;
            }
            let start = address as usize;
            if start >= bitmap.len() || len == 0 {
                return 0;
            }
            let n = len.min(bitmap.len() - start);
            unsafe { slice_mut(out, n) }.copy_from_slice(&bitmap[start..start + n]);
            n as i64
        }
        Err(e) => e as i64,
    }
}

/// `DEBUG_CDL` (since 1.20): writes (`SET`) or bitwise-ORs (`OR`) `len` CDL bytes at `address` in `space`.
pub unsafe fn debug_cdl_write<T: Core>(machine: *mut Machine, space: u32, address: u32, data: *const u8, len: usize, mode: u32) -> i32 {
    let Some(inst) = (unsafe { mutable::<T>(machine) }) else { return NULL };
    if mode > debug::cdl_write::OR {
        return status::NOT_SUPPORTED;
    }
    if len > 0 && data.is_null() {
        return NULL;
    }
    let bytes = unsafe { slice(data, len) };
    call(inst, |c| {
        c.space_size(space)?;
        c.debug_cdl_write(space, address, bytes, mode)
    })
    .map_or_else(|e| e, |n| i32::try_from(n).unwrap_or(i32::MAX))
}
