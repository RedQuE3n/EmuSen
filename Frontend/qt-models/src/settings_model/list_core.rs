use super::qobject;
use super::state::list;
use crate::consoles_source::ScriptedConsoles;
use crate::help_model::shown_screen;
use crate::settings::{self, Model, Outcome, SettingsView};
use crate::settings_source::ClientSettings;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QModelIndex, QString, QVector};
use emusen_platform_client::galaxia::consts::{FILE_GRAPHICS, FILE_SETTINGS, MODEL_APP_SETTINGS, MODEL_GRAPHICS_CONFIG};

impl qobject::SettingsModel {
    pub fn refresh(self: Pin<&mut Self>) {
        self.refresh_inner(true);
    }

    pub(super) fn begin_reread_guard(mut self: Pin<&mut Self>) -> (bool, u64) {
        let was_reading = self.reading;
        let asked = if was_reading {
            let next = self.asked.wrapping_add(1);
            let mut r = self.as_mut().rust_mut();
            r.asked = next;
            r.reread_pending += 1;
            next
        } else {
            self.asked
        };
        (was_reading, asked)
    }

    pub(super) fn finish_async_save(mut self: Pin<&mut Self>, was_reading: bool, asked: u64) -> bool {
        if was_reading {
            let mut r = self.as_mut().rust_mut();
            r.reread_pending = r.reread_pending.saturating_sub(1);
        }
        if self.open {
            self.as_mut().rust_mut().saved_since_open = true;
        } else {
            self.as_mut().rust_mut().saved_since_open = false;
            self.as_mut().saved();
        }
        if (was_reading && self.asked == asked) || self.read_in_flight > 0 {
            self.refresh();
            true
        } else {
            false
        }
    }

    pub(super) fn end_reread_guard_err(mut self: Pin<&mut Self>, was_reading: bool, asked: u64) {
        if was_reading {
            let mut r = self.as_mut().rust_mut();
            r.reread_pending = r.reread_pending.saturating_sub(1);
            if r.asked == asked && r.read_in_flight == 0 && r.reread_pending == 0 {
                r.reading = false;
            }
        }
    }

