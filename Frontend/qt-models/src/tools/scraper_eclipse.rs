//! Eclipse Scraper (#66) and Scrape Status (#67) state and board JSON projection.

use super::{eclipse_console_lookup, eclipse_move_row, eclipse_step_filter, eclipse_step_row_up, Effect};
use crate::card::{Pane as CardPane, Row as CardRow};
use crate::clients::ClientSource;
use crate::library::LibrarySource;
use crate::question::{confirm, Question};
use crate::scrape_run::{self, Run};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

mod projection;

const TICKS_PER_SECOND: i64 = 10_000_000;
pub(crate) const APPLY_ECLIPSE: &str = "eclipse-apply";
pub(crate) const SCRAPE_ONE: &str = "eclipse-scrape-one";
const TILE_KINDS: [(&str, &str); 3] = [("cover", "Cover"), ("screenshot", "Screenshot"), ("video", "Video")];

/// All 11 media-kind toggles persisted under `AppSettings` for Scraper configuration.
pub(crate) const MEDIA_KINDS: [(&str, &str); 11] = [
    ("ScrapeCovers", "Covers"),
    ("ScrapeScreenshots", "Screenshots"),
    ("ScrapeMarquees", "Marquees"),
    ("ScrapeMiximages", "Mix images"),
    ("ScrapeTitleScreens", "Title screens"),
    ("ScrapeBackCovers", "Back covers"),
    ("ScrapePhysicalMedia", "Physical media"),
    ("ScrapeFanArt", "Fan art"),
    ("Scrape3DBoxes", "3D boxes"),
    ("ScrapeManuals", "Manuals"),
    ("ScrapeVideos", "Videos"),
];

#[derive(Clone, Debug, Default)]
pub(crate) struct MediaTile {
    pub kind: String,
    pub label: String,
    pub present: bool,
    pub source_url: String,
    pub origin: String,
}

#[derive(Clone, Debug)]
pub(crate) struct GameRow {
    pub path: String,
    pub title: String,
    pub system: String,
    pub console: String,
    pub folder_path: String,
    pub have_count: usize,
    pub total_count: usize,
    pub missing: Vec<String>,
    pub has_video: bool,
    pub excluded: bool,
    pub last_run: String,
}

#[derive(Default)]
pub(crate) struct EclipseScraper {
    pub enabled: bool,
    pub initialized: bool,
    pub monitor_visible: bool,
    pub monitor_btn: usize,
    pub active_filter: String,
    pub status_filter: String,
    pub right_tab: String,
    pub provider: String,
    pub openemu_fallback: bool,
    pub threads: u64,
    pub region: String,
    pub region_fallback: bool,
    pub language: String,
    pub game_names: bool,
    pub focus_zone: usize,
    pub focused_filter_idx: usize,
    pub focused_row_key: Option<String>,
    pub focused_toggle_idx: usize,
    pub focused_config_idx: usize,
    pub marked: BTreeSet<String>,
    pub scraping_enabled: bool,
    pub media_kinds: BTreeMap<String, bool>,
    pub videos: bool,
    pub overwrite: bool,
    pub search: String,
    pub consoles: Vec<(String, String)>,
    pub games: Vec<GameRow>,
    pub account_signed_in: bool,
    pub account_name: String,
    pub account_verified: String,
    pub account_note: String,
    pub queued_count: usize,
    pub login_step: u8,
    pub pending_user: String,
    pub quota_requests: u64,
    pub quota_max_per_day: Option<u64>,
    pub quota_threads: u64,
    pub latest_progress: Option<Value>,
    pub pending_paths: Vec<String>,
    pub pending_one: Option<String>,
    pub focused_media: Option<(String, Vec<MediaTile>)>,
    pub started_at_ms: i64,
}

pub(crate) fn kind_label(esde_type: &str) -> &'static str {
    match esde_type {
        "cover" => "Cover",
        "screenshot" => "Screenshot",
        "marquee" => "Marquee",
        "titlescreen" => "Title Screen",
        "miximage" => "Miximage",
        "backcover" => "Back Cover",
        "3dbox" => "3D Box",
        "physicalmedia" => "Physical Media",
        "fanart" => "Fan Art",
        "manual" => "Manual",
        "video" => "Video",
        _ => "Media",
    }
}

