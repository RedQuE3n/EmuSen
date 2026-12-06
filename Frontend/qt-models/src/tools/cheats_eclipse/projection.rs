// JSON view projection, cursor state serialization, and UI label helpers for Eclipse Cheats.

use super::*;
use super::codec::{find_conflicts, resolve_game_cheats};
use crate::tools::{eclipse_help_entry, eclipse_trail};
use emusen_kit_core::input::UiButton;
use serde_json::json;

impl State {
    pub fn projection(&self, downloading: bool) -> Value {
        let Some(read) = self.read.as_ref() else {
            return json!({
                "ready": false,
                "title": "Cheats",
                "trail": eclipse_trail(&["Tools", "Cheats"]),
                "eraseIcon": ERASE_ICON,
                "footerHelp": [],
            });
        };

        let db_badge = if self.pruning {
            "Pruning database\u{2026}"
        } else if downloading {
            "Downloading\u{2026}"
        } else if read.exists {
            "Libretro DB \u{00B7} CC BY-SA 4.0"
        } else {
            "Not Installed"
        };
        let update_label = if downloading {
            "Stop Download"
        } else if read.exists {
            "Update DB"
        } else {
            "Get Libretro DB"
        };

        let Some(game) = self.current_game() else {
            let db_copy = if let Some(err) = read.db_error.as_ref() {
                err.clone()
            } else if !read.exists {
                format!("No cheat database found at {}.", read.directory)
            } else {
                format!("Database holds {} files in {}.", grouped(read.files), read.directory)
            };
            let has_browse = !read.db_entries.is_empty();
            let ui_labels = ui_labels_json();
            let empty_inspector = json!({
                "empty": true,
                "hasCheat": false,
                "canRemove": false,
                "eyebrow": "FOCUSED CHEAT",
                "name": "No game selected",
                "stateTag": "",
                "stateActive": false,
                "code": "",
                "decoded": "",
                "sentence": "",
                "facts": [],
                "editLabel": "Edit Cheat",
                "duplicateLabel": "Duplicate",
                "removeLabel": "Remove",
            });
            let empty_db_card = json!({
                "title": "Local cheat database",
                "attributionTag": short_attribution(&read.attribution, read.exists),
                "dbBadge": db_badge,
                "meterPct": 0.0,
                "copy": db_copy,
                "showBrowse": has_browse,
                "browseLabel": "Browse DB",
                "updateLabel": update_label,
                "showPrune": read.exists,
                "canPrune": read.exists && !downloading && !self.pruning,
                "pruneLabel": "Prune DB",
                "downloading": downloading,
                "pruning": self.pruning,
                "statusNote": self.status_note,
            });
            let empty_add_card = json!({
                "pill": "VIEW",
                "title": "Add a cheat code\u{2026}",
                "copy": "Open a supported game to add codes.",
                "focused": false,
            });
            let mut out = json!({
                "ready": true,
                "hasGame": false,
                "trail": eclipse_trail(&["Tools", "Cheats"]),
                "gameTitle": "No cheat-capable games in library",
                "systemBadge": "",
                "cover": "",
                "coreText": "",
                "planet": -2,
                "listPathText": "",
                "dbMatchText": "",
                "activeSummary": "0 of 0 active",
                "appliedSub": "Add a supported ROM to manage cheats",
                "pendingCount": 0,
                "pendingApply": false,
                "applyLabel": "Apply",
                "canRemoveFocused": false,
                "leaveRequested": self.leave_requested,
                "masterOn": self.working_master,
                "masterLabel": if self.working_master { "Cheats on" } else { "Cheats off" },
                "masterFocused": false,
            });
            {
                let obj = out.as_object_mut().expect("object");
                self.insert_cursor_fields(obj);
                obj.insert("filters".into(), Value::Array(Vec::new()));
                obj.insert("systemFilters".into(), Value::Array(Vec::new()));
                obj.insert("gamesStrip".into(), Value::Array(Vec::new()));
                obj.insert("sortCaption".into(), Value::String(SORT_CAPTION.to_owned()));
                obj.insert("groups".into(), Value::Array(Vec::new()));
                obj.insert("ui".into(), ui_labels);
                obj.insert("inspector".into(), empty_inspector);
                obj.insert("dbCard".into(), empty_db_card);
                obj.insert("addCard".into(), empty_add_card);
                obj.insert("positionCounter".into(), Value::String("0 of 0".to_owned()));
                obj.insert("overlayOpen".into(), Value::Bool(self.browse_open));
                obj.insert("browseOpen".into(), Value::Bool(self.browse_open));
                obj.insert("editorOpen".into(), Value::Bool(false));
                obj.insert("percentSuffix".into(), Value::String("%".to_owned()));
                let lines = if self.browse_typing {
                    format!("stopTyping {:?}\n", UiButton::Back)
                } else if self.browse_open {
                    format!("closeOverlay {:?}\nprevFilter {:?}\nnextFilter {:?}\n", UiButton::Back, UiButton::PageUp, UiButton::PageDown)
                } else {
                    String::new()
                };
                obj.insert("actionLines".into(), Value::String(lines));
                obj.insert("eraseIcon".into(), Value::String(ERASE_ICON.to_owned()));
                obj.insert(
                    "footerHelp".into(),
                    json!([{ "button": UiButton::Back.index() as i32, "label": if self.browse_open { "Close" } else { "Back" }, "enabled": true }]),
                );
            }
            self.insert_browse_fields(read, None, &mut out);
            return out;
        };

        let (db_group, yours_group, order, total, db_count, yours_count, active_count) = self.sorted_groups();
        let all_resolved = resolve_game_cheats(game);
        let focused_orig = self.focused_orig_index.filter(|k| order.contains(k)).or_else(|| order.first().copied());
        let focused_pos = focused_orig.and_then(|k| order.iter().position(|&x| x == k));
        let is_live_session = !self.session_game.is_empty() && self.session_game == game.path;
        let pending_count = self.pending_count();
        let pending_apply = pending_count > 0;
        let apply_label = if pending_count > 0 {
            format!("Apply ({pending_count})")
        } else {
            "Apply".to_owned()
        };

        let trail = eclipse_trail(&["Consoles", &game.console_name, &game.title, "Cheats"]);
        let db_match_text = match &game.db_file {
            Some((_, name, _)) => format!("Database match: {name}.cht"),
            None => "Database: No match".to_owned(),
        };
        let active_summary = format!("{active_count} of {total} active");
        let applied_sub = if pending_apply {
            format!(
                "{pending_count} unapplied {} \u{00B7} Press Apply or [Y]",
                if pending_count == 1 { "change" } else { "changes" }
            )
        } else if !self.working_master {
            "Master switch OFF \u{00B7} Cheats muted".to_owned()
        } else if is_live_session {
            "Applied live to running session".to_owned()
        } else {
            "Saved \u{00B7} Armed for next launch".to_owned()
        };
        let filters: Vec<Value> = FILTER_SPECS
            .iter()
            .enumerate()
            .map(|(i, (k, label))| {
                let count = match *k {
                    "database" => db_count,
                    "yours" => yours_count,
                    "active" => active_count,
                    _ => total,
                };
                json!({
                    "key": k,
                    "label": label,
                    "count": count.to_string(),
                    "active": *k == self.active_filter,
                    "focused": self.zone == Zone::Filters && self.filter_cursor == i,
                    "objectName": format!("filterPill.{k}"),
                    "labelObjectName": format!("filterWords.{k}"),
                })
            })
            .collect();

        let mut vis_idx = 0usize;
        let mut to_row_json = |c: &ResolvedCheat| {
            let cur = vis_idx;
            vis_idx += 1;
            json!({
                "key": c.orig_index.to_string(),
                "origIndex": c.orig_index,
                "visualIndex": cur,
                "name": c.name,
                "desc": c.desc,
                "on": c.on,
                "isLiveRam": c.is_live_ram,
                "badge": c.badge,
                "code": c.code,
                "focused": self.zone == Zone::Rows && focused_orig == Some(c.orig_index),
                "objectName": format!("cheatRow.{cur}"),
                "bgObjectName": format!("cheatRowBg.{cur}"),
                "ringObjectName": format!("cheatRowRing.{cur}"),
            })
        };

        let mut groups = Vec::new();
        if !db_group.is_empty() {
            let rows: Vec<Value> = db_group.iter().map(&mut to_row_json).collect();
            groups.push(json!({ "title": format!("From the database \u{00B7} {}", db_group.len()), "rows": rows, "objectName": "groupLabel.database" }));
        }
        if !yours_group.is_empty() {
            let rows: Vec<Value> = yours_group.iter().map(&mut to_row_json).collect();
            groups.push(json!({ "title": format!("Yours \u{00B7} {}", yours_group.len()), "rows": rows, "objectName": "groupLabel.yours" }));
        }

        let focused_cheat = focused_orig.and_then(|idx| all_resolved.iter().find(|c| c.orig_index == idx));
        let can_remove_focused = self.can_remove_focused();
        let inspector = match focused_cheat {
            Some(c) => {
                let takes_effect = if !self.working_master {
                    "Paused while master switch is off"
                } else if pending_apply {
                    "Pending Apply"
                } else if is_live_session {
                    "Immediately in running session"
                } else {
                    "Next launch"
                };
                let origin = if c.from_db {
                    game.db_file.as_ref().map(|(_, f, _)| format!("{f}.cht")).unwrap_or_else(|| "Database".to_owned())
                } else {
                    "Entered by you".to_owned()
                };
                let conflicts = find_conflicts(c, &all_resolved);
                let mut facts = vec![
                    json!({ "label": "Takes effect", "value": takes_effect, "mono": false, "planet": -3 }),
                    json!({ "label": "Origin", "value": origin, "mono": c.from_db, "planet": -3 }),
                    json!({ "label": "Core codec", "value": game.codecs_summary, "mono": false, "planet": game.planet }),
                ];
                if !conflicts.is_empty() {
                    facts.push(json!({ "label": "Not with", "value": conflicts.join(", "), "mono": false, "planet": -3 }));
                }
                json!({
                    "empty": false,
                    "hasCheat": true,
                    "canRemove": can_remove_focused,
                    "eyebrow": "FOCUSED CHEAT",
                    "name": c.name,
                    "stateTag": c.state_tag,
                    "stateActive": c.on,
                    "code": c.code,
                    "decoded": c.decoded,
                    "sentence": c.desc,
                    "facts": facts,
                    "editLabel": "Edit Cheat",
                    "duplicateLabel": "Duplicate",
                    "removeLabel": "Remove",
                })
            }
            None => json!({
                "empty": true,
                "hasCheat": false,
                "canRemove": false,
                "eyebrow": "FOCUSED CHEAT",
                "name": if total == 0 { "No cheats in this game's list" } else { "No cheats match this filter" },
                "stateTag": "",
                "stateActive": false,
                "code": "\u{2014}",
                "decoded": "",
                "sentence": if total == 0 {
                    "Add a custom code or load a .cht file to get started."
                } else {
                    "Choose another filter tab with LB or RB."
                },
                "facts": [
                    { "label": "Core codec", "value": game.codecs_summary, "mono": false, "planet": game.planet }
                ],
                "editLabel": "Edit Cheat",
                "duplicateLabel": "Duplicate",
                "removeLabel": "Remove",
            }),
        };

        let db_added = all_resolved.iter().filter(|c| c.from_db).count();
        let cht_total = game.cht_entries.len();
        let meter_pct = if cht_total > 0 { (db_added as f64 / cht_total as f64).min(1.0) } else { 0.0 };
        let newest_words = read.newest.map(format_epoch_date).unwrap_or_default();
        let db_copy = if let Some(err) = read.db_error.as_ref() {
            err.clone()
        } else if !read.exists {
            format!("No cheat database in {}. Download it to browse .cht files offline.", read.directory)
        } else if let Some((_, file_name, _)) = &game.db_file {
            if newest_words.is_empty() {
                format!("{db_added} of {cht_total} codes from {file_name}.cht are in your list. Database holds {} files.", grouped(read.files))
            } else {
                format!("{db_added} of {cht_total} codes from {file_name}.cht are in your list. Database holds {} files \u{00B7} newest {newest_words}.", grouped(read.files))
            }
        } else if newest_words.is_empty() {
            format!("No .cht match for this game. Database holds {} files.", grouped(read.files))
        } else {
            format!("No .cht match for this game. Database holds {} files \u{00B7} newest {newest_words}.", grouped(read.files))
        };

        let mut help = Vec::new();
        if self.browse_open {
            if self.browse_typing {
                eclipse_help_entry(&mut help, UiButton::Accept, None, "Type");
                eclipse_help_entry(&mut help, UiButton::Back, None, "Delete");
                eclipse_help_entry(&mut help, UiButton::Screensaver, None, "Done");
            } else {
                let a_words = match self.browse_zone {
                    BrowseZone::Search => "Search",
                    BrowseZone::SelectAll => "Toggle all",
                    BrowseZone::Target => "Next game",
                    BrowseZone::ImportSelected => "Import selected",
                    BrowseZone::ImportAll => "Import all",
                    BrowseZone::Close => "Close",
                    BrowseZone::Systems | BrowseZone::Files | BrowseZone::Mode => "Select",
                    BrowseZone::Entries => "Add or switch",
                };
                eclipse_help_entry(&mut help, UiButton::Accept, None, a_words);
                if self.browse_zone == BrowseZone::Entries {
                    eclipse_help_entry(&mut help, UiButton::Screensaver, None, "Check");
                }
                eclipse_help_entry(&mut help, UiButton::PageUp, Some(UiButton::PageDown), "Mode");
                eclipse_help_entry(&mut help, UiButton::Back, None, "Close");
            }
        } else if self.editor_open {
            if self.editor_typing {
                eclipse_help_entry(&mut help, UiButton::Accept, None, "Type");
                eclipse_help_entry(&mut help, UiButton::Back, None, "Delete");
                eclipse_help_entry(&mut help, UiButton::Screensaver, None, "Done");
            } else {
                eclipse_help_entry(&mut help, UiButton::Accept, None, if self.editor_field <= 1 { "Edit field" } else { "Confirm" });
                eclipse_help_entry(&mut help, UiButton::Back, None, "Cancel");
            }
        } else {
            let a_label = match self.zone {
                Zone::SystemRail => "Filter system",
                Zone::GameRail => "Select game",
                Zone::Filters => "Apply filter",
                Zone::Rows => focused_cheat.map_or("Toggle", |c| if c.on { "Turn off" } else { "Turn on" }),
                Zone::MiddleActions => match self.mid_action_cursor {
                    0 => apply_label.as_str(),
                    1 => "Add code",
                    2 => "Load .cht",
                    3 => "Save .cht",
                    4 => "Remove",
                    _ => "Disable All",
                },
                Zone::LiveSearch => "Live Search",
                Zone::Master => if self.working_master { "Turn off all" } else { "Turn on all" },
                Zone::InspectorActions => match self.inspector_cursor {
                    0 => "Edit Cheat",
                    1 => "Duplicate",
                    _ => "Remove",
                },
                Zone::DbActions => match self.db_action_cursor {
                    0 => "Browse DB",
                    1 => update_label,
                    _ => "Prune DB",
                },
                Zone::AddCard => "Add code",
            };
            eclipse_help_entry(&mut help, UiButton::Accept, None, a_label);
            eclipse_help_entry(&mut help, UiButton::Search, None, &apply_label);
            let x_label = if matches!(self.zone, Zone::Rows | Zone::InspectorActions) && focused_cheat.is_some() {
                "Edit"
            } else {
                "Add"
            };
            eclipse_help_entry(&mut help, UiButton::Screensaver, None, x_label);
            eclipse_help_entry(&mut help, UiButton::PageUp, Some(UiButton::PageDown), "Tab");
            eclipse_help_entry(&mut help, UiButton::Back, None, "Back");
        }

        let position_counter = if order.is_empty() {
            "0 of 0".to_owned()
        } else {
            format!("{} of {}", focused_pos.unwrap_or(0) + 1, order.len())
        };
        let action_lines = if self.browse_typing || self.editor_typing {
            format!("stopTyping {:?}\n", UiButton::Back)
        } else if self.browse_open {
            format!(
                "closeOverlay {:?}\nprevFilter {:?}\nnextFilter {:?}\nprevGame {:?}\nnextGame {:?}\n{ACT_MORE} {:?}\n",
                UiButton::Back,
                UiButton::PageUp,
                UiButton::PageDown,
                UiButton::First,
                UiButton::Last,
                UiButton::Screensaver,
            )
        } else if self.editor_open {
            format!("closeOverlay {:?}\n", UiButton::Back)
        } else {
            let mut lines = format!(
                "{ACT_MASTER} {:?}\nprevFilter {:?}\nnextFilter {:?}\nprevGame {:?}\nnextGame {:?}\n{ACT_APPLY} {:?}\n{ACT_ADD} {:?}\n{ACT_MORE} {:?}\n",
                UiButton::Menu,
                UiButton::PageUp,
                UiButton::PageDown,
                UiButton::First,
                UiButton::Last,
                UiButton::Search,
                UiButton::Options,
                UiButton::Screensaver,
            );
            if pending_apply {
                lines.push_str(&format!("{ACT_BACK} {:?}\n", UiButton::Back));
            }
            lines
        };

        let system_counts = self.system_ids();
        let mut system_filters = vec![json!({
            "id": "",
            "objectName": "cheatsSysFilter.all",
            "label": "All Systems",
            "displayLabel": "All Systems",
            "count": read.games.len(),
            "active": self.system_filter.is_empty(),
            "focused": self.zone == Zone::SystemRail && self.sys_rail_cursor == 0,
        })];
        for (idx, (id, label, count)) in system_counts.into_iter().enumerate() {
            system_filters.push(json!({
                "id": id,
                "objectName": format!("cheatsSysFilter.{id}"),
                "label": label,
                "displayLabel": label,
                "count": count,
                "active": self.system_filter.eq_ignore_ascii_case(&id),
                "focused": self.zone == Zone::SystemRail && self.sys_rail_cursor == idx + 1,
            }));
        }
        let filtered_indices = self.filtered_game_indices();
        let games_strip: Vec<Value> = filtered_indices
            .iter()
            .enumerate()
            .map(|(fi, &gi)| {
                let g = &read.games[gi];
                let g_all = resolve_game_cheats(g);
                let g_active = g_all.iter().filter(|c| c.on).count();
                json!({
                    "objectName": format!("cheatsGameRail.{fi}"),
                    "path": g.path,
                    "title": g.title,
                    "systemBadge": g.system_badge,
                    "activeCount": g_active,
                    "totalCount": g_all.len(),
                    "countLine": format!("{} \u{00B7} {}/{} on", g.system_badge, g_active, g_all.len()),
                    "selected": g.path == game.path,
                    "focused": self.zone == Zone::GameRail && self.game_rail_cursor == fi,
                })
            })
            .collect();
        let ui_labels = ui_labels_json();
        let db_card = json!({
            "title": "Local cheat database",
            "attributionTag": short_attribution(&read.attribution, read.exists),
            "dbBadge": db_badge,
            "meterPct": meter_pct,
            "copy": db_copy,
            "showBrowse": cht_total > 0 || !read.db_entries.is_empty(),
            "browseLabel": "Browse DB",
            "updateLabel": update_label,
            "showPrune": read.exists,
            "canPrune": read.exists && !downloading && !self.pruning,
            "pruneLabel": "Prune DB",
            "downloading": downloading,
            "pruning": self.pruning,
            "statusNote": self.status_note,
        });
        let add_card = json!({
            "pill": "VIEW",
            "title": "Add a cheat code\u{2026}",
            "copy": "Type a Game Genie, Action Replay, or raw address:value code.",
            "focused": self.zone == Zone::AddCard,
        });
        let mut out = json!({
            "ready": true,
            "hasGame": true,
            "percentSuffix": "%",
            "actionLines": action_lines,
            "trail": trail,
            "gameTitle": game.title,
            "systemBadge": game.system_badge,
            "cover": game.cover,
            "coreText": format!("Core: {}", game.core_name),
            "planet": game.planet,
            "listPathText": format!("List: {}", game.list_path_display),
            "dbMatchText": db_match_text,
            "dotSep": "\u{00B7}",
            "multiGame": read.games.len() > 1,
            "activeSummary": active_summary,
            "appliedSub": applied_sub,
            "pendingCount": pending_count,
            "pendingApply": pending_apply,
            "applyLabel": apply_label,
            "canRemoveFocused": can_remove_focused,
            "leaveRequested": self.leave_requested,
            "masterHint": "MENU",
            "masterOn": self.working_master,
            "masterLabel": if self.working_master { "Cheats on" } else { "Cheats off" },
            "masterFocused": self.zone == Zone::Master,
        });
        {
            let obj = out.as_object_mut().expect("object");
            self.insert_cursor_fields(obj);
            obj.insert("filters".into(), Value::Array(filters));
            obj.insert("systemFilters".into(), Value::Array(system_filters));
            obj.insert("gamesStrip".into(), Value::Array(games_strip));
            obj.insert("canDisableAll".into(), Value::Bool(active_count > 0));
            obj.insert("canLiveSearch".into(), Value::Bool(is_live_session));
            obj.insert("ui".into(), ui_labels);
            obj.insert("sortCaption".into(), Value::String(SORT_CAPTION.to_owned()));
            obj.insert("groups".into(), Value::Array(groups));
            obj.insert(
                "emptyStateWords".into(),
                Value::String(
                    if total == 0 { "No cheats in this game's list yet." } else { "No cheats match this filter." }.to_owned(),
                ),
            );
            obj.insert("inspector".into(), inspector);
            obj.insert("dbCard".into(), db_card);
            obj.insert("addCard".into(), add_card);
            obj.insert("positionCounter".into(), Value::String(position_counter));
            obj.insert("focusedOrigIndex".into(), Value::from(focused_orig.map_or(-1i32, |i| i as i32)));
            obj.insert("focusedVisualIndex".into(), Value::from(focused_pos.map_or(-1i32, |i| i as i32)));
            obj.insert("editorOpen".into(), Value::Bool(self.editor_open));
            obj.insert("editorTitle".into(), Value::String(if self.editor_edit_orig.is_some() { "Edit cheat code" } else { "Add a cheat code" }.to_owned()));
            obj.insert("editorSubtitle".into(), Value::String(format!("Staged for {} ({})", game.list_path_display, game.console_name)));
            obj.insert("editorField".into(), Value::from(self.editor_field));
            obj.insert("editorTyping".into(), Value::Bool(self.editor_typing));
            obj.insert("editorDesc".into(), Value::String(self.editor_desc.clone()));
            obj.insert("editorCode".into(), Value::String(self.editor_code.clone()));
            obj.insert("editorError".into(), Value::String(self.editor_error.clone()));
            obj.insert("editorDescLabel".into(), Value::String("Description".to_owned()));
            obj.insert("editorDescHint".into(), Value::String("e.g. Infinite lives".to_owned()));
            obj.insert("editorCodeLabel".into(), Value::String("Cheat code".to_owned()));
            obj.insert("editorCodeHint".into(), Value::String("e.g. 7E00F2:04 or DD62-6DAD".to_owned()));
            obj.insert("editorSaveLabel".into(), Value::String(if self.editor_edit_orig.is_some() { "Update Cheat" } else { "Stage Cheat" }.to_owned()));
            obj.insert("editorCancelLabel".into(), Value::String("Cancel".to_owned()));
            obj.insert("eraseIcon".into(), Value::String(ERASE_ICON.to_owned()));
            obj.insert("footerHelp".into(), Value::Array(help));
        }
        self.insert_browse_fields(read, Some(game), &mut out);
        out
    }

