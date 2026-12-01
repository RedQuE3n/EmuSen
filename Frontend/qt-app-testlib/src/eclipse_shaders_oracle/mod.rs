//! Shared oracle for Eclipse Screen filter / Shaders (#20) on software and real RX 6800 Vulkan card.
#![allow(dead_code)]

use crate::common::wait_for;
use crate::eclipse_board::{glyphs_in, held, kit_tokens, picture, read, rows, same, words_under};
use crate::eclipse_pad::{focused, press};
use crate::eclipse_settings_oracle::{centre, shown};
use emusen_client_fixture::{library, World};
use emusen_kit_core::canvas::DESIGN_HEIGHT;
use emusen_kit_core::input::PadControl;
use emusen_platform_client::galaxia::consts::{DIR_SHADERS, FILE_GRAPHICS, MODEL_APP_SETTINGS, MODEL_GRAPHICS_CONFIG};
use emusen_platform_client::Platform;
use emusen_qt::MAIN_URL;
use emusen_qt_endymion::reading::sdl_button;
use emusen_qt_models::themes;
use emusen_qt_test::harness::SIZES;
use emusen_qt_test::virtual_pad::{Sdl, VirtualPad};
use emusen_qt_test::Scene;
use serde_json::json;

const BOARD: &str = include_str!("../../../qt-app/tests/eclipse/shaders.tsv");
const WORLD_JSON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../qt-app/tests/eclipse/settings_s6_world.json");
const UTC_941_PM: &str = "1794001260";

const ROYALE_SLANG: &str = concat!(
    "#version 450\n",
    "#pragma parameter scanline_strength \"Scanline strength\" 0.6 0.0 1.0 0.05\n",
    "#pragma parameter glow \"Glow\" 0.25 0.0 1.0 0.05\n",
    "#pragma parameter curvature \"Curve of the glass\" 0.1 0.0 1.0 0.05\n",
    "#pragma parameter sharpen \"Sharpen\" 0.2 0.0 1.0 0.05\n",
    "#pragma stage vertex\nvoid main() {}\n",
    "#pragma stage fragment\nvoid main() {}\n",
);

const TINT_SLANG: &str = r#"#version 450
#pragma parameter tint "Tint toward magenta" 1.0 0.0 1.0 0.05
#pragma parameter mix_strength "Mix strength" 0.8 0.0 1.0 0.05
#pragma parameter warmth "Warmth" 0.2 0.0 1.0 0.05
layout(std140, set = 0, binding = 0) uniform UBO
{
    mat4 MVP;
    float tint;
    float mix_strength;
    float warmth;
};
#pragma stage vertex
layout(location = 0) in vec4 Position;
layout(location = 1) in vec2 TexCoord;
layout(location = 0) out vec2 vTexCoord;
void main()
{
    gl_Position = MVP * Position;
    vTexCoord = TexCoord;
}
#pragma stage fragment
layout(location = 0) in vec2 vTexCoord;
layout(location = 0) out vec4 FragColor;
layout(set = 0, binding = 1) uniform sampler2D Source;
void main()
{
    vec3 c = texture(Source, vTexCoord).rgb;
    FragColor = vec4(mix(c, vec3(1.0, 0.0, 1.0), 0.7 * tint), 1.0);
}
"#;

fn until(scene: &mut Scene<'_>, what: &str, mut pred: impl FnMut(&mut Scene<'_>) -> bool) {
    for _ in 0..120 {
        if pred(scene) {
            return;
        }
        scene.wait(50);
    }
    panic!("timed out waiting for {what}");
}

fn press_handoff(scene: &mut Scene<'_>, sdl: &Sdl, pad: &VirtualPad, control: PadControl, what: &str, mut done: impl FnMut(&mut Scene<'_>) -> bool) {
    let code = sdl_button(control).expect("pad button");
    sdl.press(pad, code, true);
    until(scene, what, &mut done);
    sdl.press(pad, code, false);
    scene.wait(80);
}

