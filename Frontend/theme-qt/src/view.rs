//! What a theme sees of the library, as plain rows (EmuSen_Qt.md §3.2): each list's roles written once here and its rows
//! curated from emusen-qt-models' view, a cell for each role in the role's order. No Qt.

use emusen_qt_models::console_list::{self, Order, OrderV2, Show, ShowV2};
use emusen_qt_models::library::{self, GameRow, Kind, LibraryRow, LibraryView};
use emusen_qt_models::listing::{self, Listing};
use emusen_qt_models::game_model::cover_url;
use emusen_qt_models::words;
use serde_json::Value;
use std::collections::HashMap;

/// One value of a row, as QML reads it.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Text(String),
    Number(f64),
    Whole(i32),
    Flag(bool),
}

/// A row's cells, one for each of its list's roles, in their order.
pub type Row = Vec<Cell>;

/// `Library.consoles`: each console with games, in the shelves' order.
pub const CONSOLE_ROLES: [&str; 23] = [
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
    "missingBios",
];
/// `Library.places`: Home's destinations in Home's order.
pub const PLACE_ROLES: [&str; 7] = ["key", "name", "kind", "line", "attention", "count", "available"];
/// `Library.shelves`: the library's three places, All, Favourites and Recent, which `gamesOf` also takes.
pub const SHELF_ROLES: [&str; 5] = ["key", "name", "line", "count", "art"];
/// `Library.gamesOf`, `recent`, `favourites` and `search`: one game a row.
pub const GAME_ROLES: [&str; 32] = [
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
    "stateWords",
];
/// `Browse.filters`: the Filter page's choices (1.7).
pub const FILTER_ROLES: [&str; 5] = ["key", "name", "count", "line", "chip"];
/// `Browse.letters`: the shown games' first letters (1.7).
pub const LETTER_ROLES: [&str; 1] = ["letter"];
/// `Browse.genres`: distinct genres in the active section (1.25).
pub const GENRE_ROLES: [&str; 3] = ["key", "name", "count"];

/// The Filter page's choices as `Browse.filters` holds them.
pub fn filters(choices: &[emusen_qt_models::listing::Choice]) -> Vec<Row> {
    choices
        .iter()
        .map(|c| {
            let chip = emusen_qt_models::listing::chip_name(&c.key).map_or(String::new(), |name| words::choice_line(name, c.count));
            vec![text(&c.key), text(&c.name), Cell::Whole(c.count as i32), Cell::Text(words::choice_line(&c.name, c.count)), Cell::Text(chip)]
        })
        .collect()
}

/// The letters as `Browse.letters` holds them.
pub fn letters(letters: &[String]) -> Vec<Row> {
    letters.iter().map(|l| vec![text(l)]).collect()
}

/// The genre choices as `Browse.genres` holds them.
pub fn genres(list: &[emusen_qt_models::listing::Choice]) -> Vec<Row> {
    list.iter().map(|g| vec![text(&g.key), text(&g.name), Cell::Whole(g.count as i32)]).collect()
}

/// `Library.collections`: the player's collections.
pub const COLLECTION_ROLES: [&str; 4] = ["key", "name", "count", "pinned"];

/// The player's collections as `Library.collections` holds them.
pub fn collections(view: &LibraryView) -> Vec<Row> {
    view.catalog
        .collections
        .iter()
        .map(|c| vec![text(&format!("collection:{}", c.id)), text(&c.name), Cell::Whole(c.members.len() as i32), Cell::Flag(c.pinned)])
        .collect()
}
/// `Library.sections`: the program's top sections, in a nav's order (1.8).
pub const SECTION_ROLES: [&str; 2] = ["key", "name"];

/// `Library.cores`: the installed cores, each once (1.10).
pub const CORE_ROLES: [&str; 1] = ["key"];

/// The installed cores as rows, from their one owner (`library::installed_cores`).
pub fn cores(view: &LibraryView) -> Vec<Row> {
    library::installed_cores(&view.systems).into_iter().map(|c| vec![Cell::Text(c)]).collect()
}

/// The library's games as its All shelf counts them; none before the first read.
pub fn game_count(view: &LibraryView) -> i32 {
    view.rows.rows().iter().find(|r| r.kind == Some(Kind::Place) && r.key == library::ALL).map_or(0, |r| r.count as i32)
}

