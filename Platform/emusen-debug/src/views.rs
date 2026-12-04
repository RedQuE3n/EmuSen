//! The chips' own views: `tile`, `tilemap`, `sprites`, `pal`, `channels` and `mute`. The core decodes; the command
//! formats (EmuSen_Debugging_Tools_Reference_v5.md §3.1a).

use crate::memory::find;
use crate::{core_name, session, Run};
use dianash_module::{Answer, Call};
use emusen_session_service::words::{parse_hex, split_common_flags};
use emusen_session_service::Record;
use serde_json::Value;

/// A .NET `bool` as text.
fn boolean(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}

pub fn tile(call: &Call, parts: &[String]) -> Run {
    if parts.len() < 4 {
        return Ok(Answer::ok("Usage: tile <space> <addr> <bpp>"));
    }
    let session = session(call)?;
    let space = find(&session, &parts[1])?;
    let addr = parse_hex(&parts[2])?;
    let bpp = parse_hex(&parts[3])?;
    let pixels = session.tile_pixels(&space.name, addr as u32, bpp as u32)?;
    if pixels.len() < 64 {
        return Ok(Answer::fail(format!("{} decodes no tiles, so there is nothing to draw - see `man tile`.", core_name(&session)?)));
    }
    let mut out = format!("{} @ 0x{addr:X}, {bpp}bpp tile:\n", space.name);
    for row in 0..8 {
        out += "  ";
        for col in 0..8 {
            let value = pixels[row * 8 + col];
            if value == 0 {
                out += if bpp == 8 { ". " } else { "." };
            } else if bpp == 8 {
                out += &format!("{value:02X}");
            } else {
                out += &format!("{value:X}");
            }
            out.push(' ');
        }
        out.push('\n');
    }
    Ok(Answer::ok(out.trim_end()))
}

pub fn tilemap(call: &Call, parts: &[String]) -> Run {
    let session = session(call)?;
    if parts.len() < 5 {
        return Ok(Answer::ok(crate::COMMANDS.iter().find(|(n, _, _)| *n == "tilemap").map_or("", |c| c.2)));
    }
    let space = find(&session, &parts[1])?;
    let addr = parse_hex(&parts[2])?;
    let cols = parse_hex(&parts[3])?;
    let rows = parse_hex(&parts[4])?;
    let stride = session.info()?.int("tilemap_entry_stride") as i32;
    if rows > 0 && cols < 0 {
        return Err("Specified argument was out of the range of valid values. (Parameter 'count')".to_string());
    }
    let mut out = String::new();
    for row in 0..rows.max(0) {
        let mut cells = Vec::new();
        for col in 0..cols.max(0) {
            let at = addr.wrapping_add(row.wrapping_mul(cols).wrapping_add(col).wrapping_mul(stride));
            cells.push(session.tilemap_entry(&space.name, at as u32)?.text("text"));
        }
        out += &cells.join(" ");
        out.push('\n');
    }
    Ok(Answer::ok(out.trim_end_matches('\n')))
}

pub fn sprites(call: &Call, parts: &[String]) -> Run {
    let (_, flags) = split_common_flags(&parts[1..])?;
    let session = session(call)?;
    let sprites = session.sprites()?;
    if flags.json {
        return Ok(Answer::ok(sprites.to_string()));
    }
    let list = sprites.list("sprites");
    let mut out = format!("{} active sprite(s):\n", list.len());
    for s in list {
        let mut extra = String::new();
        if let Some(addr) = s.optional_int("oam_addr") {
            let sp = s.optional_text("oam_space").unwrap_or_default();
            if sp.is_empty() {
                extra += &format!(" oam=0x{addr:04X}");
            } else {
                extra += &format!(" oam={sp}:0x{addr:04X}");
            }
        }
        if let Some(addr) = s.optional_int("tile_addr") {
            let sp = s.optional_text("tile_space").unwrap_or_default();
            if sp.is_empty() {
                extra += &format!(" tile_addr=0x{addr:04X}");
            } else {
                extra += &format!(" tile_addr={sp}:0x{addr:04X}");
            }
        }
        out += &format!(
            "  #{}: x={} y={} {}x{} tile=0x{:03X} pal={} pri={} flipX={} flipY={}{extra}\n",
            s.int("index"),
            s.int("x"),
            s.int("y"),
            s.int("width"),
            s.int("height"),
            s.int("tile") as i32,
            s.int("palette"),
            s.int("priority"),
            boolean(s.flag("flip_x")),
            boolean(s.flag("flip_y"))
        );
    }
    Ok(Answer::ok(out.trim_end()))
}

