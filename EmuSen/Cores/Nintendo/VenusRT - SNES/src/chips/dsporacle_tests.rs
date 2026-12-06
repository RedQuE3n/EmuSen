use super::*;

fn chip(stem: &str) -> Option<Lle> {
    let image = firmware(stem)?;
    Some(idle_chip(stem, &image, &mut Host::steady(), 0).expect("the chip reaches idle"))
}

fn words(seed: u64, n: usize) -> Vec<u16> {
    let mut p = Pcg::new(seed);
    (0..n).map(|_| p.word()).collect()
}

fn mail_words(seed: u64) -> Vec<(usize, u16)> {
    let mut p = Pcg::new(seed);
    (0..0x80).map(|w| (w, p.word())).filter(|&(w, _)| w != 0x10).collect()
}

fn bounded() -> Host {
    Host { cap: 400_000, max_steps: 1100, ..Host::steady() }
}

// The driver alone, on a synthetic program: idle writes 80h, reads the command and one input, writes the input back.
#[test]
fn the_driver_follows_a_synthetic_programs_handshake() {
    let ld = |id: u32, dst: u32| 0xC0_0000 | id << 6 | dst;
    let mov = |src: u32, dst: u32| src << 4 | dst;
    let jrqm = |to: u32| 0x80_0000 | 0x0BE << 13 | to << 2;
    let jmp = |to: u32| 0x80_0000 | 0x100 << 13 | to << 2;
    let program = [ld(0x0400, 7), ld(0x80, 6), jrqm(2), mov(8, 1), ld(0, 7), jrqm(5), mov(9, 2), mov(2, 6), jrqm(8), jmp(0)];
    let mut image = vec![0u8; 8192];
    for (i, op) in program.iter().enumerate() {
        image[i * 3..i * 3 + 3].copy_from_slice(&op.to_le_bytes()[..3]);
    }
    let mut idle = Lle::new(&image).unwrap();
    let mut host = Host::steady();
    assert!(power_on(&mut idle, &host).is_some());
    let t = transact(&mut idle.clone(), &mut host, 0x2A, &[0xBEEF]);
    assert_eq!(t.shape(), "io.", "{t:?}");
    assert_eq!(t.outputs(), [0xBEEF]);
    assert!(matches!(t.end, End::Idle { value: 0x80, .. }));
    assert_eq!(t.steps[1].bytes, 2);
    let again = transact(&mut idle.clone(), &mut Host::jittered(7), 0x2A, &[0xBEEF]);
    assert_eq!(again.without_timing(), t.without_timing());
}

// The replacement's frame against the low-level path: the ROM version's values and transfers are fullsnes's and
// agree; the timing is not yet modelled (step 3).
#[test]
fn the_replacements_rom_version_agrees_with_the_image() {
    for (stem, program) in [("dsp1", super::super::dsphle::Program::Dsp1), ("dsp1b", super::super::dsphle::Program::Dsp1b)] {
        let Some(lle) = chip(stem) else { return };
        let mut hle = Hle::new(program);
        power_on(&mut hle, &Host::steady()).expect("the replacement reaches idle");
        let (x, y) = (transact(&mut lle.clone(), &mut Host::steady(), 0x2F, &[]), transact(&mut hle.clone(), &mut Host::steady(), 0x2F, &[]));
        let d = compare(&x, &y);
        assert!(!d.shape && !d.values, "{stem}: {d:?}\n{x:?}\n{y:?}");
        let (x, y) = (transact(&mut lle.clone(), &mut Host::steady(), 0x41, &[0x2F]), transact(&mut hle.clone(), &mut Host::steady(), 0x41, &[0x2F]));
        assert!(x.end == End::Ignored && y.end == End::Ignored, "{stem}");
    }
}

