//! Section rows, actions, state/media tiles, mutations, viewer, and help for `GamePage`.

use super::metadata::{
    ago, ask, delete_when, kind_word, media_word, played, slot_name, CHEATS_WORD, HEART_OFF, HEART_ON, NEVER_PLAYED,
};
use super::{
    package_words, place, Action, Change, Choice, Content, CoverChoice, Detail, GamePage, Media, MediaKind, Outcome,
    Package, Read, Row, Section, Slot, State, Tile, CHEAT, CHEATS, CONSOLES, COVER, COVER_UNREAD, CROP, DETAILS, DISC,
    EDIT, EXCLUDE_SCRAPER, FACE, FAVOURITE, FOLDER, HIDE, JOB, MAKE, NORTH, NO_DESCRIPTION, OVERSCAN, PACKAGE,
    PACKAGED, PKG_CHECKSUM, PKG_IDENTITY, PKG_ISOLATION, PKG_LAYERS, PKG_SOURCE, PLAY, RESUME, RESUME_ACTION, SCRAPE,
    SECTIONS, SHADER, SOUTH, STANDARD,
};
use crate::help::Screen;
use crate::words::BETWEEN;

impl GamePage {
    pub fn new(read: Read, now: i64) -> GamePage {
        GamePage { read, now, ..GamePage::default() }
    }

    /// A new read of the same game, the section and Resume's state kept where they still stand; Cheats gives way to Options where the game has none to show.
    pub fn reread(&mut self, read: Read) {
        self.resume_at = self.resume_at.min(read.states.len().saturating_sub(1));
        self.cheating &= !read.cheats.is_empty();
        self.covering &= !read.covers.is_empty();
        self.read = read;
    }

    pub fn shown(&self) -> Section {
        SECTIONS[self.section.min(SECTIONS.len() - 1)]
    }

    /// The facts line: console · year · developer · publisher · time played · last played (§4 screen 3).
    pub fn facts(&self) -> String {
        let r = &self.read;
        let mut parts = vec![r.console.clone()];
        parts.extend([&r.year, &r.developer].into_iter().filter(|p| !p.is_empty()).cloned());
        if !r.publisher.is_empty() && r.publisher != r.developer {
            parts.push(r.publisher.clone());
        }
        if r.played_seconds >= 60 {
            parts.push(played(r.played_seconds));
        }
        parts.push(match r.last_played {
            Some(at) => format!("Last played {}", ago(at, self.now).to_lowercase()),
            None => NEVER_PLAYED.into(),
        });
        parts.join(&format!(" {BETWEEN} "))
    }

    /// The strip's names, States with its count where it has any; a reader hears the count, the strip draws the name.
    pub fn sections(&self) -> Vec<String> {
        SECTIONS.iter().map(|s| s.name().to_owned()).collect()
    }

    /// The page opened at a part of it by a door: `cheats` is Options' Cheats; anything else the page's start.
    pub fn open_at(&mut self, part: &str) {
        if part == CHEATS {
            self.section = SECTIONS.iter().position(|s| *s == Section::Options).unwrap_or(0);
            self.cheating = true;
        }
    }

    pub fn choose_section(&mut self, index: usize) {
        self.section = index.min(SECTIONS.len() - 1);
        self.editing = false;
        self.cheating = false;
        self.cropping = false;
        self.custom = false;
        self.packaging = false;
        self.covering = false;
        self.scraping_pick = false;
    }

    /// B on the page leaves any open deeper page back to its tab; else leaves the page.
    pub fn back(&mut self) -> bool {
        self.custom = false;
        let deeper = [&mut self.editing, &mut self.cheating, &mut self.cropping, &mut self.packaging, &mut self.covering, &mut self.scraping_pick];
        deeper.into_iter().fold(false, |went, d| std::mem::replace(d, false) | went)
    }

    fn state_words(&self, s: &State) -> String {
        format!("{} {BETWEEN} {}", slot_name(s.slot), ago(s.when, self.now).to_lowercase())
    }

