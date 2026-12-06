//! Scrape worker pool lifecycle, scheduling, pause/cancel control, and progress accounting.

use super::{Activity, Choices, Finished, IDLE_POLL, Outcome, Phase, Progress, RECENT_LIMIT, Retried, Row, Turn, Workers};
use crate::client::{Client, Wire};
use crate::clock::Stop;
use crate::consoles;
use crate::kinds;
use crate::quota::Gate;
use crate::redact::redact;
use crate::runlog::{self, Lane, Log, Tally};
use crate::store::Priority;
use crate::{Error, ScraperInner, layout};
use emusen_galaxia::clock::TICKS_PER_SECOND;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

impl ScraperInner {
    pub(crate) fn progress(&self) -> MutexGuard<'_, Progress> {
        self.runs.progress.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(super) fn touch(&self, p: &mut Progress) {
        p.serial += 1;
        self.runs.changed.notify_all();
    }

    pub fn is_running(&self) -> bool {
        self.progress().phase == Phase::Running
    }

    /// ScreenScraper's id for an ES-DE system, from the systems table.
    pub(crate) fn screenscraper_id(esde: &str) -> Option<i32> {
        consoles::by_esde(esde).and_then(|s| s.screenscraper_system).map(|i| i as i32)
    }

    /// Why ScreenScraper cannot answer a run now, or none when it can.
    pub(crate) fn unusable(&self, enabled: bool) -> Result<Option<String>, Error> {
        if !enabled {
            return Ok(Some("it is switched off".into()));
        }
        if self.developer().is_none() {
            return Ok(Some(crate::credentials::NONE_HERE.into()));
        }
        let (gate, until, why) = {
            let store = self.store();
            self.quota.check(&store, &self.clock)?
        };
        if gate == Gate::Stopped {
            let mut words = why.unwrap_or_default();
            if let Some(u) = until {
                words.push_str(&format!(", until {}", local_day_time(u)));
            }
            return Ok(Some(words));
        }
        Ok(None)
    }

