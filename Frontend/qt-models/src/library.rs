//! The library screen's navigation as plain Rust (EmuSen_Qt.md §1.2.1): the places (all games, favourites, recently
//! played) and then each console that has games, in the systems table's order, each derived from what the systems and
//! the library declare, with nothing per console written here. A source answers; the rows are made from its answers.

use crate::keyed::{Keyed, KeyedRows};
use std::collections::{HashMap, HashSet};
use crate::esde_shelves::{Esde, EsdeSettings, EsdeState, MediaIndex, Plays};
use crate::gamelists::{Collection, Gamelists};
use std::sync::Arc;
use crate::words;
use emusen_crystal_client::shapes::SystemRow;
use emusen_kit_core::world::{hex, shape_of, world_line, WorldBody, WorldRing};
use emusen_platform_client::library::GameFile;

/// What the library view reads, from the client crates or a test's fake.
pub trait LibrarySource: Send + Sync {
    /// The systems, the table's first in its order.
    fn systems(&self) -> Result<Vec<SystemRow>, String>;
    /// The library's games, found afresh.
    fn games(&self) -> Result<Vec<GameFile>, String>;
    /// The paths of `games` that are favourites.
    fn favourites(&self, games: &[GameFile]) -> Result<Vec<String>, String>;
    /// The paths of `games` the player hid from the library (games.db's `hidden` edit); a source with no records hides none.
    fn hidden(&self, _games: &[GameFile]) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// The names the player gave games in Edit Details (games.db's `name` edit), by path; a source with no records has none.
    fn names(&self, _games: &[GameFile]) -> Result<Vec<(String, String)>, String> {
        Ok(Vec::new())
    }
    /// The paths of `games` that have been played, the most recent first.
    fn recent(&self, games: &[GameFile]) -> Result<Vec<String>, String>;
    /// The engine each system runs now, by system id: the player's stored choice, else the console's default
    /// (EmuSen_Interface.md §24.6). A system left out shows no engine.
    fn engines(&self, systems: &[SystemRow]) -> Result<Vec<(String, Engine)>, String>;
    /// Each game's file of the first of `types` the media store has, by path (EmuSen_Interface.md §21); a source with no
    /// store has none.
    fn media(&self, _systems: &[SystemRow], _games: &[GameFile], _types: &[&str]) -> Result<Vec<(String, String)>, String> {
        Ok(Vec::new())
    }
    /// When each played game was last played, by path, in seconds since 1970.
    fn played(&self, _games: &[GameFile]) -> Result<Vec<(String, i64)>, String> {
        Ok(Vec::new())
    }
    /// Records the game at `path` as started now, as a game the player opens is (games.db's `started`); a source with no
    /// records keeps none.
    fn started(&self, _path: &str) -> Result<(), String> {
        Ok(())
    }
    /// Turns the game at `path` a favourite or back (games.db's `toggle_favourite`); a source with no records keeps none.
    fn toggle_favourite(&self, _path: &str) -> Result<(), String> {
        Ok(())
    }
    /// The shelves' systems in the runtime's order, which Choose a console follows (EmuSen_Interface.md §24.1); none
    /// leaves the systems' own order.
    fn shelves(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// The player's settings as Galaxia's model reads them; null where there are none.
    fn settings(&self) -> Result<serde_json::Value, String> {
        Ok(serde_json::Value::Null)
    }
    /// Each game's metadata as the scraper resolves it (EmuSen_Backend.md §30.3, `metadata`), by path; a source with no
    /// scraper has none, and the file names the game.
    fn metadata(&self, _games: &[GameFile]) -> Result<Vec<(String, crate::esde_shelves::Metadata)>, String> {
        Ok(Vec::new())
    }
    /// How often and how long each played game was played, by path, as games.db records it.
    fn plays(&self, _games: &[GameFile]) -> Result<Vec<(String, Plays)>, String> {
        Ok(Vec::new())
    }
    /// A system's firmware files with the status the runtime finds for each (`firmware_status`); none where it names
    /// none, the runtime's words where it cannot say.
    fn firmware(&self, _system: &str) -> Result<Vec<emusen_crystal_client::shapes::FirmwareFile>, String> {
        Ok(Vec::new())
    }
    /// The media found for the shelves named by their ES-DE systems: the media store's and the ES-DE folder's files, the
    /// store's first (esde_shelves::MediaIndex); a source with neither has none.
    fn media_index(&self, _systems: &[String]) -> Result<MediaIndex, String> {
        Ok(MediaIndex::default())
    }
    /// The player's collections and their members, from games.db.
    fn collections(&self) -> Result<Vec<Collection>, String> {
        Ok(Vec::new())
    }
    /// Each console's screen kind by its catalog console (Serenity's `screens`); none from a source with no catalogue.
    fn screens(&self) -> Result<Vec<(String, String)>, String> {
        Ok(Vec::new())
    }
    /// How many cheats the game at `path` on `console` has in its own list (cheats.rs); a source with no lists has none.
    fn cheats(&self, _console: &str, _path: &str) -> Result<usize, String> {
        Ok(0)
    }
    /// Records `seconds` played of the game at `path`, under the player's limit of `max_hours` (games.db's `played`); the
    /// seconds kept, none where tracking is off or the launch ran past the limit. A source with no records keeps none.
    fn played_for(&self, _path: &str, _seconds: f64, _max_hours: i32) -> Result<Option<f64>, String> {
        Ok(None)
    }
    /// Each ES-DE folder link the player set, by the folder's path on disk, to the linked game's file.
    fn folder_links(&self) -> Result<Vec<(String, String)>, String> {
        Ok(Vec::new())
    }
    /// How many saved states `game` has, slots and the automatic one, where Galaxia's save paths put them; a source with no
    /// saves has none.
    fn state_count(&self, _game: &GameFile) -> Result<usize, String> {
        Ok(0)
    }
    /// Saved state counts for `games`, keyed by path; default delegates to `state_count` per game.
    fn state_counts(&self, games: &[GameFile]) -> Result<Vec<(String, usize)>, String> {
        let mut out = Vec::new();
        for g in games {
            let n = self.state_count(g)?;
            if n > 0 {
                out.push((g.path.clone(), n));
            }
        }
        Ok(out)
    }
    /// Saved state entries of `game`, newest first; empty when no saves exist.
    fn states(&self, _game: &GameFile) -> Result<Vec<crate::game_page::State>, String> {
        Ok(Vec::new())
    }
    /// Saved state summaries for `games`, keyed by path; default derives from `states` else `state_count`.
    fn state_summaries(&self, games: &[GameFile]) -> Result<Vec<(String, LatestState)>, String> {
        let mut out = Vec::new();
        for g in games {
            let list = self.states(g)?;
            if let Some(newest) = list.first() {
                out.push((
                    g.path.clone(),
                    LatestState {
                        count: list.len(),
                        picture: newest.picture.clone(),
                        when: newest.when,
                        auto: matches!(newest.slot, crate::game_page::Slot::Auto),
                    },
                ));
            } else {
                let count = self.state_count(g)?;
                if count > 0 {
                    out.push((g.path.clone(), LatestState { count, ..LatestState::default() }));
                }
            }
        }
        Ok(out)
    }
    /// Distinct installed core counts `(native, libretro)`; default `(0, 0)`.
    fn core_counts(&self) -> Result<(usize, usize), String> {
        Ok((0, 0))
    }
    /// Curated console slice artwork paths keyed by system id; empty where none is installed.
    fn console_art(&self, _systems: &[SystemRow]) -> Result<Vec<(String, String)>, String> {
        Ok(Vec::new())
    }
    /// Full records table snapshot (`{ path: record }`) to avoid repeated C-ABI queries in one refresh.
    fn records_table(&self) -> Result<Option<serde_json::Value>, String> {
        Ok(None)
    }
    /// Full edits table snapshot (`{ path: edits }`) to avoid repeated C-ABI queries in one refresh.
    fn edits_table(&self) -> Result<Option<serde_json::Value>, String> {
        Ok(None)
    }
}

/// The facts a games view draws beside its focused game (EmuSen_Qt.md §3.4.10), each empty or 0 where the program holds none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameFacts {
    /// The game's file, whose facts these are.
    pub path: String,
    /// Its year of release, from the scraper's release date, which a refresh reads only for the sorts that need it.
    pub year: String,
    /// The scraper's genre, as it keeps it.
    pub genre: String,
    /// The scraper's players, in words: "1 to 2 players" (`words::players`).
    pub players: String,
    /// The scraper's description.
    pub description: String,
    /// Its time played, games.db's, in words: "3 h 20 min" (`words::time_played`); empty under a minute.
    pub time_played: String,
    /// How many saved states it has.
    pub states: usize,
}

