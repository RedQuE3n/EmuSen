//! Cores tool source facade (EmuSen_Interface.md §15; EmuSen_Cores.md §2–§7): runtime/libretro listing, ordering, defaults, and submodule wiring.

pub mod approval;
pub mod backend;
pub mod eclipse;
pub mod options;
pub mod plan;
pub mod row;
pub mod words;

mod detail;
mod jobs;
mod source;

use crate::firmware::Have;
use crate::tools::{Tone, Words};
use backend::{Backend, Job};
use row::{of_runtime, Consoles, Core};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};

/// The console's setting naming its engine.
pub use crate::consoles::ENGINE_KEY;
/// Host key prefix for opening Eclipse full-screen Core Settings (`core-options:<console>:<engine>`).
pub const CORE_OPTIONS_PREFIX: &str = "core-options:";

/// Page rows' and actions' keys.
pub const APPROVE: &str = "approve";
pub const DEFAULT: &str = "default";
pub const OPTIONS: &str = "options";
pub const FIRMWARE: &str = "firmware";
pub const FOLDER: &str = "folder";
/// Open Folder on a folder, the program's one action for it (`Folders`): the host is asked with the folder after it.
pub const OPEN_FOLDER: &str = "folder:";
pub const VERIFY: &str = "verify";
pub const CHECK: &str = "check";
pub const UPDATE_ALL: &str = "update-all";
pub const DETAILS: &str = "details";
const MARK: &str = "mark:";
const UNMARK: &str = "unmark";
const REMOVE_ASK: &str = "remove";
pub const ROLL_BACK: &str = "rollback";
const OPTION: &str = "option:";

/// Host capabilities offered to Cores (e.g. Open Folder on desktop form).
#[derive(Clone, Copy, Debug, Default)]
pub struct Host {
    pub folder: bool,
}

/// The kinds of job Cores runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Listing,
    Fetch,
    Verify,
    Step,
}

/// The listing with each core's details, the catalogue's fetch and the check of every downloaded core.
pub fn listing_request() -> Value {
    json!({ "op": "core-ls", "show": "all", "detail": true })
}

pub fn fetch_request() -> Value {
    json!({ "op": "core-fetch" })
}

pub fn verify_request() -> Value {
    json!({ "op": "core-verify", "cores": [] })
}

/// The Cores source.
pub struct Cores {
    backend: Box<dyn Backend>,
    host: Host,
    consoles: Consoles,
    order: Vec<String>,
    maker_of: HashMap<String, String>,
    engines_of: HashMap<String, Vec<String>>,
    firmware_of: HashMap<String, String>,
    /// The consoles that start with no game in them, whose firmware every game needs.
    starts_empty: HashSet<String>,
    eclipse: eclipse::EclipseState,
    have_firmware: RefCell<HashMap<String, Result<Have, String>>>,
    listing: Vec<Core>,
    tool_rows: Vec<Core>,
    rows: Vec<Core>,
    info: HashMap<String, Value>,
    outcomes: HashMap<String, String>,
    notice: Option<String>,
    catalogue: Option<String>,
    catalogue_failure: Option<String>,
    fetched_on_open: bool,
    acted_on: Option<String>,
    job: Option<(Box<dyn Job>, Kind)>,
    steps: VecDeque<plan::Step>,
    step: Option<plan::Step>,
    step_count: usize,
    steps_done: usize,
    checks: HashSet<String>,
    bytes: u64,
    total: u64,
    from: Option<String>,
    installed: Vec<String>,
    progress: Option<(f64, String)>,
}

fn text(e: &Value, name: &str) -> Option<String> {
    e.get(name).and_then(Value::as_str).map(str::to_owned)
}

fn number(e: &Value, name: &str) -> u64 {
    e.get(name).and_then(Value::as_u64).unwrap_or(0)
}

/// The host part of an address: `buildbot.libretro.com` of `https://buildbot.libretro.com/nightly/…`.
fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', ':', '?']).next()?;
    (!host.is_empty()).then(|| host.to_owned())
}

