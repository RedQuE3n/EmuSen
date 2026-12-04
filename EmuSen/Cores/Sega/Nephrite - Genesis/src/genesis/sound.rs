//! The Genesis's sound: the YM2612 (`ym2612.rs`) and the PSG in the VDP (Beryl's SN76489, Sega's variant), each
//! caught up when it is touched and at the frame's end, each resampled to the output rate by its own step synthesiser
//! (emusen-native's `steps`), the two summed and put through the model's output circuit. The mix's levels and the
//! circuits are measured on recordings of consoles (Nephrite_Native.md §28, Nephrite_Disputes.md D-27).

use emusen_native::steps::Steps;
use emusen_native::{StateReader, StateWriter, Truncated};
use beryl_sn76489::{Sn76489, Variant};

use crate::genesis::ym2612::Ym2612;

/// Master clocks a PSG clock: the Z80's clock, over 16 inside the chip.
pub(in crate::genesis) const PSG_CLOCK: u64 = 15 * 16;
/// The output rate.
pub const RATE: u32 = 48_000;
/// The output's units for one step of the YM2612's nine-bit output, and the PSG's level against it: a PSG channel at
/// full volume, 8,192 from the chip, is 0.324 of the DAC's whole swing of 512 steps, as seven model 1 consoles have
/// it (Nephrite_Disputes.md D-27).
pub(in crate::genesis) const FM_GAIN: i32 = 16;
pub(in crate::genesis) const PSG_GAIN: (i32, i32) = (81, 250);
/// The YM2612's pins carry each channel for a part of its sixth of the sample, not a held level, so the band has its
/// samples at full strength where a held sample droops by 2.1 dB at 20 kHz. The synthesiser holds each sample, which
/// keeps its images down; these seven taps at the output rate, the centre's and three each side in 24-bit fractions,
/// undo the hold's droop to 0.08 dB up to 20 kHz (D-27).
pub(in crate::genesis) const UNHOLD: [i64; 4] = [18_804_106, -1_231_811, 289_733, -71_367];

/// A model's output circuit as a filter at the output rate, its coefficients in 24-bit fractions: two low-pass
/// sections, each `(b0 + b1 z^-1 + b2 z^-2) / (1 - a1 z^-1 - a2 z^-2)` as `[b0, b1, b2, a1, a2]`, fitted to the
/// analogue ones' magnitudes up to 20 kHz, and the pole of the coupling's first-order high-pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Circuit {
    pub(in crate::genesis) sections: [[i64; 5]; 2],
    pub(in crate::genesis) high_pass: i64,
}

const THROUGH: [i64; 5] = [1 << 24, 0, 0, 0, 0];

impl Circuit {
    /// Model 1, boards VA3 to VA6.5: a first-order low-pass at 3,216 Hz and a high-pass at 23 Hz, as seven consoles'
    /// recordings have them (D-27).
    pub(crate) const MODEL1: Circuit = Circuit { sections: [[5_015_895, 2_578_393, 162_973, 5_223_622, 3_796_332], THROUGH], high_pass: 16_726_781 };
    /// Model 2, boards VA0 to VA1.8, whose YM3438 is in the main chip: a second-order low-pass at 5,805 Hz with a Q
    /// of 1.16, a first-order one at 4,111 Hz and a high-pass at 16 Hz, the nearest a filter comes to four recordings
    /// of an amplifier that also distorts (D-27).
    pub(crate) const MODEL2: Circuit = Circuit {
        sections: [[-266_812, 5_006_049, 1_993_670, 18_750_050, -8_705_742], [6_080_632, 3_145_731, 200_960, 3_932_671, 3_417_222]],
        high_pass: 16_742_115,
    };
    /// No circuit: the mix as it is.
    pub const FLAT: Circuit = Circuit { sections: [THROUGH, THROUGH], high_pass: 1 << 24 };
}

/// One side's place in a circuit: each section's last two inputs and outputs and the high-pass's last input and
/// output, in 256ths of an output unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Side {
    x: [[i64; 2]; 2],
    y: [[i64; 2]; 2],
    high: [i64; 2],
}

