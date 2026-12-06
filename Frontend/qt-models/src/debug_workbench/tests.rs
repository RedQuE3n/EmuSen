use super::*;

struct FakeDebug {
    has_tiles: bool,
    has_sprites: bool,
    has_palettes: bool,
    stride: i64,
    spaces: Vec<Value>,
    processors: Vec<Value>,
    ram: Vec<u8>,
    caps_json: Option<Value>,
    layers_json: Option<Value>,
    sprite_list: Option<Value>,
    gfx_views_data: Vec<(&'static str, Vec<u8>)>,
    stack_rows: Vec<Value>,
    dma_rows: Vec<Value>,
    vector_rows: Vec<Value>,
    trace_status: Option<Value>,
    trace_tail: Option<Value>,
    cdl_status: Option<Value>,
    cdl_slice_bytes: Option<Vec<u8>>,
    counters_slice_json: Option<Value>,
    hw_events_status: Option<Value>,
    hw_events_snapshot: Option<Value>,
    mmio_json: Option<Value>,
    search_json: Option<Value>,
}

impl Default for FakeDebug {
    fn default() -> Self {
        Self {
            has_tiles: false,
            has_sprites: false,
            has_palettes: false,
            stride: 0,
            spaces: vec![json!({ "name": "WRAM", "size": 512, "writable": true, "side_effects": false })],
            processors: vec![],
            ram: (0..=255u8).collect(),
            caps_json: None,
            layers_json: None,
            sprite_list: None,
            gfx_views_data: vec![],
            stack_rows: vec![],
            dma_rows: vec![],
            vector_rows: vec![],
            trace_status: None,
            trace_tail: None,
            cdl_status: None,
            cdl_slice_bytes: None,
            counters_slice_json: None,
            hw_events_status: None,
            hw_events_snapshot: None,
            mmio_json: None,
            search_json: None,
        }
    }
}

impl DebugSource for FakeDebug {
    fn info_json(&self) -> Result<Value, String> {
        Ok(json!({
            "system": if self.processors.is_empty() { "libretro" } else { "snes" },
            "engine": if self.processors.is_empty() { "Libretro" } else { "Venus" },
            "byte_order": "little",
            "frame": 42,
            "max_sprites": if self.has_sprites { 128 } else { 0 },
            "tilemap_entry_stride": self.stride,
            "capabilities": if self.processors.is_empty() { vec!["freezes"] } else { vec!["breakpoints", "watches", "dma_channels", "vectors"] },
        }))
    }
    fn spaces(&self) -> Result<Value, String> {
        Ok(Value::Array(self.spaces.clone()))
    }
    fn space_read(&self, _space: &str, addr: u32, out: &mut [u8]) -> Result<(), String> {
        let start = (addr as usize).min(self.ram.len());
        let n = out.len().min(self.ram.len() - start);
        out[..n].copy_from_slice(&self.ram[start..start + n]);
        Ok(())
    }
    fn space_write(&self, _space: &str, _addr: u32, _data: &[u8]) -> Result<(), String> {
        Ok(())
    }
    fn resolve_physical(&self, addr: u32) -> Result<Option<Value>, String> {
        Ok(Some(json!({ "space": "ROM", "offset": addr, "addressable": true })))
    }
    fn processors(&self) -> Result<Value, String> {
        Ok(Value::Array(self.processors.clone()))
    }
    fn registers(&self, _cpu: u32) -> Result<Value, String> {
        Ok(json!([{ "name": "PC", "value": 0x8000, "bits": 16 }]))
    }
    fn set_register(&self, _cpu: u32, _name: &str, _value: u64) -> Result<(), String> {
        Ok(())
    }
    fn disassemble(&self, _cpu: u32, _space: Option<&str>, addr: u32, _count: u32) -> Result<Value, String> {
        Ok(json!([{ "address": addr, "bytes": [0xEA], "mnemonic": "NOP", "operands": "" }]))
    }
    fn halt_state(&self, _cpu: u32) -> Result<Value, String> {
        Ok(json!({}))
    }
    fn call_stack(&self, _cpu: u32, _count: u32) -> Result<Value, String> {
        Ok(Value::Array(self.stack_rows.clone()))
    }
    fn bp_list(&self, _cpu: u32) -> Result<Value, String> {
        Ok(json!({ "code": [], "data": [] }))
    }
    fn bp_add(&self, _cpu: u32, _addr: u32) -> Result<i64, String> {
        Ok(1)
    }
    fn bp_remove(&self, _cpu: u32, _id: u32) -> Result<(), String> {
        Ok(())
    }
    fn watch_list(&self) -> Result<Value, String> {
        Ok(json!([]))
    }
    fn watch_add(&self, _space: &str, _addr: u32, _len: u32, _kind: u32) -> Result<i64, String> {
        Ok(1)
    }
    fn watch_remove(&self, _id: u32) -> Result<(), String> {
        Ok(())
    }
    fn sprites(&self) -> Result<Value, String> {
        if let Some(ref s) = self.sprite_list {
            Ok(s.clone())
        } else if self.has_sprites {
            Ok(json!({ "sprites": [{ "index": 0, "x": 10, "y": 20, "width": 8, "height": 8, "tile": 5, "palette": 1, "priority": 2, "flip_x": false, "flip_y": false }] }))
        } else {
            Ok(json!({ "sprites": [] }))
        }
    }
    fn palettes(&self) -> Result<Value, String> {
        if self.has_palettes {
            Ok(json!([{ "index": 0, "colors": [[0, 0, 0], [255, 255, 255]] }]))
        } else {
            Ok(json!([]))
        }
    }
    fn audio_channels(&self) -> Result<Value, String> {
        Ok(json!([]))
    }
    fn set_channel_muted(&self, _ch: u32, _muted: bool) -> Result<(), String> {
        Ok(())
    }
    fn dma_channels(&self) -> Result<Value, String> {
        Ok(Value::Array(self.dma_rows.clone()))
    }
    fn vectors(&self) -> Result<Value, String> {
        Ok(Value::Array(self.vector_rows.clone()))
    }
    fn tilemap_entry(&self, _space: &str, _addr: u32) -> Result<Value, String> {
        Ok(json!({ "stride": self.stride, "text": "tile=$012 pal=3" }))
    }
    fn tile_pixels(&self, _space: &str, addr: u32, _bpp: u32) -> Result<Vec<u8>, String> {
        if self.has_tiles && addr < 1024 { Ok(vec![1; 64]) } else { Ok(vec![]) }
    }
    fn tile_sheet(&self) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }
    fn palette_swatch(&self) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }
    fn run_control(&self, _op: u32, _cpu: u32, _arg: i64) -> Result<i64, String> {
        Ok(0)
    }
    fn debug_caps(&self) -> Result<Option<Value>, String> {
        Ok(self.caps_json.clone())
    }
    fn tilemap_layers(&self) -> Result<Option<Value>, String> {
        Ok(self.layers_json.clone())
    }
    fn gfx_view(&self, view: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.gfx_views_data.iter().find(|(id, _)| *id == view).map(|(_, data)| data.clone()))
    }
    fn disassemble_ex(&self, _cpu: u32, _space: Option<&str>, addr: u32, _count: u32, hints: &[String]) -> Result<Value, String> {
        let suffix = hints.first().map(String::as_str).unwrap_or("AUTO");
        Ok(json!([
            { "address": addr, "bytes": [0xA9, 0x42], "mnemonic": "LDA", "operands": format!("#$42 ({suffix})") },
            { "address": addr + 2, "bytes": [0xEA], "mnemonic": "NOP", "operands": "" }
        ]))
    }
    fn trace_status(&self) -> Result<Option<Value>, String> {
        Ok(self.trace_status.clone())
    }
    fn trace_tail(&self, _count: u32, _offset: u32, _processor: Option<u32>) -> Result<Option<Value>, String> {
        Ok(self.trace_tail.clone())
    }
    fn cdl_status(&self, _space: Option<&str>) -> Result<Option<Value>, String> {
        Ok(self.cdl_status.clone())
    }
    fn cdl_slice(&self, _space: &str, _addr: u32, len: u32) -> Result<Option<Vec<u8>>, String> {
        Ok(self.cdl_slice_bytes.as_ref().map(|b| b.iter().copied().take(len as usize).collect()))
    }
    fn counters_slice(&self, _addr: u32, _len: u32) -> Result<Option<Value>, String> {
        Ok(self.counters_slice_json.clone())
    }
    fn hw_events_status(&self) -> Result<Option<Value>, String> {
        Ok(self.hw_events_status.clone())
    }
    fn hw_events_snapshot(&self, _which: u32, _categories: Option<u32>, _limit: Option<u32>) -> Result<Option<Value>, String> {
        Ok(self.hw_events_snapshot.clone())
    }
    fn hw_events_canvas(&self, _which: u32, _categories: Option<u32>, _backdrop: bool) -> Result<Option<Vec<u8>>, String> {
        Ok(self.hw_events_snapshot.as_ref().map(|_| pack_test_rgba(341, 262, [0x10, 0x20, 0x30, 0xFF])))
    }
    fn mmio_registers(&self, group: Option<&str>) -> Result<Option<Value>, String> {
        let Some(mut doc) = self.mmio_json.clone() else { return Ok(None) };
        if let Some(g) = group {
            if let Some(regs) = doc.get_mut("registers").and_then(Value::as_array_mut) {
                regs.retain(|r| r.get("group").and_then(Value::as_str).is_some_and(|rg| rg.eq_ignore_ascii_case(g)));
            }
        }
        Ok(Some(doc))
    }
    fn space_search(&self, _space: &str, _kind: &str, _pattern: &str, _limit: u32) -> Result<Option<Value>, String> {
        Ok(self.search_json.clone())
    }
}

