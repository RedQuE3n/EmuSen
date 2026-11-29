//! Eclipse's game page, its Options tab, held to its board and pad/pointer interactions (EmuSen_Qt.md §3.4.12).

use crate::eclipse_board;
use crate::game;

use emusen_kit_core::input::UiButton;
use game::{add_media, add_options, board_states, centre, focused, open_page, open_tab, program_with, until, words_under, world};

const TABLE: &str = include_str!("../eclipse/game_options.tsv");

#[test]
fn qt_3_4_12_eclipse_s_game_options_is_its_board_and_every_row_steps_resets_and_opens() {
    let mut harness = emusen_qt_test::Harness::new();
    let states = board_states();
    let w = world("qt-app-eclipse-game-options", &states, true, true);
    let cores = add_options(&w);
    let media = add_media(&mut harness, &w, &["covers"]);
    let mut scene = program_with(&mut harness, Some(&media), Some(&cores));
    open_page(&mut scene, &w);
    open_tab(&mut scene, 4);
    assert_eq!(focused(&mut scene), "pageRow.0", "focus starts on Core");

    // Chevrons are visible only on the focused stepped row (row 0), hidden on resting stepped rows 1 and 3.
    let tree = scene.tree();
    assert!(tree.nodes.iter().any(|n| n.name == "pageRowLess.0" && n.visible), "focused Core shows left chevron");
    assert!(tree.nodes.iter().any(|n| n.name == "pageRowMore.0" && n.visible), "focused Core shows right chevron");
    assert!(!tree.nodes.iter().any(|n| n.name == "pageRowLess.1" && n.visible), "resting Controller profile hides chevrons");
    assert!(!tree.nodes.iter().any(|n| n.name == "pageRowLess.3" && n.visible), "resting Television standard hides chevrons");
    assert_eq!(eclipse_board::read(&tree, "help-Back to the console's", "enabled"), "true", "X live on overridden Core");
    assert!(tree.nodes.iter().any(|n| n.name == "gameFanartBackdrop" && n.visible), "Eclipse 2.0 fanart backdrop visible");
    assert!(!tree.nodes.iter().any(|n| n.name == "gameDisc" || (n.visible && n.ty.contains("CoronaDisc"))), "no visible CoronaDisc on Eclipse 2.0 Options");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.0", "text"), "Core");
    assert_eq!(eclipse_board::read(&tree, "pageRowWords.0", "text"), "Venus");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.1", "text"), "Controller profile");
    assert_eq!(eclipse_board::read(&tree, "pageRowWords.1", "text"), "Console's");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.2", "text"), "Display crop");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.3", "text"), "Television standard");
    assert_eq!(eclipse_board::read(&tree, "pageRowName.4", "text"), "Execution Face");
    assert_eq!(eclipse_board::read(&tree, "gameAsidePlace", "text"), "1 of 7");

    // X resets Core back to console's default and dims Back to the console's; Right/A/chevron clicks step values.
    scene.pad(UiButton::Screensaver);
    until(&mut scene, "Core reset to console's default", 2000, |s| {
        eclipse_board::read(&s.tree(), "help-Back to the console's", "enabled") == "false"
    });
    assert_eq!(eclipse_board::read(&scene.tree(), "help-Back to the console's", "opacity"), "0.38");

    // Step Controller profile with A (Change), chevron click, and reset with X.
    scene.pad(UiButton::Down);
    scene.wait(120);
    assert_eq!(focused(&mut scene), "pageRow.1");
    assert_eq!(eclipse_board::read(&scene.tree(), "gameAsidePlace", "text"), "2 of 7");
    assert!(scene.tree().nodes.iter().any(|n| n.name == "pageRowMore.1" && n.visible), "focused row 1 shows chevrons");
    assert_eq!(eclipse_board::read(&scene.tree(), "help-Back to the console's", "enabled"), "false");
    scene.pad(UiButton::Accept);
    until(&mut scene, "Controller profile stepped by A", 2000, |s| eclipse_board::read(&s.tree(), "pageRowWords.1", "text") != "Console's");
    assert_eq!(eclipse_board::read(&scene.tree(), "help-Back to the console's", "enabled"), "true");
    let before_click = eclipse_board::read(&scene.tree(), "pageRowWords.1", "text");
    let (mx, my) = centre(&mut scene, "pageRowMore.1");
    scene.click(mx, my);
    until(&mut scene, "Controller profile stepped by chevron click", 2000, |s| eclipse_board::read(&s.tree(), "pageRowWords.1", "text") != before_click);
    scene.pad(UiButton::Screensaver);
    until(&mut scene, "Controller profile reset by X", 2000, |s| eclipse_board::read(&s.tree(), "pageRowWords.1", "text") == "Console's");

    // Display crop is a door row with A Open help; A opens Eclipse's This game's crop subpage and B returns.
    scene.pad(UiButton::Down);
    scene.wait(120);
    assert_eq!(focused(&mut scene), "pageRow.2");
    assert_eq!(eclipse_board::read(&scene.tree(), "gameAsidePlace", "text"), "3 of 7");
    assert_eq!(words_under(&scene.tree(), "help"), ["Open", "Back", "Home"]);
    scene.pad(UiButton::Accept);
    until(&mut scene, "Eclipse Crop subpage opened", 3000, |s| {
        s.property("theme", "pageDrawn") == "true" && eclipse_board::read(&s.tree(), "packageTitle", "text") == "This game's crop"
    });
    scene.pad(UiButton::Back);
    until(&mut scene, "back to Eclipse Options from Display crop", 3000, |s| {
        s.property("theme", "pageDrawn") == "true" && !s.tree().nodes.iter().any(|n| n.name == "packageTitle" && n.visible)
    });

    // Step Television standard with Right/Left and reset with X.
    until(&mut scene, "row focus restored", 2000, |s| focused(s).starts_with("pageRow."));
    while focused(&mut scene) != "pageRow.3" {
        scene.pad(UiButton::Down);
        scene.wait(100);
    }
    assert_eq!(eclipse_board::read(&scene.tree(), "gameAsidePlace", "text"), "4 of 7");
    scene.pad(UiButton::Right);
    until(&mut scene, "Television standard stepped", 2000, |s| eclipse_board::read(&s.tree(), "pageRowWords.3", "text") != "The game's own");
    scene.pad(UiButton::Screensaver);
    until(&mut scene, "Television standard reset", 2000, |s| eclipse_board::read(&s.tree(), "pageRowWords.3", "text") == "The game's own");

    // Step Execution Face (row 4), inspect Active Shader (row 5), then open Package (row 6).
    scene.pad(UiButton::Down);
    scene.wait(120);
    assert_eq!(focused(&mut scene), "pageRow.4");
    assert_eq!(eclipse_board::read(&scene.tree(), "pageRowName.4", "text"), "Execution Face");
    scene.pad(UiButton::Right);
    until(&mut scene, "Execution Face stepped", 2000, |s| eclipse_board::read(&s.tree(), "pageRowWords.4", "text") == "Cycle");
    scene.pad(UiButton::Screensaver);
    until(&mut scene, "Execution Face reset", 2000, |s| eclipse_board::read(&s.tree(), "pageRowWords.4", "text") == "Console's");

    scene.pad(UiButton::Down);
    scene.wait(120);
    assert_eq!(focused(&mut scene), "pageRow.5");
    assert_eq!(eclipse_board::read(&scene.tree(), "pageRowName.5", "text"), "Active Shader");

    scene.pad(UiButton::Down);
    scene.wait(120);
    assert_eq!(focused(&mut scene), "pageRow.6");
    assert_eq!(eclipse_board::read(&scene.tree(), "gameAsidePlace", "text"), "7 of 7");
    assert_eq!(words_under(&scene.tree(), "help"), ["Open", "Back", "Home"]);
    scene.pad(UiButton::Accept);
    until(&mut scene, "Eclipse Package subpage opened", 3000, |s| {
        s.property("theme", "pageDrawn") == "true" && s.tree().nodes.iter().any(|n| n.name == "packageTitle" && n.visible)
    });
    scene.pad(UiButton::Back);
    until(&mut scene, "back to Eclipse Options from Package", 3000, |s| {
        s.property("theme", "pageDrawn") == "true" && !s.tree().nodes.iter().any(|n| n.name == "packageTitle" && n.visible)
    });

    // Moving focus up to pills hides the aside.
    until(&mut scene, "row focus restored", 2000, |s| focused(s).starts_with("pageRow."));
    while focused(&mut scene) != "pill.0" {
        scene.pad(UiButton::Up);
        scene.wait(100);
    }
    assert!(!scene.tree().nodes.iter().any(|n| n.name == "gameAside" && n.visible), "aside hidden on pills");
    scene.assert_quiet();
}
