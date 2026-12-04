pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import QtQml.Models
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
    onLeaveRequestedChanged: {
        if (root.leaveRequested) {
            root.tool.eclipseActCode(38, "")
            root.backed()
        }
    }
    onZoneCodeChanged: {
        if (root.zoneCode === 0 && root.sysRailCursor >= 0 && root.sysRailCursor < cheatsSysList.count)
            cheatsSysList.positionViewAtIndex(root.sysRailCursor, ListView.Contain)
        else if (root.zoneCode === 1 && root.gameRailCursor >= 0 && root.gameRailCursor < cheatsGamesList.count)
            cheatsGamesList.positionViewAtIndex(root.gameRailCursor, ListView.Contain)
        else if (root.zoneCode === 3 && root.focusedFlatIndex >= 0 && root.focusedFlatIndex < rowsModel.count)
            cheatsFlick.positionViewAtIndex(root.focusedFlatIndex, ListView.Contain)
        else if (root.zoneCode >= 7) {
            const target = root.zoneCode === 7 ? inspectorCard : (root.zoneCode === 8 ? dbCardRect : (root.zoneCode === 9 ? addCheatBox : null))
            if (target) {
                const pad = 10 * root.unit
                const topY = Math.max(0, target.y - pad)
                const botY = target.y + target.height + pad
                const maxY = Math.max(0, rightColumnFlick.contentHeight - rightColumnFlick.height)
                if (topY < rightColumnFlick.contentY) rightColumnFlick.contentY = Math.min(maxY, topY)
                else if (botY > rightColumnFlick.contentY + rightColumnFlick.height) rightColumnFlick.contentY = Math.min(maxY, botY - rightColumnFlick.height)
            }
        }
    }
    onSysRailCursorChanged: {
        if (root.sysRailCursor >= 0 && root.sysRailCursor < cheatsSysList.count)
            cheatsSysList.positionViewAtIndex(root.sysRailCursor, ListView.Contain)
    }
    onGameRailCursorChanged: {
        if (root.gameRailCursor >= 0 && root.gameRailCursor < cheatsGamesList.count)
            cheatsGamesList.positionViewAtIndex(root.gameRailCursor, ListView.Contain)
    }
    onBrowseOpenChanged: {
        if (root.browseOpen) {
            browseSearchInput.text = root.view?.browseQuery ?? ""
            browseSearchTypist.setText(browseSearchInput.text, browseSearchInput.text.length)
            if (!root.browseTyping) {
                browseSearchInput.focus = false
                cheatsNavScope.forceActiveFocus()
            }
        } else {
            browseSearchInput.focus = false
            if (!root.editorOpen && !root.editorTyping && root.visible && !root.sheetOpen && !root.tool.cardOpen && !root.tool.asking) cheatsNavScope.forceActiveFocus()
        }
    }
    onBrowseTypingChanged: {
        browseSearchTypist.setText(browseSearchInput.text, browseSearchInput.text.length)
        if (root.browseOpen && root.browseTyping) browseKeyboard.forceActiveFocus()
        else {
            browseSearchInput.focus = false
            if (!root.browseTyping && !root.editorTyping && root.visible && !root.sheetOpen && !root.tool.cardOpen && !root.tool.asking) cheatsNavScope.forceActiveFocus()
        }
    }
    onEditorOpenChanged: {
        if (root.editorOpen && root.editorTyping) cheatKeyboard.forceActiveFocus()
        else if (!root.editorOpen && !root.editorTyping && root.visible && !root.sheetOpen && !root.tool.cardOpen && !root.tool.asking) cheatsNavScope.forceActiveFocus()
    }
    onEditorTypingChanged: {
        cheatTypist.setText(root.activeFieldText, root.activeFieldText.length)
        if (root.editorOpen && root.editorTyping) cheatKeyboard.forceActiveFocus()
        else if (!root.editorTyping && root.visible && !root.sheetOpen && !root.tool.cardOpen && !root.tool.asking) cheatsNavScope.forceActiveFocus()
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
        id: rowsModel
        rows: root.isCheats ? root.tool.eclipseRowsJson : ""
    }
    EclipseListModel {
        id: browseModel
        rows: root.isCheats ? root.tool.eclipseAuxRowsJson : ""
    }

    onFocusedFlatIndexChanged: {
        if (root.focusedFlatIndex >= 0 && root.focusedFlatIndex < rowsModel.count)
            cheatsFlick.positionViewAtIndex(root.focusedFlatIndex, ListView.Contain)
    }
    onBrowseCursorChanged: {
        if (root.browseCursor >= 0 && root.browseCursor < browseModel.count)
            browseListView.positionViewAtIndex(root.browseCursor, ListView.Contain)
    }
    onBrowseSysCursorChanged: {
        if (root.browseSysCursor >= 0 && root.browseSysCursor < browseSysList.count)
            browseSysList.positionViewAtIndex(root.browseSysCursor, ListView.Contain)
    }
    onBrowseFileCursorChanged: {
        if (root.browseFileCursor >= 0 && root.browseFileCursor < browseFilesList.count)
            browseFilesList.positionViewAtIndex(root.browseFileCursor, ListView.Contain)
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

            Item {
                objectName: "cheatsLiveSearchBtn"
                visible: root.view?.hasGame === true
                width: liveSearchTxt.implicitWidth + 28 * root.unit
                height: 38 * root.unit

                Kit.FocusRing {
                    anchors.fill: parent
                    visible: root.zoneCode === 5 && root.ringAllowed
                    radius: 19 * root.unit
                    gap: 3 * root.unit
                    thickness: 2 * root.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 24 * root.unit
                    glowSpread: 4 * root.unit
                    pixelScale: root.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 19 * root.unit
                    color: root.view?.canLiveSearch === true ? Qt.alpha(root.coronaColor, 0.14) : root.raisedColor
                    border.width: (root.zoneCode === 5 && root.ringAllowed) ? 1.5 * root.unit : 1 * root.unit
                    border.color: (root.zoneCode === 5 && root.ringAllowed) ? root.coronaColor : (root.view?.canLiveSearch === true ? Qt.alpha(root.coronaColor, 0.5) : root.hairlineColor)
                }

                CardLine {
                    id: liveSearchTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.view?.ui?.liveSearchLabel ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: root.view?.canLiveSearch === true ? root.coronaColor : root.inkColor
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(27, "")
                }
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

    // Left rail: system filters and library game switcher (x: 88, y: 222, w: 236).
    Rectangle {
        id: cheatsSystemRail
        objectName: "cheatsSystemRail"
        x: 88 * root.unit
        y: 222 * root.unit
        width: 236 * root.unit
        height: parent.height - 222 * root.unit - 94 * root.unit
        radius: 20 * root.unit
        color: root.cardColor
        border.width: 1 * root.unit
        border.color: root.hairlineColor

        Column {
            anchors.fill: parent
            anchors.margins: 14 * root.unit
            spacing: 10 * root.unit

            CardLine {
                unit: root.unit
                boardLine: true
                text: root.view?.ui?.systemsHeading ?? ""
                size: 12
                weight: Font.DemiBold
                spacing: 1.8
                color: root.dimColor
            }

            ListView {
                id: cheatsSysList
                objectName: "cheatsSysList"
                x: -6 * root.unit
                width: parent.width + 12 * root.unit
                height: Math.min(204 * root.unit, Math.max(46 * root.unit, cheatsSysList.count * 40 * root.unit + 12 * root.unit))
                topMargin: 6 * root.unit
                bottomMargin: 6 * root.unit
                leftMargin: 6 * root.unit
                rightMargin: 6 * root.unit
                spacing: 6 * root.unit
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: root.view?.systemFilters ?? []
                delegate: Item {
                    id: sysBtn
                    required property int index
                    required property var modelData
                    readonly property bool sysFocused: root.zoneCode === 0 && root.ringAllowed && sysBtn.index === root.sysRailCursor
                    objectName: sysBtn.modelData.objectName ?? ""
                    width: cheatsSysList.width - 12 * root.unit
                    height: 34 * root.unit

                    Kit.FocusRing {
                        anchors.fill: parent
                        visible: sysBtn.sysFocused
                        radius: 10 * root.unit
                        gap: 2 * root.unit
                        thickness: 2 * root.unit
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 20 * root.unit
                        glowSpread: 3 * root.unit
                        pixelScale: root.pixelScale
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 10 * root.unit
                        color: sysBtn.modelData.active ? Qt.alpha(root.coronaColor, 0.14) : root.raisedColor
                        border.width: sysBtn.sysFocused ? 1.5 * root.unit : 1 * root.unit
                        border.color: sysBtn.sysFocused ? root.coronaColor : (sysBtn.modelData.active ? Qt.alpha(root.coronaColor, 0.5) : root.hairlineColor)
                    }

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 10 * root.unit
                        anchors.rightMargin: 10 * root.unit
                        spacing: 6 * root.unit
                        CardLine {
                            width: parent.width - sysCntLine.implicitWidth - 6 * root.unit
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: sysBtn.modelData.displayLabel ?? ""
                            size: 13
                            weight: sysBtn.modelData.active ? Font.DemiBold : Font.Normal
                            color: sysBtn.modelData.active ? root.inkColor : root.mutedColor
                            elide: Text.ElideRight
                        }
                        CardLine {
                            id: sysCntLine
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: String(sysBtn.modelData.count ?? 0)
                            family: Kit.Tokens.faceCode
                            size: 12
                            color: sysBtn.modelData.active ? root.coronaColor : root.dimColor
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseActCode(31, sysBtn.modelData.id ?? "")
                    }
                }
            }

            Rectangle {
                width: parent.width
                height: 1
                color: root.hairlineColor
            }

            CardLine {
                unit: root.unit
                boardLine: true
                text: root.view?.ui?.gamesHeading ?? ""
                size: 12
                weight: Font.DemiBold
                spacing: 1.8
                color: root.dimColor
            }

            ListView {
                id: cheatsGamesList
                objectName: "cheatsGamesList"
                x: -6 * root.unit
                width: parent.width + 12 * root.unit
                height: Math.max(80 * root.unit, parent.height - cheatsSysList.height - 76 * root.unit)
                topMargin: 6 * root.unit
                bottomMargin: 6 * root.unit
                leftMargin: 6 * root.unit
                rightMargin: 6 * root.unit
                spacing: 6 * root.unit
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: root.view?.gamesStrip ?? []
                delegate: Item {
                    id: gameSwitchItem
                    required property int index
                    required property var modelData
                    readonly property bool gameFocused: root.zoneCode === 1 && root.ringAllowed && gameSwitchItem.index === root.gameRailCursor
                    objectName: gameSwitchItem.modelData.objectName ?? ""
                    width: cheatsGamesList.width - 12 * root.unit
                    height: 50 * root.unit

                    Kit.FocusRing {
                        anchors.fill: parent
                        visible: gameSwitchItem.gameFocused
                        radius: 12 * root.unit
                        gap: 2 * root.unit
                        thickness: 2 * root.unit
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 22 * root.unit
                        glowSpread: 4 * root.unit
                        pixelScale: root.pixelScale
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 12 * root.unit
                        color: gameSwitchItem.modelData.selected ? Qt.alpha(root.coronaColor, 0.14) : root.raisedColor
                        border.width: gameSwitchItem.gameFocused ? 1.5 * root.unit : 1 * root.unit
                        border.color: gameSwitchItem.gameFocused ? root.coronaColor : (gameSwitchItem.modelData.selected ? Qt.alpha(root.coronaColor, 0.55) : root.hairlineColor)
                    }

                    Column {
                        anchors.fill: parent
                        anchors.leftMargin: 10 * root.unit
                        anchors.rightMargin: 10 * root.unit
                        anchors.topMargin: 7 * root.unit
                        spacing: 2 * root.unit
                        CardLine {
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: gameSwitchItem.modelData.title ?? ""
                            size: 13.5
                            weight: gameSwitchItem.modelData.selected ? Font.DemiBold : Font.Normal
                            color: gameSwitchItem.modelData.selected ? root.inkColor : root.mutedColor
                            elide: Text.ElideRight
                        }
                        CardLine {
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: gameSwitchItem.modelData.countLine ?? ""
                            family: Kit.Tokens.faceCode
                            size: 11.5
                            color: gameSwitchItem.modelData.selected ? root.coronaColor : root.dimColor
                            elide: Text.ElideRight
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseActCode(32, gameSwitchItem.modelData.path ?? "")
                    }
                }
            }
        }
    }

    // Middle column: filter bar, grouped cheat rows, and quick actions (x: 340, y: 222, w: 816).
    Item {
        objectName: "leftColumn"
        x: 340 * root.unit
        y: 222 * root.unit
        width: 816 * root.unit
        height: parent.height - 222 * root.unit - 94 * root.unit

        Item {
            id: filterBar
            objectName: "filterBar"
            visible: root.view?.hasGame === true
            x: 0
            y: 0
            width: parent.width
            height: 48 * root.unit

            Row {
                anchors.left: parent.left
                y: (parent.height - height) / 2
                spacing: 10 * root.unit

                Repeater {
                    model: root.view?.filters ?? null
                    Item {
                        id: pillItem
                        required property var modelData
                        objectName: pillItem.modelData.objectName ?? ""
                        width: pillRow.implicitWidth + 36 * root.unit
                        height: 42 * root.unit

                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: root.zoneCode === 2 && root.ringAllowed && pillItem.modelData.focused === true
                            radius: 21 * root.unit
                            gap: 3 * root.unit
                            thickness: 2 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * root.unit
                            glowSpread: 4 * root.unit
                            pixelScale: root.pixelScale
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 21 * root.unit
                            color: pillItem.modelData.active ? root.raisedColor : Qt.alpha(root.cardColor, 0.85)
                            border.width: pillItem.modelData.active ? 1.5 * root.unit : 1 * root.unit
                            border.color: pillItem.modelData.active ? Qt.alpha(root.coronaColor, 0.55) : root.hairlineColor
                        }

                        Row {
                            id: pillRow
                            x: 18 * root.unit
                            y: (parent.height - height) / 2
                            spacing: 8 * root.unit

                            CardLine {
                                objectName: pillItem.modelData.labelObjectName ?? ""
                                y: (pillRow.height - height) / 2
                                unit: root.unit
                                boardLine: true
                                text: pillItem.modelData.label ?? ""
                                size: 16.5
                                weight: pillItem.modelData.active ? Font.DemiBold : Font.Normal
                                color: pillItem.modelData.active ? root.inkColor : root.mutedColor
                            }
                            CardLine {
                                y: (pillRow.height - height) / 2
                                unit: root.unit
                                boardLine: true
                                text: pillItem.modelData.count ?? ""
                                family: Kit.Tokens.faceCode
                                size: 14.5
                                weight: Font.DemiBold
                                color: pillItem.modelData.active ? root.coronaColor : root.dimColor
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            onClicked: root.tool.eclipseActCode(6, pillItem.modelData.key ?? "")
                        }
                    }
                }
            }

            CardLine {
                objectName: "sortCaption"
                anchors.right: parent.right
                y: (parent.height - height) / 2
                unit: root.unit
                boardLine: true
                text: root.view?.sortCaption ?? ""
                size: 16
                color: root.dimColor
            }
        }

        ListView {
            id: cheatsFlick
            objectName: "cheatsFlick"
            x: -8 * root.unit
            y: 56 * root.unit
            width: parent.width + 16 * root.unit
            height: parent.height - 56 * root.unit - 56 * root.unit
            topMargin: 8 * root.unit
            bottomMargin: 8 * root.unit
            leftMargin: 8 * root.unit
            rightMargin: 8 * root.unit
            spacing: 9 * root.unit
            reuseItems: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            readonly property int targetFocusIndex: root.focusedFlatIndex >= 0 && root.focusedFlatIndex < rowsModel.count ? root.focusedFlatIndex : -1
            model: rowsModel
            Binding {
                target: cheatsFlick
                property: "currentIndex"
                value: cheatsFlick.targetFocusIndex
            }
            onCountChanged: {
                if (cheatsFlick.currentIndex !== cheatsFlick.targetFocusIndex) cheatsFlick.currentIndex = cheatsFlick.targetFocusIndex
                if (cheatsFlick.targetFocusIndex >= 0) cheatsFlick.positionViewAtIndex(cheatsFlick.targetFocusIndex, ListView.Contain)
            }
            onCurrentIndexChanged: {
                if (cheatsFlick.currentIndex !== cheatsFlick.targetFocusIndex) cheatsFlick.currentIndex = cheatsFlick.targetFocusIndex
                if (cheatsFlick.currentIndex >= 0) cheatsFlick.positionViewAtIndex(cheatsFlick.currentIndex, ListView.Contain)
            }

            Rectangle {
                visible: rowsModel.count === 0
                x: 8 * root.unit
                y: 8 * root.unit
                width: cheatsFlick.width - 16 * root.unit
                height: 112 * root.unit
                radius: 16 * root.unit
                color: root.cardColor
                border.width: 1 * root.unit
                border.color: root.hairlineColor

                CardLine {
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.view?.emptyStateWords ?? ""
                    size: 18
                    color: root.mutedColor
                }
            }

            delegate: DelegateChooser {
                role: "kind"

                DelegateChoice {
                    roleValue: 0
                    delegate: Item {
                        id: groupHeadItem
                        required property var model
                        readonly property var itemData: groupHeadItem.model.item
                        readonly property bool isFirst: groupHeadItem.itemData.first === true
                        width: cheatsFlick.width - 16 * root.unit
                        height: (groupHeadItem.isFirst ? 19 : 28) * root.unit
                        CardLine {
                            objectName: groupHeadItem.itemData.objectName ?? ""
                            x: 6 * root.unit
                            y: groupHeadItem.isFirst ? 0 : 9 * root.unit
                            unit: root.unit
                            boardLine: true
                            text: groupHeadItem.itemData.title ?? ""
                            size: 13
                            weight: Font.DemiBold
                            spacing: 2.08
                            capitalization: Font.AllUppercase
                            color: root.roseColor
                        }
                    }
                }

                DelegateChoice {
                    roleValue: 1
                    delegate: Item {
                        id: cheatRowItem
                        required property int index
                        required property var model
                        readonly property var modelData: cheatRowItem.model.item
                        readonly property bool rowFocused: root.zoneCode === 3 && root.ringAllowed && (cheatRowItem.modelData.key ?? "") === root.focusedOrigKey
                        objectName: cheatRowItem.modelData.objectName ?? ""
                        width: cheatsFlick.width - 16 * root.unit
                        height: 70 * root.unit

                        Kit.FocusRing {
                            objectName: cheatRowItem.modelData.ringObjectName ?? ""
                            anchors.fill: parent
                            visible: cheatRowItem.rowFocused
                            radius: 16 * root.unit
                            gap: 3 * root.unit
                            thickness: 2.5 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 38 * root.unit
                            glowSpread: 7 * root.unit
                            pixelScale: root.pixelScale
                        }

                        Rectangle {
                            objectName: cheatRowItem.modelData.bgObjectName ?? ""
                            anchors.fill: parent
                            radius: 16 * root.unit
                            color: cheatRowItem.rowFocused ? root.raisedColor : root.cardColor
                            border.width: cheatRowItem.rowFocused ? 0 : 1 * root.unit
                            border.color: root.hairlineColor
                        }

                        MouseArea {
                            anchors.fill: parent
                            onClicked: root.tool.eclipseFocusCore(cheatRowItem.modelData.key ?? "")
                        }

                        Item {
                            x: 22 * root.unit
                            anchors.top: parent.top
                            anchors.bottom: parent.bottom
                            width: parent.width - 44 * root.unit

                            Item {
                                id: rowSwitchBox
                                x: 0
                                y: (parent.height - height) / 2
                                width: 62 * root.unit
                                height: 34 * root.unit

                                Rectangle {
                                    anchors.fill: parent
                                    radius: 17 * root.unit
                                    color: cheatRowItem.modelData.on === true ? root.coronaColor : root.hairlineColor
                                    border.width: cheatRowItem.modelData.on === true ? 0 : 1 * root.unit
                                    border.color: root.outlineColor

                                    Rectangle {
                                        x: cheatRowItem.modelData.on === true ? 32 * root.unit : 3 * root.unit
                                        y: (parent.height - height) / 2
                                        width: 26 * root.unit
                                        height: 26 * root.unit
                                        radius: 13 * root.unit
                                        color: cheatRowItem.modelData.on === true ? root.overAccentColor : root.dimColor
                                    }
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: root.tool.eclipseActCode(0, cheatRowItem.modelData.key ?? "")
                                }
                            }

                            CardLine {
                                x: rowSwitchBox.width + 14 * root.unit
                                y: (parent.height - height) / 2
                                width: 220 * root.unit
                                unit: root.unit
                                boardLine: true
                                text: cheatRowItem.modelData.name ?? ""
                                size: 18
                                weight: Font.DemiBold
                                color: root.inkColor
                                elide: Text.ElideRight
                            }

                            CardLine {
                                id: rowDesc
                                x: rowSwitchBox.width + 14 * root.unit + 220 * root.unit + 12 * root.unit
                                y: (parent.height - height) / 2
                                width: Math.max(0, rowBadgeBox.x - x - 12 * root.unit)
                                unit: root.unit
                                boardLine: true
                                text: cheatRowItem.modelData.desc ?? ""
                                size: 14
                                color: root.mutedColor
                                elide: Text.ElideRight
                            }

                            Rectangle {
                                id: rowBadgeBox
                                x: rowCodeLine.x - width - 12 * root.unit
                                y: (parent.height - height) / 2
                                width: rowBadgeText.implicitWidth + 18 * root.unit
                                height: 26 * root.unit
                                radius: 13 * root.unit
                                color: cheatRowItem.modelData.isLiveRam === true ? Qt.alpha(root.coronaColor, 0.12) : Qt.alpha(root.roseColor, 0.10)
                                border.width: 1 * root.unit
                                border.color: cheatRowItem.modelData.isLiveRam === true ? Qt.alpha(root.coronaColor, 0.36) : Qt.alpha(root.roseColor, 0.28)

                                CardLine {
                                    id: rowBadgeText
                                    anchors.centerIn: parent
                                    unit: root.unit
                                    boardLine: true
                                    text: cheatRowItem.modelData.badge ?? ""
                                    size: 12
                                    weight: Font.DemiBold
                                    spacing: 0.26
                                    color: cheatRowItem.modelData.isLiveRam === true ? root.coronaColor : root.roseColor
                                }
                            }

                            CardLine {
                                id: rowCodeLine
                                anchors.right: parent.right
                                y: (parent.height - height) / 2
                                width: 126 * root.unit
                                unit: root.unit
                                boardLine: true
                                text: cheatRowItem.modelData.code ?? ""
                                family: Kit.Tokens.faceCode
                                size: 15.5
                                weight: Font.Bold
                                spacing: 0.68
                                horizontalAlignment: Text.AlignRight
                                elide: Text.ElideRight
                                color: root.coronaColor
                            }
                        }
                    }
                }
            }
        }

        // Bottom middle-pane action bar (Zone 4: Apply, + Add, Load .cht, Save .cht, Remove, Disable All).
        Row {
            objectName: "cheatsMiddleActions"
            visible: root.view?.hasGame === true
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            height: 44 * root.unit
            spacing: 8 * root.unit

            Item {
                id: applyBtnWrap
                objectName: "cheatsApplyBtn"
                width: Math.max(106 * root.unit, applyBtnTxt.implicitWidth + 32 * root.unit)
                height: 42 * root.unit
                readonly property bool isFoc: root.zoneCode === 4 && root.ringAllowed && root.midActionCursor === 0

                Kit.FocusRing {
                    anchors.fill: parent
                    visible: applyBtnWrap.isFoc
                    radius: 21 * root.unit
                    gap: 3 * root.unit
                    thickness: 2 * root.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 24 * root.unit
                    glowSpread: 4 * root.unit
                    pixelScale: root.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 21 * root.unit
                    color: root.pendingApply ? Kit.Tokens.accent : root.raisedColor
                    border.width: applyBtnWrap.isFoc ? 2 * root.unit : (root.pendingApply ? 1.5 * root.unit : 1 * root.unit)
                    border.color: applyBtnWrap.isFoc ? root.coronaColor : (root.pendingApply ? root.coronaColor : root.outlineColor)
                }

                CardLine {
                    id: applyBtnTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.view?.applyLabel ?? ""
                    size: 14.5
                    weight: Font.DemiBold
                    color: root.pendingApply ? root.overAccentColor : root.inkColor
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(28, "")
                }
            }

            Item {
                id: addBtnWrap
                objectName: "cheatsAddBtn"
                width: Math.max(88 * root.unit, addBtnTxt.implicitWidth + 28 * root.unit)
                height: 42 * root.unit
                readonly property bool isFoc: root.zoneCode === 4 && root.ringAllowed && root.midActionCursor === 1

                Kit.FocusRing {
                    anchors.fill: parent
                    visible: addBtnWrap.isFoc
                    radius: 21 * root.unit
                    gap: 3 * root.unit
                    thickness: 2 * root.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 24 * root.unit
                    glowSpread: 4 * root.unit
                    pixelScale: root.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 21 * root.unit
                    color: Qt.alpha(root.coronaColor, 0.14)
                    border.width: addBtnWrap.isFoc ? 2 * root.unit : 1.5 * root.unit
                    border.color: addBtnWrap.isFoc ? root.coronaColor : Qt.alpha(root.coronaColor, 0.55)
                }

                CardLine {
                    id: addBtnTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.view?.ui?.addLabel ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: root.coronaColor
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(4, "")
                }
            }

            Item {
                id: loadChtWrap
                objectName: "cheatsLoadChtBtn"
                width: Math.max(106 * root.unit, loadChtTxt.implicitWidth + 28 * root.unit)
                height: 42 * root.unit
                readonly property bool isFoc: root.zoneCode === 4 && root.ringAllowed && root.midActionCursor === 2

                Kit.FocusRing {
                    anchors.fill: parent
                    visible: loadChtWrap.isFoc
                    radius: 21 * root.unit
                    gap: 3 * root.unit
                    thickness: 2 * root.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 24 * root.unit
                    glowSpread: 4 * root.unit
                    pixelScale: root.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 21 * root.unit
                    color: root.raisedColor
                    border.width: loadChtWrap.isFoc ? 2 * root.unit : 1 * root.unit
                    border.color: loadChtWrap.isFoc ? root.coronaColor : root.outlineColor
                }

                CardLine {
                    id: loadChtTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.view?.ui?.loadChtLabel ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: root.inkColor
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(33, "")
                }
            }

            Item {
                id: saveChtWrap
                objectName: "cheatsSaveChtBtn"
                width: Math.max(106 * root.unit, saveChtTxt.implicitWidth + 28 * root.unit)
                height: 42 * root.unit
                readonly property bool isFoc: root.zoneCode === 4 && root.ringAllowed && root.midActionCursor === 3

                Kit.FocusRing {
                    anchors.fill: parent
                    visible: saveChtWrap.isFoc
                    radius: 21 * root.unit
                    gap: 3 * root.unit
                    thickness: 2 * root.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 24 * root.unit
                    glowSpread: 4 * root.unit
                    pixelScale: root.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 21 * root.unit
                    color: root.raisedColor
                    border.width: saveChtWrap.isFoc ? 2 * root.unit : 1 * root.unit
                    border.color: saveChtWrap.isFoc ? root.coronaColor : root.outlineColor
                }

                CardLine {
                    id: saveChtTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.view?.ui?.saveChtLabel ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: root.inkColor
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(37, "")
                }
            }

            Item {
                id: removeBtnWrap
                objectName: "cheatsRemoveBtn"
                width: Math.max(96 * root.unit, removeBtnTxt.implicitWidth + 28 * root.unit)
                height: 42 * root.unit
                readonly property bool isEnabled: root.view?.canRemoveFocused === true
                readonly property bool isFoc: root.zoneCode === 4 && root.ringAllowed && root.midActionCursor === 4 && removeBtnWrap.isEnabled
                opacity: removeBtnWrap.isEnabled ? 1.0 : 0.45

                Kit.FocusRing {
                    anchors.fill: parent
                    visible: removeBtnWrap.isFoc
                    radius: 21 * root.unit
                    gap: 3 * root.unit
                    thickness: 2 * root.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 24 * root.unit
                    glowSpread: 4 * root.unit
                    pixelScale: root.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 21 * root.unit
                    color: removeBtnWrap.isEnabled ? Qt.alpha(Kit.Tokens.error, 0.14) : root.raisedColor
                    border.width: removeBtnWrap.isFoc ? 2 * root.unit : 1 * root.unit
                    border.color: removeBtnWrap.isFoc ? root.coronaColor : (removeBtnWrap.isEnabled ? Qt.alpha(Kit.Tokens.error, 0.45) : root.hairlineColor)
                }

                CardLine {
                    id: removeBtnTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.view?.ui?.removeLabel ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: removeBtnWrap.isEnabled ? Kit.Tokens.error : root.dimColor
                }

                MouseArea {
                    anchors.fill: parent
                    enabled: removeBtnWrap.isEnabled
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(35, "")
                }
            }

            Item {
                id: disableAllWrap
                objectName: "cheatsDisableAllBtn"
                width: Math.max(112 * root.unit, disableAllTxt.implicitWidth + 28 * root.unit)
                height: 42 * root.unit
                readonly property bool isEnabled: root.view?.canDisableAll === true
                readonly property bool isFoc: root.zoneCode === 4 && root.ringAllowed && root.midActionCursor === 5 && disableAllWrap.isEnabled
                opacity: disableAllWrap.isEnabled ? 1.0 : 0.45

                Kit.FocusRing {
                    anchors.fill: parent
                    visible: disableAllWrap.isFoc
                    radius: 21 * root.unit
                    gap: 3 * root.unit
                    thickness: 2 * root.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 24 * root.unit
                    glowSpread: 4 * root.unit
                    pixelScale: root.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 21 * root.unit
                    color: disableAllWrap.isEnabled ? Qt.alpha(Kit.Tokens.error, 0.14) : root.raisedColor
                    border.width: disableAllWrap.isFoc ? 2 * root.unit : 1 * root.unit
                    border.color: disableAllWrap.isFoc ? root.coronaColor : (disableAllWrap.isEnabled ? Qt.alpha(Kit.Tokens.error, 0.45) : root.hairlineColor)
                }

                CardLine {
                    id: disableAllTxt
                    anchors.centerIn: parent
                    unit: root.unit
                    boardLine: true
                    text: root.view?.ui?.disableAllLabel ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: disableAllWrap.isEnabled ? Kit.Tokens.error : root.dimColor
                }

                MouseArea {
                    anchors.fill: parent
                    enabled: disableAllWrap.isEnabled
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(30, "")
                }
            }
        }
    }

    // Right column: Inspector + Actions, Local Cheat Database, and Add Cheat card (x: 1176, y: 222).
    Flickable {
        id: rightColumnFlick
        objectName: "rightColumnFlick"
        x: 1170 * root.unit
        y: 216 * root.unit
        width: parent.width - 1170 * root.unit - 82 * root.unit
        height: parent.height - 216 * root.unit - 88 * root.unit
        contentWidth: width
        contentHeight: rightColumn.implicitHeight + 24 * root.unit
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: rightColumn
            objectName: "rightColumn"
            x: 6 * root.unit
            y: 6 * root.unit
            width: parent.width - 12 * root.unit
            spacing: 14 * root.unit

        // Card 1: Focused Cheat Inspector.
        Rectangle {
            id: inspectorCard
            objectName: "inspectorCard"
            width: parent.width
            height: inspectorCol.implicitHeight + 48 * root.unit
            radius: 22 * root.unit
            color: root.cardColor
            border.width: 1 * root.unit
            border.color: root.hairlineColor

            Column {
                id: inspectorCol
                x: 26 * root.unit
                y: 24 * root.unit
                width: parent.width - 52 * root.unit
                spacing: 14 * root.unit

                Item {
                    width: parent.width
                    height: inspectorHeadLeft.implicitHeight

                    Column {
                        id: inspectorHeadLeft
                        anchors.left: parent.left
                        width: Math.max(0, stateTagBox.visible ? stateTagBox.x - 14 * root.unit : parent.width)
                        spacing: 6 * root.unit

                        CardLine {
                            unit: root.unit
                            boardLine: true
                            text: root.inspector?.eyebrow ?? ""
                            size: 12.5
                            weight: Font.DemiBold
                            spacing: 1.875
                            capitalization: Font.AllUppercase
                            color: root.dimColor
                        }
                        CardLine {
                            objectName: "inspectorName"
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: root.inspector?.name ?? ""
                            size: 27
                            weight: Font.DemiBold
                            spacing: -0.27
                            color: root.inkColor
                            elide: Text.ElideRight
                        }
                    }

                    Rectangle {
                        id: stateTagBox
                        objectName: "inspectorStateTag"
                        visible: (root.inspector?.stateTag ?? "").length > 0
                        anchors.right: parent.right
                        y: (parent.height - height) / 2
                        width: stateTagLine.implicitWidth + 24 * root.unit
                        height: 30 * root.unit
                        radius: 15 * root.unit
                        color: root.inspector?.stateActive === true ? Qt.alpha(root.coronaColor, 0.12) : root.raisedColor
                        border.width: 1 * root.unit
                        border.color: root.inspector?.stateActive === true ? Qt.alpha(root.coronaColor, 0.45) : root.outlineColor

                        CardLine {
                            id: stateTagLine
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.inspector?.stateTag ?? ""
                            size: 12.5
                            weight: Font.DemiBold
                            spacing: 1.5
                            color: root.inspector?.stateActive === true ? root.coronaColor : root.mutedColor
                        }
                    }
                }

                Rectangle {
                    objectName: "inspectorCodeBox"
                    width: parent.width
                    height: codeBoxCol.implicitHeight + 30 * root.unit
                    radius: 14 * root.unit
                    color: root.groundColor
                    border.width: 1 * root.unit
                    border.color: root.hairlineColor

                    Column {
                        id: codeBoxCol
                        x: 20 * root.unit
                        y: 15 * root.unit
                        width: parent.width - 40 * root.unit
                        spacing: 5 * root.unit

                        CardLine {
                            objectName: "inspectorCode"
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: root.inspector?.code ?? ""
                            family: Kit.Tokens.faceCode
                            size: 31
                            weight: Font.Bold
                            spacing: 2.48
                            color: root.coronaColor
                            elide: Text.ElideRight
                        }

                        CardLine {
                            objectName: "inspectorDecoded"
                            visible: (root.inspector?.decoded ?? "").length > 0
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: root.inspector?.decoded ?? ""
                            family: Kit.Tokens.faceCode
                            size: 14
                            color: root.mutedColor
                            elide: Text.ElideRight
                        }
                    }
                }

                // Controller-focusable Inspector action row (Zone 7: Edit Cheat, Duplicate, Remove).
                Row {
                    id: inspectorActionsRow
                    objectName: "inspectorActionsRow"
                    visible: root.inspector?.hasCheat === true
                    width: parent.width
                    height: 44 * root.unit
                    spacing: 10 * root.unit

                    Item {
                        id: inspectorEditWrap
                        objectName: "inspectorEditBtn"
                        width: (parent.width - 20 * root.unit) * 0.36
                        height: 42 * root.unit
                        readonly property bool isFoc: root.zoneCode === 7 && root.ringAllowed && root.inspectorCursor === 0

                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: inspectorEditWrap.isFoc
                            radius: 21 * root.unit
                            gap: 3 * root.unit
                            thickness: 2 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * root.unit
                            glowSpread: 4 * root.unit
                            pixelScale: root.pixelScale
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 21 * root.unit
                            color: Qt.alpha(root.coronaColor, 0.14)
                            border.width: inspectorEditWrap.isFoc ? 2 * root.unit : 1.5 * root.unit
                            border.color: inspectorEditWrap.isFoc ? root.coronaColor : Qt.alpha(root.coronaColor, 0.5)
                        }

                        CardLine {
                            anchors.centerIn: parent
                            width: parent.width - 16 * root.unit
                            horizontalAlignment: Text.AlignHCenter
                            unit: root.unit
                            boardLine: true
                            text: root.inspector?.editLabel ?? ""
                            size: 14
                            weight: Font.DemiBold
                            color: root.coronaColor
                            elide: Text.ElideRight
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(36, "")
                        }
                    }

                    Item {
                        id: inspectorDupWrap
                        objectName: "inspectorDuplicateBtn"
                        width: (parent.width - 20 * root.unit) * 0.34
                        height: 42 * root.unit
                        readonly property bool isFoc: root.zoneCode === 7 && root.ringAllowed && root.inspectorCursor === 1

                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: inspectorDupWrap.isFoc
                            radius: 21 * root.unit
                            gap: 3 * root.unit
                            thickness: 2 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * root.unit
                            glowSpread: 4 * root.unit
                            pixelScale: root.pixelScale
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 21 * root.unit
                            color: root.raisedColor
                            border.width: inspectorDupWrap.isFoc ? 2 * root.unit : 1 * root.unit
                            border.color: inspectorDupWrap.isFoc ? root.coronaColor : root.outlineColor
                        }

                        CardLine {
                            anchors.centerIn: parent
                            width: parent.width - 16 * root.unit
                            horizontalAlignment: Text.AlignHCenter
                            unit: root.unit
                            boardLine: true
                            text: root.inspector?.duplicateLabel ?? ""
                            size: 14
                            weight: Font.DemiBold
                            color: root.inkColor
                            elide: Text.ElideRight
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(34, "")
                        }
                    }

                    Item {
                        id: inspectorRemWrap
                        objectName: "inspectorRemoveBtn"
                        width: (parent.width - 20 * root.unit) * 0.30
                        height: 42 * root.unit
                        readonly property bool isEnabled: root.inspector?.canRemove === true
                        readonly property bool isFoc: root.zoneCode === 7 && root.ringAllowed && root.inspectorCursor === 2 && inspectorRemWrap.isEnabled
                        opacity: inspectorRemWrap.isEnabled ? 1.0 : 0.45

                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: inspectorRemWrap.isFoc
                            radius: 21 * root.unit
                            gap: 3 * root.unit
                            thickness: 2 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * root.unit
                            glowSpread: 4 * root.unit
                            pixelScale: root.pixelScale
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 21 * root.unit
                            color: inspectorRemWrap.isEnabled ? Qt.alpha(Kit.Tokens.error, 0.14) : root.raisedColor
                            border.width: inspectorRemWrap.isFoc ? 2 * root.unit : 1 * root.unit
                            border.color: inspectorRemWrap.isFoc ? root.coronaColor : (inspectorRemWrap.isEnabled ? Qt.alpha(Kit.Tokens.error, 0.45) : root.hairlineColor)
                        }

                        CardLine {
                            anchors.centerIn: parent
                            width: parent.width - 16 * root.unit
                            horizontalAlignment: Text.AlignHCenter
                            unit: root.unit
                            boardLine: true
                            text: root.inspector?.removeLabel ?? ""
                            size: 14
                            weight: Font.DemiBold
                            color: inspectorRemWrap.isEnabled ? Kit.Tokens.error : root.dimColor
                            elide: Text.ElideRight
                        }

                        MouseArea {
                            anchors.fill: parent
                            enabled: inspectorRemWrap.isEnabled
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(35, "")
                        }
                    }
                }

                CardLine {
                    objectName: "inspectorCopy"
                    visible: (root.inspector?.sentence ?? "").length > 0
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    boardLineHeight: 24
                    text: root.inspector?.sentence ?? ""
                    size: 16
                    weight: Font.Light
                    color: root.mutedColor
                    wrapMode: Text.WordWrap
                }

                Column {
                    objectName: "inspectorFacts"
                    width: parent.width
                    spacing: 10 * root.unit

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: root.hairlineColor
                    }

                    Repeater {
                        model: root.inspector?.facts ?? null
                        Item {
                            id: factRow
                            required property var modelData
                            width: parent.width
                            height: Math.max(factLabelLine.height, factValRow.height)

                            CardLine {
                                id: factLabelLine
                                x: 0
                                width: 142 * root.unit
                                unit: root.unit
                                boardLine: true
                                text: factRow.modelData.label ?? ""
                                size: 15.5
                                color: root.dimColor
                            }

                            Row {
                                id: factValRow
                                x: 156 * root.unit
                                width: Math.max(0, parent.width - 156 * root.unit)
                                spacing: 8 * root.unit

                                CardPlanet {
                                    visible: (factRow.modelData.planet ?? -3) > -3
                                    y: (parent.height - height) / 2
                                    unit: root.unit
                                    planet: factRow.modelData.planet ?? 0
                                    side: 16
                                    pixelScale: root.pixelScale
                                }

                                CardLine {
                                    width: Math.max(0, factValRow.width - ((factRow.modelData.planet ?? -3) > -3 ? 24 * root.unit : 0))
                                    unit: root.unit
                                    boardLine: true
                                    text: factRow.modelData.value ?? ""
                                    family: factRow.modelData.mono ? Kit.Tokens.faceCode : Kit.Tokens.faceText
                                    size: 15.5
                                    color: root.inkColor
                                    elide: Text.ElideRight
                                }
                            }
                        }
                    }
                }
            }
        }

        // Card 2: Local Cheat Database.
        Rectangle {
            id: dbCardRect
            objectName: "dbCard"
            width: parent.width
            height: dbCol.implicitHeight + 44 * root.unit
            radius: 22 * root.unit
            color: root.cardColor
            border.width: 1 * root.unit
            border.color: root.hairlineColor

            Column {
                id: dbCol
                x: 24 * root.unit
                y: 22 * root.unit
                width: parent.width - 48 * root.unit
                spacing: 12 * root.unit

                Item {
                    width: parent.width
                    height: Math.max(dbTitleLine.height, licenseTagBox.height)

                    CardLine {
                        id: dbTitleLine
                        anchors.left: parent.left
                        y: (parent.height - height) / 2
                        unit: root.unit
                        boardLine: true
                        text: root.dbCard?.title ?? ""
                        size: 21
                        weight: Font.DemiBold
                        color: root.inkColor
                    }

                    Rectangle {
                        id: licenseTagBox
                        anchors.right: parent.right
                        y: (parent.height - height) / 2
                        width: licenseTagLine.implicitWidth + 20 * root.unit
                        height: licenseTagLine.implicitHeight + 8 * root.unit
                        radius: 11 * root.unit
                        color: root.raisedColor
                        border.width: 1 * root.unit
                        border.color: root.hairlineColor

                        CardLine {
                            id: licenseTagLine
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.dbCard?.attributionTag ?? ""
                            family: Kit.Tokens.faceCode
                            size: 12.5
                            color: root.mutedColor
                        }
                    }
                }

                Rectangle {
                    id: dbProgressTrack
                    width: parent.width
                    height: 8 * root.unit
                    radius: 4 * root.unit
                    color: root.hairlineColor
                    clip: true

                    Rectangle {
                        visible: !root.tool.busy || root.tool.progress >= 0
                        width: parent.width * Math.max(0, Math.min(1, root.tool.busy ? root.tool.progress : (root.dbCard?.meterPct ?? 0)))
                        height: parent.height
                        radius: 4 * root.unit
                        color: root.coronaColor
                    }

                    Rectangle {
                        id: dbIndeterminateBar
                        visible: root.tool.busy && root.tool.progress < 0
                        width: parent.width * 0.32
                        height: parent.height
                        radius: 4 * root.unit
                        color: root.coronaColor
                        SequentialAnimation on x {
                            running: dbIndeterminateBar.visible
                            loops: Animation.Infinite
                            NumberAnimation { from: 0; to: Math.max(0, dbProgressTrack.width - dbIndeterminateBar.width); duration: 900; easing.type: Easing.InOutQuad }
                            NumberAnimation { from: Math.max(0, dbProgressTrack.width - dbIndeterminateBar.width); to: 0; duration: 900; easing.type: Easing.InOutQuad }
                        }
                    }
                }

                CardLine {
                    objectName: "dbLiveProgressText"
                    visible: root.tool.busy && root.tool.summary.length > 0
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    text: root.tool.summary
                    family: Kit.Tokens.faceCode
                    size: 13
                    weight: Font.DemiBold
                    color: root.coronaColor
                    elide: Text.ElideRight
                }

                CardLine {
                    objectName: "dbBadgeLine"
                    visible: (root.dbCard?.dbBadge ?? "").length > 0
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    text: root.dbCard?.dbBadge ?? ""
                    family: Kit.Tokens.faceCode
                    size: 12.5
                    color: root.coronaColor
                }

                CardLine {
                    objectName: "dbCopy"
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    boardLineHeight: 22.5
                    text: root.dbCard?.copy ?? ""
                    size: 15.5
                    color: root.mutedColor
                    wrapMode: Text.WordWrap
                }

                CardLine {
                    objectName: "dbStatusNote"
                    visible: (root.dbCard?.statusNote ?? "").length > 0
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    text: root.dbCard?.statusNote ?? ""
                    size: 13.5
                    weight: Font.Medium
                    color: root.coronaColor
                    wrapMode: Text.WordWrap
                }

                Row {
                    id: dbButtonRow
                    width: parent.width
                    spacing: 10 * root.unit
                    readonly property bool hasBrowse: root.dbCard?.showBrowse === true
                    readonly property bool hasPrune: root.dbCard?.showPrune === true
                    readonly property int visCount: (hasBrowse ? 1 : 0) + 1 + (hasPrune ? 1 : 0)
                    readonly property real slotWidth: (parent.width - (visCount - 1) * 10 * root.unit) / visCount

                    Item {
                        id: dbBrowseWrap
                        objectName: "dbBrowseButton"
                        visible: dbButtonRow.hasBrowse
                        width: dbButtonRow.slotWidth
                        height: 46 * root.unit
                        readonly property bool isFoc: root.zoneCode === 8 && root.ringAllowed && root.dbActionCursor === 0

                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: dbBrowseWrap.isFoc
                            radius: 23 * root.unit
                            gap: 3 * root.unit
                            thickness: 2 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * root.unit
                            glowSpread: 4 * root.unit
                            pixelScale: root.pixelScale
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 23 * root.unit
                            color: root.raisedColor
                            border.width: dbBrowseWrap.isFoc ? 2 * root.unit : 1.5 * root.unit
                            border.color: dbBrowseWrap.isFoc ? root.coronaColor : root.outlineColor

                            CardLine {
                                anchors.centerIn: parent
                                width: parent.width - 18 * root.unit
                                horizontalAlignment: Text.AlignHCenter
                                unit: root.unit
                                boardLine: true
                                text: root.dbCard?.browseLabel ?? ""
                                size: 15
                                weight: Font.DemiBold
                                color: root.inkColor
                                elide: Text.ElideRight
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(3, "")
                        }
                    }

                    Item {
                        id: dbUpdateWrap
                        objectName: "dbUpdateButton"
                        width: dbButtonRow.slotWidth
                        height: 46 * root.unit
                        readonly property bool isDl: root.dbCard?.downloading === true
                        readonly property bool isMissing: !dbButtonRow.hasPrune && !dbUpdateWrap.isDl
                        readonly property bool isFoc: root.zoneCode === 8 && root.ringAllowed && root.dbActionCursor === 1

                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: dbUpdateWrap.isFoc
                            radius: 23 * root.unit
                            gap: 3 * root.unit
                            thickness: 2 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * root.unit
                            glowSpread: 4 * root.unit
                            pixelScale: root.pixelScale
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 23 * root.unit
                            color: dbUpdateWrap.isDl ? Qt.alpha(Kit.Tokens.error, 0.16) : (dbUpdateWrap.isMissing ? Kit.Tokens.accent : root.raisedColor)
                            border.width: dbUpdateWrap.isFoc ? 2 * root.unit : 1.5 * root.unit
                            border.color: dbUpdateWrap.isFoc ? root.coronaColor : (dbUpdateWrap.isDl ? Qt.alpha(Kit.Tokens.error, 0.5) : root.outlineColor)

                            CardLine {
                                anchors.centerIn: parent
                                width: parent.width - 18 * root.unit
                                horizontalAlignment: Text.AlignHCenter
                                unit: root.unit
                                boardLine: true
                                text: root.dbCard?.updateLabel ?? ""
                                size: 15
                                weight: Font.DemiBold
                                color: dbUpdateWrap.isDl ? Kit.Tokens.error : (dbUpdateWrap.isMissing ? root.overAccentColor : root.inkColor)
                                elide: Text.ElideRight
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(5, "")
                        }
                    }

                    Item {
                        id: dbPruneWrap
                        objectName: "dbPruneButton"
                        visible: dbButtonRow.hasPrune
                        width: dbButtonRow.slotWidth
                        height: 46 * root.unit
                        readonly property bool isEnabled: root.dbCard?.canPrune === true
                        readonly property bool isFoc: root.zoneCode === 8 && root.ringAllowed && root.dbActionCursor === 2 && dbPruneWrap.isEnabled
                        opacity: dbPruneWrap.isEnabled ? 1.0 : 0.45

                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: dbPruneWrap.isFoc
                            radius: 23 * root.unit
                            gap: 3 * root.unit
                            thickness: 2 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * root.unit
                            glowSpread: 4 * root.unit
                            pixelScale: root.pixelScale
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 23 * root.unit
                            color: root.raisedColor
                            border.width: dbPruneWrap.isFoc ? 2 * root.unit : 1.5 * root.unit
                            border.color: dbPruneWrap.isFoc ? root.coronaColor : root.outlineColor

                            CardLine {
                                anchors.centerIn: parent
                                width: parent.width - 18 * root.unit
                                horizontalAlignment: Text.AlignHCenter
                                unit: root.unit
                                boardLine: true
                                text: root.dbCard?.pruneLabel ?? ""
                                size: 15
                                weight: Font.DemiBold
                                color: root.inkColor
                                elide: Text.ElideRight
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            enabled: dbPruneWrap.isEnabled
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(29, "")
                        }
                    }
                }
            }
        }

        // Card 3: Add a cheat code (dashed outline card, Zone 9).
        Item {
            id: addCheatBox
            objectName: "addCheatCard"
            visible: root.view?.hasGame === true
            width: parent.width
            height: addCol.implicitHeight + 40 * root.unit

            Kit.FocusRing {
                anchors.fill: parent
                visible: root.zoneCode === 9 && root.ringAllowed
                radius: 22 * root.unit
                gap: 3 * root.unit
                thickness: 2.5 * root.unit
                glowColor: Kit.Tokens.glowColor
                glowBlur: 38 * root.unit
                glowSpread: 7 * root.unit
                pixelScale: root.pixelScale
            }

            Rectangle {
                anchors.fill: parent
                radius: 22 * root.unit
                color: (root.zoneCode === 9 && root.ringAllowed) ? root.raisedColor : root.cardColor
            }

            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    readonly property real cr: 22 * root.unit
                    fillColor: root.transparentColor
                    strokeColor: (root.zoneCode === 9 && root.ringAllowed) ? root.coronaColor : root.outlineColor
                    strokeWidth: 1.5 * root.unit
                    strokeStyle: ShapePath.DashLine
                    dashPattern: Kit.Tokens.dashPattern
                    startX: cr
                    startY: 0
                    PathLine { x: addCheatBox.width - (22 * root.unit); y: 0 }
                    PathArc { x: addCheatBox.width; y: 22 * root.unit; radiusX: 22 * root.unit; radiusY: 22 * root.unit }
                    PathLine { x: addCheatBox.width; y: addCheatBox.height - (22 * root.unit) }
                    PathArc { x: addCheatBox.width - (22 * root.unit); y: addCheatBox.height; radiusX: 22 * root.unit; radiusY: 22 * root.unit }
                    PathLine { x: 22 * root.unit; y: addCheatBox.height }
                    PathArc { x: 0; y: addCheatBox.height - (22 * root.unit); radiusX: 22 * root.unit; radiusY: 22 * root.unit }
                    PathLine { x: 0; y: 22 * root.unit }
                    PathArc { x: 22 * root.unit; y: 0; radiusX: 22 * root.unit; radiusY: 22 * root.unit }
                }
            }

            Row {
                x: 24 * root.unit
                y: 20 * root.unit
                width: parent.width - 48 * root.unit
                spacing: 18 * root.unit

                Rectangle {
                    y: (parent.height - height) / 2
                    width: viewPillLine.implicitWidth + 24 * root.unit
                    height: 34 * root.unit
                    radius: 17 * root.unit
                    color: root.transparentColor
                    border.width: 1.5 * root.unit
                    border.color: root.mutedColor

                    CardLine {
                        id: viewPillLine
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: root.addCard?.pill ?? ""
                        size: 13
                        weight: Font.DemiBold
                        spacing: 0.78
                        color: root.inkColor
                    }
                }

                Column {
                    id: addCol
                    width: parent.width - viewPillLine.implicitWidth - 42 * root.unit
                    spacing: 4 * root.unit
                    CardLine {
                        unit: root.unit
                        boardLine: true
                        text: root.addCard?.title ?? ""
                        size: 19
                        weight: Font.DemiBold
                        color: root.inkColor
                    }
                    CardLine {
                        width: parent.width
                        unit: root.unit
                        boardLine: true
                        text: root.addCard?.copy ?? ""
                        size: 15
                        color: root.mutedColor
                        elide: Text.ElideRight
                    }
                }
            }

            MouseArea {
                anchors.fill: parent
                onClicked: root.tool.eclipseActCode(4, "")
            }
        }
        }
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

    // Browse .cht file overlay modal.
    Kit.KeyboardModel {
        id: browseSearchTypist
        onTextChanged: {
            if (root.browseTyping && browseSearchInput.text !== browseSearchTypist.text) {
                browseSearchInput.text = browseSearchTypist.text
                root.tool.eclipseActCode(16, browseSearchTypist.text)
            }
        }
        onClosed: root.tool.eclipseActCode(11, "")
    }

    Item {
        objectName: "cheatsBrowseOverlay"
        visible: root.browseOpen
        anchors.fill: parent
        z: 10

        Rectangle {
            anchors.fill: parent
            color: Qt.alpha(root.groundColor, 0.88)
            MouseArea { anchors.fill: parent }
        }

        Rectangle {
            anchors.centerIn: parent
            width: 1560 * root.unit
            height: 920 * root.unit
            radius: 24 * root.unit
            color: root.cardColor
            border.width: 1 * root.unit
            border.color: root.outlineColor

            Column {
                x: 28 * root.unit
                y: 24 * root.unit
                width: parent.width - 56 * root.unit
                height: parent.height - 48 * root.unit
                spacing: 16 * root.unit

                // Browse top header: title, Library Matches / Full Database toggle, search field, and close button.
                Item {
                    width: parent.width
                    height: 52 * root.unit
                    Column {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 3 * root.unit
                        CardLine {
                            unit: root.unit
                            boardLine: true
                            text: root.view?.browseTitle ?? ""
                            size: 24
                            weight: Font.DemiBold
                            color: root.inkColor
                        }
                        CardLine {
                            unit: root.unit
                            boardLine: true
                            text: root.view?.browseHeaderSub ?? ""
                            size: 14
                            color: root.mutedColor
                        }
                    }

                    Row {
                        anchors.right: browseCloseWrap.left
                        anchors.rightMargin: 14 * root.unit
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 12 * root.unit

                        Rectangle {
                            width: 320 * root.unit
                            height: 40 * root.unit
                            radius: 20 * root.unit
                            color: root.groundColor
                            border.width: 1 * root.unit
                            border.color: root.outlineColor
                            Row {
                                anchors.fill: parent
                                anchors.margins: 4 * root.unit
                                spacing: 4 * root.unit
                                Rectangle {
                                    objectName: "browseModeMatched"
                                    width: (parent.width - 4 * root.unit) / 2
                                    height: parent.height
                                    radius: 16 * root.unit
                                    color: (root.view?.browseMatchedOnly === true) ? Kit.Tokens.accent : "transparent"
                                    border.width: (root.browseZone === 2 && root.browseModeCursor === 0) ? 1.5 * root.unit : 0
                                    border.color: root.coronaColor
                                    Kit.FocusRing {
                                        anchors.fill: parent
                                        visible: root.browseZone === 2 && root.browseModeCursor === 0
                                        radius: 16 * root.unit
                                        gap: 2 * root.unit
                                        thickness: 2 * root.unit
                                        glowColor: Kit.Tokens.glowColor
                                        glowBlur: 18 * root.unit
                                        glowSpread: 3 * root.unit
                                        pixelScale: root.pixelScale
                                    }
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: root.unit
                                        boardLine: true
                                        text: root.view?.browseModeMatchedLabel ?? ""
                                        size: 14
                                        weight: (root.view?.browseMatchedOnly === true) ? Font.DemiBold : Font.Normal
                                        color: (root.view?.browseMatchedOnly === true) ? Kit.Tokens.overAccent : root.inkColor
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.tool.eclipseActCode(23, "")
                                    }
                                }
                                Rectangle {
                                    objectName: "browseModeAll"
                                    width: (parent.width - 4 * root.unit) / 2
                                    height: parent.height
                                    radius: 16 * root.unit
                                    color: !(root.view?.browseMatchedOnly === true) ? Kit.Tokens.accent : "transparent"
                                    border.width: (root.browseZone === 2 && root.browseModeCursor === 1) ? 1.5 * root.unit : 0
                                    border.color: root.coronaColor
                                    Kit.FocusRing {
                                        anchors.fill: parent
                                        visible: root.browseZone === 2 && root.browseModeCursor === 1
                                        radius: 16 * root.unit
                                        gap: 2 * root.unit
                                        thickness: 2 * root.unit
                                        glowColor: Kit.Tokens.glowColor
                                        glowBlur: 18 * root.unit
                                        glowSpread: 3 * root.unit
                                        pixelScale: root.pixelScale
                                    }
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: root.unit
                                        boardLine: true
                                        text: root.view?.browseModeAllLabel ?? ""
                                        size: 14
                                        weight: !(root.view?.browseMatchedOnly === true) ? Font.DemiBold : Font.Normal
                                        color: !(root.view?.browseMatchedOnly === true) ? Kit.Tokens.overAccent : root.inkColor
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.tool.eclipseActCode(24, "")
                                    }
                                }
                            }
                        }

                        Rectangle {
                            objectName: "browseSearchBox"
                            width: 310 * root.unit
                            height: 40 * root.unit
                            radius: 20 * root.unit
                            color: root.groundColor
                            border.width: (browseSearchInput.activeFocus || root.browseZone === 3) ? 1.5 * root.unit : 1 * root.unit
                            border.color: (browseSearchInput.activeFocus || root.browseZone === 3) ? root.coronaColor : root.outlineColor
                            Kit.FocusRing {
                                anchors.fill: parent
                                visible: root.browseZone === 3 && !root.browseTyping
                                radius: 20 * root.unit
                                gap: 2 * root.unit
                                thickness: 2 * root.unit
                                glowColor: Kit.Tokens.glowColor
                                glowBlur: 20 * root.unit
                                glowSpread: 3 * root.unit
                                pixelScale: root.pixelScale
                            }
                            TextInput {
                                id: browseSearchInput
                                objectName: "browseSearchInput"
                                anchors.fill: parent
                                anchors.leftMargin: 16 * root.unit
                                anchors.rightMargin: 16 * root.unit
                                verticalAlignment: TextInput.AlignVCenter
                                color: root.inkColor
                                font.family: Kit.Tokens.faceText
                                font.pixelSize: 15 * root.unit
                                clip: true
                                onTextEdited: root.tool.eclipseActCode(16, browseSearchInput.text)
                                Keys.onPressed: (event) => {
                                    if (event.key === Qt.Key_Escape || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                                        browseSearchInput.focus = false
                                        cheatsNavScope.forceActiveFocus()
                                        event.accepted = true
                                    } else if (event.key === Qt.Key_Down) {
                                        browseSearchInput.focus = false
                                        cheatsNavScope.forceActiveFocus()
                                        root.tool.eclipseNav(1)
                                        event.accepted = true
                                    }
                                }
                            }
                            CardLine {
                                visible: browseSearchInput.text.length === 0
                                anchors.left: parent.left
                                anchors.leftMargin: 16 * root.unit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: root.unit
                                boardLine: true
                                text: root.view?.browseSearchPlaceholder ?? ""
                                size: 15
                                color: root.mutedColor
                            }
                        }
                    }

                    Rectangle {
                        id: browseCloseWrap
                        objectName: "browseCloseButton"
                        anchors.right: parent.right
                        y: (parent.height - height) / 2
                        width: 40 * root.unit
                        height: 40 * root.unit
                        radius: 20 * root.unit
                        color: root.raisedColor
                        border.width: root.browseZone === 9 ? 2 * root.unit : 1 * root.unit
                        border.color: root.browseZone === 9 ? root.coronaColor : root.outlineColor
                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: root.browseZone === 9
                            radius: 20 * root.unit
                            gap: 2 * root.unit
                            thickness: 2 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 20 * root.unit
                            glowSpread: 3 * root.unit
                            pixelScale: root.pixelScale
                        }
                        CardGlyph {
                            anchors.centerIn: parent
                            unit: root.unit
                            button: Kit.Pad.Back
                            family: root.padFamily
                            side: 22
                            letterSize: 13
                            ink: root.inkColor
                            ring: root.outlineColor
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(10, "")
                        }
                    }
                }

                // 3-column workbench: Systems sidebar (w 300), Archives list (w 440), .cht preview + import (remaining).
                Row {
                    width: parent.width
                    height: parent.height - 68 * root.unit
                    spacing: 16 * root.unit

                    Rectangle {
                        width: 300 * root.unit
                        height: parent.height
                        radius: 16 * root.unit
                        color: root.groundColor
                        border.width: 1 * root.unit
                        border.color: root.hairlineColor
                        ListView {
                            id: browseSysList
                            objectName: "browseSystemsList"
                            anchors.fill: parent
                            anchors.margins: 10 * root.unit
                            spacing: 4 * root.unit
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            readonly property int targetFocusIndex: root.browseSysCursor >= 0 && root.browseSysCursor < browseSysList.count ? root.browseSysCursor : -1
                            model: root.view?.browseSystems ?? []
                            Binding {
                                target: browseSysList
                                property: "currentIndex"
                                value: browseSysList.targetFocusIndex
                            }
                            onCountChanged: {
                                if (browseSysList.currentIndex !== browseSysList.targetFocusIndex) browseSysList.currentIndex = browseSysList.targetFocusIndex
                                if (browseSysList.targetFocusIndex >= 0) browseSysList.positionViewAtIndex(browseSysList.targetFocusIndex, ListView.Contain)
                            }
                            onCurrentIndexChanged: {
                                if (browseSysList.currentIndex !== browseSysList.targetFocusIndex) browseSysList.currentIndex = browseSysList.targetFocusIndex
                                if (browseSysList.currentIndex >= 0) browseSysList.positionViewAtIndex(browseSysList.currentIndex, ListView.Contain)
                            }
                            delegate: Rectangle {
                                id: sysPill
                                required property var modelData
                                width: browseSysList.width
                                height: 40 * root.unit
                                radius: 10 * root.unit
                                color: (sysPill.modelData.active === true) ? Kit.Tokens.accent : (sysPill.modelData.focused === true ? root.raisedColor : "transparent")
                                border.width: (sysPill.modelData.focused === true) ? 1.5 * root.unit : 0
                                border.color: root.coronaColor
                                Kit.FocusRing {
                                    anchors.fill: parent
                                    visible: root.browseZone === 0 && sysPill.modelData.focused === true
                                    radius: 10 * root.unit
                                    gap: 2 * root.unit
                                    thickness: 2 * root.unit
                                    glowColor: Kit.Tokens.glowColor
                                    glowBlur: 18 * root.unit
                                    glowSpread: 3 * root.unit
                                    pixelScale: root.pixelScale
                                }
                                CardLine {
                                    x: 12 * root.unit
                                    y: (parent.height - height) / 2
                                    width: parent.width - sysCnt.width - 30 * root.unit
                                    unit: root.unit
                                    boardLine: true
                                    text: sysPill.modelData.label ?? ""
                                    size: 14
                                    weight: (sysPill.modelData.active === true) ? Font.DemiBold : Font.Normal
                                    color: (sysPill.modelData.active === true) ? Kit.Tokens.overAccent : root.inkColor
                                    elide: Text.ElideRight
                                }
                                CardLine {
                                    id: sysCnt
                                    anchors.right: parent.right
                                    anchors.rightMargin: 10 * root.unit
                                    y: (parent.height - height) / 2
                                    unit: root.unit
                                    boardLine: true
                                    text: sysPill.modelData.countText ?? ""
                                    family: Kit.Tokens.faceCode
                                    size: 12
                                    color: (sysPill.modelData.active === true) ? Kit.Tokens.overAccent : root.mutedColor
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.tool.eclipseActCode(14, sysPill.modelData.folder ?? "")
                                }
                            }
                        }
                    }

                    Rectangle {
                        width: 440 * root.unit
                        height: parent.height
                        radius: 16 * root.unit
                        color: root.groundColor
                        border.width: 1 * root.unit
                        border.color: root.hairlineColor
                        ListView {
                            id: browseFilesList
                            objectName: "browseFilesList"
                            anchors.fill: parent
                            anchors.margins: 10 * root.unit
                            spacing: 6 * root.unit
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            readonly property int targetFocusIndex: root.browseFileCursor >= 0 && root.browseFileCursor < browseFilesList.count ? root.browseFileCursor : -1
                            model: root.view?.browseFiles ?? []
                            Binding {
                                target: browseFilesList
                                property: "currentIndex"
                                value: browseFilesList.targetFocusIndex
                            }
                            onCountChanged: {
                                if (browseFilesList.currentIndex !== browseFilesList.targetFocusIndex) browseFilesList.currentIndex = browseFilesList.targetFocusIndex
                                if (browseFilesList.targetFocusIndex >= 0) browseFilesList.positionViewAtIndex(browseFilesList.targetFocusIndex, ListView.Contain)
                            }
                            onCurrentIndexChanged: {
                                if (browseFilesList.currentIndex !== browseFilesList.targetFocusIndex) browseFilesList.currentIndex = browseFilesList.targetFocusIndex
                                if (browseFilesList.currentIndex >= 0) browseFilesList.positionViewAtIndex(browseFilesList.currentIndex, ListView.Contain)
                            }
                            delegate: Rectangle {
                                id: fileRow
                                required property var modelData
                                readonly property bool isSel: fileRow.modelData.selected === true
                                readonly property bool isFoc: fileRow.modelData.focused === true
                                width: browseFilesList.width
                                height: 62 * root.unit
                                radius: 12 * root.unit
                                color: (fileRow.isSel || fileRow.isFoc) ? root.raisedColor : root.cardColor
                                border.width: (fileRow.isSel || fileRow.isFoc) ? 1.5 * root.unit : 1 * root.unit
                                border.color: (fileRow.isSel || fileRow.isFoc) ? root.coronaColor : root.hairlineColor
                                Kit.FocusRing {
                                    anchors.fill: parent
                                    visible: root.browseZone === 1 && fileRow.isFoc
                                    radius: 12 * root.unit
                                    gap: 2 * root.unit
                                    thickness: 2 * root.unit
                                    glowColor: Kit.Tokens.glowColor
                                    glowBlur: 18 * root.unit
                                    glowSpread: 3 * root.unit
                                    pixelScale: root.pixelScale
                                }
                                Column {
                                    x: 14 * root.unit
                                    y: (parent.height - height) / 2
                                    width: parent.width - fileBadge.width - 36 * root.unit
                                    spacing: 3 * root.unit
                                    CardLine {
                                        width: parent.width
                                        unit: root.unit
                                        boardLine: true
                                        text: fileRow.modelData.title ?? ""
                                        size: 15
                                        weight: Font.DemiBold
                                        color: root.inkColor
                                        elide: Text.ElideRight
                                    }
                                    CardLine {
                                        width: parent.width
                                        unit: root.unit
                                        boardLine: true
                                        text: fileRow.modelData.systemFolder ?? ""
                                        size: 12
                                        color: root.mutedColor
                                        elide: Text.ElideRight
                                    }
                                }
                                Rectangle {
                                    id: fileBadge
                                    anchors.right: parent.right
                                    anchors.rightMargin: 12 * root.unit
                                    y: (parent.height - height) / 2
                                    width: fileBadgeTxt.width + 18 * root.unit
                                    height: 26 * root.unit
                                    radius: 13 * root.unit
                                    color: (fileRow.modelData.matched === true) ? Qt.alpha(Kit.Tokens.success, 0.16) : root.groundColor
                                    border.width: 1 * root.unit
                                    border.color: root.outlineColor
                                    CardLine {
                                        id: fileBadgeTxt
                                        anchors.centerIn: parent
                                        unit: root.unit
                                        boardLine: true
                                        text: fileRow.modelData.badgeWords ?? ""
                                        size: 12
                                        weight: Font.DemiBold
                                        color: (fileRow.modelData.matched === true) ? Kit.Tokens.success : root.mutedColor
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.tool.eclipseActCode(17, fileRow.modelData.indexKey ?? "")
                                }
                            }
                        }
                    }

                    Item {
                        width: parent.width - 772 * root.unit
                        height: parent.height
                        Column {
                            anchors.fill: parent
                            spacing: 12 * root.unit

                            Rectangle {
                                width: parent.width
                                height: 52 * root.unit
                                radius: 14 * root.unit
                                color: root.groundColor
                                border.width: 1 * root.unit
                                border.color: root.hairlineColor
                                Row {
                                    anchors.left: parent.left
                                    anchors.leftMargin: 14 * root.unit
                                    anchors.right: targetActionRow.left
                                    anchors.rightMargin: 12 * root.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 10 * root.unit
                                    CardLine {
                                        id: targetPrefixLine
                                        unit: root.unit
                                        boardLine: true
                                        text: root.view?.browseTargetLabel ?? ""
                                        size: 14
                                        color: root.mutedColor
                                    }
                                    CardLine {
                                        objectName: "browseTargetTitle"
                                        width: Math.max(80 * root.unit, parent.width - targetPrefixLine.width - 10 * root.unit)
                                        unit: root.unit
                                        boardLine: true
                                        text: root.view?.browseTargetSummary ?? ""
                                        size: 15
                                        weight: Font.DemiBold
                                        color: root.inkColor
                                        elide: Text.ElideRight
                                    }
                                }
                                Row {
                                    id: targetActionRow
                                    anchors.right: parent.right
                                    anchors.rightMargin: 12 * root.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 8 * root.unit
                                    Rectangle {
                                        objectName: "browseTargetPill"
                                        visible: root.view?.browseTargetMulti === true
                                        width: switchTargetTxt.width + 20 * root.unit
                                        height: 32 * root.unit
                                        radius: 16 * root.unit
                                        color: root.raisedColor
                                        border.width: (root.browseZone === 4) ? 1.5 * root.unit : 1 * root.unit
                                        border.color: (root.browseZone === 4) ? root.coronaColor : root.outlineColor
                                        Kit.FocusRing {
                                            anchors.fill: parent
                                            visible: root.browseZone === 4
                                            radius: 16 * root.unit
                                            gap: 2 * root.unit
                                            thickness: 2 * root.unit
                                            glowColor: Kit.Tokens.glowColor
                                            glowBlur: 18 * root.unit
                                            glowSpread: 3 * root.unit
                                            pixelScale: root.pixelScale
                                        }
                                        CardLine {
                                            id: switchTargetTxt
                                            anchors.centerIn: parent
                                            unit: root.unit
                                            boardLine: true
                                            text: root.view?.browseNextGameLabel ?? ""
                                            size: 13
                                            color: root.inkColor
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: root.tool.eclipseActCode(25, "")
                                        }
                                    }
                                    Rectangle {
                                        objectName: "browseSelectAllBtn"
                                        width: selectAllTxt.width + 20 * root.unit
                                        height: 32 * root.unit
                                        radius: 16 * root.unit
                                        color: root.raisedColor
                                        border.width: (root.browseZone === 5) ? 1.5 * root.unit : 1 * root.unit
                                        border.color: (root.browseZone === 5) ? root.coronaColor : root.outlineColor
                                        Kit.FocusRing {
                                            anchors.fill: parent
                                            visible: root.browseZone === 5
                                            radius: 16 * root.unit
                                            gap: 2 * root.unit
                                            thickness: 2 * root.unit
                                            glowColor: Kit.Tokens.glowColor
                                            glowBlur: 18 * root.unit
                                            glowSpread: 3 * root.unit
                                            pixelScale: root.pixelScale
                                        }
                                        CardLine {
                                            id: selectAllTxt
                                            anchors.centerIn: parent
                                            unit: root.unit
                                            boardLine: true
                                            text: root.view?.browseToggleAllLabel ?? ""
                                            size: 13
                                            color: root.inkColor
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: root.tool.eclipseActCode(22, "")
                                        }
                                    }
                                }
                            }

                            ListView {
                                id: browseListView
                                width: parent.width
                                height: parent.height - 128 * root.unit
                                spacing: 8 * root.unit
                                bottomMargin: 8 * root.unit
                                reuseItems: true
                                clip: true
                                boundsBehavior: Flickable.StopAtBounds
                                readonly property int targetFocusIndex: root.browseCursor >= 0 && root.browseCursor < browseModel.count ? root.browseCursor : -1
                                model: browseModel
                                Binding {
                                    target: browseListView
                                    property: "currentIndex"
                                    value: browseListView.targetFocusIndex
                                }
                                onCountChanged: {
                                    if (browseListView.currentIndex !== browseListView.targetFocusIndex) browseListView.currentIndex = browseListView.targetFocusIndex
                                    if (browseListView.targetFocusIndex >= 0) browseListView.positionViewAtIndex(browseListView.targetFocusIndex, ListView.Contain)
                                }
                                onCurrentIndexChanged: {
                                    if (browseListView.currentIndex !== browseListView.targetFocusIndex) browseListView.currentIndex = browseListView.targetFocusIndex
                                    if (browseListView.currentIndex >= 0) browseListView.positionViewAtIndex(browseListView.currentIndex, ListView.Contain)
                                }
                                delegate: Item {
                                    id: chtRow
                                    required property int index
                                    required property var model
                                    readonly property var modelData: chtRow.model.item
                                    readonly property bool rowFocused: root.browseZone === 6 && chtRow.index === root.browseCursor
                                    width: browseListView.width
                                    height: 60 * root.unit

                                    Kit.FocusRing {
                                        anchors.fill: parent
                                        visible: chtRow.rowFocused
                                        radius: 12 * root.unit
                                        gap: 2 * root.unit
                                        thickness: 2 * root.unit
                                        glowColor: Kit.Tokens.glowColor
                                        glowBlur: 20 * root.unit
                                        glowSpread: 4 * root.unit
                                        pixelScale: root.pixelScale
                                    }

                                    Rectangle {
                                        anchors.fill: parent
                                        radius: 12 * root.unit
                                        color: chtRow.rowFocused ? root.raisedColor : root.groundColor
                                        border.width: 1 * root.unit
                                        border.color: chtRow.rowFocused ? root.coronaColor : root.hairlineColor
                                    }

                                    Rectangle {
                                        id: checkBox
                                        x: 14 * root.unit
                                        y: (parent.height - height) / 2
                                        width: 24 * root.unit
                                        height: 24 * root.unit
                                        radius: 6 * root.unit
                                        color: (chtRow.modelData.checked === true) ? Kit.Tokens.accent : "transparent"
                                        border.width: 1.5 * root.unit
                                        border.color: (chtRow.modelData.checked === true) ? Kit.Tokens.accent : root.outlineColor
                                        CardLine {
                                            visible: chtRow.modelData.checked === true
                                            anchors.centerIn: parent
                                            unit: root.unit
                                            boardLine: true
                                            text: root.view?.browseCheckGlyph ?? ""
                                            size: 14
                                            weight: Font.Bold
                                            color: Kit.Tokens.overAccent
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: root.tool.eclipseActCode(18, chtRow.modelData.indexKey ?? "")
                                        }
                                    }

                                    CardLine {
                                        x: 50 * root.unit
                                        y: (parent.height - height) / 2
                                        width: 340 * root.unit
                                        unit: root.unit
                                        boardLine: true
                                        text: chtRow.modelData.name ?? ""
                                        size: 16
                                        weight: Font.DemiBold
                                        color: root.inkColor
                                        elide: Text.ElideRight
                                    }

                                    CardLine {
                                        x: 400 * root.unit
                                        y: (parent.height - height) / 2
                                        width: 180 * root.unit
                                        unit: root.unit
                                        boardLine: true
                                        text: chtRow.modelData.code ?? ""
                                        family: Kit.Tokens.faceCode
                                        size: 14
                                        weight: Font.Bold
                                        color: root.coronaColor
                                        elide: Text.ElideRight
                                    }

                                    Rectangle {
                                        anchors.right: parent.right
                                        anchors.rightMargin: 14 * root.unit
                                        y: (parent.height - height) / 2
                                        width: statusBadgeLine.implicitWidth + 20 * root.unit
                                        height: 30 * root.unit
                                        radius: 15 * root.unit
                                        color: chtRow.modelData.added ? Qt.alpha(root.coronaColor, 0.16) : root.raisedColor
                                        border.width: 1 * root.unit
                                        border.color: chtRow.modelData.added ? root.coronaColor : root.outlineColor
                                        CardLine {
                                            id: statusBadgeLine
                                            anchors.centerIn: parent
                                            unit: root.unit
                                            boardLine: true
                                            text: chtRow.modelData.statusWords ?? ""
                                            size: 13
                                            weight: Font.DemiBold
                                            color: chtRow.modelData.added ? root.coronaColor : root.inkColor
                                        }
                                    }

                                    MouseArea {
                                        x: 48 * root.unit
                                        y: 0
                                        width: parent.width - 48 * root.unit
                                        height: parent.height
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.tool.eclipseActCode(0, chtRow.modelData.indexKey ?? "")
                                    }
                                }
                            }

                            Item {
                                width: parent.width
                                height: 52 * root.unit
                                CardLine {
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - importBtnRow.width - 16 * root.unit
                                    unit: root.unit
                                    boardLine: true
                                    text: root.view?.browseImportNote ?? ""
                                    size: 14
                                    color: (root.view?.browseImportError === true) ? Kit.Tokens.error : Kit.Tokens.success
                                    elide: Text.ElideRight
                                }
                                Row {
                                    id: importBtnRow
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 10 * root.unit
                                    Rectangle {
                                        objectName: "browseImportSelectedBtn"
                                        width: importSelTxt.width + 28 * root.unit
                                        height: 44 * root.unit
                                        radius: 22 * root.unit
                                        color: root.raisedColor
                                        border.width: (root.browseZone === 7) ? 2 * root.unit : 1.5 * root.unit
                                        border.color: (root.browseZone === 7) ? root.coronaColor : root.outlineColor
                                        Kit.FocusRing {
                                            anchors.fill: parent
                                            visible: root.browseZone === 7
                                            radius: 22 * root.unit
                                            gap: 2 * root.unit
                                            thickness: 2 * root.unit
                                            glowColor: Kit.Tokens.glowColor
                                            glowBlur: 20 * root.unit
                                            glowSpread: 3 * root.unit
                                            pixelScale: root.pixelScale
                                        }
                                        CardLine {
                                            id: importSelTxt
                                            anchors.centerIn: parent
                                            unit: root.unit
                                            boardLine: true
                                            text: root.view?.browseImportSelectedLabel ?? ""
                                            size: 15
                                            weight: Font.DemiBold
                                            color: root.inkColor
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: root.tool.eclipseActCode(19, "")
                                        }
                                    }
                                    Rectangle {
                                        objectName: "browseImportAllBtn"
                                        width: importAllTxt.width + 28 * root.unit
                                        height: 44 * root.unit
                                        radius: 22 * root.unit
                                        color: Kit.Tokens.accent
                                        border.width: (root.browseZone === 8) ? 2 * root.unit : 0
                                        border.color: root.coronaColor
                                        Kit.FocusRing {
                                            anchors.fill: parent
                                            visible: root.browseZone === 8
                                            radius: 22 * root.unit
                                            gap: 2 * root.unit
                                            thickness: 2 * root.unit
                                            glowColor: Kit.Tokens.glowColor
                                            glowBlur: 20 * root.unit
                                            glowSpread: 3 * root.unit
                                            pixelScale: root.pixelScale
                                        }
                                        CardLine {
                                            id: importAllTxt
                                            anchors.centerIn: parent
                                            unit: root.unit
                                            boardLine: true
                                            text: root.view?.browseImportAllLabel ?? ""
                                            size: 15
                                            weight: Font.DemiBold
                                            color: Kit.Tokens.overAccent
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: root.tool.eclipseActCode(20, "")
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Rectangle {
                id: browseKeyboardDock
                visible: root.browseOpen && root.browseTyping
                x: 20 * root.unit
                y: parent.height - height - 20 * root.unit
                width: parent.width - 40 * root.unit
                height: browseKeyboard.height + 24 * root.unit
                radius: 18 * root.unit
                color: root.cardColor
                border.width: 1 * root.unit
                border.color: root.outlineColor

                EclipseKeyboard {
                    id: browseKeyboard
                    x: 12 * root.unit
                    y: 12 * root.unit
                    width: parent.width - 24 * root.unit
                    unit: root.unit
                    pixelScale: root.pixelScale
                    typist: browseSearchTypist
                    focus: root.browseOpen && root.browseTyping
                    activeFocusOnKeys: root.browseOpen && root.browseTyping
                    eraseIcon: root.view?.eraseIcon ?? ""
                }
            }
        }
    }

    // Add / Edit cheat modal with docked EclipseKeyboard.
    Kit.KeyboardModel {
        id: cheatTypist
        onTextChanged: root.tool.eclipseSetField(root.editorField, cheatTypist.text)
        onClosed: root.tool.eclipseActCode(11, "")
    }

    Item {
        objectName: "cheatsEditorOverlay"
        visible: root.editorOpen
        anchors.fill: parent
        z: 15

        Rectangle {
            anchors.fill: parent
            color: Qt.alpha(root.groundColor, 0.88)
            MouseArea { anchors.fill: parent }
        }

        Rectangle {
            id: editorModalCard
            objectName: "cheatsEditorCard"
            anchors.horizontalCenter: parent.horizontalCenter
            y: Math.max(48 * root.unit, (parent.height - 96 * root.unit - height) / 2)
            width: 1510 * root.unit
            height: editorFormCol.implicitHeight + 64 * root.unit
            radius: 24 * root.unit
            color: root.cardColor
            border.width: 1 * root.unit
            border.color: root.outlineColor

            Column {
                id: editorFormCol
                x: 32 * root.unit
                y: 32 * root.unit
                width: parent.width - 64 * root.unit
                spacing: 20 * root.unit

            CardLine {
                objectName: "cheatEditorTitle"
                unit: root.unit
                boardLine: true
                text: root.view?.editorTitle ?? ""
                size: 36
                weight: Font.DemiBold
                color: root.inkColor
            }

            CardLine {
                unit: root.unit
                boardLine: true
                text: root.view?.editorSubtitle ?? ""
                size: 20
                color: root.mutedColor
            }

            Row {
                width: parent.width
                spacing: 20 * root.unit

                Column {
                    width: (parent.width - 20 * root.unit) / 2
                    spacing: 8 * root.unit
                    CardLine {
                        unit: root.unit
                        boardLine: true
                        text: root.view?.editorDescLabel ?? ""
                        size: 15
                        weight: Font.DemiBold
                        color: root.roseColor
                    }
                    Item {
                        objectName: "cheatEditorDesc"
                        width: parent.width
                        height: 68 * root.unit
                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: root.editorField === 0 && !root.editorTyping
                            radius: 16 * root.unit
                            gap: 3 * root.unit
                            thickness: 2.5 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 28 * root.unit
                            glowSpread: 5 * root.unit
                            pixelScale: root.pixelScale
                        }
                        Rectangle {
                            anchors.fill: parent
                            radius: 16 * root.unit
                            color: root.raisedColor
                            border.width: 1.5 * root.unit
                            border.color: root.editorField === 0 ? root.coronaColor : root.hairlineColor
                            CardLine {
                                x: 20 * root.unit
                                y: (parent.height - height) / 2
                                width: parent.width - 40 * root.unit
                                unit: root.unit
                                boardLine: true
                                text: (root.view?.editorDesc ?? "").length > 0 ? (root.view?.editorDesc ?? "") : (root.view?.editorDescHint ?? "")
                                size: 22
                                color: (root.view?.editorDesc ?? "").length > 0 ? root.inkColor : root.dimColor
                                elide: Text.ElideRight
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: root.tool.eclipseActCode(12, "")
                        }
                    }
                }

                Column {
                    width: (parent.width - 20 * root.unit) / 2
                    spacing: 8 * root.unit
                    CardLine {
                        unit: root.unit
                        boardLine: true
                        text: root.view?.editorCodeLabel ?? ""
                        size: 15
                        weight: Font.DemiBold
                        color: root.roseColor
                    }
                    Item {
                        objectName: "cheatEditorCode"
                        width: parent.width
                        height: 68 * root.unit
                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: root.editorField === 1 && !root.editorTyping
                            radius: 16 * root.unit
                            gap: 3 * root.unit
                            thickness: 2.5 * root.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 28 * root.unit
                            glowSpread: 5 * root.unit
                            pixelScale: root.pixelScale
                        }
                        Rectangle {
                            anchors.fill: parent
                            radius: 16 * root.unit
                            color: root.raisedColor
                            border.width: 1.5 * root.unit
                            border.color: root.editorField === 1 ? root.coronaColor : root.hairlineColor
                            CardLine {
                                x: 20 * root.unit
                                y: (parent.height - height) / 2
                                width: parent.width - 40 * root.unit
                                unit: root.unit
                                boardLine: true
                                text: (root.view?.editorCode ?? "").length > 0 ? (root.view?.editorCode ?? "") : (root.view?.editorCodeHint ?? "")
                                family: Kit.Tokens.faceCode
                                size: 22
                                weight: Font.Bold
                                color: (root.view?.editorCode ?? "").length > 0 ? root.coronaColor : root.dimColor
                                elide: Text.ElideRight
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: root.tool.eclipseActCode(13, "")
                        }
                    }
                }
            }

            CardLine {
                objectName: "cheatEditorError"
                visible: (root.view?.editorError ?? "").length > 0
                width: parent.width
                unit: root.unit
                boardLine: true
                text: root.view?.editorError ?? ""
                size: 17
                weight: Font.DemiBold
                color: Kit.Tokens.error
            }

            Row {
                spacing: 16 * root.unit
                Item {
                    objectName: "cheatEditorSave"
                    width: saveLabelLine.implicitWidth + 48 * root.unit
                    height: 54 * root.unit
                    Kit.FocusRing {
                        anchors.fill: parent
                        visible: root.editorField === 2
                        radius: 27 * root.unit
                        gap: 3 * root.unit
                        thickness: 2 * root.unit
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 24 * root.unit
                        glowSpread: 4 * root.unit
                        pixelScale: root.pixelScale
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 27 * root.unit
                        color: root.editorField === 2 ? root.coronaColor : root.raisedColor
                        border.width: root.editorField === 2 ? 0 : 1.5 * root.unit
                        border.color: root.outlineColor
                        CardLine {
                            id: saveLabelLine
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.view?.editorSaveLabel ?? ""
                            size: 18
                            weight: Font.DemiBold
                            color: root.editorField === 2 ? root.overAccentColor : root.inkColor
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: root.tool.eclipseActCode(8, "")
                    }
                }

                Item {
                    objectName: "cheatEditorCancel"
                    width: cancelLabelLine.implicitWidth + 48 * root.unit
                    height: 54 * root.unit
                    Kit.FocusRing {
                        anchors.fill: parent
                        visible: root.editorField === 3
                        radius: 27 * root.unit
                        gap: 3 * root.unit
                        thickness: 2 * root.unit
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 24 * root.unit
                        glowSpread: 4 * root.unit
                        pixelScale: root.pixelScale
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 27 * root.unit
                        color: root.raisedColor
                        border.width: 1.5 * root.unit
                        border.color: root.editorField === 3 ? root.coronaColor : root.outlineColor
                        CardLine {
                            id: cancelLabelLine
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.view?.editorCancelLabel ?? ""
                            size: 18
                            weight: Font.DemiBold
                            color: root.inkColor
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: root.tool.eclipseActCode(9, "")
                    }
                }
            }

            EclipseKeyboard {
                id: cheatKeyboard
                visible: root.editorTyping
                unit: root.unit
                pixelScale: root.pixelScale
                typist: cheatTypist
                focus: root.editorOpen && root.editorTyping
                activeFocusOnKeys: root.editorOpen && root.editorTyping
                eraseIcon: root.view?.eraseIcon ?? ""
            }
            }
        }
    }
}
