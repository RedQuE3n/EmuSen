// Batch marking and three-screen navigation/action handlers for Eclipse Packages.

use super::*;
use crate::question::confirm;
use crate::tools::cores::OPEN_FOLDER;

impl EclipsePackages {
    pub fn choose_filter(&mut self, key: &str) {
        if let Some(idx) = FILTERS.iter().position(|(k, _)| *k == key) {
            self.active_filter = key.to_owned();
            self.focused_filter_idx = idx;
            self.ensure_selections();
        }
    }

    pub fn step_filter(&mut self, by: i32) {
        let cur = FILTERS.iter().position(|(k, _)| *k == self.active_filter).unwrap_or(0);
        let next = (cur as i32 + by).rem_euclid(FILTERS.len() as i32) as usize;
        self.active_filter = FILTERS[next].0.to_owned();
        self.focused_filter_idx = next;
        self.ensure_selections();
    }

    pub fn step_console(&mut self, by: i32) {
        let consoles = self.console_choices();
        let cur = consoles.iter().position(|c| c == &self.console_scope).unwrap_or(0);
        let next = (cur as i32 + by).rem_euclid(consoles.len().max(1) as i32) as usize;
        self.console_scope = consoles[next].clone();
        self.ensure_selections();
    }

    pub fn toggle_smart_mark(&mut self, key: Option<&str>) {
        let target = match key {
            Some(k) => self.entries.iter().find(|e| e.key == k).cloned(),
            None => self.focused_entry().cloned(),
        };
        let Some(entry) = target else { return };
        if self.batch_queue.remove(&entry.key).is_some() {
            return;
        }
        if let Some(kind) = entry.smart_default_job() {
            self.batch_queue.insert(entry.key.clone(), kind);
        }
    }

    pub fn toggle_tile_queue(&mut self, key: &str, tile_key: &str) {
        let Some(entry) = self.entries.iter().find(|e| e.key == key).cloned() else { return };
        if tile_key == "layers" {
            return;
        }
        let Some(kind) = JobKind::from_key(tile_key) else { return };
        if !entry.can_run(kind) {
            return;
        }
        if self.batch_queue.get(&entry.key) == Some(&kind) {
            self.batch_queue.remove(&entry.key);
        } else {
            self.batch_queue.insert(entry.key, kind);
        }
    }

    pub fn review_batch_question(&self) -> Question {
        if self.batch_queue.is_empty() {
            return notice_question("Batch queue", &["No jobs are queued yet. Press Y on a game row or pick a tile on the right to queue jobs."]);
        }
        let lines: Vec<String> = self
            .batch_queue
            .iter()
            .filter_map(|(k, kind)| {
                self.entries.iter().find(|e| &e.key == k).map(|e| format!("{} — {}", kind.title(), e.title))
            })
            .take(8)
            .collect();
        let more = self.batch_queue.len().saturating_sub(lines.len());
        let mut sentences = lines;
        if more > 0 {
            sentences.push(format!("And {more} more queued item(s)."));
        }
        let strs: Vec<&str> = sentences.iter().map(String::as_str).collect();
        confirm(&format!("Run {} queued job(s)?", self.batch_queue.len()), &strs)
    }

    pub fn start_queued_batch(&mut self) {
        let items: Vec<(String, JobKind)> = self.batch_queue.iter().map(|(k, v)| (k.clone(), *v)).collect();
        for (k, kind) in items {
            if let Some(entry) = self.entries.iter().find(|e| e.key == k) {
                let target = entry.job_target(kind);
                self.pending_execs.push(PendingExec {
                    op_name: kind.title().to_owned(),
                    entry_key: k.clone(),
                    request: kind.request(&target),
                    changes_library: kind.changes_library(),
                    is_scan: false,
                    batch_key: Some(k),
                });
            }
        }
    }

    pub fn navigate(&mut self, dir: &str) -> Effect {
        match self.screen_code() {
            SCREEN_LIBRARY => self.navigate_library(dir),
            SCREEN_LAYERS => self.navigate_layers(dir),
            SCREEN_PAGE => self.navigate_page(dir),
            _ => Effect::Done,
        }
    }