/// The program's sections as rows, from their one owner (emusen_qt_models::sections).
pub fn sections() -> Vec<Row> {
    emusen_qt_models::sections::all().iter().map(|s| vec![Cell::Text(s.key.to_owned()), Cell::Text(s.name.to_owned())]).collect()
}

/// `Help.entries`: the help bar's entries, as the kit's `HelpBar` reads them.
pub const HELP_ROLES: [&str; 5] = ["button", "label", "pair", "enabled", "action"];

/// Home's destinations' keys, in Home's order: Games, the four tools as their summaries name them, Settings, Power.
pub const PLACE_IDS: [&str; 7] =
    ["games", words::HOME_TOOLS[0], words::HOME_TOOLS[1], words::HOME_TOOLS[2], words::HOME_TOOLS[3], "settings", "power"];
/// What each destination opens: the library, a tool, the settings, or the power choices.
pub const PLACE_KINDS: [&str; 7] = ["library", "tool", "tool", "tool", "tool", "settings", "power"];

/// A console's engine kind, as a theme reads it.
pub fn engine_kind(libretro: bool) -> &'static str {
    if libretro {
        "libretro"
    } else {
        "emusen"
    }
}

fn text(s: &str) -> Cell {
    Cell::Text(s.to_owned())
}

/// Each maker's group: its ordinal in order of first appearance, the place within it, its size and how many consoles the
/// groups before it hold, so a console's place in maker order is start + index; an unknown (empty) maker is a group of its own.
pub fn maker_groups(makers: &[&str]) -> Vec<(i32, i32, i32, i32)> {
    let mut order: Vec<&str> = Vec::new();
    let mut sizes: Vec<i32> = Vec::new();
    let mut placed = Vec::with_capacity(makers.len());
    for maker in makers {
        let group = match order.iter().position(|m| !maker.is_empty() && m == maker) {
            Some(g) => g,
            None => {
                order.push(maker);
                sizes.push(0);
                order.len() - 1
            }
        };
        placed.push((group as i32, sizes[group]));
        sizes[group] += 1;
    }
    let starts: Vec<i32> = sizes.iter().scan(0, |before, size| Some(std::mem::replace(before, *before + size))).collect();
    placed.into_iter().map(|(g, i)| (g, i, sizes[g as usize], starts[g as usize])).collect()
}

/// A console's own colour as `#RRGGBB`: the glow kit-core gives its body (`world::glow`), the one owner, so the Sky and a theme agree.
pub fn glow_of(hue: f64) -> String {
    emusen_kit_core::world::glow(hue, true).0.to_hex()
}

/// The consoles with games, each with the systems table's facts, the engine it runs now and its maker's group.
pub fn consoles(view: &LibraryView) -> Vec<Row> {
    console_cells(&view.rows.rows().iter().filter(|r| r.kind == Some(Kind::Console)).collect::<Vec<_>>())
}

/// The consoles a core runs that `show` holds, in `order`, each as `consoles` gives a console (Choose a console's chips and Y).
pub fn consoles_listed(view: &LibraryView, show: Show, order: Order, short: &[String]) -> Vec<Row> {
    console_cells(&console_list::listed(&view.cored, show, order, short))
}

/// Consoles filtered by `ShowV2` and sorted flat globally by `OrderV2` (1.29).
pub fn consoles_v2_listed(view: &LibraryView, show: ShowV2, order: OrderV2, short: &[String]) -> Vec<Row> {
    console_cells(&console_list::listed_v2(&view.cored, show, order, short))
}

