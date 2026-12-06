//! Session open, disc, frame, picture, audio, input, speed, rewind, and save-state C ABI exports.

use super::{code, copy_of, done, fail, guard_i32, guard_i64, put, runtime, session_of, status_of, text};
use emusen_crystal::abi::{self, emusen_crystal_frame_info, emusen_crystal_open_params, emusen_crystal_runtime};
use emusen_session_service::abi::status as svc;

/// Safety: `rt` a live runtime; `params` valid for its `size` bytes, its texts for their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_open(rt: *mut emusen_crystal_runtime, params: *const emusen_crystal_open_params) -> i64 {
    guard_i64(|| {
        let opened = || -> Result<u32, i32> {
            let r = unsafe { runtime(rt) }?;
            if params.is_null() {
                return Err(fail(svc::NULL, "null open parameters"));
            }
            let p = unsafe { &*params };
            if p.size < 64 {
                return Err(fail(abi::status::BAD_STRUCT, format!("emusen_crystal_open_params of {} bytes; version 1.0's is 64", p.size)));
            }
            let known = abi::OPEN_NO_BATTERY | abi::OPEN_SINGLE_ROWS | abi::OPEN_RING;
            if p.flags & !known != 0 {
                return Err(fail(svc::NOT_SUPPORTED, format!("open flags 0x{:X} are not known to {}.{}", p.flags & !known, abi::MAJOR, abi::MINOR)));
            }
            let asked = emusen_crystal::open::Asked {
                path: unsafe { text(p.path, p.path_len) }?,
                console: unsafe { text(p.console, p.console_len) }?,
                engine: unsafe { text(p.engine, p.engine_len) }?,
                opened: emusen_crystal::session::OpenedWith {
                    flags: p.flags,
                    audio_buffer_max_samples: p.audio_buffer_max_samples,
                    device: if p.size as usize >= std::mem::size_of::<emusen_crystal_open_params>() { p.device as usize } else { 0 },
                },
            };
            r.open(&asked).map_err(|(status, words)| fail(status, words))
        };
        match opened() {
            Ok(id) => id as i64,
            Err(status) => status as i64,
        }
    })
}

macro_rules! session_call {
    ($name:ident, $method:ident) => {
        /// Safety: `rt` a live runtime.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(rt: *mut emusen_crystal_runtime, session: u32) -> i32 {
            guard_i32(|| match unsafe { runtime(rt) } {
                Ok(r) => status_of(r.$method(session)),
                Err(status) => status,
            })
        }
    };
}

session_call!(emusen_crystal_close, close);
session_call!(emusen_crystal_reset, reset);
session_call!(emusen_crystal_disc_eject, disc_eject);

macro_rules! session_read {
    ($name:ident, $method:ident) => {
        /// Safety: `rt` a live runtime; `out` valid for `len` bytes, or null.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(rt: *mut emusen_crystal_runtime, session: u32, out: *mut u8, len: usize) -> i64 {
            guard_i64(|| match unsafe { runtime(rt) } {
                Ok(r) => copy_of(r.$method(session), out, len),
                Err(status) => status as i64,
            })
        }
    };
}

session_read!(emusen_crystal_session_info, session_info);
session_read!(emusen_crystal_save_media, save_media);

/// Safety: `rt` a live runtime; `path` valid for `path_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_disc_insert(rt: *mut emusen_crystal_runtime, session: u32, path: *const u8, path_len: usize) -> i32 {
    guard_i32(|| {
        let done = || -> Result<(), i32> {
            let r = unsafe { runtime(rt) }?;
            r.sessions.get(session).map_err(|(s, w)| fail(s, w))?;
            let at = unsafe { text(path, path_len) }?.filter(|p| !p.is_empty()).ok_or_else(|| fail(svc::BAD_ARGUMENT, "the disc's path must be given"))?;
            r.disc_insert(session, at).map_err(|(s, w)| fail(s, w))
        };
        match done() {
            Ok(()) => 0,
            Err(status) => status,
        }
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_disc_change(rt: *mut emusen_crystal_runtime, session: u32, index: u32) -> i32 {
    guard_i32(|| match unsafe { runtime(rt) } {
        Ok(r) => status_of(r.disc_change(session, index)),
        Err(status) => status,
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_disc_lid(rt: *mut emusen_crystal_runtime, session: u32, open: u32) -> i32 {
    guard_i32(|| match unsafe { runtime(rt) } {
        Ok(r) => status_of(r.disc_lid(session, open != 0)),
        Err(status) => status,
    })
}

/// Safety: `rt` a live runtime; `out` null or valid for its `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_frame(rt: *mut emusen_crystal_runtime, session: u32, out: *mut emusen_crystal_frame_info) -> i32 {
    guard_i32(|| {
        code((|| {
            let s = unsafe { session_of(rt, session) }?;
            done(s.frame(unsafe { out.as_mut() }))
        })())
    })
}

/// Safety: `rt` a live runtime; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_picture_copy(rt: *mut emusen_crystal_runtime, session: u32, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let copied = || -> Result<i64, i32> {
            let s = unsafe { session_of(rt, session) }?;
            let into: &mut [u8] = if out.is_null() { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(out, len.min(i32::MAX as usize)) } };
            s.copy_picture(into).map(|n| n as i64).map_err(|(st, w)| fail(st, w))
        };
        copied().unwrap_or_else(|status| status as i64)
    })
}

