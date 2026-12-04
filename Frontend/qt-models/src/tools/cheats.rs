//! Cheats on the tool screen: whether the player's cheat database is installed, how many files it holds and the date of
//! its newest, and the library's games it has a file for, by console, each with the state of the game's own list (the
//! list the Pause Card and the game page switch, cheats.rs). The database is read through the base's own calls: its
//! folder and attribution from the session table's DB_STATUS, its files from `emusen_cheats_database_*`, and a game's
//! file by the database's own `find`, kept to the console's cheat systems. The library is matched on a thread of its own.
//! The List card gets or updates the database: downloaded by the base's HTTP client (`emusen_net_download_*`), its
//! progress on the bar and a stop on the List card, then installed by `emusen_cheats_install`, which leaves the database
//! as it was when the download is stopped or fails. A on a game with no list of its own makes it from the game's file,
//! read with its console's codecs by `emusen_cheats_parse` (EmuSen_Qt.md §7.7.V). No Qt here.

use super::cores::words::size;
use super::{Action, Bar, Column, FileDialogSpec, Item, Mark, Pane, Source, Tone, Words};
use crate::card::{Pane as CardPane, Row as CardRow};
use crate::cheats::{count_words, on_words, List, Switch};
use crate::clients::ClientSource;
use crate::library::LibrarySource;
use crate::question::Question;
use emusen_crystal_client::consts::{CHEAT_DB_PRUNE, CHEAT_DB_STATUS};
use emusen_crystal_client::service_flags::NO_GAME;
use emusen_platform_client::cheats::CheatsDatabase;
use emusen_platform_client::net::{Download, State};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

/// The List card's rows: the database got or updated, and the download stopped; A's action on a game with no list.
pub const GET: &str = "get";
pub const STOP: &str = "stop";
pub const MAKE: &str = "make";

/// A library game the database has a file for: its path, name, system, the file's system folder, game and path, the
/// console its own list is kept under, and that list, none where it has none yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Game {
    pub path: String,
    pub name: String,
    pub console: String,
    pub file: (String, String),
    pub cht: String,
    pub list_console: String,
    pub list: Vec<Switch>,
}

/// What a read of the database found: its folder, whether it is there, its attribution, how many files it holds, the
/// newest file's time in seconds since 1970, the consoles with games in it by id and name, and those games.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub directory: String,
    pub exists: bool,
    pub attribution: String,
    pub files: usize,
    pub newest: Option<i64>,
    pub consoles: Vec<(String, String)>,
    pub games: Vec<Game>,
}

/// The database and the library read and matched, as one read does it; what failed in words.
pub fn read(source: &ClientSource) -> Result<Found, String> {
    read_for(source, None)
}

/// Reads the cheat database and matches either `requested_game` alone or the full library.
fn read_for(source: &ClientSource, requested_game: Option<&str>) -> Result<Found, String> {
    let target = requested_game.map(str::trim).filter(|s| !s.is_empty());
    let words = |e: emusen_crystal_client::Error| e.to_string();
    let status = source.runtime.session_service(0, NO_GAME).and_then(|s| s.cheat_op(0, CHEAT_DB_STATUS, &json!({}))).map_err(words)?;
    let text = |k: &str| status[k].as_str().unwrap_or_default().to_owned();
    let mut found = Found { directory: text("directory"), exists: status["exists"].as_bool() == Some(true), attribution: text("attribution"), ..Found::default() };
    if !found.exists {
        return Ok(found);
    }
    let db = CheatsDatabase::open(&source.platform, &found.directory).map_err(|e| e.to_string())?;
    let entries = db.entries().map_err(|e| e.to_string())?;
    found.files = entries.len();
    let seconds = |p: &str| std::fs::metadata(p).and_then(|m| m.modified()).ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64);
    found.newest = entries.iter().filter_map(|e| seconds(&e.2)).max();
    if entries.is_empty() {
        return Ok(found);
    }
    let systems = source.systems()?;
    for game in source.games()? {
        if target.is_some_and(|req| game.path != req) {
            continue;
        }
        let Some(system) = systems.iter().find(|s| Some(&s.id) == game.system.as_ref()).filter(|s| !s.cheat_systems.is_empty()) else { continue };
        let name = std::path::Path::new(&game.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let places = db.query(&json!({ "op": "find", "text": name, "limit": entries.len() })).map_err(|e| e.to_string())?;
        let ours = |e: &&(String, String, String)| system.cheat_systems.iter().any(|c| c.eq_ignore_ascii_case(&e.0));
        let Some(entry) = places.as_array().into_iter().flatten().filter_map(Value::as_u64).filter_map(|at| entries.get(at as usize)).find(ours) else { continue };
        let list = List::of(&source.platform, &system.console, &game.path)?.map(|l| l.switches()).unwrap_or_default();
        if !found.consoles.iter().any(|c| c.0 == system.id) {
            found.consoles.push((system.id.clone(), crate::library::console_name(system)));
        }
        found.games.push(Game {
            path: game.path.clone(),
            name,
            console: system.id.clone(),
            file: (entry.0.clone(), entry.1.clone()),
            cht: entry.2.clone(),
            list_console: system.console.clone(),
            list,
        });
    }
    Ok(found)
}