#[test]
fn idle_session_keeps_telemetry_and_cli_and_honest_notice() {
    let mut st = WorkbenchState::default();
    let (doc, atlas) = collect_view(None, &mut st, false, false);
    assert!(atlas.is_none());
    assert_eq!(doc["hasSession"], false);
    assert_eq!(doc["tabs"].as_array().unwrap().len(), 3);
    assert_eq!(doc["tabs"][0]["id"], "telemetry");
    assert_eq!(doc["tabs"][1]["id"], "stack");
    assert_eq!(doc["tabs"][2]["id"], "cli");
    assert!(doc["panelNotice"].as_str().unwrap().contains("No active emulation session"));
}

#[test]
fn format_stack_health_computes_severity_badges_and_ring_rows_in_rust() {
    let (offline, thr, evs) = format_stack_health(None, "", 0, 0, 0);
    assert_eq!(offline["available"], false);
    assert_eq!(offline["health"], "OFFLINE");
    assert!(thr.is_empty() && evs.is_empty());

    let snap = json!({
        "schema": 1,
        "health": "STALLED",
        "pid": 4242,
        "uptime_ms": 125_000,
        "watchdog_age_ms": 180,
        "stall_seq": 2,
        "stalls": [{
            "kind": "phase_stall",
            "thread_name": "qt-gui",
            "os_tid": 1001,
            "phase": "ClosingJoin",
            "duration_ms": 2450,
            "detail": "stuck in join"
        }],
        "ui": { "shown_screen": 17, "prev_screen": 3, "window_flag_names": ["ACTIVE", "DEBUG_OPEN"] },
        "crystal_gate": { "session_id": 1, "owner_name": "session-frame:1", "pending_waiters": 1, "total_frames": 900, "frame_age_ms": 2500, "max_gate_wait_ms": 1.25 },
        "picture_feed": { "swaps": 902, "handed": 900, "shown": 899, "dropped": 1, "repeated": 3, "drawing_name": "qt-render", "builder_phase": "READY" },
        "audio": { "sample_rate": 48000, "queued_frames": 1024, "target_frames": 1536, "device_open": true },
        "threads": [
            { "os_tid": 1001, "name": "qt-gui", "role": "QtGui", "phase": "ClosingJoin", "in_phase_ms": 2450, "os_state": "S", "wchan": "futex_wait_queue", "transitions": 14 },
            { "os_tid": 1002, "name": "session-frame:1", "role": "SessionFrame", "phase": "WaitingSwap", "in_phase_ms": 250, "os_state": "S", "wchan": "futex_wait_queue", "transitions": 88 },
            { "os_tid": 1003, "name": "emusen-pads", "role": "PadReader", "phase": "Running", "in_phase_ms": 4, "os_state": "R", "wchan": "-", "transitions": 99 }
        ],
        "events": [
            { "seq": 10, "delta_us": 500, "os_tid": 1001, "subsystem": "ui", "level": "INFO", "kind": "ui_screen", "arg_a": 17, "arg_b": 3, "msg": "screen_change" },
            { "seq": 11, "delta_us": 2500, "os_tid": 1001, "subsystem": "watchdog", "level": "ERROR", "kind": "stall_detected", "arg_a": 1001, "arg_b": 2450, "msg": "ClosingJoin stall" }
        ]
    });
    let (doc, threads, events) = format_stack_health(Some(&snap), "/Logs/stack-diag-1.json", 0, 0, 0);
    assert_eq!(doc["health"], "STALLED");
    assert_eq!(doc["isStall"], true);
    assert_eq!(doc["dumpBanner"], "Last dump: /Logs/stack-diag-1.json");
    assert_eq!(threads.len(), 3);
    assert_eq!(threads[0]["badge"], "STALL");
    assert_eq!(threads[0]["isStall"], true);
    assert_eq!(threads[1]["badge"], "WAIT");
    assert_eq!(threads[1]["isWait"], true);
    assert_eq!(threads[2]["badge"], "OK");
    assert_eq!(events.len(), 2);
    // Newest-first ordering for Flight Recorder ring display.
    assert_eq!(events[0]["seqText"], "#11");
    assert_eq!(events[0]["isError"], true);
    assert_eq!(events[1]["seqText"], "#10");
    assert_eq!(events[1]["deltaText"], "+500us");
}