/// A game's seconds played as the catalog last read them; 0 for none.
pub fn seconds_played(catalog: &Catalog, path: &str) -> i64 {
    catalog.plays.iter().find(|(p, _)| p == path).map_or(0, |(_, n)| n.seconds)
}

/// The facts of one game: its metadata by one scraper answer, its `seconds` played, and its states counted where they
/// are saved. Run off the GUI thread.
pub fn facts_of(source: &dyn LibrarySource, game: &GameFile, seconds: i64) -> Result<GameFacts, String> {
    let metadata = source.metadata(std::slice::from_ref(game))?.into_iter().next().map(|(_, m)| m).unwrap_or_default();
    let field = |key: &str| metadata.get(key).cloned().unwrap_or_default();
    Ok(GameFacts {
        path: game.path.clone(),
        year: crate::esde_shelves::release_date(&metadata).and_then(|d| crate::esde_shelves::year_of(&d)).unwrap_or_default(),
        genre: field("genre"),
        players: words::players(&field("players")),
        description: field("description"),
        time_played: words::time_played(seconds).unwrap_or_default(),
        states: source.state_count(game)?,
    })
}

/// An engine as a tile shows it: its name from its own info, and whether it is a hosted libretro core.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Engine {
    /// The name the choice stores.
    pub id: String,
    /// The name shown: a libretro core's corename, an EmuSen core's original name (`without_port_mark`).
    pub name: String,
    pub libretro: bool,
}

/// A core's original name as shown: VenusRT and "VenusRT (Rust)" read Venus (EmuSen_Interface.md §24.6, R-20261116-14).
pub fn without_port_mark(name: &str) -> &str {
    let name = name.strip_suffix(" (Rust)").unwrap_or(name);
    match name.strip_suffix("RT") {
        Some(rest) if rest.chars().last().is_some_and(char::is_lowercase) => rest,
        _ => name,
    }
}

/// A row's kind: a place, or a console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Place,
    Console,
}

impl Kind {
    /// The kind as QML reads it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Place => "place",
            Kind::Console => "console",
        }
    }
}

/// One row of the library's navigation; every word a screen shows of it is here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibraryRow {
    pub kind: Option<Kind>,
    /// "all", "favourites", "recent", or the console's system id.
    pub key: String,
    pub name: String,
    /// The grid's heading for the row: a place's short name, a console's name.
    pub heading: String,
    pub count: usize,
    /// How many of a console's games were played: those with a last-played time in the catalogue (`Catalog::played`).
    pub played: usize,
    /// How many of a console's games are favourites.
    pub favourites: usize,
    pub hue: f64,
    pub body: String,
    pub maker: String,
    pub year: i32,
    /// The console's full name, the systems table's `name`; a place's own name.
    pub full_name: String,
    /// The line under the name: the count, or a place's own words.
    pub status: String,
    /// The focused row's facts beneath the rows.
    pub facts: String,
    /// The engine the console runs now (the choice's stored name), its shown name and its kind.
    pub engine: String,
    pub engine_name: String,
    pub libretro: bool,
    /// The mark before the engine's name: its astronomical symbol, its maker's glyph, or libretro's badge (§24.6).
    pub engine_mark: String,
    /// The console's world as one line, from the systems table's look (EmuSen_Kit.md §7.18).
    pub world: String,
    /// The screen the console drove, in words ("CRT, television"); empty where the catalogue names none.
    pub screen: String,
    /// Whether the console boots with no game inserted (disk/BIOS/cartridge-less boot).
    pub starts_empty: bool,
    /// Curated console slice artwork path or gameplay screenshot fallback; empty where none exists.
    pub art: String,
    /// Canonical short name for compact tags and monolith eyebrows ("PS1", "SNES", "GBC").
    pub short_name: String,
    /// Whether this empty-boot console is missing required BIOS/firmware files.
    pub missing_bios: bool,
    /// The row's first games as GameModel reads them, the covers Choose a console fans; empty until a refresh.
    pub fan: String,
}

impl LibraryRow {
    /// The name a console's tile shows: its full name where it has one, else its short one (`Library.consoles`' displayName).
    pub fn shown_name(&self) -> &str {
        if self.full_name.is_empty() { &self.name } else { &self.full_name }
    }
}

impl Keyed for LibraryRow {
    fn key(&self) -> &str {
        &self.key
    }
}

/// The places, their keys and their names, in order (EmuSen_Interface.md §24).
pub const PLACES: [(&str, &str); 3] = [("all", "All games"), (FAVOURITES, "Favourites"), (RECENT, "Recently played")];

/// A console's games, as `section_kind` names the list.
pub const CONSOLE_KIND: &str = "console";