/// A download waited on and, once done, installed into `directory`, on the thread this is called from: the words of
/// what was installed, or of why nothing was, each said where it happened. A download stopped installs nothing.
fn fetch_and_install(source: &ClientSource, download: &Download, directory: &str) -> Words {
    let error = |words: String| Words::new(words, Tone::Error);
    let state = loop {
        // The thread's own check period, a constant of the design: a stop ends the wait within it.
        match download.wait(100) {
            State::Running => continue,
            other => break other,
        }
    };
    if let Some(words) = ended(state, download.failure()) {
        return words;
    }
    let zip = match archive(download.body()) {
        Ok(zip) => zip,
        Err(words) => return words,
    };
    match source.platform.cheats_install(&zip, directory) {
        Ok(answer) => match answer["installed"].as_u64() {
            Some(n) => Words::new(format!("Installed {n} cheat file(s)"), Tone::Success),
            None => error(format!("It was installed, but the answer could not be read: {answer}")),
        },
        Err(e) => error(format!("It could not be installed: {e}")),
    }
}

/// How a download that has ended is said, from its state and its failure record: none where it is done and its archive
/// is to be read, else the words of why nothing is installed.
pub fn ended(state: State, failure: Result<Option<Value>, impl std::fmt::Display>) -> Option<Words> {
    let error = |words: String| Some(Words::new(words, Tone::Error));
    match (state, failure) {
        (State::Done, _) => None,
        (State::Cancelled, _) => Some(Words::new("Stopped", Tone::Muted)),
        (_, Ok(Some(why))) => match why["message"].as_str() {
            Some(message) => error(format!("It could not be downloaded: {message}")),
            None => error(format!("It could not be downloaded, and why could not be read: {why}")),
        },
        (_, Ok(None)) => error("It could not be downloaded, and no reason was given".to_owned()),
        (_, Err(e)) => error(format!("It could not be downloaded, and why could not be read: {e}")),
    }
}

/// A done download's archive as its body read gives it, or the words of why there is none to install.
pub fn archive(body: Result<Option<Vec<u8>>, impl std::fmt::Display>) -> Result<Vec<u8>, Words> {
    match body {
        Ok(Some(zip)) => Ok(zip),
        Ok(None) => Err(Words::new("It was downloaded, but there was no archive to install".to_owned(), Tone::Error)),
        Err(e) => Err(Words::new(format!("The downloaded archive could not be read: {e}"), Tone::Error)),
    }
}

/// What the bar says once a list is made: nothing where every cheat of the file is in it, else how many were left out.
pub fn made_words(left_out: u64) -> Option<Words> {
    (left_out > 0).then(|| Words::new(format!("Its list was made; {left_out} cheat(s) of the file could not be held in it"), Tone::Attention))
}

/// Summary reported by the off-thread `CHEAT_DB_PRUNE` worker.
struct PruneSummary {
    pruned: usize,
    bytes: u64,
    failed: Vec<String>,
}

/// The tool: the clients it reads through, the address it downloads from, what the last read found, the read going,
/// the download going with what its thread tells, how the last download ended, and what failed.
pub struct Cheats {
    pub(super) source: Arc<ClientSource>,
    url: String,
    found: Option<Found>,
    reading: Option<(u64, Option<String>, Receiver<Result<(Found, Option<super::cheats_eclipse::EclipseRead>), String>>)>,
    read_gen: u64,
    read_seq: Arc<AtomicU64>,
    read_lock: Arc<Mutex<()>>,
    pub(super) download: Option<(Arc<Download>, Receiver<Words>)>,
    prune_planning: Option<Receiver<Result<Value, String>>>,
    pruning: Option<Receiver<Result<(PruneSummary, Found, Option<super::cheats_eclipse::EclipseRead>), String>>>,
    pending_prune_bytes: u64,
    pending_question: Option<(Question, String)>,
    outcome: Option<Words>,
    problem: Option<String>,
    acted: Option<String>,
    eclipse: bool,
    eclipse_state: super::cheats_eclipse::State,
}

impl Cheats {
    /// The tool over `source`, its database downloaded from `url` where one is named, else the header's address.
    pub fn new(source: Arc<ClientSource>, url: Option<String>) -> Cheats {
        let url = url.unwrap_or_else(|| emusen_platform_client::cheats::database_url().to_owned());
        Cheats {
            source,
            url,
            found: None,
            reading: None,
            read_gen: 0,
            read_seq: Arc::new(AtomicU64::new(0)),
            read_lock: Arc::new(Mutex::new(())),
            download: None,
            prune_planning: None,
            pruning: None,
            pending_prune_bytes: 0,
            pending_question: None,
            outcome: None,
            problem: None,
            acted: None,
            eclipse: false,
            eclipse_state: super::cheats_eclipse::State::default(),
        }
    }

