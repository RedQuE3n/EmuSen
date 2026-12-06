//! JSON row formatters for memory hex, disassembly, trace, HW events, MMIO, PPU, and CPU tables.

use super::{
    DebugSource, HexRow, CDL_DATA_READ, CDL_DATA_WRITE, CDL_DRAWN_PPU, CDL_EXEC_OPCODE, CDL_EXEC_OPERAND,
    CDL_PCM_AUDIO, CDL_SUB_ENTRY, HW_EVENT_CATEGORIES,
};
use serde_json::{json, Value};

fn cdl_badge_and_color(flags: u8) -> (&'static str, &'static str) {
    if flags & CDL_SUB_ENTRY != 0 {
        ("[SUB]", "#C084FC")
    } else if flags & (CDL_EXEC_OPCODE | CDL_EXEC_OPERAND) != 0 {
        ("[CODE]", "#4ADE80")
    } else if flags & CDL_DRAWN_PPU != 0 {
        ("[DRAWN]", "#F472B6")
    } else if flags & CDL_PCM_AUDIO != 0 {
        ("[PCM]", "#2DD4BF")
    } else if flags & (CDL_DATA_READ | CDL_DATA_WRITE) != 0 {
        ("[DATA]", "#38BDF8")
    } else {
        ("", "")
    }
}

fn cdl_cell_bg(flags: u8) -> &'static str {
    if flags & CDL_SUB_ENTRY != 0 {
        "#48A855F7"
    } else if flags & (CDL_EXEC_OPCODE | CDL_EXEC_OPERAND) != 0 {
        "#3822C55E"
    } else if flags & CDL_DRAWN_PPU != 0 {
        "#38EC4899"
    } else if flags & CDL_PCM_AUDIO != 0 {
        "#3814B8A6"
    } else if flags & (CDL_DATA_READ | CDL_DATA_WRITE) != 0 {
        "#3838BDF8"
    } else {
        "transparent"
    }
}

fn heatmap_cell_bg(counters: &Value, idx: usize) -> &'static str {
    let w_age = counters.get("write_age").and_then(Value::as_array).and_then(|a| a.get(idx)).and_then(Value::as_i64).unwrap_or(-1);
    let r_age = counters.get("read_age").and_then(Value::as_array).and_then(|a| a.get(idx)).and_then(Value::as_i64).unwrap_or(-1);
    let writes = counters.get("writes").and_then(Value::as_array).and_then(|a| a.get(idx)).and_then(Value::as_u64).unwrap_or(0);
    let reads = counters.get("reads").and_then(Value::as_array).and_then(|a| a.get(idx)).and_then(Value::as_u64).unwrap_or(0);
    let execs = counters.get("executes").and_then(Value::as_array).and_then(|a| a.get(idx)).and_then(Value::as_u64).unwrap_or(0);
    if (0..=4).contains(&w_age) {
        "#58EF4444"
    } else if (5..=30).contains(&w_age) {
        "#40F59E0B"
    } else if (0..=4).contains(&r_age) {
        "#4D38BDF8"
    } else if (5..=30).contains(&r_age) {
        "#2F38BDF8"
    } else if writes > 0 {
        "#24F59E0B"
    } else if execs > 0 {
        "#2C22C55E"
    } else if reads > 0 {
        "#1E38BDF8"
    } else {
        "transparent"
    }
}

/// Formats a byte buffer into 16-byte aligned hex rows with pre-computed heat-map and CDL overlay colors.
pub fn format_hex_rows_annotated(
    base: u32,
    data: &[u8],
    valid_len: usize,
    counters_slice: Option<&Value>,
    cdl_slice: Option<&[u8]>,
) -> Vec<HexRow> {
    let mut rows = Vec::new();
    let mut offset = 0usize;
    while offset < data.len() {
        let row_addr = base.wrapping_add(offset as u32);
        let mut bytes = Vec::with_capacity(16);
        let mut hex_cells = Vec::with_capacity(16);
        let mut cell_bgs = Vec::with_capacity(16);
        let mut cell_fgs = Vec::with_capacity(16);
        let mut ascii = String::with_capacity(16);
        for col in 0..16 {
            let idx = offset + col;
            if idx < valid_len && idx < data.len() {
                let b = data[idx];
                bytes.push(Some(b));
                hex_cells.push(format!("{b:02X}"));
                ascii.push(if (0x20..0x7F).contains(&b) { b as char } else { '.' });
                let mut bg = "transparent";
                if let Some(cs) = counters_slice {
                    bg = heatmap_cell_bg(cs, idx);
                }
                if bg == "transparent" {
                    if let Some(cdl) = cdl_slice.and_then(|s| s.get(idx).copied()) {
                        bg = cdl_cell_bg(cdl);
                    }
                }
                cell_bgs.push(bg.to_owned());
                cell_fgs.push(if bg == "transparent" { String::new() } else { "#FFFFFF".to_owned() });
            } else {
                bytes.push(None);
                hex_cells.push("--".to_owned());
                cell_bgs.push("transparent".to_owned());
                cell_fgs.push(String::new());
                ascii.push(' ');
            }
        }
        rows.push(HexRow { addr: row_addr, addr_hex: format!("{row_addr:06X}"), bytes, hex_cells, cell_bgs, cell_fgs, ascii });
        offset += 16;
    }
    rows
}