// VenusRT_Native.md §39: the replacement's arithmetic commands against both images, values, transfers, SR and
// latency, under a steady S-CPU and a jittered one, over the edge values and seeded inputs.
#[test]
fn the_replacements_arithmetic_agrees_with_the_image() {
    use super::super::dsphle::Program;
    let edges: Vec<u16> = (0..16).flat_map(|b| [1u16 << b, (1u16 << b).wrapping_sub(1), (1u16 << b).wrapping_neg()]).chain([0, 0x7FFF, 0x8000, 0xFFFF]).collect();
    for (stem, program) in [("dsp1", Program::Dsp1), ("dsp1b", Program::Dsp1b)] {
        let Some(mut lle) = chip(stem) else { return };
        let mut hle = Hle::new(program);
        power_on(&mut hle, &Host::steady()).unwrap();
        for command in [0x00, 0x20, 0x08, 0x18, 0x38, 0x0F, 0x2F] {
            let mut p = Pcg::new(0x39 + command as u64);
            for k in 0..edges.len() * edges.len() + 2048 {
                let set: Vec<u16> = if k < edges.len() * edges.len() {
                    vec![edges[k % edges.len()], edges[k / edges.len()], edges[(k * 7) % edges.len()], edges[(k * 13) % edges.len()]]
                } else {
                    (0..4).map(|_| p.word()).collect()
                };
                let mut host = if k % 2 == 0 { Host::steady() } else { Host::jittered(k as u64) };
                let x = transact(&mut lle, &mut host.clone(), command, &set);
                let y = transact(&mut hle, &mut host, command, &set);
                assert!(!compare(&x, &y).any(), "{stem} {command:02X} case {k}: {:?}", compare(&x, &y));
            }
        }
    }
}

// VenusRT_Native.md §40.4: the approximate Triangle, Rotate and Polar stay within the bounds recorded, against both
// images, on angles across the turn and coordinates under 2^11.
#[test]
fn the_replacements_rotations_stay_within_their_bounds() {
    use super::super::dsphle::Program;
    for (stem, program) in [("dsp1", Program::Dsp1), ("dsp1b", Program::Dsp1b)] {
        let Some(mut lle) = chip(stem) else { return };
        let mut hle = Hle::new(program);
        power_on(&mut hle, &Host::steady()).unwrap();
        let mut p = Pcg::new(0x40);
        for (command, bound) in [(0x04u8, 12), (0x0C, 12), (0x1C, 8)] {
            for k in 0..2048u32 {
                let angle = (k * 37) as u16;
                let small = |p: &mut Pcg| (p.word() as i16 >> 5) as u16;
                let set = match command {
                    0x04 => vec![angle, [0x7FFF, 0x4000, 1, 0x1234][k as usize % 4]],
                    0x0C => vec![angle, small(&mut p), small(&mut p)],
                    _ => vec![angle, p.word(), p.word(), small(&mut p), small(&mut p), small(&mut p)],
                };
                let (x, y) = (transact(&mut lle, &mut Host::steady(), command, &set), transact(&mut hle, &mut Host::steady(), command, &set));
                let e = x.outputs().iter().zip(y.outputs()).map(|(&a, b)| (a as i16 as i32 - b as i16 as i32).abs()).max().unwrap();
                assert!(e <= bound, "{stem} {command:02X} case {k}: off by {e}");
            }
        }
    }
}

// VenusRT_Native.md §42: the DSP-2's replacement against the image, values, transfers, SR and latency, under a
// steady S-CPU and a jittered one, each command after a colour; 0Dh's timing is an estimate, so only its values.
#[test]
fn the_dsp2_replacement_agrees_with_the_image() {
    use super::super::dsphle::Program;
    let Some(mut lle) = chip("dsp2") else { return };
    let mut hle = Hle::new(Program::Dsp2);
    power_on(&mut hle, &Host::steady()).unwrap();
    let mut p = Pcg::new(0x42);
    for command in [0x00u8, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0F, 0x2E, 0x3E, 0x15, 0xF9, 0x0D, 0x0E] {
        if command == 0x0D {
            // Its row buffer shares RAM other commands use, unmodelled (§42); the memory test, last, rewrites it all.
            lle = chip("dsp2").unwrap();
            hle = Hle::new(Program::Dsp2);
            power_on(&mut hle, &Host::steady()).unwrap();
        }
        for k in 0..256u32 {
            let mut set: Vec<u16> = (0..300).map(|_| p.word() & 0xFF).collect();
            match command & 0x0F {
                0x02 | 0x06 => set[0] = 1 + set[0] % 255,
                0x05 => set[0] = 1 + set[0] % 80,
                0x0D => (set[0], set[1]) = (3 + set[0] % 206, 1 + set[1] % 208),
                _ => {}
            }
            let colour = [p.word() & 0xFF];
            transact(&mut lle, &mut Host::steady(), 0x03, &colour);
            transact(&mut hle, &mut Host::steady(), 0x03, &colour);
            let mut host = if k % 2 == 0 { Host::steady() } else { Host::jittered(k as u64) };
            let x = transact(&mut lle, &mut host.clone(), command, &set);
            let y = transact(&mut hle, &mut host, command, &set);
            let d = compare(&x, &y);
            let d = if command == 0x0D { Difference { latency: false, status: false, ..d } } else { d };
            assert!(!d.any(), "{command:02X} case {k}: {d:?}");
        }
    }
}

