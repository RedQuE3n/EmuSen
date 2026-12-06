use super::*;
use crate::machine::{CARTRAM_ID, RAM_ID, ROM_ID};
use crate::media::{Market, Media};
use crate::model::Model;
use emusen_native::debug::{drain_coverage, drain_profile, flag, kind, run};
use emusen_native::ffi::StateMachine;

const RESUME: u32 = run::UNCHECKED | run::CONTINUE;

/// The frame interrupt on, its handler at $38 reading the status and returning; a loop that calls a routine counting
/// in $C000 through HL. The labels are the assembler's.
const CALLS: &str = "
        di
        jp main
        org $38
irq:    push af
        in a,($BF)
        pop af
        ei
        ret
        org $66
nmi:    retn
main:   im 1
        ld sp,$DFF0
        ld a,$20
        out ($BF),a
        ld a,$81
        out ($BF),a
        ld a,$9F
        out ($7F),a
        ei
loop:   call count
        jr loop
count:  ld hl,$C000
        inc (hl)
        ret
";

struct Program {
    machine: Machine,
    labels: std::collections::BTreeMap<String, i64>,
}

impl Program {
    fn at(&self, label: &str) -> u32 {
        self.labels[label] as u32
    }
}

/// The source at $0000 in a 32 KiB export cartridge with Sega's header, or of `banks` banks on Sega's mapper, run
/// from reset on a Master System II with no BIOS.
fn program(source: &str, banks: usize) -> Program {
    let code = beryl_z80::asm::assemble(source, 0).unwrap();
    let mut rom = crate::media::sample::cartridge(banks * 0x4000, 4);
    rom[..code.bytes.len()].copy_from_slice(&code.bytes);
    let media = Media::read(&rom).unwrap();
    Program { machine: Machine::new(media, Market::Americas, Model::Sms2, &rom), labels: code.symbols }
}

fn state(m: &Machine) -> Vec<u8> {
    let mut v = vec![0; m.state_size()];
    let n = m.save_state(&mut v).unwrap();
    v.truncate(n);
    v
}

fn sound(m: &mut Machine) -> Vec<i16> {
    let mut out = vec![0; 8192];
    let n = m.audio.drain(&mut out, usize::MAX);
    out.truncate(n);
    out
}

fn run_out(m: &mut Machine) -> u32 {
    let mut stops = 0;
    while m.run_frame_debug(RESUME) != 0 {
        stops += 1;
    }
    stops
}

// The kit's C15 on the core: every table armed with nothing to hit gives the plain frame's state, picture and sound.
#[test]
fn an_armed_frame_with_nothing_to_hit_is_the_plain_frame() {
    let (mut a, mut b) = (program(CALLS, 2).machine, program(CALLS, 2).machine);
    b.hooks.configure(flag::CALLS | flag::WRITES | flag::PROFILING | 1 << flag::COVERAGE, i32::MIN, -1);
    b.hooks.set_breakpoints(&[-2, -2]);
    b.hooks.set_ranges(0, &[RAM_ID, 0, 0x1FFF, Z80BUS_ID, 0, 0xFFFF]);
    b.hooks.set_ranges(1, &[RAM_ID, 0x1FF0, 0x1FF0]);
    for _ in 0..4 {
        a.advance();
        assert_eq!(b.run_frame_debug(0), 0);
        let (sa, sb) = (sound(&mut a), sound(&mut b));
        assert_eq!((state(&b), b.frame_bytes(), sb), (state(&a), a.frame_bytes(), sa));
        b.hooks.writes_log.clear();
        b.hooks.calls_log.clear();
    }
    let mut covered = 0;
    assert!(drain_coverage(&mut b.hooks, 0, &mut vec![0; 1 << 13], &mut covered) > 0 && covered > 0);
}

// A breakpoint stops in front of its instruction with the frame left open, and an unchecked resume runs past it once.
#[test]
fn a_breakpoint_stops_in_front_of_its_instruction() {
    let p = program(CALLS, 2);
    let (count, mut m) = (p.at("count"), p.machine);
    m.hooks.set_breakpoints(&[count as i32, count as i32]);
    assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
    assert_eq!((m.cpu.regs.pc as u32, m.frames, m.debug_open), (count, 0, true));
    let before = m.bus.ram[0];
    assert_eq!(m.run_frame_debug(RESUME), stop::BREAKPOINT);
    assert_eq!((m.cpu.regs.pc as u32, m.bus.ram[0]), (count, before.wrapping_add(1)), "one pass of the routine between the stops");
    assert_eq!(m.frames, 0, "the frame stays open");
}

// Stops through a frame, each resumed, leave it as a plain one makes it: the devices brought to time at each stop change nothing.
#[test]
fn a_frame_stopped_and_resumed_is_the_plain_frame() {
    let p = program(CALLS, 2);
    let (count, irq) = (p.at("count"), p.at("irq"));
    let (mut a, mut b) = (program(CALLS, 2).machine, p.machine);
    b.hooks.set_breakpoints(&[count as i32, count as i32, irq as i32, irq as i32]);
    for _ in 0..3 {
        a.advance();
        assert!(run_out(&mut b) > 100);
        let (sa, sb) = (sound(&mut a), sound(&mut b));
        assert_eq!((state(&b), b.frame_bytes(), sb), (state(&a), a.frame_bytes(), sa));
    }
}

