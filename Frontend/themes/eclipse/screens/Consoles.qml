pragma ComponentBehavior: Bound
import QtQuick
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
            readonly property color biosBorder: Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.45)
            readonly property color biosFill: ink.isLight ? Qt.rgba(15 / 255, 81 / 255, 50 / 255, 0.10) : Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.14)
            readonly property color biosInk: ink.isLight ? "#0F5132" : "#5CE0B8"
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
                                        ConsolesMonolithCard {
                                            unit: root.px
                                            pixelScale: canvas.unit
                                            radius: root.radius
                                            useShaderEffects: root.useShaderEffects
                                            allShelfKey: root.allShelfKey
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
                                    ConsolesMonolithCard {
                                        unit: root.px
                                        pixelScale: canvas.unit
                                        radius: root.radius
                                        useShaderEffects: root.useShaderEffects
                                        allShelfKey: root.allShelfKey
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
                    ConsolesFooter {
                        id: consolesFooter
                        x: root.margin
                        y: 1110 * root.px
                        width: root.width - 2 * root.margin
                        unit: root.px
                        panelFill: root.panelFill
                        panelBorder: root.panelBorder
                        hasShownConsole: root.shown !== null
                        focusPosition: root.focusPosition
                        totalCards: root.totalCards
                        onOpenConsoleRequested: {
                            if (root.shown)
                                Actions.openConsole(root.shown.key)
                            else if (root.allShelfKey.length > 0)
                                Actions.openPlace(root.allShelfKey)
                        }
                        onOptionsRequested: root.invoked(root.optionsAction)
                        onSortRequested: root.invoked(root.sortAction)
                        onJumpSystemRequested: {
                            if (plates.count > 0) {
                                plates.currentIndex = Math.min(plates.count - 1, plates.currentIndex + 4)
                                plates.currentItem?.forceActiveFocus()
                            }
                        }
                    }
                }
            }
        }
    }
}
