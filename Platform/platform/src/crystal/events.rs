//! Event subscriptions, settings, Serenity lender, raw capture, and recording C ABI exports.

use super::{CRYSTAL_WAITING, code, done, fail, guard_const_ptr, guard_i32, guard_i64, guard_ptr, put, required, runtime, session_of, text};
use emusen_crystal::abi::{self, emusen_crystal_raw_info, emusen_crystal_runtime, emusen_crystal_subscription};
use emusen_session_service::abi::status as svc;

/// A subscription's handle: its subscription and the events it was taken from.
pub(super) struct Held {
    sub: std::sync::Arc<emusen_crystal::events::Subscription>,
    pub(super) events: std::sync::Arc<emusen_crystal::events::Events>,
}

/// The live subscriptions keyed by opaque non-zero tokens so callers hold strong Arcs across waits.
pub(super) static HANDLES: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<usize, std::sync::Arc<Held>>>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));
static NEXT_HANDLE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(8);

/// Looks up a subscription handle, cloning its strong Arc under the table lock.
fn subscription(sub: *mut emusen_crystal_subscription) -> Result<std::sync::Arc<Held>, i32> {
    if sub.is_null() {
        return Err(fail(svc::NULL, "a null subscription"));
    }
    let held = HANDLES.lock().unwrap_or_else(|p| p.into_inner()).get(&(sub as usize)).cloned();
    match held {
        Some(h) if h.sub.live.load(std::sync::atomic::Ordering::Acquire) => Ok(h),
        _ => Err(fail(svc::NULL, "not a subscription")),
    }
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_subscribe(rt: *mut emusen_crystal_runtime, session: u32, kinds: u32) -> *mut emusen_crystal_subscription {
    guard_ptr(|| {
        let made = || -> Result<*mut emusen_crystal_subscription, i32> {
            let r = unsafe { runtime(rt) }?;
            if session != 0 {
                r.sessions.get(session).map_err(|(st, w)| fail(st, w))?;
            }
            let held = std::sync::Arc::new(Held { sub: r.events.subscribe(session, kinds), events: r.events.clone() });
            let mut map = HANDLES.lock().unwrap_or_else(|p| p.into_inner());
            let key = loop {
                let candidate = NEXT_HANDLE.fetch_add(8, std::sync::atomic::Ordering::Relaxed);
                if candidate != 0 && !map.contains_key(&candidate) {
                    break candidate;
                }
            };
            map.insert(key, held);
            Ok(std::ptr::without_provenance_mut(key))
        };
        made().unwrap_or(std::ptr::null_mut())
    })
}

/// Safety: `sub` a subscription's handle; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_subscription_drain(sub: *mut emusen_crystal_subscription, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| match subscription(sub) {
        Ok(h) => {
            let into = if out.is_null() { None } else { Some(unsafe { std::slice::from_raw_parts_mut(out, len) }) };
            h.sub.drain(into) as i64
        }
        Err(status) => status as i64,
    })
}

/// Safety: `sub` a subscription's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_subscription_wait(sub: *mut emusen_crystal_subscription, timeout_ms: u32) -> i32 {
    guard_i32(|| match subscription(sub) {
        Ok(h) => h.sub.wait(timeout_ms) as i32,
        Err(status) => status,
    })
}

/// Safety: `sub` a subscription's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_unsubscribe(sub: *mut emusen_crystal_subscription) -> i32 {
    guard_i32(|| {
        if sub.is_null() {
            return fail(svc::NULL, "a null subscription");
        }
        let removed = HANDLES.lock().unwrap_or_else(|p| p.into_inner()).remove(&(sub as usize));
        match removed {
            Some(h) if h.sub.live.load(std::sync::atomic::Ordering::Acquire) => {
                h.events.remove(&h.sub);
                0
            }
            _ => fail(svc::NULL, "not a subscription"),
        }
    })
}

/// Safety: `rt` a live runtime; each text valid for its length; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_settings_schema(rt: *mut emusen_crystal_runtime, session: u32, console: *const u8, console_len: usize, engine: *const u8, engine_len: usize, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let read = || -> Result<String, i32> {
            let r = unsafe { runtime(rt) }?;
            let (c, e) = (unsafe { text(console, console_len) }?, unsafe { text(engine, engine_len) }?);
            r.settings_schema_json(session, c, e).map_err(|(st, w)| fail(st, w))
        };
        match read() {
            Ok(json) => unsafe { put(json.as_bytes(), out, len) },
            Err(status) => status as i64,
        }
    })
}

