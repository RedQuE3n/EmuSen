use super::*;

impl SettingsView {
    /// The rows shown: the section's from the description, or a page's: a group's every row of Galaxia's, or a console's.
    pub(crate) fn entries(&self) -> Vec<Value> {
        if let Some(rows) = self.page().and_then(|p| self.controller_entries(p)) {
            return rows;
        }
        if let Some(rows) = self.page().and_then(|p| self.shaders_entries(p)) {
            return rows;
        }
        if let Some(rows) = self.page().and_then(|p| self.themes_entries(p)) {
            return rows;
        }
        if let Some(rows) = self.page().and_then(|p| self.scrape_entries(p)) {
            return rows;
        }
        match self.page() {
            Some(Page::Group(group)) => {
                let mut rows = Vec::new();
                if let Some(models) = self.read.rows.as_object() {
                    for (model, list) in models {
                        for row in list.as_array().into_iter().flatten().filter(|r| r["group"] == group.as_str()) {
                            let mut entry = json!({ "id": text_of(&row["key"]).to_lowercase(), "row": format!("{model} {}", text_of(&row["key"])) });
                            // The description's own words for a group's row, its short line and its pane (EmuSen_Qt.md §3.4.11).
                            if let Some(own) = self.description["groups"][group.as_str()][text_of(&row["key"])].as_object() {
                                own.iter().for_each(|(k, v)| entry[k] = v.clone());
                            }
                            rows.push(entry);
                        }
                    }
                }
                if let Some(chips) = self.description["groups"][group.as_str()]["_chips"].as_array() {
                    fn key_of(e: &Value) -> &str { e["row"].as_str().and_then(|r| r.split_once(' ')).map_or("", |(_, k)| k) }
                    let order: Vec<&str> = chips.iter().filter_map(Value::as_str).collect();
                    let mut main: Vec<Value> = rows.iter().filter(|e| !order.contains(&key_of(e))).cloned().collect();
                    for k in &order {
                        if let Some(found) = rows.iter().find(|e| key_of(e) == *k) {
                            main.push(found.clone());
                        }
                    }
                    return main;
                }
                rows
            }
            Some(Page::Output) => self.output_choices().into_iter().map(|(v, label)| json!({ "id": format!("output:{v}"), "output": v, "output_label": label })).collect(),
            Some(Page::About) => Self::about_entries(),
            Some(page) => self.console_entries(page),
            None if self.description["sections"][self.section]["from"] == "consoles" => {
                self.listed_consoles().into_iter().map(|c| json!({ "id": format!("console:{}", c.console), "console": c.console })).collect()
            }
            None => self.description["sections"][self.section]["rows"].as_array().into_iter().flatten().filter(|e| self.section_row_shown(e)).cloned().collect(),
        }
    }

    /// Whether a top-level section row is shown for the active theme surface.
    pub(super) fn section_row_shown(&self, entry: &Value) -> bool {
        if !self.controller_shown(entry) {
            return false;
        }
        let id = entry["id"].as_str().unwrap_or_default();
        // Reference BigScreen omits Big picture (R-20261112-12); Eclipse and themed Desktop expose it.
        if id == "bigscreen" && !self.eclipse && !self.themed_settings {
            return false;
        }
        // Eclipse moves Compressed discs to Tools; Reference keeps it in Library.
        if id == "discs" && self.eclipse && self.description["sections"][self.section]["id"] == "library" {
            return false;
        }
        true
    }

    /// Index where a group page's aside chips begin (Scraping's 11 media kinds); none elsewhere (R-20261116-22).
    pub fn chip_start(&self) -> Option<usize> {
        let Some(Page::Group(group)) = self.page() else { return None };
        let chips = self.description["groups"][group.as_str()]["_chips"].as_array()?;
        let order: Vec<&str> = chips.iter().filter_map(Value::as_str).collect();
        let entries = self.entries();
        let start = entries.iter().position(|e| e["row"].as_str().and_then(|r| r.split_once(' ')).is_some_and(|(_, k)| order.contains(&k)))?;
        Some(start)
    }