impl Side {
    fn step(&mut self, c: &Circuit, x: i32) -> i16 {
        let mut v = (x as i64) << 8;
        for (k, s) in c.sections.iter().enumerate() {
            let sum = (s[0] as i128)
                .saturating_mul(v as i128)
                .saturating_add((s[1] as i128).saturating_mul(self.x[k][0] as i128))
                .saturating_add((s[2] as i128).saturating_mul(self.x[k][1] as i128))
                .saturating_add((s[3] as i128).saturating_mul(self.y[k][0] as i128))
                .saturating_add((s[4] as i128).saturating_mul(self.y[k][1] as i128));
            let y = (sum >> 24).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
            (self.x[k], self.y[k]) = ([v, self.x[k][0]], [y, self.y[k][0]]);
            v = y;
        }
        let diff = (self.high[1] as i128).saturating_add(v as i128).saturating_sub(self.high[0] as i128);
        let h = ((c.high_pass as i128).saturating_mul(diff) >> 24).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        self.high = [v, h];
        (h >> 8).clamp(-32768, 32767) as i16
    }
}

/// Non-serialized host-muted mix pipeline kept parallel to hardware audio when `mutes != 0`.
#[derive(Clone)]
struct MutedMix {
    fm_steps: Steps,
    psg_steps: Steps,
    fm_out: Vec<[i32; 2]>,
    fm_line: [[i32; 2]; 7],
    psg_line: [[i32; 2]; 3],
    sides: [Side; 2],
}

#[derive(Clone)]
pub struct Sound {
    pub ym: Ym2612,
    pub(in crate::genesis) psg: Sn76489,
    /// The master clock the PSG has reached, on its clock's boundaries.
    pub(in crate::genesis) psg_time: u64,
    fm_steps: Steps,
    psg_steps: Steps,
    fm_out: Vec<[i32; 2]>,
    extra_out: Vec<[i32; 2]>,
    /// The latest master clock an access or a frame's end has brought the sound to: the Z80 runs up to an
    /// instruction past the 68000's clock, and an access from behind it is taken as made then.
    pub(in crate::genesis) time: u64,
    /// The FM stream's last seven samples at the output rate, and the PSG's last three, waiting beside them.
    fm_line: [[i32; 2]; 7],
    psg_line: [[i32; 2]; 3],
    /// The model's output circuit, and each side's place in it.
    pub circuit: Circuit,
    sides: [Side; 2],
    /// Host channel mute mask (bits 0..=5 YM2612, bits 6..=9 PSG); never serialized.
    pub mutes: u32,
    mutes_dirty: bool,
    muted: Option<Box<MutedMix>>,
}

/// Computes Genesis PSG output with bits 0..=3 muted channels zeroed.
fn genesis_psg_level(psg: &Sn76489, psg_mutes: u32) -> [i32; 2] {
    if psg_mutes == 0 {
        let out = psg.output();
        return [psg_level(out[0]), psg_level(out[1])];
    }
    let lv = psg.levels();
    let sum: i32 = lv.iter().enumerate().filter(|&(ch, _)| psg_mutes & (1 << ch) == 0).map(|(_, &v)| v).sum();
    let scaled = psg_level(sum);
    [scaled, scaled]
}

/// Resamples one pair of FM and PSG step streams through the model output circuit.
#[allow(clippy::too_many_arguments)]
fn mix_steps(
    t: u64,
    fm_steps: &mut Steps,
    psg_steps: &mut Steps,
    fm_out: &mut Vec<[i32; 2]>,
    extra_out: &[[i32; 2]],
    circuit: Circuit,
    sides: &mut [Side; 2],
    fm_line: &mut [[i32; 2]; 7],
    psg_line: &mut [[i32; 2]; 3],
    mut out: impl FnMut(i16, i16),
) {
    fm_out.clear();
    fm_steps.take(t, |l, r| fm_out.push([l, r]));
    let mut i = 0;
    psg_steps.take(t, |l, r| {
        fm_line.rotate_left(1);
        fm_line[6] = fm_out.get(i).copied().unwrap_or([0, 0]);
        i += 1;
        let unheld = |side: usize| {
            let f = |k: usize| fm_line[k][side] as i64;
            ((UNHOLD[0] * f(3) + UNHOLD[1] * (f(2) + f(4)) + UNHOLD[2] * (f(1) + f(5)) + UNHOLD[3] * (f(0) + f(6))) >> 24) as i32
        };
        let psg = psg_line[0];
        psg_line.rotate_left(1);
        psg_line[2] = [l, r];
        let (l, r) = (sides[0].step(&circuit, unheld(0).saturating_add(psg[0])), sides[1].step(&circuit, unheld(1).saturating_add(psg[1])));
        match extra_out.get(i - 1) {
            Some(&[a, b]) => out((l as i32).saturating_add(a).clamp(-32768, 32767) as i16, (r as i32).saturating_add(b).clamp(-32768, 32767) as i16),
            None => out(l, r),
        }
    });
    debug_assert_eq!(i, fm_out.len(), "both synthesisers finish the same samples");
}

