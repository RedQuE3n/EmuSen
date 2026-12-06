use super::*;
use crate::machine::{BIOS_ID, CYCLES_PER_SAMPLE, standard_rate};
use crate::media::sample::{disc, exe};
use crate::media::{LICENCE_SECTOR, RAW_SECTOR};

fn create(image: &[u8], settings: &[(&str, &str)], files: Vec<emusen_native::abi::File<'_>>) -> Result<Machine, i32> {
    Machine::create(&Create::plain(image, settings, files))
}

fn create_empty(settings: &[(&str, &str)], files: Vec<emusen_native::abi::File<'_>>) -> Result<Machine, i32> {
    Machine::create_empty("psx", &Create::plain(&[], settings, files))
}

/// Diamond_Shell.md §1.2: started empty, the drive is listed empty with its lid closed, the open kernel finds no
/// disc and draws its screen; with no disc the player's BIOS that was given names the market, the Americas' first,
/// and the Region setting overrules it.
#[test]
fn the_console_starts_empty_and_its_market_comes_from_the_bios_given() {
    assert!(Machine::starts_empty("psx") && !Machine::starts_empty("x"));
    let mut m = create_empty(&[], Vec::new()).unwrap();
    assert_eq!(m.drives(), vec![Drive { drive: DRIVE, label: "CD-ROM drive".into(), kind: "cd".into(), lid_open: false, loaded: false }]);
    let info = m.machine_info();
    assert_eq!((info.region, info.firmware), (Some(Region::Ntsc), vec![(BIOS_AMERICAS, FirmwareSource::Replacement)]));
    for _ in 0..420 {
        m.advance();
    }
    let at = |x: usize, y: usize| u16::from_le_bytes([m.board.gpu.vram.bytes[2 * (y * 1024 + x)], m.board.gpu.vram.bytes[2 * (y * 1024 + x) + 1]]);
    assert_eq!(at(2, 120), 1 | 1 << 5 | 2 << 10, "the open kernel's shell, its background");
    let image = vec![0x42u8; BIOS_BYTES];
    let file = |which| emusen_native::abi::File { which, data: &image };
    let market = |settings: &[(&str, &str)], files| {
        let m = create_empty(settings, files).unwrap();
        (m.config.market, m.machine_info().firmware)
    };
    assert_eq!(market(&[], vec![file(BIOS_JAPAN)]), (Market::Japan, vec![(BIOS_JAPAN, FirmwareSource::File)]));
    assert_eq!(market(&[], vec![file(BIOS_EUROPE), file(BIOS_JAPAN)]), (Market::Europe, vec![(BIOS_EUROPE, FirmwareSource::File)]));
    assert_eq!(market(&[], vec![file(BIOS_JAPAN), file(BIOS_AMERICAS), file(BIOS_EUROPE)]).0, Market::Americas);
    assert_eq!(market(&[(REGION_KEY, "psx.us")], vec![file(BIOS_EUROPE)]), (Market::Americas, vec![(BIOS_AMERICAS, FirmwareSource::Replacement)]));
    assert!(create_empty(&[], vec![file(9)]).is_err(), "a file Diamond does not name is refused as at any create");
}

