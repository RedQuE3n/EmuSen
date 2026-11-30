//! Eclipse 2.0 Collections hub view model and games.db collection flows.

use crate::clients::{app_settings, change_app_settings, SQLITE};
use crate::game_model::cover_url;
use crate::gamelists::Settings as CollectionSettings;
use crate::library::{title_of, Catalog};
use crate::search_eclipse::{cover_swatch, genre_groups, grid_step, handle_grid_key, help_entry, nav_sections, step_section_action, ECLIPSE_KEYBOARD_LAYOUTS};
use crate::words::games;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList, QVariant};
use emusen_kit_core::input::UiButton;
use emusen_platform_client::galaxia::consts::FILE_GAMES;
use emusen_platform_client::library::Library as PlatformLibrary;
use emusen_platform_client::{Lent, Platform};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const PLUS_ICON: &str = "M12 5v14M5 12h14";
const CARD_GLOWS: [&str; 5] = ["#F3C9D2", "#45C49E", "#60A5FA", "#E8B34B", "#A78BFA"];

#[derive(Clone, Debug)]
struct CardMeta {
    key: String,
    collection_id: i64,
    name: String,
    count: usize,
    mutable: bool,
    pinned: bool,
    desc: String,
    glow: &'static str,
    sample_games: Vec<Value>,
}

#[derive(Clone, Debug)]
struct PickerGame {
    path: String,
    title: String,
    console: String,
    cover: String,
    swatch: Value,
    selected: bool,
    initially_selected: bool,
}

#[derive(Clone, Debug, Default)]
enum DialogMode {
    #[default]
    None,
    Manage { id: i64, name: String },
    ConfirmDelete { id: i64 },
    Notice,
}

#[derive(Clone, Debug, Default)]
enum TypingMode {
    #[default]
    Create,
    Rename { id: i64 },
}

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

