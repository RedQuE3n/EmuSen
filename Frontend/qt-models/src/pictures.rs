//! The running session's pictures by address, for QML's `Image` (EmuSen_Qt.md §7.3): the reel's moments
//! (`<serial>/reel/<frame>`), the picture on show (`<serial>/now`) and a state slot's picture (`<serial>/file/<path>`),
//! read from the runtime when asked, on the thread that asks. A `QQuickImageProvider` serves them, C++ glue in
//! `cpp/session_pictures.cpp`, since cxx-qt subclasses no Qt class but a QObject's.

use cxx_qt_lib::{QImage, QImageFormat, QString};
use emusen_crystal_client::shapes::SessionId;
use emusen_crystal_client::Runtime;
use std::sync::{Arc, Mutex, PoisonError};

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qimage.h");
        type QImage = cxx_qt_lib::QImage;
        include!(<QtCore/QObject>);
        type QObject = cxx_qt::QObject;
        include!("session_pictures.h");

        /// `source` served under `name` by the QML engine that holds `object`; false where it is held by none.
        #[cxx_name = "sessionPicturesServe"]
        fn serve(object: &QObject, name: &QString, source: Box<PictureSource>) -> bool;

        /// A picture written as a PNG file, by Qt's image writer; false where it could not be.
        #[cxx_name = "savePicture"]
        fn save_png(image: &QImage, path: &QString) -> bool;
    }

    extern "Rust" {
        type PictureSource;

        #[cxx_name = "pictureOf"]
        fn picture_of(source: &PictureSource, id: &QString) -> QImage;
    }
}

/// The name the pictures are served under: `image://session/...`.
pub const NAME: &str = "session";

/// The session the pictures are read from, none while no game is open; shared with the model that opens it.
pub type Shown = Arc<Mutex<Option<(Runtime, SessionId)>>>;

/// State slot PNG paths keyed by slot number, shared with `SessionModel` to avoid bare filesystem URLs.
pub type Slots = Arc<Mutex<Vec<(u32, String)>>>;

/// What the provider reads from.
pub struct PictureSource {
    shown: Shown,
    slots: Slots,
}

impl PictureSource {
    pub fn new(shown: Shown, slots: Slots) -> Box<PictureSource> {
        Box::new(PictureSource { shown, slots })
    }
}

/// A picture by its address after the serial, as RGBA rows with its width and height.
pub fn picture(runtime: &Runtime, session: SessionId, what: &str) -> Option<(Vec<u8>, i32, i32)> {
    if let Some(frame) = what.strip_prefix("reel/") {
        let packed = runtime.rewind_picture(session, frame.parse().ok()?).ok()??;
        unpack_rgba(packed)
    } else if what == "now" {
        now(runtime, session)
    } else {
        None
    }
}

/// Validates RGBA dimensions and computes `width * height * 4` without integer overflow.
pub(crate) fn checked_rgba_len(width: i32, height: i32) -> Option<usize> {
    if width <= 0 || height <= 0 || width > i32::MAX / 4 {
        return None;
    }
    (width as usize).checked_mul(height as usize)?.checked_mul(4)
}

/// A packed picture `[w_le, h_le, rgba...]` verified against integer overflow and payload length.
pub(crate) fn unpack_rgba(mut packed: Vec<u8>) -> Option<(Vec<u8>, i32, i32)> {
    let word = |at: usize| packed.get(at..at + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (width, height) = (word(0)?, word(4)?);
    let expected = checked_rgba_len(width, height)?;
    let total = 8usize.checked_add(expected)?;
    if packed.len() < total {
        return None;
    }
    packed.drain(..8);
    packed.truncate(expected);
    Some((packed, width, height))
}

/// Transfers validated RGBA8888 bytes into a `QImage`, returning an empty image if bounds or length fail.
pub(crate) fn rgba_to_qimage(rgba: Vec<u8>, width: i32, height: i32) -> QImage {
    let Some(expected) = checked_rgba_len(width, height) else { return QImage::default() };
    if rgba.len() < expected {
        return QImage::default();
    }
    // SAFETY: `checked_rgba_len` verified positive dimensions, `stride <= i32::MAX`, and `rgba.len() >= width * height * 4`.
    unsafe { QImage::from_raw_bytes(rgba, width, height, QImageFormat::Format_RGBA8888) }
}

/// The picture on show, its repeated rows written out (Mistress's `CurrentPicture`); none where none is read back.
fn now(runtime: &Runtime, session: SessionId) -> Option<(Vec<u8>, i32, i32)> {
    let mut shown = runtime.session_info(session).ok()?.picture;
    let mut len = checked_rgba_len(shown.width, shown.height)?;
    let mut rgba = vec![0u8; len];
    let mut copied = runtime.picture_copy(session, &mut rgba).ok()?;
    if copied == 0 {
        return None;
    }
    if copied != rgba.len() {
        shown = runtime.session_info(session).ok()?.picture;
        len = checked_rgba_len(shown.width, shown.height)?;
        if copied < rgba.len() && copied == len {
            rgba.truncate(len);
        } else {
            rgba.resize(len, 0);
            copied = runtime.picture_copy(session, &mut rgba).ok()?;
            if copied != len {
                return None;
            }
        }
    }
    let (width, height, repeat) = (shown.width, shown.height, shown.row_repeat.max(1));
    if repeat == 1 {
        return Some((rgba, width, height));
    }
    let row = width as usize * 4;
    let tall: Vec<u8> = rgba.chunks_exact(row).flat_map(|r| std::iter::repeat_n(r, repeat as usize).flatten().copied()).collect();
    Some((tall, width, height.checked_mul(repeat)?))
}

/// The picture on show written to `path` as a PNG (Mistress's `WritePicture`); false where none is read back or written.
pub fn save_now(runtime: &Runtime, session: SessionId, path: &str) -> bool {
    let Some((rgba, width, height)) = now(runtime, session) else { return false };
    let image = rgba_to_qimage(rgba, width, height);
    !image.is_null() && ffi::save_png(&image, &QString::from(path))
}

fn picture_of(source: &PictureSource, id: &QString) -> QImage {
    let id = id.to_string();
    let what = id.split_once('/').map_or("", |(_, what)| what);
    if let Some(slot) = what.strip_prefix("slot/").and_then(|s| s.parse::<u32>().ok()) {
        let path = source.slots.lock().unwrap_or_else(PoisonError::into_inner).iter().find(|(n, _)| *n == slot).map(|(_, p)| p.clone());
        let Some(path) = path else { return QImage::default() };
        let bytes = std::fs::read(path).unwrap_or_default();
        return QImage::from_data(&bytes, None).unwrap_or_default();
    }
    let shown = source.shown.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Some((runtime, session)) = shown else { return QImage::default() };
    match picture(&runtime, session, what) {
        Some((rgba, width, height)) => rgba_to_qimage(rgba, width, height),
        None => QImage::default(),
    }
}