pub fn pal(call: &Call, parts: &[String]) -> Run {
    let session = session(call)?;
    let palettes = session.palettes()?;
    let wanted = if parts.len() >= 2 { Some(i64::from(parse_hex(&parts[1])?)) } else { None };
    let mut out = String::new();
    for p in palettes.items().iter().filter(|p| wanted.is_none_or(|w| p.int("index") == w)) {
        let colors: Vec<String> = p
            .list("colors")
            .iter()
            .map(|c| {
                let rgb: Vec<i64> = c.items().iter().filter_map(emusen_session_service::number).collect();
                format!("{:02X}{:02X}{:02X}", rgb.first().copied().unwrap_or(0), rgb.get(1).copied().unwrap_or(0), rgb.get(2).copied().unwrap_or(0))
            })
            .collect();
        out += &format!("pal {}: {}\n", format!("{:>2}", p.int("index").to_string()), colors.join(" "));
    }
    Ok(Answer::ok(out.trim_end()))
}

pub fn channels(call: &Call) -> Run {
    let session = session(call)?;
    let channels = session.audio_channels()?;
    if channels.items().is_empty() {
        return Ok(Answer::ok("(this core reports no audio channels)"));
    }
    let mut out = String::new();
    for c in channels.items() {
        out += &format!(
            "[{}] {} active={} level={} muted={} {}\n",
            c.int("index"),
            format!("{:<8}", c.text("name")),
            format!("{:<5}", boolean(c.flag("active"))),
            format!("{:>3}", c.int("level").to_string()),
            format!("{:<5}", boolean(c.flag("muted"))),
            c.text("info")
        );
    }
    Ok(Answer::ok(out.trim_end_matches('\n')))
}

pub fn mute(call: &Call, parts: &[String]) -> Run {
    let session = session(call)?;
    let usage = crate::COMMANDS.iter().find(|(n, _, _)| *n == "mute").map_or("", |c| c.2);
    if parts.len() < 3 {
        return Ok(Answer::ok(usage));
    }
    let Some(index) = parts[1].trim().parse::<i32>().ok() else { return Ok(Answer::ok(usage)) };
    let on = parts[2].eq_ignore_ascii_case("on");
    session.set_channel_muted(index as u32, on)?;
    Ok(Answer::ok(format!("Channel {index} {}.", if on { "muted" } else { "unmuted" })))
}

pub fn debugcaps(call: &Call, parts: &[String]) -> Run {
    let (_, flags) = split_common_flags(&parts[1..])?;
    let session = session(call)?;
    let caps = session.debug_caps()?;
    if flags.json {
        return Ok(Answer::ok(caps.to_string()));
    }
    let tile_spaces: Vec<&str> = caps.list("tile_spaces").iter().filter_map(Value::as_str).collect();
    let bpps: Vec<String> = caps.list("tile_bpps").iter().filter_map(emusen_session_service::number).map(|n| n.to_string()).collect();
    let mut out = format!(
        "Architecture: {}  System: {}\nTile spaces: {}  BPPs: {}\nTilemap layers: {}  OAM addr: {}  Tile addr: {}\n",
        caps.text("architecture"),
        caps.text("system"),
        if tile_spaces.is_empty() { "(none)".to_owned() } else { tile_spaces.join(", ") },
        if bpps.is_empty() { "(none)".to_owned() } else { bpps.join(", ") },
        caps.int("tilemap_layers"),
        if caps.flag("has_oam_addr") { "yes" } else { "no" },
        if caps.flag("has_tile_addr") { "yes" } else { "no" },
    );
    let views = caps.list("gfx_views");
    if caps.field("can_trace").is_some() {
        out += &format!(
            "v1.7 caps: setreg={} disasm_ex={} trace={} hw_events={} cdl={} mmio={} tilemaps_rgba={}\n",
            if caps.flag("can_set_register") { "yes" } else { "no" },
            if caps.flag("can_disassemble_ex") { "yes" } else { "no" },
            if caps.flag("can_trace") { "yes" } else { "no" },
            if caps.flag("can_hw_events") { "yes" } else { "no" },
            if caps.flag("can_cdl") { "yes" } else { "no" },
            if caps.flag("has_mmio_schema") { "yes" } else { "no" },
            if caps.flag("has_rendered_tilemaps") { "yes" } else { "no" },
        );
    }
    if views.is_empty() {
        out += "Gfx views: (none)";
    } else {
        out += "Gfx views:\n";
        for v in views {
            let space = v.text("space");
            let space_part = if space.is_empty() { String::new() } else { format!(", space={space}") };
            out += &format!("  {:<12} ({}, {}x{}{}) - {}\n", v.text("id"), v.text("kind"), v.int("width"), v.int("height"), space_part, v.text("label"));
        }
    }
    Ok(Answer::ok(out.trim_end()))
}

