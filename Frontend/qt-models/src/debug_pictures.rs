//! Debug graphics buffers served by address (`image://debug/<serial>/<kind>`) via `QQuickImageProvider`.

use crate::pictures::{self, Shown};
use cxx_qt_lib::{QImage, QImageFormat, QString};
use emusen_crystal_client::service_flags::READ_ONLY;
use emusen_crystal_client::shapes::SessionId;
use emusen_crystal_client::Runtime;
use std::collections::HashMap;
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
        include!("debug_pictures.h");

        #[cxx_name = "debugPicturesServe"]
        fn serve(object: &QObject, name: &QString, source: Box<DebugImageSource>) -> bool;
    }

    extern "Rust" {
        type DebugImageSource;

        #[cxx_name = "debugImageOf"]
        fn debug_image_of(source: &DebugImageSource, id: &QString) -> QImage;
    }
}

/// The QML image provider name: `image://debug/<serial>/<kind>`.
pub const NAME: &str = "debug";

/// Shared decoded debug buffers keyed by kind (`tile_atlas`, `tilemap`, `sprites`, `vram`, etc.).
pub type Buffers = Arc<Mutex<HashMap<String, (Vec<u8>, i32, i32)>>>;

/// Provider backing state shared between `DebugWorkbenchModel` and `DebugPictures`.
pub struct DebugImageSource {
    shown: Shown,
    buffers: Buffers,
}

impl DebugImageSource {
    pub fn new(shown: Shown, buffers: Buffers) -> Box<DebugImageSource> {
        Box::new(DebugImageSource { shown, buffers })
    }
}

/// Unpacks `[w_le, h_le, rgba...]` returned by `tile_sheet` / `palette_swatch`.
pub fn unpack_rgba(mut packed: Vec<u8>) -> Option<(Vec<u8>, i32, i32)> {
    let word = |at: usize| packed.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as i32);
    let (width, height) = (word(0)?, word(4)?);
    if width <= 0 || height <= 0 || packed.len() < 8 + (width as usize) * (height as usize) * 4 {
        return None;
    }
    packed.drain(..8);
    packed.truncate((width as usize) * (height as usize) * 4);
    Some((packed, width, height))
}

/// Resolves a debug picture by `<kind>` from cached buffers or live `SessionService` calls.
pub fn debug_picture(buffers: &Buffers, runtime: Option<&Runtime>, session: Option<SessionId>, what: &str) -> Option<(Vec<u8>, i32, i32)> {
    if let Some(hit) = buffers.lock().unwrap_or_else(PoisonError::into_inner).get(what).cloned() {
        return Some(hit);
    }
    let (rt, sid) = (runtime?, session?);
    let svc = rt.session_service(sid, READ_ONLY).ok()?;
    match what {
        "tile_sheet" => unpack_rgba(svc.tile_sheet(sid).ok()??),
        "palette_swatch" => unpack_rgba(svc.palette_swatch(sid).ok()??),
        "frame" => pictures::picture(rt, sid, "now"),
        _ => None,
    }
}

fn debug_image_of(source: &DebugImageSource, id: &QString) -> QImage {
    let id_str = id.to_string();
    let what = id_str.split_once('/').map_or(id_str.as_str(), |(_, rest)| rest);
    let session = source.shown.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let (rt, sid) = match session {
        Some((r, s)) => (Some(r), Some(s)),
        None => (None, None),
    };
    match debug_picture(&source.buffers, rt.as_ref(), sid, what) {
        // SAFETY: bytes are width * height * 4 RGBA8888 rows owned by QImage after transfer.
        Some((rgba, width, height)) => unsafe { QImage::from_raw_bytes(rgba, width, height, QImageFormat::Format_RGBA8888) },
        None => QImage::default(),
    }
}
