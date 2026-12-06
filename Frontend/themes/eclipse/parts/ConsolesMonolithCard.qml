pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
import EmuSen.Theme

// Pilot monolith card surface, full-card rounded mask, top badge, and bottom vector stack for Consoles.
Item {
    id: card
    required property real unit
    required property real pixelScale
    required property real radius
    required property bool useShaderEffects
    required property string allShelfKey
    required property bool focused
    required property bool isAllGames
    required property string artSource
    required property color glowInk
    required property string engineName
    required property bool libretro
    required property bool missingBios
    required property string tagText
    required property string eyebrowText
    required property string fullTitle
    required property string shortTitle
    required property string coreText
    required property string countLine
    required property bool emptyCount
    required property string ctaText
    readonly property alias fillItem: cardFill
    readonly property alias artItem: cardArt
    readonly property alias hueItem: hueGlow
    readonly property alias markItem: cardMark
    readonly property alias tagItem: tagWords
    readonly property alias eyebrowItem: eyebrowWords
    readonly property alias titleItem: titleWords
    readonly property alias coreItem: corePill
    readonly property alias coreWordsItem: coreWords
    readonly property alias coreSymbolItem: coreSym
    readonly property alias lineItem: countWords
    readonly property alias ctaItem: ctaPill
    readonly property alias ctaWordsItem: ctaWords
    signal ctaClicked()

    Ink {
        id: ink
    }

    readonly property color cardGround: ink.isLight ? "#FFFAF6" : "#0A0C16"
    readonly property color cardEdge: ink.isLight ? Tokens.border : Qt.rgba(1, 1, 1, 0.15)
    readonly property color warnBg: ink.isLight ? Qt.rgba(174 / 255, 35 / 255, 27 / 255, 0.12) : Qt.rgba(232 / 255, 120 / 255, 92 / 255, 0.20)
    readonly property color warnEdge: ink.isLight ? Qt.rgba(174 / 255, 35 / 255, 27 / 255, 0.42) : Qt.rgba(240 / 255, 150 / 255, 118 / 255, 0.50)
    readonly property color warnInk: ink.isLight ? "#AE231B" : "#F5A082"
    readonly property color tagBg: ink.isLight ? Qt.rgba(24 / 255, 16 / 255, 36 / 255, 0.72) : Qt.rgba(8 / 255, 10 / 255, 18 / 255, 0.74)
    readonly property color tagEdge: Qt.rgba(1, 1, 1, 0.22)
    readonly property color tagInk: "#F4F1EC"
    readonly property real artH: Math.round(card.height * 0.62)
    readonly property size cardTexSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(card.width * card.pixelScale * Screen.devicePixelRatio))), Math.max(1, Math.min(4096, Math.ceil(card.height * card.pixelScale * Screen.devicePixelRatio))))
    readonly property color coreInk: card.missingBios ? card.warnInk : (card.isAllGames ? Tokens.accent : (ink.isLight ? Tokens.textStrong : Qt.rgba(card.glowInk.r * 0.55 + 0.45, card.glowInk.g * 0.55 + 0.45, card.glowInk.b * 0.55 + 0.45, 1)))
    readonly property color coreFill: card.missingBios ? card.warnBg : (card.isAllGames ? ink.glass : Qt.rgba(card.glowInk.r, card.glowInk.g, card.glowInk.b, ink.isLight ? 0.14 : 0.18))
    readonly property color coreStroke: card.missingBios ? card.warnEdge : (card.isAllGames ? card.cardEdge : Qt.rgba(card.glowInk.r, card.glowInk.g, card.glowInk.b, ink.isLight ? 0.42 : 0.48))

    anchors.fill: parent

    // Hidden rounded mask for flush 24px RHI corner clipping across art, shade, and bottom hue glow.
    Item {
        id: cardMask
        visible: false
        width: card.width
        height: card.height
        layer.enabled: card.useShaderEffects
        layer.smooth: true
        layer.textureSize: card.cardTexSize
        Rectangle {
            anchors.fill: parent
            radius: card.radius
            color: "#FFFFFF"
        }
    }

    Item {
        id: cardBody
        anchors.fill: parent
        clip: true
        layer.enabled: card.useShaderEffects
        layer.smooth: true
        layer.textureSize: card.cardTexSize
        layer.effect: MultiEffect {
            maskEnabled: true
            maskSource: cardMask
            maskThresholdMin: 0.5
            maskSpreadAtMin: 1.0
        }
        Rectangle {
            id: cardFill
            anchors.fill: parent
            radius: card.radius
            color: card.cardGround
        }
        Item {
            x: 0
            y: 0
            width: parent.width
            height: card.artH
            clip: true
            PlanetSphere {
                id: cardMark
                visible: !card.isAllGames && card.artSource.length === 0
                unit: card.unit
                planet: -2
                engine: card.engineName
                libretro: card.libretro
                side: 132
                glowBlur: 40
                glowSpread: 10
                pixelScale: card.pixelScale
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
            }
            Repeater {
                model: card.isAllGames && card.artSource.length === 0 && card.allShelfKey.length > 0 ? Library.firstOf(card.allShelfKey, 4) : null
                Image {
                    id: slice
                    required property int index
                    required property string cover
                    required property string hero
                    objectName: "allGamesArt." + slice.index
                    readonly property bool backdrop: true
                    x: 10 * card.unit
                    y: 10 * card.unit + slice.index * (card.artH - 10 * card.unit) / 4
                    width: card.width - 20 * card.unit
                    height: (card.artH - 10 * card.unit) / 4 - 6 * card.unit
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: false
                    smooth: true
                    mipmap: true
                    source: slice.hero.length > 0 ? slice.hero : slice.cover
                }
            }
            Image {
                id: cardArt
                readonly property bool backdrop: true
                visible: card.artSource.length > 0
                anchors.fill: parent
                fillMode: Image.PreserveAspectCrop
                asynchronous: false
                smooth: true
                mipmap: true
                source: card.artSource
            }
            Rectangle {
                x: 0
                y: parent.height - height
                width: parent.width
                height: 96 * card.unit
                gradient: Gradient {
                    GradientStop { position: 0.0; color: Qt.rgba(card.cardGround.r, card.cardGround.g, card.cardGround.b, 0) }
                    GradientStop { position: 1.0; color: card.cardGround }
                }
            }
        }
        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.00; color: ink.isLight ? Qt.rgba(24 / 255, 16 / 255, 36 / 255, 0.56) : Qt.rgba(6 / 255, 8 / 255, 16 / 255, 0.72) }
                GradientStop { position: 0.24; color: ink.isLight ? Qt.rgba(24 / 255, 16 / 255, 36 / 255, 0.04) : Qt.rgba(6 / 255, 8 / 255, 16 / 255, 0.08) }
                GradientStop { position: ink.isLight ? 0.45 : 0.44; color: ink.isLight ? Qt.rgba(1, 250 / 255, 246 / 255, 0.25) : Qt.rgba(6 / 255, 8 / 255, 16 / 255, 0.18) }
                GradientStop { position: 0.64; color: ink.isLight ? Qt.rgba(1, 250 / 255, 246 / 255, 0.95) : Qt.rgba(10 / 255, 12 / 255, 22 / 255, 0.94) }
                GradientStop { position: 1.00; color: ink.isLight ? Qt.rgba(1, 250 / 255, 246 / 255, 0.99) : Qt.rgba(8 / 255, 10 / 255, 18 / 255, 0.99) }
            }
        }
        Shape {
            id: hueGlow
            readonly property bool backdrop: true
            preferredRendererType: Shape.CurveRenderer
            x: -parent.width * 0.20
            width: parent.width * 1.40
            y: parent.height - 380 * card.unit
            height: 460 * card.unit
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: hueGlow.width / 2
                    centerY: hueGlow.height - 80 * card.unit
                    centerRadius: Math.min(card.width * 0.85, 320 * card.unit)
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.0; color: Qt.rgba(card.glowInk.r, card.glowInk.g, card.glowInk.b, card.focused ? 0.44 : 0.26) }
                    GradientStop { position: 0.52; color: Qt.rgba(card.glowInk.r, card.glowInk.g, card.glowInk.b, card.focused ? 0.20 : 0.11) }
                    GradientStop { position: 1.0; color: Qt.rgba(card.glowInk.r, card.glowInk.g, card.glowInk.b, 0.0) }
                }
                PathRectangle {
                    x: 0
                    y: 0
                    width: hueGlow.width
                    height: hueGlow.height
                }
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: card.radius
        color: "transparent"
        border.width: (card.focused ? 2.5 : 1) * card.unit
        border.color: card.focused ? Tokens.accent : card.cardEdge
    }

    Item {
        x: 20 * card.unit
        y: 20 * card.unit
        width: parent.width - 40 * card.unit
        height: 40 * card.unit
        PlanetSphere {
            visible: !card.isAllGames
            unit: card.unit
            planet: -2
            engine: card.engineName
            libretro: card.libretro
            side: card.focused ? 40 : 32
            pixelScale: card.pixelScale
            anchors.verticalCenter: parent.verticalCenter
        }
        Item {
            visible: card.isAllGames
            readonly property real side: (card.focused ? 36 : 30) * card.unit
            width: side
            height: side
            anchors.verticalCenter: parent.verticalCenter
            Shape {
                readonly property real box: 24
                width: box
                height: box
                scale: parent.width / box
                transformOrigin: Item.TopLeft
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    fillColor: Tokens.accent
                    strokeColor: "transparent"
                    fillRule: ShapePath.OddEvenFill
                    PathSvg { path: Marks.crescent }
                }
            }
        }
        Rectangle {
            visible: card.tagText.length > 0
            x: parent.width - width
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(parent.width - 52 * card.unit, tagWords.implicitWidth + 20 * card.unit)
            height: 26 * card.unit
            radius: 13 * card.unit
            color: card.tagBg
            border.width: 1 * card.unit
            border.color: card.tagEdge
            Line {
                id: tagWords
                unit: card.unit
                anchors.centerIn: parent
                width: Math.min(implicitWidth, parent.width - 16 * card.unit)
                elide: Text.ElideRight
                text: card.tagText
                family: Tokens.faceCode
                capitalization: Font.AllUppercase
                color: card.tagInk
                size: 11
                weight: Font.Bold
                spacing: 0.08 * 11
            }
        }
    }

    Line {
        id: titleMeasure
        visible: false
        unit: card.unit
        width: card.width - 44 * card.unit
        wrapMode: Text.WordWrap
        text: card.fullTitle
        size: card.focused ? 31 : 25
        weight: Font.Bold
    }

    Column {
        x: 22 * card.unit
        y: parent.height - height - 22 * card.unit
        width: parent.width - 44 * card.unit
        spacing: 7 * card.unit
        Line {
            id: eyebrowWords
            unit: card.unit
            width: parent.width
            elide: Text.ElideRight
            text: card.eyebrowText
            family: Tokens.faceCode
            capitalization: Font.AllUppercase
            color: ink.rose
            size: 11
            weight: Font.Bold
            spacing: 0.14 * 11
        }
        Line {
            id: titleWords
            unit: card.unit
            width: parent.width
            wrapMode: Text.WordWrap
            maximumLineCount: 2
            elide: Text.ElideRight
            text: titleMeasure.lineCount > 2 && card.shortTitle.length > 0 ? card.shortTitle : card.fullTitle
            color: Tokens.textStrong
            size: card.focused ? 31 : 25
            weight: Font.Bold
        }
        Rectangle {
            width: parent.width
            height: 1 * card.unit
            color: card.cardEdge
        }
        Item {
            id: metaRow
            width: parent.width
            height: Math.max(corePill.height, countWords.height)
            Rectangle {
                id: corePill
                visible: card.missingBios || card.coreText.length > 0
                anchors.verticalCenter: parent.verticalCenter
                readonly property real symW: coreSym.visible ? coreSym.width + 5 * card.unit : 0
                readonly property real maxCoreW: Math.max(0, metaRow.width - countWords.width - 28 * card.unit - corePill.symW)
                width: coreWords.width + corePill.symW + 18 * card.unit
                height: 26 * card.unit
                radius: height / 2
                color: card.coreFill
                border.width: 1 * card.unit
                border.color: card.coreStroke
                Row {
                    x: 9 * card.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 5 * card.unit
                    Line {
                        id: coreWords
                        unit: card.unit
                        width: Math.min(implicitWidth, corePill.maxCoreW)
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        text: card.missingBios ? Words.consolesBiosNeeded : card.coreText
                        color: card.coreInk
                        size: 11.5
                        weight: Font.Bold
                    }
                    CoreSymbol {
                        id: coreSym
                        visible: !card.isAllGames && !card.missingBios && card.engineName.length > 0 && resolvedMark.length > 0
                        anchors.verticalCenter: parent.verticalCenter
                        name: card.engineName
                        libretro: card.libretro
                        unit: card.unit
                        side: 12
                        fallbackInk: card.coreInk
                        cut: card.cardGround
                    }
                }
            }
            Line {
                id: countWords
                unit: card.unit
                x: metaRow.width - width
                anchors.verticalCenter: parent.verticalCenter
                text: card.countLine
                color: card.emptyCount ? ink.emptyLine : (card.focused ? Tokens.accent : Tokens.muted)
                size: 14
                weight: Font.DemiBold
            }
        }
        Rectangle {
            id: ctaPill
            visible: card.focused
            width: parent.width
            height: 44 * card.unit
            radius: 22 * card.unit
            color: Tokens.accent
            TapHandler {
                onTapped: card.ctaClicked()
            }
            Row {
                anchors.centerIn: parent
                spacing: 9 * card.unit
                Glyph {
                    unit: card.unit
                    anchors.verticalCenter: parent.verticalCenter
                    button: PadGlyph.Accept
                    family: Device.family
                    lead: true
                    side: 22
                    leadLetterSize: 12
                    leadWeight: Font.Bold
                    leadFill: Tokens.overAccent
                    leadInk: Tokens.accent
                }
                Line {
                    id: ctaWords
                    unit: card.unit
                    anchors.verticalCenter: parent.verticalCenter
                    text: card.ctaText
                    color: Tokens.overAccent
                    size: 14
                    weight: Font.Bold
                }
            }
        }
    }
}
