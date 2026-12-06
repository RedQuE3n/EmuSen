// Package scan event ingestion, manifest parsing, and filter/search selection.

use super::*;
use crate::library::title_of;

impl EclipsePackages {
    pub fn queue_scan(&mut self) {
        if self.active_exec.as_ref().is_some_and(|e| e.is_scan)
            || self.pending_execs.iter().any(|e| e.is_scan)
        {
            return;
        }
        self.pending_execs.push(PendingExec {
            op_name: "pkg-ls".to_owned(),
            entry_key: String::new(),
            request: json!({ "op": "pkg-ls", "unpackaged": true }),
            changes_library: false,
            is_scan: true,
            batch_key: None,
        });
    }

    pub fn take_next_request(&mut self) -> Option<PendingExec> {
        if self.active_exec.is_some() {
            return None;
        }
        if let Some(req) = self.next_reorder_exec() {
            self.active_exec = Some(req.clone());
            return Some(req);
        }
        if self.pending_execs.is_empty() {
            return None;
        }
        let next = self.pending_execs.remove(0);
        if next.is_scan {
            self.scan_active = true;
            self.scan_buffer.clear();
            self.scan_seen_keys.clear();
        } else {
            self.notice_text.clear();
        }
        self.active_exec = Some(next.clone());
        Some(next)
    }

    pub fn ingest_event(&mut self, exec: &PendingExec, event: &Value) {
        let kind = event.get("event").and_then(Value::as_str).unwrap_or("");
        if exec.is_scan {
            match kind {
                "package" => {
                    if let Some(entry) = self.entry_from_package_event(event) {
                        if self.scan_seen_keys.insert(entry.key.clone()) {
                            self.scan_buffer.push(entry);
                        }
                    }
                }
                "game" => {
                    if let Some(entry) = self.entry_from_game_event(event) {
                        if self.scan_seen_keys.insert(entry.key.clone()) {
                            self.scan_buffer.push(entry);
                        }
                    }
                }
                "end" => {}
                _ => {}
            }
            return;
        }
        if kind == "end" {
            if let Some(err) = event.get("error").and_then(Value::as_str) {
                self.last_error = Some(err.to_owned());
            }
            return;
        }
        if matches!(kind, "package" | "disc" | "outcome") && !exec.entry_key.is_empty() {
            let state = event.get("state").and_then(Value::as_str).unwrap_or("");
            let words = event.get("words").and_then(Value::as_str).unwrap_or("");
            if state == "failed" || state == "refused" {
                self.last_error = Some(if words.is_empty() { state.to_owned() } else { words.to_owned() });
            }
            if let Some(entry) = self.entries.iter_mut().find(|e| e.key == exec.entry_key) {
                entry.last_run = format_run_outcome(&exec.op_name, state, words);
                if matches!(state, "verified" | "ok" | "moved" | "changed" | "missing" | "refused") {
                    entry.state = if state == "verified" { "ok".to_owned() } else { state.to_owned() };
                    if !words.is_empty() {
                        entry.state_words = words.to_owned();
                    }
                }
            }
        }
    }

    pub fn finish_exec(&mut self, exec: PendingExec, end_error: Option<String>) -> Option<Question> {
        self.active_exec = None;
        if exec.is_scan {
            self.scan_active = false;
            let mut next = std::mem::take(&mut self.scan_buffer);
            for item in &mut next {
                if let Some(prev) = self.entries.iter().find(|p| p.key == item.key) {
                    if !prev.last_run.is_empty() {
                        item.last_run = prev.last_run.clone();
                    }
                }
            }
            sort_entries(&mut next);
            self.entries = next;
            self.refresh_disk_free();
            self.ensure_selections();
            return None;
        }
        let err = end_error.or_else(|| self.last_error.take());
        if let Some(ref mut reorder) = self.reorder {
            let outcome_q = patches::advance_reorder(reorder, err);
            if outcome_q.is_some() || matches!(reorder.phase, ReorderPhase::Adding { next_pos } if next_pos == reorder.desired_paths.len()) {
                let done_run = self.reorder.take().unwrap();
                let _ = std::fs::remove_dir_all(&done_run.staged_dir);
                self.library_changed = true;
                self.queue_scan();
                return outcome_q;
            }
            if reorder.error_words.is_some() && matches!(reorder.phase, ReorderPhase::RollingRestore { next_pos } if next_pos == reorder.original_paths.len()) {
                let done_run = self.reorder.take().unwrap();
                let _ = std::fs::remove_dir_all(&done_run.staged_dir);
                self.queue_scan();
                return Some(notice_question(
                    "Could not reorder patches",
                    &[&done_run.error_words.unwrap_or_else(|| "Patch chain check failed; original order restored.".to_owned())],
                ));
            }
            return None;
        }
        if let Some(ref bk) = exec.batch_key {
            if err.is_none() {
                self.batch_queue.remove(bk);
            }
        }
        if exec.changes_library && err.is_none() {
            self.library_changed = true;
        }
        if !exec.entry_key.is_empty() && err.is_none() {
            self.batch_queue.remove(&exec.entry_key);
        }
        if self.pending_execs.is_empty() {
            self.queue_scan();
        }
        err.map(|msg| notice_question("Package job failed", &[&msg]))
    }

