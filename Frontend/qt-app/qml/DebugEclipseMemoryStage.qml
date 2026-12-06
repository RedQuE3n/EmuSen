pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Memory stage panels: Hex Memory Viewer with Search/Heat-Map/CDL and Freezes & Labels.
Item {
    id: stage
    required property var host

    EclipseListModel { id: memoryModel; rows: stage.host.debugModel.memoryRowsJson }
    EclipseListModel { id: freezesModel; rows: stage.host.debugModel.freezesRowsJson }
    EclipseListModel { id: labelsModel; rows: stage.host.debugModel.labelsRowsJson }
    EclipseListModel { id: memSearchModel; rows: stage.host.debugModel.memSearchRowsJson }

    // 6. MEMORY HEX PANEL (fits 834u <= 996u with zero clipping + HexPad seek/poke + Search + Heat-Map/CDL).
    ColumnLayout {
        objectName: "debugEclipseMemory"
        visible: stage.host.activeTab === (stage.host.keys.memory ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 8 * stage.host.boardUnit

        Flow {
            objectName: "debugEclipseMemSpaces"
            Layout.fillWidth: true
            spacing: 8 * stage.host.boardUnit

            Repeater {
                model: stage.host.view.spaces ?? []
                delegate: DebugEclipseActionPill {
                    id: spChip
                    required property var modelData
                    boardUnit: stage.host.boardUnit
                    text: spChip.modelData.name ?? ""
                    active: (stage.host.view.selectedSpace ?? "") === (spChip.modelData.name ?? "")
                    pillHeight: 32 * stage.host.boardUnit
                    onTriggered: stage.host.debugModel.selectSpace(spChip.modelData.name ?? "")
                }
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 8 * stage.host.boardUnit

            DebugEclipseActionPill {
                objectName: "debugEclipseMemAddrInput"
                boardUnit: stage.host.boardUnit
                text: stage.host.view.memorySeekLabel ?? ""
                onTriggered: stage.host.debugModel.openHexPad(stage.host.keys.memSeek ?? "", stage.host.view.memoryAddrHex ?? "")
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseMemWriteInput"
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.pokeBtn ?? ""
                primary: true
                onTriggered: stage.host.debugModel.openHexPad(stage.host.keys.memPoke ?? "", "")
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.prevPageBtn ?? ""
                onTriggered: stage.host.debugModel.stepMemoryPage(-1)
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.nextPageBtn ?? ""
                onTriggered: stage.host.debugModel.stepMemoryPage(1)
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseMemHeatBtn"
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.memOverlays?.heatmap ?? false) ? (stage.host.labels.memHeatOn ?? "") : (stage.host.labels.memHeatOff ?? "")
                active: stage.host.view.memOverlays?.heatmap ?? false
                onTriggered: stage.host.debugModel.toggleMemHeatmap()
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseMemCdlBtn"
                visible: stage.host.view.memOverlays?.canCdl ?? false
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.memOverlays?.cdl ?? false) ? (stage.host.labels.memCdlOn ?? "") : (stage.host.labels.memCdlOff ?? "")
                active: stage.host.view.memOverlays?.cdl ?? false
                onTriggered: stage.host.debugModel.toggleMemCdlOverlay()
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseMemSearchKindBtn"
                boardUnit: stage.host.boardUnit
                text: stage.host.view.memSearch?.kindLabel ?? ""
                onTriggered: stage.host.debugModel.cycleMemSearchKind()
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseMemSearchBtn"
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.memSearch?.pattern ?? "").length > 0 ? (stage.host.view.memSearch?.pattern ?? "") : (stage.host.labels.memSearchBtn ?? "")
                active: (stage.host.view.memSearch?.pattern ?? "").length > 0
                onTriggered: stage.host.debugModel.openKeyboard(stage.host.keys.memSearch ?? "", stage.host.view.memSearch?.pattern ?? "")
            }
            DebugEclipseActionPill {
                visible: (stage.host.view.memSearch?.pattern ?? "").length > 0
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.memSearchClearBtn ?? ""
                onTriggered: stage.host.debugModel.clearMemSearch()
            }
            CardLine {
                visible: (stage.host.view.memSearch?.statusText ?? "").length > 0
                unit: stage.host.boardUnit
                boardLine: true
                text: stage.host.view.memSearch?.statusText ?? ""
                size: 12
                color: ThemeInk.corona
            }
        }

        Rectangle {
            objectName: "debugEclipseMemSearchMatches"
            visible: memSearchModel.count > 0
            Layout.fillWidth: true
            Layout.preferredHeight: 92 * stage.host.boardUnit
            radius: 10 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.coronaSoft
            clip: true

            ListView {
                id: memSearchList
                anchors.fill: parent
                anchors.margins: 6 * stage.host.boardUnit
                clip: true
                spacing: 2 * stage.host.boardUnit
                model: memSearchModel
                delegate: Rectangle {
                    id: msRow
                    required property int index
                    required property var item
                    width: memSearchList.width
                    height: 24 * stage.host.boardUnit
                    radius: 5 * stage.host.boardUnit
                    color: (stage.host.view.memSearch?.cursor ?? 0) === msRow.index ? Qt.alpha(ThemeInk.corona, 0.22) : "transparent"
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.margins: 8 * stage.host.boardUnit
                        text: msRow.item.summary ?? ""
                        color: Kit.Tokens.textStrong
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                        elide: Text.ElideRight
                    }
                    TapHandler {
                        onTapped: stage.host.debugModel.selectMemSearchMatch(msRow.index)
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            clip: true

            ListView {
                id: memHexList
                anchors.fill: parent
                anchors.margins: 12 * stage.host.boardUnit
                clip: true
                spacing: 4 * stage.host.boardUnit
                model: memoryModel
                delegate: Row {
                    id: hexRowDel
                    required property int index
                    required property var item
                    width: memHexList.width
                    height: 32 * stage.host.boardUnit
                    spacing: 12 * stage.host.boardUnit

                    Text {
                        width: 82 * stage.host.boardUnit
                        anchors.verticalCenter: parent.verticalCenter
                        text: hexRowDel.item.addr_hex ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(15 * stage.host.boardUnit))
                        font.weight: Font.Bold
                    }

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 3 * stage.host.boardUnit
                        Repeater {
                            model: hexRowDel.item.hex_cells ?? []
                            delegate: Rectangle {
                                id: byteCell
                                required property int index
                                required property var modelData
                                readonly property int cellOffset: hexRowDel.index * 16 + byteCell.index
                                readonly property bool selected: (stage.host.view.memoryCursor?.offset ?? -1) === byteCell.cellOffset
                                readonly property string heatBg: hexRowDel.item.cell_bgs?.[byteCell.index] ?? "transparent"
                                readonly property string heatFg: hexRowDel.item.cell_fgs?.[byteCell.index] ?? ""
                                width: (byteCell.index === 7 ? 38 : 31) * stage.host.boardUnit
                                height: 28 * stage.host.boardUnit
                                radius: 5 * stage.host.boardUnit
                                color: byteCell.selected ? Kit.Tokens.accent : byteCell.heatBg

                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    anchors.leftMargin: 4 * stage.host.boardUnit
                                    text: byteCell.modelData ?? ""
                                    color: byteCell.selected ? Kit.Tokens.overAccent
                                        : (byteCell.heatFg.length > 0 ? byteCell.heatFg : Kit.Tokens.textStrong)
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(15 * stage.host.boardUnit))
                                    font.weight: byteCell.selected ? Font.Bold : Font.Normal
                                }
                                TapHandler {
                                    onTapped: {
                                        stage.host.debugModel.selectMemoryCursor(byteCell.cellOffset)
                                        stage.host.debugModel.focusZone = 1
                                    }
                                }
                            }
                        }
                    }

                    Text {
                        width: 164 * stage.host.boardUnit
                        anchors.verticalCenter: parent.verticalCenter
                        text: hexRowDel.item.ascii ?? ""
                        color: ThemeInk.muted
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(15 * stage.host.boardUnit))
                        elide: Text.ElideRight
                    }
                }
            }
        }
    }

    // 7. FREEZES & LABELS PANEL.
    RowLayout {
        objectName: "debugEclipseFreezes"
        visible: stage.host.activeTab === (stage.host.keys.freezes ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 14 * stage.host.boardUnit

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            clip: true

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 12 * stage.host.boardUnit
                spacing: 8 * stage.host.boardUnit
                RowLayout {
                    Layout.fillWidth: true
                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.freezesHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                    Item { Layout.fillWidth: true }
                    DebugEclipseActionPill {
                        boardUnit: stage.host.boardUnit
                        text: stage.host.labels.freezeBtn ?? ""
                        pillHeight: 28 * stage.host.boardUnit
                        onTriggered: stage.host.debugModel.freezeObjectAddress()
                    }
                }
                ListView {
                    id: freezeListView
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 6 * stage.host.boardUnit
                    model: freezesModel
                    delegate: Rectangle {
                        id: frzRow
                        required property var item
                        width: freezeListView.width
                        height: 36 * stage.host.boardUnit
                        radius: 8 * stage.host.boardUnit
                        color: Kit.Tokens.surfaceRaised
                        RowLayout {
                            anchors.fill: parent
                            anchors.margins: 8 * stage.host.boardUnit
                            Text {
                                Layout.fillWidth: true
                                text: frzRow.item.summary ?? ""
                                color: Kit.Tokens.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                elide: Text.ElideRight
                            }
                            DebugEclipseActionPill {
                                boardUnit: stage.host.boardUnit
                                text: stage.host.labels.removeBtn ?? ""
                                danger: true
                                pillHeight: 24 * stage.host.boardUnit
                                fontSize: 12
                                onTriggered: stage.host.debugModel.removeFreeze(frzRow.item.id ?? -1)
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            clip: true

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 12 * stage.host.boardUnit
                spacing: 8 * stage.host.boardUnit
                CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.labelsHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                ListView {
                    id: symLabelsList
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 4 * stage.host.boardUnit
                    model: labelsModel
                    delegate: Rectangle {
                        id: lblRow
                        required property var item
                        width: symLabelsList.width
                        height: 32 * stage.host.boardUnit
                        radius: 6 * stage.host.boardUnit
                        color: Kit.Tokens.surfaceRaised
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.margins: 10 * stage.host.boardUnit
                            text: lblRow.item.summary ?? ""
                            color: Kit.Tokens.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                            elide: Text.ElideRight
                        }
                        TapHandler {
                            onTapped: stage.host.debugModel.seekMemory(lblRow.item.addrHex ?? "")
                        }
                    }
                }
            }
        }
    }
}
