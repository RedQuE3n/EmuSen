//! The Themes tab's facts as plain data (EmuSen_Qt.md §3.8): every theme in Galaxia's themes store as a row, the reference
//! first; the stored id resolved to a folder; a package's check, run by `theme-check` or `esde-check`'s measure; the ES-DE
//! theme the library is drawn with, and its choices as capabilities.xml declares them. No Qt: `themes_model.rs` puts it on Qt.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::esde_shelves::{self, theme_key, CHOICES, STYLE, STYLE_OWN, STYLE_THEME, THEME};
use crate::zip_extract::{extract_zip_atomic, ExtractOptions};
use emusen_esde::check as esde;
use emusen_esde::loader::capabilities::{self, Capabilities, BUILT_IN_TRANSITIONS, FONT_SIZE_ORDER};
use emusen_theme_check::loaded;
use serde_json::Value;

/// Live ES-DE community theme catalog JSON URL.
pub const CATALOG_URL: &str = "https://raw.githubusercontent.com/RedQuE3n/emusen-themes/main/themes.json";
pub const MAX_THEME_ARCHIVE_ENTRIES: usize = 25_000;
pub const MAX_THEME_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;

static EXTRACT_SEQ: AtomicU64 = AtomicU64::new(0);

/// The themes compiled into the program's resources, by id, the reference first (`qt-app/themes.qrc`, EmuSen_Qt.md §3.4.7).
pub const BUILT_IN: [&str; 2] = ["emusen", "eclipse"];

/// The reference theme's id: the first built-in, drawing every screen a chosen theme does not.
pub const REFERENCE: &str = BUILT_IN[0];

/// Where the program's resources hold the built-in themes, a folder each by its id.
pub const BUILT_IN_ROOT: &str = "qrc:/emusen/themes/";

/// A built-in theme's folder in the resources, as the theme host loads it.
pub fn built_in_folder(id: &str) -> String {
    format!("{BUILT_IN_ROOT}{id}/")
}

/// Whether an id names a theme compiled into the program.
pub fn is_built_in(id: &str) -> bool {
    BUILT_IN.contains(&id)
}

/// The setting that holds the chosen theme's id (EmuSen_Config_Reference.md §7.3).
pub const SETTING: &str = "EmuSenTheme";
/// The setting that holds the startup splash pool ("Eclipse" or "Moonrise").
pub const SPLASH_SETTING: &str = "EmuSenSplash";

/// The tab's navigation, one word a kind, in `Kind`'s order.
pub const KINDS: [&str; 2] = ["EmuSen", "ES-DE"];

/// What a folder holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A package against EmuSen.Theme: `theme.json`.
    EmuSen,
    /// An ES-DE theme: `capabilities.xml` or `theme.xml`.
    Esde,
}

impl Kind {
    pub fn index(self) -> usize {
        match self {
            Kind::EmuSen => 0,
            Kind::Esde => 1,
        }
    }
}

/// The last check of a package, kept while the program runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    Not,
    Running,
    Ok,
    Findings(Vec<String>),
}

/// One theme as the tab lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub author: String,
    /// `EmuSen.Theme` major.minor, or "ES-DE".
    pub api: String,
    /// The variants it is drawn in, as words.
    pub variants: String,
    /// The first preview's URL; empty for none.
    pub preview: String,
    pub current: bool,
    pub dual_face: bool,
    pub licence: String,
    pub checked: Checked,
}

impl Row {
    /// Offered Use: a theme whose last check was clean, not already the one in use.
    pub fn usable(&self) -> bool {
        self.checked == Checked::Ok && !self.current
    }

    pub fn badge(&self) -> &'static str {
        if self.current {
            "Active"
        } else if self.dual_face {
            "Dual"
        } else if self.kind == Kind::Esde {
            "ES-DE"
        } else {
            ""
        }
    }

    /// The row's value on the list: in use, checking, its check's outcome, or nothing yet.
    pub fn value(&self) -> String {
        match (&self.checked, self.current) {
            (_, true) => "In use".to_owned(),
            (Checked::Running, _) => "Checking…".to_owned(),
            (Checked::Ok, _) => "Checked".to_owned(),
            (Checked::Findings(f), _) if f.len() == 1 => "1 finding".to_owned(),
            (Checked::Findings(f), _) => format!("{} findings", f.len()),
            (Checked::Not, _) => String::new(),
        }
    }

    /// The detail's line under the name: who made it, against what, in which variants.
    pub fn line(&self) -> String {
        let made = if self.author.is_empty() { String::new() } else { format!("By {} · ", self.author) };
        match self.kind {
            Kind::EmuSen => format!("{made}EmuSen.Theme {} · {}", self.api, self.variants),
            Kind::Esde => format!("{made}ES-DE theme · {}", self.variants),
        }
    }

    /// The detail's words on the check, or why Use is not offered.
    pub fn findings(&self) -> String {
        let check = match &self.checked {
            Checked::Not => "Not checked yet. A theme is checked before it can be used.".to_owned(),
            Checked::Running => "Checking…".to_owned(),
            Checked::Ok => "Checked: nothing found.".to_owned(),
            Checked::Findings(f) => f.join("\n"),
        };
        if self.current {
            "In use.".to_owned()
        } else {
            check
        }
    }
}

/// A folder name that resolves inside the store: no separator, not `.` or `..`, not hidden.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\', '\0'])
}

/// The kind of theme a folder holds, if any.
pub fn kind_of(folder: &Path) -> Option<Kind> {
    if folder.join("theme.json").is_file() {
        return Some(Kind::EmuSen);
    }
    let caps = esde::theme_root(folder).join("capabilities.xml").is_file();
    (caps || folder.join("theme.xml").is_file()).then_some(Kind::Esde)
}

/// The id the settings hold; the reference's where none is set.
pub fn chosen_of(settings: &Value) -> String {
    settings.get(SETTING).and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty()).unwrap_or(REFERENCE).to_owned()
}