#[test]
fn libretro_fallback_marks_ppu_cpu_unexposed_while_keeping_memory_live() {
    let fake = FakeDebug::default();
    let mut st = WorkbenchState { active_tab: "tiles".into(), ..WorkbenchState::default() };
    let (doc, _) = collect_view(Some(&fake), &mut st, true, false);
    assert_eq!(doc["hasSession"], true);
    assert_eq!(doc["panelNotice"], "Not exposed by active core");
    let tabs = doc["tabs"].as_array().unwrap();
    let mem = tabs.iter().find(|t| t["id"] == "memory").unwrap();
    let cpu = tabs.iter().find(|t| t["id"] == "cpu").unwrap();
    assert_eq!(mem["supported"], true);
    assert_eq!(cpu["supported"], false);
    assert_eq!(cpu["reason"], "Not exposed by active core");
    assert!(!doc["memoryRows"].as_array().unwrap().is_empty());
}

#[test]
fn tile_atlas_synthesis_and_probe_produce_exact_byte_address() {
    let fake = FakeDebug {
        has_tiles: true,
        has_sprites: true,
        has_palettes: true,
        stride: 2,
        spaces: vec![json!({ "name": "VRAM", "size": 65536, "writable": true, "side_effects": false })],
        processors: vec![json!({ "index": 0, "name": "CPU", "pc": 0x8000, "writable_registers": false })],
        ..FakeDebug::default()
    };
    let mut st = WorkbenchState { active_tab: "tiles".into(), ..WorkbenchState::default() };
    let (doc, atlas) = collect_view(Some(&fake), &mut st, true, false);
    assert!(atlas.is_some());
    assert!(doc["tileImageUrl"].as_str().unwrap().starts_with("image://debug/"));
    probe_tile_at(Some(&fake), &mut st, 3, 1);
    let probe = st.probe.as_ref().unwrap();
    assert_eq!(probe.space, "VRAM");
    assert_eq!(probe.addr, (16 + 3) * 32);
    assert_eq!(probe.physical_text, "ROM + 0x000260");
    assert!(!probe.details.is_empty());
    assert!(!doc["tilemap"]["cells"].as_array().unwrap().is_empty());
    assert_eq!(doc["palettes"][0]["swatches"].as_array().unwrap().len(), 2);
    assert_eq!(doc["registers"][0]["valueHex"], "0x8000");
    assert_eq!(doc["disasm"][0]["addrHex"], "0x008000");
    assert_eq!(doc["writableRegisters"], false);

    let wram_only = FakeDebug::default();
    let (_, _) = collect_view(Some(&wram_only), &mut st, true, false);
    assert!(st.tile_space.is_empty());
    assert!(st.tilemap_space.is_empty());
    st.tile_space = "CHR".into();
    let (_, _) = collect_view(None, &mut st, false, false);
    assert!(st.tile_space.is_empty());
}