fn load_collection_settings(platform_lib: &str) -> (CollectionSettings, HashSet<String>) {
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

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("emusen-qt-models/src/library_model.cxxqt.h");
        type LibraryModel = crate::library_model::qobject::LibraryModel;
        include!("emusen-qt-models/src/screens.cxxqt.h");
        type Screens = crate::screens::qobject::Screens;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(*mut LibraryModel, library)]
        #[qproperty(*mut Screens, screens)]
        #[qproperty(i32, focused)]
        #[qproperty(QString, view, READ, NOTIFY)]
        #[qproperty(QVariant, meta, READ, NOTIFY)]
        #[qproperty(QString, cards_json, cxx_name = "cardsJson", READ, NOTIFY)]
        #[qproperty(QString, footer_right, cxx_name = "footerRight", READ, NOTIFY)]
        #[qproperty(i32, total_count, cxx_name = "totalCount", READ, NOTIFY)]
        #[qproperty(QString, footer_help, cxx_name = "footerHelp", READ, NOTIFY)]
        #[qproperty(QString, filter, READ, NOTIFY)]
        #[qproperty(bool, auto_visible, cxx_name = "autoVisible", READ, NOTIFY)]
        #[qproperty(bool, picker_open, cxx_name = "pickerOpen", READ, NOTIFY)]
        #[qproperty(QString, picker_title, cxx_name = "pickerTitle", READ, NOTIFY)]
        #[qproperty(QString, picker_games_json, cxx_name = "pickerGamesJson", READ, NOTIFY)]
        #[qproperty(i32, picker_selected_count, cxx_name = "pickerSelectedCount", READ, NOTIFY)]
        #[qproperty(QString, dialog_title, cxx_name = "dialogTitle", READ, NOTIFY)]
        #[qproperty(QString, dialog_message, cxx_name = "dialogMessage", READ, NOTIFY)]
        #[qproperty(QStringList, dialog_choices, cxx_name = "dialogChoices", READ, NOTIFY)]
        #[qproperty(i32, dialog_back_index, cxx_name = "dialogBackIndex", READ, NOTIFY)]
        #[qproperty(bool, dialog_open, cxx_name = "dialogOpen", READ, NOTIFY)]
        #[qproperty(bool, typing_open, cxx_name = "typingOpen", READ, NOTIFY)]
        #[qproperty(QString, typing_title, cxx_name = "typingTitle", READ, NOTIFY)]
        #[qproperty(QString, typing_prompt, cxx_name = "typingPrompt", READ, NOTIFY)]
        #[qproperty(QString, typing_initial, cxx_name = "typingInitial", READ, NOTIFY)]
        #[qproperty(QString, layouts, READ, CONSTANT)]
        type CollectionsEclipseModel = super::CollectionsEclipseModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        fn refresh(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "moveFocus"]
        fn move_focus(self: Pin<&mut CollectionsEclipseModel>, dx: i32, dy: i32);

        #[qinvokable]
        #[cxx_name = "focusSlot"]
        fn focus_slot(self: Pin<&mut CollectionsEclipseModel>, index: i32);

        #[qinvokable]
        fn activate(self: Pin<&mut CollectionsEclipseModel>) -> QString;

        #[qinvokable]
        fn manage(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "setFilter"]
        fn set_filter(self: Pin<&mut CollectionsEclipseModel>, filter: &QString);

        #[qinvokable]
        #[cxx_name = "toggleAutoVisible"]
        fn toggle_auto_visible(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "togglePin"]
        fn toggle_pin(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "startCreate"]
        fn start_create(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "startSmartRule"]
        fn start_smart_rule(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "startRename"]
        fn start_rename(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "startDelete"]
        fn start_delete(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "openEditGames"]
        fn open_edit_games(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "togglePickerGame"]
        fn toggle_picker_game(self: Pin<&mut CollectionsEclipseModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "finishPicker"]
        fn finish_picker(self: Pin<&mut CollectionsEclipseModel>, save: bool);

        #[qinvokable]
        #[cxx_name = "openSampleGame"]
        fn open_sample_game(self: Pin<&mut CollectionsEclipseModel>, path: &QString);

        #[qinvokable]
        #[cxx_name = "dialogChoose"]
        fn dialog_choose(self: Pin<&mut CollectionsEclipseModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "dialogSettled"]
        fn dialog_settled(self: Pin<&mut CollectionsEclipseModel>);

        #[qinvokable]
        #[cxx_name = "finishTyping"]
        fn finish_typing(self: Pin<&mut CollectionsEclipseModel>, kept: bool, text: &QString);

        #[qinvokable]
        #[cxx_name = "showProblem"]
        fn show_problem(self: Pin<&mut CollectionsEclipseModel>, message: &QString);

        #[qinvokable]
        #[cxx_name = "openSlot"]
        fn open_slot(self: Pin<&mut CollectionsEclipseModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "handleAction"]
        fn handle_action(self: Pin<&mut CollectionsEclipseModel>, key: &QString);

        #[qinvokable]
        #[cxx_name = "handleKey"]
        fn handle_key(self: Pin<&mut CollectionsEclipseModel>, key: i32) -> bool;
    }

    impl cxx_qt::Initialize for CollectionsEclipseModel {}
}

pub struct CollectionsEclipseModelRust {
    library: *mut qobject::LibraryModel,
    screens: *mut qobject::Screens,
    focused: i32,
    view: QString,
    meta: QVariant,
    cards_json: QString,
    footer_right: QString,
    total_count: i32,
    footer_help: QString,
    filter: QString,
    auto_visible: bool,
    picker_open: bool,
    picker_title: QString,
    picker_games_json: QString,
    picker_selected_count: i32,
    dialog_title: QString,
    dialog_message: QString,
    dialog_choices: QStringList,
    dialog_back_index: i32,
    dialog_open: bool,
    typing_open: bool,
    typing_title: QString,
    typing_prompt: QString,
    typing_initial: QString,
    layouts: QString,
    cards: Vec<CardMeta>,
    picker_collection_id: i64,
    picker_games: Vec<PickerGame>,
    pinned_overrides: HashMap<String, bool>,
    dialog_mode: DialogMode,
    typing_mode: TypingMode,
    pending_select_name: Option<String>,
    pending_delete: Option<(i64, String)>,
}

