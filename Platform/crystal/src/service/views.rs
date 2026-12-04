//! The chip-view, expression, trace and telemetry groups and the pictures and sound read in bulk: the C#
//! `SessionService.Views` but its cheats, over the debugger's views (EmuSen_DianaSh.md §9.2).

use emusen_crystal_debug::context::Set;
use emusen_crystal_debug::views;
use emusen_native::core::sys::caps;
use emusen_session_service::abi::{status, telemetry as kind};

use super::args::Raw;
use super::machine::{dm, map_core_status};
use super::{Answer, Call, int32, not_supported, processor_of, refused, registers_json, space};
use crate::json::Json;

/// `[{"index","general","hdma","control","destination","destination_name","source","size","hdma_active","table",…}]`.
pub fn dma_channels(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        let channels = m.map(|m| d.dma_channels(m)).unwrap_or_default();
        let mut j = Json::new();
        j.begin_array();
        for x in channels {
            j.begin_object().int("index", x.0 as i64).bool("general", x.1).bool("hdma", x.2).int("control", x.3 as i64).int("destination", x.4 as i64);
            j.str_or_null("destination_name", d.name_dma_destination(x.4).as_deref()).u64("source", x.5 as u32 as u64).int("size", x.6 as i64);
            j.bool("hdma_active", x.7).int("table", x.8 as i64).int("line_counter", x.9 as i64).int("indirect", x.10 as i64).end_object();
        }
        j.end_array();
        Ok(j.finish().into_bytes())
    })
}

/// `EMUSEN_SESSION_DMA_LOG_*`: no generic engine records its transfers.
pub fn dma_log_op(c: &Call, raw: Raw) -> Answer<Vec<u8>> {
    c.gated(|_, _| {
        raw.bytes()?;
        c.target()?;
        Err(not_supported("This core does not record DMA transfers."))
    })
}

/// `EMUSEN_SESSION_FLOW_*`: no generic engine watches a coprocessor's register window.
pub fn register_flow_op(c: &Call, raw: Raw) -> Answer<Vec<u8>> {
    c.gated(|_, _| {
        raw.bytes()?;
        c.target()?;
        Err(not_supported("This cartridge has no coprocessor register window to watch."))
    })
}

/// No generic engine keeps a coprocessor's register history.
pub fn coprocessor_history(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    Err(not_supported("This core does not keep coprocessor register history."))
}

/// Decodes a resolved interrupt vector target from raw bus bytes.
fn decode_vector_target_bytes(system: &str, bytes: &[u8], address: i32, width: i32, big_endian: bool) -> Option<u64> {
    if matches!(system, "gb" | "gbc") {
        let b0 = bytes.first().copied().unwrap_or(0);
        let b1 = bytes.get(1).copied().unwrap_or(0);
        let b2 = bytes.get(2).copied().unwrap_or(0);
        return Some(if b0 == 0xC3 { u64::from(u16::from_le_bytes([b1, b2])) } else { address as u32 as u64 });
    }
    let w = usize::try_from(width).ok()?.clamp(1, 4);
    let slice = bytes.get(..w)?;
    Some(if big_endian {
        slice.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b))
    } else {
        slice.iter().enumerate().fold(0u64, |acc, (i, &b)| acc | (u64::from(b) << (8 * i)))
    })
}

/// Resolves one interrupt vector target address from the main bus space.
fn resolve_vector_target(
    d: &mut emusen_crystal_debug::Debugger,
    m: &mut emusen_core_host::Machine,
    system: &str,
    bus: &str,
    address: i32,
    width: i32,
) -> Option<u64> {
    if matches!(system, "gb" | "gbc") {
        let mut op = [0u8; 3];
        d.space_read_bulk(m, bus, address, &mut op);
        return decode_vector_target_bytes(system, &op, address, width, false);
    }
    let w = usize::try_from(width).ok()?.clamp(1, 4);
    let mut buf = [0u8; 4];
    d.space_read_bulk(m, bus, address, &mut buf[..w]);
    let big = d.space_big_endian(bus);
    decode_vector_target_bytes(system, &buf[..w], address, width, big)
}

