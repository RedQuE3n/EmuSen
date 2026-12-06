use super::qobject::{self, Tool as Shown};
use super::list;
use crate::tools::cores::backend::{Backend, Clients, Scripted};
use crate::tools::cores::{Cores, Host};
use crate::tools::{Source, Tool};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QUrl};
use std::sync::Arc;

/// The Cores source over the back end, or over the world a file holds.
fn cores_source(platform_library: &str, cores: &str, world: &str) -> Result<Box<dyn Source>, String> {
    let backend: Box<dyn Backend> = if world.is_empty() {
        let platform = emusen_platform_client::Platform::load(platform_library).map_err(|e| e.to_string())?;
        let config = crate::clients::runtime_config(&platform, cores)?;
        let api = emusen_crystal_client::Api::load(platform_library).map_err(|e| e.to_string())?;
        let runtime = crate::clients::runtime(&api, &config)?.0;
        Box::new(Clients { runtime, platform })
    } else {
        Box::new(Scripted::open(world)?)
    };
    Ok(Box::new(Cores::new(backend, Host::default())))
}

/// The Scraper over the clients, its runs given the scraper's test seam where `test` names one.
fn scraper_source(platform_library: &str, cores: &str, test: &str) -> Result<Box<dyn Source>, String> {
    let source = Arc::new(crate::clients::source_for(platform_library, cores)?);
    Ok(Box::new(crate::tools::scraper::Scraper::new(source, serde_json::from_str(test).ok())))
}

/// Cheats over the clients, its database downloaded from `url` where one is named.
fn cheats_source(platform_library: &str, cores: &str, url: &str) -> Result<Box<dyn Source>, String> {
    let url = Some(url.to_owned()).filter(|u| !u.is_empty());
    Ok(Box::new(crate::tools::cheats::Cheats::new(Arc::new(crate::clients::source_for(platform_library, cores)?), url)))
}

/// The tool of jobs of `key`, its jobs started by the platform library's tools, or from the world a file holds.
fn jobs_source(platform_library: &str, cores: &str, world: &str, key: &str) -> Result<Box<dyn Source>, String> {
    let starter: crate::tools::jobs::Starter = if world.is_empty() {
        let platform = emusen_platform_client::Platform::load(platform_library).map_err(|e| e.to_string())?;
        Box::new(move |request| crate::tools::cores::backend::platform_job(&platform, request))
    } else {
        let scripted = Scripted::open(world)?;
        Box::new(move |request| scripted.start(request))
    };
    let mut jobs = crate::tools::jobs::Jobs::new(key, starter).ok_or_else(|| format!("{key} is no tool of jobs"))?;
    if world.is_empty()
        && matches!(key, crate::tools::jobs::LIBRARY_TOOL | crate::tools::jobs::PACKAGES_TOOL | crate::tools::jobs::COMPRESSED_TOOL)
    {
        jobs.attach_client(platform_library, cores);
    }
    Ok(Box::new(jobs))
}

impl qobject::ToolModel {
    pub(super) fn opened(mut self: Pin<&mut Self>) {
        if !self.open {
            return;
        }
        let jobs = self.jobs.to_string();
        if self.tool == Shown::Jobs && self.shown_jobs != jobs {
            let mut rust = self.as_mut().rust_mut();
            let was = std::mem::replace(&mut rust.shown_jobs, jobs.clone());
            if let Some(tool) = rust.shown.take() {
                rust.parked.insert(was, tool);
            }
            rust.shown = rust.parked.remove(&jobs);
        }
        if self.shown.is_none() {
            let made = match self.tool {
                Shown::Cores => cores_source(&self.platform_library.to_string(), &self.cores.to_string(), &self.world.to_string()),
                Shown::Jobs if jobs == crate::home_card::CHEATS => cheats_source(&self.platform_library.to_string(), &self.cores.to_string(), &self.cheats_url.to_string()),
                Shown::Jobs if jobs == crate::home_card::SCRAPER => scraper_source(&self.platform_library.to_string(), &self.cores.to_string(), &self.scraper_test.to_string()),
                Shown::Jobs => jobs_source(&self.platform_library.to_string(), &self.cores.to_string(), &self.world.to_string(), &jobs),
                _ => Err("no tool is named".to_owned()),
            };
            match made {
                Ok(source) => {
                    let e = self.eclipse;
                    let counts = crate::tools::cores::eclipse::parse_console_counts(&self.console_counts.to_string());
                    let mut tool = Tool::new(source);
                    tool.set_eclipse(e);
                    tool.set_console_counts(counts);
                    self.as_mut().rust_mut().shown = Some(tool);
                }
                Err(words) => put!(self, problem, QString::from(words.as_str()), problem_changed),
            }
        }
        self.as_mut().apply_eclipse_state(true);
    }

