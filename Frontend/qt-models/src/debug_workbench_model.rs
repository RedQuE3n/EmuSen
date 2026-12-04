//! `DebugWorkbenchModel`: Qt QObject bridging dynamic Core Debug, `image://debug/`, `DianashShell`, and Telemetry.

use crate::debug_pictures::{self, Buffers, DebugImageSource};
use crate::debug_workbench::{
    build_debug_artifact_path, collect_view, collect_workbench, compute_mmio_field_toggle, dispatch_diag_op, dispatch_run_op,
    format_search_matches, parse_addr, parse_hex_u64, probe_audio_at, probe_bp_at, probe_disasm_at, probe_dma_at, probe_gfx_command,
    probe_hw_event_at, probe_hw_event_near, probe_memory_at, probe_mmio_reg, probe_palette, probe_palette_swatch, probe_register_at,
    probe_sprite, probe_stack_event_at, probe_stack_thread_at, probe_tile_at, probe_tilemap_at, probe_trace_at, probe_unit_reg, probe_vector_at, probe_watch_at, tool_for_tab, watch_probe,
    CliEntry, LiveDebugSource, WorkbenchState, MEMORY_PAGE_BYTES, MEM_SEARCH_KINDS,
};
use crate::help::pair_of;
use crate::pictures::Shown;
use core::pin::Pin;
use cxx_qt::casting::Upcast;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use emusen_crystal_client::service_flags::READ_ONLY;
use emusen_crystal_client::shapes::SessionId;
use emusen_crystal_client::Runtime;
use emusen_kit_core::input::UiButton;
use emusen_platform_client::dianash::{DianashConfig, DianashShell};
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

