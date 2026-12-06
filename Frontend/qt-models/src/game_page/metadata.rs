//! Metadata formatting, scrape parsing, cover/detail rows, and Eclipse edit/crop actions for `GamePage`.

use super::{
    Change, CoverCard, CoverChoice, GamePage, Media, MediaKind, Outcome, Row, ScrapeMatch, ScrapeStatus, Section,
    Slot, Tile, COVER, COVER_ART, COVER_CARD, COVER_NONE, DETAILS, EDIT, EXCLUDE_SCRAPER, FILE_IDENTITY, FOLDER, HIDE,
    SCRAPE, SHOWN,
};
use crate::display::Crop;
use crate::question::Question;
use crate::words::BETWEEN;

/// How long ago, as the page says it: Just now, 12 min ago, 2 h ago, Yesterday, 3 days ago, then the date (Mistress's `GamePage.Ago`); days are counted in UTC.
pub fn ago(at: i64, now: i64) -> String {
    let since = (now - at).max(0);
    let days = now.div_euclid(86_400) - at.div_euclid(86_400);
    match since {
        s if s < 60 => "Just now".into(),
        s if s < 3_600 => format!("{} min ago", s / 60),
        s if days == 0 => format!("{} h ago", s / 3_600),
        _ if days == 1 => "Yesterday".into(),
        _ if days < 14 => format!("{days} days ago"),
        _ => date(at),
    }
}

/// A question that does something cannot be undone: No first and focused, then the word for doing it; B answers No.
pub(super) fn ask(title: &str, sentence: &str, yes: &str) -> Question {
    let mut q = crate::question::confirm(title, &[sentence]);
    q.choices[1] = yes.to_owned();
    q
}

/// The words for a card Cover art offers: the other game a borrowed cover is from, or the cover found; one of the game's own pictures is named by its kind's words, which the source reads (`game_page_source.rs` `kind_words`), so here by its type alone.
pub fn cover_words(choice: &CoverChoice) -> String {
    match choice {
        CoverChoice::Borrowed(from) => format!("Borrowed from {}", crate::library::title_of(from)),
        CoverChoice::Found => "Its own".into(),
        CoverChoice::Own(t) => t.clone(),
    }
}

/// The Media section's word for a kind of the page's media; the player's own screenshots are numbered by `media_labels`.
pub fn media_word(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Taken => "Screenshot",
        MediaKind::Cover => "2D Box",
        MediaKind::BackCover => "Back Cover",
        MediaKind::Box3D => "3D Box",
        MediaKind::Marquee => "Marquee",
        MediaKind::Screenshot => "Scraped screenshot",
        MediaKind::TitleScreen => "Title screen",
        MediaKind::Miximage => "Mix images",
        MediaKind::PhysicalMedia => "Physical media",
        MediaKind::Fanart => "Fan art",
        MediaKind::Clip => "Clip",
        MediaKind::Manual => "Manual",
    }
}

/// The media store's type for a kind of the page's media, as ES-DE's viewer names its items.
pub fn kind_word(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Cover => "cover",
        MediaKind::BackCover => "backcover",
        MediaKind::Box3D => "3dbox",
        MediaKind::Marquee => "marquee",
        MediaKind::Taken | MediaKind::Screenshot => "screenshot",
        MediaKind::TitleScreen => "titlescreen",
        MediaKind::Miximage => "miximage",
        MediaKind::PhysicalMedia => "physicalmedia",
        MediaKind::Fanart => "fanart",
        MediaKind::Clip => "video",
        MediaKind::Manual => "manual",
    }
}

/// Formats a byte count cleanly for the Metadata & File Identity card.
pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.2} GiB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MiB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KiB", bytes as f64 / 1024.0)
    } else if bytes > 0 {
        format!("{bytes} B")
    } else {
        String::new()
    }
}

/// What a scrape's progress says of one game's run (`scrape_run`, its one owner).
pub use crate::scrape_run::run_words;

