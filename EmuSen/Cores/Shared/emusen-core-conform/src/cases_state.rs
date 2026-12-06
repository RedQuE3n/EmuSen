//! Core ABI conformance cases C5-C8, C10, and C11: capabilities, frames, state, determinism, isolation, and error paths.

use std::collections::BTreeSet;

use emusen_native::core::sys::{CreateParams, Event, FileEntry, FrameInfo, caps, status};
use serde_json::Value;

use crate::api;
use crate::digest::{self, Digests};
use crate::{Case, Check, FirstRun, Session, parse, settle_bound};

pub(crate) fn c5(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let m = match s.machine(&s.opts.settings.clone()) {
        Ok(m) => m,
        Err(e) => {
            c.that(false, || e);
            return c.done("C5", "capability honesty");
        }
    };
    if let Err(e) = s.play(&m, 0, 2, false) {
        c.that(false, || e);
        return c.done("C5", "capability honesty");
    }
    let f = &s.lib.f;
    let h = m.h;
    let mi = m.machine_info().ok().and_then(|t| parse(&t));
    let spaces: Vec<i64> = mi.as_ref().and_then(|v| v.get("spaces")?.as_array().map(|a| a.to_vec())).unwrap_or_default().iter().filter_map(|x| x.get("id").and_then(Value::as_i64)).collect();
    let processors = mi.as_ref().and_then(|v| v.get("processors")?.as_array().map(|a| a.len())).unwrap_or(0);
    let mut claim = |bit: u64, name: &str, result: Option<i64>| {
        if s.lib.claims(bit) {
            match result {
                Some(r) => c.that(r >= 0 && r != status::NOT_SUPPORTED as i64, || format!("{name} is claimed and answered {r}")),
                None => c.that(false, || format!("{name} is claimed and not exported")),
            }
        }
    };
    unsafe {
        claim(caps::RESET, "RESET", f.reset.map(|g| g(h) as i64));
        claim(caps::PRESENT, "PRESENT", f.present.map(|g| g(h) as i64));
        claim(caps::SNAPSHOT, "SNAPSHOT", Some((f.state_size)(h, 1)));
        claim(caps::AUDIO_PEEK, "AUDIO_PEEK", f.audio_peek.map(|g| g(h, std::ptr::null_mut(), 0)));
        claim(caps::MUTES, "MUTES", f.set_mutes.map(|g| g(h, 0) as i64));
        claim(caps::AXES, "AXES", f.set_axis.map(|g| g(h, 0, 0, 0.0) as i64));
        claim(caps::SETTINGS, "SETTINGS", f.set_settings.map(|g| g(h, std::ptr::null(), 0) as i64));
        claim(caps::PHASES, "PHASES", f.phases.map(|g| g(h, std::ptr::null_mut(), 0)));
        claim(caps::ROM_PATCHES, "ROM_PATCHES", f.set_rom_patches.map(|g| g(h, std::ptr::null(), 0)));
        claim(caps::CHEAT_POKES, "CHEAT_POKES", f.set_cheat_pokes.map(|g| g(h, std::ptr::null(), 0)));
        claim(caps::SETTING_NOTES, "SETTING_NOTES", f.setting_notes.map(|g| g(h, std::ptr::null_mut(), 0)));
        claim(caps::DEBUG, "DEBUG", f.debug_set.map(|g| g(h, 0, i32::MIN, -1) as i64));
        claim(caps::DEBUG_STACK, "DEBUG_STACK", f.debug_set_stack.map(|g| g(h, std::ptr::null(), 0) as i64));
        claim(caps::TELEMETRY, "TELEMETRY", f.telemetry.map(|g| g(h, std::ptr::null_mut(), 0)));
        if mi.as_ref().and_then(|v| v.get("ports")?.as_array().map(|a| !a.is_empty())).unwrap_or(false) {
            claim(caps::PRESENCE, "PRESENCE", f.set_present.map(|g| g(h, 0, 1) as i64));
        }
        if processors > 0 {
            let mut bus = 0u32;
            claim(caps::DEBUG_TRANSLATE, "DEBUG_TRANSLATE", f.debug_translate.map(|g| g(h, 0, 0, &mut bus) as i64));
            claim(caps::DEBUG_REGISTERS, "DEBUG_REGISTERS", f.debug_registers.map(|g| g(h, 0, std::ptr::null_mut(), 0)));
            if let Some(&space) = spaces.first() {
                claim(caps::DEBUG_DISASSEMBLE, "DEBUG_DISASSEMBLE", f.debug_disassemble.map(|g| g(h, 0, space as u32, 0, 1, std::ptr::null_mut(), 0)));
            }
        }
        let unknown_kind = (f.state_size)(h, 77);
        c.that(unknown_kind == status::NOT_SUPPORTED as i64, || format!("state kind 77 answered {unknown_kind}, not NOT_SUPPORTED"));
        if !s.lib.claims(caps::SNAPSHOT) {
            let k1 = (f.state_size)(h, 1);
            c.that(k1 == status::NOT_SUPPORTED as i64, || format!("the snapshot is not claimed and state kind 1 answered {k1}"));
        }
        let unknown_space = spaces.iter().max().map_or(1000, |m| m + 1000) as u32;
        let sz = (f.space_size)(h, unknown_space);
        c.that(sz < 0, || format!("space {unknown_space}, which machine info does not list, answered size {sz}"));
        let opt = (f.set_options)(h, !1);
        c.that(opt == 0, || format!("set_options with every reserved bit answered {opt}; reserved bits are ignored"));
        let port = (f.set_buttons)(h, 99, 1, 1);
        c.that(port == 0 || port == status::NO_SUCH_PORT, || format!("port 99 answered {port}, neither ignored nor NO_SUCH_PORT"));
    }
    drop(m);
    if s.lib.claims(caps::RESET)
        && let Err(e) = reset_runs_on(s)
    {
        c.that(false, || e);
    }
    match s.lib.create_from(&s.opts.image, &s.opts.settings, &api::slices(&s.opts.files), 1 | 1 << 40, s.lent()) {
        Ok(m) => c.that(m.frame_info().map(|fi| fi.format == 0).unwrap_or(false), || "with an unknown pixel format offered, the picture is not RGBA8888".to_owned()),
        Err((code, _)) => c.that(false, || format!("create refused an unknown pixel-format bit with {code}")),
    }
    c.done("C5", "capability honesty")
}

