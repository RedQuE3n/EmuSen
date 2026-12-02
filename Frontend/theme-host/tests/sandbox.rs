//! The sandbox of EmuSen_Qt.md §3.5 on stub themes: what a theme may reach, what it may not, the words when it may not, and the
//! engine each theme gets, destroyed when the next is made. Offscreen, the software backend; no request leaves the process.

use emusen_qt_test::{Harness, Scene};

extern crate emusen_qt_models;
extern crate emusen_theme_host;

const SCENE: &str = concat!("file://", env!("CARGO_MANIFEST_DIR"), "/tests/qml/Host.qml");
const THEMES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/themes");

fn load(scene: &mut Scene<'_>, theme: &str) {
    let folder = if theme.is_empty() { String::new() } else { format!("{THEMES}/{theme}") };
    assert!(scene.set_property("host", "folder", &folder), "the host takes a folder");
    scene.wait(100);
}

/// Waits for a picture to finish loading, either way, and gives its status.
fn picture(scene: &mut Scene<'_>, name: &str) -> String {
    let mut waited = 0;
    while waited < 3000 && scene.property(name, "status") == "Loading" {
        scene.wait(20);
        waited += 20;
    }
    scene.property(name, "status")
}

#[test]
fn qt_3_5_a_theme_reaches_its_folder_and_nothing_else() {
    let mut harness = Harness::new();
    let mut scene = harness.load(SCENE, 640, 400);

    // A stub theme of plain QtQuick screens loads, fills its slot, and reads a picture from its own folder.
    load(&mut scene, "stub");
    assert_eq!(scene.property("host", "ready"), "true", "{}", scene.property("host", "warnings"));
    assert_eq!(scene.property("scene", "placed"), "true", "{}", scene.property("host", "warnings"));
    assert_eq!(scene.property("stubHome", "width"), "640", "the screen fills its slot");
    assert_eq!(picture(&mut scene, "stubPicture"), "Ready", "a picture in the theme's folder loads");
    assert_eq!(scene.property("host", "warnings"), "", "a theme that keeps the rules is quiet");
    assert_eq!(scene.property("host", "liveEngines"), "1");
    assert_eq!(scene.property("scene", "desktopFace"), "false", "a schema 1 theme has no desktop face");

    // A schema 2 theme resolves both Big Picture and Desktop screens inside the same sandbox.
    load(&mut scene, "dual");
    assert_eq!(scene.property("host", "ready"), "true", "{}", scene.property("host", "warnings"));
    assert_eq!(scene.property("scene", "placed"), "true", "{}", scene.property("host", "warnings"));
    assert_eq!(scene.property("scene", "desktopPlaced"), "true", "{}", scene.property("host", "warnings"));
    assert_eq!(scene.property("scene", "desktopFace"), "true");
    assert_eq!(scene.property("scene", "providesDesktopLibrary"), "true");
    assert_eq!(scene.property("scene", "providesDesktopTable"), "false");
    assert_eq!(scene.property("dualDesktopLibrary", "width"), "640", "the desktop screen fills its slot");
    assert_eq!(scene.property("host", "warnings"), "", "{}", scene.property("host", "warnings"));
    assert_eq!(scene.property("host", "liveEngines"), "1", "both faces share one engine");

    // Importing the program's own models is refused before the screen compiles, with words naming the module and the file.
    load(&mut scene, "models");
    let words = scene.property("host", "warnings");
    assert_eq!(scene.property("scene", "placed"), "false");
    assert_eq!(scene.property("host", "failed"), "true");
    assert!(words.contains("screens/Home.qml:2 imports EmuSen.Models, which a theme may not import"), "{words}");
    assert_eq!(scene.property("host", "liveEngines"), "1", "the stub's engine went when this one came");

    // A remote picture is refused by the interceptor and by the network, and fails with a diagnostic.
    load(&mut scene, "remote");
    assert_eq!(scene.property("scene", "placed"), "true");
    assert_eq!(picture(&mut scene, "remotePicture"), "Error", "a remote picture fails");
    let words = scene.property("host", "warnings");
    assert!(words.contains("http://example.invalid/cover.png: a theme reaches no network"), "{words}");

    // A file outside the folder and the cover store is refused.
    load(&mut scene, "outside");
    assert_eq!(picture(&mut scene, "outsidePicture"), "Error", "a file outside the folder fails");
    let words = scene.property("host", "warnings");
    assert!(words.contains("file:///etc/hostname is outside the theme's folder and the cover store"), "{words}");

    // An inline component cannot reach the program's models either: the module does not resolve in a theme's engine.
    load(&mut scene, "inline");
    let words = scene.property("host", "warnings");
    assert_eq!(scene.property("inlineHome", "made"), "", "the inline component was not made");
    assert!(words.contains("EmuSen.Models is a module no theme may use"), "{words}");

    // A theme for a newer API is refused with words naming both versions, and no engine is made for it.
    load(&mut scene, "newer");
    let words = scene.property("host", "warnings");
    assert_eq!((scene.property("host", "ready").as_str(), scene.property("host", "failed").as_str()), ("false", "true"));
    let (major, minor) = emusen_theme_manifest::API;
    assert!(words.contains(&format!("written for EmuSen.Theme 2.0; this build has {major}.{minor}")), "{words}");
    assert_eq!(scene.property("host", "liveEngines"), "0");

    // Switching twice leaves one engine alive, and none once no theme is chosen.
    load(&mut scene, "stub");
    load(&mut scene, "remote");
    load(&mut scene, "stub");
    assert_eq!(scene.property("host", "liveEngines"), "1", "switching leaks no engine");
    load(&mut scene, "");
    assert_eq!(scene.property("host", "liveEngines"), "0");
    assert_eq!(scene.property("host", "ready"), "false");
}

