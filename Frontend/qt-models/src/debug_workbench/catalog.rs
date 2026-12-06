//! Dynamic tab and tool-group discovery, telemetry parsers, and static QML key/label catalogs.

use super::{space_named, DebugTab, ToolGroup};
use serde_json::{json, Value};

/// Builds dynamic workbench tabs strictly from exposed capabilities and spaces.
#[allow(clippy::too_many_arguments)]
pub fn build_tabs(
    has_session: bool,
    has_tile_sheet: bool,
    has_tile_pixels: bool,
    tilemap_stride: i64,
    max_sprites: i64,
    sprite_count: usize,
    palette_count: usize,
    has_palette_swatch: bool,
    spaces: &[Value],
    processors: &[Value],
    audio_count: usize,
    dma_count: usize,
    vector_count: usize,
    caps: &[String],
    debug_caps: Option<&Value>,
) -> Vec<DebugTab> {
    let mut tabs = vec![
        DebugTab { id: "telemetry".into(), label: "Telemetry".into(), supported: true, reason: None },
        DebugTab { id: "stack".into(), label: "Stack Health".into(), supported: true, reason: None },
    ];
    if !has_session {
        tabs.push(DebugTab { id: "cli".into(), label: "DianaSh CLI".into(), supported: true, reason: None });
        return tabs;
    }
    let unexposed = || Some("Not exposed by active core".to_owned());
    let has_tile_space = space_named(spaces, &["CHR", "VRAM"]).is_some();
    let tiles_ok = if let Some(dc) = debug_caps {
        !dc.get("tile_spaces").and_then(Value::as_array).is_none_or(Vec::is_empty) || has_tile_sheet || has_tile_pixels
    } else {
        has_tile_sheet || has_tile_pixels || (tilemap_stride > 0 && has_tile_space)
    };
    tabs.push(DebugTab { id: "tiles".into(), label: "Tiles".into(), supported: tiles_ok, reason: (!tiles_ok).then(unexposed).flatten() });

    let sprites_ok = if let Some(dc) = debug_caps {
        dc.get("has_oam_addr").and_then(Value::as_bool).unwrap_or(false) || max_sprites > 0 || sprite_count > 0
    } else {
        max_sprites > 0 || sprite_count > 0
    };
    tabs.push(DebugTab { id: "sprites".into(), label: "Sprites".into(), supported: sprites_ok, reason: (!sprites_ok).then(unexposed).flatten() });

    let tilemaps_ok = if let Some(dc) = debug_caps {
        dc.get("tilemap_layers").and_then(Value::as_u64).unwrap_or(0) > 0
    } else {
        tilemap_stride > 0 && space_named(spaces, &["VRAM", "CIRAM", "NAMETABLE"]).is_some()
    };
    tabs.push(DebugTab { id: "tilemaps".into(), label: "Tilemaps".into(), supported: tilemaps_ok, reason: (!tilemaps_ok).then(unexposed).flatten() });

    let palettes_ok = palette_count > 0 || has_palette_swatch;
    tabs.push(DebugTab { id: "palettes".into(), label: "Palettes".into(), supported: palettes_ok, reason: (!palettes_ok).then(unexposed).flatten() });

    let gfx_ok = if let Some(dc) = debug_caps {
        !dc.get("gfx_views").and_then(Value::as_array).is_none_or(Vec::is_empty)
    } else {
        space_named(spaces, &["VRAM", "TMEM", "FRAMEBUFFER", "RDRAM"]).is_some()
    };
    tabs.push(DebugTab { id: "gfx".into(), label: "VRAM / GFX".into(), supported: gfx_ok, reason: (!gfx_ok).then(unexposed).flatten() });

    let cpu_ok = !processors.is_empty();
    tabs.push(DebugTab { id: "cpu".into(), label: "CPU & Regs".into(), supported: cpu_ok, reason: (!cpu_ok).then(unexposed).flatten() });

    let mem_ok = !spaces.is_empty();
    tabs.push(DebugTab { id: "memory".into(), label: "Memory".into(), supported: mem_ok, reason: (!mem_ok).then(unexposed).flatten() });

    let audio_ok = audio_count > 0 || dma_count > 0 || vector_count > 0;
    tabs.push(DebugTab { id: "audio".into(), label: "Audio & DMA".into(), supported: audio_ok, reason: (!audio_ok).then(unexposed).flatten() });

    let bp_ok = !processors.is_empty() && caps.iter().any(|c| c == "breakpoints" || c == "watches");
    tabs.push(DebugTab { id: "breakpoints".into(), label: "BP & Watch".into(), supported: bp_ok, reason: (!bp_ok).then(unexposed).flatten() });

    let trace_ok = debug_caps.and_then(|dc| dc.get("can_trace").and_then(Value::as_bool)).unwrap_or(false)
        || caps.iter().any(|c| c == "trace");
    tabs.push(DebugTab { id: "trace".into(), label: "Trace Logger".into(), supported: trace_ok, reason: (!trace_ok).then(unexposed).flatten() });

    let events_ok = debug_caps.and_then(|dc| dc.get("can_hw_events").and_then(Value::as_bool)).unwrap_or(false)
        || caps.iter().any(|c| c == "hw_events");
    tabs.push(DebugTab { id: "events".into(), label: "Event Viewer".into(), supported: events_ok, reason: (!events_ok).then(unexposed).flatten() });

    let mmio_ok = debug_caps.and_then(|dc| dc.get("has_mmio_schema").and_then(Value::as_bool)).unwrap_or(false)
        || caps.iter().any(|c| c == "mmio" || c == "units");
    tabs.push(DebugTab { id: "units".into(), label: "MMIO / Units".into(), supported: mmio_ok || audio_ok, reason: (!(mmio_ok || audio_ok)).then(unexposed).flatten() });

    tabs.push(DebugTab { id: "cli".into(), label: "DianaSh CLI".into(), supported: true, reason: None });
    tabs
}

