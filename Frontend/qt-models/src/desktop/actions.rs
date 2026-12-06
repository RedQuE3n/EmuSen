use super::playing_settings::build_settings_json;
use super::qobject;
use super::types_chrome::{CachedInspector, DesktopState, DesktopWorkspaceData, SessionSnapshot, SORT_LABELS};
use super::workspace::{path_folder, project_desktop, project_workspace};
use crate::library::{seconds_played, GameFacts, LibraryView, ALL};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QString, QStringList};
use std::collections::{BTreeMap, HashSet};

fn to_qstring_list(items: &[String]) -> QStringList {
    let mut out = QList::<QString>::default();
    for item in items {
        out.append(QString::from(item.as_str()));
    }
    QStringList::from(&out)
}

impl qobject::DesktopModel {
    pub(super) fn session_snapshot(&self) -> SessionSnapshot {
        let Some(s) = (unsafe { self.session.as_ref() }) else {
            return SessionSnapshot::default();
        };
        SessionSnapshot {
            running: *s.running(),
            paused: *s.paused(),
            game: s.game().to_string(),
            console: s.console().to_string(),
            fps_words: s.fps_words().to_string(),
            status: s.status().to_string(),
            slot: *s.slot(),
            speed: *s.speed(),
            master_cheats: *s.master_cheats(),
            card_facts: s.card_facts().to_string(),
        }
    }

    pub fn set_view(mut self: Pin<&mut Self>, view: i32) {
        let changed = self.as_mut().rust_mut().state.set_view(view);
        if self.state.view == 2 {
            self.as_mut().clamp_desktop_settings_section();
        }
        if changed {
            let next = self.state.view;
            self.as_mut().rust_mut().view = next;
            self.as_mut().view_changed();
            self.refresh();
        }
    }

    pub fn set_sidebar_open(mut self: Pin<&mut Self>, open: bool) {
        if self.sidebar_open != open {
            self.as_mut().rust_mut().state.sidebar_open = open;
            self.as_mut().rust_mut().sidebar_open = open;
            self.as_mut().sidebar_open_changed();
        }
    }

    pub fn set_inspector_open(mut self: Pin<&mut Self>, open: bool) {
        if self.inspector_open != open {
            self.as_mut().rust_mut().state.inspector_open = open;
            self.as_mut().rust_mut().inspector_open = open;
            self.as_mut().inspector_open_changed();
        }
    }

    pub fn set_drawer_open(mut self: Pin<&mut Self>, open: bool) {
        if self.drawer_open != open {
            self.as_mut().rust_mut().state.drawer_open = open;
            self.as_mut().rust_mut().drawer_open = open;
            self.as_mut().drawer_open_changed();
        }
    }

    pub fn set_drawer_tab(mut self: Pin<&mut Self>, tab: i32) {
        let tab = tab.clamp(0, 3);
        if self.drawer_tab != tab {
            self.as_mut().rust_mut().state.drawer_tab = tab;
            self.as_mut().rust_mut().drawer_tab = tab;
            self.as_mut().drawer_tab_changed();
        }
    }

    pub fn set_debug_docked(mut self: Pin<&mut Self>, open: bool) {
        if self.debug_docked != open {
            self.as_mut().rust_mut().state.debug_docked = open;
            self.as_mut().rust_mut().debug_docked = open;
            self.as_mut().debug_docked_changed();
        }
    }

    pub fn toggle_debug_docked(mut self: Pin<&mut Self>) {
        let next = !self.debug_docked;
        self.as_mut().set_debug_docked(next);
    }

    pub fn set_console_key(mut self: Pin<&mut Self>, key: QString) {
        if self.console_key != key {
            self.as_mut().rust_mut().state.console_key = key.to_string();
            self.as_mut().rust_mut().console_key = key;
            self.as_mut().console_key_changed();
            self.refresh();
        }
    }

    pub fn set_filter_key(mut self: Pin<&mut Self>, key: QString) {
        if self.filter_key != key {
            self.as_mut().rust_mut().state.filter_key = key.to_string();
            self.as_mut().rust_mut().filter_key = key;
            self.as_mut().filter_key_changed();
            self.refresh();
        }
    }