/// Which list a section is, as a theme is told it (R-20261115-13): every game, the favourites, the recently played, or a console's games; none for no section.
pub fn section_kind(key: &str) -> &'static str {
    match key {
        "" => "",
        ALL => ALL,
        FAVOURITES => FAVOURITES,
        RECENT => RECENT,
        _ => CONSOLE_KIND,
    }
}

/// The places' headings on the grid, as the accepted render writes them (EmuSen_Interface.md §24.2).
pub const PLACE_HEADINGS: [&str; 3] = ["All", "Favourites", "Recent"];

/// The recently played games' key, which Home's shelf shows.
pub const RECENT: &str = "recent";
/// Every game's key.
pub const ALL: &str = "all";

/// The setting that lists hidden games with the rest (`AppSettings.ShowHiddenGames`).
pub const SHOW_HIDDEN: &str = "ShowHiddenGames";

/// The favourites' key, which Choose a console's Y opens as a place.
pub const FAVOURITES: &str = "favourites";

/// Summary of a game's newest save state and total occupied slot count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LatestState {
    pub count: usize,
    pub picture: String,
    pub when: i64,
    pub auto: bool,
}

/// What a refresh read of the games: each game, which are favourites, and which were played, the most recent first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    pub games: Vec<GameFile>,
    pub favourites: Vec<String>,
    pub recent: Vec<String>,
    /// Each game's cover file, by path.
    pub covers: Vec<(String, String)>,
    /// Each played game's hero art, by path: the first of `HERO` the media store has.
    pub heroes: Vec<(String, String)>,
    /// Each game's 3D box art, by path.
    pub boxes_3d: Vec<(String, String)>,
    /// Each game's miximage art, by path.
    pub miximages: Vec<(String, String)>,
    /// Each played game's clear-logo marquee art, by path.
    pub marquees: Vec<(String, String)>,
    /// Each game's video preview clip, by path, when `PlayVideos` is enabled.
    pub videos: Vec<(String, String)>,
    /// Saved state counts, by path.
    pub states_counts: Vec<(String, usize)>,
    /// Newest saved state summary, by path.
    pub latest_states: Vec<(String, LatestState)>,
    /// Active engine resolved per system id.
    pub engines: Vec<(String, Engine)>,
    /// Distinct installed native core count.
    pub native_cores: usize,
    /// Distinct installed libretro core count.
    pub libretro_cores: usize,
    /// Whether `AppSettings.PlayVideos` is enabled.
    pub play_videos: bool,
    /// When each played game was last played, by path, in seconds since 1970.
    pub played: Vec<(String, i64)>,
    /// The player's settings.
    pub settings: serde_json::Value,
    /// How often and how long each played game was played, by path (games.db).
    pub plays: Vec<(String, Plays)>,
    /// Each game's metadata as the scraper resolves it, by path; read once a refresh for the grid's sorts and the ES-DE view.
    pub metadata: Vec<(String, crate::esde_shelves::Metadata)>,
    /// The firmware line of each system that starts empty, by its id: Start Console's pane (Mistress's `FirmwareLine`).
    pub firmware: Vec<(String, String)>,
    /// The names the player gave games, by path; a game with none is named by its file.
    pub names: Vec<(String, String)>,
    /// The player's collections and their members (games.db).
    pub collections: Vec<Collection>,
    /// How many cheats the game last played has in its list; 0 where none was played.
    pub last_cheats: usize,
    /// Each console's screen kind, by its catalog console (`LibrarySource::screens`).
    pub screens: Vec<(String, String)>,
    /// Curated console slice artwork paths (and unplayed screenshot fallbacks), by system id.
    pub console_art: Vec<(String, String)>,
}

/// One game as the screens show it: its title from its file name, its console, its console's hue, its cover and its facts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameRow {
    pub path: String,
    pub system: String,
    pub title: String,
    pub hue: f64,
    pub favourite: bool,
    /// The cover's file; empty for a game with no art, which shows the generated card.
    pub cover: String,
    /// The hero art's file, read for played games alone; empty for none.
    pub hero: String,
    /// The 3D box art's file; empty for none.
    pub box3d: String,
    /// The miximage art's file; empty for none.
    pub miximage: String,
    /// The clear-logo marquee art's file; empty for none.
    pub marquee: String,
    /// The preview video clip's file; empty for none.
    pub video: String,
    /// The console's name, as the facts begin.
    pub console: String,
    /// The console's name and when it was last played: "Super Nintendo · 3 h ago".
    pub facts: String,
    /// When it was last played, in seconds since 1970; 0 for never.
    pub played_at: i64,
    /// How many times it was played (games.db); 0 for never.
    pub plays: i64,
    /// Its year of release, from the scraper's release date; empty where none is known.
    pub year: String,
    /// Its genre, from the scraper's metadata; empty where none is known.
    pub genre: String,
    /// Its rating from 0 to 1, the scraper's; none where none is known.
    pub rating: Option<f64>,
    /// How many save states it has; 0 for none.
    pub states_count: usize,
    /// Newest save state preview picture path; empty for none.
    pub state_picture: String,
    /// Newest save state timestamp in seconds since 1970; 0 for none.
    pub state_when: i64,
    /// Whether the newest save state is the automatic resume slot.
    pub state_auto: bool,
    /// Active core display name for this game's console.
    pub engine_name: String,
    /// Whether the active core is a libretro core.
    pub libretro: bool,
    /// How many discs the game holds (`.m3u` count or 1).
    pub disc_count: usize,
    /// Whether soft patches are active in its package.
    pub patched: bool,
    /// Whether the game is held inside a game package.
    pub packaged: bool,
    /// Total seconds played from games.db.
    pub play_seconds: i64,
    /// Scraper developer metadata.
    pub developer: String,
    /// Scraper publisher metadata.
    pub publisher: String,
    /// Scraper players metadata (e.g. "1-2").
    pub players: String,
}

/// The media store's type for a cover, 3D box, miximage, marquee, and video.
pub const COVER: &str = "cover";
pub const BOX3D: &str = "3dbox";
pub const MIXIMAGE: &str = "miximage";
pub const MARQUEE: &str = "marquee";
pub const VIDEO: &str = "video";

/// Disc count for a game file: `.m3u` playlist entry count (>= 1) or 1.
pub fn disc_count_of(path: &str) -> usize {
    if !path.to_ascii_lowercase().ends_with(".m3u") {
        return 1;
    }
    std::fs::read_to_string(path)
        .map(|text| text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).count().max(1))
        .unwrap_or(1)
}

/// Whether `package` points to a game package with active soft-patch layers.
pub fn is_patched_package(package: Option<&str>) -> bool {
    package.is_some_and(|folder| crate::game_page_source::package_save_key(std::path::Path::new(folder)).is_some())
}

