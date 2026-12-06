//! Per-game hashing, ScreenScraper lookup, media download, throttling, and rename tracking.

use super::workers::backoff;
use super::{Activity, Choices, Finished, MAX_ATTEMPTS, Outcome, Turn, Workers};
use crate::client::{self, Hashes, MediaOutcome};
use crate::clock::Stop;
use crate::consoles;
use crate::kinds::{self, Kind};
use crate::openemu;
use crate::quota::{BUSY_WAIT, Status, TOO_MANY_WAIT};
use crate::redact::redact;
use crate::rules;
use crate::runlog::Lane;
use crate::store::{Key, Queued, Record, State, Stored};
use crate::{ScraperInner, layout};
use emusen_galaxia::files::{file_exists, file_info};
use emusen_galaxia::path_key;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

impl ScraperInner {
    pub(super) fn process(self: &Arc<Self>, item: &Queued, w: &Arc<Workers>, lane: &mut Lane) -> Turn {
        match self.process_inner(item, w, lane) {
            Ok(Some(result)) => Turn::Done(result),
            Ok(None) => Turn::Cancelled,
            Err(words) => Turn::Io(words),
        }
    }

    /// The hashes of a file, its SHA-1 too, the run's stop asked every 64 KiB; none when stopped.
    fn hashes(rom: &str, stop: &Stop) -> Result<Option<Hashes>, String> {
        match emusen_galaxia::rom_hash::hashes_with(rom, None, true, &|| stop.is_stopped()) {
            Ok(h) => Ok(Some(Hashes { md5: h.md5, crc32: h.crc32, sha1: h.sha1.unwrap_or_default(), size: h.size })),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => Ok(None),
            Err(e) => Err(io(e, rom)),
        }
    }

    /// A file read once for its three hashes, which the path index keeps at its size and time, beside its fingerprint where its key is one; none when stopped.
    fn hash_once(&self, rom: &str, key: Option<&Key>, bytes: i64, modified: i64, w: &Workers, lane: &mut Lane) -> Result<Option<Hashes>, String> {
        let began = Instant::now();
        let hashed = ScraperInner::hashes(rom, &w.stop)?;
        lane.hashed(began.elapsed(), hashed.as_ref().map_or(0, |h| h.size));
        if let Some(h) = &hashed {
            let store = self.store();
            match key.filter(|k| k.is_fingerprint()) {
                Some(k) => store.fill_hashes(rom, bytes, modified, k.fingerprint_text(), &h.md5, &h.crc32, &h.sha1).map(|_| ()),
                None => store.remember_file(rom, bytes, modified, &h.md5, &h.crc32, &h.sha1),
            }
            .map_err(|e| e.words())?;
        }
        Ok(hashed)
    }

    /// A big file's two ends read for its fingerprint, which the path index keeps at its size and time (§9.12).
    fn fingerprint_once(&self, rom: &str, bytes: i64, modified: i64, lane: &mut Lane) -> Result<String, String> {
        let began = Instant::now();
        let (fingerprint, read) = crate::fingerprint::of(rom, bytes as u64).map_err(|e| io(e, rom))?;
        lane.fingerprinted(began.elapsed(), read);
        self.store().remember_fingerprint(rom, bytes, modified, &fingerprint).map_err(|e| e.words())?;
        Ok(fingerprint)
    }

