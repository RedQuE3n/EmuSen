//! Two-face (`Cycle` + `Byte`) scheduler, C9/C15 parity, RSP poll-skip, and cross-face state tests.

use std::sync::Arc;

use emusen_native::core::{self as v1, Core as V1Core, Create, Settings};
use emusen_native::ffi::StateMachine;

use super::blocks::{PROGRAM_AT, Rng, random_machine};
use super::support::build_rom;
use crate::cpu::blocks::Tier;
use crate::cpu::cop0::STATUS;
use crate::cpu::hooks::stop;
use crate::face::{ExecutionFace, round_end, rsp_ticks_2_3};
use crate::ffi::Core;
use crate::ffi::v1::{EXECUTION_FACE, schema};
use crate::machine::{Machine, STATE_VERSION};
use crate::memory::bus::RDRAM_SIZE;
use crate::rom::RomImage;

const IMEM: u32 = 0x0400_1000;
const DMEM: u32 = 0x0400_0000;

fn put_rdram(m: &mut Machine, at: u32, word: u32) {
    m.bus.rdram[at as usize..at as usize + 4].copy_from_slice(&word.to_be_bytes());
    m.bus.bump_page_gen(at);
}

#[test]
fn round_end_and_telescoping_2_3_clock_laws_hold() {
    assert_eq!(round_end(0), 64);
    assert_eq!(round_end(1), 64);
    assert_eq!(round_end(63), 64);
    assert_eq!(round_end(64), 128);
    assert_eq!(round_end(127), 128);
    assert_eq!(round_end(128), 192);

    assert_eq!(rsp_ticks_2_3(0, 3), 2);
    assert_eq!(rsp_ticks_2_3(0, 64), 42);
    assert_eq!(rsp_ticks_2_3(0, 1_562_500), 1_041_666);

    let mut r = Rng::new(0xFA1E_0001);
    for _ in 0..2000 {
        let a = r.range(0, 1_000_000);
        let b = a + r.range(0, 10_000);
        let c = b + r.range(0, 10_000);
        assert_eq!(rsp_ticks_2_3(a, b) + rsp_ticks_2_3(b, c), rsp_ticks_2_3(a, c));
    }
}

