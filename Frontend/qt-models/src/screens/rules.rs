use crate::help::{HOME, NEXT, PREVIOUS};

/// A screen of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Home,
    Consoles,
    Grid,
    /// The game, its picture filling the window.
    Game,
    /// The Pause Card over the paused game.
    Pause,
    /// The Home card over Home, opened at its Power page by Home's place or its first page by Start.
    HomeCard,
    /// The List card over the grid (EmuSen_Interface.md §18.1).
    List,
    /// The grid's search, the keyboard docked and holding the focus.
    Search,
    /// The grid's search, the keyboard docked and the focus on the covers (LunaP's `GalleryLayout` out of the keyboard).
    SearchGrid,
    /// The ES-DE theme's view standing in for Home, Consoles, and Grid (EmuSen_Qt.md §4.6).
    Esde,
    /// The Themes tab, under Settings ▸ Library ▸ Themes (EmuSen_Qt.md §3.8, §7.7).
    Themes,
    /// Settings, from Home's Settings place and the Home card's Settings row (EmuSen_Qt.md §7.7).
    Settings,
    /// Cores on the tool screen, from Home's place (EmuSen_Interface.md §15.8).
    Cores,
    /// A tool of jobs on the tool screen; `Screens.tool` names which.
    Tool,
    /// A game's page; B returns to where it was opened (EmuSen_Qt.md §7.8).
    Page,
    /// Eclipse Collections hub (#11).
    Collections,
    /// Eclipse Tools hub (#9).
    Tools,
    /// System Telemetry & Dynamic Core Debug workbench.
    Debug,
}

/// What asked for a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// One of Home's places, by its index in `words::HOME_PLACES`.
    Place(usize),
    /// A row chosen on Choose a console or a collection opened on Collections.
    Open(String),
    /// A game's page opened directly by path, as from Search results.
    GamePage(String),
    /// B that no screen kept.
    Back,
    /// A screen's declared action (crate::help) or a card's row's action, by its key.
    Act(String),
    /// A game chosen on Home's shelf or the grid, Continue chosen, or the Pause Card resuming: the game is shown.
    Play,
    /// Resuming an already running session from Continue or Home card; treated as started play.
    ResumePlay,
    /// Playback began after launch/resume prompts cleared.
    Started,
    /// Launching or opening the game failed.
    Failed,
    /// The menu chord over the game: the Pause Card, as Mistress's `OpenPadMenu` opens it over a game.
    Menu,
    /// The Pause Card's Back to Library: Home, the game suspended behind it.
    Library,
    /// The game closed: Home.
    Closed,
    /// A card closed by B on its first page or by Start.
    Close,
    /// The focus went to the search's keys (true) or its covers (false) by other means than the shoulders: the pointer.
    Keys(bool),
    /// The library's look changed between the own look and an ES-DE theme: the library's screen shown is the other's.
    Restyled,
    /// One of the program's sections chosen on a nav, by its key (crate::sections).
    Section(String),
    /// A Settings door opened from Desktop Mode (`scraper`, `compressed`, `cheats`).
    DesktopDoor(String),
    /// A tool opened directly from Desktop Mode (`cores`, `themes`, `scraper`, `cheats`, jobs).
    DesktopTool(String),
}

/// Home's Settings, Power, and Cores places, by their index in `words::HOME_PLACES`.
pub const SETTINGS_PLACE: usize = 5;
pub const POWER_PLACE: usize = 6;
pub const CORES_PLACE: usize = 4;

/// Maps a tool key to its screen, or `None` if no screen exists for it yet.
pub fn tool_screen(key: &str) -> Option<Shown> {
    match key {
        crate::home_card::CORES => Some(Shown::Cores),
        crate::home_card::THEMES => Some(Shown::Themes),
        "shaders" => Some(Shown::Settings),
        "debug" => Some(Shown::Debug),
        crate::home_card::SCRAPER | crate::home_card::CHEATS => Some(Shown::Tool),
        _ if crate::tools::jobs::tools().iter().any(|t| t == key) => Some(Shown::Tool),
        _ => None,
    }
}

/// A tool's screen with the tool named, by its key; none for a tool with no screen.
fn open_tool(key: &str) -> Option<(Shown, Option<String>)> {
    tool_screen(key).map(|shown| (shown, (shown == Shown::Tool).then(|| key.to_owned())))
}

