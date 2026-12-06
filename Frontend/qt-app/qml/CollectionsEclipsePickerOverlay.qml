pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.App

// Multi-game Edit Games picker modal overlay for custom collections.
FocusScope {
    id: pickerOverlay
    objectName: "collectionEditGamesOverlay"
    required property var host
    required property var collectionsModel
    required property var pickerModel

    Keys.onEscapePressed: pickerOverlay.collectionsModel.finishPicker(false)

    Rectangle {
        anchors.fill: parent
        color: ThemeInk.glassStrong
        MouseArea {
            anchors.fill: parent
            onClicked: pickerOverlay.collectionsModel.finishPicker(false)
        }
    }

    Rectangle {
        anchors.centerIn: parent
        width: Math.min(pickerOverlay.host.stageWidth - 80 * pickerOverlay.host.boardUnit, 960 * pickerOverlay.host.boardUnit)
        height: pickerOverlay.host.height - 220 * pickerOverlay.host.boardUnit
        radius: 26 * pickerOverlay.host.boardUnit
        color: Kit.Tokens.surface
        border.width: 1.5 * pickerOverlay.host.boardUnit
        border.color: ThemeInk.coronaSoft

        MouseArea { anchors.fill: parent }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 28 * pickerOverlay.host.boardUnit
            spacing: 16 * pickerOverlay.host.boardUnit

            RowLayout {
                Layout.fillWidth: true
                CardLine {
                    objectName: "pickerModalTitle"
                    Layout.fillWidth: true
                    unit: pickerOverlay.host.boardUnit
                    boardLine: true
                    text: pickerOverlay.collectionsModel.pickerTitle
                    size: 28
                    weight: Font.Bold
                    color: Kit.Tokens.text
                }
                CardLine {
                    objectName: "pickerSelectedBadge"
                    unit: pickerOverlay.host.boardUnit
                    boardLine: true
                    text: pickerOverlay.collectionsModel.pickerSelectedCount + (pickerOverlay.host.view.selectedSuffix ?? "")
                    size: 16
                    family: Kit.Tokens.faceCode
                    color: Kit.Tokens.coronaColor
                }
            }

            ListView {
                objectName: "pickerGamesList"
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 8 * pickerOverlay.host.boardUnit
                model: pickerOverlay.pickerModel
                delegate: Rectangle {
                    id: pickRow
                    required property int index
                    required property var model
                    readonly property var itemData: pickRow.model.item
                    readonly property bool checked: pickRow.itemData.selected === true
                    objectName: pickRow.itemData.objectName ?? ""
                    width: ListView.view.width
                    height: 62 * pickerOverlay.host.boardUnit
                    radius: 14 * pickerOverlay.host.boardUnit
                    color: pickRow.checked ? ThemeInk.attentionFill : ThemeInk.surfaceRaised
                    border.width: 1 * pickerOverlay.host.boardUnit
                    border.color: pickRow.checked ? Kit.Tokens.coronaColor : ThemeInk.hairline

                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 12 * pickerOverlay.host.boardUnit
                        spacing: 14 * pickerOverlay.host.boardUnit

                        Rectangle {
                            Layout.preferredWidth: 26 * pickerOverlay.host.boardUnit
                            Layout.preferredHeight: 26 * pickerOverlay.host.boardUnit
                            radius: 7 * pickerOverlay.host.boardUnit
                            color: pickRow.checked ? Kit.Tokens.accent : "transparent"
                            border.width: 2 * pickerOverlay.host.boardUnit
                            border.color: pickRow.checked ? Kit.Tokens.accent : ThemeInk.pillBorder
                            CardLine {
                                visible: pickRow.checked
                                anchors.centerIn: parent
                                unit: pickerOverlay.host.boardUnit
                                boardLine: true
                                text: pickerOverlay.host.view.checkMark ?? ""
                                size: 16
                                weight: Font.Bold
                                color: Kit.Tokens.overAccent
                            }
                        }

                        CardLine {
                            Layout.fillWidth: true
                            unit: pickerOverlay.host.boardUnit
                            boardLine: true
                            text: pickRow.itemData.title ?? ""
                            size: 18
                            weight: Font.DemiBold
                            color: Kit.Tokens.text
                            elide: Text.ElideRight
                        }

                        CardLine {
                            unit: pickerOverlay.host.boardUnit
                            boardLine: true
                            text: pickRow.itemData.console ?? ""
                            size: 14
                            family: Kit.Tokens.faceCode
                            color: Kit.Tokens.muted
                        }
                    }

                    TapHandler {
                        onTapped: pickerOverlay.collectionsModel.togglePickerGame(pickRow.itemData.index ?? pickRow.index)
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 12 * pickerOverlay.host.boardUnit
                Item { Layout.fillWidth: true }
                Rectangle {
                    objectName: "pickerCancelBtn"
                    Layout.preferredWidth: 140 * pickerOverlay.host.boardUnit
                    Layout.preferredHeight: 46 * pickerOverlay.host.boardUnit
                    radius: 23 * pickerOverlay.host.boardUnit
                    color: ThemeInk.glassPill
                    border.width: 1 * pickerOverlay.host.boardUnit
                    border.color: ThemeInk.hairline
                    CardLine {
                        anchors.centerIn: parent
                        unit: pickerOverlay.host.boardUnit
                        boardLine: true
                        text: pickerOverlay.host.view.cancelLabel ?? ""
                        size: 16
                        color: Kit.Tokens.text
                    }
                    TapHandler {
                        onTapped: pickerOverlay.collectionsModel.finishPicker(false)
                    }
                }
                Rectangle {
                    objectName: "pickerSaveBtn"
                    Layout.preferredWidth: 180 * pickerOverlay.host.boardUnit
                    Layout.preferredHeight: 46 * pickerOverlay.host.boardUnit
                    radius: 23 * pickerOverlay.host.boardUnit
                    color: Kit.Tokens.accent
                    CardLine {
                        anchors.centerIn: parent
                        unit: pickerOverlay.host.boardUnit
                        boardLine: true
                        text: pickerOverlay.host.view.saveChangesLabel ?? ""
                        size: 16
                        weight: Font.Bold
                        color: Kit.Tokens.overAccent
                    }
                    TapHandler {
                        onTapped: pickerOverlay.collectionsModel.finishPicker(true)
                    }
                }
            }
        }
    }
}
