//! `ThemesModel`, the Themes tab as a QAbstractListModel (EmuSen_Qt.md §3.8): themes.rs's rows of the kind shown, the
//! ES-DE theme in use followed by its choices, the focused row's detail as properties, Use, Check and a choice's step as calls. A read and a check run off the GUI thread and come back
//! through qt_thread().queue; QML writes no words and no logic.

use crate::clients::{app_settings, change_app_settings};
use crate::help::Screen;
use crate::help_model::shown_screen;
use crate::themes::{self, Checked, InUse, Kind, Listing, Row, BUILT_IN, CATALOG_ENTRIES, REFERENCE};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QList, QModelIndex, QString, QStringList, QVariant, QVector};
use emusen_platform_client::galaxia::consts::DIR_THEMES;
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::path::PathBuf;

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

        /// Steps an active ES-DE theme axis by index and delta.
        #[qinvokable]
        #[cxx_name = "stepAxis"]
        fn step_axis(self: Pin<&mut ThemesModel>, index: i32, by: i32);

        /// Runs theme checks across all unchecked installed store themes.
        #[qinvokable]
        #[cxx_name = "verifyAll"]
        fn verify_all(self: Pin<&mut ThemesModel>);

        /// Shows planned status when attempting to download a catalog theme.
        #[qinvokable]
        #[cxx_name = "installCatalogTheme"]
        fn install_catalog_theme(self: Pin<&mut ThemesModel>, id: &QString);

        /// Handles directional and confirm/back keys for the Eclipse 2.0 card grid.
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
    rows: Vec<Row>,
    store: Option<PathBuf>,
    /// The ES-DE theme the library is drawn with, and its choices.
    esde: Option<InUse>,
    /// The reads asked for, so an older read that finishes late is dropped.
    asked: u64,
    wb_mode: String,
    wb_format: String,
    wb_compat: String,
    wb_licence: String,
    wb_preview_view: String,
    wb_splash_pool: String,
    wb_selected_id: String,
    wb_notice: String,
}

