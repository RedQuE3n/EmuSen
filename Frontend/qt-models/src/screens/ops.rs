use super::qobject::{self, Screen};
use super::rules::{
    console_options, eclipse_neighbour_shelf, eclipse_section_at, exit_origin, is_fresh_grid_entry, library_of, neighbour_shelf, next_grid_origin,
    page_origin, page_step, quick_menu_step, record_play_origin, settings_tool_for, step_for_face_at, tool_back, Ask, Shown, CHEATS, LIST, TO_GRID,
};
use super::SECTIONS;
use crate::help::{HOME, NEXT, PREVIOUS};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

fn shown_of(screen: Screen) -> Shown {
    match screen {
        Screen::Consoles => Shown::Consoles,
        Screen::Grid => Shown::Grid,
        Screen::Game => Shown::Game,
        Screen::Pause => Shown::Pause,
        Screen::HomeCard => Shown::HomeCard,
        Screen::List => Shown::List,
        Screen::Search => Shown::Search,
        Screen::SearchGrid => Shown::SearchGrid,
        Screen::Esde => Shown::Esde,
        Screen::Themes => Shown::Themes,
        Screen::Settings => Shown::Settings,
        Screen::Cores => Shown::Cores,
        Screen::Page => Shown::Page,
        Screen::Tool => Shown::Tool,
        Screen::Collections => Shown::Collections,
        Screen::Tools => Shown::Tools,
        Screen::Debug => Shown::Debug,
        _ => Shown::Home,
    }
}

fn screen_of(shown: Shown) -> Screen {
    match shown {
        Shown::Home => Screen::Home,
        Shown::Consoles => Screen::Consoles,
        Shown::Grid => Screen::Grid,
        Shown::Game => Screen::Game,
        Shown::Pause => Screen::Pause,
        Shown::HomeCard => Screen::HomeCard,
        Shown::List => Screen::List,
        Shown::Search => Screen::Search,
        Shown::SearchGrid => Screen::SearchGrid,
        Shown::Esde => Screen::Esde,
        Shown::Themes => Screen::Themes,
        Shown::Settings => Screen::Settings,
        Shown::Cores => Screen::Cores,
        Shown::Page => Screen::Page,
        Shown::Tool => Screen::Tool,
        Shown::Collections => Screen::Collections,
        Shown::Tools => Screen::Tools,
        Shown::Debug => Screen::Debug,
    }
}

impl qobject::Screens {
    pub fn place(self: Pin<&mut Self>, index: i32) {
        self.ask(Ask::Place(index.max(0) as usize));
    }

    pub fn open(self: Pin<&mut Self>, key: &QString) {
        self.ask(Ask::Open(key.to_string()));
    }

    pub fn back(self: Pin<&mut Self>) {
        self.ask(Ask::Back);
    }

    pub fn open_cheats(self: Pin<&mut Self>) {
        self.ask(Ask::Act(crate::home_card::CHEATS.to_owned()));
    }

    pub fn act(mut self: Pin<&mut Self>, key: &QString) {
        let key = key.to_string();
        if key == crate::home_card::QUIT_EMUSEN {
            self.as_mut().quit();
        }
        if key == crate::home_card::POWER_DESKTOP || crate::power::Action::from_key(&key).is_some() {
            self.as_mut().power_asked(QString::from(key.as_str()));
        }
        if key == crate::home_card::RESUME && self.shown == Screen::HomeCard {
            if !self.game_running {
                return self.ask(Ask::Close);
            }
            self.as_mut().resumed();
        }
        if let Some(console) = crate::home_card::console_to_start(&key).map(QString::from) {
            // The game's screen asked for first, as a game's launch does, so a start that fails at once is answered after it.
            self.as_mut().ask(Ask::Act(key));
            return self.console_started(console);
        }
        if key == TO_GRID && !self.found {
            return;
        }
        self.ask(Ask::Act(key));
    }

    pub fn play(self: Pin<&mut Self>) {
        self.ask(Ask::Play);
    }

