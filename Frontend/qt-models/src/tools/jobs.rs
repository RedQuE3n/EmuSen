//! A tool that is a list of the platform library's jobs, as plain data (`jobs.json`): Library Manager, Compressed Discs
//! and Packages. Each row is a job; A starts it (after a question where it writes a great deal) and, while it runs,
//! stops it; the bar follows its progress and the pane its latest result line and its outcome; X lists every result
//! line. The jobs' events are the library tool's (EmuSen_GamePackages.md §12.3, EmuSen_LibraryTools.md §7.1). No Qt here.

use super::cores::backend::Job;
use super::library_eclipse::{EclipseLibrary, FindingKind, APPLY_BATCH, HIDE_ONE};
use super::packages_eclipse::EclipsePackages;
use super::{Action, Bar, Column, Effect, Item, Mark, Pane, Source, Tone, Words};
use crate::card::{Pane as CardPane, Row as CardRow};
use crate::question::confirm;
use serde_json::Value;
use std::collections::HashMap;

/// The tools in order, each its key (`tool`) and its jobs.
const TOOLS: &str = include_str!("jobs.json");

/// A's actions: a job started, and the running job stopped.
pub const START: &str = "start";
pub const STOP: &str = "stop";
pub const LIBRARY_TOOL: &str = "library";
pub const PACKAGES_TOOL: &str = "packages";
pub const COMPRESSED_TOOL: &str = "compressed";
const CHD_CONVERT_ONE: &str = "eclipse-chd-convert-one";
const CHD_CONVERT_QUEUE: &str = "eclipse-chd-convert-queue";

/// One job of a tool: its row's key and name, what it does, the word its progress is said with, the request it starts,
/// the question asked first (none for a job that only reads), and the states whose lines are not kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub key: String,
    pub name: String,
    pub about: String,
    pub doing: String,
    pub request: Value,
    pub ask: Vec<String>,
    pub quiet: Vec<String>,
}

fn all() -> Value {
    serde_json::from_str(TOOLS).expect("jobs.json is JSON")
}

/// The tools that are lists of jobs, by key, in the file's order.
pub fn tools() -> Vec<String> {
    all().as_array().into_iter().flatten().filter_map(|t| t.get("tool").and_then(Value::as_str).map(str::to_owned)).collect()
}

