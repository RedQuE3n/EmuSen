//! The library as a theme sees it, over the real clients (EmuSen_Qt.md §3.2): each list's roles are the API's, written out
//! by hand here, and each row is curated from the view with a cell for every role.

mod common;

use emusen_client_fixture::World;
use emusen_theme_qt::view::{self, Cell, Row};

fn text(c: &Cell) -> &str {
    match c {
        Cell::Text(t) => t,
        other => panic!("a text cell, not {other:?}"),
    }
}

fn whole(rows: &[Row]) -> bool {
    rows.iter().all(|r| !r.is_empty())
}

#[test]
fn qt_3_2_each_list_has_the_api_s_roles_and_no_other() {
    assert_eq!(
        view::CONSOLE_ROLES,
        [
            "key",
            "name",
            "displayName",
            "maker",
            "year",
            "count",
            "hue",
            "body",
            "engineName",
            "engineKind",
            "engineMark",
            "libretro",
            "group",
            "groupIndex",
            "groupSize",
            "groupStart",
            "played",
            "glow",
            "screen",
            "startsEmpty",
            "art",
            "shortName",
            "missingBios"
        ]
    );
    assert_eq!(view::PLACE_ROLES, ["key", "name", "kind", "line", "attention", "count", "available"]);
    assert_eq!(view::SHELF_ROLES, ["key", "name", "line", "count", "art"]);
    assert_eq!(
        view::GAME_ROLES,
        [
            "key",
            "title",
            "cover",
            "coverShape",
            "favourite",
            "lastPlayed",
            "played",
            "consoleId",
            "consoleHue",
            "players",
            "year",
            "genre",
            "rating",
            "description",
            "video",
            "hero",
            "lastPlayedWords",
            "facts",
            "consoleName",
            "statesCount",
            "discCount",
            "box3d",
            "miximage",
            "patched",
            "marquee",
            "playedWords",
            "heroPlayedWords",
            "playersWords",
            "engineName",
            "libretro",
            "statePicture",
            "stateWords"
        ]
    );
    assert_eq!(view::COLLECTION_ROLES, ["key", "name", "count", "pinned"]);
    assert_eq!(view::GENRE_ROLES, ["key", "name", "count"]);
    assert_eq!(view::HELP_ROLES, ["button", "label", "pair", "enabled", "action"]);
}