/// Builds a deterministic machine exercising CPU loops, RSP DMEM/MFC0 polling, BREAK IRQ, VI, and idle loops.
fn interactive_cpu_rsp_machine() -> Machine {
    let mut m = Machine::boot(Arc::new(RomImage::from_image(&build_rom()).unwrap()), false);
    // Configure VI so frames end cleanly in ~40k cycles instead of 1.56M cycles.
    m.bus.write32(0x0440_0000, 0x0000_0002);
    m.bus.write32(0x0440_0004, 0x0010_0000);
    m.bus.write32(0x0440_0008, 320);
    m.bus.write32(0x0440_000C, 0x0000_0020);
    m.bus.write32(0x0440_0018, 0x0000_0010);
    m.bus.write32(0x0440_001C, 0x0000_0100);
    // Enable MI SP interrupt mask and CPU IE + IM2.
    m.bus.write32(0x0430_000C, 0x0000_0002);
    m.cpu.cop0[STATUS] = 0x3400_0401;
    m.cpu.cop0_written(&m.bus);

    // Exception handler at 0x8000_0180: clear MI_INTR_SP via SP_STATUS, set r26 += 1, ERET.
    let handler: [u32; 8] = [
        0x3C1B_A404, // lui k1, 0xA404
        0x241A_0008, // addiu k0, r0, 8 (clear SP intr)
        0xAF7A_0010, // sw k0, 0x10(k1)
        0x2529_0001, // addiu t1, t1, 1 (irq counter)
        0x401A_7000, // mfc0 k0, EPC
        0x4200_0018, // eret
        0x0000_0000, // nop
        0x0000_0000, // nop
    ];
    for (i, &w) in handler.iter().enumerate() {
        put_rdram(&mut m, 0x180 + i as u32 * 4, w);
    }

    // RSP program: poll DMEM[0], then poll SP_STATUS SIG0 via MFC0, then write DMEM[4] and BREAK.
    let rsp_code: [u32; 12] = [
        0x8C01_0000, // 0x000: lw r1, 0(r0)
        0x3021_0001, // 0x004: andi r1, r1, 1
        0x1020_FFFD, // 0x008: beq r1, r0, 0x000
        0x0000_0000, // 0x00C: nop
        0x4002_2000, // 0x010: mfc0 r2, SP_STATUS
        0x3042_0080, // 0x014: andi r2, r2, 0x80 (SIG0)
        0x1040_FFFD, // 0x018: beq r2, r0, 0x010
        0x0000_0000, // 0x01C: nop
        0x2463_0007, // 0x020: addiu r3, r3, 7
        0xAC03_0004, // 0x024: sw r3, 4(r0)
        0x0000_000D, // 0x028: break
        0x0000_0000, // 0x02C: nop
    ];
    for (i, &w) in rsp_code.iter().enumerate() {
        m.bus.write32(IMEM + i as u32 * 4, w);
    }
    m.bus.write32(DMEM, 0);
    m.bus.write32(DMEM + 4, 0);
    // Start RSP at PC=0 with INT_ON_BREAK set and SIG0 cleared.
    m.bus.write32(0x0408_0000, 0);
    m.bus.write32(0x0404_0010, 0x0000_0301); // clear halt (0x01) + set int_on_break (0x100) + clear sig0 (0x200)

    // CPU program: spin, release DMEM[0], spin, set SIG0, poll SP_STATUS until halted, then idle-loop.
    let cpu_code: [u32; 34] = [
        0x3C10_A400, // 00: lui s0, 0xA400 (DMEM)
        0x3C11_A404, // 04: lui s1, 0xA404 (SP_REGS)
        0x3C12_A430, // 08: lui s2, 0xA430 (MI_REGS)
        0x2408_00C8, // 0C: addiu t0, r0, 200
        // loop1:
        0x2508_FFFF, // 10: addiu t0, t0, -1
        0x1500_FFFE, // 14: bne t0, r0, loop1
        0x0000_0000, // 18: nop
        0x8E2A_0010, // 1C: lw t2, 0x10(s1) (SP_STATUS read)
        0x8E4B_0008, // 20: lw t3, 0x08(s2) (MI_INTR read)
        0x240C_0001, // 24: addiu t4, r0, 1
        0xAE0C_0000, // 28: sw t4, 0(s0) (write DMEM[0]=1 -> unlatch)
        0x2408_00C8, // 2C: addiu t0, r0, 200
        // loop2:
        0x2508_FFFF, // 30: addiu t0, t0, -1
        0x1500_FFFE, // 34: bne t0, r0, loop2
        0x0000_0000, // 38: nop
        0x240C_0400, // 3C: addiu t4, r0, 0x400 (SET_SIG0)
        0xAE2C_0010, // 40: sw t4, 0x10(s1) (write SP_STATUS -> unlatch)
        // wait_halt:
        0x8E2D_0010, // 44: lw t5, 0x10(s1) (poll SP_STATUS until halted)
        0x31AD_0001, // 48: andi t5, t5, 1
        0x11A0_FFFD, // 4C: beq t5, r0, wait_halt
        0x0000_0000, // 50: nop
        0x8E0E_0004, // 54: lw t6, 4(s0) (read DMEM[4] = 7)
        // Re-arm RSP in DMEM poll loop so idle loop also runs with active latched RSP.
        0xAE00_0000, // 58: sw r0, 0(s0) (DMEM[0] = 0)
        0x3C13_A408, // 5C: lui s3, 0xA408 (SP_PC)
        0xAE60_0000, // 60: sw r0, 0(s3) (SP_PC = 0)
        0x240C_0205, // 64: addiu t4, r0, 0x205 (clear halt, clear broke, clear sig0)
        0xAE2C_0010, // 68: sw t4, 0x10(s1)
        0x2408_0064, // 6C: addiu t0, r0, 100
        // loop3:
        0x2508_FFFF, // 70: addiu t0, t0, -1
        0x1500_FFFE, // 74: bne t0, r0, loop3
        0x0000_0000, // 78: nop
        // idle:
        0x1000_FFFF, // 7C: beq r0, r0, idle
        0x0000_0000, // 80: nop
        0x0000_0000, // 84: nop
    ];
    for (i, &w) in cpu_code.iter().enumerate() {
        put_rdram(&mut m, PROGRAM_AT + i as u32 * 4, w);
    }
    m.cpu.pc = 0xFFFF_FFFF_8000_0000 | PROGRAM_AT as u64;
    m.cpu.next_pc = m.cpu.pc + 4;
    m.set_face(ExecutionFace::Byte);
    m
}

