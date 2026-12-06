use super::qobject;
use crate::eclipse_list_model::json_to_variant;
use crate::settings_source::ClientSettings;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QVariant};

impl qobject::SettingsModel {
    /// Synchronizes Eclipse 2.0 3-column Memory Cards & Saves workbench properties.
    pub(super) fn sync_saves_view(mut self: Pin<&mut Self>) {
        let shown = self.view.saves_workbench_shown();
        let meta_val = if shown { self.view.saves_board() } else { serde_json::json!({}) };
        let meta_str = meta_val.to_string();
        let changed = self.saves_shown != shown || self.saves_meta_json != meta_str;
        if changed {
            let variant = json_to_variant(&meta_str);
            let mut r = self.as_mut().rust_mut();
            r.saves_shown = shown;
            r.saves_meta = variant;
            r.saves_meta_json = meta_str;
            self.as_mut().saves_changed();
        }
    }


    pub fn open_saves_workbench(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.open_saves_workbench(None);
        self.outcome(outcome);
    }

    pub fn saves_set_filter(mut self: Pin<&mut Self>, filter: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.saves_set_filter(&filter.to_string());
        if changed {
            self.sync_saves_view();
        }
        changed
    }

    pub fn saves_select_card(mut self: Pin<&mut Self>, path: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.saves_select_card(&path.to_string());
        if changed {
            self.sync_saves_view();
        }
        changed
    }

    pub fn saves_cycle_target(mut self: Pin<&mut Self>) -> bool {
        let changed = self.as_mut().rust_mut().view.saves_cycle_target();
        if changed {
            self.sync_saves_view();
        }
        changed
    }

    pub fn saves_cycle_mode(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.saves_cycle_mode();
        self.outcome(outcome);
    }

    pub fn saves_cycle_port(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.saves_cycle_port();
        self.outcome(outcome);
    }

    pub fn saves_new_card(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.saves_new_card();
        self.outcome(outcome);
    }

    pub fn saves_duplicate_card(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.saves_duplicate_card();
        self.outcome(outcome);
    }

    pub fn saves_ask_format(mut self: Pin<&mut Self>) -> bool {
        let changed = self.as_mut().rust_mut().view.saves_ask_format();
        if changed {
            self.sync_saves_view();
        }
        changed
    }

    pub fn saves_confirm(mut self: Pin<&mut Self>, yes: bool) {
        let outcome = self.as_mut().rust_mut().view.saves_confirm(yes);
        self.outcome(outcome);
    }

    pub fn saves_transfer(mut self: Pin<&mut Self>, save_id: &QString, move_save: bool) {
        let outcome = self.as_mut().rust_mut().view.saves_transfer(&save_id.to_string(), move_save);
        self.outcome(outcome);
    }

    pub fn saves_ask_delete(mut self: Pin<&mut Self>, save_id: &QString) -> bool {
        let changed = self.as_mut().rust_mut().view.saves_ask_delete(&save_id.to_string());
        if changed {
            self.sync_saves_view();
        }
        changed
    }

    pub fn saves_import_per_game(mut self: Pin<&mut Self>) {
        let outcome = self.as_mut().rust_mut().view.saves_import_per_game();
        self.outcome(outcome);
    }

    pub fn saves_close(mut self: Pin<&mut Self>) -> bool {
        let changed = self.as_mut().rust_mut().view.close_saves_workbench();
        if changed {
            self.shown(true);
        }
        changed
    }

    pub fn saves_pad_button(self: Pin<&mut Self>, button: i32, repeat: bool) {
        if repeat || !self.saves_shown {
            return;
        }
        if button == 5 {
            self.saves_close();
        }
    }

