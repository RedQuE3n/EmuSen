import QtQuick
import EmuSen.Theme

// The colours only the Settings boards draw that no kit token or Ink holds, constants of the design with their gen_settings.py lines (EmuSen_Qt.md §3.4.11).
QtObject {
    readonly property bool isLight: Tokens.variant === Tokens.Light
    // The section shown, by its place in the program's sections, which the boards order as gen_settings.py:7-14 does.
    property int section: Settings.section
    // The glow behind a section's page and every page under it, each section its own (G:163, 178, 195, 299, 329); Consoles uses the focused console's planet shade.
    readonly property color pageGlow: Settings.pageGlow.length > 0 ? Settings.pageGlow : (section === 0 ? "#2A6FD6" : section === 1 ? "#3B4AA8" : section === 2 ? "#7A3FA8" : section === 4 ? "#1FA890" : section === 5 ? "#B0487A" : section === 6 ? "#388E6C" : "transparent")
    // The limb's fill, its 2 px rim at rgba(246, 231, 216, 0.75) and its glow at rgba(246, 214, 200, 0.35) (G:91).
    readonly property color limb: "#0B0D16"
    readonly property color limbRim: "#BFF6E7D8"
    readonly property color limbGlow: "#F6D6C8"
    readonly property real limbGlowOpacity: 0.35
    // A row at rest and its inset line, 1 px of #22263A (G:62-63).
    readonly property color row: isLight ? Tokens.surfaceRaised : "#0F111A"
    readonly property color rowLine: isLight ? Tokens.rule : "#22263A"
    // The picture's glow, rgba(120, 140, 255, 0.25) (G:146).
    readonly property color pictureGlow: "#40788CFF"
    // Sound's ring: the fill's end, the track and its glow, rgba(240, 180, 196, 0.22) (G:166).
    readonly property color ringEnd: isLight ? Tokens.accent : "#F3C9D2"
    readonly property color ringTrack: isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.16) : "#262A3A"
    readonly property color ringGlow: isLight ? Qt.rgba(198 / 255, 96 / 255, 122 / 255, 0.28) : "#38F0B4C4"
    // Controllers' picture's panel and its 1 px inset line (G:183).
    readonly property color facesGround: isLight ? Tokens.inputSurface : "#11131C"
    readonly property color facesLine: isLight ? Tokens.rule : "#262A3A"
    // EmuSen's About mark's two glows: rgba(246, 214, 200, 0.55) and rgba(240, 180, 196, 0.3) (EclipseSettingsEmuSen:68).
    readonly property color markGlow: isLight ? Qt.rgba(240 / 255, 162 / 255, 128 / 255, 0.55) : "#8CF6D6C8"
    readonly property color markHalo: isLight ? Qt.rgba(198 / 255, 96 / 255, 122 / 255, 0.30) : "#4DF0B4C4"
    // Consoles' libretro checkerboard dark cell, hollow outline ring, and unsupported console name (EclipseSettingsConsoles:78).
    readonly property color checkerDark: isLight ? "#DDD0DA" : "#2A2E40"
    readonly property color ringMuted: isLight ? Tokens.border : "#5A6076"
    readonly property color unsupportedName: isLight ? Tokens.muted : "#8E94AB"
    // Themes' fallback swatch card ground and four accent tiles (EclipseSettingsThemes:67-70).
    readonly property color themePreviewGround: isLight ? Tokens.inputSurface : "#0C1030"
    readonly property color swatch0: "#3F6FE0"
    readonly property color swatch1: "#1FA890"
    readonly property color swatch2: "#B0487A"
    readonly property color swatch3: "#B8862B"
    // Display Night / Dawn / Dusk appearance swatch gradients and foreground text.
    readonly property color nightTop: "#080C1B"
    readonly property color nightMid: "#131730"
    readonly property color nightBot: "#1E1D44"
    readonly property color nightFg: "#F4F1EC"
    readonly property color dawnTop: "#5B3466"
    readonly property color dawnMid: "#DF8A7D"
    readonly property color dawnBot: "#F6C596"
    readonly property color dawnFg: "#FFF9F4"
    readonly property color duskTop: "#301944"
    readonly property color duskMid: "#9E4463"
    readonly property color duskBot: "#ED9E73"
    readonly property color duskFg: "#FFF9F4"
}
