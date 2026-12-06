pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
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
            CoresEclipseActionPill {
                objectName: "coresUpdateAllBtn"
                unit: root.unit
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

        CoresEclipseLeftPane {
            host: root
            cardsModel: cardsModel
            x: 0
            y: 0
            width: root.leftPaneW
            height: parent.height
        }

        CoresEclipseCoreListPane {
            host: root
            asideModel: asideModel
            x: root.leftPaneW + root.paneGap
            y: 0
            width: root.midPaneW
            height: parent.height
        }

        CoresEclipseInspectorPane {
            host: root
            x: root.leftPaneW + root.midPaneW + root.paneGap * 2
            y: 0
            width: root.rightPaneW
            height: parent.height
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
