use super::*;
use std::cell::RefCell;

#[derive(Default)]
struct MockCtx {
    single_calls: RefCell<Vec<(String, u32, u32)>>,
    wide_calls: RefCell<Vec<(String, u32, u64, u32, u32)>>,
    removed_ids: RefCell<Vec<u32>>,
    fail_on_call: usize,
}

unsafe extern "C" fn mock_freeze_add(ctx: *mut c_void, _s: u32, sp: *const u8, sp_len: usize, addr: u32, val: u32) -> i64 {
    let c = unsafe { &*(ctx as *const MockCtx) };
    let space = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(sp, sp_len)) }.to_string();
    let mut calls = c.single_calls.borrow_mut();
    if c.fail_on_call != 0 && calls.len() + 1 == c.fail_on_call {
        return abi::status::FAULT as i64;
    }
    calls.push((space, addr, val));
    calls.len() as i64
}

unsafe extern "C" fn mock_freeze_remove(ctx: *mut c_void, _s: u32, id: u32) -> i32 {
    let c = unsafe { &*(ctx as *const MockCtx) };
    c.removed_ids.borrow_mut().push(id);
    0
}

unsafe extern "C" fn mock_freeze_add_wide(
    ctx: *mut c_void,
    _s: u32,
    sp: *const u8,
    sp_len: usize,
    addr: u32,
    val: u64,
    w: u32,
    be: u32,
) -> i64 {
    let c = unsafe { &*(ctx as *const MockCtx) };
    let space = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(sp, sp_len)) }.to_string();
    let mut calls = c.wide_calls.borrow_mut();
    calls.push((space, addr, val, w, be));
    99
}

fn empty_table(ctx: *mut MockCtx, size: u32, version: u32) -> emusen_session_v1 {
    emusen_session_v1 {
        size,
        version,
        ctx: ctx as *mut c_void,
        freeze_add: Some(mock_freeze_add),
        freeze_remove: Some(mock_freeze_remove),
        ..abi::blank_table()
    }
}

#[test]
fn freeze_add_wide_uses_v14_or_decomposes_on_v13() {
    let mut ctx = MockCtx::default();
    let mut t14 = empty_table(&mut ctx, std::mem::size_of::<emusen_session_v1>() as u32, abi::VERSION);
    t14.freeze_add_wide = Some(mock_freeze_add_wide);
    let s14 = unsafe { Session::from_table((&t14 as *const emusen_session_v1).cast()) }.unwrap();
    assert_eq!(s14.freeze_add_wide("RDRAM", 0x100, 0x1234_5678, 4, true).unwrap(), 99);
    assert_eq!(ctx.wide_calls.borrow().as_slice(), &[("RDRAM".to_string(), 0x100, 0x1234_5678, 4, 1)]);

    let v13_size = std::mem::offset_of!(emusen_session_v1, freeze_add_wide) as u32;
    let t13 = empty_table(&mut ctx, v13_size, (1 << 16) | 3);
    let s13 = unsafe { Session::from_table((&t13 as *const emusen_session_v1).cast()) }.unwrap();
    assert!(s13.freeze_add_wide("WRAM", 0x20, 0x1_0000, 2, false).unwrap_err().is(abi::status::BAD_ARGUMENT));
    assert!(ctx.single_calls.borrow().is_empty());
    assert_eq!(s13.freeze_add_wide("WRAM", 0x20, 0xABCD, 2, false).unwrap(), 1);
    assert_eq!(s13.freeze_add_wide("RDRAM", 0x40, 0x1122_3344, 4, true).unwrap(), 3);
    assert_eq!(
        ctx.single_calls.borrow().as_slice(),
        &[
            ("WRAM".to_string(), 0x20, 0xCD),
            ("WRAM".to_string(), 0x21, 0xAB),
            ("RDRAM".to_string(), 0x40, 0x11),
            ("RDRAM".to_string(), 0x41, 0x22),
            ("RDRAM".to_string(), 0x42, 0x33),
            ("RDRAM".to_string(), 0x43, 0x44),
        ]
    );

    let mut fail_ctx = MockCtx { fail_on_call: 2, ..MockCtx::default() };
    let t13_fail = empty_table(&mut fail_ctx, v13_size, (1 << 16) | 3);
    let s13_fail = unsafe { Session::from_table((&t13_fail as *const emusen_session_v1).cast()) }.unwrap();
    assert!(s13_fail.freeze_add_wide("WRAM", 0x20, 0xABCD, 2, false).unwrap_err().is(abi::status::FAULT));
    assert_eq!(fail_ctx.removed_ids.borrow().as_slice(), &[1]);
}

