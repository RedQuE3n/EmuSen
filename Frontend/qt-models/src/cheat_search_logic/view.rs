use super::CheatSearchState;
use crate::words::{counted, grouped};
use serde_json::{json, Value};

impl CheatSearchState {
    /// Plain-data view model for `CheatSearchEclipse.qml`. Zero words live in QML.
    pub fn to_json(&self) -> Value {
        let space_info = self.spaces.iter().find(|s| s.name == self.space);
        let space_label = space_info
            .map(|s| format!("{} · {} ({})", s.name, s.size_label(), s.kind_label()))
            .unwrap_or_else(|| if self.space.is_empty() { "No Space".to_string() } else { self.space.clone() });
        let rom_space = self.spaces.iter().find(|s| !s.writable && !s.side_effects).map(|s| s.name.clone()).unwrap_or_default();
        let active_ops = build_op_chips(self);
        let has_selected = self.selected_addr.is_some();
        let selected_frozen = self.selected_addr.as_ref().is_some_and(|a| self.freezes.iter().any(|f| &f.addr_hex == a));
        let hits_badge = if self.has_search {
            format!("{} {}", grouped(self.hit_count), if self.hit_count == 1 { "hit" } else { "hits" })
        } else {
            "Ready".to_string()
        };
        let history_chain = if !self.history.is_empty() {
            let chain = self.history.iter().map(|n| grouped(*n)).collect::<Vec<_>>().join(" -> ");
            format!("{chain} Hits")
        } else if self.has_search {
            format!("{} Hits", grouped(self.hit_count))
        } else {
            "Ready · No scan yet".to_string()
        };
        let (save_preview_target, save_preview_codec, save_preview_code, save_preview_note) = build_save_preview(self);
        let frozen_badge = counted(self.freezes.len(), "frozen", "frozen");
        let endian_label = if self.endian == "be" { "BE" } else { "LE" };
        let summary_subtitle = if self.game_title.is_empty() {
            format!("{} · {space_label}", self.console_id)
        } else {
            format!("{} · {space_label}", self.game_title)
        };
        let hits_json: Vec<Value> = self
            .hits
            .iter()
            .map(|h| {
                json!({
                    "address": h.address,
                    "addrHex": h.addr_hex,
                    "value": h.value,
                    "prev": h.prev,
                    "delta": h.delta,
                    "raw": h.raw,
                    "pointerBase": h.pointer_base,
                    "pointerOffset": h.pointer_offset,
                    "aobBytes": h.aob_bytes,
                    "selected": self.selected_addr.as_deref() == Some(h.addr_hex.as_str()),
                    "frozen": self.freezes.iter().any(|f| f.addr_hex == h.addr_hex),
                })
            })
            .collect();
        let rom_hits_json: Vec<Value> = self
            .rom_hits
            .iter()
            .map(|r| json!({ "addrHex": r.addr_hex, "bytesText": r.bytes_text, "romLine": format!("{}  {}", r.addr_hex, r.bytes_text) }))
            .collect();
        let freezes_json: Vec<Value> = self
            .freezes
            .iter()
            .map(|f| {
                json!({
                    "id": f.id,
                    "space": f.space,
                    "addrHex": f.addr_hex,
                    "value": format_value(f.value, &self.base),
                    "line": format!("{}  =  {}", f.addr_hex, format_value(f.value, &self.base)),
                    "rawValue": f.value,
                    "width": f.width,
                    "bigEndian": f.big_endian,
                    "blocked": f.blocked,
                    "selected": self.selected_addr.as_deref() == Some(f.addr_hex.as_str()),
                })
            })
            .collect();
        let mem_rows_json: Vec<Value> = self
            .mem_rows
            .iter()
            .map(|m| {
                json!({
                    "addrHex": m.addr_hex,
                    "hexCols": m.hex_cols,
                    "ascii": m.ascii,
                    "hexLine": format!("{}  {}", m.addr_hex, m.hex_cols),
                    "memLine": format!("{}  {}  {}", m.addr_hex, m.hex_cols, m.ascii),
                })
            })
            .collect();
        let watch_hits_json: Vec<Value> = self
            .watch_hits
            .iter()
            .map(|w| json!({ "pcHex": w.pc_hex, "count": w.count, "watchLine": format!("{}  \u{00d7}{}", w.pc_hex, w.count) }))
            .collect();
        let writer_matches_json: Vec<Value> = self
            .writer_matches
            .iter()
            .map(|m| {
                json!({
                    "addrHex": m.addr_hex,
                    "mnemonic": m.mnemonic,
                    "operands": m.operands,
                    "writerLine": format!("{}  {} {}", m.addr_hex, m.mnemonic, m.operands),
                })
            })
            .collect();
        let selected_index = self
            .selected_addr
            .as_deref()
            .and_then(|addr| self.hits.iter().position(|h| h.addr_hex == addr))
            .map_or(-1, |i| i as i32);
        let selected_banner = match &self.selected_addr {
            Some(addr) if !self.selected_val.is_empty() => format!("{addr}  \u{00b7}  {}", self.selected_val),
            Some(addr) => addr.clone(),
            None => String::new(),
        };
        let cli_log_json: Vec<Value> =
            self.cli_log.iter().map(|c| json!({ "cmd": c.cmd, "output": c.output, "ok": c.ok })).collect();
        let mut root = serde_json::Map::new();
        root.insert("open".into(), json!(self.open));
        root.insert("mode".into(), json!(self.mode));
        root.insert("isModeValue".into(), json!(self.mode == "value"));
        root.insert("isModeAob".into(), json!(self.mode == "aob"));
        root.insert("isModePointer".into(), json!(self.mode == "pointer"));
        root.insert("op".into(), json!(self.op));
        root.insert("width".into(), json!(self.width));
        root.insert("sign".into(), json!(self.sign));
        root.insert("isSignUnsigned".into(), json!(self.sign == "unsigned"));
        root.insert("isSignSigned".into(), json!(self.sign == "signed"));
        root.insert("isSignFloat".into(), json!(self.sign == "float"));
        root.insert("base".into(), json!(self.base));
        root.insert("isBaseDec".into(), json!(self.base == "dec"));
        root.insert("isBaseHex".into(), json!(self.base == "hex"));
        root.insert("aligned".into(), json!(self.aligned));
        root.insert("endian".into(), json!(self.endian));
        root.insert("endianLabel".into(), json!(endian_label));
        root.insert("space".into(), json!(self.space));
        root.insert("spaceLabel".into(), json!(space_label));
        root.insert("showAllSpaces".into(), json!(self.show_all_spaces));
        root.insert("romSpace".into(), json!(rom_space));
        root.insert("valueText".into(), json!(self.value_text));
        root.insert("hiText".into(), json!(self.hi_text));
        root.insert("aobText".into(), json!(self.aob_text));
        root.insert("ptrTargetText".into(), json!(self.ptr_target_text));
        root.insert("ptrMaxOffText".into(), json!(self.ptr_max_off_text));
        root.insert("padOpen".into(), json!(self.pad_open));
        root.insert("padTarget".into(), json!(self.pad_target));
        root.insert("padKeys".into(), Value::Array(build_pad_keys(self)));
        root.insert("isFloat".into(), json!(self.is_float()));
        root.insert("lockValue".into(), json!(self.lock_value()));
        root.insert("needsHi".into(), json!(self.op == "between"));
        root.insert("hasSearch".into(), json!(self.has_search));
        root.insert("scanRound".into(), json!(self.scan_round));
        root.insert("canUndo".into(), json!(self.can_undo));
        root.insert("hitCount".into(), json!(self.hit_count));
        root.insert("hitsBadge".into(), json!(hits_badge));
        root.insert("historyChain".into(), json!(history_chain));
        root.insert("frozenCount".into(), json!(self.freezes.len()));
        root.insert("frozenBadge".into(), json!(frozen_badge));
        root.insert("hits".into(), Value::Array(hits_json));
        root.insert("romHits".into(), Value::Array(rom_hits_json));
        root.insert("freezes".into(), Value::Array(freezes_json));
        root.insert("hasSelected".into(), json!(has_selected));
        root.insert("selectedAddr".into(), json!(self.selected_addr.clone().unwrap_or_default()));
        root.insert("selectedIndex".into(), json!(selected_index));
        root.insert("selectedVal".into(), json!(self.selected_val));
        root.insert("selectedBanner".into(), json!(selected_banner));
        root.insert("selectedFrozen".into(), json!(selected_frozen));
        root.insert("pokeOpen".into(), json!(self.poke_open));
        root.insert("pokeAddr".into(), json!(self.poke_addr));
        root.insert("pokeText".into(), json!(self.poke_text));
        root.insert("rightTab".into(), json!(self.right_tab));
        root.insert("isTabSave".into(), json!(self.right_tab == "save"));
        root.insert("isTabInspect".into(), json!(self.right_tab == "inspect"));
        root.insert("isTabCli".into(), json!(self.right_tab == "cli"));
        root.insert("saveTitle".into(), json!(self.save_title));
        root.insert("saveNotes".into(), json!(self.save_notes));
        root.insert("savePreviewTarget".into(), json!(save_preview_target));
        root.insert("savePreviewCodec".into(), json!(save_preview_codec));
        root.insert("savePreviewCode".into(), json!(save_preview_code));
        root.insert("savePreviewNote".into(), json!(save_preview_note));
        root.insert("saveEnable".into(), json!(self.save_enable));
        root.insert("actionLines".into(), json!("togglePad Search\nresumeGame Menu\n"));
        root.insert("savedCheatsBadge".into(), json!(format!("Live ({} active)", self.saved_cheats_count)));
        root.insert("memRows".into(), Value::Array(mem_rows_json));
        root.insert("watchActive".into(), json!(self.watch_id.is_some()));
        root.insert("watchHits".into(), Value::Array(watch_hits_json));
        root.insert("writersSupported".into(), json!(self.writers_supported));
        root.insert("writersAdvice".into(), json!(self.writers_advice));
        root.insert("writerMatches".into(), Value::Array(writer_matches_json));
        root.insert("cliInput".into(), json!(self.cli_input));
        root.insert("cliLog".into(), Value::Array(cli_log_json));
        root.insert("lastCmd".into(), json!(self.last_cmd));
        root.insert("errorText".into(), json!(self.error_text));
        root.insert("noticeText".into(), json!(self.notice_text));
        root.insert("ops".into(), Value::Array(active_ops));
        root.insert("labels".into(), build_labels(&summary_subtitle, self));
        Value::Object(root)
    }
}