/// `[{"name","address","width","mode","target"}]`: each vector's pointer address and resolved target.
pub fn vectors(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let system = e.debug.d.info().system.clone();
        let (d, mut m) = dm(e);
        let bus = m.as_deref().and_then(|m| {
            let spaces = d.spaces(m);
            d.processors()
                .first()
                .and_then(|p| p.code_space.clone())
                .filter(|name| spaces.iter().any(|s| s.name.eq_ignore_ascii_case(name)))
                .or_else(|| find_space(&spaces, &["CpuBus", "BUS", "Z80BUS", "M68KBUS", "R3000BUS"]).map(|s| s.name.clone()))
                .or_else(|| spaces.first().map(|s| s.name.clone()))
        });
        let entries = d.interrupt_vectors();
        let mut j = Json::new();
        j.begin_array();
        for v in entries {
            let target = match (&mut m, bus.as_deref()) {
                (Some(m), Some(bus_name)) => resolve_vector_target(d, m, &system, bus_name, v.1, v.2),
                _ => None,
            };
            j.begin_object().str("name", v.0).u64("address", v.1 as u32 as u64).int("width", v.2 as i64).str("mode", v.3);
            match target {
                Some(t) => j.u64("target", t),
                None => j.null("target"),
            };
            j.end_object();
        }
        j.end_array();
        Ok(j.finish().into_bytes())
    })
}

/// `{"stride","text"}`: the pack's words for a tilemap entry.
pub fn tilemap_entry(c: &Call, name: Raw, address: u32) -> Answer<Vec<u8>> {
    let name = name.text()?;
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        let named = space(d, m.as_deref(), name)?;
        let text = m.map(|m| d.decode_tilemap_entry(m, &named, address as i32)).unwrap_or_default();
        let mut j = Json::new();
        j.begin_object().int("stride", d.tilemap_entry_stride() as i64).str("text", &text).end_object();
        Ok(j.finish().into_bytes())
    })
}

/// A tile's 64 palette indices, none where the pack decodes no tiles; a depth it refuses is a fault in its words.
pub fn tile_pixels(c: &Call, name: Raw, address: u32, bpp: u32) -> Answer<Vec<u8>> {
    let name = name.text()?;
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        let named = space(d, m.as_deref(), name)?;
        let bpp = int32(bpp as i64, "bpp")?;
        let Some(m) = m else { return Ok(Vec::new()) };
        d.decode_tile_pixels(m, &named, address as i32, bpp).map_err(|why| refused(status::FAULT, why))
    })
}

fn sprite(j: &mut Json, s: &views::Sprite, loc: Option<&emusen_systems::debug::SpriteLocation>) {
    j.begin_object().int("index", s.0 as i64).int("x", s.1 as i64).int("y", s.2 as i64).int("width", s.3 as i64).int("height", s.4 as i64);
    j.int("tile", s.5 as i64).int("palette", s.6 as i64).int("priority", s.7 as i64).bool("flip_x", s.8).bool("flip_y", s.9);
    if let Some(loc) = loc {
        if let Some(addr) = loc.oam_addr {
            j.u64("oam_addr", u64::from(addr));
        }
        if let Some(sp) = loc.oam_space.as_deref() {
            j.str("oam_space", sp);
        }
        if let Some(addr) = loc.tile_addr {
            j.u64("tile_addr", u64::from(addr));
        }
        if let Some(sp) = loc.tile_space.as_deref() {
            j.str("tile_space", sp);
        }
    }
    j.end_object();
}

fn palette(j: &mut Json, p: &views::Palette) {
    j.begin_object().int("index", p.0 as i64).key_array("colors");
    for (r, g, b) in &p.1 {
        j.begin_array().int_value(*r as i64).int_value(*g as i64).int_value(*b as i64).end_array();
    }
    j.end_array().end_object();
}

fn channel(j: &mut Json, c: &views::AudioChannel) {
    j.begin_object().int("index", c.0 as i64).str("name", &c.1).bool("active", c.2).int("level", c.3 as i64).bool("muted", c.4).str("info", &c.5).end_object();
}