    fn process_inner(self: &Arc<Self>, item: &Queued, w: &Arc<Workers>, lane: &mut Lane) -> Result<Option<Finished>, String> {
        let rom = item.path.as_str();
        if !file_exists(rom) {
            self.store().dequeue(rom).map_err(|e| e.words())?;
            return Ok(Some(Finished { skipped: true, ..Finished::new(item, Outcome::Missing, "the file is gone") }));
        }
        let Some(system_id) = ScraperInner::screenscraper_id(&item.system) else {
            self.store().dequeue(rom).map_err(|e| e.words())?;
            return Ok(Some(Finished { skipped: true, ..Finished::new(item, Outcome::Missing, "this game's console has no ScreenScraper system") }));
        };
        let (bytes, modified) = file_info(rom).ok_or_else(|| format!("Could not find file '{rom}'."))?;
        let cached = self.store().cached_file(rom, bytes, modified).map_err(|e| e.words())?;
        let (key, mut hashes) = match cached {
            Some(c) => {
                let full = Some(c.md5.clone()).filter(|m| !m.is_empty()).zip(c.crc32.clone().zip(c.sha1.clone())).map(|(md5, (crc32, sha1))| Hashes { md5, crc32, sha1, size: bytes as u64 });
                (c.key(bytes), full)
            }
            None if crate::fingerprint::wanted(bytes as u64, self.fingerprint_above()) => (Key::fingerprint(&self.fingerprint_once(rom, bytes, modified, lane)?, bytes), None),
            None => {
                let Some(h) = self.hash_once(rom, None, bytes, modified, w, lane)? else { return Ok(None) };
                (Key::md5(&h.md5, bytes), Some(h))
            }
        };
        let settings = self.settings();
        let cores = consoles::cores(&settings.cores);
        let choices = w.choices.clone();
        let hand_cover = self.console_for(rom, &cores).is_some_and(|c| self.art().find(Some(&c), &Path::new(rom).file_stem().unwrap_or_default().to_string_lossy()).is_some());
        let wanted: Vec<Kind> = choices.kinds.iter().copied().filter(|k| !(hand_cover && k.esde_type == kinds::COVER.esde_type)).collect();

        if let Some(picked) = self.runs.chosen.lock().unwrap_or_else(|p| p.into_inner()).remove(rom) {
            return self.keep(item, &key, &picked, &choices, &wanted, "name", true, w, lane, &settings);
        }

        let known = self.store().game(&key).map_err(|e| e.words())?;
        if let Some(k) = known.as_ref().filter(|k| k.state != State::Error) {
            if k.state == State::Unknown {
                self.store().dequeue(rom).map_err(|e| e.words())?;
                return Ok(Some(Finished { skipped: true, ..Finished::new(item, Outcome::Unknown, "known to be unknown") }));
            }
            let kept = self.follow_rename(&key, rom, &settings)?;
            let stored = self.store().media(&key).map_err(|e| e.words())?;
            if !choices.refresh && !wanted.iter().any(|kind| k.may_offer(kind.esde_type) && !stored.iter().any(|s| s.ty == kind.esde_type)) {
                self.store().dequeue(rom).map_err(|e| e.words())?;
                return Ok(Some(Finished { has_cover: self.has_cover(&key), written: kept, matched_by: k.matched_by.clone(), skipped: true, ..Finished::new(item, Outcome::Found, "already scraped") }));
            }
        }
        let by_name = known.as_ref().is_some_and(|k| k.state == State::Found && k.matched_by.as_deref() == Some("name") && k.game_id.is_some());

        match self.turn(w, lane) {
            None => return Ok(None),
            Some(false) => return Ok(Some(self.stopped(item))),
            Some(true) => {}
        }
        // A big file whose checksums are not yet taken is asked by its name and size, and read in full only after a miss (EmuSen_LibraryTools.md §9.12).
        let quick = key.is_fingerprint() && hashes.is_none();
        let own = match hashes.take() {
            Some(h) => h,
            None if quick => Hashes::name_and_size(bytes as u64),
            None => match self.hash_once(rom, Some(&key), bytes, modified, w, lane)? {
                Some(h) => h,
                None => return Ok(None),
            },
        };
        let by_file = if quick { "name+size" } else { "file" };
        self.note(Activity { path: rom.into(), system: item.system.clone(), step: "looking_up", kind: None, saved: None });
        let file_name = Path::new(rom).file_name().unwrap_or_default().to_string_lossy().to_string();
        // A patched package sends the dump's hashes, the file's, unless its identity is "patched": then the patched image's first, and the dump's after a miss (EmuSen_GamePackages.md §5.5).
        let patched = if by_name { None } else { patched_first(&settings, rom) };
        let first = patched.clone().unwrap_or_else(|| own.clone());
        let Some(mut answer) = self.ask(w, lane, system_id, first, &file_name, if by_name { known.as_ref().and_then(|k| k.game_id) } else { None }) else { return Ok(None) };
        let mut matched_by = if by_name { "name" } else if patched.is_some() { "patched" } else { by_file };
        if patched.is_some() && answer.status == Status::NotFound {
            match self.turn(w, lane) {
                None => return Ok(None),
                Some(false) => return Ok(Some(self.stopped(item))),
                Some(true) => {}
            }
            let Some(second) = self.ask(w, lane, system_id, own.clone(), &file_name, None) else { return Ok(None) };
            answer = second;
            matched_by = by_file;
        }
        if quick && !by_name && answer.status == Status::NotFound {
            let Some(full) = self.hash_once(rom, Some(&key), bytes, modified, w, lane)? else { return Ok(None) };
            match self.turn(w, lane) {
                None => return Ok(None),
                Some(false) => return Ok(Some(self.stopped(item))),
                Some(true) => {}
            }
            self.note(Activity { path: rom.into(), system: item.system.clone(), step: "looking_up", kind: None, saved: None });
            let Some(second) = self.ask(w, lane, system_id, full, &file_name, None) else { return Ok(None) };
            answer = second;
            matched_by = "file";
        }

        if answer.status == Status::NotFound && bytes as u64 <= openemu::HASH_LIMIT {
            let core_first = self.route(rom, &cores).and_then(|s| consoles::core_of(&cores, &s.id)).and_then(|c| c.systems.first().cloned());
            if let Some(first) = core_first {
                let file = std::fs::read(rom).map_err(|e| io(e, rom))?;
                if let Some(h) = emusen_galaxia::rom_hash::transformed(&file, |f| emusen_systems::openvgdb::bytes(&first, f)) {
                    match self.turn(w, lane) {
                        None => return Ok(None),
                        Some(false) => return Ok(Some(self.stopped(item))),
                        Some(true) => {}
                    }
                    self.note(Activity { path: rom.into(), system: item.system.clone(), step: "looking_up", kind: None, saved: None });
                    let Some(second) = self.ask(w, lane, system_id, Hashes { md5: h.md5, crc32: h.crc32, sha1: h.sha1.unwrap_or_default(), size: h.size }, &file_name, None) else { return Ok(None) };
                    if second.status == Status::Found {
                        matched_by = "transformed";
                    }
                    if second.status != Status::NotFound {
                        answer = second;
                    }
                }
            }
        }

        let now = self.clock.now();
        match answer.status {
            Status::Found => {
                let game = answer.game.expect("a found answer has its game");
                self.keep(item, &key, &game, &choices, &wanted, matched_by, choices.refresh, w, lane, &settings)
            }
            Status::NotFound if known.as_ref().is_some_and(|k| k.state == State::Found) => {
                self.store().dequeue(rom).map_err(|e| e.words())?;
                let k = known.expect("matched above");
                let detail = if by_name { "found by name; Find by Name asks again" } else { "kept; ScreenScraper no longer lists this file" };
                Ok(Some(Finished { has_cover: self.has_cover(&key), matched_by: k.matched_by.clone(), skipped: true, ..Finished::new(item, Outcome::Found, detail) }))
            }
            Status::NotFound => Ok(Some(self.final_answer(item, State::Unknown, "not in ScreenScraper", &key)?)),
            Status::TooManyRequests | Status::ServerBusy => {
                let wait = if answer.status == Status::ServerBusy { BUSY_WAIT } else { TOO_MANY_WAIT };
                self.store().retry(rom, now + wait, false).map_err(|e| e.words())?;
                Ok(Some(Finished::new(item, Outcome::Retry, answer.detail)))
            }
            Status::DailyQuota | Status::DailyKoQuota | Status::BadCredentials | Status::ApiClosed | Status::Blacklisted => Ok(Some(self.stopped(item))),
            _ => {
                if item.attempts + 1 >= MAX_ATTEMPTS || answer.status == Status::BadRequest {
                    return Ok(Some(self.final_answer(item, State::Error, &reason(&answer), &key)?));
                }
                self.store().retry(rom, now + backoff(item.attempts), true).map_err(|e| e.words())?;
                Ok(Some(Finished { said: Some(false), ..Finished::new(item, Outcome::Retry, reason(&answer)) }))
            }
        }
    }

