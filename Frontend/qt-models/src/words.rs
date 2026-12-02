//! The words the screens show that no row carries, written once (EmuSen_Qt.md §1.2: QML holds no words), with the
//! counted phrases the rows' words are made of.

/// The wordmark: Moonrise's title and Home's (EmuSen_Interface.md §22, §24.3).
pub const TITLE: &str = "EMUSEN";

/// The program's name in its own case, the wordmark Eclipse's boards draw (Main.dc.html:30); TITLE stays the other screens'.
pub const NAME: &str = "EmuSen";

/// "1 game", "1,566 games": a count with its noun, grouped by thousands as the mockups write them.
pub fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", grouped(n), if n == 1 { one } else { many })
}

/// A number grouped by thousands with commas.
pub fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Moonrise's caption: the count of planets in capitals.
pub fn splash_caption(planets: usize) -> String {
    counted(planets, "CONSOLE", "CONSOLES")
}

/// The counts under Eclipse's splash wordmark: "1,284 GAMES · 8 CORES" (EclipseSplashPlay.dc.html:71).
pub fn splash_counts(games: usize, cores: usize) -> String {
    format!("{} · {}", counted(games, "GAME", "GAMES"), counted(cores, "CORE", "CORES"))
}

/// Choose a console's title and line, as the courts canvas words them (EmuSen_Interface.md §24.1).
pub const GAMES: &str = "GAMES";
pub const CHOOSE_A_CONSOLE: &str = "Choose a console";
/// The grid's path before the console's name (§24.2).
pub const GAMES_PATH: &str = "GAMES ▸";
/// Home's headings (§24.3).
pub const CONTINUE_PLAYING: &str = "CONTINUE PLAYING";
pub const RECENT: &str = "RECENT";
/// Home's seven places, in order, as the accepted render words them (EmuSen_Qt.md §7.1).
pub const HOME_PLACES: [&str; 7] = ["Games", "Scraper", "Packages", "Library", "Cores", "Settings", "Power"];
/// Settings screen header title in both Big Picture and Reference UI.
pub const SETTINGS_TITLE: &str = "Settings & Tools";
/// The tools' keys among Home's places, in order, as a tool's summary names them.
pub const HOME_TOOLS: [&str; 4] = ["scraper", "packages", "library", "cores"];
/// What each tool does, said under its place until it has said its state.
pub const HOME_TOOL_ABOUT: [&str; 4] = ["Art and facts", "Game packages", "Checks dumps", "The engines"];
/// The Power place's line on the big screen.
pub const POWER_LINE: &str = "Exit";
/// What stands between the grid's two neighbours (§24.2).
pub const BETWEEN: &str = "·";
/// The search field's name, as a screen reader says it.
pub const SEARCH: &str = "Search";
/// The labels of a console's facts, a row each, in their order: its games, those played, its core and its screen.
pub const FACT_LABELS: [&str; 4] = ["Games", "Played", "Core", "Screen"];
/// The labels of a game's facts on Eclipse's games view, a row each (EclipseLibrary:46-48).
pub const GAME_FACT_LABELS: [&str; 3] = ["Last played", "Time played", "States"];
/// Choose a console's chips (EclipseConsoles:43-45), in `console_list::Show`'s order.
pub const CONSOLE_SHOWS: [&str; 3] = ["All", "With games", "Favourites"];
/// Choose a console's orders as Y's entry says them (EclipseConsoles:49), in `console_list::Order`'s order.
pub const CONSOLE_SORTS: [&str; 4] = ["Sorted by maker", "Sorted by year", "Sorted by name", "Sorted by games"];

/// The program's name and version, as the Home card's Power page says it under its rows (Mistress's `BigMenuFooter`).
pub fn version_line() -> String {
    format!("EmuSen {}", env!("EMUSEN_VERSION"))
}
/// The engine line's tags (§24.6).
pub const EMUSEN_TAG: &str = "EMUSEN";
pub const LIBRETRO_TAG: &str = "LIBRETRO";
/// The Favourites place's line.
pub const FAVOURITES_LINE: &str = "Hearts on every console";

/// The empty states, as the themes' canvases word them: no game at all, nothing played, no console with games, and how
/// the player adds a folder.
pub const NO_GAMES: &str = "No games yet";
pub const NO_RECENT: &str = "Nothing played yet";
pub const NO_CONSOLES: &str = "No consoles have games yet";
pub const ADD_FOLDER: &str = "Settings › Library adds a folder";
/// A list with nothing in it, by the list (decided 2026-11-15 by the tester, R-20261115-13): Favourites with none, and a search or a filter that leaves none; Recent keeps NO_RECENT.
pub const NO_FAVOURITES: &str = "No favourites yet";
pub const NO_GAMES_FOUND: &str = "No games found";

/// The List card's filters as the Filter page and a theme's choices name them; "Not played" decided 2026-11-15 by the tester (R-20261115-10).
pub const EVERY_GAME: &str = "Every game";
pub const FAVOURITES_FILTER: &str = "Favourites";
pub const NOT_PLAYED: &str = "Not played";
/// Every game, as Eclipse's games view's first chip names it (EclipseLibrary:55).
pub const ALL: &str = "All";
/// Between the places of the path in Eclipse's games view's header (EclipseLibrary:27).
pub const CRUMB: &str = "/";

