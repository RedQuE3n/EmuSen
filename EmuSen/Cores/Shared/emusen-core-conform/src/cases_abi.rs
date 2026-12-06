//! Core ABI conformance cases C1-C4: loading, info, settings schema, and create/refusal.

use std::collections::BTreeSet;
use std::path::Path;

use emusen_native::core::schema;
use emusen_native::core::sys::{CAPABILITY_NAMES, EXPORTS, caps};
use serde_json::Value;

use crate::api::{self, Lib};
use crate::bytes::Bytes;
use crate::digest::Digests;
use crate::{Case, Check, ImageOutcome, Outcome, Session, parse, strs};

/// The `emusen_core_` symbols the library defines, where `nm` can list them.
fn listed_symbols(path: &Path) -> Option<BTreeSet<String>> {
    let args: &[&str] = if cfg!(target_os = "macos") { &["-gU"] } else if cfg!(windows) { return None } else { &["-D", "--defined-only"] };
    let out = std::process::Command::new("nm").args(args).arg(path).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| l.split_whitespace().last())
            .map(|n| n.strip_prefix('_').filter(|_| cfg!(target_os = "macos")).unwrap_or(n).to_owned())
            .filter(|n| n.starts_with("emusen_core_"))
            .collect(),
    )
}

pub(crate) fn c1(lib: &Lib) -> Case {
    let mut c = Check::new();
    let v = unsafe { (lib.f.abi_version)() };
    c.that(v >> 16 == 1, || format!("abi_version is {v:#x}: major {}, not 1", v >> 16));
    c.note(format!("core ABI {}.{}; every required export resolves", v >> 16, v & 0xFFFF));
    match listed_symbols(&lib.path) {
        Some(names) => {
            let known: BTreeSet<&str> = EXPORTS.iter().map(|e| e.0).collect();
            for n in &names {
                c.that(known.contains(n.as_str()), || format!("{n} is exported but is no export of version 1"));
            }
            c.note(format!("{} emusen_core_ symbols listed by nm", names.len()));
        }
        None => c.note("nm is not available here: the symbol listing was not checked"),
    }
    c.done("C1", "loading")
}

/// The systems an info marks in development, and why one could still be offered: an extension it shares with a system
/// the core offers, which a host routing by extension would offer it by (EmuSen_CoreAPI.md §27.4).
pub fn systems_in_development(info: &str) -> (Vec<String>, Vec<String>) {
    let systems = parse(info).as_ref().and_then(|d| d.get("systems")).and_then(Value::as_array).map(|a| a.to_vec()).unwrap_or_default();
    let developing = |s: &Value| matches!(s.get("development"), Some(Value::Bool(true)));
    let offered: BTreeSet<String> = systems.iter().filter(|s| !developing(s)).flat_map(|s| strs(s.get("extensions"))).map(|e| e.to_lowercase()).collect();
    let (mut problems, mut ids) = (Vec::new(), Vec::new());
    for s in systems.iter().filter(|s| developing(s)) {
        let id = s.get("id").and_then(Value::as_str).unwrap_or("").to_owned();
        for e in strs(s.get("extensions")).into_iter().filter(|e| offered.contains(&e.to_lowercase())) {
            problems.push(format!("system {id} is in development but {e} is also an offered system's, so a host would offer it"));
        }
        ids.push(id);
    }
    (problems, ids)
}