    pub fn marquee_meta_for(&self, system_or_console: &QString) -> QVariant {
        let needle = system_or_console.to_string();
        let found = self
            .view
            .read
            .consoles
            .console(&needle)
            .or_else(|| self.view.read.consoles.consoles.iter().find(|c| c.systems.iter().any(|s| s.eq_ignore_ascii_case(&needle)) || c.name.eq_ignore_ascii_case(&needle)));
        if let Some(c) = found {
            let engine = crate::clients::engine_shown(&c.engine(), &self.view.read.consoles.cores);
            let planet = crate::settings_shown::planet_of(&engine.name, engine.libretro, c.runs());
            let face_raw = c.value("ExecutionFace");
            let face = if face_raw.eq_ignore_ascii_case("cycle") { "Cycle" } else { "Byte" };
            let shader = crate::settings::SettingsView::shader_name(&self.view.shader_of(&c.console));
            let payload = serde_json::json!({
                "system": c.name,
                "biosTitle": format!("{} System BIOS", c.name),
                "biosSlot": "System BIOS",
                "slotResume": "Saved State",
                "slotFresh": "Fresh Start",
                "slotAuto": "Auto-Resume",
                "planet": planet,
                "core": engine.name,
                "face": face,
                "shader": shader,
            });
            return json_to_variant(&payload.to_string());
        }
        let fallback = serde_json::json!({
            "system": needle,
            "biosTitle": format!("{needle} System BIOS"),
            "biosSlot": "System BIOS",
            "slotResume": "Saved State",
            "slotFresh": "Fresh Start",
            "slotAuto": "Auto-Resume",
            "planet": 0,
            "core": "Native",
            "face": "Byte",
            "shader": "Plain",
        });
        json_to_variant(&fallback.to_string())
    }

    /// Uses a checked theme chosen on Settings -> Library -> Themes (#61).
    pub(super) fn use_theme_in_settings(mut self: Pin<&mut Self>, id: String) {
        let Some((kind, store, folder)) = self.view.themes.as_ref().and_then(|l| {
            let row = l.rows.iter().find(|r| r.id == id && r.usable())?;
            let folder = l.store.as_ref().filter(|_| !crate::themes::is_built_in(&row.id)).map(|s| s.join(&row.id));
            Some((row.kind, l.store.clone(), folder))
        }) else {
            return;
        };
        let (was_reading, asked) = self.as_mut().begin_reread_guard();
        let write_gen = self.theme_write_gen.wrapping_add(1);
        self.as_mut().rust_mut().theme_write_gen = write_gen;
        let root = folder.as_deref().map(emusen_esde::check::theme_root);
        let library = self.platform_library.to_string();
        let clients = self.clients.clone();
        let qt = self.qt_thread();
        self.clients.spawn(move || {
            let saved = clients.platform(&library).and_then(|p| {
                crate::clients::change_app_settings(&p, |settings| match (kind, &root) {
                    (crate::themes::Kind::Esde, Some(root)) => crate::themes::choose_esde(settings, root),
                    _ => crate::themes::choose_own(settings, &id),
                })
            });
            let _ = qt.queue(move |mut model| match saved {
                Ok(settings) => {
                    if model.theme_write_gen == write_gen {
                        if model.asked == asked {
                            {
                                let mut r = model.as_mut().rust_mut();
                                r.view.read.app = settings.clone();
                                if let Some(listing) = r.view.themes.as_mut() {
                                    listing.esde = crate::themes::mark(&mut listing.rows, &settings, store.as_deref());
                                    listing.chosen = crate::themes::chosen_of(&settings);
                                }
                            }
                            model.as_mut().shown(false);
                        }
                        if kind == crate::themes::Kind::EmuSen {
                            let host_folder = crate::themes::resolve(&id, store.as_deref()).host_folder();
                            model.as_mut().theme_used(QString::from(host_folder.as_str()));
                        }
                        model.as_mut().theme_restyled(kind == crate::themes::Kind::Esde);
                    }
                    let _ = model.finish_async_save(was_reading, asked);
                }
                Err(words) => {
                    model.as_mut().end_reread_guard_err(was_reading, asked);
                    model.said(format!("The theme could not be stored: {words}"));
                }
            });
        });
    }

