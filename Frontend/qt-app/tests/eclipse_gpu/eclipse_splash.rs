//! Eclipse 2.0 splash on the real program, on the card, verified across phases and handing over smoothly to Home (GPU).

// The modules the scene imports register through the program's crate, which a test must link.

use crate::eclipse_board;
#[allow(unused_imports)]
use crate::eclipse_home_oracle;
use crate::start_held;

use eclipse_board::read;
use emusen_client_fixture::{library, World};
use emusen_crystal_client::Config;
use emusen_kit_core::input::UiButton;
use emusen_kit_core::tokens::Colour;
use emusen_qt_models::clients::ClientSource;
use emusen_qt_models::library::{installed_cores, LibrarySource};
use emusen_qt_models::words;
use emusen_qt_test::compositor::Compositor;
use emusen_qt_test::tree::{Node, Tree};
use emusen_qt_test::Scene;
use start_held::{started, until, Start, PLAIN};
use std::collections::BTreeSet;
use std::path::PathBuf;

const SOUND: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/eclipse/sounds/splash.flac");

/// The board's height in pixels, every Eclipse board's (themes/eclipse/parts/Board.qml).
const BOARD_HEIGHT: f64 = 1200.0;
/// Box alignment tolerance in board pixels across Totality, Crest, and Morph handover.
const PLACE: f64 = 0.5;
/// Opacity tolerance for settled phase assertions.
const OPACITY: f64 = 0.5 / 255.0;

/// The frames of the theme's sound file: STREAMINFO's 36-bit total samples, after "fLaC" and the block's 4-byte header (RFC 9639, 8.2).
fn sound_frames() -> i64 {
    let bytes = std::fs::read(SOUND).unwrap();
    assert_eq!(&bytes[..4], b"fLaC", "the theme's sound is FLAC");
    let info = &bytes[8..];
    (i64::from(info[13] & 0x0F) << 32) | i64::from(u32::from_be_bytes(info[14..18].try_into().unwrap()))
}

/// The theme's sound's rate: STREAMINFO's 20-bit sample rate (RFC 9639, 8.2).
fn sound_rate() -> i64 {
    let bytes = std::fs::read(SOUND).unwrap();
    let info = &bytes[8..];
    (i64::from(info[10]) << 12) | (i64::from(info[11]) << 4) | i64::from(info[12] >> 4)
}

/// The splash's time once the hand-over has ended: its length and the ease.
fn ended(scene: &mut Scene<'_>) -> f64 {
    scene.property("themeSplash", "length").parse::<f64>().unwrap() + scene.property("themeSplash", "ease").parse::<f64>().unwrap()
}

/// Home as it is once whole: the art label and focus ring at their own opacity.
fn whole(tree: &Tree) -> bool {
    let full = |name: &str| node(tree, name).is_none_or(|n| !n.visible || (n.opacity - 1.0).abs() < 1e-9);
    full("artLabel") && full("tileRing")
}

/// CSS's ease-out, cubic-bezier(0, 0, 0.58, 1), at a progress: the curve's parameter found by bisection, its y the eased value (CSS Easing 1 §3.2).
fn ease_out(progress: f64) -> f64 {
    let x = progress.clamp(0.0, 1.0);
    let curve = |s: f64, p2: f64| 3.0 * (1.0 - s) * s * s * p2 + s * s * s;
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..64 {
        let mid = (lo + hi) / 2.0;
        if curve(mid, 0.58) < x { lo = mid } else { hi = mid }
    }
    curve((lo + hi) / 2.0, 1.0)
}

/// A node's descendant of a name, the last of it.
fn under<'a>(tree: &'a Tree, root: &Node, name: &str) -> Option<&'a Node> {
    let index: std::collections::HashMap<&str, &Node> = tree.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    tree.nodes.iter().rev().filter(|n| n.name == name).find(|n| {
        let mut at = index.get(n.parent.as_str()).copied();
        while let Some(p) = at {
            if p.id == root.id {
                return true;
            }
            at = index.get(p.parent.as_str()).copied();
        }
        false
    })
}

