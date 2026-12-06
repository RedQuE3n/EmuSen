//! Full-screen Eclipse 2.0 categorized core settings workbench model (live Pause, Cores, and Settings > Consoles).

use crate::session_model::qobject::SessionModel;
use cxx_qt_lib::QString;
use emusen_crystal_client::Runtime;
use serde_json::json;

mod ops;
mod state;

pub use state::{categorize_rows, filter_core_rows, Caller, CategoryTab, ChoiceItem, CoreSettingsState, EditScope, ProjectedRow};
use state::EMPTY_MESSAGE;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("emusen-qt-models/src/session_model.cxxqt.h");
        type SessionModel = crate::session_model::qobject::SessionModel;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary")]
        #[qproperty(QString, cores)]
        #[qproperty(QString, world)]
        #[qproperty(*mut SessionModel, session)]
        #[qproperty(QString, test_schema_json, cxx_name = "testSchemaJson")]
        #[qproperty(bool, open, READ, NOTIFY)]
        #[qproperty(QString, caller, READ, NOTIFY)]
        #[qproperty(QString, system, READ, NOTIFY)]
        #[qproperty(QString, console_name, cxx_name = "consoleName", READ, NOTIFY)]
        #[qproperty(QString, core_name, cxx_name = "coreName", READ, NOTIFY)]
        #[qproperty(QString, game_title, cxx_name = "gameTitle", READ, NOTIFY)]
        #[qproperty(QString, eyebrow, READ, NOTIFY)]
        #[qproperty(QString, header_title, cxx_name = "headerTitle", READ, NOTIFY)]
        #[qproperty(i32, planet, READ, NOTIFY)]
        #[qproperty(bool, is_libretro, cxx_name = "isLibretro", READ, NOTIFY)]
        #[qproperty(bool, live, READ, NOTIFY)]
        #[qproperty(bool, can_toggle_scope, cxx_name = "canToggleScope", READ, NOTIFY)]
        #[qproperty(QString, scope, READ, NOTIFY)]
        #[qproperty(bool, scope_is_game, cxx_name = "scopeIsGame", READ, NOTIFY)]
        #[qproperty(QString, scope_label, cxx_name = "scopeLabel", READ, NOTIFY)]
        #[qproperty(i32, focus_zone, cxx_name = "focusZone", READ, NOTIFY)]
        #[qproperty(i32, active_category_index, cxx_name = "activeCategoryIndex", READ, NOTIFY)]
        #[qproperty(i32, focused_row_index, cxx_name = "focusedRowIndex", READ, NOTIFY)]
        #[qproperty(QString, categories_json, cxx_name = "categoriesJson", READ, NOTIFY)]
        #[qproperty(QString, rows_json, cxx_name = "rowsJson", READ, NOTIFY)]
        #[qproperty(QString, focused_row_json, cxx_name = "focusedRowJson", READ, NOTIFY)]
        #[qproperty(QString, help_json, cxx_name = "helpJson", READ, NOTIFY)]
        #[qproperty(QString, action_lines, cxx_name = "actionLines", READ, CONSTANT)]
        #[qproperty(QString, counter_text, cxx_name = "counterText", READ, NOTIFY)]
        #[qproperty(QString, empty_message, cxx_name = "emptyMessage", READ, CONSTANT)]
        #[qproperty(QString, labels_json, cxx_name = "labelsJson", READ, CONSTANT)]
        #[qproperty(QString, notice, READ, NOTIFY)]
        type CoreSettingsModel = super::CoreSettingsModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_name = "openLive"]
        fn open_live(self: Pin<&mut CoreSettingsModel>, system: &QString, core_name: &QString, game_path: &QString, game_title: &QString);

        #[qinvokable]
        #[cxx_name = "openForCore"]
        fn open_for_core(self: Pin<&mut CoreSettingsModel>, system: &QString, core_name: &QString);

        #[qinvokable]
        #[cxx_name = "openForConsole"]
        fn open_for_console(self: Pin<&mut CoreSettingsModel>, system: &QString);

        #[qinvokable]
        #[cxx_name = "toggleScope"]
        fn toggle_scope(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        #[cxx_name = "stepCategory"]
        fn step_category(self: Pin<&mut CoreSettingsModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "selectCategory"]
        fn select_category(self: Pin<&mut CoreSettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectRow"]
        fn select_row(self: Pin<&mut CoreSettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "moveFocus"]
        fn move_focus(self: Pin<&mut CoreSettingsModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "moveZone"]
        fn move_zone(self: Pin<&mut CoreSettingsModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "stepValue"]
        fn step_value(self: Pin<&mut CoreSettingsModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "stepRow"]
        fn step_row(self: Pin<&mut CoreSettingsModel>, index: i32, delta: i32);

        #[qinvokable]
        #[cxx_name = "activateCurrent"]
        fn activate_current(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        #[cxx_name = "activateRow"]
        fn activate_row(self: Pin<&mut CoreSettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "setChoiceValue"]
        fn set_choice_value(self: Pin<&mut CoreSettingsModel>, value: &QString);

        #[qinvokable]
        #[cxx_name = "resetCurrent"]
        fn reset_current(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        #[cxx_name = "resetAll"]
        fn reset_all(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        fn close(self: Pin<&mut CoreSettingsModel>);

        #[qinvokable]
        #[cxx_name = "handleKey"]
        fn handle_key(self: Pin<&mut CoreSettingsModel>, key: i32, modifiers: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "handleAction"]
        fn handle_action(self: Pin<&mut CoreSettingsModel>, key: &QString);

        #[qsignal]
        fn closed(self: Pin<&mut CoreSettingsModel>, caller: QString);

        #[qsignal]
        #[cxx_name = "settingChanged"]
        fn setting_changed(self: Pin<&mut CoreSettingsModel>, key: QString, value: QString);
    }
}

pub struct CoreSettingsModelRust {
    platform_library: QString,
    cores: QString,
    world: QString,
    session: *mut SessionModel,
    test_schema_json: QString,
    open: bool,
    caller: QString,
    system: QString,
    console_name: QString,
    core_name: QString,
    game_title: QString,
    eyebrow: QString,
    header_title: QString,
    planet: i32,
    is_libretro: bool,
    live: bool,
    can_toggle_scope: bool,
    scope: QString,
    scope_is_game: bool,
    scope_label: QString,
    focus_zone: i32,
    active_category_index: i32,
    focused_row_index: i32,
    categories_json: QString,
    rows_json: QString,
    focused_row_json: QString,
    help_json: QString,
    action_lines: QString,
    counter_text: QString,
    empty_message: QString,
    labels_json: QString,
    notice: QString,
    state: CoreSettingsState,
    runtime: Option<Runtime>,
}

impl Default for CoreSettingsModelRust {
    fn default() -> Self {
        Self {
            platform_library: QString::default(),
            cores: QString::default(),
            world: QString::default(),
            session: core::ptr::null_mut(),
            test_schema_json: QString::default(),
            open: false,
            caller: QString::from(Caller::Pause.as_str()),
            system: QString::default(),
            console_name: QString::default(),
            core_name: QString::default(),
            game_title: QString::default(),
            eyebrow: QString::from(Caller::Pause.eyebrow()),
            header_title: QString::from("Core Options"),
            planet: -2,
            is_libretro: false,
            live: false,
            can_toggle_scope: false,
            scope: QString::from(EditScope::Console.as_str()),
            scope_is_game: false,
            scope_label: QString::from("Console Default"),
            focus_zone: 1,
            active_category_index: 0,
            focused_row_index: 0,
            categories_json: QString::from("[]"),
            rows_json: QString::from("[]"),
            focused_row_json: QString::from("{}"),
            help_json: QString::from("[]"),
            action_lines: QString::from("resetCurrent Screensaver\nresetAll Search\nprevCategory PageUp\nnextCategory PageDown\ntoggleScope Options\n"),
            counter_text: QString::default(),
            empty_message: QString::from(EMPTY_MESSAGE),
            labels_json: QString::from(
                json!({
                    "categories": "CATEGORIES",
                    "lbRb": "LB / RB",
                    "scopeHint": "Switch Scope",
                    "inspectorEmpty": "Select an option to inspect its hint, effect, and choices.",
                    "hintHeading": "DESCRIPTION",
                    "noteHeading": "NOTE",
                    "choicesHeading": "CHOICES",
                    "defaultBadge": "Default",
                    "currentBadge": "Current",
                    "lockedBadge": "Restart Required",
                    "modifiedBadge": "Modified",
                    "on": "On",
                    "off": "Off",
                    "resetOne": "Reset Default",
                    "resetAll": "Reset All"
                })
                .to_string(),
            ),
            notice: QString::default(),
            state: CoreSettingsState::default(),
            runtime: None,
        }
    }
}