/// Formats a byte buffer into 16-byte aligned hex rows.
pub fn format_hex_rows(base: u32, data: &[u8], valid_len: usize) -> Vec<HexRow> {
    format_hex_rows_annotated(base, data, valid_len, None, None)
}

pub(super) fn format_disasm_entries(raw: Vec<Value>, pc: Option<u32>, bp_addrs: &[u64], cdl_base: u32, cdl_bytes: Option<&[u8]>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let bytes_hex = item
                .get("bytes")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(Value::as_u64).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            let is_pc = pc.is_some_and(|p| u64::from(p) == addr);
            let has_bp = bp_addrs.contains(&addr);
            let cdl_flags = cdl_bytes
                .and_then(|s| addr.checked_sub(u64::from(cdl_base)).and_then(|off| s.get(off as usize).copied()))
                .unwrap_or(0);
            let (cdl_badge, cdl_color) = cdl_badge_and_color(cdl_flags);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("rowIndex".into(), json!(i));
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("bytesHex".into(), json!(bytes_hex));
                obj.insert("isPc".into(), json!(is_pc));
                obj.insert("hasBp".into(), json!(has_bp));
                obj.insert("cdlBadge".into(), json!(cdl_badge));
                obj.insert("cdlColor".into(), json!(cdl_color));
            }
            item
        })
        .collect()
}

pub(super) fn format_trace_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let seq = item.get("seq").and_then(Value::as_u64).unwrap_or(i as u64);
            let sl = item.get("scanline").and_then(Value::as_i64).unwrap_or(-1);
            let dot = item.get("dot").and_then(Value::as_i64).unwrap_or(-1);
            let cpu = item.get("cpu_name").and_then(Value::as_str).unwrap_or("CPU").to_owned();
            let pc = item.get("pc").and_then(Value::as_u64).unwrap_or(0);
            let pc_text = item
                .get("pc_text")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("0x{pc:06X}"));
            let mnem = item.get("mnemonic").and_then(Value::as_str).unwrap_or("").to_owned();
            let ops = item.get("operands").and_then(Value::as_str).unwrap_or("").to_owned();
            let regs = item.get("regs_text").and_then(Value::as_str).unwrap_or("").to_owned();
            let mem = item.get("mem_text").and_then(Value::as_str).unwrap_or("").to_owned();
            let beam = if sl >= 0 && dot >= 0 { format!("L{sl:03}:{dot:03}") } else if sl >= 0 { format!("L{sl:03}") } else { "--".to_owned() };
            let insn_text = if ops.is_empty() { mnem.clone() } else { format!("{mnem} {ops}") };
            let detail_text = match (regs.is_empty(), mem.is_empty()) {
                (false, false) => format!("{regs}  {mem}"),
                (false, true) => regs.clone(),
                (true, false) => mem.clone(),
                (true, true) => String::new(),
            };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("rowIndex".into(), json!(i));
                obj.insert("pc_text".into(), json!(pc_text));
                obj.insert("seqText".into(), json!(format!("#{seq}")));
                obj.insert("beamText".into(), json!(beam));
                obj.insert("insnText".into(), json!(insn_text));
                obj.insert("detailText".into(), json!(detail_text));
                obj.insert("summary".into(), json!(format!("{pc_text}  {insn_text}  {detail_text}")));
                obj.insert("cpuTag".into(), json!(cpu));
            }
            item
        })
        .collect()
}

