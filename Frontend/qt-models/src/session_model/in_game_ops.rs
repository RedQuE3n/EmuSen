use super::qobject;
use crate::pause;
use crate::pictures;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QDateTime, QString};
use emusen_crystal_client::Runtime;
use emusen_platform_client::Platform;
use emusen_qt_endymion::game::{GamePads, KeyUse};
use emusen_qt_endymion::hotkeys::Hotkey;
use emusen_qt_endymion::keys;
use std::sync::Arc;

impl qobject::SessionModel {
    /// Returns the platform handle, session service, and active session id for sibling models.
    pub fn active_session_service(mut self: Pin<&mut Self>) -> Option<(Arc<Platform>, emusen_crystal_client::SessionService, u32)> {
        let session = self.opened?;
        let runtime = self.runtime.clone()?;
        let platform = self.as_mut().platform().ok()?;
        let service = runtime.session_service(session, 0).ok()?;
        Some((platform, service, session))
    }

    /// Returns `(game_path, display_title, console_id)` for the open session.
    pub fn active_session_context(&self) -> (String, String, String) {
        let path = self.game.to_string();
        let title = self.active_title();
        let console = self
            .runtime
            .as_ref()
            .zip(self.opened)
            .and_then(|(rt, sid)| rt.session_info(sid).ok())
            .map(|i| i.console)
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| self.console.to_string());
        (path, title, console)
    }

    /// Returns the active crystal runtime handle and session id when a game is open.
    pub fn active_runtime_session(&self) -> Option<(Runtime, u32)> {
        Some((self.runtime.clone()?, self.opened?))
    }

    /// Applies or clears a setting on the live session in console or game scope.
    pub fn apply_core_setting(&self, scope_game: bool, key: &str, value: Option<&str>) -> Result<(), String> {
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else {
            return Err("No active session".to_owned());
        };
        let scope = if scope_game { emusen_crystal_client::Scope::Game } else { emusen_crystal_client::Scope::Console };
        runtime.settings_set(session, scope, None, key, value).map_err(|e| e.to_string())
    }

    /// Wakes the paused frame thread to execute one debug step frame; returns false when no frame thread is live.
    pub fn request_debug_step(&self) -> bool {
        let Some(session) = &self.session else { return false };
        session.request_step_once();
        true
    }

    pub fn pause(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().backgrounded = false;
        self.as_mut().rust_mut().resume_waiting = false;
        if let Some(session) = &self.session {
            session.set_paused(true);
            self.as_mut().set_paused(true);
            self.read_card_facts();
        } else if self.opened.is_some() {
            self.as_mut().set_paused(true);
            self.read_card_facts();
        }
    }

    pub fn resume(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().backgrounded = false;
        if self.jobs > 0 || self.holding.is_some() || self.from_state.is_some() {
            self.as_mut().rust_mut().resume_waiting = true;
            return;
        }
        if let Some(session) = &self.session {
            session.set_paused(false);
            self.as_mut().set_paused(false);
            self.as_mut().read_picture();
        } else if self.opened.is_some() {
            self.as_mut().set_paused(false);
        }
        if self.opened.is_some() {
            self.as_mut().begin_play();
        }
        self.unstep();
    }

    pub(super) fn toggle_pause(self: Pin<&mut Self>) {
        if self.paused || self.stepped {
            self.resume();
        } else {
            self.pause();
        }
    }

    /// The runtime let run again after a Frame Advance held it.
    fn unstep(mut self: Pin<&mut Self>) {
        if !std::mem::take(&mut self.as_mut().rust_mut().stepped) {
            return;
        }
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        let resumed = runtime.session_service(session, 0).and_then(|service| service.run_control(session, emusen_crystal_client::consts::RUN_RESUME, 0, 0));
        if let Err(e) = resumed {
            self.say(format!("The game could not be resumed: {e}"), true);
        }
    }

    /// One frame run and the game held after it, by the runtime's frame advance (Mistress's `AdvanceOneFrame`).
    fn frame_advance(mut self: Pin<&mut Self>) {
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        if let Err(e) = runtime.frame_advance(session) {
            return self.say(format!("Frame Advance failed: {e}"), true);
        }
        self.as_mut().rust_mut().stepped = true;
        if let Some(session) = &self.session {
            session.set_paused(false);
        }
        self.as_mut().set_paused(false);
        self.say(pause::ADVANCED.to_string(), false);
    }

    /// Words over the game, as a job's are said.
    pub(super) fn say(mut self: Pin<&mut Self>, words: String, attention: bool) {
        if self.notice_attention != attention {
            self.as_mut().rust_mut().notice_attention = attention;
            self.as_mut().notice_attention_changed();
        }
        self.as_mut().rust_mut().notice = QString::from(&words);
        self.as_mut().notice_changed();
        self.set_status(words);
    }

    pub(super) fn key(self: Pin<&mut Self>, key: i32, modifiers: i32, pressed: bool, repeated: bool) -> bool {
        let Some(word) = keys::word(key, modifiers) else { return false };
        // SAFETY: as in `game_input`.
        let Some(pads) = (unsafe { GamePads::at(self.pads) }) else { return false };
        match pads.key(word, pressed) {
            KeyUse::Control => true,
            KeyUse::Hotkey(hotkey) => {
                if !repeated {
                    self.hotkey_acted(hotkey, pressed);
                }
                true
            }
            KeyUse::Nothing => {
                if pressed && !repeated && key == 0x52 && modifiers == 0 {
                    self.request_rewind_window();
                    return true;
                }
                false
            }
        }
    }

    pub fn request_rewind_window(mut self: Pin<&mut Self>) {
        if !self.running {
            return;
        }
        self.as_mut().pause();
        self.rewind_window_asked();
    }

    pub(super) fn away_key(self: Pin<&mut Self>, key: i32, modifiers: i32, pressed: bool, repeated: bool, library: bool) -> bool {
        // UI/router keys are never treated as hotkeys away from the game (MainWindow.axaml.cs:274-286).
        if emusen_kit_qt::qt_keys::press_of(key, modifiers).is_some() {
            return false;
        }
        let Some(word) = keys::word(key, modifiers) else { return false };
        // SAFETY: as in `game_input`.
        let Some(hotkey) = (unsafe { GamePads::at(self.pads) }).and_then(|pads| pads.hotkey(word)) else { return false };
        if pressed && !repeated {
            self.away_hotkey(hotkey, library);
        }
        true
    }

    /// Hotkey action away from gameplay per `SetButtonFromKey` (EmuSen_Qt.md §7.7.H8); suspended game ignores held/pause/step keys.
    fn away_hotkey(mut self: Pin<&mut Self>, hotkey: Hotkey, library: bool) {
        let open = self.opened.is_some();
        match hotkey {
            Hotkey::FastForward | Hotkey::Rewind | Hotkey::TogglePause | Hotkey::FrameAdvance => {}
            Hotkey::ToggleBigPicture => self.big_screen_asked(),
            Hotkey::SaveState if !open => self.say(pause::NO_GAME_SAVE.to_string(), false),
            Hotkey::LoadState if !open => self.say(pause::NO_GAME_LOAD.to_string(), false),
            Hotkey::SaveState => {
                let slot = self.slot;
                self.save_state(slot);
            }
            Hotkey::LoadState => {
                let slot = self.slot;
                self.load_state(slot);
            }
            Hotkey::Screenshot if open => self.screenshot(),
            Hotkey::Screenshot => {}
            Hotkey::ExitToLibrary if !library => self.exit_asked(),
            Hotkey::ExitToLibrary if open => self.as_mut().game_asked(),
            Hotkey::ExitToLibrary => {}
            Hotkey::ToggleFullscreen => self.full_screen_asked(),
        }
    }

    /// A hotkey's action, held ones while the key is down and the rest as it goes down (Mistress's `SetButtonFromKey`).
    fn hotkey_acted(self: Pin<&mut Self>, hotkey: Hotkey, pressed: bool) {
        if !pressed && !hotkey.held() {
            return;
        }
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        match hotkey {
            Hotkey::FastForward => {
                let mode = if pressed { emusen_crystal_client::consts::SPEED_TURBO } else { emusen_crystal_client::consts::SPEED_NORMAL };
                match runtime.speed_mode(session, mode) {
                    Err(e) => self.say(format!("Fast forward failed: {e}"), true),
                    Ok(()) if pressed => self.say(pause::FAST_FORWARD.to_string(), false),
                    Ok(()) => {}
                }
            }
            Hotkey::Rewind => {
                if let Some(session) = &self.session {
                    session.set_rewinding(pressed);
                }
            }
            Hotkey::SaveState => {
                let slot = self.slot;
                self.save_state(slot);
            }
            Hotkey::LoadState => {
                let slot = self.slot;
                self.load_state(slot);
            }
            Hotkey::TogglePause => self.toggle_pause(),
            Hotkey::FrameAdvance => self.frame_advance(),
            Hotkey::Screenshot => self.screenshot(),
            Hotkey::ExitToLibrary => self.exit_asked(),
            Hotkey::ToggleFullscreen => self.full_screen_asked(),
            Hotkey::ToggleBigPicture => self.big_screen_asked(),
        }
    }

    pub fn switch_cheat(mut self: Pin<&mut Self>, index: i32, on: bool) {
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        let Ok(platform) = self.as_mut().platform() else { return };
        let Some(mut given) = self.as_mut().rust_mut().cheats.take() else { return };
        let switched = given.switch(&platform, &runtime, session, index.max(0) as usize, on);
        self.as_mut().rust_mut().cheats = Some(given);
        if let Err(words) = switched {
            self.as_mut().say(format!("The cheat was not switched: {words}"), true);
        }
        self.read_card_facts();
    }

    pub(super) fn reload_cheats(mut self: Pin<&mut Self>) {
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        let Ok(platform) = self.as_mut().platform() else { return };
        let path = self.game.to_string();
        if path.is_empty() {
            return;
        }
        match crate::cheats::reload(&platform, &runtime, session, &path) {
            Ok(given) => {
                self.as_mut().rust_mut().cheats = given;
                if let Err(words) = crate::cheats::set_master(&runtime, session, self.master_cheats) {
                    self.as_mut().say(format!("The cheat switch was not set: {words}"), true);
                }
            }
            Err(words) => self.as_mut().say(format!("The cheats were not reloaded: {words}"), true),
        }
        self.read_card_facts();
    }

    pub fn set_master_cheats(mut self: Pin<&mut Self>, on: bool) {
        if self.master_cheats != on {
            self.as_mut().rust_mut().master_cheats = on;
            self.as_mut().master_cheats_changed();
        }
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        if let Err(words) = crate::cheats::set_master(&runtime, session, on) {
            self.as_mut().say(format!("The cheat switch was not set: {words}"), true);
        }
        self.read_card_facts();
    }

    pub fn apply_cheats(mut self: Pin<&mut Self>, enabled_json: &QString, master: bool) {
        let enabled: Vec<bool> = match serde_json::from_str(&enabled_json.to_string()) {
            Ok(v) => v,
            Err(why) => {
                self.as_mut().say(format!("Could not read cheat switches: {why}"), true);
                return;
            }
        };
        if self.master_cheats != master {
            self.as_mut().rust_mut().master_cheats = master;
            self.as_mut().master_cheats_changed();
        }
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        let Ok(platform) = self.as_mut().platform() else { return };
        let path = self.game.to_string();
        if path.is_empty() {
            return;
        }
        let console = match runtime.session_info(session) {
            Ok(info) => info.console,
            Err(why) => {
                self.as_mut().say(format!("The cheats were not applied: {why}"), true);
                return;
            }
        };
        match crate::cheats::List::of(&platform, &console, &path) {
            Ok(Some(mut list)) => {
                for (i, &on) in enabled.iter().enumerate() {
                    let _ = list.set(i, on);
                }
                if let Err(words) = list.save(&platform) {
                    self.as_mut().say(format!("The cheats were not saved: {words}"), true);
                    self.read_card_facts();
                    return;
                }
            }
            Ok(None) => {}
            Err(words) => {
                self.as_mut().say(format!("The cheats were not loaded: {words}"), true);
                self.read_card_facts();
                return;
            }
        }
        match crate::cheats::reload(&platform, &runtime, session, &path) {
            Ok(given) => self.as_mut().rust_mut().cheats = given,
            Err(words) => {
                self.as_mut().say(format!("The cheats were not reloaded: {words}"), true);
                self.read_card_facts();
                return;
            }
        }
        if let Err(words) = crate::cheats::set_master(&runtime, session, master) {
            self.as_mut().say(format!("The cheat switch was not set: {words}"), true);
            self.read_card_facts();
            return;
        }
        self.as_mut().read_card_facts();
        let msg = if !master {
            "Master cheats off (saved cheat list)".to_owned()
        } else {
            let active = enabled.iter().filter(|&&b| b).count();
            format!("Applied {active} active cheat{}", if active == 1 { "" } else { "s" })
        };
        self.as_mut().say(msg, false);
    }

    pub fn choose_slot(mut self: Pin<&mut Self>, slot: u32) {
        let slot = slot.clamp(1, pause::SLOTS);
        if self.slot != slot {
            self.as_mut().rust_mut().slot = slot;
            self.as_mut().slot_changed();
            if self.paused {
                self.read_card_facts();
            }
        }
    }

    pub fn choose_speed(mut self: Pin<&mut Self>, percent: u32) {
        if self.speed != percent {
            self.as_mut().rust_mut().speed = percent;
            self.as_mut().speed_changed();
            self.as_mut().refresh_hud_fps_pill();
            self.as_mut().apply_speed();
            if self.paused {
                self.read_card_facts();
            }
        }
    }

    /// Applies the chosen speed, turbo, and slow-motion limits to the open session (`ApplySpeed`).
    pub(super) fn apply_speed(self: Pin<&mut Self>) {
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        let (slow, turbo) = (pause::SPEEDS[0], pause::SPEEDS[pause::SPEEDS.len() - 1]);
        if let Err(e) = runtime.speed_set(session, self.speed, turbo, slow, 0) {
            self.set_problem(QString::from(&e.to_string()));
        }
    }

    pub fn save_state(self: Pin<&mut Self>, slot: u32) {
        self.job("state-save", emusen_platform_client::diag::ThreadPhase::InStateSave, move |runtime, session| match runtime.state_slot_save(session, slot) {
            Ok(()) => Ok(format!("State saved to slot {slot}")),
            Err(e) => Err(format!("Save State failed: {e}")),
        });
    }

    pub fn load_state(self: Pin<&mut Self>, slot: u32) {
        self.job("state-load", emusen_platform_client::diag::ThreadPhase::InStateLoad, move |runtime, session| match runtime.state_slot_load(session, slot) {
            Ok(true) => Ok(format!("State loaded from slot {slot}")),
            Ok(false) => Err(format!("Load State: slot {slot} is empty")),
            Err(e) => Err(format!("Load State failed: {e}")),
        });
    }

    /// Captures a screenshot named by game file and local millisecond timestamp into Galaxia's screenshots folder.
    pub fn screenshot(mut self: Pin<&mut Self>) {
        let folder = self.as_mut().platform().ok().and_then(|p| p.directory(emusen_platform_client::galaxia::consts::DIR_SCREENSHOTS).ok().flatten());
        let Some(folder) = folder else { return self.set_problem(QString::from("No screenshots folder.")) };
        let game = self.game.to_string();
        let now = QDateTime::current_date_time();
        let (date, time) = (now.date().format(&QString::from(crate::screenshots::DATE)), now.time().format(&QString::from(crate::screenshots::TIME)));
        let path = folder.join(crate::screenshots::name(&game, &date.to_string(), &time.to_string()));
        self.job("screenshot", emusen_platform_client::diag::ThreadPhase::DiskIo, move |runtime, session| {
            let saved = std::fs::create_dir_all(path.parent().unwrap_or(&path)).is_ok() && pictures::save_now(runtime, session, &path.to_string_lossy());
            if saved { Ok("Screenshot saved".to_string()) } else { Err(format!("Screenshot failed: {}", path.display())) }
        });
    }

    pub fn restart(self: Pin<&mut Self>) {
        self.job("restart", emusen_platform_client::diag::ThreadPhase::Running, |runtime, session| match runtime.reset(session) {
            Ok(()) => Ok("Restarted".to_string()),
            Err(e) => Err(format!("Restart failed: {e}")),
        });
    }

    pub fn rewind_to(self: Pin<&mut Self>, frame: u64) {
        self.job("rewind", emusen_platform_client::diag::ThreadPhase::InRewind, move |runtime, session| match runtime.rewind_to(session, frame) {
            Ok(()) => Ok("Rewound".to_string()),
            Err(_) => Err("Rewind: that moment is no longer held".to_string()),
        });
    }

    pub(super) fn change_disc(self: Pin<&mut Self>, index: u32) {
        self.job("disc-change", emusen_platform_client::diag::ThreadPhase::DiskIo, move |runtime, session| match runtime.disc_change(session, index) {
            Ok(()) => Ok(format!("Disc {} is in", index + 1)),
            Err(e) => Err(format!("Change Disc failed: {e}")),
        });
    }

    pub(super) fn insert_disc(self: Pin<&mut Self>, path: &QString) {
        let path = path.to_string();
        let name = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        self.job("disc-insert", emusen_platform_client::diag::ThreadPhase::DiskIo, move |runtime, session| match runtime.disc_insert(session, &path) {
            Ok(()) => Ok(format!("{name} is in")),
            Err(e) => Err(format!("Insert Disc failed: {e}")),
        });
    }

    pub(super) fn eject_disc(self: Pin<&mut Self>) {
        self.job("disc-eject", emusen_platform_client::diag::ThreadPhase::DiskIo, |runtime, session| match runtime.disc_eject(session) {
            Ok(()) => Ok("The disc is out".to_string()),
            Err(e) => Err(format!("Eject Disc failed: {e}")),
        });
    }

    pub fn set_console_setting(mut self: Pin<&mut Self>, key: &QString, value: &QString) {
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        let set = runtime.settings_set(session, emusen_crystal_client::Scope::Console, None, &key.to_string(), Some(&value.to_string()));
        if let Err(e) = set {
            self.as_mut().rust_mut().notice_attention = true;
            self.as_mut().notice_attention_changed();
            self.as_mut().rust_mut().notice = QString::from(format!("{key} was not changed: {e}").as_str());
            self.as_mut().notice_changed();
        }
        self.read_card_facts();
    }

    pub fn change_setting(mut self: Pin<&mut Self>, scope_game: bool, key: &QString, value: &QString) -> bool {
        let val = value.to_string();
        let opt = (!val.is_empty()).then_some(val.as_str());
        match self.apply_core_setting(scope_game, &key.to_string(), opt) {
            Ok(()) => {
                self.read_card_facts();
                true
            }
            Err(e) => {
                self.as_mut().rust_mut().notice_attention = true;
                self.as_mut().notice_attention_changed();
                self.as_mut().rust_mut().notice = QString::from(format!("{key} was not changed: {e}").as_str());
                self.as_mut().notice_changed();
                false
            }
        }
    }

    pub fn swap_players(mut self: Pin<&mut Self>) {
        // SAFETY: as in `game_input`.
        let swapped = unsafe { GamePads::at(self.pads) }.is_some_and(|pads| pads.swap_players());
        if swapped {
            self.as_mut().rust_mut().notice_attention = false;
            self.as_mut().notice_attention_changed();
            self.as_mut().rust_mut().notice = QString::from(pause::SWAPPED);
            self.as_mut().notice_changed();
        }
    }

    pub(super) fn guide_chord(self: Pin<&mut Self>, button: qobject::PadButton) {
        let Some(button) = emusen_kit_qt::kinds::ui_button(button) else { return };
        match pause::guide_chord(button, self.slot) {
            pause::Outcome::Save(slot) => self.save_state(slot),
            pause::Outcome::Load(slot) => self.load_state(slot),
            pause::Outcome::Screenshot => self.screenshot(),
            pause::Outcome::RewindWindow => self.request_rewind_window(),
            _ => {}
        }
    }

    /// Runs a session change on a worker thread and queues its result notice (`Ok` or attention `Err`) back to Qt.
    pub(super) fn job(
        mut self: Pin<&mut Self>,
        op: &'static str,
        phase: emusen_platform_client::diag::ThreadPhase,
        work: impl FnOnce(&Runtime, u32) -> Result<String, String> + Send + 'static,
    ) {
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        self.as_mut().rust_mut().jobs += 1;
        let queue = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-sess-job", format!("session-job:{op}"), emusen_platform_client::diag::ThreadRole::SessionJob, move || {
            let _phase = emusen_platform_client::diag::phase_guard(phase, u64::from(session));
            let said = work(&runtime, session);
            let _ = queue.queue(move |model| model.job_done(said));
        });
    }

    fn job_done(mut self: Pin<&mut Self>, said: Result<String, String>) {
        self.as_mut().rust_mut().jobs -= 1;
        let attention = said.is_err();
        let words = said.unwrap_or_else(|e| e);
        if self.notice_attention != attention {
            self.as_mut().rust_mut().notice_attention = attention;
            self.as_mut().notice_attention_changed();
        }
        // Said on every job with words, so the same words twice are two notices; a resume that loaded says nothing.
        if !words.is_empty() {
            let words = QString::from(&words);
            if self.notice != words {
                self.as_mut().rust_mut().notice = words.clone();
            }
            self.as_mut().notice_changed();
            self.as_mut().set_status(words.to_string());
        }
        if self.paused {
            self.as_mut().read_card_facts();
        }
        if self.jobs == 0 && std::mem::take(&mut self.as_mut().rust_mut().resume_waiting) {
            self.resume();
        }
    }
}