    pub(super) fn refresh_inner(mut self: Pin<&mut Self>, clear_said: bool) {
        let library = self.platform_library.to_string();
        if library.is_empty() {
            let mut r = self.as_mut().rust_mut();
            if r.read_in_flight == 0 && r.reread_pending == 0 {
                r.reading = false;
            }
            return;
        }
        let asked = self.asked.wrapping_add(1);
        {
            let mut r = self.as_mut().rust_mut();
            r.asked = asked;
            r.reading = true;
            r.read_in_flight += 1;
        }
        // Cleared at the start of each attempt, so the same failure twice is said twice (EmuSen_Qt.md §7.9).
        if clear_said {
            self.as_mut().said(String::new());
        }
        let thread = self.qt_thread();
        let clients = self.clients.clone();
        let (cores, world) = (self.cores.to_string(), self.world.to_string());
        let (open, world_empty) = (self.open, world.is_empty());
        let pack_commit_gen = self.shaders_pack_commit_gen;
        let manifests: Vec<String> = self.built_ins.iter().map(|m| m.to_string()).collect();
        let board_snap = self.shaders_state.clone();
        self.clients.spawn(move || {
            let read = ClientSettings::open(&library).and_then(|source| {
                let mut read = settings::read_with(&source, open)?;
                read.consoles = if world.is_empty() {
                    crate::consoles::read(&clients.consoles(&library, &cores, true)?)?
                } else {
                    let scripted = ScriptedConsoles::open(&world)?;
                    if let Some(outputs) = scripted.outputs() {
                        read.outputs = outputs;
                    }
                    crate::consoles::read(&scripted)?
                };
                let names: Vec<&str> = read.consoles.consoles.iter().map(|c| c.console.as_str()).collect();
                read.bindings = source.bindings(&names)?;
                let store = source.themes_store();
                let built_ins: Vec<(&str, &str)> = crate::themes::BUILT_IN.iter().copied().zip(manifests.iter().map(String::as_str)).collect();
                let listing = crate::themes::listing(&read.app, store.as_deref(), &built_ins);
                let scrape = source.scrape_snapshot();
                let shader_data = if let Some(board) = board_snap.as_ref() {
                    let mut tmp = SettingsView::new();
                    tmp.read = read.clone();
                    let platform = clients.platform(&library).ok();
                    Some(crate::settings_shaders::ShadersBoard::collect_open_data(platform.as_deref(), &tmp, board, true))
                } else {
                    None
                };
                Ok((read, source.chooser()?, listing, scrape, shader_data))
            });
            let _ = thread.queue(move |mut model| {
                {
                    let mut r = model.as_mut().rust_mut();
                    r.read_in_flight = r.read_in_flight.saturating_sub(1);
                    if r.asked != asked {
                        if r.read_in_flight == 0 && r.reread_pending == 0 {
                            r.reading = false;
                        }
                        return;
                    }
                    r.reading = r.read_in_flight > 0 || r.reread_pending > 0;
                    if r.shaders_pack_commit_gen != pack_commit_gen {
                        drop(r);
                        model.as_mut().refresh_inner(false);
                        return;
                    }
                }
                let mut persist_favs = None;
                let mut cleared_loading = false;
                match read {
                    Ok((read, chooser, mut listing, scrape, shader_data)) => {
                        if let Some(prev) = model.view.themes.as_ref() {
                            for row in &mut listing.rows {
                                if let Some(before) = prev.rows.iter().find(|r| r.id == row.id && r.kind == row.kind && row.checked == crate::themes::Checked::Not) {
                                    row.checked = before.checked.clone();
                                }
                            }
                        }
                        let mut r = model.as_mut().rust_mut();
                        let (note, pending) = (r.view.scrape.status_note.clone(), r.view.scrape.pending_user.clone());
                        let prev_outputs = std::mem::take(&mut r.view.read.outputs);
                        r.view.read = read;
                        if !open && world_empty {
                            r.view.read.outputs = prev_outputs;
                        }
                        r.view.chooser = Some(chooser);
                        r.view.themes = Some(listing);
                        r.view.scrape = scrape;
                        r.view.scrape.status_note = note;
                        r.view.scrape.pending_user = pending;
                        if let Some(data) = shader_data {
                            if let Some(mut board) = r.shaders_state.take() {
                                persist_favs = board.apply_open_data(data, &r.view);
                                r.shaders_state = Some(board);
                                cleared_loading = r.shaders_loading;
                                r.shaders_loading = false;
                            }
                        }
                        if clear_said {
                            model.as_mut().said(String::new());
                        }
                    }
                    Err(words) => model.as_mut().said(format!("The settings could not be read: {words}")),
                }
                model.as_mut().applied();
                model.as_mut().shown(false);
                if model.shaders_state.is_some() {
                    let changed = model.as_mut().sync_shaders_view_changed();
                    if cleared_loading && !changed {
                        model.as_mut().shaders_changed();
                    }
                    if model.shaders_shown {
                        model.as_mut().sync_shaders_preview(false);
                    }
                }
                if let Some(favs) = persist_favs {
                    model.as_mut().spawn_save_favourites(favs);
                }
            });
        });
    }

    pub fn step(mut self: Pin<&mut Self>, row: i32, by: i32) -> bool {
        let outcome = self.as_mut().rust_mut().view.step(row.max(0) as usize, by);
        self.outcome(outcome)
    }

    /// X on a row, a theme's `Actions.act("default")`: its value back to its default; whether it did anything.
    pub fn to_default(mut self: Pin<&mut Self>, row: i32) -> bool {
        let outcome = self.as_mut().rust_mut().view.to_default(row.max(0) as usize);
        self.outcome(outcome)
    }

    /// Y on Consoles: toggles the has-games filter and resets focus to the first row (board #27).
    pub fn toggle_consoles_with_games(mut self: Pin<&mut Self>) -> bool {
        if !self.as_mut().rust_mut().view.toggle_consoles_with_games() {
            return false;
        }
        self.shown(true);
        true
    }

    /// LT/RT on Consoles: jumps focus to the first console of the previous or next starting letter (board #27).
    pub fn jump_console_letter(self: Pin<&mut Self>, by: i32) -> bool {
        let Some(to) = self.view.jump_console_letter(self.focused.max(0) as usize, by) else { return false };
        self.set_focused(to as i32);
        true
    }