// A stop brings the VDP and the PSG to the bus's time, so a unit read there is the present's: a seeded fault that left them behind passed every test (Endou_Native.md §15.8).
#[test]
fn a_stop_brings_every_device_to_its_time() {
    let p = program(CALLS, 2);
    let (count, mut m) = (p.at("count"), p.machine);
    m.hooks.set_breakpoints(&[count as i32, count as i32]);
    for _ in 0..300 {
        assert_eq!(m.run_frame_debug(RESUME), stop::BREAKPOINT);
    }
    let (vdp, psg) = (unit_values(&m, VDP).unwrap(), m.bus.sound.ticks);
    m.bus.settle();
    assert_eq!((unit_values(&m, VDP).unwrap(), m.bus.sound.ticks), (vdp, psg));
    assert!((1..200).contains(&m.bus.vdp.line), "mid-frame: line {}", m.bus.vdp.line);
}

// EACH stops in front of every instruction, and each unchecked resume moves the machine by one.
#[test]
fn each_stops_in_front_of_every_instruction() {
    let p = program(CALLS, 2);
    let (looping, count, mut m) = (p.at("loop"), p.at("count"), p.machine);
    m.hooks.configure(flag::EACH, i32::MIN, -1);
    assert_eq!(m.run_frame_debug(0), stop::EACH);
    let mut seen = Vec::new();
    for _ in 0..16 {
        seen.push(m.cpu.regs.pc as u32);
        assert_eq!(m.run_frame_debug(RESUME), stop::EACH);
    }
    let start = seen.iter().position(|&pc| pc == looping).unwrap();
    assert_eq!(&seen[start..start + 5], [looping, count, count + 3, count + 4, looping + 3], "CALL, LD HL, INC (HL), RET, JR");
}

// A CALL pushes and RET pops; a depth target steps out of the routine; the frame interrupt stops in front of its handler with an IRQ in the log, and Pause's NMI with an NMI.
#[test]
fn the_call_stack_follows_calls_interrupts_and_returns() {
    let p = program(CALLS, 2);
    let (looping, count, irq, nmi, mut m) = (p.at("loop"), p.at("count"), p.at("irq"), p.at("nmi"), p.machine);
    m.hooks.configure(flag::CALLS, i32::MIN, -1);
    m.hooks.set_breakpoints(&[count as i32 + 3, count as i32 + 3]);
    assert_eq!(m.run_frame_debug(0), stop::BREAKPOINT);
    assert_eq!(m.hooks.stack, [(looping, count)]);
    m.hooks.set_breakpoints(&[]);
    m.hooks.configure(flag::CALLS, 0, -1);
    assert_eq!(m.run_frame_debug(RESUME), stop::DEPTH);
    assert_eq!((m.cpu.regs.pc as u32, m.hooks.stack.len()), (looping + 3, 0), "out of the routine at the JR");
    m.hooks.configure(flag::CALLS | flag::INTERRUPTS, i32::MIN, -1);
    assert_eq!(m.run_frame_debug(RESUME), stop::INTERRUPT);
    assert_eq!(m.cpu.regs.pc as u32, irq);
    let top = *m.hooks.calls_log.last().unwrap();
    assert_eq!((top.kind, top.target), (kind::IRQ, irq));
    while m.run_frame_debug(RESUME) != 0 {}
    m.pads[0] = crate::io::PAUSE as u32;
    assert_eq!(m.run_frame_debug(0), stop::INTERRUPT);
    let top = *m.hooks.calls_log.last().unwrap();
    assert_eq!((top.kind, top.target, m.cpu.regs.pc as u32), (kind::NMI, nmi, nmi));
}

// A watch logs the routine's store on the bus and in work RAM with the storing instruction's address; a data breakpoint stops in front of the next instruction.
#[test]
fn watches_and_data_breakpoints_see_stores_on_the_bus_and_in_ram() {
    let p = program(CALLS, 2);
    let (count, mut m) = (p.at("count"), p.machine);
    m.hooks.configure(flag::WRITES, i32::MIN, -1);
    m.hooks.set_ranges(0, &[RAM_ID, 0, 0, Z80BUS_ID, 0xC000, 0xC000]);
    assert_eq!(m.run_frame_debug(0), 0);
    let log = std::mem::take(&mut m.hooks.writes_log);
    let ram: Vec<_> = log.iter().filter(|w| w.space == RAM_ID).collect();
    assert!(!ram.is_empty() && ram.iter().all(|w| (w.address, w.pc) == (0, count + 3)));
    assert_eq!(ram.last().unwrap().value, m.bus.ram[0] as u32);
    assert_eq!(log.iter().filter(|w| w.space == Z80BUS_ID && w.address == 0xC000).count(), ram.len(), "the same stores on the bus");
    assert!(log.iter().all(|w| w.space != CARTRAM_ID));
    m.hooks.set_ranges(0, &[]);
    m.hooks.set_ranges(1, &[RAM_ID, 0, 0]);
    assert_eq!(m.run_frame_debug(0), stop::DATA);
    assert_eq!(m.cpu.regs.pc as u32, count + 4, "in front of the RET after the store");
    assert!(!m.bus.watch && m.bus.landed.is_empty(), "the bus reports nothing between debugged frames");
}

