//! The List card's Most played, Year and Rating (EmuSen_Qt.md §7.9, item 4): a refresh reads games.db's plays and the
//! scraper's release date and rating once, the grid's rows carry them, and each sort orders by its datum, a game without
//! it last and a tie by name, as Mistress's `GamesScreen.Sorted` does.

use emusen_crystal_client::shapes::SystemRow;
use emusen_platform_client::library::GameFile;
use emusen_qt_models::esde_shelves::{rating, release_date, year_of, Metadata, Plays};
use emusen_qt_models::games::{from_json, to_json};
use emusen_qt_models::gamelists::Gamelists;
use emusen_qt_models::library::{games_of, refresh, refresh_with, Engine, LibrarySource};
use emusen_qt_models::listing::{by_facts, letter_rows, letter_rows_for, shown, Listing, Sort};

struct Source;

const GAMES: [&str; 5] = ["/r/Aurora.nes", "/r/brass.nes", "/r/Cobalt.nes", "/r/Dune.nes", "/r/Ember.nes"];

impl LibrarySource for Source {
    fn systems(&self) -> Result<Vec<SystemRow>, String> {
        Ok(vec![SystemRow { id: "nes".into(), name: "NES".into(), engines: vec!["Venus".into()], ..SystemRow::default() }])
    }
    fn games(&self) -> Result<Vec<GameFile>, String> {
        Ok(GAMES.iter().map(|p| GameFile { path: (*p).into(), system: Some("nes".into()), ..GameFile::default() }).collect())
    }
    fn favourites(&self, _: &[GameFile]) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn recent(&self, _: &[GameFile]) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn engines(&self, _: &[SystemRow]) -> Result<Vec<(String, Engine)>, String> {
        Ok(Vec::new())
    }
    fn plays(&self, _: &[GameFile]) -> Result<Vec<(String, Plays)>, String> {
        Ok(vec![("/r/Cobalt.nes".into(), Plays { count: 9, seconds: 60 }), ("/r/Ember.nes".into(), Plays { count: 3, seconds: 1 }), ("/r/brass.nes".into(), Plays { count: 3, seconds: 5 })])
    }
    fn metadata(&self, games: &[GameFile]) -> Result<Vec<(String, Metadata)>, String> {
        let of = |date: &str, rating: &str| -> Metadata {
            [("releasedate", date), ("rating", rating)].iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_string(), v.to_string())).collect()
        };
        let table = [("/r/Aurora.nes", "1994-03-01", "0.6"), ("/r/brass.nes", "1987-07-10", ""), ("/r/Dune.nes", "1994-01-01", "0.9"), ("/r/Ember.nes", "", "0.6")];
        Ok(games.iter().filter_map(|g| table.iter().find(|t| t.0 == g.path).map(|t| (g.path.clone(), of(t.1, t.2)))).collect())
    }
}

fn sorted(name: &str) -> Vec<String> {
    let sort = Sort::ALL.iter().position(|s| s.words() == name).unwrap();
    let read = refresh_with(&Source, &Gamelists::default(), by_facts(sort)).unwrap();
    // The rows as GameModel reads them: the data crosses the plain text between the two models.
    let rows = from_json(&to_json(&games_of("all", &read.systems, &read.catalog)));
    shown(&rows, "all", &Listing { sort, ..Listing::default() }).into_iter().map(|g| g.title).collect()
}

#[test]
fn most_played_year_and_rating_sort_by_their_data_without_it_last_and_ties_by_name() {
    assert_eq!(sorted("Name"), ["Aurora", "brass", "Cobalt", "Dune", "Ember"]);
    assert_eq!(sorted("Most played"), ["Cobalt", "brass", "Ember", "Aurora", "Dune"], "most first; a tie by name; never played last");
    assert_eq!(sorted("Year"), ["brass", "Aurora", "Dune", "Cobalt", "Ember"], "oldest first by year alone, a tie by name; no date last");
    assert_eq!(sorted("Rating"), ["Dune", "Aurora", "Ember", "brass", "Cobalt"], "highest first; a tie by name; no rating last");
}

