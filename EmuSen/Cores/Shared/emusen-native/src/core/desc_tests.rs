use super::{Axis, Control};

/// An enum's members in `emusen_core.h`, by value, their prefix dropped and their underscores removed.
fn header(name: &str, prefix: &str) -> Vec<String> {
    let text = include_str!("../../include/emusen_core.h");
    let body = text.split(&format!("enum {name} {{")).nth(1).and_then(|b| b.split("};").next()).expect("the enum");
    let mut members: Vec<(u32, String)> = body
        .split(',')
        .filter_map(|m| m.trim().strip_prefix(prefix)?.split_once(" = ").map(|(n, v)| (v.trim().parse().unwrap(), n.replace('_', ""))))
        .collect();
    members.sort();
    members.into_iter().map(|(_, n)| n).collect()
}

#[test]
fn the_names_are_the_headers_members_in_their_order() {
    assert_eq!(header("emusen_control", "EMUSEN_CONTROL_"), Control::NAMES.map(str::to_uppercase));
    assert_eq!(header("emusen_axis", "EMUSEN_AXIS_"), Axis::NAMES.map(str::to_uppercase));
}