    fn navigate_library(&mut self, dir: &str) -> Effect {
        let shown: Vec<String> = self.filtered_entries().into_iter().map(|e| e.key.clone()).collect();
        match dir {
            "up" => match self.focus_zone {
                0 => {
                    self.focused_filter_idx = self.focused_filter_idx.saturating_sub(1);
                    self.active_filter = FILTERS[self.focused_filter_idx].0.to_owned();
                    self.ensure_selections();
                }
                2 => {
                    self.focused_tile_idx = self.focused_tile_idx.saturating_sub(2);
                }
                _ => {
                    if let Some(cur) = self.focused_key.as_deref().and_then(|k| shown.iter().position(|s| s == k)) {
                        if cur > 0 {
                            self.focused_key = Some(shown[cur - 1].clone());
                        }
                    }
                }
            },
            "down" => match self.focus_zone {
                0 => {
                    self.focused_filter_idx = (self.focused_filter_idx + 1).min(FILTERS.len() - 1);
                    self.active_filter = FILTERS[self.focused_filter_idx].0.to_owned();
                    self.ensure_selections();
                }
                2 => {
                    self.focused_tile_idx = (self.focused_tile_idx + 2).min(6);
                }
                _ => {
                    if let Some(cur) = self.focused_key.as_deref().and_then(|k| shown.iter().position(|s| s == k)) {
                        if cur + 1 < shown.len() {
                            self.focused_key = Some(shown[cur + 1].clone());
                        }
                    } else if let Some(first) = shown.first() {
                        self.focused_key = Some(first.clone());
                    }
                }
            },
            "left" => {
                if self.focus_zone == 2 && self.focused_tile_idx % 2 == 1 {
                    self.focused_tile_idx -= 1;
                } else if self.focus_zone == 2 {
                    self.focus_zone = 1;
                } else if self.focus_zone == 1 {
                    self.focus_zone = 0;
                }
            }
            "right" => {
                if self.focus_zone == 0 {
                    self.focus_zone = 1;
                } else if self.focus_zone == 1 {
                    self.focus_zone = 2;
                    self.focused_tile_idx = 0;
                } else if self.focus_zone == 2 && self.focused_tile_idx % 2 == 1 {
                    // Stay on right edge.
                } else if self.focus_zone == 2 && self.focused_tile_idx > 0 && self.focused_tile_idx < 6 {
                    self.focused_tile_idx += 1;
                }
            }
            "prevFilter" => self.step_filter(-1),
            "nextFilter" => self.step_filter(1),
            "prevConsole" => self.step_console(-1),
            "nextConsole" => self.step_console(1),
            "accept" => {
                if self.focus_zone == 2 && self.focused_tile_idx > 0 {
                    return self.activate_library_tile(self.focused_tile_idx - 1);
                }
                if let Some(entry) = self.focused_entry().cloned() {
                    self.open_page(&entry.key);
                }
            }
            "back" => {
                if self.focus_zone != 1 {
                    self.focus_zone = 1;
                }
            }
            _ => {}
        }
        Effect::Done
    }

    pub(super) fn library_tile_keys(&self) -> [&'static str; 6] {
        let is_disc = self.focused_entry().is_some_and(|e| e.is_disc);
        ["convert", "make-linked", "make-self", "check", "zip", if is_disc { "migrate" } else { "layers" }]
    }

    fn activate_library_tile(&mut self, tile_idx: usize) -> Effect {
        let Some(entry) = self.focused_entry().cloned() else { return Effect::Done };
        let keys = self.library_tile_keys();
        let Some(tkey) = keys.get(tile_idx).copied() else { return Effect::Done };
        if tkey == "layers" {
            self.open_layers(&entry.key, SCREEN_LIBRARY);
            return Effect::Done;
        }
        self.toggle_tile_queue(&entry.key, tkey);
        Effect::Done
    }

    fn navigate_layers(&mut self, dir: &str) -> Effect {
        let stack_len = self.active_layers_entry().map_or(0, |e| e.patches.len() + 1);
        match dir {
            "up" => {
                if self.layers_zone == 2 {
                    self.focused_layers_action_idx = self.focused_layers_action_idx.saturating_sub(1);
                } else {
                    self.focused_stack_idx = self.focused_stack_idx.saturating_sub(1);
                }
            }
            "down" => {
                if self.layers_zone == 2 {
                    self.focused_layers_action_idx = (self.focused_layers_action_idx + 1).min(3);
                } else if stack_len > 0 {
                    self.focused_stack_idx = (self.focused_stack_idx + 1).min(stack_len - 1);
                }
            }
            "left" => {
                if self.layers_zone == 2 && self.focused_layers_action_idx == 2 {
                    return self.toggle_layers_identity();
                }
                self.layers_zone = 1;
            }
            "right" => {
                if self.layers_zone == 2 && self.focused_layers_action_idx == 2 {
                    return self.toggle_layers_identity();
                }
                self.layers_zone = 2;
            }
            "prevConsole" => {
                self.step_layers_package(-1);
            }
            "nextConsole" => {
                self.step_layers_package(1);
            }
            "prevFilter" => {
                return self.start_reorder_focused(-1);
            }
            "nextFilter" => {
                return self.start_reorder_focused(1);
            }
            "accept" => {
                if self.layers_zone == 2 {
                    return self.activate_layers_action(self.focused_layers_action_idx);
                }
                return self.verify_layers_package();
            }
            "back" => {
                self.screen = self.layers_return_screen;
            }
            _ => {}
        }
        Effect::Done
    }