pub(crate) fn c2(lib: &Lib, info: &str) -> Case {
    let mut c = Check::new();
    for e in emusen_core_schema::validate(schema::INFO, info) {
        c.that(false, || format!("info: {e}"));
    }
    let v = unsafe { (lib.f.abi_version)() };
    let doc = parse(info);
    let abi = doc.as_ref().and_then(|d| d.get("abi")).and_then(Value::as_str).unwrap_or("");
    c.that(abi == format!("{}.{}", v >> 16, v & 0xFFFF), || format!("info's abi {abi:?} is not the export's {}.{}", v >> 16, v & 0xFFFF));
    let claimed: BTreeSet<String> = CAPABILITY_NAMES.iter().filter(|(b, _)| lib.claims(*b)).map(|(_, n)| n.to_string()).collect();
    let listed: BTreeSet<String> = strs(doc.as_ref().and_then(|d| d.get("capabilities"))).into_iter().filter(|n| CAPABILITY_NAMES.iter().any(|(_, k)| k == n)).collect();
    c.that(claimed == listed, || format!("info lists {listed:?}, the bits claim {claimed:?}"));
    for &(name, bit) in EXPORTS.iter().filter(|e| e.1 != 0) {
        let present = lib.has(name);
        c.that(present == lib.claims(bit), || format!("{name} is {} but its bit is {}", if present { "exported" } else { "missing" }, if lib.claims(bit) { "claimed" } else { "not claimed" }));
    }
    for &(cap, name, req, req_name) in &[
        (caps::DEBUG_READS, "DEBUG_READS", caps::DEBUG, "DEBUG"),
        (caps::DEBUG_TRANSLATE, "DEBUG_TRANSLATE", caps::DEBUG, "DEBUG"),
        (caps::DEBUG_SET_REGISTER, "DEBUG_SET_REGISTER", caps::DEBUG | caps::DEBUG_REGISTERS, "DEBUG and DEBUG_REGISTERS"),
        (caps::DEBUG_DISASSEMBLE_EX, "DEBUG_DISASSEMBLE_EX", caps::DEBUG | caps::DEBUG_DISASSEMBLE, "DEBUG and DEBUG_DISASSEMBLE"),
        (caps::DEBUG_TRACE, "DEBUG_TRACE", caps::DEBUG, "DEBUG"),
        (caps::DEBUG_EVENTS, "DEBUG_EVENTS", caps::DEBUG, "DEBUG"),
        (caps::DEBUG_CDL, "DEBUG_CDL", caps::DEBUG, "DEBUG"),
    ] {
        c.that(!lib.claims(cap) || lib.claims(req), || format!("{name} is claimed without {req_name}"));
    }
    let (problems, developing) = systems_in_development(info);
    for p in problems {
        c.that(false, || p.clone());
    }
    for id in developing {
        c.note(format!("system {id} in development, offered to no player"));
    }
    c.note(format!("capabilities {:#x}", lib.capabilities()));
    c.done("C2", "info")
}

pub(crate) fn check_setting(c: &mut Check, s: &Value, keys: &mut BTreeSet<String>) {
    let get = |k: &str| s.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let (key, kind, default, effect) = (get("key"), get("kind"), get("default"), get("effect"));
    c.that(keys.insert(key.clone()), || format!("{key} appears twice"));
    let valid = |val: &str| match kind.as_str() {
        "switch" => val == "true" || val == "false",
        "count" => val.parse::<i64>().is_ok_and(|d| d >= s.get("min").and_then(Value::as_i64).unwrap_or(i64::MIN) && d <= s.get("max").and_then(Value::as_i64).unwrap_or(i64::MAX)),
        "choice" => s.get("choices").and_then(Value::as_array).into_iter().flatten().any(|ch| ch.get("value").and_then(Value::as_str) == Some(val)),
        _ => !val.contains(['\r', '\n']),
    };
    c.that(valid(&default), || format!("{key}: the default {default:?} is outside its own domain"));
    if effect == "accuracy" {
        let accurate = get("accurate");
        c.that(valid(&accurate), || format!("{key}: accurate value {accurate:?} is outside its own domain"));
    }
    if effect == "enhancement" {
        c.that(get("hardware") == default, || format!("{key}: an enhancement's default must be the hardware's value"));
    }
    if matches!(effect.as_str(), "accuracy" | "latency" | "enhancement") {
        c.that(!get("cost").trim().is_empty(), || format!("{key}: a trade-off needs its cost"));
    }
}

pub(crate) fn c3(lib: &Lib) -> Case {
    let mut c = Check::new();
    let text = match lib.settings() {
        Ok(t) => t,
        Err(e) => {
            c.that(false, || format!("settings_schema failed with {e}"));
            return c.done("C3", "the schema");
        }
    };
    for e in emusen_core_schema::validate(schema::SETTINGS, &text) {
        c.that(false, || format!("schema: {e}"));
    }
    let list = parse(&text).and_then(|v| v.as_array().map(|a| a.to_vec())).unwrap_or_default();
    let mut keys = BTreeSet::new();
    for s in &list {
        check_setting(&mut c, s, &mut keys);
    }
    c.note(format!("{} settings", list.len()));
    c.done("C3", "the schema")
}

