//! The card manager on the settings frame (EmuSen_Qt.md §7.7.E): a medium's cards, the saves on the one chosen, and a
//! save copied or moved to another card, or deleted after a question, over the runtime's `cards_op`, in the words of
//! Mistress's Memory Cards window. Reached from Settings ▸ Consoles ▸ <console> ▸ Memory cards ▸ Saves on the cards.

use crate::cards::{Card, Medium, Save};
use crate::settings::{Outcome, Page, Row, SettingsView};
use emusen_crystal_client::consts::{CARDS_COPY, CARDS_DELETE, CARDS_IMPORT, CARDS_MOVE};
use emusen_kit_core::settings::RowKind;
use serde_json::{json, Value};

const SAVE_HINT: &str = "Choose a save to copy, move or delete it.";
const IMPORT: &str = "Import Every Game's Saves";
const IMPORT_HINT: &str = "Every save on every game's own card copied onto the chosen card, all or none; each game's own card stays as it is.";
const TARGET: &str = "Copy or move to";
const COPY: &str = "Copy Save";
const MOVE: &str = "Move Save";
const DELETE: &str = "Delete Save…";

impl SettingsView {
    pub(crate) fn saves_medium(&self) -> Option<&Medium> {
        let medium = match self.page()? {
            Page::Saves(_, m) | Page::Save(_, m, _) | Page::Delete(_, m, _) => m,
            _ => return None,
        };
        self.console()?.media.iter().find(|x| &x.medium == medium)
    }

    /// The card the page shows: the one chosen, else the one the first slot holds, else the first.
    pub(crate) fn chosen(&self) -> Option<&Card> {
        let m = self.saves_medium()?;
        self.chosen_card.as_ref().and_then(|p| m.cards.iter().find(|c| &c.path == p)).or_else(|| m.first_card())
    }

    /// The card a save goes to: the one chosen, else the first other card.
    fn target(&self) -> Option<&Card> {
        let (m, chosen) = (self.saves_medium()?, self.chosen()?.path.clone());
        let others: Vec<&Card> = m.cards.iter().filter(|c| c.path != chosen).collect();
        self.target_card.as_ref().and_then(|p| others.iter().find(|c| &c.path == p).copied()).or(others.first().copied())
    }

    pub(crate) fn save(&self, id: &str) -> Option<&Save> {
        let (m, card) = (self.saves_medium()?, self.chosen()?);
        m.opened(&card.path)?.saves.iter().find(|s| s.id == id)
    }

    pub(crate) fn page_save(&self) -> Option<String> {
        match self.page()? {
            Page::Save(_, _, id) | Page::Delete(_, _, id) => Some(id.clone()),
            _ => None,
        }
    }

    /// The rows of the card manager's pages.
    pub(crate) fn saves_entries(&self) -> Vec<Value> {
        let (Some(m), Some(page)) = (self.saves_medium(), self.page()) else { return Vec::new() };
        match page {
            Page::Saves(..) => {
                let mut rows = vec![json!({ "id": "savescard", "savescard": true })];
                let saves = self.chosen().and_then(|c| m.opened(&c.path)).map(|o| o.saves.clone()).unwrap_or_default();
                rows.extend(saves.iter().map(|s| json!({ "id": format!("save:{}", s.id), "save": s.id })));
                rows.push(json!({ "id": "import", "import": true }));
                rows
            }
            Page::Save(..) => ["target", "copy", "move", "delete"].iter().map(|id| json!({ "id": id, "saveop": id })).collect(),
            Page::Delete(..) => vec![json!({ "id": "no", "answer": false }), json!({ "id": "yes", "answer": true })],
            _ => Vec::new(),
        }
    }

    /// Whether a row of the pages is held: an action the card, its holder or the medium does not allow.
    fn saves_held(&self, entry: &Value) -> bool {
        let (Some(m), Some(card)) = (self.saves_medium(), self.chosen()) else { return true };
        let held = card.held_by.is_some();
        match entry["saveop"].as_str().or(entry["import"].as_bool().map(|_| "import")) {
            Some("copy") => !m.readable() || self.target().is_none(),
            Some("move") => !m.readable() || self.target().is_none() || held,
            Some("delete") => !m.readable() || held,
            Some("import") => !m.readable() || held || card.games_own,
            _ => false,
        }
    }

