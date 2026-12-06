use super::qobject;
use crate::game_model::cover_url;
use crate::game_page::Content;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QList, QModelIndex, QString, QStringList, QVariant};

pub(super) fn list(words: impl Iterator<Item = String>) -> QStringList {
    let mut out = QList::<QString>::default();
    for w in words {
        out.append(QString::from(w.as_str()));
    }
    QStringList::from(&out)
}

/// One item of the content as the frame's delegates read it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub(super) key: String,
    pub(super) label: String,
    pub(super) value: String,
    pub(super) line: String,
    pub(super) picture: String,
    pub(super) steps: bool,
    pub(super) opens: bool,
    pub(super) marked: bool,
}

/// An item's roles, read-only outside the model.
impl Item {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn label(&self) -> &str {
        &self.label
    }
    pub fn value(&self) -> &str {
        &self.value
    }
    pub fn line(&self) -> &str {
        &self.line
    }
    pub fn picture(&self) -> &str {
        &self.picture
    }
    pub fn steps(&self) -> bool {
        self.steps
    }
    pub fn opens(&self) -> bool {
        self.opens
    }
    pub fn marked(&self) -> bool {
        self.marked
    }
}

pub(super) fn items(content: &Content) -> Vec<Item> {
    match content {
        Content::Text { .. } => Vec::new(),
        Content::Tiles(tiles) => tiles
            .iter()
            .map(|t| Item { key: t.key.clone(), label: t.label.clone(), line: t.line.clone(), picture: cover_url(&t.picture), marked: t.marked, ..Item::default() })
            .collect(),
        Content::Rows(rows) => rows
            .iter()
            .map(|r| Item { key: r.key.into(), label: r.label.clone(), value: r.value.clone(), steps: r.steps, opens: r.opens, ..Item::default() })
            .collect(),
    }
}

/// How the content's list hears a new content: reset where the section turned or the items are others, else in place.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum ContentChange {
    Reset,
    /// Each run of neighbouring rows whose words, picture or mark changed, first and last; unchanged rows in none.
    InPlace(Vec<(usize, usize)>),
    None,
}

pub(super) fn content_change(old: &[Item], new: &[Item], turned: bool) -> ContentChange {
    if turned || old.len() != new.len() || old.iter().zip(new).any(|(a, b)| a.key != b.key) {
        return ContentChange::Reset;
    }
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, _) in old.iter().zip(new).enumerate().filter(|(_, (a, b))| a != b) {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == i => *last = i,
            _ => runs.push((i, i)),
        }
    }
    if runs.is_empty() { ContentChange::None } else { ContentChange::InPlace(runs) }
}

const KEY: i32 = 0;
const LABEL: i32 = 1;
const VALUE: i32 = 2;
const LINE: i32 = 3;
const PICTURE: i32 = 4;
const STEPS: i32 = 5;
const OPENS: i32 = 6;
const MARKED: i32 = 7;

impl qobject::GamePageModel {
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(item) = self.items.get(index.row() as usize) else { return QVariant::default() };
        let text = |s: &str| QVariant::from(&QString::from(s));
        match role {
            KEY => text(&item.key),
            LABEL => text(&item.label),
            VALUE => text(&item.value),
            LINE => text(&item.line),
            PICTURE => text(&item.picture),
            STEPS => QVariant::from(&item.steps),
            OPENS => QVariant::from(&item.opens),
            MARKED => QVariant::from(&item.marked),
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        let names = [(KEY, "key"), (LABEL, "label"), (VALUE, "value"), (LINE, "line"), (PICTURE, "picture"), (STEPS, "steps"), (OPENS, "opens"), (MARKED, "marked")];
        for (role, name) in names {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.items.len() as i32
    }

    /// The content's items as the list's roles give them, for a theme's read-only view (EmuSen_Qt.md §3.2, `Page`).
    pub fn shown_items(&self) -> &[Item] {
        &self.items
    }

    /// The actions as the frame's delegates read them.
    pub fn shown_actions(&self) -> Vec<ActionItem> {
        action_items(&self.actions.to_string())
    }

    /// The game's file, the key the library's rows and `Library.artHues` take; empty before a game is read.
    pub fn game_key(&self) -> &str {
        &self.file.path
    }

    /// The focus as last told: an action's index or -1, and the content's index.
    pub fn focused(&self) -> (i32, i32) {
        (self.focus.0.map_or(-1, |a| a as i32), self.focus.1 as i32)
    }

    /// The help bar's screen for the focus, which `help` numbers for the program's HelpModel.
    pub fn help_screen(&self) -> crate::help::Screen {
        self.page.help(self.focus.0, self.focus.1)
    }
}

/// One action as the frame's delegate reads it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActionItem {
    label: String,
    value: String,
    button: i32,
    filled: bool,
    stepped: bool,
    step_left: bool,
    step_right: bool,
}

