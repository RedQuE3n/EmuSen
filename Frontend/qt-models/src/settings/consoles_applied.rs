use super::*;

impl SettingsView {
    /// The console a page is of.
    pub(crate) fn console(&self) -> Option<&Console> {
        self.page().and_then(Page::console).and_then(|c| self.read.consoles.console(c))
    }

    /// Resolves the open or focused console and its active engine for Eclipse Core Options.
    pub fn active_console_core(&self, focused: usize) -> Option<(String, String)> {
        let c = self.console().or_else(|| {
            if self.page().is_none() && self.section_keys().get(self.section).map(String::as_str) == Some("consoles") {
                self.listed_consoles().get(focused).copied()
            } else {
                None
            }
        })?;
        if !c.runs() {
            return None;
        }
        Some((c.console.clone(), c.engine()))
    }

    pub(crate) fn console_word(&self, name: &str) -> String {
        self.description["consoles"]["words"][name].as_str().unwrap_or_default().to_owned()
    }

    /// The keys a console's page draws in rows of its own, so the schema's rows leave them out: those the description names, and the media's.
    pub(super) fn own_keys(&self, console: &Console) -> Vec<String> {
        let named = ["page", "firmware"].iter().flat_map(|p| self.description["consoles"][p].as_array().cloned().unwrap_or_default());
        let mut keys: Vec<String> = named.filter_map(|e| e["schema"].as_str().filter(|k| *k != "*").map(str::to_owned)).collect();
        keys.extend(console.media_keys());
        keys
    }

    /// Whether a console's screen is a television, by Serenity's catalogue.
    pub(crate) fn television(&self, console: &str) -> bool {
        self.read.catalogue["screens"].as_array().into_iter().flatten().any(|s| s["console"] == console && s["kind"] == "Television")
    }

    /// A crop's four edge rows (display.rs `EDGES`), each marked as the description's entry is, where the console's `Overscan` holds the entry's value.
    pub(super) fn edge_entries(&self, console: &str, entry: &Value) -> Vec<Value> {
        let overscan = at(&self.read.graphics, &format!("Consoles.{console}.Overscan")).map(text_of).unwrap_or_default();
        if entry["edges"] != true || overscan != display::CUSTOM {
            return Vec::new();
        }
        let id = text_of(&entry["id"]);
        display::EDGES.iter().map(|e| json!({ "id": format!("{id}:{}", e.key), "edge": e.key, "hint": e.hint, "pause": entry["pause"] })).collect()
    }

    /// The open console's stored percentage at an edge.
    pub(super) fn edge_percent(&self, edge: Edge) -> f64 {
        let console = self.page().and_then(Page::console).unwrap_or_default();
        display::edge_percent(&at(&self.read.graphics, &format!("Consoles.{console}.{}", edge.key)).map(text_of).unwrap_or_default())
    }

