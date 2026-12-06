use super::{Jobs, Run, CHD_CONVERT_ONE, CHD_CONVERT_QUEUE, COMPRESSED_TOOL, LIBRARY_TOOL, PACKAGES_TOOL};
use crate::question::confirm;
use crate::tools::cores::backend::Job;
use crate::tools::library_eclipse::{FindingKind, APPLY_BATCH, HIDE_ONE};
use crate::tools::{Effect, Tone, Words};
use serde_json::Value;

impl Jobs {
    pub(super) fn is_eclipse_library(&self) -> bool {
        self.eclipse.enabled && self.tool_key == LIBRARY_TOOL
    }

    pub(super) fn is_eclipse_packages(&self) -> bool {
        self.eclipse.enabled && self.tool_key == PACKAGES_TOOL
    }

    pub(super) fn is_eclipse_compressed(&self) -> bool {
        self.compressed.enabled && self.tool_key == COMPRESSED_TOOL
    }

    pub(super) fn start_request(&mut self, key: &str, request: Value) {
        if self.running.is_some() {
            return;
        }
        let mut run = Run::default();
        match (self.starter)(&request) {
            Ok(job) => self.running = Some((key.to_owned(), job)),
            Err(words) => run.outcome = Some(Words::new(words, Tone::Error)),
        }
        self.runs.insert(key.to_owned(), run);
        self.last = Some(key.to_owned());
        self.acted = Some(key.to_owned());
    }

    pub(super) fn pump_packages_queue(&mut self) {
        if !self.is_eclipse_packages() || self.running.is_some() {
            return;
        }
        while let Some(exec) = self.packages.take_next_request() {
            match (self.starter)(&exec.request) {
                Ok(job) => {
                    self.running = Some((format!("pkg:{}", exec.op_name), job));
                    return;
                }
                Err(words) => {
                    if let Some(q) = self.packages.finish_exec(exec, Some(words)) {
                        self.packages.set_notice(&q.sentences.join(" "));
                    }
                }
            }
        }
    }

    pub(super) fn ensure_initial_check(&mut self) {
        if !self.eclipse.checked_once && self.running.is_none() && self.eclipse.pending_queue.is_empty() {
            self.eclipse.pending_queue = vec!["dups".to_owned()];
            self.start("check");
        }
    }

    pub(super) fn refresh_eclipse_mode(&mut self) {
        if self.is_eclipse_library() {
            self.eclipse.reload_metadata();
            self.ensure_initial_check();
        } else if self.is_eclipse_packages() {
            self.packages.refresh_disk_free();
            self.packages.queue_scan();
            self.pump_packages_queue();
        } else if self.is_eclipse_compressed() {
            self.compressed.reload_from_client();
            if !self.compressed.listed_once && self.running.is_none() {
                self.compressed.listed_once = true;
                self.start("ls");
            }
        }
    }

    pub(super) fn act_eclipse_library(&mut self, action: &str, key: Option<&str>) -> Option<Effect> {
        match (action, key) {
            ("toggle-mark", Some(rk)) => {
                if let Some(row) = self.eclipse.rows.iter().find(|r| r.row_key == rk).cloned() {
                    self.eclipse.toggle_mark(&row);
                }
                Some(Effect::Done)
            }
            ("hide-one", Some(rk)) => {
                if let Some(row) = self.eclipse.rows.iter().find(|r| r.row_key == rk).cloned() {
                    return Some(self.eclipse.ask_hide_single(&row));
                }
                Some(Effect::Done)
            }
            ("sort", _) => {
                self.eclipse.sort_by = self.eclipse.sort_by.step(1);
                self.eclipse.rebuild_rows();
                Some(Effect::Done)
            }
            ("run-check", _) => {
                self.eclipse.pending_queue = vec!["dups".to_owned()];
                self.start("check");
                Some(Effect::Done)
            }
            ("run-dups", _) => {
                self.start("dups");
                Some(Effect::Done)
            }
            ("mark-dups", _) => {
                let mut keep_first = std::collections::BTreeSet::new();
                for r in &self.eclipse.rows {
                    if r.kind == FindingKind::SameDump && !r.hidden && !keep_first.insert(r.group_text.clone()) {
                        self.eclipse.marked.insert(r.full_path.clone(), (r.filename.clone(), true));
                    }
                }
                Some(Effect::Done)
            }
            ("mark-broken", _) => {
                for r in &self.eclipse.rows {
                    if r.kind == FindingKind::Broken && !r.hidden {
                        self.eclipse.marked.insert(r.full_path.clone(), (r.filename.clone(), true));
                    }
                }
                Some(Effect::Done)
            }
            ("clear-marks", _) => {
                self.eclipse.marked.clear();
                Some(Effect::Done)
            }
            ("clear-search", _) => {
                self.eclipse.search.clear();
                self.eclipse.ensure_focus();
                Some(Effect::Done)
            }
            _ => None,
        }
    }