/// "1 Nov 2026".
pub(super) fn date(at: i64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let utc = crate::words::utc(at);
    let (y, m, d) = (&utc[0..4], utc[5..7].parse::<usize>().unwrap_or(1), utc[8..10].parse::<u32>().unwrap_or(1));
    format!("{d} {} {y}", MONTHS[m.clamp(1, 12) - 1])
}

/// Time played: "3 h 12 min", "45 min".
pub fn played(seconds: i64) -> String {
    let (h, m) = (seconds / 3_600, seconds % 3_600 / 60);
    if h >= 1 {
        format!("{h} h {m} min")
    } else {
        format!("{} min", m.max(1))
    }
}

pub(super) fn slot_name(slot: Slot) -> String {
    match slot {
        Slot::Number(n) => format!("Slot {n}"),
        Slot::Auto => "Auto".into(),
    }
}

/// Favourite's value, the heart full for a favourite, else empty.
pub const HEART_ON: &str = "♥";
pub const HEART_OFF: &str = "♡";
/// Cheats' words, its row's on Options and its tab on Eclipse's page.
pub const CHEATS_WORD: &str = "Cheats";
/// A game with no last play, as the facts and Eclipse's line say it (EclipseGameNoState:45).
pub const NEVER_PLAYED: &str = "Never played";
/// Eclipse's empty card, the slot a state could be saved to (EclipseGame:82, R-20261116-36).
pub const EMPTY_SLOT: &str = "Empty slot";
/// The words beside the empty card where the game has no state (EclipseGameNoState:69).
pub const NO_STATES: &str = "No states yet. A state is saved from the Pause Card while the game runs.";
/// The badge on the card of the state Resume loads, drawn in capitals (EclipseGame:69).
pub const RESUMES_HERE: &str = "Resumes here";
/// The empty card's key: no state's file, and no content row behind it.
pub const EMPTY_CARD: &str = "empty";
/// The words shown on Eclipse's Media tab when the game has no media.
pub const NO_MEDIA: &str = "No media yet. Details ▸ Scrape This Game fetches pictures, videos and manuals.";
/// Cheats tab's aside sentence (EclipseGameCheats:79).
pub const CHEATS_SENTENCE: &str = "The game's cheats, on or off; the same switches the Pause Card shows.";
/// Package inner page's heading and subtitle (EclipseGamePackage:38-39).
pub const PACKAGE_TITLE: &str = "Package";
pub const PACKAGE_SUBTITLE: &str = "The game's package and its layers, from Packages.";
/// Eclipse inner pages' headings, keys and status words (R-20261116-32 to -35).
pub const EDIT_TITLE: &str = "Edit Details";
pub const SCRAPE_TITLE: &str = "Scrape This Game";
pub const CROP_TITLE: &str = "This game's crop";
pub const CLEAR_SCRAPED: &str = "clear_scraped";
pub const CLEAR_SCRAPED_LABEL: &str = "Clear Scraped Data";
pub const SCRAPE_QUERY: &str = "scrape_query";
pub const SCRAPE_OTHER: &str = "scrape_other";
pub const SCRAPE_CHECKSUMS: &str = "scrape_checksums";
pub const SCRAPE_NO: &str = "scrape_no";
pub const SCRAPE_INTRO: &str = "The match chosen gives the game its name, facts, cover and pictures, fetched by one paced run.";
pub const SCRAPE_SEARCHING: &str = "Searching…";
pub const SCRAPE_EMPTY: &str = "No matches found.";
pub const SCRAPE_OTHER_LABEL: &str = "Search by another name…";
pub const SCRAPE_CHECKSUMS_LABEL: &str = "By the file's checksums…";
pub const SCRAPE_NO_LABEL: &str = "No";
pub const CROP_TOGGLE_SUBTITLE: &str = "Whether this game has a crop of its own instead of the console's overscan.";

/// How one field of Eclipse's Edit Details is displayed and edited (R-20261116-32).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    Text,
    Date,
    Rating,
    Flag,
    Controller,
}