/// Groups flat capabilities into the 6 Eclipse 2.0 Left Rail tools with `LT`/`RT` sub-tabs.
pub fn build_tool_groups(has_session: bool, architecture: &str, tabs: &[DebugTab], caps: &[String], has_units: bool) -> Vec<ToolGroup> {
    let find = |id: &str| tabs.iter().find(|t| t.id == id).cloned();
    let sup = |id: &str| find(id).is_some_and(|t| t.supported);
    let mk = |id: &str, label: &str, supported: bool| DebugTab {
        id: id.into(),
        label: label.into(),
        supported,
        reason: (!supported).then(|| "Not exposed by active core".to_owned()),
    };

    let mut groups = vec![
        ToolGroup {
            id: "telemetry".into(),
            section: "HOST & SHELL".into(),
            label: "System & Telemetry".into(),
            short_label: "Telemetry".into(),
            supported: true,
            default_tab: "telemetry".into(),
            sub_tabs: vec![mk("telemetry", "System & Core", true), mk("stack", "Stack Health", true)],
        },
        ToolGroup {
            id: "cli".into(),
            section: "HOST & SHELL".into(),
            label: "DianaSh Console".into(),
            short_label: "DianaSh".into(),
            supported: true,
            default_tab: "cli".into(),
            sub_tabs: vec![mk("cli", "Console REPL", true)],
        },
    ];

    let cpu_ok = has_session && sup("cpu");
    let bp_ok = has_session && sup("breakpoints");
    let prof_ok = has_session && cpu_ok && caps.iter().any(|c| c == "coverage" || c == "call_stack");
    let trace_ok = has_session && sup("trace");
    groups.push(ToolGroup {
        id: "cpu".into(),
        section: "EXECUTION & BUS".into(),
        label: "CPU & Disassembly".into(),
        short_label: "CPU".into(),
        supported: cpu_ok || bp_ok,
        default_tab: "cpu".into(),
        sub_tabs: vec![
            mk("cpu", "Disasm & Regs", cpu_ok),
            mk("breakpoints", "Breakpoints", bp_ok),
            mk("profile", "Coverage & Profile", prof_ok),
            mk("trace", "Trace Logger", trace_ok),
        ],
    });

    let mem_ok = has_session && sup("memory");
    let frz_ok = has_session && mem_ok && caps.iter().any(|c| c == "freezes" || c == "labels");
    groups.push(ToolGroup {
        id: "memory".into(),
        section: "EXECUTION & BUS".into(),
        label: "Memory Hex".into(),
        short_label: "Memory".into(),
        supported: mem_ok,
        default_tab: "memory".into(),
        sub_tabs: vec![
            mk("memory", "Hex & Poke", mem_ok),
            mk("freezes", "Freezes & Labels", frz_ok || mem_ok),
        ],
    });

    let ev_ok = has_session && sup("events");
    let ppu_subs = if architecture == "vram3d" {
        vec![
            mk("gfx", "VRAM / GPU", has_session && sup("gfx")),
            mk("palettes", "Palettes", has_session && sup("palettes")),
            mk("events", "Event Viewer", ev_ok),
        ]
    } else {
        vec![
            mk("tilemaps", "Tilemaps", has_session && sup("tilemaps")),
            mk("tiles", "Tiles", has_session && sup("tiles")),
            mk("sprites", "Sprites", has_session && sup("sprites")),
            mk("palettes", "Palettes", has_session && sup("palettes")),
            mk("gfx", "VRAM / Display", has_session && sup("gfx")),
            mk("events", "Event Viewer", ev_ok),
        ]
    };
    let ppu_ok = ppu_subs.iter().any(|s| s.supported);
    let ppu_default = ppu_subs.iter().find(|s| s.supported).map_or_else(|| ppu_subs[0].id.clone(), |s| s.id.clone());
    groups.push(ToolGroup {
        id: "ppu".into(),
        section: "VIDEO / GPU".into(),
        label: if architecture == "vram3d" { "GPU / VRAM Viewer".into() } else { "PPU / VRAM Viewer".into() },
        short_label: "PPU / GFX".into(),
        supported: ppu_ok,
        default_tab: ppu_default,
        sub_tabs: ppu_subs,
    });

    let aud_ok = has_session && sup("audio");
    let mmio_ok = has_session && caps.iter().any(|c| c == "mmio" || c == "units");
    let audio_any = aud_ok || mmio_ok || (has_session && has_units);
    let audio_subs = vec![
        mk("audio", "Mixer & Scopes", aud_ok),
        mk("dma", "DMA & Vectors", aud_ok),
        mk("units", "HW Units / MMIO", has_session && (has_units || mmio_ok || aud_ok)),
    ];
    let audio_default = audio_subs.iter().find(|s| s.supported).map_or_else(|| audio_subs[0].id.clone(), |s| s.id.clone());
    groups.push(ToolGroup {
        id: "audio".into(),
        section: "AUDIO & IO".into(),
        label: "Audio, DMA & Regs".into(),
        short_label: "Audio & IO".into(),
        supported: audio_any,
        default_tab: audio_default,
        sub_tabs: audio_subs,
    });

    groups
}

