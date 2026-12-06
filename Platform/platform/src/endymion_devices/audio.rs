//! Game audio player and UI sound-effect C ABI exports over SDL audio.

use super::sdl;
use crate::endymion::{Rate, hand_over, take};
use crate::{fail, put, required, status, text};
use emusen_endymion::audio::{self, AudioPlayer, UiSounds};
use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard};

pub struct Audio {
    player: Mutex<AudioPlayer>,
}

fn audio(h: &Audio) -> MutexGuard<'_, AudioPlayer> {
    h.player.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Opens SDL's audio and the system's default device at `sample_rate`, steering `rate`, which the host keeps and lends to each submit. Safety: `rate` from `emusen_endymion_rate_new`, live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_audio_new(rate: *mut Rate, sample_rate: i32, target_latency_ms: i32, buffer_frames: i32) -> *mut Audio {
    let Some(rate) = (unsafe { rate.as_ref() }) else {
        fail(status::NULL, "no rate control");
        return std::ptr::null_mut();
    };
    match sdl() {
        Ok(sdl) => Box::into_raw(Box::new(Audio { player: Mutex::new(AudioPlayer::new(sdl, &mut rate.lock().value, sample_rate, target_latency_ms, buffer_frames)) })),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Frees the handle; a player not disposed first keeps its device open, as a C# player never disposed did. Safety: `h` from `emusen_endymion_audio_new`, not freed, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_audio_free(h: *mut Audio) -> i32 {
    if !h.is_null() {
        unsafe { Box::from_raw(h) }.player.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner()).abandon();
    }
    0
}

/// Closes the device and SDL's audio; again closes nothing more, but lets go of SDL's audio again, as the C#'s `Dispose` does. Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_audio_dispose(h: *mut Audio) -> i32 {
    audio(get!(h)).dispose();
    0
}

/// Samples to the device through `rate`; a null `samples` is the C#'s null, and does nothing. Safety: `h` and `rate` live; `samples` valid for `len` samples, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_audio_submit(h: *mut Audio, rate: *mut Rate, samples: *const i16, len: usize, sample_rate: i32) -> i32 {
    let (Some(handle), Some(rate)) = (unsafe { h.as_ref() }, unsafe { rate.as_ref() }) else {
        return fail(status::NULL, "no handle");
    };
    let samples = if samples.is_null() { None } else if len == 0 { Some(&[][..]) } else { Some(unsafe { std::slice::from_raw_parts(samples, len) }) };
    // The player's lock, then the rate control's: the one order in which the two are ever held together.
    let mut player = audio(handle);
    match player.submit(&mut rate.lock().value, samples, sample_rate) {
        Ok(()) => 0,
        Err(error) => fail(status::BAD_ARGUMENT, error.words()),
    }
}

pub const AUDIO_QUEUED_FRAMES: u32 = 0;
pub const AUDIO_AVAILABLE: u32 = 1;
pub const AUDIO_SAMPLE_RATE: u32 = 2;

/// Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_audio_get(h: *const Audio, which: u32) -> i64 {
    let player = audio(get!(h));
    match which {
        AUDIO_QUEUED_FRAMES => player.queued_frames() as i64,
        AUDIO_AVAILABLE => player.is_available() as i64,
        AUDIO_SAMPLE_RATE => player.sample_rate() as i64,
        _ => fail(status::BAD_ARGUMENT, "no such number") as i64,
    }
}

/// SDL's playback devices, each name followed by a NUL, in SDL's order; empty where SDL's audio does not start. Safety: `out` valid for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_audio_device_list(out: *mut u8, cap: usize) -> i64 {
    let sdl = match sdl() {
        Ok(sdl) => sdl,
        Err(status) => return status as i64,
    };
    let mut names = Vec::new();
    for (_, name) in audio::playback_devices(&sdl) {
        names.extend_from_slice(name.as_bytes());
        names.push(0);
    }
    unsafe { put(&names, out, cap) }
}

/// The device the player plays on, by a name the list gave; null or empty is the system default. ABSENT where no device has the name: the system default plays, and the words say so. Safety: `h` and `rate` live; `name` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_audio_device_set(h: *mut Audio, rate: *mut Rate, name: *const u8, len: usize) -> i32 {
    let (Some(handle), Some(rate)) = (unsafe { h.as_ref() }, unsafe { rate.as_ref() }) else {
        return fail(status::NULL, "no handle");
    };
    let name = match unsafe { text(name, len) } {
        Ok(name) => name,
        Err(status) => return status,
    };
    let mut player = audio(handle);
    if player.set_device(&mut rate.lock().value, name) {
        0
    } else {
        fail(status::ABSENT, format!("No sound output is named \"{}\"; the system default plays instead.", name.unwrap_or_default()))
    }
}

/// Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_audio_set_volume(h: *mut Audio, volume: f32) -> i32 {
    audio(get!(h)).set_volume(volume);
    0
}

/// Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_audio_volume(h: *const Audio) -> f32 {
    unsafe { h.as_ref() }.map_or(f32::NAN, |handle| audio(handle).volume())
}

