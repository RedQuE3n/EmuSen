//! `ThemesModel`: QAbstractListModel and Eclipse 2.0 Themes workbench with live ES-DE catalog, preview modal, and zip install.

use crate::clients::{app_settings, change_app_settings};
use crate::help::Screen;
use crate::help_model::shown_screen;
use crate::search_eclipse::{help_entry, help_pair};
use crate::themes::{
    self, CatalogTheme, Checked, Choice, FilterTarget, InUse, InspectorRowKind, Kind, Listing, NavAction, NavDir, Row, WorkbenchNav, BUILT_IN, REFERENCE,
};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QList, QModelIndex, QString, QStringList, QVariant, QVector};
use emusen_kit_core::input::UiButton;
use emusen_platform_client::galaxia::consts::DIR_THEMES;
use emusen_platform_client::net::{Download, State as DownloadState};
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel = crate::library_model::qobject::QAbstractListModel;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qvector.h");
        type QVector_i32 = cxx_qt_lib::QVector<i32>;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        /// The platform library, through which the settings and Galaxia's themes store are read; each write reads them anew.
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary")]
        /// Optional catalog JSON URL override (empty uses live GitHub catalog; "offline" skips network fetch).
        #[qproperty(QString, catalog_url, cxx_name = "catalogUrl")]
        /// Each built-in theme's `theme.json` (`BuiltInThemes.manifests`), in `themes::BUILT_IN`'s order, for their rows.
        #[qproperty(QStringList, built_ins, cxx_name = "builtIns")]
        /// Whether the tab is shown: the settings and the store are read each time it opens, and not before.
        #[qproperty(bool, open)]
        /// The kind listed, one of `kinds`: the frame's section.
        #[qproperty(QString, kind)]
        #[qproperty(QStringList, kinds, READ, CONSTANT)]
        /// The focused row of the kind listed; the detail is its.
        #[qproperty(i32, focused)]
        /// The id the settings hold, and why the reference is shown in its place, if it is.
        #[qproperty(QString, chosen, READ, NOTIFY)]
        #[qproperty(QString, words, READ, NOTIFY)]
        /// The focused row's detail.
        #[qproperty(QString, name, READ, NOTIFY)]
        #[qproperty(QString, line, READ, NOTIFY)]
        #[qproperty(QString, preview, READ, NOTIFY)]
        #[qproperty(QString, findings, READ, NOTIFY)]
        #[qproperty(bool, usable, READ, NOTIFY)]
        /// The help bar's screen for the focused row (HelpModel's numbers).
        #[qproperty(i32, help, READ, NOTIFY)]
        /// Eclipse 2.0 Themes & ES-DE workbench state object.
        #[qproperty(QVariant, workbench, READ, NOTIFY)]
        #[qproperty(QString, workbench_json, cxx_name = "workbenchJson", READ, NOTIFY)]
        /// Serialized card rows array for scroll-retaining EclipseListModel.
        #[qproperty(QString, cards_json, cxx_name = "cardsJson", READ, NOTIFY)]
        /// Dynamic EclipseBoardHelpBar entries JSON for the active focus zone or modal.
        #[qproperty(QString, footer_help, cxx_name = "footerHelp", READ, NOTIFY)]
        type ThemesModel = super::ThemesModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_override]
        fn data(self: &ThemesModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &ThemesModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &ThemesModel, parent: &QModelIndex) -> i32;

        /// The settings and the store read again.
        #[qinvokable]
        fn refresh(self: Pin<&mut ThemesModel>);

        /// The theme of this id chosen: an EmuSen theme's id stored and `used` raised with the folder the host loads, or an
        /// ES-DE theme's folder stored as the library's look; `restyled` either way. Only a row Use is offered for.
        #[qinvokable]
        #[cxx_name = "use"]
        fn use_theme(self: Pin<&mut ThemesModel>, id: &QString);

        /// The choice on this row of the kind listed stepped `by` options round, stored, and `restyled` raised.
        #[qinvokable]
        fn step(self: Pin<&mut ThemesModel>, row: i32, by: i32);

        /// The theme of this id checked, off the GUI thread.
        #[qinvokable]
        fn check(self: Pin<&mut ThemesModel>, id: &QString);

        /// A declared action on the focused row: Check.
        #[qinvokable]
        fn act(self: Pin<&mut ThemesModel>, key: &QString);

        /// A on the focused row: Use, where it is offered; a choice steps on.
        #[qinvokable]
        fn accept(self: Pin<&mut ThemesModel>);

        /// Switches Eclipse 2.0 Themes workbench between "installed" and "catalog".
        #[qinvokable]
        #[cxx_name = "setWorkbenchMode"]
        fn set_workbench_mode(self: Pin<&mut ThemesModel>, mode: &QString);

        /// Sets the Format filter ("all", "qml", "esde").
        #[qinvokable]
        #[cxx_name = "setFormatFilter"]
        fn set_format_filter(self: Pin<&mut ThemesModel>, value: &QString);

        /// Sets the Compatibility filter ("all", "verified", "compatible", "experimental").
        #[qinvokable]
        #[cxx_name = "setCompatFilter"]
        fn set_compat_filter(self: Pin<&mut ThemesModel>, value: &QString);

        /// Sets the Licence filter ("all", "oss", "nc").
        #[qinvokable]
        #[cxx_name = "setLicenceFilter"]
        fn set_licence_filter(self: Pin<&mut ThemesModel>, value: &QString);

        /// Sets the live preview switcher ("home", "gamelist", "splash").
        #[qinvokable]
        #[cxx_name = "setPreviewView"]
        fn set_preview_view(self: Pin<&mut ThemesModel>, view: &QString);

        /// Stores the startup splash pool ("Eclipse" or "Moonrise") in settings.
        #[qinvokable]
        #[cxx_name = "setSplashPool"]
        fn set_splash_pool(self: Pin<&mut ThemesModel>, pool: &QString);

        /// Selects a theme card by id in the Eclipse 2.0 Themes workbench.
        #[qinvokable]
        #[cxx_name = "selectCard"]
        fn select_card(self: Pin<&mut ThemesModel>, id: &QString);

        /// Steps an ES-DE theme axis by index and delta.
        #[qinvokable]
        #[cxx_name = "stepAxis"]
        fn step_axis(self: Pin<&mut ThemesModel>, index: i32, by: i32);

        /// Runs theme checks across all unchecked installed store themes.
        #[qinvokable]
        #[cxx_name = "verifyAll"]
        fn verify_all(self: Pin<&mut ThemesModel>);

        /// Downloads, verifies, and installs a catalog ES-DE theme off the GUI thread.
        #[qinvokable]
        #[cxx_name = "installCatalogTheme"]
        fn install_catalog_theme(self: Pin<&mut ThemesModel>, id: &QString);

        /// Opens the full-screen theme preview modal for the selected theme.
        #[qinvokable]
        #[cxx_name = "openPreviewModal"]
        fn open_preview_modal(self: Pin<&mut ThemesModel>);

        /// Closes the full-screen theme preview modal.
        #[qinvokable]
        #[cxx_name = "closePreviewModal"]
        fn close_preview_modal(self: Pin<&mut ThemesModel>);

        /// Cycles the full-screen preview modal screenshot by delta.
        #[qinvokable]
        #[cxx_name = "stepPreviewShot"]
        fn step_preview_shot(self: Pin<&mut ThemesModel>, delta: i32);

        /// Selects a specific screenshot index in the full-screen preview modal.
        #[qinvokable]
        #[cxx_name = "selectPreviewShot"]
        fn select_preview_shot(self: Pin<&mut ThemesModel>, index: i32);

        /// Opens the Galaxia themes folder in the system file manager.
        #[qinvokable]
        #[cxx_name = "openThemesFolder"]
        fn open_themes_folder(self: Pin<&mut ThemesModel>);

        /// Executes the primary Apply or Download & Install action for the selected theme.
        #[qinvokable]
        #[cxx_name = "primaryAction"]
        fn primary_action(self: Pin<&mut ThemesModel>);

        /// Handles directional, action, and modal keys for the Eclipse 2.0 Themes workbench.
        #[qinvokable]
        #[cxx_name = "handleWorkbenchKey"]
        fn handle_workbench_key(self: Pin<&mut ThemesModel>, key: i32) -> bool;

        /// Handles gamepad navigation for the Eclipse 2.0 Themes workbench.
        #[qinvokable]
        #[cxx_name = "handleWorkbenchPad"]
        fn handle_workbench_pad(self: Pin<&mut ThemesModel>, button: i32, repeat: bool);

        /// A theme was chosen: the folder the chosen theme's host loads, empty for the reference.
        #[qsignal]
        fn used(self: Pin<&mut ThemesModel>, folder: QString);

        /// The library's look was stored: whether an ES-DE theme draws it, so the library reads its settings again.
        #[qsignal]
        fn restyled(self: Pin<&mut ThemesModel>, esde: bool);

        /// Raised when the Eclipse 2.0 Themes workbench handles a Back press.
        #[qsignal]
        #[cxx_name = "workbenchBacked"]
        fn workbench_backed(self: Pin<&mut ThemesModel>);

        /// Raised when the player activates Open Themes Folder.
        #[qsignal]
        #[cxx_name = "openFolder"]
        fn open_folder(self: Pin<&mut ThemesModel>, path: QString);
    }

    unsafe extern "RustQt" {
        #[inherit]
        #[cxx_name = "beginResetModel"]
        fn begin_reset_model(self: Pin<&mut ThemesModel>);

        #[inherit]
        #[cxx_name = "endResetModel"]
        fn end_reset_model(self: Pin<&mut ThemesModel>);

        #[inherit]
        fn index(self: &ThemesModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(self: Pin<&mut ThemesModel>, top_left: &QModelIndex, bottom_right: &QModelIndex, roles: &QVector_i32);
    }

    impl cxx_qt::Threading for ThemesModel {}
    impl cxx_qt::Initialize for ThemesModel {}
}

pub struct ThemesModelRust {
    platform_library: QString,
    catalog_url: QString,
    built_ins: QStringList,
    open: bool,
    kind: QString,
    kinds: QStringList,
    focused: i32,
    chosen: QString,
    words: QString,
    name: QString,
    line: QString,
    preview: QString,
    findings: QString,
    usable: bool,
    help: i32,
    workbench: QVariant,
    workbench_json: QString,
    cards_json: QString,
    footer_help: QString,
    rows: Vec<Row>,
    store: Option<PathBuf>,
    esde: Option<InUse>,
    asked: u64,
    wb_mode: String,
    wb_format: String,
    wb_compat: String,
    wb_licence: String,
    wb_preview_view: String,
    wb_splash_pool: String,
    wb_selected_id: String,
    wb_notice: String,
    nav: WorkbenchNav,
    catalog: Vec<CatalogTheme>,
    catalog_fetching: bool,
    catalog_fetched: bool,
    in_flight_previews: HashSet<String>,
    failed_previews: HashSet<String>,
    installed_esde_choices: HashMap<String, Vec<Choice>>,
    preview_axis_pos: HashMap<String, [usize; 6]>,
    installing_id: Option<String>,
    install_stage: String,
    install_pct: f64,
    install_words: String,
    checked_cache: HashMap<String, Checked>,
}