    /// Runs `CHEAT_DB_PRUNE` dry-run off the GUI thread to build the `#14` confirmation prompt.
    fn start_prune_preview(&mut self) {
        if self.running() {
            return;
        }
        let (tx, rx) = channel();
        let source = self.source.clone();
        emusen_platform_client::diag::spawn_comm("emu-tool-io", "tool-cheats:prune-plan", emusen_platform_client::diag::ThreadRole::ToolWorker, move || {
            let res = source
                .runtime
                .session_service(0, NO_GAME)
                .and_then(|s| s.cheat_op(0, CHEAT_DB_PRUNE, &json!({ "apply": false })))
                .map_err(|e| e.to_string());
            drop(tx.send(res));
        });
        self.prune_planning = Some(rx);
    }

    /// Applies `CHEAT_DB_PRUNE` and re-reads the database off the GUI thread.
    fn start_prune_apply(&mut self) {
        if self.running() {
            return;
        }
        let (tx, rx) = channel();
        let source = self.source.clone();
        let want_eclipse = self.eclipse;
        let req = (want_eclipse && !self.eclipse_state.requested_game.is_empty()).then(|| self.eclipse_state.requested_game.clone());
        let planned_bytes = self.pending_prune_bytes;
        let read_lock = self.read_lock.clone();
        self.eclipse_state.pruning = true;
        emusen_platform_client::diag::spawn_comm("emu-tool-io", "tool-cheats:prune-apply", emusen_platform_client::diag::ThreadRole::ToolWorker, move || {
            let _guard = read_lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let run = (|| -> Result<(PruneSummary, Found, Option<super::cheats_eclipse::EclipseRead>), String> {
                let res = source
                    .runtime
                    .session_service(0, NO_GAME)
                    .and_then(|s| s.cheat_op(0, CHEAT_DB_PRUNE, &json!({ "apply": true })))
                    .map_err(|e| e.to_string())?;
                let pruned = res["pruned"].as_u64().unwrap_or(0) as usize;
                let failed: Vec<String> = res["failed"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect();
                let found = read_for(&source, req.as_deref())?;
                let ec = if want_eclipse {
                    let mut read = super::cheats_eclipse::read_eclipse_for(&source, &found, req.as_deref())?;
                    if req.is_none() {
                        super::cheats_eclipse::ensure_initial_cht(&source, &mut read);
                    }
                    Some(read)
                } else {
                    None
                };
                Ok((PruneSummary { pruned, bytes: planned_bytes, failed }, found, ec))
            })();
            drop(tx.send(run));
        });
        self.pruning = Some(rx);
    }

    /// The download started off the GUI thread, into the folder the last read found; installed when it ends.
    pub fn get(&mut self) {
        let Some(directory) = self.found.as_ref().map(|f| f.directory.clone()).filter(|_| !self.running()) else { return };
        let download = match Download::start(&self.source.platform, &json!({ "url": self.url, "timeout_ms": null })) {
            Ok(d) => Arc::new(d),
            Err(e) => {
                self.outcome = Some(Words::new(format!("It could not be downloaded: {e}"), Tone::Error));
                return;
            }
        };
        let (tx, rx) = channel();
        let (source, held) = (self.source.clone(), download.clone());
        emusen_platform_client::diag::spawn_comm("emu-tool-io", "tool-cheats:install", emusen_platform_client::diag::ThreadRole::ToolWorker, move || drop(tx.send(fetch_and_install(&source, &held, &directory))));
        self.download = Some((download, rx));
        self.eclipse_state.set_downloading(true);
        self.outcome = None;
    }

    /// The download stopped; the database stays as it was.
    pub fn stop(&mut self) {
        if let Some((download, _)) = &self.download {
            download.cancel();
        }
    }

    /// The game's own list made from its file in the database, read with its console's codecs, and saved.
    pub fn make(&mut self, key: &str) {
        let platform = self.source.platform.clone();
        let Some(game) = self.found.as_mut().and_then(|f| f.games.iter_mut().find(|g| g.path == key)) else { return };
        let made = (|| -> Result<(Vec<Switch>, u64), String> {
            let parsed = platform.cheats_parse(&json!({ "path": game.cht, "system": game.console })).map_err(|e| e.to_string())?;
            let left_out = parsed["left_out"].as_u64().ok_or_else(|| format!("the answer could not be read: {parsed}"))?;
            let mut list = List::of(&platform, &game.list_console, &game.path)?.ok_or_else(|| format!("{} can have no list", game.name))?;
            list.file = parsed["file"].clone();
            list.save(&platform)?;
            Ok((list.switches(), left_out))
        })();
        match made {
            Ok((list, left_out)) => {
                game.list = list;
                self.outcome = made_words(left_out);
            }
            Err(why) => self.outcome = Some(Words::new(format!("Its list could not be made: {why}"), Tone::Error)),
        }
        self.acted = Some(key.to_owned());
    }

    fn words() -> (&'static str, &'static str) {
        crate::home_card::tool_words(crate::home_card::CHEATS).unwrap_or_default()
    }

    fn game(&self, key: &str) -> Option<&Game> {
        self.found.as_ref()?.games.iter().find(|g| g.path == key)
    }

    /// The database's state in a line, as `cheat db status` says it.
    fn status(&self) -> Words {
        match &self.found {
            None if self.problem.is_some() => Words::new(format!("It could not be read: {}", self.problem.as_deref().unwrap_or_default()), Tone::Error),
            None => Words::new("Reading", Tone::Muted),
            Some(f) if !f.exists => Words::new(format!("No cheat database at {}", f.directory), Tone::Attention),
            Some(f) => Words::new(format!("{} cheat file(s) in {}", f.files, f.directory), Tone::Muted),
        }
    }
}

impl Source for Cheats {
    fn title(&self) -> &str {
        Cheats::words().0
    }

