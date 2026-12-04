//! MercuryRT on the core ABI v1 alone: what B4 moved into the core from its C# shim, the battery rule, the CPU's
//! registers, the disassembly and palette RAM's spaces. See EmuSen_Backend.md §17.2 (L4, D1, D5, D10).

use emusen_native::core::{Core, Create, File, Reference, Settings, TraceRecord, caps, status};
use emusen_native::debug::{cdl, cdl_cfg, cdl_write, disasm, hw_event, hw_event_flag, hw_events, raster, stop, trace_cfg, trace_rec};
use emusen_native::ffi::StateMachine;
use mercuryrt::machine::{Machine, RUN_CONTINUING};
use mercuryrt::memory::cartridge::{HEADER_CHECKSUM_ADDRESS, header_checksum};

/// A 32K image of cartridge type `kind` with 8K of RAM (`$02`): at `$100` a jump to `$150`, there a jump to itself.
fn rom(kind: u8) -> Vec<u8> {
    let mut rom = vec![0u8; 0x8000];
    rom[0x100..0x104].copy_from_slice(&[0x00, 0xC3, 0x50, 0x01]);
    rom[0x150..0x152].copy_from_slice(&[0x18, 0xFE]);
    rom[0x147] = kind;
    rom[0x149] = 0x02;
    rom[HEADER_CHECKSUM_ADDRESS] = header_checksum(&rom);
    rom
}

fn create<'a>(image: &'a [u8], files: Vec<File<'a>>) -> Result<Machine, i32> {
    let request = Create {
        image,
        settings: Settings::parse(b"Model=Auto").unwrap(),
        files,
        pixel_formats: 1,
        host_abi_version: 0,
        shared_removable: false,
        shared_console: false,
        device: None,
    };
    <Machine as Core>::create(&request)
}

fn cartridge_ram(m: &mut Machine) -> Vec<u8> {
    let mut ram = vec![0u8; 8192];
    <Machine as Core>::space_read(m, 2, 0, &mut ram).unwrap();
    ram
}

#[test]
fn file_0_is_listed_for_both_systems_and_kept_only_on_a_board_with_a_battery() {
    for system in ["gb", "gbc"] {
        let files = <Machine as Core>::battery_files(system).expect("a list");
        assert_eq!(files.iter().map(|b| (b.which, b.suffix.as_str())).collect::<Vec<_>>(), [(0, ".srm")]);
    }
    let save = vec![0xA5u8; 8192];
    let (with_battery, without) = (rom(0x03), rom(0x02));
    let mut kept = create(&with_battery, vec![File { which: 0, data: &save }]).unwrap();
    assert_eq!(cartridge_ram(&mut kept), save, "MBC1+RAM+BATTERY takes the save");
    let mut plain = create(&without, vec![File { which: 0, data: &save }]).unwrap();
    let mut fresh = create(&without, Vec::new()).unwrap();
    assert_eq!(cartridge_ram(&mut plain), cartridge_ram(&mut fresh), "MBC1+RAM keeps no save, so a stray one changes nothing");
    assert!(<Machine as Core>::machine_info(&plain).battery.is_empty());
}

#[test]
fn the_cpu_s_sixteen_registers_are_machine_info_s_and_debug_registers_answers_them() {
    let image = rom(0x00);
    let m = create(&image, Vec::new()).unwrap();
    let info = <Machine as Core>::machine_info(&m);
    let names: Vec<&str> = info.processors[0].registers.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["A", "F", "BC", "DE", "HL", "SP", "PC", "Z", "N", "H", "C", "IME", "HALT", "IE", "IF", "Cycles"]);
    let values = <Machine as Core>::debug_registers(&m, 0).unwrap();
    assert_eq!(values.len(), 16);
    assert_eq!((values[0], values[1], values[4], values[6]), (m.cpu.a as i64, m.cpu.f as i64, m.cpu.hl() as i64, m.cpu.pc as i64));
    assert_eq!((values[7], values[10]), ((m.cpu.f as i64 >> 7) & 1, (m.cpu.f as i64 >> 4) & 1), "Z and C are F's bits 7 and 4");
    assert_eq!(<Machine as Core>::debug_registers(&m, 1).err(), Some(status::NOT_SUPPORTED));
}