#[test]
fn v15_debug_views_work_and_v14_reports_not_supported() {
    unsafe extern "C" fn mock_caps(_ctx: *mut c_void, _s: u32, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"architecture":"tile2d","system":"snes"}"#, o, l) }
    }
    unsafe extern "C" fn mock_layers(_ctx: *mut c_void, _s: u32, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"[{"index":0,"name":"BG1"}]"#, o, l) }
    }
    unsafe extern "C" fn mock_gfx(_ctx: *mut c_void, _s: u32, v: *const u8, vl: usize, o: *mut u8, l: usize) -> i64 {
        let view = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(v, vl)) };
        if view == "ps1_vram" {
            unsafe { abi::copy_answer(&[1, 0, 0, 0, 1, 0, 0, 0, 255, 0, 0, 255], o, l) }
        } else {
            abi::status::ABSENT as i64
        }
    }
    let mut ctx = MockCtx::default();
    let mut t15 = empty_table(&mut ctx, std::mem::size_of::<emusen_session_v1>() as u32, abi::VERSION);
    t15.debug_caps = Some(mock_caps);
    t15.tilemap_layers = Some(mock_layers);
    t15.gfx_view = Some(mock_gfx);
    let s15 = unsafe { Session::from_table((&t15 as *const emusen_session_v1).cast()) }.unwrap();
    assert!(s15.has_debug_caps() && s15.has_tilemap_layers() && s15.has_gfx_view());
    assert_eq!(s15.debug_caps().unwrap()["architecture"], "tile2d");
    assert_eq!(s15.tilemap_layers().unwrap()[0]["name"], "BG1");
    assert_eq!(s15.gfx_view("ps1_vram").unwrap().len(), 12);
    assert!(s15.gfx_view("unknown").unwrap_err().is(abi::status::ABSENT));

    let v14_size = std::mem::offset_of!(emusen_session_v1, debug_caps) as u32;
    let t14 = empty_table(&mut ctx, v14_size, (1 << 16) | 4);
    let s14 = unsafe { Session::from_table((&t14 as *const emusen_session_v1).cast()) }.unwrap();
    assert!(!s14.has_debug_caps() && !s14.has_tilemap_layers() && !s14.has_gfx_view());
    assert!(s14.debug_caps().unwrap_err().is(abi::status::NOT_SUPPORTED));
    assert!(s14.tilemap_layers().unwrap_err().is(abi::status::NOT_SUPPORTED));
    assert!(s14.gfx_view("ps1_vram").unwrap_err().is(abi::status::NOT_SUPPORTED));
}

#[test]
fn v16_telemetry_helpers_and_audio_peek_forward_expected_kinds() {
    unsafe extern "C" fn mock_telemetry(_ctx: *mut c_void, _s: u32, kind: u32, o: *mut u8, l: usize) -> i64 {
        let body: &[u8] = match kind {
            abi::telemetry::UNITS => br#"[{"id":256,"name":"PPU","kind":"video","writable_registers":false,"registers":[]}]"#,
            abi::telemetry::COUNTERS => br#"[{"name":"frames","label":"Frames","unit":"frames","kind":"total","value":42}]"#,
            abi::telemetry::PHASES => br#"[{"name":"cpu","ms":2.5,"percent":15.0,"budget_ms":16.6}]"#,
            _ => return abi::status::NOT_SUPPORTED as i64,
        };
        unsafe { abi::copy_answer(body, o, l) }
    }
    unsafe extern "C" fn mock_audio_peek(_ctx: *mut c_void, _s: u32, o: *mut u8, l: usize) -> i64 {
        let mut raw = Vec::new();
        raw.extend_from_slice(&44100u32.to_le_bytes());
        raw.extend_from_slice(&1234i16.to_le_bytes());
        unsafe { abi::copy_answer(&raw, o, l) }
    }
    let mut ctx = MockCtx::default();
    let mut t16 = empty_table(&mut ctx, std::mem::size_of::<emusen_session_v1>() as u32, abi::VERSION);
    t16.telemetry = Some(mock_telemetry);
    t16.audio_peek = Some(mock_audio_peek);
    let s16 = unsafe { Session::from_table((&t16 as *const emusen_session_v1).cast()) }.unwrap();
    assert_eq!(s16.units().unwrap()[0]["name"], "PPU");
    assert_eq!(s16.units().unwrap()[0]["writable_registers"], false);
    assert_eq!(s16.telemetry_counters().unwrap()[0]["value"], 42);
    assert_eq!(s16.telemetry_phases().unwrap()[0]["name"], "cpu");
    assert_eq!(s16.audio_peek().unwrap().len(), 6);
}

