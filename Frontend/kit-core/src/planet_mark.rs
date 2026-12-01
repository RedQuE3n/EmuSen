//! A core's planet mark, the one owner of which mark a core has and how each mark is drawn (EmuSen_Interface.md §24.6,
//! EmuSen_Kit.md §7.115): the kit's `PlanetMark` draws from it and the program's `Marks` reads its paths from it.

/// The cores named after the Moon and the planets, whose mark is their astronomical symbol.
pub const SKY_NAMED: [&str; 6] = ["moon", "mercury", "venus", "mars", "jupiter", "uranus"];

/// Native Sega cores whose mark is the crystal shard.
pub const SEGA_SHARDS: [&str; 5] = ["endou", "nephrite", "jadeite", "zoisite", "kunzite"];

/// Native Sony cores whose mark is the faceted gem.
pub const SONY_GEMS: [&str; 2] = ["diamond", "sapphire"];

/// The mark of a hosted libretro core: libretro's badge with the project's alien cut through it.
pub const LIBRETRO: &str = "libretro";

/// The side of the box a mark's path is written in, a constant of the courts canvas's drawing.
pub const BOX: f64 = 24.0;

/// The width a mark's path is stroked at in its box, a constant of the courts canvas's drawing.
pub const STROKE: f64 = 2.0;

/// The side of the box libretro's badge and the alien are written in, a constant of the courts canvas's drawing.
pub const BADGE_BOX: f64 = 11.0;

/// libretro's badge: a rounded square in the badge's box.
pub const BADGE: &str = "M1.6 0h7.8a1.6 1.6 0 0 1 1.6 1.6v7.8a1.6 1.6 0 0 1-1.6 1.6h-7.8a1.6 1.6 0 0 1-1.6-1.6v-7.8a1.6 1.6 0 0 1 1.6-1.6z";

/// Normalizes a core display or engine name by stripping port markers and lowercasing.
fn canonical_name(name: &str) -> String {
    let trimmed = name.trim();
    let stripped = trimmed.strip_suffix(" (Rust)").or_else(|| trimmed.strip_suffix(" (rust)")).unwrap_or(trimmed);
    let no_rt = match stripped.strip_suffix("RT").or_else(|| stripped.strip_suffix("rt")) {
        Some(rest) if rest.chars().last().is_some_and(char::is_lowercase) => rest,
        _ => stripped,
    };
    no_rt.to_lowercase()
}

fn is_libretro_name(lower: &str) -> bool {
    lower.contains('_')
        || matches!(
            lower,
            "snes9x"
                | "nestopia"
                | "genesis_plus_gx"
                | "genesis plus gx"
                | "picodrive"
                | "mupen64plus_next"
                | "mupen64plus-next"
                | "sameboy"
                | "mednafen_psx_hw"
                | "beetle psx hw"
                | "beetle psx"
                | "mednafen_saturn"
                | "beetle saturn"
                | "flycast"
                | "pcee2"
                | "pcsx2"
        )
}

/// Resolves a core's family symbol from its name, libretro flag, and optional console body hint.
pub fn of(name: &str, libretro: bool, body: &str) -> String {
    if libretro {
        return LIBRETRO.into();
    }
    let lower = canonical_name(name);
    if lower.is_empty() && body.trim().is_empty() {
        return String::new();
    }
    if is_libretro_name(&lower) {
        LIBRETRO.into()
    } else if SKY_NAMED.contains(&lower.as_str()) {
        lower
    } else if SEGA_SHARDS.contains(&lower.as_str()) || body.contains("shard") {
        "shard".into()
    } else if SONY_GEMS.contains(&lower.as_str()) || body.contains("gem") {
        "gem".into()
    } else {
        "planet".into()
    }
}