/// Left with Right named as one key, as the Settings boards' help line draws it (gen_settings.py:24).
pub const KEY_PAIR: &str = "◀ ▶";

/// Between the levels of a Settings page's trail over its heading, as the boards join them (gen_settings.py:272).
pub const TRAIL_BETWEEN: &str = "  ›  ";
/// A, which plays the focused game, as Eclipse's games view names it (EclipseLibrary:51, 85).
pub const START: &str = "Start";

/// A filter's choice as a chip says it: its name and how many games it shows ("Not played · 153").
pub fn choice_line(name: &str, count: usize) -> String {
    format!("{name} {BETWEEN} {}", grouped(count))
}

/// The eyebrow over Home's places.
pub const PLACES: &str = "PLACES";

/// Continue and the Recent shelf as a list of destinations names them, beside the places (Meridian's rail).
pub const CONTINUE_ENTRY: &str = "Continue";
pub const RECENT_ENTRY: &str = "Recent";

/// The program's top sections as a nav names them (crate::screens::SECTIONS).
pub const HOME_SECTION: &str = "Home";
pub const LIBRARY_SECTION: &str = "Library";
pub const CONSOLES_SECTION: &str = "Consoles";
pub const COLLECTIONS_SECTION: &str = "Collections";
pub const TOOLS_SECTION: &str = "Tools";

/// Whether `words` are one of the fixed words above or a shelf's name, which a screen must show whole; anything else it shows
/// (a title, a console's name, a phrase counted or built from them) is data and may elide (EmuSen_Qt.md §3.7.2).
pub fn is_fixed(words: &str) -> bool {
    let single = [
        TITLE, NAME, GAMES, CHOOSE_A_CONSOLE, GAMES_PATH, CONTINUE_PLAYING, RECENT, POWER_LINE, BETWEEN, SEARCH, EMUSEN_TAG, LIBRETRO_TAG,
        FAVOURITES_LINE, NO_GAMES, NO_RECENT, NO_CONSOLES, ADD_FOLDER, PLACES, CONTINUE_ENTRY, RECENT_ENTRY, NO_FAVOURITES,
        NO_GAMES_FOUND, EVERY_GAME, FAVOURITES_FILTER, NOT_PLAYED, ALL, START, CRUMB, SETTINGS_TITLE,
        HOME_SECTION, LIBRARY_SECTION, CONSOLES_SECTION, COLLECTIONS_SECTION, TOOLS_SECTION,
    ];
    single.contains(&words)
        || HOME_PLACES.contains(&words)
        || HOME_TOOL_ABOUT.contains(&words)
        || crate::library::PLACES.iter().any(|(_, name)| *name == words)
}

/// Whether `words` are the program's own, which a screen must show whole: a fixed word, or a line the program builds from
/// its own settings, devices and clock (the Settings place's line, the status line, the version line). Only what comes from
/// the library, a game or a file is data and may elide (R-20261111-44, EmuSen_Qt.md §3.7.2).
pub fn is_own(words: &str) -> bool {
    is_fixed(words) || is_settings_line(words) || is_status_line(words) || words == version_line()
}

/// Whether `words` are one `settings_line` builds.
fn is_settings_line(words: &str) -> bool {
    let Some((look, sound)) = words.split_once(&format!(" {BETWEEN} ")) else { return false };
    let volume = sound.strip_suffix("% sound").and_then(|v| v.parse::<i64>().ok());
    matches!(look, "Dark" | "Light") && (sound == "sound off" || volume.is_some_and(|v| (0..=100).contains(&v) && format!("{v}% sound") == sound))
}

/// Whether `words` are one `status_line` builds from a clock's "hh:mm".
fn is_status_line(words: &str) -> bool {
    let (count, time) = words.rsplit_once(&format!(" {BETWEEN} ")).map_or((None, words), |(c, t)| (Some(c), t));
    let clock = time.len() == 5 && time.bytes().enumerate().all(|(i, b)| if i == 2 { b == b':' } else { b.is_ascii_digit() });
    let controllers = count.is_none_or(|c| {
        let n = c.split(' ').next().and_then(|n| n.replace(',', "").parse::<usize>().ok());
        n.is_some_and(|n| n > 0 && counted(n, "controller", "controllers") == c)
    });
    clock && controllers
}

/// A count of games.
pub fn games(n: usize) -> String {
    counted(n, "game", "games")
}

/// A console's screen kind, Serenity's catalogue's name for it, in words: "CRT, television" or "LCD"; none for another.
pub fn screen(kind: &str) -> &'static str {
    match kind {
        "Television" => "CRT, television",
        "Lcd" => "LCD",
        _ => "",
    }
}

/// A battery's charge as the status says it: "82%"; none below 0, where the machine has no battery.
pub fn percent(n: i32) -> String {
    if n < 0 {
        String::new()
    } else {
        format!("{n}%")
    }
}