    /// One `jeuInfos`, its quota observed and counted; none when the run stopped while it was asked.
    fn ask(self: &Arc<Self>, w: &Arc<Workers>, lane: &mut Lane, system_id: i32, hashes: Hashes, file_name: &str, game_id: Option<i64>) -> Option<client::JeuInfos> {
        let (client, cancel, name) = (w.client.clone(), w.cancel.clone(), file_name.to_string());
        let matched = if hashes.by_name_and_size() { "name+size" } else { "hash" };
        let answer = crate::clock::detached(&w.stop, move || client.jeu_infos(system_id, &hashes, &name, game_id, &cancel))?;
        let e = answer.exchange;
        self.logged(w, lane, file_name, "info", e.code, answer.status.name(), e.bytes, e.took, answer.quota, Some(matched));
        let store = self.store();
        let observed = self.quota.observe(&store, &self.clock, answer.quota).unwrap_or(false);
        if matches!(answer.status, Status::Found | Status::NotFound | Status::Malformed | Status::BadRequest) {
            let _ = self.quota.counted(&store, &self.clock, answer.status == Status::NotFound);
        }
        let _ = self.quota.answered(&store, &self.clock, answer.status);
        drop(store);
        // The account's maxthreads is known from the first answer that carries it, so the other workers start now (§9.10).
        if observed {
            self.ensure_workers(w);
        }
        Some(answer)
    }