fn list<T>(items: &[T], write: fn(&mut Json, &T)) -> Vec<u8> {
    let mut j = Json::new();
    j.begin_array();
    for x in items {
        write(&mut j, x);
    }
    j.end_array();
    j.finish().into_bytes()
}

/// `{"max","sprites"}`, the sprites as the last refresh copied them.
pub fn sprites(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        let (all, locs) = match m {
            Some(m) => {
                let s = d.sprites(m);
                let l = d.sprite_locations(m);
                (s, l)
            }
            None => (Vec::new(), Vec::new()),
        };
        let mut j = Json::new();
        j.begin_object().int("max", d.max_sprites() as i64).key_array("sprites");
        for s in &all {
            let loc = locs.iter().find(|l| l.index == s.0);
            sprite(&mut j, s, loc);
        }
        j.end_array().end_object();
        Ok(j.finish().into_bytes())
    })
}

pub fn palettes(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        Ok(list(&m.map(|m| d.palettes(m)).unwrap_or_default(), palette))
    })
}

pub fn audio_channels(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        Ok(list(&m.map(|m| d.audio_channels(m)).unwrap_or_default(), channel))
    })
}

/// A channel muted or let through; the channel crosses as a 32-bit pattern, read as the core's signed index.
pub fn set_channel_muted(c: &Call, channel_index: u32, muted: bool) -> Answer<i64> {
    c.change(|e, _| {
        c.target()?;
        let (d, m) = dm(e);
        if let Some(m) = m {
            d.set_channel_muted(m, channel_index as i32, muted);
        }
        Ok(0)
    })
}

/// `{"value"}` of an expression in a processor's context; PARSE with the evaluator's words.
pub fn evaluate(c: &Call, processor: u32, text: Raw) -> Answer<Vec<u8>> {
    let text = text.text()?;
    c.target()?;
    c.read(|e, _| {
        let core = e.name.clone();
        let p = processor_of(&e.debug.d, &core, processor)?;
        let (d, m) = dm(e);
        let Some(m) = m else { return Err(refused(status::NO_SESSION, "the session has no machine")) };
        let value = d.evaluate(m, p, text.unwrap_or("")).map_err(|why| refused(status::PARSE, why.message()))?;
        let mut j = Json::new();
        j.begin_object().int("value", value).end_object();
        Ok(j.finish().into_bytes())
    })
}

/// The symbols a processor's context names, those containing `filter` in any case where one is given.
pub fn symbols(c: &Call, processor: u32, filter: Raw) -> Answer<Vec<u8>> {
    let filter = filter.text()?;
    c.target()?;
    c.read(|e, _| {
        let core = e.name.clone();
        let p = processor_of(&e.debug.d, &core, processor)?;
        let (d, m) = dm(e);
        let Some(m) = m else { return Err(refused(status::NO_SESSION, "the session has no machine")) };
        let names = d.symbol_names(m, p);
        let mut j = Json::new();
        j.begin_array();
        for n in names.iter().filter(|n| filter.is_none_or(|f| n.to_uppercase().contains(&f.to_uppercase()))) {
            j.str_value(n);
        }
        j.end_array();
        Ok(j.finish().into_bytes())
    })
}

pub fn trace(c: &Call, processor: u32, count: u32) -> Answer<i64> {
    c.change(|e, _| {
        c.target()?;
        if count < 1 {
            return Err(refused(status::BAD_ARGUMENT, "Trace count must be at least 1."));
        }
        let (d, m) = dm(e);
        let Some(m) = m else { return Err(refused(status::NO_SESSION, "the session has no machine")) };
        if !m.library().claims(caps::DEBUG_TRACE) {
            if processor != 0 {
                return Err(not_supported("Only the main processor can be traced."));
            }
            return Err(not_supported("This core has no instruction trace."));
        }
        let info = d.info().clone();
        d.trace
            .arm_countdown(m, &info, processor, count)
            .map_err(|(code, w)| map_core_status(code, w))?;
        Ok(0)
    })
}

