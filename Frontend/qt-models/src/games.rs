//! A list of games as plain data between LibraryModel and GameModel (EmuSen_Qt.md §7.1): a JSON array, one object a
//! game, written from the library view's rows and read back the same way.

use crate::library::GameRow;
use serde::Serialize;
use serde_json::Value;

/// The games as the JSON array GameModel reads, written straight from the rows (EmuSen_Qt.md §4.15).
pub fn to_json<'a>(games: impl IntoIterator<Item = &'a GameRow>) -> String {
    let rows: Vec<RowText> = games.into_iter().map(RowText::of).collect();
    serde_json::to_string(&rows).unwrap_or_else(|_| "[]".into())
}

/// A game's object in that text, borrowed; the keys in the order a JSON object's sorted map gave them.
#[derive(Serialize)]
struct RowText<'a> {
    #[serde(rename = "box3d")]
    box3d: &'a str,
    console: &'a str,
    cover: &'a str,
    developer: &'a str,
    #[serde(rename = "discCount")]
    disc_count: usize,
    #[serde(rename = "engineName")]
    engine_name: &'a str,
    facts: &'a str,
    favourite: bool,
    genre: &'a str,
    hero: &'a str,
    hue: f64,
    libretro: bool,
    marquee: &'a str,
    miximage: &'a str,
    packaged: bool,
    patched: bool,
    path: &'a str,
    #[serde(rename = "playSeconds")]
    play_seconds: i64,
    played: i64,
    players: &'a str,
    plays: i64,
    publisher: &'a str,
    rating: Option<f64>,
    #[serde(rename = "stateAuto")]
    state_auto: bool,
    #[serde(rename = "statePicture")]
    state_picture: &'a str,
    #[serde(rename = "stateWhen")]
    state_when: i64,
    #[serde(rename = "statesCount")]
    states_count: usize,
    system: &'a str,
    title: &'a str,
    video: &'a str,
    year: &'a str,
}

impl<'a> RowText<'a> {
    fn of(g: &'a GameRow) -> RowText<'a> {
        RowText {
            box3d: &g.box3d,
            console: &g.console,
            cover: &g.cover,
            developer: &g.developer,
            disc_count: g.disc_count,
            engine_name: &g.engine_name,
            facts: &g.facts,
            favourite: g.favourite,
            genre: &g.genre,
            hero: &g.hero,
            hue: g.hue,
            libretro: g.libretro,
            marquee: &g.marquee,
            miximage: &g.miximage,
            packaged: g.packaged,
            patched: g.patched,
            path: &g.path,
            play_seconds: g.play_seconds,
            played: g.played_at,
            players: &g.players,
            plays: g.plays,
            publisher: &g.publisher,
            rating: g.rating,
            state_auto: g.state_auto,
            state_picture: &g.state_picture,
            state_when: g.state_when,
            states_count: g.states_count,
            system: &g.system,
            title: &g.title,
            video: &g.video,
            year: &g.year,
        }
    }
}

/// The games less the one at `path`, as Home's shelf leaves out the suspended game; all of them for an empty path.
pub fn without(games: Vec<GameRow>, path: &str) -> Vec<GameRow> {
    games.into_iter().filter(|g| path.is_empty() || g.path != path).collect()
}

/// The games read from `to_json`'s text; none from text that is not such an array.
pub fn from_json(text: &str) -> Vec<GameRow> {
    let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let words = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    rows.iter()
        .map(|v| GameRow {
            path: words(v, "path"),
            system: words(v, "system"),
            title: words(v, "title"),
            hue: v.get("hue").and_then(Value::as_f64).unwrap_or_default(),
            favourite: v.get("favourite").and_then(Value::as_bool).unwrap_or_default(),
            cover: words(v, "cover"),
            hero: words(v, "hero"),
            box3d: words(v, "box3d"),
            miximage: words(v, "miximage"),
            marquee: words(v, "marquee"),
            video: words(v, "video"),
            console: words(v, "console"),
            facts: words(v, "facts"),
            played_at: v.get("played").and_then(Value::as_i64).unwrap_or_default(),
            plays: v.get("plays").and_then(Value::as_i64).unwrap_or_default(),
            play_seconds: v.get("playSeconds").and_then(Value::as_i64).unwrap_or_default(),
            year: words(v, "year"),
            genre: words(v, "genre"),
            developer: words(v, "developer"),
            publisher: words(v, "publisher"),
            players: words(v, "players"),
            rating: v.get("rating").and_then(Value::as_f64),
            states_count: v.get("statesCount").and_then(Value::as_u64).unwrap_or_default() as usize,
            state_picture: words(v, "statePicture"),
            state_when: v.get("stateWhen").and_then(Value::as_i64).unwrap_or_default(),
            state_auto: v.get("stateAuto").and_then(Value::as_bool).unwrap_or_default(),
            engine_name: words(v, "engineName"),
            libretro: v.get("libretro").and_then(Value::as_bool).unwrap_or_default(),
            disc_count: v.get("discCount").and_then(Value::as_u64).unwrap_or_default() as usize,
            patched: v.get("patched").and_then(Value::as_bool).unwrap_or_default(),
            packaged: v.get("packaged").and_then(Value::as_bool).unwrap_or_default(),
        })
        .collect()
}
