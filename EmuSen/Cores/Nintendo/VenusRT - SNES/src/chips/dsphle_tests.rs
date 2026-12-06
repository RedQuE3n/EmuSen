use super::*;

fn tick(d: &mut DspHle, cycles: u64) {
    let clock = ((d.cycles + cycles) as u128 * d.ratio.1 as u128 / d.ratio.0 as u128) as u64 + 1;
    d.run_to(clock);
}

fn put(d: &mut DspHle, w: u16) {
    d.host_write(Port::Dr, w as u8);
    if d.sr & sr::DRS != 0 {
        d.host_write(Port::Dr, (w >> 8) as u8);
    }
}

// fullsnes: 2Fh answers 0100h on the DSP-1 and 0101h on the DSP-1B, and DR holds 80h on completion.
#[test]
fn the_rom_version_answers_as_fullsnes_says() {
    for (program, version) in [(Program::Dsp1, 0x0100), (Program::Dsp1b, 0x0101)] {
        let mut d = DspHle::new(program);
        tick(&mut d, 10);
        assert_eq!((d.host_read(Port::Sr, false), d.dr), (0x84, 0x80));
        put(&mut d, 0x2F);
        tick(&mut d, 10);
        assert_eq!(d.sr & sr::RQM, sr::RQM);
        put(&mut d, 0);
        tick(&mut d, 10);
        let got = d.host_read(Port::Dr, true) as u16 | (d.host_read(Port::Dr, true) as u16) << 8;
        assert_eq!(got, version);
        tick(&mut d, 10);
        assert_eq!((d.host_read(Port::Sr, false), d.dr), (0x84, 0x80));
    }
}

// SNESdev's formulas through the ports: 4000h·4000h·2^-15 is 2000h; 3² + 4² is 25, sent as 50 halves.
#[test]
fn the_documented_formulas_answer_through_the_ports() {
    let mut d = DspHle::new(Program::Dsp1b);
    let mut ask = |command: u16, inputs: &[u16], outputs: usize| -> Vec<u16> {
        tick(&mut d, 10);
        put(&mut d, command);
        for &w in inputs {
            tick(&mut d, 20);
            put(&mut d, w);
        }
        (0..outputs)
            .map(|_| {
                tick(&mut d, 20);
                d.host_read(Port::Dr, true) as u16 | (d.host_read(Port::Dr, true) as u16) << 8
            })
            .collect()
    };
    assert_eq!(ask(0x00, &[0x4000, 0x4000], 1), [0x2000]);
    assert_eq!(ask(0x08, &[3, 4, 0], 2), [50, 0]);
    assert_eq!(ask(0x18, &[3, 4, 0, 5], 1), [0]);
}

// fullsnes's mailbox: the command at byte 0020h, bit 7 of 0021h set, and cleared on completion; the start word read first.
#[test]
fn the_st010_mailbox_completes_after_the_start_word() {
    let mut d = DspHle::new(Program::St010);
    tick(&mut d, 10);
    d.host_write(Port::Ram(0x20), 0x00);
    d.host_write(Port::Ram(0x21), 0x80);
    tick(&mut d, 100);
    assert_eq!(d.ram[0x10], 0x8000, "the mailbox runs before the start word is read");
    d.host_read(Port::Dr, true);
    d.host_read(Port::Dr, true);
    d.host_write(Port::Ram(0x21), 0x80);
    tick(&mut d, 100);
    assert_eq!(d.ram[0x10], 0);
}

