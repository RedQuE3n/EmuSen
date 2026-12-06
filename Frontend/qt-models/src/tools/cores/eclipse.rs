//! Eclipse Cores board (#10) state, filtering, core queries, and subpage (#72-#74) builders.

mod navigation;
mod projection;

use super::row::{Core, Origin};
use super::{plan, words, Cores, APPROVE, OPEN_FOLDER};
use crate::card::{Pane as CardPane, Row as CardRow};
use crate::firmware::Have;
use crate::library::without_port_mark;
use crate::settings_shown::planet_of;
use crate::tools::Mark;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

pub const ECLIPSE_UPDATE: &str = "eclipse-update";
pub const ECLIPSE_INSTALL: &str = "eclipse-install";
pub const ECLIPSE_REMOVE: &str = "eclipse-remove";
pub const ECLIPSE_PAGE: &str = "eclipse-page";
pub const ECLIPSE_VERIFY: &str = "eclipse-verify";
pub const ECLIPSE_ROLLBACK: &str = "eclipse-rollback";
pub const ECLIPSE_OPEN_FOLDER: &str = "eclipse-open-folder";
pub const ECLIPSE_STEP_OPTION: &str = "eclipse-step-option";
pub const ECLIPSE_RECHECK_FW: &str = "eclipse-recheck-firmware";
pub const ECLIPSE_OPEN_FW_FOLDER: &str = "eclipse-open-fw-folder";

/// Active status filter on the Eclipse Cores workbench.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    Ready,
    Native,
    Updates,
    Approval,
    Firmware,
}

impl Filter {
    pub fn key(self) -> &'static str {
        match self {
            Filter::Ready => "ready",
            Filter::Native => "native",
            Filter::Updates => "updates",
            Filter::Approval => "approval",
            Filter::Firmware => "firmware",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "native" => Filter::Native,
            "updates" => Filter::Updates,
            "firmware" => Filter::Firmware,
            "approval" => Filter::Approval,
            _ => Filter::Ready,
        }
    }
}

/// Interactive state held for Eclipse Cores (`#10`).
#[derive(Clone, Debug)]
pub struct EclipseState {
    pub enabled: bool,
    pub showing_remaining: bool,
    pub filter: Filter,
    pub focus_zone: String,
    pub focused_top_index: usize,
    pub focused_console: Option<String>,
    pub focused_core: Option<String>,
    pub console_counts: HashMap<String, usize>,
}

impl Default for EclipseState {
    fn default() -> Self {
        Self {
            enabled: false,
            showing_remaining: false,
            filter: Filter::Ready,
            focus_zone: "grid".to_owned(),
            focused_top_index: 0,
            focused_console: None,
            focused_core: None,
            console_counts: HashMap::new(),
        }
    }
}

/// Plain core name for Eclipse surfaces, stripping port marks on EmuSen's own cores.
pub fn plain_name(row: &Core) -> String {
    if row.origin == Origin::Project {
        without_port_mark(&row.name).to_owned()
    } else {
        row.name.clone()
    }
}

/// Parses optional `consoleCounts` JSON from either `{"psx": 88}` or `library.settingsFacts("")`.
pub fn parse_console_counts(raw: &str) -> HashMap<String, usize> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else { return HashMap::new() };
    let obj = val.get("systems").and_then(Value::as_object).or_else(|| val.as_object());
    let Some(map) = obj else { return HashMap::new() };
    map.iter().filter_map(|(k, v)| v.as_u64().map(|n| (k.clone(), n as usize))).collect()
}

/// Builds a single-core immediate confirmation question using plan sentences.
pub fn confirm_single(row: &Core, mark_key: &str) -> crate::question::Question {
    let mut named = row.clone();
    named.name = plain_name(row);
    let mark = Mark { key: mark_key.to_owned(), label: mark_key.to_owned() };
    let pairs = [(&named, &mark)];
    crate::tools::plan_question(&plan::title(&pairs), &plan::sentences(&pairs))
}

impl Cores {
    /// Whether `row` is the active default engine on `console`.
    pub(super) fn is_default_on(&self, console: &str, row: &Core) -> bool {
        row.engine.as_deref().is_some_and(|e| !row.awaits_approval() && row.consoles.iter().any(|c| c == console) && self.is_default(console, e))
    }

    fn planet_for(&self, row: &Core) -> i32 {
        match row.origin {
            Origin::Project => planet_of(&plain_name(row), false, true),
            Origin::Libretro => -1,
            Origin::Added => -3,
        }
    }

    fn count_for(&self, console: &str) -> Option<usize> {
        if self.eclipse.console_counts.is_empty() {
            return None;
        }
        if let Some(n) = self.eclipse.console_counts.get(console) {
            return Some(*n);
        }
        let mut total = 0usize;
        let mut found = false;
        for (sys, c) in &self.consoles.console_of {
            if c == console {
                if let Some(n) = self.eclipse.console_counts.get(sys) {
                    total += *n;
                    found = true;
                }
            }
        }
        found.then_some(total)
    }

