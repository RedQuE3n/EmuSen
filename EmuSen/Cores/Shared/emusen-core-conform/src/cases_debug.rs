//! Core ABI conformance cases C9 and C12-C15: exact settings, skew, concurrency, descriptors, and debug.

use std::collections::BTreeSet;

use emusen_native::core::flags;
use emusen_native::core::sys::{caps, status};
use emusen_native::debug::{flag, range, run as runflag, stop};
use serde_json::Value;

use crate::api::{self, Lib, Machine};
use crate::cases_media::battery_kind;
use crate::cases_state::{c6, c7, c8};
use crate::digest::{self, Digests};
use crate::{Case, Check, Session, parse, strs};

/// A run of up to 300 frames from a fresh machine: its digests and its state's.
fn solo(s: &mut Session<'_>, settings: &str, frames: u64) -> Result<(Digests, u64), String> {
    let m = s.machine(settings)?;
    let t = s.play(&m, 0, frames, false)?;
    Ok((t.digests, s.state_digest(&m)?))
}

/// The values a setting's domain is sampled at: both of a switch's, each choice, a count's bounds and middle.
fn sampled_values(setting: &Value) -> Vec<String> {
    let get = |k: &str| setting.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    match get("kind").as_str() {
        "switch" => vec!["true".into(), "false".into()],
        "choice" => setting.get("choices").and_then(Value::as_array).into_iter().flatten().filter_map(|c| c.get("value").and_then(Value::as_str).map(str::to_owned)).collect(),
        "count" => {
            let (lo, hi) = (setting.get("min").and_then(Value::as_i64).unwrap_or(0), setting.get("max").and_then(Value::as_i64).unwrap_or(0));
            let mut v = vec![lo, (lo + hi) / 2, hi];
            v.dedup();
            v.into_iter().map(|n| n.to_string()).collect()
        }
        _ => Vec::new(),
    }
}

pub(crate) fn c9(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let list = s.lib.settings().ok().and_then(|t| parse(&t)).and_then(|v| v.as_array().map(|a| a.to_vec())).unwrap_or_default();
    let exact: Vec<&Value> = list.iter().filter(|x| x.get("effect").and_then(Value::as_str) == Some("exact")).collect();
    if exact.is_empty() {
        c.note("no setting declares effect exact");
        return c.done("C9", "exact settings");
    }
    let frames = s.opts.frames.min(300);
    let base = match solo(s, "", frames) {
        Ok(v) => v,
        Err(e) => {
            c.that(false, || e);
            return c.done("C9", "exact settings");
        }
    };
    let mut runs = 0;
    for setting in exact {
        let key = setting.get("key").and_then(Value::as_str).unwrap_or("").to_owned();
        let default = setting.get("default").and_then(Value::as_str).unwrap_or("").to_owned();
        for value in sampled_values(setting).into_iter().filter(|v| *v != default) {
            runs += 1;
            match solo(s, &format!("{key}={value}"), frames) {
                Ok(v) => c.that(v == base, || format!("{key}={value} is declared exact and changes the output over {frames} frames: {v:?} against the default's {base:?}")),
                Err(e) => c.that(false, || format!("{key}={value}: {e}")),
            }
        }
    }
    c.note(format!("{runs} values of exact settings against the defaults over {frames} frames"));
    c.done("C9", "exact settings")
}

pub(crate) fn c12(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let lends = s.lends;
    for (minor, pad, what) in [(0u32, 0usize, "a host of minor 0 with version 1.0's struct sizes, its create params 88 bytes"), (99, 32, "a host of minor 99 whose structs are 32 bytes longer")] {
        s.lib.set_host(minor, pad);
        // A host of 1.0 has no flags to lend with, so its machines copy the image as such a host's do.
        s.lends = lends && minor >= 3;
        let before = s.lib.canaries_broken.load(std::sync::atomic::Ordering::Relaxed);
        let cases = [c6(s), c7(s), c8(s)];
        let damaged = s.lib.canaries_broken.load(std::sync::atomic::Ordering::Relaxed) - before;
        for case in &cases {
            c.that(case.passed, || format!("{what}: {} fails: {}", case.id, case.evidence.first().cloned().unwrap_or_default()));
        }
        c.that(damaged == 0, || format!("{what}: the core wrote {damaged} bytes past the structs' version 1.0 size"));
        if cases.iter().all(|x| x.passed) && damaged == 0 {
            c.note(format!("{what}: C6, C7 and C8 pass, no canary touched"));
        }
    }
    s.lib.set_host(0, 0);
    s.lends = lends;
    c.done("C12", "skew")
}