fn build_pad_keys(state: &CheatSearchState) -> Vec<Value> {
    let hex_enabled = state.pad_target == "aob" || state.pad_target == "ptrTarget" || state.base == "hex";
    let is_aob = state.pad_target == "aob";
    let allow_sign = state.sign == "signed" || state.sign == "float";
    let defs: [(&str, &str, bool); 20] = [
        ("7", "7", true), ("8", "8", true), ("9", "9", true), ("A", "A", hex_enabled), ("B", "B", hex_enabled),
        ("4", "4", true), ("5", "5", true), ("6", "6", true), ("C", "C", hex_enabled), ("D", "D", hex_enabled),
        ("1", "1", true), ("2", "2", true), ("3", "3", true), ("E", "E", hex_enabled), ("F", "F", hex_enabled),
        ("0", "0", true), (".", ".", state.sign == "float"), ("-", "±", allow_sign), ("?", "?", is_aob), ("BKSP", "⌫", true),
    ];
    defs.iter()
        .map(|(k, lbl, en)| json!({ "key": k, "label": lbl, "enabled": en }))
        .collect()
}

fn format_value(val: u64, base: &str) -> String {
    if base == "hex" { format!("0x{val:X}") } else { val.to_string() }
}

pub(super) fn parse_edit_number(text: &str, radix: u32) -> Option<i64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Some(0);
    }
    if radix == 16 {
        let hex = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")).unwrap_or(trimmed);
        i64::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<i64>().ok()
    }
}