// Sega's mapper with its RAM in slot 2: a store at $8000 is reported in CARTRAM at its offset, and not in work RAM.
#[test]
fn a_store_in_the_cartridge_s_ram_is_reported_there() {
    let p = program("    ld a,$08\n    ld ($FFFC),a\n    ld a,$5A\n    ld ($8001),a\n    halt\n", 4);
    let mut m = p.machine;
    assert!(m.bus.cart.ram.len() > 0);
    m.hooks.configure(flag::WRITES, i32::MIN, -1);
    m.hooks.set_ranges(0, &[CARTRAM_ID, 0, 0x7FFF, RAM_ID, 0, 0x1FFF]);
    assert_eq!(m.run_frame_debug(0), 0);
    let log: Vec<_> = m.hooks.writes_log.iter().map(|w| (w.space, w.address, w.value, w.pc)).collect();
    assert_eq!(log, [(RAM_ID, 0x1FFC, 0x08, 2), (CARTRAM_ID, 1, 0x5A, 7)], "$FFFC lands in work RAM's copy, $8001 in the cartridge's RAM");
}

// Coverage marks each instruction run and nothing else; the profile charges the routine's three instructions to it.
#[test]
fn coverage_and_the_profile_charge_what_ran() {
    let p = program(CALLS, 2);
    let (looping, count, mut m) = (p.at("loop"), p.at("count"), p.machine);
    m.hooks.configure(flag::CALLS | flag::PROFILING | 1 << flag::COVERAGE, i32::MIN, -1);
    assert_eq!(m.run_frame_debug(0), 0);
    let mut bits = vec![0u8; 1 << 13];
    let mut n = 0;
    drain_coverage(&mut m.hooks, 0, &mut bits, &mut n);
    let hit = |at: u32| bits[(at >> 3) as usize] >> (at & 7) & 1 != 0;
    assert!([0, 1, looping, looping + 3, count, count + 3, count + 4].iter().all(|&at| hit(at)));
    assert!(!hit(count + 1) && !hit(looping + 1) && !hit(0x66), "operand bytes and the NMI's handler never ran");
    let mut pairs = vec![0i64; 64];
    let k = drain_profile(&mut m.hooks, &mut pairs);
    let routine = pairs[..2 * k].chunks(2).find(|p| p[0] == count as i64).map(|p| p[1]).unwrap();
    let calls = m.hooks.calls_log.iter().filter(|c| c.target == count && c.kind == kind::CALL).count() as i64;
    assert!(calls > 0 && (3 * calls - 3..=3 * calls).contains(&routine), "three instructions a call, the frame's last perhaps unfinished: {routine} for {calls}");
}