impl Sound {
    /// The sound of a board whose master clock is `num / den` Hz: a model 1's discrete YM2612 and circuit, or a model
    /// 2's YM3438 and circuit.
    pub(in crate::genesis) fn new(num: u64, den: u64, model1: bool) -> Sound {
        Sound {
            circuit: if model1 { Circuit::MODEL1 } else { Circuit::MODEL2 },
            sides: [Side::default(); 2],
            ym: Ym2612::new(model1),
            psg: Sn76489::new(Variant::SEGA),
            psg_time: 0,
            fm_steps: Steps::new(num, den, RATE),
            psg_steps: Steps::new(num, den, RATE),
            fm_out: Vec::new(),
            extra_out: Vec::new(),
            time: 0,
            fm_line: [[0; 2]; 7],
            psg_line: [[0; 2]; 3],
            mutes: 0,
            mutes_dirty: false,
            muted: None,
        }
    }

    fn snapshot_muted(&self) -> Box<MutedMix> {
        Box::new(MutedMix {
            fm_steps: self.fm_steps.clone(),
            psg_steps: self.psg_steps.clone(),
            fm_out: Vec::new(),
            fm_line: self.fm_line,
            psg_line: self.psg_line,
            sides: self.sides,
        })
    }

    /// Updates host channel mute mask without touching serialized chip state.
    pub fn set_mutes(&mut self, mask: u32) {
        if self.mutes == mask {
            return;
        }
        self.mutes = mask;
        if mask == 0 {
            self.muted = None;
            self.mutes_dirty = false;
        } else {
            if self.muted.is_none() {
                self.muted = Some(self.snapshot_muted());
            }
            self.mutes_dirty = true;
        }
    }

    fn now(&mut self, t: u64) -> u64 {
        self.time = self.time.max(t);
        self.time
    }

    /// The YM2612 up to `t`: each sample's sum over the rest level, held until the next.
    pub(in crate::genesis) fn run_ym(&mut self, t: u64) {
        let rest = self.ym.rest();
        if let Some(m) = self.muted.as_deref_mut() {
            let (steps, m_steps, fm_mutes) = (&mut self.fm_steps, &mut m.fm_steps, self.mutes & 0x3F);
            self.ym.run_both(t, fm_mutes, |at, raw, mut_out| {
                steps.set(at, [(raw[0] - rest) * FM_GAIN, (raw[1] - rest) * FM_GAIN]);
                m_steps.set(at, [(mut_out[0] - rest) * FM_GAIN, (mut_out[1] - rest) * FM_GAIN]);
            });
        } else {
            let steps = &mut self.fm_steps;
            self.ym.run(t, |at, out| steps.set(at, [(out[0] - rest) * FM_GAIN, (out[1] - rest) * FM_GAIN]));
        }
    }

    /// The PSG up to the last of its clocks at or before `t`.
    pub(in crate::genesis) fn run_psg(&mut self, t: u64) {
        let psg_mutes = (self.mutes >> 6) & 0x0F;
        if std::mem::take(&mut self.mutes_dirty) {
            if let Some(m) = self.muted.as_deref_mut() {
                let at = self.psg_time.min(t);
                m.psg_steps.set(at, genesis_psg_level(&self.psg, psg_mutes));
            }
        }
        if t <= self.psg_time {
            return;
        }
        let ticks = ((t - self.psg_time) / PSG_CLOCK) as u32;
        let (start, steps) = (self.psg_time, &mut self.psg_steps);
        if let Some(m) = self.muted.as_deref_mut() {
            let mut last_raw = self.psg.output();
            let mut last_mut = genesis_psg_level(&self.psg, psg_mutes);
            for k in 1..=ticks {
                self.psg.tick();
                let at = start + k as u64 * PSG_CLOCK;
                let raw = self.psg.output();
                if raw != last_raw {
                    steps.set(at, [psg_level(raw[0]), psg_level(raw[1])]);
                    last_raw = raw;
                }
                let cur = genesis_psg_level(&self.psg, psg_mutes);
                if cur != last_mut {
                    m.psg_steps.set(at, cur);
                    last_mut = cur;
                }
            }
        } else {
            self.psg.advance(ticks, |k, out| steps.set(start + k as u64 * PSG_CLOCK, [psg_level(out[0]), psg_level(out[1])]));
        }
        self.psg_time += ticks as u64 * PSG_CLOCK;
    }