    fn stopped(&self, item: &Queued) -> Finished {
        let why = {
            let store = self.store();
            self.quota.check(&store, &self.clock).ok().and_then(|g| g.2)
        };
        Finished::new(item, Outcome::Stopped, why.unwrap_or_else(|| "stopped".into()))
    }

    /// A game's last word: recorded against its hashes with the reason.
    fn final_answer(&self, item: &Queued, state: State, detail: &str, key: &Key) -> Result<Finished, String> {
        let reason = redact(detail);
        let store = self.store();
        let mut r = Record::new(key, state, self.clock.now());
        r.detail = Some(reason.clone());
        store.record(&r).map_err(|e| e.words())?;
        store.dequeue(&item.path).map_err(|e| e.words())?;
        Ok(Finished::new(item, if state == State::Unknown { Outcome::Unknown } else { Outcome::Error }, reason))
    }

    #[allow(clippy::too_many_arguments)]
    fn keep(&self, item: &Queued, key: &Key, game: &crate::answer::Game, choices: &Choices, wanted: &[Kind], matched_by: &str, refresh: bool, w: &Workers, lane: &mut Lane, settings: &crate::Settings) -> Result<Option<Finished>, String> {
        let rom = item.path.as_str();
        let stem = Path::new(rom).file_stem().unwrap_or_default().to_string_lossy().to_string();
        let file_name = Path::new(rom).file_name().unwrap_or_default().to_string_lossy().to_string();
        let regions = rules::region_order(&file_name, &choices.region, choices.region_fallback);
        let languages = rules::language_order(&choices.language);
        let offered: Vec<&str> = kinds::ALL.iter().filter(|k| rules::choose_media(&game.media, k, &regions, true).is_some()).map(|k| k.esde_type).collect();
        let mut name_order = regions.clone();
        name_order.push("ss".into());
        let mut r = Record::new(key, State::Found, self.clock.now());
        r.game_id = Some(game.id);
        r.rom_id = game.rom_id;
        r.system_id = game.system_id.or(ScraperInner::screenscraper_id(&item.system));
        r.name = rules::choose_text(&game.names, &name_order, true).map(|t| t.text.clone());
        r.description = rules::choose_text(&game.synopses, &languages, choices.region_fallback).map(|t| t.text.clone());
        r.developer = game.developer.clone();
        r.publisher = game.publisher.clone();
        r.genre = rules::genre(&game.genres, &languages);
        r.players = game.players.clone();
        r.rating = rules::rating(game.note);
        r.release_date = rules::date(rules::choose_text(&game.dates, &regions, true).map(|t| t.text.as_str())).map(rules::date_text);
        r.region = Some(regions[0].clone());
        r.language = Some(languages[0].clone());
        r.matched_by = Some(matched_by.to_string());
        r.offered = Some(offered.join(","));
        r.kinds_known = Some(kinds::ALL.iter().map(|k| k.esde_type).collect::<Vec<_>>().join(","));
        self.store().record(&r).map_err(|e| e.words())?;

        let mut written = Vec::new();
        let mut unchanged = 0;
        let stored = self.store().media(key).map_err(|e| e.words())?;
        let root = self.root();
        let folder = settings.folder_of(rom);
        // A packaged game's art is written into its package, never over or in place of the store's (EmuSen_GamePackages.md §18.3).
        let package = settings.package_of(rom);
        for kind in wanted {
            let kept = stored.iter().find(|s| s.ty == kind.esde_type && file_exists(&Path::new(&root).join(&s.relative_path).to_string_lossy().into_owned()));
            if kept.is_some() && !refresh {
                continue;
            }
            let Some(media) = rules::choose_media(&game.media, kind, &regions, choices.region_fallback) else { continue };
            let extension = rules::extension(media.format.as_deref(), kind.payload);
            let relative = match &package {
                Some(p) => emusen_galaxia::package::media_path(p, kind.folder, &extension).to_string_lossy().into_owned(),
                None => layout::relative(&item.system, kind.folder, &folder, &format!("{stem}{extension}")),
            };
            let mut local_sha1 = None;
            if let Some(k) = kept {
                let at = Path::new(&root).join(&k.relative_path).to_string_lossy().into_owned();
                let sha = emusen_galaxia::rom_hash::sha1(&at).map_err(|e| io(e, &at))?;
                if media.sha1.as_deref().is_some_and(|theirs| !theirs.is_empty() && theirs == sha) {
                    unchanged += 1;
                    continue;
                }
                local_sha1 = Some(sha);
            }
            match self.turn(w, lane) {
                None => return Ok(None),
                Some(false) => break,
                Some(true) => {}
            }
            self.note(Activity { path: rom.into(), system: item.system.clone(), step: "downloading", kind: Some(kind.esde_type.into()), saved: None });
            let replace = kept.is_some_and(|k| k.relative_path == relative);
            let target = Path::new(&root).join(&relative).to_string_lossy().into_owned();
            let (client, cancel, url, at, payload, size) = (w.client.clone(), w.cancel.clone(), media.url.clone(), target.clone(), kind.payload, media.size);
            let got = match crate::clock::detached(&w.stop, move || client.download(&url, &at, &cancel, payload, local_sha1.as_deref(), replace, size)) {
                Some(Ok(g)) => g,
                _ => return Ok(None),
            };
            if w.stop.is_stopped() {
                return Ok(None);
            }
            if got.code != 0 {
                self.logged(w, lane, &file_name, kind.esde_type, got.code, &format!("{:?}", got.outcome), got.received, got.took, None, None);
            }
            let held = self.throttle(&got, &w.stop);
            lane.cap += held;
            lane.tally.cap += held;
            if got.outcome == MediaOutcome::Unchanged {
                unchanged += 1;
                continue;
            }
            if !matches!(got.outcome, MediaOutcome::Saved | MediaOutcome::AlreadyThere) {
                continue;
            }
            if let Some(k) = kept.filter(|k| !replace && package.as_deref().is_none_or(|p| emusen_galaxia::claims::within(&path_key::key_text(&Path::new(&root).join(&k.relative_path).to_string_lossy().into_owned()), p))) {
                let old = Path::new(&root).join(&k.relative_path).to_string_lossy().into_owned();
                std::fs::remove_file(&old).map_err(|e| io(e, &old))?;
            }
            self.note(Activity { path: rom.into(), system: item.system.clone(), step: "arrived", kind: Some(kind.esde_type.into()), saved: got.path.clone() });
            self.store().record_media(key, &Stored { ty: kind.esde_type.into(), relative_path: relative.clone(), region: media.region.clone(), sha1: got.sha1.clone() }, self.clock.now()).map_err(|e| e.words())?;
            written.push(relative);
        }
        self.store().dequeue(rom).map_err(|e| e.words())?;
        Ok(Some(Finished { has_cover: self.has_cover(key), written, matched_by: Some(matched_by.into()), unchanged, ..Finished::new(item, Outcome::Found, "") }))
    }

