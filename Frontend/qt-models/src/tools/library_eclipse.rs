//! Eclipse Library Manager (#68) facade: state, navigation, batch edits, and card subpage builders.

mod findings;
mod projection;

use super::{eclipse_format_size, eclipse_move_row, eclipse_step_filter, eclipse_step_row_up, Effect};
use crate::card::{Pane as CardPane, Row as CardRow};
use crate::clients::ClientSource;
use crate::library::LibrarySource;
use crate::question::{confirm, Question};
use crate::settings_shown::planet_of;
use crate::words::{now, utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

pub(crate) const HIDE_ONE: &str = "eclipse-lib-hide-one";
pub(crate) const APPLY_BATCH: &str = "eclipse-lib-apply";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FindingKind {
    SameDump,
    SameGame,
    Broken,
    Unrecognised,
    HiddenOnly,
}

#[derive(Clone, Debug)]
pub(crate) struct DumpMember {
    pub source: String,
    pub size: u64,
    pub package: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct CheckedFile {
    pub source: String,
    pub system: String,
    pub checks: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub(crate) struct LibraryFindingRow {
    pub row_key: String,
    pub kind: FindingKind,
    pub source: String,
    pub full_path: String,
    pub filename: String,
    pub console: String,
    pub finding_text: String,
    pub group_text: String,
    pub size: u64,
    pub hidden: bool,
    pub others: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SortBy {
    #[default]
    Finding,
    Name,
    Console,
    Size,
}

impl SortBy {
    pub fn label(self) -> &'static str {
        match self {
            SortBy::Finding => "Finding",
            SortBy::Name => "Name",
            SortBy::Console => "Console",
            SortBy::Size => "Size",
        }
    }

    pub fn step(self, by: i32) -> SortBy {
        const ALL: [SortBy; 4] = [SortBy::Finding, SortBy::Name, SortBy::Console, SortBy::Size];
        let at = ALL.iter().position(|s| *s == self).unwrap_or(0);
        ALL[eclipse_step_filter(ALL.len(), at, by)]
    }
}

pub(crate) fn check_name(check: &str) -> &str {
    match check {
        "size" => "Size",
        "sheet" => "Disc sheet",
        "archive" => "Archive",
        "chd" => "CHD",
        "header" => "Header checksum",
        other => other,
    }
}

#[derive(Default)]
pub(crate) struct EclipseLibrary {
    pub enabled: bool,
    pub client: Option<Arc<ClientSource>>,
    pub library_root: Option<String>,
    pub consoles: HashMap<String, String>,
    pub console_orbs: HashMap<String, (i32, String)>,
    pub claimants: HashMap<String, String>,
    pub hidden_paths: BTreeSet<String>,
    pub dump_groups: Vec<Vec<DumpMember>>,
    pub broken_files: Vec<CheckedFile>,
    pub scraped_files: Vec<ScrapedEntry>,
    pub rows: Vec<LibraryFindingRow>,
    pub total_files: usize,
    pub checked_once: bool,
    pub pending_queue: Vec<String>,
    pub active_filter: String,
    pub active_console: String,
    pub focus_zone: usize,
    pub focused_filter_idx: usize,
    pub focused_row_key: Option<String>,
    pub sort_by: SortBy,
    pub search: String,
    pub marked: BTreeMap<String, (String, bool)>,
    pub pending_single: Option<(String, bool)>,
    pub library_changed: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct ScrapedEntry {
    pub path: String,
    pub rel: String,
    pub system: String,
    pub name: String,
    pub md5: String,
    pub bytes: u64,
    pub recognised: bool,
    pub game_id: Option<i64>,
}

const FILTERS: [(&str, &str); 6] = [
    ("all", "All"),
    ("same_dump", "Same Dump"),
    ("same_game", "Same Game"),
    ("broken", "Broken or Suspect"),
    ("unrecognised", "Unrecognised"),
    ("hidden", "Hidden"),
];

fn norm_slash(p: &str) -> String {
    p.replace('\\', "/")
}

fn relative_in(root: &str, full: &str) -> Option<String> {
    let r = Path::new(root);
    let f = Path::new(full);
    let rel = f.strip_prefix(r).ok()?;
    let s = norm_slash(&rel.to_string_lossy());
    (!s.is_empty() && s != ".").then_some(s)
}

fn full_in(root: Option<&str>, source: &str) -> String {
    match root {
        Some(r) => Path::new(r).join(source).to_string_lossy().into_owned(),
        None => source.to_owned(),
    }
}

fn display_path(full_path: &str, library_root: Option<&str>, source: &str) -> String {
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() && full_path.starts_with(&home) {
            let tail = full_path[home.len()..].trim_start_matches('/');
            return norm_slash(&format!("~/{tail}"));
        }
    }
    if let Some(root) = library_root {
        let base = Path::new(root).file_name().and_then(|s| s.to_str()).unwrap_or("Library");
        return norm_slash(&format!("~/{base}/{source}"));
    }
    norm_slash(full_path)
}

fn native_engine_orb(engine: &str) -> Option<(i32, String)> {
    match engine.to_ascii_lowercase().as_str() {
        "moon" | "venus" | "mars" | "mercury" | "endou" | "nephrite" | "diamond" | "sapphire" => {
            Some((planet_of(engine, false, true), engine.to_owned()))
        }
        _ => None,
    }
}

fn compact_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

impl EclipseLibrary {
    pub fn attach(&mut self, platform_library: &str, cores: &str) {
        if self.client.is_some() || platform_library.is_empty() {
            return;
        }
        self.focus_zone = 1;
        if let Ok(client) = crate::clients::source_for(platform_library, cores) {
            self.library_root = client
                .settings()
                .ok()
                .and_then(|s| s.get("RomDirectory").and_then(Value::as_str).map(str::to_owned));
            self.client = Some(Arc::new(client));
        }
    }

    pub fn visible_rows(&self) -> Vec<&LibraryFindingRow> {
        let q = self.search.trim().to_lowercase();
        let filter_con = !self.active_console.is_empty() && self.active_console != "all";
        self.rows
            .iter()
            .filter(|r| {
                let filter_ok = match self.active_filter.as_str() {
                    "same_dump" => r.kind == FindingKind::SameDump,
                    "same_game" => r.kind == FindingKind::SameGame,
                    "broken" => r.kind == FindingKind::Broken,
                    "unrecognised" => r.kind == FindingKind::Unrecognised,
                    "hidden" => r.hidden,
                    _ => r.kind != FindingKind::HiddenOnly,
                };
                let console_ok = !filter_con || r.console == self.active_console;
                filter_ok && console_ok && (q.is_empty() || r.filename.to_lowercase().contains(&q) || r.console.to_lowercase().contains(&q) || r.finding_text.to_lowercase().contains(&q))
            })
            .collect()
    }

    pub fn choose_console(&mut self, console: &str) {
        self.active_console = if console.is_empty() || console == "all" { "all".to_owned() } else { console.to_owned() };
        self.focused_row_key = None;
        self.ensure_focus();
    }

    pub fn focused_row(&self) -> Option<&LibraryFindingRow> {
        let vis = self.visible_rows();
        self.focused_row_key.as_ref().and_then(|k| vis.iter().copied().find(|r| &r.row_key == k)).or_else(|| vis.first().copied())
    }

    pub fn ensure_focus(&mut self) {
        let vis = self.visible_rows();
        self.focused_row_key = self
            .focused_row_key
            .as_ref()
            .and_then(|k| vis.iter().find(|r| &r.row_key == k).map(|r| r.row_key.clone()))
            .or_else(|| vis.first().map(|r| r.row_key.clone()));
    }

    pub fn choose_filter(&mut self, key: &str) {
        if let Some(at) = FILTERS.iter().position(|(k, _)| *k == key) {
            self.active_filter = key.to_owned();
            self.focused_filter_idx = at;
            self.focused_row_key = None;
            self.ensure_focus();
        }
    }

    pub fn step_filter(&mut self, delta: i32) {
        let next = eclipse_step_filter(FILTERS.len(), self.focused_filter_idx, delta);
        self.choose_filter(FILTERS[next].0);
    }

    pub fn toggle_mark(&mut self, row: &LibraryFindingRow) {
        if self.marked.remove(&row.full_path).is_none() {
            self.marked.insert(row.full_path.clone(), (row.filename.clone(), !row.hidden));
        }
    }

    pub fn ask_hide_single(&mut self, row: &LibraryFindingRow) -> Effect {
        let hide = !row.hidden;
        self.pending_single = Some((row.full_path.clone(), hide));
        let title = if hide {
            format!("Hide {} from the library?", row.filename)
        } else {
            format!("Show {} in the library again?", row.filename)
        };
        let mut q = confirm(&title, &["Only games.db changes: no file in the library is written, moved or removed. A hidden game is shown again from here, or by Settings ▸ Library ▸ Hidden games."]);
        q.choices[1] = if hide { "Hide" } else { "Show again" }.to_owned();
        Effect::Ask(q, HIDE_ONE.to_owned())
    }

    pub fn apply_edits(&mut self, changes: &[(String, bool)]) {
        let Some(client) = self.client.as_ref() else { return };
        let at = utc(now());
        for (path, hide) in changes {
            let val = if *hide { json!(crate::edits::YES) } else { Value::Null };
            let _ = client.library.change(&json!({
                "op": "save_edits",
                "path": path,
                "changes": { crate::edits::HIDDEN: val },
                "at": at,
            }));
        }
        self.library_changed = true;
        self.reload_metadata();
    }

    pub fn navigate(&mut self, dir: &str) -> Effect {
        let vis_keys: Vec<String> = self.visible_rows().into_iter().map(|r| r.row_key.clone()).collect();
        match dir {
            "up" if self.focus_zone == 1 => {
                eclipse_step_row_up(&vis_keys, &mut self.focused_row_key, &mut self.focus_zone);
            }
            "down" => {
                if self.focus_zone == 0 {
                    if !vis_keys.is_empty() {
                        self.focus_zone = 1;
                    }
                } else if self.focus_zone == 1 {
                    let idx = self.focused_row_key.as_ref().and_then(|k| vis_keys.iter().position(|x| x == k)).unwrap_or(0);
                    self.focused_row_key = vis_keys.get(eclipse_move_row(vis_keys.len(), idx, 1)).cloned();
                }
            }
            "left" if self.focus_zone == 0 => self.focused_filter_idx = eclipse_step_filter(FILTERS.len(), self.focused_filter_idx, -1),
            "right" if self.focus_zone == 0 => self.focused_filter_idx = eclipse_step_filter(FILTERS.len(), self.focused_filter_idx, 1),
            "accept" => {
                if self.focus_zone == 0 {
                    self.choose_filter(FILTERS[self.focused_filter_idx].0);
                    self.focus_zone = 1;
                } else if let Some(row) = self.focused_row().cloned() {
                    return self.ask_hide_single(&row);
                }
            }
            "prevFilter" => self.step_filter(-1),
            "nextFilter" => self.step_filter(1),
            _ => {}
        }
        Effect::Done
    }

    pub fn row_page(&self, key: &str) -> Vec<CardRow> {
        let Some(row) = self.rows.iter().find(|r| r.row_key == key) else { return Vec::new() };
        let mark_label = if self.marked.contains_key(&row.full_path) {
            "Unmark"
        } else if row.hidden {
            "Mark to show again"
        } else {
            "Mark to hide"
        };
        let hide_label = if row.hidden { "Show in library again…" } else { "Hide from library…" };
        let mut out = vec![
            CardRow::new("toggle-mark", mark_label).pane(CardPane::said(mark_label, "Marked files change in games.db together when you choose Apply.")),
            CardRow::new("hide-one", hide_label).pane(CardPane::said("Only games.db changes: no file in the library is written, moved or removed.", "")),
            CardRow::new("detail.console", "Console").value(&row.console).pane(CardPane::said(&row.console, "")),
            CardRow::new("detail.path", "File").value(&row.source).pane(CardPane::said(&row.source, "")),
            CardRow::new("detail.finding", "Finding").value(&row.finding_text).pane(CardPane::said(&row.finding_text, "")),
            CardRow::new("detail.size", "Size").value(&eclipse_format_size(row.size)).pane(CardPane::said(&eclipse_format_size(row.size), "")),
        ];
        if !row.others.is_empty() {
            let rel = row.others.join(", ");
            out.push(CardRow::new("detail.related", "Related files").value(&rel).pane(CardPane::said(&rel, "")));
        }
        out
    }

    pub fn list_page(&self) -> Vec<CardRow> {
        let mut out = vec![
            CardRow::new(super::SEARCH, "Search"),
            CardRow::new("sort", "Sort").value(self.sort_by.label()).steps(),
            CardRow::new("run-check", "Check every dump"),
            CardRow::new("run-dups", "Find duplicates"),
            CardRow::new("mark-dups", "Mark duplicates to hide"),
            CardRow::new("mark-broken", "Mark broken or suspect to hide"),
            CardRow::new("clear-marks", "Clear marks"),
        ];
        if !self.search.is_empty() {
            out.insert(1, CardRow::new("clear-search", "Clear search").value(&self.search));
        }
        out
    }

    pub fn apply_question(&self) -> Effect {
        if self.marked.is_empty() {
            return Effect::Ask(
                Question {
                    title: "Nothing is marked".into(),
                    sentences: vec!["Press X (More) or SELECT (List) to mark files to hide or show again, or press A on a file to hide it now.".into()],
                    caption: String::new(),
                    choices: vec!["Close".into()],
                    back: Some(0),
                    picture: String::new(),
                },
                "noop".to_owned(),
            );
        }
        let hide_names: Vec<String> = self.marked.values().filter(|(_, h)| *h).map(|(n, _)| n.clone()).collect();
        let show_names: Vec<String> = self.marked.values().filter(|(_, h)| !*h).map(|(n, _)| n.clone()).collect();
        let mut lines = Vec::new();
        if !hide_names.is_empty() {
            lines.push(format!("Hide ({}): {}", hide_names.len(), hide_names.join(", ")));
        }
        if !show_names.is_empty() {
            lines.push(format!("Show again ({}): {}", show_names.len(), show_names.join(", ")));
        }
        lines.push("Only games.db changes: no file in the library is written, moved or removed.".to_owned());
        let mut q = confirm("Apply Library Manager changes?", &lines.iter().map(String::as_str).collect::<Vec<_>>());
        q.choices[1] = "Apply".to_owned();
        Effect::Ask(q, APPLY_BATCH.to_owned())
    }
}