    fn section_word(&self) -> &str {
        "Console"
    }

    fn columns(&self) -> Vec<Column> {
        vec![
            Column { title: "Game", fill: 1.0, least: 190.0, trailing: false, gives_way: false },
            Column { title: "Cheats", fill: 0.0, least: 0.0, trailing: true, gives_way: false },
        ]
    }

    fn sections(&self) -> Vec<(String, String)> {
        let mut all = vec![("all".to_owned(), "All".to_owned())];
        all.extend(self.found.iter().flat_map(|f| f.consoles.iter().cloned()));
        all
    }

    fn items(&self) -> Vec<Item> {
        let Some(found) = &self.found else { return Vec::new() };
        found
            .games
            .iter()
            .map(|g| {
                let state = if g.list.is_empty() { Words::new("No list yet", Tone::Muted) } else { Words::text(count_words(&g.list)) };
                Item { key: g.path.clone(), cells: vec![Words::text(&g.name), state], sections: vec![g.console.clone()], search: g.name.clone(), ..Item::default() }
            })
            .collect()
    }

    /// Whether the database is there, how many files it holds and the date of its newest.
    fn facts(&self) -> Vec<Words> {
        let Some(found) = &self.found else { return Vec::new() };
        if !found.exists {
            return vec![Words::new("no database", Tone::Attention)];
        }
        let mut facts = vec![Words::new(format!("{} files", found.files), Tone::Muted)];
        if let Some(at) = found.newest {
            facts.push(Words::new(format!("newest file {}", super::cores::words::day(&crate::words::utc(at)[..10])), Tone::Muted));
        }
        facts
    }

    /// A game's file in the database and its own list; with none, what the tool does, the database's state and its
    /// attribution.
    fn pane(&self, key: Option<&str>) -> Pane {
        let mut sentences = vec![Words::text(Cheats::words().1)];
        let Some(game) = key.and_then(|k| self.game(k)) else {
            sentences.push(self.status());
            if let Some(f) = self.found.as_ref().filter(|f| f.exists) {
                sentences.extend(f.attribution.lines().map(|l| Words::new(l, Tone::Muted)));
            }
            return Pane { title: self.title().to_owned(), caption: String::new(), sentences };
        };
        sentences.push(Words::new(format!("{}: {}", game.file.0, game.file.1), Tone::Muted));
        if !game.list.is_empty() {
            sentences.push(Words::text(format!("Cheats: {}", count_words(&game.list))));
            sentences.push(Words::new(format!("X lists all {} cheats.", game.list.len()), Tone::Muted));
        }
        Pane { title: game.name.clone(), caption: String::new(), sentences }
    }

    /// The download's progress while it goes, then how it ended, else the database's state.
    fn bar(&self) -> Bar {
        if self.pruning.is_some() {
            return Bar { line: Words::text("Pruning unsupported cheat systems\u{2026}"), progress: None, ..Bar::default() };
        }
        if self.prune_planning.is_some() {
            return Bar { line: Words::text("Scanning cheat database\u{2026}"), progress: None, ..Bar::default() };
        }
        if let Some((download, _)) = &self.download {
            let (_, received, total) = download.progress();
            let line = match total {
                Some(total) => format!("Downloading: {} of {}", size(received), size(total)),
                None => format!("Downloading: {}", size(received)),
            };
            let share = total.filter(|t| *t > 0).map_or(0.0, |t| received as f64 / t as f64);
            return Bar { line: Words::text(line), progress: Some(share), ..Bar::default() };
        }
        Bar { line: self.outcome.clone().unwrap_or_else(|| self.status()), ..Bar::default() }
    }

    /// A on a game with no list of its own makes it from the database's file.
    fn action(&self, key: &str) -> Option<Action> {
        self.game(key).filter(|g| g.list.is_empty()).map(|_| Action::new(MAKE, "Make its list"))
    }

    /// Get the database with none, Update it with one; Stop the download while it goes.
    fn list_rows(&self) -> Vec<CardRow> {
        match (&self.download, &self.found) {
            (Some(_), _) => vec![CardRow::new(STOP, "Stop the download")],
            (None, Some(f)) if self.reading.is_none() => vec![CardRow::new(GET, if f.exists { "Update the database" } else { "Get the database" })],
            _ => Vec::new(),
        }
    }