    /// The member's `maxdownloadspeed`, in KB/s, held by waiting after a file that came faster.
    fn throttle(&self, got: &client::MediaAnswer, stop: &Stop) -> Duration {
        let Some(speed) = self.quota.limits().and_then(|l| l.max_download_kbps).filter(|&s| s > 0) else { return Duration::ZERO };
        if got.outcome != MediaOutcome::Saved {
            return Duration::ZERO;
        }
        let owed = emusen_galaxia::clock::ticks_from_seconds(got.bytes as f64 / (speed as f64 * 1024.0)) - client::ticks(got.took);
        let began = Instant::now();
        if owed > 0 {
            self.clock.delay(owed, stop);
        }
        began.elapsed()
    }

    fn has_cover(&self, key: &Key) -> bool {
        let root = self.root();
        self.store().media(key).map(|m| m.iter().any(|s| s.ty == kinds::COVER.esde_type && file_exists(&Path::new(&root).join(&s.relative_path).to_string_lossy().into_owned()))).unwrap_or(false)
    }

    /// A renamed or moved file takes its media to its new name and folder; a copy beside the old one gets copies.
    fn follow_rename(&self, key: &Key, rom: &str, settings: &crate::Settings) -> Result<Vec<String>, String> {
        let mut moved = Vec::new();
        let stem = Path::new(rom).file_stem().unwrap_or_default().to_string_lossy().to_string();
        let root = self.root();
        let media = self.store().media(key).map_err(|e| e.words())?;
        for m in media {
            if Path::new(&m.relative_path).has_root() {
                continue;
            }
            let old = Path::new(&root).join(&m.relative_path).to_string_lossy().into_owned();
            let relative = layout::relative(&layout::system_of(&m.relative_path), &layout::kind_folder_of(&m.relative_path), &settings.folder_of(rom), &format!("{stem}{}", Path::new(&m.relative_path).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default()));
            let target = Path::new(&root).join(&relative).to_string_lossy().into_owned();
            if relative == m.relative_path || !file_exists(&old) || file_exists(&target) {
                continue;
            }
            let old_stem = Path::new(&m.relative_path).file_stem().unwrap_or_default().to_string_lossy().to_string();
            let old_folder = layout::folder_of(&m.relative_path);
            let still_there = self
                .store()
                .paths_of(key)
                .map_err(|e| e.words())?
                .iter()
                .any(|p| p != rom && Path::new(p).file_stem().unwrap_or_default().to_string_lossy() == old_stem && settings.folder_of(p) == old_folder && file_exists(p));
            if let Some(dir) = Path::new(&target).parent().map(|d| d.to_string_lossy().into_owned()) {
                std::fs::create_dir_all(&dir).map_err(|e| io(e, &dir))?;
            }
            if still_there {
                std::fs::copy(&old, &target).map_err(|e| io(e, &old))?;
            } else {
                std::fs::rename(&old, &target).map_err(|e| io(e, &old))?;
            }
            self.store().record_media(key, &Stored { relative_path: relative.clone(), ..m }, self.clock.now()).map_err(|e| e.words())?;
            moved.push(relative);
        }
        Ok(moved)
    }
}