    fn apply_eclipse_state(mut self: Pin<&mut Self>, refresh: bool) {
        let e = self.eclipse;
        let counts = crate::tools::cores::eclipse::parse_console_counts(&self.console_counts.to_string());
        let cheats_game = self.cheats_game.to_string();
        let session_game = self.session_game.to_string();
        let master_on = self.master_cheats;
        let is_open = self.open;
        if let Some(tool) = self.as_mut().rust_mut().shown.as_mut() {
            tool.set_eclipse(e);
            tool.set_console_counts(counts);
            if refresh || !is_open {
                tool.eclipse_set_cheats_target_no_refresh(&cheats_game, &session_game, master_on);
                if refresh {
                    tool.refresh();
                }
            } else {
                tool.eclipse_set_cheats_target(&cheats_game, &session_game, master_on);
            }
        }
        self.fill();
    }

    pub(super) fn sync_eclipse(self: Pin<&mut Self>) {
        self.apply_eclipse_state(false);
    }

    /// Queues a QML mutation after the current event to avoid re-entrant fills and card/screen double-handling.
    fn with(self: Pin<&mut Self>, change: impl FnOnce(&mut Tool<Box<dyn Source>>) -> Option<String> + Send + 'static) {
        let _ = self.qt_thread().queue(move |model| model.change(change));
    }