/// What an id names.
#[derive(Clone, Debug, PartialEq)]
pub enum Resolved {
    Reference,
    /// A built-in theme other than the reference, by its id.
    BuiltIn(String),
    Theme { folder: PathBuf, kind: Kind },
    /// No folder of a theme by that name in the store.
    Missing,
}

/// The id resolved: the reference, another built-in, a folder directly under the themes store (Galaxia's `DIR_THEMES`), or missing.
pub fn resolve(id: &str, store: Option<&Path>) -> Resolved {
    if id.is_empty() || id == REFERENCE {
        return Resolved::Reference;
    }
    if is_built_in(id) {
        return Resolved::BuiltIn(id.to_owned());
    }
    let Some(store) = store.filter(|_| valid_id(id)) else { return Resolved::Missing };
    let folder = store.join(id);
    match kind_of(&folder) {
        Some(kind) => Resolved::Theme { folder, kind },
        None => Resolved::Missing,
    }
}

impl Resolved {
    /// The folder the theme host loads: a built-in's in the resources, or an EmuSen package's; empty for the reference and
    /// anything it cannot draw.
    pub fn host_folder(&self) -> String {
        match self {
            Resolved::BuiltIn(id) => built_in_folder(id),
            Resolved::Theme { folder, kind: Kind::EmuSen } => folder.to_string_lossy().into_owned(),
            _ => String::new(),
        }
    }

    /// Why the reference is shown in place of the chosen theme; empty when it is shown as chosen.
    pub fn words(&self, id: &str) -> String {
        match self {
            Resolved::Missing => format!("The theme “{id}” is not in the themes folder, so EmuSen's own theme is shown."),
            Resolved::Theme { kind: Kind::Esde, .. } => format!("“{id}” is an ES-DE theme, which is chosen under ES-DE, so EmuSen's own theme is shown."),
            _ => String::new(),
        }
    }
}

/// A folder as a URL with `path` joined: `qrc:` and `file:` folders as given, a plain path encoded via `QUrl`.
fn url_in(folder: &str, path: &str) -> String {
    let folder = folder.trim_end_matches('/');
    let joined = format!("{folder}/{}", path.trim_start_matches('/'));
    crate::game_model::cover_url(&joined)
}

/// A package's row from its `theme.json`; `folder` is where its previews are, as a path or a URL.
pub fn package_row(id: &str, manifest: &str, folder: &str) -> Row {
    let parsed = emusen_theme_manifest::parse(manifest).ok().map(|(m, _)| m);
    let named = |name: &str| if name.is_empty() { id.to_owned() } else { name.to_owned() };
    let (name, author, api, variants, preview, dual_face, licence) = match &parsed {
        Some(m) => {
            let names: Vec<&str> = m.variants.iter().map(|v| v.name()).collect();
            let preview = m.previews.first().map(|p| url_in(folder, &p.path)).unwrap_or_default();
            let lic = if m.licence.is_empty() { "MIT".to_owned() } else { m.licence.clone() };
            (named(&m.name), m.author.clone(), format!("{}.{}", m.api.0, m.api.1), names.join(" and "), preview, !m.desktop_screens.is_empty(), lic)
        }
        None => (id.to_owned(), String::new(), String::new(), String::new(), String::new(), false, String::new()),
    };
    Row { id: id.to_owned(), name, kind: Kind::EmuSen, author, api, variants, preview, current: false, dual_face, licence, checked: Checked::Not }
}

/// A built-in's row: its manifest from the resources, held clean by the build's own tests, so checked.
pub fn built_in_row(id: &str, manifest: &str) -> Row {
    Row { checked: Checked::Ok, licence: "EmuSen Built-In".to_owned(), ..package_row(id, manifest, &built_in_folder(id)) }
}

/// An ES-DE theme's row from its `capabilities.xml`: its name, and its selectable variants as a count.
fn esde_row(id: &str, folder: &Path) -> Row {
    let root = esde::theme_root(folder);
    let caps = emusen_esde::loader::capabilities::read(&root.to_string_lossy());
    let variants = caps.variants.iter().filter(|v| v.selectable).count();
    let variants = match variants {
        0 => "one look".to_owned(),
        1 => "one variant".to_owned(),
        n => format!("{n} variants"),
    };
    let name = if caps.theme_name.is_empty() { id.to_owned() } else { caps.theme_name };
    let preview = local_esde_previews(folder).into_iter().next().map(|s| s.image).unwrap_or_default();
    Row { id: id.to_owned(), name, kind: Kind::Esde, author: String::new(), api: "ES-DE".to_owned(), variants, preview, current: false, dual_face: false, licence: "ES-DE".to_owned(), checked: Checked::Not }
}

/// Every theme folder directly under the store, in name order; hidden, partial and replaced folders, and one named as a built-in, left out.
pub fn scan(store: &Path) -> Vec<Row> {
    let mut folders: Vec<PathBuf> = std::fs::read_dir(store).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    folders.sort();
    folders
        .iter()
        .filter_map(|folder| {
            let id = folder.file_name()?.to_str()?;
            if !valid_id(id) || is_built_in(id) || id.ends_with(".part") || id.ends_with(".old") {
                return None;
            }
            match kind_of(folder)? {
                Kind::EmuSen => Some(package_row(id, &std::fs::read_to_string(folder.join("theme.json")).unwrap_or_default(), &folder.to_string_lossy())),
                Kind::Esde => Some(esde_row(id, folder)),
            }
        })
        .collect()
}

/// The tab after a read: every row, the built-ins first, the one in use marked; the store; the id stored; and why the
/// reference stands in for it, if it does.
#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub rows: Vec<Row>,
    pub store: Option<PathBuf>,
    pub chosen: String,
    pub words: String,
    /// The ES-DE theme the library is drawn with, where it is one of the store's.
    pub esde: Option<InUse>,
    /// The startup splash pool stored in settings ("Eclipse" or "Moonrise").
    pub splash_pool: String,
}