/// What the hand-over moves, in scene pixels and drawn opacity: the shown moon box, the art label, and the focus ring.
fn measures(tree: &Tree) -> Vec<(String, f64, bool)> {
    let mut out = Vec::new();
    let box_node = if let Some(corona) = tree.nodes.iter().rev().find(|d| d.name == "splashCorona" && d.visible) {
        under(tree, corona, "coronaDisc").unwrap_or(corona)
    } else {
        tree.nodes.iter().rev().find(|d| d.name == "disc" && d.visible).expect("a moon shown")
    };
    out.extend([("disc x", box_node.x, true), ("disc y", box_node.y, true), ("disc w", box_node.w, true), ("disc h", box_node.h, true)].map(|(k, v, size)| (k.to_owned(), v, size)));
    let shown = |n: Option<&Node>| n.filter(|n| n.visible).map_or(0.0, |n| n.opacity);
    out.push(("art label".to_owned(), shown(node(tree, "artLabel")), false));
    out.push(("focus ring".to_owned(), tree.nodes.iter().filter(|n| n.name == "tileRing" && n.visible).map(|n| n.opacity).fold(0.0, f64::max), false));
    out
}

/// The hand-over frame by frame from 0.2 s before splash end through the sound's end: seam continuous at `length`, then ease-out monotonic.
fn handover(scene: &mut Scene<'_>, length: f64, ease: f64, unit: f64, differences: &mut Vec<String>) {
    const RATE: i64 = 60;
    let first = ((length / 1000.0 - 0.2) * RATE as f64) as i64;
    let last = ((length + ease) * RATE as f64 / 1000.0).ceil() as i64 + 1;
    let mut frames: Vec<(f64, Vec<(String, f64, bool)>)> = Vec::new();
    for f in first..=last {
        scene.hold_clock(Some(f * 1000 / RATE));
        let time: f64 = scene.property("themeSplash", "time").parse().unwrap();
        let tree = scene.tree();
        if time > length && time < length + ease && frames.last().is_some_and(|(t, _)| *t <= length) {
            assert_eq!(read(&tree, "tile.0", "activeFocus"), "true", "Home has the focus as the hand-over begins, at {time} ms");
        }
        frames.push((time, measures(&tree)));
    }
    let eased = |t: f64| if t <= length { 0.0 } else { ease_out((t - length) / ease) };
    let before = frames.iter().rev().find(|(t, _)| *t < length).expect("a frame of the splash").1.clone();
    let after = frames.last().unwrap().1.clone();
    assert!(frames.last().unwrap().0 >= length + ease, "the frames reach the hand-over's end");
    for pair in frames.windows(2) {
        let ((t0, m0), (t1, m1)) = (&pair[0], &pair[1]);
        if *t0 < length {
            let seam_step = if *t1 >= length { eased(*t1) } else { 0.0 };
            for (i, (name, v1, size)) in m1.iter().enumerate() {
                let (whole_change, v0) = ((after[i].1 - before[i].1).abs(), m0[i].1);
                let slack = if *size { 30.0 * unit } else { 0.05 };
                if (v1 - v0).abs() > whole_change * seam_step + slack {
                    differences.push(format!("hand-over seam: {name} jumps {:.4} from {t0} to {t1} ms", (v1 - v0).abs()));
                }
            }
            continue;
        }
        let step = eased(*t1) - eased(*t0);
        for (i, (name, v1, size)) in m1.iter().enumerate() {
            let (whole_change, v0) = ((after[i].1 - before[i].1).abs(), m0[i].1);
            let slack = if *size { 0.01 * unit } else { OPACITY };
            if (v1 - v0).abs() > whole_change * step + slack {
                differences.push(format!("hand-over: {name} moves {:.4} from {t0} to {t1} ms, where the ease allows {:.4}", (v1 - v0).abs(), whole_change * step));
            }
        }
    }
}

