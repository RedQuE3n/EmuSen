//! The Scraper on the tool screen (EmuSen_Qt.md §7.7.F): a row for the whole library and one for each console; A starts
//! a run over the row's games (`scrape_run`, the run's one owner), which asks only for what each game lacks of what the
//! Scraping settings ask for. While it runs the bar follows the service's progress, A on its row pauses and resumes it,
//! and the List card's Stop the scrape cancels it; X lists each game's result. No Qt here.

use super::scraper_eclipse::{EclipseScraper, APPLY_ECLIPSE, MEDIA_KINDS, SCRAPE_ONE};
use super::{Action, Bar, Column, Effect, Item, Mark, Pane, Source, Tone, Words};
use crate::card::{Pane as CardPane, Row as CardRow};
use crate::clients::ClientSource;
use crate::library::LibrarySource;
use crate::scrape_run::{self, Run};
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

/// A's actions on a row, and the List card's Stop the scrape and its question.
pub const START: &str = "start";
pub const PAUSE: &str = "pause";
pub const RESUME: &str = "resume";
pub const STOP: &str = "stop";

/// The whole library's row.
pub const ALL: &str = crate::library::ALL;

/// What the run's thread tells: a progress, or its end with what went wrong.
fn fetch_kinds(source: &ClientSource) -> Result<Value, String> {
    source.scraper().ok_or_else(|| crate::clients::NO_SCRAPER.to_owned()).and_then(|s| s.get(&json!({ "what": "kinds" })).map_err(|e| e.to_string()))
}

enum Told {
    Progress(Value),
    Ended(Result<(), String>),
}

/// The tool: the clients its runs go through, the rows' consoles, the test seam, and the run going or last ended.
pub struct Scraper {
    source: Arc<ClientSource>,
    consoles: Vec<(String, String)>,
    test: Option<Value>,
    /// The row the run was started from, its progress so far, and while it goes what its thread tells.
    scope: Option<String>,
    run: Option<Run>,
    told: Option<Receiver<Told>>,
    problem: Option<String>,
    acted: Option<String>,
    eclipse: EclipseScraper,
}

impl Scraper {
    /// The tool over `source`, `test` its scraper's test seam where one is given.
    pub fn new(source: Arc<ClientSource>, test: Option<Value>) -> Scraper {
        Scraper { source, consoles: Vec::new(), test, scope: None, run: None, told: None, problem: None, acted: None, eclipse: EclipseScraper::default() }
    }

    fn title_words() -> (&'static str, &'static str) {
        crate::home_card::tool_words(crate::home_card::SCRAPER).unwrap_or_default()
    }

    fn name(&self, key: &str) -> String {
        if key == ALL {
            return crate::library::PLACES[0].1.to_owned();
        }
        self.consoles.iter().find(|c| c.0 == key).map(|c| c.1.clone()).unwrap_or_default()
    }

    /// The run over the row of `key` started off the GUI thread: the library's games, the console's alone for a console.
    pub fn start(&mut self, key: &str) {
        self.spawn_run(key.to_owned(), None, None, None);
    }

    fn spawn_run(&mut self, scope: String, paths: Option<Vec<String>>, videos: Option<bool>, overwrite: Option<bool>) {
        self.spawn_worker(scope, paths, videos, overwrite, false);
    }

    fn spawn_resume_run(&mut self) {
        self.spawn_worker(ALL.to_owned(), None, None, None, true);
    }