impl Default for ThemesModelRust {
    fn default() -> Self {
        let kinds: QList<QString> = themes::KINDS.iter().map(|k| QString::from(*k)).collect();
        ThemesModelRust {
            platform_library: QString::default(),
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

/// A row of the kind listed: a theme, by its place in `rows`, or a choice of the ES-DE theme in use, by its place in its choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Theme(usize),
    Choice(usize),
}

/// A row's check as the `checked` role says it: empty before one, `checking`, `ok`, or the findings a line each.
fn checked_words(checked: &Checked) -> String {
    match checked {
        Checked::Not => String::new(),
        Checked::Running => "checking".to_owned(),
        Checked::Ok => "ok".to_owned(),
        Checked::Findings(found) => found.join("\n"),
    }
}

/// The listing read through the platform library: its settings and its themes store.
fn read(platform_library: &str, manifests: &[String]) -> Listing {
    let platform = Platform::load(platform_library).ok();
    let settings = platform.as_ref().and_then(|p| app_settings(p).ok()).unwrap_or(Value::Null);
    let store = platform.as_ref().and_then(|p| p.directory(DIR_THEMES).ok().flatten());
    let built_ins: Vec<(&str, &str)> = BUILT_IN.iter().copied().zip(manifests.iter().map(String::as_str)).collect();
    themes::listing(&settings, store.as_deref(), &built_ins)
}

impl qobject::ThemesModel {
    /// The rows of the kind listed, the ES-DE theme in use followed by its choices.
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

    /// The theme a row of the kind listed is or belongs to.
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
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let listing = read(&library, &manifests);
            let _ = qt.queue(move |model| model.take(asked, listing));
        });
    }

    /// A finished read: its rows, each keeping the check it had while the program runs.
    fn take(mut self: Pin<&mut Self>, asked: u64, mut listing: Listing) {
        if asked != self.asked {
            return;
        }
        for row in &mut listing.rows {
            if let Some(before) = self.rows.iter().find(|r| r.id == row.id && r.kind == row.kind && row.checked == Checked::Not) {
                row.checked = before.checked.clone();
            }
        }
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().rows = listing.rows;
        self.as_mut().rust_mut().store = listing.store;
        self.as_mut().rust_mut().esde = listing.esde;
        self.as_mut().rust_mut().wb_splash_pool = listing.splash_pool;
        self.as_mut().end_reset_model();
        self.as_mut().refocus();
        let (chosen, words) = (QString::from(listing.chosen.as_str()), QString::from(listing.words.as_str()));
        if self.chosen != chosen {
            self.as_mut().rust_mut().chosen = chosen;
            self.as_mut().chosen_changed();
        }
        if self.words != words {
            self.as_mut().rust_mut().words = words;
            self.as_mut().words_changed();
        }
        self.as_mut().detail();
        self.sync_workbench();
    }

    /// After a reset the first row is focused, and the view's current row follows it.
    fn refocus(mut self: Pin<&mut Self>) {
        self.as_mut().set_focused(0);
        self.detail();
    }

    /// Every row of the kind listed said to have changed, keeping the view's current row.
    fn rows_changed(mut self: Pin<&mut Self>) {
        let count = self.shown().len() as i32;
        if count > 0 {
            let (first, last) = (self.index(0, 0, &QModelIndex::default()), self.index(count - 1, 0, &QModelIndex::default()));
            self.as_mut().data_changed(&first, &last, &QVector::<i32>::default());
        }
        self.detail();
    }

    /// The row of an id, by its place in `rows`.
    fn find(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }

    /// The folder a row's theme is in, inside the store; none for a built-in, which is in the resources.
    fn folder_of(&self, row: &Row) -> Option<PathBuf> {
        self.store.as_ref().filter(|_| !themes::is_built_in(&row.id)).map(|s| s.join(&row.id))
    }

    pub fn use_theme(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        let Some(at) = self.find(&id).filter(|&at| self.rows[at].usable()) else { return };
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
        let value = choice.step(by).to_owned();
        let saved = Platform::load(self.platform_library.to_string())
            .map_err(|e| e.to_string())
            .and_then(|p| change_app_settings(&p, |settings| themes::store_choice(settings, &root, choice.key, &value)));
        if let Err(words) = saved {
            self.say(format!("The choice could not be stored: {words}"));
            return false;
        }
        if let Some(esde) = self.as_mut().rust_mut().esde.as_mut() {
            esde.choices[c] = choice;
        }
        true
    }

    /// The tab's words: why something could not be done, or none.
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
        std::thread::spawn(move || {
            let checked = themes::check(kind, &folder);
            let _ = qt.queue(move |model| model.checked(id, checked));
        });
    }

    /// A finished check, kept on its row.
    fn checked(mut self: Pin<&mut Self>, id: String, checked: Checked) {
        let Some(at) = self.find(&id) else { return };
        self.as_mut().rust_mut().rows[at].checked = checked;
        self.as_mut().rows_changed();
        self.sync_workbench();
    }

    /// The focused row's theme's id.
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

    /// The focused row's detail and help bar.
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
            let installed_ids: std::collections::HashSet<&str> = self.rows.iter().map(|r| r.id.as_str()).collect();
            return CATALOG_ENTRIES
                .iter()
                .filter(|c| {
                    (fmt == "all" || fmt == "esde")
                        && (cmp == "all" || c.compat.eq_ignore_ascii_case(cmp))
                        && licence_matches(c.licence)
                })
                .map(|c| {
                    let is_inst = installed_ids.contains(c.id);
                    json!({
                        "id": c.id,
                        "name": c.name,
                        "author": c.author,
                        "format": "ES-DE (.xml)",
                        "isEsde": true,
                        "licence": c.licence,
                        "compat": c.compat,
                        "variants": c.variant,
                        "scheme": c.scheme,
                        "preview": "",
                        "current": false,
                        "usable": false,
                        "installed": is_inst,
                        "planned": !is_inst,
                        "line": format!("{} · ES-DE · {}", c.author, c.licence),
                        "findings": c.survey,
                        "accent": c.accent,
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
                let accent = if r.id == "eclipse" {
                    "#F3C9D2"
                } else if r.id == "emusen" {
                    "#45C49E"
                } else if is_esde {
                    "#60A5FA"
                } else {
                    "#A78BFA"
                };
                json!({
                    "id": r.id,
                    "name": r.name,
                    "author": if r.author.is_empty() { "Community" } else { r.author.as_str() },
                    "format": if is_esde { "ES-DE (.xml)" } else { "EmuSen QML" },
                    "isEsde": is_esde,
                    "licence": r.licence,
                    "compat": compat,
                    "variants": if r.variants.is_empty() { "Default" } else { r.variants.as_str() },
                    "scheme": if r.id == "eclipse" { "Night / Dawn / Dusk" } else { "Dark" },
                    "preview": r.preview,
                    "current": r.current,
                    "usable": r.usable(),
                    "installed": true,
                    "planned": false,
                    "line": r.line(),
                    "findings": r.findings(),
                    "accent": accent,
                })
            })
            .collect()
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
                    self.as_mut().rust_mut().wb_selected_id = id.to_owned();
                }
            }
        }
        for (i, card) in cards.iter_mut().enumerate() {
            card["selected"] = json!(i == selected_idx);
            card["index"] = json!(i);
            card["objectName"] = json!(format!("themeCard.{i}"));
            let name = card["name"].as_str().unwrap_or("").to_owned();
            let fmt_str = card["format"].as_str().unwrap_or("").to_owned();
            let author = card["author"].as_str().unwrap_or("").to_owned();
            let variants = card["variants"].as_str().unwrap_or("Default").to_owned();
            let scheme = card["scheme"].as_str().unwrap_or("Dark").to_owned();
            let in_use = card["current"].as_bool().unwrap_or(false);
            let installed = card["installed"].as_bool().unwrap_or(false);
            let verified = card["compat"].as_str() == Some("Verified");
            card["badgeLabel"] = json!(if in_use { "In Use" } else { fmt_str.as_str() });
            card["authorLine"] = json!(format!("by {author}"));
            card["isVerified"] = json!(verified);
            card["previewHeading"] = json!(format!("\u{2022} {name} \u{00B7} {fmt_str}"));
            card["previewSub"] = json!(format!("{variants} \u{00B7} {scheme}"));
            card["gamelistCaption"] = json!(format!("Gamelist Stage \u{00B7} {name}"));
            card["primaryActionLabel"] = json!(if !installed {
                "Download & Install [Planned]"
            } else if in_use {
                "Active Theme \u{2713}"
            } else {
                "Apply Theme"
            });
        }
        let selected = cards.get(selected_idx).cloned().unwrap_or(Value::Null);
        let sel_id = selected["id"].as_str().unwrap_or("");
        let axes: Vec<Value> = if let Some(esde) = self.esde.as_ref().filter(|e| e.id == sel_id) {
            esde.choices
                .iter()
                .enumerate()
                .map(|(idx, ch)| {
                    let val = ch.value();
                    json!({ "index": idx, "key": ch.key, "label": ch.label, "value": val, "displayValue": format!("{val} \u{25C0}\u{25B6}"), "editable": true })
                })
                .collect()
        } else {
            let var = selected["variants"].as_str().unwrap_or("Default");
            let scheme = selected["scheme"].as_str().unwrap_or("Dark");
            vec![
                json!({ "index": 0, "key": "Variant", "label": "Variant", "value": var, "displayValue": var, "editable": false }),
                json!({ "index": 1, "key": "ColorScheme", "label": "Color Scheme", "value": scheme, "displayValue": scheme, "editable": false }),
                json!({ "index": 2, "key": "AspectRatio", "label": "Aspect Ratio", "value": "Automatic", "displayValue": "Automatic", "editable": false }),
                json!({ "index": 3, "key": "FontSize", "label": "Font Size", "value": "Default", "displayValue": "Default", "editable": false }),
                json!({ "index": 4, "key": "Transitions", "label": "Transitions", "value": "Slide", "displayValue": "Slide", "editable": false }),
                json!({ "index": 5, "key": "Language", "label": "Language", "value": "English", "displayValue": "English", "editable": false }),
            ]
        };
        let format_chips = [
            ("all", "All Formats"),
            ("qml", "EmuSen QML"),
            ("esde", "ES-DE (.xml)"),
        ]
        .iter()
        .map(|(k, l)| json!({ "key": k, "label": l, "active": self.wb_format == *k }))
        .collect::<Vec<_>>();
        let compat_chips = [
            ("all", "All (71 Tested)"),
            ("verified", "Verified Clean (58/71)"),
            ("compatible", "Compatible (Minor Notes)"),
            ("experimental", "Experimental"),
        ]
        .iter()
        .map(|(k, l)| json!({ "key": k, "label": l, "active": self.wb_compat == *k }))
        .collect::<Vec<_>>();
        let licence_chips = [
            ("all", "All Licences"),
            ("oss", "Open Source (MIT/GPL/CC0)"),
            ("nc", "Non-Commercial (CC BY-NC-SA)"),
        ]
        .iter()
        .map(|(k, l)| json!({ "key": k, "label": l, "active": self.wb_licence == *k }))
        .collect::<Vec<_>>();
        let splash_chips = ["Eclipse", "Moonrise"]
            .iter()
            .map(|k| json!({ "key": k, "label": k, "active": self.wb_splash_pool == *k }))
            .collect::<Vec<_>>();
        let preview_chips = [("home", "Home"), ("gamelist", "Gamelist"), ("splash", "Splash")]
            .iter()
            .map(|(k, l)| json!({ "key": k, "label": l, "active": self.wb_preview_view == *k }))
            .collect::<Vec<_>>();
        let words = json!({
            "crumbSettings": "Settings & Tools",
            "crumbSep": "/",
            "crumbTools": "Tools",
            "title": "Themes & ES-DE",
            "plannedBadge": "Planned",
            "checkAll": "Check All Clean",
            "formatHeading": "FORMAT",
            "compatHeading": "ES-DE SURVEY COMPATIBILITY",
            "licenceHeading": "LICENCE",
            "splashHeading": "STARTUP SPLASH POOL",
            "axesHeading": "6 LIVE ES-DE THEME AXES",
            "verifyClean": "Verify Clean",
            "selectHint": "Select",
            "backHint": "Back to Tools",
            "libraryPreview": "Library Preview",
            "resumePlay": "Resume Play",
            "livePreview": "Live Preview",
        });
        let payload = json!({
            "mode": self.wb_mode,
            "isInstalledMode": self.wb_mode != "catalog",
            "isCatalogMode": self.wb_mode == "catalog",
            "installedModeKey": "installed",
            "catalogModeKey": "catalog",
            "installedCount": self.rows.len(),
            "catalogCount": 69,
            "installedTabLabel": format!("Installed Themes ({})", self.rows.len()),
            "catalogTabLabel": "Theme Catalog (69 ES-DE)",
            "formatFilter": self.wb_format,
            "compatFilter": self.wb_compat,
            "licenceFilter": self.wb_licence,
            "previewView": self.wb_preview_view,
            "isHomePreview": self.wb_preview_view == "home",
            "isGamelistPreview": self.wb_preview_view == "gamelist",
            "isSplashPreview": self.wb_preview_view == "splash",
            "splashPool": self.wb_splash_pool,
            "splashCaption": format!("Splash Pool: {}", self.wb_splash_pool),
            "accentTint": "#F3C9D2",
            "formatChips": format_chips,
            "compatChips": compat_chips,
            "licenceChips": licence_chips,
            "splashChips": splash_chips,
            "previewChips": preview_chips,
            "words": words,
            "notice": self.wb_notice,
            "cards": cards,
            "selected": selected,
            "axes": axes,
        });
        let text = payload.to_string();
        let q = QString::from(text.as_str());
        if self.workbench_json != q {
            self.as_mut().rust_mut().workbench_json = q;
            self.as_mut().rust_mut().workbench = crate::eclipse_list_model::json_to_variant(&text);
            self.as_mut().workbench_json_changed();
            self.as_mut().workbench_changed();
        }
    }

    pub fn set_workbench_mode(mut self: Pin<&mut Self>, mode: &QString) {
        let next = if mode.to_string() == "catalog" { "catalog" } else { "installed" };
        if self.wb_mode != next {
            self.as_mut().rust_mut().wb_mode = next.to_owned();
            self.as_mut().rust_mut().wb_notice.clear();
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
        if !next.is_empty() && self.wb_selected_id != next {
            self.as_mut().rust_mut().wb_selected_id = next.clone();
            self.as_mut().rust_mut().wb_notice.clear();
            self.as_mut().sync_focused_to_id(&next);
            self.sync_workbench();
        }
    }

    pub fn step_axis(mut self: Pin<&mut Self>, index: i32, by: i32) {
        if index < 0 {
            return;
        }
        if self.as_mut().step_choice_inner(index as usize, by) {
            self.as_mut().rows_changed();
            self.as_mut().sync_workbench();
            self.restyled(true);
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

    pub fn install_catalog_theme(mut self: Pin<&mut Self>, id: &QString) {
        let name = CATALOG_ENTRIES.iter().find(|c| c.id == id.to_string()).map_or("Theme", |c| c.name);
        self.as_mut().rust_mut().wb_notice = format!("{name}: Catalog downloads are planned for a future update.");
        self.sync_workbench();
    }

    pub fn handle_workbench_key(mut self: Pin<&mut Self>, key: i32) -> bool {
        if key == 0x0100_0000 {
            self.as_mut().workbench_backed();
            return true;
        }
        if key == 0x0100_0016 {
            self.set_workbench_mode(&QString::from("installed"));
            return true;
        }
        if key == 0x0100_0017 {
            self.set_workbench_mode(&QString::from("catalog"));
            return true;
        }
        let cards = self.filtered_cards();
        if cards.is_empty() {
            return false;
        }
        let cur = cards.iter().position(|c| c["id"].as_str() == Some(self.wb_selected_id.as_str())).unwrap_or(0) as i32;
        let len = cards.len() as i32;
        let next = match crate::search_eclipse::qt_nav_key(key) {
            Some(crate::search_eclipse::NavKey::Left) => crate::search_eclipse::grid_step(cur, cards.len(), 2, -1, 0),
            Some(crate::search_eclipse::NavKey::Right) => crate::search_eclipse::grid_step(cur, cards.len(), 2, 1, 0),
            Some(crate::search_eclipse::NavKey::Up) => {
                if cur >= 2 { cur - 2 } else if cur > 0 { cur - 1 } else { cur }
            }
            Some(crate::search_eclipse::NavKey::Down) => {
                if cur + 2 < len { cur + 2 } else if cur + 1 < len { cur + 1 } else { cur }
            }
            Some(crate::search_eclipse::NavKey::Accept) => {
                let id = self.wb_selected_id.clone();
                if self.wb_mode == "catalog" {
                    self.as_mut().install_catalog_theme(&QString::from(id.as_str()));
                } else {
                    self.as_mut().use_theme(&QString::from(id.as_str()));
                }
                return true;
            }
            _ => return false,
        };
        if next >= 0 && next != cur {
            if let Some(id) = cards.get(next as usize).and_then(|c| c["id"].as_str()).map(str::to_owned) {
                self.as_mut().rust_mut().wb_selected_id = id.clone();
                self.as_mut().sync_focused_to_id(&id);
                self.sync_workbench();
            }
        }
        true
    }

    pub fn handle_workbench_pad(mut self: Pin<&mut Self>, button: i32, repeat: bool) {
        if repeat {
            return;
        }
        use emusen_kit_core::input::UiButton;
        match button {
            b if b == UiButton::Back as i32 => self.as_mut().workbench_backed(),
            b if b == UiButton::PageUp as i32 => self.set_workbench_mode(&QString::from("installed")),
            b if b == UiButton::PageDown as i32 => self.set_workbench_mode(&QString::from("catalog")),
            b if b == UiButton::Left as i32 => { self.handle_workbench_key(0x0100_0012); }
            b if b == UiButton::Up as i32 => { self.handle_workbench_key(0x0100_0013); }
            b if b == UiButton::Right as i32 => { self.handle_workbench_key(0x0100_0014); }
            b if b == UiButton::Down as i32 => { self.handle_workbench_key(0x0100_0015); }
            b if b == UiButton::Accept as i32 => { self.handle_workbench_key(0x0100_0004); }
            b if b == UiButton::Screensaver as i32 => {
                let id = self.wb_selected_id.clone();
                if self.wb_mode != "catalog" && !id.is_empty() {
                    self.check(&QString::from(id.as_str()));
                }
            }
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
