use super::av_display::{slot_picture_path, when_words};
use super::qobject;
use crate::display::Display;
use crate::pause;
use crate::picture::PictureFeed;
use crate::pictures;
use crate::resume::{self, Answer, Start};
use crate::session::{GameIo, Opening, Report, Session};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use emusen_crystal_client::{Api, Config, Runtime};
use emusen_platform_client::pace::DisplayClock;
use emusen_platform_client::{galaxia, Platform};
use std::sync::Arc;

/// Eclipse Resume Card timestamp with Today/Yesterday/date and clock, falling back to `when_words`.
pub(super) fn resume_when_words_at(saved_at: Option<&str>, now: i64) -> String {
    if let Some(at) = saved_at.and_then(crate::words::parse_utc) {
        return crate::game_page::state_when(
            crate::clock::local_day(at, 0),
            crate::clock::local_day(now, 0),
            crate::clock::local_day(now, 1),
            &crate::clock::short_time(at),
        );
    }
    when_words(saved_at)
}

fn resume_when_words(saved_at: Option<&str>) -> String {
    resume_when_words_at(saved_at, crate::words::now())
}

pub(super) fn strip_engine_suffix(name: &str) -> String {
    let trimmed = name.trim();
    trimmed
        .strip_suffix(" Engine")
        .or_else(|| trimmed.strip_suffix(" engine"))
        .unwrap_or(trimmed)
        .trim_end()
        .to_owned()
}

pub(super) fn resolve_resume_console(systems: &[emusen_crystal_client::shapes::SystemRow], console_id: &str) -> String {
    let id = console_id.trim();
    if id.is_empty() {
        return String::new();
    }
    systems
        .iter()
        .find(|s| s.id.eq_ignore_ascii_case(id))
        .map(crate::library::console_name)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| id.to_owned())
}

pub(super) fn resolve_resume_core(
    engine_id: &str,
    cores: &[emusen_crystal_client::shapes::CoreRow],
    engines: &[emusen_crystal_client::shapes::Engine],
) -> (String, i32) {
    let id = engine_id.trim();
    if id.is_empty() {
        return (String::new(), -2);
    }
    let shown = crate::clients::engine_shown(id, cores);
    let has_core_row = cores.iter().any(|c| c.engine.as_deref() == Some(id));
    let raw = if !has_core_row {
        engines
            .iter()
            .find(|e| e.id == id && !e.name.trim().is_empty())
            .map(|e| crate::library::without_port_mark(&e.name).to_owned())
            .unwrap_or(shown.name)
    } else {
        shown.name
    };
    let clean = strip_engine_suffix(&raw);
    let planet = crate::settings_shown::planet_of(&clean, shown.libretro, !clean.is_empty());
    (clean, planet)
}