#[test]
fn the_disassembly_is_silvermillennium_sm83_s_over_the_space_named() {
    let image = rom(0x00);
    let mut m = create(&image, Vec::new()).unwrap();
    let listing = <Machine as Core>::debug_disassemble(&mut m, 0, 0, 0x100, 3).unwrap();
    let text: Vec<(u32, &str, &str)> = listing.iter().map(|i| (i.address, i.mnemonic.as_str(), i.operands.as_str())).collect();
    assert_eq!(text, [(0x100, "NOP", ""), (0x101, "JP", "$0150"), (0x104, "NOP", "")]);
    assert_eq!(listing[1].bytes, [0xC3, 0x50, 0x01]);
    assert_eq!(listing[1].reference, Some((Reference::Call, 0x150)));
    let branch = <Machine as Core>::debug_disassemble(&mut m, 0, 6, 0x150, 1).unwrap();
    assert_eq!((branch[0].mnemonic.as_str(), branch[0].operands.as_str(), branch[0].reference), ("JR", "$0150", Some((Reference::Call, 0x150))));
    assert_eq!(<Machine as Core>::debug_disassemble(&mut m, 1, 0, 0, 1).err(), Some(status::NOT_SUPPORTED));
    assert_eq!(<Machine as Core>::debug_disassemble(&mut m, 0, 9, 0, 1).err(), Some(status::NO_SUCH_SPACE));
}

#[test]
fn palette_ram_is_two_read_only_spaces_of_64_bytes() {
    let image = rom(0x00);
    let mut m = create(&image, Vec::new()).unwrap();
    let info = <Machine as Core>::machine_info(&m);
    for (id, name) in [(7u32, "BGPAL"), (8, "OBJPAL")] {
        let space = info.spaces.iter().find(|s| s.id == id).expect("listed");
        assert_eq!((space.name.as_str(), space.read_only), (name, true));
        assert_eq!(<Machine as Core>::space_size(&m, id), Ok(64));
    }
    assert!(info.spaces[0].read_only, "the ROM is read only");
    assert_eq!(<Machine as Core>::space_write(&mut m, 0, 0x150, &[0x12]).err(), Some(status::READ_ONLY));
    let mut obj = [0u8; 64];
    <Machine as Core>::space_read(&mut m, 8, 0, &mut obj).unwrap();
    assert_eq!(&obj[..], &m.bus.ppu.obj_palette_ram[..]);
}

fn colour_rom() -> Vec<u8> {
    let mut rom = rom(0x00);
    rom[0x143] = 0x80;
    rom[HEADER_CHECKSUM_ADDRESS] = header_checksum(&rom);
    rom
}

