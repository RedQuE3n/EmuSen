use super::facts::{capitalize_first, speed_value, DISC_SENTENCE, EJECT_SENTENCE, EMPTY, SLOTS};
use super::{
    Card, Page, APPLY_CHEATS, CHANGE_DISC, CHEAT_SEARCH, CORE_OPTIONS, LEAVE, LOAD, OPTIONS, RESUME, REWIND, SAVE, SCREENSHOT, SPEED, SWAP,
};
use crate::cards;
use crate::reel;
use crate::settings_card::CardPage;
use serde_json::{json, Value};

/// The context pane's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneKind {
    None,
    /// The reel's newest pictures, on the Rewind row.
    Reel,
    /// The focused moment and the strip, on the reel's page.
    Moment,
    /// The slots, on Save and Load.
    Slots,
    /// A disc's cover with its name and what A does, on Change Disc.
    Cover,
    /// A sentence alone.
    Sentence,
    /// Five-bar volume meter over sentence and muted lines, on Eclipse Pause Sound (Volume).
    Meter,
    /// Visual memory card tiles over a sentence, on Eclipse Pause Memory Cards Drawer.
    Drawer,
}

impl PaneKind {
    pub fn name(self) -> &'static str {
        match self {
            PaneKind::None => "none",
            PaneKind::Reel => "reel",
            PaneKind::Moment => "moment",
            PaneKind::Slots => "slots",
            PaneKind::Cover => "cover",
            PaneKind::Sentence => "sentence",
            PaneKind::Meter => "meter",
            PaneKind::Drawer => "drawer",
        }
    }
}

/// A picture of the pane with its words under it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    /// Its picture's address; empty for none, drawn as the empty slot.
    pub picture: String,
    pub name: String,
    pub when: String,
    pub ringed: bool,
}

/// The context pane: a large picture where it has one, a row of tiles, a sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pane {
    pub kind: PaneKind,
    pub big: String,
    pub tiles: Vec<Tile>,
    pub sentence: String,
    /// The words beside a cover: the disc's name.
    pub title: String,
    /// A muted line under the sentence (Controllers' page, as Mistress's pane's second line).
    pub muted: String,
    /// Filled bar count (0..=5) on Eclipse Pause Sound (Volume).
    pub bars: u8,
    pub slot_header: String,
    pub slot_hint: String,
    pub selected_label: String,
    pub slot_occupied: String,
}

impl Pane {
    fn none() -> Pane {
        Pane {
            kind: PaneKind::None,
            big: String::new(),
            tiles: Vec::new(),
            sentence: String::new(),
            title: String::new(),
            muted: String::new(),
            bars: 0,
            slot_header: String::new(),
            slot_hint: String::new(),
            selected_label: String::new(),
            slot_occupied: String::new(),
        }
    }

    /// The pane as plain data, the way it crosses from `PauseModel` to `PaneModel`.
    pub fn to_json(&self) -> String {
        let tiles: Vec<Value> = self
            .tiles
            .iter()
            .map(|t| json!({ "picture": t.picture, "name": t.name, "when": t.when, "ringed": t.ringed }))
            .collect();
        json!({
            "kind": self.kind.name(),
            "big": self.big,
            "tiles": tiles,
            "sentence": self.sentence,
            "title": self.title,
            "muted": self.muted,
            "bars": self.bars,
            "blank": EMPTY,
            "slotHeader": self.slot_header,
            "slotHint": self.slot_hint,
            "selectedLabel": self.selected_label,
            "slotOccupied": self.slot_occupied,
        })
        .to_string()
    }
}