/// Safety: `rt` a live runtime; `out` null or valid for `frames` stereo frames; `rate` null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_audio_drain(rt: *mut emusen_crystal_runtime, session: u32, out: *mut i16, frames: usize, rate: *mut u32) -> i64 {
    guard_i64(|| {
        let drained = || -> Result<i64, i32> {
            let s = unsafe { session_of(rt, session) }?;
            let into = if out.is_null() { None } else { Some(unsafe { std::slice::from_raw_parts_mut(out, frames.saturating_mul(2).min(i32::MAX as usize)) }) };
            let (n, r) = s.drain_audio(into).map_err(|(st, w)| fail(st, w))?;
            if !rate.is_null() {
                unsafe { *rate = r };
            }
            Ok(n)
        };
        drained().unwrap_or_else(|status| status as i64)
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_wait(rt: *mut emusen_crystal_runtime, session: u32, timeout_ms: u32) -> i32 {
    guard_i32(|| match unsafe { session_of(rt, session) } {
        Ok(s) => s.wait(timeout_ms) as i32,
        Err(status) => status,
    })
}

/// Safety: `rt` a live runtime; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_phase_names(rt: *mut emusen_crystal_runtime, session: u32, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| match unsafe { session_of(rt, session) } {
        Ok(s) => copy_of(s.phase_names_json(), out, len),
        Err(status) => status as i64,
    })
}

