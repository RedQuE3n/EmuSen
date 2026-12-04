//! §5.2's check, at compile time: a generated export whose signature differs from the header's function type, a
//! struct field at another offset or of another type, or a constant of another value, fails this crate's build.
//! The lists below are compared with the header's own at run time, so that nothing is left out.

use std::mem::{align_of, offset_of, size_of};

use emusen_native::core::sys::{self, caps, event, flags, kind, pixel, status};
use emusen_native::core::{Axis, Control};
use emusen_native::debug;

use crate::{c, sig, test_core};

macro_rules! signatures {
    ($($f:ident : $t:ident),* $(,)?) => {
        $( const _: sig::$t = Some(test_core::$f); )*
        /// The exports assigned to the header's function types.
        pub const ASSIGNED: &[&str] = &[$(stringify!($f)),*];
    };
}

signatures! {
    emusen_core_abi_version: emusen_core_abi_version_fn,
    emusen_core_capabilities: emusen_core_capabilities_fn,
    emusen_core_info: emusen_core_info_fn,
    emusen_core_settings_schema: emusen_core_settings_schema_fn,
    emusen_core_firmware_for: emusen_core_firmware_for_fn,
    emusen_core_status_text: emusen_core_status_text_fn,
    emusen_core_set_crash_log: emusen_core_set_crash_log_fn,
    emusen_core_log_drain: emusen_core_log_drain_fn,
    emusen_core_create: emusen_core_create_fn,
    emusen_core_free: emusen_core_free_fn,
    emusen_core_reset: emusen_core_reset_fn,
    emusen_core_machine_info: emusen_core_machine_info_fn,
    emusen_core_last_error: emusen_core_last_error_fn,
    emusen_core_advance: emusen_core_advance_fn,
    emusen_core_present: emusen_core_present_fn,
    emusen_core_set_options: emusen_core_set_options_fn,
    emusen_core_frame_count: emusen_core_frame_count_fn,
    emusen_core_phases: emusen_core_phases_fn,
    emusen_core_events: emusen_core_events_fn,
    emusen_core_frame_info: emusen_core_frame_info_fn,
    emusen_core_frame_copy: emusen_core_frame_copy_fn,
    emusen_core_audio_rate: emusen_core_audio_rate_fn,
    emusen_core_audio_buffered: emusen_core_audio_buffered_fn,
    emusen_core_audio_drain: emusen_core_audio_drain_fn,
    emusen_core_set_audio_limit: emusen_core_set_audio_limit_fn,
    emusen_core_audio_peek: emusen_core_audio_peek_fn,
    emusen_core_set_mutes: emusen_core_set_mutes_fn,
    emusen_core_set_buttons: emusen_core_set_buttons_fn,
    emusen_core_set_axis: emusen_core_set_axis_fn,
    emusen_core_state_size: emusen_core_state_size_fn,
    emusen_core_state_save: emusen_core_state_save_fn,
    emusen_core_state_load: emusen_core_state_load_fn,
    emusen_core_state_layout: emusen_core_state_layout_fn,
    emusen_core_space_size: emusen_core_space_size_fn,
    emusen_core_space_read: emusen_core_space_read_fn,
    emusen_core_space_write: emusen_core_space_write_fn,
    emusen_core_battery: emusen_core_battery_fn,
    emusen_core_battery_saved: emusen_core_battery_saved_fn,
    emusen_core_set_rom_patches: emusen_core_set_rom_patches_fn,
    emusen_core_set_cheat_pokes: emusen_core_set_cheat_pokes_fn,
    emusen_core_set_settings: emusen_core_set_settings_fn,
    emusen_core_setting_notes: emusen_core_setting_notes_fn,
    emusen_core_debug_set: emusen_core_debug_set_fn,
    emusen_core_debug_set_stack: emusen_core_debug_set_stack_fn,
    emusen_core_debug_set_breakpoints: emusen_core_debug_set_breakpoints_fn,
    emusen_core_debug_set_ranges: emusen_core_debug_set_ranges_fn,
    emusen_core_debug_run_frame: emusen_core_debug_run_frame_fn,
    emusen_core_debug_writes: emusen_core_debug_writes_fn,
    emusen_core_debug_calls: emusen_core_debug_calls_fn,
    emusen_core_debug_profile: emusen_core_debug_profile_fn,
    emusen_core_debug_coverage: emusen_core_debug_coverage_fn,
    emusen_core_debug_counters: emusen_core_debug_counters_fn,
    emusen_core_debug_pc: emusen_core_debug_pc_fn,
    emusen_core_debug_registers: emusen_core_debug_registers_fn,
    emusen_core_debug_disassemble: emusen_core_debug_disassemble_fn,
    emusen_core_media_lid: emusen_core_media_lid_fn,
    emusen_core_media_insert: emusen_core_media_insert_fn,
    emusen_core_debug_reads: emusen_core_debug_reads_fn,
    emusen_core_frame_device: emusen_core_frame_device_fn,
    emusen_core_raw_select: emusen_core_raw_select_fn,
    emusen_core_raw_info: emusen_core_raw_info_fn,
    emusen_core_raw_copy: emusen_core_raw_copy_fn,
    emusen_core_telemetry: emusen_core_telemetry_fn,
    emusen_core_set_present: emusen_core_set_present_fn,
    emusen_core_debug_translate: emusen_core_debug_translate_fn,
    emusen_core_ring_lend: emusen_core_ring_lend_fn,
    emusen_core_frame_ring: emusen_core_frame_ring_fn,
    emusen_core_debug_set_register: emusen_core_debug_set_register_fn,
    emusen_core_debug_disassemble_ex: emusen_core_debug_disassemble_ex_fn,
    emusen_core_debug_set_trace: emusen_core_debug_set_trace_fn,
    emusen_core_debug_trace: emusen_core_debug_trace_fn,
    emusen_core_debug_set_events: emusen_core_debug_set_events_fn,
    emusen_core_debug_events: emusen_core_debug_events_fn,
    emusen_core_debug_raster: emusen_core_debug_raster_fn,
    emusen_core_debug_set_cdl: emusen_core_debug_set_cdl_fn,
    emusen_core_debug_cdl_read: emusen_core_debug_cdl_read_fn,
    emusen_core_debug_cdl_write: emusen_core_debug_cdl_write_fn,
}