#[test]
fn the_units_are_listed_from_256_each_answered_with_its_count() {
    let (mono, colour) = (rom(0x00), colour_rom());
    for (image, hdma) in [(&mono, false), (&colour, true)] {
        let mut m = create(image, Vec::new()).unwrap();
        for _ in 0..2 {
            let mut detail = 0;
            <Machine as Core>::advance(&mut m, &mut detail).unwrap();
        }
        let units = <Machine as Core>::units(&m);
        let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
        let expected: &[&str] = if hdma { &["PPU", "APU", "Timer", "Pulse 1", "Pulse 2", "Wave", "Noise", "HDMA"] } else { &["PPU", "APU", "Timer", "Pulse 1", "Pulse 2", "Wave", "Noise"] };
        assert_eq!(names, expected);
        for (i, u) in units.iter().enumerate() {
            assert_eq!(u.id, 256 + i as u32);
            assert_eq!(<Machine as Core>::debug_registers(&m, u.id).unwrap().len(), u.registers.len(), "{}", u.name);
        }
        assert_eq!(units[0].registers.len(), if hdma { 19 } else { 14 }, "the colour registers only in colour mode");
        let ppu = <Machine as Core>::debug_registers(&m, 256).unwrap();
        let mut stat = [0u8];
        <Machine as Core>::space_read(&mut m, 6, 0xFF41, &mut stat).unwrap();
        assert_eq!((ppu[0], ppu[1], ppu[4]), (m.bus.ppu.lcdc as i64, stat[0] as i64, m.bus.ppu.ly as i64), "LCDC, STAT as read, LY");
        let apu = <Machine as Core>::debug_registers(&m, 257).unwrap();
        let mut nr52 = [0u8];
        <Machine as Core>::space_read(&mut m, 6, 0xFF26, &mut nr52).unwrap();
        assert_eq!((apu.len(), apu[22]), (25, nr52[0] as i64), "the sound registers as read, then Power and SeqStep");
        assert_eq!(<Machine as Core>::debug_registers(&m, 256 + units.len() as u32).err(), Some(status::NOT_SUPPORTED));
    }
}

fn program_rom(kind: u8, cgb: u8, program: &[u8], more: &[(usize, &[u8])]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x8000];
    rom[0x100..0x104].copy_from_slice(&[0x00, 0xC3, 0x50, 0x01]);
    rom[0x150..0x150 + program.len()].copy_from_slice(program);
    for (at, bytes) in more {
        rom[*at..*at + bytes.len()].copy_from_slice(bytes);
    }
    rom[0x143] = cgb;
    rom[0x147] = kind;
    rom[0x149] = 0x02;
    rom[HEADER_CHECKSUM_ADDRESS] = header_checksum(&rom);
    rom
}

#[test]
fn capabilities_phases_and_space_load_flags_are_declared() {
    let required = caps::PHASES
        | caps::DEBUG_READS
        | caps::DEBUG_SET_REGISTER
        | caps::DEBUG_DISASSEMBLE_EX
        | caps::DEBUG_TRACE
        | caps::DEBUG_EVENTS
        | caps::DEBUG_CDL;
    assert_eq!(<Machine as Core>::CAPABILITIES & required, required);
    let image = rom(0x00);
    let mut m = create(&image, Vec::new()).unwrap();
    let info = <Machine as Core>::machine_info(&m);
    assert_eq!(info.phases, ["frame"]);
    for s in &info.spaces {
        assert_eq!(s.reports_loads, (0..=5).contains(&s.id), "space {}", s.name);
    }
    let mut detail = 0;
    <Machine as Core>::advance(&mut m, &mut detail).unwrap();
    let phases = <Machine as Core>::phases(&m);
    assert_eq!(phases.len(), 1);
    assert!(phases[0] >= 0);
}

