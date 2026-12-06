//! OpenEmu / OpenVGDB cover failover queue, database download, and worker loop.

use super::{Failover, Phase};
use crate::client::Wire;
use crate::consoles::{self, Core};
use crate::kinds;
use crate::openemu;
use crate::ScraperInner;
use emusen_galaxia::files::file_exists;
use std::sync::Arc;
use std::time::Duration;

impl ScraperInner {
    /// The cover found for a game from any source, the player's choices aside: a game that borrows a cover or shows a picture of its own as one still lacks its cover (EmuSen_Backend.md §30.6).
    pub(super) fn cover_found(&self, rom: &str, cores: &[Core]) -> Option<String> {
        let system = self.route(rom, cores)?;
        let game = crate::media::Game { file: rom, folder_path: self.settings().folder_of(rom), folder: false };
        self.found_in(&system.esde_system, &game, kinds::COVER.esde_type, cores).map(|f| f.path)
    }

    /// `FailoverFor`: the games of this run with no cover found handed to OpenEmu's sources, each once.
    pub(super) fn failover_for(self: &Arc<Self>, roms: Vec<String>) {
        let settings = self.settings();
        if !settings.openemu || self.progress().phase != Phase::Running {
            return;
        }
        let cores = consoles::cores(&settings.cores);
        for rom in roms {
            if self.cover_found(&rom, &cores).is_some() || self.progress().failover_pending.contains(&rom) {
                continue;
            }
            let Some(core) = self.route(&rom, &cores).and_then(|s| consoles::core_of(&cores, &s.id)).cloned() else { continue };
            if self.ask_for_cover(&rom, core) {
                let mut p = self.progress();
                p.failover_pending.insert(rom);
                p.failover_asked += 1;
                self.touch(&mut p);
            }
        }
    }

    fn ask_for_cover(self: &Arc<Self>, rom: &str, core: Core) -> bool {
        if core.openvgdb_systems.is_empty() {
            return false;
        }
        if let Ok(library) = self.library() {
            let known = library.get_request(&serde_json::json!({ "what": "cover_lookup", "path": rom }).to_string()).unwrap_or_default();
            if known != "null" && !known.is_empty() {
                return false;
            }
        }
        let mut f = self.runs.failover.lock().unwrap_or_else(|p| p.into_inner());
        if f.running {
            if !f.asked.insert(rom.to_string()) {
                return false;
            }
            f.queue.push_back((rom.to_string(), core));
            return true;
        }
        f.waiting.push((rom.to_string(), core));
        if !f.downloading {
            if file_exists(&openemu::default_path()) {
                self.start_failover(&mut f);
            } else {
                f.downloading = true;
                let cancel = Arc::new(emusen_net::Progress::default());
                *self.runs.failover_cancel.lock().unwrap_or_else(|p| p.into_inner()) = Some(cancel.clone());
                let me = Arc::clone(self);
                let old = self.runs.failover_download.lock().unwrap_or_else(|p| p.into_inner()).replace(
                    emusen_galaxia::diag::spawn_comm(
                        "emu-scrape",
                        "scrape-worker:failover-dl",
                        emusen_galaxia::diag::ThreadRole::ScrapeWorker,
                        move || me.download_for_failover(cancel),
                    ),
                );
                drop(f);
                if let Some(h) = old {
                    let _ = h.join();
                }
                return true;
            }
        }
        true
    }

    fn start_failover(self: &Arc<Self>, f: &mut Failover) {
        f.running = true;
        self.runs.failover_stop.reset();
        for (rom, core) in std::mem::take(&mut f.waiting) {
            if f.asked.insert(rom.clone()) {
                f.queue.push_back((rom, core));
            }
        }
        let me = Arc::clone(self);
        *self.runs.failover_thread.lock().unwrap_or_else(|p| p.into_inner()) = Some(
            emusen_galaxia::diag::spawn_comm(
                "emu-scrape",
                "scrape-worker:failover",
                emusen_galaxia::diag::ThreadRole::ScrapeWorker,
                move || me.failover_worker(),
            ),
        );
    }

