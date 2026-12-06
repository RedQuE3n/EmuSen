//! YM2413 (OPLL) FM synthesizer for the Japanese Master System and Mark III FM Sound Unit.

use emusen_native::{StateReader, StateWriter, Truncated};

mod tables;

pub use beryl_fm_tables::{EXP, LOGSIN};
pub use tables::{INSTRUMENTS, RHYTHM_INSTRUMENTS};

/// Master clocks a sample: 18 slots of four [D the manual, (III-1-6): fsam = fM / 72].
pub const CLOCKS_PER_SAMPLE: u64 = 72;

/// The register file's size: addresses $00-$3F, of which the manual's map names $00-$07, $0E, $0F, $10-$18, $20-$28
/// and $30-$38 [D (II-7)].
pub const REGISTERS: usize = 0x40;

/// The envelope's stages (Endou_Opll.md §3.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// At key-on, the level is taken towards silence at rate 12, with the key scale, until it reaches `QUIET` [M §3.5].
    Damp,
    Attack,
    Decay,
    Sustain,
    Release,
}

impl Stage {
    fn byte(self) -> u8 {
        self as u8
    }

    fn of_byte(b: u8) -> Option<Stage> {
        [Stage::Damp, Stage::Attack, Stage::Decay, Stage::Sustain, Stage::Release].into_iter().find(|s| s.byte() == b)
    }
}

/// The silent level: the envelope's seven bits all set [D (III-3): 48 dB in steps of 0.375 dB].
pub const SILENT: u8 = 127;

/// The level at which a damp ends and a falling envelope is cut to silence on its next update [M §3.5].
pub const QUIET: u8 = 124;

/// An attenuation past the log-sine's range, which `operator` gives as 0.
const MUTE: u32 = 0x100;

/// One operator slot: its phase, its envelope and its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    /// The phase accumulator, 19 bits a cycle [M §3.2].
    pub phase: u32,
    /// The envelope's attenuation, 0 loud to 127 silent, in 0.375 dB.
    pub level: u8,
    pub stage: Stage,
    pub key: bool,
    /// The last two outputs, newest first: the modulator's feedback averages them [D Table III-6].
    pub out: [i16; 2],
}

impl Slot {
    const OFF: Slot = Slot { phase: 0, level: SILENT, stage: Stage::Release, key: false, out: [0; 2] };
}

/// One operator's eight parameters, as a patch's two bytes of each register give them [D (III-1-2) to (III-1-5)].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Operator {
    am: bool,
    vib: bool,
    sustained: bool,
    ksr: bool,
    mul: u8,
    ksl: u8,
    ar: u8,
    dr: u8,
    sl: u8,
    rr: u8,
    /// The half-wave (rectified) sine: DM for the modulator, DC for the carrier.
    half: bool,
}

impl Operator {
    /// Operator `op` (0 the modulator, 1 the carrier) of an eight-byte patch.
    fn of(p: &[u8; 8], op: usize) -> Operator {
        let a = p[op];
        Operator {
            am: a & 0x80 != 0,
            vib: a & 0x40 != 0,
            sustained: a & 0x20 != 0,
            ksr: a & 0x10 != 0,
            mul: a & 0x0F,
            ksl: p[2 + op] >> 6,
            ar: p[4 + op] >> 4,
            dr: p[4 + op] & 0x0F,
            sl: p[6 + op] >> 4,
            rr: p[6 + op] & 0x0F,
            half: p[3] & (0x08 << op) != 0,
        }
    }
}

/// Twice the multiple of each MUL code [D Table III-1].
const MUL2: [u32; 16] = [1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 20, 24, 24, 30, 30];

/// The level key scale at 3 dB an octave in block 7, by the F-number's four high bits, in 0.375 dB; each lower block is
/// 3 dB (8) less, never below 0 [D Table III-5].
const KSL: [u8; 16] = [0, 24, 32, 37, 40, 43, 45, 47, 48, 50, 51, 52, 53, 54, 55, 56];