#[test]
fn the_stub_reports_the_image_its_market_and_a_black_picture() {
    let mut us = create(&exe(Some("North America"), 64), &[], vec![]).unwrap();
    let info = us.machine_info();
    assert_eq!((info.system.as_str(), info.region, info.frame_rate), ("psx", Some(Region::Ntsc), standard_rate(false)));
    assert_eq!(info.spaces.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["R3000BUS", "RAM", "SCRATCH", "VRAM", "SPURAM", "BIOS", "TTY"]);
    assert_eq!(info.processors.iter().map(|p| (p.name.as_str(), p.registers.len())).collect::<Vec<_>>(), [("R3000", 45), ("GTE", 64)]);
    assert_eq!((info.video.base_width, info.video.base_height, info.video.aspect), (320, 240, (4, 3)));
    assert_eq!(info.ports.iter().map(|p| p.controller.as_deref()).collect::<Vec<_>>(), [Some(DUALSHOCK), Some(DUALSHOCK)]);
    assert_eq!(info.firmware, vec![(BIOS_AMERICAS, FirmwareSource::Replacement)]);
    assert!(us.frame().chunks(4).all(|p| p == [0, 0, 0, 255]) && us.frame().len() == 256 * 240 * 4, "the display after GP1(00h), blanked");

    let eu = create(&disc(Market::Europe, Some(2)), &[], vec![]).unwrap();
    assert_eq!((eu.machine_info().region, eu.machine_info().frame_rate, eu.machine_info().video.base_height), (Some(Region::Pal), standard_rate(true), 256));
    assert_eq!(Machine::firmware_for(&disc(Market::Japan, None))[0].name, "scph5500.bin");
    assert_eq!(Machine::firmware_for(&exe(None, 1))[0].name, "scph5501.bin");
    assert!(Machine::firmware_for(&[0; 100]).is_empty());
}

#[test]
fn the_settings_choose_the_region_the_gpu_and_the_ports() {
    let m = create(&disc(Market::Japan, None), &[(REGION_KEY, "psx.eu"), (GPU_KEY, "psx.gpu160"), (PAD_KEYS[0], PAD), (PAD_KEYS[1], "none")], vec![]).unwrap();
    assert_eq!(m.config, Config { market: Market::Europe, gpu: Gpu::Pin160 });
    assert_eq!(m.machine_info().ports.iter().map(|p| p.controller.as_deref()).collect::<Vec<_>>(), [Some(PAD), None]);
    assert_eq!(m.machine_info().firmware, vec![(BIOS_EUROPE, FirmwareSource::Replacement)]);
    assert_eq!(create(&disc(Market::Japan, None), &[(REGION_KEY, "auto")], vec![]).unwrap().config.market, Market::Japan);
    for s in schema() {
        assert!(s.check().is_ok(), "{}", s.key);
    }
}

/// Diamond_Enhancements.md §5: an enhancement declared in either form is a setting the kit's C3 accepts, its
/// default the hardware's, its cost given, in the console's "Enhancements" group, applied between frames; one whose
/// cost is missing is refused by the same rules; and the machine's own schema offers none, the enhancements being
/// `diamond-v1`'s (§24.2).
#[test]
fn an_enhancement_is_declared_with_the_hardwares_value_its_default_and_the_machine_offers_none() {
    assert!(!schema().iter().any(|s| matches!(s.effect, Effect::Enhancement { .. })), "the machine's schema offers no enhancement");
    let forms = [
        Enhancement { key: "e1.switch", label: "A switch", help: "Off is the console.", cost: "Twice the work.", values: Values::Switch },
        Enhancement { key: "e1.choice", label: "A choice", help: "1x is the console.", cost: "Four times the drawing at 2x.", values: Values::Choice(&[("1", "1x (the console's)"), ("2", "2x")]) },
    ];
    for e in &forms {
        let s = e.setting();
        assert!(s.check().is_ok(), "{}: {:?}", s.key, s.check());
        let Effect::Enhancement { hardware, cost } = &s.effect else { panic!("{}: an enhancement", s.key) };
        assert_eq!((hardware.as_str(), s.default.as_str(), cost.as_str(), s.category.as_deref(), s.scope), ([("e1.switch", "false"), ("e1.choice", "1")].iter().find(|k| k.0 == s.key).unwrap().1, hardware.as_str(), e.cost, Some(ENHANCEMENTS_CATEGORY), Scope::Run));
    }
    let uncosted = Enhancement { cost: " ", ..forms.into_iter().next().unwrap() }.setting();
    assert!(uncosted.check().unwrap_err().contains("cost"));
}

