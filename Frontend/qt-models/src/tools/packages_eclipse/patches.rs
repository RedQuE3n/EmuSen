// Soft-patch staging, removal, identity toggling, and multi-step patch reorder state machine.

use super::*;
use crate::question::confirm;

impl EclipsePackages {
    pub fn page_actions_for(entry: &PackageEntry) -> Vec<Value> {
        let mut actions = Vec::new();
        if entry.packaged {
            // AUDIT.md:180: omit Make Package on already-packaged games.
            if !entry.is_disc {
                actions.push(json!({
                    "key": "layers",
                    "label": "Soft patches",
                    "value": format!("{}", entry.patches.len()),
                    "opens": true,
                    "steps": false,
                    "enabled": true,
                }));
                for (i, p) in entry.patches.iter().enumerate() {
                    let name = if p.name.is_empty() { &p.file } else { &p.name };
                    actions.push(json!({
                        "key": format!("rm-patch:{i}"),
                        "label": format!("{}. {} ({})", i + 1, name, p.format.to_ascii_uppercase()),
                        "value": "Remove",
                        "opens": false,
                        "steps": false,
                        "enabled": true,
                    }));
                }
                actions.push(json!({
                    "key": "add-patch",
                    "label": "Add a patch",
                    "value": "…",
                    "opens": true,
                    "steps": false,
                    "enabled": true,
                }));
                if !entry.patches.is_empty() {
                    let id_label = if entry.identity == "patched" { "Scrape as Patched" } else { "Scrape as Original" };
                    actions.push(json!({
                        "key": "identity",
                        "label": "Scraped as",
                        "value": id_label,
                        "opens": false,
                        "steps": true,
                        "enabled": true,
                    }));
                }
            }
            if entry.mode == "linked" {
                actions.push(json!({
                    "key": "make-self",
                    "label": "Make self-contained",
                    "value": "Copy game in",
                    "opens": false,
                    "steps": false,
                    "enabled": true,
                }));
            }
            if entry.mode == "self-contained" {
                actions.push(json!({
                    "key": "zip",
                    "label": "Write portable .zip",
                    "value": if entry.has_zip { "Refresh" } else { "Create" },
                    "opens": false,
                    "steps": false,
                    "enabled": true,
                }));
            }
            if entry.convertible {
                actions.push(json!({
                    "key": "convert",
                    "label": "Convert to CHD",
                    "value": "Compress disc",
                    "opens": false,
                    "steps": false,
                    "enabled": true,
                }));
            }
            actions.push(json!({
                "key": "check",
                "label": "Check Package",
                "value": "Verify hashes",
                "opens": false,
                "steps": false,
                "enabled": true,
            }));
            actions.push(json!({
                "key": "migrate",
                "label": "Stores",
                "value": "Copy Saves and Art In",
                "opens": false,
                "steps": false,
                "enabled": true,
            }));
            actions.push(json!({
                "key": "open-folder",
                "label": "Open Folder",
                "value": format!("Packages/{}", entry.pkg_rel),
                "opens": true,
                "steps": false,
                "enabled": entry.open_folder_target().is_some(),
            }));
        } else {
            actions.push(json!({
                "key": "make-linked",
                "label": "Make linked package",
                "value": "Manifest & saves only",
                "opens": false,
                "steps": false,
                "enabled": true,
            }));
            actions.push(json!({
                "key": "make-self",
                "label": "Make self-contained",
                "value": "Copy game into Packages/",
                "opens": false,
                "steps": false,
                "enabled": true,
            }));
            if entry.convertible {
                actions.push(json!({
                    "key": "convert",
                    "label": "Convert to CHD",
                    "value": "Compress disc",
                    "opens": false,
                    "steps": false,
                    "enabled": true,
                }));
            }
            let dir_hint = Path::new(&entry.game_rel)
                .parent()
                .map(|p| format!("~/{}", p.to_string_lossy()))
                .unwrap_or_else(|| "~".to_owned());
            actions.push(json!({
                "key": "open-folder",
                "label": "Open Folder",
                "value": dir_hint,
                "opens": true,
                "steps": false,
                "enabled": entry.open_folder_target().is_some(),
            }));
        }
        actions
    }

    pub(super) fn page_actions_for_active(&self) -> Vec<Value> {
        self.active_page_entry().map(Self::page_actions_for).unwrap_or_default()
    }

    fn focused_patch_in_layers(&self) -> Option<(PackageEntry, PatchLayer)> {
        let entry = self.active_layers_entry()?.clone();
        if entry.patches.is_empty() || self.focused_stack_idx >= entry.patches.len() {
            return None;
        }
        let manifest_idx = entry.patches.len() - 1 - self.focused_stack_idx;
        let patch = entry.patches.get(manifest_idx)?.clone();
        Some((entry, patch))
    }