/// A game's hero art, the picture Home's top shows for a game with no session: fan art, else a screenshot, else the
/// title screen, as Mistress's game art chooses it (EmuSen_Qt.md §7.1, step 6).
pub const HERO: [&str; 3] = ["fanart", "screenshot", "titlescreen"];

/// A game's title: its file name without the extension.
pub fn title_of(path: &str) -> String {
    let name = std::path::Path::new(path);
    name.file_stem().or(name.file_name()).map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// The games a row of the navigation leads to: all of them by title, the favourites by title, the recently played the
/// most recent first, or a console's by title.
pub fn games_of(key: &str, systems: &[SystemRow], catalog: &Catalog) -> Vec<GameRow> {
    games_of_at(key, systems, catalog, words::now())
}

/// A console's name as a game's facts begin: its display name, else the table's name.
pub fn console_name(s: &SystemRow) -> String {
    if s.display_name.is_empty() { s.name.clone() } else { s.display_name.clone() }
}

/// As `games_of`, each game's facts said at `now`, in seconds since 1970.
pub fn games_of_at(key: &str, systems: &[SystemRow], catalog: &Catalog, now: i64) -> Vec<GameRow> {
    let all = game_rows(systems, catalog, now);
    if key == RECENT {
        return recent_of(&all, catalog);
    }
    let mut out: Vec<GameRow> = all
        .into_iter()
        .filter(|g| match key {
            "all" => true,
            FAVOURITES => g.favourite,
            system => g.system == system,
        })
        .collect();
    out.sort_by_cached_key(|g| g.title.to_lowercase());
    out
}

/// Every game as a row, in the catalog's order: one pass, each fact found by its path in a map.
fn game_rows(systems: &[SystemRow], catalog: &Catalog, now: i64) -> Vec<GameRow> {
    let by_path = |pairs: &[(String, String)]| -> HashMap<String, String> { pairs.iter().cloned().collect() };
    let (covers, heroes, names) = (by_path(&catalog.covers), by_path(&catalog.heroes), by_path(&catalog.names));
    let (boxes_3d, miximages) = (by_path(&catalog.boxes_3d), by_path(&catalog.miximages));
    let (marquees, videos) = (by_path(&catalog.marquees), by_path(&catalog.videos));
    let states: HashMap<&str, usize> = catalog.states_counts.iter().map(|(p, n)| (p.as_str(), *n)).collect();
    let latest_states: HashMap<&str, &LatestState> = catalog.latest_states.iter().map(|(p, s)| (p.as_str(), s)).collect();
    let engines: HashMap<&str, &Engine> = catalog.engines.iter().map(|(id, e)| (id.as_str(), e)).collect();
    let played: HashMap<&str, i64> = catalog.played.iter().map(|(p, at)| (p.as_str(), *at)).collect();
    let favourites: HashSet<&str> = catalog.favourites.iter().map(String::as_str).collect();
    let consoles: HashMap<&str, &SystemRow> = systems.iter().map(|s| (s.id.as_str(), s)).collect();
    let plays: HashMap<&str, crate::esde_shelves::Plays> = catalog.plays.iter().map(|(p, n)| (p.as_str(), *n)).collect();
    let metadata: HashMap<&str, &crate::esde_shelves::Metadata> = catalog.metadata.iter().map(|(p, m)| (p.as_str(), m)).collect();
    catalog
        .games
        .iter()
        .map(|g| {
            let system = g.system.clone().unwrap_or_default();
            let of = consoles.get(system.as_str());
            let console = of.map(|s| console_name(s)).unwrap_or_default();
            let when = played.get(g.path.as_str()).map(|at| words::ago(*at, now));
            let meta = metadata.get(g.path.as_str());
            let play = plays.get(g.path.as_str()).copied().unwrap_or_default();
            let latest = latest_states.get(g.path.as_str()).copied();
            let engine = engines.get(system.as_str()).copied();
            GameRow {
                title: names.get(&g.path).cloned().unwrap_or_else(|| title_of(&g.path)),
                hue: of.map_or(0.0, |s| s.look.hue),
                favourite: favourites.contains(g.path.as_str()),
                cover: covers.get(&g.path).cloned().unwrap_or_default(),
                hero: heroes.get(&g.path).cloned().unwrap_or_default(),
                box3d: boxes_3d.get(&g.path).cloned().unwrap_or_default(),
                miximage: miximages.get(&g.path).cloned().unwrap_or_default(),
                marquee: marquees.get(&g.path).cloned().unwrap_or_default(),
                video: videos.get(&g.path).cloned().unwrap_or_default(),
                facts: [Some(console.clone()), when].into_iter().flatten().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" · "),
                played_at: played.get(g.path.as_str()).copied().unwrap_or(0),
                plays: play.count,
                play_seconds: play.seconds,
                year: meta.and_then(|m| crate::esde_shelves::release_date(m)).and_then(|d| crate::esde_shelves::year_of(&d)).unwrap_or_default(),
                genre: meta.and_then(|m| m.get("genre")).cloned().unwrap_or_default(),
                developer: meta.and_then(|m| m.get("developer")).cloned().unwrap_or_default(),
                publisher: meta.and_then(|m| m.get("publisher")).cloned().unwrap_or_default(),
                players: meta.and_then(|m| m.get("players")).cloned().unwrap_or_default(),
                rating: meta.and_then(|m| crate::esde_shelves::rating(m)),
                states_count: latest.map(|s| s.count).or_else(|| states.get(g.path.as_str()).copied()).unwrap_or(0),
                state_picture: latest.map(|s| s.picture.clone()).unwrap_or_default(),
                state_when: latest.map_or(0, |s| s.when),
                state_auto: latest.is_some_and(|s| s.auto),
                engine_name: engine.map(|e| e.name.clone()).unwrap_or_default(),
                libretro: engine.is_some_and(|e| e.libretro),
                disc_count: disc_count_of(&g.path),
                patched: is_patched_package(g.package.as_deref()),
                packaged: g.package.is_some(),
                path: g.path.clone(),
                system,
                console,
            }
        })
        .collect()
}

/// The recently played of `all`, the most recent first.
fn recent_of(all: &[GameRow], catalog: &Catalog) -> Vec<GameRow> {
    let at: HashMap<&str, &GameRow> = all.iter().map(|g| (g.path.as_str(), g)).collect();
    catalog.recent.iter().filter_map(|p| at.get(p.as_str()).map(|g| (*g).clone())).collect()
}

/// How many covers Choose a console fans for the focused row (EmuSen_Interface.md §24.1).
pub const FAN: usize = 4;