pub(crate) fn c13(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let lib = s.lib;
    let image = s.opts.image.clone();
    let firmware = |lib: &Lib| api::text(|o, l| unsafe { (lib.f.firmware_for)(image.as_ptr(), image.len(), o, l) });
    let codes = [status::NULL, status::FOREIGN, status::NOT_SUPPORTED, status::BAD_STRUCT];
    let answers = |lib: &Lib| (unsafe { (lib.f.abi_version)() }, lib.capabilities(), lib.info(), lib.settings(), firmware(lib), codes.map(|x| lib.words(x)));
    let reference = answers(lib);
    let frames = s.opts.frames.min(300);
    let alone = solo(s, &s.opts.settings.clone(), frames);
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    let stop = AtomicBool::new(false);
    // Rounds made by all four threads, so that the run starts only once each is calling and ends only once each has called beside it.
    let (started, rounds) = (AtomicU64::new(0), AtomicU64::new(0));
    let (beside, mismatches, calls) = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let (mut wrong, mut n) = (Vec::new(), 0u64);
                    started.fetch_add(1, Ordering::Relaxed);
                    while !stop.load(Ordering::Relaxed) {
                        let got = answers(lib);
                        let mut drain = vec![0u8; 1 << 16];
                        unsafe { (lib.f.log_drain)(std::ptr::null_mut(), drain.as_mut_ptr(), drain.len()) };
                        if got != reference && wrong.len() < 3 {
                            wrong.push(format!("a library-level answer changed while a machine ran: {:?}", if got.2 != reference.2 { "info" } else if got.3 != reference.3 { "settings_schema" } else if got.4 != reference.4 { "firmware_for" } else { "status_text, abi_version or capabilities" }));
                        }
                        n += 1;
                        rounds.fetch_add(1, Ordering::Relaxed);
                    }
                    (wrong, n)
                })
            })
            .collect();
        while started.load(Ordering::Relaxed) < 4 {
            std::thread::yield_now();
        }
        let before = rounds.load(Ordering::Relaxed);
        let run = solo(s, &s.opts.settings.clone(), frames);
        while rounds.load(Ordering::Relaxed) < before + 8 {
            std::thread::yield_now();
        }
        stop.store(true, Ordering::Relaxed);
        let mut all = Vec::new();
        let mut total = 0;
        for w in workers {
            let (wrong, n) = w.join().unwrap_or_default();
            all.extend(wrong);
            total += n;
        }
        (run, all, total)
    });
    for m in mismatches {
        c.that(false, || m);
    }
    match (alone, beside) {
        (Ok(a), Ok(b)) => c.that(a == b, || format!("a machine run while four threads called the library-level exports differs from one run alone: {b:?} against {a:?}")),
        (Err(e), _) | (_, Err(e)) => c.that(false, || e),
    }
    c.note(format!("{calls} rounds of library-level calls on four threads beside {frames} frames"));
    c.done("C13", "library-level concurrency")
}

