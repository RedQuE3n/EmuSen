//! Pure Rust state machine, DianaSh command builder, and JSON response parser for Eclipse Cheat Search.

use crate::words::{counted, grouped};
use serde_json::{json, Value};

pub const MAX_HIT_ROWS: usize = 200;

/// Available memory space reported by the active emulation session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceOption {
    pub name: String,
    pub size: u64,
    pub writable: bool,
    pub side_effects: bool,
    pub byte_order: String,
}

impl SpaceOption {
    pub fn kind_label(&self) -> &'static str {
        let up = self.name.to_ascii_uppercase();
        if up.contains("VRAM") || up.contains("OAM") || up.contains("CGRAM") || up.contains("PAL") {
            "Video / I/O"
        } else if up.contains("SRAM") || up.contains("BRAM") || up.contains("EEPROM") {
            "Save RAM"
        } else if !self.writable || up == "ROM" || up.starts_with("PRG") {
            "ROM"
        } else if self.side_effects {
            "Hardware I/O"
        } else if matches!(up.as_str(), "RAM" | "WRAM" | "EWRAM" | "IWRAM" | "MEM" | "MAIN") {
            "Main RAM"
        } else {
            "Memory"
        }
    }

    pub fn size_label(&self) -> String {
        if self.size >= 1024 * 1024 {
            format!("{} MiB", self.size / (1024 * 1024))
        } else if self.size >= 1024 {
            format!("{} KiB", self.size / 1024)
        } else {
            format!("{} B", self.size)
        }
    }
}

/// Candidate row returned by value, pointer, or AoB scan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HitRow {
    pub address: u64,
    pub addr_hex: String,
    pub value: String,
    pub prev: String,
    pub delta: String,
    pub raw: u64,
    pub pointer_base: String,
    pub pointer_offset: String,
    pub aob_bytes: String,
}

/// Read-only ROM AoB cross-reference hit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RomHitRow {
    pub addr_hex: String,
    pub bytes_text: String,
}

/// Active value freeze entry reported by `freeze list --json`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FreezeRow {
    pub id: u64,
    pub space: String,
    pub address: u64,
    pub addr_hex: String,
    pub value: u64,
    pub width: u32,
    pub big_endian: bool,
    pub blocked: bool,
}

/// One row of the live hex dump viewer (`mem <space> <addr> 64 --json`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemRow {
    pub addr_hex: String,
    pub hex_cols: String,
    pub ascii: String,
}

/// Code PC hit returned by `watch summary <id> --json`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WatchHitRow {
    pub pc_hex: String,
    pub count: u64,
}

/// Instruction match returned by `writers <space> <addr> --json`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WriterMatchRow {
    pub addr_hex: String,
    pub mnemonic: String,
    pub operands: String,
}

/// Entry in the embedded DianaSh CLI transcript.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CliLogEntry {
    pub cmd: String,
    pub output: String,
    pub ok: bool,
}

/// Complete state of the in-game Cheat Search workbench.
#[derive(Clone, Debug)]
pub struct CheatSearchState {
    pub open: bool,
    pub mode: String,
    pub op: String,
    pub width: u32,
    pub sign: String,
    pub base: String,
    pub aligned: bool,
    pub endian: String,
    pub spaces: Vec<SpaceOption>,
    pub show_all_spaces: bool,
    pub space: String,
    pub value_text: String,
    pub hi_text: String,
    pub aob_text: String,
    pub ptr_target_text: String,
    pub ptr_max_off_text: String,
    pub pad_open: bool,
    pub pad_target: String,
    pub has_search: bool,
    pub scan_round: usize,
    pub history: Vec<usize>,
    pub can_undo: bool,
    pub hit_count: usize,
    pub hits: Vec<HitRow>,
    pub rom_hits: Vec<RomHitRow>,
    pub freezes: Vec<FreezeRow>,
    pub selected_addr: Option<String>,
    pub selected_val: String,
    pub poke_open: bool,
    pub poke_addr: String,
    pub poke_text: String,
    pub right_tab: String,
    pub save_title: String,
    pub save_notes: String,
    pub save_enable: bool,
    pub saved_cheats_count: usize,
    pub mem_rows: Vec<MemRow>,
    pub watch_id: Option<u64>,
    pub watch_hits: Vec<WatchHitRow>,
    pub writers_supported: bool,
    pub writers_advice: String,
    pub writer_matches: Vec<WriterMatchRow>,
    pub cli_input: String,
    pub cli_log: Vec<CliLogEntry>,
    pub last_cmd: String,
    pub error_text: String,
    pub notice_text: String,
    pub game_title: String,
    pub console_id: String,
    pub game_path: String,
}

