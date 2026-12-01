//! What the program reads before its window opens: the platform library's path and the player's settings that shape the
//! start, as plain values handed to the window's root as its initial properties (EmuSen_Qt.md §1.2.1: no static carries them).

use cxx_qt_lib::{QMap, QMapPair_QString_QVariant, QString, QStringList, QVariant};
use emusen_platform_client::galaxia::consts::{DIR_ARTWORK, DIR_MEDIA, DIR_SCREENSHOTS, DIR_THEMES};
use emusen_qt_models::play::Windowed;
use emusen_qt_models::settings_source::ClientSettings;
use emusen_qt_models::{esde_shelves, themes};
use emusen_platform_client::Platform;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The platform library's file name, found beside the program when nothing names another.
pub const LIBRARY_FILE: &str = "libemusen_platform.so";

/// The window comes up full screen: Big Picture is the program's only interface for now (the tester decided, 2026-11-13;
/// EmuSen_Qt.md §7.7.H7). A start in a window, a setting or a mode, is chosen here.
pub const FULL_SCREEN: bool = true;

/// The start's facts, each an initial property of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub platform_library: String,
    /// Moonrise at the start: AppSettings.StartupSplash, on unless the player turned it off (EmuSen_Interface.md §22).
    pub splash: bool,
    /// AppSettings.ReducedMotion: "on" reduces it; "off" and the desktop's own preference ("system") do not yet (EmuSen_Qt.md §7.1).
    pub reduced_motion: bool,
    /// Steam's Game Mode holds the session: the Guide chords' default, off there, and the Home card's fact (Mistress's `InGameModeSession`).
    pub game_mode: bool,
    /// Guide held with Up, Down or the right shoulder over a game (AppSettings.GuideChords, EmuSen_BigPicture.md §48.7).
    pub guide_chords: bool,
    /// The EmuSen theme's folder: `--theme DIR`, else `EMUSEN_THEME`, else the settings' id resolved through the themes store;
    /// empty for the reference (EmuSen_Qt.md §3.5, §3.8).
    pub theme: String,
    /// Why the reference is shown in place of the id the settings hold; empty when it is not.
    pub theme_words: String,
    /// The folders a theme may show pictures from: the media store, the artwork and ES-DE media folders (EmuSen_Qt.md §3.5).
    pub cover_stores: Vec<String>,
    /// An ES-DE theme is the library's look: `LibraryStyle` is Theme and `BigPictureTheme` names a folder, read as the library
    /// model reads it (`esde_shelves::settings_of`), so the own look's screens are not made at the start (EmuSen_Qt.md §4.15).
    pub esde: bool,
    /// AppSettings.NavigationSounds: the ES-DE theme's navigation sounds, on unless the player turned them off.
    pub navigation_sounds: bool,
    /// The window shown full screen, else in a window (`FULL_SCREEN`).
    pub full_screen: bool,
    /// Whether the window opens on the Big Picture (`true`) or Desktop (`false`) face.
    pub big_screen: bool,
    /// The window's size out of full screen, and whether the player may resize it: graphics.json's (`play::Windowed`), none
    /// where it was not read whole.
    pub windowed: Option<Windowed>,
}

/// The platform library: `--platform-library PATH`, else `EMUSEN_PLATFORM_LIBRARY`, else the file beside the program.
pub fn platform_library(args: &[String], env: Option<String>, program: &Path) -> PathBuf {
    let named = args.iter().position(|a| a == "--platform-library").and_then(|i| args.get(i + 1)).cloned();
    named.or(env).map(PathBuf::from).unwrap_or_else(|| program.parent().unwrap_or(Path::new(".")).join(LIBRARY_FILE))
}

/// Moonrise on or off from the settings as Galaxia's model reads them; on when the file or the key is missing.
pub fn splash_from(settings: &Value) -> bool {
    settings.get("StartupSplash").and_then(Value::as_bool).unwrap_or(true)
}

/// Returns true when AppSettings.EmuSenSplash selects the Moonrise splash variant instead of the solar Eclipse splash.
pub fn splash_moonrise_from(settings: &Value) -> bool {
    settings.get("EmuSenSplash").and_then(Value::as_str).is_some_and(|s| s.eq_ignore_ascii_case("moonrise"))
}

/// Reads AppSettings.EmuSenSplash through the platform library at `library` for the window's initial splashMoonrise flag.
pub fn splash_moonrise_for(library: &Path) -> bool {
    let platform = Platform::load(library).ok();
    let settings = platform.as_ref().and_then(|p| emusen_qt_models::clients::app_settings(p).ok()).unwrap_or(Value::Null);
    splash_moonrise_from(&settings)
}

