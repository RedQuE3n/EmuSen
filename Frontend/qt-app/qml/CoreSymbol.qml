pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Core family symbol placed after a core's name, coloured from kit-core's single owner.
Item {
    id: root
    required property string name
    property bool libretro: false
    property real side: 12
    property real unit: 1
    property color fallbackInk: Kit.Tokens.text
    property color cut: Kit.Tokens.surfaceRaised
    readonly property string resolvedMark: Kit.PlanetMarks.ofCore(root.name, root.libretro)
    readonly property string inkHex: Kit.PlanetMarks.colorOf(root.name, root.libretro)
    visible: root.resolvedMark.length > 0
    width: root.visible ? root.side * root.unit : 0
    height: root.side * root.unit
    implicitWidth: root.width
    implicitHeight: root.height
    Kit.PlanetMark {
        anchors.fill: parent
        mark: root.resolvedMark
        ink: root.inkHex.length > 0 ? root.inkHex : root.fallbackInk
        cut: root.cut
    }
}