#[test]
fn a_frame_is_black_and_silent_at_the_spus_rate_with_the_spu_off() {
    let mut m = create(&exe(None, 1), &[], vec![]).unwrap();
    let mut out = vec![1i16; 4000];
    let mut total = 0;
    for _ in 0..60 {
        Core::advance(&mut m, &mut 0).unwrap();
        let n = m.drain_audio(&mut out, usize::MAX);
        assert!(out[..n].iter().all(|&s| s == 0));
        total += n / 2;
    }
    assert_eq!(total as u64, m.board.now / CYCLES_PER_SAMPLE);
    assert!((44_100..=44_400).contains(&total), "{total}");
    assert_eq!(m.audio_buffered(), 0);
}

#[test]
fn other_images_are_refused_with_words() {
    assert_eq!(create(&[], &[], vec![]).err(), Some(STATUS_NOT_PLAYSTATION));
    assert_eq!(create(&[0xA5; 70_000], &[], vec![]).err(), Some(STATUS_NOT_PLAYSTATION));
    let e = exe(None, 0x1000);
    assert_eq!(create(&e[..e.len() / 2], &[], vec![]).err(), Some(STATUS_EXE_TRUNCATED));
    assert!(Machine::status_text(STATUS_NOT_PLAYSTATION).is_some() && Machine::status_text(STATUS_EXE_TRUNCATED).is_some());
}

#[test]
fn the_players_bios_is_held_read_only_and_other_files_are_refused() {
    let image = vec![0x42u8; BIOS_BYTES];
    let mut m = create(&exe(Some("Japan"), 1), &[], vec![emusen_native::abi::File { which: BIOS_JAPAN, data: &image }]).unwrap();
    assert_eq!(m.space(BIOS_ID).unwrap(), &image[..]);
    assert_eq!(m.cpu.regs.pc, 0xBFC0_0000, "a player's BIOS boots from reset");
    assert_eq!(m.machine_info().firmware, vec![(BIOS_JAPAN, FirmwareSource::File)]);
    assert_eq!(m.space_write(BIOS_ID, 0, &[1]), Err(status::READ_ONLY));
    assert_eq!(create(&exe(None, 1), &[], vec![emusen_native::abi::File { which: 4, data: &image }]).err(), Some(status::BAD_FILE));
    assert_eq!(create(&exe(None, 1), &[], vec![emusen_native::abi::File { which: 1, data: &image[..100] }]).err(), Some(status::BAD_FILE));
    m.set_buttons(0, 0b1010, 0b1111).unwrap();
    m.set_buttons(0, 0b0001, 0b0001).unwrap();
    assert_eq!(m.board.sio0.controller(0).unwrap().buttons(), 0b1011);
    assert_eq!(m.set_buttons(8, 1, 1), Err(status::NO_SUCH_PORT));
}

#[test]
fn the_descriptors_are_the_consoles() {
    let info = Machine::info();
    let psx = &info.systems[0];
    assert_eq!((psx.id.as_str(), psx.extensions.len(), psx.development), ("psx", 6, false));
    assert_eq!(psx.controllers.iter().map(|c| (c.buttons.len(), c.axes.len())).collect::<Vec<_>>(), [(14, 0), (17, 4)]);
    assert!(psx.firmware.iter().all(|f| !f.required && f.size == 524_288));
    let mut bits: Vec<u32> = psx.controllers[1].buttons.iter().map(|b| b.bit).collect();
    bits.sort();
    assert_eq!(bits, (0..17).collect::<Vec<_>>(), "the report's sixteen bits and the Analog button, each once");
}