/// The consoles' rows with their makers' groups, in the order given.
fn console_cells(shown: &[&LibraryRow]) -> Vec<Row> {
    let groups = maker_groups(&shown.iter().map(|r| r.maker.as_str()).collect::<Vec<_>>());
    shown
        .iter()
        .zip(groups)
        .map(|(r, (group, index, size, start))| {
            vec![
                text(&r.key),
                text(&r.name),
                text(r.shown_name()),
                text(&r.maker),
                Cell::Whole(r.year),
                Cell::Whole(r.count as i32),
                Cell::Number(r.hue),
                text(&r.world),
                text(&r.engine_name),
                text(if r.engine_name.is_empty() { "" } else { engine_kind(r.libretro) }),
                text(&r.engine_mark),
                Cell::Flag(!r.engine_name.is_empty() && r.libretro),
                Cell::Whole(group),
                Cell::Whole(index),
                Cell::Whole(size),
                Cell::Whole(start),
                Cell::Whole(r.played as i32),
                Cell::Text(glow_of(r.hue)),
                text(&r.screen),
                Cell::Flag(r.starts_empty),
                Cell::Text(cover_url(&r.art)),
                text(&r.short_name),
                Cell::Flag(r.missing_bios),
            ]
        })
        .collect()
}

/// Home's lines as the library model publishes them (`homeLines`): `[{"status": .., "attention": ..}]`, one a destination.
pub fn lines_of(json: &str) -> Vec<(String, bool)> {
    let Ok(Value::Array(lines)) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    lines
        .iter()
        .map(|l| {
            (
                l.get("status").and_then(Value::as_str).unwrap_or_default().to_owned(),
                l.get("attention").and_then(Value::as_bool).unwrap_or(false),
            )
        })
        .collect()
}

/// Home's seven destinations with their live lines; Games counts the consoles it leads to; a place the host declines
/// is not available.
pub fn places(view: &LibraryView, lines: &[(String, bool)], declined: &[String]) -> Vec<Row> {
    let consoles = view.rows.rows().iter().filter(|r| r.kind == Some(Kind::Console)).count();
    PLACE_IDS
        .iter()
        .zip(PLACE_KINDS)
        .zip(words::HOME_PLACES)
        .enumerate()
        .map(|(i, ((id, kind), name))| {
            let (line, attention) = lines.get(i).cloned().unwrap_or_default();
            vec![
                text(id),
                text(name),
                text(kind),
                Cell::Text(line),
                Cell::Flag(attention),
                Cell::Whole(if i == 0 { consoles as i32 } else { 0 }),
                Cell::Flag(!declined.iter().any(|d| d == id)),
            ]
        })
        .collect()
}

/// The library's three places, each with its line, count, and art.
pub fn shelves(view: &LibraryView) -> Vec<Row> {
    view.rows
        .rows()
        .iter()
        .filter(|r| r.kind == Some(Kind::Place))
        .map(|r| vec![text(&r.key), text(&r.name), text(&r.status), Cell::Whole(r.count as i32), Cell::Text(cover_url(&r.art))])
        .collect()
}

/// A game's row at `now`, in seconds since 1970; `shapes` holds each console's cover shape, width over height.
fn game(g: &GameRow, shapes: &HashMap<&str, f64>, meta: Option<&std::collections::BTreeMap<String, String>>, now: i64) -> Row {
    let played = g.played_at > 0;
    let str_field = |k: &str| meta.and_then(|m| m.get(k)).cloned().unwrap_or_default();
    let players_raw = if g.players.is_empty() { str_field("players") } else { g.players.clone() };
    let players = players_raw.parse::<i32>().unwrap_or(0);
    let genre = if g.genre.is_empty() { str_field("genre") } else { g.genre.clone() };
    let description = meta.and_then(|m| m.get("description").or_else(|| m.get("desc"))).cloned().unwrap_or_default();
    let rating = g.rating.unwrap_or(0.0);
    let state_words = if g.states_count > 0 { words::state_ready_pill(g.state_auto, g.state_when, now) } else { String::new() };
    vec![
        text(&g.path),
        text(&g.title),
        Cell::Text(cover_url(&g.cover)),
        Cell::Number(shapes.get(g.system.as_str()).copied().unwrap_or_else(|| library::cover_shape(None))),
        Cell::Flag(g.favourite),
        Cell::Number(g.played_at as f64),
        Cell::Flag(played),
        text(&g.system),
        Cell::Number(g.hue),
        Cell::Whole(players),
        Cell::Whole(g.year.parse().unwrap_or(0)),
        Cell::Text(genre),
        Cell::Number(rating),
        Cell::Text(description),
        Cell::Text(cover_url(&g.video)),
        Cell::Text(cover_url(if g.hero.is_empty() { &g.cover } else { &g.hero })),
        Cell::Text(if played { words::ago(g.played_at, now) } else { String::new() }),
        text(&g.facts),
        text(&g.console),
        Cell::Whole(g.states_count.min(i32::MAX as usize) as i32),
        Cell::Whole(g.disc_count.max(1).min(i32::MAX as usize) as i32),
        Cell::Text(cover_url(&g.box3d)),
        Cell::Text(cover_url(&g.miximage)),
        Cell::Flag(g.patched),
        Cell::Text(cover_url(&g.marquee)),
        Cell::Text(words::compact_played(g.play_seconds)),
        Cell::Text(words::hero_played(g.play_seconds)),
        Cell::Text(words::hero_players(&players_raw)),
        text(&g.engine_name),
        Cell::Flag(g.libretro),
        Cell::Text(cover_url(&g.state_picture)),
        Cell::Text(state_words),
    ]
}

