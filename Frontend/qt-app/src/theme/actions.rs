//! Theme action translation (`Carried`) and `ActionSink` bridge back to `ThemeFeed` signals and models.

use super::qobject;
use core::pin::Pin;
use cxx_qt_lib::QString;
use emusen_qt_models::game_model::qobject::GameModel;
use emusen_qt_models::{help, list_card, screens};
use emusen_theme_host::host::qobject::Role;
use emusen_theme_qt::actions::{Action, ActionSink, ScreenAction, SessionAction, ThemesAction, ToolsAction, WorkspaceAction};
use emusen_theme_qt::{view, workspace};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What the window does for an action: each of the theme's `Actions` as one of the feed's signals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Carried {
    Played(String),
    Resumed,
    Place(i32),
    Opened(String),
    Section(String),
    Backed,
    Acted(String),
    Focused(String),
    Selected(i32),
    /// A game's page: the game taken in hand, then its page opened (EmuSen_Qt.md §7.8).
    Page(String),
    /// The List card's filter, sort or letter step, by its action's key (EmuSen_Qt.md §3.4.10).
    Listed(String),
    /// A game's favourite turned, by its file; empty for the game in hand, as the help's Y names no game.
    Favourite(String),
    SkipSplash,
    PlayFresh(String),
    StartConsole(String),
}

/// Converts a theme `Action` into its host `Carried` signal (`None` for an unsupported genre step).
pub fn carried(action: &Action, suspended: Option<&str>, rows: &[&str]) -> Option<Carried> {
    Some(match action {
        Action::Play(key) if suspended == Some(key.as_str()) => Carried::Resumed,
        Action::Play(key) => Carried::Played(key.clone()),
        Action::OpenPage(key) => Carried::Page(key.clone()),
        Action::Favourite(key) => Carried::Favourite(key.clone()),
        Action::Random(_) => Carried::Acted(help::RANDOM.into()),
        Action::OpenConsole(key) => Carried::Opened(key.clone()),
        Action::ConsoleOptions(key) => Carried::Acted(format!("{}:{key}", help::CONSOLE_OPTIONS)),
        Action::OpenPlace(key) => match view::PLACE_IDS.iter().position(|id| id == key) {
            Some(i) => Carried::Place(i as i32),
            None => Carried::Opened(key.clone()),
        },
        Action::OpenSection(key) => Carried::Section(key.clone()),
        Action::Home => Carried::Acted(help::HOME.into()),
        Action::Back => Carried::Backed,
        Action::StepSection(by) => Carried::Acted(if *by < 0 { help::PREVIOUS } else { help::NEXT }.into()),
        Action::OpenHomeCard => Carried::Acted(screens::QUICK_MENU.into()),
        Action::OpenListCard => Carried::Acted(screens::LIST.into()),
        Action::Search => Carried::Acted(screens::SEARCH.into()),
        Action::Act(key) if key == list_card::JUMP_BACK || key == list_card::JUMP_ON => Carried::Listed(key.clone()),
        Action::Act(key) if key == help::FAVOURITE => Carried::Favourite(String::new()),
        Action::Act(key) => Carried::Acted(key.clone()),
        Action::SetFilter(key) => Carried::Listed(key.clone()),
        Action::StepSort(by) => Carried::Listed(format!("{}{by:+}", list_card::SORT)),
        Action::StepLetter(by) => Carried::Listed(format!("{}{by:+}", list_card::JUMP)),
        Action::SkipSplash => Carried::SkipSplash,
        Action::PlayFresh(key) => Carried::PlayFresh(key.clone()),
        Action::StartConsole(key) => Carried::StartConsole(key.clone()),
        Action::StepGenre(_) | Action::SetGenre(_) => return None,
        Action::Focus(key) => match rows.iter().position(|r| r == key) {
            Some(i) => Carried::Selected(i as i32),
            None => Carried::Focused(key.clone()),
        },
    })
}

/// The theme's `Actions` as the window's signals.
pub(super) struct Sink {
    pub(super) feed: Rc<Cell<*mut qobject::ThemeFeed>>,
    /// The game the theme's focus is on, which the help's Y turns a favourite.
    pub(super) in_hand: Rc<RefCell<String>>,
    /// The Settings row to return to when leaving a page's aside chips (Scraping, R-20261116-22).
    pub(super) chip_return: i32,
}

