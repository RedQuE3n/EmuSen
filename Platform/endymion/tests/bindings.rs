//! Stick and trigger gamepad binding resolution and 24-control defaults (ABI 52).

use emusen_endymion::bindings::{bound, pad_defaults, read_gamepad, read_profiles, File, GamepadProfiles};
use emusen_endymion::pad::{self, DEFAULT_STICK_GAMEPAD};

#[test]
fn stick_directions_default_to_physical_axes_and_accept_rebind_or_invalid() {
    let (gamepad, err) = read_gamepad(
        Some(r#"{"N64":{"A":"South","L2":"LeftTrigger","RightStickUp":"North","RightStickDown":"Invalid","LeftStickUp":"RightStickUp"}}"#),
        &["N64", "SNES"],
    );
    assert_eq!(err, None);
    let none = GamepadProfiles::new();
    let n64 = bound(&gamepad, &none, "N64", 1, None);
    assert_eq!(n64.len(), pad::CONTROLS);
    assert_eq!(n64[pad::L2 as usize], pad::GAMEPAD_LEFT_TRIGGER);
    assert_eq!(n64[pad::LEFT_STICK_UP as usize], pad::GAMEPAD_RIGHT_STICK_UP);
    assert_eq!(n64[pad::LEFT_STICK_DOWN as usize], pad::GAMEPAD_LEFT_STICK_DOWN);
    assert_eq!(n64[pad::RIGHT_STICK_UP as usize], 3);
    assert_eq!(n64[pad::RIGHT_STICK_DOWN as usize], -1);
    assert_eq!(n64[pad::RIGHT_STICK_LEFT as usize], pad::GAMEPAD_RIGHT_STICK_LEFT);
    assert_eq!(n64[pad::RIGHT_STICK_RIGHT as usize], pad::GAMEPAD_RIGHT_STICK_RIGHT);

    let snes = bound(&gamepad, &none, "SNES", 1, None);
    assert_eq!(&snes[pad::BUTTONS..pad::CONTROLS], &DEFAULT_STICK_GAMEPAD);
    assert_eq!(bound(&gamepad, &none, "Unknown", 1, None), [-1; pad::CONTROLS]);
    assert_eq!(pad_defaults().len(), 14);
}

#[test]
fn numeric_stick_and_trigger_codes_round_trip_to_canonical_names() {
    let doc = r#"{"Consoles":{"N64":{"A":30,"B":31,"LeftStickUp":36,"RightStickRight":39,"RightStickLeft":-1}},"Players":{}}"#;
    let written = File::Gamepad.text(doc).expect("valid ABI 52 gamepad model");
    assert!(written.contains("\"A\": \"LeftTrigger\""), "{written}");
    assert!(written.contains("\"B\": \"RightTrigger\""), "{written}");
    assert!(written.contains("\"LeftStickUp\": \"RightStickUp\""), "{written}");
    assert!(written.contains("\"RightStickRight\": \"RightStickRight\""), "{written}");
    assert!(written.contains("\"RightStickLeft\": \"Invalid\""), "{written}");
    let (again, err) = read_gamepad(Some(&written), &["N64"]);
    assert_eq!(err, None);
    let resolved = bound(&again, &GamepadProfiles::new(), "N64", 1, None);
    assert_eq!(resolved[8], pad::GAMEPAD_LEFT_TRIGGER);
    assert_eq!(resolved[0], pad::GAMEPAD_RIGHT_TRIGGER);
    assert_eq!(resolved[pad::LEFT_STICK_UP as usize], pad::GAMEPAD_RIGHT_STICK_UP);
    assert_eq!(resolved[pad::RIGHT_STICK_LEFT as usize], -1);
    assert_eq!(resolved[pad::RIGHT_STICK_RIGHT as usize], pad::GAMEPAD_RIGHT_STICK_RIGHT);
}

#[test]
fn profile_stick_bindings_override_console_defaults() {
    let (gamepad, _) = read_gamepad(None, &["PS1"]);
    let (profiles, err) = read_profiles(Some(
        r#"{"PS1":{"Default":"Southpaw","Profiles":{"Southpaw":{"1":{"LeftStickUp":"RightStickUp","LeftStickDown":"RightStickDown","RightStickUp":"LeftStickUp","RightStickDown":"LeftStickDown"}}}}}"#,
    ));
    assert_eq!(err, None);
    let ps1 = bound(&gamepad, &profiles, "PS1", 1, None);
    assert_eq!(ps1[pad::LEFT_STICK_UP as usize], pad::GAMEPAD_RIGHT_STICK_UP);
    assert_eq!(ps1[pad::LEFT_STICK_DOWN as usize], pad::GAMEPAD_RIGHT_STICK_DOWN);
    assert_eq!(ps1[pad::RIGHT_STICK_UP as usize], pad::GAMEPAD_LEFT_STICK_UP);
    assert_eq!(ps1[pad::RIGHT_STICK_DOWN as usize], pad::GAMEPAD_LEFT_STICK_DOWN);
}
