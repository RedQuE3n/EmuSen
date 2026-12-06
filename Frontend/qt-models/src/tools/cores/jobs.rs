//! Core tool job orchestration: listing, catalogue fetch, verification, plan step execution, and event ingestion.

use super::row::joined;
use super::{fetch_request, host_of, listing_request, number, plan, text, verify_request, words, Cores, Kind};
use crate::tools::Mark;
use serde_json::{json, Value};

impl Cores {
    pub(super) fn refresh_keeping(&mut self, keep_notice: bool) {
        if self.job.is_some() {
            return;
        }
        if !keep_notice {
            self.notice = None;
        }
        let unlisted = self.backend.rescan().err();
        self.read_runtime();
        if let Some(e) = unlisted {
            self.notice = Some(format!("EmuSen's runtime did not list its engines again: {e}"));
        }
        self.listing = self.runtime_rows();
        if self.start(listing_request(), Kind::Listing) {
            self.progress = Some((0.0, "Listing the cores…".to_owned()));
        } else {
            self.rows = self.ordered(self.listing.clone());
        }
    }

    pub(super) fn start(&mut self, request: Value, kind: Kind) -> bool {
        match self.backend.start(&request) {
            Ok(job) => {
                self.job = Some((job, kind));
                true
            }
            Err(e) => {
                self.notice = Some(words::refusal(&e));
                false
            }
        }
    }

    pub(super) fn check_for_updates(&mut self) {
        if self.job.is_some() {
            return;
        }
        self.notice = None;
        self.catalogue_failure = None;
        if self.start(fetch_request(), Kind::Fetch) {
            self.progress = Some((0.0, "Reading libretro's catalogue from buildbot.libretro.com…".to_owned()));
        } else {
            self.catalogue_failure = self.notice.clone();
        }
    }

    /// A home that has never read the catalogue reads it once when Cores is opened (EmuSen_Cores.md §4.2).
    pub(super) fn read_catalogue_once(&mut self) {
        if self.catalogue.is_some() || self.fetched_on_open {
            return;
        }
        self.fetched_on_open = true;
        self.check_for_updates();
    }

    pub(super) fn verify(&mut self) {
        if self.job.is_some() {
            return;
        }
        self.notice = None;
        self.outcomes.clear();
        if self.start(verify_request(), Kind::Verify) {
            self.progress = Some((0.0, "Checking the downloaded cores…".to_owned()));
        }
    }

    pub(super) fn next_step(&mut self) {
        while let Some(step) = self.steps.pop_front() {
            self.checks.clear();
            self.bytes = 0;
            self.total = 0;
            self.from = None;
            let started = self.start(step.request.clone(), Kind::Step);
            let names: Vec<String> = step.rows.iter().filter_map(|k| self.row(k).map(|r| r.name.clone())).collect();
            if started {
                let share = self.steps_done as f64 / self.step_count.max(1) as f64;
                self.progress = Some((share, format!("{} {}…", step.doing, names.join(", "))));
                self.step = Some(step);
                return;
            }
            for key in &step.rows {
                self.outcomes.insert(key.clone(), self.notice.clone().unwrap_or_default());
            }
            self.steps_done += 1;
        }
        self.step = None;
        self.progress = None;
        if !self.installed.is_empty() {
            let after = self.notice.as_deref().map(|n| format!(" {n}")).unwrap_or_default();
            self.notice = Some(format!("Installed {}. Nothing downloaded runs until you approve it.{after}", self.installed.join(", ")));
        }
        self.refresh_keeping(true);
    }

    /// The hashes a job dropped from disk revoked through the runtime, since approvals are its calls, never a job's.
    fn revoke_all(&mut self, e: &Value) {
        let hashes: Vec<String> = e.get("revoke").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
        for sha in hashes {
            if let Err(why) = self.backend.revoke(&sha) {
                self.notice = Some(format!("The approval of {sha} could not be revoked: {why}"));
            }
        }
    }