    fn spawn_worker(&mut self, scope: String, paths: Option<Vec<String>>, videos: Option<bool>, overwrite: Option<bool>, resume: bool) {
        if self.running() {
            return;
        }
        let (tx, rx) = channel();
        let (source, test, filter_scope) = (self.source.clone(), self.test.clone(), scope.clone());
        let total = paths.as_ref().map(|p| p.len() as u64).unwrap_or(0);
        emusen_platform_client::diag::spawn_comm("emu-tool-io", "tool-scraper", emusen_platform_client::diag::ThreadRole::ToolWorker, move || {
            let started = if resume {
                let settings = match source.settings() {
                    Ok(s) => s,
                    Err(why) => return drop(tx.send(Told::Ended(Err(why)))),
                };
                let kinds = match fetch_kinds(&source) {
                    Ok(k) => k,
                    Err(why) => return drop(tx.send(Told::Ended(Err(why)))),
                };
                let mut req = scrape_run::request(&[], false, &settings, &kinds);
                req["resume"] = json!(true);
                source.scrape_start(&req, test.as_ref())
            } else {
                let games = match source.games() {
                    Ok(all) => all
                        .into_iter()
                        .filter(|g| match &paths {
                            Some(want) => want.iter().any(|p| p == &g.path),
                            None => filter_scope == ALL || g.system.as_deref() == Some(filter_scope.as_str()),
                        })
                        .collect::<Vec<_>>(),
                    Err(why) => return drop(tx.send(Told::Ended(Err(why)))),
                };
                if videos.is_some() || overwrite.is_some() {
                    let mut settings = match source.settings() {
                        Ok(s) => s,
                        Err(why) => return drop(tx.send(Told::Ended(Err(why)))),
                    };
                    if let Some(obj) = settings.as_object_mut() {
                        if let Some(v) = videos {
                            obj.insert("ScrapeVideos".to_owned(), json!(v));
                        }
                        if let Some(o) = overwrite {
                            obj.insert("ScrapeRefresh".to_owned(), json!(o));
                        }
                    }
                    let kinds = match fetch_kinds(&source) {
                        Ok(k) => k,
                        Err(why) => return drop(tx.send(Told::Ended(Err(why)))),
                    };
                    let req = scrape_run::request(&games, false, &settings, &kinds);
                    source.scrape_start(&req, test.as_ref())
                } else {
                    scrape_run::start(&source, &games, false, test.as_ref())
                }
            };
            if let Err(why) = started {
                return drop(tx.send(Told::Ended(Err(why))));
            }
            let followed = scrape_run::follow(&source, |p| drop(tx.send(Told::Progress(p))));
            let _ = tx.send(Told::Ended(followed));
        });
        self.scope = Some(scope);
        self.run = Some(Run { state: "running".into(), total, ..Run::default() });
        self.told = Some(rx);
        self.problem = None;
        self.acted = Some(self.scope.clone().unwrap_or_default());
    }

    fn persist_setting(&mut self, key: &str, value: Value) -> bool {
        match crate::clients::store_app_setting(&self.source.platform, key, value) {
            Ok(()) => {
                self.problem = None;
                true
            }
            Err(why) => {
                self.problem = Some(why.clone());
                self.eclipse.account_note = why;
                false
            }
        }
    }

