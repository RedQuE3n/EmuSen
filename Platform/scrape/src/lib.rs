//! `emusen-scrape`: scraping below every frontend, a component of its own beside the library and Crystal and never in
//! either (EmuSen_Backend.md D13). A handle is one media store and its `media.db`: it keeps what ScreenScraper and
//! OpenEmu's sources answered, runs the queue on the player's word alone, honours the quota, and answers where a game's
//! pictures are. Requests and answers are JSON, as `emusen_scrape_service.h` describes them; this crate decides, the platform
//! library's service table only converts. See EmuSen_Backend.md §2.4 and §30.

pub mod abi;
pub mod answer;
pub mod artwork;
pub mod client;
pub mod clock;
pub mod consoles;
pub mod credentials;
pub mod fingerprint;
mod json;
pub mod kinds;
pub mod layout;
pub mod media;
pub mod metadata;
pub mod openemu;
pub mod quota;
pub mod redact;
pub mod rules;
pub mod run;
pub mod runlog;
pub mod store;
pub mod zone;

use std::path::Path;
use clock::Clock;
use serde_json::Value;
use emusen_sqlite::{Failure, Sqlite};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

/// Why a call failed; each is one of the header's statuses, with its words, always redacted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Newer(String),
    Database(Failure),
    BadRequest(String),
    Busy(String),
    Io(String),
    NoLibrary,
    InUse(String),
}

impl Error {
    pub fn status(&self) -> i32 {
        match self {
            Error::Newer(_) => abi::NEWER_FILE,
            Error::Database(_) => abi::DATABASE,
            Error::BadRequest(_) => abi::BAD_REQUEST,
            Error::Busy(_) => abi::BUSY,
            Error::Io(_) => abi::IO,
            Error::NoLibrary => abi::NO_LIBRARY,
            Error::InUse(_) => abi::STORE_IN_USE,
        }
    }

    pub fn words(&self) -> String {
        redact::redact(&match self {
            Error::Newer(w) | Error::BadRequest(w) | Error::Busy(w) | Error::Io(w) | Error::InUse(w) => w.clone(),
            Error::Database(f) => f.message.clone(),
            Error::NoLibrary => "No games.db was named when the scraper was opened.".to_string(),
        })
    }
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        Error::Database(failure)
    }
}

/// The seams of §30.3 that tests alone reach.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Test {
    pub connect: Option<SocketAddr>,
    pub roots: Option<String>,
    pub clock: Option<i64>,
    pub offline: bool,
    /// The size above which a file is fingerprinted, lowered so a test's files can be small (§9.12).
    pub fingerprint_above: Option<u64>,
}

/// The settings a host gives at open and when Preferences closes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    pub roms: Option<String>,
    pub art: Option<String>,
    pub esde_media: Option<String>,
    pub openemu: bool,
    pub user_agent: Option<String>,
    /// Whether the developer file may be read from the machine's config directory; a test harness says no.
    pub developer_files: bool,
    /// The systems each engine runs together, by id: the runtime's fact (EmuSen_Backend.md §30.12).
    pub cores: Vec<Vec<String>>,
    /// Each packaged game's file and its package's folder, as the host's library scan found them (EmuSen_GamePackages.md §18.3).
    pub packages: Vec<(String, String)>,
    /// A handle for finding pictures alone, while no media.db exists: the store in memory, no lock taken, nothing on disk made or moved (EmuSen_Backend.md §40.5).
    pub sources_alone: bool,
    pub test: Test,
}

impl Settings {
    fn read(text: &str) -> Result<Settings, Error> {
        if text.trim().is_empty() {
            return Ok(Settings { openemu: true, developer_files: true, ..Settings::default() });
        }
        Settings::merge(Settings { openemu: true, developer_files: true, ..Settings::default() }, &json::parse(text)?)
    }