impl ActionSink for Sink {
    fn act(&mut self, action: &Action) -> bool {
        // Safety: the cell holds the feed while it lives and null after; the theme's engine runs on the feed's thread.
        let Some(feed) = (unsafe { self.feed.get().as_mut() }) else { return false };
        if matches!(action, Action::Focus(_)) && feed.rebuilding_browse.get() {
            return false;
        }
        // Settings actions: X default/clear/check, Consoles Y filter, LT/RT section stepping, and Core Options.
        if matches!(action, Action::Act(key) if matches!(key.as_str(), help::DEFAULT | help::CLEAR | help::CHECK | help::CONSOLES_FILTER | help::CONSOLES_LETTER_BACK | help::CONSOLES_LETTER_ON | help::SETTINGS_SECTION_BACK | help::SETTINGS_SECTION_ON | "coreOptions")) {
            let settings = feed.settings_taken().then(|| unsafe { feed.settings.as_mut() }).flatten().map(|m| unsafe { Pin::new_unchecked(m) });
            return settings.is_some_and(|s| match action {
                Action::Act(key) if key == "coreOptions" => s.open_core_options(),
                Action::Act(key) if key == help::DEFAULT => {
                    let row = (*s.focused()).max(s.view().firmware_need_count() as i32);
                    s.to_default(row)
                }
                Action::Act(key) if key == help::CLEAR => {
                    s.act(&QString::from(help::CLEAR));
                    true
                }
                Action::Act(key) if key == help::CHECK => {
                    s.act(&QString::from(help::CHECK));
                    true
                }
                Action::Act(key) if key == help::CONSOLES_FILTER => s.toggle_consoles_with_games(),
                Action::Act(key) if key == help::CONSOLES_LETTER_BACK => s.jump_console_letter(-1),
                Action::Act(key) if key == help::CONSOLES_LETTER_ON => s.jump_console_letter(1),
                Action::Act(key) if key == help::SETTINGS_SECTION_BACK || key == help::SETTINGS_SECTION_ON => {
                    let len = s.sections().iter().count();
                    if !s.view().trail().is_empty() || len == 0 {
                        return false;
                    }
                    let delta = if key == help::SETTINGS_SECTION_BACK { -1 } else { 1 };
                    let next = (*s.section() + delta).rem_euclid(len as i32);
                    s.set_section(next);
                    true
                }
                _ => false,
            });
        }
        if matches!(action, Action::StepGenre(_) | Action::SetGenre(_)) {
            let games = feed.section.as_ref().map(|s| s.games as *mut GameModel).unwrap_or(std::ptr::null_mut());
            return unsafe { games.as_mut() }.is_some_and(|g| {
                let gm = unsafe { Pin::new_unchecked(g) };
                match action {
                    Action::StepGenre(by) => gm.step_genre(*by),
                    Action::SetGenre(genre) => gm.set_genre(genre),
                    _ => false,
                }
            });
        }
        let mut feed = unsafe { Pin::new_unchecked(feed) };
        let suspended = feed.session.as_ref().filter(|s| s.running).map(|s| s.game.clone());
        let rows: Vec<String> = feed.library().map(|l| l.view().rows.rows().iter().map(|r| r.key.clone()).collect()).unwrap_or_default();
        let keys: Vec<&str> = rows.iter().map(String::as_str).collect();
        let Some(carried) = carried(action, suspended.as_deref(), &keys) else { return false };
        match carried {
            Carried::Played(game) => feed.as_mut().played(QString::from(game.as_str())),
            Carried::Resumed => feed.as_mut().resumed(),
            Carried::Place(index) => feed.as_mut().place_chosen(index),
            Carried::Opened(key) => feed.as_mut().opened(QString::from(key.as_str())),
            Carried::Section(key) => feed.as_mut().section_opened(QString::from(key.as_str())),
            Carried::Backed => feed.as_mut().backed(),
            Carried::Acted(key) => feed.as_mut().acted(QString::from(key.as_str())),
            Carried::Focused(game) => {
                feed.as_mut().focused(QString::from(game.as_str()));
                *self.in_hand.borrow_mut() = game;
            }
            Carried::Selected(index) => feed.as_mut().selected(index),
            Carried::Listed(key) => feed.as_mut().listed(QString::from(key.as_str())),
            Carried::Page(game) => {
                feed.as_mut().focused(QString::from(game.as_str()));
                feed.as_mut().acted(QString::from(help::GAME_PAGE));
                *self.in_hand.borrow_mut() = game;
            }
            Carried::Favourite(game) => {
                let game = if game.is_empty() { self.in_hand.borrow().clone() } else { game };
                if game.is_empty() {
                    return false;
                }
                if let Some(games) = feed.section.as_ref().and_then(|s| unsafe { (s.games as *mut GameModel).as_mut() }) {
                    unsafe { Pin::new_unchecked(games) }.note_favourite_toggle(&QString::from(game.as_str()));
                }
                feed.as_mut().favourite(QString::from(game.as_str()));
            }
            Carried::SkipSplash => feed.as_mut().splash_skipped(),
            Carried::PlayFresh(game) => feed.as_mut().fresh_played(QString::from(game.as_str())),
            Carried::StartConsole(console) => feed.as_mut().console_started(QString::from(console.as_str())),
        }
        true
    }