#[test]
fn qt_3_2_the_library_s_lists_over_the_real_clients() {
    let world = World::new("theme-view");
    let read = common::read(&world);
    let v = &read.view;

    let consoles = view::consoles(v);
    assert!(whole(&consoles) && consoles.iter().all(|r| r.len() == view::CONSOLE_ROLES.len()));
    assert_eq!(consoles.len(), 1, "the NES alone has games");
    let nes = &consoles[0];
    assert_eq!((text(&nes[0]), text(&nes[1])), ("nes", read.nes_name.as_str()), "the table's id and name");
    assert!(!text(&nes[7]).is_empty(), "the body is the world the kit's Body draws");
    assert_eq!(text(&nes[9]), "emusen", "the engine's kind");
    assert_eq!(nes[5], Cell::Whole(1));
    assert_eq!(nes[12..16], [Cell::Whole(0), Cell::Whole(0), Cell::Whole(1), Cell::Whole(0)], "the one console is its maker's group alone, with none before it");
    let played = v.catalog.played.iter().filter(|(_, at)| *at > 0).count() as i32;
    assert_eq!(nes[16], Cell::Whole(played), "the console's played games, as the catalogue records them");
    let Cell::Number(hue) = nes[6] else { panic!("the hue is a number") };
    let body = emusen_kit_core::world::glow(hue, true).0;
    assert_eq!(nes[17], Cell::Text(body.to_hex()), "the console's colour is its body's glow");
    assert_eq!(emusen_kit_core::tokens::Colour::parse(text(&nes[17])), Some(body));

    let places = view::places(v, &view::lines_of(common::HOME_LINES), &[]);
    assert!(places.iter().all(|r| r.len() == view::PLACE_ROLES.len()));
    let ids: Vec<&str> = places.iter().map(|r| text(&r[0])).collect();
    assert_eq!(ids, ["games", "scraper", "packages", "library", "cores", "settings", "power"], "Home's destinations in Home's order");
    assert!(ids.iter().all(|key| !emusen_qt_models::marks::path(key).is_empty()), "every place has its mark in Marks.path");
    let kinds: Vec<&str> = places.iter().map(|r| text(&r[2])).collect();
    assert_eq!(kinds, ["library", "tool", "tool", "tool", "tool", "settings", "power"]);
    assert_eq!((text(&places[1][3]), &places[1][4]), ("41 no art", &Cell::Flag(true)), "the scraper's live line asks for the player");
    assert_eq!(places[0][5], Cell::Whole(1), "Games counts its consoles");
    assert!(places.iter().all(|r| r[6] == Cell::Flag(true)), "every place available while the host declines none");
    let declined = view::places(v, &[], &["packages".to_owned()]);
    let enabled: Vec<&Cell> = declined.iter().map(|r| &r[6]).collect();
    assert_eq!(enabled.iter().filter(|c| ***c == Cell::Flag(false)).count(), 1);
    assert_eq!(declined[2][6], Cell::Flag(false), "a place the host would decline is not available");

    let shelves = view::shelves(v);
    let seen: Vec<(&str, &Cell)> = shelves.iter().map(|r| (text(&r[0]), &r[3])).collect();
    assert_eq!(seen, [("all", &Cell::Whole(1)), ("favourites", &Cell::Whole(0)), ("recent", &Cell::Whole(0))]);

    for id in ["all", "nes"] {
        let games = view::games_of(v, id, 0);
        assert_eq!(games.len(), 1, "{id}");
        assert!(games.iter().all(|r| r.len() == view::GAME_ROLES.len()));
        let g = &games[0];
        assert!(text(&g[0]).ends_with("Synthetic.nes"), "the id is the game's file, which Actions take");
        assert_eq!((text(&g[1]), text(&g[7])), ("Synthetic", "nes"));
        assert_eq!(read.nes_shape, 1.43, "the systems table's NES cover, height over width (Platform/systems/data/nes.json)");
        let Cell::Number(shape) = g[3] else { panic!("the cover's shape is a number: {:?}", g[3]) };
        assert!((shape - 0.6993).abs() < 1e-4, "the NES cover 0.6993 wide to 1 tall, the table's 1.43 turned: {shape}");
        assert_eq!((&g[6], text(&g[16])), (&Cell::Flag(false), ""), "never played, so no words for it");
        assert_eq!(text(&g[18]), read.nes_name, "the console's name alone, as the facts begin");
        assert!(text(&g[17]).starts_with(text(&g[18])), "the facts lead with the same name: {:?}", g[17]);
    }
    // A game whose console the systems table lacks is drawn 3 wide by 4 tall, as any cover with no shape; it was 0, which
    // the reference look's rows drew square and Horizon's games drew with no width.
    let stray = emusen_qt_models::library::GameRow { system: "no-such-console".into(), title: "Stray".into(), ..Default::default() };
    assert_eq!(view::games(v, &[stray], 0)[0][3], Cell::Number(0.75), "an unknown console's cover is 3:4");
    assert!(view::games_of(v, "favourites", 0).is_empty() && view::games_of(v, "recent", 0).is_empty());
    assert!(view::games_of(v, "no-such-console", 0).is_empty());
    assert_eq!(view::search(v, "SYNTH", 0).len(), 1, "a search in any case");
    assert!(view::search(v, "zelda", 0).is_empty() && view::search(v, "  ", 0).is_empty());
}

#[test]
fn qt_3_2_a_console_s_group_is_its_maker_s_in_order_of_first_appearance() {
    let makers = ["Nintendo", "Sega", "Nintendo", "", "Sony", "", "Sega", "Nintendo"];
    assert_eq!(
        view::maker_groups(&makers),
        [(0, 0, 3, 0), (1, 0, 2, 3), (0, 1, 3, 0), (2, 0, 1, 5), (3, 0, 1, 6), (4, 0, 1, 7), (1, 1, 2, 3), (0, 2, 3, 0)],
        "the ordinal, the place within, the size and the consoles of the groups before; an unknown maker is a group of its own"
    );
    let mut places: Vec<i32> = view::maker_groups(&makers).iter().map(|&(_, index, _, start)| start + index).collect();
    places.sort_unstable();
    assert_eq!(places, (0..8).collect::<Vec<_>>(), "start + index places each console once in maker order");
    assert!(view::maker_groups(&[]).is_empty());
}