fn hw_event_color(cat: u32) -> &'static str {
    HW_EVENT_CATEGORIES.iter().find(|(b, _, _)| *b == cat).map_or("#F59E0B", |(_, _, c)| *c)
}

pub(super) fn format_hw_event_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let cat = item.get("category").and_then(Value::as_u64).unwrap_or(0) as u32;
            let cat_name = item.get("category_name").and_then(Value::as_str).unwrap_or("EVT").to_owned();
            let sl = item.get("scanline").and_then(Value::as_i64).unwrap_or(-1);
            let dot = item.get("dot").and_then(Value::as_i64).unwrap_or(-1);
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let val = item.get("value").and_then(Value::as_u64).unwrap_or(0);
            let pc = item.get("pc").and_then(Value::as_u64).unwrap_or(0);
            let pos = if sl >= 0 && dot >= 0 { format!("L{sl:03}:{dot:03}") } else { "--".to_owned() };
            let color = hw_event_color(cat);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("rowIndex".into(), json!(i));
                obj.insert("posText".into(), json!(pos));
                obj.insert("addrHex".into(), json!(format!("0x{addr:04X}")));
                obj.insert("valueHex".into(), json!(format!("0x{val:02X}")));
                obj.insert("pcHex".into(), json!(format!("0x{pc:06X}")));
                obj.insert("catColor".into(), json!(color));
                obj.insert("summary".into(), json!(format!("{pos}  {cat_name}  0x{addr:04X} = 0x{val:02X}  @0x{pc:06X}")));
            }
            item
        })
        .collect()
}

fn format_mem_search_entries(raw: Vec<Value>, space: &str) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let preview = item
                .get("preview")
                .or_else(|| item.get("context"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let addr_hex = format!("{addr:06X}");
            if let Some(obj) = item.as_object_mut() {
                obj.insert("rowIndex".into(), json!(i));
                obj.insert("space".into(), json!(space));
                obj.insert("addrHex".into(), json!(addr_hex));
                obj.insert("addrLabel".into(), json!(format!("0x{addr:06X}")));
                obj.insert("summary".into(), json!(format!("0x{addr:06X}  {preview}")));
            }
            item
        })
        .collect()
}

/// Formats decoded MMIO registers and their bitfields for zero-logic QML rendering and 1-button toggles.
pub fn format_mmio_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let group = item.get("group").and_then(Value::as_str).unwrap_or("HW").to_owned();
            let addr_text = item.get("addr_text").and_then(Value::as_str).unwrap_or("").to_owned();
            let name = item.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let label = item.get("label").and_then(Value::as_str).unwrap_or("").to_owned();
            let bits = item.get("bits").and_then(Value::as_u64).unwrap_or(8).clamp(4, 64) as usize;
            let val = item.get("value").and_then(Value::as_u64).unwrap_or(0);
            let avail = item.get("available").and_then(Value::as_bool).unwrap_or(false);
            let writable = item.get("writable").and_then(Value::as_bool).unwrap_or(false);
            let access = item.get("access").and_then(Value::as_str).unwrap_or("R").to_owned();
            let width = bits.div_ceil(4);
            let val_hex = if avail { format!("0x{val:0width$X}") } else { "--".to_owned() };
            let fields_fmt: Vec<Value> = item
                .get("fields")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .enumerate()
                        .map(|(fi, f)| {
                            let fname = f.get("name").and_then(Value::as_str).unwrap_or("");
                            let msb = f.get("msb").and_then(Value::as_u64).unwrap_or(0) as u8;
                            let lsb = f.get("lsb").and_then(Value::as_u64).unwrap_or(0) as u8;
                            let raw_f = f.get("raw").and_then(Value::as_u64).unwrap_or(0);
                            let ftext = f.get("text").and_then(Value::as_str).unwrap_or("");
                            let fkind = f.get("kind").and_then(Value::as_str).unwrap_or("");
                            let bits_text = if msb == lsb { format!("b{lsb}") } else { format!("b{msb}..{lsb}") };
                            let is_bool = fkind == "bool" || msb == lsb;
                            let active = raw_f != 0;
                            let chip_text = format!("{fname} [{bits_text}]: {ftext}");
                            json!({
                                "fieldIndex": fi,
                                "name": fname,
                                "msb": msb,
                                "lsb": lsb,
                                "raw": raw_f,
                                "text": ftext,
                                "kind": fkind,
                                "bitsText": bits_text,
                                "isBool": is_bool,
                                "active": active,
                                "canToggle": writable && avail,
                                "chipText": chip_text,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let title = if addr_text.is_empty() { format!("[{group}] {name}") } else { format!("[{group}] {addr_text} {name}") };
            let subtitle = if label.is_empty() { access.clone() } else { format!("{label} · {access}") };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("rowIndex".into(), json!(i));
                obj.insert("valueHex".into(), json!(val_hex));
                obj.insert("title".into(), json!(title));
                obj.insert("subtitle".into(), json!(subtitle));
                obj.insert("summary".into(), json!(format!("{title}  {val_hex}")));
                obj.insert("fields".into(), Value::Array(fields_fmt));
            }
            item
        })
        .collect()
}

