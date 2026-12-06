//! `DebugWorkbenchModel`: Qt QObject bridging dynamic Core Debug, `image://debug/`, `DianashShell`, and Telemetry.

use crate::debug_pictures::Buffers;
use crate::debug_workbench::{collect_view, tool_for_tab, WorkbenchState};
use crate::pictures::Shown;
use core::pin::Pin;
use cxx_qt_lib::QString;
use emusen_platform_client::dianash::DianashShell;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use refresh::{build_action_lines, build_footer_help, build_hex_pad_keys_json};

#[path = "debug_workbench_model/cpu_mem_ops.rs"]
mod cpu_mem_ops;
#[path = "debug_workbench_model/input.rs"]
mod input;
#[path = "debug_workbench_model/probes_cli_hex.rs"]
mod probes_cli_hex;
#[path = "debug_workbench_model/refresh.rs"]
mod refresh;
#[path = "debug_workbench_model/trace_cdl_mmio.rs"]
mod trace_cdl_mmio;
#[cfg(test)]
#[path = "debug_workbench_model/tests.rs"]
mod tests;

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
