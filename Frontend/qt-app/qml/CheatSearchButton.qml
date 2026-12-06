pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Walkable pill or box button shared across CheatSearchEclipse panes.
Kit.Walkable {
    id: btn
    required property real boardUnit
    property string text: ""
    property bool active: false
    property bool primary: false
    property bool toggleTone: false
    property bool monoFont: false
    property real boxRadius: 8 * btn.boardUnit
    property real boxOpacity: 1.0
    property color fillColor: (btn.primary || btn.active) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
    property real borderWidth: (btn.activeFocus ? 2 : (btn.primary ? 0 : 1)) * btn.boardUnit
    property color focusBorderColor: (btn.primary || btn.toggleTone) ? Kit.Tokens.textStrong : Kit.Tokens.accent
    property color idleBorderColor: ThemeInk.hairline
    property color borderColor: btn.activeFocus ? btn.focusBorderColor : btn.idleBorderColor
    property color textColor: (btn.primary || btn.active) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
    property real textSize: 14
    property int textWeight: btn.primary ? Font.Bold : Font.DemiBold

    Rectangle {
        anchors.fill: parent
        radius: btn.boxRadius
        opacity: btn.boxOpacity
        color: btn.fillColor
        border.width: btn.borderWidth
        border.color: btn.borderColor

        CardLine {
            unit: btn.boardUnit
            boardLine: true
            anchors.centerIn: parent
            text: btn.text
            color: btn.textColor
            family: btn.monoFont ? Kit.Tokens.faceCode : Kit.Tokens.faceText
            size: btn.textSize
            weight: btn.textWeight
        }
    }
}
