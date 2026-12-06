//! Endymion device C ABI facade: SDL lending, simulated pads, gamepad manager, game audio, and UI sounds.

use crate::{fail, put, required, status};
use emusen_endymion::sdl::Sdl;
use std::ffi::c_void;
use std::sync::{Arc, OnceLock};

macro_rules! get {
    ($h:expr) => {
        match unsafe { $h.as_ref() } {
            Some(held) => held,
            None => return fail(status::NULL, "no handle").into(),
        }
    };
}

mod audio;
mod pads;
mod sim;
#[cfg(test)]
mod tests;

pub use audio::{
    AUDIO_AVAILABLE, AUDIO_QUEUED_FRAMES, AUDIO_SAMPLE_RATE, Audio, UI_IS_OPEN, UI_PLAY, UI_PRELOAD, UI_QUEUED, Ui,
    emusen_endymion_audio_device_list, emusen_endymion_audio_device_set, emusen_endymion_audio_dispose,
    emusen_endymion_audio_free, emusen_endymion_audio_get, emusen_endymion_audio_new,
    emusen_endymion_audio_set_volume, emusen_endymion_audio_submit, emusen_endymion_audio_volume,
    emusen_endymion_ui_decode, emusen_endymion_ui_decode_take, emusen_endymion_ui_dispose, emusen_endymion_ui_free,
    emusen_endymion_ui_get, emusen_endymion_ui_new, emusen_endymion_ui_remember, emusen_endymion_ui_set_device,
    emusen_endymion_ui_set_volume, emusen_endymion_ui_sound, emusen_endymion_ui_volume,
};
pub use pads::{
    AXIS_PAD, AXIS_RAW, DEVICES_SDL, DEVICES_SIMULATED, PADS_ANY_PRESSED, PADS_AXIS_VALUE, PADS_FAMILY,
    PADS_FRONTEND_COUNT, PADS_GUID, PADS_HELD, PADS_ID, PADS_IS_OPEN, PADS_KIND, PADS_LABEL, PADS_LAST_RESCAN,
    PADS_NAME, PADS_PATH, PADS_RAW_PRESSED, PADS_STARTED, PADS_VENDOR_PRODUCT, PadEventC, PadsHandle,
    SETTING_ANALOG_DEADZONE, SETTING_FIRST_ONLY, SETTING_LEFT_STICK_ANALOG, SETTING_STICK_AS_DPAD,
    SETTING_STICK_DEADZONE, emusen_endymion_pads_axis, emusen_endymion_pads_close_all, emusen_endymion_pads_free,
    emusen_endymion_pads_get, emusen_endymion_pads_new, emusen_endymion_pads_open, emusen_endymion_pads_poll,
    emusen_endymion_pads_pressed, emusen_endymion_pads_rescan_due, emusen_endymion_pads_rumble,
    emusen_endymion_pads_set_player_index, emusen_endymion_pads_set_setting, emusen_endymion_pads_setting,
    emusen_endymion_pads_show_only, emusen_endymion_pads_start, emusen_endymion_pads_take, emusen_endymion_pads_text,
    emusen_endymion_pads_update, emusen_endymion_pads_use,
};
pub use sim::{
    DEVICE_AXIS, DEVICE_BUTTON, DEVICE_CHANGED, DEVICE_CLOSE, DEVICE_GUID, DEVICE_INIT, DEVICE_IS_ATTACHED,
    DEVICE_KIND, DEVICE_LABEL, DEVICE_NAME, DEVICE_OPEN, DEVICE_PATH, DEVICE_QUIT, DEVICE_RUMBLE,
    DEVICE_SET_PLAYER_INDEX, DEVICE_UPDATE, DEVICE_VENDOR_PRODUCT, PAD_GUID, PAD_KIND, PAD_NAME, PAD_PATH,
    PAD_PLAYER_INDEX, PAD_RUMBLE, PAD_VENDOR_PRODUCT, SET_CLOSES, SET_FIRST, SET_INITIALIZED, SET_OPEN_HANDLES,
    SET_OPENS, SimPad, SimSet, emusen_endymion_sim_pad_axis, emusen_endymion_sim_pad_free,
    emusen_endymion_sim_pad_get, emusen_endymion_sim_pad_held, emusen_endymion_sim_pad_new,
    emusen_endymion_sim_pad_press, emusen_endymion_sim_pad_set, emusen_endymion_sim_pad_set_axis,
    emusen_endymion_sim_pad_set_text, emusen_endymion_sim_pad_text, emusen_endymion_sim_set_attached,
    emusen_endymion_sim_set_call, emusen_endymion_sim_set_connect, emusen_endymion_sim_set_disconnect,
    emusen_endymion_sim_set_free, emusen_endymion_sim_set_get, emusen_endymion_sim_set_new,
    emusen_endymion_sim_set_text,
};

static SDL: OnceLock<Arc<Sdl>> = OnceLock::new();

fn sdl() -> Result<Arc<Sdl>, i32> {
    SDL.get().cloned().ok_or_else(|| fail(status::NOT_SUPPORTED, "SDL3 has not been lent to the library"))
}

/// SDL3 as the host has it loaded, by its loader's handle; the first lent is kept, and the library never closes it. Safety: `handle` must be a live handle to SDL3 from the platform's loader, kept loaded for the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sdl_lend(handle: *mut c_void) -> i32 {
    if SDL.get().is_some() {
        return 0;
    }
    match unsafe { Sdl::lent(handle) } {
        Ok(lent) => {
            let _ = SDL.set(Arc::new(lent));
            0
        }
        Err(words) => fail(if handle.is_null() { status::NULL } else { status::NOT_SUPPORTED }, words),
    }
}

/// A hint as the lent SDL has it: how a test sees that both sides share one SDL. Safety: `name` valid for `len` bytes; `out` for `cap`, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_sdl_hint(name: *const u8, len: usize, out: *mut u8, cap: usize) -> i64 {
    let name = match unsafe { required(name, len) } {
        Ok(name) => name,
        Err(status) => return status as i64,
    };
    let sdl = match sdl() {
        Ok(sdl) => sdl,
        Err(status) => return status as i64,
    };
    match sdl.hint(name) {
        Some(value) => unsafe { put(value.as_bytes(), out, cap) },
        None => status::ABSENT as i64,
    }
}

/// An optional text out: ABSENT for none.
unsafe fn put_text(value: Option<String>, out: *mut u8, cap: usize) -> i64 {
    match value {
        Some(value) => unsafe { put(value.as_bytes(), out, cap) },
        None => status::ABSENT as i64,
    }
}
