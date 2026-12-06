use super::qobject;
use crate::eclipse_list_model::json_to_variant;
use crate::settings::{Outcome, SettingsView};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QString, QVariant};
use std::sync::atomic::Ordering;

impl qobject::SettingsModel {
    pub(crate) fn open_shaders_board(mut self: Pin<&mut Self>, return_row: usize) {
        let mut board = crate::settings_shaders::ShadersBoard::open_immediate(&self.view, return_row);
        let has_lib = !self.platform_library.is_empty();
        board.favourites_loaded = !has_lib;
        let gen = self.shaders_open_gen.wrapping_add(1);
        let loading_changed = {
            let mut r = self.as_mut().rust_mut();
            let changed = r.shaders_loading != has_lib;
            r.shaders_open_gen = gen;
            r.shaders_loading = has_lib;
            r.shaders_state = Some(board);
            changed
        };
        let view_changed = self.as_mut().sync_shaders_view_changed();
        if loading_changed && !view_changed {
            self.as_mut().shaders_changed();
        }
        self.as_mut().spawn_shaders_open(gen, true);
    }

    pub(super) fn spawn_shaders_open(mut self: Pin<&mut Self>, open_gen: u64, include_scan: bool) {
        let library = self.platform_library.to_string();
        if library.is_empty() {
            return;
        }
        let Some(board) = self.shaders_state.clone() else { return };
        let view = self.view.clone();
        let meta_gen = self.shaders_meta_gen.wrapping_add(1);
        self.as_mut().rust_mut().shaders_meta_gen = meta_gen;
        let clients = self.clients.clone();
        let qt = self.qt_thread();
        self.clients.spawn(move || {
            let loaded = clients
                .platform(&library)
                .map(|p| crate::settings_shaders::ShadersBoard::collect_open_data(Some(&p), &view, &board, include_scan));
            let _ = qt.queue(move |mut model| {
                if model.shaders_open_gen != open_gen || (!include_scan && model.shaders_meta_gen != meta_gen) {
                    return;
                }
                let data = match loaded {
                    Ok(d) => d,
                    Err(words) => {
                        if include_scan && model.shaders_loading {
                            model.as_mut().rust_mut().shaders_loading = false;
                            model.as_mut().shaders_changed();
                        }
                        model.said(format!("The shader presets could not be read: {words}"));
                        return;
                    }
                };
                let (took, persist_favs, cleared_loading) = {
                    let mut r = model.as_mut().rust_mut();
                    let cleared = if include_scan {
                        let was = r.shaders_loading;
                        r.shaders_loading = false;
                        was
                    } else {
                        false
                    };
                    if let Some(mut b) = r.shaders_state.take() {
                        let persist = b.apply_open_data(data, &r.view);
                        r.shaders_state = Some(b);
                        (true, persist, cleared)
                    } else {
                        (false, None, cleared)
                    }
                };
                if took {
                    let view_changed = model.as_mut().sync_shaders_view_changed();
                    if cleared_loading && !view_changed {
                        model.as_mut().shaders_changed();
                    }
                    if model.shaders_shown {
                        model.as_mut().sync_shaders_preview(false);
                    }
                } else if cleared_loading {
                    model.as_mut().shaders_changed();
                }
                if let Some(favs) = persist_favs {
                    model.as_mut().spawn_save_favourites(favs);
                }
            });
        });
    }

    pub(super) fn spawn_save_favourites(self: Pin<&mut Self>, favs: Vec<String>) {
        let library = self.platform_library.to_string();
        if library.is_empty() {
            return;
        }
        let clients = self.clients.clone();
        let qt = self.qt_thread();
        self.clients.spawn(move || {
            let saved = clients.platform(&library).and_then(|p| crate::settings_shaders::save_favourites_on(&p, &favs));
            if let Err(words) = saved {
                let _ = qt.queue(move |model| model.said(format!("The shader favourites could not be saved: {words}")));
            }
        });
    }