#[test]
fn qt_3_2_console_art_role_encodes_file_url_and_url_filter_rewrites_col_20() {
    let mut v = emusen_qt_models::library::LibraryView::empty();
    let row = emusen_qt_models::library::LibraryRow {
        kind: Some(emusen_qt_models::library::Kind::Console),
        key: "nes".into(),
        name: "NES".into(),
        count: 1,
        art: "/tmp/media/consoles/nes.png".into(),
        ..Default::default()
    };
    let empty_row = emusen_qt_models::library::LibraryRow {
        kind: Some(emusen_qt_models::library::Kind::Console),
        key: "gb".into(),
        name: "GB".into(),
        count: 1,
        art: String::new(),
        ..Default::default()
    };
    v.rows.replace(vec![row, empty_row]);
    let mut rows = view::consoles(&v);
    assert_eq!(rows.len(), 2);
    assert_eq!(text(&rows[0][20]), "file:///tmp/media/consoles/nes.png");
    assert_eq!(text(&rows[1][20]), "");
    view::map_console_urls(&mut rows, &|u| if u.contains("/consoles/") { format!("filtered:{u}") } else { String::new() });
    assert_eq!(text(&rows[0][20]), "filtered:file:///tmp/media/consoles/nes.png");
    assert_eq!(text(&rows[1][20]), "");
}

#[test]
fn qt_3_2_consoles_v2_listed_exposes_short_name_missing_bios_and_flat_order() {
    use emusen_qt_models::console_list::{OrderV2, ShowV2};
    let mut v = emusen_qt_models::library::LibraryView::empty();
    let tv = emusen_qt_models::words::screen("Television");
    let lcd = emusen_qt_models::words::screen("Lcd");
    v.cored = vec![
        emusen_qt_models::library::LibraryRow {
            kind: Some(emusen_qt_models::library::Kind::Console),
            key: "psx".into(),
            name: "PlayStation".into(),
            full_name: "PlayStation".into(),
            maker: "Sony".into(),
            year: 1994,
            count: 37,
            screen: tv.into(),
            starts_empty: true,
            short_name: "PS1".into(),
            missing_bios: true,
            ..Default::default()
        },
        emusen_qt_models::library::LibraryRow {
            kind: Some(emusen_qt_models::library::Kind::Console),
            key: "gb".into(),
            name: "Game Boy".into(),
            full_name: "Game Boy".into(),
            maker: "Nintendo".into(),
            year: 1989,
            count: 1929,
            screen: lcd.into(),
            short_name: "GB".into(),
            ..Default::default()
        },
    ];
    let rows = view::consoles_v2_listed(&v, ShowV2::Every, OrderV2::Count, &[]);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.len() == view::CONSOLE_ROLES.len()));
    assert_eq!((text(&rows[0][0]), text(&rows[0][21]), &rows[0][22]), ("gb", "GB", &Cell::Flag(false)));
    assert_eq!((text(&rows[1][0]), text(&rows[1][21]), &rows[1][22]), ("psx", "PS1", &Cell::Flag(true)));
    let bios = view::consoles_v2_listed(&v, ShowV2::Bios, OrderV2::Count, &[]);
    assert_eq!(bios.len(), 1);
    assert_eq!(text(&bios[0][0]), "psx");
}