/// Diamond_Plan.md §4.4: each card a battery file in the raw 128 KiB form, slot 1's file 0 and slot 2's file 4;
/// slot 1 holds a card by default and slot 2 none.
#[test]
fn the_cards_are_battery_files_tracked_until_saved() {
    let m = create(&exe(None, 1), &[], vec![]).unwrap();
    assert_eq!(m.machine_info().battery.iter().map(|b| (b.which, b.suffix.as_str())).collect::<Vec<_>>(), [(0, ".mcr")]);
    let card = vec![0x5Au8; CARD_BYTES];
    let files = vec![emusen_native::abi::File { which: 0, data: &card }, emusen_native::abi::File { which: 4, data: &card }];
    let mut m = create(&exe(None, 1), &[(CARD_KEYS[1], CARD), (TAP_KEYS[0], MULTITAP)], files).unwrap();
    assert_eq!(m.machine_info().battery.iter().map(|b| b.which).collect::<Vec<_>>(), [0, 4]);
    assert_eq!(m.machine_info().ports.iter().map(|p| p.port).collect::<Vec<_>>(), [0, 1, 2, 3, 4], "port 1's multitap adds three");
    assert_eq!(m.battery(4).unwrap(), (&card[..], flags::BATTERY_TRACKED));
    m.board.sio0.card(0).unwrap().changed = true;
    assert_eq!(m.battery(0).unwrap().1, flags::BATTERY_TRACKED | flags::BATTERY_CHANGED);
    m.battery_saved(0).unwrap();
    assert_eq!(m.battery(0).unwrap().1, flags::BATTERY_TRACKED);
    assert_eq!(m.battery_saved(1), Err(status::BAD_FILE));
    let short = vec![0u8; 100];
    assert_eq!(create(&exe(None, 1), &[], vec![emusen_native::abi::File { which: 0, data: &short }]).err(), Some(status::BAD_FILE));
    let none = create(&exe(None, 1), &[(CARD_KEYS[0], "none")], vec![]).unwrap();
    assert!(none.machine_info().battery.is_empty());
}

/// Since 1.3 (EmuSen_CoreAPI.md §6.3): core info lists both cards' files, so a host passes them at the first create,
/// and a card's file given for a slot the settings leave empty is taken and ignored rather than refused.
#[test]
fn core_info_lists_both_cards_and_an_empty_slots_file_is_ignored() {
    let listed: Vec<(u32, String)> = Machine::battery_files("psx").unwrap().into_iter().map(|b| (b.which, b.suffix)).collect();
    assert_eq!(listed, [(0, ".mcr".to_owned()), (4, ".2.mcr".to_owned())]);
    assert!(Machine::battery_files("psx").unwrap().iter().all(|b| b.kind == BatteryKind::Removable), "cards a player carries (Diamond_Cards.md §6)");
    let slots: Vec<(Option<String>, Option<String>, Option<u32>)> = Machine::battery_files("psx").unwrap().into_iter().map(|b| (b.medium, b.label, b.port)).collect();
    assert_eq!(slots, [(Some("psx.card".into()), Some("Slot 1".into()), None), (Some("psx.card".into()), Some("Slot 2".into()), None)], "the console's two slots of one medium (EmuSen_SaveMedia.md §7.1)");
    assert!(Machine::battery_files("snes").is_none());
    let card = vec![0x5Au8; CARD_BYTES];
    let m = create(&exe(None, 1), &[], vec![File { which: 0, data: &card }, File { which: 4, data: &card }]).unwrap();
    assert_eq!(m.machine_info().battery.iter().map(|b| (b.which, b.kind)).collect::<Vec<_>>(), [(0, BatteryKind::Removable)], "slot 2 is empty by default");
    assert_eq!(m.battery(0).unwrap().0, &card[..]);
}

/// `programs/card-save.s` as a game whose save is `fill` in `sector`, its image told apart by them.
fn card_game(sector: u32, fill: u8) -> Vec<u8> {
    let mut image = crate::machine::tests::program(include_str!("../programs/card-save.s"));
    image[0x808..0x80C].copy_from_slice(&sector.to_le_bytes());
    image[0x80C..0x810].copy_from_slice(&(fill as u32).to_le_bytes());
    image
}

/// A machine for `image` over the card file `card`, kept apart from the game or not.
fn over_card(image: &[u8], card: &[u8], apart: bool) -> Machine {
    let settings = Settings::from_pairs(Vec::new());
    Machine::create(&Create { image, settings, files: vec![File { which: 0, data: card }], pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: apart, shared_console: false, device: None }).unwrap()
}

