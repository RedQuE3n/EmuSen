//! The conformance kit's core suite (EmuSen_CoreAPI.md §12): C1-C25 on a library loaded through the core
//! ABI v1 alone, and a library's sidecar (§7.1). Each case reports its verdict and its evidence; §21 and §24 record what each
//! checks and how, §28 the corpus form, which runs the checks that do not depend on the image once, §6.24 C17 and
//! §6.25 C18, §6.27 and §6.28 C19, §6.29 C20, §6.30 C21, §6.31 C22, §6.32 C23, §6.39 C14's byte orders, §6.40 C24, §6.43 C25.

pub mod api;
pub mod bytes;
mod lender;
pub mod corpus;
pub mod digest;
pub mod media;
pub mod progress;
pub mod sidecar;
mod cases_abi;
mod cases_debug;
mod cases_media;
mod cases_picture;
mod cases_state;

pub use cases_abi::{MALFORMED_DEADLINE_SECONDS, systems_in_development};

use std::collections::BTreeSet;
use std::path::Path;

use api::{Lib, Machine};
use bytes::Bytes;
use cases_abi::{C4, c1, c2, c3, c4};
use cases_debug::{c9, c12, c13, c14, c15, observed_frame};
use cases_media::{c16, c17, c18, c19, c22, c23, c24};
use cases_picture::{c20, c21, c25};
use cases_state::{c5, c6, c7, c8, c10, c11};
use digest::Digests;
use emusen_native::core::flags;
use emusen_native::core::jsonw::Json;
use emusen_native::core::sys::{Event, FrameInfo, caps, event};
use serde_json::Value;

/// What the author supplies: the image, how many frames, settings text, files and the input.
#[derive(Clone)]
pub struct Options {
    /// The system pack declares the image format self-delimiting: it records its own length or a checksum the core
    /// must verify, so a malformed image must be refused (§12.1, C4).
    pub self_delimiting: bool,
    /// The image and the files, held once for every case: for a core that claims `BORROW` each machine is lent them (§28.20).
    pub image: Bytes,
    pub frames: u64,
    pub settings: String,
    pub files: Vec<(u32, Bytes)>,
    pub script: Option<Script>,
    /// Where the image and its media files are on disk, where they came from files: C17 maps them as a host does.
    pub on_disk: Option<media::OnDisk>,
}

/// The input, as Pharaoh's hold, release and tap: a bit mask held from a frame on, released from a frame on, or held for one frame.
#[derive(Clone, Debug, Default)]
pub struct Script {
    /// (frame, port, bits set, bits cleared), sorted by frame.
    pub steps: Vec<(u64, u32, u32, u32)>,
}

impl Script {
    /// Lines `hold F PORT MASK`, `release F PORT MASK`, `tap F PORT MASK`, the mask in hex; `#` begins a comment.
    pub fn parse(text: &str) -> Result<Script, String> {
        let mut steps = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let w: Vec<&str> = line.split_whitespace().collect();
            let bad = || format!("input line {}: {line:?} is not `hold|release|tap FRAME PORT MASK`", n + 1);
            if w.len() != 4 {
                return Err(bad());
            }
            let frame: u64 = w[1].parse().map_err(|_| bad())?;
            let port: u32 = w[2].parse().map_err(|_| bad())?;
            let mask = u32::from_str_radix(w[3].trim_start_matches("0x"), 16).map_err(|_| bad())?;
            match w[0] {
                "hold" => steps.push((frame, port, mask, 0)),
                "release" => steps.push((frame, port, 0, mask)),
                "tap" => {
                    steps.push((frame, port, mask, 0));
                    steps.push((frame + 1, port, 0, mask));
                }
                _ => return Err(bad()),
            }
        }
        steps.sort_by_key(|s| s.0);
        Ok(Script { steps })
    }

    /// Without a script: each of port 0's bits pressed in turn, eight frames on and eight off, so input paths are exercised the same on every run.
    pub fn default_for(bits: &[u32]) -> Script {
        let mut steps = Vec::new();
        for (i, &bit) in bits.iter().cycle().take(64).enumerate() {
            let f = 16 * i as u64 + 8;
            steps.push((f, 0, 1 << bit, 0));
            steps.push((f + 8, 0, 0, 1 << bit));
        }
        Script { steps }
    }
}