/// Which of eight envelope ticks step, by the rate's low two bits: 4, 5, 6 or 7 of eight [M §3.5].
const STEPS: [[u8; 8]; 4] = [[0, 1, 0, 1, 0, 1, 0, 1], [0, 1, 0, 1, 1, 1, 0, 1], [0, 1, 1, 1, 0, 1, 1, 1], [0, 1, 1, 1, 1, 1, 1, 1]];

/// The groups of four samples rates 48-59 take their extra steps in, by the rate's low two bits (Endou_Opll.md §3.5).
const GROUPS: [[u8; 4]; 4] = [[0, 0, 0, 0], [1, 0, 0, 0], [1, 0, 1, 0], [1, 1, 1, 0]];

/// How many samples ahead of the carriers a slot reads the sample count: a modulator one (Endou_Opll.md §3.5).
fn lead(slot: usize) -> u32 {
    (slot & 1 == 0) as u32
}

/// The rhythm instruments' channels: the bass drum on channel 7, the high hat and snare on 8, the tom-tom and top cymbal
/// on 9 [D Table III-9], numbered from 0 here.
const BD: usize = 6;
const HH_SD: usize = 7;
const TOM_TC: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opll {
    /// The address last written to port 0.
    pub address: u8,
    pub regs: [u8; REGISTERS],
    /// Slot `2c` is channel c's modulator and `2c + 1` its carrier.
    pub slots: [Slot; 18],
    /// Samples since reset, which the envelope's ticks and the LFOs count.
    pub counter: u32,
    /// The tremolo's triangle, 0-105, and its direction [M §3.6].
    pub am: u8,
    pub am_down: bool,
    /// 23-bit maximal-length LFSR (`x^23 + x^9 + 1`) driving rhythm noise synthesis.
    pub noise: u32,
    /// Rhythm instrument patches for channels 7, 8, and 9 (`RHYTHM_INSTRUMENTS` by default).
    pub rhythm_patches: [[u8; 8]; 3],
}

impl Default for Opll {
    fn default() -> Opll {
        Opll::new()
    }
}

impl Opll {
    /// The chip after its IC pin's reset: every register 0 [D (III-1)], every slot silent.
    pub fn new() -> Opll {
        Opll { address: 0, regs: [0; REGISTERS], slots: [Slot::OFF; 18], counter: 0, am: 0, am_down: false, noise: 1, rhythm_patches: RHYTHM_INSTRUMENTS }
    }

    /// A write to port 0, the address [D Table II-1].
    pub fn write_address(&mut self, v: u8) {
        self.address = v;
    }

    /// A write to port 1, the data for the address last written; addresses the map does not name take nothing [A].
    pub fn write_data(&mut self, v: u8) {
        let a = self.address as usize;
        if a < REGISTERS {
            self.regs[a] = v;
        }
    }

    fn rhythm(&self) -> bool {
        self.regs[0x0E] & 0x20 != 0
    }

    fn fnum(&self, ch: usize) -> u32 {
        self.regs[0x10 + ch] as u32 | (self.regs[0x20 + ch] as u32 & 1) << 8
    }

    fn block(&self, ch: usize) -> u32 {
        (self.regs[0x20 + ch] as u32 >> 1) & 7
    }

    /// The patch a slot plays: the rhythm's own where rhythm mode takes the slot, else its channel's instrument, 0 the
    /// tone registers $00-$07.
    fn patch(&self, slot: usize) -> &[u8; 8] {
        let ch = slot / 2;
        if ch >= BD && self.rhythm() {
            return &self.rhythm_patches[ch - BD];
        }
        match self.regs[0x30 + ch] >> 4 {
            0 => self.regs[..8].try_into().expect("eight registers"),
            n => &INSTRUMENTS[n as usize - 1],
        }
    }

    /// Whether a slot is keyed: its channel's KEY bit, or in rhythm mode the rhythm bits as well for the slots they
    /// take [D (III-1-7)].
    fn keyed(&self, slot: usize) -> bool {
        let ch = slot / 2;
        let key = self.regs[0x20 + ch] & 0x10 != 0;
        if ch < BD || !self.rhythm() {
            return key;
        }
        let r = self.regs[0x0E];
        key | match slot {
            12 | 13 => r & 0x10 != 0,
            14 => r & 0x01 != 0,
            15 => r & 0x08 != 0,
            16 => r & 0x04 != 0,
            17 => r & 0x02 != 0,
            _ => unreachable!(),
        }
    }