const HEX_PAD_KEYS: [&str; 20] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "A", "B", "C", "D", "E", "F", "\u{232B}", "Clear", "Cancel", "Apply",
];

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("emusen-qt-models/src/session_model.cxxqt.h");
        type SessionModel = crate::session_model::qobject::SessionModel;
        include!("emusen-qt-models/src/sys_telemetry.cxxqt.h");
        type SysTelemetryModel = crate::sys_telemetry::qobject::SysTelemetryModel;
        include!("emusen-kit-qt/src/kinds.cxxqt.h");
        #[namespace = "Pad"]
        type PadButton = emusen_kit_qt::kinds::ffi::PadButton;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary", READ, WRITE = set_platform_library, NOTIFY)]
        #[qproperty(*mut SessionModel, session)]
        #[qproperty(*mut SysTelemetryModel, telemetry)]
        #[qproperty(bool, open, READ, WRITE = set_open, NOTIFY)]
        #[qproperty(bool, auto_refresh, cxx_name = "autoRefresh", READ, WRITE = set_auto_refresh, NOTIFY)]
        #[qproperty(QString, active_tab, cxx_name = "activeTab", READ, WRITE = set_active_tab, NOTIFY)]
        #[qproperty(QString, active_tool, cxx_name = "activeTool", READ, NOTIFY)]
        #[qproperty(i32, active_tab_index, cxx_name = "activeTabIndex", READ, NOTIFY)]
        #[qproperty(i32, focus_zone, cxx_name = "focusZone", READ, WRITE = set_focus_zone, NOTIFY)]
        #[qproperty(i32, rail_cursor, cxx_name = "railCursor", READ, NOTIFY)]
        #[qproperty(i32, inspector_mode, cxx_name = "inspectorMode", READ, WRITE = set_inspector_mode, NOTIFY)]
        #[qproperty(i32, inspector_cursor, cxx_name = "inspectorCursor", READ, NOTIFY)]
        #[qproperty(bool, has_session, cxx_name = "hasSession", READ, NOTIFY)]
        #[qproperty(QString, system_label, cxx_name = "systemLabel", READ, NOTIFY)]
        #[qproperty(QString, core_label, cxx_name = "coreLabel", READ, NOTIFY)]
        #[qproperty(QString, view_json, cxx_name = "viewJson", READ, NOTIFY)]
        #[qproperty(QString, disasm_rows_json, cxx_name = "disasmRowsJson", READ, NOTIFY)]
        #[qproperty(QString, memory_rows_json, cxx_name = "memoryRowsJson", READ, NOTIFY)]
        #[qproperty(QString, registers_rows_json, cxx_name = "registersRowsJson", READ, NOTIFY)]
        #[qproperty(QString, call_stack_rows_json, cxx_name = "callStackRowsJson", READ, NOTIFY)]
        #[qproperty(QString, sprites_rows_json, cxx_name = "spritesRowsJson", READ, NOTIFY)]
        #[qproperty(QString, palettes_rows_json, cxx_name = "palettesRowsJson", READ, NOTIFY)]
        #[qproperty(QString, audio_rows_json, cxx_name = "audioRowsJson", READ, NOTIFY)]
        #[qproperty(QString, dma_rows_json, cxx_name = "dmaRowsJson", READ, NOTIFY)]
        #[qproperty(QString, vectors_rows_json, cxx_name = "vectorsRowsJson", READ, NOTIFY)]
        #[qproperty(QString, units_rows_json, cxx_name = "unitsRowsJson", READ, NOTIFY)]
        #[qproperty(QString, breakpoints_rows_json, cxx_name = "breakpointsRowsJson", READ, NOTIFY)]
        #[qproperty(QString, watches_rows_json, cxx_name = "watchesRowsJson", READ, NOTIFY)]
        #[qproperty(QString, freezes_rows_json, cxx_name = "freezesRowsJson", READ, NOTIFY)]
        #[qproperty(QString, labels_rows_json, cxx_name = "labelsRowsJson", READ, NOTIFY)]
        #[qproperty(QString, profile_rows_json, cxx_name = "profileRowsJson", READ, NOTIFY)]
        #[qproperty(QString, cli_rows_json, cxx_name = "cliRowsJson", READ, NOTIFY)]
        #[qproperty(QString, gfx_commands_rows_json, cxx_name = "gfxCommandsRowsJson", READ, NOTIFY)]
        #[qproperty(QString, trace_rows_json, cxx_name = "traceRowsJson", READ, NOTIFY)]
        #[qproperty(QString, hw_events_rows_json, cxx_name = "hwEventsRowsJson", READ, NOTIFY)]
        #[qproperty(QString, mem_search_rows_json, cxx_name = "memSearchRowsJson", READ, NOTIFY)]
        #[qproperty(QString, mmio_rows_json, cxx_name = "mmioRowsJson", READ, NOTIFY)]
        #[qproperty(QString, stack_health_json, cxx_name = "stackHealthJson", READ, NOTIFY)]
        #[qproperty(QString, stack_threads_rows_json, cxx_name = "stackThreadsRowsJson", READ, NOTIFY)]
        #[qproperty(QString, stack_events_rows_json, cxx_name = "stackEventsRowsJson", READ, NOTIFY)]
        #[qproperty(QString, empty_object_json, cxx_name = "emptyObjectJson", READ, CONSTANT)]
        #[qproperty(QString, footer_help, cxx_name = "footerHelp", READ, NOTIFY)]
        #[qproperty(QString, action_lines, cxx_name = "actionLines", READ, NOTIFY)]
        #[qproperty(QString, typing_action_lines, cxx_name = "typingActionLines", READ, CONSTANT)]
        #[qproperty(QString, cli_output, cxx_name = "cliOutput", READ, NOTIFY)]
        #[qproperty(QString, cli_draft, cxx_name = "cliDraft", READ, WRITE = set_cli_draft, NOTIFY)]
        #[qproperty(bool, cli_typing, cxx_name = "cliTyping", READ, WRITE = set_cli_typing, NOTIFY)]
        #[qproperty(QString, keyboard_purpose, cxx_name = "keyboardPurpose", READ, NOTIFY)]
        #[qproperty(QString, keyboard_prompt, cxx_name = "keyboardPrompt", READ, NOTIFY)]
        #[qproperty(bool, hex_pad_open, cxx_name = "hexPadOpen", READ, NOTIFY)]
        #[qproperty(QString, hex_pad_title, cxx_name = "hexPadTitle", READ, NOTIFY)]
        #[qproperty(QString, hex_pad_value, cxx_name = "hexPadValue", READ, NOTIFY)]
        #[qproperty(i32, hex_pad_cursor, cxx_name = "hexPadCursor", READ, NOTIFY)]
        #[qproperty(QString, hex_pad_keys_json, cxx_name = "hexPadKeysJson", READ, CONSTANT)]
        #[qproperty(QString, problem, READ, NOTIFY)]
        type DebugWorkbenchModel = super::DebugWorkbenchRust;

        #[cxx_name = "setPlatformLibrary"]
        fn set_platform_library(self: Pin<&mut DebugWorkbenchModel>, path: QString);

        #[cxx_name = "setOpen"]
        fn set_open(self: Pin<&mut DebugWorkbenchModel>, open: bool);

        #[cxx_name = "setAutoRefresh"]
        fn set_auto_refresh(self: Pin<&mut DebugWorkbenchModel>, auto_refresh: bool);

        #[cxx_name = "setActiveTab"]
        fn set_active_tab(self: Pin<&mut DebugWorkbenchModel>, tab: QString);

        #[cxx_name = "setFocusZone"]
        fn set_focus_zone(self: Pin<&mut DebugWorkbenchModel>, zone: i32);

        #[cxx_name = "setInspectorMode"]
        fn set_inspector_mode(self: Pin<&mut DebugWorkbenchModel>, mode: i32);

        #[cxx_name = "setCliTyping"]
        fn set_cli_typing(self: Pin<&mut DebugWorkbenchModel>, typing: bool);

        #[cxx_name = "setCliDraft"]
        fn set_cli_draft(self: Pin<&mut DebugWorkbenchModel>, draft: QString);

        #[qinvokable]
        fn refresh(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "selectTab"]
        fn select_tab(self: Pin<&mut DebugWorkbenchModel>, id: &QString);

        #[qinvokable]
        #[cxx_name = "selectTool"]
        fn select_tool(self: Pin<&mut DebugWorkbenchModel>, id: &QString);

        #[qinvokable]
        #[cxx_name = "stepTab"]
        fn step_tab(self: Pin<&mut DebugWorkbenchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "stepSubTab"]
        fn step_sub_tab(self: Pin<&mut DebugWorkbenchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "selectSpace"]
        fn select_space(self: Pin<&mut DebugWorkbenchModel>, name: &QString);

        #[qinvokable]
        #[cxx_name = "seekMemory"]
        fn seek_memory(self: Pin<&mut DebugWorkbenchModel>, addr_hex: &QString);

        #[qinvokable]
        #[cxx_name = "stepMemoryPage"]
        fn step_memory_page(self: Pin<&mut DebugWorkbenchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "selectMemoryCursor"]
        fn select_memory_cursor(self: Pin<&mut DebugWorkbenchModel>, offset: i32);

        #[qinvokable]
        #[cxx_name = "writeMemory"]
        fn write_memory(self: Pin<&mut DebugWorkbenchModel>, addr_hex: &QString, value_hex: &QString, width: i32);

        #[qinvokable]
        #[cxx_name = "selectCpu"]
        fn select_cpu(self: Pin<&mut DebugWorkbenchModel>, cpu: i32);

        #[qinvokable]
        #[cxx_name = "selectDisasmRow"]
        fn select_disasm_row(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "stepDisasm"]
        fn step_disasm(self: Pin<&mut DebugWorkbenchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "goToPc"]
        fn go_to_pc(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "setRegister"]
        fn set_register(self: Pin<&mut DebugWorkbenchModel>, name: &QString, value_hex: &QString);

        #[qinvokable]
        #[cxx_name = "runControl"]
        fn run_control(self: Pin<&mut DebugWorkbenchModel>, op: &QString);

        #[qinvokable]
        #[cxx_name = "toggleBreakpoint"]
        fn toggle_breakpoint(self: Pin<&mut DebugWorkbenchModel>, addr_hex: &QString);

        #[qinvokable]
        #[cxx_name = "toggleBreakpointEnabled"]
        fn toggle_breakpoint_enabled(self: Pin<&mut DebugWorkbenchModel>, id: i32, enabled: bool);

        #[qinvokable]
        #[cxx_name = "removeBreakpoint"]
        fn remove_breakpoint(self: Pin<&mut DebugWorkbenchModel>, id: i32);

        #[qinvokable]
        #[cxx_name = "addDataBreakpoint"]
        fn add_data_breakpoint(self: Pin<&mut DebugWorkbenchModel>, space: &QString, addr_hex: &QString, kind: &QString);

        #[qinvokable]
        #[cxx_name = "addWatch"]
        fn add_watch(self: Pin<&mut DebugWorkbenchModel>, space: &QString, addr_hex: &QString, length: i32);

        #[qinvokable]
        #[cxx_name = "removeWatch"]
        fn remove_watch(self: Pin<&mut DebugWorkbenchModel>, id: i32);

        #[qinvokable]
        #[cxx_name = "addFreeze"]
        fn add_freeze(self: Pin<&mut DebugWorkbenchModel>, space: &QString, addr_hex: &QString, value_hex: &QString);

        #[qinvokable]
        #[cxx_name = "removeFreeze"]
        fn remove_freeze(self: Pin<&mut DebugWorkbenchModel>, id: i32);

        #[qinvokable]
        #[cxx_name = "freezeObjectAddress"]
        fn freeze_object_address(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "addLabel"]
        fn add_label(self: Pin<&mut DebugWorkbenchModel>, addr_hex: &QString, name: &QString, comment: &QString);

        #[qinvokable]
        #[cxx_name = "removeLabel"]
        fn remove_label(self: Pin<&mut DebugWorkbenchModel>, name: &QString, addr_hex: &QString);

        #[qinvokable]
        #[cxx_name = "diagOp"]
        fn diag_op(self: Pin<&mut DebugWorkbenchModel>, kind: &QString, action: &QString);

        #[qinvokable]
        #[cxx_name = "setTileBpp"]
        fn set_tile_bpp(self: Pin<&mut DebugWorkbenchModel>, bpp: i32);

        #[qinvokable]
        #[cxx_name = "setTilePalette"]
        fn set_tile_palette(self: Pin<&mut DebugWorkbenchModel>, bank: i32);

        #[qinvokable]
        #[cxx_name = "setTileZoom"]
        fn set_tile_zoom(self: Pin<&mut DebugWorkbenchModel>, zoom: i32);

        #[qinvokable]
        #[cxx_name = "probeTile"]
        fn probe_tile(self: Pin<&mut DebugWorkbenchModel>, col: i32, row: i32);

        #[qinvokable]
        #[cxx_name = "probeTilemap"]
        fn probe_tilemap(self: Pin<&mut DebugWorkbenchModel>, col: i32, row: i32);

        #[qinvokable]
        #[cxx_name = "selectTilemapLayer"]
        fn select_tilemap_layer(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectGfxView"]
        fn select_gfx_view(self: Pin<&mut DebugWorkbenchModel>, id: &QString);

        #[qinvokable]
        #[cxx_name = "selectGfxCommand"]
        fn select_gfx_command(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectSprite"]
        fn select_sprite(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectPalette"]
        fn select_palette(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectPaletteSwatch"]
        fn select_palette_swatch(self: Pin<&mut DebugWorkbenchModel>, bank: i32, color_idx: i32);

        #[qinvokable]
        #[cxx_name = "selectAudioChannel"]
        fn select_audio_channel(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectDma"]
        fn select_dma(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectVector"]
        fn select_vector(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectUnitReg"]
        fn select_unit_reg(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectBreakpoint"]
        fn select_breakpoint(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectWatch"]
        fn select_watch(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "jumpToObjectMemory"]
        fn jump_to_object_memory(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "jumpToObjectAltMemory"]
        fn jump_to_object_alt_memory(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "watchObjectAddress"]
        fn watch_object_address(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "toggleChannelMute"]
        fn toggle_channel_mute(self: Pin<&mut DebugWorkbenchModel>, channel: i32);

        #[qinvokable]
        #[cxx_name = "runCli"]
        fn run_cli(self: Pin<&mut DebugWorkbenchModel>, line: &QString);

        #[qinvokable]
        #[cxx_name = "recallCliHistory"]
        fn recall_cli_history(self: Pin<&mut DebugWorkbenchModel>, delta: i32);

        #[qinvokable]
        #[cxx_name = "finishCliTyping"]
        fn finish_cli_typing(self: Pin<&mut DebugWorkbenchModel>, kept: bool, text: &QString);

        #[qinvokable]
        #[cxx_name = "openKeyboard"]
        fn open_keyboard(self: Pin<&mut DebugWorkbenchModel>, purpose: &QString, initial_text: &QString);

        #[qinvokable]
        #[cxx_name = "cycleDisasmHint"]
        fn cycle_disasm_hint(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "selectDisasmHint"]
        fn select_disasm_hint(self: Pin<&mut DebugWorkbenchModel>, hint: &QString);

        #[qinvokable]
        #[cxx_name = "selectRegister"]
        fn select_register(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "openRegisterWrite"]
        fn open_register_write(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "traceToggleArm"]
        fn trace_toggle_arm(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "traceClear"]
        fn trace_clear(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "traceSetCondition"]
        fn trace_set_condition(self: Pin<&mut DebugWorkbenchModel>, expr: &QString);

        #[qinvokable]
        #[cxx_name = "traceToggleStream"]
        fn trace_toggle_stream(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "traceExport"]
        fn trace_export(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "selectTraceRow"]
        fn select_trace_row(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "cdlToggleArm"]
        fn cdl_toggle_arm(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "cdlClear"]
        fn cdl_clear(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "cdlSave"]
        fn cdl_save(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "cdlLoad"]
        fn cdl_load(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "hwEventsToggleArm"]
        fn hw_events_toggle_arm(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "hwEventsToggleCategory"]
        fn hw_events_toggle_category(self: Pin<&mut DebugWorkbenchModel>, bit: i32);

        #[qinvokable]
        #[cxx_name = "hwEventsToggleWhich"]
        fn hw_events_toggle_which(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "hwEventsToggleBackdrop"]
        fn hw_events_toggle_backdrop(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "probeHwEventAt"]
        fn probe_hw_event_at_norm(self: Pin<&mut DebugWorkbenchModel>, norm_x: f64, norm_y: f64);

        #[qinvokable]
        #[cxx_name = "selectHwEvent"]
        fn select_hw_event(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "toggleTilemapRendered"]
        fn toggle_tilemap_rendered(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "toggleTilemapScroll"]
        fn toggle_tilemap_scroll(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "toggleTilemapSprites"]
        fn toggle_tilemap_sprites(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "toggleTilemapGrid"]
        fn toggle_tilemap_grid(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "cycleMemSearchKind"]
        fn cycle_mem_search_kind(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "runMemSearch"]
        fn run_mem_search(self: Pin<&mut DebugWorkbenchModel>, pattern: &QString);

        #[qinvokable]
        #[cxx_name = "clearMemSearch"]
        fn clear_mem_search(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "selectMemSearchMatch"]
        fn select_mem_search_match(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "toggleMemHeatmap"]
        fn toggle_mem_heatmap(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "toggleMemCdlOverlay"]
        fn toggle_mem_cdl_overlay(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "selectMmioGroup"]
        fn select_mmio_group(self: Pin<&mut DebugWorkbenchModel>, group: &QString);

        #[qinvokable]
        #[cxx_name = "selectMmioReg"]
        fn select_mmio_reg(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "toggleMmioField"]
        fn toggle_mmio_field(self: Pin<&mut DebugWorkbenchModel>, reg_index: i32, field_index: i32);

        #[qinvokable]
        #[cxx_name = "openHexPad"]
        fn open_hex_pad(self: Pin<&mut DebugWorkbenchModel>, purpose: &QString, initial_hex: &QString);

        #[qinvokable]
        #[cxx_name = "hexPadPress"]
        fn hex_pad_press(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "closeHexPad"]
        fn close_hex_pad(self: Pin<&mut DebugWorkbenchModel>, apply: bool);

        #[qinvokable]
        #[cxx_name = "triggerInspectorAction"]
        fn trigger_inspector_action(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "handlePadButton"]
        fn handle_pad_button(self: Pin<&mut DebugWorkbenchModel>, button: PadButton, repeat: bool);

        #[qinvokable]
        #[cxx_name = "handleKey"]
        fn handle_key(self: Pin<&mut DebugWorkbenchModel>, key: i32, modifiers: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "handleAction"]
        fn handle_action(self: Pin<&mut DebugWorkbenchModel>, key: &QString);

        #[qinvokable]
        #[cxx_name = "handleBack"]
        fn handle_back(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "clearProblem"]
        fn clear_problem(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "clearSessionIf"]
        fn clear_session_if(self: Pin<&mut DebugWorkbenchModel>, ptr_hex: &QString);

        #[qinvokable]
        #[cxx_name = "clearTelemetryIf"]
        fn clear_telemetry_if(self: Pin<&mut DebugWorkbenchModel>, ptr_hex: &QString);

        #[qinvokable]
        #[cxx_name = "dumpStackDiagnostics"]
        fn dump_stack_diagnostics(self: Pin<&mut DebugWorkbenchModel>);

        #[qinvokable]
        #[cxx_name = "selectStackThread"]
        fn select_stack_thread(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "selectStackEvent"]
        fn select_stack_event(self: Pin<&mut DebugWorkbenchModel>, index: i32);

        #[qsignal]
        #[cxx_name = "backRequested"]
        fn back_requested(self: Pin<&mut DebugWorkbenchModel>);

        #[qsignal]
        #[cxx_name = "fullViewRequested"]
        fn full_view_requested(self: Pin<&mut DebugWorkbenchModel>);

        #[qsignal]
        #[cxx_name = "dockCloseRequested"]
        fn dock_close_requested(self: Pin<&mut DebugWorkbenchModel>);

        #[qsignal]
        #[cxx_name = "telemetryScrollRequested"]
        fn telemetry_scroll_requested(self: Pin<&mut DebugWorkbenchModel>, delta: i32);
    }

    impl cxx_qt::Initialize for DebugWorkbenchModel {}
    impl cxx_qt::Threading for DebugWorkbenchModel {}
}

pub struct DebugWorkbenchRust {
    platform_library: QString,
    session: *mut qobject::SessionModel,
    telemetry: *mut qobject::SysTelemetryModel,
    open: bool,
    auto_refresh: bool,
    active_tab: QString,
    active_tool: QString,
    active_tab_index: i32,
    focus_zone: i32,
    rail_cursor: i32,
    inspector_mode: i32,
    inspector_cursor: i32,
    has_session: bool,
    system_label: QString,
    core_label: QString,
    view_json: QString,
    disasm_rows_json: QString,
    memory_rows_json: QString,
    registers_rows_json: QString,
    call_stack_rows_json: QString,
    sprites_rows_json: QString,
    palettes_rows_json: QString,
    audio_rows_json: QString,
    dma_rows_json: QString,
    vectors_rows_json: QString,
    units_rows_json: QString,
    breakpoints_rows_json: QString,
    watches_rows_json: QString,
    freezes_rows_json: QString,
    labels_rows_json: QString,
    profile_rows_json: QString,
    cli_rows_json: QString,
    gfx_commands_rows_json: QString,
    trace_rows_json: QString,
    hw_events_rows_json: QString,
    mem_search_rows_json: QString,
    mmio_rows_json: QString,
    stack_health_json: QString,
    stack_threads_rows_json: QString,
    stack_events_rows_json: QString,
    empty_object_json: QString,
    footer_help: QString,
    action_lines: QString,
    typing_action_lines: QString,
    cli_output: QString,
    cli_draft: QString,
    cli_typing: bool,
    keyboard_purpose: QString,
    keyboard_prompt: QString,
    cli_history_idx: Option<usize>,
    hex_pad_open: bool,
    hex_pad_title: QString,
    hex_pad_purpose: String,
    hex_pad_reg_name: String,
    hex_pad_value: QString,
    hex_pad_cursor: i32,
    hex_pad_max_len: usize,
    hex_pad_keys_json: QString,
    problem: QString,
    state: WorkbenchState,
    buffers: Buffers,
    shown: Shown,
    served: bool,
    shell: Option<DianashShell>,
    shell_path: String,
    last_doc: Value,
    last_mem_buf: Vec<u8>,
}

fn help_row(button: UiButton, label: &str) -> Value {
    json!({
        "button": button.index() as i32,
        "label": label,
        "pair": pair_of(button).map_or(-1, |b| b.index() as i32),
    })
}

fn build_footer_help(zone: i32, tab: &str, hex_pad: bool, cli_typing: bool, cpu_sub_pane: u8, writable_regs: bool) -> String {
    let entries = if hex_pad {
        vec![
            help_row(UiButton::Accept, "Press Key"),
            help_row(UiButton::Back, "Cancel"),
            help_row(UiButton::Screensaver, "Backspace"),
            help_row(UiButton::Search, "Clear"),
            help_row(UiButton::Menu, "Apply"),
        ]
    } else if cli_typing {
        vec![
            help_row(UiButton::Accept, "Key"),
            help_row(UiButton::Back, "Cancel"),
            help_row(UiButton::Search, "Space"),
            help_row(UiButton::Screensaver, "Run"),
        ]
    } else if zone == 0 {
        vec![
            help_row(UiButton::Accept, "Open Panel"),
            help_row(UiButton::Back, "Close"),
            help_row(UiButton::Screensaver, "Toggle Live"),
            help_row(UiButton::Search, "Quick CLI"),
            help_row(UiButton::PageUp, "Tools"),
            help_row(UiButton::Menu, "Pause / Run"),
        ]
    } else if zone == 2 {
        vec![
            help_row(UiButton::Accept, "Trigger Action"),
            help_row(UiButton::Back, "Stage"),
            help_row(UiButton::Screensaver, "Jump Mem"),
            help_row(UiButton::Search, "Freeze"),
            help_row(UiButton::PageUp, "Inspector Mode"),
        ]
    } else {
        let primary = match tab {
            "cpu" if cpu_sub_pane == 1 => {
                if writable_regs { "Edit Reg" } else { "Inspect Reg" }
            }
            "cpu" => "Toggle BP",
            "memory" => "Poke Byte",
            "units" => "Toggle Bit",
            "audio" => "Mute / Unmute",
            "cli" => "Type Command",
            "stack" => "Inspect Row",
            _ => "Inspect / Pin",
        };
        let west = match tab {
            "stack" => "Dump Diagnostics",
            _ => "View in Mem",
        };
        let secondary = match tab {
            "memory" => "Seek Hex",
            "cpu" | "breakpoints" => "Add BP",
            "stack" => "Refresh",
            _ => "Watch Addr",
        };
        vec![
            help_row(UiButton::Accept, primary),
            help_row(UiButton::Back, "Rail"),
            help_row(UiButton::Screensaver, west),
            help_row(UiButton::Search, secondary),
            help_row(UiButton::PageUp, "Tools"),
            help_row(UiButton::Menu, "Pause / Run"),
        ]
    };
    Value::Array(entries).to_string()
}

fn build_action_lines(hex_pad: bool) -> String {
    if hex_pad {
        "backspace Screensaver\nclear Search\napply Menu\n".to_owned()
    } else {
        "previous PageUp\nnext PageDown\nsubPrev First\nsubNext Last\ninspect Search\nmemory Screensaver\nrunToggle Menu\nstepOnce Options\n".to_owned()
    }
}

fn build_hex_pad_keys_json() -> String {
    let items: Vec<Value> = HEX_PAD_KEYS
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let kind = if i < 16 { "hex" } else if i == 19 { "apply" } else if i == 18 { "cancel" } else { "edit" };
            json!({ "index": i, "label": label, "kind": kind })
        })
        .collect();
    Value::Array(items).to_string()
}

impl Default for DebugWorkbenchRust {
    fn default() -> Self {
        let mut state = WorkbenchState::default();
        let (doc, _) = collect_view(None, &mut state, false, false);
        let active_tool = tool_for_tab(&state.active_tab).to_owned();
        let footer = build_footer_help(0, &state.active_tab, false, false, 0, false);
        DebugWorkbenchRust {
            platform_library: QString::default(),
            session: std::ptr::null_mut(),
            telemetry: std::ptr::null_mut(),
            open: false,
            auto_refresh: false,
            active_tab: QString::from(state.active_tab.as_str()),
            active_tool: QString::from(active_tool.as_str()),
            active_tab_index: 0,
            focus_zone: 0,
            rail_cursor: 0,
            inspector_mode: 0,
            inspector_cursor: 0,
            has_session: false,
            system_label: QString::default(),
            core_label: QString::default(),
            view_json: QString::from(doc.to_string().as_str()),
            disasm_rows_json: QString::from("[]"),
            memory_rows_json: QString::from("[]"),
            registers_rows_json: QString::from("[]"),
            call_stack_rows_json: QString::from("[]"),
            sprites_rows_json: QString::from("[]"),
            palettes_rows_json: QString::from("[]"),
            audio_rows_json: QString::from("[]"),
            dma_rows_json: QString::from("[]"),
            vectors_rows_json: QString::from("[]"),
            units_rows_json: QString::from("[]"),
            breakpoints_rows_json: QString::from("[]"),
            watches_rows_json: QString::from("[]"),
            freezes_rows_json: QString::from("[]"),
            labels_rows_json: QString::from("[]"),
            profile_rows_json: QString::from("[]"),
            cli_rows_json: QString::from("[]"),
            gfx_commands_rows_json: QString::from("[]"),
            trace_rows_json: QString::from("[]"),
            hw_events_rows_json: QString::from("[]"),
            mem_search_rows_json: QString::from("[]"),
            mmio_rows_json: QString::from("[]"),
            stack_health_json: QString::from(doc["stackHealth"].to_string().as_str()),
            stack_threads_rows_json: QString::from("[]"),
            stack_events_rows_json: QString::from("[]"),
            empty_object_json: QString::from("{}"),
            footer_help: QString::from(footer.as_str()),
            action_lines: QString::from(build_action_lines(false).as_str()),
            typing_action_lines: QString::from("space Search\ndone Screensaver\n"),
            cli_output: QString::default(),
            cli_draft: QString::default(),
            cli_typing: false,
            keyboard_purpose: QString::from("cli"),
            keyboard_prompt: QString::from("Enter DianaSh command (spaces, regs, mem WRAM 0 32, sysinfo)..."),
            cli_history_idx: None,
            hex_pad_open: false,
            hex_pad_title: QString::default(),
            hex_pad_purpose: String::new(),
            hex_pad_reg_name: String::new(),
            hex_pad_value: QString::default(),
            hex_pad_cursor: 0,
            hex_pad_max_len: 8,
            hex_pad_keys_json: QString::from(build_hex_pad_keys_json().as_str()),
            problem: QString::default(),
            state,
            buffers: Arc::new(Mutex::new(HashMap::new())),
            shown: Arc::new(Mutex::new(None)),
            served: false,
            shell: None,
            shell_path: String::new(),
            last_doc: doc,
            last_mem_buf: Vec::new(),
        }
    }
}

impl cxx_qt::Initialize for qobject::DebugWorkbenchModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().attach_peer_guards(true);
        self.as_mut().attach_peer_guards(false);
        self.as_mut()
            .on_session_changed(|mut m| {
                m.as_mut().attach_peer_guards(true);
                m.refresh();
            })
            .release();
        self.as_mut().on_telemetry_changed(|m| m.attach_peer_guards(false)).release();
        self.as_mut()
            .on_open_changed(|m| {
                if *m.open() {
                    m.refresh();
                }
            })
            .release();
    }
}

fn json_array_str(val: Option<&Value>) -> QString {
    match val {
        Some(v @ Value::Array(_)) => QString::from(v.to_string().as_str()),
        _ => QString::from("[]"),
    }
}

impl qobject::DebugWorkbenchModel {
    fn attach_peer_guards(self: Pin<&mut Self>, is_session: bool) {
        if is_session {
            if let Some(sess) = unsafe { self.session.as_ref() } {
                debug_pictures::ffi::watch_peer(self.as_ref().get_ref().upcast(), sess.upcast(), true);
            }
        } else if let Some(tel) = unsafe { self.telemetry.as_ref() } {
            debug_pictures::ffi::watch_peer(self.as_ref().get_ref().upcast(), tel.upcast(), false);
        }
    }

    pub fn clear_session_if(mut self: Pin<&mut Self>, ptr_hex: &QString) {
        if u64::from_str_radix(&ptr_hex.to_string(), 16).ok() == Some((self.session as usize) as u64) {
            {
                let mut r = self.as_mut().rust_mut();
                r.session = std::ptr::null_mut();
                *r.shown.lock().unwrap_or_else(PoisonError::into_inner) = None;
            }
            self.refresh();
        }
    }

    pub fn clear_telemetry_if(mut self: Pin<&mut Self>, ptr_hex: &QString) {
        if u64::from_str_radix(&ptr_hex.to_string(), 16).ok() == Some((self.telemetry as usize) as u64) {
            self.as_mut().rust_mut().telemetry = std::ptr::null_mut();
        }
    }

    /// Writes a full stack diagnostics bundle to Galaxia's canonical Logs directory and surfaces the path.
    pub fn dump_stack_diagnostics(mut self: Pin<&mut Self>) {
        let lib_path = self.platform_library.to_string();
        let platform = emusen_platform_client::diag::attached_platform()
            .or_else(|| (!lib_path.is_empty()).then(|| Platform::load(&lib_path).ok()).flatten());
        let target = platform
            .as_ref()
            .and_then(|p| p.directory(emusen_platform_client::galaxia::consts::DIR_LOGS).ok().flatten())
            .map(|dir| {
                let _ = std::fs::create_dir_all(&dir);
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                dir.join(format!("stack-diag-{ts}-{}.json", std::process::id()))
            });
        match emusen_platform_client::diag::dump_file(target.as_deref()) {
            Ok(Some(written)) => {
                self.as_mut().rust_mut().state.stack_last_dump = written;
                self.as_mut().set_problem_text("");
                self.refresh();
            }
            Ok(None) => self.as_mut().set_problem_text("Stack diagnostics are not initialized."),
            Err(err) => self.as_mut().set_problem_text(&format!("Dump Diagnostics failed: {err}")),
        }
    }

    pub fn select_stack_thread(mut self: Pin<&mut Self>, index: i32) {
        let idx = index.max(0) as usize;
        let probe = probe_stack_thread_at(&self.last_doc, idx);
        {
            let mut r = self.as_mut().rust_mut();
            r.state.stack_pane = 0;
            r.state.stack_thread_cursor = idx;
            if probe.is_some() {
                r.state.probe = probe;
            }
        }
        self.refresh();
    }

    pub fn select_stack_event(mut self: Pin<&mut Self>, index: i32) {
        let idx = index.max(0) as usize;
        let probe = probe_stack_event_at(&self.last_doc, idx);
        {
            let mut r = self.as_mut().rust_mut();
            r.state.stack_pane = 1;
            r.state.stack_event_cursor = idx;
            if probe.is_some() {
                r.state.probe = probe;
            }
        }
        self.refresh();
    }

    pub fn clear_problem(mut self: Pin<&mut Self>) {
        self.as_mut().set_problem_text("");
    }

    fn active_runtime_session(&self) -> (Option<(Runtime, SessionId)>, bool) {
        let Some(sess_ptr) = (unsafe { self.session.as_ref() }) else { return (None, false) };
        let shown = sess_ptr.shown_handle();
        let pair = shown.lock().unwrap_or_else(PoisonError::into_inner).clone();
        (pair, *sess_ptr.paused())
    }

    fn active_code_space(&self) -> String {
        self.last_doc["processors"]
            .as_array()
            .and_then(|arr| arr.iter().find(|p| p["index"].as_u64() == Some(u64::from(self.state.selected_cpu))))
            .and_then(|p| p["code_space"].as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| self.state.selected_space.clone())
    }

    fn sync_shown_provider(mut self: Pin<&mut Self>) {
        let pair = unsafe { self.session.as_ref() }.and_then(|s| s.shown_handle().lock().unwrap_or_else(PoisonError::into_inner).clone());
        let r = self.as_mut().rust_mut();
        *r.shown.lock().unwrap_or_else(PoisonError::into_inner) = pair;
    }

    fn ensure_pictures_served(mut self: Pin<&mut Self>) {
        if !self.served {
            let served = debug_pictures::ffi::debug_serve(
                self.as_ref().get_ref().upcast(),
                &QString::from(debug_pictures::NAME),
                DebugImageSource::new(self.shown.clone(), self.buffers.clone()),
            );
            self.as_mut().rust_mut().served = served;
        }
    }

    pub fn serve_pictures_on(&self, object: &cxx_qt::QObject) -> bool {
        debug_pictures::ffi::debug_serve(
            object,
            &QString::from(debug_pictures::NAME),
            DebugImageSource::new(self.shown.clone(), self.buffers.clone()),
        )
    }

    fn set_problem_text(mut self: Pin<&mut Self>, msg: &str) {
        let next = QString::from(msg);
        if self.problem != next {
            self.as_mut().rust_mut().problem = next;
            self.as_mut().problem_changed();
        }
    }

    fn update_help(mut self: Pin<&mut Self>) {
        let writable_regs = self.last_doc["writableRegisters"].as_bool().unwrap_or(false);
        let next_help = QString::from(
            build_footer_help(self.focus_zone, &self.state.active_tab, self.hex_pad_open, self.cli_typing, self.state.cpu_sub_pane, writable_regs)
                .as_str(),
        );
        let next_act = QString::from(build_action_lines(self.hex_pad_open).as_str());
        if self.footer_help != next_help {
            self.as_mut().rust_mut().footer_help = next_help;
            self.as_mut().footer_help_changed();
        }
        if self.action_lines != next_act {
            self.as_mut().rust_mut().action_lines = next_act;
            self.as_mut().action_lines_changed();
        }
    }

    fn ensure_shell(mut self: Pin<&mut Self>) -> bool {
        let path = self.platform_library.to_string();
        if path.is_empty() {
            self.as_mut().set_problem_text("DianaSh shell unavailable (no platformLibrary).");
            return false;
        }
        if self.shell.is_some() && self.shell_path == path {
            return true;
        }
        let platform = match Platform::load(&path) {
            Ok(p) => p,
            Err(err) => {
                self.as_mut().set_problem_text(&err.to_string());
                return false;
            }
        };
        let cfg = DianashConfig { sessions: false, interactive: false, root: None, budget_ms: 500 };
        match DianashShell::new(platform, Some(cfg)) {
            Ok(sh) => {
                self.as_mut().rust_mut().shell = Some(sh);
                self.as_mut().rust_mut().shell_path = path;
                true
            }
            Err(err) => {
                self.as_mut().set_problem_text(&err.to_string());
                false
            }
        }
    }

    fn set_platform_library(mut self: Pin<&mut Self>, path: QString) {
        if self.platform_library != path {
            self.as_mut().rust_mut().platform_library = path;
            self.as_mut().rust_mut().shell = None;
            self.as_mut().rust_mut().shell_path.clear();
            self.as_mut().platform_library_changed();
            self.refresh();
        }
    }

    fn set_open(mut self: Pin<&mut Self>, open: bool) {
        if self.open != open {
            self.as_mut().rust_mut().open = open;
            self.as_mut().open_changed();
            emusen_platform_client::diag::update_window_flag(emusen_platform_client::diag::window_flags::DEBUG_OPEN, open);
            emusen_platform_client::diag::record(
                emusen_platform_client::diag::Subsystem::Ui,
                emusen_platform_client::diag::Level::Info,
                emusen_platform_client::diag::EventKind::UiScreen,
                u64::from(open),
                0,
                if open { "debug_workbench_open" } else { "debug_workbench_close" },
            );
        }
    }

    fn set_auto_refresh(mut self: Pin<&mut Self>, auto_refresh: bool) {
        if self.auto_refresh != auto_refresh {
            self.as_mut().rust_mut().auto_refresh = auto_refresh;
            self.as_mut().auto_refresh_changed();
            self.refresh();
        }
    }

    fn set_active_tab(self: Pin<&mut Self>, tab: QString) {
        self.select_tab(&tab);
    }

    pub fn set_focus_zone(mut self: Pin<&mut Self>, zone: i32) {
        let clamped = zone.clamp(0, 2);
        if self.focus_zone != clamped {
            self.as_mut().rust_mut().focus_zone = clamped;
            self.as_mut().focus_zone_changed();
            self.as_mut().update_help();
        }
    }

    pub fn set_inspector_mode(mut self: Pin<&mut Self>, mode: i32) {
        let clamped = mode.rem_euclid(3);
        if self.inspector_mode != clamped {
            self.as_mut().rust_mut().inspector_mode = clamped;
            self.as_mut().inspector_mode_changed();
        }
    }

    pub fn set_cli_typing(mut self: Pin<&mut Self>, typing: bool) {
        if self.cli_typing != typing {
            if typing && self.keyboard_purpose.is_empty() {
                self.as_mut().rust_mut().keyboard_purpose = QString::from("cli");
                self.as_mut().keyboard_purpose_changed();
            }
            self.as_mut().rust_mut().cli_typing = typing;
            self.as_mut().cli_typing_changed();
            self.as_mut().update_help();
        }
    }

    pub fn set_cli_draft(mut self: Pin<&mut Self>, draft: QString) {
        if self.cli_draft != draft {
            self.as_mut().rust_mut().cli_draft = draft;
            self.as_mut().cli_draft_changed();
        }
    }

    pub fn open_keyboard(mut self: Pin<&mut Self>, purpose: &QString, initial_text: &QString) {
        let p = purpose.to_string();
        let prompt = match p.as_str() {
            "traceFilter" => "Condition expression (e.g. A == 0xFF)",
            "memSearch" => "Search pattern (e.g. A9 ?? 8D or HERO)",
            _ => "Enter DianaSh command (spaces, regs, mem WRAM 0 32, sysinfo)...",
        };
        {
            let mut r = self.as_mut().rust_mut();
            r.keyboard_purpose = QString::from(p.as_str());
            r.keyboard_prompt = QString::from(prompt);
            r.cli_draft = initial_text.clone();
        }
        self.as_mut().keyboard_purpose_changed();
        self.as_mut().keyboard_prompt_changed();
        self.as_mut().cli_draft_changed();
        self.as_mut().set_cli_typing(true);
    }

    pub fn finish_cli_typing(mut self: Pin<&mut Self>, kept: bool, text: &QString) {
        let purpose = self.keyboard_purpose.to_string();
        self.as_mut().rust_mut().keyboard_purpose = QString::from("cli");
        self.as_mut().rust_mut().keyboard_prompt = QString::from("Enter DianaSh command (spaces, regs, mem WRAM 0 32, sysinfo)...");
        self.as_mut().keyboard_purpose_changed();
        self.as_mut().keyboard_prompt_changed();
        self.as_mut().set_cli_typing(false);
        if !kept {
            return;
        }
        match purpose.as_str() {
            "traceFilter" => self.trace_set_condition(text),
            "memSearch" => self.run_mem_search(text),
            _ => {
                if !text.is_empty() {
                    self.run_cli(text);
                }
            }
        }
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().ensure_pictures_served();
        self.as_mut().sync_shown_provider();
        let (pair, paused) = self.active_runtime_session();
        let auto = self.auto_refresh;
        let collected = match pair {
            Some((rt, sid)) => match rt.session_service(sid, READ_ONLY) {
                Ok(svc) => {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    let mut st = self.state.clone();
                    let res = collect_workbench(Some(&src), &mut st, paused, auto);
                    self.as_mut().rust_mut().state = st;
                    res
                }
                Err(err) => {
                    self.as_mut().set_problem_text(&err.to_string());
                    let mut st = self.state.clone();
                    let res = collect_workbench(None, &mut st, paused, auto);
                    self.as_mut().rust_mut().state = st;
                    res
                }
            },
            None => {
                let mut st = self.state.clone();
                let res = collect_workbench(None, &mut st, paused, auto);
                self.as_mut().rust_mut().state = st;
                res
            }
        };
        // Sync core breakpoint halt back into SessionModel via queued invoke to avoid re-entrant &mut aliasing.
        if collected.core_halted && !paused {
            if let Some(s) = unsafe { self.session.as_ref() } {
                let _ = s.qt_thread().queue(|s| s.pause());
            }
        }
        let doc = collected.doc;
        let has_sess = doc["hasSession"].as_bool().unwrap_or(false);
        let tm_layer_key = format!("gfx_tilemap_{}", self.state.tilemap_layer);
        {
            let mut guard = self.buffers.lock().unwrap_or_else(PoisonError::into_inner);
            if !has_sess {
                guard.retain(|k, _| !k.starts_with("gfx_tilemap_"));
            } else if let Some(ref tm_buf) = collected.tilemap_render {
                guard.insert(tm_layer_key, tm_buf.clone());
            } else {
                guard.remove(&tm_layer_key);
            }
            for (key, maybe) in [
                ("tile_atlas", collected.tile_atlas),
                ("tilemap_render", collected.tilemap_render),
                ("sprite_atlas", collected.sprite_atlas),
                ("probe_preview", collected.probe_preview),
                ("audio_scope", collected.audio_scope),
                ("gfx_view", collected.gfx_image),
                ("hw_events", collected.hw_events_canvas),
            ] {
                if let Some(buf) = maybe {
                    guard.insert(key.to_owned(), buf);
                } else {
                    guard.remove(key);
                }
            }
        }
        let sys_lbl = doc["system"].as_str().unwrap_or("").to_owned();
        let core_lbl = doc["engine"].as_str().unwrap_or("").to_owned();
        let active_id = doc["activeTab"].as_str().unwrap_or("telemetry").to_owned();
        let active_tool_id = doc["activeTool"].as_str().unwrap_or("telemetry").to_owned();
        let active_idx = doc["tabs"]
            .as_array()
            .and_then(|arr| arr.iter().position(|t| t["id"].as_str() == Some(active_id.as_str())))
            .unwrap_or(0) as i32;
        let rail_idx = doc["tools"]
            .as_array()
            .and_then(|arr| arr.iter().position(|t| t["id"].as_str() == Some(active_tool_id.as_str())))
            .unwrap_or(0) as i32;

        let next_disasm = if !has_sess || active_tool_id == "cpu" { json_array_str(doc.get("disasm")) } else { self.disasm_rows_json.clone() };
        let next_mem = if !has_sess || active_tool_id == "memory" { json_array_str(doc.get("memoryRows")) } else { self.memory_rows_json.clone() };
        let next_regs = if !has_sess || active_tool_id == "cpu" { json_array_str(doc.get("registers")) } else { self.registers_rows_json.clone() };
        let next_stack = if !has_sess || active_tool_id == "cpu" { json_array_str(doc.get("callStack")) } else { self.call_stack_rows_json.clone() };
        let next_sprites = if !has_sess || active_tool_id == "ppu" { json_array_str(doc.get("sprites")) } else { self.sprites_rows_json.clone() };
        let next_palettes = if !has_sess || active_tool_id == "ppu" { json_array_str(doc.get("palettes")) } else { self.palettes_rows_json.clone() };
        let next_audio = if !has_sess || active_tool_id == "audio" { json_array_str(doc.get("audioChannels")) } else { self.audio_rows_json.clone() };
        let next_dma = if !has_sess || active_tool_id == "audio" { json_array_str(doc.get("dmaChannels")) } else { self.dma_rows_json.clone() };
        let next_vectors = if !has_sess || active_tool_id == "audio" { json_array_str(doc.get("vectors")) } else { self.vectors_rows_json.clone() };
        let next_units = if !has_sess || active_id == "units" { json_array_str(doc.get("hwUnits")) } else { self.units_rows_json.clone() };
        let next_bps = if !has_sess || active_tool_id == "cpu" { json_array_str(doc.get("breakpoints").and_then(|b| b.get("all"))) } else { self.breakpoints_rows_json.clone() };
        let next_watches = json_array_str(doc.get("watches"));
        let next_freezes = if !has_sess || active_tool_id == "memory" { json_array_str(doc.get("freezes")) } else { self.freezes_rows_json.clone() };
        let next_labels = if !has_sess || active_tool_id == "memory" || active_tool_id == "cpu" { json_array_str(doc.get("labelsList")) } else { self.labels_rows_json.clone() };
        let next_profile = if !has_sess || active_id == "profile" { json_array_str(doc.get("profile").and_then(|p| p.get("entries"))) } else { self.profile_rows_json.clone() };
        let next_cli = json_array_str(doc.get("cliHistory"));
        let next_gfx_cmds = if !has_sess || active_id == "gfx" { json_array_str(doc.get("gfxView").and_then(|g| g.get("entries"))) } else { self.gfx_commands_rows_json.clone() };
        let next_trace = if !has_sess || active_id == "trace" { json_array_str(doc.get("trace").and_then(|t| t.get("rows"))) } else { self.trace_rows_json.clone() };
        let next_hw_events = if !has_sess || active_id == "events" { json_array_str(doc.get("hwEvents").and_then(|e| e.get("events"))) } else { self.hw_events_rows_json.clone() };
        let next_mem_search = if !has_sess || active_tool_id == "memory" { json_array_str(doc.get("memSearch").and_then(|s| s.get("matches"))) } else { self.mem_search_rows_json.clone() };
        let next_mmio = if !has_sess || active_id == "units" { json_array_str(doc.get("mmio").and_then(|m| m.get("registers"))) } else { self.mmio_rows_json.clone() };
        let next_stack_health = QString::from(doc.get("stackHealth").map_or_else(|| "{}".to_owned(), Value::to_string).as_str());
        let next_stack_threads = if active_id == "stack" { json_array_str(doc.get("stackThreads")) } else { self.stack_threads_rows_json.clone() };
        let next_stack_events = if active_id == "stack" { json_array_str(doc.get("stackEvents")) } else { self.stack_events_rows_json.clone() };
        let doc_str = QString::from(doc.to_string().as_str());

        let changed_has = self.has_session != has_sess;
        let changed_sys = self.system_label.to_string() != sys_lbl;
        let changed_core = self.core_label.to_string() != core_lbl;
        let changed_tab = self.active_tab.to_string() != active_id;
        let changed_tool = self.active_tool.to_string() != active_tool_id;
        let changed_idx = self.active_tab_index != active_idx;
        let changed_rail = self.rail_cursor != rail_idx;
        let changed_view = self.view_json != doc_str;
        let c_disasm = self.disasm_rows_json != next_disasm;
        let c_mem = self.memory_rows_json != next_mem;
        let c_regs = self.registers_rows_json != next_regs;
        let c_stack = self.call_stack_rows_json != next_stack;
        let c_sprites = self.sprites_rows_json != next_sprites;
        let c_palettes = self.palettes_rows_json != next_palettes;
        let c_audio = self.audio_rows_json != next_audio;
        let c_dma = self.dma_rows_json != next_dma;
        let c_vectors = self.vectors_rows_json != next_vectors;
        let c_units = self.units_rows_json != next_units;
        let c_bps = self.breakpoints_rows_json != next_bps;
        let c_watches = self.watches_rows_json != next_watches;
        let c_freezes = self.freezes_rows_json != next_freezes;
        let c_labels = self.labels_rows_json != next_labels;
        let c_profile = self.profile_rows_json != next_profile;
        let c_cli = self.cli_rows_json != next_cli;
        let c_gfx_cmds = self.gfx_commands_rows_json != next_gfx_cmds;
        let c_trace = self.trace_rows_json != next_trace;
        let c_hw_events = self.hw_events_rows_json != next_hw_events;
        let c_mem_search = self.mem_search_rows_json != next_mem_search;
        let c_mmio = self.mmio_rows_json != next_mmio;
        let c_stack_health = self.stack_health_json != next_stack_health;
        let c_stack_threads = self.stack_threads_rows_json != next_stack_threads;
        let c_stack_events = self.stack_events_rows_json != next_stack_events;

        {
            let mut r = self.as_mut().rust_mut();
            r.last_doc = doc;
            r.last_mem_buf = collected.mem_buf;
            r.has_session = has_sess;
            r.system_label = QString::from(sys_lbl.as_str());
            r.core_label = QString::from(core_lbl.as_str());
            r.active_tab = QString::from(active_id.as_str());
            r.active_tool = QString::from(active_tool_id.as_str());
            r.active_tab_index = active_idx;
            r.rail_cursor = rail_idx;
            if changed_view {
                r.view_json = doc_str;
            }
            if c_disasm { r.disasm_rows_json = next_disasm; }
            if c_mem { r.memory_rows_json = next_mem; }
            if c_regs { r.registers_rows_json = next_regs; }
            if c_stack { r.call_stack_rows_json = next_stack; }
            if c_sprites { r.sprites_rows_json = next_sprites; }
            if c_palettes { r.palettes_rows_json = next_palettes; }
            if c_audio { r.audio_rows_json = next_audio; }
            if c_dma { r.dma_rows_json = next_dma; }
            if c_vectors { r.vectors_rows_json = next_vectors; }
            if c_units { r.units_rows_json = next_units; }
            if c_bps { r.breakpoints_rows_json = next_bps; }
            if c_watches { r.watches_rows_json = next_watches; }
            if c_freezes { r.freezes_rows_json = next_freezes; }
            if c_labels { r.labels_rows_json = next_labels; }
            if c_profile { r.profile_rows_json = next_profile; }
            if c_cli { r.cli_rows_json = next_cli; }
            if c_gfx_cmds { r.gfx_commands_rows_json = next_gfx_cmds; }
            if c_trace { r.trace_rows_json = next_trace; }
            if c_hw_events { r.hw_events_rows_json = next_hw_events; }
            if c_mem_search { r.mem_search_rows_json = next_mem_search; }
            if c_mmio { r.mmio_rows_json = next_mmio; }
            if c_stack_health { r.stack_health_json = next_stack_health; }
            if c_stack_threads { r.stack_threads_rows_json = next_stack_threads; }
            if c_stack_events { r.stack_events_rows_json = next_stack_events; }
        }
        if changed_has { self.as_mut().has_session_changed(); }
        if changed_sys { self.as_mut().system_label_changed(); }
        if changed_core { self.as_mut().core_label_changed(); }
        if changed_tab { self.as_mut().active_tab_changed(); }
        if changed_tool { self.as_mut().active_tool_changed(); }
        if changed_idx { self.as_mut().active_tab_index_changed(); }
        if changed_rail { self.as_mut().rail_cursor_changed(); }
        if c_disasm { self.as_mut().disasm_rows_json_changed(); }
        if c_mem { self.as_mut().memory_rows_json_changed(); }
        if c_regs { self.as_mut().registers_rows_json_changed(); }
        if c_stack { self.as_mut().call_stack_rows_json_changed(); }
        if c_sprites { self.as_mut().sprites_rows_json_changed(); }
        if c_palettes { self.as_mut().palettes_rows_json_changed(); }
        if c_audio { self.as_mut().audio_rows_json_changed(); }
        if c_dma { self.as_mut().dma_rows_json_changed(); }
        if c_vectors { self.as_mut().vectors_rows_json_changed(); }
        if c_units { self.as_mut().units_rows_json_changed(); }
        if c_bps { self.as_mut().breakpoints_rows_json_changed(); }
        if c_watches { self.as_mut().watches_rows_json_changed(); }
        if c_freezes { self.as_mut().freezes_rows_json_changed(); }
        if c_labels { self.as_mut().labels_rows_json_changed(); }
        if c_profile { self.as_mut().profile_rows_json_changed(); }
        if c_cli { self.as_mut().cli_rows_json_changed(); }
        if c_gfx_cmds { self.as_mut().gfx_commands_rows_json_changed(); }
        if c_trace { self.as_mut().trace_rows_json_changed(); }
        if c_hw_events { self.as_mut().hw_events_rows_json_changed(); }
        if c_mem_search { self.as_mut().mem_search_rows_json_changed(); }
        if c_mmio { self.as_mut().mmio_rows_json_changed(); }
        if c_stack_health { self.as_mut().stack_health_json_changed(); }
        if c_stack_threads { self.as_mut().stack_threads_rows_json_changed(); }
        if c_stack_events { self.as_mut().stack_events_rows_json_changed(); }
        if changed_view { self.as_mut().view_json_changed(); }
        self.as_mut().update_help();
    }

    pub fn select_tab(mut self: Pin<&mut Self>, id: &QString) {
        let next = id.to_string();
        if !next.is_empty() && self.state.active_tab != next {
            if next != "cli" {
                self.as_mut().set_cli_typing(false);
            }
            let tool = tool_for_tab(&next).to_owned();
            {
                let mut r = self.as_mut().rust_mut();
                r.state.active_tab = next.clone();
                r.state.tool_subtabs.insert(tool, next);
            }
            self.refresh();
        }
    }

    pub fn select_tool(mut self: Pin<&mut Self>, id: &QString) {
        let tool_id = id.to_string();
        let tools = self.last_doc.get("tools").and_then(Value::as_array).cloned().unwrap_or_default();
        let Some(group) = tools.iter().find(|g| g["id"].as_str() == Some(tool_id.as_str())) else {
            return;
        };
        let remembered = self.state.tool_subtabs.get(&tool_id).cloned();
        let sub_valid = remembered.as_ref().is_some_and(|r| {
            group["sub_tabs"].as_array().is_some_and(|arr| arr.iter().any(|s| s["id"].as_str() == Some(r.as_str())))
        });
        let next_tab = if sub_valid {
            remembered.unwrap()
        } else {
            group["default_tab"].as_str().unwrap_or(&tool_id).to_owned()
        };
        self.select_tab(&QString::from(next_tab.as_str()));
    }

    pub fn step_tab(mut self: Pin<&mut Self>, delta: i32) {
        let tools = self.last_doc.get("tools").and_then(Value::as_array).cloned().unwrap_or_default();
        if !tools.is_empty() {
            let cur_tool = tool_for_tab(&self.state.active_tab);
            let cur = tools.iter().position(|t| t["id"].as_str() == Some(cur_tool)).unwrap_or(0) as i32;
            let len = tools.len() as i32;
            let mut next = (cur + delta).rem_euclid(len);
            for _ in 0..len {
                if tools[next as usize]["supported"].as_bool().unwrap_or(false) {
                    break;
                }
                next = (next + if delta >= 0 { 1 } else { -1 }).rem_euclid(len);
            }
            if let Some(id) = tools.get(next as usize).and_then(|t| t["id"].as_str()) {
                self.select_tool(&QString::from(id));
                return;
            }
        }
        let tabs = self.last_doc.get("tabs").and_then(Value::as_array).cloned().unwrap_or_default();
        if tabs.is_empty() {
            return;
        }
        let cur = tabs.iter().position(|t| t["id"].as_str() == Some(self.state.active_tab.as_str())).unwrap_or(0) as i32;
        let next = (cur + delta).rem_euclid(tabs.len() as i32) as usize;
        if let Some(id) = tabs.get(next).and_then(|t| t["id"].as_str()) {
            self.select_tab(&QString::from(id));
        }
    }

    pub fn step_sub_tab(mut self: Pin<&mut Self>, delta: i32) {
        let subs = self.last_doc.get("subTabs").and_then(Value::as_array).cloned().unwrap_or_default();
        if subs.len() <= 1 {
            return;
        }
        let cur = subs.iter().position(|t| t["id"].as_str() == Some(self.state.active_tab.as_str())).unwrap_or(0) as i32;
        let len = subs.len() as i32;
        let next = (cur + delta).rem_euclid(len) as usize;
        if let Some(id) = subs.get(next).and_then(|t| t["id"].as_str()) {
            self.select_tab(&QString::from(id));
        }
    }

    pub fn select_space(mut self: Pin<&mut Self>, name: &QString) {
        let next = name.to_string();
        if !next.is_empty() {
            let rearm_heatmap = self.state.mem_heatmap_enabled;
            {
                let mut r = self.as_mut().rust_mut();
                r.state.selected_space = next.clone();
                r.state.memory_addr = 0;
                r.state.memory_cursor = 0;
                r.state.mem_search_matches.clear();
                r.state.mem_search_total = 0;
                r.state.mem_search_truncated = false;
                r.state.mem_search_cursor = 0;
            }
            if rearm_heatmap {
                self.as_mut().apply_service_op(|svc, sid| svc.counters_arm(sid, &next, None).map_err(|e| e.to_string()));
            } else {
                self.as_mut().refresh();
            }
            self.as_mut().sync_memory_probe();
        }
    }

    fn sync_memory_probe(mut self: Pin<&mut Self>) {
        let mem = self.last_mem_buf.clone();
        let off = self.state.memory_cursor;
        let pair = self.active_runtime_session().0;
        let mut st = self.state.clone();
        match pair {
            Some((rt, sid)) => {
                if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    probe_memory_at(Some(&src), &mut st, &mem, off);
                } else {
                    probe_memory_at(None, &mut st, &mem, off);
                }
            }
            None => probe_memory_at(None, &mut st, &mem, off),
        }
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn seek_memory(mut self: Pin<&mut Self>, addr_hex: &QString) {
        if let Some(addr) = parse_addr(&addr_hex.to_string()) {
            {
                let mut r = self.as_mut().rust_mut();
                r.state.memory_addr = addr & !0xF;
                r.state.memory_cursor = (addr & 0xF) as usize;
            }
            self.as_mut().refresh();
            self.as_mut().sync_memory_probe();
        }
    }

    pub fn step_memory_page(mut self: Pin<&mut Self>, delta: i32) {
        let step = (MEMORY_PAGE_BYTES as i64) * i64::from(delta);
        let cur = i64::from(self.state.memory_addr);
        let next = (cur + step).max(0) as u32;
        self.as_mut().rust_mut().state.memory_addr = next;
        self.as_mut().refresh();
        self.as_mut().sync_memory_probe();
    }

    pub fn select_memory_cursor(mut self: Pin<&mut Self>, offset: i32) {
        let clamped = (offset.max(0) as usize).min(MEMORY_PAGE_BYTES - 1);
        self.as_mut().rust_mut().state.memory_cursor = clamped;
        self.as_mut().sync_memory_probe();
    }

    fn apply_service_op<F>(mut self: Pin<&mut Self>, op: F)
    where
        F: FnOnce(&emusen_crystal_client::SessionService, SessionId) -> Result<(), String>,
    {
        let res = match self.active_runtime_session().0 {
            Some((rt, sid)) => match rt.session_service(sid, 0) {
                Ok(svc) => op(&svc, sid),
                Err(err) => Err(err.to_string()),
            },
            None => Err("No active emulation session.".to_owned()),
        };
        match res {
            Ok(()) => self.as_mut().set_problem_text(""),
            Err(err) => self.as_mut().set_problem_text(&err),
        }
        self.refresh();
    }

    pub fn write_memory(mut self: Pin<&mut Self>, addr_hex: &QString, value_hex: &QString, width: i32) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid hex address.");
            return;
        };
        let Some(val) = parse_addr(&value_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid hex value.");
            return;
        };
        let space = self.state.selected_space.clone();
        if space.is_empty() {
            self.as_mut().set_problem_text("No memory space selected.");
            return;
        }
        let w = match width {
            2 | 4 => width as usize,
            _ => 1,
        };
        let big = self.last_doc["byteOrder"].as_str().is_some_and(|s| s.eq_ignore_ascii_case("big"));
        let bytes = if big {
            match w {
                2 => {
                    let b = (val as u16).to_be_bytes();
                    [b[0], b[1], 0, 0]
                }
                4 => val.to_be_bytes(),
                _ => [val as u8, 0, 0, 0],
            }
        } else {
            val.to_le_bytes()
        };
        self.apply_service_op(|svc, sid| svc.space_write(sid, &space, addr, &bytes[..w]).map_err(|e| e.to_string()));
    }

    pub fn select_cpu(mut self: Pin<&mut Self>, cpu: i32) {
        if cpu >= 0 {
            {
                let mut r = self.as_mut().rust_mut();
                r.state.selected_cpu = cpu as u32;
                r.state.disasm_addr = None;
                r.state.disasm_cursor = 0;
            }
            self.refresh();
        }
    }

    pub fn select_disasm_row(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let disasm = self.last_doc["disasm"].as_array().cloned().unwrap_or_default();
        let code_space = self.active_code_space();
        let pair = self.active_runtime_session().0;
        let mut st = self.state.clone();
        st.cpu_sub_pane = 0;
        match pair {
            Some((rt, sid)) => {
                if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    probe_disasm_at(Some(&src), &mut st, &disasm, &code_space, index as usize);
                } else {
                    probe_disasm_at(None, &mut st, &disasm, &code_space, index as usize);
                }
            }
            None => probe_disasm_at(None, &mut st, &disasm, &code_space, index as usize),
        }
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn step_disasm(mut self: Pin<&mut Self>, delta: i32) {
        let base = self.state.disasm_addr.or_else(|| parse_addr(self.last_doc["pcHex"].as_str().unwrap_or("0"))).unwrap_or(0);
        let next = if delta < 0 { base.saturating_sub((-delta * 16) as u32) } else { base.saturating_add((delta * 16) as u32) };
        self.as_mut().rust_mut().state.disasm_addr = Some(next);
        self.refresh();
    }

    pub fn go_to_pc(mut self: Pin<&mut Self>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.state.disasm_addr = None;
            r.state.disasm_cursor = 0;
        }
        self.refresh();
    }

    pub fn set_register(mut self: Pin<&mut Self>, name: &QString, value_hex: &QString) {
        if !self.last_doc["writableRegisters"].as_bool().unwrap_or(false) {
            self.as_mut().set_problem_text("Active core exposes read-only registers.");
            return;
        }
        let reg = name.to_string();
        if reg.trim().is_empty() {
            self.as_mut().set_problem_text("Register name required.");
            return;
        }
        let Some(val) = parse_hex_u64(&value_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid hex register value.");
            return;
        };
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| svc.set_register(sid, cpu, &reg, val).map_err(|e| e.to_string()));
    }

    pub fn run_control(mut self: Pin<&mut Self>, op: &QString) {
        let op_str = op.to_string();
        if op_str == "pause" {
            if let Some(s) = unsafe { self.session.as_ref() } {
                let _ = s.qt_thread().queue(|s| s.pause());
            } else {
                self.refresh();
            }
            return;
        }
        if op_str == "resume" {
            if let Some((rt, sid)) = self.active_runtime_session().0 {
                let _ = dispatch_run_op(&rt, sid, "resume", self.state.selected_cpu);
            }
            if let Some(s) = unsafe { self.session.as_ref() } {
                let _ = s.qt_thread().queue(|s| s.resume());
            } else {
                self.refresh();
            }
            return;
        }
        let (pair, paused) = self.active_runtime_session();
        let mut stepped_async = false;
        match pair {
            Some((rt, sid)) => {
                if let Err(err) = dispatch_run_op(&rt, sid, &op_str, self.state.selected_cpu) {
                    self.as_mut().set_problem_text(&err);
                } else {
                    self.as_mut().set_problem_text("");
                    // Wake paused frame thread to run one step frame and emit `debugStepped` -> `refresh()`.
                    if paused {
                        if let Some(s) = unsafe { self.session.as_ref() } {
                            stepped_async = s.request_debug_step();
                        }
                    }
                }
            }
            None => self.as_mut().set_problem_text("No active emulation session."),
        }
        if !stepped_async {
            self.refresh();
        }
    }

    pub fn toggle_breakpoint(mut self: Pin<&mut Self>, addr_hex: &QString) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid breakpoint hex address.");
            return;
        };
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| {
            let list = svc.bp_list(sid, cpu).map_err(|e| e.to_string())?;
            let existing = list["code"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|bp| bp["address"].as_u64() == Some(u64::from(addr)))
                .and_then(|bp| bp["id"].as_u64());
            if let Some(id) = existing {
                svc.bp_remove(sid, cpu, id as u32).map_err(|e| e.to_string())
            } else {
                svc.bp_add(sid, cpu, &json!({ "address": addr, "end": addr })).map(drop).map_err(|e| e.to_string())
            }
        });
    }

    pub fn toggle_breakpoint_enabled(mut self: Pin<&mut Self>, id: i32, enabled: bool) {
        if id < 0 {
            return;
        }
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| svc.bp_set_enabled(sid, cpu, id as u32, enabled).map_err(|e| e.to_string()));
    }

    pub fn remove_breakpoint(self: Pin<&mut Self>, id: i32) {
        if id < 0 {
            return;
        }
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| svc.bp_remove(sid, cpu, id as u32).map_err(|e| e.to_string()));
    }

    pub fn add_data_breakpoint(mut self: Pin<&mut Self>, space: &QString, addr_hex: &QString, kind: &QString) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid data breakpoint hex address.");
            return;
        };
        let sp = space.to_string();
        let target_space = if sp.trim().is_empty() { self.state.selected_space.clone() } else { sp };
        if target_space.is_empty() {
            self.as_mut().set_problem_text("No memory space selected.");
            return;
        }
        let kind_str = kind.to_string();
        let mode = if kind_str.is_empty() { "write" } else { kind_str.as_str() };
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| {
            svc.bp_add_data(sid, cpu, &json!({ "space": target_space, "address": addr, "end": addr, "kind": mode }))
                .map(drop)
                .map_err(|e| e.to_string())
        });
    }

    pub fn add_watch(mut self: Pin<&mut Self>, space: &QString, addr_hex: &QString, length: i32) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid watch hex address.");
            return;
        };
        let sp = space.to_string();
        let target_space = if sp.trim().is_empty() { self.state.selected_space.clone() } else { sp };
        if target_space.is_empty() {
            self.as_mut().set_problem_text("No addressable memory space selected.");
            return;
        }
        self.apply_service_op(|svc, sid| {
            svc.watch_add(sid, &target_space, addr, length.max(1) as u32, emusen_crystal_client::consts::WATCH_WRITE)
                .map(drop)
                .map_err(|e| e.to_string())
        });
    }

    pub fn remove_watch(mut self: Pin<&mut Self>, id: i32) {
        if id < 0 {
            self.as_mut().set_problem_text("Invalid watch id.");
            return;
        }
        self.apply_service_op(|svc, sid| svc.watch_remove(sid, id as u32).map_err(|e| e.to_string()));
    }

    pub fn add_freeze(mut self: Pin<&mut Self>, space: &QString, addr_hex: &QString, value_hex: &QString) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid freeze hex address.");
            return;
        };
        let Some(val) = parse_addr(&value_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid freeze hex value.");
            return;
        };
        let sp = space.to_string();
        let target_space = if sp.trim().is_empty() { self.state.selected_space.clone() } else { sp };
        if target_space.is_empty() {
            self.as_mut().set_problem_text("No memory space selected.");
            return;
        }
        let big_endian = self.last_doc["byteOrder"].as_str() == Some("big");
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            use crate::debug_workbench::DebugSource;
            if val <= 0xFF {
                src.freeze_add(&target_space, addr, val).map(drop)
            } else {
                let width = if val <= 0xFFFF { 2 } else { 4 };
                src.freeze_add_wide(&target_space, addr, u64::from(val), width, big_endian).map(drop)
            }
        });
    }

    pub fn remove_freeze(mut self: Pin<&mut Self>, id: i32) {
        if id < 0 {
            return;
        }
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            use crate::debug_workbench::DebugSource;
            src.freeze_remove(id as u32)
        });
    }

    pub fn add_label(mut self: Pin<&mut Self>, addr_hex: &QString, name: &QString, comment: &QString) {
        let Some(addr) = parse_addr(&addr_hex.to_string()) else {
            self.as_mut().set_problem_text("Invalid label hex address.");
            return;
        };
        let label_name = name.to_string();
        let trimmed = label_name.trim();
        if trimmed.is_empty() {
            self.as_mut().set_problem_text("Label name cannot be empty.");
            return;
        }
        let comment_str = comment.to_string();
        let comment_opt = (!comment_str.trim().is_empty()).then_some(comment_str.trim());
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            use crate::debug_workbench::DebugSource;
            src.label_add(addr, trimmed, comment_opt)
        });
    }

    pub fn remove_label(self: Pin<&mut Self>, name: &QString, addr_hex: &QString) {
        let label_name = name.to_string();
        let name_opt = (!label_name.trim().is_empty()).then_some(label_name.trim());
        let addr = parse_addr(&addr_hex.to_string()).unwrap_or(0);
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            use crate::debug_workbench::DebugSource;
            src.label_remove(name_opt, addr)
        });
    }

    pub fn freeze_object_address(mut self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        if probe.space.is_empty() {
            self.as_mut().set_problem_text("No addressable space to freeze.");
            return;
        }
        let mut cur_val = 0u8;
        if let Some((rt, sid)) = self.active_runtime_session().0 {
            if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                let mut b = [0u8; 1];
                if svc.space_read(sid, &probe.space, probe.addr, &mut b).is_ok() {
                    cur_val = b[0];
                }
            }
        }
        let sp = QString::from(probe.space.as_str());
        let addr_q = QString::from(format!("{:X}", probe.addr).as_str());
        let val_q = QString::from(format!("{cur_val:02X}").as_str());
        self.add_freeze(&sp, &addr_q, &val_q);
    }

    pub fn diag_op(self: Pin<&mut Self>, kind: &QString, action: &QString) {
        let k = kind.to_string();
        let a = action.to_string();
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| dispatch_diag_op(svc, sid, cpu, &k, &a));
    }

    pub fn set_tile_bpp(mut self: Pin<&mut Self>, bpp: i32) {
        if matches!(bpp, 1 | 2 | 4 | 8) {
            self.as_mut().rust_mut().state.tile_bpp = bpp as u32;
            self.refresh();
        }
    }

    pub fn set_tile_palette(mut self: Pin<&mut Self>, bank: i32) {
        if bank >= 0 {
            self.as_mut().rust_mut().state.tile_palette = bank as usize;
            self.refresh();
        }
    }

    pub fn set_tile_zoom(mut self: Pin<&mut Self>, zoom: i32) {
        if matches!(zoom, 1 | 2 | 4 | 8) {
            self.as_mut().rust_mut().state.tile_zoom = zoom as u32;
            self.refresh();
        }
    }

    pub fn probe_tile(mut self: Pin<&mut Self>, col: i32, row: i32) {
        let (c, r) = (col.max(0) as u32, row.max(0) as u32);
        let pair = self.active_runtime_session().0;
        let mut st = self.state.clone();
        match pair {
            Some((rt, sid)) => {
                if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    probe_tile_at(Some(&src), &mut st, c, r);
                } else {
                    probe_tile_at(None, &mut st, c, r);
                }
            }
            None => probe_tile_at(None, &mut st, c, r),
        }
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn probe_tilemap(mut self: Pin<&mut Self>, col: i32, row: i32) {
        let (c, r) = (col.max(0) as u32, row.max(0) as u32);
        let stride = self.last_doc["tilemap"]["stride"].as_u64().unwrap_or(2) as u32;
        let pair = self.active_runtime_session().0;
        let mut st = self.state.clone();
        match pair {
            Some((rt, sid)) => {
                if let Ok(svc) = rt.session_service(sid, READ_ONLY) {
                    let src = LiveDebugSource { service: &svc, session: sid };
                    probe_tilemap_at(Some(&src), &mut st, c, r, stride);
                } else {
                    probe_tilemap_at(None, &mut st, c, r, stride);
                }
            }
            None => probe_tilemap_at(None, &mut st, c, r, stride),
        }
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_tilemap_layer(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        self.as_mut().rust_mut().state.tilemap_layer = index as usize;
        self.refresh();
    }

    pub fn select_gfx_view(mut self: Pin<&mut Self>, id: &QString) {
        let next = id.to_string();
        if !next.is_empty() {
            {
                let mut r = self.as_mut().rust_mut();
                r.state.selected_gfx_view = next;
                r.state.gfx_cmd_cursor = 0;
            }
            self.refresh();
        }
    }

    pub fn select_gfx_command(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let entries = self.last_doc["gfxView"]["entries"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_gfx_command(&mut st, &entries, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_sprite(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let sprites = self.last_doc["sprites"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_sprite(&mut st, &sprites, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_palette(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let palettes = self.last_doc["palettes"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_palette(&mut st, &palettes, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_palette_swatch(mut self: Pin<&mut Self>, bank: i32, color_idx: i32) {
        if bank < 0 || color_idx < 0 {
            return;
        }
        let palettes = self.last_doc["palettes"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_palette_swatch(&mut st, &palettes, bank as usize, color_idx as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_audio_channel(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let channels = self.last_doc["audioChannels"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_audio_at(&mut st, &channels, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_dma(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let dmas = self.last_doc["dmaChannels"].as_array().cloned().unwrap_or_default();
        let sp = self.state.selected_space.clone();
        let mut st = self.state.clone();
        probe_dma_at(&mut st, &dmas, index as usize, &sp);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_vector(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let vecs = self.last_doc["vectors"].as_array().cloned().unwrap_or_default();
        let cs = self.active_code_space();
        let mut st = self.state.clone();
        probe_vector_at(&mut st, &vecs, index as usize, &cs);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_unit_reg(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let units = self.last_doc["hwUnits"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_unit_reg(&mut st, &units, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_breakpoint(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let bps = self.last_doc["breakpoints"]["all"].as_array().cloned().unwrap_or_default();
        let cs = self.active_code_space();
        let mut st = self.state.clone();
        probe_bp_at(&mut st, &bps, index as usize, &cs);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_watch(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let watches = self.last_doc["watches"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_watch_at(&mut st, &watches, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn jump_to_object_memory(mut self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        if probe.space.is_empty() {
            self.as_mut().set_problem_text("No addressable memory space exposed for this object.");
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.state.selected_space = probe.space;
            r.state.memory_addr = probe.addr & !0xF;
            r.state.memory_cursor = (probe.addr & 0xF) as usize;
            r.state.active_tab = "memory".to_owned();
            r.state.tool_subtabs.insert("memory".to_owned(), "memory".to_owned());
        }
        self.as_mut().set_problem_text("");
        self.as_mut().refresh();
        self.as_mut().sync_memory_probe();
    }

    pub fn jump_to_object_alt_memory(mut self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        if probe.alt_space.is_empty() {
            self.as_mut().set_problem_text("No alternate memory space exposed for this object.");
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.state.selected_space = probe.alt_space;
            r.state.memory_addr = probe.alt_addr & !0xF;
            r.state.memory_cursor = (probe.alt_addr & 0xF) as usize;
            r.state.active_tab = "memory".to_owned();
            r.state.tool_subtabs.insert("memory".to_owned(), "memory".to_owned());
        }
        self.as_mut().set_problem_text("");
        self.as_mut().refresh();
        self.as_mut().sync_memory_probe();
    }

    pub fn watch_object_address(self: Pin<&mut Self>) {
        let Some(probe) = self.state.probe.clone() else { return };
        let cpu = self.state.selected_cpu;
        self.apply_service_op(|svc, sid| {
            let src = LiveDebugSource { service: svc, session: sid };
            watch_probe(&src, &probe, cpu).map(drop)
        });
    }

    pub fn toggle_channel_mute(self: Pin<&mut Self>, channel: i32) {
        if channel < 0 {
            return;
        }
        let channels = self.last_doc["audioChannels"].as_array().cloned().unwrap_or_default();
        let cur_muted = channels
            .iter()
            .find(|c| c["index"].as_i64() == Some(i64::from(channel)))
            .and_then(|c| c["muted"].as_bool())
            .unwrap_or(false);
        self.apply_service_op(|svc, sid| svc.set_channel_muted(sid, channel as u32, !cur_muted).map_err(|e| e.to_string()));
    }

    pub fn run_cli(mut self: Pin<&mut Self>, line: &QString) {
        let cmd = line.to_string();
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return;
        }
        // Clear CLI draft immediately on submit and reset history recall cursor.
        self.as_mut().rust_mut().cli_history_idx = None;
        self.as_mut().set_cli_draft(QString::default());
        if !self.as_mut().ensure_shell() {
            let msg = if self.problem.is_empty() { "DianaSh shell unavailable.".to_owned() } else { self.problem.to_string() };
            self.as_mut().rust_mut().state.cli_history.push(CliEntry { command: trimmed.to_owned(), output: msg, ok: false });
            self.refresh();
            return;
        }
        let svc = match self.active_runtime_session().0 {
            Some((rt, sid)) => match rt.session_service(sid, 0) {
                Ok(s) => Some(s),
                Err(err) => {
                    self.as_mut().set_problem_text(&err.to_string());
                    None
                }
            },
            None => None,
        };
        let (ok, output) = {
            let Some(shell) = self.shell.as_ref() else { return };
            let attached = if let Some(ref s) = svc {
                match unsafe { shell.attach_session(0, s.raw_session_services().cast()) } {
                    Ok(()) => Ok(()),
                    Err(err) => Err(err.to_string()),
                }
            } else {
                Ok(())
            };
            match attached {
                Err(err) => (false, err),
                Ok(()) => {
                    let res = shell.run(0, trimmed);
                    if svc.is_some() {
                        let _ = unsafe { shell.attach_session(0, std::ptr::null()) };
                    }
                    match res {
                        Ok((_, code, out)) => (code == 0, out.trim_end().to_owned()),
                        Err(e) => (false, e.to_string()),
                    }
                }
            }
        };
        let entry = CliEntry { command: trimmed.to_owned(), output: output.clone(), ok };
        {
            let mut r = self.as_mut().rust_mut();
            r.state.cli_history.push(entry);
            if r.state.cli_history.len() > 40 {
                r.state.cli_history.remove(0);
            }
            r.cli_output = QString::from(output.as_str());
        }
        self.as_mut().cli_output_changed();
        self.refresh();
    }

    pub fn recall_cli_history(mut self: Pin<&mut Self>, delta: i32) {
        let len = self.state.cli_history.len();
        if len == 0 {
            return;
        }
        let next_idx = match self.cli_history_idx {
            None => {
                if delta < 0 { Some(len - 1) } else { None }
            }
            Some(cur) => {
                if delta < 0 {
                    Some(cur.saturating_sub(1))
                } else if cur + 1 < len {
                    Some(cur + 1)
                } else {
                    None
                }
            }
        };
        self.as_mut().rust_mut().cli_history_idx = next_idx;
        let text = next_idx.and_then(|i| self.state.cli_history.get(i)).map_or_else(String::new, |e| e.command.clone());
        self.set_cli_draft(QString::from(text.as_str()));
    }

    pub fn open_hex_pad(mut self: Pin<&mut Self>, purpose: &QString, initial_hex: &QString) {
        let p = purpose.to_string();
        let (title, max_len) = match p.as_str() {
            "memSeek" => ("Seek Memory Address".to_owned(), 8usize),
            "memPoke" => ("Poke Byte / Value".to_owned(), 8usize),
            "bpAdd" => ("Toggle Code Breakpoint".to_owned(), 8usize),
            "watchAdd" => ("Add Data Watch Address".to_owned(), 8usize),
            "disasmSeek" => ("Seek Disassembly PC".to_owned(), 8usize),
            "freezeVal" => ("Freeze Byte Value".to_owned(), 2usize),
            "regWrite" => {
                let rn = if self.hex_pad_reg_name.is_empty() { "Register".to_owned() } else { self.hex_pad_reg_name.clone() };
                (format!("Write Register {rn}"), 16usize)
            }
            _ => ("Enter Hex Value".to_owned(), 8usize),
        };
        let init: String = initial_hex
            .to_string()
            .trim_start_matches("0x")
            .trim_start_matches("0X")
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .take(max_len)
            .collect::<String>()
            .to_uppercase();
        {
            let mut r = self.as_mut().rust_mut();
            r.hex_pad_purpose = p;
            r.hex_pad_title = QString::from(title.as_str());
            r.hex_pad_value = QString::from(init.as_str());
            r.hex_pad_max_len = max_len;
            r.hex_pad_cursor = 0;
            r.hex_pad_open = true;
        }
        self.as_mut().hex_pad_title_changed();
        self.as_mut().hex_pad_value_changed();
        self.as_mut().hex_pad_cursor_changed();
        self.as_mut().hex_pad_open_changed();
        self.as_mut().update_help();
    }

    pub fn hex_pad_press(mut self: Pin<&mut Self>, index: i32) {
        if !self.hex_pad_open || !(0..20).contains(&index) {
            return;
        }
        if self.hex_pad_cursor != index {
            self.as_mut().rust_mut().hex_pad_cursor = index;
            self.as_mut().hex_pad_cursor_changed();
        }
        match index {
            0..=15 => {
                let mut cur = self.hex_pad_value.to_string();
                if cur.len() < self.hex_pad_max_len {
                    cur.push_str(HEX_PAD_KEYS[index as usize]);
                    self.as_mut().rust_mut().hex_pad_value = QString::from(cur.as_str());
                    self.as_mut().hex_pad_value_changed();
                }
            }
            16 => {
                let mut cur = self.hex_pad_value.to_string();
                if cur.pop().is_some() {
                    self.as_mut().rust_mut().hex_pad_value = QString::from(cur.as_str());
                    self.as_mut().hex_pad_value_changed();
                }
            }
            17 => {
                if !self.hex_pad_value.is_empty() {
                    self.as_mut().rust_mut().hex_pad_value = QString::default();
                    self.as_mut().hex_pad_value_changed();
                }
            }
            18 => self.close_hex_pad(false),
            19 => self.close_hex_pad(true),
            _ => {}
        }
    }

    pub fn close_hex_pad(mut self: Pin<&mut Self>, apply: bool) {
        if !self.hex_pad_open {
            return;
        }
        let purpose = self.hex_pad_purpose.clone();
        let val = self.hex_pad_value.clone();
        self.as_mut().rust_mut().hex_pad_open = false;
        self.as_mut().hex_pad_open_changed();
        self.as_mut().update_help();
        if !apply || val.is_empty() {
            return;
        }
        match purpose.as_str() {
            "memSeek" => self.seek_memory(&val),
            "memPoke" => {
                let addr_hex = self.last_doc["memoryCursor"]["addrHex"].as_str().unwrap_or("0").to_owned();
                let digits = val.to_string().len();
                let width = if digits > 4 { 4 } else if digits > 2 { 2 } else { 1 };
                self.write_memory(&QString::from(addr_hex.as_str()), &val, width);
            }
            "bpAdd" => self.toggle_breakpoint(&val),
            "watchAdd" => {
                let sp = QString::from(self.state.selected_space.as_str());
                self.add_watch(&sp, &val, 1);
            }
            "disasmSeek" => {
                if let Some(addr) = parse_addr(&val.to_string()) {
                    self.as_mut().rust_mut().state.disasm_addr = Some(addr);
                    self.as_mut().rust_mut().state.disasm_cursor = 0;
                    self.refresh();
                }
            }
            "freezeVal" => {
                if let Some(probe) = self.state.probe.clone() {
                    let sp = QString::from(probe.space.as_str());
                    let a = QString::from(format!("{:X}", probe.addr).as_str());
                    self.add_freeze(&sp, &a, &val);
                }
            }
            "regWrite" => {
                let reg_name = self.hex_pad_reg_name.clone();
                if !reg_name.is_empty() {
                    self.set_register(&QString::from(reg_name.as_str()), &val);
                }
            }
            _ => {}
        }
    }

    pub fn cycle_disasm_hint(mut self: Pin<&mut Self>) {
        let hints: Vec<String> = self.last_doc["disasmHints"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default();
        if hints.len() <= 1 {
            return;
        }
        let cur = hints.iter().position(|h| h.eq_ignore_ascii_case(&self.state.disasm_hint)).unwrap_or(0);
        let next = hints[(cur + 1) % hints.len()].clone();
        self.as_mut().rust_mut().state.disasm_hint = next;
        self.refresh();
    }

    pub fn select_disasm_hint(mut self: Pin<&mut Self>, hint: &QString) {
        let next = hint.to_string();
        if !next.is_empty() {
            self.as_mut().rust_mut().state.disasm_hint = next;
            self.refresh();
        }
    }

    pub fn select_register(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let regs = self.last_doc["registers"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        st.cpu_sub_pane = 1;
        probe_register_at(&mut st, &regs, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn open_register_write(mut self: Pin<&mut Self>, index: i32) {
        if !self.last_doc["writableRegisters"].as_bool().unwrap_or(false) {
            self.as_mut().set_problem_text("Active core exposes read-only registers.");
            return;
        }
        let regs = self.last_doc["registers"].as_array().cloned().unwrap_or_default();
        let idx = if index < 0 { self.state.reg_cursor } else { index as usize };
        let Some(r) = regs.get(idx) else { return };
        let name = r.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
        let cur_hex = r.get("valueHex").and_then(Value::as_str).unwrap_or("").to_owned();
        if name.is_empty() {
            return;
        }
        self.as_mut().rust_mut().state.cpu_sub_pane = 1;
        self.as_mut().rust_mut().state.reg_cursor = idx;
        self.as_mut().rust_mut().hex_pad_reg_name = name;
        self.open_hex_pad(&QString::from("regWrite"), &QString::from(cur_hex.as_str()));
    }

    fn debug_artifact_path(&self, name: &str, ext: &str) -> String {
        build_debug_artifact_path(&self.platform_library.to_string(), &self.system_label.to_string(), name, ext)
    }

    pub fn trace_toggle_arm(self: Pin<&mut Self>) {
        let armed = self.last_doc["trace"]["armed"].as_bool().unwrap_or(false);
        let cpu = self.state.selected_cpu;
        let cond = self.state.trace_condition.clone();
        self.apply_service_op(|svc, sid| {
            if armed {
                svc.trace_disarm(sid).map_err(|e| e.to_string())
            } else {
                let cond_opt = (!cond.trim().is_empty()).then_some(cond.as_str());
                svc.trace_arm(sid, &[cpu], Some(4096), cond_opt, true, true).map_err(|e| e.to_string())
            }
        });
    }

    pub fn trace_clear(self: Pin<&mut Self>) {
        self.apply_service_op(|svc, sid| svc.trace_clear(sid).map_err(|e| e.to_string()));
    }

    pub fn trace_set_condition(mut self: Pin<&mut Self>, expr: &QString) {
        let cond = expr.to_string().trim().to_owned();
        self.as_mut().rust_mut().state.trace_condition = cond.clone();
        let armed = self.last_doc["trace"]["armed"].as_bool().unwrap_or(false);
        if armed {
            let cpu = self.state.selected_cpu;
            self.apply_service_op(|svc, sid| {
                let cond_opt = (!cond.is_empty()).then_some(cond.as_str());
                svc.trace_arm(sid, &[cpu], Some(4096), cond_opt, true, true).map_err(|e| e.to_string())
            });
        } else {
            self.refresh();
        }
    }

    pub fn trace_toggle_stream(mut self: Pin<&mut Self>) {
        let streaming = self.last_doc["trace"]["streaming"].as_bool().unwrap_or(false);
        let path = if streaming { None } else { Some(self.debug_artifact_path("stream", "trace")) };
        if let Some(ref p) = path {
            self.as_mut().rust_mut().state.trace_stream_path = p.clone();
        }
        self.apply_service_op(|svc, sid| svc.trace_stream(sid, path.as_deref()).map_err(|e| e.to_string()));
    }

    pub fn trace_export(mut self: Pin<&mut Self>) {
        let path = self.debug_artifact_path("export", "trace");
        self.as_mut().rust_mut().state.trace_last_export = path.clone();
        self.apply_service_op(|svc, sid| svc.trace_export(sid, &path, None).map(drop).map_err(|e| e.to_string()));
    }

    pub fn select_trace_row(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let rows = self.last_doc["trace"]["rows"].as_array().cloned().unwrap_or_default();
        let cs = self.active_code_space();
        let mut st = self.state.clone();
        probe_trace_at(&mut st, &rows, index as usize, &cs);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn cdl_toggle_arm(self: Pin<&mut Self>) {
        let sp = self.state.cdl_space.clone();
        if sp.is_empty() {
            return;
        }
        let armed = self.last_doc["cdl"]["armed"].as_bool().unwrap_or(false);
        self.apply_service_op(|svc, sid| {
            if armed { svc.cdl_disarm(sid, &sp) } else { svc.cdl_arm(sid, &sp) }.map_err(|e| e.to_string())
        });
    }

    pub fn cdl_clear(self: Pin<&mut Self>) {
        let sp = self.state.cdl_space.clone();
        if sp.is_empty() {
            return;
        }
        self.apply_service_op(|svc, sid| svc.cdl_clear(sid, &sp).map_err(|e| e.to_string()));
    }

    pub fn cdl_save(mut self: Pin<&mut Self>) {
        let sp = self.state.cdl_space.clone();
        if sp.is_empty() {
            return;
        }
        let path = self.debug_artifact_path(&sp, "cdl");
        self.as_mut().rust_mut().state.cdl_last_path = path.clone();
        self.apply_service_op(|svc, sid| svc.cdl_export(sid, &sp, Some(&path)).map(drop).map_err(|e| e.to_string()));
    }

    pub fn cdl_load(self: Pin<&mut Self>) {
        let sp = self.state.cdl_space.clone();
        if sp.is_empty() {
            return;
        }
        let path = if self.state.cdl_last_path.is_empty() {
            self.debug_artifact_path(&sp, "cdl")
        } else {
            self.state.cdl_last_path.clone()
        };
        self.apply_service_op(|svc, sid| svc.cdl_import(sid, &sp, &path, true).map_err(|e| e.to_string()));
    }

    pub fn hw_events_toggle_arm(self: Pin<&mut Self>) {
        let armed = self.last_doc["hwEvents"]["armed"].as_bool().unwrap_or(false);
        let mask = self.state.hw_events_mask;
        self.apply_service_op(|svc, sid| {
            if armed { svc.hw_events_disarm(sid) } else { svc.hw_events_arm(sid, mask) }.map_err(|e| e.to_string())
        });
    }

    pub fn hw_events_toggle_category(mut self: Pin<&mut Self>, bit: i32) {
        if bit <= 0 {
            return;
        }
        let next = self.state.hw_events_mask ^ (bit as u32);
        self.as_mut().rust_mut().state.hw_events_mask = next;
        let armed = self.last_doc["hwEvents"]["armed"].as_bool().unwrap_or(false);
        if armed {
            self.apply_service_op(|svc, sid| svc.hw_events_arm(sid, next).map_err(|e| e.to_string()));
        } else {
            self.refresh();
        }
    }

    pub fn hw_events_toggle_which(mut self: Pin<&mut Self>) {
        let next = if self.state.hw_events_which == 0 { 1 } else { 0 };
        self.as_mut().rust_mut().state.hw_events_which = next;
        self.refresh();
    }

    pub fn hw_events_toggle_backdrop(mut self: Pin<&mut Self>) {
        let next = !self.state.hw_events_backdrop;
        self.as_mut().rust_mut().state.hw_events_backdrop = next;
        self.refresh();
    }

    pub fn probe_hw_event_at_norm(mut self: Pin<&mut Self>, norm_x: f64, norm_y: f64) {
        let dots = self.last_doc["hwEvents"]["dotsPerScanline"].as_i64().unwrap_or(341).max(1) as f64;
        let lines = self.last_doc["hwEvents"]["totalScanlines"].as_i64().unwrap_or(262).max(1) as f64;
        let dot = (norm_x.clamp(0.0, 1.0) * (dots - 1.0)).round() as i32;
        let sl = (norm_y.clamp(0.0, 1.0) * (lines - 1.0)).round() as i32;
        let events = self.last_doc["hwEvents"]["events"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_hw_event_near(&mut st, &events, dot, sl);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn select_hw_event(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let events = self.last_doc["hwEvents"]["events"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        probe_hw_event_at(&mut st, &events, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn toggle_tilemap_rendered(mut self: Pin<&mut Self>) {
        let next = !self.state.tilemap_rendered_mode;
        self.as_mut().rust_mut().state.tilemap_rendered_mode = next;
        self.refresh();
    }

    pub fn toggle_tilemap_scroll(mut self: Pin<&mut Self>) {
        let next = !self.state.tilemap_show_scroll;
        self.as_mut().rust_mut().state.tilemap_show_scroll = next;
        self.refresh();
    }

    pub fn toggle_tilemap_sprites(mut self: Pin<&mut Self>) {
        let next = !self.state.tilemap_show_sprites;
        self.as_mut().rust_mut().state.tilemap_show_sprites = next;
        self.refresh();
    }

    pub fn toggle_tilemap_grid(mut self: Pin<&mut Self>) {
        let next = !self.state.tilemap_show_grid;
        self.as_mut().rust_mut().state.tilemap_show_grid = next;
        self.refresh();
    }

    pub fn cycle_mem_search_kind(mut self: Pin<&mut Self>) {
        let cur = MEM_SEARCH_KINDS.iter().position(|(k, _)| *k == self.state.mem_search_kind).unwrap_or(0);
        let (next_k, _) = MEM_SEARCH_KINDS[(cur + 1) % MEM_SEARCH_KINDS.len()];
        self.as_mut().rust_mut().state.mem_search_kind = next_k.to_owned();
        self.refresh();
    }

    pub fn run_mem_search(mut self: Pin<&mut Self>, pattern: &QString) {
        let pat = pattern.to_string().trim().to_owned();
        if pat.is_empty() {
            self.clear_mem_search();
            return;
        }
        let space = self.state.selected_space.clone();
        let kind = self.state.mem_search_kind.clone();
        if space.is_empty() {
            self.as_mut().set_problem_text("No memory space selected.");
            return;
        }
        let result = match self.active_runtime_session().0 {
            Some((rt, sid)) => match rt.session_service(sid, READ_ONLY) {
                Ok(svc) => svc
                    .space_search_json(sid, &json!({ "space": space, "kind": kind, "pattern": pat, "limit": 256 }))
                    .map_err(|e| e.to_string()),
                Err(err) => Err(err.to_string()),
            },
            None => Err("No active emulation session.".to_owned()),
        };
        match result {
            Ok(val) => {
                let raw = val.get("matches").and_then(Value::as_array).cloned().unwrap_or_default();
                let total = val.get("total_matches").and_then(Value::as_u64).unwrap_or(raw.len() as u64);
                let truncated = val.get("truncated").and_then(Value::as_bool).unwrap_or(false);
                let fmt = format_search_matches(raw, &space);
                {
                    let mut r = self.as_mut().rust_mut();
                    r.state.mem_search_pattern = pat;
                    r.state.mem_search_matches = fmt;
                    r.state.mem_search_total = total;
                    r.state.mem_search_truncated = truncated;
                    r.state.mem_search_cursor = 0;
                }
                self.as_mut().set_problem_text("");
            }
            Err(err) => self.as_mut().set_problem_text(&err),
        }
        self.refresh();
    }

    pub fn clear_mem_search(mut self: Pin<&mut Self>) {
        {
            let mut r = self.as_mut().rust_mut();
            r.state.mem_search_pattern.clear();
            r.state.mem_search_matches.clear();
            r.state.mem_search_total = 0;
            r.state.mem_search_truncated = false;
            r.state.mem_search_cursor = 0;
        }
        self.refresh();
    }

    pub fn select_mem_search_match(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let idx = index as usize;
        if let Some(m) = self.state.mem_search_matches.get(idx).cloned() {
            self.as_mut().rust_mut().state.mem_search_cursor = idx;
            if let Some(addr_hex) = m.get("addrHex").and_then(Value::as_str) {
                self.seek_memory(&QString::from(addr_hex));
            }
        }
    }

    pub fn toggle_mem_heatmap(mut self: Pin<&mut Self>) {
        let next = !self.state.mem_heatmap_enabled;
        self.as_mut().rust_mut().state.mem_heatmap_enabled = next;
        let sp = self.state.selected_space.clone();
        if next && !sp.is_empty() {
            self.apply_service_op(|svc, sid| svc.counters_arm(sid, &sp, None).map_err(|e| e.to_string()));
        } else {
            self.refresh();
        }
    }

    pub fn toggle_mem_cdl_overlay(mut self: Pin<&mut Self>) {
        let next = !self.state.mem_cdl_overlay_enabled;
        self.as_mut().rust_mut().state.mem_cdl_overlay_enabled = next;
        self.refresh();
    }

    pub fn select_mmio_group(mut self: Pin<&mut Self>, group: &QString) {
        let next = group.to_string();
        {
            let mut r = self.as_mut().rust_mut();
            r.state.mmio_group = next;
            r.state.mmio_cursor = 0;
        }
        self.refresh();
    }

    pub fn select_mmio_reg(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        let regs = self.last_doc["mmio"]["registers"].as_array().cloned().unwrap_or_default();
        let mut st = self.state.clone();
        if st.mmio_cursor != index as usize {
            st.mmio_field_cursor = 0;
        }
        probe_mmio_reg(&mut st, &regs, index as usize);
        self.as_mut().rust_mut().state = st;
        self.refresh();
    }

    pub fn toggle_mmio_field(mut self: Pin<&mut Self>, reg_index: i32, field_index: i32) {
        if reg_index < 0 || field_index < 0 {
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.state.mmio_cursor = reg_index as usize;
            r.state.mmio_field_cursor = field_index as usize;
        }
        let regs = self.last_doc["mmio"]["registers"].as_array().cloned().unwrap_or_default();
        let Some(reg) = regs.get(reg_index as usize) else { return };
        let Some((unit_id, unit_reg, next_val)) = compute_mmio_field_toggle(reg, field_index as usize) else {
            self.as_mut().set_problem_text("Selected MMIO register is read-only or not backed by a writable unit.");
            return;
        };
        self.apply_service_op(|svc, sid| svc.set_register(sid, unit_id, &unit_reg, next_val).map_err(|e| e.to_string()));
    }

    pub fn trigger_inspector_action(mut self: Pin<&mut Self>, index: i32) {
        match index {
            0 => self.jump_to_object_memory(),
            1 => {
                let cur_hex = self.state.probe.as_ref().map(|p| format!("{:X}", p.addr)).unwrap_or_default();
                if self.state.probe.as_ref().is_some_and(|p| !p.space.is_empty()) {
                    self.open_hex_pad(&QString::from("memPoke"), &QString::from(""));
                } else {
                    self.open_hex_pad(&QString::from("memSeek"), &QString::from(cur_hex.as_str()));
                }
            }
            2 => self.freeze_object_address(),
            3 => self.watch_object_address(),
            4 => {
                if let Some(probe) = self.state.probe.clone() {
                    self.toggle_breakpoint(&QString::from(format!("{:X}", probe.addr).as_str()));
                }
            }
            _ => {}
        }
    }

    fn toggle_pause_resume(self: Pin<&mut Self>) {
        let paused = self.last_doc["paused"].as_bool().unwrap_or(false);
        let op = if paused { "resume" } else { "pause" };
        self.run_control(&QString::from(op));
    }

    fn context_single_step(self: Pin<&mut Self>) {
        let op = match self.state.active_tab.as_str() {
            "cpu" | "breakpoints" | "profile" => "step",
            _ => "stepFrame",
        };
        self.run_control(&QString::from(op));
    }

    pub fn handle_action(mut self: Pin<&mut Self>, key: &QString) {
        if self.hex_pad_open {
            match key.to_string().as_str() {
                "backspace" => self.hex_pad_press(16),
                "clear" => self.hex_pad_press(17),
                "apply" => self.close_hex_pad(true),
                _ => {}
            }
            return;
        }
        match key.to_string().as_str() {
            "previous" => {
                if self.focus_zone == 2 {
                    let next = self.inspector_mode - 1;
                    self.as_mut().set_inspector_mode(next);
                } else {
                    self.as_mut().step_tab(-1);
                }
            }
            "next" => {
                if self.focus_zone == 2 {
                    let next = self.inspector_mode + 1;
                    self.as_mut().set_inspector_mode(next);
                } else {
                    self.as_mut().step_tab(1);
                }
            }
            "memory" => {
                if self.focus_zone == 0 {
                    let next = !self.auto_refresh;
                    self.as_mut().set_auto_refresh(next);
                } else if self.state.active_tab == "stack" {
                    self.as_mut().dump_stack_diagnostics();
                } else {
                    self.as_mut().jump_to_object_memory();
                }
            }
            "inspect" => {
                if self.focus_zone == 0 {
                    self.as_mut().select_tool(&QString::from("cli"));
                } else if self.focus_zone == 2 {
                    self.as_mut().freeze_object_address();
                } else if self.state.active_tab == "stack" {
                    self.as_mut().refresh();
                } else if self.state.active_tab == "memory" {
                    let cur = self.last_doc["memoryCursor"]["addrHex"].as_str().unwrap_or("0").to_owned();
                    self.as_mut().open_hex_pad(&QString::from("memSeek"), &QString::from(cur.as_str()));
                } else if self.state.active_tab == "cpu" || self.state.active_tab == "breakpoints" {
                    let cur = self.last_doc["pcHex"].as_str().unwrap_or("").to_owned();
                    self.as_mut().open_hex_pad(&QString::from("bpAdd"), &QString::from(cur.as_str()));
                } else {
                    self.as_mut().watch_object_address();
                }
            }
            "subPrev" => self.as_mut().step_sub_tab(-1),
            "subNext" => self.as_mut().step_sub_tab(1),
            "runToggle" => self.as_mut().toggle_pause_resume(),
            "stepOnce" => self.as_mut().context_single_step(),
            _ => {}
        }
    }

    pub fn handle_back(mut self: Pin<&mut Self>) {
        if self.hex_pad_open {
            self.close_hex_pad(false);
        } else if self.cli_typing {
            self.set_cli_typing(false);
        } else if self.focus_zone == 2 {
            self.set_focus_zone(1);
        } else if self.focus_zone == 1 {
            self.set_focus_zone(0);
        } else {
            self.back_requested();
        }
    }

    pub fn handle_pad_button(mut self: Pin<&mut Self>, button: qobject::PadButton, _repeat: bool) {
        let Some(btn) = emusen_kit_qt::kinds::ui_button(button) else { return };
        if self.cli_typing {
            return;
        }
        match btn {
            UiButton::Menu => self.as_mut().toggle_pause_resume(),
            UiButton::Options => self.as_mut().context_single_step(),
            UiButton::PageUp => self.as_mut().handle_action(&QString::from("previous")),
            UiButton::PageDown => self.as_mut().handle_action(&QString::from("next")),
            UiButton::First => self.as_mut().step_sub_tab(-1),
            UiButton::Last => self.as_mut().step_sub_tab(1),
            UiButton::Screensaver => {
                let key = if self.hex_pad_open { "backspace" } else { "memory" };
                self.as_mut().handle_action(&QString::from(key));
            }
            UiButton::Search => {
                let key = if self.hex_pad_open { "clear" } else { "inspect" };
                self.as_mut().handle_action(&QString::from(key));
            }
            UiButton::Up => { self.as_mut().handle_key(0x0100_0013, 0); }
            UiButton::Down => { self.as_mut().handle_key(0x0100_0015, 0); }
            UiButton::Left => { self.as_mut().handle_key(0x0100_0012, 0); }
            UiButton::Right => { self.as_mut().handle_key(0x0100_0014, 0); }
            UiButton::Accept => { self.as_mut().handle_key(0x0100_0004, 0); }
            UiButton::Back => { self.as_mut().handle_key(0x0100_0000, 0); }
            _ => {}
        }
    }

    pub fn handle_key(mut self: Pin<&mut Self>, key: i32, modifiers: i32) -> bool {
        const KEY_LEFT: i32 = 0x0100_0012;
        const KEY_UP: i32 = 0x0100_0013;
        const KEY_RIGHT: i32 = 0x0100_0014;
        const KEY_DOWN: i32 = 0x0100_0015;
        const KEY_PAGE_UP: i32 = 0x0100_0016;
        const KEY_PAGE_DOWN: i32 = 0x0100_0017;
        const KEY_RETURN: i32 = 0x0100_0004;
        const KEY_ENTER: i32 = 0x0100_0005;
        const KEY_ESCAPE: i32 = 0x0100_0000;
        const KEY_BACKSPACE: i32 = 0x0100_0003;
        const KEY_BRACKET_LEFT: i32 = 0x5B;
        const KEY_BRACKET_RIGHT: i32 = 0x5D;
        const KEY_F5: i32 = 0x0100_0034;
        const KEY_F9: i32 = 0x0100_0038;
        const KEY_F10: i32 = 0x0100_0039;
        const MOD_SHIFT: i32 = 0x0200_0000;
        const MOD_CTRL: i32 = 0x0400_0000;

        if self.hex_pad_open {
            match key {
                KEY_ESCAPE => {
                    self.as_mut().close_hex_pad(false);
                    return true;
                }
                KEY_BACKSPACE => {
                    self.as_mut().hex_pad_press(16);
                    return true;
                }
                KEY_RETURN | KEY_ENTER => {
                    let cur = self.hex_pad_cursor;
                    self.as_mut().hex_pad_press(cur);
                    return true;
                }
                KEY_LEFT | KEY_RIGHT | KEY_UP | KEY_DOWN => {
                    let col = self.hex_pad_cursor % 4;
                    let row = self.hex_pad_cursor / 4;
                    let (nc, nr) = match key {
                        KEY_LEFT => ((col + 3) % 4, row),
                        KEY_RIGHT => ((col + 1) % 4, row),
                        KEY_UP => (col, (row + 4) % 5),
                        _ => (col, (row + 1) % 5),
                    };
                    let next = nr * 4 + nc;
                    self.as_mut().rust_mut().hex_pad_cursor = next;
                    self.as_mut().hex_pad_cursor_changed();
                    return true;
                }
                0x30..=0x39 => {
                    self.as_mut().hex_pad_press(key - 0x30);
                    return true;
                }
                0x41..=0x46 => {
                    self.as_mut().hex_pad_press(10 + (key - 0x41));
                    return true;
                }
                _ => return true,
            }
        }

        // Global execution shortcuts
        match key {
            KEY_F5 => {
                self.as_mut().toggle_pause_resume();
                return true;
            }
            KEY_F10 => {
                let op = if modifiers & MOD_SHIFT != 0 { "stepOver" } else { "step" };
                self.as_mut().run_control(&QString::from(op));
                return true;
            }
            KEY_F9 => {
                if let Some(probe) = self.state.probe.clone() {
                    self.as_mut().toggle_breakpoint(&QString::from(format!("{:X}", probe.addr).as_str()));
                    return true;
                }
            }
            KEY_BRACKET_LEFT => {
                self.as_mut().step_sub_tab(-1);
                return true;
            }
            KEY_BRACKET_RIGHT => {
                self.as_mut().step_sub_tab(1);
                return true;
            }
            KEY_PAGE_UP => {
                if modifiers & MOD_CTRL != 0 && self.state.active_tab == "memory" {
                    self.as_mut().step_memory_page(-1);
                } else if modifiers & MOD_CTRL != 0 && self.state.active_tab == "cpu" {
                    self.as_mut().step_disasm(-1);
                } else {
                    self.as_mut().handle_action(&QString::from("previous"));
                }
                return true;
            }
            KEY_PAGE_DOWN => {
                if modifiers & MOD_CTRL != 0 && self.state.active_tab == "memory" {
                    self.as_mut().step_memory_page(1);
                } else if modifiers & MOD_CTRL != 0 && self.state.active_tab == "cpu" {
                    self.as_mut().step_disasm(1);
                } else {
                    self.as_mut().handle_action(&QString::from("next"));
                }
                return true;
            }
            KEY_ESCAPE | KEY_BACKSPACE => {
                match self.focus_zone {
                    2 => self.as_mut().set_focus_zone(1),
                    1 => self.as_mut().set_focus_zone(0),
                    _ => self.as_mut().back_requested(),
                }
                return true;
            }
            _ => {}
        }

        // Zone 0: Left Tool Rail
        if self.focus_zone == 0 {
            match key {
                KEY_UP => {
                    self.as_mut().step_tab(-1);
                    return true;
                }
                KEY_DOWN => {
                    self.as_mut().step_tab(1);
                    return true;
                }
                KEY_RIGHT => {
                    self.as_mut().set_focus_zone(1);
                    return true;
                }
                KEY_RETURN | KEY_ENTER => {
                    if self.state.active_tab == "cli" && !self.cli_typing {
                        self.as_mut().set_cli_typing(true);
                    } else {
                        self.as_mut().set_focus_zone(1);
                    }
                    return true;
                }
                _ => return false,
            }
        }

        // Zone 2: Right Context Inspector
        if self.focus_zone == 2 {
            match key {
                KEY_LEFT => {
                    self.as_mut().set_focus_zone(1);
                    return true;
                }
                KEY_UP => {
                    let next = (self.inspector_cursor - 1).max(0);
                    if self.inspector_cursor != next {
                        self.as_mut().rust_mut().inspector_cursor = next;
                        self.as_mut().inspector_cursor_changed();
                    }
                    return true;
                }
                KEY_DOWN => {
                    let next = (self.inspector_cursor + 1).min(4);
                    if self.inspector_cursor != next {
                        self.as_mut().rust_mut().inspector_cursor = next;
                        self.as_mut().inspector_cursor_changed();
                    }
                    return true;
                }
                KEY_RETURN | KEY_ENTER => {
                    let idx = self.inspector_cursor;
                    self.as_mut().trigger_inspector_action(idx);
                    return true;
                }
                _ => return false,
            }
        }

        // Zone 1: Center Interactive Stage
        match key {
            KEY_LEFT | KEY_RIGHT | KEY_UP | KEY_DOWN => {
                let (dx, dy) = match key {
                    KEY_LEFT => (-1i32, 0i32),
                    KEY_RIGHT => (1, 0),
                    KEY_UP => (0, -1),
                    _ => (0, 1),
                };
                match self.state.active_tab.as_str() {
                    "telemetry" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                        } else if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                        } else if dy != 0 {
                            self.as_mut().telemetry_scroll_requested(dy * 96);
                        }
                        true
                    }
                    "stack" => {
                        if dx < 0 {
                            if self.state.stack_pane == 1 {
                                let idx = self.state.stack_thread_cursor as i32;
                                self.as_mut().select_stack_thread(idx);
                            } else {
                                self.as_mut().set_focus_zone(0);
                            }
                            return true;
                        }
                        if dx > 0 {
                            if self.state.stack_pane == 0 {
                                let idx = self.state.stack_event_cursor as i32;
                                self.as_mut().select_stack_event(idx);
                            } else {
                                self.as_mut().set_focus_zone(2);
                            }
                            return true;
                        }
                        if self.state.stack_pane == 0 {
                            let len = self.last_doc["stackThreads"].as_array().map_or(0, Vec::len);
                            if len > 0 {
                                let next = (self.state.stack_thread_cursor as i32 + dy).clamp(0, len as i32 - 1);
                                self.as_mut().select_stack_thread(next);
                            }
                        } else {
                            let len = self.last_doc["stackEvents"].as_array().map_or(0, Vec::len);
                            if len > 0 {
                                let next = (self.state.stack_event_cursor as i32 + dy).clamp(0, len as i32 - 1);
                                self.as_mut().select_stack_event(next);
                            }
                        }
                        true
                    }
                    "tiles" => {
                        let (cx, cy) = self.state.tile_cursor;
                        let cols = self.state.tile_cols.max(1);
                        if dx < 0 && cx == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && cx + 1 >= cols {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let nc = (cx as i32 + dx).clamp(0, cols as i32 - 1);
                        let nr = (cy as i32 + dy).max(0);
                        self.as_mut().probe_tile(nc, nr);
                        true
                    }
                    "tilemaps" => {
                        let (cx, cy) = self.state.tilemap_cursor;
                        if dx < 0 && cx == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && cx + 1 >= self.state.tilemap_cols {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let nc = (cx as i32 + dx).clamp(0, self.state.tilemap_cols as i32 - 1);
                        let nr = (cy as i32 + dy).clamp(0, self.state.tilemap_rows as i32 - 1);
                        self.as_mut().probe_tilemap(nc, nr);
                        true
                    }
                    "sprites" => {
                        if dx < 0 && self.state.sprite_cursor % 4 == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && self.state.sprite_cursor % 4 == 3 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["sprites"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.sprite_cursor as i32 + dy * 4 + dx).clamp(0, len as i32 - 1);
                            self.as_mut().select_sprite(next);
                        }
                        true
                    }
                    "palettes" => {
                        let banks = self.last_doc["palettes"].as_array().map_or(0, Vec::len);
                        if banks > 0 {
                            let cur_b = self.state.palette_cursor.min(banks - 1);
                            let sw_len = self.last_doc["palettes"][cur_b]["swatches"].as_array().map_or(1, Vec::len);
                            if dx < 0 && self.state.palette_swatch_cursor == 0 {
                                self.as_mut().set_focus_zone(0);
                                return true;
                            }
                            if dx > 0 && self.state.palette_swatch_cursor + 1 >= sw_len {
                                self.as_mut().set_focus_zone(2);
                                return true;
                            }
                            let nb = (cur_b as i32 + dy).clamp(0, banks as i32 - 1);
                            let ns = (self.state.palette_swatch_cursor as i32 + dx).clamp(0, sw_len as i32 - 1);
                            self.as_mut().select_palette_swatch(nb, ns);
                        }
                        true
                    }
                    "gfx" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["gfxView"]["entries"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.gfx_cmd_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_gfx_command(next);
                        }
                        true
                    }
                    "memory" => {
                        let col = self.state.memory_cursor % 16;
                        if dx < 0 && col == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && col == 15 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let raw_next = self.state.memory_cursor as i32 + dx + dy * 16;
                        if raw_next < 0 {
                            if self.state.memory_addr >= 16 {
                                self.as_mut().rust_mut().state.memory_addr = self.state.memory_addr.saturating_sub(16);
                                self.as_mut().rust_mut().state.memory_cursor = col;
                                self.as_mut().refresh();
                                self.as_mut().sync_memory_probe();
                            }
                        } else if raw_next >= MEMORY_PAGE_BYTES as i32 {
                            self.as_mut().rust_mut().state.memory_addr = self.state.memory_addr.saturating_add(16);
                            self.as_mut().rust_mut().state.memory_cursor = MEMORY_PAGE_BYTES - 16 + col;
                            self.as_mut().refresh();
                            self.as_mut().sync_memory_probe();
                        } else {
                            self.as_mut().select_memory_cursor(raw_next);
                        }
                        true
                    }
                    "cpu" => {
                        let regs_len = self.last_doc["registers"].as_array().map_or(0, Vec::len);
                        if self.state.cpu_sub_pane == 1 && regs_len > 0 {
                            if dx < 0 {
                                let cur = self.state.disasm_cursor as i32;
                                self.as_mut().select_disasm_row(cur);
                                return true;
                            }
                            if dx > 0 {
                                self.as_mut().set_focus_zone(2);
                                return true;
                            }
                            if dy != 0 {
                                let next = (self.state.reg_cursor as i32 + dy).clamp(0, regs_len as i32 - 1);
                                self.as_mut().select_register(next);
                            }
                            return true;
                        }
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            if regs_len > 0 {
                                let cur = self.state.reg_cursor.min(regs_len - 1) as i32;
                                self.as_mut().select_register(cur);
                            } else {
                                self.as_mut().set_focus_zone(2);
                            }
                            return true;
                        }
                        let len = self.last_doc["disasm"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let raw_next = self.state.disasm_cursor as i32 + dy;
                            if raw_next < 0 {
                                self.as_mut().step_disasm(-1);
                            } else if raw_next >= len as i32 {
                                self.as_mut().step_disasm(1);
                            } else {
                                self.as_mut().select_disasm_row(raw_next);
                            }
                        }
                        true
                    }
                    "breakpoints" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["breakpoints"]["all"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.bp_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_breakpoint(next);
                        }
                        true
                    }
                    "audio" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["audioChannels"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.audio_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_audio_channel(next);
                        }
                        true
                    }
                    "dma" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["dmaChannels"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.dma_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_dma(next);
                        } else {
                            let vlen = self.last_doc["vectors"].as_array().map_or(0, Vec::len);
                            if vlen > 0 {
                                let next = (self.state.vector_cursor as i32 + dy).clamp(0, vlen as i32 - 1);
                                self.as_mut().select_vector(next);
                            }
                        }
                        true
                    }
                    "units" => {
                        let mlen = self.last_doc["mmio"]["registers"].as_array().map_or(0, Vec::len);
                        let flen = self.last_doc["mmio"]["registers"]
                            .as_array()
                            .and_then(|a| a.get(self.state.mmio_cursor))
                            .and_then(|r| r["fields"].as_array())
                            .map_or(0, Vec::len);
                        if dx < 0 {
                            if mlen > 0 && flen > 0 && self.state.mmio_field_cursor > 0 {
                                self.as_mut().rust_mut().state.mmio_field_cursor -= 1;
                                self.as_mut().refresh();
                            } else {
                                self.as_mut().set_focus_zone(0);
                            }
                            return true;
                        }
                        if dx > 0 {
                            if mlen > 0 && flen > 0 && self.state.mmio_field_cursor + 1 < flen {
                                self.as_mut().rust_mut().state.mmio_field_cursor += 1;
                                self.as_mut().refresh();
                            } else {
                                self.as_mut().set_focus_zone(2);
                            }
                            return true;
                        }
                        if mlen > 0 {
                            let next = (self.state.mmio_cursor as i32 + dy).clamp(0, mlen as i32 - 1);
                            self.as_mut().select_mmio_reg(next);
                        } else {
                            let len = self.last_doc["hwUnits"].as_array().map_or(0, Vec::len);
                            if len > 0 {
                                let next = (self.state.unit_cursor as i32 + dy).clamp(0, len as i32 - 1);
                                self.as_mut().select_unit_reg(next);
                            }
                        }
                        true
                    }
                    "trace" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let len = self.last_doc["trace"]["rows"].as_array().map_or(0, Vec::len);
                        if len > 0 {
                            let next = (self.state.trace_cursor as i32 + dy).clamp(0, len as i32 - 1);
                            self.as_mut().select_trace_row(next);
                        }
                        true
                    }
                    "events" => {
                        let (cx, cy) = self.state.hw_events_cursor;
                        let dots = self.last_doc["hwEvents"]["dotsPerScanline"].as_i64().unwrap_or(341).max(1) as i32;
                        let lines = self.last_doc["hwEvents"]["totalScanlines"].as_i64().unwrap_or(262).max(1) as i32;
                        if dx < 0 && cx == 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 && cx + 8 >= dots {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        let nd = (cx + dx * 8).clamp(0, dots - 1);
                        let ns = (cy + dy * 4).clamp(0, lines - 1);
                        let events = self.last_doc["hwEvents"]["events"].as_array().cloned().unwrap_or_default();
                        let mut st = self.state.clone();
                        probe_hw_event_near(&mut st, &events, nd, ns);
                        self.as_mut().rust_mut().state = st;
                        self.as_mut().refresh();
                        true
                    }
                    "cli" => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                        } else if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                        } else if dy != 0 {
                            self.as_mut().recall_cli_history(dy);
                        }
                        true
                    }
                    _ => {
                        if dx < 0 {
                            self.as_mut().set_focus_zone(0);
                            return true;
                        }
                        if dx > 0 {
                            self.as_mut().set_focus_zone(2);
                            return true;
                        }
                        false
                    }
                }
            }
            KEY_RETURN | KEY_ENTER => match self.state.active_tab.as_str() {
                "stack" => {
                    if self.state.stack_pane == 0 {
                        let idx = self.state.stack_thread_cursor as i32;
                        self.as_mut().select_stack_thread(idx);
                    } else {
                        let idx = self.state.stack_event_cursor as i32;
                        self.as_mut().select_stack_event(idx);
                    }
                    true
                }
                "tiles" => {
                    let (cx, cy) = self.state.tile_cursor;
                    self.as_mut().probe_tile(cx as i32, cy as i32);
                    true
                }
                "tilemaps" => {
                    let (cx, cy) = self.state.tilemap_cursor;
                    self.as_mut().probe_tilemap(cx as i32, cy as i32);
                    true
                }
                "memory" => {
                    self.as_mut().open_hex_pad(&QString::from("memPoke"), &QString::from(""));
                    true
                }
                "cpu" => {
                    if self.state.cpu_sub_pane == 1 || self.state.probe.as_ref().is_some_and(|p| p.kind == "register") {
                        if self.last_doc["writableRegisters"].as_bool().unwrap_or(false) {
                            self.as_mut().open_register_write(-1);
                        } else {
                            let cur = self.state.reg_cursor as i32;
                            self.as_mut().select_register(cur);
                        }
                    } else if let Some(addr) = self.last_doc["disasm"].as_array().and_then(|a| a.get(self.state.disasm_cursor)).and_then(|r| r["address"].as_u64()) {
                        self.as_mut().toggle_breakpoint(&QString::from(format!("{addr:X}").as_str()));
                    }
                    true
                }
                "units" => {
                    let cur = self.state.mmio_cursor as i32;
                    let f_cur = self.state.mmio_field_cursor as i32;
                    let has_mmio = self.last_doc["mmio"]["registers"].as_array().is_some_and(|a| !a.is_empty());
                    if has_mmio {
                        self.as_mut().toggle_mmio_field(cur, f_cur);
                    }
                    true
                }
                "trace" => {
                    self.as_mut().trace_toggle_arm();
                    true
                }
                "events" => {
                    self.as_mut().hw_events_toggle_arm();
                    true
                }
                "audio" => {
                    let ch = self.last_doc["audioChannels"]
                        .as_array()
                        .and_then(|a| a.get(self.state.audio_cursor))
                        .and_then(|c| c["index"].as_i64())
                        .unwrap_or(self.state.audio_cursor as i64) as i32;
                    self.as_mut().toggle_channel_mute(ch);
                    true
                }
                "cli" if !self.cli_typing => {
                    self.as_mut().set_cli_typing(true);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::build_footer_help;

    #[test]
    fn footer_help_reflects_cpu_sub_pane_and_units_bit_toggle() {
        assert!(build_footer_help(1, "cpu", false, false, 0, true).contains("Toggle BP"));
        assert!(build_footer_help(1, "cpu", false, false, 1, true).contains("Edit Reg"));
        assert!(build_footer_help(1, "cpu", false, false, 1, false).contains("Inspect Reg"));
        assert!(build_footer_help(1, "units", false, false, 0, false).contains("Toggle Bit"));
    }
}
