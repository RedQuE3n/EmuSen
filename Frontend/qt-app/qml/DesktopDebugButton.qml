pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Shared clickable button, toggle, or chip for the Desktop Debug Workbench.
Rectangle {
    id: btn
    required property real px
    property string text: ""
    property color fillColor: ThemeInk.surfaceRaised
    property color borderColor: ThemeInk.hairline
    property int borderWidth: 1
    property color textColor: ThemeInk.textStrong
    property string fontFamily: Kit.Tokens.faceInterface
    property int fontMinPx: 10
    property int fontScalePx: 11
    property int fontWeight: Kit.Tokens.weightSentence
    property int padX: 12
    property int btnHeight: 28
    property int cornerRadius: 6
    signal activated()

    implicitWidth: btnLabel.implicitWidth + Math.round(btn.padX * btn.px)
    implicitHeight: Math.round(btn.btnHeight * btn.px)
    radius: Math.round(btn.cornerRadius * btn.px)
    color: btn.fillColor
    border.width: btn.borderWidth
    border.color: btn.borderColor

    Text {
        id: btnLabel
        anchors.centerIn: parent
        text: btn.text
        color: btn.textColor
        font.family: btn.fontFamily
        font.pixelSize: Math.max(btn.fontMinPx, Math.round(btn.fontScalePx * btn.px))
        font.weight: btn.fontWeight
    }

    TapHandler {
        onTapped: btn.activated()
    }
}
