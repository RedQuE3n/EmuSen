pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme

// A console or core mark: shaded planet with glow (planet >= 0), libretro 20 px checkerboard (-1), or 2 px hollow ring (-2) (EclipseSettingsConsoles:47, EclipseSettingsConsole:68).
Item {
    id: root
    required property real unit
    required property int planet
    // A core's name and kind, when given, choose the planet: a canonical core's own, libretro's checkerboard, else planet.
    property string engine: ""
    property bool libretro: false
    readonly property string engineKey: root.engine.toLowerCase()
    // A canonical core known by its name's length and first letters, a theme's strings being the player's words alone.
    readonly property int keyLength: root.engineKey.length
    readonly property int keyFirst: root.keyLength > 1 ? root.engineKey.charCodeAt(0) : 0
    readonly property int keySecond: root.keyLength > 1 ? root.engineKey.charCodeAt(1) : 0
    readonly property int resolvedPlanet: root.libretro ? -1 : (root.keyLength === 4 && root.keyFirst === 109 && root.keySecond === 111) ? 0 : (root.keyLength === 5 && root.keyFirst === 118) ? 1 : (root.keyLength === 4 && root.keyFirst === 109 && root.keySecond === 97) ? 2 : (root.keyLength === 7 && root.keyFirst === 109 && root.keySecond === 101) ? 3 : ((root.keyLength === 5 && root.keyFirst === 101) || (root.keyLength === 7 && root.keyFirst === 106)) ? 4 : (root.keyLength === 8 && root.keyFirst === 110) ? 5 : (root.keyLength === 7 && root.keyFirst === 100) ? 6 : (root.keyLength === 8 && root.keyFirst === 115) ? 7 : root.planet
    // The planet's middle and light colours, for a screen tinting its glow by the core.
    readonly property color tint: planetInk.middle
    readonly property color tintLight: planetInk.light
    property real side: 48
    property real corner: 9
    property real glowBlur: 18
    property real glowSpread: 3
    property real glowAlpha: 0x88 / 255
    property real pixelScale: 1
    width: root.side * root.unit
    height: width
    SettingsInk {
        id: own
    }
    PlanetInk {
        id: planetInk
        place: Math.max(0, root.resolvedPlanet)
    }
    Glow {
        visible: root.resolvedPlanet >= 0
        anchors.fill: parent
        radius: width / 2
        color: Qt.rgba(planetInk.middle.r, planetInk.middle.g, planetInk.middle.b, root.glowAlpha)
        blur: root.glowBlur * root.unit
        spread: root.glowSpread * root.unit
        pixelScale: root.pixelScale
    }
    Shape {
        visible: root.resolvedPlanet >= 0
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            fillGradient: RadialGradient {
                centerX: 0.32 * root.width
                centerY: 0.30 * root.width
                centerRadius: Math.hypot(0.68, 0.70) * root.width
                focalX: 0.32 * root.width
                focalY: 0.30 * root.width
                focalRadius: 0
                GradientStop { position: 0; color: planetInk.light }
                GradientStop { position: 0.52; color: planetInk.middle }
                GradientStop { position: 1; color: planetInk.shade }
            }
            PathAngleArc {
                centerX: root.width / 2
                centerY: root.width / 2
                radiusX: root.width / 2
                radiusY: root.width / 2
                startAngle: 0
                sweepAngle: 360
            }
        }
    }
    // Libretro 20 px checkerboard clipped to its rounded square (EclipseSettingsConsoles:47, EclipseSettingsConsole:68).
    Image {
        visible: root.resolvedPlanet === -1 && root.side <= 64
        anchors.fill: parent
        source: "../assets/checkerboard-48.svg"
        sourceSize: Qt.size(192, 192)
        smooth: true
    }
    Image {
        visible: root.resolvedPlanet === -1 && root.side > 64
        anchors.fill: parent
        source: "../assets/checkerboard-92.svg"
        sourceSize: Qt.size(368, 368)
        smooth: true
    }
    Rectangle {
        visible: root.resolvedPlanet === -2
        anchors.fill: parent
        radius: width / 2
        color: "transparent"
        border.width: 2 * root.unit
        border.color: own.ringMuted
    }
}