fn defaults(lib: &Lib) -> String {
    let list = lib.settings().ok().and_then(|t| parse(&t)).and_then(|v| v.as_array().map(|a| a.to_vec())).unwrap_or_default();
    list.iter()
        .filter_map(|s| Some(format!("{}={}\n", s.get("key")?.as_str()?, s.get("default")?.as_str()?)))
        .collect()
}

/// How long an accepted malformed image may take over the kit's frames before it counts as a hang.
pub const MALFORMED_DEADLINE_SECONDS: u64 = 60;

/// A malformed image the core accepted, run on a thread of its own against a deadline, so a hang is reported and not waited on.
fn run_accepted(path: &Path, image: Bytes, files: Vec<(u32, Bytes)>, frames: u64, flags: u32) -> Result<Outcome, String> {
    // Leaked on purpose: a hung machine's thread keeps the library, which a host never unloads anyway (§6.16).
    let lib: &'static Lib = Box::leak(Box::new(Lib::open(path)?));
    let (tx, rx) = std::sync::mpsc::channel();
    // The thread holds the bytes it lends, so a hung machine's loan never ends before the machine.
    std::thread::spawn(move || {
        let outcome = match lib.create_from(&image, "", &api::slices(&files), 1, flags) {
            Err((status, text)) => Outcome::Refused { status, text },
            Ok(m) => {
                let mut stopped = None;
                for f in 0..frames {
                    if let Err(status) = m.advance() {
                        stopped = Some(Outcome::AcceptedAndStopped { frame: f, status });
                        break;
                    }
                    m.present();
                    let _ = (m.events(), m.frame(), m.drain_audio());
                }
                stopped.unwrap_or(Outcome::AcceptedAndRan { frames })
            }
        };
        let _ = tx.send(outcome);
    });
    Ok(rx.recv_timeout(std::time::Duration::from_secs(MALFORMED_DEADLINE_SECONDS)).unwrap_or(Outcome::Hung { seconds: MALFORMED_DEADLINE_SECONDS }))
}

/// C4's firmware rule (EmuSen_CoreAPI.md §6.2): a replacement's effect is one of the schema's words with a cost unless
/// exact, and an image whose entries are all optional is created with no files at all.
fn firmware_optional(s: &mut Session<'_>, c: &mut Check) {
    let image = s.opts.image.clone();
    let Ok(text) = api::text(|o, l| unsafe { (s.lib.f.firmware_for)(image.as_ptr(), image.len(), o, l) }) else { return };
    let list = parse(&text).and_then(|v| v.as_array().map(|a| a.to_vec())).unwrap_or_default();
    if list.is_empty() {
        return;
    }
    for f in &list {
        let name = f.get("name").and_then(Value::as_str).unwrap_or("?").to_owned();
        if let Some(r) = f.get("replacement") {
            let effect = r.get("effect").and_then(Value::as_str).unwrap_or("");
            c.that(matches!(effect, "exact" | "accuracy" | "none"), || format!("{name}: the replacement's effect {effect:?} is not exact, accuracy or none"));
            let cost = r.get("cost").and_then(Value::as_str).unwrap_or("");
            c.that(effect == "exact" || !cost.trim().is_empty(), || format!("{name}: a replacement short of exact needs its cost"));
        }
    }
    // An image set's companions are the image's, not firmware, so they stay (EmuSen_CoreAPI.md §6.23).
    let companions: Vec<(u32, Bytes)> = s.opts.files.iter().filter(|f| f.0 >= emusen_native::core::flags::FILE_MEDIA).cloned().collect();
    if list.iter().all(|f| matches!(f.get("required"), Some(Value::Bool(false)))) {
        match s.lib.create_from(&image, "", &api::slices(&companions), 1, s.lent()) {
            Ok(_) => c.note(format!("every firmware entry optional ({}): created with no firmware files", list.len())),
            Err((status, text)) => c.that(false, || format!("every firmware entry is optional, yet create with no firmware files refused: {status}, {text:?}")),
        }
    }
}

