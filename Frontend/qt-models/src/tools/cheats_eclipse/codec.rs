// Cheat code parsing, write normalization, .cht serialization, and conflict detection.

use super::*;
use emusen_platform_client::Platform;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct NormWrite {
    pub(super) space: String,
    pub(super) address: u32,
    pub(super) value: u32,
    pub(super) width: i32,
}

pub(super) fn load_cht_entries(platform: &Platform, runtime: &emusen_crystal_client::Runtime, system_id: &str, cht_path: &str, codecs: &CheatCodecs) -> Vec<ChtEntry> {
    load_cht_entries_res(platform, runtime, system_id, cht_path, codecs).unwrap_or_default()
}

pub(super) fn load_cht_entries_res(platform: &Platform, runtime: &emusen_crystal_client::Runtime, system_id: &str, cht_path: &str, codecs: &CheatCodecs) -> Result<Vec<ChtEntry>, String> {
    #[cfg(test)]
    test_counters::record_cht_decode(cht_path);
    let raw_codes = std::fs::read_to_string(cht_path).map(|text| parse_cht_raw_codes(&text)).unwrap_or_default();
    let parsed = platform.cheats_parse(&json!({ "path": cht_path, "system": system_id })).map_err(|why| format!("Could not parse .cht file: {why}"))?;
    let explicit_codec = codecs.systems.iter().find(|s| s.id == system_id).and_then(|s| s.explicit.as_deref());
    let Some(entries) = parsed["file"]["Cheats"].as_array() else { return Ok(Vec::new()) };
    Ok(entries
        .iter()
        .map(|entry| {
            let description = entry["Description"].as_str().unwrap_or_default().to_owned();
            let raw_code = raw_codes.get(&description.to_lowercase()).cloned().unwrap_or_default();
            let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
            let writes = parse_writes(entry);
            let encoded_gg = if is_patch && raw_code.is_empty() {
                writes.first().and_then(|w| explicit_codec.and_then(|c| runtime.cheat_encode(c, w.address as i32, w.value).ok().flatten()))
            } else {
                None
            };
            let display_code = if !raw_code.is_empty() { raw_code.clone() } else { encoded_gg.unwrap_or_else(|| format_entry_code(entry, system_id, &writes)) };
            let decoded = format_decoded_line(entry, system_id, &writes);
            ChtEntry {
                description,
                raw_code,
                badge: if is_patch { "ROM Patch".to_owned() } else { "Live RAM".to_owned() },
                is_live_ram: !is_patch,
                display_code,
                decoded,
                entry: entry.clone(),
            }
        })
        .collect())
}

pub(super) fn parse_cht_raw_codes(text: &str) -> HashMap<String, String> {
    let mut fields: HashMap<String, String> = HashMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let val = v.trim();
        let unquoted = val.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(val);
        fields.insert(k.trim().to_ascii_lowercase(), unquoted.to_owned());
    }
    let count = fields.get("cheats").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
    let mut out = HashMap::new();
    for i in 0..count {
        let desc = fields.get(&format!("cheat{i}_desc")).map(String::as_str).unwrap_or("");
        let code = fields.get(&format!("cheat{i}_code")).map(String::as_str).unwrap_or("");
        if !desc.is_empty() && !code.is_empty() {
            out.insert(desc.to_ascii_lowercase(), code.to_owned());
        }
    }
    out
}

fn parse_hex_u32(val: &Value) -> u32 {
    match val {
        Value::String(s) => {
            let trimmed = s.trim().trim_start_matches("0x").trim_start_matches("0X").trim_start_matches('$');
            u32::from_str_radix(trimmed, 16).unwrap_or(0)
        }
        Value::Number(n) => n.as_u64().unwrap_or(0) as u32,
        _ => 0,
    }
}

pub(super) fn parse_writes(entry: &Value) -> Vec<NormWrite> {
    let mut out = Vec::new();
    if let Some(arr) = entry["Writes"].as_array() {
        for w in arr {
            let address = parse_hex_u32(&w["Address"]);
            let value = parse_hex_u32(&w["Value"]);
            let space = w["Space"].as_str().unwrap_or_default().to_owned();
            let width = w["Width"].as_i64().unwrap_or(1).clamp(1, 4) as i32;
            out.push(NormWrite { space, address, value, width });
        }
    }
    if out.is_empty() && (entry.get("Address").is_some() || entry.get("Value").is_some()) {
        out.push(NormWrite {
            space: entry["Space"].as_str().unwrap_or_default().to_owned(),
            address: parse_hex_u32(&entry["Address"]),
            value: parse_hex_u32(&entry["Value"]),
            width: 1,
        });
    }
    out
}