/// Safety: `rt` a live runtime; each text valid for its length; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_settings_get(rt: *mut emusen_crystal_runtime, session: u32, scope: u32, console: *const u8, console_len: usize, key: *const u8, key_len: usize, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let read = || -> Result<String, i32> {
            let k = unsafe { required(key, key_len, "the key") }?;
            let r = unsafe { runtime(rt) }?;
            let c = unsafe { text(console, console_len) }?;
            r.settings_get(session, scope, c, k).map_err(|(st, w)| fail(st, w))
        };
        match read() {
            Ok(value) => unsafe { put(value.as_bytes(), out, len) },
            Err(status) => status as i64,
        }
    })
}

/// Safety: `rt` a live runtime; each text valid for its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_settings_set(rt: *mut emusen_crystal_runtime, session: u32, scope: u32, console: *const u8, console_len: usize, key: *const u8, key_len: usize, value: *const u8, value_len: usize) -> i32 {
    guard_i32(|| {
        code((|| {
            let r = unsafe { runtime(rt) }?;
            let (c, v) = (unsafe { text(console, console_len) }?, unsafe { text(value, value_len) }?);
            let k = unsafe { required(key, key_len, "the key") }?;
            done(r.settings_set(session, scope, c, k, v))
        })())
    })
}

/// Safety: `rt` a live runtime; each text valid for its length; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_game_setting_get(rt: *mut emusen_crystal_runtime, path: *const u8, path_len: usize, key: *const u8, key_len: usize, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let read = || -> Result<String, i32> {
            let r = unsafe { runtime(rt) }?;
            let (p, k) = (unsafe { required(path, path_len, "the path") }?, unsafe { required(key, key_len, "the key") }?);
            r.game_setting_get(p, k).map_err(|(st, w)| fail(st, w))
        };
        match read() {
            Ok(value) => unsafe { put(value.as_bytes(), out, len) },
            Err(status) => status as i64,
        }
    })
}

/// Safety: `rt` a live runtime; each text valid for its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_game_setting_set(rt: *mut emusen_crystal_runtime, path: *const u8, path_len: usize, key: *const u8, key_len: usize, value: *const u8, value_len: usize) -> i32 {
    guard_i32(|| {
        code((|| {
            let r = unsafe { runtime(rt) }?;
            let (p, k) = (unsafe { required(path, path_len, "the path") }?, unsafe { required(key, key_len, "the key") }?);
            let v = unsafe { text(value, value_len) }?;
            done(r.game_setting_set(p, k, v))
        })())
    })
}

/// The runtime's lender over Serenity's lend of the presenter's device, `PlatformLend`.
pub(super) struct SerenityLender;

impl emusen_crystal::lend::Lender for SerenityLender {
    fn make(&self, device: usize) -> Result<(usize, emusen_native::core::sys::DeviceLend), String> {
        let handle = crate::serenity_device::lend_new_by_addr(device).map_err(|(_, w)| w)?;
        let l = handle.lend.lent();
        let lend = emusen_native::core::sys::DeviceLend {
            size: std::mem::size_of::<emusen_native::core::sys::DeviceLend>() as u32,
            api_version: l.api,
            get_instance_proc_addr: Some(handle.lend.proc_addr()),
            instance: l.instance,
            physical_device: l.physical,
            device: l.device,
            queue_family: l.family,
            queue_index: l.queue,
            host_queue_family: l.host_family,
            reserved: 0,
            done: l.done,
        };
        Ok((Box::into_raw(handle) as usize, lend))
    }

    fn take(&self, lend: usize, f: &emusen_native::core::sys::DeviceFrame) -> Result<bool, String> {
        let handle = unsafe { (lend as *const crate::serenity_device::LendHandle).as_ref() };
        crate::serenity_device::lend_take(handle, f.buffer, f.offset, f.width, f.height, f.stride, f.ready, f.value).map_err(|(_, w)| w)
    }

    fn settle(&self, lend: usize) -> Result<(), String> {
        let handle = unsafe { (lend as *const crate::serenity_device::LendHandle).as_ref() };
        crate::serenity_device::lend_settle(handle).map_err(|(_, w)| w)
    }

    fn free(&self, lend: usize) {
        let handle = lend as *mut crate::serenity_device::LendHandle;
        if !handle.is_null() {
            drop(unsafe { Box::from_raw(handle) });
        }
    }

