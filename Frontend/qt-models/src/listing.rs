//! A section's games as the grid shows them, sorted, narrowed to filters and searched.

use crate::library::{GameRow, FAVOURITES, RECENT};
use std::cmp::Reverse;

/// Filter keys matching the 7 Eclipse 2.0 library quick filters.
pub const PACKAGED: &str = "packaged";
pub const PATCHED: &str = "patched";
pub const MULTIDISC: &str = "multidisc";
pub const MISSING_MEDIA: &str = "missing";

/// Labels for the expanded library quick filters.
pub const PACKAGED_LABEL: &str = "Packaged";
pub const PATCHED_LABEL: &str = "Soft-Patched";
pub const MULTIDISC_LABEL: &str = "Multi-Disc";
pub const MISSING_MEDIA_LABEL: &str = "Missing Media";

/// A sort of the grid covering all 20 Eclipse 2.0 library orders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    LastPlayed,
    MostPlayed,
    Year,
    Rating,
    NameDesc,
    LastPlayedAsc,
    LeastPlayed,
    YearDesc,
    RatingAsc,
    Developer,
    DeveloperDesc,
    Publisher,
    PublisherDesc,
    Genre,
    GenreDesc,
    Players,
    PlayersAsc,
    PlayTime,
    PlayTimeAsc,
}

impl Sort {
    /// All 20 sorts in step order; indices 0..5 keep the original 5 sorts in place.
    pub const ALL: [Sort; 20] = [
        Sort::Name,
        Sort::LastPlayed,
        Sort::MostPlayed,
        Sort::Year,
        Sort::Rating,
        Sort::NameDesc,
        Sort::LastPlayedAsc,
        Sort::LeastPlayed,
        Sort::YearDesc,
        Sort::RatingAsc,
        Sort::Developer,
        Sort::DeveloperDesc,
        Sort::Publisher,
        Sort::PublisherDesc,
        Sort::Genre,
        Sort::GenreDesc,
        Sort::Players,
        Sort::PlayersAsc,
        Sort::PlayTime,
        Sort::PlayTimeAsc,
    ];

    /// The sort at `index` in `ALL`, clamped to the last entry.
    pub fn at(index: usize) -> Sort {
        Sort::ALL[index.min(Sort::ALL.len() - 1)]
    }

    /// The words shown for this sort in the List card and utility bar.
    pub fn words(self) -> &'static str {
        match self {
            Sort::Name => "Name",
            Sort::LastPlayed => "Last played",
            Sort::MostPlayed => "Most played",
            Sort::Year => "Year",
            Sort::Rating => "Rating",
            Sort::NameDesc => "Name, descending",
            Sort::LastPlayedAsc => "Last played, oldest first",
            Sort::LeastPlayed => "Times played, fewest first",
            Sort::YearDesc => "Release date, newest first",
            Sort::RatingAsc => "Rating, lowest first",
            Sort::Developer => "Developer, A to Z",
            Sort::DeveloperDesc => "Developer, Z to A",
            Sort::Publisher => "Publisher, A to Z",
            Sort::PublisherDesc => "Publisher, Z to A",
            Sort::Genre => "Genre, A to Z",
            Sort::GenreDesc => "Genre, Z to A",
            Sort::Players => "Players, highest first",
            Sort::PlayersAsc => "Players, lowest first",
            Sort::PlayTime => "Play time, longest first",
            Sort::PlayTimeAsc => "Play time, shortest first",
        }
    }

    /// Whether this sort orders ascending.
    pub fn ascending(self) -> bool {
        matches!(
            self,
            Sort::Name
                | Sort::Year
                | Sort::LastPlayedAsc
                | Sort::LeastPlayed
                | Sort::RatingAsc
                | Sort::Developer
                | Sort::Publisher
                | Sort::Genre
                | Sort::PlayersAsc
                | Sort::PlayTimeAsc
        )
    }
}

/// How a section is listed: sort index, quick filters, search text, genre filter, and collection membership.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub sort: usize,
    pub favourites_first: bool,
    pub favourites_only: bool,
    pub not_played: bool,
    pub packaged_only: bool,
    pub patched_only: bool,
    pub multidisc_only: bool,
    pub missing_media_only: bool,
    pub search: String,
    pub genre: String,
    pub collection: Option<std::sync::Arc<std::collections::BTreeSet<String>>>,
}