/// The navigation sounds from the settings; on when the key is missing, as Galaxia's model has it.
pub fn navigation_sounds_from(settings: &Value) -> bool {
    settings.get("NavigationSounds").and_then(Value::as_bool).unwrap_or(true)
}

/// Reduced motion from the settings: on only when the player chose it.
pub fn reduced_motion_from(settings: &Value) -> bool {
    settings.get("ReducedMotion").and_then(Value::as_str) == Some("on")
}

/// The Guide chords from the settings, as Mistress's `GuideChordsOn` reads them: "On", "Off", or Auto (the default),
/// off under Steam's Game Mode, where Steam holds Guide's chords.
pub fn guide_chords_from(settings: &Value, game_mode: bool) -> bool {
    emusen_qt_models::settings::guide_chords_on(settings.get("GuideChords").and_then(Value::as_str), game_mode)
}

/// Steam's Game Mode from the environment, as Mistress reads it: gamescope among `XDG_CURRENT_DESKTOP`'s names, or,
/// with no desktop named, `SteamDeck=1`.
pub fn game_mode_from(desktop: Option<&str>, steam_deck: Option<&str>) -> bool {
    match desktop.filter(|d| !d.is_empty()) {
        Some(d) => d.split(':').any(|name| name.eq_ignore_ascii_case("gamescope")),
        None => steam_deck == Some("1"),
    }
}

/// The theme's folder: `--theme DIR`, else the environment's; empty for none.
pub fn theme(args: &[String], env: Option<String>) -> String {
    let named = args.iter().position(|a| a == "--theme").and_then(|i| args.get(i + 1)).cloned();
    named.or(env).unwrap_or_default()
}

/// Big Picture on startup (`true`) unless `--desktop` or `EMUSEN_DESKTOP=1` asks for Desktop, with `--big-picture` overriding.
pub fn big_screen(args: &[String], desktop_env: Option<String>) -> bool {
    match args.iter().rev().find(|a| *a == "--big-picture" || *a == "--desktop").map(String::as_str) {
        Some("--big-picture") => true,
        Some("--desktop") => false,
        _ => desktop_env.as_deref() != Some("1"),
    }
}

/// The theme the settings choose, by its id, as the host's folder and the words when the reference stands in for it.
pub fn chosen_theme(settings: &Value, store: Option<&Path>) -> (String, String) {
    let id = themes::chosen_of(settings);
    let resolved = themes::resolve(&id, store);
    (resolved.host_folder(), resolved.words(&id))
}

/// The folders a theme's pictures may come from: the media store, then the settings' artwork and ES-DE media folders where set.
pub fn cover_stores_from(media: Option<&Path>, settings: &Value) -> Vec<String> {
    let set = |key: &str| settings.get(key).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_owned);
    media.map(|m| m.to_string_lossy().into_owned()).into_iter().chain(set("ArtworkDirectory")).chain(set("EsdeMediaDirectory")).collect()
}

fn dedup_stores(stores: Vec<String>) -> Vec<String> {
    let mut unique = Vec::with_capacity(stores.len());
    for s in stores {
        if !s.is_empty() && !unique.contains(&s) {
            unique.push(s);
        }
    }
    unique
}

/// Base stores (`DIR_MEDIA`, `DIR_ARTWORK`, `DIR_SCREENSHOTS`, `DIR_THEMES`) merged with configured artwork stores, deduplicated.
pub fn all_cover_stores(platform: Option<&Platform>, settings: &Value) -> Vec<String> {
    let media = platform.and_then(|p| p.directory(DIR_MEDIA).ok().flatten());
    let mut stores = cover_stores_from(media.as_deref(), settings);
    for key in [DIR_ARTWORK, DIR_SCREENSHOTS, DIR_THEMES] {
        if let Some(dir) = platform.and_then(|p| p.directory(key).ok().flatten()) {
            stores.push(dir.to_string_lossy().into_owned());
        }
    }
    dedup_stores(stores)
}

/// Computes updated cover stores after Settings saves without reloading unrelated test harnesses.
pub fn cover_stores_update(library: &Path, current: &[String]) -> Option<Vec<String>> {
    let platform = Platform::load(library).ok();
    let settings = platform.as_ref().and_then(|p| emusen_qt_models::clients::app_settings(p).ok()).unwrap_or(Value::Null);
    cover_stores_update_from(platform.as_deref(), &settings, current)
}