impl Default for CollectionsEclipseModelRust {
    fn default() -> Self {
        CollectionsEclipseModelRust {
            library: std::ptr::null_mut(),
            screens: std::ptr::null_mut(),
            focused: 0,
            view: QString::from("{}"),
            meta: crate::eclipse_list_model::json_to_variant("{}"),
            cards_json: QString::from("[]"),
            footer_right: QString::default(),
            total_count: 0,
            footer_help: QString::from("[]"),
            filter: QString::from("all"),
            auto_visible: true,
            picker_open: false,
            picker_title: QString::default(),
            picker_games_json: QString::from("[]"),
            picker_selected_count: 0,
            dialog_title: QString::default(),
            dialog_message: QString::default(),
            dialog_choices: QStringList::default(),
            dialog_back_index: -1,
            dialog_open: false,
            typing_open: false,
            typing_title: QString::default(),
            typing_prompt: QString::default(),
            typing_initial: QString::default(),
            layouts: QString::from(ECLIPSE_KEYBOARD_LAYOUTS),
            cards: Vec::new(),
            picker_collection_id: -1,
            picker_games: Vec::new(),
            pinned_overrides: HashMap::new(),
            dialog_mode: DialogMode::None,
            typing_mode: TypingMode::Create,
            pending_select_name: None,
            pending_delete: None,
        }
    }
}

impl cxx_qt::Initialize for qobject::CollectionsEclipseModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().refresh();
        self.as_mut().on_library_changed(|m| m.refresh()).release();
        self.as_mut().on_focused_changed(|m| m.sync_selection_and_footer()).release();
    }
}

fn to_qlist(items: &[&str]) -> QStringList {
    let mut list = QStringList::default();
    for item in items {
        list.append(QString::from(*item));
    }
    list
}

