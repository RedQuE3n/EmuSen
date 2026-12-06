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

    EclipseListModel { id: watchesModel; rows: root.debugModel.watchesRowsJson }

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

                            DebugEclipseActionPill {
                                boardUnit: root.boardUnit
                                text: root.paused ? (root.labels.resumeBtn ?? "") : (root.labels.pauseBtn ?? "")
                                primary: true
                                onTriggered: root.debugModel.runControl(root.paused ? (root.ops.resume ?? "") : (root.ops.pause ?? ""))
                            }

                            DebugEclipseActionPill {
                                objectName: "debugEclipseStepBtn"
                                boardUnit: root.boardUnit
                                text: root.labels.stepBtn ?? ""
                                onTriggered: root.debugModel.runControl(root.ops.step ?? "")
                            }

                            DebugEclipseActionPill {
                                objectName: "debugEclipseStepOverBtn"
                                boardUnit: root.boardUnit
                                text: root.labels.stepOverBtn ?? ""
                                onTriggered: root.debugModel.runControl(root.ops.stepOver ?? "")
                            }

                            DebugEclipseActionPill {
                                objectName: "debugEclipseStepOutBtn"
                                boardUnit: root.boardUnit
                                text: root.labels.stepOutBtn ?? ""
                                onTriggered: root.debugModel.runControl(root.ops.stepOut ?? "")
                            }

                            DebugEclipseActionPill {
                                objectName: "debugEclipseStepFrameBtn"
                                boardUnit: root.boardUnit
                                text: root.labels.stepFrameBtn ?? ""
                                onTriggered: root.debugModel.runControl(root.ops.stepFrame ?? "")
                            }

                            DebugEclipseActionPill {
                                objectName: "debugEclipseLiveBtn"
                                boardUnit: root.boardUnit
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
                                    delegate: DebugEclipseActionPill {
                                        id: subBtn
                                        required property var modelData
                                        objectName: "debugEclipseSubTab." + (subBtn.modelData.id ?? "")
                                        boardUnit: root.boardUnit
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

                            DebugEclipseSystemStage {
                                id: systemStage
                                anchors.fill: parent
                                host: root
                            }

                            DebugEclipseCpuStage {
                                id: cpuStage
                                anchors.fill: parent
                                host: root
                                watchesModel: watchesModel
                            }

                            DebugEclipseMemoryStage {
                                id: memoryStage
                                anchors.fill: parent
                                host: root
                            }

                            DebugEclipsePpuStage {
                                id: ppuStage
                                anchors.fill: parent
                                host: root
                            }

                            DebugEclipseBusStage {
                                id: busStage
                                anchors.fill: parent
                                host: root
                            }
                        }
                    }

                    // Zone 2: Right Context Inspector (460u, Mode-Aware: Inspector | Watches | Quick CLI).
                    DebugEclipseInspector {
                        id: rightInspector
                        host: root
                        watchesModel: watchesModel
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
                        DebugEclipseActionPill {
                            boardUnit: root.boardUnit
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