    fn would(&self, action: &Action) -> bool {
        !self.feed.get().is_null() && carried(action, None, &[]).is_some()
    }

    fn screen(&mut self, action: &ScreenAction) -> bool {
        // Safety: as `act`; the models are the window's, alive as long as the feed, and pinned where QML made them.
        let Some(feed) = (unsafe { self.feed.get().as_mut() }) else { return false };
        let settings = feed.settings_taken().then(|| unsafe { feed.settings.as_mut() }).flatten().map(|m| unsafe { Pin::new_unchecked(m) });
        let page = feed.page_taken().then(|| unsafe { feed.page.as_mut() }).flatten().map(|m| unsafe { Pin::new_unchecked(m) });
        let within = |at: i32, count: usize| usize::try_from(at).is_ok_and(|at| at < count);
        match (action, settings, page) {
            (ScreenAction::SettingsStep(row, by), Some(s), _) => {
                let target = *row + s.view().firmware_need_count() as i32;
                if let Some(start) = s.view().chip_start().filter(|&st| target >= 0 && (target as usize) < st) {
                    if s.view().facets().get(target as usize).is_some_and(|f| f.switch.is_some()) {
                        if *by > 0 {
                            self.chip_return = target;
                            s.set_focused(start as i32);
                            return true;
                        }
                        return false;
                    }
                }
                s.step(target, *by)
            }
            (ScreenAction::SettingsChoose(row), Some(s), _) => {
                let target = *row + s.view().firmware_need_count() as i32;
                s.choose(target)
            }
            (ScreenAction::SettingsSlide(row, amount), Some(s), _) => {
                let target = *row + s.view().firmware_need_count() as i32;
                s.slide(target, *amount)
            }
            (ScreenAction::SettingsSection(section), Some(s), _) => {
                let took = within(*section, s.sections().iter().count());
                if took {
                    self.chip_return = 0;
                    if !feed.big_screen {
                        if let Some(desktop) = unsafe { feed.desktop.as_mut() } {
                            unsafe { Pin::new_unchecked(desktop) }.set_settings_tool(-1);
                        }
                    }
                    s.set_section(*section);
                }
                took
            }
            (ScreenAction::SettingsFocus(row), Some(s), _) => {
                let target = *row + s.view().firmware_need_count() as i32;
                let took = *row >= 0 && within(target, s.shown_rows().len());
                if took {
                    if s.view().chip_start().is_some_and(|st| (target as usize) < st) {
                        self.chip_return = target;
                    }
                    s.set_focused(target);
                }
                took
            }
            (ScreenAction::SettingsShoulder(by), Some(s), _) => s.shoulder(*by),
            (ScreenAction::SettingsInlinePill(index), Some(s), _) => s.choose_inline_pill(*index),
            (ScreenAction::SettingsBack, Some(s), _) => {
                if let Some(start) = s.view().chip_start().filter(|&st| *s.focused() >= st as i32) {
                    s.set_focused(self.chip_return.clamp(0, start.saturating_sub(1) as i32));
                    return true;
                }
                self.chip_return = 0;
                if !feed.big_screen {
                    if let Some(desktop) = unsafe { feed.desktop.as_mut() } {
                        if *desktop.settings_tool_index() >= 0 {
                            unsafe { Pin::new_unchecked(desktop) }.settings_back();
                            return true;
                        }
                    }
                }
                s.back()
            }
            (ScreenAction::PageSection(section), _, Some(p)) => {
                let took = within(*section, p.sections().iter().count());
                if took {
                    p.set_section(*section);
                }
                took
            }
            (ScreenAction::PageAct(action), _, Some(p)) => p.act(*action),
            (ScreenAction::PageStepAction(action, by), _, Some(p)) => p.step_action(*action, *by),
            (ScreenAction::PageChoose(row), _, Some(p)) => p.choose(*row),
            (ScreenAction::PageStep(row, by), _, Some(p)) => p.step(*row, *by),
            (ScreenAction::PageFocus(action, row), _, Some(p)) => {
                let actions = p.shown_actions().len();
                let count = p.shown_items().len().max(p.board_rows().len());
                let took = (*action == -1 || *action == emusen_qt_models::game_page::RESUME_ACTION || within(*action, actions)) && (*row == 0 || within(*row, count));
                if took {
                    p.focus(*action, *row);
                }
                took
            }
            (ScreenAction::PageDeclared(key), _, Some(p)) => p.declared(&QString::from(key.as_str())),
            (ScreenAction::PageAnswer(choice), _, Some(p)) => p.answer(*choice),
            (ScreenAction::PageBack, _, Some(p)) => p.back(),
            (ScreenAction::PageTab(tab), _, Some(p)) => p.choose_tab(*tab),
            (ScreenAction::PageViewKey(key, modifiers), _, Some(p)) => p.view_key(*key, *modifiers),
            (ScreenAction::PageViewPages(pages), _, Some(p)) => {
                p.view_pages(*pages);
                true
            }
            (ScreenAction::SettingsSetFilter(filter), Some(_), _) => {
                let Some(d) = (unsafe { feed.desktop.as_mut() }) else { return false };
                unsafe { Pin::new_unchecked(d) }.set_settings_filter(QString::from(filter.as_str()));
                true
            }
            (ScreenAction::SettingsSetModifiedOnly(on), Some(_), _) => {
                let Some(d) = (unsafe { feed.desktop.as_mut() }) else { return false };
                unsafe { Pin::new_unchecked(d) }.set_settings_modified_only(*on);
                true
            }
            (ScreenAction::SettingsOpenTool(index), Some(_), _) => {
                let Some(d) = (unsafe { feed.desktop.as_mut() }) else { return false };
                unsafe { Pin::new_unchecked(d) }.open_settings_tool(*index);
                true
            }
            _ => false,
        }
    }