#[test]
fn debug_set_register_updates_sm83_and_units_and_rejects_read_only() {
    let image = rom(0x00);
    let mut m = create(&image, Vec::new()).unwrap();
    // SM83 registers with bit-width and F low-nibble masking.
    <Machine as Core>::debug_set_register(&mut m, 0, 0, 0x1AB).unwrap();
    <Machine as Core>::debug_set_register(&mut m, 0, 1, 0xFF).unwrap();
    <Machine as Core>::debug_set_register(&mut m, 0, 2, 0x1_1234).unwrap();
    <Machine as Core>::debug_set_register(&mut m, 0, 6, 0x0250).unwrap();
    <Machine as Core>::debug_set_register(&mut m, 0, 8, 0).unwrap(); // clear N
    <Machine as Core>::debug_set_register(&mut m, 0, 11, 1).unwrap(); // IME
    <Machine as Core>::debug_set_register(&mut m, 0, 13, 0x1F).unwrap(); // IE
    <Machine as Core>::debug_set_register(&mut m, 0, 14, 0xFF).unwrap(); // IF masked to 5 bits
    let regs = <Machine as Core>::debug_registers(&m, 0).unwrap();
    assert_eq!((regs[0], regs[1], regs[2], regs[6]), (0xAB, 0xB0, 0x1234, 0x0250));
    assert_eq!((regs[7], regs[8], regs[11], regs[13], regs[14]), (1, 0, 1, 0x1F, 0x1F));
    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 0, 15, 0), Err(status::READ_ONLY));
    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 0, 16, 0), Err(status::NOT_SUPPORTED));
    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 1, 0, 0), Err(status::NOT_SUPPORTED));

    // PPU, APU, Timer, and channel units on DMG.
    <Machine as Core>::debug_set_register(&mut m, 256, 2, 0x33).unwrap(); // SCY
    <Machine as Core>::debug_set_register(&mut m, 256, 3, 0x44).unwrap(); // SCX
    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 256, 4, 1), Err(status::READ_ONLY)); // LY
    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 256, 11, 0), Err(status::READ_ONLY)); // Mode
    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 256, 12, 0), Err(status::READ_ONLY)); // Dot
    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 256, 13, 0), Err(status::READ_ONLY)); // WindowLine
    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 256, 14, 1), Err(status::NOT_SUPPORTED)); // VBK not on DMG
    let ppu = <Machine as Core>::debug_registers(&m, 256).unwrap();
    assert_eq!((ppu[2], ppu[3]), (0x33, 0x44));

    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 257, 24, 1), Err(status::READ_ONLY)); // SeqStep
    <Machine as Core>::debug_set_register(&mut m, 258, 0, 0x2A).unwrap(); // DIV
    <Machine as Core>::debug_set_register(&mut m, 258, 1, 0x55).unwrap(); // TIMA
    <Machine as Core>::debug_set_register(&mut m, 258, 2, 0x66).unwrap(); // TMA
    <Machine as Core>::debug_set_register(&mut m, 258, 3, 0xFF).unwrap(); // TAC (3 bits)
    assert_eq!(<Machine as Core>::debug_registers(&m, 258).unwrap(), [0x2A, 0x55, 0x66, 0x07]);
    <Machine as Core>::debug_set_register(&mut m, 259, 3, 0xFFFF).unwrap(); // Pulse 1 Freq (11 bits)
    assert_eq!(<Machine as Core>::debug_registers(&m, 259).unwrap()[3], 0x7FF);
    assert_eq!(<Machine as Core>::debug_set_register(&mut m, 263, 0, 1), Err(status::NOT_SUPPORTED)); // HDMA absent on DMG

    // CGB-only PPU registers and HDMA unit.
    let cgb_image = colour_rom();
    let mut cgb = create(&cgb_image, Vec::new()).unwrap();
    <Machine as Core>::debug_set_register(&mut cgb, 256, 14, 3).unwrap(); // VBK masked to 1 bit
    <Machine as Core>::debug_set_register(&mut cgb, 256, 15, 0xF).unwrap(); // SVBK masked to 3 bits
    <Machine as Core>::debug_set_register(&mut cgb, 263, 0, 5).unwrap(); // HDMA BlocksLeft
    <Machine as Core>::debug_set_register(&mut cgb, 263, 2, 0xC100).unwrap(); // HDMA Source
    let cgb_ppu = <Machine as Core>::debug_registers(&cgb, 256).unwrap();
    assert_eq!((cgb_ppu[14], cgb_ppu[15]), (1, 7));
    let hdma = <Machine as Core>::debug_registers(&cgb, 263).unwrap();
    assert_eq!((hdma[0], hdma[2]), (5, 0xC100));
}