/// Run until the game has saved and one ID after it is taken.
fn played(mut m: Machine) -> Machine {
    for _ in 0..60 {
        Core::advance(&mut m, &mut 0).unwrap();
        if m.board.ram_word(0xFFFF0) == 0xD1A0_D00E && m.board.ram_word(0x10_0280) > 0 {
            return m;
        }
    }
    panic!("the save did not finish: {:02X?}", &m.board.ram[0x10_0100..0x10_0110]);
}

/// What a host does at a frame's end: the card's file written when the machine says it changed.
fn host_saves(m: &mut Machine, file: &mut Vec<u8>) {
    let (data, f) = m.battery(0).unwrap();
    if f & flags::BATTERY_CHANGED != 0 {
        *file = data.to_vec();
        m.battery_saved(0).unwrap();
    }
}

fn sector(file: &[u8], n: usize) -> &[u8] {
    &file[n * 128..n * 128 + 128]
}

/// One card file used by two games: A saves, a state of A is made, B saves, then A's state is loaded and a frame
/// run, the host writing the card whenever the machine says it changed; the card file at the end, and the machine.
fn a_then_b_then_as_state(apart: bool) -> (Vec<u8>, Machine) {
    let (a, b) = (card_game(0x100, 0xA5), card_game(0x140, 0xB6));
    let mut file = vec![0u8; CARD_BYTES];
    let mut ma = played(over_card(&a, &file, apart));
    host_saves(&mut ma, &mut file);
    assert!(sector(&file, 0x100).iter().all(|&x| x == 0xA5), "A's save is on the card");
    let mut state = vec![0; ma.state_size()];
    ma.save_state(&mut state).unwrap();
    let mut mb = played(over_card(&b, &file, apart));
    host_saves(&mut mb, &mut file);
    assert!(sector(&file, 0x140).iter().all(|&x| x == 0xB6), "B's save is on the card");
    let mut ma = over_card(&a, &file, apart);
    ma.load_state(&state).unwrap();
    host_saves(&mut ma, &mut file);
    let passes = ma.board.ram_word(0x10_0280);
    while ma.board.ram_word(0x10_0280) == passes {
        Core::advance(&mut ma, &mut 0).unwrap();
        host_saves(&mut ma, &mut file);
    }
    (file, ma)
}

/// Diamond_Cards.md §1 and §10.1, the hazard: on the code before the card mode, and per game still, A's state puts
/// back the card it holds and the host writes it, so B's save is gone though B was never loaded again.
#[test]
fn per_game_a_state_puts_its_card_back() {
    let (file, _) = a_then_b_then_as_state(false);
    assert!(sector(&file, 0x140).iter().all(|&x| x == 0), "B's save is gone");
    assert!(sector(&file, 0x100).iter().all(|&x| x == 0xA5));
}

/// Diamond_Cards.md §6, the fix: with the cards kept apart, B's save survives A's state, A's with it, and the game
/// sees the card as newly inserted, its flag 08h in the next ID's reply.
#[test]
fn a_shared_cards_save_survives_a_state_of_another_game() {
    let (file, m) = a_then_b_then_as_state(true);
    assert!(sector(&file, 0x140).iter().all(|&x| x == 0xB6), "B's save survives A's state: {:02X?}", &sector(&file, 0x140)[..8]);
    assert!(sector(&file, 0x100).iter().all(|&x| x == 0xA5), "and A's");
    assert_eq!(m.card_in(0).unwrap().data, file, "the machine's card is the file");
    assert_eq!(m.board.ram[0x10_0201], crate::card::FLAG_NEW, "the ID after the load answers the flag of a card just inserted");
}

