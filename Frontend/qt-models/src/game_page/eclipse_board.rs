//! Eclipse game board tabs, pills, cards, rows, aside, help, and media viewer projection for `GamePage`.

use super::metadata::{
    ask, controller_words, detail_sentence, format_date_long, format_release_date, plain_core, rating_words,
    slot_name, state_when, EditKind, ALL_DETAILS, CHEATS_SENTENCE, CLEAR_SCRAPED, CLEAR_SCRAPED_LABEL, CROP_TITLE,
    CROP_TOGGLE_SUBTITLE, EDIT_TITLE, EMPTY_CARD, EMPTY_SLOT, HEART_OFF, HEART_ON, NEVER_PLAYED, NO_MEDIA, NO_STATES,
    PACKAGE_SUBTITLE, PACKAGE_TITLE, RESUMES_HERE, SCRAPE_CHECKSUMS, SCRAPE_CHECKSUMS_LABEL, SCRAPE_EMPTY,
    SCRAPE_INTRO, SCRAPE_NO, SCRAPE_NO_LABEL, SCRAPE_OTHER, SCRAPE_OTHER_LABEL, SCRAPE_SEARCHING, SCRAPE_TITLE,
};
use super::{
    place, Action, BoardRow, Card, Change, Content, CoverChoice, Detail, GamePage, Media, MediaInfo, MediaKind,
    Outcome, ScrapeStatus, Section, Slot, State, Subpage, Tab, CHEAT, CHEATS, CHEATS_MASTER, CHEATS_SUITE, CONSOLES,
    COVER_ART, CROP, EXCLUDE_SCRAPER, FACE, FAVOURITE, HIDE, JOB, MAKE, OVERSCAN, PLAY, RESUME, RESUME_ACTION, SCRAPE,
    SECTIONS, SOUTH, STANDARD, TABS,
};
use crate::help::Screen;
use crate::words::BETWEEN;

impl GamePage {
    /// The tabs shown: the board's six, Cheats only for a game with cheats, as its row on Options is (R-20261116-29).
    pub fn tabs(&self) -> Vec<Tab> {
        TABS.into_iter().filter(|t| *t != Tab::Cheats || !self.read.cheats.is_empty()).collect()
    }

    /// The tab shown, by its place among `tabs`: Cheats while Options shows Cheats, else the section's.
    pub fn tab(&self) -> usize {
        let shown = if self.cheating { Tab::Cheats } else { TABS.into_iter().find(|t| t.section() == self.shown()).unwrap_or(Tab::Overview) };
        self.tabs().iter().position(|t| *t == shown).unwrap_or(0)
    }

    /// The tab of that place chosen: its section, Cheats as Options' Cheats opened by its door (`open_at`); whether there was one.
    pub fn choose_tab(&mut self, index: usize) -> bool {
        let Some(tab) = self.tabs().get(index).copied() else { return false };
        let section = SECTIONS.iter().position(|s| *s == tab.section()).unwrap_or(0);
        self.choose_section(section);
        if tab == Tab::Cheats {
            self.open_at(CHEATS);
        }
        true
    }

    /// The tab a theme would draw now; none for a deeper page, which stays the program's (EmuSen_Qt.md §3.2).
    pub fn tab_drawn(&self) -> Option<Tab> {
        let deeper = self.editing || self.cropping || self.packaging || self.covering || self.scraping_pick;
        (!deeper).then(|| self.tabs()[self.tab()])
    }

    /// Whether a theme's game screen whose `pageSections` flags are `drawn` draws the page as it stands: every tab where it names none (0), else the tab shown where its flag is set, never a deeper page or a question (EmuSen_Qt.md §3.2).
    pub fn drawn_by(&self, drawn: i32, asking: bool) -> bool {
        drawn == 0 || (!asking && self.tab_drawn().is_some_and(|t| drawn & t.flag() != 0))
    }

