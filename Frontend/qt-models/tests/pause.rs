//! The Pause Card's pages as plain data, no Qt (EmuSen_Qt.md §7.1 step 7, §7.3, §8.2): Mistress's rows and words from
//! the session's facts, the card's pane, the reel, Save and Load with their slots, what a choice, a step and B do, and the
//! declared actions read back by the walk's parser.

use emusen_crystal_client::shapes::{Moment, Picture, RewindReel, SessionInfo};
use emusen_kit_core::input::{UiButton, WalkAction};
use emusen_qt_models::help::{action_lines, entries, Screen};
use emusen_qt_models::cheats::Switch;
use emusen_qt_models::pause::{self, facts_of, Card, DiscFacts, Facts, Outcome, Page, PaneKind, SlotFact, Tile};
use emusen_qt_models::reel::{interval_for, marks_of, stops_of, Reel};

fn card(facts: Facts) -> Card {
    Card { facts, ..Card::default() }
}

fn shown(card: &Card) -> Vec<(String, String, bool, bool, bool)> {
    card.rows().into_iter().map(|r| (r.label, r.value, r.steps, r.opens, r.section_end)).collect()
}

fn at(card: &Card, label: &str) -> usize {
    card.rows().iter().position(|r| r.label == label).unwrap()
}

/// A reel of one moment with a picture every half second for `seconds`, at 60 frames a second, the present at its end.
fn reeling(seconds: u64) -> Facts {
    let held: Vec<u64> = (0..=seconds * 2).map(|i| 1000 + i * 30).collect();
    let now = *held.last().unwrap() + 10;
    Facts { held, now, rewind_seconds: seconds as f64, pictures: "image://session/1/".into(), ..Facts::default() }
}

fn saved(slots: &[u32]) -> Facts {
    let slots = (1..=8)
        .map(|slot| {
            let exists = slots.contains(&slot);
            SlotFact {
                slot,
                exists,
                when: if exists { format!("Sun 8 Nov, 21:4{slot}") } else { String::new() },
                picture: if exists { format!("image://session/1/file/s{slot}.png") } else { String::new() },
            }
        })
        .collect();
    Facts { slots, ..Facts::default() }
}

#[test]
fn the_first_page_holds_mistresss_rows_in_her_words() {
    let s = |t: &str| t.to_string();
    assert_eq!(
        shown(&card(Facts::default())),
        vec![
            (s("Resume"), s(""), false, false, false),
            (s("Rewind"), s(""), false, false, false),
            (s("Save State"), s("Slot 1 (Empty)"), true, false, false),
            (s("Load State"), s("Slot 1 (Empty)"), true, false, false),
            (s("Speed"), s("100%"), true, false, true),
            (s("Game Options"), s(""), false, true, false),
            (s("Leave"), s(""), false, true, false),
        ]
    );
    let three = Facts { slot: 3, rewind_seconds: 28.6, ..saved(&[3]) };
    let values: Vec<String> = card(three.clone()).rows().into_iter().map(|r| r.value).collect();
    assert_eq!(values[1..4], ["28 s", "Slot 3", "Slot 3"], "the reel's whole seconds and a saved slot");
    let withheld = Facts { rewind_why: Some("not kept for this engine".into()), rewind_seconds: 40.0, ..Facts::default() };
    assert_eq!(card(withheld).rows()[1].value, "not kept for this engine", "why it cannot open, before its seconds");
    assert_eq!(Facts::from_json(&three.to_json()), three, "the facts cross as plain data whole");
    assert_eq!(Facts::from_json(&reeling(4).to_json()), reeling(4));
    let c = card(Facts::default());
    assert_eq!((c.title("Cobalt Harbor (Synthetic)"), c.breadcrumb("Cobalt Harbor (Synthetic)")), ("Cobalt Harbor (Synthetic)".into(), String::new()));
    // A console started empty has no game the library names: the card is titled by its session's name (EmuSen_Qt.md §7.9).
    let mut console = Facts::default();
    console.cards.console = "PlayStation".into();
    assert_eq!(card(console).title(""), "PlayStation (no disc)");
}

#[test]
fn the_facts_are_read_as_mistress_reads_them() {
    let info = |capture: Option<bool>| SessionInfo { rewind_capture: capture, frame_rate_hz: 60.0, total_frames: 1810, ..SessionInfo::default() };
    let moment = |frame: u64, pictured: bool| Moment { frame, picture: pictured.then(Picture::default), ..Moment::default() };
    let reel = RewindReel { snapshot_bytes: 4096, moments: vec![moment(60, false), moment(600, true), moment(1800, true)], ..RewindReel::default() };
    let facts = facts_of(&info(Some(true)), Some(&reel));
    assert_eq!((facts.rewind_why.as_deref(), facts.rewind_seconds), (None, 29.0));
    assert_eq!((facts.held.as_slice(), facts.now, facts.hz), ([600, 1800].as_slice(), 1810, 60.0), "the moments with a picture and the present");
    let empty = RewindReel::default();
    assert_eq!(facts_of(&info(Some(true)), Some(&empty)).rewind_why.as_deref(), Some("nothing to go back to yet"));
    assert_eq!(facts_of(&info(Some(false)), Some(&reel)).rewind_why.as_deref(), Some("not kept for this engine"));
    let withheld = SessionInfo { rewind_withheld: Some("the core keeps no states".into()), ..info(Some(false)) };
    assert_eq!(facts_of(&withheld, None).rewind_why.as_deref(), Some("the core keeps no states"));
    assert_eq!((interval_for(60.0), interval_for(50.0), interval_for(59.94), interval_for(1.0)), (30, 25, 30, 1), "two snapshots a second");
}

#[test]
fn a_choice_a_step_and_b_answer_by_the_cards_rule() {
    let mut c = card(Facts::default());
    assert_eq!(c.choose(at(&c, "Resume")), Outcome::Resume);
    assert_eq!(c.choose(at(&c, "Leave")), Outcome::Shown);
    assert_eq!((c.page, c.title("Cobalt Harbor"), c.breadcrumb("Cobalt Harbor")), (Page::Leave, "Leave".into(), "Cobalt Harbor".into()));
    assert_eq!(c.choose(at(&c, "Back to Library")), Outcome::Library);
    assert_eq!(c.back(), Outcome::Shown);
    assert_eq!((c.page, c.current), (Page::First, 6), "B on Leave goes back to its row");
    assert_eq!(c.back(), Outcome::Resume, "B on the first page resumes");
    assert_eq!(c.choose(at(&c, "Rewind")), Outcome::Nothing, "a reel with nothing in it does not open");
    assert_eq!(c.choose(at(&c, "Game Options")), Outcome::Shown, "Game Options turns to its page");
    c.back();
    assert_eq!(c.act("resume"), Outcome::Resume, "Start's declared action resumes");

    let save = at(&c, "Save State");
    assert_eq!(c.step(save, -1, false), Outcome::Slot(8), "Left from slot 1 wraps to 8, as Mistress's slots do");
    assert_eq!(c.step(save, 1, false), Outcome::Slot(2));
    assert_eq!(c.choose(save), Outcome::Save(1), "A saves to the slot and closes the card");
    let load = at(&c, "Load State");
    assert_eq!(c.choose(load), Outcome::Nothing, "an empty slot loads nothing");
    let mut c = card(Facts { slot: 4, ..saved(&[4]) });
    assert_eq!(c.choose(load), Outcome::Load(4));
    let speed = at(&c, "Speed");
    assert_eq!((c.step(speed, 1, false), c.step(speed, -1, false), c.choose(speed)), (Outcome::Speed(300), Outcome::Speed(25), Outcome::Speed(300)));
    let mut fast = card(Facts { speed: 300, ..Facts::default() });
    assert_eq!(fast.step(speed, 1, false), Outcome::Nothing, "the fastest stays");
}

