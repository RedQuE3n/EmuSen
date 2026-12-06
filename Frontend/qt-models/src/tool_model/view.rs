use super::list;
use super::qobject::{self, Tool as Shown};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};
use serde_json::{json, Value};

fn text(value: &Value) -> QString {
    QString::from(value.to_string().as_str())
}

impl qobject::ToolModel {
    /// Every property read again from the tool's description.
    pub(super) fn fill(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().filling = true;
        self.as_mut().put();
        self.as_mut().rust_mut().filling = false;
    }

    fn put(mut self: Pin<&mut Self>) {
        let Some(tool) = self.shown.as_ref() else { return };
        let source = &tool.source;
        let title = QString::from(source.title());
        let facts = text(&Value::Array(source.facts().iter().map(|f| json!({ "words": f.words, "tone": f.tone as i32 })).collect()));
        let sections = source.sections();
        let section = QString::from(sections.get(tool.section()).map(|s| s.1.as_str()).unwrap_or_default());
        let section_labels = list(&sections.into_iter().map(|s| s.1).collect::<Vec<_>>());
        let titles: Vec<&str> = source.columns().iter().map(|c| c.title).collect();
        let columns = text(&Value::Array(
            source
                .columns()
                .iter()
                .enumerate()
                .map(|(at, c)| json!({ "key": format!("c{at}"), "toneKey": format!("t{at}"), "shortKey": if c.gives_way { format!("s{at}") } else { String::new() }, "title": c.title, "fill": c.fill, "least": c.least, "trailing": c.trailing }))
                .collect(),
        ));
        let rows = text(&Value::Array(
            tool.rows()
                .iter()
                .map(|item| {
                    let heard: Vec<String> = item.cells.iter().zip(&titles).map(|(c, t)| format!("{t}: {}", c.words)).collect();
                    let mut row = json!({ "key": item.key, "name": heard.join(", ") });
                    for (at, cell) in item.cells.iter().enumerate() {
                        row[format!("c{at}")] = json!(cell.words);
                        row[format!("t{at}")] = json!(cell.tone as i32);
                        row[format!("s{at}")] = json!(cell.short.as_deref().unwrap_or(&cell.words));
                    }
                    row
                })
                .collect(),
        ));
        let current = tool.focus().map_or(-1, |at| at as i32);
        let search_text = QString::from(tool.search());
        let searching = tool.searching();
        let search_keys = tool.search_keys();
        let action_lines = QString::from(tool.action_lines().as_str());
        let pane = tool.pane();
        let sentences = text(&Value::Array(pane.sentences.iter().map(|s| json!({ "words": s.words, "tone": s.tone as i32 })).collect()));
        let bar = tool.bar();
        let help = text(&Value::Array(
            tool.help()
                .iter()
                .map(|(button, label, _)| json!({ "button": button.index() as i32, "label": label, "pair": crate::help::pair_of(*button).map_or(-1, |b| b.index() as i32) }))
                .collect(),
        ));
        let card = tool.card();
        let (card_title, card_breadcrumb, card_rows, card_current, pane_lines, pane_muted, pane_status, pane_status_ok, position_line) = match &card {
            Some((title, breadcrumb, rows, at)) => {
                let shown: Vec<Value> = rows
                    .iter()
                    .map(|r| json!({ "key": r.key, "label": r.label, "value": r.value, "steps": r.steps, "opens": r.opens, "sectionEnd": r.section_end, "dimmed": false }))
                    .collect();
                let pane = rows.get(*at).map(|r| &r.pane);
                let lines = pane.map(|p| p.lines.as_slice()).unwrap_or(&[]);
                (
                    QString::from(title.as_str()),
                    QString::from(breadcrumb.as_str()),
                    text(&Value::Array(shown)),
                    *at as i32,
                    list(&lines.iter().map(|l| l.0.clone()).collect::<Vec<_>>()),
                    list(&lines.iter().map(|l| l.1.clone()).collect::<Vec<_>>()),
                    QString::from(pane.map(|p| p.status.as_str()).unwrap_or_default()),
                    pane.is_some_and(|p| p.status_ok),
                    QString::from(crate::words::position_line(*at, rows.len()).as_str()),
                )
            }
            // With no card the focused row is none, so a card's first row is a change the card's list follows.
            None => (QString::default(), QString::default(), QString::from("[]"), -1, QStringList::default(), QStringList::default(), QString::default(), false, QString::default()),
        };
        let (detail_label, detail_value) = tool
            .card_detail_pane()
            .map_or_else(|| (QString::default(), QString::default()), |(l, v)| (QString::from(l.as_str()), QString::from(v.as_str())));
        let eclipse_view = tool.eclipse_view();
        let eclipse_cores = QString::from(eclipse_view.as_ref().map_or_else(|| "{}".to_owned(), ToString::to_string).as_str());
        let eclipse_help = QString::from(
            eclipse_view
                .as_ref()
                .and_then(|v| v.get("footerHelp"))
                .map_or_else(|| "[]".to_owned(), ToString::to_string)
                .as_str(),
        );
        let eclipse_screen = if !self.eclipse { 0 } else if self.tool == Shown::Cores { 1 } else { source.eclipse_screen_code() };
        let split = split_eclipse_view(eclipse_screen, eclipse_view.as_ref());
        let question = tool.question().cloned();
        let prompt = tool.typing();
        let source_problem = tool.problem();
        let busy = source.running();
        let changed_library = self.busy && !busy && source.changes_library();
        let apply_enabled = tool.can_apply();
        put!(self, title, title, title_changed);
        put!(self, facts, facts, facts_changed);
        put!(self, sections, section_labels, sections_changed);
        put!(self, section, section, section_changed);
        put!(self, columns, columns, columns_changed);
        put!(self, rows, rows, rows_changed);
        put!(self, current, current, current_changed);
        put!(self, search_text, search_text, search_text_changed);
        let typed = self.searching && !searching;
        let opened = !self.searching && searching;
        put!(self, searching, searching, searching_changed);
        put!(self, search_keys, search_keys, search_keys_changed);
        put!(self, action_lines, action_lines, action_lines_changed);
        put!(self, pane_title, QString::from(pane.title.as_str()), pane_title_changed);
        put!(self, pane_caption, QString::from(pane.caption.as_str()), pane_caption_changed);
        put!(self, sentences, sentences, sentences_changed);
        put!(self, summary, QString::from(bar.line.words.as_str()), summary_changed);
        put!(self, summary_tone, bar.line.tone as i32, summary_tone_changed);
        put!(self, progress, bar.progress.unwrap_or(-1.0), progress_changed);
        put!(self, apply_enabled, apply_enabled, apply_enabled_changed);
        put!(self, meter, bar.meter, meter_changed);
        put!(self, meter_words, QString::from(bar.meter_words.as_str()), meter_words_changed);
        put!(self, help, help, help_changed);
        put!(self, card_title, card_title, card_title_changed);
        put!(self, card_breadcrumb, card_breadcrumb, card_breadcrumb_changed);
        put!(self, card_rows, card_rows, card_rows_changed);
        put!(self, card_current, card_current, card_current_changed);
        put!(self, card_pane_lines, pane_lines, card_pane_lines_changed);
        put!(self, card_pane_muted, pane_muted, card_pane_muted_changed);
        put!(self, card_pane_status, pane_status, card_pane_status_changed);
        put!(self, card_pane_status_ok, pane_status_ok, card_pane_status_ok_changed);
        put!(self, card_position_line, position_line, card_position_line_changed);
        put!(self, card_detail_label, detail_label, card_detail_label_changed);
        put!(self, card_detail_value, detail_value, card_detail_value_changed);
        put!(self, eclipse_cores, eclipse_cores, eclipse_cores_changed);
        put!(self, eclipse_help, eclipse_help, eclipse_help_changed);
        put!(self, eclipse_screen, eclipse_screen, eclipse_screen_changed);
        if self.eclipse_state_json != split.state_json {
            let next_state = crate::eclipse_list_model::json_to_variant(&split.state_json);
            self.as_mut().rust_mut().eclipse_state_json = split.state_json;
            self.as_mut().rust_mut().eclipse_state = next_state;
            self.as_mut().eclipse_state_changed();
        }
        let next_rows = QString::from(split.rows_json.as_str());
        let next_aux = QString::from(split.aux_rows_json.as_str());
        let rows_changed = self.eclipse_rows_json != next_rows;
        let aux_changed = self.eclipse_aux_rows_json != next_aux;
        put!(self, eclipse_rows_json, next_rows, eclipse_rows_json_changed);
        put!(self, eclipse_aux_rows_json, next_aux, eclipse_aux_rows_json_changed);
        put!(self, eclipse_focused_index, split.focused_index, eclipse_focused_index_changed);
        if rows_changed && self.eclipse_focused_index == split.focused_index {
            self.as_mut().eclipse_focused_index_changed();
        }
        put!(self, eclipse_focused_zone, split.focused_zone, eclipse_focused_zone_changed);
        put!(self, eclipse_filter_index, split.filter_index, eclipse_filter_index_changed);
        put!(self, eclipse_aux_index, split.aux_index, eclipse_aux_index_changed);
        if aux_changed && self.eclipse_aux_index == split.aux_index {
            self.as_mut().eclipse_aux_index_changed();
        }
        put!(self, eclipse_focused_key, QString::from(split.focused_key.as_str()), eclipse_focused_key_changed);
        put!(self, eclipse_counter, QString::from(split.counter.as_str()), eclipse_counter_changed);
        let closed = self.card_open && card.is_none();
        put!(self, card_open, card.is_some(), card_open_changed);
        if let Some(err) = source_problem {
            self.as_mut().rust_mut().source_problem_shown = true;
            put!(self, problem, QString::from(err.as_str()), problem_changed);
        } else if self.source_problem_shown {
            self.as_mut().rust_mut().source_problem_shown = false;
            put!(self, problem, QString::default(), problem_changed);
        }
        let closed_typing = self.typing && prompt.is_none();
        match prompt {
            Some((title, sub, secret)) => {
                put!(self, typing_title, QString::from(title.as_str()), typing_title_changed);
                put!(self, typing_prompt, QString::from(sub.as_str()), typing_prompt_changed);
                put!(self, typing_secret, secret, typing_secret_changed);
                put!(self, typing, true, typing_changed);
            }
            None => put!(self, typing, false, typing_changed),
        }
        let closed_asking = self.asking && question.is_none();
        match &question {
            Some(q) => {
                put!(self, question_title, QString::from(q.title.as_str()), question_title_changed);
                put!(self, question_sentences, list(&q.sentences), question_sentences_changed);
                put!(self, question_caption, QString::from(q.caption.as_str()), question_caption_changed);
                put!(self, question_choices, list(&q.choices), question_choices_changed);
                put!(self, question_back, crate::question::back_index(&q), question_back_changed);
                put!(self, asking, true, asking_changed);
            }
            None => put!(self, asking, false, asking_changed),
        }
        // A card or question closed leaves the focus back with the list/grid.
        if ((closed || closed_asking || closed_typing) && card.is_none() && question.is_none() && !self.typing && !search_keys) || typed {
            self.as_mut().list_focused();
        }
        if opened {
            self.as_mut().search_opened();
        }
        put!(self, busy, busy, busy_changed);
        if changed_library {
            self.as_mut().library_changed();
        }
    }
}