    fn change(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Tool<Box<dyn Source>>) -> Option<String>) {
        let is_file_host = |h: &str| {
            matches!(
                h,
                crate::tools::CHOOSE_PATCH_FILE | crate::tools::CHEATS_LOAD_CHT_FILE | crate::tools::CHEATS_SAVE_CHT_FILE
            )
        };
        let (host, lib_dirty, file_dialog, cheats_dirty, master_dirty) = {
            let mut rust = self.as_mut().rust_mut();
            let Some(tool) = rust.shown.as_mut() else { return };
            let host = change(tool);
            let lib_dirty = tool.source.take_library_changed();
            let dlg = host.as_deref().filter(|h| is_file_host(h)).and_then(|h| tool.eclipse_file_dialog(h));
            let cheats_dirty = tool.source.take_cheats_changed();
            let master_dirty = tool.source.take_master_changed();
            (host, lib_dirty, dlg, cheats_dirty, master_dirty)
        };
        self.as_mut().fill();
        if lib_dirty {
            self.as_mut().library_changed();
        }
        if let Some(path) = cheats_dirty {
            self.as_mut().cheats_changed(QString::from(path.as_str()));
        }
        if let Some(on) = master_dirty {
            self.as_mut().rust_mut().master_cheats = on;
            self.as_mut().master_cheats_changed();
            self.as_mut().cheats_master_toggled(on);
        }
        if let Some(h) = host.as_deref().filter(|h| is_file_host(h)) {
            self.as_mut().rust_mut().active_file_host = h.to_owned();
            let spec = file_dialog.unwrap_or_default();
            let qtitle = QString::from(spec.title.as_str());
            let qfolder = QString::from(spec.folder.as_str());
            let url = if spec.folder.is_empty() {
                QUrl::default()
            } else {
                QUrl::from(&crate::folders::ffi::url_of(&qfolder))
            };
            let qfilters = list(&spec.filters);
            let mode = i32::from(spec.save_mode);
            let qsuffix = QString::from(spec.default_suffix.as_str());
            put!(self, file_dialog_title, qtitle, file_dialog_title_changed);
            put!(self, file_dialog_folder, url, file_dialog_folder_changed);
            put!(self, file_dialog_filters, qfilters, file_dialog_filters_changed);
            put!(self, file_dialog_mode, mode, file_dialog_mode_changed);
            put!(self, file_dialog_default_suffix, qsuffix, file_dialog_default_suffix_changed);
            if self.file_catching {
                put!(self, file_asked, qfolder, file_asked_changed);
                put!(self, file_waiting, true, file_waiting_changed);
                self.as_mut().take_file_answer();
            } else {
                self.as_mut().choose_patch_file();
            }
            return;
        }
        if let Some(rest) = host.as_deref().and_then(|k| k.strip_prefix(crate::tools::cores::CORE_OPTIONS_PREFIX)) {
            let (sys, core) = rest.split_once(':').unwrap_or((rest, ""));
            self.as_mut().core_options_asked(QString::from(sys), QString::from(core));
        } else if let Some(path) = host.as_deref().and_then(|k| k.strip_prefix(crate::tools::cores::OPEN_FOLDER)) {
            self.as_mut().open_folder(QString::from(path));
        } else if let Some(key) = host.as_deref() {
            self.as_mut().host_asked(QString::from(key));
        }
    }

    pub fn focus(self: Pin<&mut Self>, index: i32) {
        if self.filling {
            return;
        }
        self.with(move |t| {
            t.set_focus(index.max(0) as usize);
            None
        });
    }

    pub fn activate(self: Pin<&mut Self>, index: i32) {
        self.with(move |t| t.activate(index.max(0) as usize));
    }

    pub fn choose_section(self: Pin<&mut Self>, label: &QString) {
        let label = label.to_string();
        self.with(move |t| {
            t.choose_section(&label);
            None
        });
    }

    pub fn search(self: Pin<&mut Self>, words: &QString) {
        let words = words.to_string();
        self.with(move |t| {
            t.set_search(&words);
            None
        });
    }

    pub fn act(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.with(move |t| {
            match key.as_str() {
                crate::tools::MORE => t.more(),
                crate::tools::LIST => t.list(),
                crate::tools::APPLY => t.apply(),
                other => {
                    t.shoulder(other);
                }
            }
            None
        });
    }

    /// At once, not after the event: the focus has already moved, and a later press must find the state it left.
    pub fn keys_focused(self: Pin<&mut Self>, keys: bool) {
        self.change(move |t| {
            t.focus_keys(keys);
            None
        });
    }

    pub fn end_search(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.end_search();
            None
        });
    }

    pub fn apply(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.apply();
            None
        });
    }

    pub fn answer(self: Pin<&mut Self>, index: i32) {
        self.with(move |t| {
            t.answer(index);
            None
        });
    }

    pub fn card_focus(self: Pin<&mut Self>, index: i32) {
        self.with(move |t| {
            t.card_focus(index.max(0) as usize);
            None
        });
    }

    pub fn card_choose(self: Pin<&mut Self>, index: i32) {
        self.with(move |t| t.card_choose(index.max(0) as usize));
    }

    pub fn card_step(self: Pin<&mut Self>, index: i32, by: i32) {
        self.with(move |t| {
            t.card_step(index.max(0) as usize, by);
            None
        });
    }

    pub fn card_back(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.card_back();
            None
        });
    }

    pub fn poll(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.poll();
            None
        });
    }

    pub fn eclipse_choose_filter(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.with(move |t| {
            t.eclipse_choose_filter(&key);
            None
        });
    }

    pub fn eclipse_toggle_view(self: Pin<&mut Self>) {
        self.with(move |t| {
            t.eclipse_toggle_view();
            None
        });
    }

    pub fn eclipse_focus_console(self: Pin<&mut Self>, console: &QString) {
        let console = console.to_string();
        self.with(move |t| {
            t.eclipse_focus_console(&console);
            None
        });
    }

    pub fn eclipse_focus_core(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.with(move |t| {
            t.eclipse_focus_core(&key);
            None
        });
    }

    pub fn eclipse_focus_zone(self: Pin<&mut Self>, zone: &QString) {
        let zone = zone.to_string();
        self.with(move |t| {
            t.eclipse_focus_zone(&zone);
            None
        });
    }

    pub fn eclipse_focus_zone_code(self: Pin<&mut Self>, code: i32) {
        self.with(move |t| {
            t.eclipse_focus_zone_code(code);
            None
        });
    }

    pub fn eclipse_act(self: Pin<&mut Self>, action: &QString, key: &QString) {
        let action = action.to_string();
        let key = key.to_string();
        self.with(move |t| t.eclipse_act(&action, (!key.is_empty()).then_some(key.as_str())));
    }

    pub fn eclipse_act_code(self: Pin<&mut Self>, code: i32, key: &QString) {
        let key = key.to_string();
        self.with(move |t| t.eclipse_act_code(code, (!key.is_empty()).then_some(key.as_str())));
    }

    pub fn eclipse_action_key(self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        self.with(move |t| t.eclipse_action_key(&key));
    }

    pub fn eclipse_navigate(self: Pin<&mut Self>, dir: &QString) {
        let dir = dir.to_string();
        self.with(move |t| t.eclipse_navigate(&dir));
    }

    pub fn eclipse_nav(self: Pin<&mut Self>, code: i32) {
        self.with(move |t| t.eclipse_nav(code));
    }

    pub fn eclipse_set_field(self: Pin<&mut Self>, field: i32, text: &QString) {
        let text = text.to_string();
        self.with(move |t| {
            t.eclipse_set_field(field, &text);
            None
        });
    }

    pub fn typed(self: Pin<&mut Self>, kept: bool, words: &QString) {
        let words = words.to_string();
        self.with(move |t| {
            t.typed(kept, &words);
            None
        });
    }

    pub fn typing_display(&self, words: &QString, secret: bool) -> QString {
        if !secret {
            return words.clone();
        }
        QString::from("\u{2022}".repeat(words.to_string().chars().count()).as_str())
    }

    pub fn add_patch_url(self: Pin<&mut Self>, url: &QUrl) {
        let path = crate::folders::ffi::path_of_url(url).to_string();
        if path.is_empty() {
            self.cancel_patch_file();
            return;
        }
        let host = self.active_file_host.clone();
        self.with(move |t| {
            t.eclipse_file_chosen(&host, Some(&path));
            None
        });
    }

    pub fn add_patch_path(mut self: Pin<&mut Self>, path: &QString) {
        let path = path.to_string();
        put!(self, file_waiting, false, file_waiting_changed);
        if path.is_empty() {
            self.cancel_patch_file();
            return;
        }
        let host = self.active_file_host.clone();
        self.with(move |t| {
            t.eclipse_file_chosen(&host, Some(&path));
            None
        });
    }

    pub fn cancel_patch_file(mut self: Pin<&mut Self>) {
        put!(self, file_waiting, false, file_waiting_changed);
        let host = self.active_file_host.clone();
        self.with(move |t| {
            t.eclipse_file_chosen(&host, None);
            None
        });
    }

    pub(super) fn take_file_answer(mut self: Pin<&mut Self>) {
        if self.file_catching && self.file_waiting && !self.file_answer.is_empty() {
            let answer = self.file_answer.clone();
            put!(self, file_answer, QString::default(), file_answer_changed);
            self.as_mut().add_patch_path(&answer);
        }
    }
}