    /// One run over a scope: the queue replaced by it unless resuming, ScreenScraper asked where it can be, the failover where it has nothing. How many games are queued; zero starts nothing.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn start(self: &Arc<Self>, games: &[(String, String)], priority: Priority, one: bool, resume: bool, pick: Option<i64>, enabled: bool, choices: Choices) -> Result<usize, Error> {
        if self.is_running() {
            return Err(Error::Busy("A run is already going.".into()));
        }
        let queued = {
            let store = self.store();
            if !resume {
                if one {
                    for (rom, _) in games {
                        if let Ok(library) = self.library() {
                            let _ = library.change_request(&serde_json::json!({ "op": "forget_cover_lookup", "path": rom }).to_string());
                        }
                        self.runs.failover.lock().unwrap_or_else(|p| p.into_inner()).asked.remove(rom);
                    }
                }
                store.replace_queue(games, priority, one)?;
            }
            store.queue()?
        };
        if queued.is_empty() {
            return Ok(0);
        }
        {
            let mut p = self.progress();
            *p = Progress { phase: Phase::Running, total: queued.len() as i32, started: self.clock.now(), serial: p.serial, ..Progress::default() };
            self.touch(&mut p);
        }
        *self.runs.paused.lock().unwrap_or_else(|p| p.into_inner()) = false;
        self.runs.failover_stop.reset();
        if let Some(why) = self.unusable(enabled)? {
            let mut p = self.progress();
            p.why = Some(redact(&why));
            drop(p);
            self.failover_for(queued.iter().map(|q| q.path.clone()).collect());
            let mut p = self.progress();
            if p.failover_pending.is_empty() {
                self.end_run(&mut p, Phase::Stopped);
            }
            return Ok(queued.len());
        }
        let developer = self.developer().expect("checked just above");
        let member = Some(crate::credentials::Member::load()).filter(|m| m.is_set());
        let wire = Wire::of(&self.settings());
        let workers = Arc::new(Workers {
            client: Arc::new(Client { wire, developer, member: std::sync::RwLock::new(member) }),
            cancel: Arc::new(emusen_net::Progress::default()),
            choices,
            stop: Stop::default(),
            held: Mutex::new(HashSet::new()),
            live: Mutex::new(0),
            stopped_by_quota: AtomicBool::new(false),
            handles: Mutex::new(Vec::new()),
            signal: Stop::default(),
            log: Log::beside_error_log(),
            tally: Mutex::new(Tally::default()),
            started: Instant::now(),
        });
        if let (Some(pick), true) = (pick, one) {
            if let Some(game) = self.runs.picks.lock().unwrap_or_else(|p| p.into_inner()).get(&pick).cloned() {
                if let Some(first) = queued.first() {
                    self.runs.chosen.lock().unwrap_or_else(|p| p.into_inner()).insert(first.path.clone(), game);
                    self.store().enqueue(&first.path, &first.system, Priority::Shown)?;
                }
            }
        }
        self.progress().workers_live = true;
        *self.runs.workers.lock().unwrap_or_else(|p| p.into_inner()) = Some(workers.clone());
        self.ensure_workers(&workers);
        Ok(queued.len())
    }

    pub(super) fn ensure_workers(self: &Arc<Self>, w: &Arc<Workers>) {
        let mut handles = w.handles.lock().unwrap_or_else(|p| p.into_inner());
        if w.stop.is_stopped() {
            return;
        }
        let mut live = w.live.lock().unwrap_or_else(|p| p.into_inner());
        if !handles.is_empty() && *live == 0 {
            return;
        }
        let wanted = self.quota.threads(w.choices.threads) as usize;
        while handles.len() < wanted {
            let index = handles.len();
            *live += 1;
            let (me, w2) = (Arc::clone(self), w.clone());
            handles.push(emusen_galaxia::diag::spawn_comm(
                "emu-scrape",
                format!("scrape-worker:{index}"),
                emusen_galaxia::diag::ThreadRole::ScrapeWorker,
                move || me.work(index, &w2),
            ));
        }
    }

    fn wait_while_paused(&self, stop: &Stop) -> bool {
        let mut paused = self.runs.paused.lock().unwrap_or_else(|p| p.into_inner());
        while *paused {
            if stop.is_stopped() {
                return false;
            }
            paused = self.runs.unpaused.wait_timeout(paused, Duration::from_millis(50)).unwrap_or_else(|p| p.into_inner()).0;
        }
        !stop.is_stopped()
    }

    /// Every request waits out a pause first, then the quota's turn: Some(true) to go, Some(false) stopped, None cancelled.
    pub(super) fn turn(&self, w: &Workers, lane: &mut Lane) -> Option<bool> {
        let paused = Instant::now();
        if !self.wait_while_paused(&w.stop) {
            return None;
        }
        lane.tally.idle += paused.elapsed();
        let waited = Instant::now();
        let go = self.quota.take_turn_with(&|| self.store(), &self.clock, &w.stop).ok().flatten();
        lane.pace += waited.elapsed();
        lane.tally.pace += waited.elapsed();
        go
    }

    /// A request's line in the scrape log, what it waited for handed over from the lane.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn logged(&self, w: &Workers, lane: &mut Lane, game: &str, kind: &str, code: u16, outcome: &str, bytes: u64, took: Duration, quota: Option<crate::answer::Quota>, matched: Option<&str>) {
        let (pace, cap, hash, fingerprint) = lane.sent(bytes, took);
        let live = *w.live.lock().unwrap_or_else(|p| p.into_inner());
        let allowed = self.quota.threads(w.choices.threads);
        w.log.write(&runlog::request_line(&runlog::Request { game, kind, code, outcome, bytes, took, worker: lane.index, live, allowed, pace, cap, hash, quota, matched, fingerprint }));
    }

    fn work(self: &Arc<Self>, index: usize, w: &Arc<Workers>) {
        let mut lane = Lane::new(index);
        loop {
            let paused = Instant::now();
            if w.stop.is_stopped() || !self.wait_while_paused(&w.stop) {
                break;
            }
            lane.tally.idle += paused.elapsed();
            let gate = {
                let store = self.store();
                self.quota.check(&store, &self.clock).map(|g| g.0).unwrap_or(Gate::Go)
            };
            if gate == Gate::Stopped {
                w.stopped_by_quota.store(true, Ordering::Relaxed);
                break;
            }
            if index >= self.quota.threads(w.choices.threads) as usize {
                break;
            }
            let (item, others_busy) = {
                let mut held = w.held.lock().unwrap_or_else(|p| p.into_inner());
                let item = self.store().next_due(self.clock.now(), &|p| held.contains(p)).ok().flatten();
                if let Some(i) = &item {
                    held.insert(i.path.clone());
                }
                let busy = held.len() > if item.is_none() { 0 } else { 1 };
                (item, busy)
            };
            let Some(item) = item else {
                let (length, earliest) = {
                    let store = self.store();
                    (store.queue_length().unwrap_or(0), store.earliest_retry().ok().flatten())
                };
                if length == 0 && !others_busy {
                    break;
                }
                let now = self.clock.now();
                let idle = Instant::now();
                let go_on = match earliest {
                    Some(due) if !others_busy && due > now => self.clock.delay(due - now, &w.stop),
                    _ => !(w.signal.wait(IDLE_POLL) && w.stop.is_stopped()),
                };
                lane.tally.idle += idle.elapsed();
                if !go_on {
                    break;
                }
                continue;
            };
            let turn = self.process(&item, w, &mut lane);
            w.held.lock().unwrap_or_else(|p| p.into_inner()).remove(&item.path);
            if !matches!(turn, Turn::Cancelled) {
                lane.tally.games += 1;
            }
            match turn {
                Turn::Done(result) => self.arrived(result),
                Turn::Io(words) => {
                    let backoff = backoff(item.attempts);
                    let _ = self.store().retry(&item.path, self.clock.now() + backoff, true);
                    self.arrived(Finished { said: Some(true), ..Finished::new(&item, Outcome::Retry, redact(&words)) });
                }
                Turn::Cancelled => break,
            }
            self.ensure_workers(w);
        }
        w.tally.lock().unwrap_or_else(|p| p.into_inner()).add(&lane.ended());
        let last = {
            let mut live = w.live.lock().unwrap_or_else(|p| p.into_inner());
            *live -= 1;
            *live == 0
        };
        if last {
            let end = if w.stop.is_stopped() {
                Phase::Cancelled
            } else if w.stopped_by_quota.load(Ordering::Relaxed) {
                Phase::Stopped
            } else {
                Phase::Done
            };
            let tally = *w.tally.lock().unwrap_or_else(|p| p.into_inner());
            w.log.write(&runlog::summary_line(end.word(), &tally, w.started.elapsed()));
            if !w.stop.is_stopped() {
                self.scraper_finished(end);
            }
            self.hash_later();
        }
    }

    /// `ScrapeArrived`: a game's turn counted, the failover asked where no cover is shown, a stop's reason kept.
    fn arrived(self: &Arc<Self>, result: Finished) {
        let mut p = self.progress();
        if p.phase != Phase::Running {
            return;
        }
        count(&mut p, &result);
        if result.outcome == Outcome::Stopped {
            p.why = Some(result.detail.clone());
        }
        self.touch(&mut p);
        drop(p);
        if matches!(result.outcome, Outcome::Found | Outcome::Unknown | Outcome::Error) && !result.has_cover {
            self.failover_for(vec![result.path]);
        }
    }

    pub(crate) fn note(&self, activity: Activity) {
        let mut p = self.progress();
        if matches!(activity.step, "looking_up" | "downloading") {
            p.requests += 1;
        }
        if activity.step == "arrived" && activity.kind.as_deref().and_then(kinds::by_type).is_none_or(|k| k.payload == kinds::Payload::Image) {
            p.last_picture = activity.saved.clone();
        }
        p.current = Some(activity);
        self.touch(&mut p);
    }

    /// ScreenScraper's part is over: a stop hands what is left to the failover; the run ends when the failover has answered too.
    fn scraper_finished(self: &Arc<Self>, end: Phase) {
        let mut p = self.progress();
        p.workers_live = false;
        if p.phase != Phase::Running {
            return;
        }
        set_paused(&mut p, false, self.clock.now());
        *self.runs.paused.lock().unwrap_or_else(|q| q.into_inner()) = false;
        if end == Phase::Stopped {
            let why = {
                let store = self.store();
                self.quota.check(&store, &self.clock).ok().and_then(|g| g.2)
            };
            if why.is_some() {
                p.why = why.map(|w| redact(&w));
            }
            drop(p);
            let left: Vec<String> = self.store().queue().map(|q| q.into_iter().map(|i| i.path).collect()).unwrap_or_default();
            self.failover_for(left);
            p = self.progress();
        }
        if p.failover_pending.is_empty() {
            self.end_run(&mut p, end);
        } else {
            self.touch(&mut p);
        }
    }

    pub(crate) fn end_run(&self, p: &mut Progress, end: Phase) {
        set_paused(p, false, self.clock.now());
        p.ended = Some(self.clock.now());
        p.phase = end;
        p.current = None;
        self.touch(p);
    }

    pub fn pause(&self, paused: bool) -> bool {
        let mut p = self.progress();
        if p.phase != Phase::Running || !p.workers_live || p.paused_at.is_some() == paused {
            return false;
        }
        *self.runs.paused.lock().unwrap_or_else(|q| q.into_inner()) = paused;
        self.runs.unpaused.notify_all();
        set_paused(&mut p, paused, self.clock.now());
        self.touch(&mut p);
        true
    }

    /// Stops the run: the workers cancelled and joined, the failover let go of, the run ended Cancelled.
    pub fn cancel(&self) -> bool {
        if !self.is_running() {
            return false;
        }
        self.stop_workers();
        self.stop_failover();
        let mut p = self.progress();
        p.workers_live = false;
        self.end_run(&mut p, Phase::Cancelled);
        true
    }

    /// The member a running run's requests carry from their next one: set at a sign-in, none at a sign-out.
    pub(crate) fn set_run_member(&self, member: Option<crate::credentials::Member>) {
        if let Some(w) = self.runs.workers.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            *w.client.member.write().unwrap_or_else(|p| p.into_inner()) = member;
        }
    }

    pub(crate) fn stop_workers(&self) {
        let workers = self.runs.workers.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(w) = workers {
            w.cancel.cancel();
            w.stop.stop();
            w.signal.stop();
            *self.runs.paused.lock().unwrap_or_else(|p| p.into_inner()) = false;
            self.runs.unpaused.notify_all();
            let handles: Vec<JoinHandle<()>> = std::mem::take(&mut *w.handles.lock().unwrap_or_else(|p| p.into_inner()));
            for h in handles {
                let _ = h.join();
            }
        }
    }
}