/// The splash pool the settings hold, defaulting to "Eclipse".
pub fn splash_pool_of(settings: &Value) -> String {
    let raw = settings.get(SPLASH_SETTING).and_then(Value::as_str).map(str::trim).unwrap_or("");
    if raw.eq_ignore_ascii_case("moonrise") { "Moonrise".to_owned() } else { "Eclipse".to_owned() }
}

/// Stores the startup splash pool ("Eclipse" or "Moonrise") in settings.
pub fn store_splash_pool(settings: &mut Value, pool: &str) {
    object(settings);
    let val = if pool.eq_ignore_ascii_case("moonrise") { "Moonrise" } else { "Eclipse" };
    settings[SPLASH_SETTING] = Value::from(val);
}

/// Static survey metadata for the planned ES-DE Theme Catalog browser.
#[derive(Clone, Copy, Debug)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub author: &'static str,
    pub licence: &'static str,
    pub compat: &'static str,
    pub variant: &'static str,
    pub scheme: &'static str,
    pub survey: &'static str,
    pub accent: &'static str,
}

pub const CATALOG_ENTRIES: [CatalogEntry; 8] = [
    CatalogEntry { id: "iconic-esde", name: "Iconic (ES-DE)", author: "Samael", licence: "CC BY-NC-SA", compat: "Verified", variant: "Carousel", scheme: "Obsidian", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#60A5FA" },
    CatalogEntry { id: "linear-esde", name: "Linear (ES-DE)", author: "anthonycaccese", licence: "MIT", compat: "Verified", variant: "Horizontal Belt", scheme: "Amber", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#E8B34B" },
    CatalogEntry { id: "canvas-esde", name: "Canvas (ES-DE)", author: "anthonycaccese", licence: "MIT", compat: "Verified", variant: "Editorial", scheme: "Emerald", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#45C49E" },
    CatalogEntry { id: "slate-esde", name: "Slate (ES-DE)", author: "anthonycaccese", licence: "MIT", compat: "Verified", variant: "Tiles", scheme: "Violet", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#A78BFA" },
    CatalogEntry { id: "artflix-esde", name: "Artflix Reimagined", author: "Luka", licence: "CC BY-NC-SA", compat: "Compatible", variant: "Rows", scheme: "Crimson", survey: "Compatible · Minor Layout Notes", accent: "#EE4E66" },
    CatalogEntry { id: "nordic-esde", name: "Nordic Clean", author: "nord-esde", licence: "CC0", compat: "Verified", variant: "Grid", scheme: "Frost", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#7DD3FC" },
    CatalogEntry { id: "catppuccin-esde", name: "Catppuccin Mocha", author: "cat-esde", licence: "MIT", compat: "Verified", variant: "Tiles", scheme: "Mocha", survey: "Survey 58/71 Clean · Drawn Whole", accent: "#CBA6F7" },
    CatalogEntry { id: "alekfull-esde", name: "Alekfull NX", author: "fagnerpc", licence: "CC BY-NC-SA", compat: "Experimental", variant: "NX Carousel", scheme: "Switch", survey: "Experimental · Partial View Support", accent: "#F87171" },
];

/// The listing from the settings, the store and the built-ins' manifests, each by its id, as the resources hold them.
pub fn listing(settings: &Value, store: Option<&Path>, built_ins: &[(&str, &str)]) -> Listing {
    let chosen = chosen_of(settings);
    let resolved = resolve(&chosen, store);
    let mut rows: Vec<Row> = built_ins.iter().map(|(id, manifest)| built_in_row(id, manifest)).collect();
    rows.extend(store.map(scan).unwrap_or_default());
    let esde = mark(&mut rows, settings, store);
    let splash_pool = splash_pool_of(settings);
    Listing { rows, store: store.map(Path::to_path_buf), words: resolved.words(&chosen), chosen, esde, splash_pool }
}

/// Marks the row in use: the ES-DE theme the settings make the library's look, else the EmuSen theme they choose (the
/// reference where that one cannot be drawn). Returns the ES-DE theme's choices when it is one of the store's.
pub fn mark(rows: &mut [Row], settings: &Value, store: Option<&Path>) -> Option<InUse> {
    let themed = esde_shelves::settings_of(settings).themed;
    let esde = if themed { esde_in_use(settings, store, rows) } else { None };
    let chosen = chosen_of(settings);
    let own = if resolve(&chosen, store).host_folder().is_empty() { REFERENCE } else { chosen.as_str() };
    for row in rows.iter_mut() {
        row.current = match row.kind {
            Kind::EmuSen => !themed && row.id == own,
            Kind::Esde => esde.as_ref().is_some_and(|e| e.id == row.id),
        };
    }
    esde
}

/// The ES-DE theme the library is drawn with, as the tab lists it: its row's id, the folder ES-DE loads, and its choices.
#[derive(Clone, Debug, PartialEq)]
pub struct InUse {
    pub id: String,
    pub root: PathBuf,
    pub choices: Vec<Choice>,
}

/// The store's ES-DE theme whose folder the settings' `BigPictureTheme` names; none for a folder outside the store.
fn esde_in_use(settings: &Value, store: Option<&Path>, rows: &[Row]) -> Option<InUse> {
    let named = theme_key(settings.get(THEME).and_then(Value::as_str).unwrap_or_default());
    let store = store?;
    rows.iter().filter(|r| r.kind == Kind::Esde).find_map(|r| {
        let root = esde::theme_root(&store.join(&r.id));
        let key = theme_key(&root.to_string_lossy());
        (key == named).then(|| {
            let stored = settings.get(CHOICES).and_then(|c| c.get(&key)).cloned().unwrap_or(Value::Null);
            let caps = capabilities::read(&root.to_string_lossy());
            InUse { id: r.id.clone(), root, choices: choices_of(&caps, &stored) }
        })
    })
}

/// The stored value of a choice that means "the loader decides": the screen's nearest ratio, the variant's transitions.
pub const AUTOMATIC: &str = "automatic";

/// One of an ES-DE theme's choices: its key among the stored choices (`esde-qt`'s `shelves::settings` reads it), its
/// row's words, each option as its stored value and its words, and the one in force.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub key: &'static str,
    pub label: &'static str,
    pub options: Vec<(String, String)>,
    pub at: usize,
}

impl Choice {
    /// The words of the option in force.
    pub fn value(&self) -> &str {
        self.options.get(self.at).map_or("", |o| o.1.as_str())
    }

    /// Steps `by` options round the list and gives the stored value now in force.
    pub fn step(&mut self, by: i32) -> &str {
        let n = self.options.len() as i64;
        self.at = (self.at as i64 + i64::from(by)).rem_euclid(n.max(1)) as usize;
        &self.options[self.at].0
    }
}

/// A capability's words: its English label where the theme gives one, else its name.
fn label_of(labels: &BTreeMap<String, String>, name: &str) -> String {
    labels.get("en_US").filter(|l| !l.is_empty()).cloned().unwrap_or_else(|| name.to_owned())
}

/// Every choice the capabilities declare, in ES-DE's order, each at its stored value, else at the option the loader
/// falls back to (`Selection::resolve`, `resolve_transitions`).
pub fn choices_of(caps: &Capabilities, stored: &Value) -> Vec<Choice> {
    let given = |key: &str| {
        let lower = format!("{}{}", key[..1].to_lowercase(), &key[1..]);
        stored.get(key).or_else(|| stored.get(&lower)).and_then(Value::as_str).map(str::to_owned)
    };
    let named = |names: &[String]| names.iter().map(|n| (n.clone(), n.clone())).collect::<Vec<_>>();
    let automatic = || (AUTOMATIC.to_owned(), "Automatic".to_owned());
    let mut out = Vec::new();
    let mut add = |key: &'static str, label: &'static str, options: Vec<(String, String)>, fallback: usize| {
        if options.is_empty() {
            return;
        }
        let at = given(key).and_then(|v| options.iter().position(|o| o.0 == v)).unwrap_or(fallback);
        out.push(Choice { key, label, options, at });
    };
    let variants = caps.variants.iter().filter(|v| v.selectable).map(|v| (v.name.clone(), label_of(&v.labels, &v.name))).collect();
    add("Variant", "Variant", variants, 0);
    add("ColorScheme", "Colour scheme", caps.color_schemes.iter().map(|c| (c.name.clone(), label_of(&c.labels, &c.name))).collect(), 0);
    let medium = caps.font_sizes.iter().position(|f| f == FONT_SIZE_ORDER[0]).unwrap_or(0);
    add("FontSize", "Font size", named(&caps.font_sizes), medium);
    let english = caps.languages.iter().position(|l| l == "en_US").unwrap_or(0);
    add("Language", "Language", named(&caps.languages), english);
    if !caps.aspect_ratios.is_empty() {
        add("AspectRatio", "Aspect ratio", std::iter::once(automatic()).chain(named(&caps.aspect_ratios)).collect(), 0);
    }
    let profiles = caps.transitions.iter().filter(|t| t.selectable).map(|t| (t.name.clone(), label_of(&t.labels, &t.name)));
    let built_in = BUILT_IN_TRANSITIONS.iter().filter(|b| !caps.suppressed_transitions.iter().any(|s| s == *b)).map(|b| (b.to_string(), b.to_string()));
    add("Transitions", "Transitions", std::iter::once(automatic()).chain(profiles).chain(built_in).collect(), 0);
    out
}

/// The settings with an ES-DE theme's folder as the library's look.
pub fn choose_esde(settings: &mut Value, root: &Path) {
    object(settings);
    settings[STYLE] = Value::from(STYLE_THEME);
    settings[THEME] = Value::from(root.to_string_lossy().into_owned());
}

/// The settings with an EmuSen theme as the library's look, the ES-DE theme's folder and choices kept for a later return.
pub fn choose_own(settings: &mut Value, id: &str) {
    object(settings);
    settings[SETTING] = Value::from(id);
    settings[STYLE] = Value::from(STYLE_OWN);
}

/// The settings with one choice of the ES-DE theme in `root` stored under its folder's key.
pub fn store_choice(settings: &mut Value, root: &Path, key: &str, value: &str) {
    object(settings);
    let choices = &mut settings[CHOICES];
    object(choices);
    let theme = &mut choices[theme_key(&root.to_string_lossy())];
    object(theme);
    theme[key] = Value::from(value);
}

/// A value made an object where it is anything else, so a key can be set on it.
fn object(value: &mut Value) {
    if !value.is_object() {
        *value = Value::Object(Default::default());
    }
}

/// `theme-audit` as `theme-check` finds it, else beside the running program.
fn audit_program() -> Option<PathBuf> {
    loaded::program().or_else(|| Some(std::env::current_exe().ok()?.parent()?.join(loaded::PROGRAM)).filter(|p| p.is_file()))
}

/// A package checked as the install gate checks it: `theme-check`'s both steps on an EmuSen package, `esde-check`'s measure on
/// an ES-DE theme. Slow (the loaded step loads every screen), so it runs off the GUI thread.
pub fn check(kind: Kind, folder: &Path) -> Checked {
    match kind {
        Kind::EmuSen => check_package(folder, audit_program().as_deref()),
        Kind::Esde => check_esde(folder),
    }
}

/// `theme-check` on one package with `program` as its loaded step; findings named under the folder's name, notes left out.
pub fn check_package(folder: &Path, program: Option<&Path>) -> Checked {
    let shown = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let args = ["theme-check".to_owned(), shown];
    let real = folder.to_string_lossy().into_owned();
    match emusen_theme_check::run_with(&args, |_| Ok(real.clone()), program) {
        Ok((_, 0)) => Checked::Ok,
        Ok((text, _)) => {
            // The last line is the count; a note refuses nothing.
            let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
            let found = lines[..lines.len().saturating_sub(1)].iter().filter(|l| l.split(' ').nth(1) != Some("note"));
            Checked::Findings(found.map(|l| l.to_string()).collect())
        }
        Err(words) => Checked::Findings(vec![words]),
    }
}

/// `esde-check`'s measure over EmuSen's systems: clean when it is themed for every one and says no error.
pub fn check_esde(folder: &Path) -> Checked {
    let m = esde::measure(folder, &esde::SYSTEMS);
    let mut found: Vec<String> = m
        .diagnostics
        .iter()
        .filter(|d| d.0 == emusen_esde::loader::Severity::Error)
        .map(|(_, code, file, line, message)| format!("{file}:{line} {code} {message}"))
        .collect();
    if !m.loads() {
        found.push(format!("themed for {} of {} systems", m.themed_systems, m.systems));
    }
    if found.is_empty() {
        Checked::Ok
    } else {
        Checked::Findings(found)
    }
}

/// One screenshot entry in the ES-DE catalog or a local theme's preview set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogScreenshot {
    pub image: String,
    pub caption: String,
}

/// Parsed entry from the ES-DE community theme catalog (`themes.json`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogTheme {
    pub id: String,
    pub name: String,
    pub author: String,
    pub url: String,
    pub branch: String,
    pub commit: String,
    pub licence: String,
    pub rating: String,
    pub compat: String,
    pub notes: String,
    pub missing: Vec<String>,
    pub variants: Vec<String>,
    pub color_schemes: Vec<String>,
    pub aspect_ratios: Vec<String>,
    pub font_sizes: Vec<String>,
    pub transitions: Vec<String>,
    pub languages: Vec<String>,
    pub screenshots: Vec<CatalogScreenshot>,
    pub accent: String,
}

const CATALOG_ACCENTS: [&str; 8] = [
    "#60A5FA", "#E8B34B", "#45C49E", "#A78BFA", "#EE4E66", "#7DD3FC", "#CBA6F7", "#F87171",
];

fn accent_for_id(id: &str) -> String {
    let mut h: u32 = 2166136261;
    for b in id.as_bytes() {
        h ^= u32::from(*b);
        h = h.wrapping_mul(16777619);
    }
    CATALOG_ACCENTS[(h as usize) % CATALOG_ACCENTS.len()].to_owned()
}

/// Maps a survey `emusen.rating` string into a workbench compatibility bucket.
pub fn compat_from_rating(rating: &str) -> &'static str {
    match rating.trim().to_ascii_lowercase().as_str() {
        "full" | "minor" | "verified" => "Verified",
        "fails" | "experimental" => "Experimental",
        _ => "Compatible",
    }
}

/// Human-readable rating badge label for a catalog theme's survey status.
pub fn rating_badge(rating: &str) -> &'static str {
    match rating.trim().to_ascii_lowercase().as_str() {
        "full" => "Verified Full",
        "minor" => "Verified Clean",
        "major" => "Compatible",
        "fails" => "Experimental",
        "verified" => "Verified Clean",
        "compatible" => "Compatible",
        _ => "Surveyed",
    }
}