    /// The deeper page open if one is, else `Subpage::None`.
    pub fn subpage(&self) -> Subpage {
        if self.packaging {
            Subpage::Package
        } else if self.editing {
            Subpage::Edit
        } else if self.covering {
            Subpage::Cover
        } else if self.scraping_pick {
            Subpage::Scrape
        } else if self.cropping {
            Subpage::Crop
        } else {
            Subpage::None
        }
    }

    /// Whether a theme whose `pageSections` is `drawn` and `pageSubpages` is `subpages` draws the page as it stands.
    pub fn drawn_by_subpages(&self, drawn: i32, subpages: i32, asking: bool) -> bool {
        if drawn == 0 {
            return true;
        }
        if asking {
            return false;
        }
        if let Some(tab) = self.tab_drawn() {
            return drawn & tab.flag() != 0;
        }
        let sub = self.subpage();
        sub != Subpage::None && (subpages & sub.flag() != 0)
    }

    /// Whether a theme with `drawn` tabs and `subpages` draws the page, taking Media Viewer into account.
    pub fn drawn_by_all(&self, drawn: i32, subpages: i32, modal: bool, viewing: bool) -> bool {
        if drawn == 0 {
            return true;
        }
        if modal {
            return false;
        }
        if viewing {
            return subpages & Subpage::Viewer.flag() != 0;
        }
        self.drawn_by_subpages(drawn, subpages, false)
    }

    /// The board's line over the title (EclipseGame:43): console · year · genre, each the game has.
    pub fn kicker(&self) -> String {
        let r = &self.read;
        let parts: Vec<&str> = [r.console.as_str(), r.year.as_str(), self.detail("genre")].into_iter().filter(|p| !p.is_empty()).collect();
        parts.join(&format!(" {BETWEEN} "))
    }

    /// The board's line under the title (EclipseGame:45, EclipseGameNoState:45): when it was last played and the time played as Eclipse's Home says them, or Never played, then its players.
    pub fn line(&self) -> String {
        let r = &self.read;
        let played = match r.last_played {
            Some(at) => crate::words::played_facts(at, self.now, r.played_seconds),
            None => NEVER_PLAYED.to_owned(),
        };
        let players = crate::words::players(self.detail("players"));
        [played, players].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(&format!(" {BETWEEN} "))
    }

    fn detail(&self, field: &str) -> &str {
        self.read.details.iter().find(|d| d.field == field).map_or("", |d| d.value.as_str())
    }

    /// The board's buttons (EclipseGame:47-50, EclipseGameNoState:47-49; R-20261116-30): Resume, filled with A, Start from the beginning and Favourite where the game has a resume point, else Start, filled, and Favourite (R-20261123-36); Resume loads the resume point and is never stepped (R-20261123-35), the others act as the program's action of their key.
    pub fn pills(&self) -> Vec<Action> {
        let resumes = self.resume_point().is_some();
        let pill = |key: &'static str, label: &'static str, button: i32, filled: bool| Action { key, label, value: String::new(), button, filled, stepped: false, step_left: false, step_right: false };
        let mut out = if resumes {
            vec![pill(RESUME, "Resume", SOUTH, true), pill(PLAY, "Start from the beginning", -1, false)]
        } else {
            vec![pill(PLAY, "Start", SOUTH, true)]
        };
        out.push(Action { value: if self.read.favourite { HEART_ON } else { HEART_OFF }.into(), ..pill(FAVOURITE, "Favourite", -1, false) });
        out
    }

    /// The board's buttons with each action index (`RESUME_ACTION` for Resume so all tabs activate the resume point).
    pub fn placed_pills(&self) -> Vec<(Action, i32, i32)> {
        let actions = self.actions();
        self.pills()
            .into_iter()
            .map(|p| {
                let at = if p.key == RESUME {
                    RESUME_ACTION
                } else {
                    actions.iter().position(|a| a.key == p.key).map_or(-1, |i| i as i32)
                };
                (p, at, -1)
            })
            .collect()
    }

    /// The state cards with their when-lines in the machine's zone and clock form at the page's moment.
    pub fn cards_now(&self) -> Vec<Card> {
        let now = self.now;
        let when = |at: i64| state_when(crate::clock::local_day(at, 0), crate::clock::local_day(now, 0), crate::clock::local_day(now, 1), &crate::clock::short_time(at));
        self.state_cards(&when)
    }

