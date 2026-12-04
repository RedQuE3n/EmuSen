//! Platform C ABI v53 exports and `emusen.diag` DianaSh service over `emusen_galaxia::diag`.

use crate::serenity::guard;
use crate::{bytes, fail, fail_io, required, status};
use emusen_galaxia::diag::{self, DiagServiceV1, ThreadPhase, ThreadRole};
use std::path::Path;

pub const SERVICE: &str = diag::DIAG_SERVICE;
pub const MAJOR: u32 = diag::DIAG_SERVICE_MAJOR;
pub const MINOR: u32 = diag::DIAG_SERVICE_MINOR;

pub static TABLE: DiagServiceV1 = DiagServiceV1 {
    size: std::mem::size_of::<DiagServiceV1>() as u32,
    snapshot: emusen_diag_snapshot,
    dump_file: emusen_diag_dump_file,
    selftest: service_selftest,
};

thread_local! {
    static WAITING: crate::reply::Waiting = const { std::cell::RefCell::new(None) };
}

/// Initializes the diagnostics shared page, watchdog thread, and signal/panic hooks.
#[unsafe(no_mangle)]
pub extern "C" fn emusen_diag_init(flags: u32) -> i32 {
    guard(|s| s, || diag::init(flags))
}

/// # Safety: `name` must be valid for `name_len` UTF-8 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_diag_thread_register(name: *const u8, name_len: usize, role: u32) -> i64 {
    guard(|s| s as i64, || {
        let name = match unsafe { required(name, name_len) } {
            Ok(name) => name,
            Err(code) => return code as i64,
        };
        if name.is_empty() {
            return fail(status::BAD_ARGUMENT, "thread name must not be empty") as i64;
        }
        let token = diag::register_thread(name, ThreadRole::from_u32(role));
        if token == 0 {
            return fail(status::REFUSED, "all diagnostics thread slots are occupied") as i64;
        }
        token as i64
    })
}

/// Updates a registered thread slot's phase and argument atomically.
#[unsafe(no_mangle)]
pub extern "C" fn emusen_diag_thread_phase(slot_token: u64, phase: u32, arg: u64) -> i32 {
    guard(|s| s, || {
        let Some(phase) = ThreadPhase::from_u32(phase) else {
            return fail(status::BAD_ARGUMENT, format!("unknown thread phase {phase}"));
        };
        if diag::set_thread_phase(slot_token, phase, arg) {
            0
        } else {
            fail(status::ABSENT, "thread slot token is not active")
        }
    })
}

/// Releases a registered thread slot and logs `thread_exit`.
#[unsafe(no_mangle)]
pub extern "C" fn emusen_diag_thread_unregister(slot_token: u64) -> i32 {
    guard(|s| s, || {
        if diag::unregister_thread(slot_token) {
            0
        } else {
            fail(status::ABSENT, "thread slot token is not active")
        }
    })
}

/// # Safety: `msg` must be valid for `msg_len` bytes, or null when `msg_len` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_diag_record(
    subsystem: u32,
    level: u32,
    kind: u32,
    a: u64,
    b: u64,
    msg: *const u8,
    msg_len: usize,
) -> i32 {
    guard(|s| s, || {
        let slice = match unsafe { bytes(msg, msg_len) } {
            Ok(slice) => slice,
            Err(code) => return code,
        };
        diag::record_raw(subsystem as u8, level as u8, kind as u16, a, b, slice);
        0
    })
}

/// Updates active UI screen and window state flags in the shared diagnostics header.
#[unsafe(no_mangle)]
pub extern "C" fn emusen_diag_set_ui_state(shown_screen: u32, prev_screen: u32, window_flags: u32) -> i32 {
    guard(|s| s, || {
        diag::set_ui_state(shown_screen, prev_screen, window_flags);
        0
    })
}

/// Updates picture handoff and shader builder telemetry in the shared diagnostics page.
#[unsafe(no_mangle)]
pub extern "C" fn emusen_diag_set_feed_state(
    swaps: u64,
    handed: u64,
    shown: u64,
    dropped: u64,
    repeated: u64,
    last_swap_ns: i64,
    drawing_tid: u64,
    builder_phase: u32,
) -> i32 {
    guard(|s| s, || {
        let swap_ns = last_swap_ns.max(0) as u64;
        diag::set_feed_state(swaps, handed, shown, dropped, repeated, swap_ns, drawing_tid, 0, builder_phase);
        0
    })
}

/// # Safety: `out` must be valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_diag_snapshot(flags: u32, out: *mut u8, len: usize) -> i64 {
    guard(|s| s as i64, || {
        if out.is_null() {
            WAITING.with_borrow_mut(|w| *w = None);
        }
        let key = flags.to_string();
        let make = || -> Result<String, i32> {
            let snap = diag::snapshot_current(flags);
            serde_json::to_string(&snap).map_err(|err| fail(status::IO, format!("failed to serialize diag snapshot: {err}")))
        };
        unsafe { crate::reply::answer(&WAITING, 1, &key, out, len, make, |s| s) }
    })
}