pub(crate) fn c14(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    let m = match s.machine(&s.opts.settings.clone()) {
        Ok(m) => m,
        Err(e) => {
            c.that(false, || e);
            return c.done("C14", "descriptors against exports");
        }
    };
    if let Err(e) = s.play(&m, 0, 2, false) {
        c.that(false, || e);
        return c.done("C14", "descriptors against exports");
    }
    let Some(info) = m.machine_info().ok().and_then(|t| parse(&t)) else {
        c.that(false, || "machine info is not JSON".to_owned());
        return c.done("C14", "descriptors against exports");
    };
    let f = &s.lib.f;
    let list = |k: &str| info.get(k).and_then(Value::as_array).map(|a| a.to_vec()).unwrap_or_default();
    for space in list("spaces") {
        let id = space.get("id").and_then(Value::as_i64).unwrap_or(-1) as u32;
        let name = space.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
        let declared = space.get("size").and_then(Value::as_i64).unwrap_or(-1);
        let size = unsafe { (f.space_size)(m.h, id) };
        c.that(size == declared, || format!("space {id} ({name}) is declared {declared} bytes and space_size says {size}"));
        if strs(space.get("flags")).iter().any(|x| x == "read_only") {
            let mut before = [0u8];
            unsafe { (f.space_read)(m.h, id, 0, before.as_mut_ptr(), 1) };
            let poke = [before[0] ^ 0xFF];
            let r = unsafe { (f.space_write)(m.h, id, 0, poke.as_ptr(), 1) };
            let mut after = [0u8];
            unsafe { (f.space_read)(m.h, id, 0, after.as_mut_ptr(), 1) };
            c.that(r < 0, || format!("space {id} ({name}) is read-only and a write to it answered {r}"));
            c.that(after == before, || format!("space {id} ({name}) is read-only and a write changed it"));
        }
    }
    for file in list("battery") {
        let which = file.get("which").and_then(Value::as_i64).unwrap_or(-1) as u32;
        let declared = file.get("length").and_then(Value::as_i64).unwrap_or(-1);
        let mut flags = 0u32;
        let length = unsafe { (f.battery)(m.h, which, std::ptr::null_mut(), 0, &mut flags) };
        c.that(length == declared, || format!("battery file {which} is declared {declared} bytes and battery says {length}"));
    }
    // Since 1.3: core info's battery files for the machine's system, which a host passes at the first create (§6.3).
    let system = info.get("system").and_then(Value::as_str).unwrap_or("").to_owned();
    let entries: Option<Vec<Value>> = s.lib.info().ok().and_then(|t| parse(&t)).and_then(|core| {
        let systems = core.get("systems")?.as_array()?.to_vec();
        let entry = systems.iter().find(|e| e.get("id").and_then(Value::as_str) == Some(&system))?;
        Some(entry.get("battery")?.as_array()?.to_vec())
    });
    if let Some(entries) = &entries {
        slots_agree(&mut c, &system, entries, &list("ports"));
    }
    // Since 1.16: a family of named files is no numbered file; its entries in machine info carry a name (§6.41).
    let families: Vec<String> = entries.as_ref().map(|e| e.iter().filter(|b| b.get("family").is_some()).map(battery_kind).collect()).unwrap_or_default();
    let listed: Option<Vec<(u32, String, String)>> = entries.as_ref().map(|e| e.iter().filter(|b| b.get("family").is_none()).map(|b| (b.get("which").and_then(Value::as_i64).unwrap_or(-1) as u32, b.get("suffix").and_then(Value::as_str).unwrap_or("").to_owned(), battery_kind(b))).collect());
    // Since 1.7: a battery file's kind is "game" or "removable", absent being "game" (§6.27); since 1.8 also "console" (§6.28).
    for file in list("battery") {
        let which = file.get("which").and_then(Value::as_i64).unwrap_or(-1) as u32;
        let kind = battery_kind(&file);
        c.that(KINDS.contains(&kind.as_str()), || format!("battery file {which} is of kind {kind:?}, which is none of \"game\", \"removable\" and \"console\""));
    }
    if let Some(listed) = &listed {
        for (n, (which, suffix, kind)) in listed.iter().enumerate() {
            c.that(!listed[..n].iter().any(|l| l.0 == *which), || format!("core info lists battery file {which} of system {system} twice"));
            c.that(suffix.starts_with('.') && suffix.len() > 1, || format!("core info's battery file {which} has the suffix {suffix:?}, which is no extension"));
            c.that(KINDS.contains(&kind.as_str()), || format!("core info's battery file {which} is of kind {kind:?}, which is none of \"game\", \"removable\" and \"console\""));
        }
        for file in list("battery") {
            let which = file.get("which").and_then(Value::as_i64).unwrap_or(-1) as u32;
            let suffix = file.get("suffix").and_then(Value::as_str).unwrap_or("");
            let kind = battery_kind(&file);
            if let Some(name) = file.get("name").and_then(Value::as_str) {
                c.that(emusen_native::core::request::is_named(which), || format!("the named file {name} is numbered {which}, outside {}..{}", flags::FILE_NAMED, flags::FILE_MEDIA));
                c.that(emusen_native::core::request::valid_name(name), || format!("the named file {which}'s name {name:?} is not one a host may store"));
                c.that(families.contains(&kind), || format!("the named file {name} is of kind {kind:?}, and core info's families for system {system} are {families:?}"));
                continue;
            }
            c.that(listed.iter().any(|l| l.0 == which && l.1 == suffix), || format!("the machine keeps battery file {which} ({suffix}), which core info's list for system {system} does not name"));
            c.that(listed.iter().all(|l| l.0 != which || l.2 == kind), || format!("the machine's battery file {which} is of kind {kind:?}, and core info's list for system {system} gives it another"));
        }
        let every: Vec<(u32, &[u8])> = s.opts.files.iter().filter(|f| !listed.iter().any(|l| l.0 == f.0)).map(|f| (f.0, &f.1[..])).chain(listed.iter().map(|l| (l.0, &[][..]))).collect();
        if let Err((code, text)) = s.lib.create_from(&s.opts.image, &s.opts.settings, &every, 1, s.lent()) {
            s.statuses.insert(code);
            c.that(false, || format!("every battery file core info lists, passed empty at create, was refused: status {code} ({text})"));
        }
    }
    if s.lib.claims(caps::DEBUG) {
        for p in list("processors") {
            let id = p.get("id").and_then(Value::as_i64).unwrap_or(-1) as u32;
            let mut pc = 0u64;
            let r = f.debug_pc.map_or(status::NOT_SUPPORTED, |g| unsafe { g(m.h, id, &mut pc) });
            c.that(r == 0, || format!("processor {id} is named and debug_pc answers {r}"));
        }
    }
    let more = since_1_13(s, &m, &info, &mut c) + &byte_orders(s, &info, &mut c);
    c.note(format!("{} spaces, {} battery files{}, {} processors{more}", list("spaces").len(), list("battery").len(), listed.map_or(String::new(), |l| format!(" of the {} core info lists", l.len())), list("processors").len()));
    c.done("C14", "descriptors against exports")
}

