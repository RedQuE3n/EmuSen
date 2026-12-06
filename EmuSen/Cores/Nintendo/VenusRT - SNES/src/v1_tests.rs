use super::*;

#[test]
fn create_refuses_what_it_cannot_take_and_the_spaces_reach_the_machine() {
    let image = crate::machine::tests::rom(&[0x80, 0xFE]);
    assert_eq!(open(&image[..0x4000], &[]).err(), Some(STATUS_IMAGE_TOO_SHORT));
    assert_eq!(open(&image, &[File { which: 1, data: &[0; 63] }]).err(), Some(status::BAD_FILE));
    assert!(open(&image, &[File { which: 1, data: &[0; 64] }]).unwrap().sys.apu.boot_file);
    assert_eq!(open(&image, &[File { which: 2, data: &[1] }]).err(), Some(status::BAD_FILE));
    assert_eq!(open(&image, &[File { which: 4, data: &[1] }]).err(), Some(status::BAD_FILE));
    let mut m = open(&image, &[File { which: 0, data: &[1, 2] }]).unwrap();
    assert_eq!(m.sys.apu.cpu.pc, 0xFFC0);
    assert_eq!(Core::space_size(&m, 0), Ok(0x100_0000));
    assert_eq!(Core::space_size(&m, 6), Ok(0));
    assert_eq!(Core::space_size(&m, 8), Err(status::NO_SUCH_SPACE));
    Core::space_write(&mut m, 2, 0x1234, &[7]).unwrap();
    let mut b = [0u8; 2];
    Core::space_read(&mut m, 0, 0x7E_1234, &mut b[..1]).unwrap();
    Core::space_read(&mut m, 0, 0x00_8000, &mut b[1..]).unwrap();
    assert_eq!(b, [7, 0x80]);
    Core::space_write(&mut m, 3, 0xFFFF, &[9]).unwrap();
    Core::space_read(&mut m, 3, 0xFFFF, &mut b[..1]).unwrap();
    assert_eq!(b[0], 9);
    Core::set_buttons(&mut m, 1, 0xFFFF, 0xFFFF).unwrap();
    assert_eq!(m.pads, [0, 0x0FFF]);
}

fn machine() -> Machine {
    let mut image = crate::machine::tests::rom(&[0x80, 0xFE]);
    (image[0x7FD6], image[0x7FD8]) = (0x02, 0x03);
    let request = Create { image: &image, settings: Settings::default(), files: Vec::new(), pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None };
    <Machine as Core>::create(&request).unwrap()
}

fn state(m: &Machine) -> Vec<u8> {
    let mut v = vec![0; m.state_size()];
    m.save_state(&mut v).unwrap();
    v
}

fn named(title: &[u8], chipset: u8) -> Vec<String> {
    let mut image = crate::machine::tests::rom(&[]);
    image[0x7FC0..0x7FD5].fill(b' ');
    image[0x7FC0..0x7FC0 + title.len()].copy_from_slice(title);
    image[0x7FD6] = chipset;
    <Machine as Core>::firmware_for(&image).iter().map(|f| format!("{} {} {}", f.which, f.name, f.size)).collect()
}

// The NEC DSP named from the header and title by fullsnes's list of games; nothing for a game without one (D-38).
#[test]
fn the_firmware_is_named_from_the_header_and_title() {
    assert_eq!(named(b"SUPER MARIO WORLD", 0x02), ["1 spc700.rom 64"]);
    assert_eq!(named(b"PILOTWINGS", 0x03), ["1 spc700.rom 64", "2 dsp1.rom 8192"]);
    assert_eq!(named(b"SUPER MARIO KART", 0x05)[1], "2 dsp1b.rom 8192");
    assert_eq!(named(b"DUNGEON MASTER", 0x03)[1], "2 dsp2.rom 8192");
    assert_eq!(named(b"TOP GEAR 3000", 0x03)[1], "2 dsp4.rom 8192");
    assert_eq!(named(b"F1 ROC II", 0xF6)[1], "2 st010.rom 53248");
    assert_eq!(named(b"MORITA SHOGI", 0xF6)[1], "2 st011.rom 53248");
    assert!(<Machine as Core>::info().systems[0].firmware.iter().all(|f| f.which >= 1));
}

// Core info lists the boot program and each NEC chip a cartridge can name, as the firmware page shows them
// (EmuSen_Settings_Reference.md §4.89): a row a game's own answer repeats, and a cost that opens on one sentence.
#[test]
fn core_info_lists_every_image_a_game_can_name_with_a_summary_first() {
    let listed = <Machine as Core>::info().systems[0].firmware.clone();
    let names: Vec<&str> = listed.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["spc700.rom", "dsp1.rom", "dsp1b.rom", "dsp2.rom", "dsp3.rom", "dsp4.rom", "st010.rom", "st011.rom"]);
    for (title, chipset) in [(&b"PILOTWINGS"[..], 0x03), (b"SUPER MARIO KART", 0x05), (b"DUNGEON MASTER", 0x03), (b"SD GUNDAM GX", 0x03), (b"TOP GEAR 3000", 0x03), (b"F1 ROC II", 0xF6), (b"MORITA SHOGI", 0xF6)] {
        let mut image = crate::machine::tests::rom(&[]);
        image[0x7FC0..0x7FD5].fill(b' ');
        image[0x7FC0..0x7FC0 + title.len()].copy_from_slice(title);
        image[0x7FD6] = chipset;
        for asked in <Machine as Core>::firmware_for(&image) {
            let row = listed.iter().find(|f| f.name == asked.name).expect("a game's image is in core info");
            assert_eq!((&row.label, row.size, &row.parts, &row.replacement), (&asked.label, asked.size, &asked.parts, &asked.replacement));
        }
    }
    for f in &listed {
        match f.replacement.as_ref().unwrap() {
            Replacement::Accuracy { cost } => {
                let first = cost.split(". ").next().unwrap();
                assert!(first.len() < 100 && !first.contains("VenusRT") && !first.contains('$') && cost.len() > first.len() + 2, "{}: {first}", f.name);
            }
            Replacement::None { cost } => assert!(cost.contains("no replacement"), "{}", f.name),
            Replacement::Exact => {}
        }
    }
}