    pub fn set_search_query(mut self: Pin<&mut Self>, query: QString) {
        if self.search_query != query {
            self.as_mut().rust_mut().state.search_query = query.to_string();
            self.as_mut().rust_mut().search_query = query;
            self.as_mut().search_query_changed();
            self.refresh();
        }
    }

    pub fn set_console_filter(mut self: Pin<&mut Self>, filter: QString) {
        if self.console_filter != filter {
            self.as_mut().rust_mut().state.console_filter = filter.to_string();
            self.as_mut().rust_mut().console_filter = filter;
            self.as_mut().console_filter_changed();
            self.refresh();
        }
    }

    pub fn set_console_scope(mut self: Pin<&mut Self>, scope: i32) {
        let scope = scope.clamp(0, 2);
        if self.console_scope != scope {
            self.as_mut().rust_mut().state.console_scope = scope;
            self.as_mut().rust_mut().console_scope = scope;
            self.as_mut().console_scope_changed();
            self.refresh();
        }
    }

    pub fn set_sort_index(mut self: Pin<&mut Self>, index: i32) {
        let index = index.clamp(0, (SORT_LABELS.len() - 1) as i32);
        if self.sort_index != index {
            self.as_mut().rust_mut().state.sort_index = index;
            self.as_mut().rust_mut().sort_index = index;
            self.as_mut().sort_index_changed();
            self.refresh();
        }
    }

    pub fn set_sort_ascending(mut self: Pin<&mut Self>, ascending: bool) {
        if self.sort_ascending != ascending {
            self.as_mut().rust_mut().state.sort_ascending = ascending;
            self.as_mut().rust_mut().sort_ascending = ascending;
            self.as_mut().sort_ascending_changed();
            self.refresh();
        }
    }

    pub fn set_selected_key(mut self: Pin<&mut Self>, key: QString) {
        if self.selected_key != key {
            self.as_mut().rust_mut().state.selected_key = key.to_string();
            self.as_mut().rust_mut().selected_key = key;
            self.as_mut().selected_key_changed();
            self.refresh();
        }
    }

    pub fn set_settings_filter(mut self: Pin<&mut Self>, filter: QString) {
        if self.settings_filter != filter {
            self.as_mut().rust_mut().state.settings_filter = filter.to_string();
            self.as_mut().rust_mut().settings_filter = filter;
            self.as_mut().settings_filter_changed();
            self.refresh();
        }
    }

    pub fn set_settings_modified_only(mut self: Pin<&mut Self>, modified: bool) {
        if self.settings_modified_only != modified {
            self.as_mut().rust_mut().state.settings_modified_only = modified;
            self.as_mut().rust_mut().settings_modified_only = modified;
            self.as_mut().settings_modified_only_changed();
            self.refresh();
        }
    }

    pub fn toggle_sidebar(mut self: Pin<&mut Self>) {
        let next = !self.sidebar_open;
        self.as_mut().set_sidebar_open(next);
    }

    pub fn toggle_inspector(mut self: Pin<&mut Self>) {
        let next = !self.inspector_open;
        self.as_mut().set_inspector_open(next);
    }

    pub fn toggle_drawer(mut self: Pin<&mut Self>) {
        let next = !self.drawer_open;
        self.as_mut().set_drawer_open(next);
        if next {
            if let Some(s) = unsafe { self.session.as_mut() } {
                unsafe { Pin::new_unchecked(s) }.refresh_facts();
            }
        }
    }

    pub fn open_drawer_tab(mut self: Pin<&mut Self>, tab: i32) {
        let tab = tab.clamp(0, 3);
        if self.drawer_open && self.drawer_tab == tab {
            self.as_mut().set_drawer_open(false);
        } else {
            self.as_mut().set_drawer_tab(tab);
            self.as_mut().set_drawer_open(true);
            if let Some(s) = unsafe { self.session.as_mut() } {
                unsafe { Pin::new_unchecked(s) }.refresh_facts();
            }
        }
    }

