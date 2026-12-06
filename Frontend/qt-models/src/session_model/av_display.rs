use super::qobject;
use crate::display::{self, Display};
use crate::input::GameInput;
use crate::pause::{self, SlotFact};
use crate::picture::Handoff;
use crate::pictures::{self, PictureSource, Shown};
use crate::play::PlaySettings;
use crate::session::Session;
use crate::settings::{Model, SettingsSource};
use crate::settings_source::ClientSettings;
use core::pin::Pin;
use cxx_qt::casting::Upcast;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{DateFormat, QByteArray, QDateTime, QRectF, QString};
use emusen_crystal_client::Runtime;
use emusen_platform_client::{galaxia, Platform};
use emusen_qt_endymion::game::GamePads;

pub(super) fn format_hud_fps_pill(fps_words: &str, speed: u32, active_core: &str) -> QString {
    let mut out = String::new();
    if !fps_words.is_empty() {
        out.push_str(fps_words);
        out.push_str(" \u{00b7} ");
    }
    out.push_str(&format!("{speed}%"));
    if !active_core.is_empty() {
        out.push_str(" \u{00b7} ");
        out.push_str(active_core);
        out.push_str(" Core");
    }
    QString::from(out.as_str())
}

/// A state's time as ISO 8601, worded in the player's time as Mistress words a slot's ("Sun 8 Nov, 21:42").
pub(super) fn when_words(saved_at: Option<&str>) -> String {
    let Some(at) = saved_at.and_then(|at| QDateTime::from_string(&QString::from(at), DateFormat::ISODateWithMs)) else {
        return String::new();
    };
    let local = at.to_local_time();
    format!("{}, {}", local.date().format(&QString::from("ddd d MMM")), local.time().format(&QString::from("HH:mm")))
}

/// Short slot timestamp for Eclipse Pause Card from an ISO 8601 UTC timestamp.
pub(super) fn eclipse_when_words(saved_at: Option<&str>) -> String {
    let Some(at) = saved_at.and_then(crate::words::parse_utc) else {
        return String::new();
    };
    let now = crate::words::now();
    crate::game_page::short_when(crate::clock::local_day(at, 0), crate::clock::local_day(now, 0), &crate::clock::short_time(at))
}

pub(super) fn slot_picture_path(platform: Option<&Platform>, state_path: &str) -> Option<String> {
    platform?
        .save_path(emusen_platform_client::galaxia::consts::SAVE_PICTURE, state_path, None, 0)
        .ok()
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
}

pub(super) fn preset_document_for_rel(platform: &Platform, path: &str) -> Result<Vec<u8>, String> {
    if !crate::settings_shaders::is_safe_pack_rel(path) {
        return Err("Invalid shader preset path".to_owned());
    }
    let pack = platform.directory(emusen_platform_client::galaxia::consts::DIR_SHADERS).map_err(|e| e.to_string())?;
    let pack = pack.ok_or("the shader pack's folder is not known")?;
    emusen_platform_client::serenity::preset_document(platform, &pack.join(path).to_string_lossy()).map_err(|e| e.to_string())
}

/// Running console memory cards: card manager list, schema rows for media keys, and current console values.
fn card_facts(runtime: &Runtime, session: u32, console: &str) -> pause::CardFacts {
    use emusen_crystal_client::Scope;
    let list = runtime.cards_op(emusen_crystal_client::consts::CARDS_LIST, &serde_json::json!({ "console": console })).ok().flatten().unwrap_or_default();
    let media = crate::cards::media(&list);
    let schema = runtime.settings_schema(session, None, None).unwrap_or_default();
    let schema: Vec<_> = schema.into_iter().filter(|r| media.iter().any(|m| r.key == m.mode_key || r.shown_with.as_ref().is_some_and(|w| w.key == m.mode_key))).collect();
    let values = schema.iter().filter_map(|r| Some((r.key.clone(), runtime.settings_get(session, Scope::Console, None, &r.key).ok().flatten()?))).collect();
    pause::CardFacts { console: console.to_owned(), media, schema, values }
}

impl qobject::SessionModel {
    pub(super) fn set_sounding(mut self: Pin<&mut Self>, value: bool) {
        if self.sounding != value {
            self.as_mut().rust_mut().sounding = value;
            self.sounding_changed();
        }
    }

    pub(super) fn set_first_picture_ms(mut self: Pin<&mut Self>, value: f64) {
        if self.first_picture_ms != value {
            self.as_mut().rust_mut().first_picture_ms = value;
            self.first_picture_ms_changed();
        }
    }