#[test]
fn the_own_look_reads_the_scraper_s_facts_only_while_a_sort_needs_them() {
    assert_eq!((0..5).map(by_facts).collect::<Vec<_>>(), [false, false, false, true, true], "Year and Rating alone");
    assert_eq!(refresh(&Source).unwrap().catalog.metadata.len(), 4, "scraper metadata loads unconditionally for Home and grid");
    assert_eq!(refresh(&Source).unwrap().catalog.plays.len(), 3, "games.db's plays, one answer, always");
    assert_eq!(refresh_with(&Source, &Gamelists::default(), true).unwrap().catalog.metadata.len(), 4);
}

#[test]
fn the_scraper_s_date_and_rating_have_one_reader() {
    let m: Metadata = [("releasedate".to_string(), "1991-11-21".to_string()), ("rating".to_string(), "1.4".to_string())].into_iter().collect();
    assert_eq!(release_date(&m).as_deref(), Some("1991-11-21"));
    assert_eq!(rating(&m), Some(1.0), "clamped to 0 to 1");
    assert_eq!((year_of("1991-11-21"), year_of("19x1"), year_of("")), (Some("1991".into()), None, None));
    assert_eq!((release_date(&Metadata::new()), rating(&Metadata::new())), (None, None));
}

#[test]
fn eclipse_v2_exposes_all_20_sorts_and_orders_developer_publisher_genre_players_and_playtime() {
    assert_eq!(Sort::ALL.len(), 20, "all 20 Pilot sorts");
    let rows = vec![
        emusen_qt_models::library::GameRow { path: "/a".into(), title: "Alpha".into(), developer: "Zeta".into(), publisher: "BetaPub".into(), genre: "RPG".into(), players: "1-4".into(), play_seconds: 120, plays: 2, year: "1995".into(), rating: Some(0.6), ..Default::default() },
        emusen_qt_models::library::GameRow { path: "/b".into(), title: "Beta".into(), developer: "Acme".into(), publisher: "AlphaPub".into(), genre: "Action".into(), players: "2".into(), play_seconds: 600, plays: 5, year: "1991".into(), rating: Some(0.9), ..Default::default() },
    ];
    let titles = |sort: Sort| -> Vec<String> {
        let idx = Sort::ALL.iter().position(|s| *s == sort).unwrap();
        shown(&rows, "all", &Listing { sort: idx, ..Listing::default() }).into_iter().map(|g| g.title).collect()
    };
    assert_eq!(titles(Sort::NameDesc), ["Beta", "Alpha"]);
    assert_eq!(titles(Sort::Developer), ["Beta", "Alpha"]);
    assert_eq!(titles(Sort::DeveloperDesc), ["Alpha", "Beta"]);
    assert_eq!(titles(Sort::Publisher), ["Beta", "Alpha"]);
    assert_eq!(titles(Sort::Genre), ["Beta", "Alpha"]);
    assert_eq!(titles(Sort::Players), ["Alpha", "Beta"]);
    assert_eq!(titles(Sort::PlayersAsc), ["Beta", "Alpha"]);
    assert_eq!(titles(Sort::PlayTime), ["Beta", "Alpha"]);
    assert_eq!(titles(Sort::PlayTimeAsc), ["Alpha", "Beta"]);
    assert_eq!(titles(Sort::YearDesc), ["Alpha", "Beta"]);
    assert_eq!(titles(Sort::RatingAsc), ["Alpha", "Beta"]);
}