pub(super) fn backoff(attempts: i32) -> i64 {
    (1i64 << attempts.min(6)).min(60) * 60 * TICKS_PER_SECOND
}


/// `ScrapeProgress.Count`.
fn count(p: &mut Progress, r: &Finished) {
    match r.outcome {
        Outcome::Found | Outcome::Unknown | Outcome::Error | Outcome::Missing => {
            p.done += 1;
            p.unchanged += r.unchanged;
            if r.skipped {
                p.skipped += 1;
            } else if r.outcome == Outcome::Found {
                p.found += 1;
            } else if r.outcome == Outcome::Unknown {
                p.unknown += 1;
            } else if r.outcome == Outcome::Error {
                p.failed += 1;
                p.last_failure = Some(redact(&r.detail));
            }
            if p.current.as_ref().is_some_and(|c| c.path == r.path) {
                p.current = None;
            }
            let serial = p.serial + 1;
            let kinds = r.written.iter().map(|w| {
                let folder = layout::kind_folder_of(w);
                kinds::ALL.iter().find(|k| k.folder == folder).map(|k| k.esde_type.to_string()).unwrap_or(folder)
            });
            p.recent.push_front(Row {
                serial,
                path: r.path.clone(),
                system: r.system.clone(),
                outcome: r.outcome,
                kinds: kinds.collect(),
                detail: redact(&r.detail),
                skipped: r.skipped,
                has_cover: r.has_cover,
                matched_by: r.matched_by.clone(),
                from_failover: false,
            });
            p.recent.truncate(RECENT_LIMIT);
        }
        Outcome::Retry => {
            p.retrying += 1;
            if let Some(failed) = r.said {
                let serial = p.serial + 1;
                p.retried.push_front(Retried { serial, path: r.path.clone(), detail: redact(&r.detail), failed });
                p.retried.truncate(RECENT_LIMIT);
            }
        }
        Outcome::Stopped => {}
    }
}

fn set_paused(p: &mut Progress, paused: bool, now: i64) {
    if paused && p.paused_at.is_none() {
        p.paused_at = Some(now);
    } else if !paused {
        if let Some(since) = p.paused_at.take() {
            p.paused_for += now - since;
        }
    }
}

/// An instant as `ToLocalTime():ddd HH:mm` writes it under the invariant culture.
fn local_day_time(utc: i64) -> String {
    let seconds = utc.div_euclid(TICKS_PER_SECOND);
    let local = utc + crate::changes::local_offset(seconds) * TICKS_PER_SECOND;
    let days = local.div_euclid(emusen_galaxia::clock::TICKS_PER_DAY);
    let names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    format!("{} {}", names[emusen_galaxia::clock::weekday(days) as usize], emusen_galaxia::clock::text(local, emusen_galaxia::clock::CLOCK))
}