    fn apply_config_action(&mut self, action: &str) {
        match action {
            "Scraping" | "toggle-scraping" => {
                let next = !self.eclipse.scraping_enabled;
                if self.persist_setting("Scraping", json!(next)) {
                    self.eclipse.scraping_enabled = next;
                    self.eclipse.refresh(&self.source, self.run.as_ref());
                }
            }
            "OpenEmuFallback" => {
                let next = !self.eclipse.openemu_fallback;
                if self.persist_setting("OpenEmuFallback", json!(next)) {
                    self.eclipse.openemu_fallback = next;
                    self.eclipse.provider = if self.eclipse.scraping_enabled && next {
                        "auto".to_owned()
                    } else if self.eclipse.scraping_enabled {
                        "screenscraper".to_owned()
                    } else {
                        "openemu".to_owned()
                    };
                    self.eclipse.refresh(&self.source, self.run.as_ref());
                }
            }
            "cycle-provider" => {
                let (next_p, next_ss, next_oe) = match self.eclipse.provider.as_str() {
                    "auto" => ("screenscraper", true, false),
                    "screenscraper" => ("openemu", false, true),
                    _ => ("auto", true, true),
                };
                self.persist_setting("Scraping", json!(next_ss));
                self.persist_setting("OpenEmuFallback", json!(next_oe));
                self.eclipse.provider = next_p.to_owned();
                self.eclipse.scraping_enabled = next_ss;
                self.eclipse.openemu_fallback = next_oe;
                self.eclipse.refresh(&self.source, self.run.as_ref());
            }
            "step-threads" => {
                let next = if self.eclipse.threads >= 6 { 1 } else { self.eclipse.threads + 1 };
                self.eclipse.threads = next;
                self.persist_setting("ScrapeThreads", json!(next));
                self.eclipse.refresh(&self.source, self.run.as_ref());
            }
            "cycle-region" => {
                const REGIONS: [&str; 5] = ["auto", "us", "eu", "jp", "wor"];
                let at = REGIONS.iter().position(|r| *r == self.eclipse.region).unwrap_or(0);
                let next = REGIONS[(at + 1) % REGIONS.len()];
                self.eclipse.region = next.to_owned();
                self.persist_setting("ScrapeRegion", json!(next));
            }
            "toggle-region-fallback" => {
                let next = !self.eclipse.region_fallback;
                self.eclipse.region_fallback = next;
                self.persist_setting("ScrapeRegionFallback", json!(next));
            }
            "cycle-lang" => {
                const LANGS: [&str; 5] = ["en", "fr", "de", "es", "ja"];
                let at = LANGS.iter().position(|l| *l == self.eclipse.language).unwrap_or(0);
                let next = LANGS[(at + 1) % LANGS.len()];
                self.eclipse.language = next.to_owned();
                self.persist_setting("ScrapeLanguage", json!(next));
            }
            "toggle-game-names" => {
                let next = !self.eclipse.game_names;
                self.eclipse.game_names = next;
                self.persist_setting("ScrapeGameNames", json!(next));
            }
            "login" | "scrape-account" => {
                if self.eclipse.account_signed_in {
                    let res = self.source.scraper().ok_or_else(|| crate::clients::NO_SCRAPER.to_owned()).and_then(|s| s.change(&json!({ "op": "sign_out" })).map_err(|e| e.to_string()));
                    match res {
                        Ok(_) => {
                            self.problem = None;
                            self.eclipse.account_note = "Signed out.".to_owned();
                        }
                        Err(why) => {
                            self.problem = Some(why.clone());
                            self.eclipse.account_note = why;
                        }
                    }
                    self.eclipse.refresh(&self.source, self.run.as_ref());
                } else {
                    self.eclipse.login_step = 1;
                    self.eclipse.pending_user.clear();
                    self.eclipse.account_note.clear();
                }
            }
            "cancel-login" => {
                self.eclipse.login_step = 0;
                self.eclipse.pending_user.clear();
            }
            "resume" | "scrape-resume" if !self.running() && self.eclipse.queued_count > 0 => {
                self.eclipse.latest_progress = None;
                self.eclipse.started_at_ms = crate::words::now();
                self.eclipse.monitor_visible = true;
                self.spawn_resume_run();
            }
            "videos" | "toggle-videos" | "ScrapeVideos" => {
                let next = !self.eclipse.videos;
                if self.persist_setting("ScrapeVideos", json!(next)) {
                    self.eclipse.videos = next;
                    self.eclipse.media_kinds.insert("ScrapeVideos".to_owned(), next);
                    self.eclipse.refresh(&self.source, self.run.as_ref());
                }
            }
            "overwrite" | "toggle-overwrite" | "ScrapeRefresh" => {
                let next = !self.eclipse.overwrite;
                if self.persist_setting("ScrapeRefresh", json!(next)) {
                    self.eclipse.overwrite = next;
                    self.eclipse.refresh(&self.source, self.run.as_ref());
                }
            }
            key if key.starts_with("Scrape") => {
                let next = !self.eclipse.media_kinds.get(key).copied().unwrap_or(false);
                if self.persist_setting(key, json!(next)) {
                    self.eclipse.media_kinds.insert(key.to_owned(), next);
                    self.eclipse.refresh(&self.source, self.run.as_ref());
                }
            }
            other if other.starts_with("kind:") => {
                let key = &other[5..];
                self.apply_config_action(key);
            }
            _ => {}
        }
    }

    /// The run paused or resumed.
    pub fn pause(&mut self, paused: bool) {
        if let Err(why) = self.source.scrape_pause(paused) {
            self.problem = Some(why);
        }
    }

    /// The run stopped; what was fetched is kept.
    pub fn stop(&mut self) {
        if let Err(why) = self.source.scrape_cancel() {
            self.problem = Some(why);
        }
    }

    pub fn run(&self) -> Option<&Run> {
        self.run.as_ref()
    }

