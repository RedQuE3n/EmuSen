//! Scrape run orchestration types, progress state, and submodule facade (`workers`, `pipeline`, `failover`).

mod failover;
mod pipeline;
mod workers;
#[cfg(test)]
mod tests;

pub use pipeline::scraped_first;

use crate::client::Client;
use crate::clock::Stop;
use crate::consoles::Core;
use crate::kinds::Kind;
use crate::runlog::{Log, Tally};
use crate::store::Queued;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const MAX_ATTEMPTS: i32 = 5;
pub const RECENT_LIMIT: usize = 200;
const IDLE_POLL: Duration = Duration::from_millis(100);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Found,
    Unknown,
    Error,
    Retry,
    Stopped,
    Missing,
}

impl Outcome {
    pub fn word(self) -> &'static str {
        match self {
            Outcome::Found => "found",
            Outcome::Unknown => "unknown",
            Outcome::Error => "error",
            Outcome::Retry => "retry",
            Outcome::Stopped => "stopped",
            Outcome::Missing => "missing",
        }
    }
}

/// What one game's turn came to, `ScrapeResult`.
#[derive(Clone, Debug)]
pub struct Finished {
    pub path: String,
    pub system: String,
    pub outcome: Outcome,
    pub has_cover: bool,
    pub written: Vec<String>,
    pub detail: String,
    pub matched_by: Option<String>,
    pub skipped: bool,
    pub unchanged: i32,
    /// A retry the host says in the error log: a request that failed (true) or one ScreenScraper could not answer (false); none for a busy server's wait.
    pub said: Option<bool>,
}

impl Finished {
    fn new(item: &Queued, outcome: Outcome, detail: impl Into<String>) -> Finished {
        Finished { path: item.path.clone(), system: item.system.clone(), outcome, has_cover: false, written: Vec::new(), detail: detail.into(), matched_by: None, skipped: false, unchanged: 0, said: None }
    }
}

/// The run's choices, the player's preferences passed with each run.
#[derive(Clone, Debug)]
pub struct Choices {
    pub kinds: Vec<Kind>,
    pub region: String,
    pub language: String,
    pub region_fallback: bool,
    pub threads: i32,
    pub refresh: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Running,
    Done,
    Stopped,
    Cancelled,
}

impl Phase {
    pub fn word(&self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Running => "running",
            Phase::Done => "done",
            Phase::Stopped => "stopped",
            Phase::Cancelled => "cancelled",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub serial: u64,
    pub path: String,
    pub system: String,
    pub outcome: Outcome,
    pub kinds: Vec<String>,
    pub detail: String,
    pub skipped: bool,
    pub has_cover: bool,
    pub matched_by: Option<String>,
    pub from_failover: bool,
}

/// A retry the host is to say in the error log, as `Scraper` said it (EmuSen_Backend.md §40.5).
#[derive(Clone, Debug)]
pub struct Retried {
    pub serial: u64,
    pub path: String,
    pub detail: String,
    pub failed: bool,
}

#[derive(Clone, Debug)]
pub struct Activity {
    pub path: String,
    pub system: String,
    pub step: &'static str,
    pub kind: Option<String>,
    pub saved: Option<String>,
}

/// The run as the host drains it, `ScrapeProgress`.
pub struct Progress {
    pub serial: u64,
    pub phase: Phase,
    pub total: i32,
    pub done: i32,
    pub found: i32,
    pub unknown: i32,
    pub failed: i32,
    pub skipped: i32,
    pub retrying: i32,
    pub unchanged: i32,
    pub requests: i32,
    pub last_failure: Option<String>,
    pub why: Option<String>,
    pub failover_asked: i32,
    pub failover_found: i32,
    pub failover_pending: HashSet<String>,
    pub current: Option<Activity>,
    pub last_picture: Option<String>,
    pub started: i64,
    pub ended: Option<i64>,
    pub paused_at: Option<i64>,
    pub paused_for: i64,
    pub recent: VecDeque<Row>,
    pub retried: VecDeque<Retried>,
    /// Whether ScreenScraper's workers still run in this run.
    pub workers_live: bool,
}

impl Default for Progress {
    fn default() -> Progress {
        Progress {
            serial: 0,
            phase: Phase::Idle,
            total: 0,
            done: 0,
            found: 0,
            unknown: 0,
            failed: 0,
            skipped: 0,
            retrying: 0,
            unchanged: 0,
            requests: 0,
            last_failure: None,
            why: None,
            failover_asked: 0,
            failover_found: 0,
            failover_pending: HashSet::new(),
            current: None,
            last_picture: None,
            started: 0,
            ended: None,
            paused_at: None,
            paused_for: 0,
            recent: VecDeque::new(),
            retried: VecDeque::new(),
            workers_live: false,
        }
    }
}

/// The ScreenScraper workers' shared state for one run.
struct Workers {
    client: Arc<Client>,
    /// Set when the run stops, so that a request left to end on its own stops at its next read.
    cancel: Arc<emusen_net::Progress>,
    choices: Choices,
    stop: Stop,
    held: Mutex<HashSet<String>>,
    live: Mutex<i32>,
    stopped_by_quota: AtomicBool,
    handles: Mutex<Vec<JoinHandle<()>>>,
    signal: Stop,
    /// The scrape log, and the workers' accounts as each ends (EmuSen_LibraryTools.md §9.10).
    log: Log,
    tally: Mutex<Tally>,
    started: Instant,
}

/// The failover's worker and what it was asked during a run, `CoverFetcher`.
#[derive(Default)]
pub struct Failover {
    asked: HashSet<String>,
    queue: VecDeque<(String, Core)>,
    waiting: Vec<(String, Core)>,
    pub(crate) downloading: bool,
    running: bool,
}

/// What a running scraper holds between calls.
#[derive(Default)]
pub struct Runs {
    pub progress: Mutex<Progress>,
    pub changed: Condvar,
    workers: Mutex<Option<Arc<Workers>>>,
    pub paused: Mutex<bool>,
    pub unpaused: Condvar,
    pub picks: Mutex<HashMap<i64, crate::answer::Game>>,
    chosen: Mutex<HashMap<String, crate::answer::Game>>,
    pub failover: Mutex<Failover>,
    failover_stop: Arc<Stop>,
    failover_cancel: Mutex<Option<Arc<emusen_net::Progress>>>,
    failover_download: Mutex<Option<JoinHandle<()>>>,
    failover_thread: Mutex<Option<JoinHandle<()>>>,
}

enum Turn {
    Done(Finished),
    Io(String),
    Cancelled,
}