// VenusRT_Native.md §43: the ST010's replacement against the image through the mailbox, the whole RAM and the
// cycles to the busy bit's clearing, from a seeded phase; 07h and 08h, whose sine is a named loss, within one, and
// 07h's arrays, whose perspective is not modelled (§48.2), within 640.
#[test]
fn the_st010_replacement_agrees_with_the_image() {
    use super::super::dsphle::Program;
    let Some(mut lle) = chip("st010") else { return };
    let mut hle = Hle::new(Program::St010);
    st_ready(&mut hle, &mut Host::steady()).unwrap();
    let mut p = Pcg::new(0x5710);
    for command in [0x00u8, 0x02, 0x03, 0x04, 0x06, 0x0A, 0x1E, 0xF4, 0x07, 0x08] {
        for _ in 0..256 {
            let mut set: Vec<(usize, u16)> = (0..3).map(|w| (w, if p.next() % 2 == 0 { p.word() } else { p.word() & 0xFF })).collect();
            set.push((0x12, (p.next() % 18) as u16));
            set.extend((0..16).map(|k| (0x20 + k, p.word() & 0x0F)));
            set.extend((0..16).map(|k| (0x40 + k, p.word())));
            for _ in 0..p.next() % 9 {
                lle.tick();
                hle.tick();
            }
            let (x, y) = (mailbox(&mut lle, &mut Host::steady(), command, &set), mailbox(&mut hle, &mut Host::steady(), command, &set));
            assert_eq!(x.latency, y.latency, "{command:02X} {set:04X?}");
            for w in 0..x.ram.len() {
                let e = (x.ram[w] as i16 as i32 - y.ram[w] as i16 as i32).abs();
                assert!(e == 0 || matches!(command, 0x07 | 0x08) && e <= 1, "{command:02X} word {w:03X} {set:04X?}");
            }
            // The approximate commands' results are not carried into the next case.
            for w in 0..x.ram.len() {
                hle.dsp.ram[w] = x.ram[w];
            }
        }
    }
}