    /// The row's state: how far its run is, or how it ended.
    fn state(&self, key: &str) -> Words {
        let Some(run) = self.run.as_ref().filter(|_| self.scope.as_deref() == Some(key)) else { return Words::new("", Tone::Muted) };
        match (self.running(), run.paused) {
            (true, true) => Words::new(format!("Paused, {} of {}", run.done, run.total), Tone::Attention),
            (true, false) if run.total > 0 => Words::new(format!("{} of {}", run.done, run.total), Tone::Accent),
            (true, false) => Words::new("Starting", Tone::Accent),
            (false, _) => {
                let (words, tone) = self.outcome();
                Words::new(words, tone)
            }
        }
    }

    /// How the last run ended, said short: Stopped, Failed, Done with failures, or Done.
    fn outcome(&self) -> (&'static str, Tone) {
        match self.run.as_ref() {
            _ if self.problem.is_some() => ("Failed", Tone::Error),
            Some(r) if r.state == "cancelled" || r.state == "stopped" => ("Stopped", Tone::Muted),
            Some(r) if r.why.is_some() => ("Failed", Tone::Error),
            Some(r) if r.failed > 0 => ("Done, with failures", Tone::Attention),
            _ => ("Done", Tone::Success),
        }
    }

    /// A game's name as its result line says it: its file's name less its extension.
    fn game(path: &str) -> String {
        std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }
}

impl Source for Scraper {
    fn title(&self) -> &str {
        Scraper::title_words().0
    }

    fn section_word(&self) -> &str {
        "Section"
    }

    fn columns(&self) -> Vec<Column> {
        vec![
            Column { title: "Console", fill: 1.0, least: 190.0, trailing: false, gives_way: false },
            Column { title: "State", fill: 0.0, least: 0.0, trailing: true, gives_way: false },
        ]
    }

    fn items(&self) -> Vec<Item> {
        std::iter::once(ALL.to_owned())
            .chain(self.consoles.iter().map(|c| c.0.clone()))
            .map(|key| {
                let name = self.name(&key);
                Item { cells: vec![Words::text(&name), self.state(&key)], search: name, key, ..Item::default() }
            })
            .collect()
    }

    /// The row's name and what the tool does; for the run's row the game in hand and its step, the latest result, what
    /// last failed, and how the run ended.
    fn pane(&self, key: Option<&str>) -> Pane {
        let mut sentences = vec![Words::text(Scraper::title_words().1)];
        let title = key.map(|k| self.name(k)).unwrap_or_else(|| self.title().to_owned());
        if let (Some(run), true) = (self.run.as_ref(), key.is_some() && key == self.scope.as_deref()) {
            if let Some((path, step)) = run.current.as_ref().filter(|_| self.running()) {
                sentences.push(Words::new(format!("{}: {step}", Scraper::game(path)), Tone::Accent));
            }
            if let Some((path, words, failed)) = run.results.first() {
                sentences.push(Words::new(format!("{}: {words}", Scraper::game(path)), if *failed { Tone::Error } else { Tone::Text }));
            }
            if let Some(failure) = &run.last_failure {
                sentences.push(Words::new(failure, Tone::Error));
            }
            if let Some(why) = self.problem.as_ref().or(run.why.as_ref()) {
                sentences.push(Words::new(format!("It could not run: {why}"), Tone::Error));
            }
            if run.results.len() > 1 {
                sentences.push(Words::new(format!("X lists all {} lines.", run.results.len()), Tone::Muted));
            }
        } else if let Some(why) = self.problem.as_ref() {
            sentences.push(Words::new(why, Tone::Error));
        }
        Pane { title, caption: String::new(), sentences }
    }

    /// The run's progress, paused or going, or how the last one ended.
    fn bar(&self) -> Bar {
        let Some(run) = self.run.as_ref() else { return Bar { line: Words::new("No job has run", Tone::Muted), ..Bar::default() } };
        if self.running() {
            let doing = if run.paused { "Paused" } else { "Scraping" };
            return Bar { line: Words::text(format!("{doing}: {} of {}", run.done, run.total)), progress: Some(run.share()), ..Bar::default() };
        }
        let (words, tone) = self.outcome();
        Bar { line: Words::new(format!("{words}: {} of {}", run.done, run.total), tone), ..Bar::default() }
    }