impl Card {
    /// The context pane for the row focused (Mistress's `UpdateCardPane`).
    pub fn pane(&self) -> Pane {
        if self.eclipse {
            return Pane::none();
        }
        match (self.page, self.key_at(self.current)) {
            (Page::Reel, _) => self.moment_pane(),
            (Page::First, Some(REWIND)) => self.reel_pane(),
            (Page::First, Some(CHEAT_SEARCH)) if self.eclipse => Pane {
                kind: PaneKind::Sentence,
                sentence: "Scan memory while paused, poke or freeze addresses, and save cheats.".to_string(),
                ..Pane::none()
            },
            (Page::First, Some(key @ (SAVE | LOAD))) => self.slots_pane(key == LOAD),
            (Page::Disc, _) => self.disc_pane(),
            (Page::Cards, _) => self.cards_pane(),
            (Page::Controllers, _) => match self.controllers.get(self.current) {
                Some(r) => Pane {
                    kind: PaneKind::Sentence,
                    sentence: r.sentence.clone(),
                    muted: if self.eclipse && !r.muted_eclipse.is_empty() { r.muted_eclipse.clone() } else { r.muted.clone() },
                    ..Pane::none()
                },
                None => Pane::none(),
            },
            (Page::Drawer(at), _) if self.eclipse => self.drawer_pane(at),
            (Page::Drawer(_), _) => Pane { kind: PaneKind::Sentence, sentence: cards::DRAWER_CARD.to_owned(), ..Pane::none() },
            (Page::Settings(page), _) => {
                if self.eclipse && page == CardPage::Display && self.settings.title.is_empty() {
                    return Pane::none();
                }
                match self.settings_rows().get(self.current) {
                    Some(r) if self.eclipse && page == CardPage::Sound && r.key == "volume" => {
                        let pct = r.value.trim_end_matches('%').parse::<u8>().unwrap_or(0).min(100);
                        Pane { kind: PaneKind::Meter, bars: (pct + 19) / 20, sentence: r.sentence.clone(), muted: r.muted.clone(), ..Pane::none() }
                    }
                    Some(r) => Pane { kind: PaneKind::Sentence, sentence: r.sentence.clone(), muted: r.muted.clone(), ..Pane::none() },
                    None => Pane::none(),
                }
            }
            _ => Pane::none(),
        }
    }

    /// A card row's words, kept split into sentence and muted on Eclipse.
    fn cards_pane(&self) -> Pane {
        let facts = &self.facts.cards;
        let Some(row) = facts.rows().into_iter().nth(self.current) else { return Pane::none() };
        let words = cards::pane(&facts.media, &row, &facts.schema, &|k| facts.value(k), &facts.console, true);
        if self.eclipse {
            Pane { kind: PaneKind::Sentence, sentence: words.lines.join(" "), muted: words.muted.join(" "), ..Pane::none() }
        } else {
            let sentence = words.lines.into_iter().chain(words.muted).collect::<Vec<_>>().join(" ");
            Pane { kind: PaneKind::Sentence, sentence, ..Pane::none() }
        }
    }

    /// Up to three sliding drawer card tiles centered around the focused card on Eclipse Pause Drawer.
    fn drawer_pane(&self, at: usize) -> Pane {
        let Some(medium) = self.facts.cards.media.get(at) else {
            return Pane { kind: PaneKind::Sentence, sentence: cards::DRAWER_CARD.to_owned(), ..Pane::none() };
        };
        let drawer = medium.drawer();
        let first = if drawer.len() <= 3 { 0 } else { (self.current as isize - 1).clamp(0, drawer.len() as isize - 3) as usize };
        let tiles = drawer
            .iter()
            .enumerate()
            .skip(first)
            .take(3)
            .map(|(i, c)| Tile { name: c.label.clone(), ringed: i == self.current, ..Tile::default() })
            .collect();
        Pane { kind: PaneKind::Drawer, tiles, sentence: cards::DRAWER_CARD.to_owned(), ..Pane::none() }
    }

    fn reel_pane(&self) -> Pane {
        let facts = &self.facts;
        if let Some(why) = &facts.rewind_why {
            return Pane { kind: PaneKind::Reel, sentence: format!("Rewind: {why}"), ..Pane::none() };
        }
        let newest = facts.held.last().copied().unwrap_or(0);
        let start = facts.held.len().saturating_sub(3);
        let tiles = facts.held[start..]
            .iter()
            .map(|&frame| {
                let mark = reel::Mark { frame, seconds_back: (newest - frame) as f64 / facts.hz, now: false };
                Tile { picture: facts.moment_picture(&mark), name: reel::ago(mark.seconds_back), ..Tile::default() }
            })
            .collect();
        Pane { kind: PaneKind::Reel, tiles, sentence: reel::held_words(facts.rewind_seconds), ..Pane::none() }
    }

    fn moment_pane(&self) -> Pane {
        let Some(reel) = self.reel.as_ref() else { return Pane::none() };
        let Some(focused) = reel.focused() else { return Pane::none() };
        let tiles = reel
            .strip()
            .into_iter()
            .map(|i| {
                let mark = &reel.marks[i];
                Tile { picture: self.facts.moment_picture(mark), name: mark.short(), ringed: i == reel.at, ..Tile::default() }
            })
            .collect();
        Pane { kind: PaneKind::Moment, big: self.facts.moment_picture(focused), tiles, sentence: reel.sentence(), ..Pane::none() }
    }