    fn plans(&self) -> bool {
        false
    }

    /// The game's own cheats, each by its list's name and whether it is on.
    fn page(&self, key: &str, _marked: Option<&Mark>) -> Vec<CardRow> {
        let Some(game) = self.game(key) else { return Vec::new() };
        game.list
            .iter()
            .enumerate()
            .map(|(at, c)| CardRow::new(&format!("cheat{at}"), &c.description).value(on_words(c.on)).pane(CardPane::said(&c.description, "")))
            .collect()
    }

    fn act(&mut self, action: &str, key: Option<&str>, _section: &str) -> super::Effect {
        if self.eclipse && matches!(action, super::cheats_eclipse::ACT_EDIT_ROW | super::cheats_eclipse::ACT_REMOVE_ROW) {
            let platform = self.source.platform.clone();
            return self.eclipse_state.eclipse_act(&platform, action, key, self.download.is_some()).0;
        }
        match (action, key) {
            (GET, _) => self.get(),
            (STOP, _) => self.stop(),
            (MAKE, Some(key)) if !self.running() => self.make(key),
            _ => {}
        }
        super::Effect::Done
    }

    fn answer(&mut self, asked: &str, yes: bool) {
        if self.eclipse {
            let platform = self.source.platform.clone();
            if self.eclipse_state.answer(asked, yes, &platform) {
                self.start_prune_apply();
            }
        }
    }

    /// The database and the library read anew off the GUI thread, as the screen opens.
    fn refresh(&mut self) {
        let (tx, rx) = channel();
        let source = self.source.clone();
        let want_eclipse = self.eclipse;
        let req = (want_eclipse && !self.eclipse_state.requested_game.is_empty()).then(|| self.eclipse_state.requested_game.clone());
        let target_key = want_eclipse.then(|| self.eclipse_state.requested_game.clone());
        let gen = self.read_gen.wrapping_add(1);
        self.read_gen = gen;
        self.read_seq.store(gen, Ordering::Release);
        let read_seq = self.read_seq.clone();
        let read_lock = self.read_lock.clone();
        let req_for_thread = req.clone();
        emusen_platform_client::diag::spawn_comm("emu-tool-io", "tool-cheats:refresh", emusen_platform_client::diag::ThreadRole::ToolWorker, move || {
            let _guard = read_lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if read_seq.load(Ordering::Acquire) != gen {
                return;
            }
            let res = read_for(&source, req_for_thread.as_deref()).and_then(|found| {
                let ec = if want_eclipse {
                    let mut read = super::cheats_eclipse::read_eclipse_for(&source, &found, req_for_thread.as_deref())?;
                    if req_for_thread.is_none() {
                        super::cheats_eclipse::ensure_initial_cht(&source, &mut read);
                    }
                    Some(read)
                } else {
                    None
                };
                Ok((found, ec))
            });
            drop(tx.send(res));
        });
        self.reading = Some((gen, target_key, rx));
    }

