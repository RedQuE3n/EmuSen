//! A game's page as plain Rust (EmuSen_Qt.md §7.8; EmuSen_Interface.md §2.5, §4 screen 3): its facts, its actions, its five sections and what each press does, over one read of the game a source answers. No Qt; the bridge, `game_page_model.rs`, only puts it on Qt. The media viewer is ES-DE's (`emusen_esde::scene::Viewer`) over the page's media; Scrape This Game runs the scraper over the game; Edit Details is a deeper page of the game's edits; Cheats is a deeper page of Options, the game's own cheat list, each a switch saved to its file (cheats.rs). Display crop is a deeper page of Options stepping the game's own crop through Settings' overscan choices, stored in games.db; Package is one showing the game's package and running the library tool's job that makes or checks it. Cover art is a deeper page of Details choosing which of the game's own pictures is its cover, as the media viewer's Set as cover does; the choice is the scraper's `cover` (EmuSen_Backend.md §30.6). Open Folder is the program's folder action.

use crate::question::Question;
use emusen_kit_core::input::UiButton;
use emusen_platform_client::library::GameFile;
use crate::words::BETWEEN;
use crate::display::Crop;
use crate::tools::jobs::Run;

/// Action id passed for Eclipse's Resume pill so activating or focusing it on any tab loads the resume point.
pub const RESUME_ACTION: i32 = -2;

/// What the page reads of one game and asks of the back end; the client crates or a test's fake answer.
pub trait GamePageSource: Send + Sync {
    /// Everything the page shows of the game, as the scan found its file, read afresh.
    fn read(&self, game: &GameFile) -> Result<Read, String>;
    /// One change, saved at once.
    fn change(&self, game: &GameFile, change: &Change) -> Result<(), String>;
    /// The file a state was saved from where its contents are not the game's, as the runtime recorded the state; none where they are the same or either is not known (Mistress's `SameGameOrConfirmedAsync`).
    fn other_copy(&self, _game: &GameFile, _state: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
    /// A job of the platform library's tools started from its request, its events drained as it runs.
    fn start_job(&self, _request: &serde_json::Value) -> Result<Box<dyn crate::tools::cores::backend::Job + Send>, String> {
        Err("no tool jobs here".into())
    }
}

/// A change the page makes to the game's records.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The heart turned on or off.
    Favourite,
    /// The engine the game runs on; none is the console's own.
    Engine(Option<String>),
    /// The controller profile the game starts with; none is the console's.
    Profile(Option<String>),
    /// The television standard the game's picture is drawn for; none follows the game.
    Standard(Option<String>),
    /// A saved state deleted, by its file, with its picture and its record.
    DeleteState(String),
    /// The game hidden from every library view; its file is not touched.
    Hide,
    /// One of the game's details edited, by its field; none goes back to what was scraped.
    Edit(&'static str, Option<String>),
    /// The game's cheat at that place of its list switched on or off.
    Cheat(usize, bool),
    /// The game's master cheats switch toggled on or off.
    CheatsMaster(bool),
    /// The game's own crop; none follows the console's overscan.
    Crop(Option<Crop>),
    /// One of the game's own pictures, by its media type, made its cover; none puts back the cover found.
    Cover(Option<String>),
    /// The game's scraped record and store pictures cleared, keeping the player's own edits (R-20261116-32).
    ClearScraped,
    /// One of the player's own screenshots deleted from disk (R-20261116-35).
    DeleteMedia(String),
}

/// What the player is told when a change could not be made, and why (EmuSen_Qt.md §7.9).
pub fn change_failed(change: &Change, why: &str) -> String {
    let what = match change {
        Change::Favourite => "The favourite could not be changed",
        Change::Engine(_) => "The game's engine could not be stored",
        Change::Profile(_) => "The game's controller profile could not be stored",
        Change::Standard(_) => "The game's television standard could not be stored",
        Change::DeleteState(_) => "The state could not be deleted",
        Change::Hide => "The game could not be hidden",
        Change::Edit(..) => "The game's details could not be stored",
        Change::Cheat(..) => "The cheat was not switched",
        Change::CheatsMaster(_) => "The master cheat switch was not saved",
        Change::Crop(_) => "The game's crop could not be stored",
        Change::Cover(_) => "The game's cover could not be chosen",
        Change::ClearScraped => "Scraped data could not be cleared",
        Change::DeleteMedia(_) => "The screenshot could not be deleted",
    };
    format!("{what}: {why}")
}

/// One value of a stepped row: what is stored, none for the default, and its words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub value: Option<String>,
    pub text: String,
}