#[test]
fn v17_endpoints_work_and_v16_reports_not_supported() {
    unsafe extern "C" fn mock_trace(_ctx: *mut c_void, _s: u32, _op: u32, _a: *const u8, _al: usize, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"supported":true,"armed":false}"#, o, l) }
    }
    unsafe extern "C" fn mock_hw(_ctx: *mut c_void, _s: u32, _op: u32, _a: *const u8, _al: usize, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"supported":true,"armed":false}"#, o, l) }
    }
    unsafe extern "C" fn mock_cdl(_ctx: *mut c_void, _s: u32, _op: u32, _a: *const u8, _al: usize, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(&[0x01, 0x04], o, l) }
    }
    unsafe extern "C" fn mock_mmio(_ctx: *mut c_void, _s: u32, _g: *const u8, _gl: usize, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"system":"nes","groups":["PPU"],"registers":[]}"#, o, l) }
    }
    unsafe extern "C" fn mock_search(_ctx: *mut c_void, _s: u32, _a: *const u8, _al: usize, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"space":"RAM","total_matches":1,"truncated":false,"matches":[{"address":16}]}"#, o, l) }
    }
    let mut ctx = MockCtx::default();
    let mut t17 = empty_table(&mut ctx, std::mem::size_of::<emusen_session_v1>() as u32, abi::VERSION);
    t17.trace_op = Some(mock_trace);
    t17.hw_events_op = Some(mock_hw);
    t17.cdl_op = Some(mock_cdl);
    t17.mmio_registers = Some(mock_mmio);
    t17.space_search = Some(mock_search);
    let s17 = unsafe { Session::from_table((&t17 as *const emusen_session_v1).cast()) }.unwrap();
    assert!(s17.has_trace_op() && s17.has_hw_events_op() && s17.has_cdl_op() && s17.has_mmio_registers() && s17.has_space_search());
    assert!(String::from_utf8(s17.trace_op(abi::trace::STATUS, "{}").unwrap()).unwrap().contains("\"supported\":true"));
    assert!(String::from_utf8(s17.hw_events_op(abi::hw_events::STATUS, "{}").unwrap()).unwrap().contains("\"supported\":true"));
    assert_eq!(s17.cdl_op(abi::cdl::SLICE, "{}").unwrap(), vec![0x01, 0x04]);
    assert_eq!(s17.mmio_registers(Some("PPU")).unwrap()["system"], "nes");
    assert_eq!(s17.space_search("{}").unwrap()["total_matches"], 1);

    let v16_size = std::mem::offset_of!(emusen_session_v1, trace_op) as u32;
    let t16 = empty_table(&mut ctx, v16_size, (1 << 16) | 6);
    let s16 = unsafe { Session::from_table((&t16 as *const emusen_session_v1).cast()) }.unwrap();
    assert!(!s16.has_trace_op() && !s16.has_hw_events_op() && !s16.has_cdl_op() && !s16.has_mmio_registers() && !s16.has_space_search());
    assert!(s16.trace_op(abi::trace::STATUS, "{}").unwrap_err().is(abi::status::NOT_SUPPORTED));
    assert!(s16.hw_events_op(abi::hw_events::STATUS, "{}").unwrap_err().is(abi::status::NOT_SUPPORTED));
    assert!(s16.cdl_op(abi::cdl::STATUS, "{}").unwrap_err().is(abi::status::NOT_SUPPORTED));
    assert!(s16.mmio_registers(None).unwrap_err().is(abi::status::NOT_SUPPORTED));
    assert!(s16.space_search("{}").unwrap_err().is(abi::status::NOT_SUPPORTED));
}