#[test]
fn stack_dma_vector_schemas_and_memory_probe_decode_correctly() {
    let mut ram = vec![0u8; 64];
    ram[0x10] = 0x34;
    ram[0x11] = 0x12;
    ram[0x12] = 0x78;
    ram[0x13] = 0x56;
    let fake = FakeDebug {
        spaces: vec![json!({ "name": "WRAM", "size": 64, "writable": true, "side_effects": false })],
        processors: vec![json!({ "index": 0, "name": "CPU", "code_space": "WRAM", "pc": 0x0010, "writable_registers": false })],
        ram,
        stack_rows: vec![json!({ "source": 0x8010, "target": 0x8200, "kind": 0, "frame": 120 })],
        dma_rows: vec![json!({ "index": 2, "general": true, "hdma": false, "source": 0x7E2000, "destination": 0x2118, "destination_name": "VMDATAL", "size": 0x400 })],
        vector_rows: vec![json!({ "name": "NMI", "address": 0x0010, "width": 2, "mode": "Native" })],
        ..FakeDebug::default()
    };
    let mut st = WorkbenchState { active_tab: "cpu".into(), ..WorkbenchState::default() };
    let cv_cpu = collect_workbench(Some(&fake), &mut st, true, false);
    assert_eq!(cv_cpu.doc["callStack"][0]["sourceHex"], "0x008010");
    assert_eq!(cv_cpu.doc["callStack"][0]["targetHex"], "0x008200");
    assert!(cv_cpu.doc["callStack"][0]["summary"].as_str().unwrap().contains("0x008010 -> 0x008200"));

    st.active_tab = "audio".into();
    let cv_aud = collect_workbench(Some(&fake), &mut st, true, false);
    assert_eq!(cv_aud.doc["dmaChannels"][0]["sourceHex"], "0x7E2000");
    assert_eq!(cv_aud.doc["dmaChannels"][0]["sizeHex"], "0x400");
    assert!(cv_aud.doc["dmaChannels"][0]["summary"].as_str().unwrap().contains("VMDATAL"));
    assert_eq!(cv_aud.doc["vectors"][0]["target"], 0x1234);
    assert!(cv_aud.doc["vectors"][0]["summary"].as_str().unwrap().contains("0x001234"));

    st.active_tab = "memory".into();
    st.memory_addr = 0;
    st.memory_cursor = 0x10;
    let cv_mem = collect_workbench(Some(&fake), &mut st, true, false);
    let probe = st.probe.as_ref().expect("memory probe populated");
    assert_eq!(probe.kind, "memory");
    assert_eq!(probe.addr, 0x10);
    assert!(probe.summary.contains("0x34"));
    assert_eq!(cv_mem.doc["memoryCursor"]["u16le"], "0x1234");
}

fn pack_test_rgba(w: u32, h: u32, fill: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + (w as usize) * (h as usize) * 4);
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    for _ in 0..(w as usize * h as usize) {
        out.extend_from_slice(&fill);
    }
    out
}

#[test]
fn tilemap_layers_render_rgba_and_sprite_atlas_thumbnails() {
    let fake = FakeDebug {
        has_tiles: true,
        has_sprites: true,
        has_palettes: true,
        stride: 2,
        spaces: vec![
            json!({ "name": "VRAM", "size": 65536, "writable": true, "side_effects": false }),
            json!({ "name": "OAM", "size": 544, "writable": true, "side_effects": false }),
        ],
        caps_json: Some(json!({
            "architecture": "2d_tile",
            "tile_spaces": ["VRAM"],
            "tilemap_layers": 2,
            "has_oam_addr": true,
            "gfx_views": [{ "id": "framebuffer", "label": "Display Output", "kind": "image", "space": "VRAM" }],
        })),
        layers_json: Some(json!([
            { "index": 0, "name": "BG1", "space": "VRAM", "base_addr": 0x0000, "cols": 2, "rows": 2, "scroll_x": 4, "scroll_y": 8,
              "entries": [
                { "col": 0, "row": 0, "addr": 0x0000, "tile": 1, "palette": 0 },
                { "col": 1, "row": 0, "addr": 0x0002, "tile": 2, "palette": 1 },
              ] },
            { "index": 1, "name": "BG2", "space": "VRAM", "base_addr": 0x1000, "cols": 2, "rows": 2, "scroll_x": 12, "scroll_y": 0,
              "entries": [
                { "col": 0, "row": 0, "addr": 0x1000, "tile": 9, "palette": 3 },
              ] },
        ])),
        sprite_list: Some(json!({
            "sprites": [{
                "index": 4, "x": 30, "y": 40, "width": 16, "height": 16, "tile": 1, "palette": 0, "priority": 1,
                "oam_addr": 0x0010, "oam_space": "OAM", "tile_addr": 0x0020, "tile_space": "VRAM"
            }]
        })),
        ..FakeDebug::default()
    };
    let mut st = WorkbenchState { active_tab: "tilemaps".into(), ..WorkbenchState::default() };
    let cv0 = collect_workbench(Some(&fake), &mut st, true, false);
    assert_eq!(cv0.doc["tilemapLayers"].as_array().unwrap().len(), 2);
    assert_eq!(cv0.doc["tilemapLayers"][0]["label"], "BG1");
    assert_eq!(cv0.doc["tilemap"]["scrollText"], "(4, 8)");
    assert_eq!(cv0.doc["tilemap"]["cells"][1]["text"], "002 p1");
    let (tm_rgba, tm_w, tm_h) = cv0.tilemap_render.expect("rendered RGBA tilemap");
    assert_eq!((tm_w, tm_h), (16, 16));
    assert_eq!(tm_rgba.len(), 16 * 16 * 4);
    assert!(cv0.doc["tilemapImageUrl"].as_str().unwrap().ends_with("/tilemap_render"));

    st.tilemap_layer = 1;
    let cv1 = collect_workbench(Some(&fake), &mut st, true, false);
    assert_eq!(cv1.doc["tilemap"]["baseHex"], "0x001000");
    assert_eq!(cv1.doc["tilemap"]["scrollText"], "(12, 0)");

    st.active_tab = "sprites".into();
    let cv_sp = collect_workbench(Some(&fake), &mut st, true, false);
    let (_, sp_w, sp_h) = cv_sp.sprite_atlas.expect("synthesized sprite atlas");
    assert_eq!((sp_w, sp_h), (256, 16));
    assert!(cv_sp.doc["sprites"][0]["thumbUrl"].as_str().unwrap().ends_with("/sprite/0"));
    let sprites = cv_sp.doc["sprites"].as_array().unwrap();
    probe_sprite(&mut st, sprites, 0);
    let probe = st.probe.as_ref().unwrap();
    assert_eq!(probe.space, "OAM");
    assert_eq!(probe.addr, 0x0010);
    assert_eq!(probe.alt_space, "VRAM");
    assert_eq!(probe.alt_addr, 0x0020);
}