    pub fn choose(mut self: Pin<&mut Self>, row: i32) -> bool {
        let index = row.max(0) as usize;
        if self.themed_settings && self.eclipse_shaders && self.view.is_shaders_door(index) {
            self.open_shaders_board(index);
            return true;
        }
        let outcome = self.as_mut().rust_mut().view.choose(index);
        if self.view.listening_pad() {
            self.as_mut().snapshot_pressed();
        }
        self.outcome(outcome)
    }

    pub fn slide(mut self: Pin<&mut Self>, row: i32, amount: f64) -> bool {
        let outcome = self.as_mut().rust_mut().view.slide(row.max(0) as usize, amount);
        self.outcome(outcome)
    }

    pub fn back(mut self: Pin<&mut Self>) -> bool {
        if self.shaders_shown && self.shaders_state.is_some() {
            self.close_shaders_to_display();
            return true;
        }
        if self.saves_shown && self.as_mut().rust_mut().view.close_saves_workbench() {
            self.as_mut().shown(true);
            return true;
        }
        if self.as_mut().rust_mut().view.back_taken() {
            self.shown(false);
            return true;
        }
        match self.as_mut().rust_mut().view.back() {
            Some(row) => {
                if self.shaders_state.as_ref().is_some_and(|b| b.return_params) {
                    if let Some(mut board) = self.as_mut().rust_mut().shaders_state.take() {
                        board.return_params = false;
                        board.confirm_remove = false;
                        board.sync_preview_stored_in_memory(&self.view);
                        self.as_mut().rust_mut().shaders_state = Some(board);
                    }
                    self.as_mut().sync_shaders_view();
                    self.as_mut().maybe_fetch_shaders_meta();
                    self.sync_shaders_preview(true);
                    return true;
                }
                self.as_mut().shown(true);
                self.refocus(row as i32);
                true
            }
            None => {
                if self.bindings_shown {
                    self.as_mut().shown(true);
                }
                self.left();
                false
            }
        }
    }

    pub fn set_folder(mut self: Pin<&mut Self>, key: &QString, path: &QString) {
        if path.is_empty() {
            return;
        }
        let outcome = self.as_mut().rust_mut().view.set_folder(&key.to_string(), &path.to_string());
        self.outcome(outcome);
    }

    pub fn shoulder(mut self: Pin<&mut Self>, by: i32) -> bool {
        if self.view.binding_open() {
            let stepped = self.as_mut().rust_mut().view.binding_shoulder(by);
            if stepped {
                self.shown(false);
            }
            return stepped;
        }
        let stepped = self.as_mut().rust_mut().view.shoulder(by);
        if stepped {
            self.shown(true);
        }
        stepped
    }

    pub fn choose_inline_pill(mut self: Pin<&mut Self>, index: i32) -> bool {
        if index == 0 && matches!(self.view.page(), Some(crate::settings::Page::Console(_))) {
            return self.open_core_options();
        }
        let outcome = self.as_mut().rust_mut().view.handle_inline_pill(index);
        if outcome == Outcome::Shown {
            self.shown(true);
            return true;
        }
        self.outcome(outcome)
    }

    pub(super) fn read_if_named(self: Pin<&mut Self>) {
        if !self.platform_library.is_empty() {
            self.refresh();
        }
    }

    /// What a press did carried out; whether it did anything.
    pub(super) fn outcome(self: Pin<&mut Self>, outcome: Outcome) -> bool {
        let did = !matches!(outcome, Outcome::Nothing);
        self.carry(outcome);
        did
    }