    pub fn actions(&self) -> Vec<Action> {
        let mut out = vec![Action { key: PLAY, label: "Play", value: String::new(), button: SOUTH, filled: true, stepped: false, step_left: false, step_right: false }];
        let states = &self.read.states;
        if let Some(s) = states.get(self.resume_at.min(states.len().saturating_sub(1))) {
            let many = states.len() > 1;
            out.push(Action {
                key: RESUME,
                label: "Resume",
                value: self.state_words(s),
                button: -1,
                filled: false,
                stepped: many,
                step_left: many && self.resume_at > 0,
                step_right: many && self.resume_at + 1 < states.len(),
            });
        }
        let heart = if self.read.favourite { HEART_ON } else { HEART_OFF };
        out.push(Action { key: FAVOURITE, label: "Favourite", value: heart.into(), button: NORTH, filled: false, stepped: false, step_left: false, step_right: false });
        out
    }

    /// A on an action.
    pub fn act(&self, index: usize) -> Outcome {
        match self.actions().get(index).map(|a| a.key) {
            Some(PLAY) => Outcome::Play(None),
            Some(RESUME) => Outcome::Play(self.read.states.get(self.resume_at).map(|s| s.path.clone())),
            Some(FAVOURITE) => Outcome::Changed(Change::Favourite),
            _ => Outcome::Nothing,
        }
    }

    /// Activates an Eclipse pill by its placed action index, routing `RESUME_ACTION` directly to the resume point.
    pub fn act_pill(&self, index: i32) -> Outcome {
        if index == RESUME_ACTION {
            return Outcome::Play(self.resume_point().map(|s| s.path.clone()));
        }
        self.act(index.max(0) as usize)
    }

    /// Maps an Eclipse pill focus index (including `RESUME_ACTION`) back to `actions()` index.
    pub fn action_index_of(&self, action: i32) -> Option<usize> {
        if action == RESUME_ACTION {
            return self.actions().iter().position(|a| a.key == RESUME);
        }
        usize::try_from(action).ok()
    }

    /// Left or Right on an action: Resume steps its state while it can, and says whether it did; past either end the focus moves on, so every action is reached (LunaP's `MoveInActions`).
    pub fn step_action(&mut self, index: usize, by: i32) -> bool {
        let Some(a) = self.actions().get(index).cloned() else { return false };
        if !(a.key == RESUME && ((by < 0 && a.step_left) || (by > 0 && a.step_right))) {
            return false;
        }
        self.resume_at = (self.resume_at as i64 + i64::from(by.signum())) as usize;
        true
    }

    pub fn content(&self) -> Content {
        match self.shown() {
            Section::Overview => {
                let r = &self.read;
                let words = if r.description.is_empty() { NO_DESCRIPTION.to_owned() } else { r.description.clone() };
                let picture = if r.screenshot.is_empty() { r.hero.clone() } else { r.screenshot.clone() };
                Content::Text { words, picture }
            }
            Section::States => Content::Tiles(self.state_tiles()),
            Section::Options if self.cheating => Content::Rows(self.cheat_rows()),
            Section::Options if self.cropping => Content::Rows(self.crop_rows()),
            Section::Options if self.packaging => Content::Rows(self.package_rows()),
            Section::Options => Content::Rows(self.option_rows()),
            Section::Media => Content::Tiles(self.media_tiles()),
            Section::Details if self.editing => Content::Rows(self.edit_rows()),
            Section::Details if self.covering => Content::Tiles(self.cover_tiles()),
            Section::Details => Content::Rows(self.detail_rows()),
        }
    }

    /// Slots 1 to 8, the automatic state after the last slot in use, before the empty ones, as the design draws it.
    pub(super) fn state_tiles(&self) -> Vec<Tile> {
        let states = &self.read.states;
        let resumed = states.get(self.resume_at).map(|s| s.path.as_str());
        let tile = |s: &State, line: String| Tile {
            key: s.path.clone(),
            label: slot_name(s.slot),
            line,
            picture: s.picture.clone(),
            marked: Some(s.path.as_str()) == resumed,
        };
        let of = |slot: Slot| states.iter().find(|s| s.slot == slot);
        let last_used = (1..=crate::pause::SLOTS).filter(|n| of(Slot::Number(*n)).is_some()).max().unwrap_or(1);
        let mut out = Vec::new();
        for n in 1..=crate::pause::SLOTS {
            match of(Slot::Number(n)) {
                Some(s) => out.push(tile(s, ago(s.when, self.now))),
                None => out.push(Tile { key: format!("empty.{n}"), label: format!("Slot {n}"), line: "Empty".into(), picture: String::new(), marked: false }),
            }
            if n == last_used {
                if let Some(auto) = of(Slot::Auto) {
                    out.push(tile(auto, format!("Where you left off {BETWEEN} {}", ago(auto.when, self.now))));
                }
            }
        }
        out
    }