    /// Whether a page of the card manager is shown, whose rows `settings_saves.rs` resolves.
    pub(crate) fn on_saves(&self) -> bool {
        matches!(self.page(), Some(Page::Saves(..) | Page::Save(..) | Page::Delete(..)))
    }

    pub(crate) fn card_row(&self, entry: &Value) -> Option<cards::Row> {
        let console = self.console()?;
        let at = entry["card"].as_u64()? as usize;
        cards::rows(&console.media, &console.schema, &|k| console.value(k), false).into_iter().nth(at)
    }

    /// The consoles a row is set for: every console Serenity has a screen for, those whose screen is a television, or the console whose page is open.
    pub(crate) fn consoles(&self, which: &str) -> Vec<String> {
        if which == "this" {
            return self.page().and_then(Page::console).map(|c| vec![c.to_owned()]).unwrap_or_default();
        }
        let screens = self.read.catalogue["screens"].as_array().cloned().unwrap_or_default();
        let mut out: Vec<String> = Vec::new();
        for s in screens.iter().filter(|s| which == "every" || s["kind"] == "Television") {
            let console = text_of(&s["console"]);
            if !out.contains(&console) {
                out.push(console);
            }
        }
        out
    }

    pub(crate) fn keyed(&self, entry: &Value) -> Option<Keyed<'_>> {
        let reference = entry["row"].as_str()?;
        let (model, key) = reference.split_once(' ')?;
        let (model_name, list) = self.read.rows.as_object()?.iter().find(|(m, _)| m.as_str() == model)?;
        let row = list.as_array()?.iter().find(|r| r["key"] == key)?;
        let consoles = if model == "GraphicsConfig.Consoles" { self.consoles(entry["consoles"].as_str().unwrap_or("every")) } else { Vec::new() };
        Some(Keyed { model: model_name.as_str(), row, consoles })
    }

    pub(super) fn document(&self, model: &str) -> &Value {
        document_of(model, &self.read.app, &self.read.graphics)
    }


    /// The rows shown.
    pub fn rows(&self) -> Vec<Row> {
        self.entries().iter().map(|e| self.row(e)).collect()
    }

    pub(crate) fn row(&self, entry: &Value) -> Row {
        if let Some(row) = self.controller_row(entry) {
            return row;
        }
        if let Some(row) = self.shaders_row(entry) {
            return row;
        }
        if let Some(row) = self.themes_row(entry) {
            return row;
        }
        if let Some(row) = self.scrape_row(entry) {
            return row;
        }
        if let Some(row) = self.console_row(entry) {
            return row;
        }
        if let Some(device) = entry["output"].as_str() {
            let label = text_of(&entry["output_label"]);
            let chosen = self.output_stored() == device;
            return Row {
                id: text_of(&entry["id"]),
                label,
                value: if chosen { "● In use".to_owned() } else { String::new() },
                kind: RowKind::Choice,
                held: false,
                marked: chosen,
                code: false,
            };
        }
        if entry["about_row"] == true {
            return Row {
                id: text_of(&entry["id"]),
                label: text_of(&entry["label"]),
                value: text_of(&entry["value_text"]),
                kind: RowKind::Action,
                held: false,
                marked: false,
                code: entry["code"] == true,
            };
        }
        let keyed = self.keyed(entry);
        let label = keyed.as_ref().map_or_else(|| text_of(&entry["label"]), |k| text_of(&k.row["label"]));
        let kind = if keyed.is_some() || entry.get("filter").is_some() {
            RowKind::Steps
        } else if entry.get("page").is_some() || entry.get("door").is_some() || entry.get("folder").is_some() {
            RowKind::Opens
        } else {
            RowKind::Action
        };
        let held = keyed.as_ref().is_some_and(|k| k.row["locked"] == true) || self.declined(entry);
        Row { id: text_of(&entry["id"]), label: self.fill(&label, ""), value: self.value(entry).0, kind, held, marked: false, code: self.is_code(entry) }
    }

    /// A row of the description a console's state declines: a door whose filter is not chosen, a folder to forget that is not set, a door whose fact (`needs`) counts none: Cheats with no game played or none in its list.
    pub(super) fn declined(&self, entry: &Value) -> bool {
        if let Some(fact) = entry["needs"].as_str() {
            return !self.facts[fact].as_u64().is_some_and(|n| n > 0);
        }
        if let Some(filter) = entry["while"].as_str() {
            let name = self.filter_name(&json!(filter));
            return !self.consoles("this").iter().all(|c| {
                let chosen = at(&self.read.graphics, &format!("Consoles.{c}.ScreenFilter")).map(text_of).unwrap_or_default();
                chosen == name || (filter == "CRT" && crate::settings_shaders::pack_preset(&chosen).is_some())
            });
        }
        if let Some(clear) = entry["clear"].as_str() {
            let (model, key) = clear.split_once(' ').unwrap_or((clear, ""));
            return at(self.document(model), key).map(text_of).unwrap_or_default().is_empty();
        }
        false
    }


    /// Left or Right on a row of values: the next value, saved; a row set across consoles takes it on each.
    pub fn step(&mut self, index: usize, by: i32) -> Outcome {
        let Some(entry) = self.entries().get(index).cloned() else { return Outcome::Nothing };
        if let Some(outcome) = self.controller_step(&entry, by) {
            return outcome;
        }
        if let Some(outcome) = self.shaders_step(&entry, by) {
            return outcome;
        }
        if let Some(outcome) = self.themes_step(&entry, by) {
            return outcome;
        }
        if let Some(outcome) = self.scrape_step(&entry) {
            return outcome;
        }
        if let Some(outcome) = self.console_step(&entry, by) {
            return outcome;
        }
        let (_, chosen, count) = self.value(&entry);
        if let Some(keyed) = self.keyed(&entry) {
            if keyed.row["locked"] == true {
                return Outcome::Nothing;
            }
            let key = text_of(&keyed.row["key"]);
            let kind = text_of(&keyed.row["kind"]);
            let model = keyed.model.to_owned();
            let consoles = keyed.consoles.clone();
            let text = if kind == "count" {
                let now = self.stored(&keyed).first().and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0);
                let (low, high) = (keyed.row["min"].as_f64().unwrap_or(f64::MIN), keyed.row["max"].as_f64().unwrap_or(f64::MAX));
                format!("{}", (now + f64::from(by)).clamp(low, high))
            } else {
                let choices = self.choices(&entry, &keyed);
                if choices.is_empty() {
                    return Outcome::Nothing;
                }
                let next = chosen.map_or(if by > 0 { 0 } else { count - 1 }, |i| wrapped(i, by, count));
                choices[next].0.clone()
            };
            return if consoles.is_empty() {
                let document = if model.starts_with("GraphicsConfig") { &mut self.read.graphics } else { &mut self.read.app };
                let old = at(document, &key).cloned();
                set_at(document, &key, typed(old.as_ref(), &kind, &text));
                let saved = if model.starts_with("GraphicsConfig") { Model::Graphics } else { Model::App };
                Outcome::Saved(saved, document.clone())
            } else {
                for c in consoles {
                    set_at(&mut self.read.graphics, &format!("Consoles.{c}.{key}"), json!(text));
                }
                Outcome::Saved(Model::Graphics, self.read.graphics.clone())
            };
        }
        if entry.get("filter").is_some() && count > 0 {
            let next = chosen.map_or(if by > 0 { 0 } else { count - 1 }, |i| wrapped(i, by, count));
            let name = self.filter_name(&entry["filter"]);
            let off = self.filter_name(&entry["off"]);
            let setting = text_of(&entry["setting"]);
            for c in self.consoles(entry["consoles"].as_str().unwrap_or("every")) {
                if next == 0 {
                    set_at(&mut self.read.graphics, &format!("Consoles.{c}.ScreenFilter"), json!(off));
                } else {
                    set_at(&mut self.read.graphics, &format!("Consoles.{c}.ScreenFilter"), json!(name));
                    let parameters = &mut self.read.graphics["ShaderParameters"];
                    if !parameters.is_object() {
                        *parameters = json!({});
                    }
                    parameters[&c][&name][&setting] = json!((next - 1).to_string());
                }
            }
            return Outcome::Saved(Model::Graphics, self.read.graphics.clone());
        }
        Outcome::Nothing
    }

    /// Whether X takes a row back to a default: a changeable Galaxia, CRT, console schema, cards mode, edge or screen row (R-20261116-22).
    pub fn defaultable(&self, index: usize) -> bool {
        let Some(entry) = self.entries().get(index).cloned() else { return false };
        if let Some(keyed) = self.keyed(&entry) {
            return keyed.row["locked"] != true && !self.declined(&entry);
        }
        if entry.get("filter").is_some() {
            return true;
        }
        if let Some(key) = entry["schema"].as_str() {
            return key != consoles::ENGINE_KEY && self.console().and_then(|c| c.row(key)).is_some_and(|r| !r.locked);
        }
        if entry["page"] == "cards" {
            return self.console().and_then(|c| c.media.first().and_then(|m| cards::keys(m, &c.schema).mode)).is_some_and(|r| !r.locked);
        }
        if entry["edge"].as_str().and_then(Edge::by_key).is_some() || entry["filters"] == "suiting" {
            return self.page().and_then(Page::console).is_some();
        }
        false
    }

    /// Whether a row currently differs from its default or has an explicit override.
    pub fn row_modified(&self, index: usize) -> bool {
        let Some(entry) = self.entries().get(index).cloned() else { return false };
        if let Some(keyed) = self.keyed(&entry) {
            let key = text_of(&keyed.row["key"]);
            let default = text_of(&keyed.row["default"]);
            let kind = text_of(&keyed.row["kind"]);
            if keyed.consoles.is_empty() {
                let current = at(self.document(keyed.model), &key).cloned();
                let target = typed(current.as_ref(), &kind, &default);
                return current.is_some_and(|v| v != target);
            }
            return keyed.consoles.iter().any(|c| at(&self.read.graphics, &format!("Consoles.{c}.{key}")).is_some());
        }
        if let Some(key) = entry["schema"].as_str() {
            return key != consoles::ENGINE_KEY && self.console().is_some_and(|c| at(&self.read.graphics, &format!("Consoles.{}.{key}", c.console)).is_some());
        }
        if let Some(edge) = entry["edge"].as_str().and_then(Edge::by_key) {
            return self.console().is_some_and(|c| at(&self.read.graphics, &format!("Consoles.{}.{}", c.console, edge.key)).is_some());
        }
        if entry["filters"] == "suiting" || entry.get("filter").is_some() {
            return self.console().is_some_and(|c| at(&self.read.graphics, &format!("Consoles.{}.ScreenFilter", c.console)).is_some());
        }
        false
    }

    /// One badge string per top-level section in `sections()`.
    pub fn section_badges(&self) -> Vec<String> {
        let keys = self.section_keys();
        keys.into_iter()
            .map(|k| {
                if k == "consoles" {
                    let count = self.listed_consoles().len();
                    if count > 0 { count.to_string() } else { String::new() }
                } else {
                    String::new()
                }
            })
            .collect()
    }

    /// X on a row: its value back to its default, Galaxia's, console schema's, cards mode's, edge's or screen's; nothing on a row with none.
    pub fn to_default(&mut self, index: usize) -> Outcome {
        if !self.defaultable(index) {
            return Outcome::Nothing;
        }
        let entry = self.entries()[index].clone();
        let forget = |document: &mut Value, parent: &str, key: &str| {
            if let Some(map) = parent.split('.').try_fold(&mut *document, |v, part| v.get_mut(part)).and_then(Value::as_object_mut) {
                map.remove(key);
            }
        };
        if let Some(keyed) = self.keyed(&entry) {
            let (key, kind, default) = (text_of(&keyed.row["key"]), text_of(&keyed.row["kind"]), text_of(&keyed.row["default"]));
            let (model, consoles) = (keyed.model.to_owned(), keyed.consoles.clone());
            if consoles.is_empty() {
                let graphics = model.starts_with("GraphicsConfig");
                let document = if graphics { &mut self.read.graphics } else { &mut self.read.app };
                let old = at(document, &key).cloned();
                set_at(document, &key, typed(old.as_ref(), &kind, &default));
                return Outcome::Saved(if graphics { Model::Graphics } else { Model::App }, document.clone());
            }
            for c in consoles {
                forget(&mut self.read.graphics, &format!("Consoles.{c}"), &key);
            }
            return Outcome::Saved(Model::Graphics, self.read.graphics.clone());
        }
        if let Some(key) = entry["schema"].as_str() {
            let Some(console) = self.console().map(|c| c.console.clone()) else { return Outcome::Nothing };
            return self.set(&console, key, None);
        }
        if entry["page"] == "cards" {
            let target = self.console().and_then(|c| Some((c.console.clone(), cards::keys(c.media.first()?, &c.schema).mode?.key.clone())));
            let Some((console, key)) = target else { return Outcome::Nothing };
            return self.set(&console, &key, None);
        }
        if let Some(edge) = entry["edge"].as_str().and_then(Edge::by_key) {
            let Some(c) = self.page().and_then(Page::console).map(str::to_owned) else { return Outcome::Nothing };
            forget(&mut self.read.graphics, &format!("Consoles.{c}"), edge.key);
            return Outcome::Saved(Model::Graphics, self.read.graphics.clone());
        }
        if entry["filters"] == "suiting" {
            let Some(c) = self.page().and_then(Page::console).map(str::to_owned) else { return Outcome::Nothing };
            forget(&mut self.read.graphics, &format!("Consoles.{c}"), "ScreenFilter");
            return Outcome::Saved(Model::Graphics, self.read.graphics.clone());
        }
        let name = self.filter_name(&entry["filter"]);
        for c in self.consoles(entry["consoles"].as_str().unwrap_or("every")) {
            forget(&mut self.read.graphics, &format!("Consoles.{c}"), "ScreenFilter");
            forget(&mut self.read.graphics, &format!("ShaderParameters.{c}"), &name);
        }
        Outcome::Saved(Model::Graphics, self.read.graphics.clone())
    }

    /// A on a row: a value steps on, a page opens, a door is the screens' to open.
    pub fn choose(&mut self, index: usize) -> Outcome {
        let Some(entry) = self.entries().get(index).cloned() else { return Outcome::Nothing };
        if let Some(outcome) = self.controller_choose(&entry, index) {
            return outcome;
        }
        if let Some(outcome) = self.shaders_choose(&entry, index) {
            return outcome;
        }
        if let Some(outcome) = self.themes_choose(&entry) {
            return outcome;
        }
        if let Some(outcome) = self.scrape_choose(&entry) {
            return outcome;
        }
        if let Some(outcome) = self.console_choose(&entry, index) {
            return outcome;
        }
        if entry["page"] == "output" {
            return self.open(Page::Output, self.row(&entry).label, index);
        }
        if entry["page"] == "about" {
            return self.open(Page::About, "About EmuSen".to_owned(), index);
        }
        if entry["page"] == "ScrapeRun" {
            self.scrape.status_note.clear();
            let opened = self.open(Page::ScrapeRun, "Scraping".to_owned(), index);
            return Outcome::All(vec![opened, Outcome::ScrapeRefresh]);
        }
        if let Some(device) = entry["output"].as_str() {
            set_at(&mut self.read.app, "SoundOutputDevice", json!(device));
            return Outcome::Saved(Model::App, self.read.app.clone());
        }
        if self.keyed(&entry).is_some() || entry.get("filter").is_some() {
            return self.step(index, 1);
        }
        if let Some(group) = entry["page"].as_str() {
            return self.open(Page::Group(group.to_owned()), text_of(&entry["label"]), index);
        }
        if let Some(key) = entry["folder"].as_str() {
            let (model, field) = key.split_once(' ').unwrap_or((key, ""));
            let start = at(self.document(model), field).map(text_of).unwrap_or_default();
            return Outcome::ChooseFolder { key: key.to_owned(), start };
        }
        if let Some(folder) = entry["open"].as_str() {
            return self.read.folders.get(folder).map_or(Outcome::Nothing, |path| Outcome::OpenFolder(path.clone()));
        }
        if entry["door"] == "themes" && self.themed_settings && !self.eclipse {
            self.theme_kind = crate::themes::Kind::EmuSen;
            return self.open(Page::Themes, text_of(&entry["label"]), index);
        }
        if entry["door"] == "cards" {
            if self.themed_settings && self.eclipse {
                return self.open_saves_workbench(None);
            }
            let chosen_sys = self
                .read
                .consoles
                .consoles
                .iter()
                .find(|c| c.runs() && c.media.iter().any(|m| !m.cards.is_empty()))
                .or_else(|| self.read.consoles.consoles.iter().find(|c| c.runs() && !c.media.is_empty()))
                .map(|c| c.console.clone());
            if let Some(console) = chosen_sys {
                return self.open(Page::Cards(console), text_of(&entry["label"]), index);
            }
            return self.open(Page::Group("Saves and states".to_owned()), text_of(&entry["label"]), index);
        }
        entry["door"].as_str().map_or(Outcome::Nothing, |d| Outcome::Door(d.to_owned()))
    }


    /// Handles inline pills across Themes, Consoles filters, Display appearance swatches, Sound Test Cue, and Tools Quick Actions.
    pub fn handle_inline_pill(&mut self, index: i32) -> Outcome {
        if self.page() == Some(&Page::Themes) {
            return if self.choose_inline_pill(index) { Outcome::Shown } else { Outcome::Nothing };
        }
        let sec_key = self.section_keys().get(self.section).cloned().unwrap_or_default();
        if self.page().is_none() && sec_key == "consoles" {
            let changed = match index {
                0 => {
                    let prev = self.consoles_with_games;
                    self.consoles_with_games = false;
                    prev
                }
                1 => {
                    if self.has_consoles_with_games() && !self.consoles_with_games {
                        self.consoles_with_games = true;
                        true
                    } else {
                        false
                    }
                }
                2 => self.set_consoles_maker("All"),
                3 => self.set_consoles_maker("Nintendo"),
                4 => self.set_consoles_maker("Sony"),
                5 => self.set_consoles_maker("Sega"),
                _ => false,
            };
            return if changed { Outcome::Shown } else { Outcome::Nothing };
        }
        if self.page().is_none() && sec_key == "display" {
            let mode = match index {
                0 => "dark",
                1 => "dawn",
                2 => "dusk",
                _ => return Outcome::Nothing,
            };
            set_at(&mut self.read.app, "Appearance", json!(mode));
            return Outcome::Saved(Model::App, self.read.app.clone());
        }
        if (self.page().is_none() && sec_key == "sound") || matches!(self.page(), Some(Page::Output)) {
            if index == 0 {
                self.sound_test_cue_count = self.sound_test_cue_count.saturating_add(1);
                let dev = self.output_stored_label();
                self.sound_test_cue_notice = format!("Test cue played on {dev} [Planned]");
                return Outcome::TestCue(dev);
            }
            return Outcome::Nothing;
        }
        if self.page().is_none() && sec_key == "tools" {
            return match index {
                0 => Outcome::Door("library".to_owned()),
                1 => Outcome::Door("cores".to_owned()),
                2 => Outcome::Door("scraper".to_owned()),
                _ => Outcome::Nothing,
            };
        }
        Outcome::Nothing
    }

    /// The folder chosen in the dialog for a folder row's key, saved as its model's every other value is.
    pub fn set_folder(&mut self, key: &str, path: &str) -> Outcome {
        let Some((model, field)) = key.split_once(' ') else { return Outcome::Nothing };
        let graphics = model.starts_with("GraphicsConfig");
        let document = if graphics { &mut self.read.graphics } else { &mut self.read.app };
        set_at(document, field, json!(path));
        Outcome::Saved(if graphics { Model::Graphics } else { Model::App }, document.clone())
    }

}