/// Computes `(unit_id, unit_reg_name, new_value)` when toggling bitfield `field_idx` on a writable MMIO register.
pub fn compute_mmio_field_toggle(reg: &Value, field_idx: usize) -> Option<(u32, String, u64)> {
    if !reg.get("writable").and_then(Value::as_bool).unwrap_or(false) {
        return None;
    }
    let unit_id = reg.get("unit_id").and_then(Value::as_u64)? as u32;
    let unit_reg = reg.get("unit_reg").and_then(Value::as_str)?.to_owned();
    let cur_val = reg.get("value").and_then(Value::as_u64).unwrap_or(0);
    let field = reg.get("fields").and_then(Value::as_array)?.get(field_idx)?;
    let msb = field.get("msb").and_then(Value::as_u64)? as u32;
    let lsb = field.get("lsb").and_then(Value::as_u64)? as u32;
    if msb < lsb || msb >= 64 {
        return None;
    }
    let width = (msb - lsb + 1).min(63);
    let field_mask = ((1u64 << width) - 1) << lsb;
    let cur_field = (cur_val & field_mask) >> lsb;
    let next_field = if width == 1 { cur_field ^ 1 } else { (cur_field + 1) & ((1u64 << width) - 1) };
    let next_val = (cur_val & !field_mask) | ((next_field << lsb) & field_mask);
    Some((unit_id, unit_reg, next_val))
}

pub(super) fn format_register_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let val = item.get("value").and_then(Value::as_u64).unwrap_or(0);
            let bits = item.get("bits").and_then(Value::as_u64).unwrap_or(16).clamp(4, 64) as usize;
            let width = bits.div_ceil(4);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("valueHex".into(), json!(format!("0x{val:0width$X}")));
            }
            item
        })
        .collect()
}

pub(super) fn format_sprite_entries(raw: Vec<Value>, serial: u64, has_atlas: bool) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let idx = item.get("index").and_then(Value::as_u64).unwrap_or(i as u64);
            let x = item.get("x").and_then(Value::as_i64).unwrap_or(0);
            let y = item.get("y").and_then(Value::as_i64).unwrap_or(0);
            let w = item.get("width").and_then(Value::as_i64).unwrap_or(8);
            let h = item.get("height").and_then(Value::as_i64).unwrap_or(8);
            let tile = item.get("tile").and_then(Value::as_u64).unwrap_or(0);
            let pal = item.get("palette").and_then(Value::as_i64).unwrap_or(0);
            let oam_addr = item.get("oam_addr").and_then(Value::as_u64);
            let oam_space = item.get("oam_space").and_then(Value::as_str).unwrap_or("").to_owned();
            let tile_addr = item.get("tile_addr").and_then(Value::as_u64);
            let tile_space = item.get("tile_space").and_then(Value::as_str).unwrap_or("").to_owned();
            let oam_text = oam_addr.map(|a| if oam_space.is_empty() { format!("OAM 0x{a:04X}") } else { format!("{oam_space} 0x{a:04X}") }).unwrap_or_default();
            let tile_text = tile_addr.map(|a| if tile_space.is_empty() { format!("Tile 0x{a:04X}") } else { format!("{tile_space} 0x{a:04X}") }).unwrap_or_default();
            let addr_summary = match (oam_text.is_empty(), tile_text.is_empty()) {
                (false, false) => format!("{oam_text} · {tile_text}"),
                (false, true) => oam_text.clone(),
                (true, false) => tile_text.clone(),
                (true, true) => String::new(),
            };
            let visible_on_screen = x > -w && x < 256 && y > -h && y < 240;
            let thumb_url = if has_atlas { format!("image://debug/{serial}/sprite/{i}") } else { String::new() };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("listIndex".into(), json!(i));
                obj.insert("indexText".into(), json!(format!("#{idx:03}")));
                obj.insert("coordsText".into(), json!(format!("({x}, {y})  {w}×{h}")));
                obj.insert("tileHex".into(), json!(format!("0x{tile:03X} · P{pal}")));
                obj.insert("oamAddrText".into(), json!(oam_text));
                obj.insert("tileAddrText".into(), json!(tile_text));
                obj.insert("addrSummary".into(), json!(addr_summary));
                obj.insert("onScreen".into(), json!(visible_on_screen));
                obj.insert("thumbUrl".into(), json!(thumb_url));
                obj.insert("summary".into(), json!(format!("#{idx:03}  ({x},{y}) {w}×{h}  0x{tile:03X}")));
            }
            item
        })
        .collect()
}

