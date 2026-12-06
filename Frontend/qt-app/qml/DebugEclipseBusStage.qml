pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Bus and hardware stage panels: Audio, DMA & Vectors, Hardware Events, and MMIO / Unit Registers.
Item {
    id: stage
    required property var host

    EclipseListModel { id: audioModel; rows: stage.host.debugModel.audioRowsJson }
    EclipseListModel { id: dmaModel; rows: stage.host.debugModel.dmaRowsJson }
    EclipseListModel { id: vectorsModel; rows: stage.host.debugModel.vectorsRowsJson }
    EclipseListModel { id: hwEventsModel; rows: stage.host.debugModel.hwEventsRowsJson }
    EclipseListModel { id: mmioModel; rows: stage.host.debugModel.mmioRowsJson }
    EclipseListModel { id: unitsModel; rows: stage.host.debugModel.unitsRowsJson }

    component SummaryListPane: Rectangle {
        id: pane
        required property string heading
        required property var listModel
        required property int selectedIndex
        signal rowTapped(int idx)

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
            CardLine { unit: stage.host.boardUnit; boardLine: true; text: pane.heading; size: 15; weight: Font.Bold; color: ThemeInk.corona }
            ListView {
                id: summaryListView
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 4 * stage.host.boardUnit
                model: pane.listModel
                delegate: Rectangle {
                    id: sumRow
                    required property int index
                    required property var item
                    width: summaryListView.width
                    height: 34 * stage.host.boardUnit
                    radius: 6 * stage.host.boardUnit
                    color: pane.selectedIndex === sumRow.index ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.margins: 10 * stage.host.boardUnit
                        text: sumRow.item.summary ?? ""
                        color: Kit.Tokens.textStrong
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                        elide: Text.ElideRight
                    }
                    TapHandler {
                        onTapped: pane.rowTapped(sumRow.index)
                    }
                }
            }
        }
    }

    // 13. AUDIO MIXER & OSCILLOSCOPE.
    ColumnLayout {
        objectName: "debugEclipseAudio"
        visible: stage.host.activeTab === (stage.host.keys.audio ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 12 * stage.host.boardUnit

        Rectangle {
            visible: stage.host.view.audioPeek?.available ?? false
            Layout.fillWidth: true
            Layout.preferredHeight: 140 * stage.host.boardUnit
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 12 * stage.host.boardUnit
                spacing: 6 * stage.host.boardUnit
                RowLayout {
                    Layout.fillWidth: true
                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.scopeHeading ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }
                    Item { Layout.fillWidth: true }
                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.view.audioPeek?.rateText ?? ""; size: 12; color: ThemeInk.muted }
                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.view.audioPeek?.peakText ?? ""; size: 12; weight: Font.Bold; color: Kit.Tokens.textStrong }
                }
                Image {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    fillMode: Image.Stretch
                    smooth: false
                    cache: false
                    source: stage.host.view.audioPeek?.imageUrl ?? ""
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
                id: audioListView
                anchors.fill: parent
                anchors.margins: 12 * stage.host.boardUnit
                clip: true
                spacing: 6 * stage.host.boardUnit
                model: audioModel
                delegate: Rectangle {
                    id: audRow
                    required property int index
                    required property var item
                    readonly property bool sel: (stage.host.view.audioCursor ?? 0) === audRow.index
                    width: audioListView.width
                    height: 44 * stage.host.boardUnit
                    radius: 8 * stage.host.boardUnit
                    color: audRow.sel ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 10 * stage.host.boardUnit
                        CardLine { Layout.fillWidth: true; unit: stage.host.boardUnit; boardLine: true; text: audRow.item.name ?? ""; size: 14; weight: Font.DemiBold; color: Kit.Tokens.textStrong }
                        DebugEclipseActionPill {
                            boardUnit: stage.host.boardUnit
                            text: (audRow.item.muted ?? false) ? (stage.host.labels.muteOn ?? "") : (stage.host.labels.muteOff ?? "")
                            danger: audRow.item.muted ?? false
                            pillHeight: 28 * stage.host.boardUnit
                            onTriggered: stage.host.debugModel.toggleChannelMute(audRow.item.index ?? audRow.index)
                        }
                    }
                    TapHandler {
                        onTapped: stage.host.debugModel.selectAudioChannel(audRow.index)
                    }
                }
            }

            CardLine {
                objectName: "debugEclipseAudioEmpty"
                visible: audioModel.count === 0 && !(stage.host.view.audioPeek?.available ?? false)
                anchors.centerIn: parent
                width: parent.width - 48 * stage.host.boardUnit
                unit: stage.host.boardUnit
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: stage.host.labels.unexposed ?? ""
                size: 16
                weight: Font.DemiBold
                color: ThemeInk.muted
            }
        }
    }

    // 14. DMA & INTERRUPT VECTORS PANEL.
    RowLayout {
        objectName: "debugEclipseDma"
        visible: stage.host.activeTab === (stage.host.keys.dma ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 14 * stage.host.boardUnit

        SummaryListPane {
            heading: stage.host.labels.dmaHeading ?? ""
            listModel: dmaModel
            selectedIndex: stage.host.view.dmaCursor ?? 0
            onRowTapped: (idx) => stage.host.debugModel.selectDma(idx)
        }

        SummaryListPane {
            heading: stage.host.labels.vectorsHeading ?? ""
            listModel: vectorsModel
            selectedIndex: stage.host.view.vectorCursor ?? 0
            onRowTapped: (idx) => stage.host.debugModel.selectVector(idx)
        }
    }

    // 14B. HARDWARE EVENT VIEWER PANEL (Raster canvas + category filters + crosshair + Step Scanline/Dot).
    ColumnLayout {
        objectName: "debugEclipseEvents"
        visible: stage.host.activeTab === (stage.host.keys.events ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 8 * stage.host.boardUnit

        Flow {
            Layout.fillWidth: true
            spacing: 8 * stage.host.boardUnit
            DebugEclipseActionPill {
                objectName: "debugEclipseEventsArmBtn"
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.hwEvents?.armed ?? false) ? (stage.host.labels.disarmBtn ?? "") : (stage.host.labels.armBtn ?? "")
                primary: !(stage.host.view.hwEvents?.armed ?? false)
                active: stage.host.view.hwEvents?.armed ?? false
                onTriggered: stage.host.debugModel.hwEventsToggleArm()
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.hwEvents?.which ?? 0) === 0 ? (stage.host.labels.eventsLastFrame ?? "") : (stage.host.labels.eventsCurFrame ?? "")
                onTriggered: stage.host.debugModel.hwEventsToggleWhich()
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.hwEvents?.backdrop ?? true) ? (stage.host.labels.eventsBackdropOn ?? "") : (stage.host.labels.eventsBackdropOff ?? "")
                active: stage.host.view.hwEvents?.backdrop ?? true
                onTriggered: stage.host.debugModel.hwEventsToggleBackdrop()
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseStepScanlineBtn"
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.stepScanlineBtn ?? ""
                onTriggered: stage.host.debugModel.runControl(stage.host.ops.stepScanline ?? "")
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseStepDotBtn"
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.stepDotBtn ?? ""
                onTriggered: stage.host.debugModel.runControl(stage.host.ops.stepDot ?? "")
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: 6 * stage.host.boardUnit
            Repeater {
                model: stage.host.view.hwEvents?.categories ?? []
                delegate: DebugEclipseActionPill {
                    id: evCatPill
                    required property var modelData
                    boardUnit: stage.host.boardUnit
                    text: evCatPill.modelData.label ?? ""
                    active: evCatPill.modelData.active ?? false
                    pillHeight: 28 * stage.host.boardUnit
                    fontSize: 12
                    onTriggered: stage.host.debugModel.hwEventsToggleCategory(evCatPill.modelData.bit ?? 0)
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 12 * stage.host.boardUnit

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 56
                radius: 14 * stage.host.boardUnit
                color: Kit.Tokens.voidFill
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: ThemeInk.hairline
                clip: true

                Item {
                    id: evCanvasWrap
                    anchors.fill: parent
                    anchors.margins: 8 * stage.host.boardUnit

                    Image {
                        objectName: "debugEclipseEventsImage"
                        anchors.fill: parent
                        fillMode: Image.Stretch
                        smooth: false
                        cache: false
                        source: stage.host.view.hwEventsImageUrl ?? ""
                    }

                    // Crosshair lines for D-pad/mouse nearest-event inspection
                    Rectangle {
                        visible: (stage.host.view.hwEventsImageUrl ?? "").length > 0
                        x: (stage.host.view.hwEvents?.crosshairX ?? 0) * evCanvasWrap.width
                        y: 0
                        width: Math.max(1, 1.5 * stage.host.boardUnit)
                        height: evCanvasWrap.height
                        color: ThemeInk.corona
                    }
                    Rectangle {
                        visible: (stage.host.view.hwEventsImageUrl ?? "").length > 0
                        x: 0
                        y: (stage.host.view.hwEvents?.crosshairY ?? 0) * evCanvasWrap.height
                        width: evCanvasWrap.width
                        height: Math.max(1, 1.5 * stage.host.boardUnit)
                        color: ThemeInk.corona
                    }

                    TapHandler {
                        onTapped: (pt) => stage.host.debugModel.probeHwEventAt(
                            pt.position.x / Math.max(1, evCanvasWrap.width),
                            pt.position.y / Math.max(1, evCanvasWrap.height)
                        )
                    }
                }

                CardLine {
                    visible: (stage.host.view.hwEventsImageUrl ?? "").length === 0
                    anchors.centerIn: parent
                    width: parent.width - 32 * stage.host.boardUnit
                    unit: stage.host.boardUnit
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    text: stage.host.labels.eventsEmpty ?? ""
                    size: 14
                    color: ThemeInk.muted
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 44
                radius: 14 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: ThemeInk.hairline
                clip: true

                ListView {
                    id: hwEventsListView
                    anchors.fill: parent
                    anchors.margins: 8 * stage.host.boardUnit
                    clip: true
                    spacing: 3 * stage.host.boardUnit
                    model: hwEventsModel
                    delegate: Rectangle {
                        id: evRow
                        required property int index
                        required property var item
                        width: hwEventsListView.width
                        height: 28 * stage.host.boardUnit
                        radius: 6 * stage.host.boardUnit
                        color: (stage.host.view.hwEvents?.cursor ?? 0) === evRow.index ? Qt.alpha(ThemeInk.corona, 0.22) : "transparent"
                        Row {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.margins: 6 * stage.host.boardUnit
                            spacing: 6 * stage.host.boardUnit
                            Rectangle {
                                width: 8 * stage.host.boardUnit
                                height: 8 * stage.host.boardUnit
                                radius: 4 * stage.host.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                color: (evRow.item.catColor ?? "").length > 0 ? evRow.item.catColor : ThemeInk.corona
                            }
                            Text {
                                width: Math.max(60, parent.width - 20 * stage.host.boardUnit)
                                text: evRow.item.summary ?? ""
                                color: Kit.Tokens.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(11 * stage.host.boardUnit))
                                elide: Text.ElideRight
                            }
                        }
                        TapHandler {
                            onTapped: stage.host.debugModel.selectHwEvent(evRow.index)
                        }
                    }
                }
            }
        }

        CardLine {
            Layout.fillWidth: true
            unit: stage.host.boardUnit
            boardLine: true
            text: stage.host.view.hwEvents?.rasterText ?? ""
            size: 12
            color: ThemeInk.corona
            elide: Text.ElideRight
        }
    }

    // 15. HARDWARE UNIT REGISTERS & DECODED MMIO BITFIELD INSPECTOR PANEL.
    Rectangle {
        objectName: "debugEclipseUnits"
        visible: stage.host.activeTab === (stage.host.keys.units ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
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
                CardLine {
                    unit: stage.host.boardUnit
                    boardLine: true
                    text: mmioModel.count > 0 ? (stage.host.labels.mmioHeading ?? "") : (stage.host.labels.unitsHeading ?? "")
                    size: 15
                    weight: Font.Bold
                    color: ThemeInk.corona
                }
                Item { Layout.fillWidth: true }
            }

            Flow {
                objectName: "debugEclipseMmioGroups"
                visible: (stage.host.view.mmio?.groups ?? []).length > 0
                Layout.fillWidth: true
                spacing: 6 * stage.host.boardUnit
                DebugEclipseActionPill {
                    boardUnit: stage.host.boardUnit
                    text: stage.host.labels.mmioAllGroups ?? ""
                    active: (stage.host.view.mmio?.selectedGroup ?? "").length === 0
                    pillHeight: 28 * stage.host.boardUnit
                    fontSize: 12
                    onTriggered: stage.host.debugModel.selectMmioGroup("")
                }
                Repeater {
                    model: stage.host.view.mmio?.groups ?? []
                    delegate: DebugEclipseActionPill {
                        id: grpBtn
                        required property var modelData
                        boardUnit: stage.host.boardUnit
                        text: grpBtn.modelData ?? ""
                        active: (stage.host.view.mmio?.selectedGroup ?? "") === (grpBtn.modelData ?? "")
                        pillHeight: 28 * stage.host.boardUnit
                        fontSize: 12
                        onTriggered: stage.host.debugModel.selectMmioGroup(grpBtn.modelData ?? "")
                    }
                }
            }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                // Decoded MMIO Bitfield Inspector List (grouped by PPU/APU/DMA/VDP/GPU/GS)
                ListView {
                    id: mmioListView
                    objectName: "debugEclipseMmioList"
                    visible: mmioModel.count > 0
                    anchors.fill: parent
                    clip: true
                    spacing: 6 * stage.host.boardUnit
                    model: mmioModel
                    delegate: Rectangle {
                        id: mmioRow
                        required property int index
                        required property var item
                        width: mmioListView.width
                        height: mmioCol.implicitHeight + 14 * stage.host.boardUnit
                        radius: 8 * stage.host.boardUnit
                        color: (stage.host.view.mmio?.cursor ?? 0) === mmioRow.index ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                        border.width: Math.max(1, 1 * stage.host.boardUnit)
                        border.color: (stage.host.view.mmio?.cursor ?? 0) === mmioRow.index ? ThemeInk.corona : ThemeInk.hairline

                        Column {
                            id: mmioCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 8 * stage.host.boardUnit
                            spacing: 6 * stage.host.boardUnit

                            RowLayout {
                                width: parent.width
                                Text {
                                    text: mmioRow.item.title ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                    font.weight: Font.Bold
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: mmioRow.item.subtitle ?? ""
                                    color: ThemeInk.muted
                                    font.family: Kit.Tokens.faceInterface
                                    font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                                    elide: Text.ElideRight
                                }
                                Text {
                                    text: mmioRow.item.valueHex ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                    font.weight: Font.Bold
                                }
                                TapHandler {
                                    onTapped: stage.host.debugModel.selectMmioReg(mmioRow.index)
                                }
                            }

                            Flow {
                                width: parent.width
                                spacing: 6 * stage.host.boardUnit
                                Repeater {
                                    model: mmioRow.item.fields ?? []
                                    delegate: DebugEclipseActionPill {
                                        id: fChip
                                        required property int index
                                        required property var modelData
                                        boardUnit: stage.host.boardUnit
                                        text: fChip.modelData.chipText ?? ""
                                        active: fChip.modelData.active ?? false
                                        focused: stage.host.focusZone === 1 && (stage.host.view.mmio?.cursor ?? 0) === mmioRow.index && (stage.host.view.mmio?.fieldCursor ?? 0) === fChip.index
                                        pillHeight: 24 * stage.host.boardUnit
                                        fontSize: 11
                                        onTriggered: {
                                            if (fChip.modelData.canToggle ?? false) {
                                                stage.host.debugModel.toggleMmioField(mmioRow.index, fChip.index)
                                            } else {
                                                stage.host.debugModel.selectMmioReg(mmioRow.index)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Fallback Raw Hardware Unit Registers List
                ListView {
                    id: unitsListView
                    visible: mmioModel.count === 0
                    anchors.fill: parent
                    clip: true
                    spacing: 4 * stage.host.boardUnit
                    model: unitsModel
                    delegate: Rectangle {
                        id: uRow
                        required property int index
                        required property var item
                        width: unitsListView.width
                        height: 32 * stage.host.boardUnit
                        radius: 6 * stage.host.boardUnit
                        color: (stage.host.view.unitCursor ?? 0) === uRow.index ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                        RowLayout {
                            anchors.fill: parent
                            anchors.margins: 10 * stage.host.boardUnit
                            Text {
                                text: uRow.item.summary ?? ""
                                color: Kit.Tokens.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                            }
                            Item { Layout.fillWidth: true }
                            Text {
                                text: uRow.item.binText ?? ""
                                color: ThemeInk.muted
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                            }
                        }
                        TapHandler {
                            onTapped: stage.host.debugModel.selectUnitReg(uRow.index)
                        }
                    }
                }
                CardLine {
                    objectName: "debugEclipseUnitsEmpty"
                    visible: mmioModel.count === 0 && unitsModel.count === 0
                    anchors.centerIn: parent
                    width: parent.width - 32 * stage.host.boardUnit
                    unit: stage.host.boardUnit
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    text: stage.host.labels.unexposed ?? ""
                    size: 16
                    weight: Font.DemiBold
                    color: ThemeInk.muted
                }
            }
        }
    }
}
