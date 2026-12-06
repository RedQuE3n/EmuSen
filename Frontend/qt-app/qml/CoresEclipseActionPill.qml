pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Styled pill action button shared across CoresEclipse header, core cards, and inspector.
Rectangle {
    id: btn
    required property real unit
    required property string label
    property bool primary: false
    property bool danger: false
    signal triggered()

    height: 36 * btn.unit
    width: btnText.implicitWidth + 24 * btn.unit
    radius: 18 * btn.unit
    color: btn.primary ? Kit.Tokens.accent : (btn.danger ? ThemeInk.errorFill : Kit.Tokens.inputSurface)
    border.width: btn.primary ? 0 : 1 * btn.unit
    border.color: btn.danger ? Kit.Tokens.error : ThemeInk.pillBorder

    CardLine {
        id: btnText
        anchors.centerIn: parent
        unit: btn.unit
        boardLine: true
        text: btn.label
        size: 14
        weight: Font.DemiBold
        color: btn.primary ? Kit.Tokens.overAccent : (btn.danger ? Kit.Tokens.error : Kit.Tokens.textStrong)
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: btn.triggered()
    }
}