    pub(super) fn take(&mut self, e: &Value, kind: Kind) {
        let stem = text(e, "stem");
        let key = format!("libretro:{}", stem.clone().unwrap_or_default());
        let in_step = self.step.is_some();
        match (text(e, "event").as_deref().unwrap_or_default(), kind) {
            ("core", Kind::Listing) => {
                if let Some(row) = super::row::of_tool(e, &self.consoles) {
                    self.tool_rows.push(row);
                }
                if let Some(stem) = stem {
                    self.info.insert(stem, e.clone());
                }
            }
            ("done", _) => {
                if let Some(c) = e.get("catalogue") {
                    self.catalogue = c.as_str().map(str::to_owned);
                }
                if kind == Kind::Listing && self.catalogue.is_none() && self.notice.is_none() && self.catalogue_failure.is_some() {
                    self.notice = Some("No catalogue of libretro's cores yet: Check for Updates reads it from buildbot.libretro.com.".to_owned());
                }
            }
            ("refused", _) if stem.is_none() => {
                let reason = text(e, "reason").unwrap_or_default();
                self.notice = Some(words::refusal(&reason));
                if kind == Kind::Fetch {
                    self.catalogue_failure = Some(reason);
                }
            }
            ("refused", _) => {
                let reason = text(e, "reason").unwrap_or_default();
                self.outcomes.insert(key, format!("refused: {reason}"));
                self.notice = Some(format!("{}: {reason}", stem.unwrap_or_default()));
            }
            ("fetched", _) => {
                self.notice = Some(format!("Read libretro's catalogue on {}: {} cores for this machine.", text(e, "date").unwrap_or_default(), number(e, "cores")));
            }
            ("plan", _) if in_step => self.from = text(e, "from").and_then(|u| host_of(&u)),
            ("progress", _) if in_step => {
                let (bytes, total) = (number(e, "bytes"), number(e, "total"));
                (self.bytes, self.total) = (bytes, total);
                let within = if total > 0 { (bytes as f64 / total as f64).min(1.0) * 0.9 } else { 0.0 };
                let doing = self.step.as_ref().map_or("", |s| s.doing);
                let name = self.rows.iter().find(|r| r.stem == stem).map(|r| r.name.clone()).or(stem).unwrap_or_default();
                let of = if total > 0 { format!(" of {}", words::size(total)) } else { String::new() };
                let share = (self.steps_done as f64 + within) / self.step_count.max(1) as f64;
                self.progress = Some((share, format!("{doing} {name}: {}{of}", words::size(bytes))));
            }
            ("checked", _) if in_step => {
                let check = text(e, "check").unwrap_or_default();
                self.checks.insert(check.clone());
                let doing = self.step.as_ref().map_or("", |s| s.doing);
                let share = (self.steps_done as f64 + 0.95) / self.step_count.max(1) as f64;
                self.progress = Some((share, format!("{doing} {}: checking its {check}", stem.unwrap_or_default())));
            }
            ("installed", _) => {
                let name = self.rows.iter().find(|r| r.stem == stem).map(|r| r.name.clone()).or(stem).unwrap_or_default();
                self.installed.push(name);
                self.revoke_all(e);
            }
            ("restored", _) => {
                let name = self.rows.iter().find(|r| r.stem == stem).map(|r| r.name.clone()).or(stem).unwrap_or_default();
                self.outcomes.insert(key, "rolled back".to_owned());
                let build = text(e, "build").map(|b| words::long_day(&b).unwrap_or(b)).unwrap_or_default();
                self.notice = Some(format!("Rolled back {name} to the build of {build}."));
            }
            ("removed", _) => {
                self.outcomes.insert(key, "removed".to_owned());
                self.revoke_all(e);
            }
            ("current", _) => {
                self.outcomes.insert(key, "already current".to_owned());
            }
            ("verified", _) => {
                let result = text(e, "result").unwrap_or_default();
                let said = match result.as_str() {
                    "refreshed" => "refreshed".to_owned(),
                    "changed" => "changed: needs approval".to_owned(),
                    other => other.to_owned(),
                };
                self.outcomes.insert(key, said);
                if result == "changed" {
                    self.notice = Some(format!("{}: {}", stem.unwrap_or_default(), text(e, "reason").unwrap_or_default()));
                }
            }
            _ => {}
        }
    }

    /// The kept build put back by the core tool, a job of its own (EmuSen_Cores.md §5.4).
    pub(super) fn roll_back(&mut self, key: &str) {
        let Some(row) = self.row(key).cloned() else { return };
        let Some(stem) = row.stem.clone() else { return };
        if self.job.is_some() {
            return;
        }
        let step = plan::Step { request: json!({ "op": "core-rollback", "cores": [stem] }), doing: "Rolling back", rows: vec![row.key.clone()] };
        self.run(vec![step], Some(row.key));
    }

    /// A confirmed plan's jobs run in order, the earlier run's outcomes and notice cleared.
    pub(super) fn run(&mut self, steps: Vec<plan::Step>, acted_on: Option<String>) {
        self.outcomes.clear();
        self.installed.clear();
        self.notice = None;
        self.acted_on = acted_on;
        self.step_count = steps.len();
        self.steps = steps.into();
        self.steps_done = 0;
        self.next_step();
    }

    /// Update All's question, none while a job runs or where no core has an update (EmuSen_Interface.md §15.5).
    pub(super) fn update_all_question(&self) -> Option<crate::question::Question> {
        let rows = plan::with_updates(&self.rows);
        if self.job.is_some() || rows.is_empty() {
            return None;
        }
        let update = plan::update_mark();
        let pairs: Vec<(&super::row::Core, &Mark)> = rows.iter().map(|r| (*r, &update)).collect();
        Some(crate::tools::plan_question(&plan::update_all_title(&rows), &plan::sentences(&pairs)))
    }

    /// Every core with an update updated by the core tool's `core-update`, one job as a plan's updates are.
    pub(super) fn update_all(&mut self) {
        if self.job.is_some() {
            return;
        }
        let update = plan::update_mark();
        let rows = plan::with_updates(&self.rows);
        let pairs: Vec<(&super::row::Core, &Mark)> = rows.iter().map(|r| (*r, &update)).collect();
        let steps = plan::steps(&pairs);
        let first = rows.first().map(|r| r.key.clone());
        self.run(steps, first);
    }

    pub(super) fn poll_job(&mut self) -> bool {
        let Some((mut job, kind)) = self.job.take() else { return false };
        let mut events = Vec::new();
        let ended = match job.drain(&mut events) {
            Ok(ended) => ended,
            Err(e) => {
                self.notice = Some(words::refusal(&e));
                if kind == Kind::Fetch {
                    self.catalogue_failure = Some(e);
                }
                true
            }
        };
        for e in &events {
            self.take(e, kind);
        }
        if !ended {
            self.job = Some((job, kind));
            return !events.is_empty();
        }
        drop(job);
        match kind {
            Kind::Listing => {
                self.progress = None;
                let tool = std::mem::take(&mut self.tool_rows);
                self.rows = self.ordered(joined(&self.listing, &tool));
                self.read_catalogue_once();
            }
            Kind::Fetch | Kind::Verify => {
                self.progress = None;
                self.refresh_keeping(true);
            }
            Kind::Step => {
                self.steps_done += 1;
                self.next_step();
            }
        }
        true
    }
}
