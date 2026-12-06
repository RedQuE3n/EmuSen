//! Declarative JSON board projection for Eclipse Library Manager (`LibraryManagerEclipse.qml`).

use super::{compact_size, display_path, EclipseLibrary, FindingKind, FILTERS};
use crate::tools::{eclipse_aside_line, eclipse_columns, eclipse_help_entry, eclipse_row, eclipse_trail};
use crate::words::grouped;
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

impl EclipseLibrary {
    pub fn projection(&self, running: bool) -> Value {
        let vis = self.visible_rows();
        let focused_idx = self.focused_row_key.as_ref().and_then(|k| vis.iter().position(|r| &r.row_key == k)).unwrap_or(0);
        let n_all = self.rows.iter().filter(|r| r.kind != FindingKind::HiddenOnly).count();
        let n_dump = self.rows.iter().filter(|r| r.kind == FindingKind::SameDump).count();
        let n_game = self.rows.iter().filter(|r| r.kind == FindingKind::SameGame).count();
        let n_broken = self.rows.iter().filter(|r| r.kind == FindingKind::Broken).count();
        let n_unrec = self.rows.iter().filter(|r| r.kind == FindingKind::Unrecognised).count();
        let n_hidden = self.rows.iter().filter(|r| r.hidden).count();
        let n_dup = n_dump + n_game;
        let checked_words = if running { "checking…" } else if self.checked_once { "checked today" } else { "not checked yet" };
        let subtitle = format!(
            "{} {} · ⚠ {} {} · {} {} · {} hidden · {checked_words}",
            grouped(self.total_files),
            if self.total_files == 1 { "file" } else { "files" },
            grouped(n_broken),
            if n_broken == 1 { "suspect dump" } else { "suspect dumps" },
            grouped(n_dup),
            if n_dup == 1 { "duplicate" } else { "duplicates" },
            grouped(self.hidden_paths.len()),
        );
        let counts = [n_all, n_dump, n_game, n_broken, n_unrec, n_hidden];
        let filters: Vec<Value> = FILTERS
            .iter()
            .zip(counts)
            .map(|((k, label), count)| {
                json!({
                    "key": k,
                    "label": label,
                    "countText": grouped(count),
                    "active": self.active_filter == *k,
                    "objectName": format!("filterPill.{k}"),
                    "labelObjectName": format!("filterWords.{k}"),
                    "countObjectName": format!("filterCount.{k}"),
                })
            })
            .collect();
        let (columns, col_widths) = eclipse_columns(&[("Game", 0.0, 1.3), ("Console", 0.0, 0.8), ("Finding", 0.0, 1.9), ("Group", 0.0, 0.5), ("Size", 0.0, 0.45), ("State", 0.0, 0.45)]);
        let rows: Vec<Value> = vis
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let state = match self.marked.get(&r.full_path) {
                    Some((_, true)) => "to hide",
                    Some((_, false)) => "to show",
                    None if r.hidden => "hidden",
                    None => "",
                };
                let (chip_text, chip_tone) = match self.marked.get(&r.full_path) {
                    Some((_, true)) => ("To hide", 1),
                    Some((_, false)) => ("To show", 2),
                    None if r.hidden => ("Hidden", 0),
                    None => match r.kind {
                        FindingKind::Broken => ("Suspect", 1),
                        FindingKind::SameDump => ("Duplicate", 2),
                        FindingKind::SameGame => ("Region", 2),
                        FindingKind::Unrecognised | FindingKind::HiddenOnly => ("", 0),
                    },
                };
                let (main_finding, sub_finding) = match r.kind {
                    FindingKind::Unrecognised => ("Not recognised by ScreenScraper".to_owned(), "Informational hint · plays normally".to_owned()),
                    FindingKind::Broken => (r.finding_text.clone(), "Integrity check failed".to_owned()),
                    FindingKind::SameDump => (
                        r.finding_text.clone(),
                        if r.others.is_empty() { String::new() } else { format!("Matches {}", r.others.join(", ")) },
                    ),
                    FindingKind::SameGame => (
                        r.finding_text.clone(),
                        if r.others.is_empty() { String::new() } else { format!("Also {}", r.others.join(", ")) },
                    ),
                    FindingKind::HiddenOnly => (r.finding_text.clone(), "Tracked in games.db only".to_owned()),
                };
                let group_cell = if r.group_text.is_empty() { "—".to_owned() } else { r.group_text.clone() };
                let is_focused = self.focus_zone == 1 && i == focused_idx;
                let mut val = eclipse_row(
                    i,
                    &r.row_key,
                    is_focused,
                    vec![r.filename.clone(), r.console.clone(), main_finding, group_cell, compact_size(r.size), state.to_owned()],
                );
                val["cellMono"] = json!([true, false, false, true, true, false]);
                val["cellSubs"] = json!(["", "", sub_finding, "", "", ""]);
                val["statusChip"] = json!({ "text": chip_text, "toneCode": chip_tone });
                val
            })
            .collect();

        let aside = if let Some(r) = vis.get(focused_idx).copied() {
            let rel_display = display_path(&r.full_path, self.library_root.as_deref(), &r.source);
            let (eyebrow, eyebrow_tone, diag) = match r.kind {
                FindingKind::Broken => (
                    "Broken or Suspect · Dump Check",
                    1,
                    format!("{}. Verify the source archive or re-convert from the original dump.", r.finding_text),
                ),
                FindingKind::SameDump => (
                    "Duplicate Dump · Exact Match",
                    2,
                    format!("{}. Byte-identical content detected against another file in the library.", r.finding_text),
                ),
                FindingKind::SameGame => (
                    "Duplicate Game · Alternate Build",
                    2,
                    format!("{}. Matched the same game identifier across multiple dumps.", r.finding_text),
                ),
                FindingKind::Unrecognised => (
                    "Unrecognised · Metadata Hint",
                    0,
                    "No ScreenScraper record matched this file's signature. Plays normally without issue.".to_owned(),
                ),
                FindingKind::HiddenOnly => (
                    "Hidden · games.db State",
                    0,
                    "Hidden from the library views in games.db only. File remains untouched on disk.".to_owned(),
                ),
            };
            let (planet_idx, console_display) = match self.console_orbs.get(&r.console) {
                Some((p, eng)) => (*p, format!("{} ({eng})", r.console)),
                None => (-3, r.console.clone()),
            };
            let sha_val = self
                .scraped_files
                .iter()
                .find(|s| s.path == r.full_path && !s.md5.is_empty())
                .map(|s| s.md5.clone())
                .unwrap_or_else(|| "Verified by dump check".to_owned());
            let mut facts = vec![
                json!({ "label": "Console", "value": console_display, "planet": planet_idx, "mono": false }),
                json!({ "label": "File size", "value": format!("{} ({} B)", compact_size(r.size), grouped(r.size as usize)), "planet": -3, "mono": true }),
                json!({ "label": "SHA-1 / Digest", "value": sha_val, "planet": -3, "mono": true }),
            ];
            if !r.others.is_empty() {
                facts.push(json!({ "label": "Related", "value": r.others.join(", "), "planet": -3, "mono": true }));
            }
            facts.push(json!({
                "label": "Visibility",
                "value": if r.hidden { "Hidden in library (games.db)" } else { "Shown in library (games.db)" },
                "planet": -3,
                "mono": false,
            }));
            let folder_path = Path::new(&r.full_path)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let lines = vec![eclipse_aside_line(0, &diag, false)];
            json!({
                "structured": true,
                "eyebrow": eyebrow,
                "eyebrowToneCode": eyebrow_tone,
                "title": r.filename,
                "subtitle": rel_display,
                "subtitleMuted": false,
                "diagObjectName": "asideLine.0",
                "diagnostic": diag,
                "facts": facts,
                "fullPath": r.full_path,
                "folderPath": folder_path,
                "isHidden": r.hidden,
                "toggleHideLabel": if r.hidden { "Unhide in Catalog" } else { "Hide in Catalog (games.db)" },
                "openDetailsLabel": "Open Game Details \u{203A}",
                "openFolderLabel": "Open Containing Folder",
                "canOpenGame": r.kind != FindingKind::Unrecognised && !r.full_path.is_empty(),
                "contractHeading": "Read-only library guarantee",
                "contractBody": "Hiding an entry updates games.db only. No file in your library folder is ever written, moved, or deleted by Library Manager.",
                "tiles": [],
                "lines": lines,
            })
        } else {
            let msg = if running { "Checking files in the library…" } else { "No findings under this filter." };
            json!({
                "structured": false,
                "title": "Library Manager",
                "subtitle": msg,
                "subtitleMuted": true,
                "tiles": [],
                "lines": [eclipse_aside_line(0, "Only games.db changes: no file in the library is written, moved or removed.", true)],
            })
        };

        let mark_bar_text = if self.marked.is_empty() {
            format!("Nothing marked · Findings: same dump {n_dump}, same game {n_game}, broken or suspect {n_broken}, unrecognised {n_unrec}.")
        } else {
            let hide_n = self.marked.values().filter(|(_, h)| *h).count();
            let show_n = self.marked.len() - hide_n;
            let mut parts = Vec::new();
            if hide_n > 0 {
                parts.push(format!("{hide_n} to hide"));
            }
            if show_n > 0 {
                parts.push(format!("{show_n} to show again"));
            }
            format!("{} · Only games.db changes on Apply.", parts.join(", "))
        };

        let a_label = if vis.get(focused_idx).is_some_and(|r| r.hidden) { "Show…" } else { "Hide…" };
        let mut help = Vec::new();
        eclipse_help_entry(&mut help, UiButton::Accept, None, a_label);
        eclipse_help_entry(&mut help, UiButton::Screensaver, None, "Mark");
        eclipse_help_entry(&mut help, UiButton::PageUp, Some(UiButton::PageDown), "Filter");
        eclipse_help_entry(&mut help, UiButton::Options, None, "Sort & jobs");
        eclipse_help_entry(&mut help, UiButton::Menu, None, "Apply marked…");
        eclipse_help_entry(&mut help, UiButton::Back, None, "Back");
        let counter = if vis.is_empty() { "0 of 0".to_owned() } else { format!("{} of {}", grouped(focused_idx + 1), grouped(vis.len())) };
        let mut console_counts: BTreeMap<String, usize> = BTreeMap::new();
        for r in &self.rows {
            if !r.console.is_empty() {
                *console_counts.entry(r.console.clone()).or_default() += 1;
            }
        }
        let system_count = console_counts.len();
        let active_con = if self.active_console.is_empty() { "all" } else { self.active_console.as_str() };
        let mut console_filters = vec![json!({
            "key": "all",
            "label": "All Systems",
            "chipLabel": format!("All Systems ({})", self.rows.len()),
            "countText": grouped(self.rows.len()),
            "count": self.rows.len(),
            "active": active_con == "all",
            "objectName": "libConsoleFilter.all",
        })];
        for (idx, (con, cnt)) in console_counts.into_iter().enumerate() {
            console_filters.push(json!({
                "key": con,
                "label": con,
                "chipLabel": format!("{con} ({cnt})"),
                "countText": grouped(cnt),
                "count": cnt,
                "active": active_con == con,
                "objectName": format!("libConsoleFilter.{idx}"),
            }));
        }
        let sort_label = self.sort_by.label().to_ascii_uppercase();
        let ui_labels = json!({
            "checkLabel": "Check Every Dump",
            "dupsLabel": "Find Duplicates",
            "scanLabel": "Scan New Files",
            "sortButtonLabel": format!("Sort: {sort_label}"),
            "readOnlyLabel": "ROM Library Read-Only",
            "systemsRailHeading": format!("SYSTEMS ({system_count})"),
        });
        json!({
            "mode": "library",
            "statusOpen": false,
            "percentSuffix": "%",
            "trail": eclipse_trail(&["Tools", "Library Manager"]),
            "title": "Library Manager",
            "subtitle": subtitle,
            "sortLabel": sort_label,
            "ui": ui_labels,
            "consoleFilters": console_filters,
            "filters": filters,
            "columns": columns,
            "colWidths": col_widths,
            "rows": rows,
            "emptyMessage": "No findings match this filter.",
            "focusedIndex": if vis.is_empty() { -1 } else { focused_idx as i32 },
            "focusedZone": self.focus_zone,
            "focusedFilterIndex": self.focused_filter_idx,
            "focusedToggleIndex": 0,
            "focusedAsideKey": self.focused_row_key.clone().unwrap_or_default(),
            "aside": aside,
            "markBarText": mark_bar_text,
            "toggles": [],
            "footerHelp": help,
            "actionLines": "more Screensaver\nlist Options\napply Menu\nprevFilter PageUp\nnextFilter PageDown\n",
            "counter": counter,
            "asideObjectName": "libraryAside",
            "asideTitleObjectName": "asideHeading",
            "asideSubObjectName": "asidePath",
            "markBarObjectName": "libraryMarkBar",
            "markBarTextObjectName": "libraryMarkSummary",
            "footerObjectName": "libraryFooter",
            "helpObjectName": "libraryHelp",
            "counterObjectName": "libraryCounter",
        })
    }
}
