pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Big Picture Eclipse 2.0 3-column Core Debug & System Telemetry workbench.
FocusScope {
    id: root
    objectName: "debugEclipseRoot"
    required property DebugWorkbenchModel debugModel
    required property SysTelemetryModel telemetry
    required property Clock clock
    required property int battery
    required property int padFamily
    required property bool splashShown
    property bool bigScreen: true

    focus: true

    readonly property real boardHeight: 1200
    readonly property real boardUnit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property var view: JSON.parse(root.debugModel.viewJson)
    readonly property var tel: JSON.parse(root.telemetry.snapshotJson)
    readonly property var stackHealth: JSON.parse(root.debugModel.stackHealthJson)
    readonly property var emptyObj: JSON.parse(root.debugModel.emptyObjectJson)
    readonly property var labels: root.view.labels ?? root.emptyObj
    readonly property var keys: root.view.keys ?? root.emptyObj
    readonly property var ops: root.view.ops ?? root.emptyObj
    readonly property var telLabels: root.tel.labels ?? root.emptyObj
    readonly property var hostTel: root.tel.host ?? root.emptyObj
    readonly property var procTel: root.tel.process ?? root.emptyObj
    readonly property var inspector: root.view.inspector ?? null
    readonly property string activeTab: root.view.activeTab ?? ""
    readonly property string activeTool: root.view.activeTool ?? ""
    readonly property bool hasSession: root.view.hasSession ?? false
    readonly property bool paused: root.view.paused ?? false
    readonly property string panelNotice: root.view.panelNotice ?? ""
    readonly property string problemText: root.debugModel.problem.length > 0 ? root.debugModel.problem : root.telemetry.problem
    readonly property bool cliTyping: root.debugModel.cliTyping
    readonly property bool hexPadOpen: root.debugModel.hexPadOpen
    readonly property int focusZone: root.debugModel.focusZone

    readonly property real outerPadX: 56 * root.boardUnit
    readonly property real paneGap: 18 * root.boardUnit
    readonly property real stageW: Math.max(400 * root.boardUnit, canvas.width - 2 * root.outerPadX)
    readonly property bool wideBoard: (canvas.width / Math.max(0.01, root.boardUnit)) > 2020
    readonly property real leftRailW: (root.wideBoard ? 280 : 268) * root.boardUnit
    readonly property real rightPaneW: (root.wideBoard ? 472 : 460) * root.boardUnit
    readonly property real centerStageW: Math.max(300 * root.boardUnit, root.stageW - root.leftRailW - root.rightPaneW - 2 * root.paneGap)
    readonly property real bodyY: 108 * root.boardUnit
    readonly property real bodyH: 1004 * root.boardUnit

    signal backRequested()
    signal focusActive()

    onFocusActive: {
        if (root.hexPadOpen) hexPadModal.forceActiveFocus()
        else if (root.cliTyping) cliOverlay.forceActiveFocus()
        else mainFocus.forceActiveFocus()
    }
    onHexPadOpenChanged: {
        if (root.hexPadOpen && !root.splashShown) hexPadModal.forceActiveFocus()
        else if (root.visible && !root.splashShown) mainFocus.forceActiveFocus()
    }
    onCliTypingChanged: {
        if (root.cliTyping) {
            cliTypist.setText(root.debugModel.cliDraft, root.debugModel.cliDraft.length)
            if (!root.splashShown) cliOverlay.forceActiveFocus()
        } else if (root.visible && !root.splashShown) {
            mainFocus.forceActiveFocus()
        }
    }
    onVisibleChanged: {
        if (root.visible) root.debugModel.refresh()
        if (root.visible && !root.splashShown) root.focusActive()
    }
    onActiveFocusChanged: if (root.activeFocus && !root.splashShown) root.focusActive()

    EclipseListModel { id: disasmModel; rows: root.debugModel.disasmRowsJson }
    EclipseListModel { id: memoryModel; rows: root.debugModel.memoryRowsJson }
    EclipseListModel { id: regsModel; rows: root.debugModel.registersRowsJson }
    EclipseListModel { id: stackModel; rows: root.debugModel.callStackRowsJson }
    EclipseListModel { id: spritesModel; rows: root.debugModel.spritesRowsJson }
    EclipseListModel { id: palettesModel; rows: root.debugModel.palettesRowsJson }
    EclipseListModel { id: audioModel; rows: root.debugModel.audioRowsJson }
    EclipseListModel { id: dmaModel; rows: root.debugModel.dmaRowsJson }
    EclipseListModel { id: vectorsModel; rows: root.debugModel.vectorsRowsJson }
    EclipseListModel { id: unitsModel; rows: root.debugModel.unitsRowsJson }
    EclipseListModel { id: bpsModel; rows: root.debugModel.breakpointsRowsJson }
    EclipseListModel { id: watchesModel; rows: root.debugModel.watchesRowsJson }
    EclipseListModel { id: freezesModel; rows: root.debugModel.freezesRowsJson }
    EclipseListModel { id: labelsModel; rows: root.debugModel.labelsRowsJson }
    EclipseListModel { id: profileModel; rows: root.debugModel.profileRowsJson }
    EclipseListModel { id: cliModel; rows: root.debugModel.cliRowsJson }
    EclipseListModel { id: gfxCmdModel; rows: root.debugModel.gfxCommandsRowsJson }
    EclipseListModel { id: traceModel; rows: root.debugModel.traceRowsJson }
    EclipseListModel { id: hwEventsModel; rows: root.debugModel.hwEventsRowsJson }
    EclipseListModel { id: memSearchModel; rows: root.debugModel.memSearchRowsJson }
    EclipseListModel { id: mmioModel; rows: root.debugModel.mmioRowsJson }
    EclipseListModel { id: stackThreadsModel; rows: root.debugModel.stackThreadsRowsJson }
    EclipseListModel { id: stackEventsModel; rows: root.debugModel.stackEventsRowsJson }

    component ActionPill: Rectangle {
        id: pill
        required property string text
        property bool primary: false
        property bool active: false
        property bool focused: false
        property bool danger: false
        property real pillHeight: 34 * root.boardUnit
        property int fontSize: 14
        signal triggered()
        height: pill.pillHeight
        width: pillTxt.width + 22 * root.boardUnit
        radius: pill.pillHeight / 2
        color: pill.focused ? Kit.Tokens.accent
            : (pill.primary ? Kit.Tokens.accent
            : (pill.active ? Qt.alpha(ThemeInk.corona, 0.20)
            : (pill.danger
                ? Qt.rgba(Kit.Tokens.surface.r * 0.78 + ThemeInk.error.r * 0.22,
                          Kit.Tokens.surface.g * 0.78 + ThemeInk.error.g * 0.22,
                          Kit.Tokens.surface.b * 0.78 + ThemeInk.error.b * 0.22, 1.0)
                : Kit.Tokens.inputSurface)))
        border.width: (pill.focused || pill.primary) ? 0 : Math.max(1, 1 * root.boardUnit)
        border.color: pill.danger ? ThemeInk.error : (pill.active ? ThemeInk.corona : ThemeInk.hairline)

        CardLine {
            id: pillTxt
            anchors.centerIn: parent
            unit: root.boardUnit
            boardLine: true
            text: pill.text
            size: pill.fontSize
            weight: (pill.focused || pill.primary || pill.active) ? Font.Bold : Font.DemiBold
            color: (pill.focused || pill.primary) ? Kit.Tokens.overAccent
                : (pill.danger ? ThemeInk.error
                : (pill.active ? ThemeInk.corona : Kit.Tokens.textStrong))
        }
        TapHandler {
            onTapped: pill.triggered()
        }
    }

    Kit.NormalizedCanvas {
        id: canvas
        objectName: "debugEclipseCanvas"

        Kit.Frame {
            id: frame
            objectName: "debugEclipseFrame"
            anchors.fill: parent
            focus: !root.splashShown && root.visible
            form: Kit.Forms.BigScreen
            surfaceDrawn: false
            helpShown: false
            padFamily: root.padFamily
            controller.navigationShown: false
            controller.actionLines: root.cliTyping ? root.debugModel.typingActionLines : root.debugModel.actionLines

            Connections {
                target: frame.controller
                enabled: !root.cliTyping
                function onBackDeclined() { root.debugModel.handleBack() }
                function onActionInvoked(key) { root.debugModel.handleAction(key) }
            }
            Connections {
                target: frame.controller
                enabled: root.cliTyping
                function onActionInvoked(key) { cliTypist.act(key) }
            }
            Connections {
                target: root.debugModel
                function onBackRequested() { root.backRequested() }
                function onTelemetryScrollRequested(delta) { bpTelFlick.contentY = Math.max(0, Math.min(Math.max(0, bpTelFlick.contentHeight - bpTelFlick.height), bpTelFlick.contentY + delta)) }
            }

            FocusScope {
                id: mainFocus
                x: -frame.safeX
                y: -frame.safeY
                width: canvas.width
                height: canvas.height
                focus: !root.hexPadOpen && !root.cliTyping
                Keys.onPressed: (event) => event.accepted = root.debugModel.handleKey(event.key, event.modifiers)

                Rectangle {
                    anchors.fill: parent
                    color: Kit.Tokens.surface
                }

                Kit.Backdrop {
                    objectName: "debugEclipseBackdrop"
                    anchors.fill: parent
                    pixelScale: canvas.unit
                }

                EclipseLimbBackdrop {
                    anchors.fill: parent
                    unit: root.boardUnit
                    pixelScale: canvas.unit
                }

                // Top Header & Compact Execution Transport Strip (y: 36u..92u, h: 56u).
                Item {
                    id: topStrip
                    objectName: "debugEclipseTopStrip"
                    x: root.outerPadX
                    y: 36 * root.boardUnit
                    width: root.stageW
                    height: 56 * root.boardUnit

                    RowLayout {
                        anchors.fill: parent
                        spacing: 12 * root.boardUnit

                        // Left: Crescent + Title + System·Core pill
                        Item {
                            Layout.preferredWidth: 28 * root.boardUnit
                            Layout.preferredHeight: 28 * root.boardUnit
                            Layout.alignment: Qt.AlignVCenter
                            Shape {
                                width: 34
                                height: 34
                                scale: (28 * root.boardUnit) / 34
                                transformOrigin: Item.TopLeft
                                preferredRendererType: Shape.CurveRenderer
                                ShapePath {
                                    fillColor: Kit.Tokens.coronaColor
                                    strokeColor: "transparent"
                                    fillRule: ShapePath.OddEvenFill
                                    PathSvg { path: Marks.menuCrescent }
                                }
                            }
                        }

                        CardLine {
                            objectName: "debugEclipseTitle"
                            Layout.alignment: Qt.AlignVCenter
                            unit: root.boardUnit
                            boardLine: true
                            text: root.labels.title ?? ""
                            size: 22
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }

                        Rectangle {
                            Layout.alignment: Qt.AlignVCenter
                            Layout.preferredHeight: 32 * root.boardUnit
                            Layout.preferredWidth: Math.min(240 * root.boardUnit, badgeLine.implicitWidth + 24 * root.boardUnit)
                            Layout.maximumWidth: 240 * root.boardUnit
                            radius: 16 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: Math.max(1, 1 * root.boardUnit)
                            border.color: ThemeInk.coronaSoft
                            clip: true
                            CardLine {
                                id: badgeLine
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.margins: 12 * root.boardUnit
                                unit: root.boardUnit
                                boardLine: true
                                text: root.view.headerBadge ?? ""
                                size: 14
                                weight: Font.Bold
                                color: ThemeInk.corona
                                elide: Text.ElideRight
                            }
                        }

                        Item { Layout.fillWidth: true }

                        // Center-Right: Compact Execution Transport Strip
                        Row {
                            objectName: "debugEclipseRunControls"
                            visible: root.hasSession
                            Layout.alignment: Qt.AlignVCenter
                            spacing: 8 * root.boardUnit

                            Rectangle {
                                height: 34 * root.boardUnit
                                width: Math.min(180 * root.boardUnit, bpRunBadgeTxt.implicitWidth + 22 * root.boardUnit)
                                radius: 17 * root.boardUnit
                                color: root.paused ? ThemeInk.attentionFill : ThemeInk.successFill
                                border.width: Math.max(1, 1 * root.boardUnit)
                                border.color: root.paused ? ThemeInk.attention : ThemeInk.success
                                CardLine {
                                    id: bpRunBadgeTxt
                                    anchors.centerIn: parent
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.view.frameText ?? ""
                                    size: 13
                                    weight: Font.Bold
                                    color: root.paused ? ThemeInk.attention : ThemeInk.success
                                }
                            }

                            ActionPill {
                                text: root.paused ? (root.labels.resumeBtn ?? "") : (root.labels.pauseBtn ?? "")
                                primary: true
                                onTriggered: root.debugModel.runControl(root.paused ? (root.ops.resume ?? "") : (root.ops.pause ?? ""))
                            }

                            ActionPill {
                                objectName: "debugEclipseStepBtn"
                                text: root.labels.stepBtn ?? ""
                                onTriggered: root.debugModel.runControl(root.ops.step ?? "")
                            }

                            ActionPill {
                                objectName: "debugEclipseStepOverBtn"
                                text: root.labels.stepOverBtn ?? ""
                                onTriggered: root.debugModel.runControl(root.ops.stepOver ?? "")
                            }

                            ActionPill {
                                objectName: "debugEclipseStepOutBtn"
                                text: root.labels.stepOutBtn ?? ""
                                onTriggered: root.debugModel.runControl(root.ops.stepOut ?? "")
                            }

                            ActionPill {
                                objectName: "debugEclipseStepFrameBtn"
                                text: root.labels.stepFrameBtn ?? ""
                                onTriggered: root.debugModel.runControl(root.ops.stepFrame ?? "")
                            }

                            ActionPill {
                                objectName: "debugEclipseLiveBtn"
                                text: root.debugModel.autoRefresh ? (root.labels.autoRefreshOn ?? "") : (root.labels.autoRefreshOff ?? "")
                                active: root.debugModel.autoRefresh
                                onTriggered: root.debugModel.autoRefresh = !root.debugModel.autoRefresh
                            }
                        }

                        // Far-Right: Concise Telemetry Pill + Battery + Clock
                        Rectangle {
                            visible: (root.tel.compactPill ?? "").length > 0
                            Layout.alignment: Qt.AlignVCenter
                            Layout.preferredHeight: 32 * root.boardUnit
                            Layout.minimumWidth: 168 * root.boardUnit
                            Layout.preferredWidth: Math.max(168 * root.boardUnit, telSummaryTxt.implicitWidth + 24 * root.boardUnit)
                            radius: 16 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: Math.max(1, 1 * root.boardUnit)
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: telSummaryTxt
                                objectName: "debugEclipseTelemetryPill"
                                anchors.centerIn: parent
                                unit: root.boardUnit
                                boardLine: true
                                text: root.tel.compactPill ?? ""
                                size: 12
                                color: ThemeInk.muted
                            }
                        }

                        CardLine {
                            visible: root.battery >= 0
                            Layout.alignment: Qt.AlignVCenter
                            unit: root.boardUnit
                            boardLine: true
                            text: root.battery >= 0 ? Words.percent(root.battery) : ""
                            size: 18
                            color: Kit.Tokens.text
                        }

                        CardLine {
                            visible: root.clock.shortTime.length > 0
                            Layout.alignment: Qt.AlignVCenter
                            unit: root.boardUnit
                            boardLine: true
                            text: root.clock.shortTime
                            size: 18
                            weight: Font.DemiBold
                            color: Kit.Tokens.text
                        }
                    }
                }

                // 3-Column Workbench Stage (Left Rail 268u | Center Stage 1044u | Right Inspector 460u).
                Row {
                    id: bodyRow
                    objectName: "debugEclipseBodyRow"
                    x: root.outerPadX
                    y: root.bodyY
                    width: root.stageW
                    height: root.bodyH
                    spacing: root.paneGap

                    // Zone 0: Left Tool Rail + Pinned Live Mini-Screen.
                    Rectangle {
                        id: leftRail
                        objectName: "debugEclipseLeftRail"
                        width: root.leftRailW
                        height: root.bodyH
                        radius: 20 * root.boardUnit
                        color: ThemeInk.glass
                        border.width: Math.max(1, (root.focusZone === 0 ? 2 : 1) * root.boardUnit)
                        border.color: root.focusZone === 0 ? ThemeInk.corona : ThemeInk.hairline
                        clip: true

                        Column {
                            id: railToolsCol
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.margins: 14 * root.boardUnit
                            spacing: 6 * root.boardUnit

                            Repeater {
                                model: root.view.tools ?? []
                                delegate: Column {
                                    id: railGroupDelegate
                                    required property int index
                                    required property var modelData
                                    readonly property bool active: root.activeTool === (railGroupDelegate.modelData.id ?? "")
                                    readonly property bool supported: railGroupDelegate.modelData.supported ?? true
                                    readonly property bool showHeader: railGroupDelegate.index === 0
                                        || ((root.view.tools ?? [])[railGroupDelegate.index - 1]?.section ?? "") !== (railGroupDelegate.modelData.section ?? "")
                                    width: railToolsCol.width
                                    spacing: 4 * root.boardUnit

                                    Item {
                                        visible: railGroupDelegate.showHeader
                                        width: parent.width
                                        height: (railGroupDelegate.index === 0 ? 22 : 28) * root.boardUnit
                                        CardLine {
                                            anchors.bottom: parent.bottom
                                            anchors.left: parent.left
                                            anchors.leftMargin: 8 * root.boardUnit
                                            unit: root.boardUnit
                                            boardLine: true
                                            text: railGroupDelegate.modelData.section ?? ""
                                            size: 11
                                            weight: Font.Bold
                                            color: ThemeInk.dim
                                        }
                                    }

                                    Item {
                                        objectName: "debugEclipseTool." + (railGroupDelegate.modelData.id ?? "")
                                        width: parent.width
                                        height: 50 * root.boardUnit
                                        opacity: railGroupDelegate.supported ? 1.0 : 0.42

                                        Kit.FocusRing {
                                            visible: railGroupDelegate.active && root.focusZone === 0
                                            anchors.fill: parent
                                            radius: 12 * root.boardUnit
                                            gap: 2 * root.boardUnit
                                            thickness: 2 * root.boardUnit
                                            glowColor: ThemeInk.glowMid
                                            glowBlur: 18 * root.boardUnit
                                            glowSpread: 4 * root.boardUnit
                                            pixelScale: canvas.unit
                                        }

                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 12 * root.boardUnit
                                            color: railGroupDelegate.active
                                                ? (root.focusZone === 0 ? Kit.Tokens.accent : ThemeInk.coronaSoft)
                                                : Kit.Tokens.inputSurface
                                            border.width: railGroupDelegate.active ? Math.max(1, 1.5 * root.boardUnit) : Math.max(1, 1 * root.boardUnit)
                                            border.color: railGroupDelegate.active ? ThemeInk.corona : ThemeInk.hairline

                                            CardLine {
                                                anchors.verticalCenter: parent.verticalCenter
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.margins: 12 * root.boardUnit
                                                unit: root.boardUnit
                                                boardLine: true
                                                text: railGroupDelegate.modelData.label ?? ""
                                                size: 15
                                                weight: railGroupDelegate.active ? Font.Bold : Font.Medium
                                                color: railGroupDelegate.active && root.focusZone === 0 ? Kit.Tokens.overAccent
                                                    : (railGroupDelegate.active ? ThemeInk.corona : Kit.Tokens.textStrong)
                                                elide: Text.ElideRight
                                            }
                                        }

                                        TapHandler {
                                            onTapped: {
                                                root.debugModel.selectTool(railGroupDelegate.modelData.id ?? "")
                                                root.debugModel.focusZone = 1
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Pinned Live Game Mini-Screen at bottom of Left Rail (236u x 177u frame + caption).
                        Rectangle {
                            id: miniScreenCard
                            objectName: "debugEclipseMiniScreen"
                            anchors.bottom: parent.bottom
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottomMargin: 16 * root.boardUnit
                            width: 236 * root.boardUnit
                            height: 224 * root.boardUnit
                            radius: 14 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: Math.max(1, 1 * root.boardUnit)
                            border.color: ThemeInk.hairline
                            clip: true

                            Column {
                                anchors.fill: parent
                                anchors.margins: 8 * root.boardUnit
                                spacing: 6 * root.boardUnit

                                RowLayout {
                                    width: parent.width
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.labels.miniScreenLabel ?? ""
                                        size: 11
                                        weight: Font.Bold
                                        color: ThemeInk.dim
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.view.frameText ?? ""
                                        size: 11
                                        weight: Font.Bold
                                        color: root.paused ? ThemeInk.attention : (root.hasSession ? ThemeInk.success : ThemeInk.dim)
                                    }
                                }

                                Rectangle {
                                    width: parent.width
                                    height: 177 * root.boardUnit
                                    radius: 8 * root.boardUnit
                                    color: Kit.Tokens.voidFill
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    Image {
                                        objectName: "debugEclipseLiveFrameImg"
                                        anchors.fill: parent
                                        fillMode: Image.PreserveAspectFit
                                        smooth: false
                                        cache: false
                                        source: root.hasSession ? (root.view.liveFrameUrl ?? "") : ""
                                    }

                                    CardLine {
                                        visible: !root.hasSession
                                        anchors.centerIn: parent
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.labels.idleBadge ?? ""
                                        size: 14
                                        color: ThemeInk.dim
                                    }
                                }
                            }
                        }
                    }

                    // Zone 1: Main Visual / Interactive Center Stage.
                    Rectangle {
                        id: centerStage
                        objectName: "debugEclipseCenterStage"
                        width: root.centerStageW
                        height: root.bodyH
                        radius: 20 * root.boardUnit
                        color: ThemeInk.glass
                        border.width: Math.max(1, (root.focusZone === 1 ? 2 : 1) * root.boardUnit)
                        border.color: root.focusZone === 1 ? ThemeInk.corona : ThemeInk.hairline
                        clip: true

                        // Sub-Tab Context Bar (LT/RT switchable).
                        Rectangle {
                            id: subTabBar
                            objectName: "debugEclipseSubTabBar"
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            height: 52 * root.boardUnit
                            color: Kit.Tokens.surfaceRaised
                            border.width: Math.max(1, 1 * root.boardUnit)
                            border.color: ThemeInk.hairline

                            Row {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.leftMargin: 16 * root.boardUnit
                                spacing: 8 * root.boardUnit

                                Repeater {
                                    model: root.view.subTabs ?? []
                                    delegate: ActionPill {
                                        id: subBtn
                                        required property var modelData
                                        objectName: "debugEclipseSubTab." + (subBtn.modelData.id ?? "")
                                        text: subBtn.modelData.label ?? ""
                                        active: root.activeTab === (subBtn.modelData.id ?? "")
                                        opacity: (subBtn.modelData.supported ?? true) ? 1.0 : 0.45
                                        pillHeight: 34 * root.boardUnit
                                        onTriggered: {
                                            root.debugModel.selectTab(subBtn.modelData.id ?? "")
                                            root.debugModel.focusZone = 1
                                        }
                                    }
                                }
                            }
                        }

                        // Stage Content Area.
                        Item {
                            id: stageBody
                            anchors.top: subTabBar.bottom
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.margins: 18 * root.boardUnit
                            clip: true

                            // Honest Notice Card when panel unsupported or idle.
                            Rectangle {
                                visible: root.panelNotice.length > 0 && root.activeTab !== (root.keys.telemetry ?? "") && root.activeTab !== (root.keys.stack ?? "") && root.activeTab !== (root.keys.cli ?? "")
                                anchors.centerIn: parent
                                width: Math.min(parent.width - 40 * root.boardUnit, 560 * root.boardUnit)
                                height: noticeTxt.implicitHeight + 52 * root.boardUnit
                                radius: 18 * root.boardUnit
                                color: Kit.Tokens.inputSurface
                                border.width: Math.max(1, 1 * root.boardUnit)
                                border.color: ThemeInk.hairline

                                CardLine {
                                    id: noticeTxt
                                    anchors.centerIn: parent
                                    width: parent.width - 44 * root.boardUnit
                                    unit: root.boardUnit
                                    horizontalAlignment: Text.AlignHCenter
                                    wrapMode: Text.WordWrap
                                    text: root.panelNotice
                                    size: 18
                                    weight: Font.DemiBold
                                    color: Kit.Tokens.textStrong
                                }
                            }

                            // 1B. STACK HEALTH & FLIGHT RECORDER PANEL (Telemetry Sub-Tab).
                            ColumnLayout {
                                id: bpStackPanel
                                objectName: "debugEclipseStackHealth"
                                visible: root.activeTab === (root.keys.stack ?? "")
                                anchors.fill: parent
                                spacing: 12 * root.boardUnit

                                // Health Banner + Dump Diagnostics (X) Control.
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: bpStackBannerCol.implicitHeight + 20 * root.boardUnit
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: (root.stackHealth.isStall ?? false) ? ThemeInk.error : ((root.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.hairline)

                                    ColumnLayout {
                                        id: bpStackBannerCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.margins: 10 * root.boardUnit
                                        spacing: 6 * root.boardUnit

                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10 * root.boardUnit

                                            Rectangle {
                                                Layout.preferredHeight: 28 * root.boardUnit
                                                Layout.preferredWidth: bpStackHealthBadgeTxt.implicitWidth + 18 * root.boardUnit
                                                radius: height / 2
                                                color: (root.stackHealth.isStall ?? false) ? ThemeInk.errorFill : ((root.stackHealth.isWait ?? false) ? ThemeInk.attentionFill : ThemeInk.successFill)
                                                border.width: Math.max(1, 1 * root.boardUnit)
                                                border.color: (root.stackHealth.isStall ?? false) ? ThemeInk.error : ((root.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)

                                                Text {
                                                    id: bpStackHealthBadgeTxt
                                                    anchors.centerIn: parent
                                                    text: root.stackHealth.health ?? ""
                                                    color: (root.stackHealth.isStall ?? false) ? ThemeInk.error : ((root.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(11, Math.round(13 * root.boardUnit))
                                                    font.weight: Font.Bold
                                                }
                                            }

                                            Text {
                                                Layout.fillWidth: true
                                                elide: Text.ElideRight
                                                text: root.stackHealth.summaryLine ?? ""
                                                color: Kit.Tokens.textStrong
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(11, Math.round(13 * root.boardUnit))
                                            }

                                            ActionPill {
                                                objectName: "debugEclipseStackDumpBtn"
                                                text: root.labels.stackDumpPadBtn ?? ""
                                                primary: true
                                                pillHeight: 30 * root.boardUnit
                                                fontSize: 12
                                                onTriggered: root.debugModel.dumpStackDiagnostics()
                                            }

                                            ActionPill {
                                                objectName: "debugEclipseStackRefreshBtn"
                                                text: root.labels.refreshBtn ?? ""
                                                pillHeight: 30 * root.boardUnit
                                                fontSize: 12
                                                onTriggered: root.debugModel.refresh()
                                            }
                                        }

                                        Text {
                                            visible: (root.stackHealth.stallDetail ?? "").length > 0
                                            Layout.fillWidth: true
                                            elide: Text.ElideRight
                                            text: root.stackHealth.stallDetail ?? ""
                                            color: ThemeInk.error
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                        }

                                        Text {
                                            objectName: "debugEclipseStackDumpPath"
                                            visible: (root.stackHealth.dumpBanner ?? "").length > 0
                                            Layout.fillWidth: true
                                            elide: Text.ElideRight
                                            text: root.stackHealth.dumpBanner ?? ""
                                            color: ThemeInk.success
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                        }
                                    }
                                }

                                // 3-Column Subsystem Summary Strip (Crystal Gate / Picture Feed / Audio & UI).
                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 10 * root.boardUnit

                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 82 * root.boardUnit
                                        radius: 12 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline
                                        clip: true

                                        ColumnLayout {
                                            anchors.fill: parent
                                            anchors.margins: 10 * root.boardUnit
                                            spacing: 3 * root.boardUnit
                                            RowLayout {
                                                Layout.fillWidth: true
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.stackCrystalHeading ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.corona }
                                                Item { Layout.fillWidth: true }
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.stackHealth.crystalGate?.ownerText ?? ""; size: 11; weight: Font.Bold; color: Kit.Tokens.textStrong }
                                            }
                                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.crystalGate?.line1 ?? ""; color: Kit.Tokens.text; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit)) }
                                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.crystalGate?.line2 ?? ""; color: ThemeInk.muted; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit)) }
                                        }
                                    }

                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 82 * root.boardUnit
                                        radius: 12 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline
                                        clip: true

                                        ColumnLayout {
                                            anchors.fill: parent
                                            anchors.margins: 10 * root.boardUnit
                                            spacing: 3 * root.boardUnit
                                            RowLayout {
                                                Layout.fillWidth: true
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.stackFeedHeading ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.corona }
                                                Item { Layout.fillWidth: true }
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.stackHealth.pictureFeed?.builderPhase ?? ""; size: 11; weight: Font.Bold; color: ThemeInk.success }
                                            }
                                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.pictureFeed?.line1 ?? ""; color: Kit.Tokens.text; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit)) }
                                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.pictureFeed?.line2 ?? ""; color: ThemeInk.muted; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit)) }
                                        }
                                    }

                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 82 * root.boardUnit
                                        radius: 12 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline
                                        clip: true

                                        ColumnLayout {
                                            anchors.fill: parent
                                            anchors.margins: 10 * root.boardUnit
                                            spacing: 3 * root.boardUnit
                                            RowLayout {
                                                Layout.fillWidth: true
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.stackAudioUiHeading ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.corona }
                                                Item { Layout.fillWidth: true }
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.stackHealth.audioUi?.screenText ?? ""; size: 11; weight: Font.Bold; color: Kit.Tokens.textStrong }
                                            }
                                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.audioUi?.line1 ?? ""; color: Kit.Tokens.text; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit)) }
                                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.audioUi?.line2 ?? ""; color: ThemeInk.muted; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit)) }
                                        }
                                    }
                                }

                                // 2-Column Live Threads + Flight Recorder Ring Split.
                                RowLayout {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    spacing: 12 * root.boardUnit

                                    // Named OS Threads Table.
                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        Layout.preferredWidth: 12
                                        radius: 14 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: (root.stackHealth.pane ?? 0) === 0 ? ThemeInk.corona : ThemeInk.hairline
                                        clip: true

                                        ColumnLayout {
                                            anchors.fill: parent
                                            anchors.margins: 12 * root.boardUnit
                                            spacing: 8 * root.boardUnit

                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.stackHealth.threadsTitle ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }

                                            Text {
                                                visible: stackThreadsList.count === 0
                                                Layout.fillWidth: true
                                                wrapMode: Text.WordWrap
                                                text: root.labels.stackThreadsEmpty ?? ""
                                                color: ThemeInk.muted
                                                font.family: Kit.Tokens.faceInterface
                                                font.pixelSize: Math.max(11, Math.round(13 * root.boardUnit))
                                            }

                                            ListView {
                                                id: stackThreadsList
                                                objectName: "debugEclipseStackThreadsList"
                                                Layout.fillWidth: true
                                                Layout.fillHeight: true
                                                clip: true
                                                spacing: 4 * root.boardUnit
                                                model: stackThreadsModel
                                                delegate: Rectangle {
                                                    id: stackThrRow
                                                    required property int index
                                                    required property var item
                                                    readonly property bool sel: stackThrRow.item.selected ?? false
                                                    width: stackThreadsList.width
                                                    height: 34 * root.boardUnit
                                                    radius: 8 * root.boardUnit
                                                    color: stackThrRow.sel ? Qt.alpha(ThemeInk.corona, 0.20) : Kit.Tokens.surfaceRaised
                                                    border.width: stackThrRow.sel ? Math.max(1, 1 * root.boardUnit) : 0
                                                    border.color: ThemeInk.corona

                                                    RowLayout {
                                                        anchors.fill: parent
                                                        anchors.leftMargin: 8 * root.boardUnit
                                                        anchors.rightMargin: 8 * root.boardUnit
                                                        spacing: 6 * root.boardUnit

                                                        Rectangle {
                                                            Layout.preferredHeight: 20 * root.boardUnit
                                                            Layout.preferredWidth: 46 * root.boardUnit
                                                            radius: height / 2
                                                            color: (stackThrRow.item.isStall ?? false) ? ThemeInk.errorFill : ((stackThrRow.item.isWait ?? false) ? ThemeInk.attentionFill : ThemeInk.successFill)
                                                            Text {
                                                                anchors.centerIn: parent
                                                                text: stackThrRow.item.badge ?? ""
                                                                color: (stackThrRow.item.isStall ?? false) ? ThemeInk.error : ((stackThrRow.item.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                                                                font.family: Kit.Tokens.faceCode
                                                                font.pixelSize: Math.max(9, Math.round(10 * root.boardUnit))
                                                                font.weight: Font.Bold
                                                            }
                                                        }

                                                        Text {
                                                            Layout.fillWidth: true
                                                            elide: Text.ElideRight
                                                            text: stackThrRow.item.name ?? ""
                                                            color: Kit.Tokens.textStrong
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                            font.weight: Font.DemiBold
                                                        }

                                                        Text {
                                                            Layout.preferredWidth: 100 * root.boardUnit
                                                            elide: Text.ElideRight
                                                            text: stackThrRow.item.phase ?? ""
                                                            color: ThemeInk.corona
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit))
                                                        }

                                                        Text {
                                                            Layout.preferredWidth: 64 * root.boardUnit
                                                            horizontalAlignment: Text.AlignRight
                                                            elide: Text.ElideRight
                                                            text: stackThrRow.item.ageText ?? ""
                                                            color: ThemeInk.muted
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit))
                                                        }
                                                    }

                                                    TapHandler {
                                                        onTapped: {
                                                            root.debugModel.selectStackThread(stackThrRow.index)
                                                            root.debugModel.focusZone = 1
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Flight Recorder Ring Table.
                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        Layout.preferredWidth: 10
                                        radius: 14 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: (root.stackHealth.pane ?? 0) === 1 ? ThemeInk.corona : ThemeInk.hairline
                                        clip: true

                                        ColumnLayout {
                                            anchors.fill: parent
                                            anchors.margins: 12 * root.boardUnit
                                            spacing: 8 * root.boardUnit

                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.stackHealth.eventsTitle ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }

                                            Text {
                                                visible: stackEventsList.count === 0
                                                Layout.fillWidth: true
                                                wrapMode: Text.WordWrap
                                                text: root.labels.stackEventsEmpty ?? ""
                                                color: ThemeInk.muted
                                                font.family: Kit.Tokens.faceInterface
                                                font.pixelSize: Math.max(11, Math.round(13 * root.boardUnit))
                                            }

                                            ListView {
                                                id: stackEventsList
                                                objectName: "debugEclipseStackEventsList"
                                                Layout.fillWidth: true
                                                Layout.fillHeight: true
                                                clip: true
                                                spacing: 4 * root.boardUnit
                                                model: stackEventsModel
                                                delegate: Rectangle {
                                                    id: stackEvRow
                                                    required property int index
                                                    required property var item
                                                    readonly property bool sel: stackEvRow.item.selected ?? false
                                                    width: stackEventsList.width
                                                    height: 30 * root.boardUnit
                                                    radius: 6 * root.boardUnit
                                                    color: stackEvRow.sel ? Qt.alpha(ThemeInk.corona, 0.20) : Kit.Tokens.surfaceRaised
                                                    border.width: stackEvRow.sel ? Math.max(1, 1 * root.boardUnit) : 0
                                                    border.color: ThemeInk.corona

                                                    RowLayout {
                                                        anchors.fill: parent
                                                        anchors.leftMargin: 8 * root.boardUnit
                                                        anchors.rightMargin: 8 * root.boardUnit
                                                        spacing: 6 * root.boardUnit

                                                        Text {
                                                            Layout.preferredWidth: 44 * root.boardUnit
                                                            elide: Text.ElideRight
                                                            text: stackEvRow.item.seqText ?? ""
                                                            color: ThemeInk.dim
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(9, Math.round(11 * root.boardUnit))
                                                        }

                                                        Text {
                                                            Layout.preferredWidth: 80 * root.boardUnit
                                                            elide: Text.ElideRight
                                                            text: stackEvRow.item.deltaText ?? ""
                                                            color: ThemeInk.corona
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(9, Math.round(11 * root.boardUnit))
                                                        }

                                                        Text {
                                                            Layout.preferredWidth: 72 * root.boardUnit
                                                            elide: Text.ElideRight
                                                            text: stackEvRow.item.sub ?? ""
                                                            color: (stackEvRow.item.isError ?? false) ? ThemeInk.error : ((stackEvRow.item.isWarn ?? false) ? ThemeInk.attention : ThemeInk.muted)
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(9, Math.round(11 * root.boardUnit))
                                                            font.weight: Font.DemiBold
                                                        }

                                                        Text {
                                                            Layout.fillWidth: true
                                                            elide: Text.ElideRight
                                                            text: stackEvRow.item.msg ?? ""
                                                            color: Kit.Tokens.text
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(9, Math.round(11 * root.boardUnit))
                                                        }
                                                    }

                                                    TapHandler {
                                                        onTapped: {
                                                            root.debugModel.selectStackEvent(stackEvRow.index)
                                                            root.debugModel.focusZone = 1
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 1. TELEMETRY PANEL (Host + Process + Core Frame Phases).
                            Flickable {
                                id: bpTelFlick
                                objectName: "debugEclipseTelemetry"
                                visible: root.activeTab === (root.keys.telemetry ?? "")
                                anchors.fill: parent
                                contentHeight: telCol.implicitHeight
                                clip: true

                                Column {
                                    id: telCol
                                    width: bpTelFlick.width
                                    spacing: 16 * root.boardUnit

                                    Row {
                                        width: parent.width
                                        spacing: 16 * root.boardUnit

                                        // Host Hardware Card
                                        Rectangle {
                                            width: (parent.width - 16 * root.boardUnit) / 2
                                            height: Math.max(hostCardCol.implicitHeight, procCardCol.implicitHeight) + 36 * root.boardUnit
                                            radius: 16 * root.boardUnit
                                            color: Kit.Tokens.inputSurface
                                            border.width: Math.max(1, 1 * root.boardUnit)
                                            border.color: ThemeInk.hairline

                                            Column {
                                                id: hostCardCol
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.top: parent.top
                                                anchors.margins: 18 * root.boardUnit
                                                spacing: 10 * root.boardUnit

                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.telLabels.hostHeading ?? ""; size: 18; weight: Font.Bold; color: ThemeInk.corona }
                                                CardLine { width: parent.width; elide: Text.ElideRight; unit: root.boardUnit; boardLine: true; text: root.hostTel.cpuModel ?? ""; size: 15; weight: Font.DemiBold; color: Kit.Tokens.textStrong }
                                                RowLayout {
                                                    width: parent.width
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.hostTel.topology ?? ""; size: 13; color: ThemeInk.muted }
                                                    Item { Layout.fillWidth: true }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.hostTel.cpuPctText ?? ""; size: 14; weight: Font.Bold; color: Kit.Tokens.textStrong }
                                                }
                                                Rectangle {
                                                    width: parent.width
                                                    height: 8 * root.boardUnit
                                                    radius: 4 * root.boardUnit
                                                    color: ThemeInk.track
                                                    Rectangle {
                                                        width: parent.width * (root.hostTel.cpuRatio ?? 0)
                                                        height: parent.height
                                                        radius: parent.radius
                                                        color: Kit.Tokens.accent
                                                    }
                                                }
                                                RowLayout {
                                                    width: parent.width
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.telLabels.memLabel ?? ""; size: 13; color: ThemeInk.muted }
                                                    Item { Layout.fillWidth: true }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.hostTel.memText ?? ""; size: 13; color: Kit.Tokens.textStrong }
                                                }
                                                Rectangle {
                                                    width: parent.width
                                                    height: 8 * root.boardUnit
                                                    radius: 4 * root.boardUnit
                                                    color: ThemeInk.track
                                                    Rectangle {
                                                        width: parent.width * (root.hostTel.memRatio ?? 0)
                                                        height: parent.height
                                                        radius: parent.radius
                                                        color: ThemeInk.corona
                                                    }
                                                }
                                                CardLine { width: parent.width; elide: Text.ElideRight; unit: root.boardUnit; boardLine: true; text: root.hostTel.gpuName ?? ""; size: 13; color: Kit.Tokens.text }
                                                RowLayout {
                                                    width: parent.width
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.hostTel.gpuBusyText ?? ""; size: 13; color: ThemeInk.muted }
                                                    Item { Layout.fillWidth: true }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.hostTel.gpuVramText ?? ""; size: 13; color: Kit.Tokens.text }
                                                }
                                                RowLayout {
                                                    width: parent.width
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.hostTel.clockText ?? ""; size: 12; color: ThemeInk.dim }
                                                    Item { Layout.fillWidth: true }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.hostTel.gpuTempText ?? ""; size: 12; color: ThemeInk.dim }
                                                }
                                            }
                                        }

                                        // Process Card
                                        Rectangle {
                                            width: (parent.width - 16 * root.boardUnit) / 2
                                            height: Math.max(hostCardCol.implicitHeight, procCardCol.implicitHeight) + 36 * root.boardUnit
                                            radius: 16 * root.boardUnit
                                            color: Kit.Tokens.inputSurface
                                            border.width: Math.max(1, 1 * root.boardUnit)
                                            border.color: ThemeInk.hairline

                                            Column {
                                                id: procCardCol
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.top: parent.top
                                                anchors.margins: 18 * root.boardUnit
                                                spacing: 10 * root.boardUnit

                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.telLabels.processHeading ?? ""; size: 18; weight: Font.Bold; color: ThemeInk.corona }
                                                RowLayout {
                                                    width: parent.width
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.telLabels.procCpuLabel ?? ""; size: 13; color: ThemeInk.muted }
                                                    Item { Layout.fillWidth: true }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.procTel.cpuHostText ?? ""; size: 13; color: Kit.Tokens.text }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.procTel.cpuOneCoreText ?? ""; size: 14; weight: Font.Bold; color: Kit.Tokens.textStrong }
                                                }
                                                Rectangle {
                                                    width: parent.width
                                                    height: 8 * root.boardUnit
                                                    radius: 4 * root.boardUnit
                                                    color: ThemeInk.track
                                                    Rectangle {
                                                        width: parent.width * (root.procTel.cpuOneCoreRatio ?? 0)
                                                        height: parent.height
                                                        radius: parent.radius
                                                        color: Kit.Tokens.accent
                                                    }
                                                }
                                                RowLayout {
                                                    width: parent.width
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.telLabels.procMemLabel ?? ""; size: 13; color: ThemeInk.muted }
                                                    Item { Layout.fillWidth: true }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.procTel.rssText ?? ""; size: 13; weight: Font.Bold; color: Kit.Tokens.textStrong }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.procTel.pssText ?? ""; size: 12; color: ThemeInk.dim }
                                                }
                                                RowLayout {
                                                    width: parent.width
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.telLabels.procGpuLabel ?? ""; size: 13; color: ThemeInk.muted }
                                                    Item { Layout.fillWidth: true }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.procTel.gpuVramText ?? ""; size: 13; color: Kit.Tokens.text }
                                                }
                                                RowLayout {
                                                    width: parent.width
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.telLabels.writableTotalLabel ?? ""; size: 13; color: ThemeInk.muted }
                                                    Item { Layout.fillWidth: true }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.procTel.writableTotalText ?? ""; size: 13; color: Kit.Tokens.text }
                                                }
                                                RowLayout {
                                                    width: parent.width
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.telLabels.gamesRefLabel ?? ""; size: 12; color: ThemeInk.dim }
                                                    Item { Layout.fillWidth: true }
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.procTel.gamesRefText ?? ""; size: 12; color: ThemeInk.dim }
                                                }
                                            }
                                        }
                                    }

                                    // Core Frame Phases Card (strict v1.6 TELEMETRY_PHASES breakdown or clean empty state).
                                    Rectangle {
                                        visible: root.hasSession
                                        width: parent.width
                                        height: phasesCol.implicitHeight + 32 * root.boardUnit
                                        radius: 16 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline

                                        Column {
                                            id: phasesCol
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.top: parent.top
                                            anchors.margins: 16 * root.boardUnit
                                            spacing: 8 * root.boardUnit

                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.corePhasesHeading ?? ""; size: 16; weight: Font.Bold; color: ThemeInk.corona }
                                            CardLine {
                                                visible: (root.view.corePhases ?? []).length === 0
                                                width: phasesCol.width
                                                unit: root.boardUnit
                                                boardLine: true
                                                text: root.labels.corePhasesEmpty ?? ""
                                                size: 13
                                                color: ThemeInk.muted
                                            }
                                            Repeater {
                                                model: root.view.corePhases ?? []
                                                delegate: RowLayout {
                                                    id: phRow
                                                    required property var modelData
                                                    width: phasesCol.width
                                                    spacing: 12 * root.boardUnit
                                                    CardLine { Layout.preferredWidth: 180 * root.boardUnit; elide: Text.ElideRight; unit: root.boardUnit; boardLine: true; text: phRow.modelData.name ?? ""; size: 13; color: Kit.Tokens.textStrong }
                                                    Rectangle {
                                                        Layout.fillWidth: true
                                                        Layout.preferredHeight: 8 * root.boardUnit
                                                        radius: 4 * root.boardUnit
                                                        color: ThemeInk.track
                                                        Rectangle {
                                                            width: parent.width * (phRow.modelData.ratio ?? 0)
                                                            height: parent.height
                                                            radius: parent.radius
                                                            color: Kit.Tokens.accent
                                                        }
                                                    }
                                                    CardLine { Layout.preferredWidth: 136 * root.boardUnit; horizontalAlignment: Text.AlignRight; unit: root.boardUnit; boardLine: true; text: phRow.modelData.percentText ?? ""; size: 13; color: ThemeInk.corona }
                                                }
                                            }
                                        }
                                    }

                                    // Core Counters Card (v1.6 TELEMETRY_COUNTERS tiles when exposed by core).
                                    Rectangle {
                                        visible: (root.view.coreCounters ?? []).length > 0
                                        width: parent.width
                                        height: countersCol.implicitHeight + 32 * root.boardUnit
                                        radius: 16 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline

                                        Column {
                                            id: countersCol
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.top: parent.top
                                            anchors.margins: 16 * root.boardUnit
                                            spacing: 10 * root.boardUnit

                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.coreCountersHeading ?? ""; size: 16; weight: Font.Bold; color: ThemeInk.corona }
                                            Flow {
                                                width: countersCol.width
                                                spacing: 10 * root.boardUnit
                                                Repeater {
                                                    model: root.view.coreCounters ?? []
                                                    delegate: Rectangle {
                                                        id: ctrTile
                                                        required property var modelData
                                                        width: 196 * root.boardUnit
                                                        height: 56 * root.boardUnit
                                                        radius: 10 * root.boardUnit
                                                        color: Kit.Tokens.surfaceRaised
                                                        border.width: Math.max(1, 1 * root.boardUnit)
                                                        border.color: ThemeInk.hairline
                                                        Column {
                                                            anchors.fill: parent
                                                            anchors.margins: 8 * root.boardUnit
                                                            spacing: 2 * root.boardUnit
                                                            CardLine { width: parent.width; elide: Text.ElideRight; unit: root.boardUnit; boardLine: true; text: ctrTile.modelData.label ?? ""; size: 11; color: ThemeInk.muted }
                                                            CardLine { width: parent.width; elide: Text.ElideRight; unit: root.boardUnit; boardLine: true; text: ctrTile.modelData.valueText ?? ""; size: 15; weight: Font.Bold; color: Kit.Tokens.textStrong }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 2. DIANASH CONSOLE PANEL (Auto-scroll + clear on submit + EclipseKeyboard).
                            ColumnLayout {
                                objectName: "debugEclipseCli"
                                visible: root.activeTab === (root.keys.cli ?? "")
                                anchors.fill: parent
                                spacing: 12 * root.boardUnit

                                ListView {
                                    id: cliHistoryList
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    clip: true
                                    spacing: 8 * root.boardUnit
                                    model: cliModel
                                    onCountChanged: cliHistoryList.positionViewAtEnd()
                                    delegate: Rectangle {
                                        id: cliEntryRow
                                        required property var item
                                        width: cliHistoryList.width
                                        height: cliEntryCol.implicitHeight + 18 * root.boardUnit
                                        radius: 10 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: (cliEntryRow.item.ok ?? true) ? ThemeInk.hairline : ThemeInk.error

                                        Column {
                                            id: cliEntryCol
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.top: parent.top
                                            anchors.margins: 10 * root.boardUnit
                                            spacing: 4 * root.boardUnit

                                            Text {
                                                width: parent.width
                                                text: cliEntryRow.item.command ?? ""
                                                color: ThemeInk.corona
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(11, Math.round(14 * root.boardUnit))
                                                font.weight: Font.Bold
                                                wrapMode: Text.WrapAnywhere
                                            }
                                            Text {
                                                width: parent.width
                                                text: cliEntryRow.item.output ?? ""
                                                color: (cliEntryRow.item.ok ?? true) ? Kit.Tokens.text : ThemeInk.error
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                wrapMode: Text.WrapAnywhere
                                            }
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 10 * root.boardUnit

                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 46 * root.boardUnit
                                        radius: 12 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.coronaSoft
                                        clip: true

                                        Text {
                                            anchors.verticalCenter: parent.verticalCenter
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.margins: 14 * root.boardUnit
                                            text: root.debugModel.cliDraft.length > 0 ? root.debugModel.cliDraft : (root.labels.cliPlaceholder ?? "")
                                            color: root.debugModel.cliDraft.length > 0 ? Kit.Tokens.textStrong : ThemeInk.dim
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: Math.max(11, Math.round(14 * root.boardUnit))
                                            elide: Text.ElideRight
                                        }
                                        TapHandler {
                                            onTapped: root.debugModel.cliTyping = true
                                        }
                                    }

                                    ActionPill {
                                        text: root.labels.keyboardBtn ?? ""
                                        onTriggered: root.debugModel.cliTyping = true
                                    }

                                    ActionPill {
                                        text: root.labels.cliRunBtn ?? ""
                                        primary: true
                                        onTriggered: root.debugModel.runCli(root.debugModel.cliDraft)
                                    }
                                }
                            }

                            // 3. CPU & DISASSEMBLY PANEL.
                            ColumnLayout {
                                objectName: "debugEclipseCpu"
                                visible: root.activeTab === (root.keys.cpu ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 8 * root.boardUnit

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 8 * root.boardUnit

                                    Repeater {
                                        model: root.view.processors ?? []
                                        delegate: ActionPill {
                                            id: cpuChip
                                            required property var modelData
                                            text: cpuChip.modelData.name ?? ""
                                            active: (root.view.selectedCpu ?? 0) === (cpuChip.modelData.index ?? 0)
                                            onTriggered: root.debugModel.selectCpu(cpuChip.modelData.index ?? 0)
                                        }
                                    }

                                    ActionPill {
                                        text: root.labels.goPcBtn ?? ""
                                        onTriggered: root.debugModel.goToPc()
                                    }

                                    ActionPill {
                                        text: root.labels.seekBtn ?? ""
                                        onTriggered: root.debugModel.openHexPad(root.keys.disasmSeek ?? "", root.view.pcHex ?? "")
                                    }

                                    ActionPill {
                                        text: root.labels.toggleBpBtn ?? ""
                                        onTriggered: root.debugModel.openHexPad(root.keys.bpAdd ?? "", root.view.pcHex ?? "")
                                    }

                                    ActionPill {
                                        objectName: "debugEclipseDisasmModeBtn"
                                        text: root.view.disasmHintLabel ?? ""
                                        active: (root.view.disasmHints ?? []).length > 1
                                        onTriggered: root.debugModel.cycleDisasmHint()
                                    }

                                    Rectangle {
                                        visible: root.view.coverage?.available ?? false
                                        height: 34 * root.boardUnit
                                        width: covBadgeTxt.width + 20 * root.boardUnit
                                        radius: 17 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline
                                        CardLine {
                                            id: covBadgeTxt
                                            anchors.centerIn: parent
                                            unit: root.boardUnit
                                            boardLine: true
                                            text: root.view.coverage?.percentText ?? ""
                                            size: 12
                                            color: ThemeInk.corona
                                        }
                                    }
                                }

                                // CDL Summary & Controls Strip (shown when core exposes DEBUG_CDL)
                                Flow {
                                    objectName: "debugEclipseCdlStrip"
                                    visible: root.view.cdl?.supported ?? false
                                    Layout.fillWidth: true
                                    spacing: 6 * root.boardUnit

                                    Rectangle {
                                        visible: (root.view.cdl?.coverageText ?? "").length > 0
                                        height: 30 * root.boardUnit
                                        width: Math.min(360 * root.boardUnit, cdlCovTxt.width + 18 * root.boardUnit)
                                        radius: 15 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: (root.view.cdl?.armed ?? false) ? ThemeInk.success : ThemeInk.hairline
                                        clip: true
                                        CardLine {
                                            id: cdlCovTxt
                                            anchors.centerIn: parent
                                            unit: root.boardUnit
                                            boardLine: true
                                            text: root.view.cdl?.coverageText ?? ""
                                            size: 12
                                            color: (root.view.cdl?.armed ?? false) ? ThemeInk.success : ThemeInk.corona
                                        }
                                    }
                                    ActionPill {
                                        text: (root.view.cdl?.armed ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? "")
                                        active: root.view.cdl?.armed ?? false
                                        pillHeight: 30 * root.boardUnit
                                        fontSize: 12
                                        onTriggered: root.debugModel.cdlToggleArm()
                                    }
                                    ActionPill {
                                        text: root.labels.clearBtn ?? ""
                                        pillHeight: 30 * root.boardUnit
                                        fontSize: 12
                                        onTriggered: root.debugModel.cdlClear()
                                    }
                                    ActionPill {
                                        text: root.labels.cdlSaveBtn ?? ""
                                        pillHeight: 30 * root.boardUnit
                                        fontSize: 12
                                        onTriggered: root.debugModel.cdlSave()
                                    }
                                    ActionPill {
                                        text: root.labels.cdlLoadBtn ?? ""
                                        pillHeight: 30 * root.boardUnit
                                        fontSize: 12
                                        onTriggered: root.debugModel.cdlLoad()
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    spacing: 14 * root.boardUnit

                                    // Disassembly List (scroll-retaining EclipseListModel + CDL gutter badges)
                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        Layout.preferredWidth: 62
                                        radius: 14 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline
                                        clip: true

                                        ListView {
                                            id: disasmList
                                            anchors.fill: parent
                                            anchors.margins: 8 * root.boardUnit
                                            clip: true
                                            spacing: 3 * root.boardUnit
                                            model: disasmModel
                                            delegate: Rectangle {
                                                id: disRow
                                                required property int index
                                                required property var item
                                                readonly property bool selected: (root.view.disasmCursor ?? 0) === disRow.index
                                                readonly property bool isPc: disRow.item.isPc ?? false
                                                readonly property bool hasBp: disRow.item.hasBp ?? false
                                                readonly property string cdlBadge: disRow.item.cdlBadge ?? ""
                                                width: disasmList.width
                                                height: 30 * root.boardUnit
                                                radius: 6 * root.boardUnit
                                                color: disRow.selected ? Qt.alpha(ThemeInk.corona, 0.20)
                                                    : (disRow.isPc ? ThemeInk.attentionFill : "transparent")
                                                border.width: disRow.selected ? Math.max(1, 1 * root.boardUnit) : 0
                                                border.color: ThemeInk.corona

                                                Row {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    anchors.left: parent.left
                                                    anchors.right: parent.right
                                                    anchors.margins: 8 * root.boardUnit
                                                    spacing: 6 * root.boardUnit

                                                    Text {
                                                        width: 14 * root.boardUnit
                                                        text: disRow.hasBp ? (root.labels.bpGutterMark ?? "") : (disRow.isPc ? (root.labels.pcGutterMark ?? "") : "")
                                                        color: disRow.hasBp ? ThemeInk.error : ThemeInk.attention
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                    }
                                                    Text {
                                                        visible: disRow.cdlBadge.length > 0
                                                        width: 54 * root.boardUnit
                                                        text: disRow.cdlBadge
                                                        color: (disRow.item.cdlColor ?? "").length > 0 ? disRow.item.cdlColor : ThemeInk.dim
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(9, Math.round(11 * root.boardUnit))
                                                        font.weight: Font.Bold
                                                    }
                                                    Text {
                                                        width: 82 * root.boardUnit
                                                        text: disRow.item.addrHex ?? ""
                                                        color: disRow.isPc ? ThemeInk.attention : ThemeInk.corona
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                        font.weight: Font.Bold
                                                    }
                                                    Text {
                                                        width: 84 * root.boardUnit
                                                        text: disRow.item.bytesHex ?? ""
                                                        color: ThemeInk.dim
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                        elide: Text.ElideRight
                                                    }
                                                    Text {
                                                        width: 64 * root.boardUnit
                                                        text: disRow.item.mnemonic ?? ""
                                                        color: Kit.Tokens.textStrong
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                        font.weight: Font.Bold
                                                    }
                                                    Text {
                                                        width: Math.max(40, parent.width - (disRow.cdlBadge.length > 0 ? 330 : 270) * root.boardUnit)
                                                        text: disRow.item.operands ?? ""
                                                        color: Kit.Tokens.text
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                        elide: Text.ElideRight
                                                    }
                                                }
                                                TapHandler {
                                                    onTapped: {
                                                        root.debugModel.selectDisasmRow(disRow.index)
                                                        root.debugModel.focusZone = 1
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Right split: Registers (with inline HexPad write) + Call Stack
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        Layout.preferredWidth: 38
                                        spacing: 10 * root.boardUnit

                                        Rectangle {
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            Layout.preferredHeight: 58
                                            radius: 14 * root.boardUnit
                                            color: Kit.Tokens.inputSurface
                                            border.width: Math.max(1, 1 * root.boardUnit)
                                            border.color: ThemeInk.hairline
                                            clip: true

                                            ColumnLayout {
                                                anchors.fill: parent
                                                anchors.margins: 10 * root.boardUnit
                                                spacing: 6 * root.boardUnit

                                                RowLayout {
                                                    Layout.fillWidth: true
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.regsHeading ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }
                                                    Item { Layout.fillWidth: true }
                                                    ActionPill {
                                                        objectName: "debugEclipseEditRegBtn"
                                                        visible: (root.view.writableRegisters ?? false) && regsModel.count > 0
                                                        text: root.labels.editRegBtn ?? ""
                                                        pillHeight: 24 * root.boardUnit
                                                        fontSize: 11
                                                        onTriggered: root.debugModel.openRegisterWrite(root.view.regCursor ?? 0)
                                                    }
                                                }
                                                ListView {
                                                    id: regsList
                                                    Layout.fillWidth: true
                                                    Layout.fillHeight: true
                                                    clip: true
                                                    spacing: 3 * root.boardUnit
                                                    model: regsModel
                                                    delegate: Rectangle {
                                                        id: regRow
                                                        required property int index
                                                        required property var item
                                                        readonly property bool selected: (root.view.regCursor ?? 0) === regRow.index
                                                        readonly property bool regFocused: root.focusZone === 1 && (root.view.cpuSubPane ?? 0) === 1 && regRow.selected
                                                        width: regsList.width
                                                        height: 26 * root.boardUnit
                                                        radius: 6 * root.boardUnit
                                                        color: regRow.selected ? Qt.alpha(ThemeInk.corona, 0.16) : "transparent"
                                                        border.width: regRow.regFocused ? Math.max(1, 1.5 * root.boardUnit) : 0
                                                        border.color: ThemeInk.corona
                                                        RowLayout {
                                                            anchors.fill: parent
                                                            anchors.leftMargin: 6 * root.boardUnit
                                                            anchors.rightMargin: 6 * root.boardUnit
                                                            Text {
                                                                text: regRow.item.name ?? ""
                                                                color: regRow.selected ? ThemeInk.corona : ThemeInk.muted
                                                                font.family: Kit.Tokens.faceCode
                                                                font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                                font.weight: Font.Bold
                                                            }
                                                            Item { Layout.fillWidth: true }
                                                            Text {
                                                                text: regRow.item.valueHex ?? ""
                                                                color: Kit.Tokens.textStrong
                                                                font.family: Kit.Tokens.faceCode
                                                                font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                            }
                                                        }
                                                        TapHandler {
                                                            onTapped: root.debugModel.selectRegister(regRow.index)
                                                            onDoubleTapped: root.debugModel.openRegisterWrite(regRow.index)
                                                        }
                                                    }
                                                }
                                                // Gated strictly on writable_registers (hidden on read-only cores)
                                                RowLayout {
                                                    objectName: "debugEclipseSetRegRow"
                                                    visible: root.view.writableRegisters ?? false
                                                    Layout.fillWidth: true
                                                    spacing: 6 * root.boardUnit
                                                    TextField {
                                                        id: bpRegNameInput
                                                        objectName: "debugEclipseRegNameInput"
                                                        Layout.preferredWidth: 74 * root.boardUnit
                                                        placeholderText: root.labels.regNamePlaceholder ?? ""
                                                    }
                                                    TextField {
                                                        id: bpRegValInput
                                                        objectName: "debugEclipseRegValInput"
                                                        Layout.fillWidth: true
                                                        placeholderText: root.labels.regValPlaceholder ?? ""
                                                    }
                                                    ActionPill {
                                                        text: root.labels.setRegBtn ?? ""
                                                        onTriggered: root.debugModel.setRegister(bpRegNameInput.text, bpRegValInput.text)
                                                    }
                                                }
                                            }
                                        }

                                        Rectangle {
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            Layout.preferredHeight: 42
                                            radius: 14 * root.boardUnit
                                            color: Kit.Tokens.inputSurface
                                            border.width: Math.max(1, 1 * root.boardUnit)
                                            border.color: ThemeInk.hairline
                                            clip: true

                                            ColumnLayout {
                                                anchors.fill: parent
                                                anchors.margins: 10 * root.boardUnit
                                                spacing: 6 * root.boardUnit

                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.stackHeading ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }
                                                ListView {
                                                    id: stackList
                                                    Layout.fillWidth: true
                                                    Layout.fillHeight: true
                                                    clip: true
                                                    spacing: 3 * root.boardUnit
                                                    model: stackModel
                                                    delegate: Rectangle {
                                                        id: stackRow
                                                        required property var item
                                                        width: stackList.width
                                                        height: 26 * root.boardUnit
                                                        radius: 6 * root.boardUnit
                                                        color: "transparent"
                                                        Text {
                                                            anchors.verticalCenter: parent.verticalCenter
                                                            anchors.left: parent.left
                                                            anchors.right: parent.right
                                                            text: stackRow.item.summary ?? ""
                                                            color: Kit.Tokens.text
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                            elide: Text.ElideRight
                                                        }
                                                        TapHandler {
                                                            onTapped: root.debugModel.seekMemory(stackRow.item.addrHex ?? "")
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 4. BREAKPOINTS & WATCHES PANEL.
                            ColumnLayout {
                                objectName: "debugEclipseBreakpoints"
                                visible: root.activeTab === (root.keys.breakpoints ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 12 * root.boardUnit

                                Row {
                                    spacing: 10 * root.boardUnit
                                    ActionPill {
                                        objectName: "debugEclipseBpInput"
                                        text: root.labels.addBpBtn ?? ""
                                        primary: true
                                        onTriggered: root.debugModel.openHexPad(root.keys.bpAdd ?? "", root.view.pcHex ?? "")
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseWatchAddrInput"
                                        text: root.labels.addWatchBtn ?? ""
                                        onTriggered: root.debugModel.openHexPad(root.keys.watchAdd ?? "", root.view.memoryCursor?.addrHex ?? "")
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    spacing: 14 * root.boardUnit

                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        radius: 14 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline
                                        clip: true

                                        ColumnLayout {
                                            anchors.fill: parent
                                            anchors.margins: 12 * root.boardUnit
                                            spacing: 8 * root.boardUnit
                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.bpHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                                            ListView {
                                                id: bpListView
                                                Layout.fillWidth: true
                                                Layout.fillHeight: true
                                                clip: true
                                                spacing: 6 * root.boardUnit
                                                model: bpsModel
                                                delegate: Rectangle {
                                                    id: bpRow
                                                    required property int index
                                                    required property var item
                                                    width: bpListView.width
                                                    height: 40 * root.boardUnit
                                                    radius: 8 * root.boardUnit
                                                    color: (root.view.bpCursor ?? 0) === bpRow.index ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                                                    RowLayout {
                                                        anchors.fill: parent
                                                        anchors.margins: 8 * root.boardUnit
                                                        Text {
                                                            Layout.fillWidth: true
                                                            text: bpRow.item.summary ?? ""
                                                            color: Kit.Tokens.textStrong
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                            elide: Text.ElideRight
                                                        }
                                                        ActionPill {
                                                            text: (bpRow.item.enabled ?? true) ? (root.labels.disableBtn ?? "") : (root.labels.enableBtn ?? "")
                                                            pillHeight: 26 * root.boardUnit
                                                            fontSize: 12
                                                            onTriggered: root.debugModel.toggleBreakpointEnabled(bpRow.item.id ?? -1, !(bpRow.item.enabled ?? true))
                                                        }
                                                        ActionPill {
                                                            text: root.labels.removeBtn ?? ""
                                                            danger: true
                                                            pillHeight: 26 * root.boardUnit
                                                            fontSize: 12
                                                            onTriggered: root.debugModel.removeBreakpoint(bpRow.item.id ?? -1)
                                                        }
                                                    }
                                                    TapHandler {
                                                        onTapped: root.debugModel.selectBreakpoint(bpRow.index)
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        radius: 14 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline
                                        clip: true

                                        ColumnLayout {
                                            anchors.fill: parent
                                            anchors.margins: 12 * root.boardUnit
                                            spacing: 8 * root.boardUnit
                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.watchHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                                            ListView {
                                                id: watchListView
                                                Layout.fillWidth: true
                                                Layout.fillHeight: true
                                                clip: true
                                                spacing: 6 * root.boardUnit
                                                model: watchesModel
                                                delegate: Rectangle {
                                                    id: wRow
                                                    required property int index
                                                    required property var item
                                                    width: watchListView.width
                                                    height: 40 * root.boardUnit
                                                    radius: 8 * root.boardUnit
                                                    color: Kit.Tokens.surfaceRaised
                                                    RowLayout {
                                                        anchors.fill: parent
                                                        anchors.margins: 8 * root.boardUnit
                                                        Text {
                                                            Layout.fillWidth: true
                                                            text: wRow.item.summary ?? ""
                                                            color: Kit.Tokens.textStrong
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                            elide: Text.ElideRight
                                                        }
                                                        ActionPill {
                                                            text: root.labels.removeBtn ?? ""
                                                            danger: true
                                                            pillHeight: 26 * root.boardUnit
                                                            fontSize: 12
                                                            onTriggered: root.debugModel.removeWatch(wRow.item.id ?? -1)
                                                        }
                                                    }
                                                    TapHandler {
                                                        onTapped: root.debugModel.selectWatch(wRow.index)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 5. COVERAGE & EXCLUSIVE PROFILER PANEL.
                            ColumnLayout {
                                objectName: "debugEclipseProfile"
                                visible: root.activeTab === (root.keys.profile ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 12 * root.boardUnit

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 56 * root.boardUnit
                                    radius: 12 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        spacing: 10 * root.boardUnit
                                        CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.coverageHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                                        CardLine { Layout.fillWidth: true; unit: root.boardUnit; boardLine: true; text: root.view.coverage?.percentText ?? ""; size: 14; color: Kit.Tokens.textStrong }
                                        ActionPill {
                                            text: (root.view.coverage?.armed ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? "")
                                            onTriggered: root.debugModel.diagOp(root.labels.coverageHeading ?? "", (root.view.coverage?.armed ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? ""))
                                        }
                                        ActionPill {
                                            text: root.labels.clearBtn ?? ""
                                            onTriggered: root.debugModel.diagOp(root.labels.coverageHeading ?? "", root.labels.clearBtn ?? "")
                                        }
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    ColumnLayout {
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        spacing: 8 * root.boardUnit
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 10 * root.boardUnit
                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.profileHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                                            Item { Layout.fillWidth: true }
                                            ActionPill {
                                                text: (root.view.profile?.profiling ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? "")
                                                onTriggered: root.debugModel.diagOp(root.labels.profileHeading ?? "", (root.view.profile?.profiling ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? ""))
                                            }
                                            ActionPill {
                                                text: root.labels.clearBtn ?? ""
                                                onTriggered: root.debugModel.diagOp(root.labels.profileHeading ?? "", root.labels.clearBtn ?? "")
                                            }
                                        }
                                        ListView {
                                            id: profListView
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            clip: true
                                            spacing: 4 * root.boardUnit
                                            model: profileModel
                                            delegate: Rectangle {
                                                id: profRow
                                                required property var item
                                                width: profListView.width
                                                height: 30 * root.boardUnit
                                                radius: 6 * root.boardUnit
                                                color: Kit.Tokens.surfaceRaised
                                                Text {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    anchors.left: parent.left
                                                    anchors.right: parent.right
                                                    anchors.margins: 10 * root.boardUnit
                                                    text: profRow.item.summary ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                    elide: Text.ElideRight
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 5B. INSTRUCTION TRACE LOGGER PANEL.
                            ColumnLayout {
                                objectName: "debugEclipseTrace"
                                visible: root.activeTab === (root.keys.trace ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 10 * root.boardUnit

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 8 * root.boardUnit
                                    ActionPill {
                                        objectName: "debugEclipseTraceArmBtn"
                                        text: (root.view.trace?.armed ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? "")
                                        primary: !(root.view.trace?.armed ?? false)
                                        active: root.view.trace?.armed ?? false
                                        onTriggered: root.debugModel.traceToggleArm()
                                    }
                                    ActionPill {
                                        text: root.labels.clearBtn ?? ""
                                        onTriggered: root.debugModel.traceClear()
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseTraceFilterBtn"
                                        text: (root.view.trace?.conditionLabel ?? "").length > 0 ? (root.view.trace?.conditionLabel ?? "") : (root.labels.traceFilterBtn ?? "")
                                        active: (root.view.trace?.condition ?? "").length > 0
                                        onTriggered: root.debugModel.openKeyboard(root.keys.traceFilter ?? "", root.view.trace?.condition ?? "")
                                    }
                                    ActionPill {
                                        text: (root.view.trace?.streaming ?? false) ? (root.labels.traceStreamOn ?? "") : (root.labels.traceStreamOff ?? "")
                                        active: root.view.trace?.streaming ?? false
                                        onTriggered: root.debugModel.traceToggleStream()
                                    }
                                    ActionPill {
                                        text: root.labels.traceExportBtn ?? ""
                                        onTriggered: root.debugModel.traceExport()
                                    }
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.view.trace?.statusText ?? ""
                                        size: 13
                                        color: ThemeInk.corona
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    ListView {
                                        id: traceListView
                                        anchors.fill: parent
                                        anchors.margins: 10 * root.boardUnit
                                        clip: true
                                        spacing: 3 * root.boardUnit
                                        model: traceModel
                                        delegate: Rectangle {
                                            id: trRow
                                            required property int index
                                            required property var item
                                            readonly property bool selected: (root.view.trace?.cursor ?? 0) === trRow.index
                                            width: traceListView.width
                                            height: 28 * root.boardUnit
                                            radius: 6 * root.boardUnit
                                            color: trRow.selected ? Qt.alpha(ThemeInk.corona, 0.20) : "transparent"
                                            Row {
                                                anchors.verticalCenter: parent.verticalCenter
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.margins: 8 * root.boardUnit
                                                spacing: 8 * root.boardUnit
                                                Text {
                                                    width: 72 * root.boardUnit
                                                    text: trRow.item.beamText ?? ""
                                                    color: ThemeInk.dim
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                }
                                                Text {
                                                    width: 82 * root.boardUnit
                                                    text: trRow.item.pc_text ?? ""
                                                    color: ThemeInk.corona
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                    font.weight: Font.Bold
                                                }
                                                Text {
                                                    width: 140 * root.boardUnit
                                                    text: trRow.item.insnText ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                    elide: Text.ElideRight
                                                }
                                                Text {
                                                    width: Math.max(60, parent.width - 330 * root.boardUnit)
                                                    text: trRow.item.detailText ?? ""
                                                    color: ThemeInk.muted
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit))
                                                    elide: Text.ElideRight
                                                }
                                            }
                                            TapHandler {
                                                onTapped: root.debugModel.selectTraceRow(trRow.index)
                                            }
                                        }
                                    }

                                    CardLine {
                                        visible: traceModel.count === 0
                                        anchors.centerIn: parent
                                        width: parent.width - 32 * root.boardUnit
                                        unit: root.boardUnit
                                        horizontalAlignment: Text.AlignHCenter
                                        wrapMode: Text.WordWrap
                                        text: root.labels.traceEmpty ?? ""
                                        size: 15
                                        color: ThemeInk.muted
                                    }
                                }
                            }

                            // 6. MEMORY HEX PANEL (fits 834u <= 996u with zero clipping + HexPad seek/poke + Search + Heat-Map/CDL).
                            ColumnLayout {
                                objectName: "debugEclipseMemory"
                                visible: root.activeTab === (root.keys.memory ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 8 * root.boardUnit

                                Flow {
                                    objectName: "debugEclipseMemSpaces"
                                    Layout.fillWidth: true
                                    spacing: 8 * root.boardUnit

                                    Repeater {
                                        model: root.view.spaces ?? []
                                        delegate: ActionPill {
                                            id: spChip
                                            required property var modelData
                                            text: spChip.modelData.name ?? ""
                                            active: (root.view.selectedSpace ?? "") === (spChip.modelData.name ?? "")
                                            pillHeight: 32 * root.boardUnit
                                            onTriggered: root.debugModel.selectSpace(spChip.modelData.name ?? "")
                                        }
                                    }
                                }

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 8 * root.boardUnit

                                    ActionPill {
                                        objectName: "debugEclipseMemAddrInput"
                                        text: root.view.memorySeekLabel ?? ""
                                        onTriggered: root.debugModel.openHexPad(root.keys.memSeek ?? "", root.view.memoryAddrHex ?? "")
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseMemWriteInput"
                                        text: root.labels.pokeBtn ?? ""
                                        primary: true
                                        onTriggered: root.debugModel.openHexPad(root.keys.memPoke ?? "", "")
                                    }
                                    ActionPill {
                                        text: root.labels.prevPageBtn ?? ""
                                        onTriggered: root.debugModel.stepMemoryPage(-1)
                                    }
                                    ActionPill {
                                        text: root.labels.nextPageBtn ?? ""
                                        onTriggered: root.debugModel.stepMemoryPage(1)
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseMemHeatBtn"
                                        text: (root.view.memOverlays?.heatmap ?? false) ? (root.labels.memHeatOn ?? "") : (root.labels.memHeatOff ?? "")
                                        active: root.view.memOverlays?.heatmap ?? false
                                        onTriggered: root.debugModel.toggleMemHeatmap()
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseMemCdlBtn"
                                        visible: root.view.memOverlays?.canCdl ?? false
                                        text: (root.view.memOverlays?.cdl ?? false) ? (root.labels.memCdlOn ?? "") : (root.labels.memCdlOff ?? "")
                                        active: root.view.memOverlays?.cdl ?? false
                                        onTriggered: root.debugModel.toggleMemCdlOverlay()
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseMemSearchKindBtn"
                                        text: root.view.memSearch?.kindLabel ?? ""
                                        onTriggered: root.debugModel.cycleMemSearchKind()
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseMemSearchBtn"
                                        text: (root.view.memSearch?.pattern ?? "").length > 0 ? (root.view.memSearch?.pattern ?? "") : (root.labels.memSearchBtn ?? "")
                                        active: (root.view.memSearch?.pattern ?? "").length > 0
                                        onTriggered: root.debugModel.openKeyboard(root.keys.memSearch ?? "", root.view.memSearch?.pattern ?? "")
                                    }
                                    ActionPill {
                                        visible: (root.view.memSearch?.pattern ?? "").length > 0
                                        text: root.labels.memSearchClearBtn ?? ""
                                        onTriggered: root.debugModel.clearMemSearch()
                                    }
                                    CardLine {
                                        visible: (root.view.memSearch?.statusText ?? "").length > 0
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.view.memSearch?.statusText ?? ""
                                        size: 12
                                        color: ThemeInk.corona
                                    }
                                }

                                Rectangle {
                                    objectName: "debugEclipseMemSearchMatches"
                                    visible: memSearchModel.count > 0
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 92 * root.boardUnit
                                    radius: 10 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.coronaSoft
                                    clip: true

                                    ListView {
                                        id: memSearchList
                                        anchors.fill: parent
                                        anchors.margins: 6 * root.boardUnit
                                        clip: true
                                        spacing: 2 * root.boardUnit
                                        model: memSearchModel
                                        delegate: Rectangle {
                                            id: msRow
                                            required property int index
                                            required property var item
                                            width: memSearchList.width
                                            height: 24 * root.boardUnit
                                            radius: 5 * root.boardUnit
                                            color: (root.view.memSearch?.cursor ?? 0) === msRow.index ? Qt.alpha(ThemeInk.corona, 0.22) : "transparent"
                                            Text {
                                                anchors.verticalCenter: parent.verticalCenter
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.margins: 8 * root.boardUnit
                                                text: msRow.item.summary ?? ""
                                                color: Kit.Tokens.textStrong
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                elide: Text.ElideRight
                                            }
                                            TapHandler {
                                                onTapped: root.debugModel.selectMemSearchMatch(msRow.index)
                                            }
                                        }
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    ListView {
                                        id: memHexList
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        clip: true
                                        spacing: 4 * root.boardUnit
                                        model: memoryModel
                                        delegate: Row {
                                            id: hexRowDel
                                            required property int index
                                            required property var item
                                            width: memHexList.width
                                            height: 32 * root.boardUnit
                                            spacing: 12 * root.boardUnit

                                            Text {
                                                width: 82 * root.boardUnit
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: hexRowDel.item.addr_hex ?? ""
                                                color: ThemeInk.corona
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(10, Math.round(15 * root.boardUnit))
                                                font.weight: Font.Bold
                                            }

                                            Row {
                                                anchors.verticalCenter: parent.verticalCenter
                                                spacing: 3 * root.boardUnit
                                                Repeater {
                                                    model: hexRowDel.item.hex_cells ?? []
                                                    delegate: Rectangle {
                                                        id: byteCell
                                                        required property int index
                                                        required property var modelData
                                                        readonly property int cellOffset: hexRowDel.index * 16 + byteCell.index
                                                        readonly property bool selected: (root.view.memoryCursor?.offset ?? -1) === byteCell.cellOffset
                                                        readonly property string heatBg: hexRowDel.item.cell_bgs?.[byteCell.index] ?? "transparent"
                                                        readonly property string heatFg: hexRowDel.item.cell_fgs?.[byteCell.index] ?? ""
                                                        width: (byteCell.index === 7 ? 38 : 31) * root.boardUnit
                                                        height: 28 * root.boardUnit
                                                        radius: 5 * root.boardUnit
                                                        color: byteCell.selected ? Kit.Tokens.accent : byteCell.heatBg

                                                        Text {
                                                            anchors.verticalCenter: parent.verticalCenter
                                                            anchors.left: parent.left
                                                            anchors.leftMargin: 4 * root.boardUnit
                                                            text: byteCell.modelData ?? ""
                                                            color: byteCell.selected ? Kit.Tokens.overAccent
                                                                : (byteCell.heatFg.length > 0 ? byteCell.heatFg : Kit.Tokens.textStrong)
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(15 * root.boardUnit))
                                                            font.weight: byteCell.selected ? Font.Bold : Font.Normal
                                                        }
                                                        TapHandler {
                                                            onTapped: {
                                                                root.debugModel.selectMemoryCursor(byteCell.cellOffset)
                                                                root.debugModel.focusZone = 1
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            Text {
                                                width: 164 * root.boardUnit
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: hexRowDel.item.ascii ?? ""
                                                color: ThemeInk.muted
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(10, Math.round(15 * root.boardUnit))
                                                elide: Text.ElideRight
                                            }
                                        }
                                    }
                                }
                            }

                            // 7. FREEZES & LABELS PANEL.
                            RowLayout {
                                objectName: "debugEclipseFreezes"
                                visible: root.activeTab === (root.keys.freezes ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 14 * root.boardUnit

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    ColumnLayout {
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        spacing: 8 * root.boardUnit
                                        RowLayout {
                                            Layout.fillWidth: true
                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.freezesHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                                            Item { Layout.fillWidth: true }
                                            ActionPill {
                                                text: root.labels.freezeBtn ?? ""
                                                pillHeight: 28 * root.boardUnit
                                                onTriggered: root.debugModel.freezeObjectAddress()
                                            }
                                        }
                                        ListView {
                                            id: freezeListView
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            clip: true
                                            spacing: 6 * root.boardUnit
                                            model: freezesModel
                                            delegate: Rectangle {
                                                id: frzRow
                                                required property var item
                                                width: freezeListView.width
                                                height: 36 * root.boardUnit
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.surfaceRaised
                                                RowLayout {
                                                    anchors.fill: parent
                                                    anchors.margins: 8 * root.boardUnit
                                                    Text {
                                                        Layout.fillWidth: true
                                                        text: frzRow.item.summary ?? ""
                                                        color: Kit.Tokens.textStrong
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                        elide: Text.ElideRight
                                                    }
                                                    ActionPill {
                                                        text: root.labels.removeBtn ?? ""
                                                        danger: true
                                                        pillHeight: 24 * root.boardUnit
                                                        fontSize: 12
                                                        onTriggered: root.debugModel.removeFreeze(frzRow.item.id ?? -1)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    ColumnLayout {
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        spacing: 8 * root.boardUnit
                                        CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.labelsHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                                        ListView {
                                            id: symLabelsList
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            clip: true
                                            spacing: 4 * root.boardUnit
                                            model: labelsModel
                                            delegate: Rectangle {
                                                id: lblRow
                                                required property var item
                                                width: symLabelsList.width
                                                height: 32 * root.boardUnit
                                                radius: 6 * root.boardUnit
                                                color: Kit.Tokens.surfaceRaised
                                                Text {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    anchors.left: parent.left
                                                    anchors.right: parent.right
                                                    anchors.margins: 10 * root.boardUnit
                                                    text: lblRow.item.summary ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                    elide: Text.ElideRight
                                                }
                                                TapHandler {
                                                    onTapped: root.debugModel.seekMemory(lblRow.item.addrHex ?? "")
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 8. PPU TILEMAPS (Full RGBA rendered canvas + scroll viewport + sprite/grid overlays + high-contrast reticle).
                            ColumnLayout {
                                objectName: "debugEclipseTilemaps"
                                visible: root.activeTab === (root.keys.tilemaps ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 10 * root.boardUnit

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 8 * root.boardUnit
                                    Repeater {
                                        model: root.view.tilemapLayers ?? []
                                        delegate: ActionPill {
                                            id: tmLayerBtn
                                            required property int index
                                            required property var modelData
                                            text: tmLayerBtn.modelData.label ?? ""
                                            active: (root.view.selectedTilemapLayer ?? 0) === tmLayerBtn.index
                                            onTriggered: root.debugModel.selectTilemapLayer(tmLayerBtn.index)
                                        }
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseTilemapRenderedBtn"
                                        visible: root.view.tilemap?.hasRendered ?? false
                                        text: (root.view.tilemap?.renderedMode ?? false) ? (root.labels.tilemapRenderedOn ?? "") : (root.labels.tilemapRenderedOff ?? "")
                                        active: root.view.tilemap?.renderedMode ?? false
                                        onTriggered: root.debugModel.toggleTilemapRendered()
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseTilemapScrollBtn"
                                        text: (root.view.tilemap?.showScroll ?? true) ? (root.labels.tilemapScrollOn ?? "") : (root.labels.tilemapScrollOff ?? "")
                                        active: root.view.tilemap?.showScroll ?? true
                                        onTriggered: root.debugModel.toggleTilemapScroll()
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseTilemapSpritesBtn"
                                        visible: root.view.tilemap?.hasRendered ?? false
                                        text: (root.view.tilemap?.showSprites ?? false) ? (root.labels.tilemapSpritesOn ?? "") : (root.labels.tilemapSpritesOff ?? "")
                                        active: root.view.tilemap?.showSprites ?? false
                                        onTriggered: root.debugModel.toggleTilemapSprites()
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseTilemapGridBtn"
                                        visible: root.view.tilemap?.hasRendered ?? false
                                        text: (root.view.tilemap?.showGrid ?? false) ? (root.labels.tilemapGridOn ?? "") : (root.labels.tilemapGridOff ?? "")
                                        active: root.view.tilemap?.showGrid ?? false
                                        onTriggered: root.debugModel.toggleTilemapGrid()
                                    }
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.view.tilemap?.scrollText ?? ""
                                        size: 14
                                        color: ThemeInk.corona
                                    }
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.view.tilemap?.text ?? ""
                                        size: 13
                                        color: ThemeInk.muted
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.voidFill
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    // Full RGBA Rendered Tilemap Canvas with Scroll Viewport & Selection Reticle
                                    Item {
                                        id: tmRenderWrap
                                        visible: (root.view.tilemapImageUrl ?? "").length > 0
                                        readonly property real mapW: Math.max(1, root.view.tilemap?.pixelW ?? 256)
                                        readonly property real mapH: Math.max(1, root.view.tilemap?.pixelH ?? 256)
                                        readonly property real fitScale: Math.min((parent.width - 24 * root.boardUnit) / mapW, (parent.height - 24 * root.boardUnit) / mapH)
                                        anchors.centerIn: parent
                                        width: mapW * fitScale
                                        height: mapH * fitScale

                                        Image {
                                            objectName: "debugEclipseTilemapImage"
                                            anchors.fill: parent
                                            smooth: false
                                            cache: false
                                            source: root.view.tilemapImageUrl ?? ""
                                        }

                                        // Live Scroll Viewport Overlay Box (hidden when scroll toggle is off or compositor draws it)
                                        Rectangle {
                                            objectName: "debugEclipseTilemapScrollBox"
                                            visible: (root.view.tilemap?.showScroll ?? true) && !((root.view.tilemap?.hasRendered ?? false) && (root.view.tilemap?.renderedMode ?? false))
                                            readonly property real sx: (((root.view.tilemap?.scrollX ?? 0) % tmRenderWrap.mapW) + tmRenderWrap.mapW) % tmRenderWrap.mapW
                                            readonly property real sy: (((root.view.tilemap?.scrollY ?? 0) % tmRenderWrap.mapH) + tmRenderWrap.mapH) % tmRenderWrap.mapH
                                            x: sx * tmRenderWrap.fitScale
                                            y: sy * tmRenderWrap.fitScale
                                            width: Math.min(tmRenderWrap.width - x, (root.view.tilemap?.viewportW ?? 256) * tmRenderWrap.fitScale)
                                            height: Math.min(tmRenderWrap.height - y, (root.view.tilemap?.viewportH ?? 224) * tmRenderWrap.fitScale)
                                            color: "transparent"
                                            border.width: Math.max(2, 2 * root.boardUnit)
                                            border.color: ThemeInk.success
                                        }

                                        // High-Contrast Selection Reticle on (cursorCol, cursorRow)
                                        Rectangle {
                                            objectName: "debugEclipseTilemapReticle"
                                            x: (root.view.tilemap?.cursorCol ?? 0) * 8 * tmRenderWrap.fitScale
                                            y: (root.view.tilemap?.cursorRow ?? 0) * 8 * tmRenderWrap.fitScale
                                            width: 8 * tmRenderWrap.fitScale
                                            height: 8 * tmRenderWrap.fitScale
                                            color: "transparent"
                                            border.width: Math.max(2, 2.5 * root.boardUnit)
                                            border.color: ThemeInk.corona
                                        }

                                        TapHandler {
                                            onTapped: (pt) => root.debugModel.probeTilemap(
                                                Math.floor(pt.position.x / (8 * tmRenderWrap.fitScale)),
                                                Math.floor(pt.position.y / (8 * tmRenderWrap.fitScale))
                                            )
                                        }
                                    }

                                    // Fallback cell grid when core does not expose tile pixel synthesis
                                    Grid {
                                        visible: (root.view.tilemapImageUrl ?? "").length === 0
                                        anchors.centerIn: parent
                                        columns: Math.max(1, Math.min(8, root.view.tilemap?.gridCols ?? 8))
                                        spacing: 6 * root.boardUnit
                                        Repeater {
                                            model: (root.view.tilemap?.cells ?? []).slice(0, 64)
                                            delegate: Rectangle {
                                                id: tmCellFallback
                                                required property var modelData
                                                readonly property bool selected: (root.view.tilemap?.cursorCol ?? 0) === (tmCellFallback.modelData.col ?? -1)
                                                    && (root.view.tilemap?.cursorRow ?? 0) === (tmCellFallback.modelData.row ?? -1)
                                                width: 108 * root.boardUnit
                                                height: 44 * root.boardUnit
                                                radius: 8 * root.boardUnit
                                                color: tmCellFallback.selected ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                                                border.width: Math.max(1, (tmCellFallback.selected ? 2 : 1) * root.boardUnit)
                                                border.color: tmCellFallback.selected ? ThemeInk.corona : ThemeInk.hairline
                                                Text {
                                                    anchors.centerIn: parent
                                                    text: tmCellFallback.modelData.text ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                }
                                                TapHandler {
                                                    onTapped: root.debugModel.probeTilemap(tmCellFallback.modelData.col ?? 0, tmCellFallback.modelData.row ?? 0)
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 9. PPU TILES VIEWER (BPP + Palette Bank + Zoom + Visible Reticle).
                            ColumnLayout {
                                objectName: "debugEclipseTiles"
                                visible: root.activeTab === (root.keys.tiles ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 10 * root.boardUnit

                                Row {
                                    objectName: "debugEclipseBppBar"
                                    spacing: 8 * root.boardUnit
                                    Repeater {
                                        model: root.view.bppChoices ?? []
                                        delegate: ActionPill {
                                            id: bppBtn
                                            required property var modelData
                                            text: bppBtn.modelData + (root.view.tileConfig?.bppSuffix ?? "")
                                            active: (root.view.tileConfig?.bpp ?? 4) === bppBtn.modelData
                                            onTriggered: root.debugModel.setTileBpp(bppBtn.modelData)
                                        }
                                    }
                                    ActionPill {
                                        visible: (root.view.tileConfig?.paletteCount ?? 0) > 1
                                        text: root.view.tileConfig?.paletteLabel ?? ""
                                        onTriggered: root.debugModel.setTilePalette(((root.view.tileConfig?.palette ?? 0) + 1) % Math.max(1, root.view.tileConfig?.paletteCount ?? 1))
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.voidFill
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    Item {
                                        id: tileAtlasWrap
                                        readonly property real cols: Math.max(1, root.view.tileConfig?.cols ?? 16)
                                        readonly property real rows: Math.max(1, root.view.tileConfig?.rows ?? 8)
                                        readonly property real cellPx: Math.min((parent.width - 28 * root.boardUnit) / cols, (parent.height - 28 * root.boardUnit) / rows)
                                        anchors.centerIn: parent
                                        width: cols * cellPx
                                        height: rows * cellPx

                                        Image {
                                            objectName: "debugEclipseTileImage"
                                            anchors.fill: parent
                                            smooth: false
                                            cache: false
                                            source: root.view.tileImageUrl ?? ""
                                        }

                                        // High-Contrast Tile Selection Reticle
                                        Rectangle {
                                            objectName: "debugEclipseTileReticle"
                                            x: (root.view.tileConfig?.cursorCol ?? 0) * tileAtlasWrap.cellPx
                                            y: (root.view.tileConfig?.cursorRow ?? 0) * tileAtlasWrap.cellPx
                                            width: tileAtlasWrap.cellPx
                                            height: tileAtlasWrap.cellPx
                                            color: "transparent"
                                            border.width: Math.max(2, 2.5 * root.boardUnit)
                                            border.color: ThemeInk.corona
                                        }

                                        TapHandler {
                                            onTapped: (pt) => root.debugModel.probeTile(
                                                Math.floor(pt.position.x / tileAtlasWrap.cellPx),
                                                Math.floor(pt.position.y / tileAtlasWrap.cellPx)
                                            )
                                        }
                                    }
                                }
                            }

                            // 10. PPU SPRITES VIEWER (256x240 Screen Bounding-Box Canvas + Visual Sprite Thumbnails).
                            RowLayout {
                                objectName: "debugEclipseSprites"
                                visible: root.activeTab === (root.keys.sprites ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 14 * root.boardUnit

                                // Left: 256x240 Screen-Space Sprite Layout Canvas
                                Rectangle {
                                    Layout.preferredWidth: 340 * root.boardUnit
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    Column {
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        spacing: 10 * root.boardUnit

                                        CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.screenPreviewLabel ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.corona }

                                        Rectangle {
                                            id: spScreenBox
                                            width: parent.width
                                            height: Math.round(parent.width * 240 / 256)
                                            radius: 8 * root.boardUnit
                                            color: Kit.Tokens.voidFill
                                            border.width: Math.max(1, 1 * root.boardUnit)
                                            border.color: ThemeInk.hairline
                                            clip: true

                                            Repeater {
                                                model: spritesModel
                                                delegate: Rectangle {
                                                    id: spBox
                                                    required property int index
                                                    required property var item
                                                    readonly property bool sel: (root.view.spriteCursor ?? 0) === spBox.index
                                                    visible: spBox.item.onScreen ?? false
                                                    x: (spBox.item.x ?? 0) * (spScreenBox.width / 256)
                                                    y: (spBox.item.y ?? 0) * (spScreenBox.height / 240)
                                                    width: Math.max(4, (spBox.item.width ?? 8) * (spScreenBox.width / 256))
                                                    height: Math.max(4, (spBox.item.height ?? 8) * (spScreenBox.height / 240))
                                                    color: spBox.sel ? Qt.alpha(ThemeInk.corona, 0.35) : Qt.alpha(Kit.Tokens.accent, 0.16)
                                                    border.width: Math.max(1, (spBox.sel ? 2 : 1) * root.boardUnit)
                                                    border.color: spBox.sel ? ThemeInk.corona : Kit.Tokens.accent
                                                }
                                            }
                                        }
                                    }
                                }

                                // Right: Visual Sprite Thumbnail Card Grid (scroll-retaining EclipseListModel)
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    GridView {
                                        id: spGridView
                                        anchors.fill: parent
                                        anchors.margins: 10 * root.boardUnit
                                        clip: true
                                        cellWidth: Math.floor(spGridView.width / 4)
                                        cellHeight: 96 * root.boardUnit
                                        model: spritesModel
                                        delegate: Item {
                                            id: spCard
                                            required property int index
                                            required property var item
                                            readonly property bool selected: (root.view.spriteCursor ?? 0) === spCard.index
                                            width: spGridView.cellWidth
                                            height: spGridView.cellHeight

                                            Rectangle {
                                                anchors.fill: parent
                                                anchors.margins: 4 * root.boardUnit
                                                radius: 10 * root.boardUnit
                                                color: spCard.selected ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                                                border.width: Math.max(1, (spCard.selected ? 2 : 1) * root.boardUnit)
                                                border.color: spCard.selected ? ThemeInk.corona : ThemeInk.hairline
                                                opacity: (spCard.item.onScreen ?? true) ? 1.0 : 0.48

                                                Row {
                                                    anchors.fill: parent
                                                    anchors.margins: 8 * root.boardUnit
                                                    spacing: 8 * root.boardUnit

                                                    Rectangle {
                                                        width: 48 * root.boardUnit
                                                        height: 48 * root.boardUnit
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        radius: 6 * root.boardUnit
                                                        color: Kit.Tokens.voidFill
                                                        Image {
                                                            anchors.fill: parent
                                                            anchors.margins: 2 * root.boardUnit
                                                            fillMode: Image.PreserveAspectFit
                                                            smooth: false
                                                            cache: false
                                                            source: spCard.item.thumbUrl ?? ""
                                                        }
                                                    }

                                                    Column {
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        width: parent.width - 60 * root.boardUnit
                                                        spacing: 2 * root.boardUnit
                                                        Text {
                                                            text: spCard.item.indexText ?? ""
                                                            color: ThemeInk.corona
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                            font.weight: Font.Bold
                                                        }
                                                        Text {
                                                            width: parent.width
                                                            text: spCard.item.coordsText ?? ""
                                                            color: Kit.Tokens.textStrong
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(9, Math.round(11 * root.boardUnit))
                                                            elide: Text.ElideRight
                                                        }
                                                        Text {
                                                            width: parent.width
                                                            text: spCard.item.tileHex ?? ""
                                                            color: ThemeInk.muted
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(9, Math.round(11 * root.boardUnit))
                                                            elide: Text.ElideRight
                                                        }
                                                    }
                                                }

                                                TapHandler {
                                                    onTapped: root.debugModel.selectSprite(spCard.index)
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 11. PPU PALETTES VIEWER (Per-swatch cursor selection).
                            ListView {
                                id: palListView
                                objectName: "debugEclipsePalettes"
                                visible: root.activeTab === (root.keys.palettes ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                clip: true
                                spacing: 10 * root.boardUnit
                                model: palettesModel
                                delegate: Rectangle {
                                    id: palBankRow
                                    required property int index
                                    required property var item
                                    readonly property bool activeBank: (root.view.paletteCursor ?? 0) === palBankRow.index
                                    width: palListView.width
                                    height: palBankCol.implicitHeight + 22 * root.boardUnit
                                    radius: 12 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, (palBankRow.activeBank ? 2 : 1) * root.boardUnit)
                                    border.color: palBankRow.activeBank ? ThemeInk.corona : ThemeInk.hairline

                                    Column {
                                        id: palBankCol
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.margins: 12 * root.boardUnit
                                        spacing: 8 * root.boardUnit

                                        RowLayout {
                                            width: parent.width
                                            CardLine { unit: root.boardUnit; boardLine: true; text: palBankRow.item.title ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }
                                            Item { Layout.fillWidth: true }
                                            CardLine { unit: root.boardUnit; boardLine: true; text: palBankRow.item.countText ?? ""; size: 12; color: ThemeInk.muted }
                                        }

                                        Flow {
                                            width: parent.width
                                            spacing: 6 * root.boardUnit
                                            Repeater {
                                                model: palBankRow.item.swatches ?? []
                                                delegate: Rectangle {
                                                    id: swCell
                                                    required property int index
                                                    required property var modelData
                                                    readonly property bool sel: palBankRow.activeBank && (root.view.paletteSwatchCursor ?? 0) === swCell.index
                                                    width: 46 * root.boardUnit
                                                    height: 40 * root.boardUnit
                                                    radius: 6 * root.boardUnit
                                                    color: swCell.modelData.css ?? Kit.Tokens.voidFill
                                                    border.width: Math.max(1, (swCell.sel ? 3 : 1) * root.boardUnit)
                                                    border.color: swCell.sel ? ThemeInk.corona : ThemeInk.hairline
                                                    TapHandler {
                                                        onTapped: root.debugModel.selectPaletteSwatch(palBankRow.index, swCell.index)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 12. VRAM / 3D GPU PIPELINE VIEWER.
                            ColumnLayout {
                                objectName: "debugEclipseGfx"
                                visible: root.activeTab === (root.keys.gfx ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 10 * root.boardUnit

                                Row {
                                    spacing: 8 * root.boardUnit
                                    Repeater {
                                        model: root.view.gfxViews ?? []
                                        delegate: ActionPill {
                                            id: gvChip
                                            required property var modelData
                                            text: gvChip.modelData.label ?? ""
                                            active: (root.view.selectedGfxView ?? "") === (gvChip.modelData.id ?? "")
                                            onTriggered: root.debugModel.selectGfxView(gvChip.modelData.id ?? "")
                                        }
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.voidFill
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    Image {
                                        visible: !(root.view.gfxView?.isCommands ?? false)
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        fillMode: Image.PreserveAspectFit
                                        smooth: false
                                        cache: false
                                        source: root.view.frameImageUrl ?? ""
                                    }

                                    ListView {
                                        id: gfxCmdList
                                        visible: root.view.gfxView?.isCommands ?? false
                                        anchors.fill: parent
                                        anchors.margins: 10 * root.boardUnit
                                        clip: true
                                        spacing: 4 * root.boardUnit
                                        model: gfxCmdModel
                                        delegate: Rectangle {
                                            id: gRow
                                            required property int index
                                            required property var item
                                            readonly property bool selected: (root.view.gfxCmdCursor ?? 0) === gRow.index
                                            width: gfxCmdList.width
                                            height: 32 * root.boardUnit
                                            radius: 6 * root.boardUnit
                                            color: gRow.selected ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                                            Text {
                                                anchors.verticalCenter: parent.verticalCenter
                                                anchors.left: parent.left
                                                anchors.right: parent.right
                                                anchors.margins: 10 * root.boardUnit
                                                text: gRow.item.summary ?? ""
                                                color: Kit.Tokens.textStrong
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                elide: Text.ElideRight
                                            }
                                            TapHandler {
                                                onTapped: root.debugModel.selectGfxCommand(gRow.index)
                                            }
                                        }
                                    }
                                }
                            }

                            // 13. AUDIO MIXER & OSCILLOSCOPE.
                            ColumnLayout {
                                objectName: "debugEclipseAudio"
                                visible: root.activeTab === (root.keys.audio ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 12 * root.boardUnit

                                Rectangle {
                                    visible: root.view.audioPeek?.available ?? false
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 140 * root.boardUnit
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    ColumnLayout {
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        spacing: 6 * root.boardUnit
                                        RowLayout {
                                            Layout.fillWidth: true
                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.scopeHeading ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }
                                            Item { Layout.fillWidth: true }
                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.view.audioPeek?.rateText ?? ""; size: 12; color: ThemeInk.muted }
                                            CardLine { unit: root.boardUnit; boardLine: true; text: root.view.audioPeek?.peakText ?? ""; size: 12; weight: Font.Bold; color: Kit.Tokens.textStrong }
                                        }
                                        Image {
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            fillMode: Image.Stretch
                                            smooth: false
                                            cache: false
                                            source: root.view.audioPeek?.imageUrl ?? ""
                                        }
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    ListView {
                                        id: audioListView
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        clip: true
                                        spacing: 6 * root.boardUnit
                                        model: audioModel
                                        delegate: Rectangle {
                                            id: audRow
                                            required property int index
                                            required property var item
                                            readonly property bool sel: (root.view.audioCursor ?? 0) === audRow.index
                                            width: audioListView.width
                                            height: 44 * root.boardUnit
                                            radius: 8 * root.boardUnit
                                            color: audRow.sel ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                                            RowLayout {
                                                anchors.fill: parent
                                                anchors.margins: 10 * root.boardUnit
                                                CardLine { Layout.fillWidth: true; unit: root.boardUnit; boardLine: true; text: audRow.item.name ?? ""; size: 14; weight: Font.DemiBold; color: Kit.Tokens.textStrong }
                                                ActionPill {
                                                    text: (audRow.item.muted ?? false) ? (root.labels.muteOn ?? "") : (root.labels.muteOff ?? "")
                                                    danger: audRow.item.muted ?? false
                                                    pillHeight: 28 * root.boardUnit
                                                    onTriggered: root.debugModel.toggleChannelMute(audRow.item.index ?? audRow.index)
                                                }
                                            }
                                            TapHandler {
                                                onTapped: root.debugModel.selectAudioChannel(audRow.index)
                                            }
                                        }
                                    }

                                    CardLine {
                                        objectName: "debugEclipseAudioEmpty"
                                        visible: audioModel.count === 0 && !(root.view.audioPeek?.available ?? false)
                                        anchors.centerIn: parent
                                        width: parent.width - 48 * root.boardUnit
                                        unit: root.boardUnit
                                        horizontalAlignment: Text.AlignHCenter
                                        wrapMode: Text.WordWrap
                                        text: root.labels.unexposed ?? ""
                                        size: 16
                                        weight: Font.DemiBold
                                        color: ThemeInk.muted
                                    }
                                }
                            }

                            // 14. DMA & INTERRUPT VECTORS PANEL.
                            RowLayout {
                                objectName: "debugEclipseDma"
                                visible: root.activeTab === (root.keys.dma ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 14 * root.boardUnit

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true
                                    ColumnLayout {
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        spacing: 8 * root.boardUnit
                                        CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.dmaHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                                        ListView {
                                            id: dmaListView
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            clip: true
                                            spacing: 4 * root.boardUnit
                                            model: dmaModel
                                            delegate: Rectangle {
                                                id: dmaRow
                                                required property int index
                                                required property var item
                                                width: dmaListView.width
                                                height: 34 * root.boardUnit
                                                radius: 6 * root.boardUnit
                                                color: (root.view.dmaCursor ?? 0) === dmaRow.index ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                                                Text {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    anchors.left: parent.left
                                                    anchors.right: parent.right
                                                    anchors.margins: 10 * root.boardUnit
                                                    text: dmaRow.item.summary ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                    elide: Text.ElideRight
                                                }
                                                TapHandler {
                                                    onTapped: root.debugModel.selectDma(dmaRow.index)
                                                }
                                            }
                                        }
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 14 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true
                                    ColumnLayout {
                                        anchors.fill: parent
                                        anchors.margins: 12 * root.boardUnit
                                        spacing: 8 * root.boardUnit
                                        CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.vectorsHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                                        ListView {
                                            id: vecListView
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            clip: true
                                            spacing: 4 * root.boardUnit
                                            model: vectorsModel
                                            delegate: Rectangle {
                                                id: vecRow
                                                required property int index
                                                required property var item
                                                width: vecListView.width
                                                height: 34 * root.boardUnit
                                                radius: 6 * root.boardUnit
                                                color: (root.view.vectorCursor ?? 0) === vecRow.index ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                                                Text {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    anchors.left: parent.left
                                                    anchors.right: parent.right
                                                    anchors.margins: 10 * root.boardUnit
                                                    text: vecRow.item.summary ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                    elide: Text.ElideRight
                                                }
                                                TapHandler {
                                                    onTapped: root.debugModel.selectVector(vecRow.index)
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            // 14B. HARDWARE EVENT VIEWER PANEL (Raster canvas + category filters + crosshair + Step Scanline/Dot).
                            ColumnLayout {
                                objectName: "debugEclipseEvents"
                                visible: root.activeTab === (root.keys.events ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                spacing: 8 * root.boardUnit

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 8 * root.boardUnit
                                    ActionPill {
                                        objectName: "debugEclipseEventsArmBtn"
                                        text: (root.view.hwEvents?.armed ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? "")
                                        primary: !(root.view.hwEvents?.armed ?? false)
                                        active: root.view.hwEvents?.armed ?? false
                                        onTriggered: root.debugModel.hwEventsToggleArm()
                                    }
                                    ActionPill {
                                        text: (root.view.hwEvents?.which ?? 0) === 0 ? (root.labels.eventsLastFrame ?? "") : (root.labels.eventsCurFrame ?? "")
                                        onTriggered: root.debugModel.hwEventsToggleWhich()
                                    }
                                    ActionPill {
                                        text: (root.view.hwEvents?.backdrop ?? true) ? (root.labels.eventsBackdropOn ?? "") : (root.labels.eventsBackdropOff ?? "")
                                        active: root.view.hwEvents?.backdrop ?? true
                                        onTriggered: root.debugModel.hwEventsToggleBackdrop()
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseStepScanlineBtn"
                                        text: root.labels.stepScanlineBtn ?? ""
                                        onTriggered: root.debugModel.runControl(root.ops.stepScanline ?? "")
                                    }
                                    ActionPill {
                                        objectName: "debugEclipseStepDotBtn"
                                        text: root.labels.stepDotBtn ?? ""
                                        onTriggered: root.debugModel.runControl(root.ops.stepDot ?? "")
                                    }
                                }

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 6 * root.boardUnit
                                    Repeater {
                                        model: root.view.hwEvents?.categories ?? []
                                        delegate: ActionPill {
                                            id: evCatPill
                                            required property var modelData
                                            text: evCatPill.modelData.label ?? ""
                                            active: evCatPill.modelData.active ?? false
                                            pillHeight: 28 * root.boardUnit
                                            fontSize: 12
                                            onTriggered: root.debugModel.hwEventsToggleCategory(evCatPill.modelData.bit ?? 0)
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    spacing: 12 * root.boardUnit

                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        Layout.preferredWidth: 56
                                        radius: 14 * root.boardUnit
                                        color: Kit.Tokens.voidFill
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline
                                        clip: true

                                        Item {
                                            id: evCanvasWrap
                                            anchors.fill: parent
                                            anchors.margins: 8 * root.boardUnit

                                            Image {
                                                objectName: "debugEclipseEventsImage"
                                                anchors.fill: parent
                                                fillMode: Image.Stretch
                                                smooth: false
                                                cache: false
                                                source: root.view.hwEventsImageUrl ?? ""
                                            }

                                            // Crosshair lines for D-pad/mouse nearest-event inspection
                                            Rectangle {
                                                visible: (root.view.hwEventsImageUrl ?? "").length > 0
                                                x: (root.view.hwEvents?.crosshairX ?? 0) * evCanvasWrap.width
                                                y: 0
                                                width: Math.max(1, 1.5 * root.boardUnit)
                                                height: evCanvasWrap.height
                                                color: ThemeInk.corona
                                            }
                                            Rectangle {
                                                visible: (root.view.hwEventsImageUrl ?? "").length > 0
                                                x: 0
                                                y: (root.view.hwEvents?.crosshairY ?? 0) * evCanvasWrap.height
                                                width: evCanvasWrap.width
                                                height: Math.max(1, 1.5 * root.boardUnit)
                                                color: ThemeInk.corona
                                            }

                                            TapHandler {
                                                onTapped: (pt) => root.debugModel.probeHwEventAt(
                                                    pt.position.x / Math.max(1, evCanvasWrap.width),
                                                    pt.position.y / Math.max(1, evCanvasWrap.height)
                                                )
                                            }
                                        }

                                        CardLine {
                                            visible: (root.view.hwEventsImageUrl ?? "").length === 0
                                            anchors.centerIn: parent
                                            width: parent.width - 32 * root.boardUnit
                                            unit: root.boardUnit
                                            horizontalAlignment: Text.AlignHCenter
                                            wrapMode: Text.WordWrap
                                            text: root.labels.eventsEmpty ?? ""
                                            size: 14
                                            color: ThemeInk.muted
                                        }
                                    }

                                    Rectangle {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        Layout.preferredWidth: 44
                                        radius: 14 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline
                                        clip: true

                                        ListView {
                                            id: hwEventsListView
                                            anchors.fill: parent
                                            anchors.margins: 8 * root.boardUnit
                                            clip: true
                                            spacing: 3 * root.boardUnit
                                            model: hwEventsModel
                                            delegate: Rectangle {
                                                id: evRow
                                                required property int index
                                                required property var item
                                                width: hwEventsListView.width
                                                height: 28 * root.boardUnit
                                                radius: 6 * root.boardUnit
                                                color: (root.view.hwEvents?.cursor ?? 0) === evRow.index ? Qt.alpha(ThemeInk.corona, 0.22) : "transparent"
                                                Row {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    anchors.left: parent.left
                                                    anchors.right: parent.right
                                                    anchors.margins: 6 * root.boardUnit
                                                    spacing: 6 * root.boardUnit
                                                    Rectangle {
                                                        width: 8 * root.boardUnit
                                                        height: 8 * root.boardUnit
                                                        radius: 4 * root.boardUnit
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        color: (evRow.item.catColor ?? "").length > 0 ? evRow.item.catColor : ThemeInk.corona
                                                    }
                                                    Text {
                                                        width: Math.max(60, parent.width - 20 * root.boardUnit)
                                                        text: evRow.item.summary ?? ""
                                                        color: Kit.Tokens.textStrong
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(11 * root.boardUnit))
                                                        elide: Text.ElideRight
                                                    }
                                                }
                                                TapHandler {
                                                    onTapped: root.debugModel.selectHwEvent(evRow.index)
                                                }
                                            }
                                        }
                                    }
                                }

                                CardLine {
                                    Layout.fillWidth: true
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.view.hwEvents?.rasterText ?? ""
                                    size: 12
                                    color: ThemeInk.corona
                                    elide: Text.ElideRight
                                }
                            }

                            // 15. HARDWARE UNIT REGISTERS & DECODED MMIO BITFIELD INSPECTOR PANEL.
                            Rectangle {
                                objectName: "debugEclipseUnits"
                                visible: root.activeTab === (root.keys.units ?? "") && root.panelNotice.length === 0
                                anchors.fill: parent
                                radius: 14 * root.boardUnit
                                color: Kit.Tokens.inputSurface
                                border.width: Math.max(1, 1 * root.boardUnit)
                                border.color: ThemeInk.hairline
                                clip: true

                                ColumnLayout {
                                    anchors.fill: parent
                                    anchors.margins: 12 * root.boardUnit
                                    spacing: 8 * root.boardUnit

                                    RowLayout {
                                        Layout.fillWidth: true
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            text: mmioModel.count > 0 ? (root.labels.mmioHeading ?? "") : (root.labels.unitsHeading ?? "")
                                            size: 15
                                            weight: Font.Bold
                                            color: ThemeInk.corona
                                        }
                                        Item { Layout.fillWidth: true }
                                    }

                                    Flow {
                                        objectName: "debugEclipseMmioGroups"
                                        visible: (root.view.mmio?.groups ?? []).length > 0
                                        Layout.fillWidth: true
                                        spacing: 6 * root.boardUnit
                                        ActionPill {
                                            text: root.labels.mmioAllGroups ?? ""
                                            active: (root.view.mmio?.selectedGroup ?? "").length === 0
                                            pillHeight: 28 * root.boardUnit
                                            fontSize: 12
                                            onTriggered: root.debugModel.selectMmioGroup("")
                                        }
                                        Repeater {
                                            model: root.view.mmio?.groups ?? []
                                            delegate: ActionPill {
                                                id: grpBtn
                                                required property var modelData
                                                text: grpBtn.modelData ?? ""
                                                active: (root.view.mmio?.selectedGroup ?? "") === (grpBtn.modelData ?? "")
                                                pillHeight: 28 * root.boardUnit
                                                fontSize: 12
                                                onTriggered: root.debugModel.selectMmioGroup(grpBtn.modelData ?? "")
                                            }
                                        }
                                    }

                                    Item {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true

                                        // Decoded MMIO Bitfield Inspector List (grouped by PPU/APU/DMA/VDP/GPU/GS)
                                        ListView {
                                            id: mmioListView
                                            objectName: "debugEclipseMmioList"
                                            visible: mmioModel.count > 0
                                            anchors.fill: parent
                                            clip: true
                                            spacing: 6 * root.boardUnit
                                            model: mmioModel
                                            delegate: Rectangle {
                                                id: mmioRow
                                                required property int index
                                                required property var item
                                                width: mmioListView.width
                                                height: mmioCol.implicitHeight + 14 * root.boardUnit
                                                radius: 8 * root.boardUnit
                                                color: (root.view.mmio?.cursor ?? 0) === mmioRow.index ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                                                border.width: Math.max(1, 1 * root.boardUnit)
                                                border.color: (root.view.mmio?.cursor ?? 0) === mmioRow.index ? ThemeInk.corona : ThemeInk.hairline

                                                Column {
                                                    id: mmioCol
                                                    anchors.left: parent.left
                                                    anchors.right: parent.right
                                                    anchors.top: parent.top
                                                    anchors.margins: 8 * root.boardUnit
                                                    spacing: 6 * root.boardUnit

                                                    RowLayout {
                                                        width: parent.width
                                                        Text {
                                                            text: mmioRow.item.title ?? ""
                                                            color: ThemeInk.corona
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                            font.weight: Font.Bold
                                                        }
                                                        Text {
                                                            Layout.fillWidth: true
                                                            text: mmioRow.item.subtitle ?? ""
                                                            color: ThemeInk.muted
                                                            font.family: Kit.Tokens.faceInterface
                                                            font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                            elide: Text.ElideRight
                                                        }
                                                        Text {
                                                            text: mmioRow.item.valueHex ?? ""
                                                            color: Kit.Tokens.textStrong
                                                            font.family: Kit.Tokens.faceCode
                                                            font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                            font.weight: Font.Bold
                                                        }
                                                        TapHandler {
                                                            onTapped: root.debugModel.selectMmioReg(mmioRow.index)
                                                        }
                                                    }

                                                    Flow {
                                                        width: parent.width
                                                        spacing: 6 * root.boardUnit
                                                        Repeater {
                                                            model: mmioRow.item.fields ?? []
                                                            delegate: ActionPill {
                                                                id: fChip
                                                                required property int index
                                                                required property var modelData
                                                                text: fChip.modelData.chipText ?? ""
                                                                active: fChip.modelData.active ?? false
                                                                focused: root.focusZone === 1 && (root.view.mmio?.cursor ?? 0) === mmioRow.index && (root.view.mmio?.fieldCursor ?? 0) === fChip.index
                                                                pillHeight: 24 * root.boardUnit
                                                                fontSize: 11
                                                                onTriggered: {
                                                                    if (fChip.modelData.canToggle ?? false) {
                                                                        root.debugModel.toggleMmioField(mmioRow.index, fChip.index)
                                                                    } else {
                                                                        root.debugModel.selectMmioReg(mmioRow.index)
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        // Fallback Raw Hardware Unit Registers List
                                        ListView {
                                            id: unitsListView
                                            visible: mmioModel.count === 0
                                            anchors.fill: parent
                                            clip: true
                                            spacing: 4 * root.boardUnit
                                            model: unitsModel
                                            delegate: Rectangle {
                                                id: uRow
                                                required property int index
                                                required property var item
                                                width: unitsListView.width
                                                height: 32 * root.boardUnit
                                                radius: 6 * root.boardUnit
                                                color: (root.view.unitCursor ?? 0) === uRow.index ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                                                RowLayout {
                                                    anchors.fill: parent
                                                    anchors.margins: 10 * root.boardUnit
                                                    Text {
                                                        text: uRow.item.summary ?? ""
                                                        color: Kit.Tokens.textStrong
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(13 * root.boardUnit))
                                                    }
                                                    Item { Layout.fillWidth: true }
                                                    Text {
                                                        text: uRow.item.binText ?? ""
                                                        color: ThemeInk.muted
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                    }
                                                }
                                                TapHandler {
                                                    onTapped: root.debugModel.selectUnitReg(uRow.index)
                                                }
                                            }
                                        }
                                        CardLine {
                                            objectName: "debugEclipseUnitsEmpty"
                                            visible: mmioModel.count === 0 && unitsModel.count === 0
                                            anchors.centerIn: parent
                                            width: parent.width - 32 * root.boardUnit
                                            unit: root.boardUnit
                                            horizontalAlignment: Text.AlignHCenter
                                            wrapMode: Text.WordWrap
                                            text: root.labels.unexposed ?? ""
                                            size: 16
                                            weight: Font.DemiBold
                                            color: ThemeInk.muted
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Zone 2: Right Context Inspector (460u, Mode-Aware: Inspector | Watches | Quick CLI).
                    Rectangle {
                        id: rightInspector
                        objectName: "debugEclipseInspector"
                        width: root.rightPaneW
                        height: root.bodyH
                        radius: 20 * root.boardUnit
                        color: ThemeInk.glass
                        border.width: Math.max(1, (root.focusZone === 2 ? 2 : 1) * root.boardUnit)
                        border.color: root.focusZone === 2 ? ThemeInk.corona : ThemeInk.hairline
                        clip: true

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 16 * root.boardUnit
                            spacing: 12 * root.boardUnit

                            // Segmented Mode Bar: Inspector | Watches | Quick CLI
                            Row {
                                Layout.fillWidth: true
                                spacing: 6 * root.boardUnit
                                ActionPill {
                                    text: root.labels.inspectorTab ?? ""
                                    active: root.debugModel.inspectorMode === 0
                                    pillHeight: 32 * root.boardUnit
                                    onTriggered: root.debugModel.inspectorMode = 0
                                }
                                ActionPill {
                                    text: root.labels.watchesTab ?? ""
                                    active: root.debugModel.inspectorMode === 1
                                    pillHeight: 32 * root.boardUnit
                                    onTriggered: root.debugModel.inspectorMode = 1
                                }
                                ActionPill {
                                    text: root.labels.quickCliTab ?? ""
                                    active: root.debugModel.inspectorMode === 2
                                    pillHeight: 32 * root.boardUnit
                                    onTriggered: root.debugModel.inspectorMode = 2
                                }
                            }

                            // Mode 0: Context Inspector (8x Preview + Multi-Type Decode + Action Pills)
                            Flickable {
                                visible: root.debugModel.inspectorMode === 0
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                contentHeight: inspCol.implicitHeight
                                clip: true

                                Column {
                                    id: inspCol
                                    width: parent.width
                                    spacing: 12 * root.boardUnit

                                    CardLine {
                                        visible: !root.inspector
                                        width: parent.width
                                        wrapMode: Text.WordWrap
                                        unit: root.boardUnit
                                        text: root.labels.noProbe ?? ""
                                        size: 15
                                        color: ThemeInk.muted
                                    }

                                    // Zoomed 8x Tile/Sprite Preview or Palette Swatch Preview
                                    Rectangle {
                                        visible: root.inspector !== null && ((root.inspector?.preview_url ?? "").length > 0 || (root.inspector?.swatch_css ?? "").length > 0)
                                        width: parent.width
                                        height: 156 * root.boardUnit
                                        radius: 14 * root.boardUnit
                                        color: Kit.Tokens.voidFill
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline

                                        Image {
                                            visible: (root.inspector?.preview_url ?? "").length > 0
                                            anchors.centerIn: parent
                                            width: 128 * root.boardUnit
                                            height: 128 * root.boardUnit
                                            fillMode: Image.PreserveAspectFit
                                            smooth: false
                                            cache: false
                                            source: root.inspector?.preview_url ?? ""
                                        }

                                        Rectangle {
                                            visible: (root.inspector?.swatch_css ?? "").length > 0
                                            anchors.centerIn: parent
                                            width: 180 * root.boardUnit
                                            height: 96 * root.boardUnit
                                            radius: 12 * root.boardUnit
                                            color: root.inspector?.swatch_css ?? Kit.Tokens.voidFill
                                            border.width: Math.max(1, 2 * root.boardUnit)
                                            border.color: ThemeInk.corona
                                        }
                                    }

                                    CardLine {
                                        visible: root.inspector !== null
                                        width: parent.width
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.inspector?.title ?? ""
                                        size: 20
                                        weight: Font.Bold
                                        color: ThemeInk.corona
                                        elide: Text.ElideRight
                                    }

                                    CardLine {
                                        visible: root.inspector !== null
                                        width: parent.width
                                        unit: root.boardUnit
                                        wrapMode: Text.WordWrap
                                        text: root.inspector?.summary ?? ""
                                        size: 14
                                        color: Kit.Tokens.textStrong
                                    }

                                    Rectangle {
                                        visible: root.inspector !== null && (root.inspector?.space ?? "").length > 0
                                        width: parent.width
                                        height: addrInfoCol.implicitHeight + 20 * root.boardUnit
                                        radius: 12 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: Math.max(1, 1 * root.boardUnit)
                                        border.color: ThemeInk.hairline

                                        Column {
                                            id: addrInfoCol
                                            anchors.left: parent.left
                                            anchors.right: parent.right
                                            anchors.top: parent.top
                                            anchors.margins: 10 * root.boardUnit
                                            spacing: 6 * root.boardUnit

                                            RowLayout {
                                                width: parent.width
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.spaceLabel ?? ""; size: 12; color: ThemeInk.muted }
                                                Item { Layout.fillWidth: true }
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.inspector?.space ?? ""; size: 13; weight: Font.Bold; color: Kit.Tokens.textStrong }
                                            }
                                            RowLayout {
                                                width: parent.width
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.addrLabel ?? ""; size: 12; color: ThemeInk.muted }
                                                Item { Layout.fillWidth: true }
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.inspector?.addr_hex ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.corona }
                                            }
                                            RowLayout {
                                                visible: (root.inspector?.physical_text ?? "").length > 0
                                                width: parent.width
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.labels.physLabel ?? ""; size: 12; color: ThemeInk.muted }
                                                Item { Layout.fillWidth: true }
                                                CardLine { unit: root.boardUnit; boardLine: true; text: root.inspector?.physical_text ?? ""; size: 12; color: Kit.Tokens.text }
                                            }
                                        }
                                    }

                                    // Multi-type decode details table
                                    Column {
                                        visible: root.inspector !== null
                                        width: parent.width
                                        spacing: 6 * root.boardUnit
                                        Repeater {
                                            model: root.inspector?.details ?? []
                                            delegate: Rectangle {
                                                id: detRow
                                                required property var modelData
                                                width: inspCol.width
                                                height: 30 * root.boardUnit
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                RowLayout {
                                                    anchors.fill: parent
                                                    anchors.margins: 8 * root.boardUnit
                                                    CardLine { unit: root.boardUnit; boardLine: true; text: detRow.modelData[0] ?? ""; size: 12; color: ThemeInk.muted }
                                                    Item { Layout.fillWidth: true }
                                                    Text {
                                                        text: detRow.modelData[1] ?? ""
                                                        color: Kit.Tokens.textStrong
                                                        font.family: Kit.Tokens.faceCode
                                                        font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                                        elide: Text.ElideRight
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Inspector Action Pills (D-Pad selectable in Zone 2)
                                    Flow {
                                        visible: root.inspector !== null && (root.inspector?.space ?? "").length > 0
                                        width: parent.width
                                        spacing: 8 * root.boardUnit

                                        ActionPill {
                                            text: root.labels.jumpMemBtn ?? ""
                                            focused: root.focusZone === 2 && root.debugModel.inspectorCursor === 0
                                            onTriggered: root.debugModel.triggerInspectorAction(0)
                                        }
                                        ActionPill {
                                            text: root.labels.pokeBtn ?? ""
                                            focused: root.focusZone === 2 && root.debugModel.inspectorCursor === 1
                                            onTriggered: root.debugModel.triggerInspectorAction(1)
                                        }
                                        ActionPill {
                                            text: root.labels.freezeBtn ?? ""
                                            focused: root.focusZone === 2 && root.debugModel.inspectorCursor === 2
                                            onTriggered: root.debugModel.triggerInspectorAction(2)
                                        }
                                        ActionPill {
                                            text: root.labels.watchBtn ?? ""
                                            focused: root.focusZone === 2 && root.debugModel.inspectorCursor === 3
                                            onTriggered: root.debugModel.triggerInspectorAction(3)
                                        }
                                        ActionPill {
                                            text: root.labels.toggleBpBtn ?? ""
                                            focused: root.focusZone === 2 && root.debugModel.inspectorCursor === 4
                                            onTriggered: root.debugModel.triggerInspectorAction(4)
                                        }
                                        ActionPill {
                                            visible: (root.inspector?.alt_space ?? "").length > 0
                                            text: root.labels.tileJumpBtn ?? ""
                                            onTriggered: root.debugModel.jumpToObjectAltMemory()
                                        }
                                    }
                                }
                            }

                            // Mode 1: Live Watches Pane
                            ListView {
                                visible: root.debugModel.inspectorMode === 1
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                spacing: 6 * root.boardUnit
                                model: watchesModel
                                delegate: Rectangle {
                                    id: inspWatchRow
                                    required property var item
                                    width: parent ? parent.width : 300
                                    height: 38 * root.boardUnit
                                    radius: 8 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.margins: 8 * root.boardUnit
                                        Text {
                                            Layout.fillWidth: true
                                            text: inspWatchRow.item.summary ?? ""
                                            color: Kit.Tokens.textStrong
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                            elide: Text.ElideRight
                                        }
                                        ActionPill {
                                            text: root.labels.removeBtn ?? ""
                                            danger: true
                                            pillHeight: 24 * root.boardUnit
                                            fontSize: 11
                                            onTriggered: root.debugModel.removeWatch(inspWatchRow.item.id ?? -1)
                                        }
                                    }
                                }
                            }

                            // Mode 2: Quick CLI Pane
                            ColumnLayout {
                                visible: root.debugModel.inspectorMode === 2
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                spacing: 10 * root.boardUnit

                                ActionPill {
                                    text: root.labels.keyboardBtn ?? ""
                                    primary: true
                                    onTriggered: root.debugModel.cliTyping = true
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 12 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 1 * root.boardUnit)
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    Flickable {
                                        anchors.fill: parent
                                        anchors.margins: 10 * root.boardUnit
                                        contentHeight: qCliOutTxt.implicitHeight
                                        clip: true
                                        Text {
                                            id: qCliOutTxt
                                            width: parent.width
                                            text: root.debugModel.cliOutput
                                            color: Kit.Tokens.text
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: Math.max(10, Math.round(12 * root.boardUnit))
                                            wrapMode: Text.WrapAnywhere
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Floating Non-Shifting Problem Toast Banner (z: 20).
                Rectangle {
                    id: problemBanner
                    objectName: "debugEclipseProblemBanner"
                    z: 20
                    visible: root.problemText.length > 0
                    anchors.right: bodyRow.right
                    anchors.top: bodyRow.top
                    anchors.margins: 12 * root.boardUnit
                    width: Math.min(680 * root.boardUnit, root.stageW - 24 * root.boardUnit)
                    height: 46 * root.boardUnit
                    radius: 12 * root.boardUnit
                    color: Qt.alpha(ThemeInk.error, 0.22)
                    border.width: Math.max(1, 1.5 * root.boardUnit)
                    border.color: ThemeInk.error

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 16 * root.boardUnit
                        anchors.rightMargin: 12 * root.boardUnit
                        CardLine {
                            Layout.fillWidth: true
                            unit: root.boardUnit
                            boardLine: true
                            text: root.problemText
                            size: 14
                            color: ThemeInk.error
                            elide: Text.ElideRight
                        }
                        ActionPill {
                            text: root.labels.dismissBtn ?? ""
                            pillHeight: 28 * root.boardUnit
                            fontSize: 12
                            onTriggered: root.debugModel.clearProblem()
                        }
                    }
                }

                // Bottom Glass HelpBar (y: 1126u..1172u, h: 46u).
                EclipseBoardHelpBar {
                    objectName: "debugEclipseHelpBar"
                    x: root.outerPadX
                    y: 1126 * root.boardUnit
                    width: root.stageW
                    height: 46 * root.boardUnit
                    unit: root.boardUnit
                    entriesJson: root.debugModel.footerHelp
                    padFamily: root.padFamily
                }
            }

            // Modal 4x4 HexPad Overlay (z: 30, FocusScope sibling of mainFocus).
            HexPad {
                id: hexPadModal
                z: 30
                anchors.fill: mainFocus
                focus: root.hexPadOpen
                debugModel: root.debugModel
                unit: root.boardUnit
                pixelScale: canvas.unit
            }

            // Modal DianaSh EclipseKeyboard Overlay (z: 35, FocusScope sibling of mainFocus).
            FocusScope {
                id: cliOverlay
                z: 35
                anchors.fill: mainFocus
                visible: root.cliTyping
                focus: root.cliTyping
                Keys.onPressed: (event) => event.accepted = root.debugModel.handleKey(event.key, event.modifiers)

                Rectangle {
                    anchors.fill: parent
                    color: ThemeInk.scrimDialog
                    TapHandler {
                        onTapped: root.debugModel.finishCliTyping(false, cliTypist.text)
                    }
                }

                Kit.KeyboardModel {
                    id: cliTypist
                    onClosed: (kept) => root.debugModel.finishCliTyping(kept, cliTypist.text)
                }

                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 82 * root.boardUnit
                    width: 1494 * root.boardUnit
                    height: 526 * root.boardUnit
                    radius: 24 * root.boardUnit
                    color: Kit.Tokens.surface
                    border.width: Math.max(1, 1.5 * root.boardUnit)
                    border.color: ThemeInk.coronaSoft

                    Column {
                        anchors.fill: parent
                        anchors.margins: 24 * root.boardUnit
                        spacing: 16 * root.boardUnit

                        Rectangle {
                            width: parent.width
                            height: 52 * root.boardUnit
                            radius: 12 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: Math.max(1, 1 * root.boardUnit)
                            border.color: ThemeInk.coronaSoft
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.margins: 16 * root.boardUnit
                                text: cliTypist.text.length > 0 ? cliTypist.text : root.debugModel.keyboardPrompt
                                color: cliTypist.text.length > 0 ? Kit.Tokens.textStrong : ThemeInk.dim
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(12, Math.round(18 * root.boardUnit))
                                elide: Text.ElideLeft
                            }
                        }

                        EclipseKeyboard {
                            id: cliKeyboard
                            objectName: "debugEclipseCliKeyboard"
                            focus: true
                            typist: cliTypist
                            unit: root.boardUnit
                            pixelScale: canvas.unit
                            eraseIcon: root.view.eraseIcon ?? ""
                        }
                    }
                }
            }
        }
    }
}
