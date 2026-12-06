pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Add / Edit cheat modal with docked EclipseKeyboard.
Item {
    id: overlay
    objectName: "cheatsEditorOverlay"
    required property var host

    readonly property bool editorOpen: overlay.host.editorOpen
    readonly property bool editorTyping: overlay.host.editorTyping
    onEditorOpenChanged: {
        if (overlay.editorOpen && overlay.editorTyping) cheatKeyboard.forceActiveFocus()
    }
    onEditorTypingChanged: {
        cheatTypist.setText(overlay.host.activeFieldText, overlay.host.activeFieldText.length)
        if (overlay.editorOpen && overlay.editorTyping) cheatKeyboard.forceActiveFocus()
    }

    visible: host.editorOpen
    anchors.fill: parent
    z: 15

    component EditorFieldBox: Item {
        id: fieldBox
        property string valueText: ""
        property string hintText: ""
        property int fieldIndex: 0
        property int actionCode: 12
        property string valueFamily: Kit.Tokens.faceText
        property int valueWeight: Font.Normal
        property color valueColor: overlay.host.inkColor

        width: parent.width
        height: 68 * overlay.host.unit

        Kit.FocusRing {
            anchors.fill: parent
            visible: overlay.host.editorField === fieldBox.fieldIndex && !overlay.host.editorTyping
            radius: 16 * overlay.host.unit
            gap: 3 * overlay.host.unit
            thickness: 2.5 * overlay.host.unit
            glowColor: Kit.Tokens.glowColor
            glowBlur: 28 * overlay.host.unit
            glowSpread: 5 * overlay.host.unit
            pixelScale: overlay.host.pixelScale
        }
        Rectangle {
            anchors.fill: parent
            radius: 16 * overlay.host.unit
            color: overlay.host.raisedColor
            border.width: 1.5 * overlay.host.unit
            border.color: overlay.host.editorField === fieldBox.fieldIndex ? overlay.host.coronaColor : overlay.host.hairlineColor
            CardLine {
                x: 20 * overlay.host.unit
                y: (parent.height - height) / 2
                width: parent.width - 40 * overlay.host.unit
                unit: overlay.host.unit
                boardLine: true
                text: fieldBox.valueText.length > 0 ? fieldBox.valueText : fieldBox.hintText
                family: fieldBox.valueFamily
                size: 22
                weight: fieldBox.valueWeight
                color: fieldBox.valueText.length > 0 ? fieldBox.valueColor : overlay.host.dimColor
                elide: Text.ElideRight
            }
        }
        MouseArea {
            anchors.fill: parent
            onClicked: overlay.host.tool.eclipseActCode(fieldBox.actionCode, "")
        }
    }

    Kit.KeyboardModel {
        id: cheatTypist
        onTextChanged: overlay.host.tool.eclipseSetField(overlay.host.editorField, cheatTypist.text)
        onClosed: overlay.host.tool.eclipseActCode(11, "")
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.alpha(overlay.host.groundColor, 0.88)
        MouseArea { anchors.fill: parent }
    }

    Rectangle {
        id: editorModalCard
        objectName: "cheatsEditorCard"
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(48 * overlay.host.unit, (parent.height - 96 * overlay.host.unit - height) / 2)
        width: 1510 * overlay.host.unit
        height: editorFormCol.implicitHeight + 64 * overlay.host.unit
        radius: 24 * overlay.host.unit
        color: overlay.host.cardColor
        border.width: 1 * overlay.host.unit
        border.color: overlay.host.outlineColor

        Column {
            id: editorFormCol
            x: 32 * overlay.host.unit
            y: 32 * overlay.host.unit
            width: parent.width - 64 * overlay.host.unit
            spacing: 20 * overlay.host.unit

            CardLine {
                objectName: "cheatEditorTitle"
                unit: overlay.host.unit
                boardLine: true
                text: overlay.host.view?.editorTitle ?? ""
                size: 36
                weight: Font.DemiBold
                color: overlay.host.inkColor
            }

            CardLine {
                unit: overlay.host.unit
                boardLine: true
                text: overlay.host.view?.editorSubtitle ?? ""
                size: 20
                color: overlay.host.mutedColor
            }

            Row {
                width: parent.width
                spacing: 20 * overlay.host.unit

                Column {
                    width: (parent.width - 20 * overlay.host.unit) / 2
                    spacing: 8 * overlay.host.unit
                    CardLine {
                        unit: overlay.host.unit
                        boardLine: true
                        text: overlay.host.view?.editorDescLabel ?? ""
                        size: 15
                        weight: Font.DemiBold
                        color: overlay.host.roseColor
                    }
                    EditorFieldBox {
                        objectName: "cheatEditorDesc"
                        valueText: overlay.host.view?.editorDesc ?? ""
                        hintText: overlay.host.view?.editorDescHint ?? ""
                        fieldIndex: 0
                        actionCode: 12
                    }
                }

                Column {
                    width: (parent.width - 20 * overlay.host.unit) / 2
                    spacing: 8 * overlay.host.unit
                    CardLine {
                        unit: overlay.host.unit
                        boardLine: true
                        text: overlay.host.view?.editorCodeLabel ?? ""
                        size: 15
                        weight: Font.DemiBold
                        color: overlay.host.roseColor
                    }
                    EditorFieldBox {
                        objectName: "cheatEditorCode"
                        valueText: overlay.host.view?.editorCode ?? ""
                        hintText: overlay.host.view?.editorCodeHint ?? ""
                        fieldIndex: 1
                        actionCode: 13
                        valueFamily: Kit.Tokens.faceCode
                        valueWeight: Font.Bold
                        valueColor: overlay.host.coronaColor
                    }
                }
            }

            CardLine {
                objectName: "cheatEditorError"
                visible: (overlay.host.view?.editorError ?? "").length > 0
                width: parent.width
                unit: overlay.host.unit
                boardLine: true
                text: overlay.host.view?.editorError ?? ""
                size: 17
                weight: Font.DemiBold
                color: Kit.Tokens.error
            }

            Row {
                spacing: 16 * overlay.host.unit

                CheatsEclipsePillButton {
                    id: editorSaveBtn
                    objectName: "cheatEditorSave"
                    host: overlay.host
                    pillHeight: 54 * overlay.host.unit
                    horizontalPadding: 48 * overlay.host.unit
                    focused: overlay.host.editorField === 2
                    fillColor: editorSaveBtn.focused ? overlay.host.coronaColor : overlay.host.raisedColor
                    borderWidth: editorSaveBtn.focused ? 0 : 1.5 * overlay.host.unit
                    borderColor: overlay.host.outlineColor
                    label: overlay.host.view?.editorSaveLabel ?? ""
                    textSize: 18
                    textColor: editorSaveBtn.focused ? overlay.host.overAccentColor : overlay.host.inkColor
                    pointerCursor: false
                    onActivated: overlay.host.tool.eclipseActCode(8, "")
                }

                CheatsEclipsePillButton {
                    id: editorCancelBtn
                    objectName: "cheatEditorCancel"
                    host: overlay.host
                    pillHeight: 54 * overlay.host.unit
                    horizontalPadding: 48 * overlay.host.unit
                    focused: overlay.host.editorField === 3
                    borderWidth: 1.5 * overlay.host.unit
                    label: overlay.host.view?.editorCancelLabel ?? ""
                    textSize: 18
                    pointerCursor: false
                    onActivated: overlay.host.tool.eclipseActCode(9, "")
                }
            }

            EclipseKeyboard {
                id: cheatKeyboard
                visible: overlay.host.editorTyping
                unit: overlay.host.unit
                pixelScale: overlay.host.pixelScale
                typist: cheatTypist
                focus: overlay.host.editorOpen && overlay.host.editorTyping
                activeFocusOnKeys: overlay.host.editorOpen && overlay.host.editorTyping
                eraseIcon: overlay.host.view?.eraseIcon ?? ""
            }
        }
    }
}