impl Listing {
    /// Whether any filter, genre, collection, or search narrows the section.
    pub fn narrowed(&self) -> bool {
        self.favourites_only
            || self.not_played
            || self.packaged_only
            || self.patched_only
            || self.multidisc_only
            || self.missing_media_only
            || self.collection.is_some()
            || !self.genre.trim().is_empty()
            || !self.search.trim().is_empty()
    }
}

/// Whether a game is missing primary scraped artwork.
pub fn missing_media(game: &GameRow) -> bool {
    game.cover.trim().is_empty() || game.hero.trim().is_empty()
}

/// Parses the highest player count from strings like "1", "1-2", or "4".
fn max_players(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.rsplit(['-', '–', ' ', 't', 'o']).find_map(|part| part.trim().parse::<u32>().ok())
}

/// Whether a game's genre matches a non-empty filter (case-insensitive substring).
pub fn genre_matches(game_genre: &str, filter: &str) -> bool {
    let f = filter.trim().to_lowercase();
    f.is_empty() || f == "all" || game_genre.to_lowercase().contains(&f)
}

/// Whether the sort orders by scraper metadata facts.
pub fn by_facts(sort: usize) -> bool {
    matches!(
        Sort::at(sort),
        Sort::Year
            | Sort::Rating
            | Sort::YearDesc
            | Sort::RatingAsc
            | Sort::Developer
            | Sort::DeveloperDesc
            | Sort::Publisher
            | Sort::PublisherDesc
            | Sort::Genre
            | Sort::GenreDesc
            | Sort::Players
            | Sort::PlayersAsc
    )
}

/// The sort `by` steps from `sort`, wrapping both ways.
pub fn step_sort(sort: usize, by: i32) -> usize {
    (sort as i32 + by).rem_euclid(Sort::ALL.len() as i32) as usize
}

/// Compares optional non-empty text fields keeping empty values after present ones.
fn cmp_text_field(a: &str, b: &str, desc: bool) -> std::cmp::Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => std::cmp::Ordering::Equal,
        (true, false) => std::cmp::Ordering::Greater,
        (false, true) => std::cmp::Ordering::Less,
        (false, false) => {
            let ord = a.to_lowercase().cmp(&b.to_lowercase());
            if desc { ord.reverse() } else { ord }
        }
    }
}

/// Filters and sorts a section's games according to `listing`.
pub fn shown(games: &[GameRow], section: &str, listing: &Listing) -> Vec<GameRow> {
    let words = listing.search.trim().to_lowercase();
    let genre = listing.genre.trim();
    let favourites_only = listing.favourites_only && section != FAVOURITES;
    let mut out: Vec<GameRow> = games
        .iter()
        .filter(|g| {
            (!favourites_only || g.favourite)
                && (!listing.not_played || g.played_at == 0)
                && (!listing.packaged_only || g.packaged || g.patched)
                && (!listing.patched_only || g.patched)
                && (!listing.multidisc_only || g.disc_count > 1)
                && (!listing.missing_media_only || missing_media(g))
                && listing.collection.as_ref().is_none_or(|c| c.contains(&g.path))
                && (genre.is_empty() || genre_matches(&g.genre, genre))
                && (words.is_empty() || g.title.to_lowercase().contains(&words))
        })
        .cloned()
        .collect();
    if section == RECENT && listing.sort == 0 {
        return out;
    }
    out.sort_by_cached_key(|g| g.title.to_lowercase());
    match Sort::at(listing.sort) {
        Sort::Name => {}
        Sort::NameDesc => out.sort_by(|a, b| b.title.to_lowercase().cmp(&a.title.to_lowercase())),
        Sort::LastPlayed => out.sort_by_key(|g| Reverse(g.played_at)),
        Sort::LastPlayedAsc => out.sort_by(|a, b| (a.played_at == 0, a.played_at).cmp(&(b.played_at == 0, b.played_at))),
        Sort::MostPlayed => out.sort_by_key(|g| Reverse(g.plays)),
        Sort::LeastPlayed => out.sort_by_key(|g| g.plays),
        Sort::Year => out.sort_by(|a, b| (a.year.is_empty(), &a.year).cmp(&(b.year.is_empty(), &b.year))),
        Sort::YearDesc => out.sort_by(|a, b| (a.year.is_empty(), Reverse(&a.year)).cmp(&(b.year.is_empty(), Reverse(&b.year)))),
        Sort::Rating => out.sort_by(|a, b| match (a.rating, b.rating) {
            (Some(x), Some(y)) => y.total_cmp(&x),
            (x, y) => y.is_some().cmp(&x.is_some()),
        }),
        Sort::RatingAsc => out.sort_by(|a, b| match (a.rating, b.rating) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            (x, y) => y.is_some().cmp(&x.is_some()),
        }),
        Sort::Developer => out.sort_by(|a, b| cmp_text_field(&a.developer, &b.developer, false)),
        Sort::DeveloperDesc => out.sort_by(|a, b| cmp_text_field(&a.developer, &b.developer, true)),
        Sort::Publisher => out.sort_by(|a, b| cmp_text_field(&a.publisher, &b.publisher, false)),
        Sort::PublisherDesc => out.sort_by(|a, b| cmp_text_field(&a.publisher, &b.publisher, true)),
        Sort::Genre => out.sort_by(|a, b| cmp_text_field(&a.genre, &b.genre, false)),
        Sort::GenreDesc => out.sort_by(|a, b| cmp_text_field(&a.genre, &b.genre, true)),
        Sort::Players => out.sort_by(|a, b| match (max_players(&a.players), max_players(&b.players)) {
            (Some(x), Some(y)) => y.cmp(&x),
            (x, y) => y.is_some().cmp(&x.is_some()),
        }),
        Sort::PlayersAsc => out.sort_by(|a, b| match (max_players(&a.players), max_players(&b.players)) {
            (Some(x), Some(y)) => x.cmp(&y),
            (x, y) => y.is_some().cmp(&x.is_some()),
        }),
        Sort::PlayTime => out.sort_by_key(|g| Reverse(g.play_seconds)),
        Sort::PlayTimeAsc => out.sort_by(|a, b| (a.play_seconds == 0, a.play_seconds).cmp(&(b.play_seconds == 0, b.play_seconds))),
    }
    if listing.favourites_first && section != FAVOURITES && section != RECENT && !listing.favourites_only {
        out.sort_by_key(|g| !g.favourite);
    }
    out
}