fn string_array(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

pub fn slugify_id(raw: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').to_owned()
}

/// Matches a theme id against catalog entries by exact id, `-es-de`-stripped id, or normalized name slug.
pub fn find_catalog_entry<'a>(catalog: &'a [CatalogTheme], id: &str) -> Option<&'a CatalogTheme> {
    let raw = id.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(c) = catalog.iter().find(|c| c.id.eq_ignore_ascii_case(raw)) {
        return Some(c);
    }
    let lower = raw.to_ascii_lowercase();
    let norm = lower.trim_end_matches("-es-de");
    if !norm.is_empty() {
        if let Some(c) = catalog.iter().find(|c| c.id.to_ascii_lowercase().trim_end_matches("-es-de") == norm) {
            return Some(c);
        }
    }
    let slug = slugify_id(norm);
    if !slug.is_empty() {
        if let Some(c) = catalog.iter().find(|c| {
            let name_slug = slugify_id(&c.name);
            name_slug == slug || name_slug.trim_end_matches("-es-de") == slug
        }) {
            return Some(c);
        }
    }
    None
}

/// Whether `url` targets a local loopback test server (`http://127.0.0.1:<port>/...` or `http://localhost:<port>/...`).
pub fn is_loopback_url(url: &str) -> bool {
    let t = url.trim();
    if t.is_empty() || t.bytes().any(|b| b <= 0x20 || b == 0x7f) || t.contains(['\\', '@']) || t.contains("..") {
        return false;
    }
    let Some(rest) = t.strip_prefix("http://127.0.0.1:").or_else(|| t.strip_prefix("http://localhost:")) else {
        return false;
    };
    let port_end = rest.find('/').unwrap_or(rest.len());
    let port = &rest[..port_end];
    !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
}