pub(super) fn parse_palette_rgba(palette: &Value) -> Vec<[u8; 4]> {
    palette
        .get("colors")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|c| {
                    let ch = c.as_array();
                    let r = ch.and_then(|a| a.first()).and_then(Value::as_u64).unwrap_or(0) as u8;
                    let g = ch.and_then(|a| a.get(1)).and_then(Value::as_u64).unwrap_or(0) as u8;
                    let b = ch.and_then(|a| a.get(2)).and_then(Value::as_u64).unwrap_or(0) as u8;
                    [r, g, b, 255]
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn format_palette_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let idx = item.get("index").and_then(Value::as_u64).unwrap_or(i as u64);
            let swatches: Vec<Value> = parse_palette_rgba(&item)
                .into_iter()
                .enumerate()
                .map(|(ci, [r, g, b, _])| {
                    let css = format!("#{r:02X}{g:02X}{b:02X}");
                    let bgr555 = ((u16::from(b >> 3)) << 10) | ((u16::from(g >> 3)) << 5) | u16::from(r >> 3);
                    json!({ "index": ci, "bank": i, "css": css, "hexText": css, "bgr555": format!("0x{bgr555:04X}") })
                })
                .collect();
            let count = swatches.len();
            if let Some(obj) = item.as_object_mut() {
                obj.insert("bankIndex".into(), json!(i));
                obj.insert("title".into(), json!(format!("Palette #{idx}")));
                obj.insert("countText".into(), json!(format!("{count} colors")));
                obj.insert("swatches".into(), Value::Array(swatches));
            }
            item
        })
        .collect()
}

pub(super) fn format_bp_entries(raw: Vec<Value>, is_data: bool) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let id = item.get("id").and_then(Value::as_u64).unwrap_or(0);
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let end = item.get("end").and_then(Value::as_u64).unwrap_or(addr);
            let space = item.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
            let kind = item.get("kind").and_then(Value::as_str).unwrap_or(if is_data { "WRITE" } else { "EXEC" }).to_owned();
            let condition = item.get("condition").and_then(Value::as_str).unwrap_or("").to_owned();
            let log_expr = item.get("log").and_then(Value::as_str).unwrap_or("").to_owned();
            let enabled = item.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            let tag = if enabled { "ON" } else { "OFF" };
            let range = if end > addr { format!("0x{addr:06X}-0x{end:06X}") } else { format!("0x{addr:06X}") };
            let mut summary = if is_data && !space.is_empty() {
                format!("DBP #{id}  {kind} {space} {range}  [{tag}]")
            } else {
                format!("BP #{id}  {range}  [{tag}]")
            };
            if !condition.is_empty() {
                summary.push_str(&format!("  if {condition}"));
            } else if !log_expr.is_empty() {
                summary.push_str(&format!("  log {log_expr}"));
            }
            if let Some(obj) = item.as_object_mut() {
                obj.insert("isData".into(), json!(is_data));
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("rangeHex".into(), json!(range));
                obj.insert("kindText".into(), json!(kind));
                obj.insert("conditionText".into(), json!(condition));
                obj.insert("logText".into(), json!(log_expr));
                obj.insert("tag".into(), json!(tag));
                obj.insert("summary".into(), json!(summary));
            }
            item
        })
        .collect()
}

pub(super) fn format_watch_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let space = item.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let len = item.get("length").and_then(Value::as_u64).unwrap_or(1);
            let kind = item.get("kind").and_then(Value::as_str).unwrap_or("W").to_owned();
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("summary".into(), json!(format!("{space} 0x{addr:06X} ({len}B · {kind})")));
            }
            item
        })
        .collect()
}