    fn download_for_failover(self: &Arc<Self>, cancel: Arc<emusen_net::Progress>) {
        let wire = Wire::of(&self.settings());
        let result = openemu::download(self.sqlite.clone(), &wire, &openemu::default_path(), &cancel);
        let mut f = self.runs.failover.lock().unwrap_or_else(|p| p.into_inner());
        f.downloading = false;
        match result {
            Ok(_) => {
                if !cancel.is_cancelled() && !self.runs.failover_stop.is_stopped() && self.settings().openemu && self.is_running() {
                    self.start_failover(&mut f);
                }
            }
            Err(words) => {
                let waiting = std::mem::take(&mut f.waiting);
                drop(f);
                for (rom, _) in waiting {
                    self.failover_arrived(openemu::Result { rom, outcome: openemu::Outcome::Failed, rom_name: None, saved: None, detail: Some(words.clone()) });
                }
            }
        }
    }

    fn failover_worker(&self) {
        let stop = self.runs.failover_stop.clone();
        let wire = Wire::of(&self.settings());
        let artwork = self.openemu_root();
        let mut db: Option<openemu::Database> = None;
        loop {
            if stop.is_stopped() {
                break;
            }
            let next = self.runs.failover.lock().unwrap_or_else(|p| p.into_inner()).queue.pop_front();
            let Some((rom, core)) = next else {
                if stop.wait(Duration::from_millis(20)) {
                    break;
                }
                continue;
            };
            if db.is_none() {
                db = openemu::Database::open(self.sqlite.clone(), &openemu::default_path());
            }
            let result = match &db {
                None => openemu::Result { rom: rom.clone(), outcome: openemu::Outcome::Failed, rom_name: None, saved: None, detail: Some("OpenVGDB is not downloaded".into()) },
                Some(database) => match openemu::look_up(database, &wire, &rom, &core, &artwork, &stop) {
                    Ok(r) => r,
                    Err(None) => break,
                    Err(Some(words)) => openemu::Result { rom: rom.clone(), outcome: openemu::Outcome::Failed, rom_name: None, saved: None, detail: Some(words) },
                },
            };
            if result.outcome != openemu::Outcome::Failed {
                if let Ok(library) = self.library() {
                    let request = serde_json::json!({ "op": "record_cover_lookup", "path": rom, "outcome": result.outcome.word(), "rom_name": result.rom_name });
                    let _ = library.change_request(&request.to_string());
                }
            }
            self.failover_arrived(result);
        }
    }

    fn failover_arrived(&self, result: openemu::Result) {
        let mut p = self.progress();
        if !p.failover_pending.remove(&result.rom) {
            return;
        }
        if result.saved.is_some() {
            p.failover_found += 1;
            if let Some(row) = p.recent.iter_mut().find(|r| r.path == result.rom) {
                row.from_failover = true;
            }
        }
        if p.failover_pending.is_empty() && !p.workers_live && p.phase == Phase::Running {
            let end = if p.why.is_none() { Phase::Done } else { Phase::Stopped };
            self.end_run(&mut p, end);
        } else {
            self.touch(&mut p);
        }
    }

    pub(crate) fn stop_failover(&self) {
        self.runs.failover_stop.stop();
        if let Some(cancel) = self.runs.failover_cancel.lock().unwrap_or_else(|p| p.into_inner()).take() {
            cancel.cancel();
        }
        if let Some(h) = self.runs.failover_download.lock().unwrap_or_else(|p| p.into_inner()).take() {
            let _ = h.join();
        }
        if let Some(h) = self.runs.failover_thread.lock().unwrap_or_else(|p| p.into_inner()).take() {
            let _ = h.join();
        }
        let mut f = self.runs.failover.lock().unwrap_or_else(|p| p.into_inner());
        f.running = false;
        f.downloading = false;
        f.queue.clear();
        f.waiting.clear();
        f.asked.clear();
    }
}