    pub fn select_console(self: Pin<&mut Self>, key: &QString) {
        self.set_console_key(key.clone());
    }

    pub fn step_sort(mut self: Pin<&mut Self>) {
        let next = (self.sort_index + 1) % SORT_LABELS.len() as i32;
        self.as_mut().set_sort_index(next);
    }

    pub fn sort_by_column(mut self: Pin<&mut Self>, column: i32) {
        let column = column.clamp(0, (SORT_LABELS.len() - 1) as i32);
        if self.sort_index == column {
            let asc = !self.sort_ascending;
            self.as_mut().set_sort_ascending(asc);
        } else {
            self.as_mut().rust_mut().state.sort_ascending = true;
            self.as_mut().rust_mut().sort_ascending = true;
            self.as_mut().sort_ascending_changed();
            self.as_mut().set_sort_index(column);
        }
    }

    pub fn select_game(self: Pin<&mut Self>, path: &QString) {
        self.set_selected_key(path.clone());
    }

    pub fn jump_letter(&self, letter: &QString) -> i32 {
        let target = letter.to_string().to_uppercase();
        let Some(lib) = (unsafe { self.library.as_ref() }) else { return -1 };
        let view = lib.view();
        for (idx, path) in self.visible_paths.iter().enumerate() {
            if let Some(g) = view.game(path) {
                if crate::listing::letter(&g.title) == target {
                    return idx as i32;
                }
            }
        }
        -1
    }

    pub fn mark_toggle(mut self: Pin<&mut Self>, path: &QString) {
        self.as_mut().rust_mut().state.toggle_mark(&path.to_string());
        self.as_mut().sync_marks();
        self.refresh();
    }

    pub fn mark_all(mut self: Pin<&mut Self>) {
        let paths = self.visible_paths.clone();
        self.as_mut().rust_mut().state.mark_all(&paths);
        self.as_mut().sync_marks();
        self.refresh();
    }

    pub fn clear_marked(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().state.clear_marks();
        self.as_mut().sync_marks();
        self.refresh();
    }

    fn sync_marks(mut self: Pin<&mut Self>) {
        let qlist = to_qstring_list(&self.state.marked_keys);
        let count = self.state.marked_keys.len() as i32;
        self.as_mut().rust_mut().marked_keys = qlist;
        self.as_mut().marked_keys_changed();
        if self.marked_count != count {
            self.as_mut().rust_mut().marked_count = count;
            self.as_mut().marked_count_changed();
        }
    }

    fn effective_selected_path(&self) -> String {
        let selected = self.selected_key.to_string();
        if !selected.is_empty() && self.visible_paths.iter().any(|p| p == &selected) {
            return selected;
        }
        self.visible_paths.first().cloned().unwrap_or_default()
    }

    pub fn batch_favourite(self: Pin<&mut Self>, on: bool) {
        let Some(lib) = (unsafe { self.library.as_mut() }) else { return };
        let favs: HashSet<String> = lib.view().catalog.favourites.iter().cloned().collect();
        let targets: Vec<String> = self
            .state
            .marked_keys
            .iter()
            .filter(|p| favs.contains(*p) != on)
            .cloned()
            .collect();
        unsafe { Pin::new_unchecked(lib) }.batch_favourite(targets, on);
    }

    pub fn toggle_selected_favourite(self: Pin<&mut Self>) {
        let target = self.effective_selected_path();
        if target.is_empty() {
            return;
        }
        if let Some(lib) = unsafe { self.library.as_mut() } {
            unsafe { Pin::new_unchecked(lib) }.toggle_favourite(&QString::from(target.as_str()));
        }
    }

    pub fn open_selected_folder(self: Pin<&mut Self>) {
        let target = self.effective_selected_path();
        let folder = path_folder(&target);
        if !folder.is_empty() {
            self.open_folder_requested(QString::from(folder.as_str()));
        }
    }