    /// The resume point, the state kept where the player left off, which Eclipse's Resume loads (R-20261123-35).
    pub fn resume_point(&self) -> Option<&State> {
        self.read.states.iter().find(|s| s.slot == Slot::Auto)
    }

    /// The resume point's tile among the States section's content, which Resume chooses.
    pub fn resume_point_row(&self) -> Option<usize> {
        let point = self.resume_point()?;
        self.state_tiles().iter().position(|t| t.key == point.path)
    }

    /// The board's trail: Consoles, the game's console, its title, and any open deeper page.
    pub fn trail(&self) -> Vec<String> {
        let mut out: Vec<String> = [crate::words::CONSOLES_SECTION, self.read.console.as_str(), self.read.title.as_str()]
            .into_iter()
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect();
        if self.packaging {
            out.push(PACKAGE_TITLE.to_owned());
        } else if self.editing {
            out.push(Section::Details.name().to_owned());
            out.push(EDIT_TITLE.to_owned());
        } else if self.covering {
            out.push(Section::Details.name().to_owned());
            out.push(COVER_ART.to_owned());
        } else if self.scraping_pick {
            out.push(Section::Details.name().to_owned());
            out.push(SCRAPE_TITLE.to_owned());
        } else if self.cropping {
            out.push(Section::Options.name().to_owned());
            out.push(CROP_TITLE.to_owned());
        }
        out
    }