// The SA-1 catch-up setting: exact by default, refused outside its choices, and under a bound the SA-1 left behind
// while the S-CPU runs from WRAM, caught up at the frame's end and on every instruction of a debugger's frame.
#[test]
fn the_sa1_catch_up_bound_defers_only_outside_the_board_and_the_debugger() {
    for s in <Machine as Core>::settings_schema() {
        s.check().unwrap();
    }
    // LDA #$80, STA $0000, LDA #$FE, STA $0001, JMP $0000: a BRA to itself in WRAM.
    let mut image = crate::machine::tests::rom(&[0xA9, 0x80, 0x8D, 0x00, 0x00, 0xA9, 0xFE, 0x8D, 0x01, 0x00, 0x4C, 0x00, 0x00]);
    (image[0x7FD5], image[0x7FD6], image[0x7FD8]) = (0x23, 0x34, 0x03);
    let make = |text: &[u8]| <Machine as Core>::create(&Create { image: &image, settings: Settings::parse(text).unwrap(), files: Vec::new(), pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None });
    assert_eq!(make(b"").unwrap().sys.sa1_every, 1);
    assert_eq!(make(b"sa1_catch_up=3").err(), Some(status::BAD_SETTING));
    let lag = |m: &mut Machine| {
        while m.cpu.pc >= 0x8000 {
            m.step();
        }
        for _ in 0..3 {
            m.step();
        }
        m.sys.timing.clock - m.sys.cart.sa1.as_ref().unwrap().clock.min(m.sys.timing.clock)
    };
    assert_eq!(lag(&mut make(b"sa1_catch_up=1").unwrap()), 0);
    let mut bound = make(b"sa1_catch_up=16").unwrap();
    assert!(lag(&mut bound) > 0);
    bound.run_frame();
    assert!(bound.sys.cart.sa1.as_ref().unwrap().clock >= bound.sys.timing.clock && bound.sys.sa1_since == 0);
    bound.debug_open = Some(bound.sys.timing.frame);
    assert_eq!(lag(&mut bound), 0);
    <Machine as Core>::set_settings(&mut bound, &Settings::parse(b"sa1_catch_up=4").unwrap()).unwrap();
    assert_eq!(bound.sys.sa1_every, 4);
}

// A DSP's firmware whole as file 2, or as its program in file 2 and its data in file 3; the data alone is refused.
#[test]
fn a_dsp_firmware_comes_whole_or_in_two_parts() {
    let mut image = crate::machine::tests::rom(&[0x80, 0xFE]);
    image[0x7FD6] = 0x03;
    let (program, data) = (vec![0u8; 6_144], vec![0u8; 2_048]);
    let make = |files: Vec<File<'_>>| <Machine as Core>::create(&Create { image: &image, settings: Settings::default(), files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None });
    let whole = [program.as_slice(), data.as_slice()].concat();
    assert!(make(vec![File { which: 2, data: &whole }]).unwrap().sys.cart.dsp.is_some());
    assert!(make(vec![File { which: 2, data: &program }, File { which: 3, data: &data }]).unwrap().sys.cart.dsp.is_some());
    assert_eq!(make(vec![File { which: 3, data: &data }]).err(), Some(status::BAD_FILE));
}

fn dsp_cartridge(title: &[u8], chipset: u8) -> Vec<u8> {
    let mut image = crate::machine::tests::rom(&[0x80, 0xFE]);
    image[0x7FC0..0x7FD5].fill(b' ');
    image[0x7FC0..0x7FC0 + title.len()].copy_from_slice(title);
    image[0x7FD6] = chipset;
    image
}

fn create(image: &[u8], files: Vec<File<'_>>) -> Result<Machine, i32> {
    <Machine as Core>::create(&Create { image, settings: Settings::default(), files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None })
}

// VenusRT_DspHle.md §7: no file is required, each entry names its replacement's effect, and create picks the
// engine from whether file 2 came; machine info says which path runs.
#[test]
fn a_dsp_game_runs_without_its_image_on_the_replacement_or_without_its_chip() {
    for title in [&b"SUPER MARIO KART"[..], b"PILOTWINGS", b"DUNGEON MASTER", b"TOP GEAR 3000"] {
        let list = <Machine as Core>::firmware_for(&dsp_cartridge(title, 0x03));
        assert!(list.iter().all(|f| !f.required && f.replacement.is_some()));
        let doc = emusen_native::core::desc::firmware_json(&list);
        assert_eq!(emusen_core_schema::validate(emusen_native::core::schema::FIRMWARE, &doc), Vec::<String>::new());
    }
    assert!(matches!(<Machine as Core>::firmware_for(&dsp_cartridge(b"TOP GEAR 3000", 0x03))[1].replacement, Some(Replacement::Accuracy { .. })));
    assert!(<Machine as Core>::info().systems[0].firmware.iter().all(|f| !f.required && f.replacement.is_some()));
    let kart = create(&dsp_cartridge(b"SUPER MARIO KART", 0x05), Vec::new()).unwrap();
    assert_eq!(kart.sys.cart.dsp.as_ref().map(|(d, _)| d.tag()), Some(1));
    assert_eq!(Core::machine_info(&kart).firmware, vec![(1, FirmwareSource::Replacement), (2, FirmwareSource::Replacement)]);
    assert!(!Core::machine_info(&kart).processors.iter().any(|p| p.name == "DSP"));
    let image = vec![0u8; 8192];
    let lle = create(&dsp_cartridge(b"SUPER MARIO KART", 0x05), vec![File { which: 2, data: &image }]).unwrap();
    assert_eq!(Core::machine_info(&lle).firmware, vec![(1, FirmwareSource::Replacement), (2, FirmwareSource::File)]);
    let tg = create(&dsp_cartridge(b"TOP GEAR 3000", 0x03), Vec::new()).unwrap();
    assert_eq!(tg.sys.cart.dsp.as_ref().map(|(d, _)| d.tag()), Some(1));
    assert_eq!(Core::machine_info(&tg).firmware, vec![(1, FirmwareSource::Replacement), (2, FirmwareSource::Replacement)]);
    let gundam = create(&dsp_cartridge(b"SD GUNDAM GX", 0x03), Vec::new()).unwrap();
    assert!(gundam.sys.cart.dsp.is_none());
    assert_eq!(Core::machine_info(&gundam).firmware, vec![(1, FirmwareSource::Replacement), (2, FirmwareSource::Absent)]);
    assert_eq!(Core::machine_info(&machine()).firmware, vec![(1, FirmwareSource::Replacement)]);
}