    pub(super) fn carry(mut self: Pin<&mut Self>, outcome: Outcome) {
        if matches!(outcome, Outcome::Saved(..) | Outcome::Set { .. } | Outcome::NewCard(_)) {
            self.as_mut().said(String::new());
        }
        match outcome {
            Outcome::Nothing => {}
            Outcome::Saved(model, document) => {
                let (was_reading, asked) = self.as_mut().begin_reread_guard();
                self.as_mut().applied();
                self.as_mut().shown(false);
                let library = self.platform_library.to_string();
                let clients = self.clients.clone();
                let qt = self.qt_thread();
                self.clients.spawn(move || {
                    let saved = clients.platform(&library).and_then(|platform| {
                        let (file_const, schema) = match model {
                            Model::App => (FILE_SETTINGS, MODEL_APP_SETTINGS),
                            Model::Graphics => (FILE_GRAPHICS, MODEL_GRAPHICS_CONFIG),
                        };
                        let file = platform.file(file_const).map_err(|e| e.to_string())?;
                        let name = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| "missing settings file name".to_owned())?;
                        platform.model_save(schema, None, name, &document).map_err(|e| e.to_string())
                    });
                    let _ = qt.queue(move |mut model| match saved {
                        Ok(()) => {
                            let _ = model.finish_async_save(was_reading, asked);
                        }
                        Err(e) => {
                            if was_reading {
                                let mut r = model.as_mut().rust_mut();
                                r.reread_pending = r.reread_pending.saturating_sub(1);
                            }
                            model.as_mut().said(format!("The settings could not be saved: {e}"));
                            model.as_mut().refresh_inner(false);
                        }
                    });
                });
            }
            Outcome::Opened => self.shown(true),
            Outcome::Shown => self.shown(false),
            Outcome::TestCue(device) => {
                self.as_mut().test_cue_asked(QString::from(format!("Test cue played on {device} [Planned]")));
                self.shown(false);
            }
            Outcome::Door(name) => self.door(QString::from(name.as_str())),
            Outcome::OpenFolder(path) => self.open_folder(QString::from(path.as_str())),
            Outcome::ChooseFolder { key, start } => self.choose_folder(QString::from(key.as_str()), QString::from(start.as_str())),
            Outcome::Set { .. } if !self.world.is_empty() => {
                let page_changed = list(self.view.trail().into_iter()) != self.trail;
                self.shown(page_changed);
            }
            Outcome::NewCard(_) | Outcome::Cards { .. } if !self.world.is_empty() => self.shown(false),
            Outcome::Cards { op, args } => {
                let (library, cores) = (self.platform_library.to_string(), self.cores.to_string());
                let clients = self.clients.clone();
                let qt = self.qt_thread();
                self.clients.spawn(move || {
                    let (done, words) = match clients.consoles(&library, &cores, false) {
                        Ok(c) => c.cards_change(op, &args),
                        Err(e) => (false, e),
                    };
                    let _ = qt.queue(move |mut model| {
                        model.as_mut().rust_mut().view.cards_said(op, done, words);
                        model.as_mut().shown(true);
                        model.refresh();
                    });
                });
            }
            Outcome::Set { console, key, value } => {
                let page_changed = list(self.view.trail().into_iter()) != self.trail;
                self.as_mut().shown(page_changed);
                let (was_reading, asked) = self.as_mut().begin_reread_guard();
                let (library, cores) = (self.platform_library.to_string(), self.cores.to_string());
                let clients = self.clients.clone();
                let qt = self.qt_thread();
                let engine_change = key == crate::consoles::ENGINE_KEY;
                self.clients.spawn(move || {
                    let set = clients.consoles(&library, &cores, false).and_then(|c| c.set(&console, &key, value.as_deref()));
                    let _ = qt.queue(move |mut model| {
                        if was_reading {
                            let mut r = model.as_mut().rust_mut();
                            r.reread_pending = r.reread_pending.saturating_sub(1);
                        }
                        let failed = set.is_err();
                        model.as_mut().said(set.err().map(|e| format!("The console's setting could not be stored: {e}")).unwrap_or_default());
                        if failed || engine_change || model.reading || (was_reading && model.asked == asked) {
                            model.refresh_inner(!failed);
                        }
                    });
                });
            }
            Outcome::NewCard(path) => {
                let (library, cores) = (self.platform_library.to_string(), self.cores.to_string());
                let clients = self.clients.clone();
                let qt = self.qt_thread();
                self.clients.spawn(move || {
                    let made = clients.consoles(&library, &cores, false).and_then(|c| c.new_card(&path));
                    let _ = qt.queue(move |mut model| {
                        model.as_mut().said(made.err().map(|e| format!("The memory card could not be made: {e}")).unwrap_or_default());
                        model.refresh();
                    });
                });
            }
            Outcome::Reread => self.refresh(),
            Outcome::Lever { console, id, value } => self.lever(QString::from(console.as_str()), QString::from(id.as_str()), f64::from(value)),
            Outcome::Failed(words) => {
                self.as_mut().said(words);
                self.shown(false);
            }
            Outcome::Bindings(files) => {
                let page_changed = list(self.view.trail().into_iter()) != self.trail;
                self.as_mut().shown(page_changed);
                let library = self.platform_library.to_string();
                let bindings = self.view.read.bindings.clone();
                let qt = self.qt_thread();
                self.clients.spawn(move || {
                    let saved = ClientSettings::open(&library).and_then(|s| s.save_bindings(&bindings, &files));
                    let _ = qt.queue(move |mut model| {
                        // SAFETY: `game_pads` is `PadReader.gamePads` outliving SettingsModel.
                        if let Some(pads) = unsafe { emusen_qt_endymion::game::GamePads::at(model.game_pads) } {
                            pads.rebind();
                        }
                        model.as_mut().said(saved.err().map(|e| format!("The bindings could not be saved: {e}")).unwrap_or_default());
                        model.refresh();
                    });
                });
            }
            Outcome::Seat(ask) => {
                // SAFETY: the address is PadReader.gamePads, whose reader outlives the screens.
                if let Some(pads) = unsafe { emusen_qt_endymion::game::GamePads::at(self.game_pads) } {
                    pads.ask(ask);
                }
            }
            Outcome::Type { title, prompt, start, typed } => {
                let asked = {
                    let secret = matches!(typed, crate::settings_controllers::Typed::ScrapePassword);
                    let mut r = self.as_mut().rust_mut();
                    r.type_asked = r.type_asked.wrapping_add(1);
                    r.typed_for = Some(typed);
                    r.typing = true;
                    r.typing_secret = secret;
                    r.typing_title = QString::from(title.as_str());
                    r.typing_prompt = QString::from(prompt.as_str());
                    r.type_asked
                };
                self.as_mut().asked();
                let qt = self.qt_thread();
                let _ = qt.queue(move |model| {
                    if model.type_asked == asked && model.typing {
                        model.type_words(QString::from(start.as_str()));
                    }
                });
            }
            Outcome::UseTheme(id) => self.use_theme_in_settings(id),
            Outcome::ThemeCheck(id) => self.check_theme_in_settings(id),
            Outcome::ThemeStepChoice { choice, by } => self.step_theme_choice(choice, by),
            Outcome::ScrapeRefresh => self.refresh_scrape(),
            Outcome::ScrapeSignIn { user, password } => self.scrape_sign_in(user, password),
            Outcome::ScrapeSignOut => self.scrape_sign_out(),
            Outcome::ScrapeCheck => self.scrape_check(),
            Outcome::ScrapeResume => self.scrape_resume(),
            Outcome::ScrapeCancel => self.scrape_cancel(),
            Outcome::All(all) => {
                for one in all {
                    self.as_mut().outcome(one);
                }
            }
        }
    }

    pub(super) fn said(mut self: Pin<&mut Self>, words: String) {
        let words = QString::from(words.as_str());
        if self.problem != words {
            self.as_mut().rust_mut().problem = words;
            self.problem_changed();
        }
    }

    /// What the settings ask of the whole program, from the values read or changed.
    pub(super) fn applied(mut self: Pin<&mut Self>) {
        let (size, light, tone, reduced) = (
            QString::from(self.view.text_size().as_str()),
            self.view.light(),
            QString::from(self.view.appearance_tone()),
            self.view.reduced_motion(),
        );
        if self.text_size != size {
            self.as_mut().rust_mut().text_size = size;
            self.as_mut().text_size_changed();
        }
        if self.light != light {
            self.as_mut().rust_mut().light = light;
            self.as_mut().light_changed();
        }
        if self.appearance_tone != tone {
            self.as_mut().rust_mut().appearance_tone = tone;
            self.as_mut().appearance_tone_changed();
        }
        if self.reduced_motion != reduced {
            self.as_mut().rust_mut().reduced_motion = reduced;
            self.as_mut().reduced_motion_changed();
        }
        let (swap, notices, rumble) = (self.view.swap_buttons(), self.view.controller_notices(), self.view.rumble());
        let family = self.view.controller_family().map_or(-1, |f| emusen_kit_qt::kinds::family_of(f).repr);
        if self.swap_buttons != swap {
            self.as_mut().rust_mut().swap_buttons = swap;
            self.as_mut().swap_buttons_changed();
        }
        if self.controller_family != family {
            self.as_mut().rust_mut().controller_family = family;
            self.as_mut().controller_family_changed();
        }
        if self.controller_notices != notices {
            self.as_mut().rust_mut().controller_notices = notices;
            self.as_mut().controller_notices_changed();
        }
        if self.rumble != rumble {
            self.as_mut().rust_mut().rumble = rumble;
            self.as_mut().rumble_changed();
        }
        let play = self.view.play();
        let output = QString::from(&play.output);
        let now = (self.volume, &self.output, self.sync_to_display, self.pause_in_background, self.show_fps, self.show_status_text, self.show_status_bar);
        if now != (play.volume, &output, play.sync_to_display, play.pause_in_background, play.show_fps, play.show_status_text, play.show_status_bar) {
            let mut model = self.as_mut().rust_mut();
            (model.volume, model.output, model.sync_to_display, model.pause_in_background) = (play.volume, output, play.sync_to_display, play.pause_in_background);
            (model.show_fps, model.show_status_text, model.show_status_bar) = (play.show_fps, play.show_status_text, play.show_status_bar);
            self.as_mut().play_changed();
        }
        let volume = self.view.navigation_volume();
        if self.navigation_volume != volume {
            self.as_mut().rust_mut().navigation_volume = volume;
            self.as_mut().navigation_volume_changed();
        }
        if let Some(hours) = self.view.play_hours().filter(|h| *h != self.play_hours) {
            self.as_mut().rust_mut().play_hours = hours;
            self.as_mut().play_hours_changed();
        }
        let chords = self.view.guide_chords(self.game_mode);
        if self.guide_chords != chords {
            self.as_mut().rust_mut().guide_chords = chords;
            self.as_mut().guide_chords_changed();
        }
        self.as_mut().settle_pads();
        if !self.ready {
            self.as_mut().rust_mut().ready = true;
            self.ready_changed();
        }
    }


    /// The rows read again from the view: in place where the same rows stand, so a stepped value keeps its delegate, else reset with the focus on the first row.
    pub(super) fn shown(mut self: Pin<&mut Self>, turned: bool) {
        let rows = self.view.rows();
        let same = !turned && rows.len() == self.rows.len() && rows.iter().zip(&self.rows).all(|(a, b)| a.id == b.id);
        if same {
            self.as_mut().rust_mut().rows = rows;
            let count = self.rows.len() as i32;
            if count > 0 {
                let (first, last) = (self.index(0, 0, &QModelIndex::default()), self.index(count - 1, 0, &QModelIndex::default()));
                self.as_mut().data_changed(&first, &last, &QVector::<i32>::default());
            }
        } else if !turned {
            self.as_mut().replace_rows(rows);
        } else {
            // The rows go and the new ones come as a removal and an insertion, not a reset: a reset cancels a delegate the view is still making past the new count, which Qt logs as "index out range" (EmuSen_Qt.md §7.7).
            let root = QModelIndex::default();
            let (old, new) = (self.rows.len() as i32, rows.len() as i32);
            if old > 0 {
                self.as_mut().begin_remove_rows(&root, 0, old - 1);
                self.as_mut().rust_mut().rows.clear();
                self.as_mut().end_remove_rows();
            }
            if new > 0 {
                self.as_mut().begin_insert_rows(&root, 0, new - 1);
                self.as_mut().rust_mut().rows = rows;
                self.as_mut().end_insert_rows();
            }
            if self.focused != 0 {
                self.as_mut().rust_mut().focused = 0;
                self.as_mut().focused_changed();
            }
        }
        let focused = self.focused.max(0) as usize;
        self.as_mut().rust_mut().view.focused_row = focused;
        let trail = list(self.view.trail().into_iter());
        if self.trail != trail {
            self.as_mut().rust_mut().trail = trail;
            self.as_mut().trail_changed();
        }
        let help = shown_screen(self.view.help());
        if self.help != help {
            self.as_mut().rust_mut().help = help;
            self.as_mut().help_changed();
        }
        self.as_mut().draw();
        self.as_mut().sync_saves_view();
        self.pane();
    }


    /// The same page's rows grown or shrunk under the focus (a crop's edges, a read or facts landing): only the rows that differ go and come, every other row keeps its delegate, and the focus stays on its row (EmuSen_Qt.md §7.7.E).
    pub(super) fn replace_rows(mut self: Pin<&mut Self>, rows: Vec<settings::Row>) {
        let root = QModelIndex::default();
        let (old, new) = (self.rows.len(), rows.len());
        let head = self.rows.iter().zip(&rows).take_while(|(a, b)| a.id == b.id).count();
        let tail = self.rows.iter().rev().zip(rows.iter().rev()).take(old.min(new) - head).take_while(|(a, b)| a.id == b.id).count();
        let focused = usize::try_from(self.focused).ok().filter(|&f| f < old);
        let to = focused
            .and_then(|f| rows.iter().position(|r| r.id == self.rows[f].id))
            .or_else(|| focused.map(|f| f.min(new.saturating_sub(1))))
            .unwrap_or(0);
        if old - tail > head {
            self.as_mut().begin_remove_rows(&root, head as i32, (old - tail - 1) as i32);
            self.as_mut().rust_mut().rows.drain(head..old - tail);
            self.as_mut().end_remove_rows();
        }
        if new - tail > head {
            self.as_mut().begin_insert_rows(&root, head as i32, (new - tail - 1) as i32);
            let came: Vec<settings::Row> = rows[head..new - tail].to_vec();
            self.as_mut().rust_mut().rows.splice(head..head, came);
            self.as_mut().end_insert_rows();
        }
        self.as_mut().rust_mut().rows = rows;
        if new > 0 {
            let (first, last) = (self.index(0, 0, &QModelIndex::default()), self.index(new as i32 - 1, 0, &QModelIndex::default()));
            self.as_mut().data_changed(&first, &last, &QVector::<i32>::default());
        }
        self.refocus(to as i32);
    }


    pub fn open_console(mut self: Pin<&mut Self>, console: &QString) -> bool {
        if self.view.running_row(&console.to_string()).is_none() {
            return false;
        }
        // The strip's section first, whose change closes every page, then the console's page over it.
        let section = self.view.section_of("consoles") as i32;
        self.as_mut().set_section(section);
        let opened = self.as_mut().rust_mut().view.open_console(&console.to_string());
        self.draw();
        opened
    }

    pub fn open_core_options(self: Pin<&mut Self>) -> bool {
        let Some((console, core)) = self.view.active_console_core(self.focused.max(0) as usize) else {
            return false;
        };
        self.core_options_asked(QString::from(console.as_str()), QString::from(core.as_str()));
        true
    }

    /// The focused row's pane.
    pub(super) fn pane(mut self: Pin<&mut Self>) {
        let pane = self.view.pane(self.focused.max(0) as usize);
        let sentence = QString::from(pane.sentence.as_str());
        if self.sentence != sentence {
            self.as_mut().rust_mut().sentence = sentence;
            self.as_mut().sentence_changed();
        }
        // The kit's Tones are numbered in the order tools::Tone lists them.
        let tones: Vec<i32> = pane.tones.iter().map(|t| *t as i32).collect();
        let sentence_tone = tones.first().copied().unwrap_or(0);
        if self.sentence_tone != sentence_tone {
            self.as_mut().rust_mut().sentence_tone = sentence_tone;
            self.as_mut().sentence_tone_changed();
        }
        // The lines' tones before the lines, so the delegates the new lines make read theirs.
        let line_tones: Vec<i32> = tones.iter().skip(1).copied().collect();
        let lines_changed = self.line_tones != line_tones;
        self.as_mut().rust_mut().line_tones = line_tones;
        let lines = list(pane.lines.into_iter());
        if self.pane_lines != lines || lines_changed {
            self.as_mut().rust_mut().pane_lines = lines;
            self.as_mut().pane_lines_changed();
        }
        let muted = list(pane.muted.into_iter());
        if self.pane_muted != muted {
            self.as_mut().rust_mut().pane_muted = muted;
            self.as_mut().pane_muted_changed();
        }
        let preview = pane.preview.number();
        if self.preview != preview {
            self.as_mut().rust_mut().preview = preview;
            self.as_mut().preview_changed();
        }
        let caption = QString::from(pane.caption.as_str());
        if self.caption != caption {
            self.as_mut().rust_mut().caption = caption;
            self.as_mut().caption_changed();
        }
        if self.meter != pane.meter {
            self.as_mut().rust_mut().meter = pane.meter;
            self.as_mut().meter_changed();
        }
        let samples = list(pane.samples.iter().map(|(s, _)| s.clone()));
        let scales: Vec<f64> = pane.samples.iter().map(|(_, scale)| *scale).collect();
        if self.samples != samples || self.sample_scales != scales {
            // The scales first, so the delegates the new samples make read theirs.
            self.as_mut().rust_mut().sample_scales = scales;
            self.as_mut().rust_mut().samples = samples;
            self.as_mut().samples_changed();
        }
    }
}
