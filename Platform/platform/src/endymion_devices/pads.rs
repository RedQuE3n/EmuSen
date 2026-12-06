//! Gamepad manager, event polling, axis/button reading, rumble, and settings C ABI exports.

use super::sim::SimSet;
use super::{put_text, sdl};
use crate::endymion::{hand_over, take};
use crate::{fail, status};
use emusen_endymion::devices::{PadDevices, SdlPads};
use emusen_endymion::pads::{self, PadEvent, Pads};
use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};

/// A pad opened or closed, as `emusen_endymion_pad_event`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadEventC {
    /// 0 opened, 1 closed.
    pub kind: u32,
    pub announce: u32,
    pub key: u64,
}

impl From<PadEvent> for PadEventC {
    fn from(event: PadEvent) -> PadEventC {
        match event {
            PadEvent::Opened { key, announce } => PadEventC { kind: 0, announce: announce as u32, key },
            PadEvent::Closed { key } => PadEventC { kind: 1, announce: 0, key },
        }
    }
}

pub struct PadsHandle {
    inner: Mutex<(Pads, Vec<PadEventC>)>,
}

fn locked(h: &PadsHandle) -> MutexGuard<'_, (Pads, Vec<PadEventC>)> {
    h.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub const DEVICES_SDL: u32 = 0;
pub const DEVICES_SIMULATED: u32 = 1;

/// SDL's pads (all, or only `only`'s ids when it is not null) or a simulated set's. Safety: `set` live when `kind` is simulated; `only` valid for `only_len` ids, or null.
unsafe fn devices_of(kind: u32, set: *const SimSet, only: *const u32, only_len: usize) -> Result<Box<dyn PadDevices>, i32> {
    match kind {
        DEVICES_SDL => {
            let mut pads = SdlPads::new(sdl()?);
            if !only.is_null() {
                let ids = if only_len == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(only, only_len) } };
                pads.only = Some(ids.iter().copied().collect::<HashSet<u32>>());
            }
            Ok(Box::new(pads))
        }
        DEVICES_SIMULATED => match unsafe { set.as_ref() } {
            Some(set) => Ok(Box::new(set.clone())),
            None => Err(fail(status::NULL, "no simulated set")),
        },
        _ => Err(fail(status::BAD_ARGUMENT, "no such devices")),
    }
}

/// A manager's pads on the devices given, not yet started. Safety: As `devices_of`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_new(kind: u32, set: *const SimSet, only: *const u32, only_len: usize) -> *mut PadsHandle {
    match unsafe { devices_of(kind, set, only, only_len) } {
        Ok(devices) => Box::into_raw(Box::new(PadsHandle { inner: Mutex::new((Pads::new(devices), Vec::new())) })),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Frees the handle; a pads handle not closed first keeps its devices open, as a C# manager never disposed did. Safety: `h` from `emusen_endymion_pads_new`, not freed, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_free(h: *mut PadsHandle) -> i32 {
    if !h.is_null() {
        let handle = unsafe { Box::from_raw(h) };
        let (pads, _) = handle.inner.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner());
        pads.abandon();
    }
    0
}

/// The events made, the length-query idiom over the handle's pending list.
unsafe fn events_out(pending: &mut Vec<PadEventC>, made: Vec<PadEvent>, out: *mut PadEventC, cap: usize) -> i64 {
    unsafe { hand_over(pending, made.into_iter().map(PadEventC::from).collect(), out, cap) }
}

/// Safety: `h` live; `out` valid for `cap` events, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_start(h: *const PadsHandle, out: *mut PadEventC, cap: usize) -> i64 {
    let mut guard = locked(get!(h));
    let (pads, pending) = &mut *guard;
    let made = pads.start();
    unsafe { events_out(pending, made, out, cap) }
}

/// The pads closed and opened since the last poll; ABSENT while the devices have not started, when the C# poll does nothing. Safety: `h` live; `out` valid for `cap` events, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_poll(h: *const PadsHandle, out: *mut PadEventC, cap: usize) -> i64 {
    let mut guard = locked(get!(h));
    let (pads, pending) = &mut *guard;
    if !pads.initialized() {
        return status::ABSENT as i64;
    }
    let made = pads.poll();
    unsafe { events_out(pending, made, out, cap) }
}

