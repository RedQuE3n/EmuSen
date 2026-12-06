use super::*;

/// A ROM whose bank 0 at $8000 holds `code`, and a GSU started there as the S-CPU starts it.
fn run(code: &[u8], ram: &mut [u8]) -> Gsu {
    let mut rom = vec![0u8; 0x10_0000];
    rom[..code.len()].copy_from_slice(code);
    let mut g = Gsu::new(true);
    g.io_write(0x303A, 0x18, &rom, ram);
    g.io_write(0x301E, 0x00, &rom, ram);
    g.io_write(0x301F, 0x80, &rom, ram);
    g.run_to(100_000, &rom, ram);
    g
}

// fullsnes's ALU table: IBT loads a sign-extended byte, ADD and SUB set the flags, and TO/FROM pick the registers.
#[test]
fn the_alu_adds_and_subtracts_with_the_prefixes() {
    let mut ram = vec![0u8; 0x8000];
    // IBT R1,#7F; IBT R2,#01; FROM R1; TO R3; ADD R2; STOP; NOP
    let g = run(&[0xA1, 0x7F, 0xA2, 0x01, 0xB1, 0x13, 0x52, 0x00, 0x01], &mut ram);
    assert_eq!(g.r[3], 0x80);
    assert_eq!(g.sfr & (sfr::OV | sfr::S | sfr::Z | sfr::GO), 0);
    assert!(g.sfr & sfr::IRQ != 0);
}

// fullsnes, "Jump Notes": the byte after a branch is executed before its target.
#[test]
fn a_branch_executes_the_byte_after_it() {
    let mut ram = vec![0u8; 0x8000];
    // BRA +2 (from the byte after it); INC R1 (the delay byte); INC R2 (skipped); INC R3; STOP; NOP
    let g = run(&[0x05, 0x02, 0xD1, 0xD2, 0xD3, 0x00, 0x01], &mut ram);
    assert_eq!((g.r[1], g.r[2], g.r[3]), (1, 0, 1));
}

// PLOT at 2 bits in the 128-high screen: the pixel's two bitplanes at its tile row (fullsnes's address formula).
#[test]
fn plot_writes_a_pixels_bitplanes() {
    let mut ram = vec![0u8; 0x8000];
    // IBT R0,#03; COLOR; IBT R1,#09; IBT R2,#0A; PLOT; STOP; NOP
    let g = run(&[0xA0, 0x03, 0x4E, 0xA1, 0x09, 0xA2, 0x0A, 0x4C, 0x00, 0x01], &mut ram);
    assert_eq!(g.r[1], 10);
    let row = (9 / 8) * 0x10 * 16 + (10 / 8) * 16 + (10 & 7) * 2;
    assert_eq!((ram[row], ram[row + 1]), (0x40, 0x40));
}
