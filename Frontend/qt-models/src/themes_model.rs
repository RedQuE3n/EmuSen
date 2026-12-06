//! `ThemesModel`: QAbstractListModel and Eclipse 2.0 Themes workbench with live ES-DE catalog, preview modal, and zip install.

use crate::help::Screen;
use crate::help_model::shown_screen;
use crate::themes::{self, CatalogTheme, Checked, Choice, InUse, Row, WorkbenchNav, REFERENCE};
use core::pin::Pin;
use cxx_qt_lib::{QList, QString, QStringList, QVariant};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[path = "themes_model/catalog_io.rs"]
mod catalog_io;
#[path = "themes_model/workbench_proj.rs"]
mod workbench_proj;
#[path = "themes_model/install_nav.rs"]
mod install_nav;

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
    pub(super) platform_library: QString,
    pub(super) catalog_url: QString,
    pub(super) built_ins: QStringList,
    pub(super) open: bool,
    pub(super) kind: QString,
    pub(super) kinds: QStringList,
    pub(super) focused: i32,
    pub(super) chosen: QString,
    pub(super) words: QString,
    pub(super) name: QString,
    pub(super) line: QString,
    pub(super) preview: QString,
    pub(super) findings: QString,
    pub(super) usable: bool,
    pub(super) help: i32,
    pub(super) workbench: QVariant,
    pub(super) workbench_json: QString,
    pub(super) cards_json: QString,
    pub(super) footer_help: QString,
    pub(super) rows: Vec<Row>,
    pub(super) store: Option<PathBuf>,
    pub(super) esde: Option<InUse>,
    pub(super) asked: u64,
    pub(super) wb_mode: String,
    pub(super) wb_format: String,
    pub(super) wb_compat: String,
    pub(super) wb_licence: String,
    pub(super) wb_preview_view: String,
    pub(super) wb_splash_pool: String,
    pub(super) wb_selected_id: String,
    pub(super) wb_notice: String,
    pub(super) nav: WorkbenchNav,
    pub(super) catalog: Vec<CatalogTheme>,
    pub(super) catalog_fetching: bool,
    pub(super) catalog_fetched: bool,
    pub(super) in_flight_previews: HashSet<String>,
    pub(super) failed_previews: HashSet<String>,
    pub(super) installed_esde_choices: HashMap<String, Vec<Choice>>,
    pub(super) preview_axis_pos: HashMap<String, [usize; 6]>,
    pub(super) installing_id: Option<String>,
    pub(super) install_stage: String,
    pub(super) install_pct: f64,
    pub(super) install_words: String,
    pub(super) checked_cache: HashMap<String, Checked>,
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