/// C14's checks of core ABI 1.13's descriptors and calls (EmuSen_CoreAPI.md §6.33-§6.37), each made only where the
/// machine lists the item or the library claims it, so a core with none of them is reported as before; the words its
/// summary gains.
fn since_1_13(s: &mut Session<'_>, m: &Machine<'_>, info: &Value, c: &mut Check) -> String {
    let list = |k: &str| info.get(k).and_then(Value::as_array).map(|a| a.to_vec()).unwrap_or_default();
    let mut more = String::new();
    let units = list("units");
    if !units.is_empty() {
        c.that(s.lib.claims(caps::DEBUG_REGISTERS), || "machine info lists units and DEBUG_REGISTERS is not claimed".to_owned());
        let processors: BTreeSet<i64> = list("processors").iter().filter_map(|p| p.get("id").and_then(Value::as_i64)).collect();
        let mut ids = BTreeSet::new();
        for u in &units {
            let id = u.get("id").and_then(Value::as_i64).unwrap_or(-1);
            let name = u.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
            let count = u.get("registers").and_then(Value::as_array).map_or(0, |r| r.len());
            c.that(id >= emusen_native::core::UNIT_FIRST_ID as i64, || format!("unit {id} ({name}) has an id below 256, where processors' ids are"));
            c.that(ids.insert(id) && !processors.contains(&id), || format!("unit {id} ({name}) shares its id with another unit or a processor"));
            match m.registers(id as u32) {
                Ok(v) => c.that(v.len() == count, || format!("unit {id} ({name}) lists {count} registers and debug_registers answers {}", v.len())),
                Err(e) => c.that(false, || format!("unit {id} ({name}) is listed and debug_registers answers {e}")),
            }
        }
        let past = ids.iter().max().copied().unwrap_or(255) + 1;
        let r = m.registers(past as u32);
        c.that(r == Err(status::NOT_SUPPORTED as i64), || format!("debug_registers of {past}, which no processor or unit has, answered {r:?}, not NOT_SUPPORTED"));
        more += &format!(", {} unit(s) each answered with its registers", units.len());
    }
    let counters = list("telemetry");
    c.that(counters.is_empty() || s.lib.claims(caps::TELEMETRY), || "machine info lists telemetry and TELEMETRY is not claimed".to_owned());
    if s.lib.claims(caps::TELEMETRY) {
        for k in &counters {
            let name = k.get("name").and_then(Value::as_str).unwrap_or("");
            c.that(!name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.'), || format!("the counter {name:?} is not named [a-z0-9_.]+"));
        }
        let before = s.state_digest(m);
        match (m.telemetry(), m.telemetry()) {
            (Ok((n, first)), Ok((_, second))) => {
                c.that(n as usize == counters.len(), || format!("telemetry answers {n} counters and machine info lists {}", counters.len()));
                for (i, k) in counters.iter().enumerate().filter(|(_, k)| k.get("kind").and_then(Value::as_str) == Some("total")) {
                    let name = k.get("name").and_then(Value::as_str).unwrap_or("");
                    c.that(first.get(i) == second.get(i), || format!("the total {name} moved from {:?} to {:?} between two reads with nothing run", first.get(i), second.get(i)));
                }
            }
            (Err(e), _) | (_, Err(e)) => c.that(false, || format!("TELEMETRY is claimed and telemetry answered {e}")),
        }
        c.that(s.state_digest(m) == before, || "reading telemetry changed the state".to_owned());
        more += &format!(", {} counter(s) read twice alike", counters.len());
    }
    if s.lib.claims(caps::PRESENCE) {
        let ports = list("ports").len() as u32;
        let before = s.state_digest(m);
        let past = m.set_present(ports, 0);
        c.that(past == status::NO_SUCH_PORT, || format!("set_present on port {ports}, past machine info's, answered {past}, not NO_SUCH_PORT"));
        let other = m.set_present(0, 2);
        c.that(other == status::NOT_SUPPORTED, || format!("set_present with present 2 answered {other}, not NOT_SUPPORTED"));
        c.that(s.state_digest(m) == before, || "a refused set_present changed the state".to_owned());
        more += "; set_present refused past the ports";
    }
    let cheats = list("spaces").iter().find(|x| strs(x.get("flags")).iter().any(|f| f == "cheats")).and_then(|x| x.get("id")?.as_i64());
    if s.lib.claims(caps::CHEAT_POKES)
        && let Some(space) = cheats
    {
        match held_cheats(s, space as u32) {
            Ok(0) => {}
            Ok(n) => more += &format!("; {n} frame(s) of {HELD_FRAMES} held the cheats, the core's pokes with them"),
            Err(e) => c.that(false, || e),
        }
    }
    more
}

/// C14's check of core ABI 1.14's byte orders (EmuSen_CoreAPI.md §6.39): a space that states one states `big` or
/// `little`, on a library of 1.14 or later; made only where a space states one, so a core stating none is reported as
/// before. The words its summary gains.
fn byte_orders(s: &Session<'_>, info: &Value, c: &mut Check) -> String {
    let minor = unsafe { (s.lib.f.abi_version)() } & 0xFFFF;
    let spaces = info.get("spaces").and_then(Value::as_array).map(|a| a.to_vec()).unwrap_or_default();
    let mut stated = 0;
    for space in &spaces {
        let Some(order) = space.get("byte_order") else { continue };
        let name = space.get("name").and_then(Value::as_str).unwrap_or("");
        let text = order.as_str();
        let shown = text.map_or_else(|| "not a string".to_owned(), |t| format!("{t:?}"));
        c.that(matches!(text, Some("big" | "little")), || format!("space {name}'s byte_order is {shown}, which is neither \"big\" nor \"little\""));
        c.that(minor >= 14, || format!("space {name} states a byte_order, which core ABI 1.{minor} does not have"));
        stated += 1;
    }
    if stated == 0 { String::new() } else { format!("; {stated} space(s) state their byte order") }
}

/// The frames the held-cheats check runs.
const HELD_FRAMES: u64 = 32;

/// Since 1.13 (EmuSen_CoreAPI.md §6.37): over `HELD_FRAMES` frames, the frames flagged `FRAME_CHEATS_HELD`, each of which
/// must apply none of the core's pokes: a machine with a poke on a cheats space's byte and one without, the byte set
/// alike in both before each frame, agree on it after a held frame.
fn held_cheats(s: &mut Session<'_>, space: u32) -> Result<u64, String> {
    let settings = s.opts.settings.clone();
    let poke = |m: &Machine<'_>| {
        let quad = [space, 0, 0x5A, flags::NO_COMPARE];
        m.lib.f.set_cheat_pokes.map(|g| unsafe { g(m.h, quad.as_ptr(), 1) });
    };
    let held = |m: &Machine<'_>| m.frame_info().map(|fi| fi.flags & flags::FRAME_CHEATS_HELD != 0).unwrap_or(false);
    let step = |m: &Machine<'_>| -> Result<(), String> {
        m.advance().map_err(|e| format!("advance failed with {e}"))?;
        m.present();
        m.drain_audio();
        Ok(())
    };
    let alone = s.machine(&settings)?;
    poke(&alone);
    let mut any = false;
    for _ in 0..HELD_FRAMES {
        step(&alone)?;
        any |= held(&alone);
    }
    drop(alone);
    if !any {
        return Ok(0);
    }
    let (a, b) = (s.machine(&settings)?, s.machine(&settings)?);
    poke(&a);
    let mut n = 0;
    for f in 0..HELD_FRAMES {
        let w = match (f as u8).wrapping_mul(37) | 1 {
            0x5A => 0x5B,
            w => w,
        };
        a.space_write(space, 0, w);
        b.space_write(space, 0, w);
        step(&a)?;
        step(&b)?;
        if held(&a) {
            n += 1;
            let (x, y) = (a.space_byte(space, 0), b.space_byte(space, 0));
            if x != y {
                return Err(format!("frame {f} is flagged FRAME_CHEATS_HELD and the core's poke changed space {space}'s byte 0 to {x:#04x}, where a machine with no poke has {y:#04x}"));
            }
        }
    }
    Ok(n)
}

