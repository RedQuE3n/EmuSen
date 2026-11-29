pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Big Picture Eclipse 2.0 System Telemetry & Dynamic Core Debug screen.
Kit.NormalizedCanvas {
    id: canvas
    objectName: "debugEclipseCanvas"
    required property DebugWorkbenchModel debugModel
    required property SysTelemetryModel telemetry
    required property Clock clock
    required property int battery
    required property int padFamily
    required property bool splashShown
    property bool bigScreen: true

    readonly property real boardHeight: 1200
    readonly property real boardUnit: Kit.CanvasUnits.designHeight / canvas.boardHeight
    readonly property var view: JSON.parse(canvas.debugModel.viewJson)
    readonly property var tel: JSON.parse(canvas.telemetry.snapshotJson)
    readonly property var emptyObj: JSON.parse(canvas.debugModel.emptyObjectJson)
    readonly property var labels: canvas.view.labels ?? canvas.emptyObj
    readonly property var keys: canvas.view.keys ?? canvas.emptyObj
    readonly property var ops: canvas.view.ops ?? canvas.emptyObj
    readonly property var telLabels: canvas.tel.labels ?? canvas.emptyObj
    readonly property var hostTel: canvas.tel.host ?? canvas.emptyObj
    readonly property var procTel: canvas.tel.process ?? canvas.emptyObj
    readonly property string activeTab: canvas.view.activeTab ?? ""
    readonly property bool hasSession: canvas.view.hasSession ?? false
    readonly property string panelNotice: canvas.view.panelNotice ?? ""
    readonly property string problemText: canvas.debugModel.problem.length > 0 ? canvas.debugModel.problem : canvas.telemetry.problem
    readonly property real stageWidth: canvas.width - 192 * canvas.boardUnit
    readonly property bool cliTyping: canvas.debugModel.cliTyping

    signal backRequested()
    signal focusActive()
    onFocusActive: {
        if (canvas.cliTyping) cliKeyboard.forceActiveFocus()
        else mainFocus.forceActiveFocus()
    }
    onCliTypingChanged: {
        bpCliInput.focus = false
        if (canvas.cliTyping) {
            cliTypist.setText(bpCliInput.text, bpCliInput.text.length)
            if (!canvas.splashShown) cliKeyboard.forceActiveFocus()
        } else if (canvas.visible && !canvas.splashShown) {
            mainFocus.forceActiveFocus()
        }
    }

    onVisibleChanged: {
        if (canvas.visible) canvas.debugModel.refresh()
        if (canvas.visible && !canvas.splashShown) canvas.focusActive()
    }

    Kit.Frame {
        id: frame
        objectName: "debugEclipseFrame"
        anchors.fill: parent
        focus: !canvas.splashShown && canvas.visible
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: canvas.padFamily
        controller.navigationShown: false
        controller.actionLines: canvas.cliTyping ? canvas.debugModel.typingActionLines : canvas.debugModel.actionLines

        Connections {
            target: frame.controller
            enabled: !canvas.cliTyping
            function onBackDeclined() { canvas.backRequested() }
            function onActionInvoked(key) { canvas.debugModel.handleAction(key) }
        }
        Connections {
            target: frame.controller
            enabled: canvas.cliTyping
            function onActionInvoked(key) { cliTypist.act(key) }
        }
        Connections {
            target: canvas.debugModel
            function onBackRequested() { canvas.backRequested() }
        }

        FocusScope {
            id: mainFocus
            x: -frame.safeX
            y: -frame.safeY
            width: canvas.width
            height: canvas.height
            focus: true
            Keys.onPressed: (event) => event.accepted = canvas.debugModel.handleKey(event.key, event.modifiers)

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
                unit: canvas.boardUnit
                pixelScale: canvas.unit
            }

            // Top 68-unit strip: Crescent mark, title, console/core badge, and battery/clock.
            Item {
                id: topStrip
                objectName: "debugEclipseTopStrip"
                x: 96 * canvas.boardUnit
                y: 44 * canvas.boardUnit
                width: canvas.stageWidth
                height: 68 * canvas.boardUnit

                Row {
                    anchors.left: parent.left
                    height: parent.height
                    spacing: 18 * canvas.boardUnit

                    Item {
                        width: 34 * canvas.boardUnit
                        height: 34 * canvas.boardUnit
                        y: (parent.height - height) / 2
                        Shape {
                            width: 34
                            height: 34
                            scale: canvas.boardUnit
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
                        y: (parent.height - height) / 2
                        unit: canvas.boardUnit
                        boardLine: true
                        text: canvas.labels.title ?? ""
                        size: 28
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }

                    Rectangle {
                        y: (parent.height - height) / 2
                        width: badgeLine.width + 28 * canvas.boardUnit
                        height: 36 * canvas.boardUnit
                        radius: 18 * canvas.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * canvas.boardUnit
                        border.color: ThemeInk.coronaSoft
                        CardLine {
                            id: badgeLine
                            anchors.centerIn: parent
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.view.headerBadge ?? ""
                            size: 16
                            weight: Font.Bold
                            color: ThemeInk.corona
                        }
                    }

                    Row {
                        objectName: "debugEclipseRunControls"
                        visible: canvas.hasSession
                        y: (parent.height - height) / 2
                        spacing: 10 * canvas.boardUnit

                        Rectangle {
                            width: bpRunBadgeTxt.width + 24 * canvas.boardUnit
                            height: 36 * canvas.boardUnit
                            radius: 18 * canvas.boardUnit
                            color: (canvas.view.paused ?? false) ? ThemeInk.attentionFill : ThemeInk.successFill
                            border.width: 1 * canvas.boardUnit
                            border.color: (canvas.view.paused ?? false) ? ThemeInk.attention : ThemeInk.success
                            CardLine {
                                id: bpRunBadgeTxt
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.view.runBadge ?? ""
                                size: 15
                                weight: Font.Bold
                                color: (canvas.view.paused ?? false) ? ThemeInk.attention : ThemeInk.success
                            }
                        }

                        Rectangle {
                            width: bpPauseTxt.width + 24 * canvas.boardUnit
                            height: 36 * canvas.boardUnit
                            radius: 18 * canvas.boardUnit
                            color: Kit.Tokens.accent
                            CardLine {
                                id: bpPauseTxt
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                boardLine: true
                                text: (canvas.view.paused ?? false) ? (canvas.labels.resumeBtn ?? "") : (canvas.labels.pauseBtn ?? "")
                                size: 15
                                weight: Font.Bold
                                color: Kit.Tokens.overAccent
                            }
                            TapHandler {
                                onTapped: canvas.debugModel.runControl((canvas.view.paused ?? false) ? (canvas.ops.resume ?? "") : (canvas.ops.pause ?? ""))
                            }
                        }

                        Rectangle {
                            objectName: "debugEclipseStepBtn"
                            width: bpStepTxt.width + 22 * canvas.boardUnit
                            height: 36 * canvas.boardUnit
                            radius: 18 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: bpStepTxt
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.labels.stepBtn ?? ""
                                size: 15
                                color: Kit.Tokens.text
                            }
                            TapHandler {
                                onTapped: canvas.debugModel.runControl(canvas.ops.step ?? "")
                            }
                        }

                        Rectangle {
                            objectName: "debugEclipseStepOverBtn"
                            width: bpStepOverTxt.width + 22 * canvas.boardUnit
                            height: 36 * canvas.boardUnit
                            radius: 18 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: bpStepOverTxt
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.labels.stepOverBtn ?? ""
                                size: 15
                                color: Kit.Tokens.text
                            }
                            TapHandler {
                                onTapped: canvas.debugModel.runControl(canvas.ops.stepOver ?? "")
                            }
                        }

                        Rectangle {
                            objectName: "debugEclipseStepOutBtn"
                            width: bpStepOutTxt.width + 22 * canvas.boardUnit
                            height: 36 * canvas.boardUnit
                            radius: 18 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: bpStepOutTxt
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.labels.stepOutBtn ?? ""
                                size: 15
                                color: Kit.Tokens.text
                            }
                            TapHandler {
                                onTapped: canvas.debugModel.runControl(canvas.ops.stepOut ?? "")
                            }
                        }

                        Rectangle {
                            objectName: "debugEclipseStepFrameBtn"
                            width: bpFrameTxt.width + 22 * canvas.boardUnit
                            height: 36 * canvas.boardUnit
                            radius: 18 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: bpFrameTxt
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.labels.stepFrameBtn ?? ""
                                size: 15
                                color: Kit.Tokens.text
                            }
                            TapHandler {
                                onTapped: canvas.debugModel.runControl(canvas.ops.stepFrame ?? "")
                            }
                        }
                    }
                }

                Row {
                    anchors.right: parent.right
                    height: parent.height
                    spacing: 22 * canvas.boardUnit

                    CardLine {
                        visible: canvas.battery >= 0
                        y: (parent.height - height) / 2
                        unit: canvas.boardUnit
                        boardLine: true
                        text: canvas.battery >= 0 ? Words.percent(canvas.battery) : ""
                        size: 22
                        weight: Font.Normal
                        color: Kit.Tokens.text
                    }

                    CardLine {
                        visible: canvas.clock.shortTime.length > 0
                        y: (parent.height - height) / 2
                        unit: canvas.boardUnit
                        boardLine: true
                        text: canvas.clock.shortTime
                        size: 22
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                }
            }

            // LB/RB Dynamic Tab Bar.
            Row {
                id: tabBar
                objectName: "debugEclipseTabBar"
                x: 96 * canvas.boardUnit
                y: 126 * canvas.boardUnit
                width: canvas.stageWidth
                height: 46 * canvas.boardUnit
                spacing: 10 * canvas.boardUnit

                Repeater {
                    model: canvas.view.tabs ?? []
                    delegate: Item {
                        id: tabItem
                        required property var modelData
                        readonly property bool active: canvas.activeTab === (tabItem.modelData.id ?? "")
                        readonly property bool supported: tabItem.modelData.supported ?? true
                        objectName: "debugEclipseTab." + (tabItem.modelData.id ?? "")
                        width: tabText.width + 28 * canvas.boardUnit
                        height: 44 * canvas.boardUnit
                        opacity: tabItem.supported ? 1.0 : 0.45

                        Kit.FocusRing {
                            visible: tabItem.active
                            anchors.fill: parent
                            radius: 22 * canvas.boardUnit
                            gap: 3 * canvas.boardUnit
                            thickness: 2 * canvas.boardUnit
                            glowColor: ThemeInk.glowMid
                            glowBlur: 28 * canvas.boardUnit
                            glowSpread: 6 * canvas.boardUnit
                            pixelScale: canvas.unit
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 22 * canvas.boardUnit
                            color: tabItem.active ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: tabItem.active ? Kit.Tokens.accent : ThemeInk.hairline
                        }

                        CardLine {
                            id: tabText
                            anchors.centerIn: parent
                            unit: canvas.boardUnit
                            boardLine: true
                            text: tabItem.modelData.label ?? ""
                            size: 16
                            weight: tabItem.active ? Font.Bold : Font.Normal
                            color: tabItem.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }

                        TapHandler {
                            onTapped: canvas.debugModel.selectTab(tabItem.modelData.id ?? "")
                        }
                    }
                }
            }

            // Error banner for failed session/telemetry/debug commands.
            Rectangle {
                id: problemBanner
                objectName: "debugEclipseProblemBanner"
                visible: canvas.problemText.length > 0
                x: 96 * canvas.boardUnit
                y: 180 * canvas.boardUnit
                width: canvas.stageWidth
                height: 44 * canvas.boardUnit
                radius: 12 * canvas.boardUnit
                color: Qt.alpha(ThemeInk.error, 0.16)
                border.width: 1 * canvas.boardUnit
                border.color: ThemeInk.error

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 18 * canvas.boardUnit
                    anchors.rightMargin: 18 * canvas.boardUnit
                    CardLine {
                        Layout.fillWidth: true
                        unit: canvas.boardUnit
                        text: canvas.problemText
                        size: 17
                        color: ThemeInk.error
                        elide: Text.ElideRight
                    }
                    Rectangle {
                        Layout.preferredWidth: bpDismissTxt.width + 20 * canvas.boardUnit
                        Layout.preferredHeight: 30 * canvas.boardUnit
                        radius: 8 * canvas.boardUnit
                        color: Kit.Tokens.inputSurface
                        CardLine {
                            id: bpDismissTxt
                            anchors.centerIn: parent
                            unit: canvas.boardUnit
                            text: canvas.labels.dismissBtn ?? ""
                            size: 14
                            color: Kit.Tokens.text
                        }
                        TapHandler {
                            onTapped: canvas.debugModel.clearProblem()
                        }
                    }
                }
            }

            // Main Stage Area.
            Item {
                id: stageArea
                x: 96 * canvas.boardUnit
                y: (canvas.problemText.length > 0 ? 236 : 192) * canvas.boardUnit
                width: canvas.stageWidth
                height: canvas.height - (canvas.problemText.length > 0 ? 336 : 292) * canvas.boardUnit

                // Notice Card when active tab is unexposed or no session is running.
                Item {
                    visible: canvas.panelNotice.length > 0 && canvas.activeTab !== (canvas.keys.telemetry ?? "") && canvas.activeTab !== (canvas.keys.cli ?? "")
                    anchors.centerIn: parent
                    width: 820 * canvas.boardUnit
                    height: 180 * canvas.boardUnit

                    Rectangle {
                        anchors.fill: parent
                        radius: 24 * canvas.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * canvas.boardUnit
                        border.color: ThemeInk.hairline
                    }

                    CardLine {
                        objectName: "debugEclipseNotice"
                        anchors.centerIn: parent
                        width: parent.width - 64 * canvas.boardUnit
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        unit: canvas.boardUnit
                        text: canvas.panelNotice
                        size: 26
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                }

                // Telemetry Tab: Two-column Machine & EmuSen Footprint Grid.
                Row {
                    id: telemetryGrid
                    objectName: "debugEclipseTelemetry"
                    visible: canvas.activeTab === (canvas.keys.telemetry ?? "")
                    anchors.fill: parent
                    spacing: 28 * canvas.boardUnit

                    // Left Column: This Machine.
                    Item {
                        width: (stageArea.width - 28 * canvas.boardUnit) / 2
                        height: stageArea.height

                        Rectangle {
                            anchors.fill: parent
                            radius: 24 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline
                        }

                        Flickable {
                            anchors.fill: parent
                            anchors.margins: 28 * canvas.boardUnit
                            contentHeight: bpHostCol.implicitHeight
                            clip: true

                            ColumnLayout {
                                id: bpHostCol
                                width: parent.width
                                spacing: 12 * canvas.boardUnit

                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.telLabels.hostHeading ?? ""
                                    size: 26
                                    weight: Font.DemiBold
                                    color: ThemeInk.corona
                                }

                                CardLine {
                                    Layout.fillWidth: true
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.hostTel.cpuModel ?? ""
                                    size: 20
                                    weight: Font.DemiBold
                                    color: Kit.Tokens.text
                                    elide: Text.ElideRight
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.hostTel.topology ?? ""
                                        size: 17
                                        color: Kit.Tokens.muted
                                    }
                                    CardLine {
                                        Layout.fillWidth: true
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.hostTel.clockText ?? ""
                                        size: 17
                                        color: ThemeInk.dim
                                        elide: Text.ElideRight
                                    }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.hostTel.cpuPctText ?? ""
                                        size: 18
                                        weight: Font.Bold
                                        color: Kit.Tokens.text
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 8 * canvas.boardUnit
                                    radius: 4 * canvas.boardUnit
                                    color: ThemeInk.track
                                    Rectangle {
                                        width: parent.width * (canvas.hostTel.cpuRatio ?? 0)
                                        height: parent.height
                                        radius: 4 * canvas.boardUnit
                                        color: Kit.Tokens.accent
                                    }
                                }

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 8 * canvas.boardUnit
                                    Repeater {
                                        model: canvas.hostTel.perCore ?? []
                                        delegate: Rectangle {
                                            id: bpCoreChip
                                            required property var modelData
                                            width: bpCoreTxt.width + 14 * canvas.boardUnit
                                            height: 26 * canvas.boardUnit
                                            radius: 6 * canvas.boardUnit
                                            color: ThemeInk.surfaceRaised
                                            Text {
                                                id: bpCoreTxt
                                                anchors.centerIn: parent
                                                text: bpCoreChip.modelData.summary ?? ""
                                                color: Kit.Tokens.muted
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: 13 * canvas.boardUnit
                                            }
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.telLabels.memLabel ?? ""
                                        size: 18
                                        color: Kit.Tokens.muted
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.hostTel.memText ?? ""
                                        size: 18
                                        color: Kit.Tokens.text
                                    }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.hostTel.swapText ?? ""
                                        size: 15
                                        color: ThemeInk.dim
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        Layout.fillWidth: true
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.hostTel.gpuName ?? ""
                                        size: 18
                                        color: Kit.Tokens.text
                                        elide: Text.ElideRight
                                    }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.hostTel.gpuBusyText ?? ""
                                        size: 18
                                        color: ThemeInk.corona
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.hostTel.gpuVramText ?? ""
                                        size: 16
                                        color: Kit.Tokens.muted
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.hostTel.gpuTempText ?? ""
                                        size: 16
                                        color: ThemeInk.dim
                                    }
                                }

                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.telLabels.storageLabel ?? ""
                                    size: 18
                                    weight: Font.DemiBold
                                    color: Kit.Tokens.muted
                                }

                                Repeater {
                                    model: canvas.hostTel.mounts ?? []
                                    delegate: RowLayout {
                                        id: bpMntRow
                                        required property var modelData
                                        Layout.fillWidth: true
                                        Text {
                                            Layout.fillWidth: true
                                            elide: Text.ElideRight
                                            text: bpMntRow.modelData.mountpoint ?? ""
                                            color: Kit.Tokens.text
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 15 * canvas.boardUnit
                                        }
                                        Text {
                                            text: bpMntRow.modelData.summary ?? ""
                                            color: Kit.Tokens.muted
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 15 * canvas.boardUnit
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Right Column: EmuSen Usage.
                    Item {
                        width: (stageArea.width - 28 * canvas.boardUnit) / 2
                        height: stageArea.height

                        Rectangle {
                            anchors.fill: parent
                            radius: 24 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline
                        }

                        Flickable {
                            anchors.fill: parent
                            anchors.margins: 28 * canvas.boardUnit
                            contentHeight: bpProcCol.implicitHeight
                            clip: true

                            ColumnLayout {
                                id: bpProcCol
                                width: parent.width
                                spacing: 12 * canvas.boardUnit

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        Layout.fillWidth: true
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.telLabels.processHeading ?? ""
                                        size: 26
                                        weight: Font.DemiBold
                                        color: ThemeInk.corona
                                    }
                                    Rectangle {
                                        visible: canvas.procTel.singleCoreBound ?? false
                                        Layout.preferredWidth: bpScbTxt.width + 24 * canvas.boardUnit
                                        Layout.preferredHeight: 30 * canvas.boardUnit
                                        radius: 15 * canvas.boardUnit
                                        color: ThemeInk.attentionFill
                                        border.width: 1 * canvas.boardUnit
                                        border.color: ThemeInk.attention
                                        CardLine {
                                            id: bpScbTxt
                                            anchors.centerIn: parent
                                            unit: canvas.boardUnit
                                            boardLine: true
                                            text: canvas.telLabels.singleCoreBadge ?? ""
                                            size: 14
                                            weight: Font.Bold
                                            color: ThemeInk.attention
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.telLabels.procCpuLabel ?? ""
                                        size: 18
                                        color: Kit.Tokens.muted
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.procTel.cpuOneCoreText ?? ""
                                        size: 18
                                        weight: Font.Bold
                                        color: Kit.Tokens.text
                                    }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.procTel.cpuHostText ?? ""
                                        size: 16
                                        color: ThemeInk.dim
                                    }
                                }

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 8 * canvas.boardUnit
                                    Repeater {
                                        model: canvas.procTel.threadGroups ?? []
                                        delegate: Rectangle {
                                            id: bpTgChip
                                            required property var modelData
                                            width: bpTgTxt.width + 14 * canvas.boardUnit
                                            height: 26 * canvas.boardUnit
                                            radius: 6 * canvas.boardUnit
                                            color: ThemeInk.surfaceRaised
                                            Text {
                                                id: bpTgTxt
                                                anchors.centerIn: parent
                                                text: bpTgChip.modelData.summary ?? ""
                                                color: Kit.Tokens.muted
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: 13 * canvas.boardUnit
                                            }
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.telLabels.procMemLabel ?? ""
                                        size: 18
                                        color: Kit.Tokens.muted
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.procTel.rssText ?? ""
                                        size: 18
                                        color: Kit.Tokens.text
                                    }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.procTel.pssText ?? ""
                                        size: 15
                                        color: ThemeInk.dim
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.telLabels.procGpuLabel ?? ""
                                        size: 18
                                        color: Kit.Tokens.muted
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.procTel.gpuGfxText ?? ""
                                        size: 17
                                        color: Kit.Tokens.text
                                    }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.procTel.gpuVramText ?? ""
                                        size: 15
                                        color: ThemeInk.dim
                                    }
                                }

                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.telLabels.diskLabel ?? ""
                                    size: 18
                                    weight: Font.DemiBold
                                    color: Kit.Tokens.muted
                                }

                                Repeater {
                                    model: canvas.procTel.storageRows ?? []
                                    delegate: RowLayout {
                                        id: bpStorRow
                                        required property var modelData
                                        Layout.fillWidth: true
                                        CardLine {
                                            Layout.fillWidth: true
                                            unit: canvas.boardUnit
                                            boardLine: true
                                            text: bpStorRow.modelData.label ?? ""
                                            size: 16
                                            color: Kit.Tokens.text
                                        }
                                        Text {
                                            text: bpStorRow.modelData.sizeText ?? ""
                                            color: Kit.Tokens.muted
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 16 * canvas.boardUnit
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.telLabels.writableTotalLabel ?? ""
                                        size: 18
                                        color: Kit.Tokens.text
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.procTel.writableTotalText ?? ""
                                        size: 18
                                        weight: Font.Bold
                                        color: ThemeInk.corona
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.telLabels.gamesRefLabel ?? ""
                                        size: 16
                                        color: ThemeInk.dim
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.procTel.gamesRefText ?? ""
                                        size: 16
                                        color: Kit.Tokens.muted
                                    }
                                }
                            }
                        }
                    }
                }

                // DianaSh CLI Tab (also usable when idle).
                ColumnLayout {
                    objectName: "debugEclipseCli"
                    visible: canvas.activeTab === (canvas.keys.cli ?? "")
                    anchors.fill: parent
                    spacing: 14 * canvas.boardUnit

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 24 * canvas.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * canvas.boardUnit
                        border.color: ThemeInk.hairline

                        ListView {
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            clip: true
                            spacing: 10 * canvas.boardUnit
                            model: canvas.view.cliHistory ?? []
                            delegate: ColumnLayout {
                                id: bpCliItem
                                required property var modelData
                                width: ListView.view.width
                                spacing: 4 * canvas.boardUnit
                                Text {
                                    Layout.fillWidth: true
                                    text: bpCliItem.modelData.command ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 18 * canvas.boardUnit
                                    font.weight: Font.Bold
                                }
                                Text {
                                    Layout.fillWidth: true
                                    wrapMode: Text.WrapAnywhere
                                    text: bpCliItem.modelData.output ?? ""
                                    color: (bpCliItem.modelData.ok ?? true) ? Kit.Tokens.text : ThemeInk.error
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 16 * canvas.boardUnit
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12 * canvas.boardUnit
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 48 * canvas.boardUnit
                            radius: 12 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: bpCliInput.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                            TextField {
                                id: bpCliInput
                                anchors.fill: parent
                                leftPadding: 14 * canvas.boardUnit
                                color: Kit.Tokens.text
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: canvas.labels.cliPlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: 17 * canvas.boardUnit
                                background: Item {}
                                onAccepted: canvas.debugModel.runCli(bpCliInput.text)
                            }
                        }
                        Rectangle {
                            Layout.preferredWidth: bpCliKbdTxt.width + 28 * canvas.boardUnit
                            Layout.preferredHeight: 48 * canvas.boardUnit
                            radius: 12 * canvas.boardUnit
                            color: ThemeInk.surfaceRaised
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: bpCliKbdTxt
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                text: canvas.labels.keyboardBtn ?? ""
                                size: 17
                                color: Kit.Tokens.text
                            }
                            TapHandler {
                                onTapped: canvas.debugModel.cliTyping = true
                            }
                        }
                        Rectangle {
                            Layout.preferredWidth: bpCliRunTxt.width + 32 * canvas.boardUnit
                            Layout.preferredHeight: 48 * canvas.boardUnit
                            radius: 12 * canvas.boardUnit
                            color: Kit.Tokens.accent
                            CardLine {
                                id: bpCliRunTxt
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                text: canvas.labels.cliRunBtn ?? ""
                                size: 18
                                weight: Font.Bold
                                color: Kit.Tokens.overAccent
                            }
                            TapHandler {
                                onTapped: canvas.debugModel.runCli(bpCliInput.text)
                            }
                        }
                    }

                    Kit.KeyboardModel {
                        id: cliTypist
                        onTextChanged: bpCliInput.text = cliTypist.text
                        onClosed: (kept) => canvas.debugModel.finishCliTyping(kept, cliTypist.text)
                    }

                    EclipseKeyboard {
                        id: cliKeyboard
                        objectName: "debugEclipseCliKeyboard"
                        visible: canvas.debugModel.cliTyping
                        Layout.alignment: Qt.AlignHCenter
                        unit: canvas.boardUnit
                        pixelScale: canvas.unit
                        typist: cliTypist
                        focus: canvas.debugModel.cliTyping
                        activeFocusOnKeys: canvas.debugModel.cliTyping && !canvas.splashShown
                    }
                }

                // Hardware Inspector Stage (all core debug panels + right Object Inspector card).
                Row {
                    visible: canvas.panelNotice.length === 0 && canvas.activeTab !== (canvas.keys.telemetry ?? "") && canvas.activeTab !== (canvas.keys.cli ?? "")
                    anchors.fill: parent
                    spacing: 28 * canvas.boardUnit

                    // Left Panel Area.
                    Item {
                        width: stageArea.width - 480 * canvas.boardUnit - 28 * canvas.boardUnit
                        height: stageArea.height

                        Rectangle {
                            anchors.fill: parent
                            radius: 24 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline
                        }

                        // Tiles Panel with VRAM/Tile BPP selector chips and click-to-probe.
                        ColumnLayout {
                            visible: canvas.activeTab === (canvas.keys.tiles ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            spacing: 12 * canvas.boardUnit

                            RowLayout {
                                objectName: "debugEclipseBppBar"
                                Layout.fillWidth: true
                                spacing: 10 * canvas.boardUnit
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.labels.tileBppLabel ?? ""
                                    size: 16
                                    weight: Font.DemiBold
                                    color: Kit.Tokens.muted
                                }
                                Repeater {
                                    model: canvas.view.bppChoices ?? []
                                    delegate: Rectangle {
                                        id: bpBppChip
                                        required property int modelData
                                        readonly property bool active: (canvas.view.tileConfig?.bpp ?? 4) === bpBppChip.modelData
                                        objectName: "debugEclipseBpp." + bpBppChip.modelData
                                        Layout.preferredWidth: bpBppTxt.width + 26 * canvas.boardUnit
                                        Layout.preferredHeight: 34 * canvas.boardUnit
                                        radius: 17 * canvas.boardUnit
                                        color: bpBppChip.active ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                        border.width: 1 * canvas.boardUnit
                                        border.color: bpBppChip.active ? Kit.Tokens.accent : ThemeInk.hairline
                                        CardLine {
                                            id: bpBppTxt
                                            anchors.centerIn: parent
                                            unit: canvas.boardUnit
                                            boardLine: true
                                            text: bpBppChip.modelData + (canvas.view.tileConfig?.bppSuffix ?? "")
                                            size: 14
                                            weight: Font.Bold
                                            family: Kit.Tokens.faceCode
                                            color: bpBppChip.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                        }
                                        TapHandler {
                                            onTapped: canvas.debugModel.setTileBpp(bpBppChip.modelData)
                                        }
                                    }
                                }
                                Item { Layout.fillWidth: true }
                            }

                            Item {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                Image {
                                    id: bpTileImg
                                    anchors.centerIn: parent
                                    width: parent.width
                                    height: parent.height
                                    fillMode: Image.PreserveAspectFit
                                    smooth: false
                                    asynchronous: false
                                    source: canvas.view.tileImageUrl ?? ""
                                    TapHandler {
                                        onTapped: (pt) => {
                                            const cols = Math.max(1, canvas.view.tileConfig?.cols ?? 16)
                                            const rows = Math.max(1, canvas.view.tileConfig?.rows ?? 1)
                                            const pw = Math.max(1, bpTileImg.paintedWidth)
                                            const ph = Math.max(1, bpTileImg.paintedHeight)
                                            const col = Math.max(0, Math.min(cols - 1, Math.floor(((pt.position.x - (bpTileImg.width - pw) / 2) / pw) * cols)))
                                            const row = Math.max(0, Math.min(rows - 1, Math.floor(((pt.position.y - (bpTileImg.height - ph) / 2) / ph) * rows)))
                                            canvas.debugModel.probeTile(col, row)
                                        }
                                    }
                                }
                            }
                        }

                        // Sprites Panel.
                        ListView {
                            visible: canvas.activeTab === (canvas.keys.sprites ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            clip: true
                            spacing: 6 * canvas.boardUnit
                            model: canvas.view.sprites ?? []
                            delegate: Rectangle {
                                id: bpSprRow
                                required property int index
                                required property var modelData
                                readonly property bool selected: (canvas.view.spriteCursor ?? 0) === bpSprRow.index
                                width: ListView.view.width
                                height: 38 * canvas.boardUnit
                                radius: 10 * canvas.boardUnit
                                color: bpSprRow.selected ? ThemeInk.glowWeak : ThemeInk.surfaceRaised
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    anchors.leftMargin: 14 * canvas.boardUnit
                                    text: bpSprRow.modelData.summary ?? ""
                                    color: Kit.Tokens.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 17 * canvas.boardUnit
                                }
                                Text {
                                    visible: (bpSprRow.modelData.addrSummary ?? "").length > 0
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.right: parent.right
                                    anchors.rightMargin: 14 * canvas.boardUnit
                                    text: bpSprRow.modelData.addrSummary ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 15 * canvas.boardUnit
                                }
                                TapHandler {
                                    onTapped: canvas.debugModel.selectSprite(bpSprRow.index)
                                }
                            }
                        }

                        // Tilemaps Panel.
                        ColumnLayout {
                            visible: canvas.activeTab === (canvas.keys.tilemaps ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            spacing: 12 * canvas.boardUnit

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10 * canvas.boardUnit
                                visible: (canvas.view.tilemapLayers ?? []).length > 0 || (canvas.view.tilemap?.scrollText ?? "").length > 0
                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 8 * canvas.boardUnit
                                    Repeater {
                                        model: canvas.view.tilemapLayers ?? []
                                        delegate: Rectangle {
                                            id: bpLayerChip
                                            required property int index
                                            required property var modelData
                                            readonly property bool selected: (canvas.view.selectedTilemapLayer ?? 0) === bpLayerChip.index
                                            width: bpLayerTxt.implicitWidth + 24 * canvas.boardUnit
                                            height: 36 * canvas.boardUnit
                                            radius: 9 * canvas.boardUnit
                                            color: bpLayerChip.selected ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                            border.width: 1 * canvas.boardUnit
                                            border.color: bpLayerChip.selected ? Kit.Tokens.accent : ThemeInk.hairline
                                            CardLine {
                                                id: bpLayerTxt
                                                anchors.centerIn: parent
                                                unit: canvas.boardUnit
                                                text: bpLayerChip.modelData.label ?? ""
                                                size: 14
                                                weight: Font.Bold
                                                color: bpLayerChip.selected ? Kit.Tokens.overAccent : Kit.Tokens.text
                                            }
                                            TapHandler {
                                                onTapped: canvas.debugModel.selectTilemapLayer(bpLayerChip.index)
                                            }
                                        }
                                    }
                                }
                                CardLine {
                                    visible: (canvas.view.tilemap?.scrollText ?? "").length > 0
                                    unit: canvas.boardUnit
                                    text: canvas.view.tilemap?.scrollText ?? ""
                                    size: 14
                                    color: ThemeInk.corona
                                }
                            }

                            Flickable {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                contentWidth: bpTmGrid.width
                                contentHeight: bpTmGrid.height
                                Grid {
                                    id: bpTmGrid
                                    columns: Math.max(1, canvas.view.tilemap?.gridCols ?? 8)
                                    spacing: 8 * canvas.boardUnit
                                    Repeater {
                                        model: canvas.view.tilemap?.cells ?? []
                                        delegate: Rectangle {
                                            id: bpTmCell
                                            required property var modelData
                                            width: 112 * canvas.boardUnit
                                            height: 62 * canvas.boardUnit
                                            radius: 8 * canvas.boardUnit
                                            color: ThemeInk.surfaceRaised
                                            border.width: 1 * canvas.boardUnit
                                            border.color: ThemeInk.hairline
                                            ColumnLayout {
                                                anchors.centerIn: parent
                                                spacing: 2 * canvas.boardUnit
                                                Text {
                                                    text: bpTmCell.modelData.addrHex ?? ""
                                                    color: ThemeInk.corona
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: 13 * canvas.boardUnit
                                                }
                                                Text {
                                                    text: bpTmCell.modelData.text ?? ""
                                                    color: Kit.Tokens.text
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: 13 * canvas.boardUnit
                                                }
                                            }
                                            TapHandler {
                                                onTapped: canvas.debugModel.probeTilemap(bpTmCell.modelData.col ?? 0, bpTmCell.modelData.row ?? 0)
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Palettes Panel.
                        ListView {
                            visible: canvas.activeTab === (canvas.keys.palettes ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            clip: true
                            spacing: 10 * canvas.boardUnit
                            model: canvas.view.palettes ?? []
                            delegate: Rectangle {
                                id: bpPalRow
                                required property int index
                                required property var modelData
                                readonly property bool selected: (canvas.view.paletteCursor ?? 0) === bpPalRow.index
                                width: ListView.view.width
                                height: 54 * canvas.boardUnit
                                radius: 10 * canvas.boardUnit
                                color: bpPalRow.selected ? ThemeInk.glowWeak : ThemeInk.surfaceRaised
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 14 * canvas.boardUnit
                                    anchors.rightMargin: 14 * canvas.boardUnit
                                    spacing: 12 * canvas.boardUnit
                                    Text {
                                        text: bpPalRow.modelData.title ?? ""
                                        color: ThemeInk.corona
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 16 * canvas.boardUnit
                                    }
                                    Row {
                                        spacing: 4 * canvas.boardUnit
                                        Repeater {
                                            model: bpPalRow.modelData.swatches ?? []
                                            delegate: Rectangle {
                                                id: bpSwatch
                                                required property var modelData
                                                width: 24 * canvas.boardUnit
                                                height: 24 * canvas.boardUnit
                                                radius: 4 * canvas.boardUnit
                                                color: bpSwatch.modelData.css ?? ThemeInk.surfaceRaised
                                            }
                                        }
                                    }
                                    Item { Layout.fillWidth: true }
                                }
                                TapHandler {
                                    onTapped: canvas.debugModel.selectPalette(bpPalRow.index)
                                }
                            }
                        }

                        // VRAM / GFX Frame & Pipeline Panel.
                        ColumnLayout {
                            visible: canvas.activeTab === (canvas.keys.gfx ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            spacing: 12 * canvas.boardUnit

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10 * canvas.boardUnit
                                visible: (canvas.view.gfxViews ?? []).length > 0
                                Flow {
                                    Layout.fillWidth: true
                                    spacing: 8 * canvas.boardUnit
                                    Repeater {
                                        model: canvas.view.gfxViews ?? []
                                        delegate: Rectangle {
                                            id: bpGfxChip
                                            required property var modelData
                                            readonly property bool selected: (canvas.view.selectedGfxView ?? "") === (bpGfxChip.modelData.id ?? "")
                                            width: bpGfxTxt.implicitWidth + 24 * canvas.boardUnit
                                            height: 36 * canvas.boardUnit
                                            radius: 9 * canvas.boardUnit
                                            color: bpGfxChip.selected ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                            border.width: 1 * canvas.boardUnit
                                            border.color: bpGfxChip.selected ? Kit.Tokens.accent : ThemeInk.hairline
                                            CardLine {
                                                id: bpGfxTxt
                                                anchors.centerIn: parent
                                                unit: canvas.boardUnit
                                                text: bpGfxChip.modelData.label ?? ""
                                                size: 14
                                                weight: Font.Bold
                                                color: bpGfxChip.selected ? Kit.Tokens.overAccent : Kit.Tokens.text
                                            }
                                            TapHandler {
                                                onTapped: canvas.debugModel.selectGfxView(bpGfxChip.modelData.id ?? "")
                                            }
                                        }
                                    }
                                }
                                CardLine {
                                    visible: canvas.view.gfxView?.hasSummary ?? false
                                    unit: canvas.boardUnit
                                    text: canvas.view.gfxView?.summary ?? ""
                                    size: 14
                                    color: ThemeInk.corona
                                }
                            }

                            Item {
                                Layout.fillWidth: true
                                Layout.fillHeight: true

                                Image {
                                    visible: !(canvas.view.gfxView?.isCommands ?? false)
                                    anchors.fill: parent
                                    fillMode: Image.PreserveAspectFit
                                    smooth: false
                                    asynchronous: false
                                    source: canvas.view.gfxView?.imageUrl ?? canvas.view.frameImageUrl ?? ""
                                }

                                ListView {
                                    visible: canvas.view.gfxView?.isCommands ?? false
                                    anchors.fill: parent
                                    clip: true
                                    spacing: 6 * canvas.boardUnit
                                    model: canvas.view.gfxView?.entries ?? []
                                    delegate: Rectangle {
                                        id: bpCmdRow
                                        required property int index
                                        required property var modelData
                                        width: ListView.view.width
                                        height: 36 * canvas.boardUnit
                                        radius: 8 * canvas.boardUnit
                                        color: ThemeInk.surfaceRaised
                                        border.width: 1 * canvas.boardUnit
                                        border.color: ThemeInk.hairline
                                        Text {
                                            anchors.verticalCenter: parent.verticalCenter
                                            anchors.left: parent.left
                                            anchors.leftMargin: 12 * canvas.boardUnit
                                            anchors.right: parent.right
                                            anchors.rightMargin: 12 * canvas.boardUnit
                                            elide: Text.ElideRight
                                            text: bpCmdRow.modelData.summary ?? ""
                                            color: Kit.Tokens.text
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 15 * canvas.boardUnit
                                        }
                                        TapHandler {
                                            onTapped: canvas.debugModel.selectGfxCommand(bpCmdRow.index)
                                        }
                                    }
                                }

                                CardLine {
                                    visible: (canvas.view.gfxView?.isCommands ?? false) && (canvas.view.gfxView?.entries ?? []).length === 0
                                    anchors.centerIn: parent
                                    unit: canvas.boardUnit
                                    text: canvas.labels.noCommandsLabel ?? ""
                                    size: 17
                                    color: ThemeInk.dim
                                }
                            }

                            CardLine {
                                unit: canvas.boardUnit
                                text: canvas.view.gfxMeta?.frameText ?? ""
                                size: 17
                                color: ThemeInk.corona
                            }
                        }

                        // Memory Panel with space chips, seek/page controls, hex write, and cursor decode.
                        ColumnLayout {
                            visible: canvas.activeTab === (canvas.keys.memory ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            spacing: 12 * canvas.boardUnit

                            Flow {
                                objectName: "debugEclipseMemSpaces"
                                Layout.fillWidth: true
                                spacing: 8 * canvas.boardUnit
                                Repeater {
                                    model: canvas.view.spaces ?? []
                                    delegate: Rectangle {
                                        id: bpMemSp
                                        required property var modelData
                                        readonly property bool current: (canvas.view.selectedSpace ?? "") === (bpMemSp.modelData.name ?? "")
                                        width: bpMemSpTxt.width + 22 * canvas.boardUnit
                                        height: 34 * canvas.boardUnit
                                        radius: 17 * canvas.boardUnit
                                        color: bpMemSp.current ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                        border.width: 1 * canvas.boardUnit
                                        border.color: bpMemSp.current ? Kit.Tokens.accent : ThemeInk.hairline
                                        CardLine {
                                            id: bpMemSpTxt
                                            anchors.centerIn: parent
                                            unit: canvas.boardUnit
                                            boardLine: true
                                            text: bpMemSp.modelData.name ?? ""
                                            size: 14
                                            weight: Font.Bold
                                            family: Kit.Tokens.faceCode
                                            color: bpMemSp.current ? Kit.Tokens.overAccent : Kit.Tokens.text
                                        }
                                        TapHandler { onTapped: canvas.debugModel.selectSpace(bpMemSp.modelData.name ?? "") }
                                    }
                                }
                            }

                            RowLayout {
                                objectName: "debugEclipseMemoryControls"
                                Layout.fillWidth: true
                                spacing: 10 * canvas.boardUnit
                                Rectangle {
                                    Layout.preferredWidth: 190 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: bpMemAddrField.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                                    TextField {
                                        id: bpMemAddrField
                                        objectName: "debugEclipseMemAddrInput"
                                        anchors.fill: parent
                                        leftPadding: 12 * canvas.boardUnit
                                        color: Kit.Tokens.text
                                        placeholderTextColor: ThemeInk.dim
                                        placeholderText: canvas.labels.memoryAddrPlaceholder ?? ""
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 15 * canvas.boardUnit
                                        background: Item {}
                                        onAccepted: canvas.debugModel.seekMemory(bpMemAddrField.text)
                                    }
                                }
                                Rectangle {
                                    objectName: "debugEclipseSeekBtn"
                                    Layout.preferredWidth: bpSeekLbl.width + 26 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine { id: bpSeekLbl; anchors.centerIn: parent; unit: canvas.boardUnit; boardLine: true; text: canvas.labels.seekBtn ?? ""; size: 15; color: Kit.Tokens.text }
                                    TapHandler { onTapped: canvas.debugModel.seekMemory(bpMemAddrField.text) }
                                }
                                Rectangle {
                                    Layout.preferredWidth: bpPrevLbl.width + 22 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine { id: bpPrevLbl; anchors.centerIn: parent; unit: canvas.boardUnit; boardLine: true; text: canvas.labels.prevPageBtn ?? ""; size: 14; family: Kit.Tokens.faceCode; color: Kit.Tokens.text }
                                    TapHandler { onTapped: canvas.debugModel.stepMemoryPage(-1) }
                                }
                                Rectangle {
                                    Layout.preferredWidth: bpNextLbl.width + 22 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine { id: bpNextLbl; anchors.centerIn: parent; unit: canvas.boardUnit; boardLine: true; text: canvas.labels.nextPageBtn ?? ""; size: 14; family: Kit.Tokens.faceCode; color: Kit.Tokens.text }
                                    TapHandler { onTapped: canvas.debugModel.stepMemoryPage(1) }
                                }
                                Item { Layout.fillWidth: true }
                                Rectangle {
                                    Layout.preferredWidth: 140 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: bpMemWriteField.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                                    TextField {
                                        id: bpMemWriteField
                                        objectName: "debugEclipseMemWriteInput"
                                        anchors.fill: parent
                                        leftPadding: 12 * canvas.boardUnit
                                        color: Kit.Tokens.text
                                        placeholderTextColor: ThemeInk.dim
                                        placeholderText: canvas.labels.writePlaceholder ?? ""
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 15 * canvas.boardUnit
                                        background: Item {}
                                        onAccepted: canvas.debugModel.writeMemory(canvas.view.memoryCursor?.addrHex ?? "", bpMemWriteField.text, 1)
                                    }
                                }
                                Rectangle {
                                    objectName: "debugEclipseMemWriteBtn"
                                    Layout.preferredWidth: bpWriteLbl.width + 26 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: Kit.Tokens.accent
                                    CardLine { id: bpWriteLbl; anchors.centerIn: parent; unit: canvas.boardUnit; boardLine: true; text: canvas.labels.writeBtn ?? ""; size: 15; weight: Font.Bold; color: Kit.Tokens.overAccent }
                                    TapHandler { onTapped: canvas.debugModel.writeMemory(canvas.view.memoryCursor?.addrHex ?? "", bpMemWriteField.text, 1) }
                                }
                            }

                            ListView {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                spacing: 6 * canvas.boardUnit
                                model: canvas.view.memoryRows ?? []
                                delegate: Row {
                                    id: bpHexRow
                                    required property int index
                                    required property var modelData
                                    spacing: 14 * canvas.boardUnit
                                    Text {
                                        text: bpHexRow.modelData.addr_hex ?? ""
                                        color: ThemeInk.corona
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 17 * canvas.boardUnit
                                    }
                                    Row {
                                        spacing: 6 * canvas.boardUnit
                                        Repeater {
                                            model: bpHexRow.modelData.hex_cells ?? []
                                            delegate: Text {
                                                id: bpHexCell
                                                required property int index
                                                required property string modelData
                                                readonly property int cellOff: bpHexRow.index * 16 + bpHexCell.index
                                                readonly property bool selected: (canvas.view.memoryCursor?.offset ?? 0) === bpHexCell.cellOff
                                                text: bpHexCell.modelData
                                                color: bpHexCell.selected ? Kit.Tokens.accent : Kit.Tokens.text
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: 17 * canvas.boardUnit
                                                font.weight: bpHexCell.selected ? Font.Bold : Font.Normal
                                                TapHandler {
                                                    onTapped: canvas.debugModel.selectMemoryCursor(bpHexCell.cellOff)
                                                }
                                            }
                                        }
                                    }
                                    Text {
                                        text: bpHexRow.modelData.ascii ?? ""
                                        color: Kit.Tokens.muted
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 17 * canvas.boardUnit
                                    }
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 16 * canvas.boardUnit
                                CardLine { unit: canvas.boardUnit; boardLine: true; text: canvas.labels.cursorHeading ?? ""; size: 15; color: Kit.Tokens.muted }
                                CardLine { unit: canvas.boardUnit; boardLine: true; text: canvas.view.memoryCursor?.addrHex ?? ""; size: 15; family: Kit.Tokens.faceCode; color: ThemeInk.corona }
                                CardLine { unit: canvas.boardUnit; boardLine: true; text: canvas.view.memoryCursor?.u8 ?? ""; size: 15; family: Kit.Tokens.faceCode; color: Kit.Tokens.text }
                                CardLine { unit: canvas.boardUnit; boardLine: true; text: canvas.view.memoryCursor?.u16le ?? ""; size: 15; family: Kit.Tokens.faceCode; color: Kit.Tokens.text }
                                CardLine { unit: canvas.boardUnit; boardLine: true; text: canvas.view.memoryCursor?.u32le ?? ""; size: 15; family: Kit.Tokens.faceCode; color: Kit.Tokens.text }
                                Item { Layout.fillWidth: true }
                            }
                        }

                        // CPU & Registers + Processor switcher + Register edit + Call Stack Panel.
                        ColumnLayout {
                            visible: canvas.activeTab === (canvas.keys.cpu ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            spacing: 12 * canvas.boardUnit

                            RowLayout {
                                objectName: "debugEclipseCpuControls"
                                Layout.fillWidth: true
                                spacing: 10 * canvas.boardUnit
                                Repeater {
                                    model: canvas.view.processors ?? []
                                    delegate: Rectangle {
                                        id: bpCpuChip
                                        required property var modelData
                                        readonly property bool current: (canvas.view.selectedCpu ?? 0) === (bpCpuChip.modelData.index ?? 0)
                                        Layout.preferredWidth: bpCpuTxt.width + 22 * canvas.boardUnit
                                        Layout.preferredHeight: 36 * canvas.boardUnit
                                        radius: 18 * canvas.boardUnit
                                        color: bpCpuChip.current ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                        border.width: 1 * canvas.boardUnit
                                        border.color: bpCpuChip.current ? Kit.Tokens.accent : ThemeInk.hairline
                                        CardLine { id: bpCpuTxt; anchors.centerIn: parent; unit: canvas.boardUnit; boardLine: true; text: bpCpuChip.modelData.name ?? ""; size: 14; weight: Font.Bold; family: Kit.Tokens.faceCode; color: bpCpuChip.current ? Kit.Tokens.overAccent : Kit.Tokens.text }
                                        TapHandler { onTapped: canvas.debugModel.selectCpu(bpCpuChip.modelData.index ?? 0) }
                                    }
                                }
                                Item { Layout.fillWidth: true }
                                Rectangle {
                                    Layout.preferredWidth: 110 * canvas.boardUnit
                                    Layout.preferredHeight: 38 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: bpRegNameField.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                                    TextField {
                                        id: bpRegNameField
                                        objectName: "debugEclipseRegNameInput"
                                        anchors.fill: parent
                                        leftPadding: 10 * canvas.boardUnit
                                        color: Kit.Tokens.text
                                        placeholderTextColor: ThemeInk.dim
                                        placeholderText: canvas.labels.regNamePlaceholder ?? ""
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 15 * canvas.boardUnit
                                        background: Item {}
                                    }
                                }
                                Rectangle {
                                    Layout.preferredWidth: 140 * canvas.boardUnit
                                    Layout.preferredHeight: 38 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: bpRegValField.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                                    TextField {
                                        id: bpRegValField
                                        objectName: "debugEclipseRegValInput"
                                        anchors.fill: parent
                                        leftPadding: 10 * canvas.boardUnit
                                        color: Kit.Tokens.text
                                        placeholderTextColor: ThemeInk.dim
                                        placeholderText: canvas.labels.regValPlaceholder ?? ""
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 15 * canvas.boardUnit
                                        background: Item {}
                                        onAccepted: canvas.debugModel.setRegister(bpRegNameField.text, bpRegValField.text)
                                    }
                                }
                                Rectangle {
                                    objectName: "debugEclipseSetRegBtn"
                                    Layout.preferredWidth: bpSetRegLbl.width + 24 * canvas.boardUnit
                                    Layout.preferredHeight: 38 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: Kit.Tokens.accent
                                    CardLine { id: bpSetRegLbl; anchors.centerIn: parent; unit: canvas.boardUnit; boardLine: true; text: canvas.labels.setRegBtn ?? ""; size: 15; weight: Font.Bold; color: Kit.Tokens.overAccent }
                                    TapHandler { onTapped: canvas.debugModel.setRegister(bpRegNameField.text, bpRegValField.text) }
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                spacing: 20 * canvas.boardUnit

                                ListView {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    clip: true
                                    spacing: 6 * canvas.boardUnit
                                    model: canvas.view.disasm ?? []
                                    delegate: Row {
                                        id: bpDisRow
                                        required property var modelData
                                        spacing: 14 * canvas.boardUnit
                                        Text {
                                            text: bpDisRow.modelData.addrHex ?? ""
                                            color: ThemeInk.corona
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 17 * canvas.boardUnit
                                        }
                                        Text {
                                            text: bpDisRow.modelData.mnemonic ?? ""
                                            color: Kit.Tokens.textStrong
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 17 * canvas.boardUnit
                                            font.weight: Font.Bold
                                        }
                                        Text {
                                            text: bpDisRow.modelData.operands ?? ""
                                            color: Kit.Tokens.text
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 17 * canvas.boardUnit
                                        }
                                    }
                                }

                                ColumnLayout {
                                    Layout.preferredWidth: 320 * canvas.boardUnit
                                    Layout.fillHeight: true
                                    spacing: 10 * canvas.boardUnit
                                    ListView {
                                        Layout.fillWidth: true
                                        Layout.fillHeight: true
                                        clip: true
                                        spacing: 6 * canvas.boardUnit
                                        model: canvas.view.registers ?? []
                                        delegate: Rectangle {
                                            id: bpRegRow
                                            required property var modelData
                                            width: ListView.view.width
                                            height: 32 * canvas.boardUnit
                                            radius: 8 * canvas.boardUnit
                                            color: ThemeInk.surfaceRaised
                                            RowLayout {
                                                anchors.fill: parent
                                                anchors.leftMargin: 10 * canvas.boardUnit
                                                anchors.rightMargin: 10 * canvas.boardUnit
                                                Text {
                                                    text: bpRegRow.modelData.name ?? ""
                                                    color: Kit.Tokens.muted
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: 16 * canvas.boardUnit
                                                }
                                                Item { Layout.fillWidth: true }
                                                Text {
                                                    text: bpRegRow.modelData.valueHex ?? ""
                                                    color: ThemeInk.corona
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: 16 * canvas.boardUnit
                                                }
                                            }
                                            TapHandler {
                                                onTapped: {
                                                    bpRegNameField.text = bpRegRow.modelData.name ?? ""
                                                    bpRegValField.text = bpRegRow.modelData.valueHex ?? ""
                                                }
                                            }
                                        }
                                    }
                                    ListView {
                                        Layout.fillWidth: true
                                        Layout.preferredHeight: 150 * canvas.boardUnit
                                        clip: true
                                        spacing: 4 * canvas.boardUnit
                                        model: canvas.view.callStack ?? []
                                        delegate: Text {
                                            id: bpStkRow
                                            required property var modelData
                                            text: bpStkRow.modelData.summary ?? ""
                                            color: Kit.Tokens.muted
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 14 * canvas.boardUnit
                                        }
                                    }
                                }
                            }
                        }

                        // Audio, DMA & Vectors Panel.
                        ColumnLayout {
                            visible: canvas.activeTab === (canvas.keys.audio ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            spacing: 12 * canvas.boardUnit
                            ListView {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                spacing: 6 * canvas.boardUnit
                                model: canvas.view.audioChannels ?? []
                                delegate: Rectangle {
                                    id: bpAudRow
                                    required property int index
                                    required property var modelData
                                    readonly property bool selected: (canvas.view.audioCursor ?? 0) === bpAudRow.index
                                    width: ListView.view.width
                                    height: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: bpAudRow.selected ? ThemeInk.glowWeak : ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: bpAudRow.selected ? ThemeInk.corona : ThemeInk.hairline
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 14 * canvas.boardUnit
                                        anchors.rightMargin: 14 * canvas.boardUnit
                                        Text {
                                            Layout.fillWidth: true
                                            text: bpAudRow.modelData.name ?? ""
                                            color: Kit.Tokens.text
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 17 * canvas.boardUnit
                                        }
                                        Text {
                                            text: (bpAudRow.modelData.muted ?? false) ? (canvas.labels.muteOn ?? "") : (canvas.labels.muteOff ?? "")
                                            color: (bpAudRow.modelData.muted ?? false) ? ThemeInk.error : ThemeInk.success
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 16 * canvas.boardUnit
                                        }
                                    }
                                    TapHandler {
                                        onTapped: canvas.debugModel.toggleChannelMute(bpAudRow.modelData.index ?? 0)
                                    }
                                }
                            }
                            ListView {
                                visible: (canvas.view.dmaChannels ?? []).length > 0
                                Layout.fillWidth: true
                                Layout.preferredHeight: 140 * canvas.boardUnit
                                clip: true
                                model: canvas.view.dmaChannels ?? []
                                delegate: Text {
                                    id: bpDmaRow
                                    required property var modelData
                                    text: bpDmaRow.modelData.summary ?? ""
                                    color: Kit.Tokens.muted
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 15 * canvas.boardUnit
                                }
                            }
                            ListView {
                                visible: (canvas.view.vectors ?? []).length > 0
                                Layout.fillWidth: true
                                Layout.preferredHeight: 140 * canvas.boardUnit
                                clip: true
                                model: canvas.view.vectors ?? []
                                delegate: Text {
                                    id: bpVecRow
                                    required property var modelData
                                    text: bpVecRow.modelData.summary ?? ""
                                    color: Kit.Tokens.muted
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 15 * canvas.boardUnit
                                }
                            }
                        }

                        // Breakpoints & Data Watches Panel with add/remove forms.
                        ColumnLayout {
                            objectName: "debugEclipseBpControls"
                            visible: canvas.activeTab === (canvas.keys.breakpoints ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            spacing: 12 * canvas.boardUnit

                            CardLine {
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.labels.bpHeading ?? ""
                                size: 22
                                color: ThemeInk.corona
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10 * canvas.boardUnit
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: bpAddrField.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                                    TextField {
                                        id: bpAddrField
                                        objectName: "debugEclipseBpInput"
                                        anchors.fill: parent
                                        leftPadding: 12 * canvas.boardUnit
                                        color: Kit.Tokens.text
                                        placeholderTextColor: ThemeInk.dim
                                        placeholderText: canvas.labels.bpPlaceholder ?? ""
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 15 * canvas.boardUnit
                                        background: Item {}
                                        onAccepted: canvas.debugModel.toggleBreakpoint(bpAddrField.text)
                                    }
                                }
                                Rectangle {
                                    objectName: "debugEclipseToggleBpBtn"
                                    Layout.preferredWidth: bpToggleLbl.width + 26 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: Kit.Tokens.accent
                                    CardLine { id: bpToggleLbl; anchors.centerIn: parent; unit: canvas.boardUnit; boardLine: true; text: canvas.labels.toggleBpBtn ?? ""; size: 15; weight: Font.Bold; color: Kit.Tokens.overAccent }
                                    TapHandler { onTapped: canvas.debugModel.toggleBreakpoint(bpAddrField.text) }
                                }
                            }

                            ListView {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                spacing: 6 * canvas.boardUnit
                                model: canvas.view.breakpoints?.code ?? []
                                delegate: Rectangle {
                                    id: bpCodeRow
                                    required property var modelData
                                    width: ListView.view.width
                                    height: 38 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 14 * canvas.boardUnit
                                        anchors.rightMargin: 14 * canvas.boardUnit
                                        Text {
                                            Layout.fillWidth: true
                                            text: bpCodeRow.modelData.summary ?? ""
                                            color: Kit.Tokens.text
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 16 * canvas.boardUnit
                                        }
                                        CardLine {
                                            unit: canvas.boardUnit
                                            boardLine: true
                                            text: canvas.labels.removeBtn ?? ""
                                            size: 14
                                            weight: Font.Bold
                                            color: ThemeInk.error
                                            TapHandler { onTapped: canvas.debugModel.toggleBreakpoint(bpCodeRow.modelData.addrHex ?? "") }
                                        }
                                    }
                                }
                            }

                            CardLine {
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.labels.watchHeading ?? ""
                                size: 22
                                color: ThemeInk.corona
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10 * canvas.boardUnit
                                Rectangle {
                                    Layout.preferredWidth: 160 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: bpWatchSpaceField.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                                    TextField {
                                        id: bpWatchSpaceField
                                        objectName: "debugEclipseWatchSpaceInput"
                                        anchors.fill: parent
                                        leftPadding: 12 * canvas.boardUnit
                                        color: Kit.Tokens.text
                                        placeholderTextColor: ThemeInk.dim
                                        placeholderText: canvas.labels.watchSpacePlaceholder ?? ""
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 15 * canvas.boardUnit
                                        background: Item {}
                                    }
                                }
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: bpWatchAddrField.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                                    TextField {
                                        id: bpWatchAddrField
                                        objectName: "debugEclipseWatchAddrInput"
                                        anchors.fill: parent
                                        leftPadding: 12 * canvas.boardUnit
                                        color: Kit.Tokens.text
                                        placeholderTextColor: ThemeInk.dim
                                        placeholderText: canvas.labels.watchAddrPlaceholder ?? ""
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 15 * canvas.boardUnit
                                        background: Item {}
                                        onAccepted: canvas.debugModel.addWatch(bpWatchSpaceField.text, bpWatchAddrField.text, 1)
                                    }
                                }
                                Rectangle {
                                    objectName: "debugEclipseAddWatchBtn"
                                    Layout.preferredWidth: bpAddWatchLbl.width + 26 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.coronaSoft
                                    CardLine { id: bpAddWatchLbl; anchors.centerIn: parent; unit: canvas.boardUnit; boardLine: true; text: canvas.labels.addWatchBtn ?? ""; size: 15; weight: Font.DemiBold; color: Kit.Tokens.text }
                                    TapHandler { onTapped: canvas.debugModel.addWatch(bpWatchSpaceField.text, bpWatchAddrField.text, 1) }
                                }
                            }

                            ListView {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                spacing: 6 * canvas.boardUnit
                                model: canvas.view.watches ?? []
                                delegate: Rectangle {
                                    id: bpWchRow
                                    required property var modelData
                                    width: ListView.view.width
                                    height: 38 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 14 * canvas.boardUnit
                                        anchors.rightMargin: 14 * canvas.boardUnit
                                        Text {
                                            Layout.fillWidth: true
                                            text: bpWchRow.modelData.summary ?? ""
                                            color: Kit.Tokens.text
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 16 * canvas.boardUnit
                                        }
                                        CardLine {
                                            unit: canvas.boardUnit
                                            boardLine: true
                                            text: canvas.labels.removeBtn ?? ""
                                            size: 14
                                            weight: Font.Bold
                                            color: ThemeInk.error
                                            TapHandler { onTapped: canvas.debugModel.removeWatch(bpWchRow.modelData.id ?? -1) }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Right handheld-readable Object Address & Parameter Readout Card.
                    Item {
                        width: 480 * canvas.boardUnit
                        height: stageArea.height

                        Rectangle {
                            anchors.fill: parent
                            radius: 24 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline
                        }

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 32 * canvas.boardUnit
                            spacing: 16 * canvas.boardUnit

                            CardLine {
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.labels.inspectorHeading ?? ""
                                size: 26
                                weight: Font.DemiBold
                                color: ThemeInk.corona
                            }

                            CardLine {
                                visible: !canvas.view.inspector
                                Layout.fillWidth: true
                                wrapMode: Text.WordWrap
                                unit: canvas.boardUnit
                                text: canvas.labels.noProbe ?? ""
                                size: 20
                                color: Kit.Tokens.muted
                            }

                            CardLine {
                                visible: Boolean(canvas.view.inspector)
                                Layout.fillWidth: true
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.view.inspector?.title ?? ""
                                size: 24
                                weight: Font.Bold
                                color: Kit.Tokens.text
                            }

                            RowLayout {
                                visible: Boolean(canvas.view.inspector)
                                Layout.fillWidth: true
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.labels.spaceLabel ?? ""
                                    size: 20
                                    color: Kit.Tokens.muted
                                }
                                Item { Layout.fillWidth: true }
                                Text {
                                    text: canvas.view.inspector?.space ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 22 * canvas.boardUnit
                                    font.weight: Font.Bold
                                }
                            }

                            RowLayout {
                                visible: Boolean(canvas.view.inspector)
                                Layout.fillWidth: true
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.labels.addrLabel ?? ""
                                    size: 20
                                    color: Kit.Tokens.muted
                                }
                                Item { Layout.fillWidth: true }
                                Text {
                                    text: canvas.view.inspector?.addr_hex ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 22 * canvas.boardUnit
                                    font.weight: Font.Bold
                                }
                            }

                            RowLayout {
                                visible: Boolean(canvas.view.inspector) && (canvas.view.inspector?.physical_text ?? "").length > 0
                                Layout.fillWidth: true
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.labels.physLabel ?? ""
                                    size: 18
                                    color: Kit.Tokens.muted
                                }
                                Item { Layout.fillWidth: true }
                                Text {
                                    text: canvas.view.inspector?.physical_text ?? ""
                                    color: Kit.Tokens.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 18 * canvas.boardUnit
                                }
                            }

                            CardLine {
                                visible: Boolean(canvas.view.inspector) && (canvas.view.inspector?.summary ?? "").length > 0
                                Layout.fillWidth: true
                                wrapMode: Text.WordWrap
                                unit: canvas.boardUnit
                                text: canvas.view.inspector?.summary ?? ""
                                size: 18
                                color: Kit.Tokens.text
                            }

                            Repeater {
                                model: canvas.view.inspector?.details ?? []
                                delegate: RowLayout {
                                    id: bpDetRow
                                    required property var modelData
                                    Layout.fillWidth: true
                                    CardLine {
                                        unit: canvas.boardUnit
                                        text: bpDetRow.modelData[0] ?? ""
                                        size: 17
                                        color: Kit.Tokens.muted
                                    }
                                    Item { Layout.fillWidth: true }
                                    Text {
                                        text: bpDetRow.modelData[1] ?? ""
                                        color: Kit.Tokens.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 17 * canvas.boardUnit
                                    }
                                }
                            }

                            RowLayout {
                                visible: Boolean(canvas.view.inspector)
                                Layout.fillWidth: true
                                spacing: 12 * canvas.boardUnit
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 42 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: Kit.Tokens.accent
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        text: canvas.labels.jumpMemBtn ?? ""
                                        size: 16
                                        weight: Font.Bold
                                        color: Kit.Tokens.overAccent
                                    }
                                    TapHandler {
                                        onTapped: canvas.debugModel.jumpToObjectMemory()
                                    }
                                }
                                Rectangle {
                                    visible: (canvas.view.inspector?.alt_space ?? "").length > 0
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 42 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        text: canvas.labels.tileJumpBtn ?? ""
                                        size: 16
                                        weight: Font.Bold
                                        color: ThemeInk.corona
                                    }
                                    TapHandler {
                                        onTapped: canvas.debugModel.jumpToObjectAltMemory()
                                    }
                                }
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 42 * canvas.boardUnit
                                    radius: 10 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        text: canvas.labels.watchBtn ?? ""
                                        size: 16
                                        color: Kit.Tokens.text
                                    }
                                    TapHandler {
                                        onTapped: canvas.debugModel.watchObjectAddress()
                                    }
                                }
                            }

                            Item { Layout.fillHeight: true }
                        }
                    }
                }
            }

            // Bottom Help Bar.
            Item {
                x: 96 * canvas.boardUnit
                y: canvas.height - 78 * canvas.boardUnit
                width: canvas.stageWidth
                height: 38 * canvas.boardUnit

                EclipseBoardHelpBar {
                    objectName: "debugEclipseHelp"
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    controller: frame.controller
                    padFamily: canvas.padFamily
                    unit: canvas.boardUnit
                    entriesJson: canvas.debugModel.footerHelp
                }
            }
        }
    }
}