/// The grid's List card and the search, by the actions that open them.
pub const LIST: &str = "list";
pub const SEARCH: &str = "search";
/// The quick menu asked for from any Big Picture screen, as a theme's controller pill asks for it.
pub const QUICK_MENU: &str = "quickMenu";
/// A shoulder on the keyboard: the focus to the results (the covers, a tool's rows), while there are any.
pub const TO_GRID: &str = "toGrid";

/// Moves docked-search focus between keys and results on shoulders (EmuSen_Qt.md §7.6, R-20261111-31).
pub fn search_shoulder(on_keys: bool, key: &str) -> Option<bool> {
    match (on_keys, key) {
        (true, TO_GRID) => Some(false),
        (false, k) if k == PREVIOUS || k == NEXT => Some(true),
        _ => None,
    }
}

/// The console `consoleOptions:<console>` names (Eclipse's X, EclipseConsoles:94); none for every other action.
pub fn console_options(action: &str) -> Option<&str> {
    action.strip_prefix(crate::help::CONSOLE_OPTIONS)?.strip_prefix(':').filter(|c| !c.is_empty())
}

/// Settings' door to the Themes tab, by its name in the screen's description.
pub const THEMES: &str = "themes";
/// Settings' door to the cheats of the game last played: that game's page, opened at Options' Cheats.
pub const CHEATS: &str = crate::game_page::CHEATS;

/// Resolves a Settings door key to a tool screen or the last played game's Cheats page.
fn settings_door(key: &str) -> Option<(Shown, Option<String>)> {
    if let Some(tool) = key.strip_prefix("tool:") {
        return open_tool(tool);
    }
    if key == CHEATS {
        return Some((Shown::Page, Some(CHEATS.to_owned())));
    }
    open_tool(key)
}

/// The Pause Card's Controllers ▸ Bindings: Settings' drawing page over the card, B back to it (EmuSen_Interface.md §20.3).
pub const CARD_BINDINGS: &str = crate::settings_controllers::CARD_BINDINGS;

/// Computes the next screen and optional grid/card key for an ask, or `None` if unchanged.
pub fn step(shown: Shown, ask: &Ask) -> Option<(Shown, Option<String>)> {
    step_at(shown, "", ask)
}