/// Diamond_Cards.md §10.3: per game, a save's states are those of the code before the card mode, byte for byte:
/// the state after a game's save, after that state is loaded over a blank card, and five frames on.
#[test]
fn per_game_states_are_the_ones_before_the_card_mode() {
    fn fnv(b: &[u8]) -> u64 {
        b.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, &x| (h ^ x as u64).wrapping_mul(0x100_0000_01B3))
    }
    fn digest(m: &Machine) -> u64 {
        let mut s = vec![0; m.state_size()];
        m.save_state(&mut s).unwrap();
        fnv(&s)
    }
    let game = card_game(0x100, 0xA5);
    let blank = vec![0u8; CARD_BYTES];
    let mut m = create(&game, &[], vec![File { which: 0, data: &blank }]).unwrap();
    while m.board.ram_word(0xFFFF0) != 0xD1A0_D00E || m.board.ram_word(0x10_0280) == 0 {
        Core::advance(&mut m, &mut 0).unwrap();
    }
    let mut s = vec![0; m.state_size()];
    m.save_state(&mut s).unwrap();
    let mut n = create(&game, &[], vec![File { which: 0, data: &blank }]).unwrap();
    n.load_state(&s).unwrap();
    let loaded = digest(&n);
    for _ in 0..5 {
        Core::advance(&mut n, &mut 0).unwrap();
    }
    let got = [fnv(&s), loaded, digest(&n)];
    // A state holds the kernel's RAM: the open kernel of Diamond_Shell.md S3 moved it, and the values of 2026-10-15
    // (8861_35FF_EF13_5A26 twice, 55CD_ED3F_58B6_961E) are still the earlier image's.
    assert_eq!(got, [0x9AD6_40C9_3A24_5911, 0x9AD6_40C9_3A24_5911, 0x4AC8_04C6_8D09_3A71], "re-recorded on the shell's kernel, 2026-10-17");
}

/// A disc of music alone as a sheet and its track: 300 sectors of a tone.
pub(crate) fn audio_disc() -> (Vec<u8>, Vec<u8>) {
    let cue = b"FILE \"music.bin\" BINARY\n  TRACK 01 AUDIO\n    INDEX 01 00:00:00\n".to_vec();
    let bin: Vec<u8> = (0..300 * 2352).map(|i| ((i / 4) % 64) as u8).collect();
    (cue, bin)
}

/// Diamond_Shell.md §5.1 (S5): a disc of music alone is no game, refused at create with words, and goes in the drive
/// through the lid as any disc does; a disc of data without the licence is still refused.
#[test]
fn an_audio_disc_goes_in_the_drive_and_is_no_game() {
    let (cue, bin) = audio_disc();
    let files = || vec![File { which: MEDIA_FILE, data: &bin }];
    assert_eq!(create(&cue, &[], files()).err(), Some(STATUS_NOT_PLAYSTATION));
    let mut m = create_empty(&[], Vec::new()).unwrap();
    m.media_lid(DRIVE, true).unwrap();
    assert_eq!(m.media_insert(DRIVE, &Insert { image: Some(&cue), files: files(), restore: false }), Ok(()));
    m.media_lid(DRIVE, false).unwrap();
    assert!(m.drives()[0].loaded && m.disc_print != 0, "the disc is in the drive and printed");
    let mut unlicensed = disc(Market::Americas, Some(2));
    unlicensed[LICENCE_SECTOR * RAW_SECTOR + 24] = b'X';
    m.media_lid(DRIVE, true).unwrap();
    assert_eq!(m.media_insert(DRIVE, &Insert { image: Some(&unlicensed), files: Vec::new(), restore: false }), Err(STATUS_NOT_PLAYSTATION));
}