/// Every debug log drained, so that a full one does not stop the frame.
fn drain_debug(m: &Machine<'_>) {
    let f = &m.lib.f;
    unsafe {
        if let Some(g) = f.debug_writes {
            let n = g(m.h, std::ptr::null_mut(), 0).max(0) as usize;
            let mut b = vec![0u32; 4 * n + 4];
            g(m.h, b.as_mut_ptr(), b.len());
        }
        if let Some(g) = f.debug_calls {
            let n = g(m.h, std::ptr::null_mut(), 0).max(0) as usize;
            let mut b = vec![0u32; 3 * n + 3];
            g(m.h, b.as_mut_ptr(), b.len());
        }
        if let Some(g) = f.debug_reads {
            let n = g(m.h, std::ptr::null_mut(), 0).max(0) as usize;
            let mut b = vec![0u32; 5 * n + 5];
            g(m.h, b.as_mut_ptr(), b.len());
        }
        if let Some(g) = f.debug_profile {
            let n = g(m.h, std::ptr::null_mut(), 0).max(0) as usize;
            let mut b = vec![0i64; 2 * n + 2];
            g(m.h, b.as_mut_ptr(), b.len());
        }
        if let Some(g) = f.debug_coverage {
            let mut recorded = 0i64;
            let n = g(m.h, 0, std::ptr::null_mut(), 0, &mut recorded).max(0) as usize;
            let mut b = vec![0u8; n];
            g(m.h, 0, b.as_mut_ptr(), b.len(), &mut recorded);
        }
    }
}