pub struct Case {
    pub id: &'static str,
    pub name: &'static str,
    pub passed: bool,
    pub evidence: Vec<String>,
    /// C4's malformed images: what each was, and whether it was refused or accepted and run.
    pub images: Vec<ImageOutcome>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Refused at create, with its status and error text.
    Refused { status: i32, text: String },
    /// Created and run for every frame asked.
    AcceptedAndRan { frames: u64 },
    /// Created, and a frame refused with a status: a clean stop, not harm.
    AcceptedAndStopped { frame: u64, status: i32 },
    /// Created, and the frames did not finish within the deadline.
    Hung { seconds: u64 },
}

impl Outcome {
    pub fn name(&self) -> &'static str {
        match self {
            Outcome::Refused { .. } => "refused",
            Outcome::AcceptedAndRan { .. } => "accepted and ran",
            Outcome::AcceptedAndStopped { .. } => "accepted and stopped",
            Outcome::Hung { .. } => "hung",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ImageOutcome {
    pub image: &'static str,
    pub outcome: Outcome,
}

pub struct Report {
    pub library: String,
    /// The image's name, in a corpus run's report for one image; a single-image report carries none.
    pub image: Option<String>,
    pub abi: String,
    pub id: String,
    pub version: String,
    pub frames: u64,
    pub cases: Vec<Case>,
}

impl Report {
    pub fn passed(&self) -> bool {
        !self.cases.is_empty() && self.cases.iter().all(|c| c.passed)
    }

    pub fn json(&self) -> String {
        let mut j = Json::new();
        j.begin_object().field_str("kit", concat!("emusen-core-conform ", env!("CARGO_PKG_VERSION"))).field_str("library", &self.library);
        if let Some(image) = &self.image {
            j.field_str("image", image);
        }
        j.field_str("abi", &self.abi).field_str("id", &self.id).field_str("version", &self.version).field_uint("frames", self.frames);
        j.field_bool("passed", self.passed()).key("cases");
        cases_json(&mut j, &self.cases);
        j.end_object();
        j.finish()
    }
}

/// The cases as a report lists them: each with its verdict and evidence, and C4's images with their outcomes.
pub(crate) fn cases_json(j: &mut Json, cases: &[Case]) {
    j.begin_array();
    for c in cases {
        j.begin_object().field_str("id", c.id).field_str("name", c.name).field_bool("passed", c.passed).field_strs("evidence", &c.evidence);
        if !c.images.is_empty() {
            j.key("images").begin_array();
            for i in &c.images {
                j.begin_object().field_str("image", i.image).field_str("outcome", i.outcome.name());
                match &i.outcome {
                    Outcome::Refused { status, text } => j.field_int("status", *status as i64).field_str("text", text),
                    Outcome::AcceptedAndRan { frames } => j.field_uint("frames", *frames),
                    Outcome::AcceptedAndStopped { frame, status } => j.field_uint("frame", *frame).field_int("status", *status as i64),
                    Outcome::Hung { seconds } => j.field_uint("seconds", *seconds),
                };
                j.end_object();
            }
            j.end_array();
        }
        j.end_object();
    }
    j.end_array();
}

/// A case's findings: a failure is a line, a note is a line that does not fail it.
pub(crate) struct Check {
    pub(crate) fails: Vec<String>,
    notes: Vec<String>,
}

impl Check {
    pub(crate) fn new() -> Check {
        Check { fails: Vec::new(), notes: Vec::new() }
    }

    pub(crate) fn that(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok {
            self.fails.push(what());
        }
    }

    pub(crate) fn note(&mut self, what: impl Into<String>) {
        self.notes.push(what.into());
    }

    pub(crate) fn done(self, id: &'static str, name: &'static str) -> Case {
        let passed = self.fails.is_empty();
        let mut evidence = self.fails;
        evidence.extend(self.notes);
        Case { id, name, passed, evidence, images: Vec::new() }
    }
}

/// What a run of frames observed: the digests, and the events and shapes C6 and C7 judge.
#[derive(Default)]
pub(crate) struct Trace {
    pub(crate) digests: Digests,
    pub(crate) problems: Vec<String>,
    pub(crate) state_size_events: Vec<u64>,
    /// The places a drive named (`MEDIA_SEEK`, since 1.4), as (drive, file, byte), for C18.
    pub(crate) places: Vec<(u32, u32, i64)>,
    /// At the marked frame: the digests up to it and the state saved there; `since` is the digests from it on.
    pub(crate) mark: Option<(Digests, Result<Vec<u8>, i64>)>,
    pub(crate) since: Digests,
    /// `digests` and `since` with the pictures of the first `Session::settles` frames left out, for a run compared with
    /// one given a state there (EmuSen_CoreAPI.md §28.10).
    pub(crate) settled: Digests,
    pub(crate) since_settled: Digests,
    /// The first frame of the watched machine whose state changed size with no STATE_SIZE event before it, for C7.
    pub(crate) size_problem: Option<String>,
}

/// C6's run as C8's first: both halves' digests, the state between them, the end state and machine info.
pub(crate) struct FirstRun {
    pub(crate) frames: u64,
    pub(crate) first: Digests,
    pub(crate) second: Digests,
    pub(crate) second_settled: Digests,
    pub(crate) middle: Vec<u8>,
    pub(crate) end: u64,
    pub(crate) info: Option<String>,
}

pub(crate) struct Session<'a> {
    pub(crate) lib: &'a Lib,
    pub(crate) opts: &'a Options,
    pub(crate) script: Script,
    pub(crate) statuses: BTreeSet<i32>,
    /// Frames advance through `debug_run_frame` with the tables `arm` set, for C15.
    pub(crate) observed: bool,
    /// C6's run, kept for the C8 that follows it.
    pub(crate) first: Option<FirstRun>,
    /// The frames after a load whose pictures the last machine made declares may differ (since 1.5, §6.9).
    pub(crate) settles: u64,
    /// C7's machine that never loads, and its state's size when made, watched after every frame until a STATE_SIZE event.
    pub(crate) size_watch: Option<(api::M, i64)>,
    /// The core claims `BORROW`, so the session lends its image and media files to each machine it makes (§28.20); C12's host of 1.0 cannot.
    pub(crate) lends: bool,
}

impl<'a> Session<'a> {
    /// `create`'s flags for the session's image: lent where the session lends.
    pub(crate) fn lent(&self) -> u32 {
        if self.lends { flags::CREATE_LENT } else { 0 }
    }