    fn navigate_page(&mut self, dir: &str) -> Effect {
        let actions = self.page_actions_for_active();
        match dir {
            "up" => {
                self.focused_page_action_idx = self.focused_page_action_idx.saturating_sub(1);
            }
            "down" => {
                if !actions.is_empty() {
                    self.focused_page_action_idx = (self.focused_page_action_idx + 1).min(actions.len() - 1);
                }
            }
            "left" | "right" => {
                if actions.get(self.focused_page_action_idx).and_then(|a| a.get("key")).and_then(Value::as_str) == Some("identity") {
                    return self.toggle_page_identity();
                }
            }
            "accept" => {
                if let Some(key) = actions.get(self.focused_page_action_idx).and_then(|a| a.get("key")).and_then(Value::as_str) {
                    return self.activate_page_action(key);
                }
            }
            "back" => {
                self.screen = SCREEN_LIBRARY;
            }
            _ => {}
        }
        Effect::Done
    }

    pub fn act(&mut self, action: &str, key: Option<&str>) -> Effect {
        match action {
            "filter" => {
                if let Some(k) = key {
                    self.choose_filter(k);
                }
                Effect::Done
            }
            "step-console" => {
                self.step_console(1);
                Effect::Done
            }
            "focus-row" => {
                if let Some(k) = key {
                    self.focused_key = Some(k.to_owned());
                    self.focus_zone = 1;
                }
                Effect::Done
            }
            "open-page" => {
                let target = key
                    .map(str::to_owned)
                    .or_else(|| self.focused_entry().map(|e| e.key.clone()));
                if let Some(k) = target {
                    self.open_page(&k);
                }
                Effect::Done
            }
            "open-layers" => {
                let target = key
                    .map(str::to_owned)
                    .or_else(|| self.active_page_entry().map(|e| e.key.clone()))
                    .or_else(|| self.focused_entry().map(|e| e.key.clone()));
                if let Some(k) = target {
                    let ret = if self.screen_code() == SCREEN_PAGE { SCREEN_PAGE } else { SCREEN_LIBRARY };
                    self.open_layers(&k, ret);
                }
                Effect::Done
            }
            "inline-attach-patch" => {
                if let Some(entry) = self.focused_entry().cloned() {
                    if entry.packaged && !entry.is_disc {
                        return self.begin_add_patch_for(&entry);
                    }
                }
                Effect::Done
            }
            "inline-identity" => {
                if let Some(entry) = self.focused_entry().cloned() {
                    if entry.packaged && !entry.is_disc {
                        self.enqueue_identity(&entry);
                    }
                }
                Effect::Done
            }
            "inline-open-folder" => {
                if let Some(dir) = self.focused_entry().and_then(PackageEntry::open_folder_target) {
                    return Effect::Host(format!("{OPEN_FOLDER}{dir}"));
                }
                Effect::Done
            }
            "inline-open-root" => {
                if let Some(dir) = self.packages_root.clone().filter(|s| !s.is_empty()) {
                    return Effect::Host(format!("{OPEN_FOLDER}{dir}"));
                }
                Effect::Done
            }
            "inline-layer-up" | "inline-layer-down" => {
                let Some(entry) = self.focused_entry().cloned() else { return Effect::Done };
                let Some(idx) = key.and_then(|s| s.parse::<usize>().ok()) else { return Effect::Done };
                let n = entry.patches.len();
                if idx < n && n >= 2 {
                    self.layers_key = Some(entry.key.clone());
                    self.focused_stack_idx = n - 1 - idx;
                    let delta = if action == "inline-layer-up" { 1 } else { -1 };
                    return self.start_reorder_focused(delta);
                }
                Effect::Done
            }
            "inline-layer-rm" => {
                let Some(entry) = self.focused_entry().cloned() else { return Effect::Done };
                let Some(idx) = key.and_then(|s| s.parse::<usize>().ok()) else { return Effect::Done };
                if let Some(patch) = entry.patches.get(idx).cloned() {
                    return self.confirm_remove_patch(&entry, &patch, false);
                }
                Effect::Done
            }
            "inline-run-op" => {
                if let (Some(entry), Some(op)) = (self.focused_entry().cloned(), key) {
                    self.page_key = Some(entry.key);
                    return self.activate_page_action(op);
                }
                Effect::Done
            }
            "toggle-tile" => {
                if let Some(tkey) = key {
                    if tkey == "layers" {
                        if let Some(entry) = self.focused_entry().cloned() {
                            self.open_layers(&entry.key, SCREEN_LIBRARY);
                        }
                        return Effect::Done;
                    }
                    if let Some(entry) = self.focused_entry().cloned() {
                        self.toggle_tile_queue(&entry.key, tkey);
                    }
                }
                Effect::Done
            }
            "toggle-mark" => {
                self.toggle_smart_mark(key);
                Effect::Done
            }
            "review-batch" => Effect::Ask(self.review_batch_question(), ASK_BATCH.to_owned()),
            "focus-layers-pkg" => {
                if let Some(k) = key {
                    self.layers_key = Some(k.to_owned());
                    self.focused_stack_idx = 0;
                    self.layers_zone = 1;
                }
                Effect::Done
            }
            "focus-stack" => {
                if let Some(idx) = key.and_then(|s| s.parse::<usize>().ok()) {
                    self.focused_stack_idx = idx;
                    self.layers_zone = 1;
                    self.clamp_stack_focus();
                }
                Effect::Done
            }
            "layers-action" => {
                match key {
                    Some("add-patch") => self.begin_add_patch_from_layers(),
                    Some("remove-patch") => self.ask_remove_focused_patch(),
                    Some("identity") => self.toggle_layers_identity(),
                    Some("verify") => self.verify_layers_package(),
                    Some("move-up") => self.start_reorder_focused(1),
                    Some("move-down") => self.start_reorder_focused(-1),
                    _ => Effect::Done,
                }
            }
            "focus-page-action" => {
                if let Some(idx) = key.and_then(|s| s.parse::<usize>().ok()) {
                    self.focused_page_action_idx = idx;
                    self.clamp_page_focus();
                }
                Effect::Done
            }
            "page-action" => {
                let act_key = key.map(str::to_owned).or_else(|| {
                    self.page_actions_for_active()
                        .get(self.focused_page_action_idx)
                        .and_then(|a| a.get("key"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                });
                if let Some(k) = act_key {
                    return self.activate_page_action(&k);
                }
                Effect::Done
            }
            _ => Effect::Done,
        }
    }

    pub fn action_key(&mut self, key: &str) -> Effect {
        match key {
            "back" => self.navigate("back"),
            "prevFilter" => self.navigate("prevFilter"),
            "nextFilter" => self.navigate("nextFilter"),
            "prevConsole" => self.navigate("prevConsole"),
            "nextConsole" => self.navigate("nextConsole"),
            "mark" => {
                if self.screen_code() == SCREEN_LIBRARY {
                    self.toggle_smart_mark(None);
                    Effect::Done
                } else if self.screen_code() == SCREEN_LAYERS {
                    self.ask_remove_focused_patch()
                } else {
                    Effect::Done
                }
            }
            "more" => {
                if self.screen_code() == SCREEN_LIBRARY {
                    if let Some(entry) = self.focused_entry().cloned() {
                        if let Some(kind) = entry.smart_default_job() {
                            self.toggle_tile_queue(&entry.key, kind.key());
                        }
                    }
                    Effect::Done
                } else if self.screen_code() == SCREEN_LAYERS {
                    self.begin_add_patch_from_layers()
                } else {
                    Effect::Done
                }
            }
            "apply" => {
                if self.screen_code() == SCREEN_LIBRARY {
                    Effect::Ask(self.review_batch_question(), ASK_BATCH.to_owned())
                } else if self.screen_code() == SCREEN_PAGE {
                    if !self.batch_queue.is_empty() {
                        Effect::Ask(self.review_batch_question(), ASK_BATCH.to_owned())
                    } else {
                        self.navigate("accept")
                    }
                } else {
                    Effect::Done
                }
            }
            _ => Effect::Done,
        }
    }

    fn open_page(&mut self, entry_key: &str) {
        self.focused_key = Some(entry_key.to_owned());
        self.page_key = Some(entry_key.to_owned());
        self.focused_page_action_idx = 0;
        self.screen = SCREEN_PAGE;
    }

    fn open_layers(&mut self, entry_key: &str, return_screen: i32) {
        self.layers_return_screen = return_screen;
        if self.entries.iter().any(|e| e.key == entry_key && e.packaged && !e.is_disc) {
            self.layers_key = Some(entry_key.to_owned());
        } else {
            self.layers_key = self.layers_entries().first().map(|e| e.key.clone());
        }
        self.focused_stack_idx = 0;
        self.layers_zone = 1;
        self.screen = SCREEN_LAYERS;
    }

    fn step_layers_package(&mut self, by: i32) {
        let keys: Vec<String> = self.layers_entries().into_iter().map(|e| e.key.clone()).collect();
        if keys.is_empty() {
            return;
        }
        let cur = self.layers_key.as_deref().and_then(|k| keys.iter().position(|x| x == k)).unwrap_or(0);
        let next = (cur as i32 + by).rem_euclid(keys.len() as i32) as usize;
        self.layers_key = Some(keys[next].clone());
        self.focused_stack_idx = 0;
    }

    fn activate_page_action(&mut self, action_key: &str) -> Effect {
        let Some(entry) = self.active_page_entry().cloned() else { return Effect::Done };
        if action_key == "layers" {
            self.open_layers(&entry.key, SCREEN_PAGE);
            return Effect::Done;
        }
        if action_key == "add-patch" {
            return self.begin_add_patch_for(&entry);
        }
        if action_key == "identity" {
            self.enqueue_identity(&entry);
            return Effect::Done;
        }
        if action_key == "open-folder" {
            if let Some(dir) = entry.open_folder_target() {
                return Effect::Host(format!("{OPEN_FOLDER}{dir}"));
            }
            return Effect::Done;
        }
        if let Some(idx_str) = action_key.strip_prefix("rm-patch:") {
            if let Ok(i) = idx_str.parse::<usize>() {
                if let Some(patch) = entry.patches.get(i).cloned() {
                    return self.confirm_remove_patch(&entry, &patch, false);
                }
            }
            return Effect::Done;
        }
        let Some(kind) = JobKind::from_key(action_key) else { return Effect::Done };
        if !entry.can_run(kind) {
            return Effect::Done;
        }
        let target = entry.job_target(kind);
        if matches!(kind, JobKind::Check | JobKind::Migrate) {
            self.pending_execs.push(PendingExec {
                op_name: kind.title().to_owned(),
                entry_key: entry.key,
                request: kind.request(&target),
                changes_library: kind.changes_library(),
                is_scan: false,
                batch_key: None,
            });
            return Effect::Done;
        }
        self.pending_single = Some(PendingSingle {
            entry_key: entry.key,
            kind,
            target,
        });
        Effect::Ask(
            confirm(&format!("{}?", kind.title()), &[&format!("Run {} for {}?", kind.title(), entry.title)]),
            ASK_SINGLE.to_owned(),
        )
    }

    pub fn answer(&mut self, asked: &str, yes: bool) {
        if !yes {
            self.pending_single = None;
            self.pending_remove_patch = None;
            return;
        }
        match asked {
            ASK_BATCH => self.start_queued_batch(),
            ASK_SINGLE => {
                if let Some(s) = self.pending_single.take() {
                    self.pending_execs.push(PendingExec {
                        op_name: s.kind.title().to_owned(),
                        entry_key: s.entry_key,
                        request: s.kind.request(&s.target),
                        changes_library: s.kind.changes_library(),
                        is_scan: false,
                        batch_key: None,
                    });
                }
            }
            ASK_REMOVE_PATCH => {
                if let Some(rm) = self.pending_remove_patch.take() {
                    self.pending_execs.push(PendingExec {
                        op_name: format!("Remove {}", rm.patch_title),
                        entry_key: rm.entry_key,
                        request: json!({ "op": "pkg-patch-rm", "paths": [rm.pkg_rel], "index": rm.one_based_index }),
                        changes_library: true,
                        is_scan: false,
                        batch_key: None,
                    });
                }
            }
            _ => {}
        }
    }
}