/// Rows of games as a list shows them, each console's cover shape from qt-models' `library::cover_shape` (`Browse.games`, Home's shelf).
pub fn games(view: &LibraryView, list: &[GameRow], now: i64) -> Vec<Row> {
    let shapes: HashMap<&str, f64> = view.systems.iter().map(|s| (s.id.as_str(), library::cover_shape(Some(s)))).collect();
    let meta: HashMap<&str, &std::collections::BTreeMap<String, String>> = view.catalog.metadata.iter().map(|(p, m)| (p.as_str(), m)).collect();
    list.iter().map(|g| game(g, &shapes, meta.get(g.path.as_str()).copied(), now)).collect()
}

/// Rewrites `art` (col 20) URLs across `CONSOLE_ROLES` rows with `map`.
pub fn map_console_urls(rows: &mut [Row], map: &dyn Fn(String) -> String) {
    for row in rows {
        if let Some(Cell::Text(url)) = row.get_mut(20) {
            if !url.is_empty() {
                *url = map(std::mem::take(url));
            }
        }
    }
}

/// Rewrites `art` (col 4) URLs across `SHELF_ROLES` rows with `map`.
pub fn map_shelf_urls(rows: &mut [Row], map: &dyn Fn(String) -> String) {
    for row in rows {
        if let Some(Cell::Text(url)) = row.get_mut(4) {
            if !url.is_empty() {
                *url = map(std::mem::take(url));
            }
        }
    }
}

/// Rewrites image URLs (`cover`, `hero`, `box3d`, `miximage`, `marquee`, `statePicture`) across `GAME_ROLES` rows, leaving `video` untouched.
pub fn map_game_urls(rows: &mut [Row], map: &dyn Fn(String) -> String) {
    for row in rows {
        for col in [2, 15, 21, 22, 24, 30] {
            if let Some(Cell::Text(url)) = row.get_mut(col) {
                if !url.is_empty() {
                    *url = map(std::mem::take(url));
                }
            }
        }
    }
}

/// The games a console or a place leads to (`all`, `favourites`, `recent`); none for an id that is neither.
pub fn games_of(view: &LibraryView, id: &str, now: i64) -> Vec<Row> {
    games(view, &library::games_of_at(id, &view.systems, &view.catalog, now), now)
}

/// The first `count` games a console or a place leads to, in `games_of`'s order.
pub fn first_of(view: &LibraryView, id: &str, count: usize, now: i64) -> Vec<Row> {
    let mut list = library::games_of_at(id, &view.systems, &view.catalog, now);
    list.truncate(count);
    games(view, &list, now)
}

/// Home's shelf: the games played, latest first, less the suspended game, which Continue holds.
pub fn shelf(view: &LibraryView, suspended: &str, now: i64) -> Vec<Row> {
    let recent = library::games_of_at(library::RECENT, &view.systems, &view.catalog, now);
    games(view, &emusen_qt_models::games::without(recent, suspended), now)
}

/// Every game whose title holds the words, in any case, by title; none for no words.
pub fn search(view: &LibraryView, words: &str, now: i64) -> Vec<Row> {
    if words.trim().is_empty() {
        return Vec::new();
    }
    let all = library::games_of_at(library::ALL, &view.systems, &view.catalog, now);
    let listing = Listing { search: words.to_owned(), ..Listing::default() };
    games(view, &listing::shown(&all, library::ALL, &listing), now)
}
