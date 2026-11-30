//! The oracle of Eclipse 2.0's 3-column Memory Cards & Saves workbench (drawer, PS1 15-block map, saves list, transfer bay, mode/filter/format confirm), by pad and pointer.
#![allow(dead_code)]

use crate::common::wait_for;
use crate::eclipse_board::{boxes, read};
use crate::eclipse_pad::{focused, press};
use crate::eclipse_settings_oracle::{at, centre, pictures, press_crossing, settle, shown};
use emusen_client_fixture::{library, World};
use emusen_kit_core::input::PadControl;
use emusen_platform_client::galaxia::consts::MODEL_APP_SETTINGS;
use emusen_platform_client::Platform;
use emusen_qt::MAIN_URL;
use emusen_qt_models::themes;
use emusen_qt_test::harness::SIZES;
use emusen_qt_test::virtual_pad::{Sdl, VirtualPad};
use emusen_qt_test::Scene;

const WORLD_JSON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../qt-app/tests/eclipse/settings_cards_world.json");

fn saves_meta(scene: &mut Scene<'_>) -> serde_json::Value {
    serde_json::from_str(&scene.property("settingsModel", "savesBoard")).unwrap_or_else(|_| {
        // Read via activeCard/meta tree properties if savesBoard JSON is not directly exposed.
        serde_json::json!({})
    })
}

/// The program in a scripted PlayStation cards world, Eclipse on Settings -> Consoles -> PlayStation -> Memory cards (3-column workbench).
fn with_cards(tag: &str, f: impl FnOnce(&mut Scene<'_>, &Sdl, &VirtualPad)) {
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let world = World::new(tag);
    let mut psx = vec![0u8; 4096];
    psx[..8].copy_from_slice(b"PS-X EXE");
    std::fs::write(world.dir("Roms/psx").join("One.psexe"), &psx).unwrap();
    let platform = Platform::load(library()).unwrap();
    let mut stored = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    stored["RomDirectory"] = serde_json::json!(world.root.join("Roms").to_str().unwrap());
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &stored).unwrap();
    let power = world.power_supply().join("BAT0");
    std::fs::create_dir_all(&power).unwrap();
    for (key, value) in [("type", "Battery"), ("capacity", "82"), ("status", "Discharging")] {
        std::fs::write(power.join(key), format!("{value}\n")).unwrap();
    }
    let sdl = Sdl::open();
    let pad = sdl.attach("EmuSen Test Xbox Pad", 0x045e, 0x028e);
    let mut harness = emusen_qt_test::Harness::new();
    let mut scene = harness.load(MAIN_URL, 1280, 800);
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "onlyPads", &pad.id.to_string()));
    assert!(scene.set_property("settingsModel", "world", WORLD_JSON));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);
    scene.run_pad_clock();
    for _ in 0..40 {
        if focused(&mut scene) == "place.0" {
            break;
        }
        scene.wait(50);
    }
    for _ in 0..5 {
        press(&mut scene, &sdl, &pad, PadControl::Right);
    }
    press(&mut scene, &sdl, &pad, PadControl::South);
    wait_for(&mut scene, "screens", "shown", "Settings", 2000);
    assert!(scene.set_property("program", "theme", &themes::built_in_folder("eclipse")));
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    for _ in 0..40 {
        if scene.property("theme", "settings") == "true" {
            break;
        }
        scene.wait(50);
    }
    assert_eq!(scene.property("theme", "settings"), "true", "Eclipse draws Settings");
    for _ in 0..3 {
        press(&mut scene, &sdl, &pad, PadControl::RightShoulder);
        settle(&mut scene);
    }
    assert_eq!(at(&mut scene).1, "consoles", "RB reaches Consoles");
    press(&mut scene, &sdl, &pad, PadControl::South);
    settle(&mut scene);
    assert_eq!(at(&mut scene).1, "console:PlayStation");
    press(&mut scene, &sdl, &pad, PadControl::Down);
    press(&mut scene, &sdl, &pad, PadControl::Down);
    settle(&mut scene);
    press_crossing(&mut scene, &sdl, &pad, PadControl::South);
    wait_for(&mut scene, "settingsModel", "savesShown", "true", 2000);
    settle(&mut scene);
    assert!(shown(&mut scene, "memoryCardsBoard"), "opens Eclipse 2.0 Memory Cards workbench");
    f(&mut scene, &sdl, &pad);
}

/// Checks the 3-column Memory Cards & Saves workbench layout, filters, PS1 15-block map, saves list, and transfer bay across every gate size.
fn check_workbench_sizes(scene: &mut Scene<'_>, differences: &mut Vec<String>) {
    for (width, height) in SIZES {
        scene.resize(width, height);
        scene.wait(250);
        let tree = scene.tree();
        let at_size = format!("cards {width}x{height}");
        let unit: f64 = read(&tree, "memoryCardsEclipse", "unit").parse().expect("memoryCardsEclipse unit");
        let got = boxes(&tree, unit);
        for req in [
            "memoryCardsBoard",
            "savesHeading",
            "savesFilterPills",
            "savesFilter.0",
            "savesFilter.1",
            "savesFilter.2",
            "savesFilter.3",
            "savesFilter.4",
            "savesImportBtn",
            "savesNewCardBtn",
            "savesColDrawer",
            "savesColInspector",
            "savesColTransfer",
            "savesActiveCardName",
            "savesModeCycleBtn",
            "savesPs1BlockMap",
            "savesCardTile.0",
            "savesCardTile.1",
            "savesCardTile.2",
            "savesEntry.0",
            "savesEntry.1",
            "savesEntry.2",
            "savesTargetBay",
            "savesCycleTargetBtn",
            "savesPortAssignBtn",
            "savesDuplicateBtn",
            "savesFormatBtn",
        ] {
            if !shown(scene, req) {
                differences.push(format!("{at_size}: {req} is not drawn"));
            }
        }
        for b in 0..15 {
            if !shown(scene, &format!("ps1Block.{b}")) {
                differences.push(format!("{at_size}: ps1Block.{b} missing"));
            }
        }
        if let (Some(left), Some(mid), Some(right)) = (got.get("savesColDrawer"), got.get("savesColInspector"), got.get("savesColTransfer")) {
            if mid.x <= left.right() || right.x <= mid.right() {
                differences.push(format!("{at_size}: 3 columns overlap: left={left:?}, mid={mid:?}, right={right:?}"));
            }
        }
        if read(&tree, "savesHeading", "text") != "Memory Cards & Saves" {
            differences.push(format!("{at_size}: savesHeading is {:?}", read(&tree, "savesHeading", "text")));
        }
        if read(&tree, "savesActiveCardName", "text") != "Card 1" {
            differences.push(format!("{at_size}: savesActiveCardName is {:?}", read(&tree, "savesActiveCardName", "text")));
        }
    }
    scene.resize(1920, 1200);
    scene.wait(250);
}

