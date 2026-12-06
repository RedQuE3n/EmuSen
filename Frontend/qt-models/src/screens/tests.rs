use super::rules::{
    close_origin, eclipse_section_at, exit_origin, grid_origin_for, is_fresh_grid_entry, next_grid_origin, record_play_origin, settings_tool_for,
};
use super::*;
use crate::help::{HOME, NEXT, PREVIOUS};

#[test]
fn desktop_face_allows_play_and_game_page_from_any_non_running_screen() {
    for screen in [
        Shown::Home,
        Shown::Consoles,
        Shown::Grid,
        Shown::Pause,
        Shown::Settings,
        Shown::Tools,
        Shown::Tool,
        Shown::Cores,
        Shown::Themes,
        Shown::Esde,
    ] {
        assert_eq!(step_for_face(false, true, false, screen, &Ask::Play), Some((Shown::Game, None)));
        assert_eq!(
            step_for_face(false, true, false, screen, &Ask::GamePage("/rom/Game.sfc".to_owned())),
            Some((Shown::Page, None))
        );
    }
    assert_eq!(step_for_face(false, true, false, Shown::Game, &Ask::GamePage("/rom/Game.sfc".to_owned())), None);
    assert_eq!(step_for_face(true, true, false, Shown::Consoles, &Ask::Play), None);
    assert_eq!(step_for_face(true, true, false, Shown::Settings, &Ask::GamePage("/rom/Game.sfc".to_owned())), None);
}

#[test]
fn desktop_game_page_returns_to_library_of_look() {
    assert_eq!(page_origin(false, Shown::HomeCard), Shown::Home);
    assert_eq!(library_of(false), Shown::Home);
    assert_eq!(library_of(true), Shown::Esde);
}

#[test]
fn eclipse_library_opens_console_selection_and_game_selection_walks_shelves() {
    assert_eq!(eclipse_section_at(Shown::Grid, crate::library::ALL), None);
    assert_eq!(eclipse_section_at(Shown::Grid, "snes"), None);
    assert_eq!(eclipse_section_at(Shown::Settings, ""), Some("settings"));
    assert_eq!(eclipse_section_at(Shown::Consoles, ""), Some("library"));
    assert_eq!(step_in_look_at(true, false, Shown::Grid, crate::library::ALL, &Ask::Act(PREVIOUS.into())), None);
    assert_eq!(step_in_look_at(true, false, Shown::Grid, crate::library::ALL, &Ask::Act(NEXT.into())), None);
    assert_eq!(step_in_look_at(true, false, Shown::Home, "", &Ask::Section("library".into())), Some((Shown::Consoles, None)));
    assert_eq!(step_in_look_at(true, false, Shown::Settings, "", &Ask::Section("library".into())), Some((Shown::Consoles, None)));
    assert_eq!(step_in_look_at(true, false, Shown::Consoles, "", &Ask::Section("library".into())), None);
    assert_eq!(step_in_look_at(true, false, Shown::Home, "", &Ask::Section("settings".into())), Some((Shown::Settings, None)));
    assert_eq!(step_in_look_at(true, false, Shown::Settings, "", &Ask::Section("home".into())), Some((Shown::Home, None)));
    assert_eq!(step_in_look_at(true, false, Shown::Settings, "", &Ask::Section("collections".into())), Some((Shown::Collections, None)));
    assert_eq!(step_in_look_at(true, false, Shown::Settings, "", &Ask::Section("settings".into())), None);
    assert_eq!(step_in_look_at(true, false, Shown::Grid, crate::library::ALL, &Ask::Section("tools".into())), None);
    assert_eq!(step_in_look_at(true, false, Shown::Grid, crate::library::ALL, &Ask::Section("library".into())), None);
    assert_eq!(step_in_look_at(true, false, Shown::Grid, "snes", &Ask::Act(PREVIOUS.into())), None);
    assert_eq!(step(Shown::Settings, &Ask::Act("tool:cheats".into())), Some((Shown::Tool, Some("cheats".into()))));
    assert_eq!(tool_back(false, Some(Shown::Settings), Shown::Tool, &Ask::Back), Some(Shown::Settings));
    assert_eq!(tool_back(false, Some(Shown::Settings), Shown::Cores, &Ask::Back), Some(Shown::Settings));
    assert_eq!(tool_back(false, Some(Shown::Settings), Shown::Themes, &Ask::Back), Some(Shown::Settings));
    assert_eq!(tool_back(false, Some(Shown::Settings), Shown::Debug, &Ask::Back), Some(Shown::Settings));
}

