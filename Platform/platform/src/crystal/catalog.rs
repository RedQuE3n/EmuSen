//! Routing, firmware, memory-card, and cheat-codec C ABI exports over `emusen-crystal`.

use super::{CRYSTAL_WAITING, copy_of, fail, guard_i32, guard_i64, put, runtime, text};
use emusen_crystal::abi::emusen_crystal_runtime;
use emusen_session_service::abi::status as svc;

/// Safety: `rt` a live runtime; `path` valid for `path_len` bytes; `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_route(rt: *mut emusen_crystal_runtime, path: *const u8, path_len: usize, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let answer = || -> Result<String, i32> {
            let r = unsafe { runtime(rt) }?;
            let at = unsafe { text(path, path_len) }?.filter(|p| !p.is_empty()).ok_or_else(|| fail(svc::BAD_ARGUMENT, "the path must be given"))?;
            Ok(r.route_json(at))
        };
        match answer() {
            Ok(json) => unsafe { put(json.as_bytes(), out, len) },
            Err(status) => status as i64,
        }
    })
}

/// Safety: `rt` a live runtime; each text valid for its length; `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_firmware_needed(rt: *mut emusen_crystal_runtime, path: *const u8, path_len: usize, engine: *const u8, engine_len: usize, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let answer = || -> Result<String, i32> {
            let r = unsafe { runtime(rt) }?;
            let at = unsafe { text(path, path_len) }?.filter(|p| !p.is_empty()).ok_or_else(|| fail(svc::BAD_ARGUMENT, "the path must be given"))?;
            let engine = unsafe { text(engine, engine_len) }?;
            Ok(emusen_crystal::firmware::needed_json(r, at, engine))
        };
        match answer() {
            Ok(json) => unsafe { put(json.as_bytes(), out, len) },
            Err(status) => status as i64,
        }
    })
}

/// Safety: `rt` a live runtime; each text valid for its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_firmware_install(rt: *mut emusen_crystal_runtime, request: *const u8, request_len: usize, source: *const u8, source_len: usize) -> i32 {
    guard_i32(|| {
        let done = || -> Result<(), i32> {
            let r = unsafe { runtime(rt) }?;
            if request.is_null() && request_len > 0 {
                return Err(fail(svc::NULL, "a null buffer with a length"));
            }
            let bytes = if request.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(request, request_len) } };
            let request = std::str::from_utf8(bytes).map_err(|_| fail(svc::BAD_ARGUMENT, "the argument is not JSON: it is not UTF-8"))?;
            let source = unsafe { text(source, source_len) }?.filter(|p| !p.is_empty()).ok_or_else(|| fail(svc::BAD_ARGUMENT, "the source file must be given"))?;
            let tree = emusen_galaxia::tree::tree();
            emusen_crystal::firmware::install(&tree, request, source, &|line| r.say(line)).map_err(|(status, words)| fail(status, words))
        };
        match done() {
            Ok(()) => 0,
            Err(status) => status,
        }
    })
}

/// Safety: `rt` a live runtime; `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_firmware_overview(rt: *mut emusen_crystal_runtime, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| match unsafe { runtime(rt) } {
        Ok(r) => unsafe { put(emusen_crystal::firmware::overview_json(r).as_bytes(), out, len) },
        Err(status) => status as i64,
    })
}

/// Safety: `rt` a live runtime; `system` valid for its length; `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_firmware_status(rt: *mut emusen_crystal_runtime, system: *const u8, system_len: usize, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let answer = || -> Result<String, i32> {
            let r = unsafe { runtime(rt) }?;
            let system = unsafe { text(system, system_len) }?.filter(|s| !s.is_empty()).ok_or_else(|| fail(svc::BAD_ARGUMENT, "the system must be given"))?;
            emusen_crystal::firmware::status_json(r, system).ok_or_else(|| fail(svc::ABSENT, format!("no system is named {system}")))
        };
        match answer() {
            Ok(json) => unsafe { put(json.as_bytes(), out, len) },
            Err(status) => status as i64,
        }
    })
}

/// Safety: `rt` a live runtime; `args` valid for `args_len` bytes; `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_cards_op(rt: *mut emusen_crystal_runtime, op: u32, args: *const u8, args_len: usize, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let r = match unsafe { runtime(rt) } {
            Ok(r) => r,
            Err(status) => return status as i64,
        };
        if args.is_null() && args_len > 0 {
            return fail(svc::NULL, "a null buffer with a length") as i64;
        }
        let bytes = if args.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(args, args_len) } };
        let args = match std::str::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => return fail(svc::BAD_ARGUMENT, "the argument is not JSON: it is not UTF-8") as i64,
        };
        let run = || {
            let discovery = r.discovery();
            let catalog = emusen_crystal::catalog::Catalog::new(&discovery);
            let tree = emusen_galaxia::tree::tree();
            emusen_crystal::media::cards_op(&catalog, &tree, op, args)
        };
        if matches!(op, emusen_crystal::abi::CARDS_LIST | emusen_crystal::abi::CARDS_OPEN) {
            return copy_of(run(), out, len);
        }
        let key = format!("{}:{op}:{args}", rt as usize);
        unsafe { crate::reply::answer(&CRYSTAL_WAITING, 3, &key, out, len, || run().map_err(|(status, words)| fail(status, words)), |status| status) }
    })
}

/// A codec's id as text, which must be given.
unsafe fn codec_named<'a>(codec: *const u8, codec_len: usize) -> Result<&'a str, i32> {
    unsafe { text(codec, codec_len) }?.filter(|c| !c.is_empty()).ok_or_else(|| fail(svc::BAD_ARGUMENT, "the codec must be given"))
}

/// Safety: `rt` a live runtime; `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_cheat_codec_list(rt: *mut emusen_crystal_runtime, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| match unsafe { runtime(rt) } {
        Ok(_) => unsafe { put(emusen_systems::cheats::codecs_json().as_bytes(), out, len) },
        Err(status) => status as i64,
    })
}

/// Safety: `rt` a live runtime; each text valid for its length; `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_cheat_decode(rt: *mut emusen_crystal_runtime, codec: *const u8, codec_len: usize, code: *const u8, code_len: usize, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let answer = || -> Result<String, i32> {
            unsafe { runtime(rt) }?;
            let codec = unsafe { codec_named(codec, codec_len) }?;
            let code = unsafe { text(code, code_len) }?.unwrap_or("");
            emusen_systems::cheats::decode(codec, code).map(|a| emusen_systems::cheats::answer_json(&a)).ok_or_else(|| fail(svc::ABSENT, format!("no codec is named {codec}")))
        };
        match answer() {
            Ok(json) => unsafe { put(json.as_bytes(), out, len) },
            Err(status) => status as i64,
        }
    })
}

/// Safety: `rt` a live runtime; `codec` valid for `codec_len` bytes; `out` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_cheat_encode(rt: *mut emusen_crystal_runtime, codec: *const u8, codec_len: usize, address: i32, value: u32, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let answer = || -> Result<String, i32> {
            unsafe { runtime(rt) }?;
            let codec = unsafe { codec_named(codec, codec_len) }?;
            emusen_systems::cheats::encode(codec, address, value).ok_or_else(|| fail(svc::ABSENT, format!("the codec {codec} has no encoder")))
        };
        match answer() {
            Ok(code) => unsafe { put(code.as_bytes(), out, len) },
            Err(status) => status as i64,
        }
    })
}
