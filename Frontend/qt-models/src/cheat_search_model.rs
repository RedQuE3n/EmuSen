//! `CheatSearchModel`: Qt view model bridging `CheatSearchState` to `SessionService` and `DianashShell`.

use crate::cheat_search_logic::CheatSearchState;
use crate::eclipse_list_model::json_to_variant;
use core::pin::Pin;
use cxx_qt_lib::{QString, QVariant};
use emusen_crystal_client::SessionService;
use emusen_platform_client::dianash::DianashShell;
use emusen_platform_client::Platform;
use std::sync::Arc;

mod actions;
mod scan;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("emusen-qt-models/src/session_model.cxxqt.h");
        type SessionModel = crate::session_model::qobject::SessionModel;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(*mut SessionModel, session)]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        #[qproperty(bool, shown, READ, NOTIFY)]
        #[qproperty(i32, hit_count, cxx_name = "hitCount", READ, NOTIFY)]
        #[qproperty(i32, frozen_count, cxx_name = "frozenCount", READ, NOTIFY)]
        #[qproperty(bool, has_search, cxx_name = "hasSearch", READ, NOTIFY)]
        #[qproperty(bool, busy, READ, NOTIFY)]
        #[qproperty(QString, error_text, cxx_name = "errorText", READ, NOTIFY)]
        type CheatSearchModel = super::CheatSearchModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        fn open(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        fn close(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "syncSession"]
        fn sync_session(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "handleAction"]
        fn handle_action(self: Pin<&mut CheatSearchModel>, key: &QString);

        #[qinvokable]
        #[cxx_name = "setMode"]
        fn set_mode(self: Pin<&mut CheatSearchModel>, mode: &QString);

        #[qinvokable]
        #[cxx_name = "setModeKind"]
        fn set_mode_kind(self: Pin<&mut CheatSearchModel>, kind: i32);

        #[qinvokable]
        #[cxx_name = "setOp"]
        fn set_op(self: Pin<&mut CheatSearchModel>, op: &QString);

        #[qinvokable]
        #[cxx_name = "setWidth"]
        fn set_width(self: Pin<&mut CheatSearchModel>, width: i32);

        #[qinvokable]
        #[cxx_name = "setSign"]
        fn set_sign(self: Pin<&mut CheatSearchModel>, sign: &QString);

        #[qinvokable]
        #[cxx_name = "setSignKind"]
        fn set_sign_kind(self: Pin<&mut CheatSearchModel>, kind: i32);

        #[qinvokable]
        #[cxx_name = "setBase"]
        fn set_base(self: Pin<&mut CheatSearchModel>, base: &QString);

        #[qinvokable]
        #[cxx_name = "setBaseKind"]
        fn set_base_kind(self: Pin<&mut CheatSearchModel>, kind: i32);

        #[qinvokable]
        #[cxx_name = "toggleAligned"]
        fn toggle_aligned(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "cycleEndian"]
        fn cycle_endian(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "cycleSpace"]
        fn cycle_space(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "toggleShowAllSpaces"]
        fn toggle_show_all_spaces(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "setValueText"]
        fn set_value_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setHiText"]
        fn set_hi_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setAobText"]
        fn set_aob_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setPtrTargetText"]
        fn set_ptr_target_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setPtrMaxOffText"]
        fn set_ptr_max_off_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "nudgeValue"]
        fn nudge_value(self: Pin<&mut CheatSearchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "togglePad"]
        fn toggle_pad(self: Pin<&mut CheatSearchModel>, target: &QString);

        #[qinvokable]
        #[cxx_name = "togglePadKind"]
        fn toggle_pad_kind(self: Pin<&mut CheatSearchModel>, kind: i32);

        #[qinvokable]
        #[cxx_name = "pressPadKey"]
        fn press_pad_key(self: Pin<&mut CheatSearchModel>, key: &QString);

        #[qinvokable]
        #[cxx_name = "runScan"]
        fn run_scan(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "undoScan"]
        fn undo_scan(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "resetScan"]
        fn reset_scan(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "advancePlay"]
        fn advance_play(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "selectAddress"]
        fn select_address(self: Pin<&mut CheatSearchModel>, addr_hex: &QString, val: &QString);

        #[qinvokable]
        #[cxx_name = "selectHit"]
        fn select_hit(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "openPoke"]
        fn open_poke(self: Pin<&mut CheatSearchModel>, addr_hex: &QString, current_val: &QString);

        #[qinvokable]
        #[cxx_name = "openPokeHit"]
        fn open_poke_hit(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "cancelPoke"]
        fn cancel_poke(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "setPokeText"]
        fn set_poke_text(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "applyPoke"]
        fn apply_poke(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "freezeAddress"]
        fn freeze_address(self: Pin<&mut CheatSearchModel>, addr_hex: &QString, val: &QString);

        #[qinvokable]
        #[cxx_name = "toggleFreeze"]
        fn toggle_freeze(self: Pin<&mut CheatSearchModel>, addr_hex: &QString, current_val: &QString);

        #[qinvokable]
        #[cxx_name = "toggleFreezeHit"]
        fn toggle_freeze_hit(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "stepFreezeValue"]
        fn step_freeze_value(self: Pin<&mut CheatSearchModel>, freeze_id: i64, delta: i32);

        #[qinvokable]
        #[cxx_name = "removeFreeze"]
        fn remove_freeze(self: Pin<&mut CheatSearchModel>, freeze_id: i64);

        #[qinvokable]
        #[cxx_name = "graduateFreeze"]
        fn graduate_freeze(self: Pin<&mut CheatSearchModel>, freeze_id: i64, keep_freeze: bool);

        #[qinvokable]
        #[cxx_name = "stepFreezeIndex"]
        fn step_freeze_index(self: Pin<&mut CheatSearchModel>, index: i32, delta: i32);

        #[qinvokable]
        #[cxx_name = "removeFreezeIndex"]
        fn remove_freeze_index(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "graduateFreezeIndex"]
        fn graduate_freeze_index(self: Pin<&mut CheatSearchModel>, index: i32, keep_freeze: bool);

        #[qinvokable]
        #[cxx_name = "selectRomHit"]
        fn select_rom_hit(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "startWatch"]
        fn start_watch(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "refreshWatch"]
        fn refresh_watch(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "clearWatch"]
        fn clear_watch(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "runRomScan"]
        fn run_rom_scan(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "setRightTab"]
        fn set_right_tab(self: Pin<&mut CheatSearchModel>, tab: &QString);

        #[qinvokable]
        #[cxx_name = "setRightTabIndex"]
        fn set_right_tab_index(self: Pin<&mut CheatSearchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "setSaveTitle"]
        fn set_save_title(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "setSaveNotes"]
        fn set_save_notes(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "toggleSaveEnable"]
        fn toggle_save_enable(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "saveToYours"]
        fn save_to_yours(self: Pin<&mut CheatSearchModel>);

        #[qinvokable]
        #[cxx_name = "setCliInput"]
        fn set_cli_input(self: Pin<&mut CheatSearchModel>, text: &QString);

        #[qinvokable]
        #[cxx_name = "runCli"]
        fn run_cli(self: Pin<&mut CheatSearchModel>, cmd: &QString);

        #[qsignal]
        #[cxx_name = "cheatsSaved"]
        fn cheats_saved(self: Pin<&mut CheatSearchModel>);

        #[qsignal]
        #[cxx_name = "backRequested"]
        fn back_requested(self: Pin<&mut CheatSearchModel>);

        #[qsignal]
        #[cxx_name = "resumeRequested"]
        fn resume_requested(self: Pin<&mut CheatSearchModel>);
    }

    impl cxx_qt::Initialize for CheatSearchModel {}
}

pub struct CheatSearchModelRust {
    session: *mut crate::session_model::qobject::SessionModel,
    view: QVariant,
    shown: bool,
    hit_count: i32,
    frozen_count: i32,
    has_search: bool,
    busy: bool,
    error_text: QString,
    // Drop shell before service and platform so the attached session pointer always stays valid.
    shell: Option<DianashShell>,
    service: Option<SessionService>,
    platform: Option<Arc<Platform>>,
    attached_serial: Option<u32>,
    attached_game: String,
    state: CheatSearchState,
}

impl Default for CheatSearchModelRust {
    fn default() -> Self {
        let state = CheatSearchState::default();
        let view = json_to_variant(&state.to_json().to_string());
        Self {
            session: std::ptr::null_mut(),
            view,
            shown: false,
            hit_count: 0,
            frozen_count: 0,
            has_search: false,
            busy: false,
            error_text: QString::default(),
            shell: None,
            service: None,
            platform: None,
            attached_serial: None,
            attached_game: String::new(),
            state,
        }
    }
}

impl cxx_qt::Initialize for qobject::CheatSearchModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().on_session_changed(|m| m.sync_session()).release();
    }
}