    fn poll(&mut self) -> bool {
        let plan_told = self.prune_planning.as_ref().map(|rx| rx.try_recv());
        if let Some(res @ (Ok(_) | Err(TryRecvError::Disconnected))) = plan_told {
            self.prune_planning = None;
            match res.unwrap_or_else(|_| Err("Prune scan worker ended unexpectedly.".to_owned())) {
                Ok(plan) => {
                    if plan["can_apply"].as_bool() == Some(true) {
                        let removing = plan["removing"].as_array().map_or(&[][..], Vec::as_slice);
                        let sys_count = removing.len();
                        let file_count: u64 = removing.iter().filter_map(|r| r["files"].as_u64()).sum();
                        let byte_count: u64 = removing.iter().filter_map(|r| r["bytes"].as_u64()).sum();
                        let keep_count = plan["keeping"].as_array().map_or(0, Vec::len);
                        self.pending_prune_bytes = byte_count;
                        let msg = format!(
                            "Remove {sys_count} system folder(s) ({file_count} .cht files, {}) that no installed core supports? {keep_count} supported system(s) will be kept.",
                            size(byte_count)
                        );
                        let q = super::cheats_eclipse::two_choice_question("Prune Unsupported Cheat Systems?", &[&msg], "Cancel", "Prune Database");
                        self.pending_question = Some((q, super::cheats_eclipse::ASK_PRUNE_DB.to_owned()));
                    } else {
                        let reason = plan["reason"].as_str().unwrap_or("all systems supported.");
                        self.eclipse_state.status_note = format!("Nothing to prune: {reason}");
                    }
                }
                Err(why) => self.eclipse_state.status_note = format!("Could not check database prune: {why}"),
            }
            return true;
        }
        let prune_told = self.pruning.as_ref().map(|rx| rx.try_recv());
        if let Some(res @ (Ok(_) | Err(TryRecvError::Disconnected))) = prune_told {
            self.pruning = None;
            self.eclipse_state.pruning = false;
            match res.unwrap_or_else(|_| Err("Prune worker ended unexpectedly.".to_owned())) {
                Ok((summary, found, ec)) => {
                    let target_key = self.eclipse.then(|| self.eclipse_state.requested_game.clone());
                    if let Some(eclipse_read) = ec {
                        self.eclipse_state.take_read(eclipse_read, target_key);
                        self.eclipse_state.ensure_current_cht(&self.source);
                    }
                    self.found = Some(found);
                    self.problem = None;
                    let mut note = format!("Pruned {} unsupported system(s) ({} freed).", summary.pruned, size(summary.bytes));
                    if !summary.failed.is_empty() {
                        note.push_str(&format!(" {} failed.", summary.failed.len()));
                    }
                    self.eclipse_state.status_note = note.clone();
                    self.outcome = Some(Words::new(note, Tone::Success));
                }
                Err(why) => {
                    let note = format!("Prune failed: {why}");
                    self.eclipse_state.status_note = note.clone();
                    self.outcome = Some(Words::new(note, Tone::Error));
                }
            }
            return true;
        }
        let told = self.download.as_ref().map(|(_, told)| told.try_recv());
        if let Some(ended @ (Ok(_) | Err(TryRecvError::Disconnected))) = told {
            self.download = None;
            self.eclipse_state.set_downloading(false);
            let words = ended.unwrap_or_else(|_| Words::new("The download's thread ended without a word", Tone::Error));
            if self.eclipse {
                self.eclipse_state.status_note = words.words.clone();
            }
            self.outcome = Some(words);
            self.refresh();
            return true;
        }
        if self.download.is_some() || self.prune_planning.is_some() || self.pruning.is_some() {
            return true;
        }
        let Some((gen, target_key, read)) = self.reading.as_ref().and_then(|(gen, target, r)| r.try_recv().ok().map(|res| (*gen, target.clone(), res))) else { return false };
        self.reading = None;
        if gen != self.read_gen || (self.eclipse && target_key.as_deref().is_some_and(|t| t != self.eclipse_state.requested_game)) {
            self.refresh();
            return true;
        }
        match read {
            Ok((found, ec)) => {
                if let Some(eclipse_read) = ec {
                    self.eclipse_state.take_read(eclipse_read, target_key);
                    self.eclipse_state.ensure_current_cht(&self.source);
                } else if self.eclipse {
                    let req = (!self.eclipse_state.requested_game.is_empty()).then(|| self.eclipse_state.requested_game.clone());
                    if let Ok(mut eclipse_read) = super::cheats_eclipse::read_eclipse_for(&self.source, &found, req.as_deref()) {
                        if req.is_none() {
                            super::cheats_eclipse::ensure_initial_cht(&self.source, &mut eclipse_read);
                        }
                        self.eclipse_state.take_read(eclipse_read, req);
                        self.eclipse_state.ensure_current_cht(&self.source);
                    }
                }
                self.found = Some(found);
                self.problem = None;
            }
            Err(why) => self.problem = Some(why),
        }
        true
    }

    /// While the read, download, or prune goes, so the screen's timer polls for it.
    fn running(&self) -> bool {
        self.reading.is_some() || self.download.is_some() || self.prune_planning.is_some() || self.pruning.is_some()
    }

    fn take_pending_question(&mut self) -> Option<(Question, String)> {
        self.pending_question.take()
    }

    fn acted_on(&mut self) -> Option<String> {
        self.acted.take()
    }

    fn set_eclipse(&mut self, eclipse: bool) {
        self.eclipse = eclipse;
        if !eclipse {
            return;
        }
        if self.eclipse_state.read.is_none() {
            if let Some(found) = &self.found {
                let req = (!self.eclipse_state.requested_game.is_empty()).then(|| self.eclipse_state.requested_game.clone());
                if req.as_deref().is_some_and(|t| !found.games.iter().any(|g| g.path == t)) {
                    if self.reading.is_none() {
                        self.refresh();
                    }
                    return;
                }
                if let Ok(mut eclipse_read) = super::cheats_eclipse::read_eclipse_for(&self.source, found, req.as_deref()) {
                    if req.is_none() {
                        super::cheats_eclipse::ensure_initial_cht(&self.source, &mut eclipse_read);
                    }
                    self.eclipse_state.take_read(eclipse_read, req);
                    self.eclipse_state.ensure_current_cht(&self.source);
                }
            }
        } else if self.eclipse_state.needs_refresh() && self.reading.is_none() {
            self.refresh();
        }
    }

    fn eclipse_screen_code(&self) -> i32 {
        8
    }

    fn eclipse_view(&self) -> Option<Value> {
        self.eclipse.then(|| self.eclipse_state.projection(self.download.is_some()))
    }

    fn eclipse_choose_filter(&mut self, key: &str) {
        self.eclipse_state.choose_filter(key);
    }

    fn eclipse_focus_core(&mut self, key: &str) {
        self.eclipse_state.focus_cheat_key(key);
    }