/// Each row's games as GameModel reads them, by the row's key, and the rows given their fans: worked out once a
/// refresh, off the GUI thread, so a screen's step or a grid's opening never walks the library (EmuSen_Qt.md §7.1).
pub fn lists_of(rows: &mut [LibraryRow], systems: &[SystemRow], catalog: &Catalog, now: i64) -> HashMap<String, String> {
    let all = game_rows(systems, catalog, now);
    let mut sorted: Vec<&GameRow> = all.iter().collect();
    sorted.sort_by_cached_key(|g| g.title.to_lowercase());
    let mut lists = HashMap::new();
    let recent = recent_of(&all, catalog);
    for row in rows.iter_mut() {
        let games: Vec<&GameRow> = if row.key == RECENT {
            recent.iter().collect()
        } else {
            sorted
                .iter()
                .copied()
                .filter(|g| match row.key.as_str() {
                    "all" => true,
                    FAVOURITES => g.favourite,
                    system => g.system == system,
                })
                .collect()
        };
        row.fan = crate::games::to_json(games[..games.len().min(FAN)].iter().copied());
        lists.insert(row.key.clone(), crate::games::to_json(games));
    }
    lists.entry(RECENT.to_owned()).or_insert_with(|| crate::games::to_json(&recent));
    lists
}

/// The rows for what a source answered: the places with their counts, then each system that has games.
pub fn rows(systems: &[SystemRow], catalog: &Catalog, engines: &[(String, Engine)]) -> Vec<LibraryRow> {
    with_consoles(place_rows(catalog), console_rows(systems, catalog, engines))
}

/// The places' rows followed by the consoles' that have games.
fn with_consoles(mut places: Vec<LibraryRow>, consoles: Vec<LibraryRow>) -> Vec<LibraryRow> {
    places.extend(consoles.into_iter().filter(|r| r.count > 0));
    places
}

/// The three places' rows: all games, the favourites and the recently played.
fn place_rows(catalog: &Catalog) -> Vec<LibraryRow> {
    let last = catalog.recent.first().map(|p| title_of(p));
    let lines = [
        words::games(catalog.games.len()),
        words::FAVOURITES_LINE.to_owned(),
        words::last_played(last.as_deref()),
    ];
    let counts = [catalog.games.len(), catalog.favourites.len(), catalog.recent.len()];
    PLACES
        .into_iter()
        .zip(counts)
        .zip(lines)
        .zip(PLACE_HEADINGS)
        .map(|((((key, name), count), status), heading)| LibraryRow {
            kind: Some(Kind::Place),
            key: key.into(),
            name: name.into(),
            heading: heading.into(),
            full_name: name.into(),
            facts: words::games(count),
            count,
            status,
            art: catalog
                .console_art
                .iter()
                .find(|(id, p)| id == &key && !p.is_empty())
                .map(|(_, p)| p.clone())
                .unwrap_or_default(),
            ..LibraryRow::default()
        })
        .collect()
}

/// Each system's console row, those with no games among them, in the systems' order: a system with no engine has a row too.
pub fn console_rows(systems: &[SystemRow], catalog: &Catalog, engines: &[(String, Engine)]) -> Vec<LibraryRow> {
    let played: HashMap<&str, i64> = catalog.played.iter().map(|(p, at)| (p.as_str(), *at)).collect();
    let favourites: HashSet<&str> = catalog.favourites.iter().map(String::as_str).collect();
    let heroes: HashMap<&str, &str> = catalog.heroes.iter().filter(|(_, p)| !p.is_empty()).map(|(k, p)| (k.as_str(), p.as_str())).collect();
    let mut out = Vec::with_capacity(systems.len());
    for s in systems {
        let games = || catalog.games.iter().filter(|g| g.system.as_deref() == Some(s.id.as_str()));
        let count = games().count();
        let engine = engines.iter().find(|(id, _)| id == &s.id).map(|(_, e)| e.clone()).unwrap_or_default();
        let mark = if engine.name.is_empty() { String::new() } else { engine_mark(&engine.name, engine.libretro, &s.look.body) };
        let runs_on = if engine.name.is_empty() { String::new() } else { words::runs_on(&engine.name, engine.libretro) };
        let art = catalog
            .console_art
            .iter()
            .find(|(id, p)| id == &s.id && !p.is_empty())
            .map(|(_, p)| p.clone())
            .or_else(|| games().find_map(|g| heroes.get(g.path.as_str()).map(|p| (*p).to_owned())))
            .unwrap_or_default();
        out.push(LibraryRow {
            kind: Some(Kind::Console),
            key: s.id.clone(),
            name: if s.display_name.is_empty() { s.name.clone() } else { s.display_name.clone() },
            heading: if s.display_name.is_empty() { s.name.clone() } else { s.display_name.clone() },
            full_name: s.name.clone(),
            status: words::games(count),
            facts: words::facts(&s.manufacturer, s.release_year, count, &runs_on),
            count,
            played: games().filter(|g| played.get(g.path.as_str()).is_some_and(|at| *at > 0)).count(),
            favourites: games().filter(|g| favourites.contains(g.path.as_str())).count(),
            hue: s.look.hue,
            body: s.look.body.clone(),
            maker: s.manufacturer.clone(),
            year: s.release_year,
            engine: engine.id,
            engine_name: engine.name,
            engine_mark: mark,
            libretro: engine.libretro,
            world: world_line_of(s),
            screen: catalog.screens.iter().find(|(c, _)| c == &s.console).map(|(_, kind)| words::screen(kind).to_owned()).unwrap_or_default(),
            starts_empty: s.starts_empty,
            art,
            short_name: words::console_short_name(&s.id, &s.console, &s.display_name),
            missing_bios: s.starts_empty && catalog.firmware.iter().find(|(id, _)| id == &s.id).is_some_and(|(_, line)| line.starts_with('✗')),
            fan: String::new(),
        });
    }
    out
}

pub use emusen_kit_core::planet_mark::SKY_NAMED;

/// The mark before an engine's name, a property of the engine (§24.6), from its one owner, kit-core's `planet_mark`.
pub fn engine_mark(name: &str, libretro: bool, body: &str) -> String {
    emusen_kit_core::planet_mark::of(name, libretro, body)
}

/// A console's body from the systems table's look, the one owner of which console is which body (EmuSen_Interface.md
/// §24.6): its shape, its three colours where the table gives three, and its features.
pub fn world_of(s: &SystemRow) -> WorldBody {
    let colours: Vec<_> = s.look.palette.iter().filter_map(|c| hex(c)).collect();
    WorldBody {
        shape: shape_of(&s.look.body),
        palette: <[_; 3]>::try_from(colours).ok(),
        craters: s.look.craters,
        bands: s.look.bands,
        cap: s.look.cap,
        ring: WorldRing::None,
        moons: s.look.moons.min(2) as u8,
    }
}