/// A saved state's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Number(u32),
    /// The state kept where the player left off.
    Auto,
}

/// One saved state: its file, its place, its picture (empty for none) and when it was saved, in seconds since 1970.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub path: String,
    pub slot: Slot,
    pub picture: String,
    pub when: i64,
}

/// What a picture or clip of the game is (player screenshot plus all 11 Pilot media kinds).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    /// The player's own screenshot, taken while playing.
    Taken,
    Cover,
    BackCover,
    Box3D,
    Marquee,
    Screenshot,
    TitleScreen,
    Miximage,
    PhysicalMedia,
    Fanart,
    Clip,
    /// The game's PDF manual.
    Manual,
}

/// Optional per-cheat metadata shown in Eclipse's Cheats aside (codec, code, effect, conflict).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheatMeta {
    pub codec: String,
    pub code: String,
    pub effect: String,
    pub not_with: String,
}

/// One picture or clip of the game, the player's own or the scraper's, by its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Media {
    pub path: String,
    pub kind: MediaKind,
}

/// One read of the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    pub title: String,
    /// The console's name, as the facts begin.
    pub console: String,
    pub year: String,
    pub developer: String,
    pub publisher: String,
    pub description: String,
    pub played_seconds: i64,
    /// When it was last played, in seconds since 1970; none for never.
    pub last_played: Option<i64>,
    pub favourite: bool,
    /// The console's box, its width per unit of its height.
    pub cover_aspect: f64,
    /// Pictures and the clip as files; empty for none.
    pub cover: String,
    pub hero: String,
    pub screenshot: String,
    pub clip: String,
    /// The share of full the clip's sound plays at: the player's Volume (R-20261111-100).
    pub clip_volume: f64,
    /// The saved states, the most recent first.
    pub states: Vec<State>,
    pub media: Vec<Media>,
    /// The engines the game may run on, the console's own first (its value none); empty where none runs the console.
    pub engines: Vec<Choice>,
    pub engine: Option<String>,
    /// The console's controller profiles, the console's first; none where it has only one, so the row is left out.
    pub profiles: Option<Vec<Choice>>,
    pub profile: Option<String>,
    /// The game's own cheats, in its list's order; none where it has no list or an empty one.
    pub cheats: Vec<crate::cheats::Switch>,
    /// The game's crop and what it may be; none where its console has no overscan to crop.
    pub crop: Option<CropOffer>,
    /// The television standards, the game's own first (its value none); none where its console drove no television.
    pub standards: Option<Vec<Choice>>,
    pub standard: Option<String>,
    /// The game's package, and the patches layered on it.
    pub package: Package,
    pub layers: usize,
    /// The library tool's job for this game's package: making one where it has none, else checking it; none where neither can run (a game outside the library folder).
    pub package_job: Option<PackageJob>,
    /// Whether a scrape run is going, which Scrape This Game waits for.
    pub scraping: bool,
    /// The details Edit Details offers, in its order.
    pub details: Vec<Detail>,
    /// Cover art's cards: a cover borrowed from another game while it is shown, the cover found where one is, then each of the game's own pictures that can be its cover; empty where there is none of them or no pictures are looked for.
    pub covers: Vec<CoverCard>,
    /// Why Cover art has no cards where its pictures could not be looked for: the words of what failed.
    pub covers_unread: Option<String>,
    /// What the game shows as its cover.
    pub cover_in_use: CoverChoice,
    /// All 17 editable metadata fields for Eclipse's Edit Details (R-20261116-32).
    pub all_details: Vec<Detail>,
    /// File modified time and pixel size parallel to `media`, for Media Viewer captions (R-20261116-35).
    pub media_info: Vec<MediaInfo>,
    /// Console name of the borrowed cover's source game when a borrowed cover is shown.
    pub borrowed_console: Option<String>,
    /// The game's ES-DE system id for scraper search and forget requests.
    pub esde_system: String,
    /// ROM file identity, multi-disc, execution face, shader, package and cheats metadata for Eclipse 2.0.
    pub rom_path: String,
    pub rom_crc32: String,
    pub rom_size: u64,
    pub chd_verified: bool,
    pub collections: Vec<String>,
    pub disc_count: usize,
    pub active_disc: usize,
    pub execution_faces: Vec<Choice>,
    pub execution_face: Option<String>,
    pub active_shader: String,
    pub package_identity: String,
    pub save_isolation: String,
    pub nomultiscrape: bool,
    pub cheats_master: bool,
    pub cheat_meta: Vec<CheatMeta>,
}