    /// Each picture's, clip's and manual's words, in the media's order: the player's screenshots numbered.
    pub fn media_labels(&self) -> Vec<String> {
        let mut taken = 0;
        let mut label = |k: MediaKind| match k {
            MediaKind::Taken => {
                taken += 1;
                format!("{} {taken}", media_word(k))
            }
            other => media_word(other).into(),
        };
        self.read.media.iter().map(|m| label(m.kind)).collect()
    }

    pub fn media_tiles(&self) -> Vec<Tile> {
        let r = &self.read;
        // A clip's tile shows the hero, a manual's the cover.
        let picture = |m: &Media| match m.kind {
            MediaKind::Clip => r.hero.clone(),
            MediaKind::Manual if !r.cover.is_empty() => r.cover.clone(),
            MediaKind::Manual => r.hero.clone(),
            _ => m.path.clone(),
        };
        r.media.iter().zip(self.media_labels()).map(|(m, label)| Tile { key: m.path.clone(), label, line: String::new(), picture: picture(m), marked: false }).collect()
    }

    fn text_of(choices: &[Choice], value: &Option<String>) -> String {
        choices.iter().find(|c| &c.value == value).or(choices.first()).map(|c| c.text.clone()).unwrap_or_default()
    }

    pub fn option_rows(&self) -> Vec<Row> {
        let r = &self.read;
        let mut rows = Vec::new();
        if !r.engines.is_empty() {
            rows.push(Row {
                key: "engine",
                label: "Engine".into(),
                value: Self::text_of(&r.engines, &r.engine),
                steps: r.engines.len() > 1,
                opens: false,
                sentence: "The engine this game runs on; the console's own unless one is chosen here. Cores lists them all.",
            });
        }
        if let Some(profiles) = &r.profiles {
            rows.push(Row {
                key: "profile",
                label: "Controller profile".into(),
                value: Self::text_of(profiles, &r.profile),
                steps: true,
                opens: false,
                sentence: "The bindings this game starts with; the console's profile unless one is chosen here. Settings ▸ Controllers ▸ Profiles makes them.",
            });
        }
        if let Some(crop) = &r.crop {
            rows.push(Row {
                key: CROP,
                label: "Display crop".into(),
                value: if crop.own.is_some() { "This game's" } else { CONSOLES }.into(),
                steps: false,
                opens: true,
                sentence: "How much of the picture's edge is cut away for this game.",
            });
        }
        if let Some(standards) = &r.standards {
            rows.push(Row {
                key: STANDARD,
                label: "Television standard".into(),
                value: Self::text_of(standards, &r.standard),
                steps: true,
                opens: false,
                sentence: "The television the picture is drawn for: the game's own, NTSC or PAL.",
            });
        }
        if !r.execution_faces.is_empty() {
            rows.push(Row {
                key: FACE,
                label: "Execution Face".into(),
                value: Self::text_of(&r.execution_faces, &r.execution_face),
                steps: r.execution_faces.len() > 1,
                opens: false,
                sentence: "Choose the core execution face (Cycle-accurate or Byte-fast) for this game.",
            });
        }
        if !r.active_shader.is_empty() {
            rows.push(Row {
                key: SHADER,
                label: "Active Shader".into(),
                value: r.active_shader.clone(),
                steps: false,
                opens: true,
                sentence: "Display shader preset active for this game. Opens Shaders to change or tune it.",
            });
        }
        if r.disc_count > 1 {
            let active = r.active_disc.clamp(1, r.disc_count);
            rows.push(Row {
                key: DISC,
                label: "Active Boot Disc".into(),
                value: format!("Disc {active} of {}", r.disc_count),
                steps: true,
                opens: false,
                sentence: "Multi-disc game: choose which disc boots when starting fresh.",
            });
        }
        if !r.cheats.is_empty() {
            rows.push(Row {
                key: CHEATS,
                label: CHEATS_WORD.into(),
                value: crate::cheats::count_words(&r.cheats),
                steps: false,
                opens: true,
                sentence: "The game's cheats, on or off; the same switches the Pause Card shows.",
            });
        }
        if r.package_job.is_some() {
            let package = package_words(r.package, r.layers);
            rows.push(Row { key: PACKAGE, label: "Package".into(), value: package, steps: false, opens: true, sentence: "The game's package and its layers, from Packages." });
        }
        rows
    }