    fn action(&self, key: &str) -> Option<Action> {
        (key == ALL || self.consoles.iter().any(|c| c.0 == key)).then(|| Action::new(START, "Start"))
    }

    /// A on the run's row pauses it, or resumes it.
    fn running_action(&self, key: &str) -> Option<Action> {
        let run = self.run.as_ref().filter(|_| self.scope.as_deref() == Some(key))?;
        Some(if run.paused { Action::new(RESUME, "Resume") } else { Action::new(PAUSE, "Pause") })
    }

    fn plans(&self) -> bool {
        false
    }

    /// Each game's result of the row's last run, the newest first.
    fn page(&self, key: &str, _marked: Option<&Mark>) -> Vec<CardRow> {
        let Some(run) = self.run.as_ref().filter(|_| self.scope.as_deref() == Some(key)) else { return Vec::new() };
        run.results
            .iter()
            .enumerate()
            .map(|(at, (path, words, _))| {
                let line = format!("{}: {words}", Scraper::game(path));
                CardRow::new(&format!("line{at}"), &line).pane(CardPane::said(&line, ""))
            })
            .collect()
    }

    /// Reference List card rows: run controls, ScreenScraper toggle, member account, video/overwrite, and media kinds.
    fn list_rows(&self) -> Vec<CardRow> {
        let mut rows = Vec::new();
        if self.running() {
            rows.push(CardRow::new(STOP, "Stop the scrape"));
        } else if self.eclipse.queued_count > 0 {
            rows.push(CardRow::new("scrape-resume", "Resume queued").value(&crate::words::games(self.eclipse.queued_count)));
        }
        rows.push(CardRow::new("toggle-scraping", "ScreenScraper").value(if self.eclipse.scraping_enabled { "On" } else { "Off" }).steps());
        let account_val = if self.eclipse.account_signed_in {
            format!("{} · Sign out", self.eclipse.account_name)
        } else if !self.eclipse.account_note.is_empty() {
            self.eclipse.account_note.clone()
        } else {
            "Log in".to_owned()
        };
        rows.push(CardRow::new("scrape-account", "Member account").value(&account_val));
        rows.push(CardRow::new("toggle-videos", "Videos").value(if self.eclipse.videos { "On" } else { "Off" }).steps());
        rows.push(CardRow {
            section_end: true,
            ..CardRow::new("toggle-overwrite", "Overwrite").value(if self.eclipse.overwrite { "On" } else { "Off" }).steps()
        });
        for (key, label) in MEDIA_KINDS {
            let on = self.eclipse.media_kinds.get(key).copied().unwrap_or(false);
            rows.push(CardRow::new(&format!("kind:{key}"), label).value(if on { "On" } else { "Off" }).steps());
        }
        rows
    }

    fn step(&mut self, key: &str, item: &str, _by: i32) -> Option<Vec<CardRow>> {
        if key != "list" {
            return None;
        }
        match item {
            "toggle-videos" | "toggle-overwrite" | "toggle-scraping" => self.apply_config_action(item),
            other if other.starts_with("kind:") => self.apply_config_action(other),
            _ => return None,
        }
        Some(if self.eclipse.enabled { self.eclipse.list_page(self.running()) } else { self.list_rows() })
    }

    fn act(&mut self, action: &str, key: Option<&str>, _section: &str) -> Effect {
        match (action, key) {
            (START, Some(key)) => self.start(key),
            (PAUSE, _) => self.pause(true),
            (RESUME, _) => self.pause(false),
            (STOP, _) if self.running() => return Effect::Ask(scrape_run::stop_question(), STOP.to_owned()),
            ("toggle-mark", Some(path)) => self.eclipse.toggle_mark(path),
            (SCRAPE_ONE, Some(path)) => return self.eclipse.ask_scrape_one(path),
            ("mark-missing", _) => {
                let add: Vec<String> = self.eclipse.visible_games().into_iter().filter(|g| !g.missing.is_empty()).map(|g| g.path.clone()).collect();
                self.eclipse.marked.extend(add);
            }
            ("mark-all", _) => {
                let add: Vec<String> = self.eclipse.visible_games().into_iter().map(|g| g.path.clone()).collect();
                self.eclipse.marked.extend(add);
            }
            ("clear-marks", _) => self.eclipse.marked.clear(),
            ("clear-search", _) => {
                self.eclipse.search.clear();
                self.eclipse.ensure_focus(&self.source);
            }
            ("open-status", _) => {
                self.eclipse.monitor_visible = true;
            }
            (other @ ("toggle-videos" | "toggle-overwrite" | "toggle-scraping" | "scrape-account" | "scrape-resume"), _) => {
                self.apply_config_action(other);
            }
            (other, _) if other.starts_with("kind:") => self.apply_config_action(other),
            _ => {}
        }
        Effect::Done
    }

