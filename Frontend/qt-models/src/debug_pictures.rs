//! Debug graphics buffers served by address (`image://debug/<serial>/<kind>`) via `QQuickImageProvider`.

use crate::pictures::{self, rgba_to_qimage, unpack_rgba, Shown};
use cxx_qt_lib::{QImage, QString};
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
        fn debug_serve(object: &QObject, name: &QString, source: Box<DebugImageSource>) -> bool;

        #[cxx_name = "debugWatchPeer"]
        fn watch_peer(owner: &QObject, target: &QObject, is_session: bool);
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
        _ => what.strip_prefix("gfx/").and_then(|v| unpack_rgba(svc.gfx_view(sid, v).ok()??)),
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
        Some((rgba, width, height)) => rgba_to_qimage(rgba, width, height),
        None => QImage::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpack_and_qimage_reject_overflow_and_short_buffers() {
        assert!(unpack_rgba(vec![0, 0, 0, 0, 1, 0, 0, 0]).is_none());
        let mut huge_w = (i32::MAX / 4 + 1).to_le_bytes().to_vec();
        huge_w.extend_from_slice(&1i32.to_le_bytes());
        huge_w.extend_from_slice(&[0u8; 64]);
        assert!(unpack_rgba(huge_w).is_none());
        assert!(rgba_to_qimage(vec![0u8; 4], 2, 2).is_null());
        assert!(rgba_to_qimage(vec![0u8; 16], i32::MAX / 4 + 1, 1).is_null());
        assert!(!rgba_to_qimage(vec![255u8; 16], 2, 2).is_null());
    }
}
