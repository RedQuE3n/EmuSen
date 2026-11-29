//! Eclipse's game page, its Details tab, held to its board and pad/pointer interactions (EmuSen_Qt.md §3.4.12).

use crate::common;
use crate::eclipse_board;
use crate::game;

use common::wait_for;
use emusen_kit_core::input::UiButton;
use game::{add_media, board_states, centre, focused, open_page, open_tab, program_with_media, until, words_under, world};

const TABLE: &str = include_str!("../eclipse/game_details.tsv");

#[test]
fn qt_3_4_12_eclipse_s_game_details_is_its_board_and_every_row_works() {
    let mut harness = emusen_qt_test::Harness::new();
    let states = board_states();
    let w = world("qt-app-eclipse-game-details", &states, true, true);
    let media = add_media(&mut harness, &w, &["covers"]);
    let mut scene = program_with_media(&mut harness, Some(&media));
    open_page(&mut scene, &w);
    open_tab(&mut scene, 3);
    assert_eq!(focused(&mut scene), "pageRow.0", "focus starts on Scrape This Game");
    assert_eq!(words_under(&scene.tree(), "help"), ["Choose", "Back", "Home"], "action row help");
    assert_eq!(eclipse_board::read(&scene.tree(), "pageRowWords.0", "text"), "", "Scrape idle omits ellipsis");
    assert_eq!(eclipse_board::read(&scene.tree(), "pageRowWords.4", "text"), "", "Hide idle omits ellipsis");

    scene.pad(UiButton::Down);
    scene.wait(150);
    assert_eq!(focused(&mut scene), "pageRow.1", "Edit Details focused");
    let tree = scene.tree();
    assert!(tree.nodes.iter().any(|n| n.name == "gameFanartBackdrop" && n.visible), "Eclipse 2.0 fanart backdrop visible");
    assert!(!tree.nodes.iter().any(|n| n.name == "gameDisc" || (n.visible && n.ty.contains("CoronaDisc"))), "no visible CoronaDisc on Eclipse 2.0 Game Details");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.0", "text"), "Scrape This Game");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.1", "text"), "Edit Details");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.2", "text"), "Cover Art");
    assert_eq!(eclipse_board::read(&tree, "pageRowWords.2", "text"), "Its own");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.3", "text"), "Open Folder");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.4", "text"), "Hide from Library");
    assert_eq!(eclipse_board::read(&tree, "gameAsideWords", "text"), "The game's name, dates, people and counts, as the scraper found them or as typed here.");
    assert!(eclipse_board::read(&tree, "gameAsidePlace", "text").starts_with("2 of "));

    // Walk remaining rows including Eclipse 2.0 Exclude from Multi-Scraper switch and verify aside updates.
    for (idx, sentence, action) in [
        (2, "Which picture stands as this game's cover in the library.", "Open"),
        (3, "Opens the folder holding this game's file in the file manager.", "Choose"),
        (4, "Hides this game from the library without touching its file.", "Choose"),
        (5, "Skip this game during batch multi-scraper runs.", "Choose"),
    ] {
        scene.pad(UiButton::Down);
        scene.wait(120);
        assert_eq!(focused(&mut scene), format!("pageRow.{idx}"));
        let tree = scene.tree();
        assert_eq!(eclipse_board::read(&tree, "gameAsideWords", "text"), sentence);
        assert_eq!(words_under(&tree, "help"), [action, "Back", "Home"]);
    }

    // Moving focus up to pills and trail hides the aside; moving down restores it.
    for _ in 0..6 {
        scene.pad(UiButton::Up);
        scene.wait(100);
    }
    assert_eq!(focused(&mut scene), "pill.0");
    assert!(!scene.tree().nodes.iter().any(|n| n.name == "gameAside" && n.visible), "aside hidden on pills");
    scene.pad(UiButton::Up);
    scene.wait(100);
    assert!(!scene.tree().nodes.iter().any(|n| n.name == "gameAside" && n.visible), "aside hidden on trail");
    scene.pad(UiButton::Down);
    scene.wait(100);
    scene.pad(UiButton::Down);
    scene.wait(120);
    assert_eq!(focused(&mut scene), "pageRow.0");
    assert!(scene.tree().nodes.iter().any(|n| n.name == "gameAside" && n.visible), "aside shown on row 0");

    // Pointer click on Edit Details opens Eclipse's Edit Details subpage; B returns to Eclipse Details.
    let (x, y) = centre(&mut scene, "pageRow.1");
    scene.click(x, y);
    until(&mut scene, "Eclipse Edit Details subpage opened", 3000, |s| {
        s.property("theme", "pageDrawn") == "true" && eclipse_board::read(&s.tree(), "packageTitle", "text") == "Edit Details"
    });
    scene.pad(UiButton::Back);
    until(&mut scene, "back to Eclipse Details", 3000, |s| {
        s.property("theme", "pageDrawn") == "true" && !s.tree().nodes.iter().any(|n| n.name == "packageTitle" && n.visible)
    });

    // Pad A on Cover Art opens Eclipse's Cover Art subpage; B returns.
    until(&mut scene, "row focus restored", 2000, |s| focused(s).starts_with("pageRow."));
    while focused(&mut scene) != "pageRow.2" {
        scene.pad(UiButton::Down);
        scene.wait(100);
    }
    scene.pad(UiButton::Accept);
    until(&mut scene, "Eclipse Cover Art subpage opened", 3000, |s| {
        s.property("theme", "pageDrawn") == "true" && eclipse_board::read(&s.tree(), "packageTitle", "text") == "Cover Art"
    });
    scene.pad(UiButton::Back);
    until(&mut scene, "back to Eclipse Details from Cover Art", 3000, |s| {
        s.property("theme", "pageDrawn") == "true" && !s.tree().nodes.iter().any(|n| n.name == "packageTitle" && n.visible)
    });

    // Pad A on Hide from Library opens the program's question; B cancels back to Details.
    until(&mut scene, "row focus restored", 2000, |s| focused(s).starts_with("pageRow."));
    while focused(&mut scene) != "pageRow.4" {
        scene.pad(UiButton::Down);
        scene.wait(100);
    }
    scene.pad(UiButton::Accept);
    wait_for(&mut scene, "pageModel", "asking", "true", 2000);
    until(&mut scene, "question opened and first answer focused", 3000, |s| {
        let tree = s.tree();
        s.property("pageQuestion", "opened") == "true" && s.focus(&tree).is_some_and(|i| tree.nodes[i as usize].name == "answer.0")
    });
    assert_eq!(scene.property("theme", "pageDrawn"), "false", "question is the program's");
    scene.pad(UiButton::Back);
    wait_for(&mut scene, "pageModel", "asking", "false", 2000);
    until(&mut scene, "back to Eclipse Details after cancel", 3000, |s| s.property("theme", "pageDrawn") == "true");
    scene.assert_quiet();
}