    pub(crate) fn saves_row(&self, entry: &Value) -> Option<Row> {
        let m = self.saves_medium()?;
        let id = entry["id"].as_str().unwrap_or_default().to_owned();
        let row = |label: &str, value: String, kind: RowKind| Some(Row { id: id.clone(), label: label.to_owned(), value, kind, held: self.saves_held(entry), marked: false, code: false });
        if entry.get("savescard").is_some() {
            return row("Card", self.chosen().map(|c| c.label.clone()).unwrap_or_default(), RowKind::Steps);
        }
        if let Some(save) = entry["save"].as_str().and_then(|id| self.save(id)) {
            return row(&save.title, m.save_value(save), RowKind::Opens);
        }
        if entry.get("import").is_some() {
            return row(IMPORT, String::new(), RowKind::Action);
        }
        match entry["saveop"].as_str() {
            Some("target") => row(TARGET, self.target().map(|c| c.label.clone()).unwrap_or_default(), RowKind::Steps),
            Some("copy") => row(COPY, String::new(), RowKind::Action),
            Some("move") => row(MOVE, String::new(), RowKind::Action),
            Some("delete") => row(DELETE, String::new(), RowKind::Asks),
            _ => match entry["answer"].as_bool() {
                Some(yes) => row(if yes { "Yes" } else { "No" }, String::new(), RowKind::Action),
                None => None,
            },
        }
    }

    /// A row's pane: the card's words, a save's, what Import does, or the question; the last change's words under each.
    pub(crate) fn saves_pane(&self, entry: &Value) -> Option<crate::firmware::Words> {
        let (m, card) = (self.saves_medium()?, self.chosen()?);
        let mut muted: Vec<String> = Vec::new();
        let sentence = if entry.get("savescard").is_some() {
            m.about(card)
        } else if let Some(save) = entry["save"].as_str().and_then(|id| self.save(id)) {
            muted.extend(save.game.clone());
            SAVE_HINT.to_owned()
        } else if entry.get("import").is_some() {
            IMPORT_HINT.to_owned()
        } else if entry.get("answer").is_some() {
            let title = self.page_save().and_then(|id| self.save(&id)).map(|s| s.title.clone()).unwrap_or_default();
            format!("Delete {title} from {}? It cannot be brought back.", card.label)
        } else {
            let title = self.page_save().and_then(|id| self.save(&id)).map(|s| s.title.clone()).unwrap_or_default();
            format!("{title} on {}.", card.label)
        };
        if !self.said.is_empty() {
            muted.push(self.said.clone());
        }
        Some(crate::firmware::Words { lines: vec![sentence], muted, ..Default::default() })
    }

    /// Left or Right on the card or the target: the next card.
    pub(crate) fn saves_step(&mut self, entry: &Value, by: i32) -> Option<Outcome> {
        let m = self.saves_medium()?.clone();
        let step = |list: Vec<&Card>, now: Option<&Card>| -> Option<String> {
            if list.is_empty() {
                return None;
            }
            let at = now.and_then(|n| list.iter().position(|c| c.path == n.path)).unwrap_or(0) as i32;
            Some(list[(at + by).rem_euclid(list.len() as i32) as usize].path.clone())
        };
        if entry.get("savescard").is_some() {
            let next = step(m.cards.iter().collect(), self.chosen());
            self.chosen_card = next;
            self.target_card = None;
            return Some(Outcome::Shown);
        }
        if entry["saveop"] == "target" {
            let chosen = self.chosen()?.path.clone();
            let next = step(m.cards.iter().filter(|c| c.path != chosen).collect(), self.target());
            self.target_card = next;
            return Some(Outcome::Shown);
        }
        Some(Outcome::Nothing)
    }

