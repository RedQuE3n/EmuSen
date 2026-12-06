// State selection, filtering, staging, and cheat editor mutations for Eclipse Cheats.

use super::*;
use super::codec::{format_entry_code, resolve_game_cheats, resolve_game_cheats_name};
use super::db_cache::load_game_cht;
use crate::clients::ClientSource;
use emusen_platform_client::Platform;
use serde_json::json;
use std::collections::HashMap;

fn game_pending_count(game: &EclipseGame) -> usize {
    let working = game.list.as_ref().map(List::entries).unwrap_or(&[]);
    let committed = game.committed_file["Cheats"].as_array().map_or(&[][..], Vec::as_slice);
    if working == committed {
        return 0;
    }
    let common = working.len().min(committed.len());
    let mut diff = working.len().abs_diff(committed.len());
    for i in 0..common {
        if working[i] != committed[i] {
            diff += 1;
        }
    }
    diff.max(1)
}

impl State {
    pub fn set_target(&mut self, game: &str, session_game: &str, master_on: bool) {
        let changed_req = self.requested_game != game;
        self.requested_game = game.to_owned();
        self.session_game = session_game.to_owned();
        self.committed_master = master_on;
        if !self.master_explicitly_toggled {
            self.working_master = master_on;
        }
        if changed_req {
            self.apply_requested_game();
        }
    }

    pub fn take_read(&mut self, mut read: EclipseRead, read_target: Option<String>) {
        // Preserve uncommitted working edits across background DB refreshes.
        if let Some(prev) = self.read.as_ref() {
            let mut dirty_lists: HashMap<String, List> = HashMap::new();
            for g in &prev.games {
                if game_pending_count(g) > 0 {
                    if let Some(list) = g.list.clone() {
                        dirty_lists.insert(g.path.clone(), list);
                    }
                }
            }
            if !dirty_lists.is_empty() {
                for g in &mut read.games {
                    if let Some(list) = dirty_lists.remove(&g.path) {
                        g.list = Some(list);
                    }
                }
            }
        }
        self.read_target = read_target.filter(|s| !s.is_empty());
        self.read = Some(read);
        self.apply_requested_game();
        self.clamp_focus();
    }

    pub fn ensure_current_cht(&mut self, source: &ClientSource) {
        let Some(read) = self.read.as_mut() else { return };
        if let Some(game) = read.games.get_mut(self.selected_game) {
            load_game_cht(source, &read.codecs, game);
        }
    }

    pub fn needs_refresh(&self) -> bool {
        let Some(read) = self.read.as_ref() else { return false };
        match self.read_target.as_deref() {
            Some(loaded) if !loaded.is_empty() => loaded != self.requested_game,
            _ => !self.requested_game.is_empty() && !read.games.iter().any(|g| g.path == self.requested_game),
        }
    }

    pub fn pending_count(&self) -> usize {
        let game_changes: usize = self.read.as_ref().map_or(0, |r| r.games.iter().map(game_pending_count).sum());
        game_changes + usize::from(self.working_master != self.committed_master)
    }

    pub fn pending_apply(&self) -> bool {
        self.pending_count() > 0
    }

    pub(super) fn system_ids(&self) -> Vec<(String, String, usize)> {
        let mut system_counts: Vec<(String, String, usize)> = Vec::new();
        if let Some(read) = self.read.as_ref() {
            for g in &read.games {
                if let Some(entry) = system_counts.iter_mut().find(|(id, _, _)| id == &g.console_id) {
                    entry.2 += 1;
                } else {
                    system_counts.push((g.console_id.clone(), g.console_name.clone(), 1));
                }
            }
        }
        system_counts
    }

    pub(super) fn filtered_game_indices(&self) -> Vec<usize> {
        let Some(read) = self.read.as_ref() else { return Vec::new() };
        read.games
            .iter()
            .enumerate()
            .filter(|(_, g)| self.system_filter.is_empty() || g.console_id.eq_ignore_ascii_case(&self.system_filter))
            .map(|(i, _)| i)
            .collect()
    }

    pub(super) fn sync_rail_cursors(&mut self) {
        let systems = self.system_ids();
        self.sys_rail_cursor = if self.system_filter.is_empty() {
            0
        } else {
            systems.iter().position(|(id, _, _)| id.eq_ignore_ascii_case(&self.system_filter)).map_or(0, |i| i + 1)
        };
        let filtered = self.filtered_game_indices();
        self.game_rail_cursor = filtered.iter().position(|&gi| gi == self.selected_game).unwrap_or(0);
    }