/// A pill shown with its glyph drawn as the Accept button's letter, A.
fn shows_a(tree: &Tree, pill: &str, glyph: &str) -> bool {
    node(tree, pill).is_some_and(|n| n.visible) && node(tree, glyph).is_some_and(|n| n.visible) && read(tree, glyph, "letter") == "A" && read(tree, glyph, "named") == "false"
}

/// An audit grab of the scene, by its file name.
fn audit(scene: &mut Scene<'_>, file: &str) {
    let shot = PathBuf::from(std::env::var("HOME").unwrap()).join(".cache/emusen/audit/2026-11-30").join(file);
    std::fs::create_dir_all(shot.parent().unwrap()).unwrap();
    assert!(scene.grab(shot.to_str().unwrap()), "grabbed to {}", shot.display());
}

/// The last shown node of a name, else the last of it.
fn node<'a>(tree: &'a Tree, name: &str) -> Option<&'a Node> {
    tree.nodes.iter().rev().find(|n| n.name == name && n.visible).or_else(|| tree.nodes.iter().rev().find(|n| n.name == name))
}

/// Verifies Eclipse 2.0 splash key phases (Totality, Orbit, Crest, and pre-handover Morph) in board coordinates.
fn check_phases(scene: &mut Scene<'_>, length: f64, cores: usize, at: &str, differences: &mut Vec<String>) {
    let height: f64 = scene.property("program", "height").parse().unwrap();
    let s = height / BOARD_HEIGHT;
    let centre = scene.property("program", "width").parse::<f64>().unwrap() / s / 2.0;
    let hold_at = |scene: &mut Scene<'_>, ms: f64| {
        scene.hold_clock(Some(ms as i64 - 17));
        assert!(scene.set_property("themeSplash", "clock", &format!("{ms}")));
        scene.wait(100);
        assert_eq!(scene.property("moonrise", "visible"), "false", "{at}: Moonrise is never seen");
        assert_eq!(scene.property("disc", "visible"), "false", "{at} {ms}: Home's own disc waits for the splash to go");
        scene.tree()
    };
    // Totality (0.5 s): cosmos ground opaque, centred sun/moon, lockup hidden.
    let tree = hold_at(scene, 500.0);
    if node(&tree, "splashGround").is_none_or(|n| !n.visible || (n.opacity - 1.0).abs() > OPACITY) {
        differences.push(format!("{at} totality: splashGround not opaque"));
    }
    if let Some(sun) = node(&tree, "splashSun") {
        let cx = (sun.x + sun.w / 2.0) / s;
        let cy = (sun.y + sun.h / 2.0) / s;
        if (cx - centre).abs() > PLACE || (cy - BOARD_HEIGHT * 0.438).abs() > PLACE {
            differences.push(format!("{at} totality: splashSun centred at ({cx:.2}, {cy:.2})"));
        }
    } else {
        differences.push(format!("{at} totality: splashSun missing"));
    }
    if node(&tree, "splashLockup").is_some_and(|n| n.visible && n.opacity > OPACITY) {
        differences.push(format!("{at} totality: splashLockup visible too early"));
    }
    // Orbit (3.3 s): orbital rings, corona opaque, telemetry pill shown.
    let tree = hold_at(scene, 3300.0);
    for req in ["splashOrbitWrap", "splashCorona", "splashStatusPill"] {
        if node(&tree, req).is_none_or(|n| !n.visible || n.opacity < 0.99) {
            differences.push(format!("{at} orbit: {req} not opaque"));
        }
    }
    if !shows_a(&tree, "splashSkip", "splashSkipGlyph") {
        differences.push(format!("{at} orbit: splashSkip does not draw A, its glyph's letter {:?}", read(&tree, "splashSkipGlyph", "letter")));
    }
    // Crest (6.82 s): disc shifted left to x=492, flare and right-hand brand lockup visible, planets unstacked.
    let tree = hold_at(scene, 6820.0);
    if let Some(grp) = node(&tree, "splashGroup") {
        let cx = (grp.x + grp.w / 2.0) / s;
        let cy = (grp.y + grp.h / 2.0) / s;
        if (cx - 492.0).abs() > PLACE || (cy - BOARD_HEIGHT * 0.438).abs() > PLACE {
            differences.push(format!("{at} crest: splashGroup centred at ({cx:.2}, {cy:.2}) expected (492, {:.2})", BOARD_HEIGHT * 0.438));
        }
    } else {
        differences.push(format!("{at} crest: splashGroup missing"));
    }
    for req in ["splashFlare", "splashLockup", "splashWordmark", "splashRule", "splashCounts"] {
        if node(&tree, req).is_none_or(|n| !n.visible || n.opacity < 0.95) {
            differences.push(format!("{at} crest: {req} not visible"));
        }
    }
    let planet_places: BTreeSet<(i64, i64)> = tree.nodes.iter().filter(|n| n.name.starts_with("splashPlanet.") && n.visible && n.opacity > 0.95).map(|n| ((n.x + n.w / 2.0).round() as i64, (n.y + n.h / 2.0).round() as i64)).collect();
    let expected_planets = cores.min(16);
    if planet_places.len() != expected_planets {
        differences.push(format!("{at} crest: {} planet places drawn where {expected_planets} cores expected", planet_places.len()));
    }
    if !shows_a(&tree, "splashEnterHome", "splashEnterGlyph") {
        differences.push(format!("{at} crest: splashEnterHome does not draw A, its glyph's letter {:?}", read(&tree, "splashEnterGlyph", "letter")));
    }
    if at == "1920x1200" {
        audit(scene, "v2-splash-glyph-crest-1920x1200.png");
    }
    colours(scene, expected_planets, differences);
    // Morph end (length - 1 ms): splashGround gone, splashCorona matches Home's upper-left moon (114, 110, 232x232).
    let tree = hold_at(scene, length - 1.0);
    if node(&tree, "splashGround").is_some_and(|n| n.visible && n.opacity > 0.02) {
        differences.push(format!("{at} morph end: splashGround did not fade out"));
    }
    if let Some(corona) = tree.nodes.iter().rev().find(|n| n.name == "splashCorona" && n.visible) {
        if (corona.opacity - 1.0).abs() > OPACITY {
            differences.push(format!("{at} morph end: splashCorona opacity {}", corona.opacity));
        }
        if let Some(body) = under(&tree, corona, "coronaDisc") {
            let (bx, by, bw, bh) = (body.x / s, body.y / s, body.w / s, body.h / s);
            if (bx - 114.0).abs() > 2.0 || (by - 110.0).abs() > 2.0 || (bw - 232.0).abs() > 2.0 || (bh - 232.0).abs() > 2.0 {
                differences.push(format!("{at} morph end: coronaDisc ({bx:.2}, {by:.2}) {bw:.2}x{bh:.2} != (114, 110) 232x232"));
            }
        }
    } else {
        differences.push(format!("{at} morph end: splashCorona hidden"));
    }
    for arrival in ["arrivalHeader", "arrivalMain", "arrivalRecent", "help"] {
        if node(&tree, arrival).is_none_or(|n| !n.visible || n.opacity < 0.99) {
            differences.push(format!("{at} morph end: {arrival} not ready"));
        }
    }
}