/// All 17 editable metadata fields for Eclipse's Edit Details, omitting Hidden (R-20261116-32).
pub const ALL_DETAILS: [(&str, &str, EditKind); 17] = [
    (crate::edits::NAME, "Name", EditKind::Text),
    ("sortname", "Sort name", EditKind::Text),
    ("collectionsortname", "Custom collections sortname", EditKind::Text),
    ("description", "Description", EditKind::Text),
    ("releasedate", "Release date", EditKind::Date),
    ("developer", "Developer", EditKind::Text),
    ("publisher", "Publisher", EditKind::Text),
    ("genre", "Genre", EditKind::Text),
    ("players", "Players", EditKind::Text),
    ("rating", "Rating", EditKind::Rating),
    ("completed", "Completed", EditKind::Flag),
    ("kidgame", "Kid game", EditKind::Flag),
    ("broken", "Broken / not working", EditKind::Flag),
    ("nogamecount", "Exclude from game counter", EditKind::Flag),
    ("nomultiscrape", "Exclude from multi-scraper", EditKind::Flag),
    ("hidemetadata", "Hide metadata fields", EditKind::Flag),
    ("controller", "Controller", EditKind::Controller),
];

/// ES-DE's customControllerIcon keys with short labels for Edit Details (R-20261116-32).
pub const CONTROLLERS: [(&str, &str); 37] = [
    ("", ""),
    ("gamepad_generic", "Gamepad"),
    ("gamepad_nintendo_nes", "NES"),
    ("gamepad_nintendo_snes", "SNES"),
    ("gamepad_nintendo_64", "Nintendo 64"),
    ("gamepad_nintendo_gamecube", "GameCube"),
    ("gamepad_playstation", "PlayStation"),
    ("gamepad_sega_master_system", "Master System"),
    ("gamepad_sega_md_3_buttons", "Genesis (3-button)"),
    ("gamepad_sega_md_6_buttons", "Genesis (6-button)"),
    ("gamepad_sega_dreamcast", "Dreamcast"),
    ("gamepad_xbox", "Xbox"),
    ("joystick_generic", "Joystick"),
    ("joystick_arcade_no_buttons", "Arcade stick"),
    ("joystick_arcade_no_buttons_twin", "Twin stick"),
    ("joystick_arcade_1_button", "Arcade (1 button)"),
    ("joystick_arcade_2_buttons", "Arcade (2 buttons)"),
    ("joystick_arcade_3_buttons", "Arcade (3 buttons)"),
    ("joystick_arcade_4_buttons", "Arcade (4 buttons)"),
    ("joystick_arcade_5_buttons", "Arcade (5 buttons)"),
    ("joystick_arcade_6_buttons", "Arcade (6 buttons)"),
    ("keyboard_generic", "Keyboard"),
    ("keyboard_and_mouse_generic", "Keyboard and mouse"),
    ("mouse_generic", "Mouse"),
    ("mouse_amiga", "Amiga mouse"),
    ("lightgun_generic", "Light gun"),
    ("lightgun_nintendo", "NES Zapper"),
    ("steering_wheel_generic", "Steering wheel"),
    ("flight_stick_generic", "Flight stick"),
    ("spinner_generic", "Spinner"),
    ("trackball_generic", "Trackball"),
    ("wii_remote_nintendo", "Wii Remote"),
    ("wii_remote_and_nunchuk_nintendo", "Wii Remote + Nunchuk"),
    ("joycon_left_or_right_nintendo", "Joy-Con (single)"),
    ("joycon_pair_nintendo", "Joy-Con (pair)"),
    ("xbox_kinect", "Kinect"),
    ("unknown", "Unknown"),
];

/// Formats an ISO date ("1994-03-14" or "19940314...") as "14 March 1994", keeping unparseable text verbatim.
pub fn format_release_date(raw: &str) -> String {
    let s = raw.trim();
    let (y, m, d) = if s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        (&s[0..4], &s[5..7], &s[8..10])
    } else if s.len() >= 8 && s.as_bytes()[..8].iter().all(u8::is_ascii_digit) {
        (&s[0..4], &s[4..6], &s[6..8])
    } else {
        return raw.to_owned();
    };
    let (Ok(year), Ok(month), Ok(day)) = (y.parse::<u32>(), m.parse::<usize>(), d.parse::<u32>()) else {
        return raw.to_owned();
    };
    if year == 0 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return raw.to_owned();
    }
    format!("{day} {} {year}", MONTHS_LONG[month - 1])
}