/// Formats `crystal` call_stack rows (`source`/`target`/`kind`/`frame`) with legacy fallback.
pub fn format_stack_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let source = item.get("source").and_then(Value::as_u64);
            let target = item.get("target").and_then(Value::as_u64);
            let legacy_addr = item.get("address").and_then(Value::as_u64);
            let name = item.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let frame = item.get("frame").and_then(Value::as_i64);
            let kind_num = item.get("kind").and_then(Value::as_i64).unwrap_or(0);
            let kind_label = match kind_num {
                0 => "CALL",
                1 => "NMI",
                2 => "IRQ",
                3 => "BRK",
                4 => "COP",
                _ => "FRAME",
            };
            let (addr, summary) = match (source, target) {
                (Some(src), Some(tgt)) => {
                    let frame_sfx = frame.map(|f| format!("  F#{f}")).unwrap_or_default();
                    let s = format!("#{i}  {kind_label}  0x{src:06X} -> 0x{tgt:06X}{frame_sfx}");
                    (if tgt != 0 { tgt } else { src }, s)
                }
                _ => {
                    let a = legacy_addr.or(target).or(source).unwrap_or(0);
                    let s = if name.is_empty() { format!("#{i}  0x{a:06X}") } else { format!("#{i}  0x{a:06X}  {name}") };
                    (a, s)
                }
            };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addr".into(), json!(addr));
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                if let Some(src) = source {
                    obj.insert("sourceHex".into(), json!(format!("0x{src:06X}")));
                }
                if let Some(tgt) = target {
                    obj.insert("targetHex".into(), json!(format!("0x{tgt:06X}")));
                }
                obj.insert("kindLabel".into(), json!(kind_label));
                obj.insert("summary".into(), json!(summary));
            }
            item
        })
        .collect()
}

/// Formats `crystal` DMA rows (`index`/`destination`/`destination_name`/`source`/`size`/`hdma`).
pub fn format_dma_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let ch = item.get("index").or_else(|| item.get("channel")).and_then(Value::as_u64).unwrap_or(i as u64);
            let src = item.get("source").and_then(Value::as_u64).unwrap_or(0);
            let dst = item.get("destination").or_else(|| item.get("dest")).and_then(Value::as_u64).unwrap_or(0);
            let dst_name = item.get("destination_name").and_then(Value::as_str).unwrap_or("").to_owned();
            let size = item.get("size").or_else(|| item.get("count")).and_then(Value::as_u64).unwrap_or(0);
            let hdma = item.get("hdma").and_then(Value::as_bool).unwrap_or(false);
            let general = item.get("general").and_then(Value::as_bool).unwrap_or(false);
            let mode = if hdma { "HDMA" } else if general { "DMA" } else { "IDLE" };
            let dst_text = if dst_name.is_empty() { format!("0x{dst:06X}") } else { format!("{dst_name} (0x{dst:04X})") };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("channelIndex".into(), json!(ch));
                obj.insert("sourceHex".into(), json!(format!("0x{src:06X}")));
                obj.insert("destHex".into(), json!(format!("0x{dst:06X}")));
                obj.insert("destText".into(), json!(dst_text));
                obj.insert("sizeHex".into(), json!(format!("0x{size:X}")));
                obj.insert("modeText".into(), json!(mode));
                obj.insert("summary".into(), json!(format!("CH{ch} [{mode}]  0x{src:06X} -> {dst_text} (0x{size:X})")));
            }
            item
        })
        .collect()
}