pub(super) fn holding_for(opening_game: bool, has_from_state: bool, setting: resume::Setting) -> Option<resume::Setting> {
    (opening_game && !has_from_state && setting != resume::Setting::Never).then_some(setting)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum LeftOff {
    FromState(String),
    Hold(Start),
    BeginOnly,
}

pub(super) fn left_off_step(from_state: Option<String>, holding: Option<resume::Setting>, slot0_exists: impl FnOnce() -> bool) -> LeftOff {
    if let Some(state) = from_state {
        return LeftOff::FromState(state);
    }
    match holding {
        Some(setting) => LeftOff::Hold(resume::start(setting, slot0_exists())),
        None => LeftOff::BeginOnly,
    }
}

impl qobject::SessionModel {
    pub(super) fn set_problem(mut self: Pin<&mut Self>, value: QString) {
        if self.problem != value {
            self.as_mut().rust_mut().problem = value.clone();
            self.as_mut().problem_changed();
            if !value.is_empty() && self.session.is_some() {
                self.set_status(value.to_string());
            }
        }
    }

    /// The opening failed: said in Mistress's form, after what was being opened.
    fn failed(mut self: Pin<&mut Self>, words: String) {
        let folder = QString::from(self.opening_folder.as_str());
        self.as_mut().rust_mut().failed_folder = folder;
        self.as_mut().failed_folder_changed();
        let said = format!("{}: {words}", self.failing);
        self.as_mut().set_problem(QString::from(&said));
        // Named no longer, so choosing the same game again opens it afresh.
        if !self.game.is_empty() {
            self.as_mut().rust_mut().game = QString::default();
            self.as_mut().game_changed();
        }
        self.open_failed();
    }

    pub(super) fn set_running(mut self: Pin<&mut Self>, value: bool) {
        if self.running == value {
            return;
        }
        let ran = if value { None } else { self.as_mut().rust_mut().playing.take() };
        self.as_mut().rust_mut().running = value;
        self.as_mut().running_changed();
        if let Some((path, since)) = ran {
            self.played(path, since.elapsed().as_secs_f64());
        }
    }

    pub(super) fn begin_play(mut self: Pin<&mut Self>) {
        if self.playing.is_none() {
            let game = self.game.clone();
            if !game.is_empty() {
                self.as_mut().rust_mut().playing = Some((game.clone(), std::time::Instant::now()));
                self.started_playing(game);
            }
        }
    }

    pub(super) fn set_paused(mut self: Pin<&mut Self>, value: bool) {
        if self.paused != value {
            self.as_mut().rust_mut().paused = value;
            self.as_mut().paused_changed();
            if self.session.is_some() {
                let words = if value { pause::PAUSED.to_owned() } else { self.as_mut().title() };
                self.set_status(words);
            }
        }
    }

    /// The open game's name as the status line says it: its title, or the console started empty.
    pub(super) fn active_title(&self) -> String {
        if self.console.is_empty() { crate::library::title_of(&self.game.to_string()) } else { crate::session::console_session_name(&self.console.to_string()) }
    }

    /// The open game's name as the status line says it: its title, or the console started empty.
    fn title(self: Pin<&mut Self>) -> String {
        self.active_title()
    }

    pub(super) fn set_status(mut self: Pin<&mut Self>, words: String) {
        let words = QString::from(&words);
        if self.status != words {
            self.as_mut().rust_mut().status = words;
            self.status_changed();
        }
    }

    pub fn open(self: Pin<&mut Self>, path: &QString) {
        self.start(Opening::Game(path.to_string()));
    }

    pub(super) fn open_console(mut self: Pin<&mut Self>, console: &QString) {
        if !self.game.is_empty() {
            // No game is named, so the game open before is opened afresh when it is named again.
            self.as_mut().rust_mut().game = QString::default();
            self.as_mut().game_changed();
        }
        self.start(Opening::Console(console.to_string()));
    }

    fn start(mut self: Pin<&mut Self>, opening: Opening) {
        self.as_mut().close();
        if let Opening::Game(path) = &opening {
            let game = QString::from(path.as_str());
            if self.game != game {
                self.as_mut().rust_mut().game = game;
                self.as_mut().game_changed();
            }
        }
        // Cleared first, so the same failure twice is said twice.
        self.as_mut().set_problem(QString::default());
        if !self.failed_folder.is_empty() {
            self.as_mut().rust_mut().failed_folder = QString::default();
            self.as_mut().failed_folder_changed();
        }
        self.as_mut().rust_mut().opening_folder = match &opening {
            Opening::Game(path) => std::path::Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            Opening::Console(_) => String::new(),
        };
        self.as_mut().rust_mut().failing = crate::session::failing(&opening);
        let console = QString::from(match &opening {
            Opening::Console(console) => console.as_str(),
            Opening::Game(_) => "",
        });
        if self.console != console {
            self.as_mut().rust_mut().console = console;
            self.as_mut().console_changed();
        }
        // SAFETY: the window's host names a live feed, which outlives the window and every model in it.
        let Some((handoff, device)) = (unsafe { PictureFeed::at(self.feed) }) else {
            return self.as_mut().failed("No picture is named.".to_owned());
        };
        self.as_mut().rust_mut().handoff = Some(handoff.clone());
        self.as_mut().rust_mut().display_console = None;
        self.as_mut().rust_mut().display = Display::default();
        // Said once, as the runtime is made: a runtime lent no SQLite keeps no records of states (§7.9).
        let mut unkept = None;
        if self.runtime.is_none() {
            let library = self.platform_library.to_string();
            let config = match self.as_mut().runtime_config() {
                Ok(config) => config,
                Err(words) => return self.as_mut().failed(words),
            };
            match Api::load(&library).map_err(|e| e.to_string()).and_then(|api| crate::clients::runtime(&api, &config)) {
                Ok((runtime, note)) => {
                    self.as_mut().rust_mut().runtime = Some(runtime);
                    unkept = note;
                }
                Err(e) => return self.as_mut().failed(e.to_string()),
            }
        }
        let Some(runtime) = self.runtime.clone() else { return };
        // Cores changed since the last game are listed; a failed listing is said and the game opens (EmuSen_Qt.md §7.7, §7.9).
        let unlisted = runtime.rescan().err().map(|e| format!("The engines could not be listed again, so one approved or installed since the last game may not be used: {e}"));
        let pads = match self.as_mut().game_input() {
            Ok(pads) => pads,
            Err(words) => return self.as_mut().failed(words),
        };
        // The settings a game takes as it opens; unread, the last ones bound stand, and the failure is said.
        let unread = self.as_mut().read_play().err().map(|e| format!("The sound and display settings could not be read: {e}"));
        let (sound, unsounded) = match self.as_mut().game_sound() {
            Ok(sound) => (Some(sound), None),
            Err(words) => (None, Some(format!("The game plays without sound: {words}"))),
        };
        let sounding = sound.is_some();
        let queue = self.qt_thread();
        let report = move |report: Report| {
            let _ = queue.queue(move |model| model.reported(report));
        };
        let clock = match self.as_mut().platform() {
            Ok(platform) => DisplayClock::new(&platform),
            Err(words) => return self.as_mut().failed(words),
        };
        let engine = (!self.engine.is_empty()).then(|| self.engine.to_string());
        let device = std::ptr::NonNull::new(device.as_ptr().cast_mut());
        // A fresh launch bypasses auto-resume and Resume prompts; a state chosen does likewise.
        let force_fresh = std::mem::take(&mut self.as_mut().rust_mut().force_fresh);
        let from_state = if force_fresh {
            self.as_mut().rust_mut().start_state = QString::default();
            None
        } else {
            Some(std::mem::take(&mut self.as_mut().rust_mut().start_state).to_string()).filter(|s| !s.is_empty())
        };
        // A console started empty has no game to resume, so nothing is asked (Mistress's `StartConsole`).
        let from_state = from_state.filter(|_| matches!(opening, Opening::Game(_)));
        let setting = if matches!(opening, Opening::Game(_)) && !force_fresh { self.as_mut().resume_setting() } else { resume::Setting::Never };
        let holding = holding_for(matches!(opening, Opening::Game(_)), from_state.is_some(), setting);
        self.as_mut().rust_mut().holding = holding;
        let held = holding.is_some() || from_state.is_some();
        self.as_mut().rust_mut().from_state = from_state;
        let subject = match &opening {
            Opening::Game(path) => resume::subject(path),
            Opening::Console(_) => String::new(),
        };
        self.as_mut().set_resume_subject(QString::from(&subject));
        let sync = self.sync_to_display;
        let cheats = self.as_mut().platform().ok();
        let session = Session::start(runtime, opening, engine, device, handoff, GameIo { pads, sound, sync, cheats }, clock, held, report);
        self.as_mut().set_sounding(sounding);
        self.as_mut().rust_mut().session = Some(session);
        let title = self.as_mut().title();
        self.as_mut().set_status(title);
        let said: Vec<String> = [unkept, unlisted, unread, unsounded].into_iter().flatten().collect();
        self.as_mut().set_problem(QString::from(&said.join(" ")));
        self.as_mut().set_paused(false);
        self.as_mut().set_first_picture_ms(0.0);
    }

    /// The setting Resume from the player's settings, Galaxia's model; asking where they cannot be read.
    fn resume_setting(self: Pin<&mut Self>) -> resume::Setting {
        let settings = self.platform().ok().and_then(|p| p.model_load(galaxia::consts::MODEL_APP_SETTINGS, None, "appsettings.json").ok().flatten());
        resume::Setting::read(settings.as_ref().and_then(|s| s.get(resume::KEY)).and_then(|v| v.as_str()).unwrap_or_default())
    }

    /// Where the opened game was left off decides its start: from the beginning, there without asking, or the question.
    pub(super) fn left_off(mut self: Pin<&mut Self>, session: u32) {
        let from_state = self.as_mut().rust_mut().from_state.take();
        let holding = self.as_mut().rust_mut().holding;
        match left_off_step(from_state, holding, || {
            self.runtime.as_ref().and_then(|r| r.state_slots(session).ok()).is_some_and(|slots| slots.iter().any(|s| s.slot == 0 && s.exists))
        }) {
            LeftOff::FromState(state) => {
                if !self.paused {
                    self.as_mut().rust_mut().resume_waiting = true;
                }
                self.as_mut().begin_play();
                self.start_from(state);
            }
            LeftOff::Hold(Start::Fresh) => self.as_mut().let_go(false),
            LeftOff::Hold(Start::Load) => self.as_mut().let_go(true),
            LeftOff::Hold(Start::Ask) => {
                self.as_mut().read_resume_facts(session);
                self.as_mut().set_resume_asked(true);
            }
            LeftOff::BeginOnly => self.as_mut().begin_play(),
        }
    }

    /// The held game let go, from where it was left off or the beginning, and run unless the player paused it meanwhile.
    pub(super) fn let_go(mut self: Pin<&mut Self>, load: bool) {
        self.as_mut().rust_mut().holding = None;
        self.as_mut().clear_resume_facts();
        self.as_mut().set_resume_asked(false);
        self.as_mut().begin_play();
        if !self.paused {
            self.as_mut().rust_mut().resume_waiting = true;
        }
        if load {
            self.as_mut().job("resume-load", emusen_platform_client::diag::ThreadPhase::InStateLoad, |runtime, session| match runtime.resume_load(session) {
                Ok(_) => Ok(String::new()),
                Err(e) => Err(format!("Could not resume, started from the beginning: {e}")),
            });
        } else if std::mem::take(&mut self.as_mut().rust_mut().resume_waiting) {
            self.resume();
        }
    }

    /// Loads the open game from a saved state file via its matching slot (slot 0 for resume); a resume waits for it.
    fn start_from(self: Pin<&mut Self>, state: String) {
        self.job("state-load", emusen_platform_client::diag::ThreadPhase::InStateLoad, move |runtime, session| {
            let slots = runtime.state_slots(session).map_err(|e| format!("Could not load the state, started from the beginning: {e}"))?;
            let Some(slot) = slots.iter().find(|s| s.path == state).map(|s| s.slot) else {
                return Err("Could not load the state, started from the beginning: it is not one of this game's".to_string());
            };
            let loaded = if slot == 0 { runtime.resume_load(session) } else { runtime.state_slot_load(session, slot) };
            match loaded {
                Ok(true) => Ok(String::new()),
                Ok(false) => Err("Could not load the state, started from the beginning: it is gone".to_string()),
                Err(e) => Err(format!("Could not load the state, started from the beginning: {e}")),
            }
        });
    }

    pub fn answer_resume(mut self: Pin<&mut Self>, index: i32) {
        if !self.resume_asked {
            return;
        }
        match resume::answer(index) {
            Answer::Load => self.let_go(true),
            Answer::Fresh => self.let_go(false),
            Answer::PickSlot => {
                self.as_mut().rust_mut().holding = None;
                self.as_mut().rust_mut().resume_waiting = false;
                self.as_mut().clear_resume_facts();
                self.as_mut().set_resume_asked(false);
                self.as_mut().pause();
                self.pick_slot_asked();
            }
            // The game let go unplayed: no longer named, so choosing it again opens it again.
            Answer::Back => {
                if self.game.is_empty() {
                    self.as_mut().rust_mut().holding = None;
                    self.as_mut().rust_mut().resume_waiting = false;
                    self.as_mut().clear_resume_facts();
                    self.as_mut().set_resume_asked(false);
                } else {
                    self.set_game(QString::default());
                }
            }
        }
    }

    pub(super) fn set_resume_asked(mut self: Pin<&mut Self>, value: bool) {
        if self.resume_asked != value {
            self.as_mut().rust_mut().resume_asked = value;
            self.resume_asked_changed();
        }
    }

    fn set_resume_subject(mut self: Pin<&mut Self>, value: QString) {
        if self.resume_subject != value {
            self.as_mut().rust_mut().resume_subject = value;
            self.resume_subject_changed();
        }
    }

    fn set_resume_picture(mut self: Pin<&mut Self>, value: QString) {
        if self.resume_picture != value {
            self.as_mut().rust_mut().resume_picture = value;
            self.resume_picture_changed();
        }
    }

    fn set_resume_when(mut self: Pin<&mut Self>, value: QString) {
        if self.resume_when != value {
            self.as_mut().rust_mut().resume_when = value;
            self.resume_when_changed();
        }
    }

    fn set_resume_console(mut self: Pin<&mut Self>, value: QString) {
        if self.resume_console != value {
            self.as_mut().rust_mut().resume_console = value;
            self.resume_console_changed();
        }
    }

    fn set_resume_core(mut self: Pin<&mut Self>, value: QString) {
        if self.resume_core != value {
            self.as_mut().rust_mut().resume_core = value;
            self.resume_core_changed();
        }
    }

    fn set_resume_planet(mut self: Pin<&mut Self>, value: i32) {
        if self.resume_planet != value {
            self.as_mut().rust_mut().resume_planet = value;
            self.resume_planet_changed();
        }
    }

    fn read_resume_facts(mut self: Pin<&mut Self>, session: u32) {
        self.as_mut().ensure_pictures_served();
        let runtime = self.runtime.clone();
        let platform = self.as_mut().platform().ok();
        let info = runtime.as_ref().and_then(|r| r.session_info(session).ok());
        let systems = runtime.as_ref().and_then(|r| r.systems().ok()).unwrap_or_default();
        let cores = runtime.as_ref().and_then(|r| r.cores().ok()).unwrap_or_default();
        let engines = runtime.as_ref().and_then(|r| r.engines().ok()).unwrap_or_default();
        let slots = runtime.as_ref().and_then(|r| r.state_slots(session).ok()).unwrap_or_default();
        let fallback_console = self.console.to_string();
        let console_id = info.as_ref().map(|i| i.console.as_str()).filter(|c| !c.is_empty()).unwrap_or(&fallback_console);
        let console = resolve_resume_console(&systems, console_id);
        let fallback_engine = self.engine.to_string();
        let engine_id = info.as_ref().map(|i| i.engine.as_str()).filter(|e| !e.is_empty()).unwrap_or(&fallback_engine);
        let (core, planet) = resolve_resume_core(engine_id, &cores, &engines);
        let slot0 = slots.iter().find(|s| s.slot == 0 && s.exists);
        let when = slot0.map(|s| resume_when_words(s.saved_at.as_deref())).unwrap_or_default();
        let picture_path = slot0.and_then(|s| slot_picture_path(platform.as_deref(), &s.path));
        let picture = match picture_path {
            Some(path) => {
                let serial = self.serial + 1;
                self.as_mut().rust_mut().serial = serial;
                self.set_slot0_picture(Some(path));
                format!("image://{}/{serial}/slot/0", pictures::NAME)
            }
            None => {
                self.set_slot0_picture(None);
                String::new()
            }
        };
        self.as_mut().set_resume_picture(QString::from(&picture));
        self.as_mut().set_resume_when(QString::from(&when));
        self.as_mut().set_resume_console(QString::from(&console));
        self.as_mut().set_resume_core(QString::from(&core));
        self.as_mut().set_resume_planet(planet);
    }

    fn clear_resume_facts(mut self: Pin<&mut Self>) {
        self.set_slot0_picture(None);
        self.as_mut().set_resume_picture(QString::default());
        self.as_mut().set_resume_when(QString::default());
        self.as_mut().set_resume_console(QString::default());
        self.as_mut().set_resume_core(QString::default());
        self.as_mut().set_resume_planet(-2);
    }

    /// Attaches a test runtime session and executes `left_off` for software QML tests without a GPU feed.
    #[doc(hidden)]
    pub fn attach_resume_test_session(mut self: Pin<&mut Self>, runtime: Runtime, session: u32, game: &str) {
        let game_q = QString::from(game);
        if self.game != game_q {
            self.as_mut().rust_mut().game = game_q;
            self.as_mut().game_changed();
        }
        self.as_mut().set_resume_subject(QString::from(resume::subject(game).as_str()));
        *self.shown.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((runtime.clone(), session));
        self.as_mut().rust_mut().runtime = Some(runtime);
        self.as_mut().rust_mut().opened = Some(session);
        self.as_mut().rust_mut().holding = Some(resume::Setting::Ask);
        self.as_mut().set_running(true);
        self.as_mut().left_off(session);
    }

    /// Cores folder named by host or runtime default, always scanning Galaxia's player cores folder (EmuSen_Qt.md §1.8.7).
    fn runtime_config(self: Pin<&mut Self>) -> Result<Config, String> {
        let cores = self.cores.to_string();
        let platform = self.platform()?;
        crate::clients::runtime_config(&platform, &cores)
    }

    /// The platform library, loaded once.
    pub(super) fn platform(mut self: Pin<&mut Self>) -> Result<Arc<Platform>, String> {
        if self.platform.is_none() {
            let platform = Platform::load(self.platform_library.to_string()).map_err(|e| e.to_string())?;
            self.as_mut().rust_mut().platform = Some(platform);
        }
        self.platform.clone().ok_or_else(|| "no platform library".to_string())
    }

    pub(super) fn set_platform_library(mut self: Pin<&mut Self>, path: QString) {
        if self.platform_library != path {
            self.as_mut().rust_mut().platform_library = path;
            self.as_mut().platform_library_changed();
            self.start_named();
        }
    }

    pub(super) fn set_feed(mut self: Pin<&mut Self>, feed: u64) {
        if self.feed != feed {
            self.as_mut().rust_mut().feed = feed;
            self.as_mut().feed_changed();
            self.start_named();
        }
    }

    pub(super) fn set_game(mut self: Pin<&mut Self>, path: QString) {
        if self.game != path {
            self.as_mut().rust_mut().game = path;
            self.as_mut().game_changed();
            self.start_named();
        } else if self.opened.is_none() && !path.is_empty() {
            self.start_named();
        } else if !self.start_state.is_empty() && self.opened.is_some() {
            // The game named is the one open: the state chosen is loaded into it.
            let state = std::mem::take(&mut self.as_mut().rust_mut().start_state).to_string();
            self.start_from(state);
        }
    }

    /// The game the properties name opened once all three are named, whatever order QML sets them in; none closes it.
    fn start_named(mut self: Pin<&mut Self>) {
        let game = self.game.clone();
        if game.is_empty() {
            self.close();
        } else if self.feed != 0 && !self.platform_library.is_empty() {
            self.as_mut().open(&game);
        }
    }

    pub(super) fn save_for_power(mut self: Pin<&mut Self>, close_session: bool) -> QString {
        if !self.paused {
            self.as_mut().pause();
        }
        let played = self.session.as_ref().is_none_or(Session::played);
        if played {
            if let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) {
                if let Err(e) = runtime.resume_save(session) {
                    return QString::from(e.to_string().as_str());
                }
                if close_session {
                    if let Some(running) = &self.session {
                        running.skip_exit_save();
                    }
                }
            }
        }
        if close_session {
            self.close();
        }
        QString::default()
    }

    pub fn close(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().stepped = false;
        self.as_mut().rust_mut().backgrounded = false;
        self.as_mut().rust_mut().resume_waiting = false;
        *self.shown.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        drop(self.as_mut().rust_mut().session.take());
        if let Some(handoff) = self.handoff.as_ref() {
            handoff.clear_current();
            self.as_mut().picture_read();
        }
        self.as_mut().rust_mut().opened = None;
        self.as_mut().rust_mut().cheats = None;
        if !self.master_cheats {
            self.as_mut().rust_mut().master_cheats = true;
            self.as_mut().master_cheats_changed();
        }
        if !self.active_core.is_empty() {
            self.as_mut().rust_mut().active_core = QString::default();
            self.as_mut().active_core_changed();
            self.as_mut().refresh_hud_fps_pill();
        }
        self.as_mut().rust_mut().holding = None;
        self.as_mut().rust_mut().from_state = None;
        self.as_mut().clear_resume_facts();
        self.slot_pictures.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
        self.as_mut().set_resume_asked(false);
        self.as_mut().set_running(false);
        self.as_mut().set_paused(false);
        self.as_mut().set_sounding(false);
        self.as_mut().set_fps(0.0);
        if !self.game.is_empty() {
            self.as_mut().rust_mut().game = QString::default();
            self.as_mut().game_changed();
        }
        self.set_status(String::new());
    }

    pub(super) fn reported(mut self: Pin<&mut Self>, report: Report) {
        match report {
            Report::Opened { session } => {
                self.as_mut().rust_mut().opened = Some(session);
                if let Some(runtime) = self.runtime.clone() {
                    *self.shown.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((runtime, session));
                }
                self.as_mut().ensure_pictures_served();
                self.as_mut().apply_speed();
                let info_opt = self.runtime.as_ref().and_then(|r| r.session_info(session).ok());
                let console = info_opt.as_ref().map(|info| info.console.clone());
                let core_name = info_opt
                    .as_ref()
                    .map(|info| info.engine.trim().strip_suffix(" Engine").unwrap_or(info.engine.trim()).to_string())
                    .unwrap_or_default();
                let core_q = QString::from(core_name.as_str());
                if self.active_core != core_q {
                    self.as_mut().rust_mut().active_core = core_q;
                    self.as_mut().active_core_changed();
                    self.as_mut().refresh_hud_fps_pill();
                }
                self.as_mut().rust_mut().display_console = console;
                let game = self.game.to_string();
                let crop = match self.as_mut().platform() {
                    Ok(platform) if !game.is_empty() => crate::clients::game_crop(&platform, &game),
                    _ => Ok(None),
                };
                if let Err(e) = &crop {
                    self.as_mut().rust_mut().notice_attention = true;
                    self.as_mut().notice_attention_changed();
                    self.as_mut().rust_mut().notice = QString::from(format!("The game's own crop could not be read: {e}").as_str());
                    self.as_mut().notice_changed();
                }
                self.as_mut().rust_mut().game_crop = crop.unwrap_or(None);
                self.as_mut().read_picture();
                self.as_mut().set_running(true);
                self.as_mut().left_off(session);
            }
            Report::FirstPicture { after } => self.as_mut().set_first_picture_ms(after.as_secs_f64() * 1000.0),
            Report::Shape { screen, square } => {
                self.as_mut().rust_mut().shapes = (screen, square);
                self.as_mut().place_picture();
            }
            Report::Failed(words) => {
                self.as_mut().failed(words);
                self.as_mut().set_running(false);
            }
            Report::Closed => self.as_mut().set_running(false),
            Report::Said(words) => self.as_mut().say(words, true),
            Report::Volume(volume) => self.as_mut().heard_volume(volume),
            Report::Device(device) => self.as_mut().heard_device(device),
            Report::Rate { fps } => self.as_mut().set_fps(fps),
            Report::Cheats(given) => self.as_mut().rust_mut().cheats = given,
            Report::DebugStepped => {
                if self.paused {
                    self.as_mut().read_card_facts();
                }
                self.debug_stepped();
            }
            Report::DebugHalted => {
                self.as_mut().set_paused(true);
                self.as_mut().read_card_facts();
                self.debug_stepped();
            }
        }
    }
}