    /// The attenuation a slot's volume adds, in 0.375 dB: the modulator's TL in 0.75 dB steps, the carrier's VOL in 3 dB
    /// steps; in rhythm mode the high hat's and tom-tom's modulator slots take a rhythm volume as a carrier does [D
    /// (III-1-3), (III-1-8)].
    fn volume(&self, slot: usize, patch: &[u8; 8]) -> u32 {
        let ch = slot / 2;
        let rhythm = ch >= BD && self.rhythm();
        if slot & 1 == 1 || (rhythm && ch != BD) {
            let v = self.regs[0x30 + ch];
            let vol = if slot & 1 == 0 { v >> 4 } else { v & 0x0F };
            (vol as u32) << 3
        } else {
            (patch[2] as u32 & 0x3F) << 1
        }
    }

    /// The level key scale's attenuation for a channel's frequency: KSL 1, 2 and 3 are 1.5, 3 and 6 dB an octave [D
    /// Table III-5; M §3.4 for which code is which, the manual's Table III-4 giving bits 7 and 6 the other way].
    fn ksl(&self, ch: usize, ksl: u8) -> u32 {
        if ksl == 0 {
            return 0;
        }
        let base = (KSL[(self.fnum(ch) >> 5) as usize] as i32 - 8 * (7 - self.block(ch) as i32)).max(0) as u32;
        match ksl {
            1 => base >> 1,
            2 => base,
            _ => base << 1,
        }
    }

    /// The vibrato's step this sample, in halves of an F-number unit: eight steps of 1,024 samples, 0, half, full, half,
    /// 0, then the same below [M §3.6].
    fn vibrato(&self, fnum: u32, slot: usize) -> i32 {
        let top = (fnum >> 6) as i32;
        // The modulator reads the count two samples on, the carrier one (Endou_Opll.md §3.6).
        match (self.counter.wrapping_add(lead(slot)) >> 10) & 7 {
            0 | 4 => 0,
            1 | 3 => top >> 1,
            2 => top,
            5 | 7 => -(top >> 1),
            _ => -top,
        }
    }

    /// A slot's phase step a sample, in its 19-bit cycle: ((2F + vibrato) × 2^block / 2, floored, × 2·MUL) / 2 (Endou_Opll.md §3.2).
    fn increment(&self, slot: usize, op: &Operator) -> u32 {
        let ch = slot / 2;
        let fnum = self.fnum(ch);
        let f2 = 2 * fnum as i32 + if op.vib { self.vibrato(fnum, slot) } else { 0 };
        ((((f2 as u32) << self.block(ch)) >> 1) * MUL2[op.mul as usize]) >> 1
    }

    /// The envelope's tick count: the sample counter three ahead for a modulator, two for a carrier (Endou_Opll.md §3.5).
    fn tick(&self, slot: usize) -> u32 {
        self.counter.wrapping_add(1 + lead(slot))
    }

    /// A decay, sustain or release step this sample (Endou_Opll.md §3.5): rates 4-47 step 4-7 times in eight ticks of
    /// 2^(13 - rate / 4) samples, on a tick's fourth sample; 48-59 step on some samples of each four, by `GROUPS`.
    fn step(&self, rate: u32, slot: usize) -> u8 {
        if rate < 4 {
            return 0;
        }
        let (high, low, t) = (rate >> 2, (rate & 3) as usize, self.tick(slot));
        let group = GROUPS[low][((t >> 2) & 3) as usize];
        match high {
            1..=11 => {
                let mask = (1 << (13 - high)) - 1;
                if t & mask != 3 & mask { 0 } else { STEPS[low][((t >> (13 - high)) & 7) as usize] }
            }
            12 => match t & 3 {
                3 => 1,
                1 => group,
                _ => 0,
            },
            13 => if t & 1 == 1 { 1 } else { group },
            14 => 1 + group,
            _ => 2,
        }
    }