pub fn trace_off(c: &Call, processor: u32) -> Answer<i64> {
    c.change(|e, _| {
        c.target()?;
        let (d, m) = dm(e);
        let Some(m) = m else { return Err(refused(status::NO_SESSION, "the session has no machine")) };
        if !m.library().claims(caps::DEBUG_TRACE) {
            if processor != 0 {
                return Err(not_supported("Only the main processor can be traced."));
            }
            return Err(not_supported("This core has no instruction trace."));
        }
        d.trace.disarm(m).map_err(|(code, w)| map_core_status(code, w))?;
        Ok(0)
    })
}

/// `EMUSEN_SESSION_TELEMETRY_*` as JSON, each as the snapshots the last refresh took.
pub fn telemetry(c: &Call, which: u32) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        if which == kind::PHASES {
            let names = e.phase_names();
            let mut times = vec![0.0f64; names.len()];
            let count = e.phases(&mut times).min(names.len());
            let hz = e.frame_rate_hz();
            let budget_ms = if hz > 0.0 { 1000.0 / hz } else { 0.0 };
            let mut j = Json::new();
            j.begin_array();
            for i in 0..count {
                let ms = times[i];
                let percent = if budget_ms > 0.0 { (ms / budget_ms * 100.0).min(100.0) } else { 0.0 };
                j.begin_object().str("name", &names[i]).f64("ms", ms).f64("percent", percent).f64("budget_ms", budget_ms).end_object();
            }
            j.end_array();
            return Ok(j.finish().into_bytes());
        }
        let (d, m) = dm(e);
        let registers = |set: Set| {
            let mut j = Json::new();
            registers_json(&mut j, &d.registers(set));
            j.finish().into_bytes()
        };
        Ok(match which {
            kind::CPU => registers(Set::Processor(0)),
            kind::VIDEO => registers(Set::Video),
            kind::APU => registers(Set::Apu),
            kind::COPROCESSOR => registers(Set::Coprocessor),
            kind::SPRITES => {
                let mut j = Json::new();
                j.begin_array();
                for s in m.map(|m| d.sprites(m)).unwrap_or_default() {
                    sprite(&mut j, &s, None);
                }
                j.end_array();
                j.finish().into_bytes()
            }
            kind::PALETTES => list(&m.map(|m| d.palettes(m)).unwrap_or_default(), palette),
            kind::AUDIO_CHANNELS => list(&m.map(|m| d.audio_channels(m)).unwrap_or_default(), channel),
            kind::HARDWARE_LOAD => {
                let mut j = Json::new();
                j.begin_array();
                for (name, percent) in d.load() {
                    j.begin_object().str("name", &name).f64("percent", percent).str("kind", "emulator_cost").end_object();
                }
                j.end_array();
                j.finish().into_bytes()
            }
            kind::UNITS => {
                let mut j = Json::new();
                j.begin_array();
                for u in m.map(|m| d.units(m)).unwrap_or_default() {
                    j.begin_object()
                        .u64("id", u64::from(u.id))
                        .str("name", &u.name)
                        .str("kind", &u.kind)
                        .str_or_null("label", u.label.as_deref())
                        .bool("writable_registers", u.writable_registers)
                        .key("registers");
                    registers_json(&mut j, &u.registers);
                    j.end_object();
                }
                j.end_array();
                j.finish().into_bytes()
            }
            kind::COUNTERS => {
                let mut j = Json::new();
                j.begin_array();
                for k in d.counters() {
                    j.begin_object().str("name", &k.name).str("label", &k.label).str("unit", &k.unit).str("kind", &k.kind).int("value", k.value).end_object();
                }
                j.end_array();
                j.finish().into_bytes()
            }
            _ => return Err(not_supported(format!("no telemetry kind {which}"))),
        })
    })
}

/// A picture as the header lays it out: width and height as two little-endian uint32, then RGBA rows.
fn picture((rgba, width, height): views::Picture) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + rgba.len());
    bytes.extend_from_slice(&(width as u32).to_le_bytes());
    bytes.extend_from_slice(&(height as u32).to_le_bytes());
    bytes.extend_from_slice(&rgba);
    bytes
}