/// A console's world as the kit's one line: its hue and its body.
pub fn world_line_of(s: &SystemRow) -> String {
    world_line(s.look.hue, &world_of(s))
}

/// Moonrise's planets: one world for each system the table lists with an engine, in the table's order, each the body its
/// tile shows (EmuSen_Interface.md §22, §24.6).
pub fn splash_worlds(systems: &[SystemRow]) -> Vec<String> {
    systems.iter().filter(|s| !s.engines.is_empty()).map(world_line_of).collect()
}

/// The installed cores as the systems name them, each once in the table's first order: Eclipse's splash's planets (EmuSen_Qt.md §3.4.8).
pub fn installed_cores(systems: &[SystemRow]) -> Vec<String> {
    let mut cores: Vec<String> = Vec::new();
    for engine in systems.iter().flat_map(|s| s.engines.iter()) {
        if !cores.contains(engine) {
            cores.push(engine.clone());
        }
    }
    cores
}

/// What one refresh read: the systems, the games and the rows made of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    pub systems: Vec<SystemRow>,
    pub catalog: Catalog,
    pub rows: Vec<LibraryRow>,
    /// Every console a core runs, those with no games among them, in the shelves' order (`cored`).
    pub cored: Vec<LibraryRow>,
    /// Each row's games as GameModel reads them, by the row's key (`lists_of`).
    pub lists: HashMap<String, String>,
    /// The ES-DE view's settings, and its texts while a theme is the library's look (esde_shelves).
    pub esde_settings: EsdeSettings,
    pub esde: Esde,
    /// What the gamelist rules were given and built, so a choice of the List card lists again without reading.
    pub esde_state: EsdeState,
}

/// One refresh's answer, or the words for why it could not.
pub type Refreshed = Result<Read, String>;

/// A source's first read for an ES-DE theme: the systems, the games and the player's records without the metadata, the
/// plays or the media (so the grid's Most played, Year and Rating sort by name until then), which the whole read brings after it, so the theme's view is shown first (EmuSen_Qt.md §4.15).
pub struct FirstLook<'a>(pub &'a dyn LibrarySource);

impl LibrarySource for FirstLook<'_> {
    fn systems(&self) -> Result<Vec<SystemRow>, String> {
        self.0.systems()
    }
    fn games(&self) -> Result<Vec<GameFile>, String> {
        self.0.games()
    }
    fn favourites(&self, games: &[GameFile]) -> Result<Vec<String>, String> {
        self.0.favourites(games)
    }
    fn recent(&self, games: &[GameFile]) -> Result<Vec<String>, String> {
        self.0.recent(games)
    }
    fn engines(&self, systems: &[SystemRow]) -> Result<Vec<(String, Engine)>, String> {
        self.0.engines(systems)
    }
    fn played(&self, games: &[GameFile]) -> Result<Vec<(String, i64)>, String> {
        self.0.played(games)
    }
    fn shelves(&self) -> Result<Vec<String>, String> {
        self.0.shelves()
    }
    fn settings(&self) -> Result<serde_json::Value, String> {
        self.0.settings()
    }
    fn collections(&self) -> Result<Vec<Collection>, String> {
        self.0.collections()
    }
    fn screens(&self) -> Result<Vec<(String, String)>, String> {
        self.0.screens()
    }
    fn cheats(&self, console: &str, path: &str) -> Result<usize, String> {
        self.0.cheats(console, path)
    }
    fn folder_links(&self) -> Result<Vec<(String, String)>, String> {
        self.0.folder_links()
    }
    fn console_art(&self, systems: &[SystemRow]) -> Result<Vec<(String, String)>, String> {
        self.0.console_art(systems)
    }
    fn records_table(&self) -> Result<Option<serde_json::Value>, String> {
        self.0.records_table()
    }
    fn edits_table(&self) -> Result<Option<serde_json::Value>, String> {
        self.0.edits_table()
    }
}

pub fn favourites_from_records(records: &serde_json::Value, games: &[GameFile]) -> Vec<String> {
    let favourite = |g: &&GameFile| records.get(&g.path).and_then(|r| r.get("favourite")).and_then(serde_json::Value::as_bool).unwrap_or(false);
    games.iter().filter(favourite).map(|g| g.path.clone()).collect()
}

pub fn hidden_from_edits(edits: &serde_json::Value, games: &[GameFile]) -> Vec<String> {
    let hidden = |g: &&GameFile| edits.get(&g.path).is_some_and(|e| crate::edits::flag(e, crate::edits::HIDDEN));
    games.iter().filter(hidden).map(|g| g.path.clone()).collect()
}

pub fn names_from_edits(edits: &serde_json::Value, games: &[GameFile]) -> Vec<(String, String)> {
    let named = |g: &GameFile| {
        edits
            .get(&g.path)?
            .get(crate::edits::NAME)?
            .as_str()
            .filter(|n| !n.trim().is_empty())
            .map(|n| (g.path.clone(), n.to_owned()))
    };
    games.iter().filter_map(named).collect()
}

pub fn played_from_records(records: &serde_json::Value, games: &[GameFile]) -> Vec<(String, i64)> {
    let at = |g: &GameFile| records.get(&g.path)?.get("last_played")?.as_str().and_then(crate::words::parse_utc);
    games.iter().filter_map(|g| at(g).map(|t| (g.path.clone(), t))).collect()
}

pub fn plays_from_records(records: &serde_json::Value, games: &[GameFile]) -> Vec<(String, Plays)> {
    // games.db keeps play_seconds as a real (Platform/library/src/records.rs).
    let number = |r: &serde_json::Value, key: &str| r.get(key).and_then(serde_json::Value::as_f64).map_or(0, |n| n as i64);
    let of = |g: &GameFile| records.get(&g.path).map(|r| (g.path.clone(), Plays { count: number(r, "play_count"), seconds: number(r, "play_seconds") }));
    games.iter().filter_map(of).collect()
}

/// One refresh of a source, run off the GUI thread, every gamelist as it first lists.
pub fn refresh(source: &dyn LibrarySource) -> Refreshed {
    refresh_with(source, &Gamelists::default(), false)
}