#[test]
fn fe_p0_03_thumb_registry_accepts_only_images_and_reuses_ids() {
    let dir = std::env::temp_dir().join(format!("emusen-thumb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let img = dir.join("slot #1.png");
    let txt = dir.join("note.txt");
    std::fs::write(&img, b"\x89PNG\r\n\x1a\n").unwrap();
    std::fs::write(&txt, b"plain").unwrap();

    let handle = emusen_theme_host::sandbox::ThumbHandle::default();
    let first = handle.allow(&img).expect("png approved");
    let second = handle.allow(&img).expect("reuses prior id");
    assert_eq!(first, second);
    assert!(first.starts_with("image://thumb/"));
    let id = first.trim_start_matches("image://thumb/");
    assert!(handle.resolve(id).is_some());
    assert!(handle.allow(&txt).is_none(), "non-image extensions are rejected");
    std::fs::write(&img, b"\x89PNG\r\n\x1a\nupdated").unwrap();
    let rotated = handle.allow(&img).expect("overwritten png receives fresh id");
    assert_ne!(rotated, first);
    let canonical = img.canonicalize().unwrap();
    assert_eq!(handle.resolve(rotated.trim_start_matches("image://thumb/")), Some(canonical.clone()));
    assert_eq!(handle.resolve(id), Some(canonical), "rotated thumbnail keeps prior id resolvable for in-flight loads");
    assert!(handle.resolve("999").is_none(), "unregistered ids remain refused");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn qt_3_5_thumbs_survive_same_folder_cover_store_reload_and_clear_on_theme_change() {
    let dir = std::env::temp_dir().join(format!("emusen-host-thumbs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let first_png = dir.join("first.png");
    let second_png = dir.join("second.png");
    std::fs::write(&first_png, b"\x89PNG\r\n\x1a\n1").unwrap();
    std::fs::write(&second_png, b"\x89PNG\r\n\x1a\n2").unwrap();

    let mut harness = Harness::new();
    let mut scene = harness.load(SCENE, 640, 400);
    load(&mut scene, "stub");
    let host_ptr = scene.object("host") as *const emusen_theme_host::host::qobject::ThemeHost;
    assert!(!host_ptr.is_null());
    let first_str = first_png.to_string_lossy().into_owned();
    let second_str = second_png.to_string_lossy().into_owned();

    // Same-folder coverStores reload preserves registered thumb ids instead of dropping in-flight image://thumb URLs.
    let id1 = unsafe { (*host_ptr).allow_thumb(&first_str) };
    let id2 = unsafe { (*host_ptr).allow_thumb(&second_str) };
    assert_eq!(id1, "image://thumb/1");
    assert_eq!(id2, "image://thumb/2");
    assert!(scene.set_property("host", "coverStores", &dir.join("other-store").display().to_string()));
    scene.wait(100);
    assert_eq!(unsafe { (*host_ptr).allow_thumb(&first_str) }, "image://thumb/1");
    assert_eq!(unsafe { (*host_ptr).allow_thumb(&second_str) }, "image://thumb/2");

    // Switching themes clears the thumb registry so the previous theme's approvals do not leak across themes.
    load(&mut scene, "dual");
    let after_switch = unsafe { (*host_ptr).allow_thumb(&second_str) };
    assert_eq!(after_switch, "image://thumb/1");

    // Clearing folder also resets the thumb registry.
    load(&mut scene, "");
    assert_eq!(unsafe { (*host_ptr).allow_thumb(&first_str) }, "image://thumb/1");
    let _ = std::fs::remove_dir_all(&dir);
}