#[test]
fn eclipse_tools_route_themes_and_cards_to_settings_and_return_to_tools() {
    assert_eq!(step_in_look_at(true, false, Shown::Tools, "", &Ask::Act(THEMES.into())), Some((Shown::Settings, None)));
    assert_eq!(step_in_look_at(true, false, Shown::Tools, "", &Ask::Act("cards".into())), Some((Shown::Settings, None)));
    assert_eq!(tool_back(false, Some(Shown::Tools), Shown::Tool, &Ask::Back), Some(Shown::Tools));
    assert_eq!(tool_back(false, Some(Shown::Tools), Shown::Cores, &Ask::Back), Some(Shown::Tools));
}

#[test]
fn play_origin_restores_launch_screen_until_playback_starts() {
    for origin in [Shown::Grid, Shown::Page, Shown::SearchGrid, Shown::Consoles] {
        let key = if origin == Shown::Grid { "psx" } else { "" };
        let (started, saved, saved_key) = record_play_origin(false, origin, key, &Ask::Play);
        assert!(!started);
        assert_eq!(saved, Some(origin));
        assert_eq!(saved_key, key);
        assert_eq!(close_origin(false, saved, false, &Ask::Failed), Some(origin));
        assert_eq!(close_origin(false, saved, false, &Ask::Closed), Some(origin));
        assert_eq!(close_origin(false, saved, true, &Ask::Closed), None);
    }
    assert_eq!(record_play_origin(false, Shown::List, "", &Ask::Act("console:snes".into())), (false, Some(Shown::Home), String::new()));
    assert_eq!(record_play_origin(true, Shown::HomeCard, "", &Ask::Act("console:snes".into())), (false, Some(Shown::Esde), String::new()));
    assert_eq!(record_play_origin(false, Shown::Home, "", &Ask::ResumePlay), (true, Some(Shown::Home), String::new()));
    assert_eq!(record_play_origin(false, Shown::Grid, "psx", &Ask::ResumePlay), (true, Some(Shown::Grid), "psx".to_owned()));
}

#[test]
fn exit_origin_returns_to_launch_screen_and_grid_key_in_big_picture() {
    // Launching from Home returns to Home on Quit, Back to Library, and Failed in Eclipse Big Picture.
    for ask in [Ask::Closed, Ask::Library, Ask::Failed] {
        assert_eq!(exit_origin(true, true, false, Some(Shown::Home), "", true, &ask), Some((Shown::Home, None)));
    }
    // Launching from Grid("psx") returns to Grid("psx") on Quit, Back to Library, and Failed even after gameplay started.
    for ask in [Ask::Closed, Ask::Library, Ask::Failed] {
        assert_eq!(exit_origin(true, true, false, Some(Shown::Grid), "psx", true, &ask), Some((Shown::Grid, Some("psx".to_owned()))));
    }
    // Fallback when no origin was recorded returns to Home.
    assert_eq!(exit_origin(true, true, false, None, "", true, &Ask::Closed), Some((Shown::Home, None)));
    // Non-exit asks (e.g. Menu) do not trigger exit_origin.
    assert_eq!(exit_origin(true, true, false, Some(Shown::Grid), "psx", true, &Ask::Menu), None);
    // Reference (!eclipse), Desktop (!big_screen), and ES-DE keep existing close_origin semantics after playback starts.
    assert_eq!(exit_origin(true, false, false, Some(Shown::Grid), "psx", true, &Ask::Closed), None);
    assert_eq!(exit_origin(true, false, false, Some(Shown::Grid), "psx", true, &Ask::Library), None);
    assert_eq!(exit_origin(false, true, false, Some(Shown::Grid), "psx", true, &Ask::Closed), None);
    assert_eq!(exit_origin(false, true, false, Some(Shown::Grid), "psx", true, &Ask::Library), None);
    assert_eq!(exit_origin(true, true, true, Some(Shown::Esde), "", true, &Ask::Closed), None);
    assert_eq!(exit_origin(true, true, true, Some(Shown::Esde), "", false, &Ask::Failed), Some((Shown::Esde, None)));
    assert!(is_fresh_grid_entry(Shown::Consoles, Shown::Grid, &Ask::Open("all".into())));
    assert!(!is_fresh_grid_entry(Shown::Pause, Shown::Grid, &Ask::Library));
}