/// One refresh, loading scraper metadata unconditionally so Eclipse Home and grid have full facts.
pub fn refresh_with(source: &dyn LibrarySource, gamelists: &Gamelists, _by_facts: bool) -> Refreshed {
    let systems = source.systems()?;
    let mut games = source.games()?;
    let settings = source.settings()?;
    let play_videos = settings.get("PlayVideos").and_then(serde_json::Value::as_bool).unwrap_or(true);
    let records = source.records_table()?;
    let edits = source.edits_table()?;
    // A hidden game leaves every view until Settings lists hidden games again (Mistress's `Listed`).
    if !settings.get(SHOW_HIDDEN).and_then(serde_json::Value::as_bool).unwrap_or(false) {
        let hidden_list = match &edits {
            Some(e) => hidden_from_edits(e, &games),
            None => source.hidden(&games)?,
        };
        let hidden: HashSet<String> = hidden_list.into_iter().collect();
        games.retain(|g| !hidden.contains(&g.path));
    }
    let favourites = match &records {
        Some(r) => favourites_from_records(r, &games),
        None => source.favourites(&games)?,
    };
    let recent = source.recent(&games)?;
    let engines = source.engines(&systems)?;
    let (mut native_cores, mut libretro_cores) = source.core_counts()?;
    if native_cores == 0 && libretro_cores == 0 {
        let mut seen_native = HashSet::new();
        let mut seen_libretro = HashSet::new();
        for (_, e) in &engines {
            if e.name.is_empty() {
                continue;
            }
            if e.libretro {
                seen_libretro.insert(e.name.as_str());
            } else {
                seen_native.insert(e.name.as_str());
            }
        }
        native_cores = seen_native.len();
        libretro_cores = seen_libretro.len();
    }
    let covers = source.media(&systems, &games, &[COVER])?;
    let played_games: Vec<GameFile> = games.iter().filter(|g| recent.contains(&g.path)).cloned().collect();
    let heroes = source.media(&systems, &played_games, &HERO)?;
    let boxes_3d = source.media(&systems, &games, &[BOX3D])?;
    let miximages = source.media(&systems, &games, &[MIXIMAGE])?;
    let marquees = source.media(&systems, &played_games, &[MARQUEE])?;
    let videos = if play_videos { source.media(&systems, &games, &[VIDEO])? } else { Vec::new() };
    let latest_states = source.state_summaries(&games)?;
    let states_counts: Vec<(String, usize)> = latest_states.iter().map(|(p, s)| (p.clone(), s.count)).collect();
    let played = match &records {
        Some(r) => played_from_records(r, &games),
        None => source.played(&games)?,
    };
    let plays = match &records {
        Some(r) => plays_from_records(r, &games),
        None => source.plays(&games)?,
    };
    let metadata = source.metadata(&games)?;
    // Read for the consoles that start empty alone, a call each, so Start Console's pane says what the runtime finds.
    let firmware = systems.iter().filter(|s| s.starts_empty && !s.engines.is_empty()).map(|s| (s.id.clone(), firmware_line(source.firmware(&s.id)))).collect();
    let names = match &edits {
        Some(e) => names_from_edits(e, &games),
        None => source.names(&games)?,
    };
    let esde_settings = crate::esde_shelves::settings_of(&settings);
    let collections_settings = crate::gamelists::Settings::from_json(settings.get("BigPictureCollections").unwrap_or(&serde_json::Value::Null));
    let mut collections = source.collections()?;
    for c in &mut collections {
        if !collections_settings.hidden_custom.contains(&c.id) && !c.members.is_empty() {
            c.pinned = true;
        }
    }
    let last = recent.first().and_then(|p| games.iter().find(|g| &g.path == p));
    let console = last.and_then(|g| systems.iter().find(|s| Some(&s.id) == g.system.as_ref()));
    let last_cheats = match (last, console) {
        (Some(g), Some(s)) => source.cheats(&s.console, &g.path)?,
        _ => 0,
    };
    let screens = source.screens()?;
    let mut console_art = source.console_art(&systems)?;
    let hero_by_path: HashMap<&str, &str> = heroes.iter().filter(|(_, p)| !p.is_empty()).map(|(k, p)| (k.as_str(), p.as_str())).collect();
    let mut probe_games = Vec::new();
    let mut probe_systems = Vec::new();
    for s in &systems {
        if console_art.iter().any(|(id, p)| id == &s.id && !p.is_empty()) {
            continue;
        }
        let mut sys_games = games.iter().filter(|g| g.system.as_deref() == Some(s.id.as_str())).peekable();
        if sys_games.peek().is_none() || sys_games.clone().any(|g| hero_by_path.contains_key(g.path.as_str())) {
            continue;
        }
        probe_systems.push(s.id.clone());
        probe_games.extend(sys_games.take(4).cloned());
    }
    if !probe_games.is_empty() {
        let shots = source.media(&systems, &probe_games, &["screenshot", "fanart", "titlescreen"])?;
        let shot_by_path: HashMap<&str, &str> = shots.iter().filter(|(_, p)| !p.is_empty()).map(|(k, p)| (k.as_str(), p.as_str())).collect();
        for sys_id in probe_systems {
            if let Some(path) = probe_games
                .iter()
                .filter(|g| g.system.as_deref() == Some(sys_id.as_str()))
                .find_map(|g| shot_by_path.get(g.path.as_str()).copied())
            {
                console_art.push((sys_id, path.to_owned()));
            }
        }
    }
    let catalog = Catalog {
        games,
        favourites,
        recent,
        covers,
        heroes,
        boxes_3d,
        miximages,
        marquees,
        videos,
        states_counts,
        latest_states,
        engines: engines.clone(),
        native_cores,
        libretro_cores,
        play_videos,
        played,
        settings,
        plays,
        metadata,
        firmware,
        names,
        collections,
        last_cheats,
        screens,
        console_art,
    };
    let shelves = source.shelves()?;
    let mut shelved: Vec<SystemRow> = systems.clone();
    shelved.sort_by_key(|s| shelves.iter().position(|id| id == &s.id).unwrap_or(usize::MAX));
    let consoles = console_rows(&shelved, &catalog, &engines);
    // The runtime's shelves are the consoles a core runs (EmuSen_Interface.md §24.1); a source with none names them by an engine.
    let cored = consoles.iter().filter(|r| if shelves.is_empty() { !r.engine_name.is_empty() } else { shelves.contains(&r.key) }).cloned().collect();
    let mut rows = with_consoles(place_rows(&catalog), consoles);
    let lists = lists_of(&mut rows, &systems, &catalog, words::now());
    let (esde, esde_state) = if esde_settings.themed {
        let on_shelves: Vec<SystemRow> = shelved.iter().filter(|s| shelves.is_empty() || shelves.contains(&s.id)).cloned().collect();
        let base = crate::esde_shelves::read(source, &on_shelves, &catalog, &catalog.settings)?;
        crate::esde_shelves::build(Arc::new(base), gamelists)
    } else {
        (Esde::default(), EsdeState::default())
    };
    Ok(Read { systems, catalog, rows, cored, lists, esde_settings, esde, esde_state })
}

