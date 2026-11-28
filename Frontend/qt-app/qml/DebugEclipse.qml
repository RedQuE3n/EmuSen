pragma ComponentBehavior: Bound
import QtQuick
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
    readonly property var telLabels: canvas.tel.labels ?? canvas.emptyObj
    readonly property var hostTel: canvas.tel.host ?? canvas.emptyObj
    readonly property var procTel: canvas.tel.process ?? canvas.emptyObj
    readonly property string activeTab: canvas.view.activeTab ?? ""
    readonly property bool hasSession: canvas.view.hasSession ?? false
    readonly property string panelNotice: canvas.view.panelNotice ?? ""
    readonly property real stageWidth: canvas.width - 192 * canvas.boardUnit

    signal backRequested()
    signal focusActive()
    onFocusActive: mainFocus.forceActiveFocus()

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
        controller.actionLines: canvas.debugModel.actionLines

        Connections {
            target: frame.controller
            function onBackDeclined() { canvas.backRequested() }
        }
        Connections {
            target: canvas.debugModel
            function onBackRequested() { canvas.backRequested() }
        }
        Connections {
            target: frame.controller
            function onActionInvoked(key) { canvas.debugModel.handleAction(key) }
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
                fields: [
                    Kit.BackdropField {
                        x: 1120 * canvas.boardUnit
                        y: -260 * canvas.boardUnit
                        width: 1080 * canvas.boardUnit
                        height: 860 * canvas.boardUnit
                        color: ThemeInk.backdropGlow
                        blur: 160 * canvas.boardUnit
                        opacity: 0.34
                    },
                    Kit.BackdropField {
                        x: -260 * canvas.boardUnit
                        y: 720 * canvas.boardUnit
                        width: 900 * canvas.boardUnit
                        height: Kit.CanvasUnits.designHeight * canvas.boardUnit
                        color: ThemeInk.backdropHalo
                        blur: 170 * canvas.boardUnit
                        opacity: 0.24
                    }
                ]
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
                spacing: 12 * canvas.boardUnit

                Repeater {
                    model: canvas.view.tabs ?? []
                    delegate: Item {
                        id: tabItem
                        required property var modelData
                        readonly property bool active: canvas.activeTab === (tabItem.modelData.id ?? "")
                        readonly property bool supported: tabItem.modelData.supported ?? true
                        objectName: "debugEclipseTab." + (tabItem.modelData.id ?? "")
                        width: tabText.width + 36 * canvas.boardUnit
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
                            size: 18
                            weight: tabItem.active ? Font.Bold : Font.Normal
                            color: tabItem.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }

                        TapHandler {
                            onTapped: canvas.debugModel.selectTab(tabItem.modelData.id ?? "")
                        }
                    }
                }
            }

            // Main Stage Area.
            Item {
                id: stageArea
                x: 96 * canvas.boardUnit
                y: 192 * canvas.boardUnit
                width: canvas.stageWidth
                height: canvas.height - 292 * canvas.boardUnit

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

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 32 * canvas.boardUnit
                            spacing: 16 * canvas.boardUnit

                            CardLine {
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.telLabels.hostHeading ?? ""
                                size: 28
                                weight: Font.DemiBold
                                color: ThemeInk.corona
                            }

                            CardLine {
                                Layout.fillWidth: true
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.hostTel.cpuModel ?? ""
                                size: 22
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
                                    size: 19
                                    color: Kit.Tokens.muted
                                }
                                Item { Layout.fillWidth: true }
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.hostTel.cpuPctText ?? ""
                                    size: 20
                                    weight: Font.Bold
                                    color: Kit.Tokens.text
                                }
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 10 * canvas.boardUnit
                                radius: 5 * canvas.boardUnit
                                color: ThemeInk.track
                                Rectangle {
                                    width: parent.width * (canvas.hostTel.cpuRatio ?? 0)
                                    height: parent.height
                                    radius: 5 * canvas.boardUnit
                                    color: Kit.Tokens.accent
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.telLabels.memLabel ?? ""
                                    size: 19
                                    color: Kit.Tokens.muted
                                }
                                Item { Layout.fillWidth: true }
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.hostTel.memText ?? ""
                                    size: 19
                                    color: Kit.Tokens.text
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                CardLine {
                                    Layout.fillWidth: true
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.hostTel.gpuName ?? ""
                                    size: 19
                                    color: Kit.Tokens.text
                                    elide: Text.ElideRight
                                }
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.hostTel.gpuBusyText ?? ""
                                    size: 19
                                    color: ThemeInk.corona
                                }
                            }

                            Item { Layout.fillHeight: true }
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

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 32 * canvas.boardUnit
                            spacing: 16 * canvas.boardUnit

                            RowLayout {
                                Layout.fillWidth: true
                                CardLine {
                                    Layout.fillWidth: true
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.telLabels.processHeading ?? ""
                                    size: 28
                                    weight: Font.DemiBold
                                    color: ThemeInk.corona
                                }
                                Rectangle {
                                    visible: canvas.procTel.singleCoreBound ?? false
                                    Layout.preferredWidth: bpScbTxt.width + 24 * canvas.boardUnit
                                    Layout.preferredHeight: 32 * canvas.boardUnit
                                    radius: 16 * canvas.boardUnit
                                    color: ThemeInk.attentionFill
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.attention
                                    CardLine {
                                        id: bpScbTxt
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.telLabels.singleCoreBadge ?? ""
                                        size: 15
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
                                    size: 19
                                    color: Kit.Tokens.muted
                                }
                                Item { Layout.fillWidth: true }
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.procTel.cpuOneCoreText ?? ""
                                    size: 20
                                    weight: Font.Bold
                                    color: Kit.Tokens.text
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.telLabels.procMemLabel ?? ""
                                    size: 19
                                    color: Kit.Tokens.muted
                                }
                                Item { Layout.fillWidth: true }
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.procTel.rssText ?? ""
                                    size: 19
                                    color: Kit.Tokens.text
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.telLabels.writableTotalLabel ?? ""
                                    size: 19
                                    color: Kit.Tokens.muted
                                }
                                Item { Layout.fillWidth: true }
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.procTel.writableTotalText ?? ""
                                    size: 19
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
                                    size: 18
                                    color: ThemeInk.dim
                                }
                                Item { Layout.fillWidth: true }
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.procTel.gamesRefText ?? ""
                                    size: 18
                                    color: Kit.Tokens.muted
                                }
                            }

                            Item { Layout.fillHeight: true }
                        }
                    }
                }

                // Hardware Inspector Stage (Tiles / Sprites / Tilemaps / Palettes / Memory / CPU).
                Row {
                    visible: canvas.panelNotice.length === 0 && canvas.activeTab !== (canvas.keys.telemetry ?? "") && canvas.activeTab !== (canvas.keys.cli ?? "")
                    anchors.fill: parent
                    spacing: 28 * canvas.boardUnit

                    // Left crisp canvas / listing.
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

                        Image {
                            visible: canvas.activeTab === (canvas.keys.tiles ?? "")
                            anchors.centerIn: parent
                            width: parent.width - 48 * canvas.boardUnit
                            height: parent.height - 48 * canvas.boardUnit
                            fillMode: Image.PreserveAspectFit
                            smooth: false
                            asynchronous: false
                            source: canvas.view.tileImageUrl ?? ""
                        }

                        ListView {
                            visible: canvas.activeTab === (canvas.keys.memory ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            clip: true
                            spacing: 6 * canvas.boardUnit
                            model: canvas.view.memoryRows ?? []
                            delegate: Row {
                                id: bpHexRow
                                required property var modelData
                                spacing: 18 * canvas.boardUnit
                                Text {
                                    text: bpHexRow.modelData.addr_hex ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 18 * canvas.boardUnit
                                }
                                Text {
                                    text: bpHexRow.modelData.ascii ?? ""
                                    color: Kit.Tokens.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 18 * canvas.boardUnit
                                }
                            }
                        }

                        ListView {
                            visible: canvas.activeTab === (canvas.keys.cpu ?? "")
                            anchors.fill: parent
                            anchors.margins: 24 * canvas.boardUnit
                            clip: true
                            spacing: 6 * canvas.boardUnit
                            model: canvas.view.disasm ?? []
                            delegate: Row {
                                id: bpDisRow
                                required property var modelData
                                spacing: 18 * canvas.boardUnit
                                Text {
                                    text: String(bpDisRow.modelData.address ?? 0)
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 18 * canvas.boardUnit
                                }
                                Text {
                                    text: bpDisRow.modelData.mnemonic ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 18 * canvas.boardUnit
                                    font.weight: Font.Bold
                                }
                                Text {
                                    text: bpDisRow.modelData.operands ?? ""
                                    color: Kit.Tokens.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 18 * canvas.boardUnit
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
