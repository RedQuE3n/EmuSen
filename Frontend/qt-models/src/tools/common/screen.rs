use super::{Action, Bar, Effect, FileDialogSpec, Item, Mark, Pane, Source, Tone, Words};
use crate::card::Row as CardRow;
use crate::question::{confirm, Question};
use emusen_kit_core::input::UiButton;

/// The cards over the screen: a row's page (X) and the List card (Select).
#[derive(Clone, Debug, PartialEq)]
pub enum Card {
    Page { key: String, title: String, rows: Vec<CardRow> },
    List,
}

/// What a question on the screen answers: the plan, or one the source asked by its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Plan,
    Source(String),
}

/// A help bar's entry: the button, its words, and the action it invokes where the frame does not answer it itself.
pub type Entry = (UiButton, String, Option<&'static str>);

/// The screen's declared actions: X the row's page, Select the List card, Start the plan.
pub const MORE: &str = "more";
pub const LIST: &str = "list";
pub const APPLY: &str = "apply";

/// The frame's own words: the search box's hint and the apply control's label.
pub const SEARCH_HINT: &str = "Search";
pub const APPLY_LABEL: &str = "Apply…";

/// The List card's own rows.
pub const SEARCH: &str = "search";
pub const FILTER: &str = "filter";
pub const SORT: &str = "sort";

/// A tool's screen: its source and what the screen holds of its own.
pub struct Tool<S> {
    pub source: S,
    section: usize,
    filter: usize,
    sort: usize,
    search: String,
    focused: Option<String>,
    marks: Vec<(String, Mark)>,
    /// The cards open, the last on top, each with its focused row.
    cards: Vec<(Card, usize)>,
    asked: Option<(Question, Asked)>,
    /// The search box takes words from the docked keyboard, as the List card's Search asks.
    searching: bool,
    /// While searching, whether the keys hold the focus rather than the rows.
    on_keys: bool,
    /// A plan was applied and its jobs run: the marks go when they end.
    applied: bool,
}

impl<S: Source> Tool<S> {
    pub fn new(source: S) -> Tool<S> {
        Tool { source, section: 0, filter: 0, sort: 0, search: String::new(), focused: None, marks: Vec::new(), cards: Vec::new(), asked: None, searching: false, on_keys: false, applied: false }
    }

    /// The rows shown: the section's, passing the filter and the search, in the sort's order.
    pub fn shown(&self) -> Vec<Item> {
        let section = self.source.sections().get(self.section).map(|s| s.0.clone()).unwrap_or_default();
        let filter = self.source.filters().get(self.filter).map(|f| f.0.clone()).unwrap_or_default();
        let words = self.search.trim().to_lowercase();
        let mut items: Vec<Item> = self
            .source
            .items()
            .into_iter()
            .filter(|i| self.section == 0 || i.sections.contains(&section))
            .filter(|i| self.filter == 0 || i.filters.contains(&filter))
            .filter(|i| words.is_empty() || i.search.to_lowercase().contains(&words))
            .collect();
        if self.sort > 0 {
            let at = self.sort - 1;
            items.sort_by(|a, b| a.sorts.get(at).map(|s| s.to_lowercase()).cmp(&b.sorts.get(at).map(|s| s.to_lowercase())));
        }
        items
    }

    /// The rows as drawn: a marked row says its mark's word in its last column, in Accent, while nothing runs.
    pub fn rows(&self) -> Vec<Item> {
        let running = self.source.running();
        self.shown()
            .into_iter()
            .map(|mut item| {
                if let (false, Some(mark), Some(last)) = (running, self.mark_of(&item.key), item.cells.last_mut()) {
                    *last = Words::new(mark.label.clone(), Tone::Accent);
                }
                item
            })
            .collect()
    }

    /// The focused row's index among those shown; the first where the focused row is not shown.
    pub fn focus(&self) -> Option<usize> {
        let shown = self.shown();
        if shown.is_empty() {
            return None;
        }
        Some(self.focused.as_ref().and_then(|k| shown.iter().position(|i| &i.key == k)).unwrap_or(0))
    }

    pub fn focused_key(&self) -> Option<String> {
        self.focus().and_then(|at| self.shown().get(at).map(|i| i.key.clone()))
    }

    pub fn set_focus(&mut self, index: usize) {
        if let Some(item) = self.shown().get(index) {
            self.focused = Some(item.key.clone());
        }
    }

    pub fn section(&self) -> usize {
        self.section
    }

    pub fn section_key(&self) -> String {
        self.source.sections().get(self.section).map(|s| s.0.clone()).unwrap_or_default()
    }

    /// The strip's section chosen by its label, as the frame's shoulders and a click choose it.
    pub fn choose_section(&mut self, label: &str) {
        if let Some(at) = self.source.sections().iter().position(|s| s.1 == label) {
            self.section = at;
        }
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn set_search(&mut self, words: &str) {
        self.search = words.to_owned();
        self.source.set_eclipse_search(&self.search);
    }

    pub fn mark_of(&self, key: &str) -> Option<&Mark> {
        self.marks.iter().find(|(k, _)| k == key).map(|(_, m)| m)
    }

    pub fn marked(&self) -> &[(String, Mark)] {
        &self.marks
    }

    /// The row marked with the source's mark of this key; one of the row's own marks only, and never while a job runs.
    pub fn set_mark(&mut self, key: &str, mark: Option<&str>) -> bool {
        if self.source.running() {
            return false;
        }
        self.marks.retain(|(k, _)| k != key);
        let Some(mark) = mark else { return true };
        let Some(found) = self.source.marks_for(key).into_iter().find(|m| m.key == mark) else { return false };
        self.marks.push((key.to_owned(), found));
        true
    }

    /// The header's facts, the pane and the bar as drawn.
    pub fn pane(&self) -> Pane {
        self.source.pane(self.focused_key().as_deref())
    }

    pub fn bar(&self) -> Bar {
        let mut bar = self.source.bar();
        if bar.progress.is_none() && !self.marks.is_empty() {
            bar.line = Words::text(self.source.summary(&self.marks));
        } else if bar.progress.is_none() && bar.line.words.is_empty() {
            bar.line = Words::text("Nothing marked");
        }
        bar
    }

    /// Apply is offered while something is marked and nothing runs.
    pub fn can_apply(&self) -> bool {
        !self.marks.is_empty() && !self.source.running()
    }

    /// The focused row's action on A, none while a job runs.
    pub fn action(&self) -> Option<Action> {
        if self.source.running() {
            return self.focused_key().and_then(|k| self.source.running_action(&k));
        }
        self.focused_key().and_then(|k| self.source.action(&k))
    }

    /// The help bar: A by the row's action, B, the shoulders, then X, Select and Start where they mean something now.
    pub fn help(&self) -> Vec<Entry> {
        let running = self.source.running();
        let mut entries = Vec::new();
        if let Some(action) = self.action() {
            entries.push((UiButton::Accept, action.label, None));
        }
        entries.push((UiButton::Back, "Back".to_owned(), None));
        entries.push((UiButton::PageUp, self.source.section_word().to_owned(), None));
        if !running && self.focus().is_some() {
            entries.push((UiButton::Screensaver, "More".to_owned(), Some(MORE)));
        }
        entries.push((UiButton::Options, "List".to_owned(), Some(LIST)));
        if !running && self.source.plans() {
            entries.push((UiButton::Menu, APPLY_LABEL.to_owned(), Some(APPLY)));
        }
        entries
    }

    /// The screen's actions as the kit's frame reads them (`key Button` a line); while a search's rows hold focus, shoulders jump back to keys.
    pub fn action_lines(&self) -> String {
        if !self.searching {
            if let Some(lines) = self.source.eclipse_action_lines() {
                return lines;
            }
        }
        let shoulders = [(crate::help::PREVIOUS, UiButton::PageUp), (crate::help::NEXT, UiButton::PageDown)];
        let search = if self.searching && !self.on_keys { &shoulders[..] } else { &[] };
        [(MORE, UiButton::Screensaver), (LIST, UiButton::Options), (APPLY, UiButton::Menu)].iter().chain(search).map(|(k, b)| format!("{k} {b:?}\n")).collect()
    }

    /// A on a row: its action, which may ask, mark or turn to the host.
    pub fn activate(&mut self, index: usize) -> Option<String> {
        self.set_focus(index);
        let action = self.action()?;
        let key = self.focused_key()?;
        let section = self.section_key();
        let effect = self.source.act(&action.key, Some(&key), &section);
        self.take(effect, Some(&key))
    }

    /// X on a row: its page, over the screen.
    pub fn more(&mut self) {
        let Some(key) = self.focused_key() else { return };
        if self.source.running() {
            return;
        }
        let title = self.shown().into_iter().find(|i| i.key == key).and_then(|i| i.cells.first().map(|c| c.words.clone())).unwrap_or_default();
        let rows = self.source.page(&key, self.mark_of(&key));
        self.cards = vec![(Card::Page { key, title, rows }, 0)];
    }

    /// Select: the List card.
    pub fn list(&mut self) {
        self.cards = vec![(Card::List, 0)];
    }

    /// Start: the plan, asked while something is marked.
    pub fn apply(&mut self) {
        if self.can_apply() {
            self.asked = Some((self.source.plan(&self.marks), Asked::Plan));
        }
    }

    pub fn question(&self) -> Option<&Question> {
        self.asked.as_ref().map(|(q, _)| q)
    }

    /// The question answered by the choice's index; -1 (B with no answer) or the No answer changes nothing.
    pub fn answer(&mut self, choice: i32) {
        let Some((question, asked)) = self.asked.take() else { return };
        let yes = choice >= 0 && choice as usize + 1 == question.choices.len() && question.back != Some(choice as usize);
        match (asked, yes) {
            (Asked::Plan, true) => {
                let marked = self.marks.clone();
                self.applied = true;
                self.source.apply(&marked);
                self.end_run();
            }
            (Asked::Plan, false) => {}
            (Asked::Source(key), yes) => {
                self.source.answer(&key, yes);
                self.end_run();
            }
        }
    }

    /// The card on top, its rows and its focused row.
    pub fn card(&self) -> Option<(String, String, Vec<CardRow>, usize)> {
        let (card, at) = self.cards.last()?;
        let custom = card.page_key().and_then(|k| self.source.card_breadcrumb(k));
        let breadcrumb = custom.unwrap_or_else(|| {
            if self.cards.len() > 1 { self.cards[self.cards.len() - 2].0.title(self) } else { self.source.title().to_owned() }
        });
        Some((card.title(self), breadcrumb, self.card_rows(card), *at))
    }

    /// Eclipse label/value split for the focused card row on `#73` Details.
    pub fn card_detail_pane(&self) -> Option<(String, String)> {
        let (card, at) = self.cards.last()?;
        let rows = self.card_rows(card);
        self.source.card_detail_pane(&rows, *at)
    }

    pub fn set_eclipse(&mut self, eclipse: bool) {
        self.source.set_eclipse(eclipse);
    }

    pub fn set_console_counts(&mut self, counts: std::collections::HashMap<String, usize>) {
        self.source.set_console_counts(counts);
    }

    pub fn eclipse_view(&self) -> Option<serde_json::Value> {
        self.source.eclipse_view()
    }

    pub fn eclipse_choose_filter(&mut self, key: &str) {
        self.source.eclipse_choose_filter(key);
    }

    pub fn eclipse_toggle_view(&mut self) {
        self.source.eclipse_toggle_view();
    }

    pub fn eclipse_focus_console(&mut self, console: &str) {
        self.source.eclipse_focus_console(console);
    }

    pub fn eclipse_focus_core(&mut self, key: &str) {
        self.source.eclipse_focus_core(key);
    }

    pub fn eclipse_focus_zone(&mut self, zone: &str) {
        self.source.eclipse_focus_zone(zone);
    }

    pub fn eclipse_focus_zone_code(&mut self, code: i32) {
        self.source.eclipse_focus_zone_code(code);
    }

    fn take_eclipse(&mut self, effect: Effect, key: Option<&str>) -> Option<String> {
        let fallback = self.source.eclipse_view().and_then(|v| v.get("focusedAsideKey").and_then(|s| s.as_str()).filter(|s| !s.is_empty()).map(str::to_owned));
        let target = key.filter(|k| !k.is_empty()).map(str::to_owned).or(fallback);
        if matches!(effect, Effect::Page(..)) {
            self.cards.clear();
        }
        self.take(effect, target.as_deref())
    }

    pub fn eclipse_act(&mut self, action: &str, key: Option<&str>) -> Option<String> {
        let effect = self.source.eclipse_act(action, key);
        self.take_eclipse(effect, key)
    }

    pub fn eclipse_act_code(&mut self, code: i32, key: Option<&str>) -> Option<String> {
        let effect = self.source.eclipse_act_code(code, key);
        self.take_eclipse(effect, key)
    }

    pub fn eclipse_action_key(&mut self, key: &str) -> Option<String> {
        if key == "openSearch" {
            self.cards.clear();
            self.searching = true;
            self.on_keys = true;
            return None;
        }
        let effect = self.source.eclipse_action_key(key);
        self.take_eclipse(effect, None)
    }

    pub fn eclipse_patch_chosen(&mut self, path: Option<&str>) {
        self.source.eclipse_patch_chosen(path);
    }

    pub fn eclipse_patch_dialog(&self) -> Option<(String, Vec<String>)> {
        self.source.eclipse_patch_dialog()
    }

    pub fn eclipse_file_dialog(&self, host_action: &str) -> Option<FileDialogSpec> {
        self.source.eclipse_file_dialog(host_action)
    }

    pub fn eclipse_file_chosen(&mut self, host_action: &str, path: Option<&str>) {
        self.source.eclipse_file_chosen(host_action, path);
    }

    pub fn eclipse_navigate(&mut self, dir: &str) -> Option<String> {
        let effect = self.source.eclipse_navigate(dir);
        self.take_eclipse(effect, None)
    }

    pub fn eclipse_nav(&mut self, code: i32) -> Option<String> {
        let effect = self.source.eclipse_nav(code);
        self.take_eclipse(effect, None)
    }

    pub fn eclipse_set_cheats_target(&mut self, game: &str, session_game: &str, master_on: bool) {
        self.source.eclipse_set_cheats_target(game, session_game, master_on);
    }

    pub fn eclipse_set_cheats_target_no_refresh(&mut self, game: &str, session_game: &str, master_on: bool) {
        self.source.eclipse_set_cheats_target_no_refresh(game, session_game, master_on);
    }

    pub fn eclipse_set_field(&mut self, field: i32, text: &str) {
        self.source.eclipse_set_field(field, text);
    }

    pub fn typing(&self) -> Option<(String, String, bool)> {
        self.source.typing_prompt()
    }

    pub fn typed(&mut self, kept: bool, text: &str) {
        self.source.submit_typed(kept, text);
    }

    pub fn problem(&self) -> Option<String> {
        self.source.problem()
    }

    fn card_rows(&self, card: &Card) -> Vec<CardRow> {
        match card {
            Card::Page { rows, .. } => rows.clone(),
            Card::List => {
                let value = |list: Vec<(String, String)>, at: usize| list.get(at).map(|s| s.1.clone()).unwrap_or_default();
                let mut rows = vec![
                    CardRow::new(SEARCH, "Search"),
                    CardRow::new(FILTER, "Filter").value(&value(self.source.filters(), self.filter)).steps(),
                    CardRow { section_end: true, ..CardRow::new(SORT, "Sort").value(&value(self.source.sorts(), self.sort)).steps() },
                ];
                rows.extend(self.source.list_rows());
                rows
            }
        }
    }

    pub fn card_focus(&mut self, index: usize) {
        if let Some((_, at)) = self.cards.last_mut() {
            *at = index;
        }
    }

    /// Left or Right on a card's row: the List card's filter and sort step through theirs.
    pub fn card_step(&mut self, index: usize, by: i32) {
        let Some(row) = self.card().and_then(|c| c.2.get(index).cloned()) else { return };
        if let Some((Card::Page { key, rows, .. }, _)) = self.cards.last_mut() {
            if let Some(again) = self.source.step(key, &row.key, by) {
                *rows = again;
            }
            return;
        }
        let step = |at: usize, n: usize| (at as i32 + by).rem_euclid(n.max(1) as i32) as usize;
        match row.key.as_str() {
            FILTER => self.filter = step(self.filter, self.source.filters().len()),
            SORT => self.sort = step(self.sort, self.source.sorts().len()),
            other => {
                let _ = self.source.step("list", other, by);
            }
        }
    }

    /// A on a card's row; a card closes on what it does unless it turns a page.
    pub fn card_choose(&mut self, index: usize) -> Option<String> {
        let (card, rows) = match self.cards.last() {
            Some((card, _)) => (card.clone(), self.card_rows(card)),
            None => return None,
        };
        let row = rows.get(index)?.clone();
        self.card_focus(index);
        match (&card, row.key.as_str()) {
            (Card::List, FILTER | SORT) => {
                self.card_step(index, 1);
                None
            }
            (Card::List, SEARCH) => {
                self.cards.clear();
                self.searching = true;
                self.on_keys = true;
                None
            }
            (Card::List, action) => {
                if self.source.step("list", action, 1).is_some() {
                    return None;
                }
                self.cards.clear();
                let section = self.section_key();
                let effect = self.source.act(action, None, &section);
                self.take(effect, None)
            }
            (Card::Page { key, .. }, action) => {
                if action == SEARCH {
                    self.cards.clear();
                    self.searching = true;
                    self.on_keys = true;
                    return None;
                }
                let key = key.clone();
                if let Some(again) = self.source.step(&key, action, 1) {
                    if let Some((Card::Page { rows, .. }, _)) = self.cards.last_mut() {
                        *rows = again;
                    }
                    return None;
                }
                let section = self.section_key();
                let effect = self.source.act(action, Some(&key), &section);
                let keep = matches!(effect, Effect::Page(..)) || matches!(&effect, Effect::Host(h) if h.starts_with(crate::tools::cores::OPEN_FOLDER));
                if !keep {
                    self.cards.clear();
                }
                self.take(effect, Some(&key))
            }
        }
    }

    /// Whether the search box takes words from the docked keyboard.
    pub fn searching(&self) -> bool {
        self.searching
    }

    /// While searching, whether the keys hold the focus.
    pub fn search_keys(&self) -> bool {
        self.searching && self.on_keys
    }

    /// A shoulder's action while searching moves focus between keys and rows (`screens::search_shoulder`); false otherwise.
    pub fn shoulder(&mut self, key: &str) -> bool {
        match crate::screens::search_shoulder(self.on_keys, key).filter(|_| self.searching) {
            Some(keys) => {
                self.on_keys = keys;
                true
            }
            None => false,
        }
    }

    /// While searching, the focus moved to the keys or the rows by the pointer.
    pub fn focus_keys(&mut self, keys: bool) {
        if self.searching {
            self.on_keys = keys;
        }
    }

    /// The docked keyboard closed, its words kept.
    pub fn end_search(&mut self) {
        self.searching = false;
    }

    /// B on a card: its last page, or the card closed.
    pub fn card_back(&mut self) {
        self.cards.pop();
    }

    pub fn card_open(&self) -> bool {
        !self.cards.is_empty()
    }

    /// Read anew as the screen opens: the cards and the question closed, the marks kept.
    pub fn refresh(&mut self) {
        self.cards.clear();
        self.asked = None;
        self.searching = false;
        self.source.refresh();
    }

    /// The source's jobs taken; a run's end clears the marks, and the row it acted on is focused again.
    pub fn poll(&mut self) -> bool {
        let changed = self.source.poll();
        if let Some((question, asked)) = self.source.take_pending_question() {
            self.asked = Some((question, Asked::Source(asked)));
        }
        self.end_run();
        changed
    }

    fn end_run(&mut self) {
        if self.applied && !self.source.running() {
            self.applied = false;
            self.marks.clear();
        }
        if let Some(key) = self.source.acted_on() {
            if self.shown().iter().any(|i| i.key == key) {
                self.focused = Some(key);
            }
        }
    }

    fn take(&mut self, effect: Effect, key: Option<&str>) -> Option<String> {
        match effect {
            Effect::Done => None,
            Effect::Ask(question, asked) => {
                self.asked = Some((question, Asked::Source(asked)));
                None
            }
            Effect::Mark(mark, ask) => {
                if let Some(key) = key {
                    if self.set_mark(key, Some(&mark)) && ask {
                        self.apply();
                    }
                }
                None
            }
            Effect::Unmark => {
                if let Some(key) = key {
                    self.set_mark(key, None);
                }
                None
            }
            Effect::Page(title, rows) => {
                self.cards.push((Card::Page { key: key.unwrap_or_default().to_owned(), title, rows }, 0));
                None
            }
            Effect::Host(destination) => Some(destination),
        }
    }
}

impl Card {
    fn title<S: Source>(&self, tool: &Tool<S>) -> String {
        match self {
            Card::Page { title, .. } => title.clone(),
            Card::List => tool.source.title().to_owned(),
        }
    }

    fn page_key(&self) -> Option<&str> {
        match self {
            Card::Page { key, .. } => Some(key),
            Card::List => None,
        }
    }
}

/// The plan's question as every tool asks it: No first and focused, Yes; B answers No (EmuSen_Interface.md §15.6).
pub fn plan_question(title: &str, sentences: &[String]) -> Question {
    let words: Vec<&str> = sentences.iter().map(String::as_str).collect();
    confirm(title, &words)
}