pub fn tilemaps(call: &Call, parts: &[String]) -> Run {
    let (pos, flags) = split_common_flags(&parts[1..])?;
    let session = session(call)?;
    let layers = session.tilemap_layers()?;
    let list = layers.items();
    if let Some(wanted) = pos.first() {
        let layer = wanted
            .parse::<usize>()
            .ok()
            .and_then(|idx| list.iter().find(|l| l.int("index") as usize == idx))
            .or_else(|| list.iter().find(|l| l.text("name").eq_ignore_ascii_case(wanted)))
            .ok_or_else(|| format!("No tilemap layer matching '{wanted}'."))?;
        if flags.json {
            return Ok(Answer::ok(layer.to_string()));
        }
        let cols = layer.int("cols").max(1) as usize;
        let rows = layer.int("rows").max(1) as usize;
        let mut out = format!(
            "[{}] {}  {} @ 0x{:04X}  {}x{}  {}bpp  scroll=({},{})  {}\n",
            layer.int("index"),
            layer.text("name"),
            layer.text("space"),
            layer.int("base_addr"),
            cols,
            rows,
            layer.int("bpp"),
            layer.int("scroll_x"),
            layer.int("scroll_y"),
            if layer.flag("enabled") { "enabled" } else { "disabled" }
        );
        let entries = layer.list("entries");
        for r in 0..rows.min(16) {
            let mut row_cells = Vec::new();
            for c in 0..cols.min(16) {
                if let Some(e) = entries.get(r * cols + c) {
                    row_cells.push(format!("{:03X}p{}", e.int("tile"), e.int("palette")));
                }
            }
            if !row_cells.is_empty() {
                out += &format!("  {:02}: {}\n", r, row_cells.join(" "));
            }
        }
        return Ok(Answer::ok(out.trim_end()));
    }
    if flags.json {
        return Ok(Answer::ok(layers.to_string()));
    }
    if list.is_empty() {
        return Ok(Answer::ok("(no tilemap layers exposed)"));
    }
    let mut out = format!("{} tilemap layer(s):\n", list.len());
    for l in list {
        out += &format!(
            "  [{}] {:<12} {} @ 0x{:04X}  {}x{}  {}bpp  scroll=({},{})  {}\n",
            l.int("index"),
            l.text("name"),
            l.text("space"),
            l.int("base_addr"),
            l.int("cols"),
            l.int("rows"),
            l.int("bpp"),
            l.int("scroll_x"),
            l.int("scroll_y"),
            if l.flag("enabled") { "enabled" } else { "disabled" }
        );
    }
    Ok(Answer::ok(out.trim_end()))
}

pub fn gfxview(call: &Call, parts: &[String]) -> Run {
    let (pos, flags) = split_common_flags(&parts[1..])?;
    let session = session(call)?;
    if pos.is_empty() {
        let caps = session.debug_caps()?;
        let views = caps.list("gfx_views");
        if flags.json {
            return Ok(Answer::ok(Value::Array(views.to_vec()).to_string()));
        }
        if views.is_empty() {
            return Ok(Answer::ok("(no gfx views exposed)"));
        }
        let mut out = format!("{} gfx view(s):\n", views.len());
        for v in views {
            out += &format!("  {:<12} {}  {}x{}  {}\n", v.text("id"), v.text("kind"), v.int("width"), v.int("height"), v.text("label"));
        }
        return Ok(Answer::ok(out.trim_end()));
    }
    let view_id = &pos[0];
    let raw = session.gfx_view(view_id)?;
    if let Ok(doc) = serde_json::from_slice::<Value>(&raw) {
        if flags.json {
            return Ok(Answer::ok(doc.to_string()));
        }
        let mut out = format!("{} ({})\n", doc.text("title"), doc.text("summary"));
        for e in doc.list("entries") {
            out += &format!(
                "  #{:<3} {}:0x{:06X}  {} {:<14} {}\n",
                e.int("index"),
                e.text("space"),
                e.int("addr"),
                e.text("opcode"),
                e.text("name"),
                e.text("details")
            );
        }
        return Ok(Answer::ok(out.trim_end()));
    }
    if raw.len() >= 8 {
        let w = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        let h = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
        if flags.json {
            return Ok(Answer::ok(serde_json::json!({"view": view_id, "kind": "image", "width": w, "height": h, "bytes": raw.len() - 8}).to_string()));
        }
        return Ok(Answer::ok(format!("{view_id}: {w}x{h} RGBA8888 ({} bytes)", raw.len() - 8)));
    }
    Ok(Answer::ok(format!("{view_id}: {} bytes", raw.len())))
}

