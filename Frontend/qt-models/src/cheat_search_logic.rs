//! Pure Rust state machine, DianaSh command builder, and JSON response parser for Eclipse Cheat Search.

mod protocol;
#[cfg(test)]
mod tests;
mod view;

pub use protocol::{
    build_cheat_from_freeze_command, build_cheat_poke_command, build_freeze_add_command, build_list_command, build_search_command,
    build_write_command, parse_freeze_list, parse_mem_rows, parse_memfind_hits, parse_pointer_hits, parse_search_list, parse_search_summary,
    parse_watch_summary, parse_writers, shell_quote,
};
use view::parse_edit_number;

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

}
