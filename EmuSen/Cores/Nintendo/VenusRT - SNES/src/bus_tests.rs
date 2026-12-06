use super::*;

fn system(map_mode: u8) -> System {
    let mut rom = vec![0u8; 0x10_0000];
    let at = if map_mode & 1 == 1 { 0xFFC0 } else { 0x7FC0 };
    rom[at + 0x15] = map_mode;
    rom[at + 0x16] = 0x02;
    rom[at + 0x18] = 0x03;
    rom[at + 0x1C..at + 0x20].copy_from_slice(&[0xFF, 0xFF, 0x00, 0x00]);
    System::new(Cartridge::new(&rom).unwrap())
}

// fullsnes's table, region by region, and MEMSEL moving only banks $80-$FF's ROM.
#[test]
fn each_region_takes_its_documented_master_clocks() {
    let mut s = system(0x20);
    let table = [(0x00_0000, 8), (0x00_1FFF, 8), (0x00_2100, 6), (0x00_3FFF, 6), (0x00_4016, 12), (0x00_41FF, 12), (0x00_4200, 6), (0x00_5FFF, 6),
        (0x00_6000, 8), (0x00_8000, 8), (0x80_8000, 8), (0x40_0000, 8), (0x7E_0000, 8), (0xC0_0000, 8), (0x80_0000, 8)];
    for (a, c) in table {
        assert_eq!(s.speed(a), c, "{a:06X}");
    }
    s.write(0x00_420D, 1, pin::VDA);
    for (a, c) in [(0x80_8000, 6), (0xC0_0000, 6), (0xFF_FFFF, 6), (0x00_8000, 8), (0x40_0000, 8), (0x7F_0000, 8), (0x80_1000, 8), (0x80_6000, 8)] {
        assert_eq!(s.speed(a), c, "{a:06X} with FastROM");
    }
}

#[test]
fn a_line_holds_one_refresh_and_a_field_one_short_line() {
    let mut s = system(0x20);
    let mut refreshes = 0;
    let start_of = |s: &System| s.timing.clock - s.timing.line_clock as u64;
    while s.timing.frame < 1 {
        s.idle(0, 0);
    }
    let one = start_of(&s);
    while s.timing.frame < 3 {
        let before = s.timing.refreshed;
        s.idle(0, 0);
        refreshes += (!before && s.timing.refreshed) as u32;
    }
    assert_eq!(start_of(&s) - one, 2 * 262 * LINE as u64 - 4);
    assert_eq!(refreshes, 2 * 262);
}

#[test]
fn open_bus_is_the_last_value_and_the_wram_port_increments() {
    let mut s = system(0x20);
    s.write(0x7E_1234, 0x5A, pin::VDA);
    assert_eq!(s.read(0x00_5000, pin::VDA), 0x5A);
    assert_eq!(s.read(0x00_1234, pin::VDA), 0x5A);
    for (r, v) in [(0x2181, 0x34), (0x2182, 0x12), (0x2183, 0x00)] {
        s.write(r, v, pin::VDA);
    }
    assert_eq!(s.read(0x00_2180, pin::VDA), 0x5A);
    s.write(0x00_2180, 0xA5, pin::VDA);
    assert_eq!(s.wram[0x1235], 0xA5);
    s.write(0x00_1000, 0x77, 0);
    assert_eq!((s.wram[0x1000], s.mdr), (0, 0xA5));
    s.write(0x70_0010, 0x42, pin::VDA);
    assert_eq!(s.read(0xF0_0010, pin::VDA), 0x42);
}

// D-24: CLC's second cycle at $2180 advances the WRAM port, in 6 clocks, leaving the MDR; ROM and the interrupt's cycle read nothing.
#[test]
fn an_implied_instructions_internal_cycle_reads_a_b_bus_register() {
    let mut s = system(0x20);
    s.write(0x00_2181, 0x10, pin::VDA);
    s.wram[0x10] = 0x99;
    s.mdr = 0x3C;
    let clock = s.timing.clock;
    s.implied_cycle(0x80_2180, 0);
    assert_eq!((s.wram_address, s.mdr, s.timing.clock - clock), (0x11, 0x3C, 6));
    s.idle(0x00_2180, 0);
    s.implied_cycle(0x40_2180, 0);
    s.implied_cycle(0x00_8180, 0);
    assert_eq!(s.wram_address, 0x11);
    let mut cpu = crate::cpu::Cpu { pc: 0x2180, p: 0x34, e: true, s: 0x1FF, ..Default::default() };
    cpu.execute(&mut s, 0x18);
    assert_eq!(s.wram_address, 0x12);
}
