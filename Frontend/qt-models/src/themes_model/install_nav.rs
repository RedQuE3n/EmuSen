use super::catalog_io::{format_bytes, Item};
use super::qobject;
use super::workbench_proj::AXIS_KEYS;
use super::{ThemeRowSnapshot, ThemesSnapshot};
use crate::clients::change_app_settings;
use crate::themes::{self, Checked, FilterTarget, InspectorRowKind, Kind, NavAction, NavDir};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use emusen_kit_core::input::UiButton;
use emusen_platform_client::galaxia::consts::DIR_THEMES;
use emusen_platform_client::net::{Download, State as DownloadState};
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::sync::Arc;

impl qobject::ThemesModel {
    fn focused_id(&self) -> Option<QString> {
        let item = self.shown().get(self.focused.max(0) as usize).copied()?;
        self.theme_at(item).map(|r| QString::from(r.id.as_str()))
    }

    pub fn act(self: Pin<&mut Self>, key: &QString) {
        if let Some(id) = self.focused_id().filter(|_| key.to_string() == crate::help::CHECK) {
            self.check(&id);
        }
    }

    pub fn accept(self: Pin<&mut Self>) {
        let focused = self.focused;
        if let Some(Item::Choice(_)) = self.shown().get(focused.max(0) as usize) {
            return self.step(focused, 1);
        }
        if let Some(id) = self.focused_id() {
            self.use_theme(&id);
        }
    }

    pub fn set_workbench_mode(mut self: Pin<&mut Self>, mode: &QString) {
        let next = if mode.to_string() == "catalog" { "catalog" } else { "installed" };
        if self.wb_mode != next {
            {
                let mut r = self.as_mut().rust_mut();
                r.wb_mode = next.to_owned();
                r.wb_notice.clear();
                r.nav.modal_open = false;
                r.nav.modal_shot = 0;
            }
            if next == "catalog" {
                self.as_mut().ensure_catalog_fetched();
            }
            self.sync_workbench();
        }
    }

    pub fn set_format_filter(mut self: Pin<&mut Self>, value: &QString) {
        let next = match value.to_string().as_str() {
            "qml" => "qml",
            "esde" => "esde",
            _ => "all",
        };
        if self.wb_format != next {
            self.as_mut().rust_mut().wb_format = next.to_owned();
            self.sync_workbench();
        }
    }

    pub fn set_compat_filter(mut self: Pin<&mut Self>, value: &QString) {
        let next = match value.to_string().as_str() {
            "verified" => "verified",
            "compatible" => "compatible",
            "experimental" => "experimental",
            _ => "all",
        };
        if self.wb_compat != next {
            self.as_mut().rust_mut().wb_compat = next.to_owned();
            self.sync_workbench();
        }
    }

    pub fn set_licence_filter(mut self: Pin<&mut Self>, value: &QString) {
        let next = match value.to_string().as_str() {
            "oss" => "oss",
            "nc" => "nc",
            _ => "all",
        };
        if self.wb_licence != next {
            self.as_mut().rust_mut().wb_licence = next.to_owned();
            self.sync_workbench();
        }
    }

    pub fn set_preview_view(mut self: Pin<&mut Self>, view: &QString) {
        let next = match view.to_string().as_str() {
            "gamelist" => "gamelist",
            "splash" => "splash",
            _ => "home",
        };
        if self.wb_preview_view != next {
            self.as_mut().rust_mut().wb_preview_view = next.to_owned();
            self.sync_workbench();
        }
    }

    fn step_preview_view(mut self: Pin<&mut Self>, delta: i32) {
        const VIEWS: [&str; 3] = ["home", "gamelist", "splash"];
        let cur = VIEWS.iter().position(|v| *v == self.wb_preview_view.as_str()).unwrap_or(0) as i64;
        let next = (cur + i64::from(delta)).rem_euclid(VIEWS.len() as i64) as usize;
        self.as_mut().rust_mut().wb_preview_view = VIEWS[next].to_owned();
        self.sync_workbench();
    }

