//! The stable core ABI, version 1: the trait a Rust core implements and `core_exports!`, which generates every
//! `emusen_core_*` export of `include/emusen_core.h` from it. See EmuSen_CoreAPI.md §4-§6.
//!
//! The pre-stable `abi` module stays beside this one until MoonRT, MercuryRT and VenusRT have moved (§13.5).

pub mod desc;
#[doc(hidden)]
pub mod exports;
pub mod jsonw;
pub mod lend;
pub mod outbox;
pub mod pads;
pub mod request;
pub mod schema;
pub mod spaces;
pub mod sys;

#[cfg(test)]
mod tests;

pub use crate::abi::{File, Region, Settings};
pub use crate::debug::Hooks;
pub use crate::ffi::StateMachine;
pub use desc::*;
pub use lend::{Kept, keep};
pub use outbox::{Level, SEEK_SPAN, detail, emit, log, seek};
pub use request::{file_name, file_names, image_path};
pub use sys::{DeviceFrame, DeviceLend, FrameInfo, HwEvent, RasterPos, RawFrame, RingFrame, RingImage, TraceRecord, caps, event, flags, kind, pixel, status};

/// Since 1.18: a ring as `ring_lend` gives it to a core, its images copied out of the host's array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ring {
    pub images: Vec<RingImage>,
    pub ready: u64,
    pub done: u64,
    pub device_uuid: [u8; 16],
    pub driver_uuid: [u8; 16],
}

/// What `create` receives: the image, the settings resolved against the schema with every key present, the files,
/// and the pixel formats the host accepts (bit 0, RGBA8888, always set). Every slice is the host's and valid for the
/// call only; what a machine needs later it takes with [`keep`], which borrows where the host lends and copies
/// where it does not (since 1.3, `BORROW`).
pub struct Create<'a> {
    pub image: &'a [u8],
    pub settings: Settings,
    pub files: Vec<File<'a>>,
    pub pixel_formats: u64,
    pub host_abi_version: u32,
    /// Since 1.7, `CREATE_SHARED_REMOVABLE`: the host keeps the removable battery files apart from the game, so a
    /// state load leaves them as they stand (EmuSen_CoreAPI.md §6.27).
    pub shared_removable: bool,
    /// Since 1.8, `CREATE_SHARED_CONSOLE`: the same for the console's own battery files (EmuSen_CoreAPI.md §6.28).
    pub shared_console: bool,
    /// Since 1.9, `DEVICE_PICTURE`: the host's device lent to the core, given only to a core that claims the bit and
    /// only when the host has one to lend (EmuSen_CoreAPI.md §6.29).
    pub device: Option<DeviceLend>,
}

impl<'a> Create<'a> {
    /// A create with the host's defaults: the settings given as pairs, no shared batteries and no device.
    pub fn plain(image: &'a [u8], settings: &[(&str, &str)], files: Vec<File<'a>>) -> Self {
        let settings = Settings::from_pairs(settings.iter().map(|&(k, v)| (k.to_owned(), v.to_owned())).collect());
        Create { image, settings, files, pixel_formats: 1, host_abi_version: sys::ABI_VERSION, shared_removable: false, shared_console: false, device: None }
    }
}

/// What `media_insert` receives (since 1.1): the disc or nothing, its companions from `flags::FILE_MEDIA`, and
/// whether the host is setting the drive for a state about to load (EmuSen_CoreAPI.md §6.23). Its slices are kept
/// with [`keep`], as create's; a core that returns `Ok` has dropped what it kept of the drive's earlier disc.
pub struct Insert<'a> {
    pub image: Option<&'a [u8]>,
    pub files: Vec<File<'a>>,
    pub restore: bool,
}

/// What a Rust core implements; `core_exports!` turns it into the C ABI. Every `Err` is a status (§6.15), and
/// [`detail`] gives it words. Defaults answer as a core without the capability must.
pub trait Core: Sized + StateMachine {
    /// The bits claimed; the optional groups named to `core_exports!` must match them.
    const CAPABILITIES: u64;

    fn info() -> Info;

    fn settings_schema() -> Vec<Setting> {
        Vec::new()
    }

    /// What `image` needs, from its bytes alone.
    fn firmware_for(_image: &[u8]) -> Vec<Firmware> {
        Vec::new()
    }

    /// Words for a code of the core's own band; the crate knows the shared ones.
    fn status_text(_status: i32) -> Option<String> {
        None
    }