#[test]
fn debug_disassemble_ex_delegates_zero_flags_and_rejects_nonzero() {
    let image = rom(0x00);
    let mut m = create(&image, Vec::new()).unwrap();
    let base = <Machine as Core>::debug_disassemble(&mut m, 0, 0, 0x100, 3).unwrap();
    let ex = <Machine as Core>::debug_disassemble_ex(&mut m, 0, 0, 0x100, 3, disasm::AUTO).unwrap();
    fn shape(v: &[emusen_native::core::Instruction]) -> Vec<(u32, &str, &str, &[u8], Option<(Reference, u32)>)> {
        v.iter().map(|i| (i.address, i.mnemonic.as_str(), i.operands.as_str(), i.bytes.as_slice(), i.reference)).collect()
    }
    assert_eq!(shape(&ex), shape(&base));
    assert_eq!(<Machine as Core>::debug_disassemble_ex(&mut m, 0, 0, 0x100, 1, disasm::M8).err(), Some(status::NOT_SUPPORTED));
    assert_eq!(<Machine as Core>::debug_disassemble_ex(&mut m, 0, 0, 0x100, 1, disasm::THUMB).err(), Some(status::NOT_SUPPORTED));
}

#[test]
fn debug_trace_records_instructions_and_stops_on_ring_full() {
    // LD HL,$C000; LD A,$42; LD (HL),A; LD B,(HL); CALL $0160; JR self; at $0160: RET
    let prog = [0x21, 0x00, 0xC0, 0x3E, 0x42, 0x77, 0x46, 0xCD, 0x60, 0x01, 0x18, 0xFE];
    let image = program_rom(0x00, 0x00, &prog, &[(0x160, &[0xC9])]);
    let mut m = create(&image, Vec::new()).unwrap();
    assert_eq!(<Machine as Core>::debug_set_trace(&mut m, 0b10, 0), Err(status::NOT_SUPPORTED));
    assert_eq!(<Machine as Core>::debug_set_trace(&mut m, 1, 1 << 31), Err(status::NOT_SUPPORTED));

    m.hooks.capacity = 8;
    <Machine as Core>::debug_set_trace(&mut m, 1, trace_cfg::CLEAR | trace_cfg::MEMORY | trace_cfg::REGISTERS).unwrap();
    let mut detail = 0;
    assert_eq!(<Machine as Core>::debug_run_frame(&mut m, 0, &mut detail), Ok(stop::RING));
    assert_eq!(<Machine as Core>::debug_trace_waiting(&m), Ok(8));

    let mut out = vec![TraceRecord::default(); 8];
    assert_eq!(<Machine as Core>::debug_trace_drain(&mut m, &mut out), Ok(8));
    assert_eq!(<Machine as Core>::debug_trace_waiting(&m), Ok(0));
    assert_eq!(out[0].size as usize, std::mem::size_of::<TraceRecord>());
    // Instruction 0: NOP at $0100; 1: JP $0150 at $0101; 2: LD HL,$C000; 3: LD A,$42; 4: LD (HL),A; 5: LD B,(HL); 6: CALL $0160; 7: RET
    assert_eq!((out[0].pc, out[0].insn_len, out[0].insn_bytes[0]), (0x100, 1, 0x00));
    assert_eq!((out[1].pc, out[1].insn_len, out[1].flags & trace_rec::BRANCH_TAKEN), (0x101, 3, trace_rec::BRANCH_TAKEN));
    assert_eq!(out[4].pc, 0x155);
    assert_eq!(out[4].flags & trace_rec::MEM_WRITE, trace_rec::MEM_WRITE);
    assert_eq!((out[4].mem_addr, out[4].mem_value, out[4].mem_space), (0xC000, 0x42, 3));
    assert_eq!((out[4].reg_count, out[4].reg_indices[0], out[4].regs[0]), (7, 0, 0x42));
    assert_eq!(out[5].flags & trace_rec::MEM_READ, trace_rec::MEM_READ);
    assert_eq!((out[5].mem_addr, out[5].mem_value, out[5].mem_space), (0xC000, 0x42, 3));
    assert_ne!(out[6].flags & trace_rec::CALL, 0);
    assert_ne!(out[7].flags & trace_rec::RETURN, 0);

    // Trace configuration persists across state_load.
    let mut saved = vec![0u8; m.state_size()];
    m.save_state(&mut saved).unwrap();
    m.load_state(&saved).unwrap();
    assert_eq!(m.debug.trace_mask, 1);
}