// EmuSen_Firmware.md §0: a 64-byte file 1 is the player's boot image, mapped at $FFC0-$FFFF in place of VenusRT's
// own program and kept across reset; a synthetic image here, which parks the SPC700 at its own vector.
#[test]
fn the_players_boot_image_replaces_the_open_program() {
    let mut image = [0u8; 64];
    image[0] = 0x2F;
    image[1] = 0xFE;
    (image[62], image[63]) = (0xC0, 0xFF);
    let rom = crate::machine::tests::rom(&[0x80, 0xFE]);
    let mut m = create(&rom, vec![File { which: 1, data: &image }]).unwrap();
    assert_eq!(Core::machine_info(&m).firmware, vec![(1, FirmwareSource::File)]);
    Core::advance(&mut m, &mut 0).unwrap();
    assert_eq!(m.sys.apu.cpu.pc, 0xFFC0, "the image's loop at its vector");
    let mut b = [0u8; 2];
    Core::space_read(&mut m, 0, 0x2140, &mut b).unwrap();
    assert_ne!(b, [0xAA, 0xBB], "VenusRT's own program would have signalled ready");
    Core::reset(&mut m).unwrap();
    assert!(m.sys.apu.boot_file && m.sys.apu.boot == image);
    assert!(!create(&rom, Vec::new()).unwrap().sys.apu.boot_file);
}