    /// `media_insert`'s flags for the session's image: lent where the session lends.
    pub(crate) fn media_lent(&self) -> u32 {
        if self.lends { flags::MEDIA_LENT } else { 0 }
    }

    pub(crate) fn machine(&mut self, settings: &str) -> Result<Machine<'a>, String> {
        match self.lib.create_from(&self.opts.image, settings, &api::slices(&self.opts.files), 1, self.lent()) {
            Ok(m) => {
                self.settles = picture_settles(&m);
                Ok(m)
            }
            Err((code, text)) => {
                self.statuses.insert(code);
                Err(format!("create refused the image: status {code} ({text})"))
            }
        }
    }

    /// Frames `from` to `from + count` of the script on `m`; rendering skipped on odd frames when `skip_odd`.
    pub(crate) fn play(&mut self, m: &Machine<'_>, from: u64, count: u64, skip_odd: bool) -> Result<Trace, String> {
        self.play_marked(m, from, count, skip_odd, None)
    }

    /// `play`, and before frame `mark` the state saved and the buttons stated again, as a run split there would do.
    pub(crate) fn play_marked(&mut self, m: &Machine<'_>, from: u64, count: u64, skip_odd: bool, mark: Option<u64>) -> Result<Trace, String> {
        let mut t = Trace::default();
        let mut masks = [0u32; 8];
        for &(f, port, set, clear) in &self.script.steps {
            if f < from && (port as usize) < masks.len() {
                masks[port as usize] = (masks[port as usize] | set) & !clear;
            }
        }
        for (port, &mask) in masks.iter().enumerate() {
            m.set_buttons(port as u32, mask, u32::MAX);
        }
        let mut shape: Option<(i32, i32)> = None;
        let mut rate: Option<i32> = None;
        let mut pending: Vec<(u64, i32)> = Vec::new();
        let mut rate_events: Vec<(u64, i32)> = Vec::new();
        let mut skipping = false;
        let mut outputs = declared_outputs(m);
        for f in from..from + count {
            progress::beat();
            if mark == Some(f) {
                t.mark = Some((t.digests, m.save(0)));
                t.since = Digests::default();
                t.since_settled = Digests::default();
                for (port, &mask) in masks.iter().enumerate() {
                    m.set_buttons(port as u32, mask, u32::MAX);
                }
            }
            for &(sf, port, set, clear) in self.script.steps.iter().filter(|s| s.0 == f) {
                if (port as usize) < masks.len() {
                    let before = masks[port as usize];
                    masks[port as usize] = (before | set) & !clear;
                    m.set_buttons(port, masks[port as usize], before ^ masks[port as usize]);
                }
                let _ = sf;
            }
            let skip = skip_odd && f % 2 == 1;
            if skip != skipping {
                m.set_options(skip as u32);
                skipping = skip;
            }
            if self.observed {
                observed_frame(m).map_err(|e| format!("frame {f}: {e}"))?;
            } else if let Err(code) = m.advance() {
                self.statuses.insert(code);
                return Err(format!("advance failed at frame {f}: status {code} ({})", m.last_error()));
            }
            if !skip {
                m.present();
            }
            let events: Vec<Event> = m.events();
            for e in &events {
                match e.kind {
                    event::AUDIO_RATE => rate_events.push((f, e.a as i32)),
                    event::STATE_SIZE => t.state_size_events.push(f),
                    event::MEDIA_SEEK => t.places.push(((e.a >> 32) as u32, e.a as u32, e.b)),
                    event::MACHINE_INFO => outputs = declared_outputs(m),
                    event::OUTPUT => {
                        let (port, output) = ((e.a >> 32) as u32, e.a as u32);
                        if !outputs.contains(&(port, output)) || !(0..=0xFFFF).contains(&e.b) {
                            t.problems.push(format!("frame {f}: OUTPUT names port {port}'s output {output} at level {}, which machine info's ports[].outputs do not declare in 0 to 65535", e.b));
                        }
                    }
                    _ => {}
                }
            }
            if let Some((_, size0)) = self.size_watch.filter(|w| w.0 == m.h) {
                let now = m.state_size(0);
                if events.iter().any(|e| e.kind == event::STATE_SIZE) {
                    self.size_watch = None;
                } else if now != size0 {
                    t.size_problem = Some(format!("frame {f}: the state's size went from {size0} to {now} with no STATE_SIZE event"));
                    self.size_watch = None;
                }
            }
            if !skip {
                match m.frame_info() {
                    Err(code) => t.problems.push(format!("frame {f}: frame_info refused with {code}")),
                    Ok(fi) => {
                        let picture = m.frame();
                        let hash = digest::frame_hash(&picture);
                        t.digests.frame_hashed(hash);
                        t.since.frame_hashed(hash);
                        if f >= from + self.settles {
                            t.settled.frame_hashed(hash);
                        }
                        if mark.is_some_and(|k| f >= k + self.settles) {
                            t.since_settled.frame_hashed(hash);
                        }
                        frame_checks(f, &fi, picture.len(), &mut t.problems);
                        let now = (fi.width, fi.height);
                        if shape.is_some_and(|s| s != now) && !events.iter().any(|e| e.kind == event::GEOMETRY && (e.a, e.b) == (now.0 as i64, now.1 as i64)) {
                            t.problems.push(format!("frame {f}: the picture became {}x{} with no GEOMETRY event before it", now.0, now.1));
                        }
                        shape = Some(now);
                    }
                }
            }
            for (samples, r) in m.drain_audio() {
                t.digests.sound(&samples);
                t.since.sound(&samples);
                t.settled.sound(&samples);
                t.since_settled.sound(&samples);
                if rate.is_some_and(|old| old != r) {
                    pending.push((f, r));
                }
                rate = Some(r);
            }
        }
        for (f, r) in pending {
            if !rate_events.iter().any(|&(ef, er)| er == r && ef + 1 >= f && ef <= f + 1) {
                t.problems.push(format!("frame {f}: samples changed to {r} Hz with no AUDIO_RATE event of that rate in this frame or the next"));
            }
        }
        Ok(t)
    }