/// Formats interrupt vector rows and resolves missing target words from bus memory when readable.
pub fn format_vector_entries(raw: Vec<Value>, src: Option<&dyn DebugSource>, code_space: Option<&str>, big_endian: bool) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let name = item.get("name").and_then(Value::as_str).unwrap_or("VEC").to_owned();
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0) as u32;
            let width = item.get("width").and_then(Value::as_u64).unwrap_or(2).clamp(1, 4) as usize;
            let mode = item.get("mode").and_then(Value::as_str).unwrap_or("").to_owned();
            let resolved_target = item.get("target").and_then(Value::as_u64).or_else(|| {
                let (source, space) = (src?, code_space?);
                let mut buf = [0u8; 4];
                source.space_read(space, addr, &mut buf[..width]).ok()?;
                let val = match (width, big_endian) {
                    (1, _) => u64::from(buf[0]),
                    (2, false) => u64::from(u16::from_le_bytes([buf[0], buf[1]])),
                    (2, true) => u64::from(u16::from_be_bytes([buf[0], buf[1]])),
                    (3, false) => u64::from(buf[0]) | (u64::from(buf[1]) << 8) | (u64::from(buf[2]) << 16),
                    (3, true) => (u64::from(buf[0]) << 16) | (u64::from(buf[1]) << 8) | u64::from(buf[2]),
                    (4, false) => u64::from(u32::from_le_bytes(buf)),
                    (4, true) => u64::from(u32::from_be_bytes(buf)),
                    _ => return None,
                };
                Some(val)
            });
            let mode_sfx = if mode.is_empty() { String::new() } else { format!(" [{mode}]") };
            let (target_val, target_hex, summary) = match resolved_target {
                Some(t) => (t, format!("0x{t:06X}"), format!("{name}  0x{addr:04X} -> 0x{t:06X}{mode_sfx}")),
                None => (0, String::new(), format!("{name}  0x{addr:04X}{mode_sfx}")),
            };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:04X}")));
                obj.insert("target".into(), json!(target_val));
                obj.insert("targetHex".into(), json!(target_hex));
                obj.insert("summary".into(), json!(summary));
            }
            item
        })
        .collect()
}

pub(super) fn format_freeze_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let id = item.get("id").and_then(Value::as_u64).unwrap_or(0);
            let space = item.get("space").and_then(Value::as_str).unwrap_or("").to_owned();
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let val = item.get("value").and_then(Value::as_u64).unwrap_or(0);
            let width = item.get("width").and_then(Value::as_u64).unwrap_or(1);
            let blocked = item.get("blocked").and_then(Value::as_u64).unwrap_or(0);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("valueHex".into(), json!(format!("0x{val:02X}")));
                obj.insert("summary".into(), json!(format!("#{id}  {space} 0x{addr:06X} = 0x{val:02X} ({width}B · {blocked} hits)")));
            }
            item
        })
        .collect()
}

pub(super) fn format_label_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let name = item.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let comment = item.get("comment").and_then(Value::as_str).unwrap_or("").to_owned();
            let summary = if comment.is_empty() { format!("0x{addr:06X}  {name}") } else { format!("0x{addr:06X}  {name}  ; {comment}") };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("summary".into(), json!(summary));
            }
            item
        })
        .collect()
}

pub(super) fn format_profile_entries(raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .enumerate()
        .map(|(i, mut item)| {
            let addr = item.get("address").and_then(Value::as_u64).unwrap_or(0);
            let inst = item.get("instructions").and_then(Value::as_i64).unwrap_or(0);
            let calls = item.get("calls").and_then(Value::as_i64).unwrap_or(0);
            let pct = item.get("percent").and_then(Value::as_f64).unwrap_or(0.0);
            if let Some(obj) = item.as_object_mut() {
                obj.insert("rank".into(), json!(i + 1));
                obj.insert("addrHex".into(), json!(format!("0x{addr:06X}")));
                obj.insert("percentText".into(), json!(format!("{pct:.1}%")));
                obj.insert("summary".into(), json!(format!("#{:02}  0x{addr:06X}  {pct:5.1}%  ({inst} ins · {calls} calls)", i + 1)));
            }
            item
        })
        .collect()
}

pub(super) fn format_unit_reg_entries(unit_name: &str, raw: Vec<Value>) -> Vec<Value> {
    raw.into_iter()
        .map(|mut item| {
            let name = item.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let val = item.get("value").and_then(Value::as_u64).unwrap_or(0);
            let bits = item.get("bits").and_then(Value::as_u64).unwrap_or(8).clamp(4, 64) as usize;
            let width = bits.div_ceil(4);
            let hex = format!("0x{val:0width$X}");
            let bin = if bits <= 16 { format!("{val:0bits$b}") } else { String::new() };
            if let Some(obj) = item.as_object_mut() {
                obj.insert("unit".into(), json!(unit_name));
                obj.insert("valueHex".into(), json!(hex));
                obj.insert("binText".into(), json!(bin));
                obj.insert("summary".into(), json!(format!("{unit_name}.{name}  {hex}")));
            }
            item
        })
        .collect()
}

/// Formats `space_search` match rows for `memSearchRowsJson` and `viewJson`.
pub fn format_search_matches(raw: Vec<Value>, space: &str) -> Vec<Value> {
    format_mem_search_entries(raw, space)
}
