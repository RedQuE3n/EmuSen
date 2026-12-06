use super::qobject;
use crate::clients::{app_settings, change_app_settings};
use crate::help::Screen;
use crate::help_model::shown_screen;
use crate::themes::{self, CatalogTheme, Checked, Choice, Kind, Listing, Row, BUILT_IN};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QModelIndex, QString, QVariant, QVector};
use emusen_platform_client::galaxia::consts::DIR_THEMES;
use emusen_platform_client::net::{Download, State as DownloadState};
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

const ID: i32 = 0;
const NAME: i32 = 1;
const KIND: i32 = 2;
const AUTHOR: i32 = 3;
const API: i32 = 4;
const VARIANTS: i32 = 5;
const PREVIEW: i32 = 6;
const CURRENT: i32 = 7;
const CHECKED: i32 = 8;
const USABLE: i32 = 9;
const LABEL: i32 = 10;
const VALUE: i32 = 11;
const STEPS: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Theme(usize),
    Choice(usize),
}

fn checked_words(checked: &Checked) -> String {
    match checked {
        Checked::Not => String::new(),
        Checked::Running => "checking".to_owned(),
        Checked::Ok => "ok".to_owned(),
        Checked::Findings(found) => found.join("\n"),
    }
}

struct ReadResult {
    listing: Listing,
    esde_choices: HashMap<String, Vec<Choice>>,
    cached_catalog: Option<Vec<CatalogTheme>>,
}

fn read(platform_library: &str, manifests: &[String], allow_loopback: bool) -> ReadResult {
    let platform = Platform::load(platform_library).ok();
    let settings = platform.as_ref().and_then(|p| app_settings(p).ok()).unwrap_or(Value::Null);
    let store = platform.as_ref().and_then(|p| p.directory(DIR_THEMES).ok().flatten());
    let built_ins: Vec<(&str, &str)> = BUILT_IN.iter().copied().zip(manifests.iter().map(String::as_str)).collect();
    let listing = themes::listing(&settings, store.as_deref(), &built_ins);
    let mut esde_choices = HashMap::new();
    if let Some(store_dir) = store.as_deref() {
        for row in listing.rows.iter().filter(|r| r.kind == Kind::Esde) {
            let choices = themes::choices_for_folder(&store_dir.join(&row.id), &settings);
            esde_choices.insert(row.id.clone(), choices);
        }
    }
    let cache_path = themes::catalog_cache_path(store.as_deref());
    let cached_catalog = std::fs::read_to_string(&cache_path)
        .ok()
        .and_then(|s| themes::parse_catalog_json_for(&s, allow_loopback).ok());
    ReadResult { listing, esde_choices, cached_catalog }
}