    pub fn open_debug(mut self: Pin<&mut Self>) {
        if self.view != 3 {
            let prev = self.view;
            self.as_mut().rust_mut().debug_return_view = prev;
        }
        self.as_mut().set_settings_tool(-1);
        self.as_mut().set_view(3);
        self.refresh();
    }

    pub fn sync_debug_screen(self: Pin<&mut Self>, active: bool) {
        if active {
            self.open_debug();
        }
    }

    pub fn close_debug(mut self: Pin<&mut Self>) {
        if self.view == 3 {
            let back = self.debug_return_view;
            self.as_mut().set_view(back);
            self.refresh();
        }
    }

    pub fn open_folder_for(self: Pin<&mut Self>, key: &str) -> bool {
        let target = if key.is_empty() { self.effective_selected_path() } else { key.to_owned() };
        let folder = path_folder(&target);
        if folder.is_empty() {
            return false;
        }
        self.open_folder_requested(QString::from(folder.as_str()));
        true
    }

    pub fn launch_from(self: Pin<&mut Self>, path: &str, state: &str) -> bool {
        if path.is_empty() {
            return false;
        }
        let resolved = if let Some(rest) = state.strip_prefix("state:") {
            let Ok(idx) = rest.parse::<usize>() else { return false };
            let Some(found) = self.cached.as_ref().filter(|c| c.path == path).and_then(|c| c.states.get(idx)).map(|s| s.path.clone()) else {
                return false;
            };
            found
        } else {
            state.to_owned()
        };
        self.launch_from_requested(QString::from(path), QString::from(resolved.as_str()));
        true
    }

    pub fn add_games_to_collection(self: Pin<&mut Self>, games: Vec<String>, collection_id: &str) -> bool {
        let Some(lib) = (unsafe { self.library.as_mut() }) else {
            return false;
        };
        if games.is_empty() {
            return false;
        }
        let pin = unsafe { Pin::new_unchecked(lib) };
        if collection_id == "favourites" {
            pin.batch_favourite(games, true);
            return true;
        }
        let raw = collection_id.strip_prefix("collection:").unwrap_or(collection_id);
        let Ok(id) = raw.parse::<i64>() else {
            return false;
        };
        pin.batch_add_to_collection(id, games);
        true
    }

    pub fn workspace_data(&self) -> DesktopWorkspaceData {
        let lib = unsafe { self.library.as_ref() };
        let empty = LibraryView::empty();
        let (view, meta) = match lib {
            Some(l) => (l.view(), l.effective_metadata()),
            None => (&empty, &[][..]),
        };
        let session = self.session_snapshot();
        let theme_name = self.theme_name.to_string();
        project_workspace(view, meta, &self.state, &session, &self.state_counts, self.cached.as_ref(), &theme_name, self.controllers)
    }

    pub fn state(&self) -> &DesktopState {
        &self.state
    }

