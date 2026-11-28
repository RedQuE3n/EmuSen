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

    readonly property var view: JSON.parse(root.debugModel.viewJson)
    readonly property var tel: JSON.parse(root.telemetry.snapshotJson)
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

    Rectangle {
        anchors.fill: parent
        color: Kit.Tokens.voidFill
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Workbench top toolbar: Console/Core badge, execution step controls, and live telemetry pill.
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
                spacing: Math.round(8 * root.px)

                Rectangle {
                    Layout.preferredHeight: Math.round(26 * root.px)
                    radius: height / 2
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.coronaSoft
                    implicitWidth: sysBadgeTxt.implicitWidth + Math.round(18 * root.px)
                    Text {
                        id: sysBadgeTxt
                        anchors.centerIn: parent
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

                Rectangle {
                    visible: root.hasSession
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: Kit.Tokens.accent
                    implicitWidth: pauseBtnTxt.implicitWidth + Math.round(16 * root.px)
                    Text {
                        id: pauseBtnTxt
                        anchors.centerIn: parent
                        text: (root.view.paused ?? false) ? (root.labels.resumeBtn ?? "") : (root.labels.pauseBtn ?? "")
                        color: Kit.Tokens.overAccent
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        font.weight: Kit.Tokens.weightTitle
                    }
                    TapHandler {
                        onTapped: root.debugModel.runControl((root.view.paused ?? false) ? (root.ops.resume ?? "") : (root.ops.pause ?? ""))
                    }
                }

                Rectangle {
                    visible: root.hasSession && !root.dockedMode
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline
                    implicitWidth: stepBtnTxt.implicitWidth + Math.round(14 * root.px)
                    Text {
                        id: stepBtnTxt
                        anchors.centerIn: parent
                        text: root.labels.stepBtn ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.debugModel.runControl(root.ops.step ?? "")
                    }
                }

                Rectangle {
                    visible: root.hasSession && !root.dockedMode
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline
                    implicitWidth: stepFrameTxt.implicitWidth + Math.round(14 * root.px)
                    Text {
                        id: stepFrameTxt
                        anchors.centerIn: parent
                        text: root.labels.stepFrameBtn ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.debugModel.runControl(root.ops.stepFrame ?? "")
                    }
                }

                Rectangle {
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline
                    implicitWidth: refBtnTxt.implicitWidth + Math.round(14 * root.px)
                    Text {
                        id: refBtnTxt
                        anchors.centerIn: parent
                        text: root.labels.refreshBtn ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.debugModel.refresh()
                    }
                }

                Item {
                    Layout.fillWidth: true
                }

                Rectangle {
                    visible: !root.dockedMode && (root.telemetry.summaryPill.length > 0)
                    Layout.preferredHeight: Math.round(26 * root.px)
                    radius: height / 2
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline
                    implicitWidth: telPillTxt.implicitWidth + Math.round(16 * root.px)
                    Text {
                        id: telPillTxt
                        objectName: "desktopDebugTelemetryPill"
                        anchors.centerIn: parent
                        text: root.telemetry.summaryPill
                        color: ThemeInk.muted
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                }

                Rectangle {
                    visible: root.dockedMode
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.pillBorder
                    implicitWidth: fullBtnTxt.implicitWidth + Math.round(14 * root.px)
                    Text {
                        id: fullBtnTxt
                        anchors.centerIn: parent
                        text: root.labels.fullViewBtn ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.debugModel.fullViewRequested()
                    }
                }

                Rectangle {
                    visible: root.dockedMode
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline
                    implicitWidth: dockCloseTxt.implicitWidth + Math.round(14 * root.px)
                    Text {
                        id: dockCloseTxt
                        anchors.centerIn: parent
                        text: root.labels.dockCloseBtn ?? ""
                        color: ThemeInk.muted
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.model.debugDocked = false
                    }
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
                Layout.preferredWidth: Math.round((root.dockedMode ? 156 : 204) * root.px)
                color: ThemeInk.glass
                border.width: 1
                border.color: ThemeInk.hairline

                ListView {
                    anchors.fill: parent
                    anchors.margins: Math.round(10 * root.px)
                    spacing: Math.round(4 * root.px)
                    clip: true
                    model: root.view.tabs ?? []
                    delegate: Rectangle {
                        id: railBtn
                        required property var modelData
                        readonly property bool active: root.activeTab === (railBtn.modelData.id ?? "")
                        readonly property bool supported: railBtn.modelData.supported ?? true
                        width: ListView.view.width
                        height: Math.round(34 * root.px)
                        radius: Math.round(7 * root.px)
                        color: railBtn.active ? ThemeInk.glowWeak : railHover.hovered ? ThemeInk.surfaceRaised : "transparent"
                        border.width: railBtn.active ? 1 : 0
                        border.color: ThemeInk.coronaSoft
                        opacity: railBtn.supported ? 1.0 : 0.48

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Math.round(10 * root.px)
                            anchors.rightMargin: Math.round(10 * root.px)
                            Text {
                                Layout.fillWidth: true
                                text: railBtn.modelData.label ?? ""
                                elide: Text.ElideRight
                                color: railBtn.active ? ThemeInk.textStrong : ThemeInk.text
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                font.weight: railBtn.active ? Kit.Tokens.weightTitle : Kit.Tokens.weightSentence
                            }
                        }

                        HoverHandler {
                            id: railHover
                        }

                        TapHandler {
                            onTapped: root.debugModel.selectTab(railBtn.modelData.id ?? "")
                        }
                    }
                }
            }

            // Center Dynamic Panel Area.
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                // Notice overlay when a panel is unexposed or no session is active (for non-telemetry/non-cli tabs).
                Rectangle {
                    visible: root.panelNotice.length > 0 && root.activeTab !== (root.keys.telemetry ?? "") && root.activeTab !== (root.keys.cli ?? "")
                    anchors.centerIn: parent
                    width: Math.min(parent.width - Math.round(48 * root.px), Math.round(520 * root.px))
                    height: noticeCol.implicitHeight + Math.round(40 * root.px)
                    radius: Math.round(14 * root.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline

                    ColumnLayout {
                        id: noticeCol
                        anchors.centerIn: parent
                        width: parent.width - Math.round(40 * root.px)
                        spacing: Math.round(8 * root.px)
                        Text {
                            objectName: "desktopDebugPanelNotice"
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            horizontalAlignment: Text.AlignHCenter
                            text: root.panelNotice
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(13, Math.round(15 * root.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                    }
                }

                // Panel 1: System & EmuSen Telemetry (always active even with no game running).
                Flickable {
                    id: telScroll
                    objectName: "desktopDebugTelemetryView"
                    visible: root.activeTab === (root.keys.telemetry ?? "")
                    anchors.fill: parent
                    anchors.margins: Math.round(16 * root.px)
                    contentHeight: telGrid.implicitHeight
                    clip: true

                    GridLayout {
                        id: telGrid
                        width: telScroll.width
                        columns: root.width > 820 ? 2 : 1
                        columnSpacing: Math.round(16 * root.px)
                        rowSpacing: Math.round(16 * root.px)

                        // Host Hardware Card ("This Machine").
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignTop
                            implicitHeight: hostCol.implicitHeight + Math.round(28 * root.px)
                            radius: Math.round(12 * root.px)
                            color: ThemeInk.glass
                            border.width: 1
                            border.color: ThemeInk.hairline

                            ColumnLayout {
                                id: hostCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: Math.round(14 * root.px)
                                spacing: Math.round(10 * root.px)

                                Text {
                                    objectName: "desktopTelHostHeading"
                                    text: root.telLabels.hostHeading ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(14, Math.round(16 * root.px))
                                    font.weight: Kit.Tokens.weightTitle
                                }

                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: root.hostTel.cpuModel ?? ""
                                    color: ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(12, Math.round(13 * root.px))
                                    font.weight: Kit.Tokens.weightTitle
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        text: root.hostTel.topology ?? ""
                                        color: ThemeInk.muted
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        elide: Text.ElideRight
                                        text: root.hostTel.clockText ?? ""
                                        color: ThemeInk.dim
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Text {
                                        text: root.hostTel.cpuPctText ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: Math.round(6 * root.px)
                                    radius: height / 2
                                    color: ThemeInk.track
                                    Rectangle {
                                        width: parent.width * (root.hostTel.cpuRatio ?? 0)
                                        height: parent.height
                                        radius: height / 2
                                        color: Kit.Tokens.accent
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        text: root.telLabels.memLabel ?? ""
                                        color: ThemeInk.muted
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Item { Layout.fillWidth: true }
                                    Text {
                                        text: root.hostTel.memText ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: Math.round(6 * root.px)
                                    radius: height / 2
                                    color: ThemeInk.track
                                    Rectangle {
                                        width: parent.width * (root.hostTel.memRatio ?? 0)
                                        height: parent.height
                                        radius: height / 2
                                        color: ThemeInk.success
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        Layout.fillWidth: true
                                        elide: Text.ElideRight
                                        text: root.hostTel.gpuName ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Text {
                                        text: root.hostTel.gpuBusyText ?? ""
                                        color: ThemeInk.corona
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        text: root.hostTel.gpuVramText ?? ""
                                        color: ThemeInk.muted
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                    Item { Layout.fillWidth: true }
                                    Text {
                                        text: root.hostTel.gpuTempText ?? ""
                                        color: ThemeInk.dim
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                }

                                Text {
                                    text: root.telLabels.storageLabel ?? ""
                                    color: ThemeInk.muted
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    font.weight: Kit.Tokens.weightTitle
                                }

                                Repeater {
                                    model: root.hostTel.mounts ?? []
                                    delegate: ColumnLayout {
                                        id: mntRow
                                        required property var modelData
                                        Layout.fillWidth: true
                                        spacing: Math.round(3 * root.px)
                                        RowLayout {
                                            Layout.fillWidth: true
                                            Text {
                                                Layout.fillWidth: true
                                                elide: Text.ElideRight
                                                text: mntRow.modelData.mountpoint ?? ""
                                                color: ThemeInk.text
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                            }
                                            Text {
                                                text: mntRow.modelData.summary ?? ""
                                                color: ThemeInk.dim
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                            }
                                        }
                                        Rectangle {
                                            Layout.fillWidth: true
                                            Layout.preferredHeight: Math.round(4 * root.px)
                                            radius: height / 2
                                            color: ThemeInk.track
                                            Rectangle {
                                                width: parent.width * (mntRow.modelData.ratio ?? 0)
                                                height: parent.height
                                                radius: height / 2
                                                color: ThemeInk.corona
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // EmuSen Process Footprint Card ("EmuSen Usage").
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignTop
                            implicitHeight: procCol.implicitHeight + Math.round(28 * root.px)
                            radius: Math.round(12 * root.px)
                            color: ThemeInk.glass
                            border.width: 1
                            border.color: ThemeInk.hairline

                            ColumnLayout {
                                id: procCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: Math.round(14 * root.px)
                                spacing: Math.round(10 * root.px)

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        objectName: "desktopTelProcHeading"
                                        Layout.fillWidth: true
                                        text: root.telLabels.processHeading ?? ""
                                        color: ThemeInk.corona
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(14, Math.round(16 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                    Rectangle {
                                        visible: root.procTel.singleCoreBound ?? false
                                        Layout.preferredHeight: Math.round(22 * root.px)
                                        radius: height / 2
                                        color: ThemeInk.attentionFill
                                        border.width: 1
                                        border.color: ThemeInk.attention
                                        implicitWidth: scbTxt.implicitWidth + Math.round(12 * root.px)
                                        Text {
                                            id: scbTxt
                                            anchors.centerIn: parent
                                            text: root.telLabels.singleCoreBadge ?? ""
                                            color: ThemeInk.attention
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        text: root.telLabels.procCpuLabel ?? ""
                                        color: ThemeInk.muted
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Item { Layout.fillWidth: true }
                                    Text {
                                        text: root.procTel.cpuOneCoreText ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Text {
                                        text: root.procTel.cpuHostText ?? ""
                                        color: ThemeInk.dim
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        text: root.telLabels.procMemLabel ?? ""
                                        color: ThemeInk.muted
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Item { Layout.fillWidth: true }
                                    Text {
                                        text: root.procTel.rssText ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Text {
                                        text: root.procTel.pssText ?? ""
                                        color: ThemeInk.dim
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        text: root.telLabels.procGpuLabel ?? ""
                                        color: ThemeInk.muted
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Item { Layout.fillWidth: true }
                                    Text {
                                        text: root.procTel.gpuGfxText ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    }
                                    Text {
                                        text: root.procTel.gpuVramText ?? ""
                                        color: ThemeInk.dim
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        Layout.fillWidth: true
                                        text: root.telLabels.diskLabel ?? ""
                                        color: ThemeInk.muted
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                    Rectangle {
                                        Layout.preferredHeight: Math.round(24 * root.px)
                                        radius: Math.round(6 * root.px)
                                        color: ThemeInk.surfaceRaised
                                        border.width: 1
                                        border.color: ThemeInk.hairline
                                        implicitWidth: rescanTxt.implicitWidth + Math.round(12 * root.px)
                                        Text {
                                            id: rescanTxt
                                            anchors.centerIn: parent
                                            text: root.telLabels.refreshStorageLabel ?? ""
                                            color: ThemeInk.text
                                            font.family: Kit.Tokens.faceInterface
                                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                        }
                                        TapHandler {
                                            onTapped: root.telemetry.refreshStorage()
                                        }
                                    }
                                }

                                Repeater {
                                    model: root.procTel.storageRows ?? []
                                    delegate: RowLayout {
                                        id: sRow
                                        required property var modelData
                                        Layout.fillWidth: true
                                        Text {
                                            Layout.fillWidth: true
                                            text: sRow.modelData.label ?? ""
                                            color: ThemeInk.text
                                            font.family: Kit.Tokens.faceInterface
                                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                        }
                                        Text {
                                            text: sRow.modelData.sizeText ?? ""
                                            color: ThemeInk.textStrong
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                        }
                                    }
                                }

                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 1
                                    color: ThemeInk.hairline
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        Layout.fillWidth: true
                                        text: root.telLabels.writableTotalLabel ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                    Text {
                                        text: root.procTel.writableTotalText ?? ""
                                        color: ThemeInk.corona
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        Layout.fillWidth: true
                                        text: root.telLabels.gamesRefLabel ?? ""
                                        color: ThemeInk.dim
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                    Text {
                                        text: root.procTel.gamesRefText ?? ""
                                        color: ThemeInk.muted
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                }
                            }
                        }
                    }
                }

                // Panel 2: Tile Atlas (crisp nearest-neighbour image + BPP pills + click-to-probe).
                ColumnLayout {
                    visible: root.activeTab === (root.keys.tiles ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(10 * root.px)

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(8 * root.px)
                        Text {
                            text: root.labels.tileBppLabel ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * root.px))
                        }
                        Repeater {
                            model: root.view.bppChoices ?? []
                            delegate: Rectangle {
                                id: bppChip
                                required property int modelData
                                readonly property bool current: (root.view.tileConfig?.bpp ?? 4) === bppChip.modelData
                                Layout.preferredHeight: Math.round(26 * root.px)
                                radius: Math.round(6 * root.px)
                                color: bppChip.current ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                border.width: 1
                                border.color: bppChip.current ? Kit.Tokens.accent : ThemeInk.hairline
                                implicitWidth: bppTxt.implicitWidth + Math.round(14 * root.px)
                                Text {
                                    id: bppTxt
                                    anchors.centerIn: parent
                                    text: String(bppChip.modelData)
                                    color: bppChip.current ? Kit.Tokens.overAccent : ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                TapHandler {
                                    onTapped: root.debugModel.setTileBpp(bppChip.modelData)
                                }
                            }
                        }
                        Item { Layout.fillWidth: true }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: Math.round(10 * root.px)
                        color: ThemeInk.surfaceRaised
                        border.width: 1
                        border.color: ThemeInk.hairline
                        clip: true

                        Image {
                            id: tileAtlasImg
                            anchors.centerIn: parent
                            width: Math.min(parent.width - 16, Math.max(128, implicitWidth * 3))
                            height: Math.min(parent.height - 16, Math.max(128, implicitHeight * 3))
                            fillMode: Image.PreserveAspectFit
                            smooth: false
                            asynchronous: false
                            source: root.view.tileImageUrl ?? ""
                            TapHandler {
                                onTapped: (eventPoint) => {
                                    const cols = Math.max(1, root.view.tileConfig?.cols ?? 16);
                                    const pxW = Math.max(1, tileAtlasImg.paintedWidth);
                                    const ox = (tileAtlasImg.width - pxW) / 2;
                                    const col = Math.max(0, Math.min(cols - 1, Math.floor(((eventPoint.position.x - ox) / pxW) * cols)));
                                    const row = Math.max(0, Math.floor((eventPoint.position.y / Math.max(1, tileAtlasImg.height)) * cols));
                                    root.debugModel.probeTile(col, row);
                                }
                            }
                        }
                    }
                }

                // Panel 3: Sprites / OAM.
                ListView {
                    visible: root.activeTab === (root.keys.sprites ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(6 * root.px)
                    clip: true
                    model: root.view.sprites ?? []
                    delegate: Rectangle {
                        id: sprRow
                        required property int index
                        required property var modelData
                        readonly property bool selected: (root.view.spriteCursor ?? 0) === sprRow.index
                        width: ListView.view.width
                        height: Math.round(34 * root.px)
                        radius: Math.round(7 * root.px)
                        color: sprRow.selected ? ThemeInk.glowWeak : ThemeInk.surfaceRaised
                        border.width: 1
                        border.color: sprRow.selected ? ThemeInk.corona : ThemeInk.hairline
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Math.round(10 * root.px)
                            anchors.rightMargin: Math.round(10 * root.px)
                            Text {
                                text: String(sprRow.modelData.index ?? sprRow.index)
                                color: ThemeInk.corona
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            Text {
                                Layout.fillWidth: true
                                text: String(sprRow.modelData.x ?? 0) + root.labels.spaceLabel.slice(0, 0)
                                color: ThemeInk.text
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            Text {
                                text: String(sprRow.modelData.tile ?? 0)
                                color: ThemeInk.muted
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                        }
                        TapHandler {
                            onTapped: root.debugModel.selectSprite(sprRow.index)
                        }
                    }
                }

                // Panel 4: Memory Hex Editor.
                ColumnLayout {
                    visible: root.activeTab === (root.keys.memory ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)
                        Repeater {
                            model: root.view.spaces ?? []
                            delegate: Rectangle {
                                id: spChip
                                required property var modelData
                                readonly property bool current: (root.view.selectedSpace ?? "") === (spChip.modelData.name ?? "")
                                Layout.preferredHeight: Math.round(26 * root.px)
                                radius: Math.round(6 * root.px)
                                color: spChip.current ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                border.width: 1
                                border.color: spChip.current ? Kit.Tokens.accent : ThemeInk.hairline
                                implicitWidth: spTxt.implicitWidth + Math.round(12 * root.px)
                                Text {
                                    id: spTxt
                                    anchors.centerIn: parent
                                    text: spChip.modelData.name ?? ""
                                    color: spChip.current ? Kit.Tokens.overAccent : ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                TapHandler {
                                    onTapped: root.debugModel.selectSpace(spChip.modelData.name ?? "")
                                }
                            }
                        }
                        Item { Layout.fillWidth: true }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)

                        Rectangle {
                            Layout.preferredWidth: Math.round(160 * root.px)
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: addrInput.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                            TextField {
                                id: addrInput
                                anchors.fill: parent
                                leftPadding: Math.round(8 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.memoryAddrPlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                background: Item {}
                                onAccepted: root.debugModel.seekMemory(addrInput.text)
                            }
                        }

                        Rectangle {
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: seekTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: seekTxt
                                anchors.centerIn: parent
                                text: root.labels.seekBtn ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler {
                                onTapped: root.debugModel.seekMemory(addrInput.text)
                            }
                        }

                        Rectangle {
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: prevPgTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: prevPgTxt
                                anchors.centerIn: parent
                                text: root.labels.prevPageBtn ?? ""
                                color: ThemeInk.text
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler {
                                onTapped: root.debugModel.stepMemoryPage(-1)
                            }
                        }

                        Rectangle {
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: nextPgTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: nextPgTxt
                                anchors.centerIn: parent
                                text: root.labels.nextPageBtn ?? ""
                                color: ThemeInk.text
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler {
                                onTapped: root.debugModel.stepMemoryPage(1)
                            }
                        }
                    }

                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(2 * root.px)
                        model: root.view.memoryRows ?? []
                        delegate: Rectangle {
                            id: hexRow
                            required property int index
                            required property var modelData
                            width: ListView.view.width
                            height: Math.round(24 * root.px)
                            color: hexRow.index % 2 === 0 ? ThemeInk.surfaceRaised : "transparent"
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Math.round(8 * root.px)
                                anchors.rightMargin: Math.round(8 * root.px)
                                spacing: Math.round(8 * root.px)
                                Text {
                                    text: hexRow.modelData.addr_hex ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                Row {
                                    Layout.fillWidth: true
                                    spacing: Math.round(4 * root.px)
                                    Repeater {
                                        model: hexRow.modelData.hex_cells ?? []
                                        delegate: Text {
                                            id: hexCell
                                            required property int index
                                            required property string modelData
                                            readonly property int cellOffset: hexRow.index * 16 + hexCell.index
                                            readonly property bool selected: (root.view.memoryCursor?.offset ?? 0) === hexCell.cellOffset
                                            text: hexCell.modelData
                                            color: hexCell.selected ? Kit.Tokens.accent : ThemeInk.text
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                            font.weight: hexCell.selected ? Kit.Tokens.weightTitle : Kit.Tokens.weightSentence
                                            TapHandler {
                                                onTapped: root.debugModel.selectMemoryCursor(hexCell.cellOffset)
                                            }
                                        }
                                    }
                                }
                                Text {
                                    text: hexRow.modelData.ascii ?? ""
                                    color: ThemeInk.dim
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                            }
                        }
                    }
                }

                // Panel 5: CPU & Registers + Disassembly.
                RowLayout {
                    visible: root.activeTab === (root.keys.cpu ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(12 * root.px)

                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(3 * root.px)
                        model: root.view.disasm ?? []
                        delegate: Rectangle {
                            id: disRow
                            required property var modelData
                            width: ListView.view.width
                            height: Math.round(24 * root.px)
                            color: ThemeInk.surfaceRaised
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Math.round(8 * root.px)
                                anchors.rightMargin: Math.round(8 * root.px)
                                spacing: Math.round(8 * root.px)
                                Text {
                                    text: String(disRow.modelData.address ?? 0)
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                Text {
                                    text: disRow.modelData.mnemonic ?? ""
                                    color: ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    font.weight: Kit.Tokens.weightTitle
                                }
                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: disRow.modelData.operands ?? ""
                                    color: ThemeInk.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                            }
                        }
                    }

                    ListView {
                        Layout.preferredWidth: Math.round(210 * root.px)
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(3 * root.px)
                        model: root.view.registers ?? []
                        delegate: Rectangle {
                            id: regRow
                            required property var modelData
                            width: ListView.view.width
                            height: Math.round(26 * root.px)
                            radius: Math.round(5 * root.px)
                            color: ThemeInk.glass
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Math.round(8 * root.px)
                                anchors.rightMargin: Math.round(8 * root.px)
                                Text {
                                    text: regRow.modelData.name ?? ""
                                    color: ThemeInk.muted
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                Item { Layout.fillWidth: true }
                                Text {
                                    text: String(regRow.modelData.value ?? 0)
                                    color: ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                            }
                        }
                    }
                }

                // Panel 6: Audio & DMA & Vectors.
                ListView {
                    visible: root.activeTab === (root.keys.audio ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(6 * root.px)
                    clip: true
                    model: root.view.audioChannels ?? []
                    delegate: Rectangle {
                        id: audRow
                        required property var modelData
                        width: ListView.view.width
                        height: Math.round(34 * root.px)
                        radius: Math.round(7 * root.px)
                        color: ThemeInk.surfaceRaised
                        border.width: 1
                        border.color: ThemeInk.hairline
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Math.round(10 * root.px)
                            anchors.rightMargin: Math.round(10 * root.px)
                            Text {
                                Layout.fillWidth: true
                                text: audRow.modelData.name ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(11, Math.round(12 * root.px))
                            }
                            Text {
                                text: audRow.modelData.info ?? ""
                                color: ThemeInk.dim
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            Text {
                                text: (audRow.modelData.muted ?? false) ? (root.labels.muteOn ?? "") : (root.labels.muteOff ?? "")
                                color: (audRow.modelData.muted ?? false) ? ThemeInk.error : ThemeInk.success
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                        }
                        TapHandler {
                            onTapped: root.debugModel.toggleChannelMute(audRow.modelData.index ?? 0)
                        }
                    }
                }

                // Panel 7: DianaSh CLI REPL.
                ColumnLayout {
                    visible: root.activeTab === (root.keys.cli ?? "")
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)

                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(6 * root.px)
                        model: root.view.cliHistory ?? []
                        delegate: Rectangle {
                            id: cliEntry
                            required property var modelData
                            width: ListView.view.width
                            height: cliCol.implicitHeight + Math.round(14 * root.px)
                            radius: Math.round(8 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: (cliEntry.modelData.ok ?? true) ? ThemeInk.hairline : ThemeInk.error
                            ColumnLayout {
                                id: cliCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: Math.round(8 * root.px)
                                spacing: Math.round(4 * root.px)
                                Text {
                                    Layout.fillWidth: true
                                    text: cliEntry.modelData.command ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    font.weight: Kit.Tokens.weightTitle
                                }
                                Text {
                                    Layout.fillWidth: true
                                    wrapMode: Text.WrapAnywhere
                                    text: cliEntry.modelData.output ?? ""
                                    color: (cliEntry.modelData.ok ?? true) ? ThemeInk.text : ThemeInk.error
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(8 * root.px)
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.round(34 * root.px)
                            radius: Math.round(8 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: cliInput.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                            TextField {
                                id: cliInput
                                objectName: "desktopDebugCliInput"
                                anchors.fill: parent
                                leftPadding: Math.round(10 * root.px)
                                rightPadding: Math.round(10 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.cliPlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                background: Item {}
                                onAccepted: root.debugModel.runCli(cliInput.text)
                            }
                        }
                        Rectangle {
                            Layout.preferredHeight: Math.round(34 * root.px)
                            radius: Math.round(8 * root.px)
                            color: Kit.Tokens.accent
                            implicitWidth: cliRunTxt.implicitWidth + Math.round(20 * root.px)
                            Text {
                                id: cliRunTxt
                                anchors.centerIn: parent
                                text: root.labels.cliRunBtn ?? ""
                                color: Kit.Tokens.overAccent
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                font.weight: Kit.Tokens.weightTitle
                            }
                            TapHandler {
                                onTapped: root.debugModel.runCli(cliInput.text)
                            }
                        }
                    }
                }
            }

            // Right Object Inspector Pane (always visible on hardware tabs in full Desktop view).
            Rectangle {
                id: objInspector
                objectName: "desktopDebugInspector"
                visible: !root.dockedMode && root.activeTab !== (root.keys.telemetry ?? "") && root.activeTab !== (root.keys.cli ?? "")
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

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                text: root.labels.spaceLabel ?? ""
                                color: ThemeInk.dim
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(11, Math.round(12 * root.px))
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                text: root.view.inspector?.space ?? ""
                                color: ThemeInk.corona
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(11, Math.round(12 * root.px))
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            Text {
                                text: root.labels.addrLabel ?? ""
                                color: ThemeInk.dim
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(11, Math.round(12 * root.px))
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                text: root.view.inspector?.addr_hex ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(11, Math.round(12 * root.px))
                            }
                        }

                        RowLayout {
                            visible: (root.view.inspector?.physical_text ?? "").length > 0
                            Layout.fillWidth: true
                            Text {
                                text: root.labels.physLabel ?? ""
                                color: ThemeInk.dim
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(11, Math.round(12 * root.px))
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                text: root.view.inspector?.physical_text ?? ""
                                color: ThemeInk.muted
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Math.round(8 * root.px)
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: Math.round(30 * root.px)
                                radius: Math.round(7 * root.px)
                                color: Kit.Tokens.accent
                                Text {
                                    anchors.centerIn: parent
                                    text: root.labels.jumpMemBtn ?? ""
                                    color: Kit.Tokens.overAccent
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    font.weight: Kit.Tokens.weightTitle
                                }
                                TapHandler {
                                    onTapped: root.debugModel.jumpToObjectMemory()
                                }
                            }
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: Math.round(30 * root.px)
                                radius: Math.round(7 * root.px)
                                color: ThemeInk.surfaceRaised
                                border.width: 1
                                border.color: ThemeInk.hairline
                                Text {
                                    anchors.centerIn: parent
                                    text: root.labels.watchBtn ?? ""
                                    color: ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                TapHandler {
                                    onTapped: root.debugModel.watchObjectAddress()
                                }
                            }
                        }
                    }

                    Item { Layout.fillHeight: true }
                }
            }
        }
    }
}
