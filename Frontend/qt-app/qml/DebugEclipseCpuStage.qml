pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// CPU stage panels: Disassembly & Registers, Breakpoints & Watches, Profile, and Trace.
Item {
    id: stage
    required property var host
    required property var watchesModel

    EclipseListModel { id: disasmModel; rows: stage.host.debugModel.disasmRowsJson }
    EclipseListModel { id: regsModel; rows: stage.host.debugModel.registersRowsJson }
    EclipseListModel { id: stackModel; rows: stage.host.debugModel.callStackRowsJson }
    EclipseListModel { id: bpsModel; rows: stage.host.debugModel.breakpointsRowsJson }
    EclipseListModel { id: profileModel; rows: stage.host.debugModel.profileRowsJson }
    EclipseListModel { id: traceModel; rows: stage.host.debugModel.traceRowsJson }

    // 3. CPU & DISASSEMBLY PANEL.
    ColumnLayout {
        objectName: "debugEclipseCpu"
        visible: stage.host.activeTab === (stage.host.keys.cpu ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 8 * stage.host.boardUnit

        Flow {
            Layout.fillWidth: true
            spacing: 8 * stage.host.boardUnit

            Repeater {
                model: stage.host.view.processors ?? []
                delegate: DebugEclipseActionPill {
                    id: cpuChip
                    required property var modelData
                    boardUnit: stage.host.boardUnit
                    text: cpuChip.modelData.name ?? ""
                    active: (stage.host.view.selectedCpu ?? 0) === (cpuChip.modelData.index ?? 0)
                    onTriggered: stage.host.debugModel.selectCpu(cpuChip.modelData.index ?? 0)
                }
            }

            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.goPcBtn ?? ""
                onTriggered: stage.host.debugModel.goToPc()
            }

            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.seekBtn ?? ""
                onTriggered: stage.host.debugModel.openHexPad(stage.host.keys.disasmSeek ?? "", stage.host.view.pcHex ?? "")
            }

            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.toggleBpBtn ?? ""
                onTriggered: stage.host.debugModel.openHexPad(stage.host.keys.bpAdd ?? "", stage.host.view.pcHex ?? "")
            }

            DebugEclipseActionPill {
                objectName: "debugEclipseDisasmModeBtn"
                boardUnit: stage.host.boardUnit
                text: stage.host.view.disasmHintLabel ?? ""
                active: (stage.host.view.disasmHints ?? []).length > 1
                onTriggered: stage.host.debugModel.cycleDisasmHint()
            }

            Rectangle {
                visible: stage.host.view.coverage?.available ?? false
                height: 34 * stage.host.boardUnit
                width: covBadgeTxt.width + 20 * stage.host.boardUnit
                radius: 17 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: ThemeInk.hairline
                CardLine {
                    id: covBadgeTxt
                    anchors.centerIn: parent
                    unit: stage.host.boardUnit
                    boardLine: true
                    text: stage.host.view.coverage?.percentText ?? ""
                    size: 12
                    color: ThemeInk.corona
                }
            }
        }

        // CDL Summary & Controls Strip (shown when core exposes DEBUG_CDL)
        Flow {
            objectName: "debugEclipseCdlStrip"
            visible: stage.host.view.cdl?.supported ?? false
            Layout.fillWidth: true
            spacing: 6 * stage.host.boardUnit

            Rectangle {
                visible: (stage.host.view.cdl?.coverageText ?? "").length > 0
                height: 30 * stage.host.boardUnit
                width: Math.min(360 * stage.host.boardUnit, cdlCovTxt.width + 18 * stage.host.boardUnit)
                radius: 15 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: (stage.host.view.cdl?.armed ?? false) ? ThemeInk.success : ThemeInk.hairline
                clip: true
                CardLine {
                    id: cdlCovTxt
                    anchors.centerIn: parent
                    unit: stage.host.boardUnit
                    boardLine: true
                    text: stage.host.view.cdl?.coverageText ?? ""
                    size: 12
                    color: (stage.host.view.cdl?.armed ?? false) ? ThemeInk.success : ThemeInk.corona
                }
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.cdl?.armed ?? false) ? (stage.host.labels.disarmBtn ?? "") : (stage.host.labels.armBtn ?? "")
                active: stage.host.view.cdl?.armed ?? false
                pillHeight: 30 * stage.host.boardUnit
                fontSize: 12
                onTriggered: stage.host.debugModel.cdlToggleArm()
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.clearBtn ?? ""
                pillHeight: 30 * stage.host.boardUnit
                fontSize: 12
                onTriggered: stage.host.debugModel.cdlClear()
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.cdlSaveBtn ?? ""
                pillHeight: 30 * stage.host.boardUnit
                fontSize: 12
                onTriggered: stage.host.debugModel.cdlSave()
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.cdlLoadBtn ?? ""
                pillHeight: 30 * stage.host.boardUnit
                fontSize: 12
                onTriggered: stage.host.debugModel.cdlLoad()
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 14 * stage.host.boardUnit

            // Disassembly List (scroll-retaining EclipseListModel + CDL gutter badges)
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 62
                radius: 14 * stage.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * stage.host.boardUnit)
                border.color: ThemeInk.hairline
                clip: true

                ListView {
                    id: disasmList
                    anchors.fill: parent
                    anchors.margins: 8 * stage.host.boardUnit
                    clip: true
                    spacing: 3 * stage.host.boardUnit
                    model: disasmModel
                    delegate: Rectangle {
                        id: disRow
                        required property int index
                        required property var item
                        readonly property bool selected: (stage.host.view.disasmCursor ?? 0) === disRow.index
                        readonly property bool isPc: disRow.item.isPc ?? false
                        readonly property bool hasBp: disRow.item.hasBp ?? false
                        readonly property string cdlBadge: disRow.item.cdlBadge ?? ""
                        width: disasmList.width
                        height: 30 * stage.host.boardUnit
                        radius: 6 * stage.host.boardUnit
                        color: disRow.selected ? Qt.alpha(ThemeInk.corona, 0.20)
                            : (disRow.isPc ? ThemeInk.attentionFill : "transparent")
                        border.width: disRow.selected ? Math.max(1, 1 * stage.host.boardUnit) : 0
                        border.color: ThemeInk.corona

                        Row {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.margins: 8 * stage.host.boardUnit
                            spacing: 6 * stage.host.boardUnit

                            Text {
                                width: 14 * stage.host.boardUnit
                                text: disRow.hasBp ? (stage.host.labels.bpGutterMark ?? "") : (disRow.isPc ? (stage.host.labels.pcGutterMark ?? "") : "")
                                color: disRow.hasBp ? ThemeInk.error : ThemeInk.attention
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                            }
                            Text {
                                visible: disRow.cdlBadge.length > 0
                                width: 54 * stage.host.boardUnit
                                text: disRow.cdlBadge
                                color: (disRow.item.cdlColor ?? "").length > 0 ? disRow.item.cdlColor : ThemeInk.dim
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(9, Math.round(11 * stage.host.boardUnit))
                                font.weight: Font.Bold
                            }
                            Text {
                                width: 82 * stage.host.boardUnit
                                text: disRow.item.addrHex ?? ""
                                color: disRow.isPc ? ThemeInk.attention : ThemeInk.corona
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                font.weight: Font.Bold
                            }
                            Text {
                                width: 84 * stage.host.boardUnit
                                text: disRow.item.bytesHex ?? ""
                                color: ThemeInk.dim
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                                elide: Text.ElideRight
                            }
                            Text {
                                width: 64 * stage.host.boardUnit
                                text: disRow.item.mnemonic ?? ""
                                color: Kit.Tokens.textStrong
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                font.weight: Font.Bold
                            }
                            Text {
                                width: Math.max(40, parent.width - (disRow.cdlBadge.length > 0 ? 330 : 270) * stage.host.boardUnit)
                                text: disRow.item.operands ?? ""
                                color: Kit.Tokens.text
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                elide: Text.ElideRight
                            }
                        }
                        TapHandler {
                            onTapped: {
                                stage.host.debugModel.selectDisasmRow(disRow.index)
                                stage.host.debugModel.focusZone = 1
                            }
                        }
                    }
                }
            }

            // Right split: Registers (with inline HexPad write) + Call Stack
            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 38
                spacing: 10 * stage.host.boardUnit

                Rectangle {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredHeight: 58
                    radius: 14 * stage.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: Math.max(1, 1 * stage.host.boardUnit)
                    border.color: ThemeInk.hairline
                    clip: true

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 10 * stage.host.boardUnit
                        spacing: 6 * stage.host.boardUnit

                        RowLayout {
                            Layout.fillWidth: true
                            CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.regsHeading ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }
                            Item { Layout.fillWidth: true }
                            DebugEclipseActionPill {
                                objectName: "debugEclipseEditRegBtn"
                                visible: (stage.host.view.writableRegisters ?? false) && regsModel.count > 0
                                boardUnit: stage.host.boardUnit
                                text: stage.host.labels.editRegBtn ?? ""
                                pillHeight: 24 * stage.host.boardUnit
                                fontSize: 11
                                onTriggered: stage.host.debugModel.openRegisterWrite(stage.host.view.regCursor ?? 0)
                            }
                        }
                        ListView {
                            id: regsList
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            spacing: 3 * stage.host.boardUnit
                            model: regsModel
                            delegate: Rectangle {
                                id: regRow
                                required property int index
                                required property var item
                                readonly property bool selected: (stage.host.view.regCursor ?? 0) === regRow.index
                                readonly property bool regFocused: stage.host.focusZone === 1 && (stage.host.view.cpuSubPane ?? 0) === 1 && regRow.selected
                                width: regsList.width
                                height: 26 * stage.host.boardUnit
                                radius: 6 * stage.host.boardUnit
                                color: regRow.selected ? Qt.alpha(ThemeInk.corona, 0.16) : "transparent"
                                border.width: regRow.regFocused ? Math.max(1, 1.5 * stage.host.boardUnit) : 0
                                border.color: ThemeInk.corona
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 6 * stage.host.boardUnit
                                    anchors.rightMargin: 6 * stage.host.boardUnit
                                    Text {
                                        text: regRow.item.name ?? ""
                                        color: regRow.selected ? ThemeInk.corona : ThemeInk.muted
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                        font.weight: Font.Bold
                                    }
                                    Item { Layout.fillWidth: true }
                                    Text {
                                        text: regRow.item.valueHex ?? ""
                                        color: Kit.Tokens.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                    }
                                }
                                TapHandler {
                                    onTapped: stage.host.debugModel.selectRegister(regRow.index)
                                    onDoubleTapped: stage.host.debugModel.openRegisterWrite(regRow.index)
                                }
                            }
                        }
                        // Gated strictly on writable_registers (hidden on read-only cores)
                        RowLayout {
                            objectName: "debugEclipseSetRegRow"
                            visible: stage.host.view.writableRegisters ?? false
                            Layout.fillWidth: true
                            spacing: 6 * stage.host.boardUnit
                            TextField {
                                id: bpRegNameInput
                                objectName: "debugEclipseRegNameInput"
                                Layout.preferredWidth: 74 * stage.host.boardUnit
                                placeholderText: stage.host.labels.regNamePlaceholder ?? ""
                            }
                            TextField {
                                id: bpRegValInput
                                objectName: "debugEclipseRegValInput"
                                Layout.fillWidth: true
                                placeholderText: stage.host.labels.regValPlaceholder ?? ""
                            }
                            DebugEclipseActionPill {
                                boardUnit: stage.host.boardUnit
                                text: stage.host.labels.setRegBtn ?? ""
                                onTriggered: stage.host.debugModel.setRegister(bpRegNameInput.text, bpRegValInput.text)
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.preferredHeight: 42
                    radius: 14 * stage.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: Math.max(1, 1 * stage.host.boardUnit)
                    border.color: ThemeInk.hairline
                    clip: true

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 10 * stage.host.boardUnit
                        spacing: 6 * stage.host.boardUnit

                        CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.stackHeading ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }
                        ListView {
                            id: stackList
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            spacing: 3 * stage.host.boardUnit
                            model: stackModel
                            delegate: Rectangle {
                                id: stackRow
                                required property var item
                                width: stackList.width
                                height: 26 * stage.host.boardUnit
                                radius: 6 * stage.host.boardUnit
                                color: "transparent"
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    text: stackRow.item.summary ?? ""
                                    color: Kit.Tokens.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                                    elide: Text.ElideRight
                                }
                                TapHandler {
                                    onTapped: stage.host.debugModel.seekMemory(stackRow.item.addrHex ?? "")
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 4. BREAKPOINTS & WATCHES PANEL.
    ColumnLayout {
        objectName: "debugEclipseBreakpoints"
        visible: stage.host.activeTab === (stage.host.keys.breakpoints ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 12 * stage.host.boardUnit

        Row {
            spacing: 10 * stage.host.boardUnit
            DebugEclipseActionPill {
                objectName: "debugEclipseBpInput"
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.addBpBtn ?? ""
                primary: true
                onTriggered: stage.host.debugModel.openHexPad(stage.host.keys.bpAdd ?? "", stage.host.view.pcHex ?? "")
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseWatchAddrInput"
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.addWatchBtn ?? ""
                onTriggered: stage.host.debugModel.openHexPad(stage.host.keys.watchAdd ?? "", stage.host.view.memoryCursor?.addrHex ?? "")
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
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
                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.bpHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                    ListView {
                        id: bpListView
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: 6 * stage.host.boardUnit
                        model: bpsModel
                        delegate: Rectangle {
                            id: bpRow
                            required property int index
                            required property var item
                            width: bpListView.width
                            height: 40 * stage.host.boardUnit
                            radius: 8 * stage.host.boardUnit
                            color: (stage.host.view.bpCursor ?? 0) === bpRow.index ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                            RowLayout {
                                anchors.fill: parent
                                anchors.margins: 8 * stage.host.boardUnit
                                Text {
                                    Layout.fillWidth: true
                                    text: bpRow.item.summary ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                    elide: Text.ElideRight
                                }
                                DebugEclipseActionPill {
                                    boardUnit: stage.host.boardUnit
                                    text: (bpRow.item.enabled ?? true) ? (stage.host.labels.disableBtn ?? "") : (stage.host.labels.enableBtn ?? "")
                                    pillHeight: 26 * stage.host.boardUnit
                                    fontSize: 12
                                    onTriggered: stage.host.debugModel.toggleBreakpointEnabled(bpRow.item.id ?? -1, !(bpRow.item.enabled ?? true))
                                }
                                DebugEclipseActionPill {
                                    boardUnit: stage.host.boardUnit
                                    text: stage.host.labels.removeBtn ?? ""
                                    danger: true
                                    pillHeight: 26 * stage.host.boardUnit
                                    fontSize: 12
                                    onTriggered: stage.host.debugModel.removeBreakpoint(bpRow.item.id ?? -1)
                                }
                            }
                            TapHandler {
                                onTapped: stage.host.debugModel.selectBreakpoint(bpRow.index)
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
                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.watchHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                    ListView {
                        id: watchListView
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: 6 * stage.host.boardUnit
                        model: stage.watchesModel
                        delegate: Rectangle {
                            id: wRow
                            required property int index
                            required property var item
                            width: watchListView.width
                            height: 40 * stage.host.boardUnit
                            radius: 8 * stage.host.boardUnit
                            color: Kit.Tokens.surfaceRaised
                            RowLayout {
                                anchors.fill: parent
                                anchors.margins: 8 * stage.host.boardUnit
                                Text {
                                    Layout.fillWidth: true
                                    text: wRow.item.summary ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                                    elide: Text.ElideRight
                                }
                                DebugEclipseActionPill {
                                    boardUnit: stage.host.boardUnit
                                    text: stage.host.labels.removeBtn ?? ""
                                    danger: true
                                    pillHeight: 26 * stage.host.boardUnit
                                    fontSize: 12
                                    onTriggered: stage.host.debugModel.removeWatch(wRow.item.id ?? -1)
                                }
                            }
                            TapHandler {
                                onTapped: stage.host.debugModel.selectWatch(wRow.index)
                            }
                        }
                    }
                }
            }
        }
    }

    // 5. COVERAGE & EXCLUSIVE PROFILER PANEL.
    ColumnLayout {
        objectName: "debugEclipseProfile"
        visible: stage.host.activeTab === (stage.host.keys.profile ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 12 * stage.host.boardUnit

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 56 * stage.host.boardUnit
            radius: 12 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            RowLayout {
                anchors.fill: parent
                anchors.margins: 12 * stage.host.boardUnit
                spacing: 10 * stage.host.boardUnit
                CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.coverageHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                CardLine { Layout.fillWidth: true; unit: stage.host.boardUnit; boardLine: true; text: stage.host.view.coverage?.percentText ?? ""; size: 14; color: Kit.Tokens.textStrong }
                DebugEclipseActionPill {
                    boardUnit: stage.host.boardUnit
                    text: (stage.host.view.coverage?.armed ?? false) ? (stage.host.labels.disarmBtn ?? "") : (stage.host.labels.armBtn ?? "")
                    onTriggered: stage.host.debugModel.diagOp(stage.host.labels.coverageHeading ?? "", (stage.host.view.coverage?.armed ?? false) ? (stage.host.labels.disarmBtn ?? "") : (stage.host.labels.armBtn ?? ""))
                }
                DebugEclipseActionPill {
                    boardUnit: stage.host.boardUnit
                    text: stage.host.labels.clearBtn ?? ""
                    onTriggered: stage.host.debugModel.diagOp(stage.host.labels.coverageHeading ?? "", stage.host.labels.clearBtn ?? "")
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
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10 * stage.host.boardUnit
                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.profileHeading ?? ""; size: 15; weight: Font.Bold; color: ThemeInk.corona }
                    Item { Layout.fillWidth: true }
                    DebugEclipseActionPill {
                        boardUnit: stage.host.boardUnit
                        text: (stage.host.view.profile?.profiling ?? false) ? (stage.host.labels.disarmBtn ?? "") : (stage.host.labels.armBtn ?? "")
                        onTriggered: stage.host.debugModel.diagOp(stage.host.labels.profileHeading ?? "", (stage.host.view.profile?.profiling ?? false) ? (stage.host.labels.disarmBtn ?? "") : (stage.host.labels.armBtn ?? ""))
                    }
                    DebugEclipseActionPill {
                        boardUnit: stage.host.boardUnit
                        text: stage.host.labels.clearBtn ?? ""
                        onTriggered: stage.host.debugModel.diagOp(stage.host.labels.profileHeading ?? "", stage.host.labels.clearBtn ?? "")
                    }
                }
                ListView {
                    id: profListView
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 4 * stage.host.boardUnit
                    model: profileModel
                    delegate: Rectangle {
                        id: profRow
                        required property var item
                        width: profListView.width
                        height: 30 * stage.host.boardUnit
                        radius: 6 * stage.host.boardUnit
                        color: Kit.Tokens.surfaceRaised
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.margins: 10 * stage.host.boardUnit
                            text: profRow.item.summary ?? ""
                            color: Kit.Tokens.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                            elide: Text.ElideRight
                        }
                    }
                }
            }
        }
    }

    // 5B. INSTRUCTION TRACE LOGGER PANEL.
    ColumnLayout {
        objectName: "debugEclipseTrace"
        visible: stage.host.activeTab === (stage.host.keys.trace ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 10 * stage.host.boardUnit

        Flow {
            Layout.fillWidth: true
            spacing: 8 * stage.host.boardUnit
            DebugEclipseActionPill {
                objectName: "debugEclipseTraceArmBtn"
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.trace?.armed ?? false) ? (stage.host.labels.disarmBtn ?? "") : (stage.host.labels.armBtn ?? "")
                primary: !(stage.host.view.trace?.armed ?? false)
                active: stage.host.view.trace?.armed ?? false
                onTriggered: stage.host.debugModel.traceToggleArm()
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.clearBtn ?? ""
                onTriggered: stage.host.debugModel.traceClear()
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseTraceFilterBtn"
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.trace?.conditionLabel ?? "").length > 0 ? (stage.host.view.trace?.conditionLabel ?? "") : (stage.host.labels.traceFilterBtn ?? "")
                active: (stage.host.view.trace?.condition ?? "").length > 0
                onTriggered: stage.host.debugModel.openKeyboard(stage.host.keys.traceFilter ?? "", stage.host.view.trace?.condition ?? "")
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.trace?.streaming ?? false) ? (stage.host.labels.traceStreamOn ?? "") : (stage.host.labels.traceStreamOff ?? "")
                active: stage.host.view.trace?.streaming ?? false
                onTriggered: stage.host.debugModel.traceToggleStream()
            }
            DebugEclipseActionPill {
                boardUnit: stage.host.boardUnit
                text: stage.host.labels.traceExportBtn ?? ""
                onTriggered: stage.host.debugModel.traceExport()
            }
            CardLine {
                unit: stage.host.boardUnit
                boardLine: true
                text: stage.host.view.trace?.statusText ?? ""
                size: 13
                color: ThemeInk.corona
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
                id: traceListView
                anchors.fill: parent
                anchors.margins: 10 * stage.host.boardUnit
                clip: true
                spacing: 3 * stage.host.boardUnit
                model: traceModel
                delegate: Rectangle {
                    id: trRow
                    required property int index
                    required property var item
                    readonly property bool selected: (stage.host.view.trace?.cursor ?? 0) === trRow.index
                    width: traceListView.width
                    height: 28 * stage.host.boardUnit
                    radius: 6 * stage.host.boardUnit
                    color: trRow.selected ? Qt.alpha(ThemeInk.corona, 0.20) : "transparent"
                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.margins: 8 * stage.host.boardUnit
                        spacing: 8 * stage.host.boardUnit
                        Text {
                            width: 72 * stage.host.boardUnit
                            text: trRow.item.beamText ?? ""
                            color: ThemeInk.dim
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                        }
                        Text {
                            width: 82 * stage.host.boardUnit
                            text: trRow.item.pc_text ?? ""
                            color: ThemeInk.corona
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                            font.weight: Font.Bold
                        }
                        Text {
                            width: 140 * stage.host.boardUnit
                            text: trRow.item.insnText ?? ""
                            color: Kit.Tokens.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                            elide: Text.ElideRight
                        }
                        Text {
                            width: Math.max(60, parent.width - 330 * stage.host.boardUnit)
                            text: trRow.item.detailText ?? ""
                            color: ThemeInk.muted
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * stage.host.boardUnit))
                            elide: Text.ElideRight
                        }
                    }
                    TapHandler {
                        onTapped: stage.host.debugModel.selectTraceRow(trRow.index)
                    }
                }
            }

            CardLine {
                visible: traceModel.count === 0
                anchors.centerIn: parent
                width: parent.width - 32 * stage.host.boardUnit
                unit: stage.host.boardUnit
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: stage.host.labels.traceEmpty ?? ""
                size: 15
                color: ThemeInk.muted
            }
        }
    }
}