/// Roll Back's question: what is put back and that both builds keep their approvals (EmuSen_Cores.md §5.4).
fn roll_back_question(row: &Core, build: &str) -> crate::question::Question {
    let day = words::long_day(build).unwrap_or_else(|| build.to_owned());
    crate::tools::plan_question(
        &format!("Roll Back {}?", row.name),
        &[
            format!("Put back the build of {day}, kept when this one was installed in its place."),
            "The build installed now is kept instead, so Roll Back again returns to it. Both keep their approvals.".to_owned(),
        ],
    )
}

/// What the project found of the build, one owner for the pane and the approval (EmuSen_Cores.md §4.6).
fn tested(info: &Value) -> Option<String> {
    let t = info.get("tested")?;
    let date = text(t, "date").unwrap_or_default();
    Some(match text(t, "match").as_deref() {
        Some("exact") => format!("This exact build was tested by EmuSen on {date}."),
        Some("other") => format!("An earlier build was tested by EmuSen on {date}."),
        _ => "Not tested by EmuSen.".to_owned(),
    })
}

impl Cores {
    pub fn new(backend: Box<dyn Backend>, host: Host) -> Cores {
        Cores {
            backend,
            host,
            consoles: Consoles::default(),
            order: Vec::new(),
            maker_of: HashMap::new(),
            engines_of: HashMap::new(),
            firmware_of: HashMap::new(),
            starts_empty: HashSet::new(),
            eclipse: eclipse::EclipseState::default(),
            have_firmware: RefCell::new(HashMap::new()),
            listing: Vec::new(),
            tool_rows: Vec::new(),
            rows: Vec::new(),
            info: HashMap::new(),
            outcomes: HashMap::new(),
            notice: None,
            catalogue: None,
            catalogue_failure: None,
            fetched_on_open: false,
            acted_on: None,
            job: None,
            steps: VecDeque::new(),
            step: None,
            step_count: 0,
            steps_done: 0,
            checks: HashSet::new(),
            bytes: 0,
            total: 0,
            from: None,
            installed: Vec::new(),
            progress: None,
        }
    }

    /// The rows as listed, joined and ordered.
    pub fn cores(&self) -> &[Core] {
        &self.rows
    }

    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn catalogue(&self) -> Option<&str> {
        self.catalogue.as_deref()
    }

    fn row(&self, key: &str) -> Option<&Core> {
        self.rows.iter().find(|r| r.key == key)
    }

    fn info_of(&self, row: &Core) -> Option<&Value> {
        row.stem.as_ref().and_then(|s| self.info.get(s))
    }

    /// The hash a row is approved by: the runtime's, else the one its downloaded entry records.
    fn hash_of(&self, row: &Core) -> Option<String> {
        row.sha256.clone().or_else(|| self.info_of(row).and_then(|i| text(i, "sha256")))
    }

    fn firmware_listed(&self, row: &Core) -> Vec<Value> {
        self.info_of(row).and_then(|i| i.get("firmware")).and_then(Value::as_array).cloned().unwrap_or_default()
    }

    fn read_runtime(&mut self) {
        self.consoles = Consoles::default();
        self.maker_of.clear();
        self.engines_of.clear();
        self.firmware_of.clear();
        self.starts_empty.clear();
        self.have_firmware.borrow_mut().clear();
        let systems = match self.backend.systems() {
            Ok(s) => s,
            Err(e) => {
                self.notice = Some(format!("EmuSen's runtime did not list its systems: {e}"));
                Vec::new()
            }
        };
        let mut listed: Vec<(String, String, i32)> = Vec::new();
        for s in systems.iter().filter(|s| !s.id.is_empty() && !s.console.is_empty()) {
            self.consoles.console_of.insert(s.id.clone(), s.console.clone());
            if s.starts_empty {
                self.starts_empty.insert(s.console.clone());
            }
            if self.engines_of.contains_key(&s.console) {
                continue;
            }
            if !s.manufacturer.is_empty() {
                self.maker_of.insert(s.console.clone(), s.manufacturer.clone());
            }
            self.engines_of.insert(s.console.clone(), s.engines.clone());
            if !s.display_name.is_empty() {
                self.consoles.name_of.insert(s.console.clone(), s.display_name.clone());
            }
            if let Some(firmware) = s.firmware_name.clone().filter(|f| !f.is_empty()) {
                self.firmware_of.insert(s.console.clone(), firmware);
            }
            let year = if s.release_year > 0 { s.release_year } else { i32::MAX };
            listed.push((s.console.clone(), s.manufacturer.clone(), year));
        }
        // By maker in the table's order of them, then by release within a maker, the table's order breaking a tie.
        let mut makers: Vec<String> = Vec::new();
        for (_, maker, _) in &listed {
            if !makers.contains(maker) {
                makers.push(maker.clone());
            }
        }
        let mut ranked: Vec<(usize, &(String, String, i32))> = listed.iter().enumerate().collect();
        ranked.sort_by_key(|(at, l)| (makers.iter().position(|m| *m == l.1), l.2, *at));
        self.order = ranked.into_iter().map(|(_, l)| l.0.clone()).collect();
    }