/// Which of C4's parts run: the empty and garbage images and the defaults do not depend on the author's image, the
/// half image and the firmware rule do.
#[derive(Clone, Copy)]
pub(crate) struct C4 {
    empty_and_garbage: bool,
    half: bool,
    firmware: bool,
    defaults: bool,
}

impl C4 {
    pub(crate) const ALL: C4 = C4 { empty_and_garbage: true, half: true, firmware: true, defaults: true };
    pub(crate) const CORE: C4 = C4 { empty_and_garbage: true, half: false, firmware: false, defaults: true };
    pub(crate) const IMAGE: C4 = C4 { empty_and_garbage: false, half: true, firmware: true, defaults: false };
}

/// C4 as decided 2026-10-03: a malformed image never harms the core; it is refused with words, or, unless the system's
/// format is self-delimiting, it loads and runs the kit's frames without hanging.
pub(crate) fn c4(s: &mut Session<'_>, path: &Path, parts: C4) -> Case {
    let mut c = Check::new();
    let mut images = Vec::new();
    let mut garbage = vec![0u8; 4096];
    let mut x: u32 = 0x2545F491;
    for b in &mut garbage {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        *b = x as u8;
    }
    // The half image is a view of the session's bytes, lent as they are, not a copy (§28.20).
    let half = s.opts.image.prefix(s.opts.image.len() / 2);
    let frames = s.opts.frames.min(300);
    let malformed = [(parts.empty_and_garbage, "an empty image", Bytes::default()), (parts.empty_and_garbage, "a garbage image", garbage.into()), (parts.half, "the image truncated to half", half)];
    for (_, what, image) in malformed.into_iter().filter(|m| m.0) {
        let outcome = match s.lib.create_from(&image, "", &api::slices(&s.opts.files), 1, s.lent()) {
            Err((status, text)) => Outcome::Refused { status, text },
            Ok(m) => {
                drop(m);
                match run_accepted(path, image, s.opts.files.clone(), frames, s.lent()) {
                    Ok(o) => o,
                    Err(e) => {
                        c.that(false, || format!("{what}: {e}"));
                        continue;
                    }
                }
            }
        };
        match &outcome {
            Outcome::Refused { status, text } => {
                s.statuses.insert(*status);
                c.that(*status < 0, || format!("{what}: refused with the non-negative status {status}"));
                c.that(s.lib.words(*status).is_some(), || format!("{what}: status_text has no words for {status}"));
                c.that(!text.is_empty(), || format!("{what}: the refusal left no error text"));
                c.note(format!("{what}: refused, {status}, {text:?}"));
            }
            Outcome::Hung { seconds } => c.that(false, || format!("{what}: accepted, and its {frames} frames did not finish in {seconds} s")),
            accepted => {
                if let Outcome::AcceptedAndStopped { status, .. } = accepted {
                    s.statuses.insert(*status);
                }
                c.that(!s.opts.self_delimiting, || format!("{what}: accepted, though the system's image format is self-delimiting and a malformed image must be refused"));
                c.note(format!("{what}: {}", match accepted {
                    Outcome::AcceptedAndStopped { frame, status } => format!("accepted, and stopped cleanly at frame {frame} with status {status}"),
                    _ => format!("accepted and ran {frames} frames"),
                }));
            }
        }
        images.push(ImageOutcome { image: what, outcome });
    }
    if parts.firmware {
        firmware_optional(s, &mut c);
    }
    if parts.defaults {
        let stated = defaults(s.lib);
        let frames = s.opts.frames.min(300);
        let run = |s: &mut Session<'_>, settings: &str| -> Result<(Digests, u64), String> {
            let m = s.machine(settings)?;
            let t = s.play(&m, 0, frames, false)?;
            Ok((t.digests, s.state_digest(&m)?))
        };
        match (run(s, ""), run(s, &stated)) {
            (Ok(a), Ok(b)) => c.that(a == b, || format!("no settings and every default stated differ over {frames} frames: {a:?} against {b:?}")),
            (Err(e), _) | (_, Err(e)) => c.that(false, || e),
        }
    }
    Case { images, ..c.done("C4", "create and refusal") }
}
