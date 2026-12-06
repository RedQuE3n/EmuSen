//! Original EmuSen DMG-on-CGB compatibility palettes and deterministic cartridge header mapping.

const fn rgb555(r: u16, g: u16, b: u16) -> u16 {
    ((b & 0x1F) << 10) | ((g & 0x1F) << 5) | (r & 0x1F)
}

pub const PALETTE_COUNT: usize = 16;

/// Sixteen original EmuSen 3-ramp DMG-on-CGB palettes: `[background, obj0, obj1]`, lightest to darkest.
const EMUSEN_PALETTES: [[[u16; 4]; 3]; PALETTE_COUNT] = [
    // 0: Warm parchment with coral and cerulean sprites (default).
    [
        [rgb555(31, 30, 27), rgb555(23, 21, 17), rgb555(12, 11, 9), rgb555(2, 2, 2)],
        [rgb555(31, 30, 27), rgb555(30, 15, 11), rgb555(20, 6, 4), rgb555(3, 1, 1)],
        [rgb555(31, 30, 27), rgb555(11, 20, 30), rgb555(4, 10, 20), rgb555(1, 2, 4)],
    ],
    // 1: Meadow sage with amber and indigo sprites.
    [
        [rgb555(29, 31, 26), rgb555(17, 25, 14), rgb555(7, 14, 7), rgb555(1, 4, 2)],
        [rgb555(31, 30, 24), rgb555(30, 20, 6), rgb555(19, 10, 2), rgb555(4, 2, 0)],
        [rgb555(29, 30, 31), rgb555(15, 15, 29), rgb555(7, 6, 18), rgb555(2, 1, 5)],
    ],
    // 2: Sandstone with crimson and pine sprites.
    [
        [rgb555(31, 29, 23), rgb555(25, 19, 12), rgb555(15, 10, 5), rgb555(4, 2, 1)],
        [rgb555(31, 29, 28), rgb555(29, 10, 10), rgb555(18, 3, 4), rgb555(4, 0, 1)],
        [rgb555(28, 31, 28), rgb555(10, 22, 13), rgb555(4, 12, 6), rgb555(1, 3, 2)],
    ],
    // 3: Glacier blue with vermilion and violet sprites.
    [
        [rgb555(28, 31, 31), rgb555(16, 23, 28), rgb555(7, 12, 19), rgb555(1, 3, 6)],
        [rgb555(31, 29, 27), rgb555(30, 13, 8), rgb555(19, 5, 2), rgb555(4, 1, 0)],
        [rgb555(30, 28, 31), rgb555(21, 13, 28), rgb555(11, 5, 17), rgb555(3, 1, 5)],
    ],
    // 4: Warm sepia with ochre and teal sprites.
    [
        [rgb555(30, 28, 24), rgb555(22, 18, 13), rgb555(13, 9, 6), rgb555(3, 2, 1)],
        [rgb555(31, 30, 22), rgb555(28, 21, 7), rgb555(17, 11, 2), rgb555(4, 2, 0)],
        [rgb555(27, 31, 30), rgb555(9, 22, 21), rgb555(3, 12, 12), rgb555(0, 3, 4)],
    ],
    // 5: Mint leaf with rose and cobalt sprites.
    [
        [rgb555(27, 31, 28), rgb555(14, 25, 19), rgb555(5, 14, 10), rgb555(1, 4, 3)],
        [rgb555(31, 28, 29), rgb555(29, 13, 18), rgb555(18, 5, 9), rgb555(4, 1, 2)],
        [rgb555(28, 29, 31), rgb555(11, 16, 30), rgb555(4, 7, 19), rgb555(1, 2, 5)],
    ],
    // 6: Dusk slate with gold and cyan sprites.
    [
        [rgb555(29, 29, 31), rgb555(19, 19, 24), rgb555(10, 10, 15), rgb555(2, 2, 4)],
        [rgb555(31, 31, 24), rgb555(30, 24, 7), rgb555(19, 13, 2), rgb555(4, 3, 0)],
        [rgb555(26, 31, 31), rgb555(9, 24, 27), rgb555(3, 13, 16), rgb555(0, 3, 5)],
    ],
    // 7: Ivory moss with rust and plum sprites.
    [
        [rgb555(30, 31, 25), rgb555(21, 23, 13), rgb555(11, 13, 6), rgb555(3, 3, 1)],
        [rgb555(31, 29, 26), rgb555(28, 14, 7), rgb555(17, 6, 2), rgb555(4, 1, 0)],
        [rgb555(30, 28, 30), rgb555(22, 12, 22), rgb555(12, 4, 13), rgb555(3, 1, 4)],
    ],
    // 8: Sky mist with coral and emerald sprites.
    [
        [rgb555(29, 30, 31), rgb555(18, 22, 28), rgb555(8, 12, 18), rgb555(2, 3, 5)],
        [rgb555(31, 29, 27), rgb555(30, 16, 12), rgb555(19, 7, 5), rgb555(4, 1, 1)],
        [rgb555(27, 31, 27), rgb555(10, 24, 14), rgb555(3, 13, 7), rgb555(1, 3, 2)],
    ],
    // 9: Cream apricot with ruby and navy sprites.
    [
        [rgb555(31, 30, 25), rgb555(27, 21, 13), rgb555(17, 11, 5), rgb555(4, 2, 1)],
        [rgb555(31, 28, 28), rgb555(28, 9, 12), rgb555(17, 3, 5), rgb555(4, 0, 1)],
        [rgb555(28, 29, 31), rgb555(12, 16, 27), rgb555(4, 7, 16), rgb555(1, 2, 5)],
    ],
    // 10: Linen olive with tangerine and slate-blue sprites.
    [
        [rgb555(30, 30, 26), rgb555(21, 22, 15), rgb555(11, 12, 7), rgb555(3, 3, 2)],
        [rgb555(31, 30, 26), rgb555(31, 18, 7), rgb555(20, 9, 2), rgb555(4, 2, 0)],
        [rgb555(28, 30, 31), rgb555(13, 19, 26), rgb555(5, 9, 15), rgb555(1, 2, 4)],
    ],
    // 11: Pearl lilac with amber and forest sprites.
    [
        [rgb555(30, 29, 31), rgb555(22, 19, 26), rgb555(12, 9, 16), rgb555(3, 2, 5)],
        [rgb555(31, 30, 25), rgb555(29, 21, 8), rgb555(18, 11, 2), rgb555(4, 2, 0)],
        [rgb555(28, 31, 27), rgb555(12, 23, 12), rgb555(4, 12, 5), rgb555(1, 3, 1)],
    ],
    // 12: Chalk teal with scarlet and bronze sprites.
    [
        [rgb555(28, 31, 30), rgb555(15, 24, 23), rgb555(6, 13, 13), rgb555(1, 4, 4)],
        [rgb555(31, 28, 27), rgb555(30, 11, 9), rgb555(19, 4, 3), rgb555(4, 1, 0)],
        [rgb555(31, 29, 25), rgb555(24, 17, 10), rgb555(14, 8, 4), rgb555(3, 2, 1)],
    ],
    // 13: Vanilla rose with cobalt and olive sprites.
    [
        [rgb555(31, 29, 29), rgb555(26, 19, 20), rgb555(16, 9, 11), rgb555(4, 2, 3)],
        [rgb555(28, 29, 31), rgb555(10, 16, 29), rgb555(4, 7, 18), rgb555(1, 2, 5)],
        [rgb555(30, 31, 26), rgb555(19, 22, 10), rgb555(10, 12, 4), rgb555(2, 3, 1)],
    ],
    // 14: Frost gold with crimson and deep-sea sprites.
    [
        [rgb555(31, 31, 27), rgb555(24, 23, 15), rgb555(13, 12, 7), rgb555(3, 3, 2)],
        [rgb555(31, 28, 28), rgb555(29, 10, 11), rgb555(18, 3, 4), rgb555(4, 0, 1)],
        [rgb555(27, 30, 31), rgb555(9, 19, 25), rgb555(3, 9, 15), rgb555(0, 2, 4)],
    ],
    // 15: Neutral silver grayscale with subtle warm/cool sprite contrast.
    [
        [rgb555(31, 31, 31), rgb555(21, 21, 21), rgb555(11, 11, 11), rgb555(0, 0, 0)],
        [rgb555(31, 30, 29), rgb555(23, 20, 18), rgb555(13, 10, 9), rgb555(2, 1, 1)],
        [rgb555(29, 30, 31), rgb555(18, 20, 23), rgb555(9, 10, 13), rgb555(1, 1, 2)],
    ],
];