    /// A on a row of the pages: a save's page, a copy, a move, the question and its answer, an import.
    pub(crate) fn saves_choose(&mut self, entry: &Value, index: usize) -> Option<Outcome> {
        let page = self.page()?.clone();
        let (console, medium) = match &page {
            Page::Saves(c, m) | Page::Save(c, m, _) | Page::Delete(c, m, _) => (c.clone(), m.clone()),
            _ => return None,
        };
        if entry.get("savescard").is_some() || entry["saveop"] == "target" {
            return self.saves_step(entry, 1);
        }
        if self.saves_held(entry) {
            return Some(Outcome::Nothing);
        }
        let card = self.chosen()?.path.clone();
        if let Some(id) = entry["save"].as_str() {
            let title = self.save(id).map(|s| s.title.clone()).unwrap_or_default();
            return Some(self.open(Page::Save(console, medium, id.to_owned()), title, index));
        }
        if entry.get("import").is_some() {
            let from: Vec<String> = self.saves_medium()?.cards.iter().filter(|c| c.games_own).map(|c| c.path.clone()).collect();
            return Some(Outcome::Cards { op: CARDS_IMPORT, args: json!({ "to": card, "from": from }) });
        }
        let save = self.page_save()?;
        let target = self.target().map(|c| c.path.clone());
        match (entry["saveop"].as_str(), entry["answer"].as_bool()) {
            (Some("copy"), _) => Some(Outcome::Cards { op: CARDS_COPY, args: json!({ "from": card, "save": save, "to": target? }) }),
            (Some("move"), _) => Some(Outcome::Cards { op: CARDS_MOVE, args: json!({ "from": card, "save": save, "to": target? }) }),
            (Some("delete"), _) => Some(self.open(Page::Delete(console, medium, save), "Delete Save".to_owned(), index)),
            (_, Some(false)) => {
                self.pages.pop();
                Some(Outcome::Opened)
            }
            (_, Some(true)) => Some(Outcome::Cards { op: CARDS_DELETE, args: json!({ "card": card, "save": save }) }),
            _ => None,
        }
    }

    /// The card manager's answer to a change: its words shown on the page, and after a save moved or deleted, its pages
    /// closed back to the card's, since the save is no longer there.
    pub fn cards_said(&mut self, op: u32, done: bool, words: String) {
        self.said = words;
        self.saves_confirm_action.clear();
        if done && (op == CARDS_MOVE || op == CARDS_DELETE) {
            while matches!(self.page(), Some(Page::Save(..) | Page::Delete(..))) {
                self.pages.pop();
            }
        }
    }

