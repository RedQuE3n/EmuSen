use crate::schema;
use emusen_crystal_client::shapes::SettingRow;
use emusen_crystal_client::Runtime;
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

const PREFIX_THRESHOLD: usize = 8;
pub(super) const EMPTY_MESSAGE: &str = "No configurable core options — uses hardware-accurate defaults.";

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

pub(super) fn strip_engine_suffix(name: &str) -> String {
    let trimmed = crate::library::without_port_mark(name).trim();
    trimmed
        .strip_suffix(" Engine")
        .or_else(|| trimmed.strip_suffix(" engine"))
        .unwrap_or(trimmed)
        .trim_end()
        .to_owned()
}

pub(super) fn media_keys_of(runtime: &Runtime, console: &str, schema: &[SettingRow]) -> HashSet<String> {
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