    /// An attack's weight this sample, each step taking (level × weight) / 16 + 1 (Endou_Opll.md §3.5): rates 4-47
    /// weigh 1 on each of a tick's first four samples, 48-59 every sample 1, 2 or 4, doubled in some groups of four.
    fn attack_weight(&self, rate: u32, slot: usize) -> u32 {
        if rate < 4 {
            return 0;
        }
        let (high, low, t) = (rate >> 2, (rate & 3) as usize, self.tick(slot));
        match high {
            1..=11 => {
                let shift = 13 - high;
                if t & ((1 << shift) - 1) >= 4 { 0 } else { STEPS[low][((t >> shift) & 7) as usize] as u32 }
            }
            _ => (1 + GROUPS[low][((t >> 2) & 3) as usize] as u32) << (high - 12).min(2),
        }
    }

    /// The rate with its key scale: 4 × R + Rks, 0 for an R of 0 [D (III-1-2), Table III-2].
    fn rate(&self, ch: usize, op: &Operator, r: u8) -> u32 {
        if r == 0 {
            return 0;
        }
        let ks = (self.block(ch) << 1 | self.fnum(ch) >> 8) >> if op.ksr { 0 } else { 2 };
        (4 * r as u32 + ks).min(63)
    }

    /// One sample: every slot's output, then its envelope and its phase moved on (Endou_Opll.md §3.7). Returns the
    /// melody's and the rhythm's sums, each channel's carrier through the DAC; the rhythm instruments sound twice [D (III-4)].
    pub fn sample(&mut self) -> (i32, i32) {
        let rhythm = self.rhythm();
        let (mut melody, mut drums) = (0i32, 0i32);
        let mut ops = [Operator::of(&[0; 8], 0); 18];
        for ch in 0..9 {
            let (m, c) = (2 * ch, 2 * ch + 1);
            let patch = *self.patch(m);
            let (mo, co) = (Operator::of(&patch, 0), Operator::of(&patch, 1));
            (ops[m], ops[c]) = (mo, co);
            let att_m = self.attenuation(m, &patch, &mo, self.tremolo(m));
            let att_c = self.attenuation(c, &patch, &co, self.tremolo(c));
            if rhythm && ch >= BD {
                drums += 2 * self.rhythm_channel(ch, &patch, att_m, att_c, &mo, &co);
            } else {
                let fb = patch[3] & 7;
                let s = &self.slots[m];
                let feedback = if fb == 0 { 0 } else { (half(s.out[0]) + half(s.out[1])) >> (8 - fb) };
                let mod_out = operator((s.phase >> 9) as i32 + feedback, att_m, mo.half);
                // The carrier takes the modulator's output of the sample before [M §3.7].
                let sm = &mut self.slots[m];
                let used = sm.out[0];
                sm.out = [mod_out, sm.out[0]];
                let car = operator((self.slots[c].phase >> 9) as i32 + (half(used) << 1), att_c, co.half);
                self.slots[c].out = [car, self.slots[c].out[0]];
                melody += dac(car);
            }
        }
        self.envelopes(&ops);
        self.phases(&ops);
        self.lfo();
        (melody, drums)
    }

    /// A slot's whole attenuation: its envelope, its volume or TL, its key scale and the tremolo, in 0.375 dB up to
    /// silence; past `QUIET` an attenuation no operator sounds at.
    fn attenuation(&self, slot: usize, patch: &[u8; 8], op: &Operator, am: u32) -> u32 {
        let level = self.slots[slot].level;
        if level == SILENT {
            return MUTE;
        }
        let a = level as u32 + self.volume(slot, patch) + self.ksl(slot / 2, op.ksl) + if op.am { am } else { 0 };
        a.min(SILENT as u32)
    }