    pub(super) fn begin_add_patch_from_layers(&mut self) -> Effect {
        let Some(entry) = self.active_layers_entry().cloned() else { return Effect::Done };
        if !entry.packaged || entry.is_disc {
            return Effect::Done;
        }
        self.begin_add_patch_for(&entry)
    }

    pub(super) fn begin_add_patch_for(&mut self, entry: &PackageEntry) -> Effect {
        self.pending_patch_target = Some((entry.key.clone(), entry.pkg_rel.clone()));
        self.dialog_folder = entry
            .pkg_full_dir
            .clone()
            .chars()
            .collect::<String>();
        if self.dialog_folder.is_empty() {
            self.dialog_folder = self.library_root.clone().unwrap_or_default();
        }
        Effect::Host(CHOOSE_PATCH_FILE.to_owned())
    }

    pub fn supply_patch_file(&mut self, file_path: &str) {
        let Some((entry_key, pkg_rel)) = self.pending_patch_target.take() else { return };
        if file_path.is_empty() {
            return;
        }
        self.pending_execs.push(PendingExec {
            op_name: "Add patch".to_owned(),
            entry_key,
            request: json!({ "op": "pkg-patch-add", "paths": [pkg_rel], "patch": file_path }),
            changes_library: true,
            is_scan: false,
            batch_key: None,
        });
    }

    pub fn cancel_patch_file(&mut self) {
        self.pending_patch_target = None;
    }

    pub(super) fn confirm_remove_patch(&mut self, entry: &PackageEntry, patch: &PatchLayer, recheck_note: bool) -> Effect {
        let label = if patch.name.is_empty() { patch.file.clone() } else { patch.name.clone() };
        self.pending_remove_patch = Some(PendingRemovePatch {
            entry_key: entry.key.clone(),
            pkg_rel: entry.pkg_rel.clone(),
            one_based_index: patch.index,
            patch_title: label.clone(),
        });
        let lead = format!("Remove {label} from {}?", entry.title);
        let q = if recheck_note {
            confirm("Remove soft patch?", &[&lead, "The remaining patches will be re-checked."])
        } else {
            confirm("Remove soft patch?", &[&lead])
        };
        Effect::Ask(q, ASK_REMOVE_PATCH.to_owned())
    }

    pub(super) fn ask_remove_focused_patch(&mut self) -> Effect {
        let Some((entry, patch)) = self.focused_patch_in_layers() else {
            return Effect::Done;
        };
        self.confirm_remove_patch(&entry, &patch, true)
    }

    pub(super) fn toggle_layers_identity(&mut self) -> Effect {
        let Some(entry) = self.active_layers_entry().cloned() else { return Effect::Done };
        self.enqueue_identity(&entry);
        Effect::Done
    }

    pub(super) fn toggle_page_identity(&mut self) -> Effect {
        let Some(entry) = self.active_page_entry().cloned() else { return Effect::Done };
        self.enqueue_identity(&entry);
        Effect::Done
    }

    pub(super) fn enqueue_identity(&mut self, entry: &PackageEntry) {
        if !entry.packaged || entry.patches.is_empty() {
            return;
        }
        let next = if entry.identity == "patched" { "original" } else { "patched" };
        self.pending_execs.push(PendingExec {
            op_name: "Set identity".to_owned(),
            entry_key: entry.key.clone(),
            request: json!({ "op": "pkg-identity", "paths": [entry.pkg_rel], "identity": next }),
            changes_library: true,
            is_scan: false,
            batch_key: None,
        });
    }

    pub(super) fn verify_layers_package(&mut self) -> Effect {
        let Some(entry) = self.active_layers_entry().cloned() else { return Effect::Done };
        let target = entry.job_target(JobKind::Check);
        self.pending_execs.push(PendingExec {
            op_name: JobKind::Check.title().to_owned(),
            entry_key: entry.key,
            request: JobKind::Check.request(&target),
            changes_library: true,
            is_scan: false,
            batch_key: None,
        });
        Effect::Done
    }

    pub(super) fn activate_layers_action(&mut self, idx: usize) -> Effect {
        match idx {
            0 => self.begin_add_patch_from_layers(),
            1 => self.ask_remove_focused_patch(),
            2 => self.toggle_layers_identity(),
            3 => self.verify_layers_package(),
            _ => Effect::Done,
        }
    }