    pub fn set_splash_pool(mut self: Pin<&mut Self>, pool: &QString) {
        let next = if pool.to_string().eq_ignore_ascii_case("moonrise") { "Moonrise" } else { "Eclipse" };
        self.as_mut().rust_mut().wb_splash_pool = next.to_owned();
        let lib = self.platform_library.to_string();
        if !lib.is_empty() {
            if let Ok(p) = Platform::load(&lib) {
                let _ = change_app_settings(&p, |settings| themes::store_splash_pool(settings, next));
            }
        }
        self.as_mut().rust_mut().wb_notice = format!("Startup Splash Pool set to {next}.");
        self.sync_workbench();
    }

    fn sync_focused_to_id(mut self: Pin<&mut Self>, id: &str) {
        if let Some(at) = self.find(id) {
            if let Some(pos) = self.shown().iter().position(|&item| item == Item::Theme(at)) {
                self.as_mut().set_focused(pos as i32);
            }
        }
    }

    pub fn select_card(mut self: Pin<&mut Self>, id: &QString) {
        let next = id.to_string();
        if !next.is_empty() {
            let changed = self.wb_selected_id != next || self.nav.zone != 1;
            if changed {
                {
                    let mut r = self.as_mut().rust_mut();
                    r.wb_selected_id = next.clone();
                    r.wb_notice.clear();
                    r.nav.zone = 1;
                    r.nav.modal_shot = 0;
                }
                self.as_mut().sync_focused_to_id(&next);
                self.sync_workbench();
            }
        }
    }

    pub fn step_axis(mut self: Pin<&mut Self>, index: i32, by: i32) {
        if !(0..6).contains(&index) {
            return;
        }
        let key = AXIS_KEYS[index as usize];
        let sel_id = self.wb_selected_id.clone();
        if sel_id.is_empty() {
            return;
        }
        // Active or installed ES-DE theme capabilities are stepped and persisted live.
        if self.installed_esde_choices.get(&sel_id).is_some_and(|v| v.iter().any(|c| c.key == key))
            || self.esde.as_ref().is_some_and(|e| e.id == sel_id && e.choices.iter().any(|c| c.key == key))
        {
            if self.as_mut().step_installed_esde_axis(&sel_id, key, by) {
                self.sync_workbench();
            }
            return;
        }
        // Catalog theme preview axes step smoothly in memory for live preview inspection.
        let opt_len = self.catalog_entry(&sel_id).map_or(0, |c| match key {
            "Variant" => c.variants.len(),
            "ColorScheme" => c.color_schemes.len(),
            "AspectRatio" => c.aspect_ratios.len(),
            "FontSize" => c.font_sizes.len(),
            "Transitions" => c.transitions.len(),
            "Language" => c.languages.len(),
            _ => 0,
        });
        if opt_len > 1 {
            {
                let mut r = self.as_mut().rust_mut();
                let entry = r.preview_axis_pos.entry(sel_id).or_insert([0; 6]);
                let cur = entry[index as usize] as i64;
                entry[index as usize] = (cur + i64::from(by)).rem_euclid(opt_len as i64) as usize;
            }
            self.sync_workbench();
        }
    }

    pub fn verify_all(mut self: Pin<&mut Self>) {
        let to_check: Vec<QString> = self
            .rows
            .iter()
            .filter(|r| !themes::is_built_in(&r.id) && r.checked != Checked::Running)
            .map(|r| QString::from(r.id.as_str()))
            .collect();
        if to_check.is_empty() {
            self.as_mut().rust_mut().wb_notice = "All installed themes are verified clean.".to_owned();
            self.sync_workbench();
            return;
        }
        for id in to_check {
            self.as_mut().check(&id);
        }
    }