    pub(super) fn maybe_fetch_shaders_meta(self: Pin<&mut Self>) {
        let open_gen = self.shaders_open_gen;
        if self.shaders_state.as_ref().is_some_and(|b| b.needs_visible_meta(&self.view)) {
            self.spawn_shaders_open(open_gen, false);
        }
    }

    /// Rewinds any subpage, moves to `section`, and returns the index of `row_id` if present.
    pub(crate) fn focus_section_row(mut self: Pin<&mut Self>, section: i32, row_id: &str) -> Option<usize> {
        while !self.trail().is_empty() && self.as_mut().back() {}
        self.as_mut().set_section(section);
        self.shown_rows().iter().position(|r| r.id == row_id)
    }

    /// Opens `ShaderConsoles` directly (used by Tools -> Shaders on Reference UI).
    pub(crate) fn open_shader_consoles(mut self: Pin<&mut Self>, levers: bool) {
        let outcome = self.as_mut().rust_mut().view.open_shader_consoles(levers);
        let disp_sec = self.view.section_of("display") as i32;
        if self.section != disp_sec {
            self.as_mut().rust_mut().section = disp_sec;
            self.as_mut().section_changed();
        }
        self.outcome(outcome);
    }

    /// Opens the Eclipse #20 Shaders board directly from Tools -> Shaders or Desktop Settings.
    pub fn open_shaders_door(self: Pin<&mut Self>) {
        self.open_shaders_board(0);
    }

    pub(super) fn close_shaders_state(mut self: Pin<&mut Self>) {
        let had = self.shaders_state.is_some() || self.shaders_shown || self.shaders_loading || self.shader_preview_feed != 0;
        {
            let mut r = self.as_mut().rust_mut();
            r.shaders_open_gen = r.shaders_open_gen.wrapping_add(1);
            r.shaders_pack_gen = r.shaders_pack_gen.wrapping_add(1);
            if let Some(job) = r.shaders_pack_job.as_ref() {
                job.cancelled.store(true, Ordering::Release);
                job.download.cancel();
            }
            r.shaders_state = None;
            r.shaders_shown = false;
            r.shaders_loading = false;
            r.shader_preview.release();
            r.shader_preview_feed = 0;
            r.shader_preview_pending = false;
            r.shaders_board = QString::from("{}");
            r.shaders_help = QString::from("[]");
            r.shaders_presets_json = QString::from("[]");
            r.shaders_categories_json = QString::from("[]");
            r.shaders_sliders_json = QString::from("[]");
            r.shaders_meta_json.clear();
            r.shaders_meta = QVariant::default();
            r.shaders_counter = QString::default();
        }
        if had {
            self.as_mut().shaders_lists_changed();
            self.as_mut().shaders_scalar_changed();
            self.as_mut().shaders_changed();
            self.as_mut().shader_preview_changed();
        }
    }

    pub(super) fn close_shaders_to_display(mut self: Pin<&mut Self>) {
        let return_row = self.shaders_state.as_ref().map(|b| b.return_row);
        self.as_mut().close_shaders_state();
        if let Some(row) = return_row {
            self.refocus(row as i32);
        }
    }

    pub(super) fn sync_shaders_scalars(mut self: Pin<&mut Self>) {
        let Some(board) = self.shaders_state.as_ref() else { return };
        let (split, comparing, zone, preset, slider, confirm, src, cat) = (
            board.split,
            board.comparing,
            board.focus_zone as i32,
            board.focused_preset as i32,
            board.focused_slider as i32,
            board.confirm_remove,
            board.source as i32,
            board.category as i32,
        );
        let changed = (self.shaders_split - split).abs() > 1e-6
            || self.shaders_comparing != comparing
            || self.shaders_focus_zone != zone
            || self.shaders_focused_preset != preset
            || self.shaders_focused_slider != slider
            || self.shaders_confirm_open != confirm
            || self.shaders_source_idx != src
            || self.shaders_category_idx != cat;
        if changed {
            let mut r = self.as_mut().rust_mut();
            r.shaders_split = split;
            r.shaders_comparing = comparing;
            r.shaders_focus_zone = zone;
            r.shaders_focused_preset = preset;
            r.shaders_focused_slider = slider;
            r.shaders_confirm_open = confirm;
            r.shaders_source_idx = src;
            r.shaders_category_idx = cat;
            self.as_mut().shaders_scalar_changed();
        }
    }

