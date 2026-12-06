//! Frontend API C exports (`emusen_crystal.h`) over `emusen-crystal` and runtime lifecycle facade.

mod catalog;
mod events;
mod session;
#[cfg(test)]
mod tests;

pub use catalog::{
    emusen_crystal_cards_op, emusen_crystal_cheat_codec_list, emusen_crystal_cheat_decode,
    emusen_crystal_cheat_encode, emusen_crystal_firmware_install, emusen_crystal_firmware_needed,
    emusen_crystal_firmware_overview, emusen_crystal_firmware_status, emusen_crystal_route,
};
pub use events::{
    emusen_crystal_frame_advance, emusen_crystal_game_setting_get, emusen_crystal_game_setting_set,
    emusen_crystal_picture_lend, emusen_crystal_picture_ring, emusen_crystal_raw_copy, emusen_crystal_raw_select,
    emusen_crystal_record_start, emusen_crystal_record_stop, emusen_crystal_settings_get,
    emusen_crystal_settings_schema, emusen_crystal_settings_set, emusen_crystal_subscribe,
    emusen_crystal_subscription_drain, emusen_crystal_subscription_wait, emusen_crystal_unsubscribe,
};
pub use session::{
    emusen_crystal_audio_drain, emusen_crystal_close, emusen_crystal_disc_change, emusen_crystal_disc_eject,
    emusen_crystal_disc_insert, emusen_crystal_disc_lid, emusen_crystal_frame, emusen_crystal_input_axis,
    emusen_crystal_input_button, emusen_crystal_input_connected, emusen_crystal_input_rumble,
    emusen_crystal_input_rumble_switch, emusen_crystal_open, emusen_crystal_phase_names, emusen_crystal_phases,
    emusen_crystal_picture_copy, emusen_crystal_reset, emusen_crystal_resume_load, emusen_crystal_resume_save,
    emusen_crystal_rewind_picture, emusen_crystal_rewind_reel, emusen_crystal_rewind_set, emusen_crystal_rewind_step,
    emusen_crystal_rewind_to, emusen_crystal_save_media, emusen_crystal_session_info, emusen_crystal_speed_mode,
    emusen_crystal_speed_set, emusen_crystal_state_forget, emusen_crystal_state_record, emusen_crystal_state_slot_load,
    emusen_crystal_state_slot_save, emusen_crystal_state_slots, emusen_crystal_wait,
};

use events::{HANDLES, SerenityLender};
use emusen_crystal::abi::{self, emusen_crystal_config, emusen_crystal_runtime};
use emusen_crystal::runtime::{Config, Runtime};
use emusen_session_service::abi::status as svc;

pub(crate) fn fail(status: i32, words: impl Into<String>) -> i32 {
    crate::last_error::fail(crate::last_error::Slot::Crystal, status, words.into())
}

thread_local! {
    static CRYSTAL_WAITING: crate::reply::Waiting = const { std::cell::RefCell::new(None) };
}

fn panic_words(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unexpected panic in crystal".to_string()
    }
}

fn guard_i32(f: impl FnOnce() -> i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| fail(svc::FAULT, panic_words(p)))
}

fn guard_i64(f: impl FnOnce() -> i64) -> i64 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| fail(svc::FAULT, panic_words(p)) as i64)
}

fn guard_ptr<T>(f: impl FnOnce() -> *mut T) -> *mut T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| {
        fail(svc::FAULT, panic_words(p));
        std::ptr::null_mut()
    })
}

fn guard_const_ptr<T>(f: impl FnOnce() -> *const T) -> *const T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| {
        fail(svc::FAULT, panic_words(p));
        std::ptr::null()
    })
}

/// The length-query idiom. Safety: `out` must be valid for `len` bytes, or null.
pub(crate) unsafe fn put(bytes: &[u8], out: *mut u8, len: usize) -> i64 {
    if !out.is_null() && bytes.len() <= len {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    }
    bytes.len() as i64
}

/// Safety: `data` valid for `len` bytes, or null.
unsafe fn text<'a>(data: *const u8, len: usize) -> Result<Option<&'a str>, i32> {
    if data.is_null() {
        return if len == 0 { Ok(None) } else { Err(fail(svc::NULL, "a null string with a length")) };
    }
    let bytes = if len == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(data, len) } };
    std::str::from_utf8(bytes).map(Some).map_err(|_| fail(svc::BAD_STRING, "text that is not UTF-8"))
}