/// One frame through the observed loop; a stop other than a full log is a table hit, which an armed run must not have.
pub(crate) fn observed_frame(m: &Machine<'_>) -> Result<(), String> {
    let run = m.lib.f.debug_run_frame.ok_or("DEBUG is claimed and debug_run_frame is missing")?;
    let mut flags = 0;
    for _ in 0..1_000_000 {
        let (mut p, mut pc, mut detail) = (0u32, 0u64, 0u64);
        let r = unsafe { run(m.h, flags, &mut p, &mut pc, &mut detail) };
        drain_debug(m);
        if r < 0 {
            return Err(format!("debug_run_frame failed with {r}"));
        }
        if r == 0 {
            return Ok(());
        }
        if r as u32 & !stop::RING != 0 {
            return Err(format!("the armed frame stopped with reasons {r:#x} on processor {p} at {pc:#x}, though nothing was set to hit"));
        }
        flags = runflag::CONTINUE;
    }
    Err("the armed frame did not end".to_owned())
}

/// Every table armed with nothing to hit: calls, stores, the profile and processor 0's coverage tracked, a breakpoint
/// at an address no 32-bit counter reaches, and watch and data-breakpoint ranges over a space no core has; with
/// `DEBUG_READS`, loads too, and the read ranges of both kinds over that space.
fn arm(m: &Machine<'_>) {
    let f = &m.lib.f;
    let reads = m.lib.claims(caps::DEBUG_READS);
    unsafe {
        if let Some(g) = f.debug_set {
            g(m.h, flag::CALLS | flag::WRITES | flag::PROFILING | (1 << flag::COVERAGE) | if reads { flag::READS } else { 0 }, i32::MIN, -1);
        }
        if let Some(g) = f.debug_set_breakpoints {
            let pairs = [-2i32, -2];
            g(m.h, 0, pairs.as_ptr(), 1);
        }
        if let Some(g) = f.debug_set_ranges {
            let none = [u32::MAX - 1, 0, u32::MAX];
            for kind in if reads { 0..=range::READ_BREAK } else { 0..=range::BREAK } {
                g(m.h, kind, none.as_ptr(), 1);
            }
        }
    }
}

/// The kinds a battery entry may have: 1.7's two and 1.8's `console`.
const KINDS: [&str; 3] = ["game", "removable", "console"];

/// The extension of a suffix, its last part: `.mcr` of `.2.mcr`.
fn extension_of(suffix: &str) -> &str {
    suffix.rfind('.').map_or(suffix, |i| &suffix[i..])
}

/// Since 1.8 (EmuSen_CoreAPI.md §6.28), C14 on core info's slots: a medium is `[a-z0-9.]+`, a label is not empty, a port
/// is one machine info lists, and the entries of one medium agree in kind and extension.
fn slots_agree(c: &mut Check, system: &str, entries: &[Value], ports: &[Value]) {
    let ports: Vec<i64> = ports.iter().filter_map(|p| p.get("port").and_then(Value::as_i64)).collect();
    let mut media: Vec<(String, String, String, u32)> = Vec::new();
    for b in entries {
        let which = b.get("which").and_then(Value::as_i64).unwrap_or(-1) as u32;
        let suffix = b.get("suffix").and_then(Value::as_str).unwrap_or("");
        if let Some(medium) = b.get("medium") {
            let id = medium.as_str().unwrap_or("");
            c.that(!id.is_empty() && id.bytes().all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == b'.'), || format!("core info's battery file {which} of system {system} names the medium {id:?}, which is not [a-z0-9.]+"));
            let (kind, ext) = (battery_kind(b), extension_of(suffix).to_owned());
            match media.iter().find(|m| m.0 == id) {
                Some((_, k, e, first)) => c.that(*k == kind && *e == ext, || format!("core info's battery files {first} and {which} of system {system} are both of medium {id}, and differ in kind or extension ({k} {e} against {kind} {ext})")),
                None => media.push((id.to_owned(), kind, ext, which)),
            }
        }
        if let Some(label) = b.get("label") {
            c.that(label.as_str().is_some_and(|l| !l.trim().is_empty()), || format!("core info's battery file {which} of system {system} has the label {:?}, which is no words", label.as_str().unwrap_or("")));
        }
        if let Some(port) = b.get("port") {
            c.that(port.as_i64().is_some_and(|p| ports.contains(&p)), || format!("core info's battery file {which} of system {system} belongs to port {}, which machine info does not list", port.as_i64().map_or("of another type".to_owned(), |p| p.to_string())));
        }
    }
}

