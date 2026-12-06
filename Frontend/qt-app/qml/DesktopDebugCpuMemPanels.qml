pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Memory hex editor and CPU/disassembly/register/CDL debug panels.
Item {
    id: panel
    required property var host

    EclipseListModel { id: deskMemSearchModel; rows: panel.host.debugModel.memSearchRowsJson }
    EclipseListModel { id: deskDisasmModel; rows: panel.host.debugModel.disasmRowsJson }

    // Panel 7: Memory Hex Editor (Spaces, Seek, Write, Cursor Decode).
    ColumnLayout {
        visible: panel.host.activeTab === (panel.host.keys.memory ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)
            Repeater {
                model: panel.host.view.spaces ?? []
                delegate: DesktopDebugButton {
                    id: spChip
                    required property var modelData
                    readonly property bool current: (panel.host.view.selectedSpace ?? "") === (spChip.modelData.name ?? "")
                    px: panel.host.px
                    btnHeight: 26
                    fontFamily: Kit.Tokens.faceCode
                    fillColor: spChip.current ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                    borderColor: spChip.current ? Kit.Tokens.accent : ThemeInk.hairline
                    textColor: spChip.current ? Kit.Tokens.overAccent : ThemeInk.textStrong
                    text: spChip.modelData.name ?? ""
                    onActivated: panel.host.debugModel.selectSpace(spChip.modelData.name ?? "")
                }
            }
            Item { Layout.fillWidth: true }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)

            DesktopDebugInput {
                id: addrInput
                px: panel.host.px
                highlightFocus: true
                Layout.preferredWidth: Math.round(140 * panel.host.px)
                placeholder: panel.host.labels.memoryAddrPlaceholder ?? ""
                onSubmitted: (value) => panel.host.debugModel.seekMemory(value)
            }

            DesktopDebugButton {
                px: panel.host.px
                text: panel.host.labels.seekBtn ?? ""
                onActivated: panel.host.debugModel.seekMemory(addrInput.text)
            }

            DesktopDebugButton {
                px: panel.host.px
                fontFamily: Kit.Tokens.faceCode
                textColor: ThemeInk.text
                text: panel.host.labels.prevPageBtn ?? ""
                onActivated: panel.host.debugModel.stepMemoryPage(-1)
            }

            DesktopDebugButton {
                px: panel.host.px
                fontFamily: Kit.Tokens.faceCode
                textColor: ThemeInk.text
                text: panel.host.labels.nextPageBtn ?? ""
                onActivated: panel.host.debugModel.stepMemoryPage(1)
            }

            DesktopDebugInput {
                id: writeValInput
                px: panel.host.px
                highlightFocus: true
                Layout.preferredWidth: Math.round(105 * panel.host.px)
                placeholder: panel.host.labels.writePlaceholder ?? ""
                onSubmitted: (value) => panel.host.debugModel.writeMemory(panel.host.view.memoryCursor?.addrHex ?? "", value, 1)
            }

            DesktopDebugButton {
                px: panel.host.px
                borderWidth: 0
                fillColor: Kit.Tokens.accent
                textColor: Kit.Tokens.overAccent
                text: panel.host.labels.writeBtn ?? ""
                onActivated: panel.host.debugModel.writeMemory(panel.host.view.memoryCursor?.addrHex ?? "", writeValInput.text, 1)
            }

            DesktopDebugButton {
                px: panel.host.px
                fillColor: (panel.host.view.memOverlays?.heatmap ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                text: (panel.host.view.memOverlays?.heatmap ?? false) ? (panel.host.labels.memHeatOn ?? "") : (panel.host.labels.memHeatOff ?? "")
                onActivated: panel.host.debugModel.toggleMemHeatmap()
            }

            DesktopDebugButton {
                visible: panel.host.view.memOverlays?.canCdl ?? false
                px: panel.host.px
                fillColor: (panel.host.view.memOverlays?.cdl ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                text: (panel.host.view.memOverlays?.cdl ?? false) ? (panel.host.labels.memCdlOn ?? "") : (panel.host.labels.memCdlOff ?? "")
                onActivated: panel.host.debugModel.toggleMemCdlOverlay()
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)

            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                borderColor: ThemeInk.coronaSoft
                textColor: ThemeInk.corona
                fontFamily: Kit.Tokens.faceCode
                text: panel.host.view.memSearch?.kindLabel ?? ""
                onActivated: panel.host.debugModel.cycleMemSearchKind()
            }

            DesktopDebugInput {
                id: deskMemSearchInput
                px: panel.host.px
                boxHeight: 26
                highlightFocus: true
                Layout.fillWidth: true
                placeholder: panel.host.labels.memSearchPlaceholder ?? ""
                onSubmitted: (value) => panel.host.debugModel.runMemSearch(value)
            }

            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                borderWidth: 0
                fillColor: Kit.Tokens.accent
                textColor: Kit.Tokens.overAccent
                text: panel.host.labels.memSearchBtn ?? ""
                onActivated: panel.host.debugModel.runMemSearch(deskMemSearchInput.text)
            }

            DesktopDebugButton {
                visible: deskMemSearchModel.count > 0
                px: panel.host.px
                btnHeight: 26
                padX: 10
                textColor: ThemeInk.muted
                text: panel.host.labels.memSearchClearBtn ?? ""
                onActivated: panel.host.debugModel.clearMemSearch()
            }

            Text {
                visible: (panel.host.view.memSearch?.statusText ?? "").length > 0
                text: panel.host.view.memSearch?.statusText ?? ""
                color: ThemeInk.corona
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
        }

        ListView {
            visible: deskMemSearchModel.count > 0
            Layout.fillWidth: true
            Layout.preferredHeight: Math.round(78 * panel.host.px)
            clip: true
            spacing: Math.round(2 * panel.host.px)
            model: deskMemSearchModel
            delegate: Rectangle {
                id: deskMsRow
                required property int index
                required property var item
                width: ListView.view.width
                height: Math.round(22 * panel.host.px)
                radius: Math.round(4 * panel.host.px)
                color: (panel.host.view.memSearch?.cursor ?? 0) === deskMsRow.index ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.margins: Math.round(6 * panel.host.px)
                    text: deskMsRow.item.summary ?? ""
                    color: ThemeInk.textStrong
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
                    elide: Text.ElideRight
                }
                TapHandler { onTapped: panel.host.debugModel.selectMemSearchMatch(deskMsRow.index) }
            }
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Math.round(2 * panel.host.px)
            model: panel.host.view.memoryRows ?? []
            delegate: Rectangle {
                id: hexRow
                required property int index
                required property var modelData
                width: ListView.view.width
                height: Math.round(24 * panel.host.px)
                color: hexRow.index % 2 === 0 ? ThemeInk.surfaceRaised : "transparent"
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Math.round(8 * panel.host.px)
                    anchors.rightMargin: Math.round(8 * panel.host.px)
                    spacing: Math.round(8 * panel.host.px)
                    Text {
                        text: hexRow.modelData.addr_hex ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                    }
                    Row {
                        Layout.fillWidth: true
                        spacing: Math.round(4 * panel.host.px)
                        Repeater {
                            model: hexRow.modelData.hex_cells ?? []
                            delegate: Rectangle {
                                id: hexCell
                                required property int index
                                required property string modelData
                                readonly property int cellOffset: hexRow.index * 16 + hexCell.index
                                readonly property bool selected: (panel.host.view.memoryCursor?.offset ?? 0) === hexCell.cellOffset
                                readonly property string heatBg: hexRow.modelData.cell_bgs?.[hexCell.index] ?? "transparent"
                                readonly property string heatFg: hexRow.modelData.cell_fgs?.[hexCell.index] ?? ""
                                width: hexCellTxt.implicitWidth + Math.round(4 * panel.host.px)
                                height: Math.round(18 * panel.host.px)
                                radius: Math.round(3 * panel.host.px)
                                color: hexCell.selected ? Kit.Tokens.accent : hexCell.heatBg
                                Text {
                                    id: hexCellTxt
                                    anchors.centerIn: parent
                                    text: hexCell.modelData
                                    color: hexCell.selected ? Kit.Tokens.overAccent : (hexCell.heatFg.length > 0 ? hexCell.heatFg : ThemeInk.text)
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                                    font.weight: hexCell.selected ? Kit.Tokens.weightTitle : Kit.Tokens.weightSentence
                                }
                                TapHandler {
                                    onTapped: panel.host.debugModel.selectMemoryCursor(hexCell.cellOffset)
                                }
                            }
                        }
                    }
                    Text {
                        text: hexRow.modelData.ascii ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(12 * panel.host.px)
            Text {
                text: panel.host.labels.cursorHeading ?? ""
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                text: panel.host.view.memoryCursor?.addrHex ?? ""
                color: ThemeInk.corona
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                text: panel.host.view.memoryCursor?.u8 ?? ""
                color: ThemeInk.text
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                text: panel.host.view.memoryCursor?.u16le ?? ""
                color: ThemeInk.text
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                text: panel.host.view.memoryCursor?.u32le ?? ""
                color: ThemeInk.text
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
        }
    }

    // Panel 8: CPU & Registers + Switcher + Call Stack + Reg Edit.
    ColumnLayout {
        visible: panel.host.activeTab === (panel.host.keys.cpu ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)
            Repeater {
                model: panel.host.view.processors ?? []
                delegate: DesktopDebugButton {
                    id: cpuChip
                    required property var modelData
                    readonly property bool current: (panel.host.view.selectedCpu ?? 0) === (cpuChip.modelData.index ?? 0)
                    px: panel.host.px
                    btnHeight: 26
                    fontFamily: Kit.Tokens.faceCode
                    fillColor: cpuChip.current ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                    borderColor: cpuChip.current ? Kit.Tokens.accent : ThemeInk.hairline
                    textColor: cpuChip.current ? Kit.Tokens.overAccent : ThemeInk.textStrong
                    text: cpuChip.modelData.name ?? ""
                    onActivated: panel.host.debugModel.selectCpu(cpuChip.modelData.index ?? 0)
                }
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                borderColor: ThemeInk.coronaSoft
                textColor: ThemeInk.corona
                fontFamily: Kit.Tokens.faceCode
                text: panel.host.view.disasmHintLabel ?? ""
                onActivated: panel.host.debugModel.cycleDisasmHint()
            }
            Item { Layout.fillWidth: true }
            DesktopDebugInput {
                id: regNameInput
                visible: panel.host.view.writableRegisters ?? false
                px: panel.host.px
                boxHeight: 26
                cornerRadius: 5
                padLeft: 6
                Layout.preferredWidth: Math.round(70 * panel.host.px)
                placeholder: panel.host.labels.regNamePlaceholder ?? ""
            }
            DesktopDebugInput {
                id: regValInput
                visible: panel.host.view.writableRegisters ?? false
                px: panel.host.px
                boxHeight: 26
                cornerRadius: 5
                padLeft: 6
                Layout.preferredWidth: Math.round(90 * panel.host.px)
                placeholder: panel.host.labels.regValPlaceholder ?? ""
                onSubmitted: (value) => panel.host.debugModel.setRegister(regNameInput.text, value)
            }
            DesktopDebugButton {
                visible: panel.host.view.writableRegisters ?? false
                px: panel.host.px
                btnHeight: 26
                cornerRadius: 5
                borderWidth: 0
                fillColor: Kit.Tokens.accent
                textColor: Kit.Tokens.overAccent
                text: panel.host.labels.setRegBtn ?? ""
                onActivated: panel.host.debugModel.setRegister(regNameInput.text, regValInput.text)
            }
        }

        Flow {
            visible: panel.host.view.cdl?.supported ?? false
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)
            Text {
                visible: (panel.host.view.cdl?.coverageText ?? "").length > 0
                text: panel.host.view.cdl?.coverageText ?? ""
                color: (panel.host.view.cdl?.armed ?? false) ? ThemeInk.success : ThemeInk.corona
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 22
                cornerRadius: 5
                padX: 10
                fontMinPx: 9
                fontScalePx: 10
                fillColor: (panel.host.view.cdl?.armed ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                text: (panel.host.view.cdl?.armed ?? false) ? (panel.host.labels.disarmBtn ?? "") : (panel.host.labels.armBtn ?? "")
                onActivated: panel.host.debugModel.cdlToggleArm()
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 22
                cornerRadius: 5
                padX: 10
                fontMinPx: 9
                fontScalePx: 10
                textColor: ThemeInk.text
                text: panel.host.labels.clearBtn ?? ""
                onActivated: panel.host.debugModel.cdlClear()
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 22
                cornerRadius: 5
                padX: 10
                fontMinPx: 9
                fontScalePx: 10
                textColor: ThemeInk.text
                text: panel.host.labels.cdlSaveBtn ?? ""
                onActivated: panel.host.debugModel.cdlSave()
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 22
                cornerRadius: 5
                padX: 10
                fontMinPx: 9
                fontScalePx: 10
                textColor: ThemeInk.text
                text: panel.host.labels.cdlLoadBtn ?? ""
                onActivated: panel.host.debugModel.cdlLoad()
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Math.round(12 * panel.host.px)

            ListView {
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: Math.round(3 * panel.host.px)
                model: deskDisasmModel
                delegate: Rectangle {
                    id: disRow
                    required property int index
                    required property var item
                    width: ListView.view.width
                    height: Math.round(24 * panel.host.px)
                    color: (disRow.item.isPc ?? false) ? ThemeInk.attentionFill : ThemeInk.surfaceRaised
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: Math.round(8 * panel.host.px)
                        anchors.rightMargin: Math.round(8 * panel.host.px)
                        spacing: Math.round(8 * panel.host.px)
                        Text {
                            visible: (disRow.item.cdlBadge ?? "").length > 0
                            text: disRow.item.cdlBadge ?? ""
                            color: (disRow.item.cdlColor ?? "").length > 0 ? disRow.item.cdlColor : ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                        Text {
                            text: disRow.item.addrHex ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                        Text {
                            text: disRow.item.mnemonic ?? ""
                            color: ThemeInk.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                            font.weight: Kit.Tokens.weightTitle
                        }
                        Text {
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                            text: disRow.item.operands ?? ""
                            color: ThemeInk.text
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                        }
                    }
                    TapHandler {
                        onTapped: panel.host.debugModel.selectDisasmRow(disRow.index)
                    }
                }
            }

            ColumnLayout {
                Layout.preferredWidth: Math.round(220 * panel.host.px)
                Layout.fillHeight: true
                spacing: Math.round(8 * panel.host.px)

                ListView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: Math.round(3 * panel.host.px)
                    model: panel.host.view.registers ?? []
                    delegate: Rectangle {
                        id: regRow
                        required property var modelData
                        width: ListView.view.width
                        height: Math.round(26 * panel.host.px)
                        radius: Math.round(5 * panel.host.px)
                        color: ThemeInk.glass
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Math.round(8 * panel.host.px)
                            anchors.rightMargin: Math.round(8 * panel.host.px)
                            Text {
                                text: regRow.modelData.name ?? ""
                                color: ThemeInk.muted
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                text: regRow.modelData.valueHex ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                            }
                        }
                    }
                }

                Text {
                    text: panel.host.labels.stackHeading ?? ""
                    color: ThemeInk.muted
                    font.family: Kit.Tokens.faceInterface
                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                    font.weight: Kit.Tokens.weightTitle
                }

                ListView {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.round(110 * panel.host.px)
                    clip: true
                    spacing: Math.round(2 * panel.host.px)
                    model: panel.host.view.callStack ?? []
                    delegate: Text {
                        id: stkRow
                        required property var modelData
                        text: stkRow.modelData.summary ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
                    }
                }
            }
        }
    }
}
