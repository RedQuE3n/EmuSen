//! The program's four top sections (EmuSen_Qt.md §3.4.8, R-20261115-7, R-20261128-7), without a window: order, words, and opened screens.

use emusen_qt_models::screens::{eclipse_neighbour_shelf, neighbour_shelf, step, step_in, step_in_look_at, Ask, Shown, SECTIONS};
use emusen_qt_models::{help, library, list_card, sections, words};

#[test]
fn qt_3_4_8_the_sections_are_the_four_in_order() {
    assert_eq!(sections::all().iter().map(|s| s.key).collect::<Vec<_>>(), ["home", "library", "collections", "settings"]);
    assert_eq!(sections::all().iter().map(|s| s.name).collect::<Vec<_>>(), ["Home", "Library", "Collections", "Settings & Tools"]);
    for section in sections::all() {
        assert!(words::is_fixed(section.name), "{} is one of the program's fixed words", section.name);
    }
}

#[test]
fn qt_3_4_8_the_shown_screen_names_its_section() {
    assert_eq!(sections::current(Shown::Home).map(|s| s.key), Some("home"));
    assert_eq!(sections::current(Shown::Settings).map(|s| s.key), Some("settings"));
    for other in [Shown::Consoles, Shown::Grid, Shown::List, Shown::Game, Shown::HomeCard, Shown::Esde, Shown::Tool] {
        assert_eq!(sections::current(other), None, "{other:?} draws no nav");
    }
}

#[test]
fn qt_3_4_8_each_section_opens_a_screen_the_program_has() {
    for from in [Shown::Home, Shown::Settings] {
        assert_eq!(step(from, &Ask::Section("library".into())), Some((Shown::Grid, Some(library::ALL.to_owned()))), "Library: every game");
        assert_eq!(step(from, &Ask::Section("collections".into())), Some((Shown::List, Some(library::ALL.to_owned()))), "Collections: the List card");
        assert_eq!(step(from, &Ask::Section("tools".into())), None, "Tools moved into Settings");
        assert_eq!(step(from, &Ask::Section("consoles".into())), None, "Consoles is no longer a top section");
    }
    assert_eq!(sections::by_key("collections").and_then(|s| s.page), Some(list_card::FILTER), "at its Filter page, which lists the collections");
    assert_eq!(step(Shown::Home, &Ask::Section("settings".into())), Some((Shown::Settings, None)));
    assert_eq!(step(Shown::Settings, &Ask::Section("home".into())), Some((Shown::Home, None)));
}

#[test]
fn qt_3_4_8_a_section_is_declined_where_it_cannot_open() {
    assert_eq!(step(Shown::Home, &Ask::Section("home".into())), None, "the section shown stays");
    assert_eq!(step(Shown::Settings, &Ask::Section("settings".into())), None, "the section shown stays");
    assert_eq!(step(Shown::Home, &Ask::Section("nowhere".into())), None, "a key that names no section");
    assert_eq!(step(Shown::Grid, &Ask::Section("home".into())), None, "a screen that draws no nav");
    assert_eq!(step_in(true, Shown::Esde, &Ask::Section("settings".into())), None, "an ES-DE theme's view has no sections");
}

#[test]
fn qt_3_4_8_the_help_entry_is_the_shoulders_with_no_action() {
    assert_eq!(help::SECTIONS.1, "Sections");
    assert_eq!(help::SECTIONS.2, None, "the walk steps the sections, so the entry declares nothing");
    assert_eq!(help::pair_of(help::SECTIONS.0), Some(emusen_kit_core::input::UiButton::PageDown), "drawn as LB RB");
    assert_eq!(SECTIONS.len(), sections::all().len());
}

#[test]
fn qt_3_4_8_top_level_library_at_all_maps_to_library_and_drilldown_stays_none() {
    assert_eq!(sections::current_at(Shown::Grid, library::ALL).map(|s| s.key), Some("library"));
    assert_eq!(sections::current_at(Shown::Grid, "snes"), None);
    assert_eq!(sections::opened_at(Shown::Grid, library::ALL, "home").map(|s| s.screen), Some(Shown::Home));
    assert_eq!(sections::opened_at(Shown::Grid, library::ALL, "settings").map(|s| s.screen), Some(Shown::Settings));
    assert_eq!(sections::opened_at(Shown::Grid, library::ALL, "library"), None);
    assert_eq!(sections::opened_at(Shown::Grid, "snes", "home"), None);
}

#[test]
fn eclipse_library_opens_console_selection_and_reference_library_stays_the_grid() {
    for from in [Shown::Home, Shown::Collections, Shown::Settings] {
        assert_eq!(step_in_look_at(true, false, from, "", &Ask::Section("library".into())), Some((Shown::Consoles, None)), "Eclipse Library: Console Selection");
    }
    assert_eq!(step_in_look_at(true, false, Shown::Consoles, "", &Ask::Section("library".into())), None, "the section shown stays");
    assert_eq!(step_in_look_at(true, false, Shown::Consoles, "", &Ask::Section("home".into())), Some((Shown::Home, None)));
    assert_eq!(step(Shown::Home, &Ask::Section("library".into())), Some((Shown::Grid, Some(library::ALL.to_owned()))), "Reference keeps every game");
    assert_eq!(SECTIONS[1].screen, Shown::Grid);
}

#[test]
fn eclipse_game_selection_lb_rb_walks_all_games_and_consoles_only() {
    let row = |key: &str, kind: library::Kind| library::LibraryRow { key: key.to_owned(), kind: Some(kind), ..Default::default() };
    let rows = [
        row(library::ALL, library::Kind::Place),
        row("favourites", library::Kind::Place),
        row("recent", library::Kind::Place),
        row("nes", library::Kind::Console),
        row("snes", library::Kind::Console),
    ];
    for at in [library::ALL, "nes"] {
        for key in [help::PREVIOUS, help::NEXT] {
            assert_eq!(step_in_look_at(true, false, Shown::Grid, at, &Ask::Act(key.into())), None, "LB / RB fall through to the shelf step at {at}");
        }
    }
    assert_eq!(eclipse_neighbour_shelf(&rows, library::ALL, 1).as_deref(), Some("nes"));
    assert_eq!(eclipse_neighbour_shelf(&rows, library::ALL, -1).as_deref(), Some("snes"));
    assert_eq!(eclipse_neighbour_shelf(&rows, "nes", -1).as_deref(), Some(library::ALL));
    assert_eq!(eclipse_neighbour_shelf(&rows, "snes", 1).as_deref(), Some(library::ALL));
    assert_eq!(eclipse_neighbour_shelf(&rows, "favourites", 1), neighbour_shelf(&rows, "favourites", 1), "a place keeps the full walk");
    assert_eq!(neighbour_shelf(&rows, library::ALL, 1).as_deref(), Some("favourites"), "Reference walks every shelf");
}