    fn answer(&mut self, asked: &str, yes: bool) {
        if !yes {
            self.eclipse.pending_paths.clear();
            self.eclipse.pending_one = None;
            return;
        }
        match asked {
            STOP => self.stop(),
            APPLY_ECLIPSE => {
                let paths = std::mem::take(&mut self.eclipse.pending_paths);
                if !paths.is_empty() {
                    self.eclipse.marked.clear();
                    self.eclipse.latest_progress = None;
                    self.eclipse.started_at_ms = crate::words::now();
                    self.eclipse.monitor_visible = true;
                    self.spawn_run(ALL.to_owned(), Some(paths), Some(self.eclipse.videos), Some(self.eclipse.overwrite));
                }
            }
            SCRAPE_ONE => {
                if let Some(path) = self.eclipse.pending_one.take() {
                    self.eclipse.marked.remove(&path);
                    self.eclipse.latest_progress = None;
                    self.eclipse.started_at_ms = crate::words::now();
                    self.eclipse.monitor_visible = true;
                    self.spawn_run(ALL.to_owned(), Some(vec![path]), Some(self.eclipse.videos), Some(self.eclipse.overwrite));
                }
            }
            _ => {}
        }
    }

    /// The consoles read anew from the library's shelves, as the screen opens; a running run is followed on.
    fn refresh(&mut self) {
        let systems = self.source.systems().unwrap_or_default();
        let shelves = self.source.shelves().unwrap_or_default();
        self.consoles = shelves.iter().filter_map(|id| systems.iter().find(|s| &s.id == id)).map(|s| (s.id.clone(), crate::library::console_name(s))).collect();
        self.consoles.dedup();
        self.eclipse.refresh(&self.source, self.run.as_ref());
    }

    fn poll(&mut self) -> bool {
        let Some(told) = self.told.as_ref() else { return false };
        let mut changed = false;
        let mut ended_now = false;
        while let Ok(t) = told.try_recv() {
            changed = true;
            match t {
                Told::Progress(p) => {
                    self.eclipse.latest_progress = Some(p.clone());
                    self.run = Some(Run::of(&p));
                }
                Told::Ended(ended) => {
                    self.told = None;
                    ended_now = true;
                    if let Err(why) = ended {
                        self.problem = Some(why);
                    }
                    if let Some(run) = self.run.as_mut().filter(|r| r.going()) {
                        run.state = "stopped".into();
                    }
                    break;
                }
            }
        }
        if ended_now {
            self.eclipse.refresh(&self.source, self.run.as_ref());
        }
        changed
    }

    fn running(&self) -> bool {
        self.told.is_some()
    }

    fn acted_on(&mut self) -> Option<String> {
        self.acted.take()
    }

    /// A run's end leaves the library with new pictures and facts.
    fn changes_library(&self) -> bool {
        true
    }

    fn set_eclipse(&mut self, eclipse: bool) {
        self.eclipse.enabled = eclipse;
        if eclipse && !self.eclipse.initialized {
            self.eclipse.refresh(&self.source, self.run.as_ref());
        }
    }

    fn card_breadcrumb(&self, key: &str) -> Option<String> {
        if !self.eclipse.enabled {
            return None;
        }
        if key == "list" {
            return Some("Tools / Scraper".to_owned());
        }
        self.eclipse.games.iter().find(|g| g.path == key).map(|g| format!("Scraper / {}", g.title))
    }

    fn card_detail_pane(&self, rows: &[CardRow], at: usize) -> Option<(String, String)> {
        self.eclipse.enabled.then(|| crate::tools::eclipse_detail_pane(rows, at)).flatten()
    }