    /// Display crop's rows: the game's crop, stepped through Settings' overscan choices, and a crop of the player's own's four edges (display.rs `EDGES`).
    fn crop_rows(&self) -> Vec<Row> {
        let Some(crop) = &self.read.crop else { return Vec::new() };
        let mut rows = vec![Row { key: OVERSCAN, label: crop.label.clone(), value: crop.words(self.custom), steps: true, opens: false, sentence: "" }];
        if crop.is_custom(self.custom) {
            let mut own = crop.own.unwrap_or_default();
            for e in crate::display::EDGES {
                let value = crate::display::edge_words(*e.of(&mut own) * 100.0);
                rows.push(Row { key: e.key, label: e.label.into(), value, steps: true, opens: false, sentence: e.hint });
            }
        }
        rows
    }

    /// Package's rows: what the package is, its job, and rich package metadata/isolation details when available.
    pub(super) fn package_rows(&self) -> Vec<Row> {
        let r = &self.read;
        let mut rows = vec![Row { key: PACKAGED, label: "Package".into(), value: package_words(r.package, r.layers), steps: false, opens: false, sentence: "Package mode and active soft-patch layer count." }];
        if let Some(job) = &r.package_job {
            let label = if job.key == MAKE { "Make Package" } else { "Check Package" };
            let value = match &self.job {
                Some((key, running, run)) if *key == job.key => crate::tools::jobs::state_words(*running, Some(run)).words,
                _ => "…".into(),
            };
            rows.push(Row { key: JOB, label: label.into(), value, steps: false, opens: false, sentence: "Creates or verifies this game's package manifest and hashes." });
        }
        if !r.rom_path.is_empty() {
            let file_name = std::path::Path::new(&r.rom_path).file_name().and_then(|n| n.to_str()).unwrap_or(&r.rom_path);
            rows.push(Row { key: PKG_SOURCE, label: "Source ROM (Read-Only)".into(), value: file_name.to_owned(), steps: false, opens: false, sentence: "Original ROM stays unmodified on disk; patches layer on top at launch." });
        }
        if !r.rom_crc32.is_empty() {
            let status = if r.chd_verified { format!("{} {BETWEEN} Verified", r.rom_crc32) } else { r.rom_crc32.clone() };
            rows.push(Row { key: PKG_CHECKSUM, label: "Base Checksum".into(), value: status, steps: false, opens: false, sentence: "Checksum of the base ROM image used to match soft patches." });
        }
        if !r.package_identity.is_empty() {
            let shown = if r.package_identity.eq_ignore_ascii_case("patched") { "Patched" } else { "Base ROM" };
            rows.push(Row { key: PKG_IDENTITY, label: "Scraper Identity".into(), value: shown.into(), steps: true, opens: false, sentence: "Whether scraping identifies this package by its base ROM or patched output." });
        }
        if !r.save_isolation.is_empty() {
            rows.push(Row { key: PKG_ISOLATION, label: "Save Isolation Path".into(), value: r.save_isolation.clone(), steps: false, opens: false, sentence: "Isolated save-state and SRAM key derived from active soft-patch layers." });
        }
        if r.package != Package::None && !r.rom_path.is_empty() {
            let layers = match r.layers {
                0 => "None".into(),
                1 => "1 active layer".into(),
                n => format!("{n} active layers"),
            };
            rows.push(Row { key: PKG_LAYERS, label: "Soft-Patch Layers".into(), value: layers, steps: false, opens: false, sentence: "IPS, BPS, or UPS patches applied in memory without modifying the ROM." });
        }
        rows
    }