/// Old licensee $01, or $33 with ASCII new licensee "01": identifies Nintendo-published DMG headers.
pub fn is_nintendo(rom: &[u8]) -> bool {
    if rom[0x14B] == 0x33 { rom[0x144] == b'0' && rom[0x145] == b'1' } else { rom[0x14B] == 0x01 }
}

/// Computes the 8-bit wrapping sum of the 16-byte cartridge title header (`$0134..=$0143`).
pub fn title_checksum(rom: &[u8]) -> u8 {
    rom[0x134..=0x143].iter().fold(0u8, |sum, &b| sum.wrapping_add(b))
}

/// Post-boot B register value: title checksum for Nintendo cartridges, or 0 otherwise.
pub fn hand_off_checksum(rom: &[u8]) -> u8 {
    if is_nintendo(rom) { title_checksum(rom) } else { 0 }
}

/// Deterministically selects an EmuSen DMG-on-CGB compatibility palette index (`0..PALETTE_COUNT`).
pub fn palette_number(rom: &[u8]) -> usize {
    if !is_nintendo(rom) {
        return 0;
    }
    let checksum = title_checksum(rom);
    if checksum == 0 {
        return 0;
    }
    let mix = (checksum as usize).wrapping_mul(7) ^ (rom[0x137] as usize);
    1 + (mix % (PALETTE_COUNT - 1))
}