/// C5's reset button: a machine reset two frames in runs on, and two machines fed and reset alike stay alike
/// (EmuSen_CoreAPI.md §6.2).
fn reset_runs_on(s: &mut Session<'_>) -> Result<(), String> {
    let settings = s.opts.settings.clone();
    let run = |s: &mut Session<'_>| -> Result<(Digests, u64), String> {
        let m = s.machine(&settings)?;
        s.play(&m, 0, 2, false)?;
        let reset = s.lib.f.reset.ok_or("RESET is claimed and not exported")?;
        let r = unsafe { reset(m.h) };
        if r != 0 {
            return Err(format!("reset two frames in answered {r}"));
        }
        let t = s.play(&m, 2, 3, false).map_err(|e| format!("after a reset two frames in: {e}"))?;
        Ok((t.digests, s.state_digest(&m)?))
    };
    let (a, b) = (run(s)?, run(s)?);
    if a != b {
        return Err(format!("two machines reset alike differ after it: {a:?} against {b:?}"));
    }
    Ok(())
}

pub(crate) fn c6(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let frames = s.opts.frames;
    // The run is also C8's first, so it saves its state at C8's middle; a run of one frame has none.
    let mark = (frames >= 2).then_some(frames / 2);
    s.first = None;
    let run = s.machine(&s.opts.settings.clone()).and_then(|m| {
        let t = s.play_marked(&m, 0, frames, false, mark)?;
        if let (Some((first, Ok(middle))), Ok(end)) = (t.mark.clone(), m.save(0)) {
            s.first = Some(FirstRun { frames, first, second: t.since, second_settled: t.since_settled, middle, end: digest::frame_hash(&end), info: m.machine_info().ok() });
        }
        Ok(t)
    });
    match run {
        Ok(t) => {
            for p in t.problems {
                c.that(false, || p);
            }
            c.note(format!("{frames} frames, frames digest {:016X}, audio digest {:016X} over {} samples", t.digests.frames, t.digests.audio, t.digests.samples));
        }
        Err(e) => c.that(false, || e),
    }
    c.done("C6", "the frame")
}