    /// A console page's rows: its own page from the description with the schema's other rows in place of `*`, each group under a heading; the engines; the firmware's needs and rows; the media's.
    pub(super) fn console_entries(&self, page: &Page) -> Vec<Value> {
        let Some(console) = self.console() else { return Vec::new() };
        let value = |k: &str| console.value(k);
        match page {
            Page::Console(_) => {
                let television = self.television(&console.console);
                let own = self.own_keys(console);
                let mut out = Vec::new();
                for e in self.description["consoles"]["page"].as_array().into_iter().flatten() {
                    if !self.in_card_scope && e["pause_only"] == true {
                        continue;
                    }
                    match e["screen"].as_str() {
                        Some("Television") if !television => continue,
                        Some("other") if television => continue,
                        _ => {}
                    }
                    match e["schema"].as_str() {
                        Some("*") => {
                            let mut group: Option<String> = None;
                            for r in console.schema.iter().filter(|r| !own.contains(&r.key) && schema::applies(r, &value)) {
                                if r.group.is_some() && r.group != group {
                                    let g = r.group.clone().unwrap_or_default();
                                    out.push(json!({ "id": format!("group:{g}"), "heading": g }));
                                }
                                group = r.group.clone();
                                out.push(json!({ "id": r.key, "schema": r.key }));
                            }
                        }
                        Some(key) if console.row(key).is_none_or(|r| r.choices.as_ref().is_none_or(Vec::is_empty)) => {}
                        _ if e.get("edges").is_some() => out.extend(self.edge_entries(&console.console, e)),
                        _ => out.push(e.clone()),
                    }
                }
                out
            }
            Page::Engine(_) => {
                let choices = console.row(consoles::ENGINE_KEY).and_then(|r| r.choices.clone()).unwrap_or_default();
                choices.iter().map(|c| json!({ "id": format!("engine:{c}"), "choice": c })).collect()
            }
            Page::Firmware(_) => {
                let mut out = Vec::new();
                for e in self.description["consoles"]["firmware"].as_array().into_iter().flatten() {
                    if e["needs"] == true {
                        out.extend(console.needs().iter().enumerate().map(|(at, n)| json!({ "id": format!("fw:{}", n.name), "need": at })));
                    } else if e["schema"].as_str().is_none_or(|k| console.row(k).is_some()) {
                        out.push(e.clone());
                    }
                }
                out
            }
            Page::Cards(_) => cards::rows(&console.media, &console.schema, &value, false).iter().enumerate().map(|(at, r)| json!({ "id": r.id, "card": at })).collect(),
            Page::Drawer(_, medium) => {
                let m = console.media.iter().find(|m| &m.medium == medium);
                m.map(cards::drawer_rows).unwrap_or_default().iter().enumerate().map(|(at, r)| json!({ "id": r.id, "drawer": at })).collect()
            }
            Page::Saves(..) | Page::Save(..) | Page::Delete(..) => self.saves_entries(),
            _ => Vec::new(),
        }
    }


    /// A row of the Consoles section or a console's page that the description alone does not resolve.
    pub(super) fn console_row(&self, entry: &Value) -> Option<Row> {
        if self.on_saves() {
            return self.saves_row(entry);
        }
        let id = text_of(&entry["id"]);
        let row = |label: String, value: String, kind: RowKind, held: bool| Some(Row { id: id.clone(), label, value, kind, held, marked: false, code: false });
        if let Some(name) = entry["console"].as_str() {
            let c = self.read.consoles.console(name)?;
            return row(c.name.clone(), if c.runs() { String::new() } else { self.console_word("unsupported") }, RowKind::Opens, !c.runs());
        }
        if let Some(group) = entry["heading"].as_str() {
            return row(group.to_owned(), String::new(), RowKind::Action, true);
        }
        if let Some(edge) = entry["edge"].as_str().and_then(Edge::by_key) {
            return row(edge.label.to_owned(), display::edge_words(self.edge_percent(edge)), RowKind::Steps, false);
        }
        let console = self.console()?;
        if let Some(key) = entry["schema"].as_str() {
            let r = console.row(key)?;
            let label = entry["label"].as_str().map_or_else(|| r.label.clone(), str::to_owned);
            return row(label, self.schema_value(console, entry), RowKind::Steps, r.locked);
        }
        if let Some(choice) = entry["choice"].as_str() {
            let chosen = console.engine() == choice;
            let value = if chosen { self.console_word("chosen") } else { self.console_word("installed") };
            return Some(Row { marked: chosen, ..row(self.read.consoles.engine_name(choice), value, RowKind::Choice, false)? });
        }
        if let Some(at) = entry["need"].as_u64() {
            let need = console.needs().into_iter().nth(at as usize)?;
            return row(need.name.clone(), firmware::status(&need, console.starts_empty), RowKind::Action, false);
        }
        if entry.get("card").is_some() {
            let r = self.card_row(entry)?;
            let kind = if r.steps || r.held { RowKind::Steps } else if r.opens { RowKind::Opens } else if r.asks { RowKind::Asks } else { RowKind::Action };
            return row(r.label, r.value, kind, r.held);
        }
        if let Some(at) = entry["drawer"].as_u64() {
            let medium = match self.page() {
                Some(Page::Drawer(_, m)) => m.clone(),
                _ => return None,
            };
            let r = console.media.iter().find(|m| m.medium == medium).map(cards::drawer_rows)?.into_iter().nth(at as usize)?;
            return row(r.label, r.value, RowKind::Action, false);
        }
        match entry["page"].as_str() {
            Some("firmware") => row(text_of(&entry["label"]), firmware::value(&console.needs(), console.starts_empty), RowKind::Opens, false),
            Some("cards") => row(text_of(&entry["label"]), String::new(), RowKind::Opens, console.media.is_empty()),
            _ if entry["filters"] == "suiting" => {
                let (shown, index) = self.screen_choice(console, entry);
                let kind = if index.is_some() { RowKind::Steps } else { RowKind::Opens };
                row(text_of(&entry["label"]), shown, kind, false)
            }
            _ => None,
        }
    }