    /// Whether the package's job is running.
    pub fn job_running(&self) -> bool {
        self.job.as_ref().is_some_and(|(_, running, _)| *running)
    }

    /// Cheats' rows: each of the game's cheats, a switch.
    fn cheat_rows(&self) -> Vec<Row> {
        let row = |c: &crate::cheats::Switch| Row {
            key: CHEAT,
            label: c.description.clone(),
            value: crate::cheats::on_words(c.on).into(),
            steps: true,
            opens: false,
            sentence: "",
        };
        self.read.cheats.iter().map(row).collect()
    }

    /// Whether this page's scrape is going.
    pub fn running(&self) -> bool {
        self.run.as_ref().is_some_and(|(going, _)| *going)
    }

    /// A on a row: Hide from Library asks first; any other row is its door.
    pub fn choose_row(&self, index: usize) -> Outcome {
        if self.cheating {
            let n = self.read.cheats.len();
            if index == n {
                return Outcome::Changed(Change::CheatsMaster(!self.read.cheats_master));
            }
            if index == n + 1 {
                return Outcome::OpenTool(crate::help::ALL_CHEATS);
            }
            return self.switch(index);
        }
        let rows = if self.shown() == Section::Details && !self.editing && !self.covering {
            self.detail_rows_for(true)
        } else {
            match self.content() {
                Content::Rows(rows) => rows,
                _ => return Outcome::Nothing,
            }
        };
        match rows.get(index) {
            Some(row) if row.key == HIDE && self.shown() == Section::Details => {
                let sentence = "It leaves every library view until Settings lists hidden games again. Its file is not touched.";
                Outcome::Ask(ask(&format!("Hide {}?", self.read.title), sentence, "Hide"), Change::Hide)
            }
            Some(row) if self.editing => {
                let start = self.read.details.iter().find(|d| d.field == row.key).map(|d| d.value.clone()).unwrap_or_default();
                Outcome::Type { field: row.key, title: format!("{} › {}", self.read.title, row.label), start }
            }
            Some(row) if row.key == SCRAPE && self.running() => {
                Outcome::Stop(crate::scrape_run::stop_question())
            }
            // Another run going (the Scraper tool's) holds Scrape This Game until it ends.
            Some(row) if row.key == SCRAPE && self.read.scraping => Outcome::Nothing,
            Some(row) if row.key == SCRAPE => Outcome::Scrape,
            Some(row) if row.key == FOLDER => Outcome::OpenFolder,
            Some(row) if row.key == EDIT => Outcome::Edit,
            Some(row) if row.key == EXCLUDE_SCRAPER => {
                let next = if self.read.nomultiscrape { "0" } else { crate::edits::YES };
                Outcome::Changed(Change::Edit(EXCLUDE_SCRAPER, Some(next.to_owned())))
            }
            Some(row) if row.key == COVER => match &self.read.covers_unread {
                Some(why) => Outcome::Said(format!("{COVER_UNREAD}: {why}")),
                None => Outcome::CoverArt,
            },
            Some(row) if row.key == SHADER => Outcome::OpenTool("shaders"),
            Some(row) if row.key == PKG_IDENTITY => {
                let next = if self.read.package_identity.eq_ignore_ascii_case("patched") { "base" } else { "patched" };
                Outcome::Changed(Change::Edit("package_identity", Some(next.to_owned())))
            }
            Some(row) if row.key == CHEATS => Outcome::Cheats,
            Some(row) if row.key == CHEAT => self.switch(index),
            Some(row) if row.key == CROP => Outcome::Crop,
            Some(row) if row.key == PACKAGE => Outcome::Package,
            Some(row) if row.key == JOB && self.job_running() => Outcome::StopJob,
            Some(row) if row.key == JOB => self.read.package_job.clone().map_or(Outcome::Nothing, Outcome::Job),
            _ => Outcome::Nothing,
        }
    }