/// Formats a Unix timestamp in UTC as "1 November 2026" for Media Viewer captions.
pub fn format_date_long(at: i64) -> String {
    let utc = crate::words::utc(at);
    let (y, m, d) = (&utc[0..4], utc[5..7].parse::<usize>().unwrap_or(1), utc[8..10].parse::<u32>().unwrap_or(1));
    format!("{d} {} {y}", MONTHS_LONG[m.clamp(1, 12) - 1])
}

/// Converts a stored 0..1 rating string into a 0..5 star index (0 = Off).
fn rating_stars(raw: &str) -> i32 {
    let Ok(v) = raw.trim().parse::<f64>() else { return 0 };
    if v <= 0.0 || !v.is_finite() { 0 } else { (v.clamp(0.0, 1.0) * 5.0).round() as i32 }
}

/// Formats a stored rating for Edit Details: "Off" or "1 of 5".."5 of 5".
pub fn rating_words(raw: &str) -> String {
    match rating_stars(raw) {
        0 => "Off".into(),
        n => format!("{n} of 5"),
    }
}

/// Steps a stored rating through Off and 1..5 stars ("" / "0.2".."1").
pub fn rating_stepped(raw: &str, by: i32) -> String {
    const VALUES: [&str; 6] = ["", "0.2", "0.4", "0.6", "0.8", "1"];
    let next = (rating_stars(raw) + by.signum()).rem_euclid(6) as usize;
    VALUES[next].to_owned()
}

/// Formats a stored customControllerIcon key as its short label.
pub fn controller_words(raw: &str) -> String {
    CONTROLLERS.iter().find(|(k, _)| *k == raw).map_or_else(|| raw.to_owned(), |(_, l)| (*l).to_owned())
}

/// Steps a stored controller key through ES-DE's customControllerIcon list.
pub fn controller_stepped(raw: &str, by: i32) -> String {
    let at = CONTROLLERS.iter().position(|(k, _)| *k == raw).unwrap_or(0) as i32;
    let next = (at + by.signum()).rem_euclid(CONTROLLERS.len() as i32) as usize;
    CONTROLLERS[next].0.to_owned()
}

/// Formats a Scrape This Game candidate as "<name> (<year>, <console>)", dropping empty parts.
pub fn format_scrape_match(name: &str, year: &str, console: &str) -> String {
    let parts: Vec<&str> = [year.trim(), console.trim()].into_iter().filter(|p| !p.is_empty()).collect();
    if parts.is_empty() { name.trim().to_owned() } else { format!("{} ({})", name.trim(), parts.join(", ")) }
}

/// Picks a preferred localised text from ScreenScraper's [[region, text], ...] array.
fn pick_localised(arr: Option<&serde_json::Value>) -> String {
    let pairs: Vec<(&str, &str)> = arr
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p.get(0)?.as_str()?, p.get(1)?.as_str()?.trim())))
        .filter(|(_, t)| !t.is_empty())
        .collect();
    for key in ["wor", "us", "eu", "en", "ss"] {
        if let Some((_, t)) = pairs.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
            return (*t).to_owned();
        }
    }
    pairs.first().map(|(_, t)| (*t).to_owned()).unwrap_or_default()
}