pub fn tile_sheet(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        Ok(picture(m.map(|m| d.tile_sheet(m)).unwrap_or_default()))
    })
}

pub fn palette_swatch(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        Ok(picture(m.map(|m| d.palette_swatch(m)).unwrap_or_default()))
    })
}

/// The rate the engine last reported as a little-endian uint32, then the samples held, not drained, as int16.
pub fn audio_peek(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let fallback_rate = e.audio_sample_rate();
        let (d, m) = dm(e);
        let (samples, core_rate) = m.map(|m| d.audio_samples(m)).unwrap_or_default();
        let rate = if core_rate > 0 { core_rate } else { fallback_rate };
        let mut bytes = Vec::with_capacity(4 + 2 * samples.len());
        bytes.extend_from_slice(&(rate as u32).to_le_bytes());
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        Ok(bytes)
    })
}

fn find_space<'a>(spaces: &'a [emusen_crystal_debug::debugger::SpaceView], candidates: &[&str]) -> Option<&'a emusen_crystal_debug::debugger::SpaceView> {
    for want in candidates {
        if let Some(s) = spaces.iter().find(|s| s.name.eq_ignore_ascii_case(want) && s.size > 0) {
            return Some(s);
        }
    }
    None
}

fn tilemap_layer_count(system: &str, spaces: &[emusen_crystal_debug::debugger::SpaceView]) -> usize {
    let vram = find_space(spaces, &["VRAM"]);
    match system {
        "nes" => find_space(spaces, &["CIRAM", "NAMETABLE", "VRAM"])
            .filter(|s| s.size >= 0x400)
            .map_or(0, |s| (s.size / 0x400).clamp(1, 4) as usize),
        "snes" => usize::from(vram.is_some_and(|s| s.size >= 0x1000)) * 4,
        "gb" | "gbc" => usize::from(vram.is_some_and(|s| s.size >= 0x2000)) * 2,
        "sms" | "sg1000" => usize::from(vram.is_some_and(|s| s.size >= 0x4000)),
        _ => 0,
    }
}

