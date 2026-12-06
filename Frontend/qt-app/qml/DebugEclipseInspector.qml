pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.App

// Zone 2 right context inspector: Inspector, Live Watches, and Quick CLI.
Rectangle {
    id: panel
    objectName: "debugEclipseInspector"
    required property var host
    required property var watchesModel

    width: panel.host.rightPaneW
    height: panel.host.bodyH
    radius: 20 * panel.host.boardUnit
    color: ThemeInk.glass
    border.width: Math.max(1, (panel.host.focusZone === 2 ? 2 : 1) * panel.host.boardUnit)
    border.color: panel.host.focusZone === 2 ? ThemeInk.corona : ThemeInk.hairline
    clip: true

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 16 * panel.host.boardUnit
        spacing: 12 * panel.host.boardUnit

        // Segmented Mode Bar: Inspector | Watches | Quick CLI
        Row {
            Layout.fillWidth: true
            spacing: 6 * panel.host.boardUnit
            DebugEclipseActionPill {
                boardUnit: panel.host.boardUnit
                text: panel.host.labels.inspectorTab ?? ""
                active: panel.host.debugModel.inspectorMode === 0
                pillHeight: 32 * panel.host.boardUnit
                onTriggered: panel.host.debugModel.inspectorMode = 0
            }
            DebugEclipseActionPill {
                boardUnit: panel.host.boardUnit
                text: panel.host.labels.watchesTab ?? ""
                active: panel.host.debugModel.inspectorMode === 1
                pillHeight: 32 * panel.host.boardUnit
                onTriggered: panel.host.debugModel.inspectorMode = 1
            }
            DebugEclipseActionPill {
                boardUnit: panel.host.boardUnit
                text: panel.host.labels.quickCliTab ?? ""
                active: panel.host.debugModel.inspectorMode === 2
                pillHeight: 32 * panel.host.boardUnit
                onTriggered: panel.host.debugModel.inspectorMode = 2
            }
        }

        // Mode 0: Context Inspector (8x Preview + Multi-Type Decode + Action Pills)
        Flickable {
            visible: panel.host.debugModel.inspectorMode === 0
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentHeight: inspCol.implicitHeight
            clip: true

            Column {
                id: inspCol
                width: parent.width
                spacing: 12 * panel.host.boardUnit

                CardLine {
                    visible: !panel.host.inspector
                    width: parent.width
                    wrapMode: Text.WordWrap
                    unit: panel.host.boardUnit
                    text: panel.host.labels.noProbe ?? ""
                    size: 15
                    color: ThemeInk.muted
                }

                // Zoomed 8x Tile/Sprite Preview or Palette Swatch Preview
                Rectangle {
                    visible: panel.host.inspector !== null && ((panel.host.inspector?.preview_url ?? "").length > 0 || (panel.host.inspector?.swatch_css ?? "").length > 0)
                    width: parent.width
                    height: 156 * panel.host.boardUnit
                    radius: 14 * panel.host.boardUnit
                    color: Kit.Tokens.voidFill
                    border.width: Math.max(1, 1 * panel.host.boardUnit)
                    border.color: ThemeInk.hairline

                    Image {
                        visible: (panel.host.inspector?.preview_url ?? "").length > 0
                        anchors.centerIn: parent
                        width: 128 * panel.host.boardUnit
                        height: 128 * panel.host.boardUnit
                        fillMode: Image.PreserveAspectFit
                        smooth: false
                        cache: false
                        source: panel.host.inspector?.preview_url ?? ""
                    }

                    Rectangle {
                        visible: (panel.host.inspector?.swatch_css ?? "").length > 0
                        anchors.centerIn: parent
                        width: 180 * panel.host.boardUnit
                        height: 96 * panel.host.boardUnit
                        radius: 12 * panel.host.boardUnit
                        color: panel.host.inspector?.swatch_css ?? Kit.Tokens.voidFill
                        border.width: Math.max(1, 2 * panel.host.boardUnit)
                        border.color: ThemeInk.corona
                    }
                }

                CardLine {
                    visible: panel.host.inspector !== null
                    width: parent.width
                    unit: panel.host.boardUnit
                    boardLine: true
                    text: panel.host.inspector?.title ?? ""
                    size: 20
                    weight: Font.Bold
                    color: ThemeInk.corona
                    elide: Text.ElideRight
                }

                CardLine {
                    visible: panel.host.inspector !== null
                    width: parent.width
                    unit: panel.host.boardUnit
                    wrapMode: Text.WordWrap
                    text: panel.host.inspector?.summary ?? ""
                    size: 14
                    color: Kit.Tokens.textStrong
                }

                Rectangle {
                    visible: panel.host.inspector !== null && (panel.host.inspector?.space ?? "").length > 0
                    width: parent.width
                    height: addrInfoCol.implicitHeight + 20 * panel.host.boardUnit
                    radius: 12 * panel.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: Math.max(1, 1 * panel.host.boardUnit)
                    border.color: ThemeInk.hairline

                    Column {
                        id: addrInfoCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 10 * panel.host.boardUnit
                        spacing: 6 * panel.host.boardUnit

                        RowLayout {
                            width: parent.width
                            CardLine { unit: panel.host.boardUnit; boardLine: true; text: panel.host.labels.spaceLabel ?? ""; size: 12; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: panel.host.boardUnit; boardLine: true; text: panel.host.inspector?.space ?? ""; size: 13; weight: Font.Bold; color: Kit.Tokens.textStrong }
                        }
                        RowLayout {
                            width: parent.width
                            CardLine { unit: panel.host.boardUnit; boardLine: true; text: panel.host.labels.addrLabel ?? ""; size: 12; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: panel.host.boardUnit; boardLine: true; text: panel.host.inspector?.addr_hex ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.corona }
                        }
                        RowLayout {
                            visible: (panel.host.inspector?.physical_text ?? "").length > 0
                            width: parent.width
                            CardLine { unit: panel.host.boardUnit; boardLine: true; text: panel.host.labels.physLabel ?? ""; size: 12; color: ThemeInk.muted }
                            Item { Layout.fillWidth: true }
                            CardLine { unit: panel.host.boardUnit; boardLine: true; text: panel.host.inspector?.physical_text ?? ""; size: 12; color: Kit.Tokens.text }
                        }
                    }
                }

                // Multi-type decode details table
                Column {
                    visible: panel.host.inspector !== null
                    width: parent.width
                    spacing: 6 * panel.host.boardUnit
                    Repeater {
                        model: panel.host.inspector?.details ?? []
                        delegate: Rectangle {
                            id: detRow
                            required property var modelData
                            width: inspCol.width
                            height: 30 * panel.host.boardUnit
                            radius: 8 * panel.host.boardUnit
                            color: Kit.Tokens.inputSurface
                            RowLayout {
                                anchors.fill: parent
                                anchors.margins: 8 * panel.host.boardUnit
                                CardLine { unit: panel.host.boardUnit; boardLine: true; text: detRow.modelData[0] ?? ""; size: 12; color: ThemeInk.muted }
                                Item { Layout.fillWidth: true }
                                Text {
                                    text: detRow.modelData[1] ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(12 * panel.host.boardUnit))
                                    elide: Text.ElideRight
                                }
                            }
                        }
                    }
                }

                // Inspector Action Pills (D-Pad selectable in Zone 2)
                Flow {
                    visible: panel.host.inspector !== null && (panel.host.inspector?.space ?? "").length > 0
                    width: parent.width
                    spacing: 8 * panel.host.boardUnit

                    DebugEclipseActionPill {
                        boardUnit: panel.host.boardUnit
                        text: panel.host.labels.jumpMemBtn ?? ""
                        focused: panel.host.focusZone === 2 && panel.host.debugModel.inspectorCursor === 0
                        onTriggered: panel.host.debugModel.triggerInspectorAction(0)
                    }
                    DebugEclipseActionPill {
                        boardUnit: panel.host.boardUnit
                        text: panel.host.labels.pokeBtn ?? ""
                        focused: panel.host.focusZone === 2 && panel.host.debugModel.inspectorCursor === 1
                        onTriggered: panel.host.debugModel.triggerInspectorAction(1)
                    }
                    DebugEclipseActionPill {
                        boardUnit: panel.host.boardUnit
                        text: panel.host.labels.freezeBtn ?? ""
                        focused: panel.host.focusZone === 2 && panel.host.debugModel.inspectorCursor === 2
                        onTriggered: panel.host.debugModel.triggerInspectorAction(2)
                    }
                    DebugEclipseActionPill {
                        boardUnit: panel.host.boardUnit
                        text: panel.host.labels.watchBtn ?? ""
                        focused: panel.host.focusZone === 2 && panel.host.debugModel.inspectorCursor === 3
                        onTriggered: panel.host.debugModel.triggerInspectorAction(3)
                    }
                    DebugEclipseActionPill {
                        boardUnit: panel.host.boardUnit
                        text: panel.host.labels.toggleBpBtn ?? ""
                        focused: panel.host.focusZone === 2 && panel.host.debugModel.inspectorCursor === 4
                        onTriggered: panel.host.debugModel.triggerInspectorAction(4)
                    }
                    DebugEclipseActionPill {
                        visible: (panel.host.inspector?.alt_space ?? "").length > 0
                        boardUnit: panel.host.boardUnit
                        text: panel.host.labels.tileJumpBtn ?? ""
                        onTriggered: panel.host.debugModel.jumpToObjectAltMemory()
                    }
                }
            }
        }

        // Mode 1: Live Watches Pane
        ListView {
            visible: panel.host.debugModel.inspectorMode === 1
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6 * panel.host.boardUnit
            model: panel.watchesModel
            delegate: Rectangle {
                id: inspWatchRow
                required property var item
                width: parent ? parent.width : 300
                height: 38 * panel.host.boardUnit
                radius: 8 * panel.host.boardUnit
                color: Kit.Tokens.inputSurface
                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 8 * panel.host.boardUnit
                    Text {
                        Layout.fillWidth: true
                        text: inspWatchRow.item.summary ?? ""
                        color: Kit.Tokens.textStrong
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(12 * panel.host.boardUnit))
                        elide: Text.ElideRight
                    }
                    DebugEclipseActionPill {
                        boardUnit: panel.host.boardUnit
                        text: panel.host.labels.removeBtn ?? ""
                        danger: true
                        pillHeight: 24 * panel.host.boardUnit
                        fontSize: 11
                        onTriggered: panel.host.debugModel.removeWatch(inspWatchRow.item.id ?? -1)
                    }
                }
            }
        }

        // Mode 2: Quick CLI Pane
        ColumnLayout {
            visible: panel.host.debugModel.inspectorMode === 2
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 10 * panel.host.boardUnit

            DebugEclipseActionPill {
                boardUnit: panel.host.boardUnit
                text: panel.host.labels.keyboardBtn ?? ""
                primary: true
                onTriggered: panel.host.debugModel.cliTyping = true
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 12 * panel.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1 * panel.host.boardUnit)
                border.color: ThemeInk.hairline
                clip: true

                Flickable {
                    anchors.fill: parent
                    anchors.margins: 10 * panel.host.boardUnit
                    contentHeight: qCliOutTxt.implicitHeight
                    clip: true
                    Text {
                        id: qCliOutTxt
                        width: parent.width
                        text: panel.host.debugModel.cliOutput
                        color: Kit.Tokens.text
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(12 * panel.host.boardUnit))
                        wrapMode: Text.WrapAnywhere
                    }
                }
            }
        }
    }
}
