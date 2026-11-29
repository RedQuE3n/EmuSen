pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.App

// Shared softened night, dawn, and dusk forest-mountain-moon backdrop for Collections and Tools.
Item {
    id: root
    required property real unit
    required property real pixelScale
    readonly property bool backdrop: true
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

    Rectangle {
        x: 0
        y: 260 * root.unit
        width: parent.width
        height: 420 * root.unit
        gradient: Gradient {
            GradientStop { position: 0.0; color: "transparent" }
            GradientStop { position: 0.45; color: ThemeInk.valleyAccent }
            GradientStop { position: 1.0; color: "transparent" }
        }
    }

    // Upper-left eclipsed moon styled via ThemeInk tokens.
    Item {
        objectName: "eclipseBackdropMoon"
        readonly property bool backdrop: true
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
                    GradientStop { position: 0.0; color: ThemeInk.moonRimGlow }
                    GradientStop { position: 0.42; color: ThemeInk.moonOuterHalo }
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
                    centerRadius: 170 * root.unit
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.68; color: ThemeInk.moonCrescent }
                    GradientStop { position: 0.85; color: ThemeInk.moonRimGlow }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathAngleArc {
                    centerX: 450 * root.unit
                    centerY: 450 * root.unit
                    radiusX: 170 * root.unit
                    radiusY: 170 * root.unit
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
            opacity: 0.90
        }
        Rectangle {
            x: (450 - (root.moonR + 1.2)) * root.unit
            y: (450 - (root.moonR + 1.2)) * root.unit
            width: 2 * (root.moonR + 1.2) * root.unit
            height: width
            radius: width / 2
            color: "transparent"
            border.color: ThemeInk.corona
            border.width: 2.2 * root.unit
            opacity: 0.80
        }
        Rectangle {
            x: (450 - (root.moonR - 1)) * root.unit
            y: (450 - (root.moonR - 1)) * root.unit
            width: 2 * (root.moonR - 1) * root.unit
            height: width
            radius: width / 2
            color: ThemeInk.moonDisc
        }
        Rectangle {
            x: (450 + root.diamondX - root.moonX - 4) * root.unit
            y: (450 + root.diamondY - root.moonY - 4) * root.unit
            width: 8 * root.unit
            height: 8 * root.unit
            radius: 4 * root.unit
            color: ThemeInk.moonCrescent
            opacity: 0.92
        }
    }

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

    // Atmospheric veil for Collections and Tools legibility across Night, Dawn, and Dusk.
    Rectangle {
        objectName: "eclipseBackdropVeil"
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: ThemeInk.backdropDimTop }
            GradientStop { position: 0.65; color: ThemeInk.backdropDimMid }
            GradientStop { position: 1.0; color: ThemeInk.backdropDimBot }
        }
    }
}
