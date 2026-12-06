use super::qobject;
use super::state::PackJob;
use crate::settings::{SettingsSource, SettingsView};
use crate::settings_source::ClientSettings;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use emusen_platform_client::galaxia::consts::DIR_SHADERS;
use emusen_platform_client::net::{Download, State as DownloadState};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

impl qobject::SettingsModel {
    pub fn shaders_ask_remove(self: Pin<&mut Self>) {
        self.mutate_shaders(false, |board, view, library| {
            board.focus_zone = 2;
            board.pack_btn = 1;
            board.accept(view, library)
        });
    }

    pub fn shaders_confirm_remove(mut self: Pin<&mut Self>, confirm: bool) {
        if !confirm {
            self.mutate_shaders(false, |board, _, _| {
                board.confirm_remove = false;
                crate::settings_shaders::ShadersOutcome::Changed
            });
            return;
        }
        if self.shaders_pack_job.is_some() || self.shaders_pack_removing {
            return;
        }
        let library = self.platform_library.to_string();
        let (open_gen, pack_dir, favs_loaded, favs, deltas, graphics_dirty, graphics_doc) = {
            let mut r = self.as_mut().rust_mut();
            let Some(mut board) = r.shaders_state.take() else { return };
            board.confirm_remove = false;
            let mut probe_view = r.view.clone();
            let mut probe_board = board.clone();
            let dirty = probe_board.finish_remove_pack(&mut probe_view);
            let dir = board.pack_dir.clone();
            let favs_loaded = board.favourites_loaded;
            let deltas = board.pending_fav_deltas.clone();
            r.shaders_pack_removing = true;
            r.shaders_state = Some(board);
            (r.shaders_open_gen, dir, favs_loaded, probe_board.favourites, deltas, dirty, probe_view.read.graphics)
        };
        self.as_mut().said(String::new());
        self.as_mut().sync_shaders_view();
        let (was_reading, asked) = self.as_mut().begin_reread_guard();
        let clients = self.clients.clone();
        let qt = self.qt_thread();
        self.clients.spawn(move || {
            let outcome = if library.is_empty() {
                crate::settings_shaders::ShadersBoard::persist_remove_pack(None, pack_dir, favs_loaded, &favs, &deltas, graphics_dirty, &graphics_doc)
            } else {
                clients.platform(&library).and_then(|p| {
                    crate::settings_shaders::ShadersBoard::persist_remove_pack(Some(&p), pack_dir, favs_loaded, &favs, &deltas, graphics_dirty, &graphics_doc)
                })
            };
            let _ = qt.queue(move |mut model| match outcome {
                Err(words) => {
                    model.as_mut().rust_mut().shaders_pack_removing = false;
                    model.as_mut().end_reread_guard_err(was_reading, asked);
                    model.as_mut().said(format!("The shader pack could not be removed: {words}"));
                    model.as_mut().refresh_inner(false);
                    if model.shaders_open_gen == open_gen && model.shaders_state.is_some() {
                        model.as_mut().spawn_shaders_open(open_gen, true);
                        model.as_mut().sync_shaders_view();
                    }
                }
                Ok(()) => {
                    let took = {
                        let mut r = model.as_mut().rust_mut();
                        r.shaders_pack_removing = false;
                        r.shaders_pack_commit_gen = r.shaders_pack_commit_gen.wrapping_add(1);
                        let same_open = r.shaders_open_gen == open_gen;
                        r.shaders_open_gen = r.shaders_open_gen.wrapping_add(1);
                        r.shaders_loading = false;
                        if same_open {
                            if let Some(mut board) = r.shaders_state.take() {
                                board.finish_remove_pack(&mut r.view);
                                r.shaders_state = Some(board);
                                true
                            } else {
                                false
                            }
                        } else {
                            r.view.read.pack.clear();
                            r.view.read.levers.clear();
                            false
                        }
                    };
                    if took {
                        model.as_mut().sync_shaders_view();
                        if model.shaders_shown {
                            model.as_mut().sync_shaders_preview(true);
                        }
                    }
                    let refreshed = model.as_mut().finish_async_save(was_reading, asked);
                    if !refreshed {
                        model.refresh();
                    }
                }
            });
        });
    }