    /// X on a state's tile: deleting it asks first, naming the state and when it was saved (Mistress's `DeleteStateAsync`).
    pub fn delete(&self, index: usize) -> Outcome {
        self.delete_for(index, false, &|_| String::new())
    }

    /// X on a state's tile, selecting Eclipse board #14's wording and preview thumbnail when `eclipse` is true.
    pub fn delete_for(&self, index: usize, eclipse: bool, when: &dyn Fn(i64) -> String) -> Outcome {
        let Content::Tiles(tiles) = self.content() else { return Outcome::Nothing };
        if self.shown() != Section::States {
            return Outcome::Nothing;
        }
        let Some(state) = tiles.get(index).and_then(|t| self.read.states.iter().find(|s| s.path == t.key)) else { return Outcome::Nothing };
        let slot = slot_name(state.slot);
        let mut q = if eclipse {
            let sentence = format!("Saved {}. The state and its picture go. Your in-game saves stay.", when(state.when));
            let mut q = ask(&format!("Delete {slot}?"), &sentence, "Delete");
            q.choices[0] = "Keep it".into();
            q
        } else {
            let sentence = format!("{}'s {slot}, saved {}, is deleted. This cannot be undone.", self.read.title, ago(state.when, self.now).to_lowercase());
            ask(&format!("Delete {slot}?"), &sentence, "Delete")
        };
        q.picture = state.picture.clone();
        Outcome::Ask(q, Change::DeleteState(state.path.clone()))
    }

    /// X on a state's tile formatted in the machine's zone and short clock form.
    pub fn delete_for_now(&self, index: usize, eclipse: bool) -> Outcome {
        let now = self.now;
        let when = |at: i64| delete_when(crate::clock::local_day(at, 0), crate::clock::local_day(now, 0), crate::clock::local_day(now, 1), &crate::clock::short_time(at));
        self.delete_for(index, eclipse, &when)
    }

    /// A change saved, taken into the page's facts at once, so the next step steps from it rather than from the facts read before it; the read that follows the save confirms them (EmuSen_Qt.md §7.8).
    pub fn changed(&mut self, change: &Change) {
        let r = &mut self.read;
        match change {
            Change::Favourite => r.favourite = !r.favourite,
            Change::Engine(v) => r.engine = v.clone(),
            Change::Profile(v) => r.profile = v.clone(),
            Change::Standard(v) => r.standard = v.clone(),
            Change::Edit(field, value) => {
                match *field {
                    EXCLUDE_SCRAPER => r.nomultiscrape = value.as_deref() == Some(crate::edits::YES),
                    "execution_face" => r.execution_face = value.clone(),
                    "active_disc" => {
                        if let Some(d) = value.as_deref().and_then(|s| s.parse::<usize>().ok()) {
                            r.active_disc = d.clamp(1, r.disc_count.max(1));
                        }
                    }
                    "package_identity" => r.package_identity = value.clone().unwrap_or_default(),
                    _ => {}
                }
                for list in [&mut r.details, &mut r.all_details] {
                    if let Some(d) = list.iter_mut().find(|d| d.field == *field) {
                        d.edited = value.is_some();
                        if let Some(v) = value {
                            d.value = v.clone();
                        }
                    } else if let Some(v) = value {
                        list.push(Detail { field, value: v.clone(), edited: true });
                    }
                }
            }
            Change::Cheat(index, on) => {
                if let Some(c) = r.cheats.get_mut(*index) {
                    c.on = *on;
                }
            }
            Change::CheatsMaster(on) => r.cheats_master = *on,
            Change::Crop(v) => {
                if let Some(crop) = r.crop.as_mut() {
                    crop.own = *v;
                }
            }
            // Any choice ends a borrowed cover, so its card goes.
            Change::Cover(v) => {
                r.cover_in_use = v.clone().map_or(CoverChoice::Found, CoverChoice::Own);
                r.covers.retain(|c| !matches!(c.choice, CoverChoice::Borrowed(_)));
            }
            Change::DeleteMedia(path) => {
                if let Some(at) = r.media.iter().position(|m| m.path == *path) {
                    r.media.remove(at);
                    if at < r.media_info.len() {
                        r.media_info.remove(at);
                    }
                }
            }
            Change::DeleteState(_) | Change::Hide | Change::ClearScraped => {}
        }
    }

