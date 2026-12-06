pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.App

// Pause drawer controller silhouette and button layout diagram card.
Rectangle {
    id: ctrlOverlayCard
    objectName: "pauseControllerOverlay"
    required property var host

    radius: 14 * ctrlOverlayCard.host.unit
    color: Kit.Tokens.inputSurface
    border.width: 1 * ctrlOverlayCard.host.unit
    border.color: ThemeInk.hairline

    CardLine {
        unit: ctrlOverlayCard.host.unit
        boardLine: true
        x: 14 * ctrlOverlayCard.host.unit
        y: 12 * ctrlOverlayCard.host.unit
        text: ctrlOverlayCard.host.drawerLabels?.ctrlOverlayTitle ?? ""
        color: Kit.Tokens.muted
        size: 12
        weight: Font.Bold
        spacing: 1.1
    }

    Item {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 42 * ctrlOverlayCard.host.unit
        width: 320 * ctrlOverlayCard.host.unit
        height: 168 * ctrlOverlayCard.host.unit

        Shape {
            width: 320
            height: 168
            scale: ctrlOverlayCard.host.unit
            transformOrigin: Item.TopLeft
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: Qt.alpha(Kit.Tokens.surface, 0.55)
                strokeColor: ThemeInk.hairline
                strokeWidth: 1.6
                PathSvg { path: ctrlOverlayCard.host.drawerLabels?.ctrlSilhouettePath ?? "" }
            }
        }

        Rectangle {
            x: 64 * ctrlOverlayCard.host.unit
            y: 66 * ctrlOverlayCard.host.unit
            width: 42 * ctrlOverlayCard.host.unit
            height: 14 * ctrlOverlayCard.host.unit
            radius: 4 * ctrlOverlayCard.host.unit
            color: Qt.alpha(Kit.Tokens.textStrong, 0.22)
            border.width: 1 * ctrlOverlayCard.host.unit
            border.color: ThemeInk.hairline
        }

        Rectangle {
            x: 78 * ctrlOverlayCard.host.unit
            y: 52 * ctrlOverlayCard.host.unit
            width: 14 * ctrlOverlayCard.host.unit
            height: 42 * ctrlOverlayCard.host.unit
            radius: 4 * ctrlOverlayCard.host.unit
            color: Qt.alpha(Kit.Tokens.textStrong, 0.22)
            border.width: 1 * ctrlOverlayCard.host.unit
            border.color: ThemeInk.hairline
        }

        Repeater {
            model: ctrlOverlayCard.host.drawerLabels?.ctrlButtons ?? []
            Rectangle {
                id: ctrlBtn
                required property var modelData
                x: (ctrlBtn.modelData.x ?? 0) * ctrlOverlayCard.host.unit
                y: (ctrlBtn.modelData.y ?? 0) * ctrlOverlayCard.host.unit
                width: 22 * ctrlOverlayCard.host.unit
                height: 22 * ctrlOverlayCard.host.unit
                radius: 11 * ctrlOverlayCard.host.unit
                color: Kit.Tokens.surface
                border.width: 1 * ctrlOverlayCard.host.unit
                border.color: Qt.alpha(Kit.Tokens.accent, 0.5)
                CardLine {
                    unit: ctrlOverlayCard.host.unit
                    boardLine: true
                    anchors.centerIn: parent
                    text: ctrlBtn.modelData.lbl ?? ""
                    color: Kit.Tokens.textStrong
                    size: 10
                    weight: Font.DemiBold
                }
            }
        }
    }
}