/// MEDIA (EmuSen_CoreAPI.md §6.23): a disc changes only through the open lid, or for a state about to load; the
/// drive is machine info's; a state loads only over the disc it was made on.
#[test]
fn a_disc_changes_through_the_lid_and_a_state_keeps_to_its_disc() {
    let (us, jp) = (disc(Market::Americas, Some(2)), disc(Market::Japan, Some(2)));
    let mut m = create(&us, &[], vec![]).unwrap();
    fn insert(image: Option<&[u8]>, restore: bool) -> Insert<'_> {
        Insert { image, files: Vec::new(), restore }
    }
    assert_eq!(m.drives(), vec![Drive { drive: DRIVE, label: "CD-ROM drive".into(), kind: "cd".into(), lid_open: false, loaded: true }]);
    assert_eq!(m.media_insert(DRIVE, &insert(Some(&jp), false)), Err(status::LID_CLOSED));
    assert_eq!(m.media_lid(1, true), Err(status::NO_SUCH_DRIVE));
    let mut state = vec![0; m.state_size()];
    m.save_state(&mut state).unwrap();
    let first = m.disc_print;
    m.media_lid(DRIVE, true).unwrap();
    assert!(m.board.cdrom.lid_open && m.drives()[0].lid_open);
    assert_eq!(m.media_insert(DRIVE, &insert(Some(&exe(None, 1)), false)), Err(STATUS_NOT_PLAYSTATION), "a program is no disc");
    m.media_insert(DRIVE, &insert(Some(&jp), false)).unwrap();
    m.media_lid(DRIVE, false).unwrap();
    assert!(m.disc_print != first && m.disc_print != 0 && !m.board.cdrom.lid_open);
    assert_eq!(emusen_native::ffi::Status::status(&m.load_state(&state).unwrap_err()), status::WRONG_MEDIA);
    m.media_insert(DRIVE, &insert(Some(&us), true)).unwrap();
    assert_eq!(m.disc_print, first);
    m.load_state(&state).unwrap();
    m.media_lid(DRIVE, true).unwrap();
    m.media_insert(DRIVE, &insert(None, false)).unwrap();
    assert_eq!((m.disc_print, m.drives()[0].loaded), (0, false));
    Core::advance(&mut m, &mut 0).unwrap();
    let program = create(&exe(None, 1), &[], vec![]).unwrap();
    assert!(!program.drives()[0].loaded, "a program's console has an empty drive");
}

/// The DualShock's sticks through `set_axis` and its Analog button through bit 16 of `set_buttons`.
#[test]
fn the_sticks_and_the_analog_button_reach_the_dualshock() {
    let mut m = create(&exe(None, 1), &[], vec![]).unwrap();
    m.set_buttons(0, 1 << 16, 1 << 16).unwrap();
    m.set_axis(0, 0, 1.0).unwrap();
    m.set_axis(0, 1, -1.0).unwrap();
    assert_eq!(m.board.sio0.controller(0).unwrap().report(), [0x73, 0x5A, 0xFF, 0xFF, 0x80, 0x80, 0xFF, 0x00]);
    assert_eq!(m.set_axis(8, 0, 0.0), Err(status::NO_SUCH_PORT));
}

/// One frame: the picture, the sound, and the state with its frame count (bytes 8 to 16) left out.
fn frame_of(m: &mut Machine) -> (Vec<u8>, Vec<i16>, Vec<u8>) {
    Core::advance(m, &mut 0).unwrap();
    let mut sound = vec![0i16; 1 << 14];
    let n = m.drain_audio(&mut sound, usize::MAX);
    sound.truncate(n);
    let mut state = vec![0; m.state_size()];
    m.save_state(&mut state).unwrap();
    state[8..16].fill(0);
    (m.frame().to_vec(), sound, state)
}

/// The fields of `layout` in which states `x` and `y` differ.
fn differing(layout: &str, x: &[u8], y: &[u8]) -> Vec<String> {
    let fields: Vec<(usize, &str)> = layout.lines().filter_map(|l| Some((l.split(' ').next()?.parse().ok()?, l.rsplit(' ').next()?))).collect();
    let mut out: Vec<String> = Vec::new();
    for i in (0..x.len()).filter(|&i| x[i] != y[i]) {
        let name = fields.iter().rev().find(|f| f.0 <= i).map_or("?", |f| f.1);
        if out.last().is_none_or(|l| l != name) {
            out.push(name.to_owned());
        }
    }
    out
}