    pub(crate) fn state_digest(&mut self, m: &Machine<'_>) -> Result<u64, String> {
        m.save(0).map(|s| digest::frame_hash(&s)).map_err(|e| {
            self.statuses.insert(e as i32);
            format!("state_save failed with {e}")
        })
    }
}

/// Machine info's `state.picture_settles` (since 1.5), 0 where it is absent or the info cannot be read.
fn picture_settles(m: &Machine<'_>) -> u64 {
    m.machine_info().ok().and_then(|t| parse(&t)).and_then(|v| v.get("state")?.get("picture_settles")?.as_i64()).map_or(0, |n| n.max(0) as u64)
}

/// Whether the pictures after a load can be held to the session's bound over a run's second half of `half` frames: a
/// bound above the maximum, or one that leaves no frame to compare, fails the case (§28.10). The note to add, if any.
pub(crate) fn settle_bound(s: &Session<'_>, half: u64, c: &mut Check) -> Option<String> {
    let max = emusen_native::core::PICTURE_SETTLES_MAX as u64;
    c.that(s.settles <= max, || format!("machine info declares its pictures settle {} frames after a load, more than the {max} allowed", s.settles));
    c.that(s.settles < half, || format!("machine info declares its pictures settle {} frames after a load, which leaves none of the {half} frames after it to compare: run more than {} frames", s.settles, 2 * s.settles));
    (s.settles > 0).then(|| format!("; pictures after the load compared from its frame {} on, machine info's state.picture_settles being {}", s.settles + 1, s.settles))
}