    pub(super) fn ensure_pictures_served(mut self: Pin<&mut Self>) {
        if !self.served {
            let served = pictures::ffi::serve(self.as_ref().get_ref().upcast(), &QString::from(pictures::NAME), PictureSource::new(self.shown.clone(), self.slot_pictures.clone()));
            self.as_mut().rust_mut().served = served;
        }
    }

    /// Registers `image://session/` on an external QML engine (such as the theme sandbox).
    pub fn serve_pictures_on(&self, object: &cxx_qt::QObject) -> bool {
        pictures::ffi::serve(object, &QString::from(pictures::NAME), PictureSource::new(self.shown.clone(), self.slot_pictures.clone()))
    }

    /// Shared handle to the currently open `(Runtime, SessionId)` for debug providers and workbench models.
    pub fn shown_handle(&self) -> Shown {
        self.shown.clone()
    }

    pub(super) fn set_slot0_picture(&self, path: Option<String>) {
        let mut guard = self.slot_pictures.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.retain(|(n, _)| *n != 0);
        if let Some(p) = path {
            guard.push((0, p));
        }
    }

    /// Game side of pads handed over by a `PadReader` via `gamePads`, built on the loaded platform library.
    pub(super) fn game_input(mut self: Pin<&mut Self>) -> Result<Option<GameInput>, String> {
        // SAFETY: a window names a reader's `gamePads` while the reader lives; `at` takes a reference of its own.
        let Some(pads) = (unsafe { GamePads::at(self.pads) }) else { return Ok(None) };
        let platform = self.as_mut().platform()?;
        GameInput::new(pads, &platform).map(Some).map_err(|e| e.to_string())
    }

    /// The settings a game takes as it opens, through Settings' own reading (`play`), the properties set from them.
    pub(super) fn read_play(mut self: Pin<&mut Self>) -> Result<(), String> {
        let platform = self.as_mut().platform()?;
        let play = PlaySettings::read(&ClientSettings::on(platform.clone()))?;
        if self.output_default.is_none() {
            let description: serde_json::Value = serde_json::from_str(crate::settings::DESCRIPTION).map_err(|e| e.to_string())?;
            let initial = platform.model_new(galaxia::consts::MODEL_APP_SETTINGS).map_err(|e| e.to_string())?;
            let graphics = platform.model_new(galaxia::consts::MODEL_GRAPHICS_CONFIG).map_err(|e| e.to_string())?;
            self.as_mut().rust_mut().output_default = Some(PlaySettings::of(&description, &initial, &graphics).output);
        }
        self.as_mut().set_volume(play.volume);
        self.as_mut().set_output(QString::from(&play.output));
        self.as_mut().set_sync_to_display(play.sync_to_display);
        self.set_pause_in_background(play.pause_in_background);
        Ok(())
    }

    /// The device Output names, none for its initial value, the system default.
    pub(super) fn device(&self) -> Option<String> {
        crate::play::device(&self.output.to_string(), self.output_default.as_deref().unwrap_or_default())
    }

    pub(super) fn heard_volume(mut self: Pin<&mut Self>, volume: f32) {
        let volume = f64::from(volume);
        if self.sound_volume != volume {
            self.as_mut().rust_mut().sound_volume = volume;
            self.sound_volume_changed();
        }
    }

    pub(super) fn heard_device(mut self: Pin<&mut Self>, device: Option<String>) {
        let device = QString::from(&device.unwrap_or_default());
        if self.sound_device != device {
            self.as_mut().rust_mut().sound_device = device;
            self.sound_device_changed();
        }
    }

    pub(super) fn set_volume(mut self: Pin<&mut Self>, volume: f64) {
        if self.volume != volume {
            self.as_mut().rust_mut().volume = volume;
            self.as_mut().volume_changed();
        }
        if let Some(session) = &self.session {
            session.set_volume(volume as f32);
        }
    }

    pub(super) fn set_output(mut self: Pin<&mut Self>, output: QString) {
        if self.output == output {
            return;
        }
        self.as_mut().rust_mut().output = output;
        self.as_mut().output_changed();
        if let Some(session) = &self.session {
            session.set_device(self.device());
        }
    }

    pub(super) fn set_sync_to_display(mut self: Pin<&mut Self>, on: bool) {
        if self.sync_to_display != on {
            self.as_mut().rust_mut().sync_to_display = on;
            self.as_mut().sync_to_display_changed();
        }
        if let Some(session) = &self.session {
            session.set_sync(on);
        }
    }

    pub(super) fn set_pause_in_background(mut self: Pin<&mut Self>, on: bool) {
        if self.pause_in_background != on {
            self.as_mut().rust_mut().pause_in_background = on;
            self.pause_in_background_changed();
        }
    }