// VenusRT_Native.md §43: the ST010's battery file is its RAM on either engine, so a file one engine wrote is the
// RAM the other runs from; the image's engine runs only with an image (EMUSEN_VENUSRT_FIRMWARE).
#[test]
fn the_st010_battery_file_reads_alike_on_either_engine() {
    let cart = dsp_cartridge(b"F1 ROC II", 0xF6);
    let file: Vec<u8> = (0..4096u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    let hle = create(&cart, vec![File { which: 0, data: &file }]).unwrap();
    assert_eq!(hle.sys.cart.dsp.as_ref().map(|(d, _)| d.tag()), Some(1));
    assert_eq!(hle.battery_bytes(), &file[..]);
    let Some(image) = crate::chips::dsporacle::firmware("st010") else { return };
    let lle = create(&cart, vec![File { which: 0, data: hle.battery_bytes() }, File { which: 2, data: &image }]).unwrap();
    assert_eq!(lle.sys.cart.dsp.as_ref().map(|(d, _)| d.tag()), Some(0));
    assert_eq!(lle.battery_bytes(), hle.battery_bytes());
    let again = create(&cart, vec![File { which: 0, data: lle.battery_bytes() }]).unwrap();
    assert_eq!(again.battery_bytes(), &file[..]);
}

// VenusRT_Native.md §48.1: version 20 is stage 8's; a replacement's state from before 21 is refused with VERSION,
// since its layout cannot be told from that version alone.
#[test]
fn a_replacement_state_before_version_21_is_refused() {
    let cart = dsp_cartridge(b"DUNGEON MASTER", 0x03);
    let mut m = create(&cart, Vec::new()).unwrap();
    Core::advance(&mut m, &mut 0).unwrap();
    let mut old = state(&m);
    old[4..8].copy_from_slice(&20i32.to_le_bytes());
    let err = m.load_state(&old).unwrap_err();
    assert_eq!(emusen_native::ffi::Status::status(&err), emusen_native::ffi::status::VERSION);
}

// VenusRT_Native.md §49.5: the DSP-1 replacement's state gained the projection at 22, so one of 21 is refused.
#[test]
fn a_dsp1_replacement_state_before_version_22_is_refused() {
    let cart = dsp_cartridge(b"SUPER MARIO KART", 0x05);
    let mut m = create(&cart, Vec::new()).unwrap();
    Core::advance(&mut m, &mut 0).unwrap();
    let mut old = state(&m);
    old[4..8].copy_from_slice(&21i32.to_le_bytes());
    let err = m.load_state(&old).unwrap_err();
    assert_eq!(emusen_native::ffi::Status::status(&err), emusen_native::ffi::status::VERSION);
}

// A state names the engine that wrote it, and the other engine refuses it with its own status.
#[test]
fn a_state_is_refused_by_the_other_dsp_engine() {
    let cart = dsp_cartridge(b"SUPER MARIO KART", 0x05);
    let mut hle = create(&cart, Vec::new()).unwrap();
    Core::advance(&mut hle, &mut 0).unwrap();
    let saved = state(&hle);
    assert!(hle.layout().contains(" Coprocessor.DspEngine\n") && hle.layout().contains(" Coprocessor.DspHle\n"), "{}", hle.layout());
    let mut again = create(&cart, Vec::new()).unwrap();
    again.load_state(&saved).unwrap();
    assert_eq!(state(&again), saved);
    let image = vec![0u8; 8192];
    let mut lle = create(&cart, vec![File { which: 2, data: &image }]).unwrap();
    let err = lle.load_state(&saved).unwrap_err();
    assert_eq!(emusen_native::ffi::Status::status(&err), crate::state::STATUS_OTHER_DSP_ENGINE);
    assert!(<Machine as Core>::status_text(crate::state::STATUS_OTHER_DSP_ENGINE).is_some());
}

// RESET: the CPU at its vector again, the memories and the frame count kept.
#[test]
fn reset_starts_the_machine_again_and_keeps_its_memories() {
    let mut m = machine();
    for _ in 0..3 {
        Core::advance(&mut m, &mut 0).unwrap();
    }
    m.sys.wram[0x100] = 0x42;
    m.sys.cart.sram[3] = 0x24;
    m.sys.apu.ram[0x400] = 0x99;
    Core::reset(&mut m).unwrap();
    assert_eq!((m.cpu.pbr, m.cpu.pc, m.cpu.e), (0, 0x8000, true));
    assert_eq!((m.sys.wram[0x100], m.sys.cart.sram[3], m.sys.apu.ram[0x400], Core::frame_count(&m)), (0x42, 0x24, 0x99, 3));
    Core::advance(&mut m, &mut 0).unwrap();
    assert_eq!(Core::frame_count(&m), 4);
}

// BATTERY_DIRTY: a change to the battery RAM is reported until the host says it saved it.
#[test]
fn a_battery_change_is_tracked_until_saved() {
    let mut m = machine();
    Core::advance(&mut m, &mut 0).unwrap();
    assert_eq!(Core::battery(&m, 0).unwrap().1, flags::BATTERY_TRACKED);
    Core::space_write(&mut m, 0, 0x70_0001, &[1]).unwrap();
    Core::advance(&mut m, &mut 0).unwrap();
    assert_eq!(Core::battery(&m, 0).unwrap().1, flags::BATTERY_TRACKED | flags::BATTERY_CHANGED);
    Core::battery_saved(&mut m, 0).unwrap();
    Core::advance(&mut m, &mut 0).unwrap();
    assert_eq!(Core::battery(&m, 0).unwrap().1, flags::BATTERY_TRACKED);
}

// ROM_PATCHES: a patch answers for the cartridge, with or without its compare value, never for WRAM.
#[test]
fn rom_patches_answer_for_the_cartridge_only() {
    let mut m = machine();
    Core::set_rom_patches(&mut m, &[0x00_8001, 0x55, flags::NO_COMPARE, 0x00_8002, 0x66, 0x12, 0x7E_0000, 0x77, flags::NO_COMPARE]).unwrap();
    assert_eq!(m.sys.read_value(0x00_8001, false), Some(0x55));
    assert_eq!(m.sys.read_value(0x80_8001, false), Some(0xFE));
    assert_eq!(m.sys.read_value(0x00_8002, false), Some(0xEA));
    assert_eq!(m.sys.read_value(0x7E_0000, false), Some(0));
    Core::set_rom_patches(&mut m, &[]).unwrap();
    assert_eq!(m.sys.read_value(0x00_8001, false), Some(0xFE));
}

// CHEAT_POKES: applied at each frame's end, a compare value holding a poke until the byte matches it.
#[test]
fn cheat_pokes_land_at_the_frames_end() {
    let mut m = machine();
    Core::set_cheat_pokes(&mut m, &[2, 0x10, 0x63, flags::NO_COMPARE, 0, 0x7E_0011, 0x64, 0x01, 0, 0x70_0002, 0x65, flags::NO_COMPARE]).unwrap();
    Core::advance(&mut m, &mut 0).unwrap();
    assert_eq!((m.sys.wram[0x10], m.sys.wram[0x11], m.sys.cart.sram[2]), (0x63, 0, 0x65));
    assert_eq!(Core::set_cheat_pokes(&mut m, &[3, 0, 0, flags::NO_COMPARE]), Err(status::NO_SUCH_SPACE));
}

// An ST010's battery is its on-chip RAM, read from file 0 and reported byte by byte as the S-CPU sees it at $68:0000.
#[test]
fn an_st01x_battery_is_its_on_chip_ram() {
    let mut image = crate::machine::tests::rom(&[0x80, 0xFE]);
    image[0x7FD6] = 0xF6;
    let firmware = vec![0u8; 53_248];
    let saved: Vec<u8> = (0..4096).map(|i| (i * 5 + 1) as u8).collect();
    let files = vec![File { which: 0, data: &saved }, File { which: 2, data: &firmware }];
    let mut m = <Machine as Core>::create(&Create { image: &image, settings: Settings::default(), files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None }).unwrap();
    assert_eq!(Core::battery(&m, 0).unwrap(), (&saved[..], flags::BATTERY_TRACKED));
    assert_eq!(m.sys.read_value(0x68_0003, false), Some(saved[3]));
    Core::space_write(&mut m, 0, 0x68_0003, &[0xEE]).unwrap();
    Core::advance(&mut m, &mut 0).unwrap();
    let (bytes, f) = Core::battery(&m, 0).unwrap();
    assert_eq!((bytes[3], f), (0xEE, flags::BATTERY_TRACKED | flags::BATTERY_CHANGED));
}

// DEBUG_DISASSEMBLE: the space picks the instruction set where it is a processor's own, else the processor does.
#[test]
fn disassembly_goes_by_the_space_and_the_processor() {
    let mut m = machine();
    let text = |m: &mut Machine, processor: u32, space: u32, at: u32| {
        Core::debug_disassemble(m, processor, space, at, 2).map(|l| l.iter().map(|i| format!("{:06X} {} {}", i.address, i.mnemonic, i.operands).trim_end().to_owned()).collect::<Vec<_>>())
    };
    assert_eq!(text(&mut m, 0, 0, 0x00_8000).unwrap(), ["008000 BRA $8000", "008002 NOP"]);
    Core::space_write(&mut m, 7, 0x0200, &[0xE8, 0x12, 0x3F, 0x00, 0x03]).unwrap();
    assert_eq!(text(&mut m, 0, 7, 0x0200).unwrap(), ["000200 MOV A,#$12", "000202 CALL !$0300"]);
    assert_eq!(text(&mut m, 1, 7, 0xFFC0).unwrap()[0], "00FFC0 MOV X,#$EF");
    Core::space_write(&mut m, 2, 0x0100, &[0xE8, 0x12, 0xEA]).unwrap();
    assert_eq!(text(&mut m, 0, 2, 0x0100).unwrap(), ["000100 INX", "000101 ORA ($EA)"]);
    assert_eq!(text(&mut m, 1, 2, 0x0100).unwrap()[0], "000100 MOV A,#$12");
    assert_eq!(text(&mut m, 2, 2, 0x0100), Err(status::NOT_SUPPORTED));
    assert_eq!(text(&mut m, 0, 99, 0), Err(status::NO_SUCH_SPACE));
}

// SNAPSHOT: the full state under kind 1.
#[test]
fn the_snapshot_is_the_state() {
    let mut m = machine();
    Core::advance(&mut m, &mut 0).unwrap();
    let mut snap = vec![0; Core::snapshot_size(&m)];
    assert_eq!(Core::save_snapshot(&mut m, &mut snap), Ok(snap.len()));
    assert_eq!(snap, state(&m));
}

// A cheat's CpuBus poke lands in WRAM through its mirror and in the cartridge's SRAM; one at an I/O register, the
// APU's ports or ROM changes nothing in the state.
#[test]
fn cpu_bus_pokes_land_in_memory_and_nowhere_else() {
    let mut m = machine();
    Core::space_write(&mut m, 0, 0x00_1234, &[7]).unwrap();
    Core::space_write(&mut m, 0, 0x70_0010, &[9]).unwrap();
    Core::space_write(&mut m, 0, 0x7F_0001, &[5]).unwrap();
    assert_eq!((m.sys.wram[0x1234], m.sys.cart.sram[0x10], m.sys.wram[0x1_0001]), (7, 9, 5));
    let before = state(&m);
    for a in [0x00_2100u32, 0x00_2140, 0x00_4200, 0x00_420B, 0x00_4300, 0x00_8000, 0x80_FFFF] {
        Core::space_write(&mut m, 0, a, &[0xFF]).unwrap();
    }
    assert_eq!(state(&m), before);
    let info = m.machine_info();
    assert_eq!((info.spaces[0].name.as_str(), info.spaces[2].name.as_str()), ("CpuBus", "WRAM"));
    assert!(info.spaces[0].cheats && info.spaces[2].cheats && info.spaces[1].read_only);
}

#[test]
fn units_and_debug_set_register_cover_cpu_spc_and_ppu_registers() {
    use crate::debugger::{UNIT_APU, UNIT_CPU_IO, UNIT_DMA, UNIT_PPU};
    let mut m = machine();
    let units = Core::units(&m);
    let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["PPU", "APU", "DMA", "CPU-IO"]);
    for u in &units {
        assert_eq!(Core::debug_registers(&m, u.id).unwrap().len(), u.registers.len(), "{}", u.name);
    }
    let ppu = units.iter().find(|u| u.name == "PPU").unwrap();
    for required in [
        "INIDISP", "OBSEL", "BGMODE", "BG1SC", "BG2SC", "BG3SC", "BG4SC", "BG12NBA", "BG34NBA",
        "BG1HOFS", "BG1VOFS", "BG2HOFS", "BG2VOFS", "BG3HOFS", "BG3VOFS", "BG4HOFS", "BG4VOFS",
        "TM", "TS", "CGWSEL", "CGADSUB",
    ] {
        assert!(ppu.registers.iter().any(|(n, _)| n == required), "missing PPU reg {required}");
    }
    // CPU and SPC register writes with width masking.
    Core::debug_set_register(&mut m, 0, 0, 0x1_2345).unwrap();
    assert_eq!(Core::debug_registers(&m, 0).unwrap()[0], 0x2345);
    Core::debug_set_register(&mut m, 1, 0, 0x1AB).unwrap();
    assert_eq!(Core::debug_registers(&m, 1).unwrap()[0], 0xAB);
    // PPU unit register write and read-only rejection.
    let bgmode_idx = ppu.registers.iter().position(|(n, _)| n == "BGMODE").unwrap() as u32;
    let tm_idx = ppu.registers.iter().position(|(n, _)| n == "TM").unwrap() as u32;
    let hofs_idx = ppu.registers.iter().position(|(n, _)| n == "BG1HOFS").unwrap() as u32;
    let stat77_idx = ppu.registers.iter().position(|(n, _)| n == "STAT77").unwrap() as u32;
    Core::debug_set_register(&mut m, UNIT_PPU, bgmode_idx, 0x09).unwrap();
    Core::debug_set_register(&mut m, UNIT_PPU, tm_idx, 0x15).unwrap();
    Core::debug_set_register(&mut m, UNIT_PPU, hofs_idx, 0x123).unwrap();
    let ppu_vals = Core::debug_registers(&m, UNIT_PPU).unwrap();
    assert_eq!((ppu_vals[bgmode_idx as usize], ppu_vals[tm_idx as usize], ppu_vals[hofs_idx as usize]), (0x09, 0x15, 0x123));
    assert_eq!(Core::debug_set_register(&mut m, UNIT_PPU, stat77_idx, 0), Err(status::READ_ONLY));
    assert_eq!(Core::debug_set_register(&mut m, UNIT_APU, 15, 0), Err(status::READ_ONLY));
    assert_eq!(Core::debug_set_register(&mut m, UNIT_DMA, 2, 0), Err(status::READ_ONLY));
    assert_eq!(Core::debug_set_register(&mut m, UNIT_CPU_IO, 5, 0), Err(status::READ_ONLY));
    assert_eq!(Core::debug_set_register(&mut m, 99, 0, 0), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_set_register(&mut m, UNIT_PPU, 999, 0), Err(status::NOT_SUPPORTED));
}