/// C7's evenly spaced save points divide the run into this many parts.
const SAVE_PARTS: u64 = 8;
/// The frames past the settling bound between C7's last save point and the run's end.
const SAVE_TAIL: u64 = 8;

/// C7's save points over `n` frames (EmuSen_CoreAPI.md §28.14): every eighth, and one `settles + SAVE_TAIL` frames
/// before the end, each more than `settles` frames before the next; the middle where the run is too short for either.
pub(crate) fn save_points(n: u64, settles: u64) -> Vec<u64> {
    let near_end = n.saturating_sub(settles + SAVE_TAIL);
    let step = (n / SAVE_PARTS).max(settles + 1);
    let mut points: Vec<u64> = (1..).map(|k| k * step).take_while(|&f| f + settles < near_end).collect();
    if near_end > 0 {
        points.push(near_end);
    }
    if points.is_empty() {
        points.push((n / 2).max(1));
    }
    points
}

pub(crate) fn c7(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let n = s.opts.frames.max(2);
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let settings = s.opts.settings.clone();
        // Machine A runs the whole length and never loads; each point's state is loaded by a machine just made and held to A until the next.
        let a = s.machine(&settings)?;
        let settled = settle_bound(s, n / 2, c);
        let points = save_points(n, s.settles);
        s.size_watch = Some((a.h, a.state_size(0)));
        let mut size_problem = s.play(&a, 0, points[0], false)?.size_problem;
        let mut saved = a.save(0).map_err(|e| format!("frame {}: state_save failed with {e}", points[0]))?;
        let bytes = saved.len();
        let mut x: u32 = 0x9E3779B9;
        for (i, &p) in points.iter().enumerate() {
            let next = points.get(i + 1).copied().unwrap_or(n);
            let b = s.machine(&settings)?;
            let r = b.load(&saved);
            c.that(r == 0, || format!("frame {p}: the state saved there does not load on a machine just made: status {r}"));
            if r == 0 {
                let own = b.save(0).map_err(|e| format!("frame {p}: state_save after the load failed with {e}"))?;
                c.that(b.load(&own) == 0 && b.save(0).ok().as_ref() == Some(&own), || format!("frame {p}: save, load, save is not byte-identical"));
                let random: Vec<u8> = (0..own.len().max(16)).map(|_| {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    x as u8
                }).collect();
                for (what, bad) in [("a truncated state", own[..own.len() / 2].to_vec()), ("a foreign state", random), ("an empty state", Vec::new())] {
                    let r = b.load(&bad);
                    s.statuses.insert(r);
                    c.that(r != 0, || format!("frame {p}: {what} was accepted"));
                    c.that(b.save(0).ok().as_ref() == Some(&own), || format!("frame {p}: {what} was refused but changed the machine"));
                }
                if own.len() > 32 {
                    let mid = 32 + (own.len() - 32) / 2;
                    let tail = own.len().saturating_sub(16).max(32);
                    let mut patterns: Vec<Vec<u8>> = Vec::with_capacity(4);
                    let mut flip = own.clone();
                    for i in [32, mid, own.len() - 1] {
                        flip[i] ^= 0x5A;
                    }
                    patterns.push(flip);
                    for (range, fill) in [(32..own.len().min(48), 0xFFu8), (mid..own.len().min(mid + 16), 0x00u8), (tail..own.len(), 0x80u8)] {
                        let mut buf = own.clone();
                        buf[range].fill(fill);
                        if buf != own {
                            patterns.push(buf);
                        }
                    }
                    for (idx, bad) in patterns.iter().enumerate() {
                        let r = b.load(bad);
                        if r != 0 {
                            s.statuses.insert(r);
                            c.that(b.save(0).ok().as_ref() == Some(&own), || format!("frame {p}: fuzzed state {idx} was refused but changed the machine"));
                        } else {
                            let started = std::time::Instant::now();
                            for step in 0..4 {
                                if started.elapsed() >= std::time::Duration::from_secs(5) {
                                    c.that(false, || format!("frame {p}: accepted fuzzed state {idx} hung during advance step {step}"));
                                    break;
                                }
                                if let Err(code) = b.advance() {
                                    s.statuses.insert(code);
                                    break;
                                }
                            }
                            c.that(b.save(0).is_ok(), || format!("frame {p}: fuzzed state {idx} accepted then state_save failed"));
                            c.that(b.load(&own) == 0 && b.save(0).ok().as_ref() == Some(&own), || format!("frame {p}: clean state failed to reload after fuzzed state {idx}"));
                            let _ = b.drain_audio();
                            let _ = b.events();
                        }
                    }
                }
            }
            let ta = s.play(&a, p, next - p, false)?;
            size_problem = size_problem.or(ta.size_problem);
            let after = a.save(0).map_err(|e| format!("frame {next}: state_save failed with {e}"))?;
            if r == 0 {
                let tb = s.play(&b, p, next - p, false)?;
                let state_same = b.save(0).ok().as_ref() == Some(&after);
                let what = if tb.settled.frames != ta.settled.frames { "pictures" } else if (tb.settled.audio, tb.settled.samples) != (ta.settled.audio, ta.settled.samples) { "sound" } else { "state" };
                c.that(tb.settled == ta.settled && state_same, || format!("frame {p}: a machine just made and given the state saved there did not continue as the machine that saved it and never loaded, its {what} differing by frame {next}: {:?} against {:?}", tb.settled, ta.settled));
            }
            saved = after;
        }
        if let Some(problem) = size_problem {
            c.that(false, || problem);
        }
        if a.has_snapshot() {
            let snap = a.save(1).map_err(|e| format!("the snapshot could not be saved: {e}"))?;
            let full = a.save(0).map_err(|e| format!("state_save failed with {e}"))?;
            s.play(&a, n, 2, false)?;
            c.that(a.load(&snap) == 0, || "the snapshot does not load".to_owned());
            c.that(a.save(0).ok().as_ref() == Some(&full), || "loading the snapshot does not restore the state it was taken from".to_owned());
        }
        let list = points.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
        c.note(format!("state {bytes} bytes; saved at frames {list} of {n} by a machine that never loaded, each loaded by a machine just made and held to it to the next{}", settled.unwrap_or_default()));
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    s.size_watch = None;
    c.done("C7", "state")
}