// A proxy's export, never a core's: its signature is emusen-native's `sys::ExpectFn`, which the broker's export is held to.
const _: fn(Option<sys::ExpectFn>) -> sig::emusen_core_expect_fn = |f| f;
/// The exports whose signatures are checked through a type rather than the test core.
pub const ASSIGNED_BY_TYPE: &[&str] = &["emusen_core_expect"];

macro_rules! layouts {
    ($($ours:ty = $theirs:ident { $($f:ident),* } [$($p:ident),*]);* $(;)?) => {
        $(
            const _: () = {
                assert!(size_of::<$ours>() == size_of::<c::$theirs>(), stringify!($theirs));
                assert!(align_of::<$ours>() == align_of::<c::$theirs>(), stringify!($theirs));
                $( assert!(offset_of!($ours, $f) == offset_of!(c::$theirs, $f), concat!(stringify!($theirs), ".", stringify!($f))); )*
                $( assert!(offset_of!($ours, $p) == offset_of!(c::$theirs, $p), concat!(stringify!($theirs), ".", stringify!($p))); )*
            };
            // The same type field by field: an array holds one type only. Pointers to the header's own structs
            // are compared as pointers of the same mutability.
            const _: fn(&$ours, &c::$theirs) = |a, b| {
                $( let _ = [a.$f, b.$f]; )*
                $( let _ = [a.$p.cast::<u8>(), b.$p.cast::<u8>()]; )*
            };
        )*
        /// Every field checked, as `struct.field`.
        pub const FIELDS: &[&str] = &[$($(concat!(stringify!($theirs), ".", stringify!($f)),)* $(concat!(stringify!($theirs), ".", stringify!($p)),)*)*];
    };
}

