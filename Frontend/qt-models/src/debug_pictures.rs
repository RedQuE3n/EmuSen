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

/// Sprite atlas cell dimensions and column count used for per-sprite thumbnail slicing.
pub const SPRITE_CELL_SIZE: i32 = 16;
pub const SPRITE_ATLAS_COLS: i32 = 16;

fn slice_sprite_cell(atlas: &[u8], atlas_w: i32, atlas_h: i32, index: usize) -> Option<(Vec<u8>, i32, i32)> {
    if atlas_w < SPRITE_CELL_SIZE || atlas_h < SPRITE_CELL_SIZE {
        return None;
    }
    let cols = (atlas_w / SPRITE_CELL_SIZE).max(1) as usize;
    let rows = (atlas_h / SPRITE_CELL_SIZE).max(1) as usize;
    let cx = index % cols;
    let cy = index / cols;
    if cy >= rows {
        return None;
    }
    let cell = SPRITE_CELL_SIZE as usize;
    let mut out = vec![0u8; cell * cell * 4];
    let stride = atlas_w as usize * 4;
    let src_x = cx * cell * 4;
    let src_y = cy * cell;
    for y in 0..cell {
        let src_off = (src_y + y) * stride + src_x;
        let dst_off = y * cell * 4;
        if src_off + cell * 4 > atlas.len() {
            return None;
        }
        out[dst_off..dst_off + cell * 4].copy_from_slice(&atlas[src_off..src_off + cell * 4]);
    }
    Some((out, SPRITE_CELL_SIZE, SPRITE_CELL_SIZE))
}

/// Resolves a debug picture by `<kind>` from cached buffers or live `SessionService` calls.
pub fn debug_picture(buffers: &Buffers, runtime: Option<&Runtime>, session: Option<SessionId>, what: &str) -> Option<(Vec<u8>, i32, i32)> {
    {
        let guard = buffers.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(hit) = guard.get(what) {
            return Some(hit.clone());
        }
        if let Some(idx_str) = what.strip_prefix("sprite/") {
            if let (Ok(idx), Some((rgba, w, h))) = (idx_str.parse::<usize>(), guard.get("sprite_atlas")) {
                return slice_sprite_cell(rgba, *w, *h, idx);
            }
        }
    }
    let (rt, sid) = (runtime?, session?);
    let svc = rt.session_service(sid, READ_ONLY).ok()?;
    match what {
        "tile_sheet" => unpack_rgba(svc.tile_sheet(sid).ok()??),
        "palette_swatch" => unpack_rgba(svc.palette_swatch(sid).ok()??),
        "frame" | "live_frame" => pictures::picture(rt, sid, "now"),
        "hw_events" => svc
            .has_hw_events_op()
            .then(|| svc.hw_events_canvas(sid, 0, None, true).ok())
            .flatten()
            .and_then(unpack_rgba),
        _ => {
            if let Some(rest) = what.strip_prefix("gfx_tilemap_") {
                let view = format!("tilemap:{rest}");
                svc.gfx_view(sid, &view).ok().flatten().and_then(unpack_rgba)
            } else {
                what.strip_prefix("gfx/").and_then(|v| unpack_rgba(svc.gfx_view(sid, v).ok()??))
            }
        }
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