/// Strictly parses `TELEMETRY_PHASES` JSON arrays (`[{name, ms, percent, budget_ms}]`).
pub fn parse_core_phases(raw: Option<Value>) -> Vec<Value> {
    let Some(Value::Array(arr)) = raw else { return Vec::new() };
    arr.into_iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let name = obj.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())?;
            let ms = obj.get("ms").and_then(Value::as_f64);
            let pct = obj.get("percent").and_then(Value::as_f64);
            let budget_ms = obj.get("budget_ms").and_then(Value::as_f64).unwrap_or(0.0);
            if ms.is_none() && pct.is_none() {
                return None;
            }
            let ms_val = ms.unwrap_or(0.0);
            let pct_val = pct.unwrap_or_else(|| if budget_ms > 0.0 { (ms_val / budget_ms) * 100.0 } else { 0.0 });
            let percent_text = if ms_val > 0.0 {
                format!("{ms_val:.2} ms · {pct_val:.1}%")
            } else {
                format!("{pct_val:.1}%")
            };
            Some(json!({
                "name": name,
                "ms": ms_val,
                "percent": pct_val,
                "budget_ms": budget_ms,
                "percentText": percent_text,
                "ratio": (pct_val / 100.0).clamp(0.0, 1.0),
            }))
        })
        .collect()
}