layouts! {
    sys::FileEntry = emusen_file { size, which, data, len } [name];
    sys::CreateParams = emusen_create_params { size, host_abi_version, image, image_len, settings, settings_len, file_count, file_size, pixel_formats, error, error_len, flags } [files, device, system, image_path];
    sys::FrameInfo = emusen_frame_info { size, format, width, height, stride, row_repeat, flags, aspect_num, aspect_den, reserved, serial, bytes, lines, reserved2 } [];
    sys::Event = emusen_event { size, kind, a, b } [];
    sys::Media = emusen_media { size, flags, image, image_len, file_count, file_size } [files, image_path];
    sys::DeviceLend = emusen_device_lend { size, api_version, get_instance_proc_addr, instance, physical_device, device, queue_family, queue_index, host_queue_family, reserved, done } [];
    sys::DeviceFrame = emusen_device_frame { size, format, buffer, offset, width, height, stride, reserved, ready, value } [];
    sys::RawFrame = emusen_raw_frame { size, element, width, height, stride, reserved, bytes } [];
    sys::RingImage = emusen_ring_image { size, memory_type, handle, allocation_size, width, height, format, usage } [];
    sys::RingLend = emusen_ring_lend { size, count, image_size, ready, done, device_uuid, driver_uuid } [images];
    sys::RingFrame = emusen_ring_frame { size, slot, width, height, value, fields, field, aspect_num, aspect_den } [];
    sys::TraceRecord = emusen_trace_record { size, flags, cycle, pc, mem_addr, mem_value, scanline, dot, disasm_flags, processor, insn_len, reg_count, mem_space, insn_bytes, reg_indices, regs } [];
    sys::HwEvent = emusen_hw_event { size, category, scanline, dot, address, value, pc, processor, channel, width, flags } [];
    sys::RasterPos = emusen_raster_pos { size, flags, frame, scanline, dot, total_scanlines, dots_per_scanline } [];
}

macro_rules! constants {
    ($($name:ident = $ours:expr),* $(,)?) => {
        $( const _: () = assert!(c::$name as i128 == ($ours) as i128, stringify!($name)); )*
        /// Every macro and enumeration constant checked, under bindgen's name.
        pub const CONSTANTS: &[&str] = &[$(stringify!($name)),*];
    };
}

