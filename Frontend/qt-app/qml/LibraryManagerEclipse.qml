pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Eclipse 2.0 Library Manager workbench: visible top actions, console filter bar, finding table, and inspector actions.
FocusScope {
    id: root
    objectName: "libraryEclipse"
    required property ToolModel tool
    required property int padFamily
    property real pixelScale: 1
    property int battery: -1
    property string clockText: ""
    signal backed()
    readonly property alias controller: scaffold.controller
    readonly property bool sheetOpen: scaffold.sheetOpen

    ToolTableEclipse {
        id: scaffold
        anchors.fill: parent
        focus: true
        tool: root.tool
        padFamily: root.padFamily
        pixelScale: root.pixelScale
        battery: root.battery
        clockText: root.clockText
        tableShown: true
        screenCode: 4
        topSlot: libraryTopSlot
        topSlotHeight: 88
        asideBottomSlot: libraryAsideActions
        onBacked: root.backed()
    }

    Component {
        id: libraryTopSlot
        Column {
            spacing: 8 * scaffold.unit

            // Top action bar: Check Every Dump, Find Duplicates, Scan New Files, Sort cycler, and Read-Only badge.
            Rectangle {
                objectName: "libraryTopActionBar"
                width: parent.width
                height: 44 * scaffold.unit
                radius: 14 * scaffold.unit
                color: Kit.Tokens.surfaceRaised
                border.width: 1 * scaffold.unit
                border.color: ThemeInk.hairline

                Row {
                    anchors.left: parent.left
                    anchors.leftMargin: 10 * scaffold.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8 * scaffold.unit

                    Rectangle {
                        objectName: "libCheckEveryDumpBtn"
                        height: 30 * scaffold.unit
                        width: chkTxt.implicitWidth + 22 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: Kit.Tokens.accent
                        CardLine {
                            id: chkTxt
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: scaffold.view?.ui?.checkLabel ?? ""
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
                        height: 30 * scaffold.unit
                        width: dupTxt.implicitWidth + 22 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: dupTxt
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: scaffold.view?.ui?.dupsLabel ?? ""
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
                        height: 30 * scaffold.unit
                        width: scnTxt.implicitWidth + 22 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: scnTxt
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: scaffold.view?.ui?.scanLabel ?? ""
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
                        height: 30 * scaffold.unit
                        width: srtTxt.implicitWidth + 22 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: srtTxt
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: scaffold.view?.ui?.sortButtonLabel ?? ""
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
                    anchors.rightMargin: 10 * scaffold.unit
                    anchors.verticalCenter: parent.verticalCenter
                    height: 26 * scaffold.unit
                    width: roTxt.implicitWidth + 18 * scaffold.unit
                    radius: 13 * scaffold.unit
                    color: ThemeInk.successFill
                    CardLine {
                        id: roTxt
                        anchors.centerIn: parent
                        unit: scaffold.unit
                        boardLine: true
                        text: scaffold.view?.ui?.readOnlyLabel ?? ""
                        size: 12
                        weight: Font.DemiBold
                        color: Kit.Tokens.success
                    }
                }
            }

            // Console filter strip for narrowing findings per system.
            Flickable {
                objectName: "libConsoleFilterBar"
                width: parent.width
                height: 32 * scaffold.unit
                contentWidth: conRow.width
                contentHeight: height
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Row {
                    id: conRow
                    height: parent.height
                    spacing: 8 * scaffold.unit
                    Repeater {
                        model: scaffold.view?.consoleFilters ?? []
                        Rectangle {
                            id: conPill
                            required property var modelData
                            objectName: conPill.modelData.objectName ?? ""
                            height: 30 * scaffold.unit
                            width: conTxt.implicitWidth + 22 * scaffold.unit
                            radius: 15 * scaffold.unit
                            color: conPill.modelData.active === true ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                            border.width: conPill.modelData.active === true ? 0 : 1 * scaffold.unit
                            border.color: ThemeInk.pillBorder
                            CardLine {
                                id: conTxt
                                anchors.centerIn: parent
                                unit: scaffold.unit
                                boardLine: true
                                text: conPill.modelData.chipLabel ?? ""
                                size: 13
                                weight: conPill.modelData.active === true ? Font.DemiBold : Font.Normal
                                color: conPill.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.muted
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.tool.eclipseActCode(7, conPill.modelData.key ?? "")
                            }
                        }
                    }
                }
            }
        }
    }

    Component {
        id: libraryAsideActions
        Rectangle {
            objectName: "libInspectorActionsCard"
            visible: scaffold.aside?.structured === true
            radius: 18 * scaffold.unit
            color: Kit.Tokens.inputSurface
            border.width: 1 * scaffold.unit
            border.color: ThemeInk.hairline

            Column {
                anchors.fill: parent
                anchors.margins: 16 * scaffold.unit
                spacing: 8 * scaffold.unit

                Rectangle {
                    objectName: "libInspectorHideBtn"
                    width: parent.width
                    height: 38 * scaffold.unit
                    radius: 19 * scaffold.unit
                    color: Kit.Tokens.accent
                    CardLine {
                        anchors.centerIn: parent
                        unit: scaffold.unit
                        boardLine: true
                        text: scaffold.aside?.toggleHideLabel ?? ""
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
                    visible: scaffold.aside?.canOpenGame === true
                    width: parent.width
                    height: 36 * scaffold.unit
                    radius: 18 * scaffold.unit
                    color: Kit.Tokens.surfaceRaised
                    border.width: 1 * scaffold.unit
                    border.color: ThemeInk.pillBorder
                    CardLine {
                        anchors.centerIn: parent
                        unit: scaffold.unit
                        boardLine: true
                        text: scaffold.aside?.openDetailsLabel ?? ""
                        size: 14
                        weight: Font.Medium
                        color: Kit.Tokens.textStrong
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseActCode(5, scaffold.aside?.fullPath ?? "")
                    }
                }

                Rectangle {
                    objectName: "libInspectorFolderBtn"
                    visible: (scaffold.aside?.folderPath ?? "").length > 0
                    width: parent.width
                    height: 36 * scaffold.unit
                    radius: 18 * scaffold.unit
                    color: Kit.Tokens.surfaceRaised
                    border.width: 1 * scaffold.unit
                    border.color: ThemeInk.pillBorder
                    CardLine {
                        anchors.centerIn: parent
                        unit: scaffold.unit
                        boardLine: true
                        text: scaffold.aside?.openFolderLabel ?? ""
                        size: 14
                        weight: Font.Medium
                        color: Kit.Tokens.textStrong
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseActCode(6, scaffold.aside?.folderPath ?? "")
                    }
                }
            }
        }
    }
}