/// As `step`, with the shown screen's current key `at` so top-level Library maps to `"library"`.
pub fn step_at(shown: Shown, at: &str, ask: &Ask) -> Option<(Shown, Option<String>)> {
    match (shown, ask) {
        (_, Ask::Section(key)) => crate::sections::opened_at(shown, at, key).map(|s| (s.screen, s.at.map(str::to_owned))),
        (Shown::Home, Ask::Place(0)) => Some((Shown::Consoles, None)),
        (Shown::Home, Ask::Place(SETTINGS_PLACE)) => Some((Shown::Settings, None)),
        (Shown::Home, Ask::Place(POWER_PLACE)) => Some((Shown::HomeCard, Some(crate::home_card::POWER.to_owned()))),
        (Shown::Home | Shown::Grid | Shown::SearchGrid | Shown::HomeCard, Ask::Act(key)) if key == GAME_PAGE => Some((Shown::Page, None)),
        (Shown::Home, Ask::Act(key)) if key == SEARCH => Some((Shown::Search, Some(crate::library::ALL.to_owned()))),
        // Start on Home opens the Home card at its first page (decided 2026-11-11).
        (Shown::Home, Ask::Act(key)) if key == HOME => Some((Shown::HomeCard, Some(crate::home_card::FIRST.to_owned()))),
        (Shown::Consoles | Shown::Grid | Shown::Search | Shown::SearchGrid, Ask::Act(key)) if key == HOME => Some((Shown::Home, None)),
        (Shown::HomeCard, Ask::Back | Ask::Close) => Some((Shown::Home, None)),
        (Shown::HomeCard, Ask::Act(key)) if key == SEARCH => Some((Shown::Search, Some(crate::library::ALL.to_owned()))),
        (Shown::HomeCard, Ask::Act(key)) if key == crate::home_card::LIBRARY => Some((Shown::Grid, Some(crate::library::ALL.to_owned()))),
        (Shown::HomeCard, Ask::Act(key)) if key == crate::home_card::SETTINGS => Some((Shown::Settings, None)),
        (Shown::HomeCard, Ask::Act(key)) => card_act(false, key),
        (Shown::Settings, Ask::Back) => Some((Shown::Home, None)),
        (Shown::Settings | Shown::Themes, Ask::Act(key)) if key == HOME => Some((Shown::Home, None)),
        (Shown::Settings, Ask::Act(key)) if key == THEMES => Some((Shown::Themes, None)),
        (Shown::Settings, Ask::Act(key)) => settings_door(key),
        // The Themes tab is a page of Settings: B goes back to it.
        (Shown::Themes, Ask::Back) => Some((Shown::Settings, None)),
        (Shown::Grid, Ask::Act(key)) if key == LIST => Some((Shown::List, None)),
        (Shown::List, Ask::Back | Ask::Close) => Some((Shown::Grid, None)),
        (Shown::List, Ask::Act(key)) if key == SEARCH => Some((Shown::Search, None)),
        // A console started from its Start Console page is the game's screen, as a game's launch asks for it first.
        (Shown::List, Ask::Act(key)) if crate::home_card::console_to_start(key).is_some() => Some((Shown::Game, None)),
        // Every other action of the List card is the grid's, and the card closes on it.
        (Shown::List, Ask::Act(_)) => Some((Shown::Grid, None)),
        // The keyboard closed, by X keeping the words or by B on an empty field: the grid.
        (Shown::Search, Ask::Back) => Some((Shown::Grid, None)),
        // The shoulders move the focus between the keyboard and the covers, the keyboard staying docked.
        (Shown::Search, Ask::Act(key)) if search_shoulder(true, key) == Some(false) => Some((Shown::SearchGrid, None)),
        (Shown::SearchGrid, Ask::Act(key)) if search_shoulder(false, key) == Some(true) => Some((Shown::Search, None)),
        (Shown::Search, Ask::Keys(false)) => Some((Shown::SearchGrid, None)),
        (Shown::SearchGrid, Ask::Keys(true)) => Some((Shown::Search, None)),
        // From the covers B is the grid's: the search cleared first (GameModel), then Choose a console.
        (Shown::SearchGrid, Ask::Back) => Some((Shown::Consoles, None)),
        (Shown::SearchGrid, Ask::Act(key)) if key == LIST => Some((Shown::List, None)),
        (Shown::Consoles, Ask::Open(key)) => Some((Shown::Grid, Some(key.clone()))),
        (Shown::Consoles, Ask::Act(key)) if key == crate::library::FAVOURITES => Some((Shown::Grid, Some(key.clone()))),
        (Shown::Consoles, Ask::Act(key)) if console_options(key).is_some() => Some((Shown::Settings, None)),
        (Shown::Consoles, Ask::Back) => Some((Shown::Home, None)),
        (Shown::Grid, Ask::Back) => Some((Shown::Consoles, None)),
        (Shown::Home | Shown::Grid | Shown::Pause | Shown::List | Shown::Search | Shown::SearchGrid, Ask::Play) => Some((Shown::Game, None)),
        (Shown::Game, Ask::Menu) => Some((Shown::Pause, None)),
        (Shown::Pause, Ask::Act(key)) if key == CARD_BINDINGS => Some((Shown::Settings, None)),
        (Shown::Pause, Ask::Act(key)) if key == crate::home_card::CHEATS => Some((Shown::Tool, Some(crate::home_card::CHEATS.to_owned()))),
        (Shown::Game | Shown::Pause, Ask::Library) => Some((Shown::Home, None)),
        (Shown::Game | Shown::Pause, Ask::Closed) => Some((Shown::Home, None)),
        (Shown::Home, Ask::Place(at)) if (1..=crate::words::HOME_TOOLS.len()).contains(at) => open_tool(crate::words::HOME_TOOLS[at - 1]),
        (Shown::Cores | Shown::Tool, Ask::Back) => Some((Shown::Home, None)),
        _ => None,
    }
}