    fn set_big_screen(&mut self, big_screen: bool) -> bool {
        let Some(feed) = (unsafe { self.feed.get().as_mut() }) else { return false };
        let mut feed = unsafe { Pin::new_unchecked(feed) };
        feed.as_mut().big_screen_requested(big_screen);
        true
    }

    fn workspace(&mut self, action: &WorkspaceAction) -> bool {
        let Some(feed) = (unsafe { self.feed.get().as_mut() }) else { return false };
        if feed.big_screen || !feed.draws_any_desktop() {
            return false;
        }
        let Some(d) = (unsafe { feed.desktop.as_mut() }) else { return false };
        let mut desktop = unsafe { Pin::new_unchecked(d) };
        match action {
            WorkspaceAction::View(v) => {
                desktop.set_view(*v);
                true
            }
            WorkspaceAction::SetSidebar(open) => {
                desktop.set_sidebar_open(*open);
                true
            }
            WorkspaceAction::SetInspector(open) => {
                desktop.set_inspector_open(*open);
                true
            }
            WorkspaceAction::SetDrawer(open) => {
                desktop.set_drawer_open(*open);
                true
            }
            WorkspaceAction::SetDrawerTab(tab) => {
                desktop.set_drawer_tab(*tab);
                true
            }
            WorkspaceAction::SelectConsole(key) => {
                desktop.set_console_key(QString::from(key.as_str()));
                true
            }
            WorkspaceAction::SetConsoleFilter(filter) => {
                desktop.set_console_filter(QString::from(filter.as_str()));
                true
            }
            WorkspaceAction::SetConsoleScope(scope) => {
                desktop.set_console_scope(workspace::from_workspace_scope(*scope));
                true
            }
            WorkspaceAction::SetFilter(key) => {
                desktop.set_filter_key(QString::from(key.as_str()));
                true
            }
            WorkspaceAction::SetSearch(query) => {
                desktop.set_search_query(QString::from(query.as_str()));
                true
            }
            WorkspaceAction::SetSort(index) => {
                desktop.set_sort_index(*index);
                true
            }
            WorkspaceAction::SortByColumn(col) => {
                desktop.sort_by_column(*col);
                true
            }
            WorkspaceAction::SelectGame(key) => {
                desktop.select_game(&QString::from(key.as_str()));
                true
            }
            WorkspaceAction::MarkToggle(key) => {
                desktop.mark_toggle(&QString::from(key.as_str()));
                true
            }
            WorkspaceAction::MarkAll => {
                desktop.mark_all();
                true
            }
            WorkspaceAction::ClearMarked => {
                desktop.clear_marked();
                true
            }
            WorkspaceAction::BatchFavourite(on) => {
                desktop.batch_favourite(*on);
                true
            }
            WorkspaceAction::ClearFilters => {
                desktop.clear_filters();
                true
            }
            WorkspaceAction::OpenFolder(key) => desktop.open_folder_for(key),
            WorkspaceAction::PlayFrom(game, state) => desktop.launch_from(game, state),
            WorkspaceAction::OpenDesktopDoor(key) => {
                if desktop.open_door(key) {
                    true
                } else if key == "shaders" || key == "cards" {
                    false
                } else {
                    unsafe { Pin::new_unchecked(feed) }.desktop_door_requested(QString::from(key.as_str()));
                    true
                }
            }
            WorkspaceAction::OpenTool(key) => open_desktop_tool(feed, key),
            WorkspaceAction::ToggleFullScreen => {
                unsafe { Pin::new_unchecked(feed) }.full_screen_toggle_requested();
                true
            }
            WorkspaceAction::AddGamesToCollection(games, cid) => desktop.add_games_to_collection(games.clone(), cid),
            WorkspaceAction::OpenLibrary => {
                desktop.as_mut().set_drawer_open(false);
                desktop.set_view(0);
                unsafe { Pin::new_unchecked(feed) }.desktop_library_requested();
                true
            }
            WorkspaceAction::OpenShaders => {
                desktop.as_mut().set_drawer_open(false);
                if desktop.open_door("shaders") {
                    unsafe { Pin::new_unchecked(feed) }.desktop_shaders_requested();
                    true
                } else {
                    false
                }
            }
            WorkspaceAction::OpenDebug => {
                desktop.as_mut().set_drawer_open(false);
                let in_game = *desktop.game_shown();
                if in_game {
                    if let Some(sm) = unsafe { feed.session_model.as_mut() } {
                        unsafe { Pin::new_unchecked(sm) }.pause();
                    }
                }
                desktop.open_debug();
                if in_game {
                    unsafe { Pin::new_unchecked(feed) }.desktop_debug_requested();
                }
                true
            }
        }
    }