#[test]
fn qt_3_2_shelf_art_role_encodes_file_url_and_url_filter_rewrites_col_4() {
    let mut v = emusen_qt_models::library::LibraryView::empty();
    let all_row = emusen_qt_models::library::LibraryRow {
        kind: Some(emusen_qt_models::library::Kind::Place),
        key: "all".into(),
        name: "All Games".into(),
        status: "2 games".into(),
        count: 2,
        art: "/tmp/media/consoles/all.png".into(),
        ..Default::default()
    };
    let fav_row = emusen_qt_models::library::LibraryRow {
        kind: Some(emusen_qt_models::library::Kind::Place),
        key: "favourites".into(),
        name: "Favourites".into(),
        count: 0,
        art: String::new(),
        ..Default::default()
    };
    v.rows.replace(vec![all_row, fav_row]);
    let mut rows = view::shelves(&v);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.len() == view::SHELF_ROLES.len()));
    assert_eq!(text(&rows[0][4]), "file:///tmp/media/consoles/all.png");
    assert_eq!(text(&rows[1][4]), "");
    view::map_shelf_urls(&mut rows, &|u| if u.contains("/consoles/") { format!("filtered:{u}") } else { String::new() });
    assert_eq!(text(&rows[0][4]), "filtered:file:///tmp/media/consoles/all.png");
    assert_eq!(text(&rows[1][4]), "");
}

#[test]
fn qt_3_2_game_media_and_state_roles_rewrite_pictures_and_preserve_video() {
    let v = emusen_qt_models::library::LibraryView::empty();
    let now = 20_000 * 86_400 + 21 * 3600;
    let row = emusen_qt_models::library::GameRow {
        path: "/tmp/Roms/Alpha.sfc".into(),
        title: "Alpha".into(),
        system: "snes".into(),
        cover: "/tmp/media/covers/Alpha.png".into(),
        hero: "/tmp/media/fanart/Alpha.png".into(),
        box3d: "/tmp/media/3dboxes/Alpha.png".into(),
        miximage: "/tmp/media/miximages/Alpha.png".into(),
        marquee: "/tmp/media/marquees/Alpha.png".into(),
        video: "/tmp/media/videos/Alpha.mp4".into(),
        state_picture: "/tmp/states/Alpha.auto.png".into(),
        state_when: now - 86_400,
        state_auto: true,
        states_count: 2,
        engine_name: "Venus".into(),
        libretro: false,
        players: "1-2".into(),
        play_seconds: 12_000,
        ..Default::default()
    };
    let mut rows = view::games(&v, &[row], now);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].len(), view::GAME_ROLES.len());
    assert_eq!(text(&rows[0][14]), "file:///tmp/media/videos/Alpha.mp4");
    assert_eq!(text(&rows[0][24]), "file:///tmp/media/marquees/Alpha.png");
    assert_eq!(text(&rows[0][25]), "3h 20m");
    assert_eq!(text(&rows[0][26]), "Played 3h 20m");
    assert_eq!(text(&rows[0][27]), "1-2 Players");
    assert_eq!(text(&rows[0][28]), "Venus");
    assert_eq!(rows[0][29], Cell::Flag(false));
    assert_eq!(text(&rows[0][30]), "file:///tmp/states/Alpha.auto.png");
    assert_eq!(text(&rows[0][31]), "Auto-Save Ready · Yesterday");

    view::map_game_urls(&mut rows, &|u| format!("proxied:{u}"));
    for col in [2, 15, 21, 22, 24, 30] {
        assert!(text(&rows[0][col]).starts_with("proxied:"), "col {col} rewritten: {:?}", rows[0][col]);
    }
    assert_eq!(text(&rows[0][14]), "file:///tmp/media/videos/Alpha.mp4", "video col 14 stays direct file URL");
}

#[test]
fn qt_3_2_art_hue_path_falls_back_through_all_art_fields_to_state_picture() {
    use emusen_qt_models::library::GameRow;
    use emusen_theme_qt::library::art_hue_path;

    let mut game = GameRow {
        hero: "/art/hero.png".into(),
        cover: "/art/cover.png".into(),
        miximage: "/art/mix.png".into(),
        box3d: "/art/box3d.png".into(),
        state_picture: "/states/auto.png".into(),
        ..Default::default()
    };
    assert_eq!(art_hue_path(&game), "/art/hero.png");
    game.hero.clear();
    assert_eq!(art_hue_path(&game), "/art/cover.png");
    game.cover.clear();
    assert_eq!(art_hue_path(&game), "/art/mix.png");
    game.miximage.clear();
    assert_eq!(art_hue_path(&game), "/art/box3d.png");
    game.box3d.clear();
    assert_eq!(art_hue_path(&game), "/states/auto.png");
    game.state_picture.clear();
    assert_eq!(art_hue_path(&game), "");
}
