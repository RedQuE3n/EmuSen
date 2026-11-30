// Eclipse's Choose a console held to its board's table, and held whole over the crowds (EmuSen_Qt.md §3.4.9, Proof).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

extern crate emusen_kit_qt;
extern crate emusen_qt_models;
extern crate emusen_qt_test;
extern crate emusen_theme_host;
extern crate emusen_theme_qt;

const PROGRAM: &str = env!("CARGO_BIN_EXE_theme-audit");
const REQUIRED_ITEMS: &[&str] = &[
    "consolesBackdrop",
    "consolesBrand",
    "wordmark",
    "nav.home",
    "nav.library",
    "nav.collections",
    "nav.settings",
    "consolesStatus",
    "consolesRibbon",
    "consolesUtilityBar",
    "chip.0",
    "chip.1",
    "chip.2",
    "sort",
    "plates",
    "plate.0",
    "plate.1",
    "plate.2",
    "plate.3",
    "plateRing",
    "consoleAside",
    "consoleEyebrow",
    "consoleName",
    "consoleFan",
    "consoleFacts",
    "consoleOpen",
    "consoleOptions",
    "consolesHelp",
    "consolePlace",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// theme-audit on Eclipse over a catalogue, recording each state in `dir`: its lines and words, after it judged the package.
fn audit(catalogue: &str, focus: Option<&str>, dir: &Path) -> (String, String) {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    let mut command = Command::new(PROGRAM);
    command.arg("--catalogue").arg(root().join(format!("Testing/themes/catalogues/{catalogue}.tsv"))).arg("--state").arg(dir);
    if let Some(name) = focus {
        command.args(["--focus", name]);
    }
    let out = command.arg(root().join("Frontend/themes/eclipse")).output().expect("theme-audit runs");
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(matches!(out.status.code(), Some(0 | 1)), "theme-audit could not run ({}): {err}", out.status);
    (String::from_utf8_lossy(&out.stdout).into_owned(), err)
}

/// One recorded item: its objectName, its box in pixels, its paints and its text.
#[derive(Debug, Default)]
struct Seen {
    at: [f64; 4],
    paints: Vec<String>,
    text: String,
}

/// The items of a recorded state by objectName, read from its spec's tree.
fn seen(spec: &str) -> BTreeMap<String, Seen> {
    let mut items = BTreeMap::new();
    for line in spec.lines().skip_while(|l| *l != "tree").skip(1).take_while(|l| l.starts_with(' ')) {
        let fact = |key: &str| -> Option<String> {
            let at = line.find(&format!(" {key}="))? + key.len() + 2;
            let rest = &line[at..];
            Some(if let Some(quoted) = rest.strip_prefix('"') { quoted[..quoted.find('"').unwrap_or(quoted.len())].to_owned() } else { rest.split(' ').next().unwrap_or("").to_owned() })
        };
        let Some(name) = fact("name") else { continue };
        let at: Vec<f64> = fact("at").unwrap_or_default().split(',').filter_map(|n| n.parse().ok()).collect();
        let paints = fact("paints").map(|p| p.split(',').map(str::to_owned).collect()).unwrap_or_default();
        items.insert(name, Seen { at: [at[0], at[1], at[2], at[3]], paints, text: fact("text").unwrap_or_default() });
    }
    items
}

fn states(dir: &Path, size: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("Consoles-dark-") && n.ends_with(&format!("-{size}.spec")))
        .map(|n| (n.clone(), std::fs::read_to_string(dir.join(&n)).unwrap()))
        .collect();
    found.sort();
    found
}