fn build_save_preview(state: &CheatSearchState) -> (String, String, String, String) {
    let addr = state
        .selected_addr
        .clone()
        .or_else(|| state.freezes.first().map(|f| f.addr_hex.clone()))
        .or_else(|| state.hits.first().map(|h| h.addr_hex.clone()))
        .unwrap_or_else(|| "0x0000".to_string());
    let val_str = if !state.poke_text.trim().is_empty() {
        state.poke_text.trim().to_string()
    } else if !state.selected_val.trim().is_empty() {
        state.selected_val.trim().to_string()
    } else {
        "99".to_string()
    };
    let clean_addr = addr.trim_start_matches("0x").trim_start_matches("0X");
    let parsed_addr = u64::from_str_radix(clean_addr, 16).unwrap_or(0);
    let radix = if state.base == "hex" && state.sign != "float" { 16 } else { 10 };
    let parsed_val = parse_edit_number(&val_str, radix).unwrap_or(0).max(0) as u64;
    let con = state.console_id.to_ascii_lowercase();
    let (codec, note) = if con.contains("snes") || con.contains("super") {
        ("snes.par", "SNES Pro Action Replay (encode_ram)")
    } else if con.contains("psx") || con.contains("playstation") && !con.contains("2") {
        ("psx.gs", "PlayStation GameShark (encode_ram)")
    } else if con.contains("nes") && !con.contains("genesis") {
        ("nes.raw", "NES RAM Write (encode_ram)")
    } else if con.contains("n64") {
        ("n64.gs", "Nintendo 64 GameShark (encode_ram)")
    } else if con.contains("gb") {
        ("gb.gs", "Game Boy GameShark (encode_ram)")
    } else {
        ("raw.ram", "Direct RAM write (encode_ram)")
    };
    let code = match state.width {
        1 => format!("{:06X}{:02X}", parsed_addr & 0xFF_FFFF, parsed_val & 0xFF),
        2 => format!(
            "{:06X}{:02X}\n{:06X}{:02X}",
            parsed_addr & 0xFF_FFFF,
            parsed_val & 0xFF,
            parsed_addr.wrapping_add(1) & 0xFF_FFFF,
            (parsed_val >> 8) & 0xFF
        ),
        _ => format!("{:08X} {:08X}", parsed_addr & 0xFFFF_FFFF, parsed_val & 0xFFFF_FFFF),
    };
    (format!("Target {addr}"), codec.to_string(), code, note.to_string())
}