#[test]
fn byte_face_c9_and_c15_parity_across_all_exact_modes() {
    let base_machine = interactive_cpu_rsp_machine();

    // Reference: plain interpreter, IdleSkip=false, RspWhole=false.
    let mut reference = base_machine.clone();
    reference.set_recompiler(false);
    reference.options.idle_skip = false;
    reference.options.rsp_whole = false;
    for _ in 0..3 {
        reference.run_frame();
    }
    reference.settle();
    assert_eq!(reference.cpu.gpr[14], 7, "RSP must have completed task and written DMEM[4]=7");
    assert_eq!(reference.cpu.gpr[9], 1, "SP BREAK interrupt must have fired once");
    assert!(!*reference.bus.sp_byte_mode && !*reference.bus.sp_deferred);
    let want = reference.save_state_vec(false).unwrap();

    // Every Effect::Exact setting combination under Byte face must match bit-for-bit.
    let configs: &[(&str, bool, Tier, bool, bool, bool)] = &[
        ("interp idle=true whole=false", false, Tier::Decoded, true, false, false),
        ("interp idle=true whole=true", false, Tier::Decoded, true, true, false),
        ("tier1 idle=false", true, Tier::Decoded, false, true, false),
        ("tier1 idle=true", true, Tier::Decoded, true, true, false),
        ("tier2 idle=false", true, Tier::Compiled, false, true, false),
        ("tier2 idle=true whole=false", true, Tier::Compiled, true, false, false),
        ("tier2 idle=true whole=true", true, Tier::Compiled, true, true, false),
        ("tier3 idle=false", true, Tier::Cached, false, true, false),
        ("tier3 idle=true", true, Tier::Cached, true, true, false),
        ("tier2 verify=true", true, Tier::Compiled, true, true, true),
        ("tier3 verify=true", true, Tier::Cached, true, true, true),
    ];

    for &(label, recomp, tier, idle, whole, verify) in configs {
        let mut m = base_machine.clone();
        m.set_recompiler(recomp);
        m.blocks.configure(tier, verify);
        m.blocks.threshold = 2;
        m.blocks.synchronous = true;
        m.options.idle_skip = idle;
        m.options.rsp_whole = whole;
        for _ in 0..3 {
            m.run_frame();
        }
        m.settle();
        let got = m.save_state_vec(false).unwrap();
        assert_eq!(got, want, "Byte C9 mismatch for {label}");
        assert!(!*m.bus.sp_byte_mode && !*m.bus.sp_deferred, "{label}: guard not cleared");
    }

    // C15: run_frame_debug with armed hooks (calls, writes, coverage, profiling) must match bit-for-bit.
    let mut debug = base_machine.clone();
    debug.cpu.hooks.configure(true, true, false, false, true, true);
    for _ in 0..3 {
        let mut continuing = false;
        loop {
            let why = debug.run_frame_debug(false, continuing);
            debug.cpu.hooks.calls_log.clear();
            debug.cpu.hooks.writes_log.clear();
            if why == stop::FRAME {
                break;
            }
            assert_eq!(why, stop::RING, "unexpected stop reason {why:#x}");
            continuing = true;
        }
    }
    debug.settle();
    assert_eq!(debug.save_state_vec(false).unwrap(), want, "Byte C15 run_frame_debug mismatch");
    assert!(!*debug.bus.sp_byte_mode && !*debug.bus.sp_deferred);
}

#[test]
fn byte_face_random_programs_with_active_rsp_match_across_tiers_and_verify() {
    for seed in 1..=12u64 {
        let mut m = random_machine(seed);
        // Install a short active RSP program that runs alongside random CPU instructions.
        m.bus.write32(IMEM + 0x00, 0x2421_0001); // addiu r1, r1, 1
        m.bus.write32(IMEM + 0x04, 0x3022_0007); // andi r2, r1, 7
        m.bus.write32(IMEM + 0x08, 0x1440_FFFD); // bne r2, r0, 0x000
        m.bus.write32(IMEM + 0x0C, 0x0000_0000); // nop
        m.bus.write32(IMEM + 0x10, 0x8C03_0000); // lw r3, 0(r0)
        m.bus.write32(IMEM + 0x14, 0x1060_FFFE); // beq r3, r0, 0x010 (DMEM poll loop!)
        m.bus.write32(IMEM + 0x18, 0x0000_0000); // nop
        m.bus.write32(DMEM, 0);
        m.bus.sp.processor.start(0);
        m.set_face(ExecutionFace::Byte);

        let mut reference = m.clone();
        reference.set_recompiler(false);
        reference.run_steps(4000);
        reference.settle();
        let want = reference.save_state_vec(false).unwrap();

        for tier in [Tier::Decoded, Tier::Compiled, Tier::Cached] {
            let mut subject = m.clone();
            subject.set_recompiler(true);
            subject.blocks.configure(tier, true);
            subject.blocks.threshold = 2;
            subject.blocks.synchronous = true;
            subject.run_steps(4000);
            subject.settle();
            assert_eq!(subject.save_state_vec(false).unwrap(), want, "seed {seed} {tier:?} Byte verify mismatch");
        }
    }
}