fn valid_repo_segment(seg: &str) -> bool {
    !seg.is_empty() && seg != "." && seg != ".." && seg.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Validates a remote screenshot URL against the allowed hosts (GitLab/GitHub, plus loopback only when enabled).
pub fn is_allowed_screenshot_url(url: &str, allow_loopback: bool) -> bool {
    let t = url.trim();
    if t.is_empty() || t.bytes().any(|b| b <= 0x20 || b == 0x7f) || t.contains(['\\', '@', '?', '#']) || t.contains("..") {
        return false;
    }
    let rest = if let Some(r) = t
        .strip_prefix("https://gitlab.com/")
        .or_else(|| t.strip_prefix("https://github.com/"))
        .or_else(|| t.strip_prefix("https://raw.githubusercontent.com/"))
    {
        r
    } else if allow_loopback && is_loopback_url(t) {
        let Some((_, path)) = t.trim_start_matches("http://").split_once('/') else { return false };
        path
    } else {
        return false;
    };
    let segments: Vec<&str> = rest.split('/').collect();
    !segments.is_empty() && segments.iter().all(|s| !s.is_empty() && *s != "." && *s != "..")
}

/// Parses `themes.json` into catalog entries, validating each theme id and screenshot URL list.
pub fn parse_catalog_json(raw: &str) -> Result<Vec<CatalogTheme>, String> {
    parse_catalog_json_for(raw, false)
}

/// Parses `themes.json` with optional loopback screenshot allowance for local loopback test servers.
pub fn parse_catalog_json_for(raw: &str, allow_loopback: bool) -> Result<Vec<CatalogTheme>, String> {
    let root: Value = serde_json::from_str(raw).map_err(|e| format!("invalid catalog JSON: {e}"))?;
    let items = root
        .get("themes")
        .and_then(Value::as_array)
        .or_else(|| root.as_array())
        .ok_or_else(|| "catalog JSON missing themes array".to_owned())?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Some(obj) = item.as_object() else { continue };
        let name = obj.get("name").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
        if name.is_empty() {
            continue;
        }
        let folder = obj.get("folder").and_then(Value::as_str).map(str::trim).unwrap_or_default();
        let stripped = folder.strip_prefix("upstream/").unwrap_or(folder).trim_matches('/');
        let id = if valid_id(stripped) { stripped.to_owned() } else { slugify_id(&name) };
        if !valid_id(&id) {
            continue;
        }
        let author = obj
            .get("author")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Community")
            .to_owned();
        let url = obj.get("url").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
        let branch = obj.get("branch").and_then(Value::as_str).map(str::trim).unwrap_or("main").to_owned();
        let commit = obj.get("commit").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
        let licence = obj
            .get("licence")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Unspecified")
            .to_owned();
        let emusen = obj.get("emusen").unwrap_or(&Value::Null);
        let rating = emusen.get("rating").and_then(Value::as_str).map(str::trim).unwrap_or("major").to_owned();
        let compat = compat_from_rating(&rating).to_owned();
        let notes = emusen.get("notes").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
        let missing = string_array(emusen, "missing");
        let screenshots = obj
            .get("screenshots")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| {
                        let image = s.get("image").and_then(Value::as_str)?.trim();
                        if !is_allowed_screenshot_url(image, allow_loopback) {
                            return None;
                        }
                        let caption = s.get("caption").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_owned();
                        Some(CatalogScreenshot { image: image.to_owned(), caption })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let accent = accent_for_id(&id);
        out.push(CatalogTheme {
            id,
            name,
            author,
            url,
            branch,
            commit,
            licence,
            rating,
            compat,
            notes,
            missing,
            variants: string_array(item, "variants"),
            color_schemes: string_array(item, "colorSchemes"),
            aspect_ratios: string_array(item, "aspectRatios"),
            font_sizes: string_array(item, "fontSizes"),
            transitions: string_array(item, "transitions"),
            languages: string_array(item, "languages"),
            screenshots,
            accent,
        });
    }
    if out.is_empty() {
        return Err("catalog JSON contained no valid themes".to_owned());
    }
    Ok(out)
}

/// Instant offline fallback catalog converted from the built-in survey table.
pub fn fallback_catalog() -> Vec<CatalogTheme> {
    CATALOG_ENTRIES
        .iter()
        .map(|c| CatalogTheme {
            id: c.id.to_owned(),
            name: c.name.to_owned(),
            author: c.author.to_owned(),
            url: String::new(),
            branch: "main".to_owned(),
            commit: String::new(),
            licence: c.licence.to_owned(),
            rating: match c.compat {
                "Verified" => "minor".to_owned(),
                "Experimental" => "fails".to_owned(),
                _ => "major".to_owned(),
            },
            compat: c.compat.to_owned(),
            notes: c.survey.to_owned(),
            missing: Vec::new(),
            variants: vec![c.variant.to_owned()],
            color_schemes: vec![c.scheme.to_owned()],
            aspect_ratios: vec!["16:10".to_owned(), "16:9".to_owned(), "4:3".to_owned()],
            font_sizes: vec!["Medium".to_owned(), "Large".to_owned()],
            transitions: vec!["Slide".to_owned(), "Fade".to_owned(), "Instant".to_owned()],
            languages: vec!["en_US".to_owned()],
            screenshots: Vec::new(),
            accent: c.accent.to_owned(),
        })
        .collect()
}

/// Builds the GitHub or GitLab zip archive URL for a catalog theme repository and revision.
pub fn archive_url_for(repo_url: &str, commit: &str, branch: &str, allow_loopback: bool) -> Result<String, String> {
    let trimmed = repo_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("theme has no repository URL".to_owned());
    }
    if allow_loopback && is_loopback_url(trimmed) && !trimmed.contains(['?', '#']) && trimmed.ends_with(".zip") {
        return Ok(trimmed.to_owned());
    }
    let clean = trimmed.strip_suffix(".git").unwrap_or(trimmed).trim_end_matches('/');
    let rev = if !commit.trim().is_empty() {
        commit.trim()
    } else if !branch.trim().is_empty() {
        branch.trim()
    } else {
        "main"
    };
    if !valid_repo_segment(rev) {
        return Err(format!("unsafe archive revision: {rev}"));
    }
    if let Some(rest) = clean.strip_prefix("https://github.com/") {
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() != 2 || !parts.iter().all(|s| valid_repo_segment(s)) {
            return Err(format!("unsupported GitHub repository URL: {repo_url}"));
        }
        return Ok(format!("https://github.com/{}/{}/archive/{rev}.zip", parts[0], parts[1]));
    }
    if let Some(rest) = clean.strip_prefix("https://gitlab.com/") {
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() < 2 || !parts.iter().all(|s| valid_repo_segment(s)) {
            return Err(format!("unsupported GitLab repository URL: {repo_url}"));
        }
        let repo = parts[parts.len() - 1];
        let joined = parts.join("/");
        return Ok(format!("https://gitlab.com/{joined}/-/archive/{rev}/{repo}-{rev}.zip"));
    }
    Err(format!("unsupported theme repository host: {repo_url}"))
}