// VenusRT_Native.md §54: 01h and 05h agree in value and time, but where the bearing falls on one of the two angle
// entries the formula does not reproduce; -32768 never completes on either engine.
#[test]
fn the_st010_driver_and_angle_agree_with_the_image() {
    use super::super::dsphle::Program;
    let Some(idle) = chip("st010") else { return };
    let fresh = || {
        let mut h = Hle::new(Program::St010);
        st_ready(&mut h, &mut Host::steady()).unwrap();
        h
    };
    let host = || Host { cap: 100_000, ..Host::steady() };
    let (mut lle, mut hle) = (idle.clone(), fresh());
    let mut p = Pcg::new(0x5754);
    let (mut cases, mut angle) = (0, 0);
    for command in [0x05u8, 0x01, 0x0D] {
        for k in 0..768 {
            let word = |p: &mut Pcg| match p.next() % 3 {
                0 => p.word() & 0xFF,
                1 => (p.word() & 0xFF).wrapping_neg(),
                _ => p.word(),
            };
            let mut set: Vec<(usize, u16)> = if command == 0x01 {
                (0..2).map(|w| (w, word(&mut p))).collect()
            } else {
                [0x60, 0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E, 0x6F, 0x70].iter().map(|&w| (w, word(&mut p))).collect()
            };
            if command != 0x01 && k % 2 == 0 {
                set[0].1 = set[3].1.wrapping_add((p.next() % 300) as u16).wrapping_sub(150);
                set[1].1 = set[5].1.wrapping_add((p.next() % 300) as u16).wrapping_sub(150);
            }
            if k % 97 == 0 {
                set[0].1 = if command == 0x01 { 0x8000 } else { set[3].1 ^ 0x8000 };
            }
            for _ in 0..p.next() % 9 {
                lle.tick();
                hle.tick();
            }
            let (x, y) = (mailbox(&mut lle, &mut host(), command, &set), mailbox(&mut hle, &mut host(), command, &set));
            cases += 1;
            if x.ram[8] != y.ram[8] {
                assert_eq!(x.ram[8].abs_diff(y.ram[8]), 0x100, "{command:02X} {set:04X?}");
                angle += 1;
            } else {
                let differ: Vec<usize> = (0..x.ram.len()).filter(|&w| x.ram[w] != y.ram[w]).collect();
                assert!(x.latency == y.latency && differ.is_empty(), "{command:02X} {set:04X?}: {:?}/{:?}, words {differ:03X?}", x.latency, y.latency);
            }
            if x.latency.is_none() {
                (lle, hle) = (idle.clone(), fresh());
            } else {
                hle.dsp.ram.copy_from_slice(&x.ram);
            }
        }
    }
    assert!(angle * 100 <= cases, "{angle} of {cases} cases on the angle's two entries");
}

// VenusRT_Native.md §44: Inverse within 2 with its timing exact; the DSP-1B's Distance within 4 below 2^30; the
// attitude family within 24 after an Attitude, against both images.
#[test]
fn the_replacements_approximate_commands_stay_within_their_bounds() {
    use super::super::dsphle::Program;
    for (stem, program) in [("dsp1", Program::Dsp1), ("dsp1b", Program::Dsp1b)] {
        let Some(mut lle) = chip(stem) else { return };
        let mut hle = Hle::new(program);
        power_on(&mut hle, &Host::steady()).unwrap();
        let mut p = Pcg::new(0x44);
        for (command, bound) in [(0x10u8, 2), (0x28, 4), (0x0D, 24), (0x13, 24), (0x2B, 24)] {
            // The DSP-1's own 28h, fullsnes's bug, is not modelled.
            if command == 0x28 && program == Program::Dsp1 {
                continue;
            }
            for k in 0..1024u32 {
                let mut set: Vec<u16> = (0..8).map(|_| p.word()).collect();
                if command == 0x28 {
                    set.iter_mut().for_each(|w| *w = (*w as i16 >> 2) as u16);
                }
                if command != 0x10 && command != 0x28 {
                    let attitude = [p.word() >> 1, p.word(), p.word(), p.word()];
                    let a = 0x01 | (command & 0x30);
                    transact(&mut lle, &mut Host::steady(), a, &attitude);
                    transact(&mut hle, &mut Host::steady(), a, &attitude);
                }
                let (x, y) = (transact(&mut lle, &mut Host::steady(), command, &set), transact(&mut hle, &mut Host::steady(), command, &set));
                assert!(!compare(&x, &y).shape, "{stem} {command:02X} case {k}");
                let e = x.outputs().iter().zip(y.outputs()).map(|(&a, b)| (a as i16 as i32 - b as i16 as i32).abs()).max().unwrap();
                assert!(e <= bound, "{stem} {command:02X} case {k}: off by {e}");
                if command == 0x10 {
                    assert!(!compare(&x, &y).latency && x.outputs()[1] == y.outputs()[1], "{stem} 10 case {k}");
                }
            }
        }
    }
}