fn collect_cards(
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

pub struct CollectionItemData {
    pub id: String,
    pub name: String,
    pub count: i32,
    pub kind: String,
    pub subtitle: String,
}

pub struct CollectionsSnapshot {
    pub focused: i32,
    pub total_count: i32,
    pub footer_right: String,
    pub items: Vec<CollectionItemData>,
}

impl qobject::CollectionsEclipseModel {
    fn platform_lib(&self) -> String {
        unsafe { self.library.as_ref() }.map(|l| l.platform_library().to_string()).unwrap_or_default()
    }

    fn selected_aside_json(&self) -> Value {
        let focused = self.focused.clamp(0, self.cards.len().saturating_sub(1) as i32) as usize;
        let Some(card) = self.cards.get(focused) else {
            return Value::Null;
        };
        json!({
            "index": focused,
            "key": card.key,
            "collectionId": card.collection_id,
            "name": card.name,
            "desc": card.desc,
            "count": card.count,
            "countUpper": format!("{} GAMES", card.count),
            "mutable": card.mutable,
            "pinned": card.pinned,
            "kindBadge": if card.mutable { "CUSTOM COLLECTION" } else { "SMART COLLECTION" },
            "pinLabel": if card.pinned { "Unpin Home" } else { "Pin to Home" },
            "openLabel": format!("Open {}", card.name),
            "sampleGames": card.sample_games,
        })
    }

    pub fn snapshot(&self) -> CollectionsSnapshot {
        let lib = unsafe { self.library.as_ref() };
        let (col_settings, pinned_smart) = load_collection_settings(&self.platform_lib());
        let (built, smart_count, custom_count) = if let Some(lib) = lib {
            collect_cards(&lib.view().catalog, lib.effective_metadata(), &col_settings, &pinned_smart, &self.pinned_overrides)
        } else {
            collect_cards(&Catalog::default(), &[], &col_settings, &pinned_smart, &self.pinned_overrides)
        };
        let total = built.len();
        let items = built
            .into_iter()
            .map(|(meta, _)| {
                let kind = if meta.mutable { "yours" } else { "kept" };
                let pin_word = if meta.pinned { "Pinned to Home" } else { "Library List" };
                CollectionItemData {
                    id: meta.key,
                    name: meta.name,
                    count: meta.count as i32,
                    kind: kind.to_owned(),
                    subtitle: format!("{} · {pin_word}", games(meta.count)),
                }
            })
            .collect();
        let footer_right = format!("{total} Collections ({smart_count} Smart, {custom_count} Custom) · Editing lists never deletes ROM files");
        CollectionsSnapshot { focused: self.focused, total_count: total as i32, footer_right, items }
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        let lib = unsafe { self.library.as_ref() };
        let (col_settings, pinned_smart) = load_collection_settings(&self.platform_lib());
        let (all_built, smart_total, custom_total) = if let Some(lib) = lib {
            collect_cards(&lib.view().catalog, lib.effective_metadata(), &col_settings, &pinned_smart, &self.pinned_overrides)
        } else {
            collect_cards(&Catalog::default(), &[], &col_settings, &pinned_smart, &self.pinned_overrides)
        };
        let all_total = all_built.len();
        let filter_str = self.filter.to_string();
        let auto_visible = self.auto_visible;
        let built: Vec<(CardMeta, Vec<Value>)> = all_built
            .into_iter()
            .filter(|(m, _)| {
                if !auto_visible && !m.mutable {
                    return false;
                }
                match filter_str.as_str() {
                    "smart" => !m.mutable,
                    "custom" => m.mutable,
                    _ => true,
                }
            })
            .collect();
        let total = built.len();
        let pending = self.as_mut().rust_mut().pending_select_name.take();
        let mut next_focus = if total == 0 { 0 } else { self.focused.clamp(0, (total - 1) as i32) };
        if let Some(name) = pending {
            if let Some(idx) = built.iter().position(|(m, _)| m.mutable && m.name.eq_ignore_ascii_case(&name)) {
                next_focus = idx as i32;
            }
        }
        let mut card_meta = Vec::with_capacity(total);
        let mut cards_json = Vec::with_capacity(total);
        for (i, (meta, covers)) in built.into_iter().enumerate() {
            let pin_word = if meta.pinned { "Pinned to Home" } else { "Library List" };
            cards_json.push(json!({
                "kind": 0,
                "index": i,
                "key": meta.key,
                "collectionId": meta.collection_id,
                "name": meta.name,
                "meta": format!("{} · {pin_word}", games(meta.count)),
                "kindLabel": if meta.mutable { "Custom" } else { "Smart" },
                "mutable": meta.mutable,
                "pinned": meta.pinned,
                "glow": meta.glow,
                "covers": covers,
                "objectName": format!("collectionCard.{i}"),
            }));
            card_meta.push(meta);
        }
        self.as_mut().rust_mut().cards = card_meta;
        if self.focused != next_focus {
            self.as_mut().rust_mut().focused = next_focus;
            self.as_mut().focused_changed();
        }
        let total_i32 = total as i32;
        if self.total_count != total_i32 {
            self.as_mut().rust_mut().total_count = total_i32;
            self.as_mut().total_count_changed();
        }
        let cards_str = QString::from(Value::Array(cards_json).to_string().as_str());
        if self.cards_json != cards_str {
            self.as_mut().rust_mut().cards_json = cards_str;
            self.as_mut().cards_json_changed();
        }
        self.as_mut().write_meta(all_total, smart_total, custom_total);
        self.sync_footer();
    }

    fn write_meta(mut self: Pin<&mut Self>, all_total: usize, smart_total: usize, custom_total: usize) {
        let filter_str = self.filter.to_string();
        let auto_visible = self.auto_visible;
        let payload = json!({
            "navSections": nav_sections("collections"),
            "allCount": all_total,
            "smartCount": smart_total,
            "customCount": custom_total,
            "totalCount": self.cards.len(),
            "filter": filter_str,
            "autoVisible": auto_visible,
            "autoLabel": if auto_visible { "Auto-Lists: Visible" } else { "Auto-Lists: Hidden" },
            "subtabs": [
                { "key": "all", "label": format!("All Collections ({all_total})"), "active": filter_str == "all" },
                { "key": "smart", "label": format!("Smart Lists ({smart_total})"), "active": filter_str == "smart" },
                { "key": "custom", "label": format!("My Lists ({custom_total})"), "active": filter_str == "custom" },
            ],
            "selected": self.selected_aside_json(),
            "newCardLabel": "+ New Custom List",
            "smartRuleLabel": "+ Smart Rule",
            "accentTint": "#F3C9D2",
            "searchAction": "search",
            "allFilterKey": "all",
            "plannedBadge": "Planned",
            "editGamesLabel": "Edit Games",
            "renameLabel": "Rename",
            "deleteLabel": "Delete",
            "selectedSuffix": " selected",
            "checkMark": "\u{2713}",
            "cancelLabel": "Cancel",
            "saveChangesLabel": "Save Changes",
            "plusIcon": PLUS_ICON,
            "eraseIcon": crate::search_eclipse::ERASE_ICON,
            "keyPrefix": "collectionKey.",
            "keyRingPrefix": "collectionKeyRing.",
            "keyBgPrefix": "collectionKeyBg.",
            "keyTextPrefix": "collectionKeyText.",
            "actionLines": "previous PageUp\nnext PageDown\nsubtabPrev First\nsubtabNext Last\nnew Search\nmanage Screensaver\nhome Menu\n",
            "typingActionLines": "space Search\ndone Screensaver\n",
        });
        let meta_str = payload.to_string();
        let view_str = QString::from(meta_str.as_str());
        if self.view != view_str {
            self.as_mut().rust_mut().view = view_str;
            let meta_val = crate::eclipse_list_model::json_to_variant(&meta_str);
            self.as_mut().rust_mut().meta = meta_val;
            self.as_mut().meta_changed();
            self.as_mut().view_changed();
        }
    }

    fn sync_selection_and_footer(mut self: Pin<&mut Self>) {
        if let Ok(mut doc) = serde_json::from_str::<Value>(&self.view.to_string()) {
            doc["selected"] = self.selected_aside_json();
            let meta_str = doc.to_string();
            let view_str = QString::from(meta_str.as_str());
            if self.view != view_str {
                self.as_mut().rust_mut().view = view_str;
                let meta_val = crate::eclipse_list_model::json_to_variant(&meta_str);
                self.as_mut().rust_mut().meta = meta_val;
                self.as_mut().meta_changed();
                self.as_mut().view_changed();
            }
        }
        self.sync_footer();
    }

    fn sync_footer(mut self: Pin<&mut Self>) {
        let total = self.cards.len();
        let focused = self.focused.clamp(0, total.saturating_sub(1) as i32) as usize;
        let has_card = self.cards.get(focused).is_some();
        let footer_right = format!("{total} Collections · Editing lists never deletes ROM files");
        let help = vec![
            help_entry(UiButton::Accept, "Open Collection", has_card),
            help_entry(UiButton::Search, "New Collection", true),
            help_entry(UiButton::PageUp, "Switch Tab", true),
        ];
        let right_str = QString::from(footer_right.as_str());
        let help_str = QString::from(Value::Array(help).to_string().as_str());
        if self.footer_right != right_str {
            self.as_mut().rust_mut().footer_right = right_str;
            self.as_mut().footer_right_changed();
        }
        if self.footer_help != help_str {
            self.as_mut().rust_mut().footer_help = help_str;
            self.as_mut().footer_help_changed();
        }
    }

    pub fn move_focus(mut self: Pin<&mut Self>, dx: i32, dy: i32) {
        let slots = self.cards.len();
        if slots == 0 {
            return;
        }
        let next = grid_step(self.focused, slots, 2, dx, dy);
        if next >= 0 && next != self.focused {
            self.as_mut().set_focused(next);
        }
    }

    pub fn focus_slot(mut self: Pin<&mut Self>, index: i32) {
        if index >= 0 && (index as usize) < self.cards.len() && index != self.focused {
            self.as_mut().set_focused(index);
        }
    }

    pub fn set_filter(mut self: Pin<&mut Self>, filter: &QString) {
        let next = match filter.to_string().as_str() {
            "smart" => "smart",
            "custom" => "custom",
            _ => "all",
        };
        let q = QString::from(next);
        if self.filter != q {
            self.as_mut().rust_mut().filter = q;
            self.as_mut().filter_changed();
            self.as_mut().rust_mut().focused = 0;
            self.as_mut().focused_changed();
            self.refresh();
        }
    }

    pub fn toggle_auto_visible(mut self: Pin<&mut Self>) {
        let next = !self.auto_visible;
        self.as_mut().rust_mut().auto_visible = next;
        self.as_mut().auto_visible_changed();
        self.as_mut().rust_mut().focused = 0;
        self.as_mut().focused_changed();
        self.refresh();
    }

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