impl Default for CheatSearchState {
    fn default() -> Self {
        Self {
            open: false,
            mode: "value".to_string(),
            op: "unknown".to_string(),
            width: 2,
            sign: "unsigned".to_string(),
            base: "dec".to_string(),
            aligned: true,
            endian: "le".to_string(),
            spaces: Vec::new(),
            show_all_spaces: false,
            space: String::new(),
            value_text: String::new(),
            hi_text: String::new(),
            aob_text: String::new(),
            ptr_target_text: String::new(),
            ptr_max_off_text: "256".to_string(),
            pad_open: false,
            pad_target: "value".to_string(),
            has_search: false,
            scan_round: 0,
            history: Vec::new(),
            can_undo: false,
            hit_count: 0,
            hits: Vec::new(),
            rom_hits: Vec::new(),
            freezes: Vec::new(),
            selected_addr: None,
            selected_val: String::new(),
            poke_open: false,
            poke_addr: String::new(),
            poke_text: String::new(),
            right_tab: "save".to_string(),
            save_title: String::new(),
            save_notes: String::new(),
            save_enable: true,
            saved_cheats_count: 0,
            mem_rows: Vec::new(),
            watch_id: None,
            watch_hits: Vec::new(),
            writers_supported: false,
            writers_advice: String::new(),
            writer_matches: Vec::new(),
            cli_input: String::new(),
            cli_log: Vec::new(),
            last_cmd: String::new(),
            error_text: String::new(),
            notice_text: String::new(),
            game_title: String::new(),
            console_id: String::new(),
            game_path: String::new(),
        }
    }
}

impl CheatSearchState {
    /// Replaces available spaces and defaults to the primary writable RAM space.
    pub fn set_spaces(&mut self, spaces: Vec<SpaceOption>) {
        self.spaces = spaces;
        if self.space.is_empty() || !self.spaces.iter().any(|s| s.name == self.space) {
            let preferred = self
                .visible_spaces()
                .into_iter()
                .max_by_key(|s| (s.kind_label() == "Main RAM", s.size))
                .or_else(|| self.spaces.first());
            if let Some(sp) = preferred {
                let name = sp.name.clone();
                let endian = if sp.byte_order == "big" { "be" } else { "le" };
                self.space = name;
                self.endian = endian.to_string();
            }
        }
    }

    pub fn visible_spaces(&self) -> Vec<&SpaceOption> {
        if self.show_all_spaces {
            return self.spaces.iter().collect();
        }
        let filtered: Vec<&SpaceOption> = self.spaces.iter().filter(|s| s.writable && !s.side_effects).collect();
        if filtered.is_empty() { self.spaces.iter().collect() } else { filtered }
    }

    pub fn cycle_space(&mut self) {
        let names: Vec<(String, String)> = self
            .visible_spaces()
            .into_iter()
            .map(|s| (s.name.clone(), if s.byte_order == "big" { "be" } else { "le" }.to_string()))
            .collect();
        if names.is_empty() {
            return;
        }
        let idx = names.iter().position(|(n, _)| n == &self.space).map_or(0, |i| (i + 1) % names.len());
        self.space = names[idx].0.clone();
        self.endian = names[idx].1.clone();
    }

    pub fn is_float(&self) -> bool {
        self.sign == "float"
    }

    /// True when the active comparison operator takes no literal target value.
    pub fn lock_value(&self) -> bool {
        matches!(self.op.as_str(), "unknown" | "changed" | "unchanged" | "increased" | "decreased")
    }

