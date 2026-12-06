use super::*;

impl SettingsView {
    pub fn new() -> SettingsView {
        let description = serde_json::from_str(DESCRIPTION).expect("the settings screen's description is JSON");
        SettingsView {
            description,
            read: Read::default(),
            section: 0,
            pages: Vec::new(),
            facts: Value::Null,
            chosen_card: None,
            target_card: None,
            said: String::new(),
            seats: Default::default(),
            chooser: None,
            held: Vec::new(),
            pushes: Vec::new(),
            keys_held: Vec::new(),
            stepped_console: None,
            binding: None,
            listening: None,
            from_card: false,
            card: Default::default(),
            in_card_scope: false,
            consoles_with_games: false,
            consoles_maker: "All".to_owned(),
            sound_test_cue_count: 0,
            sound_test_cue_notice: String::new(),
            saves_system_filter: "all".to_owned(),
            saves_workbench_open: false,
            saves_workbench_console: String::new(),
            saves_workbench_medium: String::new(),
            saves_confirm_action: String::new(),
            hotkey_chords: crate::settings_controllers::default_hotkey_chords(),
            last_rumble_test: String::new(),
            themed_settings: false,
            eclipse: true,
            param_search: String::new(),
            themes: None,
            theme_kind: crate::themes::Kind::EmuSen,
            scrape: crate::settings_scrape::ScrapeState::default(),
            focused_row: 0,
            pad_scroll: [0, 0],
            header_focus: -1,
        }
    }

    /// A member of the description by its path.
    pub(crate) fn description_at(&self, path: &[&str]) -> &Value {
        path.iter().fold(&self.description, |v, k| &v[*k])
    }

    pub(crate) fn word(&self, name: &str) -> String {
        self.description["words"][name].as_str().unwrap_or_default().to_owned()
    }

    pub fn sections(&self) -> Vec<String> {
        self.description["sections"].as_array().map(|s| s.iter().map(|s| text_of(&s["name"])).collect()).unwrap_or_default()
    }

    /// The screen's title when opened.
    pub fn title(&self) -> String {
        crate::words::SETTINGS_TITLE.to_owned()
    }

    /// The page's heading: the innermost page's name, else the section's.
    pub fn heading(&self) -> String {
        self.trail().last().cloned().or_else(|| self.sections().get(self.section).cloned()).unwrap_or_default()
    }

    /// Each section's id in the description, in the sections' order, by which a theme picks a section's picture.
    pub fn section_keys(&self) -> Vec<String> {
        self.description["sections"].as_array().map(|s| s.iter().map(|s| text_of(&s["id"])).collect()).unwrap_or_default()
    }

    /// The pages' trail: empty on a section, else the section's name and each page's. The trail's line over a page's heading: every level above the page, joined as the boards join them; empty on a section (R-20261123-39).
    pub fn trail_line(&self) -> String {
        let trail = self.trail();
        trail[..trail.len().saturating_sub(1)].join(crate::words::TRAIL_BETWEEN)
    }

    pub fn trail(&self) -> Vec<String> {
        if self.pages.is_empty() {
            return Vec::new();
        }
        let mut trail = vec![self.sections().get(self.section).cloned().unwrap_or_default()];
        trail.extend(self.pages.iter().map(|(_, label, _)| label.clone()));
        trail
    }

    /// The help bar the page shown takes.
    pub fn help(&self) -> crate::help::Screen {
        use crate::help::Screen;
        if let Some(screen) = self.controller_help() {
            return screen;
        }
        if let Some(screen) = self.themes_help(self.focused_row) {
            return screen;
        }
        match self.page() {
            None => Screen::Settings,
            Some(Page::Console(_)) if self.pages.len() == 1 => Screen::SettingsConsole,
            Some(Page::Engine(_) | Page::Shaders(_) | Page::Output) => Screen::SettingsChoices,
            Some(_) => Screen::SettingsPage,
        }
    }

    /// The page open innermost, if any.
    pub fn page(&self) -> Option<&Page> {
        self.pages.last().map(|(p, _, _)| p)
    }

    pub fn page_open(&self) -> bool {
        !self.pages.is_empty()
    }