/// Derives architecture, tile/tilemap/sprite address capabilities, and hardware graphics views for the active core.
pub fn debug_caps(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let system = e.debug.d.info().system.clone();
        let base_w = e.mi.max_width;
        let base_h = e.mi.max_height;
        let shape_w = e.shape.width.max(0) as u32;
        let shape_h = e.shape.height.max(0) as u32;
        let has_machine = e.machine.is_some();
        let can_set_register = e.claims(caps::DEBUG_SET_REGISTER);
        let can_disassemble_ex = e.claims(caps::DEBUG_DISASSEMBLE_EX);
        let can_trace = e.claims(caps::DEBUG_TRACE);
        let can_hw_events = e.claims(caps::DEBUG_EVENTS);
        let can_cdl = e.claims(caps::DEBUG_CDL);
        let has_mmio_schema = emusen_systems::mmio::has_schema(&system);
        let mmio_groups = emusen_systems::mmio::groups(&system);
        let (d, m) = dm(e);
        let spaces = m.as_deref().map(|m| d.spaces(m)).unwrap_or_default();
        let stride = d.tilemap_entry_stride();
        let max_sprites = d.max_sprites();
        let layer_count = if m.is_some() { tilemap_layer_count(&system, &spaces) } else { 0 };
        let has_rendered_tilemaps = layer_count > 0 && emusen_systems::tilemap_render::supports_system(&system);
        let disasm_hints: Vec<&str> = if !can_disassemble_ex {
            Vec::new()
        } else {
            match system.as_str() {
                "snes" => vec!["auto", "m8", "m16", "x8", "x16", "emu"],
                "n64" | "ps2" => vec!["auto", "mips64"],
                _ => vec!["auto"],
            }
        };
        let vram = find_space(&spaces, &["VRAM"]);
        let chr = find_space(&spaces, &["CHR"]);
        let oam = find_space(&spaces, &["OAM", "SPRAM", "SPRITES"]);
        let rdram = find_space(&spaces, &["RDRAM"]);
        let dmem = find_space(&spaces, &["DMEM"]);
        let tmem = find_space(&spaces, &["TMEM"]);
        let ram = find_space(&spaces, &["RAM"]);
        let fb = find_space(&spaces, &["FRAMEBUFFER"]);
        let is_ps1 = system == "psx" || (stride == 0 && vram.is_some_and(|s| s.size >= 1024 * 512 * 2));
        let is_n64 = system == "n64" || (rdram.is_some() && (dmem.is_some() || tmem.is_some()));
        let mut tile_spaces: Vec<&str> = Vec::new();
        if stride > 0 {
            if let Some(s) = chr {
                tile_spaces.push(&s.name);
            } else if let Some(s) = vram {
                tile_spaces.push(&s.name);
            }
        } else if !is_ps1 {
            if let Some(s) = chr {
                tile_spaces.push(&s.name);
            }
        }
        let tile_bpps: Vec<i64> = if tile_spaces.is_empty() {
            Vec::new()
        } else {
            match system.as_str() {
                "nes" | "gb" | "gbc" => vec![2],
                "sg1000" => vec![1],
                "sms" => vec![4],
                "snes" => vec![2, 4, 8],
                _ => vec![2, 4],
            }
        };
        let is_sms_sys = system == "sms" || system == "sg1000";
        let has_oam_addr = max_sprites > 0 && (oam.is_some() || (is_sms_sys && vram.is_some()));
        let has_tile_addr = max_sprites > 0 && (chr.is_some() || vram.is_some());
        let has_tile2d = !tile_spaces.is_empty() || layer_count > 0 || max_sprites > 0;
        let has_vram3d = is_ps1 || is_n64;
        let arch = match (has_tile2d, has_vram3d) {
            (true, true) => "mixed",
            (false, true) => "vram3d",
            (true, false) => "tile2d",
            (false, false) => "generic",
        };
        let mut j = Json::new();
        j.begin_object()
            .str("architecture", arch)
            .str("system", &system)
            .strs("tile_spaces", tile_spaces)
            .key_array("tile_bpps");
        for b in tile_bpps {
            j.int_value(b);
        }
        j.end_array()
            .int("tilemap_layers", layer_count as i64)
            .bool("has_oam_addr", has_oam_addr)
            .bool("has_tile_addr", has_tile_addr)
            .bool("can_set_register", can_set_register)
            .bool("can_disassemble_ex", can_disassemble_ex)
            .strs("disasm_hints", disasm_hints)
            .bool("can_trace", can_trace)
            .bool("can_hw_events", can_hw_events)
            .bool("can_cdl", can_cdl)
            .bool("has_mmio_schema", has_mmio_schema)
            .strs("mmio_groups", mmio_groups)
            .bool("has_rendered_tilemaps", has_rendered_tilemaps)
            .key_array("gfx_views");
        if has_rendered_tilemaps {
            let tm_space = find_space(&spaces, &["VRAM", "CIRAM", "NAMETABLE"]).map_or("", |s| s.name.as_str());
            for idx in 0..layer_count {
                let id = format!("tilemap:{idx}");
                let label = format!("Tilemap Layer {idx}");
                j.begin_object().str("id", &id).str("label", &label).str("kind", "image").int("width", 256).int("height", 256).str("space", tm_space).end_object();
            }
        }
        if is_ps1 {
            if let Some(v) = vram.filter(|s| s.size >= 1024 * 512 * 2) {
                j.begin_object().str("id", "ps1_vram").str("label", "PS1 VRAM (1024x512)").str("kind", "image").int("width", 1024).int("height", 512).str("space", &v.name).end_object();
            }
            if let Some(r) = ram {
                j.begin_object().str("id", "ps1_gp0_ot").str("label", "GP0 Ordering Table").str("kind", "commands").int("width", 0).int("height", 0).str("space", &r.name).end_object();
            }
        }
        if is_n64 {
            if let Some(sp) = tmem.or(rdram).or(dmem) {
                j.begin_object().str("id", "n64_tmem").str("label", "N64 TMEM (4 KiB)").str("kind", "image").int("width", 64).int("height", 32).str("space", &sp.name).end_object();
            }
            if let Some(sp) = rdram.or(dmem) {
                j.begin_object().str("id", "n64_rdp").str("label", "RDP Display List").str("kind", "commands").int("width", 0).int("height", 0).str("space", &sp.name).end_object();
            }
        }
        if (has_machine && (shape_w > 0 || base_w > 0)) || fb.is_some() {
            let fw = if shape_w > 0 { shape_w } else { base_w };
            let fh = if shape_h > 0 { shape_h } else { base_h };
            let fspace = fb.or(vram).or(rdram).map_or("", |s| s.name.as_str());
            j.begin_object().str("id", "framebuffer").str("label", "Display Output").str("kind", "image").int("width", fw as i64).int("height", fh as i64).str("space", fspace).end_object();
        }
        j.end_array().end_object();
        Ok(j.finish().into_bytes())
    })
}