// VenusRT_Native.md §49.5: Parameter, Raster and Project against the image after a Parameter, in §49.2's ranges
// below the limit; every transfer alike, and the results close (within 2, or 1/128 of the image's value) in the
// shares §49.5 measured, less a margin.
#[test]
fn the_replacements_projection_stays_close_to_the_image() {
    use super::super::dsphle::Program;
    let close = |a: u16, b: u16| (a as i16 as i32 - b as i16 as i32).abs() <= 2.max((a as i16 as i32).abs() / 128);
    for (stem, program) in [("dsp1", Program::Dsp1), ("dsp1b", Program::Dsp1b)] {
        let Some(mut lle) = chip(stem) else { return };
        let mut hle = Hle::new(program);
        power_on(&mut hle, &Host::steady()).unwrap();
        let mut p = Pcg::new(0x49);
        let mut good = [0u32; 3];
        let cases = 1024;
        for k in 0..cases {
            let mut w = |lo: i32, hi: i32| (lo + p.within(0, (hi - lo) as u32) as i32) as u16;
            let params = [w(-4096, 4096), w(-4096, 4096), w(0, 1000), w(0, 1024), w(64, 1024), w(0, 0xFFFF), w(0x0800, 0x3800)];
            let mut run = |c: usize, command: u8, inputs: &[u16], host: Host| -> Vec<u16> {
                let (x, y) = (transact(&mut lle, &mut host.clone(), command, inputs), transact(&mut hle, &mut host.clone(), command, inputs));
                assert!(!compare(&x, &y).shape, "{stem} {command:02X} case {k}");
                good[c] += x.outputs().iter().zip(y.outputs()).all(|(&a, b)| close(a, b)) as u32;
                x.outputs()
            };
            let got = run(0, 0x02, &params, Host::steady());
            let point = [got[2].wrapping_add(w(-500, 500)), got[3].wrapping_add(w(-500, 500)), w(0, 200)];
            run(2, 0x06, &point, Host::steady());
            let line = w((got[1] as i16 as i32 + 2).clamp(-112, 112), 112);
            run(1, 0x0A, &[line], Host { write_from: 9, filler: 0x8000, ..Host::steady() });
        }
        for (c, share) in [(0, 0.99), (1, 0.99), (2, 0.97)] {
            assert!(good[c] as f64 >= share * cases as f64, "{stem}: command {c} close in {} of {cases}", good[c]);
        }
    }
}

// VenusRT_Native.md §50.3: Target after a Parameter, and Gyrate, against the image in §50.2's ranges; every transfer
// alike, and the results close (Gyrate's angles within 2, the long way round counted short) in §50.3's shares, less
// a margin.
#[test]
fn the_replacements_target_and_gyrate_stay_close_to_the_image() {
    use super::super::dsphle::Program;
    let close = |a: u16, b: u16| (a as i16 as i32 - b as i16 as i32).abs() <= 2.max((a as i16 as i32).abs() / 128);
    let close_angle = |a: u16, b: u16| (a.wrapping_sub(b) as i16 as i32).abs() <= 2;
    for (stem, program) in [("dsp1", Program::Dsp1), ("dsp1b", Program::Dsp1b)] {
        let Some(mut lle) = chip(stem) else { return };
        let mut hle = Hle::new(program);
        power_on(&mut hle, &Host::steady()).unwrap();
        let mut p = Pcg::new(0x50);
        let mut good = [0u32; 2];
        let cases = 1024;
        for k in 0..cases {
            let mut w = |lo: i32, hi: i32| (lo + p.within(0, (hi - lo) as u32) as i32) as u16;
            let params = [w(-4096, 4096), w(-4096, 4096), w(0, 1000), w(0, 1024), w(64, 1024), w(0, 0xFFFF), w(0x0800, 0x3800)];
            let got = transact(&mut lle, &mut Host::steady(), 0x02, &params).outputs();
            transact(&mut hle, &mut Host::steady(), 0x02, &params);
            let hv = [w(-128, 128), w((got[1] as i16 as i32 + 2).clamp(-112, 112), 112)];
            let g = [w(0, 0xFFFF), w(-0x3555, 0x3555), w(0, 0xFFFF), w(-1024, 1024), w(-1024, 1024), w(-1024, 1024)];
            for (c, command, inputs) in [(0usize, 0x0Eu8, &hv[..]), (1, 0x14, &g[..])] {
                let (x, y) = (transact(&mut lle, &mut Host::steady(), command, inputs), transact(&mut hle, &mut Host::steady(), command, inputs));
                assert!(!compare(&x, &y).shape, "{stem} {command:02X} case {k}");
                good[c] += x.outputs().iter().zip(y.outputs()).all(|(&a, b)| if c == 0 { close(a, b) } else { close_angle(a, b) }) as u32;
            }
        }
        for (c, share) in [(0, 0.96), (1, 0.94)] {
            assert!(good[c] as f64 >= share * cases as f64, "{stem}: command {c} close in {} of {cases}", good[c]);
        }
    }
}