fn with_shaders_world(tag: &str, with_host: bool, f: impl FnOnce(&mut Scene<'_>, &Sdl, &VirtualPad, &Platform)) {
    std::env::set_var("TZ", "UTC");
    std::env::set_var("LC_ALL", "en_US.UTF-8");
    let world = World::new(tag);
    let snes = world.dir("Roms/snes");
    std::fs::write(snes.join("Aurora Drift.sfc"), vec![0u8; 4096]).unwrap();
    let platform = Platform::load(library()).unwrap();

    let mut app = platform.model_new(MODEL_APP_SETTINGS).unwrap();
    app["RomDirectory"] = json!(world.root.join("Roms").to_str().unwrap());
    app["EmuSenTheme"] = json!("eclipse");
    app["OpenEmuFallback"] = json!(false);
    platform.model_save(MODEL_APP_SETTINGS, None, "appsettings.json", &app).unwrap();

    let pack = platform.directory(DIR_SHADERS).unwrap().expect("shaders dir");
    std::fs::create_dir_all(pack.join("pack/crt")).unwrap();
    std::fs::write(pack.join("pack/crt/royale.slang"), ROYALE_SLANG).unwrap();
    std::fs::write(pack.join("pack/crt/crt-royale.slangp"), "shaders = 1\nshader0 = royale.slang\n").unwrap();
    std::fs::write(pack.join("pack/crt/tint.slang"), TINT_SLANG).unwrap();
    std::fs::write(pack.join("pack/crt/tint-preview.slangp"), "shaders = 1\nshader0 = tint.slang\nfilter_linear0 = false\nscale_type0 = viewport\n").unwrap();
    std::fs::create_dir_all(pack.join("custom")).unwrap();
    std::fs::write(pack.join("custom/user.slang"), TINT_SLANG).unwrap();
    std::fs::write(pack.join("custom/user.slangp"), "shaders = 1\nshader0 = user.slang\n").unwrap();

    let graphics_file = platform.file(FILE_GRAPHICS).unwrap();
    let graphics = json!({
        "Consoles": { "SNES": { "ScreenFilter": "slang:pack/crt/crt-royale.slangp" } }
    });
    platform.model_save(MODEL_GRAPHICS_CONFIG, None, graphics_file.file_name().unwrap().to_str().unwrap(), &graphics).unwrap();

    let power = world.power_supply().join("BAT0");
    std::fs::create_dir_all(&power).unwrap();
    for (key, value) in [("type", "Battery"), ("capacity", "82"), ("status", "Discharging")] {
        std::fs::write(power.join(key), format!("{value}\n")).unwrap();
    }

    let sdl = Sdl::open();
    let pad = sdl.attach("Simulated pad", 0x045e, 0x028e);
    let mut harness = emusen_qt_test::Harness::new();
    let gpu = std::env::var("EMUSEN_GPU_DEVICE").ok();
    let host = with_host.then(|| emusen_qt_play::host::Host::new(&platform, "wayland", gpu.as_deref(), false, &world.dir("presets")).expect("a Vulkan device"));
    let mut scene = match host.as_ref() {
        Some(host) => {
            let adoption = host.adoption();
            harness.load_prepared(MAIN_URL, 1280, 800, move |window| unsafe { adoption.adopt(window.cast()) }.expect("Qt adopts the device"))
        }
        None => harness.load(MAIN_URL, 1280, 800),
    };
    if let Some(host) = host.as_ref() {
        assert!(scene.set_property("program", "feed", &host.feed.address().to_string()));
    }
    assert!(scene.set_property("program", "splash", "false"));
    assert!(scene.set_property("program", "onlyPads", &pad.id.to_string()));
    assert!(scene.set_property("settingsModel", "world", WORLD_JSON));
    assert!(scene.set_property("program", "platformLibrary", library().to_str().unwrap()));
    wait_for(&mut scene, "library", "loading", "false", 10000);
    wait_for(&mut scene, "settingsModel", "ready", "true", 5000);
    wait_for(&mut scene, "pads", "connected", "1", 5000);
    assert!(scene.set_property("clock", "now", UTC_941_PM));
    scene.run_pad_clock();

    until(&mut scene, "Home holding focus", |s| focused(s) == "place.0");
    assert!(scene.set_property("program", "theme", &themes::built_in_folder("eclipse")));
    wait_for(&mut scene, "host.theme", "ready", "true", 5000);
    until(&mut scene, "Eclipse draws Home", |s| s.property("theme", "home") == "true");
    crate::common::pick_card_rows(&mut scene, &["Settings & Tools"]);
    wait_for(&mut scene, "screens", "shown", "Settings", 3000);
    until(&mut scene, "Eclipse draws Settings", |s| s.property("theme", "settings") == "true");
    scene.wait(150);
    for _ in 0..6 {
        scene.pad(emusen_kit_core::input::UiButton::Last);
        scene.wait(80);
    }
    for _ in 0..12 {
        let tree = scene.tree();
        if tree.nodes.iter().any(|n| n.name == "asideHeading" && n.text.as_deref() == Some("Shaders")) {
            break;
        }
        scene.pad(emusen_kit_core::input::UiButton::Down);
        scene.wait(60);
    }
    scene.pad(emusen_kit_core::input::UiButton::Accept);
    until(&mut scene, "#20 shaders shown", |s| {
        s.property("settingsModel", "shadersShown") == "true"
            && s.property("settingsModel", "shadersLoading") == "false"
            && shown(s, "shadersEclipseCanvas")
    });
    scene.run_pad_clock();
    f(&mut scene, &sdl, &pad, &platform);
    sdl.detach(pad);
    drop(scene);
    drop(harness);
    drop(host);
}

pub fn oracle_software() {
    with_shaders_world("qt-app-eclipse-shaders", false, |scene, sdl, pad, platform| {
        let mut differences = Vec::new();
        assert_eq!(scene.property("theme", "holdsFocus"), "false");
        let dump = scene.property("settingsModel", "shadersBoard");
        assert!(!dump.contains("ms of each"), "unmeasured timing badge omitted: {dump}");
        assert!(!dump.contains("ml"), "no fabricated timing units: {dump}");
        assert!(!dump.contains("This game") && !dump.contains("Newer pack") && !dump.contains("Get it"));
        assert!(!dump.contains("Every console") && !dump.contains("All Televisions") && !dump.contains("Shader Studio"));

        let (board_height, table) = rows(BOARD);
        let k = DESIGN_HEIGHT / board_height;
        let tokens = kit_tokens(scene);
        for (width, height) in SIZES {
            scene.resize(width, height);
            scene.wait(300);
            let tree = scene.tree();
            let unit: f64 = read(&tree, "shadersEclipseCanvas", "unit").parse().expect("canvas unit");
            let at_size = format!("{width}x{height}");
            held(&tree, &table, k, unit, f64::from(width) / unit, &tokens, &at_size, &|_, _, _| false, &mut differences);
            let help_words = words_under(&tree, "help");
            if help_words != ["Use shader", "Hold to see off", "Favourite", "Scrub split", "Step split", "Back"] {
                differences.push(format!("{at_size}: help words {help_words:?}"));
            }
            let glyphs = glyphs_in(&tree, "help");
            if glyphs != ["A", "X", "Y", "RS", "LB", "B"] {
                differences.push(format!("{at_size}: help glyphs {glyphs:?}"));
            }
            for (name, want) in [
                ("crumbSettings", "Settings & Tools"),
                ("crumbPicture", "Tools"),
                ("crumbScreenFilter", "Shaders"),
                ("shaderFoldersLabel", "Folders:"),
                ("battery", "82%"),
                ("clock", "9:41 PM"),
                ("previewBeforeWords", "No filter"),
                ("previewAfterWords", "crt-royale"),
                ("previewScrubWords", "RS or LB / RB moves split"),
                ("openShadersFolderLabel", "Open Shaders Folder"),
                ("packActionLabel", "Update pack"),
                ("shadersCounter", "1 of 2"),
            ] {
                let got = read(&tree, name, "text");
                if got != want {
                    differences.push(format!("{at_size}: {name} text {got:?} != {want:?}"));
                }
            }
            let div_x: f64 = read(&tree, "previewDivider", "x").parse().unwrap_or(0.0);
            let box_w: f64 = read(&tree, "previewBox", "width").parse().unwrap_or(0.0);
            // The preview keeps the board's 830 by 450 at any width, and the parameters end at the board's 1090.
            let number = |name: &str, property: &str| read(&tree, name, property).parse::<f64>().unwrap_or(f64::NAN);
            let box_h = number("previewBox", "height");
            if !same(box_h, box_w * 450.0 / 830.0) || (width * 10 == height * 16 && !same(box_w, 830.0 * k)) {
                differences.push(format!("{at_size}: preview {box_w} by {box_h}, not the board's 830 by 450 scaled to the column"));
            }
            let aside_bottom = number("shadersAside", "y") + number("shadersAside", "height");
            if !same(aside_bottom, 1090.0 * k) {
                differences.push(format!("{at_size}: parameters end at {aside_bottom}, not {}", 1090.0 * k));
            }
            if !same(div_x, box_w / 2.0 - 2.0 * k) {
                differences.push(format!("{at_size}: divider not centered at 0.5 (div_x={div_x}, box_w={box_w})"));
            }
        }
        scene.resize(1920, 1200);
        scene.wait(250);
        assert!(differences.is_empty(), "{}", differences.join("\n"));
        assert!(shown(scene, "shadersLimbBackdrop"), "dimmed EclipseLimbBackdrop visible");
        assert!(shown(scene, "sourceTab.2") && shown(scene, "sourceTab.3") && shown(scene, "sourceTab.4"), "all 5 source pills visible in middle column");

        // Y toggles favourite and updates Favourites category count 0 -> 1.
        assert_eq!(read(&scene.tree(), "shaderCatCount.0", "text"), "0");
        press(scene, sdl, pad, PadControl::North);
        until(scene, "favourite added", |s| read(&s.tree(), "shaderCatCount.0", "text") == "1" && shown(s, "shaderRowStar.0"));

        // LB/RB moves the vertical divider line left/right cleanly.
        let mid_div: f64 = read(&scene.tree(), "previewDivider", "x").parse().unwrap();
        press(scene, sdl, pad, PadControl::LeftShoulder);
        until(scene, "LB moves divider left", |s| read(&s.tree(), "previewDivider", "x").parse::<f64>().unwrap() < mid_div - 10.0);
        press(scene, sdl, pad, PadControl::RightShoulder);
        press(scene, sdl, pad, PadControl::RightShoulder);
        until(scene, "RB moves divider right", |s| read(&s.tree(), "previewDivider", "x").parse::<f64>().unwrap() > mid_div + 10.0);

        // Right stick horizontal scrub smoothly slides the divider without leaving focus.
        let stick_start: f64 = read(&scene.tree(), "previewDivider", "x").parse().unwrap();
        sdl.axis(pad, 2, -20000);
        until(scene, "RS left scrubs divider left", |s| read(&s.tree(), "previewDivider", "x").parse::<f64>().unwrap() < stick_start - 40.0);
        sdl.axis(pad, 2, 0);

        // Hold X compares without filter, release restores active shader.
        let west = sdl_button(PadControl::West).unwrap();
        sdl.press(pad, west, true);
        until(scene, "X held hides filter", |s| read(&s.tree(), "previewAfterWords", "text") == "No filter");
        sdl.press(pad, west, false);
        until(scene, "X release restores filter", |s| read(&s.tree(), "previewAfterWords", "text") == "crt-royale");

        // Navigate across console sidebar, categories, search, source tabs, preset list, and inline sliders.
        press(scene, sdl, pad, PadControl::Left);
        until(scene, "left reaches console sidebar", |s| {
            let tree = s.tree();
            (0..14).any(|i| read(&tree, &format!("consoleRowRing.{i}"), "visible") == "true")
        });
        press(scene, sdl, pad, PadControl::Right);
        until(scene, "right returns to preset list", |s| read(&s.tree(), "shaderRowRing.0", "visible") == "true");
        press(scene, sdl, pad, PadControl::Up);
        until(scene, "up reaches category tabs", |s| read(&s.tree(), "shaderCatRing.1", "visible") == "true");
        press(scene, sdl, pad, PadControl::Up);
        press(scene, sdl, pad, PadControl::Up);
        until(scene, "up reaches the folder pills", |s| read(&s.tree(), "shaderFolderRing.0", "visible") == "true");
        press(scene, sdl, pad, PadControl::Up);
        until(scene, "up reaches source tab", |s| read(&s.tree(), "sourceRing.1", "visible") == "true");
        press(scene, sdl, pad, PadControl::Left);
        until(scene, "left toggles source tab", |s| read(&s.tree(), "sourceRing.0", "visible") == "true");
        press(scene, sdl, pad, PadControl::Right);
        until(scene, "right restores pack source", |s| read(&s.tree(), "sourceRing.1", "visible") == "true");
        press(scene, sdl, pad, PadControl::Down);
        press(scene, sdl, pad, PadControl::Down);
        press(scene, sdl, pad, PadControl::Down);
        press(scene, sdl, pad, PadControl::Down);
        until(scene, "down returns to preset list", |s| read(&s.tree(), "shaderRowRing.0", "visible") == "true");
        press(scene, sdl, pad, PadControl::Right);
        until(scene, "right reaches inline parameter controls", |s| {
            read(&s.tree(), "shaderSliderRing.0", "visible") == "true" || read(&s.tree(), "paramSearchRing", "visible") == "true"
        });
        if read(&scene.tree(), "shaderSliderRing.0", "visible") != "true" {
            press(scene, sdl, pad, PadControl::Down);
            until(scene, "down reaches first inline slider", |s| read(&s.tree(), "shaderSliderRing.0", "visible") == "true");
        }
        let before_slider = read(&scene.tree(), "shaderSliderVal.0", "text");
        press(scene, sdl, pad, PadControl::Right);
        until(scene, "right steps slider live", |s| read(&s.tree(), "shaderSliderVal.0", "text") != before_slider);
        let (psx, psy) = centre(scene, "paramSearchBar");
        scene.click(psx, psy);
        wait_for(scene, "settingsModel", "typing", "true", 2000);
        until(scene, "param search keyboard shown", |s| shown(s, "settingsKeyboard"));
        scene.key(0x5A, 0);
        press(scene, sdl, pad, PadControl::West);
        until(scene, "param search filters sliders", |s| s.property("settingsModel", "shadersBoard").contains("\"sliders\":[]"));
        scene.click(psx, psy);
        wait_for(scene, "settingsModel", "typing", "true", 2000);
        until(scene, "param search keyboard reopened", |s| shown(s, "settingsKeyboard"));
        press(scene, sdl, pad, PadControl::East);
        press(scene, sdl, pad, PadControl::West);
        until(scene, "param search cleared", |s| s.property("settingsModel", "shadersBoard").contains("glow"));
        let (prx, pry) = centre(scene, "paramResetButton");
        scene.click(prx, pry);
        until(scene, "reset restores default slider value", |s| read(&s.tree(), "shaderSliderVal.0", "text") == before_slider);

        // Remove the pack via #14 confirm dialog: Cancel leaves pack, Confirm clears DIR_SHADERS.
        let (rx, ry) = centre(scene, "removePackButton");
        scene.click(rx, ry);
        until(scene, "remove confirm opens", |s| s.property("settingsModel", "shadersBoard").contains("\"confirmOpen\":true"));
        press(scene, sdl, pad, PadControl::East);
        until(scene, "cancel closes confirm", |s| s.property("settingsModel", "shadersBoard").contains("\"confirmOpen\":false") && !shown(s, "dialogDisc"));
        until(scene, "navScope regains focus after cancel", |s| s.property("shadersNavScope", "activeFocus") == "true");
        let pack = platform.directory(DIR_SHADERS).unwrap().unwrap();
        assert!(pack.join("pack/crt/crt-royale.slangp").exists());
        assert!(pack.join("custom/user.slangp").exists());
        scene.click(rx, ry);
        until(scene, "remove confirm reopens", |s| s.property("settingsModel", "shadersBoard").contains("\"confirmOpen\":true"));
        press(scene, sdl, pad, PadControl::Right);
        press(scene, sdl, pad, PadControl::South);
        until(scene, "pack cleared locally", |s| !pack.join("pack").exists() && pack.join("custom/user.slangp").exists() && !shown(s, "dialogDisc"));
        assert!(pack.join("custom/user.slang").exists());
        until(scene, "navScope regains focus", |s| s.property("shadersNavScope", "activeFocus") == "true");
        until(scene, "action label switches to Download pack", |s| read(&s.tree(), "packActionLabel", "text") == "Download pack");

        // Download pack via loopback server: verify Zone 2 D-pad nav + QML Cancel, then immediate preset refresh.
        let zip_bytes = stored_zip(&[
            ("slang-shaders-master/crt/downloaded_crt.slang", ROYALE_SLANG.as_bytes()),
            ("slang-shaders-master/crt/downloaded_crt.slangp", b"shaders = 1\nshader0 = downloaded_crt.slang\n"),
        ]);
        let (pack_url, held_url, release_rest, stop_pack_server) = spawn_streamed_pack_server(zip_bytes);
        let (cx, cy) = centre(scene, "consoleRow.0");
        scene.click(cx, cy);
        for _ in 0..20 {
            if read(&scene.tree(), "openFolderRing", "visible") == "true" {
                break;
            }
            press(scene, sdl, pad, PadControl::Down);
        }
        assert_eq!(read(&scene.tree(), "openFolderRing", "visible"), "true");
        press(scene, sdl, pad, PadControl::Down);
        until(scene, "Zone 2 D-pad lights packActionRing", |s| read(&s.tree(), "packActionRing", "visible") == "true");
        assert!(scene.set_property("settingsModel", "shadersPackUrl", &held_url));
        press(scene, sdl, pad, PadControl::South);
        until(scene, "progress track and Cancel shown", |s| shown(s, "packProgressTrack") && read(&s.tree(), "packActionLabel", "text") == "Cancel");
        let (dx, dy) = centre(scene, "packActionButton");
        scene.click(dx, dy);
        until(scene, "Cancel click stops active transfer cleanly", |s| {
            !shown(s, "packProgressTrack") && read(&s.tree(), "packActionLabel", "text") == "Download pack"
        });
        assert!(!pack.join("pack").exists());

        assert!(scene.set_property("settingsModel", "shadersPackUrl", &pack_url));
        scene.click(dx, dy);
        until(scene, "streamed download starts with Cancel", |s| shown(s, "packProgressTrack") && read(&s.tree(), "packActionLabel", "text") == "Cancel");
        release_rest.store(true, std::sync::atomic::Ordering::Release);
        until(scene, "downloaded pack extracted and visible", |s| {
            let board = s.property("settingsModel", "shadersBoard");
            assert!(!board.contains("\"errorWords\":\"Could not") && !board.contains("\"errorWords\":\"Download"), "pack error: {board}");
            pack.join("pack/crt/downloaded_crt.slangp").is_file()
                && read(&s.tree(), "packActionLabel", "text") == "Update pack"
                && board.contains("libretro · 1")
        });
        stop_pack_server.store(true, std::sync::atomic::Ordering::Release);
        let (s1x, s1y) = centre(scene, "sourceTab.1");
        scene.click(s1x, s1y);
        until(scene, "downloaded preset listed in libretro tab", |s| {
            s.property("settingsModel", "shadersBoard").contains("downloaded crt")
        });

        press_handoff(scene, sdl, pad, PadControl::East, "B returns to Settings", |s| {
            s.property("settingsModel", "shadersShown") == "false" && s.property("screens", "shown") == "Settings"
        });
    });
}

pub fn oracle_gpu() {
    with_shaders_world("qt-app-eclipse-shaders-gpu", true, |scene, sdl, pad, _| {
        scene.resize(1920, 1200);
        scene.wait(300);
        let (tx, ty) = centre(scene, "shaderRow.1");
        scene.click(tx, ty);
        until(scene, "tint-preview active with Vulkan feed", |s| {
            read(&s.tree(), "presetHeading", "text") == "tint-preview" && s.property("settingsModel", "shaderPreviewFeed") != "0" && s.property("settingsModel", "shaderPreviewPending") == "false"
        });
        scene.wait(400);
        picture(scene, "shaders-1920x1200-card.png");
        scene.resize(1920, 1200);
        scene.wait(300);

        // Sample unfiltered left side vs magenta-tinted right side at 1920x1200 (y=328 hits pure #17306E sky).
        let left_pt = (1150.0, 328.0);
        let mid_pt = (1340.0, 328.0);
        let right_pt = (1650.0, 328.0);
        let cols = scene.colours_at(&[left_pt, right_pt]);
        let (left, right) = (cols[0].expect("left pixel"), cols[1].expect("right pixel"));
        assert!(i16::from(left.b) > i16::from(left.r) + 30, "unfiltered sky blue on left: {left:?}");
        assert!(i16::from(right.r) > i16::from(left.r) + 40 && i16::from(right.r) > i16::from(right.g) + 30, "filtered tint shifted toward magenta on right: left={left:?} right={right:?}");

        // Move split line left via LB so mid_pt flips from unfiltered to tinted.
        let mid_before = scene.colours_at(&[mid_pt])[0].expect("mid before");
        for _ in 0..3 {
            press(scene, sdl, pad, PadControl::LeftShoulder);
        }
        scene.wait(250);
        let mid_after = scene.colours_at(&[mid_pt])[0].expect("mid after");
        assert!(i16::from(mid_after.r) > i16::from(mid_before.r) + 40, "LB moved split boundary past mid_pt: before={mid_before:?} after={mid_after:?}");

        // Smooth right-stick tilt right scrubs divider back past mid_pt while leaving right_pt tinted.
        sdl.axis(pad, 2, 16000);
        until(scene, "RS right scrubs divider past mid_pt", |s| {
            let col = s.colours_at(&[mid_pt])[0].expect("mid restored");
            i16::from(col.b) > i16::from(col.r) + 30 && i16::from(col.r) < i16::from(mid_after.r) - 40
        });
        sdl.axis(pad, 2, 0);
        scene.wait(100);
        let tree = scene.tree();
        let div_scene_x = read(&tree, "previewBox", "x").parse::<f64>().unwrap() + read(&tree, "previewDivider", "x").parse::<f64>().unwrap();
        assert!(div_scene_x < right_pt.0 - 40.0, "RS stopped before right_pt (div_scene_x={div_scene_x})");

        // Hold X shows unfiltered pixels across the entire box, release restores tint.
        let west = sdl_button(PadControl::West).unwrap();
        sdl.press(pad, west, true);
        scene.wait(200);
        let held_right = scene.colours_at(&[right_pt])[0].expect("right while X held");
        assert!(i16::from(held_right.b) > i16::from(held_right.r) + 30 && i16::from(held_right.r) < i16::from(right.r) - 40, "X hold shows unfiltered: held={held_right:?} vs filtered={right:?}");
        sdl.press(pad, west, false);
        scene.wait(200);
    });
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let sum = crc32(data);
        let len = data.len() as u32;
        let name_b = name.as_bytes();
        let name_len = name_b.len() as u16;
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&sum.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(data);

        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&sum.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn spawn_streamed_pack_server(zip: Vec<u8>) -> (String, String, std::sync::Arc<std::sync::atomic::AtomicBool>, std::sync::Arc<std::sync::atomic::AtomicBool>) {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let release = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(AtomicBool::new(false));
    let release_bg = release.clone();
    let stop_bg = stop.clone();
    std::thread::spawn(move || {
        let _ = listener.set_nonblocking(true);
        while !stop_bg.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut req = [0u8; 512];
                    let _ = stream.read(&mut req);
                    let req_line = String::from_utf8_lossy(&req);
                    let path = req_line.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/");
                    if path == "/held" {
                        let stop_conn = stop_bg.clone();
                        std::thread::spawn(move || {
                            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10000\r\nConnection: close\r\n\r\nPK\x03\x04partial");
                            let _ = stream.flush();
                            for _ in 0..100 {
                                if stop_conn.load(Ordering::Acquire) {
                                    break;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(50));
                                if stream.write_all(b"x").is_err() {
                                    break;
                                }
                            }
                        });
                    } else {
                        let zip_clone = zip.clone();
                        let rel_conn = release_bg.clone();
                        let stop_conn = stop_bg.clone();
                        std::thread::spawn(move || {
                            let hdr = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", zip_clone.len());
                            let split = zip_clone.len() / 2;
                            let _ = stream.write_all(hdr.as_bytes());
                            let _ = stream.write_all(&zip_clone[..split]);
                            let _ = stream.flush();
                            for _ in 0..200 {
                                if rel_conn.load(Ordering::Acquire) || stop_conn.load(Ordering::Acquire) {
                                    break;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(25));
                            }
                            let _ = stream.write_all(&zip_clone[split..]);
                            let _ = stream.flush();
                        });
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    (format!("http://{addr}/pack.zip"), format!("http://{addr}/held"), release, stop)
}