    fn create(request: &Create<'_>) -> Result<Self, i32>;

    /// Since 1.11: whether a machine of `system` can be made with no image, the console with nothing in it; core info's
    /// `starts_empty` (EmuSen_CoreAPI.md §6.31).
    fn starts_empty(_system: &str) -> bool {
        false
    }

    /// Since 1.11: the console `system`, for which `starts_empty` holds, made with nothing in it; `request.image` is
    /// empty. Reached only through `create`'s export, which refuses every other system before the core sees it.
    fn create_empty(_system: &str, _request: &Create<'_>) -> Result<Self, i32> {
        Err(status::BAD_IMAGE)
    }

    /// Since 1.15: a machine for `request.image` given `system`, the system the host routed it to, which core info lists;
    /// the export refuses every other system before the core sees it. A core that cannot tell its systems apart makes a
    /// machine of that system; any core may refuse the image (EmuSen_CoreAPI.md §6.40). Defaulted to `create`: a core of
    /// one system, or one whose image and settings tell its systems apart without a guess, keeps its own rule.
    fn create_as(_system: &str, request: &Create<'_>) -> Result<Self, i32> {
        Self::create(request)
    }

    fn machine_info(&self) -> MachineInfo;

    /// `RESET`.
    fn reset(&mut self) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// The machine to the frame's end; `detail` is the core's word for a failure.
    fn advance(&mut self, detail: &mut u64) -> Result<(), i32>;

    /// `PRESENT`: called by the host after `advance` when rendering is not skipped.
    fn present(&mut self) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// Bit 0 skips rendering; the crate clears every reserved bit before the call.
    fn set_options(&mut self, flags: u32);

    fn frame_count(&self) -> i64;

    /// `PHASES`: nanoseconds per phase, in machine info's order.
    fn phases(&self) -> Vec<i64> {
        Vec::new()
    }

    /// The picture's shape; without `FRAME_SERIAL` the crate writes the frame count as the serial, without
    /// `ROW_REPEAT` a row repeat of 1.
    fn frame_info(&self) -> FrameInfo;
    /// The picture `frame_copy` hands; mutable so that a core whose frame went to a ring can read it back on demand.
    fn frame(&mut self) -> &[u8];

    /// The rate of the next sample a drain returns.
    fn audio_rate(&self) -> i32;
    fn audio_buffered(&self) -> usize;
    /// Whole stereo frames, at most `max_frames`, never across a change of `audio_rate`; the samples written.
    fn drain_audio(&mut self, out: &mut [i16], max_frames: usize) -> usize;
    fn set_audio_limit(&mut self, samples: usize);

    /// `AUDIO_PEEK`: the buffered samples copied without draining; how many are buffered.
    fn peek_audio(&self, _out: &mut [i16]) -> usize {
        0
    }

    /// `MUTES`: bit n mutes machine info's channel n.
    fn set_mutes(&mut self, _mask: u32) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    fn set_buttons(&mut self, port: u32, mask: u32, changed: u32) -> Result<(), i32>;

    /// `AXES`: sticks -1 to 1, right and down positive, triggers 0 to 1; the core scales to its console.
    fn set_axis(&mut self, _port: u32, _axis: u32, _value: f64) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// Before a state is written: the core's threads brought to rest.
    fn settle(&mut self) {}

    /// Since 1.16, with `SNAPSHOT`: whether this machine offers kind 1; a core may withdraw it for a machine, which machine
    /// info's `state.kinds` then leaves out and `state_size`/`state_save` answer `NOT_SUPPORTED` (EmuSen_LibretroHost.md §4.6).
    fn snapshot_offered(&self) -> bool {
        true
    }

    /// Since 1.16: the exact rate of the next sample a drain returns, as a ratio, where it is not a whole number of
    /// hertz or the core knows it exactly; machine info's `audio.rate_exact` (EmuSen_LibretroHost.md §2, E4).
    fn audio_rate_exact(&self) -> Option<(u64, u64)> {
        None
    }

    /// Since 1.16: the named battery files present, which `battery` reads by number (EmuSen_LibretroHost.md §2, E3).
    fn named_files(&self) -> Vec<NamedFile> {
        Vec::new()
    }

    /// Since 1.16: core info's families of named battery files for system `id`, each by its kind.
    fn battery_families(_system: &str) -> Vec<BatteryKind> {
        Vec::new()
    }

    /// `SNAPSHOT`: kind 1, which `state_load` also reads.
    fn snapshot_size(&self) -> usize {
        0
    }

    fn save_snapshot(&mut self, _out: &mut [u8]) -> Result<usize, i32> {
        Err(status::NOT_SUPPORTED)
    }

    fn snapshot_layout(&self) -> String {
        String::new()
    }

    fn space_size(&self, space: u32) -> Result<i64, i32>;
    fn space_read(&mut self, space: u32, address: u32, out: &mut [u8]) -> Result<(), i32>;
    fn space_write(&mut self, space: u32, address: u32, data: &[u8]) -> Result<(), i32>;

    /// A battery file's bytes and its `flags::BATTERY_*`; empty for a cartridge without one.
    fn battery(&self, which: u32) -> Result<(&[u8], u32), i32>;

    fn battery_saved(&mut self, _which: u32) -> Result<(), i32> {
        Ok(())
    }

    /// `ROM_PATCHES`: (address, value, compare) triples.
    fn set_rom_patches(&mut self, _triples: &[u32]) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `CHEAT_POKES`: (space, address, value, compare) quads, applied by the core at its frame's end.
    fn set_cheat_pokes(&mut self, _quads: &[u32]) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `SETTINGS`: run-scope keys the crate has checked against the schema, applied together.
    fn set_settings(&mut self, _settings: &Settings) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `SETTING_NOTES`: (key, sentence) for values the core will not use as chosen.
    fn setting_notes(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// `DEBUG`: the hooks the host's tables are pushed into and its logs drained from.
    fn debug_hooks(&mut self) -> Option<&mut Hooks> {
        None
    }

    /// `DEBUG`: a processor's breakpoints as (first, last) pairs; processor 0's live in the hooks.
    fn debug_breakpoints(&mut self, processor: u32, pairs: &[i32]) -> Result<(), i32> {
        match (processor, self.debug_hooks()) {
            (0, Some(h)) => {
                h.set_breakpoints(pairs);
                Ok(())
            }
            _ => Err(status::NOT_SUPPORTED),
        }
    }

    /// `DEBUG`: the frame through the observed loop; the stop reasons, zero at the frame's end.
    fn debug_run_frame(&mut self, _flags: u32, _detail: &mut u64) -> Result<u32, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG`: the processor the last stop was on.
    fn debug_stopped(&self) -> u32 {
        0
    }

    /// `DEBUG`: the address of the step `processor` stands in front of.
    fn debug_pc(&self, _processor: u32) -> Option<u64> {
        None
    }

    /// `DEBUG_REGISTERS`: in machine info's register order.
    fn debug_registers(&self, _processor: u32) -> Result<Vec<i64>, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_DISASSEMBLE`.
    fn debug_disassemble(&mut self, _processor: u32, _space: u32, _address: u32, _count: u32) -> Result<Vec<Instruction>, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// Since 1.3: core info's `systems[].battery` for the system `id`, every battery file a machine of it can name
    /// whatever its settings, so that a host passes them at the first create; `None` writes no field (§6.3).
    fn battery_files(_system: &str) -> Option<Vec<Battery>> {
        None
    }

    /// Since 1.5: machine info's `state.picture_settles`, the frames after a load whose pictures may differ from the
    /// saving machine's, at most `PICTURE_SETTLES_MAX`; 0, the default, writes nothing (EmuSen_CoreAPI.md §6.9).
    fn picture_settles(&self) -> u32 {
        0
    }

    /// `MEDIA`, since 1.1: machine info's `drives`. Since 1.6 a machine may have none, and then `media_lid` and
    /// `media_insert` answer `NO_SUCH_DRIVE` for every drive and change nothing (EmuSen_CoreAPI.md §6.26).
    fn drives(&self) -> Vec<Drive> {
        Vec::new()
    }

    /// `MEDIA`: the drive's lid or tray opened or closed, as the player would.
    fn media_lid(&mut self, _drive: u32, _open: bool) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `MEDIA`: the disc in the drive replaced; `LID_CLOSED` unless the lid is open or the insert restores.
    fn media_insert(&mut self, _drive: u32, _insert: &Insert<'_>) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEVICE_PICTURE`, since 1.9: the frame's picture where it lies on the lent device, or `None` when this frame's
    /// picture is not there and `frame` has it (EmuSen_CoreAPI.md §6.29).
    fn frame_device(&mut self) -> Result<Option<DeviceFrame>, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEVICE_RING`, since 1.18: the host's ring lent, or withdrawn with `None`; the core duplicates the handles it
    /// keeps (EmuSen_CoreAPI.md §6.43).
    fn ring_lend(&mut self, _ring: Option<&Ring>) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEVICE_RING`, since 1.18: after `advance`, the frame's picture in the ring, `None` where it is not there.
    fn frame_ring(&mut self) -> Result<Option<RingFrame>, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `RAW_PICTURE`, since 1.10: machine info's `video.raw`, the encodings of the picture before the palette this
    /// machine can hand, numbered by their place (EmuSen_CoreAPI.md §6.30).
    fn raw_encodings(&self) -> Vec<RawEncoding> {
        Vec::new()
    }

    /// `RAW_PICTURE`: keep the encodings whose bits `mask` sets for every frame drawn from the next `advance` on; the
    /// crate has refused a bit past `raw_encodings`.
    fn raw_select(&mut self, _mask: u64) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `RAW_PICTURE`: the raw picture in encoding `raw` of the frame `frame` holds, its shape and values, or `None`
    /// when that frame has none; `NOT_SUPPORTED` for an encoding past the list. The crate writes `bytes`.
    fn raw_frame(&self, _raw: u32) -> Result<Option<(RawFrame, &[u8])>, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_REGISTERS`, since 1.13: machine info's `units`, the parts that run no code and hold registers, each
    /// answered by `debug_registers` by its id (EmuSen_CoreAPI.md §6.33). Listed only while the machine has them.
    fn units(&self) -> Vec<Unit> {
        Vec::new()
    }

    /// `TELEMETRY`, since 1.13: machine info's `telemetry`, the core's own counters, the same list for the life of a
    /// machine (EmuSen_CoreAPI.md §6.34).
    fn counters(&self) -> Vec<Counter> {
        Vec::new()
    }

    /// `TELEMETRY`, since 1.13: the values of machine info's `telemetry` counters in their order, as of the last call
    /// that ran the machine, written into `out` as far as it holds them; their count. Allocates nothing and changes
    /// nothing (EmuSen_CoreAPI.md §6.34).
    fn telemetry(&self, _out: &mut [i64]) -> usize {
        0
    }

    /// `PRESENCE`, since 1.13: a controller in `port` or none, as the console's own hardware shows it to the game;
    /// `NO_SUCH_PORT` for a port past machine info's (EmuSen_CoreAPI.md §6.36).
    fn set_present(&mut self, _port: u32, _present: bool) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// Since 1.17: what each port's device outputs, machine info's `ports[].outputs`; a change raises `MACHINE_INFO`
    /// (EmuSen_CoreAPI_Extensions.md §4.3).
    fn outputs(&self) -> Vec<desc::Output> {
        Vec::new()
    }

    /// Since 1.17: an output's level over the last frame, 0 to 65535, the fraction of the frame it was driven times its
    /// strength; the crate raises `OUTPUT` when it changes. Allocates nothing.
    fn output_level(&self, _port: u32, _output: u32) -> u16 {
        0
    }

    /// `DEBUG_TRANSLATE`, since 1.13: the address `processor`'s bus sees for `address` by its own translation, never
    /// faulting and changing nothing; `None` where nothing maps it (EmuSen_CoreAPI.md §6.38).
    fn debug_translate(&self, _processor: u32, _address: u32) -> Result<Option<u32>, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_SET_REGISTER`, since 1.20: writes register `index` of processor or unit `processor`, masked to its width.
    fn debug_set_register(&mut self, _processor: u32, _index: u32, _value: u64) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_DISASSEMBLE_EX`, since 1.20: disassembles with `EMUSEN_DISASM_*` mode overrides.
    fn debug_disassemble_ex(&mut self, _processor: u32, _space: u32, _address: u32, _count: u32, _flags: u32) -> Result<Vec<Instruction>, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_TRACE`, since 1.20: arms instruction tracing for `processor_mask` (0 disarms) with `EMUSEN_TRACE_CFG_*`.
    fn debug_set_trace(&mut self, _processor_mask: u32, _flags: u32) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_TRACE`, since 1.20: returns queued trace record count without draining.
    fn debug_trace_waiting(&self) -> Result<usize, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_TRACE`, since 1.20: drains up to `out.len()` queued trace records, returning the count drained.
    fn debug_trace_drain(&mut self, _out: &mut [TraceRecord]) -> Result<usize, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_EVENTS`, since 1.20: arms hardware event logging and raster halt targets.
    fn debug_set_events(&mut self, _categories: u32, _stop_scanline: i32, _stop_dot: i32) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_EVENTS`, since 1.20: non-destructive slice of hardware events for `which` (`LAST_FRAME` or `CURRENT_FRAME`).
    fn debug_events(&self, _which: u32) -> Result<&[HwEvent], i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_EVENTS`, since 1.20: current raster beam position and frame raster dimensions.
    fn debug_raster(&self) -> Result<RasterPos, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_CDL`, since 1.20: configures 8-bit Code/Data Logger tracking on `space` (`EMUSEN_CDL_CFG_*`).
    fn debug_set_cdl(&mut self, _space: u32, _flags: u32) -> Result<(), i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_CDL`, since 1.20: returns `space`'s CDL bitmap slice (empty if never armed).
    fn debug_cdl_read(&self, _space: u32) -> Result<&[u8], i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// `DEBUG_CDL`, since 1.20: overwrites (`SET`) or bitwise-ORs (`OR`) `data` at `address` in `space`'s CDL bitmap.
    fn debug_cdl_write(&mut self, _space: u32, _address: u32, _data: &[u8], _mode: u32) -> Result<usize, i32> {
        Err(status::NOT_SUPPORTED)
    }

    /// Clears whatever the core records between calls, after every call that changes the machine.
    fn end_call() {}
}

/// The capability bits whose groups have exports; the others are behaviour only.
pub const EXPORTING: u64 = caps::RESET
    | caps::PRESENT
    | caps::PHASES
    | caps::AUDIO_PEEK
    | caps::MUTES
    | caps::AXES
    | caps::SETTINGS
    | caps::SETTING_NOTES
    | caps::ROM_PATCHES
    | caps::CHEAT_POKES
    | caps::DEBUG
    | caps::DEBUG_STACK
    | caps::DEBUG_REGISTERS
    | caps::DEBUG_DISASSEMBLE
    | caps::MEDIA
    | caps::DEBUG_READS
    | caps::DEVICE_PICTURE
    | caps::RAW_PICTURE
    | caps::TELEMETRY
    | caps::PRESENCE
    | caps::DEBUG_TRANSLATE
    | caps::EXPECT
    | caps::DEVICE_RING
    | caps::DEBUG_SET_REGISTER
    | caps::DEBUG_DISASSEMBLE_EX
    | caps::DEBUG_TRACE
    | caps::DEBUG_EVENTS
    | caps::DEBUG_CDL;

/// `core_exports!`'s compile-time check: the groups named are exactly the claimed bits that have exports.
#[doc(hidden)]
pub const fn check_groups<T: Core>(named: u64) {
    assert!(T::CAPABILITIES & EXPORTING == named, "the optional groups named and CAPABILITIES disagree");
    assert!(T::CAPABILITIES & caps::UNASSIGNED == 0, "CAPABILITIES claims a bit no minor has assigned");
    assert!(T::CAPABILITIES & caps::EXPECT == 0, "EXPECT is a proxy's (emusen-core-broker), not a core's");
    assert!(T::CAPABILITIES & caps::DEBUG_READS == 0 || T::CAPABILITIES & caps::DEBUG != 0, "DEBUG_READS is claimed without DEBUG");
    assert!(T::CAPABILITIES & caps::DEBUG_TRANSLATE == 0 || T::CAPABILITIES & caps::DEBUG != 0, "DEBUG_TRANSLATE is claimed without DEBUG");
    assert!(T::CAPABILITIES & caps::DEBUG_SET_REGISTER == 0 || (T::CAPABILITIES & (caps::DEBUG | caps::DEBUG_REGISTERS) == (caps::DEBUG | caps::DEBUG_REGISTERS)), "DEBUG_SET_REGISTER is claimed without DEBUG and DEBUG_REGISTERS");
    assert!(T::CAPABILITIES & caps::DEBUG_DISASSEMBLE_EX == 0 || (T::CAPABILITIES & (caps::DEBUG | caps::DEBUG_DISASSEMBLE) == (caps::DEBUG | caps::DEBUG_DISASSEMBLE)), "DEBUG_DISASSEMBLE_EX is claimed without DEBUG and DEBUG_DISASSEMBLE");
    assert!(T::CAPABILITIES & caps::DEBUG_TRACE == 0 || T::CAPABILITIES & caps::DEBUG != 0, "DEBUG_TRACE is claimed without DEBUG");
    assert!(T::CAPABILITIES & caps::DEBUG_EVENTS == 0 || T::CAPABILITIES & caps::DEBUG != 0, "DEBUG_EVENTS is claimed without DEBUG");
    assert!(T::CAPABILITIES & caps::DEBUG_CDL == 0 || T::CAPABILITIES & caps::DEBUG != 0, "DEBUG_CDL is claimed without DEBUG");
}

/// The capability bit of an optional group.
#[macro_export]
#[doc(hidden)]
macro_rules! __core_capability {
    (reset) => { $crate::core::caps::RESET };
    (present) => { $crate::core::caps::PRESENT };
    (phases) => { $crate::core::caps::PHASES };
    (audio_peek) => { $crate::core::caps::AUDIO_PEEK };
    (mutes) => { $crate::core::caps::MUTES };
    (axes) => { $crate::core::caps::AXES };
    (settings) => { $crate::core::caps::SETTINGS };
    (setting_notes) => { $crate::core::caps::SETTING_NOTES };
    (rom_patches) => { $crate::core::caps::ROM_PATCHES };
    (cheat_pokes) => { $crate::core::caps::CHEAT_POKES };
    (debug) => { $crate::core::caps::DEBUG };
    (debug_stack) => { $crate::core::caps::DEBUG_STACK };
    (debug_registers) => { $crate::core::caps::DEBUG_REGISTERS };
    (debug_disassemble) => { $crate::core::caps::DEBUG_DISASSEMBLE };
    (media) => { $crate::core::caps::MEDIA };
    (debug_reads) => { $crate::core::caps::DEBUG_READS };
    (device_picture) => { $crate::core::caps::DEVICE_PICTURE };
    (raw_picture) => { $crate::core::caps::RAW_PICTURE };
    (telemetry) => { $crate::core::caps::TELEMETRY };
    (presence) => { $crate::core::caps::PRESENCE };
    (debug_translate) => { $crate::core::caps::DEBUG_TRANSLATE };
    (device_ring) => { $crate::core::caps::DEVICE_RING };
    (debug_set_register) => { $crate::core::caps::DEBUG_SET_REGISTER };
    (debug_disassemble_ex) => { $crate::core::caps::DEBUG_DISASSEMBLE_EX };
    (debug_trace) => { $crate::core::caps::DEBUG_TRACE };
    (debug_events) => { $crate::core::caps::DEBUG_EVENTS };
    (debug_cdl) => { $crate::core::caps::DEBUG_CDL };
}

/// In `impl Core`: `debug_pc` and `debug_registers` forwarding to the machine's inherent methods of the same names. With
/// a processor name and a refusal, `debug_disassemble` too: `NOT_SUPPORTED` where the refusal holds, else the inherent
/// method, `NO_SUCH_SPACE` when it answers `None`.
#[macro_export]
macro_rules! debug_forwarders {
    () => {
        fn debug_pc(&self, processor: u32) -> Option<u64> {
            Self::debug_pc(self, processor)
        }

        fn debug_registers(&self, processor: u32) -> Result<Vec<i64>, i32> {
            Self::debug_registers(self, processor).ok_or($crate::core::status::NOT_SUPPORTED)
        }
    };
    ($processor:ident, $refuse:expr) => {
        $crate::debug_forwarders!();

        fn debug_disassemble(&mut self, $processor: u32, space: u32, address: u32, count: u32) -> Result<Vec<$crate::core::Instruction>, i32> {
            if $refuse {
                return Err($crate::core::status::NOT_SUPPORTED);
            }
            Self::debug_disassemble(self, $processor, space, address, count).ok_or($crate::core::status::NO_SUCH_SPACE)
        }
    };
}

/// One export: the C signature, forwarding to the generic body of the same name in `core::exports`.
#[macro_export]
#[doc(hidden)]
macro_rules! __core_export {
    ($t:ty, $name:ident => $body:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty) => {
        /// See `emusen_core.h`.
        ///
        /// # Safety
        /// The pointers as the header requires: a live machine or null, buffers valid for their lengths or null.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> $ret {
            $crate::ffi::guard(|| unsafe { $crate::core::exports::$body::<$t>($($arg),*) })
        }
    };
}

/// One optional group's exports.
#[macro_export]
#[doc(hidden)]
macro_rules! __core_optional {
    ($t:ty, reset) => {
        $crate::__core_export!($t, emusen_core_reset => reset(machine: *mut $crate::core::sys::Machine) -> i32);
    };
    ($t:ty, present) => {
        $crate::__core_export!($t, emusen_core_present => present(machine: *mut $crate::core::sys::Machine) -> i32);
    };
    ($t:ty, phases) => {
        $crate::__core_export!($t, emusen_core_phases => phases(machine: *const $crate::core::sys::Machine, out: *mut i64, len: usize) -> i64);
    };
    ($t:ty, audio_peek) => {
        $crate::__core_export!($t, emusen_core_audio_peek => audio_peek(machine: *const $crate::core::sys::Machine, out: *mut i16, len: usize) -> i64);
    };
    ($t:ty, mutes) => {
        $crate::__core_export!($t, emusen_core_set_mutes => set_mutes(machine: *mut $crate::core::sys::Machine, mask: u32) -> i32);
    };
    ($t:ty, axes) => {
        $crate::__core_export!($t, emusen_core_set_axis => set_axis(machine: *mut $crate::core::sys::Machine, port: u32, axis: u32, value: f64) -> i32);
    };
    ($t:ty, settings) => {
        $crate::__core_export!($t, emusen_core_set_settings => set_settings(machine: *mut $crate::core::sys::Machine, text: *const u8, len: usize) -> i32);
    };
    ($t:ty, setting_notes) => {
        $crate::__core_export!($t, emusen_core_setting_notes => setting_notes(machine: *const $crate::core::sys::Machine, out: *mut u8, len: usize) -> i64);
    };
    ($t:ty, rom_patches) => {
        $crate::__core_export!($t, emusen_core_set_rom_patches => set_rom_patches(machine: *mut $crate::core::sys::Machine, triples: *const u32, count: usize) -> i64);
    };
    ($t:ty, cheat_pokes) => {
        $crate::__core_export!($t, emusen_core_set_cheat_pokes => set_cheat_pokes(machine: *mut $crate::core::sys::Machine, quads: *const u32, count: usize) -> i64);
    };
    ($t:ty, debug_stack) => {
        $crate::__core_export!($t, emusen_core_debug_set_stack => debug_set_stack(machine: *mut $crate::core::sys::Machine, pairs: *const u32, count: usize) -> i32);
    };
    ($t:ty, debug_registers) => {
        $crate::__core_export!($t, emusen_core_debug_registers => debug_registers(machine: *const $crate::core::sys::Machine, processor: u32, out: *mut i64, len: usize) -> i64);
    };
    ($t:ty, debug_disassemble) => {
        $crate::__core_export!($t, emusen_core_debug_disassemble => debug_disassemble(machine: *mut $crate::core::sys::Machine, processor: u32, space: u32, address: u32, count: u32, out: *mut u8, len: usize) -> i64);
    };
    ($t:ty, media) => {
        $crate::__core_export!($t, emusen_core_media_lid => media_lid(machine: *mut $crate::core::sys::Machine, drive: u32, open: u32) -> i32);
        $crate::__core_export!($t, emusen_core_media_insert => media_insert(machine: *mut $crate::core::sys::Machine, drive: u32, media: *const $crate::core::sys::Media) -> i32);
    };
    ($t:ty, debug_reads) => {
        $crate::__core_export!($t, emusen_core_debug_reads => debug_reads(machine: *mut $crate::core::sys::Machine, out: *mut u32, len: usize) -> i64);
    };
    ($t:ty, device_picture) => {
        $crate::__core_export!($t, emusen_core_frame_device => frame_device(machine: *mut $crate::core::sys::Machine, out: *mut $crate::core::sys::DeviceFrame) -> i32);
    };
    ($t:ty, raw_picture) => {
        $crate::__core_export!($t, emusen_core_raw_select => raw_select(machine: *mut $crate::core::sys::Machine, mask: u64) -> i32);
        $crate::__core_export!($t, emusen_core_raw_info => raw_info(machine: *const $crate::core::sys::Machine, raw: u32, out: *mut $crate::core::sys::RawFrame) -> i32);
        $crate::__core_export!($t, emusen_core_raw_copy => raw_copy(machine: *const $crate::core::sys::Machine, raw: u32, out: *mut u8, len: usize) -> i64);
    };
    ($t:ty, telemetry) => {
        $crate::__core_export!($t, emusen_core_telemetry => telemetry(machine: *const $crate::core::sys::Machine, out: *mut i64, len: usize) -> i64);
    };
    ($t:ty, presence) => {
        $crate::__core_export!($t, emusen_core_set_present => set_present(machine: *mut $crate::core::sys::Machine, port: u32, present: u32) -> i32);
    };
    ($t:ty, device_ring) => {
        $crate::__core_export!($t, emusen_core_ring_lend => ring_lend(machine: *mut $crate::core::sys::Machine, ring: *const $crate::core::sys::RingLend) -> i32);
        $crate::__core_export!($t, emusen_core_frame_ring => frame_ring(machine: *mut $crate::core::sys::Machine, out: *mut $crate::core::sys::RingFrame) -> i32);
    };
    ($t:ty, debug_translate) => {
        $crate::__core_export!($t, emusen_core_debug_translate => debug_translate(machine: *const $crate::core::sys::Machine, processor: u32, address: u32, bus: *mut u32) -> i32);
    };
    ($t:ty, debug_set_register) => {
        $crate::__core_export!($t, emusen_core_debug_set_register => debug_set_register(machine: *mut $crate::core::sys::Machine, processor: u32, index: u32, value: u64) -> i32);
    };
    ($t:ty, debug_disassemble_ex) => {
        $crate::__core_export!($t, emusen_core_debug_disassemble_ex => debug_disassemble_ex(machine: *mut $crate::core::sys::Machine, processor: u32, space: u32, address: u32, count: u32, flags: u32, out: *mut u8, len: usize) -> i64);
    };
    ($t:ty, debug_trace) => {
        $crate::__core_export!($t, emusen_core_debug_set_trace => debug_set_trace(machine: *mut $crate::core::sys::Machine, processor_mask: u32, flags: u32) -> i32);
        $crate::__core_export!($t, emusen_core_debug_trace => debug_trace(machine: *mut $crate::core::sys::Machine, out: *mut $crate::core::sys::TraceRecord, count: usize, record_size: usize) -> i64);
    };
    ($t:ty, debug_events) => {
        $crate::__core_export!($t, emusen_core_debug_set_events => debug_set_events(machine: *mut $crate::core::sys::Machine, categories: u32, stop_scanline: i32, stop_dot: i32) -> i32);
        $crate::__core_export!($t, emusen_core_debug_events => debug_events(machine: *const $crate::core::sys::Machine, which: u32, out: *mut $crate::core::sys::HwEvent, count: usize, event_size: usize) -> i64);
        $crate::__core_export!($t, emusen_core_debug_raster => debug_raster(machine: *const $crate::core::sys::Machine, out: *mut $crate::core::sys::RasterPos) -> i32);
    };
    ($t:ty, debug_cdl) => {
        $crate::__core_export!($t, emusen_core_debug_set_cdl => debug_set_cdl(machine: *mut $crate::core::sys::Machine, space: u32, flags: u32) -> i32);
        $crate::__core_export!($t, emusen_core_debug_cdl_read => debug_cdl_read(machine: *const $crate::core::sys::Machine, space: u32, address: u32, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_debug_cdl_write => debug_cdl_write(machine: *mut $crate::core::sys::Machine, space: u32, address: u32, data: *const u8, len: usize, mode: u32) -> i32);
    };
    ($t:ty, debug) => {
        $crate::__core_export!($t, emusen_core_debug_set => debug_set(machine: *mut $crate::core::sys::Machine, flags: u32, depth_target: i32, depth_guard: i32) -> i32);
        $crate::__core_export!($t, emusen_core_debug_set_breakpoints => debug_set_breakpoints(machine: *mut $crate::core::sys::Machine, processor: u32, pairs: *const i32, count: usize) -> i32);
        $crate::__core_export!($t, emusen_core_debug_set_ranges => debug_set_ranges(machine: *mut $crate::core::sys::Machine, kind: u32, triples: *const u32, count: usize) -> i32);
        $crate::__core_export!($t, emusen_core_debug_run_frame => debug_run_frame(machine: *mut $crate::core::sys::Machine, flags: u32, processor: *mut u32, pc: *mut u64, detail: *mut u64) -> i32);
        $crate::__core_export!($t, emusen_core_debug_writes => debug_writes(machine: *mut $crate::core::sys::Machine, out: *mut u32, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_debug_calls => debug_calls(machine: *mut $crate::core::sys::Machine, out: *mut u32, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_debug_profile => debug_profile(machine: *mut $crate::core::sys::Machine, out: *mut i64, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_debug_coverage => debug_coverage(machine: *mut $crate::core::sys::Machine, processor: u32, out: *mut u8, len: usize, recorded: *mut i64) -> i64);
        $crate::__core_export!($t, emusen_core_debug_counters => debug_counters(machine: *mut $crate::core::sys::Machine, out: *mut i64, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_debug_pc => debug_pc(machine: *const $crate::core::sys::Machine, processor: u32, pc: *mut u64) -> i32);
    };
}

/// Every required export over a [`Core`], and the optional groups named, which must be exactly the claimed bits
/// that have exports: `core_exports!(Machine; reset, settings, debug);`.
#[macro_export]
macro_rules! core_exports {
    ($t:ty; $($opt:ident),* $(,)?) => {
        const _: () = $crate::core::check_groups::<$t>(0 $(| $crate::__core_capability!($opt))*);
        $( $crate::__core_optional!($t, $opt); )*

        $crate::__core_export!($t, emusen_core_abi_version => abi_version() -> u32);
        $crate::__core_export!($t, emusen_core_capabilities => capabilities() -> u64);
        $crate::__core_export!($t, emusen_core_info => info(out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_settings_schema => settings_schema(out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_firmware_for => firmware_for(image: *const u8, image_len: usize, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_status_text => status_text(status: i32, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_set_crash_log => set_crash_log(path: *const std::ffi::c_char) -> i32);
        $crate::__core_export!($t, emusen_core_log_drain => log_drain(machine: *mut $crate::core::sys::Machine, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_create => create(params: *const $crate::core::sys::CreateParams, status: *mut i32) -> *mut $crate::core::sys::Machine);
        $crate::__core_export!($t, emusen_core_free => free(machine: *mut $crate::core::sys::Machine) -> i32);
        $crate::__core_export!($t, emusen_core_machine_info => machine_info(machine: *const $crate::core::sys::Machine, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_last_error => last_error(machine: *const $crate::core::sys::Machine, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_advance => advance(machine: *mut $crate::core::sys::Machine, detail: *mut u64) -> i32);
        $crate::__core_export!($t, emusen_core_set_options => set_options(machine: *mut $crate::core::sys::Machine, flags: u32) -> i32);
        $crate::__core_export!($t, emusen_core_frame_count => frame_count(machine: *const $crate::core::sys::Machine) -> i64);
        $crate::__core_export!($t, emusen_core_events => events(machine: *mut $crate::core::sys::Machine, out: *mut $crate::core::sys::Event, count: usize, event_size: usize) -> i64);
        $crate::__core_export!($t, emusen_core_frame_info => frame_info(machine: *const $crate::core::sys::Machine, out: *mut $crate::core::sys::FrameInfo) -> i32);
        $crate::__core_export!($t, emusen_core_frame_copy => frame_copy(machine: *const $crate::core::sys::Machine, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_audio_rate => audio_rate(machine: *const $crate::core::sys::Machine) -> i32);
        $crate::__core_export!($t, emusen_core_audio_buffered => audio_buffered(machine: *const $crate::core::sys::Machine) -> i64);
        $crate::__core_export!($t, emusen_core_audio_drain => audio_drain(machine: *mut $crate::core::sys::Machine, out: *mut i16, len: usize, max_frames: i64, rate: *mut i32) -> i64);
        $crate::__core_export!($t, emusen_core_set_audio_limit => set_audio_limit(machine: *mut $crate::core::sys::Machine, samples: u64) -> i32);
        $crate::__core_export!($t, emusen_core_set_buttons => set_buttons(machine: *mut $crate::core::sys::Machine, port: u32, mask: u32, changed: u32) -> i32);
        $crate::__core_export!($t, emusen_core_state_size => state_size(machine: *const $crate::core::sys::Machine, kind: u32) -> i64);
        $crate::__core_export!($t, emusen_core_state_save => state_save(machine: *mut $crate::core::sys::Machine, kind: u32, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_state_load => state_load(machine: *mut $crate::core::sys::Machine, data: *const u8, len: usize) -> i32);
        $crate::__core_export!($t, emusen_core_state_layout => state_layout(machine: *const $crate::core::sys::Machine, kind: u32, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_space_size => space_size(machine: *const $crate::core::sys::Machine, space: u32) -> i64);
        $crate::__core_export!($t, emusen_core_space_read => space_read(machine: *mut $crate::core::sys::Machine, space: u32, address: u32, out: *mut u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_space_write => space_write(machine: *mut $crate::core::sys::Machine, space: u32, address: u32, data: *const u8, len: usize) -> i64);
        $crate::__core_export!($t, emusen_core_battery => battery(machine: *const $crate::core::sys::Machine, which: u32, out: *mut u8, len: usize, flags: *mut u32) -> i64);
        $crate::__core_export!($t, emusen_core_battery_saved => battery_saved(machine: *mut $crate::core::sys::Machine, which: u32) -> i32);
    };
}