pub fn cover_stores_update_from(platform: Option<&Platform>, settings: &Value, current: &[String]) -> Option<Vec<String>> {
    let base = all_cover_stores(platform, &Value::Null);
    if !base.is_empty() && base.iter().all(|b| current.contains(b)) {
        let fresh = all_cover_stores(platform, settings);
        return (fresh != current).then_some(fresh);
    }
    let configured = dedup_stores(cover_stores_from(None, settings));
    let mut next = current.to_vec();
    for s in configured {
        if !next.contains(&s) {
            next.push(s);
        }
    }
    (next != current).then_some(next)
}

/// The start read through the platform library at `library`; its settings unread (the defaults) when it cannot load.
pub fn read(library: &Path) -> Start {
    let platform = Platform::load(library).ok();
    let settings = platform.as_ref().and_then(|p| emusen_qt_models::clients::app_settings(p).ok()).unwrap_or(Value::Null);
    let cover_stores = all_cover_stores(platform.as_deref(), &settings);
    let args: Vec<String> = std::env::args().collect();
    let store = platform.as_ref().and_then(|p| p.directory(DIR_THEMES).ok().flatten());
    let named = theme(&args, std::env::var("EMUSEN_THEME").ok());
    let (theme, theme_words) = if named.is_empty() { chosen_theme(&settings, store.as_deref()) } else { (named, String::new()) };
    let windowed = platform.clone().and_then(|p| Windowed::read(&ClientSettings::on(p)).ok().flatten());
    let game_mode = game_mode_from(std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(), std::env::var("SteamDeck").ok().as_deref());
    let big_screen = big_screen(&args, std::env::var("EMUSEN_DESKTOP").ok());
    Start { platform_library: library.to_string_lossy().into_owned(), splash: splash_from(&settings), reduced_motion: reduced_motion_from(&settings),
        game_mode, guide_chords: guide_chords_from(&settings, game_mode),
        theme, theme_words, cover_stores,
        esde: esde_shelves::settings_of(&settings).themed, navigation_sounds: navigation_sounds_from(&settings), full_screen: FULL_SCREEN,
        big_screen,
        windowed,
    }
}

/// The start's facts as the window's initial properties, by the root's property names; the program adds the device's
/// feed and the gate's pad, and a test loads the window with the same map (EmuSen_Qt.md §4.15).
pub fn initial(start: &Start) -> QMap<QMapPair_QString_QVariant> {
    let mut initial = QMap::<QMapPair_QString_QVariant>::default();
    initial.insert(QString::from("platformLibrary"), QVariant::from(&QString::from(&start.platform_library)));
    initial.insert(QString::from("splash"), QVariant::from(&start.splash));
    initial.insert(QString::from("reducedMotion"), QVariant::from(&start.reduced_motion));
    initial.insert(QString::from("gameMode"), QVariant::from(&start.game_mode));
    initial.insert(QString::from("guideChords"), QVariant::from(&start.guide_chords));
    initial.insert(QString::from("theme"), QVariant::from(&QString::from(&start.theme)));
    initial.insert(QString::from("themeWords"), QVariant::from(&QString::from(&start.theme_words)));
    initial.insert(QString::from("esdeChosen"), QVariant::from(&start.esde));
    initial.insert(QString::from("navigationSounds"), QVariant::from(&start.navigation_sounds));
    initial.insert(QString::from("fullScreenAsked"), QVariant::from(&start.full_screen));
    initial.insert(QString::from("bigScreen"), QVariant::from(&start.big_screen));
    if let Some(windowed) = &start.windowed {
        windowed.insert_into(&mut initial);
    }
    let mut stores = QStringList::default();
    start.cover_stores.iter().for_each(|s| stores.append(QString::from(s)));
    initial.insert(QString::from("coverStores"), QVariant::from(&stores));
    initial
}

#[cfg(test)]
mod tests {
    use super::splash_moonrise_from;
    use serde_json::json;

    #[test]
    fn splash_moonrise_reads_emusen_splash_setting() {
        assert!(!splash_moonrise_from(&json!({})));
        assert!(!splash_moonrise_from(&json!({"EmuSenSplash": "Eclipse"})));
        assert!(splash_moonrise_from(&json!({"EmuSenSplash": "Moonrise"})));
        assert!(splash_moonrise_from(&json!({"EmuSenSplash": "moonrise"})));
    }
}