/// One choice of the Filter page as it narrows the section: its action key, label, and match count.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Choice {
    pub key: String,
    pub name: String,
    pub count: usize,
}

/// All 7 built-in library filters (omitting Favourites inside the Favourites section) followed by collections.
pub fn choices(games: &[GameRow], section: &str, collections: &[crate::list_card::Listed]) -> Vec<Choice> {
    use crate::list_card::{EVERY_GAME, FAVOURITES_ONLY, NOT_PLAYED};
    let choice = |key: &str, name: &str, count: usize| Choice { key: key.to_owned(), name: name.to_owned(), count };
    let mut out = vec![choice(EVERY_GAME, crate::words::EVERY_GAME, games.len())];
    if section != FAVOURITES {
        out.push(choice(FAVOURITES_ONLY, crate::words::FAVOURITES_FILTER, games.iter().filter(|g| g.favourite).count()));
    }
    out.push(choice(NOT_PLAYED, crate::words::NOT_PLAYED, games.iter().filter(|g| g.played_at == 0).count()));
    out.push(choice(PACKAGED, PACKAGED_LABEL, games.iter().filter(|g| g.packaged || g.patched).count()));
    out.push(choice(PATCHED, PATCHED_LABEL, games.iter().filter(|g| g.patched).count()));
    out.push(choice(MULTIDISC, MULTIDISC_LABEL, games.iter().filter(|g| g.disc_count > 1).count()));
    out.push(choice(MISSING_MEDIA, MISSING_MEDIA_LABEL, games.iter().filter(|g| missing_media(g)).count()));
    for c in collections {
        out.push(choice(&c.key, &c.name, games.iter().filter(|g| c.members.contains(&g.path)).count()));
    }
    out
}

/// Distinct genres in a section's games, headed by All genres (`key: ""`) and sorted alphabetically.
pub fn genres(games: &[GameRow]) -> Vec<Choice> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for g in games {
        let genre = g.genre.trim();
        if !genre.is_empty() {
            *counts.entry(genre.to_owned()).or_insert(0) += 1;
        }
    }
    let mut rest: Vec<Choice> = counts.into_iter().map(|(name, count)| Choice { key: name.clone(), name, count }).collect();
    rest.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name)));
    let mut out = vec![Choice { key: String::new(), name: crate::words::ALL.to_owned(), count: games.len() }];
    out.extend(rest);
    out
}

/// A sort's words with its direction, preserving any order that already includes a comma direction.
pub fn sort_line(words: &str) -> String {
    let direction = match words {
        _ if words.contains(", ") => return words.to_owned(),
        "Name" => "A to Z",
        "Last played" => "newest first",
        "Most played" => "most first",
        "Year" => "oldest first",
        "Rating" => "highest first",
        _ => return words.to_owned(),
    };
    format!("{words}, {direction}")
}