    fn have_firmware_on(&self, console: &str, row: &Core) -> Option<Result<Have, String>> {
        let system = row.systems.iter().find(|s| self.consoles.console_of.get(*s).map(String::as_str) == Some(console)).or_else(|| row.systems.first())?;
        if let Some(known) = self.have_firmware.borrow().get(system) {
            return Some(known.clone());
        }
        let have = self.backend.firmware(system).map(|files| crate::firmware::have(&files));
        self.have_firmware.borrow_mut().insert(system.clone(), have.clone());
        Some(have)
    }

    fn core_needs_firmware_missing(&self, console: &str, row: &Core) -> bool {
        let declares = !self.firmware_listed(row).is_empty() || row.firmware.is_some();
        if !declares {
            return false;
        }
        matches!(self.have_firmware_on(console, row), Some(Ok(Have::Missing) | Err(_)))
    }

    fn installed_for(&self, console: &str) -> Vec<&Core> {
        let mut list: Vec<&Core> = self.rows.iter().filter(|r| r.installed() && r.consoles.iter().any(|c| c == console)).collect();
        list.sort_by(|a, b| {
            self.is_default_on(console, b)
                .cmp(&self.is_default_on(console, a))
                .then(a.awaits_approval().cmp(&b.awaits_approval()))
                .then((b.origin == Origin::Project).cmp(&(a.origin == Origin::Project)))
                .then(plain_name(a).to_lowercase().cmp(&plain_name(b).to_lowercase()))
        });
        list
    }

    fn available_for(&self, console: &str) -> Vec<&Core> {
        let mut list: Vec<&Core> = self.rows.iter().filter(|r| !r.installed() && r.is_libretro() && r.state == "available" && r.consoles.iter().any(|c| c == console)).collect();
        let rank = |r: &Core| {
            let key = r.engine.as_deref().unwrap_or(&r.name);
            self.engines_of.get(console).and_then(|list| list.iter().position(|x| x == key)).unwrap_or(usize::MAX)
        };
        list.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        list
    }

    fn visible_consoles(&self) -> Vec<String> {
        let ready: Vec<String> = self.order.iter().filter(|c| !self.installed_for(c).is_empty()).cloned().collect();
        if self.eclipse.showing_remaining {
            return self.order.iter().filter(|c| self.installed_for(c).is_empty()).cloned().collect();
        }
        match self.eclipse.filter {
            Filter::Ready => ready,
            Filter::Native => ready.into_iter().filter(|c| self.installed_for(c).iter().any(|r| r.origin == Origin::Project)).collect(),
            Filter::Updates => ready.into_iter().filter(|c| self.installed_for(c).iter().any(|r| r.state == "update")).collect(),
            Filter::Approval => ready.into_iter().filter(|c| self.installed_for(c).iter().any(|r| r.awaits_approval() || r.trust.as_deref() == Some("needs_refresh"))).collect(),
            Filter::Firmware => ready.into_iter().filter(|c| self.installed_for(c).iter().any(|r| self.core_needs_firmware_missing(c, r))).collect(),
        }
    }

    fn aside_keys_for(&self, console: &str) -> Vec<String> {
        let mut keys: Vec<String> = self.installed_for(console).into_iter().map(|r| r.key.clone()).collect();
        keys.extend(self.available_for(console).into_iter().map(|r| r.key.clone()));
        keys
    }

    /// Breadcrumb string (`"Cores · <Console>"`) for Eclipse core subpages `#72`-`#74`.
    pub fn eclipse_breadcrumb(&self, key: &str) -> Option<String> {
        if !self.eclipse.enabled {
            return None;
        }
        let row = self.row(key)?;
        let console = self
            .eclipse
            .focused_console
            .as_deref()
            .filter(|c| row.consoles.iter().any(|rc| rc == *c))
            .or_else(|| row.consoles.first().map(String::as_str));
        Some(console.map_or_else(|| "Cores".to_owned(), |c| format!("Cores · {}", self.consoles.name(c))))
    }

    /// Label and value split for `#73` Details aside when `paneDrawn` renders it natively.
    pub fn eclipse_detail_pane(rows: &[CardRow], at: usize) -> Option<(String, String)> {
        let row = rows.get(at)?;
        if !row.key.starts_with("detail.") {
            return None;
        }
        let value = row.pane.lines.first().map(|l| l.0.clone()).unwrap_or_default();
        Some((row.label.clone(), value))
    }