    pub(super) fn sync_shaders_view(self: Pin<&mut Self>) {
        let _ = self.sync_shaders_view_changed();
    }

    pub(super) fn sync_shaders_view_changed(mut self: Pin<&mut Self>) -> bool {
        let (shown, parts, board_ref) = {
            let mut r = self.as_mut().rust_mut();
            let Some(board) = r.shaders_state.take() else {
                r.shaders_shown = false;
                r.shaders_board = QString::from("{}");
                r.shaders_help = QString::from("[]");
                return false;
            };
            let shown = !board.return_params;
            let parts = board.to_parts_in_memory(&r.view, board.comparing, true);
            let scalar_snap = (
                board.split,
                board.comparing,
                board.focus_zone as i32,
                board.focused_preset as i32,
                board.focused_slider as i32,
                board.confirm_remove,
                board.source as i32,
                board.category as i32,
            );
            r.shaders_state = Some(board);
            (shown, parts, scalar_snap)
        };
        let help = parts.meta["footerHelp"].to_string();
        let meta_str = parts.meta.to_string();
        let board_str = parts.board.to_string();
        let counter_str = parts.board["counter"].as_str().unwrap_or("0 of 0").to_owned();

        let (presets_q, cats_q, sliders_q, board_q, help_q, counter_q) = (
            QString::from(parts.presets_json.as_str()),
            QString::from(parts.categories_json.as_str()),
            QString::from(parts.sliders_json.as_str()),
            QString::from(board_str.as_str()),
            QString::from(help.as_str()),
            QString::from(counter_str.as_str()),
        );
        let lists_changed = self.shaders_presets_json != presets_q || self.shaders_categories_json != cats_q || self.shaders_sliders_json != sliders_q;
        let scalars_changed = (self.shaders_split - board_ref.0).abs() > 1e-6
            || self.shaders_comparing != board_ref.1
            || self.shaders_focus_zone != board_ref.2
            || self.shaders_focused_preset != board_ref.3
            || self.shaders_focused_slider != board_ref.4
            || self.shaders_confirm_open != board_ref.5
            || self.shaders_source_idx != board_ref.6
            || self.shaders_category_idx != board_ref.7
            || self.shaders_counter != counter_q;
        let meta_dirty = self.shaders_meta_json != meta_str;
        let view_changed = self.shaders_shown != shown || self.shaders_board != board_q || self.shaders_help != help_q || meta_dirty;

        if lists_changed {
            let mut r = self.as_mut().rust_mut();
            r.shaders_presets_json = presets_q;
            r.shaders_categories_json = cats_q;
            r.shaders_sliders_json = sliders_q;
            self.as_mut().shaders_lists_changed();
        }
        if scalars_changed {
            let mut r = self.as_mut().rust_mut();
            (r.shaders_split, r.shaders_comparing, r.shaders_focus_zone, r.shaders_focused_preset, r.shaders_focused_slider) =
                (board_ref.0, board_ref.1, board_ref.2, board_ref.3, board_ref.4);
            (r.shaders_confirm_open, r.shaders_source_idx, r.shaders_category_idx, r.shaders_counter) =
                (board_ref.5, board_ref.6, board_ref.7, counter_q);
            self.as_mut().shaders_scalar_changed();
        }
        if view_changed {
            let next_meta = if meta_dirty { Some(json_to_variant(&meta_str)) } else { None };
            let mut r = self.as_mut().rust_mut();
            r.shaders_shown = shown;
            r.shaders_board = board_q;
            r.shaders_help = help_q;
            if let Some(m) = next_meta {
                r.shaders_meta_json = meta_str;
                r.shaders_meta = m;
            }
            self.as_mut().shaders_changed();
        }
        view_changed
    }

