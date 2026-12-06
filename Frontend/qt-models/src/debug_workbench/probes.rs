//! Interactive object probes populating the Context Inspector from debug workbench selections.

use super::formatters::parse_palette_rgba;
use super::synth::bytes_per_tile_for_bpp;
use super::{DebugSource, ObjectProbe, WorkbenchState, MEMORY_PAGE_BYTES};
use serde_json::Value;

/// Probes the byte at `offset` in the current Memory Hex page and populates `state.probe`.
pub fn probe_memory_at(source: Option<&dyn DebugSource>, state: &mut WorkbenchState, mem_buf: &[u8], offset: usize) {
    let idx = offset.min(MEMORY_PAGE_BYTES.saturating_sub(1));
    state.memory_cursor = idx;
    let addr = state.memory_addr.wrapping_add(idx as u32);
    let b0 = mem_buf.get(idx).copied().unwrap_or(0);
    let b1 = mem_buf.get(idx + 1).copied().unwrap_or(0);
    let b2 = mem_buf.get(idx + 2).copied().unwrap_or(0);
    let b3 = mem_buf.get(idx + 3).copied().unwrap_or(0);
    let ascii = if (0x20..0x7F).contains(&b0) { format!("'{}'", b0 as char) } else { ".".to_owned() };
    let phys = resolve_physical_text(source, addr);
    state.probe = Some(ObjectProbe {
        kind: "memory".into(),
        title: format!("{} 0x{addr:06X}", state.selected_space),
        space: state.selected_space.clone(),
        addr,
        addr_hex: format!("0x{addr:06X}"),
        physical_text: phys,
        byte_len: 1,
        summary: format!("0x{b0:02X} ({b0} / {})  {ascii}", b0 as i8),
        details: vec![
            ("u8 / i8".into(), format!("0x{b0:02X} ({b0} / {})", b0 as i8)),
            ("Binary".into(), format!("{b0:08b}")),
            ("u16 LE / BE".into(), format!("0x{:04X} / 0x{:04X}", u16::from_le_bytes([b0, b1]), u16::from_be_bytes([b0, b1]))),
            ("u32 LE".into(), format!("0x{:08X}", u32::from_le_bytes([b0, b1, b2, b3]))),
            ("u32 BE".into(), format!("0x{:08X}", u32::from_be_bytes([b0, b1, b2, b3]))),
            ("ASCII".into(), ascii),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes a disassembly instruction row and populates `state.probe`.
pub fn probe_disasm_at(source: Option<&dyn DebugSource>, state: &mut WorkbenchState, disasm: &[Value], code_space: &str, idx: usize) {
    state.disasm_cursor = idx;
    let Some(row) = disasm.get(idx) else { return };
    let addr = row.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let bytes = row.get("bytesHex").and_then(Value::as_str).unwrap_or("").to_owned();
    let mnem = row.get("mnemonic").and_then(Value::as_str).unwrap_or("").to_owned();
    let ops = row.get("operands").and_then(Value::as_str).unwrap_or("").to_owned();
    let has_bp = row.get("hasBp").and_then(Value::as_bool).unwrap_or(false);
    let phys = resolve_physical_text(source, addr);
    state.probe = Some(ObjectProbe {
        kind: "disasm".into(),
        title: format!("{mnem} {ops}").trim().to_owned(),
        space: code_space.to_owned(),
        addr,
        addr_hex: format!("0x{addr:06X}"),
        physical_text: phys,
        byte_len: 1,
        summary: format!("0x{addr:06X}  {bytes}"),
        details: vec![
            ("Opcode".into(), bytes),
            ("Instruction".into(), format!("{mnem} {ops}").trim().to_owned()),
            ("Breakpoint".into(), if has_bp { "Armed".into() } else { "None".into() }),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes an audio channel entry and populates `state.probe`.
pub fn probe_audio_at(state: &mut WorkbenchState, channels: &[Value], idx: usize) {
    state.audio_cursor = idx;
    let Some(ch) = channels.get(idx) else { return };
    let num = ch.get("index").and_then(Value::as_u64).unwrap_or(idx as u64);
    let name = ch.get("name").and_then(Value::as_str).unwrap_or("Channel").to_owned();
    let muted = ch.get("muted").and_then(Value::as_bool).unwrap_or(false);
    let mut details = vec![
        ("Channel".into(), format!("#{num}")),
        ("Status".into(), if muted { "Muted".into() } else { "Active".into() }),
    ];
    if let Some(freq) = ch.get("frequency").and_then(Value::as_f64) {
        details.push(("Frequency".into(), format!("{freq:.1} Hz")));
    }
    if let Some(vol) = ch.get("volume").and_then(Value::as_f64) {
        details.push(("Volume".into(), format!("{vol:.0}%")));
    }
    state.probe = Some(ObjectProbe {
        kind: "audio".into(),
        title: name,
        summary: if muted { "Muted".into() } else { "Active".into() },
        details,
        ..ObjectProbe::default()
    });
}

/// Probes a DMA channel row and populates `state.probe`.
pub fn probe_dma_at(state: &mut WorkbenchState, dmas: &[Value], idx: usize, default_space: &str) {
    state.dma_cursor = idx;
    let Some(d) = dmas.get(idx) else { return };
    let ch = d.get("channelIndex").or_else(|| d.get("index")).and_then(Value::as_u64).unwrap_or(idx as u64);
    let src = d.get("source").and_then(Value::as_u64).unwrap_or(0) as u32;
    let dst = d.get("destination").and_then(Value::as_u64).unwrap_or(0) as u32;
    let dst_text = d.get("destText").and_then(Value::as_str).unwrap_or("").to_owned();
    let size = d.get("size").and_then(Value::as_u64).unwrap_or(0) as u32;
    let mode = d.get("modeText").and_then(Value::as_str).unwrap_or("DMA").to_owned();
    state.probe = Some(ObjectProbe {
        kind: "dma".into(),
        title: format!("DMA Channel #{ch}"),
        space: default_space.to_owned(),
        addr: src,
        addr_hex: format!("0x{src:06X}"),
        alt_space: default_space.to_owned(),
        alt_addr: dst,
        alt_addr_hex: format!("0x{dst:06X}"),
        alt_label: "Destination".into(),
        byte_len: size.max(1),
        summary: format!("{mode} · 0x{size:X} bytes"),
        details: vec![
            ("Mode".into(), mode),
            ("Source".into(), format!("0x{src:06X}")),
            ("Destination".into(), dst_text),
            ("Transfer Size".into(), format!("0x{size:X} ({size} B)")),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes an interrupt vector row and populates `state.probe`.
pub fn probe_vector_at(state: &mut WorkbenchState, vectors: &[Value], idx: usize, code_space: &str) {
    state.vector_cursor = idx;
    let Some(v) = vectors.get(idx) else { return };
    let name = v.get("name").and_then(Value::as_str).unwrap_or("VEC").to_owned();
    let addr = v.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let target = v.get("target").and_then(Value::as_u64).unwrap_or(0) as u32;
    let mode = v.get("mode").and_then(Value::as_str).unwrap_or("").to_owned();
    let jump_addr = if target != 0 { target } else { addr };
    state.probe = Some(ObjectProbe {
        kind: "vector".into(),
        title: format!("Vector {name}"),
        space: code_space.to_owned(),
        addr: jump_addr,
        addr_hex: format!("0x{jump_addr:06X}"),
        alt_space: code_space.to_owned(),
        alt_addr: addr,
        alt_addr_hex: format!("0x{addr:04X}"),
        alt_label: "Vector Slot".into(),
        byte_len: 2,
        summary: format!("0x{addr:04X} -> 0x{target:06X}"),
        details: vec![
            ("Vector Slot".into(), format!("0x{addr:04X}")),
            ("Handler PC".into(), format!("0x{target:06X}")),
            ("Mode".into(), if mode.is_empty() { "Native".into() } else { mode }),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes a breakpoint row and populates `state.probe`.
pub fn probe_bp_at(state: &mut WorkbenchState, bps: &[Value], idx: usize, code_space: &str) {
    state.bp_cursor = idx;
    let Some(bp) = bps.get(idx) else { return };
    let id = bp.get("id").and_then(Value::as_u64).unwrap_or(0);
    let addr = bp.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let space = bp.get("space").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(code_space).to_owned();
    let kind = bp.get("kindText").and_then(Value::as_str).unwrap_or("EXEC").to_owned();
    let enabled = bp.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    let cond = bp.get("conditionText").and_then(Value::as_str).unwrap_or("").to_owned();
    let mut details = vec![
        ("Type".into(), kind.clone()),
        ("Status".into(), if enabled { "Enabled".into() } else { "Disabled".into() }),
    ];
    if !cond.is_empty() {
        details.push(("Condition".into(), cond));
    }
    state.probe = Some(ObjectProbe {
        kind: "breakpoint".into(),
        title: format!("Breakpoint #{id}"),
        space,
        addr,
        addr_hex: format!("0x{addr:06X}"),
        byte_len: 1,
        summary: format!("{kind} · 0x{addr:06X}"),
        details,
        ..ObjectProbe::default()
    });
}

/// Probes a watch row and populates `state.probe`.
pub fn probe_watch_at(state: &mut WorkbenchState, watches: &[Value], idx: usize) {
    state.watch_cursor = idx;
    let Some(w) = watches.get(idx) else { return };
    let id = w.get("id").and_then(Value::as_u64).unwrap_or(0);
    let space = w.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
    let addr = w.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let len = w.get("length").and_then(Value::as_u64).unwrap_or(1) as u32;
    state.probe = Some(ObjectProbe {
        kind: "watch".into(),
        title: format!("Watch #{id}"),
        space: space.clone(),
        addr,
        addr_hex: format!("0x{addr:06X}"),
        byte_len: len,
        summary: format!("{space} 0x{addr:06X} ({len}B)"),
        details: vec![
            ("Space".into(), space),
            ("Length".into(), format!("{len} bytes")),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes a hardware unit register row and populates `state.probe`.
pub fn probe_unit_reg(state: &mut WorkbenchState, units: &[Value], idx: usize) {
    state.unit_cursor = idx;
    let Some(u) = units.get(idx) else { return };
    let unit = u.get("unit").and_then(Value::as_str).unwrap_or("HW").to_owned();
    let name = u.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
    let hex = u.get("valueHex").and_then(Value::as_str).unwrap_or("0x00").to_owned();
    let bin = u.get("binText").and_then(Value::as_str).unwrap_or("").to_owned();
    let mut details = vec![("Unit".into(), unit.clone()), ("Value".into(), hex.clone())];
    if !bin.is_empty() {
        details.push(("Bits".into(), bin));
    }
    state.probe = Some(ObjectProbe {
        kind: "unit_reg".into(),
        title: format!("{unit}.{name}"),
        summary: hex,
        details,
        ..ObjectProbe::default()
    });
}

/// Probes a tile in the tile atlas and populates `state.probe` with its space and byte address.
pub fn probe_tile_at(source: Option<&dyn DebugSource>, state: &mut WorkbenchState, col: u32, row: u32) {
    state.tile_cursor = (col, row);
    let bpt = bytes_per_tile_for_bpp(state.tile_bpp);
    let idx = row.saturating_mul(state.tile_cols.max(1)).saturating_add(col);
    let addr = idx.saturating_mul(bpt);
    let space = state.tile_space.clone();
    let phys = resolve_physical_text(source, addr);
    state.probe = Some(ObjectProbe {
        kind: "tile".into(),
        title: format!("Tile #{idx}"),
        space,
        addr,
        addr_hex: format!("0x{addr:06X}"),
        physical_text: phys,
        byte_len: bpt,
        summary: format!("{}bpp · {bpt} bytes · ({col}, {row})", state.tile_bpp),
        preview_tile: Some(addr),
        preview_palette: state.tile_palette,
        details: vec![
            ("Tile Index".into(), format!("#{idx} (0x{idx:03X})")),
            ("Format".into(), format!("{} bpp", state.tile_bpp)),
            ("Size".into(), format!("{bpt} bytes")),
            ("Grid".into(), format!("col {col}, row {row}")),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes a tilemap cell `(col, row)` and populates `state.probe`.
pub fn probe_tilemap_at(source: Option<&dyn DebugSource>, state: &mut WorkbenchState, col: u32, row: u32, stride: u32) {
    state.tilemap_cursor = (col, row);
    let s = stride.max(1);
    let addr = state.tilemap_base.wrapping_add(row.saturating_mul(state.tilemap_cols).saturating_add(col).saturating_mul(s));
    let space = state.tilemap_space.clone();
    let decoded = if space.is_empty() { None } else { source.and_then(|src| src.tilemap_entry(&space, addr).ok()) };
    let text = decoded.as_ref().and_then(|v| v.get("text").and_then(Value::as_str)).unwrap_or("").to_owned();
    let phys = resolve_physical_text(source, addr);
    let mut tile_addr_opt = None;
    let mut pal_idx = state.tile_palette;
    if let Some(src) = source {
        if let Ok(Some(Value::Array(layers))) = src.tilemap_layers() {
            if let Some(layer) = layers.get(state.tilemap_layer) {
                let cols = layer.get("cols").and_then(Value::as_u64).unwrap_or(u64::from(state.tilemap_cols)).max(1) as u32;
                let bpp = layer.get("bpp").and_then(Value::as_u64).map(|b| b as u32).unwrap_or(state.tile_bpp);
                let tbase = layer.get("tile_base").and_then(Value::as_u64).unwrap_or(0) as u32;
                if let Some(e) = layer.get("entries").and_then(Value::as_array).and_then(|a| a.get((row * cols + col) as usize)) {
                    let tile = e.get("tile").and_then(Value::as_u64).unwrap_or(0) as u32;
                    pal_idx = e.get("palette").and_then(Value::as_u64).unwrap_or(0) as usize;
                    tile_addr_opt = Some(tbase.wrapping_add(tile.saturating_mul(bytes_per_tile_for_bpp(bpp))));
                }
            }
        }
    }
    state.probe = Some(ObjectProbe {
        kind: "tilemap".into(),
        title: format!("Map Cell ({col}, {row})"),
        space,
        addr,
        addr_hex: format!("0x{addr:06X}"),
        alt_space: if tile_addr_opt.is_some() { state.tile_space.clone() } else { String::new() },
        alt_addr: tile_addr_opt.unwrap_or(0),
        alt_addr_hex: tile_addr_opt.map(|a| format!("0x{a:06X}")).unwrap_or_default(),
        alt_label: if tile_addr_opt.is_some() { "Tile VRAM".into() } else { String::new() },
        physical_text: phys,
        byte_len: s,
        summary: if text.is_empty() { format!("Stride {s}B · Pal {pal_idx}") } else { text.clone() },
        preview_tile: tile_addr_opt,
        preview_palette: pal_idx,
        details: vec![
            ("Cell".into(), format!("({col}, {row})")),
            ("Stride".into(), format!("{s} bytes")),
            ("Decoded".into(), text),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes sprite `idx` from the last sprite list and populates `state.probe`.
pub fn probe_sprite(state: &mut WorkbenchState, sprites: &[Value], idx: usize) {
    state.sprite_cursor = idx;
    let Some(s) = sprites.get(idx) else { return };
    let index = s.get("index").and_then(Value::as_u64).unwrap_or(idx as u64);
    let x = s.get("x").and_then(Value::as_i64).unwrap_or(0);
    let y = s.get("y").and_then(Value::as_i64).unwrap_or(0);
    let w = s.get("width").and_then(Value::as_i64).unwrap_or(8);
    let h = s.get("height").and_then(Value::as_i64).unwrap_or(8);
    let tile = s.get("tile").and_then(Value::as_u64).unwrap_or(0);
    let pal = s.get("palette").and_then(Value::as_i64).unwrap_or(0);
    let prio = s.get("priority").and_then(Value::as_i64).unwrap_or(0);
    let oam_addr = s.get("oam_addr").and_then(Value::as_u64).map(|v| v as u32).unwrap_or_else(|| (index as u32).saturating_mul(4));
    let oam_space = s.get("oam_space").and_then(Value::as_str).filter(|v| !v.is_empty()).unwrap_or(&state.sprite_space).to_owned();
    let tile_addr_opt = s.get("tile_addr").and_then(Value::as_u64).map(|v| v as u32);
    let tile_space = s.get("tile_space").and_then(Value::as_str).filter(|v| !v.is_empty()).unwrap_or(&state.tile_space).to_owned();
    let (alt_space, alt_addr, alt_addr_hex, alt_label) = match tile_addr_opt {
        Some(a) if !tile_space.is_empty() => (tile_space, a, format!("0x{a:06X}"), "Tile Memory".to_owned()),
        _ => (String::new(), 0, String::new(), String::new()),
    };
    let mut details = vec![
        ("Position".into(), format!("({x}, {y})")),
        ("Size".into(), format!("{w}×{h}")),
        ("Tile".into(), format!("0x{tile:03X}")),
        ("Palette / Prio".into(), format!("Pal {pal} · Prio {prio}")),
        ("OAM Addr".into(), if oam_space.is_empty() { format!("0x{oam_addr:04X}") } else { format!("{oam_space} 0x{oam_addr:04X}") }),
    ];
    if let Some(ta) = tile_addr_opt {
        let label = if alt_space.is_empty() { format!("0x{ta:06X}") } else { format!("{alt_space} 0x{ta:06X}") };
        details.push(("Tile Addr".into(), label));
    }
    state.probe = Some(ObjectProbe {
        kind: "sprite".into(),
        title: format!("Sprite #{index}"),
        space: oam_space,
        addr: oam_addr,
        addr_hex: format!("0x{oam_addr:04X}"),
        alt_space,
        alt_addr,
        alt_addr_hex,
        alt_label,
        physical_text: String::new(),
        byte_len: 4,
        summary: format!("({x}, {y}) · {w}×{h} · Tile 0x{tile:03X} · Pal {pal}"),
        preview_sprite: Some(idx),
        preview_tile: tile_addr_opt,
        preview_palette: pal.max(0) as usize,
        details,
        ..ObjectProbe::default()
    });
}

/// Probes a pipeline command entry (PS1 GP0 / N64 RDP) and populates `state.probe`.
pub fn probe_gfx_command(state: &mut WorkbenchState, entries: &[Value], idx: usize) {
    state.gfx_cmd_cursor = idx;
    let Some(e) = entries.get(idx) else { return };
    let cmd_idx = e.get("index").and_then(Value::as_u64).unwrap_or(idx as u64);
    let addr = e.get("addr").and_then(Value::as_u64).unwrap_or(0) as u32;
    let space = e.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
    let op = e.get("opcode").and_then(Value::as_str).unwrap_or("");
    let name = e.get("name").and_then(Value::as_str).unwrap_or("CMD");
    let details_txt = e.get("details").and_then(Value::as_str).unwrap_or("").to_owned();
    state.probe = Some(ObjectProbe {
        kind: "gfx_cmd".into(),
        title: format!("Cmd #{cmd_idx} · {name}"),
        space,
        addr,
        addr_hex: format!("0x{addr:06X}"),
        byte_len: 4,
        summary: if op.is_empty() { name.to_owned() } else { format!("{op} · {name}") },
        details: vec![
            ("Opcode".into(), op.to_owned()),
            ("Operation".into(), name.to_owned()),
            ("Args".into(), details_txt),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes palette bank `idx` (defaulting to swatch 0) and populates `state.probe`.
pub fn probe_palette(state: &mut WorkbenchState, palettes: &[Value], idx: usize) {
    probe_palette_swatch(state, palettes, idx, 0);
}

/// Probes individual palette swatch `(bank_idx, color_idx)` and populates `state.probe`.
pub fn probe_palette_swatch(state: &mut WorkbenchState, palettes: &[Value], bank_idx: usize, color_idx: usize) {
    state.palette_cursor = bank_idx;
    let Some(p) = palettes.get(bank_idx) else { return };
    let pal_idx = p.get("index").and_then(Value::as_u64).unwrap_or(bank_idx as u64);
    let colors = parse_palette_rgba(p);
    let clamped_ci = if colors.is_empty() { 0 } else { color_idx.min(colors.len() - 1) };
    state.palette_swatch_cursor = clamped_ci;
    let stride = if state.palette_space.eq_ignore_ascii_case("PALETTE") { 1u32 } else { 2u32 };
    let base = (pal_idx as u32).saturating_mul((colors.len() as u32).max(1) * stride);
    let addr = base.saturating_add((clamped_ci as u32).saturating_mul(stride));
    let [r, g, b, _] = colors.get(clamped_ci).copied().unwrap_or([0, 0, 0, 255]);
    let css = format!("#{r:02X}{g:02X}{b:02X}");
    let bgr555 = ((u16::from(b >> 3)) << 10) | ((u16::from(g >> 3)) << 5) | u16::from(r >> 3);
    state.probe = Some(ObjectProbe {
        kind: "palette".into(),
        title: format!("Palette #{pal_idx} · Color #{clamped_ci}"),
        space: state.palette_space.clone(),
        addr,
        addr_hex: format!("0x{addr:04X}"),
        physical_text: String::new(),
        byte_len: stride,
        summary: format!("{css} · RGB({r},{g},{b}) · BGR555 0x{bgr555:04X}"),
        swatch_css: css.clone(),
        details: vec![
            ("Palette Bank".into(), format!("#{pal_idx} ({} colors)", colors.len())),
            ("Color Index".into(), format!("#{clamped_ci}")),
            ("RGB888".into(), format!("{css} ({r}, {g}, {b})")),
            ("Native 15-bit".into(), format!("0x{bgr555:04X}")),
        ],
        ..ObjectProbe::default()
    });
}

fn resolve_physical_text(source: Option<&dyn DebugSource>, addr: u32) -> String {
    let Some(src) = source else { return String::new() };
    let Ok(Some(v)) = src.resolve_physical(addr) else { return String::new() };
    let space = v.get("space").and_then(Value::as_str).unwrap_or("");
    let offset = v.get("offset").and_then(Value::as_u64).unwrap_or(0);
    if space.is_empty() { String::new() } else { format!("{space} + 0x{offset:06X}") }
}

/// Probes a CPU register entry and populates `state.probe`.
pub fn probe_register_at(state: &mut WorkbenchState, regs: &[Value], idx: usize) {
    state.reg_cursor = idx;
    let Some(r) = regs.get(idx) else { return };
    let name = r.get("name").and_then(Value::as_str).unwrap_or("REG").to_owned();
    let val = r.get("value").and_then(Value::as_u64).unwrap_or(0);
    let bits = r.get("bits").and_then(Value::as_u64).unwrap_or(16);
    let hex = r.get("valueHex").and_then(Value::as_str).unwrap_or("0x0").to_owned();
    state.probe = Some(ObjectProbe {
        kind: "register".into(),
        title: format!("Register {name}"),
        summary: format!("{hex} ({val} · {bits}-bit)"),
        details: vec![
            ("Name".into(), name),
            ("Hex".into(), hex),
            ("Decimal".into(), format!("{val}")),
            ("Width".into(), format!("{bits} bits")),
        ],
        ..ObjectProbe::default()
    });
}

/// Probes an instruction trace row and populates `state.probe`.
pub fn probe_trace_at(state: &mut WorkbenchState, rows: &[Value], idx: usize, code_space: &str) {
    state.trace_cursor = idx;
    let Some(r) = rows.get(idx) else { return };
    let seq = r.get("seq").and_then(Value::as_u64).unwrap_or(0);
    let pc = r.get("pc").and_then(Value::as_u64).unwrap_or(0) as u32;
    let pc_text = r.get("pc_text").and_then(Value::as_str).unwrap_or("").to_owned();
    let insn = r.get("insnText").and_then(Value::as_str).unwrap_or("").to_owned();
    let beam = r.get("beamText").and_then(Value::as_str).unwrap_or("--").to_owned();
    let regs = r.get("regs_text").and_then(Value::as_str).unwrap_or("").to_owned();
    let mem = r.get("mem_text").and_then(Value::as_str).unwrap_or("").to_owned();
    let mut details = vec![
        ("Seq".into(), format!("#{seq}")),
        ("Beam".into(), beam),
        ("PC".into(), pc_text.clone()),
        ("Instruction".into(), insn.clone()),
    ];
    if !regs.is_empty() {
        details.push(("Registers".into(), regs));
    }
    if !mem.is_empty() {
        details.push(("Memory".into(), mem));
    }
    state.probe = Some(ObjectProbe {
        kind: "trace".into(),
        title: format!("Trace #{seq} · {insn}"),
        space: code_space.to_owned(),
        addr: pc,
        addr_hex: format!("0x{pc:06X}"),
        byte_len: 1,
        summary: format!("{pc_text}  {insn}"),
        details,
        ..ObjectProbe::default()
    });
}

/// Probes one hardware event row by index and populates `state.probe`.
pub fn probe_hw_event_at(state: &mut WorkbenchState, events: &[Value], idx: usize) {
    state.hw_events_selected_idx = idx;
    let Some(ev) = events.get(idx) else { return };
    let cat_name = ev.get("category_name").and_then(Value::as_str).unwrap_or("EVENT").to_owned();
    let sl = ev.get("scanline").and_then(Value::as_i64).unwrap_or(-1) as i32;
    let dot = ev.get("dot").and_then(Value::as_i64).unwrap_or(-1) as i32;
    if sl >= 0 && dot >= 0 {
        state.hw_events_cursor = (dot, sl);
    }
    let addr = ev.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let val = ev.get("value").and_then(Value::as_u64).unwrap_or(0);
    let pc = ev.get("pc").and_then(Value::as_u64).unwrap_or(0) as u32;
    let ch = ev.get("channel").and_then(Value::as_u64).unwrap_or(255);
    let mut details = vec![
        ("Category".into(), cat_name.clone()),
        ("Raster".into(), format!("Scanline {sl}, Dot {dot}")),
        ("Address".into(), format!("0x{addr:04X}")),
        ("Value".into(), format!("0x{val:02X} ({val})")),
        ("Origin PC".into(), format!("0x{pc:06X}")),
    ];
    if ch < 255 {
        details.push(("Channel".into(), format!("#{ch}")));
    }
    state.probe = Some(ObjectProbe {
        kind: "hw_event".into(),
        title: format!("{cat_name} @ L{sl:03}:{dot:03}"),
        space: state.selected_space.clone(),
        addr,
        addr_hex: format!("0x{addr:04X}"),
        byte_len: 1,
        summary: format!("0x{addr:04X} = 0x{val:02X}  PC 0x{pc:06X}"),
        details,
        ..ObjectProbe::default()
    });
}

/// Moves the Event Viewer crosshair to `(dot, scanline)` and inspects the nearest recorded hardware event.
pub fn probe_hw_event_near(state: &mut WorkbenchState, events: &[Value], dot: i32, scanline: i32) {
    state.hw_events_cursor = (dot.max(0), scanline.max(0));
    let nearest = events
        .iter()
        .enumerate()
        .min_by_key(|(_, ev)| {
            let esl = ev.get("scanline").and_then(Value::as_i64).unwrap_or(0);
            let edot = ev.get("dot").and_then(Value::as_i64).unwrap_or(0);
            let dy = esl - i64::from(scanline);
            let dx = edot - i64::from(dot);
            dx * dx + dy * dy
        })
        .map(|(i, _)| i);
    if let Some(idx) = nearest {
        probe_hw_event_at(state, events, idx);
        state.hw_events_cursor = (dot.max(0), scanline.max(0));
    } else {
        state.probe = Some(ObjectProbe {
            kind: "hw_event".into(),
            title: format!("Beam L{scanline:03}:{dot:03}"),
            summary: "No hardware events recorded near crosshair.".into(),
            details: vec![
                ("Scanline".into(), format!("{scanline}")),
                ("Dot".into(), format!("{dot}")),
            ],
            ..ObjectProbe::default()
        });
    }
}

/// Probes a decoded MMIO register row and populates `state.probe` with its decoded bitfields.
pub fn probe_mmio_reg(state: &mut WorkbenchState, mmio_rows: &[Value], idx: usize) {
    state.mmio_cursor = idx;
    let Some(r) = mmio_rows.get(idx) else { return };
    let title = r.get("title").and_then(Value::as_str).unwrap_or("MMIO").to_owned();
    let hex = r.get("valueHex").and_then(Value::as_str).unwrap_or("--").to_owned();
    let subtitle = r.get("subtitle").and_then(Value::as_str).unwrap_or("").to_owned();
    let addr = r.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
    let mut details = vec![("Value".into(), hex.clone())];
    if !subtitle.is_empty() {
        details.push(("Register".into(), subtitle));
    }
    if let Some(fields) = r.get("fields").and_then(Value::as_array) {
        for f in fields {
            let fname = f.get("name").and_then(Value::as_str).unwrap_or("");
            let ftext = f.get("text").and_then(Value::as_str).unwrap_or("");
            let bits = f.get("bitsText").and_then(Value::as_str).unwrap_or("");
            details.push((format!("{fname} [{bits}]"), ftext.to_owned()));
        }
    }
    state.probe = Some(ObjectProbe {
        kind: "mmio".into(),
        title,
        addr,
        addr_hex: format!("0x{addr:04X}"),
        summary: hex,
        details,
        ..ObjectProbe::default()
    });
}