    pub(super) fn set_in_front(mut self: Pin<&mut Self>, on: bool) {
        if self.in_front == on {
            return;
        }
        self.as_mut().rust_mut().in_front = on;
        if !on {
            self.as_mut().rust_mut().backgrounded = false;
        }
        self.in_front_changed();
    }

    /// Background pause runs only while gameplay is in front; returning never resumes over Pause.
    pub(super) fn set_background(mut self: Pin<&mut Self>, on: bool) {
        if self.background == on {
            return;
        }
        self.as_mut().rust_mut().background = on;
        self.as_mut().background_changed();
        if on {
            let active = self.session.is_some() || (self.opened.is_some() && self.running);
            let playing = self.in_front && active && !self.paused && !self.stepped && self.holding.is_none() && self.from_state.is_none();
            if self.pause_in_background && playing {
                self.as_mut().pause();
                self.as_mut().rust_mut().backgrounded = true;
            }
        } else if std::mem::take(&mut self.as_mut().rust_mut().backgrounded) && self.paused && self.in_front {
            self.resume();
        }
    }

    pub(super) fn set_rumble(mut self: Pin<&mut Self>, on: bool) {
        if self.rumble == on {
            return;
        }
        self.as_mut().rust_mut().rumble = on;
        self.as_mut().rumble_changed();
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        if let Err(e) = runtime.input_rumble_switch(session, on) {
            self.as_mut().rust_mut().notice_attention = true;
            self.as_mut().notice_attention_changed();
            self.as_mut().rust_mut().notice = QString::from(format!("Rumble was not changed in the game: {e}").as_str());
            self.as_mut().notice_changed();
        }
    }

    pub fn refresh_facts(mut self: Pin<&mut Self>) {
        self.as_mut().read_card_facts();
    }

    /// Reads Pause Card facts from the runtime: rewind reel, state slots with pictures, active slot, and image provider prefix.
    pub(super) fn read_card_facts(mut self: Pin<&mut Self>) {
        let (Some(runtime), Some(session)) = (self.runtime.clone(), self.opened) else { return };
        let Ok(info) = runtime.session_info(session) else { return };
        let mut facts = pause::facts_of(&info, runtime.rewind_reel(session).ok().as_ref());
        let serial = self.serial + 1;
        self.as_mut().rust_mut().serial = serial;
        facts.slot = self.slot;
        facts.speed = self.speed;
        // SAFETY: as in `game_input`.
        facts.second_player = unsafe { GamePads::at(self.pads) }.is_some_and(|pads| pads.seated() & 0b10 != 0);
        facts.pictures = format!("image://{}/{serial}/", pictures::NAME);
        let platform = self.as_mut().platform().ok();
        let slots = runtime.state_slots(session).unwrap_or_default();
        let mut slot_paths: Vec<(u32, String)> = slots
            .iter()
            .filter(|s| s.slot == 0 && s.exists)
            .filter_map(|s| slot_picture_path(platform.as_deref(), &s.path).map(|p| (0, p)))
            .collect();
        facts.slots = slots
            .iter()
            .filter(|s| (1..=pause::SLOTS).contains(&s.slot))
            .map(|s| {
                let pic = if s.exists {
                    slot_picture_path(platform.as_deref(), &s.path)
                        .map(|p| {
                            slot_paths.push((s.slot, p));
                            format!("{}slot/{}", facts.pictures, s.slot)
                        })
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                SlotFact { slot: s.slot, exists: s.exists, when: when_words(s.saved_at.as_deref()), picture: pic }
            })
            .collect();
        *self.slot_pictures.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = slot_paths;
        facts.slot_when = slots
            .iter()
            .filter(|s| s.exists && (1..=pause::SLOTS).contains(&s.slot))
            .filter_map(|s| {
                let words = eclipse_when_words(s.saved_at.as_deref());
                (!words.is_empty()).then_some((s.slot, words))
            })
            .collect();
        facts.cards = card_facts(&runtime, session, &info.console);
        facts.cheats = self.cheats.as_ref().map(|g| g.list.switches()).unwrap_or_default();
        facts.master_cheats = self.master_cheats;
        facts.active_core = self.active_core.to_string();
        facts.active_shader = if let Some(preset) = &self.display.preset {
            std::path::Path::new(preset)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| preset.clone())
        } else if self.display.filter == display::PLAIN {
            "No Filter".to_owned()
        } else {
            self.catalogue
                .as_ref()
                .and_then(|cat| cat["filters"].as_array())
                .and_then(|arr| arr.iter().find(|f| f["key"] == self.display.filter.as_str()))
                .and_then(|f| f["name"].as_str())
                .map(str::to_owned)
                .unwrap_or_else(|| self.display.filter.clone())
        };
        let text = QString::from(facts.to_json().as_str());
        if self.card_facts != text {
            self.as_mut().rust_mut().card_facts = text;
            self.card_facts_changed();
        }
    }