    /// Three slots with the current one among them, as near the middle as the ends allow, and what A does to it.
    fn slots_pane(&self, load: bool) -> Pane {
        let facts = &self.facts;
        let current = facts.slot;
        let first = (current as i64 - 2).clamp(0, SLOTS as i64 - 3) as u32 + 1;
        let tiles = (first..first + 3)
            .map(|slot| {
                let fact = facts.slot_fact(slot);
                let saved = fact.is_some_and(|f| f.exists);
                let when = if saved {
                    self.eclipse
                        .then(|| facts.slot_when.get(&slot).filter(|w| !w.is_empty()).cloned())
                        .flatten()
                        .or_else(|| fact.map(|f| f.when.clone()))
                        .unwrap_or_default()
                } else {
                    EMPTY.to_string()
                };
                Tile {
                    picture: fact.filter(|_| saved).map(|f| f.picture.clone()).unwrap_or_default(),
                    name: format!("Slot {slot}"),
                    when,
                    ringed: slot == current,
                }
            })
            .collect();
        let last = first + 2;
        let occupied = (1..=SLOTS).filter(|slot| facts.slot_fact(*slot).is_some_and(|f| f.exists)).count();
        let saved = facts.saved();
        let sentence = if self.eclipse {
            match (load, saved) {
                (true, true) => format!("Press A to load Slot {current} immediately."),
                (true, false) => format!("Slot {current} is empty."),
                (false, true) => format!("Press A to save to Slot {current}, replacing it."),
                (false, false) => format!("Press A to save to Slot {current} immediately."),
            }
        } else {
            match (load, saved) {
                (true, true) => format!("A loads Slot {current}."),
                (true, false) => format!("Slot {current} is empty."),
                (false, true) => format!("A saves to Slot {current}, replacing it."),
                (false, false) => format!("A saves to Slot {current}."),
            }
        };
        let (slot_header, slot_hint, selected_label, slot_occupied) = if self.eclipse {
            (
                format!("{} · SLOTS {first}\u{2013}{last} OF {SLOTS}", if load { "LOAD STATE PREVIEW" } else { "SAVE STATE PREVIEW" }),
                format!("{} steps slot", crate::words::KEY_PAIR),
                "SELECTED".to_owned(),
                format!("{occupied} of {SLOTS} slots occupied"),
            )
        } else {
            (String::new(), String::new(), String::new(), String::new())
        };
        Pane { kind: PaneKind::Slots, tiles, sentence, slot_header, slot_hint, selected_label, slot_occupied, ..Pane::none() }
    }

    /// Change Disc's pane: the focused disc's cover, its name and what A does; the tray's sentence.
    fn disc_pane(&self) -> Pane {
        let own = self.own_discs() as usize;
        let others = self.others();
        let discs = self.facts.discs;
        let i = self.current;
        let cover = |path: &str| self.shelf.iter().find(|g| g.path == path).map(|g| g.cover.clone()).unwrap_or_default();
        let (big, name, sentence) = if i < own {
            let title = self.own_title();
            let said = if discs.count > 1 { format!("{title}, Disc {} of {}", i + 1, discs.count) } else { title };
            let inserted = discs.index == Some(i as u32) && !discs.lid_open;
            (cover(&self.facts.path), said, if inserted { "In the console now. B goes back." } else { DISC_SENTENCE })
        } else if let Some(game) = others.get(i - own) {
            (game.cover.clone(), game.title.clone(), DISC_SENTENCE)
        } else {
            let sentence = EJECT_SENTENCE.to_string();
            return Pane { kind: PaneKind::Sentence, sentence, ..Pane::none() };
        };
        Pane { kind: PaneKind::Cover, big, title: name, sentence: sentence.to_string(), ..Pane::none() }
    }

    /// Quick State Strip JSON for the left-docked Eclipse Pause Drawer.
    pub fn quick_strip_json(&self) -> Value {
        let base = if matches!(self.quick_strip_base, 1 | 4 | 7) { self.quick_strip_base } else { 1 };
        let last = (base + 2).min(SLOTS);
        let slots: Vec<Value> = (base..=last)
            .map(|slot| {
                let fact = self.facts.slot_fact(slot);
                let exists = fact.is_some_and(|f| f.exists);
                let when = if exists {
                    self.facts
                        .slot_when
                        .get(&slot)
                        .filter(|w| !w.is_empty())
                        .cloned()
                        .or_else(|| fact.map(|f| f.when.clone()))
                        .unwrap_or_default()
                } else {
                    EMPTY.to_string()
                };
                let picture = fact.filter(|_| exists).map(|f| f.picture.clone()).unwrap_or_default();
                json!({
                    "slot": slot,
                    "label": format!("Slot {slot}"),
                    "caption": format!("Slot {slot} · {when}"),
                    "exists": exists,
                    "when": when,
                    "picture": picture,
                    "selected": slot == self.facts.slot,
                })
            })
            .collect();
        json!({
            "visible": self.eclipse && self.page == Page::First,
            "header": format!("Quick State Strip (Slots {base}\u{2013}{last})"),
            "rangeLabel": format!("Slots {base}\u{2013}{last}"),
            "saveLabel": "Save",
            "loadLabel": "Load",
            "emptyLabel": EMPTY,
            "base": base,
            "slots": slots,
        })
    }

