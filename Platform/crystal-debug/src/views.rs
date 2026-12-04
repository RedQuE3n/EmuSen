//! The console packs' views by system, the C# `ISystemDebugViews` each pack gives (`SystemCode.Views` over the C#
//! views, `N64DebugViews`): every view is `emusen-systems`' and reads memory through its `Memory`; a system with no pack,
//! or a view its pack has not, answers what the C# interface's default answers.

use emusen_systems::debug::{GfxCommandView, Memory, Reference, SpriteLocation, TilemapLayer, Unit, unit};
use emusen_systems::{gb, n64, nes, psx, sms, snes};

/// A palette's index and colours.
pub type Palette = (i32, Vec<(u8, u8, u8)>);

/// A picture: RGBA, width, height.
pub type Picture = (Vec<u8>, i32, i32);

/// A sprite: index, x, y, width, height, tile, palette, priority, flip x, flip y.
pub type Sprite = (i32, i32, i32, i32, i32, i32, i32, i32, bool, bool);

/// A sound channel: index, name, active, level, muted, the line.
pub type AudioChannel = (i32, String, bool, i32, bool, String);

/// A block-transfer channel, `DebugDmaChannel`'s fields in order.
pub type DmaChannel = (i32, bool, bool, u8, u8, i32, i32, bool, i32, u8, i32);

/// An interrupt vector: name, address, width, mode.
pub type Vector = (&'static str, i32, i32, &'static str);

/// One instruction a pack lists: address, bytes, mnemonic, operands, the address it names.
pub type Listed = (i32, Vec<u8>, String, String, Option<(Reference, i32)>);

fn is_gb(system: &str) -> bool {
    system == "gb" || system == "gbc"
}

fn is_sms(system: &str) -> bool {
    system == sms::views::MASTER_SYSTEM || system == sms::views::SG1000
}

/// Whether the system has a pack with views at all, `Views` not null.
pub fn has(system: &str) -> bool {
    matches!(system, "nes" | "snes" | "gb" | "gbc" | "n64" | "psx") || is_sms(system)
}

pub fn palettes(system: &str, m: &mut dyn Memory, units: &[Unit]) -> Vec<Palette> {
    match system {
        "nes" => nes::views::palettes(m),
        "snes" => snes::views::palettes(m),
        s if is_gb(s) => gb::views::palettes(m, units),
        s if is_sms(s) => sms::views::palettes(m, units),
        _ => Vec::new(),
    }
}

pub fn palette_swatch(system: &str, m: &mut dyn Memory, units: &[Unit]) -> Picture {
    match system {
        "nes" => nes::views::palette_swatch(m),
        "snes" => snes::views::palette_swatch(m),
        s if is_gb(s) => gb::views::palette_swatch(m, units),
        s if is_sms(s) => sms::views::palette_swatch(m, units),
        _ => (Vec::new(), 0, 0),
    }
}

pub fn tile_sheet(system: &str, m: &mut dyn Memory) -> Picture {
    match system {
        "nes" => nes::views::tile_sheet(m),
        "snes" => snes::views::tile_sheet(m),
        s if is_gb(s) => gb::views::tile_sheet(m),
        s if is_sms(s) => sms::views::tile_sheet(m, s),
        _ => (Vec::new(), 0, 0),
    }
}

pub fn tilemap_entry_stride(system: &str) -> i32 {
    match system {
        "nes" => nes::views::TILEMAP_ENTRY_STRIDE,
        "snes" => snes::views::TILEMAP_ENTRY_STRIDE,
        s if is_gb(s) => gb::views::TILEMAP_ENTRY_STRIDE,
        s if is_sms(s) => sms::views::tilemap_entry_stride(s),
        _ => 0,
    }
}

pub fn decode_tilemap_entry(system: &str, m: &mut dyn Memory, space: &str, address: i32, units: &[Unit]) -> String {
    match system {
        "nes" => nes::views::decode_tilemap_entry(m, space, address),
        "snes" => snes::views::decode_tilemap_entry(m, space, address),
        s if is_gb(s) => gb::views::decode_tilemap_entry(m, space, address, units),
        s if is_sms(s) => sms::views::decode_tilemap_entry(m, space, address, s),
        _ => String::new(),
    }
}