fn frame_checks(f: u64, fi: &FrameInfo, copied: usize, problems: &mut Vec<String>) {
    if fi.bytes != copied as i64 {
        problems.push(format!("frame {f}: frame_info says {} bytes, frame_copy gives {copied}", fi.bytes));
    }
    if fi.format != 0 {
        problems.push(format!("frame {f}: format {} was not offered (only RGBA8888)", fi.format));
    }
    if fi.width <= 0 || fi.height <= 0 || (fi.stride as i64) * (fi.height as i64) > fi.bytes || fi.stride < fi.width * 4 {
        problems.push(format!("frame {f}: {}x{} with stride {} does not fit {} bytes", fi.width, fi.height, fi.stride, fi.bytes));
    }
    // Since 1.13 (EmuSen_CoreAPI.md §6.35): the console's lines in a picture drawn at a whole multiple of them.
    if fi.lines != 0 && (fi.lines < 0 || fi.height <= 0 || fi.height % fi.lines != 0) {
        problems.push(format!("frame {f}: frame_info's lines are {}, which do not divide its height of {}", fi.lines, fi.height));
    }
}

/// Since 1.17: each output machine info declares, as (port, output), which every `OUTPUT` must name (EmuSen_CoreAPI.md §6.42).
fn declared_outputs(m: &Machine<'_>) -> Vec<(u32, u32)> {
    let info = m.machine_info().ok().and_then(|t| parse(&t));
    let ports = info.as_ref().and_then(|i| i.get("ports")).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    ports
        .iter()
        .flat_map(|p| {
            let port = p.get("port").and_then(Value::as_i64).unwrap_or(-1) as u32;
            p.get("outputs").and_then(Value::as_array).into_iter().flatten().filter_map(move |o| Some((port, o.get("output")?.as_i64()? as u32)))
        })
        .collect()
}