/// Shows the devices' pads of these ids alone from the next start or poll, or all of them for a null `only`; a test's, so that it opens SDL's virtual pads and no pad on the desk. Safety: `h` live; `only` valid for `only_len` ids, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_show_only(h: *const PadsHandle, only: *const u32, only_len: usize) -> i32 {
    let ids = if only.is_null() {
        None
    } else if only_len == 0 {
        Some(HashSet::new())
    } else {
        Some(unsafe { std::slice::from_raw_parts(only, only_len) }.iter().copied().collect())
    };
    locked(get!(h)).0.show_only(ids);
    0
}

/// The devices brought up to date, after the host has seated a poll's pads. Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_update(h: *const PadsHandle) -> i32 {
    locked(get!(h)).0.update();
    0
}

/// Lets go of every pad and starts on other devices. Safety: `h` live; the devices as `devices_of`; `out` valid for `cap` events, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_use(h: *const PadsHandle, kind: u32, set: *const SimSet, only: *const u32, only_len: usize, out: *mut PadEventC, cap: usize) -> i64 {
    let handle = get!(h);
    let devices = match unsafe { devices_of(kind, set, only, only_len) } {
        Ok(devices) => devices,
        Err(status) => return status as i64,
    };
    let mut guard = locked(handle);
    let (pads, pending) = &mut *guard;
    let made = pads.use_devices(devices);
    unsafe { events_out(pending, made, out, cap) }
}

/// Safety: `h` live; `out` valid for `cap` events, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_take(h: *const PadsHandle, out: *mut PadEventC, cap: usize) -> i64 {
    let mut guard = locked(get!(h));
    unsafe { take(&mut guard.1, out, cap) }
}

/// Lets go of every pad and the devices now. Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_close_all(h: *const PadsHandle) -> i32 {
    locked(get!(h)).0.close_all();
    0
}

/// The open pads' keys in the order they were opened; the length-query idiom. Safety: `h` live; `out` valid for `cap` keys, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_open(h: *const PadsHandle, out: *mut u64, cap: usize) -> i64 {
    let guard = locked(get!(h));
    let keys = guard.0.open_pads();
    if !out.is_null() && keys.len() <= cap {
        unsafe { std::ptr::copy_nonoverlapping(keys.as_ptr(), out, keys.len()) };
    }
    keys.len() as i64
}

pub const PADS_ID: u32 = 0;
pub const PADS_IS_OPEN: u32 = 1;
pub const PADS_KIND: u32 = 2;
pub const PADS_RAW_PRESSED: u32 = 3;
pub const PADS_AXIS_VALUE: u32 = 4;
pub const PADS_LABEL: u32 = 5;
pub const PADS_FRONTEND_COUNT: u32 = 6;
pub const PADS_STARTED: u32 = 7;
pub const PADS_ANY_PRESSED: u32 = 8;
pub const PADS_LAST_RESCAN: u32 = 9;
pub const PADS_VENDOR_PRODUCT: u32 = 10;
pub const PADS_FAMILY: u32 = 11;
pub const PADS_HELD: u32 = 12;

/// A number about a pad (`key`, with `arg` its button or axis) or about them all: the label is 0 for none, and the button held first is -1 for none. Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_get(h: *const PadsHandle, key: u64, which: u32, arg: i32) -> i64 {
    let mut guard = locked(get!(h));
    let pads = &mut guard.0;
    match which {
        PADS_ID => pads.pad(key).map_or(fail(status::ABSENT, "no such pad") as i64, |pad| pad.id as i64),
        PADS_IS_OPEN => pads.is_open(key) as i64,
        PADS_KIND => pads.kind(key) as i64,
        PADS_RAW_PRESSED => pads.raw_pressed(key, arg) as i64,
        PADS_AXIS_VALUE => pads.axis_value(key, arg) as i64,
        PADS_LABEL => pads.label(key, arg).unwrap_or(0) as i64,
        PADS_FRONTEND_COUNT => pads.frontend_pad_count() as i64,
        PADS_STARTED => pads.started() as i64,
        PADS_ANY_PRESSED => pads.any_pressed().unwrap_or(-1) as i64,
        PADS_LAST_RESCAN => pads.last_rescan(),
        PADS_VENDOR_PRODUCT => pads.vendor_product(key).map_or(fail(status::ABSENT, "no such pad") as i64, |both| both as i64),
        PADS_FAMILY => pads.family(key) as i64,
        PADS_HELD => i64::from(pads.held(key)),
        _ => fail(status::BAD_ARGUMENT, "no such number") as i64,
    }
}

pub const PADS_GUID: u32 = 0;
pub const PADS_PATH: u32 = 1;
pub const PADS_NAME: u32 = 2;