/// File date and pixel dimensions of one media item, for Eclipse's Media Viewer caption (R-20261116-35).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MediaInfo {
    pub when: Option<i64>,
    pub width: u32,
    pub height: u32,
}

/// What a card of Cover art stands for (decided 2026-11-14, R-20261114-10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CoverChoice {
    /// Another game's cover, by that game's file: a card while the game shows it, on which A changes nothing.
    Borrowed(String),
    /// The cover found for the game.
    #[default]
    Found,
    /// One of the game's own pictures, by its media type.
    Own(String),
}

/// One card of Cover art: what it stands for, its words and its picture's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverCard {
    pub choice: CoverChoice,
    pub text: String,
    pub picture: String,
}

/// One detail of the game as Edit Details shows it: its field, its value, and whether the player's edit holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Detail {
    pub field: &'static str,
    pub value: String,
    pub edited: bool,
}

/// Settings' overscan choices for a console as a game's own crop may take them, and the game's crop.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CropOffer {
    /// Settings' row's words for it.
    pub label: String,
    /// Each choice that hides a fixed part: its words and what it hides.
    pub choices: Vec<(String, Crop)>,
    /// The words for a crop of the player's own, which no choice names.
    pub custom: String,
    /// The game's own crop; none for the console's.
    pub own: Option<Crop>,
    /// The most a crop may hide at an edge, a share of the picture, by Serenity's catalogue.
    pub most: f64,
}

/// The words for the console's overscan, where the game has no crop of its own.
pub const CONSOLES: &str = "Console's";

impl CropOffer {
    /// Whether the crop is the player's own: chosen as such (`chosen`), or one no choice names.
    pub fn is_custom(&self, chosen: bool) -> bool {
        chosen || self.own.is_some_and(|own| !self.choices.iter().any(|(_, c)| c.near(&own)))
    }

    /// The crop's words: the console's, a choice's, or the player's own.
    pub fn words(&self, chosen: bool) -> String {
        match &self.own {
            _ if self.is_custom(chosen) => self.custom.clone(),
            None => CONSOLES.into(),
            Some(own) => self.choices.iter().find(|(_, c)| c.near(own)).map_or_else(|| self.custom.clone(), |(w, _)| w.clone()),
        }
    }

    /// One step on from the crop, round: the console's, each choice, then a crop of the player's own, which starts from the crop shown; and whether that last is where it landed.
    pub fn stepped(&self, by: i32, chosen: bool) -> (Option<Crop>, bool) {
        let n = self.choices.len() as i32 + 2;
        let at = match &self.own {
            _ if self.is_custom(chosen) => n - 1,
            None => 0,
            Some(own) => self.choices.iter().position(|(_, c)| c.near(own)).map_or(n - 1, |i| i as i32 + 1),
        };
        match (at + by.signum()).rem_euclid(n) {
            0 => (None, false),
            next if next == n - 1 => (Some(self.own.unwrap_or_default()), true),
            next => (Some(self.choices[next as usize - 1].1), false),
        }
    }

    /// The crop with one edge a step on, in the catalogue's bounds.
    pub fn edge_stepped(&self, edge: crate::display::Edge, by: i32) -> Crop {
        let mut crop = self.own.unwrap_or_default();
        let percent = *edge.of(&mut crop) * 100.0;
        *edge.of(&mut crop) = crate::display::edge_stepped(self.most, percent, by) / 100.0;
        crop
    }
}

/// The library tool's job for a game's package: its key (`make` or `check`) and its request.
#[derive(Clone, Debug, PartialEq)]
pub struct PackageJob {
    pub key: &'static str,
    pub request: serde_json::Value,
}

pub const MAKE: &str = "make";
pub const CHECK: &str = "check";

/// What the game's package is (Mistress's `IGamePageHost.Package`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Package {
    #[default]
    None,
    /// Linked to the game where it is in the library.
    Linked,
    /// The game kept in the package.
    SelfContained,
    /// A package claims the game, but the game's file is not as it recorded, so the game plays as a plain one.
    Changed,
}

