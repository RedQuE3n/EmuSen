pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.App

// Panel 1: System & EmuSen Telemetry (always active even with no game running).
Item {
    id: panel
    required property var host

    component MeterBar: Rectangle {
        id: bar
        property real ratio: 0
        property color fillColor: Kit.Tokens.accent
        property int barHeight: 6

        Layout.fillWidth: true
        Layout.preferredHeight: Math.round(bar.barHeight * panel.host.px)
        radius: height / 2
        color: ThemeInk.track

        Rectangle {
            width: parent.width * bar.ratio
            height: parent.height
            radius: height / 2
            color: bar.fillColor
        }
    }

    component SummaryChipFlow: Flow {
        id: chipFlow
        required property var items

        Layout.fillWidth: true
        spacing: Math.round(6 * panel.host.px)

        Repeater {
            model: chipFlow.items
            delegate: Rectangle {
                id: chip
                required property var modelData
                width: chipTxt.implicitWidth + Math.round(10 * panel.host.px)
                height: Math.round(20 * panel.host.px)
                radius: Math.round(4 * panel.host.px)
                color: ThemeInk.surfaceRaised
                Text {
                    id: chipTxt
                    anchors.centerIn: parent
                    text: chip.modelData.summary ?? ""
                    color: ThemeInk.muted
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
                }
            }
        }
    }

    Flickable {
        id: telScroll
        objectName: "desktopDebugTelemetryView"
        visible: panel.host.activeTab === (panel.host.keys.telemetry ?? "")
        anchors.fill: parent
        anchors.margins: Math.round(16 * panel.host.px)
        contentHeight: telGrid.implicitHeight
        clip: true

        GridLayout {
            id: telGrid
            width: telScroll.width
            columns: panel.host.width > 820 ? 2 : 1
            columnSpacing: Math.round(16 * panel.host.px)
            rowSpacing: Math.round(16 * panel.host.px)

            // Host Hardware Card ("This Machine").
            Rectangle {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                implicitHeight: hostCol.implicitHeight + Math.round(28 * panel.host.px)
                radius: Math.round(12 * panel.host.px)
                color: ThemeInk.glass
                border.width: 1
                border.color: ThemeInk.hairline

                ColumnLayout {
                    id: hostCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: Math.round(14 * panel.host.px)
                    spacing: Math.round(10 * panel.host.px)

                    Text {
                        objectName: "desktopTelHostHeading"
                        text: panel.host.telLabels.hostHeading ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(14, Math.round(16 * panel.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    Text {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        text: panel.host.hostTel.cpuModel ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(12, Math.round(13 * panel.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: panel.host.hostTel.topology ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: panel.host.hostTel.clockText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Text {
                            text: panel.host.hostTel.cpuPctText ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                    }

                    MeterBar {
                        ratio: panel.host.hostTel.cpuRatio ?? 0
                        fillColor: Kit.Tokens.accent
                    }

                    SummaryChipFlow {
                        items: panel.host.hostTel.perCore ?? []
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: panel.host.telLabels.memLabel ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: panel.host.hostTel.memText ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Text {
                            text: panel.host.hostTel.swapText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                    }

                    MeterBar {
                        ratio: panel.host.hostTel.memRatio ?? 0
                        fillColor: ThemeInk.success
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: panel.host.hostTel.gpuName ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Text {
                            text: panel.host.hostTel.gpuBusyText ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: panel.host.hostTel.gpuVramText ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                        Text {
                            text: panel.host.hostTel.gpuGttText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: panel.host.hostTel.gpuTempText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                    }

                    Text {
                        text: panel.host.telLabels.storageLabel ?? ""
                        color: ThemeInk.muted
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    Repeater {
                        model: panel.host.hostTel.mounts ?? []
                        delegate: ColumnLayout {
                            id: mntRow
                            required property var modelData
                            Layout.fillWidth: true
                            spacing: Math.round(3 * panel.host.px)
                            RowLayout {
                                Layout.fillWidth: true
                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                    text: mntRow.modelData.mountpoint ?? ""
                                    color: ThemeInk.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                                }
                                Text {
                                    text: mntRow.modelData.summary ?? ""
                                    color: ThemeInk.dim
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                                }
                            }
                            MeterBar {
                                barHeight: 4
                                ratio: mntRow.modelData.ratio ?? 0
                                fillColor: ThemeInk.corona
                            }
                        }
                    }
                }
            }

            // EmuSen Process Footprint Card ("EmuSen Usage").
            Rectangle {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                implicitHeight: procCol.implicitHeight + Math.round(28 * panel.host.px)
                radius: Math.round(12 * panel.host.px)
                color: ThemeInk.glass
                border.width: 1
                border.color: ThemeInk.hairline

                ColumnLayout {
                    id: procCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: Math.round(14 * panel.host.px)
                    spacing: Math.round(10 * panel.host.px)

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            objectName: "desktopTelProcHeading"
                            Layout.fillWidth: true
                            text: panel.host.telLabels.processHeading ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(14, Math.round(16 * panel.host.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                        Rectangle {
                            visible: panel.host.procTel.singleCoreBound ?? false
                            Layout.preferredHeight: Math.round(22 * panel.host.px)
                            radius: height / 2
                            color: ThemeInk.attentionFill
                            border.width: 1
                            border.color: ThemeInk.attention
                            implicitWidth: scbTxt.implicitWidth + Math.round(12 * panel.host.px)
                            Text {
                                id: scbTxt
                                anchors.centerIn: parent
                                text: panel.host.telLabels.singleCoreBadge ?? ""
                                color: ThemeInk.attention
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: panel.host.telLabels.procCpuLabel ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: panel.host.procTel.cpuOneCoreText ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Text {
                            text: panel.host.procTel.cpuHostText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                    }

                    SummaryChipFlow {
                        items: panel.host.procTel.threadGroups ?? []
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: panel.host.telLabels.procMemLabel ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: panel.host.procTel.rssText ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Text {
                            text: panel.host.procTel.pssText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                        Text {
                            text: panel.host.procTel.privateText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: panel.host.telLabels.procGpuLabel ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: panel.host.procTel.gpuGfxText ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                        }
                        Text {
                            text: panel.host.procTel.gpuVramText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            Layout.fillWidth: true
                            text: panel.host.telLabels.diskLabel ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                        DesktopDebugButton {
                            px: panel.host.px
                            btnHeight: 24
                            textColor: ThemeInk.text
                            text: panel.host.telLabels.refreshStorageLabel ?? ""
                            onActivated: panel.host.telemetry.refreshStorage()
                        }
                    }

                    Repeater {
                        model: panel.host.procTel.storageRows ?? []
                        delegate: RowLayout {
                            id: sRow
                            required property var modelData
                            Layout.fillWidth: true
                            Text {
                                Layout.fillWidth: true
                                text: sRow.modelData.label ?? ""
                                color: ThemeInk.text
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                            }
                            Text {
                                text: sRow.modelData.sizeText ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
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
                            text: panel.host.telLabels.writableTotalLabel ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                        Text {
                            text: panel.host.procTel.writableTotalText ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            Layout.fillWidth: true
                            text: panel.host.telLabels.gamesRefLabel ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                        Text {
                            text: panel.host.procTel.gamesRefText ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                    }
                }
            }
        }
    }
}