#[test]
fn library_back_origin_tracks_home_consoles_and_collections() {
    assert_eq!(grid_origin_for(Shown::Home, &Ask::Section("library".into())), Shown::Home);
    assert_eq!(grid_origin_for(Shown::Consoles, &Ask::Section("library".into())), Shown::Home);
    assert_eq!(grid_origin_for(Shown::Consoles, &Ask::Open("snes".into())), Shown::Consoles);
    assert_eq!(grid_origin_for(Shown::Collections, &Ask::Open("favs".into())), Shown::Collections);
    assert_eq!(grid_origin_for(Shown::Tools, &Ask::Section("library".into())), Shown::Home);

    // Preserve grid_origin across launch failure/cancel and clean return from Page, clearing once settled or exited.
    let origin = next_grid_origin(Shown::Collections, Shown::Grid, &Ask::Open("favs".into()), None);
    assert_eq!(origin, Some(Shown::Collections));
    let in_game = next_grid_origin(Shown::Grid, Shown::Game, &Ask::Play, origin);
    assert_eq!(in_game, Some(Shown::Collections));
    let after_fail = next_grid_origin(Shown::Game, Shown::Grid, &Ask::Failed, in_game);
    assert_eq!(after_fail, Some(Shown::Collections));
    assert_eq!(next_grid_origin(Shown::Grid, Shown::Page, &Ask::GamePage("g".into()), origin), Some(Shown::Collections));
    assert_eq!(next_grid_origin(Shown::Page, Shown::Grid, &Ask::Back, origin), Some(Shown::Collections));
    assert_eq!(next_grid_origin(Shown::Page, Shown::Grid, &Ask::Open("snes".into()), origin), Some(Shown::Consoles));
    assert_eq!(next_grid_origin(Shown::Game, Shown::Home, &Ask::Closed, in_game), None);
}

#[test]
fn home_card_and_tools_shaders_route_to_settings_and_set_settings_tool() {
    assert_eq!(step(Shown::HomeCard, &Ask::Act("shaders".into())), Some((Shown::Settings, None)));
    assert_eq!(settings_tool_for(Shown::HomeCard, Shown::Settings, "", &Ask::Act("shaders".into())), "shaders");
    assert_eq!(settings_tool_for(Shown::Tools, Shown::Settings, "", &Ask::Act("shaders".into())), "shaders");
    assert_eq!(settings_tool_for(Shown::HomeCard, Shown::Settings, "", &Ask::Act(crate::home_card::SETTINGS.into())), "");
    assert_eq!(settings_tool_for(Shown::Settings, Shown::Settings, "shaders", &Ask::Back), "shaders");
    assert_eq!(settings_tool_for(Shown::Settings, Shown::Home, "shaders", &Ask::Back), "");
}