/// Safety: `rt` a runtime this library made and has not freed, or null.
pub(crate) unsafe fn runtime<'a>(rt: *mut emusen_crystal_runtime) -> Result<&'a Runtime, i32> {
    if rt.is_null() {
        return Err(fail(svc::NULL, "a null runtime"));
    }
    Ok(unsafe { &*(rt as *const Runtime) })
}

const BUILD: &str = env!("CARGO_PKG_VERSION");

#[unsafe(no_mangle)]
pub extern "C" fn emusen_crystal_abi_version() -> u32 {
    abi::VERSION
}

/// Safety: `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_version_text(out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let words = format!("EmuSen's Rust implementation of the frontend API {}.{}, emusen-crystal {BUILD}", abi::MAJOR, abi::MINOR);
        unsafe { put(words.as_bytes(), out, len) }
    })
}

/// Safety: `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_last_error(_rt: *mut emusen_crystal_runtime, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| unsafe { crate::last_error::copy_out(crate::last_error::Slot::Crystal, out, len) })
}

/// The config's directories, a JSON array of paths.
fn cores_of(text: &str) -> Result<Vec<String>, i32> {
    let refused = || fail(svc::BAD_ARGUMENT, "config's cores must be a JSON array of directories");
    match serde_json::from_str::<serde_json::Value>(text) {
        Ok(serde_json::Value::Array(items)) => items.iter().map(|v| v.as_str().map(str::to_string).ok_or_else(refused)).collect(),
        _ => Err(refused()),
    }
}

/// A URL's body through the platform's one HTTP client, within the cheat database's fetch timeout.
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let request = emusen_net::Request::new(url, emusen_cheats::install::FETCH_TIMEOUT);
    emusen_net::fetch(&request, &emusen_net::Progress::default()).map_err(|f| f.to_string())
}

/// A runtime; null on failure, the words in `last_error`. Safety: `config` null or valid for its `size` bytes, its texts valid for their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_new(config: *const emusen_crystal_config) -> *mut emusen_crystal_runtime {
    guard_ptr(|| {
        let made = || -> Result<Runtime, i32> {
            let mut c = Config { lender: Some(std::sync::Arc::new(SerenityLender)), fetch: Some(std::sync::Arc::new(fetch)), ..Config::default() };
            if !config.is_null() {
                let size = unsafe { (*config).size } as usize;
                if size < 8 {
                    return Err(fail(abi::status::BAD_STRUCT, format!("emusen_crystal_config of {size} bytes; version 1.0's is 8")));
                }
                let flags = unsafe { (*config).flags };
                if flags & !abi::CONFIG_DEVELOPMENT != 0 {
                    return Err(fail(svc::NOT_SUPPORTED, format!("config flags 0x{flags:X} are not known to {}.{}", abi::MAJOR, abi::MINOR)));
                }
                if flags & abi::CONFIG_DEVELOPMENT != 0 {
                    c.development = Some(true);
                }
                if size >= abi::CONFIG_SIZE_12 {
                    let lent = unsafe { (*config).sqlite };
                    if !lent.is_null() {
                        let sqlite = unsafe { emusen_sqlite::Sqlite::lent(lent) }.map_err(|why| fail(svc::BAD_ARGUMENT, format!("the SQLite lent could not be used: {why}")))?;
                        c.sqlite = Some(std::sync::Arc::new(sqlite));
                    }
                    let (cores, cores_len) = unsafe { ((*config).cores, (*config).cores_len) };
                    if let Some(t) = unsafe { text(cores, cores_len) }? {
                        c.cores = Some(cores_of(t)?);
                    }
                }
                if size >= std::mem::size_of::<emusen_crystal_config>() {
                    let (player, player_len) = unsafe { ((*config).player_cores, (*config).player_cores_len) };
                    if let Some(t) = unsafe { text(player, player_len) }? {
                        c.player_cores = Some(cores_of(t)?);
                    }
                }
            }
            Ok(Runtime::new(&c))
        };
        match made() {
            Ok(rt) => Box::into_raw(Box::new(rt)) as *mut emusen_crystal_runtime,
            Err(_) => std::ptr::null_mut(),
        }
    })
}

/// Safety: `rt` a runtime this library made and has not freed, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_free(rt: *mut emusen_crystal_runtime) -> i32 {
    guard_i32(|| {
        if rt.is_null() {
            return fail(svc::NULL, "a null runtime");
        }
        crate::session_table::forget(rt);
        let owned = unsafe { Box::from_raw(rt as *mut Runtime) };
        let events = owned.events.clone();
        drop(owned);
        HANDLES.lock().unwrap_or_else(|p| p.into_inner()).retain(|_, h| !std::sync::Arc::ptr_eq(&h.events, &events));
        0
    })
}