pub(crate) fn c15(s: &mut Session<'_>) -> Case {
    let mut c = Check::new();
    if !s.lib.claims(caps::DEBUG) {
        c.note("DEBUG is not claimed");
        return c.done("C15", "debug");
    }
    let frames = s.opts.frames.min(300);
    let settings = s.opts.settings.clone();
    let body = |s: &mut Session<'_>, c: &mut Check| -> Result<(), String> {
        let plain = solo(s, &settings, frames)?;
        let armed = s.machine(&settings)?;
        arm(&armed);
        s.observed = true;
        let t = s.play(&armed, 0, frames, false);
        s.observed = false;
        let got = (t?.digests, s.state_digest(&armed)?);
        c.that(got == plain, || format!("every table armed with nothing to hit gives {got:?}, the plain run {plain:?}"));

        let f = &s.lib.f;
        let ids: Vec<i64> = armed.machine_info().ok().and_then(|t| parse(&t)).and_then(|v| v.get("processors")?.as_array().map(|a| a.iter().filter_map(|p| p.get("id").and_then(Value::as_i64)).collect())).unwrap_or_default();
        let m = s.machine(&settings)?;
        s.play(&m, 0, 2, false)?;
        let (run, set, set_bp, pc_of, ranges) = (f.debug_run_frame.unwrap(), f.debug_set.unwrap(), f.debug_set_breakpoints.unwrap(), f.debug_pc.unwrap(), f.debug_set_ranges.unwrap());
        unsafe {
            let mut first = 0u64;
            pc_of(m.h, 0, &mut first);
            let pair = [first as u32 as i32, first as u32 as i32];
            set_bp(m.h, 0, pair.as_ptr(), 1);
            let (mut p, mut pc, mut d) = (u32::MAX, 0u64, 0u64);
            let r = run(m.h, 0, &mut p, &mut pc, &mut d);
            c.that(r > 0 && r as u32 & stop::BREAKPOINT != 0 && pc == first, || format!("a breakpoint at the next instruction, {first:#x}, gave reasons {r:#x} at {pc:#x}"));
            c.that(ids.contains(&(p as i64)), || format!("the halt reported processor {p}, which machine info does not name"));
            set_bp(m.h, 0, std::ptr::null(), 0);

            set(m.h, flag::EACH, i32::MIN, -1);
            let at = |m: &Machine<'_>| {
                let mut pc = 0u64;
                pc_of(m.h, 0, &mut pc);
                ((m.lib.f.frame_count)(m.h), pc)
            };
            let before = at(&m);
            let r = run(m.h, runflag::CONTINUE, &mut p, &mut pc, &mut d);
            c.that(r > 0 && r as u32 & stop::EACH != 0 && at(&m) == before, || format!("with EACH armed, the call stopped with {r:#x} and moved the machine from {before:?} to {:?}", at(&m)));
            // A step moves the frame, the program counter or the state: an instruction that jumps to itself changes the third
            // alone. A core that saves no state in an open frame is held to the first two, as before (EmuSen_CoreAPI.md §24.1).
            let state = |m: &Machine<'_>| m.save(0).ok().map(|v| digest::frame_hash(&v));
            for i in 0..8 {
                let (before, saved) = (at(&m), state(&m));
                let r = run(m.h, runflag::UNCHECKED | runflag::CONTINUE, &mut p, &mut pc, &mut d);
                c.that(r == 0 || (r > 0 && r as u32 & stop::EACH != 0), || format!("step {i} under EACH answered {r:#x}"));
                let moved = at(&m) != before || matches!((saved, state(&m)), (Some(a), Some(b)) if a != b);
                c.that(moved, || format!("step {i} under EACH did not move the machine from {before:?}"));
            }
            set(m.h, 0, i32::MIN, -1);

            let none = [u32::MAX - 1, 0, u32::MAX];
            let reads = s.lib.claims(caps::DEBUG_READS);
            for kind in [range::READ_WATCH, range::READ_BREAK, range::READ_BREAK + 1] {
                let r = ranges(m.h, kind, none.as_ptr(), 1);
                let want = if reads && kind <= range::READ_BREAK { 0 } else { status::NOT_SUPPORTED };
                c.that(r == want, || format!("debug_set_ranges of kind {kind} answered {r}, {want} for a core that {} DEBUG_READS", if reads { "claims" } else { "does not claim" }));
            }
        }
        let translated = if s.lib.claims(caps::DEBUG_TRANSLATE) { translation(s, &m, &ids, c)? } else { String::new() };
        debug_p2(s, &m, &ids, c);
        c.note(format!("armed against plain over {frames} frames{}; a breakpoint at the next instruction; eight steps under EACH; range kinds 2-4{translated}", if s.lib.claims(caps::DEBUG_READS) { ", loads among them" } else { "" }));
        Ok(())
    };
    if let Err(e) = body(s, &mut c) {
        c.that(false, || e);
    }
    s.observed = false;
    c.done("C15", "debug")
}

