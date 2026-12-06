pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Pause drawer 2-column save-state slot grid view.
GridView {
    id: slotGrid
    objectName: "pauseSlotGrid"
    required property var host

    clip: true
    cellWidth: Math.floor(width / 2)
    cellHeight: 152 * slotGrid.host.unit
    model: slotGrid.host.drawerLabels?.slotsGrid ?? []
    keyNavigationEnabled: true
    keyNavigationWraps: false
    highlightMoveDuration: Kit.Tokens.instant
    onCurrentIndexChanged: if (slotGrid.host.isSlotGridPage && slotGrid.activeFocus && slotGrid.currentIndex !== slotGrid.host.current) slotGrid.host.focused(slotGrid.currentIndex)

    delegate: Kit.Walkable {
        id: sCard
        required property int index
        required property var modelData
        objectName: "pauseSlotCard." + (sCard.index + 1)
        controller: slotGrid.host.controller
        width: slotGrid.cellWidth - 10 * slotGrid.host.unit
        height: slotGrid.cellHeight - 10 * slotGrid.host.unit
        focus: GridView.isCurrentItem
        readonly property bool active: GridView.isCurrentItem
        onActivated: slotGrid.host.chosen(sCard.index)
        onActiveFocusChanged: if (activeFocus) slotGrid.currentIndex = sCard.index
        Rectangle {
            anchors.fill: parent
            radius: 14 * slotGrid.host.unit
            opacity: (sCard.modelData.disabled ?? false) ? 0.52 : 1.0
            color: sCard.active ? Qt.alpha(Kit.Tokens.accent, 0.16) : Kit.Tokens.inputSurface
            border.width: (sCard.active ? 2 : 1) * slotGrid.host.unit
            border.color: sCard.active ? Kit.Tokens.accent : ThemeInk.hairline
            Column {
                anchors.fill: parent
                anchors.margins: 8 * slotGrid.host.unit
                spacing: 6 * slotGrid.host.unit
                Rectangle {
                    width: parent.width
                    height: 92 * slotGrid.host.unit
                    radius: 8 * slotGrid.host.unit
                    color: Kit.Tokens.surface
                    border.width: (sCard.modelData.exists ? 0 : 1) * slotGrid.host.unit
                    border.color: ThemeInk.hairline
                    clip: true
                    Image {
                        anchors.fill: parent
                        visible: (sCard.modelData.exists ?? false) && (sCard.modelData.picture ?? "").length > 0
                        source: sCard.modelData.picture ?? ""
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                    }
                    CardLine {
                        visible: !(sCard.modelData.exists ?? false) || (sCard.modelData.picture ?? "").length === 0
                        unit: slotGrid.host.unit
                        boardLine: true
                        anchors.centerIn: parent
                        text: sCard.modelData.emptyText ?? ""
                        color: Kit.Tokens.muted
                        size: 13
                    }
                }
                Item {
                    width: parent.width
                    height: 22 * slotGrid.host.unit
                    CardLine {
                        unit: slotGrid.host.unit
                        boardLine: true
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        text: sCard.modelData.label ?? ""
                        color: sCard.active ? Kit.Tokens.accent : Kit.Tokens.textStrong
                        size: 14
                        weight: Font.DemiBold
                    }
                    CardLine {
                        unit: slotGrid.host.unit
                        boardLine: true
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        text: sCard.modelData.when ?? ""
                        color: Kit.Tokens.muted
                        size: 12
                        elide: Text.ElideRight
                    }
                }
            }
        }
    }
}