/// Eclipse Home Card's header clock line: "82% · 9:41 PM", or the clock alone with no battery.
pub fn status_clock(battery: i32, time: &str) -> String {
    let charge = percent(battery);
    if charge.is_empty() {
        time.to_owned()
    } else if time.is_empty() {
        charge
    } else {
        format!("{charge} {BETWEEN} {time}")
    }
}

/// Eclipse Card footer row counter: "2 of 7", or empty when a page has no rows.
pub fn position_line(index: usize, total: usize) -> String {
    if total == 0 {
        String::new()
    } else {
        format!("{} of {total}", (index + 1).min(total))
    }
}

/// A console plate's line where it holds no game, after its year: "1986 · no games yet" (EclipseConsoles:129).
pub const NO_GAMES_LINE: &str = "no games yet";

/// The Recently played place's line: the game played last, or none yet.
pub fn last_played(title: Option<&str>) -> String {
    title.map_or_else(|| "Nothing played yet".to_owned(), |t| format!("Last: {t}"))
}

/// Choose a console's summary at the top right: "11 consoles · 1,566 games".
pub fn summary(consoles: usize, games: usize) -> String {
    format!("{} · {}", counted(consoles, "console", "consoles"), self::games(games))
}

/// The facts' last words: which engine runs the console now.
pub fn runs_on(name: &str, libretro: bool) -> String {
    format!("runs on {name}, {}", if libretro { "a libretro core" } else { "an EmuSen core" })
}

/// A focused console's facts: "Nintendo · 1983 · 2 games · runs on Moon, an EmuSen core", the empty parts left out.
pub fn facts(maker: &str, year: i32, games: usize, runs_on: &str) -> String {
    let year = if year > 0 { year.to_string() } else { String::new() };
    line(&[maker, year.as_str(), self::games(games).as_str(), runs_on])
}

/// Parts said as one line: "Nintendo · 1990", the empty parts left out, joined as the facts join theirs.
pub fn line(parts: &[&str]) -> String {
    parts.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

/// Now, in seconds since 1970.
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// How long ago `at` was at `now`, both in seconds since 1970: "just now", "12 min ago", "3 h ago", "2 days ago".
pub fn ago(at: i64, now: i64) -> String {
    let minutes = (now - at).max(0) / 60;
    match minutes {
        0 => "just now".into(),
        1..=59 => format!("{minutes} min ago"),
        60..=1439 => format!("{} h ago", minutes / 60),
        _ => counted((minutes / 1440) as usize, "day ago", "days ago"),
    }
}

/// How long ago a game was paused, as Mistress's Home says it (HomeScreen.PausedAgo): "Paused just now", "Paused 1 minute
/// ago", "Paused 12 minutes ago", "Paused 3 hours ago", "Paused yesterday", "Paused 4 days ago".
pub fn paused_ago(at: i64, now: i64) -> String {
    format!("Paused {}", when_ago(at, now))
}

/// How long ago `at` was at `now`, in the words `paused_ago` and `played_facts` follow: "just now", "1 minute ago",
/// "12 minutes ago", "3 hours ago", "yesterday", "4 days ago".
pub fn when_ago(at: i64, now: i64) -> String {
    let minutes = (now - at).max(0) / 60;
    match minutes {
        0 => "just now".into(),
        1..=59 => counted(minutes as usize, "minute ago", "minutes ago"),
        60..=1439 => counted((minutes / 60) as usize, "hour ago", "hours ago"),
        1440..=2879 => "yesterday".into(),
        _ => format!("{} days ago", minutes / 1440),
    }
}

/// A time played as Eclipse's games board writes it (EclipseLibrary.dc.html:47): "3 h 20 min", "45 min", "2 h"; none for
/// under a minute.
pub fn time_played(seconds: i64) -> Option<String> {
    let minutes = seconds.max(0) / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => None,
        (0, m) => Some(format!("{m} min")),
        (h, 0) => Some(format!("{h} h")),
        (h, m) => Some(format!("{h} h {m} min")),
    }
}

/// A time played, as Eclipse's Home writes it (Main.dc.html:56): "3 h 20 min played", "45 min played", "2 h played"; none
/// for under a minute.
pub fn played_for(seconds: i64) -> Option<String> {
    time_played(seconds).map(|t| format!("{t} played"))
}

/// The scraper's players ("1", "1-2", as ES-DE keeps them) as Eclipse's games board says them: "1 player", "1 to 2 players";
/// any other text as it is, and none for none.
pub fn players(scraped: &str) -> String {
    let scraped = scraped.trim();
    let number = |n: &str| n.trim().parse::<u32>().ok();
    match scraped.split_once('-') {
        Some((a, b)) if number(a).is_some() && number(b).is_some() => format!("{} to {} players", a.trim(), b.trim()),
        None if number(scraped) == Some(1) => "1 player".to_owned(),
        None if number(scraped).is_some() => format!("{scraped} players"),
        _ => scraped.to_owned(),
    }
}

/// A game's last play and its time played, as Eclipse's Home says them under the title: "Last played yesterday · 3 h 20 min
/// played", the second half left out for a game with no time played.
pub fn played_facts(at: i64, now: i64, seconds: i64) -> String {
    let last = format!("Last played {}", when_ago(at, now));
    match played_for(seconds) {
        Some(played) => format!("{last} {BETWEEN} {played}"),
        None => last,
    }
}