    /// Left or Right on a row: the engine, the profile, face, disc or standard stepped, wrapping, and saved.
    pub fn step_row(&mut self, index: usize, by: i32) -> Outcome {
        if self.cheating {
            if index == self.read.cheats.len() {
                return Outcome::Changed(Change::CheatsMaster(!self.read.cheats_master));
            }
            return self.switch(index);
        }
        let rows = if self.shown() == Section::Details && !self.editing && !self.covering {
            self.detail_rows_for(true)
        } else {
            match self.content() {
                Content::Rows(rows) => rows,
                _ => return Outcome::Nothing,
            }
        };
        let step = |choices: &[Choice], value: &Option<String>| {
            let at = choices.iter().position(|c| &c.value == value).unwrap_or(0) as i64;
            let n = choices.len() as i64;
            choices[(at + i64::from(by.signum())).rem_euclid(n) as usize].value.clone()
        };
        match rows.get(index).filter(|r| r.steps).map(|r| r.key) {
            Some("engine") => Outcome::Changed(Change::Engine(step(&self.read.engines, &self.read.engine))),
            Some("profile") => match &self.read.profiles {
                Some(p) => Outcome::Changed(Change::Profile(step(p, &self.read.profile))),
                None => Outcome::Nothing,
            },
            Some(FACE) if self.read.execution_faces.len() > 1 => {
                Outcome::Changed(Change::Edit("execution_face", step(&self.read.execution_faces, &self.read.execution_face)))
            }
            Some(DISC) if self.read.disc_count > 1 => {
                let n = self.read.disc_count as i64;
                let cur = self.read.active_disc.clamp(1, self.read.disc_count) as i64 - 1;
                let next = (cur + i64::from(by.signum())).rem_euclid(n) as usize + 1;
                Outcome::Changed(Change::Edit("active_disc", Some(next.to_string())))
            }
            Some(EXCLUDE_SCRAPER) => {
                let next = if self.read.nomultiscrape { "0" } else { crate::edits::YES };
                Outcome::Changed(Change::Edit(EXCLUDE_SCRAPER, Some(next.to_owned())))
            }
            Some(PKG_IDENTITY) => {
                let next = if self.read.package_identity.eq_ignore_ascii_case("patched") { "base" } else { "patched" };
                Outcome::Changed(Change::Edit("package_identity", Some(next.to_owned())))
            }
            Some(CHEAT) => self.switch(index),
            Some(OVERSCAN) => match &self.read.crop {
                Some(c) => {
                    let (next, custom) = c.stepped(by, self.custom);
                    self.custom = custom;
                    Outcome::Changed(Change::Crop(next))
                }
                None => Outcome::Nothing,
            },
            Some(key) if self.cropping => match (&self.read.crop, crate::display::Edge::by_key(key)) {
                (Some(c), Some(edge)) => Outcome::Changed(Change::Crop(Some(c.edge_stepped(edge, by)))),
                _ => Outcome::Nothing,
            },
            Some(STANDARD) => match &self.read.standards {
                Some(s) => Outcome::Changed(Change::Standard(step(s, &self.read.standard))),
                None => Outcome::Nothing,
            },
            _ => Outcome::Nothing,
        }
    }

    /// A cheat turned the other way and saved to its list.
    fn switch(&self, index: usize) -> Outcome {
        match self.read.cheats.get(index) {
            Some(c) if self.cheating => Outcome::Changed(Change::Cheat(index, !c.on)),
            _ => Outcome::Nothing,
        }
    }

    /// Y on Edit Details' row: the detail goes back to what was scraped, where the player's edit holds it.
    pub fn reset(&self, index: usize) -> Outcome {
        if !self.editing {
            return Outcome::Nothing;
        }
        match DETAILS.get(index).and_then(|(field, _)| self.read.details.iter().find(|d| d.field == *field)) {
            Some(d) if d.edited => Outcome::Changed(Change::Edit(d.field, None)),
            _ => Outcome::Nothing,
        }
    }