    #[cfg(test)]
    pub fn entries_from_test_scan(&mut self, events: &[Value]) {
        self.scan_buffer.clear();
        self.scan_seen_keys.clear();
        for ev in events {
            let kind = ev.get("event").and_then(Value::as_str).unwrap_or("");
            match kind {
                "package" => {
                    if let Some(e) = self.entry_from_package_event(ev) {
                        if self.scan_seen_keys.insert(e.key.clone()) {
                            self.scan_buffer.push(e);
                        }
                    }
                }
                "game" => {
                    if let Some(e) = self.entry_from_game_event(ev) {
                        if self.scan_seen_keys.insert(e.key.clone()) {
                            self.scan_buffer.push(e);
                        }
                    }
                }
                _ => {}
            }
        }
        let mut next = std::mem::take(&mut self.scan_buffer);
        sort_entries(&mut next);
        self.entries = next;
        self.ensure_selections();
    }

    fn resolve_console_name(&self, raw_console: &str, raw_system: &str) -> String {
        if !raw_console.is_empty() {
            return raw_console.to_owned();
        }
        self.system_names
            .get(&raw_system.to_lowercase())
            .cloned()
            .unwrap_or_else(|| raw_system.to_owned())
    }

    fn resolve_core_name(&self, console: &str, system: &str) -> String {
        self.core_names
            .get(&console.to_lowercase())
            .or_else(|| self.core_names.get(&system.to_lowercase()))
            .cloned()
            .unwrap_or_else(|| "Default core".to_owned())
    }

    fn read_manifest_details(&self, pkg_rel: &str) -> Option<Value> {
        let pkg_root = self.packages_root.as_deref()?;
        let rel = pkg_rel.strip_prefix("Packages/").unwrap_or(pkg_rel);
        let manifest_path = Path::new(pkg_root).join(rel).join("package.json");
        let path_str = manifest_path.to_string_lossy().into_owned();
        let raw = match self.client.as_ref().and_then(|c| c.platform.package_read(&path_str).ok()) {
            Some(text) => text,
            None => std::fs::read_to_string(&manifest_path).ok()?,
        };
        serde_json::from_str(&raw).ok()
    }