    fn apply_requested_game(&mut self) {
        let Some(read) = self.read.as_ref() else { return };
        if read.games.is_empty() {
            self.selected_game = 0;
            self.selected_game_path.clear();
            self.focused_orig_index = None;
            self.sync_rail_cursors();
            return;
        }
        let next_idx = if !self.requested_game.is_empty() {
            read.games.iter().position(|g| g.path == self.requested_game).unwrap_or(0)
        } else if !self.selected_game_path.is_empty() {
            read.games.iter().position(|g| g.path == self.selected_game_path).unwrap_or(0)
        } else {
            read.games
                .iter()
                .position(|g| g.list.as_ref().is_some_and(|l| !l.entries().is_empty()))
                .or_else(|| read.games.iter().position(|g| g.db_file.is_some()))
                .unwrap_or(0)
        };
        self.selected_game_path = read.games[next_idx].path.clone();
        if next_idx != self.selected_game {
            self.selected_game = next_idx;
            self.focused_orig_index = None;
            self.browse_open = false;
            self.editor_open = false;
        }
        self.sync_rail_cursors();
    }

    pub(super) fn current_game(&self) -> Option<&EclipseGame> {
        self.read.as_ref()?.games.get(self.selected_game)
    }

    pub(super) fn current_game_mut(&mut self) -> Option<&mut EclipseGame> {
        self.read.as_mut()?.games.get_mut(self.selected_game)
    }

