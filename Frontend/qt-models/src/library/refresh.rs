use super::{
    console_name, disc_count_of, engine_mark, firmware_line, is_patched_package, title_of, world_line_of,
    Catalog, Engine, GameRow, Kind, LatestState, LibraryRow, LibrarySource, ALL, BOX3D, COVER, FAN,
    FAVOURITES, HERO, MARQUEE, MIXIMAGE, PLACES, PLACE_HEADINGS, RECENT, SHOW_HIDDEN, VIDEO,
};
use crate::esde_shelves::{Esde, EsdeSettings, EsdeState, Plays};
use crate::gamelists::{Collection, Gamelists};
use crate::keyed::KeyedRows;
use crate::words;
use emusen_crystal_client::shapes::SystemRow;
use emusen_platform_client::library::GameFile;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The games a row of the navigation leads to: all by title, favourites by title, recent newest first, or a console's by title.
pub fn games_of(key: &str, systems: &[SystemRow], catalog: &Catalog) -> Vec<GameRow> {
    games_of_at(key, systems, catalog, words::now())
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

/// Each row's games as GameModel reads them, by row key, with row fans populated once per refresh off the GUI thread (EmuSen_Qt.md §7.1).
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

/// A source's fast first read for an ES-DE theme without metadata, plays, or media so the view renders before the full refresh (EmuSen_Qt.md §4.15).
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

    /// Consoles that start empty, each once by its first system ordered by maker then year (Mistress's `StartConsoleEntries`).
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

    /// The empty-boot console an ES-DE shelf shows first in its Select menu (Mistress's `AddStartConsoleOption`).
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