/// Eclipse 2.0 Memory Cards & Saves 3-column workbench oracle: layout, PS1 15-block map, card switching, mode/target/filter cycling, format confirmation, and B back to Settings.
pub fn cards(backend: &str) {
    with_cards("qt-app-eclipse-settings-cards", |scene, sdl, pad| {
        let mut differences = Vec::new();
        let _ = saves_meta(scene);

        check_workbench_sizes(scene, &mut differences);
        pictures(scene, backend, "cards");

        // Switch between virtual cards in the drawer (Card 2 -> 1 save, Card 3 -> 0 saves, One -> per-game, Card 1 -> 3 saves).
        let (x, y) = centre(scene, "savesCardTile.1");
        scene.click(x, y);
        settle(scene);
        assert_eq!(read(&scene.tree(), "savesActiveCardName", "text"), "Card 2", "clicking tile 1 selects Card 2");
        assert!(shown(scene, "savesEntry.0") && !shown(scene, "savesEntry.1"), "Card 2 lists 1 save");

        let (x, y) = centre(scene, "savesCardTile.2");
        scene.click(x, y);
        settle(scene);
        assert_eq!(read(&scene.tree(), "savesActiveCardName", "text"), "Card 3", "clicking tile 2 selects Card 3");
        assert!(!shown(scene, "savesEntry.0"), "Card 3 is blank");

        let (x, y) = centre(scene, "savesCardTile.3");
        scene.click(x, y);
        settle(scene);
        assert_eq!(read(&scene.tree(), "savesActiveCardName", "text"), "One", "clicking tile 3 selects per-game card One");

        let (x, y) = centre(scene, "savesCardTile.0");
        scene.click(x, y);
        settle(scene);
        assert_eq!(read(&scene.tree(), "savesActiveCardName", "text"), "Card 1", "clicking tile 0 restores Card 1");
        assert!(shown(scene, "savesEntry.2"), "Card 1 lists all 3 saves");

        // Cycle memory card mode, target transfer bay card, and system filter pills cleanly.
        let (x, y) = centre(scene, "savesModeCycleBtn");
        scene.click(x, y);
        settle(scene);
        assert!(shown(scene, "savesModeCycleBtn"), "mode cycle stays in workbench");

        let (x, y) = centre(scene, "savesCycleTargetBtn");
        scene.click(x, y);
        settle(scene);
        assert!(shown(scene, "savesTargetBay"), "target bay remains ready after cycling");

        let (x, y) = centre(scene, "savesFilter.1");
        scene.click(x, y);
        settle(scene);
        assert!(shown(scene, "savesCardTile.0"), "PS1 filter keeps PS1 cards");
        let (x, y) = centre(scene, "savesFilter.0");
        scene.click(x, y);
        settle(scene);
        assert!(shown(scene, "savesCardTile.0"), "All filter restores cards");

        // Format confirmation banner opens and cancels cleanly without erasing saves.
        let (x, y) = centre(scene, "savesFormatBtn");
        scene.click(x, y);
        settle(scene);
        assert!(shown(scene, "savesConfirmBanner"), "Format opens inline confirmation banner");
        let (x, y) = centre(scene, "savesConfirmCancel");
        scene.click(x, y);
        settle(scene);
        assert!(!shown(scene, "savesConfirmBanner"), "Cancel dismisses confirmation banner");
        assert!(shown(scene, "savesEntry.2"), "Card 1 saves intact after cancelling format");

        // New card stays cleanly in workbench in scripted world.
        let (x, y) = centre(scene, "savesNewCardBtn");
        scene.click(x, y);
        settle(scene);
        assert!(shown(scene, "memoryCardsBoard"), "New card stays in workbench");

        assert!(differences.is_empty(), "{} differences:\n{}", differences.len(), differences.join("\n"));

        // B closes MemoryCardsEclipse back to PlayStation console page, then B twice returns to Home.
        press_crossing(scene, sdl, pad, PadControl::East);
        wait_for(scene, "settingsModel", "savesShown", "false", 2000);
        settle(scene);
        assert_eq!(at(scene).1, "console:PlayStation", "B closes Memory Cards workbench back to PlayStation");
        press(scene, sdl, pad, PadControl::East);
        settle(scene);
        assert_eq!(at(scene).1, "consoles");
        press(scene, sdl, pad, PadControl::East);
        wait_for(scene, "screens", "shown", "Home", 2000);
        scene.assert_quiet();
    });
}