/// Returns `[background, obj0, obj1]` RGB555 four-shade ramps for `number`.
pub fn for_number(number: usize) -> [[u16; 4]; 3] {
    EMUSEN_PALETTES[number % PALETTE_COUNT]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header_rom(old_licensee: u8, new_licensee: [u8; 2], title: &[u8]) -> Vec<u8> {
        let mut rom = vec![0u8; 0x150];
        rom[0x14B] = old_licensee;
        rom[0x144] = new_licensee[0];
        rom[0x145] = new_licensee[1];
        for (i, &b) in title.iter().take(16).enumerate() {
            rom[0x134 + i] = b;
        }
        rom
    }

    #[test]
    fn licensee_and_checksum_handoff_follow_cartridge_header_rules() {
        let old_nin = header_rom(0x01, [0, 0], b"TETRIS");
        let new_nin = header_rom(0x33, *b"01", b"KIRBY");
        let third_party = header_rom(0x33, *b"99", b"TETRIS");
        assert!(is_nintendo(&old_nin));
        assert!(is_nintendo(&new_nin));
        assert!(!is_nintendo(&third_party));
        assert_eq!(hand_off_checksum(&old_nin), title_checksum(&old_nin));
        assert_eq!(hand_off_checksum(&third_party), 0);
        assert_eq!(palette_number(&third_party), 0);
    }

    #[test]
    fn palettes_are_valid_rgb555_and_selection_is_deterministic() {
        for n in 0..PALETTE_COUNT {
            let [bg, obj0, obj1] = for_number(n);
            for color in bg.into_iter().chain(obj0).chain(obj1) {
                assert!(color <= 0x7FFF, "palette {n} color {color:#06X} exceeds RGB555");
            }
            assert_ne!(bg, obj0, "palette {n} bg and obj0 should differ");
            assert_ne!(obj0, obj1, "palette {n} obj0 and obj1 should differ");
        }
        assert_eq!(for_number(PALETTE_COUNT), for_number(0));
        let a = header_rom(0x01, [0, 0], b"ABC1");
        let b = header_rom(0x01, [0, 0], b"ABC2");
        assert_eq!(palette_number(&a), palette_number(&a));
        assert!(palette_number(&a) >= 1 && palette_number(&a) < PALETTE_COUNT);
        assert_ne!(palette_number(&a), palette_number(&b));
    }
}
