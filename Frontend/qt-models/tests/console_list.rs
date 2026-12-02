//! Choose a console's chips, orders and Eclipse's Y and X in the help (EmuSen_Qt.md §3.4.9).

use emusen_qt_models::console_list::{counts, counts_v2, listed, listed_v2, plate_name, Order, OrderV2, Show, ShowV2, ORDERS, ORDERS_V2, SHOWS, SHOWS_V2};
use emusen_qt_models::help::{self, options_named, Screen};
use emusen_qt_models::library::LibraryRow;
use emusen_qt_models::words;

fn row(key: &str, maker: &str, year: i32, count: usize, favourites: usize) -> LibraryRow {
    LibraryRow { key: key.into(), name: key.into(), maker: maker.into(), year, count, favourites, ..LibraryRow::default() }
}

fn keys(rows: &[&LibraryRow]) -> Vec<String> {
    rows.iter().map(|r| r.key.clone()).collect()
}

fn library() -> Vec<LibraryRow> {
    vec![
        row("snes", "Nintendo", 1990, 214, 2),
        row("md", "Sega", 1988, 40, 0),
        row("fds", "Nintendo", 1986, 0, 0),
        row("Gb", "Nintendo", 1989, 96, 0),
        row("sms", "Sega", 1985, 0, 0),
        row("arcade", "", 1978, 12, 1),
        row("psx", "Sony", 1994, 300, 0),
    ]
}

#[test]
fn qt_3_4_9_each_chip_holds_and_counts_its_consoles_and_each_order_keeps_a_maker_s_together() {
    let all = library();
    assert_eq!(counts(&all), [7, 5, 2], "All, With games, Favourites");
    assert_eq!(keys(&listed(&all, Show::All, Order::Maker, &[])), ["snes", "fds", "Gb", "md", "sms", "arcade", "psx"]);
    assert_eq!(keys(&listed(&all, Show::WithGames, Order::Maker, &[])), ["snes", "Gb", "md", "arcade", "psx"]);
    assert_eq!(keys(&listed(&all, Show::Favourites, Order::Maker, &[])), ["snes", "arcade"]);
    assert_eq!(keys(&listed(&all, Show::All, Order::Year, &[])), ["fds", "Gb", "snes", "sms", "md", "arcade", "psx"]);
    assert_eq!(keys(&listed(&all, Show::All, Order::Name, &[])), ["fds", "Gb", "snes", "md", "sms", "arcade", "psx"]);
    assert_eq!(keys(&listed(&all, Show::All, Order::Games, &[])), ["snes", "Gb", "fds", "md", "sms", "arcade", "psx"]);
    assert_eq!((SHOWS.len(), ORDERS.len()), (words::CONSOLE_SHOWS.len(), words::CONSOLE_SORTS.len()), "a word for each");
}

#[test]
fn qt_3_4_9_eclipse_s_y_and_x_are_the_sort_and_the_console_s_options_with_their_action_lines() {
    let named = options_named(help::entries_grouped(Screen::Consoles, Some(help::MAKER), false));
    let lines = help::lines_of(Screen::Consoles, &named);
    assert!(named.contains(&(emusen_kit_core::input::UiButton::Search, words::SORT, Some(help::SORT))), "{named:?}");
    assert!(named.contains(&(emusen_kit_core::input::UiButton::Screensaver, words::OPTIONS, Some(help::CONSOLE_OPTIONS))), "{named:?}");
    assert!(lines.contains("sort Search\n") && lines.contains("consoleOptions Screensaver\n"), "{lines}");
    assert!(!lines.contains("favourites") && !lines.contains("random"), "Favourites and Random game gave way: {lines}");
    assert_eq!(help::action_lines(Screen::Consoles), help::lines_of(Screen::Consoles, help::entries(Screen::Consoles)));
    assert!(help::action_lines(Screen::Consoles).contains("random Screensaver\n"), "the own look keeps Random game");
}

#[test]
fn qt_3_4_9_a_console_s_options_go_from_choose_a_console_to_settings() {
    use emusen_qt_models::screens::{console_options, step, Ask, Shown};
    let asked = format!("{}:snes", help::CONSOLE_OPTIONS);
    assert_eq!(console_options(&asked), Some("snes"));
    assert_eq!(console_options(help::CONSOLE_OPTIONS), None, "no console named");
    assert_eq!(step(Shown::Consoles, &Ask::Act(asked.clone())), Some((Shown::Settings, None)));
    assert_eq!(step(Shown::Grid, &Ask::Act(asked)), None, "asked of Choose a console alone");
}

