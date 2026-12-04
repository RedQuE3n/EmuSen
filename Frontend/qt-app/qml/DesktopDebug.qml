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

    EclipseListModel { id: deskDisasmModel; rows: root.debugModel.disasmRowsJson }
    EclipseListModel { id: deskCliModel; rows: root.debugModel.cliRowsJson }
    EclipseListModel { id: deskTraceModel; rows: root.debugModel.traceRowsJson }
    EclipseListModel { id: deskHwEventsModel; rows: root.debugModel.hwEventsRowsJson }
    EclipseListModel { id: deskMemSearchModel; rows: root.debugModel.memSearchRowsJson }
    EclipseListModel { id: deskMmioModel; rows: root.debugModel.mmioRowsJson }
    EclipseListModel { id: deskStackThreadsModel; rows: root.debugModel.stackThreadsRowsJson }
    EclipseListModel { id: deskStackEventsModel; rows: root.debugModel.stackEventsRowsJson }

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

                Rectangle {
                    visible: root.hasSession
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: Kit.Tokens.accent
                    implicitWidth: pauseBtnTxt.implicitWidth + Math.round(14 * root.px)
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
                    implicitWidth: stepBtnTxt.implicitWidth + Math.round(12 * root.px)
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
                    implicitWidth: stepOverTxt.implicitWidth + Math.round(12 * root.px)
                    Text {
                        id: stepOverTxt
                        anchors.centerIn: parent
                        text: root.labels.stepOverBtn ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.debugModel.runControl(root.ops.stepOver ?? "")
                    }
                }

                Rectangle {
                    visible: root.hasSession && !root.dockedMode
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline
                    implicitWidth: stepOutTxt.implicitWidth + Math.round(12 * root.px)
                    Text {
                        id: stepOutTxt
                        anchors.centerIn: parent
                        text: root.labels.stepOutBtn ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.debugModel.runControl(root.ops.stepOut ?? "")
                    }
                }

                Rectangle {
                    visible: root.hasSession && !root.dockedMode
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline
                    implicitWidth: stepFrameTxt.implicitWidth + Math.round(12 * root.px)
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
                    implicitWidth: refBtnTxt.implicitWidth + Math.round(12 * root.px)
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

                Rectangle {
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: root.debugModel.autoRefresh ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: root.debugModel.autoRefresh ? Kit.Tokens.accent : ThemeInk.hairline
                    implicitWidth: autoBtnTxt.implicitWidth + Math.round(12 * root.px)
                    Text {
                        id: autoBtnTxt
                        anchors.centerIn: parent
                        text: root.debugModel.autoRefresh ? (root.labels.autoRefreshOn ?? "") : (root.labels.autoRefreshOff ?? "")
                        color: root.debugModel.autoRefresh ? Kit.Tokens.overAccent : ThemeInk.text
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.debugModel.autoRefresh = !root.debugModel.autoRefresh
                    }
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

                Rectangle {
                    objectName: "desktopDebugBack"
                    visible: !root.dockedMode
                    Layout.preferredHeight: Math.round(28 * root.px)
                    radius: Math.round(6 * root.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline
                    implicitWidth: backBtnTxt.implicitWidth + Math.round(14 * root.px)
                    Text {
                        id: backBtnTxt
                        anchors.centerIn: parent
                        text: root.labels.backBtn ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.backRequested()
                    }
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
                Rectangle {
                    Layout.preferredHeight: Math.round(22 * root.px)
                    radius: Math.round(5 * root.px)
                    color: ThemeInk.surfaceRaised
                    implicitWidth: deskDismissTxt.implicitWidth + Math.round(10 * root.px)
                    Text {
                        id: deskDismissTxt
                        anchors.centerIn: parent
                        text: root.labels.dismissBtn ?? ""
                        color: ThemeInk.text
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                    TapHandler {
                        onTapped: root.debugModel.clearProblem()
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

                // Panel 1B: Stack Health & Flight Recorder (always active even with no game running).
                ColumnLayout {
                    id: deskStackPanel
                    objectName: "desktopDebugStackHealth"
                    visible: root.activeTab === (root.keys.stack ?? "")
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(10 * root.px)

                    // Health Banner + Desktop Dump Diagnostics button.
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: deskStackBannerCol.implicitHeight + Math.round(18 * root.px)
                        radius: Math.round(10 * root.px)
                        color: ThemeInk.glass
                        border.width: 1
                        border.color: (root.stackHealth.isStall ?? false) ? ThemeInk.error : ((root.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.hairline)

                        ColumnLayout {
                            id: deskStackBannerCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: Math.round(9 * root.px)
                            spacing: Math.round(5 * root.px)

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: Math.round(8 * root.px)

                                Rectangle {
                                    Layout.preferredHeight: Math.round(24 * root.px)
                                    Layout.preferredWidth: deskStackHealthTxt.implicitWidth + Math.round(14 * root.px)
                                    radius: height / 2
                                    color: (root.stackHealth.isStall ?? false) ? ThemeInk.errorFill : ((root.stackHealth.isWait ?? false) ? ThemeInk.attentionFill : ThemeInk.successFill)
                                    border.width: 1
                                    border.color: (root.stackHealth.isStall ?? false) ? ThemeInk.error : ((root.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                                    Text {
                                        id: deskStackHealthTxt
                                        anchors.centerIn: parent
                                        text: root.stackHealth.health ?? ""
                                        color: (root.stackHealth.isStall ?? false) ? ThemeInk.error : ((root.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: root.stackHealth.summaryLine ?? ""
                                    color: ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                }

                                Rectangle {
                                    objectName: "desktopDebugStackDumpBtn"
                                    Layout.preferredHeight: Math.round(26 * root.px)
                                    implicitWidth: deskStackDumpTxt.implicitWidth + Math.round(16 * root.px)
                                    radius: Math.round(6 * root.px)
                                    color: Kit.Tokens.accent
                                    Text {
                                        id: deskStackDumpTxt
                                        anchors.centerIn: parent
                                        text: root.labels.stackDumpBtn ?? ""
                                        color: Kit.Tokens.overAccent
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                    TapHandler { onTapped: root.debugModel.dumpStackDiagnostics() }
                                }

                                Rectangle {
                                    Layout.preferredHeight: Math.round(26 * root.px)
                                    implicitWidth: deskStackRefTxt.implicitWidth + Math.round(14 * root.px)
                                    radius: Math.round(6 * root.px)
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1
                                    border.color: ThemeInk.hairline
                                    Text {
                                        id: deskStackRefTxt
                                        anchors.centerIn: parent
                                        text: root.labels.refreshBtn ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                    TapHandler { onTapped: root.debugModel.refresh() }
                                }
                            }

                            Text {
                                visible: (root.stackHealth.stallDetail ?? "").length > 0
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: root.stackHealth.stallDetail ?? ""
                                color: ThemeInk.error
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }

                            Text {
                                objectName: "desktopDebugStackDumpPath"
                                visible: (root.stackHealth.dumpBanner ?? "").length > 0
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: root.stackHealth.dumpBanner ?? ""
                                color: ThemeInk.success
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                        }
                    }

                    // 3-Column Subsystem Summary Strip.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(10 * root.px)

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.round(70 * root.px)
                            radius: Math.round(10 * root.px)
                            color: ThemeInk.glass
                            border.width: 1
                            border.color: ThemeInk.hairline
                            clip: true
                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: Math.round(8 * root.px)
                                spacing: Math.round(2 * root.px)
                                RowLayout {
                                    Layout.fillWidth: true
                                    Text { text: root.labels.stackCrystalHeading ?? ""; color: ThemeInk.corona; font.family: Kit.Tokens.faceInterface; font.pixelSize: Math.max(11, Math.round(12 * root.px)); font.weight: Kit.Tokens.weightTitle }
                                    Item { Layout.fillWidth: true }
                                    Text { text: root.stackHealth.crystalGate?.ownerText ?? ""; color: ThemeInk.textStrong; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.px)); font.weight: Kit.Tokens.weightTitle }
                                }
                                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.crystalGate?.line1 ?? ""; color: ThemeInk.text; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.px)) }
                                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.crystalGate?.line2 ?? ""; color: ThemeInk.muted; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(10 * root.px)) }
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.round(70 * root.px)
                            radius: Math.round(10 * root.px)
                            color: ThemeInk.glass
                            border.width: 1
                            border.color: ThemeInk.hairline
                            clip: true
                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: Math.round(8 * root.px)
                                spacing: Math.round(2 * root.px)
                                RowLayout {
                                    Layout.fillWidth: true
                                    Text { text: root.labels.stackFeedHeading ?? ""; color: ThemeInk.corona; font.family: Kit.Tokens.faceInterface; font.pixelSize: Math.max(11, Math.round(12 * root.px)); font.weight: Kit.Tokens.weightTitle }
                                    Item { Layout.fillWidth: true }
                                    Text { text: root.stackHealth.pictureFeed?.builderPhase ?? ""; color: ThemeInk.success; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.px)); font.weight: Kit.Tokens.weightTitle }
                                }
                                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.pictureFeed?.line1 ?? ""; color: ThemeInk.text; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.px)) }
                                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.pictureFeed?.line2 ?? ""; color: ThemeInk.muted; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(10 * root.px)) }
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.round(70 * root.px)
                            radius: Math.round(10 * root.px)
                            color: ThemeInk.glass
                            border.width: 1
                            border.color: ThemeInk.hairline
                            clip: true
                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: Math.round(8 * root.px)
                                spacing: Math.round(2 * root.px)
                                RowLayout {
                                    Layout.fillWidth: true
                                    Text { text: root.labels.stackAudioUiHeading ?? ""; color: ThemeInk.corona; font.family: Kit.Tokens.faceInterface; font.pixelSize: Math.max(11, Math.round(12 * root.px)); font.weight: Kit.Tokens.weightTitle }
                                    Item { Layout.fillWidth: true }
                                    Text { text: root.stackHealth.audioUi?.screenText ?? ""; color: ThemeInk.textStrong; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.px)); font.weight: Kit.Tokens.weightTitle }
                                }
                                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.audioUi?.line1 ?? ""; color: ThemeInk.text; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.px)) }
                                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: root.stackHealth.audioUi?.line2 ?? ""; color: ThemeInk.muted; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(10 * root.px)) }
                            }
                        }
                    }

                    // 2-Column Live Threads + Flight Recorder Ring Split.
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: Math.round(10 * root.px)

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.preferredWidth: 12
                            radius: Math.round(10 * root.px)
                            color: ThemeInk.glass
                            border.width: 1
                            border.color: (root.stackHealth.pane ?? 0) === 0 ? ThemeInk.corona : ThemeInk.hairline
                            clip: true

                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: Math.round(10 * root.px)
                                spacing: Math.round(6 * root.px)

                                Text { text: root.stackHealth.threadsTitle ?? ""; color: ThemeInk.corona; font.family: Kit.Tokens.faceInterface; font.pixelSize: Math.max(12, Math.round(13 * root.px)); font.weight: Kit.Tokens.weightTitle }

                                ListView {
                                    id: deskStackThreadsList
                                    objectName: "desktopDebugStackThreadsList"
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    clip: true
                                    spacing: Math.round(3 * root.px)
                                    model: deskStackThreadsModel
                                    delegate: Rectangle {
                                        id: dStRow
                                        required property int index
                                        required property var item
                                        readonly property bool sel: dStRow.item.selected ?? false
                                        width: deskStackThreadsList.width
                                        height: Math.round(28 * root.px)
                                        radius: Math.round(6 * root.px)
                                        color: dStRow.sel ? Qt.alpha(ThemeInk.corona, 0.20) : ThemeInk.surfaceRaised
                                        RowLayout {
                                            anchors.fill: parent
                                            anchors.leftMargin: Math.round(6 * root.px)
                                            anchors.rightMargin: Math.round(6 * root.px)
                                            spacing: Math.round(6 * root.px)
                                            Rectangle {
                                                Layout.preferredHeight: Math.round(18 * root.px)
                                                Layout.preferredWidth: Math.round(42 * root.px)
                                                radius: height / 2
                                                color: (dStRow.item.isStall ?? false) ? ThemeInk.errorFill : ((dStRow.item.isWait ?? false) ? ThemeInk.attentionFill : ThemeInk.successFill)
                                                Text {
                                                    anchors.centerIn: parent
                                                    text: dStRow.item.badge ?? ""
                                                    color: (dStRow.item.isStall ?? false) ? ThemeInk.error : ((dStRow.item.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                                                    font.family: Kit.Tokens.faceCode
                                                    font.pixelSize: Math.max(9, Math.round(9 * root.px))
                                                    font.weight: Kit.Tokens.weightTitle
                                                }
                                            }
                                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: dStRow.item.name ?? ""; color: ThemeInk.textStrong; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * root.px)) }
                                            Text { Layout.preferredWidth: Math.round(96 * root.px); elide: Text.ElideRight; text: dStRow.item.phase ?? ""; color: ThemeInk.corona; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(10 * root.px)) }
                                            Text { Layout.preferredWidth: Math.round(48 * root.px); horizontalAlignment: Text.AlignRight; elide: Text.ElideRight; text: dStRow.item.ageText ?? ""; color: ThemeInk.muted; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(10 * root.px)) }
                                            Text { Layout.preferredWidth: Math.round(100 * root.px); elide: Text.ElideRight; text: dStRow.item.osWchanText ?? ""; color: ThemeInk.dim; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * root.px)) }
                                        }
                                        TapHandler { onTapped: root.debugModel.selectStackThread(dStRow.index) }
                                    }
                                }
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.preferredWidth: 10
                            radius: Math.round(10 * root.px)
                            color: ThemeInk.glass
                            border.width: 1
                            border.color: (root.stackHealth.pane ?? 0) === 1 ? ThemeInk.corona : ThemeInk.hairline
                            clip: true

                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: Math.round(10 * root.px)
                                spacing: Math.round(6 * root.px)

                                Text { text: root.stackHealth.eventsTitle ?? ""; color: ThemeInk.corona; font.family: Kit.Tokens.faceInterface; font.pixelSize: Math.max(12, Math.round(13 * root.px)); font.weight: Kit.Tokens.weightTitle }

                                ListView {
                                    id: deskStackEventsList
                                    objectName: "desktopDebugStackEventsList"
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    clip: true
                                    spacing: Math.round(3 * root.px)
                                    model: deskStackEventsModel
                                    delegate: Rectangle {
                                        id: dEvRow
                                        required property int index
                                        required property var item
                                        readonly property bool sel: dEvRow.item.selected ?? false
                                        width: deskStackEventsList.width
                                        height: Math.round(26 * root.px)
                                        radius: Math.round(5 * root.px)
                                        color: dEvRow.sel ? Qt.alpha(ThemeInk.corona, 0.20) : ThemeInk.surfaceRaised
                                        RowLayout {
                                            anchors.fill: parent
                                            anchors.leftMargin: Math.round(6 * root.px)
                                            anchors.rightMargin: Math.round(6 * root.px)
                                            spacing: Math.round(6 * root.px)
                                            Text { Layout.preferredWidth: Math.round(42 * root.px); elide: Text.ElideRight; text: dEvRow.item.seqText ?? ""; color: ThemeInk.dim; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * root.px)) }
                                            Text { Layout.preferredWidth: Math.round(76 * root.px); elide: Text.ElideRight; text: dEvRow.item.deltaText ?? ""; color: ThemeInk.corona; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * root.px)) }
                                            Text { Layout.preferredWidth: Math.round(68 * root.px); elide: Text.ElideRight; text: dEvRow.item.sub ?? ""; color: (dEvRow.item.isError ?? false) ? ThemeInk.error : ((dEvRow.item.isWarn ?? false) ? ThemeInk.attention : ThemeInk.muted); font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * root.px)) }
                                            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: dEvRow.item.msg ?? ""; color: ThemeInk.text; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * root.px)) }
                                        }
                                        TapHandler { onTapped: root.debugModel.selectStackEvent(dEvRow.index) }
                                    }
                                }
                            }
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

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: Math.round(6 * root.px)
                                    Repeater {
                                        model: root.hostTel.perCore ?? []
                                        delegate: Rectangle {
                                            id: coreBadge
                                            required property var modelData
                                            width: coreBadgeTxt.implicitWidth + Math.round(10 * root.px)
                                            height: Math.round(20 * root.px)
                                            radius: Math.round(4 * root.px)
                                            color: ThemeInk.surfaceRaised
                                            Text {
                                                id: coreBadgeTxt
                                                anchors.centerIn: parent
                                                text: coreBadge.modelData.summary ?? ""
                                                color: ThemeInk.muted
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                            }
                                        }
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
                                    Text {
                                        text: root.hostTel.swapText ?? ""
                                        color: ThemeInk.dim
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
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
                                    Text {
                                        text: root.hostTel.gpuGttText ?? ""
                                        color: ThemeInk.dim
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

                                Flow {
                                    Layout.fillWidth: true
                                    spacing: Math.round(6 * root.px)
                                    Repeater {
                                        model: root.procTel.threadGroups ?? []
                                        delegate: Rectangle {
                                            id: tgChip
                                            required property var modelData
                                            width: tgTxt.implicitWidth + Math.round(10 * root.px)
                                            height: Math.round(20 * root.px)
                                            radius: Math.round(4 * root.px)
                                            color: ThemeInk.surfaceRaised
                                            Text {
                                                id: tgTxt
                                                anchors.centerIn: parent
                                                text: tgChip.modelData.summary ?? ""
                                                color: ThemeInk.muted
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                            }
                                        }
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
                                    Text {
                                        text: root.procTel.privateText ?? ""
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

                // Panel 2: Tile Atlas (crisp nearest-neighbour image + BPP pills + letterbox-aware click-to-probe).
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
                                    const rows = Math.max(1, root.view.tileConfig?.rows ?? 1);
                                    const pxW = Math.max(1, tileAtlasImg.paintedWidth);
                                    const pxH = Math.max(1, tileAtlasImg.paintedHeight);
                                    const ox = (tileAtlasImg.width - pxW) / 2;
                                    const oy = (tileAtlasImg.height - pxH) / 2;
                                    const col = Math.max(0, Math.min(cols - 1, Math.floor(((eventPoint.position.x - ox) / pxW) * cols)));
                                    const row = Math.max(0, Math.min(rows - 1, Math.floor(((eventPoint.position.y - oy) / pxH) * rows)));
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
                                text: sprRow.modelData.indexText ?? ""
                                color: ThemeInk.corona
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            Text {
                                Layout.fillWidth: true
                                text: sprRow.modelData.coordsText ?? ""
                                color: ThemeInk.text
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            Text {
                                visible: (sprRow.modelData.addrSummary ?? "").length > 0
                                text: sprRow.modelData.addrSummary ?? ""
                                color: ThemeInk.dim
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            Text {
                                text: sprRow.modelData.tileHex ?? ""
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

                // Panel 4: Tilemaps Grid.
                ColumnLayout {
                    visible: root.activeTab === (root.keys.tilemaps ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(10 * root.px)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(8 * root.px)
                        Text {
                            text: root.labels.tilemapHeading ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(12, Math.round(13 * root.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: Math.round(6 * root.px)
                            visible: (root.view.tilemapLayers ?? []).length > 0
                            Repeater {
                                model: root.view.tilemapLayers ?? []
                                delegate: Rectangle {
                                    id: deskLayerChip
                                    required property int index
                                    required property var modelData
                                    readonly property bool selected: (root.view.selectedTilemapLayer ?? 0) === deskLayerChip.index
                                    width: deskLayerTxt.implicitWidth + Math.round(16 * root.px)
                                    height: Math.round(24 * root.px)
                                    radius: Math.round(6 * root.px)
                                    color: deskLayerChip.selected ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                    border.width: 1
                                    border.color: deskLayerChip.selected ? Kit.Tokens.accent : ThemeInk.hairline
                                    Text {
                                        id: deskLayerTxt
                                        anchors.centerIn: parent
                                        text: deskLayerChip.modelData.label ?? ""
                                        color: deskLayerChip.selected ? Kit.Tokens.overAccent : ThemeInk.text
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                    TapHandler {
                                        onTapped: root.debugModel.selectTilemapLayer(deskLayerChip.index)
                                    }
                                }
                            }
                        }
                        Text {
                            visible: (root.view.tilemap?.scrollText ?? "").length > 0
                            text: root.view.tilemap?.scrollText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                        Text {
                            text: root.view.tilemap?.space ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                        Text {
                            text: root.view.tilemap?.baseHex ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)
                        Rectangle {
                            visible: root.view.tilemap?.hasRendered ?? false
                            height: Math.round(24 * root.px)
                            radius: Math.round(6 * root.px)
                            color: (root.view.tilemap?.renderedMode ?? false) ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskTmRenTxt.implicitWidth + Math.round(14 * root.px)
                            Text {
                                id: deskTmRenTxt
                                anchors.centerIn: parent
                                text: (root.view.tilemap?.renderedMode ?? false) ? (root.labels.tilemapRenderedOn ?? "") : (root.labels.tilemapRenderedOff ?? "")
                                color: (root.view.tilemap?.renderedMode ?? false) ? Kit.Tokens.overAccent : ThemeInk.text
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.toggleTilemapRendered() }
                        }
                        Rectangle {
                            height: Math.round(24 * root.px)
                            radius: Math.round(6 * root.px)
                            color: (root.view.tilemap?.showScroll ?? true) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskTmScrTxt.implicitWidth + Math.round(14 * root.px)
                            Text {
                                id: deskTmScrTxt
                                anchors.centerIn: parent
                                text: (root.view.tilemap?.showScroll ?? true) ? (root.labels.tilemapScrollOn ?? "") : (root.labels.tilemapScrollOff ?? "")
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.toggleTilemapScroll() }
                        }
                        Rectangle {
                            visible: root.view.tilemap?.hasRendered ?? false
                            height: Math.round(24 * root.px)
                            radius: Math.round(6 * root.px)
                            color: (root.view.tilemap?.showSprites ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskTmSprTxt.implicitWidth + Math.round(14 * root.px)
                            Text {
                                id: deskTmSprTxt
                                anchors.centerIn: parent
                                text: (root.view.tilemap?.showSprites ?? false) ? (root.labels.tilemapSpritesOn ?? "") : (root.labels.tilemapSpritesOff ?? "")
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.toggleTilemapSprites() }
                        }
                        Rectangle {
                            visible: root.view.tilemap?.hasRendered ?? false
                            height: Math.round(24 * root.px)
                            radius: Math.round(6 * root.px)
                            color: (root.view.tilemap?.showGrid ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskTmGrdTxt.implicitWidth + Math.round(14 * root.px)
                            Text {
                                id: deskTmGrdTxt
                                anchors.centerIn: parent
                                text: (root.view.tilemap?.showGrid ?? false) ? (root.labels.tilemapGridOn ?? "") : (root.labels.tilemapGridOff ?? "")
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.toggleTilemapGrid() }
                        }
                    }
                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true

                        Item {
                            id: deskTmRender
                            visible: (root.view.tilemapImageUrl ?? "").length > 0
                            readonly property real mapW: Math.max(1, root.view.tilemap?.pixelW ?? 256)
                            readonly property real mapH: Math.max(1, root.view.tilemap?.pixelH ?? 256)
                            readonly property real fitScale: Math.min((parent.width - 16) / mapW, (parent.height - 16) / mapH)
                            anchors.centerIn: parent
                            width: mapW * fitScale
                            height: mapH * fitScale

                            Image {
                                anchors.fill: parent
                                smooth: false
                                cache: false
                                source: root.view.tilemapImageUrl ?? ""
                            }
                            Rectangle {
                                visible: (root.view.tilemap?.showScroll ?? true) && !((root.view.tilemap?.hasRendered ?? false) && (root.view.tilemap?.renderedMode ?? false))
                                readonly property real sx: (((root.view.tilemap?.scrollX ?? 0) % deskTmRender.mapW) + deskTmRender.mapW) % deskTmRender.mapW
                                readonly property real sy: (((root.view.tilemap?.scrollY ?? 0) % deskTmRender.mapH) + deskTmRender.mapH) % deskTmRender.mapH
                                x: sx * deskTmRender.fitScale
                                y: sy * deskTmRender.fitScale
                                width: Math.min(deskTmRender.width - x, (root.view.tilemap?.viewportW ?? 256) * deskTmRender.fitScale)
                                height: Math.min(deskTmRender.height - y, (root.view.tilemap?.viewportH ?? 224) * deskTmRender.fitScale)
                                color: "transparent"
                                border.width: 2
                                border.color: ThemeInk.success
                            }
                            Rectangle {
                                x: (root.view.tilemap?.cursorCol ?? 0) * 8 * deskTmRender.fitScale
                                y: (root.view.tilemap?.cursorRow ?? 0) * 8 * deskTmRender.fitScale
                                width: 8 * deskTmRender.fitScale
                                height: 8 * deskTmRender.fitScale
                                color: "transparent"
                                border.width: 2
                                border.color: ThemeInk.corona
                            }
                            TapHandler {
                                onTapped: (pt) => root.debugModel.probeTilemap(
                                    Math.floor(pt.position.x / (8 * deskTmRender.fitScale)),
                                    Math.floor(pt.position.y / (8 * deskTmRender.fitScale))
                                )
                            }
                        }

                        Flickable {
                            visible: (root.view.tilemapImageUrl ?? "").length === 0
                            anchors.fill: parent
                            contentWidth: tmGrid.implicitWidth
                            contentHeight: tmGrid.implicitHeight
                            clip: true
                            Grid {
                                id: tmGrid
                                columns: Math.max(1, root.view.tilemap?.gridCols ?? 8)
                                spacing: Math.round(6 * root.px)
                                Repeater {
                                    model: root.view.tilemap?.cells ?? []
                                    delegate: Rectangle {
                                        id: tmCell
                                        required property var modelData
                                        width: Math.round(96 * root.px)
                                        height: Math.round(48 * root.px)
                                        radius: Math.round(6 * root.px)
                                        color: ThemeInk.surfaceRaised
                                        border.width: 1
                                        border.color: ThemeInk.hairline
                                        ColumnLayout {
                                            anchors.centerIn: parent
                                            spacing: 2
                                            Text {
                                                text: tmCell.modelData.addrHex ?? ""
                                                color: ThemeInk.corona
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                            }
                                            Text {
                                                text: tmCell.modelData.text ?? ""
                                                color: ThemeInk.text
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                            }
                                        }
                                        TapHandler {
                                            onTapped: root.debugModel.probeTilemap(tmCell.modelData.col ?? 0, tmCell.modelData.row ?? 0)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Panel 5: Palettes Swatches & Bank Image.
                ColumnLayout {
                    visible: root.activeTab === (root.keys.palettes ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)
                    Image {
                        visible: (root.view.paletteImageUrl ?? "").length > 0
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.round(84 * root.px)
                        fillMode: Image.PreserveAspectFit
                        smooth: false
                        asynchronous: false
                        source: root.view.paletteImageUrl ?? ""
                    }
                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(6 * root.px)
                        model: root.view.palettes ?? []
                        delegate: Rectangle {
                            id: palRow
                            required property int index
                            required property var modelData
                            readonly property bool selected: (root.view.paletteCursor ?? 0) === palRow.index
                            width: ListView.view.width
                            height: Math.round(38 * root.px)
                            radius: Math.round(7 * root.px)
                            color: palRow.selected ? ThemeInk.glowWeak : ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: palRow.selected ? ThemeInk.corona : ThemeInk.hairline
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Math.round(10 * root.px)
                                anchors.rightMargin: Math.round(10 * root.px)
                                spacing: Math.round(8 * root.px)
                                Text {
                                    text: palRow.modelData.title ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                Row {
                                    spacing: Math.round(3 * root.px)
                                    Repeater {
                                        model: palRow.modelData.swatches ?? []
                                        delegate: Rectangle {
                                            id: swBox
                                            required property var modelData
                                            width: Math.round(16 * root.px)
                                            height: Math.round(16 * root.px)
                                            radius: Math.round(3 * root.px)
                                            color: swBox.modelData.css ?? ThemeInk.surfaceRaised
                                        }
                                    }
                                }
                                Item { Layout.fillWidth: true }
                                Text {
                                    text: palRow.modelData.countText ?? ""
                                    color: ThemeInk.dim
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                }
                            }
                            TapHandler {
                                onTapped: root.debugModel.selectPalette(palRow.index)
                            }
                        }
                    }
                }

                // Panel 6: VRAM / GFX Framebuffer Output.
                ColumnLayout {
                    visible: root.activeTab === (root.keys.gfx ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(8 * root.px)
                        Text {
                            text: root.labels.gfxHeading ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(12, Math.round(13 * root.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: Math.round(6 * root.px)
                            visible: (root.view.gfxViews ?? []).length > 0
                            Repeater {
                                model: root.view.gfxViews ?? []
                                delegate: Rectangle {
                                    id: deskGfxChip
                                    required property var modelData
                                    readonly property bool selected: (root.view.selectedGfxView ?? "") === (deskGfxChip.modelData.id ?? "")
                                    width: deskGfxTxt.implicitWidth + Math.round(16 * root.px)
                                    height: Math.round(24 * root.px)
                                    radius: Math.round(6 * root.px)
                                    color: deskGfxChip.selected ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                    border.width: 1
                                    border.color: deskGfxChip.selected ? Kit.Tokens.accent : ThemeInk.hairline
                                    Text {
                                        id: deskGfxTxt
                                        anchors.centerIn: parent
                                        text: deskGfxChip.modelData.label ?? ""
                                        color: deskGfxChip.selected ? Kit.Tokens.overAccent : ThemeInk.text
                                        font.family: Kit.Tokens.faceInterface
                                        font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                    TapHandler {
                                        onTapped: root.debugModel.selectGfxView(deskGfxChip.modelData.id ?? "")
                                    }
                                }
                            }
                        }
                        Text {
                            visible: root.view.gfxView?.hasSummary ?? false
                            text: root.view.gfxView?.summary ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                        Text {
                            text: root.view.gfxMeta?.space ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                        Text {
                            text: root.view.gfxMeta?.frameText ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: Math.round(10 * root.px)
                        color: ThemeInk.surfaceRaised
                        border.width: 1
                        border.color: ThemeInk.hairline
                        Image {
                            visible: !(root.view.gfxView?.isCommands ?? false)
                            anchors.fill: parent
                            anchors.margins: Math.round(8 * root.px)
                            fillMode: Image.PreserveAspectFit
                            smooth: false
                            asynchronous: false
                            source: root.view.gfxView?.imageUrl ?? root.view.frameImageUrl ?? ""
                        }
                        ListView {
                            visible: root.view.gfxView?.isCommands ?? false
                            anchors.fill: parent
                            anchors.margins: Math.round(8 * root.px)
                            clip: true
                            spacing: Math.round(4 * root.px)
                            model: root.view.gfxView?.entries ?? []
                            delegate: Rectangle {
                                id: deskCmdRow
                                required property int index
                                required property var modelData
                                width: ListView.view.width
                                height: Math.round(28 * root.px)
                                radius: Math.round(5 * root.px)
                                color: ThemeInk.surface
                                border.width: 1
                                border.color: ThemeInk.hairline
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    anchors.leftMargin: Math.round(8 * root.px)
                                    anchors.right: parent.right
                                    anchors.rightMargin: Math.round(8 * root.px)
                                    elide: Text.ElideRight
                                    text: deskCmdRow.modelData.summary ?? ""
                                    color: ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                TapHandler {
                                    onTapped: root.debugModel.selectGfxCommand(deskCmdRow.index)
                                }
                            }
                        }
                        Text {
                            visible: (root.view.gfxView?.isCommands ?? false) && (root.view.gfxView?.entries ?? []).length === 0
                            anchors.centerIn: parent
                            text: root.labels.noCommandsLabel ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * root.px))
                        }
                    }
                }

                // Panel 7: Memory Hex Editor (Spaces, Seek, Write, Cursor Decode).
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
                            Layout.preferredWidth: Math.round(140 * root.px)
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

                        Rectangle {
                            Layout.preferredWidth: Math.round(105 * root.px)
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: writeValInput.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                            TextField {
                                id: writeValInput
                                anchors.fill: parent
                                leftPadding: Math.round(8 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.writePlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                background: Item {}
                                onAccepted: root.debugModel.writeMemory(root.view.memoryCursor?.addrHex ?? "", writeValInput.text, 1)
                            }
                        }

                        Rectangle {
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: Kit.Tokens.accent
                            implicitWidth: writeBtnTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: writeBtnTxt
                                anchors.centerIn: parent
                                text: root.labels.writeBtn ?? ""
                                color: Kit.Tokens.overAccent
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler {
                                onTapped: root.debugModel.writeMemory(root.view.memoryCursor?.addrHex ?? "", writeValInput.text, 1)
                            }
                        }

                        Rectangle {
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: (root.view.memOverlays?.heatmap ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: deskHeatTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskHeatTxt
                                anchors.centerIn: parent
                                text: (root.view.memOverlays?.heatmap ?? false) ? (root.labels.memHeatOn ?? "") : (root.labels.memHeatOff ?? "")
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.toggleMemHeatmap() }
                        }

                        Rectangle {
                            visible: root.view.memOverlays?.canCdl ?? false
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: (root.view.memOverlays?.cdl ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: deskCdlMemTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskCdlMemTxt
                                anchors.centerIn: parent
                                text: (root.view.memOverlays?.cdl ?? false) ? (root.labels.memCdlOn ?? "") : (root.labels.memCdlOff ?? "")
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.toggleMemCdlOverlay() }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)

                        Rectangle {
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.coronaSoft
                            implicitWidth: deskSearchKindTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskSearchKindTxt
                                anchors.centerIn: parent
                                text: root.view.memSearch?.kindLabel ?? ""
                                color: ThemeInk.corona
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.cycleMemSearchKind() }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: deskMemSearchInput.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                            TextField {
                                id: deskMemSearchInput
                                anchors.fill: parent
                                leftPadding: Math.round(8 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.memSearchPlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                background: Item {}
                                onAccepted: root.debugModel.runMemSearch(deskMemSearchInput.text)
                            }
                        }

                        Rectangle {
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: Kit.Tokens.accent
                            implicitWidth: deskMemSearchBtnTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskMemSearchBtnTxt
                                anchors.centerIn: parent
                                text: root.labels.memSearchBtn ?? ""
                                color: Kit.Tokens.overAccent
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.runMemSearch(deskMemSearchInput.text) }
                        }

                        Rectangle {
                            visible: deskMemSearchModel.count > 0
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: deskMemClrTxt.implicitWidth + Math.round(10 * root.px)
                            Text {
                                id: deskMemClrTxt
                                anchors.centerIn: parent
                                text: root.labels.memSearchClearBtn ?? ""
                                color: ThemeInk.muted
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.clearMemSearch() }
                        }

                        Text {
                            visible: (root.view.memSearch?.statusText ?? "").length > 0
                            text: root.view.memSearch?.statusText ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                    }

                    ListView {
                        visible: deskMemSearchModel.count > 0
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.round(78 * root.px)
                        clip: true
                        spacing: Math.round(2 * root.px)
                        model: deskMemSearchModel
                        delegate: Rectangle {
                            id: deskMsRow
                            required property int index
                            required property var item
                            width: ListView.view.width
                            height: Math.round(22 * root.px)
                            radius: Math.round(4 * root.px)
                            color: (root.view.memSearch?.cursor ?? 0) === deskMsRow.index ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.margins: Math.round(6 * root.px)
                                text: deskMsRow.item.summary ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                elide: Text.ElideRight
                            }
                            TapHandler { onTapped: root.debugModel.selectMemSearchMatch(deskMsRow.index) }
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
                                        delegate: Rectangle {
                                            id: hexCell
                                            required property int index
                                            required property string modelData
                                            readonly property int cellOffset: hexRow.index * 16 + hexCell.index
                                            readonly property bool selected: (root.view.memoryCursor?.offset ?? 0) === hexCell.cellOffset
                                            readonly property string heatBg: hexRow.modelData.cell_bgs?.[hexCell.index] ?? "transparent"
                                            readonly property string heatFg: hexRow.modelData.cell_fgs?.[hexCell.index] ?? ""
                                            width: hexCellTxt.implicitWidth + Math.round(4 * root.px)
                                            height: Math.round(18 * root.px)
                                            radius: Math.round(3 * root.px)
                                            color: hexCell.selected ? Kit.Tokens.accent : hexCell.heatBg
                                            Text {
                                                id: hexCellTxt
                                                anchors.centerIn: parent
                                                text: hexCell.modelData
                                                color: hexCell.selected ? Kit.Tokens.overAccent : (hexCell.heatFg.length > 0 ? hexCell.heatFg : ThemeInk.text)
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                                font.weight: hexCell.selected ? Kit.Tokens.weightTitle : Kit.Tokens.weightSentence
                                            }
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

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(12 * root.px)
                        Text {
                            text: root.labels.cursorHeading ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                        Text {
                            text: root.view.memoryCursor?.addrHex ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                        Text {
                            text: root.view.memoryCursor?.u8 ?? ""
                            color: ThemeInk.text
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                        Text {
                            text: root.view.memoryCursor?.u16le ?? ""
                            color: ThemeInk.text
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                        Text {
                            text: root.view.memoryCursor?.u32le ?? ""
                            color: ThemeInk.text
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                    }
                }

                // Panel 8: CPU & Registers + Switcher + Call Stack + Reg Edit.
                ColumnLayout {
                    visible: root.activeTab === (root.keys.cpu ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)
                        Repeater {
                            model: root.view.processors ?? []
                            delegate: Rectangle {
                                id: cpuChip
                                required property var modelData
                                readonly property bool current: (root.view.selectedCpu ?? 0) === (cpuChip.modelData.index ?? 0)
                                Layout.preferredHeight: Math.round(26 * root.px)
                                radius: Math.round(6 * root.px)
                                color: cpuChip.current ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                border.width: 1
                                border.color: cpuChip.current ? Kit.Tokens.accent : ThemeInk.hairline
                                implicitWidth: cpuChipTxt.implicitWidth + Math.round(12 * root.px)
                                Text {
                                    id: cpuChipTxt
                                    anchors.centerIn: parent
                                    text: cpuChip.modelData.name ?? ""
                                    color: cpuChip.current ? Kit.Tokens.overAccent : ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                TapHandler {
                                    onTapped: root.debugModel.selectCpu(cpuChip.modelData.index ?? 0)
                                }
                            }
                        }
                        Rectangle {
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.coronaSoft
                            implicitWidth: deskDisModeTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskDisModeTxt
                                anchors.centerIn: parent
                                text: root.view.disasmHintLabel ?? ""
                                color: ThemeInk.corona
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.cycleDisasmHint() }
                        }
                        Item { Layout.fillWidth: true }
                        Rectangle {
                            visible: root.view.writableRegisters ?? false
                            Layout.preferredWidth: Math.round(70 * root.px)
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(5 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: ThemeInk.hairline
                            TextField {
                                id: regNameInput
                                anchors.fill: parent
                                leftPadding: Math.round(6 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.regNamePlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                background: Item {}
                            }
                        }
                        Rectangle {
                            visible: root.view.writableRegisters ?? false
                            Layout.preferredWidth: Math.round(90 * root.px)
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(5 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: ThemeInk.hairline
                            TextField {
                                id: regValInput
                                anchors.fill: parent
                                leftPadding: Math.round(6 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.regValPlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                background: Item {}
                                onAccepted: root.debugModel.setRegister(regNameInput.text, regValInput.text)
                            }
                        }
                        Rectangle {
                            visible: root.view.writableRegisters ?? false
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(5 * root.px)
                            color: Kit.Tokens.accent
                            implicitWidth: setRegTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: setRegTxt
                                anchors.centerIn: parent
                                text: root.labels.setRegBtn ?? ""
                                color: Kit.Tokens.overAccent
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler {
                                onTapped: root.debugModel.setRegister(regNameInput.text, regValInput.text)
                            }
                        }
                    }

                    Flow {
                        visible: root.view.cdl?.supported ?? false
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)
                        Text {
                            visible: (root.view.cdl?.coverageText ?? "").length > 0
                            text: root.view.cdl?.coverageText ?? ""
                            color: (root.view.cdl?.armed ?? false) ? ThemeInk.success : ThemeInk.corona
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(9, Math.round(10 * root.px))
                        }
                        Rectangle {
                            height: Math.round(22 * root.px)
                            radius: Math.round(5 * root.px)
                            color: (root.view.cdl?.armed ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskCdlArmTxt.implicitWidth + Math.round(10 * root.px)
                            Text {
                                id: deskCdlArmTxt
                                anchors.centerIn: parent
                                text: (root.view.cdl?.armed ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? "")
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.cdlToggleArm() }
                        }
                        Rectangle {
                            height: Math.round(22 * root.px)
                            radius: Math.round(5 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskCdlClrTxt.implicitWidth + Math.round(10 * root.px)
                            Text {
                                id: deskCdlClrTxt
                                anchors.centerIn: parent
                                text: root.labels.clearBtn ?? ""
                                color: ThemeInk.text
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.cdlClear() }
                        }
                        Rectangle {
                            height: Math.round(22 * root.px)
                            radius: Math.round(5 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskCdlSavTxt.implicitWidth + Math.round(10 * root.px)
                            Text {
                                id: deskCdlSavTxt
                                anchors.centerIn: parent
                                text: root.labels.cdlSaveBtn ?? ""
                                color: ThemeInk.text
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.cdlSave() }
                        }
                        Rectangle {
                            height: Math.round(22 * root.px)
                            radius: Math.round(5 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskCdlLdTxt.implicitWidth + Math.round(10 * root.px)
                            Text {
                                id: deskCdlLdTxt
                                anchors.centerIn: parent
                                text: root.labels.cdlLoadBtn ?? ""
                                color: ThemeInk.text
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.cdlLoad() }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: Math.round(12 * root.px)

                        ListView {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            spacing: Math.round(3 * root.px)
                            model: deskDisasmModel
                            delegate: Rectangle {
                                id: disRow
                                required property int index
                                required property var item
                                width: ListView.view.width
                                height: Math.round(24 * root.px)
                                color: (disRow.item.isPc ?? false) ? ThemeInk.attentionFill : ThemeInk.surfaceRaised
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: Math.round(8 * root.px)
                                    anchors.rightMargin: Math.round(8 * root.px)
                                    spacing: Math.round(8 * root.px)
                                    Text {
                                        visible: (disRow.item.cdlBadge ?? "").length > 0
                                        text: disRow.item.cdlBadge ?? ""
                                        color: (disRow.item.cdlColor ?? "").length > 0 ? disRow.item.cdlColor : ThemeInk.dim
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                    Text {
                                        text: disRow.item.addrHex ?? ""
                                        color: ThemeInk.corona
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                    Text {
                                        text: disRow.item.mnemonic ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        elide: Text.ElideRight
                                        text: disRow.item.operands ?? ""
                                        color: ThemeInk.text
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                }
                                TapHandler {
                                    onTapped: root.debugModel.selectDisasmRow(disRow.index)
                                }
                            }
                        }

                        ColumnLayout {
                            Layout.preferredWidth: Math.round(220 * root.px)
                            Layout.fillHeight: true
                            spacing: Math.round(8 * root.px)

                            ListView {
                                Layout.fillWidth: true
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
                                            text: regRow.modelData.valueHex ?? ""
                                            color: ThemeInk.textStrong
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                        }
                                    }
                                }
                            }

                            Text {
                                text: root.labels.stackHeading ?? ""
                                color: ThemeInk.muted
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                font.weight: Kit.Tokens.weightTitle
                            }

                            ListView {
                                Layout.fillWidth: true
                                Layout.preferredHeight: Math.round(110 * root.px)
                                clip: true
                                spacing: Math.round(2 * root.px)
                                model: root.view.callStack ?? []
                                delegate: Text {
                                    id: stkRow
                                    required property var modelData
                                    text: stkRow.modelData.summary ?? ""
                                    color: ThemeInk.dim
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                }
                            }
                        }
                    }
                }

                // Panel 9: Audio, DMA & Vectors.
                ColumnLayout {
                    visible: root.activeTab === (root.keys.audio ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)

                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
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

                    ListView {
                        visible: (root.view.dmaChannels ?? []).length > 0
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.round(96 * root.px)
                        clip: true
                        model: root.view.dmaChannels ?? []
                        delegate: Text {
                            id: dmaRow
                            required property var modelData
                            text: dmaRow.modelData.summary ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                    }

                    ListView {
                        visible: (root.view.vectors ?? []).length > 0
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.round(96 * root.px)
                        clip: true
                        model: root.view.vectors ?? []
                        delegate: Text {
                            id: vecRow
                            required property var modelData
                            text: vecRow.modelData.summary ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                        }
                    }
                }

                // Panel 10: Breakpoints & Data Watches.
                ColumnLayout {
                    visible: root.activeTab === (root.keys.breakpoints ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: ThemeInk.hairline
                            TextField {
                                id: bpInput
                                anchors.fill: parent
                                leftPadding: Math.round(8 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.bpPlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                background: Item {}
                                onAccepted: root.debugModel.toggleBreakpoint(bpInput.text)
                            }
                        }
                        Rectangle {
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: Kit.Tokens.accent
                            implicitWidth: toggleBpTxt.implicitWidth + Math.round(14 * root.px)
                            Text {
                                id: toggleBpTxt
                                anchors.centerIn: parent
                                text: root.labels.toggleBpBtn ?? ""
                                color: Kit.Tokens.overAccent
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler {
                                onTapped: root.debugModel.toggleBreakpoint(bpInput.text)
                            }
                        }
                    }

                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(4 * root.px)
                        model: root.view.breakpoints?.all ?? []
                        delegate: Rectangle {
                            id: bpItemRow
                            required property var modelData
                            width: ListView.view.width
                            height: Math.round(30 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Math.round(10 * root.px)
                                anchors.rightMargin: Math.round(10 * root.px)
                                Text {
                                    Layout.fillWidth: true
                                    text: bpItemRow.modelData.summary ?? ""
                                    color: ThemeInk.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                Text {
                                    text: root.labels.removeBtn ?? ""
                                    color: ThemeInk.error
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    TapHandler {
                                        onTapped: root.debugModel.removeBreakpoint(bpItemRow.modelData.id ?? -1)
                                    }
                                }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)
                        Rectangle {
                            Layout.preferredWidth: Math.round(110 * root.px)
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: ThemeInk.hairline
                            TextField {
                                id: watchSpaceInput
                                anchors.fill: parent
                                leftPadding: Math.round(8 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.watchSpacePlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                background: Item {}
                            }
                        }
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: ThemeInk.hairline
                            TextField {
                                id: watchAddrInput
                                anchors.fill: parent
                                leftPadding: Math.round(8 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.watchAddrPlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                background: Item {}
                                onAccepted: root.debugModel.addWatch(watchSpaceInput.text, watchAddrInput.text, 1)
                            }
                        }
                        Rectangle {
                            Layout.preferredHeight: Math.round(28 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: addWatchTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: addWatchTxt
                                anchors.centerIn: parent
                                text: root.labels.addWatchBtn ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler {
                                onTapped: root.debugModel.addWatch(watchSpaceInput.text, watchAddrInput.text, 1)
                            }
                        }
                    }

                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(4 * root.px)
                        model: root.view.watches ?? []
                        delegate: Rectangle {
                            id: wRow
                            required property var modelData
                            width: ListView.view.width
                            height: Math.round(30 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Math.round(10 * root.px)
                                anchors.rightMargin: Math.round(10 * root.px)
                                Text {
                                    Layout.fillWidth: true
                                    text: wRow.modelData.summary ?? ""
                                    color: ThemeInk.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                                Text {
                                    text: root.labels.removeBtn ?? ""
                                    color: ThemeInk.error
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    TapHandler {
                                        onTapped: root.debugModel.removeWatch(wRow.modelData.id ?? -1)
                                    }
                                }
                            }
                        }
                    }
                }

                // Panel 10B: Instruction Trace Logger.
                ColumnLayout {
                    objectName: "desktopDebugTrace"
                    visible: root.activeTab === (root.keys.trace ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)
                        Rectangle {
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: (root.view.trace?.armed ?? false) ? ThemeInk.coronaSoft : Kit.Tokens.accent
                            implicitWidth: deskTrArmTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskTrArmTxt
                                anchors.centerIn: parent
                                text: (root.view.trace?.armed ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? "")
                                color: (root.view.trace?.armed ?? false) ? ThemeInk.textStrong : Kit.Tokens.overAccent
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.traceToggleArm() }
                        }
                        Rectangle {
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: deskTrClrTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskTrClrTxt
                                anchors.centerIn: parent
                                text: root.labels.clearBtn ?? ""
                                color: ThemeInk.text
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.traceClear() }
                        }
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.inputSurface
                            border.width: 1
                            border.color: ThemeInk.hairline
                            TextField {
                                id: deskTraceCondInput
                                anchors.fill: parent
                                leftPadding: Math.round(8 * root.px)
                                color: ThemeInk.textStrong
                                placeholderTextColor: ThemeInk.dim
                                placeholderText: root.labels.traceFilterPlaceholder ?? ""
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                background: Item {}
                                onAccepted: root.debugModel.traceSetCondition(deskTraceCondInput.text)
                            }
                        }
                        Rectangle {
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: (root.view.trace?.streaming ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: deskTrStrTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskTrStrTxt
                                anchors.centerIn: parent
                                text: (root.view.trace?.streaming ?? false) ? (root.labels.traceStreamOn ?? "") : (root.labels.traceStreamOff ?? "")
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.traceToggleStream() }
                        }
                        Rectangle {
                            Layout.preferredHeight: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            implicitWidth: deskTrExpTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskTrExpTxt
                                anchors.centerIn: parent
                                text: root.labels.traceExportBtn ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.traceExport() }
                        }
                    }

                    Text {
                        text: root.view.trace?.statusText ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }

                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(2 * root.px)
                        model: deskTraceModel
                        delegate: Rectangle {
                            id: deskTrRow
                            required property int index
                            required property var item
                            width: ListView.view.width
                            height: Math.round(22 * root.px)
                            color: (root.view.trace?.cursor ?? 0) === deskTrRow.index ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.margins: Math.round(6 * root.px)
                                text: deskTrRow.item.summary ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                elide: Text.ElideRight
                            }
                            TapHandler { onTapped: root.debugModel.selectTraceRow(deskTrRow.index) }
                        }
                    }
                }

                // Panel 10C: Hardware Event Viewer (Raster Canvas + Crosshair + Category Filters + Step Scanline/Dot).
                ColumnLayout {
                    objectName: "desktopDebugEvents"
                    visible: root.activeTab === (root.keys.events ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)

                    Flow {
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)
                        Rectangle {
                            height: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: (root.view.hwEvents?.armed ?? false) ? ThemeInk.coronaSoft : Kit.Tokens.accent
                            width: deskEvArmTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskEvArmTxt
                                anchors.centerIn: parent
                                text: (root.view.hwEvents?.armed ?? false) ? (root.labels.disarmBtn ?? "") : (root.labels.armBtn ?? "")
                                color: (root.view.hwEvents?.armed ?? false) ? ThemeInk.textStrong : Kit.Tokens.overAccent
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.hwEventsToggleArm() }
                        }
                        Rectangle {
                            height: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskEvSlTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskEvSlTxt
                                anchors.centerIn: parent
                                text: root.labels.stepScanlineBtn ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.runControl(root.ops.stepScanline ?? "") }
                        }
                        Rectangle {
                            height: Math.round(26 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            width: deskEvDotTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskEvDotTxt
                                anchors.centerIn: parent
                                text: root.labels.stepDotBtn ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.runControl(root.ops.stepDot ?? "") }
                        }
                        Repeater {
                            model: root.view.hwEvents?.categories ?? []
                            delegate: Rectangle {
                                id: deskEvCat
                                required property var modelData
                                height: Math.round(24 * root.px)
                                radius: Math.round(5 * root.px)
                                color: (deskEvCat.modelData.active ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                                border.width: 1
                                border.color: ThemeInk.hairline
                                width: deskEvCatTxt.implicitWidth + Math.round(10 * root.px)
                                Text {
                                    id: deskEvCatTxt
                                    anchors.centerIn: parent
                                    text: deskEvCat.modelData.label ?? ""
                                    color: ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                }
                                TapHandler { onTapped: root.debugModel.hwEventsToggleCategory(deskEvCat.modelData.bit ?? 0) }
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: Math.round(10 * root.px)

                        Item {
                            id: deskEvCanvasWrap
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.preferredWidth: 55
                            Image {
                                anchors.fill: parent
                                fillMode: Image.Stretch
                                smooth: false
                                cache: false
                                source: root.view.hwEventsImageUrl ?? ""
                            }
                            Rectangle {
                                visible: (root.view.hwEventsImageUrl ?? "").length > 0
                                x: (root.view.hwEvents?.crosshairX ?? 0) * deskEvCanvasWrap.width
                                y: 0
                                width: 1
                                height: deskEvCanvasWrap.height
                                color: ThemeInk.corona
                            }
                            Rectangle {
                                visible: (root.view.hwEventsImageUrl ?? "").length > 0
                                x: 0
                                y: (root.view.hwEvents?.crosshairY ?? 0) * deskEvCanvasWrap.height
                                width: deskEvCanvasWrap.width
                                height: 1
                                color: ThemeInk.corona
                            }
                            TapHandler {
                                onTapped: (pt) => root.debugModel.probeHwEventAt(
                                    pt.position.x / Math.max(1, deskEvCanvasWrap.width),
                                    pt.position.y / Math.max(1, deskEvCanvasWrap.height)
                                )
                            }
                        }

                        ListView {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.preferredWidth: 45
                            clip: true
                            spacing: Math.round(2 * root.px)
                            model: deskHwEventsModel
                            delegate: Rectangle {
                                id: deskEvRow
                                required property int index
                                required property var item
                                width: ListView.view.width
                                height: Math.round(22 * root.px)
                                color: (root.view.hwEvents?.cursor ?? 0) === deskEvRow.index ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    anchors.margins: Math.round(6 * root.px)
                                    text: deskEvRow.item.summary ?? ""
                                    color: ThemeInk.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                    elide: Text.ElideRight
                                }
                                TapHandler { onTapped: root.debugModel.selectHwEvent(deskEvRow.index) }
                            }
                        }
                    }

                    Text {
                        text: root.view.hwEvents?.rasterText ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                    }
                }

                // Panel 10D: Decoded MMIO Bitfield Inspector & Hardware Units.
                ColumnLayout {
                    objectName: "desktopDebugUnits"
                    visible: root.activeTab === (root.keys.units ?? "") && root.panelNotice.length === 0
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)

                    Flow {
                        visible: (root.view.mmio?.groups ?? []).length > 0
                        Layout.fillWidth: true
                        spacing: Math.round(6 * root.px)
                        Rectangle {
                            height: Math.round(24 * root.px)
                            radius: Math.round(5 * root.px)
                            color: (root.view.mmio?.selectedGroup ?? "").length === 0 ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                            width: deskMmioAllTxt.implicitWidth + Math.round(12 * root.px)
                            Text {
                                id: deskMmioAllTxt
                                anchors.centerIn: parent
                                text: root.labels.mmioAllGroups ?? ""
                                color: (root.view.mmio?.selectedGroup ?? "").length === 0 ? Kit.Tokens.overAccent : ThemeInk.text
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                            }
                            TapHandler { onTapped: root.debugModel.selectMmioGroup("") }
                        }
                        Repeater {
                            model: root.view.mmio?.groups ?? []
                            delegate: Rectangle {
                                id: deskMmioGrp
                                required property var modelData
                                readonly property bool active: (root.view.mmio?.selectedGroup ?? "") === (deskMmioGrp.modelData ?? "")
                                height: Math.round(24 * root.px)
                                radius: Math.round(5 * root.px)
                                color: deskMmioGrp.active ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                width: deskMmioGrpTxt.implicitWidth + Math.round(12 * root.px)
                                Text {
                                    id: deskMmioGrpTxt
                                    anchors.centerIn: parent
                                    text: deskMmioGrp.modelData ?? ""
                                    color: deskMmioGrp.active ? Kit.Tokens.overAccent : ThemeInk.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                }
                                TapHandler { onTapped: root.debugModel.selectMmioGroup(deskMmioGrp.modelData ?? "") }
                            }
                        }
                    }

                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(6 * root.px)
                        model: deskMmioModel
                        delegate: Rectangle {
                            id: deskMmioRow
                            required property int index
                            required property var item
                            width: ListView.view.width
                            height: deskMmioCol.implicitHeight + Math.round(12 * root.px)
                            radius: Math.round(6 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            Column {
                                id: deskMmioCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: Math.round(6 * root.px)
                                spacing: Math.round(4 * root.px)
                                RowLayout {
                                    width: parent.width
                                    Text {
                                        text: deskMmioRow.item.title ?? ""
                                        color: ThemeInk.corona
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                    Item { Layout.fillWidth: true }
                                    Text {
                                        text: deskMmioRow.item.valueHex ?? ""
                                        color: ThemeInk.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    }
                                    TapHandler { onTapped: root.debugModel.selectMmioReg(deskMmioRow.index) }
                                }
                                Flow {
                                    width: parent.width
                                    spacing: Math.round(4 * root.px)
                                    Repeater {
                                        model: deskMmioRow.item.fields ?? []
                                        delegate: Rectangle {
                                            id: deskFChip
                                            required property int index
                                            required property var modelData
                                            height: Math.round(20 * root.px)
                                            radius: Math.round(4 * root.px)
                                            color: (deskFChip.modelData.active ?? false) ? ThemeInk.coronaSoft : ThemeInk.inputSurface
                                            border.width: 1
                                            border.color: ThemeInk.hairline
                                            width: deskFChipTxt.implicitWidth + Math.round(10 * root.px)
                                            Text {
                                                id: deskFChipTxt
                                                anchors.centerIn: parent
                                                text: deskFChip.modelData.chipText ?? ""
                                                color: ThemeInk.textStrong
                                                font.family: Kit.Tokens.faceCode
                                                font.pixelSize: Math.max(9, Math.round(10 * root.px))
                                            }
                                            TapHandler {
                                                onTapped: {
                                                    if (deskFChip.modelData.canToggle ?? false) {
                                                        root.debugModel.toggleMmioField(deskMmioRow.index, deskFChip.index)
                                                    } else {
                                                        root.debugModel.selectMmioReg(deskMmioRow.index)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Panel 11: DianaSh CLI REPL.
                ColumnLayout {
                    visible: root.activeTab === (root.keys.cli ?? "")
                    anchors.fill: parent
                    anchors.margins: Math.round(14 * root.px)
                    spacing: Math.round(8 * root.px)

                    ListView {
                        id: deskCliList
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(6 * root.px)
                        model: deskCliModel
                        onCountChanged: deskCliList.positionViewAtEnd()
                        delegate: Rectangle {
                            id: cliEntry
                            required property var item
                            width: ListView.view.width
                            height: cliCol.implicitHeight + Math.round(14 * root.px)
                            radius: Math.round(8 * root.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: (cliEntry.item.ok ?? true) ? ThemeInk.hairline : ThemeInk.error
                            ColumnLayout {
                                id: cliCol
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                anchors.margins: Math.round(8 * root.px)
                                spacing: Math.round(4 * root.px)
                                Text {
                                    Layout.fillWidth: true
                                    text: cliEntry.item.command ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    font.weight: Kit.Tokens.weightTitle
                                }
                                Text {
                                    Layout.fillWidth: true
                                    wrapMode: Text.WrapAnywhere
                                    text: cliEntry.item.output ?? ""
                                    color: (cliEntry.item.ok ?? true) ? ThemeInk.text : ThemeInk.error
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
                                text: root.debugModel.cliDraft
                                onTextEdited: root.debugModel.cliDraft = cliInput.text
                                Keys.onUpPressed: root.debugModel.recallCliHistory(-1)
                                Keys.onDownPressed: root.debugModel.recallCliHistory(1)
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
                                visible: (root.view.inspector?.alt_space ?? "").length > 0
                                Layout.fillWidth: true
                                Layout.preferredHeight: Math.round(30 * root.px)
                                radius: Math.round(7 * root.px)
                                color: ThemeInk.surfaceRaised
                                border.width: 1
                                border.color: ThemeInk.hairline
                                Text {
                                    anchors.centerIn: parent
                                    text: root.labels.tileJumpBtn ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    font.weight: Kit.Tokens.weightTitle
                                }
                                TapHandler {
                                    onTapped: root.debugModel.jumpToObjectAltMemory()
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
