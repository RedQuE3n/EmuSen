//! Full-screen Eclipse 2.0 categorized core settings workbench model (live Pause, Cores, and Settings > Consoles).

use crate::schema;
use crate::session_model::qobject::SessionModel;
use crate::settings_shown::planet_of;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_crystal_client::shapes::SettingRow;
use emusen_crystal_client::{Api, Runtime, Scope};
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

const PREFIX_THRESHOLD: usize = 8;
const EMPTY_MESSAGE: &str = "No configurable core options — uses hardware-accurate defaults.";

/// Caller origin for the Core Settings screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Caller {
    #[default]
    Pause,
    Cores,
    Settings,
}

impl Caller {
    pub fn as_str(self) -> &'static str {
        match self {
            Caller::Pause => "pause",
            Caller::Cores => "cores",
            Caller::Settings => "settings",
        }
    }

    pub fn eyebrow(self) -> &'static str {
        match self {
            Caller::Pause => "QUICK MENU / CORE OPTIONS",
            Caller::Cores => "TOOLS / CORES / CORE OPTIONS",
            Caller::Settings => "SETTINGS / CONSOLES / CORE OPTIONS",
        }
    }
}

/// Scope for reading and storing core option overrides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditScope {
    #[default]
    Console,
    Game,
}

impl EditScope {
    pub fn as_str(self) -> &'static str {
        match self {
            EditScope::Console => "console",
            EditScope::Game => "game",
        }
    }
}

/// Summary of one category tab in the left rail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryTab {
    pub id: String,
    pub label: String,
    pub count: usize,
    pub modified_count: usize,
}

/// One choice option shown in the right-hand inspector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceItem {
    pub value: String,
    pub label: String,
    pub current: bool,
    pub is_default: bool,
}

/// Projected setting row ready for JSON serialization and UI binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectedRow {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub value: String,
    pub display_value: String,
    pub default_value: String,
    pub default_label: String,
    pub is_modified: bool,
    pub is_switch: bool,
    pub is_on: bool,
    pub scope_badge: String,
    pub category: String,
    pub effect: String,
    pub effect_label: String,
    pub locked: bool,
    pub live_status: String,
    pub hint: String,
    pub note: String,
    pub choices: Vec<ChoiceItem>,
}

/// Pure state engine for the categorized Core Settings workbench.
#[derive(Clone, Debug, Default)]
pub struct CoreSettingsState {
    pub open: bool,
    pub caller: Caller,
    pub system: String,
    pub console_key: String,
    pub console_name: String,
    pub core_name: String,
    pub engine_id: String,
    pub game_path: String,
    pub game_title: String,
    pub planet: i32,
    pub is_libretro: bool,
    pub live: bool,
    pub scope: EditScope,
    pub focus_zone: i32,
    pub active_category_index: usize,
    pub focused_row_index: usize,
    pub schema: Vec<SettingRow>,
    pub console_values: BTreeMap<String, String>,
    pub game_values: BTreeMap<String, String>,
    pub notice: String,
}

fn normalized_effect(row: &SettingRow) -> (&'static str, &'static str) {
    match row.effect.as_deref().map(str::trim).unwrap_or("") {
        "accurate" => ("accurate", "Accurate"),
        "enhancement" => ("enhancement", "Enhancement"),
        "compromise" => ("compromise", "Compromise"),
        "unrated" => ("unrated", "Unrated"),
        _ if row.group.as_deref().is_some_and(|g| g.eq_ignore_ascii_case("Enhancements")) => ("enhancement", "Enhancement"),
        _ => ("unrated", "Unrated"),
    }
}

fn prefix_of(label: &str) -> Option<&str> {
    let split = label.split_once(": ").or_else(|| label.split_once(" - "))?;
    let prefix = split.0.trim();
    if prefix.is_empty() || prefix.len() > 28 { None } else { Some(prefix) }
}

fn category_id(label: &str) -> String {
    label
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_owned()
}

/// Filters out host-level console keys (`Engine`, `FirmwarePreference`, and save-media rows).
pub fn filter_core_rows(rows: Vec<SettingRow>, media_keys: &HashSet<String>) -> Vec<SettingRow> {
    rows.into_iter()
        .filter(|r| {
            r.key != crate::consoles::ENGINE_KEY
                && r.key != "FirmwarePreference"
                && !media_keys.contains(&r.key)
                && matches!(r.kind.as_str(), "switch" | "choice" | "count")
        })
        .collect()
}

fn explicit_category(r: &SettingRow) -> Option<&str> {
    r.category
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .or_else(|| r.group.as_deref().map(str::trim).filter(|g| !g.is_empty()))
}

/// Assigns each visible row to a category in schema order, extracting common prefixes when ungrouped rows exceed 8.
pub fn categorize_rows(rows: &[&SettingRow]) -> Vec<(String, Vec<usize>)> {
    let ungrouped_indices: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| explicit_category(r).is_none())
        .map(|(i, _)| i)
        .collect();

    let mut prefix_counts: BTreeMap<String, usize> = BTreeMap::new();
    if ungrouped_indices.len() > PREFIX_THRESHOLD {
        for &idx in &ungrouped_indices {
            if let Some(p) = prefix_of(&rows[idx].label) {
                *prefix_counts.entry(p.to_owned()).or_insert(0) += 1;
            }
        }
    }

    let mut order: Vec<String> = Vec::new();
    let mut buckets: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, row) in rows.iter().enumerate() {
        let cat = if let Some(g) = explicit_category(row) {
            g.to_owned()
        } else if ungrouped_indices.len() > PREFIX_THRESHOLD {
            match prefix_of(&row.label).filter(|p| prefix_counts.get(*p).copied().unwrap_or(0) >= 2) {
                Some(p) => p.to_owned(),
                None => "General".to_owned(),
            }
        } else {
            "General".to_owned()
        };
        if !buckets.contains_key(&cat) {
            order.push(cat.clone());
        }
        buckets.entry(cat).or_default().push(idx);
    }

    order.into_iter().map(|cat| { let list = buckets.remove(&cat).unwrap_or_default(); (cat, list) }).collect()
}