    /// Synthesizes one YM2413 rhythm channel (BD FM pair, HH/SD noise-gated phases, or Tom/Top Cymbal).
    fn rhythm_channel(&mut self, ch: usize, patch: &[u8; 8], att_m: u32, att_c: u32, mo: &Operator, co: &Operator) -> i32 {
        let (m, c) = (2 * ch, 2 * ch + 1);
        match ch {
            BD => {
                let fb = patch[3] & 7;
                let s = &self.slots[m];
                let feedback = if fb == 0 { 0 } else { (half(s.out[0]) + half(s.out[1])) >> (8 - fb) };
                let mod_out = operator((s.phase >> 9) as i32 + feedback, att_m, mo.half);
                let used = self.slots[m].out[0];
                self.slots[m].out = [mod_out, used];
                let car = operator((self.slots[c].phase >> 9) as i32 + (half(used) << 1), att_c, co.half);
                dac(car)
            }
            HH_SD => {
                let noise_bit = (self.noise & 1) != 0;
                let metallic = self.rhythm_metallic_bit();
                let hh_polarity = if metallic { 0x200 } else { 0x000 };
                let hh_offset = if metallic == noise_bit { 0x0D0 } else { 0x034 };
                let hh_out = dac(operator(hh_polarity | hh_offset, att_m, mo.half));
                let sd_half_cycle = ((self.slots[m].phase >> 17) & 1) != 0;
                let sd_phase = match (sd_half_cycle, noise_bit) {
                    (false, false) => 0x100,
                    (false, true) => 0x000,
                    (true, false) => 0x200,
                    (true, true) => 0x300,
                };
                let sd_out = dac(operator(sd_phase, att_c, co.half));
                hh_out + sd_out
            }
            _ => {
                let tom = dac(operator((self.slots[m].phase >> 9) as i32, att_m, mo.half));
                let tc_phase = if self.rhythm_metallic_bit() { 0x300 } else { 0x100 };
                let tc = dac(operator(tc_phase, att_c, co.half));
                tom + tc
            }
        }
    }

    /// Derives the shared OPL metallic rhythm gate bit from High-Hat bits (2, 3, 7) and Top Cymbal bits (3, 5).
    fn rhythm_metallic_bit(&self) -> bool {
        let hh_pg = self.slots[2 * HH_SD].phase >> 9;
        let tc_pg = self.slots[2 * TOM_TC + 1].phase >> 9;
        let hh_bit2 = (hh_pg >> 2) & 1;
        let hh_bit3 = (hh_pg >> 3) & 1;
        let hh_bit7 = (hh_pg >> 7) & 1;
        let tc_bit3 = (tc_pg >> 3) & 1;
        let tc_bit5 = (tc_pg >> 5) & 1;
        ((hh_bit2 ^ hh_bit7) | hh_bit3 | (tc_bit3 ^ tc_bit5)) != 0
    }

    /// Every slot's envelope, each carrier before its modulator, whose phase restarts with it (Endou_Opll.md §3.5).
    fn envelopes(&mut self, ops: &[Operator; 18]) {
        for ch in 0..9 {
            let (m, c) = (2 * ch, 2 * ch + 1);
            let carrier = self.envelope(c, &ops[c], None);
            let follows = !(self.rhythm() && ch > BD);
            self.envelope(m, &ops[m], follows.then_some(carrier));
        }
        self.counter = self.counter.wrapping_add(1);
    }