/// Base cache directory for EmuSen (`$XDG_CACHE_HOME/emusen` or `~/.cache/emusen`).
pub fn user_cache_root() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        let t = xdg.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join("emusen");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let t = home.trim();
        if !t.is_empty() {
            return PathBuf::from(t).join(".cache").join("emusen");
        }
    }
    std::env::temp_dir().join("emusen-cache")
}

/// Cache root for theme catalog and preview assets (sandbox temp store when testing, else user cache dir).
pub fn cache_root_for(store: Option<&Path>) -> PathBuf {
    let tmp = std::env::temp_dir();
    if let Some(dir) = store.filter(|d| d.is_absolute() && d.starts_with(&tmp)) {
        if let Some(parent) = dir.parent() {
            return parent.join("cache");
        }
    }
    user_cache_root()
}

/// Path to the cached ES-DE catalog JSON (sandbox temp store when testing, else user cache dir).
pub fn catalog_cache_path(store: Option<&Path>) -> PathBuf {
    cache_root_for(store).join("themes-catalog.json")
}

/// Directory holding cached screenshot previews for a theme id under the active cache root.
pub fn preview_cache_dir(store: Option<&Path>, id: &str) -> PathBuf {
    let safe = if valid_id(id) { id } else { "unknown" };
    cache_root_for(store).join("theme-previews").join(safe)
}