    pub fn open_preview_modal(mut self: Pin<&mut Self>) {
        let sel_id = self.wb_selected_id.clone();
        if sel_id.is_empty() {
            return;
        }
        let (shots, _) = self.screenshots_for(&sel_id);
        self.as_mut().rust_mut().nav.open_modal(shots.len());
        self.sync_workbench();
    }

    pub fn close_preview_modal(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            self.as_mut().rust_mut().nav.close_modal();
            self.sync_workbench();
        }
    }

    pub fn step_preview_shot(mut self: Pin<&mut Self>, delta: i32) {
        let sel_id = self.wb_selected_id.clone();
        let (shots, _) = self.screenshots_for(&sel_id);
        self.as_mut().rust_mut().nav.step_modal_shot(delta, shots.len());
        self.sync_workbench();
    }

    pub fn select_preview_shot(mut self: Pin<&mut Self>, index: i32) {
        let sel_id = self.wb_selected_id.clone();
        let (shots, _) = self.screenshots_for(&sel_id);
        if index >= 0 && (index as usize) < shots.len() {
            self.as_mut().rust_mut().nav.modal_shot = index as usize;
            self.sync_workbench();
        }
    }

    pub fn open_themes_folder(mut self: Pin<&mut Self>) {
        if let Some(store) = self.store.clone() {
            let _ = std::fs::create_dir_all(&store);
            let path = QString::from(store.to_string_lossy().as_ref());
            self.as_mut().open_folder(path);
        } else {
            self.as_mut().rust_mut().wb_notice = "Themes folder is not configured.".to_owned();
            self.sync_workbench();
        }
    }

    pub fn primary_action(mut self: Pin<&mut Self>) {
        let id = self.wb_selected_id.clone();
        if id.is_empty() {
            return;
        }
        if self.find(&id).is_some() {
            self.use_theme(&QString::from(id.as_str()));
        } else {
            self.install_catalog_theme(&QString::from(id.as_str()));
        }
    }

    pub fn install_catalog_theme(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        if self.installing_id.is_some() {
            return;
        }
        let Some(entry) = self.catalog_entry(&id).cloned() else {
            self.as_mut().rust_mut().wb_notice = format!("Theme '{id}' was not found in the catalog.");
            self.sync_workbench();
            return;
        };
        if !themes::valid_id(&entry.id) || themes::is_built_in(&entry.id) {
            self.as_mut().rust_mut().wb_notice = format!("Invalid theme id '{}'.", entry.id);
            self.sync_workbench();
            return;
        }
        let archive_url = match themes::archive_url_for(&entry.url, &entry.commit, &entry.branch, self.allow_loopback()) {
            Ok(u) => u,
            Err(why) => {
                self.as_mut().rust_mut().wb_notice = format!("{}: {why}", entry.name);
                self.sync_workbench();
                return;
            }
        };
        let library = self.platform_library.to_string();
        let store_opt = self.store.clone();
        {
            let mut r = self.as_mut().rust_mut();
            r.installing_id = Some(entry.id.clone());
            r.install_stage = "downloading".to_owned();
            r.install_pct = 0.0;
            r.install_words = format!("Downloading {}\u{2026}", entry.name);
            r.wb_notice = r.install_words.clone();
        }
        self.as_mut().sync_workbench();
        let qt = self.qt_thread();
        let theme_id = entry.id.clone();
        let theme_name = entry.name.clone();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:install", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let outcome: Result<Checked, String> = (|| {
                let platform = Platform::load(&library).map(Arc::new).map_err(|e| format!("could not load platform: {e}"))?;
                let store = match store_opt {
                    Some(s) => s,
                    None => platform
                        .directory(DIR_THEMES)
                        .map_err(|e| format!("could not resolve themes directory: {e}"))?
                        .ok_or_else(|| "themes directory unavailable".to_owned())?,
                };
                let download = Download::start(&platform, &json!({ "url": archive_url, "timeout_ms": 120_000 }))
                    .map_err(|e| format!("could not start download: {e}"))?;
                let mut state = download.wait(200);
                while state == DownloadState::Running {
                    let (_, received, total) = download.progress();
                    let (pct, words) = match total {
                        Some(t) if t > 0 => {
                            let p = ((received as f64 / t as f64) * 100.0).clamp(0.0, 100.0);
                            (p, format!("Downloading {theme_name}: {} of {} ({p:.0}%)", format_bytes(received), format_bytes(t)))
                        }
                        _ => (0.0, format!("Downloading {theme_name}: {}\u{2026}", format_bytes(received))),
                    };
                    let id_c = theme_id.clone();
                    let _ = qt.queue(move |model| model.install_progress(id_c, "downloading".to_owned(), pct, words));
                    state = download.wait(200);
                }
                if state != DownloadState::Done {
                    let why = download
                        .failure()
                        .ok()
                        .flatten()
                        .and_then(|v| v["message"].as_str().map(str::to_owned))
                        .unwrap_or_else(|| "download failed".to_owned());
                    return Err(format!("Download failed: {why}"));
                }
                let bytes = download
                    .body()
                    .map_err(|e| format!("could not read archive: {e}"))?
                    .filter(|b| !b.is_empty())
                    .ok_or_else(|| "downloaded archive was empty".to_owned())?;
                let id_c = theme_id.clone();
                let words = format!("Extracting {theme_name}\u{2026}");
                let _ = qt.queue(move |model| model.install_progress(id_c, "extracting".to_owned(), 100.0, words));
                let dest = store.join(&theme_id);
                themes::extract_theme_zip(&bytes, &dest)?;
                let checked = themes::check(Kind::Esde, &dest);
                Ok(checked)
            })();
            let _ = qt.queue(move |model| model.finish_install(theme_id, theme_name, outcome));
        });
    }

    fn install_progress(mut self: Pin<&mut Self>, id: String, stage: String, pct: f64, words: String) {
        if self.installing_id.as_deref() != Some(id.as_str()) {
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.install_stage = stage;
            r.install_pct = pct;
            r.install_words = words.clone();
            r.wb_notice = words;
        }
        self.sync_workbench();
    }

    fn finish_install(mut self: Pin<&mut Self>, id: String, name: String, outcome: Result<Checked, String>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.installing_id = None;
            r.install_stage.clear();
            r.install_pct = 0.0;
            r.install_words.clear();
        }
        match outcome {
            Ok(checked) => {
                let msg = match &checked {
                    Checked::Ok => format!("{name} installed and verified clean."),
                    Checked::Findings(f) => format!("{name} installed with {} check finding(s).", f.len()),
                    _ => format!("{name} installed."),
                };
                {
                    let mut r = self.as_mut().rust_mut();
                    r.checked_cache.insert(id, checked);
                    r.wb_notice = msg;
                }
                self.as_mut().refresh();
            }
            Err(why) => {
                self.as_mut().rust_mut().wb_notice = format!("{name}: {why}");
                self.sync_workbench();
            }
        }
    }

    fn activate_filter_row(mut self: Pin<&mut Self>) {
        match self.nav.filter_target() {
            FilterTarget::Format(v) => self.set_format_filter(&QString::from(v)),
            FilterTarget::Compat(v) => self.set_compat_filter(&QString::from(v)),
            FilterTarget::Licence(v) => self.set_licence_filter(&QString::from(v)),
            FilterTarget::Splash(v) => self.set_splash_pool(&QString::from(v)),
        }
    }

    fn activate_inspector_row(mut self: Pin<&mut Self>) {
        let cards = self.filtered_cards();
        let selected_idx = cards
            .iter()
            .position(|c| c["id"].as_str() == Some(self.wb_selected_id.as_str()))
            .unwrap_or(0);
        let selected = cards.get(selected_idx).cloned().unwrap_or(Value::Null);
        let axes = self.build_axes_for(&selected);
        let inspector = self.inspector_rows_for(&selected, &axes);
        let idx = self.nav.inspector_idx.clamp(0, inspector.len().saturating_sub(1) as i32) as usize;
        match inspector.get(idx).copied() {
            Some(InspectorRowKind::PreviewStage | InspectorRowKind::ActionFullPreview) => self.open_preview_modal(),
            Some(InspectorRowKind::PreviewMode) => self.step_preview_view(1),
            Some(InspectorRowKind::Axis { index, editable: true }) => self.step_axis(index as i32, 1),
            Some(InspectorRowKind::ActionVerify) => {
                let id = self.wb_selected_id.clone();
                if !id.is_empty() {
                    self.check(&QString::from(id.as_str()));
                }
            }
            Some(InspectorRowKind::ActionPrimary) => self.primary_action(),
            Some(InspectorRowKind::ActionOpenFolder) => self.open_themes_folder(),
            _ => {}
        }
    }

    fn apply_dir(mut self: Pin<&mut Self>, dir: NavDir) {
        let cards = self.filtered_cards();
        let selected_idx = cards
            .iter()
            .position(|c| c["id"].as_str() == Some(self.wb_selected_id.as_str()))
            .unwrap_or(0);
        let selected = cards.get(selected_idx).cloned().unwrap_or(Value::Null);
        let axes = self.build_axes_for(&selected);
        let inspector = self.inspector_rows_for(&selected, &axes);
        let sel_id = self.wb_selected_id.clone();
        let modal_shots = if self.nav.modal_open && !sel_id.is_empty() {
            self.screenshots_for(&sel_id).0.len()
        } else {
            0
        };
        let action = self.as_mut().rust_mut().nav.move_dir(dir, selected_idx, cards.len(), &inspector, modal_shots);
        match action {
            NavAction::None => {}
            NavAction::ZoneChanged | NavAction::StepModalShot(_) => self.sync_workbench(),
            NavAction::SelectCard(next) => {
                if let Some(id) = cards.get(next).and_then(|c| c["id"].as_str()).map(str::to_owned) {
                    {
                        let mut r = self.as_mut().rust_mut();
                        r.wb_selected_id = id.clone();
                        r.nav.modal_shot = 0;
                    }
                    self.as_mut().sync_focused_to_id(&id);
                    self.sync_workbench();
                }
            }
            NavAction::StepPreviewMode(delta) => self.step_preview_view(delta),
            NavAction::StepAxis(index, delta) => self.step_axis(index as i32, delta),
        }
    }

    fn handle_accept_action(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            self.primary_action();
            return;
        }
        match self.nav.zone {
            0 => self.activate_filter_row(),
            2 => self.activate_inspector_row(),
            _ => {
                let id = self.wb_selected_id.clone();
                if id.is_empty() {
                    return;
                }
                if self.wb_mode == "catalog" && self.find(&id).is_none() {
                    self.open_preview_modal();
                } else {
                    self.use_theme(&QString::from(id.as_str()));
                }
            }
        }
    }

    fn handle_x_action(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            return;
        }
        let id = self.wb_selected_id.clone();
        if id.is_empty() {
            return;
        }
        if self.wb_mode == "catalog" && self.find(&id).is_none() {
            self.install_catalog_theme(&QString::from(id.as_str()));
        } else {
            self.check(&QString::from(id.as_str()));
        }
    }

    fn handle_y_action(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            self.close_preview_modal();
        } else {
            self.open_preview_modal();
        }
    }

    fn handle_shoulder(mut self: Pin<&mut Self>, delta: i32) {
        if self.nav.modal_open {
            self.step_preview_shot(delta);
            return;
        }
        let target = if delta < 0 { "installed" } else { "catalog" };
        self.set_workbench_mode(&QString::from(target));
    }

    fn handle_back_action(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            self.close_preview_modal();
            return;
        }
        self.as_mut().workbench_backed();
    }

    pub fn handle_workbench_key(mut self: Pin<&mut Self>, key: i32) -> bool {
        match key {
            0x0100_0000 | 0x0100_0003 => {
                self.handle_back_action();
                return true;
            }
            0x0100_0016 | 0x5b => {
                self.handle_shoulder(-1);
                return true;
            }
            0x0100_0017 | 0x5d => {
                self.handle_shoulder(1);
                return true;
            }
            0x59 | 0x50 => {
                self.handle_y_action();
                return true;
            }
            0x58 => {
                self.handle_x_action();
                return true;
            }
            _ => {}
        }
        match crate::search_eclipse::qt_nav_key(key) {
            Some(crate::search_eclipse::NavKey::Left) => {
                self.apply_dir(NavDir::Left);
                true
            }
            Some(crate::search_eclipse::NavKey::Right) => {
                self.apply_dir(NavDir::Right);
                true
            }
            Some(crate::search_eclipse::NavKey::Up) => {
                self.apply_dir(NavDir::Up);
                true
            }
            Some(crate::search_eclipse::NavKey::Down) => {
                self.apply_dir(NavDir::Down);
                true
            }
            Some(crate::search_eclipse::NavKey::Accept) => {
                self.handle_accept_action();
                true
            }
            _ => false,
        }
    }

    pub fn handle_workbench_pad(mut self: Pin<&mut Self>, button: i32, repeat: bool) {
        if repeat {
            return;
        }
        match button {
            b if b == UiButton::Back as i32 => self.handle_back_action(),
            b if b == UiButton::PageUp as i32 => self.handle_shoulder(-1),
            b if b == UiButton::PageDown as i32 => self.handle_shoulder(1),
            b if b == UiButton::Left as i32 => self.apply_dir(NavDir::Left),
            b if b == UiButton::Up as i32 => self.apply_dir(NavDir::Up),
            b if b == UiButton::Right as i32 => self.apply_dir(NavDir::Right),
            b if b == UiButton::Down as i32 => self.apply_dir(NavDir::Down),
            b if b == UiButton::Accept as i32 => self.handle_accept_action(),
            b if b == UiButton::Search as i32 => self.handle_y_action(),
            b if b == UiButton::Screensaver as i32 => self.handle_x_action(),
            _ => {}
        }
    }

    pub fn snapshot(&self) -> ThemesSnapshot {
        let rows = self
            .shown()
            .into_iter()
            .filter_map(|item| match item {
                Item::Choice(c) => {
                    let choice = self.esde.as_ref()?.choices.get(c)?;
                    Some(ThemeRowSnapshot {
                        id: self.esde.as_ref().map_or_else(String::new, |e| e.id.clone()),
                        label: choice.label.to_owned(),
                        value: choice.value().to_owned(),
                        kind: themes::KINDS[Kind::Esde.index()].to_owned(),
                        steps: true,
                        active: false,
                        usable: false,
                        dual_face: false,
                        badge: String::new(),
                        about: String::new(),
                        preview: String::new(),
                    })
                }
                Item::Theme(_) => {
                    let row = self.theme_at(item)?;
                    Some(ThemeRowSnapshot {
                        id: row.id.clone(),
                        label: row.name.clone(),
                        value: row.value(),
                        kind: themes::KINDS[row.kind.index()].to_owned(),
                        steps: false,
                        active: row.current,
                        usable: row.usable(),
                        dual_face: row.dual_face,
                        badge: row.badge().to_owned(),
                        about: row.line(),
                        preview: row.preview.clone(),
                    })
                }
            })
            .collect();
        ThemesSnapshot {
            kinds: themes::KINDS.iter().map(|s| (*s).to_owned()).collect(),
            kind: self.kind.to_string(),
            focused: self.focused,
            chosen: self.chosen.to_string(),
            words: self.words.to_string(),
            name: self.name.to_string(),
            line: self.line.to_string(),
            preview: self.preview.to_string(),
            findings: self.findings.to_string(),
            usable: *self.usable(),
            help: *self.help(),
            rows,
        }
    }
}