/// Parses ScreenScraper's `search` JSON response into `ScrapeStatus`.
pub fn parse_scrape_matches(response: &serde_json::Value, console_of: &dyn Fn(u32) -> Option<String>, fallback_console: &str) -> ScrapeStatus {
    let status = response["status"].as_str().unwrap_or("failed");
    if status.eq_ignore_ascii_case("notfound") || status.eq_ignore_ascii_case("not_found") {
        return ScrapeStatus::Empty;
    }
    if !status.eq_ignore_ascii_case("found") {
        let detail = response["detail"].as_str().filter(|d| !d.is_empty()).unwrap_or("Search failed.");
        return ScrapeStatus::Failed(detail.to_owned());
    }
    let matches: Vec<ScrapeMatch> = response["games"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let pick = g["pick"].as_i64()?;
            let name = pick_localised(g.get("names"));
            if name.is_empty() {
                return None;
            }
            let year = crate::esde_shelves::year_of(&pick_localised(g.get("dates"))).unwrap_or_default();
            let console = g["system_id"].as_u64().and_then(|id| console_of(id as u32)).unwrap_or_else(|| fallback_console.to_owned());
            Some(ScrapeMatch { pick, label: format_scrape_match(&name, &year, &console) })
        })
        .collect();
    if matches.is_empty() { ScrapeStatus::Empty } else { ScrapeStatus::Found(matches) }
}

/// The plain core name without default or console suffixes (R-20261116-14).
pub(super) fn plain_core(text: &str) -> String {
    for suffix in [" (default)", " (the console's)", " (the only one)"] {
        if let Some(name) = text.strip_suffix(suffix) {
            return name.to_owned();
        }
    }
    text.to_owned()
}

/// The aside hint for a Details row, as board #79 and the owner set it.
pub(super) fn detail_sentence(key: &str) -> &'static str {
    match key {
        SCRAPE => "Fetch art and facts for this game from your scraping sources.",
        EDIT => "The game's name, dates, people and counts, as the scraper found them or as typed here.",
        COVER => "Which picture stands as this game's cover in the library.",
        FOLDER => "Opens the folder holding this game's file in the file manager.",
        HIDE => "Hides this game from the library without touching its file.",
        EXCLUDE_SCRAPER => "Skip this game during batch multi-scraper runs.",
        FILE_IDENTITY => "ROM checksum, file size, verification status, and assigned collections.",
        _ => "",
    }
}

/// A day of the calendar in the player's zone, as the when-lines count days: year, month (1 to 12) and day.
pub type Day = (i32, u32, u32);

/// The months as Eclipse's when-lines write them (EclipseGame:110, "8 November").
const MONTHS_LONG: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// Formats a saved state timestamp for Eclipse's Delete Slot dialog ("yesterday at 8:40 PM").
pub fn delete_when(day: Day, today: Day, yesterday: Day, time: &str) -> String {
    let month = MONTHS_LONG[(day.1.clamp(1, 12) - 1) as usize];
    match day {
        d if d == today => format!("today at {time}"),
        d if d == yesterday => format!("yesterday at {time}"),
        d if d.0 == today.0 => format!("{} {month} at {time}", d.2),
        d => format!("{} {month} {} at {time}", d.2, d.0),
    }
}

/// A state's when-line as Eclipse's board writes it (EclipseGame:108-111, R-20261123-34): "Today, 9:12 PM", "Yesterday, 9:12 PM", "8 November, 7:05 PM" for another day of the year, "8 November 2025, 7:05 PM" for another year, with `time` the moment's clock time in the player's form.
pub fn state_when(day: Day, today: Day, yesterday: Day, time: &str) -> String {
    let month = MONTHS_LONG[(day.1.clamp(1, 12) - 1) as usize];
    match day {
        d if d == today => format!("Today, {time}"),
        d if d == yesterday => format!("Yesterday, {time}"),
        d if d.0 == today.0 => format!("{} {month}, {time}", d.2),
        d => format!("{} {month} {}, {time}", d.2, d.0),
    }
}

/// Short slot timestamp for Eclipse Pause Card (EclipsePause:51): time today, day and month this year, else with year.
pub fn short_when(day: Day, today: Day, time: &str) -> String {
    let month = MONTHS_LONG[(day.1.clamp(1, 12) - 1) as usize];
    match day {
        d if d == today => time.to_owned(),
        d if d.0 == today.0 => format!("{} {month}", d.2),
        d => format!("{} {month} {}", d.2, d.0),
    }
}

impl GamePage {
    pub(super) fn detail_rows(&self) -> Vec<Row> {
        self.detail_rows_for(self.eclipse)
    }

