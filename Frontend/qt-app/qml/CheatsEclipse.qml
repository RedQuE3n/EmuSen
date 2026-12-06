pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models

// Eclipse Cheats screen (board 21) with zero hardcoded hex colors (R-20261125-18).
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
    readonly property bool isCheats: root.tool.eclipseScreen === 8
    readonly property var view: root.isCheats ? root.tool.eclipseState : null
    readonly property var dbCard: root.view?.dbCard ?? null
    readonly property var inspector: root.view?.inspector ?? null
    readonly property var addCard: root.view?.addCard ?? null
    readonly property bool overlayOpen: root.view?.overlayOpen === true
    readonly property bool browseOpen: root.view?.browseOpen === true
    readonly property bool browseTyping: root.view?.browseTyping === true
    readonly property int browseZone: root.view?.browseZone ?? 6
    readonly property int browseModeCursor: root.view?.browseModeCursor ?? 0
    readonly property int browseSysCursor: root.view?.browseSysCursor ?? -1
    readonly property int browseFileCursor: root.view?.browseFileCursor ?? -1
    readonly property bool editorOpen: root.view?.editorOpen === true
    readonly property bool editorTyping: root.view?.editorTyping === true
    readonly property int sysRailCursor: root.view?.sysRailCursor ?? 0
    readonly property int gameRailCursor: root.view?.gameRailCursor ?? 0
    readonly property int midActionCursor: root.view?.midActionCursor ?? 0
    readonly property int inspectorCursor: root.view?.inspectorCursor ?? 0
    readonly property int dbActionCursor: root.view?.dbActionCursor ?? 0
    readonly property bool pendingApply: root.view?.pendingApply === true
    readonly property bool leaveRequested: root.view?.leaveRequested === true
    readonly property bool ringAllowed: !root.overlayOpen && !root.tool.asking && !root.tool.cardOpen

    readonly property alias navScope: cheatsNavScope

    onLeaveRequestedChanged: {
        if (root.leaveRequested) {
            root.tool.eclipseActCode(38, "")
            root.backed()
        }
    }
    onBrowseOpenChanged: {
        if (!root.browseOpen && !root.editorOpen && !root.editorTyping && root.visible && !root.sheetOpen && !root.tool.cardOpen && !root.tool.asking)
            cheatsNavScope.forceActiveFocus()
    }
    onBrowseTypingChanged: {
        if (!(root.browseOpen && root.browseTyping) && !root.browseTyping && !root.editorTyping && root.visible && !root.sheetOpen && !root.tool.cardOpen && !root.tool.asking)
            cheatsNavScope.forceActiveFocus()
    }
    onEditorOpenChanged: {
        if (!root.editorOpen && !root.editorTyping && root.visible && !root.sheetOpen && !root.tool.cardOpen && !root.tool.asking)
            cheatsNavScope.forceActiveFocus()
    }
    onEditorTypingChanged: {
        if (!root.editorTyping && root.visible && !root.sheetOpen && !root.tool.cardOpen && !root.tool.asking)
            cheatsNavScope.forceActiveFocus()
    }

    readonly property int editorField: root.view?.editorField ?? 0
    readonly property string activeFieldText: root.editorField === 1 ? (root.view?.editorCode ?? "") : (root.view?.editorDesc ?? "")
    readonly property int zoneCode: root.isCheats ? root.tool.eclipseFocusedZone : 3
    readonly property int focusedFlatIndex: root.isCheats ? root.tool.eclipseFocusedIndex : -1
    readonly property string focusedOrigKey: root.isCheats ? root.tool.eclipseFocusedKey : ""
    readonly property int browseCursor: root.isCheats ? root.tool.eclipseAuxIndex : 0
    readonly property alias controller: frame.controller
    readonly property bool sheetOpen: frame.controller.sheetOpen
    onSheetOpenChanged: if (!root.sheetOpen && !root.editorTyping && !root.tool.cardOpen && !root.tool.asking && root.visible) cheatsNavScope.forceActiveFocus()

    EclipseListModel {
        id: cheatRowsModel
        rows: root.isCheats ? root.tool.eclipseRowsJson : ""
    }
    EclipseListModel {
        id: auxBrowseModel
        rows: root.isCheats ? root.tool.eclipseAuxRowsJson : ""
    }

    readonly property color groundColor: Kit.Tokens.surface
    readonly property color cardColor: Kit.Tokens.inputSurface
    readonly property color raisedColor: Kit.Tokens.surfaceRaised
    readonly property color inkColor: Kit.Tokens.textStrong
    readonly property color mutedColor: Kit.Tokens.muted
    readonly property color coronaColor: Kit.Tokens.coronaColor
    readonly property color overAccentColor: Kit.Tokens.overAccent
    readonly property color hairlineColor: Qt.rgba(raisedColor.r * 0.764 + Kit.Tokens.border.r * 0.236, raisedColor.g * 0.764 + Kit.Tokens.border.g * 0.236, raisedColor.b * 0.764 + Kit.Tokens.border.b * 0.236, 1)
    readonly property color outlineColor: Qt.rgba(Kit.Tokens.border.r * 0.954 + Kit.Tokens.surface.r * 0.046, Kit.Tokens.border.g * 0.954 + Kit.Tokens.surface.g * 0.046, Kit.Tokens.border.b * 0.954 + Kit.Tokens.surface.b * 0.046, 1)
    readonly property color dimColor: Qt.rgba(mutedColor.r * 0.528 + Kit.Tokens.border.r * 0.472, mutedColor.g * 0.528 + Kit.Tokens.border.g * 0.472, mutedColor.b * 0.565 + Kit.Tokens.border.b * 0.435, 1)
    readonly property color roseColor: Qt.rgba(inkColor.r * 0.35 + Kit.Tokens.glowColor.r * 0.65, inkColor.g * 0.35 + Kit.Tokens.glowColor.g * 0.65, inkColor.b * 0.35 + Kit.Tokens.glowColor.b * 0.65, 1)
    readonly property color transparentColor: Qt.rgba(0, 0, 0, 0)

    Kit.Backdrop {
        objectName: "cheatsBackdrop"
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
        objectName: "cheatsEclipseFrame"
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
            id: cheatsNavScope
            anchors.fill: parent
            focus: !root.editorTyping && !root.browseTyping
            Keys.onPressed: (event) => {
                if (event.key === Qt.Key_Up) { root.tool.eclipseNav(0); event.accepted = true }
                else if (event.key === Qt.Key_Down) { root.tool.eclipseNav(1); event.accepted = true }
                else if (event.key === Qt.Key_Left) { root.tool.eclipseNav(2); event.accepted = true }
                else if (event.key === Qt.Key_Right) { root.tool.eclipseNav(3); event.accepted = true }
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { root.tool.eclipseNav(4); event.accepted = true }
                else if (event.key === Qt.Key_PageUp) { root.tool.eclipseNav(5); event.accepted = true }
                else if (event.key === Qt.Key_PageDown) { root.tool.eclipseNav(6); event.accepted = true }
                else if (event.key === Qt.Key_BracketLeft) { root.tool.eclipseNav(7); event.accepted = true }
                else if (event.key === Qt.Key_BracketRight) { root.tool.eclipseNav(8); event.accepted = true }
            }
        }
    }

    // Top bar (y: 38, h: 56).
    Item {
        objectName: "cheatsTopBar"
        x: 88 * root.unit
        y: 38 * root.unit
        width: parent.width - 176 * root.unit
        height: 56 * root.unit

        Row {
            id: topTrailRow
            x: 0
            height: 32 * root.unit
            y: (parent.height - height) / 2
            spacing: 20 * root.unit

            Item {
                objectName: "cheatsMark"
                width: 32 * root.unit
                height: 32 * root.unit
                Shape {
                    width: 34
                    height: 34
                    scale: 32 * root.unit / 34
                    transformOrigin: Item.TopLeft
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        fillColor: root.coronaColor
                        strokeColor: root.transparentColor
                        fillRule: ShapePath.OddEvenFill
                        PathSvg { path: Marks.menuCrescent }
                    }
                }
            }

            Row {
                objectName: "cheatsTrail"
                height: topTrailRow.height
                spacing: 12 * root.unit
                Repeater {
                    model: root.view?.trail ?? null
                    Row {
                        id: crumb
                        required property var modelData
                        height: topTrailRow.height
                        spacing: 12 * root.unit
                        CardLine {
                            objectName: crumb.modelData.objectName ?? ""
                            y: (crumb.height - height) / 2
                            unit: root.unit
                            boardLine: true
                            text: crumb.modelData.label ?? ""
                            size: 22
                            weight: crumb.modelData.current ? Font.DemiBold : Font.Normal
                            color: crumb.modelData.current ? root.inkColor : root.mutedColor
                        }
                        CardLine {
                            objectName: crumb.modelData.slashObjectName ?? ""
                            visible: (crumb.modelData.slash ?? "").length > 0
                            y: (crumb.height - height) / 2
                            unit: root.unit
                            boardLine: true
                            text: crumb.modelData.slash ?? ""
                            size: 22
                            weight: Font.Normal
                            color: root.dimColor
                        }
                    }
                }
            }
        }

        Row {
            id: cheatsTopActions
            objectName: "cheatsTopActions"
            anchors.right: statusPillBox.visible ? statusPillBox.left : parent.right
            anchors.rightMargin: statusPillBox.visible ? 14 * root.unit : 0
            y: (parent.height - height) / 2
            spacing: 8 * root.unit

            CheatsEclipsePillButton {
                id: liveSearchBtn
                objectName: "cheatsLiveSearchBtn"
                host: root
                visible: root.view?.hasGame === true
                pillHeight: 38 * root.unit
                focused: root.zoneCode === 5 && root.ringAllowed
                fillColor: root.view?.canLiveSearch === true ? Qt.alpha(root.coronaColor, 0.14) : root.raisedColor
                borderWidth: liveSearchBtn.focused ? 1.5 * root.unit : 1 * root.unit
                borderColor: liveSearchBtn.focused ? root.coronaColor : (root.view?.canLiveSearch === true ? Qt.alpha(root.coronaColor, 0.5) : root.hairlineColor)
                label: root.view?.ui?.liveSearchLabel ?? ""
                textColor: root.view?.canLiveSearch === true ? root.coronaColor : root.inkColor
                onActivated: root.tool.eclipseActCode(27, "")
            }
        }

        Rectangle {
            id: statusPillBox
            objectName: "cheatsStatusPill"
            visible: root.battery >= 0 || root.clockText.length > 0
            anchors.right: parent.right
            y: (parent.height - height) / 2
            height: 48 * root.unit
            width: statusPillRow.implicitWidth + 40 * root.unit
            radius: 24 * root.unit
            color: Qt.alpha(root.cardColor, 0.86)
            border.width: 1 * root.unit
            border.color: root.hairlineColor

            Row {
                id: statusPillRow
                x: 20 * root.unit
                height: parent.height
                spacing: 18 * root.unit

                CardLine {
                    objectName: "cheatsBattery"
                    visible: root.battery >= 0
                    y: (statusPillRow.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.battery + (root.view?.percentSuffix ?? "")
                    size: 19
                    weight: Font.Medium
                    color: root.inkColor
                }

                CardLine {
                    objectName: "cheatsClock"
                    visible: root.clockText.length > 0
                    y: (statusPillRow.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.clockText
                    size: 19
                    weight: Font.Medium
                    color: root.inkColor
                }
            }
        }
    }

    // Game context strip (x: 88, y: 108, w: 1744, h: 98).
    Rectangle {
        id: gameStrip
        objectName: "gameStrip"
        x: 88 * root.unit
        y: 108 * root.unit
        width: parent.width - 176 * root.unit
        height: 98 * root.unit
        radius: 22 * root.unit
        color: root.cardColor
        border.width: 1 * root.unit
        border.color: root.hairlineColor

        Rectangle {
            x: 28 * root.unit
            y: 0
            width: 340 * root.unit
            height: 1
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: root.transparentColor }
                GradientStop { position: 0.5; color: Qt.alpha(root.inkColor, 0.20) }
                GradientStop { position: 1.0; color: root.transparentColor }
            }
        }

        Item {
            id: coverThumb
            objectName: "gameCover"
            x: 18 * root.unit
            y: (parent.height - height) / 2
            width: 124 * root.unit
            height: 78 * root.unit

            Rectangle {
                anchors.fill: parent
                radius: 13 * root.unit
                color: root.raisedColor
                border.width: 1 * root.unit
                border.color: root.hairlineColor

                CardPlanet {
                    visible: (root.view?.cover ?? "").length === 0
                    anchors.centerIn: parent
                    unit: root.unit
                    planet: root.view?.planet ?? 0
                    side: 36
                    pixelScale: root.pixelScale
                }

                Image {
                    visible: (root.view?.cover ?? "").length > 0
                    anchors.fill: parent
                    anchors.margins: 1
                    source: root.view?.cover ?? ""
                    fillMode: Image.PreserveAspectCrop
                    clip: true
                }
            }
        }

        Column {
            x: coverThumb.x + coverThumb.width + 20 * root.unit
            y: (parent.height - height) / 2
            width: Math.max(0, masterRow.x - x - 20 * root.unit)
            spacing: 5 * root.unit

            Row {
                spacing: 14 * root.unit
                CardLine {
                    objectName: "gameTitle"
                    y: (parent.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.view?.gameTitle ?? ""
                    size: 34
                    weight: Font.DemiBold
                    spacing: -0.51
                    color: root.inkColor
                    elide: Text.ElideRight
                }
                Rectangle {
                    objectName: "systemTag"
                    visible: (root.view?.systemBadge ?? "").length > 0
                    y: (parent.height - height) / 2
                    width: sysTagLine.implicitWidth + 20 * root.unit
                    height: 24 * root.unit
                    radius: 12 * root.unit
                    color: Qt.alpha(root.roseColor, 0.10)
                    border.width: 1 * root.unit
                    border.color: Qt.alpha(root.roseColor, 0.28)
                    CardLine {
                        id: sysTagLine
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: root.view?.systemBadge ?? ""
                        size: 12
                        weight: Font.DemiBold
                        spacing: 1.68
                        color: root.roseColor
                    }
                }
            }

            Row {
                objectName: "gameFacts"
                spacing: 14 * root.unit
                CardPlanet {
                    visible: (root.view?.planet ?? -3) > -3
                    y: (parent.height - height) / 2
                    unit: root.unit
                    planet: root.view?.planet ?? 0
                    side: 16
                    pixelScale: root.pixelScale
                }
                CardLine {
                    y: (parent.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.view?.coreText ?? ""
                    size: 16
                    color: root.mutedColor
                }
                CardLine {
                    visible: (root.view?.listPathText ?? "").length > 0
                    y: (parent.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.view?.dotSep ?? ""
                    size: 16
                    color: root.mutedColor
                }
                CardLine {
                    visible: (root.view?.listPathText ?? "").length > 0
                    y: (parent.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.view?.listPathText ?? ""
                    family: Kit.Tokens.faceCode
                    size: 14.5
                    color: root.mutedColor
                }
                CardLine {
                    visible: (root.view?.dbMatchText ?? "").length > 0
                    y: (parent.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.view?.dotSep ?? ""
                    size: 16
                    color: root.mutedColor
                }
                CardLine {
                    visible: (root.view?.dbMatchText ?? "").length > 0
                    y: (parent.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.view?.dbMatchText ?? ""
                    family: Kit.Tokens.faceCode
                    size: 14.5
                    color: root.mutedColor
                }
            }
        }

        Row {
            id: masterRow
            anchors.right: parent.right
            anchors.rightMargin: 26 * root.unit
            y: (parent.height - height) / 2
            spacing: 20 * root.unit

            Column {
                y: (parent.height - height) / 2
                spacing: 2 * root.unit
                CardLine {
                    objectName: "activeSummary"
                    anchors.right: parent.right
                    unit: root.unit
                    boardLine: true
                    text: root.view?.activeSummary ?? ""
                    size: 17
                    weight: Font.DemiBold
                    color: root.coronaColor
                }
                CardLine {
                    objectName: "appliedSub"
                    anchors.right: parent.right
                    unit: root.unit
                    boardLine: true
                    text: root.view?.appliedSub ?? ""
                    size: 14
                    weight: root.pendingApply ? Font.DemiBold : Font.Normal
                    color: root.pendingApply ? root.coronaColor : root.dimColor
                }
            }

            Item {
                id: masterPillBox
                objectName: "masterPill"
                visible: root.view?.hasGame === true
                width: masterContent.implicitWidth + 30 * root.unit
                height: 58 * root.unit
                y: (parent.height - height) / 2

                Kit.FocusRing {
                    anchors.fill: parent
                    visible: root.zoneCode === 6 && root.ringAllowed
                    radius: 29 * root.unit
                    gap: 3 * root.unit
                    thickness: 2.5 * root.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 38 * root.unit
                    glowSpread: 7 * root.unit
                    pixelScale: root.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 29 * root.unit
                    color: root.raisedColor
                    border.width: 1 * root.unit
                    border.color: (root.zoneCode === 6 && root.ringAllowed) ? root.coronaColor : root.outlineColor
                }

                Row {
                    id: masterContent
                    x: 18 * root.unit
                    y: (parent.height - height) / 2
                    spacing: 14 * root.unit

                    Rectangle {
                        y: (parent.height - height) / 2
                        width: menuCapLine.implicitWidth + 18 * root.unit
                        height: menuCapLine.implicitHeight + 10 * root.unit
                        radius: 9 * root.unit
                        color: Qt.alpha(root.inkColor, 0.08)
                        border.width: 1 * root.unit
                        border.color: root.outlineColor
                        CardLine {
                            id: menuCapLine
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.view?.masterHint ?? ""
                            family: Kit.Tokens.faceCode
                            size: 12
                            weight: Font.Bold
                            spacing: 0.48
                            color: root.inkColor
                        }
                    }

                    CardLine {
                        objectName: "masterLabel"
                        y: (parent.height - height) / 2
                        unit: root.unit
                        boardLine: true
                        text: root.view?.masterLabel ?? ""
                        size: 18
                        weight: Font.DemiBold
                        color: root.inkColor
                    }

                    Rectangle {
                        id: masterSwitchTrack
                        y: (parent.height - height) / 2
                        width: 62 * root.unit
                        height: 34 * root.unit
                        radius: 17 * root.unit
                        color: root.view?.masterOn === true ? root.coronaColor : root.hairlineColor
                        border.width: root.view?.masterOn === true ? 0 : 1 * root.unit
                        border.color: root.outlineColor

                        Rectangle {
                            x: root.view?.masterOn === true ? 32 * root.unit : 3 * root.unit
                            y: (parent.height - height) / 2
                            width: 26 * root.unit
                            height: 26 * root.unit
                            radius: 13 * root.unit
                            color: root.view?.masterOn === true ? root.overAccentColor : root.dimColor
                        }
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: root.tool.eclipseActCode(1, "")
                }
            }
        }
    }

    CheatsEclipseSystemRail {
        id: systemRail
        host: root
    }

    CheatsEclipseListPane {
        id: listPane
        host: root
        rowsModel: cheatRowsModel
    }

    CheatsEclipseRightPane {
        id: rightPane
        host: root
    }

    // Bottom footer help bar and position counter (bottom: 34, h: 44).
    Item {
        objectName: "cheatsFooter"
        z: 20
        x: 88 * root.unit
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 34 * root.unit
        width: parent.width - 176 * root.unit
        height: 44 * root.unit

        EclipseBoardHelpBar {
            objectName: "cheatsHelp"
            x: 0
            y: (parent.height - height) / 2
            unit: root.unit
            padFamily: root.padFamily
            entriesJson: root.tool.eclipseHelp
        }

        Rectangle {
            objectName: "cheatsPosCounter"
            visible: !root.overlayOpen && (root.isCheats ? root.tool.eclipseCounter : "").length > 0
            anchors.right: parent.right
            y: (parent.height - height) / 2
            width: posLine.implicitWidth + 32 * root.unit
            height: 38 * root.unit
            radius: 18 * root.unit
            color: Qt.alpha(root.cardColor, 0.82)
            border.width: 1 * root.unit
            border.color: root.hairlineColor

            CardLine {
                id: posLine
                anchors.centerIn: parent
                unit: root.unit
                boardLine: true
                text: root.isCheats ? root.tool.eclipseCounter : ""
                family: Kit.Tokens.faceCode
                size: 17
                color: root.mutedColor
            }
        }
    }

    CheatsEclipseBrowseModal {
        id: browseModal
        host: root
        browseModel: auxBrowseModel
    }

    CheatsEclipseEditorModal {
        id: editorModal
        host: root
    }
}
