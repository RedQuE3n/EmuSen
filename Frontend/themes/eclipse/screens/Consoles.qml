pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
import EmuSen.Theme
import "../parts"

// Eclipse 2.0 Console Selection: landscape backdrop, v2 filter chips, panoramic monolith shelf, and opaque footer pills.
ThemeScreen {
    id: screen
    objectName: "consolesScreen"
    role: ThemeScreen.Consoles
    focusItems: [
        root.listing.count > 0 ? plates : root.firstChip
    ]
    NormalizedCanvas {
        id: canvas
        objectName: "consolesCanvas"
        FocusScope {
            id: root
            objectName: "consoles"
            anchors.fill: parent
            focus: true
            readonly property real px: board.unit
            readonly property real margin: (root.width / root.height > 1.7 ? 86 : 96) * root.px
            readonly property real shelfTop: 180 * root.px
            readonly property real shelfHeight: 912 * root.px
            readonly property real unfocusedWidth: 312 * root.px
            readonly property real focusedWidth: 378 * root.px
            readonly property real plateGap: 22 * root.px
            readonly property real plateHeight: 828 * root.px
            readonly property real radius: 24 * root.px
            readonly property real cardTopUnfocused: (root.shelfHeight - root.plateHeight) / 2
            readonly property real cardTopFocused: root.cardTopUnfocused - 6 * root.px
            readonly property bool useShaderEffects: GraphicsInfo.api !== GraphicsInfo.Software
            property int show: 0
            property int order: 0
            readonly property var listing: Library.consolesV2By(root.show, root.order, [])
            readonly property bool showAllCard: root.show === 0 && root.listing.count > 0
            property string allShelfKey
            property string allShelfArt
            property Item shown: null
            property Item lastSlot: null
            property Item lastCard: null
            property Item firstChip: null
            property string sortAction
            property string optionsAction
            readonly property color focusedGlowColor: root.shown && root.shown.glow.length > 0 ? root.shown.glow : Tokens.coronaColor
            readonly property color panelFill: ink.isLight ? "#EBFFF8F3" : "#ED11131C"
            readonly property color panelBorder: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.16) : Qt.rgba(1, 1, 1, 0.10)
            readonly property color cardGround: ink.isLight ? "#FFFAF6" : "#0A0C16"
            readonly property color cardEdge: ink.isLight ? Tokens.border : Qt.rgba(1, 1, 1, 0.15)
            readonly property color biosBorder: Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.45)
            readonly property color biosFill: ink.isLight ? Qt.rgba(15 / 255, 81 / 255, 50 / 255, 0.10) : Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.14)
            readonly property color biosInk: ink.isLight ? "#0F5132" : "#5CE0B8"
            readonly property color warnBg: ink.isLight ? Qt.rgba(174 / 255, 35 / 255, 27 / 255, 0.12) : Qt.rgba(232 / 255, 120 / 255, 92 / 255, 0.20)
            readonly property color warnEdge: ink.isLight ? Qt.rgba(174 / 255, 35 / 255, 27 / 255, 0.42) : Qt.rgba(240 / 255, 150 / 255, 118 / 255, 0.50)
            readonly property color warnInk: ink.isLight ? "#AE231B" : "#F5A082"
            readonly property color tagBg: ink.isLight ? Qt.rgba(24 / 255, 16 / 255, 36 / 255, 0.72) : Qt.rgba(8 / 255, 10 / 255, 18 / 255, 0.74)
            readonly property color tagEdge: Qt.rgba(1, 1, 1, 0.22)
            readonly property color tagInk: "#F4F1EC"
            readonly property int totalCards: root.listing.count + (root.showAllCard ? 1 : 0)
            readonly property int focusPosition: root.totalCards === 0 ? 0 : (root.shown !== null ? plates.currentIndex + (root.showAllCard ? 2 : 1) : (root.showAllCard ? 1 : plates.currentIndex + 1))
            readonly property int openedIndex: {
                void sourceRows.count;
                for (let i = 0; i < sourceRows.count; i++) {
                    if (sourceRows.itemAt(i)?.key === Browse.section)
                        return i;
                }
                return 0;
            }
            signal invoked(string key)
            onInvoked: (key) => {
                if (key === root.sortAction)
                    root.order = (root.order + 1) % Words.consoleSortsV2.length
                else if (key === root.optionsAction) {
                    if (root.shown)
                        Actions.consoleOptions(root.shown.key)
                    else
                        Actions.random("")
                } else
                    Actions.act(key)
            }
            // Vector crescent mark scaled from the 24-unit Marks box.
            component CrescentMark: Item {
                id: crescent
                required property real side
                required property color ink
                width: crescent.side
                height: crescent.side
                Shape {
                    readonly property real box: 24
                    width: box
                    height: box
                    scale: crescent.side / box
                    transformOrigin: Item.TopLeft
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        fillColor: crescent.ink
                        strokeColor: "transparent"
                        fillRule: ShapePath.OddEvenFill
                        PathSvg { path: Marks.crescent }
                    }
                }
            }
            // Shared Pilot monolith card surface, full-card mask, top badge, and bottom vector stack.
            component MonolithCard: Item {
                id: card
                required property real unit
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
                readonly property real artH: Math.round(card.height * 0.62)
                readonly property size cardTexSize: Qt.size(Math.max(1, Math.min(4096, Math.ceil(card.width * canvas.unit * Screen.devicePixelRatio))), Math.max(1, Math.min(4096, Math.ceil(card.height * canvas.unit * Screen.devicePixelRatio))))
                readonly property color coreInk: card.missingBios ? root.warnInk : (card.isAllGames ? Tokens.accent : (ink.isLight ? Tokens.textStrong : Qt.rgba(card.glowInk.r * 0.55 + 0.45, card.glowInk.g * 0.55 + 0.45, card.glowInk.b * 0.55 + 0.45, 1)))
                readonly property color coreFill: card.missingBios ? root.warnBg : (card.isAllGames ? ink.glass : Qt.rgba(card.glowInk.r, card.glowInk.g, card.glowInk.b, ink.isLight ? 0.14 : 0.18))
                readonly property color coreStroke: card.missingBios ? root.warnEdge : (card.isAllGames ? root.cardEdge : Qt.rgba(card.glowInk.r, card.glowInk.g, card.glowInk.b, ink.isLight ? 0.42 : 0.48))
                anchors.fill: parent
                // Hidden rounded mask for flush 24px RHI corner clipping across art, shade, and bottom hue glow.
                Item {
                    id: cardMask
                    visible: false
                    width: card.width
                    height: card.height
                    layer.enabled: root.useShaderEffects
                    layer.smooth: true
                    layer.textureSize: card.cardTexSize
                    Rectangle {
                        anchors.fill: parent
                        radius: root.radius
                        color: "#FFFFFF"
                    }
                }
                Item {
                    id: cardBody
                    anchors.fill: parent
                    clip: true
                    layer.enabled: root.useShaderEffects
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
                        radius: root.radius
                        color: root.cardGround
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
                            unit: root.px
                            planet: -2
                            engine: card.engineName
                            libretro: card.libretro
                            side: 132
                            glowBlur: 40
                            glowSpread: 10
                            pixelScale: canvas.unit
                            x: (parent.width - width) / 2
                            y: (parent.height - height) / 2
                        }
                        Repeater {
                            model: card.isAllGames && card.artSource.length === 0 && root.allShelfKey.length > 0 ? Library.firstOf(root.allShelfKey, 4) : null
                            Image {
                                id: slice
                                required property int index
                                required property string cover
                                required property string hero
                                objectName: "allGamesArt." + slice.index
                                readonly property bool backdrop: true
                                x: 10 * root.px
                                y: 10 * root.px + slice.index * (card.artH - 10 * root.px) / 4
                                width: card.width - 20 * root.px
                                height: (card.artH - 10 * root.px) / 4 - 6 * root.px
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
                            height: 96 * root.px
                            gradient: Gradient {
                                GradientStop { position: 0.0; color: Qt.rgba(root.cardGround.r, root.cardGround.g, root.cardGround.b, 0) }
                                GradientStop { position: 1.0; color: root.cardGround }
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
                        y: parent.height - 380 * root.px
                        height: 460 * root.px
                        ShapePath {
                            strokeWidth: -1
                            fillGradient: RadialGradient {
                                centerX: hueGlow.width / 2
                                centerY: hueGlow.height - 80 * root.px
                                centerRadius: Math.min(card.width * 0.85, 320 * root.px)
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
                    radius: root.radius
                    color: "transparent"
                    border.width: (card.focused ? 2.5 : 1) * root.px
                    border.color: card.focused ? Tokens.accent : root.cardEdge
                }
                Item {
                    x: 20 * root.px
                    y: 20 * root.px
                    width: parent.width - 40 * root.px
                    height: 40 * root.px
                    PlanetSphere {
                        visible: !card.isAllGames
                        unit: root.px
                        planet: -2
                        engine: card.engineName
                        libretro: card.libretro
                        side: card.focused ? 40 : 32
                        pixelScale: canvas.unit
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    CrescentMark {
                        visible: card.isAllGames
                        side: (card.focused ? 36 : 30) * root.px
                        ink: Tokens.accent
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Rectangle {
                        visible: card.tagText.length > 0
                        x: parent.width - width
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(parent.width - 52 * root.px, tagWords.implicitWidth + 20 * root.px)
                        height: 26 * root.px
                        radius: 13 * root.px
                        color: root.tagBg
                        border.width: 1 * root.px
                        border.color: root.tagEdge
                        Line {
                            id: tagWords
                            unit: root.px
                            anchors.centerIn: parent
                            width: Math.min(implicitWidth, parent.width - 16 * root.px)
                            elide: Text.ElideRight
                            text: card.tagText
                            family: Tokens.faceCode
                            capitalization: Font.AllUppercase
                            color: root.tagInk
                            size: 11
                            weight: Font.Bold
                            spacing: 0.08 * 11
                        }
                    }
                }
                Line {
                    id: titleMeasure
                    visible: false
                    unit: root.px
                    width: card.width - 44 * root.px
                    wrapMode: Text.WordWrap
                    text: card.fullTitle
                    size: card.focused ? 31 : 25
                    weight: Font.Bold
                }
                Column {
                    x: 22 * root.px
                    y: parent.height - height - 22 * root.px
                    width: parent.width - 44 * root.px
                    spacing: 7 * root.px
                    Line {
                        id: eyebrowWords
                        unit: root.px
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
                        unit: root.px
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
                        height: 1 * root.px
                        color: root.cardEdge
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
                                    cut: root.cardGround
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
                        height: 44 * root.px
                        radius: 22 * root.px
                        color: Tokens.accent
                        TapHandler {
                            onTapped: card.ctaClicked()
                        }
                        Row {
                            anchors.centerIn: parent
                            spacing: 9 * root.px
                            Glyph {
                                unit: root.px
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
                                unit: root.px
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
            // Clickable bottom footer prompt supporting single or paired pad glyphs.
            component FooterPrompt: Row {
                id: prompt
                required property string label
                required property int button
                property int secondButton: -1
                property bool lead: false
                readonly property alias wordsItem: promptWords
                signal triggered()
                anchors.verticalCenter: parent.verticalCenter
                spacing: prompt.secondButton >= 0 ? 7 * root.px : 8 * root.px
                TapHandler {
                    onTapped: prompt.triggered()
                }
                Glyph {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.px
                    button: prompt.button
                    family: Device.family
                    lead: prompt.lead
                    leads: prompt.lead
                    side: prompt.lead ? 26 : 24
                    leadLetterSize: 13.5
                    letterSize: 13
                    leadWeight: Font.Bold
                    boxSide: 24
                    boxRadius: 6
                    boxPadding: 7
                    wordSize: 12
                    ring: Tokens.muted
                    ink: Tokens.text
                    leadFill: Tokens.accent
                    leadInk: Tokens.overAccent
                }
                Glyph {
                    visible: prompt.secondButton >= 0
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.px
                    button: prompt.secondButton >= 0 ? prompt.secondButton : PadGlyph.PageDown
                    family: Device.family
                    leads: false
                    boxSide: 24
                    boxRadius: 6
                    boxPadding: 7
                    wordSize: 12
                    ring: Tokens.muted
                    ink: Tokens.text
                }
                Line {
                    id: promptWords
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.px
                    text: prompt.label
                    color: prompt.lead ? Tokens.textStrong : Tokens.text
                    size: 15
                    weight: Font.Normal
                }
            }
            Board {
                id: board
                designHeight: canvas.designHeight
            }
            Ink {
                id: ink
            }
            // All listing rows instantiated offscreen so Browse.section resolves even offscreen.
            Item {
                visible: false
                Repeater {
                    id: sourceRows
                    model: root.listing
                    Item {
                        required property string key
                    }
                }
                Repeater {
                    id: shelvesWatch
                    model: Library.shelves
                    Item {
                        id: shelfRow
                        required property int index
                        required property string key
                        required property string art
                        Binding { when: shelfRow.index === 0; target: root; property: "allShelfKey"; value: shelfRow.key }
                        Binding { when: shelfRow.index === 0; target: root; property: "allShelfArt"; value: shelfRow.art }
                    }
                }
            }
            EclipseLandscape {
                id: backdrop
                objectName: "consolesBackdrop"
                anchors.fill: parent
                unit: root.px
                pixelScale: canvas.unit
                tone: Tokens.tone
                dimmed: true
                moonX: 1036
                moonY: 206
                moonR: 112
                accentColor: root.focusedGlowColor
            }
            Frame {
                id: frame
                anchors.fill: parent
                surfaceDrawn: false
                helpShown: false
                padFamily: Device.family
                focus: true
                controller.navigationShown: false
                help: Help.entries(Help.Console, { group: true, triggers: true, options: true })
                Connections {
                    target: frame.controller
                    function onBackDeclined() { Actions.back() }
                    function onActionInvoked(key) { root.invoked(key) }
                }
                Repeater {
                    model: frame.help
                    Item {
                        id: declared
                        required property int button
                        required property string action
                        Binding { when: declared.button === PadGlyph.Search; target: root; property: "sortAction"; value: declared.action }
                        Binding { when: declared.button === PadGlyph.Screensaver; target: root; property: "optionsAction"; value: declared.action }
                    }
                }
                Item {
                    x: -frame.safeX
                    y: -frame.safeY
                    width: root.width
                    height: root.height
                    // Header.
                    Brand {
                        id: brand
                        objectName: "consolesBrand"
                        unit: root.px
                        x: root.margin
                        y: 62 * root.px - height / 2
                    }
                    Nav {
                        id: nav
                        unit: root.px
                        controller: frame.controller
                        showHint: false
                        x: brand.x + brand.width + 52 * root.px
                        y: 62 * root.px - height / 2
                    }
                    Status {
                        id: status
                        objectName: "consolesStatus"
                        unit: root.px
                        controller: frame.controller
                        searchable: true
                        glassColor: ink.glass
                        pixelScale: canvas.unit
                        battery: true
                        below: chipRow.itemAt(root.show) ?? root.firstChip
                        x: root.width - root.margin - width
                        y: 62 * root.px - height / 2
                    }
                    // Utility bar: v2 filter chips and sort pill at left, BIOS boot button and focused console at right.
                    Item {
                        id: utilityBar
                        objectName: "consolesUtilityBar"
                        x: root.margin
                        y: 118 * root.px
                        width: root.width - 2 * root.margin
                        height: 44 * root.px
                        Row {
                            id: chips
                            objectName: "chips"
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10 * root.px
                            Repeater {
                                id: chipRow
                                model: Words.consoleShowsV2
                                onItemAdded: (index, item) => root.firstChip = index === 0 ? item : root.firstChip
                                Walkable {
                                    id: chip
                                    required property int index
                                    required property string modelData
                                    readonly property bool pressed: chip.index === root.show
                                    controller: frame.controller
                                    objectName: "chip." + chip.index
                                    focus: root.listing.count === 0 && chip.pressed
                                    Accessible.name: chipWords.text
                                    width: chipInner.implicitWidth + 28 * root.px
                                    height: 38 * root.px
                                    KeyNavigation.left: chip.index > 0 ? chipRow.itemAt(chip.index - 1) : null
                                    KeyNavigation.right: chip.index + 1 < chipRow.count ? chipRow.itemAt(chip.index + 1) : sortEntry
                                    KeyNavigation.up: status.search
                                    Keys.onDownPressed: if (plates.visible) plates.forceActiveFocus()
                                    onActivated: root.show = chip.index
                                    Rectangle {
                                        objectName: "chipFill." + chip.index
                                        anchors.fill: parent
                                        radius: height / 2
                                        color: chip.pressed ? Tokens.accent : ink.glass
                                        border.width: chip.pressed ? 0 : 1 * root.px
                                        border.color: ink.chipLine
                                    }
                                    Row {
                                        id: chipInner
                                        anchors.centerIn: parent
                                        spacing: 7 * root.px
                                        Line {
                                            id: chipWords
                                            objectName: "chipWords." + chip.index
                                            unit: root.px
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: chip.modelData
                                            color: chip.pressed ? Tokens.overAccent : Tokens.text
                                            size: 13.5
                                            weight: chip.pressed ? Font.DemiBold : Font.Normal
                                        }
                                        Line {
                                            id: chipCount
                                            objectName: "chipCount." + chip.index
                                            unit: root.px
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: Words.count(Library.consolesV2By(chip.index, 0, []).count)
                                            family: Tokens.faceCode
                                            color: chip.pressed ? Tokens.overAccent : Tokens.text
                                            opacity: 0.72
                                            size: 11.5
                                            weight: Font.Bold
                                        }
                                    }
                                    FocusRing { anchors.fill: parent; radius: height / 2; visible: chip.activeFocus }
                                }
                            }
                            Walkable {
                                id: sortEntry
                                objectName: "sort"
                                controller: frame.controller
                                Accessible.name: sortWords.text
                                height: 38 * root.px
                                width: sortRow.implicitWidth + 26 * root.px
                                KeyNavigation.left: chipRow.itemAt(chipRow.count - 1)
                                KeyNavigation.right: startBiosBtn.visible ? startBiosBtn : null
                                KeyNavigation.up: status.search
                                Keys.onDownPressed: if (plates.visible) plates.forceActiveFocus()
                                onActivated: root.invoked(root.sortAction)
                                Rectangle { anchors.fill: parent; radius: height / 2; color: ink.glass; border.width: 1 * root.px; border.color: ink.chipLine }
                                Row {
                                    id: sortRow
                                    anchors.centerIn: parent
                                    spacing: 7 * root.px
                                    Glyph { id: sortGlyph; objectName: "sortGlyph"; unit: root.px; anchors.verticalCenter: parent.verticalCenter; button: PadGlyph.Search; side: 22; letterSize: 11; ink: Tokens.muted }
                                    Line { unit: root.px; anchors.verticalCenter: parent.verticalCenter; text: Words.consolesSortPrefix; color: Tokens.muted; size: 13.5 }
                                    Line { id: sortWords; objectName: "sortWords"; unit: root.px; anchors.verticalCenter: parent.verticalCenter; text: Words.consoleSortsV2[root.order]; color: Tokens.textStrong; size: 13.5; weight: Font.Bold }
                                }
                                FocusRing { anchors.fill: parent; radius: height / 2; visible: sortEntry.activeFocus }
                            }
                        }
                        Row {
                            x: parent.width - width
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10 * root.px
                            Walkable {
                                id: startBiosBtn
                                objectName: "startBiosBtn"
                                visible: plates.visible && root.shown !== null && root.shown.startsEmpty
                                controller: frame.controller
                                Accessible.name: Words.consolesStartBios
                                width: biosWords.implicitWidth + 28 * root.px
                                height: 38 * root.px
                                KeyNavigation.left: sortEntry
                                KeyNavigation.up: status.search
                                Keys.onDownPressed: if (plates.visible) plates.forceActiveFocus()
                                onActivated: if (root.shown) Actions.startConsole(root.shown.key)
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 19 * root.px
                                    color: root.biosFill
                                    border.width: 1 * root.px
                                    border.color: root.biosBorder
                                }
                                Line {
                                    id: biosWords
                                    objectName: "startBiosWords"
                                    unit: root.px
                                    anchors.centerIn: parent
                                    text: Words.consolesStartBios
                                    color: root.biosInk
                                    size: 13
                                    weight: Font.DemiBold
                                }
                                FocusRing { anchors.fill: parent; radius: 19 * root.px; visible: startBiosBtn.activeFocus }
                            }
                            Rectangle {
                                id: focusPill
                                objectName: "consoleFocus"
                                visible: plates.visible
                                width: focusRow.implicitWidth + 28 * root.px
                                height: 38 * root.px
                                radius: 19 * root.px
                                color: ink.glass
                                border.width: 1 * root.px
                                border.color: ink.chipLine
                                Row {
                                    id: focusRow
                                    anchors.centerIn: parent
                                    spacing: 9 * root.px
                                    PlanetSphere {
                                        visible: root.shown !== null
                                        unit: root.px
                                        planet: -2
                                        engine: root.shown ? root.shown.engineName : ""
                                        libretro: root.shown ? root.shown.libretro : false
                                        side: 18
                                        pixelScale: canvas.unit
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                    CrescentMark {
                                        visible: root.shown === null
                                        side: 18 * root.px
                                        ink: Tokens.accent
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                    Line {
                                        objectName: "consoleFocusName"
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.shown ? root.shown.name : Words.desktopAllGamesLabel
                                        color: Tokens.textStrong
                                        size: 13.5
                                        weight: Font.DemiBold
                                    }
                                    Line {
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: Words.games(root.shown ? root.shown.count : Library.gameCount)
                                        family: Tokens.faceCode
                                        color: Tokens.muted
                                        size: 12
                                    }
                                }
                            }
                        }
                    }
                    // Panoramic monolith shelf: All Games first, then one monolith card per console.
                    EdgeFade {
                        id: shelf
                        objectName: "consolesShelf"
                        x: root.margin
                        y: root.shelfTop
                        width: root.width - 2 * root.margin
                        height: root.shelfHeight
                        length: 56 * root.px
                        pixelScale: canvas.unit
                        fadeLeft: plates.fadeLeft
                        fadeRight: plates.fadeRight
                        ListView {
                            id: plates
                            objectName: "plates"
                            // The edges faded, declared on the scroller, where the fit audit reads them.
                            readonly property bool fadeLeft: !plates.atXBeginning
                            readonly property bool fadeRight: !plates.atXEnd
                            anchors.fill: parent
                            visible: root.listing.count > 0
                            focus: root.listing.count > 0
                            model: root.listing
                            currentIndex: root.openedIndex
                            orientation: ListView.Horizontal
                            spacing: root.plateGap
                            clip: true
                            keyNavigationEnabled: false
                            keyNavigationWraps: false
                            boundsBehavior: Flickable.StopAtBounds
                            highlightFollowsCurrentItem: true
                            highlightRangeMode: ListView.ApplyRange
                            preferredHighlightBegin: Math.min(2 * (root.unfocusedWidth + root.plateGap), Math.max(0, plates.width - 2 * root.focusedWidth))
                            preferredHighlightEnd: Math.max(plates.preferredHighlightBegin, plates.width - root.focusedWidth - root.plateGap)
                            highlightMoveDuration: Tokens.reducedMotion ? 0 : 160
                            header: root.showAllCard ? allGamesCard : null
                            onWidthChanged: {
                                if (!root.lastSlot || !root.lastCard || !root.lastCard.activeFocus)
                                    return
                                if (root.lastSlot.x + root.lastSlot.width - plates.contentX > plates.width)
                                    plates.contentX = root.lastSlot.x + root.lastSlot.width - plates.width
                                else if (root.lastSlot.x < plates.contentX)
                                    plates.contentX = root.lastSlot.x
                            }
                            WheelHandler {
                                orientation: Qt.Vertical
                                onWheel: (event) => plates.contentX = Math.max(plates.originX, Math.min(plates.originX + plates.contentWidth - plates.width, plates.contentX - event.angleDelta.y / 120 * (root.unfocusedWidth + root.plateGap)))
                            }
                            Keys.onLeftPressed: {
                                if (plates.headerItem?.activeFocus)
                                    return
                                if (plates.currentIndex > 0)
                                    plates.decrementCurrentIndex()
                                else if (plates.headerItem)
                                    plates.headerItem.forceActiveFocus()
                            }
                            Keys.onRightPressed: {
                                if (plates.headerItem?.activeFocus) {
                                    plates.positionViewAtIndex(plates.currentIndex, ListView.Contain)
                                    plates.currentItem?.forceActiveFocus()
                                } else if (plates.currentIndex + 1 < plates.count) {
                                    plates.incrementCurrentIndex()
                                }
                            }
                            Keys.onUpPressed: (chipRow.itemAt(root.show) ?? root.firstChip)?.forceActiveFocus()
                            Keys.onDownPressed: {}
                            Keys.onPressed: (event) => {
                                if (event.key !== Qt.Key_Home && event.key !== Qt.Key_End)
                                    return
                                event.accepted = true
                                if (plates.headerItem?.activeFocus && event.key === Qt.Key_Home)
                                    return
                                plates.currentIndex = Math.max(0, Math.min(plates.count - 1, plates.currentIndex + (event.key === Qt.Key_Home ? -4 : 4)))
                                plates.currentItem?.forceActiveFocus()
                            }
                            Component {
                                id: allGamesCard
                                FocusScope {
                                    id: allSlot
                                    width: allCard.width + root.plateGap
                                    height: plates.height
                                    onWidthChanged: if (allCard.activeFocus) plates.positionViewAtBeginning()
                                    Walkable {
                                        id: allCard
                                        objectName: "allGamesPlate"
                                        controller: frame.controller
                                        focus: true
                                        x: 0
                                        y: allCard.activeFocus ? root.cardTopFocused : root.cardTopUnfocused
                                        width: allCard.activeFocus ? root.focusedWidth : root.unfocusedWidth
                                        height: root.plateHeight
                                        Accessible.name: Words.desktopAllGamesLabel
                                        Behavior on width { enabled: !Tokens.reducedMotion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                                        Behavior on y { enabled: !Tokens.reducedMotion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                                        onActiveFocusChanged: {
                                            if (!allCard.activeFocus)
                                                return
                                            root.shown = null
                                            root.lastSlot = allSlot
                                            root.lastCard = allCard
                                            plates.positionViewAtBeginning()
                                        }
                                        onActivated: Actions.openPlace(root.allShelfKey)
                                        MonolithCard {
                                            unit: root.px
                                            focused: allCard.activeFocus
                                            isAllGames: true
                                            fillItem.objectName: "allGamesFill"
                                            artItem.objectName: "allGamesSliceArt"
                                            hueItem.objectName: "allGamesHue"
                                            markItem.objectName: "allGamesMark"
                                            tagItem.objectName: "allGamesTag"
                                            eyebrowItem.objectName: "allGamesEyebrow"
                                            titleItem.objectName: "allGamesName"
                                            coreItem.objectName: "allCores"
                                            coreWordsItem.objectName: "allCoresWords"
                                            coreSymbolItem.objectName: "allCoreSymbol"
                                            lineItem.objectName: "allGamesLine"
                                            ctaItem.objectName: "allGamesCta"
                                            ctaWordsItem.objectName: "allGamesCtaWords"
                                            artSource: root.allShelfArt
                                            glowInk: Tokens.coronaColor
                                            engineName: ""
                                            libretro: false
                                            missingBios: false
                                            tagText: Words.consolesSystemsTag(sourceRows.count)
                                            eyebrowText: Words.consolesAllEyebrow
                                            fullTitle: Words.desktopAllGamesLabel
                                            shortTitle: Words.desktopAllGamesLabel
                                            coreText: Words.consolesAllCores(Library.nativeCoreCount, Library.libretroCoreCount)
                                            countLine: Words.games(Library.gameCount)
                                            emptyCount: Library.gameCount === 0
                                            ctaText: Words.consolesBrowseCta(Library.gameCount)
                                            onCtaClicked: Actions.openPlace(root.allShelfKey)
                                        }
                                    }
                                }
                            }
                            delegate: FocusScope {
                                id: plateSlot
                                required property int index
                                required property string key
                                required property string name
                                required property string displayName
                                required property string shortName
                                required property string maker
                                required property int year
                                required property int count
                                required property int played
                                required property string glow
                                required property string engineName
                                required property string engineKind
                                required property bool libretro
                                required property string screen
                                required property bool startsEmpty
                                required property bool missingBios
                                required property string art
                                required property int group
                                required property int groupIndex
                                required property int groupSize
                                readonly property color glowInk: plateSlot.glow.length > 0 ? plateSlot.glow : Tokens.coronaColor
                                width: plate.width
                                height: plates.height
                                onWidthChanged: {
                                    if (!plate.activeFocus)
                                        return
                                    if (plateSlot.x + plateSlot.width - plates.contentX > plates.width)
                                        plates.contentX = plateSlot.x + plateSlot.width - plates.width
                                    else if (plateSlot.x < plates.contentX)
                                        plates.contentX = plateSlot.x
                                }
                                Walkable {
                                    id: plate
                                    controller: frame.controller
                                    objectName: "plate." + plateSlot.index
                                    Accessible.name: plateSlot.displayName
                                    focus: true
                                    x: 0
                                    y: plate.activeFocus ? root.cardTopFocused : root.cardTopUnfocused
                                    width: plate.activeFocus ? root.focusedWidth : root.unfocusedWidth
                                    height: root.plateHeight
                                    Behavior on width { enabled: !Tokens.reducedMotion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                                    Behavior on y { enabled: !Tokens.reducedMotion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                                    onActiveFocusChanged: {
                                        if (!plate.activeFocus)
                                            return
                                        if (plates.currentIndex !== plateSlot.index)
                                            plates.currentIndex = plateSlot.index
                                        root.shown = plateSlot
                                        root.lastSlot = plateSlot
                                        root.lastCard = plate
                                        Actions.focus(plateSlot.key)
                                    }
                                    onActivated: Actions.openConsole(plateSlot.key)
                                    MonolithCard {
                                        unit: root.px
                                        focused: plate.activeFocus
                                        isAllGames: false
                                        fillItem.objectName: "plateFill." + plateSlot.index
                                        artItem.objectName: "plateArt." + plateSlot.index
                                        hueItem.objectName: "plateHue." + plateSlot.index
                                        markItem.objectName: "plateMark." + plateSlot.index
                                        tagItem.objectName: "plateMaker." + plateSlot.index
                                        eyebrowItem.objectName: "plateEyebrow." + plateSlot.index
                                        titleItem.objectName: "plateName." + plateSlot.index
                                        coreItem.objectName: "plateCore." + plateSlot.index
                                        coreWordsItem.objectName: "plateCoreWords." + plateSlot.index
                                        coreSymbolItem.objectName: "plateCoreSymbol." + plateSlot.index
                                        lineItem.objectName: "plateLine." + plateSlot.index
                                        ctaItem.objectName: "plateCta." + plateSlot.index
                                        ctaWordsItem.objectName: "plateCtaWords." + plateSlot.index
                                        artSource: plateSlot.art
                                        glowInk: plateSlot.glowInk
                                        engineName: plateSlot.engineName
                                        libretro: plateSlot.libretro
                                        missingBios: plateSlot.missingBios
                                        tagText: Words.line([plateSlot.maker, plateSlot.year > 0 ? String(plateSlot.year) : ""])
                                        eyebrowText: Words.consolesEyebrow(plateSlot.shortName, plateSlot.startsEmpty, plateSlot.screen)
                                        fullTitle: plateSlot.displayName
                                        shortTitle: plateSlot.name
                                        coreText: plateSlot.engineName
                                        countLine: plateSlot.count > 0 ? Words.games(plateSlot.count) : Words.noGamesLine
                                        emptyCount: plateSlot.count === 0
                                        ctaText: Words.consolesBrowseCta(plateSlot.count)
                                        onCtaClicked: Actions.openConsole(plateSlot.key)
                                    }
                                }
                            }
                        }
                    }
                    FocusRing {
                        objectName: "plateRing"
                        visible: plates.visible && root.lastSlot !== null && root.lastCard !== null && root.lastCard.activeFocus
                        x: shelf.x + (root.lastSlot ? root.lastSlot.x : 0) - plates.contentX
                        y: shelf.y + (root.lastCard ? root.lastCard.y : root.cardTopFocused) - plates.contentY
                        width: root.lastCard ? root.lastCard.width : root.focusedWidth
                        height: root.plateHeight
                        radius: root.radius
                        gap: 4 * root.px
                        thickness: 2.5 * root.px
                        glowColor: Qt.rgba(root.focusedGlowColor.r, root.focusedGlowColor.g, root.focusedGlowColor.b, 0.52)
                        glowBlur: 40 * root.px
                        glowSpread: 8 * root.px
                        bandRadius: root.radius + 6 * root.px
                        pixelScale: canvas.unit
                    }
                    // Empty state when no console matches the chip.
                    Column {
                        objectName: "noConsoles"
                        visible: root.listing.count === 0
                        x: root.margin
                        y: root.shelfTop + 40 * root.px
                        width: 820 * root.px
                        spacing: 14 * root.px
                        Line {
                            objectName: "noConsolesWords"
                            unit: root.px
                            width: parent.width
                            wrapMode: Text.WordWrap
                            text: root.show === 0 ? Words.noConsoles : Words.noGames
                            color: Tokens.textStrong
                            size: 46
                            weight: Font.DemiBold
                        }
                        Line {
                            objectName: "noConsolesAbout"
                            unit: root.px
                            width: parent.width
                            visible: root.show === 0
                            wrapMode: Text.WordWrap
                            text: Words.addFolder
                            color: ink.emptyAbout
                            size: 20
                        }
                    }
                    // Opaque bottom footer: left 5-prompt help pill and right scrub-dot telemetry pill.
                    Item {
                        id: consolesFooter
                        objectName: "consolesFooter"
                        x: root.margin
                        y: 1110 * root.px
                        width: root.width - 2 * root.margin
                        height: 46 * root.px
                        Rectangle {
                            id: consolesHelp
                            objectName: "consolesHelp"
                            x: 0
                            anchors.verticalCenter: parent.verticalCenter
                            width: consolesHelpRow.implicitWidth + 36 * root.px
                            height: 46 * root.px
                            radius: 23 * root.px
                            color: root.panelFill
                            border.width: 1 * root.px
                            border.color: root.panelBorder
                            Row {
                                id: consolesHelpRow
                                x: 18 * root.px
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 20 * root.px
                                FooterPrompt {
                                    objectName: "help-OpenConsole"
                                    wordsItem.objectName: "helpWords-OpenConsole"
                                    button: PadGlyph.Accept
                                    lead: true
                                    label: Words.consolesOpenConsole
                                    onTriggered: {
                                        if (root.shown)
                                            Actions.openConsole(root.shown.key)
                                        else if (root.allShelfKey.length > 0)
                                            Actions.openPlace(root.allShelfKey)
                                    }
                                }
                                FooterPrompt {
                                    objectName: "help-Options"
                                    wordsItem.objectName: "helpWords-Options"
                                    button: PadGlyph.Screensaver
                                    label: root.shown !== null ? Words.consolesConsoleSettings : Words.consolesRandomGame
                                    onTriggered: root.invoked(root.optionsAction)
                                }
                                FooterPrompt {
                                    objectName: "help-Sort"
                                    wordsItem.objectName: "helpWords-Sort"
                                    button: PadGlyph.Search
                                    label: Words.consolesSortConsoles
                                    onTriggered: root.invoked(root.sortAction)
                                }
                                FooterPrompt {
                                    objectName: "help-JumpSystem"
                                    wordsItem.objectName: "helpWords-JumpSystem"
                                    button: PadGlyph.First
                                    secondButton: PadGlyph.Last
                                    label: Words.consolesJumpSystem
                                    onTriggered: {
                                        if (plates.count > 0) {
                                            plates.currentIndex = Math.min(plates.count - 1, plates.currentIndex + 4)
                                            plates.currentItem?.forceActiveFocus()
                                        }
                                    }
                                }
                                FooterPrompt {
                                    objectName: "help-SwitchTab"
                                    wordsItem.objectName: "helpWords-SwitchTab"
                                    button: PadGlyph.PageUp
                                    secondButton: PadGlyph.PageDown
                                    label: Words.homeSwitchTab
                                    onTriggered: Actions.stepSection(1)
                                }
                            }
                        }
                        Rectangle {
                            id: consolesSummaryPill
                            objectName: "consolesSummaryPill"
                            x: parent.width - width
                            anchors.verticalCenter: parent.verticalCenter
                            width: summaryRow.implicitWidth + 32 * root.px
                            height: 46 * root.px
                            radius: 23 * root.px
                            color: root.panelFill
                            border.width: 1 * root.px
                            border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.24)
                            Row {
                                id: summaryRow
                                anchors.centerIn: parent
                                spacing: 14 * root.px
                                Row {
                                    id: scrubDots
                                    objectName: "consolesScrubDots"
                                    visible: root.totalCards > 0
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: 6 * root.px
                                    spacing: 5 * root.px
                                    readonly property int dotCount: Math.min(10, root.totalCards)
                                    readonly property int activeDot: root.totalCards <= 1 ? 0 : Math.min(scrubDots.dotCount - 1, Math.round((root.focusPosition - 1) * (scrubDots.dotCount - 1) / Math.max(1, root.totalCards - 1)))
                                    Repeater {
                                        model: scrubDots.dotCount
                                        Rectangle {
                                            required property int index
                                            readonly property bool current: index === scrubDots.activeDot
                                            width: (current ? 18 : 6) * root.px
                                            height: 6 * root.px
                                            radius: 3 * root.px
                                            color: current ? Tokens.accent : Qt.rgba(Tokens.muted.r, Tokens.muted.g, Tokens.muted.b, 0.38)
                                            Behavior on width { enabled: !Tokens.reducedMotion; NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                                        }
                                    }
                                }
                                Line {
                                    id: consolePlace
                                    objectName: "consolePlace"
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: Words.consolesScrubTelemetry(root.focusPosition, root.totalCards, Library.gameCount)
                                    family: Tokens.faceCode
                                    color: Tokens.muted
                                    size: 13
                                    weight: Font.Normal
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