fn build_op_chips(state: &CheatSearchState) -> Vec<Value> {
    let defs = [
        ("unknown", "Unknown"),
        ("eq", "="),
        ("ne", "!="),
        ("lt", "<"),
        ("gt", ">"),
        ("between", "Between"),
        ("changed", "Changed"),
        ("unchanged", "Unchanged"),
        ("increased", "Inc"),
        ("decreased", "Dec"),
        ("incby", "+N"),
        ("decby", "-N"),
    ];
    defs.iter()
        .map(|(id, label)| {
            json!({
                "id": id,
                "label": label,
                "active": state.op == *id,
                "enabled": state.op_allowed(id),
            })
        })
        .collect()
}

fn build_labels(subtitle: &str, state: &CheatSearchState) -> Value {
    let scan_cta = if state.mode == "aob" {
        "Scan Bytes"
    } else if state.mode == "pointer" {
        if state.has_search { "Rescan Pointers" } else { "Scan Pointers" }
    } else if state.has_search {
        "Next Scan"
    } else {
        "First Scan"
    };
    let pairs: [(&str, &str); 79] = [
        ("title", "Cheat Search"),
        ("subtitle", subtitle),
        ("advanceBtn", "Advance +2s Play"),
        ("resumeBtn", "Resume Game to Play"),
        ("backBtn", "Back"),
        ("modeHeader", "SEARCH MODE"),
        ("modeValue", "Value Search"),
        ("modeAob", "Array of Bytes"),
        ("modePointer", "Pointer"),
        ("opHeader", "COMPARISON OPERATOR"),
        ("formatHeader", "DATA FORMAT & SPACE"),
        ("width8", "8-bit"),
        ("width16", "16-bit"),
        ("width32", "32-bit"),
        ("signUnsigned", "Unsigned"),
        ("signSigned", "Signed"),
        ("signFloat", "Float"),
        ("baseDec", "Dec"),
        ("baseHex", "Hex"),
        ("alignedOn", "Aligned"),
        ("alignedOff", "Unaligned"),
        ("showAllSpaces", "All Spaces"),
        ("valuePlaceholder", "Target value..."),
        ("hiPlaceholder", "Upper bound..."),
        ("aobPlaceholder", "Hex bytes (e.g. 00 FF ?? 12)"),
        ("ptrTargetPlaceholder", "Target hex address..."),
        ("ptrMaxOffPlaceholder", "Max offset"),
        ("padToggle", "Pad ⌨"),
        ("nudgeMinus10", "-10"),
        ("nudgeMinus1", "-1"),
        ("nudgePlus1", "+1"),
        ("nudgePlus10", "+10"),
        ("scanCta", scan_cta),
        ("undoBtn", "Undo Scan"),
        ("resetBtn", "Reset"),
        ("candidatesTitle", "CANDIDATE ADDRESSES"),
        ("guideTitle", "Live Memory Cheat Search"),
        ("guideStep1", "1. Start with Unknown or Exact value on the left."),
        ("guideStep2", "2. Play or click Advance +2s Play to mutate RAM."),
        ("guideStep3", "3. Narrow with Dec / Inc / =, then Poke, Freeze, or Save to Yours."),
        ("colAddress", "ADDRESS"),
        ("colCurrent", "LIVE"),
        ("colPrev", "PREVIOUS"),
        ("colDelta", "DELTA"),
        ("colActions", "ACTIONS"),
        ("pokeAction", "Poke"),
        ("freezeAction", "Freeze"),
        ("unfreezeAction", "Thaw"),
        ("pokeApply", "Write"),
        ("pokeCancel", "Cancel"),
        ("pokePlaceholder", "New value..."),
        ("freezesHeader", "ACTIVE FREEZES"),
        ("noFreezes", "No frozen addresses yet. Click Freeze on any candidate row."),
        ("graduateAction", "-> Cheat"),
        ("freezeMinus", "-1"),
        ("freezePlus", "+1"),
        ("tabSave", "Save Cheat"),
        ("tabInspect", "Writers & Hex"),
        ("tabCli", "DianaSh CLI"),
        ("saveTitleLabel", "Cheat Title"),
        ("saveTitlePlaceholder", "Infinite HP..."),
        ("saveNotesLabel", "Notes"),
        ("saveNotesPlaceholder", "Optional reminder or compatibility note"),
        ("saveEnableLabel", "Also add & enable now"),
        ("yes", "On"),
        ("no", "Off"),
        ("saveSubmitBtn", "Save to Yours"),
        ("watchStartBtn", "Watch Writes"),
        ("watchRefreshBtn", "Refresh Watch"),
        ("watchClearBtn", "Stop Watch"),
        ("romScanBtn", "Scan ROM AoB"),
        ("romHitsHeader", "ROM AOB MATCHES"),
        ("watchHitsHeader", "WATCHPOINT WRITERS"),
        ("noWatchHits", "Arm Watch Writes, resume briefly, then Refresh."),
        ("memHeader", "HEX VIEW"),
        ("writersHeader", "CODE WRITERS"),
        ("cliPlaceholder", "Type DianaSh command (e.g. search list 10 --json)..."),
        ("cliRunBtn", "Run"),
        ("hintBar", "[Y] Toggle Keypad \u{00b7} [B] Back to Pause \u{00b7} [Start] Resume Game"),
    ];
    let mut map = serde_json::Map::with_capacity(pairs.len());
    for (k, v) in pairs {
        map.insert(k.to_string(), Value::String(v.to_string()));
    }
    Value::Object(map)
}