/// Resolves Home card row actions other than Settings and Game Page (EmuSen_Qt.md §7.9).
fn card_act(themed: bool, key: &str) -> Option<(Shown, Option<String>)> {
    if let Some(tool) = open_tool(key) {
        return Some(tool);
    }
    let shown = match key {
        crate::home_card::RESUME => Shown::Game,
        _ if crate::home_card::console_to_start(key).is_some() => Shown::Game,
        _ => library_of(themed),
    };
    Some((shown, None))
}

/// Computes the Back destination from Cores, Themes, Tool, or Debug based on what opened it.
pub fn tool_back(themed: bool, opened_over: Option<Shown>, shown: Shown, ask: &Ask) -> Option<Shown> {
    match (opened_over, shown, ask) {
        (Some(Shown::Settings), Shown::Cores | Shown::Themes | Shown::Tool | Shown::Debug, Ask::Back) => Some(Shown::Settings),
        (Some(Shown::Tools), Shown::Cores | Shown::Themes | Shown::Tool | Shown::Debug, Ask::Back) => Some(Shown::Tools),
        (Some(Shown::Page), Shown::Tool, Ask::Back) => Some(Shown::Page),
        (Some(Shown::Pause), Shown::Tool | Shown::Debug, Ask::Back) => Some(Shown::Pause),
        (Some(Shown::HomeCard), Shown::Cores | Shown::Themes | Shown::Tool | Shown::Debug, Ask::Back) => Some(library_of(themed)),
        // A tool the quick menu opened over a library screen, an ES-DE theme's among them, returns to that screen.
        (Some(origin @ (Shown::Consoles | Shown::Grid | Shown::Search | Shown::SearchGrid | Shown::Collections | Shown::Esde)), Shown::Cores | Shown::Themes | Shown::Tool | Shown::Debug, Ask::Back) => {
            Some(origin)
        }
        (Some(origin), Shown::Debug, Ask::Back) => Some(origin),
        (_, Shown::Cores | Shown::Tool | Shown::Debug, Ask::Back) => Some(library_of(themed)),
        _ => None,
    }
}

/// Eclipse's quick menu over `origin`: Start on a game's page opens it, and B or Start returns to `origin`.
pub fn quick_menu_step(eclipse: bool, themed: bool, was: Shown, origin: Shown, ask: &Ask) -> Option<(Shown, Option<String>)> {
    if !eclipse || themed {
        return None;
    }
    match (was, ask) {
        (Shown::Page, Ask::Act(key)) if key == HOME || key == QUICK_MENU => Some((Shown::HomeCard, Some(crate::home_card::FIRST.to_owned()))),
        (Shown::HomeCard, Ask::Back | Ask::Close) if origin != Shown::HomeCard => Some((origin, None)),
        _ => None,
    }
}

/// The game's page by the help bar's action that opens it.
pub const GAME_PAGE: &str = crate::help::GAME_PAGE;

/// Returns the screen B on a game's page returns to, collapsing HomeCard to the library screen.
pub fn page_origin(themed: bool, opened_over: Shown) -> Shown {
    match opened_over {
        Shown::HomeCard => library_of(themed),
        other => other,
    }
}

/// Resolves exits from a game's page: Back to origin, Start to library, Play to game, or trail links.
pub fn page_step(themed: bool, origin: Shown, ask: &Ask) -> Option<Shown> {
    match ask {
        Ask::Back => Some(origin),
        Ask::Act(key) if key == HOME => Some(library_of(themed)),
        Ask::Act(key) if key == crate::home_card::CHEATS => Some(Shown::Tool),
        Ask::Play => Some(Shown::Game),
        // A theme's trail opens a section without a fixed key, Consoles internally, or a console's games.
        Ask::Section(key) if key == "consoles" => Some(Shown::Consoles),
        Ask::Section(key) => crate::sections::by_key(key).filter(|s| s.at.is_none() && s.page.is_none()).map(|s| s.screen),
        Ask::Open(_) => Some(Shown::Grid),
        _ => None,
    }
}

/// The library's screen of a look: Home for the own look, the theme's view for an ES-DE theme.
pub fn library_of(themed: bool) -> Shown {
    if themed {
        Shown::Esde
    } else {
        Shown::Home
    }
}

/// As `step`, substituting the ES-DE view for Home, Consoles, and Grid when themed (EmuSen_Qt.md §4.6).
pub fn step_in(themed: bool, shown: Shown, ask: &Ask) -> Option<(Shown, Option<String>)> {
    step_in_at(themed, "", shown, ask)
}