    /// The section chosen, its pages closed.
    pub fn choose_section(&mut self, section: usize) {
        self.section = section.min(self.sections().len().saturating_sub(1));
        self.pages.clear();
        self.binding = None;
        self.listening = None;
        self.from_card = false;
        self.consoles_with_games = false;
        self.consoles_maker = "All".to_owned();
        self.saves_workbench_open = false;
        self.saves_confirm_action.clear();
        self.param_search.clear();
        self.focused_row = 0;
    }

    /// Resets Consoles' has-games and maker filters when leaving the section or closing Settings.
    pub fn reset_consoles_filter(&mut self) {
        self.consoles_with_games = false;
        self.consoles_maker = "All".to_owned();
    }

    /// Manufacturer group for a console (`"Nintendo"`, `"Sony"`, `"Sega"`, or `"Other"`).
    pub fn console_maker(console: &Console) -> &'static str {
        let lower = console.name.to_ascii_lowercase();
        let sys = console.systems.first().map(|s| s.to_ascii_lowercase()).unwrap_or_default();
        if lower.contains("nintendo") || lower.contains("game boy") || lower.contains("famicom") || matches!(sys.as_str(), "nes" | "snes" | "gb" | "gbc" | "gba" | "n64" | "nds" | "gc") {
            "Nintendo"
        } else if lower.contains("playstation") || lower.contains("psp") || matches!(sys.as_str(), "psx" | "ps1" | "ps2" | "psp") {
            "Sony"
        } else if lower.contains("sega") || lower.contains("genesis") || lower.contains("mega drive") || lower.contains("master system") || lower.contains("saturn") || lower.contains("dreamcast") || lower.contains("game gear") || lower.contains("sg-1000") || matches!(sys.as_str(), "md" | "genesis" | "sms" | "gg" | "mcd" | "segacd" | "32x" | "saturn" | "dc" | "dreamcast" | "sg1000") {
            "Sega"
        } else {
            "Other"
        }
    }

    /// Active maker filter on Consoles (`"All"`, `"Nintendo"`, `"Sony"`, `"Sega"`).
    pub fn consoles_maker(&self) -> &str {
        &self.consoles_maker
    }

    /// Sets Consoles' maker filter (`"All"`, `"Nintendo"`, `"Sony"`, `"Sega"`).
    pub fn set_consoles_maker(&mut self, maker: &str) -> bool {
        let normalized = match maker {
            "Nintendo" | "Sony" | "Sega" => maker,
            _ => "All",
        };
        if self.consoles_maker == normalized {
            return false;
        }
        self.consoles_maker = normalized.to_owned();
        true
    }

    /// Whether Consoles' list is currently narrowed to consoles holding at least one game.
    pub fn consoles_with_games(&self) -> bool {
        self.consoles_with_games
    }

    /// Whether at least one console in the list has games in the library, so Y can filter to them.
    pub fn has_consoles_with_games(&self) -> bool {
        self.read.consoles.consoles.iter().any(|c| self.games_of(c) > 0)
    }

    /// Toggles Consoles' has-games filter; declines when no console has games and the filter is off.
    pub fn toggle_consoles_with_games(&mut self) -> bool {
        if !self.consoles_with_games && !self.has_consoles_with_games() {
            return false;
        }
        self.consoles_with_games = !self.consoles_with_games;
        true
    }

    /// The consoles currently listed in the Consoles section, respecting has-games and maker filters.
    pub(crate) fn listed_consoles(&self) -> Vec<&Console> {
        self.read
            .consoles
            .consoles
            .iter()
            .filter(|c| (!self.consoles_with_games || self.games_of(c) > 0) && (self.consoles_maker == "All" || Self::console_maker(c) == self.consoles_maker))
            .collect()
    }

    /// Steps through sorted distinct starting letters of listed consoles and returns the first matching index (LT/RT, board #27).
    pub fn jump_console_letter(&self, focused: usize, by: i32) -> Option<usize> {
        let listed = self.listed_consoles();
        let initial = |c: &Console| c.name.chars().next().map(|ch| ch.to_ascii_uppercase());
        let here = initial(listed.get(focused)?)?;
        let mut letters: Vec<char> = listed.iter().filter_map(|c| initial(c)).collect();
        letters.sort_unstable();
        letters.dedup();
        if letters.len() < 2 {
            return None;
        }
        let pos = letters.iter().position(|&ch| ch == here)?;
        let target = letters[wrapped(pos, by, letters.len())];
        listed.iter().position(|c| initial(c) == Some(target))
    }

    /// Leading firmware-need row count on the Firmware page (0 elsewhere), split into Eclipse's Aside card (board #29).
    pub fn firmware_need_count(&self) -> usize {
        if matches!(self.page(), Some(Page::Firmware(_))) {
            self.console().map_or(0, |c| c.needs().len())
        } else {
            0
        }
    }

    /// B: the page closed, and the index of the row that opened it; none on a section, where B is the screens'.
    pub fn back(&mut self) -> Option<usize> {
        if self.from_card {
            // From the card, B leaves Settings on the drawing page, back to the card.
            self.from_card = false;
            self.pages.clear();
            self.binding = None;
            self.held.clear();
            return None;
        }
        let (page, _, at) = self.pages.pop()?;
        if page == Page::Bindings {
            self.binding = None;
            self.held.clear();
        }
        if matches!(page, Page::ShaderParams(_)) {
            self.param_search.clear();
        }
        if page == Page::ScrapeRun {
            self.scrape.pending_user = None;
        }
        Some(at)
    }

    /// B taken by the page itself: a press listened for, or the tester, let go of; else B closes the page.
    pub fn back_taken(&mut self) -> bool {
        self.controller_back().unwrap_or(false)
    }

    pub(crate) fn open(&mut self, page: Page, label: String, at: usize) -> Outcome {
        self.pages.push((page, label, at));
        Outcome::Opened
    }


    /// The consoles' section with `system`'s console page open, as A on its row opens it; false and nothing changed where none.
    pub fn open_console(&mut self, system: &str) -> bool {
        let Some(row) = self.running_row(system) else { return false };
        let c = &self.read.consoles.consoles[row];
        let page = (Page::Console(c.console.clone()), c.name.clone(), row);
        self.choose_section(self.section_of("consoles"));
        self.pages = vec![page];
        true
    }

    /// Opens `#60` (`ShaderParams`) for `console`'s current pack preset.
    pub fn open_shader_params(&mut self, console: &str) -> Outcome {
        let stored = self.shader_of(console);
        self.open_shader_settings_page(console, &stored, 0)
    }

    /// Opens `ShaderConsoles` under Display (used when Tools -> Shaders opens on Reference UI).
    pub fn open_shader_consoles(&mut self, levers: bool) -> Outcome {
        self.choose_section(self.section_of("display"));
        let title = if levers { "Shader levers" } else { "Shaders" };
        self.open(Page::ShaderConsoles { levers }, title.to_owned(), 0)
    }

    /// The consoles' row of the console that holds the system `system`, where an engine runs it.
    pub fn running_row(&self, system: &str) -> Option<usize> {
        self.read.consoles.consoles.iter().position(|c| c.runs() && c.systems.iter().any(|s| s == system))
    }

    /// LB or RB on a console's page: the console before or after it among those an engine runs, its page in place of this one; elsewhere nothing, the shoulders being the strip's.
    pub fn shoulder(&mut self, by: i32) -> bool {
        if self.themes_shoulder(by) {
            return true;
        }
        let Some((Page::Console(from), _, at)) = self.pages.first().cloned() else { return false };
        if self.pages.len() != 1 {
            return false;
        }
        let running: Vec<(String, String)> = self.read.consoles.running().iter().map(|c| (c.console.clone(), c.name.clone())).collect();
        let Some(here) = running.iter().position(|(c, _)| *c == from) else { return false };
        if running.len() < 2 {
            return false;
        }
        let (to, name) = running[wrapped(here, by, running.len())].clone();
        let row = self.read.consoles.consoles.iter().position(|c| c.console == to).unwrap_or(at);
        self.pages[0] = (Page::Console(to), name, row);
        true
    }
}