    /// A slot's envelope: a key's edge starts its damp or its release, then its stage steps at its rate [M §3.5].
    /// Returns whether its damp ended on this update; a modulator passed its carrier's restarts its phase on that alone.
    fn envelope(&mut self, slot: usize, op: &Operator, carrier: Option<bool>) -> bool {
        let ch = slot / 2;
        let keyed = self.keyed(slot);
        let s = self.slots[slot];
        if keyed && !s.key {
            self.slots[slot].stage = Stage::Damp;
        } else if !keyed && s.key {
            self.slots[slot].stage = Stage::Release;
        }
        self.slots[slot].key = keyed;
        let sus = self.regs[0x20 + ch] & 0x20 != 0;
        let s = Slot { key: s.key, ..self.slots[slot] };
        let r = match s.stage {
            Stage::Damp => 12,
            Stage::Attack => op.ar,
            Stage::Decay => op.dr,
            Stage::Sustain => if op.sustained { 0 } else { op.rr },
            // A modulator holds its level from its key-off (Endou_Opll.md §3.5).
            Stage::Release if !keyed && carrier.is_some() => 0,
            Stage::Release if !keyed => if sus { 5 } else if op.sustained { op.rr } else { 7 },
            Stage::Release => op.rr,
        };
        let rate = self.rate(ch, op, r);
        // Only a percussive tone's rate-7 release steps on the key-off's own update (Endou_Opll.md §3.5).
        let inc = if s.key && !keyed && (op.sustained || sus) { 0 } else { self.step(rate, slot) };
        let mut level = s.level;
        let mut stage = s.stage;
        let mut ended = false;
        if carrier == Some(true) {
            self.slots[slot].phase = 0;
        }
        match stage {
            Stage::Damp => {
                if level >= QUIET {
                    // The attack begins; a carrier restarts its phase, and at rate 60 or more the level is 0 at once [M §3.5].
                    stage = Stage::Attack;
                    ended = true;
                    if carrier.is_none() {
                        self.slots[slot].phase = 0;
                    }
                    if self.rate(ch, op, op.ar) >= 60 {
                        level = 0;
                    }
                } else {
                    level = level.saturating_add(inc).min(SILENT);
                }
            }
            Stage::Attack => {
                let weight = self.attack_weight(rate, slot);
                if rate >= 60 {
                    level = 0;
                } else if weight > 0 && level > 0 {
                    level -= (((level as u32 * weight) >> 4) + 1) as u8;
                }
                if level == 0 {
                    stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                if level >= op.sl << 3 {
                    stage = Stage::Sustain;
                } else {
                    level = level.saturating_add(inc).min(SILENT);
                }
            }
            // A falling envelope at `QUIET` is cut to silence on its next update (Endou_Opll.md §3.5).
            Stage::Sustain | Stage::Release if level >= QUIET => level = SILENT,
            Stage::Sustain | Stage::Release => level = level.saturating_add(inc).min(SILENT),
        }
        self.slots[slot].level = level;
        self.slots[slot].stage = stage;
        ended
    }

    fn phases(&mut self, ops: &[Operator; 18]) {
        for slot in 0..18 {
            let op = ops[slot];
            let inc = self.increment(slot, &op);
            let s = &mut self.slots[slot];
            s.phase = (s.phase + inc) & 0x7FFFF;
        }
        self.step_noise_lfsr();
    }

    /// Steps the maximal-length 23-bit rhythm LFSR (`x^23 + x^9 + 1`, period 2^23 - 1).
    fn step_noise_lfsr(&mut self) {
        const FEEDBACK_TAP_SHIFT: u32 = 23 - 9;
        const MSB_SHIFT: u32 = 22;
        let feedback = (self.noise ^ (self.noise >> FEEDBACK_TAP_SHIFT)) & 1;
        self.noise = (self.noise >> 1) | (feedback << MSB_SHIFT);
    }

    /// The tremolo: its triangle steps every 64 samples between 0 and 105, with no hold at either end [M §3.6].
    fn lfo(&mut self) {
        if self.counter & 63 == 0 {
            (self.am, self.am_down) = Opll::tremolo_step(self.am, self.am_down);
        }
    }

    /// The tremolo's next step: 0 up to 105 and back, a step at each end.
    fn tremolo_step(am: u8, down: bool) -> (u8, bool) {
        if down { (am - 1, am - 1 != 0) } else { (am + 1, am + 1 == 105) }
    }

    /// The tremolo's attenuation for a carrier, and for a modulator, which reads it a sample on (Endou_Opll.md §3.6).
    fn tremolo(&self, slot: usize) -> u32 {
        let ahead = lead(slot) == 1 && self.counter.wrapping_add(1) & 63 == 0;
        let am = if ahead { Opll::tremolo_step(self.am, self.am_down).0 } else { self.am };
        (am >> 3) as u32
    }

    pub fn write_state(&self, w: &mut StateWriter) {
        w.u8("OpllAddress", self.address);
        w.bytes("OpllRegisters", &self.regs);
        w.u32s("OpllPhase", &self.slots.map(|s| s.phase));
        w.bytes("OpllLevel", &self.slots.map(|s| s.level));
        w.bytes("OpllStage", &self.slots.map(|s| s.stage.byte() | (s.key as u8) << 7));
        let out: Vec<u16> = self.slots.iter().flat_map(|s| s.out).map(|v| v as u16).collect();
        w.u16s("OpllOut", &out);
        w.u32("OpllCounter", self.counter);
        w.u8("OpllAm", self.am | (self.am_down as u8) << 7);
        w.u32("OpllNoise", self.noise);
    }

    /// Reads a state; `false` for one no chip could be in.
    pub fn read_state(&mut self, r: &mut StateReader) -> Result<bool, Truncated> {
        let address = r.u8()?;
        let mut regs = [0u8; REGISTERS];
        r.bytes(&mut regs)?;
        let mut phase = [0u32; 18];
        r.u32s(&mut phase)?;
        let mut level = [0u8; 18];
        r.bytes(&mut level)?;
        let mut stage = [0u8; 18];
        r.bytes(&mut stage)?;
        let mut out = [0u16; 36];
        r.u16s(&mut out)?;
        let counter = r.u32()?;
        let am = r.u8()?;
        let noise = r.u32()?;
        if level.iter().any(|&l| l > SILENT) || phase.iter().any(|&p| p > 0x7FFFF) || am & 0x7F > 105 || stage.iter().any(|&s| Stage::of_byte(s & 0x7F).is_none()) {
            return Ok(false);
        }
        self.address = address;
        self.regs = regs;
        for i in 0..18 {
            self.slots[i] = Slot { phase: phase[i], level: level[i], stage: Stage::of_byte(stage[i] & 0x7F).expect("checked"), key: stage[i] & 0x80 != 0, out: [out[2 * i] as i16, out[2 * i + 1] as i16] };
        }
        self.counter = counter;
        self.am = am & 0x7F;
        self.am_down = am & 0x80 != 0;
        self.noise = noise;
        Ok(true)
    }
}

/// An output as it modulates: its lowest bit dropped, so that feedback adds two halves and a carrier takes an even
/// offset [M Endou_Opll.md §3.3].
fn half(out: i16) -> i32 {
    out as i32 >> 1
}

/// What one slot's turn adds to the two output pins over a sample, less what an idle turn adds (2): the magnitude's top
/// eight bits plus one with the sign, on one pin, and the sign alone on the other, so that a quiet negative output is
/// −4 and a quiet positive one 0 [M Endou_Opll.md §3.3, D-19].
pub fn dac(out: i16) -> i32 {
    let m = ((if out < 0 { !out } else { out }) >> 4) as i32 + 1;
    if out < 0 { -m - 1 - 2 } else { m + 1 - 2 }
}

/// An operator's output for a ten-bit phase (wrapped) and an attenuation in 0.375 dB: the log-sine of the phase's
/// quarter, the attenuation added in the same log units, and the exponent back to a 12-bit magnitude with its sign
/// [D "OPLx decapsulated"; Endou_Opll.md §3.3]. The half-wave sine is silent on its negative half [D (III-1-3)].
pub fn operator(phase: i32, attenuation: u32, half: bool) -> i16 {
    if attenuation >= MUTE {
        return 0;
    }
    let p = (phase & 0x3FF) as usize;
    let negative = p & 0x200 != 0;
    if negative && half {
        return !0;
    }
    let q = if p & 0x100 != 0 { !p & 0xFF } else { p & 0xFF };
    let log = LOGSIN[q] as u32 + (attenuation << 4);
    if log >= 0x1000 {
        return if negative { !0 } else { 0 };
    }
    let m = (((EXP[(!log & 0xFF) as usize] as u32 + 1024) << 1) >> (log >> 8)) as i16;
    if negative { !m } else { m }
}

#[cfg(test)]
mod tests;


