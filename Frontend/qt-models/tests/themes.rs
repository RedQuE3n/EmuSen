//! The Themes tab's facts (EmuSen_Qt.md §3.8) over a scratch themes store holding one theme of each kind: the rows, the id
//! resolved, the check, when Use is offered, and the ES-DE theme in use with its choices as they are stored.

use emusen_qt_models::esde_shelves::{settings_of, theme_key};
use emusen_qt_models::themes::{self, Checked, Kind, Resolved, BUILT_IN, REFERENCE};
use serde_json::json;
use std::path::{Path, PathBuf};

const REFERENCE_MANIFEST: &str = include_str!("../../themes/emusen/theme.json");
const ECLIPSE_MANIFEST: &str = include_str!("../../themes/eclipse/theme.json");
/// The reference alone as the program's built-ins, for the tests of the store's rows.
const REFERENCE_ONLY: &[(&str, &str)] = &[(REFERENCE, REFERENCE_MANIFEST)];
const CLEAN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../theme-check/tests/themes/clean");
const LITERAL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../theme-check/tests/themes/literal");

/// A scratch store: `dawn`, a copy of theme-check's clean package; `book`, a small ES-DE theme; and folders that are no theme.
fn store(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("emusen-themes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy(Path::new(CLEAN), &root.join("dawn"));
    let book = root.join("book");
    std::fs::create_dir_all(book.join("snes")).unwrap();
    std::fs::write(book.join("capabilities.xml"), "<themeCapabilities><themeName>Picture Book</themeName><variant name=\"one\"><selectable>true</selectable></variant><variant name=\"two\"><selectable>true</selectable></variant></themeCapabilities>").unwrap();
    std::fs::write(book.join("theme.xml"), "<theme><view name=\"system, gamelist\"><text name=\"t\"><text>x</text></text></view></theme>").unwrap();
    std::fs::create_dir_all(root.join("notes")).unwrap();
    copy(Path::new(CLEAN), &root.join(".hidden"));
    copy(Path::new(CLEAN), &root.join("emusen"));
    root
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn the_reference_comes_first_then_each_theme_of_the_store_in_name_order() {
    let root = store("rows");
    let listing = themes::listing(&json!({}), Some(&root), REFERENCE_ONLY);
    let ids: Vec<(&str, Kind)> = listing.rows.iter().map(|r| (r.id.as_str(), r.kind)).collect();
    assert_eq!(ids, [(REFERENCE, Kind::EmuSen), ("book", Kind::Esde), ("dawn", Kind::EmuSen)], "no folder that is not a theme, hidden, or named as the reference");
    let reference = &listing.rows[0];
    assert_eq!((reference.name.as_str(), reference.api.as_str(), reference.variants.as_str()), ("EmuSen", "1.3", "dark and light"));
    assert_eq!(reference.preview, "qrc:/emusen/themes/emusen/assets/previews/home.png");
    assert!(reference.current && reference.checked == Checked::Ok, "the reference is in use with nothing stored, and built clean");
    let book = &listing.rows[1];
    assert_eq!((book.name.as_str(), book.api.as_str(), book.variants.as_str()), ("Picture Book", "ES-DE", "2 variants"));
    assert!(listing.words.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn both_built_ins_come_first_and_a_blank_setting_still_gives_the_reference() {
    let root = store("built-ins");
    // A store folder named as a built-in is left out, as one named as the reference is.
    copy(Path::new(CLEAN), &root.join("eclipse"));
    let built_ins = [(BUILT_IN[0], REFERENCE_MANIFEST), (BUILT_IN[1], ECLIPSE_MANIFEST)];
    let listing = themes::listing(&json!({}), Some(&root), &built_ins);
    let ids: Vec<(&str, Kind)> = listing.rows.iter().map(|r| (r.id.as_str(), r.kind)).collect();
    assert_eq!(ids, [("emusen", Kind::EmuSen), ("eclipse", Kind::EmuSen), ("book", Kind::Esde), ("dawn", Kind::EmuSen)]);
    let eclipse = &listing.rows[1];
    // The API version Eclipse's own manifest declares, its one owner.
    let declared: serde_json::Value = serde_json::from_str(ECLIPSE_MANIFEST).expect("Eclipse's theme.json");
    let api = declared["api"].as_str().expect("its api");
    assert_eq!(
        (eclipse.name.as_str(), eclipse.api.as_str(), eclipse.variants.as_str(), eclipse.preview.as_str()),
        ("Eclipse", api, "dark and light", "qrc:/emusen/themes/eclipse/assets/previews/home.png")
    );
    let eclipse_shots = themes::package_previews(ECLIPSE_MANIFEST, &themes::built_in_folder("eclipse"));
    assert_eq!(eclipse_shots.len(), 3, "Eclipse manifest declares 3 built-in preview screenshots");
    assert_eq!(eclipse_shots[0].image, "qrc:/emusen/themes/eclipse/assets/previews/home.png");
    assert!(eclipse.checked == Checked::Ok && !eclipse.current && eclipse.usable(), "a built-in is built clean and may be used");
    assert!(listing.rows[0].current, "with nothing stored the reference is in use");
    // A blank setting is the reference's, which the host never loads as a second theme.
    assert_eq!(themes::chosen_of(&json!({})), REFERENCE);
    assert_eq!(themes::resolve("", Some(&root)).host_folder(), "");
    // Eclipse resolves to its folder in the resources, never to the store's folder of that name.
    assert_eq!(themes::resolve("eclipse", Some(&root)), Resolved::BuiltIn("eclipse".into()));
    assert_eq!(themes::resolve("eclipse", None).host_folder(), "qrc:/emusen/themes/eclipse/");
    let listing = themes::listing(&json!({ "EmuSenTheme": "eclipse" }), Some(&root), &built_ins);
    assert_eq!(listing.rows.iter().filter(|r| r.current).map(|r| r.id.as_str()).collect::<Vec<_>>(), ["eclipse"]);
    assert!(listing.words.is_empty(), "{}", listing.words);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn use_is_offered_only_for_a_theme_checked_clean_and_not_in_use() {
    let root = store("usable");
    let mut rows = themes::listing(&json!({}), Some(&root), REFERENCE_ONLY).rows;
    assert!(!rows[0].usable(), "the reference is in use");
    assert!(!rows[2].usable(), "a package not yet checked");
    rows[2].checked = Checked::Findings(vec!["dawn/screens/Home.qml:3 literal".into()]);
    assert!(!rows[2].usable(), "a package with findings has no Use");
    assert_eq!(rows[2].value(), "1 finding");
    rows[2].checked = Checked::Ok;
    assert!(rows[2].usable());
    assert!(!rows[1].usable(), "an ES-DE theme not yet checked");
    rows[1].checked = Checked::Ok;
    assert!(rows[1].usable(), "an ES-DE theme checked clean is chosen like a package");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_stored_id_resolves_through_the_store_and_a_missing_one_falls_back_with_words() {
    let root = store("resolve");
    assert_eq!(themes::resolve("", Some(&root)), Resolved::Reference);
    assert_eq!(themes::resolve(REFERENCE, Some(&root)), Resolved::Reference, "emusen is the reference in the resources, never a folder");
    assert_eq!(themes::resolve("dawn", Some(&root)), Resolved::Theme { folder: root.join("dawn"), kind: Kind::EmuSen });
    assert_eq!(themes::resolve("dawn", Some(&root)).host_folder(), root.join("dawn").to_string_lossy());
    for id in ["gone", "../dawn", ".hidden", "notes"] {
        let resolved = themes::resolve(id, Some(&root));
        assert_eq!(resolved, Resolved::Missing, "{id}");
        assert_eq!(resolved.host_folder(), "");
        assert!(resolved.words(id).contains("EmuSen's own theme is shown"), "{id}");
    }
    let book = themes::resolve("book", Some(&root));
    assert_eq!((book.host_folder().as_str(), book.words("book").is_empty()), ("", false), "an ES-DE theme is not drawn by the host");
    let listing = themes::listing(&json!({ "EmuSenTheme": "gone" }), Some(&root), REFERENCE_ONLY);
    assert_eq!(listing.chosen, "gone");
    assert!(listing.rows[0].current, "the reference stands in");
    assert!(listing.words.contains("“gone”"), "{}", listing.words);
    let listing = themes::listing(&json!({ "EmuSenTheme": "dawn" }), Some(&root), REFERENCE_ONLY);
    assert_eq!(listing.rows.iter().filter(|r| r.current).map(|r| r.id.as_str()).collect::<Vec<_>>(), ["dawn"]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_package_is_checked_by_theme_check_and_an_es_de_theme_by_its_measure() {
    let root = store("check");
    // theme-audit stood in for by a script that finds nothing, as theme-check's own tests do; the static step is real.
    let audit = root.join("audit.sh");
    let ran = root.join("audit-ran");
    std::fs::write(&audit, format!("#!/bin/bash\ntouch \"{}\"\nexit 0\n", ran.display())).unwrap();
    assert!(std::process::Command::new("chmod").arg("+x").arg(&audit).status().unwrap().success(), "the stand-in made runnable");
    assert_eq!(themes::check_package(&root.join("dawn"), Some(&audit)), Checked::Ok);
    assert!(ran.exists(), "ok only once the loaded step ran");
    match themes::check_package(Path::new(LITERAL), Some(&audit)) {
        Checked::Findings(found) => assert!(!found.is_empty() && found.iter().all(|f| f.starts_with("literal/")), "{found:?}"),
        other => panic!("a literal in a part is a finding: {other:?}"),
    }
    match themes::check_package(&root.join("dawn"), None) {
        Checked::Findings(found) => assert!(found[0].contains("theme-audit"), "{found:?}"),
        other => panic!("without the loaded step there is no clean check: {other:?}"),
    }
    let broken = root.join("broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("capabilities.xml"), "<themeCapabilities></themeCapabilities>").unwrap();
    assert!(matches!(themes::check_esde(&broken), Checked::Findings(_)), "an ES-DE theme with no theme.xml is themed for no system");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_id_stored_is_the_setting_s_or_the_reference_s() {
    assert_eq!(themes::chosen_of(&json!(null)), REFERENCE);
    assert_eq!(themes::chosen_of(&json!({ "EmuSenTheme": "  " })), REFERENCE);
    assert_eq!(themes::chosen_of(&json!({ "EmuSenTheme": "dawn" })), "dawn");
    assert!(themes::valid_id("dawn") && !themes::valid_id("a/b") && !themes::valid_id("..") && !themes::valid_id(""));
}

#[test]
fn settings_opens_from_home_and_the_home_card_and_holds_the_themes_tab_under_it() {
    use emusen_qt_models::screens::{step, step_in, Ask, Shown, POWER_PLACE, SETTINGS_PLACE, THEMES};
    let act = |key: &str| Ask::Act(key.to_owned());
    assert_eq!(step(Shown::Home, &Ask::Place(SETTINGS_PLACE)), Some((Shown::Settings, None)), "Home's Settings place");
    assert_eq!(step(Shown::HomeCard, &act("settings")), Some((Shown::Settings, None)), "the Home card's Settings row");
    assert_eq!(step(Shown::Home, &Ask::Place(POWER_PLACE)).map(|s| s.0), Some(Shown::HomeCard), "Power unchanged");
    assert_eq!(step(Shown::Settings, &act(THEMES)), Some((Shown::Themes, None)), "Library ▸ Themes");
    assert_eq!(step(Shown::Settings, &Ask::Back), Some((Shown::Home, None)));
    assert_eq!(step(Shown::Settings, &act("home")), Some((Shown::Home, None)));
    assert_eq!(step(Shown::Settings, &act("shell")), None, "a door of a later piece goes nowhere yet");
    assert_eq!(step(Shown::Themes, &Ask::Back), Some((Shown::Settings, None)), "B goes back to Settings");
    assert_eq!(step(Shown::Themes, &act("home")), Some((Shown::Home, None)));
    assert_eq!(step(Shown::Themes, &act("check")), None, "Check is the tab's own");
    assert_eq!(step(Shown::Themes, &Ask::Play), None);
    // Over an ES-DE theme the card's row opens Settings too, and leaving it returns to the theme's view.
    assert_eq!(step_in(true, Shown::HomeCard, &act("settings")), Some((Shown::Settings, None)));
    assert_eq!(step_in(true, Shown::Settings, &Ask::Back), Some((Shown::Esde, None)));
    assert_eq!(step_in(true, Shown::Themes, &Ask::Back), Some((Shown::Settings, None)));
}

/// `book`'s capabilities in full: two variants and a hidden one, two colour schemes, three font sizes, two languages, two
/// aspect ratios, a profile of its own and the slide suppressed.
const BOOK_CAPABILITIES: &str = "<themeCapabilities><themeName>Picture Book</themeName>\
    <variant name=\"one\"><label>One</label><selectable>true</selectable></variant><variant name=\"two\"><selectable>true</selectable></variant>\
    <variant name=\"hidden\"></variant>\
    <colorScheme name=\"dark\"><label>Dark</label></colorScheme><colorScheme name=\"light\"><label>Light</label></colorScheme>\
    <fontSize>large</fontSize><fontSize>medium</fontSize><fontSize>small</fontSize>\
    <language>en_US</language><language>de_DE</language>\
    <aspectRatio>16:9</aspectRatio><aspectRatio>4:3</aspectRatio>\
    <transitions name=\"calm\"><label>Calm</label><selectable>true</selectable><systemToSystem>fade</systemToSystem></transitions>\
    <suppressTransitionProfiles><entry>builtin-slide</entry></suppressTransitionProfiles></themeCapabilities>";

#[test]
fn every_choice_the_capabilities_declare_is_listed_at_what_is_stored_or_where_the_loader_falls_back() {
    let root = store("choices");
    std::fs::write(root.join("book/capabilities.xml"), BOOK_CAPABILITIES).unwrap();
    let book = root.join("book");
    let chosen = |stored: serde_json::Value| {
        let mut settings = json!({});
        themes::choose_esde(&mut settings, &book);
        settings["BigPicture"] = json!({ theme_key(book.to_str().unwrap()): stored });
        let mut rows = themes::listing(&json!({}), Some(&root), REFERENCE_ONLY).rows;
        let in_use = themes::mark(&mut rows, &settings, Some(&root)).expect("book is in use");
        (rows, in_use)
    };
    let (rows, in_use) = chosen(json!({}));
    assert_eq!(rows.iter().filter(|r| r.current).map(|r| r.id.as_str()).collect::<Vec<_>>(), ["book"], "no EmuSen theme is in use beside it");
    assert_eq!(in_use.root, book);
    let listed: Vec<(&str, &str, Vec<&str>)> =
        in_use.choices.iter().map(|c| (c.key, c.value(), c.options.iter().map(|o| o.0.as_str()).collect())).collect();
    assert_eq!(
        listed,
        [
            ("Variant", "One", vec!["one", "two"]),
            ("ColorScheme", "Dark", vec!["dark", "light"]),
            ("FontSize", "medium", vec!["medium", "large", "small"]),
            ("Language", "en_US", vec!["en_US", "de_DE"]),
            ("AspectRatio", "Automatic", vec!["automatic", "16:9", "4:3"]),
            ("Transitions", "Automatic", vec!["automatic", "calm", "builtin-instant", "builtin-fade"]),
        ],
        "a hidden variant and a suppressed profile are not offered; nothing stored is the loader's fallback"
    );
    let (_, in_use) = chosen(json!({ "Variant": "two", "colorScheme": "light", "FontSize": "small", "AspectRatio": "4:3", "Transitions": "gone" }));
    let values: Vec<&str> = in_use.choices.iter().map(|c| c.value()).collect();
    assert_eq!(values, ["two", "Light", "small", "en_US", "4:3", "Automatic"], "stored values, either key form; one not offered falls back");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_choice_steps_round_and_is_stored_under_the_theme_s_folder_as_the_view_reads_it() {
    let root = store("store");
    std::fs::write(root.join("book/capabilities.xml"), BOOK_CAPABILITIES).unwrap();
    let book = root.join("book");
    let mut settings = json!({ "EmuSenTheme": "dawn", "BigPicture": "not a table" });
    themes::choose_esde(&mut settings, &book);
    assert!(settings_of(&settings).themed, "the ES-DE theme is the library's look");
    let mut rows = themes::listing(&json!({}), Some(&root), REFERENCE_ONLY).rows;
    let mut choices = themes::mark(&mut rows, &settings, Some(&root)).unwrap().choices;
    assert_eq!(choices[0].step(-1), "two", "Left from the first goes round to the last");
    assert_eq!(choices[0].step(1), "one");
    assert_eq!(choices[5].step(2), "builtin-instant");
    themes::store_choice(&mut settings, &book, choices[0].key, "two");
    themes::store_choice(&mut settings, &book, "ColorScheme", "light");
    let view: serde_json::Value = serde_json::from_str(&settings_of(&settings).text).unwrap();
    assert_eq!(view["theme"], book.to_str().unwrap());
    assert_eq!(view["choices"], json!({ "Variant": "two", "ColorScheme": "light" }), "the view's settings carry the choices stored");
    // Back to an EmuSen package: its id stored, the ES-DE theme's folder and choices kept for a return.
    themes::choose_own(&mut settings, "dawn");
    assert!(!settings_of(&settings).themed);
    assert_eq!(settings["LibraryStyle"], "Mistress");
    themes::mark(&mut rows, &settings, Some(&root));
    assert_eq!(rows.iter().filter(|r| r.current).map(|r| r.id.as_str()).collect::<Vec<_>>(), ["dawn"]);
    themes::choose_esde(&mut settings, &book);
    assert_eq!(themes::mark(&mut rows, &settings, Some(&root)).unwrap().choices[0].value(), "two", "the choices kept");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn splash_pool_and_catalog_metadata_roundtrip_cleanly() {
    let mut settings = json!({});
    assert_eq!(themes::splash_pool_of(&settings), "Eclipse");
    themes::store_splash_pool(&mut settings, "Moonrise");
    assert_eq!(themes::splash_pool_of(&settings), "Moonrise");
    assert_eq!(settings[themes::SPLASH_SETTING], "Moonrise");
    assert!(!themes::CATALOG_ENTRIES.is_empty());
    let built_ins = [(BUILT_IN[0], REFERENCE_MANIFEST), (BUILT_IN[1], ECLIPSE_MANIFEST)];
    let listing = themes::listing(&settings, None, &built_ins);
    assert_eq!(listing.splash_pool, "Moonrise");
    assert_eq!(listing.rows[0].licence, "EmuSen Built-In");
    assert_eq!(listing.rows[1].licence, "EmuSen Built-In");
}

#[test]
fn catalog_json_parses_esde_entries_and_screenshots() {
    let raw = r#"{
        "format": "emusen-themes",
        "version": 1,
        "themes": [
            {
                "name": "Adroit",
                "author": "Rick",
                "folder": "upstream/adroit-es-de",
                "url": "https://github.com/RickAndTired/adroit-es-de.git",
                "branch": "main",
                "commit": "b10faf91accb0f47fba0ec3b6be284f7ed74d1a4",
                "licence": "CC-BY-NC-SA",
                "emusen": {
                    "rating": "major",
                    "notes": "video elements show still image only",
                    "missing": ["video.playback", "video.delay"]
                },
                "variants": ["Grid Covers", "List"],
                "colorSchemes": ["Dark", "Light"],
                "aspectRatios": ["16:10", "16:9", "4:3"],
                "fontSizes": ["Medium", "Large"],
                "transitions": ["Slide", "Fade"],
                "languages": ["en_US", "de_DE"],
                "screenshots": [
                    { "image": "https://gitlab.com/es-de/themes/themes-list/-/raw/master/screenshots/adroit-es-de/adroit_01.jpg", "caption": "System view" },
                    { "image": "https://raw.githubusercontent.com/RedQuE3n/emusen-themes/main/adroit_02.jpg", "caption": "Gamelist view" },
                    { "image": "file:///etc/passwd", "caption": "Rejected local file" },
                    { "image": "qrc:/emusen/themes/emusen/assets/previews/home.png", "caption": "Rejected qrc" },
                    { "image": "https://evil.example.com/ssrf.jpg", "caption": "Rejected host" },
                    { "image": "http://127.0.0.1:9999/ssrf.png", "caption": "Rejected loopback" }
                ]
            },
            {
                "name": "Analogue OS Menu",
                "author": "ant",
                "folder": "upstream/analogue-os-menu-es-de",
                "url": "https://gitlab.com/thraeg-group/grimmlex-es-de.git",
                "commit": "1234567890abcdef",
                "licence": null,
                "emusen": { "rating": "minor", "notes": "2 minor properties unmapped", "missing": [] },
                "screenshots": [
                    { "image": "https://github.com/org/repo/raw/main/analogue_01.jpg", "caption": "Main menu" }
                ]
            },
            {
                "name": "NXE Menu",
                "author": "someone",
                "folder": "upstream/nxe-menu-es-de",
                "url": "https://github.com/org/nxe.git",
                "commit": "deadbeef",
                "emusen": { "rating": "fails", "notes": "refused by loader", "missing": ["carousel.itemLinearScale"] }
            }
        ]
    }"#;
    let parsed = themes::parse_catalog_json(raw).expect("valid catalog JSON");
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].id, "adroit-es-de");
    assert_eq!(parsed[0].compat, "Compatible");
    assert_eq!(parsed[0].missing.len(), 2);
    assert_eq!(parsed[0].variants, ["Grid Covers", "List"]);
    assert_eq!(parsed[0].screenshots.len(), 2, "file:, qrc:, evil host, and loopback URLs are stripped");
    assert_eq!(parsed[0].screenshots[1].caption, "Gamelist view");
    assert_eq!(parsed[1].id, "analogue-os-menu-es-de");
    assert_eq!(parsed[1].licence, "Unspecified");
    assert_eq!(parsed[1].compat, "Verified");
    assert_eq!(parsed[2].compat, "Experimental");
    assert!(themes::parse_catalog_json("{}").is_err());

    // Loopback screenshots are accepted only when allow_loopback is enabled.
    let parsed_lb = themes::parse_catalog_json_for(raw, true).expect("loopback catalog JSON");
    assert_eq!(parsed_lb[0].screenshots.len(), 3);
    assert!(!themes::is_allowed_screenshot_url("https://gitlab.com/a/../b.jpg", false));
    assert!(!themes::is_allowed_screenshot_url("https://gitlab.com/user@host/a.jpg", false));
    assert!(!themes::is_allowed_screenshot_url("https://gitlab.com/a\\b.jpg", false));
    assert!(!themes::is_allowed_screenshot_url("https://gitlab.com/a b.jpg", false));
}

#[test]
fn archive_url_builder_supports_github_gitlab_and_rejects_unsafe_inputs() {
    assert_eq!(
        themes::archive_url_for("https://github.com/RickAndTired/adroit-es-de.git", "b10faf91", "main", false).unwrap(),
        "https://github.com/RickAndTired/adroit-es-de/archive/b10faf91.zip"
    );
    assert_eq!(
        themes::archive_url_for("https://github.com/anthonycaccese/iconic-es-de", "", "master", false).unwrap(),
        "https://github.com/anthonycaccese/iconic-es-de/archive/master.zip"
    );
    assert_eq!(
        themes::archive_url_for("https://gitlab.com/thraeg-group/grimmlex-es-de.git", "abc1234", "main", false).unwrap(),
        "https://gitlab.com/thraeg-group/grimmlex-es-de/-/archive/abc1234/grimmlex-es-de-abc1234.zip"
    );
    assert!(themes::archive_url_for("http://127.0.0.1:8080/theme.zip", "", "main", false).is_err(), "loopback rejected when disabled");
    assert_eq!(
        themes::archive_url_for("http://127.0.0.1:8080/theme.zip", "", "main", true).unwrap(),
        "http://127.0.0.1:8080/theme.zip"
    );
    assert!(themes::archive_url_for("https://github.com/owner/repo?x=1#", "abc", "main", false).is_err());
    assert!(themes::archive_url_for("https://gitlab.com/a/../b.git", "abc", "main", false).is_err());
    assert!(themes::archive_url_for("https://github.com/owner/re@po.git", "abc", "main", false).is_err());
    assert!(themes::archive_url_for("https://github.com/a/b.git", "../evil", "main", false).is_err());
    assert!(themes::archive_url_for("https://evil.example.com/a/b.git", "abc", "main", false).is_err());
    assert!(themes::archive_url_for("", "abc", "main", false).is_err());
}

#[test]
fn preview_cache_paths_route_into_sandbox_store_for_temp_worlds() {
    let tmp_store = std::env::temp_dir().join("emusen-preview-sandbox-test").join("Themes");
    let dir = themes::preview_cache_dir(Some(&tmp_store), "iconic-es-de");
    assert!(dir.starts_with(tmp_store.parent().unwrap().join("cache")), "sandbox store routes preview cache under temp world: {}", dir.display());
    let file = themes::preview_cache_file(Some(&tmp_store), "iconic-es-de", 0, "https://gitlab.com/a/b.png");
    assert_eq!(file, dir.join("shot_00.png"));
    let user_dir = themes::preview_cache_dir(None, "iconic-es-de");
    assert!(user_dir.starts_with(themes::user_cache_root()), "default store routes under user cache root: {}", user_dir.display());
}

fn make_zip(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
    use std::io::{Cursor, Write};
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        for (name, data, mode) in entries {
            let mut opts = zip::write::SimpleFileOptions::default();
            if let Some(m) = mode {
                opts = opts.unix_permissions(*m);
            }
            zw.start_file(*name, opts).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn theme_zip_extractor_strips_top_dir_swaps_atomically_and_blocks_zip_slip() {
    let root = std::env::temp_dir().join(format!("emusen-themes-zip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dest = root.join("sample-es-de");

    // Valid archive with uniform top-level repo folder.
    let valid_zip = make_zip(&[
        ("sample-es-de-abc123/capabilities.xml", b"<themeCapabilities><themeName>Sample</themeName></themeCapabilities>", None),
        ("sample-es-de-abc123/theme.xml", b"<theme><view name=\"system\"></view></theme>", None),
    ]);
    let count = themes::extract_theme_zip(&valid_zip, &dest).expect("valid archive extracts");
    assert_eq!(count, 2);
    assert!(dest.join("capabilities.xml").is_file());
    assert!(dest.join("theme.xml").is_file());
    assert_eq!(themes::kind_of(&dest), Some(Kind::Esde));

    // Reject path traversal (`..`), absolute paths, drive prefixes, and symlinks.
    let traversal = make_zip(&[("../escape.xml", b"bad", None)]);
    assert!(themes::extract_theme_zip(&traversal, &dest).is_err());
    let absolute = make_zip(&[("/etc/passwd", b"bad", None)]);
    assert!(themes::extract_theme_zip(&absolute, &dest).is_err());
    let drive = make_zip(&[("C:evil/theme.xml", b"bad", None)]);
    assert!(themes::extract_theme_zip(&drive, &dest).is_err());
    let mut symlink_buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut symlink_buf);
        let opts = zip::write::SimpleFileOptions::default();
        zw.start_file("repo/theme.xml", opts).unwrap();
        std::io::Write::write_all(&mut zw, b"<theme/>").unwrap();
        zw.add_symlink("repo/link", "/etc/passwd", opts).unwrap();
        zw.finish().unwrap();
    }
    assert!(themes::extract_theme_zip(&symlink_buf.into_inner(), &dest).is_err());
    let non_theme = make_zip(&[("repo/README.md", b"hello", None)]);
    assert!(themes::extract_theme_zip(&non_theme, &dest).is_err());

    // Original installed theme remains untouched after rejected archives.
    assert!(dest.join("capabilities.xml").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn three_zone_controller_navigation_and_preview_modal_state_work_cleanly() {
    use emusen_qt_models::themes::{FilterTarget, InspectorRowKind, NavAction, NavDir, WorkbenchNav};

    let inspector = vec![
        InspectorRowKind::PreviewStage,
        InspectorRowKind::PreviewMode,
        InspectorRowKind::Axis { index: 0, editable: true },
        InspectorRowKind::Axis { index: 1, editable: false },
        InspectorRowKind::ActionFullPreview,
        InspectorRowKind::ActionVerify,
        InspectorRowKind::ActionPrimary,
        InspectorRowKind::ActionOpenFolder,
    ];
    let mut nav = WorkbenchNav::default();
    assert_eq!(nav.zone, 1, "starts on Zone 1 Cards");

    // Zone 1 Cards: col 0 -> Left moves to Zone 0 Filters.
    assert_eq!(nav.move_dir(NavDir::Left, 0, 4, &inspector, 0), NavAction::ZoneChanged);
    assert_eq!(nav.zone, 0);
    assert_eq!(nav.filter_target(), FilterTarget::Format("all"));
    assert_eq!(nav.move_dir(NavDir::Down, 0, 4, &inspector, 0), NavAction::ZoneChanged);
    assert_eq!(nav.filter_target(), FilterTarget::Format("qml"));
    // Right from Zone 0 returns to Zone 1 Cards.
    assert_eq!(nav.move_dir(NavDir::Right, 0, 4, &inspector, 0), NavAction::ZoneChanged);
    assert_eq!(nav.zone, 1);

    // Zone 1 Cards: Right from col 0 selects col 1; Right from col 1 enters Zone 2 Inspector.
    assert_eq!(nav.move_dir(NavDir::Right, 0, 4, &inspector, 0), NavAction::SelectCard(1));
    assert_eq!(nav.move_dir(NavDir::Right, 1, 4, &inspector, 0), NavAction::ZoneChanged);
    assert_eq!(nav.zone, 2);
    assert_eq!(nav.inspector_idx, 0);

    // Zone 2 Inspector: PreviewStage Left returns to Zone 1; PreviewMode and editable Axis step Left/Right.
    assert_eq!(nav.move_dir(NavDir::Down, 1, 4, &inspector, 0), NavAction::ZoneChanged);
    assert_eq!(nav.move_dir(NavDir::Right, 1, 4, &inspector, 0), NavAction::StepPreviewMode(1));
    assert_eq!(nav.move_dir(NavDir::Down, 1, 4, &inspector, 0), NavAction::ZoneChanged);
    assert_eq!(nav.move_dir(NavDir::Right, 1, 4, &inspector, 0), NavAction::StepAxis(0, 1));
    assert_eq!(nav.move_dir(NavDir::Left, 1, 4, &inspector, 0), NavAction::StepAxis(0, -1));
    // Non-editable axis Left returns to Zone 1 Cards.
    assert_eq!(nav.move_dir(NavDir::Down, 1, 4, &inspector, 0), NavAction::ZoneChanged);
    assert_eq!(nav.move_dir(NavDir::Left, 1, 4, &inspector, 0), NavAction::ZoneChanged);
    assert_eq!(nav.zone, 1);

    // Preview Modal focus lock & screenshot cycling.
    nav.open_modal(3);
    assert!(nav.modal_open);
    assert_eq!(nav.modal_shot, 0);
    assert_eq!(nav.move_dir(NavDir::Right, 1, 4, &inspector, 3), NavAction::StepModalShot(1));
    assert_eq!(nav.modal_shot, 1);
    assert_eq!(nav.move_dir(NavDir::Left, 1, 4, &inspector, 3), NavAction::StepModalShot(-1));
    assert_eq!(nav.modal_shot, 0);
    assert_eq!(nav.move_dir(NavDir::Left, 1, 4, &inspector, 3), NavAction::StepModalShot(-1));
    assert_eq!(nav.modal_shot, 2, "wraps backwards to last shot");
    assert_eq!(nav.move_dir(NavDir::Down, 1, 4, &inspector, 3), NavAction::None, "modal locks Up/Down");
    nav.close_modal();
    assert!(!nav.modal_open);
    assert_eq!(nav.zone, 1, "restores prior zone on close");
}

#[test]
fn local_esde_previews_ignores_inc_images_and_detects_screenshots_and_root_previews() {
    let root = std::env::temp_dir().join(format!("emusen-themes-local-prev-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);

    // Folder with only internal _inc/images textures must yield zero previews.
    let internal_only = root.join("internal-only");
    std::fs::create_dir_all(internal_only.join("_inc/images")).unwrap();
    std::fs::write(internal_only.join("theme.xml"), "<theme/>").unwrap();
    std::fs::write(internal_only.join("_inc/images/space.png"), b"png").unwrap();
    std::fs::write(internal_only.join("_inc/images/shadow.png"), b"png").unwrap();
    std::fs::write(internal_only.join("logo.png"), b"png").unwrap();
    assert!(themes::local_esde_previews(&internal_only).is_empty(), "_inc/images textures and non-preview root images are ignored");

    // Folder with screenshots/, previews/, and root *preview*/*screenshot*/*thumb* images detects only those.
    let rich = root.join("rich-theme");
    std::fs::create_dir_all(rich.join("_inc/images")).unwrap();
    std::fs::create_dir_all(rich.join("screenshots")).unwrap();
    std::fs::create_dir_all(rich.join("previews")).unwrap();
    std::fs::write(rich.join("theme.xml"), "<theme/>").unwrap();
    std::fs::write(rich.join("_inc/images/space.png"), b"png").unwrap();
    std::fs::write(rich.join("_inc/images/drop_shadow.png"), b"png").unwrap();
    std::fs::write(rich.join("theme-preview.png"), b"png").unwrap();
    std::fs::write(rich.join("screenshots/system.png"), b"png").unwrap();
    std::fs::write(rich.join("previews/gamelist.jpg"), b"jpg").unwrap();
    let found = themes::local_esde_previews(&rich);
    let urls: Vec<&str> = found.iter().map(|s| s.image.as_str()).collect();
    assert_eq!(urls.len(), 3, "detected root preview + screenshots + previews: {urls:?}");
    assert!(urls.iter().any(|u| u.ends_with("theme-preview.png")), "root *preview*.png detected");
    assert!(urls.iter().any(|u| u.ends_with("screenshots/system.png")), "screenshots/*.png detected");
    assert!(urls.iter().any(|u| u.ends_with("previews/gamelist.jpg")), "previews/*.jpg detected");
    assert!(urls.iter().all(|u| !u.contains("space.png") && !u.contains("shadow.png")), "internal _inc/images excluded: {urls:?}");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn catalog_entry_fallback_matching_handles_exact_suffix_and_name_slug() {
    let raw = r#"{
        "format": "emusen-themes",
        "version": 1,
        "themes": [
            { "name": "Iconic", "folder": "upstream/iconic-es-de", "author": "Samael", "url": "https://github.com/a/b" },
            { "name": "Art Book Next", "folder": "upstream/art-book-next-es-de", "author": "anthonycaccese", "url": "https://github.com/a/c" },
            { "name": "Canvas Editorial", "folder": "upstream/canvas", "author": "anthonycaccese", "url": "https://github.com/a/d" }
        ]
    }"#;
    let catalog = themes::parse_catalog_json(raw).expect("valid catalog");
    assert_eq!(themes::find_catalog_entry(&catalog, "ICONIC-ES-DE").map(|c| c.id.as_str()), Some("iconic-es-de"));
    assert_eq!(themes::find_catalog_entry(&catalog, "iconic").map(|c| c.id.as_str()), Some("iconic-es-de"));
    assert_eq!(themes::find_catalog_entry(&catalog, "canvas-es-de").map(|c| c.id.as_str()), Some("canvas"));
    assert_eq!(themes::find_catalog_entry(&catalog, "art_book_next").map(|c| c.id.as_str()), Some("art-book-next-es-de"));
    assert_eq!(themes::find_catalog_entry(&catalog, "Canvas Editorial").map(|c| c.id.as_str()), Some("canvas"));
    assert_eq!(themes::find_catalog_entry(&catalog, "unmatched-theme"), None);
    assert_eq!(themes::slugify_id("Art Book Next!"), "art-book-next");
}