/// The standards' row's values: the game's own, then each standard by its name, the value in capitals ("ntsc", NTSC).
pub fn standard_choices(values: &[String]) -> Vec<Choice> {
    std::iter::once(Choice { value: None, text: "The game's".into() })
        .chain(values.iter().map(|v| Choice { value: Some(v.clone()), text: v.to_uppercase() }))
        .collect()
}

/// The package row's words: its mode, and its layers where it has any.
pub fn package_words(package: Package, layers: usize) -> String {
    let mode = match package {
        Package::None => return "Not a package".into(),
        Package::Linked => "Linked",
        Package::SelfContained => "Self-contained",
        Package::Changed => "Changed: plays as a plain game",
    };
    match layers {
        0 => mode.into(),
        1 => format!("{mode} {BETWEEN} 1 layer"),
        n => format!("{mode} {BETWEEN} {n} layers"),
    }
}

/// Asked before a state saved from another copy of the game is loaded into it (Mistress's `SameGameOrConfirmedAsync`).
pub fn other_copy_question(saved_from: &str, file: &str) -> Question {
    let sentence = format!(
        "This state was saved from {saved_from}, whose contents are not those of {file}. A state loaded into another version of a game can crash it. Load it anyway?"
    );
    let mut q = crate::question::confirm("A Different Copy of the Game", &[sentence.as_str()]);
    q.choices = vec!["Cancel".into(), "Load Anyway".into()];
    q
}

/// The page's five sections, in the strip's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Overview,
    States,
    Options,
    Media,
    Details,
}

pub const SECTIONS: [Section; 5] = [Section::Overview, Section::States, Section::Options, Section::Media, Section::Details];

impl Section {
    pub fn name(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::States => "States",
            Section::Options => "Options",
            Section::Media => "Media",
            Section::Details => "Details",
        }
    }
}

/// The actions' keys.
pub const PLAY: &str = "play";
pub const RESUME: &str = "resume";
pub const FAVOURITE: &str = "favourite";

/// The rows' keys.
pub const CHEATS: &str = "cheats";
/// A cheat on Cheats' page.
pub const CHEAT: &str = "cheat";
pub const PACKAGE: &str = "package";
pub const CROP: &str = "crop";
/// Display crop's row: the game's crop stepped.
pub const OVERSCAN: &str = "overscan";
/// Package's rows: what the package is, and its job.
pub const PACKAGED: &str = "packaged";
pub const JOB: &str = "job";
pub const SCRAPE: &str = "scrape";
pub const EDIT: &str = "edit";
pub const COVER: &str = "cover";
/// Cover art's row, and its page's title.
pub const COVER_ART: &str = "Cover Art";
/// A card on Cover art's page, by its place.
pub const COVER_CARD: &str = "coverCard";
/// The card that clears the cover chosen where no cover was found for the game (R-20261114-28).
pub const COVER_NONE: &str = "None";
pub const FOLDER: &str = "folder";
pub const HIDE: &str = "hide";
pub const STANDARD: &str = "standard";
pub const FACE: &str = "face";
pub const SHADER: &str = "shader";
pub const DISC: &str = "disc";
pub const EXCLUDE_SCRAPER: &str = "nomultiscrape";
pub const FILE_IDENTITY: &str = "file_identity";
pub const CHEATS_MASTER: &str = "cheats_master";
pub const CHEATS_SUITE: &str = "cheats_suite";
pub const PKG_SOURCE: &str = "pkg_source";
pub const PKG_CHECKSUM: &str = "pkg_checksum";
pub const PKG_IDENTITY: &str = "pkg_identity";
pub const PKG_ISOLATION: &str = "pkg_isolation";
pub const PKG_LAYERS: &str = "pkg_layers";
pub const PKG_EXPORT: &str = "pkg_export";

/// The fields Edit Details offers, the scraper's names for them (its `metadata.rs` FIELDS), and their words.
pub const DETAILS: [(&str, &str); 7] = [
    (crate::edits::NAME, "Name"),
    ("description", "Description"),
    ("releasedate", "Release date"),
    ("developer", "Developer"),
    ("publisher", "Publisher"),
    ("genre", "Genre"),
    ("players", "Players"),
];

/// Where an item stands among its list: "2 of 8".
pub fn place(index: usize, count: usize) -> String {
    format!("{} of {count}", index + 1)
}