    fn entry_from_package_event(&self, ev: &Value) -> Option<PackageEntry> {
        let raw_source = ev.get("package").or_else(|| ev.get("source")).and_then(Value::as_str)?;
        let pkg_rel = raw_source.strip_prefix("Packages/").unwrap_or(raw_source).to_owned();
        let key = format!("pkg:{pkg_rel}");
        let pkg_full_dir = self
            .packages_root
            .as_deref()
            .map(|r| Path::new(r).join(&pkg_rel).to_string_lossy().into_owned())
            .unwrap_or_default();
        let doc = self.read_manifest_details(&pkg_rel);
        let raw_system = ev
            .get("system")
            .and_then(Value::as_str)
            .or_else(|| doc.as_ref().and_then(|d| d.get("system")).and_then(Value::as_str))
            .unwrap_or("");
        let raw_console = ev.get("console").and_then(Value::as_str).unwrap_or("");
        let console = self.resolve_console_name(raw_console, raw_system);
        let core_name = ev
            .get("core")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| self.resolve_core_name(&console, raw_system));
        let game_rel = ev
            .get("game")
            .and_then(Value::as_str)
            .or_else(|| doc.as_ref().and_then(|d| d.get("game")).and_then(|g| g.get("path")).and_then(Value::as_str))
            .unwrap_or("")
            .to_owned();
        let game_full_path = self
            .library_root
            .as_deref()
            .filter(|_| !game_rel.is_empty())
            .map(|r| Path::new(r).join(&game_rel).to_string_lossy().into_owned())
            .unwrap_or_else(|| {
                if !pkg_full_dir.is_empty() && !game_rel.is_empty() {
                    Path::new(&pkg_full_dir).join(&game_rel).to_string_lossy().into_owned()
                } else {
                    String::new()
                }
            });
        let title = ev
            .get("title")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| doc.as_ref().and_then(|d| d.get("title")).and_then(Value::as_str).filter(|s| !s.is_empty()))
            .map(str::to_owned)
            .unwrap_or_else(|| title_of(if game_rel.is_empty() { &pkg_rel } else { &game_rel }));
        let mode = ev
            .get("mode")
            .and_then(Value::as_str)
            .or_else(|| doc.as_ref().and_then(|d| d.get("mode")).and_then(Value::as_str))
            .unwrap_or("linked")
            .to_owned();
        let state = ev.get("state").and_then(Value::as_str).unwrap_or("ok").to_owned();
        let state_words = ev.get("words").and_then(Value::as_str).unwrap_or("").to_owned();
        let folder_bytes = ev.get("size").and_then(Value::as_u64).unwrap_or(0);
        let game_bytes = ev.get("game_size").and_then(Value::as_u64).unwrap_or(0);
        let original_bytes = ev.get("original").and_then(Value::as_u64).unwrap_or(0);
        let chd_bytes = ev.get("chd").and_then(Value::as_u64).unwrap_or(0);
        let convertible = ev.get("convertible").and_then(Value::as_bool).unwrap_or(false);
        let container_type = doc
            .as_ref()
            .and_then(|d| d.get("container"))
            .and_then(|c| c.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let is_chd = container_type == "chd" || path_ext(&game_rel) == "chd" || chd_bytes > 0;
        let has_tracks = doc
            .as_ref()
            .and_then(|d| d.get("dump"))
            .and_then(|d| d.get("tracks"))
            .is_some_and(|t| !t.is_null());
        let is_disc = convertible
            || is_chd
            || has_tracks
            || ev.get("is_disc").and_then(Value::as_bool).unwrap_or(false)
            || is_disc_path(&game_rel);
        let retroarch_compat = ev.get("retroarch").and_then(Value::as_bool).unwrap_or(false);
        let identity = ev
            .get("identity")
            .and_then(Value::as_str)
            .or_else(|| doc.as_ref().and_then(|d| d.get("identity")).and_then(Value::as_str))
            .unwrap_or("original")
            .to_owned();
        let dump_ext = path_ext(if game_rel.is_empty() { &pkg_rel } else { &game_rel }).to_ascii_uppercase();
        let (dump_sha1, dump_crc32) = extract_dump_hashes(doc.as_ref(), ev);
        let (patched_size, patched_crc32) = extract_patched_info(doc.as_ref(), ev);
        let patches = extract_patches(doc.as_ref(), ev);
        let has_zip = ev.get("zip").is_some_and(|z| !z.is_null())
            || (!pkg_full_dir.is_empty() && Path::new(&format!("{pkg_full_dir}.zip")).exists());

        Some(PackageEntry {
            key,
            packaged: true,
            pkg_rel,
            pkg_full_dir,
            game_rel,
            game_full_path,
            title,
            system: raw_system.to_owned(),
            console,
            core_name,
            mode,
            state,
            state_words,
            last_run: ev.get("last_run").and_then(Value::as_str).unwrap_or("Never checked").to_owned(),
            folder_bytes,
            game_bytes,
            original_bytes,
            chd_bytes,
            convertible,
            is_chd,
            is_disc,
            has_zip,
            retroarch_compat,
            identity,
            dump_ext,
            dump_sha1,
            dump_crc32,
            patched_size,
            patched_crc32,
            patches,
        })
    }

    fn entry_from_game_event(&self, ev: &Value) -> Option<PackageEntry> {
        let game_rel = ev.get("source").and_then(Value::as_str)?.to_owned();
        let key = format!("game:{game_rel}");
        let game_full_path = self
            .library_root
            .as_deref()
            .map(|r| Path::new(r).join(&game_rel).to_string_lossy().into_owned())
            .unwrap_or_default();
        let raw_system = ev.get("system").and_then(Value::as_str).unwrap_or("");
        let raw_console = ev.get("console").and_then(Value::as_str).unwrap_or("");
        let console = self.resolve_console_name(raw_console, raw_system);
        let core_name = self.resolve_core_name(&console, raw_system);
        let title = ev
            .get("title")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| title_of(&game_rel));
        let game_bytes = ev.get("size").and_then(Value::as_u64).unwrap_or(0);
        let convertible = ev.get("convertible").and_then(Value::as_bool).unwrap_or(false);
        let is_chd = path_ext(&game_rel) == "chd";
        let is_disc = convertible
            || is_chd
            || ev.get("is_disc").and_then(Value::as_bool).unwrap_or(false)
            || is_disc_path(&game_rel);
        let dump_ext = path_ext(&game_rel).to_ascii_uppercase();

        Some(PackageEntry {
            key,
            packaged: false,
            pkg_rel: String::new(),
            pkg_full_dir: String::new(),
            game_rel,
            game_full_path,
            title,
            system: raw_system.to_owned(),
            console,
            core_name,
            mode: "unpackaged".to_owned(),
            state: "unpackaged".to_owned(),
            state_words: String::new(),
            last_run: "Never checked".to_owned(),
            folder_bytes: 0,
            game_bytes,
            original_bytes: 0,
            chd_bytes: 0,
            convertible,
            is_chd,
            is_disc,
            has_zip: false,
            retroarch_compat: false,
            identity: "original".to_owned(),
            dump_ext,
            dump_sha1: String::new(),
            dump_crc32: String::new(),
            patched_size: 0,
            patched_crc32: String::new(),
            patches: Vec::new(),
        })
    }

    pub fn console_choices(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for e in &self.entries {
            if !e.console.is_empty() {
                set.insert(e.console.clone());
            }
        }
        let mut out = vec!["All consoles".to_owned()];
        out.extend(set);
        out
    }

    pub(super) fn matches_filter(entry: &PackageEntry, filter_key: &str) -> bool {
        match filter_key {
            "packaged" => entry.packaged,
            "unpackaged" | "loose" => !entry.packaged,
            "convertible" => entry.convertible,
            "patched" => entry.packaged && !entry.patches.is_empty(),
            "linked" => entry.packaged && entry.mode == "linked",
            "self" => entry.packaged && entry.mode == "self-contained",
            "zip" => entry.has_zip,
            "needs_check" => entry.needs_check(),
            _ => true,
        }
    }

    pub(super) fn matches_scope_and_search(&self, entry: &PackageEntry) -> bool {
        if self.console_scope != "All consoles" && entry.console != self.console_scope {
            return false;
        }
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        entry.title.to_lowercase().contains(&q)
            || entry.console.to_lowercase().contains(&q)
            || entry.game_rel.to_lowercase().contains(&q)
            || entry.pkg_rel.to_lowercase().contains(&q)
    }

    pub fn filtered_entries(&self) -> Vec<&PackageEntry> {
        self.entries
            .iter()
            .filter(|e| self.matches_scope_and_search(e) && Self::matches_filter(e, &self.active_filter))
            .collect()
    }

    pub fn focused_entry(&self) -> Option<&PackageEntry> {
        let shown = self.filtered_entries();
        self.focused_key
            .as_deref()
            .and_then(|k| shown.iter().copied().find(|e| e.key == k))
            .or_else(|| shown.first().copied())
    }

    pub fn layers_entries(&self) -> Vec<&PackageEntry> {
        self.entries
            .iter()
            .filter(|e| e.packaged && !e.is_disc && (!e.patches.is_empty() || Some(e.key.as_str()) == self.layers_key.as_deref()))
            .collect()
    }

    pub fn active_layers_entry(&self) -> Option<&PackageEntry> {
        let shown = self.layers_entries();
        self.layers_key
            .as_deref()
            .and_then(|k| shown.iter().copied().find(|e| e.key == k))
            .or_else(|| shown.first().copied())
    }

    pub fn active_page_entry(&self) -> Option<&PackageEntry> {
        self.page_key
            .as_deref()
            .and_then(|k| self.entries.iter().find(|e| e.key == k))
            .or_else(|| self.focused_entry())
    }

    pub fn ensure_selections(&mut self) {
        let consoles = self.console_choices();
        if !consoles.contains(&self.console_scope) {
            self.console_scope = "All consoles".to_owned();
        }
        let shown_keys: Vec<String> = self.filtered_entries().into_iter().map(|e| e.key.clone()).collect();
        if let Some(ref k) = self.focused_key {
            if !shown_keys.contains(k) {
                self.focused_key = shown_keys.first().cloned();
            }
        } else {
            self.focused_key = shown_keys.first().cloned();
        }
        if self.page_key.as_ref().is_some_and(|pk| !self.entries.iter().any(|e| &e.key == pk)) {
            self.page_key = self.focused_key.clone();
        }
        let layers_keys: Vec<String> = self.layers_entries().into_iter().map(|e| e.key.clone()).collect();
        if self.layers_key.as_ref().is_none_or(|lk| !layers_keys.contains(lk)) {
            self.layers_key = layers_keys.first().cloned();
        }
        self.clamp_stack_focus();
        self.clamp_page_focus();
    }

    pub(super) fn clamp_stack_focus(&mut self) {
        let count = self.active_layers_entry().map_or(0, |e| e.patches.len() + 1);
        if count == 0 {
            self.focused_stack_idx = 0;
        } else {
            self.focused_stack_idx = self.focused_stack_idx.min(count - 1);
        }
    }

    pub(super) fn clamp_page_focus(&mut self) {
        let len = self.page_actions_for_active().len();
        if len == 0 {
            self.focused_page_action_idx = 0;
        } else {
            self.focused_page_action_idx = self.focused_page_action_idx.min(len - 1);
        }
    }
}