/// A pad's GUID, path (ABSENT for none) or name. Safety: `h` live; `out` valid for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_text(h: *const PadsHandle, key: u64, which: u32, out: *mut u8, cap: usize) -> i64 {
    let mut guard = locked(get!(h));
    let pads = &mut guard.0;
    let value = match which {
        PADS_GUID => pads.pad(key).map(|pad| pad.guid.clone()),
        PADS_PATH => pads.pad(key).and_then(|pad| pad.path.clone()),
        PADS_NAME => Some(pads.name(key)),
        _ => return fail(status::BAD_ARGUMENT, "no such text") as i64,
    };
    unsafe { put_text(value, out, cap) }
}

pub const AXIS_RAW: u32 = 0;
pub const AXIS_PAD: u32 = 1;

/// A pad's axis: raw by SDL's number (-1 to 1), or the pad's axis through the deadzone. Safety: `h` live; `out` valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_axis(h: *const PadsHandle, key: u64, which: u32, axis: u32, out: *mut f64) -> i32 {
    let mut guard = locked(get!(h));
    let pads = &mut guard.0;
    let value = match which {
        AXIS_RAW => pads.raw_axis(key, axis as i32),
        AXIS_PAD => pads.axis(key, axis),
        _ => return fail(status::BAD_ARGUMENT, "no such axis reading"),
    };
    match unsafe { out.as_mut() } {
        Some(out) => {
            *out = value;
            0
        }
        None => fail(status::NULL, "no output"),
    }
}

/// A pad's `PadButton` as the game hears it, `bound` its player's SDL button or -1 for none: 1 pressed, 0 not. Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_pressed(h: *const PadsHandle, key: u64, button: u32, bound: i32) -> i32 {
    locked(get!(h)).0.is_pressed(key, button, (bound >= 0).then_some(bound)) as i32
}

/// Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_set_player_index(h: *const PadsHandle, key: u64, index: i32) -> i32 {
    locked(get!(h)).0.set_player_index(key, index);
    0
}

/// Drives an open pad's motors for Endymion's `RUMBLE_MS`; a closed pad is left alone (EmuSen_Input.md §9). Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_rumble(h: *const PadsHandle, key: u64, strong: u16, weak: u16) -> i32 {
    locked(get!(h)).0.rumble(key, strong, weak);
    0
}

pub const SETTING_FIRST_ONLY: u32 = 0;
pub const SETTING_STICK_AS_DPAD: u32 = 1;
pub const SETTING_STICK_DEADZONE: u32 = 2;
pub const SETTING_LEFT_STICK_ANALOG: u32 = 3;
pub const SETTING_ANALOG_DEADZONE: u32 = 4;

/// Sets a reading rule's setting; a flag is nonzero for true. Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_set_setting(h: *const PadsHandle, which: u32, value: f64) -> i32 {
    let mut guard = locked(get!(h));
    let s = &mut guard.0.settings;
    match which {
        SETTING_FIRST_ONLY => s.first_controller_only = value != 0.0,
        SETTING_STICK_AS_DPAD => s.analog_stick_as_dpad = value != 0.0,
        SETTING_STICK_DEADZONE => s.stick_deadzone = value,
        SETTING_LEFT_STICK_ANALOG => s.left_stick_is_analog = value != 0.0,
        SETTING_ANALOG_DEADZONE => s.analog_deadzone = value,
        _ => return fail(status::BAD_ARGUMENT, "no such setting"),
    }
    0
}

/// Safety: `h` live; `out` valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_pads_setting(h: *const PadsHandle, which: u32, out: *mut f64) -> i32 {
    let s = locked(get!(h)).0.settings;
    let flag = |b: bool| if b { 1.0 } else { 0.0 };
    let value = match which {
        SETTING_FIRST_ONLY => flag(s.first_controller_only),
        SETTING_STICK_AS_DPAD => flag(s.analog_stick_as_dpad),
        SETTING_STICK_DEADZONE => s.stick_deadzone,
        SETTING_LEFT_STICK_ANALOG => flag(s.left_stick_is_analog),
        SETTING_ANALOG_DEADZONE => s.analog_deadzone,
        _ => return fail(status::BAD_ARGUMENT, "no such setting"),
    };
    match unsafe { out.as_mut() } {
        Some(out) => {
            *out = value;
            0
        }
        None => fail(status::NULL, "no output"),
    }
}

/// Whether a rescan is due at `now` after one at `last`, in .NET ticks.
#[unsafe(no_mangle)]
pub extern "C" fn emusen_endymion_pads_rescan_due(now: i64, last: i64) -> i32 {
    pads::rescan_due(now, last) as i32
}