    fn eclipse_focus_zone_code(&mut self, code: i32) {
        self.eclipse_state.zone = super::cheats_eclipse::Zone::from_code_pub(code);
    }

    fn eclipse_act(&mut self, action: &str, key: Option<&str>) -> super::Effect {
        let platform = self.source.platform.clone();
        let (eff, followup) = self.eclipse_state.eclipse_act(&platform, action, key, self.download.is_some());
        self.eclipse_state.ensure_current_cht(&self.source);
        self.eclipse_state.ensure_browse_preview(&self.source);
        match followup {
            super::cheats_eclipse::ActFollowup::None => {}
            super::cheats_eclipse::ActFollowup::ToggleDownload => {
                if self.download.is_some() {
                    self.stop();
                } else {
                    self.get();
                }
            }
            super::cheats_eclipse::ActFollowup::PrunePreview => self.start_prune_preview(),
        }
        eff
    }

    fn eclipse_action_key(&mut self, key: &str) -> super::Effect {
        self.eclipse_act(key, None)
    }

    fn eclipse_act_code(&mut self, code: i32, key: Option<&str>) -> super::Effect {
        let action = match code {
            0 => super::cheats_eclipse::ACT_TOGGLE,
            1 => super::cheats_eclipse::ACT_MASTER,
            2 => super::cheats_eclipse::ACT_MORE,
            3 => super::cheats_eclipse::ACT_BROWSE,
            4 => super::cheats_eclipse::ACT_ADD,
            5 => super::cheats_eclipse::ACT_UPDATE_DB,
            6 => "chooseFilter",
            7 => "focusField",
            8 => "saveEditor",
            9 => "cancelEditor",
            10 => "closeOverlay",
            11 => "stopTyping",
            12 => "focusField0",
            13 => "focusField1",
            14 => "browseSystem",
            15 => "browseMatchedOnly",
            16 => "browseSearch",
            17 => "browseSelectFile",
            18 => "browseToggleCheck",
            19 => "browseImportSelected",
            20 => "browseImportAll",
            21 => "browseTargetGame",
            22 => "browseSelectAll",
            23 => "browseModeMatched",
            24 => "browseModeAll",
            25 => "browseNextTarget",
            26 => "browseStartTyping",
            27 => super::cheats_eclipse::ACT_LIVE_SEARCH,
            28 => super::cheats_eclipse::ACT_APPLY,
            29 => super::cheats_eclipse::ACT_PRUNE_PREVIEW,
            30 => super::cheats_eclipse::ACT_DISABLE_ALL,
            31 => super::cheats_eclipse::ACT_SELECT_SYSTEM,
            32 => super::cheats_eclipse::ACT_SELECT_GAME,
            33 => super::cheats_eclipse::ACT_LOAD_CHT,
            34 => super::cheats_eclipse::ACT_DUPLICATE,
            35 => super::cheats_eclipse::ACT_REMOVE_ROW,
            36 => super::cheats_eclipse::ACT_EDIT_ROW,
            37 => super::cheats_eclipse::ACT_SAVE_CHT,
            38 => super::cheats_eclipse::ACT_ACK_LEAVE,
            _ => return super::Effect::Done,
        };
        self.eclipse_act(action, key)
    }

    fn eclipse_file_dialog(&self, host_action: &str) -> Option<FileDialogSpec> {
        self.eclipse_state.file_dialog_spec(host_action)
    }

    fn eclipse_file_chosen(&mut self, host_action: &str, path: Option<&str>) {
        let platform = self.source.platform.clone();
        self.eclipse_state.file_chosen(&platform, host_action, path);
    }

    fn eclipse_navigate(&mut self, dir: &str) -> super::Effect {
        self.eclipse_state.set_downloading(self.download.is_some());
        self.eclipse_state.navigate(dir)
    }

    fn eclipse_nav(&mut self, code: i32) -> super::Effect {
        self.eclipse_state.set_downloading(self.download.is_some());
        let eff = match code {
            0 => self.eclipse_state.navigate("up"),
            1 => self.eclipse_state.navigate("down"),
            2 => self.eclipse_state.navigate("left"),
            3 => self.eclipse_state.navigate("right"),
            4 => self.eclipse_act("activate", None),
            5 => self.eclipse_act("prevFilter", None),
            6 => self.eclipse_act("nextFilter", None),
            7 => self.eclipse_act("prevGame", None),
            8 => self.eclipse_act("nextGame", None),
            _ => super::Effect::Done,
        };
        self.eclipse_state.ensure_current_cht(&self.source);
        self.eclipse_state.ensure_browse_preview(&self.source);
        eff
    }

    fn eclipse_set_cheats_target(&mut self, game: &str, session_game: &str, master_on: bool) {
        self.eclipse_state.set_target(game, session_game, master_on);
        let in_flight_mismatch = self.reading.as_ref().is_some_and(|(_, target, _)| target.as_deref().is_some_and(|t| t != self.eclipse_state.requested_game));
        if in_flight_mismatch || (self.eclipse_state.needs_refresh() && self.reading.is_none()) {
            self.refresh();
        } else {
            self.eclipse_state.ensure_current_cht(&self.source);
        }
    }

