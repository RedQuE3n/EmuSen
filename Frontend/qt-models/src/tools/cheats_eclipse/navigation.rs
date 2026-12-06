// Directional controller navigation across browse overlay, editor overlay, and main zones.

use super::*;
use crate::tools::Effect;

impl State {
    pub fn navigate(&mut self, dir: &str) -> Effect {
        if self.browse_open {
            if self.browse_typing {
                return Effect::Done;
            }
            let sys_len = self.read.as_ref().map_or(1, |r| r.db_systems.len() + 1);
            let files_len = self.browse_visible_indices().len();
            let entries_len = self.browse_entries.len();
            let multi_games = self.read.as_ref().is_some_and(|r| r.games.len() > 1);
            match dir {
                "up" => match self.browse_zone {
                    BrowseZone::Systems => {
                        if self.browse_sys_cursor > 0 {
                            self.browse_sys_cursor -= 1;
                        } else {
                            self.browse_zone = BrowseZone::Mode;
                        }
                    }
                    BrowseZone::Files => {
                        if self.browse_file_cursor > 0 {
                            self.browse_file_cursor -= 1;
                        } else {
                            self.browse_zone = BrowseZone::Mode;
                        }
                    }
                    BrowseZone::Entries => {
                        if self.browse_cursor > 0 {
                            self.browse_cursor -= 1;
                        } else {
                            self.browse_zone = BrowseZone::SelectAll;
                        }
                    }
                    BrowseZone::Target | BrowseZone::SelectAll => self.browse_zone = BrowseZone::Search,
                    BrowseZone::ImportSelected | BrowseZone::ImportAll => {
                        self.browse_zone = if entries_len > 0 { BrowseZone::Entries } else { BrowseZone::SelectAll };
                    }
                    BrowseZone::Mode | BrowseZone::Search | BrowseZone::Close => {}
                },
                "down" => match self.browse_zone {
                    BrowseZone::Mode => self.browse_zone = BrowseZone::Systems,
                    BrowseZone::Search => {
                        self.browse_zone = if files_len > 0 {
                            BrowseZone::Files
                        } else if multi_games {
                            BrowseZone::Target
                        } else if entries_len > 0 {
                            BrowseZone::SelectAll
                        } else {
                            BrowseZone::Systems
                        };
                    }
                    BrowseZone::Close => {
                        self.browse_zone = if entries_len > 0 {
                            BrowseZone::SelectAll
                        } else if files_len > 0 {
                            BrowseZone::Files
                        } else {
                            BrowseZone::Systems
                        };
                    }
                    BrowseZone::Systems => {
                        if self.browse_sys_cursor + 1 < sys_len {
                            self.browse_sys_cursor += 1;
                        }
                    }
                    BrowseZone::Files => {
                        if self.browse_file_cursor + 1 < files_len {
                            self.browse_file_cursor += 1;
                        }
                    }
                    BrowseZone::Target | BrowseZone::SelectAll => {
                        self.browse_zone = if entries_len > 0 {
                            BrowseZone::Entries
                        } else if files_len > 0 {
                            BrowseZone::Files
                        } else {
                            BrowseZone::Systems
                        };
                    }
                    BrowseZone::Entries => {
                        if self.browse_cursor + 1 < entries_len {
                            self.browse_cursor += 1;
                        } else {
                            self.browse_zone = BrowseZone::ImportSelected;
                        }
                    }
                    BrowseZone::ImportSelected | BrowseZone::ImportAll => {}
                },
                "left" => match self.browse_zone {
                    BrowseZone::Mode => {
                        if self.browse_mode_cursor > 0 {
                            self.browse_mode_cursor -= 1;
                        }
                    }
                    BrowseZone::Search => self.browse_zone = BrowseZone::Mode,
                    BrowseZone::Close => self.browse_zone = BrowseZone::Search,
                    BrowseZone::Files => self.browse_zone = BrowseZone::Systems,
                    BrowseZone::Entries => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Systems },
                    BrowseZone::Target => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Systems },
                    BrowseZone::SelectAll => {
                        self.browse_zone = if multi_games {
                            BrowseZone::Target
                        } else if files_len > 0 {
                            BrowseZone::Files
                        } else {
                            BrowseZone::Systems
                        };
                    }
                    BrowseZone::ImportSelected => self.browse_zone = if files_len > 0 { BrowseZone::Files } else { BrowseZone::Systems },
                    BrowseZone::ImportAll => self.browse_zone = BrowseZone::ImportSelected,
                    BrowseZone::Systems => {}
                },
                "right" => match self.browse_zone {
                    BrowseZone::Systems => {
                        self.browse_zone = if files_len > 0 {
                            BrowseZone::Files
                        } else if entries_len > 0 {
                            BrowseZone::Entries
                        } else {
                            BrowseZone::Mode
                        };
                    }
                    BrowseZone::Files => {
                        self.browse_zone = if entries_len > 0 {
                            BrowseZone::Entries
                        } else if multi_games {
                            BrowseZone::Target
                        } else {
                            BrowseZone::Close
                        };
                    }
                    BrowseZone::Mode => {
                        if self.browse_mode_cursor == 0 {
                            self.browse_mode_cursor = 1;
                        } else {
                            self.browse_zone = BrowseZone::Search;
                        }
                    }
                    BrowseZone::Search => self.browse_zone = BrowseZone::Close,
                    BrowseZone::Target => self.browse_zone = BrowseZone::SelectAll,
                    BrowseZone::ImportSelected => self.browse_zone = BrowseZone::ImportAll,
                    BrowseZone::Close | BrowseZone::SelectAll | BrowseZone::Entries | BrowseZone::ImportAll => {}
                },
                _ => {}
            }
            return Effect::Done;
        }
        if self.editor_open {
            if !self.editor_typing {
                match (self.editor_field, dir) {
                    (0, "down" | "right") => self.editor_field = 1,
                    (1, "up" | "left") => self.editor_field = 0,
                    (1, "down") => self.editor_field = 2,
                    (2, "up") | (3, "up") => self.editor_field = 1,
                    (2, "right") => self.editor_field = 3,
                    (3, "left") => self.editor_field = 2,
                    _ => {}
                }
            }
            return Effect::Done;
        }
        let (_, _, order, _, _, _, _) = self.sorted_groups();
        let has_game = self.current_game().is_some();
        let has_cheat = self.focused_orig_index.is_some();
        let sys_len = self.system_ids().len() + 1;
        let filtered_games = self.filtered_game_indices();
        let games_len = filtered_games.len();
        let mid_enabled = self.enabled_mid_actions();
        let db_enabled = self.enabled_db_actions(self.downloading);
        match dir {
            "up" => match self.zone {
                Zone::SystemRail => {
                    if self.sys_rail_cursor > 0 {
                        self.sys_rail_cursor -= 1;
                    } else if has_game {
                        self.zone = Zone::LiveSearch;
                    }
                }
                Zone::GameRail => {
                    if self.game_rail_cursor > 0 {
                        self.game_rail_cursor -= 1;
                        self.select_game_at_rail_cursor(&filtered_games);
                    } else {
                        self.zone = Zone::SystemRail;
                        self.sys_rail_cursor = sys_len.saturating_sub(1);
                    }
                }
                Zone::Filters => self.zone = Zone::LiveSearch,
                Zone::Rows => {
                    let pos = self.focused_orig_index.and_then(|k| order.iter().position(|&x| x == k)).unwrap_or(0);
                    if pos > 0 {
                        self.focused_orig_index = Some(order[pos - 1]);
                    } else {
                        self.zone = Zone::Filters;
                    }
                }
                Zone::MiddleActions => {
                    if let Some(&last) = order.last() {
                        self.focused_orig_index = Some(last);
                        self.zone = Zone::Rows;
                    } else {
                        self.zone = Zone::Filters;
                    }
                }
                Zone::LiveSearch => {}
                Zone::Master => self.zone = Zone::LiveSearch,
                Zone::InspectorActions => self.zone = Zone::Master,
                Zone::DbActions => {
                    if has_cheat {
                        self.zone = Zone::InspectorActions;
                    } else if has_game {
                        self.zone = Zone::Master;
                    }
                }
                Zone::AddCard => {
                    self.zone = Zone::DbActions;
                    if !db_enabled.contains(&self.db_action_cursor) {
                        self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                    }
                }
            },
            "down" => match self.zone {
                Zone::SystemRail => {
                    if self.sys_rail_cursor + 1 < sys_len {
                        self.sys_rail_cursor += 1;
                    } else if games_len > 0 {
                        self.zone = Zone::GameRail;
                        self.game_rail_cursor = self.game_rail_cursor.min(games_len - 1);
                    }
                }
                Zone::GameRail => {
                    if self.game_rail_cursor + 1 < games_len {
                        self.game_rail_cursor += 1;
                        self.select_game_at_rail_cursor(&filtered_games);
                    }
                }
                Zone::Filters => {
                    if let Some(first) = order.first().copied() {
                        self.focused_orig_index = Some(first);
                        self.zone = Zone::Rows;
                    } else if has_game {
                        self.zone = Zone::MiddleActions;
                        self.mid_action_cursor = mid_enabled.first().copied().unwrap_or(0);
                    }
                }
                Zone::Rows => {
                    let pos = self.focused_orig_index.and_then(|k| order.iter().position(|&x| x == k)).unwrap_or(0);
                    if pos + 1 < order.len() {
                        self.focused_orig_index = Some(order[pos + 1]);
                    } else {
                        self.zone = Zone::MiddleActions;
                        self.mid_action_cursor = mid_enabled.first().copied().unwrap_or(0);
                    }
                }
                Zone::MiddleActions => {}
                Zone::LiveSearch => {
                    self.zone = if has_game { Zone::Master } else { Zone::DbActions };
                }
                Zone::Master => {
                    if has_cheat {
                        self.zone = Zone::InspectorActions;
                        self.inspector_cursor = 0;
                    } else {
                        self.zone = Zone::DbActions;
                        self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                    }
                }
                Zone::InspectorActions => {
                    self.zone = Zone::DbActions;
                    self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                }
                Zone::DbActions => {
                    if has_game {
                        self.zone = Zone::AddCard;
                    }
                }
                Zone::AddCard => {}
            },
            "left" => match self.zone {
                Zone::SystemRail | Zone::GameRail => {}
                Zone::Filters => {
                    if self.filter_cursor > 0 {
                        self.filter_cursor -= 1;
                    } else {
                        self.zone = Zone::SystemRail;
                    }
                }
                Zone::Rows => {
                    self.zone = if games_len > 0 { Zone::GameRail } else { Zone::SystemRail };
                }
                Zone::MiddleActions => {
                    let pos = mid_enabled.iter().position(|&c| c == self.mid_action_cursor).unwrap_or(0);
                    if pos > 0 {
                        self.mid_action_cursor = mid_enabled[pos - 1];
                    } else {
                        self.zone = if games_len > 0 { Zone::GameRail } else { Zone::SystemRail };
                    }
                }
                Zone::LiveSearch => {
                    if has_game {
                        self.zone = Zone::Filters;
                    }
                }
                Zone::Master => {
                    self.zone = Zone::Filters;
                    self.filter_cursor = FILTER_SPECS.len() - 1;
                }
                Zone::InspectorActions => {
                    if self.inspector_cursor > 0 {
                        self.inspector_cursor -= 1;
                    } else {
                        self.zone = if !order.is_empty() { Zone::Rows } else { Zone::MiddleActions };
                    }
                }
                Zone::DbActions => {
                    let pos = db_enabled.iter().position(|&c| c == self.db_action_cursor).unwrap_or(0);
                    if pos > 0 {
                        self.db_action_cursor = db_enabled[pos - 1];
                    } else if !order.is_empty() {
                        self.zone = Zone::Rows;
                    } else if has_game {
                        self.zone = Zone::MiddleActions;
                    }
                }
                Zone::AddCard => {
                    self.zone = Zone::MiddleActions;
                    self.mid_action_cursor = mid_enabled.last().copied().unwrap_or(0);
                }
            },
            "right" => match self.zone {
                Zone::SystemRail => {
                    self.zone = if has_game { Zone::Filters } else { Zone::DbActions };
                }
                Zone::GameRail => {
                    if !order.is_empty() {
                        self.zone = Zone::Rows;
                    } else {
                        self.zone = Zone::MiddleActions;
                        self.mid_action_cursor = mid_enabled.first().copied().unwrap_or(0);
                    }
                }
                Zone::Filters => {
                    if self.filter_cursor + 1 < FILTER_SPECS.len() {
                        self.filter_cursor += 1;
                    } else {
                        self.zone = Zone::Master;
                    }
                }
                Zone::Rows => {
                    if has_cheat {
                        self.zone = Zone::InspectorActions;
                        self.inspector_cursor = 0;
                    } else {
                        self.zone = Zone::DbActions;
                        self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                    }
                }
                Zone::MiddleActions => {
                    let pos = mid_enabled.iter().position(|&c| c == self.mid_action_cursor).unwrap_or(0);
                    if pos + 1 < mid_enabled.len() {
                        self.mid_action_cursor = mid_enabled[pos + 1];
                    } else {
                        self.zone = Zone::DbActions;
                        self.db_action_cursor = db_enabled.first().copied().unwrap_or(1);
                    }
                }
                Zone::InspectorActions => {
                    if self.inspector_cursor < 2 {
                        self.inspector_cursor += 1;
                    }
                }
                Zone::DbActions => {
                    let pos = db_enabled.iter().position(|&c| c == self.db_action_cursor).unwrap_or(0);
                    if pos + 1 < db_enabled.len() {
                        self.db_action_cursor = db_enabled[pos + 1];
                    }
                }
                Zone::LiveSearch | Zone::Master | Zone::AddCard => {}
            },
            _ => {}
        }
        Effect::Done
    }
}