fn io(e: std::io::Error, at: &str) -> String {
    format!("{}: {}", at, e)
}

/// An answer's status in the player's words, with what the server said.
fn reason(answer: &client::JeuInfos) -> String {
    let what = match answer.status {
        Status::BadRequest => "ScreenScraper refused the request".to_string(),
        Status::Malformed => "ScreenScraper's answer could not be read".to_string(),
        Status::Failed => "ScreenScraper could not be reached".to_string(),
        s => format!("ScreenScraper answered {}", s.name()),
    };
    if answer.detail.is_empty() { what } else { format!("{what}: {}", answer.detail) }
}

/// The patched image's hashes where `rom` opens as a package whose identity is `patched`, as the host resolved it.
fn patched_first(settings: &crate::Settings, rom: &str) -> Option<Hashes> {
    let folder = settings.package_of(rom)?;
    let doc = emusen_galaxia::package::read(&Path::new(folder).join(emusen_galaxia::package::FILE_NAME).to_string_lossy().into_owned()).ok()?.ok()?;
    scraped_first(&doc)
}

/// What a package's manifest has the scraper send first: the patched image's hashes under `identity: patched`, else none, so that the file's own, the dump's, are sent (EmuSen_GamePackages.md §5.5).
pub fn scraped_first(doc: &serde_json::Value) -> Option<Hashes> {
    if !emusen_galaxia::package::scrapes_as_patched(doc) {
        return None;
    }
    emusen_galaxia::package::patched(doc).map(|p| Hashes { md5: p.md5, crc32: p.crc32, sha1: p.sha1, size: p.size })
}