#[test]
fn disassemble_ex_honors_65816_width_overrides_and_refuses_invalid_flags() {
    use emusen_native::debug::disasm;
    // LDA #$1234 (A9 34 12) + LDX #$5678 (A2 78 56) in WRAM.
    let mut m = machine();
    Core::space_write(&mut m, 2, 0x0100, &[0xA9, 0x34, 0x12, 0xA2, 0x78, 0x56]).unwrap();
    let m8 = Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 1, disasm::M8).unwrap();
    assert_eq!((m8[0].bytes.len(), m8[0].operands.as_str()), (2, "#$34"));
    let m16x16 = Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 2, disasm::M16 | disasm::X16).unwrap();
    assert_eq!((m16x16[0].bytes.len(), m16x16[0].operands.as_str()), (3, "#$1234"));
    assert_eq!((m16x16[1].bytes.len(), m16x16[1].operands.as_str()), (3, "#$5678"));
    let emu = Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 1, disasm::EMU).unwrap();
    assert_eq!((emu[0].bytes.len(), emu[0].operands.as_str()), (2, "#$34"));
    assert_eq!(Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 1, disasm::M8 | disasm::M16).err(), Some(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_disassemble_ex(&mut m, 0, 2, 0x0100, 1, disasm::ARM).err(), Some(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_disassemble_ex(&mut m, 1, 7, 0xFFC0, 1, disasm::M8).err(), Some(status::NOT_SUPPORTED));
}