// The registers are beryl-z80's list; the units are the VDP, the PSG, the board and the I/O chip, each answered with its count, and the id past them refused.
#[test]
fn the_registers_and_units_answer_as_machine_info_names_them() {
    use emusen_native::core::Core;
    let mut m = program(CALLS, 2).machine;
    m.advance();
    let info = m.machine_info();
    assert_eq!(info.processors[0].registers.len(), 18);
    assert_eq!((info.processors[0].registers[11].0.as_str(), info.processors[0].code_space), ("PC", Some(Z80BUS_ID)));
    let r = m.debug_registers(0).unwrap();
    assert_eq!((r[10], r[11], r[15]), (m.cpu.regs.sp as i64, m.cpu.regs.pc as i64, 1), "SP, PC and IM 1");
    let units = m.units();
    assert_eq!(units.iter().map(|u| (u.id, u.name.as_str(), u.kind.as_str())).collect::<Vec<_>>(), [(256, "VDP", "video"), (257, "PSG", "audio"), (258, "Board", "cartridge"), (259, "IO", "io")]);
    for u in &units {
        assert_eq!(m.debug_registers(u.id).unwrap().len(), u.registers.len(), "{}", u.name);
    }
    assert_eq!(m.debug_registers(260), Err(emusen_native::core::status::NOT_SUPPORTED));
    let value = |id: u32, name: &str| m.debug_registers(id).unwrap()[units.iter().find(|u| u.id == id).unwrap().registers.iter().position(|r| r.0 == name).unwrap()];
    assert_eq!((value(VDP, "R1"), value(VDP, "Variant"), value(VDP, "Lines")), (0x20, 2, 192));
    assert_eq!((value(PSG, "Volume0"), value(PSG, "Latch")), (0xF, 1), "the latch byte $9F: tone 0's attenuation, silent");
    assert_eq!((value(BOARD, "Mapper"), value(IO, "MemoryControl")), (0, 0xAB));
    let request = emusen_native::core::Create { image: &[], settings: Default::default(), files: Vec::new(), pixel_formats: 1, host_abi_version: emusen_native::core::sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None };
    let empty = Machine::create_empty("sms", &request).unwrap();
    assert_eq!(empty.units().iter().map(|u| u.name.as_str()).collect::<Vec<_>>(), ["VDP", "PSG", "IO"], "an empty slot has no board, a seeded fault's listing of one passed every test (Endou_Native.md §15.8)");
    assert_eq!(empty.debug_registers(BOARD), Err(emusen_native::core::status::NOT_SUPPORTED));
    let sg = Machine::new(Media::read(&[0u8; 0x2000]).unwrap(), Market::Japan, Model::Sg1000, &[0u8; 0x2000]);
    assert_eq!(sg.units().iter().map(|u| u.name.as_str()).collect::<Vec<_>>(), ["VDP", "PSG", "Board"], "the SG-1000 has no ports $3E and $3F");
    assert_eq!(sg.debug_registers(VDP).unwrap()[sg.units()[0].registers.iter().position(|r| r.0 == "Variant").unwrap()], 4);
    // A console with an FM unit lists it last, its registers as the chip and port $F2 hold them (Endou_Native.md §16.8).
    let image = crate::programs::images::image(&crate::programs::images::OPLL);
    let mut fm = Machine::new(Media::read(&image).unwrap(), Market::Japan, Model::JapaneseSms, &image);
    for _ in 0..30 {
        fm.advance();
    }
    let units = fm.units();
    assert_eq!(units.iter().map(|u| (u.id, u.name.as_str(), u.kind.as_str())).collect::<Vec<_>>()[4], (FM, "FM", "audio"));
    let regs = fm.debug_registers(FM).unwrap();
    let at = |name: &str| units[4].registers.iter().position(|r| r.0 == name).unwrap();
    assert_eq!(regs.len(), 65);
    assert_eq!((regs[at("Control")], regs[at("User0")], regs[at("Fnum0")], regs[at("Block0")], regs[at("Key0")]), (1, 0x21, 0x120, 4, 1), "the program's first voice");
}

