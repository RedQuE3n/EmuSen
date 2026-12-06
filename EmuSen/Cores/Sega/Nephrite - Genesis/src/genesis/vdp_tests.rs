use super::*;

fn drain(v: &mut Vdp) {
    for _ in 0..64 {
        v.time += 16;
        v.slot();
    }
}

#[test]
fn registers_and_a_vram_write_through_the_ports() {
    let mut v = Vdp::new(false);
    v.control(0x8F02);
    assert_eq!(v.regs[15], 0, "mode 4 takes registers 0-10 only");
    v.control(0x8104);
    v.control(0x8F02);
    assert_eq!(v.regs[15], 2);
    v.control(0x4000);
    v.control(0x0000);
    v.data(0x1234);
    v.data(0x5678);
    drain(&mut v);
    assert_eq!(&v.vram[..4], &[0x12, 0x34, 0x56, 0x78]);
    v.control(0xC000);
    v.control(0x0000);
    v.data(0x0EEE);
    drain(&mut v);
    assert_eq!(&v.cram[..2], &[0x0E, 0xEE]);
}

#[test]
fn a_fill_writes_its_byte_after_the_word_that_starts_it() {
    let mut v = Vdp::new(false);
    v.control(0x8114);
    v.control(0x8F01);
    v.control(0x930A);
    v.control(0x9400);
    v.control(0x9780);
    v.control(0x4000);
    v.control(0x0080);
    v.data(0x1234);
    drain(&mut v);
    assert_eq!(&v.vram[..12], &[0x12, 0x34, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x12, 0x00, 0x12]);
    assert_eq!(v.dma, Dma::None);
}

#[test]
fn a_cram_read_takes_its_unused_bits_from_the_fifo_next_entry() {
    let mut v = Vdp::new(false);
    v.control(0x8104);
    v.control(0x8F02);
    v.control(0xC020);
    v.control(0x0000);
    for w in [0x1122, 0x3344, 0x5566, 0x7788, 0x99AA, 0xBBCC] {
        v.data(w);
        v.slot();
    }
    drain(&mut v);
    v.control(0x0020);
    v.control(0x0020);
    drain(&mut v);
    assert_eq!(v.read_data(), 0x5122);
}

// Nephrite_Disputes.md D-28: the acknowledge clears what the VDP asks for now, not the level the 68000 took.
#[test]
fn the_acknowledge_clears_the_request_the_vdp_is_making() {
    let mut v = Vdp::new(false);
    (v.vint_pending, v.hint_pending) = (true, true);
    v.regs[0] = 0x14;
    assert_eq!(v.level(), 4);
    v.regs[1] = 0x64;
    v.acknowledge();
    assert_eq!((v.vint_pending, v.hint_pending, v.level()), (false, true, 4), "a level 4 taken just before the frame interrupt's enable clears the frame flag");
    v.acknowledge();
    assert_eq!((v.hint_pending, v.level()), (false, 0));
}

#[test]
fn the_line_counter_interrupts_every_n_plus_one_lines() {
    let mut v = Vdp::new(false);
    v.regs[10] = 3;
    for line in 0..262 {
        v.line_start(line);
    }
    v.hint_pending = false;
    let mut again = Vec::new();
    for line in 0..262 {
        v.line_start(line);
        if std::mem::take(&mut v.hint_pending) {
            again.push(line);
        }
    }
    assert_eq!(&again[..3], &[3, 7, 11]);
    assert!(again.iter().all(|&l| l <= 224));
}

#[test]
fn the_lines_hold_nemesis_slot_counts_and_counter_ranges() {
    for (h40, active, blank, first, last) in [(false, 16, 167, 0x10A, 0x109), (true, 18, 205, 0x14A, 0x149)] {
        let t = timing(h40);
        assert_eq!((t.active.len(), t.blank.len()), (active, blank));
        assert_eq!((t.h(0), t.h(LINE - 1)), (first, last));
    }
    let t = timing(true);
    assert!(t.hblank(0) == false && t.hblank(t.vint));
}

/// The blanking flag rises two pixels after the V counter's step into line 224 and falls two after the step into
/// the last line, in both widths (the board's status samples, Nephrite_Disputes.md D-12).
#[test]
fn the_blanking_flag_changes_two_pixels_after_the_v_counter() {
    for (h40, r12, edge) in [(true, 0x81, 0x14C), (false, 0x00, 0x10C)] {
        let mut v = Vdp::new(false);
        (v.regs[1], v.regs[12]) = (0x44, r12);
        let t = timing(h40);
        let at = (0..LINE).find(|&m| t.h(m) == edge).unwrap();
        for (line, before, after) in [(224, false, true), (261, true, false)] {
            assert_eq!((v.status(line, at - 1) & 8 != 0, v.status(line, at) & 8 != 0), (before, after), "line {line}, H40 {h40}");
        }
    }
}

/// The V counter's jumps and line counts as the board showed them (Nephrite_Disputes.md D-4).
#[test]
fn the_v_counter_jumps_where_the_board_does() {
    let jumps = |pal: bool, r1: u8, interlace: u8, odd: bool| {
        let mut v = Vdp::new(pal);
        v.regs[1] = r1;
        (v.interlace, v.odd) = (interlace, odd);
        let seq: Vec<u16> = (0..v.lines()).map(|l| v.v_counter(l)).collect();
        let jump = seq.windows(2).find(|p| p[1] != (p[0] + 1) & 0x1FF).map(|p| (p[0], p[1]));
        (v.lines(), jump)
    };
    assert_eq!(jumps(false, 0x44, 0, false), (262, Some((0xEA, 0x1E5))));
    assert_eq!(jumps(false, 0x4C, 0, false), (512, None));
    assert_eq!(jumps(true, 0x44, 0, false), (313, Some((0x102, 0x1CA))));
    assert_eq!(jumps(true, 0x4C, 0, false), (313, Some((0x10A, 0x1D2))));
    assert_eq!(jumps(false, 0x44, 3, true), (263, Some((0xEA, 0x1E4))));
    assert_eq!(jumps(false, 0x44, 3, false), (262, Some((0xEA, 0x1E5))));
    assert_eq!(jumps(true, 0x44, 1, true), (313, Some((0x101, 0x1C9))));
    assert_eq!(jumps(true, 0x44, 1, false), (312, Some((0x101, 0x1CA))));
    let mut v = Vdp::new(false);
    v.interlace = 1;
    assert_eq!((v.v_read(0x23), v.v_read(0xEB)), (0x22, 0xE5));
    v.interlace = 3;
    assert_eq!((v.v_read(0x43), v.v_read(0xEB)), (0x86, 0xCB));
}
