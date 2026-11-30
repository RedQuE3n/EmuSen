pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Eclipse 2.0 Library Manager 3-pane workbench: vertical Systems rail, findings table + mark bar, and read-only inspector with actions.
FocusScope {
    id: root
    objectName: "libraryEclipse"
    required property ToolModel tool
    required property int padFamily
    property real pixelScale: 1
    property int battery: -1
    property string clockText: ""
    signal backed()

    readonly property real boardHeight: 1200
    readonly property real unit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property bool activeScreen: root.tool.eclipseScreen === 4
    readonly property var stateObj: root.activeScreen ? root.tool.eclipseState : null
    readonly property var inspectorObj: root.stateObj?.aside ?? null
    readonly property int currentRow: root.activeScreen ? root.tool.eclipseFocusedIndex : -1
    readonly property alias controller: libFrame.controller
    readonly property bool sheetOpen: libFrame.controller.sheetOpen

    readonly property real marginX: 56 * root.unit
    readonly property real innerW: Math.max(480 * root.unit, root.width - root.marginX * 2)
    readonly property real leftW: 256 * root.unit
    readonly property real rightW: 472 * root.unit
    readonly property real gap: 16 * root.unit
    readonly property real centerW: Math.max(300 * root.unit, root.innerW - root.leftW - root.rightW - root.gap * 2)
    readonly property real bodyTop: 146 * root.unit
    readonly property real bodyH: Math.max(200 * root.unit, root.height - root.bodyTop - 74 * root.unit)

    EclipseListModel {
        id: findingsModel
        rows: root.activeScreen ? root.tool.eclipseRowsJson : ""
    }

    onCurrentRowChanged: {
        if (root.currentRow >= 0 && root.currentRow < findingsModel.count)
            findingsList.positionViewAtIndex(root.currentRow, ListView.Contain)
    }

    Binding {
        target: libFrame.controller
        property: "sheetOpen"
        value: false
        when: !root.activeScreen
        restoreMode: Binding.RestoreNone
    }

    Kit.Backdrop {
        objectName: "libraryBackdrop"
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
        id: libFrame
        objectName: "libraryEclipseFrame"
        anchors.fill: parent
        focus: true
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: root.padFamily
        controller.navigationShown: false
        controller.actionLines: root.stateObj?.actionLines ?? ""
        Connections {
            target: libFrame.controller
            function onBackDeclined() { root.backed() }
            function onActionInvoked(key) { root.tool.eclipseActionKey(key) }
        }
        FocusScope {
            anchors.fill: parent
            focus: true
            Keys.onUpPressed: (e) => { root.tool.eclipseNav(0); e.accepted = true }
            Keys.onDownPressed: (e) => { root.tool.eclipseNav(1); e.accepted = true }
            Keys.onLeftPressed: (e) => { root.tool.eclipseNav(2); e.accepted = true }
            Keys.onRightPressed: (e) => { root.tool.eclipseNav(3); e.accepted = true }
            Keys.onReturnPressed: (e) => { root.tool.eclipseNav(4); e.accepted = true }
            Keys.onEnterPressed: (e) => { root.tool.eclipseNav(4); e.accepted = true }
            Keys.onPressed: (e) => {
                if (e.key === Qt.Key_PageUp) { root.tool.eclipseNav(5); e.accepted = true }
                else if (e.key === Qt.Key_PageDown) { root.tool.eclipseNav(6); e.accepted = true }
            }
        }
    }

    // Compact header bar (no oversized hero title).
    Item {
        objectName: "libraryHeader"
        x: root.marginX
        y: 34 * root.unit
        width: root.innerW
        height: 50 * root.unit
        Row {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: 16 * root.unit
            Item {
                objectName: "toolMark"
                anchors.verticalCenter: parent.verticalCenter
                width: 30 * root.unit
                height: 30 * root.unit
                Shape {
                    width: 34
                    height: 34
                    scale: parent.width / 34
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
                objectName: "toolTrail"
                anchors.verticalCenter: parent.verticalCenter
                spacing: 12 * root.unit
                Repeater {
                    model: root.stateObj?.trail ?? []
                    Row {
                        id: lCrumb
                        required property var modelData
                        spacing: 12 * root.unit
                        CardLine {
                            objectName: lCrumb.modelData.objectName ?? ""
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: lCrumb.modelData.label ?? ""
                            size: 22
                            weight: lCrumb.modelData.current ? Font.DemiBold : Font.Normal
                            color: lCrumb.modelData.current ? Kit.Tokens.textStrong : Kit.Tokens.muted
                            MouseArea {
                                visible: !lCrumb.modelData.current
                                anchors.fill: parent
                                onClicked: root.backed()
                            }
                        }
                        CardLine {
                            objectName: lCrumb.modelData.slashObjectName ?? ""
                            visible: (lCrumb.modelData.slashObjectName ?? "").length > 0
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: lCrumb.modelData.slash ?? ""
                            size: 22
                            color: ThemeInk.dim
                        }
                    }
                }
            }
            CardLine {
                objectName: "toolSubtitle"
                anchors.verticalCenter: parent.verticalCenter
                visible: (root.stateObj?.subtitle ?? "").length > 0
                unit: root.unit
                boardLine: true
                text: root.stateObj?.subtitle ?? ""
                size: 15
                color: Kit.Tokens.muted
            }
        }
        Rectangle {
            objectName: "statusPill"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: root.battery >= 0 || root.clockText.length > 0
            height: 44 * root.unit
            width: lStatRow.implicitWidth + 32 * root.unit
            radius: 22 * root.unit
            color: ThemeInk.glass
            Row {
                id: lStatRow
                anchors.centerIn: parent
                spacing: 16 * root.unit
                CardLine {
                    objectName: "battery"
                    visible: root.battery >= 0
                    unit: root.unit
                    boardLine: true
                    text: root.battery + (root.stateObj?.percentSuffix ?? "")
                    size: 19
                    color: Kit.Tokens.textStrong
                }
                CardLine {
                    objectName: "clock"
                    visible: root.clockText.length > 0
                    unit: root.unit
                    boardLine: true
                    text: root.clockText
                    size: 19
                    weight: Font.DemiBold
                    color: Kit.Tokens.textStrong
                }
            }
        }
    }

    // Top action bar: Check Every Dump, Find Duplicates, Scan New Files, Sort cycler, and Read-Only badge.
    Rectangle {
        objectName: "libraryTopActionBar"
        x: root.marginX
        y: 92 * root.unit
        width: root.innerW
        height: 44 * root.unit
        radius: 14 * root.unit
        color: Kit.Tokens.surfaceRaised
        border.width: 1 * root.unit
        border.color: ThemeInk.hairline
        Row {
            anchors.left: parent.left
            anchors.leftMargin: 10 * root.unit
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8 * root.unit
            Rectangle {
                objectName: "libCheckEveryDumpBtn"
                height: 30 * root.unit
                width: chkTxt.implicitWidth + 22 * root.unit
                radius: 15 * root.unit
                color: Kit.Tokens.accent
                CardLine {
                    id: chkTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.stateObj?.ui?.checkLabel ?? ""
                    size: 13
                    weight: Font.DemiBold
                    color: Kit.Tokens.overAccent
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(8, "")
                }
            }
            Rectangle {
                objectName: "libFindDupsBtn"
                height: 30 * root.unit
                width: dupTxt.implicitWidth + 22 * root.unit
                radius: 15 * root.unit
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    id: dupTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.stateObj?.ui?.dupsLabel ?? ""
                    size: 13
                    weight: Font.DemiBold
                    color: Kit.Tokens.textStrong
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(9, "")
                }
            }
            Rectangle {
                objectName: "libScanNewBtn"
                height: 30 * root.unit
                width: scnTxt.implicitWidth + 22 * root.unit
                radius: 15 * root.unit
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    id: scnTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.stateObj?.ui?.scanLabel ?? ""
                    size: 13
                    weight: Font.DemiBold
                    color: Kit.Tokens.textStrong
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(10, "")
                }
            }
            Rectangle {
                objectName: "libSortBtn"
                height: 30 * root.unit
                width: srtTxt.implicitWidth + 22 * root.unit
                radius: 15 * root.unit
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    id: srtTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.stateObj?.ui?.sortButtonLabel ?? ""
                    size: 13
                    weight: Font.DemiBold
                    color: Kit.Tokens.coronaColor
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(11, "")
                }
            }
        }
        Rectangle {
            anchors.right: parent.right
            anchors.rightMargin: 10 * root.unit
            anchors.verticalCenter: parent.verticalCenter
            height: 26 * root.unit
            width: roTxt.implicitWidth + 18 * root.unit
            radius: 13 * root.unit
            color: ThemeInk.successFill
            CardLine {
                id: roTxt
                anchors.centerIn: parent
                unit: root.unit
                boardLine: true
                text: root.stateObj?.ui?.readOnlyLabel ?? ""
                size: 12
                weight: Font.DemiBold
                color: Kit.Tokens.success
            }
        }
    }

    // LEFT PANE: Vertical Systems (N) sidebar rail.
    Rectangle {
        id: libSysRail
        objectName: "libConsoleFilterBar"
        x: root.marginX
        y: root.bodyTop
        width: root.leftW
        height: root.bodyH
        radius: 18 * root.unit
        color: Kit.Tokens.inputSurface
        border.width: 1 * root.unit
        border.color: ThemeInk.hairline
        Column {
            anchors.fill: parent
            anchors.margins: 12 * root.unit
            spacing: 8 * root.unit
            CardLine {
                objectName: "libSystemsHeading"
                width: parent.width
                unit: root.unit
                boardLine: true
                text: root.stateObj?.ui?.systemsRailHeading ?? ""
                size: 12
                weight: Font.Bold
                spacing: 1.4
                color: Kit.Tokens.muted
            }
            Flickable {
                width: parent.width
                height: Math.max(40 * root.unit, parent.height - 26 * root.unit)
                contentWidth: width
                contentHeight: libSysCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: libSysCol
                    width: parent.width
                    spacing: 4 * root.unit
                    Repeater {
                        model: root.stateObj?.consoleFilters ?? []
                        Rectangle {
                            id: conItem
                            required property var modelData
                            readonly property bool active: conItem.modelData.active === true
                            objectName: conItem.modelData.objectName ?? ""
                            width: parent.width
                            height: 36 * root.unit
                            radius: 10 * root.unit
                            color: conItem.active ? Kit.Tokens.accent : "transparent"
                            CardLine {
                                anchors.left: parent.left
                                anchors.leftMargin: 12 * root.unit
                                anchors.right: conCount.left
                                anchors.rightMargin: 8 * root.unit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: root.unit
                                boardLine: true
                                text: conItem.modelData.label ?? ""
                                size: 15
                                weight: conItem.active ? Font.DemiBold : Font.Normal
                                color: conItem.active ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                elide: Text.ElideRight
                            }
                            CardLine {
                                id: conCount
                                anchors.right: parent.right
                                anchors.rightMargin: 10 * root.unit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: root.unit
                                boardLine: true
                                text: conItem.modelData.countText ?? ""
                                size: 12
                                family: Kit.Tokens.faceCode
                                weight: conItem.active ? Font.Bold : Font.Normal
                                color: conItem.active ? Kit.Tokens.overAccent : Kit.Tokens.muted
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.tool.eclipseActCode(7, conItem.modelData.key ?? "")
                            }
                        }
                    }
                }
            }
        }
    }

    // MIDDLE PANE: Finding filter chips, findings table, and mark bar.
    Rectangle {
        id: libMidPane
        objectName: "libraryMidPane"
        x: libSysRail.x + libSysRail.width + root.gap
        y: root.bodyTop
        width: root.centerW
        height: root.bodyH
        radius: 18 * root.unit
        color: Qt.alpha(Kit.Tokens.surface, 0.76)
        border.width: 1 * root.unit
        border.color: ThemeInk.hairline

        Row {
            id: findingFilterRow
            x: 14 * root.unit
            y: 12 * root.unit
            width: parent.width - 28 * root.unit
            height: 32 * root.unit
            spacing: 8 * root.unit
            Repeater {
                model: root.stateObj?.filters ?? []
                Rectangle {
                    id: fChip
                    required property var modelData
                    readonly property bool active: fChip.modelData.active === true
                    objectName: fChip.modelData.objectName ?? ""
                    height: 30 * root.unit
                    width: fChipRow.implicitWidth + 22 * root.unit
                    radius: 15 * root.unit
                    color: fChip.active ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                    border.width: fChip.active ? 0 : 1 * root.unit
                    border.color: ThemeInk.pillBorder
                    Row {
                        id: fChipRow
                        anchors.centerIn: parent
                        spacing: 6 * root.unit
                        CardLine {
                            objectName: fChip.modelData.labelObjectName ?? ""
                            unit: root.unit
                            boardLine: true
                            text: fChip.modelData.label ?? ""
                            size: 13
                            weight: fChip.active ? Font.DemiBold : Font.Normal
                            color: fChip.active ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                        }
                        CardLine {
                            objectName: fChip.modelData.countObjectName ?? ""
                            unit: root.unit
                            boardLine: true
                            text: fChip.modelData.countText ?? ""
                            size: 12
                            family: Kit.Tokens.faceCode
                            color: fChip.active ? ThemeInk.overAccentMuted : Kit.Tokens.muted
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseChooseFilter(fChip.modelData.key ?? "")
                    }
                }
            }
        }

        ListView {
            id: findingsList
            objectName: "libraryFindingsList"
            x: 14 * root.unit
            y: 52 * root.unit
            width: parent.width - 28 * root.unit
            height: Math.max(80 * root.unit, parent.height - 114 * root.unit)
            clip: true
            spacing: 6 * root.unit
            boundsBehavior: Flickable.StopAtBounds
            model: findingsModel
            delegate: Rectangle {
                id: fRow
                required property int index
                required property var model
                readonly property var rowData: fRow.model.item
                readonly property bool focusedRow: root.tool.eclipseFocusedZone === 1 && root.currentRow === fRow.index
                readonly property int chipTone: fRow.rowData.statusChip?.toneCode ?? 0
                objectName: fRow.rowData.objectName ?? ""
                width: findingsList.width
                height: 66 * root.unit
                radius: 12 * root.unit
                color: fRow.focusedRow ? Qt.alpha(Kit.Tokens.accent, 0.14) : Kit.Tokens.inputSurface
                border.width: (fRow.focusedRow ? 2 : 1) * root.unit
                border.color: fRow.focusedRow ? Kit.Tokens.accent : ThemeInk.hairline

                Row {
                    anchors.fill: parent
                    anchors.leftMargin: 14 * root.unit
                    anchors.rightMargin: 14 * root.unit
                    spacing: 12 * root.unit
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width * 0.28
                        spacing: 2 * root.unit
                        CardLine {
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: fRow.rowData.cells?.[0] ?? ""
                            size: 14
                            family: Kit.Tokens.faceCode
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                            elide: Text.ElideRight
                        }
                        CardLine {
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: fRow.rowData.cells?.[1] ?? ""
                            size: 12
                            color: Kit.Tokens.muted
                            elide: Text.ElideRight
                        }
                    }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width * 0.44
                        spacing: 2 * root.unit
                        CardLine {
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: fRow.rowData.cells?.[2] ?? ""
                            size: 14
                            color: Kit.Tokens.textStrong
                            elide: Text.ElideRight
                        }
                        CardLine {
                            width: parent.width
                            visible: (fRow.rowData.cellSubs?.[2] ?? "").length > 0
                            unit: root.unit
                            boardLine: true
                            text: fRow.rowData.cellSubs?.[2] ?? ""
                            size: 12
                            color: Kit.Tokens.muted
                            elide: Text.ElideRight
                        }
                    }
                    CardLine {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width * 0.10
                        unit: root.unit
                        boardLine: true
                        text: fRow.rowData.cells?.[4] ?? ""
                        size: 13
                        family: Kit.Tokens.faceCode
                        color: ThemeInk.body
                    }
                    Item {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(70 * root.unit, parent.width * 0.14 - 36 * root.unit)
                        height: 24 * root.unit
                        Rectangle {
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            visible: (fRow.rowData.statusChip?.text ?? "").length > 0
                            height: 24 * root.unit
                            width: chipLbl.implicitWidth + 16 * root.unit
                            radius: 12 * root.unit
                            color: fRow.chipTone === 1 ? ThemeInk.errorFill : (fRow.chipTone === 2 ? ThemeInk.attentionFill : Kit.Tokens.surfaceRaised)
                            border.width: 1 * root.unit
                            border.color: fRow.chipTone === 1 ? ThemeInk.rose : (fRow.chipTone === 2 ? Kit.Tokens.attention : ThemeInk.hairline)
                            CardLine {
                                id: chipLbl
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: fRow.rowData.statusChip?.text ?? ""
                                size: 12
                                weight: Font.DemiBold
                                color: fRow.chipTone === 1 ? ThemeInk.rose : (fRow.chipTone === 2 ? Kit.Tokens.attention : Kit.Tokens.muted)
                            }
                        }
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: root.tool.eclipseActCode(3, fRow.rowData.key ?? "")
                    onDoubleClicked: root.tool.eclipseNav(4)
                }
            }
            CardLine {
                visible: findingsModel.count === 0
                anchors.centerIn: parent
                unit: root.unit
                boardLine: true
                text: root.stateObj?.emptyMessage ?? ""
                size: 17
                color: Kit.Tokens.muted
            }
        }

        Rectangle {
            objectName: root.stateObj?.markBarObjectName ?? ""
            x: 14 * root.unit
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 10 * root.unit
            width: parent.width - 28 * root.unit
            height: 44 * root.unit
            radius: 12 * root.unit
            color: Kit.Tokens.surfaceRaised
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline
            CardLine {
                objectName: root.stateObj?.markBarTextObjectName ?? ""
                anchors.left: parent.left
                anchors.leftMargin: 14 * root.unit
                anchors.right: parent.right
                anchors.rightMargin: 14 * root.unit
                anchors.verticalCenter: parent.verticalCenter
                unit: root.unit
                boardLine: true
                text: root.stateObj?.markBarText ?? ""
                size: 14
                color: Kit.Tokens.textStrong
                elide: Text.ElideRight
            }
        }
    }

    // RIGHT PANE: Structured Inspector, Read-Only Guarantee, and Inspector Actions.
    Column {
        x: libMidPane.x + libMidPane.width + root.gap
        y: root.bodyTop
        width: root.rightW
        height: root.bodyH
        spacing: 12 * root.unit

        Rectangle {
            id: inspCard
            objectName: root.stateObj?.asideObjectName ?? ""
            width: parent.width
            height: Math.max(200 * root.unit, parent.height - guaranteeCard.height - actionsCard.height - 24 * root.unit)
            radius: 18 * root.unit
            color: Kit.Tokens.inputSurface
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline
            Flickable {
                anchors.fill: parent
                anchors.margins: 16 * root.unit
                contentWidth: width
                contentHeight: inspCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: inspCol
                    width: parent.width
                    spacing: 10 * root.unit
                    CardLine {
                        visible: (root.inspectorObj?.eyebrow ?? "").length > 0
                        width: parent.width
                        unit: root.unit
                        boardLine: true
                        text: root.inspectorObj?.eyebrow ?? ""
                        capitalization: Font.AllUppercase
                        size: 12
                        weight: Font.Bold
                        spacing: 1.4
                        color: (root.inspectorObj?.eyebrowToneCode ?? 0) === 1 ? ThemeInk.rose : Kit.Tokens.coronaColor
                    }
                    CardLine {
                        objectName: root.stateObj?.asideTitleObjectName ?? ""
                        width: parent.width
                        unit: root.unit
                        boardLine: true
                        text: root.inspectorObj?.title ?? ""
                        size: 20
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                        elide: Text.ElideRight
                    }
                    Rectangle {
                        visible: (root.inspectorObj?.subtitle ?? "").length > 0
                        width: parent.width
                        height: pathTxt.implicitHeight + 16 * root.unit
                        radius: 10 * root.unit
                        color: Kit.Tokens.surface
                        border.width: 1 * root.unit
                        border.color: ThemeInk.hairline
                        CardLine {
                            id: pathTxt
                            objectName: root.stateObj?.asideSubObjectName ?? ""
                            x: 10 * root.unit
                            y: 8 * root.unit
                            width: parent.width - 20 * root.unit
                            unit: root.unit
                            boardLine: true
                            text: root.inspectorObj?.subtitle ?? ""
                            size: 13
                            family: Kit.Tokens.faceCode
                            color: ThemeInk.body
                            wrapMode: Text.WrapAnywhere
                        }
                    }
                    Rectangle {
                        visible: (root.inspectorObj?.diagnostic ?? "").length > 0
                        width: parent.width
                        height: diagTxt.implicitHeight + 16 * root.unit
                        radius: 10 * root.unit
                        color: (root.inspectorObj?.eyebrowToneCode ?? 0) === 1 ? ThemeInk.errorFill : ThemeInk.attentionFill
                        border.width: 1 * root.unit
                        border.color: (root.inspectorObj?.eyebrowToneCode ?? 0) === 1 ? ThemeInk.rose : Kit.Tokens.attention
                        CardLine {
                            id: diagTxt
                            objectName: root.inspectorObj?.diagObjectName ?? ""
                            x: 10 * root.unit
                            y: 8 * root.unit
                            width: parent.width - 20 * root.unit
                            unit: root.unit
                            boardLine: true
                            text: root.inspectorObj?.diagnostic ?? ""
                            size: 13
                            color: Kit.Tokens.textStrong
                            wrapMode: Text.WordWrap
                        }
                    }
                    Column {
                        width: parent.width
                        spacing: 6 * root.unit
                        Repeater {
                            model: root.inspectorObj?.facts ?? []
                            Item {
                                id: factItem
                                required property var modelData
                                width: parent.width
                                height: 22 * root.unit
                                CardLine {
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 120 * root.unit
                                    unit: root.unit
                                    boardLine: true
                                    text: factItem.modelData.label ?? ""
                                    size: 13
                                    color: Kit.Tokens.muted
                                }
                                CardLine {
                                    anchors.left: parent.left
                                    anchors.leftMargin: 126 * root.unit
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: root.unit
                                    boardLine: true
                                    text: factItem.modelData.value ?? ""
                                    size: 13
                                    family: factItem.modelData.mono ? Kit.Tokens.faceCode : Kit.Tokens.faceText
                                    color: Kit.Tokens.textStrong
                                    elide: Text.ElideRight
                                }
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            id: guaranteeCard
            width: parent.width
            height: 112 * root.unit
            radius: 16 * root.unit
            color: Kit.Tokens.inputSurface
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline
            Column {
                anchors.fill: parent
                anchors.margins: 14 * root.unit
                spacing: 6 * root.unit
                CardLine {
                    objectName: "asideContractHeading"
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    text: root.inspectorObj?.contractHeading ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: Kit.Tokens.textStrong
                }
                CardLine {
                    objectName: "asideContractBody"
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    text: root.inspectorObj?.contractBody ?? ""
                    size: 13
                    color: ThemeInk.body
                    wrapMode: Text.WordWrap
                }
            }
        }

        Rectangle {
            id: actionsCard
            objectName: "libInspectorActionsCard"
            visible: root.inspectorObj?.structured === true
            width: parent.width
            height: visible ? 148 * root.unit : 0
            radius: 16 * root.unit
            color: Kit.Tokens.inputSurface
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline
            Column {
                anchors.fill: parent
                anchors.margins: 14 * root.unit
                spacing: 8 * root.unit
                Rectangle {
                    objectName: "libInspectorHideBtn"
                    width: parent.width
                    height: 36 * root.unit
                    radius: 18 * root.unit
                    color: Kit.Tokens.accent
                    CardLine {
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: root.inspectorObj?.toggleHideLabel ?? ""
                        size: 14
                        weight: Font.DemiBold
                        color: Kit.Tokens.overAccent
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseActCode(4, "")
                    }
                }
                Rectangle {
                    objectName: "libInspectorDetailsBtn"
                    visible: root.inspectorObj?.canOpenGame === true
                    width: parent.width
                    height: 34 * root.unit
                    radius: 17 * root.unit
                    color: Kit.Tokens.surfaceRaised
                    border.width: 1 * root.unit
                    border.color: ThemeInk.pillBorder
                    CardLine {
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: root.inspectorObj?.openDetailsLabel ?? ""
                        size: 13
                        weight: Font.Medium
                        color: Kit.Tokens.textStrong
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseActCode(5, root.inspectorObj?.fullPath ?? "")
                    }
                }
                Rectangle {
                    objectName: "libInspectorFolderBtn"
                    visible: (root.inspectorObj?.folderPath ?? "").length > 0
                    width: parent.width
                    height: 34 * root.unit
                    radius: 17 * root.unit
                    color: Kit.Tokens.surfaceRaised
                    border.width: 1 * root.unit
                    border.color: ThemeInk.pillBorder
                    CardLine {
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: root.inspectorObj?.openFolderLabel ?? ""
                        size: 13
                        weight: Font.Medium
                        color: Kit.Tokens.textStrong
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseActCode(6, root.inspectorObj?.folderPath ?? "")
                    }
                }
            }
        }
    }

    // Footer help bar and row counter.
    Item {
        objectName: root.stateObj?.footerObjectName ?? ""
        x: root.marginX
        y: root.height - 58 * root.unit
        width: root.innerW
        height: 40 * root.unit
        Kit.HelpBar {
            objectName: root.stateObj?.helpObjectName ?? ""
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            controller: libFrame.controller
            family: root.padFamily
            fitted: true
            ruled: false
            color: "transparent"
            labelColor: ThemeInk.body
            iconColor: Kit.Tokens.muted
            leadStyle: Kit.GlyphStyles.Filled
            leadColor: Kit.Tokens.accent
            entrySpacing: 24 * root.unit
            glyphGap: 9 * root.unit
            glyphSize: 32 * root.unit
            snapped: false
            model: RowsModel {
                rows: root.activeScreen ? root.tool.eclipseHelp : ""
            }
            label: Component {
                CardLine {
                    objectName: "helpWords-" + text
                    unit: root.unit
                    boardLine: true
                    size: 18
                }
            }
            glyph: Component {
                CardGlyph {
                    unit: root.unit
                    side: 32
                    boxSide: 28
                    boxRadius: 8
                    boxPadding: 10
                    wordSize: 14
                    padding: 10
                    boxMenu: true
                    boxOptions: true
                    keyPairs: true
                    ink: ThemeInk.body
                    ring: Kit.Tokens.muted
                }
            }
        }
        CardLine {
            objectName: root.stateObj?.counterObjectName ?? ""
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            unit: root.unit
            boardLine: true
            text: root.activeScreen ? root.tool.eclipseCounter : ""
            size: 18
            color: Kit.Tokens.muted
        }
    }
}