    pub(super) fn detail_rows_for(&self, eclipse: bool) -> Vec<Row> {
        let row = |key, label: &str, value: &str, opens| Row { key, label: label.into(), value: value.to_owned(), steps: false, opens, sentence: "" };
        let scrape = match &self.run {
            Some((_, words)) => words.as_str(),
            None if self.read.scraping => "A run is going",
            None => "…",
        };
        let mut rows = vec![row(SCRAPE, "Scrape This Game", scrape, false), row(EDIT, "Edit Details", "", true)];
        if !self.read.covers.is_empty() {
            let in_use = self.read.covers.iter().find(|c| c.choice == self.read.cover_in_use).map(|c| c.text.as_str()).unwrap_or_default();
            rows.push(row(COVER, COVER_ART, in_use, true));
        } else if self.read.covers_unread.is_some() {
            // The row stays where its pictures could not be looked for, and A says why.
            rows.push(row(COVER, COVER_ART, "", false));
        }
        rows.extend([row(FOLDER, "Open Folder", "", false), row(HIDE, "Hide from Library", "…", false)]);
        if eclipse && (self.read.nomultiscrape || !self.read.rom_path.is_empty() || !self.read.rom_crc32.is_empty() || !self.read.collections.is_empty()) {
            let excluded = if self.read.nomultiscrape { "On" } else { "Off" };
            rows.push(Row {
                key: EXCLUDE_SCRAPER,
                label: "Exclude from Multi-Scraper".into(),
                value: excluded.into(),
                steps: true,
                opens: false,
                sentence: "Skip this game during batch multi-scraper runs.",
            });
            let id_summary = self.file_identity_summary();
            if !id_summary.is_empty() {
                rows.push(Row {
                    key: FILE_IDENTITY,
                    label: "File Identity".into(),
                    value: id_summary,
                    steps: false,
                    opens: false,
                    sentence: "ROM checksum, file size, verification status, and assigned collections.",
                });
            }
        }
        rows
    }

    /// Compact summary of CRC32, size, CHD verification and collections for Metadata & File Identity.
    pub fn file_identity_summary(&self) -> String {
        let r = &self.read;
        let mut parts = Vec::new();
        if !r.rom_crc32.is_empty() {
            parts.push(format!("CRC32 {}", r.rom_crc32));
        }
        let size = format_bytes(r.rom_size);
        if !size.is_empty() {
            parts.push(size);
        }
        if r.chd_verified {
            parts.push("CHD Verified".into());
        }
        if !r.collections.is_empty() {
            parts.push(r.collections.join(", "));
        }
        parts.join(&format!(" {BETWEEN} "))
    }

    /// The way back above Cover art's title: the game, then Details.
    pub fn cover_trail(&self) -> String {
        format!("{} / {}", self.read.title, Section::Details.name())
    }

    /// Cover art's cards as offered: the source's, and where no cover was found for the game and a choice is in use, a card in the found cover's place whose A clears the choice (R-20261114-28).
    pub(super) fn cover_cards(&self) -> Vec<CoverCard> {
        let mut cards = self.read.covers.clone();
        let found = cards.iter().any(|c| c.choice == CoverChoice::Found);
        if !found && self.read.cover_in_use != CoverChoice::Found {
            let at = cards.iter().take_while(|c| matches!(c.choice, CoverChoice::Borrowed(_))).count();
            cards.insert(at, CoverCard { choice: CoverChoice::Found, text: COVER_NONE.into(), picture: String::new() });
        }
        cards
    }

    /// Cover art's cards, the one in use marked and its mark's words its line.
    pub(super) fn cover_tiles(&self) -> Vec<Tile> {
        let tile = |(i, c): (usize, &CoverCard)| Tile {
            key: format!("{COVER_CARD}.{i}"),
            label: c.text.clone(),
            line: if c.choice == self.read.cover_in_use { SHOWN.into() } else { String::new() },
            picture: c.picture.clone(),
            marked: c.choice == self.read.cover_in_use,
        };
        self.cover_cards().iter().enumerate().map(tile).collect()
    }