/// What A on Cover art's row says where its pictures could not be looked for, before why.
pub const COVER_UNREAD: &str = "Cover art could not be opened";

/// Cover art's mark on the card in use, as EmuSen_Interface.md §18.2 words it.
pub const SHOWN: &str = "In use";

pub const NO_DESCRIPTION: &str = "No description yet. Details ▸ Scrape This Game fetches one, and Edit Details writes one.";

/// The pad buttons whose glyphs lead Play and Favourite: A, and Y as the help bar's heart is.
pub(super) const SOUTH: i32 = UiButton::Accept as i32;
pub(super) const NORTH: i32 = UiButton::Search as i32;

/// An action as the page frame draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub key: &'static str,
    pub label: &'static str,
    pub value: String,
    /// The pad button whose glyph leads it; below zero for none.
    pub button: i32,
    pub filled: bool,
    /// Whether Left and Right step its value, and which way it can step from where it stands.
    pub stepped: bool,
    pub step_left: bool,
    pub step_right: bool,
}

/// A tile: a state, an empty slot or a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub key: String,
    pub label: String,
    pub line: String,
    pub picture: String,
    /// The state Resume would load.
    pub marked: bool,
}

/// A row: its words, whether Left and Right step it, and whether A opens a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub key: &'static str,
    pub label: String,
    pub value: String,
    pub steps: bool,
    pub opens: bool,
    pub sentence: &'static str,
}

/// What the chosen section shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    /// The Overview: the description and a picture.
    Text { words: String, picture: String },
    Tiles(Vec<Tile>),
    Rows(Vec<Row>),
}

/// What a press asks of the program, past the page's own redraw.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Nothing,
    /// Saved through the source; the page is read again.
    Changed(Change),
    /// The game started, from a state's file where one is named.
    Play(Option<String>),
    /// Edit Details opened, Details' deeper page.
    Edit,
    /// Cheats opened, Options' deeper page.
    Cheats,
    /// Display crop opened, Options' deeper page.
    Crop,
    /// Package opened, Options' deeper page.
    Package,
    /// Cover art opened, Details' deeper page.
    CoverArt,
    /// Words the page says, as it says a failure.
    Said(String),
    /// The package's job started from its request.
    Job(PackageJob),
    /// The package's job running asked to stop.
    StopJob,
    /// The media viewer opened on the Media section's tile at this index.
    View(usize),
    /// A scrape of the game started.
    Scrape,
    /// The run going asked first whether to stop it; Yes stops it.
    Stop(Question),
    /// Words typed for a detail: its field, the question's title, and the words it starts from.
    Type { field: &'static str, title: String, start: String },
    /// The folder holding the game's file, shown in the system's file manager.
    OpenFolder,
    /// A named program tool or action key handed to the screens shell (e.g. shaders, all_cheats).
    OpenTool(&'static str),
    /// A question first; the change is made when its second answer, Yes, is chosen.
    Ask(Question, Change),
}

/// The page over one read: the section shown and the state Resume stands on.
#[derive(Clone, Debug, Default)]
pub struct GamePage {
    pub read: Read,
    pub section: usize,
    resume_at: usize,
    /// Now, in seconds since 1970, for how long ago things were.
    pub now: i64,
    /// Whether Details shows Edit Details, its deeper page.
    pub editing: bool,
    /// Whether Options shows Cheats, its deeper page.
    pub cheating: bool,
    /// Whether Options shows Display crop or Package, its deeper pages.
    pub cropping: bool,
    /// Whether Display crop's row was stepped to a crop of the player's own, whose edges follow it.
    pub custom: bool,
    pub packaging: bool,
    /// Whether Details shows Cover art, its deeper page.
    pub covering: bool,
    /// Whether Details shows Scrape This Game's match picker dialog (R-20261116-34).
    pub scraping_pick: bool,
    /// Current state of the Scrape This Game search dialog.
    pub scrape_status: ScrapeStatus,
    /// Last search text sent by Scrape This Game.
    pub scrape_query: String,
    /// The package's job: its key, whether it is running, and what it has said; none before one started.
    pub job: Option<(&'static str, bool, Run)>,
    /// Whether Eclipse-only Details rows (Exclude from Multi-Scraper, File Identity) are included in `content()`.
    pub eclipse: bool,
    /// This page's scrape: whether it is going, and what it last said; none before one started.
    pub run: Option<(bool, String)>,
}

/// One candidate match returned by ScreenScraper's `search` for Scrape This Game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScrapeMatch {
    pub pick: i64,
    pub label: String,
}

/// State of the Scrape This Game match picker dialog.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ScrapeStatus {
    #[default]
    Searching,
    Found(Vec<ScrapeMatch>),
    Empty,
    Failed(String),
}

