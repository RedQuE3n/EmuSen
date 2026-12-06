pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Panel 1B: Stack Health & Flight Recorder (always active even with no game running).
Item {
    id: panel
    required property var host

    EclipseListModel { id: deskStackThreadsModel; rows: panel.host.debugModel.stackThreadsRowsJson }
    EclipseListModel { id: deskStackEventsModel; rows: panel.host.debugModel.stackEventsRowsJson }

    component SubsystemCard: Rectangle {
        id: card
        property string heading: ""
        property string statusText: ""
        property color statusColor: ThemeInk.textStrong
        property string line1: ""
        property string line2: ""

        Layout.fillWidth: true
        Layout.preferredHeight: Math.round(70 * panel.host.px)
        radius: Math.round(10 * panel.host.px)
        color: ThemeInk.glass
        border.width: 1
        border.color: ThemeInk.hairline
        clip: true

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: Math.round(8 * panel.host.px)
            spacing: Math.round(2 * panel.host.px)
            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: card.heading
                    color: ThemeInk.corona
                    font.family: Kit.Tokens.faceInterface
                    font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                    font.weight: Kit.Tokens.weightTitle
                }
                Item { Layout.fillWidth: true }
                Text {
                    text: card.statusText
                    color: card.statusColor
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                    font.weight: Kit.Tokens.weightTitle
                }
            }
            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: card.line1
                color: ThemeInk.text
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                Layout.fillWidth: true
                elide: Text.ElideRight
                text: card.line2
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(10 * panel.host.px))
            }
        }
    }

    ColumnLayout {
        id: deskStackPanel
        objectName: "desktopDebugStackHealth"
        visible: panel.host.activeTab === (panel.host.keys.stack ?? "")
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(10 * panel.host.px)

        // Health Banner + Desktop Dump Diagnostics button.
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: deskStackBannerCol.implicitHeight + Math.round(18 * panel.host.px)
            radius: Math.round(10 * panel.host.px)
            color: ThemeInk.glass
            border.width: 1
            border.color: (panel.host.stackHealth.isStall ?? false) ? ThemeInk.error : ((panel.host.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.hairline)

            ColumnLayout {
                id: deskStackBannerCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: Math.round(9 * panel.host.px)
                spacing: Math.round(5 * panel.host.px)

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Math.round(8 * panel.host.px)

                    Rectangle {
                        Layout.preferredHeight: Math.round(24 * panel.host.px)
                        Layout.preferredWidth: deskStackHealthTxt.implicitWidth + Math.round(14 * panel.host.px)
                        radius: height / 2
                        color: (panel.host.stackHealth.isStall ?? false) ? ThemeInk.errorFill : ((panel.host.stackHealth.isWait ?? false) ? ThemeInk.attentionFill : ThemeInk.successFill)
                        border.width: 1
                        border.color: (panel.host.stackHealth.isStall ?? false) ? ThemeInk.error : ((panel.host.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                        Text {
                            id: deskStackHealthTxt
                            anchors.centerIn: parent
                            text: panel.host.stackHealth.health ?? ""
                            color: (panel.host.stackHealth.isStall ?? false) ? ThemeInk.error : ((panel.host.stackHealth.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: panel.host.stackHealth.summaryLine ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                    }

                    DesktopDebugButton {
                        objectName: "desktopDebugStackDumpBtn"
                        px: panel.host.px
                        btnHeight: 26
                        padX: 16
                        borderWidth: 0
                        fillColor: Kit.Tokens.accent
                        textColor: Kit.Tokens.overAccent
                        fontWeight: Kit.Tokens.weightTitle
                        text: panel.host.labels.stackDumpBtn ?? ""
                        onActivated: panel.host.debugModel.dumpStackDiagnostics()
                    }

                    DesktopDebugButton {
                        px: panel.host.px
                        btnHeight: 26
                        padX: 14
                        text: panel.host.labels.refreshBtn ?? ""
                        onActivated: panel.host.debugModel.refresh()
                    }
                }

                Text {
                    visible: (panel.host.stackHealth.stallDetail ?? "").length > 0
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: panel.host.stackHealth.stallDetail ?? ""
                    color: ThemeInk.error
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                }

                Text {
                    objectName: "desktopDebugStackDumpPath"
                    visible: (panel.host.stackHealth.dumpBanner ?? "").length > 0
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    text: panel.host.stackHealth.dumpBanner ?? ""
                    color: ThemeInk.success
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                }
            }
        }

        // 3-Column Subsystem Summary Strip.
        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(10 * panel.host.px)

            SubsystemCard {
                heading: panel.host.labels.stackCrystalHeading ?? ""
                statusText: panel.host.stackHealth.crystalGate?.ownerText ?? ""
                line1: panel.host.stackHealth.crystalGate?.line1 ?? ""
                line2: panel.host.stackHealth.crystalGate?.line2 ?? ""
            }

            SubsystemCard {
                heading: panel.host.labels.stackFeedHeading ?? ""
                statusText: panel.host.stackHealth.pictureFeed?.builderPhase ?? ""
                statusColor: ThemeInk.success
                line1: panel.host.stackHealth.pictureFeed?.line1 ?? ""
                line2: panel.host.stackHealth.pictureFeed?.line2 ?? ""
            }

            SubsystemCard {
                heading: panel.host.labels.stackAudioUiHeading ?? ""
                statusText: panel.host.stackHealth.audioUi?.screenText ?? ""
                line1: panel.host.stackHealth.audioUi?.line1 ?? ""
                line2: panel.host.stackHealth.audioUi?.line2 ?? ""
            }
        }

        // 2-Column Live Threads + Flight Recorder Ring Split.
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Math.round(10 * panel.host.px)

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 12
                radius: Math.round(10 * panel.host.px)
                color: ThemeInk.glass
                border.width: 1
                border.color: (panel.host.stackHealth.pane ?? 0) === 0 ? ThemeInk.corona : ThemeInk.hairline
                clip: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: Math.round(10 * panel.host.px)
                    spacing: Math.round(6 * panel.host.px)

                    Text {
                        text: panel.host.stackHealth.threadsTitle ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(12, Math.round(13 * panel.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    ListView {
                        id: deskStackThreadsList
                        objectName: "desktopDebugStackThreadsList"
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(3 * panel.host.px)
                        model: deskStackThreadsModel
                        delegate: Rectangle {
                            id: dStRow
                            required property int index
                            required property var item
                            readonly property bool sel: dStRow.item.selected ?? false
                            width: deskStackThreadsList.width
                            height: Math.round(28 * panel.host.px)
                            radius: Math.round(6 * panel.host.px)
                            color: dStRow.sel ? Qt.alpha(ThemeInk.corona, 0.20) : ThemeInk.surfaceRaised
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Math.round(6 * panel.host.px)
                                anchors.rightMargin: Math.round(6 * panel.host.px)
                                spacing: Math.round(6 * panel.host.px)
                                Rectangle {
                                    Layout.preferredHeight: Math.round(18 * panel.host.px)
                                    Layout.preferredWidth: Math.round(42 * panel.host.px)
                                    radius: height / 2
                                    color: (dStRow.item.isStall ?? false) ? ThemeInk.errorFill : ((dStRow.item.isWait ?? false) ? ThemeInk.attentionFill : ThemeInk.successFill)
                                    Text {
                                        anchors.centerIn: parent
                                        text: dStRow.item.badge ?? ""
                                        color: (dStRow.item.isStall ?? false) ? ThemeInk.error : ((dStRow.item.isWait ?? false) ? ThemeInk.attention : ThemeInk.success)
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(9, Math.round(9 * panel.host.px))
                                        font.weight: Kit.Tokens.weightTitle
                                    }
                                }
                                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: dStRow.item.name ?? ""; color: ThemeInk.textStrong; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(11 * panel.host.px)) }
                                Text { Layout.preferredWidth: Math.round(96 * panel.host.px); elide: Text.ElideRight; text: dStRow.item.phase ?? ""; color: ThemeInk.corona; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(10 * panel.host.px)) }
                                Text { Layout.preferredWidth: Math.round(48 * panel.host.px); horizontalAlignment: Text.AlignRight; elide: Text.ElideRight; text: dStRow.item.ageText ?? ""; color: ThemeInk.muted; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(10, Math.round(10 * panel.host.px)) }
                                Text { Layout.preferredWidth: Math.round(100 * panel.host.px); elide: Text.ElideRight; text: dStRow.item.osWchanText ?? ""; color: ThemeInk.dim; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * panel.host.px)) }
                            }
                            TapHandler { onTapped: panel.host.debugModel.selectStackThread(dStRow.index) }
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 10
                radius: Math.round(10 * panel.host.px)
                color: ThemeInk.glass
                border.width: 1
                border.color: (panel.host.stackHealth.pane ?? 0) === 1 ? ThemeInk.corona : ThemeInk.hairline
                clip: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: Math.round(10 * panel.host.px)
                    spacing: Math.round(6 * panel.host.px)

                    Text {
                        text: panel.host.stackHealth.eventsTitle ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(12, Math.round(13 * panel.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    ListView {
                        id: deskStackEventsList
                        objectName: "desktopDebugStackEventsList"
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: Math.round(3 * panel.host.px)
                        model: deskStackEventsModel
                        delegate: Rectangle {
                            id: dEvRow
                            required property int index
                            required property var item
                            readonly property bool sel: dEvRow.item.selected ?? false
                            width: deskStackEventsList.width
                            height: Math.round(26 * panel.host.px)
                            radius: Math.round(5 * panel.host.px)
                            color: dEvRow.sel ? Qt.alpha(ThemeInk.corona, 0.20) : ThemeInk.surfaceRaised
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: Math.round(6 * panel.host.px)
                                anchors.rightMargin: Math.round(6 * panel.host.px)
                                spacing: Math.round(6 * panel.host.px)
                                Text { Layout.preferredWidth: Math.round(42 * panel.host.px); elide: Text.ElideRight; text: dEvRow.item.seqText ?? ""; color: ThemeInk.dim; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * panel.host.px)) }
                                Text { Layout.preferredWidth: Math.round(76 * panel.host.px); elide: Text.ElideRight; text: dEvRow.item.deltaText ?? ""; color: ThemeInk.corona; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * panel.host.px)) }
                                Text { Layout.preferredWidth: Math.round(68 * panel.host.px); elide: Text.ElideRight; text: dEvRow.item.sub ?? ""; color: (dEvRow.item.isError ?? false) ? ThemeInk.error : ((dEvRow.item.isWarn ?? false) ? ThemeInk.attention : ThemeInk.muted); font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * panel.host.px)) }
                                Text { Layout.fillWidth: true; elide: Text.ElideRight; text: dEvRow.item.msg ?? ""; color: ThemeInk.text; font.family: Kit.Tokens.faceCode; font.pixelSize: Math.max(9, Math.round(10 * panel.host.px)) }
                            }
                            TapHandler { onTapped: panel.host.debugModel.selectStackEvent(dEvRow.index) }
                        }
                    }
                }
            }
        }
    }
}