impl Default for ThemesModelRust {
    fn default() -> Self {
        let kinds: QList<QString> = themes::KINDS.iter().map(|k| QString::from(*k)).collect();
        ThemesModelRust {
            platform_library: QString::default(),
            catalog_url: QString::default(),
            built_ins: QStringList::default(),
            open: false,
            kind: QString::from(themes::KINDS[0]),
            kinds: QStringList::from(&kinds),
            focused: 0,
            chosen: QString::from(REFERENCE),
            words: QString::default(),
            name: QString::default(),
            line: QString::default(),
            preview: QString::default(),
            findings: QString::default(),
            usable: false,
            help: shown_screen(Screen::ThemesChecked),
            workbench: crate::eclipse_list_model::json_to_variant("{}"),
            workbench_json: QString::from("{}"),
            cards_json: QString::from("[]"),
            footer_help: QString::from("[]"),
            rows: Vec::new(),
            store: None,
            esde: None,
            asked: 0,
            wb_mode: "installed".to_owned(),
            wb_format: "all".to_owned(),
            wb_compat: "all".to_owned(),
            wb_licence: "all".to_owned(),
            wb_preview_view: "home".to_owned(),
            wb_splash_pool: "Eclipse".to_owned(),
            wb_selected_id: String::new(),
            wb_notice: String::new(),
            nav: WorkbenchNav::default(),
            catalog: themes::fallback_catalog(),
            catalog_fetching: false,
            catalog_fetched: false,
            in_flight_previews: HashSet::new(),
            failed_previews: HashSet::new(),
            installed_esde_choices: HashMap::new(),
            preview_axis_pos: HashMap::new(),
            installing_id: None,
            install_stage: String::new(),
            install_pct: 0.0,
            install_words: String::new(),
            checked_cache: HashMap::new(),
        }
    }
}

impl cxx_qt::Initialize for qobject::ThemesModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().on_open_changed(|model| model.read_if_open()).release();
        self.as_mut().on_platform_library_changed(|model| model.read_if_open()).release();
        self.as_mut().on_built_ins_changed(|model| model.read_if_open()).release();
        self.as_mut()
            .on_kind_changed(|mut model| {
                model.as_mut().begin_reset_model();
                model.as_mut().end_reset_model();
                model.refocus();
            })
            .release();
        self.on_focused_changed(|model| model.detail()).release();
    }
}

const ID: i32 = 0;
const NAME: i32 = 1;
const KIND: i32 = 2;
const AUTHOR: i32 = 3;
const API: i32 = 4;
const VARIANTS: i32 = 5;
const PREVIEW: i32 = 6;
const CURRENT: i32 = 7;
const CHECKED: i32 = 8;
const USABLE: i32 = 9;
const LABEL: i32 = 10;
const VALUE: i32 = 11;
const STEPS: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Theme(usize),
    Choice(usize),
}

fn checked_words(checked: &Checked) -> String {
    match checked {
        Checked::Not => String::new(),
        Checked::Running => "checking".to_owned(),
        Checked::Ok => "ok".to_owned(),
        Checked::Findings(found) => found.join("\n"),
    }
}

struct ReadResult {
    listing: Listing,
    esde_choices: HashMap<String, Vec<Choice>>,
    cached_catalog: Option<Vec<CatalogTheme>>,
}

fn read(platform_library: &str, manifests: &[String], allow_loopback: bool) -> ReadResult {
    let platform = Platform::load(platform_library).ok();
    let settings = platform.as_ref().and_then(|p| app_settings(p).ok()).unwrap_or(Value::Null);
    let store = platform.as_ref().and_then(|p| p.directory(DIR_THEMES).ok().flatten());
    let built_ins: Vec<(&str, &str)> = BUILT_IN.iter().copied().zip(manifests.iter().map(String::as_str)).collect();
    let listing = themes::listing(&settings, store.as_deref(), &built_ins);
    let mut esde_choices = HashMap::new();
    if let Some(store_dir) = store.as_deref() {
        for row in listing.rows.iter().filter(|r| r.kind == Kind::Esde) {
            let choices = themes::choices_for_folder(&store_dir.join(&row.id), &settings);
            esde_choices.insert(row.id.clone(), choices);
        }
    }
    let cache_path = themes::catalog_cache_path(store.as_deref());
    let cached_catalog = std::fs::read_to_string(&cache_path)
        .ok()
        .and_then(|s| themes::parse_catalog_json_for(&s, allow_loopback).ok());
    ReadResult { listing, esde_choices, cached_catalog }
}