    pub(super) fn sorted_groups(&self) -> (Vec<ResolvedCheat>, Vec<ResolvedCheat>, Vec<usize>, usize, usize, usize, usize) {
        let Some(game) = self.current_game() else {
            return (Vec::new(), Vec::new(), Vec::new(), 0, 0, 0, 0);
        };
        let all = resolve_game_cheats(game);
        let total = all.len();
        let db_count = all.iter().filter(|c| c.from_db).count();
        let yours_count = all.iter().filter(|c| !c.from_db).count();
        let active_count = all.iter().filter(|c| c.on).count();

        let matches_filter = |c: &ResolvedCheat| match self.active_filter.as_str() {
            "database" => c.from_db,
            "yours" => !c.from_db,
            "active" => c.on,
            _ => true,
        };
        let sort_group = |mut items: Vec<ResolvedCheat>| {
            items.sort_by(|a, b| b.on.cmp(&a.on).then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())).then_with(|| a.orig_index.cmp(&b.orig_index)));
            items
        };
        let db_group = sort_group(all.iter().filter(|c| c.from_db && matches_filter(c)).cloned().collect());
        let yours_group = sort_group(all.iter().filter(|c| !c.from_db && matches_filter(c)).cloned().collect());
        let order: Vec<usize> = db_group.iter().chain(yours_group.iter()).map(|c| c.orig_index).collect();
        (db_group, yours_group, order, total, db_count, yours_count, active_count)
    }

    pub(super) fn can_remove_focused(&self) -> bool {
        let Some(idx) = self.focused_orig_index else { return false };
        self.current_game().and_then(|g| g.list.as_ref()).is_some_and(|l| idx < l.entries().len())
    }

    pub(super) fn enabled_mid_actions(&self) -> Vec<usize> {
        if self.current_game().is_none() {
            return Vec::new();
        }
        let (_, _, _, _, _, _, active_count) = self.sorted_groups();
        let mut out = vec![0, 1, 2, 3];
        if self.can_remove_focused() {
            out.push(4);
        }
        if active_count > 0 {
            out.push(5);
        }
        out
    }

    pub(super) fn enabled_db_actions(&self, downloading: bool) -> Vec<usize> {
        let Some(read) = self.read.as_ref() else { return vec![1] };
        let has_browse = self.current_game().is_some_and(|g| !g.cht_entries.is_empty()) || !read.db_entries.is_empty();
        let mut out = Vec::new();
        if has_browse {
            out.push(0);
        }
        if !self.pruning {
            out.push(1);
        }
        if read.exists && !downloading && !self.pruning {
            out.push(2);
        }
        if out.is_empty() {
            out.push(1);
        }
        out
    }

    pub fn set_downloading(&mut self, downloading: bool) {
        if self.downloading != downloading {
            self.downloading = downloading;
            self.clamp_focus();
        }
    }

    pub(super) fn clamp_focus(&mut self) {
        let (_, _, order, _, _, _, _) = self.sorted_groups();
        if let Some(cur) = self.focused_orig_index {
            if !order.contains(&cur) {
                self.focused_orig_index = order.first().copied();
            }
        } else {
            self.focused_orig_index = order.first().copied();
        }
        if self.current_game().is_none() {
            if !matches!(self.zone, Zone::DbActions) {
                self.zone = Zone::DbActions;
            }
        } else {
            if order.is_empty() && matches!(self.zone, Zone::Rows | Zone::InspectorActions) {
                self.zone = Zone::MiddleActions;
            }
            let mid = self.enabled_mid_actions();
            if !mid.contains(&self.mid_action_cursor) {
                self.mid_action_cursor = mid.first().copied().unwrap_or(0);
            }
        }
        let db_acts = self.enabled_db_actions(self.downloading);
        if !db_acts.contains(&self.db_action_cursor) {
            self.db_action_cursor = db_acts.first().copied().unwrap_or(1);
        }
        self.inspector_cursor = self.inspector_cursor.min(2);
        let sys_max = self.system_ids().len();
        self.sys_rail_cursor = self.sys_rail_cursor.min(sys_max);
        let game_max = self.filtered_game_indices().len().saturating_sub(1);
        self.game_rail_cursor = self.game_rail_cursor.min(game_max);
    }

    pub fn choose_filter(&mut self, key: &str) {
        if let Some(pos) = FILTER_SPECS.iter().position(|(k, _)| *k == key) {
            self.active_filter = key.to_owned();
            self.filter_cursor = pos;
            if self.sorted_groups().2.is_empty() {
                self.zone = Zone::Filters;
            }
            self.clamp_focus();
        }
    }

    pub fn step_filter(&mut self, delta: i32) {
        let idx = (FILTER_SPECS.iter().position(|(k, _)| *k == self.active_filter).unwrap_or(0) as i32 + delta).rem_euclid(FILTER_SPECS.len() as i32) as usize;
        let key = FILTER_SPECS[idx].0;
        self.choose_filter(key);
    }

    pub fn step_game(&mut self, delta: i32) {
        let len = self.read.as_ref().map_or(0, |r| r.games.len());
        if len <= 1 {
            return;
        }
        self.selected_game = (self.selected_game as i32 + delta).rem_euclid(len as i32) as usize;
        if let Some(p) = self.read.as_ref().and_then(|r| r.games.get(self.selected_game)).map(|g| g.path.clone()) {
            self.selected_game_path = p;
        }
        self.focused_orig_index = None;
        self.browse_open = false;
        self.editor_open = false;
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub fn focus_cheat_key(&mut self, key: &str) {
        if let Ok(idx) = key.parse::<usize>() {
            self.focused_orig_index = Some(idx);
            self.zone = Zone::Rows;
            self.clamp_focus();
        }
    }

    pub fn toggle_cheat(&mut self, _platform: &Platform, orig_index: usize) {
        let Some(game) = self.current_game_mut() else { return };
        let Some(list) = game.list.as_mut() else { return };
        let current = list.entries().get(orig_index).and_then(|e| e["Enabled"].as_bool()) == Some(true);
        if list.set(orig_index, !current) {
            self.status_note.clear();
        }
        self.focused_orig_index = Some(orig_index);
        self.clamp_focus();
    }

    pub fn toggle_master(&mut self) {
        self.working_master = !self.working_master;
        self.master_explicitly_toggled = true;
    }

    pub fn apply_cheats(&mut self, platform: &Platform) {
        let Some(read) = self.read.as_mut() else { return };
        let mut saved_selected = None;
        let mut saved_session = None;
        for (gi, game) in read.games.iter_mut().enumerate() {
            let dirty = game_pending_count(game) > 0;
            if !dirty && gi != self.selected_game {
                continue;
            }
            if let Some(list) = game.list.as_mut() {
                if dirty {
                    if let Err(why) = list.save(platform) {
                        self.status_note = format!("Could not save cheats for {}: {why}", game.title);
                        return;
                    }
                    game.committed_file = list.file.clone();
                }
                if !self.session_game.is_empty() && self.session_game == game.path {
                    saved_session = Some(game.path.clone());
                }
                if gi == self.selected_game {
                    saved_selected = Some(game.path.clone());
                }
            }
        }
        let selected_active = read
            .games
            .get(self.selected_game)
            .and_then(|g| g.list.as_ref())
            .map_or(0, |l| l.entries().iter().filter(|e| e["Enabled"].as_bool() == Some(true)).count());
        let selected_title = read.games.get(self.selected_game).map(|g| g.title.clone()).unwrap_or_default();
        let selected_path = read.games.get(self.selected_game).map(|g| g.path.clone()).unwrap_or_default();

        if !self.master_explicitly_toggled && !self.working_master && selected_active > 0 {
            self.working_master = true;
        }
        self.committed_master = self.working_master;
        self.master_explicitly_toggled = false;
        self.cheats_dirty_for = saved_session.or(saved_selected);
        self.master_dirty = Some(self.working_master);

        let is_live = !self.session_game.is_empty() && self.session_game == selected_path;
        self.status_note = if is_live {
            if !self.working_master {
                "Master cheat switch turned off in session.".to_owned()
            } else {
                format!("Applied {selected_active} active cheat(s) to {selected_title}.")
            }
        } else {
            format!("Saved {selected_active} active cheat(s) for {selected_title}.")
        };
    }

    pub fn discard_staged(&mut self) {
        if let Some(read) = self.read.as_mut() {
            for game in &mut read.games {
                if let Some(list) = game.list.as_mut() {
                    list.file = game.committed_file.clone();
                }
            }
        }
        self.working_master = self.committed_master;
        self.master_explicitly_toggled = false;
        self.clamp_focus();
    }

    pub fn open_add_editor(&mut self) {
        if self.current_game().is_none() {
            return;
        }
        self.editor_open = true;
        self.editor_edit_orig = None;
        self.editor_field = 0;
        self.editor_typing = false;
        self.editor_desc.clear();
        self.editor_code.clear();
        self.editor_error.clear();
    }

    pub fn open_edit_editor(&mut self, orig_index: usize) {
        let Some(game) = self.current_game() else { return };
        let resolved = resolve_game_cheats(game);
        let Some(cheat) = resolved.iter().find(|c| c.orig_index == orig_index) else { return };
        let edit_code = if cheat.from_db || cheat.writes.len() <= 1 {
            cheat.code.clone()
        } else {
            let entry = game.list.as_ref().and_then(|l| l.entries().get(orig_index));
            cheat
                .writes
                .iter()
                .map(|w| entry.map_or_else(|| cheat.code.clone(), |e| format_entry_code(e, &game.console_id, std::slice::from_ref(w))))
                .collect::<Vec<_>>()
                .join(" + ")
        };
        self.editor_open = true;
        self.editor_edit_orig = Some(orig_index);
        self.editor_field = 1;
        self.editor_typing = false;
        self.editor_desc = cheat.name.clone();
        self.editor_code = edit_code;
        self.editor_error.clear();
    }

    pub fn set_field(&mut self, field: i32, text: &str) {
        match field {
            0 => {
                self.editor_desc = text.to_owned();
                self.editor_error.clear();
            }
            1 => {
                self.editor_code = text.to_owned();
                self.editor_error.clear();
            }
            _ => {}
        }
    }

    pub fn select_system(&mut self, console_id: &str) {
        self.system_filter = console_id.trim().to_owned();
        if let Some(read) = self.read.as_ref() {
            if !self.system_filter.is_empty() {
                if let Some(idx) = read.games.iter().position(|g| g.console_id.eq_ignore_ascii_case(&self.system_filter)) {
                    self.selected_game = idx;
                    self.selected_game_path = read.games[idx].path.clone();
                    self.focused_orig_index = None;
                }
            }
        }
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub fn select_game(&mut self, path: &str) {
        let Some(idx) = self.read.as_ref().and_then(|r| r.games.iter().position(|g| g.path == path)) else { return };
        self.selected_game = idx;
        self.selected_game_path = path.to_owned();
        self.focused_orig_index = None;
        self.browse_open = false;
        self.editor_open = false;
        self.sync_rail_cursors();
        self.clamp_focus();
    }

    pub fn disable_all_cheats(&mut self, _platform: &Platform) {
        let Some(game) = self.current_game_mut() else { return };
        let Some(list) = game.list.as_mut() else { return };
        let mut changed = 0usize;
        let len = list.entries().len();
        for idx in 0..len {
            if list.entries()[idx]["Enabled"].as_bool() == Some(true) && list.set(idx, false) {
                changed += 1;
            }
        }
        if changed == 0 {
            self.status_note = "No active cheats to disable.".to_owned();
            return;
        }
        self.status_note = format!("Staged disabling {changed} cheat(s) \u{00B7} Press Apply to commit.");
        self.clamp_focus();
    }

    fn upsert_staged_entry(&mut self, platform: &Platform, target_orig: Option<usize>, entry: Value) -> Result<usize, String> {
        let game = self.current_game_mut().ok_or_else(|| "No game selected.".to_owned())?;
        let mut list = take_or_open_list(game, platform)?;
        let arr = match list.file.get_mut("Cheats").and_then(Value::as_array_mut) {
            Some(a) => a,
            None => {
                list.file = json!({ "Cheats": [] });
                list.file.get_mut("Cheats").and_then(Value::as_array_mut).unwrap()
            }
        };
        let saved_idx = match target_orig {
            Some(idx) if idx < arr.len() => {
                let keep_on = arr[idx]["Enabled"].as_bool() == Some(true);
                let mut updated = entry;
                if let Some(obj) = updated.as_object_mut() {
                    obj.insert("Enabled".into(), Value::Bool(keep_on));
                }
                arr[idx] = updated;
                idx
            }
            _ => {
                arr.push(entry);
                arr.len() - 1
            }
        };
        game.list = Some(list);
        Ok(saved_idx)
    }

    pub fn duplicate_focused_cheat(&mut self, platform: &Platform) {
        let Some(orig_idx) = self.focused_orig_index else { return };
        let Some(game) = self.current_game_mut() else { return };
        let mut list = match take_or_open_list(game, platform) {
            Ok(l) => l,
            Err(why) => {
                self.status_note = why;
                return;
            }
        };
        let Some(mut dup) = list.entries().get(orig_idx).cloned() else {
            game.list = Some(list);
            return;
        };
        if let Some(obj) = dup.as_object_mut() {
            let desc = obj.get("Description").and_then(Value::as_str).unwrap_or("Cheat");
            obj.insert("Description".into(), Value::String(format!("{desc} (Copy)")));
            obj.insert("Enabled".into(), Value::Bool(false));
        }
        let new_idx = if let Some(arr) = list.file.get_mut("Cheats").and_then(Value::as_array_mut) {
            arr.push(dup);
            arr.len() - 1
        } else {
            game.list = Some(list);
            return;
        };
        game.list = Some(list);
        self.focused_orig_index = Some(new_idx);
        self.status_note = "Staged duplicate cheat \u{00B7} Press Apply to commit.".to_owned();
        self.clamp_focus();
    }

    pub fn submit_editor(&mut self, platform: &Platform) {
        let Some(game_clone) = self.current_game().cloned() else { return };
        let desc = self.editor_desc.trim().to_owned();
        let entry = match parse_user_cheat(platform, &game_clone, &desc, &self.editor_code) {
            Ok(e) => e,
            Err(why) => {
                self.editor_error = why;
                return;
            }
        };
        let edit_orig = self.editor_edit_orig;
        match self.upsert_staged_entry(platform, edit_orig, entry) {
            Ok(target_idx) => {
                self.editor_open = false;
                self.editor_typing = false;
                self.editor_error.clear();
                self.focused_orig_index = Some(target_idx);
                self.zone = Zone::Rows;
                self.status_note = format!("Staged '{desc}' \u{00B7} Press Apply to commit.");
                self.clamp_focus();
            }
            Err(why) => self.editor_error = why,
        }
    }

    pub fn remove_cheat(&mut self, _platform: &Platform, orig_index: usize) {
        let name = resolve_game_cheats_name(self.current_game(), orig_index);
        let Some(game) = self.current_game_mut() else { return };
        let Some(list) = game.list.as_mut() else { return };
        let Some(arr) = list.file.get_mut("Cheats").and_then(Value::as_array_mut) else { return };
        if orig_index >= arr.len() {
            return;
        }
        arr.remove(orig_index);
        self.status_note = format!("Removed \"{name}\" \u{00B7} Press Apply to commit.");
        self.focused_orig_index = None;
        self.clamp_focus();
    }

    pub(super) fn select_game_at_rail_cursor(&mut self, filtered_games: &[usize]) {
        if let Some(&gi) = filtered_games.get(self.game_rail_cursor) {
            if let Some(p) = self.read.as_ref().and_then(|r| r.games.get(gi)).map(|g| g.path.clone()) {
                self.selected_game = gi;
                self.selected_game_path = p;
                self.focused_orig_index = None;
                self.clamp_focus();
                self.zone = Zone::GameRail;
            }
        }
    }
}

pub(super) fn take_or_open_list(game: &mut EclipseGame, platform: &Platform) -> Result<List, String> {
    if let Some(l) = game.list.take() {
        return Ok(l);
    }
    match List::of(platform, &game.list_console, &game.path) {
        Ok(Some(l)) => Ok(l),
        Ok(None) => Err(format!("{} cannot store a cheat file.", game.title)),
        Err(why) => Err(format!("Could not open cheat list for {}: {why}", game.title)),
    }
}

pub(super) fn push_enabled_cheat(list: &mut List, mut entry: Value) -> usize {
    if let Some(obj) = entry.as_object_mut() {
        obj.insert("Enabled".into(), Value::Bool(true));
    }
    if let Some(arr) = list.file.get_mut("Cheats").and_then(Value::as_array_mut) {
        arr.push(entry);
    } else {
        list.file = json!({ "Cheats": [entry] });
    }
    list.entries().len().saturating_sub(1)
}