fn display_address(w: &NormWrite, system_id: &str) -> (String, u32) {
    if system_id == "snes" && w.space.eq_ignore_ascii_case("WRAM") && w.address < 0x02_0000 {
        ("WRAM".to_owned(), 0x7E_0000 + w.address)
    } else if system_id == "snes" && w.space.eq_ignore_ascii_case("CpuBus") && (0x7E_0000..=0x7F_FFFF).contains(&w.address) {
        ("WRAM".to_owned(), w.address)
    } else {
        let space = if w.space.is_empty() { "ROM".to_owned() } else { w.space.clone() };
        (space, w.address)
    }
}

pub(super) fn format_entry_code(entry: &Value, system_id: &str, writes: &[NormWrite]) -> String {
    let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
    let Some(w) = writes.first() else { return "\u{2014}".to_owned() };
    let val_digits = (w.width as usize * 2).max(2);
    if is_patch {
        return format!("${:06X}:{:0val_digits$X}", w.address, w.value);
    }
    let (_, addr) = display_address(w, system_id);
    let addr_digits = if addr > 0xFFFF { 6 } else { 4 };
    if writes.len() > 1 {
        format!("{:0addr_digits$X}:{:0val_digits$X} +{}", addr, w.value, writes.len() - 1)
    } else {
        format!("{:0addr_digits$X}:{:0val_digits$X}", addr, w.value)
    }
}

fn primary_write_summary(entry: &Value, system_id: &str, writes: &[NormWrite]) -> Option<(bool, String, String, String)> {
    let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
    let w = writes.first()?;
    let val_digits = (w.width as usize * 2).max(2);
    let (space, addr) = display_address(w, system_id);
    let addr_digits = if addr > 0xFFFF { 6 } else { 4 };
    Some((is_patch, space, format!("{addr:0addr_digits$X}"), format!("{:0val_digits$X}", w.value)))
}

fn format_decoded_line(entry: &Value, system_id: &str, writes: &[NormWrite]) -> String {
    let Some((is_patch, space, addr_hex, val_hex)) = primary_write_summary(entry, system_id, writes) else { return String::new() };
    if is_patch {
        match entry["Compare"].as_str().filter(|s| !s.is_empty()) {
            Some(c) => format!("ROM ${addr_hex} \u{2190} 0x{val_hex} if 0x{c}"),
            None => format!("ROM ${addr_hex} \u{2190} 0x{val_hex} (patch)"),
        }
    } else {
        format!("{space} ${addr_hex} \u{2190} 0x{val_hex} / frame")
    }
}

fn describe_writes(entry: &Value, system_id: &str, writes: &[NormWrite]) -> String {
    let Some((is_patch, space, addr_hex, val_hex)) = primary_write_summary(entry, system_id, writes) else { return String::new() };
    if is_patch {
        format!("Patches cartridge byte ${addr_hex} to 0x{val_hex}.")
    } else if writes.len() > 1 {
        format!("Writes {} {space} addresses each frame, starting at ${addr_hex}.", writes.len())
    } else {
        format!("Writes 0x{val_hex} to {space} ${addr_hex} each frame.")
    }
}

pub(super) fn write_sig(entry: &Value, writes: &[NormWrite]) -> (bool, Vec<(String, u32, u32, i32)>) {
    let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
    let sig = writes.iter().map(|w| (w.space.to_ascii_lowercase(), w.address, w.value, w.width)).collect();
    (is_patch, sig)
}