/// The board's colours, read from what draws them (Splash.qml and PlanetInk.qml).
fn colours(scene: &mut Scene<'_>, cores: usize, differences: &mut Vec<String>) {
    let tree = scene.tree();
    let colour = |name: &str, property: &str| Colour::parse(&read(&tree, name, property));
    for (name, property, want) in [
        ("splashGround", "color", "#05060B"),
        ("splashStar.0", "color", "#E9ECF7"),
        ("splashMoon", "color", "#05060B"),
        ("splashCorona", "rimColor", "#F6E7D8"),
        ("splashWordmark", "color", "#F4F1EC"),
        ("splashCounts", "color", "#C9CDDB"),
    ] {
        if colour(name, property) != Colour::parse(want) {
            differences.push(format!("{name}'s {property} is {:?} where the board's is {want}", read(&tree, name, property)));
        }
    }
    let inks = [["#F4F1EC", "#C9CCD8", "#5E6272"], ["#FFEBB5", "#E8B34B", "#7A5416"], ["#FFC2A8", "#D4553F", "#6B1E16"], ["#D6E6FF", "#7FA6D9", "#2C4670"], ["#C8F0DA", "#4FA87A", "#1C4A36"], ["#D9F5C4", "#6FAE5A", "#274A1E"], ["#FFFFFF", "#BFE3F5", "#4A7890"], ["#CFE0FF", "#3F6FE0", "#162C6B"]];
    for i in 0..cores {
        let name = format!("splashPlanet.{i}");
        for (property, want) in ["light", "middle", "shade"].iter().zip(inks[i % inks.len()]) {
            if colour(&name, property) != Colour::parse(want) {
                differences.push(format!("{name}'s {property} is {:?} where the board's is {want}", read(&tree, &name, property)));
            }
        }
    }
}

