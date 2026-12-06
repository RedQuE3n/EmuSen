pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Effects
import QtQuick.Shapes

// Layered mountains, mist ribbons, valley glow behind mid-ground trees, and conifer silhouettes.
Item {
    id: terrain
    required property real boardWidth
    required property real boardHeight
    required property real sceneX
    required property real sceneScale
    required property real pixelScale
    required property real unit
    required property real terrainOffsetY
    required property bool isLight
    required property bool isNight
    required property bool isDawn
    required property bool useShaderEffects
    required property color m1Top
    required property color m1Bot
    required property color m2Top
    required property color m2Bot
    required property color m3Top
    required property color m3Bot
    required property color mistFar
    required property color valleyGlowColor
    required property color mistInter
    required property color mistLow
    required property color pineRim
    required property color mistDeep

    x: terrain.sceneX
    y: terrain.terrainOffsetY * terrain.unit
    width: terrain.boardWidth
    height: terrain.boardHeight
    transform: Scale {
        origin.x: 0
        origin.y: 0
        xScale: terrain.sceneScale
        yScale: terrain.sceneScale
    }

    component AssetUrl: Item {
        visible: false
        property url source
    }
    AssetUrl { id: mountainsNight; source: "../assets/landscape/mountains-night.svg" }
    AssetUrl { id: mountainsDawn; source: "../assets/landscape/mountains-dawn.svg" }
    AssetUrl { id: mountainsDusk; source: "../assets/landscape/mountains-dusk.svg" }
    AssetUrl { id: pinesMidNight; source: "../assets/landscape/pines-mid-night.svg" }
    AssetUrl { id: pinesMidDawn; source: "../assets/landscape/pines-mid-dawn.svg" }
    AssetUrl { id: pinesMidDusk; source: "../assets/landscape/pines-mid-dusk.svg" }
    AssetUrl { id: pinesNearNight; source: "../assets/landscape/pines-near-night.svg" }
    AssetUrl { id: pinesNearDawn; source: "../assets/landscape/pines-near-dawn.svg" }
    AssetUrl { id: pinesNearDusk; source: "../assets/landscape/pines-near-dusk.svg" }
    AssetUrl { id: pinesForeNight; source: "../assets/landscape/pines-fore-night.svg" }
    AssetUrl { id: pinesForeDawn; source: "../assets/landscape/pines-fore-dawn.svg" }
    AssetUrl { id: pinesForeDusk; source: "../assets/landscape/pines-fore-dusk.svg" }
    AssetUrl { id: pinesEdgeNight; source: "../assets/landscape/pines-edge-night.svg" }
    AssetUrl { id: pinesEdgeDawn; source: "../assets/landscape/pines-edge-dawn.svg" }
    AssetUrl { id: pinesEdgeDusk; source: "../assets/landscape/pines-edge-dusk.svg" }

    // Dynamic accent-tinted silhouette layer masked on RHI via a crisp white SVG mask.
    component MaskedBand: Item {
        id: band
        required property url source
        required property color topColor
        property color bottomColor: band.topColor
        x: 0
        width: terrain.boardWidth
        readonly property size texSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(band.width * terrain.sceneScale * terrain.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(band.height * terrain.sceneScale * terrain.pixelScale))))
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

    component ToneSvg: Image {
        id: svg
        required property url nightSource
        required property url dawnSource
        required property url duskSource
        x: 0
        width: terrain.boardWidth
        source: terrain.isNight ? svg.nightSource : (terrain.isDawn ? svg.dawnSource : svg.duskSource)
        sourceSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(svg.width * terrain.sceneScale * terrain.pixelScale))), Math.max(1, Math.min(4096, Math.ceil(svg.height * terrain.sceneScale * terrain.pixelScale))))
        fillMode: Image.Stretch
        asynchronous: false
    }

    // Dynamic accent-tinted mountain massifs and inter-mountain mist on RHI.
    Loader {
        anchors.fill: parent
        active: terrain.useShaderEffects
        sourceComponent: Item {
            anchors.fill: parent
            MaskedBand {
                y: 322
                height: 398
                source: "../assets/landscape/m1-mask.svg"
                topColor: terrain.m1Top
                bottomColor: terrain.m1Bot
            }
            Rectangle {
                x: 0
                y: 365
                width: terrain.boardWidth
                height: 215
                gradient: Gradient {
                    GradientStop { position: 0.00; color: "transparent" }
                    GradientStop { position: 0.52; color: Qt.rgba(terrain.mistFar.r, terrain.mistFar.g, terrain.mistFar.b, terrain.isLight ? 0.38 : 0.32) }
                    GradientStop { position: 1.00; color: "transparent" }
                }
            }
            MaskedBand {
                y: 384
                height: 376
                source: "../assets/landscape/m2-mask.svg"
                topColor: terrain.m2Top
                bottomColor: terrain.m2Bot
            }
            Rectangle {
                x: 0
                y: 420
                width: terrain.boardWidth
                height: 215
                opacity: 0.88
                gradient: Gradient {
                    GradientStop { position: 0.00; color: "transparent" }
                    GradientStop { position: 0.52; color: Qt.rgba(terrain.mistFar.r, terrain.mistFar.g, terrain.mistFar.b, terrain.isLight ? 0.38 : 0.32) }
                    GradientStop { position: 1.00; color: "transparent" }
                }
            }
            MaskedBand {
                y: 419
                height: 401
                source: "../assets/landscape/m3-mask.svg"
                topColor: terrain.m3Top
                bottomColor: terrain.m3Bot
            }
        }
    }

    // Static mountain fallback on Software backend.
    Loader {
        x: 0
        y: 315
        width: terrain.boardWidth
        height: 510
        active: !terrain.useShaderEffects
        sourceComponent: ToneSvg {
            height: 510
            nightSource: mountainsNight.source
            dawnSource: mountainsDawn.source
            duskSource: mountainsDusk.source
        }
    }

    // Luminous accent-tuned valley mist glow tucked behind the mid-ground trees.
    Rectangle {
        x: 0
        y: 440
        width: terrain.boardWidth
        height: 265
        gradient: Gradient {
            GradientStop { position: 0.00; color: "transparent" }
            GradientStop { position: 0.48; color: Qt.rgba(terrain.valleyGlowColor.r, terrain.valleyGlowColor.g, terrain.valleyGlowColor.b, terrain.isLight ? 0.62 : 0.50) }
            GradientStop { position: 1.00; color: "transparent" }
        }
    }
    Item {
        x: 30
        y: -378
        width: 1840
        height: 1840
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            transform: Scale {
                origin.x: 920
                origin.y: 920
                yScale: 168 / 920
            }
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: 920
                    centerY: 920
                    centerRadius: 920
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.0; color: Qt.rgba(terrain.valleyGlowColor.r, terrain.valleyGlowColor.g, terrain.valleyGlowColor.b, terrain.isLight ? 0.46 : 0.38) }
                    GradientStop { position: 0.65; color: Qt.rgba(terrain.valleyGlowColor.r, terrain.valleyGlowColor.g, terrain.valleyGlowColor.b, terrain.isLight ? 0.16 : 0.12) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathAngleArc {
                    centerX: 920
                    centerY: 920
                    radiusX: 920
                    radiusY: 920
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }
    }

    // Mid-ground pine forest valley.
    ToneSvg {
        objectName: "landscapeTerrain"
        y: 430
        height: 550
        nightSource: pinesMidNight.source
        dawnSource: pinesMidDawn.source
        duskSource: pinesMidDusk.source
    }

    // Soft inter-forest mist ribbon.
    Rectangle {
        x: 0
        y: 545
        width: terrain.boardWidth
        height: 205
        gradient: Gradient {
            GradientStop { position: 0.00; color: "transparent" }
            GradientStop { position: 0.50; color: Qt.rgba(terrain.mistInter.r, terrain.mistInter.g, terrain.mistInter.b, terrain.isLight ? 0.42 : 0.34) }
            GradientStop { position: 1.00; color: "transparent" }
        }
    }

    // Near-midground rolling pine slope.
    ToneSvg {
        y: 480
        height: 570
        nightSource: pinesNearNight.source
        dawnSource: pinesNearDawn.source
        duskSource: pinesNearDusk.source
    }

    // Foreground valley mist veil.
    Rectangle {
        x: 0
        y: 640
        width: terrain.boardWidth
        height: 195
        gradient: Gradient {
            GradientStop { position: 0.00; color: "transparent" }
            GradientStop { position: 0.52; color: Qt.rgba(terrain.mistLow.r, terrain.mistLow.g, terrain.mistLow.b, terrain.isLight ? 0.32 : 0.26) }
            GradientStop { position: 1.00; color: "transparent" }
        }
    }

    // Accent-tinted rim highlight behind tall foreground framing pines on RHI.
    Loader {
        x: 0
        y: 325
        width: terrain.boardWidth
        height: 510
        active: terrain.useShaderEffects
        sourceComponent: MaskedBand {
            y: 0
            height: 510
            opacity: 0.28
            source: "../assets/landscape/pines-rim-mask.svg"
            topColor: terrain.pineRim
            bottomColor: terrain.pineRim
        }
    }

    // Tall framing foreground pine forest and conifer floor.
    ToneSvg {
        y: 325
        height: 885
        nightSource: pinesForeNight.source
        dawnSource: pinesForeDawn.source
        duskSource: pinesForeDusk.source
    }

    // Lower misty understory ribbon.
    Rectangle {
        x: 0
        y: 830
        width: terrain.boardWidth
        height: 225
        gradient: Gradient {
            GradientStop { position: 0.00; color: "transparent" }
            GradientStop { position: 0.50; color: Qt.rgba(terrain.mistDeep.r, terrain.mistDeep.g, terrain.mistDeep.b, terrain.isLight ? 0.26 : 0.22) }
            GradientStop { position: 1.00; color: "transparent" }
        }
    }

    // Deepest foreground silhouette edge.
    ToneSvg {
        y: 685
        height: 575
        nightSource: pinesEdgeNight.source
        dawnSource: pinesEdgeDawn.source
        duskSource: pinesEdgeDusk.source
    }
}
