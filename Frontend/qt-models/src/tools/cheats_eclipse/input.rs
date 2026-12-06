// Action dispatch and confirmation answer handling for Eclipse Cheats.

use super::*;
use super::codec::resolve_game_cheats_name;
use crate::tools::{Effect, CHEATS_LOAD_CHT_FILE, CHEATS_SAVE_CHT_FILE};
use emusen_platform_client::Platform;

impl State {
    pub fn eclipse_act(&mut self, platform: &Platform, action: &str, key: Option<&str>, downloading: bool) -> (Effect, ActFollowup) {
        self.set_downloading(downloading);
        if action == ACT_ACK_LEAVE {
            self.leave_requested = false;
            return (Effect::Done, ActFollowup::None);
        }
        if action == "closeOverlay" {
            if self.browse_typing {
                self.browse_typing = false;
            } else if self.editor_typing {
                self.editor_typing = false;
            } else if self.editor_open {
                self.editor_open = false;
                self.editor_error.clear();
            } else if self.browse_open {
                self.browse_open = false;
            }
            return (Effect::Done, ActFollowup::None);
        }
        if self.browse_open {
            match action {
                "stopTyping" => self.browse_typing = false,
                "browseStartTyping" => {
                    self.browse_zone = BrowseZone::Search;
                    self.browse_typing = true;
                }
                ACT_TOGGLE | "activate" => {
                    if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()) {
                        self.browse_cursor = idx;
                        self.browse_zone = BrowseZone::Entries;
                        self.import_cht_entry(platform, idx);
                    } else {
                        match self.browse_zone {
                            BrowseZone::Systems => {
                                let folder = if self.browse_sys_cursor == 0 {
                                    String::new()
                                } else {
                                    self.read
                                        .as_ref()
                                        .and_then(|r| r.db_systems.get(self.browse_sys_cursor - 1))
                                        .map(|s| s.folder.clone())
                                        .unwrap_or_default()
                                };
                                self.browse_system = folder;
                                let vis = self.browse_visible_indices();
                                self.browse_file_idx = vis.first().copied();
                                self.browse_file_cursor = 0;
                                self.clear_browse_preview();
                            }
                            BrowseZone::Mode => {
                                self.browse_matched_only = self.browse_mode_cursor == 0;
                                let vis = self.browse_visible_indices();
                                self.browse_file_idx = vis.first().copied();
                                self.browse_file_cursor = 0;
                                self.clear_browse_preview();
                            }
                            BrowseZone::Search => {
                                self.browse_typing = true;
                            }
                            BrowseZone::Files => {
                                let vis = self.browse_visible_indices();
                                if let Some(&db_idx) = vis.get(self.browse_file_cursor) {
                                    self.browse_file_idx = Some(db_idx);
                                    self.clear_browse_preview();
                                }
                            }
                            BrowseZone::Target => {
                                let len = self.read.as_ref().map_or(0, |r| r.games.len());
                                if len > 0 {
                                    let cur = self.browse_target_game_idx.unwrap_or(self.selected_game);
                                    self.browse_target_game_idx = Some((cur + 1) % len);
                                }
                            }
                            BrowseZone::SelectAll => {
                                let total = self.browse_entries.len();
                                if self.browse_checked.len() == total {
                                    self.browse_checked.clear();
                                } else {
                                    self.browse_checked = (0..total).collect();
                                }
                            }
                            BrowseZone::Entries => {
                                self.import_cht_entry(platform, self.browse_cursor);
                            }
                            BrowseZone::ImportSelected => self.import_browse_entries(platform, true),
                            BrowseZone::ImportAll => self.import_browse_entries(platform, false),
                            BrowseZone::Close => self.browse_open = false,
                        }
                    }
                }
                ACT_MORE => {
                    let idx = key.and_then(|k| k.parse::<usize>().ok()).unwrap_or(self.browse_cursor);
                    if idx < self.browse_entries.len() && !self.browse_checked.remove(&idx) {
                        self.browse_checked.insert(idx);
                    }
                }
                "prevFilter" | "nextFilter" => {
                    self.browse_matched_only = !self.browse_matched_only;
                    self.browse_mode_cursor = usize::from(!self.browse_matched_only);
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "prevGame" | "nextGame" => {
                    let len = self.read.as_ref().map_or(0, |r| r.games.len());
                    if len > 0 {
                        let cur = self.browse_target_game_idx.unwrap_or(self.selected_game);
                        let delta = if action == "prevGame" { len - 1 } else { 1 };
                        self.browse_target_game_idx = Some((cur + delta) % len);
                    }
                }
                "browseSystem" => {
                    self.browse_system = key.unwrap_or_default().to_owned();
                    self.browse_sys_cursor = if self.browse_system.is_empty() {
                        0
                    } else {
                        self.read
                            .as_ref()
                            .and_then(|r| r.db_systems.iter().position(|s| s.folder.eq_ignore_ascii_case(&self.browse_system)))
                            .map_or(0, |p| p + 1)
                    };
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseModeMatched" => {
                    self.browse_matched_only = true;
                    self.browse_mode_cursor = 0;
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseModeAll" => {
                    self.browse_matched_only = false;
                    self.browse_mode_cursor = 1;
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseMatchedOnly" => {
                    self.browse_matched_only = key.is_some_and(|k| k == "1" || k == "true");
                    self.browse_mode_cursor = usize::from(!self.browse_matched_only);
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseSearch" => {
                    self.browse_query = key.unwrap_or_default().to_owned();
                    let vis = self.browse_visible_indices();
                    self.browse_file_idx = vis.first().copied();
                    self.browse_file_cursor = 0;
                    self.clear_browse_preview();
                }
                "browseSelectFile" => {
                    if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()) {
                        self.browse_file_idx = Some(idx);
                        self.browse_file_cursor = self.browse_visible_indices().iter().position(|&v| v == idx).unwrap_or(0);
                        self.clear_browse_preview();
                    }
                }
                "browseToggleCheck" => {
                    let idx = key.and_then(|k| k.parse::<usize>().ok()).unwrap_or(self.browse_cursor);
                    if !self.browse_checked.remove(&idx) {
                        self.browse_checked.insert(idx);
                    }
                }
                "browseSelectAll" => {
                    let total = self.browse_entries.len();
                    if self.browse_checked.len() == total {
                        self.browse_checked.clear();
                    } else {
                        self.browse_checked = (0..total).collect();
                    }
                }
                "browseImportSelected" => self.import_browse_entries(platform, true),
                "browseImportAll" => self.import_browse_entries(platform, false),
                "browseNextTarget" => {
                    let len = self.read.as_ref().map_or(0, |r| r.games.len());
                    if len > 0 {
                        let cur = self.browse_target_game_idx.unwrap_or(self.selected_game);
                        self.browse_target_game_idx = Some((cur + 1) % len);
                    }
                }
                "browseTargetGame" => {
                    let len = self.read.as_ref().map_or(0, |r| r.games.len());
                    if len > 0 {
                        let cur = self.browse_target_game_idx.unwrap_or(self.selected_game);
                        let next = match key {
                            Some("-1") => (cur + len - 1) % len,
                            Some("1") => (cur + 1) % len,
                            Some(s) => s.parse::<usize>().ok().filter(|&i| i < len).unwrap_or(cur),
                            None => (cur + 1) % len,
                        };
                        self.browse_target_game_idx = Some(next);
                    }
                }
                _ => {}
            }
            return (Effect::Done, ActFollowup::None);
        }
        if self.editor_open {
            match action {
                "focusField" => {
                    if let Some(f) = key.and_then(|k| k.parse::<usize>().ok()) {
                        self.editor_field = f.min(3);
                        self.editor_typing = self.editor_field <= 1;
                    }
                }
                "focusField0" => {
                    self.editor_field = 0;
                    self.editor_typing = true;
                }
                "focusField1" => {
                    self.editor_field = 1;
                    self.editor_typing = true;
                }
                "stopTyping" => self.editor_typing = false,
                "saveEditor" => self.submit_editor(platform),
                "cancelEditor" => {
                    self.editor_open = false;
                    self.editor_typing = false;
                    self.editor_error.clear();
                }
                ACT_TOGGLE | "activate" => match self.editor_field {
                    0 | 1 => self.editor_typing = !self.editor_typing,
                    2 => self.submit_editor(platform),
                    _ => {
                        self.editor_open = false;
                        self.editor_typing = false;
                        self.editor_error.clear();
                    }
                },
                _ => {}
            }
            return (Effect::Done, ActFollowup::None);
        }

