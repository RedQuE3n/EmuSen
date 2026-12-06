use super::{qobject, CardMeta, DialogMode, PickerGame, TypingMode, CARD_GLOWS};
use crate::clients::{app_settings, change_app_settings, SQLITE};
use crate::game_model::cover_url;
use crate::gamelists::Settings as CollectionSettings;
use crate::library::{title_of, Catalog};
use crate::search_eclipse::{cover_swatch, genre_groups, handle_grid_key, step_section_action};
use crate::words::games;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};
use emusen_platform_client::galaxia::consts::FILE_GAMES;
use emusen_platform_client::library::Library as PlatformLibrary;
use emusen_platform_client::{Lent, Platform};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

fn build_covers(paths: &[String], covers: &HashMap<&str, &str>, seed: usize) -> Vec<Value> {
    let found: Vec<String> = paths.iter().filter_map(|p| covers.get(p.as_str()).map(|c| cover_url(c))).take(3).collect();
    let offsets = [0usize, 3, 5];
    (0..3)
        .map(|slot| {
            let url = found.get(slot).map(String::as_str).unwrap_or("");
            cover_swatch(url, seed + offsets[slot])
        })
        .collect()
}

fn build_samples(paths: &[String], catalog: &Catalog, covers: &HashMap<&str, &str>) -> Vec<Value> {
    let by_path: HashMap<&str, &emusen_platform_client::library::GameFile> =
        catalog.games.iter().map(|g| (g.path.as_str(), g)).collect();
    let play_secs: HashMap<&str, i64> = catalog.plays.iter().map(|(p, pl)| (p.as_str(), pl.seconds)).collect();
    paths
        .iter()
        .take(4)
        .enumerate()
        .map(|(idx, path)| {
            let game = by_path.get(path.as_str()).copied();
            let title = title_of(path);
            let console = game.and_then(|g| g.system.as_deref()).unwrap_or("Library").to_owned();
            let secs = play_secs.get(path.as_str()).copied().unwrap_or(0);
            let played = if secs >= 3600 {
                format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
            } else if secs >= 60 {
                format!("{}m", secs / 60)
            } else {
                "Ready".to_owned()
            };
            let cover = covers.get(path.as_str()).map(|c| cover_url(c)).unwrap_or_default();
            json!({
                "path": path,
                "title": title,
                "console": console,
                "meta": format!("{console} · {played}"),
                "cover": cover,
                "swatch": cover_swatch(&cover, idx + 1),
            })
        })
        .collect()
}

fn ordered_paths(raw: &[String], live: &HashSet<&str>) -> Vec<String> {
    raw.iter().filter(|p| live.contains(p.as_str())).cloned().collect()
}