    pub fn op_allowed(&self, op: &str) -> bool {
        let initial_only = op == "unknown";
        let next_only = matches!(op, "changed" | "unchanged" | "increased" | "decreased" | "incby" | "decby");
        if self.has_search { !initial_only } else { !next_only }
    }

    pub fn set_mode(&mut self, mode: &str) {
        if matches!(mode, "value" | "aob" | "pointer") {
            self.mode = mode.to_string();
            self.pad_target = match mode {
                "aob" => "aob",
                "pointer" => "ptrTarget",
                _ => "value",
            }
            .to_string();
        }
    }

    pub fn set_op(&mut self, op: &str) {
        if self.op_allowed(op) {
            self.op = op.to_string();
        }
    }

    pub fn set_width(&mut self, width: u32) {
        if matches!(width, 1 | 2 | 4) {
            self.width = width;
            if width != 4 && self.sign == "float" {
                self.sign = "unsigned".to_string();
            }
        }
    }

    pub fn set_sign(&mut self, sign: &str) {
        if matches!(sign, "unsigned" | "signed" | "float") {
            self.sign = sign.to_string();
            if sign == "float" {
                self.width = 4;
                self.base = "dec".to_string();
            }
        }
    }

    pub fn set_base(&mut self, base: &str) {
        if matches!(base, "dec" | "hex") {
            self.base = base.to_string();
        }
    }

    /// Adjusts numeric `value_text` (or `hi_text` if focused) by `delta`.
    pub fn nudge_value(&mut self, delta: i64) {
        if self.lock_value() {
            return;
        }
        let radix = if self.base == "hex" && self.sign != "float" { 16 } else { 10 };
        let cur = parse_edit_number(&self.value_text, radix).unwrap_or(0);
        let next = cur.saturating_add(delta);
        self.value_text = if radix == 16 { format!("{:X}", next.max(0)) } else { next.to_string() };
    }

    /// Routes a compact on-screen keypad press into the active input field.
    pub fn press_pad_key(&mut self, key: &str) {
        let is_hex_field = self.pad_target == "aob" || self.pad_target == "ptrTarget" || self.base == "hex";
        let allow_sign = self.sign == "signed" || self.sign == "float";
        let target = match self.pad_target.as_str() {
            "hi" => &mut self.hi_text,
            "aob" => &mut self.aob_text,
            "ptrTarget" => &mut self.ptr_target_text,
            "ptrMaxOff" => &mut self.ptr_max_off_text,
            "poke" => &mut self.poke_text,
            _ => &mut self.value_text,
        };
        match key {
            "BKSP" => {
                target.pop();
            }
            "CLR" => target.clear(),
            "SPACE" if self.pad_target == "aob" => target.push(' '),
            "?" if self.pad_target == "aob" => target.push('?'),
            "." if self.sign == "float" && !target.contains('.') => target.push('.'),
            "-" if allow_sign => {
                if target.starts_with('-') {
                    target.remove(0);
                } else {
                    target.insert(0, '-');
                }
            }
            k if k.len() == 1 => {
                let ch = k.chars().next().unwrap_or_default().to_ascii_uppercase();
                let valid = ch.is_ascii_digit() || (is_hex_field && matches!(ch, 'A'..='F'));
                if valid {
                    target.push(ch);
                }
            }
            _ => {}
        }
    }

    pub fn reset_scan_state(&mut self) {
        self.has_search = false;
        self.scan_round = 0;
        self.history.clear();
        self.can_undo = false;
        self.hit_count = 0;
        self.hits.clear();
        self.rom_hits.clear();
        self.selected_addr = None;
        self.selected_val.clear();
        self.poke_open = false;
        self.mem_rows.clear();
        self.watch_hits.clear();
        self.writer_matches.clear();
        self.writers_advice.clear();
        if !self.op_allowed(&self.op) {
            self.op = "unknown".to_string();
        }
    }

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

fn parse_edit_number(text: &str, radix: u32) -> Option<i64> {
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

fn endian_flag(endian: &str) -> &'static str {
    if endian == "be" { "--be" } else { "--le" }
}

fn base_flag(base: &str) -> &'static str {
    if base == "hex" { "--hex" } else { "--dec" }
}

