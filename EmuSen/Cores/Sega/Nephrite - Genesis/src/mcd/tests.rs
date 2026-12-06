use super::*;

// A PCM sample made ahead of the mix's present waits for a later frame in master clocks, and is mixed then; converted twice, it once stood for ever before every later one (Nephrite_OpenBios.md §13).
#[test]
fn a_pcm_sample_left_for_a_later_frame_is_mixed_then() {
    let board = Board { master_hz: (4_725_000_000, 88), pal: false, start: 0, rate: 48_000 };
    let mut m = MegaCd::new(board, vec![0u8; BIOS_SIZE], None);
    let (num, den) = m.hw.ratio;
    let at = (1_000u128 * den as u128).div_ceil(num as u128) as u64;
    m.hw.pcm.out.push((1_000, [5, 5]));
    m.hw.sound_to(at - 1);
    assert_eq!(m.hw.pcm.out, [(at, [5, 5])], "left for later, in master clocks");
    m.hw.sound_to(at);
    assert!(m.hw.pcm.out.is_empty(), "mixed at its time");
}

// A transfer from Word RAM reads the word before the one addressed, which a source set a word later corrects; the main CPU reads it in time (Nephrite_Native.md §57).
#[test]
fn a_transfer_from_word_ram_reads_a_word_late() {
    let board = Board { master_hz: (4_725_000_000, 88), pal: false, start: 0, rate: 48_000 };
    let mut m = MegaCd::new(board, vec![0u8; BIOS_SIZE], None);
    m.hw.word.bytes[..4].copy_from_slice(&[1, 2, 3, 4]);
    assert_eq!((m.transfer16(0x20_0002, 0), m.transfer16(0x20_0004, 0)), (Answer::Value(0x0102), Answer::Value(0x0304)));
    assert_eq!(m.read16(0x20_0002, 0), Answer::Value(0x0304), "the CPU reads it in time");
    assert_eq!((m.read16(0xA1_3000, 0), m.write(0xC0_0000, 0, 0xFFFF, 0)), (Answer::Pass, false), "outside its areas");
}