/// Records whether playback already started and which screen/grid key should regain focus on exit or cancel.
pub(super) fn record_play_origin(themed: bool, was: Shown, current_key: &str, ask: &Ask) -> (bool, Option<Shown>, String) {
    let origin = match was {
        Shown::List | Shown::HomeCard => library_of(themed),
        other => other,
    };
    let origin_key = if origin == Shown::Grid { current_key.to_owned() } else { String::new() };
    (*ask == Ask::ResumePlay, Some(origin), origin_key)
}

/// Returns the screen `B` returns to from `Shown::Grid` based on how it was entered.
pub(super) fn grid_origin_for(was: Shown, ask: &Ask) -> Shown {
    match was {
        Shown::Consoles if !matches!(ask, Ask::Section(_)) => Shown::Consoles,
        Shown::Collections if !matches!(ask, Ask::Section(_)) => Shown::Collections,
        Shown::Home | Shown::HomeCard | Shown::Tools => Shown::Home,
        _ if matches!(ask, Ask::Section(_)) => Shown::Home,
        _ => Shown::Consoles,
    }
}

pub(super) fn is_fresh_grid_entry(was: Shown, shown: Shown, ask: &Ask) -> bool {
    let keep_origin = matches!(was, Shown::List | Shown::Search | Shown::SearchGrid | Shown::Game | Shown::Pause)
        || (was == Shown::Page && *ask == Ask::Back)
        || (was == Shown::HomeCard && matches!(ask, Ask::Back | Ask::Close));
    shown == Shown::Grid && was != Shown::Grid && !keep_origin
}

pub(super) fn next_grid_origin(was: Shown, shown: Shown, ask: &Ask, current: Option<Shown>) -> Option<Shown> {
    if shown == Shown::Grid && was != Shown::Grid {
        if is_fresh_grid_entry(was, shown, ask) { Some(grid_origin_for(was, ask)) } else { current }
    } else if matches!(shown, Shown::Grid | Shown::List | Shown::Search | Shown::SearchGrid | Shown::Page | Shown::Game | Shown::Pause | Shown::HomeCard) {
        current
    } else {
        None
    }
}

/// Returns the destination screen and optional grid key when exiting Game/Pause.
pub(super) fn exit_origin(big_screen: bool, eclipse: bool, themed: bool, play_origin: Option<Shown>, play_origin_key: &str, play_started: bool, ask: &Ask) -> Option<(Shown, Option<String>)> {
    if big_screen && eclipse && !themed {
        if matches!(ask, Ask::Failed | Ask::Closed | Ask::Library) {
            let origin = play_origin.unwrap_or(Shown::Home);
            let key = (origin == Shown::Grid && !play_origin_key.is_empty()).then(|| play_origin_key.to_owned());
            return Some((origin, key));
        }
        return None;
    }
    close_origin(themed, play_origin, play_started, ask).map(|s| (s, None))
}

/// Returns the destination screen for a failure or unstarted close from Game/Pause.
pub(super) fn close_origin(themed: bool, play_origin: Option<Shown>, play_started: bool, ask: &Ask) -> Option<Shown> {
    if *ask == Ask::Failed || (*ask == Ask::Closed && !play_started) {
        Some(play_origin.unwrap_or_else(|| library_of(themed)))
    } else {
        None
    }
}

