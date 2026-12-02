//! One harness test (EmuSen_Qt.md §8.1): a scene importing EmuSen.Theme alone, as a theme does, reads every list through
//! its roles by name, the words, the tokens and a screen, and places each re-exported type; the host feeds the views
//! through `host` and the actions say whether they were taken.

mod common;

use core::pin::Pin;
use cxx_qt::QObject;
use cxx_qt_lib::QString;
use emusen_client_fixture::World;
use emusen_kit_core::tokens::Variant;
use emusen_qt_test::Harness;
use emusen_theme_qt::actions::{Action, ActionSink};
use emusen_theme_qt::help::Names;
use emusen_theme_qt::bells::Striker;
use emusen_theme_qt::cues::{Cue, CuePlayer};
use emusen_theme_qt::device::DeviceFacts;
use emusen_theme_qt::help::KINDS;
use emusen_theme_qt::host;
use emusen_theme_qt::browse::BrowseFacts;
use emusen_theme_qt::session::SessionFacts;
use std::sync::{Arc, Mutex};

/// A host that takes Play and declines the rest, keeping what it was asked.
struct Taker(Arc<Mutex<Vec<Action>>>);

impl ActionSink for Taker {
    fn act(&mut self, action: &Action) -> bool {
        self.0.lock().unwrap().push(action.clone());
        matches!(action, Action::Play(_))
    }

    fn would(&self, action: &Action) -> bool {
        matches!(action, Action::Play(_))
    }
}

struct BigScreenTaker(Arc<Mutex<Vec<bool>>>);

impl ActionSink for BigScreenTaker {
    fn act(&mut self, _action: &Action) -> bool {
        false
    }

    fn set_big_screen(&mut self, big_screen: bool) -> bool {
        self.0.lock().unwrap().push(big_screen);
        true
    }
}