/// Local cache file path for a theme screenshot index and remote image URL.
pub fn preview_cache_file(store: Option<&Path>, id: &str, index: usize, image_url: &str) -> PathBuf {
    let ext = image_url
        .split('?')
        .next()
        .and_then(|p| p.rsplit('.').next())
        .map(str::to_ascii_lowercase)
        .filter(|e| matches!(e.as_str(), "jpg" | "jpeg" | "png" | "webp"))
        .unwrap_or_else(|| "jpg".to_owned());
    preview_cache_dir(store, id).join(format!("shot_{index:02}.{ext}"))
}

/// Writes `bytes` atomically via a unique sibling `.part` file and rename.
pub fn write_file_atomic(dest: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let seq = EXTRACT_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = dest.file_name().and_then(|n| n.to_str()).unwrap_or("tmp");
    let part = dest.with_file_name(format!(".{name}.part-{}-{seq}", std::process::id()));
    fs::write(&part, bytes)?;
    fs::rename(&part, dest)
}

fn is_image_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
}

/// Detects local screenshot/preview images inside an installed ES-DE theme folder.
pub fn local_esde_previews(folder: &Path) -> Vec<CatalogScreenshot> {
    let root = esde::theme_root(folder);
    let mut dirs = vec![root.clone()];
    for sub in ["screenshots", "previews"] {
        let p = root.join(sub);
        if p.is_dir() {
            dirs.push(p);
        }
    }
    let mut found: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| is_image_file(p)).collect();
        files.sort();
        for f in files {
            let fname = f.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
            let in_sub = dir != root;
            if in_sub || fname.contains("preview") || fname.contains("screenshot") || fname.contains("thumb") {
                found.push(f);
            }
        }
    }
    found
        .into_iter()
        .take(12)
        .map(|p| {
            let caption = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Preview").replace(['_', '-'], " ");
            CatalogScreenshot { image: crate::game_model::cover_url(&p.to_string_lossy()), caption }
        })
        .collect()
}

/// Reads all declared preview images from an EmuSen theme manifest.
pub fn package_previews(manifest: &str, folder: &str) -> Vec<CatalogScreenshot> {
    let Ok((m, _)) = emusen_theme_manifest::parse(manifest) else { return Vec::new() };
    m.previews
        .iter()
        .map(|p| {
            let caption = Path::new(&p.path).file_stem().and_then(|s| s.to_str()).unwrap_or("Preview").replace(['_', '-'], " ");
            CatalogScreenshot { image: url_in(folder, &p.path), caption }
        })
        .collect()
}

/// Reads declared ES-DE capabilities choices for any installed theme folder.
pub fn choices_for_folder(folder: &Path, settings: &Value) -> Vec<Choice> {
    let root = esde::theme_root(folder);
    let key = theme_key(&root.to_string_lossy());
    let stored = settings.get(CHOICES).and_then(|c| c.get(&key)).cloned().unwrap_or(Value::Null);
    let caps = capabilities::read(&root.to_string_lossy());
    choices_of(&caps, &stored)
}

/// Validates and extracts a theme zip archive into `dest_dir` with Zip-Slip guards and atomic swap.
pub fn extract_theme_zip(bytes: &[u8], dest_dir: &Path) -> Result<usize, String> {
    let opts = ExtractOptions { label: "theme archive", max_entries: MAX_THEME_ARCHIVE_ENTRIES, max_bytes: MAX_THEME_ARCHIVE_BYTES };
    let summary = extract_zip_atomic(bytes, dest_dir, &opts, |staged| {
        kind_of(staged).map(|_| ()).ok_or_else(|| "archive does not contain a valid ES-DE or EmuSen theme".to_owned())
    })?;
    Ok(summary.files)
}

/// Packs `entries` into an in-memory ZIP archive (for theme archive tests).
pub fn pack_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, data) in entries {
            let _ = zw.start_file(*name, opts);
            let _ = zw.write_all(data);
        }
        let _ = zw.finish();
    }
    buf.into_inner()
}

/// Filter rail row target addressed by Zone 0 index (`0..12`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTarget {
    Format(&'static str),
    Compat(&'static str),
    Licence(&'static str),
    Splash(&'static str),
}

pub const FILTER_TARGETS: [FilterTarget; 12] = [
    FilterTarget::Format("all"),
    FilterTarget::Format("qml"),
    FilterTarget::Format("esde"),
    FilterTarget::Compat("all"),
    FilterTarget::Compat("verified"),
    FilterTarget::Compat("compatible"),
    FilterTarget::Compat("experimental"),
    FilterTarget::Licence("all"),
    FilterTarget::Licence("oss"),
    FilterTarget::Licence("nc"),
    FilterTarget::Splash("Eclipse"),
    FilterTarget::Splash("Moonrise"),
];

/// Focusable row kind in Zone 2 (Inspector).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectorRowKind {
    PreviewStage,
    PreviewMode,
    Axis { index: usize, editable: bool },
    ActionFullPreview,
    ActionVerify,
    ActionPrimary,
    ActionOpenFolder,
}

/// Direction input for the 3-zone workbench controller state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDir {
    Left,
    Right,
    Up,
    Down,
}

/// Action emitted by `WorkbenchNav` for `ThemesModel` to execute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavAction {
    None,
    ZoneChanged,
    SelectCard(usize),
    StepPreviewMode(i32),
    StepAxis(usize, i32),
    StepModalShot(i32),
}