/// Bulk decoded tilemap layers for the active target.
pub fn tilemap_layers(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        let layers = m.map(|m| d.tilemap_layers(m)).unwrap_or_default();
        let mut j = Json::new();
        j.begin_array();
        for layer in &layers {
            j.begin_object()
                .u64("index", u64::from(layer.index))
                .str("name", &layer.name)
                .str("space", &layer.space)
                .u64("base_addr", u64::from(layer.base_addr))
                .u64("cols", u64::from(layer.cols))
                .u64("rows", u64::from(layer.rows))
                .u64("bpp", u64::from(layer.bpp))
                .u64("stride", u64::from(layer.stride))
                .int("scroll_x", i64::from(layer.scroll_x))
                .int("scroll_y", i64::from(layer.scroll_y))
                .bool("enabled", layer.enabled)
                .u64("tile_base", u64::from(layer.tile_base))
                .key_array("entries");
            for entry in &layer.entries {
                j.begin_object()
                    .u64("col", u64::from(entry.col))
                    .u64("row", u64::from(entry.row))
                    .u64("addr", u64::from(entry.addr))
                    .u64("tile", u64::from(entry.tile))
                    .u64("palette", u64::from(entry.palette))
                    .bool("flip_x", entry.flip_x)
                    .bool("flip_y", entry.flip_y)
                    .bool("priority", entry.priority)
                    .u64("raw", u64::from(entry.raw))
                    .end_object();
            }
            j.end_array().end_object();
        }
        j.end_array();
        Ok(j.finish().into_bytes())
    })
}

/// Hardware graphics or pipeline command view for `view` id.
pub fn gfx_view(c: &Call, view: Raw) -> Answer<Vec<u8>> {
    let view = view.text()?.ok_or_else(|| refused(status::BAD_ARGUMENT, "gfx_view needs a view id"))?;
    c.target()?;
    c.read(|e, _| {
        if view == "framebuffer" {
            let need = e.copy_picture(&mut [], true).map_err(|r| refused(r.status, r.words))?;
            if need > 0 && e.shape.width > 0 && e.shape.height > 0 {
                let mut rgba = vec![0u8; need];
                let copied = e.copy_picture(&mut rgba, true).map_err(|r| refused(r.status, r.words))?;
                if copied == need {
                    let h = e.shape.height.saturating_mul(e.shape.row_repeat.max(1));
                    return Ok(picture((rgba, e.shape.width, h)));
                }
            }
            return Err(refused(status::ABSENT, "no framebuffer picture available yet"));
        }
        let system = e.debug.d.info().system.clone();
        let (d, m) = dm(e);
        let Some(m) = m else { return Err(refused(status::ABSENT, "the target has no active machine")) };
        if emusen_systems::tilemap_render::parse_query(view).is_some() {
            return d
                .gfx_image_view(m, view)
                .map(picture)
                .ok_or_else(|| refused(status::ABSENT, format!("gfx_view '{view}' is not exposed by this core")));
        }
        let sys_ok = match view {
            "ps1_vram" | "ps1_gp0_ot" => system == "psx",
            "n64_tmem" | "n64_rdp" => system == "n64",
            _ => false,
        };
        if !sys_ok {
            return Err(refused(status::ABSENT, format!("gfx_view '{view}' is not exposed by this core")));
        }
        match view {
            "ps1_vram" | "n64_tmem" => d
                .gfx_image_view(m, view)
                .map(picture)
                .ok_or_else(|| refused(status::ABSENT, format!("gfx_view '{view}' is not exposed by this core"))),
            "n64_rdp" | "ps1_gp0_ot" => {
                let doc = d
                    .gfx_command_view(m, view)
                    .ok_or_else(|| refused(status::ABSENT, format!("gfx_view '{view}' is not exposed by this core")))?;
                let mut j = Json::new();
                j.begin_object().str("view", &doc.view).str("title", &doc.title).str("summary", &doc.summary).key_array("entries");
                for entry in &doc.entries {
                    j.begin_object()
                        .u64("index", u64::from(entry.index))
                        .u64("addr", u64::from(entry.addr))
                        .str("space", &entry.space)
                        .str("opcode", &entry.opcode)
                        .str("name", &entry.name)
                        .str("details", &entry.details)
                        .end_object();
                }
                j.end_array().end_object();
                Ok(j.finish().into_bytes())
            }
            _ => Err(refused(status::ABSENT, format!("unknown gfx_view '{view}'"))),
        }
    })
}

