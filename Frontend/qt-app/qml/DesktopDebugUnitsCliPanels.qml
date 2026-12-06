pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Audio/DMA/Vectors, MMIO Hardware Units, and DianaSh CLI REPL panels.
Item {
    id: panel
    required property var host

    EclipseListModel { id: deskMmioModel; rows: panel.host.debugModel.mmioRowsJson }
    EclipseListModel { id: deskCliModel; rows: panel.host.debugModel.cliRowsJson }

    component SummaryList: ListView {
        id: sumList
        property color rowColor: ThemeInk.muted

        Layout.fillWidth: true
        Layout.preferredHeight: Math.round(96 * panel.host.px)
        clip: true
        delegate: Text {
            id: sumRow
            required property var modelData
            text: sumRow.modelData.summary ?? ""
            color: sumList.rowColor
            font.family: Kit.Tokens.faceCode
            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
        }
    }

    // Panel 9: Audio, DMA & Vectors.
    ColumnLayout {
        visible: panel.host.activeTab === (panel.host.keys.audio ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Math.round(6 * panel.host.px)
            clip: true
            model: panel.host.view.audioChannels ?? []
            delegate: Rectangle {
                id: audRow
                required property var modelData
                width: ListView.view.width
                height: Math.round(34 * panel.host.px)
                radius: Math.round(7 * panel.host.px)
                color: ThemeInk.surfaceRaised
                border.width: 1
                border.color: ThemeInk.hairline
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Math.round(10 * panel.host.px)
                    anchors.rightMargin: Math.round(10 * panel.host.px)
                    Text {
                        Layout.fillWidth: true
                        text: audRow.modelData.name ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                    }
                    Text {
                        text: audRow.modelData.info ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                    }
                    Text {
                        text: (audRow.modelData.muted ?? false) ? (panel.host.labels.muteOn ?? "") : (panel.host.labels.muteOff ?? "")
                        color: (audRow.modelData.muted ?? false) ? ThemeInk.error : ThemeInk.success
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                    }
                }
                TapHandler {
                    onTapped: panel.host.debugModel.toggleChannelMute(audRow.modelData.index ?? 0)
                }
            }
        }

        SummaryList {
            visible: (panel.host.view.dmaChannels ?? []).length > 0
            model: panel.host.view.dmaChannels ?? []
            rowColor: ThemeInk.muted
        }

        SummaryList {
            visible: (panel.host.view.vectors ?? []).length > 0
            model: panel.host.view.vectors ?? []
            rowColor: ThemeInk.dim
        }
    }

    // Panel 10D: Decoded MMIO Bitfield Inspector & Hardware Units.
    ColumnLayout {
        objectName: "desktopDebugUnits"
        visible: panel.host.activeTab === (panel.host.keys.units ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)

        Flow {
            visible: (panel.host.view.mmio?.groups ?? []).length > 0
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 24
                cornerRadius: 5
                borderWidth: 0
                fontFamily: Kit.Tokens.faceCode
                fontMinPx: 9
                fontScalePx: 10
                fillColor: (panel.host.view.mmio?.selectedGroup ?? "").length === 0 ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                textColor: (panel.host.view.mmio?.selectedGroup ?? "").length === 0 ? Kit.Tokens.overAccent : ThemeInk.text
                text: panel.host.labels.mmioAllGroups ?? ""
                onActivated: panel.host.debugModel.selectMmioGroup("")
            }
            Repeater {
                model: panel.host.view.mmio?.groups ?? []
                delegate: DesktopDebugButton {
                    id: deskMmioGrp
                    required property var modelData
                    readonly property bool active: (panel.host.view.mmio?.selectedGroup ?? "") === (deskMmioGrp.modelData ?? "")
                    px: panel.host.px
                    btnHeight: 24
                    cornerRadius: 5
                    borderWidth: 0
                    fontFamily: Kit.Tokens.faceCode
                    fontMinPx: 9
                    fontScalePx: 10
                    fillColor: deskMmioGrp.active ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                    textColor: deskMmioGrp.active ? Kit.Tokens.overAccent : ThemeInk.text
                    text: deskMmioGrp.modelData ?? ""
                    onActivated: panel.host.debugModel.selectMmioGroup(deskMmioGrp.modelData ?? "")
                }
            }
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Math.round(6 * panel.host.px)
            model: deskMmioModel
            delegate: Rectangle {
                id: deskMmioRow
                required property int index
                required property var item
                width: ListView.view.width
                height: deskMmioCol.implicitHeight + Math.round(12 * panel.host.px)
                radius: Math.round(6 * panel.host.px)
                color: ThemeInk.surfaceRaised
                border.width: 1
                border.color: ThemeInk.hairline
                Column {
                    id: deskMmioCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: Math.round(6 * panel.host.px)
                    spacing: Math.round(4 * panel.host.px)
                    RowLayout {
                        width: parent.width
                        Text {
                            text: deskMmioRow.item.title ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: deskMmioRow.item.valueHex ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                        TapHandler { onTapped: panel.host.debugModel.selectMmioReg(deskMmioRow.index) }
                    }
                    Flow {
                        width: parent.width
                        spacing: Math.round(4 * panel.host.px)
                        Repeater {
                            model: deskMmioRow.item.fields ?? []
                            delegate: DesktopDebugButton {
                                id: deskFChip
                                required property int index
                                required property var modelData
                                px: panel.host.px
                                btnHeight: 20
                                cornerRadius: 4
                                padX: 10
                                fontFamily: Kit.Tokens.faceCode
                                fontMinPx: 9
                                fontScalePx: 10
                                fillColor: (deskFChip.modelData.active ?? false) ? ThemeInk.coronaSoft : ThemeInk.inputSurface
                                text: deskFChip.modelData.chipText ?? ""
                                onActivated: {
                                    if (deskFChip.modelData.canToggle ?? false) {
                                        panel.host.debugModel.toggleMmioField(deskMmioRow.index, deskFChip.index)
                                    } else {
                                        panel.host.debugModel.selectMmioReg(deskMmioRow.index)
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
        visible: panel.host.activeTab === (panel.host.keys.cli ?? "")
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)

        ListView {
            id: deskCliList
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Math.round(6 * panel.host.px)
            model: deskCliModel
            onCountChanged: deskCliList.positionViewAtEnd()
            delegate: Rectangle {
                id: cliEntry
                required property var item
                width: ListView.view.width
                height: cliCol.implicitHeight + Math.round(14 * panel.host.px)
                radius: Math.round(8 * panel.host.px)
                color: ThemeInk.surfaceRaised
                border.width: 1
                border.color: (cliEntry.item.ok ?? true) ? ThemeInk.hairline : ThemeInk.error
                ColumnLayout {
                    id: cliCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: Math.round(8 * panel.host.px)
                    spacing: Math.round(4 * panel.host.px)
                    Text {
                        Layout.fillWidth: true
                        text: cliEntry.item.command ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }
                    Text {
                        Layout.fillWidth: true
                        wrapMode: Text.WrapAnywhere
                        text: cliEntry.item.output ?? ""
                        color: (cliEntry.item.ok ?? true) ? ThemeInk.text : ThemeInk.error
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(8 * panel.host.px)
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: Math.round(34 * panel.host.px)
                radius: Math.round(8 * panel.host.px)
                color: ThemeInk.inputSurface
                border.width: 1
                border.color: cliInput.activeFocus ? ThemeInk.corona : ThemeInk.hairline
                TextField {
                    id: cliInput
                    objectName: "desktopDebugCliInput"
                    anchors.fill: parent
                    leftPadding: Math.round(10 * panel.host.px)
                    rightPadding: Math.round(10 * panel.host.px)
                    color: ThemeInk.textStrong
                    placeholderTextColor: ThemeInk.dim
                    placeholderText: panel.host.labels.cliPlaceholder ?? ""
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
                    background: Item {}
                    text: panel.host.debugModel.cliDraft
                    onTextEdited: panel.host.debugModel.cliDraft = cliInput.text
                    Keys.onUpPressed: panel.host.debugModel.recallCliHistory(-1)
                    Keys.onDownPressed: panel.host.debugModel.recallCliHistory(1)
                    onAccepted: panel.host.debugModel.runCli(cliInput.text)
                }
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 34
                cornerRadius: 8
                padX: 20
                borderWidth: 0
                fillColor: Kit.Tokens.accent
                textColor: Kit.Tokens.overAccent
                fontMinPx: 11
                fontScalePx: 12
                fontWeight: Kit.Tokens.weightTitle
                text: panel.host.labels.cliRunBtn ?? ""
                onActivated: panel.host.debugModel.runCli(cliInput.text)
            }
        }
    }
}