/// A tile's 64 palette indices; the refusal's words and the parameter it names, as an `ArgumentException` carries them.
pub fn decode_tile_pixels(system: &str, m: &mut dyn Memory, space: &str, address: i32, bpp: i32) -> Result<Vec<u8>, (String, Option<&'static str>)> {
    match system {
        "nes" => nes::views::decode_tile_pixels(m, space, address, bpp),
        "snes" => snes::views::decode_tile_pixels(m, space, address, bpp),
        s if is_gb(s) => gb::views::decode_tile_pixels(m, space, address, bpp),
        s if is_sms(s) => sms::views::decode_tile_pixels(m, space, address, bpp, s),
        _ => Ok(Vec::new()),
    }
}

pub fn dma_channels(system: &str, m: &mut dyn Memory, units: &[Unit]) -> Vec<DmaChannel> {
    match system {
        "snes" => snes::views::dma_channels(m)
            .into_iter()
            .map(|c| (c.index, c.general, c.hdma, c.control, c.destination, c.source, c.size, c.hdma_active, c.table, c.line_counter, c.indirect))
            .collect(),
        s if is_gb(s) => gb::views::dma_channels(units).into_iter().map(|(g, h, c, d, s, z, a, t, l, i)| (0, g, h, c, d, s, z, a, t, l, i)).collect(),
        _ => Vec::new(),
    }
}

pub fn name_dma_destination(system: &str, register: u8) -> Option<String> {
    match system {
        "snes" => Some(snes::views::name_dma_destination(register)),
        s if is_gb(s) => Some("VRAM".to_string()),
        _ => None,
    }
}

pub fn vectors(system: &str) -> &'static [Vector] {
    match system {
        "nes" => &nes::views::VECTORS,
        "snes" => &snes::views::VECTORS,
        s if is_gb(s) => &gb::views::VECTORS,
        _ => &[],
    }
}