// The interface's sounds.

pub struct Ui {
    sounds: UiSounds,
}

#[unsafe(no_mangle)]
pub extern "C" fn emusen_endymion_ui_new() -> *mut Ui {
    match sdl() {
        Ok(sdl) => Box::into_raw(Box::new(Ui { sounds: UiSounds::new(sdl) })),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Frees the handle; a player not disposed first keeps its stream, as a C# player never disposed did. Safety: `h` from `emusen_endymion_ui_new`, not freed, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_free(h: *mut Ui) -> i32 {
    if !h.is_null() {
        unsafe { Box::from_raw(h) }.sounds.abandon();
    }
    0
}

/// Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_dispose(h: *mut Ui) -> i32 {
    match unsafe { h.as_mut() } {
        Some(ui) => {
            ui.sounds.dispose();
            0
        }
        None => fail(status::NULL, "no handle"),
    }
}

pub const UI_PLAY: u32 = 0;
pub const UI_PRELOAD: u32 = 1;

/// Plays, or only decodes and keeps, the sound a path or a remembered name gives. Safety: `h` live; `key` valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_sound(h: *mut Ui, which: u32, key: *const u8, len: usize) -> i32 {
    let Some(ui) = (unsafe { h.as_mut() }) else { return fail(status::NULL, "no handle") };
    let key = match unsafe { required(key, len) } {
        Ok(key) => key,
        Err(status) => return status,
    };
    match which {
        UI_PLAY => ui.sounds.play(key),
        UI_PRELOAD => ui.sounds.preload(key),
        _ => return fail(status::BAD_ARGUMENT, "no such use of a sound"),
    }
    0
}

/// Keeps samples already in the interface's format under a name. Safety: `h` live; `key` valid for `len` bytes; `samples` for `samples_len`, or null when it is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_remember(h: *mut Ui, key: *const u8, len: usize, samples: *const u8, samples_len: usize) -> i32 {
    let Some(ui) = (unsafe { h.as_mut() }) else { return fail(status::NULL, "no handle") };
    let key = match unsafe { required(key, len) } {
        Ok(key) => key,
        Err(status) => return status,
    };
    let bytes = if samples.is_null() || samples_len == 0 { Vec::new() } else { unsafe { std::slice::from_raw_parts(samples, samples_len) }.to_vec() };
    ui.sounds.remember(key, bytes);
    0
}

/// The device the interface's sounds play on, by a name the device list gave; null or empty is the system default. ABSENT where no device has the name: the system default plays (interface 34). Safety: `h` live; `name` valid for `len` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_set_device(h: *mut Ui, name: *const u8, len: usize) -> i32 {
    let Some(ui) = (unsafe { h.as_mut() }) else { return fail(status::NULL, "no handle") };
    let name = match unsafe { text(name, len) } {
        Ok(name) => name,
        Err(status) => return status,
    };
    if ui.sounds.set_device(name) {
        0
    } else {
        fail(status::ABSENT, format!("No sound output is named \"{}\"; the system default plays the interface's sounds instead.", name.unwrap_or_default()))
    }
}

pub const UI_IS_OPEN: u32 = 0;
pub const UI_QUEUED: u32 = 1;

/// Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_get(h: *const Ui, which: u32) -> i64 {
    let ui = get!(h);
    match which {
        UI_IS_OPEN => ui.sounds.is_open() as i64,
        UI_QUEUED => ui.sounds.queued() as i64,
        _ => fail(status::BAD_ARGUMENT, "no such number") as i64,
    }
}

/// Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_set_volume(h: *mut Ui, volume: f32) -> i32 {
    match unsafe { h.as_mut() } {
        Some(ui) => {
            ui.sounds.set_volume(volume);
            0
        }
        None => fail(status::NULL, "no handle"),
    }
}

/// Safety: `h` live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_volume(h: *const Ui) -> f32 {
    unsafe { h.as_ref() }.map_or(f32::NAN, |ui| ui.sounds.volume())
}

thread_local! {
    static DECODED: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// A WAV file in the interface's format: ABSENT when SDL cannot read it, else its length, the bytes copied when they fit and otherwise kept on this thread for `emusen_endymion_ui_decode_take`. Safety: `path` valid for `len` bytes; `out` for `cap`, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_decode(path: *const u8, len: usize, out: *mut u8, cap: usize) -> i64 {
    let path = match unsafe { required(path, len) } {
        Ok(path) => path,
        Err(status) => return status as i64,
    };
    let sdl = match sdl() {
        Ok(sdl) => sdl,
        Err(status) => return status as i64,
    };
    match audio::decode(&sdl, path) {
        Some(bytes) => DECODED.with_borrow_mut(|pending| unsafe { hand_over(pending, bytes, out, cap) }),
        None => status::ABSENT as i64,
    }
}

/// Safety: `out` valid for `cap` bytes, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn emusen_endymion_ui_decode_take(out: *mut u8, cap: usize) -> i64 {
    DECODED.with_borrow_mut(|pending| unsafe { take(pending, out, cap) })
}