/// A system's firmware as Start Console's pane says it, in Mistress's words (her `FirmwareLine`): found, or not found;
/// nothing where none is needed; and where the runtime cannot say, that it could not, never read as none needed.
pub fn firmware_line(read: Result<Vec<emusen_crystal_client::shapes::FirmwareFile>, String>) -> String {
    use crate::firmware::{have, Have};
    match read.as_deref().map(have) {
        Ok(Have::Found) => "✓ Firmware found.".to_owned(),
        Ok(Have::Missing) => "✗ Not found: add it in Settings → Firmware".to_owned(),
        Ok(Have::NotNeeded | Have::Nothing) => String::new(),
        Err(why) => format!("⚠ EmuSen's runtime could not say whether you have it: {why}"),
    }
}

/// A cover's shape where the systems table gives none: the kit's, 3 wide by 4 tall.
pub use emusen_kit_core::page::COVER_SHAPE;

/// A console's cover shape as a theme draws it, width over height: the systems table's `cover_aspect` (height over width)
/// turned, or `COVER_SHAPE` where it gives none. The one place the turn is made (EmuSen_Qt.md §3.4.2).
pub fn cover_shape(system: Option<&SystemRow>) -> f64 {
    system.map(|s| s.cover_aspect).filter(|a| *a > 0.0).map_or(COVER_SHAPE, |a| 1.0 / a)
}

/// The view's state: the rows with the selection kept across refreshes, and the last refresh's problem.
#[derive(Clone, Debug, Default)]
pub struct LibraryView {
    pub rows: KeyedRows<LibraryRow>,
    /// Every console a core runs, those with no games among them (`cored`).
    pub cored: Vec<LibraryRow>,
    pub systems: Vec<SystemRow>,
    pub catalog: Catalog,
    pub lists: HashMap<String, String>,
    pub esde_settings: EsdeSettings,
    pub esde: Esde,
    pub esde_state: EsdeState,
    /// The player's choices of each gamelist, kept across refreshes.
    pub gamelists: Gamelists,
    pub problem: String,
}

impl LibraryView {
    /// A game's console's name, as its facts begin (`GameRow::console`); empty for a game the library does not hold.
    pub fn console_of(&self, path: &str) -> String {
        let system = self.catalog.games.iter().find(|g| g.path == path).and_then(|g| g.system.as_deref());
        let of = system.and_then(|id| self.systems.iter().find(|s| s.id == id));
        of.map(console_name).unwrap_or_default()
    }

    /// A game's row as every game's list holds it, by its file; none for a game the library does not hold.
    pub fn game(&self, path: &str) -> Option<GameRow> {
        games_of_at(ALL, &self.systems, &self.catalog, words::now()).into_iter().find(|g| g.path == path)
    }

    /// The consoles that start with nothing in them, each once by its first system, in Mistress's order: by maker, then
    /// year; each with the engine its row shows, else the first that runs it (Mistress's `StartConsoleEntries`).
    pub fn startable(&self) -> Vec<crate::home_card::Startable> {
        let mut seen: Vec<&SystemRow> = Vec::new();
        for s in self.systems.iter().filter(|s| s.starts_empty && !s.engines.is_empty()) {
            let console = if s.console.is_empty() { &s.id } else { &s.console };
            if !seen.iter().any(|t| (if t.console.is_empty() { &t.id } else { &t.console }).eq_ignore_ascii_case(console)) {
                seen.push(s);
            }
        }
        seen.sort_by(|a, b| (a.manufacturer.to_lowercase(), a.release_year).cmp(&(b.manufacturer.to_lowercase(), b.release_year)));
        let row = |id: &str| self.rows.rows().iter().find(|r| r.key == id);
        seen.into_iter()
            .map(|s| {
                let matched = row(&s.id);
                let engine = matched.map(|r| r.engine_name.clone()).filter(|e| !e.is_empty()).unwrap_or_else(|| s.engines[0].clone());
                let libretro = matched.is_some_and(|r| r.libretro);
                crate::home_card::Startable {
                    console: if s.console.is_empty() { s.id.clone() } else { s.console.clone() },
                    name: console_name(s),
                    engine,
                    firmware: self.catalog.firmware.iter().find(|(id, _)| *id == s.id).map(|(_, line)| line.clone()).unwrap_or_default(),
                    system: s.id.clone(),
                    libretro,
                }
            })
            .collect()
    }

    /// The console an ES-DE shelf shows, where it starts empty: Start Console's row first in its Select menu (Mistress's
    /// `AddStartConsoleOption`).
    pub fn startable_on_shelf(&self, shelf: &str) -> Option<crate::home_card::Startable> {
        let console = self.systems.iter().find(|s| s.esde_system == shelf).map(|s| if s.console.is_empty() { &s.id } else { &s.console })?;
        self.startable().into_iter().find(|s| s.console.eq_ignore_ascii_case(console))
    }

    /// "11 consoles · 1,566 games": the consoles shown and every game.
    pub fn summary(&self) -> String {
        let consoles = self.rows.rows().iter().filter(|r| r.kind == Some(Kind::Console)).count();
        words::summary(consoles, self.catalog.games.len())
    }

    /// A row's games as GameModel reads them, from the last refresh; none for a key that is no row.
    pub fn games_text(&self, key: &str) -> &str {
        self.lists.get(key).map_or("[]", String::as_str)
    }

    /// A view with the places alone, before anything is read.
    pub fn empty() -> LibraryView {
        let mut view = LibraryView::default();
        view.rows.replace(rows(&[], &Catalog::default(), &[]));
        view
    }

    /// A refresh's answer applied: new rows with the selection kept, or the rows kept and the problem said (§7.9).
    pub fn apply(&mut self, refreshed: Refreshed) {
        drop(self.swap_in(refreshed));
    }

    /// `apply`, handing back what the read replaced, so the GUI thread can drop it elsewhere (EmuSen_Qt.md §4.15).
    pub fn swap_in(&mut self, refreshed: Refreshed) -> Option<Read> {
        use std::mem::replace;
        match refreshed {
            Ok(read) => {
                self.problem.clear();
                Some(Read {
                    rows: self.rows.replace(read.rows),
                    cored: replace(&mut self.cored, read.cored),
                    systems: replace(&mut self.systems, read.systems),
                    catalog: replace(&mut self.catalog, read.catalog),
                    lists: replace(&mut self.lists, read.lists),
                    esde_settings: replace(&mut self.esde_settings, read.esde_settings),
                    esde: replace(&mut self.esde, read.esde),
                    esde_state: replace(&mut self.esde_state, read.esde_state),
                })
            }
            Err(words) => {
                self.problem = format!("The library could not be read: {words}");
                None
            }
        }
    }
}