pub(crate) fn c8(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let n = s.opts.frames.max(2);
    let half = n / 2;
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let settings = s.opts.settings.clone();
        // The first machine's run is C6's where C6 has just made it over the same frames (§28).
        let (a1, mid, a2, a2_settled, end, info) = match s.first.take().filter(|f| f.frames == n) {
            Some(f) => (f.first, f.middle, f.second, f.second_settled, f.end, f.info),
            None => {
                let a = s.machine(&settings)?;
                let a1 = s.play(&a, 0, half, false)?.digests;
                let mid = a.save(0).map_err(|e| format!("state_save failed with {e}"))?;
                let a2 = s.play(&a, half, n - half, false)?;
                (a1, mid, a2.digests, a2.settled, s.state_digest(&a)?, a.machine_info().ok())
            }
        };
        let b = s.machine(&settings)?;
        let b1 = s.play(&b, 0, half, false)?.digests;
        let b2 = s.play(&b, half, n - half, false)?.digests;
        c.that((a1, a2, end) == (b1, b2, s.state_digest(&b)?), || format!("two machines fed alike differ: {a1:?} {a2:?} against {b1:?} {b2:?}"));
        // One machine at a time from here, so that a host that cannot lend holds one copy of the image, not three.
        drop(b);
        let d = s.machine(&settings)?;
        c.that(d.load(&mid) == 0, || "the state at the middle does not load".to_owned());
        let settled = settle_bound(s, n - half, c);
        let d2 = s.play(&d, half, n - half, false)?.settled;
        c.that(d2 == a2_settled && s.state_digest(&d)? == end, || format!("across a save and load at frame {half} the run differs: {d2:?} against {a2_settled:?}"));
        drop(d);
        let neutral = info.and_then(|t| parse(&t)).and_then(|v| v.get("skip_rendering_state_neutral").cloned()) == Some(Value::Bool(true));
        if neutral {
            let e = s.machine(&settings)?;
            s.play(&e, 0, n, true)?;
            c.that(s.state_digest(&e)? == end, || "with rendering skipped on alternate frames the state differs, though skipping is declared state-neutral".to_owned());
        }
        c.note(format!("{n} frames; frames {:016X} {:016X}, audio {:016X} {:016X}, state {end:016X}{}{}", a1.frames, a2.frames, a1.audio, a2.audio, if neutral { "; skipped rendering checked" } else { "" }, settled.unwrap_or_default()));
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    c.done("C8", "determinism")
}