    pub fn clear_filters(mut self: Pin<&mut Self>) {
        let mut changed = false;
        if self.state.filter_key != ALL {
            self.as_mut().rust_mut().state.filter_key = ALL.to_owned();
            self.as_mut().rust_mut().filter_key = QString::from(ALL);
            self.as_mut().filter_key_changed();
            changed = true;
        }
        if !self.state.search_query.is_empty() {
            self.as_mut().rust_mut().state.search_query.clear();
            self.as_mut().rust_mut().search_query = QString::default();
            self.as_mut().search_query_changed();
            changed = true;
        }
        if changed {
            self.refresh();
        }
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        if self.state.view == 2 {
            self.as_mut().clamp_desktop_settings_section();
        }
        let lib = unsafe { self.library.as_ref() };
        let empty = LibraryView::empty();
        let (view, meta, lib_ready) = match lib {
            Some(l) => (l.view(), l.effective_metadata(), !*l.loading()),
            None => (&empty, &[][..], false),
        };
        let game_count = view.catalog.games.len();
        let session = self.session_snapshot();
        let theme_name = self.theme_name.to_string();
        let proj = project_desktop(view, meta, &self.state, &session, &self.state_counts, self.cached.as_ref(), &theme_name, self.controllers);
        let effective = proj.effective_selected.clone();

        {
            let mut r = self.as_mut().rust_mut();
            r.visible_paths = proj.visible_paths;
            r.consoles_json = QString::from(proj.consoles_json.as_str());
            r.games_json = QString::from(proj.games_json.as_str());
            r.inspector_json = QString::from(proj.inspector_json.as_str());
            r.playing_json = QString::from(proj.playing_json.as_str());
            r.status_text = QString::from(proj.status_text.as_str());
            r.mode_badge = QString::from(proj.mode_badge.as_str());
            r.status_summary = QString::from(proj.status_summary.as_str());
            r.all_marked = proj.all_marked;
            let settings_ref = unsafe { r.settings.as_ref() };
            r.settings_json = QString::from(build_settings_json(settings_ref, &r.state.settings_filter, r.state.settings_tool_index).as_str());
        }
        self.as_mut().consoles_json_changed();
        self.as_mut().games_json_changed();
        self.as_mut().inspector_json_changed();
        self.as_mut().playing_json_changed();
        self.as_mut().settings_json_changed();
        self.as_mut().status_text_changed();
        self.as_mut().mode_badge_changed();
        self.as_mut().status_summary_changed();
        self.as_mut().all_marked_changed();

        let sig = (game_count, session.running, session.game.clone(), session.paused);
        if lib_ready && self.counts_sig.as_ref() != Some(&sig) {
            self.as_mut().rust_mut().counts_sig = Some(sig.clone());
            self.as_mut().ask_state_counts(sig);
        }
        if !effective.is_empty() && self.asking_path != effective && self.cached.as_ref().is_none_or(|c| c.path != effective) {
            self.ask_inspector_facts(&effective);
        }
    }

    fn ask_state_counts(self: Pin<&mut Self>, sig: (usize, bool, String, bool)) {
        let Some(lib) = (unsafe { self.library.as_ref() }) else { return };
        let Some(source) = lib.source() else { return };
        let games = lib.view().catalog.games.clone();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-ui-io", "desktop-states-worker", emusen_platform_client::diag::ThreadRole::UiWorker, move || {
            let mut counts = BTreeMap::new();
            for game in &games {
                let count = source.state_count(game).unwrap_or(0);
                if count > 0 {
                    counts.insert(game.path.clone(), count);
                }
            }
            let _ = qt.queue(move |mut model| {
                if model.counts_sig.as_ref() == Some(&sig) && model.state_counts != counts {
                    model.as_mut().rust_mut().state_counts = counts;
                    model.refresh();
                }
            });
        });
    }

    fn ask_inspector_facts(mut self: Pin<&mut Self>, path: &str) {
        let Some(lib) = (unsafe { self.library.as_ref() }) else { return };
        let Some(source) = lib.source() else { return };
        let view = lib.view();
        let Some(game) = view.catalog.games.iter().find(|g| g.path == path).cloned() else { return };
        let seconds = seconds_played(&view.catalog, path);
        let console = view.systems.iter().find(|s| Some(&s.id) == game.system.as_ref()).map(|s| s.console.clone()).unwrap_or_default();
        self.as_mut().rust_mut().asking_path = path.to_owned();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-ui-io", "desktop-facts-worker", emusen_platform_client::diag::ThreadRole::UiWorker, move || {
            let facts = crate::library::facts_of(source.as_ref(), &game, seconds).unwrap_or_else(|_| GameFacts { path: game.path.clone(), ..Default::default() });
            let size_bytes = std::fs::metadata(&game.path).ok().map(|m| m.len());
            let cheats_count = if console.is_empty() { 0 } else { source.cheats(&console, &game.path).unwrap_or(0) };
            let states = source.states(&game).unwrap_or_default();
            let cached = CachedInspector { path: game.path, facts, size_bytes, cheats_count, states };
            let _ = qt.queue(move |mut model| {
                if model.asking_path == cached.path {
                    model.as_mut().rust_mut().cached = Some(cached);
                    model.refresh();
                }
            });
        });
    }
}