// The bus reads as the Z80 sees it, mirrors and all, with no side effect, and takes no write.
#[test]
fn the_bus_reads_as_the_z80_sees_it_and_changes_nothing() {
    use emusen_native::core::Core;
    let mut m = program(CALLS, 2).machine;
    m.advance();
    m.bus.ram[0x10] = 0xAB;
    let before = state(&m);
    let mut out = [0u8; 4];
    m.space_read(Z80BUS_ID, 0xC010, &mut out[..1]).unwrap();
    m.space_read(Z80BUS_ID, 0xE010, &mut out[1..2]).unwrap();
    m.space_read(Z80BUS_ID, 0xFFFF, &mut out[2..4]).unwrap();
    assert_eq!(out, [0xAB, 0xAB, m.bus.ram[0x1FFF], m.bus.cart.rom[0]], "work RAM, its mirror, and the wrap to $0000");
    assert_eq!(state(&m), before);
    assert_eq!((m.space_size(Z80BUS_ID), m.space_write(Z80BUS_ID, 0xC000, &[1])), (Ok(0x10000), Err(emusen_native::core::status::READ_ONLY)));
    let info = m.machine_info();
    let bus = &info.spaces[0];
    assert_eq!((bus.id, bus.name.as_str(), bus.read_only, bus.view, bus.reports_stores), (Z80BUS_ID, "Z80BUS", true, true, true));
    assert_eq!(info.spaces.iter().filter(|s| s.reports_stores).map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Z80BUS", "RAM"]);
}

// The code reads in the Z80's instruction set on the bus, and in the ROM at its offsets past 64 KiB.
#[test]
fn the_code_lists_on_the_bus_and_in_a_space_at_its_offsets() {
    use emusen_native::core::Core;
    let p = program(CALLS, 16);
    let (main, mut m) = (p.at("main"), p.machine);
    let text = |list: Vec<Instruction>| list.iter().map(|i| (i.address, format!("{} {}", i.mnemonic, i.operands).trim().to_owned())).collect::<Vec<_>>();
    assert_eq!(text(Core::debug_disassemble(&mut m, 0, Z80BUS_ID, 0, 2).unwrap()), [(0, "DI".to_owned()), (1, format!("JP ${main:04X}"))]);
    m.bus.cart.rom[0x1_FFFE..0x2_0001].copy_from_slice(&[0x3E, 0x05, 0xC9]);
    assert_eq!(text(Core::debug_disassemble(&mut m, 0, ROM_ID, 0x1_FFFE, 2).unwrap()), [(0x1_FFFE, "LD A,$05".to_owned()), (0x2_0000, "RET".to_owned())]);
    assert_eq!(Core::debug_disassemble(&mut m, 0, Z80BUS_ID, 0xFFFF, 2).unwrap()[1].address, 0, "the bus wraps");
    assert_eq!(Core::debug_disassemble(&mut m, 1, Z80BUS_ID, 0, 1).err(), Some(emusen_native::core::status::NOT_SUPPORTED));
    assert_eq!(Core::debug_disassemble(&mut m, 0, 99, 0, 1).err(), Some(emusen_native::core::status::NO_SUCH_SPACE));
    assert_eq!(Core::debug_disassemble(&mut m, 0, Z80BUS_ID, 0, 10_000).unwrap().len(), 4096);
}

#[test]
fn debug_set_register_masks_widths_and_rejects_read_only() {
    use emusen_native::core::Core;
    let mut m = program(CALLS, 4).machine;
    m.debug_set_register(0, 0, 0x1_ABCD).unwrap();
    m.debug_set_register(0, 11, 0x9_1234).unwrap();
    m.debug_set_register(0, 15, 0xFF).unwrap();
    m.debug_set_register(0, 16, 0xFE).unwrap();
    assert_eq!((m.cpu.regs.af, m.cpu.regs.pc, m.cpu.regs.im, m.cpu.regs.iff1), (0xABCD, 0x1234, 3, false));
    assert_eq!(m.debug_set_register(0, 18, 0), Err(status::NOT_SUPPORTED));
    assert_eq!(m.debug_set_register(1, 0, 0), Err(status::NOT_SUPPORTED));

    m.debug_set_register(VDP, 0, 0x1_24).unwrap();
    m.debug_set_register(VDP, 13, 0xFFFF).unwrap();
    m.debug_set_register(VDP, 14, 0xFF).unwrap();
    assert_eq!((m.bus.vdp.regs[0], m.bus.vdp.address, m.bus.vdp.code), (0x24, 0x3FFF, 3));
    assert_eq!(m.debug_set_register(VDP, 11, 0), Err(status::READ_ONLY));
    assert_eq!(m.debug_set_register(VDP, 20, 0), Err(status::READ_ONLY));
    assert_eq!(m.debug_set_register(VDP, 25, 0), Err(status::NOT_SUPPORTED));

    m.debug_set_register(PSG, 0, 0xFFF).unwrap();
    m.debug_set_register(PSG, 3, 0xFF).unwrap();
    m.debug_set_register(PSG, 4, 0xFF).unwrap();
    assert_eq!((m.bus.sound.psg.tone[0], m.bus.sound.psg.noise, m.bus.sound.psg.volume[0]), (0x3FF, 7, 0x0F));

    m.debug_set_register(BOARD, 4, 3).unwrap();
    assert_eq!(m.bus.cart.slots[2], 3 * 0x4000);
    assert_eq!(m.debug_set_register(BOARD, 0, 0), Err(status::READ_ONLY));
    m.debug_set_register(IO, 0, 0x1_55).unwrap();
    assert_eq!(m.bus.memory_control, 0x55);

    let image = crate::programs::images::image(&crate::programs::images::OPLL);
    let mut fm = Machine::new(Media::read(&image).unwrap(), Market::Japan, Model::JapaneseSms, &image);
    fm.debug_set_register(FM, 11, 0x3FF).unwrap();
    fm.debug_set_register(FM, 29, 0xFF).unwrap();
    fm.debug_set_register(FM, 56, 0xFF).unwrap();
    let vals = fm.debug_registers(FM).unwrap();
    assert_eq!((vals[11], vals[29], vals[56]), (0x1FF, 1, 0x0F));
}

#[test]
fn debug_disassemble_ex_honours_auto_and_refuses_other_flags() {
    use emusen_native::core::Core;
    let mut m = program(CALLS, 2).machine;
    let key = |list: Vec<Instruction>| list.into_iter().map(|i| (i.address, i.bytes, i.mnemonic, i.operands)).collect::<Vec<_>>();
    let plain = key(Core::debug_disassemble(&mut m, 0, Z80BUS_ID, 0, 3).unwrap());
    let ex = key(Core::debug_disassemble_ex(&mut m, 0, Z80BUS_ID, 0, 3, disasm::AUTO).unwrap());
    assert_eq!(plain, ex);
    assert_eq!(Core::debug_disassemble_ex(&mut m, 0, Z80BUS_ID, 0, 1, disasm::M8).err(), Some(status::NOT_SUPPORTED));
    assert_eq!(Core::debug_disassemble_ex(&mut m, 1, Z80BUS_ID, 0, 1, disasm::AUTO).err(), Some(status::NOT_SUPPORTED));
}

#[test]
fn debug_reads_watch_and_side_effect_free_read_ahead_break() {
    use emusen_native::debug::range;
    let src = "
            di
            ld a,$42
            ld ($C010),a
            xor a
        rd: ld a,($C010)
            inc a
            ld ($C011),a
            halt
        ";
    let p = program(src, 2);
    let rd_pc = p.at("rd");
    let mut m = p.machine;
    m.hooks.configure(flag::READS, i32::MIN, -1);
    m.hooks.set_ranges(range::READ_WATCH, &[RAM_ID, 0x10, 0x10, Z80BUS_ID, 0xC010, 0xC010]);
    assert_eq!(m.run_frame_debug(0), 0);
    let ram_reads: Vec<_> = m.hooks.reads_log.iter().filter(|r| r.space == RAM_ID).collect();
    assert_eq!(ram_reads.len(), 1);
    assert_eq!((ram_reads[0].address, ram_reads[0].value, ram_reads[0].pc, ram_reads[0].kind), (0x10, 0x42, rd_pc, range::READ_WATCH));
    assert_eq!(m.hooks.reads_log.iter().filter(|r| r.space == Z80BUS_ID).count(), 1);

    let mut m2 = program(src, 2).machine;
    m2.hooks.configure(flag::READS, i32::MIN, -1);
    m2.hooks.set_ranges(range::READ_BREAK, &[RAM_ID, 0x10, 0x10]);
    assert_eq!(m2.run_frame_debug(0), stop::READ);
    assert_eq!((m2.cpu.regs.pc as u32, m2.cpu.regs.af >> 8), (rd_pc, 0), "stopped before load ran");
    assert_eq!(m2.hooks.reads_log.len(), 1);
    assert_eq!((m2.hooks.reads_log[0].value, m2.hooks.reads_log[0].kind), (0x42, range::READ_BREAK));
    assert_eq!(m2.run_frame_debug(RESUME), 0);
    assert_eq!(m2.bus.ram[0x11], 0x43);
}

#[test]
fn debug_trace_records_stream_and_stops_cleanly_on_ring_full() {
    use emusen_native::core::Core;
    use emusen_native::debug::trace_rec;
    let mut a = program(CALLS, 2).machine;
    let mut b = program(CALLS, 2).machine;
    b.debug.trace_cap = 32;
    b.debug_set_trace(1, trace_cfg::MEMORY | trace_cfg::REGISTERS | trace_cfg::CLEAR).unwrap();
    let mut drained = Vec::new();
    let mut ring_stops = 0u32;
    let mut why = b.run_frame_debug_with(0, &mut 0);
    while why != 0 {
        assert_eq!(why, stop::RING);
        ring_stops += 1;
        let waiting = b.debug_trace_waiting().unwrap();
        assert_eq!(waiting, 32);
        let mut chunk = vec![TraceRecord::default(); waiting];
        let n = b.debug_trace_drain(&mut chunk).unwrap();
        assert_eq!(n, waiting);
        drained.extend(chunk);
        why = b.run_frame_debug_with(RESUME, &mut 0);
    }
    let rem = b.debug_trace_waiting().unwrap();
    if rem > 0 {
        let mut chunk = vec![TraceRecord::default(); rem];
        let n = b.debug_trace_drain(&mut chunk).unwrap();
        drained.extend(&chunk[..n]);
    }
    a.advance();
    assert!(ring_stops > 10);
    assert!(drained.iter().any(|r| r.flags & trace_rec::CALL != 0));
    assert!(drained.iter().any(|r| r.flags & trace_rec::RETURN != 0));
    assert!(drained.iter().any(|r| r.flags & trace_rec::MEM_WRITE != 0));
    assert!(drained.iter().any(|r| r.flags & trace_rec::INTERRUPT != 0));
    assert!(drained.iter().all(|r| r.reg_count == 8 && r.scanline >= 0 && r.dot >= 0));
    let (sa, sb) = (sound(&mut a), sound(&mut b));
    assert_eq!((state(&b), b.frame_bytes(), sb), (state(&a), a.frame_bytes(), sa));
}

#[test]
fn debug_events_raster_and_exact_halt_without_retrigger() {
    use emusen_native::core::Core;
    use emusen_native::debug::hw_events;
    let src = "
            di
            ld sp,$DFF0
            ld a,$00
            out ($BF),a
            ld a,$40
            out ($BF),a
            ld a,$55
            out ($BE),a
            ld a,$00
            out ($BF),a
            ld a,$C0
            out ($BF),a
            ld a,$3F
            out ($BE),a
            ld a,$90
            out ($7F),a
            ld a,$01
            ld ($FFFF),a
            in a,($BF)
        lp: jr lp
        ";
    let mut m = program(src, 4).machine;
    let all = hw_event::PPU_WRITE | hw_event::PPU_READ | hw_event::VRAM_WRITE | hw_event::PALETTE_WRITE | hw_event::APU | hw_event::MAPPER;
    m.debug_set_events(all, 40, raster::NONE).unwrap();
    let mut detail = 0u64;
    assert_eq!(m.run_frame_debug_with(0, &mut detail), stop::SCANLINE);
    let rp = m.debug_raster().unwrap();
    assert_eq!((rp.scanline, rp.total_scanlines, rp.dots_per_scanline), (40, 262, 342));
    assert_eq!(detail, ((rp.scanline as u64) << 32) | (rp.dot as u64));
    assert!(!m.debug_events(hw_events::CURRENT_FRAME).unwrap().is_empty());
    assert_eq!(m.run_frame_debug_with(RESUME, &mut detail), 0, "resume does not retrigger scanline 40");
    let evs = m.debug_events(hw_events::LAST_FRAME).unwrap();
    assert!(evs.iter().any(|e| e.category == hw_event::PPU_WRITE && e.flags as u32 & hw_event_flag::LATCH_SECOND != 0));
    assert!(evs.iter().any(|e| e.category == hw_event::VRAM_WRITE && e.value == 0x55));
    assert!(evs.iter().any(|e| e.category == hw_event::PALETTE_WRITE && e.value == 0x3F));
    assert!(evs.iter().any(|e| e.category == hw_event::PPU_READ));
    assert!(evs.iter().any(|e| e.category == hw_event::APU && e.value == 0x90));
    assert!(evs.iter().any(|e| e.category == hw_event::MAPPER && e.address == 0xFFFF));

    m.debug_set_events(0, 50, 120).unwrap();
    assert_eq!(m.run_frame_debug_with(0, &mut detail), stop::SCANLINE | stop::DOT);
    let rp2 = m.debug_raster().unwrap();
    assert!(rp2.scanline == 50 && rp2.dot >= 120);
    assert_eq!(m.run_frame_debug_with(RESUME, &mut detail), 0, "non-retriggering resume");

    m.debug_set_events(0, raster::ANY, 100).unwrap();
    assert_eq!(m.run_frame_debug_with(0, &mut detail), stop::DOT);
    let l1 = m.debug_raster().unwrap().scanline;
    assert_eq!(m.run_frame_debug_with(RESUME, &mut detail), stop::DOT);
    let l2 = m.debug_raster().unwrap().scanline;
    assert_ne!(l1, l2, "ANY scanline advances to next scanline's dot");
}

#[test]
fn debug_cdl_tracks_code_data_ppu_and_write_modes() {
    use emusen_native::core::Core;
    let src = "
            di
            ld sp,$DFF0
            ld a,$04
            out ($BF),a
            ld a,$80
            out ($BF),a
            ld a,$40
            out ($BF),a
            ld a,$81
            out ($BF),a
            ld a,$0E
            out ($BF),a
            ld a,$82
            out ($BF),a
            ld a,$7E
            out ($BF),a
            ld a,$85
            out ($BF),a
            ld a,$00
            out ($BF),a
            ld a,$40
            out ($BF),a
            ld a,$AA
            out ($BE),a
            ld a,$00
            out ($BF),a
            ld a,$C0
            out ($BF),a
            ld a,$3F
            out ($BE),a
        go: call sub
            jr go
        sub: ld a,($C000)
            inc a
            ld ($C000),a
            ret
        ";
    let p = program(src, 2);
    let (go, sub) = (p.at("go") as usize, p.at("sub") as usize);
    let mut m = p.machine;
    for sp in [Z80BUS_ID, RAM_ID, VRAM_ID, CRAM_ID, ROM_ID] {
        m.debug_set_cdl(sp, cdl_cfg::ARM | cdl_cfg::CLEAR).unwrap();
    }
    assert_eq!(m.run_frame_debug(0), 0);
    let rom_cdl = m.debug_cdl_read(ROM_ID).unwrap();
    assert!(rom_cdl[go] & cdl::EXEC_OPCODE as u8 != 0);
    assert!(rom_cdl[go + 1] & cdl::EXEC_OPERAND as u8 != 0);
    assert!(rom_cdl[go] & cdl::JUMP_TARGET as u8 != 0);
    assert!(rom_cdl[sub] & cdl::SUB_ENTRY as u8 != 0);
    let ram_cdl = m.debug_cdl_read(RAM_ID).unwrap();
    assert_eq!(ram_cdl[0] & (cdl::DATA_READ | cdl::DATA_WRITE) as u8, (cdl::DATA_READ | cdl::DATA_WRITE) as u8);
    let vram_cdl = m.debug_cdl_read(VRAM_ID).unwrap();
    assert!(vram_cdl[0] & cdl::DATA_WRITE as u8 != 0);
    assert!(vram_cdl[0] & cdl::DRAWN_PPU as u8 != 0);
    let cram_cdl = m.debug_cdl_read(CRAM_ID).unwrap();
    assert!(cram_cdl[0] & cdl::DATA_WRITE as u8 != 0);
    assert!(cram_cdl[0] & cdl::DRAWN_PPU as u8 != 0);

    assert_eq!(m.debug_cdl_write(RAM_ID, 4, &[0x05], cdl_write::SET).unwrap(), 1);
    assert_eq!(m.debug_cdl_write(RAM_ID, 4, &[0x10], cdl_write::OR).unwrap(), 1);
    assert_eq!(m.debug_cdl_read(RAM_ID).unwrap()[4], 0x15);
    m.debug_set_cdl(RAM_ID, 0).unwrap();
    assert_eq!(m.debug_cdl_read(RAM_ID).unwrap()[4], 0x15, "disarm preserves bitmap");
}

#[test]
fn phases_audio_peek_mutes_and_debug_config_survive_state_load() {
    use emusen_native::core::Core;
    let image = crate::programs::images::image(&crate::programs::images::VOICES);
    let media = Media::read(&image).unwrap();
    let mut a = Machine::new(media.clone(), Market::Americas, Model::Sms2, &image);
    let mut b = Machine::new(media, Market::Americas, Model::Sms2, &image);
    b.debug_set_trace(1, trace_cfg::MEMORY | trace_cfg::REGISTERS).unwrap();
    b.debug_set_events(hw_event::PPU_WRITE | hw_event::APU, raster::NONE, raster::NONE).unwrap();
    b.debug_set_cdl(ROM_ID, cdl_cfg::ARM).unwrap();
    b.hooks.configure(flag::CALLS | flag::WRITES | flag::READS | flag::PROFILING | 1 << flag::COVERAGE, i32::MIN, -1);
    for _ in 0..3 {
        a.advance();
        while b.run_frame_debug(RESUME) != 0 {
            let n = b.debug_trace_waiting().unwrap();
            let mut tmp = vec![TraceRecord::default(); n];
            b.debug_trace_drain(&mut tmp).unwrap();
        }
        let n = b.debug_trace_waiting().unwrap();
        let mut tmp = vec![TraceRecord::default(); n];
        b.debug_trace_drain(&mut tmp).unwrap();
        let mut peeked = vec![0i16; a.audio_buffered()];
        let pn = a.peek_audio(&mut peeked);
        assert_eq!(pn, peeked.len());
        let drained_a = sound(&mut a);
        let drained_b = sound(&mut b);
        assert_eq!(peeked, drained_a);
        assert_eq!((state(&b), b.frame_bytes(), drained_b), (state(&a), a.frame_bytes(), drained_a));
    }
    assert_eq!(a.phases().len(), 3);
    assert!(a.phases().iter().all(|&ns| ns >= 0));

    let saved = state(&b);
    b.set_mutes(0x0F).unwrap();
    b.load_state(&saved).unwrap();
    assert_eq!((b.debug.trace_mask, b.debug.event_categories, b.debug.cdl_armed[ROM_ID as usize], b.bus.sound.mutes), (1, hw_event::PPU_WRITE | hw_event::APU, true, 0x0F));
    for i in 0..20 {
        a.advance();
        b.advance();
        let _ = sound(&mut a);
        let s = sound(&mut b);
        if i > 0 {
            assert!(s.iter().all(|&x| x == 0), "all PSG channels muted on frame {i}");
        }
    }
    assert_eq!(state(&b), state(&a), "muting preserves bit-exact save state");
    b.debug_set_events(0, 999, 0).unwrap();
    assert_eq!(b.run_frame_debug(0), 0, "out-of-range scanline never halts");
    b.debug_set_events(0, 10, 999).unwrap();
    assert_eq!(b.run_frame_debug(0), 0, "out-of-range dot never halts");
    assert_eq!(b.debug_set_trace(1 << 2, 0), Err(status::NOT_SUPPORTED));
    assert_eq!(b.debug_set_events(0, raster::ANY, raster::NONE), Err(status::NOT_SUPPORTED));
    assert_eq!(b.debug_set_cdl(99, cdl_cfg::ARM), Err(status::NO_SUCH_SPACE));
    assert_eq!(b.debug_cdl_write(RAM_ID, 0, &[1], 2), Err(status::NOT_SUPPORTED));
}

#[test]
fn reports_loads_vdp_io_raster_halt_and_sega_bank_shift_remap() {
    use emusen_native::core::Core;
    // Space reports_loads metadata covers Z80BUS, ROM, RAM, CARTRAM, BIOS and excludes VRAM/CRAM.
    let p = program("di\nloop: in a,($7E)\n in a,($BF)\n jp loop\n", 2);
    let mut m = p.machine;
    let info = m.machine_info();
    for sp in &info.spaces {
        let expect = matches!(sp.id, Z80BUS_ID | ROM_ID | RAM_ID | CARTRAM_ID) || sp.name == "BIOS";
        assert_eq!(sp.reports_loads, expect, "space {} reports_loads", sp.name);
    }
    // Scanline halt still triggers when stepped Z80 instructions perform VDP port I/O catching up VDP.
    m.debug_set_events(0, 12, raster::NONE).unwrap();
    let mut detail = 0u64;
    let why = m.run_frame_debug_with(0, &mut detail);
    assert_eq!(why, stop::SCANLINE);
    assert_eq!((detail >> 32) as i32, 12);
    assert_eq!(crossed_raster(262, (10, 100), (14, 20), 12, raster::NONE), stop::SCANLINE);

    // Sega $FFFC bank-shift via BOARD Control register immediately remaps slots with shift applied.
    let mut big = vec![0u8; 32 * 0x4000];
    for bank in 0..32usize {
        big[bank * 0x4000 + 0x10] = bank as u8;
    }
    let media = Media::read(&big).unwrap();
    let mut s = Machine::new(media, Market::Americas, Model::Sms2, &big);
    assert_eq!(s.bus.peek(0x4010), 1);
    set_register(&mut s, BOARD, 1, 1).unwrap();
    assert_eq!(s.bus.peek(0x4010), 0x19, "shift +$18 applied to slot 1");
    set_register(&mut s, BOARD, 3, 2).unwrap();
    assert_eq!(s.bus.peek(0x4010), 0x1A, "Bank1 write preserves active shift");
}
