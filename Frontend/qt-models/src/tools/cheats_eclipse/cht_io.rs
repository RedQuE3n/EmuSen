// .cht file import/export, database browse preview, and browse overlay projection.

use super::*;
use super::codec::{load_cht_entries_res, parse_writes, resolve_game_cheats, write_sig};
use super::mutations::{push_enabled_cheat, take_or_open_list};
use super::projection::grouped;
use crate::clients::ClientSource;
use crate::tools::{FileDialogSpec, CHEATS_LOAD_CHT_FILE, CHEATS_SAVE_CHT_FILE};
use emusen_platform_client::Platform;
use serde_json::json;
use std::path::Path;

const BROWSE_FILE_WINDOW: usize = 150;

fn browse_file_window(total: usize, cursor: usize) -> (usize, usize) {
    if total <= BROWSE_FILE_WINDOW {
        return (0, total);
    }
    let half = BROWSE_FILE_WINDOW / 2;
    let start = cursor.min(total - 1).saturating_sub(half).min(total - BROWSE_FILE_WINDOW);
    (start, start + BROWSE_FILE_WINDOW)
}

impl State {
    pub fn file_dialog_spec(&self, host_action: &str) -> Option<FileDialogSpec> {
        let read = self.read.as_ref()?;
        let game = self.current_game()?;
        let folder = if !read.directory.is_empty() && Path::new(&read.directory).is_dir() {
            read.directory.clone()
        } else {
            String::new()
        };
        let filters = vec!["Libretro cheat files (*.cht)".to_owned(), "All files (*)".to_owned()];
        match host_action {
            CHEATS_SAVE_CHT_FILE => Some(FileDialogSpec {
                title: format!("Export .cht for {}", game.title),
                folder,
                filters,
                save_mode: true,
                default_suffix: "cht".to_owned(),
            }),
            CHEATS_LOAD_CHT_FILE => Some(FileDialogSpec {
                title: format!("Load .cht file for {}", game.title),
                folder,
                filters,
                save_mode: false,
                default_suffix: String::new(),
            }),
            _ => None,
        }
    }

    pub fn file_chosen(&mut self, platform: &Platform, host_action: &str, path: Option<&str>) {
        let Some(raw_path) = path.map(str::trim).filter(|p| !p.is_empty()) else { return };
        match host_action {
            CHEATS_SAVE_CHT_FILE => self.export_cht_to(platform, raw_path),
            CHEATS_LOAD_CHT_FILE => self.load_cht_from(platform, raw_path),
            _ => {}
        }
    }

    fn export_cht_to(&mut self, platform: &Platform, raw_path: &str) {
        let Some(game) = self.current_game() else { return };
        let entries: Vec<Value> = game.list.as_ref().map(|l| l.entries().to_vec()).unwrap_or_default();
        let req = match entries_to_cht_write_request(&entries) {
            Ok(r) => r,
            Err(why) => {
                self.status_note = format!("Could not prepare .cht export: {why}");
                return;
            }
        };
        let cht_text = match platform.cheats_write(&req) {
            Ok(text) => text,
            Err(why) => {
                self.status_note = format!("Could not build .cht file: {why}");
                return;
            }
        };
        let target = if Path::new(raw_path).extension().is_none() {
            format!("{raw_path}.cht")
        } else {
            raw_path.to_owned()
        };
        let target_path = Path::new(&target);
        if let Some(parent) = target_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp_path = target_path.with_extension("cht.tmp");
        let write_res = std::fs::write(&tmp_path, cht_text.as_bytes())
            .and_then(|()| std::fs::rename(&tmp_path, target_path))
            .or_else(|_| {
                let _ = std::fs::remove_file(&tmp_path);
                std::fs::write(target_path, cht_text.as_bytes())
            });
        match write_res {
            Ok(()) => {
                let mut saved_path = None;
                if let Some(game) = self.current_game_mut() {
                    if let Some(list) = game.list.as_ref() {
                        if let Err(why) = list.save(platform) {
                            self.status_note = format!("Exported .cht, but could not save cheat list: {why}");
                            return;
                        }
                        game.committed_file = list.file.clone();
                        saved_path = Some(game.path.clone());
                    }
                }
                if let Some(path) = saved_path {
                    self.cheats_dirty_for = Some(path);
                }
                let filename = target_path.file_name().and_then(|s| s.to_str()).unwrap_or(&target);
                self.status_note = format!("Saved list & exported {} cheat(s) to {filename}.", entries.len());
            }
            Err(why) => self.status_note = format!("Could not write .cht file: {why}"),
        }
    }

