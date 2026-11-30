pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme
import "../parts"

// Eclipse 2.0 Consoles view: unified L2/R2 ribbon, utility bar, 3-column console cards, and right 3-cover fan + 2x2 spec aside.
ThemeScreen {
    id: screen
    objectName: "consolesScreen"
    role: ThemeScreen.Consoles
    focusItems: [
        root.firstPlate ?? root.firstChip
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
            readonly property real margin: 72 * root.px
            readonly property real asideWidth: 436 * root.px
            readonly property real asideGap: 24 * root.px
            readonly property real workTop: 238 * root.px
            readonly property real workFoot: 1094 * root.px
            readonly property real workHeight: root.workFoot - root.workTop
            readonly property real gridWidth: Math.max(320 * root.px, root.width - 2 * root.margin - root.asideWidth - root.asideGap)
            readonly property int columns: 3
            readonly property real plateGap: 14 * root.px
            readonly property real plateWidth: Math.floor((root.gridWidth - (root.columns - 1) * root.plateGap) / root.columns)
            readonly property real plateHeight: 112 * root.px
            readonly property int plateRows: Math.max(1, Math.floor((root.workHeight + root.plateGap) / (root.plateHeight + root.plateGap)))
            readonly property real platesHeight: root.plateRows * (root.plateHeight + root.plateGap) - root.plateGap
            property int show: 0
            property int order: 0
            readonly property var listing: Library.consolesBy(root.show, root.order, [])
            property Item shown: null
            property Item lastPlate: null
            property Item firstPlate: null
            property Item firstChip: null
            property string sortAction
            property string optionsAction
            readonly property color successInk: "#45C49E"
            readonly property color successBg: Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.16)
            readonly property string openedKey: {
                for (let i = 0; i < plates.count; i++) {
                    if (plates.itemAt(i)?.key === Browse.section)
                        return Browse.section
                }
                return ""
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
            FieldInk {
                id: field0
                board: Qt.rgba(0x5B / 255, 0x3F / 255, 0xD6 / 255, 1)
                hue: root.shown ? Qt.color(root.shown.glow).hslHue * 360 : NaN
            }
            FieldInk {
                id: field1
                board: Qt.rgba(0xC0 / 255, 0x48 / 255, 0x6F / 255, 1)
                hue: root.shown ? Qt.color(root.shown.glow).hslHue * 360 : NaN
            }
            // Atmospheric backdrop tinted by focused console hue.
            Backdrop {
                objectName: "consolesBackdrop"
                readonly property bool backdrop: true
                anchors.fill: parent
                ground: ink.ground
                pixelScale: canvas.unit
                fields: [
                    BackdropField {
                        x: 1120 * root.px
                        y: 60 * root.px
                        width: 920 * root.px
                        height: 900 * root.px
                        color: root.shown ? field0.color : "transparent"
                        blur: 140 * root.px
                        opacity: 0.34
                    },
                    BackdropField {
                        x: 1440 * root.px
                        y: 480 * root.px
                        width: 680 * root.px
                        height: 680 * root.px
                        color: root.shown ? field1.color : "transparent"
                        blur: 150 * root.px
                        opacity: 0.28
                    }
                ]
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
                        below: ribAllChip.visible ? ribAllChip : (chipRow.itemAt(root.show) ?? root.firstPlate)
                        x: root.width - root.margin - width
                        y: 62 * root.px - height / 2
                    }
                    // L2 / R2 Console Ribbon matching Pilot v2-library-consoles.png.
                    Item {
                        id: consoleRibbon
                        objectName: "consolesRibbon"
                        x: root.margin
                        y: 112 * root.px
                        width: root.width - 2 * root.margin
                        height: 44 * root.px
                        Item {
                            id: ribPrev
                            x: 0
                            anchors.verticalCenter: parent.verticalCenter
                            width: 44 * root.px
                            height: 36 * root.px
                            TapHandler { onTapped: Actions.stepSection(-1) }
                            Rectangle { anchors.fill: parent; radius: 10 * root.px; color: ink.glass; border.width: 1 * root.px; border.color: ink.plateEdge }
                            Glyph { unit: root.px; anchors.centerIn: parent; button: PadGlyph.First; wordSize: 13; ink: Tokens.muted }
                        }
                        Item {
                            id: ribViewport
                            x: ribPrev.width + 10 * root.px
                            y: 0
                            width: parent.width - ribPrev.width - ribNext.width - 20 * root.px
                            height: parent.height
                            clip: true
                            Row {
                                id: ribRow
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 10 * root.px
                                Rectangle {
                                    height: 38 * root.px
                                    width: activeConLbl.implicitWidth + 28 * root.px
                                    radius: height / 2
                                    color: Tokens.accent
                                    Line {
                                        id: activeConLbl
                                        unit: root.px
                                        anchors.centerIn: parent
                                        text: Words.line([Words.desktopConsolesHeading, Words.count(root.listing.count)])
                                        color: Tokens.overAccent
                                        size: 14
                                        weight: Font.DemiBold
                                    }
                                }
                                Walkable {
                                    id: ribAllChip
                                    controller: frame.controller
                                    visible: ribAllChip.x + ribAllChip.width <= ribViewport.width
                                    height: 38 * root.px
                                    width: ribAllTxt.implicitWidth + 28 * root.px
                                    Accessible.name: Words.desktopAllGamesLabel
                                    KeyNavigation.up: status.search
                                    KeyNavigation.down: chipRow.itemAt(root.show)
                                    KeyNavigation.right: (ribRepeater.count > 0 && ribRepeater.itemAt(0)?.chipVisible) ? ribRepeater.itemAt(0).chipItem : null
                                    onActivated: Actions.openSection(nav.keys.length > 1 ? nav.keys[1] : "")
                                    Rectangle { anchors.fill: parent; radius: height / 2; color: ink.glass; border.width: 1 * root.px; border.color: ink.plateEdge }
                                    Line { id: ribAllTxt; unit: root.px; anchors.centerIn: parent; text: Words.line([Words.desktopAllGamesLabel, Words.count(Library.gameCount)]); color: Tokens.text; size: 14; weight: Font.Medium }
                                    FocusRing { anchors.fill: parent; radius: height / 2; visible: ribAllChip.activeFocus }
                                }
                                Repeater {
                                    id: ribRepeater
                                    model: Library.consoles
                                    Item {
                                        id: rSlot
                                        required property int index
                                        required property string key
                                        required property string name
                                        required property int count
                                        readonly property alias chipItem: rChip
                                        readonly property bool chipVisible: rChip.visible
                                        width: rChip.chipW
                                        height: 38 * root.px
                                        Walkable {
                                            id: rChip
                                            readonly property real chipW: rChipRow.implicitWidth + 24 * root.px
                                            controller: frame.controller
                                            visible: rSlot.x + rSlot.width <= ribViewport.width
                                            height: rSlot.height
                                            width: rChip.chipW
                                            Accessible.name: Words.line([rSlot.name, Words.count(rSlot.count)])
                                            KeyNavigation.up: status.search
                                            KeyNavigation.down: chipRow.itemAt(root.show)
                                            KeyNavigation.left: (ribRepeater && rSlot.index > 0) ? (ribRepeater.itemAt(rSlot.index - 1)?.chipItem ?? ribAllChip) : ribAllChip
                                            KeyNavigation.right: (ribRepeater && rSlot.index + 1 < ribRepeater.count && ribRepeater.itemAt(rSlot.index + 1)?.chipVisible) ? ribRepeater.itemAt(rSlot.index + 1).chipItem : null
                                            onActivated: Actions.openConsole(rSlot.key)
                                            Rectangle { anchors.fill: parent; radius: height / 2; color: ink.glass; border.width: 1 * root.px; border.color: ink.plateEdge }
                                            Row {
                                                id: rChipRow
                                                anchors.centerIn: parent
                                                spacing: 7 * root.px
                                                PlanetSphere { unit: root.px; planet: rSlot.index; side: 15; pixelScale: canvas.unit; anchors.verticalCenter: parent.verticalCenter }
                                                Line { unit: root.px; anchors.verticalCenter: parent.verticalCenter; text: rSlot.name; color: Tokens.text; size: 14; weight: Font.Medium }
                                                Line { unit: root.px; anchors.verticalCenter: parent.verticalCenter; text: Words.count(rSlot.count); color: Tokens.muted; size: 12 }
                                            }
                                            FocusRing { anchors.fill: parent; radius: height / 2; visible: rChip.activeFocus }
                                        }
                                    }
                                }
                            }
                        }
                        Item {
                            id: ribNext
                            x: parent.width - width
                            anchors.verticalCenter: parent.verticalCenter
                            width: 44 * root.px
                            height: 36 * root.px
                            TapHandler { onTapped: Actions.stepSection(1) }
                            Rectangle { anchors.fill: parent; radius: 10 * root.px; color: ink.glass; border.width: 1 * root.px; border.color: ink.plateEdge }
                            Glyph { unit: root.px; anchors.centerIn: parent; button: PadGlyph.Last; wordSize: 13; ink: Tokens.muted }
                        }
                    }
                    // Utility bar: Filter chips + Sort pill on left; 5-mode segmented toggle + Console Options on right.
                    Item {
                        id: utilityBar
                        objectName: "consolesUtilityBar"
                        x: root.margin
                        y: 170 * root.px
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
                                    KeyNavigation.up: ribAllChip.visible ? ribAllChip : status.search
                                    Keys.onDownPressed: (root.lastPlate ?? root.firstPlate)?.forceActiveFocus()
                                    onActivated: root.show = chip.index
                                    Rectangle {
                                        objectName: "chipFill." + chip.index
                                        anchors.fill: parent
                                        radius: 10 * root.px
                                        color: chip.pressed ? Tokens.accent : ink.glass
                                        border.width: chip.pressed ? 0 : 1 * root.px
                                        border.color: ink.plateEdge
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
                                    FocusRing { anchors.fill: parent; radius: 10 * root.px; visible: chip.activeFocus }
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
                                KeyNavigation.right: toLibraryMode
                                KeyNavigation.up: ribAllChip.visible ? ribAllChip : status.search
                                Keys.onDownPressed: (root.lastPlate ?? root.firstPlate)?.forceActiveFocus()
                                onActivated: root.invoked(root.sortAction)
                                Rectangle { anchors.fill: parent; radius: 10 * root.px; color: ink.glass; border.width: 1 * root.px; border.color: ink.plateEdge }
                                Row {
                                    id: sortRow
                                    anchors.centerIn: parent
                                    spacing: 8 * root.px
                                    Glyph { id: sortGlyph; objectName: "sortGlyph"; unit: root.px; anchors.verticalCenter: parent.verticalCenter; button: PadGlyph.Search; side: 22; letterSize: 12; ink: Tokens.muted }
                                    Line { id: sortWords; objectName: "sortWords"; unit: root.px; anchors.verticalCenter: parent.verticalCenter; text: Words.consoleSorts[root.order]; color: Tokens.text; size: 14 }
                                }
                                FocusRing { anchors.fill: parent; radius: 10 * root.px; visible: sortEntry.activeFocus }
                            }
                        }
                        Row {
                            x: parent.width - width
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10 * root.px
                            Rectangle {
                                height: 38 * root.px
                                width: modeStrip.implicitWidth + 8 * root.px
                                radius: 10 * root.px
                                color: ink.glass
                                border.width: 1 * root.px
                                border.color: ink.plateEdge
                                Row {
                                    id: modeStrip
                                    anchors.centerIn: parent
                                    spacing: 4 * root.px
                                    Rectangle {
                                        height: 30 * root.px
                                        width: mConTxt.implicitWidth + 20 * root.px
                                        radius: 7 * root.px
                                        color: Tokens.accent
                                        Line { id: mConTxt; unit: root.px; anchors.centerIn: parent; text: Words.desktopConsolesHeading; color: Tokens.overAccent; size: 13; weight: Font.DemiBold }
                                    }
                                    Walkable {
                                        id: toLibraryMode
                                        controller: frame.controller
                                        height: 30 * root.px
                                        width: mLibTxt.implicitWidth + 20 * root.px
                                        Accessible.name: Words.bigPictureArtModes[0]
                                        KeyNavigation.left: sortEntry
                                        KeyNavigation.right: topOptionsBtn
                                        KeyNavigation.up: ribAllChip.visible ? ribAllChip : status.search
                                        Keys.onDownPressed: (root.lastPlate ?? root.firstPlate ?? (openButton.visible ? openButton : null))?.forceActiveFocus()
                                        onActivated: Actions.openSection(nav.keys.length > 1 ? nav.keys[1] : "")
                                        Line { id: mLibTxt; unit: root.px; anchors.centerIn: parent; text: Words.bigPictureArtModes[0]; color: Tokens.muted; size: 13; weight: Font.Medium }
                                        FocusRing { anchors.fill: parent; radius: 7 * root.px; visible: toLibraryMode.activeFocus }
                                    }
                                }
                            }
                            Walkable {
                                id: topOptionsBtn
                                controller: frame.controller
                                height: 38 * root.px
                                width: topOptRow.implicitWidth + 24 * root.px
                                Accessible.name: Words.desktopConsoleOptionsLabel
                                KeyNavigation.left: toLibraryMode
                                KeyNavigation.up: status.search
                                Keys.onDownPressed: (openButton.visible ? openButton : (root.lastPlate ?? root.firstPlate))?.forceActiveFocus()
                                onActivated: Actions.consoleOptions(root.shown?.key ?? "")
                                Rectangle { anchors.fill: parent; radius: 10 * root.px; color: ink.glass; border.width: 1 * root.px; border.color: ink.plateEdge }
                                Row {
                                    id: topOptRow
                                    anchors.centerIn: parent
                                    spacing: 8 * root.px
                                    PlanetSphere { unit: root.px; planet: root.shown ? root.shown.index : 0; side: 16; pixelScale: canvas.unit; anchors.verticalCenter: parent.verticalCenter }
                                    Line { unit: root.px; anchors.verticalCenter: parent.verticalCenter; text: Words.desktopConsoleOptionsLabel; color: Tokens.text; size: 13; weight: Font.DemiBold }
                                }
                                FocusRing { anchors.fill: parent; radius: 10 * root.px; visible: topOptionsBtn.activeFocus }
                            }
                        }
                    }
                    // 3-column Console Cards grid matching Pilot v2-library-consoles.png.
                    Flickable {
                        id: grid
                        objectName: "plates"
                        visible: root.listing.count > 0
                        x: root.margin
                        y: root.workTop
                        width: root.gridWidth
                        height: root.platesHeight
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        readonly property real pitch: root.plateHeight + root.plateGap
                        property int firstRow: 0
                        readonly property int maxFirstRow: Math.max(0, Math.ceil(plates.count / root.columns) - root.plateRows)
                        contentHeight: Math.max(0, Math.ceil(plates.count / root.columns) * grid.pitch - root.plateGap)
                        signal syncScroll()
                        onSyncScroll: grid.contentY = grid.firstRow * grid.pitch
                        onFirstRowChanged: grid.syncScroll()
                        onHeightChanged: grid.syncScroll()
                        onWidthChanged: grid.syncScroll()
                        onMovementEnded: {
                            grid.firstRow = Math.max(0, Math.min(grid.maxFirstRow, Math.round(grid.contentY / grid.pitch)))
                            grid.syncScroll()
                        }
                        WheelHandler {
                            onWheel: (event) => {
                                const delta = Math.max(1, Math.round(Math.abs(event.angleDelta.y) / 120))
                                grid.firstRow = Math.max(0, Math.min(grid.maxFirstRow, grid.firstRow + (event.angleDelta.y < 0 ? delta : -delta)))
                                event.accepted = true
                            }
                        }
                        Repeater {
                            id: plates
                            model: root.listing
                            onCountChanged: {
                                if (grid.firstRow > grid.maxFirstRow)
                                    grid.firstRow = grid.maxFirstRow
                                grid.syncScroll()
                            }
                            onItemAdded: (index, item) => {
                                if (!item.opening)
                                    return
                                root.firstPlate = item
                                const row = Math.floor(index / root.columns)
                                if (row >= grid.firstRow + root.plateRows)
                                    grid.firstRow = Math.min(grid.maxFirstRow, row - root.plateRows + 1)
                            }
                            Walkable {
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
                                required property int group
                                required property int groupIndex
                                required property int groupSize
                                readonly property bool opening: root.openedKey.length > 0 ? plate.key === root.openedKey : plate.index === 0
                                controller: frame.controller
                                objectName: "plate." + plate.index
                                visible: grid.moving || (Math.floor(plate.index / root.columns) >= grid.firstRow && Math.floor(plate.index / root.columns) < grid.firstRow + root.plateRows)
                                focus: plate.opening
                                Accessible.name: plate.displayName
                                x: (plate.index % root.columns) * (root.plateWidth + root.plateGap)
                                y: Math.floor(plate.index / root.columns) * grid.pitch
                                width: root.plateWidth
                                height: root.plateHeight
                                Keys.onLeftPressed: {
                                    if (plate.index % root.columns === 0)
                                        return
                                    const row = Math.floor((plate.index - 1) / root.columns)
                                    if (row < grid.firstRow)
                                        grid.firstRow = row
                                    else if (row >= grid.firstRow + root.plateRows)
                                        grid.firstRow = row - root.plateRows + 1
                                    plates.itemAt(plate.index - 1)?.forceActiveFocus()
                                }
                                Keys.onRightPressed: {
                                    if (plate.index % root.columns + 1 < root.columns && plate.index + 1 < plates.count) {
                                        const row = Math.floor((plate.index + 1) / root.columns)
                                        if (row < grid.firstRow)
                                            grid.firstRow = row
                                        else if (row >= grid.firstRow + root.plateRows)
                                            grid.firstRow = row - root.plateRows + 1
                                        plates.itemAt(plate.index + 1)?.forceActiveFocus()
                                    } else {
                                        openButton.forceActiveFocus()
                                    }
                                }
                                Keys.onUpPressed: {
                                    if (plate.index < root.columns) {
                                        chipRow.itemAt(root.show)?.forceActiveFocus()
                                        return
                                    }
                                    const prevRow = Math.floor((plate.index - root.columns) / root.columns)
                                    if (prevRow < grid.firstRow)
                                        grid.firstRow = prevRow
                                    else if (prevRow >= grid.firstRow + root.plateRows)
                                        grid.firstRow = prevRow - root.plateRows + 1
                                    plates.itemAt(plate.index - root.columns)?.forceActiveFocus()
                                }
                                Keys.onDownPressed: {
                                    const nextIdx = plate.index + root.columns
                                    if (nextIdx >= plates.count)
                                        return
                                    const nextRow = Math.floor(nextIdx / root.columns)
                                    if (nextRow < grid.firstRow)
                                        grid.firstRow = nextRow
                                    else if (nextRow >= grid.firstRow + root.plateRows)
                                        grid.firstRow = nextRow - root.plateRows + 1
                                    plates.itemAt(nextIdx)?.forceActiveFocus()
                                }
                                onActiveFocusChanged: {
                                    if (!plate.activeFocus)
                                        return
                                    root.shown = plate
                                    root.lastPlate = plate
                                    const row = Math.floor(plate.index / root.columns)
                                    if (row < grid.firstRow)
                                        grid.firstRow = row
                                    else if (row >= grid.firstRow + root.plateRows)
                                        grid.firstRow = row - root.plateRows + 1
                                    Actions.focus(plate.key)
                                }
                                onActivated: Actions.openConsole(plate.key)
                                Rectangle {
                                    objectName: "plateFill." + plate.index
                                    anchors.fill: parent
                                    radius: 14 * root.px
                                    color: Tokens.inputSurface
                                    border.width: plate.activeFocus ? 0 : 1 * root.px
                                    border.color: ink.plateEdge
                                }
                                PlanetSphere {
                                    id: pSphere
                                    unit: root.px
                                    planet: plate.index
                                    side: 26
                                    pixelScale: canvas.unit
                                    x: 16 * root.px
                                    y: 16 * root.px
                                }
                                Column {
                                    x: pSphere.x + pSphere.width + 10 * root.px
                                    y: 14 * root.px
                                    width: parent.width - x - pCorePill.width - 22 * root.px
                                    spacing: 2 * root.px
                                    Line {
                                        objectName: "plateName." + plate.index
                                        unit: root.px
                                        width: parent.width
                                        elide: Text.ElideRight
                                        text: plate.name
                                        color: Tokens.textStrong
                                        size: 16
                                        weight: Font.Bold
                                    }
                                    Line {
                                        unit: root.px
                                        width: parent.width
                                        elide: Text.ElideRight
                                        text: Words.line([plate.maker, plate.year > 0 ? String(plate.year) : ""])
                                        color: Tokens.muted
                                        size: 12
                                    }
                                }
                                Rectangle {
                                    id: pCorePill
                                    visible: plate.engineName.length > 0
                                    x: parent.width - width - 14 * root.px
                                    y: 16 * root.px
                                    width: pCoreTxt.implicitWidth + 16 * root.px
                                    height: 24 * root.px
                                    radius: height / 2
                                    color: plate.libretro ? ink.glass : root.successBg
                                    border.width: 1 * root.px
                                    border.color: plate.libretro ? ink.plateEdge : root.successInk
                                    Line {
                                        id: pCoreTxt
                                        unit: root.px
                                        anchors.centerIn: parent
                                        text: plate.engineName
                                        color: plate.libretro ? Tokens.text : root.successInk
                                        size: 11
                                        weight: Font.DemiBold
                                    }
                                }
                                Line {
                                    objectName: "plateLine." + plate.index
                                    unit: root.px
                                    x: 16 * root.px
                                    y: parent.height - height - 14 * root.px
                                    text: plate.count > 0 ? Words.games(plate.count) : Words.noGamesLine
                                    color: plate.count > 0 ? Tokens.muted : ink.emptyLine
                                    size: 13
                                }
                                Line {
                                    unit: root.px
                                    x: parent.width - width - 16 * root.px
                                    y: parent.height - height - 14 * root.px
                                    text: plate.screen
                                    color: Tokens.muted
                                    size: 12
                                }
                            }
                        }
                    }
                    FocusRing {
                        objectName: "plateRing"
                        visible: root.lastPlate !== null && root.lastPlate.activeFocus
                        x: grid.x + (root.lastPlate ? root.lastPlate.x : 0)
                        y: grid.y + (root.lastPlate ? root.lastPlate.y : 0) - grid.contentY
                        width: root.plateWidth
                        height: root.plateHeight
                        radius: 14 * root.px
                        gap: 3 * root.px
                        thickness: 2.5 * root.px
                        glowColor: ink.ringGlow
                        glowBlur: 32 * root.px
                        glowSpread: 8 * root.px
                        bandRadius: 20 * root.px
                        pixelScale: canvas.unit
                    }
                    // Right Console Aside: 3-cover fan + 2x2 spec card + Open / BIOS / Options CTAs.
                    Rectangle {
                        id: aside
                        objectName: "consoleAside"
                        visible: root.shown !== null
                        x: root.width - root.margin - root.asideWidth
                        y: root.workTop
                        width: root.asideWidth
                        height: root.workHeight
                        radius: 20 * root.px
                        color: ink.glass
                        border.width: 1 * root.px
                        border.color: ink.plateEdge
                        Row {
                            id: asideHeader
                            x: 24 * root.px
                            y: 24 * root.px
                            spacing: 14 * root.px
                            PlanetSphere {
                                unit: root.px
                                planet: root.shown ? root.shown.index : 0
                                side: 42
                                pixelScale: canvas.unit
                                anchors.verticalCenter: parent.verticalCenter
                            }
                            Column {
                                width: aside.width - 104 * root.px
                                spacing: 2 * root.px
                                Line {
                                    objectName: "consoleEyebrow"
                                    unit: root.px
                                    width: parent.width
                                    elide: Text.ElideRight
                                    text: root.shown ? Words.line([root.shown.maker, root.shown.year > 0 ? String(root.shown.year) : ""]) : ""
                                    capitalization: Font.AllUppercase
                                    color: Tokens.muted
                                    size: 12
                                    weight: Font.Bold
                                    spacing: 0.08 * 12
                                }
                                Line {
                                    objectName: "consoleName"
                                    unit: root.px
                                    width: parent.width
                                    wrapMode: Text.WordWrap
                                    maximumLineCount: 2
                                    elide: Text.ElideRight
                                    text: root.shown ? root.shown.displayName : ""
                                    color: Tokens.textStrong
                                    size: 24
                                    weight: Font.Bold
                                }
                            }
                        }
                        // 3-cover fan matching Pilot v2-library-consoles.png.
                        Item {
                            id: consoleFan
                            objectName: "consoleFan"
                            x: 24 * root.px
                            y: asideHeader.y + asideHeader.height + 24 * root.px
                            width: parent.width - 48 * root.px
                            height: 174 * root.px
                            Repeater {
                                model: root.shown ? Library.firstOf(root.shown.key, 3) : null
                                RoundPicture {
                                    id: fanArt
                                    required property int index
                                    required property string cover
                                    required property string hero
                                    objectName: "consoleFanArt." + fanArt.index
                                    readonly property bool center: fanArt.index === 0
                                    readonly property bool backdrop: !fanArt.center
                                    z: center ? 3 : (fanArt.index === 1 ? 1 : 2)
                                    width: (center ? 116 : 98) * root.px
                                    height: (center ? 156 : 132) * root.px
                                    x: (consoleFan.width - width) / 2 + (center ? 0 : (fanArt.index === 1 ? -76 * root.px : 76 * root.px))
                                    y: (consoleFan.height - height) / 2 + (center ? 0 : 10 * root.px)
                                    rotation: center ? 0 : (fanArt.index === 1 ? -10 : 10)
                                    radius: 10 * root.px
                                    crop: true
                                    pixelScale: canvas.unit
                                    source: fanArt.cover.length > 0 ? fanArt.cover : fanArt.hero
                                }
                            }
                        }
                        // 2x2 Spec Card (Default Core, Library Count, Save Medium / Screen, Played).
                        Rectangle {
                            id: specsBox
                            objectName: "consoleFacts"
                            x: 24 * root.px
                            y: consoleFan.y + consoleFan.height + 20 * root.px
                            width: parent.width - 48 * root.px
                            height: 126 * root.px
                            radius: 14 * root.px
                            color: Tokens.inputSurface
                            border.width: 1 * root.px
                            border.color: ink.plateEdge
                            Grid {
                                anchors.fill: parent
                                anchors.margins: 16 * root.px
                                columns: 2
                                rowSpacing: 14 * root.px
                                columnSpacing: 16 * root.px
                                Repeater {
                                    model: Words.factLabels
                                    Column {
                                        id: fact
                                        required property int index
                                        required property string modelData
                                        objectName: "consoleFact." + fact.index
                                        width: (specsBox.width - 48 * root.px) / 2
                                        spacing: 3 * root.px
                                        Line {
                                            objectName: "consoleFactLabel." + fact.index
                                            unit: root.px
                                            text: fact.modelData
                                            capitalization: Font.AllUppercase
                                            color: Tokens.muted
                                            size: 11
                                            weight: Font.Bold
                                        }
                                        Line {
                                            objectName: "consoleFactValue." + fact.index
                                            unit: root.px
                                            width: parent.width
                                            elide: Text.ElideRight
                                            text: root.shown ? (fact.index === 0 ? Words.games(root.shown.count) : fact.index === 1 ? Words.count(root.shown.played) : fact.index === 2 ? root.shown.engineName : root.shown.screen) : ""
                                            color: fact.index === 2 ? root.successInk : Tokens.textStrong
                                            size: 15
                                            weight: Font.DemiBold
                                        }
                                    }
                                }
                            }
                        }
                        Column {
                            x: 24 * root.px
                            y: parent.height - height - 24 * root.px
                            width: parent.width - 48 * root.px
                            spacing: 10 * root.px
                            Pill {
                                id: openButton
                                objectName: "consoleOpen"
                                width: parent.width
                                controller: frame.controller
                                unit: root.px
                                button: PadGlyph.Accept
                                label: root.shown ? Words.line([root.shown.name, Words.games(root.shown.count)]) : Words.desktopAllGamesLabel
                                filled: true
                                glows: false
                                tall: 52
                                glyphSide: 32
                                labelSize: 16
                                pixelScale: canvas.unit
                                Keys.onLeftPressed: root.lastPlate?.forceActiveFocus()
                                KeyNavigation.up: topOptionsBtn
                                KeyNavigation.down: startConsoleButton.visible ? startConsoleButton : optionsButton
                                onActivated: Actions.openConsole(root.shown?.key ?? "")
                            }
                            Pill {
                                id: startConsoleButton
                                objectName: "consoleStartEmpty"
                                visible: root.shown !== null && root.shown.startsEmpty && root.shown.engineName.length > 0
                                width: parent.width
                                controller: frame.controller
                                unit: root.px
                                button: PadGlyph.Menu
                                label: root.shown ? Words.line([Words.desktopPlayLabel, root.shown.name]) : ""
                                outline: ink.pillLine
                                tall: 46
                                glyphSide: 28
                                labelSize: 15
                                pixelScale: canvas.unit
                                Keys.onLeftPressed: root.lastPlate?.forceActiveFocus()
                                KeyNavigation.up: openButton
                                KeyNavigation.down: optionsButton
                                onActivated: Actions.startConsole(root.shown?.key ?? "")
                            }
                            Pill {
                                id: optionsButton
                                objectName: "consoleOptions"
                                width: parent.width
                                controller: frame.controller
                                unit: root.px
                                button: PadGlyph.Screensaver
                                label: Words.desktopConsoleOptionsLabel
                                outline: ink.pillLine
                                tall: 46
                                glyphSide: 28
                                labelSize: 15
                                pixelScale: canvas.unit
                                Keys.onLeftPressed: root.lastPlate?.forceActiveFocus()
                                KeyNavigation.up: startConsoleButton.visible ? startConsoleButton : openButton
                                onActivated: Actions.consoleOptions(root.shown?.key ?? "")
                            }
                        }
                    }
                    // Empty state when no console matches filter.
                    Column {
                        objectName: "noConsoles"
                        visible: root.listing.count === 0
                        x: root.margin
                        y: root.workTop + 40 * root.px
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
                    visible: root.shown !== null
                    text: Words.summary(root.listing.count, Library.gameCount)
                    color: ink.help
                    size: 16
                }
            }
        }
    }
}