// VenusRT_Native.md §52.6: past the limit angle, Parameter, Raster, Project and Target against the image in §52.4's
// ranges; every transfer alike, and the cases whose results are all close in §52.6's shares, less a margin.
#[test]
fn the_replacements_branch_past_the_limit_stays_close_to_the_image() {
    use super::super::dsphle::Program;
    let close = |a: u16, b: u16| (a as i16 as i32 - b as i16 as i32).abs() <= 2.max((a as i16 as i32).abs() / 128);
    for (stem, program) in [("dsp1", Program::Dsp1), ("dsp1b", Program::Dsp1b)] {
        let Some(mut lle) = chip(stem) else { return };
        let mut hle = Hle::new(program);
        power_on(&mut hle, &Host::steady()).unwrap();
        let mut p = Pcg::new(0x52);
        let mut good = [0u32; 4];
        let cases = 1024;
        for k in 0..cases {
            let mut w = |lo: i32, hi: i32| (lo + p.within(0, (hi - lo).max(0) as u32) as i32) as u16;
            let params = [w(-4096, 4096), w(-4096, 4096), w(0, 1000), w(0, 1024), w(64, 1024), w(0, 0xFFFF), w(0x38CE, 0x4800)];
            let mut run = |c: usize, command: u8, inputs: &[u16], host: Host| -> Vec<u16> {
                let (x, y) = (transact(&mut lle, &mut host.clone(), command, inputs), transact(&mut hle, &mut host.clone(), command, inputs));
                assert!(!compare(&x, &y).shape, "{stem} {command:02X} case {k}");
                good[c] += x.outputs().iter().zip(y.outputs()).all(|(&a, b)| close(a, b)) as u32;
                x.outputs()
            };
            let got = run(0, 0x02, &params, Host::steady());
            let lo = (got[1] as i16 as i32 + 2).clamp(-112, 112);
            let point = [got[2].wrapping_add(w(-500, 500)), got[3].wrapping_add(w(-500, 500)), w(0, 200)];
            run(2, 0x06, &point, Host::steady());
            let line = w(lo, 112);
            run(1, 0x0A, &[line], Host { write_from: 9, filler: 0x8000, ..Host::steady() });
            let hv = [w(-128, 128), w(lo, 112)];
            run(3, 0x0E, &hv, Host::steady());
        }
        for (c, share) in [(0, 0.55), (1, 0.42), (2, 0.95), (3, 0.55)] {
            assert!(good[c] as f64 >= share * cases as f64, "{stem}: command {c} close in {} of {cases}", good[c]);
        }
    }
}

// VenusRT_Native.md §48.3: the DSP-4's replacement against the image, its first input written over the chip's
// offer as Top Gear 3000 writes it; 00h whole, the commands without inputs whole on a fresh chip, the short ones
// in transfers alone.
#[test]
fn the_dsp4_replacement_agrees_with_the_image() {
    use super::super::dsphle::Program;
    let Some(mut lle) = chip("dsp4") else { return };
    let mut hle = Hle::new(Program::Dsp4);
    power_on(&mut hle, &Host::steady()).unwrap();
    let mut p = Pcg::new(0x44);
    for command in [0x00u8, 0x34, 0xE5, 0x03, 0x05, 0x06, 0x0E, 0x12, 0x14, 0x15, 0x1F, 0x0A, 0x0B, 0x11] {
        for k in 0..256u32 {
            let set: Vec<u16> = (0..8).map(|_| p.word()).collect();
            let host = if k % 2 == 0 { Host::steady() } else { Host::jittered(k as u64) };
            let mut host = Host { write_over: 1, ..host };
            let (x, y) = (transact(&mut lle, &mut host.clone(), command, &set), transact(&mut hle, &mut host, command, &set));
            let d = compare(&x, &y);
            let whole = !matches!(command, 0x0A | 0x0B | 0x11);
            assert!(!d.shape && (!whole || !d.any()), "{command:02X} case {k}: {d:?}");
        }
    }
}