    /// The members a request names laid over what was set.
    fn merge(mut s: Settings, r: &Value) -> Result<Settings, Error> {
        if r.get("roms").is_some() {
            s.roms = json::text_or_none(r, "roms")?;
        }
        if r.get("art").is_some() {
            s.art = json::text_or_none(r, "art")?;
        }
        if r.get("esde_media").is_some() {
            s.esde_media = json::text_or_none(r, "esde_media")?;
        }
        s.openemu = json::flag(r, "openemu", s.openemu)?;
        if r.get("user_agent").is_some() {
            s.user_agent = json::text_or_none(r, "user_agent")?;
        }
        s.developer_files = json::flag(r, "developer_files", s.developer_files)?;
        s.sources_alone = json::flag(r, "sources_alone", s.sources_alone)?;
        if let Some(cores) = r.get("cores") {
            s.cores = match cores {
                Value::Array(groups) => groups
                    .iter()
                    .map(|g| match g {
                        Value::Array(ids) => ids.iter().map(|i| i.as_str().map(str::to_string).ok_or_else(|| Error::BadRequest("The request's cores holds a system that is not text.".into()))).collect(),
                        _ => Err(Error::BadRequest("The request's cores is not a list of lists.".into())),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                Value::Null => Vec::new(),
                _ => return Err(Error::BadRequest("The request's cores is not a list of lists.".into())),
            };
        }
        if let Some(p) = r.get("packages") {
            s.packages = match p {
                Value::Object(members) => members
                    .iter()
                    .map(|(k, v)| v.as_str().map(|f| (k.clone(), f.to_string())).ok_or_else(|| Error::BadRequest("The request's packages holds a folder that is not text.".into())))
                    .collect::<Result<Vec<_>, _>>()?,
                Value::Null => Vec::new(),
                _ => return Err(Error::BadRequest("The request's packages is not a map of game files to folders.".into())),
            };
        }
        if let Some(t) = r.get("test") {
            if !t.is_null() {
                let connect = json::text_or_none(t, "connect")?.map(|c| c.parse::<SocketAddr>().map_err(|_| Error::BadRequest("The request's test.connect is not an address.".into()))).transpose()?;
                s.test = Test {
                    connect,
                    roots: json::text_or_none(t, "roots")?,
                    clock: json::integer_or_none(t, "clock")?,
                    offline: json::flag(t, "offline", false)?,
                    fingerprint_above: json::integer_or_none(t, "fingerprint_above")?.map(|v| v.max(0) as u64),
                };
            }
        }
        Ok(s)
    }

    /// The package a library file is the game of, as the host's scan found it; none for a file no package claims.
    pub fn package_of(&self, rom: &str) -> Option<&str> {
        self.packages.iter().rev().find(|(game, _)| game == rom).map(|(_, folder)| folder.as_str())
    }

    /// The game's folder below its console's, by the ROM folder the settings name.
    pub fn folder_of(&self, rom: &str) -> String {
        emusen_galaxia::game_folders::of(self.roms.as_deref(), rom)
    }

    /// The folder the media store names a game's art under: a packaged game's is its library file's own, whatever folder the list shows it in.
    pub fn store_folder(&self, file: &str, folder_path: &str, folder: bool) -> String {
        if !folder && self.package_of(file).is_some() { self.folder_of(file) } else { folder_path.to_string() }
    }
}

/// One media store, its `media.db`, its quota and the SQLite and games.db it was opened with.
pub struct Scraper {
    pub(crate) inner: Arc<ScraperInner>,
}

/// Shared state held by `Scraper` and its worker threads so moving `Scraper` never invalidates threads.
pub(crate) struct ScraperInner {
    store: Mutex<store::Store>,
    pub(crate) clock: Clock,
    pub(crate) quota: quota::Manager,
    settings: RwLock<Settings>,
    embedded: Vec<u8>,
    pub(crate) sqlite: Arc<Sqlite>,
    library: Option<Arc<emusen_library::Library>>,
    pub(crate) runs: run::Runs,
    pub(crate) background: fingerprint::Background,
    art: RwLock<artwork::Index>,
    root: String,
    /// The store held alone across processes, let go after everything above has closed (EmuSen_LibraryTools.md §8.8).
    _held: Option<emusen_galaxia::medium_lock::MediumLock>,
}

impl Drop for Scraper {
    fn drop(&mut self) {
        self.inner.stop_workers();
        self.inner.stop_failover();
        self.inner.stop_background();
    }
}

impl Scraper {
    /// Opens the store at `root` with the SQLite given and, when given, the games.db library it shares with its opener.
    pub fn open(sqlite: Arc<Sqlite>, root: &str, library: Option<Arc<emusen_library::Library>>, embedded: &[u8], settings: &str) -> Result<Scraper, Error> {
        let settings = Settings::read(settings)?;
        let clock = match settings.test.clock {
            Some(start) => Clock::test(start),
            None => Clock::System,
        };
        let alone = settings.sources_alone;
        let held = if alone { None } else { Some(Scraper::hold(root)?) };
        let store = if alone { store::Store::in_memory(sqlite.clone(), root)? } else { store::Store::open(sqlite.clone(), root)? };
        let quota = quota::Manager::new(&store, &clock)?;
        let art = artwork::Index::scan(settings.art.as_deref(), &consoles::cores(&settings.cores));
        let inner = Arc::new(ScraperInner {
            store: Mutex::new(store),
            clock,
            quota,
            settings: RwLock::new(settings),
            embedded: embedded.to_vec(),
            sqlite,
            library,
            runs: run::Runs::default(),
            background: fingerprint::Background::default(),
            art: RwLock::new(art),
            root: root.to_string(),
            _held: held,
        });
        if !alone {
            inner.put_in_folders()?;
        }
        Ok(Scraper { inner })
    }

    /// The store's lock, or why another holds it.
    fn hold(root: &str) -> Result<emusen_galaxia::medium_lock::MediumLock, Error> {
        let db = Path::new(root).join(store::FILE_NAME).to_string_lossy().into_owned();
        emusen_galaxia::medium_lock::try_take(&db, "EmuSen's scraper in this program", false).ok_or_else(|| {
            let who = emusen_galaxia::medium_lock::holder_of(&db).unwrap_or_else(|| "another program".into());
            Error::InUse(format!("The media store {root} is in use by {who}: one scraper holds it at a time, so that the account's quota is counted once. Close the other (EmuSen, or a shell running scrape) and try again."))
        })
    }

    pub fn root(&self) -> String {
        self.inner.root()
    }

    /// The SQLite the host lent, for a host's own database beside the store.
    pub fn sqlite(&self) -> Arc<Sqlite> {
        self.inner.sqlite()
    }

    /// The failover's own folder, apart from the player's art: `<store>/openemu/<console>/`.
    pub fn openemu_root(&self) -> String {
        self.inner.openemu_root()
    }

    pub fn art(&self) -> std::sync::RwLockReadGuard<'_, artwork::Index> {
        self.inner.art()
    }

    pub fn settings(&self) -> Settings {
        self.inner.settings()
    }

    pub fn library(&self) -> Result<&emusen_library::Library, Error> {
        self.inner.library()
    }

    pub fn developer(&self) -> Option<credentials::Developer> {
        self.inner.developer()
    }

    /// The service's `get` request and answer.
    pub fn get_request(&self, request: &str) -> Result<String, Error> {
        reads::get(&self.inner, &json::parse(request)?)
    }

    /// The service's `change` request and answer.
    pub fn change_request(&self, request: &str) -> Result<String, Error> {
        changes::change(&self.inner, &json::parse(request)?)
    }

    pub fn locate(&self, esde_system: &str, game: &media::Game, media_type: &str) -> Result<Option<(media::Source, String)>, Error> {
        self.inner.locate(esde_system, game, media_type)
    }

    pub fn found(&self, esde_system: &str, game: &media::Game, media_type: &str, choices: bool) -> Result<Option<media::Found>, Error> {
        self.inner.found(esde_system, game, media_type, choices)
    }

    pub fn present(&self, system: &str, games: &[(String, String, bool)]) -> Result<Vec<String>, Error> {
        self.inner.present(system, games)
    }

    pub fn stamp(&self, system: &str, choice: &str) -> String {
        self.inner.stamp(system, choice)
    }

    pub fn start_request(&self, request: &str) -> Result<usize, Error> {
        self.inner.start_request(request)
    }

    pub fn progress_request(&self, request: &str) -> Result<String, Error> {
        self.inner.progress_request(request)
    }

    pub fn wait(&self, serial: u64, timeout_ms: u32) -> u64 {
        self.inner.wait(serial, timeout_ms)
    }

    pub fn is_running(&self) -> bool {
        self.inner.is_running()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(&self, games: &[(String, String)], priority: store::Priority, one: bool, resume: bool, pick: Option<i64>, enabled: bool, choices: run::Choices) -> Result<usize, Error> {
        self.inner.start(games, priority, one, resume, pick, enabled, choices)
    }

    pub fn pause(&self, paused: bool) -> bool {
        self.inner.pause(paused)
    }

    pub fn cancel(&self) -> bool {
        self.inner.cancel()
    }

    pub fn set_playing(&self, playing: bool) {
        self.inner.set_playing(playing)
    }
}

impl ScraperInner {
    pub(crate) fn store(&self) -> MutexGuard<'_, store::Store> {
        self.store.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn root(&self) -> String {
        self.root.clone()
    }

    pub(crate) fn sqlite(&self) -> Arc<Sqlite> {
        self.sqlite.clone()
    }

    pub(crate) fn openemu_root(&self) -> String {
        Path::new(&self.root).join("openemu").to_string_lossy().into_owned()
    }

    pub(crate) fn art(&self) -> std::sync::RwLockReadGuard<'_, artwork::Index> {
        self.art.read().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn add_art(&self, console: Option<String>, stem: &str, file: &str) {
        self.art.write().unwrap_or_else(|p| p.into_inner()).add(console, stem, file);
    }

    pub(crate) fn settings(&self) -> Settings {
        self.settings.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// The size above which a file is fingerprinted: 1 GB, or a test's own.
    pub(crate) fn fingerprint_above(&self) -> u64 {
        self.settings.read().unwrap_or_else(|p| p.into_inner()).test.fingerprint_above.unwrap_or(fingerprint::ABOVE)
    }

    pub(crate) fn library(&self) -> Result<&emusen_library::Library, Error> {
        self.library.as_deref().ok_or(Error::NoLibrary)
    }

    /// The store's one layout step, taken once the settings name the ROM folder that names each game's folder.
    fn put_in_folders(&self) -> Result<usize, Error> {
        let settings = self.settings();
        if settings.sources_alone || settings.roms.as_deref().is_none_or(|r| r.trim().is_empty()) {
            return Ok(0);
        }
        let store = self.store();
        layout::put_in_folders(&store, &|p| settings.folder_of(p), self.clock.now())
    }

    pub(crate) fn developer(&self) -> Option<credentials::Developer> {
        let embedded = (!self.embedded.is_empty()).then_some(self.embedded.as_slice());
        credentials::developer(self.settings().developer_files, embedded)
    }

    pub(crate) fn apply_settings(&self, r: &Value) -> Result<(), Error> {
        let current = self.settings();
        let mut merged = Settings::merge(current.clone(), r)?;
        merged.sources_alone = current.sources_alone;
        let art = artwork::Index::scan(merged.art.as_deref(), &consoles::cores(&merged.cores));
        *self.settings.write().unwrap_or_else(|p| p.into_inner()) = merged;
        *self.art.write().unwrap_or_else(|p| p.into_inner()) = art;
        self.quota.settings_changed();
        self.put_in_folders()?;
        Ok(())
    }
}

mod changes;
mod reads;
mod requests;
