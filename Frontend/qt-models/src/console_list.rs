//! Choose a console's listing by its chips and Y, read from the library's rows, nothing kept here (EmuSen_Qt.md §3.4.9).

use crate::library::LibraryRow;
use std::cmp::Ordering;

/// Which consoles are shown, in `words::CONSOLE_SHOWS`' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// Every console a core runs, those with no games among them.
    All,
    /// Those holding a game.
    WithGames,
    /// Those holding a favourite game.
    Favourites,
}

/// The order the consoles stand in, `words::CONSOLE_SORTS`' order, each maker's consoles kept together (EmuSen_Qt.md §3.4.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// The shelves' order.
    Maker,
    /// The oldest first.
    Year,
    /// By name, letters before case.
    Name,
    /// The most games first.
    Games,
}

pub const SHOWS: [Show; 3] = [Show::All, Show::WithGames, Show::Favourites];
pub const ORDERS: [Order; 4] = [Order::Maker, Order::Year, Order::Name, Order::Games];

impl Show {
    pub fn holds(self, row: &LibraryRow) -> bool {
        match self {
            Show::All => true,
            Show::WithGames => row.count > 0,
            Show::Favourites => row.favourites > 0,
        }
    }
}

impl Order {
    fn cmp(self, a: &LibraryRow, b: &LibraryRow, short: &[String]) -> Ordering {
        match self {
            Order::Maker => Ordering::Equal,
            Order::Year => a.year.cmp(&b.year),
            // By the name the plates show.
            Order::Name => plate_name(a, short).to_lowercase().cmp(&plate_name(b, short).to_lowercase()),
            Order::Games => b.count.cmp(&a.count),
        }
    }
}

/// The name a console's plate shows: its short name where its key is among `short`, else its shown name (EmuSen_Qt.md §3.4.9).
pub fn plate_name<'a>(row: &'a LibraryRow, short: &[String]) -> &'a str {
    if short.iter().any(|k| *k == row.key) { &row.name } else { row.shown_name() }
}

/// The consoles `show` holds, each maker's together, ordered within by `order`, by name as `plate_name` gives (EmuSen_Qt.md §3.4.9).
pub fn listed<'a>(consoles: &'a [LibraryRow], show: Show, order: Order, short: &[String]) -> Vec<&'a LibraryRow> {
    let shown: Vec<&LibraryRow> = consoles.iter().filter(|r| show.holds(r)).collect();
    let mut makers: Vec<&str> = Vec::new();
    let mut group = |r: &'a LibraryRow| match makers.iter().position(|m| !r.maker.is_empty() && *m == r.maker) {
        Some(g) => g,
        None => {
            makers.push(&r.maker);
            makers.len() - 1
        }
    };
    let mut placed: Vec<(usize, usize, &LibraryRow)> = shown.iter().enumerate().map(|(i, r)| (group(r), i, *r)).collect();
    placed.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| order.cmp(a.2, b.2, short)).then(a.1.cmp(&b.1)));
    placed.into_iter().map(|(_, _, r)| r).collect()
}

/// How many consoles each of `SHOWS` holds.
pub fn counts(consoles: &[LibraryRow]) -> [usize; 3] {
    SHOWS.map(|show| consoles.iter().filter(|r| show.holds(r)).count())
}

/// Which consoles are shown on Eclipse 2.0 Console Selection, in `words::CONSOLE_SHOWS_V2`' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowV2 {
    Every,
    Tv,
    Handheld,
    Bios,
}

/// Flat global sort order on Eclipse 2.0 Console Selection, in `words::CONSOLE_SORTS_V2`' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderV2 {
    Count,
    Name,
    Year,
}

pub const SHOWS_V2: [ShowV2; 4] = [ShowV2::Every, ShowV2::Tv, ShowV2::Handheld, ShowV2::Bios];
pub const ORDERS_V2: [OrderV2; 3] = [OrderV2::Count, OrderV2::Name, OrderV2::Year];

impl ShowV2 {
    pub fn holds(self, row: &LibraryRow) -> bool {
        match self {
            ShowV2::Every => true,
            ShowV2::Handheld => row.screen == crate::words::screen("Lcd"),
            ShowV2::Tv => row.screen != crate::words::screen("Lcd"),
            ShowV2::Bios => row.starts_empty,
        }
    }
}

impl OrderV2 {
    fn cmp(self, a: &LibraryRow, b: &LibraryRow, short: &[String]) -> Ordering {
        match self {
            OrderV2::Count => b.count.cmp(&a.count).then_with(|| a.shown_name().to_lowercase().cmp(&b.shown_name().to_lowercase())),
            OrderV2::Name => plate_name(a, short).to_lowercase().cmp(&plate_name(b, short).to_lowercase()),
            OrderV2::Year => a.year.cmp(&b.year).then_with(|| a.shown_name().to_lowercase().cmp(&b.shown_name().to_lowercase())),
        }
    }
}

/// Consoles `show` holds in flat global `order` without grouping by maker.
pub fn listed_v2<'a>(consoles: &'a [LibraryRow], show: ShowV2, order: OrderV2, short: &[String]) -> Vec<&'a LibraryRow> {
    let mut placed: Vec<(usize, &LibraryRow)> = consoles.iter().filter(|r| show.holds(r)).enumerate().collect();
    placed.sort_by(|a, b| order.cmp(a.1, b.1, short).then(a.0.cmp(&b.0)));
    placed.into_iter().map(|(_, r)| r).collect()
}

/// How many consoles each of `SHOWS_V2` holds.
pub fn counts_v2(consoles: &[LibraryRow]) -> [usize; 4] {
    SHOWS_V2.map(|show| consoles.iter().filter(|r| show.holds(r)).count())
}