    pub(super) fn sync_shaders_preview(mut self: Pin<&mut Self>, immediate: bool) {
        let library = self.platform_library.to_string();
        let target = {
            let r = self.as_mut().rust_mut();
            let Some(board) = r.shaders_state.as_ref() else { return };
            board.preview_target_in_memory(&r.view)
        };
        let platform = if immediate && !library.is_empty() { self.clients.platform(&library).ok() } else { None };
        let (scheduled, committed, feed_addr, src, pending) = {
            let mut r = self.as_mut().rust_mut();
            let scheduled = r.shader_preview.schedule(target);
            let committed = if immediate && (scheduled || r.shader_preview.has_pending()) {
                r.shader_preview.commit_with_platform(platform.as_deref())
            } else {
                false
            };
            let feed_addr = r.shader_preview.feed_address();
            let src = QString::from(r.shader_preview.unfiltered_url());
            let pending = r.shader_preview.has_pending();
            (scheduled, committed, feed_addr, src, pending)
        };
        let props_changed = self.shader_preview_feed != feed_addr || self.shader_preview_source != src || self.shader_preview_pending != pending;
        if props_changed {
            let mut r = self.as_mut().rust_mut();
            r.shader_preview_feed = feed_addr;
            r.shader_preview_source = src;
            r.shader_preview_pending = pending;
            self.as_mut().shader_preview_changed();
        }
        if !immediate && scheduled {
            self.as_mut().shaders_preview_debounce();
        }
        if committed {
            self.as_mut().shader_preview_ready();
        }
    }

    pub(super) fn mutate_shaders(mut self: Pin<&mut Self>, immediate: bool, f: impl FnOnce(&mut crate::settings_shaders::ShadersBoard, &mut SettingsView, &str) -> crate::settings_shaders::ShadersOutcome) {
        let library = self.platform_library.to_string();
        let outcome = {
            let mut r = self.as_mut().rust_mut();
            let Some(mut board) = r.shaders_state.take() else { return };
            let out = f(&mut board, &mut r.view, &library);
            r.shaders_state = Some(board);
            out
        };
        self.apply_shaders_outcome(outcome, immediate);
    }

    pub(super) fn apply_shaders_outcome(mut self: Pin<&mut Self>, outcome: crate::settings_shaders::ShadersOutcome, immediate: bool) {
        use crate::settings_shaders::ShadersOutcome;
        match outcome {
            ShadersOutcome::None => return,
            ShadersOutcome::Changed | ShadersOutcome::RemoveConfirmed => {}
            ShadersOutcome::Saved(out) => {
                self.as_mut().carry(out);
            }
            ShadersOutcome::Search { title, prompt, start } => {
                self.as_mut().rust_mut().shaders_search_is_params = false;
                self.as_mut().carry(Outcome::Type { title, prompt, start, typed: crate::settings_controllers::Typed::SearchParameters });
                return;
            }
            ShadersOutcome::SearchParams { title, prompt, start } => {
                self.as_mut().rust_mut().shaders_search_is_params = true;
                self.as_mut().carry(Outcome::Type { title, prompt, start, typed: crate::settings_controllers::Typed::SearchParameters });
                return;
            }
            ShadersOutcome::OpenFolder => {
                self.shaders_open_folder();
                return;
            }
            ShadersOutcome::StartPackDownload => {
                self.shaders_download_pack();
                return;
            }
            ShadersOutcome::CancelPackTransfer => {
                self.shaders_cancel_pack_download();
                return;
            }
            ShadersOutcome::OpenSettingsPage { console, stored, return_row } => {
                let outcome = self.as_mut().rust_mut().view.open_shader_settings_page(&console, &stored, return_row);
                self.as_mut().sync_shaders_view();
                self.as_mut().outcome(outcome);
                return;
            }
        }
        self.as_mut().sync_shaders_view();
        self.as_mut().maybe_fetch_shaders_meta();
        self.sync_shaders_preview(immediate);
    }