    fn load_cht_from(&mut self, platform: &Platform, raw_path: &str) {
        let Some(game_console_id) = self.current_game().map(|g| g.console_id.clone()) else { return };
        let Some(game_console_name) = self.current_game().map(|g| g.console_name.clone()) else { return };
        let parsed = match platform.cheats_parse(&json!({ "path": raw_path, "system": game_console_id })) {
            Ok(v) => v,
            Err(why) => {
                self.status_note = format!("Could not parse .cht file: {why}");
                return;
            }
        };
        let skipped = parsed["skipped"].as_u64().unwrap_or(0) + parsed["left_out"].as_u64().unwrap_or(0);
        let parsed_entries = parsed["file"]["Cheats"].as_array().cloned().unwrap_or_default();
        let filename = Path::new(raw_path).file_name().and_then(|s| s.to_str()).unwrap_or(raw_path).to_owned();
        let Some(game) = self.current_game_mut() else { return };
        let mut list = match take_or_open_list(game, platform) {
            Ok(l) => l,
            Err(why) => {
                self.status_note = why;
                return;
            }
        };
        let mut existing_sigs: Vec<(bool, Vec<(String, u32, u32, i32)>)> = list.entries().iter().map(|e| write_sig(e, &parse_writes(e))).collect();
        let mut added = 0usize;
        let mut last_idx = None;
        for entry in parsed_entries {
            let sig = write_sig(&entry, &parse_writes(&entry));
            if existing_sigs.iter().any(|s| *s == sig) {
                continue;
            }
            existing_sigs.push(sig);
            if let Some(arr) = list.file.get_mut("Cheats").and_then(Value::as_array_mut) {
                arr.push(entry);
                last_idx = Some(arr.len() - 1);
            } else {
                list.file = json!({ "Cheats": [entry] });
                last_idx = Some(0);
            }
            added += 1;
        }
        game.list = Some(list);
        if let Some(idx) = last_idx {
            self.focused_orig_index = Some(idx);
        }
        self.status_note = if added > 0 {
            let skip_note = if skipped > 0 { format!(" ({skipped} unsupported skipped)") } else { String::new() };
            format!("Loaded {added} cheat(s) from {filename}{skip_note} \u{00B7} Press Apply to commit.")
        } else if skipped > 0 {
            format!("No codes in {filename} could be decoded for {game_console_name} ({skipped} skipped).")
        } else {
            format!("All cheats in {filename} are already in your list.")
        };
        self.clamp_focus();
    }

    pub(super) fn clear_browse_preview(&mut self) {
        self.browse_loaded_path.clear();
        self.browse_entries.clear();
        self.browse_checked.clear();
        self.browse_import_note.clear();
        self.browse_import_error = false;
        self.browse_cursor = 0;
    }

    pub fn open_browse(&mut self) {
        let (games_empty, cur_db_path, cur_entries) = {
            let Some(read) = self.read.as_ref() else { return };
            let cur = read.games.get(self.selected_game);
            let has_local_cht = cur.is_some_and(|g| !g.cht_entries.is_empty());
            if read.db_entries.is_empty() && !has_local_cht {
                return;
            }
            (
                read.games.is_empty(),
                cur.and_then(|g| g.db_file.as_ref().map(|(_, _, p)| p.clone())),
                cur.map(|g| g.cht_entries.clone()).unwrap_or_default(),
            )
        };
        self.browse_open = true;
        self.browse_typing = false;
        self.browse_mode_cursor = 0;
        self.browse_sys_cursor = 0;
        self.browse_system.clear();
        self.browse_matched_only = false;
        self.browse_query.clear();
        self.clear_browse_preview();
        self.browse_target_game_idx = if games_empty { None } else { Some(self.selected_game) };
        let visible = self.browse_visible_indices();
        if let Some(cur_path) = cur_db_path {
            let file_idx = self.read.as_ref().and_then(|r| r.db_entries.iter().position(|(_, _, p)| *p == cur_path));
            self.browse_file_idx = file_idx;
            self.browse_file_cursor = file_idx.and_then(|i| visible.iter().position(|&v| v == i)).unwrap_or(0);
            self.browse_entries = cur_entries;
            self.browse_loaded_path = cur_path;
            self.browse_zone = if self.browse_entries.is_empty() { BrowseZone::Files } else { BrowseZone::Entries };
        } else {
            self.browse_file_idx = visible.first().copied();
            self.browse_file_cursor = 0;
            self.browse_zone = BrowseZone::Files;
        }
        self.browse_checked = (0..self.browse_entries.len()).collect();
    }

