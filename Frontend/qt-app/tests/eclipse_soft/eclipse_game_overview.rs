//! Eclipse's game page, its Overview tab, held to its board and undrawn states (EmuSen_Qt.md §3.4.12).

use crate::common;
use crate::eclipse_board;
use crate::game;

use emusen_kit_core::input::UiButton;
use game::{add_media, board_states, focused, open_page, program, program_with_media, set_description, world, BOARD_DESCRIPTION};

const TABLE: &str = include_str!("../eclipse/game_overview.tsv");

#[test]
fn qt_3_4_12_eclipse_s_game_overview_is_its_board_at_every_size_and_handles_missing_parts() {
    let mut harness = emusen_qt_test::Harness::new();
    let states = board_states();
    {
        let w = world("qt-app-eclipse-game-overview", &states, true, true);
        set_description(&w, BOARD_DESCRIPTION);
        let media = add_media(&mut harness, &w, &["covers", "screenshots"]);
        let mut scene = program_with_media(&mut harness, Some(&media));
        open_page(&mut scene, &w);
        assert_eq!(scene.property("theme", "pageDrawn"), "true", "Overview is Eclipse's");
        assert_eq!(focused(&mut scene), "pill.0", "focus starts on Resume");
        scene.pad(UiButton::Down);
        scene.wait(120);
        assert_eq!(focused(&mut scene), "pill.0", "Down stays on the pills on Overview");
        let tree = scene.tree();
        assert!(tree.nodes.iter().any(|n| n.name == "gameFanartBackdrop" && n.visible), "Eclipse 2.0 fanart backdrop visible");
        assert!(!tree.nodes.iter().any(|n| n.name == "gameDisc" || (n.visible && n.ty.contains("CoronaDisc"))), "no visible CoronaDisc on Eclipse 2.0 Game page");
        for spec in ["gameSpecStates", "gameSpecDiscs", "gameSpecPatched", "gameSpecMedia", "gameHeroPhysicalBadge", "gameConsolePlanet"] {
            assert!(tree.nodes.iter().any(|n| n.name == spec && n.visible), "Eclipse 2.0 element {spec} visible");
        }
        assert_eq!(eclipse_board::read(&tree, "gameKicker", "text").to_uppercase(), "SUPER NINTENDO · 1994 · ACTION");
        assert_eq!(eclipse_board::read(&tree, "gameTitle", "text"), "Aurora Drift");
        assert_eq!(eclipse_board::read(&tree, "gameOverviewWords", "text"), BOARD_DESCRIPTION);
        scene.assert_quiet();
        scene.pad(UiButton::Accept);
        assert_eq!(game::started(&mut scene), game::state_file(&w, game::RESUME).to_string_lossy(), "Overview Resume pill launches resume point");
    }

    // Undrawn states: no description shows muted placeholder; no screenshot hides art box and keeps description 900 wide.
    let empty = world("qt-app-eclipse-game-overview-empty", &states, true, false);
    let mut scene = program(&mut harness);
    open_page(&mut scene, &empty);
    {
        let tree = scene.tree();
        assert_eq!(eclipse_board::read(&tree, "gameOverviewWords", "text"), emusen_qt_models::game_page::NO_DESCRIPTION);
        assert_eq!(eclipse_board::read(&tree, "gameOverviewWords", "color").to_ascii_uppercase(), "#B9BED0");
        assert!(!tree.nodes.iter().any(|n| n.name == "gameOverviewArt" && n.visible), "empty picture hides the 560x315 box");
        let unit: f64 = eclipse_board::read(&tree, "gameCanvas", "unit").parse().unwrap();
        let k = emusen_kit_core::canvas::DESIGN_HEIGHT / 1200.0;
        let desc = tree.nodes.iter().rev().find(|n| n.name == "gameOverviewWords" && n.visible).expect("description drawn");
        assert!(((desc.w / unit) - 900.0 * k).abs() < 1.0, "description stays 900 wide without art: {}", desc.w / unit);
    }

    // Long description elides at 10 lines without touching the footer.
    scene.pad(UiButton::Back);
    common::wait_for(&mut scene, "screens", "shown", "Home", 3000);
    let long_text = vec![BOARD_DESCRIPTION; 14].join(" ");
    set_description(&empty, &long_text);
    open_page(&mut scene, &empty);
    {
        let tree = scene.tree();
        assert_eq!(eclipse_board::read(&tree, "gameOverviewWords", "truncated"), "true", "long description elides");
        let lines: i32 = eclipse_board::read(&tree, "gameOverviewWords", "lineCount").parse().unwrap();
        assert!(lines <= 10, "maximum 10 lines: {lines}");
        let desc = tree.nodes.iter().rev().find(|n| n.name == "gameOverviewWords" && n.visible).expect("description drawn");
        let help = tree.nodes.iter().rev().find(|n| n.name == "help" && n.visible).expect("help drawn");
        assert!(desc.y + desc.h < help.y, "description stays above footer: {} < {}", desc.y + desc.h, help.y);
    }
    scene.assert_quiet();
}