#[test]
fn debug_events_raster_and_scanline_dot_halt_work() {
    // MBC1 write, SCX write/read, BGP write, VRAM write, OAM write, APU NR50 write, OAM DMA write, enable VBlank IRQ, HALT loop.
    let prog = [
        0x3E, 0x01, 0xEA, 0x00, 0x20, // LD A,$01; LD ($2000),A (MAPPER)
        0x3E, 0x12, 0xE0, 0x43, // LD A,$12; LDH ($43),A (SCX PPU_WRITE)
        0xF0, 0x43, // LDH A,($43) (SCX PPU_READ)
        0x3E, 0xE4, 0xE0, 0x47, // LD A,$E4; LDH ($47),A (BGP PALETTE_WRITE + PPU_WRITE)
        0x3E, 0x55, 0xEA, 0x00, 0x80, // LD ($8000),A (VRAM_WRITE)
        0x3E, 0x20, 0xEA, 0x00, 0xFE, // LD ($FE00),A (OAM_WRITE)
        0x3E, 0x77, 0xE0, 0x24, // LDH ($24),A (APU)
        0x3E, 0xC0, 0xE0, 0x46, // LDH ($46),A (OAM DMA)
        0x3E, 0x01, 0xE0, 0xFF, // IE = VBlank
        0xFB, 0x76, 0x18, 0xFD, // EI; HALT; JR -3
    ];
    let image = program_rom(0x01, 0x00, &prog, &[(0x40, &[0xD9])]);
    let mut m = create(&image, Vec::new()).unwrap();

    assert_eq!(<Machine as Core>::debug_set_events(&mut m, 0, raster::NONE, 10), Err(status::NOT_SUPPORTED));
    assert_eq!(<Machine as Core>::debug_set_events(&mut m, 1 << 31, raster::NONE, raster::NONE), Err(status::NOT_SUPPORTED));

    // Raster stop on scanline 10, dot 100.
    let cats = hw_event::PPU_WRITE | hw_event::PPU_READ | hw_event::VRAM_WRITE | hw_event::PALETTE_WRITE | hw_event::OAM_WRITE | hw_event::DMA | hw_event::APU | hw_event::MAPPER | hw_event::IRQ;
    <Machine as Core>::debug_set_events(&mut m, cats, 10, 100).unwrap();
    let mut detail = 0;
    assert_eq!(<Machine as Core>::debug_run_frame(&mut m, 0, &mut detail), Ok(stop::SCANLINE | stop::DOT));
    let pos = <Machine as Core>::debug_raster(&m).unwrap();
    assert_eq!((pos.total_scanlines, pos.dots_per_scanline), (154, 456));
    assert_eq!((pos.scanline, detail), (10, ((pos.scanline as u64) << 32) | (pos.dot as u64)));
    assert!(pos.dot >= 100);
    assert_ne!(pos.flags & raster::DISPLAY_ENABLED, 0);
    assert!(!<Machine as Core>::debug_events(&m, hw_events::CURRENT_FRAME).unwrap().is_empty());

    // Continuing past the raster stop must NOT re-trigger at the same (ly, dot).
    assert_eq!(<Machine as Core>::debug_run_frame(&mut m, RUN_CONTINUING, &mut detail), Ok(stop::FRAME));
    assert!(<Machine as Core>::debug_events(&m, hw_events::CURRENT_FRAME).unwrap().is_empty());
    let last = <Machine as Core>::debug_events(&m, hw_events::LAST_FRAME).unwrap();
    for expected_cat in [hw_event::MAPPER, hw_event::PPU_WRITE, hw_event::PPU_READ, hw_event::PALETTE_WRITE, hw_event::VRAM_WRITE, hw_event::OAM_WRITE, hw_event::APU, hw_event::DMA, hw_event::IRQ] {
        assert!(last.iter().any(|e| e.category == expected_cat), "missing HW event category {expected_cat:#x}");
    }

    // Stop on scanline 144 (VBlank) with dot = NONE, then ANY scanline at dot = 80.
    <Machine as Core>::debug_set_events(&mut m, 0, 144, raster::NONE).unwrap();
    assert_eq!(<Machine as Core>::debug_run_frame(&mut m, 0, &mut detail), Ok(stop::SCANLINE));
    let vb = <Machine as Core>::debug_raster(&m).unwrap();
    assert_eq!(vb.scanline, 144);
    assert_ne!(vb.flags & raster::VBLANK, 0);

    <Machine as Core>::debug_set_events(&mut m, 0, raster::ANY, 80).unwrap();
    assert_eq!(<Machine as Core>::debug_run_frame(&mut m, RUN_CONTINUING, &mut detail), Ok(stop::DOT));
    let d1 = <Machine as Core>::debug_raster(&m).unwrap();
    assert_eq!(<Machine as Core>::debug_run_frame(&mut m, RUN_CONTINUING, &mut detail), Ok(stop::DOT));
    let d2 = <Machine as Core>::debug_raster(&m).unwrap();
    assert_ne!(d1.scanline, d2.scanline);

    // CGB HDMA event sets HDMA flag.
    let cgb_prog = [
        0x3E, 0x01, 0xE0, 0x51, // HDMA1 = $01
        0x3E, 0x00, 0xE0, 0x52, // HDMA2 = $00
        0x3E, 0x00, 0xE0, 0x53, // HDMA3 = $00
        0x3E, 0x00, 0xE0, 0x54, // HDMA4 = $00
        0x3E, 0x80, 0xE0, 0x55, // HDMA5 = $80 (1 block HBlank HDMA)
        0x3E, 0x80, 0xE0, 0x68, // BCPS = $80
        0x3E, 0x1F, 0xE0, 0x69, // BCPD = $1F (PALETTE_WRITE)
        0x18, 0xFE,
    ];
    let cgb_img = program_rom(0x00, 0x80, &cgb_prog, &[]);
    let mut cgb = create(&cgb_img, Vec::new()).unwrap();
    <Machine as Core>::debug_set_events(&mut cgb, hw_event::DMA | hw_event::PALETTE_WRITE, raster::NONE, raster::NONE).unwrap();
    assert_eq!(<Machine as Core>::debug_run_frame(&mut cgb, 0, &mut detail), Ok(stop::FRAME));
    let cgb_events = <Machine as Core>::debug_events(&cgb, hw_events::LAST_FRAME).unwrap();
    assert!(cgb_events.iter().any(|e| e.category == hw_event::DMA && e.flags & hw_event_flag::HDMA as u8 != 0));
    assert!(cgb_events.iter().any(|e| e.category == hw_event::PALETTE_WRITE && e.address == 0xFF69));
}

