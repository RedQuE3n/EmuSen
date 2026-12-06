use super::items::{content_change, items, list, ContentChange};
use super::qobject;
use crate::clients::ClientSource;
use crate::game_model::cover_url;
use crate::game_page::{Content, GamePageSource, Outcome, Read};
use crate::help_model::shown_screen;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QModelIndex, QString};
use emusen_platform_client::library::GameFile;
use std::sync::Arc;

/// What a Yes to the page's question does: a change saved, or the game started from a state.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Pending {
    Change(crate::game_page::Change),
    Play(String),
    /// The page's scrape stopped.
    Stop,
}

impl qobject::GamePageModel {
    pub fn refresh(mut self: Pin<&mut Self>) {
        let (library, game) = (self.platform_library.to_string(), self.game.to_string());
        let file: GameFile = serde_json::from_str(&game).unwrap_or_default();
        if library.is_empty() || file.path.is_empty() {
            return;
        }
        self.as_mut().rust_mut().file = file.clone();
        let asked = self.asked.wrapping_add(1);
        self.as_mut().rust_mut().asked = asked;
        // Cleared at the start of each attempt, so the same failure twice is said twice (EmuSen_Qt.md §7.9).
        self.as_mut().said(String::new());
        let source = self.source.clone();
        let cores = self.cores.to_string();
        let thread = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-page-work", "game-page:refresh", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let source = match source {
                Some(s) => Ok(s),
                None => crate::clients::source_for(&library, &cores).map(Arc::new),
            };
            let read = source.as_ref().map_err(Clone::clone).and_then(|s| s.read(&file));
            let _ = thread.queue(move |mut model| {
                if let Ok(s) = source {
                    model.as_mut().rust_mut().source = Some(s);
                }
                if model.asked != asked {
                    return;
                }
                match read {
                    Ok(read) => {
                        model.as_mut().said(String::new());
                        model.as_mut().apply(read);
                    }
                    Err(words) => model.as_mut().said(format!("The game's page could not be read: {words}")),
                }
            });
        });
    }

    pub(super) fn apply(self: Pin<&mut Self>, read: Read) {
        self.telling(|mut model| {
            let chosen = std::mem::take(&mut model.as_mut().rust_mut().cover_chosen);
            let fresh = model.page.read.title.is_empty() || (model.page.read.cover != read.cover && !chosen) || !model.ready;
            let now = crate::words::now();
            let eclipse = model.eclipse;
            model.as_mut().rust_mut().page.now = now;
            model.as_mut().rust_mut().page.eclipse = eclipse;
            model.as_mut().rust_mut().page.reread(read);
            let r = model.page.read.clone();
            macro_rules! put {
                ($field:ident, $changed:ident, $value:expr) => {{
                    let value = $value;
                    if model.$field != value {
                        model.as_mut().rust_mut().$field = value;
                        model.as_mut().$changed();
                    }
                }};
            }
            put!(title, title_changed, QString::from(r.title.as_str()));
            put!(cover_name, cover_name_changed, QString::from(format!("{}, cover", r.title).as_str()));
            put!(cover, cover_changed, QString::from(cover_url(&r.cover).as_str()));
            put!(hero, hero_changed, QString::from(cover_url(&r.hero).as_str()));
            put!(clip, clip_changed, QString::from(cover_url(&r.clip).as_str()));
            put!(clip_volume, clip_volume_changed, r.clip_volume);
            put!(cover_aspect, cover_aspect_changed, r.cover_aspect);
            model.as_mut().shown(fresh);
            if !model.ready {
                model.as_mut().rust_mut().ready = true;
                model.ready_changed();
            }
        });
    }

    /// Runs `tell` while deferring help recomputation until the outermost call finishes (EmuSen_Qt.md §7.8.1).
    pub(super) fn telling(mut self: Pin<&mut Self>, tell: impl FnOnce(Pin<&mut Self>)) {
        self.as_mut().rust_mut().telling += 1;
        tell(self.as_mut());
        self.as_mut().rust_mut().telling -= 1;
        if self.telling == 0 {
            self.helped();
        }
    }

    /// Refreshes displayed facts, actions, content (reset on section turn, else in place), and cover art state.
    pub(super) fn shown(self: Pin<&mut Self>, turned: bool) {
        self.telling(|mut model| {
            // Hide the theme's page before resetting its lists when a program deeper page or question takes over.
            if model.theme_draws && !model.page.drawn_by_all(model.theme_sections, model.theme_subpages, model.asking || model.typing, model.viewing) {
                model.as_mut().rust_mut().theme_draws = false;
                model.as_mut().theme_draws_changed();
            }
            let facts = QString::from(model.page.facts().as_str());
            if model.facts != facts {
                model.as_mut().rust_mut().facts = facts;
                model.as_mut().facts_changed();
            }
            let actions: Vec<serde_json::Value> = model
                .page
                .actions()
                .iter()
                .map(|a| serde_json::json!({ "label": a.label, "value": a.value, "button": a.button, "filled": a.filled, "stepped": a.stepped, "stepLeft": a.step_left, "stepRight": a.step_right }))
                .collect();
            let actions = QString::from(serde_json::Value::from(actions).to_string().as_str());
            if model.actions != actions {
                model.as_mut().rust_mut().actions = actions;
                model.as_mut().actions_changed();
            }
            let content = model.page.content();
            let (shows, words, picture) = match &content {
                Content::Text { words, picture } => (0, words.clone(), cover_url(picture)),
                Content::Tiles(_) => (1, String::new(), String::new()),
                Content::Rows(_) => (2, String::new(), String::new()),
            };
            let items = items(&content);
            match content_change(&model.items, &items, turned) {
                ContentChange::Reset => {
                    model.as_mut().begin_reset_model();
                    model.as_mut().rust_mut().items = items;
                    model.as_mut().end_reset_model();
                }
                // The same items with new words or marks: in place, so each delegate and the list's focus stay (EmuSen_Qt.md §7.8.1).
                ContentChange::InPlace(runs) => {
                    model.as_mut().rust_mut().items = items;
                    let root = QModelIndex::default();
                    for (first, last) in runs {
                        let (first, last) = (model.index(first as i32, 0, &root), model.index(last as i32, 0, &root));
                        model.as_mut().data_changed(&first, &last, &cxx_qt_lib::QVector::<i32>::default());
                    }
                }
                ContentChange::None => {}
            }
            if model.shows != shows {
                model.as_mut().rust_mut().shows = shows;
                model.as_mut().shows_changed();
            }
            let (words, picture) = (QString::from(words.as_str()), QString::from(picture.as_str()));
            if model.words != words {
                model.as_mut().rust_mut().words = words;
                model.as_mut().words_changed();
            }
            if model.picture != picture {
                model.as_mut().rust_mut().picture = picture;
                model.as_mut().picture_changed();
            }
            let trail = QString::from(model.page.cover_trail().as_str());
            if model.cover_trail != trail {
                model.as_mut().rust_mut().cover_trail = trail;
                model.as_mut().cover_trail_changed();
            }
            if model.cover_art != model.page.covering {
                let covering = model.page.covering;
                model.as_mut().rust_mut().cover_art = covering;
                model.as_mut().cover_art_changed();
            }
        });
    }

    pub(super) fn helped(mut self: Pin<&mut Self>) {
        let (action, content) = self.focus;
        let help = shown_screen(self.page.help(action, content));
        if self.help != help {
            self.as_mut().rust_mut().help = help;
            self.as_mut().help_changed();
        }
        let draws = self.page.drawn_by_all(self.theme_sections, self.theme_subpages, self.asking || self.typing, self.viewing);
        if self.theme_draws != draws {
            self.as_mut().rust_mut().theme_draws = draws;
            self.theme_draws_changed();
        }
    }

    pub(super) fn said(self: Pin<&mut Self>, words: String) {
        let words = QString::from(words.as_str());
        if self.problem != words {
            self.telling(|mut model| {
                model.as_mut().rust_mut().problem = words;
                model.problem_changed();
            });
        }
    }

    pub(super) fn outcome(self: Pin<&mut Self>, outcome: Outcome) {
        self.telling(|mut model| {
            match outcome {
                Outcome::Nothing => {}
                Outcome::Changed(change) => {
                    let saved = model.source.as_ref().map_or(Ok(()), |s| s.change(&model.file, &change));
                    let ok = saved.is_ok();
                    let hid = ok && change == crate::game_page::Change::Hide;
                    model.as_mut().said(saved.err().map(|why| crate::game_page::change_failed(&change, &why)).unwrap_or_default());
                    if hid {
                        model.hidden();
                        return;
                    }
                    // An edited name, a cover chosen, or cleared scraped data is read again by the library's views.
                    if ok && matches!(change, crate::game_page::Change::Edit(..) | crate::game_page::Change::Cover(_) | crate::game_page::Change::ClearScraped) {
                        model.as_mut().edited();
                    }
                    if ok {
                        model.as_mut().rust_mut().page.changed(&change);
                        if matches!(change, crate::game_page::Change::DeleteMedia(_)) {
                            let next = model.viewer.as_ref().and_then(|v| {
                                let non_manual = model.page.read.media.iter().filter(|m| m.kind != crate::game_page::MediaKind::Manual).count();
                                if non_manual == 0 {
                                    return None;
                                }
                                let at = v.index.min(non_manual - 1);
                                let media_idx = model
                                    .page
                                    .read
                                    .media
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, m)| m.kind != crate::game_page::MediaKind::Manual)
                                    .nth(at)
                                    .map(|(i, _)| i)?;
                                model.page.viewer(media_idx)
                            });
                            model.as_mut().rust_mut().viewer = next;
                            model.as_mut().viewed();
                        }
                        model.as_mut().shown(false);
                        model.as_mut().focus_moved();
                    }
                    // The viewer's Set as cover leaves the picture now the cover.
                    if ok && matches!(change, crate::game_page::Change::Cover(_)) {
                        model.as_mut().rust_mut().cover_chosen = true;
                        model.as_mut().viewed();
                    }
                    model.refresh();
                }
                Outcome::Ask(question, change) => model.ask(question, Pending::Change(change)),
                Outcome::Play(Some(state)) => model.play_from(state),
                Outcome::Play(None) => {
                    let path = QString::from(model.file.path.as_str());
                    model.played(path, QString::default());
                }
                Outcome::Edit => {
                    model.as_mut().rust_mut().page.editing = true;
                    model.as_mut().rust_mut().focus = (None, 0);
                    model.as_mut().shown(true);
                }
                Outcome::Cheats => {
                    model.as_mut().rust_mut().page.cheating = true;
                    model.as_mut().rust_mut().focus = (None, 0);
                    model.as_mut().shown(true);
                }
                Outcome::Crop => {
                    model.as_mut().rust_mut().page.cropping = true;
                    model.as_mut().rust_mut().focus = (None, 0);
                    model.as_mut().shown(true);
                }
                Outcome::Package => {
                    model.as_mut().rust_mut().page.packaging = true;
                    let start = usize::from(model.theme_subpages & crate::game_page::Subpage::Package.flag() != 0 && model.page.read.package_job.is_some());
                    model.as_mut().rust_mut().focus = (None, start);
                    model.as_mut().shown(true);
                }
                Outcome::Said(words) => model.as_mut().said(words),
                Outcome::CoverArt => {
                    model.as_mut().rust_mut().page.covering = true;
                    model.as_mut().rust_mut().focus = (None, 0);
                    model.as_mut().shown(true);
                }
                Outcome::Job(job) => model.package_job(job),
                Outcome::StopJob => {
                    if let Some(stop) = &model.job_stop {
                        stop.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                Outcome::View(index) => {
                    let viewer = model.page.viewer(index);
                    model.as_mut().rust_mut().viewer = viewer;
                    model.as_mut().viewed();
                }
                Outcome::Scrape => {
                    if model.theme_subpages & crate::game_page::Subpage::Scrape.flag() != 0 {
                        let query = model.page.read.title.clone();
                        model.as_mut().rust_mut().page.scraping_pick = true;
                        model.as_mut().rust_mut().page.scrape_query = query;
                        model.as_mut().rust_mut().page.scrape_status = crate::game_page::ScrapeStatus::Searching;
                        model.as_mut().rust_mut().focus = (None, 0);
                        model.as_mut().shown(true);
                        model.start_scrape_search();
                    } else {
                        model.scrape();
                    }
                }
                Outcome::Stop(question) => model.ask(question, Pending::Stop),
                Outcome::Type { field, title, start } => {
                    model.as_mut().rust_mut().typing_for = Some(field);
                    model.as_mut().rust_mut().typing_title = QString::from(title.as_str());
                    model.as_mut().rust_mut().typing_start = QString::from(start.as_str());
                    model.as_mut().typing_title_changed();
                    model.as_mut().typing_start_changed();
                    model.as_mut().rust_mut().typing = true;
                    model.as_mut().typing_changed();
                }
                Outcome::OpenFolder => {
                    let folder = std::path::Path::new(&model.file.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    model.open_folder(QString::from(folder.as_str()));
                }
                Outcome::OpenTool(tool) => model.passed(QString::from(tool)),
            }
        });
    }

    /// The question form opened on `question`, its Yes doing `pending`.
    pub(super) fn ask(self: Pin<&mut Self>, question: crate::question::Question, pending: Pending) {
        self.telling(|mut model| {
            let back = crate::question::back_index(&question);
            model.as_mut().rust_mut().pending = Some(pending);
            model.as_mut().rust_mut().question_title = QString::from(question.title.as_str());
            model.as_mut().rust_mut().question_sentences = list(question.sentences.into_iter());
            model.as_mut().rust_mut().question_choices = list(question.choices.into_iter());
            model.as_mut().rust_mut().question_back = back;
            model.as_mut().rust_mut().question_picture = QString::from(cover_url(&question.picture).as_str());
            model.as_mut().question_title_changed();
            model.as_mut().question_sentences_changed();
            model.as_mut().question_choices_changed();
            model.as_mut().question_back_changed();
            model.as_mut().question_picture_changed();
            model.as_mut().rust_mut().asking = true;
            model.asking_changed();
        });
    }

    /// Starts the game from a state, checking off the GUI thread whether it came from another copy.
    pub(super) fn play_from(self: Pin<&mut Self>, state: String) {
        let (source, file) = (self.source.clone(), self.file.clone());
        let thread = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-page-work", "game-page:play-from", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let other = source.map_or(Ok(None), |s| s.other_copy(&file, &state));
            let _ = thread.queue(move |model| {
                let name = std::path::Path::new(&file.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                model.telling(|model| match other {
                    Ok(Some(saved_from)) => model.ask(crate::game_page::other_copy_question(&saved_from, &name), Pending::Play(state)),
                    Ok(None) => model.played(QString::from(file.path.as_str()), QString::from(state.as_str())),
                    Err(words) => model.said(format!("The state could not be read: {words}")),
                });
            });
        });
    }

    /// Runs a ScreenScraper name search off the GUI thread and updates the Scrape This Game dialog.
    pub(super) fn start_scrape_search(mut self: Pin<&mut Self>) {
        let Some(source) = self.source.clone() else { return };
        let seq = self.scrape_search_seq.wrapping_add(1);
        self.as_mut().rust_mut().scrape_search_seq = seq;
        self.as_mut().rust_mut().page.scrape_status = crate::game_page::ScrapeStatus::Searching;
        self.as_mut().rust_mut().focus = (None, 0);
        self.as_mut().shown(false);
        self.as_mut().focus_moved();
        let (path, esde, console, query, test) = (
            self.file.path.clone(),
            self.page.read.esde_system.clone(),
            self.page.read.console.clone(),
            self.page.scrape_query.clone(),
            self.scraper_test.to_string(),
        );
        let test: Option<serde_json::Value> = serde_json::from_str(&test).ok();
        let thread = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-page-work", "game-page:scrape-search", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let enabled = crate::library::LibrarySource::settings(source.as_ref())
                .ok()
                .and_then(|s| s.get("Scraping").and_then(serde_json::Value::as_bool))
                .unwrap_or(true);
            let status = match source.scrape_search(&path, &esde, &query, enabled, test.as_ref()) {
                Ok(resp) => crate::game_page::parse_scrape_matches(&resp, &|id| source.console_by_screenscraper(id), &console),
                Err(why) => crate::game_page::ScrapeStatus::Failed(why),
            };
            let _ = thread.queue(move |mut model| {
                if model.scrape_search_seq != seq || !model.page.scraping_pick {
                    return;
                }
                model.as_mut().rust_mut().page.scrape_status = status;
                model.as_mut().rust_mut().focus = (None, 0);
                model.as_mut().shown(false);
                model.as_mut().focus_moved();
            });
        });
    }

    /// Starts a single-game scrape from the Scrape This Game picker, keeping open-store `picks` intact.
    pub(super) fn scrape_from_picker(mut self: Pin<&mut Self>, pick: Option<i64>) {
        let Some(source) = self.source.clone() else { return };
        let seq = self.scrape_search_seq.wrapping_add(1);
        self.as_mut().rust_mut().scrape_search_seq = seq;
        self.as_mut().rust_mut().page.scraping_pick = false;
        self.as_mut().rust_mut().focus = (None, 0);
        self.as_mut().shown(true);
        self.start_scrape_thread(source, pick, true);
    }

    /// Starts a single-game scrape thread and streams its progress back to the model.
    fn start_scrape_thread(mut self: Pin<&mut Self>, source: Arc<ClientSource>, pick: Option<i64>, end_on_err: bool) {
        let (file, test) = (self.file.clone(), self.scraper_test.to_string());
        let test: Option<serde_json::Value> = serde_json::from_str(&test).ok();
        self.as_mut().ran(Some((true, "Starting".into())), "running");
        let thread = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-page-work", "game-page:scrape", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let started = match pick {
                Some(p) => crate::scrape_run::start_open(&source, std::slice::from_ref(&file), true, Some(p)),
                None => crate::scrape_run::start(&source, std::slice::from_ref(&file), true, test.as_ref()),
            };
            if let Err(why) = started {
                if end_on_err {
                    let _ = source.scrape_end();
                }
                let _ = thread.queue(move |mut model| {
                    model.as_mut().ran(Some((false, "It could not start".into())), "idle");
                    model.said(format!("The scrape could not start: {why}"));
                });
                return;
            }
            let path = file.path.clone();
            let followed = crate::scrape_run::follow(&source, |progress| {
                let (going, words) = crate::game_page::run_words(&progress, &path);
                let state = progress["state"].as_str().unwrap_or("idle").to_owned();
                let _ = thread.queue(move |model| model.ran(Some((going, words)), &state));
            });
            let _ = thread.queue(move |mut model| {
                if let Err(why) = followed {
                    model.as_mut().said(format!("The scrape could not be followed: {why}"));
                }
                model.refresh();
            });
        });
    }

    /// Starts a single-game scrape off the GUI thread and refreshes the page when it completes.
    fn scrape(self: Pin<&mut Self>) {
        let Some(source) = self.source.clone() else { return };
        self.start_scrape_thread(source, None, false);
    }

    /// Runs a package job off the GUI thread, streaming events to the job row and refreshing on finish.
    fn package_job(mut self: Pin<&mut Self>, job: crate::game_page::PackageJob) {
        let Some(source) = self.source.clone() else { return };
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.as_mut().rust_mut().job_stop = Some(stop.clone());
        self.as_mut().rust_mut().page.job = Some((job.key, true, crate::tools::jobs::Run::default()));
        self.as_mut().shown(false);
        let (key, file) = (job.key, self.file.path.clone());
        let thread = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-page-work", "game-page:package", emusen_platform_client::diag::ThreadRole::LibraryWorker, move || {
            let ended: Result<(), String> = (|| {
                let mut running = source.start_job(&job.request)?;
                let mut asked = false;
                loop {
                    if !asked && stop.load(std::sync::atomic::Ordering::Relaxed) {
                        asked = true;
                        running.stop()?;
                    }
                    let mut events = Vec::new();
                    let done = running.drain(&mut events)?;
                    if !events.is_empty() {
                        let _ = thread.queue(move |model| model.job_told(key, events));
                    }
                    if done {
                        return Ok(());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            })();
            let _ = thread.queue(move |mut model| {
                if model.file.path != file {
                    return;
                }
                if let Some((_, running, run)) = model.as_mut().rust_mut().page.job.as_mut() {
                    *running = false;
                    if let Err(why) = &ended {
                        run.outcome = Some(crate::tools::Words::new(why.clone(), crate::tools::Tone::Error));
                    }
                }
                let failed = model.page.job.as_ref().and_then(|(_, _, run)| run.outcome.clone()).filter(|o| o.tone == crate::tools::Tone::Error);
                if let Some(o) = failed {
                    model.as_mut().said(format!("The package's job failed: {}", o.words));
                }
                model.as_mut().shown(false);
                // A package made changes what the library's scan finds of the game.
                if key == crate::game_page::MAKE {
                    model.as_mut().edited();
                }
                model.refresh();
            });
        });
    }

    /// The package's job's events taken into its run.
    fn job_told(mut self: Pin<&mut Self>, key: &'static str, events: Vec<serde_json::Value>) {
        {
            let mut model = self.as_mut().rust_mut();
            let Some((k, _, run)) = model.page.job.as_mut() else { return };
            if *k != key {
                return;
            }
            for e in &events {
                run.take(e, &[]);
            }
        }
        self.shown(false);
    }

    /// The page's scrape told: the Scrape row's words and the service's state.
    fn ran(mut self: Pin<&mut Self>, run: Option<(bool, String)>, state: &str) {
        self.as_mut().rust_mut().page.run = run;
        let state = QString::from(state);
        if self.scrape_state != state {
            self.as_mut().rust_mut().scrape_state = state;
            self.as_mut().scrape_state_changed();
        }
        self.shown(false);
    }
}
