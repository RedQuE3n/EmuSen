pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Modal 4x4 hex keypad plus action row for handheld-friendly address, poke, and breakpoint entry.
FocusScope {
    id: root
    objectName: "debugEclipseHexPad"
    required property DebugWorkbenchModel debugModel
    required property real unit
    property real pixelScale: 1

    visible: root.debugModel.hexPadOpen
    Keys.onPressed: (event) => event.accepted = root.debugModel.handleKey(event.key, event.modifiers)

    EclipseListModel {
        id: keysModel
        rows: root.debugModel.hexPadKeysJson
    }

    Rectangle {
        anchors.fill: parent
        color: ThemeInk.scrimDialog
        TapHandler {
            onTapped: root.debugModel.closeHexPad(false)
        }
    }

    Rectangle {
        id: card
        objectName: "debugHexPadCard"
        anchors.centerIn: parent
        width: 540 * root.unit
        height: 556 * root.unit
        radius: 24 * root.unit
        color: Kit.Tokens.surface
        border.width: Math.max(1, 1.5 * root.unit)
        border.color: ThemeInk.coronaSoft

        Column {
            anchors.fill: parent
            anchors.margins: 24 * root.unit
            spacing: 16 * root.unit

            CardLine {
                objectName: "debugHexPadTitle"
                width: parent.width
                unit: root.unit
                boardLine: true
                text: root.debugModel.hexPadTitle
                size: 22
                weight: Font.Bold
                color: Kit.Tokens.textStrong
                elide: Text.ElideRight
            }

            Rectangle {
                width: parent.width
                height: 62 * root.unit
                radius: 14 * root.unit
                color: Kit.Tokens.inputSurface
                border.width: Math.max(1, 1.5 * root.unit)
                border.color: ThemeInk.coronaSoft

                CardLine {
                    objectName: "debugHexPadValue"
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.margins: 18 * root.unit
                    unit: root.unit
                    boardLine: true
                    text: root.debugModel.hexPadValue
                    size: 28
                    weight: Font.Bold
                    color: ThemeInk.corona
                    elide: Text.ElideLeft
                }
            }

            Grid {
                width: parent.width
                columns: 4
                spacing: 12 * root.unit

                Repeater {
                    model: keysModel
                    delegate: Item {
                        id: keyCell
                        required property int index
                        required property var item
                        readonly property bool focusedKey: root.debugModel.hexPadCursor === keyCell.index
                        readonly property bool isApply: keyCell.index === 19
                        readonly property bool isCancel: keyCell.index === 18
                        objectName: "debugHexPadKey." + keyCell.index
                        width: (card.width - 48 * root.unit - 36 * root.unit) / 4
                        height: 68 * root.unit

                        Kit.FocusRing {
                            visible: keyCell.focusedKey
                            anchors.fill: parent
                            radius: 14 * root.unit
                            gap: 2 * root.unit
                            thickness: 2.5 * root.unit
                            glowColor: ThemeInk.glowMid
                            glowBlur: 20 * root.unit
                            glowSpread: 4 * root.unit
                            pixelScale: root.pixelScale
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 14 * root.unit
                            color: keyCell.focusedKey ? Kit.Tokens.accent
                                : (keyCell.isApply ? ThemeInk.successFill
                                : (keyCell.isCancel ? ThemeInk.errorFill : Kit.Tokens.surfaceRaised))
                            border.width: keyCell.focusedKey ? 0 : Math.max(1, 1 * root.unit)
                            border.color: keyCell.isApply ? ThemeInk.success : (keyCell.isCancel ? ThemeInk.error : ThemeInk.hairline)

                            CardLine {
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: keyCell.item.label ?? ""
                                size: keyCell.index < 16 ? 24 : 18
                                weight: Font.Bold
                                color: keyCell.focusedKey ? Kit.Tokens.overAccent
                                    : (keyCell.isApply ? ThemeInk.success
                                    : (keyCell.isCancel ? ThemeInk.error : Kit.Tokens.textStrong))
                            }
                        }

                        TapHandler {
                            onTapped: root.debugModel.hexPadPress(keyCell.index)
                        }
                    }
                }
            }
        }
    }
}