impl CoreSettingsState {
    pub fn can_toggle_scope(&self) -> bool {
        !self.game_path.is_empty()
    }

    pub fn scope_label(&self) -> String {
        match self.scope {
            EditScope::Game => "This Game".to_owned(),
            EditScope::Console if !self.console_name.is_empty() => format!("All {} Games", self.console_name),
            EditScope::Console => "Console Default".to_owned(),
        }
    }

    pub fn header_title(&self) -> String {
        if self.core_name.is_empty() {
            "Core Options".to_owned()
        } else {
            format!("{} \u{00b7} Core Options", self.core_name)
        }
    }

    /// Resolves effective value for `key` under the active edit scope.
    pub fn effective_value(&self, key: &str, default: Option<&str>) -> String {
        if self.scope == EditScope::Game {
            if let Some(v) = self.game_values.get(key) {
                return v.clone();
            }
        }
        if let Some(v) = self.console_values.get(key) {
            return v.clone();
        }
        default.unwrap_or_default().to_owned()
    }

    fn visible_schema(&self) -> Vec<&SettingRow> {
        let val = |k: &str| {
            let def = self.schema.iter().find(|r| r.key == k).and_then(|r| r.default.as_deref());
            self.effective_value(k, def)
        };
        self.schema.iter().filter(|r| schema::applies(r, &val)).collect()
    }