fn extract_dump_hashes(doc: Option<&Value>, ev: &Value) -> (String, String) {
    let file_obj = doc
        .and_then(|d| d.get("dump"))
        .and_then(|d| d.get("file"))
        .or_else(|| doc.and_then(|d| d.get("dump")).and_then(|d| d.get("sheet")));
    let sha1 = file_obj
        .and_then(|f| f.get("sha1"))
        .and_then(Value::as_str)
        .or_else(|| ev.get("dump_sha1").and_then(Value::as_str))
        .unwrap_or("")
        .to_owned();
    let crc32 = file_obj
        .and_then(|f| f.get("crc32"))
        .and_then(Value::as_str)
        .or_else(|| ev.get("dump_crc32").and_then(Value::as_str))
        .unwrap_or("")
        .to_ascii_uppercase();
    (sha1, crc32)
}

fn extract_patched_info(doc: Option<&Value>, ev: &Value) -> (u64, String) {
    let patched = doc.and_then(|d| d.get("patched"));
    let size = patched
        .and_then(|p| p.get("size"))
        .and_then(Value::as_u64)
        .or_else(|| ev.get("patched_size").and_then(Value::as_u64))
        .unwrap_or(0);
    let crc32 = patched
        .and_then(|p| p.get("crc32"))
        .and_then(Value::as_str)
        .or_else(|| ev.get("patched_crc32").and_then(Value::as_str))
        .unwrap_or("")
        .to_ascii_uppercase();
    (size, crc32)
}