// The latency model on its own: a phase's rise is the later of its work after the last rise and its notice after
// the S-CPU's answer.
#[test]
fn the_timing_model_takes_the_later_of_work_and_notice() {
    let phases = [Phase { work: 0, notice: 2 }, Phase { work: 14, notice: 2 }, Phase { work: 28, notice: 4 }];
    assert_eq!(predict(&phases, &[7, 7]), [2, 7, 21]);
    assert_eq!(predict(&phases, &[20, 40]), [2, 2, 4]);
}

// fullsnes's ROM versions, its DR on completion, and SNESdev's Multiply formula: 4000h * 4000h * 2^-15 = 2000h.
#[test]
fn the_documented_answers_come_back_through_the_ports() {
    for (stem, command, version, after) in [("dsp1", 0x2F, 0x0100, 0x80), ("dsp1b", 0x2F, 0x0101, 0x80), ("dsp3", 0x2F, 0x0300, 0x80), ("dsp4", 0x14, 0x0400, 0xFFFF)] {
        let Some(idle) = chip(stem) else { return };
        let t = transact(&mut idle.clone(), &mut Host::steady(), command, &[]);
        assert_eq!(t.outputs(), [version], "{stem}");
        assert!(matches!(t.end, End::Idle { value, .. } if value == after), "{stem}: {:?}", t.end);
    }
    let Some(idle) = chip("dsp1b") else { return };
    let t = transact(&mut idle.clone(), &mut Host::steady(), 0x00, &[0x4000, 0x4000]);
    assert_eq!((t.inputs(), t.outputs()), (2, vec![0x2000]));
}

// fullsnes: ST010 command 00h sets RAM[0010h] to 0, read here as the chip's word 0010h, the mailbox, which it
// clears with nothing else changed; 10h-FFh mirror 00h-0Fh and 09h-0Fh mirror 01h-07h.
#[test]
fn the_st010_mailbox_answers_and_mirrors_as_documented() {
    let Some(idle) = chip("st010") else { return };
    let mut host = Host::steady();
    let inputs = mail_words(0x5710);
    let m = mailbox(&mut idle.clone(), &mut host, 0x00, &inputs);
    assert!(m.latency.is_some());
    assert_eq!(m.ram[0x10], 0);
    assert!(inputs.iter().all(|&(w, v)| m.ram[w] == v), "00h changed a word beside the mailbox");
    let base = |c: u8| if c & 0x0F >= 9 { (c & 0x0F) - 8 } else { c & 0x0F };
    for seed in 0..3 {
        let runs = sweep_mailbox(&idle, &mut host, &mail_words(seed));
        for c in 0..=255u8 {
            assert!(runs[c as usize].latency.is_some(), "command {c:02X} never finished");
            let (x, y) = (&runs[c as usize], &runs[base(c) as usize]);
            assert!(x.latency == y.latency && x.ram == y.ram, "command {c:02X} against {:02X}", base(c));
        }
    }
}

// fullsnes: the DSP-2's 10h-FFh mirror 00h-0Fh, for each command it names, and the DSP-4's 20h-FFh mirror
// 10h-1Fh; the inputs alike.
#[test]
fn the_documented_mirrors_answer_alike() {
    let named = [0x01, 0x03, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0D, 0x0F];
    for (stem, bytes, base) in [
        ("dsp2", (0..=255u8).filter(|c| named.contains(&(c & 0x0F))).collect::<Vec<_>>(), (|c: u8| c & 0x0F) as fn(u8) -> u8),
        ("dsp4", (0x20..=0xFFu8).collect(), |c: u8| 0x10 | (c & 0x0F)),
    ] {
        let Some(idle) = chip(stem) else { return };
        for seed in 0..3 {
            let runs = sweep(&idle, &mut bounded(), &words(seed, 64));
            for &c in &bytes {
                let (mut x, y) = (runs[c as usize].clone(), &runs[base(c) as usize]);
                x.command = y.command;
                assert!(&x == y, "{stem} command {c:02X} against {:02X}: {:?}", base(c), compare(&x, y));
            }
        }
    }
}