    fn session(&mut self, action: &SessionAction) -> bool {
        let Some(feed) = (unsafe { self.feed.get().as_mut() }) else { return false };
        let allowed = !feed.big_screen
            && (feed.draws(Role::DesktopPlaying)
                || (matches!(action, SessionAction::AnswerResume(_)) && (feed.draws(Role::DesktopLibrary) || feed.draws(Role::DesktopTable))));
        if !allowed {
            return false;
        }
        let Some(sm) = (unsafe { feed.session_model.as_mut() }) else { return false };
        let mut s = unsafe { Pin::new_unchecked(sm) };
        match action {
            SessionAction::Pause => {
                s.as_mut().pause();
                true
            }
            SessionAction::Resume => {
                s.as_mut().resume();
                true
            }
            SessionAction::Restart => {
                s.as_mut().restart();
                true
            }
            SessionAction::Close => {
                s.as_mut().close();
                true
            }
            SessionAction::Screenshot => {
                s.as_mut().screenshot();
                true
            }
            SessionAction::ChooseSlot(slot) => {
                s.as_mut().choose_slot((*slot).clamp(0, 99) as u32);
                true
            }
            SessionAction::SaveState(slot) => {
                s.as_mut().save_state((*slot).clamp(0, 99) as u32);
                true
            }
            SessionAction::LoadState(slot) => {
                s.as_mut().load_state((*slot).clamp(0, 99) as u32);
                true
            }
            SessionAction::ChooseSpeed(percent) => {
                s.as_mut().choose_speed((*percent).max(0) as u32);
                true
            }
            SessionAction::RewindTo(frame) => {
                s.as_mut().rewind_to((*frame).max(0.0) as u64);
                true
            }
            SessionAction::SetMasterCheats(on) => {
                s.as_mut().set_master_cheats(*on);
                true
            }
            SessionAction::SwitchCheat(index) => {
                let current_on = unsafe { feed.desktop.as_ref() }
                    .and_then(|d| d.playing_data().cheats.into_iter().find(|c| c.index == *index))
                    .is_some_and(|c| c.on);
                s.as_mut().switch_cheat(*index, !current_on);
                true
            }
            SessionAction::StepConsoleOption(key, by) => {
                let Some(opt) = unsafe { feed.desktop.as_ref() }
                    .and_then(|d| d.playing_data().console_options.into_iter().find(|o| o.key == *key && !o.choices.is_empty()))
                else {
                    return false;
                };
                let cur = opt.choices.iter().position(|c| c == &opt.value).unwrap_or(0) as isize;
                let next_idx = (cur + *by as isize).rem_euclid(opt.choices.len() as isize) as usize;
                let next_val = &opt.choices[next_idx];
                s.as_mut().set_console_setting(&QString::from(key.as_str()), &QString::from(next_val.as_str()));
                true
            }
            SessionAction::SwapPlayers => {
                s.as_mut().swap_players();
                true
            }
            SessionAction::AnswerResume(resume) => {
                s.as_mut().answer_resume(if *resume { 0 } else { 1 });
                true
            }
        }
    }