#[test]
fn trace_ring_captures_cpu_and_spc_with_stop_ring_and_memory_regs() {
    use emusen_native::debug::{run, stop, trace_cfg, trace_rec};
    // JSR $8010; BRA $8000 / $8010: LDA #$5A; STA $0020; RTS
    let mut image = crate::machine::tests::rom(&[0x20, 0x10, 0x80, 0x80, 0xFB]);
    image[0x10..0x16].copy_from_slice(&[0xA9, 0x5A, 0x8D, 0x20, 0x00, 0x60]);
    let mut m = create(&image, Vec::new()).unwrap();
    m.hooks.capacity = 32;
    Core::debug_set_trace(&mut m, 0b11, trace_cfg::CLEAR | trace_cfg::MEMORY | trace_cfg::REGISTERS).unwrap();
    let mut detail = 0;
    let why = Core::debug_run_frame(&mut m, 0, &mut detail).unwrap();
    assert_ne!(why & stop::RING, 0, "trace ring should stop frame when full");
    let waiting = Core::debug_trace_waiting(&m).unwrap();
    assert!(waiting >= 32, "waiting={waiting}");
    let mut recs = vec![TraceRecord::default(); waiting];
    let drained = Core::debug_trace_drain(&mut m, &mut recs).unwrap();
    assert_eq!(drained, waiting);
    assert_eq!(Core::debug_trace_waiting(&m).unwrap(), 0);
    assert!(recs.iter().any(|r| r.processor == 0 && r.pc == 0x8000 && (r.flags & trace_rec::CALL != 0) && r.reg_count == 8 && r.scanline >= 0 && r.dot >= 0));
    assert!(recs.iter().any(|r| r.processor == 0 && r.pc == 0x8012 && (r.flags & trace_rec::MEM_WRITE != 0) && r.mem_addr == 0x0020 && r.mem_value == 0x5A));
    assert!(recs.iter().any(|r| r.processor == 1), "SPC700 records should be captured");
    // Verify trace config persists across reset.
    Core::reset(&mut m).unwrap();
    let why2 = Core::debug_run_frame(&mut m, run::UNCHECKED, &mut detail).unwrap();
    assert_ne!(why2 & stop::RING, 0);
}

#[test]
fn hw_events_and_raster_stops_halt_at_exact_scanline_and_dot() {
    use emusen_native::debug::{hw_event, hw_events, raster, run, stop};
    // Write INIDISP=$0F, VMAIN=$80, VRAM=$1234, CGRAM=$001F, OAM=$42, APUIO0=$CC, then loop.
    let prog = [
        0xA9, 0x8F, 0x8D, 0x00, 0x21, // INIDISP = forced blank
        0xA9, 0x80, 0x8D, 0x15, 0x21, // VMAIN = $80
        0xA9, 0x34, 0x8D, 0x18, 0x21, // VMDATAL
        0xA9, 0x12, 0x8D, 0x19, 0x21, // VMDATAH
        0x9C, 0x21, 0x21, 0xA9, 0x1F, 0x8D, 0x22, 0x21, 0x9C, 0x22, 0x21, // CGDATA
        0xA9, 0x42, 0x8D, 0x04, 0x21, // OAMDATA
        0xA9, 0xCC, 0x8D, 0x40, 0x21, // APUIO0
        0xA9, 0x0F, 0x8D, 0x00, 0x21, // INIDISP = display on
        0x80, 0xFE, // BRA $
    ];
    let mut m = create(&crate::machine::tests::rom(&prog), Vec::new()).unwrap();
    let all = hw_event::PPU_WRITE | hw_event::VRAM_WRITE | hw_event::PALETTE_WRITE | hw_event::OAM_WRITE | hw_event::APU;
    // Stop at scanline 20, dot 100.
    Core::debug_set_events(&mut m, all, 20, 100).unwrap();
    let mut detail = 0;
    let why = Core::debug_run_frame(&mut m, 0, &mut detail).unwrap();
    assert_eq!(why, stop::SCANLINE | stop::DOT);
    let rpos = Core::debug_raster(&m).unwrap();
    assert_eq!((rpos.scanline, rpos.total_scanlines, rpos.dots_per_scanline), (20, 262, 340));
    assert!(rpos.dot >= 100 && rpos.dot < 140, "dot={}", rpos.dot);
    assert_eq!(detail, ((rpos.scanline as u64) << 32) | (rpos.dot as u64));
    assert!(rpos.flags & raster::DISPLAY_ENABLED != 0);
    let cur = Core::debug_events(&m, hw_events::CURRENT_FRAME).unwrap();
    assert!(cur.iter().any(|e| e.category == hw_event::PPU_WRITE && e.address == 0x2100));
    assert!(cur.iter().any(|e| e.category == hw_event::VRAM_WRITE));
    assert!(cur.iter().any(|e| e.category == hw_event::PALETTE_WRITE));
    assert!(cur.iter().any(|e| e.category == hw_event::OAM_WRITE));
    assert!(cur.iter().any(|e| e.category == hw_event::APU));
    // Stop at scanline 40 (dot = NONE), then any scanline dot 200, then finish frame.
    Core::debug_set_events(&mut m, all, 40, raster::NONE).unwrap();
    let why2 = Core::debug_run_frame(&mut m, run::CONTINUE, &mut detail).unwrap();
    assert_eq!(why2, stop::SCANLINE);
    assert_eq!(Core::debug_raster(&m).unwrap().scanline, 40);
    Core::debug_set_events(&mut m, all, raster::ANY, 200).unwrap();
    let why3 = Core::debug_run_frame(&mut m, run::CONTINUE, &mut detail).unwrap();
    assert_eq!(why3, stop::DOT);
    assert!(Core::debug_raster(&m).unwrap().dot >= 200);
    Core::debug_set_events(&mut m, all, raster::NONE, raster::NONE).unwrap();
    assert_eq!(Core::debug_run_frame(&mut m, run::CONTINUE, &mut detail).unwrap(), stop::FRAME);
    assert!(!Core::debug_events(&m, hw_events::LAST_FRAME).unwrap().is_empty());
    assert!(Core::debug_events(&m, hw_events::CURRENT_FRAME).unwrap().is_empty());
}