struct SplitEclipseView {
    state_json: String,
    rows_json: String,
    aux_rows_json: String,
    focused_index: i32,
    focused_zone: i32,
    filter_index: i32,
    aux_index: i32,
    focused_key: String,
    counter: String,
}

impl Default for SplitEclipseView {
    fn default() -> Self {
        SplitEclipseView {
            state_json: "{}".to_owned(),
            rows_json: "[]".to_owned(),
            aux_rows_json: "[]".to_owned(),
            focused_index: -1,
            focused_zone: 0,
            filter_index: 0,
            aux_index: -1,
            focused_key: String::new(),
            counter: String::new(),
        }
    }
}

fn take_i32(map: &mut serde_json::Map<String, Value>, key: &str, fallback: i32) -> i32 {
    map.remove(key).and_then(|v| v.as_i64()).map_or(fallback, |n| n as i32)
}

fn take_str(map: &mut serde_json::Map<String, Value>, key: &str) -> String {
    map.remove(key).and_then(|v| match v { Value::String(s) => Some(s), _ => None }).unwrap_or_default()
}

fn strip_focused_rows(val: Option<Value>) -> Vec<Value> {
    let Some(Value::Array(mut arr)) = val else { return Vec::new() };
    for item in &mut arr {
        if let Value::Object(ref mut obj) = item {
            obj.remove("focused");
        }
    }
    arr
}