    /// A write takes effect at once: a level it changes is the output from `t`, after the PSG's last clock.
    pub(in crate::genesis) fn psg_write(&mut self, v: u8, t: u64) {
        let t = self.now(t);
        self.run_psg(t);
        self.psg.write(v);
        let out = self.psg.output();
        self.psg_steps.set(t, [psg_level(out[0]), psg_level(out[1])]);
        if let Some(m) = self.muted.as_deref_mut() {
            let psg_mutes = (self.mutes >> 6) & 0x0F;
            m.psg_steps.set(t, genesis_psg_level(&self.psg, psg_mutes));
        }
    }

    pub(in crate::genesis) fn ym_write(&mut self, port: u16, v: u8, t: u64) {
        let t = self.now(t);
        self.run_ym(t);
        self.ym.write(port, v, t);
    }

    /// The reset line the YM2612 shares with the Z80, changed at `t`.
    pub(in crate::genesis) fn ym_reset(&mut self, held: bool, t: u64) {
        let t = self.now(t);
        self.run_ym(t);
        let rest = self.ym.rest();
        if let Some(m) = self.muted.as_deref_mut() {
            let (steps, m_steps, fm_mutes) = (&mut self.fm_steps, &mut m.fm_steps, self.mutes & 0x3F);
            self.ym.flush_both(t, fm_mutes, |at, raw, mut_out| {
                steps.set(at, [(raw[0] - rest) * FM_GAIN, (raw[1] - rest) * FM_GAIN]);
                m_steps.set(at, [(mut_out[0] - rest) * FM_GAIN, (mut_out[1] - rest) * FM_GAIN]);
            });
        } else {
            let steps = &mut self.fm_steps;
            self.ym.flush(t, |at, out| steps.set(at, [(out[0] - rest) * FM_GAIN, (out[1] - rest) * FM_GAIN]));
        }
        self.ym.reset_line(held, t);
    }

    pub(in crate::genesis) fn ym_read(&mut self, port: u16, t: u64) -> u8 {
        let t = self.now(t);
        self.run_ym(t);
        self.ym.read(port, t)
    }

    /// Both chips up to `t`, and every finished sample, the two sources summed and put through the circuit.
    #[cfg(test)]
    pub(in crate::genesis) fn take(&mut self, t: u64, out: impl FnMut(i16, i16)) {
        self.take_with(t, None, out);
    }

    /// The same with a third source beside the console's output, the Sega CD's CD-DA, synthesised at the same clock and
    /// added after the circuit, which it does not pass through.
    pub(crate) fn take_with(&mut self, t: u64, mut extra: Option<&mut Steps>, out: impl FnMut(i16, i16)) {
        let t = self.now(t);
        self.run_ym(t);
        self.run_psg(t);
        self.extra_out.clear();
        if let Some(e) = extra.as_deref_mut() {
            e.take(t, |l, r| self.extra_out.push([l, r]));
        }
        if let Some(m) = self.muted.as_deref_mut() {
            mix_steps(t, &mut self.fm_steps, &mut self.psg_steps, &mut self.fm_out, &self.extra_out, self.circuit, &mut self.sides, &mut self.fm_line, &mut self.psg_line, |_, _| {});
            mix_steps(t, &mut m.fm_steps, &mut m.psg_steps, &mut m.fm_out, &self.extra_out, self.circuit, &mut m.sides, &mut m.fm_line, &mut m.psg_line, out);
        } else {
            mix_steps(t, &mut self.fm_steps, &mut self.psg_steps, &mut self.fm_out, &self.extra_out, self.circuit, &mut self.sides, &mut self.fm_line, &mut self.psg_line, out);
        }
    }

