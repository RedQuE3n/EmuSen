//! `emusen-qt`: the Qt front end's window, Moonrise and then Home (EmuSen_Qt.md §7). `--platform-library PATH` names the
//! platform library; the player's settings are read through it, as Mistress reads them. The window adopts Serenity's
//! device before it is first shown, so a game's picture is drawn where it lies (§1.8); `EMUSEN_GPU_DEVICE` names a card.

use cxx_qt::casting::Upcast;
use cxx_qt::QObject;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQuickStyle, QString, QUrl, QVariant};
use emusen_platform_client::Platform;
use emusen_qt::{start, MAIN_URL};
use emusen_qt_play::host::Host;
use emusen_qt_play::window::ffi::{QGuiApplication as App, QQuickWindow};

/// The scene graph renders on Vulkan unless the environment names another backend (EmuSen_Qt.md §1.8, §9.2).
const RHI: &str = "vulkan";

fn main() {
    emusen_qt::window::apply_hidpi_guard();
    if std::env::var_os("QSG_RHI_BACKEND").is_none() {
        std::env::set_var("QSG_RHI_BACKEND", RHI);
    }
    std::env::set_var("QSG_RENDER_LOOP", "threaded");
    let args: Vec<String> = std::env::args().collect();
    let program = std::env::current_exe().unwrap_or_default();
    let library = start::platform_library(&args, std::env::var("EMUSEN_PLATFORM_LIBRARY").ok(), &program);
    let start = start::read(&library);
    let _ = emusen_platform_client::diag::init(0);
    let _diag_gui = emusen_platform_client::diag::ThreadGuard::register("qt-gui", emusen_platform_client::diag::ThreadRole::QtGui);
    let mut init_flags = emusen_platform_client::diag::window_flags::ACTIVE;
    if start.full_screen {
        init_flags |= emusen_platform_client::diag::window_flags::FULLSCREEN;
    }
    if start.big_screen {
        init_flags |= emusen_platform_client::diag::window_flags::BIG_SCREEN;
    }
    if start.splash {
        init_flags |= emusen_platform_client::diag::window_flags::SPLASH;
    }
    emusen_platform_client::diag::set_ui_state(0, 0, init_flags);
    QQuickStyle::set_fallback_style(&QString::from("Basic"));
    QQuickStyle::set_style(&QString::from("EmuSen"));
    let mut application = QGuiApplication::new();
    // Without a device the window still opens, and plays no game.
    let gpu = std::env::var("EMUSEN_GPU_DEVICE").ok();
    let presets = std::env::temp_dir().join("emusen-qt");
    let host = Platform::load(&library)
        .map_err(|e| e.to_string())
        .and_then(|platform| Host::new(&platform, &App::platform_name().to_string(), gpu.as_deref(), false, &presets))
        .inspect_err(|words| eprintln!("No game can be played: {words}"))
        .ok();
    #[cfg(feature = "gate-pad")]
    let gate_pad = emusen_qt::gate_pad::start();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        let mut initial = start::initial(&start);
        initial.insert(QString::from("splashMoonrise"), QVariant::from(&start::splash_moonrise_for(&library)));
        initial.insert(QString::from("fetchPacks"), QVariant::from(&true));
        #[cfg(feature = "gate-pad")]
        if let Some(id) = &gate_pad {
            initial.insert(QString::from("onlyPads"), QVariant::from(&QString::from(id)));
        }
        if let Some(host) = &host {
            initial.insert(QString::from("feed"), QVariant::from(&host.feed.address()));
        }
        engine.as_mut().set_initial_properties(&initial);
        let adopting = host.as_ref().map(Host::adoption);
        let full_screen = start.full_screen;
        engine
            .as_mut()
            .on_object_created(move |_, object, _| {
                let window = unsafe { QQuickWindow::from_base_ptr(object as *const QObject) } as *mut QQuickWindow;
                if window.is_null() {
                    return;
                }
                if let Some(adoption) = &adopting {
                    if let Err(words) = unsafe { adoption.adopt(window.cast()) } {
                        eprintln!("No game can be played: {words}");
                    }
                }
                emusen_qt::window::show(unsafe { std::pin::Pin::new_unchecked(&mut *window) }, full_screen);
            })
            .release();
        engine.load(&QUrl::from(MAIN_URL));
    }
    if let Some(application) = application.as_mut() {
        application.exec();
    }
    drop(engine);
    drop(host);
}