fn download_bytes(platform: &Arc<Platform>, url: &str, timeout_ms: u64) -> Result<Vec<u8>, String> {
    let download = Download::start(platform, &json!({ "url": url, "timeout_ms": timeout_ms })).map_err(|e| e.to_string())?;
    let mut state = download.wait(500);
    while state == DownloadState::Running {
        state = download.wait(500);
    }
    if state != DownloadState::Done {
        let msg = download
            .failure()
            .ok()
            .flatten()
            .and_then(|v| v["message"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "download failed".to_owned());
        return Err(msg);
    }
    download.body().map_err(|e| e.to_string())?.filter(|b| !b.is_empty()).ok_or_else(|| "empty response".to_owned())
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn axis_order_label(key: &str) -> &'static str {
    match key {
        "Variant" => "Variant",
        "ColorScheme" => "Color Scheme",
        "AspectRatio" => "Aspect Ratio",
        "FontSize" => "Font Size",
        "Transitions" => "Transitions",
        "Language" => "Language",
        _ => "Option",
    }
}

const AXIS_KEYS: [&str; 6] = ["Variant", "ColorScheme", "AspectRatio", "FontSize", "Transitions", "Language"];

impl qobject::ThemesModel {
    fn shown(&self) -> Vec<Item> {
        let kind = self.kind.to_string();
        let mut items = Vec::new();
        for (at, row) in self.rows.iter().enumerate().filter(|(_, r)| themes::KINDS[r.kind.index()] == kind) {
            items.push(Item::Theme(at));
            if let Some(esde) = self.esde.as_ref().filter(|e| row.kind == Kind::Esde && e.id == row.id) {
                items.extend((0..esde.choices.len()).map(Item::Choice));
            }
        }
        items
    }

    fn theme_at(&self, item: Item) -> Option<&Row> {
        match item {
            Item::Theme(at) => self.rows.get(at),
            Item::Choice(_) => self.esde.as_ref().and_then(|e| self.find(&e.id)).map(|at| &self.rows[at]),
        }
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(item) = self.shown().get(index.row() as usize).copied() else { return QVariant::default() };
        let text = |s: &str| QVariant::from(&QString::from(s));
        if let Item::Choice(c) = item {
            let Some(choice) = self.esde.as_ref().and_then(|e| e.choices.get(c)) else { return QVariant::default() };
            return match role {
                ID => text(self.esde.as_ref().map_or("", |e| e.id.as_str())),
                NAME | LABEL => text(choice.label),
                KIND => text(themes::KINDS[Kind::Esde.index()]),
                VALUE => text(choice.value()),
                CURRENT | USABLE => QVariant::from(&false),
                STEPS => QVariant::from(&true),
                _ => text(""),
            };
        }
        let Some(row) = self.theme_at(item) else { return QVariant::default() };
        match role {
            ID => text(&row.id),
            NAME | LABEL => text(&row.name),
            KIND => text(themes::KINDS[row.kind.index()]),
            AUTHOR => text(&row.author),
            API => text(&row.api),
            VARIANTS => text(&row.variants),
            PREVIEW => text(&row.preview),
            CURRENT => QVariant::from(&row.current),
            CHECKED => text(&checked_words(&row.checked)),
            USABLE => QVariant::from(&row.usable()),
            VALUE => text(&row.value()),
            STEPS => QVariant::from(&false),
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        let names = [
            (ID, "id"),
            (NAME, "name"),
            (KIND, "kind"),
            (AUTHOR, "author"),
            (API, "api"),
            (VARIANTS, "variants"),
            (PREVIEW, "preview"),
            (CURRENT, "current"),
            (CHECKED, "checked"),
            (USABLE, "usable"),
            (LABEL, "label"),
            (VALUE, "value"),
            (STEPS, "steps"),
        ];
        for (role, name) in names {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.shown().len() as i32
    }

    fn read_if_open(self: Pin<&mut Self>) {
        if self.open {
            self.refresh();
        }
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        let asked = self.asked + 1;
        self.as_mut().rust_mut().asked = asked;
        let library = self.platform_library.to_string();
        let manifests: Vec<String> = self.built_ins.iter().map(|m| m.to_string()).collect();
        let allow_loopback = self.allow_loopback();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:refresh", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let result = read(&library, &manifests, allow_loopback);
            let _ = qt.queue(move |model| model.take(asked, result));
        });
    }

    fn take(mut self: Pin<&mut Self>, asked: u64, mut result: ReadResult) {
        if asked != self.asked {
            return;
        }
        for row in &mut result.listing.rows {
            if row.checked == Checked::Not {
                if let Some(cached) = self.checked_cache.get(&row.id) {
                    row.checked = cached.clone();
                } else if let Some(before) = self.rows.iter().find(|r| r.id == row.id && r.kind == row.kind) {
                    row.checked = before.checked.clone();
                }
            }
        }
        self.as_mut().begin_reset_model();
        {
            let mut r = self.as_mut().rust_mut();
            r.rows = result.listing.rows;
            r.store = result.listing.store;
            r.esde = result.listing.esde;
            r.wb_splash_pool = result.listing.splash_pool;
            r.installed_esde_choices = result.esde_choices;
            if let Some(cat) = result.cached_catalog {
                if !r.catalog_fetched {
                    r.catalog = cat;
                }
            }
        }
        self.as_mut().end_reset_model();
        self.as_mut().refocus();
        let (chosen, words) = (QString::from(result.listing.chosen.as_str()), QString::from(result.listing.words.as_str()));
        if self.chosen != chosen {
            self.as_mut().rust_mut().chosen = chosen;
            self.as_mut().chosen_changed();
        }
        if self.words != words {
            self.as_mut().rust_mut().words = words;
            self.as_mut().words_changed();
        }
        self.as_mut().detail();
        self.as_mut().ensure_catalog_fetched();
        self.sync_workbench();
    }

    fn allow_loopback(&self) -> bool {
        themes::is_loopback_url(&self.catalog_url.to_string())
    }

    fn ensure_catalog_fetched(mut self: Pin<&mut Self>) {
        if self.catalog_fetching || self.catalog_fetched {
            return;
        }
        let override_url = self.catalog_url.to_string();
        if override_url.eq_ignore_ascii_case("offline") || std::env::var_os("EMUSEN_OFFLINE").is_some() {
            return;
        }
        let library = self.platform_library.to_string();
        if library.is_empty() {
            return;
        }
        let allow_loopback = themes::is_loopback_url(&override_url);
        let url = if override_url.trim().is_empty() {
            themes::CATALOG_URL.to_owned()
        } else {
            override_url
        };
        let cache_path = themes::catalog_cache_path(self.store.as_deref());
        self.as_mut().rust_mut().catalog_fetching = true;
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:catalog", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let fetched = Platform::load(&library)
                .map(Arc::new)
                .map_err(|e| e.to_string())
                .and_then(|p| download_bytes(&p, &url, 15_000))
                .and_then(|bytes| {
                    let text = String::from_utf8(bytes.clone()).map_err(|e| e.to_string())?;
                    let parsed = themes::parse_catalog_json_for(&text, allow_loopback)?;
                    let _ = themes::write_file_atomic(&cache_path, &bytes);
                    Ok(parsed)
                });
            let _ = qt.queue(move |model| model.take_catalog(fetched));
        });
    }

    fn take_catalog(mut self: Pin<&mut Self>, result: Result<Vec<CatalogTheme>, String>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.catalog_fetching = false;
            if let Ok(entries) = result {
                r.catalog = entries;
                r.catalog_fetched = true;
            }
        }
        self.sync_workbench();
    }

    fn refocus(mut self: Pin<&mut Self>) {
        self.as_mut().set_focused(0);
        self.detail();
    }

    fn rows_changed(mut self: Pin<&mut Self>) {
        let count = self.shown().len() as i32;
        if count > 0 {
            let (first, last) = (self.index(0, 0, &QModelIndex::default()), self.index(count - 1, 0, &QModelIndex::default()));
            self.as_mut().data_changed(&first, &last, &QVector::<i32>::default());
        }
        self.detail();
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }

    fn folder_of(&self, row: &Row) -> Option<PathBuf> {
        self.store.as_ref().filter(|_| !themes::is_built_in(&row.id)).map(|s| s.join(&row.id))
    }

    fn catalog_entry(&self, id: &str) -> Option<&CatalogTheme> {
        themes::find_catalog_entry(&self.catalog, id)
    }

    /// Collects resolved screenshots for a theme id (local files + cached catalog screenshots) and any missing remote URLs to fetch.
    fn screenshots_for(&self, id: &str) -> (Vec<Value>, Vec<(usize, String, PathBuf)>) {
        let mut raw_shots: Vec<(String, String, bool)> = Vec::new();
        if let Some(at) = self.find(id) {
            let row = &self.rows[at];
            if row.kind == Kind::EmuSen {
                if let Some(pos) = BUILT_IN.iter().position(|b| *b == row.id) {
                    if let Some(manifest) = self.built_ins.get(pos as isize) {
                        for s in themes::package_previews(&manifest.to_string(), &themes::built_in_folder(&row.id)) {
                            raw_shots.push((s.image, s.caption, true));
                        }
                    }
                } else if let Some(folder) = self.folder_of(row) {
                    let manifest = std::fs::read_to_string(folder.join("theme.json")).unwrap_or_default();
                    for s in themes::package_previews(&manifest, &folder.to_string_lossy()) {
                        raw_shots.push((s.image, s.caption, true));
                    }
                }
            } else if let Some(folder) = self.folder_of(row) {
                for s in themes::local_esde_previews(&folder) {
                    raw_shots.push((s.image, s.caption, true));
                }
            }
        }
        let mut cache_id = id.to_owned();
        if raw_shots.is_empty() {
            if let Some(cat) = self.catalog_entry(id) {
                cache_id = cat.id.clone();
                for s in &cat.screenshots {
                    raw_shots.push((s.image.clone(), s.caption.clone(), false));
                }
            }
        }
        let allow_loopback = self.allow_loopback();
        let store = self.store.as_deref();
        let mut out = Vec::with_capacity(raw_shots.len());
        let mut missing = Vec::new();
        for (idx, (src, caption, is_local)) in raw_shots.into_iter().enumerate() {
            if is_local {
                out.push(json!({ "index": idx, "image": src, "caption": caption, "loading": false }));
            } else if themes::is_allowed_screenshot_url(&src, allow_loopback) {
                let dest = themes::preview_cache_file(store, &cache_id, idx, &src);
                if dest.is_file() && std::fs::metadata(&dest).is_ok_and(|m| m.len() > 0) {
                    let url = crate::game_model::cover_url(&dest.to_string_lossy());
                    out.push(json!({ "index": idx, "image": url, "caption": caption, "loading": false }));
                } else {
                    let failed = self.failed_previews.contains(&src);
                    out.push(json!({ "index": idx, "image": "", "caption": caption, "loading": !failed }));
                    if !failed && !self.in_flight_previews.contains(&src) {
                        missing.push((idx, src, dest));
                    }
                }
            }
        }
        (out, missing)
    }

    fn queue_preview_downloads(mut self: Pin<&mut Self>, jobs: Vec<(String, PathBuf)>) {
        if jobs.is_empty() {
            return;
        }
        let override_url = self.catalog_url.to_string();
        if override_url.eq_ignore_ascii_case("offline") || std::env::var_os("EMUSEN_OFFLINE").is_some() {
            return;
        }
        let allow_loopback = themes::is_loopback_url(&override_url);
        let library = self.platform_library.to_string();
        if library.is_empty() {
            return;
        }
        let mut batch = Vec::new();
        {
            let mut r = self.as_mut().rust_mut();
            for (url, dest) in jobs {
                if themes::is_allowed_screenshot_url(&url, allow_loopback)
                    && !r.in_flight_previews.contains(&url)
                    && !r.failed_previews.contains(&url)
                {
                    r.in_flight_previews.insert(url.clone());
                    batch.push((url, dest));
                }
            }
        }
        if batch.is_empty() {
            return;
        }
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:previews", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let Ok(platform) = Platform::load(&library).map(Arc::new) else {
                let failed: Vec<String> = batch.into_iter().map(|(u, _)| u).collect();
                let _ = qt.queue(move |model| model.finish_preview_batch(Vec::new(), failed));
                return;
            };
            for (url, dest) in batch {
                let (done_one, failed_one) = match download_bytes(&platform, &url, 12_000) {
                    Ok(bytes) if themes::write_file_atomic(&dest, &bytes).is_ok() => (vec![url], Vec::new()),
                    _ => (Vec::new(), vec![url]),
                };
                let _ = qt.queue(move |model| model.finish_preview_batch(done_one, failed_one));
            }
        });
    }

    fn finish_preview_batch(mut self: Pin<&mut Self>, done: Vec<String>, failed: Vec<String>) {
        let changed = !done.is_empty() || !failed.is_empty();
        {
            let mut r = self.as_mut().rust_mut();
            for u in &done {
                r.in_flight_previews.remove(u);
            }
            for u in failed {
                r.in_flight_previews.remove(&u);
                r.failed_previews.insert(u);
            }
        }
        if changed {
            self.sync_workbench();
        }
    }

    pub fn use_theme(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        let Some(at) = self.find(&id) else { return };
        if !self.rows[at].usable() {
            if self.rows[at].checked == Checked::Not {
                self.as_mut().rust_mut().wb_notice = "Checking theme before apply…".to_owned();
                self.as_mut().check(&QString::from(id.as_str()));
            }
            return;
        }
        let kind = self.rows[at].kind;
        let folder = self.folder_of(&self.rows[at]);
        let root = folder.as_deref().map(emusen_esde::check::theme_root);
        let saved = Platform::load(self.platform_library.to_string()).map_err(|e| e.to_string()).and_then(|p| {
            change_app_settings(&p, |settings| match (kind, &root) {
                (Kind::Esde, Some(root)) => themes::choose_esde(settings, root),
                _ => themes::choose_own(settings, &id),
            })
        });
        let settings = match saved {
            Ok(settings) => settings,
            Err(words) => return self.say(format!("The theme could not be stored: {words}")),
        };
        self.as_mut().begin_reset_model();
        let store = self.store.clone();
        let esde = themes::mark(&mut self.as_mut().rust_mut().rows, &settings, store.as_deref());
        self.as_mut().rust_mut().esde = esde;
        self.as_mut().end_reset_model();
        let focused = self.shown().iter().position(|&i| i == Item::Theme(at)).unwrap_or(0) as i32;
        self.as_mut().rust_mut().wb_selected_id = id.clone();
        self.as_mut().set_focused(focused);
        let chosen = QString::from(themes::chosen_of(&settings).as_str());
        if self.chosen != chosen {
            self.as_mut().rust_mut().chosen = chosen;
            self.as_mut().chosen_changed();
        }
        self.as_mut().say(String::new());
        self.as_mut().detail();
        self.as_mut().sync_workbench();
        if kind == Kind::EmuSen {
            let folder = themes::resolve(&id, self.store.as_deref()).host_folder();
            self.as_mut().used(QString::from(folder.as_str()));
        }
        self.restyled(kind == Kind::Esde);
    }

    pub fn step(mut self: Pin<&mut Self>, row: i32, by: i32) {
        let Some(Item::Choice(c)) = self.shown().get(row.max(0) as usize).copied() else { return };
        self.as_mut().step_choice_inner(c, by);
        let index = self.index(row, 0, &QModelIndex::default());
        self.as_mut().data_changed(&index, &index, &QVector::<i32>::default());
        self.as_mut().detail();
        self.as_mut().sync_workbench();
        self.restyled(true);
    }

    fn step_choice_inner(mut self: Pin<&mut Self>, c: usize, by: i32) -> bool {
        let Some(esde) = self.esde.as_ref() else { return false };
        let Some(mut choice) = esde.choices.get(c).cloned() else { return false };
        let root = esde.root.clone();
        let id = esde.id.clone();
        let value = choice.step(by).to_owned();
        let saved = Platform::load(self.platform_library.to_string())
            .map_err(|e| e.to_string())
            .and_then(|p| change_app_settings(&p, |settings| themes::store_choice(settings, &root, choice.key, &value)));
        match saved {
            Ok(_) => {
                let mut r = self.as_mut().rust_mut();
                if let Some(esde) = r.esde.as_mut() {
                    esde.choices[c] = choice.clone();
                }
                if let Some(list) = r.installed_esde_choices.get_mut(&id) {
                    if let Some(slot) = list.iter_mut().find(|ch| ch.key == choice.key) {
                        *slot = choice;
                    }
                }
                true
            }
            Err(words) => {
                self.say(format!("The choice could not be stored: {words}"));
                false
            }
        }
    }

    fn step_installed_esde_axis(mut self: Pin<&mut Self>, id: &str, key: &str, by: i32) -> bool {
        let Some(at) = self.find(id) else { return false };
        let Some(folder) = self.folder_of(&self.rows[at]) else { return false };
        let root = emusen_esde::check::theme_root(&folder);
        let Some(mut choice) = self.installed_esde_choices.get(id).and_then(|v| v.iter().find(|c| c.key == key)).cloned() else {
            return false;
        };
        let value = choice.step(by).to_owned();
        let saved = Platform::load(self.platform_library.to_string())
            .map_err(|e| e.to_string())
            .and_then(|p| change_app_settings(&p, |settings| themes::store_choice(settings, &root, choice.key, &value)));
        match saved {
            Ok(_) => {
                let is_active = self.esde.as_ref().is_some_and(|e| e.id == id);
                {
                    let mut r = self.as_mut().rust_mut();
                    if let Some(list) = r.installed_esde_choices.get_mut(id) {
                        if let Some(slot) = list.iter_mut().find(|ch| ch.key == choice.key) {
                            *slot = choice.clone();
                        }
                    }
                    if let Some(esde) = r.esde.as_mut().filter(|e| e.id == id) {
                        if let Some(slot) = esde.choices.iter_mut().find(|ch| ch.key == choice.key) {
                            *slot = choice;
                        }
                    }
                }
                if is_active {
                    self.as_mut().rows_changed();
                    self.as_mut().restyled(true);
                }
                true
            }
            Err(words) => {
                self.say(format!("The choice could not be stored: {words}"));
                false
            }
        }
    }

    fn say(mut self: Pin<&mut Self>, words: String) {
        let words = QString::from(words.as_str());
        if self.words != words {
            self.as_mut().rust_mut().words = words;
            self.words_changed();
        }
    }

    pub fn check(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        let Some(at) = self.find(&id) else { return };
        let row = &self.rows[at];
        let Some(folder) = self.folder_of(row).filter(|_| row.checked != Checked::Running) else { return };
        let kind: Kind = row.kind;
        self.as_mut().rust_mut().rows[at].checked = Checked::Running;
        self.as_mut().rows_changed();
        self.as_mut().sync_workbench();
        let qt = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:check", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let checked = themes::check(kind, &folder);
            let _ = qt.queue(move |model| model.checked(id, checked));
        });
    }

    fn checked(mut self: Pin<&mut Self>, id: String, checked: Checked) {
        self.as_mut().rust_mut().checked_cache.insert(id.clone(), checked.clone());
        let Some(at) = self.find(&id) else { return };
        self.as_mut().rust_mut().rows[at].checked = checked;
        self.as_mut().rows_changed();
        self.sync_workbench();
    }

    fn focused_id(&self) -> Option<QString> {
        let item = self.shown().get(self.focused.max(0) as usize).copied()?;
        self.theme_at(item).map(|r| QString::from(r.id.as_str()))
    }

    pub fn act(self: Pin<&mut Self>, key: &QString) {
        if let Some(id) = self.focused_id().filter(|_| key.to_string() == crate::help::CHECK) {
            self.check(&id);
        }
    }

    pub fn accept(self: Pin<&mut Self>) {
        let focused = self.focused;
        if let Some(Item::Choice(_)) = self.shown().get(focused.max(0) as usize) {
            return self.step(focused, 1);
        }
        if let Some(id) = self.focused_id() {
            self.use_theme(&id);
        }
    }

    fn detail(mut self: Pin<&mut Self>) {
        let item = self.shown().get(self.focused.max(0) as usize).copied();
        let row = item.and_then(|i| self.theme_at(i)).cloned();
        let (name, line, preview, findings, usable) = match &row {
            Some(r) => (r.name.clone(), r.line(), r.preview.clone(), r.findings(), r.usable()),
            None => Default::default(),
        };
        let help = shown_screen(match item {
            Some(Item::Choice(_)) => Screen::ThemesChoice,
            _ if usable => Screen::Themes,
            _ => Screen::ThemesChecked,
        });
        let (name, line, preview, findings) = (QString::from(name.as_str()), QString::from(line.as_str()), QString::from(preview.as_str()), QString::from(findings.as_str()));
        if self.name != name {
            self.as_mut().rust_mut().name = name;
            self.as_mut().name_changed();
        }
        if self.line != line {
            self.as_mut().rust_mut().line = line;
            self.as_mut().line_changed();
        }
        if self.preview != preview {
            self.as_mut().rust_mut().preview = preview;
            self.as_mut().preview_changed();
        }
        if self.findings != findings {
            self.as_mut().rust_mut().findings = findings;
            self.as_mut().findings_changed();
        }
        if self.usable != usable {
            self.as_mut().rust_mut().usable = usable;
            self.as_mut().usable_changed();
        }
        if self.help != help {
            self.as_mut().rust_mut().help = help;
            self.as_mut().help_changed();
        }
    }

    fn mode_compat_counts(&self) -> (usize, usize, usize, usize) {
        if self.wb_mode == "catalog" {
            let total = self.catalog.len();
            let verified = self.catalog.iter().filter(|c| c.compat.eq_ignore_ascii_case("verified")).count();
            let compatible = self.catalog.iter().filter(|c| c.compat.eq_ignore_ascii_case("compatible")).count();
            let experimental = self.catalog.iter().filter(|c| c.compat.eq_ignore_ascii_case("experimental")).count();
            (total, verified, compatible, experimental)
        } else {
            let total = self.rows.len();
            let verified = self.rows.iter().filter(|r| r.checked == Checked::Ok).count();
            let experimental = self.rows.iter().filter(|r| matches!(r.checked, Checked::Findings(_))).count();
            let compatible = total.saturating_sub(verified + experimental);
            (total, verified, compatible, experimental)
        }
    }

    fn filtered_cards(&self) -> Vec<Value> {
        let fmt = self.wb_format.as_str();
        let cmp = self.wb_compat.as_str();
        let lic = self.wb_licence.as_str();
        let licence_matches = |l: &str| match lic {
            "oss" => l.contains("MIT") || l.contains("GPL") || l.contains("CC0") || l.contains("Built-In"),
            "nc" => l.contains("NC"),
            _ => true,
        };
        if self.wb_mode == "catalog" {
            let installed_map: HashMap<&str, &Row> = self.rows.iter().map(|r| (r.id.as_str(), r)).collect();
            return self
                .catalog
                .iter()
                .filter(|c| {
                    (fmt == "all" || fmt == "esde")
                        && (cmp == "all" || c.compat.eq_ignore_ascii_case(cmp))
                        && licence_matches(&c.licence)
                })
                .map(|c| {
                    let inst_row = installed_map.get(c.id.as_str()).copied();
                    let is_inst = inst_row.is_some();
                    let in_use = inst_row.is_some_and(|r| r.current);
                    let usable = inst_row.is_some_and(Row::usable);
                    let preview = c
                        .screenshots
                        .first()
                        .and_then(|s| {
                            let dest = themes::preview_cache_file(self.store.as_deref(), &c.id, 0, &s.image);
                            (dest.is_file() && std::fs::metadata(&dest).is_ok_and(|m| m.len() > 0))
                                .then(|| crate::game_model::cover_url(&dest.to_string_lossy()))
                        })
                        .unwrap_or_default();
                    let variant_label = c.variants.first().map(String::as_str).unwrap_or("Default");
                    let scheme_label = c.color_schemes.first().map(String::as_str).unwrap_or("Dark");
                    let short_commit = if c.commit.len() >= 7 { &c.commit[..7] } else { c.commit.as_str() };
                    let commit_seg = if short_commit.is_empty() { "main" } else { short_commit };
                    let findings = if !c.notes.is_empty() {
                        c.notes.clone()
                    } else {
                        format!("{} · ES-DE Survey", themes::rating_badge(&c.rating))
                    };
                    json!({
                        "id": c.id,
                        "name": c.name,
                        "author": c.author,
                        "format": "ES-DE (.xml)",
                        "isEsde": true,
                        "licence": c.licence,
                        "compat": c.compat,
                        "rating": c.rating,
                        "ratingBadge": themes::rating_badge(&c.rating),
                        "variants": variant_label,
                        "scheme": scheme_label,
                        "preview": preview,
                        "current": in_use,
                        "usable": usable,
                        "installed": is_inst,
                        "line": format!("{} · {} · {}", c.author, commit_seg, c.licence),
                        "findings": findings,
                        "accent": c.accent,
                        "shotCount": c.screenshots.len(),
                    })
                })
                .collect();
        }
        self.rows
            .iter()
            .filter(|r| {
                let is_esde = r.kind == Kind::Esde;
                let fmt_ok = match fmt {
                    "qml" => !is_esde,
                    "esde" => is_esde,
                    _ => true,
                };
                let compat_label = match &r.checked {
                    Checked::Ok => "verified",
                    Checked::Findings(_) => "experimental",
                    _ => "compatible",
                };
                let cmp_ok = cmp == "all" || cmp == compat_label;
                fmt_ok && cmp_ok && licence_matches(&r.licence)
            })
            .map(|r| {
                let is_esde = r.kind == Kind::Esde;
                let compat = match &r.checked {
                    Checked::Ok => "Verified",
                    Checked::Findings(_) => "Experimental",
                    _ => "Compatible",
                };
                let cat = self.catalog_entry(&r.id);
                let accent = if r.id == "eclipse" {
                    "#F3C9D2"
                } else if r.id == "emusen" {
                    "#45C49E"
                } else if let Some(c) = cat {
                    c.accent.as_str()
                } else if is_esde {
                    "#60A5FA"
                } else {
                    "#A78BFA"
                };
                let mut preview = r.preview.clone();
                if preview.is_empty() {
                    if let Some(c) = cat {
                        if let Some(s) = c.screenshots.first() {
                            let dest = themes::preview_cache_file(self.store.as_deref(), &c.id, 0, &s.image);
                            if dest.is_file() && std::fs::metadata(&dest).is_ok_and(|m| m.len() > 0) {
                                preview = crate::game_model::cover_url(&dest.to_string_lossy());
                            }
                        }
                    }
                }
                let author = if !r.author.is_empty() {
                    r.author.as_str()
                } else if let Some(c) = cat {
                    c.author.as_str()
                } else {
                    "Community"
                };
                let licence = if r.licence != "ES-DE" && !r.licence.is_empty() {
                    r.licence.as_str()
                } else if let Some(c) = cat {
                    c.licence.as_str()
                } else {
                    "ES-DE"
                };
                json!({
                    "id": r.id,
                    "name": r.name,
                    "author": author,
                    "format": if is_esde { "ES-DE (.xml)" } else { "EmuSen QML" },
                    "isEsde": is_esde,
                    "licence": licence,
                    "compat": compat,
                    "rating": if compat == "Verified" { "full" } else if compat == "Experimental" { "fails" } else { "major" },
                    "ratingBadge": if r.current { "Active" } else if compat == "Verified" { "Verified Clean" } else { compat },
                    "variants": if r.variants.is_empty() { "Default" } else { r.variants.as_str() },
                    "scheme": if r.id == "eclipse" { "Night / Dawn / Dusk" } else { "Dark" },
                    "preview": preview,
                    "current": r.current,
                    "usable": r.usable(),
                    "installed": true,
                    "line": r.line(),
                    "findings": r.findings(),
                    "accent": accent,
                    "shotCount": cat.map_or(if preview.is_empty() { 0 } else { 1 }, |c| c.screenshots.len().max(if preview.is_empty() { 0 } else { 1 })),
                })
            })
            .collect()
    }

    fn build_axes_for(&self, sel: &Value) -> Vec<(Value, bool)> {
        let sel_id = sel["id"].as_str().unwrap_or("");
        let esde_choices = self
            .esde
            .as_ref()
            .filter(|e| e.id == sel_id)
            .map(|e| e.choices.as_slice())
            .or_else(|| self.installed_esde_choices.get(sel_id).map(Vec::as_slice));
        let cat = self.catalog_entry(sel_id);
        let preview_pos = self.preview_axis_pos.get(sel_id).copied().unwrap_or([0; 6]);
        let mut out = Vec::with_capacity(6);
        for (idx, key) in AXIS_KEYS.iter().enumerate() {
            let label = axis_order_label(key);
            if let Some(choice) = esde_choices.and_then(|list| list.iter().find(|c| c.key == *key)) {
                let val = choice.value();
                let editable = choice.options.len() > 1;
                let display = if editable { format!("{val} \u{25C0}\u{25B6}") } else { val.to_owned() };
                out.push((
                    json!({ "index": idx, "key": key, "label": label, "value": val, "displayValue": display, "editable": editable }),
                    editable,
                ));
                continue;
            }
            let opts: Vec<String> = match (cat, *key) {
                (Some(c), "Variant") => c.variants.clone(),
                (Some(c), "ColorScheme") => c.color_schemes.clone(),
                (Some(c), "AspectRatio") => c.aspect_ratios.clone(),
                (Some(c), "FontSize") => c.font_sizes.clone(),
                (Some(c), "Transitions") => c.transitions.clone(),
                (Some(c), "Language") => c.languages.clone(),
                _ => Vec::new(),
            };
            if !opts.is_empty() {
                let pos = preview_pos[idx] % opts.len();
                let val = opts[pos].as_str();
                let editable = opts.len() > 1;
                let display = if editable { format!("{val} \u{25C0}\u{25B6}") } else { val.to_owned() };
                out.push((
                    json!({ "index": idx, "key": key, "label": label, "value": val, "displayValue": display, "editable": editable }),
                    editable,
                ));
                continue;
            }
            let fallback = match *key {
                "Variant" => sel["variants"].as_str().unwrap_or("Default"),
                "ColorScheme" => sel["scheme"].as_str().unwrap_or("Dark"),
                "AspectRatio" => "Automatic",
                "FontSize" => "Default",
                "Transitions" => "Slide",
                "Language" => "English",
                _ => "Default",
            };
            out.push((
                json!({ "index": idx, "key": key, "label": label, "value": fallback, "displayValue": fallback, "editable": false }),
                false,
            ));
        }
        out
    }

    fn inspector_rows_for(&self, sel: &Value, axes: &[(Value, bool)]) -> Vec<InspectorRowKind> {
        let installed = sel["installed"].as_bool().unwrap_or(false);
        let mut rows = Vec::with_capacity(12);
        rows.push(InspectorRowKind::PreviewStage);
        rows.push(InspectorRowKind::PreviewMode);
        for (idx, (_, editable)) in axes.iter().enumerate() {
            rows.push(InspectorRowKind::Axis { index: idx, editable: *editable });
        }
        rows.push(InspectorRowKind::ActionFullPreview);
        if installed {
            rows.push(InspectorRowKind::ActionVerify);
        }
        rows.push(InspectorRowKind::ActionPrimary);
        rows.push(InspectorRowKind::ActionOpenFolder);
        rows
    }

    fn build_footer_help(&self, sel: &Value) -> Vec<Value> {
        if self.nav.modal_open {
            let installed = sel["installed"].as_bool().unwrap_or(false);
            let in_use = sel["current"].as_bool().unwrap_or(false);
            let action = if !installed {
                "Download & Install"
            } else if in_use {
                "Active Theme"
            } else {
                "Apply Theme"
            };
            return vec![
                help_pair(UiButton::PageUp, UiButton::PageDown, "Screenshots", true),
                help_entry(UiButton::Accept, action, true),
                help_entry(UiButton::Back, "Close Preview", true),
            ];
        }
        match self.nav.zone {
            0 => vec![
                help_entry(UiButton::Accept, "Apply Filter", true),
                help_entry(UiButton::Right, "Theme Cards", true),
                help_pair(UiButton::PageUp, UiButton::PageDown, "Installed / Catalog", true),
                help_entry(UiButton::Back, "Back", true),
            ],
            2 => vec![
                help_entry(UiButton::Accept, "Activate / Step", true),
                help_entry(UiButton::Search, "Full Preview", true),
                help_pair(UiButton::PageUp, UiButton::PageDown, "Installed / Catalog", true),
                help_entry(UiButton::Back, "Back", true),
            ],
            _ => {
                let is_catalog = self.wb_mode == "catalog";
                let installed = sel["installed"].as_bool().unwrap_or(false);
                if is_catalog && !installed {
                    vec![
                        help_entry(UiButton::Accept, "Full Preview", true),
                        help_entry(UiButton::Screensaver, "Download & Install", true),
                        help_pair(UiButton::PageUp, UiButton::PageDown, "Installed / Catalog", true),
                        help_entry(UiButton::Back, "Back", true),
                    ]
                } else {
                    vec![
                        help_entry(UiButton::Accept, "Apply Theme", true),
                        help_entry(UiButton::Search, "Full Preview", true),
                        help_entry(UiButton::Screensaver, "Verify Clean", true),
                        help_pair(UiButton::PageUp, UiButton::PageDown, "Installed / Catalog", true),
                        help_entry(UiButton::Back, "Back", true),
                    ]
                }
            }
        }
    }

    fn sync_workbench(mut self: Pin<&mut Self>) {
        let mut cards = self.filtered_cards();
        let selected_idx = cards
            .iter()
            .position(|c| c["id"].as_str() == Some(self.wb_selected_id.as_str()))
            .unwrap_or(0);
        if let Some(sel) = cards.get(selected_idx) {
            if let Some(id) = sel["id"].as_str() {
                if self.wb_selected_id != id {
                    let mut r = self.as_mut().rust_mut();
                    r.wb_selected_id = id.to_owned();
                    r.nav.modal_shot = 0;
                }
            }
        }
        let zone = self.nav.zone;
        let modal_open = self.nav.modal_open;
        let installing_id = self.installing_id.clone();
        let install_stage = self.install_stage.clone();
        let install_pct = self.install_pct;
        let install_words = self.install_words.clone();

        for (i, card) in cards.iter_mut().enumerate() {
            let is_sel = i == selected_idx;
            let card_id = card["id"].as_str().unwrap_or("").to_owned();
            let name = card["name"].as_str().unwrap_or("").to_owned();
            let fmt_str = card["format"].as_str().unwrap_or("").to_owned();
            let author = card["author"].as_str().unwrap_or("").to_owned();
            let variants = card["variants"].as_str().unwrap_or("Default").to_owned();
            let scheme = card["scheme"].as_str().unwrap_or("Dark").to_owned();
            let in_use = card["current"].as_bool().unwrap_or(false);
            let installed = card["installed"].as_bool().unwrap_or(false);
            let verified = card["compat"].as_str() == Some("Verified");
            let experimental = card["compat"].as_str() == Some("Experimental");
            let is_installing = installing_id.as_deref() == Some(card_id.as_str());
            card["selected"] = json!(is_sel);
            card["focused"] = json!(is_sel && zone == 1 && !modal_open);
            card["index"] = json!(i);
            card["objectName"] = json!(format!("themeCard.{i}"));
            card["badgeLabel"] = json!(if in_use {
                "In Use"
            } else if installed && self.wb_mode == "catalog" {
                "Installed"
            } else {
                fmt_str.as_str()
            });
            card["authorLine"] = json!(format!("by {author}"));
            card["isVerified"] = json!(verified);
            card["isExperimental"] = json!(experimental);
            card["previewHeading"] = json!(format!("\u{2022} {name} \u{00B7} {fmt_str}"));
            card["previewSub"] = json!(format!("{variants} \u{00B7} {scheme}"));
            card["gamelistCaption"] = json!(format!("Gamelist Stage \u{00B7} {name}"));
            card["installing"] = json!(is_installing);
            card["primaryActionLabel"] = json!(if is_installing {
                if install_stage == "extracting" { "Extracting\u{2026}" } else { "Downloading\u{2026}" }
            } else if !installed {
                "Download & Install"
            } else if in_use {
                "Active Theme \u{2713}"
            } else {
                "Apply Theme"
            });
        }

        let selected = cards.get(selected_idx).cloned().unwrap_or(Value::Null);
        let sel_id = selected["id"].as_str().unwrap_or("").to_owned();
        let (mut sel_shots, mut missing_downloads) = if sel_id.is_empty() {
            (Vec::new(), Vec::new())
        } else {
            self.screenshots_for(&sel_id)
        };

        // Queue first-screenshot downloads for cards missing previews in both installed and catalog modes.
        let mut bg_jobs: Vec<(String, PathBuf)> = Vec::new();
        let mut queued_urls: HashSet<String> = HashSet::new();
        for (_, url, dest) in missing_downloads.drain(..) {
            if queued_urls.insert(url.clone()) {
                bg_jobs.push((url, dest));
            }
        }
        if !cards.is_empty() {
            let allow_loopback = self.allow_loopback();
            let store = self.store.as_deref();
            let range = if self.wb_mode == "catalog" {
                selected_idx.saturating_sub(2)..(selected_idx + 12).min(cards.len())
            } else {
                0..cards.len()
            };
            for card in &cards[range] {
                if !card["preview"].as_str().unwrap_or("").is_empty() {
                    continue;
                }
                if let Some(cid) = card["id"].as_str() {
                    if let Some(cat) = self.catalog_entry(cid) {
                        if let Some(s) = cat.screenshots.first() {
                            if themes::is_allowed_screenshot_url(&s.image, allow_loopback) {
                                let dest = themes::preview_cache_file(store, &cat.id, 0, &s.image);
                                let has_file = dest.is_file() && std::fs::metadata(&dest).is_ok_and(|m| m.len() > 0);
                                if !has_file
                                    && !self.in_flight_previews.contains(&s.image)
                                    && !self.failed_previews.contains(&s.image)
                                    && queued_urls.insert(s.image.clone())
                                {
                                    bg_jobs.push((s.image.clone(), dest));
                                }
                            }
                        }
                    }
                }
            }
        }

        let axes_built = self.build_axes_for(&selected);
        let inspector_rows = self.inspector_rows_for(&selected, &axes_built);
        self.as_mut().rust_mut().nav.clamp_inspector(inspector_rows.len());
        let insp_focus = self.nav.inspector_idx as usize;
        let insp_active = zone == 2 && !modal_open;
        let focused_insp = insp_active.then(|| inspector_rows.get(insp_focus).copied()).flatten();

        let axes: Vec<Value> = axes_built
            .into_iter()
            .enumerate()
            .map(|(idx, (mut obj, _))| {
                obj["focused"] = json!(matches!(focused_insp, Some(InspectorRowKind::Axis { index, .. }) if index == idx));
                obj
            })
            .collect();

        let f_active = zone == 0 && !modal_open;
        let f_idx = self.nav.filter_idx;
        let format_chips = [("all", "All Formats"), ("qml", "EmuSen QML"), ("esde", "ES-DE (.xml)")]
            .iter()
            .enumerate()
            .map(|(i, (k, l))| json!({ "key": k, "label": l, "active": self.wb_format == *k, "focused": f_active && f_idx == i as i32 }))
            .collect::<Vec<_>>();
        let (all_n, ver_n, cmp_n, exp_n) = self.mode_compat_counts();
        let compat_chips = [
            ("all", format!("All ({all_n})")),
            ("verified", format!("Verified Clean ({ver_n})")),
            ("compatible", format!("Compatible ({cmp_n})")),
            ("experimental", format!("Experimental ({exp_n})")),
        ]
        .iter()
        .enumerate()
        .map(|(i, (k, l))| json!({ "key": k, "label": l, "active": self.wb_compat == *k, "focused": f_active && f_idx == (3 + i) as i32 }))
        .collect::<Vec<_>>();
        let licence_chips = [
            ("all", "All Licences"),
            ("oss", "Open Source (MIT/GPL/CC0)"),
            ("nc", "Non-Commercial (CC BY-NC-SA)"),
        ]
        .iter()
        .enumerate()
        .map(|(i, (k, l))| json!({ "key": k, "label": l, "active": self.wb_licence == *k, "focused": f_active && f_idx == (7 + i) as i32 }))
        .collect::<Vec<_>>();
        let splash_chips = ["Eclipse", "Moonrise"]
            .iter()
            .enumerate()
            .map(|(i, k)| json!({ "key": k, "label": k, "active": self.wb_splash_pool == *k, "focused": f_active && f_idx == (10 + i) as i32 }))
            .collect::<Vec<_>>();
        let preview_chips = [("home", "Home"), ("gamelist", "Gamelist"), ("splash", "Splash")]
            .iter()
            .map(|(k, l)| json!({ "key": k, "label": l, "active": self.wb_preview_view == *k }))
            .collect::<Vec<_>>();

        // Build full-screen preview modal payload.
        let shot_count = sel_shots.len();
        let shot_idx = if shot_count == 0 { 0 } else { self.nav.modal_shot.min(shot_count - 1) };
        if self.nav.modal_shot != shot_idx {
            self.as_mut().rust_mut().nav.modal_shot = shot_idx;
        }
        for (i, sh) in sel_shots.iter_mut().enumerate() {
            sh["active"] = json!(i == shot_idx);
        }
        let cur_shot = sel_shots.get(shot_idx);
        let cur_img = cur_shot
            .and_then(|s| s["image"].as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| selected["preview"].as_str())
            .unwrap_or("")
            .to_owned();
        let cur_cap = cur_shot
            .and_then(|s| s["caption"].as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| selected["previewSub"].as_str().unwrap_or(""))
            .to_owned();
        let cur_loading = cur_shot.and_then(|s| s["loading"].as_bool()).unwrap_or(false);
        let cat_meta = self.catalog_entry(&sel_id);
        let variants_text = cat_meta
            .filter(|c| !c.variants.is_empty())
            .map(|c| c.variants.join(" · "))
            .unwrap_or_else(|| selected["variants"].as_str().unwrap_or("Default").to_owned());
        let schemes_text = cat_meta
            .filter(|c| !c.color_schemes.is_empty())
            .map(|c| c.color_schemes.join(" · "))
            .unwrap_or_else(|| selected["scheme"].as_str().unwrap_or("Dark").to_owned());
        let ratios_text = cat_meta
            .filter(|c| !c.aspect_ratios.is_empty())
            .map(|c| c.aspect_ratios.join(" · "))
            .unwrap_or_else(|| "16:10 · 16:9 · 4:3".to_owned());
        let missing_count = cat_meta.map_or(0, |c| c.missing.len());
        let notes = cat_meta
            .filter(|c| !c.notes.is_empty())
            .map(|c| c.notes.clone())
            .unwrap_or_else(|| selected["findings"].as_str().unwrap_or("").to_owned());
        let modal_installing = installing_id.as_deref() == Some(sel_id.as_str());
        let mut modal_payload = json!({
            "open": modal_open,
            "id": sel_id,
            "name": selected["name"].as_str().unwrap_or(""),
            "author": selected["author"].as_str().unwrap_or(""),
            "licence": selected["licence"].as_str().unwrap_or(""),
            "line": selected["line"].as_str().unwrap_or(""),
            "format": selected["format"].as_str().unwrap_or(""),
            "compat": selected["compat"].as_str().unwrap_or(""),
            "ratingBadge": selected["ratingBadge"].as_str().unwrap_or(""),
            "isVerified": selected["isVerified"].as_bool().unwrap_or(false),
            "isExperimental": selected["isExperimental"].as_bool().unwrap_or(false),
            "notes": notes,
            "missingCount": missing_count,
            "variantsText": variants_text,
            "schemesText": schemes_text,
            "ratiosText": ratios_text,
            "shotIndex": shot_idx,
            "shotCount": shot_count,
            "shotCounter": if shot_count > 0 { format!("{} / {}", shot_idx + 1, shot_count) } else { "Preview".to_owned() },
            "currentImage": cur_img,
            "currentCaption": cur_cap,
            "currentLoading": cur_loading,
            "shots": sel_shots,
            "installed": selected["installed"].as_bool().unwrap_or(false),
            "current": selected["current"].as_bool().unwrap_or(false),
            "usable": selected["usable"].as_bool().unwrap_or(false),
            "installing": modal_installing,
            "installStage": if modal_installing { install_stage.as_str() } else { "" },
            "installProgress": if modal_installing { install_pct } else { 0.0 },
            "installWords": if modal_installing { install_words.as_str() } else { "" },
            "primaryLabel": selected["primaryActionLabel"].as_str().unwrap_or("Apply Theme"),
            "accent": selected["accent"].as_str().unwrap_or("#F3C9D2"),
        });
        if let Some(m) = modal_payload.as_object_mut() {
            m.insert("prevGlyph".into(), json!("\u{25C0}"));
            m.insert("nextGlyph".into(), json!("\u{25B6}"));
        }

        let words = json!({
            "crumbSettings": "Settings & Tools",
            "crumbSep": "/",
            "crumbTools": "Tools",
            "title": "Themes & ES-DE",
            "checkAll": "Check All Clean",
            "openFolder": "Open Themes Folder",
            "fullPreview": "Full Preview",
            "formatHeading": "FORMAT",
            "compatHeading": "ES-DE SURVEY COMPATIBILITY",
            "licenceHeading": "LICENCE",
            "splashHeading": "STARTUP SPLASH POOL",
            "axesHeading": "6 LIVE ES-DE THEME AXES",
            "verifyClean": "Verify Clean",
            "libraryPreview": "Library Preview",
            "resumePlay": "Resume Play",
            "livePreview": "Live Preview",
            "emptyCatalog": "No themes match the active filters.",
            "modalVariants": "VARIANTS",
            "modalSchemes": "COLOR SCHEMES",
            "modalRatios": "ASPECT RATIOS",
            "modalSurvey": "ES-DE COMPATIBILITY SURVEY",
            "modalClose": "Close",
            "modalLoadingShot": "Loading screenshot preview\u{2026}",
        });
        let catalog_count = self.catalog.len();
        let active_notice = if installing_id.is_some() && !install_words.is_empty() {
            install_words.clone()
        } else {
            self.wb_notice.clone()
        };
        let mut payload = json!({
            "mode": self.wb_mode,
            "isInstalledMode": self.wb_mode != "catalog",
            "isCatalogMode": self.wb_mode == "catalog",
            "installedModeKey": "installed",
            "catalogModeKey": "catalog",
            "installedCount": self.rows.len(),
            "catalogCount": catalog_count,
            "installedTabLabel": format!("Installed Themes ({})", self.rows.len()),
            "catalogTabLabel": format!("Theme Catalog ({catalog_count} ES-DE)"),
            "formatFilter": self.wb_format,
            "compatFilter": self.wb_compat,
            "licenceFilter": self.wb_licence,
            "previewView": self.wb_preview_view,
            "isHomePreview": self.wb_preview_view == "home",
            "isGamelistPreview": self.wb_preview_view == "gamelist",
            "isSplashPreview": self.wb_preview_view == "splash",
            "splashPool": self.wb_splash_pool,
            "splashCaption": format!("Splash Pool: {}", self.wb_splash_pool),
            "accentTint": selected["accent"].as_str().unwrap_or("#F3C9D2"),
            "focusZone": zone,
            "filterFocus": f_idx,
            "inspectorFocus": self.nav.inspector_idx,
            "selectedIndex": selected_idx,
        });
        let cards_val = Value::Array(cards);
        let cards_q = QString::from(cards_val.to_string().as_str());
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("previewStageFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::PreviewStage))));
            obj.insert("previewModeFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::PreviewMode))));
            obj.insert("fullPreviewFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::ActionFullPreview))));
            obj.insert("verifyFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::ActionVerify))));
            obj.insert("primaryFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::ActionPrimary))));
            obj.insert("openFolderFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::ActionOpenFolder))));
            obj.insert("installing".into(), json!(installing_id.is_some()));
            obj.insert("installProgress".into(), json!(install_pct));
            obj.insert("installWords".into(), json!(install_words));
            obj.insert("formatChips".into(), json!(format_chips));
            obj.insert("compatChips".into(), json!(compat_chips));
            obj.insert("licenceChips".into(), json!(licence_chips));
            obj.insert("splashChips".into(), json!(splash_chips));
            obj.insert("previewChips".into(), json!(preview_chips));
            obj.insert("words".into(), words);
            obj.insert("notice".into(), json!(active_notice));
            obj.insert("cards".into(), cards_val);
            obj.insert("selected".into(), selected.clone());
            obj.insert("axes".into(), json!(axes));
            obj.insert("modal".into(), modal_payload);
        }
        let help_entries = self.build_footer_help(&selected);
        let help_str = QString::from(Value::Array(help_entries).to_string().as_str());
        if self.footer_help != help_str {
            self.as_mut().rust_mut().footer_help = help_str;
            self.as_mut().footer_help_changed();
        }
        if self.cards_json != cards_q {
            self.as_mut().rust_mut().cards_json = cards_q;
            self.as_mut().cards_json_changed();
        }
        let text = payload.to_string();
        let q = QString::from(text.as_str());
        if self.workbench_json != q {
            self.as_mut().rust_mut().workbench_json = q;
            self.as_mut().rust_mut().workbench = crate::eclipse_list_model::json_to_variant(&text);
            self.as_mut().workbench_json_changed();
            self.as_mut().workbench_changed();
        }
        self.queue_preview_downloads(bg_jobs);
    }

    pub fn set_workbench_mode(mut self: Pin<&mut Self>, mode: &QString) {
        let next = if mode.to_string() == "catalog" { "catalog" } else { "installed" };
        if self.wb_mode != next {
            {
                let mut r = self.as_mut().rust_mut();
                r.wb_mode = next.to_owned();
                r.wb_notice.clear();
                r.nav.modal_open = false;
                r.nav.modal_shot = 0;
            }
            if next == "catalog" {
                self.as_mut().ensure_catalog_fetched();
            }
            self.sync_workbench();
        }
    }

    pub fn set_format_filter(mut self: Pin<&mut Self>, value: &QString) {
        let next = match value.to_string().as_str() {
            "qml" => "qml",
            "esde" => "esde",
            _ => "all",
        };
        if self.wb_format != next {
            self.as_mut().rust_mut().wb_format = next.to_owned();
            self.sync_workbench();
        }
    }

    pub fn set_compat_filter(mut self: Pin<&mut Self>, value: &QString) {
        let next = match value.to_string().as_str() {
            "verified" => "verified",
            "compatible" => "compatible",
            "experimental" => "experimental",
            _ => "all",
        };
        if self.wb_compat != next {
            self.as_mut().rust_mut().wb_compat = next.to_owned();
            self.sync_workbench();
        }
    }

    pub fn set_licence_filter(mut self: Pin<&mut Self>, value: &QString) {
        let next = match value.to_string().as_str() {
            "oss" => "oss",
            "nc" => "nc",
            _ => "all",
        };
        if self.wb_licence != next {
            self.as_mut().rust_mut().wb_licence = next.to_owned();
            self.sync_workbench();
        }
    }

    pub fn set_preview_view(mut self: Pin<&mut Self>, view: &QString) {
        let next = match view.to_string().as_str() {
            "gamelist" => "gamelist",
            "splash" => "splash",
            _ => "home",
        };
        if self.wb_preview_view != next {
            self.as_mut().rust_mut().wb_preview_view = next.to_owned();
            self.sync_workbench();
        }
    }

    fn step_preview_view(mut self: Pin<&mut Self>, delta: i32) {
        const VIEWS: [&str; 3] = ["home", "gamelist", "splash"];
        let cur = VIEWS.iter().position(|v| *v == self.wb_preview_view.as_str()).unwrap_or(0) as i64;
        let next = (cur + i64::from(delta)).rem_euclid(VIEWS.len() as i64) as usize;
        self.as_mut().rust_mut().wb_preview_view = VIEWS[next].to_owned();
        self.sync_workbench();
    }

    pub fn set_splash_pool(mut self: Pin<&mut Self>, pool: &QString) {
        let next = if pool.to_string().eq_ignore_ascii_case("moonrise") { "Moonrise" } else { "Eclipse" };
        self.as_mut().rust_mut().wb_splash_pool = next.to_owned();
        let lib = self.platform_library.to_string();
        if !lib.is_empty() {
            if let Ok(p) = Platform::load(&lib) {
                let _ = change_app_settings(&p, |settings| themes::store_splash_pool(settings, next));
            }
        }
        self.as_mut().rust_mut().wb_notice = format!("Startup Splash Pool set to {next}.");
        self.sync_workbench();
    }

    fn sync_focused_to_id(mut self: Pin<&mut Self>, id: &str) {
        if let Some(at) = self.find(id) {
            if let Some(pos) = self.shown().iter().position(|&item| item == Item::Theme(at)) {
                self.as_mut().set_focused(pos as i32);
            }
        }
    }

    pub fn select_card(mut self: Pin<&mut Self>, id: &QString) {
        let next = id.to_string();
        if !next.is_empty() {
            let changed = self.wb_selected_id != next || self.nav.zone != 1;
            if changed {
                {
                    let mut r = self.as_mut().rust_mut();
                    r.wb_selected_id = next.clone();
                    r.wb_notice.clear();
                    r.nav.zone = 1;
                    r.nav.modal_shot = 0;
                }
                self.as_mut().sync_focused_to_id(&next);
                self.sync_workbench();
            }
        }
    }

    pub fn step_axis(mut self: Pin<&mut Self>, index: i32, by: i32) {
        if !(0..6).contains(&index) {
            return;
        }
        let key = AXIS_KEYS[index as usize];
        let sel_id = self.wb_selected_id.clone();
        if sel_id.is_empty() {
            return;
        }
        // Active or installed ES-DE theme capabilities are stepped and persisted live.
        if self.installed_esde_choices.get(&sel_id).is_some_and(|v| v.iter().any(|c| c.key == key))
            || self.esde.as_ref().is_some_and(|e| e.id == sel_id && e.choices.iter().any(|c| c.key == key))
        {
            if self.as_mut().step_installed_esde_axis(&sel_id, key, by) {
                self.sync_workbench();
            }
            return;
        }
        // Catalog theme preview axes step smoothly in memory for live preview inspection.
        let opt_len = self.catalog_entry(&sel_id).map_or(0, |c| match key {
            "Variant" => c.variants.len(),
            "ColorScheme" => c.color_schemes.len(),
            "AspectRatio" => c.aspect_ratios.len(),
            "FontSize" => c.font_sizes.len(),
            "Transitions" => c.transitions.len(),
            "Language" => c.languages.len(),
            _ => 0,
        });
        if opt_len > 1 {
            {
                let mut r = self.as_mut().rust_mut();
                let entry = r.preview_axis_pos.entry(sel_id).or_insert([0; 6]);
                let cur = entry[index as usize] as i64;
                entry[index as usize] = (cur + i64::from(by)).rem_euclid(opt_len as i64) as usize;
            }
            self.sync_workbench();
        }
    }

    pub fn verify_all(mut self: Pin<&mut Self>) {
        let to_check: Vec<QString> = self
            .rows
            .iter()
            .filter(|r| !themes::is_built_in(&r.id) && r.checked != Checked::Running)
            .map(|r| QString::from(r.id.as_str()))
            .collect();
        if to_check.is_empty() {
            self.as_mut().rust_mut().wb_notice = "All installed themes are verified clean.".to_owned();
            self.sync_workbench();
            return;
        }
        for id in to_check {
            self.as_mut().check(&id);
        }
    }

    pub fn open_preview_modal(mut self: Pin<&mut Self>) {
        let sel_id = self.wb_selected_id.clone();
        if sel_id.is_empty() {
            return;
        }
        let (shots, _) = self.screenshots_for(&sel_id);
        self.as_mut().rust_mut().nav.open_modal(shots.len());
        self.sync_workbench();
    }

    pub fn close_preview_modal(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            self.as_mut().rust_mut().nav.close_modal();
            self.sync_workbench();
        }
    }

    pub fn step_preview_shot(mut self: Pin<&mut Self>, delta: i32) {
        let sel_id = self.wb_selected_id.clone();
        let (shots, _) = self.screenshots_for(&sel_id);
        self.as_mut().rust_mut().nav.step_modal_shot(delta, shots.len());
        self.sync_workbench();
    }

    pub fn select_preview_shot(mut self: Pin<&mut Self>, index: i32) {
        let sel_id = self.wb_selected_id.clone();
        let (shots, _) = self.screenshots_for(&sel_id);
        if index >= 0 && (index as usize) < shots.len() {
            self.as_mut().rust_mut().nav.modal_shot = index as usize;
            self.sync_workbench();
        }
    }

    pub fn open_themes_folder(mut self: Pin<&mut Self>) {
        if let Some(store) = self.store.clone() {
            let _ = std::fs::create_dir_all(&store);
            let path = QString::from(store.to_string_lossy().as_ref());
            self.as_mut().open_folder(path);
        } else {
            self.as_mut().rust_mut().wb_notice = "Themes folder is not configured.".to_owned();
            self.sync_workbench();
        }
    }

    pub fn primary_action(mut self: Pin<&mut Self>) {
        let id = self.wb_selected_id.clone();
        if id.is_empty() {
            return;
        }
        if self.find(&id).is_some() {
            self.use_theme(&QString::from(id.as_str()));
        } else {
            self.install_catalog_theme(&QString::from(id.as_str()));
        }
    }

    pub fn install_catalog_theme(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        if self.installing_id.is_some() {
            return;
        }
        let Some(entry) = self.catalog_entry(&id).cloned() else {
            self.as_mut().rust_mut().wb_notice = format!("Theme '{id}' was not found in the catalog.");
            self.sync_workbench();
            return;
        };
        if !themes::valid_id(&entry.id) || themes::is_built_in(&entry.id) {
            self.as_mut().rust_mut().wb_notice = format!("Invalid theme id '{}'.", entry.id);
            self.sync_workbench();
            return;
        }
        let archive_url = match themes::archive_url_for(&entry.url, &entry.commit, &entry.branch, self.allow_loopback()) {
            Ok(u) => u,
            Err(why) => {
                self.as_mut().rust_mut().wb_notice = format!("{}: {why}", entry.name);
                self.sync_workbench();
                return;
            }
        };
        let library = self.platform_library.to_string();
        let store_opt = self.store.clone();
        {
            let mut r = self.as_mut().rust_mut();
            r.installing_id = Some(entry.id.clone());
            r.install_stage = "downloading".to_owned();
            r.install_pct = 0.0;
            r.install_words = format!("Downloading {}\u{2026}", entry.name);
            r.wb_notice = r.install_words.clone();
        }
        self.as_mut().sync_workbench();
        let qt = self.qt_thread();
        let theme_id = entry.id.clone();
        let theme_name = entry.name.clone();
        emusen_platform_client::diag::spawn_comm("emu-theme-io", "themes-worker:install", emusen_platform_client::diag::ThreadRole::ThemeWorker, move || {
            let outcome: Result<Checked, String> = (|| {
                let platform = Platform::load(&library).map(Arc::new).map_err(|e| format!("could not load platform: {e}"))?;
                let store = match store_opt {
                    Some(s) => s,
                    None => platform
                        .directory(DIR_THEMES)
                        .map_err(|e| format!("could not resolve themes directory: {e}"))?
                        .ok_or_else(|| "themes directory unavailable".to_owned())?,
                };
                let download = Download::start(&platform, &json!({ "url": archive_url, "timeout_ms": 120_000 }))
                    .map_err(|e| format!("could not start download: {e}"))?;
                let mut state = download.wait(200);
                while state == DownloadState::Running {
                    let (_, received, total) = download.progress();
                    let (pct, words) = match total {
                        Some(t) if t > 0 => {
                            let p = ((received as f64 / t as f64) * 100.0).clamp(0.0, 100.0);
                            (p, format!("Downloading {theme_name}: {} of {} ({p:.0}%)", format_bytes(received), format_bytes(t)))
                        }
                        _ => (0.0, format!("Downloading {theme_name}: {}\u{2026}", format_bytes(received))),
                    };
                    let id_c = theme_id.clone();
                    let _ = qt.queue(move |model| model.install_progress(id_c, "downloading".to_owned(), pct, words));
                    state = download.wait(200);
                }
                if state != DownloadState::Done {
                    let why = download
                        .failure()
                        .ok()
                        .flatten()
                        .and_then(|v| v["message"].as_str().map(str::to_owned))
                        .unwrap_or_else(|| "download failed".to_owned());
                    return Err(format!("Download failed: {why}"));
                }
                let bytes = download
                    .body()
                    .map_err(|e| format!("could not read archive: {e}"))?
                    .filter(|b| !b.is_empty())
                    .ok_or_else(|| "downloaded archive was empty".to_owned())?;
                let id_c = theme_id.clone();
                let words = format!("Extracting {theme_name}\u{2026}");
                let _ = qt.queue(move |model| model.install_progress(id_c, "extracting".to_owned(), 100.0, words));
                let dest = store.join(&theme_id);
                themes::extract_theme_zip(&bytes, &dest)?;
                let checked = themes::check(Kind::Esde, &dest);
                Ok(checked)
            })();
            let _ = qt.queue(move |model| model.finish_install(theme_id, theme_name, outcome));
        });
    }

    fn install_progress(mut self: Pin<&mut Self>, id: String, stage: String, pct: f64, words: String) {
        if self.installing_id.as_deref() != Some(id.as_str()) {
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.install_stage = stage;
            r.install_pct = pct;
            r.install_words = words.clone();
            r.wb_notice = words;
        }
        self.sync_workbench();
    }

    fn finish_install(mut self: Pin<&mut Self>, id: String, name: String, outcome: Result<Checked, String>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.installing_id = None;
            r.install_stage.clear();
            r.install_pct = 0.0;
            r.install_words.clear();
        }
        match outcome {
            Ok(checked) => {
                let msg = match &checked {
                    Checked::Ok => format!("{name} installed and verified clean."),
                    Checked::Findings(f) => format!("{name} installed with {} check finding(s).", f.len()),
                    _ => format!("{name} installed."),
                };
                {
                    let mut r = self.as_mut().rust_mut();
                    r.checked_cache.insert(id, checked);
                    r.wb_notice = msg;
                }
                self.as_mut().refresh();
            }
            Err(why) => {
                self.as_mut().rust_mut().wb_notice = format!("{name}: {why}");
                self.sync_workbench();
            }
        }
    }

    fn activate_filter_row(mut self: Pin<&mut Self>) {
        match self.nav.filter_target() {
            FilterTarget::Format(v) => self.set_format_filter(&QString::from(v)),
            FilterTarget::Compat(v) => self.set_compat_filter(&QString::from(v)),
            FilterTarget::Licence(v) => self.set_licence_filter(&QString::from(v)),
            FilterTarget::Splash(v) => self.set_splash_pool(&QString::from(v)),
        }
    }

    fn activate_inspector_row(mut self: Pin<&mut Self>) {
        let cards = self.filtered_cards();
        let selected_idx = cards
            .iter()
            .position(|c| c["id"].as_str() == Some(self.wb_selected_id.as_str()))
            .unwrap_or(0);
        let selected = cards.get(selected_idx).cloned().unwrap_or(Value::Null);
        let axes = self.build_axes_for(&selected);
        let inspector = self.inspector_rows_for(&selected, &axes);
        let idx = self.nav.inspector_idx.clamp(0, inspector.len().saturating_sub(1) as i32) as usize;
        match inspector.get(idx).copied() {
            Some(InspectorRowKind::PreviewStage | InspectorRowKind::ActionFullPreview) => self.open_preview_modal(),
            Some(InspectorRowKind::PreviewMode) => self.step_preview_view(1),
            Some(InspectorRowKind::Axis { index, editable: true }) => self.step_axis(index as i32, 1),
            Some(InspectorRowKind::ActionVerify) => {
                let id = self.wb_selected_id.clone();
                if !id.is_empty() {
                    self.check(&QString::from(id.as_str()));
                }
            }
            Some(InspectorRowKind::ActionPrimary) => self.primary_action(),
            Some(InspectorRowKind::ActionOpenFolder) => self.open_themes_folder(),
            _ => {}
        }
    }

    fn apply_dir(mut self: Pin<&mut Self>, dir: NavDir) {
        let cards = self.filtered_cards();
        let selected_idx = cards
            .iter()
            .position(|c| c["id"].as_str() == Some(self.wb_selected_id.as_str()))
            .unwrap_or(0);
        let selected = cards.get(selected_idx).cloned().unwrap_or(Value::Null);
        let axes = self.build_axes_for(&selected);
        let inspector = self.inspector_rows_for(&selected, &axes);
        let sel_id = self.wb_selected_id.clone();
        let modal_shots = if self.nav.modal_open && !sel_id.is_empty() {
            self.screenshots_for(&sel_id).0.len()
        } else {
            0
        };
        let action = self.as_mut().rust_mut().nav.move_dir(dir, selected_idx, cards.len(), &inspector, modal_shots);
        match action {
            NavAction::None => {}
            NavAction::ZoneChanged | NavAction::StepModalShot(_) => self.sync_workbench(),
            NavAction::SelectCard(next) => {
                if let Some(id) = cards.get(next).and_then(|c| c["id"].as_str()).map(str::to_owned) {
                    {
                        let mut r = self.as_mut().rust_mut();
                        r.wb_selected_id = id.clone();
                        r.nav.modal_shot = 0;
                    }
                    self.as_mut().sync_focused_to_id(&id);
                    self.sync_workbench();
                }
            }
            NavAction::StepPreviewMode(delta) => self.step_preview_view(delta),
            NavAction::StepAxis(index, delta) => self.step_axis(index as i32, delta),
        }
    }

    fn handle_accept_action(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            self.primary_action();
            return;
        }
        match self.nav.zone {
            0 => self.activate_filter_row(),
            2 => self.activate_inspector_row(),
            _ => {
                let id = self.wb_selected_id.clone();
                if id.is_empty() {
                    return;
                }
                if self.wb_mode == "catalog" && self.find(&id).is_none() {
                    self.open_preview_modal();
                } else {
                    self.use_theme(&QString::from(id.as_str()));
                }
            }
        }
    }

    fn handle_x_action(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            return;
        }
        let id = self.wb_selected_id.clone();
        if id.is_empty() {
            return;
        }
        if self.wb_mode == "catalog" && self.find(&id).is_none() {
            self.install_catalog_theme(&QString::from(id.as_str()));
        } else {
            self.check(&QString::from(id.as_str()));
        }
    }

    fn handle_y_action(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            self.close_preview_modal();
        } else {
            self.open_preview_modal();
        }
    }

    fn handle_shoulder(mut self: Pin<&mut Self>, delta: i32) {
        if self.nav.modal_open {
            self.step_preview_shot(delta);
            return;
        }
        let target = if delta < 0 { "installed" } else { "catalog" };
        self.set_workbench_mode(&QString::from(target));
    }

    fn handle_back_action(mut self: Pin<&mut Self>) {
        if self.nav.modal_open {
            self.close_preview_modal();
            return;
        }
        self.as_mut().workbench_backed();
    }

    pub fn handle_workbench_key(mut self: Pin<&mut Self>, key: i32) -> bool {
        match key {
            0x0100_0000 | 0x0100_0003 => {
                self.handle_back_action();
                return true;
            }
            0x0100_0016 | 0x5b => {
                self.handle_shoulder(-1);
                return true;
            }
            0x0100_0017 | 0x5d => {
                self.handle_shoulder(1);
                return true;
            }
            0x59 | 0x50 => {
                self.handle_y_action();
                return true;
            }
            0x58 => {
                self.handle_x_action();
                return true;
            }
            _ => {}
        }
        match crate::search_eclipse::qt_nav_key(key) {
            Some(crate::search_eclipse::NavKey::Left) => {
                self.apply_dir(NavDir::Left);
                true
            }
            Some(crate::search_eclipse::NavKey::Right) => {
                self.apply_dir(NavDir::Right);
                true
            }
            Some(crate::search_eclipse::NavKey::Up) => {
                self.apply_dir(NavDir::Up);
                true
            }
            Some(crate::search_eclipse::NavKey::Down) => {
                self.apply_dir(NavDir::Down);
                true
            }
            Some(crate::search_eclipse::NavKey::Accept) => {
                self.handle_accept_action();
                true
            }
            _ => false,
        }
    }

    pub fn handle_workbench_pad(mut self: Pin<&mut Self>, button: i32, repeat: bool) {
        if repeat {
            return;
        }
        match button {
            b if b == UiButton::Back as i32 => self.handle_back_action(),
            b if b == UiButton::PageUp as i32 => self.handle_shoulder(-1),
            b if b == UiButton::PageDown as i32 => self.handle_shoulder(1),
            b if b == UiButton::Left as i32 => self.apply_dir(NavDir::Left),
            b if b == UiButton::Up as i32 => self.apply_dir(NavDir::Up),
            b if b == UiButton::Right as i32 => self.apply_dir(NavDir::Right),
            b if b == UiButton::Down as i32 => self.apply_dir(NavDir::Down),
            b if b == UiButton::Accept as i32 => self.handle_accept_action(),
            b if b == UiButton::Search as i32 => self.handle_y_action(),
            b if b == UiButton::Screensaver as i32 => self.handle_x_action(),
            _ => {}
        }
    }

    pub fn snapshot(&self) -> ThemesSnapshot {
        let rows = self
            .shown()
            .into_iter()
            .filter_map(|item| match item {
                Item::Choice(c) => {
                    let choice = self.esde.as_ref()?.choices.get(c)?;
                    Some(ThemeRowSnapshot {
                        id: self.esde.as_ref().map_or_else(String::new, |e| e.id.clone()),
                        label: choice.label.to_owned(),
                        value: choice.value().to_owned(),
                        kind: themes::KINDS[Kind::Esde.index()].to_owned(),
                        steps: true,
                        active: false,
                        usable: false,
                        dual_face: false,
                        badge: String::new(),
                        about: String::new(),
                        preview: String::new(),
                    })
                }
                Item::Theme(_) => {
                    let row = self.theme_at(item)?;
                    Some(ThemeRowSnapshot {
                        id: row.id.clone(),
                        label: row.name.clone(),
                        value: row.value(),
                        kind: themes::KINDS[row.kind.index()].to_owned(),
                        steps: false,
                        active: row.current,
                        usable: row.usable(),
                        dual_face: row.dual_face,
                        badge: row.badge().to_owned(),
                        about: row.line(),
                        preview: row.preview.clone(),
                    })
                }
            })
            .collect();
        ThemesSnapshot {
            kinds: themes::KINDS.iter().map(|s| (*s).to_owned()).collect(),
            kind: self.kind.to_string(),
            focused: self.focused,
            chosen: self.chosen.to_string(),
            words: self.words.to_string(),
            name: self.name.to_string(),
            line: self.line.to_string(),
            preview: self.preview.to_string(),
            findings: self.findings.to_string(),
            usable: *self.usable(),
            help: *self.help(),
            rows,
        }
    }
}

pub struct ThemeRowSnapshot {
    pub id: String,
    pub label: String,
    pub value: String,
    pub kind: String,
    pub steps: bool,
    pub active: bool,
    pub usable: bool,
    pub dual_face: bool,
    pub badge: String,
    pub about: String,
    pub preview: String,
}

pub struct ThemesSnapshot {
    pub kinds: Vec<String>,
    pub kind: String,
    pub focused: i32,
    pub chosen: String,
    pub words: String,
    pub name: String,
    pub line: String,
    pub preview: String,
    pub findings: String,
    pub usable: bool,
    pub help: i32,
    pub rows: Vec<ThemeRowSnapshot>,
}