fn sign_flag(sign: &str) -> &'static str {
    match sign {
        "signed" => "--signed",
        "float" => "--float",
        _ => "--unsigned",
    }
}

fn write_value_flag(sign: &str, base: &str) -> &'static str {
    if sign == "float" {
        "--float"
    } else if base == "hex" {
        ""
    } else {
        "--dec"
    }
}

pub fn shell_quote(s: &str) -> String {
    if s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) {
        s.to_string()
    } else {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Builds the DianaSh scan command for the current workbench state.
pub fn build_search_command(state: &CheatSearchState) -> Result<String, String> {
    if state.space.is_empty() {
        return Err("Select a memory space first.".to_string());
    }
    let space = shell_quote(&state.space);
    if state.mode == "aob" {
        let cleaned: String = state.aob_text.split_whitespace().collect();
        if cleaned.len() < 2 {
            return Err("Enter at least one hex byte (for example: 00 FF ?? 12).".to_string());
        }
        return Ok(format!("memfind {space} {cleaned} {MAX_HIT_ROWS} --json"));
    }
    if state.mode == "pointer" {
        let target = state.ptr_target_text.trim();
        if target.is_empty() {
            return Err("Enter a target hex address for pointer search.".to_string());
        }
        let max_off = state.ptr_max_off_text.trim();
        let off_flag = if max_off.is_empty() { String::new() } else { format!(" --max-offset {max_off}") };
        let sub = if state.has_search { format!("pointer rescan {target}") } else { format!("pointer {space} {target}") };
        return Ok(format!("search {sub}{off_flag} {} {} --json", endian_flag(&state.endian), base_flag(&state.base)));
    }
    let sflag = sign_flag(&state.sign);
    let eflag = endian_flag(&state.endian);
    let bflag = base_flag(&state.base);
    if !state.has_search {
        let aflag = if state.aligned { "--aligned" } else { "--unaligned" };
        let head = match state.op.as_str() {
            "unknown" => format!("search unknown {space}"),
            "between" => {
                let lo = state.value_text.trim();
                let hi = state.hi_text.trim();
                if lo.is_empty() || hi.is_empty() {
                    return Err("Enter both lower and upper bounds.".to_string());
                }
                format!("search between {space} {lo} {hi}")
            }
            op if matches!(op, "eq" | "ne" | "gt" | "lt") => {
                let v = state.value_text.trim();
                if v.is_empty() {
                    return Err("Enter a target value for this operator.".to_string());
                }
                format!("search {op} {space} {v}")
            }
            _ => return Err("Select an initial scan operator.".to_string()),
        };
        return Ok(format!("{head} -w {} {sflag} {eflag} {bflag} {aflag} --json", state.width));
    }
    let head = match state.op.as_str() {
        op @ ("changed" | "unchanged" | "increased" | "decreased") => format!("search {op}"),
        "between" => {
            let lo = state.value_text.trim();
            let hi = state.hi_text.trim();
            if lo.is_empty() || hi.is_empty() {
                return Err("Enter both lower and upper bounds.".to_string());
            }
            format!("search between {lo} {hi}")
        }
        op if matches!(op, "eq" | "ne" | "gt" | "lt" | "incby" | "decby") => {
            let v = state.value_text.trim();
            if v.is_empty() {
                return Err("Enter a comparison value or delta.".to_string());
            }
            format!("search {op} {v}")
        }
        _ => return Err("Choose a next-scan operator.".to_string()),
    };
    Ok(format!("{head} {sflag} {eflag} {bflag} --json"))
}

pub fn build_list_command(state: &CheatSearchState) -> String {
    format!("search list {MAX_HIT_ROWS} {} --json", base_flag(&state.base))
}

pub fn build_write_command(state: &CheatSearchState, addr_hex: &str, value: &str) -> Result<String, String> {
    let val = value.trim();
    if val.is_empty() {
        return Err("Enter a value to write.".to_string());
    }
    let space = shell_quote(&state.space);
    let vflag = write_value_flag(&state.sign, &state.base);
    Ok(format!("write {space} {addr_hex} {val} -w {} {} {vflag} --json", state.width, endian_flag(&state.endian)))
}

pub fn build_freeze_add_command(state: &CheatSearchState, addr_hex: &str, value: Option<&str>) -> String {
    let space = shell_quote(&state.space);
    let vflag = write_value_flag(&state.sign, &state.base);
    let val_part = value.map(str::trim).filter(|v| !v.is_empty()).map(|v| format!(" {v}")).unwrap_or_default();
    format!("freeze add {space} {addr_hex}{val_part} -w {} {} {vflag} --json", state.width, endian_flag(&state.endian))
}

pub fn build_cheat_poke_command(state: &CheatSearchState, addr_hex: &str, value: &str, name: &str) -> Result<String, String> {
    let val = value.trim();
    if val.is_empty() {
        return Err("Enter a cheat value before saving.".to_string());
    }
    let title = if name.trim().is_empty() { format!("Cheat {addr_hex}") } else { name.trim().to_string() };
    let space = shell_quote(&state.space);
    let vflag = write_value_flag(&state.sign, &state.base);
    Ok(format!(
        "cheat poke {space} {addr_hex} {val} -w {} {} {vflag} --json {}",
        state.width,
        endian_flag(&state.endian),
        shell_quote(&title)
    ))
}

pub fn build_cheat_from_freeze_command(freeze_id: u64, keep_freeze: bool, name: &str) -> String {
    let mode = if keep_freeze { "--keep" } else { "--remove" };
    let suffix = if name.trim().is_empty() { String::new() } else { format!(" {}", shell_quote(name.trim())) };
    format!("cheat from-freeze 0x{freeze_id:X} {mode} --json{suffix}")
}

/// Parses `search ... --json` summary (`total`, `can_undo`).
pub fn parse_search_summary(json_str: &str) -> Result<(usize, bool), String> {
    let v: Value = serde_json::from_str(json_str).map_err(|_| json_str.trim().to_string())?;
    let total = v["total"].as_u64().ok_or_else(|| json_str.trim().to_string())? as usize;
    let can_undo = v["can_undo"].as_bool().unwrap_or(false);
    Ok((total, can_undo))
}

/// Parses `search list ... --json` into `(total, can_undo, hits)`.
pub fn parse_search_list(json_str: &str) -> Result<(usize, bool, Vec<HitRow>), String> {
    let v: Value = serde_json::from_str(json_str).map_err(|_| json_str.trim().to_string())?;
    let total = v["total"].as_u64().unwrap_or(0) as usize;
    let can_undo = v["can_undo"].as_bool().unwrap_or(false);
    let hits = v["hits"]
        .as_array()
        .map_or_else(Vec::new, |arr| {
            arr.iter()
                .map(|h| HitRow {
                    address: h["address"].as_u64().unwrap_or(0),
                    addr_hex: h["addr_hex"].as_str().unwrap_or_default().to_string(),
                    value: h["value"].as_str().unwrap_or_default().to_string(),
                    prev: h["prev"].as_str().unwrap_or_default().to_string(),
                    delta: h["delta"].as_str().unwrap_or_default().to_string(),
                    raw: h["raw"].as_u64().unwrap_or(0),
                    ..HitRow::default()
                })
                .collect()
        });
    Ok((total, can_undo, hits))
}

/// Parses `search pointer ... --json` into `(total, hits)`.
pub fn parse_pointer_hits(json_str: &str) -> Result<(usize, Vec<HitRow>), String> {
    let v: Value = serde_json::from_str(json_str).map_err(|_| json_str.trim().to_string())?;
    let total = v["total"].as_u64().ok_or_else(|| json_str.trim().to_string())? as usize;
    let hits = v["hits"]
        .as_array()
        .map_or_else(Vec::new, |arr| {
            arr.iter()
                .map(|h| HitRow {
                    address: h["base_addr"].as_u64().unwrap_or(0),
                    addr_hex: h["base_hex"].as_str().unwrap_or_default().to_string(),
                    value: h["pointer_hex"].as_str().unwrap_or_default().to_string(),
                    prev: String::new(),
                    delta: h["offset_hex"].as_str().unwrap_or_default().to_string(),
                    pointer_base: h["base_hex"].as_str().unwrap_or_default().to_string(),
                    pointer_offset: h["offset_hex"].as_str().unwrap_or_default().to_string(),
                    ..HitRow::default()
                })
                .collect()
        });
    Ok((total, hits))
}

/// Parses `memfind ... --json` into `(count, hits)`.
pub fn parse_memfind_hits(json_str: &str) -> Result<(usize, Vec<HitRow>), String> {
    let v: Value = serde_json::from_str(json_str).map_err(|_| json_str.trim().to_string())?;
    let count = v["count"].as_u64().ok_or_else(|| json_str.trim().to_string())? as usize;
    let hits = v["hits"]
        .as_array()
        .map_or_else(Vec::new, |arr| {
            arr.iter()
                .map(|h| {
                    let bytes = h["bytes"]
                        .as_array()
                        .map(|b| b.iter().filter_map(|x| x.as_u64().map(|n| format!("{n:02X}"))).collect::<Vec<_>>().join(" "))
                        .unwrap_or_default();
                    HitRow {
                        address: h["address"].as_u64().unwrap_or(0),
                        addr_hex: h["addr_hex"].as_str().unwrap_or_default().to_string(),
                        value: bytes.clone(),
                        aob_bytes: bytes,
                        ..HitRow::default()
                    }
                })
                .collect()
        });
    Ok((count, hits))
}

/// Parses `freeze list --json` into `Vec<FreezeRow>`.
pub fn parse_freeze_list(json_str: &str) -> Result<Vec<FreezeRow>, String> {
    let v: Value = serde_json::from_str(json_str).map_err(|_| json_str.trim().to_string())?;
    let arr = v["freezes"].as_array().ok_or_else(|| json_str.trim().to_string())?;
    Ok(arr
        .iter()
        .map(|f| FreezeRow {
            id: f["id"].as_u64().unwrap_or(0),
            space: f["space"].as_str().unwrap_or_default().to_string(),
            address: f["address"].as_u64().unwrap_or(0),
            addr_hex: f["addr_hex"].as_str().unwrap_or_default().to_string(),
            value: f["value"].as_u64().unwrap_or(0),
            width: f["width"].as_u64().unwrap_or(1) as u32,
            big_endian: f["big_endian"].as_bool().unwrap_or(false),
            blocked: f["blocked"].as_bool().unwrap_or(false),
        })
        .collect())
}

/// Parses `mem <space> <addr> <len> --json` into hex rows.
pub fn parse_mem_rows(json_str: &str) -> Result<Vec<MemRow>, String> {
    let v: Value = serde_json::from_str(json_str).map_err(|_| json_str.trim().to_string())?;
    let arr = v["rows"].as_array().ok_or_else(|| json_str.trim().to_string())?;
    Ok(arr
        .iter()
        .map(|r| {
            let hex_cols = r["bytes"]
                .as_array()
                .map(|b| {
                    b.iter()
                        .map(|x| x.as_u64().map_or_else(|| "  ".to_string(), |n| format!("{n:02X}")))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            MemRow {
                addr_hex: r["addr_hex"].as_str().unwrap_or_default().to_string(),
                hex_cols,
                ascii: r["ascii"].as_str().unwrap_or_default().to_string(),
            }
        })
        .collect())
}

/// Parses `watch summary <id> --json` into PC write hit counts.
pub fn parse_watch_summary(json_str: &str) -> Result<Vec<WatchHitRow>, String> {
    let v: Value = serde_json::from_str(json_str).map_err(|_| json_str.trim().to_string())?;
    let arr = v["hits"].as_array().ok_or_else(|| json_str.trim().to_string())?;
    Ok(arr
        .iter()
        .map(|h| {
            let pc_hex = if let Some(s) = h["pc"].as_str() {
                let raw = s.trim();
                let hex = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")).unwrap_or(raw);
                u64::from_str_radix(hex, 16)
                    .map(|n| format!("0x{n:X}"))
                    .unwrap_or_else(|_| raw.to_string())
            } else {
                format!("0x{:X}", h["pc"].as_u64().unwrap_or(0))
            };
            WatchHitRow { pc_hex, count: h["count"].as_u64().unwrap_or(0) }
        })
        .collect())
}

/// Parses `writers <space> <addr> --json` into `(supported, advice, matches)`.
pub fn parse_writers(json_str: &str) -> Result<(bool, String, Vec<WriterMatchRow>), String> {
    let v: Value = serde_json::from_str(json_str).map_err(|_| json_str.trim().to_string())?;
    let supported = v["supported"].as_bool().unwrap_or(false);
    let advice = v["advice"].as_str().unwrap_or_default().to_string();
    let matches = v["matches"]
        .as_array()
        .map_or_else(Vec::new, |arr| {
            arr.iter()
                .map(|m| WriterMatchRow {
                    addr_hex: m["addr_hex"].as_str().unwrap_or_default().to_string(),
                    mnemonic: m["mnemonic"].as_str().unwrap_or_default().to_string(),
                    operands: m["operands"].as_str().unwrap_or_default().to_string(),
                })
                .collect()
        });
    Ok((supported, advice, matches))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_state() -> CheatSearchState {
        let mut s = CheatSearchState::default();
        s.set_spaces(vec![
            SpaceOption { name: "ROM".into(), size: 524288, writable: false, side_effects: false, byte_order: "little".into() },
            SpaceOption { name: "WRAM".into(), size: 131072, writable: true, side_effects: false, byte_order: "little".into() },
        ]);
        s
    }

    #[test]
    fn context_gating_locks_float_width_and_initial_ops() {
        let mut s = sample_state();
        assert_eq!(s.space, "WRAM");
        assert!(s.op_allowed("unknown"));
        assert!(!s.op_allowed("changed"));
        s.set_sign("float");
        assert_eq!(s.width, 4);
        assert_eq!(s.base, "dec");
        s.set_width(2);
        assert_eq!(s.sign, "unsigned");
        s.has_search = true;
        assert!(!s.op_allowed("unknown"));
        assert!(s.op_allowed("changed"));
    }

    #[test]
    fn builds_initial_and_next_scan_commands() {
        let mut s = sample_state();
        assert_eq!(
            build_search_command(&s).unwrap(),
            "search unknown WRAM -w 2 --unsigned --le --dec --aligned --json"
        );
        s.op = "between".into();
        s.value_text = "10".into();
        s.hi_text = "99".into();
        assert_eq!(
            build_search_command(&s).unwrap(),
            "search between WRAM 10 99 -w 2 --unsigned --le --dec --aligned --json"
        );
        s.has_search = true;
        s.op = "decby".into();
        s.value_text = "5".into();
        assert_eq!(build_search_command(&s).unwrap(), "search decby 5 --unsigned --le --dec --json");
        assert_eq!(build_list_command(&s), "search list 200 --dec --json");
    }

    #[test]
    fn builds_aob_pointer_write_freeze_and_cheat_commands() {
        let mut s = sample_state();
        s.set_mode("aob");
        s.aob_text = "00 FF ?? 12".into();
        assert_eq!(build_search_command(&s).unwrap(), "memfind WRAM 00FF??12 200 --json");

        s.set_mode("pointer");
        s.ptr_target_text = "0x1234".into();
        assert_eq!(build_search_command(&s).unwrap(), "search pointer WRAM 0x1234 --max-offset 256 --le --dec --json");
        s.has_search = true;
        assert_eq!(build_search_command(&s).unwrap(), "search pointer rescan 0x1234 --max-offset 256 --le --dec --json");

        assert_eq!(build_write_command(&s, "0x0100", "99").unwrap(), "write WRAM 0x0100 99 -w 2 --le --dec --json");
        assert_eq!(build_freeze_add_command(&s, "0x0100", Some("99")), "freeze add WRAM 0x0100 99 -w 2 --le --dec --json");
        assert_eq!(
            build_cheat_poke_command(&s, "0x0100", "99", "Infinite HP").unwrap(),
            "cheat poke WRAM 0x0100 99 -w 2 --le --dec --json \"Infinite HP\""
        );
        assert_eq!(build_cheat_from_freeze_command(7, false, "Max Coins"), "cheat from-freeze 0x7 --remove --json \"Max Coins\"");
    }

    #[test]
    fn parses_search_freeze_mem_and_writers_json() {
        let (total, can_undo, hits) = parse_search_list(
            r#"{"total":2,"can_undo":true,"hits":[{"address":256,"addr_hex":"0x0100","value":"99","prev":"100","delta":"-1","raw":99}]}"#,
        )
        .unwrap();
        assert_eq!((total, can_undo, hits.len()), (2, true, 1));
        assert_eq!(hits[0].addr_hex, "0x0100");
        assert_eq!(hits[0].delta, "-1");

        let freezes = parse_freeze_list(
            r#"{"freezes":[{"id":3,"space":"WRAM","address":256,"addr_hex":"0x0100","value":99,"width":2,"big_endian":false,"blocked":false}]}"#,
        )
        .unwrap();
        assert_eq!(freezes.len(), 1);
        assert_eq!(freezes[0].id, 3);

        let rows = parse_mem_rows(r#"{"rows":[{"addr_hex":"0x0100","bytes":[65,66,null],"ascii":"AB"}]}"#).unwrap();
        assert_eq!(rows[0].hex_cols, "41 42   ");

        let (sup, adv, matches) =
            parse_writers(r#"{"supported":true,"advice":null,"matches":[{"addr_hex":"0x8010","mnemonic":"STA","operands":"$0100"}]}"#).unwrap();
        assert!(sup);
        assert!(adv.is_empty());
        assert_eq!(matches[0].mnemonic, "STA");
    }

    #[test]
    fn compact_keypad_edits_decimal_hex_and_aob() {
        let mut s = sample_state();
        s.press_pad_key("9");
        s.press_pad_key("F");
        assert_eq!(s.value_text, "9");
        s.set_base("hex");
        s.press_pad_key("F");
        assert_eq!(s.value_text, "9F");
        s.press_pad_key("BKSP");
        assert_eq!(s.value_text, "9");
        s.set_mode("aob");
        s.press_pad_key("A");
        s.press_pad_key("?");
        s.press_pad_key("SPACE");
        s.press_pad_key("F");
        assert_eq!(s.aob_text, "A? F");
    }

    #[test]
    fn parses_watch_summary_pointer_memfind_nudge_and_hex_ids() {
        let watch = parse_watch_summary(r#"{"hits":[{"pc":"0x8042","count":7},{"pc":32768,"count":2}]}"#).unwrap();
        assert_eq!(watch.len(), 2);
        assert_eq!(watch[0].pc_hex, "0x8042");
        assert_eq!(watch[0].count, 7);
        assert_eq!(watch[1].pc_hex, "0x8000");

        let (ptrs_total, ptrs) = parse_pointer_hits(
            r#"{"total":1,"hits":[{"base_addr":256,"base_hex":"0x0100","pointer_hex":"0x0200","offset_hex":"+0xC"}]}"#,
        )
        .unwrap();
        assert_eq!(ptrs_total, 1);
        assert_eq!(ptrs[0].delta, "+0xC");

        let (roms_count, roms) = parse_memfind_hits(
            r#"{"count":1,"hits":[{"address":16384,"addr_hex":"0x4000","bytes":[78,83]}]}"#,
        )
        .unwrap();
        assert_eq!(roms_count, 1);
        assert_eq!(roms[0].addr_hex, "0x4000");
        assert_eq!(roms[0].aob_bytes, "4E 53");

        let mut s = sample_state();
        s.set_op("eq");
        s.value_text = "99".into();
        s.nudge_value(5);
        assert_eq!(s.value_text, "104");
        s.set_base("hex");
        s.value_text = "FF".into();
        s.nudge_value(1);
        assert_eq!(s.value_text, "100");

        assert_eq!(build_cheat_from_freeze_command(12, true, "Max HP"), r#"cheat from-freeze 0xC --keep --json "Max HP""#);
    }
}