pub(super) fn load_collection_settings(platform_lib: &str) -> (CollectionSettings, HashSet<String>) {
    if platform_lib.is_empty() {
        return (CollectionSettings::from_json(&Value::Null), HashSet::new());
    }
    let Ok(p) = Platform::load(platform_lib) else {
        return (CollectionSettings::from_json(&Value::Null), HashSet::new());
    };
    let Ok(settings) = app_settings(&p) else {
        return (CollectionSettings::from_json(&Value::Null), HashSet::new());
    };
    let col = &settings["BigPictureCollections"];
    let parsed = CollectionSettings::from_json(col);
    let pinned_smart: HashSet<String> = col["PinnedSmartCollections"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
        .unwrap_or_else(|| [crate::library::FAVOURITES.to_owned()].into_iter().collect());
    (parsed, pinned_smart)
}

fn to_qlist(items: &[&str]) -> QStringList {
    let mut list = QStringList::default();
    for item in items {
        list.append(QString::from(*item));
    }
    list
}

pub(super) fn collect_cards(
    catalog: &Catalog,
    metadata: &[(String, crate::esde_shelves::Metadata)],
    col_settings: &CollectionSettings,
    pinned_smart: &HashSet<String>,
    overrides: &HashMap<String, bool>,
) -> (Vec<(CardMeta, Vec<Value>)>, usize, usize) {
    let live: HashSet<&str> = catalog.games.iter().map(|g| g.path.as_str()).collect();
    let covers: HashMap<&str, &str> = catalog.covers.iter().map(|(p, c)| (p.as_str(), c.as_str())).collect();
    let mut out: Vec<(CardMeta, Vec<Value>)> = Vec::new();
    let mut seed = 0usize;

    let fav_key = crate::library::FAVOURITES.to_owned();
    let fav_paths = ordered_paths(&catalog.favourites, &live);
    let fav_pinned = overrides.get(&fav_key).copied().unwrap_or_else(|| pinned_smart.contains(&fav_key));
    out.push((
        CardMeta {
            key: fav_key,
            collection_id: -1,
            name: "Favorites".to_owned(),
            count: fav_paths.len(),
            mutable: false,
            pinned: fav_pinned,
            desc: "Every game you have hearted across all systems, computed live.".to_owned(),
            glow: CARD_GLOWS[seed % CARD_GLOWS.len()],
            sample_games: build_samples(&fav_paths, catalog, &covers),
        },
        build_covers(&fav_paths, &covers, seed),
    ));
    seed += 1;

    let recent_key = crate::library::RECENT.to_owned();
    let recent_paths = ordered_paths(&catalog.recent, &live);
    let recent_pinned = overrides.get(&recent_key).copied().unwrap_or_else(|| pinned_smart.contains(&recent_key));
    out.push((
        CardMeta {
            key: recent_key,
            collection_id: -1,
            name: "Recently Played".to_owned(),
            count: recent_paths.len(),
            mutable: false,
            pinned: recent_pinned,
            desc: "Games launched recently across your consoles, newest first.".to_owned(),
            glow: CARD_GLOWS[seed % CARD_GLOWS.len()],
            sample_games: build_samples(&recent_paths, catalog, &covers),
        },
        build_covers(&recent_paths, &covers, seed),
    ));
    seed += 1;

    for (genre, paths) in genre_groups(metadata, &live) {
        let key = format!("genre:{genre}");
        let pinned = overrides.get(&key).copied().unwrap_or_else(|| pinned_smart.contains(&key));
        out.push((
            CardMeta {
                key,
                collection_id: -1,
                name: genre.clone(),
                count: paths.len(),
                mutable: false,
                pinned,
                desc: format!("Smart genre collection for {genre} titles across your library."),
                glow: CARD_GLOWS[seed % CARD_GLOWS.len()],
                sample_games: build_samples(&paths, catalog, &covers),
            },
            build_covers(&paths, &covers, seed),
        ));
        seed += 1;
    }
    let smart_count = out.len();

    for c in &catalog.collections {
        let key = format!("collection:{}", c.id);
        let members = ordered_paths(&c.members, &live);
        let pinned = overrides.get(&key).copied().unwrap_or_else(|| !col_settings.hidden_custom.contains(&c.id));
        out.push((
            CardMeta {
                key,
                collection_id: c.id,
                name: c.name.clone(),
                count: members.len(),
                mutable: true,
                pinned,
                desc: "Custom collection curated in your library. Editing lists never deletes ROM files.".to_owned(),
                glow: CARD_GLOWS[seed % CARD_GLOWS.len()],
                sample_games: build_samples(&members, catalog, &covers),
            },
            build_covers(&members, &covers, seed),
        ));
        seed += 1;
    }
    let custom_count = out.len() - smart_count;
    (out, smart_count, custom_count)
}

impl qobject::CollectionsEclipseModel {
    pub fn toggle_pin(mut self: Pin<&mut Self>) {
        let idx = self.focused.max(0) as usize;
        let Some(card) = self.cards.get(idx).cloned() else { return };
        let next_pinned = !card.pinned;
        self.as_mut().rust_mut().pinned_overrides.insert(card.key.clone(), next_pinned);
        let plat = self.platform_lib();
        if !plat.is_empty() {
            if let Ok(p) = Platform::load(&plat) {
                let key = card.key.clone();
                let cid = card.collection_id;
                let mutable = card.mutable;
                let _ = change_app_settings(&p, |settings| {
                    if !settings["BigPictureCollections"].is_object() {
                        settings["BigPictureCollections"] = json!({});
                    }
                    let col = &mut settings["BigPictureCollections"];
                    if mutable && cid >= 0 {
                        let mut hidden: Vec<i64> = col["HiddenCustomCollections"]
                            .as_array()
                            .map(|a| a.iter().filter_map(Value::as_i64).collect())
                            .unwrap_or_default();
                        hidden.retain(|&id| id != cid);
                        if !next_pinned {
                            hidden.push(cid);
                        }
                        col["HiddenCustomCollections"] = json!(hidden);
                    } else {
                        let mut pinned: Vec<String> = col["PinnedSmartCollections"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                            .unwrap_or_else(|| vec![crate::library::FAVOURITES.to_owned()]);
                        pinned.retain(|k| k != &key);
                        if next_pinned {
                            pinned.push(key);
                        }
                        col["PinnedSmartCollections"] = json!(pinned);
                    }
                });
            }
        }
        self.refresh();
    }

    pub fn start_create(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().typing_mode = TypingMode::Create;
        self.open_typing("New Custom List", "Give this collection a name.", "");
    }

    pub fn start_smart_rule(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().dialog_mode = DialogMode::Notice;
        self.open_dialog(
            "Smart Rule Builder (Planned)",
            "Favorites, Recently Played, and Genre lists update live from your library metadata. Custom smart rules are planned for a future update.",
            &["OK"],
            0,
        );
    }

    pub fn start_rename(mut self: Pin<&mut Self>) {
        let idx = self.focused.max(0) as usize;
        let Some(card) = self.cards.get(idx).cloned().filter(|c| c.mutable) else { return };
        self.as_mut().rust_mut().typing_mode = TypingMode::Rename { id: card.collection_id };
        let prompt = format!("Choose a new name for {}.", card.name);
        self.open_typing("Rename collection", &prompt, &card.name);
    }

    pub fn start_delete(mut self: Pin<&mut Self>) {
        let idx = self.focused.max(0) as usize;
        let Some(card) = self.cards.get(idx).cloned().filter(|c| c.mutable) else { return };
        self.as_mut().rust_mut().dialog_mode = DialogMode::ConfirmDelete { id: card.collection_id };
        let title = format!("Delete \"{}\"?", card.name);
        self.open_dialog(&title, "Games in this collection stay in your library.", &["Delete", "Cancel"], 1);
    }

    pub fn open_edit_games(mut self: Pin<&mut Self>) {
        let idx = self.focused.max(0) as usize;
        let Some(card) = self.cards.get(idx).cloned().filter(|c| c.mutable && c.collection_id >= 0) else { return };
        let Some(lib) = (unsafe { self.library.as_ref() }) else { return };
        let catalog = &lib.view().catalog;
        let members: HashSet<&str> = catalog
            .collections
            .iter()
            .find(|c| c.id == card.collection_id)
            .map(|c| c.members.iter().map(String::as_str).collect())
            .unwrap_or_default();
        let covers: HashMap<&str, &str> = catalog.covers.iter().map(|(p, c)| (p.as_str(), c.as_str())).collect();
        let mut games_list: Vec<PickerGame> = catalog
            .games
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let cov = covers.get(g.path.as_str()).map(|c| cover_url(c)).unwrap_or_default();
                let is_member = members.contains(g.path.as_str());
                PickerGame {
                    path: g.path.clone(),
                    title: title_of(&g.path),
                    console: g.system.clone().unwrap_or_else(|| "Library".to_owned()),
                    swatch: cover_swatch(&cov, i),
                    cover: cov,
                    selected: is_member,
                    initially_selected: is_member,
                }
            })
            .collect();
        games_list.sort_by(|a, b| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()));
        self.as_mut().rust_mut().picker_collection_id = card.collection_id;
        self.as_mut().rust_mut().picker_games = games_list;
        self.as_mut().rust_mut().picker_title = QString::from(format!("Edit Games · {}", card.name).as_str());
        self.as_mut().rust_mut().picker_open = true;
        self.as_mut().sync_picker_json();
        self.as_mut().picker_title_changed();
        self.as_mut().picker_open_changed();
    }

    fn sync_picker_json(mut self: Pin<&mut Self>) {
        let selected_count = self.picker_games.iter().filter(|g| g.selected).count() as i32;
        let rows: Vec<Value> = self
            .picker_games
            .iter()
            .enumerate()
            .map(|(i, g)| {
                json!({
                    "index": i,
                    "path": g.path,
                    "title": g.title,
                    "console": g.console,
                    "cover": g.cover,
                    "swatch": g.swatch,
                    "selected": g.selected,
                    "objectName": format!("pickerGame.{i}"),
                })
            })
            .collect();
        let json_str = QString::from(Value::Array(rows).to_string().as_str());
        self.as_mut().rust_mut().picker_games_json = json_str;
        self.as_mut().rust_mut().picker_selected_count = selected_count;
        self.as_mut().picker_games_json_changed();
        self.as_mut().picker_selected_count_changed();
    }

    pub fn toggle_picker_game(mut self: Pin<&mut Self>, index: i32) {
        if !self.picker_open || index < 0 {
            return;
        }
        let idx = index as usize;
        if let Some(g) = self.as_mut().rust_mut().picker_games.get_mut(idx) {
            g.selected = !g.selected;
            self.sync_picker_json();
        }
    }

    pub fn finish_picker(mut self: Pin<&mut Self>, save: bool) {
        let cid = self.picker_collection_id;
        let items = std::mem::take(&mut self.as_mut().rust_mut().picker_games);
        self.as_mut().rust_mut().picker_collection_id = -1;
        if self.picker_open {
            self.as_mut().rust_mut().picker_open = false;
            self.as_mut().picker_open_changed();
        }
        if !save || cid < 0 {
            return;
        }
        let added: Vec<String> = items.iter().filter(|g| g.selected && !g.initially_selected).map(|g| g.path.clone()).collect();
        let removed: Vec<String> = items.iter().filter(|g| !g.selected && g.initially_selected).map(|g| g.path.clone()).collect();
        if added.is_empty() && removed.is_empty() {
            return;
        }
        let plat = self.platform_lib();
        if !plat.is_empty() {
            if let Ok(p) = Platform::load(&plat) {
                if let (Ok(db_path), Ok(sqlite)) = (p.file(FILE_GAMES), Lent::open(SQLITE)) {
                    if let Ok(db) = PlatformLibrary::open(&p, &db_path, &sqlite) {
                        for path in &added {
                            let _ = db.change(&json!({ "op": "add_to_collection", "id": cid, "path": path }));
                        }
                        for path in &removed {
                            let _ = db.change(&json!({ "op": "remove_from_collection", "id": cid, "path": path }));
                        }
                    }
                }
            }
        }
        if !self.library.is_null() {
            unsafe { Pin::new_unchecked(&mut *self.library) }.refresh();
        }
    }

    pub fn open_sample_game(self: Pin<&mut Self>, path: &QString) {
        if !path.is_empty() && !self.screens.is_null() {
            unsafe { Pin::new_unchecked(&mut *self.screens) }.open_game(path);
        }
    }

    pub fn activate(mut self: Pin<&mut Self>) -> QString {
        let idx = self.focused.max(0) as usize;
        if idx >= self.cards.len() {
            self.as_mut().start_create();
            return QString::default();
        }
        QString::from(self.cards[idx].key.as_str())
    }

    pub fn manage(mut self: Pin<&mut Self>) {
        let idx = self.focused.max(0) as usize;
        let Some(card) = self.cards.get(idx).cloned() else { return };
        if !card.mutable {
            self.toggle_pin();
            return;
        }
        let msg = format!("{} in this collection. Renaming or removing it never deletes your games.", games(card.count));
        self.as_mut().rust_mut().dialog_mode = DialogMode::Manage { id: card.collection_id, name: card.name.clone() };
        self.open_dialog(&card.name, &msg, &["Rename", "Remove", "Cancel"], 2);
    }

    pub fn dialog_choose(mut self: Pin<&mut Self>, index: i32) {
        let mode = std::mem::take(&mut self.as_mut().rust_mut().dialog_mode);
        match (mode, index) {
            (DialogMode::Manage { id, name }, 0) => {
                self.as_mut().rust_mut().typing_mode = TypingMode::Rename { id };
                let prompt = format!("Choose a new name for {name}.");
                self.as_mut().open_typing("Rename collection", &prompt, &name);
                self.as_mut().close_dialog();
            }
            (DialogMode::Manage { id, name }, 1) => {
                self.as_mut().close_dialog();
                self.as_mut().rust_mut().pending_delete = Some((id, name));
            }
            (DialogMode::ConfirmDelete { id }, 0) => {
                self.as_mut().close_dialog();
                if !self.library.is_null() {
                    let lib = unsafe { Pin::new_unchecked(&mut *self.library) };
                    lib.delete_collection(id);
                }
            }
            _ => {
                self.as_mut().close_dialog();
            }
        }
    }

    pub fn dialog_settled(mut self: Pin<&mut Self>) {
        if let Some((id, name)) = self.as_mut().rust_mut().pending_delete.take() {
            self.as_mut().rust_mut().dialog_mode = DialogMode::ConfirmDelete { id };
            let title = format!("Remove \"{name}\"?");
            self.open_dialog(&title, "Games in this collection stay in your library.", &["Remove", "Keep it"], 1);
        }
    }

    pub fn finish_typing(mut self: Pin<&mut Self>, kept: bool, text: &QString) {
        let mode = std::mem::take(&mut self.as_mut().rust_mut().typing_mode);
        self.as_mut().close_typing();
        let name = text.to_string().trim().to_owned();
        if !kept || name.is_empty() || self.library.is_null() {
            return;
        }
        let lib = unsafe { Pin::new_unchecked(&mut *self.library) };
        match mode {
            TypingMode::Create => {
                self.as_mut().rust_mut().pending_select_name = Some(name.clone());
                lib.create_collection(&QString::from(name.as_str()));
            }
            TypingMode::Rename { id } => {
                self.as_mut().rust_mut().pending_select_name = Some(name.clone());
                lib.rename_collection(id, &QString::from(name.as_str()));
            }
        }
    }

    pub fn show_problem(mut self: Pin<&mut Self>, message: &QString) {
        let msg = message.to_string();
        if msg.is_empty() {
            return;
        }
        self.as_mut().rust_mut().pending_select_name = None;
        self.as_mut().rust_mut().dialog_mode = DialogMode::Notice;
        self.open_dialog("Collections", &msg, &["OK"], 0);
    }

    pub fn open_slot(mut self: Pin<&mut Self>, index: i32) {
        if index >= 0 && index != self.focused {
            self.as_mut().set_focused(index);
        }
        let target = self.as_mut().activate();
        if !target.is_empty() && !self.screens.is_null() {
            unsafe { Pin::new_unchecked(&mut *self.screens) }.open(&target);
        }
    }

    pub fn handle_action(mut self: Pin<&mut Self>, key: &QString) {
        let k = key.to_string();
        if step_section_action(self.screens, &k) {
            return;
        }
        match k.as_str() {
            crate::help::HOME if !self.screens.is_null() => unsafe { Pin::new_unchecked(&mut *self.screens) }.home(),
            "new" => self.as_mut().start_create(),
            "manage" => self.as_mut().manage(),
            "subtabPrev" | "subtabNext" => {
                const TABS: [&str; 3] = ["all", "smart", "custom"];
                let cur = self.filter.to_string();
                let at = TABS.iter().position(|t| *t == cur).unwrap_or(0);
                let delta: isize = if k == "subtabPrev" { -1 } else { 1 };
                let next = (at as isize + delta).rem_euclid(TABS.len() as isize) as usize;
                self.as_mut().set_filter(&QString::from(TABS[next]));
            }
            _ => {}
        }
    }

    pub fn handle_key(mut self: Pin<&mut Self>, key: i32) -> bool {
        let screens = self.screens;
        let mut this = self.as_mut();
        match crate::search_eclipse::qt_nav_key(key) {
            Some(crate::search_eclipse::NavKey::Accept) => {
                this.open_slot(-1);
                true
            }
            _ => handle_grid_key(key, screens, |dx, dy| this.as_mut().move_focus(dx, dy), || {}),
        }
    }

    fn open_dialog(mut self: Pin<&mut Self>, title: &str, message: &str, choices: &[&str], back: i32) {
        let mut r = self.as_mut().rust_mut();
        r.dialog_title = QString::from(title);
        r.dialog_message = QString::from(message);
        r.dialog_choices = to_qlist(choices);
        r.dialog_back_index = back;
        r.dialog_open = true;
        self.as_mut().dialog_title_changed();
        self.as_mut().dialog_message_changed();
        self.as_mut().dialog_choices_changed();
        self.as_mut().dialog_back_index_changed();
        self.as_mut().dialog_open_changed();
    }

    fn close_dialog(mut self: Pin<&mut Self>) {
        if self.dialog_open {
            self.as_mut().rust_mut().dialog_open = false;
            self.as_mut().dialog_open_changed();
        }
    }

    fn open_typing(mut self: Pin<&mut Self>, title: &str, prompt: &str, initial: &str) {
        let mut r = self.as_mut().rust_mut();
        r.typing_title = QString::from(title);
        r.typing_prompt = QString::from(prompt);
        r.typing_initial = QString::from(initial);
        r.typing_open = true;
        self.as_mut().typing_title_changed();
        self.as_mut().typing_prompt_changed();
        self.as_mut().typing_initial_changed();
        self.as_mut().typing_open_changed();
    }

    fn close_typing(mut self: Pin<&mut Self>) {
        if self.typing_open {
            self.as_mut().rust_mut().typing_open = false;
            self.as_mut().typing_open_changed();
        }
    }
}