    fn make_ring(&self, device: usize, width: u32, height: u32, count: u32) -> Result<emusen_crystal::lend::MachineRing, String> {
        let handle = crate::serenity_device::ring_new_by_addr(device, width, height, count).map_err(|(_, w)| w)?;
        let images = handle
            .ring
            .images
            .iter()
            .map(|i| emusen_native::core::sys::RingImage {
                size: std::mem::size_of::<emusen_native::core::sys::RingImage>() as u32,
                memory_type: i.memory_type,
                handle: i.handle as u64,
                allocation_size: i.allocation_size,
                width: i.width,
                height: i.height,
                format: i.format,
                usage: i.usage,
            })
            .collect();
        let (ready, done, device_uuid, driver_uuid) = (handle.ring.ready_fd as u64, handle.ring.done_fd as u64, handle.ring.device_uuid, handle.ring.driver_uuid);
        Ok(emusen_crystal::lend::MachineRing { lender: None, handle: Box::into_raw(handle) as usize, images, ready, done, device_uuid, driver_uuid, width, height, last_value: 0 })
    }

    fn free_ring(&self, ring: usize, value: u64) {
        let handle = ring as *mut crate::serenity_device::RingHandle;
        if !handle.is_null() {
            let owned = unsafe { Box::from_raw(handle) };
            if let Err(words) = owned.ring.release_after_crash(value) {
                emusen_crystal::error_log::warning("picture", &format!("a ring's ready could not be raised before it was freed: {words}"));
            }
        }
    }
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_picture_lend(rt: *mut emusen_crystal_runtime, session: u32) -> *const () {
    guard_const_ptr(|| {
        let lent = || -> Result<usize, i32> { unsafe { session_of(rt, session) }?.picture_lend().map_err(|(st, w)| fail(st, w)) };
        lent().unwrap_or(0) as *const ()
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_picture_ring(rt: *mut emusen_crystal_runtime, session: u32) -> *const () {
    guard_const_ptr(|| {
        let lent = || -> Result<usize, i32> { unsafe { session_of(rt, session) }?.picture_ring().map_err(|(st, w)| fail(st, w)) };
        lent().unwrap_or(0) as *const ()
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_frame_advance(rt: *mut emusen_crystal_runtime, session: u32) -> i32 {
    guard_i32(|| code((|| done(unsafe { session_of(rt, session) }?.frame_advance()))()))
}

/// Safety: `rt` a live runtime; `encoding` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_raw_select(rt: *mut emusen_crystal_runtime, session: u32, encoding: *const u8, len: usize) -> i32 {
    guard_i32(|| {
        code((|| {
            let s = unsafe { session_of(rt, session) }?;
            let chosen = unsafe { text(encoding, len) }?;
            done(s.raw_select(chosen))
        })())
    })
}

/// Safety: `rt` a live runtime; `info` null or valid for its `size` bytes; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_raw_copy(rt: *mut emusen_crystal_runtime, session: u32, info: *mut emusen_crystal_raw_info, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let copied = || -> Result<i64, i32> {
            let s = unsafe { session_of(rt, session) }?;
            let info = unsafe { info.as_mut() };
            if let Some(i) = &info
                && (i.size as usize) < std::mem::size_of::<emusen_crystal_raw_info>()
            {
                return Err(fail(abi::status::BAD_STRUCT, format!("emusen_crystal_raw_info of {} bytes; version 1.0's is {}", i.size, std::mem::size_of::<emusen_crystal_raw_info>())));
            }
            let into: &mut [u8] = if out.is_null() { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(out, len.min(i32::MAX as usize)) } };
            let (shape, bytes) = s.raw_copy(into).map_err(|(st, w)| fail(st, w))?;
            if let Some(i) = info {
                (i.element, i.width, i.height, i.stride, i.reserved) = (shape.element, shape.width, shape.height, shape.stride, 0);
            }
            Ok(bytes as i64)
        };
        copied().unwrap_or_else(|status| status as i64)
    })
}

/// Safety: `rt` a live runtime; `base` valid for `base_len` bytes; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_record_start(rt: *mut emusen_crystal_runtime, session: u32, base: *const u8, base_len: usize, stride: u32, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let s = match unsafe { session_of(rt, session) } {
            Ok(s) => s,
            Err(status) => return status as i64,
        };
        let at = match unsafe { required(base, base_len, "the folder") } {
            Ok(at) => at,
            Err(status) => return status as i64,
        };
        let key = format!("{}:{}:{stride}:{at}", rt as usize, s.id);
        unsafe { crate::reply::answer(&CRYSTAL_WAITING, 1, &key, out, len, || s.start_recording(at, stride).map_err(|(st, w)| fail(st, w)), |st| st) }
    })
}

/// Safety: `rt` a live runtime; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_record_stop(rt: *mut emusen_crystal_runtime, session: u32, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let s = match unsafe { session_of(rt, session) } {
            Ok(s) => s,
            Err(status) => return status as i64,
        };
        let key = format!("{}:{}", rt as usize, s.id);
        unsafe { crate::reply::answer(&CRYSTAL_WAITING, 2, &key, out, len, || s.stop_recording().map_err(|(st, w)| fail(st, w)), |st| st) }
    })
}