    /// Localized static labels and inline subpage metadata for the Eclipse Pause Drawer chrome.
    pub fn drawer_labels_for(&self, console: &str) -> Value {
        let page_kind = match self.page {
            Page::First => "first",
            Page::SaveSlots => "saveSlots",
            Page::LoadSlots => "loadSlots",
            Page::Options => "options",
            Page::Cheats => "cheats",
            Page::Controllers => "controllers",
            Page::Settings(CardPage::Display) => "display",
            Page::Settings(CardPage::Sound) => "sound",
            Page::Disc => "disc",
            Page::Cards => "cards",
            Page::Drawer(_) => "drawer",
            Page::Leave => "leave",
            Page::Ask(_) => "ask",
            Page::Reel => "reel",
        };
        let back_label = match self.page {
            Page::First => "",
            Page::Cheats | Page::Controllers | Page::Settings(_) | Page::Cards => "← Options",
            Page::Drawer(_) => "← Cards",
            Page::Ask(_) => "← Leave",
            _ => "← Back",
        };
        let is_save = self.page == Page::SaveSlots;
        let slots_grid: Vec<Value> = if matches!(self.page, Page::SaveSlots | Page::LoadSlots) {
            (1..=SLOTS)
                .map(|slot| {
                    let fact = self.facts.slot_fact(slot);
                    let exists = fact.is_some_and(|f| f.exists);
                    let when = if exists {
                        self.facts
                            .slot_when
                            .get(&slot)
                            .filter(|w| !w.is_empty())
                            .cloned()
                            .or_else(|| fact.map(|f| f.when.clone()))
                            .unwrap_or_default()
                    } else if is_save {
                        "Click to Save".to_string()
                    } else {
                        EMPTY.to_string()
                    };
                    let picture = fact.filter(|_| exists).map(|f| f.picture.clone()).unwrap_or_default();
                    json!({
                        "slot": slot,
                        "label": format!("Slot {slot}"),
                        "emptyText": format!("Empty Slot {slot}"),
                        "exists": exists,
                        "when": when,
                        "picture": picture,
                        "selected": slot == self.facts.slot,
                        "disabled": !is_save && !exists,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let sys = if !console.is_empty() { console } else { &self.facts.cards.console };
        let sys_tag = if sys.is_empty() { self.facts.system.to_uppercase() } else { sys.to_string() };
        let shader_tag = self
            .display_mode()
            .map(str::to_owned)
            .or_else(|| (!self.facts.active_shader.is_empty()).then(|| self.facts.active_shader.clone()))
            .unwrap_or_else(|| "Serenity CRT".to_string());
        let is_pause_root = self.eclipse && self.page == Page::First;
        let is_cheats_page = self.eclipse && self.page == Page::Cheats;
        let cheats_pending = if is_cheats_page { self.cheats_pending_count() } else { 0 };
        let is_display_page = self.eclipse && self.page == Page::Settings(CardPage::Display) && self.settings.title.is_empty();
        let open_shaders_label = if sys_tag.is_empty() {
            "Open Shaders \u{203a}".to_string()
        } else {
            format!("Open Shaders ({sys_tag}) \u{203a}")
        };
        let row_meta: Vec<Value> = self
            .rows()
            .iter()
            .map(|r| {
                let is_toggle = r.steps && (r.value == "On" || r.value == "Off");
                let toggle_on = r.value == "On";
                let percent = if r.steps {
                    r.value
                        .strip_suffix('%')
                        .and_then(|s| s.parse::<f64>().ok())
                        .filter(|v| (0.0..=100.0).contains(v))
                        .map_or(-1.0, |v| (v / 100.0).clamp(0.0, 1.0))
                } else {
                    -1.0
                };
                let description: std::borrow::Cow<'static, str> = if is_pause_root {
                    match r.key {
                        REWIND => match self.facts.rewind_why.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
                            Some(why) => std::borrow::Cow::Owned(capitalize_first(why)),
                            None => std::borrow::Cow::Borrowed("Preview captured states & scrub timeline"),
                        },
                        CHEAT_SEARCH => std::borrow::Cow::Borrowed("Find HP, gold, or timers in live console RAM"),
                        SPEED => std::borrow::Cow::Borrowed("Step 25% / 100% / 300% fast forward"),
                        SCREENSHOT => std::borrow::Cow::Borrowed("Save current frame to Game Media"),
                        CHANGE_DISC => std::borrow::Cow::Borrowed("Swap discs, insert another game, or eject"),
                        SWAP => std::borrow::Cow::Borrowed("Swap controller assignments for Player 1 and 2"),
                        CORE_OPTIONS => std::borrow::Cow::Borrowed("Configure active core settings, categories & hints"),
                        OPTIONS => std::borrow::Cow::Borrowed("Cheats, Controllers, Display Levers, Sound"),
                        LEAVE => std::borrow::Cow::Borrowed("Back to Library, Restart, or Quit EmuSen"),
                        _ => std::borrow::Cow::Borrowed(""),
                    }
                } else if is_cheats_page && r.key == APPLY_CHEATS {
                    if cheats_pending > 0 {
                        std::borrow::Cow::Owned(format!(
                            "{cheats_pending} unapplied change{} \u{00B7} Press A or Y to apply",
                            if cheats_pending == 1 { "" } else { "s" }
                        ))
                    } else {
                        std::borrow::Cow::Borrowed("All cheat switches synced with running game")
                    }
                } else {
                    std::borrow::Cow::Borrowed("")
                };
                json!({
                    "isToggle": is_toggle,
                    "toggleOn": toggle_on,
                    "percent": percent,
                    "description": description,
                    "isDanger": is_pause_root && r.key == LEAVE,
                    "isPrimaryAction": (is_pause_root && r.key == RESUME) || (is_cheats_page && r.key == APPLY_CHEATS),
                    "isCompactPair": is_pause_root && matches!(r.key, SAVE | LOAD),
                })
            })
            .collect();
        let close_hint = if is_cheats_page { "[Y] Apply Cheats  \u{00B7}  [B] Back" } else { "[B] Close Pause Menu" };
        let auto_save_label = if is_cheats_page {
            if cheats_pending > 0 { "Pending Apply" } else { "Cheats Synced" }
        } else {
            "Auto-Save Enabled"
        };
        json!({
            "quickMenuTag": shader_tag,
            "quickMenuEyebrow": "QUICK MENU",
            "closeHint": close_hint,
            "autoSaveLabel": auto_save_label,
            "pendingApply": is_cheats_page && cheats_pending > 0,
            "pageKind": page_kind,
            "isPauseRoot": is_pause_root,
            "isDisplayPage": is_display_page,
            "openShadersLabel": open_shaders_label,
            "isSlotGrid": matches!(self.page, Page::SaveSlots | Page::LoadSlots),
            "isControllers": self.page == Page::Controllers,
            "showBack": self.page != Page::First,
            "backLabel": back_label,
            "slotsGrid": slots_grid,
            "rowMeta": row_meta,
            "ctrlOverlayTitle": if sys_tag.is_empty() { "LIVE CONSOLE BINDINGS OVERLAY".to_string() } else { format!("LIVE CONSOLE BINDINGS OVERLAY ({sys_tag})") },
            "ctrlSystem": self.facts.system,
            "ctrlSilhouettePath": "M 58 24 C 95 16 225 16 262 24 C 296 32 312 66 306 108 C 300 144 274 160 246 152 C 218 144 202 126 160 126 C 118 126 102 144 74 152 C 46 160 20 144 14 108 C 8 66 24 32 58 24 Z",
            "ctrlButtons": [
                { "x": 208, "y": 54, "lbl": "Y" },
                { "x": 232, "y": 76, "lbl": "B" },
                { "x": 256, "y": 54, "lbl": "A" },
                { "x": 232, "y": 32, "lbl": "X" },
                { "x": 64, "y": 14, "lbl": "L" },
                { "x": 224, "y": 14, "lbl": "R" },
                { "x": 144, "y": 76, "lbl": "ST" }
            ],
            "speedLabel": speed_value(self.facts.speed),
            "masterCheats": self.effective_master_cheats(),
        })
    }

    /// Localized static labels for the Eclipse Pause Drawer chrome.
    pub fn drawer_labels_json(&self) -> Value {
        self.drawer_labels_for("")
    }
}