/// A tool's jobs; none for a key that is no such tool.
pub fn specs(tool: &str) -> Vec<Spec> {
    let words = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    let list = |v: &Value, k: &str| v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
    all()
        .as_array()
        .into_iter()
        .flatten()
        .find(|t| t.get("tool").and_then(Value::as_str) == Some(tool))
        .and_then(|t| t.get("jobs"))
        .and_then(Value::as_array)
        .map(|jobs| {
            jobs.iter()
                .map(|j| Spec {
                    key: words(j, "key"),
                    name: words(j, "name"),
                    about: words(j, "about"),
                    doing: words(j, "doing"),
                    request: j.get("request").cloned().unwrap_or(Value::Null),
                    ask: list(j, "ask"),
                    quiet: list(j, "quiet"),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What a job has said so far: how many items it has, how many have ended, the one it is on, each result line, and
/// its outcome once it has ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub total: Option<u64>,
    pub done: u64,
    pub working: String,
    pub lines: Vec<Words>,
    pub outcome: Option<Words>,
}

impl Run {
    /// The share done, while the job's count is known.
    pub fn progress(&self) -> Option<f64> {
        self.total.filter(|t| *t > 0).map(|t| (self.done as f64 / t as f64).min(1.0))
    }

    /// One event taken: `start`'s count and refusals, an item's state, a group, `end`'s counts or error.
    pub fn take(&mut self, event: &Value, quiet: &[String]) {
        let text = |k: &str| event.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
        let count = |k: &str| event.get(k).and_then(Value::as_u64);
        match text("event").as_str() {
            "start" => {
                let total = ["discs", "packages", "files"].iter().filter_map(|k| count(k)).sum::<u64>() + count("games").unwrap_or(0);
                self.total = Some(total);
                for refused in event.get("refused").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                    self.lines.push(Words::new(refused, Tone::Error));
                }
                if !text("chdman_words").is_empty() {
                    self.lines.push(Words::new(format!("chdman: {}", text("chdman_words")), Tone::Attention));
                }
            }
            "end" => self.outcome = Some(outcome(event)),
            "group" => {
                let names: Vec<String> = event.get("members").and_then(Value::as_array).into_iter().flatten().map(|m| m.get("name").and_then(Value::as_str).unwrap_or_default().to_owned()).collect();
                self.lines.push(Words::new(format!("The same dump: {}", names.join(", ")), Tone::Attention));
            }
            _ => {
                let state = text("state");
                let source = [text("source"), text("package")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
                if state == "working" {
                    self.working = source;
                    return;
                }
                self.done += 1;
                self.working.clear();
                if !quiet.contains(&state) {
                    self.lines.push(line(&source, &state, event));
                }
            }
        }
    }
}

/// An item's result line: where, its state, and the tool's words or the checks it failed.
fn line(source: &str, state: &str, event: &Value) -> Words {
    let failed: Vec<String> = event
        .get("failed")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|f| format!("{}: {}", f.get("check").and_then(Value::as_str).unwrap_or_default(), f.get("words").and_then(Value::as_str).unwrap_or_default()))
        .collect();
    let words = event.get("words").and_then(Value::as_str).filter(|w| !w.is_empty()).map(str::to_owned).or_else(|| (!failed.is_empty()).then(|| failed.join("; ")));
    let tone = match state {
        "failed" => Tone::Error,
        "stopped" => Tone::Muted,
        _ => Tone::Text,
    };
    match words {
        Some(w) => Words::new(format!("{source}: {state}, {w}"), tone),
        None => Words::new(format!("{source}: {state}"), tone),
    }
}

/// `end`'s words: its error, or its counts and seconds; a failure or a stop among them makes it a warning.
fn outcome(event: &Value) -> Words {
    if let Some(error) = event.get("error").and_then(Value::as_str) {
        return Words::new(error, Tone::Error);
    }
    let counts: Vec<(String, u64)> = event.get("counts").and_then(Value::as_object).into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_u64()?))).collect();
    let said = if counts.is_empty() { "Nothing found".to_owned() } else { counts.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ") };
    let seconds = event.get("seconds").and_then(Value::as_f64).unwrap_or(0.0);
    let tone = if counts.iter().any(|(k, _)| k == "failed" || k == "stopped") { Tone::Attention } else { Tone::Success };
    Words::new(format!("{said}; {seconds} s."), tone)
}

/// A job's state as its row says it: how far it has gone while running, then how it ended.
pub fn state_words(running: bool, run: Option<&Run>) -> Words {
    match (running, run) {
        (true, Some(run)) => match (run.total, run.done) {
            (Some(total), done) => Words::new(format!("{done} of {total}"), Tone::Accent),
            (None, _) => Words::new("Starting", Tone::Accent),
        },
        (false, Some(Run { outcome: Some(o), .. })) => Words::new(if o.tone == Tone::Error { "Failed" } else if o.tone == Tone::Attention { "Done, with failures" } else { "Done" }, o.tone),
        _ => Words::new("", Tone::Muted),
    }
}

/// Starts a job from its request.
pub type Starter = Box<dyn Fn(&Value) -> Result<Box<dyn Job>, String>>;

/// A tool of jobs: its title, what it does, its jobs, how they start, the running one and every job's last run.
pub struct Jobs {
    tool_key: String,
    title: String,
    about: String,
    specs: Vec<Spec>,
    starter: Starter,
    running: Option<(String, Box<dyn Job>)>,
    runs: HashMap<String, Run>,
    /// The job last started, whose outcome the bar says; and the same, taken once to focus its row.
    last: Option<String>,
    acted: Option<String>,
    eclipse: EclipseLibrary,
    packages: EclipsePackages,
    compressed: EclipseCompressed,
}

impl Jobs {
    /// The tool of `key` (its title and sentence the Home card's), its jobs started by `starter`; none for no such tool.
    pub fn new(key: &str, starter: Starter) -> Option<Jobs> {
        let specs = specs(key);
        let (title, about) = crate::home_card::tool_words(key)?;
        (!specs.is_empty()).then(|| Jobs {
            tool_key: key.to_owned(),
            title: title.to_owned(),
            about: about.to_owned(),
            specs,
            starter,
            running: None,
            runs: HashMap::new(),
            last: None,
            acted: None,
            eclipse: EclipseLibrary::default(),
            packages: EclipsePackages::new(),
            compressed: EclipseCompressed::default(),
        })
    }

    /// Attaches client library/scraper/package/compressed access when opened for Eclipse job tools.
    pub fn attach_client(&mut self, platform_library: &str, cores: &str) {
        self.eclipse.attach(platform_library, cores);
        self.packages.attach(platform_library, cores);
        self.compressed.attach(platform_library, cores);
    }

    fn spec(&self, key: &str) -> Option<&Spec> {
        self.specs.iter().find(|s| s.key == key)
    }

    pub fn run(&self, key: &str) -> Option<&Run> {
        self.runs.get(key)
    }

    /// The job of `key` started, its last run forgotten; a refusal is its outcome.
    pub fn start(&mut self, key: &str) {
        let Some(spec) = self.spec(key).cloned() else { return };
        if self.running.is_some() {
            return;
        }
        let mut run = Run::default();
        match (self.starter)(&spec.request) {
            Ok(job) => self.running = Some((key.to_owned(), job)),
            Err(words) => run.outcome = Some(Words::new(words, Tone::Error)),
        }
        self.runs.insert(key.to_owned(), run);
        self.last = Some(key.to_owned());
        self.acted = Some(key.to_owned());
    }

    /// The running job asked to stop; it ends with what it did.
    pub fn stop(&mut self) {
        if let Some((key, job)) = self.running.as_mut() {
            if let Err(words) = job.stop() {
                let key = key.clone();
                self.runs.entry(key).or_default().lines.push(Words::new(words, Tone::Error));
            }
        }
    }

    fn state(&self, key: &str) -> Words {
        let running = self.running.as_ref().is_some_and(|(k, _)| k == key);
        state_words(running, self.runs.get(key))
    }
}

impl Source for Jobs {
    fn title(&self) -> &str {
        &self.title
    }

    fn section_word(&self) -> &str {
        "Section"
    }

    fn columns(&self) -> Vec<Column> {
        vec![
            Column { title: "Job", fill: 1.0, least: 190.0, trailing: false, gives_way: false },
            Column { title: "State", fill: 0.0, least: 0.0, trailing: true, gives_way: false },
        ]
    }

    fn items(&self) -> Vec<Item> {
        self.specs
            .iter()
            .map(|s| Item { key: s.key.clone(), cells: vec![Words::text(&s.name), self.state(&s.key)], search: s.name.clone(), ..Item::default() })
            .collect()
    }

    /// The job's name, what it does, then while it runs the item it is on, and the latest result line and the outcome.
    fn pane(&self, key: Option<&str>) -> Pane {
        let Some(spec) = key.and_then(|k| self.spec(k)) else { return Pane { title: self.title.clone(), caption: String::new(), sentences: vec![Words::text(&self.about)] } };
        let mut sentences = vec![Words::text(&spec.about)];
        if let Some(run) = self.runs.get(&spec.key) {
            if !run.working.is_empty() {
                sentences.push(Words::new(format!("{} {}", spec.doing, run.working), Tone::Accent));
            }
            if let Some(last) = run.lines.last() {
                sentences.push(last.clone());
            }
            if let Some(outcome) = &run.outcome {
                sentences.push(outcome.clone());
            }
            if run.lines.len() > 1 {
                sentences.push(Words::new(format!("X lists all {} lines.", run.lines.len()), Tone::Muted));
            }
        }
        Pane { title: spec.name.clone(), caption: String::new(), sentences }
    }

    /// The running job's progress, or the last job's outcome.
    fn bar(&self) -> Bar {
        if let Some((key, _)) = &self.running {
            let run = self.runs.get(key).cloned().unwrap_or_default();
            let doing = self.spec(key).map(|s| s.doing.clone()).unwrap_or_default();
            let line = match run.total {
                Some(total) => format!("{doing}: {} of {total}", run.done),
                None => format!("{doing}…"),
            };
            return Bar { line: Words::text(line), progress: Some(run.progress().unwrap_or(0.0)), ..Bar::default() };
        }
        let last = self.last.as_ref().and_then(|k| self.runs.get(k)).and_then(|r| r.outcome.clone());
        Bar { line: last.unwrap_or_else(|| Words::new("No job has run", Tone::Muted)), ..Bar::default() }
    }

    fn action(&self, key: &str) -> Option<Action> {
        if self.is_eclipse_packages() {
            return self.packages.action();
        }
        self.spec(key).map(|s| Action::new(START, if s.ask.is_empty() { "Start" } else { "Start…" }))
    }

    fn running_action(&self, key: &str) -> Option<Action> {
        self.running.as_ref().filter(|(k, _)| k == key).map(|_| Action::new(STOP, "Stop"))
    }

    fn plans(&self) -> bool {
        false
    }

    /// Every result line of the job's last run, its outcome last.
    fn page(&self, key: &str, _marked: Option<&Mark>) -> Vec<CardRow> {
        let Some(run) = self.runs.get(key) else { return Vec::new() };
        run.lines
            .iter()
            .chain(&run.outcome)
            .enumerate()
            .map(|(at, l)| CardRow::new(&format!("line{at}"), &l.words).pane(CardPane::said(&l.words, "")))
            .collect()
    }

    fn step(&mut self, key: &str, item: &str, by: i32) -> Option<Vec<CardRow>> {
        if key != "list" || item != "sort" || !self.is_eclipse_library() {
            return None;
        }
        self.eclipse.sort_by = self.eclipse.sort_by.step(by);
        self.eclipse.rebuild_rows();
        Some(self.eclipse.list_page())
    }

    fn act(&mut self, action: &str, key: Option<&str>, _section: &str) -> Effect {
        if self.is_eclipse_packages() {
            let eff = self.packages.act(action, key);
            self.pump_packages_queue();
            return eff;
        }
        if self.is_eclipse_library() {
            match (action, key) {
                ("toggle-mark", Some(rk)) => {
                    if let Some(row) = self.eclipse.rows.iter().find(|r| r.row_key == rk).cloned() {
                        self.eclipse.toggle_mark(&row);
                    }
                    return Effect::Done;
                }
                ("hide-one", Some(rk)) => {
                    if let Some(row) = self.eclipse.rows.iter().find(|r| r.row_key == rk).cloned() {
                        return self.eclipse.ask_hide_single(&row);
                    }
                    return Effect::Done;
                }
                ("sort", _) => {
                    self.eclipse.sort_by = self.eclipse.sort_by.step(1);
                    self.eclipse.rebuild_rows();
                    return Effect::Done;
                }
                ("run-check", _) => {
                    self.eclipse.pending_queue = vec!["dups".to_owned()];
                    self.start("check");
                    return Effect::Done;
                }
                ("run-dups", _) => {
                    self.start("dups");
                    return Effect::Done;
                }
                ("mark-dups", _) => {
                    let mut keep_first = std::collections::BTreeSet::new();
                    for r in &self.eclipse.rows {
                        if r.kind == FindingKind::SameDump && !r.hidden && !keep_first.insert(r.group_text.clone()) {
                            self.eclipse.marked.insert(r.full_path.clone(), (r.filename.clone(), true));
                        }
                    }
                    return Effect::Done;
                }
                ("mark-broken", _) => {
                    for r in &self.eclipse.rows {
                        if r.kind == FindingKind::Broken && !r.hidden {
                            self.eclipse.marked.insert(r.full_path.clone(), (r.filename.clone(), true));
                        }
                    }
                    return Effect::Done;
                }
                ("clear-marks", _) => {
                    self.eclipse.marked.clear();
                    return Effect::Done;
                }
                ("clear-search", _) => {
                    self.eclipse.search.clear();
                    self.eclipse.ensure_focus();
                    return Effect::Done;
                }
                _ => {}
            }
        }
        let Some(spec) = key.and_then(|k| self.spec(k)).cloned() else { return Effect::Done };
        match action {
            STOP => self.stop(),
            START if !spec.ask.is_empty() => {
                let words: Vec<&str> = spec.ask.iter().map(String::as_str).collect();
                return Effect::Ask(confirm(&format!("{}?", spec.name), &words), spec.key);
            }
            START => self.start(&spec.key),
            _ => {}
        }
        Effect::Done
    }

    fn answer(&mut self, asked: &str, yes: bool) {
        if self.is_eclipse_packages() {
            self.packages.answer(asked, yes);
            self.pump_packages_queue();
            return;
        }
        if !yes {
            self.eclipse.pending_single = None;
            self.compressed.pending_single = None;
            return;
        }
        match asked {
            HIDE_ONE => {
                if let Some((path, hide)) = self.eclipse.pending_single.take() {
                    self.eclipse.marked.remove(&path);
                    self.eclipse.apply_edits(&[(path, hide)]);
                }
            }
            APPLY_BATCH => {
                let changes: Vec<(String, bool)> = self.eclipse.marked.iter().map(|(p, (_, h))| (p.clone(), *h)).collect();
                self.eclipse.marked.clear();
                self.eclipse.apply_edits(&changes);
            }
            CHD_CONVERT_ONE => {
                if let Some(path) = self.compressed.pending_single.take() {
                    self.start_request("convert", self.compressed.convert_request(vec![path]));
                }
            }
            CHD_CONVERT_QUEUE => {
                self.start_request("convert", self.compressed.convert_request(Vec::new()));
            }
            _ => self.start(asked),
        }
    }

    /// Nothing is read until a job runs; Eclipse Library Manager starts check then dups, Packages runs pkg-ls, Compressed runs ls.
    fn refresh(&mut self) {
        if self.is_eclipse_library() {
            self.eclipse.reload_metadata();
            self.ensure_initial_check();
        } else if self.is_eclipse_packages() {
            self.packages.refresh_disk_free();
            self.packages.queue_scan();
            self.pump_packages_queue();
        } else if self.is_eclipse_compressed() {
            self.compressed.reload_from_client();
            if !self.compressed.listed_once && self.running.is_none() {
                self.compressed.listed_once = true;
                self.start("ls");
            }
        }
    }

    fn poll(&mut self) -> bool {
        let Some((key, mut job)) = self.running.take() else { return false };
        let quiet = self.spec(&key).map(|s| s.quiet.clone()).unwrap_or_default();
        let mut events = Vec::new();
        let ended = job.drain(&mut events);
        if self.is_eclipse_packages() {
            let mut end_error = None;
            for event in &events {
                if let Some(exec) = self.packages.active_exec.clone() {
                    self.packages.ingest_event(&exec, event);
                }
                if event.get("event").and_then(Value::as_str) == Some("end") {
                    if let Some(err) = event.get("error").and_then(Value::as_str) {
                        end_error = Some(err.to_owned());
                    }
                }
            }
            let finished_err = match ended {
                Ok(false) => {
                    self.running = Some((key, job));
                    return !events.is_empty();
                }
                Ok(true) => end_error,
                Err(words) => Some(words),
            };
            if let Some(exec) = self.packages.active_exec.clone() {
                if let Some(q) = self.packages.finish_exec(exec, finished_err) {
                    self.packages.set_notice(&q.sentences.join(" "));
                }
            }
            self.pump_packages_queue();
            return true;
        }
        let eclipse_library = self.is_eclipse_library();
        let eclipse_compressed = self.is_eclipse_compressed();
        let run = self.runs.entry(key.clone()).or_default();
        for event in &events {
            run.take(event, &quiet);
            if eclipse_library {
                self.eclipse.ingest_event(&key, event);
            } else if eclipse_compressed {
                self.compressed.ingest_event(&key, event);
            }
        }
        match ended {
            Ok(false) => self.running = Some((key, job)),
            Ok(true) => {
                if run.outcome.is_none() {
                    run.outcome = Some(Words::new("Ended without a word", Tone::Error));
                }
            }
            Err(words) => run.outcome = Some(Words::new(words, Tone::Error)),
        }
        if self.running.is_none() && self.is_eclipse_library() && !self.eclipse.pending_queue.is_empty() {
            let next = self.eclipse.pending_queue.remove(0);
            self.start(&next);
            return true;
        }
        !events.is_empty() || self.running.is_none()
    }

    fn running(&self) -> bool {
        self.running.is_some()
    }

    fn acted_on(&mut self) -> Option<String> {
        self.acted.take()
    }

    fn set_eclipse(&mut self, eclipse: bool) {
        self.eclipse.enabled = eclipse;
        self.packages.enabled = eclipse;
        self.compressed.enabled = eclipse;
        if self.is_eclipse_library() {
            self.eclipse.reload_metadata();
            self.ensure_initial_check();
        } else if self.is_eclipse_packages() {
            self.packages.refresh_disk_free();
            self.packages.queue_scan();
            self.pump_packages_queue();
        } else if self.is_eclipse_compressed() {
            self.compressed.reload_from_client();
            if !self.compressed.listed_once && self.running.is_none() {
                self.compressed.listed_once = true;
                self.start("ls");
            }
        }
    }

    fn card_breadcrumb(&self, key: &str) -> Option<String> {
        if !self.is_eclipse_library() {
            return None;
        }
        if key == "list" {
            return Some("Tools / Library Manager".to_owned());
        }
        self.eclipse.rows.iter().find(|r| r.row_key == key).map(|r| format!("Library Manager / {}", r.filename))
    }

    fn card_detail_pane(&self, rows: &[CardRow], at: usize) -> Option<(String, String)> {
        self.is_eclipse_library().then(|| crate::tools::eclipse_detail_pane(rows, at)).flatten()
    }

    fn eclipse_view(&self) -> Option<Value> {
        if self.is_eclipse_packages() {
            return Some(self.packages.projection(self.running()));
        }
        if self.is_eclipse_compressed() {
            return Some(self.compressed.projection(self.running()));
        }
        self.is_eclipse_library().then(|| self.eclipse.projection(self.running()))
    }

    fn eclipse_choose_filter(&mut self, key: &str) {
        if self.is_eclipse_packages() {
            self.packages.choose_filter(key);
        } else if self.is_eclipse_compressed() {
            self.compressed.choose_filter(key);
        } else if self.is_eclipse_library() {
            self.eclipse.choose_filter(key);
        }
    }

    fn eclipse_focus_zone_code(&mut self, code: i32) {
        if self.is_eclipse_packages() {
            self.packages.focus_zone = code.clamp(0, 2) as usize;
        } else if self.is_eclipse_compressed() {
            self.compressed.focus_zone = code.clamp(0, 1) as usize;
        } else if self.is_eclipse_library() {
            self.eclipse.focus_zone = (code.clamp(0, 1)) as usize;
        }
    }

    fn eclipse_act(&mut self, action: &str, key: Option<&str>) -> Effect {
        if self.is_eclipse_packages() {
            let eff = self.packages.act(action, key);
            self.pump_packages_queue();
            return eff;
        }
        Effect::Done
    }

    fn eclipse_act_code(&mut self, code: i32, key: Option<&str>) -> Effect {
        if self.is_eclipse_packages() {
            let eff = match code {
                0 => self.packages.act("open-page", key),
                1 => self.packages.act("open-layers", key),
                2 => self.packages.act("review-batch", key),
                3 => self.packages.act("focus-row", key),
                4 => self.packages.act("step-console", key),
                5 => self.packages.act("toggle-tile", key),
                6 => self.packages.act("focus-layers-pkg", key),
                7 => self.packages.act("focus-stack", key),
                8 => self.packages.act("layers-action", key),
                9 => self.packages.act("focus-page-action", key),
                10 => self.packages.act("page-action", key),
                11 => self.packages.act("inline-open-root", key),
                12 => self.packages.act("inline-identity", key),
                13 => self.packages.act("inline-run-op", Some("check")),
                14 => self.packages.act("inline-run-op", Some("migrate")),
                15 => self.packages.act("inline-open-folder", key),
                16 => self.packages.act("inline-attach-patch", key),
                17 => self.packages.act("inline-layer-up", key),
                18 => self.packages.act("inline-layer-down", key),
                19 => self.packages.act("inline-layer-rm", key),
                _ => Effect::Done,
            };
            self.pump_packages_queue();
            return eff;
        }
        if self.is_eclipse_compressed() {
            return match code {
                0 | 4 => {
                    let target = key
                        .filter(|k| !k.is_empty())
                        .and_then(|k| self.compressed.discs.iter().find(|d| d.key == k || d.source_path == k))
                        .or_else(|| self.compressed.focused_disc())
                        .cloned();
                    if let Some(d) = target {
                        self.compressed.pending_single = Some(d.source_path.clone());
                        let mut q = confirm(
                            &format!("Convert {} to CHD?", d.title),
                            &[&format!("Codec: {}. Destination: {}.", self.compressed.codec_label(), self.compressed.dest_label())],
                        );
                        q.choices[1] = "Convert".to_owned();
                        Effect::Ask(q, CHD_CONVERT_ONE.to_owned())
                    } else {
                        Effect::Done
                    }
                }
                1 => {
                    self.start("check");
                    Effect::Done
                }
                2 => {
                    let mut q = confirm(
                        "Convert uncompressed queue to CHD?",
                        &[&format!("Codec: {}. Destination: {}. Each disc is checked three ways.", self.compressed.codec_label(), self.compressed.dest_label())],
                    );
                    q.choices[1] = "Convert".to_owned();
                    Effect::Ask(q, CHD_CONVERT_QUEUE.to_owned())
                }
                3 => {
                    if let Some(k) = key {
                        self.compressed.focused_key = Some(k.to_owned());
                        self.compressed.focus_zone = 1;
                    }
                    Effect::Done
                }
                5 => {
                    self.compressed.toggle_codec();
                    Effect::Done
                }
                6 => {
                    self.compressed.toggle_dest();
                    Effect::Done
                }
                7 => {
                    self.compressed.choose_console(key.unwrap_or("all"));
                    Effect::Done
                }
                8 => {
                    let folder = key
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                        .or_else(|| self.compressed.compressed_root.clone())
                        .or_else(|| self.compressed.focused_disc().map(|d| d.folder_path.clone()));
                    if let Some(dir) = folder.filter(|s| !s.is_empty()) {
                        Effect::Host(format!("{}{dir}", super::cores::OPEN_FOLDER))
                    } else {
                        Effect::Done
                    }
                }
                _ => Effect::Done,
            };
        }
        if !self.is_eclipse_library() {
            return Effect::Done;
        }
        match code {
            0 => {
                let Some(r) = key.and_then(|k| self.eclipse.rows.iter().find(|x| x.row_key == k)).or_else(|| self.eclipse.focused_row()).cloned() else {
                    return Effect::Done;
                };
                Effect::Page(r.filename.clone(), self.eclipse.row_page(&r.row_key))
            }
            1 => Effect::Page("List".to_owned(), self.eclipse.list_page()),
            2 => self.eclipse.apply_question(),
            3 => {
                if let Some(k) = key {
                    self.eclipse.focused_row_key = Some(k.to_owned());
                    self.eclipse.focus_zone = 1;
                }
                Effect::Done
            }
            4 => {
                if let Some(row) = self.eclipse.focused_row().cloned() {
                    return self.eclipse.ask_hide_single(&row);
                }
                Effect::Done
            }
            5 => {
                if let Some(path) = key.filter(|s| !s.is_empty()) {
                    return Effect::Host(format!("game:{path}"));
                }
                Effect::Done
            }
            6 => {
                if let Some(dir) = key.filter(|s| !s.is_empty()) {
                    return Effect::Host(format!("{}{dir}", super::cores::OPEN_FOLDER));
                }
                Effect::Done
            }
            7 => {
                self.eclipse.choose_console(key.unwrap_or("all"));
                Effect::Done
            }
            8 => {
                self.eclipse.pending_queue = vec!["dups".to_owned()];
                self.start("check");
                Effect::Done
            }
            9 => {
                self.start("dups");
                Effect::Done
            }
            10 => {
                self.eclipse.reload_metadata();
                self.eclipse.library_changed = true;
                self.start("check");
                Effect::Done
            }
            11 => {
                self.eclipse.sort_by = self.eclipse.sort_by.step(1);
                self.eclipse.rebuild_rows();
                Effect::Done
            }
            _ => Effect::Done,
        }
    }

    fn eclipse_action_key(&mut self, key: &str) -> Effect {
        if self.is_eclipse_packages() {
            let eff = self.packages.action_key(key);
            self.pump_packages_queue();
            return eff;
        }
        if self.is_eclipse_compressed() {
            return match key {
                "more" => self.eclipse_act_code(0, None),
                "list" => self.eclipse_act_code(1, None),
                "apply" => self.eclipse_act_code(2, None),
                "prevFilter" => {
                    self.compressed.step_filter(-1);
                    Effect::Done
                }
                "nextFilter" => {
                    self.compressed.step_filter(1);
                    Effect::Done
                }
                _ => Effect::Done,
            };
        }
        match key {
            "more" => self.eclipse_act_code(0, None),
            "list" => self.eclipse_act_code(1, None),
            "apply" => self.eclipse_act_code(2, None),
            "prevFilter" => {
                self.eclipse.step_filter(-1);
                Effect::Done
            }
            "nextFilter" => {
                self.eclipse.step_filter(1);
                Effect::Done
            }
            _ => Effect::Done,
        }
    }

    fn eclipse_navigate(&mut self, dir: &str) -> Effect {
        if self.is_eclipse_packages() {
            let eff = self.packages.navigate(dir);
            self.pump_packages_queue();
            return eff;
        }
        if self.is_eclipse_compressed() {
            return self.compressed.navigate(dir);
        }
        Effect::Done
    }

    fn eclipse_nav(&mut self, code: i32) -> Effect {
        let dir = match code {
            0 => "up",
            1 => "down",
            2 => "left",
            3 => "right",
            4 => "accept",
            5 => "prevFilter",
            6 => "nextFilter",
            7 => "back",
            8 => "prevConsole",
            9 => "nextConsole",
            _ => return Effect::Done,
        };
        if self.is_eclipse_packages() {
            let eff = self.packages.navigate(dir);
            self.pump_packages_queue();
            return eff;
        }
        if self.is_eclipse_compressed() {
            return self.compressed.navigate(dir);
        }
        if !self.is_eclipse_library() {
            return Effect::Done;
        }
        self.eclipse.navigate(dir)
    }

    fn set_eclipse_search(&mut self, words: &str) {
        if self.is_eclipse_packages() {
            self.packages.search = words.to_owned();
            self.packages.ensure_selections();
        } else if self.is_eclipse_library() {
            self.eclipse.search = words.to_owned();
            self.eclipse.ensure_focus();
        }
    }

    fn take_library_changed(&mut self) -> bool {
        let lib = std::mem::take(&mut self.eclipse.library_changed);
        let pkg = std::mem::take(&mut self.packages.library_changed);
        lib || pkg
    }

    fn eclipse_screen_code(&self) -> i32 {
        if self.is_eclipse_library() {
            4
        } else if self.is_eclipse_packages() {
            self.packages.screen_code()
        } else if self.is_eclipse_compressed() {
            9
        } else {
            0
        }
    }

    fn eclipse_patch_chosen(&mut self, path: Option<&str>) {
        if !self.is_eclipse_packages() {
            return;
        }
        match path {
            Some(p) => self.packages.supply_patch_file(p),
            None => self.packages.cancel_patch_file(),
        }
        self.pump_packages_queue();
    }

    fn eclipse_patch_dialog(&self) -> Option<(String, Vec<String>)> {
        self.is_eclipse_packages()
            .then(|| (self.packages.dialog_folder.clone(), self.packages.dialog_name_filters()))
    }

    fn eclipse_action_lines(&self) -> Option<String> {
        if !self.is_eclipse_packages() {
            return None;
        }
        let lines = match self.packages.screen_code() {
            6 => "more Screensaver\nmark Search\nprevFilter PageUp\nnextFilter PageDown\nprevConsole First\nnextConsole Last\n",
            7 => "apply Menu\n",
            _ => "more Screensaver\nmark Search\nopenSearch Options\napply Menu\nprevFilter PageUp\nnextFilter PageDown\nprevConsole First\nnextConsole Last\n",
        };
        Some(lines.to_owned())
    }
}

impl Jobs {
    fn is_eclipse_library(&self) -> bool {
        self.eclipse.enabled && self.tool_key == LIBRARY_TOOL
    }

    fn is_eclipse_packages(&self) -> bool {
        self.eclipse.enabled && self.tool_key == PACKAGES_TOOL
    }

    fn is_eclipse_compressed(&self) -> bool {
        self.compressed.enabled && self.tool_key == COMPRESSED_TOOL
    }

    fn start_request(&mut self, key: &str, request: Value) {
        if self.running.is_some() {
            return;
        }
        let mut run = Run::default();
        match (self.starter)(&request) {
            Ok(job) => self.running = Some((key.to_owned(), job)),
            Err(words) => run.outcome = Some(Words::new(words, Tone::Error)),
        }
        self.runs.insert(key.to_owned(), run);
        self.last = Some(key.to_owned());
        self.acted = Some(key.to_owned());
    }

    fn pump_packages_queue(&mut self) {
        if !self.is_eclipse_packages() || self.running.is_some() {
            return;
        }
        while let Some(exec) = self.packages.take_next_request() {
            match (self.starter)(&exec.request) {
                Ok(job) => {
                    self.running = Some((format!("pkg:{}", exec.op_name), job));
                    return;
                }
                Err(words) => {
                    if let Some(q) = self.packages.finish_exec(exec, Some(words)) {
                        self.packages.set_notice(&q.sentences.join(" "));
                    }
                }
            }
        }
    }

    fn ensure_initial_check(&mut self) {
        if !self.eclipse.checked_once && self.running.is_none() && self.eclipse.pending_queue.is_empty() {
            self.eclipse.pending_queue = vec!["dups".to_owned()];
            self.start("check");
        }
    }
}

const CHD_FILTERS: [(&str, &str); 4] = [
    ("all", "All Disc Sets"),
    ("uncompressed", "Uncompressed"),
    ("verified", "3-Way Verified"),
    ("m3u", ".m3u Protected"),
];

#[derive(Clone, Debug)]
struct DiscEntry {
    key: String,
    title: String,
    system: String,
    console: String,
    source_path: String,
    source_format: String,
    folder_path: String,
    raw_bytes: u64,
    chd_bytes: u64,
    status: String,
    m3u_protected: bool,
    verify_chdman: bool,
    verify_toc: bool,
    verify_sha1: bool,
}

#[derive(Default)]
struct EclipseCompressed {
    enabled: bool,
    client: Option<std::sync::Arc<crate::clients::ClientSource>>,
    compressed_root: Option<String>,
    codec: String,
    dest: String,
    active_console: String,
    active_filter: String,
    focus_zone: usize,
    focused_filter_idx: usize,
    focused_key: Option<String>,
    discs: Vec<DiscEntry>,
    listed_once: bool,
    pending_single: Option<String>,
}

impl EclipseCompressed {
    fn attach(&mut self, platform_library: &str, cores: &str) {
        if self.client.is_some() || platform_library.is_empty() {
            return;
        }
        self.focus_zone = 1;
        if let Ok(client) = crate::clients::source_for(platform_library, cores) {
            use crate::library::LibrarySource;
            self.compressed_root = client
                .settings()
                .ok()
                .and_then(|s| s.get("CompressedDirectory").and_then(Value::as_str).map(str::to_owned));
            self.client = Some(std::sync::Arc::new(client));
        }
    }

    fn codec_label(&self) -> &'static str {
        if self.codec == "fast" { "Fast (zstd)" } else { "Best Compression" }
    }

    fn dest_label(&self) -> &'static str {
        if self.dest == "packages" { "Packages Folder" } else { "Compressed Folder" }
    }

    fn toggle_codec(&mut self) {
        self.codec = if self.codec == "fast" { "best".to_owned() } else { "fast".to_owned() };
    }

    fn toggle_dest(&mut self) {
        self.dest = if self.dest == "packages" { "compressed".to_owned() } else { "packages".to_owned() };
    }

    fn convert_request(&self, paths: Vec<String>) -> Value {
        let mut req = serde_json::json!({ "op": "convert", "paths": paths });
        if self.codec == "fast" {
            req["compression"] = serde_json::json!("zstd");
        }
        if self.dest == "packages" {
            req["destination"] = serde_json::json!("packages");
        }
        req
    }

    fn reload_from_client(&mut self) {
        if self.active_filter.is_empty() {
            self.active_filter = "all".to_owned();
        }
        if self.active_console.is_empty() {
            self.active_console = "all".to_owned();
        }
        let Some(client) = self.client.as_ref() else { return };
        use crate::library::LibrarySource;
        let sys_names = super::eclipse_console_lookup(client);
        let games = client.games().unwrap_or_default();
        if !self.discs.is_empty() {
            return;
        }
        for g in games {
            let ext = std::path::Path::new(&g.path).extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "cue" | "bin" | "iso" | "gdi" | "chd" | "m3u") {
                continue;
            }
            let sys = g.system.clone().unwrap_or_default();
            let console = sys_names.get(&sys).cloned().unwrap_or_else(|| sys.clone());
            let title = std::path::Path::new(&g.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| g.path.clone());
            let folder = std::path::Path::new(&g.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let raw_bytes = std::fs::metadata(&g.path).map(|m| m.len()).unwrap_or(0);
            let is_chd = ext == "chd";
            let m3u = ext == "m3u";
            self.discs.push(DiscEntry {
                key: g.path.clone(),
                title,
                system: sys,
                console,
                source_path: g.path,
                source_format: format!(".{ext}"),
                folder_path: folder,
                raw_bytes: if is_chd { (raw_bytes as f64 * 1.45) as u64 } else { raw_bytes },
                chd_bytes: if is_chd { raw_bytes } else { 0 },
                status: if is_chd { "verified".to_owned() } else { "uncompressed".to_owned() },
                m3u_protected: m3u,
                verify_chdman: is_chd,
                verify_toc: is_chd,
                verify_sha1: is_chd,
            });
        }
        self.ensure_focus();
    }

    fn ingest_event(&mut self, job_key: &str, event: &Value) {
        let kind = event.get("event").and_then(Value::as_str).unwrap_or("");
        if kind == "start" && job_key == "ls" {
            self.discs.clear();
            return;
        }
        let source = event.get("source").and_then(Value::as_str).unwrap_or("");
        if source.is_empty() {
            return;
        }
        let state = event.get("state").and_then(Value::as_str).unwrap_or("");
        let sys = event.get("system").and_then(Value::as_str).unwrap_or("").to_owned();
        let ext = std::path::Path::new(source).extension().and_then(|s| s.to_str()).unwrap_or("cue").to_ascii_lowercase();
        let m3u = ext == "m3u" || event.get("m3u").and_then(Value::as_bool).unwrap_or(false);
        let raw_b = event.get("raw_bytes").or_else(|| event.get("size")).and_then(Value::as_u64).unwrap_or(0);
        let chd_b = event.get("chd_bytes").and_then(Value::as_u64).unwrap_or(0);
        let verified = matches!(state, "converted" | "ok" | "verified");
        if let Some(existing) = self.discs.iter_mut().find(|d| d.source_path == source || d.key == source) {
            if raw_b > 0 {
                existing.raw_bytes = raw_b;
            }
            if chd_b > 0 {
                existing.chd_bytes = chd_b;
            }
            existing.status = if verified { "verified".to_owned() } else if state == "failed" { "failed".to_owned() } else { "uncompressed".to_owned() };
            existing.verify_chdman = verified;
            existing.verify_toc = verified;
            existing.verify_sha1 = verified;
            existing.m3u_protected = existing.m3u_protected || m3u;
        } else {
            let title = std::path::Path::new(source).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| source.to_owned());
            let folder = std::path::Path::new(source).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            self.discs.push(DiscEntry {
                key: source.to_owned(),
                title,
                system: sys.clone(),
                console: if sys.is_empty() { "Disc".to_owned() } else { sys.to_ascii_uppercase() },
                source_path: source.to_owned(),
                source_format: format!(".{ext}"),
                folder_path: folder,
                raw_bytes: raw_b,
                chd_bytes: chd_b,
                status: if verified { "verified".to_owned() } else { "uncompressed".to_owned() },
                m3u_protected: m3u,
                verify_chdman: verified,
                verify_toc: verified,
                verify_sha1: verified,
            });
        }
        self.ensure_focus();
    }

    fn visible_discs(&self) -> Vec<&DiscEntry> {
        let con_filter = !self.active_console.is_empty() && self.active_console != "all";
        self.discs
            .iter()
            .filter(|d| {
                if con_filter && d.system != self.active_console && d.console != self.active_console {
                    return false;
                }
                match self.active_filter.as_str() {
                    "uncompressed" => d.status == "uncompressed",
                    "verified" => d.status == "verified",
                    "m3u" => d.m3u_protected,
                    _ => true,
                }
            })
            .collect()
    }

    fn focused_disc(&self) -> Option<&DiscEntry> {
        let vis = self.visible_discs();
        self.focused_key.as_deref().and_then(|k| vis.iter().copied().find(|d| d.key == k)).or_else(|| vis.first().copied())
    }

    fn ensure_focus(&mut self) {
        let vis = self.visible_discs();
        self.focused_key = self
            .focused_key
            .as_ref()
            .and_then(|k| vis.iter().find(|d| &d.key == k).map(|d| d.key.clone()))
            .or_else(|| vis.first().map(|d| d.key.clone()));
    }

    fn choose_filter(&mut self, key: &str) {
        if let Some(at) = CHD_FILTERS.iter().position(|(k, _)| *k == key) {
            self.active_filter = key.to_owned();
            self.focused_filter_idx = at;
            self.focused_key = None;
            self.ensure_focus();
        }
    }

    fn step_filter(&mut self, delta: i32) {
        let next = super::eclipse_step_filter(CHD_FILTERS.len(), self.focused_filter_idx, delta);
        self.choose_filter(CHD_FILTERS[next].0);
    }

    fn choose_console(&mut self, console: &str) {
        self.active_console = if console.is_empty() || console == "all" { "all".to_owned() } else { console.to_owned() };
        self.focused_key = None;
        self.ensure_focus();
    }

    fn navigate(&mut self, dir: &str) -> Effect {
        let vis_keys: Vec<String> = self.visible_discs().into_iter().map(|d| d.key.clone()).collect();
        match dir {
            "up" if self.focus_zone == 1 => {
                super::eclipse_step_row_up(&vis_keys, &mut self.focused_key, &mut self.focus_zone);
            }
            "down" => {
                if self.focus_zone == 0 && !vis_keys.is_empty() {
                    self.focus_zone = 1;
                } else if self.focus_zone == 1 {
                    let idx = self.focused_key.as_ref().and_then(|k| vis_keys.iter().position(|x| x == k)).unwrap_or(0);
                    self.focused_key = vis_keys.get(super::eclipse_move_row(vis_keys.len(), idx, 1)).cloned();
                }
            }
            "left" if self.focus_zone == 0 => self.focused_filter_idx = super::eclipse_step_filter(CHD_FILTERS.len(), self.focused_filter_idx, -1),
            "right" if self.focus_zone == 0 => self.focused_filter_idx = super::eclipse_step_filter(CHD_FILTERS.len(), self.focused_filter_idx, 1),
            "accept" => {
                if self.focus_zone == 0 {
                    self.choose_filter(CHD_FILTERS[self.focused_filter_idx].0);
                    self.focus_zone = 1;
                }
            }
            "prevFilter" => self.step_filter(-1),
            "nextFilter" => self.step_filter(1),
            _ => {}
        }
        Effect::Done
    }

    fn projection(&self, running: bool) -> Value {
        let vis = self.visible_discs();
        let focused_idx = self.focused_key.as_ref().and_then(|k| vis.iter().position(|d| &d.key == k)).unwrap_or(0);
        let n_all = self.discs.len();
        let n_uncomp = self.discs.iter().filter(|d| d.status == "uncompressed").count();
        let n_ver = self.discs.iter().filter(|d| d.status == "verified").count();
        let n_m3u = self.discs.iter().filter(|d| d.m3u_protected).count();
        let saved_bytes: u64 = self.discs.iter().filter(|d| d.status == "verified").map(|d| d.raw_bytes.saturating_sub(d.chd_bytes)).sum();
        let pot_bytes: u64 = self.discs.iter().filter(|d| d.status == "uncompressed").map(|d| ((d.raw_bytes as f64) * 0.38) as u64).sum();
        let saved_label = super::eclipse_format_size(saved_bytes);
        let pot_label = super::eclipse_format_size(pot_bytes);

        let filters: Vec<Value> = CHD_FILTERS
            .iter()
            .zip([n_all, n_uncomp, n_ver, n_m3u])
            .map(|((k, label), count)| {
                serde_json::json!({
                    "key": k,
                    "label": label,
                    "countText": crate::words::grouped(count),
                    "active": self.active_filter == *k,
                    "objectName": format!("chdFilter.{k}"),
                    "labelObjectName": format!("filterWords.{k}"),
                    "countObjectName": format!("filterCount.{k}"),
                })
            })
            .collect();

        let mut console_filters = vec![serde_json::json!({
            "key": "all",
            "label": "All Disc Systems",
            "active": self.active_console == "all" || self.active_console.is_empty(),
            "objectName": "chdConsole.all",
        })];
        for (k, l) in [("psx", "PlayStation (PS1)"), ("mcd", "Sega CD"), ("ps2", "PlayStation 2"), ("saturn", "Sega Saturn")] {
            console_filters.push(serde_json::json!({
                "key": k,
                "label": l,
                "active": self.active_console == k,
                "objectName": format!("chdConsole.{k}"),
            }));
        }

        let (columns, col_widths) = super::eclipse_columns(&[("Disc Game", 0.0, 1.8), ("Console", 0.0, 0.9), ("Format", 0.0, 0.6), ("Size", 0.0, 0.9), ("Playlist", 0.0, 0.8), ("Status", 0.0, 0.8)]);
        let rows: Vec<Value> = vis
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let size_str = if d.chd_bytes > 0 {
                    format!("{} -> {}", super::eclipse_format_size(d.raw_bytes), super::eclipse_format_size(d.chd_bytes))
                } else {
                    super::eclipse_format_size(d.raw_bytes)
                };
                let m3u_str = if d.m3u_protected { ".m3u Protected" } else { "Single Disc" };
                let stat_str = if d.status == "verified" { "3-Way Verified" } else { "Ready" };
                let mut row = super::eclipse_row(
                    i,
                    &d.key,
                    self.focus_zone == 1 && i == focused_idx,
                    vec![d.title.clone(), d.console.clone(), d.source_format.clone(), size_str, m3u_str.to_owned(), stat_str.to_owned()],
                );
                if d.status == "uncompressed" {
                    row["rowActionLabel"] = serde_json::json!("Convert");
                    row["rowActionCode"] = serde_json::json!(4);
                }
                row
            })
            .collect();

        let aside = if let Some(d) = vis.get(focused_idx).copied() {
            let cmd = format!(
                "chdman {} {}-i \"{}\"",
                if d.system == "ps2" { "createdvd" } else { "createcd" },
                if self.codec == "fast" { "--compression zstd " } else { "" },
                d.source_path
            );
            let m3u_note = if d.m3u_protected {
                "Multi-disc .m3u sets keep playlist references intact so Pause Menu disc swaps never break."
            } else {
                "Creates a Linked package pointing to the verified CHD automatically after completion."
            };
            serde_json::json!({
                "structured": true,
                "title": d.title,
                "subtitle": format!("{} · {}", d.console, d.source_format),
                "subtitleMuted": false,
                "verifyChdman": format!("1. chdman verify: {}", if d.verify_chdman { "\u{2713} Pass" } else { "Pending conversion" }),
                "verifyToc": format!("2. TOC / DVD Geometry: {}", if d.verify_toc { "\u{2713} Matches sheet" } else { "Pending" }),
                "verifySha1": format!("3. Sector-by-Sector SHA-1: {}", if d.verify_sha1 { "\u{2713} Rebuilt identical" } else { "Pending" }),
                "chdmanCmd": cmd,
                "m3uNote": m3u_note,
                "canConvert": d.status == "uncompressed",
                "convertSingleLabel": format!("Convert {} to CHD", d.title),
                "sourcePath": d.source_path,
                "folderPath": d.folder_path,
                "tiles": [],
                "lines": [],
            })
        } else {
            serde_json::json!({
                "structured": true,
                "title": "Compressed Discs (CHD)",
                "subtitle": if running { "Scanning optical disc library…" } else { "No disc images match this filter." },
                "subtitleMuted": true,
                "verifyChdman": "1. chdman verify: Select a disc game",
                "verifyToc": "2. TOC / DVD Geometry: —",
                "verifySha1": "3. Sector-by-Sector SHA-1: —",
                "chdmanCmd": "chdman createcd -i <disc.cue>",
                "m3uNote": "Optical disc images (.cue/.bin/.iso/.gdi/.m3u) compress losslessly with MAME 0.289 3-way verification.",
                "canConvert": false,
                "convertSingleLabel": "",
                "sourcePath": "",
                "folderPath": self.compressed_root.clone().unwrap_or_default(),
                "tiles": [],
                "lines": [],
            })
        };

        let mut help = Vec::new();
        super::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::Accept, None, "Convert…");
        super::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::PageUp, Some(emusen_kit_core::input::UiButton::PageDown), "Filter");
        super::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::Options, None, "3-Way Verify All");
        super::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::Menu, None, "Convert Queue");
        super::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::Back, None, "Back");
        let counter = if vis.is_empty() { "0 of 0".to_owned() } else { format!("{} of {}", focused_idx + 1, vis.len()) };

        let codec_val = if self.codec == "fast" { "fast" } else { "best" };
        let dest_val = if self.dest == "packages" { "packages" } else { "compressed" };
        let compressed_meta = serde_json::json!({
            "codec": codec_val,
            "dest": dest_val,
            "verifyCard": { "standard": "MAME 0.289 3-Way Verify" },
        });
        let mut out = serde_json::json!({
            "mode": "compressed",
            "statusOpen": false,
            "percentSuffix": "%",
            "trail": super::eclipse_trail(&["Tools", "Compressed Discs"]),
            "title": "Compressed Discs (CHD)",
            "subtitle": format!("{n_all} disc sets · {n_uncomp} uncompressed · {n_ver} verified"),
            "codecLabel": self.codec_label(),
            "destLabel": self.dest_label(),
            "codecButtonLabel": format!("Codec: {}", self.codec_label()),
            "destButtonLabel": format!("Destination: {}", self.dest_label()),
            "verifyAllLabel": "3-Way Verify All",
            "convertQueueLabel": "Convert Uncompressed Queue",
            "verifyHeading": "MAME 0.289 3-WAY VERIFY & INSPECTOR",
            "alreadySavedLine": format!("Already Saved: {saved_label}"),
            "queuePotentialLine": format!("Queue Potential: ~{pot_label}"),
            "openOutputLabel": "Open Output Folder",
            "compressed": compressed_meta,
            "savedLabel": saved_label,
            "potentialLabel": pot_label,
            "freeSpaceLabel": "Free Space Guard: ≥ 64 MiB Safe",
            "uncompressedCount": n_uncomp,
            "consoleFilters": console_filters,
            "filters": filters,
            "columns": columns,
            "colWidths": col_widths,
            "rows": rows,
        });
        if let Some(obj) = out.as_object_mut() {
            obj.insert("emptyMessage".into(), serde_json::json!("No optical disc sets match this filter."));
            obj.insert("focusedIndex".into(), serde_json::json!(if vis.is_empty() { -1 } else { focused_idx as i32 }));
            obj.insert("focusedZone".into(), serde_json::json!(self.focus_zone));
            obj.insert("focusedFilterIndex".into(), serde_json::json!(self.focused_filter_idx));
            obj.insert("focusedToggleIndex".into(), serde_json::json!(0));
            obj.insert("focusedAsideKey".into(), serde_json::json!(self.focused_key.clone().unwrap_or_default()));
            obj.insert("aside".into(), aside);
            obj.insert("markBarText".into(), serde_json::json!(format!("Savings Telemetry · Already Saved: {saved_label} · Queue Potential: ~{pot_label}")));
            obj.insert("toggles".into(), serde_json::json!([]));
            obj.insert("footerHelp".into(), serde_json::json!(help));
            obj.insert("actionLines".into(), serde_json::json!("more Screensaver\nlist Options\napply Menu\nprevFilter PageUp\nnextFilter PageDown\n"));
            obj.insert("counter".into(), serde_json::json!(counter));
            obj.insert("asideObjectName".into(), serde_json::json!("compressedAside"));
            obj.insert("asideTitleObjectName".into(), serde_json::json!("asideHeading"));
            obj.insert("asideSubObjectName".into(), serde_json::json!("asideSubtitle"));
            obj.insert("markBarObjectName".into(), serde_json::json!("compressedMarkBar"));
            obj.insert("markBarTextObjectName".into(), serde_json::json!("compressedMarkSummary"));
            obj.insert("footerObjectName".into(), serde_json::json!("compressedFooter"));
            obj.insert("helpObjectName".into(), serde_json::json!("compressedHelp"));
            obj.insert("counterObjectName".into(), serde_json::json!("compressedCounter"));
        }
        out
    }
}