constants! {
    EMUSEN_CORE_ABI_MAJOR = sys::ABI_MAJOR,
    EMUSEN_CORE_ABI_MINOR = sys::ABI_MINOR,
    EMUSEN_CORE_ABI_VERSION = sys::ABI_VERSION,
    EMUSEN_NULL = status::NULL,
    EMUSEN_TRUNCATED = status::TRUNCATED,
    EMUSEN_FOREIGN = status::FOREIGN,
    EMUSEN_STATE_VERSION = status::STATE_VERSION,
    EMUSEN_BAD_STRING = status::BAD_STRING,
    EMUSEN_BUFFER_TOO_SMALL = status::BUFFER_TOO_SMALL,
    EMUSEN_CORE_BAND_FIRST = status::CORE_BAND_FIRST,
    EMUSEN_CORE_BAND_LAST = status::CORE_BAND_LAST,
    EMUSEN_NOT_SUPPORTED = status::NOT_SUPPORTED,
    EMUSEN_NO_SUCH_SPACE = status::NO_SUCH_SPACE,
    EMUSEN_READ_ONLY = status::READ_ONLY,
    EMUSEN_UNKNOWN_SETTING = status::UNKNOWN_SETTING,
    EMUSEN_BAD_SETTING = status::BAD_SETTING,
    EMUSEN_NO_SUCH_PORT = status::NO_SUCH_PORT,
    EMUSEN_BAD_FILE = status::BAD_FILE,
    EMUSEN_BAD_STRUCT = status::BAD_STRUCT,
    EMUSEN_BAD_IMAGE = status::BAD_IMAGE,
    EMUSEN_LID_CLOSED = status::LID_CLOSED,
    EMUSEN_WRONG_MEDIA = status::WRONG_MEDIA,
    EMUSEN_NO_SUCH_DRIVE = status::NO_SUCH_DRIVE,
    EMUSEN_NOT_EXPECTED = status::NOT_EXPECTED,
    EMUSEN_FAULT_BASE = status::FAULT_BASE,
    EMUSEN_CAP_RESET = caps::RESET,
    EMUSEN_CAP_PRESENT = caps::PRESENT,
    EMUSEN_CAP_SNAPSHOT = caps::SNAPSHOT,
    EMUSEN_CAP_AXES = caps::AXES,
    EMUSEN_CAP_AUDIO_PEEK = caps::AUDIO_PEEK,
    EMUSEN_CAP_MUTES = caps::MUTES,
    EMUSEN_CAP_SETTINGS = caps::SETTINGS,
    EMUSEN_CAP_PHASES = caps::PHASES,
    EMUSEN_CAP_FRAME_SERIAL = caps::FRAME_SERIAL,
    EMUSEN_CAP_ROW_REPEAT = caps::ROW_REPEAT,
    EMUSEN_CAP_BATTERY_DIRTY = caps::BATTERY_DIRTY,
    EMUSEN_CAP_ROM_PATCHES = caps::ROM_PATCHES,
    EMUSEN_CAP_DEBUG = caps::DEBUG,
    EMUSEN_CAP_DEBUG_STACK = caps::DEBUG_STACK,
    EMUSEN_CAP_CHEAT_POKES = caps::CHEAT_POKES,
    EMUSEN_CAP_SETTING_NOTES = caps::SETTING_NOTES,
    EMUSEN_CAP_DEBUG_REGISTERS = caps::DEBUG_REGISTERS,
    EMUSEN_CAP_DEBUG_DISASSEMBLE = caps::DEBUG_DISASSEMBLE,
    EMUSEN_CAP_MEDIA = caps::MEDIA,
    EMUSEN_CAP_DEBUG_READS = caps::DEBUG_READS,
    EMUSEN_CAP_BORROW = caps::BORROW,
    EMUSEN_CAP_DEVICE_PICTURE = caps::DEVICE_PICTURE,
    EMUSEN_CAP_RAW_PICTURE = caps::RAW_PICTURE,
    EMUSEN_CAP_TELEMETRY = caps::TELEMETRY,
    EMUSEN_CAP_PRESENCE = caps::PRESENCE,
    EMUSEN_CAP_DEBUG_TRANSLATE = caps::DEBUG_TRANSLATE,
    EMUSEN_CAP_IMAGE_PATH = caps::IMAGE_PATH,
    EMUSEN_CAP_EXPECT = caps::EXPECT,
    EMUSEN_CAP_DEVICE_RING = caps::DEVICE_RING,
    EMUSEN_CAP_DEBUG_SET_REGISTER = caps::DEBUG_SET_REGISTER,
    EMUSEN_CAP_DEBUG_DISASSEMBLE_EX = caps::DEBUG_DISASSEMBLE_EX,
    EMUSEN_CAP_DEBUG_TRACE = caps::DEBUG_TRACE,
    EMUSEN_CAP_DEBUG_EVENTS = caps::DEBUG_EVENTS,
    EMUSEN_CAP_DEBUG_CDL = caps::DEBUG_CDL,
    EMUSEN_OPTION_SKIP_RENDERING = flags::OPTION_SKIP_RENDERING,
    EMUSEN_FRAME_WALKED = flags::FRAME_WALKED,
    EMUSEN_FRAME_CHEATS_HELD = flags::FRAME_CHEATS_HELD,
    EMUSEN_BATTERY_CHANGED = flags::BATTERY_CHANGED,
    EMUSEN_BATTERY_TRACKED = flags::BATTERY_TRACKED,
    EMUSEN_FILE_BATTERY = flags::FILE_BATTERY,
    EMUSEN_NO_COMPARE = flags::NO_COMPARE,
    EMUSEN_FILE_MEDIA = flags::FILE_MEDIA,
    EMUSEN_FILE_NAMED = flags::FILE_NAMED,
    EMUSEN_MEDIA_RESTORE = flags::MEDIA_RESTORE,
    EMUSEN_CREATE_LENT = flags::CREATE_LENT,
    EMUSEN_MEDIA_LENT = flags::MEDIA_LENT,
    EMUSEN_CREATE_SHARED_REMOVABLE = flags::CREATE_SHARED_REMOVABLE,
    EMUSEN_CREATE_SHARED_CONSOLE = flags::CREATE_SHARED_CONSOLE,
    EMUSEN_FILE_IMAGE = flags::FILE_IMAGE,
    EMUSEN_DEBUG_CALLS = debug::flag::CALLS,
    EMUSEN_DEBUG_WRITES = debug::flag::WRITES,
    EMUSEN_DEBUG_INTERRUPTS = debug::flag::INTERRUPTS,
    EMUSEN_DEBUG_EACH = debug::flag::EACH,
    EMUSEN_DEBUG_PROFILING = debug::flag::PROFILING,
    EMUSEN_DEBUG_COVERAGE = debug::flag::COVERAGE,
    EMUSEN_DEBUG_READS = debug::flag::READS,
    EMUSEN_RANGE_WATCH = debug::range::WATCH,
    EMUSEN_RANGE_BREAK = debug::range::BREAK,
    EMUSEN_RANGE_READ_WATCH = debug::range::READ_WATCH,
    EMUSEN_RANGE_READ_BREAK = debug::range::READ_BREAK,
    EMUSEN_STOP_BREAKPOINT = debug::stop::BREAKPOINT,
    EMUSEN_STOP_EACH = debug::stop::EACH,
    EMUSEN_STOP_DEPTH = debug::stop::DEPTH,
    EMUSEN_STOP_DATA = debug::stop::DATA,
    EMUSEN_STOP_INTERRUPT = debug::stop::INTERRUPT,
    EMUSEN_STOP_RING = debug::stop::RING,
    EMUSEN_STOP_READ = debug::stop::READ,
    EMUSEN_STOP_SCANLINE = debug::stop::SCANLINE,
    EMUSEN_STOP_DOT = debug::stop::DOT,
    EMUSEN_RUN_UNCHECKED = debug::run::UNCHECKED,
    EMUSEN_RUN_CONTINUE = debug::run::CONTINUE,
    EMUSEN_CALL_RETURN = debug::kind::RETURN,
    EMUSEN_CALL_CALL = debug::kind::CALL,
    EMUSEN_CALL_IRQ = debug::kind::IRQ,
    EMUSEN_CALL_NMI = debug::kind::NMI,
    EMUSEN_CALL_BRK = debug::kind::BRK,
    EMUSEN_CALL_COP = debug::kind::COP,
    EMUSEN_DISASM_AUTO = debug::disasm::AUTO,
    EMUSEN_DISASM_M8 = debug::disasm::M8,
    EMUSEN_DISASM_M16 = debug::disasm::M16,
    EMUSEN_DISASM_X8 = debug::disasm::X8,
    EMUSEN_DISASM_X16 = debug::disasm::X16,
    EMUSEN_DISASM_EMU = debug::disasm::EMU,
    EMUSEN_DISASM_ARM = debug::disasm::ARM,
    EMUSEN_DISASM_THUMB = debug::disasm::THUMB,
    EMUSEN_DISASM_MIPS64 = debug::disasm::MIPS64,
    EMUSEN_TRACE_CFG_CLEAR = debug::trace_cfg::CLEAR,
    EMUSEN_TRACE_CFG_MEMORY = debug::trace_cfg::MEMORY,
    EMUSEN_TRACE_CFG_REGISTERS = debug::trace_cfg::REGISTERS,
    EMUSEN_TRACE_REC_MEM_READ = debug::trace_rec::MEM_READ,
    EMUSEN_TRACE_REC_MEM_WRITE = debug::trace_rec::MEM_WRITE,
    EMUSEN_TRACE_REC_MEM_16 = debug::trace_rec::MEM_16,
    EMUSEN_TRACE_REC_MEM_32 = debug::trace_rec::MEM_32,
    EMUSEN_TRACE_REC_MEM_64 = debug::trace_rec::MEM_64,
    EMUSEN_TRACE_REC_BRANCH_TAKEN = debug::trace_rec::BRANCH_TAKEN,
    EMUSEN_TRACE_REC_CALL = debug::trace_rec::CALL,
    EMUSEN_TRACE_REC_RETURN = debug::trace_rec::RETURN,
    EMUSEN_TRACE_REC_INTERRUPT = debug::trace_rec::INTERRUPT,
    EMUSEN_HW_EVENT_PPU_WRITE = debug::hw_event::PPU_WRITE,
    EMUSEN_HW_EVENT_PPU_READ = debug::hw_event::PPU_READ,
    EMUSEN_HW_EVENT_VRAM_WRITE = debug::hw_event::VRAM_WRITE,
    EMUSEN_HW_EVENT_PALETTE_WRITE = debug::hw_event::PALETTE_WRITE,
    EMUSEN_HW_EVENT_OAM_WRITE = debug::hw_event::OAM_WRITE,
    EMUSEN_HW_EVENT_DMA = debug::hw_event::DMA,
    EMUSEN_HW_EVENT_IRQ = debug::hw_event::IRQ,
    EMUSEN_HW_EVENT_NMI = debug::hw_event::NMI,
    EMUSEN_HW_EVENT_APU = debug::hw_event::APU,
    EMUSEN_HW_EVENT_MAPPER = debug::hw_event::MAPPER,
    EMUSEN_HW_EVENT_GPU_CMD = debug::hw_event::GPU_CMD,
    EMUSEN_HW_EVENT_COPROCESSOR = debug::hw_event::COPROCESSOR,
    EMUSEN_HW_EVENTS_LAST_FRAME = debug::hw_events::LAST_FRAME,
    EMUSEN_HW_EVENTS_CURRENT_FRAME = debug::hw_events::CURRENT_FRAME,
    EMUSEN_HW_EVENT_FLAG_LATCH_SECOND = debug::hw_event_flag::LATCH_SECOND,
    EMUSEN_HW_EVENT_FLAG_HDMA = debug::hw_event_flag::HDMA,
    EMUSEN_HW_EVENT_FLAG_IGNORED = debug::hw_event_flag::IGNORED,
    EMUSEN_RASTER_NONE = debug::raster::NONE,
    EMUSEN_RASTER_ANY = debug::raster::ANY,
    EMUSEN_RASTER_VBLANK = debug::raster::VBLANK,
    EMUSEN_RASTER_HBLANK = debug::raster::HBLANK,
    EMUSEN_RASTER_ODD_FIELD = debug::raster::ODD_FIELD,
    EMUSEN_RASTER_DISPLAY_ENABLED = debug::raster::DISPLAY_ENABLED,
    EMUSEN_CDL_CFG_ARM = debug::cdl_cfg::ARM,
    EMUSEN_CDL_CFG_CLEAR = debug::cdl_cfg::CLEAR,
    EMUSEN_CDL_WRITE_SET = debug::cdl_write::SET,
    EMUSEN_CDL_WRITE_OR = debug::cdl_write::OR,
    EMUSEN_CDL_EXEC_OPCODE = debug::cdl::EXEC_OPCODE,
    EMUSEN_CDL_EXEC_OPERAND = debug::cdl::EXEC_OPERAND,
    EMUSEN_CDL_DATA_READ = debug::cdl::DATA_READ,
    EMUSEN_CDL_DATA_WRITE = debug::cdl::DATA_WRITE,
    EMUSEN_CDL_JUMP_TARGET = debug::cdl::JUMP_TARGET,
    EMUSEN_CDL_SUB_ENTRY = debug::cdl::SUB_ENTRY,
    EMUSEN_CDL_DRAWN_PPU = debug::cdl::DRAWN_PPU,
    EMUSEN_CDL_PCM_AUDIO = debug::cdl::PCM_AUDIO,
    emusen_pixel_format_EMUSEN_PIXEL_RGBA8888 = pixel::RGBA8888,
    emusen_pixel_format_EMUSEN_PIXEL_BGRA8888 = pixel::BGRA8888,
    emusen_pixel_format_EMUSEN_PIXEL_RGB565 = pixel::RGB565,
    emusen_state_kind_EMUSEN_STATE_FULL = kind::FULL,
    emusen_state_kind_EMUSEN_STATE_SNAPSHOT = kind::SNAPSHOT,
    emusen_event_kind_EMUSEN_EVENT_AUDIO_RATE = event::AUDIO_RATE,
    emusen_event_kind_EMUSEN_EVENT_GEOMETRY = event::GEOMETRY,
    emusen_event_kind_EMUSEN_EVENT_STATE_SIZE = event::STATE_SIZE,
    emusen_event_kind_EMUSEN_EVENT_BATTERY = event::BATTERY,
    emusen_event_kind_EMUSEN_EVENT_LOG = event::LOG,
    emusen_event_kind_EMUSEN_EVENT_MACHINE_INFO = event::MACHINE_INFO,
    emusen_event_kind_EMUSEN_EVENT_MEDIA_SEEK = event::MEDIA_SEEK,
    emusen_event_kind_EMUSEN_EVENT_OUTPUT = event::OUTPUT,
    emusen_control_EMUSEN_CONTROL_B = Control::B,
    emusen_control_EMUSEN_CONTROL_Y = Control::Y,
    emusen_control_EMUSEN_CONTROL_SELECT = Control::Select,
    emusen_control_EMUSEN_CONTROL_START = Control::Start,
    emusen_control_EMUSEN_CONTROL_UP = Control::Up,
    emusen_control_EMUSEN_CONTROL_DOWN = Control::Down,
    emusen_control_EMUSEN_CONTROL_LEFT = Control::Left,
    emusen_control_EMUSEN_CONTROL_RIGHT = Control::Right,
    emusen_control_EMUSEN_CONTROL_A = Control::A,
    emusen_control_EMUSEN_CONTROL_X = Control::X,
    emusen_control_EMUSEN_CONTROL_L = Control::L,
    emusen_control_EMUSEN_CONTROL_R = Control::R,
    emusen_control_EMUSEN_CONTROL_L2 = Control::L2,
    emusen_control_EMUSEN_CONTROL_R2 = Control::R2,
    emusen_control_EMUSEN_CONTROL_L3 = Control::L3,
    emusen_control_EMUSEN_CONTROL_R3 = Control::R3,
    emusen_axis_EMUSEN_AXIS_LEFT_X = Axis::LeftX,
    emusen_axis_EMUSEN_AXIS_LEFT_Y = Axis::LeftY,
    emusen_axis_EMUSEN_AXIS_RIGHT_X = Axis::RightX,
    emusen_axis_EMUSEN_AXIS_RIGHT_Y = Axis::RightY,
    emusen_axis_EMUSEN_AXIS_LEFT_TRIGGER = Axis::LeftTrigger,
    emusen_axis_EMUSEN_AXIS_RIGHT_TRIGGER = Axis::RightTrigger,
}