/// Safety: `rt` a live runtime; `out` null or valid for `count` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_phases(rt: *mut emusen_crystal_runtime, session: u32, out: *mut f64, count: usize) -> i64 {
    guard_i64(|| {
        let timed = || -> Result<i64, i32> {
            let s = unsafe { session_of(rt, session) }?;
            let into: &mut [f64] = if out.is_null() { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(out, count) } };
            s.phases(into).map(|n| n as i64).map_err(|(st, w)| fail(st, w))
        };
        timed().unwrap_or_else(|status| status as i64)
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_input_button(rt: *mut emusen_crystal_runtime, session: u32, port: u32, control: u32, pressed: u32) -> i32 {
    guard_i32(|| code((|| done(unsafe { session_of(rt, session) }?.button(port, control, pressed != 0)))()))
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_input_axis(rt: *mut emusen_crystal_runtime, session: u32, port: u32, axis: u32, value: f64) -> i32 {
    guard_i32(|| code((|| done(unsafe { session_of(rt, session) }?.axis(port, axis, value)))()))
}

/// Safety: `rt` a live runtime; `strong` and `weak` null or valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_input_rumble(rt: *mut emusen_crystal_runtime, session: u32, port: u32, strong: *mut u16, weak: *mut u16) -> i32 {
    guard_i32(|| {
        code((|| {
            let (s, w) = unsafe { session_of(rt, session) }?.rumble.level(port);
            unsafe {
                if let Some(out) = strong.as_mut() {
                    *out = s;
                }
                if let Some(out) = weak.as_mut() {
                    *out = w;
                }
            }
            Ok(())
        })())
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_input_rumble_switch(rt: *mut emusen_crystal_runtime, session: u32, on: u32) -> i32 {
    guard_i32(|| {
        code((|| {
            unsafe { session_of(rt, session) }?.rumble.set_switch(on != 0);
            Ok(())
        })())
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_input_connected(rt: *mut emusen_crystal_runtime, session: u32, port: u32, connected: u32) -> i32 {
    guard_i32(|| {
        code((|| {
            unsafe { session_of(rt, session) }?.connected(port, connected != 0);
            Ok(())
        })())
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_speed_set(rt: *mut emusen_crystal_runtime, session: u32, percent: u32, turbo_percent: u32, slow_percent: u32, flags: u32) -> i32 {
    guard_i32(|| code((|| done(unsafe { session_of(rt, session) }?.speed_set(percent, turbo_percent, slow_percent, flags)))()))
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_speed_mode(rt: *mut emusen_crystal_runtime, session: u32, mode: u32) -> i32 {
    guard_i32(|| code((|| done(unsafe { session_of(rt, session) }?.speed_mode(mode)))()))
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_rewind_set(rt: *mut emusen_crystal_runtime, session: u32, enabled: u32, interval_frames: u32, budget_bytes: u64, thumbnail_width: u32) -> i32 {
    guard_i32(|| code((|| done(unsafe { session_of(rt, session) }?.rewind_set(enabled != 0, interval_frames, budget_bytes, thumbnail_width)))()))
}

/// Safety: `rt` a live runtime; `out` null or valid for its `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_rewind_step(rt: *mut emusen_crystal_runtime, session: u32, count: u32, out: *mut emusen_crystal_frame_info) -> i64 {
    guard_i64(|| {
        let stepped = || -> Result<i64, i32> {
            let r = unsafe { runtime(rt) }?;
            let s = r.sessions.get(session).map_err(|(st, w)| fail(st, w))?;
            r.with_ctx(|ctx| s.rewind_step(count, unsafe { out.as_mut() }, ctx)).map_err(|(st, w)| fail(st, w))
        };
        stepped().unwrap_or_else(|status| status as i64)
    })
}

/// Safety: `rt` a live runtime; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_rewind_reel(rt: *mut emusen_crystal_runtime, session: u32, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| match unsafe { session_of(rt, session) } {
        Ok(s) => copy_of(s.rewind_reel_json(), out, len),
        Err(status) => status as i64,
    })
}

/// Safety: `rt` a live runtime; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_rewind_picture(rt: *mut emusen_crystal_runtime, session: u32, frame: u64, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| match unsafe { session_of(rt, session) }.and_then(|s| s.rewind_picture(frame).map_err(|(st, w)| fail(st, w))) {
        Ok(bytes) => unsafe { put(&bytes, out, len) },
        Err(status) => status as i64,
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_rewind_to(rt: *mut emusen_crystal_runtime, session: u32, frame: u64) -> i32 {
    guard_i32(|| {
        code((|| {
            let r = unsafe { runtime(rt) }?;
            let s = r.sessions.get(session).map_err(|(st, w)| fail(st, w))?;
            done(r.with_ctx(|ctx| s.rewind_to(frame, ctx)))
        })())
    })
}

/// Safety: `rt` a live runtime; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_state_slots(rt: *mut emusen_crystal_runtime, session: u32, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| match unsafe { session_of(rt, session) } {
        Ok(s) => {
            let json = s.slots_json(&emusen_galaxia::tree::tree());
            unsafe { put(json.as_bytes(), out, len) }
        }
        Err(status) => status as i64,
    })
}

macro_rules! state_call {
    ($name:ident, $call:expr) => {
        /// Safety: `rt` a live runtime.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(rt: *mut emusen_crystal_runtime, session: u32) -> i32 {
            guard_i32(|| {
                code((|| {
                    let r = unsafe { runtime(rt) }?;
                    let s = r.sessions.get(session).map_err(|(st, w)| fail(st, w))?;
                    done(r.with_records(|records| r.with_ctx(|ctx| $call(&s, records, ctx))))
                })())
            })
        }
    };
}

state_call!(emusen_crystal_resume_save, |s: &emusen_crystal::session::Session, rec, ctx| s.save_resume(rec, ctx));
state_call!(emusen_crystal_resume_load, |s: &emusen_crystal::session::Session, rec, ctx| s.load_resume(rec, ctx));

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_state_slot_save(rt: *mut emusen_crystal_runtime, session: u32, slot: u32) -> i32 {
    guard_i32(|| {
        code((|| {
            let r = unsafe { runtime(rt) }?;
            let s = r.sessions.get(session).map_err(|(st, w)| fail(st, w))?;
            done(r.with_records(|records| r.with_ctx(|ctx| s.save_slot(slot, records, ctx))))
        })())
    })
}

/// Safety: `rt` a live runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_state_slot_load(rt: *mut emusen_crystal_runtime, session: u32, slot: u32) -> i32 {
    guard_i32(|| {
        code((|| {
            let r = unsafe { runtime(rt) }?;
            let s = r.sessions.get(session).map_err(|(st, w)| fail(st, w))?;
            done(r.with_records(|records| r.with_ctx(|ctx| s.load_slot(slot, records, ctx))))
        })())
    })
}

/// Safety: `rt` a live runtime; `path` valid for `path_len` bytes; `out` null or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_state_record(rt: *mut emusen_crystal_runtime, path: *const u8, path_len: usize, out: *mut u8, len: usize) -> i64 {
    guard_i64(|| {
        let read = || -> Result<String, i32> {
            let r = unsafe { runtime(rt) }?;
            let at = unsafe { text(path, path_len) }?.filter(|p| !p.is_empty()).ok_or_else(|| fail(svc::BAD_ARGUMENT, "the path must be given"))?;
            r.state_record_json(at).map_err(|(st, w)| fail(st, w))
        };
        match read() {
            Ok(json) => unsafe { put(json.as_bytes(), out, len) },
            Err(status) => status as i64,
        }
    })
}

/// Safety: `rt` a live runtime; `path` valid for `path_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_crystal_state_forget(rt: *mut emusen_crystal_runtime, path: *const u8, path_len: usize) -> i32 {
    guard_i32(|| {
        code((|| {
            let r = unsafe { runtime(rt) }?;
            let at = unsafe { text(path, path_len) }?.filter(|p| !p.is_empty()).ok_or_else(|| fail(svc::BAD_ARGUMENT, "the path must be given"))?;
            done(r.state_forget(at))
        })())
    })
}