/// Returns the signature accent hex colour for a native core family symbol, or empty for libretro/unknown.
pub fn color_of(name: &str, libretro: bool) -> &'static str {
    if libretro {
        return "";
    }
    match canonical_name(name).as_str() {
        "moon" => "#E8ECF4",
        "venus" => "#E8B34B",
        "mars" => "#EE5D4B",
        "mercury" => "#7FA6D9",
        "jupiter" => "#58C48A",
        "uranus" => "#63B8E8",
        "endou" => "#4FD19B",
        "nephrite" => "#7ED957",
        "jadeite" => "#45C49E",
        "zoisite" => "#A98DF7",
        "kunzite" => "#E882C8",
        "diamond" => "#8FD8FF",
        "sapphire" => "#5C8DFF",
        _ => "",
    }
}

/// A mark's path in the 24-unit box, stroked; empty for libretro's (drawn from `BADGE` and `alien`) and for a name with none.
pub fn path(mark: &str) -> &'static str {
    match mark {
        "moon" => "M15 3.5a8.5 8.5 0 1 0 0 17a7 7 0 1 1 0-17z",
        "mercury" => "M8 3a4 4 0 0 0 8 0M12 6.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9M12 15.5V22M9 19h6",
        "venus" => "M12 3a5 5 0 1 0 0 10a5 5 0 1 0 0-10M12 13v9M8.5 18.5h7",
        "mars" => "M10 9a5.5 5.5 0 1 0 0 11a5.5 5.5 0 1 0 0-11M14 10l6-6M15 4h5v5",
        "jupiter" => "M6 7.5a3.5 3.5 0 0 1 6.5 1.8c0 3-4.5 5.2-6 7.2h12M15.5 4v16",
        "uranus" => "M6 4v11M18 4v11M6 9.5h12M12 4v10M12 14a3.5 3.5 0 1 0 0 7a3.5 3.5 0 1 0 0-7",
        "shard" => "M12 3l3.5 17h-7zM6 10l2 10M18 9l-2 11",
        "gem" => "M4 9l3.5-4.5h9L20 9l-8 11zM4 9h16",
        "planet" => "M12 5a7 7 0 1 0 0 14a7 7 0 1 0 0-14",
        _ => "",
    }
}

/// The project's own pixel alien on libretro's badge, one unit a pixel, as the courts canvas draws it.
pub fn alien() -> String {
    const ROWS: [&str; 8] = ["X.......X", ".X.....X.", ".XXXXXXX.", "XX.XXX.XX", "XXXXXXXXX", ".XX...XX.", ".X.....X.", "XX.....XX"];
    let mut out = String::new();
    for (y, row) in ROWS.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            if c == 'X' {
                out.push_str(&format!("M{} {}h1v1h-1z", x + 1, y as f64 + 1.5));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_symbols_and_colors_resolve_without_body_hint() {
        for (name, mark, colour) in [
            ("Moon", "moon", "#E8ECF4"),
            ("MoonRT (Rust)", "moon", "#E8ECF4"),
            ("MercuryRT", "mercury", "#7FA6D9"),
            ("Venus", "venus", "#E8B34B"),
            ("MarsRT", "mars", "#EE5D4B"),
            ("Jupiter", "jupiter", "#58C48A"),
            ("Uranus", "uranus", "#63B8E8"),
            ("Endou", "shard", "#4FD19B"),
            ("Nephrite", "shard", "#7ED957"),
            ("Jadeite", "shard", "#45C49E"),
            ("Zoisite", "shard", "#A98DF7"),
            ("Kunzite", "shard", "#E882C8"),
            ("Diamond", "gem", "#8FD8FF"),
            ("Sapphire", "gem", "#5C8DFF"),
        ] {
            assert_eq!(of(name, false, ""), mark, "{name}");
            assert_eq!(color_of(name, false), colour, "{name}");
            assert!(!path(mark).is_empty(), "{mark} has an SVG path");
        }
        for name in ["Snes9x", "nestopia", "genesis_plus_gx", "PicoDrive", "mupen64plus_next", "SameBoy", "mednafen_psx_hw", "mednafen_saturn", "Flycast", "PCEE2", "custom_libretro"] {
            assert_eq!(of(name, false, ""), LIBRETRO, "{name}");
            assert_eq!(color_of(name, true), "", "{name}");
        }
        assert_eq!(of("", false, ""), "");
        assert_eq!(color_of("Moon", true), "");
    }
}