fn parse_patch_object(index: usize, p: &Value, default_to_file: bool) -> PatchLayer {
    let file = p.get("file").and_then(Value::as_str).unwrap_or("").to_owned();
    let name = p
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(if default_to_file { &file } else { "" })
        .to_owned();
    PatchLayer {
        index,
        format: p.get("format").and_then(Value::as_str).map(str::to_owned).unwrap_or_else(|| path_ext(&file)),
        file,
        name,
        sha1: p.get("sha1").and_then(Value::as_str).unwrap_or("").to_owned(),
        source_crc32: p.get("source_crc32").and_then(Value::as_str).map(|s| s.to_ascii_uppercase()),
        target_crc32: p.get("target_crc32").and_then(Value::as_str).map(|s| s.to_ascii_uppercase()),
        source_sha1: p.get("source_sha1").and_then(Value::as_str).map(str::to_owned),
    }
}

fn extract_patches(doc: Option<&Value>, ev: &Value) -> Vec<PatchLayer> {
    if let Some(arr) = doc.and_then(|d| d.get("patches")).and_then(Value::as_array) {
        return arr.iter().enumerate().map(|(i, p)| parse_patch_object(i + 1, p, false)).collect();
    }
    ev.get("patches")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, p)| match p.as_str() {
            Some(s) => PatchLayer {
                index: i + 1,
                file: s.to_owned(),
                name: s.to_owned(),
                format: path_ext(s),
                ..PatchLayer::default()
            },
            None => parse_patch_object(i + 1, p, true),
        })
        .collect()
}

fn sort_entries(entries: &mut [PackageEntry]) {
    entries.sort_by(|a, b| {
        a.console
            .to_lowercase()
            .cmp(&b.console.to_lowercase())
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            .then_with(|| a.key.cmp(&b.key))
    });
}

fn path_ext(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_disc_path(path: &str) -> bool {
    let ext = path_ext(path);
    DISC_EXTENSIONS.contains(&ext.as_str())
}

fn format_run_outcome(op: &str, state: &str, words: &str) -> String {
    if words.is_empty() {
        format!("{op}: {}", title_case_word(state))
    } else {
        format!("{op}: {} — {words}", title_case_word(state))
    }
}