    /// A on Cover art's card: the cover found (or none, where none was found) or one of the game's own pictures made the cover; nothing for the card in use.
    pub(super) fn choose_cover(&self, index: usize) -> Outcome {
        match self.cover_cards().get(index).map(|c| &c.choice) {
            Some(c) if *c == self.read.cover_in_use => Outcome::Nothing,
            Some(CoverChoice::Found) => Outcome::Changed(Change::Cover(None)),
            Some(CoverChoice::Own(kind)) => Outcome::Changed(Change::Cover(Some(kind.clone()))),
            Some(CoverChoice::Borrowed(_)) | None => Outcome::Nothing,
        }
    }

    /// Returns the media store kind if `media` can be chosen as the game's cover and is not already in use.
    pub(super) fn cover_kind_of(&self, media: &Media) -> Option<String> {
        if matches!(media.kind, MediaKind::Taken | MediaKind::Cover | MediaKind::Clip | MediaKind::Manual) {
            return None;
        }
        let kind = kind_word(media.kind);
        let own = CoverChoice::Own(kind.to_owned());
        let offered = self.read.covers.iter().any(|c| c.choice == own);
        (offered && self.read.cover_in_use != own).then(|| kind.to_owned())
    }

    /// The media type of the picture the viewer shows where it can be the game's cover and is not already.
    pub fn viewer_cover(&self, viewer: &emusen_esde::scene::Viewer) -> Option<String> {
        if viewer.reading.is_some() {
            return None;
        }
        let shown: Vec<&Media> = self.read.media.iter().filter(|m| m.kind != MediaKind::Manual).collect();
        self.cover_kind_of(shown.get(viewer.index)?)
    }

    /// Edit Details' rows: each detail with its value; A types it, Y puts back what was scraped.
    pub(super) fn edit_rows(&self) -> Vec<Row> {
        DETAILS
            .iter()
            .map(|(field, label)| {
                let value = self.read.details.iter().find(|d| d.field == *field).map(|d| d.value.clone()).unwrap_or_default();
                Row { key: field, label: label.to_string(), value, steps: false, opens: true, sentence: "" }
            })
            .collect()
    }

    /// A on a row of Eclipse's 18-row Edit Details (R-20261116-32).
    pub fn choose_board_edit(&self, index: usize) -> Outcome {
        if !self.editing {
            return Outcome::Nothing;
        }
        if index == ALL_DETAILS.len() {
            let sentence = format!("{}'s scraped facts and pictures are cleared. Your own edits stay.", self.read.title);
            return Outcome::Ask(ask("Clear Scraped Data?", &sentence, "Clear"), Change::ClearScraped);
        }
        let Some(&(field, label, kind)) = ALL_DETAILS.get(index) else { return Outcome::Nothing };
        match kind {
            EditKind::Text | EditKind::Date => {
                let start = self.all_detail(field).map(|d| d.value.clone()).unwrap_or_default();
                Outcome::Type { field, title: format!("{} › {label}", self.read.title), start }
            }
            EditKind::Rating | EditKind::Flag | EditKind::Controller => self.step_board_edit(index, 1),
        }
    }

    /// Left/Right on a stepped row of Eclipse's Edit Details (R-20261116-32).
    pub fn step_board_edit(&self, index: usize, by: i32) -> Outcome {
        if !self.editing {
            return Outcome::Nothing;
        }
        let Some(&(field, _, kind)) = ALL_DETAILS.get(index) else { return Outcome::Nothing };
        let raw = self.all_detail(field).map_or("", |d| d.value.as_str());
        match kind {
            EditKind::Rating => Outcome::Changed(Change::Edit(field, Some(rating_stepped(raw, by)))),
            EditKind::Flag => {
                let next = if raw == crate::edits::YES { "0" } else { crate::edits::YES };
                Outcome::Changed(Change::Edit(field, Some(next.to_owned())))
            }
            EditKind::Controller => Outcome::Changed(Change::Edit(field, Some(controller_stepped(raw, by)))),
            EditKind::Text | EditKind::Date => Outcome::Nothing,
        }
    }