    fn project_row(&self, row: &SettingRow, category: &str) -> ProjectedRow {
        let default_value = row.default.clone().unwrap_or_default();
        let default_label = schema::shown(row, &default_value);
        let value = self.effective_value(&row.key, row.default.as_deref());
        let display_value = schema::shown(row, &value);
        let has_game = self.game_values.contains_key(&row.key);
        let has_console = self.console_values.contains_key(&row.key);
        let is_modified = match self.scope {
            EditScope::Game => has_game || value != default_value,
            EditScope::Console => value != default_value,
        };
        let scope_badge = if self.scope == EditScope::Game && has_game {
            "Game Override".to_owned()
        } else if has_console && value != default_value {
            "Console".to_owned()
        } else {
            String::new()
        };
        let (effect, effect_label) = normalized_effect(row);
        let hint = row
            .hint
            .as_deref()
            .map(str::trim)
            .filter(|h| !h.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Default: {default_label}."));
        let note = row.note.as_deref().map(str::trim).unwrap_or_default().to_owned();
        let live_status = if row.locked {
            "Restart Required".to_owned()
        } else if self.live {
            "Applies Immediately".to_owned()
        } else {
            "Saved for Next Launch".to_owned()
        };
        let is_switch = row.kind == "switch";
        let is_on = schema::is_on(&value);
        let choices = match row.kind.as_str() {
            "switch" => {
                let def_on = schema::is_on(&default_value);
                vec![
                    ChoiceItem { value: "false".to_owned(), label: "Off".to_owned(), current: !is_on, is_default: !def_on },
                    ChoiceItem { value: "true".to_owned(), label: "On".to_owned(), current: is_on, is_default: def_on },
                ]
            }
            "choice" => {
                let vals = row.choices.as_deref().unwrap_or_default();
                let labels = row.choice_labels.as_deref().unwrap_or_default();
                vals.iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let lbl = labels.get(i).filter(|l| !l.is_empty()).cloned().unwrap_or_else(|| v.clone());
                        ChoiceItem { value: v.clone(), label: lbl, current: *v == value, is_default: *v == default_value }
                    })
                    .collect()
            }
            _ => vec![ChoiceItem { value: value.clone(), label: display_value.clone(), current: true, is_default: value == default_value }],
        };
        ProjectedRow {
            key: row.key.clone(),
            label: row.label.clone(),
            kind: row.kind.clone(),
            value,
            display_value,
            default_value,
            default_label,
            is_modified,
            is_switch,
            is_on,
            scope_badge,
            category: category.to_owned(),
            effect: effect.to_owned(),
            effect_label: effect_label.to_owned(),
            locked: row.locked,
            live_status,
            hint,
            note,
            choices,
        }
    }

    /// Computes all category tabs and the projected rows for the active category.
    pub fn build_view(&mut self) -> (Vec<CategoryTab>, Vec<ProjectedRow>) {
        let (tabs, active_rows, next_cat) = {
            let visible = self.visible_schema();
            let grouped = categorize_rows(&visible);
            if grouped.is_empty() {
                (Vec::new(), Vec::new(), 0usize)
            } else {
                let active_idx = self.active_category_index.min(grouped.len() - 1);
                let mut tabs = Vec::with_capacity(grouped.len());
                let mut active_rows = Vec::new();
                for (cat_idx, (cat_label, indices)) in grouped.iter().enumerate() {
                    let mut modified_count = 0usize;
                    for &row_idx in indices {
                        let pr = self.project_row(visible[row_idx], cat_label);
                        if pr.is_modified {
                            modified_count += 1;
                        }
                        if cat_idx == active_idx {
                            active_rows.push(pr);
                        }
                    }
                    tabs.push(CategoryTab {
                        id: category_id(cat_label),
                        label: cat_label.clone(),
                        count: indices.len(),
                        modified_count,
                    });
                }
                (tabs, active_rows, active_idx)
            }
        };
        self.active_category_index = next_cat;
        if active_rows.is_empty() {
            self.focused_row_index = 0;
        } else if self.focused_row_index >= active_rows.len() {
            self.focused_row_index = active_rows.len() - 1;
        }
        (tabs, active_rows)
    }

    pub fn focused_schema_row(&mut self) -> Option<SettingRow> {
        let (_, rows) = self.build_view();
        let key = rows.get(self.focused_row_index)?.key.clone();
        self.schema.iter().find(|r| r.key == key).cloned()
    }

    pub fn toggle_scope(&mut self) -> bool {
        if !self.can_toggle_scope() {
            return false;
        }
        self.scope = match self.scope {
            EditScope::Console => EditScope::Game,
            EditScope::Game => EditScope::Console,
        };
        self.notice.clear();
        true
    }

    pub fn step_category(&mut self, delta: i32) -> bool {
        let (tabs, _) = self.build_view();
        if tabs.len() < 2 {
            return false;
        }
        let next = (self.active_category_index as isize + delta as isize).rem_euclid(tabs.len() as isize) as usize;
        if next == self.active_category_index {
            return false;
        }
        self.active_category_index = next;
        self.focused_row_index = 0;
        self.notice.clear();
        true
    }

    pub fn select_category(&mut self, index: usize) -> bool {
        let (tabs, _) = self.build_view();
        if index >= tabs.len() {
            return false;
        }
        self.active_category_index = index;
        self.focused_row_index = 0;
        self.notice.clear();
        true
    }

    pub fn move_focus(&mut self, delta: i32) -> bool {
        let (tabs, rows) = self.build_view();
        if self.focus_zone == 0 {
            if tabs.is_empty() {
                return false;
            }
            let next = (self.active_category_index as i32 + delta).clamp(0, tabs.len() as i32 - 1) as usize;
            if next != self.active_category_index {
                self.active_category_index = next;
                self.focused_row_index = 0;
                self.notice.clear();
                return true;
            }
            return false;
        }
        if rows.is_empty() {
            return false;
        }
        let next = (self.focused_row_index as i32 + delta).clamp(0, rows.len() as i32 - 1) as usize;
        if next != self.focused_row_index {
            self.focused_row_index = next;
            self.notice.clear();
            return true;
        }
        false
    }

    pub fn move_zone(&mut self, delta: i32) -> bool {
        let (tabs, rows) = self.build_view();
        if delta > 0 && self.focus_zone == 0 && !rows.is_empty() {
            self.focus_zone = 1;
            return true;
        }
        if delta < 0 && self.focus_zone == 1 && !tabs.is_empty() {
            self.focus_zone = 0;
            return true;
        }
        false
    }

    /// Computes next value for `row_idx` stepped by `delta`, mutating in-memory map and returning `(key, next_value)`.
    pub fn step_row_value(&mut self, row_idx: usize, delta: i32) -> Option<(String, String)> {
        let (_, rows) = self.build_view();
        let target = rows.get(row_idx)?;
        let schema_row = self.schema.iter().find(|r| r.key == target.key)?.clone();
        if schema_row.locked {
            self.notice = "Locked while running — restart required to change.".to_owned();
            return None;
        }
        let now = self.effective_value(&schema_row.key, schema_row.default.as_deref());
        let next = schema::stepped(&schema_row, &now, delta)?;
        self.apply_local_value(&schema_row.key, Some(next.clone()));
        self.notice.clear();
        Some((schema_row.key, next))
    }

    /// Sets the focused row directly to `value`, returning `(key, value)` when accepted.
    pub fn set_focused_value(&mut self, value: &str) -> Option<(String, String)> {
        let schema_row = self.focused_schema_row()?;
        if schema_row.locked {
            self.notice = "Locked while running — restart required to change.".to_owned();
            return None;
        }
        self.apply_local_value(&schema_row.key, Some(value.to_owned()));
        self.notice.clear();
        Some((schema_row.key, value.to_owned()))
    }

    /// Resets focused row to its default in the active scope, returning the key cleared.
    pub fn reset_focused(&mut self) -> Option<String> {
        let schema_row = self.focused_schema_row()?;
        if schema_row.locked {
            self.notice = "Locked while running — restart required to reset.".to_owned();
            return None;
        }
        self.apply_local_value(&schema_row.key, None);
        self.notice = format!("Reset {} to default.", schema_row.label);
        Some(schema_row.key)
    }

    /// Resets all unlocked rows in the active scope, returning cleared keys.
    pub fn reset_all_unlocked(&mut self) -> Vec<String> {
        let keys: Vec<String> = self.schema.iter().filter(|r| !r.locked).map(|r| r.key.clone()).collect();
        for key in &keys {
            self.apply_local_value(key, None);
        }
        if !keys.is_empty() {
            self.notice = "All unlocked options reset to defaults.".to_owned();
        }
        keys
    }

    fn apply_local_value(&mut self, key: &str, value: Option<String>) {
        let map = match self.scope {
            EditScope::Game => &mut self.game_values,
            EditScope::Console => &mut self.console_values,
        };
        match value {
            Some(v) => {
                map.insert(key.to_owned(), v);
            }
            None => {
                map.remove(key);
            }
        }
    }

    pub fn categories_json(&mut self) -> String {
        let (tabs, _) = self.build_view();
        let arr: Vec<Value> = tabs
            .into_iter()
            .map(|t| json!({ "id": t.id, "label": t.label, "count": t.count, "modifiedCount": t.modified_count }))
            .collect();
        Value::Array(arr).to_string()
    }

    pub fn rows_json(&mut self) -> String {
        let (_, rows) = self.build_view();
        let arr: Vec<Value> = rows.into_iter().map(row_to_json).collect();
        Value::Array(arr).to_string()
    }

    pub fn focused_row_json(&mut self) -> String {
        let (_, rows) = self.build_view();
        rows.get(self.focused_row_index)
            .cloned()
            .map(row_to_json)
            .unwrap_or_else(|| json!({}))
            .to_string()
    }

    pub fn help_json(&self) -> String {
        let mut list = Vec::new();
        let push = |out: &mut Vec<Value>, btn: UiButton, pair: Option<UiButton>, label: &str| {
            out.push(json!({ "button": btn.index() as i32, "label": label, "pair": pair.map_or(-1, |p| p.index() as i32) }));
        };
        push(&mut list, UiButton::Accept, None, "Change");
        push(&mut list, UiButton::Back, None, "Back");
        push(&mut list, UiButton::Screensaver, None, "Reset Default");
        push(&mut list, UiButton::Search, None, "Reset All");
        push(&mut list, UiButton::PageUp, Some(UiButton::PageDown), "Category");
        if self.can_toggle_scope() {
            push(&mut list, UiButton::Options, None, "Scope");
        }
        Value::Array(list).to_string()
    }

    pub fn counter_text(&mut self) -> String {
        let (tabs, rows) = self.build_view();
        let total_mod: usize = tabs.iter().map(|t| t.modified_count).sum();
        if rows.is_empty() {
            return String::new();
        }
        let pos = format!("{} of {}", self.focused_row_index + 1, rows.len());
        if total_mod > 0 {
            format!("{pos} \u{00b7} {total_mod} modified")
        } else {
            pos
        }
    }
}