    pub(super) fn answer_eclipse(&mut self, asked: &str, yes: bool) {
        if self.is_eclipse_packages() {
            self.packages.answer(asked, yes);
            self.pump_packages_queue();
            return;
        }
        if !yes {
            self.eclipse.pending_single = None;
            self.compressed.pending_single = None;
            return;
        }
        match asked {
            HIDE_ONE => {
                if let Some((path, hide)) = self.eclipse.pending_single.take() {
                    self.eclipse.marked.remove(&path);
                    self.eclipse.apply_edits(&[(path, hide)]);
                }
            }
            APPLY_BATCH => {
                let changes: Vec<(String, bool)> = self.eclipse.marked.iter().map(|(p, (_, h))| (p.clone(), *h)).collect();
                self.eclipse.marked.clear();
                self.eclipse.apply_edits(&changes);
            }
            CHD_CONVERT_ONE => {
                if let Some(path) = self.compressed.pending_single.take() {
                    self.start_request("convert", self.compressed.convert_request(vec![path]));
                }
            }
            CHD_CONVERT_QUEUE => {
                self.start_request("convert", self.compressed.convert_request(Vec::new()));
            }
            _ => self.start(asked),
        }
    }

    pub(super) fn poll_packages(&mut self, key: String, job: Box<dyn Job>, events: &[Value], ended: Result<bool, String>) -> bool {
        let mut end_error = None;
        for event in events {
            if let Some(exec) = self.packages.active_exec.clone() {
                self.packages.ingest_event(&exec, event);
            }
            if event.get("event").and_then(Value::as_str) == Some("end") {
                if let Some(err) = event.get("error").and_then(Value::as_str) {
                    end_error = Some(err.to_owned());
                }
            }
        }
        let finished_err = match ended {
            Ok(false) => {
                self.running = Some((key, job));
                return !events.is_empty();
            }
            Ok(true) => end_error,
            Err(words) => Some(words),
        };
        if let Some(exec) = self.packages.active_exec.clone() {
            if let Some(q) = self.packages.finish_exec(exec, finished_err) {
                self.packages.set_notice(&q.sentences.join(" "));
            }
        }
        self.pump_packages_queue();
        true
    }

    pub(super) fn act_code_packages(&mut self, code: i32, key: Option<&str>) -> Effect {
        let eff = match code {
            0 => self.packages.act("open-page", key),
            1 => self.packages.act("open-layers", key),
            2 => self.packages.act("review-batch", key),
            3 => self.packages.act("focus-row", key),
            4 => self.packages.act("step-console", key),
            5 => self.packages.act("toggle-tile", key),
            6 => self.packages.act("focus-layers-pkg", key),
            7 => self.packages.act("focus-stack", key),
            8 => self.packages.act("layers-action", key),
            9 => self.packages.act("focus-page-action", key),
            10 => self.packages.act("page-action", key),
            11 => self.packages.act("inline-open-root", key),
            12 => self.packages.act("inline-identity", key),
            13 => self.packages.act("inline-run-op", Some("check")),
            14 => self.packages.act("inline-run-op", Some("migrate")),
            15 => self.packages.act("inline-open-folder", key),
            16 => self.packages.act("inline-attach-patch", key),
            17 => self.packages.act("inline-layer-up", key),
            18 => self.packages.act("inline-layer-down", key),
            19 => self.packages.act("inline-layer-rm", key),
            _ => Effect::Done,
        };
        self.pump_packages_queue();
        eff
    }

    pub(super) fn act_code_compressed(&mut self, code: i32, key: Option<&str>) -> Effect {
        match code {
            0 | 4 => {
                let target = key
                    .filter(|k| !k.is_empty())
                    .and_then(|k| self.compressed.discs.iter().find(|d| d.key == k || d.source_path == k))
                    .or_else(|| self.compressed.focused_disc())
                    .cloned();
                if let Some(d) = target {
                    self.compressed.pending_single = Some(d.source_path.clone());
                    let mut q = confirm(
                        &format!("Convert {} to CHD?", d.title),
                        &[&format!("Codec: {}. Destination: {}.", self.compressed.codec_label(), self.compressed.dest_label())],
                    );
                    q.choices[1] = "Convert".to_owned();
                    Effect::Ask(q, CHD_CONVERT_ONE.to_owned())
                } else {
                    Effect::Done
                }
            }
            1 => {
                self.start("check");
                Effect::Done
            }
            2 => {
                let mut q = confirm(
                    "Convert uncompressed queue to CHD?",
                    &[&format!("Codec: {}. Destination: {}. Each disc is checked three ways.", self.compressed.codec_label(), self.compressed.dest_label())],
                );
                q.choices[1] = "Convert".to_owned();
                Effect::Ask(q, CHD_CONVERT_QUEUE.to_owned())
            }
            3 => {
                if let Some(k) = key {
                    self.compressed.focused_key = Some(k.to_owned());
                    self.compressed.focus_zone = 1;
                }
                Effect::Done
            }
            5 => {
                self.compressed.toggle_codec();
                Effect::Done
            }
            6 => {
                self.compressed.toggle_dest();
                Effect::Done
            }
            7 => {
                self.compressed.choose_console(key.unwrap_or("all"));
                Effect::Done
            }
            8 => {
                let folder = key
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .or_else(|| self.compressed.compressed_root.clone())
                    .or_else(|| self.compressed.focused_disc().map(|d| d.folder_path.clone()));
                if let Some(dir) = folder.filter(|s| !s.is_empty()) {
                    Effect::Host(format!("{}{dir}", crate::tools::cores::OPEN_FOLDER))
                } else {
                    Effect::Done
                }
            }
            _ => Effect::Done,
        }
    }