    pub fn resume(mut self: Pin<&mut Self>) {
        self.as_mut().resumed();
        self.ask(Ask::ResumePlay);
    }

    pub fn menu(self: Pin<&mut Self>) {
        self.ask(Ask::Menu);
    }

    pub fn library(self: Pin<&mut Self>) {
        self.ask(Ask::Library);
    }

    pub fn closed(self: Pin<&mut Self>) {
        self.ask(Ask::Closed);
    }

    pub fn close(self: Pin<&mut Self>) {
        self.ask(Ask::Close);
    }

    pub fn home(self: Pin<&mut Self>) {
        self.ask(Ask::Act(HOME.to_owned()));
    }

    pub fn list(self: Pin<&mut Self>) {
        self.ask(Ask::Act(LIST.to_owned()));
    }

    pub fn failed(self: Pin<&mut Self>) {
        self.ask(Ask::Failed);
    }

    pub fn mark_playing(self: Pin<&mut Self>) {
        self.ask(Ask::Started);
    }

    pub fn apply_settings_tool(mut self: Pin<&mut Self>) {
        if self.tool_trail_depth > 0 || self.shown != Screen::Settings {
            return;
        }
        let tool = self.settings_tool.to_string();
        if tool.is_empty() {
            return;
        }
        // Safety: settings_model is the window's SettingsModel when wired in Main.qml.
        let Some(mut settings) = unsafe { self.settings_model.as_mut() }.map(|p| unsafe { Pin::new_unchecked(p) }) else { return };
        if let Some(depth) = crate::tools_hub::open_tools_settings(&tool, settings.as_mut()) {
            self.as_mut().rust_mut().tool_trail_depth = depth;
        }
    }

    pub fn check_tools_settings_trail(mut self: Pin<&mut Self>) {
        let depth = self.tool_trail_depth;
        if depth == 0 || self.settings_tool.is_empty() || self.shown != Screen::Settings {
            return;
        }
        // Safety: settings_model is the window's SettingsModel when wired in Main.qml.
        let Some(mut settings) = unsafe { self.settings_model.as_mut() }.map(|p| unsafe { Pin::new_unchecked(p) }) else { return };
        if self.settings_tool.to_string() == "shaders" {
            if !*settings.shaders_shown() && settings.view().trail().len() < depth {
                self.as_mut().rust_mut().tool_trail_depth = 0;
                settings.as_mut().set_section(0);
                self.as_mut().back();
            }
            return;
        }
        if settings.view().trail().len() < depth {
            self.as_mut().rust_mut().tool_trail_depth = 0;
            settings.as_mut().set_section(0);
            self.as_mut().back();
        }
    }

    pub fn keys_focused(self: Pin<&mut Self>, keys: bool) {
        self.ask(Ask::Keys(keys));
    }

    pub fn open_section(self: Pin<&mut Self>, key: &QString) {
        self.ask(Ask::Section(key.to_string()));
    }

    pub fn step_section(self: Pin<&mut Self>, delta: i32) {
        let key = self.key.to_string();
        let Some(current) = eclipse_section_at(shown_of(self.shown), &key) else { return };
        let Some(at) = SECTIONS.iter().position(|s| s.key == current) else { return };
        let next = (at as isize + delta as isize).rem_euclid(SECTIONS.len() as isize) as usize;
        self.ask(Ask::Section(SECTIONS[next].key.to_owned()));
    }

    fn shelf_step(&self, current: &str, delta: i32) -> Option<String> {
        // Safety: library_model is the window's LibraryModel, alive as long as Screens.
        let library = unsafe { self.library_model.as_ref() }?;
        let rows = library.view().rows.rows();
        if self.eclipse { eclipse_neighbour_shelf(rows, current, delta) } else { neighbour_shelf(rows, current, delta) }
    }

    pub fn open_game(self: Pin<&mut Self>, path: &QString) {
        let p = path.to_string();
        if !p.is_empty() {
            self.ask(Ask::GamePage(p));
        }
    }