fn split_eclipse_view(screen: i32, view: Option<&Value>) -> SplitEclipseView {
    let mut out = SplitEclipseView::default();
    let Some(Value::Object(src)) = view else { return out };
    let mut map = src.clone();
    map.remove("footerHelp");

    match screen {
        1 => {
            let cards = map.remove("cards").unwrap_or_else(|| json!([]));
            out.rows_json = cards.to_string();
            out.focused_index = take_i32(&mut map, "focusedConsoleIndex", -1);
            out.focused_zone = take_i32(&mut map, "focusZoneCode", 1);
            out.filter_index = take_i32(&mut map, "focusedTopIndex", 0);
            out.focused_key = take_str(&mut map, "focusedAsideKey");
            map.remove("focusZone");
            map.remove("focusedConsole");
            map.remove("focusedAsideIndex");
            map.remove("asideKeys");
            let empty_installed = map.get("labels").and_then(|l| l.get("emptyInstalled")).and_then(Value::as_str).unwrap_or_default().to_owned();
            let mut aux_rows: Vec<Value> = Vec::new();
            if let Some(Value::Object(ref mut aside)) = map.get_mut("aside") {
                out.counter = take_str(aside, "footerSummary");
                let inst_h = take_str(aside, "installedHeading");
                let avail_h = take_str(aside, "availableHeading");
                let note = take_str(aside, "note");
                let installed = match aside.remove("installed") { Some(Value::Array(a)) => a, _ => Vec::new() };
                let available = match aside.remove("available") { Some(Value::Array(a)) => a, _ => Vec::new() };
                if !inst_h.is_empty() {
                    aux_rows.push(json!({ "kind": 0, "text": inst_h, "objectName": "asideInstalledHeading", "first": true }));
                }
                if installed.is_empty() && !empty_installed.is_empty() {
                    aux_rows.push(json!({ "kind": 1, "text": empty_installed }));
                }
                for (i, mut row) in installed.into_iter().enumerate() {
                    if let Value::Object(ref mut obj) = row {
                        let key_match = obj.get("key").and_then(Value::as_str) == Some(out.focused_key.as_str());
                        obj.insert("kind".into(), json!(2));
                        obj.insert("coreIndex".into(), json!(i));
                        obj.insert("objectName".into(), json!(format!("asideCore.{i}")));
                        if out.focused_zone == 2 && key_match {
                            out.aux_index = aux_rows.len() as i32;
                        }
                    }
                    aux_rows.push(row);
                }
                if !avail_h.is_empty() {
                    aux_rows.push(json!({ "kind": 0, "text": avail_h, "objectName": "asideAvailableHeading", "first": false }));
                }
                for (i, mut row) in available.into_iter().enumerate() {
                    if let Value::Object(ref mut obj) = row {
                        let key_match = obj.get("key").and_then(Value::as_str) == Some(out.focused_key.as_str());
                        obj.insert("kind".into(), json!(3));
                        obj.insert("availIndex".into(), json!(i));
                        obj.insert("objectName".into(), json!(format!("asideAvail.{i}")));
                        if out.focused_zone == 2 && key_match {
                            out.aux_index = aux_rows.len() as i32;
                        }
                    }
                    aux_rows.push(row);
                }
                if !note.is_empty() {
                    aux_rows.push(json!({ "kind": 4, "text": note, "objectName": "asideNote" }));
                }
            }
            out.aux_rows_json = Value::Array(aux_rows).to_string();
            out.state_json = Value::Object(map).to_string();
        }
        2..=4 | 9 => {
            let rows = strip_focused_rows(map.remove("rows"));
            out.rows_json = Value::Array(rows).to_string();
            out.focused_index = take_i32(&mut map, "focusedIndex", -1);
            out.focused_zone = take_i32(&mut map, "focusedZone", 1);
            out.filter_index = take_i32(&mut map, "focusedFilterIndex", 0);
            out.aux_index = take_i32(&mut map, "focusedToggleIndex", 0);
            out.focused_key = take_str(&mut map, "focusedAsideKey");
            out.counter = take_str(&mut map, "counter");
            out.state_json = Value::Object(map).to_string();
        }
        5 => {
            let rows = strip_focused_rows(map.remove("rows"));
            out.focused_index = take_i32(&mut map, "focusedIndex", -1);
            out.focused_zone = take_i32(&mut map, "focusZone", 1);
            out.counter = take_str(&mut map, "positionText");
            if out.focused_index >= 0 {
                if let Some(row) = rows.get(out.focused_index as usize) {
                    out.focused_key = row.get("key").and_then(Value::as_str).unwrap_or_default().to_owned();
                }
            }
            out.rows_json = Value::Array(rows).to_string();
            out.state_json = Value::Object(map).to_string();
        }
        8 => {
            let orig_idx = take_i32(&mut map, "focusedOrigIndex", -1);
            map.remove("focusedVisualIndex");
            map.remove("focusedRowY");
            out.focused_zone = take_i32(&mut map, "zoneCode", 3);
            out.aux_index = take_i32(&mut map, "browseCursor", 0);
            out.counter = take_str(&mut map, "positionCounter");
            out.focused_key = if orig_idx >= 0 { orig_idx.to_string() } else { String::new() };
            map.remove("masterFocused");
            if let Some(Value::Object(ref mut db)) = map.get_mut("dbCard") {
                db.remove("browseFocused");
                db.remove("updateFocused");
                db.remove("pruneFocused");
            }
            if let Some(Value::Object(ref mut add)) = map.get_mut("addCard") {
                add.remove("focused");
            }
            let groups = match map.remove("groups") { Some(Value::Array(a)) => a, _ => Vec::new() };
            let mut flat_rows: Vec<Value> = Vec::new();
            for (gi, g) in groups.into_iter().enumerate() {
                if let Value::Object(mut gobj) = g {
                    let title = gobj.remove("title").unwrap_or_else(|| json!(""));
                    let object_name = gobj.remove("objectName").unwrap_or_else(|| json!(""));
                    flat_rows.push(json!({ "kind": 0, "title": title, "objectName": object_name, "first": gi == 0 }));
                    for mut row in strip_focused_rows(gobj.remove("rows")) {
                        if let Value::Object(ref mut robj) = row {
                            robj.insert("kind".into(), json!(1));
                            if robj.get("origIndex").and_then(Value::as_i64) == Some(i64::from(orig_idx)) {
                                out.focused_index = flat_rows.len() as i32;
                            }
                        }
                        flat_rows.push(row);
                    }
                }
            }
            out.rows_json = Value::Array(flat_rows).to_string();
            out.aux_rows_json = Value::Array(strip_focused_rows(map.remove("browseRows"))).to_string();
            out.state_json = Value::Object(map).to_string();
        }
        _ => {}
    }
    out
}
