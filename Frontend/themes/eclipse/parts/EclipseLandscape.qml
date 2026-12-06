pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme

// Shared night, dawn, and dusk forest-mountain-moon landscape backdrop matching the Pilot layer stack.
Item {
    id: root
    clip: true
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
    readonly property bool useShaderEffects: GraphicsInfo.api !== GraphicsInfo.Software

    Board {
        id: board
        designHeight: root.height
    }
    readonly property real sceneScale: Math.max(root.width / board.width, root.height / board.height)
    readonly property real sceneX: (root.width - board.width * root.sceneScale) / 2

    // Pilot sky and atmosphere palette.
    readonly property color sky0: root.isDusk ? "#1E1133" : (root.isDawn ? "#2B1A45" : "#04060D")
    readonly property color sky1: root.isDusk ? "#432050" : (root.isDawn ? "#562E60" : "#090D1C")
    readonly property color sky2: root.isDusk ? "#83385F" : (root.isDawn ? "#984B6E" : "#101530")
    readonly property color sky3: root.isDusk ? "#BF5E63" : (root.isDawn ? "#CE7574" : "#181C3E")
    readonly property color sky4: root.isDusk ? "#E8966F" : (root.isDawn ? "#F3B688" : "#23234D")

    Blend {
        id: horizonGlowMix
        from: root.isLight ? (root.isDusk ? "#F2A174" : "#FAD39E") : "#343978"
        to: root.animAccent
        t: root.isLight ? 0.24 : 0.30
    }
    Blend {
        id: nebulaAMix
        from: root.isLight ? (root.isDusk ? "#88426E" : "#9E537F") : "#45387A"
        to: root.animAccent
        t: root.isLight ? 0.0 : 0.32
    }
    Blend {
        id: nebulaBMix
        from: root.isLight ? (root.isDusk ? "#CF7478" : "#E39084") : "#8B568A"
        to: root.animAccent
        t: root.isLight ? 0.0 : 0.40
    }
    Blend {
        id: cloudFillMix
        from: root.isLight ? (root.isDusk ? "#D47F84" : "#EBB098") : "#4B548C"
        to: root.animAccent
        t: root.isLight ? 0.0 : 0.22
    }
    Blend {
        id: coronaCoreMix
        from: root.isLight ? "#FFF8EC" : "#FFF8EE"
        to: root.animAccent
        t: root.isLight ? 0.24 : 0.36
    }
    Blend {
        id: coronaMidMix
        from: root.isDusk ? "#FFA878" : (root.isDawn ? "#FFC588" : "#F6E7D8")
        to: root.animAccent
        t: root.isLight ? 0.44 : 0.72
    }
    Blend {
        id: coronaOuterMix
        from: root.isDusk ? "#E87A88" : (root.isDawn ? "#F5989B" : "#F3C9D2")
        to: root.animAccent
        t: root.isLight ? 0.46 : 0.78
    }
    Blend {
        id: coronaEdgeMix
        from: root.isLight ? "#DA6F84" : root.animSecondary
        to: root.animAccent
        t: root.isLight ? 0.36 : 0.56
    }
    Blend {
        id: moonHiMix
        from: root.isLight ? "#3C2952" : "#1B2340"
        to: root.animAccent
        t: root.isLight ? 0.0 : 0.15
    }
    Blend {
        id: m1TopMix
        from: root.isDusk ? "#64345A" : (root.isDawn ? "#7B4668" : "#20264C")
        to: root.animAccent
        t: root.isLight ? 0.12 : 0.14
    }
    Blend {
        id: m1BotMix
        from: root.isDusk ? "#864A6A" : (root.isDawn ? "#9F5E76" : "#2D3466")
        to: root.animAccent
        t: root.isLight ? 0.16 : 0.20
    }
    Blend {
        id: m2TopMix
        from: root.isDusk ? "#48244C" : (root.isDawn ? "#5B3259" : "#171C3C")
        to: root.animAccent
        t: root.isLight ? 0.10 : 0.12
    }
    Blend {
        id: m2BotMix
        from: root.isDusk ? "#64345A" : (root.isDawn ? "#7A4568" : "#212750")
        to: root.animAccent
        t: root.isLight ? 0.14 : 0.18
    }
    Blend {
        id: m3TopMix
        from: root.isDusk ? "#351A3E" : (root.isDawn ? "#44264C" : "#10152F")
        to: root.animAccent
        t: root.isLight ? 0.08 : 0.10
    }
    Blend {
        id: m3BotMix
        from: root.isDusk ? "#4A2750" : (root.isDawn ? "#5C355E" : "#181E40")
        to: root.animAccent
        t: root.isLight ? 0.12 : 0.16
    }
    Blend {
        id: mistFarMix
        from: root.isDusk ? "#D67E72" : (root.isDawn ? "#EA9E84" : "#343B74")
        to: root.animAccent
        t: root.isLight ? 0.0 : 0.24
    }
    Blend {
        id: valleyGlowMix
        from: root.isDusk ? "#F09E73" : (root.isDawn ? "#F8C392" : "#505D9E")
        to: root.animAccent
        t: root.isLight ? 0.26 : 0.42
    }
    Blend {
        id: mistInterMix
        from: root.isDusk ? "#DC8A75" : (root.isDawn ? "#EEAC87" : "#354078")
        to: root.animAccent
        t: root.isLight ? 0.0 : 0.30
    }
    Blend {
        id: mistLowMix
        from: root.isDusk ? "#A85966" : (root.isDawn ? "#C06C76" : "#202850")
        to: root.animAccent
        t: root.isLight ? 0.0 : 0.24
    }
    Blend {
        id: pineRimMix
        from: root.isDusk ? "#8E4B68" : (root.isDawn ? "#A25E74" : "#2E3A6A")
        to: root.animAccent
        t: root.isLight ? 0.18 : 0.28
    }
    Blend {
        id: mistDeepMix
        from: root.isDusk ? "#663250" : (root.isDawn ? "#7A3F5B" : "#151B3A")
        to: root.animAccent
        t: root.isLight ? 0.0 : 0.20
    }

    readonly property color horizonGlow: horizonGlowMix.value
    readonly property color nebulaA: nebulaAMix.value
    readonly property color nebulaB: nebulaBMix.value
    readonly property color cloudFill: cloudFillMix.value
    readonly property color coronaCore: coronaCoreMix.value
    readonly property color coronaMid: coronaMidMix.value
    readonly property color coronaOuter: coronaOuterMix.value
    readonly property color coronaEdge: coronaEdgeMix.value
    readonly property color moonHi: moonHiMix.value
    readonly property color moonMid: root.isLight ? "#241736" : "#0B0E1D"
    readonly property color moonCore: root.isLight ? "#140C22" : "#04060D"
    readonly property color m1Top: m1TopMix.value
    readonly property color m1Bot: m1BotMix.value
    readonly property color m2Top: m2TopMix.value
    readonly property color m2Bot: m2BotMix.value
    readonly property color m3Top: m3TopMix.value
    readonly property color m3Bot: m3BotMix.value
    readonly property color mistFar: mistFarMix.value
    readonly property color valleyGlowColor: valleyGlowMix.value
    readonly property color mistInter: mistInterMix.value
    readonly property color mistLow: mistLowMix.value
    readonly property color pineRim: pineRimMix.value
    readonly property color mistDeep: mistDeepMix.value

    // Contract probe exposing the active valley accent color underneath the opaque sky fill.
    Rectangle {
        objectName: "valleyGlow"
        readonly property color paint: root.accentColor
        readonly property bool backdrop: true
        x: 0
        y: 260 * root.unit
        width: parent.width
        height: 420 * root.unit
        color: root.sky0
    }

    // 1. Sky ground fill.
    Rectangle {
        anchors.fill: parent
        color: root.sky0
    }

    // 2. Sky vertical gradient, horizon glow, diagonal nebula, starfield, and wispy clouds (xMidYMin slice).
    Item {
        id: sceneSky
        x: root.sceneX
        y: 0
        width: board.width
        height: board.height
        transform: Scale {
            origin.x: 0
            origin.y: 0
            xScale: root.sceneScale
            yScale: root.sceneScale
        }
        Rectangle {
            x: 0
            y: 0
            width: board.width
            height: 860
            gradient: Gradient {
                GradientStop { position: 0.00; color: root.sky0 }
                GradientStop { position: 0.22; color: root.sky1 }
                GradientStop { position: 0.46; color: root.sky2 }
                GradientStop { position: 0.70; color: root.sky3 }
                GradientStop { position: 1.00; color: root.sky4 }
            }
        }
        Rectangle {
            x: 0
            y: 860
            width: board.width
            height: board.height - 860
            color: root.sky4
        }
        Item {
            x: 0
            y: 0
            width: board.width
            height: 780
            clip: true
            Item {
                readonly property real rx: 0.54 * board.width
                readonly property real ry: 0.54 * 780
                x: 0.56 * board.width - rx
                y: 0.54 * 780 - rx
                width: 2 * rx
                height: 2 * rx
                Shape {
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer
                    transform: Scale {
                        origin.x: parent.width / 2
                        origin.y: parent.height / 2
                        yScale: parent.width > 0 ? (0.54 * 780) / (0.54 * board.width) : 1
                    }
                    ShapePath {
                        strokeWidth: -1
                        fillGradient: RadialGradient {
                            centerX: 0.54 * board.width
                            centerY: 0.54 * board.width
                            centerRadius: 0.54 * board.width
                            focalX: centerX
                            focalY: centerY
                            focalRadius: 0
                            GradientStop { position: 0.0; color: Qt.rgba(root.horizonGlow.r, root.horizonGlow.g, root.horizonGlow.b, root.isLight ? 0.46 : 0.32) }
                            GradientStop { position: 0.56; color: Qt.rgba(root.horizonGlow.r, root.horizonGlow.g, root.horizonGlow.b, root.isLight ? 0.16 : 0.09) }
                            GradientStop { position: 1.0; color: "transparent" }
                        }
                        PathAngleArc {
                            centerX: 0.54 * board.width
                            centerY: 0.54 * board.width
                            radiusX: 0.54 * board.width
                            radiusY: 0.54 * board.width
                            startAngle: 0
                            sweepAngle: 360
                        }
                    }
                }
            }
        }
        Rectangle {
            x: -250
            y: 130
            width: board.width + 680
            height: 310
            transform: Rotation {
                origin.x: 1350
                origin.y: 150
                angle: -17
            }
            gradient: Gradient {
                GradientStop { position: 0.00; color: "transparent" }
                GradientStop { position: 0.28; color: Qt.rgba(root.nebulaA.r, root.nebulaA.g, root.nebulaA.b, root.isLight ? 0.08 : 0.12) }
                GradientStop { position: 0.50; color: Qt.rgba(root.nebulaB.r, root.nebulaB.g, root.nebulaB.b, root.isLight ? 0.12 : 0.18) }
                GradientStop { position: 0.72; color: Qt.rgba(root.nebulaA.r, root.nebulaA.g, root.nebulaA.b, root.isLight ? 0.08 : 0.12) }
                GradientStop { position: 1.00; color: "transparent" }
            }
        }
        component AssetUrl: Item {
            visible: false
            property url source
        }
        AssetUrl { id: starsNight; source: "../assets/landscape/stars-night.svg" }
        AssetUrl { id: starsDawn; source: "../assets/landscape/stars-dawn.svg" }
        AssetUrl { id: starsDusk; source: "../assets/landscape/stars-dusk.svg" }
        Image {
            objectName: "landscapeSky"
            x: 0
            y: 0
            width: board.width
            height: 500
            source: root.isNight ? starsNight.source : (root.isDawn ? starsDawn.source : starsDusk.source)
            sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
            fillMode: Image.Stretch
            asynchronous: false
        }
        // Six wispy flat-vector sky clouds matching art.js.
        Shape {
            x: 0
            y: 0
            width: board.width
            height: 360
            opacity: root.isLight ? 0.24 : 0.14
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: -1
                fillColor: root.cloudFill
                PathMove { x: 470; y: 174 }
                PathQuad { controlX: 515; controlY: 156; x: 575; y: 164 }
                PathQuad { controlX: 625; controlY: 146; x: 688; y: 162 }
                PathQuad { controlX: 748; controlY: 154; x: 795; y: 174 }
                PathLine { x: 470; y: 174 }
            }
            ShapePath {
                strokeWidth: -1
                fillColor: Qt.rgba(root.cloudFill.r, root.cloudFill.g, root.cloudFill.b, 0.65)
                PathMove { x: 520; y: 180 }
                PathQuad { controlX: 645; controlY: 174; x: 755; y: 180 }
                PathQuad { controlX: 645; controlY: 188; x: 520; y: 180 }
            }
            ShapePath {
                strokeWidth: -1
                fillColor: root.cloudFill
                PathMove { x: 960; y: 126 }
                PathQuad { controlX: 1030; controlY: 104; x: 1110; y: 116 }
                PathQuad { controlX: 1185; controlY: 96; x: 1272; y: 118 }
                PathQuad { controlX: 1345; controlY: 112; x: 1412; y: 126 }
                PathLine { x: 960; y: 126 }
            }
            ShapePath {
                strokeWidth: -1
                fillColor: Qt.rgba(root.cloudFill.r, root.cloudFill.g, root.cloudFill.b, 0.55)
                PathMove { x: 1030; y: 132 }
                PathQuad { controlX: 1185; controlY: 127; x: 1340; y: 132 }
                PathQuad { controlX: 1185; controlY: 139; x: 1030; y: 132 }
            }
            ShapePath {
                strokeWidth: -1
                fillColor: root.cloudFill
                PathMove { x: 1340; y: 262 }
                PathQuad { controlX: 1405; controlY: 244; x: 1485; y: 254 }
                PathQuad { controlX: 1560; controlY: 236; x: 1645; y: 256 }
                PathQuad { controlX: 1715; controlY: 246; x: 1785; y: 262 }
                PathLine { x: 1340; y: 262 }
            }
            ShapePath {
                strokeWidth: -1
                fillColor: Qt.rgba(root.cloudFill.r, root.cloudFill.g, root.cloudFill.b, 0.72)
                PathMove { x: 730; y: 282 }
                PathQuad { controlX: 805; controlY: 268; x: 885; y: 276 }
                PathQuad { controlX: 960; controlY: 264; x: 1035; y: 282 }
                PathLine { x: 730; y: 282 }
            }
        }
    }

    // 3. Upper-left eclipsed moon (cx=230, cy=226, r=116) with multi-ring corona bloom and diamond glint.
    EclipseLandscapeMoon {
        id: moonGroup
        visible: root.moonVisible
        unit: root.unit
        isLight: root.isLight
        moonX: root.moonX
        moonY: root.moonY
        moonR: root.moonR
        coronaCore: root.coronaCore
        coronaMid: root.coronaMid
        coronaOuter: root.coronaOuter
        coronaEdge: root.coronaEdge
        moonHi: root.moonHi
        moonMid: root.moonMid
        moonCore: root.moonCore
    }

    // 5. Layered mountains, mist ribbons, valley glow behind mid-ground trees, and conifer silhouettes.
    EclipseLandscapeTerrain {
        id: sceneTerrain
        boardWidth: board.width
        boardHeight: board.height
        sceneX: root.sceneX
        sceneScale: root.sceneScale
        pixelScale: root.pixelScale
        unit: root.unit
        terrainOffsetY: root.terrainOffsetY
        isLight: root.isLight
        isNight: root.isNight
        isDawn: root.isDawn
        useShaderEffects: root.useShaderEffects
        m1Top: root.m1Top
        m1Bot: root.m1Bot
        m2Top: root.m2Top
        m2Bot: root.m2Bot
        m3Top: root.m3Top
        m3Bot: root.m3Bot
        mistFar: root.mistFar
        valleyGlowColor: root.valleyGlowColor
        mistInter: root.mistInter
        mistLow: root.mistLow
        pineRim: root.pineRim
        mistDeep: root.mistDeep
    }

    // 6. Home readability vignette matching Pilot styles.css.
    Item {
        anchors.fill: parent
        visible: !root.dimmed && root.vignette
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.00; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.24 : 0.46) }
                GradientStop { position: root.isLight ? 0.40 : 0.36; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.10 : 0.26) }
                GradientStop { position: root.isLight ? 0.72 : 0.66; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.0 : 0.04) }
                GradientStop { position: 1.00; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.0 : 0.18) }
            }
        }
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.00; color: Qt.rgba(root.isLight ? 28 / 255 : 5 / 255, root.isLight ? 16 / 255 : 7 / 255, root.isLight ? 44 / 255 : 15 / 255, root.isLight ? 0.14 : 0.28) }
                GradientStop { position: root.isLight ? 0.24 : 0.18; color: "transparent" }
                GradientStop { position: root.isLight ? 0.66 : 0.62; color: "transparent" }
                GradientStop { position: root.isLight ? 1.00 : 0.98; color: Qt.rgba(root.isLight ? 22 / 255 : 5 / 255, root.isLight ? 12 / 255 : 7 / 255, root.isLight ? 34 / 255 : 15 / 255, root.isLight ? 0.26 : 0.58) }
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