    /// A schema row's value as its row says it: the description's word for it, an engine by its name, else the schema's.
    pub(super) fn schema_value(&self, console: &Console, entry: &Value) -> String {
        let key = entry["schema"].as_str().unwrap_or_default();
        let value = console.value(key);
        if let Some(word) = entry["words"][&value].as_str() {
            return word.to_owned();
        }
        if key == consoles::ENGINE_KEY {
            return self.read.consoles.engine_name(&console.engine());
        }
        console.row(key).map(|r| schema::shown(r, &value)).unwrap_or(value)
    }

    /// The filters a console's screen may be drawn with (those of every console, and those naming it) and the one chosen, by name: the console's `ScreenFilter`, else the plain picture's.
    pub(crate) fn screen_filters(&self, console: &str) -> Vec<String> {
        let filters = self.read.catalogue["filters"].as_array().cloned().unwrap_or_default();
        filters
            .iter()
            .filter(|f| f["consoles"].as_array().is_none_or(|list| list.iter().any(|c| c == console)))
            .map(|f| text_of(&f["name"]))
            .collect()
    }

    pub(super) fn screen_choice(&self, console: &Console, entry: &Value) -> (String, Option<usize>) {
        let names = self.screen_filters(&console.console);
        let off = self.filter_name(&entry["off"]);
        let chosen = at(&self.read.graphics, &format!("Consoles.{}.ScreenFilter", console.console)).map(text_of).filter(|t| !t.is_empty()).unwrap_or(off);
        let index = names.iter().position(|n| *n == chosen);
        (Self::shader_name(&chosen), index)
    }


    /// A key's stored text, by its `Model Key`, as the description's `applies` names it.
    pub(super) fn applied(&self, name: &str) -> Option<String> {
        applied_in(&self.description, &self.read.app, &self.read.graphics, name)
    }

    /// The text size chosen, by the word the setting stores; the kit gives its scale (`text_scale_of`).
    pub fn text_size(&self) -> String {
        self.applied("text_size").unwrap_or_default()
    }

    pub(super) fn applies_as(&self, name: &str) -> bool {
        applies_as_in(&self.description, &self.read.app, &self.read.graphics, name)
    }

    /// A key's stored text by its name in `applies`, its row's initial value where none is stored.
    pub(super) fn applied_or_initial(&self, name: &str) -> Option<String> {
        let reference = self.description["applies"][name].as_str()?;
        let keyed = self.keyed(&json!({ "row": reference }))?;
        self.stored(&keyed).into_iter().next()
    }

    /// How loud the navigation sounds play, a share of full, from Sound volume's percent.
    pub fn navigation_volume(&self) -> f64 {
        self.applied_or_initial("navigation_volume").and_then(|t| t.parse::<f64>().ok()).map_or(1.0, |p| (p / 100.0).clamp(0.0, 1.0))
    }

    /// Play time counted up to, in hours: 0 counts none, 24 or more no limit (games.db's `played`); none until read.
    pub fn play_hours(&self) -> Option<i32> {
        self.applied_or_initial("play_hours").and_then(|t| t.parse::<f64>().ok()).map(|h| h as i32)
    }

    /// What a running game and its window take from these settings.
    pub fn play(&self) -> crate::play::PlaySettings {
        crate::play::PlaySettings::of(&self.description, &self.read.app, &self.read.graphics)
    }