/// Diamond_Native.md §27: reset 30 frames in, the machine runs on as a fresh one of the same image does, frame for
/// frame: the same picture and sound, and the same state but for the frame count, which runs on, and for the
/// devices in the ports, which /RESET does not reach, until the kernel has spoken to them again; a program on the
/// open kernel, a disc, and the console started empty, whose shell polls the pads.
#[test]
fn reset_runs_on_as_a_fresh_machine_does() {
    let program = crate::machine::tests::program("loop: j loop\nnop");
    let us = disc(Market::Americas, Some(2));
    let makers: [(&str, Box<dyn Fn() -> Machine>); 3] =
        [("program", Box::new(|| create(&program, &[], vec![]).unwrap())), ("disc", Box::new(|| create(&us, &[], vec![]).unwrap())), ("empty", Box::new(|| create_empty(&[], vec![]).unwrap()))];
    for (name, make) in makers {
        let mut a = make();
        for _ in 0..30 {
            Core::advance(&mut a, &mut 0).unwrap();
        }
        a.drain_audio(&mut vec![0; 1 << 16], usize::MAX);
        Core::reset(&mut a).unwrap();
        let mut b = make();
        let mut devices = 0;
        for f in 0..120 {
            let (x, y) = (frame_of(&mut a), frame_of(&mut b));
            assert!(x.0 == y.0 && x.1 == y.1, "{name}, frame {f} after the reset: the picture or the sound differs");
            let fields = differing(&a.layout(), &x.2, &y.2);
            assert!(fields.iter().all(|d| d.starts_with("Bus.Sio0.Port") && (d.contains(".Controller.") || d.contains(".Card."))), "{name}, frame {f} after the reset: {fields:?}");
            devices = if fields.is_empty() { devices } else { f + 1 };
        }
        assert!(devices < 120 && (name == "empty" || devices == 0), "{name}: the devices differ until frame {devices}");
        assert_eq!(Core::frame_count(&a), 150, "{name}");
    }
}

/// §27: what /RESET does not reach is kept: the card with its contents and the change the host has not saved, the
/// button held, the disc with the lid left open; and the host's bound on the sound.
#[test]
fn reset_keeps_the_cards_the_buttons_the_disc_and_the_lid() {
    let mut m = played(over_card(&card_game(0x100, 0xA5), &vec![0u8; CARD_BYTES], false));
    m.set_buttons(0, 1 << 3, 1 << 3).unwrap();
    m.set_audio_limit(1000);
    let card = m.battery(0).unwrap().0.to_vec();
    assert_eq!(m.battery(0).unwrap().1 & flags::BATTERY_CHANGED, flags::BATTERY_CHANGED);
    Core::reset(&mut m).unwrap();
    assert!(m.battery(0).unwrap() == (&card[..], flags::BATTERY_TRACKED | flags::BATTERY_CHANGED) && sector(&card, 0x100).iter().all(|&x| x == 0xA5));
    assert_eq!((m.cpu.regs.pc, m.board.now, m.board.ram_word(0xFFFF0)), (0xBFC0_0000, 0, 0), "the console starts again");
    assert_eq!(m.board.sio0.controller(0).unwrap().buttons() & 1 << 3, 1 << 3);
    Core::advance(&mut m, &mut 0).unwrap();
    assert_eq!(m.board.spu.out.len(), 1000);
    let mut d = create(&disc(Market::Americas, Some(2)), &[], vec![]).unwrap();
    d.media_lid(DRIVE, true).unwrap();
    let print = d.disc_print;
    Core::reset(&mut d).unwrap();
    assert_eq!((d.drives()[0].lid_open, d.drives()[0].loaded, d.disc_print), (true, true, print));
    d.media_lid(DRIVE, false).unwrap();
    for _ in 0..3 {
        Core::advance(&mut d, &mut 0).unwrap();
    }
}
