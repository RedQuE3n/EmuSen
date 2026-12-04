//! Integration tests for `Screens` QObject transitions, including `Screens::closed()` from `Pause`.

use cxx_qt_lib::QString;
use emusen_qt_models::screens::qobject::Screens;
use std::pin::Pin;
use std::time::{Duration, Instant};

fn wait_shown(scene: &mut emusen_qt_test::Scene<'_>, expected: &str) {
    let until = Instant::now() + Duration::from_secs(3);
    while scene.property("screens", "shown") != expected {
        assert!(Instant::now() < until, "expected Screens.shown == {expected}, got {}", scene.property("screens", "shown"));
        scene.wait(10);
    }
}

#[test]
fn screens_closed_leaves_pause_even_when_game_running_is_already_false() {
    let dir = std::env::temp_dir().join(format!("emusen-screens-closed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let qml = dir.join("ScreensScene.qml");
    std::fs::write(
        &qml,
        "import QtQuick\nimport EmuSen.Models\nWindow {\n    id: root\n    objectName: \"scene\"\n    Screens {\n        id: screens\n        objectName: \"screens\"\n        bigScreen: true\n        eclipse: true\n        themed: false\n        gameRunning: false\n    }\n}\n",
    )
    .unwrap();
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(&format!("file://{}", qml.display()), 320, 240);
    let ptr = scene.object("screens") as *mut Screens;
    assert!(!ptr.is_null());

    // Enter Grid("psx") -> Play -> Pause while `gameRunning` stays false, then `closed()` returns to Grid("psx").
    unsafe { Pin::new_unchecked(&mut *ptr) }.place(0);
    wait_shown(&mut scene, "Consoles");
    unsafe { Pin::new_unchecked(&mut *ptr) }.open(&QString::from("psx"));
    wait_shown(&mut scene, "Grid");
    assert_eq!(scene.property("screens", "key"), "psx");
    unsafe { Pin::new_unchecked(&mut *ptr) }.play();
    wait_shown(&mut scene, "Game");
    unsafe { Pin::new_unchecked(&mut *ptr) }.menu();
    wait_shown(&mut scene, "Pause");
    assert_eq!(scene.property("screens", "gameRunning"), "false");

    unsafe { Pin::new_unchecked(&mut *ptr) }.closed();
    wait_shown(&mut scene, "Grid");
    assert_eq!(scene.property("screens", "key"), "psx", "Quit Game from Pause returns to launch Grid key");

    // Calling `closed()` again alongside `gameRunning` turning false is idempotent and returns to Home.
    unsafe { Pin::new_unchecked(&mut *ptr) }.back();
    wait_shown(&mut scene, "Consoles");
    unsafe { Pin::new_unchecked(&mut *ptr) }.back();
    wait_shown(&mut scene, "Home");
    assert!(scene.set_property("screens", "gameRunning", "true"));
    wait_shown(&mut scene, "Game");
    unsafe { Pin::new_unchecked(&mut *ptr) }.menu();
    wait_shown(&mut scene, "Pause");
    assert!(scene.set_property("screens", "gameRunning", "false"));
    unsafe { Pin::new_unchecked(&mut *ptr) }.closed();
    wait_shown(&mut scene, "Home");

    let _ = std::fs::remove_dir_all(&dir);
}