    pub(super) fn act_code_library(&mut self, code: i32, key: Option<&str>) -> Effect {
        match code {
            0 => {
                let Some(r) = key.and_then(|k| self.eclipse.rows.iter().find(|x| x.row_key == k)).or_else(|| self.eclipse.focused_row()).cloned() else {
                    return Effect::Done;
                };
                Effect::Page(r.filename.clone(), self.eclipse.row_page(&r.row_key))
            }
            1 => Effect::Page("List".to_owned(), self.eclipse.list_page()),
            2 => self.eclipse.apply_question(),
            3 => {
                if let Some(k) = key {
                    self.eclipse.focused_row_key = Some(k.to_owned());
                    self.eclipse.focus_zone = 1;
                }
                Effect::Done
            }
            4 => {
                if let Some(row) = self.eclipse.focused_row().cloned() {
                    return self.eclipse.ask_hide_single(&row);
                }
                Effect::Done
            }
            5 => {
                if let Some(path) = key.filter(|s| !s.is_empty()) {
                    return Effect::Host(format!("game:{path}"));
                }
                Effect::Done
            }
            6 => {
                if let Some(dir) = key.filter(|s| !s.is_empty()) {
                    return Effect::Host(format!("{}{dir}", crate::tools::cores::OPEN_FOLDER));
                }
                Effect::Done
            }
            7 => {
                self.eclipse.choose_console(key.unwrap_or("all"));
                Effect::Done
            }
            8 => {
                self.eclipse.pending_queue = vec!["dups".to_owned()];
                self.start("check");
                Effect::Done
            }
            9 => {
                self.start("dups");
                Effect::Done
            }
            10 => {
                self.eclipse.reload_metadata();
                self.eclipse.library_changed = true;
                self.start("check");
                Effect::Done
            }
            11 => {
                self.eclipse.sort_by = self.eclipse.sort_by.step(1);
                self.eclipse.rebuild_rows();
                Effect::Done
            }
            _ => Effect::Done,
        }
    }

    pub(super) fn dispatch_eclipse_action_key(&mut self, key: &str) -> Effect {
        if self.is_eclipse_packages() {
            let eff = self.packages.action_key(key);
            self.pump_packages_queue();
            return eff;
        }
        if self.is_eclipse_compressed() {
            return match key {
                "more" => self.act_code_compressed(0, None),
                "list" => self.act_code_compressed(1, None),
                "apply" => self.act_code_compressed(2, None),
                "prevFilter" => {
                    self.compressed.step_filter(-1);
                    Effect::Done
                }
                "nextFilter" => {
                    self.compressed.step_filter(1);
                    Effect::Done
                }
                _ => Effect::Done,
            };
        }
        if !self.is_eclipse_library() {
            return Effect::Done;
        }
        match key {
            "more" => self.act_code_library(0, None),
            "list" => self.act_code_library(1, None),
            "apply" => self.act_code_library(2, None),
            "prevFilter" => {
                self.eclipse.step_filter(-1);
                Effect::Done
            }
            "nextFilter" => {
                self.eclipse.step_filter(1);
                Effect::Done
            }
            _ => Effect::Done,
        }
    }

    pub(super) fn dispatch_eclipse_nav(&mut self, code: i32) -> Effect {
        let dir = match code {
            0 => "up",
            1 => "down",
            2 => "left",
            3 => "right",
            4 => "accept",
            5 => "prevFilter",
            6 => "nextFilter",
            7 => "back",
            8 => "prevConsole",
            9 => "nextConsole",
            _ => return Effect::Done,
        };
        if self.is_eclipse_packages() {
            let eff = self.packages.navigate(dir);
            self.pump_packages_queue();
            return eff;
        }
        if self.is_eclipse_compressed() {
            return self.compressed.navigate(dir);
        }
        if !self.is_eclipse_library() {
            return Effect::Done;
        }
        self.eclipse.navigate(dir)
    }
}
