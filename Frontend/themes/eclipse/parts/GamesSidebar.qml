pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme

// Left sidebar for Eclipse 2.0 Games: crumb, console stepper, console identity, A-Z jump rail, game list, and sort/counter bar.
Item {
    id: leftPane
    objectName: "gamesSidebar"
    required property real unit
    required property real pixelScale
    required property var controller
    required property bool noLibrary
    required property bool isLight
    required property bool inConsole
    required property string sectionEngine
    required property bool sectionLibretro
    required property color sectionSystemGlow
    required property color sectionCoreInk
    required property color systemGlow
    required property color coronaInk
    required property string letterWords
    required property real leftX
    required property real leftW
    required property real workTop
    required property real workFoot
    required property real railW
    required property real listX
    required property real listW
    required property real rowH
    required property real rowGap
    required property real counterH
    required property int rowsShown
    required property real rowsHeight
    required property real reach
    required property Item searchItem
    required property Item favBtnItem
    property int filterAt: 0
    property int letterAt: 0
    readonly property alias listCellsItem: listCells
    readonly property alias emptyFilterBtnItem: emptyFilterBtn
    readonly property alias filterCyclePillItem: filterCyclePill
    readonly property alias sectionSphereItem: sectionSphere

    Ink {
        id: ink
    }

    component Cell: Walkable {
        required property int index
        required property string key
        required property string title
        required property string cover
        required property real coverShape
        required property string hero
        required property string video
        required property string box3d
        required property string miximage
        required property string consoleId
        required property string consoleName
        required property real consoleHue
        required property int year
        required property string genre
        required property real rating
        required property bool favourite
        required property bool played
        required property string lastPlayedWords
        required property int statesCount
        required property int discCount
        required property bool patched
    }

    Repeater {
        id: filterItems
        model: Browse.filters
        Item {
            id: fItem
            required property int index
            required property string key
            required property string name
            required property string chip
            objectName: "gamesFilterItem." + fItem.index
            visible: false
            Binding { when: fItem.key === Browse.filter; target: leftPane; property: "filterAt"; value: fItem.index }
        }
    }

    Item {
        id: crumb
        objectName: "gamesCrumb"
        x: leftPane.leftX + 6 * leftPane.unit
        y: 48 * leftPane.unit - height / 2
        width: crumbRow.implicitWidth
        height: 32 * leftPane.unit
        TapHandler { onTapped: Actions.back() }
        Row {
            id: crumbRow
            anchors.verticalCenter: parent.verticalCenter
            spacing: 12 * leftPane.unit
            Brand {
                unit: leftPane.unit
                named: false
                side: 22
                anchors.verticalCenter: parent.verticalCenter
            }
            Line {
                objectName: "gamesCrumbWords"
                unit: leftPane.unit
                anchors.verticalCenter: parent.verticalCenter
                text: Words.desktopConsolesHeading
                color: Tokens.text
                size: 15
                weight: Font.DemiBold
                spacing: 0.06 * 15
            }
        }
    }

    Rectangle {
        id: stepper
        objectName: "gamesConsoleStepper"
        x: leftPane.leftX + leftPane.leftW - width
        y: 48 * leftPane.unit - height / 2
        width: stepRow.implicitWidth + 24 * leftPane.unit
        height: 36 * leftPane.unit
        radius: height / 2
        color: ink.glass
        border.width: 1 * leftPane.unit
        border.color: ink.plateEdge
        Row {
            id: stepRow
            anchors.centerIn: parent
            spacing: 8 * leftPane.unit
            Glyph {
                unit: leftPane.unit
                anchors.verticalCenter: parent.verticalCenter
                button: PadGlyph.PageUp
                boxSide: 24
                wordSize: 11
                ink: Tokens.muted
            }
            Line {
                objectName: "gamesStepPrevious"
                unit: leftPane.unit
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, 120 * leftPane.unit)
                elide: Text.ElideRight
                text: Browse.previous
                color: Tokens.text
                size: 13
            }
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: 4 * leftPane.unit
                height: width
                radius: width / 2
                color: Tokens.muted
            }
            Line {
                objectName: "gamesStepNext"
                unit: leftPane.unit
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, 120 * leftPane.unit)
                elide: Text.ElideRight
                text: Browse.next
                color: Tokens.text
                size: 13
            }
            Glyph {
                unit: leftPane.unit
                anchors.verticalCenter: parent.verticalCenter
                button: PadGlyph.PageDown
                boxSide: 24
                wordSize: 11
                ink: Tokens.muted
            }
        }
        Item {
            x: 0
            width: parent.width / 2
            height: parent.height
            TapHandler { onTapped: Actions.stepSection(-1) }
        }
        Item {
            x: parent.width / 2
            width: parent.width / 2
            height: parent.height
            TapHandler { onTapped: Actions.stepSection(1) }
        }
    }

    PlanetSphere {
        id: sectionSphere
        unit: leftPane.unit
        visible: leftPane.inConsole
        planet: -2
        engine: leftPane.sectionEngine
        libretro: leftPane.sectionLibretro
        side: 44
        pixelScale: leftPane.pixelScale
        x: leftPane.leftX + 8 * leftPane.unit
        y: 104 * leftPane.unit
    }
    Brand {
        visible: !leftPane.inConsole
        unit: leftPane.unit
        named: false
        side: 40
        x: leftPane.leftX + 10 * leftPane.unit
        y: 106 * leftPane.unit
    }
    Line {
        id: heading
        objectName: "gamesHeading"
        unit: leftPane.unit
        x: leftPane.leftX + 72 * leftPane.unit
        y: 84 * leftPane.unit
        width: leftPane.leftX + leftPane.leftW - x
        elide: Text.ElideRight
        text: Browse.heading
        color: Tokens.textStrong
        size: 40
        weight: Font.Bold
    }

    Row {
        id: subRow
        x: heading.x
        y: 142 * leftPane.unit
        spacing: 12 * leftPane.unit
        Line {
            objectName: "gamesCount"
            unit: leftPane.unit
            anchors.verticalCenter: parent.verticalCenter
            text: Browse.countLine
            color: Tokens.text
            size: 17
            weight: Font.DemiBold
        }
        Rectangle {
            objectName: "gamesEngine"
            visible: leftPane.sectionEngine.length > 0
            anchors.verticalCenter: parent.verticalCenter
            width: sectionEngineRow.implicitWidth + 18 * leftPane.unit
            height: 26 * leftPane.unit
            radius: height / 2
            color: Qt.rgba(leftPane.sectionSystemGlow.r, leftPane.sectionSystemGlow.g, leftPane.sectionSystemGlow.b, 0.18)
            border.width: 1 * leftPane.unit
            border.color: Qt.rgba(leftPane.sectionSystemGlow.r, leftPane.sectionSystemGlow.g, leftPane.sectionSystemGlow.b, 0.50)
            Row {
                id: sectionEngineRow
                anchors.centerIn: parent
                spacing: 5 * leftPane.unit
                Line {
                    id: sectionEngineWords
                    unit: leftPane.unit
                    anchors.verticalCenter: parent.verticalCenter
                    text: leftPane.sectionEngine
                    color: leftPane.sectionCoreInk
                    size: 12
                    weight: Font.Bold
                }
                CoreSymbol {
                    objectName: "gamesEngineSymbol"
                    anchors.verticalCenter: parent.verticalCenter
                    name: leftPane.sectionEngine
                    libretro: leftPane.sectionLibretro
                    unit: leftPane.unit
                    side: 13
                    fallbackInk: leftPane.sectionCoreInk
                    cut: Tokens.surface
                }
            }
        }
        Walkable {
            id: filterCyclePill
            objectName: "gamesFilterCycle"
            controller: leftPane.controller
            anchors.verticalCenter: parent.verticalCenter
            height: 32 * leftPane.unit
            width: Math.min(220 * leftPane.unit, filterCycleTxt.implicitWidth + 28 * leftPane.unit)
            Accessible.name: filterCycleTxt.text
            onActivated: {
                if (filterItems.count > 0) {
                    const item = filterItems.itemAt((leftPane.filterAt + 1) % filterItems.count)
                    if (item)
                        Actions.setFilter(item.key)
                }
            }
            KeyNavigation.up: leftPane.searchItem
            KeyNavigation.down: listCells.count > 0 ? listCells : emptyFilterBtn
            Rectangle {
                anchors.fill: parent
                radius: height / 2
                color: ink.glass
                border.width: 1 * leftPane.unit
                border.color: ink.pillLine
            }
            Line {
                id: filterCycleTxt
                objectName: "gamesFilterCycleWords"
                unit: leftPane.unit
                x: 14 * leftPane.unit
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 28 * leftPane.unit
                elide: Text.ElideRight
                text: filterItems.count > 0 && filterItems.itemAt(leftPane.filterAt) ? filterItems.itemAt(leftPane.filterAt).name : Words.consoleShows[0]
                color: Tokens.text
                size: 13
                weight: Font.Medium
            }
            FocusRing { anchors.fill: parent; radius: height / 2; pixelScale: leftPane.pixelScale; visible: filterCyclePill.activeFocus }
        }
    }

    Rectangle {
        x: leftPane.leftX
        y: 188 * leftPane.unit
        width: leftPane.leftW
        height: 1 * leftPane.unit
        color: ink.plateEdge
    }

    // Far-left A-Z jump rail: LT, the shown letters, RT.
    Rectangle {
        id: azRail
        objectName: "gamesRail"
        readonly property string activeLetter: Browse.letter
        readonly property real letterH: Math.max(18 * leftPane.unit, Math.min(30 * leftPane.unit, Math.floor((azRail.height - 150 * leftPane.unit) / Math.max(1, letters.count))))
        visible: listCells.count > 0
        x: leftPane.leftX
        y: leftPane.workTop
        width: leftPane.railW
        height: leftPane.workFoot - leftPane.workTop
        radius: 14 * leftPane.unit
        color: leftPane.isLight ? Qt.rgba(ink.ground.r, ink.ground.g, ink.ground.b, 0.5) : Qt.rgba(1, 1, 1, 0.03)
        border.width: 1 * leftPane.unit
        border.color: leftPane.isLight ? ink.plateEdge : Qt.rgba(1, 1, 1, 0.07)
        Glyph {
            id: railFirst
            unit: leftPane.unit
            anchors.horizontalCenter: parent.horizontalCenter
            y: 12 * leftPane.unit
            button: PadGlyph.First
            boxSide: 26
            wordSize: 11
            ring: leftPane.isLight ? Tokens.border : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.26)
            ink: leftPane.coronaInk
            Rectangle {
                z: -1
                anchors.fill: parent
                radius: railFirst.corner
                color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, leftPane.isLight ? 0 : 0.12)
            }
        }
        Column {
            anchors.centerIn: parent
            spacing: 0
            Repeater {
                id: letters
                model: Browse.letters
                Walkable {
                    id: letterBtn
                    required property int index
                    required property string letter
                    readonly property bool active: letterBtn.letter === Browse.letter
                    objectName: "gamesRailLetter." + letterBtn.index
                    controller: leftPane.controller
                    width: leftPane.railW
                    height: azRail.letterH
                    Accessible.name: letterBtn.letter
                    Binding { when: letterBtn.active; target: leftPane; property: "letterAt"; value: letterBtn.index }
                    onActivated: if (letterBtn.index !== leftPane.letterAt) Actions.stepLetter(letterBtn.index - leftPane.letterAt)
                    KeyNavigation.right: listCells
                    KeyNavigation.up: letterBtn.index > 0 ? letters.itemAt(letterBtn.index - 1) : filterCyclePill
                    KeyNavigation.down: letterBtn.index + 1 < letters.count ? letters.itemAt(letterBtn.index + 1) : null
                    Glow {
                        visible: letterBtn.active && !leftPane.isLight
                        anchors.fill: letterDisc
                        radius: width / 2
                        color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.45)
                        blur: 12 * leftPane.unit
                        spread: 0
                        pixelScale: leftPane.pixelScale
                    }
                    Rectangle {
                        id: letterDisc
                        anchors.centerIn: parent
                        width: Math.min(parent.width - 14 * leftPane.unit, parent.height)
                        height: width
                        radius: width / 2
                        color: letterBtn.active ? Tokens.accent : "transparent"
                    }
                    Line {
                        unit: leftPane.unit
                        anchors.centerIn: parent
                        text: letterBtn.letter
                        color: letterBtn.active ? Tokens.overAccent : Tokens.muted
                        size: 13
                        weight: letterBtn.active ? Font.Bold : Font.Medium
                    }
                    FocusRing { anchors.fill: parent; radius: height / 2; pixelScale: leftPane.pixelScale; visible: letterBtn.activeFocus }
                }
            }
        }
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height - height - 10 * leftPane.unit
            spacing: 4 * leftPane.unit
            Glyph {
                id: railLast
                unit: leftPane.unit
                anchors.horizontalCenter: parent.horizontalCenter
                button: PadGlyph.Last
                boxSide: 26
                wordSize: 11
                ring: leftPane.isLight ? Tokens.border : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.26)
                ink: leftPane.coronaInk
                Rectangle {
                    z: -1
                    anchors.fill: parent
                    radius: railLast.corner
                    color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, leftPane.isLight ? 0 : 0.12)
                }
            }
            Line {
                unit: leftPane.unit
                anchors.horizontalCenter: parent.horizontalCenter
                visible: leftPane.letterWords.length > 0
                width: Math.min(implicitWidth, leftPane.railW - 4 * leftPane.unit)
                elide: Text.ElideRight
                text: leftPane.letterWords
                color: Tokens.muted
                size: 11
            }
        }
    }

    // The game list: one frosted row a game, the focused one lit in the corona.
    GridView {
        id: listCells
        objectName: "gamesGrid"
        visible: listCells.count > 0
        x: leftPane.listX - leftPane.reach
        y: leftPane.workTop - leftPane.reach
        width: leftPane.listW + 2 * leftPane.reach
        height: leftPane.rowsHeight + 2 * leftPane.reach
        leftMargin: leftPane.reach
        rightMargin: leftPane.reach
        topMargin: leftPane.reach
        bottomMargin: leftPane.reach
        clip: true
        cellWidth: leftPane.listW
        cellHeight: leftPane.rowH + leftPane.rowGap
        focus: !leftPane.noLibrary && listCells.count > 0
        highlightFollowsCurrentItem: false
        keyNavigationEnabled: true
        boundsBehavior: Flickable.StopAtBounds
        model: Browse.games
        readonly property real pitch: leftPane.rowH + leftPane.rowGap
        readonly property int lastFirst: Math.max(0, listCells.count - leftPane.rowsShown)
        property int firstRow: 0
        readonly property int focusRow: Math.max(0, listCells.currentIndex)
        onFocusRowChanged: listCells.firstRow = Math.max(0, Math.min(listCells.firstRow, listCells.focusRow), listCells.focusRow - leftPane.rowsShown + 1)
        signal placeRows()
        onPlaceRows: listCells.contentY = listCells.originY - listCells.topMargin + listCells.pitch * listCells.firstRow
        onFirstRowChanged: listCells.placeRows()
        onHeightChanged: listCells.placeRows()
        onWidthChanged: listCells.placeRows()
        onOriginYChanged: listCells.placeRows()
        onVisibleChanged: if (listCells.visible) listCells.placeRows()
        onCountChanged: {
            if (listCells.firstRow > listCells.lastFirst)
                listCells.firstRow = listCells.lastFirst
            listCells.placeRows()
        }
        onMovementEnded: {
            listCells.firstRow = Math.max(0, Math.min(listCells.lastFirst, Math.round((listCells.contentY - listCells.originY + listCells.topMargin) / listCells.pitch)))
            listCells.placeRows()
        }
        WheelHandler {
            onWheel: (event) => {
                const notches = Math.max(1, Math.round(Math.abs(event.angleDelta.y) / 120))
                listCells.firstRow = Math.max(0, Math.min(listCells.lastFirst, listCells.firstRow + (event.angleDelta.y < 0 ? notches : -notches)))
                event.accepted = true
            }
        }
        Keys.onLeftPressed: if (letters.count > 0) letters.itemAt(Math.min(leftPane.letterAt, letters.count - 1)).forceActiveFocus()
        Keys.onRightPressed: if (leftPane.favBtnItem && leftPane.favBtnItem.visible) leftPane.favBtnItem.forceActiveFocus()
        Keys.onUpPressed: (event) => {
            if (listCells.currentIndex <= 0) {
                filterCyclePill.forceActiveFocus()
                event.accepted = true
            } else {
                event.accepted = false
            }
        }
        delegate: Cell {
            id: rowCell
            readonly property bool current: rowCell.GridView.isCurrentItem
            readonly property bool lit: rowCell.current && listCells.activeFocus
            readonly property bool paused: Session.hasGame && Session.key === rowCell.key
            visible: listCells.moving || (rowCell.index >= listCells.firstRow && rowCell.index < listCells.firstRow + leftPane.rowsShown)
            controller: leftPane.controller
            objectName: "gamesTile." + rowCell.index
            Accessible.name: rowCell.title
            width: leftPane.listW
            height: leftPane.rowH
            z: rowCell.lit ? 1 : 0
            onActivated: Actions.play(rowCell.key)
            onActiveFocusChanged: if (rowCell.activeFocus) Actions.focus(rowCell.key)
            Glow {
                visible: rowCell.current
                anchors.fill: parent
                radius: 14 * leftPane.unit
                color: Qt.rgba(240 / 255, 180 / 255, 196 / 255, leftPane.isLight ? 0.30 : 0.36)
                blur: 28 * leftPane.unit
                offsetY: 8 * leftPane.unit
                pixelScale: leftPane.pixelScale
            }
            Rectangle {
                objectName: "gamesRowFill." + rowCell.index
                anchors.fill: parent
                radius: 14 * leftPane.unit
                color: rowCell.current ? Tokens.accent : (rowCell.hovered ? ink.glass : "transparent")
                border.width: rowCell.current ? 0 : 1 * leftPane.unit
                border.color: rowCell.hovered ? ink.plateEdge : "transparent"
            }
            GamesStar {
                unit: leftPane.unit
                visible: rowCell.favourite
                side: 18
                x: 22 * leftPane.unit
                anchors.verticalCenter: parent.verticalCenter
                ink: rowCell.current ? Tokens.overAccent : Tokens.accent
            }
            Line {
                objectName: "tileTitle." + rowCell.index
                unit: leftPane.unit
                x: 56 * leftPane.unit
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - x - (rowBadge.visible ? rowBadge.width + 16 * leftPane.unit : 0) - 16 * leftPane.unit
                text: rowCell.title
                elide: Text.ElideRight
                color: rowCell.current ? Tokens.overAccent : (leftPane.isLight ? Tokens.text : Tokens.muted)
                size: 21
                weight: rowCell.current ? Font.Bold : Font.Normal
            }
            Rectangle {
                id: rowBadge
                objectName: "gamesTileBadge." + rowCell.index
                visible: rowCell.paused || rowCell.discCount > 1 || rowCell.patched
                x: parent.width - width - 14 * leftPane.unit
                anchors.verticalCenter: parent.verticalCenter
                width: rowBadgeWords.implicitWidth + 18 * leftPane.unit
                height: 24 * leftPane.unit
                radius: height / 2
                color: rowCell.current ? Qt.rgba(Tokens.overAccent.r, Tokens.overAccent.g, Tokens.overAccent.b, 0.12) : ink.glass
                border.width: 1 * leftPane.unit
                border.color: rowCell.current ? Qt.rgba(Tokens.overAccent.r, Tokens.overAccent.g, Tokens.overAccent.b, 0.3) : ink.plateEdge
                Line {
                    id: rowBadgeWords
                    unit: leftPane.unit
                    anchors.centerIn: parent
                    text: rowCell.paused ? Words.desktopPausedStatus : (rowCell.patched ? Words.bigPicturePatchedLabel : Words.line([Words.count(rowCell.discCount), Words.bigPictureDiscLabel]))
                    color: rowCell.current ? Tokens.overAccent : Tokens.text
                    size: 12
                    weight: Font.DemiBold
                }
            }
            FocusRing {
                objectName: "gamesRing." + rowCell.index
                visible: rowCell.lit
                anchors.fill: parent
                radius: 14 * leftPane.unit
                gap: 0
                thickness: 2 * leftPane.unit
                glowColor: Qt.rgba(leftPane.systemGlow.r, leftPane.systemGlow.g, leftPane.systemGlow.b, 0.50)
                glowBlur: 26 * leftPane.unit
                glowSpread: 3 * leftPane.unit
                bandRadius: 14 * leftPane.unit
                pixelScale: leftPane.pixelScale
            }
        }
    }

    // An empty filter or search: the list's words and the reset pill.
    Column {
        visible: listCells.count === 0
        x: leftPane.listX + 24 * leftPane.unit
        y: leftPane.workTop + 220 * leftPane.unit
        width: leftPane.listW - 48 * leftPane.unit
        spacing: 18 * leftPane.unit
        Line {
            objectName: "emptyFilterHeading"
            unit: leftPane.unit
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: Browse.emptyWords
            color: Tokens.textStrong
            size: 26
            weight: Font.DemiBold
        }
        Pill {
            id: emptyFilterBtn
            objectName: "gamesClearFilters"
            focus: !leftPane.noLibrary && listCells.count === 0
            anchors.horizontalCenter: parent.horizontalCenter
            controller: leftPane.controller
            unit: leftPane.unit
            button: PadGlyph.Accept
            label: Words.desktopClearFiltersLabel
            filled: true
            glows: false
            tall: 46
            glyphSide: 28
            labelSize: 15
            pixelScale: leftPane.pixelScale
            KeyNavigation.up: filterCyclePill
            onActivated: Actions.setFilter(filterItems.count > 0 ? filterItems.itemAt(0).key : "")
        }
    }

    // The counter bar: the sort in force and where the focus is in the list.
    Rectangle {
        visible: listCells.count > 0
        x: leftPane.listX
        y: leftPane.workFoot - leftPane.counterH + 6 * leftPane.unit
        width: leftPane.listW
        height: 1 * leftPane.unit
        color: ink.plateEdge
    }
    Item {
        id: sortWrap
        objectName: "gamesSort"
        visible: !leftPane.noLibrary
        x: leftPane.listX + 6 * leftPane.unit
        y: leftPane.workFoot - height
        width: Math.min(sortWords.implicitWidth, leftPane.listW - counterWords.width - 40 * leftPane.unit)
        height: 30 * leftPane.unit
        TapHandler { onTapped: Actions.stepSort(1) }
        Line {
            id: sortWords
            objectName: "gamesSortWords"
            unit: leftPane.unit
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width
            elide: Text.ElideRight
            text: Browse.sortLine.length > 0 ? Browse.sortLine : Words.desktopSortLabel
            capitalization: Font.AllUppercase
            color: Tokens.muted
            size: 13
            spacing: 0.06 * 13
        }
    }
    Line {
        id: counterWords
        objectName: "gamesCounter"
        visible: listCells.count > 0
        unit: leftPane.unit
        x: leftPane.listX + leftPane.listW - width - 6 * leftPane.unit
        y: leftPane.workFoot - 15 * leftPane.unit - height / 2
        text: Words.line([String(listCells.currentIndex + 1), String(listCells.count)])
        color: Tokens.text
        size: 13
        weight: Font.DemiBold
    }
}
