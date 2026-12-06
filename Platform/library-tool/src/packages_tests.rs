use super::*;

#[test]
fn a_games_saves_and_states_are_told_from_another_games() {
    assert!(save_of("Zelda.srm", "Zelda") && save_of("Zelda.1.mcr", "Zelda") && save_of("Zelda.eep", "Zelda"));
    assert!(!save_of("Super Mario Bros. 3.srm", "Super Mario Bros") && !save_of("Zelda", "Zelda") && !save_of("Zeldas.srm", "Zelda") && !save_of("Zelda.a.b.c", "Zelda"));
    assert!(state_of("G.state", "G") && state_of("G.slot3.state", "G") && state_of("G.resume.png", "G") && state_of("G.png", "G"));
    assert!(!state_of("G.slot.state", "G") && !state_of("G 2.state", "G") && !state_of("G.srm", "G") && !state_of("G.slot3.json", "G"));
}

#[test]
fn a_text_member_is_set_in_its_place() {
    let mut o = obj(vec![("a", Value::Null), ("b", Value::Null)]);
    claims::set(&mut o, "a", text("x"));
    claims::set(&mut o, "c", text("y"));
    let Value::Object(m) = &o else { panic!() };
    assert_eq!(m.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
}