    pub(in crate::genesis) fn write_state(&self, w: &mut StateWriter) {
        self.ym.write_state(w);
        self.psg.write_state(w);
        w.u64s("PsgTimeAndTime", &[self.psg_time, self.time]);
        let lines: Vec<i32> = self.fm_line.iter().chain(&self.psg_line).flatten().copied().collect();
        w.i32s("Lines", &lines);
        self.fm_steps.write_state(w);
        self.psg_steps.write_state(w);
        let c = &self.circuit;
        let circuit: Vec<u64> = c.sections.iter().flatten().chain([&c.high_pass]).map(|&v| v as u64).collect();
        w.u64s("Circuit", &circuit);
        let sides: Vec<u64> = self.sides.iter().flat_map(|s| s.x.iter().chain(&s.y).flatten().chain(&s.high).copied().collect::<Vec<_>>()).map(|v| v as u64).collect();
        w.u64s("CircuitSides", &sides);
    }

    pub(in crate::genesis) fn read_state(&mut self, r: &mut StateReader) -> Result<(), Truncated> {
        self.ym.read_state(r)?;
        self.psg.read_state(r)?;
        let mut t = [0u64; 2];
        r.u64s(&mut t)?;
        (self.psg_time, self.time) = (t[0], t[1]);
        let mut lines = [0i32; 20];
        r.i32s(&mut lines)?;
        for (k, pair) in lines.chunks(2).enumerate() {
            *if k < 7 { &mut self.fm_line[k] } else { &mut self.psg_line[k - 7] } = [pair[0], pair[1]];
        }
        self.fm_steps.read_state(r)?;
        self.psg_steps.read_state(r)?;
        let mut c = [0u64; 11];
        r.u64s(&mut c)?;
        let c = c.map(|v| v as i64);
        self.circuit = Circuit { sections: [0, 5].map(|k| std::array::from_fn(|i| c[k + i])), high_pass: c[10] };
        let mut v = [0u64; 20];
        r.u64s(&mut v)?;
        let v = v.map(|x| x as i64);
        let pair = |k: usize| [v[k], v[k + 1]];
        self.sides = [0, 10].map(|k| Side { x: [pair(k), pair(k + 2)], y: [pair(k + 4), pair(k + 6)], high: pair(k + 8) });
        if self.mutes != 0 {
            self.muted = Some(self.snapshot_muted());
            self.mutes_dirty = true;
        } else {
            self.muted = None;
            self.mutes_dirty = false;
        }
        Ok(())
    }
}

/// The PSG's level in the output's units.
fn psg_level(chip: i32) -> i32 {
    chip * PSG_GAIN.0 / PSG_GAIN.1
}

#[cfg(test)]
mod tests {
    use super::*;

    const NTSC: (u64, u64) = (4_725_000_000, 88);