pub fn mmio(call: &Call, parts: &[String]) -> Run {
    let (pos, flags) = split_common_flags(&parts[1..])?;
    let session = session(call)?;
    let group = pos.first().map(String::as_str);
    let doc = session.mmio_registers(group)?;
    if flags.json {
        return Ok(Answer::ok(doc.to_string()));
    }
    let regs = doc.list("registers");
    if regs.is_empty() {
        let groups: Vec<&str> = doc.list("groups").iter().filter_map(Value::as_str).collect();
        return Ok(Answer::ok(if groups.is_empty() {
            format!("No MMIO schema defined for '{}'.", doc.text("system"))
        } else {
            format!("No MMIO registers matched. Available groups: {}", groups.join(", "))
        }));
    }
    let mut out = format!("{} MMIO registers ({}):\n", doc.text("system").to_uppercase(), regs.len());
    let mut cur_group = String::new();
    for r in regs {
        let g = r.text("group");
        if g != cur_group {
            cur_group = g;
            out += &format!("[{cur_group}]\n");
        }
        let bits = r.int("bits").max(8);
        let digits = ((bits + 3) / 4) as usize;
        let val = r.field("value").and_then(Value::as_u64).unwrap_or(0);
        let status = if r.flag("available") { format!("0x{val:0digits$X}") } else { "(unavailable)".to_string() };
        out += &format!("  {:<10} {:<10} {}  [{}]\n", r.text("addr_text"), r.text("name"), status, r.text("label"));
        if r.flag("available") {
            for f in r.list("fields") {
                let msb = f.int("msb");
                let lsb = f.int("lsb");
                let range = if msb == lsb { format!("b{msb}") } else { format!("b{msb}:{lsb}") };
                out += &format!("      {:<6} {:<24} = {}\n", range, f.text("name"), f.text("text"));
            }
        }
    }
    Ok(Answer::ok(out.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use emusen_dianash::shell::{Config, Shell, Submitted};
    use emusen_session_service::abi::{self, emusen_session_v1};
    use std::ffi::c_void;

    unsafe extern "C" fn mock_info(_: *mut c_void, _: u32, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"id":1,"engine":"TestCore","system":"psx","byte_order":"little","frame":10,"capabilities":[]}"#, o, l) }
    }
    unsafe extern "C" fn mock_sprites(_: *mut c_void, _: u32, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"max":64,"sprites":[{"index":0,"x":12,"y":34,"width":8,"height":8,"tile":5,"palette":1,"priority":1,"flip_x":false,"flip_y":false,"oam_addr":0,"oam_space":"OAM","tile_addr":80,"tile_space":"CHR"}]}"#, o, l) }
    }
    unsafe extern "C" fn mock_caps(_: *mut c_void, _: u32, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"architecture":"vram3d","system":"psx","tile_spaces":[],"tile_bpps":[],"tilemap_layers":0,"has_oam_addr":false,"has_tile_addr":false,"gfx_views":[{"id":"ps1_vram","label":"PS1 VRAM (1024x512)","kind":"image","width":1024,"height":512,"space":"VRAM"},{"id":"ps1_gp0_ot","label":"GP0 Ordering Table","kind":"commands","width":0,"height":0,"space":"RAM"}]}"#, o, l) }
    }
    unsafe extern "C" fn mock_tilemaps(_: *mut c_void, _: u32, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"[{"index":0,"name":"BG1","space":"VRAM","base_addr":0,"cols":32,"rows":32,"bpp":4,"stride":2,"scroll_x":4,"scroll_y":8,"enabled":true,"tile_base":0,"entries":[{"col":0,"row":0,"addr":0,"tile":3,"palette":2,"flip_x":false,"flip_y":false,"priority":false,"raw":2051}]}]"#, o, l) }
    }
    unsafe extern "C" fn mock_gfx(_: *mut c_void, _: u32, v: *const u8, vl: usize, o: *mut u8, l: usize) -> i64 {
        let view = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(v, vl)) };
        match view {
            "ps1_vram" => unsafe { abi::copy_answer(&[2, 0, 0, 0, 1, 0, 0, 0, 255, 0, 0, 255, 0, 255, 0, 255], o, l) },
            "ps1_gp0_ot" => unsafe { abi::copy_answer(br#"{"view":"ps1_gp0_ot","title":"PS1 GP0 Ordering Table","summary":"1 packet","entries":[{"index":0,"addr":256,"space":"RAM","opcode":"0x20","name":"TRI","details":"rgb=0x8000FF"}]}"#, o, l) },
            _ => abi::status::ABSENT as i64,
        }
    }

    unsafe extern "C" fn mock_mmio(_: *mut c_void, _: u32, _: *const u8, _: usize, o: *mut u8, l: usize) -> i64 {
        unsafe {
            abi::copy_answer(
                br#"{"system":"nes","groups":["PPU"],"registers":[{"group":"PPU","address":8192,"addr_text":"$2000","name":"PPUCTRL","label":"PPU Control","bits":8,"access":"wo","value":128,"available":true,"unit_id":256,"unit_name":"PPU","unit_reg":"PPUCTRL","writable":true,"fields":[{"name":"NMI Enable","msb":7,"lsb":7,"raw":1,"text":"On","kind":"bool"}]}]}"#,
                o,
                l,
            )
        }
    }
    unsafe extern "C" fn mock_spaces(_: *mut c_void, _: u32, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"[{"name":"RAM","size":256,"writable":true,"side_effects":false,"byte_order":"little"}]"#, o, l) }
    }
    unsafe extern "C" fn mock_search(_: *mut c_void, _: u32, _: *const u8, _: usize, o: *mut u8, l: usize) -> i64 {
        unsafe { abi::copy_answer(br#"{"space":"RAM","total_matches":1,"truncated":false,"matches":[{"address":32,"bytes":[169,15],"preview":"A9 0F","context":"A9 0F"}]}"#, o, l) }
    }

    #[test]
    fn debugcaps_tilemaps_gfxview_sprites_mmio_and_mem_find_work_in_shell() {
        let mut table = abi::blank_table();
        table.info = Some(mock_info);
        table.spaces = Some(mock_spaces);
        table.sprites = Some(mock_sprites);
        table.debug_caps = Some(mock_caps);
        table.tilemap_layers = Some(mock_tilemaps);
        table.gfx_view = Some(mock_gfx);
        table.mmio_registers = Some(mock_mmio);
        table.space_search = Some(mock_search);
        let mut sh = Shell::new(Config { sessions: false, ..Config::default() });
        sh.add_module(&crate::MODULE).unwrap();
        sh.set_service_table(abi::SERVICE, abi::MAJOR, abi::MINOR, (&table as *const emusen_session_v1).cast()).unwrap();

        assert_eq!(sh.submit(0, "debugcaps --json").unwrap(), Submitted::Done);
        let caps: Value = serde_json::from_str(&sh.take_output()).unwrap();
        assert_eq!(caps["architecture"], "vram3d");

        assert_eq!(sh.submit(0, "tilemaps 0").unwrap(), Submitted::Done);
        let tm = sh.take_output();
        assert!(tm.contains("[0] BG1") && tm.contains("003p2"), "{tm}");

        assert_eq!(sh.submit(0, "gfxview ps1_vram").unwrap(), Submitted::Done);
        assert!(sh.take_output().contains("2x1 RGBA8888"));

        assert_eq!(sh.submit(0, "gfxview ps1_gp0_ot --json").unwrap(), Submitted::Done);
        let cmd: Value = serde_json::from_str(&sh.take_output()).unwrap();
        assert_eq!(cmd["entries"][0]["opcode"], "0x20");

        assert_eq!(sh.submit(0, "sprites").unwrap(), Submitted::Done);
        let spr = sh.take_output();
        assert!(spr.contains("oam=OAM:0x0000") && spr.contains("tile_addr=CHR:0x0050"), "{spr}");

        assert_eq!(sh.submit(0, "mmio PPU").unwrap(), Submitted::Done);
        let mm = sh.take_output();
        assert!(mm.contains("PPUCTRL") && mm.contains("NMI Enable") && mm.contains("= On"), "{mm}");

        assert_eq!(sh.submit(0, "mem find RAM \"A9 0F\"").unwrap(), Submitted::Done);
        let mf = sh.take_output();
        assert!(mf.contains("1 match(es) in RAM") && mf.contains("0x000020: A9 0F"), "{mf}");
    }
}