/// Strictly parses `TELEMETRY_COUNTERS` JSON arrays (`[{name, label, unit, kind, value}]`).
pub fn parse_core_counters(raw: Option<Value>) -> Vec<Value> {
    let Some(Value::Array(arr)) = raw else { return Vec::new() };
    arr.into_iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let name = obj.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())?;
            let label = obj.get("label").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(name);
            let unit = obj.get("unit").and_then(Value::as_str).map(str::trim).unwrap_or("");
            let value = obj.get("value").and_then(Value::as_i64)?;
            let value_text = if unit.is_empty() { format!("{value}") } else { format!("{value} {unit}") };
            Some(json!({
                "name": name,
                "label": label,
                "unit": unit,
                "value": value,
                "valueText": value_text,
            }))
        })
        .collect()
}

/// Static keys and operation ids used by QML bindings without literal strings.
pub fn keys_json() -> Value {
    json!({
        "telemetry": "telemetry",
        "stack": "stack",
        "tiles": "tiles",
        "sprites": "sprites",
        "tilemaps": "tilemaps",
        "palettes": "palettes",
        "gfx": "gfx",
        "events": "events",
        "ppu": "ppu",
        "cpu": "cpu",
        "trace": "trace",
        "memory": "memory",
        "freezes": "freezes",
        "audio": "audio",
        "dma": "dma",
        "units": "units",
        "breakpoints": "breakpoints",
        "profile": "profile",
        "cli": "cli",
        "memSeek": "memSeek",
        "memPoke": "memPoke",
        "bpAdd": "bpAdd",
        "watchAdd": "watchAdd",
        "disasmSeek": "disasmSeek",
        "freezeVal": "freezeVal",
        "regWrite": "regWrite",
        "traceFilter": "traceFilter",
        "memSearch": "memSearch",
    })
}

/// Static run control operation ids used by QML bindings without literal strings.
pub fn ops_json() -> Value {
    json!({
        "pause": "pause",
        "resume": "resume",
        "step": "step",
        "stepOver": "stepOver",
        "stepOut": "stepOut",
        "stepFrame": "stepFrame",
        "stepScanline": "stepScanline",
        "stepDot": "stepDot"
    })
}

