pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import EmuSen.Kit as Kit
import EmuSen.App

// Shared single-line monospace text input box for Desktop Debug Workbench panels.
Rectangle {
    id: box
    required property real px
    property string placeholder: ""
    property alias text: field.text
    property bool highlightFocus: false
    property int boxHeight: 28
    property int cornerRadius: 6
    property int padLeft: 8
    signal submitted(string value)

    implicitHeight: Math.round(box.boxHeight * box.px)
    radius: Math.round(box.cornerRadius * box.px)
    color: ThemeInk.inputSurface
    border.width: 1
    border.color: (box.highlightFocus && field.activeFocus) ? ThemeInk.corona : ThemeInk.hairline

    TextField {
        id: field
        anchors.fill: parent
        leftPadding: Math.round(box.padLeft * box.px)
        color: ThemeInk.textStrong
        placeholderTextColor: ThemeInk.dim
        placeholderText: box.placeholder
        font.family: Kit.Tokens.faceCode
        font.pixelSize: Math.max(10, Math.round(11 * box.px))
        background: Item {}
        onAccepted: box.submitted(field.text)
    }
}