    pub(super) fn start_reorder_focused(&mut self, delta: i32) -> Effect {
        if self.reorder.is_some() {
            return Effect::Done;
        }
        let Some((entry, patch)) = self.focused_patch_in_layers() else { return Effect::Done };
        let n = entry.patches.len();
        if n < 2 {
            return Effect::Done;
        }
        let cur_idx = patch.index - 1;
        let next_idx = if delta > 0 {
            if cur_idx + 1 >= n { return Effect::Done; }
            cur_idx + 1
        } else {
            if cur_idx == 0 { return Effect::Done; }
            cur_idx - 1
        };
        let low = cur_idx.min(next_idx);
        let Ok(staged_dir) = create_staging_dir() else {
            return Effect::Ask(notice_question("Could not reorder patches", &["Temporary folder could not be created."]), ASK_INFO.to_owned());
        };
        let mut original_paths = Vec::new();
        for p in &entry.patches[low..] {
            let src = Path::new(&entry.pkg_full_dir).join(&p.file);
            let preferred = if p.name.is_empty() { &p.file } else { &p.name };
            let dest = unique_staged_path(&staged_dir, preferred);
            if std::fs::copy(&src, &dest).is_err() {
                let _ = std::fs::remove_dir_all(&staged_dir);
                return Effect::Ask(
                    notice_question("Could not reorder patches", &[&format!("Could not read patch file {}.", p.file)]),
                    ASK_INFO.to_owned(),
                );
            }
            original_paths.push(dest);
        }
        let mut desired_paths = original_paths.clone();
        desired_paths.swap(0, 1);
        let new_manifest_idx = next_idx;
        self.focused_stack_idx = n - 1 - new_manifest_idx;
        self.reorder = Some(ReorderRun {
            entry_key: entry.key,
            pkg_rel: entry.pkg_rel,
            low,
            staged_dir,
            desired_paths,
            original_paths,
            phase: ReorderPhase::Removing { remaining_index: n },
            error_words: None,
        });
        Effect::Done
    }

    pub(super) fn next_reorder_exec(&mut self) -> Option<PendingExec> {
        let run = self.reorder.as_ref()?;
        match &run.phase {
            ReorderPhase::Removing { remaining_index } | ReorderPhase::RollingClean { remaining_index } => {
                if *remaining_index <= run.low {
                    return None;
                }
                Some(PendingExec {
                    op_name: "Reorder remove".to_owned(),
                    entry_key: run.entry_key.clone(),
                    request: json!({ "op": "pkg-patch-rm", "paths": [run.pkg_rel], "index": *remaining_index }),
                    changes_library: true,
                    is_scan: false,
                    batch_key: None,
                })
            }
            ReorderPhase::Adding { next_pos } => {
                let path = run.desired_paths.get(*next_pos)?;
                Some(PendingExec {
                    op_name: "Reorder add".to_owned(),
                    entry_key: run.entry_key.clone(),
                    request: json!({ "op": "pkg-patch-add", "paths": [run.pkg_rel], "patch": path.to_string_lossy() }),
                    changes_library: true,
                    is_scan: false,
                    batch_key: None,
                })
            }
            ReorderPhase::RollingRestore { next_pos } => {
                let path = run.original_paths.get(*next_pos)?;
                Some(PendingExec {
                    op_name: "Rollback add".to_owned(),
                    entry_key: run.entry_key.clone(),
                    request: json!({ "op": "pkg-patch-add", "paths": [run.pkg_rel], "patch": path.to_string_lossy() }),
                    changes_library: true,
                    is_scan: false,
                    batch_key: None,
                })
            }
        }
    }
}

pub(super) fn advance_reorder(run: &mut ReorderRun, err: Option<String>) -> Option<Question> {
    match &mut run.phase {
        ReorderPhase::Removing { remaining_index } => {
            if let Some(w) = err {
                return Some(notice_question("Could not reorder patches", &[&w]));
            }
            if *remaining_index > run.low + 1 {
                *remaining_index -= 1;
            } else {
                run.phase = ReorderPhase::Adding { next_pos: 0 };
            }
            None
        }
        ReorderPhase::Adding { next_pos } => {
            if let Some(w) = err {
                run.error_words = Some(w);
                let added_count = *next_pos;
                if added_count > 0 {
                    run.phase = ReorderPhase::RollingClean { remaining_index: run.low + added_count };
                } else {
                    run.phase = ReorderPhase::RollingRestore { next_pos: 0 };
                }
                return None;
            }
            *next_pos += 1;
            None
        }
        ReorderPhase::RollingClean { remaining_index } => {
            if *remaining_index > run.low + 1 {
                *remaining_index -= 1;
            } else {
                run.phase = ReorderPhase::RollingRestore { next_pos: 0 };
            }
            None
        }
        ReorderPhase::RollingRestore { next_pos } => {
            *next_pos += 1;
            None
        }
    }
}

fn create_staging_dir() -> std::io::Result<PathBuf> {
    let base = std::env::temp_dir().join(format!("emusen-reorder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base)?;
    Ok(base)
}

fn unique_staged_path(dir: &Path, filename: &str) -> PathBuf {
    let clean = Path::new(filename).file_name().unwrap_or_default().to_string_lossy().into_owned();
    let candidate = dir.join(&clean);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(&clean).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = Path::new(&clean).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for k in 2..1000 {
        let next = dir.join(format!("{stem} ({k}){ext}"));
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{clean}.tmp"))
}