/// Since 1.13 (EmuSen_CoreAPI.md §6.38): each processor's translation of a few addresses answered alike twice and
/// changing nothing, and a processor machine info does not name refused.
fn translation(s: &mut Session<'_>, m: &Machine<'_>, ids: &[i64], c: &mut Check) -> Result<String, String> {
    let before = s.state_digest(m)?;
    for &id in ids {
        for address in [0u32, 0x100, 0x8000_0000, 0xFFFF_FFFF] {
            let (first, second) = (m.translate(id as u32, address), m.translate(id as u32, address));
            c.that(first == second, || format!("processor {id}'s translation of {address:#x} answered {first:?}, then {second:?}"));
            c.that(first.0 >= 0 || first.0 == status::NOT_SUPPORTED, || format!("processor {id}'s translation of {address:#x} answered {}", first.0));
        }
    }
    let past = ids.iter().max().map_or(0, |m| m + 1) as u32;
    let r = m.translate(past, 0).0;
    c.that(r == status::NOT_SUPPORTED, || format!("debug_translate on processor {past}, which machine info does not name, answered {r}"));
    c.that(s.state_digest(m)? == before, || "debug_translate changed the state".to_owned());
    Ok(format!("; each processor's translation answered alike twice, changing nothing"))
}

/// Since 1.20: checks error boundaries of the optional v1.20 debug groups without mutating machine state.
fn debug_p2(s: &Session<'_>, m: &Machine<'_>, ids: &[i64], c: &mut Check) {
    let past = ids.iter().max().map_or(0, |v| v + 1) as u32;
    if s.lib.claims(caps::DEBUG_SET_REGISTER) {
        let r = m.debug_set_register(past, 0, 0);
        c.that(r == status::NOT_SUPPORTED, || format!("debug_set_register on unknown processor {past} answered {r}, not NOT_SUPPORTED"));
    }
    if s.lib.claims(caps::DEBUG_DISASSEMBLE_EX) {
        let r = m.disassemble_ex(0, 0, 0, 1, 1 << 31);
        c.that(r == Err(status::NOT_SUPPORTED as i64), || format!("debug_disassemble_ex with unknown flag answered {r:?}, not NOT_SUPPORTED"));
    }
    if s.lib.claims(caps::DEBUG_TRACE) {
        let r = m.debug_set_trace(0, 1 << 31);
        c.that(r == status::NOT_SUPPORTED, || format!("debug_set_trace with unknown flag answered {r}, not NOT_SUPPORTED"));
        c.that(m.debug_set_trace(0, 0) == 0, || "debug_set_trace(0, 0) disarm failed".to_owned());
        c.that(m.debug_trace_sized(0, 0) >= 0, || "debug_trace length query failed".to_owned());
    }
    if s.lib.claims(caps::DEBUG_EVENTS) {
        let r = m.debug_set_events(0, emusen_native::debug::raster::NONE, 1);
        c.that(r == status::NOT_SUPPORTED, || format!("debug_set_events with invalid raster combo answered {r}, not NOT_SUPPORTED"));
        c.that(m.debug_set_events(0, emusen_native::debug::raster::NONE, emusen_native::debug::raster::NONE) == 0, || "debug_set_events disarm failed".to_owned());
        let (r, rp) = m.debug_raster_sized(std::mem::size_of::<emusen_native::core::sys::RasterPos>() as u32);
        c.that(r == 0 && rp.size == std::mem::size_of::<emusen_native::core::sys::RasterPos>() as u32, || format!("debug_raster answered {r} with size {}", rp.size));
    }
    if s.lib.claims(caps::DEBUG_CDL) {
        let r = m.debug_set_cdl(u32::MAX, 0);
        c.that(r == status::NO_SUCH_SPACE, || format!("debug_set_cdl on unknown space answered {r}, not NO_SUCH_SPACE"));
        let r = m.debug_set_cdl(0, 1 << 31);
        c.that(r == status::NOT_SUPPORTED, || format!("debug_set_cdl with unknown flag answered {r}, not NOT_SUPPORTED"));
    }
}
