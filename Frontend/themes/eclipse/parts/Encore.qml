import QtQuick
import EmuSen.Theme

// Home arriving as the 11s splash morphs (Totality -> Orbit -> Crest -> Morph -> Home), whole after it.
QtObject {
    id: encore
    readonly property bool splashing: Splash.shown
    readonly property real t: encore.splashing ? (Tokens.reducedMotion ? 0 : Math.min(1, Math.max(0, Splash.time / 11000))) : 1
    // Home elements fade and settle across the 0.72..1.00 morph span.
    readonly property Ease h1: Ease { x2: 0.58; y2: 1; progress: (encore.t - 0.72) / 0.20 }
    readonly property Ease h2: Ease { x2: 0.58; y2: 1; progress: (encore.t - 0.75) / 0.22 }
    readonly property Ease h3: Ease { x2: 0.58; y2: 1; progress: (encore.t - 0.78) / 0.22 }
    readonly property Ease h4: Ease { x2: 0.58; y2: 1; progress: (encore.t - 0.80) / 0.20 }
    // Smooth moon crossfade (0.88..0.98 in, 0.90..1.00 out) and terrain rise (0.76..0.97).
    readonly property Ease handoverIn: Ease { x1: 0.42; x2: 0.58; y2: 1; progress: (encore.t - 0.88) / 0.10 }
    readonly property Ease handoverOut: Ease { x1: 0.42; x2: 0.58; y2: 1; progress: (encore.t - 0.90) / 0.10 }
    readonly property Ease terrain: Ease { x1: 0.42; x2: 0.58; y2: 1; progress: (encore.t - 0.76) / 0.21 }
    readonly property real headerOpacity: encore.h1.value
    readonly property real headerY: -16 * (1 - encore.h1.value)
    readonly property real mainOpacity: encore.h2.value
    readonly property real mainX: -30 * (1 - encore.h2.value)
    readonly property real recentOpacity: encore.h3.value
    readonly property real recentY: 36 * (1 - encore.h3.value)
    readonly property real footerOpacity: encore.h4.value
    readonly property real moonHandoverOpacity: encore.splashing ? (Tokens.reducedMotion ? 1 : encore.handoverIn.value) : 1
    readonly property real splashMoonOpacity: encore.splashing ? (Tokens.reducedMotion ? 0 : 1 - encore.handoverOut.value) : 0
    readonly property real terrainOpacity: encore.splashing ? (Tokens.reducedMotion ? 1 : encore.terrain.value) : 1
    readonly property real terrainOffsetY: encore.splashing ? (Tokens.reducedMotion ? 0 : 56 * (1 - encore.terrain.value)) : 0
    readonly property real whole: 11000
    readonly property bool easing: !encore.splashing && Splash.ease > 0 && Splash.time >= encore.whole && Splash.time < encore.whole + Splash.ease
    readonly property Ease hand: Ease { x2: 0.58; y2: 1; progress: encore.splashing ? 0 : encore.easing ? (Splash.time - encore.whole) / Splash.ease : 1 }
    readonly property real handed: encore.hand.value
}