/// Static UI labels owned in Rust so `DebugEclipse.qml` and `DesktopDebug.qml` contain zero literal words.
pub fn labels_json() -> Value {
    let entries = [
        ("title", "System & Core Debug"),
        ("noSessionTitle", "No active emulation session"),
        ("noSessionHint", "Launch any game or open an empty console to inspect live hardware. System telemetry remains live."),
        ("unexposed", "Not exposed by active core"),
        ("inspectorHeading", "Context Inspector"),
        ("inspectorTab", "Inspector"),
        ("watchesTab", "Watches"),
        ("quickCliTab", "Quick CLI"),
        ("noProbe", "Select a tile, tilemap cell, sprite, swatch, instruction, or byte to inspect."),
        ("spaceLabel", "Space"),
        ("addrLabel", "Address"),
        ("physLabel", "Physical"),
        ("jumpMemBtn", "Jump Mem"),
        ("pokeBtn", "Poke"),
        ("freezeBtn", "Freeze"),
        ("watchBtn", "Watch R/W"),
        ("toggleBpBtn", "Toggle BP"),
        ("goPcBtn", "Go to PC"),
        ("seekBtn", "Seek"),
        ("refreshBtn", "Refresh"),
        ("autoRefreshOn", "Live: On"),
        ("autoRefreshOff", "Live: Off"),
        ("fullViewBtn", "Full Workbench"),
        ("dockCloseBtn", "Hide Debug"),
        ("backBtn", "Back"),
        ("pauseBtn", "Pause"),
        ("resumeBtn", "Resume"),
        ("stepBtn", "Step"),
        ("stepOverBtn", "Over"),
        ("stepOutBtn", "Out"),
        ("stepFrameBtn", "+1F"),
        ("stepScanlineBtn", "+1L"),
        ("stepDotBtn", "+1 Dot"),
        ("haltedBadge", "HALTED"),
        ("runningBadge", "RUNNING"),
        ("idleBadge", "IDLE"),
        ("miniScreenLabel", "LIVE FRAME"),
        ("memorySpaceLabel", "Space"),
        ("memoryAddrPlaceholder", "Hex address (e.g. 0000)"),
        ("prevPageBtn", "◀ -256B"),
        ("nextPageBtn", "+256B ▶"),
        ("writePlaceholder", "Hex value"),
        ("writeBtn", "Poke"),
        ("cursorHeading", "Cursor Decode"),
        ("cpuLabel", "CPU"),
        ("regsHeading", "Registers"),
        ("disasmHeading", "Disassembly"),
        ("stackHeading", "Call Stack"),
        ("spritesHeading", "Sprites / OAM"),
        ("palettesHeading", "Palettes"),
        ("tilemapHeading", "Tilemap Canvas"),
        ("gfxHeading", "VRAM / Graphics Output"),
        ("audioHeading", "Audio Mixer"),
        ("scopeHeading", "Live Waveform (AUDIO_PEEK)"),
        ("dmaHeading", "DMA Channels"),
        ("vectorsHeading", "Interrupt Vectors"),
        ("unitsHeading", "Hardware Units"),
        ("bpHeading", "Breakpoints"),
        ("dataBpHeading", "Data Breakpoints"),
        ("watchHeading", "Watches"),
        ("freezesHeading", "Memory Freezes"),
        ("labelsHeading", "Symbol Labels"),
        ("coverageHeading", "Execution Coverage"),
        ("profileHeading", "Exclusive Profiler"),
        ("corePhasesHeading", "Core Frame Phases"),
        ("corePhasesEmpty", "No frame phase timing reported by active core."),
        ("coreCountersHeading", "Core Counters"),
        ("addBpBtn", "+ Code BP"),
        ("addDataBpBtn", "+ Data BP"),
        ("bpPlaceholder", "BP hex address (e.g. 8000)"),
        ("watchSpacePlaceholder", "Space (e.g. WRAM)"),
        ("watchAddrPlaceholder", "Watch hex address"),
        ("addWatchBtn", "+ Watch"),
        ("regNamePlaceholder", "Reg"),
        ("regValPlaceholder", "Hex value"),
        ("setRegBtn", "Set Reg"),
        ("editRegBtn", "Edit Reg"),
        ("cliPlaceholder", "Enter DianaSh command (spaces, regs, mem WRAM 0 32, sysinfo)..."),
        ("cliRunBtn", "Run"),
        ("keyboardBtn", "Keyboard"),
        ("hexPadApply", "Apply"),
        ("hexPadCancel", "Cancel"),
        ("hexPadClear", "Clear"),
        ("hexPadBack", "⌫"),
        ("muteOn", "Muted"),
        ("muteOff", "Active"),
        ("removeBtn", "Remove"),
        ("enableBtn", "Enable"),
        ("disableBtn", "Disable"),
        ("armBtn", "Arm"),
        ("disarmBtn", "Disarm"),
        ("clearBtn", "Clear"),
        ("dismissBtn", "Dismiss"),
        ("tileBppLabel", "BPP"),
        ("paletteBankLabel", "Pal"),
        ("zoomLabel", "Zoom"),
        ("colLabel", "Col"),
        ("rowLabel", "Row"),
        ("noDataLabel", "No entries exposed for this view."),
        ("layersLabel", "Layer"),
        ("gfxViewsLabel", "Hardware View"),
        ("scrollLabel", "Scroll"),
        ("tileJumpBtn", "View Tile Mem"),
        ("noCommandsLabel", "No pipeline commands recorded."),
        ("oamAddrLabel", "OAM Addr"),
        ("tileAddrLabel", "Tile Addr"),
        ("screenPreviewLabel", "Screen Layout (256×240)"),
        ("u8Label", "u8 / i8"),
        ("u16LeLabel", "u16 LE"),
        ("u16BeLabel", "u16 BE"),
        ("u32LeLabel", "u32 LE"),
        ("u32BeLabel", "u32 BE"),
        ("bpGutterMark", "●"),
        ("pcGutterMark", "▶"),
        ("traceHeading", "Instruction Trace Logger"),
        ("traceFilterBtn", "Filter"),
        ("traceFilterPlaceholder", "Condition expression (e.g. A == 0xFF)"),
        ("traceExportBtn", "Export .trace"),
        ("traceStreamOn", "Stream: On"),
        ("traceStreamOff", "Stream: Off"),
        ("traceEmpty", "Arm the trace logger and step or run frames to record executed instructions."),
        ("cdlHeading", "CDL"),
        ("cdlSaveBtn", "Save .cdl"),
        ("cdlLoadBtn", "Load .cdl"),
        ("eventsHeading", "Hardware Event Viewer"),
        ("eventsLastFrame", "Last Frame"),
        ("eventsCurFrame", "Current Frame"),
        ("eventsBackdropOn", "Backdrop: On"),
        ("eventsBackdropOff", "Backdrop: Off"),
        ("eventsEmpty", "Arm Event Viewer and run or step a frame to plot raster hardware writes."),
        ("tilemapRenderedOn", "Rendered: On"),
        ("tilemapRenderedOff", "Rendered: Off"),
        ("tilemapScrollOn", "Scroll: On"),
        ("tilemapScrollOff", "Scroll: Off"),
        ("tilemapSpritesOn", "Sprites: On"),
        ("tilemapSpritesOff", "Sprites: Off"),
        ("tilemapGridOn", "Grid: On"),
        ("tilemapGridOff", "Grid: Off"),
        ("memSearchBtn", "Search"),
        ("memSearchPlaceholder", "Pattern (e.g. A9 ?? 8D or HERO)"),
        ("memSearchClearBtn", "Clear"),
        ("memHeatOn", "Heat: On"),
        ("memHeatOff", "Heat: Off"),
        ("memCdlOn", "CDL: On"),
        ("memCdlOff", "CDL: Off"),
        ("mmioHeading", "Decoded MMIO Bitfield Inspector"),
        ("mmioAllGroups", "ALL"),
        ("mmioRawUnitsHeading", "Raw Hardware Unit Registers"),
        ("stackHeading", "Stack Health & Flight Recorder"),
        ("stackDumpBtn", "Dump Diagnostics"),
        ("stackDumpPadBtn", "Dump Diagnostics (X)"),
        ("stackCrystalHeading", "Crystal Gate"),
        ("stackFeedHeading", "Picture Feed"),
        ("stackAudioUiHeading", "Audio & UI"),
        ("stackThreadsEmpty", "No registered OS threads reported yet."),
        ("stackEventsEmpty", "Flight recorder ring is empty."),
    ];
    let map: serde_json::Map<String, Value> = entries.into_iter().map(|(k, v)| (k.to_owned(), Value::String(v.to_owned()))).collect();
    Value::Object(map)
}