/// # Safety: `path` must be valid for `path_len` UTF-8 bytes or null when `path_len` is 0; `out` must be valid for `len` bytes or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_diag_dump_file(path: *const u8, path_len: usize, out: *mut u8, len: usize) -> i64 {
    guard(|s| s as i64, || {
        let raw = match unsafe { crate::reply::text(path, path_len, |code, msg| fail(code, msg)) } {
            Ok(raw) => raw,
            Err(code) => return code as i64,
        };
        if out.is_null() {
            WAITING.with_borrow_mut(|w| *w = None);
        }
        let make = || -> Result<String, i32> {
            let trimmed = raw.trim();
            let target = (!trimmed.is_empty()).then(|| Path::new(trimmed));
            diag::dump_to_file(target)
                .map(|p| p.to_string_lossy().into_owned())
                .map_err(|err| fail_io(&err))
        };
        unsafe { crate::reply::answer(&WAITING, 2, raw, out, len, make, |s| s) }
    })
}

unsafe extern "C" fn service_selftest(out: *mut u8, len: usize) -> i64 {
    guard(|s| s as i64, || {
        if out.is_null() {
            WAITING.with_borrow_mut(|w| *w = None);
        }
        let make = || -> Result<String, i32> {
            let report = diag::run_selftest();
            serde_json::to_string(&report).map_err(|err| fail(status::IO, format!("failed to serialize selftest: {err}")))
        };
        unsafe { crate::reply::answer(&WAITING, 3, "", out, len, make, |s| s) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_snapshot(flags: u32) -> serde_json::Value {
        let len = unsafe { emusen_diag_snapshot(flags, std::ptr::null_mut(), 0) };
        assert!(len > 0);
        let mut tiny = [0u8; 4];
        assert_eq!(unsafe { emusen_diag_snapshot(flags, tiny.as_mut_ptr(), tiny.len()) }, len);
        let mut out = vec![0u8; len as usize];
        assert_eq!(unsafe { emusen_diag_snapshot(flags, out.as_mut_ptr(), out.len()) }, len);
        serde_json::from_slice(&out).unwrap()
    }

    #[test]
    fn diag_c_abi_roundtrips_threads_events_ui_feed_snapshot_and_dump() {
        assert_eq!(emusen_diag_init(diag::DIAG_INIT_DEFAULT), 0);

        assert_eq!(unsafe { emusen_diag_thread_register(std::ptr::null(), 4, 1) }, status::NULL as i64);
        let bad_utf8 = [0xFFu8];
        assert_eq!(unsafe { emusen_diag_thread_register(bad_utf8.as_ptr(), 1, 1) }, status::BAD_STRING as i64);
        assert_eq!(unsafe { emusen_diag_thread_register(b"".as_ptr(), 0, 1) }, status::BAD_ARGUMENT as i64);

        let name = b"abi-test-thread";
        let token = unsafe { emusen_diag_thread_register(name.as_ptr(), name.len(), ThreadRole::QtGui as u32) };
        assert!(token > 0);
        assert_eq!(emusen_diag_thread_phase(token as u64, 999, 0), status::BAD_ARGUMENT);
        assert_eq!(emusen_diag_thread_phase(token as u64, ThreadPhase::QtRenderDraw as u32, 42), 0);
        assert_eq!(emusen_diag_set_ui_state(3, 1, diag::window_flags::ACTIVE | diag::window_flags::DEBUG_OPEN), 0);
        assert_eq!(emusen_diag_set_feed_state(100, 99, 98, 2, 1, 123_456, 777, diag::builder_phase::READY), 0);
        let msg = b"abi-event-ok";
        assert_eq!(
            unsafe { emusen_diag_record(diag::Subsystem::Ui as u32, diag::Level::Info as u32, diag::EventKind::Generic as u32, 7, 9, msg.as_ptr(), msg.len()) },
            0
        );
        assert_eq!(unsafe { emusen_diag_record(0, 0, 0, 0, 0, std::ptr::null(), 5) }, status::NULL);

        let snap = read_snapshot(0);
        assert_eq!(snap["schema"].as_u64(), Some(1));
        assert_eq!(snap["ui"]["shown_screen"].as_u64(), Some(3));
        assert_eq!(snap["ui"]["prev_screen"].as_u64(), Some(1));
        assert_eq!(snap["picture_feed"]["swaps"].as_u64(), Some(100));
        assert_eq!(snap["picture_feed"]["builder_phase"].as_str(), Some("READY"));
        assert!(snap["threads"].as_array().unwrap().iter().any(|t| t["name"].as_str() == Some("abi-test-thread") && t["phase"].as_str() == Some("QtRenderDraw")));
        assert!(snap["events"].as_array().unwrap().iter().any(|e| e["msg"].as_str() == Some("abi-event-ok") && e["arg_a"].as_u64() == Some(7)));

        assert_eq!(emusen_diag_thread_unregister(token as u64), 0);
        assert_eq!(emusen_diag_thread_unregister(token as u64), status::ABSENT);
        assert_eq!(emusen_diag_thread_phase(token as u64, ThreadPhase::Idle as u32, 0), status::ABSENT);

        let target = std::env::temp_dir().join(format!("platform-diag-abi-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&target);
        let target_str = target.to_string_lossy();
        let dlen = unsafe { emusen_diag_dump_file(target_str.as_ptr(), target_str.len(), std::ptr::null_mut(), 0) };
        assert!(dlen > 0);
        let mut out = vec![0u8; dlen as usize];
        assert_eq!(unsafe { emusen_diag_dump_file(target_str.as_ptr(), target_str.len(), out.as_mut_ptr(), out.len()) }, dlen);
        assert_eq!(String::from_utf8(out).unwrap(), target_str);
        assert!(target.exists());
        let parsed: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&target).unwrap()).unwrap();
        assert_eq!(parsed["schema"].as_u64(), Some(1));
        let _ = std::fs::remove_file(&target);
    }

    #[test]
    fn dianash_stack_commands_work_via_emusen_diag_service_with_no_game_session() {
        let root = std::env::temp_dir().join(format!("platform-diag-sh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Logs")).unwrap();
        let root_str = root.to_string_lossy().into_owned();
        let cfg = emusen_dianash::abi::dianash_config {
            size: std::mem::size_of::<emusen_dianash::abi::dianash_config>() as u32,
            flags: 0,
            root: emusen_dianash::abi::dianash_bytes::of(root_str.as_bytes()),
            budget_ms: 5_000,
        };
        let sh = unsafe { crate::dianash::dianash_new(&cfg) };
        assert!(!sh.is_null());
        let run_line = |line: &str| -> (i32, String) {
            let rc = unsafe { crate::dianash::dianash_submit(sh, 0, line.as_ptr(), line.len()) };
            assert_eq!(rc, emusen_dianash::abi::DONE);
            let mut st = -1i32;
            assert_eq!(unsafe { crate::dianash::dianash_last_status(sh, 0, &mut st) }, 0);
            let len = unsafe { crate::dianash::dianash_output_take(sh, std::ptr::null_mut(), 0) };
            let mut buf = vec![0u8; len.max(0) as usize];
            if len > 0 {
                let got = unsafe { crate::dianash::dianash_output_take(sh, buf.as_mut_ptr(), buf.len()) };
                assert_eq!(got, len);
            }
            (st, String::from_utf8(buf).unwrap())
        };

        let (st, out) = run_line("stack status --json");
        assert_eq!(st, 0, "{out}");
        let sv: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(sv["pid"].as_u64(), Some(u64::from(std::process::id())));

        let (st, out) = run_line("stack threads --json");
        assert_eq!(st, 0, "{out}");
        let tv: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        assert!(tv["threads"].as_array().is_some_and(|a| !a.is_empty()));

        let (st, out) = run_line("stack locks");
        assert_eq!(st, 0, "{out}");
        assert!(out.contains("CrystalGate:") && out.contains("PictureFeed:"));

        let (st, out) = run_line("stack events 5 --json");
        assert_eq!(st, 0, "{out}");
        let ev: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        assert!(ev["events"].is_array());

        let (st, out) = run_line("stack watch 50 --count 2");
        assert_eq!(st, 0, "{out}");
        assert_eq!(out.lines().count(), 2);

        let (st, out) = run_line("stack dump /Logs/test-diag.json --json");
        assert_eq!(st, 0, "{out}");
        let dv: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(dv["path"].as_str(), Some("/Logs/test-diag.json"));
        assert!(dv.get("real_path").is_none(), "must not leak raw host path: {dv}");
        assert!(root.join("Logs/test-diag.json").exists());

        let (st, out) = run_line("stack dump bare-diag.json --json");
        assert_eq!(st, 0, "{out}");
        let bv: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(bv["path"].as_str(), Some("/Logs/bare-diag.json"));
        assert!(bv.get("real_path").is_none());
        assert!(root.join("Logs/bare-diag.json").exists());

        let (st, _) = run_line("stack dump /appsettings.json");
        assert_eq!(st, 1);
        assert!(!root.join("appsettings.json").exists());

        let (st, _) = run_line("stack dump /Logs/../appsettings.json");
        assert_eq!(st, 1);
        assert!(!root.join("appsettings.json").exists());

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("appsettings.json"), root.join("Logs/escape.json")).unwrap();
            let (st, _) = run_line("stack dump /Logs/escape.json");
            assert_eq!(st, 1);
            assert!(!root.join("appsettings.json").exists());
        }

        let (st, out) = run_line("stack selftest --json");
        assert_eq!(st, 0, "{out}");
        let rv: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(rv["passed"].as_bool(), Some(true));

        assert_eq!(unsafe { crate::dianash::dianash_free(sh) }, 0);
        let _ = std::fs::remove_dir_all(&root);
    }
}