#[test]
fn favourites_first_pins_favourites_above_non_favourites_preserving_sort_order() {
    use emusen_qt_models::library::GameRow;
    let game = |title: &str, favourite: bool, plays: i64, rating: Option<f64>| GameRow {
        path: format!("/r/{title}.sfc"),
        title: title.into(),
        favourite,
        plays,
        rating,
        ..Default::default()
    };
    let rows = vec![
        game("Amber", false, 10, Some(0.9)),
        game("Nettle", true, 2, Some(0.5)),
        game("Brass", false, 5, Some(0.7)),
        game("Cobalt", true, 8, Some(0.8)),
        game("1942", true, 1, Some(0.4)),
    ];
    let sort_idx = |sort: Sort| Sort::ALL.iter().position(|s| *s == sort).unwrap();
    let ordered = |sort: Sort, section: &str, favourites_first: bool| -> Vec<String> {
        let listing = Listing { sort: sort_idx(sort), favourites_first, ..Listing::default() };
        shown(&rows, section, &listing).into_iter().map(|g| g.title).collect()
    };
    assert_eq!(ordered(Sort::Name, "snes", true), ["1942", "Cobalt", "Nettle", "Amber", "Brass"]);
    assert_eq!(ordered(Sort::NameDesc, "snes", true), ["Nettle", "Cobalt", "1942", "Brass", "Amber"]);
    assert_eq!(ordered(Sort::MostPlayed, "snes", true), ["Cobalt", "Nettle", "1942", "Amber", "Brass"]);
    assert_eq!(ordered(Sort::Rating, "snes", true), ["Cobalt", "Nettle", "1942", "Amber", "Brass"]);
    assert_eq!(ordered(Sort::Name, "recent", true), ["Amber", "Nettle", "Brass", "Cobalt", "1942"]);
    assert_eq!(ordered(Sort::MostPlayed, "recent", true), ["Amber", "Cobalt", "Brass", "Nettle", "1942"]);
    assert_eq!(ordered(Sort::Name, "snes", false), ["1942", "Amber", "Brass", "Cobalt", "Nettle"]);
}

#[test]
fn letter_rows_for_orders_az_rail_cleanly_with_favourites_first() {
    use emusen_qt_models::library::GameRow;
    let game = |title: &str, favourite: bool, plays: i64| GameRow {
        path: format!("/r/{title}.sfc"),
        title: title.into(),
        favourite,
        plays,
        ..Default::default()
    };
    let rows = vec![
        game("9 Lives", true, 1),
        game("Amber", true, 5),
        game("Basalt", true, 3),
        game("Nettle", true, 4),
        game("Brass", false, 9),
        game("Marble", false, 2),
    ];
    let sort_idx = |sort: Sort| Sort::ALL.iter().position(|s| *s == sort).unwrap();
    let by_name = Listing { sort: sort_idx(Sort::Name), favourites_first: true, ..Listing::default() };
    let shown_name = shown(&rows, "snes", &by_name);
    assert_eq!(
        letter_rows_for(&shown_name, "snes", &by_name),
        vec![("#".into(), 0), ("A".into(), 1), ("B".into(), 4), ("M".into(), 5), ("N".into(), 3)]
    );

    let by_desc = Listing { sort: sort_idx(Sort::NameDesc), favourites_first: true, ..Listing::default() };
    let shown_desc = shown(&rows, "snes", &by_desc);
    assert_eq!(
        letter_rows_for(&shown_desc, "snes", &by_desc),
        vec![("N".into(), 0), ("M".into(), 4), ("B".into(), 5), ("A".into(), 2), ("#".into(), 3)]
    );

    let by_plays = Listing { sort: sort_idx(Sort::MostPlayed), favourites_first: true, ..Listing::default() };
    let shown_plays = shown(&rows, "snes", &by_plays);
    assert_eq!(
        letter_rows_for(&shown_plays, "snes", &by_plays),
        vec![("A".into(), 0), ("N".into(), 1), ("#".into(), 3), ("B".into(), 4), ("M".into(), 5)]
    );

    let off = Listing { sort: sort_idx(Sort::Name), favourites_first: false, ..Listing::default() };
    let shown_off = shown(&rows, "snes", &off);
    assert_eq!(letter_rows_for(&shown_off, "snes", &off), letter_rows(&shown_off));
}