pub(crate) fn parse(text: &str) -> Option<Value> {
    serde_json::from_str::<Value>(&text).ok()
}

pub(crate) fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_str().map(str::to_owned)).collect()
}

/// A report's heading for the library at `path`, its cases still to come.
pub(crate) fn heading(path: &Path, lib: Option<&Lib>, frames: u64) -> Report {
    let info = lib.and_then(|l| l.info().ok()).and_then(|t| parse(&t));
    let field = |k: &str| info.as_ref().and_then(|i| i.get(k)).and_then(Value::as_str).unwrap_or("").to_owned();
    Report { library: path.display().to_string(), image: None, abi: field("abi"), id: field("id"), version: field("version"), frames, cases: Vec::new() }
}

/// A session on `lib` with the author's input, or port 0's buttons of the info's first controller in turn.
fn session<'a>(lib: &'a Lib, opts: &'a Options) -> Session<'a> {
    let bits: Vec<u32> = lib
        .info()
        .ok()
        .and_then(|t| parse(&t))
        .as_ref()
        .and_then(|i| i.get("systems")?.as_array()?.first()?.get("controllers")?.as_array()?.first()?.get("buttons")?.as_array().map(|b| b.to_vec()))
        .unwrap_or_default()
        .iter()
        .filter_map(|b| b.get("bit").and_then(Value::as_i64).map(|v| v as u32))
        .collect();
    let script = opts.script.clone().unwrap_or_else(|| Script::default_for(&bits));
    Session { lib, opts, script, statuses: BTreeSet::new(), observed: false, first: None, settles: 0, size_watch: None, lends: lib.claims(caps::BORROW) }
}

/// Runs every case on the library at `path`.
pub fn run(path: &Path, opts: &Options) -> Report {
    let lib = match Lib::open(path) {
        Ok(lib) => lib,
        Err(why) => {
            let mut report = heading(path, None, opts.frames);
            report.cases.push(Case { id: "C1", name: "loading", passed: false, evidence: vec![why], images: Vec::new() });
            return report;
        }
    };
    let mut report = heading(path, Some(&lib), opts.frames);
    let info_text = lib.info().unwrap_or_default();
    let mut s = session(&lib, opts);
    report.cases.push(c1(&lib));
    report.cases.push(c2(&lib, &info_text));
    report.cases.push(c3(&lib));
    report.cases.push(c4(&mut s, path, C4::ALL));
    report.cases.push(c5(&mut s));
    report.cases.push(c6(&mut s));
    report.cases.push(c7(&mut s));
    report.cases.push(c8(&mut s));
    report.cases.push(c9(&mut s));
    report.cases.push(c10(&mut s));
    report.cases.push(c11(&mut s));
    report.cases.push(c12(&mut s));
    report.cases.push(c13(&mut s));
    report.cases.push(c14(&mut s));
    report.cases.push(c15(&mut s));
    if lib.claims(caps::MEDIA) {
        report.cases.push(c16(&mut s));
    }
    report.cases.push(c17(&mut s));
    report.cases.push(c18(&mut s));
    report.cases.push(c19(&mut s));
    report.cases.push(c20(&mut s));
    report.cases.push(c21(&mut s));
    report.cases.push(c22(&mut s));
    report.cases.push(c23(&mut s));
    report.cases.push(c24(&mut s));
    report.cases.push(c25(&mut s));
    report
}