fn row_to_json(r: ProjectedRow) -> Value {
    let choices: Vec<Value> = r
        .choices
        .into_iter()
        .map(|c| json!({ "value": c.value, "label": c.label, "current": c.current, "isDefault": c.is_default }))
        .collect();
    let effect_tone = match r.effect.as_str() {
        "accurate" => 1,
        "enhancement" => 2,
        "compromise" => 3,
        _ => 0,
    };
    json!({
        "key": r.key,
        "label": r.label,
        "kind": r.kind,
        "value": r.value,
        "displayValue": r.display_value,
        "defaultValue": r.default_value,
        "defaultLabel": r.default_label,
        "isModified": r.is_modified,
        "isSwitch": r.is_switch,
        "isOn": r.is_on,
        "scopeBadge": r.scope_badge,
        "category": r.category,
        "effect": r.effect,
        "effectLabel": r.effect_label,
        "effectTone": effect_tone,
        "locked": r.locked,
        "liveStatus": r.live_status,
        "hint": r.hint,
        "note": r.note,
        "choices": choices,
    })
}

fn strip_engine_suffix(name: &str) -> String {
    let trimmed = crate::library::without_port_mark(name).trim();
    trimmed
        .strip_suffix(" Engine")
        .or_else(|| trimmed.strip_suffix(" engine"))
        .unwrap_or(trimmed)
        .trim_end()
        .to_owned()
}