pub(crate) fn c10(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let n = s.opts.frames.min(300).max(2);
    let settings = s.opts.settings.clone();
    let solo = (|| -> Result<(Digests, u64), String> {
        let m = s.machine(&settings)?;
        let t = s.play(&m, 0, n, false)?;
        Ok((t.digests, s.state_digest(&m)?))
    })();
    let solo = match solo {
        Ok(v) => v,
        Err(e) => {
            c.that(false, || e);
            return c.done("C10", "isolation");
        }
    };
    let (lib, opts, script, lends) = (s.lib, s.opts, s.script.clone(), s.lends);
    let results: Vec<Result<(Digests, u64), String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..2)
            .map(|i| {
                let (settings, script) = (settings.clone(), script.clone());
                scope.spawn(move || -> Result<(Digests, u64), String> {
                    let mut own = Session { lib, opts, script, statuses: BTreeSet::new(), observed: false, first: None, settles: 0, size_watch: None, lends };
                    let m = own.machine(&settings)?;
                    let t = own.play(&m, 0, n, false)?;
                    let d = own.state_digest(&m)?;
                    if i == 1 {
                        drop(m);
                    }
                    Ok((t.digests, d))
                })
            })
            .collect();
        let early = s.machine(&settings).ok();
        drop(early);
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("a thread panicked".to_owned()))).collect()
    });
    for (i, r) in results.into_iter().enumerate() {
        match r {
            Ok(v) => c.that(v == solo, || format!("machine {i}, run beside another on its own thread, differs from the solo run: {v:?} against {solo:?}")),
            Err(e) => c.that(false, || e),
        }
    }
    c.note(format!("two machines of {n} frames on two threads, a third created and freed while they ran"));
    c.done("C10", "isolation")
}

