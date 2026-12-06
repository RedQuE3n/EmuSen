//! Simulated gamepad and simulated device-set C ABI exports.

use super::put_text;
use crate::{fail, status, text};
use emusen_endymion::devices::{self, PadDevices, SharedPad, SharedSet, SimulatedPad, SimulatedPads, lock, lock_set};
use std::sync::{Arc, Mutex};

pub type SimPad = SharedPad;


/// Safety: `path` valid for `len` bytes, or null for none.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_new(path: *const u8, len: usize) -> *mut SimPad {
    match unsafe { text(path, len) } {
        Ok(path) => Box::into_raw(Box::new(Arc::new(Mutex::new(SimulatedPad::new(path.map(str::to_string)))))),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Safety: `pad` from `emusen_endymion_sim_pad_new`, not freed, or null; a set it is plugged into keeps its own reference.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_free(pad: *mut SimPad) -> i32 {
    if !pad.is_null() {
        drop(unsafe { Box::from_raw(pad) });
    }
    0
}

pub const PAD_NAME: u32 = 0;
pub const PAD_GUID: u32 = 1;
pub const PAD_PATH: u32 = 2;

/// Sets the name (null is refused), the GUID or the path (null for none). Safety: `pad` live; `value` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_set_text(pad: *const SimPad, which: u32, value: *const u8, len: usize) -> i32 {
    let pad = get!(pad);
    let value = match unsafe { text(value, len) } {
        Ok(value) => value.map(str::to_string),
        Err(status) => return status,
    };
    let mut pad = lock(pad);
    match which {
        PAD_NAME => match value {
            Some(name) => pad.name = name,
            None => return fail(status::NULL, "a pad's name is never null"),
        },
        PAD_GUID => pad.guid = value,
        PAD_PATH => pad.path = value,
        _ => return fail(status::BAD_ARGUMENT, "no such text"),
    }
    0
}

/// Safety: `pad` live; `out` valid for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_text(pad: *const SimPad, which: u32, out: *mut u8, cap: usize) -> i64 {
    let pad = lock(get!(pad));
    let value = match which {
        PAD_NAME => Some(pad.name.clone()),
        PAD_GUID => pad.guid.clone(),
        PAD_PATH => pad.path.clone(),
        _ => return fail(status::BAD_ARGUMENT, "no such text") as i64,
    };
    unsafe { put_text(value, out, cap) }
}

pub const PAD_PLAYER_INDEX: u32 = 0;
pub const PAD_KIND: u32 = 1;
pub const PAD_VENDOR_PRODUCT: u32 = 2;
/// Read only: the motors as last driven, the strong one's level in the high sixteen bits and the weak one's in the low.
pub const PAD_RUMBLE: u32 = 3;

/// Safety: `pad` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_set(pad: *const SimPad, which: u32, value: i32) -> i32 {
    let mut pad = lock(get!(pad));
    match which {
        PAD_PLAYER_INDEX => pad.player_index = value,
        PAD_KIND => pad.kind = value,
        PAD_VENDOR_PRODUCT => pad.vendor_product = value as u32,
        _ => return fail(status::BAD_ARGUMENT, "no such number"),
    }
    0
}

/// The player index or the kind. Safety: `pad` live; `out` valid.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_get(pad: *const SimPad, which: u32, out: *mut i32) -> i32 {
    let pad = lock(get!(pad));
    let value = match which {
        PAD_PLAYER_INDEX => pad.player_index,
        PAD_KIND => pad.kind,
        PAD_VENDOR_PRODUCT => pad.vendor_product as i32,
        PAD_RUMBLE => ((pad.rumble.0 as u32) << 16 | pad.rumble.1 as u32) as i32,
        _ => return fail(status::BAD_ARGUMENT, "no such number"),
    };
    match unsafe { out.as_mut() } {
        Some(out) => {
            *out = value;
            0
        }
        None => fail(status::NULL, "no output"),
    }
}

/// Presses (`down` 1) or releases (0) an SDL button; any other `down` lets go of every button and axis. Safety: `pad` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_press(pad: *const SimPad, button: i32, down: u32) -> i32 {
    let mut pad = lock(get!(pad));
    match down {
        1 => pad.press(button),
        0 => pad.release(button),
        _ => pad.release_all(),
    }
    0
}

/// -1 to 1 for a stick, 0 to 1 for a trigger, kept as SDL's sixteen bits. Safety: `pad` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_set_axis(pad: *const SimPad, axis: i32, value: f64) -> i32 {
    lock(get!(pad)).set_axis(axis, value);
    0
}

/// 1 when the button is held, 0 when not. Safety: `pad` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_held(pad: *const SimPad, button: i32) -> i32 {
    lock(get!(pad)).is_held(button) as i32
}

/// The axis as SDL's sixteen bits. Safety: `pad` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_pad_axis(pad: *const SimPad, axis: i32) -> i32 {
    lock(get!(pad)).axis(axis) as i32
}

// Sets of simulated pads.

pub type SimSet = SharedSet;

#[unsafe(no_mangle)]
pub extern "C" fn emusen_endymion_sim_set_new() -> *mut SimSet {
    Box::into_raw(Box::new(Arc::new(Mutex::new(SimulatedPads::new()))))
}