fn media_keys_of(runtime: &Runtime, console: &str, schema: &[SettingRow]) -> HashSet<String> {
    let list = runtime
        .cards_op(emusen_crystal_client::consts::CARDS_LIST, &json!({ "console": console }))
        .ok()
        .flatten()
        .unwrap_or_default();
    let media = crate::cards::media(&list);
    let mut keys = HashSet::new();
    for m in &media {
        let k = crate::cards::keys(m, schema);
        if let Some(mode) = k.mode {
            keys.insert(mode.key.clone());
        }
        for slot in k.slots {
            keys.insert(slot.key.clone());
        }
    }
    keys
}

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("emusen-qt-models/src/session_model.cxxqt.h");
        type SessionModel = crate::session_model::qobject::SessionModel;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary")]
        #[qproperty(QString, cores)]
        #[qproperty(QString, world)]
        #[qproperty(*mut SessionModel, session)]
        #[qproperty(QString, test_schema_json, cxx_name = "testSchemaJson")]
        #[qproperty(bool, open, READ, NOTIFY)]
        #[qproperty(QString, caller, READ, NOTIFY)]
        #[qproperty(QString, system, READ, NOTIFY)]
        #[qproperty(QString, console_name, cxx_name = "consoleName", READ, NOTIFY)]
        #[qproperty(QString, core_name, cxx_name = "coreName", READ, NOTIFY)]
        #[qproperty(QString, game_title, cxx_name = "gameTitle", READ, NOTIFY)]
        #[qproperty(QString, eyebrow, READ, NOTIFY)]
        #[qproperty(QString, header_title, cxx_name = "headerTitle", READ, NOTIFY)]
        #[qproperty(i32, planet, READ, NOTIFY)]
        #[qproperty(bool, is_libretro, cxx_name = "isLibretro", READ, NOTIFY)]
        #[qproperty(bool, live, READ, NOTIFY)]
        #[qproperty(bool, can_toggle_scope, cxx_name = "canToggleScope", READ, NOTIFY)]
        #[qproperty(QString, scope, READ, NOTIFY)]
        #[qproperty(bool, scope_is_game, cxx_name = "scopeIsGame", READ, NOTIFY)]
        #[qproperty(QString, scope_label, cxx_name = "scopeLabel", READ, NOTIFY)]
        #[qproperty(i32, focus_zone, cxx_name = "focusZone", READ, NOTIFY)]
        #[qproperty(i32, active_category_index, cxx_name = "activeCategoryIndex", READ, NOTIFY)]
        #[qproperty(i32, focused_row_index, cxx_name = "focusedRowIndex", READ, NOTIFY)]
        #[qproperty(QString, categories_json, cxx_name = "categoriesJson", READ, NOTIFY)]
        #[qproperty(QString, rows_json, cxx_name = "rowsJson", READ, NOTIFY)]
        #[qproperty(QString, focused_row_json, cxx_name = "focusedRowJson", READ, NOTIFY)]
        #[qproperty(QString, help_json, cxx_name = "helpJson", READ, NOTIFY)]
        #[qproperty(QString, action_lines, cxx_name = "actionLines", READ, CONSTANT)]
        #[qproperty(QString, counter_text, cxx_name = "counterText", READ, NOTIFY)]
        #[qproperty(QString, empty_message, cxx_name = "emptyMessage", READ, CONSTANT)]
        #[qproperty(QString, labels_json, cxx_name = "labelsJson", READ, CONSTANT)]
        #[qproperty(QString, notice, READ, NOTIFY)]
        type CoreSettingsModel = super::CoreSettingsModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_name = "openLive"]
        fn open_live(self: Pin<&mut CoreSettingsModel>, system: &QString, core_name: &QString, game_path: &QString, game_title: &QString);

        #[qinvokable]
        #[cxx_name = "openForCore"]
        fn open_for_core(self: Pin<&mut CoreSettingsModel>, system: &QString, core_name: &QString);

        #[qinvokable]
        #[cxx_name = "openForConsole"]
        fn open_for_console(self: Pin<&mut CoreSettingsModel>, system: &QString);

        #[qinvokable]
        #[cxx_name = "toggleScope"]
        fn toggle_scope(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        #[cxx_name = "stepCategory"]
        fn step_category(self: Pin<&mut CoreSettingsModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "selectCategory"]
        fn select_category(self: Pin<&mut CoreSettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectRow"]
        fn select_row(self: Pin<&mut CoreSettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "moveFocus"]
        fn move_focus(self: Pin<&mut CoreSettingsModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "moveZone"]
        fn move_zone(self: Pin<&mut CoreSettingsModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "stepValue"]
        fn step_value(self: Pin<&mut CoreSettingsModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "stepRow"]
        fn step_row(self: Pin<&mut CoreSettingsModel>, index: i32, delta: i32);

        #[qinvokable]
        #[cxx_name = "activateCurrent"]
        fn activate_current(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        #[cxx_name = "activateRow"]
        fn activate_row(self: Pin<&mut CoreSettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "setChoiceValue"]
        fn set_choice_value(self: Pin<&mut CoreSettingsModel>, value: &QString);

        #[qinvokable]
        #[cxx_name = "resetCurrent"]
        fn reset_current(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        #[cxx_name = "resetAll"]
        fn reset_all(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        fn close(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        #[cxx_name = "handleKey"]
        fn handle_key(self: Pin<&mut CoreSettingsModel>, key: i32, modifiers: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "handleAction"]
        fn handle_action(self: Pin<&mut CoreSettingsModel>, key: &QString);

        #[qsignal]
        fn closed(self: Pin<&mut CoreSettingsModel>, caller: QString);

        #[qsignal]
        #[cxx_name = "settingChanged"]
        fn setting_changed(self: Pin<&mut CoreSettingsModel>, key: QString, value: QString);
    }
}

pub struct CoreSettingsModelRust {
    platform_library: QString,
    cores: QString,
    world: QString,
    session: *mut SessionModel,
    test_schema_json: QString,
    open: bool,
    caller: QString,
    system: QString,
    console_name: QString,
    core_name: QString,
    game_title: QString,
    eyebrow: QString,
    header_title: QString,
    planet: i32,
    is_libretro: bool,
    live: bool,
    can_toggle_scope: bool,
    scope: QString,
    scope_is_game: bool,
    scope_label: QString,
    focus_zone: i32,
    active_category_index: i32,
    focused_row_index: i32,
    categories_json: QString,
    rows_json: QString,
    focused_row_json: QString,
    help_json: QString,
    action_lines: QString,
    counter_text: QString,
    empty_message: QString,
    labels_json: QString,
    notice: QString,
    state: CoreSettingsState,
    runtime: Option<Runtime>,
}

impl Default for CoreSettingsModelRust {
    fn default() -> Self {
        Self {
            platform_library: QString::default(),
            cores: QString::default(),
            world: QString::default(),
            session: core::ptr::null_mut(),
            test_schema_json: QString::default(),
            open: false,
            caller: QString::from(Caller::Pause.as_str()),
            system: QString::default(),
            console_name: QString::default(),
            core_name: QString::default(),
            game_title: QString::default(),
            eyebrow: QString::from(Caller::Pause.eyebrow()),
            header_title: QString::from("Core Options"),
            planet: -2,
            is_libretro: false,
            live: false,
            can_toggle_scope: false,
            scope: QString::from(EditScope::Console.as_str()),
            scope_is_game: false,
            scope_label: QString::from("Console Default"),
            focus_zone: 1,
            active_category_index: 0,
            focused_row_index: 0,
            categories_json: QString::from("[]"),
            rows_json: QString::from("[]"),
            focused_row_json: QString::from("{}"),
            help_json: QString::from("[]"),
            action_lines: QString::from("resetCurrent Screensaver\nresetAll Search\nprevCategory PageUp\nnextCategory PageDown\ntoggleScope Options\n"),
            counter_text: QString::default(),
            empty_message: QString::from(EMPTY_MESSAGE),
            labels_json: QString::from(
                json!({
                    "categories": "CATEGORIES",
                    "lbRb": "LB / RB",
                    "scopeHint": "Switch Scope",
                    "inspectorEmpty": "Select an option to inspect its hint, effect, and choices.",
                    "hintHeading": "DESCRIPTION",
                    "noteHeading": "NOTE",
                    "choicesHeading": "CHOICES",
                    "defaultBadge": "Default",
                    "currentBadge": "Current",
                    "lockedBadge": "Restart Required",
                    "modifiedBadge": "Modified",
                    "on": "On",
                    "off": "Off",
                    "resetOne": "Reset Default",
                    "resetAll": "Reset All"
                })
                .to_string(),
            ),
            notice: QString::default(),
            state: CoreSettingsState::default(),
            runtime: None,
        }
    }
}

macro_rules! set_prop {
    ($self:expr, $field:ident, $val:expr, $sig:ident) => {{
        let v = $val;
        if $self.$field != v {
            $self.as_mut().rust_mut().$field = v;
            $self.as_mut().$sig();
        }
    }};
}

impl qobject::CoreSettingsModel {
    fn open_runtime(mut self: Pin<&mut Self>) -> Option<Runtime> {
        if let Some(rt) = &self.runtime {
            return Some(rt.clone());
        }
        let lib = self.platform_library.to_string();
        if lib.is_empty() {
            return None;
        }
        let platform = emusen_platform_client::Platform::load(&lib).ok()?;
        let config = crate::clients::runtime_config(&platform, &self.cores.to_string()).ok()?;
        let api = Api::load(&lib).ok()?;
        let rt = crate::clients::runtime(&api, &config).ok()?.0;
        self.as_mut().rust_mut().runtime = Some(rt.clone());
        Some(rt)
    }

    fn load_from_world(world_path: &str, system: &str, core_hint: &str) -> Option<(String, String, String, String, i32, bool, Vec<SettingRow>, BTreeMap<String, String>)> {
        let raw = std::fs::read_to_string(world_path).ok()?;
        let doc: Value = serde_json::from_str(&raw).ok()?;
        let systems = doc.get("systems").and_then(Value::as_array)?;
        let sys_entry = systems.iter().find(|s| {
            let id = s["id"].as_str().unwrap_or("");
            let con = s["console"].as_str().unwrap_or("");
            let disp = s["display_name"].as_str().unwrap_or("");
            id.eq_ignore_ascii_case(system) || con.eq_ignore_ascii_case(system) || disp.eq_ignore_ascii_case(system)
        })?;
        let console_key = sys_entry["console"].as_str().filter(|c| !c.is_empty()).unwrap_or(system).to_owned();
        let console_name = sys_entry["display_name"]
            .as_str()
            .filter(|d| !d.is_empty())
            .or_else(|| sys_entry["name"].as_str())
            .unwrap_or(&console_key)
            .to_owned();
        let first_engine = sys_entry["engines"].as_array().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("").to_owned();
        let engine_id = if !core_hint.is_empty() { core_hint.to_owned() } else { first_engine };
        let cores = doc.get("cores").and_then(Value::as_array);
        let core_entry = cores.and_then(|arr| {
            arr.iter().find(|c| {
                c["engine"].as_str().is_some_and(|e| e.eq_ignore_ascii_case(&engine_id))
                    || c["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&engine_id))
            })
        });
        let is_libretro = core_entry.is_some_and(|c| c.get("libretro").is_some_and(|v| !v.is_null()));
        let shown_name = core_entry
            .and_then(|c| c["name"].as_str())
            .filter(|n| !n.is_empty())
            .map(strip_engine_suffix)
            .unwrap_or_else(|| strip_engine_suffix(&engine_id));
        let planet = planet_of(&shown_name, is_libretro, !shown_name.is_empty());

        let schema_obj = doc.get("schema").and_then(Value::as_object);
        let rows_val = schema_obj.and_then(|m| {
            m.get(&format!("{console_key}/{engine_id}"))
                .or_else(|| m.get(&format!("{console_key}/{shown_name}")))
                .or_else(|| m.get(&console_key))
        });
        let raw_rows: Vec<SettingRow> = rows_val.and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let schema = filter_core_rows(raw_rows, &HashSet::new());
        let mut values = BTreeMap::new();
        if let Some(stored) = doc.get("settings").and_then(|s| s.get(&console_key)).and_then(Value::as_object) {
            for (k, v) in stored {
                if let Some(s) = v.as_str() {
                    values.insert(k.clone(), s.to_owned());
                }
            }
        }
        Some((console_key, console_name, shown_name, engine_id, planet, is_libretro, schema, values))
    }

    fn load_context(mut self: Pin<&mut Self>, caller: Caller, system: &str, core_hint: &str, game_path: &str, game_title: &str, live: bool) {
        let mut st = CoreSettingsState {
            open: true,
            caller,
            system: system.to_owned(),
            console_key: system.to_owned(),
            console_name: system.to_owned(),
            core_name: strip_engine_suffix(core_hint),
            engine_id: core_hint.to_owned(),
            game_path: game_path.to_owned(),
            game_title: game_title.to_owned(),
            planet: planet_of(&strip_engine_suffix(core_hint), false, !core_hint.is_empty()),
            is_libretro: false,
            live,
            scope: EditScope::Console,
            focus_zone: 1,
            active_category_index: 0,
            focused_row_index: 0,
            schema: Vec::new(),
            console_values: BTreeMap::new(),
            game_values: BTreeMap::new(),
            notice: String::new(),
        };

        let test_json = self.test_schema_json.to_string();
        if !test_json.trim().is_empty() {
            if let Ok(parsed) = serde_json::from_str::<Vec<SettingRow>>(&test_json) {
                st.schema = filter_core_rows(parsed, &HashSet::new());
            }
        } else {
            let live_rt = if live {
                // Safety: session is bound to the window's SessionModel while alive.
                unsafe { self.session.as_ref() }.and_then(SessionModel::active_runtime_session)
            } else {
                None
            };

            let world_path = self.world.to_string();
            if let Some((rt, sid)) = live_rt {
                if let Ok(info) = rt.session_info(sid) {
                    st.console_key = info.console.clone();
                    st.system = info.system.clone();
                    st.engine_id = info.engine.clone();
                    if let Ok(systems) = rt.systems() {
                        if let Some(sys) = systems.iter().find(|s| s.id.eq_ignore_ascii_case(&info.system) || s.console.eq_ignore_ascii_case(&info.console)) {
                            if !sys.display_name.is_empty() {
                                st.console_name = sys.display_name.clone();
                            } else if !sys.name.is_empty() {
                                st.console_name = sys.name.clone();
                            }
                        }
                    }
                    let cores = rt.cores().unwrap_or_default();
                    let shown = crate::clients::engine_shown(&info.engine, &cores);
                    st.core_name = strip_engine_suffix(&shown.name);
                    st.is_libretro = shown.libretro;
                    st.planet = planet_of(&st.core_name, shown.libretro, !st.core_name.is_empty());
                    let raw = rt.settings_schema(sid, None, None).unwrap_or_default();
                    let media = media_keys_of(&rt, &st.console_key, &raw);
                    st.schema = filter_core_rows(raw, &media);
                    for r in &st.schema {
                        if let Ok(Some(v)) = rt.settings_get(sid, Scope::Console, None, &r.key) {
                            st.console_values.insert(r.key.clone(), v);
                        }
                        if !st.game_path.is_empty() {
                            if let Ok(Some(v)) = rt.game_setting_get(&st.game_path, &r.key) {
                                st.game_values.insert(r.key.clone(), v);
                            }
                        }
                    }
                }
            } else if !world_path.is_empty() {
                if let Some((ck, cn, core_n, eng, planet, lr, schema, vals)) = Self::load_from_world(&world_path, system, core_hint) {
                    st.console_key = ck;
                    st.console_name = cn;
                    st.core_name = core_n;
                    st.engine_id = eng;
                    st.planet = planet;
                    st.is_libretro = lr;
                    st.schema = schema;
                    st.console_values = vals;
                }
            } else if let Some(rt) = self.as_mut().open_runtime() {
                let systems = rt.systems().unwrap_or_default();
                if let Some(sys) = systems.iter().find(|s| {
                    s.id.eq_ignore_ascii_case(system)
                        || s.console.eq_ignore_ascii_case(system)
                        || s.display_name.eq_ignore_ascii_case(system)
                        || s.name.eq_ignore_ascii_case(system)
                }) {
                    st.console_key = crate::consoles::settings_console(sys).to_owned();
                    st.console_name = if !sys.display_name.is_empty() { sys.display_name.clone() } else { sys.name.clone() };
                    if st.engine_id.is_empty() {
                        st.engine_id = rt
                            .settings_get(0, Scope::Console, Some(&st.console_key), crate::consoles::ENGINE_KEY)
                            .ok()
                            .flatten()
                            .filter(|v| !v.is_empty())
                            .or_else(|| sys.engines.first().cloned())
                            .unwrap_or_default();
                    }
                }
                let cores = rt.cores().unwrap_or_default();
                if !st.engine_id.is_empty() {
                    let shown = crate::clients::engine_shown(&st.engine_id, &cores);
                    st.core_name = strip_engine_suffix(&shown.name);
                    st.is_libretro = shown.libretro;
                    st.planet = planet_of(&st.core_name, shown.libretro, !st.core_name.is_empty());
                }
                let engine_arg = (!st.engine_id.is_empty()).then_some(st.engine_id.as_str());
                let raw = rt.settings_schema(0, Some(&st.console_key), engine_arg).unwrap_or_default();
                let media = media_keys_of(&rt, &st.console_key, &raw);
                st.schema = filter_core_rows(raw, &media);
                for r in &st.schema {
                    if let Ok(Some(v)) = rt.settings_get(0, Scope::Console, Some(&st.console_key), &r.key) {
                        st.console_values.insert(r.key.clone(), v);
                    }
                    if !st.game_path.is_empty() {
                        if let Ok(Some(v)) = rt.game_setting_get(&st.game_path, &r.key) {
                            st.game_values.insert(r.key.clone(), v);
                        }
                    }
                }
            }
        }

        if !st.game_path.is_empty() && (live || !st.game_values.is_empty()) {
            st.scope = EditScope::Game;
        }
        st.focus_zone = if st.schema.is_empty() { 0 } else { 1 };
        self.as_mut().rust_mut().state = st;
        self.publish();
    }

    fn persist_setting(mut self: Pin<&mut Self>, key: &str, value: Option<&str>) {
        let scope_game = self.state.scope == EditScope::Game;
        let console_key = self.state.console_key.clone();
        let game_path = self.state.game_path.clone();
        let live = self.state.live;
        if live {
            // Safety: session is bound to the window's live SessionModel when open in Pause.
            if let Some(session) = unsafe { self.session.as_mut() } {
                let mut pinned = unsafe { Pin::new_unchecked(session) };
                if pinned.as_ref().active_runtime_session().is_some() {
                    if let Err(e) = pinned.as_ref().apply_core_setting(scope_game, key, value) {
                        self.as_mut().rust_mut().state.notice = format!("Could not apply {key}: {e}");
                    } else {
                        pinned.as_mut().refresh_facts();
                    }
                    return;
                }
            }
        }
        if !self.world.is_empty() || !self.test_schema_json.is_empty() {
            return;
        }
        if let Some(rt) = self.as_mut().open_runtime() {
            let res = if scope_game && !game_path.is_empty() {
                rt.game_setting_set(&game_path, key, value)
            } else {
                rt.settings_set(0, Scope::Console, Some(&console_key), key, value)
            };
            if let Err(e) = res {
                self.as_mut().rust_mut().state.notice = format!("Could not save {key}: {e}");
            }
        }
    }

    fn publish(mut self: Pin<&mut Self>) {
        let (cats_json, rows_json, focused_json, counter) = {
            let mut r = self.as_mut().rust_mut();
            let c = r.state.categories_json();
            let rows = r.state.rows_json();
            let f = r.state.focused_row_json();
            let cnt = r.state.counter_text();
            (c, rows, f, cnt)
        };
        let open = self.state.open;
        let caller = QString::from(self.state.caller.as_str());
        let system = QString::from(self.state.system.as_str());
        let console_name = QString::from(self.state.console_name.as_str());
        let core_name = QString::from(self.state.core_name.as_str());
        let game_title = QString::from(self.state.game_title.as_str());
        let eyebrow = QString::from(self.state.caller.eyebrow());
        let header_title = QString::from(self.state.header_title().as_str());
        let planet = self.state.planet;
        let is_libretro = self.state.is_libretro;
        let live = self.state.live;
        let can_toggle = self.state.can_toggle_scope();
        let scope = QString::from(self.state.scope.as_str());
        let scope_is_game = self.state.scope == EditScope::Game;
        let scope_label = QString::from(self.state.scope_label().as_str());
        let focus_zone = self.state.focus_zone;
        let active_cat = self.state.active_category_index as i32;
        let focused_row = self.state.focused_row_index as i32;
        let help = QString::from(self.state.help_json().as_str());
        let notice = QString::from(self.state.notice.as_str());

        set_prop!(self, caller, caller, caller_changed);
        set_prop!(self, system, system, system_changed);
        set_prop!(self, console_name, console_name, console_name_changed);
        set_prop!(self, core_name, core_name, core_name_changed);
        set_prop!(self, game_title, game_title, game_title_changed);
        set_prop!(self, eyebrow, eyebrow, eyebrow_changed);
        set_prop!(self, header_title, header_title, header_title_changed);
        set_prop!(self, planet, planet, planet_changed);
        set_prop!(self, is_libretro, is_libretro, is_libretro_changed);
        set_prop!(self, live, live, live_changed);
        set_prop!(self, can_toggle_scope, can_toggle, can_toggle_scope_changed);
        set_prop!(self, scope, scope, scope_changed);
        set_prop!(self, scope_is_game, scope_is_game, scope_is_game_changed);
        set_prop!(self, scope_label, scope_label, scope_label_changed);
        set_prop!(self, focus_zone, focus_zone, focus_zone_changed);
        set_prop!(self, active_category_index, active_cat, active_category_index_changed);
        set_prop!(self, focused_row_index, focused_row, focused_row_index_changed);
        set_prop!(self, categories_json, QString::from(cats_json.as_str()), categories_json_changed);
        set_prop!(self, rows_json, QString::from(rows_json.as_str()), rows_json_changed);
        set_prop!(self, focused_row_json, QString::from(focused_json.as_str()), focused_row_json_changed);
        set_prop!(self, help_json, help, help_json_changed);
        set_prop!(self, counter_text, QString::from(counter.as_str()), counter_text_changed);
        set_prop!(self, notice, notice, notice_changed);
        set_prop!(self, open, open, open_changed);
    }

    pub fn open_live(self: Pin<&mut Self>, system: &QString, core_name: &QString, game_path: &QString, game_title: &QString) {
        self.load_context(Caller::Pause, &system.to_string(), &core_name.to_string(), &game_path.to_string(), &game_title.to_string(), true);
    }

    pub fn open_for_core(self: Pin<&mut Self>, system: &QString, core_name: &QString) {
        self.load_context(Caller::Cores, &system.to_string(), &core_name.to_string(), "", "", false);
    }

    pub fn open_for_console(self: Pin<&mut Self>, system: &QString) {
        self.load_context(Caller::Settings, &system.to_string(), "", "", "", false);
    }

    pub fn toggle_scope(mut self: Pin<&mut Self>) {
        if self.as_mut().rust_mut().state.toggle_scope() {
            self.publish();
        }
    }

    pub fn step_category(mut self: Pin<&mut Self>, delta: i32) {
        if self.as_mut().rust_mut().state.step_category(delta) {
            self.publish();
        }
    }

    pub fn select_category(mut self: Pin<&mut Self>, index: i32) {
        if index >= 0 && self.as_mut().rust_mut().state.select_category(index as usize) {
            self.publish();
        }
    }

    pub fn select_row(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.state.focus_zone = 1;
            r.state.focused_row_index = index as usize;
            r.state.notice.clear();
        }
        self.publish();
    }

    pub fn move_focus(mut self: Pin<&mut Self>, delta: i32) {
        if self.as_mut().rust_mut().state.move_focus(delta) {
            self.publish();
        }
    }

    pub fn move_zone(mut self: Pin<&mut Self>, delta: i32) {
        if self.as_mut().rust_mut().state.move_zone(delta) {
            self.publish();
        }
    }

    pub fn step_value(mut self: Pin<&mut Self>, delta: i32) {
        let idx = self.state.focused_row_index;
        self.as_mut().step_row(idx as i32, delta);
    }

    pub fn step_row(mut self: Pin<&mut Self>, index: i32, delta: i32) {
        if index < 0 {
            return;
        }
        self.as_mut().rust_mut().state.focus_zone = 1;
        self.as_mut().rust_mut().state.focused_row_index = index as usize;
        if let Some((key, val)) = self.as_mut().rust_mut().state.step_row_value(index as usize, delta) {
            self.as_mut().persist_setting(&key, Some(&val));
            self.as_mut().setting_changed(QString::from(key.as_str()), QString::from(val.as_str()));
        }
        self.publish();
    }

    pub fn activate_current(mut self: Pin<&mut Self>) {
        if self.state.focus_zone == 0 {
            self.as_mut().move_zone(1);
            return;
        }
        self.step_value(1);
    }

    pub fn activate_row(self: Pin<&mut Self>, index: i32) {
        self.step_row(index, 1);
    }

    pub fn set_choice_value(mut self: Pin<&mut Self>, value: &QString) {
        let val = value.to_string();
        if let Some((key, applied)) = self.as_mut().rust_mut().state.set_focused_value(&val) {
            self.as_mut().persist_setting(&key, Some(&applied));
            self.as_mut().setting_changed(QString::from(key.as_str()), QString::from(applied.as_str()));
        }
        self.publish();
    }

    pub fn reset_current(mut self: Pin<&mut Self>) {
        if let Some(key) = self.as_mut().rust_mut().state.reset_focused() {
            self.as_mut().persist_setting(&key, None);
            let default_val = self.state.effective_value(&key, self.state.schema.iter().find(|r| r.key == key).and_then(|r| r.default.as_deref()));
            self.as_mut().setting_changed(QString::from(key.as_str()), QString::from(default_val.as_str()));
        }
        self.publish();
    }

    pub fn reset_all(mut self: Pin<&mut Self>) {
        let keys = self.as_mut().rust_mut().state.reset_all_unlocked();
        for key in keys {
            self.as_mut().persist_setting(&key, None);
        }
        self.publish();
    }

    pub fn close(mut self: Pin<&mut Self>) {
        if !self.open {
            return;
        }
        let caller = QString::from(self.state.caller.as_str());
        self.as_mut().rust_mut().state.open = false;
        self.as_mut().publish();
        self.closed(caller);
    }

    pub fn handle_key(mut self: Pin<&mut Self>, key: i32, _modifiers: i32) -> bool {
        const KEY_ESCAPE: i32 = 0x0100_0000;
        const KEY_BACKSPACE: i32 = 0x0100_0003;
        const KEY_RETURN: i32 = 0x0100_0004;
        const KEY_ENTER: i32 = 0x0100_0005;
        const KEY_LEFT: i32 = 0x0100_0012;
        const KEY_UP: i32 = 0x0100_0013;
        const KEY_RIGHT: i32 = 0x0100_0014;
        const KEY_DOWN: i32 = 0x0100_0015;
        const KEY_PAGE_UP: i32 = 0x0100_0016;
        const KEY_PAGE_DOWN: i32 = 0x0100_0017;
        match key {
            KEY_UP => {
                self.move_focus(-1);
                true
            }
            KEY_DOWN => {
                self.move_focus(1);
                true
            }
            KEY_LEFT => {
                if self.state.focus_zone == 1 {
                    self.step_value(-1);
                }
                true
            }
            KEY_RIGHT => {
                if self.state.focus_zone == 0 {
                    self.move_zone(1);
                } else {
                    self.step_value(1);
                }
                true
            }
            KEY_RETURN | KEY_ENTER => {
                self.activate_current();
                true
            }
            KEY_PAGE_UP => {
                self.step_category(-1);
                true
            }
            KEY_PAGE_DOWN => {
                self.step_category(1);
                true
            }
            KEY_ESCAPE | KEY_BACKSPACE => {
                self.close();
                true
            }
            _ => false,
        }
    }

    pub fn handle_action(self: Pin<&mut Self>, key: &QString) {
        match key.to_string().as_str() {
            "resetCurrent" => self.reset_current(),
            "resetAll" => self.reset_all(),
            "prevCategory" => self.step_category(-1),
            "nextCategory" => self.step_category(1),
            "toggleScope" => self.toggle_scope(),
            _ => {}
        }
    }
}