    pub(super) fn set_lever(self: Pin<&mut Self>, console: &QString, id: &QString, value: f64) {
        let (Some(shown), Some(handoff)) = (self.display_console.clone(), self.handoff.clone()) else { return };
        if shown != console.to_string() {
            return;
        }
        if !handoff.set_value(&id.to_string(), value as f32) {
            self.read_picture();
        }
    }

    pub(super) fn read_picture(mut self: Pin<&mut Self>) {
        let (Some(console), Some(handoff)) = (self.display_console.clone(), self.handoff.clone()) else { return };
        match self.as_mut().display_preset(&console, &handoff) {
            Ok((display, preset)) => {
                handoff.draw_through(preset, display.uniforms());
                self.as_mut().rust_mut().display = display;
                self.as_mut().place_picture();
                self.picture_read();
            }
            Err(words) => self.set_problem(QString::from(&format!("The picture's display settings could not be read: {words}"))),
        }
    }

    /// What `console`'s display settings ask for, and the preset written for it under the feed's folder.
    fn display_preset(mut self: Pin<&mut Self>, console: &str, handoff: &Handoff) -> Result<(Display, Vec<u8>), String> {
        let platform = self.as_mut().platform()?;
        let settings = ClientSettings::open(&self.platform_library.to_string())?;
        if self.catalogue.is_none() {
            self.as_mut().rust_mut().catalogue = Some(settings.catalogue()?);
        }
        let catalogue = self.catalogue.as_ref().ok_or("no catalogue")?;
        let display = display::read_for_game(catalogue, &settings.load(Model::Graphics)?, console, self.game_crop);
        let preset = match &display.preset {
            Some(path) => preset_document_for_rel(&platform, path)?,
            None => {
                let root = handoff.presets().to_string_lossy();
                let chosen = display.chosen_json();
                emusen_platform_client::serenity::filter_preset(&platform, &display.filter, Some(console), chosen.as_ref(), &root)
                    .map_err(|e| e.to_string())?
            }
        };
        Ok((display, preset))
    }

    /// The picture's shape and crop from the frame's shapes and the console's display settings.
    pub(super) fn place_picture(mut self: Pin<&mut Self>) {
        let shown = self.display.shown(self.shapes.0, self.shapes.1);
        if self.picture_aspect != shown.aspect {
            self.as_mut().rust_mut().picture_aspect = shown.aspect;
            self.as_mut().picture_aspect_changed();
        }
        let [x, y, w, h] = shown.clip.kept();
        let crop = QRectF::new(x, y, w, h);
        if self.picture_crop != crop {
            self.as_mut().rust_mut().picture_crop = crop;
            self.picture_crop_changed();
        }
    }

    pub(super) fn sounded_now(&self) -> u64 {
        self.session.as_ref().map_or(0, Session::sounded)
    }

    pub(super) fn frame_now(&self) -> u64 {
        let (Some(runtime), Some(session)) = (self.runtime.as_ref(), self.opened) else { return 0 };
        runtime.session_service(session, 0).and_then(|service| service.info(session)).map_or(0, |info| info.frame)
    }

    pub(super) fn refresh_hud_fps_pill(mut self: Pin<&mut Self>) {
        let next = format_hud_fps_pill(&self.fps_words.to_string(), self.speed, &self.active_core.to_string());
        if self.hud_fps_pill != next {
            self.as_mut().rust_mut().hud_fps_pill = next;
            self.hud_fps_pill_changed();
        }
    }

    pub(super) fn set_fps(mut self: Pin<&mut Self>, fps: f64) {
        if self.fps != fps {
            self.as_mut().rust_mut().fps = fps;
            self.as_mut().rust_mut().fps_words = QString::from(&pause::fps_words(fps));
            self.as_mut().fps_changed();
            self.as_mut().fps_words_changed();
            self.refresh_hud_fps_pill();
        }
    }

    pub fn paused_frame_rgba(&self) -> Option<(Vec<u8>, i32, i32)> {
        if !self.running {
            return None;
        }
        let guard = self.shown.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let (runtime, session) = guard?;
        pictures::picture(&runtime, session, "now")
    }

    pub fn paused_frame_rgba_bytes(&self) -> QByteArray {
        let Some((rgba, width, height)) = self.paused_frame_rgba() else {
            return QByteArray::default();
        };
        let mut packed = Vec::with_capacity(8 + rgba.len());
        packed.extend_from_slice(&(width as u32).to_le_bytes());
        packed.extend_from_slice(&(height as u32).to_le_bytes());
        packed.extend_from_slice(&rgba);
        QByteArray::from(packed.as_slice())
    }
}