    fn insert_cursor_fields(&self, obj: &mut serde_json::Map<String, Value>) {
        obj.insert("zoneCode".into(), Value::from(self.zone as i32));
        obj.insert("sysRailCursor".into(), Value::from(self.sys_rail_cursor));
        obj.insert("gameRailCursor".into(), Value::from(self.game_rail_cursor));
        obj.insert("midActionCursor".into(), Value::from(self.mid_action_cursor));
        obj.insert("inspectorCursor".into(), Value::from(self.inspector_cursor));
        obj.insert("dbActionCursor".into(), Value::from(self.db_action_cursor));
    }
}

fn short_attribution(raw: &str, exists: bool) -> String {
    if !exists {
        return "Not installed".to_owned();
    }
    if raw.contains("CC BY-SA 4.0") && raw.to_ascii_lowercase().contains("libretro") {
        "CC BY-SA 4.0 \u{00B7} libretro".to_owned()
    } else if raw.contains("MIT") && raw.to_ascii_lowercase().contains("libretro") {
        "MIT \u{00B7} libretro".to_owned()
    } else if raw.is_empty() {
        "Local DB".to_owned()
    } else {
        raw.lines().next().unwrap_or("Local DB").trim().chars().take(36).collect()
    }
}

fn ui_labels_json() -> Value {
    json!({
        "liveSearchLabel": "Live Search",
        "systemsHeading": "SYSTEMS",
        "gamesHeading": "GAMES",
        "addLabel": "+ Add",
        "loadChtLabel": "Load .cht",
        "saveChtLabel": "Save .cht",
        "removeLabel": "Remove",
        "disableAllLabel": "Disable All",
    })
}

pub(super) fn grouped(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn format_epoch_date(secs: i64) -> String {
    // Civil calendar conversion from Unix seconds (Howard Hinnant algorithm) in UTC.
    let days = secs.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mon = MONTHS.get((m - 1).clamp(0, 11) as usize).copied().unwrap_or("Jan");
    format!("{d} {mon} {y}")
}