#[test]
fn eclipse_quick_menu_opens_over_every_screen_and_returns_to_it() {
    let first = Some((Shown::HomeCard, Some(crate::home_card::FIRST.to_owned())));
    for under in [Shown::Home, Shown::Consoles, Shown::Grid, Shown::Search, Shown::SearchGrid, Shown::Settings, Shown::Themes, Shown::Collections, Shown::Tools] {
        assert_eq!(step_in_look_at(true, false, under, "", &Ask::Act(HOME.into())), first, "Start over {under:?}");
        assert_eq!(step_in_look_at(true, false, under, "", &Ask::Act(QUICK_MENU.into())), first, "the pill over {under:?}");
        assert_eq!(quick_menu_step(true, false, Shown::HomeCard, under, &Ask::Back), Some((under, None)), "B back to {under:?}");
        assert_eq!(quick_menu_step(true, false, Shown::HomeCard, under, &Ask::Close), Some((under, None)), "Start back to {under:?}");
    }
    assert_eq!(quick_menu_step(true, false, Shown::Page, Shown::Home, &Ask::Act(HOME.into())), first, "Start over a game's page");
    assert_eq!(quick_menu_step(true, false, Shown::Page, Shown::Home, &Ask::Act(QUICK_MENU.into())), first);
    assert_eq!(quick_menu_step(true, false, Shown::HomeCard, Shown::Page, &Ask::Back), Some((Shown::Page, None)));
    assert_eq!(quick_menu_step(true, false, Shown::Page, Shown::Home, &Ask::Back), None, "B on the page is the page's own");
    assert_eq!(quick_menu_step(false, false, Shown::HomeCard, Shown::Consoles, &Ask::Back), None, "the reference keeps its rule");
    assert_eq!(quick_menu_step(true, true, Shown::HomeCard, Shown::Consoles, &Ask::Back), None, "an ES-DE theme keeps its rule");
    assert_eq!(step_in_look_at(true, false, Shown::HomeCard, "", &Ask::Act(HOME.into())), Some((Shown::Home, None)));
    assert_eq!(step_in_look_at(true, false, Shown::HomeCard, "", &Ask::Act(crate::home_card::LIBRARY.into())), Some((Shown::Consoles, None)));
    assert_eq!(step(Shown::HomeCard, &Ask::Act(crate::home_card::LIBRARY.into())), Some((Shown::Grid, Some(crate::library::ALL.to_owned()))));
    assert_eq!(step(Shown::Consoles, &Ask::Act(HOME.into())), Some((Shown::Home, None)), "the reference's Start stays Home's");
}

#[test]
fn quick_menu_keeps_the_state_of_the_screen_under_it() {
    let origin = next_grid_origin(Shown::Consoles, Shown::Grid, &Ask::Open("snes".into()), None);
    let over = next_grid_origin(Shown::Grid, Shown::HomeCard, &Ask::Act(HOME.into()), origin);
    assert_eq!(over, Some(Shown::Consoles));
    assert_eq!(next_grid_origin(Shown::HomeCard, Shown::Grid, &Ask::Back, over), Some(Shown::Consoles));
    assert_eq!(next_grid_origin(Shown::HomeCard, Shown::Grid, &Ask::Close, over), Some(Shown::Consoles));
    for under in [Shown::Consoles, Shown::Grid, Shown::Search, Shown::SearchGrid, Shown::Collections] {
        assert_eq!(tool_back(false, Some(under), Shown::Cores, &Ask::Back), Some(under), "Cores back to {under:?}");
        assert_eq!(tool_back(false, Some(under), Shown::Tool, &Ask::Back), Some(under), "a tool back to {under:?}");
    }
    assert_eq!(record_play_origin(false, Shown::Consoles, "", &Ask::Act("console:snes".into())), (false, Some(Shown::Consoles), String::new()));
}

#[test]
fn debug_tool_routes_to_debug_screen_and_returns_to_origin() {
    assert_eq!(step_in_look_at(true, false, Shown::Tools, "", &Ask::Act("debug".into())), Some((Shown::Debug, None)));
    assert_eq!(step_for_face(false, true, false, Shown::Home, &Ask::DesktopTool("debug".into())), Some((Shown::Debug, None)));
    assert_eq!(tool_back(false, Some(Shown::Tools), Shown::Debug, &Ask::Back), Some(Shown::Tools));
    assert_eq!(tool_back(false, Some(Shown::Home), Shown::Debug, &Ask::Back), Some(Shown::Home));
    for tool in [Shown::Cores, Shown::Themes, Shown::Tool, Shown::Debug] {
        assert_eq!(tool_back(true, Some(Shown::Esde), tool, &Ask::Back), Some(Shown::Esde), "{tool:?} back to the ES-DE theme");
    }
}
