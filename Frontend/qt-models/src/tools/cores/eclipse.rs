//! Eclipse Cores board (#10) projection, filtering, and immediate subpage (#72-#74) helpers.

use super::row::{Core, Origin};
use super::{plan, words, Cores, APPROVE, DEFAULT, OPEN_FOLDER};
use crate::card::{Pane as CardPane, Row as CardRow};
use crate::firmware::Have;
use crate::library::without_port_mark;
use crate::settings_shown::planet_of;
use crate::tools::{Effect, Mark};
use crate::words::{counted, games};
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};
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

    fn top_filter_keys(&self) -> Vec<&'static str> {
        vec!["ready", "native", "updates", "approval", "firmware"]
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

    /// Handles D-pad navigation (`up`, `down`, `left`, `right`, `accept`) and action shortcuts in the 3-pane Cores workbench.
    pub fn eclipse_navigate(&mut self, dir: &str) -> Effect {
        let top_keys = self.top_filter_keys();
        let top_len = top_keys.len() + 1;
        let visible = self.visible_consoles();
        let grid_idx = self
            .eclipse
            .focused_console
            .as_ref()
            .and_then(|fc| visible.iter().position(|c| c == fc))
            .unwrap_or(0);
        let current_console = visible.get(grid_idx).cloned().unwrap_or_default();
        let aside_keys = if current_console.is_empty() { Vec::new() } else { self.aside_keys_for(&current_console) };
        let aside_idx = self
            .eclipse
            .focused_core
            .as_ref()
            .and_then(|fk| aside_keys.iter().position(|k| k == fk))
            .unwrap_or(0);

        match (self.eclipse.focus_zone.as_str(), dir) {
            ("top", "up") | ("top", "left") => {
                self.eclipse.focused_top_index = self.eclipse.focused_top_index.saturating_sub(1);
            }
            ("top", "down") | ("top", "right") => {
                if self.eclipse.focused_top_index + 1 < top_len {
                    self.eclipse.focused_top_index += 1;
                } else if !visible.is_empty() {
                    self.eclipse.focus_zone = "grid".to_owned();
                    self.eclipse.focused_console = Some(visible[0].clone());
                    self.eclipse.focused_core = None;
                }
            }
            ("top", "accept") => {
                if let Some(&key) = top_keys.get(self.eclipse.focused_top_index) {
                    self.eclipse.showing_remaining = false;
                    self.eclipse.filter = Filter::from_key(key);
                    self.eclipse.focused_console = None;
                    self.eclipse.focused_core = None;
                } else {
                    self.eclipse.showing_remaining = !self.eclipse.showing_remaining;
                    self.eclipse.filter = Filter::Ready;
                    self.eclipse.focused_console = None;
                    self.eclipse.focused_core = None;
                }
            }
            ("grid", "up") => {
                if grid_idx > 0 {
                    self.eclipse.focused_console = Some(visible[grid_idx - 1].clone());
                    self.eclipse.focused_core = None;
                } else {
                    self.eclipse.focus_zone = "top".to_owned();
                    self.eclipse.focused_top_index = top_len.saturating_sub(1);
                }
            }
            ("grid", "down") if grid_idx + 1 < visible.len() => {
                self.eclipse.focused_console = Some(visible[grid_idx + 1].clone());
                self.eclipse.focused_core = None;
            }
            ("grid", "right") | ("grid", "accept") if !aside_keys.is_empty() => {
                self.eclipse.focus_zone = "aside".to_owned();
                self.eclipse.focused_core = Some(aside_keys[0].clone());
            }
            ("aside", "up") if aside_idx > 0 => {
                self.eclipse.focused_core = Some(aside_keys[aside_idx - 1].clone());
            }
            ("aside", "down") if aside_idx + 1 < aside_keys.len() => {
                self.eclipse.focused_core = Some(aside_keys[aside_idx + 1].clone());
            }
            ("aside", "left") => {
                self.eclipse.focus_zone = "grid".to_owned();
            }
            ("aside", "accept") if !aside_keys.is_empty() => {
                let key = aside_keys[aside_idx].clone();
                return self.eclipse_action("primary", Some(&key));
            }
            (_, "prevFilter") | (_, "nextFilter") if !top_keys.is_empty() => {
                let delta = if dir == "prevFilter" { -1 } else { 1 };
                let at = if self.eclipse.showing_remaining {
                    0
                } else {
                    top_keys.iter().position(|k| Filter::from_key(k) == self.eclipse.filter).unwrap_or(0)
                };
                let next = (at as isize + delta).rem_euclid(top_keys.len() as isize) as usize;
                self.eclipse.showing_remaining = false;
                self.eclipse.filter = Filter::from_key(top_keys[next]);
                self.eclipse.focused_top_index = next;
                self.eclipse.focused_console = None;
                self.eclipse.focused_core = None;
                if self.eclipse.focus_zone == "aside" {
                    self.eclipse.focus_zone = "grid".to_owned();
                }
            }
            _ => {}
        }
        Effect::Done
    }

    /// Executes an Eclipse Cores workbench action immediately (confirmations, inline options, firmware, and folder actions).
    pub fn eclipse_action(&mut self, action: &str, key: Option<&str>) -> Effect {
        let visible = self.visible_consoles();
        let console = self
            .eclipse
            .focused_console
            .as_ref()
            .filter(|fc| visible.contains(fc))
            .cloned()
            .or_else(|| visible.first().cloned())
            .unwrap_or_default();
        if action == ECLIPSE_RECHECK_FW {
            self.have_firmware.borrow_mut().clear();
            self.notice = Some("Firmware checked again.".to_owned());
            return Effect::Done;
        }
        if action == ECLIPSE_OPEN_FW_FOLDER {
            if let Some(folder) = self.backend.firmware_folder() {
                return Effect::Host(format!("{OPEN_FOLDER}{folder}"));
            }
            return Effect::Done;
        }
        if action == ECLIPSE_STEP_OPTION {
            let Some(opt_key) = key.filter(|k| !k.is_empty()) else { return Effect::Done };
            let core_key = self.eclipse.focused_core.clone().or_else(|| self.aside_keys_for(&console).into_iter().next());
            let Some(row) = core_key.as_deref().and_then(|k| self.row(k)).cloned() else { return Effect::Done };
            let Some(engine) = row.engine.clone() else { return Effect::Done };
            let target_console = if !console.is_empty() { console } else { row.consoles.first().cloned().unwrap_or_default() };
            let schema = self.backend.schema(&target_console, &engine);
            if let Some(found) = schema.iter().find(|s| s.key == opt_key) {
                let now = self.backend.setting(&target_console, opt_key).or_else(|| found.default.clone()).unwrap_or_default();
                if let Some(next) = super::options::stepped(found, &now, 1) {
                    if let Err(e) = self.backend.set_setting(&target_console, opt_key, &next) {
                        self.notice = Some(format!("{} could not be changed: {e}", found.label));
                    }
                }
            }
            return Effect::Done;
        }
        let target_key = key
            .filter(|k| !k.is_empty())
            .map(str::to_owned)
            .or_else(|| self.eclipse.focused_core.clone().or_else(|| self.aside_keys_for(&console).into_iter().next()));
        let row = target_key.as_deref().and_then(|k| self.row(k)).cloned();
        if self.job.is_some()
            && matches!(
                action,
                "primary" | ECLIPSE_UPDATE | ECLIPSE_INSTALL | ECLIPSE_REMOVE | ECLIPSE_PAGE | ECLIPSE_VERIFY | ECLIPSE_ROLLBACK | APPROVE | super::UPDATE_ALL
            )
        {
            return Effect::Done;
        }
        match (action, row) {
            ("primary", Some(r)) => {
                if r.awaits_approval() && self.hash_of(&r).is_some() {
                    self.eclipse_action(APPROVE, Some(&r.key))
                } else if r.is_libretro() && r.state == "update" {
                    self.eclipse_action(ECLIPSE_UPDATE, Some(&r.key))
                } else if r.is_libretro() && r.state == "available" {
                    self.eclipse_action(ECLIPSE_INSTALL, Some(&r.key))
                } else if r.engine.is_some() && !r.awaits_approval() && !self.is_default_on(&console, &r) {
                    self.make_default(&r.key, &format!("console:{console}"));
                    Effect::Done
                } else {
                    Effect::Page(plain_name(&r), self.eclipse_page(&r))
                }
            }
            (ECLIPSE_UPDATE, Some(r)) if r.is_libretro() && r.state == "update" => Effect::Ask(confirm_single(&r, plan::UPDATE), format!("{ECLIPSE_UPDATE}:{}", r.key)),
            (ECLIPSE_INSTALL, Some(r)) if r.is_libretro() && r.state == "available" => Effect::Ask(confirm_single(&r, plan::INSTALL), format!("{ECLIPSE_INSTALL}:{}", r.key)),
            (ECLIPSE_REMOVE, Some(r)) if r.is_libretro() => Effect::Ask(confirm_single(&r, plan::REMOVE), format!("{ECLIPSE_REMOVE}:{}", r.key)),
            (ECLIPSE_PAGE, Some(r)) => Effect::Page(plain_name(&r), self.eclipse_page(&r)),
            (ECLIPSE_VERIFY, _) => {
                self.verify();
                Effect::Done
            }
            (ECLIPSE_ROLLBACK, Some(r)) => match self.kept_build(&r) {
                Some(build) => Effect::Ask(super::roll_back_question(&r, &build), format!("{}:{}", super::ROLL_BACK, r.key)),
                None => Effect::Done,
            },
            (ECLIPSE_OPEN_FOLDER, Some(r)) => {
                if let Some(dir) = r.library.as_deref().and_then(|l| Path::new(l).parent()).map(|p| p.to_string_lossy().into_owned()).filter(|s| !s.is_empty()) {
                    return Effect::Host(format!("{OPEN_FOLDER}{dir}"));
                }
                Effect::Done
            }
            ("eclipseCoreOptions", Some(r)) => {
                let target_console = if !console.is_empty() { console } else { r.consoles.first().cloned().unwrap_or_default() };
                let engine = r.engine.clone().unwrap_or_else(|| r.name.clone());
                Effect::Host(format!("{}{target_console}:{engine}", super::CORE_OPTIONS_PREFIX))
            }
            (DEFAULT, Some(r)) if r.engine.is_some() && !r.awaits_approval() && !self.is_default_on(&console, &r) => {
                self.make_default(&r.key, &format!("console:{console}"));
                Effect::Done
            }
            (APPROVE, Some(r)) => match self.hash_of(&r) {
                Some(sha) => Effect::Ask(super::approval::question(&self.asking(&r, sha)), format!("{APPROVE}:{}", r.key)),
                None => {
                    self.notice = Some(format!("{} cannot be approved yet: its SHA-256 is known once it is downloaded.", plain_name(&r)));
                    Effect::Done
                }
            },
            (super::UPDATE_ALL, _) => self.update_all_question().map_or(Effect::Done, |q| Effect::Ask(q, super::UPDATE_ALL.to_owned())),
            _ => Effect::Done,
        }
    }

    fn status_pill(&self) -> Value {
        if let Some((_, words)) = &self.progress {
            return json!({ "visible": true, "text": words, "error": false });
        }
        if let Some(why) = &self.catalogue_failure {
            return json!({ "visible": true, "text": words::refusal(why), "error": true });
        }
        if let Some(notice) = &self.notice {
            let err = notice.contains("could not") || notice.contains("refused") || notice.contains("did not");
            if err {
                return json!({ "visible": true, "text": notice, "error": true });
            }
        }
        json!({ "visible": false, "text": "", "error": false })
    }

    fn eclipse_core_inspector(&self, console: &str, row: Option<&Core>) -> Value {
        let cname = self.consoles.name(console);
        let fw_folder = self.backend.firmware_folder().unwrap_or_default();
        let system_id = self
            .consoles
            .console_of
            .iter()
            .find(|(_, c)| c.as_str() == console)
            .map(|(s, _)| s.clone())
            .unwrap_or_default();
        let fw_files = if !system_id.is_empty() {
            self.backend.firmware(&system_id).unwrap_or_default()
        } else if let Some(r) = row {
            self.firmware_files(r).unwrap_or_default()
        } else {
            Vec::new()
        };
        let firmware_json: Vec<Value> = fw_files
            .iter()
            .map(|f| {
                let status_label = match f.status.as_str() {
                    "present" | "found" => "Present",
                    "open" | "open_replacement" => "Open replacement",
                    "missing" if f.required => "Missing required",
                    "missing" => "Optional",
                    other if !other.is_empty() => other,
                    _ if f.required => "Missing required",
                    _ => "Optional",
                };
                let ok = matches!(f.status.as_str(), "present" | "found" | "open" | "open_replacement");
                let missing = !ok && f.required;
                json!({
                    "file": f.file,
                    "label": f.label,
                    "required": f.required,
                    "status": status_label,
                    "ok": ok,
                    "missing": missing,
                    "note": f.need,
                })
            })
            .collect();

        let Some(r) = row else {
            return json!({
                "hasCore": false,
                "name": "",
                "key": "",
                "trustBadge": "",
                "trustOk": false,
                "licenceAuthors": "",
                "buildCrc": "",
                "sha256": "",
                "sandboxPerms": "",
                "canVerify": false,
                "hasRollback": false,
                "rollbackBuild": "",
                "canRemove": false,
                "binaryFolder": "",
                "options": [],
                "firmware": firmware_json,
                "firmwareFolder": fw_folder,
                "firmwareEmptyNote": format!("No BIOS files required for {cname}."),
            });
        };

        let info = self.info_of(r);
        let by = if r.authors.is_empty() { "Authors not listed".to_owned() } else { r.authors.join(", ") };
        let licence_authors = if r.licence.is_empty() { by } else { format!("{} · {by}", r.licence) };
        let build = r.build.clone().or_else(|| (!r.version.is_empty()).then(|| r.version.clone())).unwrap_or_else(|| "Built-in".to_owned());
        let crc = info.and_then(|i| i.get("index_crc32").and_then(Value::as_str)).filter(|c| !c.is_empty());
        let build_crc = match crc {
            Some(c) => format!("{build} · CRC32 {c}"),
            None => build,
        };
        let sha_raw = self.hash_of(r).unwrap_or_default();
        let sha_display = if sha_raw.is_empty() {
            "Computed after download".to_owned()
        } else if sha_raw.len() > 24 {
            format!("{}…{}", &sha_raw[..12], &sha_raw[sha_raw.len() - 12..])
        } else {
            sha_raw
        };
        let trust_badge = if r.origin == Origin::Project {
            "Built-in · Verified"
        } else if !r.installed() {
            "Available"
        } else if r.awaits_approval() {
            "Awaiting Approval"
        } else {
            "Approved · Verified"
        };
        let trust_ok = r.origin == Origin::Project || (r.installed() && !r.awaits_approval());
        let sandbox = if r.is_libretro() {
            "Runs inside EmuSen's isolated libretro broker sandbox."
        } else {
            ""
        };
        let rollback = self.kept_build(r).unwrap_or_default();
        let bin_folder = r
            .library
            .as_deref()
            .and_then(|l| Path::new(l).parent())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        let options_json: Vec<Value> = if let Some(engine) = r.engine.as_deref() {
            let schema = self.backend.schema(console, engine);
            schema
                .iter()
                .filter(|s| {
                    s.shown_with.as_ref().is_none_or(|w| {
                        let def = schema.iter().find(|o| o.key == w.key).and_then(|o| o.default.clone());
                        self.backend.setting(console, &w.key).or(def).unwrap_or_default() == w.value
                    })
                })
                .map(|s| {
                    let now = self.backend.setting(console, &s.key).or_else(|| s.default.clone()).unwrap_or_default();
                    let display = super::options::shown(s, &now);
                    let is_switch = s.kind == "switch";
                    let is_on = matches!(now.to_ascii_lowercase().as_str(), "true" | "1" | "on" | "yes" | "enabled");
                    let value_pill = if is_switch {
                        if is_on { "On".to_owned() } else { "Off".to_owned() }
                    } else {
                        format!("{display} \u{25C0}\u{25B6}")
                    };
                    json!({
                        "key": s.key,
                        "label": s.label,
                        "kind": s.kind,
                        "isSwitch": is_switch,
                        "isOn": is_on,
                        "value": display,
                        "valuePill": value_pill,
                        "locked": s.locked,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        let core_name = plain_name(r);
        json!({
            "hasCore": true,
            "key": r.key,
            "name": core_name,
            "trustBadge": trust_badge,
            "trustOk": trust_ok,
            "licenceAuthors": licence_authors,
            "licenceLine": format!("Licence: {licence_authors}"),
            "buildCrc": build_crc,
            "buildLine": format!("Build: {build_crc}"),
            "sha256": sha_display,
            "shaLine": format!("SHA-256: {sha_display}"),
            "optionsHeading": format!("CORE OPTIONS ({core_name})"),
            "optionsEmptyNote": "Zero custom overrides needed; uses hardware-exact defaults.",
            "sandboxPerms": sandbox,
            "canVerify": r.is_libretro() && r.installed(),
            "hasRollback": r.is_libretro() && r.installed() && !rollback.is_empty(),
            "rollbackBuild": rollback,
            "canRemove": r.is_libretro() && r.installed(),
            "binaryFolder": bin_folder,
            "options": options_json,
            "firmware": firmware_json,
            "firmwareFolder": fw_folder,
            "firmwareEmptyNote": format!("No BIOS files required for {cname}."),
        })
    }

    /// Serialized Eclipse Cores workbench view JSON consumed declaratively by `CoresEclipse.qml`.
    pub fn eclipse_projection(&self) -> Value {
        let current_year = words::current_year();
        let ready_consoles: Vec<&String> = self.order.iter().filter(|c| !self.installed_for(c).is_empty()).collect();
        let remaining_consoles: Vec<&String> = self.order.iter().filter(|c| self.installed_for(c).is_empty()).collect();
        let ready_count = ready_consoles.len();
        let native_count = ready_consoles.iter().filter(|c| self.installed_for(c).iter().any(|r| r.origin == Origin::Project)).count();
        let remaining_count = remaining_consoles.len();
        let updates_count = self.rows.iter().filter(|r| r.state == "update").count();
        let approve_count = self.rows.iter().filter(|r| r.awaits_approval()).count();
        let firmware_count = ready_consoles.iter().filter(|c| self.installed_for(c).iter().any(|r| self.core_needs_firmware_missing(c, r))).count();

        let filters = vec![
            json!({
                "key": "ready",
                "label": format!("All Systems ({ready_count})"),
                "count": ready_count,
                "attention": false,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Ready
            }),
            json!({
                "key": "native",
                "label": format!("EmuSen Native ({native_count})"),
                "count": native_count,
                "attention": false,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Native
            }),
            json!({
                "key": "updates",
                "label": if updates_count > 0 { format!("Updates Ready ({updates_count})") } else { "Updates Ready".to_owned() },
                "count": updates_count,
                "attention": updates_count > 0,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Updates
            }),
            json!({
                "key": "approval",
                "label": if approve_count > 0 { format!("Awaiting Approval ({approve_count})") } else { "Awaiting Approval".to_owned() },
                "count": approve_count,
                "attention": approve_count > 0,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Approval
            }),
            json!({
                "key": "firmware",
                "label": if firmware_count > 0 { format!("BIOS Attention ({firmware_count})") } else { "BIOS Attention".to_owned() },
                "count": firmware_count,
                "attention": firmware_count > 0,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Firmware
            }),
        ];

        let visible_consoles = self.visible_consoles();

        let cards: Vec<Value> = visible_consoles
            .iter()
            .map(|c| {
                let installed = self.installed_for(c);
                let available = self.available_for(c);
                let count_words = self.count_for(c).map(games);
                let maker = self.maker_of.get(c).map(String::as_str).unwrap_or_default();
                let maker_line = match (maker.is_empty(), count_words) {
                    (false, Some(g)) => format!("{maker} · {g}"),
                    (false, None) => maker.to_owned(),
                    (true, Some(g)) => g,
                    (true, None) => String::new(),
                };
                if let Some(primary) = installed.first().copied() {
                    let has_approve = installed.iter().any(|r| r.awaits_approval() || r.trust.as_deref() == Some("needs_refresh"));
                    let has_update = installed.iter().any(|r| r.state == "update");
                    let has_fw = installed.iter().any(|r| self.core_needs_firmware_missing(c, r));
                    let (flag, flag_rose) = if has_approve {
                        ("To approve", true)
                    } else if has_update {
                        ("Newer build", true)
                    } else if has_fw {
                        ("Firmware", false)
                    } else {
                        ("", false)
                    };
                    let core_sub = match primary.origin {
                        Origin::Project => "EmuSen's own core",
                        Origin::Libretro => "Hosted core",
                        Origin::Added => "Added by you",
                    };
                    let others = &installed[1..];
                    let other_checkerboard = others.iter().any(|o| o.is_libretro());
                    let other_line = match others {
                        [] => "The only core installed".to_owned(),
                        [o] if o.awaits_approval() => format!("and {}, awaiting your approval", plain_name(o)),
                        [o] if o.state == "update" => format!("and {}, which has a newer build", plain_name(o)),
                        [o] if self.core_needs_firmware_missing(c, o) => {
                            if o.is_libretro() { "and 1 hosted core that needs your firmware".to_owned() } else { format!("and {} that needs your firmware", plain_name(o)) }
                        }
                        [o] => if o.is_libretro() { "and 1 hosted core, not in use".to_owned() } else { format!("and {}, not in use", plain_name(o)) },
                        many => {
                            if many.iter().any(|o| o.state == "update") {
                                format!("and {} other cores, with a newer build", many.len())
                            } else {
                                format!("and {} other cores, not in use", many.len())
                            }
                        }
                    };
                    let cname = self.consoles.name(c);
                    let primary_name = plain_name(primary);
                    json!({
                        "console": c,
                        "name": cname,
                        "railTitle": if primary_name.is_empty() { cname.clone() } else { format!("{cname} \u{00B7} {primary_name}") },
                        "makerLine": maker_line,
                        "flag": flag,
                        "flagRose": flag_rose,
                        "planet": self.planet_for(primary),
                        "coreName": primary_name,
                        "coreSubtitle": core_sub,
                        "otherCheckerboard": other_checkerboard,
                        "otherLine": other_line,
                    })
                } else {
                    let cname = self.consoles.name(c);
                    let names: Vec<String> = available.iter().take(2).map(|r| r.name.clone()).collect();
                    let sub = if available.is_empty() {
                        "No hosted cores listed".to_owned()
                    } else {
                        counted(available.len(), "hosted core to get", "hosted cores to get")
                    };
                    json!({
                        "console": c,
                        "name": cname,
                        "railTitle": format!("{cname} \u{00B7} No core installed"),
                        "makerLine": maker_line,
                        "flag": "",
                        "flagRose": false,
                        "planet": -2,
                        "coreName": "No core installed",
                        "coreSubtitle": sub,
                        "otherCheckerboard": !available.is_empty(),
                        "otherLine": names.join(", "),
                    })
                }
            })
            .collect();

        let focused_console = self
            .eclipse
            .focused_console
            .as_ref()
            .filter(|fc| visible_consoles.iter().any(|c| c == *fc))
            .cloned()
            .or_else(|| visible_consoles.first().cloned());
        let focused_console_index = focused_console
            .as_deref()
            .and_then(|fc| visible_consoles.iter().position(|c| c == fc))
            .map_or(-1, |i| i as i32);

        let (aside, aside_keys, focused_item_meta) = if let Some(ref c) = focused_console {
            let installed = self.installed_for(c);
            let available = self.available_for(c);
            let maker = self.maker_of.get(c).map(String::as_str).unwrap_or_default();
            let count_words = self.count_for(c).map(games);
            let eyebrow = match (maker.is_empty(), count_words) {
                (false, Some(g)) => format!("{maker} · {g}"),
                (false, None) => maker.to_owned(),
                (true, Some(g)) => g,
                (true, None) => String::new(),
            };
            let installed_json: Vec<Value> = installed
                .iter()
                .enumerate()
                .map(|(idx, r)| {
                    let is_def = self.is_default_on(c, r);
                    let approves = r.awaits_approval();
                    let has_update = r.state == "update";
                    let running_words = self.running_on(r).map(|_| self.progress.as_ref().map(|p| p.1.clone()).unwrap_or_else(|| "Working…".to_owned()));
                    let sub = if let Some(w) = running_words {
                        w
                    } else if approves {
                        match r.origin {
                            Origin::Added => "Added by you · awaiting your approval".to_owned(),
                            _ => "Hosted core · awaiting your approval".to_owned(),
                        }
                    } else if r.trust.as_deref() == Some("needs_refresh") {
                        "Hosted core · needs refresh".to_owned()
                    } else {
                        match r.origin {
                            Origin::Project => "EmuSen's own core · up to date".to_owned(),
                            Origin::Libretro => "Hosted core from libretro".to_owned(),
                            Origin::Added => "Added by you".to_owned(),
                        }
                    };
                    let (badge, badge_rose) = if is_def {
                        ("Plays this console", false)
                    } else if approves {
                        ("To approve", true)
                    } else {
                        ("", false)
                    };
                    let you_have = r.build.as_deref().and_then(|b| words::short_month_day_in(b, current_year)).or_else(|| r.build.clone()).unwrap_or_default();
                    let newer = r.offered.as_deref().and_then(|o| words::short_month_day_in(o, current_year)).or_else(|| r.offered.clone()).unwrap_or_default();
                    let newer_size = r.size.filter(|&n| n > 0).map(|n| format!(" · {}", words::size(n))).unwrap_or_default();
                    let can_default = r.engine.is_some() && !approves && !is_def && !r.consoles.is_empty();
                    let can_remove = r.is_libretro();
                    let can_approve = approves && self.hash_of(r).is_some();
                    json!({
                        "key": r.key,
                        "name": plain_name(r),
                        "nameObjectName": format!("asideCoreName.{idx}"),
                        "subObjectName": format!("asideCoreKind.{idx}"),
                        "sizeObjectName": "",
                        "planet": self.planet_for(r),
                        "subtitle": sub,
                        "badge": badge,
                        "badgeRose": badge_rose,
                        "hasUpdate": has_update,
                        "youHaveDate": you_have,
                        "newerDate": newer,
                        "newerSize": newer_size,
                        "canApprove": can_approve,
                        "canUpdate": has_update && r.is_libretro(),
                        "canDefault": can_default,
                        "canRemove": can_remove,
                    })
                })
                .collect();
            let available_json: Vec<Value> = available
                .iter()
                .enumerate()
                .map(|(idx, r)| {
                    let desc = r.description.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| "Hosted core from libretro".to_owned());
                    let size = r.size.filter(|&n| n > 0).map(words::size).unwrap_or_default();
                    json!({
                        "key": r.key,
                        "name": r.name,
                        "nameObjectName": format!("asideAvailName.{idx}"),
                        "subObjectName": format!("asideAvailDesc.{idx}"),
                        "sizeObjectName": format!("asideAvailSize.{idx}"),
                        "description": desc,
                        "size": size,
                    })
                })
                .collect();
            let mut keys: Vec<String> = installed.iter().map(|r| r.key.clone()).collect();
            keys.extend(available.iter().map(|r| r.key.clone()));
            let cname = self.consoles.name(c);
            let selected_idx = self
                .eclipse
                .focused_core
                .as_deref()
                .and_then(|fk| keys.iter().position(|k| k == fk))
                .unwrap_or(0);
            let summary = if keys.is_empty() {
                cname.clone()
            } else {
                format!("{cname} · {} of {}", selected_idx + 1, keys.len())
            };
            let inst_heading = format!("On this machine · {}", installed.len());
            let avail_heading = if available.is_empty() {
                String::new()
            } else {
                format!("More from libretro · {} available", available.len())
            };
            let note = if available.is_empty() && !installed.iter().any(|r| r.is_libretro()) {
                String::new()
            } else {
                "Hosted cores run in an isolated broker process and ask for your approval before their first game.".to_owned()
            };
            let selected_row = if selected_idx < installed.len() {
                Some(installed[selected_idx])
            } else if selected_idx < keys.len() {
                Some(available[selected_idx - installed.len()])
            } else {
                None
            };
            let default_core = installed.first().map(|r| plain_name(r)).unwrap_or_else(|| "None".to_owned());
            let console_planet = installed.first().map(|r| self.planet_for(r)).unwrap_or(-2);
            let inspector = self.eclipse_core_inspector(c, selected_row);
            let meta = if selected_idx < installed.len() {
                let r = installed[selected_idx];
                Some((
                    false,
                    r.awaits_approval() && self.hash_of(r).is_some(),
                    r.state == "update" && r.is_libretro(),
                    r.engine.is_some() && !r.awaits_approval() && !self.is_default_on(c, r) && !r.consoles.is_empty(),
                    r.is_libretro(),
                ))
            } else if selected_idx < keys.len() {
                Some((true, false, false, false, false))
            } else {
                None
            };
            let heading_cores = format!("{cname} Cores");
            let active_default_line = if eyebrow.is_empty() {
                format!("Active Default: {default_core}")
            } else {
                format!("Active Default: {default_core} \u{00B7} {eyebrow}")
            };
            (
                json!({
                    "console": c,
                    "eyebrow": eyebrow,
                    "heading": cname,
                    "headingCores": heading_cores,
                    "activeDefaultLine": active_default_line,
                    "defaultCore": default_core,
                    "consolePlanet": console_planet,
                    "installedHeading": inst_heading,
                    "installed": installed_json,
                    "availableHeading": avail_heading,
                    "available": available_json,
                    "note": note,
                    "footerSummary": summary,
                    "inspector": inspector,
                }),
                keys,
                meta,
            )
        } else {
            (
                json!({
                    "console": "",
                    "eyebrow": "",
                    "heading": if self.eclipse.showing_remaining { "No remaining consoles" } else { "No consoles match" },
                    "defaultCore": "",
                    "consolePlanet": -2,
                    "installed": [],
                    "availableHeading": "",
                    "available": [],
                    "note": "",
                    "footerSummary": "",
                    "inspector": self.eclipse_core_inspector("", None),
                }),
                Vec::new(),
                None,
            )
        };

        let focused_aside_index = if self.eclipse.focus_zone == "aside" && !aside_keys.is_empty() {
            self.eclipse.focused_core.as_deref().and_then(|fk| aside_keys.iter().position(|k| k == fk)).unwrap_or(0) as i32
        } else {
            -1
        };
        let focused_aside_key = if focused_aside_index >= 0 {
            aside_keys.get(focused_aside_index as usize).cloned().unwrap_or_default()
        } else {
            aside_keys.first().cloned().unwrap_or_default()
        };

        let mut footer_help: Vec<Value> = Vec::new();
        let push_help = |list: &mut Vec<Value>, btn: UiButton, pair: Option<UiButton>, label: &str| {
            list.push(json!({ "button": btn.index() as i32, "label": label, "pair": pair.map_or(-1, |p| p.index() as i32) }));
        };
        match (self.eclipse.focus_zone.as_str(), focused_item_meta) {
            ("aside", Some((is_avail, can_approve, can_update, can_default, can_remove))) => {
                if is_avail {
                    push_help(&mut footer_help, UiButton::Accept, None, "Install…");
                } else if can_approve {
                    push_help(&mut footer_help, UiButton::Accept, None, "Approve…");
                } else if can_update {
                    push_help(&mut footer_help, UiButton::Accept, None, "Update…");
                } else {
                    push_help(&mut footer_help, UiButton::Accept, None, "Core page");
                }
                if can_default {
                    push_help(&mut footer_help, UiButton::Screensaver, None, "Use for console");
                }
                if can_remove {
                    push_help(&mut footer_help, UiButton::Search, None, "Remove…");
                }
            }
            ("top", _) => {
                push_help(&mut footer_help, UiButton::Accept, None, "Select");
                push_help(&mut footer_help, UiButton::Options, None, if self.eclipse.showing_remaining { "Ready consoles" } else { "More consoles" });
            }
            _ => {
                push_help(&mut footer_help, UiButton::Accept, None, "Open console");
                push_help(&mut footer_help, UiButton::Options, None, if self.eclipse.showing_remaining { "Ready consoles" } else { "More consoles" });
            }
        }
        if filters.len() > 1 {
            push_help(&mut footer_help, UiButton::PageUp, Some(UiButton::PageDown), "Filter");
        }
        if updates_count > 0 {
            push_help(&mut footer_help, UiButton::Menu, None, &format!("Update all · {updates_count}"));
        }
        push_help(&mut footer_help, UiButton::Back, None, "Back");

        let view_label = if self.eclipse.showing_remaining {
            format!("Show {}", counted(ready_count, "ready console", "ready consoles"))
        } else {
            format!("Get cores for {} more {}", crate::words::grouped(remaining_count), if remaining_count == 1 { "console" } else { "consoles" })
        };

        let focus_zone_code = match self.eclipse.focus_zone.as_str() {
            "top" => 0,
            "grid" => 1,
            _ => 2,
        };
        let labels = json!({
            "tools": "Tools",
            "slash": "/",
            "cores": "Cores",
            "statusFiltersHeading": "STATUS FILTERS",
            "updateReadyTag": "Update Ready",
            "approveBtn": "Approve\u{2026}",
            "makeDefaultBtn": "Make Default",
            "updateBtn": "Update",
            "installBtn": "Install",
            "detailsHeading": "CORE DETAILS & OPTIONS",
            "verifyHashBtn": "Verify Hash",
            "rollbackBtn": "Roll Back\u{2026}",
            "openFolderBtn": "Open Folder",
            "coreOptionsBtn": "All Options \u{203a}",
            "firmwareHeading": "FIRMWARE / BIOS",
            "checkAgainBtn": "Check Again",
            "installedHeading": "On this machine",
            "emptyInstalled": "No core installed for this console yet.",
            "youHavePrefix": "Installed ",
            "newerPrefix": "Newer ",
            "updatePill": "Update…",
            "defaultPill": "Use for console",
            "removePill": "Remove…",
            "pagePill": "Core page ›",
        });
        json!({
            "readyCount": ready_count,
            "remainingCount": remaining_count,
            "showingRemaining": self.eclipse.showing_remaining,
            "viewLabel": view_label,
            "filters": filters,
            "cards": cards,
            "focusZone": self.eclipse.focus_zone,
            "focusZoneCode": focus_zone_code,
            "focusedTopIndex": self.eclipse.focused_top_index.min(filters.len()),
            "focusedConsole": focused_console.unwrap_or_default(),
            "focusedConsoleIndex": focused_console_index,
            "focusedAsideIndex": focused_aside_index,
            "focusedAsideKey": focused_aside_key,
            "asideKeys": aside_keys,
            "aside": aside,
            "updateAllCount": updates_count,
            "updateAllLabel": format!("Update All ({updates_count})"),
            "consolesHeading": format!("CONSOLES ({})", cards.len()),
            "footerHelp": footer_help,
            "statusPill": self.status_pill(),
            "actionLines": "toggleView Options\nupdateAll Menu\nuseDefault Screensaver\nremoveCore Search\ncorePage Random\nprevFilter PageUp\nnextFilter PageDown\n",
            "labels": labels,
        })
    }

    pub fn eclipse_action_key(&mut self, key: &str) -> Effect {
        match key {
            "toggleView" => {
                self.eclipse_toggle_view();
                Effect::Done
            }
            "updateAll" => self.eclipse_action(super::UPDATE_ALL, None),
            "useDefault" => self.eclipse_action(DEFAULT, None),
            "removeCore" => self.eclipse_action(ECLIPSE_REMOVE, None),
            "corePage" => self.eclipse_action(ECLIPSE_PAGE, None),
            "prevFilter" => self.eclipse_navigate("prevFilter"),
            "nextFilter" => self.eclipse_navigate("nextFilter"),
            _ => Effect::Done,
        }
    }

    pub fn eclipse_nav_code(&mut self, code: i32) -> Effect {
        match code {
            0 => self.eclipse_navigate("up"),
            1 => self.eclipse_navigate("down"),
            2 => self.eclipse_navigate("left"),
            3 => self.eclipse_navigate("right"),
            4 => self.eclipse_navigate("accept"),
            _ => Effect::Done,
        }
    }

    pub fn eclipse_act_code(&mut self, code: i32, key: Option<&str>) -> Effect {
        match code {
            0 => self.eclipse_action(ECLIPSE_PAGE, key),
            1 => self.eclipse_action(ECLIPSE_UPDATE, key),
            2 => self.eclipse_action(DEFAULT, key),
            3 => self.eclipse_action(ECLIPSE_REMOVE, key),
            4 => self.eclipse_action(ECLIPSE_INSTALL, key),
            5 => self.eclipse_action(ECLIPSE_VERIFY, key),
            6 => self.eclipse_action(ECLIPSE_ROLLBACK, key),
            7 => self.eclipse_action(ECLIPSE_OPEN_FOLDER, key),
            8 => self.eclipse_action(ECLIPSE_STEP_OPTION, key),
            9 => self.eclipse_action(ECLIPSE_RECHECK_FW, key),
            10 => self.eclipse_action(ECLIPSE_OPEN_FW_FOLDER, key),
            11 => self.eclipse_action(APPROVE, key),
            12 => self.eclipse_action(super::UPDATE_ALL, None),
            13 => self.eclipse_action("eclipseCoreOptions", key),
            _ => Effect::Done,
        }
    }

    pub fn eclipse_zone_code(&mut self, code: i32) {
        self.eclipse.focus_zone = match code {
            0 => "top",
            1 => "grid",
            _ => "aside",
        }
        .to_owned();
    }

    pub(super) fn eclipse_toggle_view(&mut self) {
        self.eclipse.showing_remaining = !self.eclipse.showing_remaining;
        self.eclipse.filter = Filter::Ready;
        self.eclipse.focus_zone = "grid".to_owned();
        self.eclipse.focused_console = None;
        self.eclipse.focused_core = None;
    }
}
