//! Eclipse Cores workbench navigation, zone transitions, and immediate action dispatch.

use super::super::{plan, Cores, APPROVE, DEFAULT, OPEN_FOLDER};
use super::{
    confirm_single, plain_name, Filter, ECLIPSE_INSTALL, ECLIPSE_OPEN_FOLDER, ECLIPSE_OPEN_FW_FOLDER, ECLIPSE_PAGE, ECLIPSE_RECHECK_FW, ECLIPSE_REMOVE, ECLIPSE_ROLLBACK, ECLIPSE_STEP_OPTION,
    ECLIPSE_UPDATE, ECLIPSE_VERIFY,
};
use crate::tools::Effect;
use std::path::Path;

impl Cores {
    fn top_filter_keys(&self) -> Vec<&'static str> {
        vec!["ready", "native", "updates", "approval", "firmware"]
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
                if let Some(next) = super::super::options::stepped(found, &now, 1) {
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
                "primary" | ECLIPSE_UPDATE | ECLIPSE_INSTALL | ECLIPSE_REMOVE | ECLIPSE_PAGE | ECLIPSE_VERIFY | ECLIPSE_ROLLBACK | APPROVE | super::super::UPDATE_ALL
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
                Some(build) => Effect::Ask(super::super::roll_back_question(&r, &build), format!("{}:{}", super::super::ROLL_BACK, r.key)),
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
                Effect::Host(format!("{}{target_console}:{engine}", super::super::CORE_OPTIONS_PREFIX))
            }
            (DEFAULT, Some(r)) if r.engine.is_some() && !r.awaits_approval() && !self.is_default_on(&console, &r) => {
                self.make_default(&r.key, &format!("console:{console}"));
                Effect::Done
            }
            (APPROVE, Some(r)) => match self.hash_of(&r) {
                Some(sha) => Effect::Ask(super::super::approval::question(&self.asking(&r, sha)), format!("{APPROVE}:{}", r.key)),
                None => {
                    self.notice = Some(format!("{} cannot be approved yet: its SHA-256 is known once it is downloaded.", plain_name(&r)));
                    Effect::Done
                }
            },
            (super::super::UPDATE_ALL, _) => self.update_all_question().map_or(Effect::Done, |q| Effect::Ask(q, super::super::UPDATE_ALL.to_owned())),
            _ => Effect::Done,
        }
    }

    pub fn eclipse_action_key(&mut self, key: &str) -> Effect {
        match key {
            "toggleView" => {
                self.eclipse_toggle_view();
                Effect::Done
            }
            "updateAll" => self.eclipse_action(super::super::UPDATE_ALL, None),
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
            12 => self.eclipse_action(super::super::UPDATE_ALL, None),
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

    pub(in crate::tools::cores) fn eclipse_toggle_view(&mut self) {
        self.eclipse.showing_remaining = !self.eclipse.showing_remaining;
        self.eclipse.filter = Filter::Ready;
        self.eclipse.focus_zone = "grid".to_owned();
        self.eclipse.focused_console = None;
        self.eclipse.focused_core = None;
    }
}