    fn themes(&mut self, action: &ThemesAction) -> bool {
        let Some(feed) = (unsafe { self.feed.get().as_mut() }) else { return false };
        if feed.big_screen || !feed.draws(Role::DesktopSettings) {
            return false;
        }
        let Some(tm) = (unsafe { feed.themes_model.as_mut() }) else { return false };
        let mut t = unsafe { Pin::new_unchecked(tm) };
        match action {
            ThemesAction::SetKind(kind) => {
                t.as_mut().set_kind(QString::from(kind.as_str()));
                true
            }
            ThemesAction::Focus(row) => {
                t.as_mut().set_focused(*row);
                true
            }
            ThemesAction::Use(id) => {
                t.as_mut().use_theme(&QString::from(id.as_str()));
                true
            }
            ThemesAction::Step(row, by) => {
                t.as_mut().step(*row, *by);
                true
            }
            ThemesAction::Check(id) => {
                t.as_mut().check(&QString::from(id.as_str()));
                true
            }
        }
    }

    fn tools(&mut self, action: &ToolsAction) -> bool {
        let Some(feed) = (unsafe { self.feed.get().as_mut() }) else { return false };
        if feed.big_screen || (!feed.draws(Role::DesktopSettings) && !feed.draws(Role::DesktopLibrary)) {
            return false;
        }
        let Some(tm) = (unsafe { feed.tools_hub.as_mut() }) else { return false };
        let t = unsafe { Pin::new_unchecked(tm) };
        match action {
            ToolsAction::Focus(index) => {
                t.set_focused(*index);
                true
            }
            ToolsAction::Open(key) => open_desktop_tool(feed, key),
        }
    }
}

fn open_desktop_tool(feed: &mut qobject::ThemeFeed, key: &str) -> bool {
    if key == "cards" {
        return unsafe { feed.desktop.as_mut() }.is_some_and(|d| unsafe { Pin::new_unchecked(d) }.open_door("cards"));
    }
    if emusen_qt_models::screens::tool_screen(key).is_none() {
        return false;
    }
    unsafe { Pin::new_unchecked(feed) }.tool_requested(QString::from(key));
    true
}