    /// Maps a console + medium to its Memory Cards filter bucket (`"psx"`, `"ps2"`, `"n64"`, `"mcd"`).
    pub(crate) fn card_system_bucket(console: &crate::consoles::Console, medium: &Medium) -> &'static str {
        let lower = format!("{} {} {}", console.console, console.name, medium.medium).to_ascii_lowercase();
        if lower.contains("ps2") || lower.contains("playstation 2") {
            "ps2"
        } else if lower.contains("psx") || lower.contains("ps1") || lower.contains("playstation") {
            "psx"
        } else if lower.contains("n64") || lower.contains("nintendo 64") {
            "n64"
        } else if lower.contains("mcd") || lower.contains("sega cd") || lower.contains("mega cd") || lower.contains("bram") {
            "mcd"
        } else {
            "other"
        }
    }

    /// Opens the 3-column Memory Cards & Saves workbench.
    pub fn open_saves_workbench(&mut self, console: Option<&str>) -> Outcome {
        self.saves_workbench_open = true;
        self.saves_confirm_action.clear();
        self.said.clear();
        self.saves_system_filter = "all".to_owned();
        if let Some(c_name) = console {
            if let Some(c) = self.read.consoles.console(c_name) {
                self.saves_workbench_console = c.console.clone();
                if let Some(m) = c.media.first() {
                    self.saves_workbench_medium = m.medium.clone();
                    self.chosen_card = m.first_card().map(|card| card.path.clone());
                }
            }
        } else if let Some((console, medium, first_path)) = self
            .all_card_media()
            .into_iter()
            .next()
            .map(|(c, m)| (c.console.clone(), m.medium.clone(), m.first_card().map(|card| card.path.clone())))
        {
            self.saves_workbench_console = console;
            self.saves_workbench_medium = medium;
            self.chosen_card = first_path;
        }
        Outcome::Shown
    }

    /// Whether the 3-column Memory Cards & Saves workbench should be presented in Eclipse.
    pub fn saves_workbench_shown(&self) -> bool {
        self.saves_workbench_open || (self.themed_settings && self.eclipse && matches!(self.page(), Some(Page::Cards(_) | Page::Drawer(..) | Page::Saves(..) | Page::Save(..) | Page::Delete(..))))
    }

    /// Closes the 3-column Memory Cards & Saves workbench.
    pub fn close_saves_workbench(&mut self) -> bool {
        self.saves_confirm_action.clear();
        if self.saves_workbench_open {
            self.saves_workbench_open = false;
            return true;
        }
        let mut popped = false;
        while matches!(self.page(), Some(Page::Cards(_) | Page::Drawer(..) | Page::Saves(..) | Page::Save(..) | Page::Delete(..))) {
            self.pages.pop();
            popped = true;
        }
        popped
    }

    fn all_card_media(&self) -> Vec<(&crate::consoles::Console, &Medium)> {
        let mut out = Vec::new();
        for c in &self.read.consoles.consoles {
            if !c.runs() {
                continue;
            }
            for m in &c.media {
                out.push((c, m));
            }
        }
        out
    }

    fn filtered_cards(&self) -> Vec<(&crate::consoles::Console, &Medium, &Card)> {
        let filter = self.saves_system_filter.as_str();
        let mut out = Vec::new();
        for (c, m) in self.all_card_media() {
            if filter != "all" && Self::card_system_bucket(c, m) != filter {
                continue;
            }
            for card in &m.cards {
                out.push((c, m, card));
            }
        }
        out
    }

    fn active_workbench_entry(&self) -> Option<(&crate::consoles::Console, &Medium, Option<&Card>)> {
        let filtered = self.filtered_cards();
        if let Some(path) = self.chosen_card.as_deref() {
            if let Some(&(c, m, card)) = filtered.iter().find(|(_, _, card)| card.path == path) {
                return Some((c, m, Some(card)));
            }
        }
        if let Some(&(c, m, card)) = filtered.first() {
            return Some((c, m, Some(card)));
        }
        let filter = self.saves_system_filter.as_str();
        self.all_card_media()
            .into_iter()
            .find(|(c, m)| filter == "all" || Self::card_system_bucket(c, m) == filter)
            .map(|(c, m)| (c, m, m.first_card()))
    }

    fn target_workbench_card<'a>(&self, m: &'a Medium, active_path: &str) -> Option<&'a Card> {
        let others: Vec<&Card> = m.cards.iter().filter(|c| c.path != active_path).collect();
        self.target_card
            .as_deref()
            .and_then(|p| others.iter().find(|c| c.path == p).copied())
            .or_else(|| others.first().copied())
    }

    /// Computes full JSON payload for the Eclipse 2.0 3-column Memory Cards & Saves workbench.
    pub fn saves_board(&self) -> Value {
        let filter = if self.saves_system_filter.is_empty() { "all" } else { self.saves_system_filter.as_str() };
        let filters = vec![
            json!({ "key": "all", "label": "All Card Consoles", "active": filter == "all" }),
            json!({ "key": "psx", "label": "PS1 (.card)", "active": filter == "psx" }),
            json!({ "key": "ps2", "label": "PS2 (8 MiB)", "active": filter == "ps2" }),
            json!({ "key": "n64", "label": "N64 (.pak)", "active": filter == "n64" }),
            json!({ "key": "mcd", "label": "Sega CD (BRAM/Cart)", "active": filter == "mcd" }),
        ];
        let active_entry = self.active_workbench_entry();
        let active_path = active_entry.and_then(|(_, _, c)| c.map(|card| card.path.as_str())).unwrap_or("");
        let cards_json: Vec<Value> = self
            .filtered_cards()
            .into_iter()
            .map(|(c, m, card)| {
                let opened = m.opened(&card.path);
                let max_units = m.capacity.unwrap_or(15);
                let free = opened.map(|o| o.free).unwrap_or(max_units);
                let used = max_units.saturating_sub(free);
                let unit_label = m.unit.clone().unwrap_or_else(|| "blocks".to_owned());
                let meta_line = format!("{} · {used}/{max_units} {unit_label}", c.name);
                json!({
                    "path": card.path,
                    "console": c.console,
                    "consoleName": c.name,
                    "medium": m.medium,
                    "name": card.label,
                    "used": used,
                    "max": max_units,
                    "unit": unit_label,
                    "metaLine": meta_line,
                    "heldBy": card.held_by.clone().unwrap_or_default(),
                    "gamesOwn": card.games_own,
                    "selected": card.path == active_path,
                })
            })
            .collect();

        let (port1, port2, active_json, target_json) = if let Some((c, m, maybe_card)) = active_entry {
            let p1 = m.slots.first().map(|s| s.name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Unplugged".to_owned());
            let p2 = m.slots.get(1).map(|s| s.name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Unplugged".to_owned());
            let bucket = Self::card_system_bucket(c, m);
            let is_ps1 = bucket == "psx" || m.medium.eq_ignore_ascii_case("psx.card");
            let max_units = m.capacity.unwrap_or(if is_ps1 { 15 } else { 100 });
            let unit_label = m.unit.clone().unwrap_or_else(|| if is_ps1 { "blocks".to_owned() } else { "units".to_owned() });
            let mode_label = match m.mode.as_str() {
                "shared" => "Shared",
                "named" => "Named",
                _ => "Per game",
            };
            let active_val = if let Some(card) = maybe_card {
                let opened = m.opened(&card.path);
                let free = opened.map(|o| o.free).unwrap_or(max_units);
                let used = max_units.saturating_sub(free);
                let port_label = m
                    .slots
                    .iter()
                    .find(|s| s.path == card.path)
                    .map(|s| s.label.clone())
                    .unwrap_or_else(|| "Drawer Only".to_owned());
                let saves: Vec<Value> = opened
                    .map(|o| {
                        o.saves
                            .iter()
                            .map(|s| {
                                let damaged_suffix = if s.damaged { " · Damaged" } else { "" };
                                let save_meta = format!("{} · {} {unit_label}{damaged_suffix}", s.game.as_deref().unwrap_or(&c.name), s.units);
                                json!({
                                    "id": s.id,
                                    "title": s.title,
                                    "game": s.game.clone().unwrap_or_default(),
                                    "units": s.units,
                                    "unitLabel": unit_label,
                                    "metaLine": save_meta,
                                    "damaged": s.damaged,
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let held_by = card.held_by.clone().unwrap_or_default();
                let held_label = if held_by.is_empty() { String::new() } else { format!("In use by {held_by}") };
                let active_meta = format!("{} · {port_label} · {used}/{max_units} {unit_label} used", c.name);
                let confirm_prompt = if self.saves_confirm_action == "format" {
                    format!("Format {} as blank? All saves on it will be erased.", card.label)
                } else {
                    "Delete this save permanently? It cannot be undone.".to_owned()
                };
                let mut active_obj = match json!({
                    "present": true,
                    "path": card.path,
                    "console": c.console,
                    "consoleName": c.name,
                    "medium": m.medium,
                    "name": card.label,
                    "mode": m.mode,
                    "modeLabel": mode_label,
                    "modeButtonLabel": format!("Mode: {mode_label} ◀▶"),
                    "port": port_label,
                    "portButtonLabel": format!("{port_label} ◀▶"),
                    "used": used,
                    "max": max_units,
                    "free": free,
                    "unit": unit_label,
                    "heldBy": held_by,
                    "heldLabel": held_label,
                    "metaLine": active_meta,
                }) {
                    Value::Object(m) => m,
                    _ => unreachable!(),
                };
                if let Value::Object(rest) = json!({
                    "isPs1": is_ps1,
                    "readable": m.readable(),
                    "blockMapPlanned": is_ps1 && (!m.readable() || opened.is_none()),
                    "ps1MapHeading": format!("15-BLOCK OCCUPANCY MAP ({used}/{max_units} USED)"),
                    "ps1UsedLine": format!("{used} used"),
                    "ps1FreeLine": format!("{free} free"),
                    "confirmPrompt": confirm_prompt,
                    "emptyTargetHint": format!("Create a second formatted {} card to enable side-by-side save transfers.", c.name),
                    "saves": saves,
                }) {
                    active_obj.extend(rest);
                }
                Value::Object(active_obj)
            } else {
                json!({
                    "present": false,
                    "console": c.console,
                    "consoleName": c.name,
                    "medium": m.medium,
                    "name": format!("No {} cards yet", c.name),
                    "mode": m.mode,
                    "modeLabel": mode_label,
                    "modeButtonLabel": format!("Mode: {mode_label} ◀▶"),
                    "port": "Unplugged",
                    "portButtonLabel": "Unplugged ◀▶",
                    "used": 0,
                    "max": max_units,
                    "free": max_units,
                    "unit": unit_label,
                    "heldBy": "",
                    "heldLabel": "",
                    "metaLine": format!("{} · Unplugged", c.name),
                    "isPs1": is_ps1,
                    "readable": m.readable(),
                    "blockMapPlanned": is_ps1,
                    "ps1MapHeading": format!("15-BLOCK OCCUPANCY MAP (0/{max_units} USED)"),
                    "ps1UsedLine": "0 used",
                    "ps1FreeLine": format!("{max_units} free"),
                    "confirmPrompt": "",
                    "emptyTargetHint": format!("Create a second formatted {} card to enable side-by-side save transfers.", c.name),
                    "saves": [],
                })
            };
            let target_val = maybe_card.and_then(|card| self.target_workbench_card(m, &card.path)).map(|tc| {
                let opened = m.opened(&tc.path);
                let free = opened.map(|o| o.free).unwrap_or(max_units);
                let saves_count = opened.map(|o| o.saves.len()).unwrap_or(0);
                let tport = m.slots.iter().find(|s| s.path == tc.path).map(|s| s.label.clone()).unwrap_or_else(|| "Drawer".to_owned());
                json!({
                    "present": true,
                    "path": tc.path,
                    "name": tc.label,
                    "free": free,
                    "max": max_units,
                    "unit": unit_label,
                    "freeLine": format!("Free Capacity: {free} / {max_units} {unit_label}"),
                    "savesLine": format!("{saves_count} saves stored ({tport})"),
                    "savesCount": saves_count,
                    "port": tport,
                })
            }).unwrap_or_else(|| json!({ "present": false }));
            (p1, p2, active_val, target_val)
        } else {
            ("Unplugged".to_owned(), "Unplugged".to_owned(), json!({ "present": false, "name": "No Virtual Memory Cards", "saves": [], "isPs1": false, "used": 0, "max": 15, "free": 15, "unit": "blocks", "modeLabel": "Shared", "modeButtonLabel": "Mode: Shared ◀▶", "port": "Unplugged", "portButtonLabel": "Unplugged ◀▶", "metaLine": "Unplugged", "emptyTargetHint": "Create a second formatted memory card to enable side-by-side save transfers." }), json!({ "present": false }))
        };

        let ui = json!({
            "crumbSettings": "Settings & Tools",
            "crumbSlash": "/",
            "crumbTools": "Tools",
            "crumbTitle": "Memory Cards & Saves",
            "plannedBadge": "Saturn/Dreamcast Card Editing [Planned]",
            "importPerGame": "Import Per-Game Saves",
            "newCard": "+ New Formatted Card",
            "activePortsHeading": "ACTIVE PORT ASSIGNMENTS",
            "port1Label": "Port 1 / Slot A",
            "port2Label": "Port 2 / Slot B",
            "drawerHeading": format!("VIRTUAL CARD DRAWER ({})", cards_json.len()),
            "visualGridPlanned": "Visual Grid [Planned]",
            "blankCardMsg": "Blank formatted card — ready for saves.",
            "copyLabel": "Copy ›",
            "moveLabel": "Move ›",
            "delLabel": "Del",
            "cancelLabel": "Cancel",
            "confirmLabel": "Confirm",
            "transferHeading": "TARGET CARD TRANSFER BAY",
            "cycleTargetLabel": "Cycle Target ◀▶",
            "readyTarget": "Ready Target",
            "cardMgmtHeading": "CARD MANAGEMENT",
            "portAssignLabel": "Port Assignment",
            "duplicateLabel": "Duplicate Card Backup",
            "formatLabel": "Format Blank Card…",
        });

        json!({
            "sysFilter": filter,
            "filters": filters,
            "port1": port1,
            "port2": port2,
            "cardCount": cards_json.len(),
            "cards": cards_json,
            "active": active_json,
            "target": target_json,
            "confirmAction": self.saves_confirm_action,
            "notice": self.said,
            "ui": ui,
        })
    }

    /// Sets the system filter (`"all"`, `"psx"`, `"ps2"`, `"n64"`, `"mcd"`).
    pub fn saves_set_filter(&mut self, filter: &str) -> bool {
        let next = match filter {
            "psx" | "ps2" | "n64" | "mcd" => filter,
            _ => "all",
        };
        if self.saves_system_filter == next {
            return false;
        }
        self.saves_system_filter = next.to_owned();
        self.saves_confirm_action.clear();
        self.chosen_card = None;
        self.target_card = None;
        true
    }

    /// Selects a virtual card by path in the workbench.
    pub fn saves_select_card(&mut self, path: &str) -> bool {
        if self.chosen_card.as_deref() == Some(path) {
            return false;
        }
        self.chosen_card = Some(path.to_owned());
        self.target_card = None;
        self.saves_confirm_action.clear();
        true
    }

    /// Cycles the target card in the transfer bay.
    pub fn saves_cycle_target(&mut self) -> bool {
        let Some((_, m, Some(card))) = self.active_workbench_entry() else { return false };
        let others: Vec<String> = m.cards.iter().filter(|c| c.path != card.path).map(|c| c.path.clone()).collect();
        if others.len() < 2 {
            return false;
        }
        let at = self.target_card.as_deref().and_then(|p| others.iter().position(|x| x == p)).unwrap_or(0);
        self.target_card = Some(others[(at + 1) % others.len()].clone());
        true
    }

    /// Cycles memory card mode (`Shared` -> `Named` -> `Per game`) for the active console/medium.
    pub fn saves_cycle_mode(&mut self) -> Outcome {
        let Some((c, m, _)) = self.active_workbench_entry() else { return Outcome::Nothing };
        let (console, mode_key) = (c.console.clone(), m.mode_key.clone());
        let Some(row) = c.row(&mode_key) else { return Outcome::Nothing };
        let Some(choices) = row.choices.as_ref().filter(|ch| !ch.is_empty()) else { return Outcome::Nothing };
        let cur = c.value(&mode_key);
        let at = choices.iter().position(|v| v == &cur).unwrap_or(0);
        let next = choices[(at + 1) % choices.len()].clone();
        self.said = format!("Memory card mode set to {next}");
        self.set(&console, &mode_key, Some(next))
    }

    /// Cycles the active card's port assignment (Slot 1 / Slot 2) via the console schema.
    pub fn saves_cycle_port(&mut self) -> Outcome {
        let Some((c, m, Some(card))) = self.active_workbench_entry() else { return Outcome::Nothing };
        let (console, card_name, card_path) = (c.console.clone(), card.name.clone(), card.path.clone());
        let slot_keys = crate::cards::keys(m, &c.schema).slots;
        if slot_keys.is_empty() {
            return Outcome::Nothing;
        }
        let cur_idx = m.slots.iter().position(|s| s.path == card_path);
        let next_idx = cur_idx.map_or(0, |i| (i + 1) % slot_keys.len());
        let key = slot_keys[next_idx].key.clone();
        self.said = format!("Assigned {} to {}", card.label, m.slots.get(next_idx).map(|s| s.label.as_str()).unwrap_or("Port 1"));
        self.set(&console, &key, Some(card_name))
    }

    /// Creates a new blank formatted virtual memory card for the active medium.
    pub fn saves_new_card(&mut self) -> Outcome {
        let Some((_, m, _)) = self.active_workbench_entry() else { return Outcome::Nothing };
        let Some(path) = m.new_card_path() else { return Outcome::Nothing };
        self.said = format!("Created new formatted card {}", m.next_name);
        Outcome::NewCard(path)
    }

    /// Duplicates the active card as a timestamped backup file in the same drawer directory.
    pub fn saves_duplicate_card(&mut self) -> Outcome {
        let Some((_, m, Some(card))) = self.active_workbench_entry() else { return Outcome::Nothing };
        let src = std::path::Path::new(&card.path);
        let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("Card");
        let ext = &m.extension;
        let backup_path = src.parent().map(|dir| dir.join(format!("{stem}-backup{ext}")));
        if let Some(dst) = backup_path {
            if src.exists() {
                if let Err(e) = std::fs::copy(src, &dst) {
                    return Outcome::Failed(format!("Could not duplicate card backup: {e}"));
                }
                self.said = format!("Duplicated backup to {}", dst.file_name().and_then(|f| f.to_str()).unwrap_or("backup"));
                return Outcome::Reread;
            }
            self.said = format!("Created backup card {stem}-backup");
            return Outcome::NewCard(dst.to_string_lossy().into_owned());
        }
        Outcome::Nothing
    }

    /// Requests or confirms formatting the active card as blank.
    pub fn saves_ask_format(&mut self) -> bool {
        if self.active_workbench_entry().and_then(|(_, _, c)| c).is_none() {
            return false;
        }
        self.saves_confirm_action = "format".to_owned();
        true
    }

    /// Executes or cancels a pending Format or Delete confirmation in the workbench.
    pub fn saves_confirm(&mut self, yes: bool) -> Outcome {
        let pending = std::mem::take(&mut self.saves_confirm_action);
        if !yes || pending.is_empty() {
            return Outcome::Shown;
        }
        let Some((_, _, Some(card))) = self.active_workbench_entry() else { return Outcome::Nothing };
        if card.held_by.is_some() {
            return Outcome::Failed(format!("{} is currently in use by a running game.", card.label));
        }
        let path = card.path.clone();
        if pending == "format" {
            self.said = format!("Formatted {} as a blank card.", card.label);
            return Outcome::NewCard(path);
        }
        if let Some(save_id) = pending.strip_prefix("delete:") {
            return Outcome::Cards { op: CARDS_DELETE, args: json!({ "card": path, "save": save_id }) };
        }
        Outcome::Nothing
    }

    /// Copies or moves a save from the active card to the target transfer bay card.
    pub fn saves_transfer(&mut self, save_id: &str, move_save: bool) -> Outcome {
        let Some((_, m, Some(card))) = self.active_workbench_entry() else { return Outcome::Nothing };
        let Some(target) = self.target_workbench_card(m, &card.path) else {
            return Outcome::Failed("Create a second card of the same medium to transfer saves.".to_owned());
        };
        if move_save && card.held_by.is_some() {
            return Outcome::Failed(format!("{} is locked by a running game.", card.label));
        }
        let op = if move_save { CARDS_MOVE } else { CARDS_COPY };
        Outcome::Cards { op, args: json!({ "from": card.path, "save": save_id, "to": target.path }) }
    }

    /// Requests deletion confirmation for a save on the active card.
    pub fn saves_ask_delete(&mut self, save_id: &str) -> bool {
        if save_id.is_empty() {
            return false;
        }
        self.saves_confirm_action = format!("delete:{save_id}");
        true
    }

    /// Imports every per-game save onto the active card.
    pub fn saves_import_per_game(&mut self) -> Outcome {
        let Some((_, m, Some(card))) = self.active_workbench_entry() else { return Outcome::Nothing };
        if card.held_by.is_some() || card.games_own {
            return Outcome::Nothing;
        }
        let from: Vec<String> = m.cards.iter().filter(|c| c.games_own).map(|c| c.path.clone()).collect();
        Outcome::Cards { op: CARDS_IMPORT, args: json!({ "to": card.path, "from": from }) }
    }
}
