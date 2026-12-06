pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Focusable pill action button shared across CheatsEclipse panes and modals.
Rectangle {
    id: pillBtn
    required property var host
    property string label: ""
    property bool coronaTone: false
    property bool dangerTone: false
    property bool focused: false
    property bool actionEnabled: true
    property bool dimWhenDisabled: false
    property real pillHeight: 42 * host.unit
    property real pillRadius: pillHeight / 2
    property real horizontalPadding: 28 * host.unit
    property real minPillWidth: 0
    property real fixedWidth: -1
    property color fillColor: pillBtn.dangerTone
        ? (pillBtn.actionEnabled ? Qt.alpha(Kit.Tokens.error, 0.14) : pillBtn.host.raisedColor)
        : (pillBtn.coronaTone ? Qt.alpha(pillBtn.host.coronaColor, 0.14) : pillBtn.host.raisedColor)
    property color borderColor: pillBtn.focused
        ? pillBtn.host.coronaColor
        : (pillBtn.dangerTone
            ? (pillBtn.actionEnabled ? Qt.alpha(Kit.Tokens.error, 0.45) : pillBtn.host.hairlineColor)
            : (pillBtn.coronaTone ? Qt.alpha(pillBtn.host.coronaColor, 0.55) : pillBtn.host.outlineColor))
    property real borderWidth: pillBtn.focused ? 2 * pillBtn.host.unit : (pillBtn.coronaTone ? 1.5 * pillBtn.host.unit : 1 * pillBtn.host.unit)
    property color textColor: pillBtn.dangerTone
        ? (pillBtn.actionEnabled ? Kit.Tokens.error : pillBtn.host.dimColor)
        : (pillBtn.coronaTone ? pillBtn.host.coronaColor : pillBtn.host.inkColor)
    property real textSize: 14
    property int textWeight: Font.DemiBold
    property bool elideLabel: false
    property real labelInset: 16 * host.unit
    property real ringGap: 3 * host.unit
    property real ringThickness: 2 * host.unit
    property real ringBlur: 24 * host.unit
    property real ringSpread: 4 * host.unit
    property bool pointerCursor: true
    signal activated()

    width: pillBtn.fixedWidth >= 0 ? pillBtn.fixedWidth : Math.max(pillBtn.minPillWidth, labelLine.implicitWidth + pillBtn.horizontalPadding)
    height: pillBtn.pillHeight
    radius: pillBtn.pillRadius
    color: pillBtn.fillColor
    border.width: pillBtn.borderWidth
    border.color: pillBtn.borderColor
    opacity: pillBtn.actionEnabled || !pillBtn.dimWhenDisabled ? 1.0 : 0.45

    Kit.FocusRing {
        anchors.fill: parent
        visible: pillBtn.focused
        radius: pillBtn.pillRadius
        gap: pillBtn.ringGap
        thickness: pillBtn.ringThickness
        glowColor: Kit.Tokens.glowColor
        glowBlur: pillBtn.ringBlur
        glowSpread: pillBtn.ringSpread
        pixelScale: pillBtn.host.pixelScale
    }

    CardLine {
        id: labelLine
        anchors.centerIn: parent
        width: pillBtn.elideLabel ? (pillBtn.width - pillBtn.labelInset) : labelLine.implicitWidth
        horizontalAlignment: pillBtn.elideLabel ? Text.AlignHCenter : Text.AlignLeft
        unit: pillBtn.host.unit
        boardLine: true
        text: pillBtn.label
        size: pillBtn.textSize
        weight: pillBtn.textWeight
        color: pillBtn.textColor
        elide: pillBtn.elideLabel ? Text.ElideRight : Text.ElideNone
    }

    MouseArea {
        anchors.fill: parent
        enabled: pillBtn.actionEnabled
        cursorShape: pillBtn.pointerCursor ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: pillBtn.activated()
    }
}