pub(crate) fn source_words(word: &str) -> &'static str {
    match word {
        "package" => "the game's package",
        "screenscraper" => "ScreenScraper",
        "esde" => "an ES-DE media folder",
        "hand" => "placed by hand",
        "openemu" => "OpenEmu",
        "other_game" => "another game's picture",
        _ => "unknown source",
    }
}

pub(crate) fn outcome_words(word: &str, skipped: bool, empty_found: bool) -> &'static str {
    if skipped {
        return "Skipped";
    }
    match word {
        "found" if empty_found => "Nothing new",
        "found" => "Found",
        "unknown" => "Not known to ScreenScraper",
        "error" => "Failed",
        "retry" => "To retry",
        "stopped" => "Stopped",
        _ => "",
    }
}

fn game_stem(path: &str) -> String {
    Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn artwork_has_cover(dir: &Path, esde_sys: &str, stem: &str) -> bool {
    const EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
    !stem.is_empty()
        && EXTS.iter().any(|ext| {
            let file = format!("{stem}.{ext}");
            dir.join(esde_sys).join(&file).is_file() || dir.join(&file).is_file()
        })
}

fn effective_wanted(source: &ClientSource, mut settings: Value, media_kinds: &BTreeMap<String, bool>, videos: bool, overwrite: bool) -> Vec<String> {
    if let Some(obj) = settings.as_object_mut() {
        for (k, v) in media_kinds {
            obj.insert(k.clone(), json!(*v));
        }
        obj.insert("ScrapeVideos".to_owned(), json!(videos));
        obj.insert("ScrapeRefresh".to_owned(), json!(overwrite));
    }
    let kinds = source.scraper().and_then(|s| s.get(&json!({ "what": "kinds" })).ok()).unwrap_or(Value::Null);
    let mut wanted = scrape_run::wanted_kinds(&settings, &kinds);
    if wanted.is_empty() {
        wanted = ["cover", "screenshot", "marquee", "titlescreen", "miximage", "manual"].into_iter().map(str::to_owned).collect();
        if videos {
            wanted.push("video".to_owned());
        }
    }
    wanted
}

impl EclipseScraper {
    pub fn refresh(&mut self, source: &ClientSource, run: Option<&Run>) {
        let settings = source.settings().unwrap_or(Value::Null);
        if !self.initialized {
            self.scraping_enabled = settings.get("Scraping").and_then(Value::as_bool).unwrap_or(true);
            self.openemu_fallback = settings.get("OpenEmuFallback").and_then(Value::as_bool).unwrap_or(true);
            self.provider = if self.scraping_enabled && self.openemu_fallback {
                "auto".to_owned()
            } else if self.scraping_enabled {
                "screenscraper".to_owned()
            } else {
                "openemu".to_owned()
            };
            self.threads = settings.get("ScrapeThreads").and_then(Value::as_u64).unwrap_or(4).clamp(1, 6);
            self.region = settings.get("ScrapeRegion").and_then(Value::as_str).unwrap_or("auto").to_owned();
            self.region_fallback = settings.get("ScrapeRegionFallback").and_then(Value::as_bool).unwrap_or(true);
            self.language = settings.get("ScrapeLanguage").and_then(Value::as_str).unwrap_or("en").to_owned();
            self.game_names = settings.get("ScrapeGameNames").and_then(Value::as_bool).unwrap_or(false);
            for (k, _) in MEDIA_KINDS {
                let default_on = k != "ScrapeManuals" && k != "ScrapeVideos";
                self.media_kinds.insert(k.to_owned(), settings.get(k).and_then(Value::as_bool).unwrap_or(default_on));
            }
            self.videos = settings.get("ScrapeVideos").and_then(Value::as_bool).unwrap_or(false);
            self.media_kinds.insert("ScrapeVideos".to_owned(), self.videos);
            self.overwrite = settings.get("ScrapeRefresh").and_then(Value::as_bool).unwrap_or(false);
            if self.active_filter.is_empty() {
                self.active_filter = super::scraper::ALL.to_owned();
            }
            if self.status_filter.is_empty() {
                self.status_filter = "all".to_owned();
            }
            if self.right_tab.is_empty() {
                self.right_tab = "media".to_owned();
            }
            self.focus_zone = 1;
            self.initialized = true;
        }
        let wanted = effective_wanted(source, settings.clone(), &self.media_kinds, self.videos, self.overwrite);
        let sys_names = eclipse_console_lookup(source);
        // Read already-scanned games from games.db first; only rescan disk when the DB is empty.
        let games = source
            .library
            .games(None)
            .ok()
            .map(|r| r.games)
            .filter(|g| !g.is_empty())
            .unwrap_or_else(|| source.games().unwrap_or_default());
        let esde_by_sys: HashMap<String, String> = source
            .systems()
            .unwrap_or_default()
            .into_iter()
            .map(|s| {
                let esde = if s.esde_system.is_empty() { s.id.clone() } else { s.esde_system };
                (s.id, esde)
            })
            .collect();
        let esde_systems: Vec<String> = games
            .iter()
            .filter_map(|g| {
                let sys = g.system.as_deref()?;
                Some(esde_by_sys.get(sys).cloned().unwrap_or_else(|| sys.to_owned()))
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let media_index = source.media_index(&esde_systems).unwrap_or_default();
        let artwork_dir = settings.get("ArtworkDirectory").and_then(Value::as_str).map(str::trim).filter(|d| !d.is_empty()).map(Path::new);
        let all_edits = source.library.get(&json!({ "what": "all_edits" })).unwrap_or(Value::Null);
        let scraper = source.scraper();
        let outcomes = scraper.and_then(|s| s.get(&json!({ "what": "outcomes" })).ok()).unwrap_or(Value::Null);
        let found = scraper.and_then(|s| s.get(&json!({ "what": "found" })).ok()).unwrap_or(Value::Null);
        let account = scraper.and_then(|s| s.get(&json!({ "what": "account" })).ok()).unwrap_or(Value::Null);
        let quota = scraper.and_then(|s| s.get(&json!({ "what": "quota" })).ok()).unwrap_or(Value::Null);
        let queue = scraper.and_then(|s| s.get(&json!({ "what": "queue" })).ok()).unwrap_or(Value::Null);
        let progress = scraper.and_then(|s| s.get(&json!({ "what": "progress" })).ok()).unwrap_or(Value::Null);

        self.account_signed_in = account.get("signed_in").and_then(Value::as_bool).unwrap_or(false);
        self.account_name = account.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
        self.account_verified = account.get("verified").and_then(Value::as_str).unwrap_or_default().to_owned();
        self.quota_requests = quota.get("requests").and_then(Value::as_u64).unwrap_or(0);
        self.quota_max_per_day = quota.get("max_per_day").and_then(Value::as_u64);
        self.quota_threads = quota.get("threads").and_then(Value::as_u64).unwrap_or(1).max(1);
        self.queued_count = queue.as_array().map_or(0, Vec::len).max(progress.get("interrupted").and_then(Value::as_u64).unwrap_or(0) as usize);

        let mut run_outcomes: HashMap<String, String> = HashMap::new();
        if let Some(p) = &self.latest_progress {
            for r in p.get("results").and_then(Value::as_array).into_iter().flatten() {
                if let Some(path) = r.get("path").and_then(Value::as_str) {
                    let out = r.get("outcome").and_then(Value::as_str).unwrap_or("");
                    let skipped = r.get("skipped").and_then(Value::as_bool).unwrap_or(false);
                    let empty = r.get("kinds").and_then(Value::as_array).is_some_and(Vec::is_empty);
                    run_outcomes.insert(path.to_owned(), outcome_words(out, skipped, empty).to_owned());
                }
            }
        } else if let Some(r) = run {
            for (path, words, _) in &r.results {
                run_outcomes.insert(path.clone(), words.clone());
            }
        }

        let mut rows = Vec::new();
        let mut seen_consoles = BTreeSet::new();
        for g in games {
            let Some(sys) = g.system.clone() else { continue };
            let console = sys_names.get(&sys).cloned().unwrap_or_else(|| sys.clone());
            let esde_sys = esde_by_sys.get(&sys).cloned().unwrap_or_else(|| sys.clone());
            seen_consoles.insert(sys.clone());
            let names = crate::esde_shelves::names_of(&g.path, &g.folder);
            let stem = game_stem(&g.path);
            let mut present_wanted: Vec<bool> = wanted
                .iter()
                .map(|k| {
                    media_index.find(&esde_sys, k, &names).is_some()
                        || (k == "cover" && artwork_dir.is_some_and(|dir| artwork_has_cover(dir, &esde_sys, &stem)))
                })
                .collect();
            let mut has_video = media_index.find(&esde_sys, "video", &names).is_some();
            if g.package.is_some() && (present_wanted.iter().any(|ok| !*ok) || !has_video) {
                let pkg_present: Vec<String> = scraper
                    .and_then(|s| {
                        s.get(&json!({
                            "what": "present",
                            "system": esde_sys,
                            "games": [{ "path": g.path, "folder_path": g.folder, "folder": false }]
                        }))
                        .ok()
                    })
                    .and_then(|v| v.as_array().cloned())
                    .map(|arr| arr.into_iter().filter_map(|x| x.as_str().map(str::to_owned)).collect())
                    .unwrap_or_default();
                for (slot, k) in present_wanted.iter_mut().zip(&wanted) {
                    if !*slot && pkg_present.iter().any(|p| p == k) {
                        *slot = true;
                    }
                }
                if !has_video && pkg_present.iter().any(|p| p == "video") {
                    has_video = true;
                }
            }
            let have_count = present_wanted.iter().filter(|ok| **ok).count();
            let excluded = all_edits
                .get(&g.path)
                .is_some_and(|fields| crate::edits::flag(fields, "NoMultiScrape") || crate::edits::flag(fields, "nomultiscrape"));
            let missing: Vec<String> = wanted
                .iter()
                .zip(&present_wanted)
                .filter(|(_, ok)| !**ok)
                .map(|(k, _)| kind_label(k).to_owned())
                .collect();
            let db_state = outcomes.get(&g.path).and_then(|o| o.get("state")).and_then(Value::as_str).unwrap_or("");
            let last_run = run_outcomes.get(&g.path).cloned().unwrap_or_else(|| outcome_words(db_state, false, false).to_owned());
            let scraped_title = found.get(&g.path).and_then(|rec| rec.get("name")).and_then(Value::as_str).filter(|n| !n.is_empty());
            let title = scraped_title.map(str::to_owned).unwrap_or(stem);
            rows.push(GameRow { path: g.path, title, system: sys, console, folder_path: g.folder, have_count, total_count: wanted.len(), missing, has_video, excluded, last_run });
        }
        let mut consoles: Vec<(String, String)> = seen_consoles
            .into_iter()
            .map(|id| {
                let label = sys_names.get(&id).cloned().unwrap_or_else(|| id.clone());
                (id, label)
            })
            .collect();
        consoles.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        rows.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
        self.consoles = consoles;
        self.games = rows;
        self.focused_media = None;
        self.ensure_focus(source);
    }

    fn filter_keys(&self) -> Vec<String> {
        std::iter::once(super::scraper::ALL.to_owned()).chain(self.consoles.iter().map(|c| c.0.clone())).collect()
    }

    pub fn visible_games(&self) -> Vec<&GameRow> {
        let q = self.search.trim().to_lowercase();
        let sf = self.status_filter.as_str();
        self.games
            .iter()
            .filter(|g| {
                if self.active_filter != super::scraper::ALL && g.system != self.active_filter {
                    return false;
                }
                match sf {
                    "missing" if g.missing.is_empty() => return false,
                    "never" if g.have_count > 0 || !g.last_run.is_empty() => return false,
                    "incomplete" if g.have_count == 0 || g.missing.is_empty() => return false,
                    "novideo" if g.has_video => return false,
                    "excluded" if !g.excluded => return false,
                    _ => {}
                }
                q.is_empty() || g.title.to_lowercase().contains(&q) || g.console.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn choose_status_filter(&mut self, source: &ClientSource, key: &str) {
        self.status_filter = match key {
            "missing" | "never" | "incomplete" | "novideo" | "excluded" => key.to_owned(),
            _ => "all".to_owned(),
        };
        self.focused_row_key = None;
        self.ensure_focus(source);
    }

    pub fn provider_label(&self) -> &'static str {
        match self.provider.as_str() {
            "screenscraper" => "ScreenScraper Only",
            "openemu" => "OpenEmu / Libretro Only",
            _ => "Auto Fallback (ScreenScraper -> OpenEmu)",
        }
    }

    pub fn focused_game(&self) -> Option<&GameRow> {
        let vis = self.visible_games();
        if vis.is_empty() {
            return None;
        }
        self.focused_row_key.as_ref().and_then(|k| vis.iter().copied().find(|g| &g.path == k)).or_else(|| vis.first().copied())
    }

    pub fn ensure_focus(&mut self, source: &ClientSource) {
        let vis = self.visible_games();
        let next = self.focused_row_key.as_ref().and_then(|k| vis.iter().find(|g| &g.path == k).map(|g| g.path.clone())).or_else(|| vis.first().map(|g| g.path.clone()));
        self.focused_row_key = next;
        self.sync_focused_media(source);
    }

    pub fn sync_focused_media(&mut self, source: &ClientSource) {
        let Some(g) = self.focused_game().cloned() else {
            self.focused_media = None;
            return;
        };
        if self.focused_media.as_ref().is_some_and(|(p, _)| p == &g.path) {
            return;
        }
        let scraper = source.scraper();
        let mut tiles = Vec::with_capacity(3);
        for (kind, label) in TILE_KINDS {
            let info = scraper.and_then(|s| {
                s.get(&json!({ "what": "media", "path": g.path, "system": g.system, "folder_path": g.folder_path, "folder": false, "type": kind, "choices": true })).ok()
            });
            let (present, source_url, origin) = match info.filter(|v| !v.is_null()) {
                Some(v) => {
                    let path = v.get("path").and_then(Value::as_str).unwrap_or_default();
                    let src = v.get("source").and_then(Value::as_str).unwrap_or_default();
                    let url = if path.is_empty() {
                        String::new()
                    } else if kind == "video" {
                        crate::folders::url_of(path)
                    } else {
                        crate::game_model::cover_url(path)
                    };
                    (true, url, source_words(src).to_owned())
                }
                None => (false, String::new(), String::new()),
            };
            tiles.push(MediaTile { kind: kind.to_owned(), label: label.to_owned(), present, source_url, origin });
        }
        self.focused_media = Some((g.path, tiles));
    }

    pub fn toggle_mark(&mut self, path: &str) {
        if !self.marked.remove(path) {
            self.marked.insert(path.to_owned());
        }
    }

    pub fn choose_filter(&mut self, source: &ClientSource, key: &str) {
        let keys = self.filter_keys();
        if let Some(at) = keys.iter().position(|k| k == key) {
            self.active_filter = key.to_owned();
            self.focused_filter_idx = at;
            self.focused_row_key = None;
            self.ensure_focus(source);
        }
    }

    pub fn step_filter(&mut self, source: &ClientSource, delta: i32) {
        let keys = self.filter_keys();
        let next = eclipse_step_filter(keys.len(), self.focused_filter_idx, delta);
        if let Some(key) = keys.get(next).cloned() {
            self.choose_filter(source, &key);
        }
    }

    pub fn config_action_at(&self, running: bool) -> &'static str {
        let can_resume = self.queued_count > 0 && !running;
        let kinds_start = 2 + usize::from(can_resume);
        match self.focused_config_idx {
            0 => "Scraping",
            1 => "login",
            2 if can_resume => "resume",
            idx => MEDIA_KINDS.get(idx.saturating_sub(kinds_start)).map(|k| k.0).unwrap_or(""),
        }
    }

    pub fn navigate(&mut self, source: &ClientSource, running: bool, dir: &str) -> Effect {
        let monitor_shown = self.monitor_visible || running;
        let filters_len = self.filter_keys().len();
        let vis_keys: Vec<String> = self.visible_games().into_iter().map(|g| g.path.clone()).collect();
        let config_total = 2 + usize::from(self.queued_count > 0 && !running) + MEDIA_KINDS.len();
        match dir {
            "up" => {
                if self.focus_zone == 2 {
                    self.focus_zone = if vis_keys.is_empty() { 0 } else { 1 };
                } else if self.focus_zone == 4 {
                    if self.focused_config_idx > 0 {
                        self.focused_config_idx -= 1;
                    } else {
                        self.focus_zone = 0;
                    }
                } else if self.focus_zone == 1 {
                    if eclipse_step_row_up(&vis_keys, &mut self.focused_row_key, &mut self.focus_zone) {
                        self.sync_focused_media(source);
                    }
                } else if self.focus_zone == 0 && monitor_shown {
                    self.focus_zone = 3;
                    self.monitor_btn = usize::from(!running);
                }
            }
            "down" => {
                if self.focus_zone == 3 {
                    self.focus_zone = 0;
                } else if self.focus_zone == 0 {
                    self.focus_zone = if vis_keys.is_empty() { 2 } else { 1 };
                } else if self.focus_zone == 4 {
                    if self.focused_config_idx + 1 < config_total {
                        self.focused_config_idx += 1;
                    } else {
                        self.focus_zone = 2;
                    }
                } else if self.focus_zone == 1 {
                    let idx = self.focused_row_key.as_ref().and_then(|k| vis_keys.iter().position(|x| x == k)).unwrap_or(0);
                    if idx + 1 >= vis_keys.len() {
                        self.focus_zone = 2;
                    } else {
                        self.focused_row_key = vis_keys.get(eclipse_move_row(vis_keys.len(), idx, 1)).cloned();
                        self.sync_focused_media(source);
                    }
                }
            }
            "left" => {
                if self.focus_zone == 3 && running {
                    self.monitor_btn = 1 - self.monitor_btn.min(1);
                } else if self.focus_zone == 0 {
                    self.focused_filter_idx = eclipse_step_filter(filters_len, self.focused_filter_idx, -1);
                } else if self.focus_zone == 2 {
                    self.focused_toggle_idx = eclipse_step_filter(2, self.focused_toggle_idx, -1);
                } else if self.focus_zone == 4 {
                    if self.focused_config_idx == 0 {
                        self.focus_zone = if vis_keys.is_empty() { 0 } else { 1 };
                    } else {
                        self.focused_config_idx -= 1;
                    }
                }
            }
            "right" => {
                if self.focus_zone == 3 && running {
                    self.monitor_btn = 1 - self.monitor_btn.min(1);
                } else if self.focus_zone == 0 {
                    self.focused_filter_idx = eclipse_step_filter(filters_len, self.focused_filter_idx, 1);
                } else if self.focus_zone == 1 {
                    self.focus_zone = 4;
                    self.focused_config_idx = self.focused_config_idx.min(config_total.saturating_sub(1));
                } else if self.focus_zone == 2 {
                    self.focused_toggle_idx = eclipse_step_filter(2, self.focused_toggle_idx, 1);
                } else if self.focus_zone == 4 && self.focused_config_idx + 1 < config_total {
                    self.focused_config_idx += 1;
                }
            }
            "accept" => match self.focus_zone {
                3 => {
                    if running && self.monitor_btn == 1 {
                        return Effect::Ask(scrape_run::stop_question(), super::scraper::STOP.to_owned());
                    }
                    if !running {
                        self.monitor_visible = false;
                        self.focus_zone = 0;
                    }
                }
                0 => {
                    let keys = self.filter_keys();
                    if let Some(k) = keys.get(self.focused_filter_idx).cloned() {
                        self.choose_filter(source, &k);
                        self.focus_zone = 1;
                    }
                }
                1 => {
                    if let Some(k) = self.focused_row_key.clone() {
                        self.toggle_mark(&k);
                    }
                }
                4 => {}
                _ => {
                    if self.focused_toggle_idx == 0 {
                        self.videos = !self.videos;
                    } else {
                        self.overwrite = !self.overwrite;
                    }
                    self.refresh(source, None);
                }
            },
            "prevFilter" => self.step_filter(source, -1),
            "nextFilter" => self.step_filter(source, 1),
            _ => {}
        }
        Effect::Done
    }

    pub fn row_page(&self, key: &str, source: &ClientSource) -> Vec<CardRow> {
        let Some(g) = self.games.iter().find(|r| r.path == key) else { return Vec::new() };
        let mark_label = if self.marked.contains(&g.path) { "Unmark for scraping" } else { "Mark to scrape" };
        let missing_words = if g.missing.is_empty() { "None".to_owned() } else { g.missing.join(", ") };
        let mut rows = vec![
            CardRow::new("toggle-mark", mark_label).pane(CardPane::said(mark_label, "Marked games run together when you choose Apply.")),
            CardRow::new(SCRAPE_ONE, "Scrape this game…").pane(CardPane::said("Scrape this game now.", "Nothing is sent to ScreenScraper until you confirm.")),
            CardRow::new("detail.console", "Console").value(&g.console).pane(CardPane::said(&g.console, "")),
            CardRow::new("detail.media", "Media").value(&format!("{} of {}", g.have_count, g.total_count)).pane(CardPane::said(&format!("{} of {}", g.have_count, g.total_count), "")),
            CardRow::new("detail.missing", "Missing").value(&missing_words).pane(CardPane::said(&missing_words, "")),
        ];
        if !g.last_run.is_empty() {
            rows.push(CardRow::new("detail.last", "Last run").value(&g.last_run).pane(CardPane::said(&g.last_run, "")));
        }
        if let Some((path, tiles)) = &self.focused_media {
            if path == &g.path {
                for t in tiles {
                    let val = if t.present { t.origin.clone() } else { "missing".to_owned() };
                    rows.push(CardRow::new(&format!("detail.tile.{}", t.kind), &t.label).value(&val).pane(CardPane::said(&val, "")));
                }
            }
        }
        let _ = source;
        rows
    }

    pub fn list_page(&self, running: bool) -> Vec<CardRow> {
        let mut rows = vec![
            CardRow::new(super::SEARCH, "Search"),
            CardRow::new("mark-missing", "Mark games without art"),
            CardRow::new("mark-all", "Mark all shown"),
            CardRow::new("clear-marks", "Clear marks"),
            CardRow::new("toggle-videos", "Videos").value(if self.videos { "On" } else { "Off" }).steps(),
            CardRow::new("toggle-overwrite", "Overwrite").value(if self.overwrite { "On" } else { "Off" }).steps(),
        ];
        if !self.search.is_empty() {
            rows.insert(1, CardRow::new("clear-search", "Clear search").value(&self.search));
        }
        rows.push(CardRow::new("toggle-scraping", "ScreenScraper").value(if self.scraping_enabled { "On" } else { "Off" }).steps());
        let account_val = if self.account_signed_in { format!("{} · Sign out", self.account_name) } else { "Log in".to_owned() };
        rows.push(CardRow::new("scrape-account", "Member account").value(&account_val));
        if self.queued_count > 0 && !running {
            rows.push(CardRow::new("scrape-resume", "Resume queued").value(&crate::words::games(self.queued_count)));
        }
        for (key, label) in MEDIA_KINDS {
            let on = self.media_kinds.get(key).copied().unwrap_or(false);
            rows.push(CardRow::new(&format!("kind:{key}"), label).value(if on { "On" } else { "Off" }).steps());
        }
        if running || self.latest_progress.is_some() {
            rows.push(CardRow::new("open-status", "View scrape status"));
        }
        rows
    }

    pub fn apply_question(&mut self, running: bool) -> Effect {
        if running {
            self.monitor_visible = true;
            return Effect::Done;
        }
        let paths: Vec<String> = if !self.marked.is_empty() {
            self.marked.iter().cloned().collect()
        } else {
            self.visible_games().into_iter().filter(|g| !g.missing.is_empty()).map(|g| g.path.clone()).collect()
        };
        if paths.is_empty() {
            return Effect::Ask(Question { title: "Nothing to scrape".into(), sentences: vec!["Every game shown already has its media.".into()], caption: String::new(), choices: vec!["Close".into()], back: Some(0), picture: String::new() }, "noop".to_owned());
        }
        let count_words = crate::words::games(paths.len());
        let mut notes = vec![
            if self.videos { "Videos: On.".to_owned() } else { "Videos: Off.".to_owned() },
            if self.overwrite { "Overwrite: existing media is replaced.".to_owned() } else { "Overwrite: Off — only missing media is fetched.".to_owned() },
            "Nothing is sent to ScreenScraper until Apply.".to_owned(),
        ];
        if self.marked.is_empty() {
            notes.insert(0, "No games marked; applying to games without art in this view.".to_owned());
        }
        let mut q = confirm(&format!("Scrape {count_words}?"), &notes.iter().map(String::as_str).collect::<Vec<_>>());
        q.choices[1] = "Apply".to_owned();
        self.pending_paths = paths;
        Effect::Ask(q, APPLY_ECLIPSE.to_owned())
    }

    pub fn ask_scrape_one(&mut self, key: &str) -> Effect {
        let title = self.games.iter().find(|g| g.path == key).map(|g| g.title.clone()).unwrap_or_else(|| game_stem(key));
        self.pending_one = Some(key.to_owned());
        let mut q = confirm(&format!("Scrape {title}?"), &["Nothing is sent to ScreenScraper until Apply."]);
        q.choices[1] = "Apply".to_owned();
        Effect::Ask(q, SCRAPE_ONE.to_owned())
    }
}