/// A deeper page of the game page that a theme may draw (`ThemeScreen.pageSubpages`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subpage {
    None,
    Package,
    Edit,
    Cover,
    Scrape,
    Viewer,
    Crop,
}

impl Subpage {
    pub fn flag(self) -> i32 {
        match self {
            Subpage::None => 0,
            Subpage::Package => 1 << 1,
            Subpage::Edit => 1 << 2,
            Subpage::Cover => 1 << 3,
            Subpage::Scrape => 1 << 4,
            Subpage::Viewer => 1 << 5,
            Subpage::Crop => 1 << 6,
        }
    }
}

/// The page's tabs as Eclipse's board draws them (EclipseGame:55-62, R-20261116-29).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Overview,
    States,
    Media,
    Details,
    Options,
    Cheats,
}

/// The board's six, in its order.
pub const TABS: [Tab; 6] = [Tab::Overview, Tab::States, Tab::Media, Tab::Details, Tab::Options, Tab::Cheats];

impl Tab {
    /// The tab's flag, by which a theme's screen names the tabs it draws: one bit at its place in `TABS`, as theme-qt's `Page.PageSection` numbers it (EmuSen_Qt.md §3.2, `ThemeScreen.pageSections`).
    pub fn flag(self) -> i32 {
        1 << TABS.iter().position(|t| *t == self).unwrap_or(0)
    }

    pub fn name(self) -> &'static str {
        if self == Tab::Cheats { CHEATS_WORD } else { self.section().name() }
    }

    /// The program's section the tab opens; Cheats is Options' deeper page.
    pub fn section(self) -> Section {
        match self {
            Tab::Overview => Section::Overview,
            Tab::States => Section::States,
            Tab::Media => Section::Media,
            Tab::Details => Section::Details,
            Tab::Options | Tab::Cheats => Section::Options,
        }
    }
}

/// One of Eclipse's state cards (EclipseGame:64-83): a state, or the one empty slot, which is not pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub key: String,
    pub label: String,
    pub line: String,
    pub picture: String,
    /// The state Resume would load, and the badge's words on it, `RESUMES_HERE`.
    pub marked: bool,
    pub badge: String,
    /// The state's tile among the States section's content, which the page's calls take; none for the empty card.
    pub row: Option<usize>,
}

/// A row of Eclipse's Details, Options, Cheats or deeper pages, with aside hint and content index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardRow {
    pub key: String,
    pub label: String,
    pub value: String,
    pub steps: bool,
    pub opens: bool,
    pub is_switch: bool,
    pub switch_on: bool,
    pub editable: bool,
    pub separated: bool,
    pub sentence: &'static str,
    pub row: usize,
}

mod eclipse_board;
mod metadata;
mod sections;

pub use metadata::{
    ago, controller_stepped, controller_words, cover_words, delete_when, format_bytes, format_date_long,
    format_release_date, format_scrape_match, kind_word, media_word, parse_scrape_matches, played, rating_stepped,
    rating_words, run_words, short_when, state_when, Day, EditKind, ALL_DETAILS, CHEATS_SENTENCE, CHEATS_WORD,
    CLEAR_SCRAPED, CLEAR_SCRAPED_LABEL, CONTROLLERS, CROP_TITLE, CROP_TOGGLE_SUBTITLE, EDIT_TITLE, EMPTY_CARD,
    EMPTY_SLOT, HEART_OFF, HEART_ON, NEVER_PLAYED, NO_MEDIA, NO_STATES, PACKAGE_SUBTITLE, PACKAGE_TITLE,
    RESUMES_HERE, SCRAPE_CHECKSUMS, SCRAPE_CHECKSUMS_LABEL, SCRAPE_EMPTY, SCRAPE_INTRO, SCRAPE_NO, SCRAPE_NO_LABEL,
    SCRAPE_OTHER, SCRAPE_OTHER_LABEL, SCRAPE_QUERY, SCRAPE_SEARCHING, SCRAPE_TITLE,
};