#[test]
fn save_and_load_show_three_slots_around_the_current_and_say_what_a_does() {
    let mut c = card(Facts { slot: 1, ..saved(&[2]) });
    c.focus(at(&c, "Save State"));
    let pane = c.pane();
    assert_eq!(pane.kind, PaneKind::Slots);
    let tile = |name: &str, when: &str, picture: &str, ringed: bool| Tile { picture: picture.into(), name: name.into(), when: when.into(), ringed };
    assert_eq!(
        pane.tiles,
        [tile("Slot 1", "Empty", "", true), tile("Slot 2", "Sun 8 Nov, 21:42", "image://session/1/file/s2.png", false), tile("Slot 3", "Empty", "", false)]
    );
    assert_eq!(pane.sentence, "A saves to Slot 1.");
    assert_eq!(c.help(), Screen::PauseSlots, "Change slot on the bar");
    c.facts.slot = 5;
    assert_eq!(c.pane().tiles.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Slot 4", "Slot 5", "Slot 6"], "the current in the middle");
    c.facts.slot = 8;
    assert_eq!(c.pane().tiles.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Slot 6", "Slot 7", "Slot 8"], "as near as the end allows");
    c.facts.slot = 2;
    assert_eq!(c.pane().sentence, "A saves to Slot 2, replacing it.");
    c.focus(at(&c, "Load State"));
    assert_eq!(c.pane().sentence, "A loads Slot 2.");
    c.facts.slot = 3;
    assert_eq!(c.pane().sentence, "Slot 3 is empty.");
    c.focus(at(&c, "Speed"));
    assert_eq!((c.pane().kind, c.help()), (PaneKind::None, Screen::Pause));
}

#[test]
fn the_rewind_row_shows_the_newest_pictures_or_why_it_cannot() {
    let mut c = card(reeling(28));
    c.focus(at(&c, "Rewind"));
    let pane = c.pane();
    assert_eq!(pane.kind, PaneKind::Reel);
    let names: Vec<&str> = pane.tiles.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["1 s ago", "0.5 s ago", "Now"], "the three newest, oldest first, named back from the newest");
    assert_eq!(pane.tiles[2].picture, format!("image://session/1/reel/{}", 1000 + 56 * 30));
    assert_eq!(pane.sentence, "28 s available. A opens the reel; Left and Right step through it.");
    let mut short = card(Facts { held: vec![100], now: 110, rewind_seconds: 0.2, ..reeling(0) });
    short.focus(1);
    assert_eq!(short.pane().sentence, "Under a second available. A opens the reel; Left and Right step through it.");
    let mut none = card(Facts { rewind_why: Some("nothing to go back to yet".into()), ..Facts::default() });
    none.focus(1);
    assert_eq!((none.pane().tiles.len(), none.pane().sentence), (0, "Rewind: nothing to go back to yet".to_string()));
}

#[test]
fn the_reel_opens_on_its_first_stop_steps_by_stops_and_goes_back() {
    let mut c = card(reeling(28));
    assert_eq!(c.choose(at(&c, "Rewind")), Outcome::Shown);
    assert_eq!((c.page, c.current, c.title("G"), c.breadcrumb("G")), (Page::Reel, 0, "Rewind".into(), "G".into()));
    let words = |c: &Card| c.rows().into_iter().map(|r| format!("{}|{}|{}", r.label, r.value, r.dimmed)).collect::<Vec<_>>();
    assert_eq!(words(&c), ["Go back to 1.7 s ago||false", "Moment|1.7 s ago|false", "Hold ◂ to scrub||true"]);
    assert_eq!(c.help(), Screen::PauseReel);
    let strip = |c: &Card| c.pane().tiles.iter().map(|t| format!("{}{}", t.name, if t.ringed { "*" } else { "" })).collect::<Vec<_>>();
    assert_eq!(strip(&c), ["Now", "1.7 s*", "4.2 s", "8.2 s", "12 s", "28 s"], "the present, the stops nearest 1.5, 4, 8 and 12 s, the oldest");
    let pane = c.pane();
    assert_eq!((pane.kind, pane.big.as_str()), (PaneKind::Moment, pane.tiles[1].picture.as_str()));
    assert_eq!(pane.sentence, "1.7 s ago. A goes back there; the moments after it are kept until you play on.");
    assert_eq!(c.step(1, 1, false), Outcome::Shown);
    assert_eq!(c.step(1, 1, false), Outcome::Shown);
    assert_eq!(c.step(1, 1, false), Outcome::Shown);
    assert_eq!(c.step(1, 1, false), Outcome::Shown);
    assert_eq!(c.rows()[1].value, "28 s ago", "28 s back is four presses from the first stop");
    assert_eq!(c.step(1, 1, false), Outcome::Nothing, "the oldest stays");
    assert_eq!(c.step(1, -1, true), Outcome::Shown);
    assert_eq!(strip(&c).last().unwrap(), "27 s*", "a moment scrubbed to stands in for the nearer stop");
    assert_eq!(c.stride(-1, false), Outcome::Shown);
    assert_eq!(c.rows()[1].value, "22 s ago", "a shoulder strides five seconds");
    assert_eq!(c.stride(-1, true), Outcome::Shown);
    assert_eq!((c.rows()[0].label.as_str(), c.choose(0)), ("Stay at Now", Outcome::Resume), "A at Now closes the card and changes nothing");
    c.stride(1, true);
    assert_eq!(c.choose(0), Outcome::RewindTo(1000), "A goes back to the moment's frame");
    assert_eq!(c.back(), Outcome::Shown);
    assert_eq!((c.page, c.current, c.reel.is_none()), (Page::First, 1, true), "B goes back to Rewind's row");
}

#[test]
fn the_reels_stops_follow_mistresss_rule() {
    let marks = marks_of(&[0, 30, 60, 90], 100, 60.0);
    assert_eq!(marks.iter().map(|m| m.frame).collect::<Vec<_>>(), [100, 90, 60, 30, 0], "newest first, the present first");
    assert_eq!(stops_of(&marks), [0, 4], "the moment nearest 1.5 s back is the oldest, so the strip is the present and it");
    assert!(Reel::open(marks_of(&[], 100, 60.0)).is_none(), "nothing before the present opens no reel");
}

#[test]
fn the_help_bar_and_the_declared_actions_are_mistresss() {
    let labels = |screen| entries(screen).iter().map(|(b, l, _)| (*b, *l)).collect::<Vec<_>>();
    assert_eq!(
        labels(Screen::Pause),
        [(UiButton::Accept, "Select"), (UiButton::Back, "Resume"), (UiButton::Screensaver, "Screenshot"), (UiButton::Menu, "Resume")]
    );
    assert_eq!(labels(Screen::PausePage)[..2], [(UiButton::Accept, "Choose"), (UiButton::Back, "Back")]);
    assert_eq!(labels(Screen::PauseSlots)[2], (UiButton::Left, "Change slot"));
    assert_eq!(labels(Screen::PauseReel), [(UiButton::Accept, "Go back"), (UiButton::Back, "Back"), (UiButton::Left, "Moment"), (UiButton::Screensaver, "Screenshot")]);
    let declared = WalkAction::from_lines(&action_lines(Screen::Pause));
    let keys: Vec<(&str, Option<UiButton>)> = declared.iter().map(|a| (a.key.as_str(), a.button)).collect();
    assert_eq!(keys, [("screenshot", Some(UiButton::Screensaver)), ("resume", Some(UiButton::Menu))]);
}

#[test]
fn leave_asks_each_end_first_on_the_card_forms_question_page() {
    let mut c = card(Facts::default());
    c.choose(at(&c, "Leave"));
    let labels: Vec<String> = c.rows().into_iter().map(|r| r.label).collect();
    assert_eq!(labels, ["Back to Library", "Restart Game...", "Quit Game...", "Quit EmuSen..."], "Mistress's LeaveRows");
    for (row, title, sentence, yes) in [
        (1, "Restart Game?", "The game starts again from the beginning. Progress since your last save is lost.", Outcome::Restart),
        (2, "Quit Game?", "The game closes and the library comes back.", Outcome::QuitGame),
        (3, "Quit EmuSen?", "The game closes, then EmuSen.", Outcome::QuitEmuSen),
    ] {
        assert_eq!(c.choose(row), Outcome::Shown);
        assert_eq!((c.title("G"), c.breadcrumb("G"), c.current), (title.to_string(), sentence.to_string(), 0), "No first");
        assert_eq!(c.rows().into_iter().map(|r| r.label).collect::<Vec<_>>(), ["No", "Yes"]);
        assert_eq!(c.choose(0), Outcome::Shown, "No goes back");
        assert_eq!((c.page, c.current), (Page::Leave, row), "on the row that asked");
        c.choose(row);
        assert_eq!(c.back(), Outcome::Shown, "B goes back too");
        assert_eq!((c.page, c.current), (Page::Leave, row));
        c.choose(row);
        assert_eq!(c.choose(1), yes);
        c.back();
    }
}

fn row(path: &str, title: &str, cover: &str) -> emusen_qt_models::library::GameRow {
    emusen_qt_models::library::GameRow { path: path.into(), system: "tst".into(), title: title.into(), cover: cover.into(), ..Default::default() }
}

/// A game of two discs, the first in, with another game of its console in the library.
fn two_discs() -> Card {
    let discs = DiscFacts { count: 2, index: Some(0), unread: false, can_change: true, lid_open: false };
    let facts = Facts { path: "/g/Basalt Run.cue".into(), system: "tst".into(), discs, ..Facts::default() };
    let shelf = vec![row("/g/Amber Coast.cue", "Amber Coast", "file:///c/amber.png"), row("/g/Basalt Run.cue", "Basalt Run", "file:///c/basalt.png")];
    Card { facts, shelf, ..Card::default() }
}

#[test]
fn game_options_holds_mistresss_rows_and_memory_cards_where_the_drive_changes() {
    let mut c = card(Facts::default());
    assert_eq!(c.choose(at(&c, "Game Options")), Outcome::Shown);
    assert_eq!((c.page, c.title("G"), c.breadcrumb("G"), c.help()), (Page::Options, "Game Options".into(), "G".into(), Screen::PausePage));
    let rows = |c: &Card| c.rows().into_iter().map(|r| format!("{}{}", r.label, if r.opens { " ▸" } else { "" })).collect::<Vec<_>>();
    assert_eq!(rows(&c), ["Controllers ▸", "Display ▸", "Sound ▸"], "a game with no cheats: no Cheats row");
    assert_eq!(c.back(), Outcome::Shown);
    assert_eq!((c.page, c.current), (Page::First, 5), "B back to Game Options' row");
    let mut disc = two_discs();
    disc.choose(at(&disc, "Game Options"));
    assert_eq!(rows(&disc).last().unwrap(), "Memory Cards ▸", "a console with a drive has its cards");
}

#[test]
fn cheats_lists_the_games_cheats_each_a_switch_that_turns_at_once() {
    let words = |c: &Card| c.rows().into_iter().map(|r| format!("{} | {}{}", r.label, r.value, if r.steps { " ◂▸" } else { "" })).collect::<Vec<_>>();
    let mut none = card(Facts::default());
    none.choose(at(&none, "Game Options"));
    assert!(none.rows().iter().all(|r| r.key != pause::CHEATS), "a game with no cheats has no Cheats row");
    assert_eq!(none.rows()[0].key, pause::CONTROLLERS, "Controllers first");
    let cheats = vec![Switch { description: "Infinite lives".into(), on: true }, Switch { description: "Moon jump".into(), on: false }];
    let facts = Facts { cheats, ..Facts::default() };
    assert_eq!(Facts::from_json(&facts.to_json()), facts, "the cheats cross to the card whole");
    let mut c = card(facts);
    c.choose(at(&c, "Game Options"));
    assert_eq!((c.rows()[0].key, c.rows()[0].dimmed, c.rows()[0].opens), (pause::CHEATS, false, true), "with cheats, Cheats first, opening its page");
    assert_eq!(c.choose(0), Outcome::Shown);
    assert_eq!((c.page, c.title("G"), c.breadcrumb("G"), c.help()), (Page::Cheats, "Cheats".into(), "G".into(), Screen::PausePage));
    assert_eq!(words(&c), ["Infinite lives | On ◂▸", "Moon jump | Off ◂▸"]);
    assert_eq!(c.choose(1), Outcome::Cheat { index: 1, on: true }, "A switches it on");
    assert_eq!(words(&c)[1], "Moon jump | On ◂▸", "shown at once");
    assert_eq!(c.step(0, 1, false), Outcome::Cheat { index: 0, on: false }, "Right switches it off");
    assert_eq!(c.step(0, -1, false), Outcome::Cheat { index: 0, on: true }, "Left back on");
    assert_eq!(c.page, Page::Cheats, "the card stays");
    assert_eq!(c.back(), Outcome::Shown);
    assert_eq!((c.page, c.current), (Page::Options, 0), "B back to Cheats' row");
}

#[test]
fn change_disc_lists_the_games_discs_the_consoles_others_and_the_tray() {
    let mut c = two_discs();
    let first: Vec<(String, bool)> = c.rows().into_iter().map(|r| (r.label, r.section_end)).collect();
    assert_eq!(first[5], ("Change Disc".into(), true), "Change Disc after Speed, ending the section before Game Options");
    assert!(!first[4].1);
    assert_eq!(c.choose(at(&c, "Change Disc")), Outcome::Shown);
    assert_eq!((c.page, c.title("Basalt Run"), c.help()), (Page::Disc, "Change Disc".into(), Screen::PauseDisc));
    let rows: Vec<String> = c.rows().into_iter().map(|r| format!("{}|{}", r.label, r.value)).collect();
    assert_eq!(rows, ["Basalt Run (Disc 1)|Inserted", "Basalt Run (Disc 2)|", "Amber Coast|", "Eject disc|"]);
    let pane = c.pane();
    assert_eq!((pane.kind, pane.big.as_str(), pane.title.as_str()), (PaneKind::Cover, "file:///c/basalt.png", "Basalt Run, Disc 1 of 2"));
    assert_eq!(pane.sentence, "In the console now. B goes back.");
    c.focus(1);
    assert_eq!(c.pane().sentence, "A swaps to this disc, as the console sees it.");
    assert_eq!(c.choose(1), Outcome::ChangeDisc(1));
    assert_eq!(c.choose(0), Outcome::Resume, "the disc already in changes nothing");
    c.focus(2);
    assert_eq!((c.pane().title.as_str(), c.pane().big.as_str()), ("Amber Coast", "file:///c/amber.png"));
    assert_eq!(c.choose(2), Outcome::InsertDisc(0));
    assert_eq!(c.others()[0].path, "/g/Amber Coast.cue");
    c.focus(3);
    assert_eq!((c.pane().kind, c.pane().sentence.as_str()), (PaneKind::Sentence, "A takes the disc out and leaves none in, as the console sees it."));
    assert_eq!(c.choose(3), Outcome::Eject);
    assert_eq!(c.back(), Outcome::Shown);
    assert_eq!((c.page, c.current), (Page::First, 5), "B back to Change Disc's row");
    let mut single = two_discs();
    single.facts.discs = DiscFacts { count: 1, index: None, unread: false, can_change: true, lid_open: true };
    single.choose(at(&single, "Change Disc"));
    let rows: Vec<String> = single.rows().into_iter().map(|r| format!("{}|{}", r.label, r.value)).collect();
    assert_eq!(rows, ["Basalt Run|", "Amber Coast|"], "a single disc by the game's name, no tray with none in");
    // An index the runtime gave that this program cannot read: no disc said to be in, each said not known, the tray offered.
    let mut unread = two_discs();
    unread.facts.discs = DiscFacts { count: 2, index: None, unread: true, can_change: true, lid_open: false };
    let unread = card(Facts::from_json(&unread.facts.to_json()));
    let mut unread = Card { shelf: two_discs().shelf, ..unread };
    unread.choose(at(&unread, "Change Disc"));
    let rows: Vec<String> = unread.rows().into_iter().map(|r| format!("{}|{}", r.label, r.value)).collect();
    assert_eq!(rows, ["Basalt Run (Disc 1)|Not known", "Basalt Run (Disc 2)|Not known", "Amber Coast|", "Eject disc|"]);
    assert_eq!(Facts::from_json(&two_discs().facts.to_json()), two_discs().facts, "the drive crosses as plain data");
}

#[test]
fn swap_players_is_offered_with_a_second_player_where_the_page_has_room() {
    let two = Facts { second_player: true, ..Facts::default() };
    let mut c = card(two.clone());
    let labels: Vec<String> = c.rows().into_iter().map(|r| r.label).collect();
    assert_eq!(labels[5], "Swap Players 1 and 2");
    assert_eq!(c.choose(5), Outcome::SwapPlayers);
    let mut disc = two_discs();
    disc.facts.second_player = true;
    assert!(!disc.rows().iter().any(|r| r.label.starts_with("Swap")), "eight rows at most: the drive's row leaves no room");
    assert_eq!(Facts::from_json(&two.to_json()), two);
}

#[test]
fn guide_chords_mean_save_load_and_a_screenshot_of_the_slot() {
    use emusen_qt_models::pause::guide_chord;
    assert_eq!(guide_chord(UiButton::Up, 3), Outcome::Save(3));
    assert_eq!(guide_chord(UiButton::Down, 3), Outcome::Load(3));
    assert_eq!(guide_chord(UiButton::PageDown, 3), Outcome::Screenshot);
    assert_eq!(guide_chord(UiButton::Left, 3), Outcome::Nothing);
}

#[test]
fn the_reels_shoulders_and_triggers_are_mistresss() {
    let mut c = card(reeling(28));
    assert_eq!(c.shoulder(UiButton::PageUp), Outcome::Nothing, "only the reel's page strides");
    c.choose(at(&c, "Rewind"));
    assert_eq!(c.shoulder(UiButton::PageUp), Outcome::Shown);
    assert_eq!(c.rows()[1].value, "6.7 s ago", "the left shoulder five seconds further back");
    c.shoulder(UiButton::PageDown);
    assert_eq!(c.rows()[1].value, "1.7 s ago", "the right five seconds nearer");
    c.shoulder(UiButton::First);
    assert_eq!(c.rows()[1].value, "28 s ago", "the left trigger the oldest");
    c.shoulder(UiButton::Last);
    assert_eq!(c.rows()[0].label, "Stay at Now", "the right trigger the present");
}

#[test]
fn eclipse_pause_card_breadcrumbs_dividers_subtitle_help_and_slot_when() {
    use emusen_qt_models::game_page::short_when;
    assert_eq!(short_when((2026, 11, 25), (2026, 11, 25), "8:40 PM"), "8:40 PM");
    assert_eq!(short_when((2026, 11, 8), (2026, 11, 25), "8:40 PM"), "8 November");
    assert_eq!(short_when((2025, 11, 8), (2026, 11, 25), "8:40 PM"), "8 November 2025");

    let mut facts = saved(&[1, 2]);
    facts.slot = 2;
    facts.path = "/g/Tower Set.cue".into();
    facts.system = "psx".into();
    facts.discs = DiscFacts { count: 3, index: Some(0), unread: false, can_change: true, lid_open: false };
    facts.cheats = vec![Switch { description: "Infinite lives".into(), on: false }];
    facts.slot_when.insert(1, "8:40 PM".into());
    facts.slot_when.insert(2, "8 November".into());
    assert_eq!(Facts::from_json(&facts.to_json()), facts, "slot_when survives JSON round-trip");

    let shelf = vec![
        row("/g/Tower Set.cue", "Tower Set", "file:///c/tower.png"),
        row("/g/Glass Orchard.cue", "Glass Orchard", "file:///c/glass.png"),
        row("/g/Ninth Lantern.cue", "Ninth Lantern", "file:///c/ninth.png"),
        row("/g/Saltwater Kings.cue", "Saltwater Kings", "file:///c/salt.png"),
    ];
    let mut c = Card { facts, shelf, eclipse: true, ..Card::default() };

    // Eclipse 2.0 First page: Take Screenshot after Speed, divider after Take Screenshot, zero floating pane, 8-slot drawer labels.
    let first_ends: Vec<(String, bool)> = c.rows().into_iter().map(|r| (r.label, r.section_end)).collect();
    assert_eq!(first_ends[4], ("Cheat Search".into(), false));
    assert_eq!(first_ends[5], ("Speed".into(), false));
    assert_eq!(first_ends[6], ("Take Screenshot".into(), true));
    assert_eq!(first_ends[7], ("Change Disc".into(), false));
    assert_eq!(first_ends[8], ("Core Options".into(), false));
    assert_eq!(c.breadcrumb_for("Tower Set", "PlayStation"), "Paused · PlayStation");
    assert_eq!(c.subtitle(), "");
    c.focus(at(&c, "Load State"));
    assert_eq!(c.help(), Screen::Pause, "Eclipse Pause keeps 4-entry bar on Save/Load");
    assert_eq!(c.position_line(), "3 of 11");
    assert_eq!(c.pane().kind, PaneKind::None, "Eclipse 2.0 keeps Pause inside left drawer without floating pane");
    let root_labels = c.drawer_labels_for("PlayStation");
    assert_eq!(root_labels["rowMeta"][8]["description"], "Configure active core settings, categories & hints");
    assert_eq!(c.choose(at(&c, "Core Options")), Outcome::CoreOptions);
    c.open_load_slots();
    let labels = c.drawer_labels_for("PlayStation");
    let grid = labels["slotsGrid"].as_array().expect("8-slot grid");
    assert_eq!(grid.len(), 8);
    assert_eq!(grid[0]["when"], "8:40 PM");
    assert_eq!(grid[1]["when"], "8 November");
    assert_eq!(grid[2]["when"], "Empty");
    // Fallback to SlotFact.when when slot_when has no entry for a slot.
    c.facts.slot_when.remove(&1);
    let labels_fb = c.drawer_labels_for("PlayStation");
    assert_eq!(labels_fb["slotsGrid"][0]["when"], "Sun 8 Nov, 21:41");
    c.back();

    // #35 Game Options: 7 rows with Cheats, Memory Cards, Core Options, and Eclipse System & Debug.
    c.choose(at(&c, "Game Options"));
    assert_eq!(c.breadcrumb_for("Tower Set", "PlayStation"), "Paused · PlayStation · Tower Set");
    assert_eq!(c.position_line(), "1 of 7");
    assert_eq!(c.help(), Screen::PausePage);
    let opts = c.rows();
    assert_eq!(opts[opts.len() - 2].key, pause::CORE_OPTIONS);
    assert_eq!(opts[opts.len() - 1].key, pause::SYSTEM_DEBUG);
    assert_eq!(c.choose(opts.len() - 2), Outcome::CoreOptions);
    assert_eq!(c.choose(opts.len() - 1), Outcome::SystemDebug);
    c.back();

    // #36 Leave and #37 Ask: divider after Back to Library, subtitle under heading on Ask.
    c.choose(at(&c, "Leave"));
    assert_eq!(c.rows()[0].section_end, true);
    assert_eq!(c.position_line(), "1 of 4");
    c.choose(at(&c, "Quit Game..."));
    assert_eq!(c.title("Tower Set"), "Quit Game?");
    assert_eq!(c.breadcrumb_for("Tower Set", "PlayStation"), "Paused · PlayStation · Tower Set");
    assert_eq!(c.subtitle(), "The game closes and the library comes back.");
    assert_eq!(c.position_line(), "1 of 2");
    assert_eq!(c.help(), Screen::PausePage);
    c.back();
    c.back();

    // #38 Change Disc: dividers after own discs (index 2) and before Eject disc (index 5).
    c.choose(at(&c, "Change Disc"));
    c.focus(1);
    let disc_ends: Vec<(String, bool)> = c.rows().into_iter().map(|r| (r.label, r.section_end)).collect();
    assert_eq!(disc_ends[2], ("Tower Set (Disc 3)".into(), true));
    assert_eq!(disc_ends[5], ("Saltwater Kings".into(), true));
    assert_eq!(disc_ends[6], ("Eject disc".into(), false));
    assert_eq!(c.breadcrumb_for("Tower Set", "PlayStation"), "Paused · PlayStation · Tower Set");
    assert_eq!(c.position_line(), "2 of 7");
    assert_eq!(c.help(), Screen::PauseDisc);
}

#[test]
fn eclipse_pause_subpages_match_boards_39_to_43_and_preserve_reference_card() {
    use emusen_crystal_client::shapes::SettingRow;
    use emusen_qt_models::cards::{Card as MediaCard, Medium, Slot};
    use emusen_qt_models::pause::CardFacts;
    use emusen_qt_models::settings_card::CardRows;
    use emusen_qt_models::settings_controllers::GameRow;
    use std::collections::BTreeMap;

    let mut drawer_cards: Vec<MediaCard> = (1..=5)
        .map(|i| MediaCard {
            path: format!("/cards/Card {i}.mcd"),
            name: format!("Card {i}"),
            label: format!("Card {i}"),
            games_own: false,
            held_by: (i <= 2).then(|| "Tower Set".to_owned()),
        })
        .collect();
    let medium = Medium {
        medium: "psx.card".into(),
        title: "Memory Card".into(),
        noun: "Card".into(),
        noun_in_text: "card".into(),
        mode: "named".into(),
        mode_key: "Cards".into(),
        slots: vec![
            Slot { label: "Slot 1".into(), name: "Card 1".into(), path: "/cards/Card 1.mcd".into() },
            Slot { label: "Slot 2".into(), name: "Card 2".into(), path: "/cards/Card 2.mcd".into() },
        ],
        cards: drawer_cards.clone(),
        ..Medium::default()
    };
    let schema = vec![
        SettingRow {
            key: "Cards".into(),
            label: "Mode".into(),
            kind: "choice".into(),
            default: Some("named".into()),
            choices: Some(vec!["named".into(), "shared".into()]),
            choice_labels: Some(vec!["Named".into(), "Shared".into()]),
            ..SettingRow::default()
        },
        SettingRow {
            key: "Card1".into(),
            label: "Slot 1".into(),
            kind: "choice".into(),
            default: Some("Card 1".into()),
            choices: Some(vec!["Card 1".into(), "Card 2".into()]),
            shown_with: Some(emusen_crystal_client::shapes::ShownWith { key: "Cards".into(), value: "named".into() }),
            ..SettingRow::default()
        },
    ];
    let mut c = Card {
        facts: Facts {
            path: "/g/Tower Set.cue".into(),
            system: "psx".into(),
            discs: DiscFacts { count: 1, index: Some(0), unread: false, can_change: true, lid_open: false },
            cards: CardFacts { console: "PlayStation".into(), media: vec![medium.clone()], schema, values: BTreeMap::new() },
            ..Facts::default()
        },
        eclipse: true,
        ..Card::default()
    };
    c.controllers = vec![
        GameRow {
            key: "seat1".into(),
            label: "Player 1".into(),
            value: "Wireless Controller".into(),
            steps: true,
            sentence: "Player 1 plays on the Wireless Controller, with the Default profile.".into(),
            muted: "seat_muted".into(),
            muted_eclipse: "The controller player 1 plays on.".into(),
            ..GameRow::default()
        },
        GameRow { key: "gbindings".into(), label: "Bindings".into(), opens: true, section_end: true, ..GameRow::default() },
        GameRow { key: "gswap".into(), label: "Swap Players".into(), dimmed: true, ..GameRow::default() },
    ];

    // Eclipse 2.0 Controllers: stays in left drawer (no floating pane), exposes live console bindings overlay metadata; reference keeps pane.
    c.act(pause::OPTIONS);
    c.choose(at(&c, "Controllers"));
    assert_eq!(c.breadcrumb_for("Tower Set", "PlayStation"), "Tower Set · Game Options");
    assert_eq!(c.help(), Screen::PausePageValue);
    assert_eq!(c.pane().kind, PaneKind::None);
    let ctrl_labels = c.drawer_labels_for("PlayStation");
    assert_eq!(ctrl_labels["pageKind"], "controllers");
    assert_eq!(ctrl_labels["ctrlOverlayTitle"], "LIVE CONSOLE BINDINGS OVERLAY (PlayStation)");
    assert!(!c.rows()[0].section_end && c.rows()[1].section_end);
    c.focus(1);
    assert_eq!(c.help(), Screen::PausePage);
    c.focus(0);
    c.eclipse = false;
    assert_eq!(c.pane().muted, "seat_muted");
    assert!(!c.rows()[1].section_end);
    c.eclipse = true;
    c.back();

    // Display: subtitle, preview badge, no floating pane on Display root or Shader levers in Eclipse; reference keeps sentence pane.
    c.choose(at(&c, "Display"));
    c.take_settings(CardRows {
        page: "display".into(),
        title: String::new(),
        focus: 0,
        rows: vec![
            GameRow { key: "shader".into(), label: "Shader".into(), value: "Balanced".into(), steps: true, opens: true, ..GameRow::default() },
            GameRow { key: "shaderlevers".into(), label: "Shader levers".into(), opens: true, sentence: "Levers".into(), ..GameRow::default() },
        ],
    });
    assert_eq!(c.breadcrumb_for("Tower Set", "PlayStation"), "Tower Set · Game Options");
    assert_eq!(c.subtitle_for("PlayStation"), "The PlayStation's active shader, drawn on the paused frame behind the card: Balanced.");
    assert_eq!(c.badge("Tower Set"), "Tower Set · Balanced");
    assert_eq!(c.pane().kind, PaneKind::None);
    assert_eq!(c.help(), Screen::PausePageValue);
    c.take_settings(CardRows {
        page: "display".into(),
        title: "Shader levers".into(),
        focus: 0,
        rows: vec![GameRow { key: "gamma".into(), label: "Tube gamma".into(), value: "2.4".into(), steps: true, sentence: "Gamma".into(), ..GameRow::default() }],
    });
    assert_eq!(c.breadcrumb_for("Tower Set", "PlayStation"), "Tower Set · Display");
    assert_eq!(c.subtitle_for("PlayStation"), "");
    assert_eq!(c.badge("Tower Set"), "");
    assert_eq!(c.pane().kind, PaneKind::None);
    c.eclipse = false;
    assert_eq!((c.subtitle(), c.badge("Tower Set"), c.pane().kind), (String::new(), String::new(), PaneKind::Sentence));
    c.eclipse = true;
    c.take_settings(CardRows::default());
    c.back();

    // Sound: reference card shows sentence pane; Eclipse keeps Volume slider inline in the left drawer.
    c.choose(at(&c, "Sound"));
    for val in ["0%", "20%", "40%", "60%", "80%", "100%"] {
        c.take_settings(CardRows {
            page: "sound".into(),
            title: String::new(),
            focus: 0,
            rows: vec![
                GameRow { key: "volume".into(), label: "Volume".into(), value: val.into(), steps: true, sentence: "S".into(), muted: "M".into(), ..GameRow::default() },
                GameRow { key: "output".into(), label: "Output".into(), value: "System default".into(), opens: true, sentence: "O".into(), ..GameRow::default() },
            ],
        });
        assert_eq!(c.pane().kind, PaneKind::None, "eclipse sound stays inside drawer");
        c.eclipse = false;
        let pane = c.pane();
        assert_eq!((pane.kind, pane.bars), (PaneKind::Sentence, 0), "reference volume {val}");
        c.eclipse = true;
    }
    c.focus(1);
    assert_eq!(c.help(), Screen::PausePage);
    c.eclipse = false;
    assert_eq!((c.pane().kind, c.pane().bars), (PaneKind::Sentence, 0));
    c.eclipse = true;
    c.back();

    // Memory Cards & Drawer: Slot 2 divider, Eclipse drawer stays single-column while reference keeps sentence pane.
    c.choose(at(&c, "Memory Cards"));
    assert_eq!(c.breadcrumb_for("Tower Set", "PlayStation"), "Tower Set · Game Options");
    assert_eq!(c.rows().iter().map(|r| r.section_end).collect::<Vec<_>>(), [false, true, false, false]);
    assert_eq!(c.pane().kind, PaneKind::None);
    c.eclipse = false;
    assert_eq!(c.pane().sentence, "Card 1 is in Slot 1. Left and Right choose another card; it goes in when the game next starts.");
    c.eclipse = true;
    c.choose(at(&c, "Cards"));
    assert_eq!(c.breadcrumb_for("Tower Set", "PlayStation"), "Tower Set · Memory Cards");
    assert_eq!(c.help(), Screen::PausePage);
    assert_eq!(c.pane().kind, PaneKind::None);
    assert_eq!(c.rows().len(), 5);
    c.facts.cards.media[0].cards = drawer_cards.drain(..3).collect();
    assert_eq!(c.rows().len(), 3);
    c.eclipse = false;
    assert_eq!(c.pane().kind, PaneKind::Sentence);
    c.eclipse = true;
}

#[test]
fn rewind_and_load_mark_dimmed_only_when_unavailable() {
    let unavailable = card(Facts { rewind_why: Some("Not running".into()), slots: Vec::new(), ..Facts::default() });
    let rows = unavailable.rows();
    assert!(rows.iter().find(|r| r.key == pause::REWIND).unwrap().dimmed);
    assert!(rows.iter().find(|r| r.key == pause::LOAD).unwrap().dimmed);
    let available = card(Facts {
        slot: 1,
        rewind_why: None,
        slots: vec![SlotFact { slot: 1, exists: true, ..SlotFact::default() }],
        ..Facts::default()
    });
    let rows = available.rows();
    assert!(!rows.iter().find(|r| r.key == pause::REWIND).unwrap().dimmed);
    assert!(!rows.iter().find(|r| r.key == pause::LOAD).unwrap().dimmed);
}

#[test]
fn eclipse_first_page_includes_cheat_search_quick_strip_and_rewind_window() {
    let mut c = Card {
        eclipse: true,
        facts: Facts {
            slot: 2,
            held: vec![60, 120, 180],
            now: 240,
            hz: 60.0,
            rewind_seconds: 3.0,
            slots: vec![SlotFact { slot: 2, exists: true, when: "Sun".into(), ..SlotFact::default() }],
            ..Facts::default()
        },
        ..Card::default()
    };
    let rows = c.rows();
    let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Resume", "Save State", "Load State", "Rewind", "Cheat Search", "Speed", "Take Screenshot", "Core Options", "Game Options", "Leave"]);
    let cs = rows.iter().find(|r| r.key == pause::CHEAT_SEARCH).unwrap();
    assert_eq!(cs.value, "Search");
    assert!(cs.opens);

    c.cheat_search_active = true;
    c.cheat_search_hits = 12;
    c.cheat_search_frozen = 2;
    let updated = c.rows();
    assert_eq!(updated.iter().find(|r| r.key == pause::CHEAT_SEARCH).unwrap().value, "12 Hits · 2 Frozen");

    assert_eq!(c.act(pause::REWIND), Outcome::RewindWindow);
    assert_eq!(c.act(pause::CHEAT_SEARCH), Outcome::CheatSearch);
    assert_eq!(c.act(pause::SCREENSHOT), Outcome::Screenshot);

    // Save/Load State open 8-slot grids inside the Eclipse drawer.
    assert_eq!(c.act(pause::SAVE), Outcome::Shown);
    assert_eq!(c.page, pause::Page::SaveSlots);
    assert_eq!(c.rows().len(), 8);
    assert_eq!(c.choose(2), Outcome::Save(3));
    c.back();
    assert_eq!(c.page, pause::Page::First);
    c.open_load_slots();
    assert_eq!(c.page, pause::Page::LoadSlots);
    assert_eq!(c.choose(1), Outcome::Load(2));
    c.back();
    assert_eq!(c.first_free_slot(), 1);

    // Master Cheats Switch and Apply Cheats prepend Eclipse Cheats subpage with staged semantics.
    c.facts.cheats = vec![Switch { description: "Infinite HP".into(), on: true }];
    c.act(pause::OPTIONS);
    c.choose(at(&c, "Cheats"));
    assert_eq!(c.rows()[0].key, pause::MASTER_CHEATS);
    assert_eq!(c.rows()[0].value, "On");
    assert_eq!(c.rows()[1].key, pause::APPLY_CHEATS);
    assert_eq!(c.rows()[1].label, "Apply Cheats");
    assert_eq!(c.choose(0), Outcome::Staged);
    assert_eq!(c.rows()[1].label, "Apply Cheats (1)");
    assert_eq!(c.choose(1), Outcome::ApplyCheats { enabled: vec![true], master: false });
    assert_eq!(c.rows()[1].label, "Apply Cheats");
    c.back();
    c.back();

    // Guide + Options/Back triggers RewindWindow chord.
    assert_eq!(pause::guide_chord(UiButton::Options, 1), Outcome::RewindWindow);
    assert_eq!(pause::guide_chord(UiButton::Back, 1), Outcome::RewindWindow);

    assert_eq!(c.quick_strip_json()["rangeLabel"], "Slots 1\u{2013}3");
    c.quick_strip_step(1);
    assert_eq!(c.quick_strip_json()["rangeLabel"], "Slots 4\u{2013}6");
    c.quick_strip_step(1);
    assert_eq!(c.quick_strip_json()["rangeLabel"], "Slots 7\u{2013}8");
    c.quick_strip_step(1);
    assert_eq!(c.quick_strip_json()["rangeLabel"], "Slots 1\u{2013}3");

    let one_mark = Card {
        eclipse: true,
        facts: Facts { held: Vec::new(), now: 120, hz: 60.0, ..Facts::default() },
        ..Card::default()
    };
    assert!(one_mark.rows().iter().find(|r| r.key == pause::REWIND).unwrap().dimmed);
    let mut one_mut = one_mark;
    assert_eq!(one_mut.act(pause::REWIND), Outcome::Nothing);
}

#[test]
fn eclipse_v2_overlays_resume_pick_slot_home_card_start_console_list_card_and_reel() {
    use emusen_qt_models::card::pages_of;
    use emusen_qt_models::{home_card, list_card, reel, resume};

    assert_eq!(resume::answer(2), resume::Answer::PickSlot);

    // Eclipse Quick Menu exposes Start Console when startable consoles exist.
    let home = pages_of(home_card::CARD).unwrap();
    let f = serde_json::json!({
        "startable": [{ "console": "PlayStation", "name": "PlayStation", "engine": "Diamond", "firmware": "", "system": "psx", "libretro": false }]
    });
    let eclipse_home = home.page_for(home_card::FIRST, &f, true);
    assert_eq!(eclipse_home.title, "EmuSen Quick Menu");
    let start_row = eclipse_home.rows.iter().find(|r| r.key == home_card::START_CONSOLE).expect("Start Console row");
    assert_eq!(start_row.value, "1 System");

    // Eclipse List Card uses LIBRARY OPTIONS breadcrumb.
    let list = pages_of(list_card::CARD).unwrap();
    let lf = serde_json::json!({ "section": "All", "count": "8 games", "sort": "Name", "filter": "", "letter": "A", "letters": "A" });
    assert_eq!(list.page_for(list_card::FIRST, &lf, true).breadcrumb, "LIBRARY OPTIONS");
    assert_eq!(list.page_for(list_card::FILTER, &lf, true).breadcrumb, "LIBRARY OPTIONS");

    // RewindWindow emits milestone flags and Save State to Slot label.
    let mut r = reel::RewindWindow::open(&[60, 120, 180, 240, 300], 360, 60.0).expect("rewind window");
    r.select(2);
    let view = r.to_json("", "Tower Set", 60.0);
    assert_eq!(view["labels"]["saveSlot"], "Save State to Slot\u{2026}");
    let items = view["filmstrip"].as_array().expect("filmstrip");
    assert!(items.iter().any(|it| it["milestone"] == true), "milestone markers present");
}

#[test]
fn eclipse_rewind_unavailable_uses_compact_badge_and_capitalized_reason_subtitle() {
    let long_why = "a snapshot of 32 MB takes 24 ms, longer than a frame";
    let c = Card {
        eclipse: true,
        facts: Facts { rewind_why: Some(long_why.into()), rewind_seconds: 40.0, ..Facts::default() },
        ..Card::default()
    };
    let rows = c.rows();
    assert_eq!(rows[3].key, pause::REWIND);
    assert_eq!(rows[3].value, "Unavailable");
    assert!(rows[3].dimmed);
    let labels = c.drawer_labels_for("PlayStation");
    assert_eq!(labels["rowMeta"][3]["description"], "A snapshot of 32 MB takes 24 ms, longer than a frame");

    let short = Card {
        eclipse: true,
        facts: Facts { rewind_why: Some("not kept for this engine".into()), ..Facts::default() },
        ..Card::default()
    };
    assert_eq!(short.rows()[3].value, "Unavailable");
    assert_eq!(short.drawer_labels_for("PlayStation")["rowMeta"][3]["description"], "Not kept for this engine");

    let available = Card {
        eclipse: true,
        facts: Facts { held: vec![60, 120], now: 180, hz: 60.0, rewind_seconds: 12.0, ..Facts::default() },
        ..Card::default()
    };
    assert_eq!(available.rows()[3].value, "12 s");
    assert!(!available.rows()[3].dimmed);
    assert_eq!(available.drawer_labels_for("PlayStation")["rowMeta"][3]["description"], "Preview captured states & scrub timeline");

    let reference = card(Facts { rewind_why: Some(long_why.into()), ..Facts::default() });
    assert_eq!(reference.rows()[1].value, long_why);
}

#[test]
fn eclipse_pause_cheats_stages_toggles_discards_on_back_and_commits_on_apply() {
    let cheats = vec![
        Switch { description: "Infinite lives".into(), on: true },
        Switch { description: "Moon jump".into(), on: false },
    ];
    let mut c = Card {
        eclipse: true,
        facts: Facts { cheats, master_cheats: true, ..Facts::default() },
        ..Card::default()
    };
    c.act(pause::OPTIONS);
    c.choose(at(&c, "Cheats"));
    assert_eq!(c.page, Page::Cheats);
    assert_eq!(c.help(), Screen::PauseCheats);
    assert_eq!(c.rows()[0].key, pause::MASTER_CHEATS);
    assert_eq!(c.rows()[1].key, pause::APPLY_CHEATS);
    assert_eq!(c.rows()[1].label, "Apply Cheats");
    assert_eq!(c.rows()[1].section_end, true);
    assert_eq!(c.rows()[2].key, pause::CHEAT);
    assert_eq!(c.rows()[2].label, "Infinite lives");
    assert_eq!(c.rows()[3].key, pause::CHEAT);
    assert_eq!(c.rows()[3].label, "Moon jump");
    assert_eq!(c.rows()[3].section_end, true);
    assert_eq!(c.drawer_labels_for("SNES")["pendingApply"], false);
    assert_eq!(c.drawer_labels_for("SNES")["autoSaveLabel"], "Cheats Synced");
    assert_eq!(c.drawer_labels_for("SNES")["rowMeta"][1]["isPrimaryAction"], true);

    // Toggling CHEAT and MASTER_CHEATS stages changes locally without emitting Outcome::Cheat.
    assert_eq!(c.choose(3), Outcome::Staged);
    assert_eq!(c.step(0, 1, false), Outcome::Staged);
    assert!(c.cheats_dirty());
    assert_eq!(c.cheats_pending_count(), 2);
    assert_eq!(c.rows()[0].value, "Off");
    assert_eq!(c.rows()[1].label, "Apply Cheats (2)");
    assert_eq!(c.rows()[3].value, "On");
    let labels = c.drawer_labels_for("SNES");
    assert_eq!(labels["pendingApply"], true);
    assert_eq!(labels["autoSaveLabel"], "Pending Apply");
    assert_eq!(labels["closeHint"], "[Y] Apply Cheats  \u{00B7}  [B] Back");
    assert_eq!(c.facts.cheats[1].on, false, "committed facts unchanged before Apply");
    assert_eq!(c.facts.master_cheats, true, "committed master unchanged before Apply");

    // Back discards staged changes and restores committed facts cleanly.
    assert_eq!(c.back(), Outcome::Shown);
    assert_eq!(c.page, Page::Options);
    assert!(!c.cheats_dirty());
    c.choose(at(&c, "Cheats"));
    assert_eq!(c.rows()[0].value, "On");
    assert_eq!(c.rows()[1].label, "Apply Cheats");
    assert_eq!(c.rows()[3].value, "Off");

    // Applying via row 1 (A) commits staged toggle and clears dirty badge.
    assert_eq!(c.choose(3), Outcome::Staged);
    assert_eq!(c.choose(1), Outcome::ApplyCheats { enabled: vec![true, true], master: true });
    assert!(!c.cheats_dirty());
    assert_eq!(c.facts.cheats[1].on, true);
    assert_eq!(c.rows()[1].label, "Apply Cheats");

    // Applying via Y shortcut (`act(APPLY_CHEATS)`) works from any focused row, and auto-enables master if off without explicit master toggle.
    c.facts.master_cheats = false;
    c.facts.cheats[0].on = false;
    c.facts.cheats[1].on = false;
    assert_eq!(c.choose(2), Outcome::Staged);
    assert_eq!(c.act(pause::APPLY_CHEATS), Outcome::ApplyCheats { enabled: vec![true, false], master: true });
    assert_eq!(c.facts.master_cheats, true);

    // Explicit Master OFF stays false on Apply even when a cheat is enabled.
    assert_eq!(c.choose(0), Outcome::Staged);
    assert_eq!(c.act(pause::APPLY_CHEATS), Outcome::ApplyCheats { enabled: vec![true, false], master: false });
    assert_eq!(c.facts.master_cheats, false);

    // Help bar binds Y (UiButton::Search) to APPLY_CHEATS.
    assert!(entries(Screen::PauseCheats).iter().any(|(b, _, a)| *b == UiButton::Search && *a == Some(pause::APPLY_CHEATS)));
    assert!(action_lines(Screen::PauseCheats).contains("applyCheats Search"));
}
