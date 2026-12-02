//! Eclipse Scraper (#66) and Scrape Status (#67) state and board JSON projection.

use super::{
    eclipse_aside_line, eclipse_columns, eclipse_console_lookup, eclipse_filter, eclipse_help_entry, eclipse_move_row,
    eclipse_row, eclipse_step_filter, eclipse_step_row_up, eclipse_table_help, eclipse_trail, Effect,
};
use crate::card::{Pane as CardPane, Row as CardRow};
use crate::clients::ClientSource;
use crate::library::LibrarySource;
use crate::question::{confirm, Question};
use crate::scrape_run::{self, Run};
use crate::words::{grouped, now};
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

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

fn format_duration(secs: i64) -> String {
    let s = secs.max(0);
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let rem = s % 60;
    if h > 0 { format!("{h}:{m:02}:{rem:02}") } else { format!("{m}:{rem:02}") }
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

    pub fn projection(&self, running: bool, run: Option<&Run>, problem: Option<&str>) -> Value {
        let monitor = if self.monitor_visible || running {
            self.monitor_projection(running, run, problem)
        } else {
            json!({ "shown": false })
        };
        let active_path = run.and_then(|r| r.current.as_ref().map(|(p, _)| p.as_str()));
        let active_stage = run.and_then(|r| r.current.as_ref().map(|(_, s)| s.as_str()));
        let active_sys = run.and_then(|r| r.current_system.as_deref());
        let paused = run.is_some_and(|r| r.paused);
        let active_workers = monitor.get("activeWorkers").and_then(Value::as_u64).unwrap_or(0);
        let vis = self.visible_games();
        let focused_idx = self.focused_row_key.as_ref().and_then(|k| vis.iter().position(|g| &g.path == k)).unwrap_or(0);
        let without_art = self.games.iter().filter(|g| !g.missing.is_empty()).count();
        let subtitle = if without_art > 0 {
            format!("{} · {} without art", crate::words::games(self.games.len()), grouped(without_art))
        } else {
            format!("{} · Every game has art", crate::words::games(self.games.len()))
        };
        let mut filters = Vec::with_capacity(self.consoles.len() + 1);
        let mut all_filter = eclipse_filter(super::scraper::ALL, "All", self.active_filter == super::scraper::ALL);
        all_filter["railCount"] = json!(grouped(self.games.len()));
        all_filter["hasMissing"] = json!(without_art > 0);
        if running && active_workers > 0 {
            all_filter["liveCount"] = json!(active_workers);
        }
        filters.push(all_filter);
        for (id, label) in &self.consoles {
            let mut f = eclipse_filter(id, label, self.active_filter == *id);
            let total_c = self.games.iter().filter(|g| g.system == *id).count();
            let miss_c = self.games.iter().filter(|g| g.system == *id && !g.missing.is_empty()).count();
            f["railCount"] = json!(if miss_c > 0 { format!("{miss_c} miss") } else { grouped(total_c) });
            f["hasMissing"] = json!(miss_c > 0);
            if running && active_workers > 0 && active_sys == Some(id.as_str()) {
                f["liveCount"] = json!(active_workers);
            }
            filters.push(f);
        }
        let (columns, col_widths) = eclipse_columns(&[("", 36.0, 0.0), ("Game", 0.0, 1.4), ("Console", 0.0, 1.1), ("Media", 0.0, 0.6), ("Missing", 0.0, 1.3), ("Last Run", 0.0, 1.1)]);
        let rows: Vec<Value> = vis
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let mark = if self.marked.contains(&g.path) { "☑" } else { "☐" }.to_owned();
                let media = format!("{} of {}", g.have_count, g.total_count);
                let missing = if g.excluded {
                    "Excluded".to_owned()
                } else if g.missing.is_empty() {
                    String::new()
                } else if g.have_count == 0 && g.total_count > 0 {
                    "Everything".to_owned()
                } else {
                    g.missing.join(", ")
                };
                let is_focused = self.focus_zone == 1 && i == focused_idx;
                let is_scraping = running && active_path == Some(g.path.as_str());
                let last_run = if is_scraping {
                    if paused { "Paused".to_owned() } else { active_stage.unwrap_or("Scraping…").to_owned() }
                } else {
                    g.last_run.clone()
                };
                let mut row = eclipse_row(i, &g.path, is_focused, vec![mark, g.title.clone(), g.console.clone(), media, missing, last_run]);
                if is_scraping {
                    row["scraping"] = json!(true);
                }
                row["rowActionLabel"] = json!("Match");
                row["rowActionCode"] = json!(12);
                row
            })
            .collect();

        let status_filters: Vec<Value> = [
            ("all", "All"),
            ("missing", "Missing Art"),
            ("never", "Never Scraped"),
            ("incomplete", "Incomplete"),
            ("novideo", "Video Missing"),
            ("excluded", "Excluded"),
        ]
        .iter()
        .map(|(k, l)| {
            json!({
                "key": k,
                "label": l,
                "active": self.status_filter == *k,
                "objectName": format!("scrapeStatusFilter.{k}"),
            })
        })
        .collect();

        let aside = if let Some(g) = vis.get(focused_idx).copied() {
            let tiles_vec = self.focused_media.as_ref().filter(|(p, _)| p == &g.path).map(|(_, t)| t.clone()).unwrap_or_default();
            let screenshot_url = tiles_vec.iter().find(|t| t.kind == "screenshot" && t.present).map(|t| t.source_url.clone()).unwrap_or_default();
            let tiles: Vec<Value> = tiles_vec
                .iter()
                .enumerate()
                .map(|(idx, t)| {
                    json!({
                        "kind": t.kind,
                        "isVideo": t.kind == "video",
                        "label": if t.present { t.label.clone() } else { format!("{}: missing", t.label) },
                        "present": t.present,
                        "source": t.source_url,
                        "stillSource": if t.kind == "video" { screenshot_url.clone() } else { String::new() },
                        "objectName": format!("mediaTile.{idx}"),
                        "boxObjectName": format!("mediaBox.{idx}"),
                        "labelObjectName": format!("mediaLabel.{idx}"),
                    })
                })
                .collect();
            let mut lines = Vec::new();
            for t in &tiles_vec {
                if t.present {
                    let i = lines.len();
                    lines.push(eclipse_aside_line(i, &format!("{}: {}", t.label, t.origin), false));
                }
            }
            let last_line = if g.last_run.is_empty() { "Last run: Not scraped yet".to_owned() } else { format!("Last run: {}", g.last_run) };
            let i = lines.len();
            lines.push(eclipse_aside_line(i, &last_line, true));
            json!({
                "title": g.title,
                "subtitle": format!("Console: {}", g.console),
                "subtitleMuted": false,
                "tiles": tiles,
                "lines": lines,
            })
        } else {
            json!({ "title": "No games", "subtitle": "", "subtitleMuted": true, "tiles": [], "lines": [] })
        };

        let mark_prefix = match self.marked.len() {
            0 => "Nothing marked".to_owned(),
            n => format!("{} marked to scrape", crate::words::games(n)),
        };
        let mark_bar_text = format!("{mark_prefix} · Nothing is sent to ScreenScraper until Apply.");
        let toggles = vec![
            json!({ "key": "videos", "label": format!("Videos · {}", if self.videos { "On" } else { "Off" }), "on": self.videos, "focused": self.focus_zone == 2 && self.focused_toggle_idx == 0, "objectName": "markToggle.0", "labelObjectName": "markToggleWords.0" }),
            json!({ "key": "overwrite", "label": format!("Overwrite · {}", if self.overwrite { "On" } else { "Off" }), "on": self.overwrite, "focused": self.focus_zone == 2 && self.focused_toggle_idx == 1, "objectName": "markToggle.1", "labelObjectName": "markToggleWords.1" }),
        ];
        let can_resume = self.queued_count > 0 && !running;
        let resume_slot = usize::from(can_resume);
        let kinds_start = 2 + resume_slot;
        let kind_chips: Vec<Value> = MEDIA_KINDS
            .iter()
            .enumerate()
            .map(|(i, (key, label))| {
                let on = self.media_kinds.get(*key).copied().unwrap_or(false);
                json!({
                    "key": key,
                    "label": label,
                    "on": on,
                    "focused": self.focus_zone == 4 && self.focused_config_idx == kinds_start + i,
                    "objectName": format!("scrapeKind.{i}"),
                    "labelObjectName": format!("scrapeKindWords.{i}"),
                })
            })
            .collect();
        let on_kinds = MEDIA_KINDS.iter().filter(|(k, _)| self.media_kinds.get(*k).copied().unwrap_or(false)).count();
        let account_summary = if self.account_signed_in {
            if self.account_verified.is_empty() { format!("Member: {}", self.account_name) } else { format!("Member: {} ({})", self.account_name, self.account_verified) }
        } else {
            "Not signed in (developer quota)".to_owned()
        };
        let quota_pct = match self.quota_max_per_day {
            Some(max) if max > 0 => ((self.quota_requests * 100) / max).min(100),
            _ => 0,
        };
        let eff_threads = self.threads.clamp(1, 6);
        let quota_line = match self.quota_max_per_day {
            Some(max) => format!("{} / {} req today ({quota_pct}%) · {} {}", grouped(self.quota_requests as usize), grouped(max as usize), eff_threads, if eff_threads == 1 { "thread" } else { "threads" }),
            None => format!("{} req today · {} {}", grouped(self.quota_requests as usize), eff_threads, if eff_threads == 1 { "thread" } else { "threads" }),
        };
        let mut login_help = Vec::new();
        eclipse_help_entry(&mut login_help, UiButton::Accept, None, "Type");
        eclipse_help_entry(&mut login_help, UiButton::Back, None, "Delete");
        eclipse_help_entry(&mut login_help, UiButton::Search, None, "Space");
        eclipse_help_entry(&mut login_help, UiButton::Screensaver, None, "Done");
        let mut actions = vec![
            json!({
                "objectName": "scrapeEnabledToggle",
                "labelObjectName": "scrapeEnabledWords",
                "label": if self.scraping_enabled { "ScreenScraper · On" } else { "ScreenScraper · Off" },
                "actionKey": "Scraping",
                "on": self.scraping_enabled,
                "focused": self.focus_zone == 4 && self.focused_config_idx == 0,
            }),
            json!({
                "objectName": "scrapeAccountBtn",
                "labelObjectName": "scrapeAccountWords",
                "label": if self.account_signed_in { "Sign out" } else { "Log in" },
                "actionKey": "login",
                "on": self.account_signed_in,
                "focused": self.focus_zone == 4 && self.focused_config_idx == 1,
            }),
        ];
        if can_resume {
            actions.push(json!({
                "objectName": "scrapeResumeBtn",
                "labelObjectName": "scrapeResumeWords",
                "label": format!("Resume ({})", grouped(self.queued_count)),
                "actionKey": "resume",
                "on": false,
                "focused": self.focus_zone == 4 && self.focused_config_idx == 2,
            }));
        }
        let all_non_excl = self.games.iter().filter(|g| !g.excluded).count();
        let filtered_missing = vis.iter().filter(|g| !g.excluded && !g.missing.is_empty()).count();
        let active_rules = vec![
            json!({ "key": "cycle-region", "label": format!("Region: {}", self.region) }),
            json!({ "key": "toggle-region-fallback", "label": format!("Fallback: {}", if self.region_fallback { "On" } else { "Off" }) }),
            json!({ "key": "cycle-lang", "label": format!("Lang: {}", self.language) }),
            json!({ "key": "toggle-game-names", "label": format!("Titles: {}", if self.game_names { "On" } else { "Off" }) }),
            json!({ "key": "overwrite", "label": format!("Overwrite: {}", if self.overwrite { "On" } else { "Off" }) }),
        ];
        let live_log = self.live_log_entries();
        let right_tab_index = match self.right_tab.as_str() {
            "account" => 1,
            "log" => 2,
            _ => 0,
        };
        let right_tabs = vec![
            json!({ "key": "media", "index": 0, "label": "Media & Rules", "name": "scrapeTabMedia", "active": right_tab_index == 0 }),
            json!({ "key": "account", "index": 1, "label": "Account & Quota", "name": "scrapeTabAccount", "active": right_tab_index == 1 }),
            json!({ "key": "log", "index": 2, "label": format!("Live Log ({})", live_log.len()), "name": "scrapeTabLog", "active": right_tab_index == 2 }),
        ];
        let account_extra_pills = vec![
            json!({
                "label": format!("OpenEmu Fallback: {}", if self.openemu_fallback { "On" } else { "Off" }),
                "actionKey": "OpenEmuFallback",
                "on": self.openemu_fallback,
            }),
            json!({
                "label": format!("Workers: {eff_threads} Threads \u{25C0}\u{25B6}"),
                "actionKey": "step-threads",
                "on": false,
            }),
        ];
        let mut config = json!({
            "enabled": self.scraping_enabled,
            "enabledTopLabel": format!("ScreenScraper: {}", if self.scraping_enabled { "Enabled" } else { "Disabled" }),
            "provider": self.provider,
            "providerLabel": self.provider_label(),
            "providerTopLabel": format!("Provider: {}", self.provider_label()),
            "openEmuFallback": self.openemu_fallback,
            "openEmuTopLabel": format!("OpenEmu Fallback: {}", if self.openemu_fallback { "On" } else { "Off" }),
            "threads": eff_threads,
            "threadsTopLabel": format!("Threads: {eff_threads}T"),
            "scrapeSelectedLabel": format!("Scrape Selected ({})", self.marked.len()),
            "scrapeAllLabel": format!("Scrape All ({all_non_excl})"),
            "scrapeFilteredLabel": format!("Scrape Filtered Missing ({filtered_missing})"),
            "rightTab": self.right_tab,
            "rightTabIndex": right_tab_index,
            "rightTabs": right_tabs,
            "activeRulesHeading": "ACTIVE RULES",
            "accountExtraPills": account_extra_pills,
            "emptyLogNote": "Start a batch scrape to watch real-time worker telemetry.",
            "signedIn": self.account_signed_in,
            "accountName": self.account_name,
            "accountSummary": account_summary,
            "quotaPct": quota_pct,
            "queued": self.queued_count,
            "canResume": can_resume,
            "allNonExcl": all_non_excl,
            "filteredMissingCount": filtered_missing,
            "selectedCount": self.marked.len(),
            "actions": actions,
            "activeRules": active_rules,
        });
        if let Some(obj) = config.as_object_mut() {
            obj.insert("liveLogCount".into(), json!(live_log.len()));
            obj.insert("liveLog".into(), json!(live_log));
            obj.insert("quotaLine".into(), json!(quota_line));
            obj.insert("note".into(), json!(self.account_note));
            obj.insert("kindsSummary".into(), json!(format!("All 11 Media Kinds ({on_kinds}/{} Enabled)", MEDIA_KINDS.len())));
            obj.insert("kinds".into(), json!(kind_chips));
            obj.insert("eraseIcon".into(), json!(crate::search_eclipse::ERASE_ICON));
            obj.insert("cancelLoginKey".into(), json!("cancel-login"));
            obj.insert("loginActionLines".into(), json!("space Search\ndone Screensaver\n"));
            obj.insert("loginHelp".into(), json!(serde_json::to_string(&login_help).unwrap_or_else(|_| "[]".to_owned())));
            obj.insert("loginOpen".into(), json!(self.login_step > 0));
            obj.insert("loginStep".into(), json!(self.login_step));
            obj.insert("loginTitle".into(), json!(if self.login_step == 2 { "ScreenScraper password" } else { "Log in to ScreenScraper" }));
            obj.insert("loginPrompt".into(), json!(if self.login_step == 2 { format!("Password for {}", self.pending_user) } else { "Your ScreenScraper member user name.".to_owned() }));
            obj.insert("loginSecret".into(), json!(self.login_step == 2));
        }

        let help = eclipse_table_help("Mark", "Console");
        let counter = if vis.is_empty() { "0 of 0".to_owned() } else { format!("{} of {}", grouped(focused_idx + 1), grouped(vis.len())) };
        json!({
            "mode": "scraper",
            "statusOpen": false,
            "monitor": monitor,
            "percentSuffix": "%",
            "trail": eclipse_trail(&["Tools", "Scraper"]),
            "percentSuffix": "%",
            "systemsRailHeading": format!("SYSTEMS ({})", self.consoles.len()),
            "title": "Scraper",
            "subtitle": subtitle,
            "filters": filters,
            "statusFilters": status_filters,
            "columns": columns,
            "colWidths": col_widths,
            "rows": rows,
            "emptyMessage": "No games match this filter.",
            "focusedIndex": if vis.is_empty() { -1 } else { focused_idx as i32 },
            "focusedZone": self.focus_zone,
            "focusedFilterIndex": self.focused_filter_idx,
            "focusedToggleIndex": self.focused_toggle_idx,
            "focusedAsideKey": self.focused_row_key.clone().unwrap_or_default(),
            "aside": aside,
            "markBarText": mark_bar_text,
            "toggles": toggles,
            "config": config,
            "footerHelp": help,
            "actionLines": "more Screensaver\nlist Options\napply Menu\nprevFilter PageUp\nnextFilter PageDown\n",
            "counter": counter,
            "asideObjectName": "scraperAside",
            "asideTitleObjectName": "asideHeading",
            "asideSubObjectName": "asideConsole",
            "markBarObjectName": "scraperMarkBar",
            "markBarTextObjectName": "scraperMarkSummary",
            "footerObjectName": "scraperFooter",
            "helpObjectName": "scraperHelp",
            "counterObjectName": "scraperCounter",
        })
    }

    fn live_log_entries(&self) -> Vec<Value> {
        let Some(p) = self.latest_progress.as_ref() else { return Vec::new() };
        p.get("results")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(24)
            .enumerate()
            .map(|(i, r)| {
                let title = game_stem(r.get("path").and_then(Value::as_str).unwrap_or(""));
                let out = r.get("outcome").and_then(Value::as_str).unwrap_or("");
                let skipped = r.get("skipped").and_then(Value::as_bool).unwrap_or(false);
                let ok = out == "found" && !skipped;
                let tag = if skipped { "Skipped" } else if ok { "✓ Scraped" } else if out == "unknown" { "Not found" } else { "Failed" };
                json!({
                    "ts": format!("#{}", i + 1),
                    "text": format!("{tag} · {title}"),
                    "ok": ok,
                })
            })
            .collect()
    }

    fn monitor_projection(&self, running: bool, run: Option<&Run>, problem: Option<&str>) -> Value {
        let p = self.latest_progress.as_ref();
        let state = p.and_then(|v| v.get("state")).and_then(Value::as_str).or_else(|| run.map(|r| r.state.as_str())).unwrap_or("idle");
        let paused = p.and_then(|v| v.get("paused")).and_then(Value::as_bool).or_else(|| run.map(|r| r.paused)).unwrap_or(false);
        let total = p.and_then(|v| v.get("total")).and_then(Value::as_u64).or_else(|| run.map(|r| r.total)).unwrap_or(0);
        let done = p.and_then(|v| v.get("done")).and_then(Value::as_u64).or_else(|| run.map(|r| r.done)).unwrap_or(0);
        let remaining = total.saturating_sub(done);
        let found = p.and_then(|v| v.get("found")).and_then(Value::as_u64).unwrap_or(0);
        let unknown = p.and_then(|v| v.get("unknown")).and_then(Value::as_u64).unwrap_or(0);
        let failed = p.and_then(|v| v.get("failed")).and_then(Value::as_u64).or_else(|| run.map(|r| r.failed)).unwrap_or(0);
        let skipped = p.and_then(|v| v.get("skipped")).and_then(Value::as_u64).unwrap_or(0);
        let openemu = p.and_then(|v| v.get("failover")).and_then(|f| f.get("found")).and_then(Value::as_u64).unwrap_or(0);
        let working_ticks = p.and_then(|v| v.get("working_ticks")).and_then(Value::as_i64).unwrap_or(0);
        let elapsed_secs = if working_ticks > 0 { working_ticks / TICKS_PER_SECOND } else if self.started_at_ms > 0 { (now() - self.started_at_ms).max(0) } else { 0 };
        let why = problem.map(str::to_owned).or_else(|| p.and_then(|v| v.get("why")).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned)).or_else(|| run.and_then(|r| r.why.clone()));

        let games_label = if total == 1 { "game" } else { "games" };
        let pct = if total == 0 { 0 } else { ((done * 100) / total).min(100) };
        let fraction = if total == 0 { 0.0 } else { (done as f64 / total as f64).clamp(0.0, 1.0) };
        let heading = match (running, paused, state) {
            (true, true, _) => format!("Scrape paused · {} of {} {games_label} ({pct}%)", grouped(done as usize), grouped(total as usize)),
            (true, false, _) => format!("Scraping {} of {} {games_label} ({pct}%)", grouped(done as usize), grouped(total as usize)),
            (false, _, "cancelled" | "stopped") => format!("Stopped · {} of {} {games_label}", grouped(done as usize), grouped(total as usize)),
            (false, _, _) if why.is_some() => format!("Failed · {} of {} {games_label}", grouped(done as usize), grouped(total as usize)),
            _ => format!("Batch complete · {} of {} {games_label}", grouped(done as usize), grouped(total as usize)),
        };

        let cur = p.and_then(|v| v.get("current")).filter(|c| !c.is_null());
        let sys_name = |id: &str| self.consoles.iter().find(|c| c.0 == id).map(|c| c.1.clone()).unwrap_or_else(|| id.to_owned());
        let max_threads = p
            .and_then(|v| v.get("quota"))
            .and_then(|q| q.get("threads"))
            .and_then(Value::as_u64)
            .or_else(|| run.map(|r| r.max_threads))
            .unwrap_or(self.threads.max(self.quota_threads))
            .clamp(1, 6);
        let workers_live = p.and_then(|v| v.get("workers")).and_then(Value::as_bool).or_else(|| run.map(|r| r.workers_live)).unwrap_or(false);
        let mut workers: Vec<Value> = Vec::new();
        if running && !paused {
            if let Some(arr) = p.and_then(|v| v.get("active_workers").or_else(|| v.get("workers_list"))).and_then(Value::as_array) {
                for (i, w) in arr.iter().take(max_threads as usize).enumerate() {
                    let slot = i + 1;
                    let path = w.get("path").and_then(Value::as_str).unwrap_or("");
                    let sys = w.get("system").and_then(Value::as_str).unwrap_or("");
                    let step = w.get("step").and_then(Value::as_str).unwrap_or("");
                    let kind = w.get("kind").and_then(Value::as_str).unwrap_or("media");
                    let wpct = w.get("pct").and_then(Value::as_u64).unwrap_or(pct);
                    let stage = match step {
                        "downloading" => format!("Downloading {kind}"),
                        "arrived" => format!("Saved {kind}"),
                        _ => "Looking up on ScreenScraper".to_owned(),
                    };
                    workers.push(json!({
                        "slot": slot,
                        "slotBadge": format!("T{slot}"),
                        "path": path,
                        "title": game_stem(path),
                        "system": sys,
                        "console": sys_name(sys),
                        "titleLine": if sys_name(sys).is_empty() { game_stem(path) } else { format!("{} \u{00B7} {}", game_stem(path), sys_name(sys)) },
                        "stage": stage,
                        "kind": kind,
                        "pct": wpct,
                        "objectName": format!("scrapeWorkerCard.{i}"),
                    }));
                }
            }
            if workers.is_empty() {
                if let Some(c) = cur {
                    let path = c.get("path").and_then(Value::as_str).unwrap_or("");
                    let sys = c.get("system").and_then(Value::as_str).unwrap_or("");
                    let step = c.get("step").and_then(Value::as_str).unwrap_or("");
                    let kind = c.get("kind").and_then(Value::as_str).unwrap_or("media");
                    let stage = match step {
                        "downloading" => format!("Downloading {kind}"),
                        "arrived" => format!("Saved {kind}"),
                        _ => "Looking up on ScreenScraper".to_owned(),
                    };
                    workers.push(json!({
                        "slot": 1,
                        "slotBadge": "T1",
                        "path": path,
                        "title": game_stem(path),
                        "system": sys,
                        "console": sys_name(sys),
                        "titleLine": if sys_name(sys).is_empty() { game_stem(path) } else { format!("{} \u{00B7} {}", game_stem(path), sys_name(sys)) },
                        "stage": stage,
                        "kind": kind,
                        "pct": pct,
                        "objectName": "scrapeWorkerCard.0",
                    }));
                } else if workers_live {
                    workers.push(json!({
                        "slot": 1,
                        "slotBadge": "T1",
                        "path": "",
                        "title": "Opening ScreenScraper session",
                        "system": "",
                        "console": "",
                        "titleLine": "Opening ScreenScraper session",
                        "stage": "Preparing queue",
                        "kind": "",
                        "pct": pct,
                        "objectName": "scrapeWorkerCard.0",
                    }));
                }
                let want_slots = (max_threads as usize).min(remaining.max(1) as usize);
                for slot in (workers.len() + 1)..=want_slots {
                    let i = slot - 1;
                    workers.push(json!({
                        "slot": slot,
                        "slotBadge": format!("T{slot}"),
                        "path": "",
                        "title": format!("Worker T{slot} ready"),
                        "system": "",
                        "console": "",
                        "titleLine": format!("Worker T{slot} · Pool Slot"),
                        "stage": "Awaiting next queue item",
                        "kind": "",
                        "pct": 0,
                        "objectName": format!("scrapeWorkerCard.{i}"),
                    }));
                }
            }
        }
        let active_workers = workers.len() as u64;

        let pace_line = if running && done > 0 && total > done && elapsed_secs > 0 {
            let left = (elapsed_secs * (total - done) as i64) / done as i64;
            format!("Elapsed {} · ~{} left", format_duration(elapsed_secs), format_duration(left))
        } else {
            format!("Elapsed {}", format_duration(elapsed_secs))
        };
        let counts_line = format!("Found {found} · Not found {unknown} · Failed {failed} · Skipped {skipped} · OpenEmu {openemu}");
        let quota_req = p.and_then(|v| v.get("quota")).and_then(|q| q.get("requests")).and_then(Value::as_u64).unwrap_or(self.quota_requests);
        let quota_max = p.and_then(|v| v.get("quota")).and_then(|q| q.get("max_per_day")).and_then(Value::as_u64).or(self.quota_max_per_day);
        let quota_line = match quota_max {
            Some(max) => format!("{quota_req}/{max} req today"),
            None => format!("{quota_req} req today"),
        };

        let recent: Vec<String> = p
            .and_then(|v| v.get("results"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(3)
            .map(|r| {
                let title = game_stem(r.get("path").and_then(Value::as_str).unwrap_or(""));
                let out = r.get("outcome").and_then(Value::as_str).unwrap_or("");
                let skipped = r.get("skipped").and_then(Value::as_bool).unwrap_or(false);
                let desc = if skipped {
                    "skipped".to_owned()
                } else {
                    match out {
                        "found" => "found".to_owned(),
                        "unknown" => "not found".to_owned(),
                        "retry" => "retrying".to_owned(),
                        "stopped" => "stopped".to_owned(),
                        _ => "failed".to_owned(),
                    }
                };
                format!("{title}: {desc}")
            })
            .collect();

        let thread_words = if max_threads == 1 { "1 thread".to_owned() } else { format!("{max_threads} threads") };
        let workers_label = if active_workers > 0 {
            format!("{active_workers} active \u{00B7} pool up to {thread_words}")
        } else {
            format!("Idle \u{00B7} pool up to {thread_words}")
        };
        json!({
            "shown": true,
            "running": running,
            "paused": paused,
            "completed": !running && total > 0,
            "heading": heading,
            "total": total,
            "done": done,
            "remaining": remaining,
            "doneBadge": format!("{done} Done"),
            "remainingBadge": format!("{remaining} Left"),
            "failed": failed,
            "failedCountsLine": format!("{failed} Failed \u{00B7} {quota_line}"),
            "pct": pct,
            "fraction": fraction,
            "activeWorkers": active_workers,
            "maxThreads": max_threads,
            "workersLabel": workers_label,
            "workers": workers,
            "paceLine": pace_line,
            "countsLine": counts_line,
            "quotaLine": quota_line,
            "why": why.unwrap_or_default(),
            "recentLines": recent,
            "monitorBtnIdx": self.monitor_btn,
            "pauseFocused": self.focus_zone == 3 && self.monitor_btn == 0,
            "cancelFocused": self.focus_zone == 3 && (self.monitor_btn == 1 || !running),
            "pauseLabel": if paused { "Resume" } else { "Pause" },
            "cancelLabel": if running { "Cancel..." } else { "Clear" },
        })
    }
}