    fn eclipse_view(&self) -> Option<Value> {
        self.eclipse.enabled.then(|| self.eclipse.projection(self.running(), self.run.as_ref(), self.problem.as_deref()))
    }

    fn eclipse_choose_filter(&mut self, key: &str) {
        self.eclipse.choose_filter(&self.source, key);
    }

    fn eclipse_focus_zone_code(&mut self, code: i32) {
        self.eclipse.focus_zone = (code.clamp(0, 4)) as usize;
    }

    fn eclipse_set_field(&mut self, field: i32, text: &str) {
        if field != 1 {
            return;
        }
        if self.eclipse.login_step == 1 {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                self.eclipse.login_step = 0;
                self.eclipse.pending_user.clear();
            } else {
                self.eclipse.pending_user = trimmed.to_owned();
                self.eclipse.login_step = 2;
            }
        } else if self.eclipse.login_step == 2 {
            let user = std::mem::take(&mut self.eclipse.pending_user);
            self.eclipse.login_step = 0;
            let res = self.source.scraper().ok_or_else(|| crate::clients::NO_SCRAPER.to_owned()).and_then(|s| {
                s.change(&json!({ "op": "settings", "developer_files": true })).map_err(|e| e.to_string())?;
                s.change(&json!({ "op": "sign_in", "user": user, "password": text })).map_err(|e| e.to_string())
            });
            match res {
                Ok(_) => {
                    self.problem = None;
                    self.eclipse.account_note = format!("Signed in as {user}.");
                }
                Err(why) => {
                    self.problem = Some(why.clone());
                    self.eclipse.account_note = why;
                }
            }
            self.eclipse.refresh(&self.source, self.run.as_ref());
        }
    }

    fn typing_prompt(&self) -> Option<(String, String, bool)> {
        match self.eclipse.login_step {
            1 => Some(("Log in to ScreenScraper".to_owned(), "Your ScreenScraper member user name.".to_owned(), false)),
            2 => Some(("ScreenScraper password".to_owned(), format!("Password for {}", self.eclipse.pending_user), true)),
            _ => None,
        }
    }

    fn submit_typed(&mut self, kept: bool, text: &str) {
        if !kept {
            self.apply_config_action("cancel-login");
            return;
        }
        self.eclipse_set_field(1, text);
    }

    fn problem(&self) -> Option<String> {
        self.problem.clone()
    }

    fn eclipse_act_code(&mut self, code: i32, key: Option<&str>) -> Effect {
        match code {
            0 => {
                let Some(g) = key.and_then(|k| self.eclipse.games.iter().find(|r| r.path == k)).or_else(|| self.eclipse.focused_game()).cloned() else {
                    return Effect::Done;
                };
                Effect::Page(g.title.clone(), self.eclipse.row_page(&g.path, &self.source))
            }
            1 => Effect::Page("List".to_owned(), self.eclipse.list_page(self.running())),
            2 => self.eclipse.apply_question(self.running()),
            3 => {
                if let Some(k) = key {
                    self.eclipse.focused_row_key = Some(k.to_owned());
                    self.eclipse.focus_zone = 1;
                    self.eclipse.sync_focused_media(&self.source);
                }
                Effect::Done
            }
            4 => {
                match key {
                    Some(k @ ("videos" | "overwrite")) => self.apply_config_action(k),
                    _ => {}
                }
                Effect::Done
            }
            5 => {
                match key {
                    Some("pause") if self.running() => {
                        let paused = self.run.as_ref().is_some_and(|r| r.paused);
                        self.pause(!paused);
                    }
                    Some("cancel") if self.running() => return Effect::Ask(scrape_run::stop_question(), STOP.to_owned()),
                    Some("cancel" | "clear" | "hide") => self.eclipse.monitor_visible = false,
                    Some("focusWorker") => {}
                    _ => {}
                }
                Effect::Done
            }
            6 => {
                if let Some(p) = key.filter(|s| !s.is_empty()) {
                    self.eclipse.focused_row_key = Some(p.to_owned());
                    self.eclipse.focus_zone = 1;
                    self.eclipse.sync_focused_media(&self.source);
                }
                Effect::Done
            }
            7 if self.running() => {
                let paused = self.run.as_ref().is_some_and(|r| r.paused);
                self.pause(!paused);
                Effect::Done
            }
            8 if self.running() => Effect::Ask(scrape_run::stop_question(), STOP.to_owned()),
            8 => {
                self.eclipse.monitor_visible = false;
                Effect::Done
            }
            9 => {
                if let Some(action) = key {
                    self.apply_config_action(action);
                }
                Effect::Done
            }
            10 => {
                self.apply_config_action("cancel-login");
                Effect::Done
            }
            11 => {
                self.eclipse.choose_status_filter(&self.source, key.unwrap_or("all"));
                Effect::Done
            }
            12 => {
                if let Some(path) = key.filter(|s| !s.is_empty()) {
                    self.eclipse.focused_row_key = Some(path.to_owned());
                    self.eclipse.sync_focused_media(&self.source);
                    return self.eclipse.ask_scrape_one(path);
                }
                Effect::Done
            }
            13 => {
                let tab = match key.unwrap_or("media") {
                    "account" => "account",
                    "log" => "log",
                    _ => "media",
                };
                self.eclipse.right_tab = tab.to_owned();
                Effect::Done
            }
            14 => {
                match key.unwrap_or("filtered") {
                    "all" => {
                        let paths: Vec<String> = self.eclipse.games.iter().filter(|g| !g.excluded).map(|g| g.path.clone()).collect();
                        self.eclipse.marked = paths.into_iter().collect();
                    }
                    "filtered" => {
                        self.eclipse.marked.clear();
                    }
                    _ => {}
                }
                self.eclipse.apply_question(self.running())
            }
            15 => {
                self.apply_config_action("Scraping");
                Effect::Done
            }
            16 => {
                self.apply_config_action("cycle-provider");
                Effect::Done
            }
            17 => {
                self.apply_config_action("OpenEmuFallback");
                Effect::Done
            }
            18 => {
                self.apply_config_action("step-threads");
                Effect::Done
            }
            19 => self.eclipse.apply_question(self.running()),
            20 => {
                let paths: Vec<String> = self.eclipse.games.iter().filter(|g| !g.excluded).map(|g| g.path.clone()).collect();
                self.eclipse.marked = paths.into_iter().collect();
                self.eclipse.apply_question(self.running())
            }
            21 => {
                self.eclipse.marked.clear();
                self.eclipse.apply_question(self.running())
            }
            _ => Effect::Done,
        }
    }

    fn eclipse_action_key(&mut self, key: &str) -> Effect {
        match key {
            "more" => self.eclipse_act_code(0, None),
            "list" => self.eclipse_act_code(1, None),
            "apply" => self.eclipse_act_code(2, None),
            "prevFilter" => {
                self.eclipse.step_filter(&self.source, -1);
                Effect::Done
            }
            "nextFilter" => {
                self.eclipse.step_filter(&self.source, 1);
                Effect::Done
            }
            other => self.eclipse_act_code(5, Some(other)),
        }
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
            _ => return Effect::Done,
        };
        if self.eclipse.login_step > 0 && code == 7 {
            self.apply_config_action("cancel-login");
            return Effect::Done;
        }
        let running = self.running();
        if code == 4 && self.eclipse.focus_zone == 4 {
            let action = self.eclipse.config_action_at(running);
            self.apply_config_action(action);
            return Effect::Done;
        }
        if code == 4 && self.eclipse.focus_zone == 2 {
            let action = if self.eclipse.focused_toggle_idx == 0 { "videos" } else { "overwrite" };
            self.apply_config_action(action);
            return Effect::Done;
        }
        let pause_hit = self.eclipse.focus_zone == 3 && self.eclipse.monitor_btn == 0 && code == 4 && running;
        let effect = self.eclipse.navigate(&self.source, running, dir);
        if pause_hit {
            let paused = self.run.as_ref().is_some_and(|r| r.paused);
            self.pause(!paused);
        }
        effect
    }

    fn set_eclipse_search(&mut self, words: &str) {
        self.eclipse.search = words.to_owned();
        self.eclipse.ensure_focus(&self.source);
    }

    fn eclipse_screen_code(&self) -> i32 {
        if self.eclipse.enabled { 2 } else { 0 }
    }
}
