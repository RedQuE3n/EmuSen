pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import QtQml.Models
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Eclipse 2.0 Cores & BIOS 3-pane inline workbench: status/console rail, core selector, and details/options/firmware inspector.
FocusScope {
    id: root
    required property ToolModel tool
    required property int padFamily
    property real pixelScale: 1
    property int battery: -1
    property string clockText: ""
    signal backed()
    readonly property real boardHeight: 1200
    readonly property real unit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property bool isCores: root.tool.eclipseScreen === 1
    readonly property var view: root.isCores ? root.tool.eclipseState : null
    readonly property var labels: root.view?.labels ?? null
    readonly property var aside: root.view?.aside ?? null
    readonly property var inspector: root.aside?.inspector ?? null
    readonly property var statusPill: root.view?.statusPill ?? null
    readonly property int focusZone: root.isCores ? root.tool.eclipseFocusedZone : 1
    readonly property int focusedTopIndex: root.isCores ? root.tool.eclipseFilterIndex : 0
    readonly property int focusedConsoleIndex: root.isCores ? root.tool.eclipseFocusedIndex : -1
    readonly property int focusedAsideIndex: root.isCores ? root.tool.eclipseAuxIndex : -1
    readonly property string focusedAsideKey: root.isCores ? root.tool.eclipseFocusedKey : ""
    readonly property alias controller: frame.controller
    readonly property bool sheetOpen: frame.controller.sheetOpen
    objectName: "coresEclipse"
    property bool backdrop: root.tool.cardOpen || root.tool.asking

    readonly property real outerPadX: 56 * root.unit
    readonly property real paneTopY: 126 * root.unit
    readonly property real paneGap: 18 * root.unit
    readonly property real paneH: Math.max(200 * root.unit, root.height - root.paneTopY - 96 * root.unit)
    readonly property real contentW: Math.max(400 * root.unit, root.width - root.outerPadX * 2)
    readonly property real leftPaneW: Math.round(root.contentW * 0.21)
    readonly property real rightPaneW: Math.round(root.contentW * 0.34)
    readonly property real midPaneW: Math.max(220 * root.unit, root.contentW - root.leftPaneW - root.rightPaneW - root.paneGap * 2)

    EclipseListModel {
        id: cardsModel
        rows: root.isCores ? root.tool.eclipseRowsJson : ""
    }
    EclipseListModel {
        id: asideModel
        rows: root.isCores ? root.tool.eclipseAuxRowsJson : ""
    }

    component LibretroMark: Item {
        id: mark
        required property real side
        required property color light
        required property color dark
        width: mark.side * root.unit
        height: mark.side * root.unit
        Shape {
            width: 11
            height: 11
            scale: (mark.side * root.unit) / 11
            transformOrigin: Item.TopLeft
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: mark.light
                strokeColor: "transparent"
                PathSvg { path: Marks.badge }
            }
            ShapePath {
                fillColor: mark.dark
                strokeColor: "transparent"
                PathSvg { path: Marks.alien }
            }
        }
    }

    component CoreActionPill: Rectangle {
        id: btn
        required property string label
        property bool primary: false
        property bool danger: false
        signal triggered()
        height: 36 * root.unit
        width: btnText.implicitWidth + 24 * root.unit
        radius: 18 * root.unit
        color: btn.primary ? Kit.Tokens.accent : (btn.danger ? ThemeInk.errorFill : Kit.Tokens.inputSurface)
        border.width: btn.primary ? 0 : 1 * root.unit
        border.color: btn.danger ? Kit.Tokens.error : ThemeInk.pillBorder
        CardLine {
            id: btnText
            anchors.centerIn: parent
            unit: root.unit
            boardLine: true
            text: btn.label
            size: 14
            weight: Font.DemiBold
            color: btn.primary ? Kit.Tokens.overAccent : (btn.danger ? Kit.Tokens.error : Kit.Tokens.textStrong)
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: btn.triggered()
        }
    }

    onFocusedConsoleIndexChanged: {
        if (root.focusedConsoleIndex >= 0 && root.focusedConsoleIndex < cardsModel.count)
            consoleList.positionViewAtIndex(root.focusedConsoleIndex, ListView.Contain)
    }

    onFocusedAsideIndexChanged: {
        if (root.focusedAsideIndex >= 0 && root.focusedAsideIndex < asideModel.count)
            coreList.positionViewAtIndex(root.focusedAsideIndex, ListView.Contain)
    }

    Kit.Backdrop {
        objectName: "coresBackdrop"
        anchors.fill: parent
        ground: Kit.Tokens.surface
        pixelScale: root.pixelScale
    }

    EclipseLimbBackdrop {
        anchors.fill: parent
        unit: root.unit
        pixelScale: root.pixelScale
    }

    Kit.Frame {
        id: frame
        objectName: "coresEclipseFrame"
        anchors.fill: parent
        focus: true
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: root.padFamily
        controller.navigationShown: false
        controller.actionLines: root.view?.actionLines ?? ""
        Connections {
            target: frame.controller
            function onBackDeclined() { root.backed() }
            function onActionInvoked(key) { root.tool.eclipseActionKey(key) }
        }
        FocusScope {
            id: keyScope
            anchors.fill: parent
            focus: true
            Keys.onPressed: (event) => {
                if (event.key === Qt.Key_Up) { root.tool.eclipseNav(0); event.accepted = true }
                else if (event.key === Qt.Key_Down) { root.tool.eclipseNav(1); event.accepted = true }
                else if (event.key === Qt.Key_Left) { root.tool.eclipseNav(2); event.accepted = true }
                else if (event.key === Qt.Key_Right) { root.tool.eclipseNav(3); event.accepted = true }
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { root.tool.eclipseNav(4); event.accepted = true }
            }
        }
    }

    // Header bar with breadcrumb trail, live status pill, Update All button, battery, and clock.
    Item {
        objectName: "coresHeader"
        x: root.outerPadX
        y: 44 * root.unit
        width: root.contentW
        height: 62 * root.unit
        Item {
            objectName: "coresMark"
            x: 0
            y: (parent.height - height) / 2
            width: 34 * root.unit
            height: 34 * root.unit
            Shape {
                width: 34
                height: 34
                scale: root.unit
                transformOrigin: Item.TopLeft
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    fillColor: Kit.Tokens.accent
                    strokeColor: "transparent"
                    fillRule: ShapePath.OddEvenFill
                    PathSvg { path: Marks.menuCrescent }
                }
            }
        }
        Row {
            objectName: "coresTrail"
            x: 56 * root.unit
            y: (parent.height - height) / 2
            spacing: 14 * root.unit
            CardLine {
                objectName: "trailWords.0"
                unit: root.unit
                boardLine: true
                text: root.labels?.tools ?? ""
                size: 24
                weight: Font.Normal
                color: Kit.Tokens.muted
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.backed()
                }
            }
            CardLine {
                objectName: "trailSlash.0"
                unit: root.unit
                boardLine: true
                text: root.labels?.slash ?? ""
                size: 24
                weight: Font.Normal
                color: ThemeInk.dim
            }
            CardLine {
                objectName: "trailWords.1"
                unit: root.unit
                boardLine: true
                text: root.labels?.cores ?? ""
                size: 24
                weight: Font.DemiBold
                color: Kit.Tokens.textStrong
            }
        }
        Row {
            anchors.right: parent.right
            y: (parent.height - height) / 2
            spacing: 16 * root.unit
            Rectangle {
                id: statusPillBox
                objectName: "coresStatusPill"
                visible: root.statusPill?.visible === true
                anchors.verticalCenter: parent.verticalCenter
                height: 40 * root.unit
                width: statusLine.implicitWidth + 28 * root.unit
                radius: 20 * root.unit
                color: root.statusPill?.error ? ThemeInk.errorFill : Kit.Tokens.surfaceRaised
                border.width: 1.5 * root.unit
                border.color: root.statusPill?.error ? Kit.Tokens.error : ThemeInk.pillBorder
                CardLine {
                    id: statusLine
                    objectName: "coresStatusText"
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.statusPill?.text ?? ""
                    size: 16
                    weight: Font.Normal
                    color: root.statusPill?.error ? Kit.Tokens.error : Kit.Tokens.textStrong
                }
            }
            CoreActionPill {
                objectName: "coresUpdateAllBtn"
                visible: (root.view?.updateAllCount ?? 0) > 0
                anchors.verticalCenter: parent.verticalCenter
                primary: true
                label: root.view?.updateAllLabel ?? ""
                onTriggered: root.tool.eclipseActCode(12, "")
            }
            CardLine {
                objectName: "battery"
                anchors.verticalCenter: parent.verticalCenter
                visible: root.battery >= 0
                unit: root.unit
                boardLine: true
                text: root.battery >= 0 ? Words.percent(root.battery) : ""
                size: 20
                weight: Font.Normal
                color: Kit.Tokens.textStrong
            }
            CardLine {
                objectName: "clock"
                anchors.verticalCenter: parent.verticalCenter
                visible: root.clockText.length > 0
                unit: root.unit
                boardLine: true
                text: root.clockText
                size: 20
                weight: Font.DemiBold
                color: Kit.Tokens.textStrong
            }
        }
    }

    // 3-pane Pilot workbench container.
    Item {
        objectName: "coresWorkbench"
        x: root.outerPadX
        y: root.paneTopY
        width: root.contentW
        height: root.paneH

        // Pane 1 (Left): Status filters and console selector rail.
        Rectangle {
            id: leftPane
            objectName: "coresLeftPane"
            x: 0
            y: 0
            width: root.leftPaneW
            height: parent.height
            radius: 20 * root.unit
            color: ThemeInk.glass
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline

            Column {
                anchors.fill: parent
                anchors.margins: 16 * root.unit
                spacing: 8 * root.unit

                CardLine {
                    unit: root.unit
                    boardLine: true
                    text: root.labels?.statusFiltersHeading ?? ""
                    size: 13
                    weight: Font.DemiBold
                    spacing: 1.4
                    color: Kit.Tokens.muted
                }

                Column {
                    id: filterCol
                    width: parent.width
                    spacing: 5 * root.unit
                    Repeater {
                        model: root.view?.filters ?? []
                        Rectangle {
                            id: fRow
                            required property int index
                            required property var modelData
                            readonly property bool active: fRow.modelData.active === true
                            readonly property bool focused: root.focusZone === 0 && root.focusedTopIndex === fRow.index
                            objectName: "filterPill." + (fRow.modelData.key ?? fRow.index)
                            width: filterCol.width
                            height: 36 * root.unit
                            radius: 10 * root.unit
                            color: fRow.active ? Kit.Tokens.accent : (fRow.focused ? Kit.Tokens.surfaceRaised : "transparent")
                            border.width: fRow.focused ? 2 * root.unit : 0
                            border.color: Kit.Tokens.coronaColor
                            CardLine {
                                objectName: "filterWords." + (fRow.modelData.key ?? fRow.index)
                                anchors.left: parent.left
                                anchors.leftMargin: 12 * root.unit
                                anchors.right: parent.right
                                anchors.rightMargin: 12 * root.unit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: root.unit
                                boardLine: true
                                text: fRow.modelData.label ?? ""
                                size: 15
                                weight: fRow.active ? Font.DemiBold : Font.Normal
                                color: fRow.active ? Kit.Tokens.overAccent : (fRow.modelData.attention ? Kit.Tokens.attention : Kit.Tokens.text)
                                elide: Text.ElideRight
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.tool.eclipseChooseFilter(fRow.modelData.key ?? "")
                            }
                        }
                    }

                    Rectangle {
                        objectName: "coresViewButton"
                        readonly property bool focused: root.focusZone === 0 && root.focusedTopIndex === (root.view?.filters?.length ?? 0)
                        width: filterCol.width
                        height: 36 * root.unit
                        radius: 10 * root.unit
                        color: root.view?.showingRemaining === true ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                        border.width: focused ? 2 * root.unit : 1 * root.unit
                        border.color: focused ? Kit.Tokens.coronaColor : ThemeInk.hairline
                        CardLine {
                            objectName: "viewLabel"
                            anchors.left: parent.left
                            anchors.leftMargin: 12 * root.unit
                            anchors.right: parent.right
                            anchors.rightMargin: 12 * root.unit
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: root.view?.viewLabel ?? ""
                            size: 14
                            weight: Font.Medium
                            color: Kit.Tokens.textStrong
                            elide: Text.ElideRight
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseToggleView()
                        }
                    }
                }

                CardLine {
                    unit: root.unit
                    boardLine: true
                    text: root.view?.consolesHeading ?? ""
                    size: 13
                    weight: Font.DemiBold
                    spacing: 1.4
                    color: Kit.Tokens.muted
                }

                ListView {
                    id: consoleList
                    objectName: "coresConsoleList"
                    width: parent.width
                    height: Math.max(80 * root.unit, leftPane.height - filterCol.height - 96 * root.unit)
                    clip: true
                    spacing: 5 * root.unit
                    boundsBehavior: Flickable.StopAtBounds
                    model: cardsModel
                    delegate: Rectangle {
                        id: cRow
                        required property int index
                        required property var model
                        readonly property var item: cRow.model.item
                        readonly property bool selected: root.focusedConsoleIndex === cRow.index
                        readonly property bool focused: root.focusZone === 1 && cRow.selected
                        objectName: "consoleRow." + cRow.index
                        width: consoleList.width
                        height: 44 * root.unit
                        radius: 10 * root.unit
                        color: cRow.focused ? Kit.Tokens.accent : (cRow.selected ? Kit.Tokens.surfaceRaised : "transparent")
                        border.width: cRow.selected && !cRow.focused ? 1.5 * root.unit : 0
                        border.color: ThemeInk.accentSoft

                        Row {
                            anchors.fill: parent
                            anchors.leftMargin: 10 * root.unit
                            anchors.rightMargin: 10 * root.unit
                            spacing: 9 * root.unit

                            Item {
                                anchors.verticalCenter: parent.verticalCenter
                                width: 18 * root.unit
                                height: 18 * root.unit
                                CardPlanet {
                                    anchors.fill: parent
                                    visible: (cRow.item.planet ?? -2) >= 0
                                    unit: root.unit
                                    planet: cRow.item.planet ?? 0
                                    side: 18
                                    glowBlur: 6
                                    glowSpread: 1
                                    glowAlpha: 0.4
                                    pixelScale: root.pixelScale
                                }
                                LibretroMark {
                                    anchors.fill: parent
                                    visible: (cRow.item.planet ?? -2) === -1
                                    side: 18
                                    light: cRow.focused ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                    dark: cRow.focused ? Kit.Tokens.accent : Kit.Tokens.surface
                                }
                            }

                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 42 * root.unit
                                spacing: 1 * root.unit
                                CardLine {
                                    objectName: "consoleName." + cRow.index
                                    width: parent.width
                                    unit: root.unit
                                    boardLine: true
                                    text: cRow.item.railTitle ?? ""
                                    size: 14.5
                                    weight: cRow.selected ? Font.DemiBold : Font.Normal
                                    color: cRow.focused ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                    elide: Text.ElideRight
                                }
                                CardLine {
                                    objectName: "consoleMaker." + cRow.index
                                    width: parent.width
                                    unit: root.unit
                                    boardLine: true
                                    text: cRow.item.makerLine ?? ""
                                    size: 11
                                    color: cRow.focused ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                    elide: Text.ElideRight
                                }
                            }

                            Rectangle {
                                visible: (cRow.item.flag ?? "").length > 0
                                anchors.verticalCenter: parent.verticalCenter
                                width: 8 * root.unit
                                height: 8 * root.unit
                                radius: 4 * root.unit
                                color: cRow.item.flagRose ? Kit.Tokens.attention : Kit.Tokens.coronaColor
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                root.tool.eclipseFocusZoneCode(1)
                                root.tool.eclipseFocusConsole(cRow.item.console ?? "")
                            }
                        }
                    }
                }
            }
        }

        // Pane 2 (Middle): Core selector cards for the active console.
        Rectangle {
            id: midPane
            objectName: "coresMiddlePane"
            x: root.leftPaneW + root.paneGap
            y: 0
            width: root.midPaneW
            height: parent.height
            radius: 20 * root.unit
            color: ThemeInk.glass
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline

            Column {
                anchors.fill: parent
                anchors.margins: 20 * root.unit
                spacing: 14 * root.unit

                Row {
                    id: midHead
                    width: parent.width
                    spacing: 14 * root.unit
                    Item {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 40 * root.unit
                        height: 40 * root.unit
                        CardPlanet {
                            anchors.fill: parent
                            visible: (root.aside?.consolePlanet ?? -2) >= 0
                            unit: root.unit
                            planet: root.aside?.consolePlanet ?? 0
                            side: 40
                            glowBlur: 12
                            glowSpread: 2
                            glowAlpha: 0.45
                            pixelScale: root.pixelScale
                        }
                        LibretroMark {
                            anchors.fill: parent
                            visible: (root.aside?.consolePlanet ?? -2) === -1
                            side: 40
                            light: Kit.Tokens.muted
                            dark: Kit.Tokens.surface
                        }
                    }
                    Column {
                        width: parent.width - 54 * root.unit
                        spacing: 3 * root.unit
                        CardLine {
                            objectName: "asideHeading"
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: root.aside?.headingCores ?? ""
                            size: 24
                            weight: Font.Bold
                            color: Kit.Tokens.textStrong
                            elide: Text.ElideRight
                        }
                        CardLine {
                            objectName: "asideEyebrow"
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: root.aside?.activeDefaultLine ?? ""
                            size: 14
                            weight: Font.Normal
                            color: Kit.Tokens.muted
                            elide: Text.ElideRight
                        }
                    }
                }

                Rectangle {
                    width: parent.width
                    height: 1 * root.unit
                    color: ThemeInk.hairline
                }

                ListView {
                    id: coreList
                    objectName: "coresListView"
                    width: parent.width
                    height: Math.max(100 * root.unit, midPane.height - midHead.height - 60 * root.unit)
                    clip: true
                    spacing: 10 * root.unit
                    boundsBehavior: Flickable.StopAtBounds
                    model: asideModel
                    delegate: Item {
                        id: coreRow
                        required property int index
                        required property var model
                        readonly property var item: coreRow.model.item
                        readonly property int kind: coreRow.item.kind ?? 0
                        readonly property bool isSelected: (coreRow.kind === 2 || coreRow.kind === 3) && (coreRow.item.key ?? "") === root.focusedAsideKey
                        readonly property bool isFocused: root.focusZone === 2 && coreRow.isSelected
                        width: coreList.width
                        height: coreRow.kind === 0 ? 28 * root.unit : (coreRow.kind === 1 || coreRow.kind === 4) ? 38 * root.unit : 92 * root.unit

                        CardLine {
                            visible: coreRow.kind === 0
                            objectName: coreRow.item.objectName ?? ""
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: (coreRow.item.text ?? "").toUpperCase()
                            size: 13
                            weight: Font.DemiBold
                            spacing: 1.4
                            color: Kit.Tokens.muted
                        }

                        CardLine {
                            visible: coreRow.kind === 1 || coreRow.kind === 4
                            objectName: coreRow.item.objectName ?? ""
                            width: parent.width
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: coreRow.item.text ?? ""
                            size: 14
                            color: Kit.Tokens.muted
                            wrapMode: Text.WordWrap
                            maximumLineCount: 2
                        }

                        Rectangle {
                            visible: coreRow.kind === 2 || coreRow.kind === 3
                            objectName: coreRow.item.objectName ?? ""
                            anchors.fill: parent
                            radius: 14 * root.unit
                            color: coreRow.isSelected ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                            border.width: coreRow.isFocused ? 2.5 * root.unit : (coreRow.isSelected ? 1.5 * root.unit : 1 * root.unit)
                            border.color: coreRow.isFocused ? Kit.Tokens.coronaColor : (coreRow.isSelected ? ThemeInk.accentSoft : ThemeInk.hairline)

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    root.tool.eclipseFocusZoneCode(2)
                                    root.tool.eclipseFocusCore(coreRow.item.key ?? "")
                                }
                            }

                            Row {
                                anchors.fill: parent
                                anchors.leftMargin: 14 * root.unit
                                anchors.rightMargin: 14 * root.unit
                                spacing: 12 * root.unit

                                Item {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 30 * root.unit
                                    height: 30 * root.unit
                                    CardPlanet {
                                        anchors.fill: parent
                                        visible: coreRow.kind === 2 && (coreRow.item.planet ?? -2) >= 0
                                        unit: root.unit
                                        planet: coreRow.item.planet ?? 0
                                        side: 30
                                        glowBlur: 8
                                        glowSpread: 1
                                        glowAlpha: 0.4
                                        pixelScale: root.pixelScale
                                    }
                                    LibretroMark {
                                        anchors.fill: parent
                                        visible: coreRow.kind === 3 || (coreRow.item.planet ?? -2) < 0
                                        side: 28
                                        light: Kit.Tokens.muted
                                        dark: Kit.Tokens.surface
                                    }
                                }

                                Column {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.max(120 * root.unit, parent.width - coreBtnRow.width - 56 * root.unit)
                                    spacing: 4 * root.unit

                                    Row {
                                        width: parent.width
                                        spacing: 8 * root.unit
                                        CardLine {
                                            objectName: coreRow.item.nameObjectName ?? ""
                                            anchors.verticalCenter: parent.verticalCenter
                                            unit: root.unit
                                            boardLine: true
                                            text: coreRow.item.name ?? ""
                                            size: 18
                                            weight: Font.DemiBold
                                            color: Kit.Tokens.textStrong
                                        }
                                        CoreSymbol {
                                            anchors.verticalCenter: parent.verticalCenter
                                            name: coreRow.item.name ?? ""
                                            libretro: coreRow.item.libretro === true
                                            unit: root.unit
                                            side: 15
                                            fallbackInk: Kit.Tokens.textStrong
                                            cut: Kit.Tokens.surfaceRaised
                                        }
                                        Rectangle {
                                            visible: coreRow.kind === 2 && (coreRow.item.badge ?? "").length > 0
                                            anchors.verticalCenter: parent.verticalCenter
                                            height: 22 * root.unit
                                            width: bdgTxt.implicitWidth + 14 * root.unit
                                            radius: 11 * root.unit
                                            color: coreRow.item.badgeRose ? ThemeInk.attentionFill : ThemeInk.successFill
                                            CardLine {
                                                id: bdgTxt
                                                anchors.centerIn: parent
                                                unit: root.unit
                                                boardLine: true
                                                text: coreRow.item.badge ?? ""
                                                size: 11
                                                weight: Font.DemiBold
                                                color: coreRow.item.badgeRose ? Kit.Tokens.attention : Kit.Tokens.success
                                            }
                                        }
                                        Rectangle {
                                            visible: coreRow.kind === 2 && coreRow.item.hasUpdate === true
                                            anchors.verticalCenter: parent.verticalCenter
                                            height: 22 * root.unit
                                            width: updTxt.implicitWidth + 14 * root.unit
                                            radius: 11 * root.unit
                                            color: ThemeInk.attentionFill
                                            CardLine {
                                                id: updTxt
                                                anchors.centerIn: parent
                                                unit: root.unit
                                                boardLine: true
                                                text: root.labels?.updateReadyTag ?? ""
                                                size: 11
                                                weight: Font.DemiBold
                                                color: Kit.Tokens.coronaColor
                                            }
                                        }
                                        CardLine {
                                            visible: coreRow.kind === 3 && (coreRow.item.size ?? "").length > 0
                                            objectName: coreRow.item.sizeObjectName ?? ""
                                            anchors.verticalCenter: parent.verticalCenter
                                            unit: root.unit
                                            boardLine: true
                                            text: coreRow.item.size ?? ""
                                            size: 12
                                            family: Kit.Tokens.faceCode
                                            color: Kit.Tokens.muted
                                        }
                                    }

                                    CardLine {
                                        objectName: coreRow.item.subObjectName ?? ""
                                        width: parent.width
                                        unit: root.unit
                                        boardLine: true
                                        text: coreRow.kind === 2 ? (coreRow.item.subtitle ?? "") : (coreRow.item.description ?? "")
                                        size: 14
                                        color: Kit.Tokens.muted
                                        elide: Text.ElideRight
                                    }
                                }

                                Row {
                                    id: coreBtnRow
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 8 * root.unit
                                    CoreActionPill {
                                        visible: coreRow.kind === 2 && coreRow.item.canApprove === true
                                        primary: true
                                        label: root.labels?.approveBtn ?? ""
                                        onTriggered: root.tool.eclipseActCode(11, coreRow.item.key ?? "")
                                    }
                                    CoreActionPill {
                                        visible: coreRow.kind === 2 && coreRow.item.canDefault === true
                                        label: root.labels?.makeDefaultBtn ?? ""
                                        onTriggered: root.tool.eclipseActCode(2, coreRow.item.key ?? "")
                                    }
                                    CoreActionPill {
                                        visible: coreRow.kind === 2 && coreRow.item.canUpdate === true
                                        primary: true
                                        label: root.labels?.updateBtn ?? ""
                                        onTriggered: root.tool.eclipseActCode(1, coreRow.item.key ?? "")
                                    }
                                    CoreActionPill {
                                        visible: coreRow.kind === 3
                                        primary: true
                                        label: root.labels?.installBtn ?? ""
                                        onTriggered: root.tool.eclipseActCode(4, coreRow.item.key ?? "")
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Pane 3 (Right): Core Details, SHA-256, Verify/Rollback/Open Folder, Inline Core Options, and Firmware/BIOS.
        Rectangle {
            id: rightPane
            objectName: "coresInspectorPane"
            x: root.leftPaneW + root.midPaneW + root.paneGap * 2
            y: 0
            width: root.rightPaneW
            height: parent.height
            radius: 20 * root.unit
            color: ThemeInk.glass
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline

            Flickable {
                anchors.fill: parent
                anchors.margins: 18 * root.unit
                clip: true
                contentWidth: width
                contentHeight: inspectorCol.implicitHeight
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: inspectorCol
                    width: parent.width
                    spacing: 12 * root.unit

                    Item {
                        width: parent.width
                        height: 28 * root.unit
                        CardLine {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: root.labels?.detailsHeading ?? ""
                            size: 13
                            weight: Font.DemiBold
                            spacing: 1.4
                            color: Kit.Tokens.muted
                        }
                        Rectangle {
                            visible: (root.inspector?.trustBadge ?? "").length > 0
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            height: 24 * root.unit
                            width: trustTxt.implicitWidth + 16 * root.unit
                            radius: 12 * root.unit
                            color: root.inspector?.trustOk === true ? ThemeInk.successFill : ThemeInk.attentionFill
                            CardLine {
                                id: trustTxt
                                objectName: "inspectorTrustBadge"
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: root.inspector?.trustBadge ?? ""
                                size: 12
                                weight: Font.DemiBold
                                color: root.inspector?.trustOk === true ? Kit.Tokens.success : Kit.Tokens.attention
                            }
                        }
                    }

                    // Provenance & SHA-256 summary card.
                    Rectangle {
                        width: parent.width
                        height: metaCol.implicitHeight + 22 * root.unit
                        radius: 14 * root.unit
                        color: Kit.Tokens.surfaceRaised
                        border.width: 1 * root.unit
                        border.color: ThemeInk.hairline
                        Column {
                            id: metaCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 11 * root.unit
                            spacing: 7 * root.unit

                            Row {
                                width: parent.width
                                spacing: 6 * root.unit
                                CardLine {
                                    objectName: "inspectorCoreName"
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.min(implicitWidth, parent.width - (inspCoreSym.visible ? inspCoreSym.width + parent.spacing : 0))
                                    unit: root.unit
                                    boardLine: true
                                    text: root.inspector?.name ?? ""
                                    size: 17
                                    weight: Font.Bold
                                    color: Kit.Tokens.textStrong
                                    elide: Text.ElideRight
                                }
                                CoreSymbol {
                                    id: inspCoreSym
                                    objectName: "inspectorCoreSymbol"
                                    anchors.verticalCenter: parent.verticalCenter
                                    name: root.inspector?.name ?? ""
                                    libretro: root.inspector?.libretro === true
                                    unit: root.unit
                                    side: 15
                                    fallbackInk: Kit.Tokens.textStrong
                                    cut: Kit.Tokens.surfaceRaised
                                }
                            }
                            CardLine {
                                width: parent.width
                                unit: root.unit
                                boardLine: true
                                text: root.inspector?.licenceLine ?? ""
                                size: 13
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                            }
                            CardLine {
                                width: parent.width
                                unit: root.unit
                                boardLine: true
                                text: root.inspector?.buildLine ?? ""
                                size: 13
                                family: Kit.Tokens.faceCode
                                color: ThemeInk.body
                                elide: Text.ElideRight
                            }
                            CardLine {
                                objectName: "inspectorSha256"
                                width: parent.width
                                unit: root.unit
                                boardLine: true
                                text: root.inspector?.shaLine ?? ""
                                size: 13
                                family: Kit.Tokens.faceCode
                                color: Kit.Tokens.coronaColor
                                elide: Text.ElideRight
                            }
                            CardLine {
                                visible: (root.inspector?.sandboxPerms ?? "").length > 0
                                width: parent.width
                                unit: root.unit
                                boardLine: true
                                text: root.inspector?.sandboxPerms ?? ""
                                size: 12
                                color: Kit.Tokens.muted
                                wrapMode: Text.WordWrap
                            }
                        }
                    }

                    // Inline Verify Hash, Roll Back, Open Folder, Remove actions.
                    Flow {
                        width: parent.width
                        spacing: 8 * root.unit
                        CoreActionPill {
                            objectName: "inspectorVerifyBtn"
                            visible: root.inspector?.canVerify === true
                            label: root.labels?.verifyHashBtn ?? ""
                            onTriggered: root.tool.eclipseActCode(5, root.inspector?.key ?? "")
                        }
                        CoreActionPill {
                            objectName: "inspectorRollbackBtn"
                            visible: root.inspector?.hasRollback === true
                            label: root.labels?.rollbackBtn ?? ""
                            onTriggered: root.tool.eclipseActCode(6, root.inspector?.key ?? "")
                        }
                        CoreActionPill {
                            objectName: "inspectorOpenFolderBtn"
                            visible: (root.inspector?.binaryFolder ?? "").length > 0
                            label: root.labels?.openFolderBtn ?? ""
                            onTriggered: root.tool.eclipseActCode(7, root.inspector?.key ?? "")
                        }
                        CoreActionPill {
                            objectName: "inspectorRemoveBtn"
                            visible: root.inspector?.canRemove === true
                            danger: true
                            label: root.labels?.removePill ?? ""
                            onTriggered: root.tool.eclipseActCode(3, root.inspector?.key ?? "")
                        }
                    }

                    // Inline Core Options section.
                    Item {
                        width: parent.width
                        height: 36 * root.unit
                        CardLine {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: root.inspector?.optionsHeading ?? ""
                            size: 13
                            weight: Font.DemiBold
                            spacing: 1.4
                            color: Kit.Tokens.muted
                        }
                        CoreActionPill {
                            objectName: "inspectorCoreOptionsBtn"
                            visible: (root.inspector?.key ?? "").length > 0
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            label: root.labels?.coreOptionsBtn ?? ""
                            onTriggered: root.tool.eclipseActCode(13, root.inspector?.key ?? "")
                        }
                    }

                    CardLine {
                        visible: (root.inspector?.options?.length ?? 0) === 0
                        width: parent.width
                        unit: root.unit
                        boardLine: true
                        text: root.inspector?.optionsEmptyNote ?? ""
                        size: 13
                        color: ThemeInk.dim
                        wrapMode: Text.WordWrap
                    }

                    Column {
                        objectName: "inspectorOptionsList"
                        width: parent.width
                        spacing: 6 * root.unit
                        Repeater {
                            model: root.inspector?.options ?? []
                            Rectangle {
                                id: optRow
                                required property int index
                                required property var modelData
                                objectName: "coreOptionRow." + optRow.index
                                width: parent.width
                                height: 42 * root.unit
                                radius: 10 * root.unit
                                color: Kit.Tokens.inputSurface
                                border.width: 1 * root.unit
                                border.color: ThemeInk.hairline
                                CardLine {
                                    anchors.left: parent.left
                                    anchors.leftMargin: 12 * root.unit
                                    anchors.right: optBadge.left
                                    anchors.rightMargin: 8 * root.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: root.unit
                                    boardLine: true
                                    text: optRow.modelData.label ?? ""
                                    size: 14
                                    weight: Font.Medium
                                    color: Kit.Tokens.textStrong
                                    elide: Text.ElideRight
                                }
                                Rectangle {
                                    id: optBadge
                                    anchors.right: parent.right
                                    anchors.rightMargin: 10 * root.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: 26 * root.unit
                                    width: optValTxt.implicitWidth + 18 * root.unit
                                    radius: 13 * root.unit
                                    color: optRow.modelData.isSwitch && optRow.modelData.isOn ? ThemeInk.successFill : ThemeInk.attentionFill
                                    CardLine {
                                        id: optValTxt
                                        objectName: "coreOptionValue." + optRow.index
                                        anchors.centerIn: parent
                                        unit: root.unit
                                        boardLine: true
                                        text: optRow.modelData.valuePill ?? ""
                                        size: 12
                                        weight: Font.DemiBold
                                        color: optRow.modelData.isSwitch && optRow.modelData.isOn ? Kit.Tokens.success : Kit.Tokens.coronaColor
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    enabled: optRow.modelData.locked !== true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.tool.eclipseActCode(8, optRow.modelData.key ?? "")
                                }
                            }
                        }
                    }

                    // Inline Firmware / BIOS section.
                    Item {
                        width: parent.width
                        height: 30 * root.unit
                        CardLine {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: root.labels?.firmwareHeading ?? ""
                            size: 13
                            weight: Font.DemiBold
                            spacing: 1.4
                            color: Kit.Tokens.muted
                        }
                        Row {
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6 * root.unit
                            CoreActionPill {
                                objectName: "inspectorFwCheckBtn"
                                label: root.labels?.checkAgainBtn ?? ""
                                onTriggered: root.tool.eclipseActCode(9, "")
                            }
                            CoreActionPill {
                                objectName: "inspectorFwFolderBtn"
                                visible: (root.inspector?.firmwareFolder ?? "").length > 0
                                label: root.labels?.openFolderBtn ?? ""
                                onTriggered: root.tool.eclipseActCode(10, "")
                            }
                        }
                    }

                    CardLine {
                        visible: (root.inspector?.firmware?.length ?? 0) === 0
                        width: parent.width
                        unit: root.unit
                        boardLine: true
                        text: root.inspector?.firmwareEmptyNote ?? ""
                        size: 13
                        color: ThemeInk.dim
                        wrapMode: Text.WordWrap
                    }

                    Column {
                        objectName: "inspectorFirmwareList"
                        width: parent.width
                        spacing: 6 * root.unit
                        Repeater {
                            model: root.inspector?.firmware ?? []
                            Rectangle {
                                id: fwRow
                                required property int index
                                required property var modelData
                                objectName: "coreFirmwareRow." + fwRow.index
                                width: parent.width
                                height: 54 * root.unit
                                radius: 10 * root.unit
                                color: Kit.Tokens.inputSurface
                                border.width: 1 * root.unit
                                border.color: fwRow.modelData.missing === true ? Kit.Tokens.error : ThemeInk.hairline
                                Column {
                                    anchors.left: parent.left
                                    anchors.leftMargin: 12 * root.unit
                                    anchors.right: fwPill.left
                                    anchors.rightMargin: 8 * root.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 2 * root.unit
                                    CardLine {
                                        width: parent.width
                                        unit: root.unit
                                        boardLine: true
                                        text: fwRow.modelData.file ?? ""
                                        size: 13
                                        weight: Font.DemiBold
                                        family: Kit.Tokens.faceCode
                                        color: Kit.Tokens.textStrong
                                        elide: Text.ElideRight
                                    }
                                    CardLine {
                                        width: parent.width
                                        unit: root.unit
                                        boardLine: true
                                        text: fwRow.modelData.note ?? ""
                                        size: 12
                                        color: Kit.Tokens.muted
                                        elide: Text.ElideRight
                                    }
                                }
                                Rectangle {
                                    id: fwPill
                                    anchors.right: parent.right
                                    anchors.rightMargin: 10 * root.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: 24 * root.unit
                                    width: fwStatTxt.implicitWidth + 14 * root.unit
                                    radius: 12 * root.unit
                                    color: fwRow.modelData.ok === true ? ThemeInk.successFill : (fwRow.modelData.missing === true ? ThemeInk.errorFill : Kit.Tokens.surfaceRaised)
                                    CardLine {
                                        id: fwStatTxt
                                        objectName: "coreFirmwareStatus." + fwRow.index
                                        anchors.centerIn: parent
                                        unit: root.unit
                                        boardLine: true
                                        text: fwRow.modelData.status ?? ""
                                        size: 11
                                        weight: Font.DemiBold
                                        color: fwRow.modelData.ok === true ? Kit.Tokens.success : (fwRow.modelData.missing === true ? Kit.Tokens.error : Kit.Tokens.muted)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Bottom help bar and active selection counter.
    Item {
        objectName: "coresFooter"
        x: root.outerPadX
        y: root.height - 64 * root.unit
        width: root.contentW
        height: 44 * root.unit
        EclipseBoardHelpBar {
            id: helpRow
            objectName: "coresHelp"
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            unit: root.unit
            padFamily: root.padFamily
            entriesJson: root.isCores ? root.tool.eclipseHelp : ""
        }
        CardLine {
            objectName: "coresSummary"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            unit: root.unit
            boardLine: true
            text: root.tool.eclipseCounter
            size: 16
            color: Kit.Tokens.muted
        }
    }
}
