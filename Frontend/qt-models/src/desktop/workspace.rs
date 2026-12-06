use super::playing_settings::build_playing_json;
use super::types_chrome::{
    CachedInspector, DesktopConsole, DesktopFilter, DesktopGame, DesktopPlace, DesktopProjection, DesktopSort, DesktopState, DesktopStateEntry, DesktopWorkspaceData, SessionSnapshot, SORT_KEYS,
    SORT_LABELS,
};
use crate::game_model::cover_url;
use crate::library::{games_of_at, seconds_played, GameRow, Kind, LibraryView, ALL};
use crate::pause::Facts as PauseFacts;
use crate::search_eclipse::cover_swatch;
use crate::settings_shown::planet_of;
use crate::words;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}

fn path_extension(path: &str) -> String {
    Path::new(path).extension().and_then(|e| e.to_str()).map(|e| format!(".{}", e.to_ascii_lowercase())).unwrap_or_default()
}

fn path_file_name(path: &str) -> String {
    Path::new(path).file_name().and_then(|e| e.to_str()).unwrap_or(path).to_owned()
}

pub(super) fn path_folder(path: &str) -> String {
    Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

fn path_folder_leaf(path: &str) -> String {
    Path::new(path).parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or_default().to_owned()
}

fn meta_str(meta: &[(String, BTreeMap<String, String>)], path: &str, key: &str) -> String {
    meta.iter().find(|(p, _)| p == path).and_then(|(_, m)| m.get(key)).cloned().unwrap_or_default()
}

fn game_seed(path: &str) -> usize {
    path.bytes().fold(2166136261usize, |h, b| h.wrapping_mul(16777619) ^ usize::from(b))
}

pub(super) fn system_core_info(view: &LibraryView, system: &str) -> (String, i32, bool) {
    if let Some(row) = view.rows.rows().iter().find(|r| r.kind == Some(Kind::Console) && r.key == system) {
        let planet = planet_of(&row.engine_name, row.libretro, !row.engine.is_empty());
        return (row.engine_name.clone(), planet, row.libretro);
    }
    if let Some(sys) = view.systems.iter().find(|s| s.id == system) {
        let engine = sys.engines.first().cloned().unwrap_or_default();
        let planet = planet_of(&engine, false, !engine.is_empty());
        return (engine, planet, false);
    }
    (String::new(), -2, false)
}

fn row_matches_filter(g: &GameRow, filter_key: &str, session: &SessionSnapshot, states_count: usize) -> bool {
    match filter_key {
        "favourites" => g.favourite,
        "resume" => (session.running && session.game == g.path) || states_count > 0,
        "unplayed" => g.played_at == 0,
        _ => true,
    }
}

fn row_matches_search(g: &GameRow, core: &str, genre: &str, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let q = query.trim().to_lowercase();
    q.is_empty()
        || g.title.to_lowercase().contains(&q)
        || g.console.to_lowercase().contains(&q)
        || core.to_lowercase().contains(&q)
        || genre.to_lowercase().contains(&q)
        || g.year.to_lowercase().contains(&q)
}

/// Computes structured Desktop Workspace projections from the real library, session, saved states, and cached inspector state.
#[allow(clippy::too_many_arguments)]
pub fn project_workspace(
    view: &LibraryView,
    extra_meta: &[(String, BTreeMap<String, String>)],
    state: &DesktopState,
    session: &SessionSnapshot,
    state_counts: &BTreeMap<String, usize>,
    cached: Option<&CachedInspector>,
    theme_name: &str,
    controllers: i32,
) -> DesktopWorkspaceData {
    let now = words::now();
    let meta = if !view.catalog.metadata.is_empty() { view.catalog.metadata.as_slice() } else { extra_meta };
    let has_running = session.running && !session.game.is_empty();
    let theme_label = if theme_name.trim().is_empty() { words::NAME.to_owned() } else { theme_name.trim().to_owned() };
    let mode_badge = theme_label.to_ascii_uppercase();
    let status_summary = words::desktop_status_summary(&theme_label);

    let all_games = games_of_at(ALL, &view.systems, &view.catalog, now);
    let recent_count = view.catalog.recent.len();
    let fav_count = all_games.iter().filter(|g| g.favourite).count();
    let fav_systems: HashSet<&str> = all_games.iter().filter(|g| g.favourite).map(|g| g.system.as_str()).collect();

    let console_q = state.console_filter.trim().to_lowercase();
    let source_consoles: Vec<_> = if state.console_scope == 0 {
        let mut all = view.cored.clone();
        for r in view.rows.rows().iter().filter(|r| r.kind == Some(Kind::Console)) {
            if !all.iter().any(|c| c.key == r.key) {
                all.push(r.clone());
            }
        }
        all
    } else if state.console_scope == 2 {
        view.rows.rows().iter().filter(|r| r.kind == Some(Kind::Console) && fav_systems.contains(r.key.as_str())).cloned().collect()
    } else {
        view.rows.rows().iter().filter(|r| r.kind == Some(Kind::Console)).cloned().collect()
    };
    let consoles: Vec<DesktopConsole> = source_consoles
        .iter()
        .filter(|r| console_q.is_empty() || r.name.to_lowercase().contains(&console_q) || r.full_name.to_lowercase().contains(&console_q))
        .map(|r| {
            let planet = planet_of(&r.engine_name, r.libretro, !r.engine.is_empty());
            let engine_kind = if r.engine_name.is_empty() {
                String::new()
            } else if r.libretro {
                words::DESKTOP_LIBRETRO_SUFFIX.to_owned()
            } else {
                words::DESKTOP_NATIVE_SUFFIX.to_owned()
            };
            DesktopConsole {
                key: r.key.clone(),
                name: r.name.clone(),
                full_name: r.full_name.clone(),
                maker: r.maker.clone(),
                year: r.year,
                games: r.count as i32,
                played: r.played as i32,
                engine: r.engine_name.clone(),
                engine_kind,
                planet,
                libretro: r.libretro,
                has_games: r.count > 0,
                screen: r.screen.clone(),
                hue: r.hue,
            }
        })
        .collect();

    let mut places = Vec::new();
    if has_running {
        places.push(DesktopPlace { key: "continue".to_owned(), label: words::CONTINUE_ENTRY.to_owned(), count: 1 });
    }
    places.push(DesktopPlace { key: ALL.to_owned(), label: words::DESKTOP_ALL_GAMES_LABEL.to_owned(), count: all_games.len() as i32 });
    places.push(DesktopPlace { key: crate::library::FAVOURITES.to_owned(), label: words::FAVOURITES_FILTER.to_owned(), count: fav_count as i32 });
    places.push(DesktopPlace { key: crate::library::RECENT.to_owned(), label: words::DESKTOP_RECENT_LABEL.to_owned(), count: recent_count as i32 });

    let active_row = view.rows.rows().iter().find(|r| r.key == state.console_key);
    let active_heading = match state.console_key.as_str() {
        "continue" => words::CONTINUE_ENTRY.to_owned(),
        ALL => words::DESKTOP_ALL_GAMES_LABEL.to_owned(),
        crate::library::FAVOURITES => words::FAVOURITES_FILTER.to_owned(),
        crate::library::RECENT => words::DESKTOP_RECENT_LABEL.to_owned(),
        _ => active_row.map(|r| r.name.clone()).unwrap_or_else(|| words::DESKTOP_ALL_GAMES_LABEL.to_owned()),
    };
    let (active_core, active_planet, _) = if active_row.is_some_and(|r| r.kind == Some(Kind::Console)) {
        system_core_info(view, &state.console_key)
    } else {
        (String::new(), -2, false)
    };
    let active_screen = active_row.map(|r| r.screen.clone()).unwrap_or_default();
    let total_consoles = view.systems.len();
    let active_consoles = view.rows.rows().iter().filter(|r| r.kind == Some(Kind::Console)).count();
    let counts_line = format!("{active_consoles} / {total_consoles}");
    let controllers_line = words::desktop_controllers_line(controllers);

    let base_list: Vec<GameRow> = match state.console_key.as_str() {
        "continue" => {
            if has_running {
                all_games.iter().filter(|g| g.path == session.game).cloned().collect()
            } else {
                Vec::new()
            }
        }
        ALL => all_games.clone(),
        crate::library::FAVOURITES => games_of_at(crate::library::FAVOURITES, &view.systems, &view.catalog, now),
        crate::library::RECENT => games_of_at(crate::library::RECENT, &view.systems, &view.catalog, now),
        system => games_of_at(system, &view.systems, &view.catalog, now),
    };

    let state_count_of = |path: &str| -> usize {
        state_counts
            .get(path)
            .copied()
            .or_else(|| cached.filter(|c| c.path == path).map(|c| c.facts.states))
            .unwrap_or(0)
    };
    let f_all = base_list.len();
    let f_fav = base_list.iter().filter(|g| g.favourite).count();
    let f_res = base_list.iter().filter(|g| (has_running && session.game == g.path) || state_count_of(&g.path) > 0).count();
    let f_unp = base_list.iter().filter(|g| g.played_at == 0).count();

    struct Enriched {
        row: GameRow,
        core: String,
        planet: i32,
        libretro: bool,
        genre: String,
        year: String,
        played_seconds: i64,
        played_words: String,
        last_played_words: String,
        states_count: usize,
        resume_ready: bool,
        format: String,
    }

    let mut filtered: Vec<Enriched> = base_list
        .into_iter()
        .filter_map(|g| {
            let states_count = state_count_of(&g.path);
            if !row_matches_filter(&g, &state.filter_key, session, states_count) {
                return None;
            }
            let (core, planet, libretro) = system_core_info(view, &g.system);
            let mut genre = meta_str(meta, &g.path, "genre");
            if genre.is_empty() {
                if let Some(c) = cached.filter(|c| c.path == g.path) {
                    genre = c.facts.genre.clone();
                }
            }
            let mut year = g.year.clone();
            if year.is_empty() {
                if let Some(d) = crate::esde_shelves::release_date(meta.iter().find(|(p, _)| p == &g.path).map(|(_, m)| m).unwrap_or(&BTreeMap::new())) {
                    year = crate::esde_shelves::year_of(&d).unwrap_or_default();
                }
            }
            if year.is_empty() {
                if let Some(c) = cached.filter(|c| c.path == g.path) {
                    year = c.facts.year.clone();
                }
            }
            if !row_matches_search(&g, &core, &genre, &state.search_query) {
                return None;
            }
            let played_seconds = seconds_played(&view.catalog, &g.path);
            let played_words = words::time_played(played_seconds).unwrap_or_default();
            let last_played_words = if g.played_at > 0 { words::ago(g.played_at, now) } else { String::new() };
            let resume_ready = (has_running && session.game == g.path) || states_count > 0;
            let format = path_extension(&g.path);
            Some(Enriched {
                row: g,
                core,
                planet,
                libretro,
                genre,
                year,
                played_seconds,
                played_words,
                last_played_words,
                states_count,
                resume_ready,
                format,
            })
        })
        .collect();

    filtered.sort_by(|a, b| {
        let ord = match state.sort_index {
            1 => a.row.console.to_lowercase().cmp(&b.row.console.to_lowercase()),
            2 => a.core.to_lowercase().cmp(&b.core.to_lowercase()),
            3 => a.year.cmp(&b.year),
            4 => a.genre.to_lowercase().cmp(&b.genre.to_lowercase()),
            5 => a.played_seconds.cmp(&b.played_seconds).then(a.row.played_at.cmp(&b.row.played_at)),
            6 => a.states_count.cmp(&b.states_count),
            _ => a.row.title.to_lowercase().cmp(&b.row.title.to_lowercase()),
        }
        .then_with(|| a.row.title.to_lowercase().cmp(&b.row.title.to_lowercase()));
        if state.sort_ascending { ord } else { ord.reverse() }
    });

    let mut letters = Vec::<String>::new();
    for item in &filtered {
        let l = crate::listing::letter(&item.row.title);
        if !letters.contains(&l) {
            letters.push(l);
        }
    }

    let visible_paths: Vec<String> = filtered.iter().map(|e| e.row.path.clone()).collect();
    let marked_set: HashSet<&str> = state.marked_keys.iter().map(String::as_str).collect();
    let all_marked = !visible_paths.is_empty() && visible_paths.iter().all(|p| marked_set.contains(p.as_str()));

    let games: Vec<DesktopGame> = filtered
        .iter()
        .map(|e| {
            let cover = cover_url(&e.row.cover);
            let hero = cover_url(if e.row.hero.is_empty() { &e.row.cover } else { &e.row.hero });
            let swatch = cover_swatch(&cover, game_seed(&e.row.path));
            let badge = if has_running && session.game == e.row.path {
                words::DESKTOP_RESUME_BADGE.to_owned()
            } else if e.states_count > 0 {
                words::counted(e.states_count, "STATE", "STATES")
            } else {
                String::new()
            };
            let status_label = if e.resume_ready {
                words::DESKTOP_RESUME_LABEL.to_owned()
            } else if e.row.favourite {
                words::DESKTOP_FAVOURITE_LABEL.to_owned()
            } else {
                words::DESKTOP_STATUS_READY.to_owned()
            };
            let states_label = if e.states_count > 0 { words::counted(e.states_count, "state", "states") } else { words::DESKTOP_DASH.to_owned() };
            let subtitle = words::line(&[&e.year, &e.genre]);
            let subtitle = if subtitle.is_empty() { e.row.console.clone() } else { subtitle };
            DesktopGame {
                key: e.row.path.clone(),
                title: e.row.title.clone(),
                system: e.row.system.clone(),
                console: e.row.console.clone(),
                core: e.core.clone(),
                planet: e.planet,
                libretro: e.libretro,
                year: e.year.clone(),
                genre: e.genre.clone(),
                subtitle,
                played_words: if e.played_words.is_empty() { words::DESKTOP_DASH.to_owned() } else { e.played_words.clone() },
                played_seconds: e.played_seconds,
                last_played_words: e.last_played_words.clone(),
                favourite: e.row.favourite,
                marked: marked_set.contains(e.row.path.as_str()),
                resume_ready: e.resume_ready,
                badge,
                cover,
                hero,
                swatch,
                format: e.format.clone(),
                states_count: e.states_count as i32,
                states_label,
                status_label,
            }
        })
        .collect();

    let effective_selected = if !state.selected_key.is_empty() && visible_paths.contains(&state.selected_key) {
        state.selected_key.clone()
    } else {
        visible_paths.first().cloned().unwrap_or_default()
    };

    let selected_item = filtered.iter().find(|e| e.row.path == effective_selected);
    let mut data = DesktopWorkspaceData {
        theme_name: theme_label,
        status_text: String::new(),
        status_summary,
        mode_badge,
        big_picture_hint: words::DESKTOP_BIG_PICTURE_HINT.to_owned(),
        status_hints: words::DESKTOP_STATUS_HINTS.to_owned(),
        counts_line,
        controllers_line,
        marked_count: state.marked_keys.len() as i32,
        all_marked,
        count: filtered.len() as i32,
        total_count: f_all as i32,
        summary_line: words::desktop_summary_line(filtered.len(), f_all, state.filter_key != ALL || !state.search_query.trim().is_empty()),
        empty_words: if state.filter_key != ALL || !state.search_query.trim().is_empty() {
            words::NO_GAMES_FOUND.to_owned()
        } else if state.console_key == crate::library::FAVOURITES {
            words::NO_FAVOURITES.to_owned()
        } else if state.console_key == crate::library::RECENT {
            words::NO_RECENT.to_owned()
        } else {
            words::NO_GAMES.to_owned()
        },
        active_heading: active_heading.clone(),
        active_core,
        active_planet,
        active_screen,
        has_selection: selected_item.is_some(),
        effective_selected,
        places,
        consoles,
        filters: vec![
            DesktopFilter { key: "all".to_owned(), label: words::ALL.to_owned(), count: f_all as i32 },
            DesktopFilter { key: "favourites".to_owned(), label: words::FAVOURITES_FILTER.to_owned(), count: f_fav as i32 },
            DesktopFilter { key: "resume".to_owned(), label: words::DESKTOP_FILTER_RESUME_READY.to_owned(), count: f_res as i32 },
            DesktopFilter { key: "unplayed".to_owned(), label: words::DESKTOP_FILTER_UNPLAYED.to_owned(), count: f_unp as i32 },
        ],
        sorts: SORT_LABELS
            .iter()
            .zip(SORT_KEYS)
            .enumerate()
            .map(|(index, (label, key))| DesktopSort { index: index as i32, label: (*label).to_owned(), key: key.to_owned() })
            .collect(),
        letters,
        games,
        inspector_states: Vec::new(),
        visible_paths,
        ..DesktopWorkspaceData::default()
    };

    if let Some(item) = selected_item {
        let c_facts = cached.filter(|c| c.path == item.row.path);
        let cover = cover_url(&item.row.cover);
        let hero = cover_url(if item.row.hero.is_empty() { &item.row.cover } else { &item.row.hero });
        let swatch = cover_swatch(&hero, game_seed(&item.row.path));
        let players = c_facts.map(|c| c.facts.players.clone()).filter(|p| !p.is_empty()).unwrap_or_else(|| words::players(&meta_str(meta, &item.row.path, "players")));
        let description = c_facts.map(|c| c.facts.description.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| meta_str(meta, &item.row.path, "description"));
        let size_words = c_facts.and_then(|c| c.size_bytes).map(format_bytes).unwrap_or_else(|| words::DESKTOP_DASH.to_owned());
        let played_line = match (item.played_words.as_str(), item.last_played_words.as_str()) {
            ("", "") => words::DESKTOP_NEVER_PLAYED.to_owned(),
            ("", last) => last.to_owned(),
            (p, "") => p.to_owned(),
            (p, last) => format!("{p} · {last}"),
        };
        let subtitle = words::line(&[&item.row.console, &item.year, &item.genre]);
        let core_kind = if item.core.is_empty() {
            words::DESKTOP_DASH.to_owned()
        } else if item.libretro {
            format!("{} ({})", item.core, words::DESKTOP_LIBRETRO_SUFFIX)
        } else {
            format!("{} ({})", item.core, words::DESKTOP_NATIVE_SUFFIX)
        };
        let package_name = view.catalog.games.iter().find(|g| g.path == item.row.path).and_then(|g| g.package.as_deref()).unwrap_or_default();
        let cheats_count = c_facts.map_or(0, |c| c.cheats_count);
        let inspector_states: Vec<DesktopStateEntry> = c_facts
            .map(|c| c.states.as_slice())
            .unwrap_or(&[])
            .iter()
            .map(|s| {
                let label = match s.slot {
                    crate::game_page::Slot::Auto => words::DESKTOP_RESUME_AUTO_LABEL.to_owned(),
                    crate::game_page::Slot::Number(n) => format!("{} {n}", words::DESKTOP_SLOT_PREFIX),
                };
                DesktopStateEntry {
                    path: s.path.clone(),
                    label,
                    when_words: words::ago(s.when, now),
                    picture: cover_url(&s.picture),
                    is_auto: matches!(s.slot, crate::game_page::Slot::Auto),
                }
            })
            .collect();

        data.inspector_title = item.row.title.clone();
        data.inspector_subtitle = subtitle;
        data.inspector_console = item.row.console.clone();
        data.inspector_system = item.row.system.clone();
        data.inspector_core = item.core.clone();
        data.inspector_core_line = core_kind;
        data.inspector_planet = item.planet;
        data.inspector_libretro = item.libretro;
        data.inspector_played_words = played_line;
        data.inspector_players = if players.is_empty() { words::DESKTOP_DASH.to_owned() } else { players };
        data.inspector_genre = if item.genre.is_empty() { words::DESKTOP_DASH.to_owned() } else { item.genre.clone() };
        data.inspector_description = description;
        data.inspector_file_name = path_file_name(&item.row.path);
        data.inspector_folder_path = path_folder_leaf(&item.row.path);
        data.inspector_size_words = size_words;
        data.inspector_favourite = item.row.favourite;
        data.inspector_running = has_running && session.game == item.row.path;
        data.inspector_cover = cover;
        data.inspector_hero = hero;
        data.inspector_swatch = swatch;
        data.inspector_states_count = item.states_count as i32;
        data.inspector_states_heading = if item.states_count > 0 {
            format!("{} · {}", words::DESKTOP_SAVE_STATES_LABEL, item.states_count)
        } else {
            words::DESKTOP_SAVE_STATES_LABEL.to_owned()
        };
        data.inspector_states = inspector_states;
        data.inspector_package_words = if package_name.is_empty() { words::DESKTOP_READ_IN_PLACE.to_owned() } else { package_name.to_owned() };
        data.inspector_cheats_words = if cheats_count > 0 { words::counted(cheats_count, "code", "codes") } else { words::DESKTOP_NONE_LABEL.to_owned() };
    }

    data.status_text = if !state.marked_keys.is_empty() && state.view == 1 {
        format!("{} of {} selected ({} total in library)", words::grouped(state.marked_keys.len()), words::grouped(filtered.len()), words::grouped(all_games.len()))
    } else if let Some(item) = selected_item {
        format!("{active_heading} · {} · Selected: {}", words::games(filtered.len()), item.row.title)
    } else {
        format!("{active_heading} · {}", words::games(filtered.len()))
    };

    data
}

/// Computes all Desktop Mode JSON projections from the real library, session, saved states, and cached inspector state.
#[allow(clippy::too_many_arguments)]
pub fn project_desktop(
    view: &LibraryView,
    extra_meta: &[(String, BTreeMap<String, String>)],
    state: &DesktopState,
    session: &SessionSnapshot,
    state_counts: &BTreeMap<String, usize>,
    cached: Option<&CachedInspector>,
    theme_name: &str,
    controllers: i32,
) -> DesktopProjection {
    let ws = project_workspace(view, extra_meta, state, session, state_counts, cached, theme_name, controllers);
    let places_json: Vec<Value> = ws.places.iter().map(|p| json!({ "key": p.key, "label": p.label, "count": p.count })).collect();
    let consoles_list: Vec<Value> = ws
        .consoles
        .iter()
        .map(|c| {
            json!({
                "key": c.key,
                "name": c.name,
                "fullName": c.full_name,
                "count": c.games,
                "played": c.played,
                "planet": c.planet,
                "engine": c.engine,
                "libretro": c.libretro,
                "screen": c.screen,
                "hue": c.hue,
            })
        })
        .collect();
    let consoles_json = json!({
        "places": places_json,
        "consoles": consoles_list,
        "activeHeading": ws.active_heading,
        "activeCore": ws.active_core,
        "activePlanet": ws.active_planet,
        "activeScreen": ws.active_screen,
        "countsLine": ws.counts_line,
        "controllersLine": ws.controllers_line,
    })
    .to_string();

    let rows_json: Vec<Value> = ws
        .games
        .iter()
        .map(|g| {
            json!({
                "path": g.key,
                "title": g.title,
                "system": g.system,
                "console": g.console,
                "core": g.core,
                "planet": g.planet,
                "libretro": g.libretro,
                "year": g.year,
                "genre": g.genre,
                "subtitle": g.subtitle,
                "playedWords": g.played_words,
                "playedSeconds": g.played_seconds,
                "lastPlayedWords": g.last_played_words,
                "favourite": g.favourite,
                "marked": g.marked,
                "resumeReady": g.resume_ready,
                "badge": g.badge,
                "coverUrl": g.cover,
                "heroUrl": g.hero,
                "swatch": g.swatch,
                "format": g.format,
                "statesCount": g.states_count,
                "statesLabel": g.states_label,
                "statusLabel": g.status_label,
            })
        })
        .collect();

    let inspector_json = if ws.has_selection {
        let states_json: Vec<Value> = ws
            .inspector_states
            .iter()
            .map(|s| {
                json!({
                    "path": s.path,
                    "label": s.label,
                    "whenWords": s.when_words,
                    "pictureUrl": s.picture,
                    "isAuto": s.is_auto,
                })
            })
            .collect();
        json!({
            "hasGame": true,
            "path": ws.effective_selected,
            "title": ws.inspector_title,
            "subtitle": ws.inspector_subtitle,
            "console": ws.inspector_console,
            "system": ws.inspector_system,
            "core": ws.inspector_core,
            "coreLine": ws.inspector_core_line,
            "planet": ws.inspector_planet,
            "libretro": ws.inspector_libretro,
            "playedWords": ws.inspector_played_words,
            "players": ws.inspector_players,
            "genre": ws.inspector_genre,
            "description": ws.inspector_description,
            "fileName": ws.inspector_file_name,
            "folderPath": ws.inspector_folder_path,
            "sizeWords": ws.inspector_size_words,
            "favourite": ws.inspector_favourite,
            "running": ws.inspector_running,
            "coverUrl": ws.inspector_cover,
            "heroUrl": ws.inspector_hero,
            "swatch": ws.inspector_swatch,
            "statesCount": ws.inspector_states_count,
            "statesHeading": ws.inspector_states_heading,
            "states": states_json,
            "packageWords": ws.inspector_package_words,
            "cheatsWords": ws.inspector_cheats_words,
        })
    } else {
        json!({ "hasGame": false })
    }
    .to_string();

    let f_all = ws.filters.first().map_or(0, |f| f.count);
    let f_fav = ws.filters.get(1).map_or(0, |f| f.count);
    let f_res = ws.filters.get(2).map_or(0, |f| f.count);
    let f_unp = ws.filters.get(3).map_or(0, |f| f.count);
    let games_json = json!({
        "count": ws.count,
        "totalCount": ws.total_count,
        "summaryLine": ws.summary_line,
        "filterCounts": { "all": f_all, "favourites": f_fav, "resume": f_res, "unplayed": f_unp },
        "rows": rows_json,
        "letters": ws.letters,
        "allMarked": ws.all_marked,
    })
    .to_string();

    let pause_facts = if session.card_facts.is_empty() { None } else { Some(PauseFacts::from_json(&session.card_facts)) };
    let playing_json = build_playing_json(view, session, pause_facts.as_ref());

    DesktopProjection {
        consoles_json,
        games_json,
        inspector_json,
        playing_json,
        status_text: ws.status_text,
        mode_badge: ws.mode_badge,
        status_summary: ws.status_summary,
        effective_selected: ws.effective_selected,
        visible_paths: ws.visible_paths,
        all_marked: ws.all_marked,
    }
}