#[test]
fn qt_3_4_9_eclipse_s_consoles_stands_where_its_board_stands_it() {
    let dir = std::env::temp_dir().join(format!("theme-audit-eclipse-consoles-{}", std::process::id()));
    let (out, err) = audit("eleven", Some("Super Nintendo"), &dir);
    let mut differences = Vec::new();
    let mut held = 0;
    for (size, height) in [("1280x800", 800.0), ("1920x1200", 1200.0)] {
        let unit = height / 1200.0;
        let recorded = states(&dir, size);
        assert!(!recorded.is_empty(), "Consoles recorded at {size}: {err}");
        for (file, spec) in &recorded {
            let items = seen(spec);
            for &name in REQUIRED_ITEMS {
                if items.contains_key(name) {
                    held += 1;
                } else {
                    differences.push(format!("{file}: {name} is not recorded"));
                }
            }
            assert!(!items.contains_key("nav.consoles"), "{file}: Eclipse 2.0 has no nav.consoles tab");
            assert!(!items.contains_key("consoleDisc"), "{file}: Eclipse 2.0 replaces consoleDisc with consoleFan");
            if let (Some(p0), Some(p1), Some(p2), Some(p3)) = (items.get("plate.0"), items.get("plate.1"), items.get("plate.2"), items.get("plate.3")) {
                let close = |a: f64, b: f64| (a - b).abs() <= 0.02;
                if !close(p0.at[1], p1.at[1]) || !close(p0.at[1], p2.at[1]) {
                    differences.push(format!("{file}: row 0 plates y differ: {:?} {:?} {:?}", p0.at, p1.at, p2.at));
                }
                if !close(p0.at[2], p1.at[2]) || !close(p0.at[2], p2.at[2]) || !close(p0.at[3], p1.at[3]) || !close(p0.at[3], p2.at[3]) {
                    differences.push(format!("{file}: row 0 plates dimensions differ: {:?} {:?} {:?}", p0.at, p1.at, p2.at));
                }
                if !(p1.at[0] > p0.at[0] && p2.at[0] > p1.at[0]) {
                    differences.push(format!("{file}: row 0 plates x order invalid: {:?} {:?} {:?}", p0.at, p1.at, p2.at));
                }
                if !close(p3.at[0], p0.at[0]) {
                    differences.push(format!("{file}: plate.3 x {} differs from plate.0 x {}", p3.at[0], p0.at[0]));
                }
                let want_y = p0.at[1] + p0.at[3] + 14.0 * unit;
                if !close(p3.at[1], want_y) {
                    differences.push(format!("{file}: plate.3 y {} differs from expected row 1 y {want_y:.2}", p3.at[1]));
                }
                held += 4;
            }
            let fill = items.get("chipFill.0").unwrap_or_else(|| panic!("{file}: chipFill.0 is not recorded"));
            assert!(fill.paints.iter().any(|p| p == "#F6E7D8FF"), "{file}: the active chip is filled in the accent: {:?}", fill.paints);
            let label = |i: usize| items.get(&format!("consoleFactLabel.{i}")).map(|s| s.text.as_str()).unwrap_or("");
            let labels: Vec<&str> = (0..4).map(label).collect();
            assert_eq!(labels, emusen_qt_models::words::FACT_LABELS, "{file}: the facts' four labels");
            assert_eq!(items.get("consoleName").map(|s| s.text.as_str()), Some("Super Nintendo"), "{file}: focused console name");
            let place = items.get("consolePlace").map(|s| s.text.as_str()).unwrap_or("");
            assert_eq!(place, emusen_qt_models::words::summary(11, 6424), "{file}: summary line");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(held > 20, "Eclipse 2.0 Consoles items were verified ({held})");
    assert!(differences.is_empty(), "{} differences from Eclipse 2.0 layout:\n{}", differences.len(), differences.join("\n"));
    assert!(out.trim().is_empty(), "no finding over the eleven consoles:\n{out}\n{err}");
}

/// Eclipse's Choose a console judged over one crowd at every size.
fn holds(catalogue: &str) {
    let dir = std::env::temp_dir().join(format!("theme-audit-eclipse-{catalogue}-{}", std::process::id()));
    let (out, err) = audit(catalogue, None, &dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.trim().is_empty(), "{catalogue}: no finding at any size:\n{out}\n{err}");
    assert!(err.contains("theme-audit: held Consoles in "), "{catalogue}: Consoles judged: {err}");
}

#[test]
fn qt_3_4_9_eclipse_s_consoles_holds_one_console_at_every_size() {
    holds("one-console");
}

#[test]
fn qt_3_4_9_eclipse_s_consoles_holds_30_consoles_at_every_size() {
    holds("n30");
}

#[test]
fn qt_3_4_9_eclipse_s_consoles_holds_40_consoles_of_one_maker_at_every_size() {
    holds("maker40");
}