#[test]
fn debug_cdl_tracks_all_bits_and_write_modes() {
    // Write a non-zero tile in VRAM, read ROM data at $0200, write/read WRAM $C010 and HRAM $FF90, CALL $0180, JR $0178.
    let prog = [
        0x3E, 0xFF, 0xEA, 0x00, 0x80, // LD ($8000),$FF (VRAM tile 0 row 0)
        0xFA, 0x00, 0x02, // LD A,($0200) (ROM DATA_READ)
        0xEA, 0x10, 0xC0, // LD ($C010),A (WRAM DATA_WRITE)
        0xFA, 0x10, 0xC0, // LD A,($C010) (WRAM DATA_READ)
        0xE0, 0x90, // LDH ($90),A (HRAM DATA_WRITE)
        0xF0, 0x90, // LDH A,($90) (HRAM DATA_READ)
        0xCD, 0x80, 0x01, // CALL $0180 (SUB_ENTRY)
        0x18, 0x02, // JR +2 -> $0169 (JUMP_TARGET)
        0x00, 0x00,
        0x18, 0xFE, // $0169: JR self
    ];
    let image = program_rom(0x00, 0x00, &prog, &[(0x180, &[0xC9]), (0x200, &[0xAB])]);
    let mut m = create(&image, Vec::new()).unwrap();

    // Unsupported and invalid spaces.
    assert_eq!(<Machine as Core>::debug_set_cdl(&mut m, 4, cdl_cfg::ARM), Err(status::NOT_SUPPORTED));
    assert_eq!(<Machine as Core>::debug_set_cdl(&mut m, 6, cdl_cfg::ARM), Err(status::NOT_SUPPORTED));
    assert_eq!(<Machine as Core>::debug_set_cdl(&mut m, 9, cdl_cfg::ARM), Err(status::NO_SUCH_SPACE));
    assert_eq!(<Machine as Core>::debug_cdl_read(&m, 0).unwrap().len(), 0);

    for space in [0u32, 1, 2, 3, 5] {
        <Machine as Core>::debug_set_cdl(&mut m, space, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
    }
    let mut detail = 0;
    assert_eq!(<Machine as Core>::debug_run_frame(&mut m, 0, &mut detail), Ok(stop::FRAME));

    let rom_cdl = <Machine as Core>::debug_cdl_read(&m, 0).unwrap();
    let vram_cdl = <Machine as Core>::debug_cdl_read(&m, 1).unwrap();
    let wram_cdl = <Machine as Core>::debug_cdl_read(&m, 3).unwrap();
    let hram_cdl = <Machine as Core>::debug_cdl_read(&m, 5).unwrap();

    assert_ne!(rom_cdl[0x100] & cdl::EXEC_OPCODE as u8, 0);
    assert_ne!(rom_cdl[0x102] & cdl::EXEC_OPERAND as u8, 0);
    assert_ne!(rom_cdl[0x200] & cdl::DATA_READ as u8, 0);
    assert_ne!(rom_cdl[0x180] & cdl::SUB_ENTRY as u8, 0);
    assert_ne!(rom_cdl[0x169] & cdl::JUMP_TARGET as u8, 0);
    assert_ne!(vram_cdl[0x0000] & cdl::DATA_WRITE as u8, 0);
    assert_ne!(vram_cdl[0x1800] & cdl::DRAWN_PPU as u8, 0);
    assert_ne!(vram_cdl[0x0000] & cdl::DRAWN_PPU as u8, 0);
    assert_eq!(wram_cdl[0x10] & (cdl::DATA_READ | cdl::DATA_WRITE) as u8, (cdl::DATA_READ | cdl::DATA_WRITE) as u8);
    assert_eq!(hram_cdl[0x10] & (cdl::DATA_READ | cdl::DATA_WRITE) as u8, (cdl::DATA_READ | cdl::DATA_WRITE) as u8);

    // CDL write SET / OR and CLEAR.
    assert_eq!(<Machine as Core>::debug_cdl_write(&mut m, 3, 0x20, &[0x05], cdl_write::SET), Ok(1));
    assert_eq!(<Machine as Core>::debug_cdl_write(&mut m, 3, 0x20, &[0x10], cdl_write::OR), Ok(1));
    assert_eq!(<Machine as Core>::debug_cdl_read(&m, 3).unwrap()[0x20], 0x15);
    <Machine as Core>::debug_set_cdl(&mut m, 3, cdl_cfg::CLEAR).unwrap();
    assert_eq!(<Machine as Core>::debug_cdl_read(&m, 3).unwrap()[0x20], 0);
}