/// A striker keeping the rungs made ready and struck.
struct Struck(Arc<Mutex<Vec<(&'static str, usize)>>>);

impl Striker for Struck {
    fn ladder(&mut self, count: usize) {
        self.0.lock().unwrap().push(("ladder", count));
    }

    fn strike(&mut self, rung: usize) {
        self.0.lock().unwrap().push(("strike", rung));
    }
}

struct Rung(Arc<Mutex<Vec<Cue>>>);

impl CuePlayer for Rung {
    fn ring(&mut self, cue: Cue) {
        self.0.lock().unwrap().push(cue);
    }
}

fn within(window: *mut QObject) -> Pin<&'static mut QObject> {
    // Safety: the scene's window lives until the harness ends with the test.
    unsafe { Pin::new_unchecked(&mut *window) }
}

#[test]
fn qt_3_2_a_theme_reads_the_views_the_host_feeds() {
    let world = World::new("theme-qml");
    let read = common::read(&world);
    let mut harness = Harness::new();
    let mut window: *mut QObject = std::ptr::null_mut();
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/ThemeScene.qml");
    let mut scene = harness.load_prepared(&format!("file://{file}"), 1280, 800, |w| window = w);
    assert_eq!(scene.property("scene", "consoles"), "0", "nothing before the host feeds the library");
    assert_eq!(scene.property("scene", "places"), "7", "Home's places stand before the library is read");

    host::library(within(window)).expect("the Library singleton").show(&read.view, common::HOME_LINES);
    scene.wait(50);
    assert_eq!(scene.property("scene", "consoles"), "1");
    assert_eq!(scene.property("scene", "shelves"), "3");
    assert_eq!(scene.property("scene", "firstConsole"), "nes");
    assert_eq!(scene.property("orbits", "orbitCount"), "1", "the orbits read the consoles' groups when the list resets");
    assert_eq!(scene.property("figures", "count"), "1", "the figures read the consoles' groups when the list resets");
    assert_eq!((scene.property("grids", "count").as_str(), scene.property("grids", "groups").as_str()), ("1", "1"), "the group grid reads the consoles' groups when the list resets");
    assert_eq!(scene.property("wheels", "count"), "1", "the wheels read the consoles' groups when the list resets");
    assert_eq!(scene.property("wheels", "wheel"), "0", "the first console's wheel turned to it");
    assert_eq!(scene.property("wheels", "dialWidth"), "544", "three places and one maker on the dial");
    assert!(scene.set_property("scene", "consoleKey", "nes"));
    scene.wait(20);
    assert_eq!(scene.property("scene", "consoleGames"), "1", "gamesOf by the console's key");
    assert_eq!(scene.property("scene", "firstTitle"), "Synthetic");
    assert_eq!((scene.property("scene", "secondPlace").as_str(), scene.property("scene", "secondAttention").as_str()), ("Scraper", "true"));
    assert_eq!((scene.property("scene", "firstGroupSize").as_str(), scene.property("scene", "secondEnabled").as_str()), ("1", "true"));
    host::library(within(window)).unwrap().show_declined(&["scraper".to_owned()]);
    scene.wait(20);
    assert_eq!(scene.property("scene", "secondEnabled"), "false", "a place the host would decline reads as not available");
    assert_eq!(scene.property("scene", "secondPlace"), "Scraper", "the row changed in place");
    {
        let library = host::library(within(window)).unwrap();
        for (list, roles) in [("consoles", 21), ("places", 7), ("shelves", 5), ("recent", 32), ("shelf", 32), ("favourites", 32), ("collections", 4), ("sections", 2)] {
            assert_eq!(library.list(list).map(|l| l.roles().len()), Some(roles), "{list}'s roles");
        }
        assert_eq!(library.list("sections").map(|l| l.rows().to_vec()), Some(emusen_theme_qt::view::sections()), "the sections from their owner");
    }
    // The program's sections (1.8): the owner's rows before any feed, and the shown screen's key as the host feeds it.
    assert_eq!((scene.property("scene", "sections").as_str(), scene.property("scene", "section").as_str()), ("4", ""));
    host::library(within(window)).unwrap().show_section("consoles");
    scene.wait(20);
    assert_eq!(scene.property("scene", "section"), "consoles", "Library.section follows the host's feed");
    host::library(within(window)).unwrap().show_section("");
    scene.wait(20);
    assert_eq!(scene.property("scene", "section"), "", "a screen that is no section");

    let shelved = scene.property("scene", "shelf");
    host::session(within(window)).unwrap().show(&SessionFacts {
        has_game: true,
        key: "/roms/Synthetic.nes".into(),
        title: "Synthetic".into(),
        console_id: "nes".into(),
        console: "Nintendo Entertainment System".into(),
        engine_name: "Moon".into(),
        libretro: false,
        hue: 0.0,
        paused_since: 1,
        played: 60,
    });
    host::device(within(window)).unwrap().show(&DeviceFacts { controllers: 2, clock: "21:42".into(), ..DeviceFacts::default() });
    scene.wait(20);
    assert_eq!((scene.property("scene", "sessionTitle").as_str(), scene.property("scene", "hasGame").as_str()), ("Synthetic", "true"));
    assert_eq!(scene.property("scene", "status"), "2 controllers · 21:42");
    // A cover with no picture is the generated card, its title in the ink over art and the kit's Barlow (EmuSen_Kit.md §7.29).
    for variant in [Variant::Dark, Variant::Light] {
        scene.set_variant(variant);
        let tree = scene.tree();
        let titles: Vec<_> = tree.nodes.iter().filter(|n| n.name == "coverCardTitle").collect();
        assert_eq!(titles.len(), 3, "the plain tile's, the scaled tile's and the tile's in a scaled item");
        for title in &titles {
            assert_eq!((title.ink.as_deref(), title.face.as_deref()), (Some("#ffffffff"), Some("Barlow")), "{variant:?}");
        }
        // Drawn at 0.8, by its own scale or an ancestor's it is told of, the title's capitals on the screen are the plain tile's,
        // within the 2% a face's metrics move by between sizes (15.41 and 15.12 measured 2026-11-09; 12.3 unkept).
        let caps: Vec<f64> = titles.iter().map(|t| t.cap).collect();
        assert!(caps[0] > 0.0 && caps[1..].iter().all(|c| (c / caps[0] - 1.0).abs() < 0.03), "the title's capitals at 1, 0.8 and 0.8: {caps:?}");
    }
    assert_eq!((scene.property("scene", "sessionKey").as_str(), scene.property("scene", "sessionConsole").as_str()), ("/roms/Synthetic.nes", "Nintendo Entertainment System"));
    assert_eq!(scene.property("scene", "shelf"), shelved, "the shelf is fed by the library, the suspended game by the host");
    assert_eq!(scene.property("scene", "summary"), "2 consoles · 3 games");
    assert_eq!(scene.property("scene", "marked"), "true", "the marks are the models' paths");
    assert_eq!(scene.property("scene", "pageUp"), "8", "the pad's buttons in the kit's numbers");
    {
        let mut browse = host::browse(within(window)).unwrap();
        browse.as_mut().show(&BrowseFacts { heading: "NES".into(), next: "Game Boy".into(), focus_row: 3, ..BrowseFacts::default() });
        browse.as_mut().show_games(Vec::new());
    }
    scene.wait(20);
    assert_eq!((scene.property("scene", "browseHeading").as_str(), scene.property("scene", "browseNext").as_str()), ("NES", "Game Boy"));
    assert_eq!((scene.property("scene", "browseGames").as_str(), scene.property("scene", "focusRow").as_str()), ("0", "3"));
    assert_eq!((scene.property("scene", "wordmark").as_str(), scene.property("scene", "counted").as_str()), ("EMUSEN", "2 games"));
    assert_eq!(scene.property("scene", "accent"), scene.property("scene", "kitAccent"), "the theme's Tokens are the kit's");
    assert_eq!(scene.property("scene", "dark"), "0");
    assert_eq!((scene.property("scene", "screenRole").as_str(), scene.property("scene", "screenFocus").as_str()), ("2", "0"));
    assert_eq!(scene.property("scene", "desktopKinds"), "6,7,8,9");
    assert_eq!(scene.property("scene", "gameHelp"), "5", "Home's shelf: Play, Game page, Favourite, Search, Home");
    assert_eq!((scene.property("scene", "placeHelp").as_str(), scene.property("scene", "placeGroup").as_str()), ("5", "Group"), "a place: Open, Back, Group, Search, Home");
    assert_eq!(scene.property("scene", "declinedHelp"), "false|true|5", "accept: false dims A's entry alone");
    assert_eq!(
        scene.property("scene", "emptyWords"),
        "No games yet|Nothing played yet|No consoles have games yet|Settings › Library adds a folder|PLACES|Continue|Recent"
    );
    assert!(scene.property("scene", "paused").starts_with("Paused "), "pausedAgo from the models' words");
    assert_eq!(scene.property("scene", "placeLine"), "3 of 14|Nintendo · 1990", "a place among a list and a line of parts, from the models' words");
    // Words.now holds the time the phrases are said against, as the program's held clock sets it (decided 2026-11-09).
    host::words(within(window)).unwrap().show_now(1_000_000.0);
    host::session(within(window)).unwrap().show(&SessionFacts {
        has_game: true,
        key: "/roms/Synthetic.nes".into(),
        title: "Synthetic".into(),
        console_id: "nes".into(),
        console: "Nintendo Entertainment System".into(),
        engine_name: "Moon".into(),
        libretro: false,
        hue: 0.0,
        paused_since: 1_000_000 - 180,
        played: 60,
    });
    scene.wait(20);
    assert_eq!(scene.property("scene", "paused"), "Paused 3 minutes ago", "said against Words.now, not the wall clock");
    assert_eq!(scene.property("scene", "rungs"), "3", "the ladder's count, with no striker too");
    assert!(scene.property("scene", "gameActions").contains("previous PageUp"), "the frame declares the help's actions");

    let help = host::help(within(window)).unwrap();
    // Safety: as the lists below.
    let sections = unsafe { (*help.sections()).as_ref() }.expect("the Sections entry's list");
    assert_eq!(sections.list(), [emusen_qt_models::help::SECTIONS], "LB RB Sections, from Help's owner");
    assert_eq!(sections.action_lines().to_string(), "", "it declares nothing: the walk steps the sections");
    for kind in KINDS {
        // Safety: the help's lists are its children.
        let entries = unsafe { help.entries(kind).as_ref() }.expect("a list for every kind");
        assert!(!emusen_qt_models::help::entries(entries.screen()).is_empty(), "kind {} has entries", kind.repr);
        for (group, back, accept, actions, names, letters) in emusen_theme_qt::help::FLAGS {
            let added = unsafe { help.list(kind, group, back, accept, actions, names, letters).as_ref() }.expect("a list for every kind and flag");
            let grouped = emusen_qt_models::help::entries_grouped(entries.screen(), group, back);
            let want = if actions { grouped } else { emusen_qt_models::help::without_actions(grouped) };
            let want = match names {
                Names::Own => want,
                Names::Card => emusen_qt_models::help::card_named(want),
                Names::Options => emusen_qt_models::help::options_named(want),
                Names::Games => emusen_qt_models::help::games_named(want),
            };
            assert_eq!(added.list(), emusen_qt_models::help::with_letters(entries.screen(), want, letters), "kind {}", kind.repr);
            assert!(added.action_lines().to_string().ends_with(&emusen_qt_models::help::letter_lines(entries.screen(), letters)), "kind {}", kind.repr);
            assert_eq!(added.accepts(), accept, "kind {}", kind.repr);
        }
    }

    let mut actions = host::actions(within(window)).unwrap();
    let game = QString::from("/roms/Synthetic.nes");
    assert!(!actions.as_mut().play(&game), "with no host, nothing is taken");
    assert!(!actions.enabled(&QString::from("list")), "with no host, nothing is enabled");
    let asked = Arc::new(Mutex::new(Vec::new()));
    actions.as_mut().set_sink(Some(Box::new(Taker(Arc::clone(&asked)))));
    assert!(actions.as_mut().play(&game), "Play taken");
    assert!(!actions.enabled(&QString::from("list")), "enabled asks the host without acting");
    assert!(!actions.as_mut().back(), "Back declined");
    assert!(!actions.as_mut().step_section(1));
    assert!(!actions.as_mut().act(&QString::from("list")));
    assert!(!actions.as_mut().focus(&game));
    assert!(!actions.as_mut().set_filter(&QString::from("notPlayed")));
    assert!(!actions.as_mut().step_sort(1));
    assert!(!actions.as_mut().step_letter(-1));
    assert!(!actions.as_mut().open_section(&QString::from("consoles")));
    assert_eq!(
        *asked.lock().unwrap(),
        [
            Action::Play("/roms/Synthetic.nes".into()),
            Action::Back,
            Action::StepSection(1),
            Action::Act("list".into()),
            Action::Focus("/roms/Synthetic.nes".into()),
            Action::SetFilter("notPlayed".into()),
            Action::StepSort(1),
            Action::StepLetter(-1),
            Action::OpenSection("consoles".into())
        ]
    );
    assert!(!actions.as_mut().set_big_screen(false), "default ActionSink declines setBigScreen");
    let big_screens = Arc::new(Mutex::new(Vec::new()));
    actions.as_mut().set_sink(Some(Box::new(BigScreenTaker(Arc::clone(&big_screens)))));
    assert!(actions.as_mut().set_big_screen(false));
    assert!(actions.as_mut().set_big_screen(true));
    assert_eq!(*big_screens.lock().unwrap(), [false, true]);

    let rung = Arc::new(Mutex::new(Vec::new()));
    let mut cues = host::cues(within(window)).unwrap();
    cues.as_mut().scroll();
    cues.as_mut().set_player(Some(Box::new(Rung(Arc::clone(&rung)))));
    cues.as_mut().quicksysselect();
    assert_eq!(*rung.lock().unwrap(), [Cue::QuickSysSelect], "silence with no player, then the player rings");

    let struck = Arc::new(Mutex::new(Vec::new()));
    let mut bells = host::bells(within(window)).unwrap();
    bells.as_mut().strike(0);
    bells.as_mut().set_striker(Some(Box::new(Struck(Arc::clone(&struck)))));
    assert_eq!(bells.as_mut().ladder(13), 13);
    bells.as_mut().strike(4);
    bells.as_mut().strike(-1);
    assert_eq!(*struck.lock().unwrap(), [("ladder", 13), ("strike", 4)], "silence with no striker, then rung i rings; no rung below 0");

    // Host URL filter rewrites cover/hero/art URLs across shelves, recent, shelf, favourites, gamesOf, firstOf and search.
    let mut filtered_view = read.view.clone();
    if let Some(g) = filtered_view.catalog.games.first() {
        let path = g.path.clone();
        filtered_view.catalog.covers = vec![(path.clone(), "/tmp/pkg/cover.png".into())];
        filtered_view.catalog.heroes = vec![(path.clone(), "/tmp/pkg/hero.png".into())];
        filtered_view.catalog.recent = vec![path.clone()];
        filtered_view.catalog.favourites = vec![path.clone()];
        filtered_view.catalog.played = vec![(path, 1_700_000_000)];
    }
    let mut shelf_rows = filtered_view.rows.rows().to_vec();
    if let Some(all_row) = shelf_rows.iter_mut().find(|r| r.kind == Some(emusen_qt_models::library::Kind::Place) && r.key == "all") {
        all_row.art = "/tmp/pkg/all.png".into();
    }
    filtered_view.rows.replace(shelf_rows);
    let mut lib = host::library(within(window)).unwrap();
    lib.as_mut().set_url_filter(Some(std::rc::Rc::new(|u| {
        if u.contains("/pkg/hero.png") {
            "image://thumb/91".into()
        } else if u.contains("/pkg/all.png") {
            "image://thumb/92".into()
        } else {
            "image://thumb/90".into()
        }
    })));
    lib.as_mut().show(&filtered_view, common::HOME_LINES);
    lib.as_mut().show_suspended("");
    let shelves = lib.list("shelves").unwrap().rows();
    assert_eq!(shelves.first().and_then(|r| r.get(4)), Some(&emusen_theme_qt::view::Cell::Text("image://thumb/92".into())), "shelves must apply host url_filter");
    let has_thumb = |rows: &[emusen_theme_qt::view::Row]| {
        rows.first().is_some_and(|r| r[2] == emusen_theme_qt::view::Cell::Text("image://thumb/90".into()) && r[15] == emusen_theme_qt::view::Cell::Text("image://thumb/91".into()))
    };
    for list in ["recent", "shelf", "favourites"] {
        assert!(has_thumb(lib.list(list).unwrap().rows()), "{list} must apply host url_filter");
    }
    let nes_games = lib.as_mut().games_of(&QString::from("nes"));
    assert!(has_thumb(unsafe { &*nes_games }.rows()), "gamesOf must apply host url_filter");
    let first_games = lib.as_mut().first_of(&QString::from("all"), 1);
    assert!(has_thumb(unsafe { &*first_games }.rows()), "firstOf must apply host url_filter");
    let found_games = lib.as_mut().search(&QString::from("Synth"));
    assert!(has_thumb(unsafe { &*found_games }.rows()), "search must apply host url_filter");
    scene.assert_quiet();
}

#[test]
fn qt_3_2_art_hues_extracts_from_state_picture_fallback_and_returns_empty_without_art() {
    use emusen_qt_models::library::LatestState;

    let world = World::new("theme-qml-art-hues-fallback");
    let read = common::read(&world);
    let mut harness = Harness::new();
    let shot = world.root.join("state-fallback.png");
    emusen_qt_test::covers::draw_art(&mut harness, &world.dir("Art"), &[(shot.clone(), (160, 90), 0)], |_| {});
    let want = emusen_qt_models::art_hues::hues_of_file(&shot.to_string_lossy(), 3);
    assert!(!want.is_empty(), "generated state snapshot must have extractable hues");

    let mut window: *mut QObject = std::ptr::null_mut();
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/ThemeScene.qml");
    let mut scene = harness.load_prepared(&format!("file://{file}"), 1280, 800, |w| window = w);

    let mut view = read.view.clone();
    let game_path = view.catalog.games.first().expect("synthetic game").path.clone();
    view.catalog.heroes.clear();
    view.catalog.covers.clear();
    view.catalog.miximages.clear();
    view.catalog.boxes_3d.clear();
    view.catalog.latest_states = vec![(
        game_path.clone(),
        LatestState { picture: shot.to_string_lossy().into_owned(), when: 1_700_000_000, auto: true, count: 1 },
    )];
    let mut lib = host::library(within(window)).expect("Library singleton");
    lib.as_mut().show(&view, common::HOME_LINES);
    let key = QString::from(game_path.as_str());
    let mut got = Vec::new();
    for _ in 0..40 {
        let list = lib.as_mut().art_hues(&key, 3);
        got = list.iter().copied().collect();
        if !got.is_empty() {
            break;
        }
        scene.wait(25);
    }
    assert_eq!(got, want, "art_hues must extract hues from state_picture when other art fields are empty");

    view.catalog.latest_states.clear();
    lib.as_mut().show(&view, common::HOME_LINES);
    scene.wait(50);
    let empty = lib.as_mut().art_hues(&key, 3);
    assert!(empty.is_empty(), "art_hues must stay empty when every art field is empty");
    scene.assert_quiet();
}