// A raster run gives line after line until the S-CPU writes another word over a line's last result, then the chip
// is idle (VenusRT_Native.md §49.5).
#[test]
fn a_raster_run_ends_on_a_write() {
    let mut d = DspHle::new(Program::Dsp1b);
    tick(&mut d, 10);
    put(&mut d, 0x02);
    for w in [0, 0, 100, 64, 256, 0, 0x3400] {
        tick(&mut d, 20);
        put(&mut d, w);
    }
    let mut get = |d: &mut DspHle| {
        tick(d, 600);
        assert_eq!(d.sr & sr::RQM, sr::RQM);
        d.host_read(Port::Dr, true) as u16 | (d.host_read(Port::Dr, true) as u16) << 8
    };
    (0..4).for_each(|_| _ = get(&mut d));
    tick(&mut d, 10);
    put(&mut d, 0x0A);
    tick(&mut d, 10);
    put(&mut d, 0x0000);
    let lines: Vec<u16> = (0..16).map(|_| get(&mut d)).collect();
    assert!(lines[0] > lines[12] && lines[12] > 0, "the scale falls line by line: {lines:04X?}");
    for _ in 0..3 {
        tick(&mut d, 200);
        put(&mut d, 0);
    }
    tick(&mut d, 200);
    put(&mut d, 0x8000);
    tick(&mut d, 10);
    assert_eq!((d.host_read(Port::Sr, false), d.dr), (0x84, 0x80));
}

// VenusRT_DspHle.md §5.4: no array literal of more than 16 numbers in a replacement's source; tables are generated.
#[test]
fn no_replacement_source_holds_a_table_literal() {
    for (name, source) in [("dsphle.rs", include_str!("dsphle.rs")), ("dsp2.rs", include_str!("dsp2.rs")), ("st010.rs", include_str!("st010.rs")), ("dsp4.rs", include_str!("dsp4.rs"))] {
        let mut depth = 0usize;
        let mut items = Vec::<String>::new();
        for ch in source.chars() {
            match ch {
                '[' => {
                    depth += 1;
                    items = vec![String::new()];
                }
                ']' if depth > 0 => {
                    depth -= 1;
                    let numbers = items.iter().filter(|t| !t.trim().is_empty() && t.trim().trim_start_matches("0x").chars().all(|c| c.is_ascii_hexdigit() || c == '_')).count();
                    assert!(numbers <= 16, "{name}: an array literal of {numbers} numbers");
                    items.clear();
                }
                ',' if depth > 0 => items.push(String::new()),
                c if depth > 0 => {
                    if let Some(t) = items.last_mut() {
                        t.push(c);
                    }
                }
                _ => {}
            }
        }
    }
}

// VenusRT_DspHle.md §5.2, rule 3: the tables equal an independent generator's, written from the record's formula.
#[test]
fn the_tables_equal_the_independent_generator() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../Reference/analysis/dsp1_tables.py");
    let out = std::env::temp_dir().join(format!("venusrt-dsp1-tables-{}.bin", std::process::id()));
    match std::process::Command::new("python3").arg(script).arg(&out).output() {
        Ok(o) if o.status.success() => {
            let theirs = std::fs::read(&out).unwrap();
            let _ = std::fs::remove_file(&out);
            assert_eq!(theirs.len(), 1024);
            let differ = theirs.iter().zip(tables_image()).filter(|(a, b)| **a != *b).count();
            assert_eq!(differ, 0, "{differ} bytes differ from dsp1_tables.py");
        }
        _ => eprintln!("python3 or dsp1_tables.py unavailable, not run"),
    }
}

#[test]
fn the_dsp1_state_round_trips_with_its_matrices() {
    let mut d = DspHle::new(Program::Dsp1b);
    d.att[2][4] = -1234;
    d.varying = Some((3, 0, 66));
    let mut back = DspHle::new(Program::Dsp1b);
    back.unpack(&d.pack());
    assert_eq!(back.pack(), d.pack());
}

#[test]
fn the_state_round_trips() {
    let mut d = DspHle::new(Program::St010);
    tick(&mut d, 10);
    put(&mut d, 0x1234);
    d.ram[7] = 0xBEEF;
    let mut back = DspHle::new(Program::St010);
    back.unpack(&d.pack());
    assert_eq!(back.pack(), d.pack());
}
