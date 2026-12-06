pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Create / Rename collection keyboard overlay for CollectionsEclipse.
FocusScope {
    id: typingOverlay
    required property var host
    required property var collectionsModel
    required property var nameTypist

    readonly property alias keyboard: collectionKeyboard

    Rectangle {
        anchors.fill: parent
        color: ThemeInk.glassStrong
        MouseArea { anchors.fill: parent }
    }

    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 120 * typingOverlay.host.boardUnit
        width: 1446 * typingOverlay.host.boardUnit
        spacing: 24 * typingOverlay.host.boardUnit

        CardLine {
            objectName: "collectionTypingTitle"
            unit: typingOverlay.host.boardUnit
            boardLine: true
            text: typingOverlay.collectionsModel.typingTitle
            size: 40
            weight: Font.DemiBold
            color: Kit.Tokens.text
        }

        CardLine {
            unit: typingOverlay.host.boardUnit
            boardLine: true
            text: typingOverlay.collectionsModel.typingPrompt
            size: 22
            weight: Font.Normal
            color: Kit.Tokens.muted
        }

        Item {
            width: parent.width
            height: 104 * typingOverlay.host.boardUnit

            Kit.FocusRing {
                anchors.fill: parent
                radius: 52 * typingOverlay.host.boardUnit
                gap: 3 * typingOverlay.host.boardUnit
                thickness: 3 * typingOverlay.host.boardUnit
                glowColor: ThemeInk.glowRing
                glowBlur: 46 * typingOverlay.host.boardUnit
                glowSpread: 8 * typingOverlay.host.boardUnit
                pixelScale: typingOverlay.host.unit
            }

            Rectangle {
                anchors.fill: parent
                radius: 52 * typingOverlay.host.boardUnit
                color: Kit.Tokens.inputSurface
            }

            CardLine {
                objectName: "collectionTyped"
                x: 36 * typingOverlay.host.boardUnit
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 72 * typingOverlay.host.boardUnit
                unit: typingOverlay.host.boardUnit
                boardLine: true
                text: typingOverlay.nameTypist.text
                size: 40
                weight: Font.DemiBold
                color: Kit.Tokens.text
                elide: Text.ElideRight
            }
        }

        EclipseKeyboard {
            id: collectionKeyboard
            unit: typingOverlay.host.boardUnit
            pixelScale: typingOverlay.host.unit
            typist: typingOverlay.nameTypist
            focus: typingOverlay.collectionsModel.typingOpen
            activeFocusOnKeys: typingOverlay.collectionsModel.typingOpen && !typingOverlay.host.splashShown
            eraseIcon: typingOverlay.host.view.eraseIcon ?? ""
            keyPrefix: typingOverlay.host.view.keyPrefix ?? ""
            keyRingPrefix: typingOverlay.host.view.keyRingPrefix ?? ""
            keyBgPrefix: typingOverlay.host.view.keyBgPrefix ?? ""
            keyTextPrefix: typingOverlay.host.view.keyTextPrefix ?? ""
        }
    }
}
