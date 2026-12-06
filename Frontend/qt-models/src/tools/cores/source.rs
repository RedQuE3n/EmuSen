//! `tools::Source` implementation for `Cores`, wiring table columns, filters, actions, plans, and Eclipse hooks.

use super::row::{Core, Origin};
use super::{
    approval, eclipse, options, plan, roll_back_question, words, Cores, APPROVE, CHECK, CORE_OPTIONS_PREFIX, DEFAULT, DETAILS, FIRMWARE, FOLDER, MARK, OPEN_FOLDER, OPTION, OPTIONS, REMOVE_ASK,
    ROLL_BACK, UNMARK, UPDATE_ALL, VERIFY,
};
use crate::card::Row as CardRow;
use crate::tools::{Action, Bar, Column, Effect, Item, Mark, Pane, Source, Tone, Words};
use serde_json::Value;
use std::collections::HashMap;

impl Source for Cores {
    fn title(&self) -> &str {
        "Cores"
    }

    fn section_word(&self) -> &str {
        "Console"
    }

    /// Core, Console, and Status columns (EmuSen_Interface.md §15.2); Console gives way on narrow widths.
    fn columns(&self) -> Vec<Column> {
        vec![
            Column { title: "Core", fill: 1.0, least: 190.0, trailing: false, gives_way: false },
            Column { title: "Console", fill: 0.0, least: 0.0, trailing: false, gives_way: true },
            Column { title: "Status", fill: 0.0, least: 0.0, trailing: true, gives_way: false },
        ]
    }