#[test]
fn cdl_tracks_code_data_vram_drawn_and_supports_read_write() {
    use emusen_native::debug::{cdl, cdl_cfg, cdl_write, stop};
    // JSR $8020; BRA $8000 / $8020: LDA #$01; STA $212C; LDA #$0F; STA $2100; LDA $0030; STA $0031; RTS
    let mut image = crate::machine::tests::rom(&[0x20, 0x20, 0x80, 0x80, 0xFB]);
    image[0x20..0x33].copy_from_slice(&[
        0xA9, 0x01, 0x8D, 0x2C, 0x21, // TM = BG1
        0xA9, 0x0F, 0x8D, 0x00, 0x21, // INIDISP = $0F
        0xAD, 0x30, 0x00, // LDA $0030
        0x8D, 0x31, 0x00, // STA $0031
        0x60, // RTS
        0xEA, 0xEA,
    ]);
    let mut m = create(&image, Vec::new()).unwrap();
    Core::debug_set_cdl(&mut m, 0, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
    Core::debug_set_cdl(&mut m, 2, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
    Core::debug_set_cdl(&mut m, 3, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
    Core::debug_set_cdl(&mut m, 7, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
    assert_eq!(Core::debug_set_cdl(&mut m, 1, cdl_cfg::ARM), Err(status::NOT_SUPPORTED));
    let mut detail = 0;
    assert_eq!(Core::debug_run_frame(&mut m, 0, &mut detail).unwrap(), stop::FRAME);
    let bus_cdl = Core::debug_cdl_read(&m, 0).unwrap();
    assert_ne!(bus_cdl[0x8000] & cdl::EXEC_OPCODE as u8, 0);
    assert_ne!(bus_cdl[0x8001] & cdl::EXEC_OPERAND as u8, 0);
    assert_ne!(bus_cdl[0x8020] & cdl::SUB_ENTRY as u8, 0);
    assert_ne!(bus_cdl[0x8000] & cdl::JUMP_TARGET as u8, 0);
    let wram_cdl = Core::debug_cdl_read(&m, 2).unwrap();
    assert_ne!(wram_cdl[0x30] & cdl::DATA_READ as u8, 0);
    assert_ne!(wram_cdl[0x31] & cdl::DATA_WRITE as u8, 0);
    let vram_cdl = Core::debug_cdl_read(&m, 3).unwrap();
    assert!(vram_cdl.iter().any(|&b| b & cdl::DRAWN_PPU as u8 != 0), "BG1 rendering should mark VRAM DRAWN_PPU");
    let apu_cdl = Core::debug_cdl_read(&m, 7).unwrap();
    assert!(apu_cdl.iter().any(|&b| b & cdl::EXEC_OPCODE as u8 != 0), "SPC700 should mark APURAM EXEC_OPCODE");
    // Test cdl_write SET and OR modes.
    assert_eq!(Core::debug_cdl_write(&mut m, 2, 0x100, &[0x04], cdl_write::SET).unwrap(), 1);
    assert_eq!(Core::debug_cdl_write(&mut m, 2, 0x100, &[0x08], cdl_write::OR).unwrap(), 1);
    assert_eq!(Core::debug_cdl_read(&m, 2).unwrap()[0x100], 0x0C);
}

#[test]
fn debug_reads_audio_peek_mutes_phases_and_state_invariance() {
    use emusen_native::debug::{flag, range, run, stop};
    // LDA $0040; STA $0041; BRA $8000
    let prog = [0xAD, 0x40, 0x00, 0x8D, 0x41, 0x00, 0x80, 0xF8];
    let img = crate::machine::tests::rom(&prog);
    let (mut plain, mut dbg) = (create(&img, Vec::new()).unwrap(), create(&img, Vec::new()).unwrap());
    plain.sys.wram[0x40] = 0x77;
    dbg.sys.wram[0x40] = 0x77;
    // Read breakpoint stops BEFORE LDA $0040 runs (A is not yet $77).
    dbg.hooks.configure(flag::READS, i32::MIN, -1);
    dbg.hooks.set_ranges(range::READ_WATCH, &[2, 0x40, 0x40]);
    dbg.hooks.set_ranges(range::READ_BREAK, &[2, 0x40, 0x40]);
    let mut detail = 0;
    let why = Core::debug_run_frame(&mut dbg, 0, &mut detail).unwrap();
    assert_eq!(why, stop::READ);
    assert_eq!(dbg.cpu.pc, 0x8000);
    assert_eq!(dbg.cpu.a & 0xFF, 0);
    assert!(dbg.hooks.reads_log.iter().any(|r| r.space == 2 && r.address == 0x40 && r.value == 0x77 && r.kind == range::READ_BREAK));
    // Clear read break, keep read watch, finish frame and verify state matches plain advance.
    dbg.hooks.set_ranges(range::READ_BREAK, &[]);
    assert_eq!(Core::debug_run_frame(&mut dbg, run::UNCHECKED | run::CONTINUE, &mut detail).unwrap(), stop::FRAME);
    assert!(dbg.hooks.reads_log.iter().any(|r| r.space == 2 && r.address == 0x40 && r.kind == range::READ_WATCH));
    Core::advance(&mut plain, &mut detail).unwrap();
    assert_eq!(state(&plain), state(&dbg));
    // PHASES and AUDIO_PEEK (non-destructive).
    assert_eq!(Core::phases(&plain).len(), 1);
    assert!(Core::phases(&plain)[0] >= 0);
    let buffered = Core::audio_buffered(&plain);
    assert!(buffered > 0);
    let mut peeked = vec![0i16; 64];
    assert_eq!(Core::peek_audio(&plain, &mut peeked), buffered);
    assert_eq!(Core::audio_buffered(&plain), buffered);
    // MUTES silences voice 0 output.
    let mut m = create(&crate::machine::tests::rom(&[0x80, 0xFE]), Vec::new()).unwrap();
    Core::advance(&mut m, &mut detail).unwrap();
    let a = &mut m.sys.apu;
    a.ram[0x100..0x104].copy_from_slice(&[0x00, 0x02, 0x00, 0x02]);
    a.ram[0x200] = 0xC3;
    a.ram[0x201..0x209].fill(0x77);
    for (r, v) in [(0x5D, 1), (0x00, 0x7F), (0x01, 0x7F), (0x03, 0x10), (0x07, 0x7F), (0x0C, 0x7F), (0x1C, 0x7F), (0x6C, 0x20), (0x4C, 1)] {
        a.dsp.write(r, v);
    }
    let mut muted = m.clone();
    Core::set_mutes(&mut muted, 0x01).unwrap();
    for _ in 0..3 {
        Core::advance(&mut m, &mut detail).unwrap();
        Core::advance(&mut muted, &mut detail).unwrap();
    }
    let mut loud_buf = vec![0i16; Core::audio_buffered(&m)];
    let mut mute_buf = vec![0i16; Core::audio_buffered(&muted)];
    Core::peek_audio(&m, &mut loud_buf);
    Core::peek_audio(&muted, &mut mute_buf);
    assert!(loud_buf.iter().any(|&s| s.abs() > 100));
    assert!(mute_buf.iter().all(|&s| s == 0));
    assert_eq!(state(&m), state(&muted), "set_mutes must not alter serialized DSP state");
}

#[test]
fn raster_out_of_range_targets_never_trigger_false_halts() {
    use emusen_native::debug::{raster, stop};
    let mut m = create(&crate::machine::tests::rom(&[0x80, 0xFE]), Vec::new()).unwrap();
    let mut detail = 0;
    for (line, dot) in [(300, raster::NONE), (65546, raster::NONE), (10, 340), (10, 65600), (raster::ANY, 340)] {
        Core::debug_set_events(&mut m, 0, line, dot).unwrap();
        for _ in 0..2 {
            assert_eq!(Core::debug_run_frame(&mut m, 0, &mut detail).unwrap(), stop::FRAME, "target ({line}, {dot})");
        }
    }
}

#[test]
fn spc700_read_watches_exclude_opcode_fetches_and_capture_data_loads() {
    use emusen_native::debug::{flag, range, stop};
    let mut m = create(&crate::machine::tests::rom(&[0x80, 0xFE]), Vec::new()).unwrap();
    // SPC700 at $0200: MOV A, $50 (E4 50); BRA $0200 (2F FC).
    m.sys.apu.ram[0x0200..0x0204].copy_from_slice(&[0xE4, 0x50, 0x2F, 0xFC]);
    m.sys.apu.ram[0x0050] = 0xAB;
    m.sys.apu.cpu.pc = 0x0200;
    m.sys.apu.invalidate_peek();
    m.hooks.configure(flag::READS, i32::MIN, -1);
    m.hooks.set_ranges(range::READ_WATCH, &[7, 0x0000, 0xFFFF]);
    let mut detail = 0;
    assert_eq!(Core::debug_run_frame(&mut m, 0, &mut detail).unwrap(), stop::FRAME);
    assert!(m.hooks.reads_log.iter().any(|r| r.space == 7 && r.address == 0x50 && r.value == 0xAB && r.pc == 0x0200));
    assert!(!m.hooks.reads_log.iter().any(|r| r.space == 7 && (0x0200..=0x0203).contains(&r.address)));
}

#[test]
fn coprocessor_only_trace_hits_stop_ring_and_preserves_state() {
    use emusen_native::debug::{run, stop, trace_cfg};
    let img = crate::machine::tests::rom(&[0x80, 0xFE]);
    let (mut plain, mut dbg) = (create(&img, Vec::new()).unwrap(), create(&img, Vec::new()).unwrap());
    dbg.hooks.capacity = 16;
    Core::debug_set_trace(&mut dbg, 0b10, trace_cfg::CLEAR | trace_cfg::REGISTERS).unwrap();
    let mut detail = 0;
    let mut stops = 0usize;
    let mut total_recs = 0usize;
    loop {
        let why = Core::debug_run_frame(&mut dbg, if stops == 0 { 0 } else { run::CONTINUE }, &mut detail).unwrap();
        let waiting = Core::debug_trace_waiting(&dbg).unwrap();
        if waiting > 0 {
            let mut buf = vec![TraceRecord::default(); waiting];
            let n = Core::debug_trace_drain(&mut dbg, &mut buf).unwrap();
            assert!(buf[..n].iter().all(|r| r.processor == 1));
            total_recs += n;
        }
        if why == stop::FRAME {
            break;
        }
        assert_ne!(why & stop::RING, 0, "unexpected stop reason {why:#x}");
        stops += 1;
        if stops >= 4 {
            Core::debug_set_trace(&mut dbg, 0, trace_cfg::CLEAR).unwrap();
        }
    }
    assert!(stops >= 1 && total_recs >= 16);
    Core::advance(&mut plain, &mut detail).unwrap();
    assert_eq!(state(&plain), state(&dbg));
}

#[test]
fn direct_core_v120_validation_matches_ffi_status_codes() {
    use emusen_native::debug::{cdl_cfg, cdl_write, raster};
    let mut m = create(&crate::machine::tests::rom(&[0x80, 0xFE]), Vec::new()).unwrap();
    assert_eq!(Core::debug_set_cdl(&mut m, 99, cdl_cfg::ARM), Err(status::NO_SUCH_SPACE));
    assert_eq!(Core::debug_cdl_read(&m, 99), Err(status::NO_SUCH_SPACE));
    assert_eq!(Core::debug_cdl_write(&mut m, 99, 0, &[1], cdl_write::SET), Err(status::NO_SUCH_SPACE));
    assert_eq!(Core::debug_set_cdl(&mut m, 1, cdl_cfg::ARM), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_cdl_read(&m, 1), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_cdl_write(&mut m, 1, 0, &[1], cdl_write::SET), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_set_cdl(&mut m, 0, 0x8000), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_cdl_write(&mut m, 0, 0, &[1], 99), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_set_trace(&mut m, 0b100, 0), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_set_trace(&mut m, 0b001, 0x8000), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_set_events(&mut m, 0x8000_0000, raster::NONE, raster::NONE), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_set_events(&mut m, 0, raster::NONE, 10), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_set_events(&mut m, 0, raster::ANY, raster::NONE), Err(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_set_events(&mut m, 0, -5, 0), Err(status::NOT_SUPPORTED));
}
