pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Desktop Face System Telemetry & Core Debug Workbench (view 3 or docked inside DesktopPlaying).
Item {
    id: root
    objectName: "desktopDebug"
    required property DebugWorkbenchModel debugModel
    required property SysTelemetryModel telemetry
    required property SessionModel session
    required property DesktopModel model
    required property real px
    property bool dockedMode: false
    signal backRequested()

    readonly property var view: JSON.parse(root.debugModel.viewJson)
    readonly property var tel: JSON.parse(root.telemetry.snapshotJson)
    readonly property var stackHealth: JSON.parse(root.debugModel.stackHealthJson)
    readonly property var labels: root.view.labels ?? root.emptyObj
    readonly property var keys: root.view.keys ?? root.emptyObj
    readonly property var ops: root.view.ops ?? root.emptyObj
    readonly property var telLabels: root.tel.labels ?? root.emptyObj
    readonly property var hostTel: root.tel.host ?? root.emptyObj
    readonly property var procTel: root.tel.process ?? root.emptyObj
    readonly property var emptyObj: JSON.parse(root.emptyObjJson)
    readonly property string emptyObjJson: root.debugModel.emptyObjectJson
    readonly property string activeTab: root.view.activeTab ?? ""
    readonly property bool hasSession: root.view.hasSession ?? false
    readonly property string panelNotice: root.view.panelNotice ?? ""
    readonly property string problemText: root.debugModel.problem.length > 0 ? root.debugModel.problem : root.telemetry.problem

    component InspectorMetaRow: RowLayout {
        id: metaRow
        property string labelText: ""
        property string valueText: ""
        property color valueColor: ThemeInk.textStrong
        property int valueMinPx: 11
        property int valueScalePx: 12

        Layout.fillWidth: true
        Text {
            text: metaRow.labelText
            color: ThemeInk.dim
            font.family: Kit.Tokens.faceInterface
            font.pixelSize: Math.max(11, Math.round(12 * root.px))
        }
        Item { Layout.fillWidth: true }
        Text {
            text: metaRow.valueText
            color: metaRow.valueColor
            font.family: Kit.Tokens.faceCode
            font.pixelSize: Math.max(metaRow.valueMinPx, Math.round(metaRow.valueScalePx * root.px))
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Kit.Tokens.voidFill
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Workbench top toolbar: Console/Core badge, execution step controls, auto-refresh, and live telemetry pill.
        Rectangle {
            id: toolbar
            objectName: "desktopDebugToolbar"
            Layout.fillWidth: true
            Layout.preferredHeight: Math.round(46 * root.px)
            color: ThemeInk.glassStrong
            border.width: 1
            border.color: ThemeInk.hairline

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Math.round(12 * root.px)
                anchors.rightMargin: Math.round(12 * root.px)
                spacing: Math.round(6 * root.px)

                Rectangle {
                    Layout.preferredHeight: Math.round(26 * root.px)
                    Layout.preferredWidth: Math.min(Math.round(180 * root.px), sysBadgeTxt.implicitWidth + Math.round(18 * root.px))
                    Layout.maximumWidth: Math.round(180 * root.px)
                    radius: height / 2
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.coronaSoft
                    clip: true
                    Text {
                        id: sysBadgeTxt
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.margins: Math.round(9 * root.px)
                        elide: Text.ElideRight
                        text: root.view.headerBadge ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        font.weight: Kit.Tokens.weightTitle
                    }
                }

                Rectangle {
                    Layout.preferredHeight: Math.round(24 * root.px)
                    radius: height / 2
                    color: (root.view.paused ?? false) ? ThemeInk.attentionFill : root.hasSession ? ThemeInk.successFill : ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: (root.view.paused ?? false) ? ThemeInk.attention : root.hasSession ? ThemeInk.success : ThemeInk.hairline
                    implicitWidth: runBadgeTxt.implicitWidth + Math.round(14 * root.px)
                    Text {
                        id: runBadgeTxt
                        anchors.centerIn: parent
                        text: root.view.runBadge ?? ""
                        color: (root.view.paused ?? false) ? ThemeInk.attention : root.hasSession ? ThemeInk.success : ThemeInk.muted
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(9, Math.round(10 * root.px))
                        font.weight: Kit.Tokens.weightTitle
                    }
                }

                DesktopDebugButton {
                    visible: root.hasSession
                    px: root.px
                    padX: 14
                    borderWidth: 0
                    fillColor: Kit.Tokens.accent
                    textColor: Kit.Tokens.overAccent
                    fontWeight: Kit.Tokens.weightTitle
                    text: (root.view.paused ?? false) ? (root.labels.resumeBtn ?? "") : (root.labels.pauseBtn ?? "")
                    onActivated: root.debugModel.runControl((root.view.paused ?? false) ? (root.ops.resume ?? "") : (root.ops.pause ?? ""))
                }

                DesktopDebugButton {
                    visible: root.hasSession && !root.dockedMode
                    px: root.px
                    text: root.labels.stepBtn ?? ""
                    onActivated: root.debugModel.runControl(root.ops.step ?? "")
                }

                DesktopDebugButton {
                    visible: root.hasSession && !root.dockedMode
                    px: root.px
                    text: root.labels.stepOverBtn ?? ""
                    onActivated: root.debugModel.runControl(root.ops.stepOver ?? "")
                }

                DesktopDebugButton {
                    visible: root.hasSession && !root.dockedMode
                    px: root.px
                    text: root.labels.stepOutBtn ?? ""
                    onActivated: root.debugModel.runControl(root.ops.stepOut ?? "")
                }

                DesktopDebugButton {
                    visible: root.hasSession && !root.dockedMode
                    px: root.px
                    text: root.labels.stepFrameBtn ?? ""
                    onActivated: root.debugModel.runControl(root.ops.stepFrame ?? "")
                }

                DesktopDebugButton {
                    px: root.px
                    text: root.labels.refreshBtn ?? ""
                    onActivated: root.debugModel.refresh()
                }

                DesktopDebugButton {
                    px: root.px
                    fillColor: root.debugModel.autoRefresh ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                    borderColor: root.debugModel.autoRefresh ? Kit.Tokens.accent : ThemeInk.hairline
                    textColor: root.debugModel.autoRefresh ? Kit.Tokens.overAccent : ThemeInk.text
                    text: root.debugModel.autoRefresh ? (root.labels.autoRefreshOn ?? "") : (root.labels.autoRefreshOff ?? "")
                    onActivated: root.debugModel.autoRefresh = !root.debugModel.autoRefresh
                }

                Item {
                    Layout.fillWidth: true
                }

                Rectangle {
                    visible: !root.dockedMode && ((root.tel.compactPill ?? "").length > 0)
                    Layout.preferredHeight: Math.round(26 * root.px)
                    Layout.preferredWidth: telPillTxt.implicitWidth + Math.round(18 * root.px)
                    radius: height / 2
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline
                    Text {
                        id: telPillTxt
                        objectName: "desktopDebugTelemetryPill"
                        anchors.centerIn: parent
                        text: root.tel.compactPill ?? ""
                        color: ThemeInk.muted
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                }

                DesktopDebugButton {
                    visible: root.dockedMode
                    px: root.px
                    padX: 14
                    borderColor: ThemeInk.pillBorder
                    text: root.labels.fullViewBtn ?? ""
                    onActivated: root.debugModel.fullViewRequested()
                }

                DesktopDebugButton {
                    visible: root.dockedMode
                    px: root.px
                    padX: 14
                    textColor: ThemeInk.muted
                    text: root.labels.dockCloseBtn ?? ""
                    onActivated: root.model.debugDocked = false
                }

                DesktopDebugButton {
                    objectName: "desktopDebugBack"
                    visible: !root.dockedMode
                    px: root.px
                    padX: 14
                    text: root.labels.backBtn ?? ""
                    onActivated: root.backRequested()
                }
            }
        }

        // Visible problem banner when a session/telemetry/debug action fails.
        Rectangle {
            objectName: "desktopDebugProblemBanner"
            visible: root.problemText.length > 0
            Layout.fillWidth: true
            Layout.preferredHeight: Math.round(34 * root.px)
            color: Qt.alpha(ThemeInk.error, 0.16)
            border.width: 1
            border.color: ThemeInk.error
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Math.round(12 * root.px)
                anchors.rightMargin: Math.round(12 * root.px)
                Text {
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: root.problemText
                    color: ThemeInk.error
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(11, Math.round(12 * root.px))
                }
                DesktopDebugButton {
                    px: root.px
                    btnHeight: 22
                    cornerRadius: 5
                    padX: 10
                    borderWidth: 0
                    textColor: ThemeInk.text
                    text: root.labels.dismissBtn ?? ""
                    onActivated: root.debugModel.clearProblem()
                }
            }
        }

        // 3-Zone Workbench Body: Left dynamic nav rail, Center panel, Right Object Inspector.
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            // Left dynamic panel rail.
            Rectangle {
                id: navRail
                objectName: "desktopDebugNav"
                Layout.fillHeight: true
                Layout.preferredWidth: root.dockedMode ? Math.round(136 * root.px) : Math.round(180 * root.px)
                color: ThemeInk.glass
                border.width: 1
                border.color: ThemeInk.hairline

                ListView {
                    anchors.fill: parent
                    anchors.margins: Math.round(8 * root.px)
                    spacing: Math.round(4 * root.px)
                    model: root.view.tabs ?? []
                    delegate: Rectangle {
                        id: railBtn
                        required property var modelData
                        readonly property bool active: root.activeTab === (railBtn.modelData.id ?? "")
                        readonly property bool supported: railBtn.modelData.supported ?? true
                        width: ListView.view.width
                        height: Math.round(34 * root.px)
                        radius: Math.round(8 * root.px)
                        opacity: railBtn.supported ? 1.0 : 0.45
                        color: railBtn.active ? Kit.Tokens.accent : "transparent"
                        border.width: railBtn.active ? 0 : 1
                        border.color: railBtn.active ? "transparent" : ThemeInk.hairline

                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.leftMargin: Math.round(10 * root.px)
                            anchors.right: parent.right
                            anchors.rightMargin: Math.round(8 * root.px)
                            elide: Text.ElideRight
                            text: railBtn.modelData.label ?? ""
                            color: railBtn.active ? Kit.Tokens.overAccent : ThemeInk.textStrong
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * root.px))
                            font.weight: railBtn.active ? Kit.Tokens.weightTitle : Kit.Tokens.weightSentence
                        }

                        TapHandler {
                            onTapped: root.debugModel.selectTab(railBtn.modelData.id ?? "")
                        }
                    }
                }
            }

            // Center Panel Area.
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                // Panel notice card for unexposed capabilities or idle session.
                Rectangle {
                    visible: root.panelNotice.length > 0 && root.activeTab !== (root.keys.telemetry ?? "") && root.activeTab !== (root.keys.stack ?? "") && root.activeTab !== (root.keys.cli ?? "")
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 48, Math.round(460 * root.px))
                    height: noticeCol.implicitHeight + Math.round(36 * root.px)
                    radius: Math.round(12 * root.px)
                    color: ThemeInk.glass
                    border.width: 1
                    border.color: ThemeInk.hairline

                    ColumnLayout {
                        id: noticeCol
                        anchors.fill: parent
                        anchors.margins: Math.round(18 * root.px)
                        spacing: Math.round(8 * root.px)
                        Text {
                            objectName: "desktopDebugPanelNotice"
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.WordWrap
                            text: root.panelNotice
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(12, Math.round(14 * root.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                    }
                }

                DesktopDebugStackPanel {
                    anchors.fill: parent
                    host: root
                }

                DesktopDebugTelemetryPanels {
                    anchors.fill: parent
                    host: root
                }

                DesktopDebugVisualPanels {
                    anchors.fill: parent
                    host: root
                }

                DesktopDebugCpuMemPanels {
                    anchors.fill: parent
                    host: root
                }

                DesktopDebugTraceBusPanels {
                    anchors.fill: parent
                    host: root
                }

                DesktopDebugUnitsCliPanels {
                    anchors.fill: parent
                    host: root
                }
            }

            // Right Object Inspector Pane (always visible on hardware tabs in full Desktop view).
            Rectangle {
                id: objInspector
                objectName: "desktopDebugInspector"
                visible: !root.dockedMode && root.activeTab !== (root.keys.telemetry ?? "") && root.activeTab !== (root.keys.stack ?? "") && root.activeTab !== (root.keys.cli ?? "")
                Layout.fillHeight: true
                Layout.preferredWidth: Math.round(290 * root.px)
                color: ThemeInk.glass
                border.width: 1
                border.color: ThemeInk.hairline

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(10 * root.px)

                    Text {
                        text: root.labels.inspectorHeading ?? ""
                        color: ThemeInk.muted
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        font.weight: Kit.Tokens.weightWordmark
                        font.letterSpacing: 1.1
                    }

                    Text {
                        visible: !root.view.inspector
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: root.labels.noProbe ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                    }

                    ColumnLayout {
                        visible: Boolean(root.view.inspector)
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)

                        Text {
                            Layout.fillWidth: true
                            text: root.view.inspector?.title ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(13, Math.round(15 * root.px))
                            font.weight: Kit.Tokens.weightTitle
                        }

                        InspectorMetaRow {
                            labelText: root.labels.spaceLabel ?? ""
                            valueText: root.view.inspector?.space ?? ""
                            valueColor: ThemeInk.corona
                        }

                        InspectorMetaRow {
                            labelText: root.labels.addrLabel ?? ""
                            valueText: root.view.inspector?.addr_hex ?? ""
                        }

                        InspectorMetaRow {
                            visible: (root.view.inspector?.physical_text ?? "").length > 0
                            labelText: root.labels.physLabel ?? ""
                            valueText: root.view.inspector?.physical_text ?? ""
                            valueColor: ThemeInk.muted
                            valueMinPx: 10
                            valueScalePx: 11
                        }

                        Text {
                            visible: (root.view.inspector?.summary ?? "").length > 0
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: root.view.inspector?.summary ?? ""
                            color: ThemeInk.text
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }

                        Repeater {
                            model: root.view.inspector?.details ?? []
                            delegate: RowLayout {
                                id: deskDetRow
                                required property var modelData
                                Layout.fillWidth: true
                                Text {
                                    text: deskDetRow.modelData[0] ?? ""
                                    color: ThemeInk.dim
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                Item { Layout.fillWidth: true }
                                Text {
                                    text: deskDetRow.modelData[1] ?? ""
                                    color: ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Math.round(8 * root.px)
                            DesktopDebugButton {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                px: root.px
                                btnHeight: 30
                                cornerRadius: 7
                                borderWidth: 0
                                fillColor: Kit.Tokens.accent
                                textColor: Kit.Tokens.overAccent
                                fontWeight: Kit.Tokens.weightTitle
                                text: root.labels.jumpMemBtn ?? ""
                                onActivated: root.debugModel.jumpToObjectMemory()
                            }
                            DesktopDebugButton {
                                visible: (root.view.inspector?.alt_space ?? "").length > 0
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                px: root.px
                                btnHeight: 30
                                cornerRadius: 7
                                textColor: ThemeInk.corona
                                fontWeight: Kit.Tokens.weightTitle
                                text: root.labels.tileJumpBtn ?? ""
                                onActivated: root.debugModel.jumpToObjectAltMemory()
                            }
                            DesktopDebugButton {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 1
                                px: root.px
                                btnHeight: 30
                                cornerRadius: 7
                                text: root.labels.watchBtn ?? ""
                                onActivated: root.debugModel.watchObjectAddress()
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }
                }
            }
        }
    }
}