#[test]
fn qt_3_4_9_by_name_a_console_stands_by_the_name_its_plate_shows() {
    let full = |key: &str, name: &str, full_name: &str| LibraryRow { key: key.into(), name: name.into(), full_name: full_name.into(), maker: "Nintendo".into(), ..LibraryRow::default() };
    let all = vec![full("n64", "Nintendo 64", "Nintendo 64"), full("nes", "NES", "Nintendo Entertainment System"), full("gb", "Game Boy", "Game Boy")];
    // The full names: "Nintendo 64" before "Nintendo Entertainment System".
    assert_eq!(keys(&listed(&all, Show::All, Order::Name, &[])), ["gb", "n64", "nes"]);
    // The NES's plate showing its short name: "NES" before "Nintendo 64".
    let short = ["nes".to_owned()];
    assert_eq!(keys(&listed(&all, Show::All, Order::Name, &short)), ["gb", "nes", "n64"]);
    assert_eq!(plate_name(&all[1], &short), "NES");
    assert_eq!(plate_name(&all[1], &[]), "Nintendo Entertainment System");
    // The other orders read no names.
    assert_eq!(keys(&listed(&all, Show::All, Order::Maker, &short)), keys(&listed(&all, Show::All, Order::Maker, &[])));
}

#[test]
fn qt_3_4_9_v2_chips_filter_by_screen_and_bios_and_sort_flat_globally() {
    let mk = |key: &str, name: &str, maker: &str, year: i32, count: usize, screen: &str, starts_empty: bool| LibraryRow {
        key: key.into(),
        name: name.into(),
        full_name: name.into(),
        maker: maker.into(),
        year,
        count,
        screen: screen.into(),
        starts_empty,
        ..LibraryRow::default()
    };
    let tv = words::screen("Television");
    let lcd = words::screen("Lcd");
    let all = vec![
        mk("snes", "Super Nintendo", "Nintendo", 1990, 214, tv, false),
        mk("md", "Genesis", "Sega", 1988, 40, tv, false),
        mk("gb", "Game Boy", "Nintendo", 1989, 214, lcd, false),
        mk("gbc", "Game Boy Color", "Nintendo", 1998, 96, lcd, false),
        mk("psx", "PlayStation", "Sony", 1994, 300, tv, true),
        mk("dreamcast", "Dreamcast", "Sega", 1998, 12, tv, true),
    ];
    assert_eq!(counts_v2(&all), [6, 4, 2, 2], "Every, TV, Handheld, Bootable BIOS");
    assert_eq!((SHOWS_V2.len(), ORDERS_V2.len()), (words::CONSOLE_SHOWS_V2.len(), words::CONSOLE_SORTS_V2.len()));
    assert_eq!(keys(&listed_v2(&all, ShowV2::Every, OrderV2::Count, &[])), ["psx", "gb", "snes", "gbc", "md", "dreamcast"]);
    assert_eq!(keys(&listed_v2(&all, ShowV2::Tv, OrderV2::Count, &[])), ["psx", "snes", "md", "dreamcast"]);
    assert_eq!(keys(&listed_v2(&all, ShowV2::Handheld, OrderV2::Count, &[])), ["gb", "gbc"]);
    assert_eq!(keys(&listed_v2(&all, ShowV2::Bios, OrderV2::Count, &[])), ["psx", "dreamcast"]);
    assert_eq!(keys(&listed_v2(&all, ShowV2::Every, OrderV2::Name, &[])), ["dreamcast", "gb", "gbc", "md", "psx", "snes"]);
    assert_eq!(keys(&listed_v2(&all, ShowV2::Every, OrderV2::Year, &[])), ["md", "gb", "snes", "psx", "dreamcast", "gbc"]);
    let short_rows = vec![
        LibraryRow { key: "n64".into(), name: "N64".into(), full_name: "Nintendo 64".into(), ..LibraryRow::default() },
        LibraryRow { key: "nes".into(), name: "NES".into(), full_name: "Nintendo Entertainment System".into(), ..LibraryRow::default() },
    ];
    assert_eq!(keys(&listed_v2(&short_rows, ShowV2::Every, OrderV2::Name, &[])), ["n64", "nes"]);
    assert_eq!(keys(&listed_v2(&short_rows, ShowV2::Every, OrderV2::Name, &["nes".to_owned()])), ["nes", "n64"]);
}