/// An action's roles, read-only outside the model.
impl ActionItem {
    pub fn label(&self) -> &str {
        &self.label
    }
    pub fn value(&self) -> &str {
        &self.value
    }
    pub fn button(&self) -> i32 {
        self.button
    }
    pub fn filled(&self) -> bool {
        self.filled
    }
    pub fn stepped(&self) -> bool {
        self.stepped
    }
    pub fn step_left(&self) -> bool {
        self.step_left
    }
    pub fn step_right(&self) -> bool {
        self.step_right
    }
}

/// GamePageModel's actions text read back.
pub(super) fn action_items(text: &str) -> Vec<ActionItem> {
    let all: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let item = |a: &serde_json::Value| {
        let text = |k: &str| a[k].as_str().unwrap_or("").to_owned();
        let flag = |k: &str| a[k].as_bool().unwrap_or(false);
        ActionItem {
            label: text("label"),
            value: text("value"),
            button: a["button"].as_i64().unwrap_or(-1) as i32,
            filled: flag("filled"),
            stepped: flag("stepped"),
            step_left: flag("stepLeft"),
            step_right: flag("stepRight"),
        }
    };
    all.as_array().map(|all| all.iter().map(item).collect()).unwrap_or_default()
}

#[derive(Default)]
pub struct PageActionModelRust {
    pub(super) actions: QString,
    items: Vec<ActionItem>,
}

impl cxx_qt::Initialize for qobject::PageActionModel {
    fn initialize(self: Pin<&mut Self>) {
        self.on_actions_changed(|mut model| {
            let items = action_items(&model.actions.to_string());
            if items.len() == model.items.len() {
                // The same actions with new words: in place, so the focused one keeps its delegate and its focus.
                model.as_mut().rust_mut().items = items;
                let count = model.items.len() as i32;
                if count > 0 {
                    let (first, last) = (model.index(0, 0, &QModelIndex::default()), model.index(count - 1, 0, &QModelIndex::default()));
                    model.as_mut().data_changed(&first, &last, &cxx_qt_lib::QVector::<i32>::default());
                }
            } else {
                model.as_mut().begin_reset_model();
                model.as_mut().rust_mut().items = items;
                model.as_mut().end_reset_model();
            }
        })
        .release();
    }
}

impl qobject::PageActionModel {
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(a) = self.items.get(index.row() as usize) else { return QVariant::default() };
        match role {
            0 => QVariant::from(&QString::from(a.label.as_str())),
            1 => QVariant::from(&QString::from(a.value.as_str())),
            2 => QVariant::from(&a.button),
            3 => QVariant::from(&a.filled),
            4 => QVariant::from(&a.stepped),
            5 => QVariant::from(&a.step_left),
            6 => QVariant::from(&a.step_right),
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (role, name) in ["label", "value", "button", "filled", "stepped", "stepLeft", "stepRight"].iter().enumerate() {
            roles.insert(role as i32, QByteArray::from(*name));
        }
        roles
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.items.len() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(key: &str, marked: bool) -> Item {
        Item { key: key.into(), label: key.into(), marked, ..Item::default() }
    }

    #[test]
    fn a_mark_moved_between_the_same_tiles_is_heard_in_place() {
        let old = [tile("s1", true), tile("s2", false), tile("s3", false)];
        let new = [tile("s1", false), tile("s2", true), tile("s3", false)];
        assert_eq!(content_change(&old, &new, false), ContentChange::InPlace(vec![(0, 1)]));
        assert_eq!(content_change(&old, &old, false), ContentChange::None);
        assert_eq!(content_change(&old, &new, true), ContentChange::Reset, "a turned section is reset");
        assert_eq!(content_change(&old, &new[..2], false), ContentChange::Reset, "a tile fewer is reset");
        assert_eq!(content_change(&old, &[tile("s1", true), tile("s3", false), tile("s2", false)], false), ContentChange::Reset, "others in order");
    }

    #[test]
    fn only_the_rows_that_changed_are_told_in_place_and_others_reset() {
        let old = [tile("s1", false), tile("s2", false), tile("s3", false), tile("s4", false)];
        let worded = |i: usize, f: &dyn Fn(&mut Item)| {
            let mut new = old.clone();
            f(&mut new[i]);
            new
        };
        let label = worded(2, &|t| t.label = "Slot 3, saved again".into());
        assert_eq!(content_change(&old, &label, false), ContentChange::InPlace(vec![(2, 2)]), "a label alone");
        let picture = worded(1, &|t| t.picture = "file:///states/s2.png".into());
        assert_eq!(content_change(&old, &picture, false), ContentChange::InPlace(vec![(1, 1)]), "a picture alone");
        let apart = [tile("s1", true), tile("s2", false), tile("s3", false), tile("s4", true)];
        assert_eq!(content_change(&old, &apart, false), ContentChange::InPlace(vec![(0, 0), (3, 3)]), "two rows apart, the rows between untold");
        assert_eq!(content_change(&[], &[], false), ContentChange::None, "empty to empty");
        assert_eq!(content_change(&[], &old, false), ContentChange::Reset, "empty to some");
        assert_eq!(content_change(&old, &[], false), ContentChange::Reset, "some to empty");
        let replaced = worded(1, &|t| t.key = "s9".into());
        assert_eq!(content_change(&old, &replaced, false), ContentChange::Reset, "one key replaced at the same count");
    }
}