    fn items(&self) -> Vec<Item> {
        self.rows
            .iter()
            .map(|r| {
                let status = self.status_of(r);
                Item {
                    key: r.key.clone(),
                    sections: r.consoles.iter().map(|c| format!("console:{c}")).collect(),
                    filters: ["installed", "available", "updates", "approval", "unsupported"].iter().filter(|f| Self::belongs(r, f)).map(|f| (*f).to_owned()).collect(),
                    search: [Some(r.name.clone()), r.listed_as.clone(), r.stem.clone(), r.engine.clone(), Some(r.consoles.join(" ")), Some(r.licence.clone())]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" "),
                    sorts: vec![r.name.clone(), status.words.clone()],
                    cells: vec![Words::text(r.name.clone()), Words::giving_way(words::consoles(r), words::first_console(r)), status],
                }
            })
            .collect()
    }

    fn sections(&self) -> Vec<(String, String)> {
        let mut consoles: Vec<&String> = Vec::new();
        for c in self.rows.iter().flat_map(|r| &r.consoles) {
            if !consoles.contains(&c) {
                consoles.push(c);
            }
        }
        consoles.sort_by(|a, b| self.rank(a).cmp(&self.rank(b)).then(a.to_lowercase().cmp(&b.to_lowercase())));
        let mut sections = vec![("all".to_owned(), "All".to_owned())];
        sections.extend(consoles.into_iter().map(|c| (format!("console:{c}"), self.consoles.name(c))));
        sections
    }

    fn filters(&self) -> Vec<(String, String)> {
        [("all", "All"), ("installed", "Installed"), ("available", "Available"), ("updates", "Updates"), ("approval", "To approve"), ("unsupported", "Not supported")]
            .iter()
            .map(|(k, l)| ((*k).to_owned(), (*l).to_owned()))
            .collect()
    }

    fn sorts(&self) -> Vec<(String, String)> {
        [("console", "Console"), ("name", "Name"), ("status", "Status")].iter().map(|(k, l)| ((*k).to_owned(), (*l).to_owned())).collect()
    }

    /// The counts that need the player first, then the catalogue's date (EmuSen_Interface.md §15.2).
    fn facts(&self) -> Vec<Words> {
        let installed = self.rows.iter().filter(|r| r.installed()).count();
        let approve = self.rows.iter().filter(|r| r.awaits_approval()).count();
        let updates = self.rows.iter().filter(|r| r.state == "update").count();
        let mut facts = vec![Words::new(format!("{} cores", self.rows.len()), Tone::Muted), Words::new(format!("{installed} installed"), Tone::Muted)];
        if approve > 0 {
            facts.push(Words::new(format!("⚠ {approve} to approve"), Tone::Attention));
        }
        if updates > 0 {
            facts.push(Words::new(format!("↑ {updates} {}", if updates == 1 { "update" } else { "updates" }), Tone::Muted));
        }
        let catalogue = match (&self.catalogue, &self.catalogue_failure) {
            (Some(c), _) => format!("catalogue read {}", words::day(c)),
            (None, Some(why)) => format!("catalogue could not be read: {}", why.trim_end_matches('.')),
            (None, None) => "catalogue not read yet".to_owned(),
        };
        facts.push(Words::new(catalogue, Tone::Muted));
        facts
    }

    fn pane(&self, key: Option<&str>) -> Pane {
        let Some(row) = key.and_then(|k| self.row(k)) else {
            return Pane { sentences: vec![Words::text(self.overview())], ..Pane::default() };
        };
        let source = match row.origin {
            Origin::Project => "Ships with EmuSen",
            Origin::Added => "Added by you",
            Origin::Libretro => "From libretro's buildbot",
        };
        let listed = row.listed_as.as_ref().map(|l| format!(" · listed there as “{l}”")).unwrap_or_default();
        Pane { title: row.name.clone(), caption: format!("{source} · {}{listed}", words::consoles(row)), sentences: self.detail(row) }
    }

    fn bar(&self) -> Bar {
        let (line, progress) = match &self.progress {
            Some((share, said)) => (Words::text(said.clone()), Some(*share)),
            None => (Words::text(self.notice.clone().unwrap_or_default()), None),
        };
        let (meter, meter_words) = match self.backend.space().filter(|s| s.1 > 0) {
            Some((free, total)) => {
                let cores: u64 = self.rows.iter().filter(|r| r.installed() && r.origin != Origin::Project).map(|r| r.size.unwrap_or(0)).sum();
                (1.0 - free as f64 / total as f64, format!("/Cores {} · {} free", words::size(cores), words::size(free)))
            }
            None => (0.0, String::new()),
        };
        Bar { line, progress, meter, meter_words }
    }

    /// The row's one action on the big screen (EmuSen_Interface.md §15.5).
    fn action(&self, key: &str) -> Option<Action> {
        let row = self.row(key)?;
        let engine = row.engine.is_some() && !row.consoles.is_empty();
        if row.awaits_approval() && self.hash_of(row).is_some() {
            Some(Action::new(APPROVE, "Approve…"))
        } else if row.is_libretro() && row.state == "available" {
            Some(Action::new(plan::INSTALL, "Install…"))
        } else if row.is_libretro() && row.state == "update" {
            Some(Action::new(plan::UPDATE, "Update…"))
        } else if engine && !row.is_default {
            Some(Action::new(DEFAULT, "Make Default"))
        } else if engine {
            Some(Action::new(OPTIONS, "Options"))
        } else {
            None
        }
    }

    /// The row's page under X: everything else it offers, each where it applies (EmuSen_Interface.md §15.5).
    fn page(&self, key: &str, marked: Option<&Mark>) -> Vec<CardRow> {
        let Some(row) = self.row(key) else { return Vec::new() };
        if self.eclipse.enabled {
            return self.eclipse_page(row);
        }
        let mut rows = Vec::new();
        for mark in plan::marks_for(row) {
            rows.push(if marked == Some(&mark) {
                CardRow::new(UNMARK, &format!("Unmark ({})", mark.label))
            } else {
                CardRow::new(&format!("{MARK}{}", mark.key), &format!("Mark to {}", mark.label))
            });
        }
        let engine = row.engine.is_some() && !row.consoles.is_empty();
        let installed_libretro = row.is_libretro() && row.installed();
        if engine {
            rows.push(CardRow::new(OPTIONS, "Options").opens());
        }
        if (!self.firmware_listed(row).is_empty() || row.firmware.is_some()) && self.firmware_files(row).map_or(true, |f| !f.is_empty()) {
            rows.push(CardRow::new(FIRMWARE, "Firmware").opens());
        }
        if self.hash_of(row).is_some() && (row.awaits_approval() || installed_libretro) {
            rows.push(CardRow::new(APPROVE, "Approve…"));
        }
        if installed_libretro {
            rows.push(CardRow::new(VERIFY, "Verify"));
        }
        if installed_libretro && self.kept_build(row).is_some() {
            rows.push(CardRow::new(ROLL_BACK, "Roll Back…"));
        }
        if installed_libretro {
            rows.push(CardRow::new(REMOVE_ASK, "Remove…"));
        }
        if row.installed() && self.host.folder {
            rows.push(CardRow::new(FOLDER, "Open Folder"));
        }
        rows.push(CardRow::new(DETAILS, "Details").opens());
        rows
    }

    /// Check for Updates, Update All… where a core has one, and Verify (EmuSen_Interface.md §15.5).
    fn list_rows(&self) -> Vec<CardRow> {
        let mut rows = vec![CardRow::new(CHECK, "Check for Updates")];
        if !plan::with_updates(&self.rows).is_empty() {
            rows.push(CardRow::new(UPDATE_ALL, "Update All…"));
        }
        rows.push(CardRow::new(VERIFY, "Verify"));
        rows
    }

    fn marks_for(&self, key: &str) -> Vec<Mark> {
        self.row(key).map(plan::marks_for).unwrap_or_default()
    }

    fn summary(&self, marked: &[(String, Mark)]) -> String {
        let pairs: Vec<(&Core, &Mark)> = marked.iter().filter_map(|(k, m)| Some((self.row(k)?, m))).collect();
        plan::summary(&pairs)
    }

    fn plan(&self, marked: &[(String, Mark)]) -> crate::question::Question {
        let pairs: Vec<(&Core, &Mark)> = marked.iter().filter_map(|(k, m)| Some((self.row(k)?, m))).collect();
        crate::tools::plan_question(&plan::title(&pairs), &plan::sentences(&pairs))
    }

    fn apply(&mut self, marked: &[(String, Mark)]) {
        let pairs: Vec<(&Core, &Mark)> = marked.iter().filter_map(|(k, m)| Some((self.row(k)?, m))).collect();
        let steps = plan::steps(&pairs);
        self.run(steps, marked.first().map(|(k, _)| k.clone()));
    }

    fn act(&mut self, action: &str, key: Option<&str>, section: &str) -> Effect {
        let row = key.and_then(|k| self.row(k)).cloned();
        match (action, row) {
            (CHECK, _) => {
                self.check_for_updates();
                Effect::Done
            }
            (VERIFY, _) => {
                self.verify();
                Effect::Done
            }
            (UPDATE_ALL, _) => self.update_all_question().map_or(Effect::Done, |q| Effect::Ask(q, UPDATE_ALL.to_owned())),
            (APPROVE, Some(row)) => match self.hash_of(&row) {
                Some(sha) => Effect::Ask(approval::question(&self.asking(&row, sha)), format!("{APPROVE}:{}", row.key)),
                None => {
                    self.notice = Some(format!("{} cannot be approved yet: its SHA-256 is known once it is downloaded.", row.name));
                    Effect::Done
                }
            },
            (plan::INSTALL | plan::UPDATE | REMOVE_ASK, Some(_)) => Effect::Mark(action.to_owned(), true),
            (eclipse::ECLIPSE_UPDATE | eclipse::ECLIPSE_INSTALL | eclipse::ECLIPSE_REMOVE, Some(row)) => self.eclipse_action(action, Some(&row.key)),
            (UNMARK, Some(_)) => Effect::Unmark,
            (DEFAULT, Some(row)) => {
                self.make_default(&row.key, section);
                Effect::Done
            }
            (DETAILS, Some(row)) => Effect::Page(format!("{} · details", row.name), self.details(&row)),
            (OPTIONS, Some(row)) if self.eclipse.enabled => {
                let console = self.eclipse.focused_console.clone().or_else(|| row.consoles.first().cloned()).unwrap_or_default();
                let engine = row.engine.clone().unwrap_or_else(|| row.name.clone());
                Effect::Host(format!("{CORE_OPTIONS_PREFIX}{console}:{engine}"))
            }
            (OPTIONS, Some(row)) => Effect::Page(format!("{} · Options", row.name), self.options(&row)),
            (FIRMWARE, Some(row)) => Effect::Page(format!("{} · Firmware", row.name), self.firmware_rows(&row)),
            (ROLL_BACK, Some(row)) => match self.kept_build(&row) {
                Some(build) => Effect::Ask(roll_back_question(&row, &build), format!("{ROLL_BACK}:{}", row.key)),
                None => Effect::Done,
            },
            (FOLDER, Some(_)) => Effect::Host(action.to_owned()),
            (open, _) if open.starts_with(OPEN_FOLDER) => Effect::Host(open.to_owned()),
            (other, Some(_)) if other.starts_with(MARK) => Effect::Mark(other[MARK.len()..].to_owned(), false),
            _ => Effect::Done,
        }
    }

    fn answer(&mut self, asked: &str, yes: bool) {
        if asked == UPDATE_ALL {
            if yes {
                self.update_all();
            }
            return;
        }
        if let Some(key) = asked.strip_prefix(&format!("{ROLL_BACK}:")) {
            if yes {
                self.roll_back(key);
            }
            return;
        }
        for (prefix, mark_key) in [(eclipse::ECLIPSE_UPDATE, plan::UPDATE), (eclipse::ECLIPSE_INSTALL, plan::INSTALL), (eclipse::ECLIPSE_REMOVE, plan::REMOVE)] {
            if let Some(key) = asked.strip_prefix(&format!("{prefix}:")) {
                if yes {
                    if let Some(row) = self.row(key).cloned() {
                        let mark = Mark { key: mark_key.to_owned(), label: mark_key.to_owned() };
                        let steps = plan::steps(&[(&row, &mark)]);
                        self.run(steps, Some(row.key));
                    }
                }
                return;
            }
        }
        let Some(key) = asked.strip_prefix(&format!("{APPROVE}:")) else { return };
        let Some(row) = self.row(key).cloned() else { return };
        let Some(sha) = self.hash_of(&row).filter(|_| yes) else { return };
        match self.backend.approve(&sha) {
            Ok(()) => {
                self.notice = Some(format!("Approved {} (SHA-256 {sha}).", row.name));
                self.outcomes.remove(&row.key);
                self.acted_on = Some(row.key.clone());
                self.refresh_keeping(true);
            }
            Err(e) => self.notice = Some(format!("{} could not be approved: {e}", row.name)),
        }
    }

    fn refresh(&mut self) {
        self.refresh_keeping(false);
    }

    fn poll(&mut self) -> bool {
        self.poll_job()
    }

    fn running(&self) -> bool {
        self.job.is_some()
    }

    fn acted_on(&mut self) -> Option<String> {
        if self.job.is_some() {
            return None;
        }
        self.acted_on.take()
    }

    /// An option of the Options page stepped through its choices, stored for the console, and the page read again.
    fn step(&mut self, key: &str, item: &str, by: i32) -> Option<Vec<CardRow>> {
        let setting = item.strip_prefix(OPTION)?;
        let row = self.row(key)?.clone();
        let (console, engine) = (row.consoles.first()?.clone(), row.engine.clone()?);
        let schema = self.backend.schema(&console, &engine);
        let found = schema.iter().find(|s| s.key == setting)?;
        let now = self.backend.setting(&console, setting).or_else(|| found.default.clone()).unwrap_or_default();
        let next = options::stepped(found, &now, by)?;
        if let Err(e) = self.backend.set_setting(&console, setting, &next) {
            self.notice = Some(format!("{} could not be changed: {e}", found.label));
        }
        Some(self.options(&row))
    }

    fn set_eclipse(&mut self, eclipse: bool) {
        self.eclipse.enabled = eclipse;
    }

    fn set_console_counts(&mut self, counts: HashMap<String, usize>) {
        self.eclipse.console_counts = counts;
    }

    fn card_breadcrumb(&self, key: &str) -> Option<String> {
        self.eclipse_breadcrumb(key)
    }

    fn card_detail_pane(&self, rows: &[CardRow], at: usize) -> Option<(String, String)> {
        self.eclipse.enabled.then(|| Self::eclipse_detail_pane(rows, at)).flatten()
    }

    fn eclipse_view(&self) -> Option<Value> {
        self.eclipse.enabled.then(|| self.eclipse_projection())
    }

    fn eclipse_choose_filter(&mut self, key: &str) {
        self.eclipse.showing_remaining = false;
        self.eclipse.filter = eclipse::Filter::from_key(key);
        self.eclipse.focused_console = None;
        self.eclipse.focused_core = None;
    }

    fn eclipse_toggle_view(&mut self) {
        Cores::eclipse_toggle_view(self);
    }

    fn eclipse_focus_console(&mut self, console: &str) {
        self.eclipse.focused_console = (!console.is_empty()).then(|| console.to_owned());
        self.eclipse.focused_core = None;
    }

    fn eclipse_focus_core(&mut self, key: &str) {
        self.eclipse.focused_core = (!key.is_empty()).then(|| key.to_owned());
    }

    fn eclipse_focus_zone(&mut self, zone: &str) {
        self.eclipse.focus_zone = zone.to_owned();
    }

    fn eclipse_focus_zone_code(&mut self, code: i32) {
        self.eclipse_zone_code(code);
    }

    fn eclipse_act(&mut self, action: &str, key: Option<&str>) -> Effect {
        self.eclipse_action(action, key)
    }

    fn eclipse_act_code(&mut self, code: i32, key: Option<&str>) -> Effect {
        Cores::eclipse_act_code(self, code, key)
    }

    fn eclipse_action_key(&mut self, key: &str) -> Effect {
        Cores::eclipse_action_key(self, key)
    }

    fn eclipse_navigate(&mut self, dir: &str) -> Effect {
        Cores::eclipse_navigate(self, dir)
    }

    fn eclipse_nav(&mut self, code: i32) -> Effect {
        self.eclipse_nav_code(code)
    }
}