    pub(super) fn shaders_apply_search(self: Pin<&mut Self>, query: String) {
        self.mutate_shaders(false, |board, view, _| {
            board.search = query;
            board.focused_preset = 0;
            board.sync_preview_stored_in_memory(view);
            crate::settings_shaders::ShadersOutcome::Changed
        });
    }

    pub fn shaders_init(mut self: Pin<&mut Self>, host_feed: u64, paused_bytes: &QByteArray) {
        if self.shaders_state.is_none() {
            return;
        }
        let library = self.platform_library.to_string();
        {
            let mut r = self.as_mut().rust_mut();
            r.shader_preview.attach(host_feed, &library, paused_bytes.as_slice());
        }
        self.as_mut().sync_shaders_view();
        self.sync_shaders_preview(true);
    }

    pub fn shaders_release(mut self: Pin<&mut Self>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.shader_preview.release();
            r.shader_preview_feed = 0;
            r.shader_preview_pending = false;
        }
        self.shader_preview_changed();
    }

    pub fn commit_shader_preview(mut self: Pin<&mut Self>) {
        if self.shaders_state.is_none() {
            return;
        }
        let library = self.platform_library.to_string();
        let platform = if !library.is_empty() { self.clients.platform(&library).ok() } else { None };
        let (committed, pending, problem) = {
            let mut r = self.as_mut().rust_mut();
            let committed = r.shader_preview.commit_with_platform(platform.as_deref());
            let pending = r.shader_preview.has_pending();
            let problem = r.shader_preview.problem().to_owned();
            (committed, pending, problem)
        };
        if self.shader_preview_pending != pending {
            self.as_mut().rust_mut().shader_preview_pending = pending;
            self.as_mut().shader_preview_changed();
        }
        if !problem.is_empty() {
            self.as_mut().said(problem);
        }
        if committed {
            self.shader_preview_ready();
        }
    }

    pub fn shaders_pad_button(self: Pin<&mut Self>, button: qobject::PadButton, down: bool, repeat: bool) -> bool {
        let Some(ui) = emusen_kit_qt::kinds::ui_button(button) else { return false };
        self.shaders_ui_button(ui, down, repeat)
    }

    pub fn shaders_key_nav(self: Pin<&mut Self>, code: i32) -> bool {
        use emusen_kit_core::input::UiButton;
        let ui = match code {
            0 => UiButton::Up,
            1 => UiButton::Down,
            2 => UiButton::Left,
            3 => UiButton::Right,
            4 => UiButton::Accept,
            5 => UiButton::Back,
            6 => UiButton::Search,
            7 => UiButton::PageUp,
            8 => UiButton::PageDown,
            10 => UiButton::First,
            11 => UiButton::Last,
            _ => return false,
        };
        self.shaders_ui_button(ui, true, false)
    }

    pub(super) fn shaders_ui_button(self: Pin<&mut Self>, ui: emusen_kit_core::input::UiButton, down: bool, repeat: bool) -> bool {
        use emusen_kit_core::input::UiButton;
        if !self.shaders_shown || self.shaders_state.is_none() {
            return false;
        }
        if ui == UiButton::Screensaver && !repeat {
            self.shaders_hold_compare(down);
            return true;
        }
        if !down {
            return false;
        }
        let dir = match ui {
            UiButton::Left => Some((-1, 0)),
            UiButton::Right => Some((1, 0)),
            UiButton::Up => Some((0, -1)),
            UiButton::Down => Some((0, 1)),
            _ => None,
        };
        if let Some((dx, dy)) = dir {
            if let Some((slot, true)) = self.shaders_state.as_ref().map(|b| (b.focused_slider as i32, b.focus_zone == 6 && dx != 0)) {
                self.shaders_step_slider(slot, dx);
                return true;
            }
            self.mutate_shaders(false, |board, view, _| board.nav_in_memory(view, dx, dy));
            return true;
        }
        if ui == UiButton::PageUp || ui == UiButton::PageDown {
            let delta = if ui == UiButton::PageUp { -0.08 } else { 0.08 };
            self.mutate_shaders_scalar(|board| board.step_split(delta));
            return true;
        }
        if repeat {
            return false;
        }
        match ui {
            UiButton::Accept => {
                self.mutate_shaders(false, |board, view, library| board.accept(view, library));
                true
            }
            UiButton::Back => {
                self.close_shaders_to_display();
                true
            }
            UiButton::Search => {
                self.shaders_toggle_favourite(-1);
                true
            }
            UiButton::First | UiButton::Last => {
                let by = if ui == UiButton::First { -1 } else { 1 };
                self.mutate_shaders(false, |board, view, _| {
                    if board.step_console_in_memory(view, by) { crate::settings_shaders::ShadersOutcome::Changed } else { crate::settings_shaders::ShadersOutcome::None }
                });
                true
            }
            _ => false,
        }
    }

    pub(super) fn mutate_shaders_scalar(mut self: Pin<&mut Self>, f: impl FnOnce(&mut crate::settings_shaders::ShadersBoard) -> bool) {
        let changed = {
            let mut r = self.as_mut().rust_mut();
            let Some(board) = r.shaders_state.as_mut() else { return };
            f(board)
        };
        if changed {
            self.as_mut().sync_shaders_scalars();
        }
    }

    pub fn shaders_source(self: Pin<&mut Self>, index: i32) {
        self.mutate_shaders(true, |board, view, _| {
            board.focus_zone = 0;
            board.set_source_in_memory(view, index.max(0) as usize);
            crate::settings_shaders::ShadersOutcome::Changed
        });
    }

    pub fn shaders_category(self: Pin<&mut Self>, index: i32) {
        self.mutate_shaders(true, |board, view, _| {
            board.focus_zone = 8;
            board.set_category_in_memory(view, index.max(0) as usize);
            crate::settings_shaders::ShadersOutcome::Changed
        });
    }

    pub fn shaders_focus_preset(self: Pin<&mut Self>, index: i32, activate: bool) {
        self.mutate_shaders(activate, |board, view, _| {
            let visible = board.visible_items(view).len();
            if visible == 0 {
                return crate::settings_shaders::ShadersOutcome::None;
            }
            board.focus_zone = 4;
            board.focused_preset = (index.max(0) as usize).min(visible - 1);
            board.sync_preview_stored_in_memory(view);
            if activate {
                let out = board.apply_current(view);
                if out == Outcome::Nothing { crate::settings_shaders::ShadersOutcome::Changed } else { crate::settings_shaders::ShadersOutcome::Saved(out) }
            } else {
                crate::settings_shaders::ShadersOutcome::Changed
            }
        });
    }

    pub fn shaders_toggle_favourite(mut self: Pin<&mut Self>, index: i32) {
        let updated = {
            let mut r = self.as_mut().rust_mut();
            let Some(mut board) = r.shaders_state.take() else { return };
            if index >= 0 {
                let visible = board.visible_items(&r.view).len();
                if visible > 0 {
                    board.focus_zone = 4;
                    board.focused_preset = (index as usize).min(visible - 1);
                    board.sync_preview_stored_in_memory(&r.view);
                }
            }
            let favs = board.toggle_favourite_in_memory(&r.view);
            r.shaders_state = Some(board);
            favs
        };
        let Some((favs, loaded)) = updated else { return };
        self.as_mut().sync_shaders_view();
        self.as_mut().maybe_fetch_shaders_meta();
        self.as_mut().sync_shaders_preview(false);
        if loaded {
            self.as_mut().spawn_save_favourites(favs);
        }
    }

    pub fn shaders_search(self: Pin<&mut Self>) {
        self.mutate_shaders(false, |board, view, library| {
            board.focus_zone = 3;
            board.accept(view, library)
        });
    }

    pub(super) fn shaders_update_slider(mut self: Pin<&mut Self>, slot: i32, res: Option<(String, f32, Outcome)>) {
        let Some((id, val, outcome)) = res else { return };
        self.as_mut().rust_mut().shader_preview.set_live_value(&id, val);
        if let Some(board) = self.as_mut().rust_mut().shaders_state.as_mut() {
            board.focus_zone = 6;
            board.focused_slider = slot.max(0) as usize;
        }
        self.as_mut().sync_shaders_view();
        self.as_mut().shader_preview_ready();
        self.carry(outcome);
    }

    pub fn shaders_step_slider(mut self: Pin<&mut Self>, slot: i32, by: i32) {
        let res = {
            let mut r = self.as_mut().rust_mut();
            let Some(mut board) = r.shaders_state.take() else { return };
            let out = board.step_slider_in_memory(&mut r.view, slot.max(0) as usize, by);
            r.shaders_state = Some(board);
            out
        };
        self.shaders_update_slider(slot, res);
    }

    pub fn shaders_slide_slider(mut self: Pin<&mut Self>, slot: i32, norm: f64) {
        let res = {
            let mut r = self.as_mut().rust_mut();
            let Some(mut board) = r.shaders_state.take() else { return };
            let out = board.slide_slider_in_memory(&mut r.view, slot.max(0) as usize, norm);
            r.shaders_state = Some(board);
            out
        };
        self.shaders_update_slider(slot, res);
    }

    pub fn shaders_set_split(self: Pin<&mut Self>, norm: f64) {
        self.mutate_shaders_scalar(|board| board.set_split(norm));
    }

    pub fn shaders_scrub_split(self: Pin<&mut Self>, delta: f64) {
        self.mutate_shaders_scalar(|board| board.step_split(delta));
    }

    pub fn shaders_hold_compare(self: Pin<&mut Self>, down: bool) {
        self.mutate_shaders_scalar(|board| {
            if board.comparing == down {
                false
            } else {
                board.comparing = down;
                true
            }
        });
    }

    pub fn shaders_choose_console(self: Pin<&mut Self>, index: i32) {
        self.mutate_shaders(true, |board, view, _| {
            board.focus_zone = 1;
            if board.set_console_in_memory(view, index.max(0) as usize) {
                crate::settings_shaders::ShadersOutcome::Changed
            } else {
                crate::settings_shaders::ShadersOutcome::None
            }
        });
    }

    pub fn shaders_search_params(self: Pin<&mut Self>) {
        self.mutate_shaders(false, |board, _, _| {
            board.focus_zone = 5;
            board.param_btn = 0;
            crate::settings_shaders::ShadersOutcome::SearchParams {
                title: "Search parameters".to_owned(),
                prompt: "Words in a parameter's name.".to_owned(),
                start: board.param_search.clone(),
            }
        });
    }

    pub fn shaders_set_param_search(self: Pin<&mut Self>, query: &QString) {
        let q = query.to_string();
        self.mutate_shaders(false, |board, _, _| {
            board.param_search = q;
            board.focused_slider = 0;
            crate::settings_shaders::ShadersOutcome::Changed
        });
    }

    pub fn shaders_reset_params(self: Pin<&mut Self>) {
        self.mutate_shaders(true, |board, view, _| {
            board.focus_zone = 5;
            board.param_btn = 1;
            let out = board.reset_params_in_memory(view);
            if out == Outcome::Nothing {
                crate::settings_shaders::ShadersOutcome::Changed
            } else {
                crate::settings_shaders::ShadersOutcome::Saved(out)
            }
        });
    }

    pub fn shaders_back(self: Pin<&mut Self>) {
        self.close_shaders_to_display();
    }
}