#[test]
fn rsp_poll_skip_is_bit_exact_and_unlatches_on_every_mmio_write() {
    // 1. DMEM poll loop (4 insns) and MFC0 SP_STATUS poll loop (4 insns) and counter loop (non-fixed-point).
    let programs: &[(&str, &[u32], bool)] = &[
        ("dmem_poll", &[0x8C01_0000, 0x3021_0001, 0x1020_FFFD, 0x0000_0000], true),
        ("mfc0_poll", &[0x4001_2000, 0x3021_0080, 0x1020_FFFD, 0x0000_0000], true),
        ("counter_non_fixed", &[0x2421_0001, 0x1000_FFFE, 0x0000_0000], false),
    ];

    for &(name, words, should_latch) in programs {
        let mut skipped = Machine::new(RDRAM_SIZE).unwrap();
        let mut exact = Machine::new(RDRAM_SIZE).unwrap();
        exact.set_rsp_blocks(false);
        for m in [&mut skipped, &mut exact] {
            for (i, &w) in words.iter().enumerate() {
                m.bus.write32(IMEM + i as u32 * 4, w);
            }
            m.bus.write32(DMEM, 0);
            m.bus.sp.processor.start(0);
            *m.bus.sp_byte_mode = true;
            *m.bus.sp_deferred = true;
        }
        // Flush across several non-aligned cycle deltas so tail remainder logic is exercised.
        for delta in [64i64, 64, 17, 193, 64, 1001, 5] {
            skipped.bus.cycles += delta;
            exact.bus.cycles += delta;
            skipped.bus.sp_flush_byte();
            exact.bus.sp_flush_byte();
            assert_eq!(skipped.bus.sp.processor, exact.bus.sp.processor, "{name} diverged after +{delta}");
        }
        assert_eq!(*skipped.bus.sp.poll_latched, should_latch, "{name} latch expectation");

        if should_latch {
            // Every MMIO write path must clear poll_latched immediately.
            for (what, addr, val) in [
                ("DMEM", DMEM, 0u32),
                ("IMEM", IMEM + 0x100, 0u32),
                ("SP_STATUS", 0x0404_0010, 0u32),
                ("SP_PC", 0x0408_0000, 0u32),
                ("DP_CMD", 0x0410_000C, 0u32),
            ] {
                *skipped.bus.sp.poll_latched = true;
                skipped.bus.write32(addr, val);
                assert!(!*skipped.bus.sp.poll_latched, "{name}: {what} write must clear poll_latched");
            }
            *skipped.bus.sp.poll_latched = true;
            let _ = skipped.bus.read32(0x0404_001C); // SP_SEMAPHORE mutating read
            assert!(!*skipped.bus.sp.poll_latched, "{name}: SP_SEMAPHORE read must clear poll_latched");
        }
    }
}

#[test]
fn cross_face_save_load_and_v1_setting_switch_work_cleanly() {
    let rom = build_rom();
    let settings = v1::exports::resolve(&schema(), b"ThreadedRdp=false\nDeferredPresentation=false\nexecution_face=cycle\n", true, true).unwrap();
    let request = Create { image: &rom, settings, files: Vec::new(), pixel_formats: 1, host_abi_version: 0x1_0009, shared_removable: false, shared_console: false, device: None };
    let mut core = <Core as V1Core>::create(&request).unwrap();
    assert_eq!(core.machine.options.face, ExecutionFace::Cycle);

    core.advance();
    core.machine.settle();
    let cycle_state = core.machine.save_state_vec(false).unwrap();
    assert_eq!(i32::from_le_bytes(cycle_state[4..8].try_into().unwrap()), STATE_VERSION);

    // Switch live to Byte via Core ABI v1 set_settings and load the Cycle state.
    let byte_settings = Settings::parse(format!("{EXECUTION_FACE}=byte\n").as_bytes()).unwrap();
    <Core as V1Core>::set_settings(&mut core, &byte_settings).unwrap();
    assert_eq!(core.machine.options.face, ExecutionFace::Byte);
    core.load_state(&cycle_state).unwrap();
    assert_eq!(core.machine.options.face, ExecutionFace::Byte);
    core.advance();
    core.machine.settle();
    let byte_state = core.machine.save_state_vec(false).unwrap();
    assert_eq!(i32::from_le_bytes(byte_state[4..8].try_into().unwrap()), STATE_VERSION);

    // Switch back to Cycle and load the Byte state.
    let cycle_settings = Settings::parse(format!("{EXECUTION_FACE}=cycle\n").as_bytes()).unwrap();
    <Core as V1Core>::set_settings(&mut core, &cycle_settings).unwrap();
    assert_eq!(core.machine.options.face, ExecutionFace::Cycle);
    core.load_state(&byte_state).unwrap();
    assert_eq!(*core.machine.bus.sp_synced_cycle, core.machine.bus.cycles);
    assert!(!*core.machine.bus.sp_deferred && !*core.machine.bus.sp_byte_mode);
    core.advance();
}
