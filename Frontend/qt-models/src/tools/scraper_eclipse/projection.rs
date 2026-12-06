use super::{game_stem, EclipseScraper, MEDIA_KINDS, TICKS_PER_SECOND};
use crate::scrape_run::Run;
use crate::tools::{
    eclipse_aside_line, eclipse_columns, eclipse_filter, eclipse_help_entry, eclipse_row,
    eclipse_table_help, eclipse_trail,
};
use crate::words::{grouped, now};
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};

fn format_duration(secs: i64) -> String {
    let s = secs.max(0);
    let h = s / 3600;
    let m = (s % 3600) / 60;
    let rem = s % 60;
    if h > 0 { format!("{h}:{m:02}:{rem:02}") } else { format!("{m}:{rem:02}") }
}

impl EclipseScraper {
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
        let mut all_filter = eclipse_filter(crate::tools::scraper::ALL, "All", self.active_filter == crate::tools::scraper::ALL);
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