    /// Heading of the currently open Eclipse deeper page, empty on main tabs.
    pub fn subpage_title(&self) -> &'static str {
        if self.packaging {
            PACKAGE_TITLE
        } else if self.editing {
            EDIT_TITLE
        } else if self.covering {
            COVER_ART
        } else if self.scraping_pick {
            SCRAPE_TITLE
        } else if self.cropping {
            CROP_TITLE
        } else {
            ""
        }
    }

    /// Subtitle under the heading of the currently open Eclipse deeper page.
    pub fn subpage_subtitle(&self, content: usize) -> String {
        if self.packaging {
            return PACKAGE_SUBTITLE.to_owned();
        }
        if self.cropping {
            let most = self.read.crop.as_ref().map_or(25.0, |c| if c.most > 0.0 { c.most * 100.0 } else { 25.0 });
            let cap = crate::display::edge_words(most);
            return match content {
                0 => CROP_TOGGLE_SUBTITLE.to_owned(),
                1 => format!("The part of the picture hidden at its left edge, 0 to {cap}; A types it."),
                2 => format!("The part of the picture hidden at its right edge, 0 to {cap}; A types it."),
                3 => format!("The part of the picture hidden at its top edge, 0 to {cap}; A types it."),
                4 => format!("The part of the picture hidden at its bottom edge, 0 to {cap}; A types it."),
                _ => CROP_TOGGLE_SUBTITLE.to_owned(),
            };
        }
        String::new()
    }

    /// The state cards in the board's order and words (EclipseGame:64-83, R-20261116-36): the resume point, each slot saved in its number's order, then one empty slot while a slot is free (R-20261123-33); the resume point alone carries the badge (R-20261123-35); `when` writes a state's line from its moment.
    pub fn state_cards(&self, when: &dyn Fn(i64) -> String) -> Vec<Card> {
        let tiles = self.state_tiles();
        let row = |s: &State| tiles.iter().position(|t| t.key == s.path);
        let card = |s: &State, label: String| {
            let marked = s.slot == Slot::Auto;
            Card { key: s.path.clone(), label, line: when(s.when), picture: s.picture.clone(), marked, badge: if marked { RESUMES_HERE.into() } else { String::new() }, row: row(s) }
        };
        let mut out: Vec<Card> = self.read.states.iter().filter(|s| s.slot == Slot::Auto).map(|s| card(s, crate::words::RESUME_POINT.into())).collect();
        let mut slots: Vec<&State> = self.read.states.iter().filter(|s| matches!(s.slot, Slot::Number(_))).collect();
        slots.sort_by_key(|s| match s.slot {
            Slot::Number(n) => n,
            Slot::Auto => 0,
        });
        out.extend(slots.into_iter().map(|s| card(s, slot_name(s.slot))));
        if (1..=crate::pause::SLOTS).any(|n| !self.read.states.iter().any(|s| s.slot == Slot::Number(n))) {
            out.push(Card { key: EMPTY_CARD.into(), label: EMPTY_SLOT.into(), line: String::new(), picture: String::new(), marked: false, badge: String::new(), row: None });
        }
        out
    }

    /// The words beside the cards: the board's where the game has no state, else none.
    pub fn cards_note(&self) -> &'static str {
        if self.read.states.is_empty() { NO_STATES } else { "" }
    }

    /// Whether the game has its own description rather than the empty fallback.
    pub fn has_description(&self) -> bool {
        !self.read.description.is_empty()
    }

    /// The words shown on Eclipse's Media tab when the game has no media.
    pub fn media_note(&self) -> &'static str {
        if self.read.media.is_empty() { NO_MEDIA } else { "" }
    }

    /// The media type of the Media tile at `index` where it can be the game's cover and is not already.
    pub fn media_cover(&self, index: usize) -> Option<String> {
        self.cover_kind_of(self.read.media.get(index)?)
    }

    /// Raw detail value for one field of Eclipse's Edit Details, falling back to `details`.
    pub(super) fn all_detail(&self, field: &str) -> Option<&Detail> {
        self.read.all_details.iter().find(|d| d.field == field).or_else(|| self.read.details.iter().find(|d| d.field == field))
    }

    /// Eclipse's Details, Options, Cheats or deeper page rows with board wording and content indices.
    pub fn board_rows(&self) -> Vec<BoardRow> {
        let plain = |key: String, label: String, value: String, steps: bool, opens: bool, editable: bool, separated: bool, sentence: &'static str, row: usize| BoardRow {
            key,
            label,
            value,
            steps,
            opens,
            is_switch: false,
            switch_on: false,
            editable,
            separated,
            sentence,
            row,
        };
        if self.packaging {
            return self
                .package_rows()
                .into_iter()
                .enumerate()
                .map(|(row, r)| {
                    let value = if r.key == JOB && r.value == "…" { String::new() } else { r.value };
                    plain(r.key.to_owned(), r.label, value, r.steps, r.opens, false, false, r.sentence, row)
                })
                .collect();
        }
        if self.editing {
            let mut rows: Vec<BoardRow> = ALL_DETAILS
                .iter()
                .enumerate()
                .map(|(row, (field, label, kind))| {
                    let raw = self.all_detail(field).map_or("", |d| d.value.as_str());
                    let (value, steps, editable) = match kind {
                        EditKind::Text => (raw.to_owned(), false, true),
                        EditKind::Date => (format_release_date(raw), false, true),
                        EditKind::Rating => (rating_words(raw), true, false),
                        EditKind::Flag => (if raw == crate::edits::YES { "On" } else { "Off" }.to_owned(), true, false),
                        EditKind::Controller => (controller_words(raw), true, false),
                    };
                    plain((*field).to_owned(), (*label).to_owned(), value, steps, false, editable, false, "", row)
                })
                .collect();
            rows.push(plain(CLEAR_SCRAPED.to_owned(), CLEAR_SCRAPED_LABEL.to_owned(), String::new(), false, false, false, false, "", rows.len()));
            return rows;
        }
        if self.scraping_pick {
            let matches = match &self.scrape_status {
                ScrapeStatus::Found(list) => list.as_slice(),
                _ => &[],
            };
            let mut rows: Vec<BoardRow> = matches
                .iter()
                .enumerate()
                .map(|(i, m)| plain(format!("pick.{}", m.pick), m.label.clone(), String::new(), false, false, false, false, "", i))
                .collect();
            let has_matches = !rows.is_empty();
            let base = rows.len();
            rows.push(plain(SCRAPE_OTHER.to_owned(), SCRAPE_OTHER_LABEL.to_owned(), String::new(), false, false, false, has_matches, "", base));
            rows.push(plain(SCRAPE_CHECKSUMS.to_owned(), SCRAPE_CHECKSUMS_LABEL.to_owned(), String::new(), false, false, false, false, "", base + 1));
            rows.push(plain(SCRAPE_NO.to_owned(), SCRAPE_NO_LABEL.to_owned(), String::new(), false, false, false, false, "", base + 2));
            return rows;
        }
        if self.cropping {
            let own = self.read.crop.as_ref().and_then(|c| c.own);
            let mut cur = own.unwrap_or_default();
            let mut rows = vec![plain(
                OVERSCAN.to_owned(),
                CROP_TITLE.to_owned(),
                if own.is_some() { "On" } else { "Off" }.to_owned(),
                true,
                false,
                false,
                false,
                "",
                0,
            )];
            const SHORT: [&str; 4] = ["Left", "Right", "Top", "Bottom"];
            for (i, (edge, short)) in crate::display::EDGES.iter().zip(SHORT).enumerate() {
                let value = crate::display::edge_words(*edge.of(&mut cur) * 100.0);
                rows.push(plain(edge.key.to_owned(), short.to_owned(), value, true, false, false, false, "", i + 1));
            }
            return rows;
        }
        let Some(tab) = self.tab_drawn() else { return Vec::new() };
        let rows = if tab == Tab::Details {
            self.detail_rows_for(true)
        } else {
            let Content::Rows(rows) = self.content() else { return Vec::new() };
            rows
        };
        match tab {
            Tab::Details => rows
                .into_iter()
                .enumerate()
                .map(|(row, r)| {
                    if r.key == EXCLUDE_SCRAPER {
                        return BoardRow {
                            key: r.key.to_owned(),
                            label: r.label,
                            value: r.value,
                            steps: false,
                            opens: false,
                            is_switch: true,
                            switch_on: self.read.nomultiscrape,
                            editable: false,
                            separated: false,
                            sentence: detail_sentence(r.key),
                            row,
                        };
                    }
                    let value = if (r.key == SCRAPE || r.key == HIDE) && r.value == "…" { String::new() } else { r.value };
                    plain(r.key.to_owned(), r.label, value, r.steps, r.opens, false, false, detail_sentence(r.key), row)
                })
                .collect(),
            Tab::Options => rows
                .into_iter()
                .enumerate()
                .filter(|(_, r)| r.key != CHEATS)
                .map(|(row, r)| {
                    let (label, value, sentence) = match r.key {
                        "engine" => (
                            "Core".to_owned(),
                            plain_core(&r.value),
                            "The core this game runs on; the console's own unless one is chosen here. Cores lists them all.",
                        ),
                        "profile" => (r.label, if self.read.profile.is_none() { CONSOLES.to_owned() } else { r.value }, r.sentence),
                        STANDARD => (r.label, if self.read.standard.is_none() { "The game's own".to_owned() } else { r.value }, r.sentence),
                        _ => (r.label, r.value, r.sentence),
                    };
                    plain(r.key.to_owned(), label, value, r.steps, r.opens, false, false, sentence, row)
                })
                .collect(),
            Tab::Cheats => {
                let mut out = Vec::new();
                let rich = !self.read.rom_path.is_empty() || !self.read.cheat_meta.is_empty() || self.read.cheats_master;
                if rich {
                    out.push(BoardRow {
                        key: CHEATS_MASTER.to_owned(),
                        label: "Master Cheats Switch".to_owned(),
                        value: crate::cheats::on_words(self.read.cheats_master).to_owned(),
                        steps: false,
                        opens: false,
                        is_switch: true,
                        switch_on: self.read.cheats_master,
                        editable: false,
                        separated: false,
                        sentence: "Master toggle for all enabled cheats on this game.",
                        row: self.read.cheats.len(),
                    });
                }
                for (row, r) in rows.into_iter().enumerate() {
                    let on = self.read.cheats.get(row).is_some_and(|c| c.on);
                    let meta = self.read.cheat_meta.get(row);
                    let value = match meta {
                        Some(m) if !m.codec.is_empty() => format!("{} {BETWEEN} {}", m.codec, r.value),
                        _ => r.value,
                    };
                    out.push(BoardRow {
                        key: format!("{CHEAT}.{row}"),
                        label: r.label,
                        value,
                        steps: false,
                        opens: false,
                        is_switch: true,
                        switch_on: on,
                        editable: false,
                        separated: false,
                        sentence: CHEATS_SENTENCE,
                        row,
                    });
                }
                if rich {
                    out.push(plain(
                        CHEATS_SUITE.to_owned(),
                        "Open Full Cheats Suite".to_owned(),
                        String::new(),
                        false,
                        true,
                        false,
                        true,
                        "Open Tools > Cheats to search memory, import codes, or edit cheat entries.",
                        self.read.cheats.len() + 1,
                    ));
                }
                out
            }
            _ => Vec::new(),
        }
    }

    /// Console subtitle shown under the focused Cover Art preview heading.
    pub fn cover_console(&self, index: usize) -> String {
        match self.cover_cards().get(index).map(|c| &c.choice) {
            Some(CoverChoice::Borrowed(_)) => self.read.borrowed_console.clone().unwrap_or_else(|| self.read.console.clone()),
            Some(_) => self.read.console.clone(),
            None => String::new(),
        }
    }

    /// The focused board item's aside/subtitle sentence and position ("2 of 5"); empty on pills.
    pub fn board_aside(&self, action: Option<usize>, content: usize) -> (String, String) {
        if action.is_some() {
            return (String::new(), String::new());
        }
        if self.packaging || self.editing {
            let rows = self.board_rows();
            let Some(at) = rows.iter().position(|r| r.row == content) else { return (String::new(), String::new()) };
            return (String::new(), place(at, rows.len()));
        }
        if self.covering {
            let cards = self.cover_cards();
            return if content < cards.len() {
                (self.cover_console(content), place(content, cards.len()))
            } else {
                (String::new(), String::new())
            };
        }
        if self.scraping_pick {
            let intro = match &self.scrape_status {
                ScrapeStatus::Searching => SCRAPE_SEARCHING.to_owned(),
                ScrapeStatus::Found(_) => SCRAPE_INTRO.to_owned(),
                ScrapeStatus::Empty => SCRAPE_EMPTY.to_owned(),
                ScrapeStatus::Failed(detail) => detail.clone(),
            };
            let rows = self.board_rows();
            let at = rows.iter().position(|r| r.row == content);
            return (intro, at.map_or_else(String::new, |i| place(i, rows.len())));
        }
        if self.cropping {
            let rows = self.board_rows();
            let caption = match rows.get(content) {
                Some(r) if content == 0 => format!("{} {BETWEEN} {}", self.read.title, r.value),
                Some(r) => format!("{} {BETWEEN} {} {}", self.read.title, r.label, r.value),
                None => self.read.title.clone(),
            };
            let p = if content < rows.len() { place(content, rows.len()) } else { String::new() };
            return (caption, p);
        }
        if self.tab_drawn() == Some(Tab::Media) {
            return if content < self.read.media.len() {
                (String::new(), place(content, self.read.media.len()))
            } else {
                (String::new(), String::new())
            };
        }
        let rows = self.board_rows();
        let Some(at) = rows.iter().position(|r| r.row == content) else { return (String::new(), String::new()) };
        if self.tab_drawn() == Some(Tab::Cheats) {
            let count = format!("{} {BETWEEN} {}", place(at, rows.len()), crate::cheats::count_words(&self.read.cheats));
            let sentence = if let Some(m) = self.read.cheat_meta.get(content) {
                let mut parts = Vec::new();
                if !m.codec.is_empty() {
                    parts.push(m.codec.clone());
                }
                if !m.code.is_empty() {
                    parts.push(m.code.clone());
                }
                if !m.effect.is_empty() {
                    parts.push(m.effect.clone());
                }
                if !m.not_with.is_empty() {
                    parts.push(format!("Not with: {}", m.not_with));
                }
                if parts.is_empty() { rows[at].sentence.to_owned() } else { parts.join(&format!(" {BETWEEN} ")) }
            } else {
                rows[at].sentence.to_owned()
            };
            return (sentence, count);
        }
        (rows[at].sentence.to_owned(), place(at, rows.len()))
    }

    /// X on an Options row: resets the game's override back to the console's default where one is set.
    pub fn to_default(&self, index: usize) -> Outcome {
        if self.tab_drawn() != Some(Tab::Options) {
            return Outcome::Nothing;
        }
        let Content::Rows(rows) = self.content() else { return Outcome::Nothing };
        match rows.get(index).map(|r| r.key) {
            Some("engine") if self.read.engine.is_some() => Outcome::Changed(Change::Engine(None)),
            Some("profile") if self.read.profile.is_some() => Outcome::Changed(Change::Profile(None)),
            Some(STANDARD) if self.read.standard.is_some() => Outcome::Changed(Change::Standard(None)),
            Some(FACE) if self.read.execution_face.is_some() => Outcome::Changed(Change::Edit("execution_face", None)),
            Some(CROP) if self.read.crop.as_ref().is_some_and(|c| c.own.is_some()) => Outcome::Changed(Change::Crop(None)),
            _ => Outcome::Nothing,
        }
    }

    /// Whether X on the Options row at `index` would reset an override back to the console's default.
    pub fn defaultable(&self, index: usize) -> bool {
        !matches!(self.to_default(index), Outcome::Nothing)
    }

    /// The help as Eclipse's boards word it for the focus (R-20261116-30); none where the program's own is shown.
    pub fn board_help(&self, action: Option<usize>, content: usize) -> Option<Screen> {
        if self.packaging {
            let rows = self.package_rows();
            return match rows.get(content).map(|r| r.key) {
                Some(JOB) if self.job_running() => Some(Screen::GamePagePackageStop),
                Some(JOB) if self.read.package_job.as_ref().is_some_and(|j| j.key == MAKE) => Some(Screen::GamePagePackageMake),
                Some(JOB) => Some(Screen::GamePagePackageCheck),
                _ => Some(Screen::GamePagePackageInfo),
            };
        }
        if self.editing {
            return Some(Screen::GamePageEditText);
        }
        if self.covering {
            return Some(Screen::GamePageCoverArt);
        }
        if self.scraping_pick {
            return Some(Screen::GamePageScrape);
        }
        if self.cropping {
            return Some(if content == 0 { Screen::GamePageCropToggle } else { Screen::GamePageCropEdge });
        }
        let key = action.and_then(|i| self.actions().get(i).map(|a| a.key));
        match (action, key) {
            (Some(_), Some(PLAY)) if self.resume_point().is_none() => Some(Screen::GamePageStart),
            (Some(_), Some(RESUME)) => Some(Screen::GamePageResumeBoard),
            (Some(_), _) => None,
            (None, _) => match self.tab_drawn() {
                Some(Tab::Overview) => Some(if self.resume_point().is_some() { Screen::GamePageResumeBoard } else { Screen::GamePageStart }),
                Some(Tab::States) if self.read.states.is_empty() => Some(Screen::GamePageStart),
                Some(Tab::States) if self.help(None, content) == Screen::GamePageLoad => Some(Screen::GamePageState),
                Some(Tab::Media) if content < self.read.media.len() => Some(Screen::GamePageMedia),
                Some(Tab::Media) => Some(if self.resume_point().is_some() { Screen::GamePageResumeBoard } else { Screen::GamePageStart }),
                Some(Tab::Details) => match self.board_rows().iter().find(|r| r.row == content) {
                    Some(r) if r.opens => Some(Screen::GamePageOpen),
                    Some(_) => Some(Screen::GamePageDetail),
                    None => None,
                },
                Some(Tab::Options) => match self.board_rows().iter().find(|r| r.row == content) {
                    Some(r) if r.steps => Some(Screen::GamePageOption),
                    Some(r) if r.opens => Some(Screen::GamePageOpen),
                    _ => None,
                },
                Some(Tab::Cheats) => {
                    if content == self.read.cheats.len() {
                        Some(if self.read.cheats_master { Screen::GamePageCheatOn } else { Screen::GamePageCheatOff })
                    } else if content == self.read.cheats.len() + 1 {
                        Some(Screen::GamePageOpen)
                    } else {
                        match self.read.cheats.get(content) {
                            Some(c) if c.on => Some(Screen::GamePageCheatOn),
                            Some(_) => Some(Screen::GamePageCheatOff),
                            None => None,
                        }
                    }
                }
                _ => None,
            },
        }
    }

    /// Media Viewer help bar in Eclipse's board words (R-20261116-35).
    pub fn board_viewer_help(&self, viewer: &emusen_esde::scene::Viewer) -> Screen {
        if viewer.reading.is_some() {
            return Screen::GamePageViewerManualBoard;
        }
        let shown: Vec<&Media> = self.read.media.iter().filter(|m| m.kind != MediaKind::Manual).collect();
        if shown.get(viewer.index).is_some_and(|m| m.kind == MediaKind::Taken) {
            return Screen::GamePageViewerBoardDelete;
        }
        if self.viewer_cover(viewer).is_some() {
            return Screen::GamePageViewerBoardCover;
        }
        Screen::GamePageViewerBoard
    }

    /// Media Viewer caption in Eclipse's board format: "<Label> (i of n) · d Month YYYY · W × H".
    pub fn board_caption(&self, viewer: &emusen_esde::scene::Viewer) -> String {
        if let Some(view) = viewer.reading {
            return match viewer.pages {
                0 => "Manual".into(),
                n => format!("Manual {BETWEEN} Page {} of {n}", view.page + 1),
            };
        }
        let items: Vec<(String, &Media, MediaInfo)> = self
            .media_labels()
            .into_iter()
            .zip(self.read.media.iter().enumerate())
            .filter(|(_, (_, m))| m.kind != MediaKind::Manual)
            .map(|(label, (i, m))| (label, m, self.read.media_info.get(i).copied().unwrap_or_default()))
            .collect();
        let Some((label, _, info)) = items.get(viewer.index) else { return String::new() };
        let mut parts = vec![format!("{label} ({})", place(viewer.index, items.len()))];
        if let Some(when) = info.when {
            parts.push(format_date_long(when));
        }
        if info.width > 0 && info.height > 0 {
            parts.push(format!("{} × {}", info.width, info.height));
        }
        parts.join(&format!(" {BETWEEN} "))
    }

    /// Media Viewer footer right count ("2 of 5" or manual page count).
    pub fn board_viewer_place(&self, viewer: &emusen_esde::scene::Viewer) -> String {
        if let Some(view) = viewer.reading {
            return if viewer.pages == 0 { String::new() } else { place(view.page, viewer.pages) };
        }
        let count = self.read.media.iter().filter(|m| m.kind != MediaKind::Manual).count();
        if viewer.index < count { place(viewer.index, count) } else { String::new() }
    }

    /// Y Delete… on a player screenshot inside Eclipse's Media Viewer (R-20261116-35).
    pub fn viewer_delete(&self, viewer: &emusen_esde::scene::Viewer) -> Outcome {
        if viewer.reading.is_some() {
            return Outcome::Nothing;
        }
        let items: Vec<(String, &Media)> = self.media_labels().into_iter().zip(&self.read.media).filter(|(_, m)| m.kind != MediaKind::Manual).collect();
        let Some((label, media)) = items.get(viewer.index) else { return Outcome::Nothing };
        if media.kind != MediaKind::Taken {
            return Outcome::Nothing;
        }
        let sentence = format!("{}'s {label} is deleted. This cannot be undone.", self.read.title);
        Outcome::Ask(ask(&format!("Delete {label}?"), &sentence, "Delete"), Change::DeleteMedia(media.path.clone()))
    }
}