    /// The media viewer on the Media section's tile at `index`: ES-DE's, its items the pictures and clips in the page's order and its manual the game's PDF, opened on the manual where that tile was chosen.
    pub fn viewer(&self, index: usize) -> Option<emusen_esde::scene::Viewer> {
        use emusen_esde::scene::{viewer::Entry, ManualView, Viewer};
        let chosen = self.read.media.get(index)?;
        let shown: Vec<&Media> = self.read.media.iter().filter(|m| m.kind != MediaKind::Manual).collect();
        let entries = shown.iter().map(|m| Entry { kind: kind_word(m.kind).to_owned(), source: m.path.clone() }).collect();
        let manual = self.read.media.iter().find(|m| m.kind == MediaKind::Manual).map(|m| m.path.clone());
        let at = shown.iter().position(|m| m.path == chosen.path).unwrap_or(0);
        let reading = (chosen.kind == MediaKind::Manual).then(ManualView::default);
        Some(Viewer { entries, index: at, manual, reading, pages: 0 })
    }

    /// The viewer's caption: what is shown and where it stands among the media, or the manual's page.
    pub fn caption(&self, viewer: &emusen_esde::scene::Viewer) -> String {
        if let Some(view) = viewer.reading {
            return match viewer.pages {
                0 => "Manual".into(),
                n => format!("Manual {BETWEEN} Page {} of {n}", view.page + 1),
            };
        }
        let labels: Vec<(String, &Media)> = self.media_labels().into_iter().zip(&self.read.media).filter(|(_, m)| m.kind != MediaKind::Manual).collect();
        match labels.get(viewer.index) {
            Some((label, _)) => format!("{label} {BETWEEN} {}", place(viewer.index, labels.len())),
            None => String::new(),
        }
    }

    /// A on a tile: a state loads, a picture opens the viewer.
    pub fn choose_tile(&self, index: usize) -> Outcome {
        if self.covering {
            return self.choose_cover(index);
        }
        match (self.shown(), self.content()) {
            (Section::States, Content::Tiles(tiles)) => match tiles.get(index) {
                Some(t) if !t.key.starts_with("empty.") => Outcome::Play(Some(t.key.clone())),
                _ => Outcome::Nothing,
            },
            (Section::Media, Content::Tiles(tiles)) if index < tiles.len() => Outcome::View(index),
            _ => Outcome::Nothing,
        }
    }

    /// The help bar for what is focused: an action by its index, else the content's row or tile.
    pub fn help(&self, action: Option<usize>, content: usize) -> Screen {
        if let Some(i) = action {
            return match self.actions().get(i) {
                Some(a) if a.key == RESUME && a.stepped => Screen::GamePageResumeSlots,
                Some(a) if a.key == RESUME => Screen::GamePageResume,
                Some(a) if a.key == FAVOURITE => Screen::GamePageFavourite,
                _ => Screen::GamePage,
            };
        }
        match self.content() {
            Content::Tiles(_) if self.covering => Screen::GamePageCoverArt,
            Content::Tiles(tiles) if self.shown() == Section::States => match tiles.get(content) {
                Some(t) if !t.key.starts_with("empty.") => Screen::GamePageLoad,
                _ => Screen::GamePageNone,
            },
            Content::Tiles(_) => Screen::GamePageView,
            Content::Rows(rows) => match rows.get(content) {
                Some(_) if self.editing => Screen::GamePageEdit,
                Some(r) if r.steps => Screen::GamePageValue,
                Some(_) if self.shown() == Section::Options => Screen::GamePageChange,
                Some(_) => Screen::GamePageChoose,
                None => Screen::GamePageNone,
            },
            Content::Text { .. } => Screen::GamePage,
        }
    }

    /// What a reader hears for the States tab: "States, 4".
    pub fn states_heard(&self) -> String {
        match self.read.states.len() {
            0 => "States".into(),
            n => format!("States, {n}"),
        }
    }
}