pub(crate) fn c11(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let f = &s.lib.f;
    let n = std::ptr::null_mut();
    let null = status::NULL as i64;
    unsafe {
        let calls: Vec<(&str, i64)> = vec![
            ("free", (f.free)(n) as i64),
            ("machine_info", (f.machine_info)(n, std::ptr::null_mut(), 0)),
            ("last_error", (f.last_error)(n, std::ptr::null_mut(), 0)),
            ("advance", (f.advance)(n, std::ptr::null_mut()) as i64),
            ("set_options", (f.set_options)(n, 0) as i64),
            ("frame_count", (f.frame_count)(n)),
            ("events", (f.events)(n, std::ptr::null_mut(), 0, 24)),
            ("frame_info", (f.frame_info)(n, std::ptr::null_mut()) as i64),
            ("frame_copy", (f.frame_copy)(n, std::ptr::null_mut(), 0)),
            ("audio_rate", (f.audio_rate)(n) as i64),
            ("audio_buffered", (f.audio_buffered)(n)),
            ("audio_drain", (f.audio_drain)(n, std::ptr::null_mut(), 0, 0, std::ptr::null_mut())),
            ("set_audio_limit", (f.set_audio_limit)(n, 0) as i64),
            ("set_buttons", (f.set_buttons)(n, 0, 0, 0) as i64),
            ("state_size", (f.state_size)(n, 0)),
            ("state_save", (f.state_save)(n, 0, std::ptr::null_mut(), 0)),
            ("state_load", (f.state_load)(n, std::ptr::null(), 0) as i64),
            ("state_layout", (f.state_layout)(n, 0, std::ptr::null_mut(), 0)),
            ("space_size", (f.space_size)(n, 0)),
            ("space_read", (f.space_read)(n, 0, 0, std::ptr::null_mut(), 0)),
            ("space_write", (f.space_write)(n, 0, 0, std::ptr::null(), 0)),
            ("battery", (f.battery)(n, 0, std::ptr::null_mut(), 0, std::ptr::null_mut())),
            ("battery_saved", (f.battery_saved)(n, 0) as i64),
        ];
        for (name, r) in calls {
            c.that(r == null, || format!("{name} with a null machine answered {r}, not EMUSEN_NULL"));
        }
        let opt_calls: &[(&str, bool, Option<i64>)] = &[
            ("reset", s.lib.claims(caps::RESET), f.reset.map(|g| g(n) as i64)),
            ("present", s.lib.claims(caps::PRESENT), f.present.map(|g| g(n) as i64)),
            ("phases", s.lib.claims(caps::PHASES), f.phases.map(|g| g(n, std::ptr::null_mut(), 0))),
            ("audio_peek", s.lib.claims(caps::AUDIO_PEEK), f.audio_peek.map(|g| g(n, std::ptr::null_mut(), 0))),
            ("set_mutes", s.lib.claims(caps::MUTES), f.set_mutes.map(|g| g(n, 0) as i64)),
            ("set_axis", s.lib.claims(caps::AXES), f.set_axis.map(|g| g(n, 0, 0, 0.0) as i64)),
            ("set_rom_patches", s.lib.claims(caps::ROM_PATCHES), f.set_rom_patches.map(|g| g(n, std::ptr::null(), 0))),
            ("set_cheat_pokes", s.lib.claims(caps::CHEAT_POKES), f.set_cheat_pokes.map(|g| g(n, std::ptr::null(), 0))),
            ("set_settings", s.lib.claims(caps::SETTINGS), f.set_settings.map(|g| g(n, std::ptr::null(), 0) as i64)),
            ("setting_notes", s.lib.claims(caps::SETTING_NOTES), f.setting_notes.map(|g| g(n, std::ptr::null_mut(), 0))),
            ("debug_set", s.lib.claims(caps::DEBUG), f.debug_set.map(|g| g(n, 0, 0, 0) as i64)),
            ("debug_set_stack", s.lib.claims(caps::DEBUG_STACK), f.debug_set_stack.map(|g| g(n, std::ptr::null(), 0) as i64)),
            ("debug_set_breakpoints", s.lib.claims(caps::DEBUG), f.debug_set_breakpoints.map(|g| g(n, 0, std::ptr::null(), 0) as i64)),
            ("debug_set_ranges", s.lib.claims(caps::DEBUG), f.debug_set_ranges.map(|g| g(n, 0, std::ptr::null(), 0) as i64)),
            ("debug_run_frame", s.lib.claims(caps::DEBUG), f.debug_run_frame.map(|g| g(n, 0, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) as i64)),
            ("debug_writes", s.lib.claims(caps::DEBUG), f.debug_writes.map(|g| g(n, std::ptr::null_mut(), 0))),
            ("debug_calls", s.lib.claims(caps::DEBUG), f.debug_calls.map(|g| g(n, std::ptr::null_mut(), 0))),
            ("debug_profile", s.lib.claims(caps::DEBUG), f.debug_profile.map(|g| g(n, std::ptr::null_mut(), 0))),
            ("debug_coverage", s.lib.claims(caps::DEBUG), f.debug_coverage.map(|g| g(n, 0, std::ptr::null_mut(), 0, std::ptr::null_mut()))),
            ("debug_counters", s.lib.claims(caps::DEBUG), f.debug_counters.map(|g| g(n, std::ptr::null_mut(), 0))),
            ("debug_pc", s.lib.claims(caps::DEBUG), f.debug_pc.map(|g| g(n, 0, std::ptr::null_mut()) as i64)),
            ("debug_registers", s.lib.claims(caps::DEBUG_REGISTERS), f.debug_registers.map(|g| g(n, 0, std::ptr::null_mut(), 0))),
            ("debug_disassemble", s.lib.claims(caps::DEBUG_DISASSEMBLE), f.debug_disassemble.map(|g| g(n, 0, 0, 0, 0, std::ptr::null_mut(), 0))),
            ("media_lid", s.lib.claims(caps::MEDIA), f.media_lid.map(|g| g(n, 0, 0) as i64)),
            ("media_insert", s.lib.claims(caps::MEDIA), f.media_insert.map(|g| g(n, 0, std::ptr::null()) as i64)),
            ("debug_reads", s.lib.claims(caps::DEBUG_READS), f.debug_reads.map(|g| g(n, std::ptr::null_mut(), 0))),
            ("frame_device", s.lib.claims(caps::DEVICE_PICTURE), f.frame_device.map(|g| g(n, std::ptr::null_mut()) as i64)),
            ("raw_select", s.lib.claims(caps::RAW_PICTURE), f.raw_select.map(|g| g(n, 0) as i64)),
            ("raw_info", s.lib.claims(caps::RAW_PICTURE), f.raw_info.map(|g| g(n, 0, std::ptr::null_mut()) as i64)),
            ("raw_copy", s.lib.claims(caps::RAW_PICTURE), f.raw_copy.map(|g| g(n, 0, std::ptr::null_mut(), 0))),
            ("telemetry", s.lib.claims(caps::TELEMETRY), f.telemetry.map(|g| g(n, std::ptr::null_mut(), 0))),
            ("set_present", s.lib.claims(caps::PRESENCE), f.set_present.map(|g| g(n, 0, 0) as i64)),
            ("debug_translate", s.lib.claims(caps::DEBUG_TRANSLATE), f.debug_translate.map(|g| g(n, 0, 0, std::ptr::null_mut()) as i64)),
            ("ring_lend", s.lib.claims(caps::DEVICE_RING), f.ring_lend.map(|g| g(n, std::ptr::null()) as i64)),
            ("frame_ring", s.lib.claims(caps::DEVICE_RING), f.frame_ring.map(|g| g(n, std::ptr::null_mut()) as i64)),
            ("debug_set_register", s.lib.claims(caps::DEBUG_SET_REGISTER), f.debug_set_register.map(|g| g(n, 0, 0, 0) as i64)),
            ("debug_disassemble_ex", s.lib.claims(caps::DEBUG_DISASSEMBLE_EX), f.debug_disassemble_ex.map(|g| g(n, 0, 0, 0, 0, 0, std::ptr::null_mut(), 0))),
            ("debug_set_trace", s.lib.claims(caps::DEBUG_TRACE), f.debug_set_trace.map(|g| g(n, 0, 0) as i64)),
            ("debug_trace", s.lib.claims(caps::DEBUG_TRACE), f.debug_trace.map(|g| g(n, std::ptr::null_mut(), 0, 0))),
            ("debug_set_events", s.lib.claims(caps::DEBUG_EVENTS), f.debug_set_events.map(|g| g(n, 0, -1, -1) as i64)),
            ("debug_events", s.lib.claims(caps::DEBUG_EVENTS), f.debug_events.map(|g| g(n, 0, std::ptr::null_mut(), 0, 0))),
            ("debug_raster", s.lib.claims(caps::DEBUG_EVENTS), f.debug_raster.map(|g| g(n, std::ptr::null_mut()) as i64)),
            ("debug_set_cdl", s.lib.claims(caps::DEBUG_CDL), f.debug_set_cdl.map(|g| g(n, 0, 0) as i64)),
            ("debug_cdl_read", s.lib.claims(caps::DEBUG_CDL), f.debug_cdl_read.map(|g| g(n, 0, 0, std::ptr::null_mut(), 0))),
            ("debug_cdl_write", s.lib.claims(caps::DEBUG_CDL), f.debug_cdl_write.map(|g| g(n, 0, 0, std::ptr::null(), 0, 0) as i64)),
        ];
        for &(name, claimed, res) in opt_calls {
            if let Some(r) = res {
                c.that(r == null, || format!("{name} with a null machine answered {r}, not EMUSEN_NULL"));
            } else if claimed {
                c.that(false, || format!("{name} is claimed and not exported"));
            }
        }
        let mut code = 0;
        c.that((f.create)(std::ptr::null(), &mut code).is_null() && code == status::NULL, || format!("create with null params answered status {code}"));
        let whole = (f.info)(std::ptr::null_mut(), 0);
        let mut one = [0u8; 1];
        c.that((f.info)(one.as_mut_ptr(), 1) == whole && whole > 1, || "info with a one-byte buffer does not answer the whole length".to_owned());
    }
    let file = FileEntry { size: FileEntry::SIZE_1_0 as u32, which: 0, data: std::ptr::null(), len: 0, name: std::ptr::null() };
    let small_params = |size: u32, file_size: usize, files: *const FileEntry| -> i32 {
        let p = CreateParams {
            size,
            host_abi_version: emusen_native::core::sys::ABI_VERSION,
            image: s.opts.image.as_ptr(),
            image_len: s.opts.image.len(),
            settings: std::ptr::null(),
            settings_len: 0,
            files,
            file_count: 1,
            file_size,
            pixel_formats: 1,
            error: std::ptr::null_mut(),
            error_len: 0,
            flags: 0,
            device: std::ptr::null(),
            system: std::ptr::null(),
            image_path: std::ptr::null(),
        };
        let mut code = 0;
        let h = unsafe { (s.lib.f.create)(&p, &mut code) };
        if !h.is_null() {
            unsafe { (s.lib.f.free)(h) };
        }
        code
    };
    let short = small_params(80, FileEntry::SIZE_1_0, &file);
    c.that(short == status::BAD_STRUCT, || format!("create_params of 80 bytes answered {short}, not BAD_STRUCT"));
    let short_file = small_params(88, 16, &file);
    c.that(short_file == status::BAD_STRUCT, || format!("a file element of 16 bytes answered {short_file}, not BAD_STRUCT"));
    let null_files = small_params(size_of::<CreateParams>() as u32, FileEntry::SIZE_1_0, std::ptr::null());
    c.that(null_files == status::NULL, || format!("create_params with null files and count=1 answered {null_files}, not EMUSEN_NULL"));
    match s.machine(&s.opts.settings.clone()) {
        Ok(m) => {
            let mut fi = FrameInfo { size: 48, ..FrameInfo::default() };
            let r = unsafe { (s.lib.f.frame_info)(m.h, &mut fi) };
            c.that(r == status::BAD_STRUCT, || format!("frame_info of 48 bytes answered {r}, not BAD_STRUCT"));
            let mut ev = [Event::default(); 2];
            let r = unsafe { (s.lib.f.events)(m.h, ev.as_mut_ptr(), 2, 16) };
            c.that(r == status::BAD_STRUCT as i64, || format!("events of 16 bytes answered {r}, not BAD_STRUCT"));
            if let Some(insert) = s.lib.f.media_insert {
                let null_media = emusen_native::core::sys::Media {
                    size: size_of::<emusen_native::core::sys::Media>() as u32,
                    flags: 0,
                    image: std::ptr::null(),
                    image_len: 0,
                    files: std::ptr::null(),
                    file_count: 1,
                    file_size: FileEntry::SIZE_1_0,
                    image_path: std::ptr::null(),
                };
                let r = unsafe { insert(m.h, 0, &null_media) };
                c.that(r == status::NULL, || format!("media_insert with null files and count=1 answered {r}, not EMUSEN_NULL"));
                let short_media = emusen_native::core::sys::Media { files: &file, file_size: 16, ..null_media };
                let r = unsafe { insert(m.h, 0, &short_media) };
                c.that(r == status::BAD_STRUCT, || format!("media_insert with file_size=16 answered {r}, not BAD_STRUCT"));
            }
            if s.lib.claims(caps::DEBUG_TRACE) {
                let r = m.debug_trace_sized(1, 64);
                c.that(r == status::BAD_STRUCT as i64, || format!("debug_trace with record_size=64 answered {r}, not BAD_STRUCT"));
            }
            if s.lib.claims(caps::DEBUG_EVENTS) {
                let r = m.debug_events_sized(0, 1, 16);
                c.that(r == status::BAD_STRUCT as i64, || format!("debug_events with event_size=16 answered {r}, not BAD_STRUCT"));
                let (r, _) = m.debug_raster_sized(16);
                c.that(r == status::BAD_STRUCT, || format!("debug_raster of 16 bytes answered {r}, not BAD_STRUCT"));
            }
        }
        Err(e) => c.that(false, || e),
    }
    let returned: Vec<i32> = s.statuses.iter().copied().filter(|&x| x < 0).collect();
    for code in &returned {
        c.that(s.lib.words(*code).is_some(), || format!("status_text has no words for {code}, which the core returned"));
    }
    c.note(format!("status_text answered for every code returned: {returned:?}"));
    c.done("C11", "error paths")
}