    /// Aside summary pane shared across `#72` Core Page rows.
    pub(super) fn eclipse_core_pane(&self, row: &Core) -> CardPane {
        let runs = if row.consoles.is_empty() { "games of no console EmuSen knows".to_owned() } else { format!("{} games", row.console_names.join(" and ")) };
        let lead = match row.origin {
            Origin::Libretro => format!("Runs {runs} through EmuSen's libretro host, in a sandbox of its own."),
            Origin::Project => format!("Runs {runs}. Built into EmuSen and updated with it, so there is nothing to install or approve."),
            Origin::Added => format!("Runs {runs}, from a file of your own."),
        };
        let mut fw_note = String::new();
        let listed = self.firmware_listed(row);
        if let Some(first) = listed.first() {
            let opt = if first.get("optional").and_then(Value::as_bool).unwrap_or(false) { " (optional)" } else { "" };
            let desc = first.get("desc").and_then(Value::as_str).unwrap_or("firmware");
            fw_note = format!("Needs {} of your own{opt}, which EmuSen never downloads.", words::article(desc));
        } else if let (Some(need), Some(kind)) = (row.firmware.as_deref(), row.consoles.first().and_then(|c| self.firmware_of.get(c))) {
            fw_note = if need == "required" {
                format!("Needs {} of your own, which EmuSen never downloads.", words::article(kind))
            } else {
                format!("Can use {} of your own, which EmuSen never downloads; it runs without one.", words::article(kind))
            };
        }
        let (status, status_ok) = if row.awaits_approval() {
            ("⚠ Waiting for your approval. Nothing downloaded runs until you approve it.".to_owned(), false)
        } else if row.trust.as_deref() == Some("needs_refresh") {
            ("⚠ EmuSen's copies beside it are older than this build: Verify refreshes them.".to_owned(), false)
        } else if !fw_note.is_empty() {
            let console = self.eclipse.focused_console.as_deref().or_else(|| row.consoles.first().map(String::as_str)).unwrap_or_default();
            match self.have_firmware_on(console, row) {
                Some(Ok(Have::Found)) => ("✓ You have one.".to_owned(), true),
                Some(Ok(Have::Missing)) => ("⚠ None found yet. Firmware says where it goes.".to_owned(), false),
                Some(Err(why)) => (format!("⚠ Could not check firmware: {why}."), false),
                _ => (String::new(), false),
            }
        } else if row.is_libretro() && row.installed() && self.hash_of(row).is_some() {
            ("✓ Approved, held to its hash.".to_owned(), true)
        } else if row.origin == Origin::Project {
            ("✓ Built into EmuSen, up to date.".to_owned(), true)
        } else {
            (String::new(), false)
        };
        if fw_note.is_empty() {
            let mut extra = Vec::new();
            let by = if row.authors.is_empty() { "By authors not said".to_owned() } else { format!("By {}", row.authors.join(", ")) };
            let licence = if row.licence.is_empty() { ", licence not said".to_owned() } else { format!(", under the {}", row.licence) };
            extra.push(format!("{by}{licence}."));
            if row.state == "update" {
                extra.push("A newer build is offered; the build installed now is kept for Roll Back.".to_owned());
            }
            CardPane { lines: vec![(lead, extra.join(" "))], status, status_ok, ..CardPane::default() }
        } else {
            CardPane { lines: vec![(lead, fw_note)], status, status_ok, ..CardPane::default() }
        }
    }

    /// Rows for `#72` Core Page in Eclipse mode with immediate confirmation actions and `Open Folder`.
    pub(super) fn eclipse_page(&self, row: &Core) -> Vec<CardRow> {
        let mut rows = Vec::new();
        let pane = self.eclipse_core_pane(row);
        if row.is_libretro() && row.state == "update" {
            rows.push(CardRow::new(ECLIPSE_UPDATE, "Update…").pane(pane.clone()));
        } else if row.is_libretro() && row.state == "available" {
            rows.push(CardRow::new(ECLIPSE_INSTALL, "Install…").pane(pane.clone()));
        }
        let engine = row.engine.is_some() && !row.consoles.is_empty();
        let installed_libretro = row.is_libretro() && row.installed();
        if engine {
            rows.push(CardRow::new(super::OPTIONS, "Options").opens().pane(pane.clone()));
        }
        if (!self.firmware_listed(row).is_empty() || row.firmware.is_some()) && self.firmware_files(row).map_or(true, |f| !f.is_empty()) {
            rows.push(CardRow::new(super::FIRMWARE, "Firmware").opens().pane(pane.clone()));
        }
        if self.hash_of(row).is_some() && row.awaits_approval() {
            rows.push(CardRow::new(APPROVE, "Approve…").pane(pane.clone()));
        }
        if installed_libretro {
            rows.push(CardRow::new(super::VERIFY, "Verify").pane(pane.clone()));
        }
        if installed_libretro && self.kept_build(row).is_some() {
            rows.push(CardRow::new(super::ROLL_BACK, "Roll Back…").pane(pane.clone()));
        }
        if installed_libretro {
            rows.push(CardRow::new(ECLIPSE_REMOVE, "Remove…").pane(pane.clone()));
        }
        if row.installed() {
            if let Some(dir) = row.library.as_deref().and_then(|l| Path::new(l).parent()).map(|p| p.to_string_lossy().into_owned()).filter(|s| !s.is_empty()) {
                rows.push(CardRow::new(&format!("{OPEN_FOLDER}{dir}"), "Open Folder").pane(pane.clone()));
            }
        }
        rows.push(CardRow::new(super::DETAILS, "Details").opens().pane(pane));
        rows
    }
}