    /// The frequency of the strongest of a few candidates, by their amplitudes in `x` at 48 kHz.
    fn amplitude(x: &[f64], f: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, &v) in x.iter().enumerate() {
            let a = 2.0 * std::f64::consts::PI * f * n as f64 / RATE as f64;
            re += v * a.cos();
            im += v * a.sin();
        }
        2.0 * (re * re + im * im).sqrt() / x.len() as f64
    }

    /// A PSG tone of half-period $0FE is the Z80's clock over 16 × 2 × 254, 440.4 Hz on NTSC, in the output.
    #[test]
    fn a_psg_tone_comes_out_at_its_frequency() {
        let mut s = Sound::new(NTSC.0, NTSC.1, true);
        for v in [0x8E, 0x0F, 0x90] {
            s.psg_write(v, 0);
        }
        let mut left = Vec::new();
        let second = NTSC.0 / NTSC.1;
        s.take(second, |l, _| left.push(l as f64));
        let mean = left.iter().sum::<f64>() / left.len() as f64;
        let x: Vec<f64> = left.iter().map(|v| v - mean).collect();
        let f = 3_579_545.454_5 / 16.0 / 2.0 / 254.0;
        let at = amplitude(&x, f);
        assert!(at > psg_level(8192) as f64 * 0.6, "{at} at {f} Hz");
        assert!(amplitude(&x, f * 1.05) < at * 0.05);
    }

    /// The Z80's write after the 68000's clock, then the frame's end at that earlier clock: both synthesisers finish
    /// the same samples, the frame ending where the write was.
    #[test]
    fn an_access_ahead_of_the_frames_end_moves_the_end_with_it() {
        let mut s = Sound::new(NTSC.0, NTSC.1, true);
        s.ym_write(0, 0x2B, 50_000);
        s.psg_write(0x90, 60_000);
        let mut n = 0;
        s.take(40_000, |_, _| n += 1);
        let mut more = 0;
        s.take(100_000, |_, _| more += 1);
        assert_eq!((n > 0, s.time), (true, 100_000));
        assert!(more > 0);
    }

    /// The DAC at 254 and a PSG channel at full volume, before any circuit: the DAC's pulses come to its level over
    /// the rest (to within the synthesiser's ripple) and the PSG's 0.324 of the DAC's swing is added, on either chip.
    #[test]
    fn the_dac_and_the_psg_add() {
        for model1 in [true, false] {
            let mut s = Sound::new(NTSC.0, NTSC.1, model1);
            s.circuit = Circuit::FLAT;
            for (a, v) in [(0x2B, 0x80), (0x2A, 0xFF)] {
                s.ym_write(0, a, 0);
                s.ym_write(1, v, 0);
            }
            s.psg_write(0x81, 0);
            s.psg_write(0x00, 0);
            s.psg_write(0x90, 0);
            let mut last = (0, 0);
            s.take(200_000, |l, r| last = (l, r));
            let want = 254 * FM_GAIN + psg_level(8192);
            assert_eq!(psg_level(8192), 2654);
            assert!((last.0 as i32 - want).abs() <= 16 && last.0 == last.1, "{last:?} for {want}, model 1 {model1}");
        }
    }

    /// Each circuit's digital filter against the analogue one it stands for, by a sine through one side: the model
    /// 1's first-order low-pass at 3,216 Hz and high-pass at 23 Hz; the model 2's second-order low-pass at 5,805 Hz
    /// with a Q of 1.16, first-order one at 4,111 Hz and high-pass at 16 Hz; each to a tenth of a decibel up to 8 kHz
    /// and three tenths above.
    #[test]
    fn the_circuits_follow_their_analogue_responses() {
        let level = |c: &Circuit, f: f64| {
            let mut side = Side::default();
            let x: Vec<f64> = (0..48_000).map(|n| side.step(c, (8000.0 * (2.0 * std::f64::consts::PI * f * n as f64 / RATE as f64).sin()) as i32) as f64).collect();
            20.0 * (amplitude(&x[24_000..], f) / 8000.0).log10()
        };
        for f in [50.0, 100.0, 1000.0, 3216.0, 8000.0, 16_000.0, 20_000.0] {
            let one = -10.0 * (1.0 + (f / 3216.0f64).powi(2)).log10() - 10.0 * (1.0 + (23.0 / f).powi(2)).log10();
            let w = f / 5805.0f64;
            let two = -10.0 * ((1.0 - w * w).powi(2) + (w / 1.16).powi(2)).log10() - 10.0 * (1.0 + (f / 4111.0f64).powi(2)).log10() - 10.0 * (1.0 + (16.0 / f).powi(2)).log10();
            let tolerance = if f > 8000.0 { 0.3 } else { 0.1 };
            assert!((level(&Circuit::MODEL1, f) - one).abs() < tolerance, "model 1 at {f}: {} for {one}", level(&Circuit::MODEL1, f));
            assert!((level(&Circuit::MODEL2, f) - two).abs() < tolerance, "model 2 at {f}: {} for {two}", level(&Circuit::MODEL2, f));
        }
        assert!(level(&Circuit::FLAT, 1000.0).abs() < 0.01);
    }

    /// The seven taps undo the droop of a sample held for one of the YM2612's 53,267 Hz samples, to a tenth of a
    /// decibel up to 20 kHz.
    #[test]
    fn the_unhold_taps_undo_a_held_samples_droop() {
        let fs = 53_693_175.0 / 7.0 / 144.0;
        for f in [100.0f64, 1000.0, 5000.0, 10_000.0, 15_000.0, 20_000.0] {
            let w = 2.0 * std::f64::consts::PI * f / RATE as f64;
            let taps = (UNHOLD[0] as f64 + 2.0 * (1..4).map(|k| UNHOLD[k] as f64 * (k as f64 * w).cos()).sum::<f64>()) / (1 << 24) as f64;
            let x = std::f64::consts::PI * f / fs;
            let droop = x.sin() / x;
            assert!((20.0 * (taps * droop).log10()).abs() < 0.1, "{f} Hz: {}", 20.0 * (taps * droop).log10());
        }
    }
}
