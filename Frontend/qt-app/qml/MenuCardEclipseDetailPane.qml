pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Adaptive modal detail card displaying core/planet summary, metadata lines, status, or custom slot content.
Rectangle {
    id: detailCard
    objectName: "AdaptiveCardPane"
    required property var host

    readonly property alias paneSlot: paneArea
    readonly property real detailImplicitHeight: detailColumn.implicitHeight

    radius: 14 * detailCard.host.unit
    color: Kit.Tokens.inputSurface
    border.width: 1 * detailCard.host.unit
    border.color: ThemeInk.hairline
    clip: true

    Column {
        id: detailColumn
        objectName: "AdaptiveDetail"
        visible: !detailCard.host.paneDrawn
        x: 16 * detailCard.host.unit
        y: 12 * detailCard.host.unit
        width: detailCard.width - 32 * detailCard.host.unit
        spacing: 8 * detailCard.host.unit

        Item {
            id: coreRow
            objectName: "paneCoreRow"
            visible: detailCard.host.paneCore.length > 0
            width: parent.width
            height: 22 * detailCard.host.unit
            CardPlanet {
                objectName: "panePlanet"
                unit: detailCard.host.unit
                planet: detailCard.host.panePlanet
                side: 18
                glowBlur: 8
                glowSpread: 2
                glowAlpha: 0.55
                pixelScale: detailCard.host.pixelScale
                x: 0
                y: (coreRow.height - height) / 2
            }
            CardLine {
                objectName: "paneCoreName"
                unit: detailCard.host.unit
                boardLine: true
                x: 28 * detailCard.host.unit
                y: (coreRow.height - height) / 2
                text: detailCard.host.paneCore
                color: ThemeInk.body
                size: 16
                weight: Font.DemiBold
            }
        }

        Repeater {
            model: detailCard.host.paneLines
            Column {
                id: said
                required property int index
                required property string modelData
                width: detailColumn.width
                spacing: 4 * detailCard.host.unit
                CardLine {
                    objectName: "paneLead." + said.index
                    unit: detailCard.host.unit
                    boardLine: true
                    width: parent.width
                    visible: said.modelData.length > 0
                    text: said.modelData
                    color: Kit.Tokens.textStrong
                    size: 16
                    weight: Font.Normal
                    wrapMode: Text.WordWrap
                }
                CardLine {
                    objectName: "paneMuted." + said.index
                    unit: detailCard.host.unit
                    boardLine: true
                    width: parent.width
                    visible: text.length > 0
                    text: detailCard.host.paneMuted?.[said.index] ?? ""
                    color: Kit.Tokens.muted
                    size: 14
                    weight: Font.Normal
                    wrapMode: Text.WordWrap
                }
            }
        }

        CardLine {
            objectName: "paneStatus"
            visible: detailCard.host.paneStatus.length > 0
            unit: detailCard.host.unit
            boardLine: true
            width: parent.width
            text: detailCard.host.paneStatus
            color: detailCard.host.paneStatusOk ? Kit.Tokens.success : ThemeInk.rose
            size: 15
            weight: Font.DemiBold
            wrapMode: Text.WordWrap
        }
    }

    Item {
        id: paneArea
        anchors.fill: parent
    }
}
