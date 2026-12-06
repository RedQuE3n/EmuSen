//! Eclipse 2.0 Collections hub view model and games.db collection flows.

use crate::library::Catalog;
use crate::search_eclipse::{grid_step, help_entry, nav_sections, ECLIPSE_KEYBOARD_LAYOUTS};
use crate::words::games;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList, QVariant};
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};
use std::collections::HashMap;

mod actions;
use actions::{collect_cards, load_collection_settings};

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
}