    pub fn open_desktop_door(self: Pin<&mut Self>, key: &QString) {
        let k = key.to_string();
        if !k.is_empty() {
            self.ask(Ask::DesktopDoor(k));
        }
    }

    pub fn open_tool_screen(self: Pin<&mut Self>, key: &QString) {
        let k = key.to_string();
        if !k.is_empty() {
            self.ask(Ask::DesktopTool(k));
        }
    }

    pub fn exit_debug_if(self: Pin<&mut Self>, desktop_debug: bool) {
        if !desktop_debug && shown_of(self.shown) == Shown::Debug {
            self.back();
        }
    }

    pub(super) fn ask(self: Pin<&mut Self>, ask: Ask) {
        let _ = self.qt_thread().queue(move |screens| screens.apply(ask));
    }

    fn apply(mut self: Pin<&mut Self>, ask: Ask) {
        if ask == Ask::Started {
            self.as_mut().rust_mut().play_started = true;
            return;
        }
        let was = shown_of(self.shown);
        let current_key = self.key.to_string();
        let step_ask = if ask == Ask::ResumePlay { Ask::Play } else { ask.clone() };
        let card_origin = shown_of(self.home_card_origin);
        let stepped = quick_menu_step(self.eclipse, self.themed, was, card_origin, &step_ask).or_else(|| match was {
            Shown::Page => page_step(self.themed, self.page_origin, &step_ask).map(|s| {
                let key = match &step_ask {
                    Ask::Open(key) => Some(key.clone()),
                    Ask::Act(key) if s == Shown::Tool => Some(key.clone()),
                    _ => None,
                };
                (s, key)
            }),
            Shown::Settings if self.over_card && step_ask == Ask::Back => Some((Shown::Pause, None)),
            Shown::Settings if self.over_card && matches!(step_ask, Ask::Section(_)) => None,
            Shown::Settings if self.over_tools && step_ask == Ask::Back => Some((Shown::Tools, None)),
            Shown::Settings if self.over_consoles && step_ask == Ask::Back => Some((Shown::Consoles, None)),
            Shown::Grid if step_ask == Ask::Back => self
                .grid_origin
                .map(|origin| (origin, None))
                .or_else(|| step_for_face_at(self.big_screen, self.eclipse, self.themed, was, &current_key, &step_ask)),
            Shown::Search | Shown::SearchGrid if self.eclipse && self.search_origin == Some(Shown::Home) && step_ask == Ask::Back => Some((Shown::Home, None)),
            Shown::Game | Shown::Pause if exit_origin(self.big_screen, self.eclipse, self.themed, self.play_origin, &self.play_origin_key, self.play_started, &step_ask).is_some() => {
                exit_origin(self.big_screen, self.eclipse, self.themed, self.play_origin, &self.play_origin_key, self.play_started, &step_ask)
            }
            _ if !self.big_screen && matches!(was, Shown::Tool | Shown::Cores | Shown::Themes | Shown::Debug) && step_ask == Ask::Back && self.tool_origin != Some(Shown::Page) => {
                Some((library_of(self.themed), None))
            }
            _ => tool_back(self.themed, self.tool_origin, was, &step_ask)
                .map(|s| (s, None))
                .or_else(|| step_for_face_at(self.big_screen, self.eclipse, self.themed, was, &current_key, &step_ask))
                .or_else(|| match (was, &step_ask) {
                    (Shown::Grid, Ask::Act(k)) if k == PREVIOUS => self.shelf_step(&current_key, -1).map(|s| (Shown::Grid, Some(s))),
                    (Shown::Grid, Ask::Act(k)) if k == NEXT => self.shelf_step(&current_key, 1).map(|s| (Shown::Grid, Some(s))),
                    _ => None,
                }),
        });
        let Some((shown, key)) = stepped else { return };
        // Back or Start out of the Home card returns to the screen under it, whose state stands as it was left.
        let card_back = was == Shown::HomeCard && matches!(ask, Ask::Back | Ask::Close);
        let card_hop = (was == Shown::Settings && shown == Shown::HomeCard) || (card_back && shown == Shown::Settings);
        if shown == Shown::Game && !matches!(was, Shown::Game | Shown::Pause | Shown::Settings | Shown::Tool) {
            let launched = if was == Shown::HomeCard && !self.themed { card_origin } else { was };
            let (started, origin, origin_key) = record_play_origin(self.themed, launched, &current_key, &ask);
            self.as_mut().rust_mut().play_started = started;
            self.as_mut().rust_mut().play_origin = origin;
            self.as_mut().rust_mut().play_origin_key = origin_key;
        } else if !matches!(shown, Shown::Game | Shown::Pause) && !matches!((was, shown), (Shown::Pause, Shown::Settings | Shown::Tool)) {
            self.as_mut().rust_mut().play_origin = None;
            self.as_mut().rust_mut().play_origin_key.clear();
            self.as_mut().rust_mut().play_started = false;
        }
        if matches!(shown, Shown::Cores | Shown::Themes | Shown::Tool | Shown::Debug) && shown != was {
            let origin = match was {
                Shown::HomeCard if self.themed => Shown::Esde,
                Shown::HomeCard if self.eclipse => card_origin,
                other => other,
            };
            self.as_mut().rust_mut().tool_origin = Some(origin);
        }
        let over_tools = (was == Shown::Tools && shown == Shown::Settings) || (self.over_tools && ((shown == Shown::Settings && was != Shown::HomeCard) || card_hop));
        self.as_mut().rust_mut().over_tools = over_tools;
        let existing_tool = self.settings_tool.to_string();
        let next_tool = if card_hop { existing_tool.clone() } else { settings_tool_for(was, shown, &existing_tool, &ask) };
        let next_tool_q = QString::from(next_tool.as_str());
        let tool_changed = self.settings_tool != next_tool_q;
        let prev_shaders_tool = self.settings_shaders_tool;
        let next_shaders_tool = next_tool == "shaders";
        if tool_changed || next_tool.is_empty() {
            self.as_mut().rust_mut().tool_trail_depth = 0;
        }
        if tool_changed {
            self.as_mut().rust_mut().settings_tool = next_tool_q;
        }
        if prev_shaders_tool != next_shaders_tool {
            self.as_mut().rust_mut().settings_shaders_tool = next_shaders_tool;
        }
        self.as_mut().rust_mut().grid_origin = next_grid_origin(was, shown, &ask, self.grid_origin);
        let search_origin = if shown == Shown::Search && !matches!(was, Shown::Search | Shown::SearchGrid | Shown::Page) && !card_back {
            Some(was)
        } else if matches!(shown, Shown::Search | Shown::SearchGrid | Shown::Page | Shown::HomeCard) {
            self.search_origin
        } else {
            None
        };
        self.as_mut().rust_mut().search_origin = search_origin;
        if shown != was && (shown == Shown::Settings || was == Shown::Settings) && !card_hop {
            let at = match (&ask, shown) {
                (Ask::Act(key), Shown::Settings) => console_options(key).unwrap_or_default(),
                _ => "",
            };
            self.as_mut().rust_mut().over_consoles = was == Shown::Consoles && !at.is_empty();
            let at = QString::from(at);
            if self.settings_at != at {
                self.as_mut().rust_mut().settings_at = at;
                self.as_mut().settings_at_changed();
            }
        }
        if shown == Shown::List && was != Shown::List {
            let page = QString::from(match &ask {
                Ask::Section(key) => crate::sections::by_key(key).and_then(|s| s.page).unwrap_or_default(),
                _ => "",
            });
            if self.list_page != page {
                self.as_mut().rust_mut().list_page = page;
                self.as_mut().list_page_changed();
            }
        }
        let over_card = was == Shown::Pause && shown == Shown::Settings;
        if !card_hop && self.over_card != over_card && (over_card || shown != Shown::Settings || was == Shown::HomeCard) {
            self.as_mut().rust_mut().over_card = over_card;
        }
        if shown == Shown::Page && was != Shown::Page && !card_back {
            if was == Shown::Tool {
                let at = QString::from(if self.tool.to_string() == crate::home_card::CHEATS { CHEATS } else { "" });
                if self.page_at != at {
                    self.as_mut().rust_mut().page_at = at;
                    self.as_mut().page_at_changed();
                }
            } else {
                self.as_mut().rust_mut().page_origin = match was {
                    _ if !self.big_screen => library_of(self.themed),
                    Shown::HomeCard if self.themed => library_of(self.themed),
                    // A page opened from the quick menu over a page returns where the page under it does.
                    Shown::HomeCard if card_origin == Shown::Page => self.page_origin,
                    Shown::HomeCard => card_origin,
                    _ => page_origin(self.themed, was),
                };
                let (at, game) = match &ask {
                    Ask::GamePage(path) => (QString::default(), QString::from(path.as_str())),
                    _ => {
                        let at = QString::from(key.as_deref().unwrap_or_default());
                        let game = if key.is_some() { self.last_played.clone() } else { QString::default() };
                        (at, game)
                    }
                };
                if self.page_at != at {
                    self.as_mut().rust_mut().page_at = at;
                    self.as_mut().page_at_changed();
                }
                if self.page_game != game {
                    self.as_mut().rust_mut().page_game = game;
                    self.as_mut().page_game_changed();
                }
            }
        }
        let section_key = if shown == Shown::Grid { key.clone().unwrap_or_else(|| current_key.clone()) } else { String::new() };
        if let (Shown::HomeCard, Some(page)) = (shown, &key) {
            let page = QString::from(page.as_str());
            if self.page != page {
                self.as_mut().rust_mut().page = page;
                self.as_mut().page_changed();
            }
        } else if let (Shown::Tool, Some(tool)) = (shown, &key) {
            if tool == crate::home_card::CHEATS && was != Shown::Tool {
                let target = match was {
                    Shown::Page => if !self.page_game.is_empty() { self.page_game.clone() } else { self.in_hand.clone() },
                    Shown::Pause => self.pause_game.clone(),
                    _ => QString::default(),
                };
                if self.cheats_game != target {
                    self.as_mut().rust_mut().cheats_game = target;
                    self.as_mut().cheats_game_changed();
                }
            }
            let tool = QString::from(tool.as_str());
            if self.tool != tool {
                self.as_mut().rust_mut().tool = tool;
                self.as_mut().tool_changed();
            }
        } else if let Some(key) = key.filter(|_| shown != Shown::Page) {
            let key = QString::from(key.as_str());
            if self.key != key {
                self.as_mut().rust_mut().key = key;
                self.as_mut().key_changed();
            }
        }
        if shown != Shown::Tool && was == Shown::Tool && !self.cheats_game.is_empty() {
            self.as_mut().rust_mut().cheats_game = QString::default();
            self.as_mut().cheats_game_changed();
        }
        let section = QString::from(eclipse_section_at(shown, &section_key).unwrap_or_else(|| crate::sections::current_at(shown, &section_key).map_or("", |s| s.key)));
        if self.section != section {
            self.as_mut().rust_mut().section = section;
            self.as_mut().section_changed();
        }
        if shown == Shown::HomeCard && was != Shown::HomeCard && self.home_card_origin != screen_of(was) {
            self.as_mut().rust_mut().home_card_origin = screen_of(was);
            self.as_mut().home_card_origin_changed();
        }
        if is_fresh_grid_entry(was, shown, &ask) {
            self.as_mut().grid_entered_fresh();
        }
        let screen = screen_of(shown);
        if self.shown != screen {
            self.as_mut().rust_mut().shown = screen;
            self.as_mut().shown_changed();
            emusen_platform_client::diag::set_ui_screen(shown as u32, was as u32, self.big_screen, shown == Shown::Debug);
        }
        if tool_changed {
            self.as_mut().settings_tool_changed();
        }
        if prev_shaders_tool != next_shaders_tool {
            self.as_mut().settings_shaders_tool_changed();
        }
        if !next_tool.is_empty() {
            self.as_mut().apply_settings_tool();
        }
    }
}
