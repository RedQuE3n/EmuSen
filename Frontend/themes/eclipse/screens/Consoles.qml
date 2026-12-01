pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme
import "../parts"

// Eclipse 2.0 Console Selection: landscape backdrop, filter chips, and a panoramic shelf of monolith cards led by All Games.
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
            readonly property real margin: 88 * root.px
            readonly property real shelfTop: 176 * root.px
            readonly property real plateGap: 22 * root.px
            readonly property real plateWidth: 320 * root.px
            readonly property real plateHeight: 884 * root.px
            readonly property real artHeight: Math.round(root.plateHeight * 0.62)
            readonly property real radius: 24 * root.px
            property int show: 0
            property int order: 0
            readonly property var listing: Library.consolesBy(root.show, root.order, [])
            readonly property bool showAllCard: root.show === 0 && root.listing.count > 0
            property string allShelfKey
            property string allShelfArt
            property Item shown: null
            property Item lastPlate: null
            property Item firstChip: null
            property string sortAction
            property string optionsAction
            readonly property color focusedGlowColor: root.shown && root.shown.glow.length > 0 ? root.shown.glow : Tokens.coronaColor
            readonly property color cardGround: ink.isLight ? Qt.rgba(1, 250 / 255, 246 / 255, 0.96) : Qt.rgba(12 / 255, 15 / 255, 28 / 255, 0.94)
            readonly property color cardClear: Qt.rgba(root.cardGround.r, root.cardGround.g, root.cardGround.b, 0)
            readonly property color cardEdge: ink.isLight ? Tokens.border : Qt.rgba(1, 1, 1, 0.15)
            readonly property color successInk: "#45C49E"
            readonly property color successBg: Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.16)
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
                    root.order = (root.order + 1) % Words.consoleSorts.length
                else if (key === root.optionsAction)
                    Actions.consoleOptions(root.shown?.key ?? "")
                else
                    Actions.act(key)
            }
            Board {
                id: board
                designHeight: canvas.designHeight
            }
            Ink {
                id: ink
            }
            // The listing's keys, every row instantiated, so the console last opened is found off screen too.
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
                    // Sub-header: filter chips and the sort pill at the left, the focused console at the right.
                    Item {
                        id: utilityBar
                        objectName: "consolesUtilityBar"
                        x: root.margin
                        y: 126 * root.px - height / 2
                        width: root.width - 2 * root.margin
                        height: 44 * root.px
                        Row {
                            id: chips
                            objectName: "chips"
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10 * root.px
                            Repeater {
                                id: chipRow
                                model: Words.consoleShows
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
                                    width: chipWords.implicitWidth + 28 * root.px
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
                                    Line {
                                        id: chipWords
                                        objectName: "chipWords." + chip.index
                                        unit: root.px
                                        anchors.centerIn: parent
                                        text: Words.line([chip.modelData, Words.count(Library.consolesBy(chip.index, 0, []).count)])
                                        color: chip.pressed ? Tokens.overAccent : Tokens.text
                                        size: 14
                                        weight: chip.pressed ? Font.DemiBold : Font.Normal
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
                                width: sortRow.implicitWidth + 24 * root.px
                                KeyNavigation.left: chipRow.itemAt(chipRow.count - 1)
                                KeyNavigation.up: status.search
                                Keys.onDownPressed: if (plates.visible) plates.forceActiveFocus()
                                onActivated: root.invoked(root.sortAction)
                                Rectangle { anchors.fill: parent; radius: height / 2; color: ink.glass; border.width: 1 * root.px; border.color: ink.chipLine }
                                Row {
                                    id: sortRow
                                    anchors.centerIn: parent
                                    spacing: 8 * root.px
                                    Glyph { id: sortGlyph; objectName: "sortGlyph"; unit: root.px; anchors.verticalCenter: parent.verticalCenter; button: PadGlyph.Search; side: 22; letterSize: 12; ink: Tokens.muted }
                                    Line { id: sortWords; objectName: "sortWords"; unit: root.px; anchors.verticalCenter: parent.verticalCenter; text: Words.consoleSorts[root.order]; color: Tokens.text; size: 14 }
                                }
                                FocusRing { anchors.fill: parent; radius: height / 2; visible: sortEntry.activeFocus }
                            }
                        }
                        Rectangle {
                            id: focusPill
                            objectName: "consoleFocus"
                            visible: plates.visible
                            x: parent.width - width
                            anchors.verticalCenter: parent.verticalCenter
                            width: focusRow.implicitWidth + 28 * root.px
                            height: 38 * root.px
                            radius: height / 2
                            color: ink.glass
                            border.width: 1 * root.px
                            border.color: ink.chipLine
                            Row {
                                id: focusRow
                                anchors.centerIn: parent
                                spacing: 9 * root.px
                                PlanetSphere {
                                    unit: root.px
                                    planet: -2
                                    engine: root.shown ? root.shown.engineName : ""
                                    libretro: root.shown ? root.shown.libretro : false
                                    side: 16
                                    pixelScale: canvas.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                }
                                Line {
                                    objectName: "consoleFocusName"
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: root.shown ? root.shown.name : Words.desktopAllGamesLabel
                                    color: Tokens.textStrong
                                    size: 14
                                    weight: Font.DemiBold
                                }
                                Line {
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: Words.games(root.shown ? root.shown.count : Library.gameCount)
                                    color: Tokens.muted
                                    size: 13
                                }
                            }
                        }
                    }
                    // Panoramic shelf: All Games first, then one monolith card per console.
                    EdgeFade {
                        id: shelf
                        objectName: "consolesShelf"
                        x: root.margin
                        y: root.shelfTop
                        width: root.width - 2 * root.margin
                        height: root.plateHeight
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
                            preferredHighlightBegin: Math.min(2 * (root.plateWidth + root.plateGap), Math.max(0, plates.width - 2 * root.plateWidth))
                            preferredHighlightEnd: Math.max(plates.preferredHighlightBegin, plates.width - root.plateWidth - root.plateGap)
                            highlightMoveDuration: Tokens.reducedMotion ? 0 : 160
                            header: root.showAllCard ? allGamesCard : null
                            WheelHandler {
                                orientation: Qt.Vertical
                                onWheel: (event) => plates.contentX = Math.max(plates.originX, Math.min(plates.originX + plates.contentWidth - plates.width, plates.contentX - event.angleDelta.y / 120 * (root.plateWidth + root.plateGap)))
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
                                    width: root.plateWidth + root.plateGap
                                    height: plates.height
                                    Walkable {
                                        id: allCard
                                        objectName: "allGamesPlate"
                                        controller: frame.controller
                                        focus: true
                                        width: root.plateWidth
                                        height: plates.height
                                        Accessible.name: Words.desktopAllGamesLabel
                                        onActiveFocusChanged: {
                                            if (!allCard.activeFocus)
                                                return
                                            root.shown = null
                                            root.lastPlate = allSlot
                                            plates.positionViewAtBeginning()
                                        }
                                        onActivated: Actions.openPlace(root.allShelfKey)
                                        Rectangle {
                                            objectName: "allGamesFill"
                                            anchors.fill: parent
                                            radius: root.radius
                                            color: root.cardGround
                                            border.width: 1 * root.px
                                            border.color: root.cardEdge
                                        }
                                        RoundPicture {
                                            id: allGamesSliceArt
                                            objectName: "allGamesSliceArt"
                                            visible: root.allShelfArt.length > 0
                                            readonly property bool backdrop: true
                                            x: 0
                                            y: 0
                                            width: allCard.width
                                            height: root.artHeight
                                            radius: root.radius
                                            crop: true
                                            pixelScale: canvas.unit
                                            source: root.allShelfArt
                                        }
                                        Repeater {
                                            model: root.allShelfArt.length === 0 && root.allShelfKey.length > 0 ? Library.firstOf(root.allShelfKey, 4) : null
                                            RoundPicture {
                                                id: slice
                                                required property int index
                                                required property string cover
                                                required property string hero
                                                objectName: "allGamesArt." + slice.index
                                                readonly property bool backdrop: true
                                                x: 10 * root.px
                                                y: 10 * root.px + slice.index * (root.artHeight - 10 * root.px) / 4
                                                width: allCard.width - 20 * root.px
                                                height: (root.artHeight - 10 * root.px) / 4 - 6 * root.px
                                                radius: 12 * root.px
                                                crop: true
                                                pixelScale: canvas.unit
                                                source: slice.hero.length > 0 ? slice.hero : slice.cover
                                            }
                                        }
                                        Rectangle {
                                            x: 0
                                            y: root.artHeight * 0.4
                                            width: allCard.width
                                            height: root.artHeight * 0.6 + 2 * root.px
                                            gradient: Gradient {
                                                GradientStop { position: 0.0; color: root.cardClear }
                                                GradientStop { position: 1.0; color: root.cardGround }
                                            }
                                        }
                                        Rectangle {
                                            x: 1 * root.px
                                            y: root.artHeight
                                            width: allCard.width - 2 * root.px
                                            height: allCard.height - root.artHeight - root.radius
                                            gradient: Gradient {
                                                GradientStop { position: 0.0; color: "transparent" }
                                                GradientStop { position: 1.0; color: Qt.rgba(Tokens.coronaColor.r, Tokens.coronaColor.g, Tokens.coronaColor.b, allCard.activeFocus ? 0.22 : 0.12) }
                                            }
                                        }
                                        Column {
                                            x: 24 * root.px
                                            y: allCard.height - height - 26 * root.px
                                            width: allCard.width - 48 * root.px
                                            spacing: 10 * root.px
                                            PlanetSphere {
                                                unit: root.px
                                                planet: -2
                                                side: 30
                                                pixelScale: canvas.unit
                                            }
                                            Line {
                                                objectName: "allGamesName"
                                                unit: root.px
                                                width: parent.width
                                                wrapMode: Text.WordWrap
                                                maximumLineCount: 2
                                                text: Words.desktopAllGamesLabel
                                                color: Tokens.textStrong
                                                size: allCard.activeFocus ? 32 : 28
                                                weight: Font.Bold
                                            }
                                            Rectangle {
                                                width: parent.width
                                                height: 1 * root.px
                                                color: root.cardEdge
                                            }
                                            Item {
                                                width: parent.width
                                                height: Math.max(allCores.height, allLine.height)
                                                Rectangle {
                                                    id: allCores
                                                    objectName: "allCores"
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    width: allCoresWords.implicitWidth + 20 * root.px
                                                    height: 26 * root.px
                                                    radius: height / 2
                                                    color: ink.glass
                                                    border.width: 1 * root.px
                                                    border.color: root.cardEdge
                                                    Line {
                                                        id: allCoresWords
                                                        unit: root.px
                                                        anchors.centerIn: parent
                                                        text: Words.line([Words.desktopConsolesHeading, Words.count(sourceRows.count)])
                                                        color: Tokens.accent
                                                        size: 12
                                                        weight: Font.Bold
                                                    }
                                                }
                                                Line {
                                                    id: allLine
                                                    objectName: "allGamesLine"
                                                    unit: root.px
                                                    x: parent.width - width
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: Words.games(Library.gameCount)
                                                    color: allCard.activeFocus ? Tokens.accent : Tokens.text
                                                    size: 15
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            delegate: Walkable {
                                id: plate
                                required property int index
                                required property string key
                                required property string name
                                required property string displayName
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
                                required property string art
                                required property int group
                                required property int groupIndex
                                required property int groupSize
                                readonly property color glowInk: plate.glow.length > 0 ? plate.glow : Tokens.coronaColor
                                controller: frame.controller
                                objectName: "plate." + plate.index
                                Accessible.name: plate.displayName
                                width: root.plateWidth
                                height: plates.height
                                onActiveFocusChanged: {
                                    if (!plate.activeFocus)
                                        return
                                    root.shown = plate
                                    root.lastPlate = plate
                                    Actions.focus(plate.key)
                                }
                                onActivated: Actions.openConsole(plate.key)
                                Rectangle {
                                    objectName: "plateFill." + plate.index
                                    anchors.fill: parent
                                    radius: root.radius
                                    color: root.cardGround
                                    border.width: 1 * root.px
                                    border.color: root.cardEdge
                                }
                                PlanetSphere {
                                    objectName: "plateMark." + plate.index
                                    unit: root.px
                                    planet: -2
                                    engine: plate.engineName
                                    libretro: plate.libretro
                                    side: 132
                                    glowBlur: 40
                                    glowSpread: 10
                                    pixelScale: canvas.unit
                                    x: (plate.width - width) / 2
                                    y: (root.artHeight - height) / 2
                                }
                                RoundPicture {
                                    id: plateArt
                                    objectName: "plateArt." + plate.index
                                    visible: plate.art.length > 0
                                    readonly property bool backdrop: true
                                    x: 0
                                    y: 0
                                    width: plate.width
                                    height: root.artHeight
                                    radius: root.radius
                                    crop: true
                                    pixelScale: canvas.unit
                                    source: plate.art
                                }
                                Rectangle {
                                    x: 0
                                    y: root.artHeight * 0.4
                                    width: plate.width
                                    height: root.artHeight * 0.6 + 2 * root.px
                                    gradient: Gradient {
                                        GradientStop { position: 0.0; color: root.cardClear }
                                        GradientStop { position: 1.0; color: root.cardGround }
                                    }
                                }
                                Rectangle {
                                    objectName: "plateHue." + plate.index
                                    x: 1 * root.px
                                    y: root.artHeight
                                    width: plate.width - 2 * root.px
                                    height: plate.height - root.artHeight - root.radius
                                    gradient: Gradient {
                                        GradientStop { position: 0.0; color: "transparent" }
                                        GradientStop { position: 1.0; color: Qt.rgba(plate.glowInk.r, plate.glowInk.g, plate.glowInk.b, plate.activeFocus ? 0.30 : 0.16) }
                                    }
                                }
                                Line {
                                    id: nameMeasure
                                    visible: false
                                    unit: root.px
                                    width: plate.width - 48 * root.px
                                    wrapMode: Text.WordWrap
                                    text: plate.displayName
                                    size: plate.activeFocus ? 32 : 28
                                    weight: Font.Bold
                                }
                                Column {
                                    x: 24 * root.px
                                    y: plate.height - height - 26 * root.px
                                    width: plate.width - 48 * root.px
                                    spacing: 10 * root.px
                                    Row {
                                        width: parent.width
                                        spacing: 10 * root.px
                                        PlanetSphere {
                                            id: pSphere
                                            unit: root.px
                                            planet: -2
                                            engine: plate.engineName
                                            libretro: plate.libretro
                                            side: 30
                                            pixelScale: canvas.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                        }
                                        Line {
                                            objectName: "plateMaker." + plate.index
                                            unit: root.px
                                            width: parent.width - pSphere.width - parent.spacing
                                            anchors.verticalCenter: parent.verticalCenter
                                            elide: Text.ElideRight
                                            text: Words.line([plate.maker, plate.year > 0 ? String(plate.year) : ""])
                                            capitalization: Font.AllUppercase
                                            color: ink.rose
                                            size: 12
                                            weight: Font.Bold
                                            spacing: 0.12 * 12
                                        }
                                    }
                                    Line {
                                        objectName: "plateName." + plate.index
                                        unit: root.px
                                        width: parent.width
                                        wrapMode: Text.WordWrap
                                        maximumLineCount: 2
                                        elide: Text.ElideRight
                                        text: nameMeasure.lineCount > 2 ? plate.name : plate.displayName
                                        color: Tokens.textStrong
                                        size: plate.activeFocus ? 32 : 28
                                        weight: Font.Bold
                                    }
                                    Rectangle {
                                        width: parent.width
                                        height: 1 * root.px
                                        color: root.cardEdge
                                    }
                                    Item {
                                        width: parent.width
                                        height: Math.max(pCorePill.height, pLine.height)
                                        Rectangle {
                                            id: pCorePill
                                            objectName: "plateCore." + plate.index
                                            visible: plate.engineName.length > 0
                                            anchors.verticalCenter: parent.verticalCenter
                                            readonly property real symW: pCoreSym.visible ? pCoreSym.width + 5 * root.px : 0
                                            readonly property real maxCoreW: Math.max(0, parent.width - pLine.width - 32 * root.px - pCorePill.symW)
                                            width: pCoreTxt.width + pCorePill.symW + 20 * root.px
                                            height: 26 * root.px
                                            radius: height / 2
                                            color: plate.libretro ? ink.glass : root.successBg
                                            border.width: 1 * root.px
                                            border.color: plate.libretro ? root.cardEdge : root.successInk
                                            Row {
                                                x: 10 * root.px
                                                anchors.verticalCenter: parent.verticalCenter
                                                spacing: 5 * root.px
                                                Line {
                                                    id: pCoreTxt
                                                    objectName: "plateCoreWords." + plate.index
                                                    unit: root.px
                                                    width: Math.min(implicitWidth, pCorePill.maxCoreW)
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    elide: Text.ElideRight
                                                    text: plate.engineName
                                                    color: plate.libretro ? Tokens.accent : root.successInk
                                                    size: 12
                                                    weight: Font.Bold
                                                }
                                                CoreSymbol {
                                                    id: pCoreSym
                                                    objectName: "plateCoreSymbol." + plate.index
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    name: plate.engineName
                                                    libretro: plate.libretro
                                                    unit: root.px
                                                    side: 13
                                                    fallbackInk: plate.libretro ? Tokens.accent : root.successInk
                                                    cut: root.cardGround
                                                }
                                            }
                                        }
                                        Line {
                                            id: pLine
                                            objectName: "plateLine." + plate.index
                                            unit: root.px
                                            x: parent.width - width
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: plate.count > 0 ? Words.games(plate.count) : Words.noGamesLine
                                            color: plate.count > 0 ? (plate.activeFocus ? Tokens.accent : Tokens.text) : ink.emptyLine
                                            size: 15
                                            weight: Font.DemiBold
                                        }
                                    }
                                }
                            }
                        }
                    }
                    FocusRing {
                        objectName: "plateRing"
                        visible: plates.visible && root.lastPlate !== null && root.lastPlate.activeFocus
                        x: shelf.x + (root.lastPlate ? root.lastPlate.x : 0) - plates.contentX
                        y: shelf.y + (root.lastPlate ? root.lastPlate.y : 0) - plates.contentY
                        width: root.plateWidth
                        height: root.plateHeight
                        radius: root.radius
                        gap: 4 * root.px
                        thickness: 2.5 * root.px
                        glowColor: Qt.rgba(root.focusedGlowColor.r, root.focusedGlowColor.g, root.focusedGlowColor.b, 0.55)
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
                }
            }
            HelpLine {
                objectName: "consolesHelp"
                unit: root.px
                controller: frame.controller
                model: Help.entries(Help.Console, { group: true, triggers: true, actions: false })
                ink: ink.help
                middle: 1141
                Line {
                    objectName: "consolePlace"
                    unit: root.px
                    text: Words.summary(root.listing.count, Library.gameCount)
                    color: ink.help
                    size: 16
                }
            }
        }
    }
}