    pub fn ensure_browse_preview(&mut self, source: &ClientSource) {
        if !self.browse_open {
            return;
        }
        let Some(read) = self.read.as_ref() else {
            self.clear_browse_preview();
            return;
        };
        let Some(idx) = self.browse_file_idx else {
            self.clear_browse_preview();
            return;
        };
        let Some((sys_folder, _, cht_path)) = read.db_entries.get(idx).cloned() else {
            self.clear_browse_preview();
            return;
        };
        if self.browse_loaded_path == cht_path {
            return;
        }
        let cur_game = read.games.get(self.selected_game);
        let console_id = read
            .db_systems
            .iter()
            .find(|s| s.folder.eq_ignore_ascii_case(&sys_folder))
            .map(|s| s.console_id.clone())
            .filter(|id| !id.is_empty())
            .or_else(|| cur_game.map(|g| g.console_id.clone()))
            .unwrap_or_default();
        self.browse_target_game_idx = if let Some(matched) = read.db_game_matches.get(idx).copied().flatten() {
            Some(matched)
        } else if !console_id.is_empty() {
            read.games.iter().position(|g| g.console_id == console_id)
        } else {
            None
        };
        if let Some(g) = cur_game.filter(|g| g.db_file.as_ref().is_some_and(|(_, _, p)| *p == cht_path) && g.cht_loaded) {
            self.browse_entries = g.cht_entries.clone();
            self.browse_loaded_path = cht_path;
            self.browse_checked = (0..self.browse_entries.len()).collect();
            self.browse_import_note.clear();
            self.browse_import_error = false;
            self.browse_cursor = 0;
            return;
        }
        match load_cht_entries_res(&source.platform, &source.runtime, &console_id, &cht_path, &read.codecs) {
            Ok(entries) => {
                self.browse_entries = entries;
                self.browse_loaded_path = cht_path;
                self.browse_checked = (0..self.browse_entries.len()).collect();
                self.browse_import_note.clear();
                self.browse_import_error = false;
                self.browse_cursor = 0;
            }
            Err(why) => {
                self.clear_browse_preview();
                self.browse_loaded_path = cht_path;
                self.browse_import_note = why;
                self.browse_import_error = true;
            }
        }
    }

    pub fn browse_visible_indices(&self) -> Vec<usize> {
        let Some(read) = self.read.as_ref() else { return Vec::new() };
        let q = self.browse_query.trim();
        let ql = q.to_ascii_lowercase();
        if self.browse_matched_only || read.db.is_none() {
            return (0..read.db_entries.len())
                .filter(|&i| {
                    let (sys, game, _) = &read.db_entries[i];
                    (!self.browse_matched_only || read.db_game_matches.get(i).and_then(|m| *m).is_some())
                        && (self.browse_system.is_empty() || sys.eq_ignore_ascii_case(&self.browse_system))
                        && (ql.is_empty() || game.to_ascii_lowercase().contains(&ql))
                })
                .collect();
        }
        let handle = read.db.as_ref().unwrap();
        let query_res = if !q.is_empty() && self.browse_system.is_empty() {
            handle.0.query(&json!({ "op": "find", "text": q, "limit": 2000 }))
        } else if !self.browse_system.is_empty() {
            let mut req = json!({ "op": "games", "system": self.browse_system });
            if !q.is_empty() {
                req["filter"] = json!(q);
            }
            handle.0.query(&req)
        } else {
            return (0..read.db_entries.len()).collect();
        };
        match query_res {
            Ok(v) => serde_json::from_value(v).unwrap_or_default(),
            Err(_) => (0..read.db_entries.len())
                .filter(|&i| {
                    let (sys, game, _) = &read.db_entries[i];
                    (self.browse_system.is_empty() || sys.eq_ignore_ascii_case(&self.browse_system))
                        && (ql.is_empty() || game.to_ascii_lowercase().contains(&ql))
                })
                .collect(),
        }
    }