/// The line over a suspended game's name on Eclipse's Home: "Continue · Super Nintendo", or "Continue" with no console.
pub fn continue_line(console: &str) -> String {
    if console.is_empty() {
        CONTINUE_ENTRY.to_owned()
    } else {
        format!("{CONTINUE_ENTRY} {BETWEEN} {console}")
    }
}

/// The line beside a suspended game's picture on Eclipse's Home (Main.dc.html:59): "Resume point · saved 9:12 PM", the time in
/// the machine's short form (`clock::short_time`).
pub fn resume_point(time: &str) -> String {
    format!("{RESUME_POINT} {BETWEEN} saved {time}")
}

/// Y on Eclipse's Choose a console, the next order (EclipseConsoles:46-50).
pub const SORT: &str = "Sort";

/// The art behind Home's disc, as Eclipse's Home names it (Main.dc.html:75).
pub const GAME_ART: &str = "Game art";

/// The words on the glass under Eclipse's status naming the art behind the disc (Main.dc.html:75): "Game art · Aurora
/// Drift", drawn in capitals.
pub fn game_art(title: &str) -> String {
    format!("{GAME_ART} {BETWEEN} {title}")
}

/// X on a game, the game's page, as Eclipse's Home names it (Main.dc.html:66, 95).
pub const OPTIONS: &str = "Options";

/// Start on Home, the Home card it opens, as Eclipse's Home names it (Main.dc.html:97).
pub const HOME_CARD: &str = "Home card";

/// The suspended game's picture, as Eclipse's Home names it (Main.dc.html:59).
pub const RESUME_POINT: &str = "Resume point";

/// Continue's facts for a paused game: its console, where the library knows it, and how long ago it was paused.
pub fn paused_facts(console: &str, at: i64, now: i64) -> String {
    if console.is_empty() {
        paused_ago(at, now)
    } else {
        format!("{console} · {}", paused_ago(at, now))
    }
}

/// An ISO 8601 time in UTC, "2026-11-08T21:42:00Z" or with its fraction, as seconds since 1970; none for other text.
pub fn parse_utc(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let num = |r: std::ops::Range<usize>| text.get(r)?.parse::<i64>().ok();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[13] != b':' {
        return None;
    }
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    // Days from the civil date, Howard Hinnant's algorithm (http://howardhinnant.github.io/date_algorithms.html).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some(days * 86_400 + hh * 3_600 + mm * 60 + ss)
}

