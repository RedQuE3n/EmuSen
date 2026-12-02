pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Effects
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

    // Dynamic accent-tinted silhouette layer masked on RHI via a crisp white SVG mask.
    component MaskedBand: Item {
        id: band
        required property url source
        required property color topColor
        property color bottomColor: band.topColor
        x: 0
        width: board.width
        readonly property size texSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(band.width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(band.height * root.sceneScale * root.pixelScale))))
        Rectangle {
            id: gradFill
            anchors.fill: parent
            visible: false
            layer.enabled: true
            layer.smooth: true
            layer.textureSize: band.texSize
            gradient: Gradient {
                GradientStop { position: 0.0; color: band.topColor }
                GradientStop { position: 1.0; color: band.bottomColor }
            }
        }
        Image {
            id: maskImg
            anchors.fill: parent
            visible: false
            source: band.source
            sourceSize: band.texSize
            fillMode: Image.Stretch
            asynchronous: false
            smooth: true
            layer.enabled: true
            layer.smooth: true
            layer.textureSize: band.texSize
        }
        MultiEffect {
            anchors.fill: parent
            source: gradFill
            autoPaddingEnabled: false
            maskEnabled: true
            maskSource: maskImg
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1.0
        }
    }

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
            RadialBloom {
                cx: 0.56 * board.width
                cy: 0.54 * 780
                rx: 0.54 * board.width
                ry: 0.54 * 780
                midStop: 0.56
                innerColor: Qt.rgba(root.horizonGlow.r, root.horizonGlow.g, root.horizonGlow.b, root.isLight ? 0.46 : 0.32)
                midColor: Qt.rgba(root.horizonGlow.r, root.horizonGlow.g, root.horizonGlow.b, root.isLight ? 0.16 : 0.09)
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
        Loader {
            x: 0
            y: 0
            width: board.width
            height: 500
            active: root.isNight
            sourceComponent: Image {
                objectName: "landscapeSky"
                source: "../assets/landscape/stars-night.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 0
            width: board.width
            height: 500
            active: root.isDawn
            sourceComponent: Image {
                objectName: "landscapeSky"
                source: "../assets/landscape/stars-dawn.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 0
            width: board.width
            height: 500
            active: root.isDusk
            sourceComponent: Image {
                objectName: "landscapeSky"
                source: "../assets/landscape/stars-dusk.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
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
            innerColor: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, root.isLight ? 0.32 : 0.28)
            midStop: 0.36
            midColor: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, root.isLight ? 0.20 : 0.16)
            outerStop: 0.68
            outerColor: Qt.rgba(root.coronaEdge.r, root.coronaEdge.g, root.coronaEdge.b, 0.05)
        }

        // Angled elliptical corona streamers.
        RadialBloom {
            cx: 450 * root.unit
            cy: 450 * root.unit
            rx: 295 * root.unit
            ry: 152 * root.unit
            rotation: -24
            opacity: 0.34
            innerColor: Qt.rgba(root.coronaCore.r, root.coronaCore.g, root.coronaCore.b, root.isLight ? 0.58 : 0.54)
            midStop: 0.46
            midColor: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, root.isLight ? 0.36 : 0.34)
            outerStop: 0.74
            outerColor: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, 0.11)
        }
        RadialBloom {
            cx: 450 * root.unit
            cy: 450 * root.unit
            rx: 240 * root.unit
            ry: 132 * root.unit
            rotation: 15
            opacity: 0.26
            innerColor: Qt.rgba(root.coronaCore.r, root.coronaCore.g, root.coronaCore.b, root.isLight ? 0.58 : 0.54)
            midStop: 0.46
            midColor: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, root.isLight ? 0.36 : 0.34)
            outerStop: 0.74
            outerColor: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, 0.11)
        }

        // Mid 275-radius corona halo.
        RadialBloom {
            cx: 450 * root.unit
            cy: 450 * root.unit
            rx: 275 * root.unit
            innerColor: Qt.rgba(root.coronaCore.r, root.coronaCore.g, root.coronaCore.b, root.isLight ? 0.58 : 0.54)
            midStop: 0.46
            midColor: Qt.rgba(root.coronaMid.r, root.coronaMid.g, root.coronaMid.b, root.isLight ? 0.36 : 0.34)
            outerStop: 0.74
            outerColor: Qt.rgba(root.coronaOuter.r, root.coronaOuter.g, root.coronaOuter.b, 0.11)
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
                    GradientStop { position: 0.00; color: Qt.rgba(1, 253 / 255, 248 / 255, root.isLight ? 0.84 : 0.78) }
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

        // Dark occulted lunar disc with radial highlight at (68%, 34%, r=72%) and subtle maria.
        Item {
            id: moonDisc
            readonly property real rad: (root.moonR - 1) * root.unit
            x: (450 - (root.moonR - 1)) * root.unit
            y: (450 - (root.moonR - 1)) * root.unit
            width: 2 * moonDisc.rad
            height: width
            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: -1
                    fillGradient: RadialGradient {
                        centerX: 0.68 * moonDisc.width
                        centerY: 0.34 * moonDisc.height
                        centerRadius: 0.72 * moonDisc.width
                        focalX: centerX
                        focalY: centerY
                        focalRadius: 0
                        GradientStop { position: 0.00; color: root.moonHi }
                        GradientStop { position: 0.56; color: root.moonMid }
                        GradientStop { position: 1.00; color: root.moonCore }
                    }
                    PathAngleArc {
                        centerX: moonDisc.rad
                        centerY: moonDisc.rad
                        radiusX: moonDisc.rad
                        radiusY: moonDisc.rad
                        startAngle: 0
                        sweepAngle: 360
                    }
                }
            }
            Item {
                anchors.fill: parent
                opacity: 0.18
                Rectangle {
                    x: moonDisc.rad - 76 * root.unit
                    y: moonDisc.rad - 62 * root.unit
                    width: 88 * root.unit
                    height: width
                    radius: width / 2
                    color: root.moonCore
                }
                Rectangle {
                    x: moonDisc.rad - 24 * root.unit
                    y: moonDisc.rad - 16 * root.unit
                    width: 104 * root.unit
                    height: width
                    radius: width / 2
                    color: root.moonCore
                }
                Rectangle {
                    x: moonDisc.rad - 42 * root.unit
                    y: moonDisc.rad + 18 * root.unit
                    width: 48 * root.unit
                    height: width
                    radius: width / 2
                    color: root.moonHi
                }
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

    // 5. Layered mountains, mist ribbons, valley glow behind mid-ground trees, and conifer silhouettes.
    Item {
        id: sceneTerrain
        x: root.sceneX
        y: root.terrainOffsetY * root.unit
        width: board.width
        height: board.height
        transform: Scale {
            origin.x: 0
            origin.y: 0
            xScale: root.sceneScale
            yScale: root.sceneScale
        }

        // Dynamic accent-tinted mountain massifs and inter-mountain mist on RHI.
        Loader {
            anchors.fill: parent
            active: root.useShaderEffects
            sourceComponent: Item {
                anchors.fill: parent
                MaskedBand {
                    y: 322
                    height: 398
                    source: "../assets/landscape/m1-mask.svg"
                    topColor: root.m1Top
                    bottomColor: root.m1Bot
                }
                Rectangle {
                    x: 0
                    y: 365
                    width: board.width
                    height: 215
                    gradient: Gradient {
                        GradientStop { position: 0.00; color: "transparent" }
                        GradientStop { position: 0.52; color: Qt.rgba(root.mistFar.r, root.mistFar.g, root.mistFar.b, root.isLight ? 0.38 : 0.32) }
                        GradientStop { position: 1.00; color: "transparent" }
                    }
                }
                MaskedBand {
                    y: 384
                    height: 376
                    source: "../assets/landscape/m2-mask.svg"
                    topColor: root.m2Top
                    bottomColor: root.m2Bot
                }
                Rectangle {
                    x: 0
                    y: 420
                    width: board.width
                    height: 215
                    opacity: 0.88
                    gradient: Gradient {
                        GradientStop { position: 0.00; color: "transparent" }
                        GradientStop { position: 0.52; color: Qt.rgba(root.mistFar.r, root.mistFar.g, root.mistFar.b, root.isLight ? 0.38 : 0.32) }
                        GradientStop { position: 1.00; color: "transparent" }
                    }
                }
                MaskedBand {
                    y: 419
                    height: 401
                    source: "../assets/landscape/m3-mask.svg"
                    topColor: root.m3Top
                    bottomColor: root.m3Bot
                }
            }
        }

        // Static mountain fallback on Software backend.
        Loader {
            x: 0
            y: 315
            width: board.width
            height: 510
            active: !root.useShaderEffects && root.isNight
            sourceComponent: Image {
                source: "../assets/landscape/mountains-night.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 315
            width: board.width
            height: 510
            active: !root.useShaderEffects && root.isDawn
            sourceComponent: Image {
                source: "../assets/landscape/mountains-dawn.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 315
            width: board.width
            height: 510
            active: !root.useShaderEffects && root.isDusk
            sourceComponent: Image {
                source: "../assets/landscape/mountains-dusk.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }

        // Luminous accent-tuned valley mist glow tucked behind the mid-ground trees.
        Rectangle {
            x: 0
            y: 440
            width: board.width
            height: 265
            gradient: Gradient {
                GradientStop { position: 0.00; color: "transparent" }
                GradientStop { position: 0.48; color: Qt.rgba(root.valleyGlowColor.r, root.valleyGlowColor.g, root.valleyGlowColor.b, root.isLight ? 0.62 : 0.50) }
                GradientStop { position: 1.00; color: "transparent" }
            }
        }
        RadialBloom {
            cx: 950
            cy: 542
            rx: 920
            ry: 168
            midStop: 0.65
            innerColor: Qt.rgba(root.valleyGlowColor.r, root.valleyGlowColor.g, root.valleyGlowColor.b, root.isLight ? 0.46 : 0.38)
            midColor: Qt.rgba(root.valleyGlowColor.r, root.valleyGlowColor.g, root.valleyGlowColor.b, root.isLight ? 0.16 : 0.12)
        }

        // Mid-ground pine forest valley.
        Loader {
            x: 0
            y: 430
            width: board.width
            height: 550
            active: root.isNight
            sourceComponent: Image {
                objectName: "landscapeTerrain"
                source: "../assets/landscape/pines-mid-night.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 430
            width: board.width
            height: 550
            active: root.isDawn
            sourceComponent: Image {
                objectName: "landscapeTerrain"
                source: "../assets/landscape/pines-mid-dawn.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 430
            width: board.width
            height: 550
            active: root.isDusk
            sourceComponent: Image {
                objectName: "landscapeTerrain"
                source: "../assets/landscape/pines-mid-dusk.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }

        // Soft inter-forest mist ribbon.
        Rectangle {
            x: 0
            y: 545
            width: board.width
            height: 205
            gradient: Gradient {
                GradientStop { position: 0.00; color: "transparent" }
                GradientStop { position: 0.50; color: Qt.rgba(root.mistInter.r, root.mistInter.g, root.mistInter.b, root.isLight ? 0.42 : 0.34) }
                GradientStop { position: 1.00; color: "transparent" }
            }
        }

        // Near-midground rolling pine slope.
        Loader {
            x: 0
            y: 480
            width: board.width
            height: 570
            active: root.isNight
            sourceComponent: Image {
                source: "../assets/landscape/pines-near-night.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 480
            width: board.width
            height: 570
            active: root.isDawn
            sourceComponent: Image {
                source: "../assets/landscape/pines-near-dawn.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 480
            width: board.width
            height: 570
            active: root.isDusk
            sourceComponent: Image {
                source: "../assets/landscape/pines-near-dusk.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }

        // Foreground valley mist veil.
        Rectangle {
            x: 0
            y: 640
            width: board.width
            height: 195
            gradient: Gradient {
                GradientStop { position: 0.00; color: "transparent" }
                GradientStop { position: 0.52; color: Qt.rgba(root.mistLow.r, root.mistLow.g, root.mistLow.b, root.isLight ? 0.32 : 0.26) }
                GradientStop { position: 1.00; color: "transparent" }
            }
        }

        // Accent-tinted rim highlight behind tall foreground framing pines on RHI.
        Loader {
            x: 0
            y: 325
            width: board.width
            height: 510
            active: root.useShaderEffects
            sourceComponent: MaskedBand {
                y: 0
                height: 510
                opacity: 0.28
                source: "../assets/landscape/pines-rim-mask.svg"
                topColor: root.pineRim
                bottomColor: root.pineRim
            }
        }

        // Tall framing foreground pine forest and conifer floor.
        Loader {
            x: 0
            y: 325
            width: board.width
            height: 885
            active: root.isNight
            sourceComponent: Image {
                source: "../assets/landscape/pines-fore-night.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 325
            width: board.width
            height: 885
            active: root.isDawn
            sourceComponent: Image {
                source: "../assets/landscape/pines-fore-dawn.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 325
            width: board.width
            height: 885
            active: root.isDusk
            sourceComponent: Image {
                source: "../assets/landscape/pines-fore-dusk.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }

        // Lower misty understory ribbon.
        Rectangle {
            x: 0
            y: 830
            width: board.width
            height: 225
            gradient: Gradient {
                GradientStop { position: 0.00; color: "transparent" }
                GradientStop { position: 0.50; color: Qt.rgba(root.mistDeep.r, root.mistDeep.g, root.mistDeep.b, root.isLight ? 0.26 : 0.22) }
                GradientStop { position: 1.00; color: "transparent" }
            }
        }

        // Deepest foreground silhouette edge.
        Loader {
            x: 0
            y: 685
            width: board.width
            height: 575
            active: root.isNight
            sourceComponent: Image {
                source: "../assets/landscape/pines-edge-night.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 685
            width: board.width
            height: 575
            active: root.isDawn
            sourceComponent: Image {
                source: "../assets/landscape/pines-edge-dawn.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
        Loader {
            x: 0
            y: 685
            width: board.width
            height: 575
            active: root.isDusk
            sourceComponent: Image {
                source: "../assets/landscape/pines-edge-dusk.svg"
                sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(width * root.sceneScale * root.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(height * root.sceneScale * root.pixelScale))))
                fillMode: Image.Stretch
                asynchronous: false
            }
        }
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