    pub fn import_cht_entry(&mut self, platform: &Platform, cht_idx: usize) {
        let Some(cht) = self.browse_entries.get(cht_idx).cloned() else { return };
        let Some(target_idx) = self.browse_target_game_idx else {
            self.browse_import_note = "No matching library game to import into.".to_owned();
            self.browse_import_error = true;
            return;
        };
        let Some(game) = self.read.as_mut().and_then(|r| r.games.get_mut(target_idx)) else {
            self.browse_import_note = "No matching library game to import into.".to_owned();
            self.browse_import_error = true;
            return;
        };
        let target_title = game.title.clone();
        let resolved = resolve_game_cheats(game);
        let cht_writes = parse_writes(&cht.entry);
        let cht_sig = write_sig(&cht.entry, &cht_writes);
        if let Some(existing) = resolved.iter().find(|r| {
            game.list.as_ref().is_some_and(|l| write_sig(&l.entries()[r.orig_index], &r.writes) == cht_sig)
                || r.name.eq_ignore_ascii_case(&cht.description)
        }) {
            let idx = existing.orig_index;
            let path = game.path.clone();
            self.selected_game = target_idx;
            self.selected_game_path = path;
            self.toggle_cheat(platform, idx);
            self.browse_import_note = format!("Already in {target_title}; staged toggle \u{00B7} Press Apply to commit.");
            self.browse_import_error = false;
            return;
        }
        let mut list = match take_or_open_list(game, platform) {
            Ok(l) => l,
            Err(why) => {
                self.browse_import_note = why;
                self.browse_import_error = true;
                return;
            }
        };
        let new_idx = push_enabled_cheat(&mut list, cht.entry);
        let path = game.path.clone();
        game.list = Some(list);
        self.selected_game = target_idx;
        self.selected_game_path = path;
        self.focused_orig_index = Some(new_idx);
        self.browse_import_note = format!("Imported 1 cheat into {target_title} \u{00B7} Press Apply to commit.");
        self.browse_import_error = false;
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub fn import_browse_entries(&mut self, platform: &Platform, selected_only: bool) {
        if self.browse_entries.is_empty() {
            return;
        }
        if selected_only && self.browse_checked.is_empty() {
            self.browse_import_note = "Select at least one cheat to import.".to_owned();
            self.browse_import_error = true;
            return;
        }
        let Some(target_idx) = self.browse_target_game_idx else {
            self.browse_import_note = "No matching library game to import into.".to_owned();
            self.browse_import_error = true;
            return;
        };
        let entries = self.browse_entries.clone();
        let Some(game) = self.read.as_mut().and_then(|r| r.games.get_mut(target_idx)) else {
            self.browse_import_note = "No matching library game to import into.".to_owned();
            self.browse_import_error = true;
            return;
        };
        let mut list = match take_or_open_list(game, platform) {
            Ok(l) => l,
            Err(why) => {
                self.browse_import_note = why;
                self.browse_import_error = true;
                return;
            }
        };
        let mut existing_sigs: Vec<((bool, Vec<(String, u32, u32, i32)>), String)> = list
            .entries()
            .iter()
            .map(|e| (write_sig(e, &parse_writes(e)), e["Description"].as_str().unwrap_or_default().to_ascii_lowercase()))
            .collect();
        let mut added = 0usize;
        for (i, cht) in entries.into_iter().enumerate() {
            if selected_only && !self.browse_checked.contains(&i) {
                continue;
            }
            let sig = write_sig(&cht.entry, &parse_writes(&cht.entry));
            let desc_l = cht.description.trim().to_ascii_lowercase();
            if existing_sigs.iter().any(|(s, d)| *s == sig || *d == desc_l) {
                continue;
            }
            existing_sigs.push((sig, desc_l));
            let _ = push_enabled_cheat(&mut list, cht.entry);
            added += 1;
        }
        let path = game.path.clone();
        let title = game.title.clone();
        game.list = Some(list);
        self.selected_game = target_idx;
        self.selected_game_path = path;
        self.browse_import_note = if added == 0 {
            format!("All selected cheats already in {title}.")
        } else {
            format!("Imported {} into {title} \u{00B7} Press Apply to commit.", crate::words::counted(added, "cheat", "cheats"))
        };
        self.browse_import_error = false;
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub(super) fn insert_browse_fields(&self, read: &EclipseRead, current: Option<&EclipseGame>, out: &mut Value) {
        let target_game = self.browse_target_game_idx.and_then(|i| read.games.get(i));
        let target_resolved = target_game.map(resolve_game_cheats).unwrap_or_default();
        let preview_entries: &[ChtEntry] = &self.browse_entries;
        let browse_rows: Vec<Value> = if self.browse_open {
            preview_entries
                .iter()
                .enumerate()
                .map(|(i, cht)| {
                    let cht_writes = parse_writes(&cht.entry);
                    let sig = write_sig(&cht.entry, &cht_writes);
                    let added = target_game.is_some_and(|tg| {
                        target_resolved.iter().any(|r| {
                            tg.list.as_ref().and_then(|l| l.entries().get(r.orig_index)).is_some_and(|e| write_sig(e, &r.writes) == sig)
                                || r.name.eq_ignore_ascii_case(&cht.description)
                        })
                    });
                    json!({
                        "index": i,
                        "indexKey": i.to_string(),
                        "name": cht.description,
                        "code": cht.display_code,
                        "decoded": cht.decoded,
                        "badge": cht.badge,
                        "isLiveRam": cht.is_live_ram,
                        "checked": self.browse_checked.contains(&i),
                        "added": added,
                        "statusWords": if added { "In list" } else { "Add" },
                        "focused": self.browse_zone == BrowseZone::Entries && self.browse_cursor == i,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let browse_visible = if self.browse_open { self.browse_visible_indices() } else { Vec::new() };
        let (win_start, win_end) = browse_file_window(browse_visible.len(), self.browse_file_cursor);
        let shown_files = win_end - win_start;
        let browse_file_cursor = if browse_visible.is_empty() {
            -1
        } else {
            (self.browse_file_cursor.min(browse_visible.len() - 1) - win_start) as i32
        };
        let browse_sys_cursor = if self.browse_open { self.browse_sys_cursor.min(read.db_systems.len()) as i32 } else { -1 };
        let browse_files: Vec<Value> = if self.browse_open {
            browse_visible[win_start..win_end]
                .iter()
                .enumerate()
                .map(|(offset, &db_idx)| {
                    let vis_i = win_start + offset;
                    let (sys_folder, game_name, _) = &read.db_entries[db_idx];
                    let matched_idx = read.db_game_matches.get(db_idx).copied().flatten();
                    json!({
                        "index": db_idx,
                        "indexKey": db_idx.to_string(),
                        "title": game_name,
                        "systemFolder": sys_folder,
                        "matched": matched_idx.is_some(),
                        "badgeWords": if matched_idx.is_some() { "Matched" } else { "DB" },
                        "selected": self.browse_file_idx == Some(db_idx),
                        "focused": self.browse_zone == BrowseZone::Files && self.browse_file_cursor == vis_i,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let browse_systems: Vec<Value> = if self.browse_open {
            let total_matched = read.db_game_matches.iter().filter(|m| m.is_some()).count();
            let mut list = vec![json!({
                "folder": "",
                "label": "All Systems",
                "countText": format!("{total_matched}/{}", grouped(read.db_entries.len())),
                "active": self.browse_system.is_empty(),
                "focused": self.browse_zone == BrowseZone::Systems && self.browse_sys_cursor == 0,
            })];
            for (idx, sys) in read.db_systems.iter().enumerate() {
                list.push(json!({
                    "folder": sys.folder,
                    "label": sys.label,
                    "countText": if sys.matched_files > 0 { format!("{} \u{00B7} {}", sys.matched_files, grouped(sys.total_files)) } else { grouped(sys.total_files) },
                    "active": self.browse_system.eq_ignore_ascii_case(&sys.folder),
                    "focused": self.browse_zone == BrowseZone::Systems && self.browse_sys_cursor == idx + 1,
                }));
            }
            list
        } else {
            Vec::new()
        };
        let browse_selected_file = self
            .browse_file_idx
            .and_then(|i| read.db_entries.get(i))
            .map(|(_, n, _)| format!("{n}.cht"))
            .or_else(|| current.and_then(|g| g.db_file.as_ref().map(|(_, n, _)| format!("{n}.cht"))))
            .unwrap_or_else(|| "Libretro Cheats".to_owned());
        let files_words = if browse_visible.len() > shown_files {
            format!("Showing {shown_files} of {} files", grouped(browse_visible.len()))
        } else {
            format!("{} files", grouped(browse_visible.len()))
        };
        let target_summary = match target_game {
            Some(tg) => format!("{} ({})", tg.title, tg.console_name),
            None => "No matching library game".to_owned(),
        };
        let obj = out.as_object_mut().expect("object");
        obj.insert("browseCursor".into(), Value::from(self.browse_cursor as i32));
        obj.insert("browseSysCursor".into(), Value::from(browse_sys_cursor));
        obj.insert("browseFileCursor".into(), Value::from(browse_file_cursor));
        obj.insert("browseZone".into(), Value::from(self.browse_zone as i32));
        obj.insert("browseModeCursor".into(), Value::from(self.browse_mode_cursor as i32));
        obj.insert("browseTyping".into(), Value::Bool(self.browse_typing));
        obj.insert("overlayOpen".into(), Value::Bool(self.browse_open || self.editor_open));
        obj.insert("browseOpen".into(), Value::Bool(self.browse_open));
        obj.insert("browseTitle".into(), Value::String(browse_selected_file));
        obj.insert("browseSubtitle".into(), Value::String(format!("{} codes in archive", preview_entries.len())));
        obj.insert("browseHeaderSub".into(), Value::String(format!("{} codes in archive \u{00B7} {files_words}", preview_entries.len())));
        obj.insert("browseModeMatchedLabel".into(), Value::String("Library Matches".to_owned()));
        obj.insert("browseModeAllLabel".into(), Value::String("Full Database".to_owned()));
        obj.insert("browseSearchPlaceholder".into(), Value::String("Search game or .cht\u{2026}".to_owned()));
        obj.insert("browseTargetLabel".into(), Value::String("Target:".to_owned()));
        obj.insert("browseTargetSummary".into(), Value::String(target_summary));
        obj.insert("browseNextGameLabel".into(), Value::String("Next game".to_owned()));
        obj.insert("browseToggleAllLabel".into(), Value::String("Toggle all".to_owned()));
        obj.insert("browseCheckGlyph".into(), Value::String("\u{2713}".to_owned()));
        obj.insert("browseImportSelectedLabel".into(), Value::String(format!("Import Selected ({})", self.browse_checked.len())));
        obj.insert("browseImportAllLabel".into(), Value::String("Import All".to_owned()));
        obj.insert("browseMatchedOnly".into(), Value::Bool(self.browse_matched_only));
        obj.insert("browseSystem".into(), Value::String(self.browse_system.clone()));
        obj.insert("browseQuery".into(), Value::String(self.browse_query.clone()));
        obj.insert("browseTotalFiles".into(), Value::from(browse_visible.len()));
        obj.insert("browseFilesTruncated".into(), Value::Bool(browse_visible.len() > shown_files));
        obj.insert("browseSystems".into(), Value::Array(browse_systems));
        obj.insert("browseFiles".into(), Value::Array(browse_files));
        obj.insert("browseTargetGameTitle".into(), Value::String(target_game.map(|tg| tg.title.clone()).unwrap_or_default()));
        obj.insert("browseTargetConsole".into(), Value::String(target_game.map(|tg| tg.console_name.clone()).unwrap_or_default()));
        obj.insert("browseTargetMulti".into(), Value::Bool(read.games.len() > 1));
        obj.insert("browseCheckedCount".into(), Value::from(self.browse_checked.len()));
        obj.insert("browseImportNote".into(), Value::String(self.browse_import_note.clone()));
        obj.insert("browseImportError".into(), Value::Bool(self.browse_import_error));
        obj.insert("browseRows".into(), Value::Array(browse_rows));
    }
}
