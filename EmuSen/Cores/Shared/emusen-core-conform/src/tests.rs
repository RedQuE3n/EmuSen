use super::*;
use crate::cases_abi::check_setting;
use crate::cases_state::save_points;

/// The examples cargo built beside this test.
fn library(name: &str) -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap();
    emusen_core_host::cargo_out::find_cdylib(&exe, "emusen-core-conform", &emusen_core_host::cargo_out::cdylib_filename(name))
}

fn options(frames: u64) -> Options {
    let mut image = b"V1TC".to_vec();
    image.extend_from_slice(&5u16.to_le_bytes());
    image.extend_from_slice(&[1, 2, 3, 0x20, 0x41]);
    Options { self_delimiting: true, image: image.into(), frames, settings: String::new(), files: Vec::new(), script: None, on_disk: None }
}

// C8 with C6's run for its first machine says what C8 says with a machine of its own, to the digest on a core that passes and by its findings on one that fails; EmuSen_CoreAPI.md §28.3.
#[test]
fn c8_says_the_same_with_c6s_run_as_with_its_own() {
    for (name, frames) in [("kit_test_core", 120), ("kit_test_core", 121), ("kit_test_core", 2), ("kit_plain_core", 120), ("kit_faulty_core", 120)] {
        let lib = Lib::open(&library(name)).unwrap();
        let opts = options(frames);
        let mut s = session(&lib, &opts);
        let six = c6(&mut s);
        assert!(s.first.is_some(), "{name}: C6 left no run for C8");
        let reused = c8(&mut s);
        assert!(s.first.is_none());
        let own = c8(&mut s);
        // The faulty core's machines each differ from the last, so its state's digest is no two runs' alike; its verdict and findings are.
        match name {
            "kit_faulty_core" => assert_eq!((reused.passed, reused.evidence.len()), (own.passed, own.evidence.len()), "{name}: {:?} against {:?}", reused.evidence, own.evidence),
            _ => assert_eq!((reused.passed, &reused.evidence), (own.passed, &own.evidence), "{name} over {frames} frames"),
        }
        // C6's own words are those of a run with no state saved in the middle.
        let whole = s.machine("").and_then(|m| s.play(&m, 0, frames, false)).unwrap().digests;
        assert!(six.evidence.iter().any(|e| e.contains(&format!("frames digest {:016X}, audio digest {:016X}", whole.frames, whole.audio))), "{name}: {:?}", six.evidence);
    }
}

// C7's points: every eighth of the run and one near its end, each more than the settling bound before the next.
#[test]
fn c7_saves_at_every_eighth_and_near_the_end() {
    assert_eq!(save_points(120, 0), [15, 30, 45, 60, 75, 90, 105, 112]);
    assert_eq!(save_points(600, 0), [75, 150, 225, 300, 375, 450, 525, 592]);
    assert_eq!(save_points(1800, 0), [225, 450, 675, 900, 1125, 1350, 1575, 1792]);
    assert_eq!(save_points(120, 3), [15, 30, 45, 60, 75, 90, 105, 109]);
    assert_eq!(save_points(600, 60), [75, 150, 225, 300, 375, 450, 532]);
    assert_eq!(save_points(10, 0), [1, 2]);
    assert_eq!((save_points(2, 0), save_points(6, 3)), (vec![1], vec![3]));
}

// A run of one frame has no middle for C8, so C6 leaves nothing and C8 runs its own two frames as before.
#[test]
fn c6_of_one_frame_leaves_c8_its_own_run() {
    let lib = Lib::open(&library("kit_test_core")).unwrap();
    let opts = options(1);
    let mut s = session(&lib, &opts);
    assert!(c6(&mut s).passed);
    assert!(s.first.is_none());
    assert!(c8(&mut s).passed);
}

#[test]
fn c3_allows_accuracy_setting_with_byte_default_and_accurate_in_domain() {
    let valid_setting = serde_json::json!({
        "key": "cpu_face",
        "kind": "choice",
        "default": "byte",
        "effect": "accuracy",
        "accurate": "cycle",
        "cost": "fast",
        "choices": [{"value": "byte"}, {"value": "cycle"}]
    });
    let mut c = Check::new();
    let mut keys = BTreeSet::new();
    check_setting(&mut c, &valid_setting, &mut keys);
    assert!(c.fails.is_empty(), "{:?}", c.fails);

    let mut bad_setting = valid_setting;
    bad_setting["accurate"] = Value::from("bogus");
    let mut c2 = Check::new();
    keys.clear();
    check_setting(&mut c2, &bad_setting, &mut keys);
    assert_eq!(c2.fails.len(), 1);
}

#[test]
fn c7_and_c11_exercise_expanded_fuzzing_and_null_files_checks() {
    let lib = Lib::open(&library("kit_test_core")).unwrap();
    let opts = options(16);
    let mut s = session(&lib, &opts);
    let res7 = c7(&mut s);
    assert!(res7.passed, "{:?}", res7.evidence);
    let res11 = c11(&mut s);
    assert!(res11.passed, "{:?}", res11.evidence);
}