// VenusRT_DspHle.md §4.1: every command byte answers alike from two power-on phases, the second 10,007 cycles
// later; the ST010's mailbox only by its poll's phase, a constant shift under three cycles.
#[test]
fn every_command_answers_alike_from_two_phases() {
    for stem in CHIPS {
        let Some(image) = firmware(stem) else { return };
        let a = idle_chip(stem, &image, &mut Host::steady(), 0).unwrap();
        let b = idle_chip(stem, &image, &mut Host::steady(), 10_007).unwrap();
        for seed in 0..2 {
            if stem == "st010" {
                let (x, y) = (sweep_mailbox(&a, &mut Host::steady(), &mail_words(seed)), sweep_mailbox(&b, &mut Host::steady(), &mail_words(seed)));
                let shifts: std::collections::BTreeSet<i64> = x.iter().zip(&y).map(|(p, q)| q.latency.unwrap() as i64 - p.latency.unwrap() as i64).collect();
                assert!(x.iter().zip(&y).all(|(p, q)| p.ram == q.ram), "{stem}: RAM differs");
                assert!(shifts.len() == 1 && shifts.iter().all(|s| s.abs() < 3), "{stem}: {shifts:?}");
                continue;
            }
            let (x, y) = (sweep(&a, &mut bounded(), &words(seed, 16)), sweep(&b, &mut bounded(), &words(seed, 16)));
            for c in 0..256 {
                assert!(x[c] == y[c], "{stem} command {c:02X}: {:?}", compare(&x[c], &y[c]));
            }
        }
    }
}

// §6.2's model with two numbers a phase predicts every DSP-1B command's latencies under an S-CPU that answers
// late by a different amount at every transfer.
#[test]
fn work_and_notice_predict_a_jittered_s_cpu() {
    let Some(idle) = chip("dsp1b") else { return };
    let mut modelled = 0;
    for c in 0..0x40u8 {
        for seed in 0..4 {
            let set = words(seed + 0x100 * c as u64, 16);
            let Some(phases) = timing(&idle, &bounded(), c, &set) else { continue };
            let j = transact(&mut idle.clone(), &mut Host { cap: 400_000, max_steps: 1100, ..Host::jittered(seed) }, c, &set);
            let answers: Vec<u32> = j.steps.iter().map(|s| s.answer).collect();
            assert_eq!(predict(&phases, &answers), j.latencies(), "command {c:02X} seed {seed}");
            modelled += 1;
        }
    }
    assert!(modelled > 200, "{modelled}");
}

// fullsnes: the DSP-1B fixes the DSP-1's 28h and answers 0101h to 2Fh. Every other command byte from 00h to 3Fh
// but the data ROM dumps agrees over seeded inputs, timing included; 40h-FFh are passed over on both.
#[test]
fn the_dsp1_and_dsp1b_differ_where_fullsnes_says() {
    let (Some(a), Some(b)) = (chip("dsp1"), chip("dsp1b")) else { return };
    let dumps = |c: u8| matches!(c, 0x17 | 0x1F | 0x37 | 0x3F);
    let mut distance = 0;
    for c in 0..=255u8 {
        for seed in 0..8 {
            let set = words(seed + 0x1000 * c as u64, 16);
            let (x, y) = (transact(&mut a.clone(), &mut bounded(), c, &set), transact(&mut b.clone(), &mut bounded(), c, &set));
            if c >= 0x40 {
                assert!(x.end == End::Ignored && y.end == End::Ignored, "{c:02X}");
            } else if c == 0x28 {
                distance += compare(&x, &y).values as u32;
            } else if c & 0x0F == 0x0F && c & 0x30 == 0x20 || c == 0x27 {
                assert!(compare(&x, &y).values, "{c:02X}");
            } else if !dumps(c) {
                assert!(!compare(&x, &y).any(), "{c:02X}: {:?}", compare(&x, &y));
            }
        }
    }
    assert!(distance > 0);
}