fn step_in_at(themed: bool, at: &str, shown: Shown, ask: &Ask) -> Option<(Shown, Option<String>)> {
    let own = matches!(shown, Shown::Home | Shown::Consoles | Shown::Grid | Shown::Search | Shown::SearchGrid | Shown::Collections | Shown::Tools);
    match (themed, shown, ask) {
        (true, _, Ask::Restyled) if own => Some((Shown::Esde, None)),
        (false, Shown::Esde, Ask::Restyled) => Some((Shown::Home, None)),
        (_, _, Ask::Restyled) => None,
        (false, ..) => step_at(shown, at, ask),
        // Start opens the Home card at its first page; B at the ES-DE view stays inside the view (decided 2026-11-08).
        (true, Shown::Esde, Ask::Act(key)) if key == HOME => Some((Shown::HomeCard, Some(crate::home_card::FIRST.to_owned()))),
        (true, Shown::Esde | Shown::HomeCard, Ask::Act(key)) if key == GAME_PAGE => Some((Shown::Page, None)),
        (true, Shown::Esde, Ask::Act(key)) if key == LIST => Some((Shown::List, None)),
        (true, Shown::Esde | Shown::List | Shown::Pause, Ask::Play) => Some((Shown::Game, None)),
        (true, Shown::HomeCard, Ask::Act(key)) if key == crate::home_card::SETTINGS => Some((Shown::Settings, None)),
        (true, Shown::HomeCard, Ask::Act(key)) => card_act(true, key),
        (true, Shown::List, Ask::Act(key)) if crate::home_card::console_to_start(key).is_some() => Some((Shown::Game, None)),
        (true, Shown::Settings, Ask::Back) => Some((Shown::Esde, None)),
        (true, Shown::Settings | Shown::Themes, Ask::Act(key)) if key == HOME => Some((Shown::Esde, None)),
        (true, Shown::Settings, Ask::Act(key)) if key == THEMES => Some((Shown::Themes, None)),
        (true, Shown::Settings, Ask::Act(key)) => settings_door(key),
        (true, Shown::Themes, Ask::Back) => Some((Shown::Settings, None)),
        // The cards close to the theme's view on B, Start or any of their actions, which the host carries out.
        (true, Shown::HomeCard | Shown::List, Ask::Back | Ask::Close | Ask::Act(_)) => Some((Shown::Esde, None)),
        (true, Shown::Game, Ask::Menu) => Some((Shown::Pause, None)),
        (true, Shown::Pause, Ask::Act(key)) if key == CARD_BINDINGS => Some((Shown::Settings, None)),
        (true, Shown::Pause, Ask::Act(key)) if key == crate::home_card::CHEATS => Some((Shown::Tool, Some(crate::home_card::CHEATS.to_owned()))),
        (true, Shown::Game | Shown::Pause, Ask::Library) => Some((Shown::Esde, None)),
        (true, Shown::Game | Shown::Pause, Ask::Closed) => Some((Shown::Esde, None)),
        _ => None,
    }
}

pub(super) fn eclipse_section_at(shown: Shown, _key: &str) -> Option<&'static str> {
    match shown {
        Shown::Home => Some(HOME),
        Shown::Consoles => Some("library"),
        Shown::Collections => Some("collections"),
        Shown::Settings => Some("settings"),
        _ => None,
    }
}

/// Eclipse-aware screen step, routing Collections hub when `eclipse` is active.
pub fn step_in_look(eclipse: bool, themed: bool, shown: Shown, ask: &Ask) -> Option<(Shown, Option<String>)> {
    step_in_look_at(eclipse, themed, shown, "", ask)
}

/// As `step_in_look`, carrying Grid's `at` key so top-level Library maps to `"library"`.
pub fn step_in_look_at(eclipse: bool, themed: bool, shown: Shown, at: &str, ask: &Ask) -> Option<(Shown, Option<String>)> {
    if matches!(ask, Ask::GamePage(_)) && matches!(shown, Shown::SearchGrid | Shown::Grid | Shown::Home | Shown::HomeCard) {
        return Some((Shown::Page, None));
    }
    if !eclipse || themed {
        return step_in_at(themed, at, shown, ask);
    }
    match (shown, ask) {
        (_, Ask::Section(key)) => {
            let current = eclipse_section_at(shown, at)?;
            if current == key.as_str() {
                return None;
            }
            match key.as_str() {
                HOME => Some((Shown::Home, None)),
                "library" => Some((Shown::Consoles, None)),
                "collections" => Some((Shown::Collections, None)),
                "settings" => Some((Shown::Settings, None)),
                "consoles" => Some((Shown::Consoles, None)),
                _ => None,
            }
        }
        // Start opens the quick menu over the screen shown, which B returns to.
        (
            Shown::Home | Shown::Consoles | Shown::Grid | Shown::Search | Shown::SearchGrid | Shown::Settings | Shown::Themes | Shown::Collections | Shown::Tools,
            Ask::Act(key),
        ) if key == HOME || key == QUICK_MENU => Some((Shown::HomeCard, Some(crate::home_card::FIRST.to_owned()))),
        (Shown::HomeCard, Ask::Act(key)) if key == HOME => Some((Shown::Home, None)),
        (Shown::HomeCard, Ask::Act(key)) if key == crate::home_card::LIBRARY => Some((Shown::Consoles, None)),
        (Shown::Collections, Ask::Open(key)) => Some((Shown::Grid, Some(key.clone()))),
        (Shown::Collections | Shown::Tools, Ask::Back) => Some((Shown::Home, None)),
        (Shown::Tools, Ask::Act(key)) if key == THEMES || key == "cards" || key == "shaders" => Some((Shown::Settings, None)),
        (Shown::Tools, Ask::Act(key)) if key == crate::home_card::SETTINGS => Some((Shown::Settings, None)),
        (Shown::Tools, Ask::Act(key)) if console_options(key).is_some() => Some((Shown::Settings, None)),
        (Shown::Tools, Ask::Act(key)) => open_tool(key),
        _ => step_in_at(false, at, shown, ask),
    }
}