        let mut followup = ActFollowup::None;
        let eff = match action {
            ACT_MASTER => {
                self.toggle_master();
                Effect::Done
            }
            ACT_APPLY => {
                self.apply_cheats(platform);
                Effect::Done
            }
            ACT_LOAD_CHT => {
                if self.current_game().is_some() {
                    Effect::Host(CHEATS_LOAD_CHT_FILE.to_owned())
                } else {
                    Effect::Done
                }
            }
            ACT_SAVE_CHT => {
                if self.current_game().is_some() {
                    Effect::Host(CHEATS_SAVE_CHT_FILE.to_owned())
                } else {
                    Effect::Done
                }
            }
            ACT_BROWSE => {
                self.open_browse();
                Effect::Done
            }
            ACT_ADD => {
                self.open_add_editor();
                Effect::Done
            }
            ACT_UPDATE_DB => {
                followup = ActFollowup::ToggleDownload;
                Effect::Done
            }
            ACT_PRUNE_PREVIEW => {
                if self.read.as_ref().is_some_and(|r| r.exists) && !downloading && !self.pruning {
                    followup = ActFollowup::PrunePreview;
                }
                Effect::Done
            }
            ACT_BACK => {
                if self.pending_apply() {
                    Effect::Ask(
                        two_choice_question(
                            "Unapplied cheat changes",
                            &["Discard unapplied cheat changes and leave Cheats?"],
                            "Stay",
                            "Discard",
                        ),
                        ASK_DISCARD_BACK.to_owned(),
                    )
                } else {
                    self.leave_requested = true;
                    Effect::Done
                }
            }
            "prevFilter" => {
                self.step_filter(-1);
                Effect::Done
            }
            "nextFilter" => {
                self.step_filter(1);
                Effect::Done
            }
            "prevGame" => {
                self.step_game(-1);
                Effect::Done
            }
            "nextGame" => {
                self.step_game(1);
                Effect::Done
            }
            "chooseFilter" => {
                if let Some(k) = key {
                    self.choose_filter(k);
                }
                Effect::Done
            }
            ACT_MORE => {
                if matches!(self.zone, Zone::Rows | Zone::InspectorActions) {
                    if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()).or(self.focused_orig_index) {
                        self.open_edit_editor(idx);
                    } else {
                        self.open_add_editor();
                    }
                } else if self.current_game().is_some() {
                    self.open_add_editor();
                }
                Effect::Done
            }
            ACT_EDIT_ROW => {
                if let Some(idx) = key.and_then(|k| k.parse::<usize>().ok()).or(self.focused_orig_index) {
                    self.open_edit_editor(idx);
                }
                Effect::Done
            }
            ACT_REMOVE_ROW => {
                let target = key.and_then(|k| k.parse::<usize>().ok()).or(self.focused_orig_index);
                if let (Some(idx), Some(game)) = (target, self.current_game()) {
                    if game.list.as_ref().is_some_and(|l| idx < l.entries().len()) {
                        let name = resolve_game_cheats_name(Some(game), idx);
                        let msg = format!("Remove \"{name}\" from {}'s cheat list?", game.title);
                        Effect::Ask(two_choice_question("Remove Cheat?", &[&msg], "Cancel", "Remove"), format!("{ASK_REMOVE_PREFIX}{idx}"))
                    } else {
                        Effect::Done
                    }
                } else {
                    Effect::Done
                }
            }
            ACT_LIVE_SEARCH => {
                if let Some(g) = self.current_game() {
                    if !self.session_game.is_empty() && self.session_game == g.path {
                        Effect::Host(format!("cheatSearch:{}", g.path))
                    } else {
                        self.status_note = "Launch this game first to open Live Cheat Search.".to_owned();
                        Effect::Done
                    }
                } else {
                    Effect::Done
                }
            }
            ACT_DISABLE_ALL => {
                self.disable_all_cheats(platform);
                Effect::Done
            }
            ACT_SELECT_SYSTEM => {
                if let Some(k) = key {
                    self.select_system(k);
                }
                Effect::Done
            }
            ACT_SELECT_GAME => {
                if let Some(k) = key {
                    self.select_game(k);
                }
                Effect::Done
            }
            ACT_DUPLICATE => {
                self.duplicate_focused_cheat(platform);
                Effect::Done
            }
            ACT_TOGGLE | "activate" => {
                if let Some(k) = key {
                    if let Ok(idx) = k.parse::<usize>() {
                        self.toggle_cheat(platform, idx);
                        return (Effect::Done, ActFollowup::None);
                    }
                }
                match self.zone {
                    Zone::SystemRail => {
                        let sys_id = if self.sys_rail_cursor == 0 {
                            String::new()
                        } else {
                            self.system_ids().get(self.sys_rail_cursor - 1).map(|(id, _, _)| id.clone()).unwrap_or_default()
                        };
                        self.select_system(&sys_id);
                        self.zone = Zone::SystemRail;
                        Effect::Done
                    }
                    Zone::GameRail => {
                        let filtered = self.filtered_game_indices();
                        if let Some(&gi) = filtered.get(self.game_rail_cursor) {
                            if let Some(p) = self.read.as_ref().and_then(|r| r.games.get(gi)).map(|g| g.path.clone()) {
                                self.select_game(&p);
                                self.zone = Zone::GameRail;
                            }
                        }
                        Effect::Done
                    }
                    Zone::Filters => {
                        let fk = FILTER_SPECS[self.filter_cursor.min(FILTER_SPECS.len() - 1)].0;
                        self.choose_filter(fk);
                        Effect::Done
                    }
                    Zone::Rows => {
                        if let Some(idx) = self.focused_orig_index {
                            self.toggle_cheat(platform, idx);
                        }
                        Effect::Done
                    }
                    Zone::MiddleActions => match self.mid_action_cursor {
                        0 => {
                            self.apply_cheats(platform);
                            Effect::Done
                        }
                        1 => {
                            self.open_add_editor();
                            Effect::Done
                        }
                        2 => return self.eclipse_act(platform, ACT_LOAD_CHT, None, downloading),
                        3 => return self.eclipse_act(platform, ACT_SAVE_CHT, None, downloading),
                        4 => return self.eclipse_act(platform, ACT_REMOVE_ROW, None, downloading),
                        _ => {
                            self.disable_all_cheats(platform);
                            Effect::Done
                        }
                    },
                    Zone::LiveSearch => return self.eclipse_act(platform, ACT_LIVE_SEARCH, None, downloading),
                    Zone::Master => {
                        self.toggle_master();
                        Effect::Done
                    }
                    Zone::InspectorActions => match self.inspector_cursor {
                        0 => return self.eclipse_act(platform, ACT_EDIT_ROW, None, downloading),
                        1 => {
                            self.duplicate_focused_cheat(platform);
                            Effect::Done
                        }
                        _ => return self.eclipse_act(platform, ACT_REMOVE_ROW, None, downloading),
                    },
                    Zone::DbActions => match self.db_action_cursor {
                        0 => {
                            self.open_browse();
                            Effect::Done
                        }
                        1 => {
                            followup = ActFollowup::ToggleDownload;
                            Effect::Done
                        }
                        _ => {
                            if self.read.as_ref().is_some_and(|r| r.exists) && !downloading && !self.pruning {
                                followup = ActFollowup::PrunePreview;
                            }
                            Effect::Done
                        }
                    },
                    Zone::AddCard => {
                        self.open_add_editor();
                        Effect::Done
                    }
                }
            }
            _ => Effect::Done,
        };
        (eff, followup)
    }

    /// Handles `#14` Question confirmation responses; returns `true` when `ASK_PRUNE_DB` was confirmed.
    pub fn answer(&mut self, asked: &str, yes: bool, platform: &Platform) -> bool {
        if asked == ASK_PRUNE_DB {
            return yes;
        }
        if asked == ASK_DISCARD_BACK {
            if yes {
                self.discard_staged();
                self.leave_requested = true;
            }
            return false;
        }
        if let Some(rest) = asked.strip_prefix(ASK_REMOVE_PREFIX) {
            if yes {
                if let Ok(idx) = rest.parse::<usize>() {
                    self.remove_cheat(platform, idx);
                }
            }
        }
        false
    }
}
