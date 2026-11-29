//! How the program's window is first shown, as the start chose (`start::FULL_SCREEN`; EmuSen_Qt.md §7.7.H7).
//! `QWindow::showFullScreen` sets the full-screen state and then shows the window, so a Wayland compositor is asked for it
//! (xdg_toplevel `set_fullscreen`) before the first frame; what the compositor gives is read back as `visibility`.

use emusen_qt_play::window::ffi::QQuickWindow;
use std::pin::Pin;

/// Returns true when Qt HiDPI scaling should be disabled on Linux Wayland or Gamescope so NormalizedCanvas owns scaling.
pub fn should_disable_hidpi(linux: bool, wayland_display: Option<&str>, session_type: Option<&str>, desktop: Option<&str>, gamescope_display: Option<&str>) -> bool {
    if !linux {
        return false;
    }
    wayland_display.is_some_and(|v| !v.is_empty())
        || session_type.is_some_and(|v| v.eq_ignore_ascii_case("wayland"))
        || desktop.is_some_and(|d| d.split(':').any(|name| name.eq_ignore_ascii_case("gamescope")))
        || gamescope_display.is_some_and(|v| !v.is_empty())
}

/// Disables Qt HiDPI scaling when unset on Linux Wayland or Gamescope so nested and fractional displays never clip.
pub fn apply_hidpi_guard() {
    let wayland = std::env::var("WAYLAND_DISPLAY").ok();
    let session = std::env::var("XDG_SESSION_TYPE").ok();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
    let gamescope = std::env::var("GAMESCOPE_WAYLAND_DISPLAY").ok();
    if !should_disable_hidpi(cfg!(target_os = "linux"), wayland.as_deref(), session.as_deref(), desktop.as_deref(), gamescope.as_deref()) {
        return;
    }
    if std::env::var_os("QT_ENABLE_HIGHDPI_SCALING").is_none() {
        std::env::set_var("QT_ENABLE_HIGHDPI_SCALING", "0");
    }
    if std::env::var_os("QT_AUTO_SCREEN_SCALE_FACTOR").is_none() {
        std::env::set_var("QT_AUTO_SCREEN_SCALE_FACTOR", "0");
    }
}

/// Shows the program's window: full screen, else in a window.
pub fn show(window: Pin<&mut QQuickWindow>, full_screen: bool) {
    if full_screen {
        window.show_full_screen();
    } else {
        window.show();
    }
}

#[cfg(test)]
mod tests {
    use super::should_disable_hidpi;

    #[test]
    fn hidpi_guard_activates_on_linux_wayland_and_gamescope() {
        assert!(should_disable_hidpi(true, Some("wayland-0"), None, None, None));
        assert!(should_disable_hidpi(true, None, Some("wayland"), None, None));
        assert!(should_disable_hidpi(true, None, None, Some("gamescope"), None));
        assert!(should_disable_hidpi(true, None, None, None, Some("gamescope-0")));
        assert!(!should_disable_hidpi(true, Some(""), Some("x11"), Some("KDE"), Some("")));
        assert!(!should_disable_hidpi(false, Some("wayland-0"), Some("wayland"), Some("gamescope"), Some("gamescope-0")));
    }
}