fn download_bytes(platform: &Arc<Platform>, url: &str, timeout_ms: u64) -> Result<Vec<u8>, String> {
    let download = Download::start(platform, &json!({ "url": url, "timeout_ms": timeout_ms })).map_err(|e| e.to_string())?;
    let mut state = download.wait(500);
    while state == DownloadState::Running {
        state = download.wait(500);
    }
    if state != DownloadState::Done {
        let msg = download
            .failure()
            .ok()
            .flatten()
            .and_then(|v| v["message"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "download failed".to_owned());
        return Err(msg);
    }
    download.body().map_err(|e| e.to_string())?.filter(|b| !b.is_empty()).ok_or_else(|| "empty response".to_owned())
}

pub(super) fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

impl qobject::ThemesModel {
    pub(super) fn shown(&self) -> Vec<Item> {
        let kind = self.kind.to_string();
        let mut items = Vec::new();
        for (at, row) in self.rows.iter().enumerate().filter(|(_, r)| themes::KINDS[r.kind.index()] == kind) {
            items.push(Item::Theme(at));
            if let Some(esde) = self.esde.as_ref().filter(|e| row.kind == Kind::Esde && e.id == row.id) {
                items.extend((0..esde.choices.len()).map(Item::Choice));
            }
        }
        items
    }

    pub(super) fn theme_at(&self, item: Item) -> Option<&Row> {
        match item {
            Item::Theme(at) => self.rows.get(at),
            Item::Choice(_) => self.esde.as_ref().and_then(|e| self.find(&e.id)).map(|at| &self.rows[at]),
        }
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(item) = self.shown().get(index.row() as usize).copied() else { return QVariant::default() };
        let text = |s: &str| QVariant::from(&QString::from(s));
        if let Item::Choice(c) = item {
            let Some(choice) = self.esde.as_ref().and_then(|e| e.choices.get(c)) else { return QVariant::default() };
            return match role {
                ID => text(self.esde.as_ref().map_or("", |e| e.id.as_str())),
                NAME | LABEL => text(choice.label),
                KIND => text(themes::KINDS[Kind::Esde.index()]),
                VALUE => text(choice.value()),
                CURRENT | USABLE => QVariant::from(&false),
                STEPS => QVariant::from(&true),
                _ => text(""),
            };
        }
        let Some(row) = self.theme_at(item) else { return QVariant::default() };
        match role {
            ID => text(&row.id),
            NAME | LABEL => text(&row.name),
            KIND => text(themes::KINDS[row.kind.index()]),
            AUTHOR => text(&row.author),
            API => text(&row.api),
            VARIANTS => text(&row.variants),
            PREVIEW => text(&row.preview),
            CURRENT => QVariant::from(&row.current),
            CHECKED => text(&checked_words(&row.checked)),
            USABLE => QVariant::from(&row.usable()),
            VALUE => text(&row.value()),
            STEPS => QVariant::from(&false),
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        let names = [
            (ID, "id"),
            (NAME, "name"),
            (KIND, "kind"),
            (AUTHOR, "author"),
            (API, "api"),
            (VARIANTS, "variants"),
            (PREVIEW, "preview"),
            (CURRENT, "current"),
            (CHECKED, "checked"),
            (USABLE, "usable"),
            (LABEL, "label"),
            (VALUE, "value"),
            (STEPS, "steps"),
        ];
        for (role, name) in names {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.shown().len() as i32
    }

    pub(super) fn read_if_open(self: Pin<&mut Self>) {
        if self.open {
            self.refresh();
        }
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        let asked = self.asked + 1;
        self.as_mut().rust_mut().asked = asked;
        let library = self.platform_library.to_string();
        let manifests: Vec<String> = self.built_ins.iter().map(|m| m.to_string()).collect();
        let allow_loopback = self.allow_loopback();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:refresh", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let result = read(&library, &manifests, allow_loopback);
            let _ = qt.queue(move |model| model.take(asked, result));
        });
    }

    fn take(mut self: Pin<&mut Self>, asked: u64, mut result: ReadResult) {
        if asked != self.asked {
            return;
        }
        for row in &mut result.listing.rows {
            if row.checked == Checked::Not {
                if let Some(cached) = self.checked_cache.get(&row.id) {
                    row.checked = cached.clone();
                } else if let Some(before) = self.rows.iter().find(|r| r.id == row.id && r.kind == row.kind) {
                    row.checked = before.checked.clone();
                }
            }
        }
        self.as_mut().begin_reset_model();
        {
            let mut r = self.as_mut().rust_mut();
            r.rows = result.listing.rows;
            r.store = result.listing.store;
            r.esde = result.listing.esde;
            r.wb_splash_pool = result.listing.splash_pool;
            r.installed_esde_choices = result.esde_choices;
            if let Some(cat) = result.cached_catalog {
                if !r.catalog_fetched {
                    r.catalog = cat;
                }
            }
        }
        self.as_mut().end_reset_model();
        self.as_mut().refocus();
        let (chosen, words) = (QString::from(result.listing.chosen.as_str()), QString::from(result.listing.words.as_str()));
        if self.chosen != chosen {
            self.as_mut().rust_mut().chosen = chosen;
            self.as_mut().chosen_changed();
        }
        if self.words != words {
            self.as_mut().rust_mut().words = words;
            self.as_mut().words_changed();
        }
        self.as_mut().detail();
        self.as_mut().ensure_catalog_fetched();
        self.sync_workbench();
    }

    pub(super) fn allow_loopback(&self) -> bool {
        themes::is_loopback_url(&self.catalog_url.to_string())
    }

    pub(super) fn ensure_catalog_fetched(mut self: Pin<&mut Self>) {
        if self.catalog_fetching || self.catalog_fetched {
            return;
        }
        let override_url = self.catalog_url.to_string();
        if override_url.eq_ignore_ascii_case("offline") || std::env::var_os("EMUSEN_OFFLINE").is_some() {
            return;
        }
        let library = self.platform_library.to_string();
        if library.is_empty() {
            return;
        }
        let allow_loopback = themes::is_loopback_url(&override_url);
        let url = if override_url.trim().is_empty() {
            themes::CATALOG_URL.to_owned()
        } else {
            override_url
        };
        let cache_path = themes::catalog_cache_path(self.store.as_deref());
        self.as_mut().rust_mut().catalog_fetching = true;
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:catalog", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let fetched = Platform::load(&library)
                .map(Arc::new)
                .map_err(|e| e.to_string())
                .and_then(|p| download_bytes(&p, &url, 15_000))
                .and_then(|bytes| {
                    let text = String::from_utf8(bytes.clone()).map_err(|e| e.to_string())?;
                    let parsed = themes::parse_catalog_json_for(&text, allow_loopback)?;
                    let _ = themes::write_file_atomic(&cache_path, &bytes);
                    Ok(parsed)
                });
            let _ = qt.queue(move |model| model.take_catalog(fetched));
        });
    }

    fn take_catalog(mut self: Pin<&mut Self>, result: Result<Vec<CatalogTheme>, String>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.catalog_fetching = false;
            if let Ok(entries) = result {
                r.catalog = entries;
                r.catalog_fetched = true;
            }
        }
        self.sync_workbench();
    }

    pub(super) fn refocus(mut self: Pin<&mut Self>) {
        self.as_mut().set_focused(0);
        self.detail();
    }

    pub(super) fn rows_changed(mut self: Pin<&mut Self>) {
        let count = self.shown().len() as i32;
        if count > 0 {
            let (first, last) = (self.index(0, 0, &QModelIndex::default()), self.index(count - 1, 0, &QModelIndex::default()));
            self.as_mut().data_changed(&first, &last, &QVector::<i32>::default());
        }
        self.detail();
    }

    pub(super) fn find(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }

    pub(super) fn folder_of(&self, row: &Row) -> Option<PathBuf> {
        self.store.as_ref().filter(|_| !themes::is_built_in(&row.id)).map(|s| s.join(&row.id))
    }

    pub(super) fn catalog_entry(&self, id: &str) -> Option<&CatalogTheme> {
        themes::find_catalog_entry(&self.catalog, id)
    }

    /// Collects resolved screenshots for a theme id (local files + cached catalog screenshots) and any missing remote URLs to fetch.
    pub(super) fn screenshots_for(&self, id: &str) -> (Vec<Value>, Vec<(usize, String, PathBuf)>) {
        let mut raw_shots: Vec<(String, String, bool)> = Vec::new();
        if let Some(at) = self.find(id) {
            let row = &self.rows[at];
            if row.kind == Kind::EmuSen {
                if let Some(pos) = BUILT_IN.iter().position(|b| *b == row.id) {
                    if let Some(manifest) = self.built_ins.get(pos as isize) {
                        for s in themes::package_previews(&manifest.to_string(), &themes::built_in_folder(&row.id)) {
                            raw_shots.push((s.image, s.caption, true));
                        }
                    }
                } else if let Some(folder) = self.folder_of(row) {
                    let manifest = std::fs::read_to_string(folder.join("theme.json")).unwrap_or_default();
                    for s in themes::package_previews(&manifest, &folder.to_string_lossy()) {
                        raw_shots.push((s.image, s.caption, true));
                    }
                }
            } else if let Some(folder) = self.folder_of(row) {
                for s in themes::local_esde_previews(&folder) {
                    raw_shots.push((s.image, s.caption, true));
                }
            }
        }
        let mut cache_id = id.to_owned();
        if raw_shots.is_empty() {
            if let Some(cat) = self.catalog_entry(id) {
                cache_id = cat.id.clone();
                for s in &cat.screenshots {
                    raw_shots.push((s.image.clone(), s.caption.clone(), false));
                }
            }
        }
        let allow_loopback = self.allow_loopback();
        let store = self.store.as_deref();
        let mut out = Vec::with_capacity(raw_shots.len());
        let mut missing = Vec::new();
        for (idx, (src, caption, is_local)) in raw_shots.into_iter().enumerate() {
            if is_local {
                out.push(json!({ "index": idx, "image": src, "caption": caption, "loading": false }));
            } else if themes::is_allowed_screenshot_url(&src, allow_loopback) {
                let dest = themes::preview_cache_file(store, &cache_id, idx, &src);
                if dest.is_file() && std::fs::metadata(&dest).is_ok_and(|m| m.len() > 0) {
                    let url = crate::game_model::cover_url(&dest.to_string_lossy());
                    out.push(json!({ "index": idx, "image": url, "caption": caption, "loading": false }));
                } else {
                    let failed = self.failed_previews.contains(&src);
                    out.push(json!({ "index": idx, "image": "", "caption": caption, "loading": !failed }));
                    if !failed && !self.in_flight_previews.contains(&src) {
                        missing.push((idx, src, dest));
                    }
                }
            }
        }
        (out, missing)
    }

    pub(super) fn queue_preview_downloads(mut self: Pin<&mut Self>, jobs: Vec<(String, PathBuf)>) {
        if jobs.is_empty() {
            return;
        }
        let override_url = self.catalog_url.to_string();
        if override_url.eq_ignore_ascii_case("offline") || std::env::var_os("EMUSEN_OFFLINE").is_some() {
            return;
        }
        let allow_loopback = themes::is_loopback_url(&override_url);
        let library = self.platform_library.to_string();
        if library.is_empty() {
            return;
        }
        let mut batch = Vec::new();
        {
            let mut r = self.as_mut().rust_mut();
            for (url, dest) in jobs {
                if themes::is_allowed_screenshot_url(&url, allow_loopback)
                    && !r.in_flight_previews.contains(&url)
                    && !r.failed_previews.contains(&url)
                {
                    r.in_flight_previews.insert(url.clone());
                    batch.push((url, dest));
                }
            }
        }
        if batch.is_empty() {
            return;
        }
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:previews", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let Ok(platform) = Platform::load(&library).map(Arc::new) else {
                let failed: Vec<String> = batch.into_iter().map(|(u, _)| u).collect();
                let _ = qt.queue(move |model| model.finish_preview_batch(Vec::new(), failed));
                return;
            };
            for (url, dest) in batch {
                let (done_one, failed_one) = match download_bytes(&platform, &url, 12_000) {
                    Ok(bytes) if themes::write_file_atomic(&dest, &bytes).is_ok() => (vec![url], Vec::new()),
                    _ => (Vec::new(), vec![url]),
                };
                let _ = qt.queue(move |model| model.finish_preview_batch(done_one, failed_one));
            }
        });
    }

    fn finish_preview_batch(mut self: Pin<&mut Self>, done: Vec<String>, failed: Vec<String>) {
        let changed = !done.is_empty() || !failed.is_empty();
        {
            let mut r = self.as_mut().rust_mut();
            for u in &done {
                r.in_flight_previews.remove(u);
            }
            for u in failed {
                r.in_flight_previews.remove(&u);
                r.failed_previews.insert(u);
            }
        }
        if changed {
            self.sync_workbench();
        }
    }

    pub fn use_theme(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        let Some(at) = self.find(&id) else { return };
        if !self.rows[at].usable() {
            if self.rows[at].checked == Checked::Not {
                self.as_mut().rust_mut().wb_notice = "Checking theme before apply…".to_owned();
                self.as_mut().check(&QString::from(id.as_str()));
            }
            return;
        }
        let kind = self.rows[at].kind;
        let folder = self.folder_of(&self.rows[at]);
        let root = folder.as_deref().map(emusen_esde::check::theme_root);
        let saved = Platform::load(self.platform_library.to_string()).map_err(|e| e.to_string()).and_then(|p| {
            change_app_settings(&p, |settings| match (kind, &root) {
                (Kind::Esde, Some(root)) => themes::choose_esde(settings, root),
                _ => themes::choose_own(settings, &id),
            })
        });
        let settings = match saved {
            Ok(settings) => settings,
            Err(words) => return self.say(format!("The theme could not be stored: {words}")),
        };
        self.as_mut().begin_reset_model();
        let store = self.store.clone();
        let esde = themes::mark(&mut self.as_mut().rust_mut().rows, &settings, store.as_deref());
        self.as_mut().rust_mut().esde = esde;
        self.as_mut().end_reset_model();
        let focused = self.shown().iter().position(|&i| i == Item::Theme(at)).unwrap_or(0) as i32;
        self.as_mut().rust_mut().wb_selected_id = id.clone();
        self.as_mut().set_focused(focused);
        let chosen = QString::from(themes::chosen_of(&settings).as_str());
        if self.chosen != chosen {
            self.as_mut().rust_mut().chosen = chosen;
            self.as_mut().chosen_changed();
        }
        self.as_mut().say(String::new());
        self.as_mut().detail();
        self.as_mut().sync_workbench();
        if kind == Kind::EmuSen {
            let folder = themes::resolve(&id, self.store.as_deref()).host_folder();
            self.as_mut().used(QString::from(folder.as_str()));
        }
        self.restyled(kind == Kind::Esde);
    }

    pub fn step(mut self: Pin<&mut Self>, row: i32, by: i32) {
        let Some(Item::Choice(c)) = self.shown().get(row.max(0) as usize).copied() else { return };
        self.as_mut().step_choice_inner(c, by);
        let index = self.index(row, 0, &QModelIndex::default());
        self.as_mut().data_changed(&index, &index, &QVector::<i32>::default());
        self.as_mut().detail();
        self.as_mut().sync_workbench();
        self.restyled(true);
    }

    fn step_choice_inner(mut self: Pin<&mut Self>, c: usize, by: i32) -> bool {
        let Some(esde) = self.esde.as_ref() else { return false };
        let Some(mut choice) = esde.choices.get(c).cloned() else { return false };
        let root = esde.root.clone();
        let id = esde.id.clone();
        let value = choice.step(by).to_owned();
        let saved = Platform::load(self.platform_library.to_string())
            .map_err(|e| e.to_string())
            .and_then(|p| change_app_settings(&p, |settings| themes::store_choice(settings, &root, choice.key, &value)));
        match saved {
            Ok(_) => {
                let mut r = self.as_mut().rust_mut();
                if let Some(esde) = r.esde.as_mut() {
                    esde.choices[c] = choice.clone();
                }
                if let Some(list) = r.installed_esde_choices.get_mut(&id) {
                    if let Some(slot) = list.iter_mut().find(|ch| ch.key == choice.key) {
                        *slot = choice;
                    }
                }
                true
            }
            Err(words) => {
                self.say(format!("The choice could not be stored: {words}"));
                false
            }
        }
    }

    pub(super) fn step_installed_esde_axis(mut self: Pin<&mut Self>, id: &str, key: &str, by: i32) -> bool {
        let Some(at) = self.find(id) else { return false };
        let Some(folder) = self.folder_of(&self.rows[at]) else { return false };
        let root = emusen_esde::check::theme_root(&folder);
        let Some(mut choice) = self.installed_esde_choices.get(id).and_then(|v| v.iter().find(|c| c.key == key)).cloned() else {
            return false;
        };
        let value = choice.step(by).to_owned();
        let saved = Platform::load(self.platform_library.to_string())
            .map_err(|e| e.to_string())
            .and_then(|p| change_app_settings(&p, |settings| themes::store_choice(settings, &root, choice.key, &value)));
        match saved {
            Ok(_) => {
                let is_active = self.esde.as_ref().is_some_and(|e| e.id == id);
                {
                    let mut r = self.as_mut().rust_mut();
                    if let Some(list) = r.installed_esde_choices.get_mut(id) {
                        if let Some(slot) = list.iter_mut().find(|ch| ch.key == choice.key) {
                            *slot = choice.clone();
                        }
                    }
                    if let Some(esde) = r.esde.as_mut().filter(|e| e.id == id) {
                        if let Some(slot) = esde.choices.iter_mut().find(|ch| ch.key == choice.key) {
                            *slot = choice;
                        }
                    }
                }
                if is_active {
                    self.as_mut().rows_changed();
                    self.as_mut().restyled(true);
                }
                true
            }
            Err(words) => {
                self.say(format!("The choice could not be stored: {words}"));
                false
            }
        }
    }

    fn say(mut self: Pin<&mut Self>, words: String) {
        let words = QString::from(words.as_str());
        if self.words != words {
            self.as_mut().rust_mut().words = words;
            self.words_changed();
        }
    }

    pub fn check(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        let Some(at) = self.find(&id) else { return };
        let row = &self.rows[at];
        let Some(folder) = self.folder_of(row).filter(|_| row.checked != Checked::Running) else { return };
        let kind: Kind = row.kind;
        self.as_mut().rust_mut().rows[at].checked = Checked::Running;
        self.as_mut().rows_changed();
        self.as_mut().sync_workbench();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:check", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let checked = themes::check(kind, &folder);
            let _ = qt.queue(move |model| model.checked(id, checked));
        });
    }

    fn checked(mut self: Pin<&mut Self>, id: String, checked: Checked) {
        self.as_mut().rust_mut().checked_cache.insert(id.clone(), checked.clone());
        let Some(at) = self.find(&id) else { return };
        self.as_mut().rust_mut().rows[at].checked = checked;
        self.as_mut().rows_changed();
        self.sync_workbench();
    }

    pub(super) fn detail(mut self: Pin<&mut Self>) {
        let item = self.shown().get(self.focused.max(0) as usize).copied();
        let row = item.and_then(|i| self.theme_at(i)).cloned();
        let (name, line, preview, findings, usable) = match &row {
            Some(r) => (r.name.clone(), r.line(), r.preview.clone(), r.findings(), r.usable()),
            None => Default::default(),
        };
        let help = shown_screen(match item {
            Some(Item::Choice(_)) => Screen::ThemesChoice,
            _ if usable => Screen::Themes,
            _ => Screen::ThemesChecked,
        });
        let (name, line, preview, findings) = (QString::from(name.as_str()), QString::from(line.as_str()), QString::from(preview.as_str()), QString::from(findings.as_str()));
        if self.name != name {
            self.as_mut().rust_mut().name = name;
            self.as_mut().name_changed();
        }
        if self.line != line {
            self.as_mut().rust_mut().line = line;
            self.as_mut().line_changed();
        }
        if self.preview != preview {
            self.as_mut().rust_mut().preview = preview;
            self.as_mut().preview_changed();
        }
        if self.findings != findings {
            self.as_mut().rust_mut().findings = findings;
            self.as_mut().findings_changed();
        }
        if self.usable != usable {
            self.as_mut().rust_mut().usable = usable;
            self.as_mut().usable_changed();
        }
        if self.help != help {
            self.as_mut().rust_mut().help = help;
            self.as_mut().help_changed();
        }
    }
}
