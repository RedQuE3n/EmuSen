use super::{CheatSearchState, FreezeRow, HitRow, MemRow, WatchHitRow, WriterMatchRow, MAX_HIT_ROWS};
use serde_json::Value;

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
