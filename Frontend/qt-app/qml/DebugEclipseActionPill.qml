pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Compact pill button shared across Big Picture debug stages and inspector.
Rectangle {
    id: pill
    required property real boardUnit
    required property string text
    property bool primary: false
    property bool active: false
    property bool focused: false
    property bool danger: false
    property real pillHeight: 34 * pill.boardUnit
    property int fontSize: 14
    signal triggered()
    height: pill.pillHeight
    width: pillTxt.width + 22 * pill.boardUnit
    radius: pill.pillHeight / 2
    color: pill.focused ? Kit.Tokens.accent
        : (pill.primary ? Kit.Tokens.accent
        : (pill.active ? Qt.alpha(ThemeInk.corona, 0.20)
        : (pill.danger
            ? Qt.rgba(Kit.Tokens.surface.r * 0.78 + ThemeInk.error.r * 0.22,
                      Kit.Tokens.surface.g * 0.78 + ThemeInk.error.g * 0.22,
                      Kit.Tokens.surface.b * 0.78 + ThemeInk.error.b * 0.22, 1.0)
            : Kit.Tokens.inputSurface)))
    border.width: (pill.focused || pill.primary) ? 0 : Math.max(1, 1 * pill.boardUnit)
    border.color: pill.danger ? ThemeInk.error : (pill.active ? ThemeInk.corona : ThemeInk.hairline)

    CardLine {
        id: pillTxt
        anchors.centerIn: parent
        unit: pill.boardUnit
        boardLine: true
        text: pill.text
        size: pill.fontSize
        weight: (pill.focused || pill.primary || pill.active) ? Font.Bold : Font.DemiBold
        color: (pill.focused || pill.primary) ? Kit.Tokens.overAccent
            : (pill.danger ? ThemeInk.error
            : (pill.active ? ThemeInk.corona : Kit.Tokens.textStrong))
    }
    TapHandler {
        onTapped: pill.triggered()
    }
}