    pub fn shaders_open_folder(mut self: Pin<&mut Self>) {
        let library = self.platform_library.to_string();
        let dir = if !library.is_empty() {
            self.clients
                .platform(&library)
                .ok()
                .and_then(|p| p.directory(DIR_SHADERS).ok().flatten())
        } else {
            None
        }
        .or_else(|| self.shaders_state.as_ref().and_then(|b| b.pack_dir.as_ref().and_then(|p| p.parent().map(std::path::Path::to_path_buf))));
        let Some(path) = dir else { return };
        let _ = std::fs::create_dir_all(&path);
        self.as_mut().open_folder(QString::from(path.to_string_lossy().as_ref()));
    }

    pub(super) fn set_shaders_pack_error(mut self: Pin<&mut Self>, message: String) {
        {
            let mut r = self.as_mut().rust_mut();
            if let Some(board) = r.shaders_state.as_mut() {
                board.focus_zone = 2;
                board.pack_btn = 2;
                board.pack_transfer = crate::settings_shaders::PackTransfer { error_words: message, ..Default::default() };
            }
        }
        self.sync_shaders_view();
    }

    pub fn shaders_pack_action(self: Pin<&mut Self>) {
        if self.shaders_pack_job.is_some() {
            self.shaders_cancel_pack_download();
        } else {
            self.shaders_download_pack();
        }
    }

    pub fn shaders_cancel_pack_download(mut self: Pin<&mut Self>) {
        let signalled = {
            let mut r = self.as_mut().rust_mut();
            if let Some(job) = r.shaders_pack_job.as_ref() {
                job.cancelled.store(true, Ordering::Release);
                job.download.cancel();
                if let Some(board) = r.shaders_state.as_mut() {
                    board.focus_zone = 2;
                    board.pack_btn = 2;
                    if board.pack_transfer.downloading {
                        board.pack_transfer.progress_words = "Cancelling\u{2026}".to_owned();
                    }
                }
                true
            } else {
                false
            }
        };
        if signalled {
            self.sync_shaders_view();
        }
    }

    pub fn shaders_download_pack(mut self: Pin<&mut Self>) {
        if self.shaders_pack_job.is_some() || self.shaders_pack_removing || self.shaders_state.is_none() {
            return;
        }
        let library = self.platform_library.to_string();
        if library.is_empty() {
            self.set_shaders_pack_error("Missing platform library.".to_owned());
            return;
        }
        let platform = match self.clients.platform(&library) {
            Ok(p) => p,
            Err(e) => {
                self.set_shaders_pack_error(format!("Could not load platform: {e}"));
                return;
            }
        };
        let custom_url = self.shaders_pack_url.to_string();
        let url = if custom_url.trim().is_empty() {
            crate::shader_pack::LIBRETRO_SHADER_PACK_URL.to_owned()
        } else {
            custom_url
        };
        let download = match Download::start(&platform, &serde_json::json!({ "url": url, "timeout_ms": 300_000 })) {
            Ok(d) => Arc::new(d),
            Err(e) => {
                self.set_shaders_pack_error(format!("Could not start download: {e}"));
                return;
            }
        };
        let (was_reading, asked) = self.as_mut().begin_reread_guard();
        let cancelled = Arc::new(AtomicBool::new(false));
        let (open_gen, pack_gen, board_snap, view_snap) = {
            let mut r = self.as_mut().rust_mut();
            let pack_gen = r.shaders_pack_gen.wrapping_add(1);
            r.shaders_pack_gen = pack_gen;
            r.shaders_pack_job = Some(PackJob { download: download.clone(), cancelled: cancelled.clone() });
            if let Some(board) = r.shaders_state.as_mut() {
                board.confirm_remove = false;
                board.focus_zone = 2;
                board.pack_btn = 2;
                board.pack_transfer = crate::settings_shaders::PackTransfer {
                    downloading: true,
                    extracting: false,
                    progress_pct: 0.0,
                    progress_words: "Starting download\u{2026}".to_owned(),
                    error_words: String::new(),
                };
            }
            (r.shaders_open_gen, pack_gen, r.shaders_state.clone(), r.view.clone())
        };
        self.as_mut().sync_shaders_view();
        let Some(board_snap) = board_snap else {
            self.as_mut().rust_mut().shaders_pack_job = None;
            self.as_mut().end_reread_guard_err(was_reading, asked);
            return;
        };
        let qt = self.qt_thread();
        self.clients.spawn(move || {
            run_pack_transfer(platform, download, cancelled, qt, open_gen, pack_gen, was_reading, asked, board_snap, view_snap);
        });
    }
}

