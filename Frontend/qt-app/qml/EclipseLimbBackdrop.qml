pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.App

// Shared night, dawn, and dusk forest-mountain-moon backdrop with optional accentOverride tinting.
Item {
    id: root
    required property real unit
    required property real pixelScale
    property color accentOverride: "transparent"
    property bool dimmed: true
    property bool moonVisible: true
    property real terrainOffsetY: 0
    readonly property bool backdrop: true
    readonly property bool hasAccentOverride: root.accentOverride.a > 0.01
    readonly property color effectiveAccent: root.hasAccentOverride ? root.accentOverride : ThemeInk.corona
    readonly property color baseMid: ThemeInk.isDusk ? ThemeInk.attention : (ThemeInk.isDawn ? ThemeInk.coronaGlow : ThemeInk.corona)
    readonly property color baseOuter: ThemeInk.isDusk ? ThemeInk.rose : (ThemeInk.isDawn ? ThemeInk.glow : ThemeInk.coronaHalo)
    readonly property color coronaCore: Qt.rgba(root.effectiveAccent.r * 0.28 + ThemeInk.moonCrescent.r * 0.72, root.effectiveAccent.g * 0.28 + ThemeInk.moonCrescent.g * 0.72, root.effectiveAccent.b * 0.28 + ThemeInk.moonCrescent.b * 0.72, 1)
    readonly property color coronaMid: Qt.rgba(root.baseMid.r * 0.42 + root.effectiveAccent.r * 0.58, root.baseMid.g * 0.42 + root.effectiveAccent.g * 0.58, root.baseMid.b * 0.42 + root.effectiveAccent.b * 0.58, 1)
    readonly property color coronaOuter: Qt.rgba(root.baseOuter.r * 0.46 + root.effectiveAccent.r * 0.54, root.baseOuter.g * 0.46 + root.effectiveAccent.g * 0.54, root.baseOuter.b * 0.46 + root.effectiveAccent.b * 0.54, 1)
    readonly property real moonX: 230
    readonly property real moonY: 226
    readonly property real moonR: 116
    readonly property real diamondX: root.moonX + Math.round(root.moonR * Math.cos(-44 * Math.PI / 180))
    readonly property real diamondY: root.moonY + Math.round(root.moonR * Math.sin(-44 * Math.PI / 180))

    Rectangle {
        anchors.fill: parent
        color: ThemeInk.voidFill
    }

    Loader {
        anchors.fill: parent
        active: root.visible && ThemeInk.isNight
        sourceComponent: Image {
            objectName: "eclipseBackdropSky"
            source: "qrc:/emusen/themes/eclipse/assets/landscape/sky-night.svg"
            sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
            fillMode: Image.PreserveAspectCrop
            asynchronous: false
        }
    }
    Loader {
        anchors.fill: parent
        active: root.visible && ThemeInk.isDawn
        sourceComponent: Image {
            objectName: "eclipseBackdropSky"
            source: "qrc:/emusen/themes/eclipse/assets/landscape/sky-dawn.svg"
            sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
            fillMode: Image.PreserveAspectCrop
            asynchronous: false
        }
    }
    Loader {
        anchors.fill: parent
        active: root.visible && ThemeInk.isDusk
        sourceComponent: Image {
            objectName: "eclipseBackdropSky"
            source: "qrc:/emusen/themes/eclipse/assets/landscape/sky-dusk.svg"
            sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
            fillMode: Image.PreserveAspectCrop
            asynchronous: false
        }
    }

    // Dynamic accent-tinted horizon and valley mist glow.
    Rectangle {
        objectName: "eclipseBackdropValleyGlow"
        readonly property color paint: root.effectiveAccent
        readonly property bool backdrop: true
        x: 0
        y: 260 * root.unit
        width: parent.width
        height: 420 * root.unit
        gradient: Gradient {
            GradientStop { position: 0.0; color: "transparent" }
            GradientStop { position: 0.45; color: Qt.rgba(root.effectiveAccent.r, root.effectiveAccent.g, root.effectiveAccent.b, ThemeInk.isLight ? 0.22 : 0.24) }
            GradientStop { position: 1.0; color: "transparent" }
        }
    }

    // Upper-left eclipsed moon (cx=230, cy=226, r=116) with multi-ring corona bloom and diamond glint.
    Item {
        objectName: "eclipseBackdropMoon"
        readonly property color rimColor: root.coronaMid
        readonly property bool backdrop: true
        visible: root.moonVisible
        x: (root.moonX - 450) * root.unit
        y: (root.moonY - 450) * root.unit
        width: 900 * root.unit
        height: 900 * root.unit
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: 450 * root.unit
                    centerY: 450 * root.unit
                    centerRadius: 450 * root.unit
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.0; color: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, ThemeInk.isLight ? 0.32 : 0.28) }
                    GradientStop { position: 0.36; color: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, ThemeInk.isLight ? 0.20 : 0.16) }
                    GradientStop { position: 0.68; color: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, 0.05) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathAngleArc {
                    centerX: 450 * root.unit
                    centerY: 450 * root.unit
                    radiusX: 450 * root.unit
                    radiusY: 450 * root.unit
                    startAngle: 0
                    sweepAngle: 360
                }
            }
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: 450 * root.unit
                    centerY: 450 * root.unit
                    centerRadius: 275 * root.unit
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.0; color: Qt.rgba(root.coronaCore.r, root.coronaCore.g, root.coronaCore.b, ThemeInk.isLight ? 0.58 : 0.54) }
                    GradientStop { position: 0.46; color: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, ThemeInk.isLight ? 0.36 : 0.34) }
                    GradientStop { position: 0.74; color: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, 0.11) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathAngleArc {
                    centerX: 450 * root.unit
                    centerY: 450 * root.unit
                    radiusX: 275 * root.unit
                    radiusY: 275 * root.unit
                    startAngle: 0
                    sweepAngle: 360
                }
            }
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: 450 * root.unit
                    centerY: 450 * root.unit
                    centerRadius: 165 * root.unit
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.68; color: Qt.rgba(ThemeInk.moonCrescent.r, ThemeInk.moonCrescent.g, ThemeInk.moonCrescent.b, ThemeInk.isLight ? 0.84 : 0.78) }
                    GradientStop { position: 0.82; color: Qt.rgba(root.coronaCore.r, root.coronaCore.g, root.coronaCore.b, 0.48) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathAngleArc {
                    centerX: 450 * root.unit
                    centerY: 450 * root.unit
                    radiusX: 165 * root.unit
                    radiusY: 165 * root.unit
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }
        Rectangle {
            x: (450 + 3.8 - (root.moonR + 1.5)) * root.unit
            y: (450 - 3.2 - (root.moonR + 1.5)) * root.unit
            width: 2 * (root.moonR + 1.5) * root.unit
            height: width
            radius: width / 2
            color: ThemeInk.moonCrescent
            opacity: 0.94
        }
        Rectangle {
            x: (450 - (root.moonR + 1.2)) * root.unit
            y: (450 - (root.moonR + 1.2)) * root.unit
            width: 2 * (root.moonR + 1.2) * root.unit
            height: width
            radius: width / 2
            color: "transparent"
            border.color: root.coronaMid
            border.width: 2.2 * root.unit
            opacity: 0.88
        }
        Rectangle {
            x: (450 - (root.moonR - 1)) * root.unit
            y: (450 - (root.moonR - 1)) * root.unit
            width: 2 * (root.moonR - 1) * root.unit
            height: width
            radius: width / 2
            gradient: Gradient {
                GradientStop { position: 0.0; color: ThemeInk.limbFill }
                GradientStop { position: 0.60; color: ThemeInk.moonDisc }
                GradientStop { position: 1.0; color: ThemeInk.voidFill }
            }
        }
        Item {
            x: (450 + root.diamondX - root.moonX - 72) * root.unit
            y: (450 + root.diamondY - root.moonY - 52) * root.unit
            width: 144 * root.unit
            height: 104 * root.unit
            opacity: 0.92
            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: -1
                    fillGradient: RadialGradient {
                        centerX: 72 * root.unit
                        centerY: 52 * root.unit
                        centerRadius: 48 * root.unit
                        focalX: centerX
                        focalY: centerY
                        focalRadius: 0
                        GradientStop { position: 0.0; color: Qt.rgba(ThemeInk.moonCrescent.r, ThemeInk.moonCrescent.g, ThemeInk.moonCrescent.b, 0.96) }
                        GradientStop { position: 0.28; color: Qt.rgba(root.coronaCore.r, root.coronaCore.g, root.coronaCore.b, 0.60) }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                    PathAngleArc {
                        centerX: 72 * root.unit
                        centerY: 52 * root.unit
                        radiusX: 48 * root.unit
                        radiusY: 48 * root.unit
                        startAngle: 0
                        sweepAngle: 360
                    }
                }
            }
            Rectangle {
                y: 50.9 * root.unit
                width: 144 * root.unit
                height: 2.2 * root.unit
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: "transparent" }
                    GradientStop { position: 0.5; color: Qt.rgba(ThemeInk.moonCrescent.r, ThemeInk.moonCrescent.g, ThemeInk.moonCrescent.b, 0.92) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
            }
            Rectangle {
                x: 70.9 * root.unit
                width: 2.2 * root.unit
                height: 104 * root.unit
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "transparent" }
                    GradientStop { position: 0.5; color: Qt.rgba(ThemeInk.moonCrescent.r, ThemeInk.moonCrescent.g, ThemeInk.moonCrescent.b, 0.90) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
            }
            Rectangle {
                x: 67.8 * root.unit
                y: 47.8 * root.unit
                width: 8.4 * root.unit
                height: 8.4 * root.unit
                radius: 4.2 * root.unit
                color: ThemeInk.moonCrescent
            }
        }
    }

    Item {
        x: 0
        y: root.terrainOffsetY * root.unit
        width: parent.width
        height: parent.height
        Loader {
            anchors.fill: parent
            active: root.visible && ThemeInk.isNight
            sourceComponent: Image {
                objectName: "eclipseBackdropTerrain"
                source: "qrc:/emusen/themes/eclipse/assets/landscape/terrain-night.svg"
                sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
                fillMode: Image.PreserveAspectCrop
                asynchronous: false
            }
        }
        Loader {
            anchors.fill: parent
            active: root.visible && ThemeInk.isDawn
            sourceComponent: Image {
                objectName: "eclipseBackdropTerrain"
                source: "qrc:/emusen/themes/eclipse/assets/landscape/terrain-dawn.svg"
                sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
                fillMode: Image.PreserveAspectCrop
                asynchronous: false
            }
        }
        Loader {
            anchors.fill: parent
            active: root.visible && ThemeInk.isDusk
            sourceComponent: Image {
                objectName: "eclipseBackdropTerrain"
                source: "qrc:/emusen/themes/eclipse/assets/landscape/terrain-dusk.svg"
                sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
                fillMode: Image.PreserveAspectCrop
                asynchronous: false
            }
        }
        Rectangle {
            x: 0
            y: 450 * root.unit
            width: parent.width
            height: 230 * root.unit
            gradient: Gradient {
                GradientStop { position: 0.0; color: "transparent" }
                GradientStop { position: 0.45; color: Qt.rgba(root.effectiveAccent.r, root.effectiveAccent.g, root.effectiveAccent.b, 0.14) }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }
    }

    // Atmospheric readability veil for Collections, Settings, and Tools across Night, Dawn, and Dusk.
    Rectangle {
        objectName: "eclipseBackdropVeil"
        anchors.fill: parent
        visible: root.dimmed
        gradient: Gradient {
            GradientStop { position: 0.0; color: ThemeInk.backdropDimTop }
            GradientStop { position: 0.65; color: ThemeInk.backdropDimMid }
            GradientStop { position: 1.0; color: ThemeInk.backdropDimBot }
        }
    }
}