/// Returns the adjacent shelf key from `rows` around `current` when stepping by `delta`.
pub fn neighbour_shelf(rows: &[crate::library::LibraryRow], current: &str, delta: i32) -> Option<String> {
    if rows.len() < 2 {
        return None;
    }
    let at = rows.iter().position(|r| r.key == current)?;
    let next = (at as isize + delta as isize).rem_euclid(rows.len() as isize) as usize;
    Some(rows[next].key.clone())
}

/// Eclipse's Game Selection shelf step: from All Games or a console, LB / RB walks only All Games and the consoles.
pub fn eclipse_neighbour_shelf(rows: &[crate::library::LibraryRow], current: &str, delta: i32) -> Option<String> {
    let walkable = |r: &crate::library::LibraryRow| r.key == crate::library::ALL || r.kind == Some(crate::library::Kind::Console);
    if !rows.iter().any(|r| r.key == current && walkable(r)) {
        return neighbour_shelf(rows, current, delta);
    }
    let shelves: Vec<crate::library::LibraryRow> = rows.iter().filter(|r| walkable(r)).cloned().collect();
    neighbour_shelf(&shelves, current, delta)
}

/// Face-aware screen step allowing Desktop launches and Game Page transitions from any non-running Desktop view.
pub fn step_for_face(big_screen: bool, eclipse: bool, themed: bool, shown: Shown, ask: &Ask) -> Option<(Shown, Option<String>)> {
    step_for_face_at(big_screen, eclipse, themed, shown, "", ask)
}

/// As `step_for_face`, carrying Grid's active shelf key `at`.
pub fn step_for_face_at(big_screen: bool, eclipse: bool, themed: bool, shown: Shown, at: &str, ask: &Ask) -> Option<(Shown, Option<String>)> {
    if let Ask::DesktopDoor(key) = ask {
        return settings_door(key);
    }
    if let Ask::DesktopTool(key) = ask {
        return open_tool(key);
    }
    if !big_screen {
        match ask {
            Ask::Play
                if matches!(
                    shown,
                    Shown::Home
                        | Shown::Consoles
                        | Shown::Grid
                        | Shown::Pause
                        | Shown::List
                        | Shown::Search
                        | Shown::SearchGrid
                        | Shown::Settings
                        | Shown::Themes
                        | Shown::Collections
                        | Shown::Tools
                        | Shown::Cores
                        | Shown::Tool
                        | Shown::Esde
                        | Shown::Page
                ) =>
            {
                return Some((Shown::Game, None));
            }
            Ask::GamePage(_) if shown != Shown::Game => return Some((Shown::Page, None)),
            _ => {}
        }
    }
    step_in_look_at(eclipse, themed, shown, at, ask)
}

pub(super) fn settings_tool_for(was: Shown, shown: Shown, existing: &str, ask: &Ask) -> String {
    if shown != Shown::Settings {
        return String::new();
    }
    if matches!(was, Shown::Tools | Shown::HomeCard) {
        return match ask {
            Ask::Act(k) if k == THEMES => THEMES,
            Ask::Act(k) if k == "cards" => "cards",
            Ask::Act(k) if k == "shaders" => "shaders",
            _ => "",
        }
        .to_owned();
    }
    if was == Shown::Settings { existing.to_owned() } else { String::new() }
}