fn pack_progress_display(received: u64, total: Option<u64>) -> (f64, String) {
    match total {
        Some(t) if t > 0 => {
            let pct = ((received as f64 / t as f64) * 100.0).clamp(0.0, 100.0);
            let words = format!(
                "Downloading {} of {} ({pct:.0}%)",
                crate::settings_shaders::format_bytes(received),
                crate::settings_shaders::format_bytes(t)
            );
            (pct, words)
        }
        _ => (0.0, format!("Downloading {}\u{2026}", crate::settings_shaders::format_bytes(received))),
    }
}

fn pack_failure_words(download: &Download) -> String {
    match download.failure() {
        Ok(Some(why)) => match why["message"].as_str() {
            Some(msg) => format!("Download failed: {msg}"),
            None => format!("Download failed: {why}"),
        },
        Ok(None) => "Download failed.".to_owned(),
        Err(e) => format!("Download failed: {e}"),
    }
}

#[allow(clippy::too_many_arguments)]
fn run_pack_transfer(
    platform: Arc<emusen_platform_client::Platform>,
    download: Arc<Download>,
    cancelled: Arc<AtomicBool>,
    qt: cxx_qt::CxxQtThread<qobject::SettingsModel>,
    open_gen: u64,
    pack_gen: u64,
    was_reading: bool,
    asked: u64,
    mut board_snap: crate::settings_shaders::ShadersBoard,
    mut view_snap: SettingsView,
) {
    let finish_idle = |error_words: String| {
        let _ = qt.queue(move |mut model| {
            let (sync, need_refresh) = {
                let mut r = model.as_mut().rust_mut();
                r.shaders_pack_job = None;
                let sync = if r.shaders_pack_gen == pack_gen && r.shaders_open_gen == open_gen {
                    if let Some(board) = r.shaders_state.as_mut() {
                        board.pack_transfer = crate::settings_shaders::PackTransfer { error_words, ..Default::default() };
                    }
                    true
                } else {
                    false
                };
                (sync, was_reading && r.asked == asked)
            };
            model.as_mut().end_reread_guard_err(was_reading, asked);
            if sync {
                model.as_mut().sync_shaders_view();
            }
            if need_refresh {
                model.as_mut().refresh_inner(false);
            }
        });
    };

    let (mut last_pct, mut last_words) = (-1.0_f64, String::new());
    let state = loop {
        if cancelled.load(Ordering::Acquire) {
            download.cancel();
            break DownloadState::Cancelled;
        }
        match download.wait(100) {
            DownloadState::Running => {
                let (_, received, total) = download.progress();
                if received > crate::shader_pack::MAX_SHADER_PACK_BYTES || total.is_some_and(|t| t > crate::shader_pack::MAX_SHADER_PACK_BYTES) {
                    download.cancel();
                    finish_idle(format!("Shader pack download exceeds {} limit.", crate::settings_shaders::format_bytes(crate::shader_pack::MAX_SHADER_PACK_BYTES)));
                    return;
                }
                let (pct, words) = pack_progress_display(received, total);
                if words != last_words || (pct - last_pct).abs() >= 0.5 {
                    last_pct = pct;
                    last_words = words.clone();
                    let _ = qt.queue(move |mut model| {
                        if model.shaders_pack_gen != pack_gen || model.shaders_open_gen != open_gen {
                            return;
                        }
                        {
                            let mut r = model.as_mut().rust_mut();
                            if let Some(board) = r.shaders_state.as_mut() {
                                board.pack_transfer.progress_pct = pct;
                                board.pack_transfer.progress_words = words;
                            }
                        }
                        model.as_mut().sync_shaders_view();
                    });
                }
            }
            other => break other,
        }
    };

    if cancelled.load(Ordering::Acquire) || state == DownloadState::Cancelled {
        finish_idle(String::new());
        return;
    }
    if state != DownloadState::Done {
        finish_idle(pack_failure_words(&download));
        return;
    }
    let bytes = match download.body() {
        Ok(Some(b)) => b,
        Ok(None) => {
            finish_idle("Downloaded shader pack was empty.".to_owned());
            return;
        }
        Err(e) => {
            finish_idle(format!("Could not read downloaded shader pack: {e}"));
            return;
        }
    };
    if bytes.len() as u64 > crate::shader_pack::MAX_SHADER_PACK_BYTES {
        drop(bytes);
        finish_idle(format!("Shader pack download exceeds {} limit.", crate::settings_shaders::format_bytes(crate::shader_pack::MAX_SHADER_PACK_BYTES)));
        return;
    }
    if cancelled.load(Ordering::Acquire) {
        finish_idle(String::new());
        return;
    }
    let _ = qt.queue(move |mut model| {
        if model.shaders_pack_gen != pack_gen || model.shaders_open_gen != open_gen {
            return;
        }
        {
            let mut r = model.as_mut().rust_mut();
            if let Some(board) = r.shaders_state.as_mut() {
                board.pack_transfer.downloading = false;
                board.pack_transfer.extracting = true;
                board.pack_transfer.progress_pct = 100.0;
                board.pack_transfer.progress_words = "Extracting shader pack\u{2026}".to_owned();
            }
        }
        model.as_mut().sync_shaders_view();
    });

    let dest_pack_dir = match platform.directory(DIR_SHADERS) {
        Ok(Some(dir)) => dir.join("pack"),
        Ok(None) => {
            finish_idle("Could not locate Shaders directory.".to_owned());
            return;
        }
        Err(e) => {
            finish_idle(format!("Could not locate Shaders directory: {e}"));
            return;
        }
    };
    let extracted = crate::shader_pack::extract_shader_pack_zip(&bytes, &dest_pack_dir);
    drop(bytes);
    if let Err(e) = extracted {
        finish_idle(format!("Could not extract shader pack: {e}"));
        return;
    }

    let source = ClientSettings::on(platform.clone());
    let new_pack = source.pack();
    let new_levers: std::collections::BTreeMap<String, Result<Vec<serde_json::Value>, String>> = crate::settings_shaders::chosen_presets(&view_snap.read.graphics)
        .into_iter()
        .map(|stored| {
            let params = source.preset_parameters(crate::display::pack_preset(&stored).unwrap_or_default());
            (stored, params)
        })
        .collect();
    view_snap.read.pack = new_pack.clone();
    view_snap.read.levers = new_levers.clone();
    board_snap.clear_managed_meta_cache();
    let open_data = crate::settings_shaders::ShadersBoard::collect_open_data(Some(&platform), &view_snap, &board_snap, true);

    let _ = qt.queue(move |mut model| {
        let (took, persist_favs, need_refresh) = {
            let mut r = model.as_mut().rust_mut();
            r.shaders_pack_job = None;
            r.shaders_pack_commit_gen = r.shaders_pack_commit_gen.wrapping_add(1);
            r.shaders_open_gen = r.shaders_open_gen.wrapping_add(1);
            r.shaders_loading = false;
            r.view.read.pack = new_pack;
            r.view.read.levers = new_levers;
            let (took, persist_favs) = if let Some(mut board) = r.shaders_state.take() {
                board.clear_managed_meta_cache();
                let persist = board.apply_open_data(open_data, &r.view);
                board.pack_transfer = Default::default();
                board.sync_preview_stored_in_memory(&r.view);
                r.shaders_state = Some(board);
                (true, persist)
            } else {
                (false, None)
            };
            (took, persist_favs, was_reading && r.asked == asked)
        };
        model.as_mut().end_reread_guard_err(was_reading, asked);
        if took {
            model.as_mut().sync_shaders_view();
            model.as_mut().maybe_fetch_shaders_meta();
            if model.shaders_shown {
                model.as_mut().sync_shaders_preview(true);
            }
        }
        if let Some(favs) = persist_favs {
            model.as_mut().spawn_save_favourites(favs);
        }
        if need_refresh {
            model.as_mut().refresh_inner(false);
        }
    });
}