/// Pure 3-zone controller focus & modal state machine for the Eclipse Themes workbench.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkbenchNav {
    pub zone: i32,
    pub filter_idx: i32,
    pub inspector_idx: i32,
    pub modal_open: bool,
    pub modal_shot: usize,
}

impl Default for WorkbenchNav {
    fn default() -> Self {
        Self { zone: 1, filter_idx: 0, inspector_idx: 0, modal_open: false, modal_shot: 0 }
    }
}

impl WorkbenchNav {
    pub fn open_modal(&mut self, shot_count: usize) {
        self.modal_open = true;
        if shot_count == 0 || self.modal_shot >= shot_count {
            self.modal_shot = 0;
        }
    }

    pub fn close_modal(&mut self) {
        self.modal_open = false;
    }

    pub fn step_modal_shot(&mut self, delta: i32, shot_count: usize) {
        if shot_count == 0 {
            self.modal_shot = 0;
            return;
        }
        let n = shot_count as i64;
        self.modal_shot = (self.modal_shot as i64 + i64::from(delta)).rem_euclid(n) as usize;
    }

    pub fn clamp_inspector(&mut self, count: usize) {
        if count == 0 {
            self.inspector_idx = 0;
        } else if self.inspector_idx as usize >= count {
            self.inspector_idx = (count - 1) as i32;
        }
    }

    pub fn filter_target(&self) -> FilterTarget {
        let idx = self.filter_idx.clamp(0, (FILTER_TARGETS.len() - 1) as i32) as usize;
        FILTER_TARGETS[idx]
    }

    pub fn move_dir(&mut self, dir: NavDir, card_idx: usize, card_count: usize, inspector: &[InspectorRowKind], modal_shots: usize) -> NavAction {
        if self.modal_open {
            return match dir {
                NavDir::Left => {
                    self.step_modal_shot(-1, modal_shots);
                    NavAction::StepModalShot(-1)
                }
                NavDir::Right => {
                    self.step_modal_shot(1, modal_shots);
                    NavAction::StepModalShot(1)
                }
                _ => NavAction::None,
            };
        }
        match self.zone {
            0 => match dir {
                NavDir::Up => {
                    if self.filter_idx > 0 {
                        self.filter_idx -= 1;
                        NavAction::ZoneChanged
                    } else {
                        NavAction::None
                    }
                }
                NavDir::Down => {
                    if (self.filter_idx as usize) + 1 < FILTER_TARGETS.len() {
                        self.filter_idx += 1;
                        NavAction::ZoneChanged
                    } else {
                        NavAction::None
                    }
                }
                NavDir::Right => {
                    self.zone = if card_count > 0 { 1 } else { 2 };
                    NavAction::ZoneChanged
                }
                NavDir::Left => NavAction::None,
            },
            1 => {
                if card_count == 0 {
                    return match dir {
                        NavDir::Left => {
                            self.zone = 0;
                            NavAction::ZoneChanged
                        }
                        NavDir::Right => {
                            self.zone = 2;
                            NavAction::ZoneChanged
                        }
                        _ => NavAction::None,
                    };
                }
                let cur = card_idx.min(card_count - 1);
                match dir {
                    NavDir::Left => {
                        if cur % 2 == 1 {
                            NavAction::SelectCard(cur - 1)
                        } else {
                            self.zone = 0;
                            NavAction::ZoneChanged
                        }
                    }
                    NavDir::Right => {
                        if cur % 2 == 0 && cur + 1 < card_count {
                            NavAction::SelectCard(cur + 1)
                        } else {
                            self.zone = 2;
                            self.clamp_inspector(inspector.len());
                            NavAction::ZoneChanged
                        }
                    }
                    NavDir::Up => {
                        let next = if cur >= 2 { cur - 2 } else if cur > 0 { cur - 1 } else { cur };
                        if next != cur { NavAction::SelectCard(next) } else { NavAction::None }
                    }
                    NavDir::Down => {
                        let next = if cur + 2 < card_count { cur + 2 } else if cur + 1 < card_count { cur + 1 } else { cur };
                        if next != cur { NavAction::SelectCard(next) } else { NavAction::None }
                    }
                }
            }
            _ => {
                self.clamp_inspector(inspector.len());
                let row = inspector.get(self.inspector_idx as usize).copied();
                match dir {
                    NavDir::Up => {
                        if self.inspector_idx > 0 {
                            self.inspector_idx -= 1;
                            NavAction::ZoneChanged
                        } else {
                            NavAction::None
                        }
                    }
                    NavDir::Down => {
                        if (self.inspector_idx as usize) + 1 < inspector.len() {
                            self.inspector_idx += 1;
                            NavAction::ZoneChanged
                        } else {
                            NavAction::None
                        }
                    }
                    NavDir::Left => match row {
                        Some(InspectorRowKind::PreviewMode) => NavAction::StepPreviewMode(-1),
                        Some(InspectorRowKind::Axis { index, editable: true }) => NavAction::StepAxis(index, -1),
                        _ => {
                            self.zone = if card_count > 0 { 1 } else { 0 };
                            NavAction::ZoneChanged
                        }
                    },
                    NavDir::Right => match row {
                        Some(InspectorRowKind::PreviewMode) => NavAction::StepPreviewMode(1),
                        Some(InspectorRowKind::Axis { index, editable: true }) => NavAction::StepAxis(index, 1),
                        _ => NavAction::None,
                    },
                }
            }
        }
    }
}