/// Seconds since 1970 as an ISO 8601 time in UTC, "2026-11-08T21:42:00Z", which `parse_utc` reads back.
pub fn utc(at: i64) -> String {
    let (days, secs) = (at.div_euclid(86_400), at.rem_euclid(86_400));
    // The civil date of a day count, Howard Hinnant's algorithm, the inverse of parse_utc's.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// The Settings place's line: the look and the navigation sound, "Dark · 60% sound" (the C#'s SettingsLine).
pub fn settings_line(dark: bool, settings: &serde_json::Value) -> String {
    let sounds = settings.get("NavigationSounds").and_then(serde_json::Value::as_bool).unwrap_or(true);
    let volume = settings.pointer("/BigPictureInterface/NavigationVolume").and_then(serde_json::Value::as_i64).unwrap_or(100).clamp(0, 100);
    let sound = if sounds { format!("{volume}% sound") } else { "sound off".into() };
    format!("{} · {sound}", if dark { "Dark" } else { "Light" })
}

/// Home's places' second lines, each with whether it needs the player: the games' count, each tool's brief from its
/// summary (`{"scraper": {"brief": "41 no art", "attention": false}, ...}`) or what it does, the settings, and Exit.
pub fn home_lines(games: usize, tools: &serde_json::Value, settings: &str) -> Vec<(String, bool)> {
    let mut out = vec![(self::games(games), false)];
    for (key, about) in HOME_TOOLS.iter().zip(HOME_TOOL_ABOUT) {
        let summary = tools.get(*key);
        let brief = summary.and_then(|s| s.get("brief")).and_then(serde_json::Value::as_str).filter(|b| !b.is_empty());
        let attention = summary.and_then(|s| s.get("attention")).and_then(serde_json::Value::as_bool).unwrap_or(false);
        out.push(brief.map_or_else(|| (about.to_owned(), false), |b| (b.to_owned(), attention)));
    }
    out.push((settings.to_owned(), false));
    out.push((POWER_LINE.to_owned(), false));
    out
}

/// Home's status line: the controllers connected, when there are any, and the time (the C#'s device line).
pub fn status_line(controllers: usize, time: &str) -> String {
    if controllers == 0 {
        time.to_owned()
    } else {
        format!("{} · {time}", counted(controllers, "controller", "controllers"))
    }
}

/// Eclipse Resume Card header label, eyebrow suffix, badge, action hints, and stage meta words.
pub const RESUME_LAUNCH: &str = "Launch";
pub const RESUME_CORE_SUFFIX: &str = "CORE";
pub const RESUME_HERE: &str = "RESUMES HERE";
pub const RESUME_START_AGAIN_SUB: &str = "From the beginning";
pub const RESUME_CONTINUE_FALLBACK_SUB: &str = "Where you left off";
pub const RESUME_NO_PREVIEW: &str = "Resume state ready · No preview picture";
pub const RESUME_STATE_READY: &str = "STATE READY";

/// Eclipse Resume Card saved badge copy, keeping a valid timestamp verbatim after "Saved ".
pub fn resume_saved_line(when: &str) -> String {
    if when.is_empty() {
        "Saved state ready".to_owned()
    } else {
        format!("Saved {when}")
    }
}

/// Left console prefix of the Eclipse Resume Card eyebrow before CardPlanet and the core name.
pub fn resume_eyebrow_left(console: &str, has_core: bool) -> String {
    if console.is_empty() {
        String::new()
    } else if has_core {
        format!("{console} {BETWEEN} ")
    } else {
        console.to_owned()
    }
}

/// Right core label of the Eclipse Resume Card eyebrow ("<CORE> CORE"), always naming CORE rather than ENGINE.
pub fn resume_eyebrow_core(core: &str) -> String {
    if core.is_empty() {
        String::new()
    } else {
        format!("{core} {RESUME_CORE_SUFFIX}")
    }
}

/// Eclipse Resume Card viewport footer caption naming the slot timestamp when available.
pub fn resume_foot_line(when: &str) -> String {
    if when.is_empty() {
        "Saved state ready · Auto-resume slot".to_owned()
    } else {
        format!("Saved {when} {BETWEEN} Auto-resume slot")
    }
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

/// Aspect-reduced dimensions pill ("8:7 · 256×224") when decoded, or "STATE READY" otherwise.
pub fn resume_stage_meta(width: i32, height: i32) -> String {
    if width > 0 && height > 0 {
        let (w, h) = (width as u32, height as u32);
        let g = gcd_u32(w, h);
        format!("{}:{} {BETWEEN} {w}×{h}", w / g, h / g)
    } else {
        RESUME_STATE_READY.to_owned()
    }
}

/// Desktop Mode workspace labels, one owner shared between DesktopModel and Words.
pub const DESKTOP_NAV_TABS: [&str; 4] = ["Library", "Table", "Settings", "Debug"];
pub const DESKTOP_VIEW_MODES: [&str; 4] = ["Grid", "Table", "Settings", "Debug"];
pub const BIG_PICTURE_ART_MODES: [&str; 3] = ["2D Box", "3D Box", "Miximage"];
pub const BIG_PICTURE_PLAY_FRESH: &str = "Play fresh";
pub const BIG_PICTURE_PATCHED_LABEL: &str = "Patched";
pub const BIG_PICTURE_DISC_LABEL: &str = "Discs";
pub const DESKTOP_SORT_LABELS: [&str; 7] = ["Title", "Console", "Core", "Year", "Genre", "Played", "States"];
pub const DESKTOP_TABLE_COLUMNS: [&str; 9] = ["Title", "Console", "Core", "Year", "Genre", "Time Played", "States", "Format", "Status"];
pub const DESKTOP_DRAWER_TABS: [&str; 4] = ["Shaders", "States", "Cheats", "Options"];
pub const DESKTOP_SEARCH_PLACEHOLDER: &str = "Search games, consoles, or filters...";
pub const DESKTOP_BIG_PICTURE_LABEL: &str = "Big Picture";
pub const DESKTOP_BIG_PICTURE_HINT: &str = "F10";
pub const DESKTOP_RESUME_LABEL: &str = "Resume";
pub const DESKTOP_SIDEBAR_TIP: &str = "Toggle sidebar";
pub const DESKTOP_INSPECTOR_TIP: &str = "Toggle inspector";
pub const DESKTOP_CONSTELLATION_HEADING: &str = "CONSTELLATION";
pub const DESKTOP_ALL_GAMES_LABEL: &str = "All Games";
pub const DESKTOP_RECENT_LABEL: &str = "Recently Played";
pub const DESKTOP_CONSOLES_HEADING: &str = "CONSOLES";
pub const DESKTOP_SCOPE_ACTIVE: &str = "Active";
pub const DESKTOP_CONSOLE_FILTER_PLACEHOLDER: &str = "Filter consoles...";
pub const DESKTOP_IDLE_STATUS: &str = "Idle";
pub const DESKTOP_RUNNING_STATUS: &str = "Running";
pub const DESKTOP_PAUSED_STATUS: &str = "Paused";
pub const DESKTOP_NO_CONTROLLERS: &str = "No controller";
pub const DESKTOP_BATCH_GUARANTEE_TITLE: &str = "Read-only library";
pub const DESKTOP_CONTRACT_NOTE: &str = "Library folders are read in place; source ROMs are never modified.";
pub const DESKTOP_FILTER_RESUME_READY: &str = "Resume Ready";
pub const DESKTOP_FILTER_UNPLAYED: &str = "Unplayed";
pub const DESKTOP_SORT_LABEL: &str = "Sort:";
pub const DESKTOP_CONSOLE_OPTIONS_LABEL: &str = "Console Options";
pub const DESKTOP_RESUME_BADGE: &str = "RESUME";
pub const DESKTOP_INSPECTOR_HEADING: &str = "INSPECTOR";
pub const DESKTOP_PLAY_LABEL: &str = "Play";
pub const DESKTOP_SAVE_STATES_LABEL: &str = "SAVE STATES";
pub const DESKTOP_NO_STATES_LABEL: &str = "No saved states yet";
pub const DESKTOP_PROGRAM_FACTS_LABEL: &str = "PROGRAM FACTS";
pub const DESKTOP_FACT_CORE: &str = "Core";
pub const DESKTOP_FACT_PLAYED: &str = "Time played";
pub const DESKTOP_FACT_PLAYERS: &str = "Players";
pub const DESKTOP_FACT_GENRE: &str = "Genre";
pub const DESKTOP_FACT_FILE: &str = "File";
pub const DESKTOP_FACT_SIZE: &str = "Size";
pub const DESKTOP_FACT_LAST_PLAYED: &str = "Last played";
pub const DESKTOP_FAVOURITE_LABEL: &str = "Favourite";
pub const DESKTOP_UNFAVOURITE_LABEL: &str = "Favourited";
pub const DESKTOP_DETAILS_LABEL: &str = "Page";
pub const DESKTOP_FOLDER_LABEL: &str = "Folder";
pub const DESKTOP_LIBRETRO_SUFFIX: &str = "libretro";
pub const DESKTOP_NATIVE_SUFFIX: &str = "EmuSen native";
pub const DESKTOP_TABLE_HEADING: &str = "Library Table";
pub const DESKTOP_CLEAR_FILTERS_LABEL: &str = "Clear filters";
pub const DESKTOP_SORT_ASC: &str = "↑";
pub const DESKTOP_SORT_DESC: &str = "↓";
pub const DESKTOP_STATUS_READY: &str = "Ready";
pub const DESKTOP_SELECTED_SUFFIX: &str = "selected";
pub const DESKTOP_CLEAR_LABEL: &str = "Clear";
pub const DESKTOP_UNMARK_FAV_LABEL: &str = "Unfavourite";
pub const DESKTOP_DASH: &str = "—";
pub const DESKTOP_STRIP_PAUSE: &str = "Pause";
pub const DESKTOP_STRIP_REWIND: &str = "Rewind";
pub const DESKTOP_STRIP_STATES: &str = "States";
pub const DESKTOP_STRIP_SHADERS: &str = "Shaders";
pub const DESKTOP_STRIP_CHEATS: &str = "Cheats";
pub const DESKTOP_STRIP_DEBUG: &str = "Debug";
pub const DESKTOP_STRIP_SHOT: &str = "Shot";
pub const DESKTOP_STRIP_FULLSCREEN: &str = "Fullscreen";
pub const DESKTOP_QUICK_SAVE_LABEL: &str = "Save Slot";
pub const DESKTOP_QUICK_LOAD_LABEL: &str = "Load Slot";
pub const DESKTOP_SLOT_PREFIX: &str = "Slot";
pub const DESKTOP_EMPTY_SLOT_LABEL: &str = "Empty";
pub const DESKTOP_REWIND_AVAILABLE: &str = "Rewind";
pub const DESKTOP_NO_REWIND_LABEL: &str = "Rewind unavailable";
pub const DESKTOP_MASTER_CHEATS_LABEL: &str = "Master Cheats";
pub const DESKTOP_NO_CHEATS_LABEL: &str = "No cheats for this game";
pub const DESKTOP_SHADERS_HEADING: &str = "Display & Shaders";
pub const DESKTOP_NO_DISPLAY_ROWS_LABEL: &str = "Open Settings for per-console shader configuration";
pub const DESKTOP_SPEED_LABEL: &str = "Speed";
pub const DESKTOP_SWAP_PLAYERS_LABEL: &str = "Swap P1 / P2";
pub const DESKTOP_RESTART_LABEL: &str = "Restart";
pub const DESKTOP_QUIT_GAME_LABEL: &str = "Close Game";
pub const DESKTOP_SETTINGS_FILTER_PLACEHOLDER: &str = "Filter settings...";
pub const DESKTOP_SETTINGS_HEADING: &str = "SETTINGS";
pub const DESKTOP_TOOLS_HEADING: &str = "TOOLS";
pub const DESKTOP_MODIFIED_ONLY_LABEL: &str = "Modified only";
pub const DESKTOP_BACK_LABEL: &str = "Back";
pub const DESKTOP_THEMES_HEADING: &str = "Themes";
pub const DESKTOP_THEMES_SUBTITLE: &str = "Choose an EmuSen or ES-DE look. Changes apply immediately.";
pub const DESKTOP_USE_THEME_LABEL: &str = "Use";
pub const DESKTOP_IN_USE_LABEL: &str = "In use";
pub const DESKTOP_DUAL_FACE_BADGE: &str = "Dual Face";
pub const DESKTOP_BIG_PICTURE_BADGE: &str = "Big Picture";
pub const DESKTOP_ESDE_BADGE: &str = "ES-DE";
pub const DESKTOP_CHECK_THEME_LABEL: &str = "Check";
pub const DESKTOP_ABOUT_DETAIL_HEADING: &str = "DETAILS";
pub const DESKTOP_STATUS_HINTS: &str = "Double-click: Play · F10: Big Picture · F11: Fullscreen";
pub const DESKTOP_NEVER_PLAYED: &str = "Never played";
pub const DESKTOP_READ_IN_PLACE: &str = "Read in place";
pub const DESKTOP_NONE_LABEL: &str = "None";
pub const DESKTOP_LIBRARY_MANAGER_LABEL: &str = "Library Manager";
pub const DESKTOP_RESUME_AUTO_LABEL: &str = "Resume (Auto)";
pub const DESKTOP_SPEED_MAX_LABEL: &str = "Max";
pub const DESKTOP_SYSTEM_DEBUG_LABEL: &str = "System & Debug";

pub fn desktop_summary_line(filtered: usize, total: usize, narrowed: bool) -> String {
    if narrowed {
        format!("Showing {} of {} games", grouped(filtered), grouped(total))
    } else {
        games(filtered)
    }
}

pub fn desktop_status_summary(theme_label: &str) -> String {
    format!("{} {BETWEEN} {theme_label} Desktop", version_line())
}

pub fn desktop_controllers_line(controllers: i32) -> String {
    if controllers > 0 { counted(controllers as usize, "controller", "controllers") } else { DESKTOP_NO_CONTROLLERS.to_owned() }
}

/// Eclipse 2.0 Home screen labels and formatted phrases.
pub const JUMP_TO_SYSTEM: &str = "Jump to System";
pub const PINNED_AND_FAVORITES: &str = "Pinned & Favorites";
pub const HOME_CONTINUE_SUB: &str = "Focus any game to preview artwork & clip; press A to resume";
pub const HOME_AUTO_SAVE_READY: &str = "Auto-Save Ready";
pub const HOME_SAVE_STATE_READY: &str = "Save State Ready";
pub const HOME_VIDEO_PREVIEW: &str = "VIDEO PREVIEW";
pub const HOME_SCREENSHOT_STILL: &str = "SCREENSHOT STILL";
pub const HOME_MUTED_R3: &str = "Muted (R3)";
pub const HOME_AUDIO_ON_R3: &str = "Audio On (R3)";
pub const HOME_RESUME_GAME: &str = "Resume Game";
pub const HOME_PLAY_GAME: &str = "Play Game";
pub const HOME_LAUNCH_FRESH: &str = "Launch Fresh";
pub const HOME_GAME_DETAILS: &str = "Game Details";
pub const HOME_RESUME_OR_PLAY: &str = "Resume / Play";
pub const HOME_SWITCH_TAB: &str = "Switch Tab";
pub const HOME_QUICK_MENU: &str = "Quick Menu";
pub const HOME_OPEN_COLLECTIONS: &str = "Open Collections →";
pub const HOME_CONSOLE_GALLERY: &str = "Console Gallery ›";
pub const HOME_FEATURED: &str = "FEATURED";
pub const HOME_CORE_SUFFIX: &str = "CORE";

/// Compact playtime ("14h 20m", "45m", "2h"), empty under a minute.
pub fn compact_played(seconds: i64) -> String {
    let minutes = seconds.max(0) / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => String::new(),
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

/// Hero playtime ("Played 14h 20m"), empty under a minute.
pub fn hero_played(seconds: i64) -> String {
    let compact = compact_played(seconds);
    if compact.is_empty() { String::new() } else { format!("Played {compact}") }
}

/// Hero players ("1 Player", "1-2 Players", "2 Players"), empty if missing.
pub fn hero_players(scraped: &str) -> String {
    let s = scraped.trim();
    if s.is_empty() {
        return String::new();
    }
    if s == "1" {
        "1 Player".to_owned()
    } else if s.to_ascii_lowercase().contains("player") {
        s.to_owned()
    } else {
        format!("{s} Players")
    }
}

/// Hero save-state readiness badge ("Auto-Save Ready · Yesterday", "Save State Ready · 2 hours ago").
pub fn state_ready_pill(auto: bool, when: i64, now: i64) -> String {
    let base = if auto { HOME_AUTO_SAVE_READY } else { HOME_SAVE_STATE_READY };
    if when <= 0 {
        return base.to_owned();
    }
    let ago = when_ago(when, now);
    let mut chars = ago.chars();
    let capped = match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    };
    format!("{base} {BETWEEN} {capped}")
}

/// Tile save-state count badge ("1 State", "3 States"), empty when zero.
pub fn states_badge(count: usize) -> String {
    if count == 0 { String::new() } else { counted(count, "State", "States") }
}

/// Shelf link ("View All 1,334 Games →").
pub fn view_all_games(count: usize) -> String {
    format!("View All {} Games →", grouped(count))
}

/// Jump-to-System header link ("Browse All 14 Consoles →").
pub fn browse_all_consoles(count: usize) -> String {
    format!("Browse All {} Consoles →", grouped(count))
}

/// All-systems chip title ("All 14").
pub fn all_systems_chip(count: usize) -> String {
    format!("All {}", grouped(count))
}

/// Home right telemetry pill ("1,334 Games · 14 Systems · 8 Native + 10 Libretro Cores").
pub fn home_footer_summary(games: usize, systems: usize, native: usize, libretro: usize) -> String {
    let head = format!("{} {BETWEEN} {}", counted(games, "Game", "Games"), counted(systems, "System", "Systems"));
    if native == 0 && libretro == 0 {
        head
    } else {
        format!("{head} {BETWEEN} {} Native + {} Libretro Cores", grouped(native), grouped(libretro))
    }
}

/// Video clip progress clock ("0:14 / 0:42"), empty when duration is non-positive.
pub fn clip_progress_line(pos_ms: f64, dur_ms: f64) -> String {
    if !dur_ms.is_finite() || dur_ms <= 0.0 {
        return String::new();
    }
    let fmt = |ms: f64| {
        let total = (ms.max(0.0) / 1000.0).floor() as u64;
        format!("{}:{:02}", total / 60, total % 60)
    };
    format!("{} / {}", fmt(pos_ms), fmt(dur_ms))
}

/// Eclipse 2.0 Console Selection chips, flat sorts, badges, and footer prompt labels.
pub const CONSOLE_SHOWS_V2: [&str; 4] = ["Every Console", "TV Consoles", "Handhelds", "Bootable BIOS"];
pub const CONSOLE_SORTS_V2: [&str; 3] = ["Most Games", "Name (A–Z)", "Release Year"];
pub const CONSOLES_SORT_PREFIX: &str = "Sort:";
pub const CONSOLES_START_BIOS: &str = "Start Console (BIOS)";
pub const CONSOLES_ALL_EYEBROW: &str = "Every Indexed Title";
pub const CONSOLES_BIOS_NEEDED: &str = "BIOS Needed";
pub const CONSOLES_OPEN_CONSOLE: &str = "Open Console";
pub const CONSOLES_CONSOLE_SETTINGS: &str = "Console Settings";
pub const CONSOLES_RANDOM_GAME: &str = "Random Game";
pub const CONSOLES_SORT_CONSOLES: &str = "Sort Consoles";
pub const CONSOLES_JUMP_SYSTEM: &str = "Jump System";

/// Canonical short console tag for monolith eyebrows ("PS1", "SNES", "GBC", etc.).
pub fn console_short_name(id: &str, console: &str, display_name: &str) -> String {
    match (id, console, display_name) {
        ("psx", _, _) | (_, "PlayStation", _) | (_, _, "PlayStation") => "PS1".to_owned(),
        ("ps2", _, _) | (_, "PlayStation 2", _) | (_, _, "PlayStation 2") => "PS2".to_owned(),
        ("sms", _, _) | (_, "Master System", _) | (_, _, "Master System") => "SMS".to_owned(),
        ("snes", _, _) | (_, "Super Nintendo", _) | (_, _, "Super Nintendo") => "SNES".to_owned(),
        ("n64", _, _) | (_, "Nintendo 64", _) | (_, _, "Nintendo 64") => "N64".to_owned(),
        ("gb", _, _) | (_, "Game Boy", _) | (_, _, "Game Boy") => "GB".to_owned(),
        ("gbc", _, _) | (_, "Game Boy Color", _) | (_, _, "Game Boy Color") => "GBC".to_owned(),
        _ if !console.is_empty() => console.to_owned(),
        _ => display_name.to_owned(),
    }
}

/// All Games top-right system count tag ("11 SYSTEMS", "1 SYSTEM").
pub fn consoles_systems_tag(count: usize) -> String {
    format!("{} {}", grouped(count), if count == 1 { "SYSTEM" } else { "SYSTEMS" })
}

/// Monolith eyebrow pairing short console tag with console kind ("SNES · Home Console").
pub fn consoles_eyebrow(short: &str, starts_empty: bool, screen: &str) -> String {
    let kind = if starts_empty {
        "Empty BIOS Boot"
    } else if screen == self::screen("Lcd") {
        "Handheld"
    } else {
        "Home Console"
    };
    if short.is_empty() { kind.to_owned() } else { format!("{short} {BETWEEN} {kind}") }
}

/// All Games core badge summary ("8 Native + 10 Libretro").
pub fn consoles_all_cores(native: usize, libretro: usize) -> String {
    format!("{} Native + {} Libretro", grouped(native), grouped(libretro))
}

/// Focused monolith call-to-action ("Browse 1,566 Games", "Open Console" when empty).
pub fn consoles_browse_cta(count: usize) -> String {
    if count == 0 {
        CONSOLES_OPEN_CONSOLE.to_owned()
    } else {
        format!("Browse {} {}", grouped(count), if count == 1 { "Game" } else { "Games" })
    }
}

/// Bottom-right scrub pill telemetry ("02 / 12 · 6,424 Games").
pub fn consoles_scrub_telemetry(focus_one_based: usize, total_items: usize, total_games: usize) -> String {
    format!("{:02} / {:02} {BETWEEN} {} {}", focus_one_based, total_items, grouped(total_games), if total_games == 1 { "Game" } else { "Games" })
}