    fn eclipse_set_field(&mut self, field: i32, text: &str) {
        self.eclipse_state.set_field(field, text);
    }

    fn take_cheats_changed(&mut self) -> Option<String> {
        self.eclipse_state.cheats_dirty_for.take()
    }

    fn take_master_changed(&mut self) -> Option<bool> {
        self.eclipse_state.master_dirty.take()
    }
}

#[cfg(test)]
pub(super) fn seed_alpha_beta_world(
    world: &emusen_client_fixture::World,
) -> (Arc<emusen_platform_client::Platform>, std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let alpha = world.dir("Roms/snes").join("Alpha Quest.sfc");
    let beta = world.dir("Roms/snes").join("Beta Voyage.sfc");
    std::fs::write(&alpha, vec![0u8; 4096]).unwrap();
    std::fs::write(&beta, vec![0u8; 4096]).unwrap();
    let platform = emusen_platform_client::Platform::load(emusen_client_fixture::library()).unwrap();
    let mut settings = platform.model_new(emusen_platform_client::galaxia::consts::MODEL_APP_SETTINGS).unwrap();
    settings["RomDirectory"] = serde_json::json!(world.dir("Roms").to_str().unwrap());
    settings["OpenEmuFallback"] = serde_json::json!(false);
    platform.model_save(emusen_platform_client::galaxia::consts::MODEL_APP_SETTINGS, None, "appsettings.json", &settings).unwrap();
    let source = crate::clients::source_for(emusen_client_fixture::library().to_str().unwrap(), "").unwrap();
    let db_dir = std::path::PathBuf::from(read(&source).unwrap().directory).join(emusen_client_fixture::cheats::SNES);
    std::fs::create_dir_all(&db_dir).unwrap();
    let target_cht = db_dir.join("Alpha Quest.cht");
    std::fs::write(&target_cht, emusen_client_fixture::cheats::CHT).unwrap();
    std::fs::write(db_dir.join("Beta Voyage.cht"), emusen_client_fixture::cheats::CHT).unwrap();
    (platform, alpha, beta, target_cht)
}

#[cfg(test)]
mod tests {
    use super::*;
    use emusen_client_fixture::{library, World};

    fn wait_poll(cheats: &mut Cheats) {
        for _ in 0..300 {
            if !cheats.running() {
                return;
            }
            cheats.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("timed out waiting for cheats poll");
    }

    #[test]
    fn target_switch_discards_stale_read_and_overview_resets_single_game_filter() {
        let world = World::new("models-cheats-target-switch");
        let (_platform, alpha, beta, _target_cht) = seed_alpha_beta_world(&world);
        let source = Arc::new(crate::clients::source_for(library().to_str().unwrap(), "").unwrap());

        let alpha_s = alpha.to_string_lossy().into_owned();
        let beta_s = beta.to_string_lossy().into_owned();

        let mut cheats = Cheats::new(source, None);
        cheats.set_eclipse(true);
        cheats.eclipse_set_cheats_target(&alpha_s, &alpha_s, true);
        cheats.refresh();
        let gen1 = cheats.read_gen;
        cheats.eclipse_set_cheats_target(&beta_s, &beta_s, true);
        assert!(cheats.read_gen > gen1, "in-flight target mismatch must bump read_gen and restart read");
        wait_poll(&mut cheats);
        let single_games = &cheats
            .eclipse_state
            .read
            .as_ref()
            .unwrap_or_else(|| panic!("no eclipse read: problem={:?}", cheats.problem))
            .games;
        assert_eq!(single_games.len(), 1);
        assert_eq!(single_games[0].path, beta_s);
        assert!(!cheats.eclipse_state.needs_refresh());

        let (stale_tx, stale_rx) = channel();
        let mut stale_read = cheats.eclipse_state.read.as_ref().unwrap().clone();
        stale_read.games[0].path = alpha_s.clone();
        stale_tx.send(Ok((Found::default(), Some(stale_read)))).unwrap();
        cheats.eclipse_state.set_target("", "", true);
        assert!(cheats.eclipse_state.needs_refresh(), "switching from single game to overview must require refresh");
        let stale_gen = cheats.read_gen.wrapping_add(10);
        cheats.reading = Some((stale_gen, Some(alpha_s), stale_rx));
        assert!(cheats.poll(), "stale target/generation response must trigger fresh overview read");
        assert!(cheats.running());
        assert_eq!(cheats.eclipse_state.read.as_ref().unwrap().games[0].path, beta_s, "stale response must be discarded");
        wait_poll(&mut cheats);

        let overview_read = cheats.eclipse_state.read.as_ref().unwrap();
        assert_eq!(overview_read.games.len(), 2);
        assert_eq!(cheats.eclipse_state.read_target, None);
        assert!(!cheats.eclipse_state.needs_refresh());
    }
}