macro_rules! listing {
    ($name:ident, $method:ident) => {
        /// Safety: `rt` a live runtime; `out` valid for `len` bytes, or null.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(rt: *mut emusen_crystal_runtime, out: *mut u8, len: usize) -> i64 {
            guard_i64(|| match unsafe { runtime(rt) } {
                Ok(r) => unsafe { put(r.$method().as_bytes(), out, len) },
                Err(status) => status as i64,
            })
        }
    };
}

listing!(emusen_crystal_systems, systems_json);
listing!(emusen_crystal_shelves, shelves_json);
listing!(emusen_crystal_engines, engines_json);
listing!(emusen_crystal_cores, cores_json);
listing!(emusen_crystal_sessions, sessions_json);

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_rescan(rt: *mut emusen_crystal_runtime) -> i32 {
    guard_i32(|| match unsafe { runtime(rt) } {
        Ok(r) => {
            r.rescan();
            0
        }
        Err(status) => status,
    })
}

/// `core_approve` and `core_revoke`: the hash as text, then the runtime's change, its refusal as a status with words.
unsafe fn trust_change(rt: *mut emusen_crystal_runtime, sha256: *const u8, sha256_len: usize, change: fn(&Runtime, &str) -> Result<(), (i32, String)>) -> i32 {
    guard_i32(|| {
        let done = || -> Result<(), i32> {
            let r = unsafe { runtime(rt) }?;
            let hash = unsafe { text(sha256, sha256_len) }?.unwrap_or_default();
            change(r, hash).map_err(|(status, words)| fail(status, words))
        };
        match done() {
            Ok(()) => 0,
            Err(status) => status,
        }
    })
}

/// Safety: `rt` a live runtime; `sha256` valid for `sha256_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_core_approve(rt: *mut emusen_crystal_runtime, sha256: *const u8, sha256_len: usize) -> i32 {
    unsafe { trust_change(rt, sha256, sha256_len, Runtime::approve) }
}

/// Safety: `rt` a live runtime; `sha256` valid for `sha256_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_core_revoke(rt: *mut emusen_crystal_runtime, sha256: *const u8, sha256_len: usize) -> i32 {
    unsafe { trust_change(rt, sha256, sha256_len, Runtime::revoke) }
}

fn status_of(result: Result<(), (i32, String)>) -> i32 {
    match result {
        Ok(()) => 0,
        Err((status, words)) => fail(status, words),
    }
}

fn copy_of(result: Result<String, (i32, String)>, out: *mut u8, len: usize) -> i64 {
    match result {
        Ok(json) => unsafe { put(json.as_bytes(), out, len) },
        Err((status, words)) => fail(status, words) as i64,
    }
}

/// The session a call names, the runtime's current one for 0.
unsafe fn session_of<'a>(rt: *mut emusen_crystal_runtime, session: u32) -> Result<std::sync::Arc<emusen_crystal::session::Session>, i32> {
    let r: &'a Runtime = unsafe { runtime(rt) }?;
    r.sessions.get(session).map_err(|(s, w)| fail(s, w))
}

fn done(result: Result<(), (i32, String)>) -> Result<(), i32> {
    result.map_err(|(s, w)| fail(s, w))
}

fn code(result: Result<(), i32>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(status) => status,
    }
}

/// A required text, refused as the C#'s `Required` refuses it.
unsafe fn required<'a>(data: *const u8, len: usize, what: &str) -> Result<&'a str, i32> {
    unsafe { text(data, len) }?.filter(|t| !t.is_empty()).ok_or_else(|| fail(svc::BAD_ARGUMENT, format!("{what} must be given")))
}

#[cfg(test)]
pub(crate) fn empty_runtime_for_tests() -> *mut emusen_crystal_runtime {
    let none = "[]";
    let config = emusen_crystal_config {
        size: std::mem::size_of::<emusen_crystal_config>() as u32,
        flags: 0,
        sqlite: std::ptr::null_mut(),
        cores: none.as_ptr(),
        cores_len: none.len(),
        player_cores: none.as_ptr(),
        player_cores_len: none.len(),
    };
    let rt = unsafe { emusen_crystal_new(&config) };
    assert!(!rt.is_null());
    rt
}