/// Structured declarative MMIO/unit bitfield decode for the active system, optionally filtered to one group.
pub fn mmio_registers(c: &Call, group: Raw) -> Answer<Vec<u8>> {
    let group = group.text()?;
    c.target()?;
    c.read(|e, _| {
        let system = e.debug.d.info().system.clone();
        let groups = emusen_systems::mmio::groups(&system);
        let (d, m) = dm(e);
        let regs = m.map(|m| d.mmio_registers(m, group)).unwrap_or_default();
        let mut j = Json::new();
        j.begin_object().str("system", &system).strs("groups", groups).key_array("registers");
        for r in regs {
            j.begin_object()
                .str("group", r.group)
                .u64("address", u64::from(r.address))
                .str("addr_text", r.addr_text)
                .str("name", r.name)
                .str("label", r.label)
                .int("bits", i64::from(r.bits))
                .str("access", r.access)
                .u64("value", r.value)
                .bool("available", r.available);
            match r.unit_id {
                Some(id) => j.u64("unit_id", u64::from(id)),
                None => j.null("unit_id"),
            };
            j.str_or_null("unit_name", r.unit_name.as_deref())
                .str_or_null("unit_reg", r.unit_reg.as_deref())
                .bool("writable", r.writable)
                .key_array("fields");
            for f in r.fields {
                j.begin_object()
                    .str("name", f.name)
                    .int("msb", i64::from(f.msb))
                    .int("lsb", i64::from(f.lsb))
                    .u64("raw", f.raw)
                    .str("text", &f.text)
                    .str("kind", f.kind)
                    .end_object();
            }
            j.end_array().end_object();
        }
        j.end_array().end_object();
        Ok(j.finish().into_bytes())
    })
}

#[cfg(test)]
mod vector_tests {
    use super::decode_vector_target_bytes;

    #[test]
    fn vector_target_decoding_handles_le_be_and_gb_trampolines() {
        assert_eq!(decode_vector_target_bytes("nes", &[0x00, 0x80], 0xFFFC, 2, false), Some(0x8000));
        assert_eq!(decode_vector_target_bytes("snes", &[0x34, 0x12], 0xFFEA, 2, false), Some(0x1234));
        assert_eq!(decode_vector_target_bytes("md", &[0x00, 0x01, 0x23, 0x45], 0x0004, 4, true), Some(0x0001_2345));
        assert_eq!(decode_vector_target_bytes("gb", &[0xC3, 0x50, 0x01], 0x0040, 2, false), Some(0x0150));
        assert_eq!(decode_vector_target_bytes("gbc", &[0xF5, 0x00, 0x00], 0x0048, 2, false), Some(0x0048));
    }
}