/// The cases whose answer does not depend on the image, run on one image of the author's: C1-C3, C4's empty and
/// garbage images and its defaults, C5, C9, C10, C12, C13 and C15. C11 follows the images, since it needs every
/// status the run returned (`core_c11`). With the library's own report heading, and the statuses returned so far.
pub(crate) fn core_cases(path: &Path, opts: &Options) -> (Report, BTreeSet<i32>) {
    let lib = match Lib::open(path) {
        Ok(lib) => lib,
        Err(why) => {
            let mut report = heading(path, None, opts.frames);
            report.cases.push(Case { id: "C1", name: "loading", passed: false, evidence: vec![why], images: Vec::new() });
            return (report, BTreeSet::new());
        }
    };
    let mut report = heading(path, Some(&lib), opts.frames);
    let info_text = lib.info().unwrap_or_default();
    let mut s = session(&lib, opts);
    report.cases.push(c1(&lib));
    report.cases.push(c2(&lib, &info_text));
    report.cases.push(c3(&lib));
    report.cases.push(c4(&mut s, path, C4::CORE));
    report.cases.push(c5(&mut s));
    // C9, C10, C12 and C13 make machines of their own, so each runs at once on its own Lib and session, C12's host never another's; C15, C22, C23 and C25 keep theirs, in order (EmuSen_CoreAPI.md §28.21).
    let alone: [(&'static str, fn(&mut Session<'_>) -> Case); 4] = [("C9", c9), ("C10", c10), ("C12", c12), ("C13", c13)];
    let (apart, chain) = std::thread::scope(|scope| {
        let running: Vec<_> = alone.iter().map(|&(id, case)| scope.spawn(move || match Lib::open(path) {
            Ok(own_lib) => {
                let mut own = session(&own_lib, opts);
                let found = case(&mut own);
                (found, own.statuses)
            }
            Err(why) => (Case { id, name: "loading", passed: false, evidence: vec![why], images: Vec::new() }, BTreeSet::new()),
        })).collect();
        let chain = [c15(&mut s), c22(&mut s), c23(&mut s), c25(&mut s)];
        (running.into_iter().map(|r| r.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))).collect::<Vec<_>>(), chain)
    });
    for (found, statuses) in apart {
        report.cases.push(found);
        s.statuses.extend(statuses);
    }
    report.cases.extend(chain);
    (report, s.statuses)
}

/// C11 on the reference image, with every status the per-core and per-image cases returned.
pub(crate) fn core_c11(path: &Path, opts: &Options, statuses: BTreeSet<i32>) -> Case {
    match Lib::open(path) {
        Ok(lib) => {
            let mut s = session(&lib, opts);
            s.statuses = statuses;
            c11(&mut s)
        }
        Err(why) => Case { id: "C11", name: "error paths", passed: false, evidence: vec![why], images: Vec::new() },
    }
}

/// The cases that depend on the image: C4's half image and firmware rule, C6, C7, C8 (its first run C6's), C14 and
/// C16 to C21 and C24.
pub(crate) fn image_cases(lib: &Lib, path: &Path, opts: &Options) -> (Vec<Case>, BTreeSet<i32>) {
    let mut s = session(lib, opts);
    let mut cases = vec![c4(&mut s, path, C4::IMAGE), c6(&mut s), c7(&mut s), c8(&mut s), c14(&mut s)];
    if lib.claims(caps::MEDIA) {
        cases.push(c16(&mut s));
    }
    cases.push(c17(&mut s));
    cases.push(c18(&mut s));
    cases.push(c19(&mut s));
    cases.push(c20(&mut s));
    cases.push(c21(&mut s));
    cases.push(c24(&mut s));
    (cases, s.statuses)
}

#[cfg(test)]
mod tests;