    /// Checks a non-built-in theme package off the GUI thread on Settings -> Library -> Themes (#61).
    pub(super) fn check_theme_in_settings(mut self: Pin<&mut Self>, id: String) {
        let Some((at, kind, folder)) = self.view.themes.as_ref().and_then(|l| {
            let at = l.rows.iter().position(|r| r.id == id)?;
            let row = &l.rows[at];
            if crate::themes::is_built_in(&row.id) || row.checked == crate::themes::Checked::Running {
                return None;
            }
            Some((at, row.kind, l.store.as_ref()?.join(&row.id)))
        }) else {
            return;
        };
        if let Some(listing) = self.as_mut().rust_mut().view.themes.as_mut() {
            listing.rows[at].checked = crate::themes::Checked::Running;
        }
        self.as_mut().shown(false);
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-cfg-work", "settings-worker:theme-check", emusen_platform_client::diag::ThreadRole::ConfigWorker, move || {
            let checked = crate::themes::check(kind, &folder);
            let _ = qt.queue(move |mut model| {
                if let Some(row) = model.as_mut().rust_mut().view.themes.as_mut().and_then(|l| l.rows.iter_mut().find(|r| r.id == id)) {
                    row.checked = checked;
                }
                model.shown(false);
            });
        });
    }

    /// Steps an active ES-DE theme choice off the GUI thread on Settings -> Library -> Themes (#61).
    pub(super) fn step_theme_choice(mut self: Pin<&mut Self>, index: usize, by: i32) {
        let Some((root, mut choice)) = self.view.themes.as_ref().and_then(|l| l.esde.as_ref()).and_then(|e| Some((e.root.clone(), e.choices.get(index)?.clone()))) else {
            return;
        };
        let value = choice.step(by).to_owned();
        let (was_reading, asked) = self.as_mut().begin_reread_guard();
        let write_gen = self.theme_write_gen.wrapping_add(1);
        self.as_mut().rust_mut().theme_write_gen = write_gen;
        let library = self.platform_library.to_string();
        let clients = self.clients.clone();
        let qt = self.qt_thread();
        self.clients.spawn(move || {
            let saved = clients
                .platform(&library)
                .and_then(|p| crate::clients::change_app_settings(&p, |settings| crate::themes::store_choice(settings, &root, choice.key, &value)));
            let _ = qt.queue(move |mut model| match saved {
                Ok(settings) => {
                    if model.theme_write_gen == write_gen {
                        if model.asked == asked {
                            let mut r = model.as_mut().rust_mut();
                            r.view.read.app = settings;
                            if let Some(esde) = r.view.themes.as_mut().and_then(|l| l.esde.as_mut()) {
                                if let Some(slot) = esde.choices.get_mut(index) {
                                    *slot = choice;
                                }
                            }
                            model.as_mut().shown(false);
                        }
                        model.as_mut().theme_restyled(true);
                    }
                    let _ = model.finish_async_save(was_reading, asked);
                }
                Err(words) => {
                    model.as_mut().end_reread_guard_err(was_reading, asked);
                    model.said(format!("The choice could not be stored: {words}"));
                }
            });
        });
    }

    /// Reads live ScreenScraper account, queue, run and quota state off the GUI thread (#62).
    pub(super) fn refresh_scrape(mut self: Pin<&mut Self>) {
        let asked = self.scrape_asked.wrapping_add(1);
        self.as_mut().rust_mut().scrape_asked = asked;
        let library = self.platform_library.to_string();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-cfg-work", "settings-worker:scrape-snap", emusen_platform_client::diag::ThreadRole::ConfigWorker, move || {
            let snap = ClientSettings::open(&library).map(|s| s.scrape_snapshot());
            let _ = qt.queue(move |mut model| {
                if model.scrape_asked != asked {
                    return;
                }
                match snap {
                    Ok(snap) => {
                        let mut r = model.as_mut().rust_mut();
                        let (note, pending) = (r.view.scrape.status_note.clone(), r.view.scrape.pending_user.clone());
                        r.view.scrape = snap;
                        r.view.scrape.status_note = note;
                        r.view.scrape.pending_user = pending;
                        model.shown(false);
                    }
                    Err(words) => model.said(format!("The scraping settings could not be read: {words}")),
                }
            });
        });
    }

    /// Spawns a background ScreenScraper operation and merges its refreshed snapshot back onto the model (#62).
    pub(super) fn run_scrape_task(
        mut self: Pin<&mut Self>,
        checking: bool,
        clear_said: bool,
        work: impl FnOnce(&ClientSettings) -> Result<Option<String>, String> + Send + 'static,
    ) {
        let asked = self.scrape_asked.wrapping_add(1);
        self.as_mut().rust_mut().scrape_asked = asked;
        let library = self.platform_library.to_string();
        let qt = self.qt_thread();
        if checking {
            self.as_mut().rust_mut().view.scrape.status_note = "Checking account…".to_owned();
            self.as_mut().shown(false);
        }
        emusen_platform_client::diag::spawn_comm("emu-cfg-work", "settings-worker:scrape-task", emusen_platform_client::diag::ThreadRole::ConfigWorker, move || {
            let answer = ClientSettings::open(&library).and_then(|s| Ok((work(&s), s.scrape_snapshot())));
            let _ = qt.queue(move |mut model| {
                if model.scrape_asked != asked {
                    return;
                }
                match answer {
                    Ok((Ok(note), snap)) => {
                        let mut r = model.as_mut().rust_mut();
                        let pending = r.view.scrape.pending_user.clone();
                        r.view.scrape = snap;
                        r.view.scrape.pending_user = pending;
                        if let Some(said) = note {
                            r.view.scrape.status_note = said;
                        }
                        if clear_said {
                            model.as_mut().said(String::new());
                        }
                    }
                    Ok((Err(why), snap)) => {
                        let mut r = model.as_mut().rust_mut();
                        let pending = r.view.scrape.pending_user.clone();
                        r.view.scrape = snap;
                        r.view.scrape.pending_user = pending;
                        r.view.scrape.status_note = why;
                    }
                    Err(why) => model.as_mut().rust_mut().view.scrape.status_note = why,
                }
                model.shown(false);
            });
        });
    }

    /// Signs into a ScreenScraper account off the GUI thread (#62).
    pub(super) fn scrape_sign_in(self: Pin<&mut Self>, user: String, password: String) {
        self.run_scrape_task(true, true, move |s| s.scrape_sign_in(&user, &password).map(|val| scrape_account_note(&val, "Could not sign in.")));
    }

    /// Signs out of the saved ScreenScraper account off the GUI thread (#62).
    pub(super) fn scrape_sign_out(self: Pin<&mut Self>) {
        self.run_scrape_task(false, true, |s| s.scrape_sign_out().map(|_| None));
    }

    /// Re-verifies the saved ScreenScraper account off the GUI thread (#62).
    pub(super) fn scrape_check(self: Pin<&mut Self>) {
        self.run_scrape_task(true, false, |s| s.scrape_check().map(|val| scrape_account_note(&val, "Could not verify account.")));
    }

    /// Resumes queued games from a stopped scrape run off the GUI thread (#62).
    pub(super) fn scrape_resume(self: Pin<&mut Self>) {
        let app = self.view.read.app.clone();
        self.run_scrape_task(false, false, move |s| s.scrape_resume(&app).map(|_| None));
    }

    /// Cancels an active scrape run off the GUI thread (#62).
    pub(super) fn scrape_cancel(self: Pin<&mut Self>) {
        self.run_scrape_task(false, false, |s| s.scrape_cancel().map(|_| None));
    }

}

/// Formats a non-signed-in ScreenScraper account response into a UI status note (#62).
fn scrape_account_note(val: &serde_json::Value, fallback: &str) -> Option<String> {
    if val["result"].as_str() == Some("signed_in") {
        return None;
    }
    Some(val["said"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| val["result"].as_str().unwrap_or(fallback)).to_owned())
}