pub fn symbol_names(system: &str) -> Vec<String> {
    match system {
        "snes" => snes::views::symbol_names().into_iter().map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

/// A symbol the console derives from the main processor's registers.
pub fn symbol(system: &str, name: &str, registers: &[(String, u64)]) -> Option<i64> {
    match system {
        "snes" => snes::views::symbol(name, registers),
        _ => None,
    }
}

/// The lines a console adds to a summary; none for none.
pub fn summary(system: &str, registers: &[(String, u64)], m: &mut dyn Memory, units: &[Unit]) -> Option<String> {
    match system {
        "nes" => nes::views::summary(registers, m, units),
        "snes" => snes::views::summary(registers),
        s if is_gb(s) => gb::views::summary(registers, m, units),
        s if is_sms(s) => sms::views::summary(registers, m, units),
        "n64" => {
            let vi = units.iter().find(|u| u.kind == "video" && u.name.eq_ignore_ascii_case("VI")).map(|u| u.registers.as_slice());
            n64::views::summary(registers, vi)
        }
        _ => None,
    }
}

pub fn max_sprites(system: &str) -> i32 {
    match system {
        "nes" => nes::views::MAX_SPRITES,
        s if is_gb(s) => gb::views::SPRITE_COUNT,
        s if is_sms(s) => sms::views::max_sprites(s),
        _ => 0,
    }
}

pub fn sprites(system: &str, m: &mut dyn Memory, units: &[Unit]) -> Vec<Sprite> {
    match system {
        "nes" => nes::views::sprites(m, units),
        s if is_gb(s) => gb::views::sprites(m, units),
        s if is_sms(s) => sms::views::sprites(m, units, s),
        _ => Vec::new(),
    }
}

pub fn audio_channels(system: &str, units: &[Unit], mutes: u32) -> Vec<AudioChannel> {
    let named = |v: Vec<(i32, &'static str, bool, i32, bool, String)>| v.into_iter().map(|(i, n, a, l, m, s)| (i, n.to_string(), a, l, m, s)).collect();
    match system {
        "nes" => named(nes::views::audio_channels(units, mutes)),
        s if is_gb(s) => named(gb::views::audio_channels(units, mutes)),
        s if is_sms(s) => named(sms::views::audio_channels(units, mutes)),
        _ => Vec::new(),
    }
}

/// What an address on the main processor's bus decodes to: the space or device, the offset, whether it is addressable.
pub fn resolve_physical(system: &str, address: i32, m: &mut dyn Memory, units: &[Unit]) -> Option<(String, i32, bool)> {
    let owned = |(n, o, a): (&str, i32, bool)| (n.to_string(), o, a);
    match system {
        "nes" => nes::views::resolve_physical(address).map(owned),
        s if is_gb(s) => gb::views::resolve_physical(address, units).map(owned),
        s if is_sms(s) => sms::views::resolve_physical(address, m, units).map(owned),
        "n64" => {
            let rdram = emusen_systems::debug::find(m, "RDRAM").map_or(0, |s| s.size as i64);
            Some(owned(n64::views::physical(address as u32, rdram)))
        }
        _ => None,
    }
}

/// The words a unit is shown under, a cartridge's board by its name; none for the unit's own name.
pub fn unit_label(system: &str, u: &Unit) -> Option<String> {
    match system {
        "nes" => nes::views::unit_label(u),
        s if is_sms(s) => sms::views::unit_label(u),
        _ => None,
    }
}

/// A space's code listed by the processor that runs it, for an engine that decodes none.
pub fn disassemble(system: &str, m: &mut dyn Memory, space: &str, address: i32, count: i32) -> Vec<Listed> {
    match system {
        "n64" => n64::views::disassemble(m, space, address, count)
            .into_iter()
            .map(|l| (l.address as i32, l.bytes.to_vec(), l.mnemonic, l.operands, l.reference.map(|(k, t)| (k, t as i32))))
            .collect(),
        _ => Vec::new(),
    }
}

/// A unit of a list by name, for a caller that holds units.
pub fn find_unit<'a>(units: &'a [Unit], name: &str) -> Option<&'a Unit> {
    unit(units, name)
}

/// Returns OAM and tile memory locations for sprites when known by the system pack.
pub fn sprite_locations(system: &str, m: &mut dyn Memory, units: &[Unit]) -> Vec<SpriteLocation> {
    match system {
        "nes" => nes::views::sprite_locations(m, units),
        s if is_gb(s) => gb::views::sprite_locations(m, units),
        s if is_sms(s) => sms::views::sprite_locations(m, units, s),
        _ => Vec::new(),
    }
}

/// Returns bulk decoded tilemap layers for 2D tile consoles.
pub fn tilemap_layers(system: &str, m: &mut dyn Memory, units: &[Unit]) -> Vec<TilemapLayer> {
    match system {
        "nes" => nes::views::tilemap_layers(m, units),
        "snes" => snes::views::tilemap_layers(m, units),
        s if is_gb(s) => gb::views::tilemap_layers(m, units),
        s if is_sms(s) => sms::views::tilemap_layers(m, units, s),
        _ => Vec::new(),
    }
}

/// Decodes a named hardware image view (`ps1_vram`, `n64_tmem`, or `tilemap:<index>[?scroll=1&sprites=1&grid=1]`).
pub fn gfx_image(system: &str, m: &mut dyn Memory, units: &[Unit], view: &str) -> Option<Picture> {
    if let Some(query) = emusen_systems::tilemap_render::parse_query(view) {
        return emusen_systems::tilemap_render::render_tilemap(system, m, units, query);
    }
    match (system, view) {
        ("psx", "ps1_vram") => psx::views::vram_image(m),
        ("n64", "n64_tmem") => n64::views::tmem_image(m),
        _ => None,
    }
}

/// Decodes declarative MMIO bitfield registers for `system`.
pub fn mmio_registers(
    system: &str,
    group: Option<&str>,
    m: &mut dyn Memory,
    units: &[Unit],
    unit_ids: &[(String, u32)],
    writable_units: bool,
) -> Vec<emusen_systems::mmio::DecodedMmioReg> {
    emusen_systems::mmio::decode(system, group, m, units, unit_ids, writable_units)
}

/// Decodes a named hardware command/pipeline view (`n64_rdp` or `ps1_gp0_ot`) for its matching system.
pub fn gfx_commands(system: &str, m: &mut dyn Memory, view: &str) -> Option<GfxCommandView> {
    match (system, view) {
        ("n64", "n64_rdp") => n64::views::rdp_commands(m),
        ("psx", "ps1_gp0_ot") => psx::views::gp0_commands(m),
        _ => None,
    }
}
