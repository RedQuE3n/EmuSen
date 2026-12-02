pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme

// Shared night, dawn, and dusk forest-mountain-moon landscape backdrop.
Item {
    id: root
    required property real unit
    required property real pixelScale
    property string tone: Tokens.tone
    property color accentColor: Tokens.coronaColor
    property color secondaryColor: root.accentColor
    property color animAccent: root.accentColor
    Behavior on animAccent {
        enabled: !Tokens.reducedMotion
        ColorAnimation {
            duration: 180
            easing.type: Easing.OutCubic
        }
    }
    property color animSecondary: root.secondaryColor
    Behavior on animSecondary {
        enabled: !Tokens.reducedMotion
        ColorAnimation {
            duration: 180
            easing.type: Easing.OutCubic
        }
    }
    property bool moonVisible: true
    property real moonX: 230
    property real moonY: 226
    property real moonR: 116
    property real terrainOffsetY: 0
    property bool dimmed: false
    // A screen drawing its own veil over the sky turns the Home vignette off.
    property bool vignette: true
    readonly property bool backdrop: true
    readonly property bool isLight: Tokens.variant === Tokens.Light
    readonly property bool hasDawnCode: root.tone.length === 4 && root.tone.charCodeAt(0) === 100 && root.tone.charCodeAt(1) === 97 && root.tone.charCodeAt(2) === 119 && root.tone.charCodeAt(3) === 110
    readonly property bool hasDuskCode: root.tone.length === 4 && root.tone.charCodeAt(0) === 100 && root.tone.charCodeAt(1) === 117 && root.tone.charCodeAt(2) === 115 && root.tone.charCodeAt(3) === 107
    readonly property bool isDawn: root.hasDawnCode || (root.isLight && !root.hasDuskCode)
    readonly property bool isDusk: root.hasDuskCode
    readonly property bool isNight: !root.isDawn && !root.isDusk
    readonly property color groundInk: root.isDusk ? "#1E1133" : root.isDawn ? "#2B1A45" : "#04060D"
    readonly property color baseCore: root.isLight ? "#FFF8EC" : "#FFF8EE"
    readonly property color baseMid: root.isDusk ? "#FFA878" : root.isDawn ? "#FFC588" : "#F6E7D8"
    readonly property color baseOuter: root.isDusk ? "#E87A88" : root.isDawn ? "#F5989B" : "#F3C9D2"
    readonly property real coreWeight: root.isLight ? 0.28 : 0.36
    readonly property real midWeight: root.isLight ? 0.52 : 0.72
    readonly property real outerWeight: root.isLight ? 0.54 : 0.78
    readonly property color coronaCore: Qt.rgba(root.baseCore.r * (1 - root.coreWeight) + root.animAccent.r * root.coreWeight, root.baseCore.g * (1 - root.coreWeight) + root.animAccent.g * root.coreWeight, root.baseCore.b * (1 - root.coreWeight) + root.animAccent.b * root.coreWeight, 1)
    readonly property color coronaMid: Qt.rgba(root.baseMid.r * (1 - root.midWeight) + root.animAccent.r * root.midWeight, root.baseMid.g * (1 - root.midWeight) + root.animAccent.g * root.midWeight, root.baseMid.b * (1 - root.midWeight) + root.animAccent.b * root.midWeight, 1)
    readonly property color coronaOuter: Qt.rgba(root.baseOuter.r * (1 - root.outerWeight) + root.animAccent.r * root.outerWeight, root.baseOuter.g * (1 - root.outerWeight) + root.animAccent.g * root.outerWeight, root.baseOuter.b * (1 - root.outerWeight) + root.animAccent.b * root.outerWeight, 1)
    readonly property color coronaEdge: Qt.rgba(root.animSecondary.r * 0.44 + root.animAccent.r * 0.56, root.animSecondary.g * 0.44 + root.animAccent.g * 0.56, root.animSecondary.b * 0.44 + root.animAccent.b * 0.56, 1)
    readonly property color moonHi: root.isLight ? "#281A3D" : Qt.rgba((27 / 255) * 0.76 + root.animAccent.r * 0.24, (35 / 255) * 0.76 + root.animAccent.g * 0.24, (64 / 255) * 0.76 + root.animAccent.b * 0.24, 1)
    readonly property real diamondX: root.moonX + Math.round(root.moonR * Math.cos(-44 * Math.PI / 180))
    readonly property real diamondY: root.moonY + Math.round(root.moonR * Math.sin(-44 * Math.PI / 180))

    component RadialBloom: Item {
        id: bloom
        required property real cx
        required property real cy
        required property real rx
        property real ry: rx
        required property color innerColor
        required property color midColor
        property real midStop: 0.50
        property color outerColor: "transparent"
        property real outerStop: 1.0
        x: bloom.cx - bloom.rx
        y: bloom.cy - bloom.rx
        width: 2 * bloom.rx
        height: 2 * bloom.rx
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            transform: Scale {
                origin.x: bloom.rx
                origin.y: bloom.rx
                yScale: bloom.rx > 0 ? bloom.ry / bloom.rx : 1
            }
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: bloom.rx
                    centerY: bloom.rx
                    centerRadius: bloom.rx
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.0; color: bloom.innerColor }
                    GradientStop { position: bloom.midStop; color: bloom.midColor }
                    GradientStop { position: bloom.outerStop; color: bloom.outerColor }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathAngleArc {
                    centerX: bloom.rx
                    centerY: bloom.rx
                    radiusX: bloom.rx
                    radiusY: bloom.rx
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        color: root.groundInk
    }

    Loader {
        anchors.fill: parent
        active: root.isNight
        sourceComponent: Image {
            objectName: "landscapeSky"
            source: "../assets/landscape/sky-night.svg"
            sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
            fillMode: Image.PreserveAspectCrop
            asynchronous: false
        }
    }
    Loader {
        anchors.fill: parent
        active: root.isDawn
        sourceComponent: Image {
            objectName: "landscapeSky"
            source: "../assets/landscape/sky-dawn.svg"
            sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
            fillMode: Image.PreserveAspectCrop
            asynchronous: false
        }
    }
    Loader {
        anchors.fill: parent
        active: root.isDusk
        sourceComponent: Image {
            objectName: "landscapeSky"
            source: "../assets/landscape/sky-dusk.svg"
            sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
            fillMode: Image.PreserveAspectCrop
            asynchronous: false
        }
    }

    // Upper-left ambient sky bloom centered around the eclipsed moon.
    RadialBloom {
        cx: root.moonX * root.unit
        cy: root.moonY * root.unit
        rx: 760 * root.unit
        midStop: 0.48
        innerColor: Qt.rgba(root.animAccent.r, root.animAccent.g, root.animAccent.b, 0.30)
        midColor: Qt.rgba(root.animSecondary.r, root.animSecondary.g, root.animSecondary.b, 0.14)
    }

    // Wide atmospheric radial horizon glow across upper-mid sky.
    RadialBloom {
        cx: 0.56 * parent.width
        cy: 420 * root.unit
        rx: 980 * root.unit
        ry: 440 * root.unit
        midStop: 0.56
        innerColor: Qt.rgba(root.animAccent.r, root.animAccent.g, root.animAccent.b, 0.28)
        midColor: Qt.rgba(root.animAccent.r, root.animAccent.g, root.animAccent.b, 0.10)
    }

    // Diagonal galactic nebula band sweeping across upper sky.
    Rectangle {
        x: -250 * root.unit
        y: 130 * root.unit
        width: Math.max(2600 * root.unit, parent.width + 680 * root.unit)
        height: 310 * root.unit
        rotation: -17
        gradient: Gradient {
            GradientStop { position: 0.0; color: "transparent" }
            GradientStop { position: 0.28; color: Qt.rgba(root.animSecondary.r, root.animSecondary.g, root.animSecondary.b, 0.14) }
            GradientStop { position: 0.50; color: Qt.rgba(root.animAccent.r, root.animAccent.g, root.animAccent.b, 0.20) }
            GradientStop { position: 0.72; color: Qt.rgba(root.animSecondary.r, root.animSecondary.g, root.animSecondary.b, 0.12) }
            GradientStop { position: 1.0; color: "transparent" }
        }
    }

    // Dynamic game-tinted soft horizon and valley mist glow.
    Rectangle {
        objectName: "valleyGlow"
        readonly property color paint: root.accentColor
        readonly property bool backdrop: true
        x: 0
        y: 260 * root.unit
        width: parent.width
        height: 420 * root.unit
        gradient: Gradient {
            GradientStop { position: 0.0; color: "transparent" }
            GradientStop { position: 0.45; color: Qt.rgba(root.animAccent.r, root.animAccent.g, root.animAccent.b, root.isLight ? 0.22 : 0.24) }
            GradientStop { position: 1.0; color: "transparent" }
        }
    }

    // Prominent upper-left eclipsed moon (cx=230, cy=226, r=116) with multi-ring corona bloom and diamond glint.
    Item {
        id: moonGroup
        objectName: "moonGroup"
        readonly property color rimColor: root.coronaMid
        readonly property bool backdrop: true
        visible: root.moonVisible
        x: (root.moonX - 450) * root.unit
        y: (root.moonY - 450) * root.unit
        width: 900 * root.unit
        height: 900 * root.unit

        // Outer 450-radius corona halo.
        RadialBloom {
            cx: 450 * root.unit
            cy: 450 * root.unit
            rx: 450 * root.unit
            innerColor: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, 0.38)
            midStop: 0.36
            midColor: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, 0.24)
            outerStop: 0.68
            outerColor: Qt.rgba(root.coronaEdge.r, root.coronaEdge.g, root.coronaEdge.b, 0.09)
        }

        // Angled elliptical corona streamers.
        RadialBloom {
            cx: 450 * root.unit
            cy: 450 * root.unit
            rx: 295 * root.unit
            ry: 152 * root.unit
            rotation: -24
            opacity: 0.38
            innerColor: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, 0.78)
            midStop: 0.50
            midColor: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, 0.44)
            outerStop: 0.80
            outerColor: Qt.rgba(root.coronaEdge.r, root.coronaEdge.g, root.coronaEdge.b, 0.14)
        }
        RadialBloom {
            cx: 450 * root.unit
            cy: 450 * root.unit
            rx: 240 * root.unit
            ry: 132 * root.unit
            rotation: 15
            opacity: 0.30
            innerColor: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, 0.74)
            midStop: 0.50
            midColor: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, 0.40)
            outerStop: 0.80
            outerColor: Qt.rgba(root.coronaEdge.r, root.coronaEdge.g, root.coronaEdge.b, 0.12)
        }

        // Mid 275-radius corona halo.
        RadialBloom {
            cx: 450 * root.unit
            cy: 450 * root.unit
            rx: 275 * root.unit
            innerColor: Qt.rgba(root.coronaCore.r, root.coronaCore.g, root.coronaCore.b, 0.64)
            midStop: 0.46
            midColor: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, 0.44)
            outerStop: 0.74
            outerColor: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, 0.16)
        }

        // Inner 165-radius incandescent limb bloom.
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: 450 * root.unit
                    centerY: 450 * root.unit
                    centerRadius: 165 * root.unit
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.68; color: Qt.rgba(1, 253 / 255, 248 / 255, root.isLight ? 0.84 : 0.78) }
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

        // Offset solar crescent glow peeking behind lunar limb.
        Rectangle {
            x: (450 + 3.8 - (root.moonR + 1.5)) * root.unit
            y: (450 - 3.2 - (root.moonR + 1.5)) * root.unit
            width: 2 * (root.moonR + 1.5) * root.unit
            height: width
            radius: width / 2
            color: "#FFF9F0"
            opacity: 0.94
        }

        // Crisp corona rim ring.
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

        // Dark occulted lunar disc.
        Rectangle {
            x: (450 - (root.moonR - 1)) * root.unit
            y: (450 - (root.moonR - 1)) * root.unit
            width: 2 * (root.moonR - 1) * root.unit
            height: width
            radius: width / 2
            gradient: Gradient {
                GradientStop { position: 0.0; color: root.moonHi }
                GradientStop { position: 0.55; color: root.isLight ? "#180F29" : "#090C18" }
                GradientStop { position: 1.0; color: root.isLight ? "#131024" : "#04060D" }
            }
        }

        // Diamond-ring highlight glint along upper-right -44 deg rim.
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
                        GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.96) }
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
                    GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.92) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
            }
            Rectangle {
                x: 70.9 * root.unit
                width: 2.2 * root.unit
                height: 104 * root.unit
                gradient: Gradient {
                    GradientStop { position: 0.0; color: "transparent" }
                    GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.90) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
            }
            Rectangle {
                x: 67.8 * root.unit
                y: 47.8 * root.unit
                width: 8.4 * root.unit
                height: 8.4 * root.unit
                radius: 4.2 * root.unit
                color: "#FFFFFF"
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
            active: root.isNight
            sourceComponent: Image {
                objectName: "landscapeTerrain"
                source: "../assets/landscape/terrain-night.svg"
                sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
                fillMode: Image.PreserveAspectCrop
                asynchronous: false
            }
        }
        Loader {
            anchors.fill: parent
            active: root.isDawn
            sourceComponent: Image {
                objectName: "landscapeTerrain"
                source: "../assets/landscape/terrain-dawn.svg"
                sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
                fillMode: Image.PreserveAspectCrop
                asynchronous: false
            }
        }
        Loader {
            anchors.fill: parent
            active: root.isDusk
            sourceComponent: Image {
                objectName: "landscapeTerrain"
                source: "../assets/landscape/terrain-dusk.svg"
                sourceSize: Qt.size(Math.max(1, Math.ceil(Math.min(root.width, root.height * 2.5) * root.pixelScale)), Math.max(1, Math.ceil(root.height * root.pixelScale)))
                fillMode: Image.PreserveAspectCrop
                asynchronous: false
            }
        }
        // Accent-tinted valley mist glow and radial bloom across the mid-ground terrain.
        Rectangle {
            x: 0
            y: 430 * root.unit
            width: parent.width
            height: 270 * root.unit
            gradient: Gradient {
                GradientStop { position: 0.0; color: "transparent" }
                GradientStop { position: 0.48; color: Qt.rgba(root.animAccent.r, root.animAccent.g, root.animAccent.b, root.isLight ? 0.28 : 0.34) }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }
        RadialBloom {
            cx: 0.5 * parent.width
            cy: 542 * root.unit
            rx: 920 * root.unit
            ry: 175 * root.unit
            midStop: 0.65
            innerColor: Qt.rgba(root.animAccent.r, root.animAccent.g, root.animAccent.b, root.isLight ? 0.28 : 0.34)
            midColor: Qt.rgba(root.animAccent.r, root.animAccent.g, root.animAccent.b, root.isLight ? 0.10 : 0.12)
        }
        // Soft lower pine-mist atmospheric ribbon.
        Rectangle {
            x: 0
            y: 635 * root.unit
            width: parent.width
            height: 190 * root.unit
            gradient: Gradient {
                GradientStop { position: 0.0; color: "transparent" }
                GradientStop { position: 0.52; color: Qt.rgba(root.animSecondary.r, root.animSecondary.g, root.animSecondary.b, 0.16) }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }
    }

    // Home readability vignette (active when not dimmed).
    Item {
        anchors.fill: parent
        visible: !root.dimmed && root.vignette
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.58 : 0.30) }
                GradientStop { position: 0.38; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.34 : 0.16) }
                GradientStop { position: 0.68; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.08 : 0.04) }
                GradientStop { position: 1.0; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.0 : 0.18) }
            }
        }
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.14 : 0.28) }
                GradientStop { position: 0.22; color: "transparent" }
                GradientStop { position: 0.64; color: "transparent" }
                GradientStop { position: 0.98; color: Qt.rgba(root.isLight ? 22 / 255 : 5 / 255, root.isLight ? 12 / 255 : 7 / 255, root.isLight ? 34 / 255 : 15 / 255, root.isLight ? 0.26 : 0.58) }
            }
        }
    }

    // Dimmed atmospheric veil for Settings, Collections, and Tools readability.
    Rectangle {
        objectName: "dimVeil"
        anchors.fill: parent
        visible: root.dimmed
        gradient: Gradient {
            GradientStop { position: 0.0; color: root.isLight ? Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.78) : Qt.rgba(6 / 255, 8 / 255, 16 / 255, 0.38) }
            GradientStop { position: 0.65; color: root.isLight ? Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.74) : Qt.rgba(6 / 255, 8 / 255, 16 / 255, 0.48) }
            GradientStop { position: 1.0; color: root.isLight ? Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.80) : Qt.rgba(5 / 255, 6 / 255, 12 / 255, 0.58) }
        }
    }
}
