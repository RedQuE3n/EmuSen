pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Breakpoints/watches, instruction trace logger, and hardware event viewer panels.
Item {
    id: panel
    required property var host

    EclipseListModel { id: deskTraceModel; rows: panel.host.debugModel.traceRowsJson }
    EclipseListModel { id: deskHwEventsModel; rows: panel.host.debugModel.hwEventsRowsJson }

    component RemovableEntryRow: Rectangle {
        id: entryRow
        property string summaryText: ""
        signal removeRequested()

        height: Math.round(30 * panel.host.px)
        radius: Math.round(6 * panel.host.px)
        color: ThemeInk.surfaceRaised

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Math.round(10 * panel.host.px)
            anchors.rightMargin: Math.round(10 * panel.host.px)
            Text {
                Layout.fillWidth: true
                text: entryRow.summaryText
                color: ThemeInk.text
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                text: panel.host.labels.removeBtn ?? ""
                color: ThemeInk.error
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                TapHandler { onTapped: entryRow.removeRequested() }
            }
        }
    }

    component SelectableLogRow: Rectangle {
        id: logRow
        property bool active: false
        property string summaryText: ""
        signal selected()

        height: Math.round(22 * panel.host.px)
        color: logRow.active ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised

        Text {
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: Math.round(6 * panel.host.px)
            text: logRow.summaryText
            color: ThemeInk.textStrong
            font.family: Kit.Tokens.faceCode
            font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
            elide: Text.ElideRight
        }
        TapHandler { onTapped: logRow.selected() }
    }

    // Panel 10: Breakpoints & Data Watches.
    ColumnLayout {
        visible: panel.host.activeTab === (panel.host.keys.breakpoints ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)
            DesktopDebugInput {
                id: bpInput
                px: panel.host.px
                Layout.fillWidth: true
                placeholder: panel.host.labels.bpPlaceholder ?? ""
                onSubmitted: (value) => panel.host.debugModel.toggleBreakpoint(value)
            }
            DesktopDebugButton {
                px: panel.host.px
                padX: 14
                borderWidth: 0
                fillColor: Kit.Tokens.accent
                textColor: Kit.Tokens.overAccent
                text: panel.host.labels.toggleBpBtn ?? ""
                onActivated: panel.host.debugModel.toggleBreakpoint(bpInput.text)
            }
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Math.round(4 * panel.host.px)
            model: panel.host.view.breakpoints?.all ?? []
            delegate: RemovableEntryRow {
                id: bpItemRow
                required property var modelData
                width: ListView.view.width
                summaryText: bpItemRow.modelData.summary ?? ""
                onRemoveRequested: panel.host.debugModel.removeBreakpoint(bpItemRow.modelData.id ?? -1)
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)
            DesktopDebugInput {
                id: watchSpaceInput
                px: panel.host.px
                Layout.preferredWidth: Math.round(110 * panel.host.px)
                placeholder: panel.host.labels.watchSpacePlaceholder ?? ""
            }
            DesktopDebugInput {
                id: watchAddrInput
                px: panel.host.px
                Layout.fillWidth: true
                placeholder: panel.host.labels.watchAddrPlaceholder ?? ""
                onSubmitted: (value) => panel.host.debugModel.addWatch(watchSpaceInput.text, value, 1)
            }
            DesktopDebugButton {
                px: panel.host.px
                text: panel.host.labels.addWatchBtn ?? ""
                onActivated: panel.host.debugModel.addWatch(watchSpaceInput.text, watchAddrInput.text, 1)
            }
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Math.round(4 * panel.host.px)
            model: panel.host.view.watches ?? []
            delegate: RemovableEntryRow {
                id: wRow
                required property var modelData
                width: ListView.view.width
                summaryText: wRow.modelData.summary ?? ""
                onRemoveRequested: panel.host.debugModel.removeWatch(wRow.modelData.id ?? -1)
            }
        }
    }

    // Panel 10B: Instruction Trace Logger.
    ColumnLayout {
        objectName: "desktopDebugTrace"
        visible: panel.host.activeTab === (panel.host.keys.trace ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                borderWidth: 0
                fillColor: (panel.host.view.trace?.armed ?? false) ? ThemeInk.coronaSoft : Kit.Tokens.accent
                textColor: (panel.host.view.trace?.armed ?? false) ? ThemeInk.textStrong : Kit.Tokens.overAccent
                text: (panel.host.view.trace?.armed ?? false) ? (panel.host.labels.disarmBtn ?? "") : (panel.host.labels.armBtn ?? "")
                onActivated: panel.host.debugModel.traceToggleArm()
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                textColor: ThemeInk.text
                text: panel.host.labels.clearBtn ?? ""
                onActivated: panel.host.debugModel.traceClear()
            }
            DesktopDebugInput {
                id: deskTraceCondInput
                px: panel.host.px
                boxHeight: 26
                Layout.fillWidth: true
                placeholder: panel.host.labels.traceFilterPlaceholder ?? ""
                onSubmitted: (value) => panel.host.debugModel.traceSetCondition(value)
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                fillColor: (panel.host.view.trace?.streaming ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                text: (panel.host.view.trace?.streaming ?? false) ? (panel.host.labels.traceStreamOn ?? "") : (panel.host.labels.traceStreamOff ?? "")
                onActivated: panel.host.debugModel.traceToggleStream()
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                text: panel.host.labels.traceExportBtn ?? ""
                onActivated: panel.host.debugModel.traceExport()
            }
        }

        Text {
            text: panel.host.view.trace?.statusText ?? ""
            color: ThemeInk.corona
            font.family: Kit.Tokens.faceCode
            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Math.round(2 * panel.host.px)
            model: deskTraceModel
            delegate: SelectableLogRow {
                id: deskTrRow
                required property int index
                required property var item
                width: ListView.view.width
                active: (panel.host.view.trace?.cursor ?? 0) === deskTrRow.index
                summaryText: deskTrRow.item.summary ?? ""
                onSelected: panel.host.debugModel.selectTraceRow(deskTrRow.index)
            }
        }
    }

    // Panel 10C: Hardware Event Viewer (Raster Canvas + Crosshair + Category Filters + Step Scanline/Dot).
    ColumnLayout {
        objectName: "desktopDebugEvents"
        visible: panel.host.activeTab === (panel.host.keys.events ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)

        Flow {
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                borderWidth: 0
                fillColor: (panel.host.view.hwEvents?.armed ?? false) ? ThemeInk.coronaSoft : Kit.Tokens.accent
                textColor: (panel.host.view.hwEvents?.armed ?? false) ? ThemeInk.textStrong : Kit.Tokens.overAccent
                text: (panel.host.view.hwEvents?.armed ?? false) ? (panel.host.labels.disarmBtn ?? "") : (panel.host.labels.armBtn ?? "")
                onActivated: panel.host.debugModel.hwEventsToggleArm()
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                fontFamily: Kit.Tokens.faceCode
                text: panel.host.labels.stepScanlineBtn ?? ""
                onActivated: panel.host.debugModel.runControl(panel.host.ops.stepScanline ?? "")
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 26
                fontFamily: Kit.Tokens.faceCode
                text: panel.host.labels.stepDotBtn ?? ""
                onActivated: panel.host.debugModel.runControl(panel.host.ops.stepDot ?? "")
            }
            Repeater {
                model: panel.host.view.hwEvents?.categories ?? []
                delegate: DesktopDebugButton {
                    id: deskEvCat
                    required property var modelData
                    px: panel.host.px
                    btnHeight: 24
                    cornerRadius: 5
                    padX: 10
                    fontFamily: Kit.Tokens.faceCode
                    fontMinPx: 9
                    fontScalePx: 10
                    fillColor: (deskEvCat.modelData.active ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                    text: deskEvCat.modelData.label ?? ""
                    onActivated: panel.host.debugModel.hwEventsToggleCategory(deskEvCat.modelData.bit ?? 0)
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Math.round(10 * panel.host.px)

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
                    source: panel.host.view.hwEventsImageUrl ?? ""
                }
                Rectangle {
                    visible: (panel.host.view.hwEventsImageUrl ?? "").length > 0
                    x: (panel.host.view.hwEvents?.crosshairX ?? 0) * deskEvCanvasWrap.width
                    y: 0
                    width: 1
                    height: deskEvCanvasWrap.height
                    color: ThemeInk.corona
                }
                Rectangle {
                    visible: (panel.host.view.hwEventsImageUrl ?? "").length > 0
                    x: 0
                    y: (panel.host.view.hwEvents?.crosshairY ?? 0) * deskEvCanvasWrap.height
                    width: deskEvCanvasWrap.width
                    height: 1
                    color: ThemeInk.corona
                }
                TapHandler {
                    onTapped: (pt) => panel.host.debugModel.probeHwEventAt(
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
                spacing: Math.round(2 * panel.host.px)
                model: deskHwEventsModel
                delegate: SelectableLogRow {
                    id: deskEvRow
                    required property int index
                    required property var item
                    width: ListView.view.width
                    active: (panel.host.view.hwEvents?.cursor ?? 0) === deskEvRow.index
                    summaryText: deskEvRow.item.summary ?? ""
                    onSelected: panel.host.debugModel.selectHwEvent(deskEvRow.index)
                }
            }
        }

        Text {
            text: panel.host.view.hwEvents?.rasterText ?? ""
            color: ThemeInk.corona
            font.family: Kit.Tokens.faceCode
            font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
        }
    }
}