/// Chip name for built-in filters on Eclipse's Library view; collections return None.
pub fn chip_name(key: &str) -> Option<&'static str> {
    use crate::list_card::{EVERY_GAME, FAVOURITES_ONLY, NOT_PLAYED};
    match key {
        EVERY_GAME => Some(crate::words::ALL),
        FAVOURITES_ONLY => Some(crate::words::FAVOURITES_FILTER),
        NOT_PLAYED => Some(crate::words::NOT_PLAYED),
        PACKAGED => Some(PACKAGED_LABEL),
        PATCHED => Some(PATCHED_LABEL),
        MULTIDISC => Some(MULTIDISC_LABEL),
        MISSING_MEDIA => Some(MISSING_MEDIA_LABEL),
        _ => None,
    }
}

/// The words a list with nothing in it says.
pub fn empty_words(section: &str, narrowed: bool) -> &'static str {
    match section {
        _ if narrowed => crate::words::NO_GAMES_FOUND,
        RECENT => crate::words::NO_RECENT,
        FAVOURITES => crate::words::NO_FAVOURITES,
        _ => crate::words::NO_GAMES,
    }
}

/// The count beside the section's name: its games, or how many are shown when narrowed.
pub fn count_line(all: usize, shown: usize, narrowed: bool) -> String {
    let games = crate::words::games(all);
    if narrowed { format!("{} of {games}", crate::words::grouped(shown)) } else { games }
}

/// A title's letter, as Jump to reads it: its first letter in capitals, else `#`.
pub fn letter(title: &str) -> String {
    match title.chars().next() {
        Some(c) if c.is_alphabetic() => c.to_uppercase().collect(),
        _ => "#".to_owned(),
    }
}

/// Each first letter of the shown games, in order, once, with the row of its first game.
pub fn letter_rows(shown: &[GameRow]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for (row, g) in shown.iter().enumerate() {
        let l = letter(&g.title);
        if !out.iter().any(|(seen, _)| *seen == l) {
            out.push((l, row));
        }
    }
    out
}

/// First letters of shown games ordered for the A-Z rail, pinning favourite-only letters cleanly when favourites sort first.
pub fn letter_rows_for(shown: &[GameRow], section: &str, listing: &Listing) -> Vec<(String, usize)> {
    let split = listing.favourites_first
        && section != FAVOURITES
        && section != RECENT
        && !listing.favourites_only
        && shown.iter().any(|g| g.favourite)
        && shown.iter().any(|g| !g.favourite);
    if !split {
        return letter_rows(shown);
    }
    let mut out: Vec<(String, usize)> = Vec::new();
    for (row, g) in shown.iter().enumerate().filter(|(_, g)| !g.favourite) {
        let l = letter(&g.title);
        if !out.iter().any(|(seen, _)| *seen == l) {
            out.push((l, row));
        }
    }
    let mut fav_only: Vec<(String, usize)> = Vec::new();
    for (row, g) in shown.iter().enumerate().filter(|(_, g)| g.favourite) {
        let l = letter(&g.title);
        if !out.iter().any(|(seen, _)| *seen == l) && !fav_only.iter().any(|(seen, _)| *seen == l) {
            fav_only.push((l, row));
        }
    }
    fn order_key(l: &str) -> (u8, &str) {
        (if l == "#" { 0 } else { 1 }, l)
    }
    match Sort::at(listing.sort) {
        Sort::Name => {
            for (l, row) in fav_only {
                let pos = out.iter().position(|(seen, _)| order_key(seen) > order_key(&l)).unwrap_or(out.len());
                out.insert(pos, (l, row));
            }
            out
        }
        Sort::NameDesc => {
            for (l, row) in fav_only {
                let pos = out.iter().position(|(seen, _)| order_key(seen) < order_key(&l)).unwrap_or(out.len());
                out.insert(pos, (l, row));
            }
            out
        }
        _ => {
            fav_only.extend(out);
            fav_only
        }
    }
}

/// The row of the first game under the letter a step of Jump to reaches from `here`.
pub fn jump_letter(letters: &[(String, usize)], here: &str, by: i32) -> Option<usize> {
    if letters.is_empty() {
        return None;
    }
    let at = letters.iter().position(|(l, _)| l == here).unwrap_or(0) as i32;
    Some(letters[(at + by).rem_euclid(letters.len() as i32) as usize].1)
}