    /// Whether the light variant is chosen; Dawn, Dusk, and legacy Light are Light, System reads as dark until the desktop's choice has a reader.
    pub fn light(&self) -> bool {
        matches!(self.applied("light").as_deref(), Some("dawn") | Some("dusk") | Some("light"))
    }

    /// The Eclipse landscape tone for the current Appearance choice (`"dawn"`, `"dusk"`, or `"night"`).
    pub fn appearance_tone(&self) -> &'static str {
        match self.applied("light").as_deref() {
            Some("dawn") | Some("light") => "dawn",
            Some("dusk") => "dusk",
            _ => "night",
        }
    }

    /// Whether reduced motion is chosen; System reads as full motion, as the program's start does.
    pub fn reduced_motion(&self) -> bool {
        self.applies_as("reduced_motion")
    }

    /// Whether A and B, and X and Y, trade places in the menus (Swap A and B in menus).
    pub fn swap_buttons(&self) -> bool {
        self.applies_as("swap_buttons")
    }

    /// The help bar's pad family chosen by Controller type; none for Automatic, which follows the pad last pressed.
    pub fn controller_family(&self) -> Option<PadFamily> {
        PadFamily::named(&self.applied("controller_type")?)
    }

    /// Whether a pad's coming and going raises a notice (Controller notices).
    pub fn controller_notices(&self) -> bool {
        self.applies_as("controller_notices")
    }

    /// Whether the controllers' motors run where a game drives them (Rumble).
    pub fn rumble(&self) -> bool {
        self.applies_as("rumble")
    }

    /// The settings the pads act on: Only the first controller, Left stick as the D-pad, Stick deadzone, Mirror player 1 to player 2, the Players page's Keyboard; none until the settings are read. A stored deadzone or player that is not a number is left unset, in words.
    pub fn pad_settings(&self) -> Option<(PadSettings, Option<String>)> {
        let stored = self.applied("stick_deadzone").filter(|v| !v.is_empty())?;
        let deadzone = stored.parse::<f64>().ok();
        let player = self.applied("keyboard_player").unwrap_or_default();
        let keyboard_player = player.parse::<u32>().ok().filter(|p| (1..=emusen_qt_endymion::game::PLAYERS as u32).contains(p));
        let settings = PadSettings {
            first_controller_only: self.applies_as("first_controller_only"),
            stick_as_dpad: self.applies_as("stick_as_dpad"),
            stick_deadzone: deadzone,
            mirror: self.applies_as("mirror"),
            keyboard_player,
        };
        // An empty player is none stored, which leaves the router's as it is unsaid, as Galaxia's model always holds one.
        let unread = [deadzone.is_none().then(|| unread_deadzone(&stored)), (keyboard_player.is_none() && !player.is_empty()).then(|| unread_keyboard_player(&player))];
        let words: Vec<String> = unread.into_iter().flatten().collect();
        Some((settings, (!words.is_empty()).then(|| words.join("; "))))
    }

    /// Whether Guide's chords are read, by the stored Guide chords and whether Steam's Game Mode holds the session.
    pub fn guide_chords(&self, game_mode: bool) -> bool {
        guide_chords_on(self.applied("guide_chords").as_deref(), game_mode)
    }

    /// The games a console's systems hold, as the library counted them.
    pub(crate) fn games_of(&self, console: &Console) -> usize {
        console.systems.iter().map(|s| self.facts["systems"][s].as_u64().unwrap_or(0) as usize).sum()
    }

    /// A console in the list: its games, its engine, its firmware, its CRT and its first choice, and what they are (Mistress's `ConsolePane`).
    pub(super) fn list_pane(&self, c: &Console) -> firmware::Words {
        let name = c.name.as_str();
        if !c.runs() {
            return firmware::Words { lines: vec![said(&self.console_word("no_engine"), &[("console", name)])], ..Default::default() };
        }
        let games = words::counted(self.games_of(c), &self.word("game"), &self.word("games"));
        let engine = self.read.consoles.engine_name(&c.engine());
        let mut lines = vec![said(&self.console_word("facts"), &[("console", name), ("games", &games), ("engine", &engine)]), firmware::line(&c.needs(), c.starts_empty)];
        let mut facts = Vec::new();
        let own = self.own_keys(c);
        if let Some(r) = c.schema.iter().find(|r| r.kind == "choice" && !own.contains(&r.key) && schema::applies(r, &|k| c.value(k))) {
            facts.push(format!("{} {}", r.label, schema::shown(r, &c.value(&r.key))));
        }
        if !facts.is_empty() {
            lines.push(facts.join(" · "));
        }
        let tones = vec![Tone::Text, firmware::line_tone(&c.needs(), c.starts_empty)];
        firmware::Words { lines, muted: vec![said(&self.console_word("shares"), &[("console", name)])], tones }
    }

    /// The pane of a row the description alone does not word: the list's consoles, a console's schema and engines, its firmware and its cards.
    pub(super) fn console_pane(&self, entry: &Value) -> Option<firmware::Words> {
        if self.on_saves() {
            return self.saves_pane(entry);
        }
        let one = |line: String| Some(firmware::Words { lines: vec![line], ..Default::default() });
        if let Some(name) = entry["console"].as_str() {
            return Some(self.list_pane(self.read.consoles.console(name)?));
        }
        let console = self.console()?;
        let name = console.name.as_str();
        if let Some(group) = entry["heading"].as_str() {
            return one(said(&self.console_word("heading"), &[("console", name), ("group", &group.to_lowercase())]));
        }
        if let Some(key) = entry["schema"].as_str() {
            let row = console.row(key)?;
            if key == consoles::ENGINE_KEY {
                let engine = self.read.consoles.engine_name(&console.engine());
                let chosen = console.engine();
                let others: Vec<String> = row.choices.iter().flatten().filter(|c| **c != chosen).map(|c| self.read.consoles.engine_name(c)).collect();
                let muted = if others.is_empty() { Vec::new() } else { vec![said(&self.console_word("engine_others"), &[("others", &others.join(", "))])] };
                return Some(firmware::Words { lines: vec![said(&self.console_word("engine"), &[("console", name), ("engine", &engine)])], muted, ..Default::default() });
            }
            let value = self.schema_value(console, entry);
            let pane = &entry["pane"];
            let hint = entry["hint"].as_str().map(str::to_owned).unwrap_or_else(|| {
                let note = row.note.clone().filter(|n| !n.is_empty()).map(|n| format!(" {n}")).unwrap_or_default();
                format!("{}{note}", row.hint.clone().unwrap_or_default())
            });
            let sentence = pane["by_value"][&value].as_str().map_or(hint, str::to_owned);
            return Some(firmware::Words { lines: vec![self.fill(&sentence, &value)], muted: strings(&pane["muted"]), ..Default::default() });
        }
        if let Some(choice) = entry["choice"].as_str() {
            let word = if console.engine() == choice { "runs" } else { "would_run" };
            let engine = self.read.consoles.engine_name(choice);
            return Some(firmware::Words { lines: vec![said(&self.console_word(word), &[("choice", &engine), ("console", name)])], muted: vec![self.console_word("choose")], ..Default::default() });
        }
        if let Some(at) = entry["need"].as_u64() {
            let need = console.needs().into_iter().nth(at as usize)?;
            let engine = self.read.consoles.engine_name(&console.engine());
            let replaced = console.value("FirmwarePreference") == "replacement";
            return Some(firmware::need_pane(&need, console.starts_empty, name, &engine, replaced, &self.read.consoles.overview));
        }
        if entry.get("card").is_some() {
            let row = self.card_row(entry)?;
            return Some(cards::pane(&console.media, &row, &console.schema, &|k| console.value(k), name, false));
        }
        if entry.get("drawer").is_some() {
            return one(cards::DRAWER_CARD.to_owned());
        }
        match entry["page"].as_str() {
            Some("firmware") => Some(firmware::pane(&console.needs(), console.starts_empty, name)),
            Some("cards") => match console.media.first() {
                Some(m) => Some(cards::mode_pane(m, &console.schema, &|k| console.value(k), name)),
                None => one(said(&self.console_word("cartridge"), &[("console", name)])),
            },
            _ if entry["filters"] == "suiting" => one(self.fill(&text_of(&entry["hint"]), "")),
            _ => None,
        }
    }

    /// A console's key changed in the rows read, then stored through the runtime.
    pub(crate) fn set(&mut self, console: &str, key: &str, value: Option<String>) -> Outcome {
        if let Some(c) = self.read.consoles.console_mut(console) {
            match &value {
                Some(v) => c.values.insert(key.to_owned(), v.clone()),
                None => c.values.remove(key),
            };
        }
        Outcome::Set { console: console.to_owned(), key: key.to_owned(), value }
    }

    /// Left or Right on a console's row: a schema row, a card's mode or slot, a screen's filter.
    pub(super) fn console_step(&mut self, entry: &Value, by: i32) -> Option<Outcome> {
        if self.on_saves() {
            return self.saves_step(entry, by);
        }
        if let Some(edge) = entry["edge"].as_str().and_then(Edge::by_key) {
            let next = display::edge_stepped(display::most(&self.read.catalogue), self.edge_percent(edge), by);
            let console = self.page().and_then(Page::console)?.to_owned();
            set_at(&mut self.read.graphics, &format!("Consoles.{console}.{}", edge.key), json!(next.to_string()));
            return Some(Outcome::Saved(Model::Graphics, self.read.graphics.clone()));
        }
        let console = self.console()?.clone();
        let value = |k: &str| console.value(k);
        if let Some(key) = entry["schema"].as_str() {
            let row = console.row(key)?;
            if row.locked {
                return Some(Outcome::Nothing);
            }
            return Some(match schema::stepped(row, &value(key), by) {
                Some(next) => self.set(&console.console, key, Some(next)),
                None => Outcome::Nothing,
            });
        }
        if entry.get("card").is_some() {
            let row = self.card_row(entry)?;
            return Some(match cards::step(&row, &console.schema, &value, by) {
                Some((key, next)) => self.set(&console.console, &key, Some(next)),
                None => Outcome::Nothing,
            });
        }
        if entry["page"] == "cards" {
            let mode = console.media.first().and_then(|m| cards::keys(m, &console.schema).mode);
            let Some(row) = mode.filter(|r| !r.locked) else { return Some(Outcome::Nothing) };
            return Some(match schema::stepped(row, &value(&row.key), by) {
                Some(next) => self.set(&console.console, &row.key, Some(next)),
                None => Outcome::Nothing,
            });
        }
        if entry["filters"] == "suiting" {
            let names = self.screen_filters(&console.console);
            if names.is_empty() {
                return Some(Outcome::Nothing);
            }
            let (_, chosen) = self.screen_choice(&console, entry);
            let Some(i) = chosen else { return Some(Outcome::Nothing) };
            let next = wrapped(i, by, names.len());
            set_at(&mut self.read.graphics, &format!("Consoles.{}.ScreenFilter", console.console), json!(names[next]));
            return Some(Outcome::Saved(Model::Graphics, self.read.graphics.clone()));
        }
        if entry.get("console").is_some() || entry.get("heading").is_some() || entry.get("need").is_some() || entry.get("drawer").is_some() {
            return Some(Outcome::Nothing);
        }
        None
    }

    /// A on a console's row: a console's page, the engines' page, a choice taken, a page of firmware or cards, a card made, the console reset, the folders read again.
    pub(super) fn console_choose(&mut self, entry: &Value, index: usize) -> Option<Outcome> {
        if self.on_saves() {
            return self.saves_choose(entry, index);
        }
        if let Some(name) = entry["console"].as_str() {
            let c = self.read.consoles.console(name)?;
            return Some(if c.runs() { self.open(Page::Console(c.console.clone()), c.name.clone(), index) } else { Outcome::Nothing });
        }
        if entry.get("edge").is_some() {
            return self.console_step(entry, 1);
        }
        let console = self.console()?.clone();
        if let Some(key) = entry["schema"].as_str() {
            if entry["page"] == "engine" {
                let label = console.row(key).map(|r| r.label.clone()).unwrap_or_default();
                return Some(self.open(Page::Engine(console.console.clone()), label, index));
            }
            return self.console_step(entry, 1);
        }
        if let Some(choice) = entry["choice"].as_str() {
            let outcome = self.set(&console.console, consoles::ENGINE_KEY, Some(choice.to_owned()));
            self.pages.pop();
            return Some(outcome);
        }
        if let Some(card) = self.card_row(entry) {
            return Some(match card.part {
                cards::Part::Drawer => {
                    let title = console.media.iter().find(|m| m.medium == card.medium).map(|m| format!("{}s", m.title)).unwrap_or_default();
                    self.open(Page::Drawer(console.console.clone(), card.medium.clone()), title, index)
                }
                cards::Part::Saves => {
                    let title = console.media.iter().find(|m| m.medium == card.medium).map(|m| m.title.clone()).unwrap_or_default();
                    self.chosen_card = None;
                    self.target_card = None;
                    self.said.clear();
                    self.open(Page::Saves(console.console.clone(), card.medium.clone()), title, index)
                }
                cards::Part::New => console.media.iter().find(|m| m.medium == card.medium).and_then(|m| m.new_card_path()).map_or(Outcome::Nothing, Outcome::NewCard),
                _ => self.console_step(entry, 1).unwrap_or(Outcome::Nothing),
            });
        }
        let label = text_of(&entry["label"]);
        match entry["page"].as_str() {
            Some("firmware") => return Some(self.open(Page::Firmware(console.console.clone()), label, index)),
            Some("shaders") => return Some(self.open(Page::Shaders(console.console.clone()), label, index)),
            Some("cards") if !console.media.is_empty() => return Some(self.open(Page::Cards(console.console.clone()), label, index)),
            Some("cards") => return Some(Outcome::Nothing),
            _ => {}
        }
        if entry["reset"] == true {
            let mut all: Vec<Outcome> = console.schema.iter().map(|r| self.set(&console.console, &r.key, None)).collect();
            if let Some(map) = self.read.graphics.get_mut("Consoles").and_then(Value::as_object_mut) {
                map.remove(&console.console);
            }
            if let Some(map) = self.read.graphics.get_mut("ShaderParameters").and_then(Value::as_object_mut) {
                map.remove(&console.console);
            }
            all.push(Outcome::Saved(Model::Graphics, self.read.graphics.clone()));
            return Some(Outcome::All(all));
        }
        if entry["reread"] == true {
            return Some(Outcome::Reread);
        }
        if let Some(clear) = entry["clear"].as_str() {
            if self.declined(entry) {
                return Some(Outcome::Nothing);
            }
            let (model, key) = clear.split_once(' ').unwrap_or((clear, ""));
            let graphics = model.starts_with("GraphicsConfig");
            let document = if graphics { &mut self.read.graphics } else { &mut self.read.app };
            set_at(document, key, Value::Null);
            return Some(Outcome::Saved(if graphics { Model::Graphics } else { Model::App }, document.clone()));
        }
        if entry.get("while").is_some() && self.declined(entry) {
            return Some(Outcome::Nothing);
        }
        if entry.get("need").is_some() || entry.get("heading").is_some() || entry.get("drawer").is_some() {
            return Some(Outcome::Nothing);
        }
        None
    }

}

/// The Guide chords as Mistress's `GuideChordsOn` reads the stored word: "On", "Off", or Auto (the default), off under Steam's Game Mode, where Steam holds Guide's chords.
pub fn guide_chords_on(stored: Option<&str>, game_mode: bool) -> bool {
    match stored {
        Some("On") => true,
        Some("Off") => false,
        _ => !game_mode,
    }
}

/// The words for a stored stick deadzone that is not a number, said as the program's other failures are.
pub fn unread_deadzone(stored: &str) -> String {
    format!("The stick deadzone could not be read, so it was left as it was: \"{stored}\" is not a number")
}

/// The words for a stored keyboard player that is not a player's number.
pub fn unread_keyboard_player(stored: &str) -> String {
    format!("The keyboard's player could not be read, so it was left as it was: \"{stored}\" is not a player")
}

/// A console's words with its names filled: `{console}` and the names given.
pub(super) fn said(line: &str, names: &[(&str, &str)]) -> String {
    names.iter().fold(line.to_owned(), |l, (name, value)| l.replace(&format!("{{{name}}}"), value))
}
