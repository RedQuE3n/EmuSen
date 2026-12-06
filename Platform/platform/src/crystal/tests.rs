use super::events::HANDLES;
use super::*;
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};


#[test]
fn subscription_wait_wakes_cleanly_when_unsubscribed_concurrently() {
    let rt = empty_runtime_for_tests();
    let sub = unsafe { emusen_crystal_subscribe(rt, 0, 0) };
    assert!(!sub.is_null());
    let addr = sub as usize;
    let ready = Arc::new(Barrier::new(2));
    let ready_wait = ready.clone();
    let waiter = std::thread::spawn(move || {
        ready_wait.wait();
        let started = Instant::now();
        let code = unsafe { emusen_crystal_subscription_wait(std::ptr::without_provenance_mut(addr), 10_000) };
        (code, started.elapsed())
    });
    ready.wait();
    std::thread::sleep(Duration::from_millis(25));
    assert_eq!(unsafe { emusen_crystal_unsubscribe(sub) }, 0);
    let (code, elapsed) = waiter.join().unwrap();
    assert_eq!(code, 0, "unsubscribed waiter returns 0 rather than hanging or faulting");
    assert!(elapsed < Duration::from_secs(2), "waiter woke promptly: {elapsed:?}");
    assert_eq!(unsafe { emusen_crystal_subscription_wait(sub, 10) }, svc::NULL);

    for _ in 0..64 {
        let sub = unsafe { emusen_crystal_subscribe(rt, 0, 0) };
        assert!(!sub.is_null());
        let addr = sub as usize;
        let gate = Arc::new(Barrier::new(2));
        let gate_w = gate.clone();
        let t = std::thread::spawn(move || {
            gate_w.wait();
            unsafe { emusen_crystal_subscription_wait(std::ptr::without_provenance_mut(addr), 2_000) }
        });
        gate.wait();
        assert_eq!(unsafe { emusen_crystal_unsubscribe(sub) }, 0);
        let res = t.join().unwrap();
        assert!(res == 0 || res == svc::NULL, "unexpected wait status: {res}");
    }
    assert_eq!(unsafe { emusen_crystal_free(rt) }, 0);
}

#[test]
fn concurrent_double_unsubscribe_succeeds_exactly_once() {
    let rt = empty_runtime_for_tests();
    for _ in 0..100 {
        let sub = unsafe { emusen_crystal_subscribe(rt, 0, 0) };
        assert!(!sub.is_null());
        let addr = sub as usize;
        let gate = Arc::new(Barrier::new(2));
        let g1 = gate.clone();
        let t1 = std::thread::spawn(move || {
            g1.wait();
            unsafe { emusen_crystal_unsubscribe(std::ptr::without_provenance_mut(addr)) }
        });
        let t2 = std::thread::spawn(move || {
            gate.wait();
            unsafe { emusen_crystal_unsubscribe(std::ptr::without_provenance_mut(addr)) }
        });
        let mut results = [t1.join().unwrap(), t2.join().unwrap()];
        results.sort();
        assert_eq!(results, [svc::NULL, 0], "exactly one caller must win unsubscribe");
    }
    assert_eq!(unsafe { emusen_crystal_free(rt) }, 0);
}

#[test]
fn runtime_free_evicts_unclosed_subscription_handles() {
    let rt = empty_runtime_for_tests();
    let sub = unsafe { emusen_crystal_subscribe(rt, 0, 0) };
    assert!(!sub.is_null());
    let key = sub as usize;
    assert!(HANDLES.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&key));
    assert_eq!(unsafe { emusen_crystal_free(rt) }, 0);
    assert!(!HANDLES.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&key));
    assert_eq!(unsafe { emusen_crystal_unsubscribe(sub) }, svc::NULL);
}

#[test]
fn cards_op_two_pass_copy_out_executes_once_via_waiting_cache() {
    let dir = std::env::temp_dir().join(format!("platform-cards-2pass-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    emusen_galaxia::tree::set_thread_scope(Some(emusen_galaxia::tree::ThreadScope {
        config: Some(dir.join("etc")),
        data: Some(dir.join("data")),
        legacy: Some(dir.join("legacy")),
    }));
    let rt = empty_runtime_for_tests();
    let card = dir.join("data/Saves/PlayStation/Cards/Test.mcr");
    let args = serde_json::json!({ "path": card }).to_string();
    let needed = unsafe { emusen_crystal_cards_op(rt, emusen_crystal::abi::CARDS_NEW, args.as_ptr(), args.len(), std::ptr::null_mut(), 0) };
    assert!(needed > 0, "expected length, got {needed}");
    let mut buf = vec![0u8; needed as usize];
    let copied = unsafe { emusen_crystal_cards_op(rt, emusen_crystal::abi::CARDS_NEW, args.as_ptr(), args.len(), buf.as_mut_ptr(), buf.len()) };
    assert_eq!(copied, needed);
    let reply: serde_json::Value = serde_json::from_slice(&buf).unwrap();
    assert!(reply.get("done").is_some(), "valid json reply: {reply}");

    let runs = std::sync::atomic::AtomicUsize::new(0);
    for call_kind in [1u8, 2u8, 3u8] {
        runs.store(0, std::sync::atomic::Ordering::SeqCst);
        let make = || -> Result<String, i32> {
            runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok("recorded".to_string())
        };
        let n = unsafe { crate::reply::answer(&CRYSTAL_WAITING, call_kind, "k", std::ptr::null_mut(), 0, make, |s| s) };
        let mut out = vec![0u8; n as usize];
        let m = unsafe { crate::reply::answer(&CRYSTAL_WAITING, call_kind, "k", out.as_mut_ptr(), out.len(), || { runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst); Ok("second".to_string()) }, |s| s) };
        assert_eq!((n, m, &out[..]), (8, 8, &b"recorded"[..]));
        assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    assert_eq!(unsafe { emusen_crystal_free(rt) }, 0);
    emusen_galaxia::tree::set_thread_scope(None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn panic_in_crystal_guard_records_last_error_without_unwinding() {
    assert_eq!(guard_i32(|| panic!("i32 fault")), svc::FAULT);
    let mut buf = [0u8; 64];
    let n = unsafe { emusen_crystal_last_error(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len()) };
    assert!(n > 0);
    assert!(std::str::from_utf8(&buf[..n as usize]).unwrap().contains("i32 fault"));
    assert_eq!(guard_i64(|| panic!("i64 fault")), svc::FAULT as i64);
    assert!(guard_ptr::<u8>(|| panic!("ptr fault")).is_null());
    assert!(guard_const_ptr::<u8>(|| panic!("cptr fault")).is_null());
}