fn make_vram3d_fake(spaces: Vec<Value>, gfx_views: Vec<Value>, gfx_views_data: Vec<(&'static str, Vec<u8>)>) -> FakeDebug {
    FakeDebug {
        spaces,
        caps_json: Some(json!({
            "architecture": "vram3d",
            "tile_spaces": [],
            "tilemap_layers": 0,
            "has_oam_addr": false,
            "gfx_views": gfx_views,
        })),
        gfx_views_data,
        ..FakeDebug::default()
    }
}

fn tab_supported(cv: &CollectedView, id: &str) -> bool {
    cv.doc["tabs"].as_array().unwrap().iter().find(|t| t["id"] == id).unwrap()["supported"].as_bool().unwrap()
}

#[test]
fn n64_vram3d_caps_exposes_tmem_and_rdp_commands() {
    let rdp_json = serde_json::to_vec(&json!({
        "title": "N64 RDP Pipeline",
        "summary": "2 queued commands",
        "entries": [
            { "index": 0, "addr": 0x001000, "space": "RDRAM", "opcode": "0xE4", "name": "TEX_RECT", "details": "(0,0)->(32,32)" }
        ]
    }))
    .unwrap();
    let fake = make_vram3d_fake(
        vec![
            json!({ "name": "RDRAM", "size": 4194304, "writable": true, "side_effects": false }),
            json!({ "name": "TMEM", "size": 4096, "writable": true, "side_effects": false }),
        ],
        vec![
            json!({ "id": "n64_tmem", "label": "TMEM 4 KB", "kind": "image", "width": 64, "height": 32, "space": "TMEM" }),
            json!({ "id": "n64_rdp", "label": "RDP Commands", "kind": "commands", "space": "RDRAM" }),
        ],
        vec![("n64_tmem", pack_test_rgba(64, 32, [0x11, 0x22, 0x33, 0xFF])), ("n64_rdp", rdp_json)],
    );
    let mut st = WorkbenchState { active_tab: "gfx".into(), ..WorkbenchState::default() };
    let cv = collect_workbench(Some(&fake), &mut st, true, false);
    assert_eq!(cv.doc["architecture"], "vram3d");
    assert!(!tab_supported(&cv, "tiles"));
    assert!(!tab_supported(&cv, "tilemaps"));
    assert!(tab_supported(&cv, "gfx"));
    assert_eq!(cv.doc["selectedGfxView"], "n64_tmem");
    assert_eq!(cv.doc["gfxView"]["isCommands"], false);
    let (_, gw, gh) = cv.gfx_image.unwrap();
    assert_eq!((gw, gh), (64, 32));

    st.selected_gfx_view = "n64_rdp".into();
    let cv_cmd = collect_workbench(Some(&fake), &mut st, true, false);
    assert!(cv_cmd.gfx_image.is_none());
    assert_eq!(cv_cmd.doc["gfxView"]["isCommands"], true);
    assert_eq!(cv_cmd.doc["gfxView"]["entries"][0]["name"], "TEX_RECT");
    probe_gfx_command(&mut st, cv_cmd.doc["gfxView"]["entries"].as_array().unwrap(), 0);
    let probe = st.probe.as_ref().unwrap();
    assert_eq!(probe.space, "RDRAM");
    assert_eq!(probe.addr, 0x001000);
}

#[test]
fn ps1_vram_1024x512_and_gp0_ot_commands_without_2d_tile_tabs() {
    let gp0_json = serde_json::to_vec(&json!({
        "title": "PS1 GP0 Ordering Table",
        "summary": "1 command packet",
        "entries": [
            { "index": 0, "addr": 0x004000, "space": "RAM", "opcode": "0x2C", "name": "POLY_FT4", "details": "texpage=5" }
        ]
    }))
    .unwrap();
    let fake = make_vram3d_fake(
        vec![
            json!({ "name": "RAM", "size": 2097152, "writable": true, "side_effects": false }),
            json!({ "name": "VRAM", "size": 1048576, "writable": true, "side_effects": false }),
        ],
        vec![
            json!({ "id": "ps1_vram", "label": "VRAM 1024×512", "kind": "image", "width": 1024, "height": 512, "space": "VRAM" }),
            json!({ "id": "ps1_gp0_ot", "label": "GP0 Ordering Table", "kind": "commands", "space": "RAM" }),
        ],
        vec![("ps1_vram", pack_test_rgba(1024, 512, [0x40, 0x80, 0xC0, 0xFF])), ("ps1_gp0_ot", gp0_json)],
    );
    let mut st = WorkbenchState { active_tab: "gfx".into(), ..WorkbenchState::default() };
    let cv = collect_workbench(Some(&fake), &mut st, true, false);
    assert!(!tab_supported(&cv, "tiles"));
    assert!(!tab_supported(&cv, "tilemaps"));
    assert!(!tab_supported(&cv, "sprites"));
    let (_, w, h) = cv.gfx_image.unwrap();
    assert_eq!((w, h), (1024, 512));

    st.selected_gfx_view = "ps1_gp0_ot".into();
    let cv_ot = collect_workbench(Some(&fake), &mut st, true, false);
    assert_eq!(cv_ot.doc["gfxView"]["isCommands"], true);
    assert_eq!(cv_ot.doc["gfxView"]["entries"][0]["opcode"], "0x2C");
}

#[test]
fn core_phases_and_counters_parse_strictly_without_spurious_keys() {
    // Non-array objects or entries missing timing fields must be ignored cleanly.
    assert!(parse_core_phases(Some(json!({ "count": 0 }))).is_empty());
    assert!(parse_core_phases(Some(json!([{ "name": "count" }]))).is_empty());
    let phases = parse_core_phases(Some(json!([
        { "name": "CPU", "ms": 5.0, "percent": 25.0, "budget_ms": 20.0 },
        { "name": "PPU", "ms": 2.0, "percent": 10.0, "budget_ms": 20.0 }
    ])));
    assert_eq!(phases.len(), 2);
    assert_eq!(phases[0]["name"], "CPU");
    assert_eq!(phases[0]["percentText"], "5.00 ms · 25.0%");

    let counters = parse_core_counters(Some(json!([
        { "name": "dma_bytes", "label": "DMA Bytes", "unit": "B", "kind": "delta", "value": 512 }
    ])));
    assert_eq!(counters.len(), 1);
    assert_eq!(counters[0]["label"], "DMA Bytes");
    assert_eq!(counters[0]["valueText"], "512 B");
}

#[test]
fn trace_logger_cdl_badges_and_disasm_hints_format_cleanly() {
    let fake = FakeDebug {
        spaces: vec![json!({ "name": "ROM", "size": 65536, "writable": false, "side_effects": false })],
        processors: vec![json!({ "index": 0, "name": "65816", "code_space": "ROM", "pc": 0x0000, "writable_registers": true })],
        caps_json: Some(json!({
            "architecture": "2d_tile",
            "can_trace": true,
            "can_cdl": true,
            "cdl_spaces": ["ROM"],
            "disasm_hints": ["M8", "M16", "X8"],
            "can_hw_events": false
        })),
        trace_status: Some(json!({ "supported": true, "armed": true, "buffered": 2, "total_recorded": 2, "capacity": 4096, "condition": "A==0x42", "stream_path": "" })),
        trace_tail: Some(json!({
            "rows": [
                { "seq": 10, "frame": 42, "scanline": 120, "dot": 64, "pc": 0x8000, "bytes": "A9 42", "mnemonic": "LDA", "operands": "#$42", "regs": "A=0042 X=0000" },
                { "seq": 11, "frame": 42, "scanline": 120, "dot": 72, "pc": 0x8002, "bytes": "EA", "mnemonic": "NOP", "operands": "", "regs": "A=0042 X=0000" }
            ]
        })),
        cdl_status: Some(json!({
            "supported": true,
            "spaces": [{ "space": "ROM", "armed": true, "size": 65536, "code_bytes": 16384, "data_bytes": 8192, "drawn_bytes": 2048, "unreached_bytes": 40960, "sub_entries": 512 }]
        })),
        cdl_slice_bytes: Some(vec![CDL_SUB_ENTRY | CDL_EXEC_OPCODE, CDL_EXEC_OPERAND, CDL_DATA_READ, CDL_DRAWN_PPU]),
        ..FakeDebug::default()
    };
    let mut st = WorkbenchState { active_tab: "cpu".into(), disasm_hint: "M8".into(), ..WorkbenchState::default() };
    let cv_cpu = collect_workbench(Some(&fake), &mut st, true, false);
    assert_eq!(cv_cpu.doc["disasmHintLabel"], "Mode: M8");
    assert!(cv_cpu.doc["disasm"][0]["operands"].as_str().unwrap().contains("M8"));
    assert_eq!(cv_cpu.doc["disasm"][0]["cdlBadge"], "[SUB]");
    assert_eq!(cv_cpu.doc["disasm"][1]["cdlBadge"], "[DATA]");
    assert_eq!(cv_cpu.doc["cdl"]["armed"], true);
    assert!(cv_cpu.doc["cdl"]["coverageText"].as_str().unwrap().contains("37.5%"));

    probe_register_at(&mut st, cv_cpu.doc["registers"].as_array().unwrap(), 0);
    assert_eq!(st.probe.as_ref().unwrap().kind, "register");

    st.active_tab = "trace".into();
    let cv_tr = collect_workbench(Some(&fake), &mut st, true, false);
    assert_eq!(cv_tr.doc["trace"]["armed"], true);
    let rows = cv_tr.doc["trace"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["pc_text"], "0x008000");
    probe_trace_at(&mut st, rows, 1, "ROM");
    assert_eq!(st.probe.as_ref().unwrap().addr, 0x8002);
}

#[test]
fn hw_events_viewer_crosshair_and_rendered_tilemap_query_work() {
    let fake = FakeDebug {
        has_tiles: true,
        spaces: vec![json!({ "name": "VRAM", "size": 65536, "writable": true, "side_effects": false })],
        caps_json: Some(json!({
            "architecture": "2d_tile",
            "tile_spaces": ["VRAM"],
            "tilemap_layers": 1,
            "can_hw_events": true,
            "has_rendered_tilemaps": true,
            "gfx_views": [{ "id": "tilemap:0", "label": "BG1 Rendered", "kind": "image", "space": "VRAM" }]
        })),
        layers_json: Some(json!([
            { "index": 0, "name": "BG1", "space": "VRAM", "base_addr": 0, "cols": 2, "rows": 2, "scroll_x": 0, "scroll_y": 0, "entries": [] }
        ])),
        gfx_views_data: vec![("tilemap:0?scroll=1&sprites=1&grid=0", pack_test_rgba(32, 32, [0x20, 0x40, 0x60, 0xFF]))],
        hw_events_status: Some(json!({
            "supported": true,
            "armed": true,
            "total_scanlines": 262,
            "dots_per_scanline": 341,
            "categories": [
                { "bit": 0, "name": "PPU", "color": "#60A5FA" },
                { "bit": 1, "name": "DMA", "color": "#7EE3C2" }
            ]
        })),
        hw_events_snapshot: Some(json!({
            "which": "current",
            "raster": { "frame": 42, "scanline": 100, "dot": 150, "total_scanlines": 262, "dots_per_scanline": 341 },
            "events": [
                { "category": 0, "category_name": "PPU", "scanline": 40, "dot": 80, "address": 0x2105, "value": 0x09, "pc": 0x8010 },
                { "category": 1, "category_name": "DMA", "scanline": 180, "dot": 220, "address": 0x420B, "value": 0x01, "pc": 0x8044 }
            ]
        })),
        ..FakeDebug::default()
    };
    let mut st = WorkbenchState {
        active_tab: "tilemaps".into(),
        tilemap_rendered_mode: true,
        tilemap_show_scroll: true,
        tilemap_show_sprites: true,
        tilemap_show_grid: false,
        ..WorkbenchState::default()
    };
    let cv_tm = collect_workbench(Some(&fake), &mut st, true, false);
    assert!(cv_tm.doc["tilemapImageUrl"].as_str().unwrap().ends_with("/gfx_tilemap_0"));
    assert_eq!(cv_tm.tilemap_render.unwrap().1, 32);

    st.active_tab = "events".into();
    let cv_ev = collect_workbench(Some(&fake), &mut st, true, false);
    assert!(cv_ev.hw_events_canvas.is_some());
    assert!(cv_ev.doc["hwEventsImageUrl"].as_str().unwrap().ends_with("/hw_events"));
    let evs = cv_ev.doc["hwEvents"]["events"].as_array().unwrap();
    assert_eq!(evs.len(), 2);
    probe_hw_event_near(&mut st, evs, 215, 178);
    assert_eq!(st.hw_events_cursor, (215, 178));
    assert_eq!(st.probe.as_ref().unwrap().addr, 0x420B);
}

#[test]
fn memory_search_heatmap_cdl_overlays_and_mmio_bitfields_work() {
    let fake = FakeDebug {
        spaces: vec![json!({ "name": "WRAM", "size": 512, "writable": true, "side_effects": false })],
        ram: vec![0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x00],
        caps_json: Some(json!({ "architecture": "2d_tile", "has_mmio_schema": true, "can_cdl": true, "cdl_spaces": ["WRAM"] })),
        counters_slice_json: Some(json!({ "reads": [0, 5, 0, 1], "writes": [0, 0, 9, 0], "executes": [3, 0, 0, 0] })),
        cdl_slice_bytes: Some(vec![CDL_EXEC_OPCODE, CDL_DATA_READ, CDL_SUB_ENTRY, CDL_DRAWN_PPU]),
        mmio_json: Some(json!({
            "system": "SNES",
            "groups": ["PPU", "APU"],
            "registers": [
                {
                    "group": "PPU", "address": 0x2100, "addr_text": "$2100", "name": "INIDISP", "label": "Display Control",
                    "bits": 8, "access": "W", "value": 0x0F, "available": true, "unit_id": 0, "unit_name": "PPU", "unit_reg": "inidisp", "writable": true,
                    "fields": [
                        { "name": "ForceBlank", "msb": 7, "lsb": 7, "raw": 0, "text": "Off", "kind": "bool" },
                        { "name": "Brightness", "msb": 3, "lsb": 0, "raw": 15, "text": "15", "kind": "uint" }
                    ]
                },
                {
                    "group": "APU", "address": 0x2140, "addr_text": "$2140", "name": "APUIO0", "label": "Audio Port 0",
                    "bits": 8, "access": "RW", "value": 0x2A, "available": true, "unit_id": 1, "unit_name": "APU", "unit_reg": "io0", "writable": false,
                    "fields": []
                }
            ]
        })),
        ..FakeDebug::default()
    };
    let mut st = WorkbenchState { active_tab: "memory".into(), mem_heatmap_enabled: true, mem_cdl_overlay_enabled: false, ..WorkbenchState::default() };
    let cv_heat = collect_workbench(Some(&fake), &mut st, true, false);
    let bgs = cv_heat.doc["memoryRows"][0]["cell_bgs"].as_array().unwrap();
    assert_ne!(bgs[0], "transparent");
    assert_ne!(bgs[2], "transparent");

    st.mem_heatmap_enabled = false;
    st.mem_cdl_overlay_enabled = true;
    let cv_cdl = collect_workbench(Some(&fake), &mut st, true, false);
    let cdl_bgs = cv_cdl.doc["memoryRows"][0]["cell_bgs"].as_array().unwrap();
    assert_ne!(cdl_bgs[0], "transparent");
    assert_ne!(cdl_bgs[1], "transparent");

    st.active_tab = "units".into();
    st.mmio_group = "PPU".into();
    let cv_mmio = collect_workbench(Some(&fake), &mut st, true, false);
    let regs = cv_mmio.doc["mmio"]["registers"].as_array().unwrap();
    assert_eq!(regs.len(), 1);
    assert_eq!(regs[0]["name"], "INIDISP");
    assert_eq!(regs[0]["fields"].as_array().unwrap().len(), 2);
    probe_mmio_reg(&mut st, regs, 0);
    assert_eq!(st.probe.as_ref().unwrap().kind, "mmio");

    assert_eq!(compute_mmio_field_toggle(&regs[0], 0), Some((0, "inidisp".into(), 0x8F)));
    assert_eq!(compute_mmio_field_toggle(&regs[0], 1), Some((0, "inidisp".into(), 0x00)));
}

#[test]
fn review_fixes_u64_hex_sanitized_paths_audio_default_and_heatmap_space() {
    // 1. 64-bit register hex parsing (e.g. N64 VR4300 addresses) vs 32-bit parse_addr.
    assert_eq!(parse_hex_u64("0xFFFFFFFF80000040"), Some(0xFFFF_FFFF_8000_0040));
    assert_eq!(parse_hex_u64("$FFFFFFFF80000040"), Some(0xFFFF_FFFF_8000_0040));
    assert_eq!(parse_hex_u64("not_hex"), None);
    assert_eq!(parse_addr("0xFFFFFFFF80000040"), None);

    // 2. Audio tool group picks first supported sub-tab ("units") when audio mixer is unavailable.
    let fake_mmio_only = FakeDebug {
        spaces: vec![json!({ "name": "WRAM", "size": 512, "writable": true, "side_effects": false })],
        caps_json: Some(json!({ "architecture": "2d_tile", "has_mmio_schema": true })),
        mmio_json: Some(json!({
            "system": "SNES",
            "groups": ["PPU"],
            "registers": [{
                "group": "PPU", "address": 0x2100, "addr_text": "$2100", "name": "INIDISP", "label": "Display",
                "bits": 8, "access": "W", "value": 0x0F, "available": true, "unit_id": 0, "unit_name": "PPU", "unit_reg": "inidisp", "writable": true,
                "fields": [
                    { "name": "ForceBlank", "msb": 7, "lsb": 7, "raw": 0, "text": "Off", "kind": "bool" },
                    { "name": "Brightness", "msb": 3, "lsb": 0, "raw": 15, "text": "15", "kind": "uint" }
                ]
            }]
        })),
        ..FakeDebug::default()
    };
    let mut st = WorkbenchState { active_tab: "units".into(), mmio_field_cursor: 9, ..WorkbenchState::default() };
    let cv_u = collect_workbench(Some(&fake_mmio_only), &mut st, true, false);
    let audio_group = cv_u.doc["tools"].as_array().unwrap().iter().find(|t| t["id"] == "audio").unwrap();
    assert_eq!(audio_group["default_tab"], "units");
    assert_eq!(cv_u.doc["mmio"]["fieldCursor"], 1);

    // 3. Artifact component sanitization and non-/tmp Galaxia-backed path resolution.
    let clean_sys = sanitize_artifact_component("SG-1000 / Master System", "session");
    assert!(!clean_sys.contains('/') && !clean_sys.contains('\\') && !clean_sys.contains(".."));
    assert_eq!(sanitize_artifact_component("../../etc/passwd", "session"), "etc_passwd");
    assert_eq!(sanitize_artifact_component("...", "fallback"), "fallback");
    let art_path = build_debug_artifact_path("", "SG-1000 / Master System", "../ROM", "cdl");
    let tmp_prefix = std::env::temp_dir().to_string_lossy().into_owned();
    assert!(!art_path.starts_with(&tmp_prefix), "artifact path must not use temp_dir: {art_path}");
    assert!(art_path.ends_with(".cdl") && !art_path.contains(".."));

    // 4. Heat-map ignores counters_slice when reported space differs from selected_space.
    let fake_mismatch = FakeDebug {
        spaces: vec![json!({ "name": "WRAM", "size": 512, "writable": true, "side_effects": false })],
        ram: vec![0x11; 16],
        counters_slice_json: Some(json!({ "space": "VRAM", "reads": [5, 5, 5, 5], "writes": [9, 9, 9, 9], "executes": [3, 3, 3, 3] })),
        ..FakeDebug::default()
    };
    let mut st_m = WorkbenchState { active_tab: "memory".into(), mem_heatmap_enabled: true, ..WorkbenchState::default() };
    let cv_m = collect_workbench(Some(&fake_mismatch), &mut st_m, true, false);
    let bgs_m = cv_m.doc["memoryRows"][0]["cell_bgs"].as_array().unwrap();
    assert!(bgs_m.iter().all(|c| c == "transparent"), "mismatched space counters must not overlay");
}

#[test]
fn stack_health_formatting_updates_inspector_clamps_cursors_and_compacts_deltas() {
    assert_eq!(format_delta_us(850), "+850us");
    assert_eq!(format_delta_us(52_970), "+52.97ms");
    assert_eq!(format_delta_us(250_400), "+250.4ms");
    assert_eq!(format_delta_us(1_250_000), "+1.25s");

    let snap = json!({
        "pid": 1234,
        "uptime_ms": 5000,
        "watchdog_age_ms": 12,
        "stall_seq": 0,
        "health": "HEALTHY",
        "stalls": [],
        "threads": [{ "os_tid": 42, "name": "qt-gui", "role": "QtGui", "phase": "Running", "in_phase_ms": 15, "os_state": "S", "wchan": "ep_poll", "transitions": 9 }],
        "events": [{ "seq": 7, "delta_us": 52_970, "os_tid": 42, "subsystem": "ui", "level": "INFO", "kind": "ui_screen", "msg": "debug_workbench_open", "arg_a": 1, "arg_b": 0 }],
        "crystal_gate": { "session_id": 1, "owner_name": "emu-frame", "total_frames": 10, "frame_age_ms": 8, "pending_waiters": 0, "max_gate_wait_ms": 0.12 },
        "picture_feed": { "swaps": 10, "handed": 10, "shown": 10, "dropped": 0, "repeated": 0, "builder_phase": "READY" },
        "audio": { "sample_rate": 48000, "device_open": true, "queued_frames": 512, "target_frames": 1024 },
        "ui": { "shown_screen": 17, "prev_screen": 0, "window_flag_names": ["ACTIVE"] }
    });
    let mut st = WorkbenchState {
        active_tab: "stack".into(),
        stack_pane: 0,
        stack_thread_cursor: 99,
        stack_event_cursor: 99,
        probe: Some(ObjectProbe { kind: "memory".into(), title: "Stale RAM".into(), ..ObjectProbe::default() }),
        ..WorkbenchState::default()
    };
    let mut doc = serde_json::Map::new();
    insert_stack_health_from(&mut doc, &mut st, Some(&snap));
    assert_eq!(st.stack_thread_cursor, 0);
    assert_eq!(st.stack_event_cursor, 0);
    assert_eq!(st.probe.as_ref().map(|p| p.kind.as_str()), Some("stack_thread"));
    assert!(doc["stackHealth"]["crystalGate"]["line2"].as_str().unwrap().contains("0 wait"));

    st.stack_pane = 1;
    insert_stack_health_from(&mut doc, &mut st, Some(&snap));
    assert_eq!(st.probe.as_ref().map(|p| p.kind.as_str()), Some("stack_event"));
    assert_eq!(doc["stackEvents"][0]["deltaText"].as_str(), Some("+52.97ms"));
}