pub(super) fn resolve_game_cheats(game: &EclipseGame) -> Vec<ResolvedCheat> {
    let mut db_by_sig: BTreeMap<(bool, Vec<(String, u32, u32, i32)>), &ChtEntry> = BTreeMap::new();
    let mut db_by_desc: HashMap<String, &ChtEntry> = HashMap::new();
    for cht in &game.cht_entries {
        let cht_writes = parse_writes(&cht.entry);
        db_by_sig.insert(write_sig(&cht.entry, &cht_writes), cht);
        db_by_desc.insert(cht.description.trim().to_ascii_lowercase(), cht);
    }
    let Some(list) = game.list.as_ref() else { return Vec::new() };
    list.entries()
        .iter()
        .enumerate()
        .map(|(orig_index, entry)| {
            let name = entry["Description"].as_str().unwrap_or_default().to_owned();
            let on = entry["Enabled"].as_bool() == Some(true);
            let is_patch = entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch"));
            let writes = parse_writes(entry);
            let sig = write_sig(entry, &writes);
            let matched = db_by_sig.get(&sig).copied().or_else(|| db_by_desc.get(&name.trim().to_ascii_lowercase()).copied());
            let from_db = matched.is_some();
            let code = matched.map(|c| c.display_code.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| format_entry_code(entry, &game.console_id, &writes));
            let decoded = format_decoded_line(entry, &game.console_id, &writes);
            let desc = describe_writes(entry, &game.console_id, &writes);
            let state_tag = format!("{} \u{00B7} {}", if on { "ON" } else { "OFF" }, if is_patch { "ROM PATCH" } else { "RAM POKE" });
            ResolvedCheat {
                orig_index,
                name,
                desc,
                on,
                is_live_ram: !is_patch,
                badge: if is_patch { "ROM Patch".to_owned() } else { "Live RAM".to_owned() },
                state_tag,
                code,
                decoded,
                from_db,
                writes,
            }
        })
        .collect()
}

/// Validates and parses user-entered description and code into a Galaxia `CheatFileEntry`.
pub fn parse_user_cheat(platform: &Platform, game: &EclipseGame, desc: &str, raw_code: &str) -> Result<Value, String> {
    let desc = desc.trim();
    if desc.is_empty() {
        return Err("Enter a description for the cheat.".to_owned());
    }
    let normalized_lines: String = raw_code
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("+");
    let code = normalized_lines.trim();
    if code.is_empty() {
        return Err("Enter a cheat code.".to_owned());
    }
    let try_parse = |candidate: &str| -> Option<Value> {
        let text = format!("cheats = 1\ncheat0_desc = \"{}\"\ncheat0_code = \"{candidate}\"\ncheat0_enable = true\n", desc.replace('"', "\\\""));
        let parsed = platform.cheats_parse(&json!({ "text": text, "system": game.console_id })).ok()?;
        parsed["file"]["Cheats"].as_array().and_then(|a| a.first()).cloned()
    };
    if let Some(entry) = try_parse(code) {
        return Ok(entry);
    }
    // Strip colons/spaces across `+`-separated parts for codecs such as `snes.par` that accept 8 bare hex digits (`7E00F2:04` -> `7E00F204`).
    if code.contains(':') {
        let compact: String = code
            .split('+')
            .map(|p| p.chars().filter(|c| !c.is_whitespace() && *c != ':').collect::<String>())
            .collect::<Vec<_>>()
            .join("+");
        if let Some(entry) = try_parse(&compact) {
            return Ok(entry);
        }
        // Fallback explicit hex `ADDR:VALUE` write on systems that expose a cheat write space.
        if let Some(entry) = parse_explicit_colon_code(game, desc, code) {
            return Ok(entry);
        }
    }
    Err(format!("'{code}' is not a valid cheat code for {}.", game.console_name))
}

pub(super) fn parse_explicit_colon_code(game: &EclipseGame, desc: &str, code: &str) -> Option<Value> {
    let mut writes = Vec::new();
    for part in code.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        let (addr_s, val_s) = part.split_once(':')?;
        let addr_s = addr_s.trim().trim_start_matches("0x").trim_start_matches("0X").trim_start_matches('$');
        let val_s = val_s.trim().trim_start_matches("0x").trim_start_matches("0X");
        if addr_s.is_empty() || val_s.is_empty() || addr_s.len() > 8 || val_s.len() > 8 {
            return None;
        }
        if !addr_s.chars().all(|c| c.is_ascii_hexdigit()) || !val_s.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let addr = u32::from_str_radix(addr_s, 16).ok()?;
        let val = u32::from_str_radix(val_s, 16).ok()?;
        let width_digits = if val > 0xFFFF { 8 } else if val > 0xFF { 4 } else { 2 };
        let width = width_digits / 2;
        writes.push(json!({
            "Space": game.default_space,
            "Address": format!("{addr:06X}"),
            "Value": format!("{val:0width_digits$X}"),
            "Width": width,
            "Type": "Set",
        }));
    }
    (!writes.is_empty()).then(|| json!({ "Kind": "RamPoke", "Description": desc, "Enabled": true, "Writes": writes }))
}