/// Safety: `set` from `emusen_endymion_sim_set_new`, not freed, or null; a pads handle using it keeps its own reference.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_set_free(set: *mut SimSet) -> i32 {
    if !set.is_null() {
        drop(unsafe { Box::from_raw(set) });
    }
    0
}

/// Plugs a pad in; its id. Safety: `set` and `pad` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_set_connect(set: *const SimSet, pad: *const SimPad) -> i64 {
    let pad = get!(pad).clone();
    lock_set(get!(set)).connect(pad) as i64
}

/// Pulls a pad out from under every id it was plugged in as. Safety: `set` and `pad` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_set_disconnect(set: *const SimSet, pad: *const SimPad) -> i32 {
    let pad = get!(pad);
    lock_set(get!(set)).disconnect(pad);
    0
}

pub const SET_FIRST: u32 = 0;
pub const SET_OPEN_HANDLES: u32 = 1;
pub const SET_OPENS: u32 = 2;
pub const SET_CLOSES: u32 = 3;
pub const SET_INITIALIZED: u32 = 4;

/// The first attached pad's id (0 for none), the handles open, the opens and closes made, or whether it is initialised. Safety: `set` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_set_get(set: *const SimSet, which: u32) -> i64 {
    let set = lock_set(get!(set));
    match which {
        SET_FIRST => set.attached_ids().first().copied().unwrap_or(0) as i64,
        SET_OPEN_HANDLES => set.open_handles() as i64,
        SET_OPENS => set.opens as i64,
        SET_CLOSES => set.closes as i64,
        SET_INITIALIZED => set.initialized as i64,
        _ => fail(status::BAD_ARGUMENT, "no such count") as i64,
    }
}

/// The attached ids, in order; the length-query idiom. Safety: `set` live; `out` valid for `cap` ids, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_set_attached(set: *const SimSet, out: *mut u32, cap: usize) -> i64 {
    let ids = lock_set(get!(set)).attached_ids();
    if !out.is_null() && ids.len() <= cap {
        unsafe { std::ptr::copy_nonoverlapping(ids.as_ptr(), out, ids.len()) };
    }
    ids.len() as i64
}

pub const DEVICE_INIT: u32 = 0;
pub const DEVICE_QUIT: u32 = 1;
pub const DEVICE_OPEN: u32 = 2;
pub const DEVICE_CLOSE: u32 = 3;
pub const DEVICE_IS_ATTACHED: u32 = 4;
pub const DEVICE_CHANGED: u32 = 5;
pub const DEVICE_UPDATE: u32 = 6;
pub const DEVICE_BUTTON: u32 = 7;
pub const DEVICE_AXIS: u32 = 8;
pub const DEVICE_KIND: u32 = 9;
pub const DEVICE_LABEL: u32 = 10;
pub const DEVICE_SET_PLAYER_INDEX: u32 = 11;
pub const DEVICE_VENDOR_PRODUCT: u32 = 12;
/// `arg` is the strong motor's level in the high sixteen bits and the weak one's in the low.
pub const DEVICE_RUMBLE: u32 = 13;

/// One of the set's device calls, as a manager makes it: `handle` is the opened pad's, `arg` the id, button, axis or index. Safety: `set` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_set_call(set: *const SimSet, op: u32, handle: u64, arg: i32) -> i64 {
    let mut set = lock_set(get!(set));
    let pad = handle as devices::Handle;
    match op {
        DEVICE_INIT => set.init() as i64,
        DEVICE_QUIT => {
            set.quit();
            0
        }
        DEVICE_OPEN => set.open(arg as u32) as i64,
        DEVICE_CLOSE => {
            set.close(pad);
            0
        }
        DEVICE_IS_ATTACHED => set.is_attached(pad) as i64,
        DEVICE_CHANGED => set.devices_changed() as i64,
        DEVICE_UPDATE => 0,
        DEVICE_BUTTON => set.button(pad, arg) as i64,
        DEVICE_AXIS => set.axis(pad, arg) as i64,
        DEVICE_KIND => set.kind(pad) as i64,
        DEVICE_LABEL => set.label(pad, arg) as i64,
        DEVICE_SET_PLAYER_INDEX => {
            set.set_player_index(pad, arg);
            0
        }
        DEVICE_VENDOR_PRODUCT => set.vendor_product(pad) as i64,
        DEVICE_RUMBLE => {
            set.rumble(pad, (arg as u32 >> 16) as u16, arg as u16);
            0
        }
        _ => fail(status::BAD_ARGUMENT, "no such device call") as i64,
    }
}

pub const DEVICE_NAME: u32 = 0;
pub const DEVICE_GUID: u32 = 1;
pub const DEVICE_PATH: u32 = 2;

/// An opened pad's name, GUID or path as the set reports it; ABSENT for none. Safety: `set` live; `out` valid for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sim_set_text(set: *const SimSet, op: u32, handle: u64, out: *mut u8, cap: usize) -> i64 {
    let mut set = lock_set(get!(set));
    let pad = handle as devices::Handle;
    let value = match op {
        DEVICE_NAME => set.name(pad),
        DEVICE_GUID => Some(set.guid(pad)),
        DEVICE_PATH => set.path(pad),
        _ => return fail(status::BAD_ARGUMENT, "no such text") as i64,
    };
    unsafe { put_text(value, out, cap) }
}
