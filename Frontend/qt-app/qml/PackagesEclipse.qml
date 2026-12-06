pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models

// Board 22: Eclipse Packages Library over Packages and RomDirectory, controller-driven with token colors only.
FocusScope {
    id: root
    objectName: "packagesLibraryScreen"

    property ToolModel tool: null
    property int padFamily: 0
    property real pixelScale: 1
    property int battery: -1
    property string clockText: ""
    signal backed()

    readonly property real boardHeight: 1200
    readonly property real unit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property var controller: frame.controller
    readonly property var view: root.tool && root.tool.eclipseScreen === 5 ? root.tool.eclipseState : null
    readonly property string emptyText: ""

    EclipseListModel {
        id: rowsModel
        rows: root.tool && root.tool.eclipseScreen === 5 ? root.tool.eclipseRowsJson : ""
    }

    readonly property color groundColor: Kit.Tokens.surface
    readonly property color surfaceColor: Kit.Tokens.inputSurface
    readonly property color raisedColor: Kit.Tokens.surfaceRaised
    readonly property color inkColor: Kit.Tokens.textStrong
    readonly property color mutedColor: Kit.Tokens.muted
    readonly property color borderColor: Kit.Tokens.border
    readonly property color coronaColor: Kit.Tokens.accent
    readonly property color gapColor: Kit.Tokens.ringGapColor
    readonly property color hairlineColor: Qt.rgba(Kit.Tokens.surfaceRaised.r * 0.767 + Kit.Tokens.border.r * 0.233, Kit.Tokens.surfaceRaised.g * 0.767 + Kit.Tokens.border.g * 0.233, Kit.Tokens.surfaceRaised.b * 0.767 + Kit.Tokens.border.b * 0.233, 1)
    readonly property color outlineColor: Qt.rgba(Kit.Tokens.border.r * 0.954 + Kit.Tokens.surface.r * 0.046, Kit.Tokens.border.g * 0.954 + Kit.Tokens.surface.g * 0.046, Kit.Tokens.border.b * 0.954 + Kit.Tokens.surface.b * 0.046, 1)
    readonly property color dimColor: Qt.rgba(Kit.Tokens.muted.r * 0.527 + Kit.Tokens.border.r * 0.473, Kit.Tokens.muted.g * 0.527 + Kit.Tokens.border.g * 0.473, Kit.Tokens.muted.b * 0.545 + Kit.Tokens.border.b * 0.455, 1)
    readonly property color roseColor: Qt.rgba(Kit.Tokens.glowColor.r * 0.656 + Kit.Tokens.textStrong.r * 0.344, Kit.Tokens.glowColor.g * 0.656 + Kit.Tokens.textStrong.g * 0.344, Kit.Tokens.glowColor.b * 0.656 + Kit.Tokens.textStrong.b * 0.344, 1)
    readonly property color helpInkColor: Qt.rgba(Kit.Tokens.textStrong.r * 0.52 + Kit.Tokens.muted.r * 0.48, Kit.Tokens.textStrong.g * 0.52 + Kit.Tokens.muted.g * 0.48, Kit.Tokens.textStrong.b * 0.52 + Kit.Tokens.muted.b * 0.48, 1)

    Kit.Backdrop {
        objectName: "eclipseBackdrop"
        anchors.fill: parent
        ground: root.groundColor
        pixelScale: root.pixelScale
    }

    EclipseLimbBackdrop {
        anchors.fill: parent
        unit: root.unit
        pixelScale: root.pixelScale
    }

    Kit.Frame {
        id: frame
        objectName: "packagesFrame"
        anchors.fill: parent
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: root.padFamily
        focus: true
        controller.navigationShown: false
        controller.actionLines: root.tool ? root.tool.actionLines : ""

        Connections {
            target: frame.controller
            function onBackDeclined() { root.backed() }
            function onActionInvoked(key) { root.tool.eclipseActionKey(key) }
        }

        FocusScope {
            id: bodyFocus
            anchors.fill: parent
            focus: true
            Keys.onPressed: (event) => {
                if (event.key === Qt.Key_Up) { root.tool.eclipseNav(0); event.accepted = true }
                else if (event.key === Qt.Key_Down) { root.tool.eclipseNav(1); event.accepted = true }
                else if (event.key === Qt.Key_Left) { root.tool.eclipseNav(2); event.accepted = true }
                else if (event.key === Qt.Key_Right) { root.tool.eclipseNav(3); event.accepted = true }
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { root.tool.eclipseNav(4); event.accepted = true }
                else if (event.key === Qt.Key_PageUp) { root.tool.eclipseNav(5); event.accepted = true }
                else if (event.key === Qt.Key_PageDown) { root.tool.eclipseNav(6); event.accepted = true }
            }
        }
    }

    Item {
        id: topBar
        objectName: "packagesTopBar"
        x: 88 * root.unit
        y: 38 * root.unit
        width: root.width - 176 * root.unit
        height: 56 * root.unit

        Item {
            objectName: "packagesCrescent"
            x: 0
            y: 12 * root.unit
            width: 32 * root.unit
            height: 32 * root.unit
            Shape {
                id: crescent
                readonly property real box: 34
                width: box
                height: box
                scale: (32 * root.unit) / crescent.box
                transformOrigin: Item.TopLeft
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    fillColor: root.coronaColor
                    strokeColor: Qt.rgba(0, 0, 0, 0)
                    fillRule: ShapePath.OddEvenFill
                    PathSvg { path: Marks.menuCrescent }
                }
            }
        }

        Row {
            objectName: "packagesTrail"
            x: 52 * root.unit
            anchors.verticalCenter: parent.verticalCenter
            spacing: 12 * root.unit

            CardLine {
                objectName: "trailWords.0"
                unit: root.unit
                boardLine: true
                size: 22
                weight: Font.Normal
                color: root.mutedColor
                text: root.view?.trailTools ?? ""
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
                size: 22
                weight: Font.Normal
                color: root.dimColor
                text: root.view?.trailSep ?? ""
            }
            CardLine {
                objectName: "trailWords.1"
                unit: root.unit
                boardLine: true
                size: 22
                weight: Font.DemiBold
                color: root.inkColor
                text: root.view?.trailPackages ?? ""
            }
        }

        Rectangle {
            objectName: "statusPill"
            visible: root.battery >= 0 || root.clockText.length > 0
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: 48 * root.unit
            width: statusRow.width + 40 * root.unit
            radius: 24 * root.unit
            color: Qt.alpha(root.surfaceColor, 0.86)
            border.width: 1 * root.unit
            border.color: root.hairlineColor

            Row {
                id: statusRow
                anchors.centerIn: parent
                spacing: 16 * root.unit

                Row {
                    visible: root.battery >= 0
                    spacing: 8 * root.unit
                    anchors.verticalCenter: parent.verticalCenter

                    Item {
                        width: 28 * root.unit
                        height: 15 * root.unit
                        anchors.verticalCenter: parent.verticalCenter
                        Rectangle {
                            x: 0
                            y: 0
                            width: 24 * root.unit
                            height: 15 * root.unit
                            radius: 3.5 * root.unit
                            color: Qt.rgba(0, 0, 0, 0)
                            border.width: 1.5 * root.unit
                            border.color: root.mutedColor
                            Rectangle {
                                x: 3 * root.unit
                                y: 3 * root.unit
                                height: 9 * root.unit
                                width: Math.max(2 * root.unit, 18 * root.unit * Math.max(0, Math.min(100, root.battery)) / 100)
                                radius: 1.5 * root.unit
                                color: root.mutedColor
                            }
                        }
                        Rectangle {
                            x: 25 * root.unit
                            y: 4 * root.unit
                            width: 2.5 * root.unit
                            height: 7 * root.unit
                            radius: 1 * root.unit
                            color: root.mutedColor
                        }
                    }

                    CardLine {
                        objectName: "battery"
                        unit: root.unit
                        boardLine: true
                        size: 16
                        weight: Font.Normal
                        family: Kit.Tokens.faceCode
                        color: root.mutedColor
                        text: root.battery >= 0 ? Words.percent(root.battery) : ""
                    }
                }

                CardLine {
                    objectName: "clock"
                    visible: root.clockText.length > 0
                    unit: root.unit
                    boardLine: true
                    size: 19
                    weight: Font.DemiBold
                    color: root.inkColor
                    text: root.clockText
                }
            }
        }
    }

    Rectangle {
        id: storageCard
        objectName: "storageCard"
        x: 88 * root.unit
        y: 112 * root.unit
        width: root.width - 176 * root.unit
        height: 82 * root.unit
        radius: 20 * root.unit
        color: root.surfaceColor
        border.width: 1 * root.unit
        border.color: root.hairlineColor

        Row {
            objectName: "storageBar"
            x: 27 * root.unit
            y: 19.5 * root.unit
            width: parent.width - 54 * root.unit
            height: 11 * root.unit
            spacing: 6 * root.unit

            readonly property real trackWidth: width - 12 * root.unit

            Rectangle {
                objectName: "segPkg"
                height: parent.height
                width: Math.max(0, parent.trackWidth * (root.view?.segPkgRatio ?? 0))
                radius: 5.5 * root.unit
                color: root.coronaColor
            }
            Rectangle {
                objectName: "segRom"
                height: parent.height
                width: Math.max(0, parent.trackWidth * (root.view?.segRomRatio ?? 0))
                radius: 5.5 * root.unit
                color: root.outlineColor
            }
            Rectangle {
                objectName: "segFree"
                height: parent.height
                width: Math.max(0, parent.trackWidth * (root.view?.segFreeRatio ?? 1))
                radius: 5.5 * root.unit
                color: root.hairlineColor
            }
        }

        Item {
            objectName: "storageLegend"
            x: 27 * root.unit
            y: 41.5 * root.unit
            width: parent.width - 54 * root.unit
            height: 21 * root.unit

            Row {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 24 * root.unit

                Row {
                    spacing: 8 * root.unit
                    anchors.verticalCenter: parent.verticalCenter
                    Rectangle {
                        width: 9 * root.unit
                        height: 9 * root.unit
                        radius: 2.5 * root.unit
                        color: root.coronaColor
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    CardLine {
                        objectName: "storagePkgAmount"
                        unit: root.unit
                        boardLine: true
                        size: 15.5
                        weight: Font.Bold
                        family: Kit.Tokens.faceCode
                        color: root.inkColor
                        text: root.view?.storagePkgAmount ?? ""
                    }
                    CardLine {
                        objectName: "storagePkgLabel"
                        unit: root.unit
                        boardLine: true
                        size: 15.5
                        weight: Font.Normal
                        color: root.mutedColor
                        text: root.view?.storagePkgLabel ?? ""
                    }
                }

                Row {
                    spacing: 8 * root.unit
                    anchors.verticalCenter: parent.verticalCenter
                    Rectangle {
                        width: 9 * root.unit
                        height: 9 * root.unit
                        radius: 2.5 * root.unit
                        color: root.outlineColor
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    CardLine {
                        objectName: "storageRomAmount"
                        unit: root.unit
                        boardLine: true
                        size: 15.5
                        weight: Font.Bold
                        family: Kit.Tokens.faceCode
                        color: root.inkColor
                        text: root.view?.storageRomAmount ?? ""
                    }
                    CardLine {
                        objectName: "storageRomLabel"
                        unit: root.unit
                        boardLine: true
                        size: 15.5
                        weight: Font.Normal
                        color: root.mutedColor
                        text: root.view?.storageRomLabel ?? ""
                    }
                }

                Row {
                    spacing: 8 * root.unit
                    anchors.verticalCenter: parent.verticalCenter
                    Rectangle {
                        width: 9 * root.unit
                        height: 9 * root.unit
                        radius: 2.5 * root.unit
                        color: root.hairlineColor
                        border.width: 1 * root.unit
                        border.color: root.outlineColor
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    CardLine {
                        objectName: "storageFreeAmount"
                        unit: root.unit
                        boardLine: true
                        size: 15.5
                        weight: Font.Bold
                        family: Kit.Tokens.faceCode
                        color: root.inkColor
                        text: root.view?.storageFreeAmount ?? ""
                    }
                    CardLine {
                        objectName: "storageFreeLabel"
                        unit: root.unit
                        boardLine: true
                        size: 15.5
                        weight: Font.Normal
                        color: root.mutedColor
                        text: root.view?.storageFreeLabel ?? ""
                    }
                }
            }

            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 12 * root.unit
                CardLine {
                    objectName: "storageNote"
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.unit
                    boardLine: true
                    size: 14
                    weight: Font.Normal
                    color: root.dimColor
                    text: root.view?.storageSummaryLine ?? ""
                }
                Rectangle {
                    objectName: "openPackagesRootBtn"
                    visible: root.view?.hasPackagesRoot === true
                    anchors.verticalCenter: parent.verticalCenter
                    height: 28 * root.unit
                    width: rootBtnTxt.implicitWidth + 18 * root.unit
                    radius: 14 * root.unit
                    color: root.raisedColor
                    border.width: 1 * root.unit
                    border.color: root.outlineColor
                    CardLine {
                        id: rootBtnTxt
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        size: 13
                        weight: Font.Medium
                        color: root.inkColor
                        text: root.view?.openRootLabel ?? ""
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseActCode(11, "")
                    }
                }
            }
        }
    }

    PackagesEclipseLeftRail {
        anchors.fill: parent
        host: root
    }

    PackagesEclipseListColumn {
        anchors.fill: parent
        host: root
        rowsModel: rowsModel
    }

    PackagesEclipseInspector {
        anchors.fill: parent
        host: root
    }

    Item {
        id: footerBar
        objectName: "packagesFooter"
        x: 88 * root.unit
        y: 1122 * root.unit
        width: root.width - 176 * root.unit
        height: 44 * root.unit

        Kit.HelpBar {
            id: helpBar
            objectName: "packagesHelpBar"
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            controller: frame.controller
            family: root.padFamily
            fitted: true
            ruled: false
            color: Qt.rgba(0, 0, 0, 0)
            labelColor: root.helpInkColor
            iconColor: root.mutedColor
            leadStyle: Kit.GlyphStyles.Filled
            leadColor: root.coronaColor
            entrySpacing: 26 * root.unit
            glyphGap: 9 * root.unit
            glyphSize: 32 * root.unit
            snapped: false
            model: RowsModel {
                rows: root.tool ? root.tool.eclipseHelp : ""
            }
            label: Component {
                CardLine {
                    objectName: "helpWords-" + text
                    unit: root.unit
                    boardLine: true
                    size: 18.5
                }
            }
            glyph: Component {
                CardGlyph {
                    unit: root.unit
                    side: 32
                    boxSide: 30
                    boxRadius: 9
                    boxPadding: 10
                    wordSize: 13.5
                    letterSize: 15
                    leadLetterSize: 16
                    leadWeight: Font.Bold
                    padding: 10
                    boxMenu: true
                    boxOptions: true
                    keyPairs: false
                    ink: root.helpInkColor
                    ring: root.mutedColor
                }
            }
        }

        Rectangle {
            objectName: "positionCounterPill"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: 38 * root.unit
            width: posLine.width + 32 * root.unit
            radius: 18 * root.unit
            color: Qt.alpha(root.surfaceColor, 0.82)
            border.width: 1 * root.unit
            border.color: root.hairlineColor

            CardLine {
                id: posLine
                objectName: "positionCounterText"
                anchors.centerIn: parent
                unit: root.unit
                boardLine: true
                size: 17
                weight: Font.Normal
                family: Kit.Tokens.faceCode
                color: root.mutedColor
                text: root.tool && root.tool.eclipseScreen === 5 ? root.tool.eclipseCounter : ""
            }
        }
    }
}