    /// The console's engine: its stored setting, else the first engine discovery lists for it.
    fn is_default(&self, console: &str, engine: &str) -> bool {
        let first = self.engines_of.get(console).and_then(|e| e.first()).cloned();
        self.backend.setting(console, ENGINE_KEY).or(first).as_deref() == Some(engine)
    }

    fn runtime_rows(&mut self) -> Vec<Core> {
        let cores = match self.backend.cores() {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(format!("EmuSen's runtime did not list its cores: {e}"));
                return Vec::new();
            }
        };
        let backend = &self.backend;
        let size = |library: &str| backend.size(library);
        cores.iter().filter_map(|c| of_runtime(c, &self.consoles, &|console, engine| self.is_default(console, engine), &size)).collect()
    }

    fn rank(&self, console: &str) -> usize {
        self.order.iter().position(|c| c == console).unwrap_or(self.order.len())
    }

    /// Orders rows by console strip rank, console default first, runnable installed cores next, then name (EmuSen_Interface.md §15.3).
    fn ordered(&self, mut rows: Vec<Core>) -> Vec<Core> {
        let rank = |r: &Core| r.consoles.iter().map(|c| self.rank(c)).min().unwrap_or(usize::MAX);
        rows.sort_by(|a, b| {
            rank(a)
                .cmp(&rank(b))
                .then(b.is_default.cmp(&a.is_default))
                .then((b.installed() && !b.awaits_approval()).cmp(&(a.installed() && !a.awaits_approval())))
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        rows
    }

    /// The step running on a row, none when none is (EmuSen_Interface.md §15.3).
    fn running_on(&self, row: &Core) -> Option<&plan::Step> {
        self.step.as_ref().filter(|s| s.rows.contains(&row.key))
    }

    /// The status column: the step running on the row, a run's outcome for it, else the status words.
    fn status_of(&self, row: &Core) -> Words {
        if let Some(step) = self.running_on(row) {
            return Words::new(format!("{}…", step.doing), Tone::Muted);
        }
        if let Some(said) = self.outcomes.get(&row.key).filter(|s| !s.is_empty()) {
            return Words::new(words::capital(said), if said.starts_with("refused") { Tone::Error } else { Tone::Muted });
        }
        Words::new(words::status(row), words::tone(row))
    }

    fn belongs(row: &Core, filter: &str) -> bool {
        match filter {
            "installed" => row.installed(),
            "available" => row.state == "available",
            "updates" => row.state == "update",
            "approval" => row.awaits_approval(),
            "unsupported" => matches!(row.state.as_str(), "unsupported" | "not_read"),
            _ => true,
        }
    }

    fn make_default(&mut self, key: &str, section: &str) {
        let Some(row) = self.row(key).cloned() else { return };
        let Some(engine) = row.engine.clone() else { return };
        let chosen = section.strip_prefix("console:").filter(|c| row.consoles.iter().any(|r| r == c));
        let consoles: Vec<String> = chosen.map_or_else(|| row.consoles.clone(), |c| vec![c.to_owned()]);
        for console in consoles {
            if let Err(e) = self.backend.set_setting(&console, ENGINE_KEY, &engine) {
                self.notice = Some(format!("{} could not be made the {}'s engine: {e}", row.name, self.consoles.name(&console)));
            }
        }
        let mut rows = std::mem::take(&mut self.rows);
        for r in &mut rows {
            r.is_default = r.engine.as_deref().is_some_and(|en| !r.awaits_approval() && r.consoles.iter().any(|c| self.is_default(c, en)));
        }
        self.rows = rows;
    }
}