/// Converts Galaxia `CheatFile` entries into the lowercase integer schema `emusen_cheats_write` expects.
pub fn entries_to_cht_write_request(entries: &[Value]) -> Result<Value, String> {
    let mut out = Vec::with_capacity(entries.len());
    for (idx, entry) in entries.iter().enumerate() {
        let desc = entry["Description"].as_str().unwrap_or("").to_owned();
        let enabled = entry["Enabled"].as_bool().unwrap_or(false);
        let kind = if entry["Kind"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("RomPatch")) {
            "RomPatch"
        } else {
            "RamPoke"
        };
        let flat_fallback = [entry.clone()];
        let writes_in: &[Value] = match entry["Writes"].as_array() {
            Some(arr) if !arr.is_empty() => arr.as_slice(),
            _ if entry.get("Address").is_some() || entry.get("Value").is_some() => &flat_fallback,
            _ => continue,
        };
        let mut writes = Vec::with_capacity(writes_in.len());
        for w in writes_in {
            let parse_hex_i64 = |field: &str, default: i64| -> Result<i64, String> {
                match &w[field] {
                    Value::Number(n) => n.as_i64().ok_or_else(|| format!("cheat #{idx} {field} out of range")),
                    Value::String(s) => {
                        let clean = s.trim().trim_start_matches("0x").trim_start_matches("0X").trim_start_matches('$');
                        if clean.is_empty() {
                            Ok(default)
                        } else {
                            i64::from_str_radix(clean, 16).map_err(|e| format!("cheat #{idx} invalid hex {field} '{s}': {e}"))
                        }
                    }
                    _ => Ok(default),
                }
            };
            let op_idx: i64 = match &w["Type"] {
                Value::Number(n) => n.as_i64().filter(|v| (0..=6).contains(v)).ok_or_else(|| format!("cheat #{idx} unsupported write Type '{n}'"))?,
                Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                    "" | "set" | "0" => 0,
                    "increase" | "1" => 1,
                    "decrease" | "2" => 2,
                    "ifequal" | "3" => 3,
                    "ifnotequal" | "4" => 4,
                    "ifless" | "5" => 5,
                    "ifgreater" | "6" => 6,
                    other => return Err(format!("cheat #{idx} unsupported write Type '{other}'")),
                },
                _ => 0,
            };
            writes.push(json!({
                "space": w["Space"].as_str().filter(|s| !s.is_empty()).unwrap_or("CpuBus"),
                "address": parse_hex_i64("Address", 0)?,
                "value": parse_hex_i64("Value", 0)?,
                "width": w["Width"].as_i64().unwrap_or(1),
                "type": op_idx,
                "bit": w.get("BitPosition").or_else(|| w.get("Bit")).and_then(Value::as_i64),
                "big_endian": w["BigEndian"].as_bool().unwrap_or(false),
                "repeat": w["RepeatCount"].as_i64().or_else(|| w["Repeat"].as_i64()).unwrap_or(1),
                "repeat_address": parse_hex_i64("RepeatAddAddress", 0)?,
                "repeat_value": parse_hex_i64("RepeatAddValue", 0)?,
            }));
        }
        if !writes.is_empty() {
            out.push(json!({
                "desc": desc,
                "enabled": enabled,
                "kind": kind,
                "writes": writes,
            }));
        }
    }
    Ok(json!({ "cheats": out }))
}

pub(super) fn find_conflicts(focused: &ResolvedCheat, all: &[ResolvedCheat]) -> Vec<String> {
    let mut names = Vec::new();
    for other in all {
        if other.orig_index == focused.orig_index {
            continue;
        }
        let collides = focused.writes.iter().any(|fw| {
            other
                .writes
                .iter()
                .any(|ow| fw.address == ow.address && fw.space.eq_ignore_ascii_case(&ow.space))
        });
        if collides && !names.iter().any(|n| n == &other.name) {
            names.push(other.name.clone());
        }
    }
    names
}

pub(super) fn resolve_game_cheats_name(game: Option<&EclipseGame>, orig_idx: usize) -> String {
    game.and_then(|g| g.list.as_ref())
        .and_then(|l| l.entries().get(orig_idx))
        .and_then(|e| e["Description"].as_str())
        .unwrap_or("This cheat")
        .to_owned()
}