    /// Y Reset to scraped on Eclipse's 18-row Edit Details (R-20261116-32).
    pub fn reset_board_edit(&self, index: usize) -> Outcome {
        if !self.editing {
            return Outcome::Nothing;
        }
        let Some(&(field, _, _)) = ALL_DETAILS.get(index) else { return Outcome::Nothing };
        match self.all_detail(field) {
            Some(d) if d.edited => Outcome::Changed(Change::Edit(field, None)),
            _ => Outcome::Nothing,
        }
    }

    /// Handles row activation or stepping for Eclipse's This game's crop page (R-20261116-33).
    fn board_crop_action(&self, index: usize, step: Option<i32>) -> Outcome {
        if !self.cropping {
            return Outcome::Nothing;
        }
        let Some(crop) = &self.read.crop else { return Outcome::Nothing };
        if index == 0 {
            let next = if crop.own.is_some() { None } else { Some(Crop::default()) };
            return Outcome::Changed(Change::Crop(next));
        }
        let Some(edge) = crate::display::EDGES.get(index - 1).copied() else { return Outcome::Nothing };
        let mut next = crop.own.unwrap_or_default();
        let percent = *edge.of(&mut next) * 100.0;
        match step {
            None => {
                let start = format!("{}", (percent * 10.0).round() / 10.0);
                Outcome::Type { field: edge.key, title: format!("{} › {}", self.read.title, edge.label), start }
            }
            Some(by) => {
                let most = if crop.most > 0.0 { crop.most } else { 0.25 };
                *edge.of(&mut next) = crate::display::edge_stepped_by(most, percent, by, crate::display::HALF_EDGE_STEP) / 100.0;
                Outcome::Changed(Change::Crop(Some(next)))
            }
        }
    }

    /// A on a row of Eclipse's This game's crop: row 0 toggles, edges open typing (R-20261116-33).
    pub fn choose_board_crop(&self, index: usize) -> Outcome {
        self.board_crop_action(index, None)
    }

    /// Left/Right on a row of Eclipse's This game's crop: 0.5% steps, auto-enabling crop (R-20261116-33).
    pub fn step_board_crop(&self, index: usize, by: i32) -> Outcome {
        self.board_crop_action(index, Some(by))
    }

    /// Saves a typed edge percentage on Eclipse's This game's crop, auto-enabling crop (R-20261116-33).
    pub fn typed_board_crop(&self, field: &str, words: &str) -> Outcome {
        let Some(crop) = &self.read.crop else { return Outcome::Nothing };
        let Some(edge) = crate::display::Edge::by_key(field) else { return Outcome::Nothing };
        let cleaned = words.trim().trim_end_matches('%').trim().replace(',', ".");
        let Ok(parsed) = cleaned.parse::<f64>() else { return Outcome::Nothing };
        if !parsed.is_finite() {
            return Outcome::Nothing;
        }
        let most = if crop.most > 0.0 { crop.most } else { 0.25 };
        let mut next = crop.own.unwrap_or_default();
        *edge.of(&mut next) = (parsed.clamp(0.0, most * 100.0) * 10.0).round() / 1000.0;
        Outcome::Changed(Change::Crop(Some(next)))
    }

    /// Preview picture path, active edge ratios [L, R, T, B] and focused edge index (-1..3) for Crop.
    pub fn crop_preview(&self, content: usize) -> (&str, [f64; 4], i32) {
        let picture = if !self.read.screenshot.is_empty() {
            self.read.screenshot.as_str()
        } else if let Some(taken) = self.read.media.iter().find(|m| m.kind == MediaKind::Taken) {
            taken.path.as_str()
        } else if !self.read.hero.is_empty() {
            self.read.hero.as_str()
        } else if !self.read.cover.is_empty() {
            self.read.cover.as_str()
        } else {
            ""
        };
        let ratios = match self.read.crop.as_ref().and_then(|c| c.own) {
            Some(c) => [c.left, c.right, c.top, c.bottom],
            None => [0.0; 4],
        };
        let edge = if (1..=4).contains(&content) { (content - 1) as i32 } else { -1 };
        (picture, ratios, edge)
    }
}