#[test]
fn qt_3_4_8_eclipse_s_splash_is_its_board_and_enters_home() {
    let kwin = Compositor::start(3840, 2160);
    kwin.watch(600);
    std::env::set_var("QT_QUICK_BACKEND", "rhi");
    std::env::set_var("QSG_RHI_BACKEND", "vulkan");
    // A held clock is refused under a threaded render loop, which installs its own animation driver (EmuSen_Kit.md §7.36).
    std::env::set_var("QSG_RENDER_LOOP", "basic");
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    std::env::set_var("TZ", "UTC");
    let world = World::new("qt-app-eclipse-splash");
    let heard = world.root.join("splash-heard.raw");
    std::env::set_var("SDL_AUDIO_DRIVER", "disk");
    std::env::set_var("SDL_AUDIO_DISK_OUTPUT_FILE", &heard);
    let mut harness = emusen_qt_test::Harness::new();
    let (_, media) = eclipse_home_oracle::synthetic(&world, &mut harness);
    let source = ClientSource::open(library().to_str().unwrap(), &Config::default()).unwrap();
    let cores = installed_cores(&source.systems().unwrap()).len();
    drop(source);
    assert!(cores > 0, "the runtime knows cores to draw");
    let mut differences = Vec::new();

    // A press skips to Home whole, the sound let go softly, and the press is the splash's alone.
    {
        let mut scene = started(&mut harness, (1920, 1200), &PLAIN, &media);
        scene.hold_clock(Some(3000));
        scene.wait(2000);
        let shown = scene.property("screens", "shown");
        scene.pad(UiButton::Accept);
        assert_eq!(ended(&mut scene), scene.property("themeSplash", "time").parse::<f64>().unwrap(), "skipped past the hand-over");
        assert_eq!(scene.property("splashSound", "ends"), "1", "the sound let go");
        until(&mut scene, "the splash gone after the skip", 3000, |s| s.property("themeSplash", "done") == "true");
        scene.wait(300);
        assert_eq!(scene.property("screens", "shown"), shown, "the press that skipped is not Home's");
        assert_eq!(scene.property("library", "lastPlayed"), eclipse_home_oracle::rom(&world, eclipse_home_oracle::GAMES[0].0, eclipse_home_oracle::GAMES[0].1), "no game started");
        let tree = scene.tree();
        assert!(node(&tree, "disc").is_some_and(|n| n.visible), "Home whole");
        assert!(whole(&tree), "Home whole at once after a skip, no hand-over");
        scene.hold_clock(None);
        scene.wait(500);
        let samples = heard_samples(&heard);
        let second = (emusen_platform_client::sounds::RATE * emusen_platform_client::sounds::CHANNELS) as usize;
        let fading = *scene.kit_tokens().expect("the program's tokens").fade() as usize * second / 1000;
        let loud = samples.iter().position(|s| s.abs() > 1e-4).expect("the sound was heard");
        let last = samples.iter().rposition(|s| s.abs() > 1e-4).expect("and it ended");
        assert!(last > loud, "it played");
        let steps = |from: usize, to: usize| samples[from..to].windows(3).step_by(2).map(|w| (w[2] - w[0]).abs()).fold(0.0f32, f32::max);
        let fade = (last - last % 2).saturating_sub(fading);
        let own = steps(fade.saturating_sub(second).max(loud - loud % 2), fade);
        let end = steps(fade, (last - last % 2 + 4).min(samples.len()));
        assert!(end <= 2.0 * own, "the end falls with no click: its largest step {end}, the sound's own {own}");
        assert!(samples.len() - last > 2 * fading, "the sound rings on past its fade: {} samples, the last heard at {last}", samples.len());
    }

    for size in [(1920, 1200), (1280, 800)] {
        let at = format!("{}x{}", size.0, size.1);
        let mut scene = started(&mut harness, size, &PLAIN, &media);
        assert_eq!(scene.property("themeSplash", "set"), "true", "{at}: the start read and the sound ready");
        assert_eq!(scene.property("theme", "leads"), "true", "{at}: Eclipse's splash leads the start");
        let said = ["frames", "settled", "problem", "on", "platformLibrary", "folder", "source"].map(|p| format!("{p}={}", scene.property("splashSound", p)));
        let file = ["source", "read", "problem", "rate"].map(|p| format!("{p}={}", scene.property("splashSoundFile", p)));
        assert_eq!(scene.property("splashSound", "starts"), "1", "{at}: {said:?} {file:?}");
        assert!(scene.property("splashSoundFile", "source").ends_with("/eclipse/sounds/splash.flac"), "{at}: the theme's own file");
        assert_eq!(scene.property("splashSound", "frames").parse::<i64>().unwrap(), sound_frames(), "{at}: the file whole");
        assert_eq!(scene.property("splashSound", "heldVolume"), scene.property("settingsModel", "navigationVolume"), "{at}: at the Sound volume");
        assert_eq!(read(&scene.tree(), "splashCounts", "text"), words::splash_counts(6, cores), "{at}");
        let length: f64 = scene.property("themeSplash", "length").parse().unwrap();
        let ease: f64 = scene.property("themeSplash", "ease").parse().unwrap();
        let (frames, rate) = (sound_frames() as f64, sound_rate() as f64);
        assert!((length + ease - frames * 1000.0 / rate).abs() < 1e-6, "{at}: the hand-over ends with the sound, {length} + {ease} ms");
        check_phases(&mut scene, length, cores, &at, &mut differences);
        if size == (1920, 1200) {
            handover(&mut scene, length, ease, f64::from(size.1) / BOARD_HEIGHT, &mut differences);
        }
        let end = ended(&mut scene);
        scene.hold_clock(Some(end as i64 + 17));
        until(&mut scene, "the splash gone", 3000, |s| s.property("themeSplash", "done") == "true");
        scene.wait(200);
        let tree = scene.tree();
        assert!(node(&tree, "splashScreen").is_none_or(|n| !n.visible), "{at}: the splash is gone");
        assert!(node(&tree, "disc").is_some_and(|n| n.visible), "{at}: Home's disc stands in the splash's");
        assert!(whole(&tree), "{at}: Home whole after the hand-over");
        for part in ["arrivalHeader", "arrivalMain", "arrivalRecent", "help"] {
            assert!(node(&tree, part).is_some_and(|n| n.visible && (n.opacity - 1.0).abs() < 1e-9), "{at}: {part} whole");
        }
        let focus = scene.focus(&tree).map(|i| tree.nodes[i as usize].name.clone()).unwrap_or_default();
        let dbg = [("chosenTheme", "focus"), ("chosenTheme", "activeFocus"), ("theme", "takesFocus"), ("home.theme", "focus"), ("home.theme", "activeFocus"), ("themeSplash", "focus"), ("moonrise", "focus"), ("home", "activeFocus")].map(|(o, p)| format!("{o}.{p}={}", scene.property(o, p)));
        assert_eq!(read(&tree, "tile.0", "activeFocus"), "true", "{at}: Home holds the focus once the splash has gone: {focus} {dbg:?}");
        assert_eq!(scene.property("splashSound", "starts"), "1", "{at}: started once");
        assert_eq!(scene.property("splashSound", "ends"), "0", "{at}: the sound rings on into Home");
        assert_eq!(scene.property("program", "splashShown"), "false");
        scene.hold_clock(None);
    }

    // The splash off: Home at once, whole, and no sound.
    {
        let mut scene = started(&mut harness, (1920, 1200), &Start { splash: false, ..PLAIN }, &media);
        scene.wait(500);
        assert_eq!(scene.property("themeSplash", "visible"), "false");
        assert_eq!(scene.property("moonrise", "visible"), "false");
        assert_eq!(scene.property("splashSound", "starts"), "0", "no sound with the splash off");
        let tree = scene.tree();
        assert!(node(&tree, "disc").is_some_and(|n| n.visible), "Home at once");
        assert!(node(&tree, "arrivalMain").is_some_and(|n| (n.opacity - 1.0).abs() < 1e-9), "Home whole at once");
        scene.hold_clock(None);
    }

    // Reduced motion: the last frame from the first, held for the splash's length, the sound played.
    {
        let mut scene = started(&mut harness, (1920, 1200), &Start { reduced: true, ..PLAIN }, &media);
        assert_eq!(scene.property("themeSplash", "time"), scene.property("themeSplash", "length"), "the last frame from the start");
        assert_eq!(scene.property("splashSound", "starts"), "1", "the sound still played");
        scene.hold_clock(Some(4000));
        assert_eq!(scene.property("themeSplash", "done"), "false", "held for the splash's length");
        let tree = scene.tree();
        for part in ["splashGround", "splashCorona", "splashWordmark"] {
            assert!(node(&tree, part).is_some_and(|n| n.visible && (n.opacity - 1.0).abs() < OPACITY), "the still splash's {part} drawn whole");
        }
        assert!(node(&tree, "arrivalMain").is_some_and(|n| n.opacity < OPACITY), "Home's arrival kept behind the still splash");
        let shot = PathBuf::from(std::env::var("HOME").unwrap()).join(".cache/emusen/audit/2026-11-30/v2-splash-reduced-motion.png");
        std::fs::create_dir_all(shot.parent().unwrap()).unwrap();
        assert!(scene.grab(shot.to_str().unwrap()), "the still splash grabbed to {}", shot.display());
        assert!(shows_a(&tree, "splashEnterHome", "splashEnterGlyph"), "the still splash's enter pill draws A, its glyph's letter {:?}", read(&tree, "splashEnterGlyph", "letter"));
        audit(&mut scene, "v2-splash-glyph-reduced-1920x1200.png");
        scene.hold_clock(Some(11_500));
        until(&mut scene, "Home after the held frame", 3000, |s| s.property("themeSplash", "done") == "true");
        assert_eq!(scene.property("themeSplash", "time").parse::<f64>().unwrap(), ended(&mut scene), "the time past the hand-over at once");
        let tree = scene.tree();
        assert!(node(&tree, "disc").is_some_and(|n| n.visible) && whole(&tree), "Home whole at once under reduced motion");
        scene.hold_clock(None);
    }
    assert!(differences.is_empty(), "{} differences:\n{}", differences.len(), differences.join("\n"));
    harness.assert_quiet();
    drop(kwin);
}

/// The disk driver's file as 32-bit float samples, the device's format SDL opens for the interface player's stream.
fn heard_samples(path: &PathBuf) -> Vec<f32> {
    std::fs::read(path).unwrap_or_default().chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}
