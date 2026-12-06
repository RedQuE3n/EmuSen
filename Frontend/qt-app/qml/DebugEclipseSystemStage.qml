pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// System stage panels: Stack Health, System Telemetry, and DianaSh CLI.
Item {
    id: stage
    required property var host

    Connections {
        target: stage.host.debugModel
        function onTelemetryScrollRequested(delta) { bpTelFlick.contentY = Math.max(0, Math.min(Math.max(0, bpTelFlick.contentHeight - bpTelFlick.height), bpTelFlick.contentY + delta)) }
    }

    EclipseListModel { id: stackThreadsModel; rows: stage.host.debugModel.stackThreadsRowsJson }
    EclipseListModel { id: stackEventsModel; rows: stage.host.debugModel.stackEventsRowsJson }
    EclipseListModel { id: cliModel; rows: stage.host.debugModel.cliRowsJson }

    component SubsystemCard: Rectangle {
        id: subCard
        required property string heading
        required property string badgeText
        property color badgeColor: Kit.Tokens.textStrong
        required property string line1
        required property string line2
        Layout.fillWidth: true
        Layout.preferredHeight: 82 * stage.host.boardUnit
        radius: 12 * stage.host.boardUnit
        color: Kit.Tokens.inputSurface
        border.width: Math.max(1, 1 * stage.host.boardUnit)
        border.color: ThemeInk.hairline
        clip: true

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 10 * stage.host.boardUnit
            spacing: 3 * stage.host.boardUnit
            RowLayout {
                Layout.fillWidth: true
                CardLine { unit: stage.host.boardUnit; boardLine: true; text: subCard.heading; size: 13; weight: Font.Bold; color: ThemeInk.corona }
                Item { Layout.fillWidth: true }
                CardLine { unit: stage.host.boardUnit; boardLine: true; text: subCard.badgeText; size: 11; weight: Font.Bold; color: subCard.badgeColor }
            }
            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: subCard.line1; color: Kit.Tokens.text; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * stage.host.boardUnit)) }
            Text { Layout.fillWidth: true; elide: Text.ElideRight; text: subCard.line2; color: ThemeInk.muted; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * stage.host.boardUnit)) }
        }
    }

    // 1B. STACK HEALTH & FLIGHT RECORDER PANEL (Telemetry Sub-Tab).
    ColumnLayout {
        id: bpStackPanel
        objectName: "debugEclipseStackHealth"
        visible: stage.host.activeTab === (stage.host.keys.stack ?? "")
        anchors.fill: parent
        spacing: 12 * stage.host.boardUnit

        // Health Banner + Dump Diagnostics (X) Control.
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: bpStackBannerCol.implicitHeight + 20 * stage.host.boardUnit
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: (stage.host.stackHealth.isStall ?? false) ? ThemeInk.error : ((stage.host.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.hairline)

            ColumnLayout {
                id: bpStackBannerCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 10 * stage.host.boardUnit
                spacing: 6 * stage.host.boardUnit

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10 * stage.host.boardUnit

                    Rectangle {
                        Layout.preferredHeight: 28 * stage.host.boardUnit
                        Layout.preferredWidth: bpStackHealthBadgeTxt.implicitWidth + 18 * stage.host.boardUnit
                        radius: height / 2
                        color: (stage.host.stackHealth.isStall ?? false) ? ThemeInk.errorFill : ((stage.host.stackHealth.isWait ?? false) ? ThemeInk.attentionFill : ThemeInk.successFill)
                        border.width: Math.max(1, 1 * stage.host.boardUnit)
                        border.color: (stage.host.stackHealth.isStall ?? false) ? ThemeInk.error : ((stage.host.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)

                        Text {
                            id: bpStackHealthBadgeTxt
                            anchors.centerIn: parent
                            text: stage.host.stackHealth.health ?? ""
                            color: (stage.host.stackHealth.isStall ?? false) ? ThemeInk.error : ((stage.host.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(13 * stage.host.boardUnit))
                            font.weight: Font.Bold
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: stage.host.stackHealth.summaryLine ?? ""
                        color: Kit.Tokens.textStrong
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(11, Math.round(13 * stage.host.boardUnit))
                    }

                    DebugEclipseActionPill {
                        objectName: "debugEclipseStackDumpBtn"
                        boardUnit: stage.host.boardUnit
                        text: stage.host.labels.stackDumpPadBtn ?? ""
                        primary: true
                        pillHeight: 30 * stage.host.boardUnit
                        fontSize: 12
                        onTriggered: stage.host.debugModel.dumpStackDiagnostics()
                    }

                    DebugEclipseActionPill {
                        objectName: "debugEclipseStackRefreshBtn"
                        boardUnit: stage.host.boardUnit
                        text: stage.host.labels.refreshBtn ?? ""
                        pillHeight: 30 * stage.host.boardUnit
                        fontSize: 12
                        onTriggered: stage.host.debugModel.refresh()
                    }
                }

                Text {
                    visible: (stage.host.stackHealth.stallDetail ?? "").length > 0
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: stage.host.stackHealth.stallDetail ?? ""
                    color: ThemeInk.error
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                }

                Text {
                    objectName: "debugEclipseStackDumpPath"
                    visible: (stage.host.stackHealth.dumpBanner ?? "").length > 0
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: stage.host.stackHealth.dumpBanner ?? ""
                    color: ThemeInk.success
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                }
            }
        }

        // 3-Column Subsystem Summary Strip (Crystal Gate / Picture Feed / Audio & UI).
        RowLayout {
            Layout.fillWidth: true
            spacing: 10 * stage.host.boardUnit

            SubsystemCard {
                heading: stage.host.labels.stackCrystalHeading ?? ""
                badgeText: stage.host.stackHealth.crystalGate?.ownerText ?? ""
                line1: stage.host.stackHealth.crystalGate?.line1 ?? ""
                line2: stage.host.stackHealth.crystalGate?.line2 ?? ""
            }

            SubsystemCard {
                heading: stage.host.labels.stackFeedHeading ?? ""
                badgeText: stage.host.stackHealth.pictureFeed?.builderPhase ?? ""
                badgeColor: ThemeInk.success
                line1: stage.host.stackHealth.pictureFeed?.line1 ?? ""
                line2: stage.host.stackHealth.pictureFeed?.line2 ?? ""
            }

            SubsystemCard {
                heading: stage.host.labels.stackAudioUiHeading ?? ""
                badgeText: stage.host.stackHealth.audioUi?.screenText ?? ""
                line1: stage.host.stackHealth.audioUi?.line1 ?? ""
                line2: stage.host.stackHealth.audioUi?.line2 ?? ""
            }
        }

        // 2-Column Live Threads + Flight Recorder Ring Split.
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 12 * stage.host.boardUnit

            // Named OS Threads Table.
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 12
                radius: 14 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: (stage.host.stackHealth.pane ?? 0) === 0 ? ThemeInk.corona : ThemeInk.hairline
                clip: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 12 * stage.host.boardUnit
                    spacing: 8 * stage.host.boardUnit

                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.stackHealth.threadsTitle ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }

                    Text {
                        visible: stackThreadsList.count === 0
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: stage.host.labels.stackThreadsEmpty ?? ""
                        color: ThemeInk.muted
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(13 * stage.host.boardUnit))
                    }

                    ListView {
                        id: stackThreadsList
                        objectName: "debugEclipseStackThreadsList"
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: 4 * stage.host.boardUnit
                        model: stackThreadsModel
                        delegate: Rectangle {
                            id: stackThrRow
                            required property int index
                            required property var item
                            readonly property bool sel: stackThrRow.item.selected ?? false
                            width: stackThreadsList.width
                            height: 34 * stage.host.boardUnit
                            radius: 8 * stage.host.boardUnit
                            color: stackThrRow.sel ? Qt.alpha(ThemeInk.corona, 0.20) : Kit.Tokens.surfaceRaised
                            border.width: stackThrRow.sel ? Math.max(1, 1 * stage.host.boardUnit) : 0
                            border.color: ThemeInk.corona

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 8 * stage.host.boardUnit
                                anchors.rightMargin: 8 * stage.host.boardUnit
                                spacing: 6 * stage.host.boardUnit

                                Rectangle {
                                    Layout.preferredHeight: 20 * stage.host.boardUnit
                                    Layout.preferredWidth: 46 * stage.host.boardUnit
                                    radius: height / 2
                                    color: (stackThrRow.item.isStall ?? false) ? ThemeInk.errorFill : ((stackThrRow.item.isWait ?? false) ? ThemeInk.attentionFill : ThemeInk.successFill)
                                    Text {
                                        anchors.centerIn: parent
                                        text: stackThrRow.item.badge ?? ""
                                        color: (stackThrRow.item.isStall ?? false) ? ThemeInk.error : ((stackThrRow.item.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(9, Math.round(10 * stage.host.boardUnit))
                                        font.weight: Font.Bold
                                    }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: stackThrRow.item.name ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                                    font.weight: Font.DemiBold
                                }

                                Text {
                                    Layout.preferredWidth: 100 * stage.host.boardUnit
                                    elide: Text.ElideRight
                                    text: stackThrRow.item.phase ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * stage.host.boardUnit))
                                }

                                Text {
                                    Layout.preferredWidth: 64 * stage.host.boardUnit
                                    horizontalAlignment: Text.AlignRight
                                    elide: Text.ElideRight
                                    text: stackThrRow.item.ageText ?? ""
                                    color: ThemeInk.muted
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * stage.host.boardUnit))
                                }
                            }

                            TapHandler {
                                onTapped: {
                                    stage.host.debugModel.selectStackThread(stackThrRow.index)
                                    stage.host.debugModel.focusZone = 1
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
                radius: 14 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: (stage.host.stackHealth.pane ?? 0) === 1 ? ThemeInk.corona : ThemeInk.hairline
                clip: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 12 * stage.host.boardUnit
                    spacing: 8 * stage.host.boardUnit

                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.stackHealth.eventsTitle ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }

                    Text {
                        visible: stackEventsList.count === 0
                        Layout.fillWidth: true
                        wrapMode: Text.WordWrap
                        text: stage.host.labels.stackEventsEmpty ?? ""
                        color: ThemeInk.muted
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(13 * stage.host.boardUnit))
                    }

                    ListView {
                        id: stackEventsList
                        objectName: "debugEclipseStackEventsList"
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: 4 * stage.host.boardUnit
                        model: stackEventsModel
                        delegate: Rectangle {
                            id: stackEvRow
                            required property int index
                            required property var item
                            readonly property bool sel: stackEvRow.item.selected ?? false
                            width: stackEventsList.width
                            height: 30 * stage.host.boardUnit
                            radius: 6 * stage.host.boardUnit
                            color: stackEvRow.sel ? Qt.alpha(ThemeInk.corona, 0.20) : Kit.Tokens.surfaceRaised
                            border.width: stackEvRow.sel ? Math.max(1, 1 * stage.host.boardUnit) : 0
                            border.color: ThemeInk.corona

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 8 * stage.host.boardUnit
                                anchors.rightMargin: 8 * stage.host.boardUnit
                                spacing: 6 * stage.host.boardUnit

                                Text {
                                    Layout.preferredWidth: 44 * stage.host.boardUnit
                                    elide: Text.ElideRight
                                    text: stackEvRow.item.seqText ?? ""
                                    color: ThemeInk.dim
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(11 * stage.host.boardUnit))
                                }

                                Text {
                                    Layout.preferredWidth: 80 * stage.host.boardUnit
                                    elide: Text.ElideRight
                                    text: stackEvRow.item.deltaText ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(11 * stage.host.boardUnit))
                                }

                                Text {
                                    Layout.preferredWidth: 72 * stage.host.boardUnit
                                    elide: Text.ElideRight
                                    text: stackEvRow.item.sub ?? ""
                                    color: (stackEvRow.item.isError ?? false) ? ThemeInk.error : ((stackEvRow.item.isWarn ?? false) ? ThemeInk.attention : ThemeInk.muted)
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(11 * stage.host.boardUnit))
                                    font.weight: Font.DemiBold
                                }

                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: stackEvRow.item.msg ?? ""
                                    color: Kit.Tokens.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(11 * stage.host.boardUnit))
                                }
                            }

                            TapHandler {
                                onTapped: {
                                    stage.host.debugModel.selectStackEvent(stackEvRow.index)
                                    stage.host.debugModel.focusZone = 1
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
        visible: stage.host.activeTab === (stage.host.keys.telemetry ?? "")
        anchors.fill: parent
        contentHeight: telCol.implicitHeight
        clip: true

        Column {
            id: telCol
            width: bpTelFlick.width
            spacing: 16 * stage.host.boardUnit

            Row {
                width: parent.width
                spacing: 16 * stage.host.boardUnit

                // Host Hardware Card
                Rectangle {
                    width: (parent.width - 16 * stage.host.boardUnit) / 2
                    height: Math.max(hostCardCol.implicitHeight, procCardCol.implicitHeight) + 36 * stage.host.boardUnit
                    radius: 16 * stage.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: Math.max(1, 1 * stage.host.boardUnit)
                    border.color: ThemeInk.hairline

                    Column {
                        id: hostCardCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 18 * stage.host.boardUnit
                        spacing: 10 * stage.host.boardUnit

                        CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.telLabels.hostHeading ?? ""; size: 18; weight: Font.Bold; color: ThemeInk.corona }
                        CardLine { width: parent.width; elide: Text.ElideRight; unit: stage.host.boardUnit; boardLine: true; text: stage.host.hostTel.cpuModel ?? ""; size: 15; weight: Font.DemiBold; color: Kit.Tokens.textStrong }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.hostTel.topology ?? ""; size: 13; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.hostTel.cpuPctText ?? ""; size: 14; weight: Font.Bold; color: Kit.Tokens.textStrong }
                        }
                        Rectangle {
                            width: parent.width
                            height: 8 * stage.host.boardUnit
                            radius: 4 * stage.host.boardUnit
                            color: ThemeInk.track
                            Rectangle {
                                width: parent.width * (stage.host.hostTel.cpuRatio ?? 0)
                                height: parent.height
                                radius: parent.radius
                                color: Kit.Tokens.accent
                            }
                        }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.telLabels.memLabel ?? ""; size: 13; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.hostTel.memText ?? ""; size: 13; color: Kit.Tokens.textStrong }
                        }
                        Rectangle {
                            width: parent.width
                            height: 8 * stage.host.boardUnit
                            radius: 4 * stage.host.boardUnit
                            color: ThemeInk.track
                            Rectangle {
                                width: parent.width * (stage.host.hostTel.memRatio ?? 0)
                                height: parent.height
                                radius: parent.radius
                                color: ThemeInk.corona
                            }
                        }
                        CardLine { width: parent.width; elide: Text.ElideRight; unit: stage.host.boardUnit; boardLine: true; text: stage.host.hostTel.gpuName ?? ""; size: 13; color: Kit.Tokens.text }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.hostTel.gpuBusyText ?? ""; size: 13; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.hostTel.gpuVramText ?? ""; size: 13; color: Kit.Tokens.text }
                        }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.hostTel.clockText ?? ""; size: 12; color: ThemeInk.dim }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.hostTel.gpuTempText ?? ""; size: 12; color: ThemeInk.dim }
                        }
                    }
                }

                // Process Card
                Rectangle {
                    width: (parent.width - 16 * stage.host.boardUnit) / 2
                    height: Math.max(hostCardCol.implicitHeight, procCardCol.implicitHeight) + 36 * stage.host.boardUnit
                    radius: 16 * stage.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: Math.max(1, 1 * stage.host.boardUnit)
                    border.color: ThemeInk.hairline

                    Column {
                        id: procCardCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 18 * stage.host.boardUnit
                        spacing: 10 * stage.host.boardUnit

                        CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.telLabels.processHeading ?? ""; size: 18; weight: Font.Bold; color: ThemeInk.corona }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.telLabels.procCpuLabel ?? ""; size: 13; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.procTel.cpuHostText ?? ""; size: 13; color: Kit.Tokens.text }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.procTel.cpuOneCoreText ?? ""; size: 14; weight: Font.Bold; color: Kit.Tokens.textStrong }
                        }
                        Rectangle {
                            width: parent.width
                            height: 8 * stage.host.boardUnit
                            radius: 4 * stage.host.boardUnit
                            color: ThemeInk.track
                            Rectangle {
                                width: parent.width * (stage.host.procTel.cpuOneCoreRatio ?? 0)
                                height: parent.height
                                radius: parent.radius
                                color: Kit.Tokens.accent
                            }
                        }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.telLabels.procMemLabel ?? ""; size: 13; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.procTel.rssText ?? ""; size: 13; weight: Font.Bold; color: Kit.Tokens.textStrong }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.procTel.pssText ?? ""; size: 12; color: ThemeInk.dim }
                        }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.telLabels.procGpuLabel ?? ""; size: 13; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.procTel.gpuVramText ?? ""; size: 13; color: Kit.Tokens.text }
                        }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.telLabels.writableTotalLabel ?? ""; size: 13; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.procTel.writableTotalText ?? ""; size: 13; color: Kit.Tokens.text }
                        }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.telLabels.gamesRefLabel ?? ""; size: 12; color: ThemeInk.dim }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.procTel.gamesRefText ?? ""; size: 12; color: ThemeInk.dim }
                        }
                    }
                }
            }

            // Core Frame Phases Card (strict v1.6 TELEMETRY_PHASES breakdown or clean empty state).
            Rectangle {
                visible: stage.host.hasSession
                width: parent.width
                height: phasesCol.implicitHeight + 32 * stage.host.boardUnit
                radius: 16 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: ThemeInk.hairline

                Column {
                    id: phasesCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 16 * stage.host.boardUnit
                    spacing: 8 * stage.host.boardUnit

                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.corePhasesHeading ?? ""; size: 16; weight: Font.Bold; color: ThemeInk.corona }
                    CardLine {
                        visible: (stage.host.view.corePhases ?? []).length === 0
                        width: phasesCol.width
                        unit: stage.host.boardUnit
                        boardLine: true
                        text: stage.host.labels.corePhasesEmpty ?? ""
                        size: 13
                        color: ThemeInk.muted
                    }
                    Repeater {
                        model: stage.host.view.corePhases ?? []
                        delegate: RowLayout {
                            id: phRow
                            required property var modelData
                            width: phasesCol.width
                            spacing: 12 * stage.host.boardUnit
                            CardLine { Layout.preferredWidth: 180 * stage.host.boardUnit; elide: Text.ElideRight; unit: stage.host.boardUnit; boardLine: true; text: phRow.modelData.name ?? ""; size: 13; color: Kit.Tokens.textStrong }
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 8 * stage.host.boardUnit
                                radius: 4 * stage.host.boardUnit
                                color: ThemeInk.track
                                Rectangle {
                                    width: parent.width * (phRow.modelData.ratio ?? 0)
                                    height: parent.height
                                    radius: parent.radius
                                    color: Kit.Tokens.accent
                                }
                            }
                            CardLine { Layout.preferredWidth: 136 * stage.host.boardUnit; horizontalAlignment: Text.AlignRight; unit: stage.host.boardUnit; boardLine: true; text: phRow.modelData.percentText ?? ""; size: 13; color: ThemeInk.corona }
                        }
                    }
                }
            }

            // Core Counters Card (v1.6 TELEMETRY_COUNTERS tiles when exposed by core).
            Rectangle {
                visible: (stage.host.view.coreCounters ?? []).length > 0
                width: parent.width
                height: countersCol.implicitHeight + 32 * stage.host.boardUnit
                radius: 16 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: ThemeInk.hairline

                Column {
                    id: countersCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 16 * stage.host.boardUnit
                    spacing: 10 * stage.host.boardUnit

                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.coreCountersHeading ?? ""; size: 16; weight: Font.Bold; color: ThemeInk.corona }
                    Flow {
                        width: countersCol.width
                        spacing: 10 * stage.host.boardUnit
                        Repeater {
                            model: stage.host.view.coreCounters ?? []
                            delegate: Rectangle {
                                id: ctrTile
                                required property var modelData
                                width: 196 * stage.host.boardUnit
                                height: 56 * stage.host.boardUnit
                                radius: 10 * stage.host.boardUnit
                                color: Kit.Tokens.surfaceRaised
                                border.width: Math.max(1, 1 * stage.host.boardUnit)
                                border.color: ThemeInk.hairline
                                Column {
                                    anchors.fill: parent
                                    anchors.margins: 8 * stage.host.boardUnit
                                    spacing: 2 * stage.host.boardUnit
                                    CardLine { width: parent.width; elide: Text.ElideRight; unit: stage.host.boardUnit; boardLine: true; text: ctrTile.modelData.label ?? ""; size: 11; color: ThemeInk.muted }
                                    CardLine { width: parent.width; elide: Text.ElideRight; unit: stage.host.boardUnit; boardLine: true; text: ctrTile.modelData.valueText ?? ""; size: 15; weight: Font.Bold; color: Kit.Tokens.textStrong }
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
        visible: stage.host.activeTab === (stage.host.keys.cli ?? "")
        anchors.fill: parent
        spacing: 12 * stage.host.boardUnit

        ListView {
            id: cliHistoryList
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 8 * stage.host.boardUnit
            model: cliModel
            onCountChanged: cliHistoryList.positionViewAtEnd()
            delegate: Rectangle {
                id: cliEntryRow
                required property var item
                width: cliHistoryList.width
                height: cliEntryCol.implicitHeight + 18 * stage.host.boardUnit
                radius: 10 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: (cliEntryRow.item.ok ?? true) ? ThemeInk.hairline : ThemeInk.error

                Column {
                    id: cliEntryCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 10 * stage.host.boardUnit
                    spacing: 4 * stage.host.boardUnit

                    Text {
                        width: parent.width
                        text: cliEntryRow.item.command ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(11, Math.round(14 * stage.host.boardUnit))
                        font.weight: Font.Bold
                        wrapMode: Text.WrapAnywhere
                    }
                    Text {
                        width: parent.width
                        text: cliEntryRow.item.output ?? ""
                        color: (cliEntryRow.item.ok ?? true) ? Kit.Tokens.text : ThemeInk.error
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                        wrapMode: Text.WrapAnywhere
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: 10 * stage.host.boardUnit

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 46 * stage.host.boardUnit
                radius: 12 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: ThemeInk.coronaSoft
                clip: true

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.margins: 14 * stage.host.boardUnit
                    text: stage.host.debugModel.cliDraft.length > 0 ? stage.host.debugModel.cliDraft : (stage.host.labels.cliPlaceholder ?? "")
                    color: stage.host.debugModel.cliDraft.length > 0 ? Kit.Tokens.textStrong : ThemeInk.dim
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(11, Math.round(14 * stage.host.boardUnit))
                    elide: Text.ElideRight
                }
                TapHandler {
                    onTapped: stage.host.debugModel.cliTyping = true
                }
            }

            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.keyboardBtn ?? ""
                onTriggered: stage.host.debugModel.cliTyping = true
            }

            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.cliRunBtn ?? ""
                primary: true
                onTriggered: stage.host.debugModel.runCli(stage.host.debugModel.cliDraft)
            }
        }
    }
}
