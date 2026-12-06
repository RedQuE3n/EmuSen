pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.App

// Right inspector aside for the focused collection in CollectionsEclipse.
Item {
    id: asidePanel
    required property var host
    required property var collectionsModel

    Rectangle {
        objectName: "collectionsAside"
        anchors.fill: parent
        radius: 24 * asidePanel.host.boardUnit
        color: ThemeInk.glassStrong
        border.width: 1 * asidePanel.host.boardUnit
        border.color: ThemeInk.hairline

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 26 * asidePanel.host.boardUnit
        spacing: 14 * asidePanel.host.boardUnit

        RowLayout {
            Layout.fillWidth: true
            Rectangle {
                Layout.preferredWidth: asideKindTxt.width + 22 * asidePanel.host.boardUnit
                Layout.preferredHeight: 28 * asidePanel.host.boardUnit
                radius: 14 * asidePanel.host.boardUnit
                color: (asidePanel.host.selectedCol?.mutable === true) ? ThemeInk.attentionFill : ThemeInk.glassPill
                border.width: 1 * asidePanel.host.boardUnit
                border.color: (asidePanel.host.selectedCol?.mutable === true) ? ThemeInk.coronaSoft : ThemeInk.hairline
                CardLine {
                    id: asideKindTxt
                    anchors.centerIn: parent
                    unit: asidePanel.host.boardUnit
                    boardLine: true
                    text: asidePanel.host.selectedCol?.kindBadge ?? ""
                    size: 12
                    weight: Font.Bold
                    color: (asidePanel.host.selectedCol?.mutable === true) ? Kit.Tokens.coronaColor : Kit.Tokens.muted
                }
            }
            Item { Layout.fillWidth: true }
            CardLine {
                objectName: "collectionsAsideCount"
                unit: asidePanel.host.boardUnit
                boardLine: true
                text: asidePanel.host.selectedCol?.countUpper ?? ""
                size: 14
                family: Kit.Tokens.faceCode
                color: ThemeInk.dim
            }
        }

        CardLine {
            objectName: "collectionsAsideTitle"
            Layout.fillWidth: true
            unit: asidePanel.host.boardUnit
            boardLine: true
            text: asidePanel.host.selectedCol?.name ?? ""
            size: 32
            weight: Font.Bold
            color: Kit.Tokens.text
            elide: Text.ElideRight
        }

        CardLine {
            objectName: "collectionsAsideDesc"
            Layout.fillWidth: true
            unit: asidePanel.host.boardUnit
            boardLine: true
            text: asidePanel.host.selectedCol?.desc ?? ""
            size: 16
            color: Kit.Tokens.muted
            wrapMode: Text.WordWrap
        }

        // Up to 4 sample game mini-cards from the focused collection.
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 10 * asidePanel.host.boardUnit

            Repeater {
                model: asidePanel.host.selectedCol?.sampleGames ?? []
                Rectangle {
                    id: sampleCard
                    required property int index
                    required property var modelData
                    objectName: "collectionsSampleGame." + sampleCard.index
                    Layout.fillWidth: true
                    Layout.preferredHeight: 68 * asidePanel.host.boardUnit
                    radius: 14 * asidePanel.host.boardUnit
                    color: ThemeInk.surfaceRaised
                    border.width: 1 * asidePanel.host.boardUnit
                    border.color: ThemeInk.hairline

                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 10 * asidePanel.host.boardUnit
                        spacing: 12 * asidePanel.host.boardUnit

                        EclipseArtPlate {
                            Layout.preferredWidth: 40 * asidePanel.host.boardUnit
                            Layout.preferredHeight: 50 * asidePanel.host.boardUnit
                            radius: 6
                            unit: asidePanel.host.boardUnit
                            pixelScale: asidePanel.host.unit
                            cover: sampleCard.modelData.cover ?? ""
                            slot: sampleCard.index
                            swatch: sampleCard.modelData.swatch ?? null
                        }

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 3 * asidePanel.host.boardUnit
                            CardLine {
                                Layout.fillWidth: true
                                unit: asidePanel.host.boardUnit
                                boardLine: true
                                text: sampleCard.modelData.title ?? ""
                                size: 16
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                                elide: Text.ElideRight
                            }
                            CardLine {
                                Layout.fillWidth: true
                                unit: asidePanel.host.boardUnit
                                boardLine: true
                                text: sampleCard.modelData.meta ?? ""
                                size: 13
                                color: ThemeInk.dim
                                elide: Text.ElideRight
                            }
                        }
                    }

                    TapHandler {
                        onTapped: asidePanel.collectionsModel.openSampleGame(sampleCard.modelData.path ?? "")
                    }
                }
            }
        }

        Item { Layout.fillHeight: true }

        // Primary Open CTA + Pin / Edit Games / Rename / Delete action buttons.
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 10 * asidePanel.host.boardUnit

            Rectangle {
                objectName: "collectionsOpenBtn"
                Layout.fillWidth: true
                Layout.preferredHeight: 50 * asidePanel.host.boardUnit
                radius: 25 * asidePanel.host.boardUnit
                color: Kit.Tokens.accent

                Row {
                    anchors.centerIn: parent
                    spacing: 10 * asidePanel.host.boardUnit
                    CardGlyph {
                        anchors.verticalCenter: parent.verticalCenter
                        unit: asidePanel.host.boardUnit
                        button: Kit.Pad.Accept
                        family: asidePanel.host.padFamily
                        lead: false
                        side: 24
                        letterSize: 13
                        ink: Kit.Tokens.overAccent
                        ring: Kit.Tokens.overAccent
                    }
                    CardLine {
                        anchors.verticalCenter: parent.verticalCenter
                        unit: asidePanel.host.boardUnit
                        boardLine: true
                        text: asidePanel.host.selectedCol?.openLabel ?? ""
                        size: 17
                        weight: Font.Bold
                        color: Kit.Tokens.overAccent
                    }
                }

                TapHandler {
                    onTapped: asidePanel.collectionsModel.openSlot(asidePanel.collectionsModel.focused)
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 8 * asidePanel.host.boardUnit

                Rectangle {
                    objectName: "collectionsPinBtn"
                    Layout.fillWidth: true
                    Layout.preferredHeight: 42 * asidePanel.host.boardUnit
                    radius: 21 * asidePanel.host.boardUnit
                    color: ThemeInk.glassPill
                    border.width: 1 * asidePanel.host.boardUnit
                    border.color: ThemeInk.hairline
                    CardLine {
                        anchors.centerIn: parent
                        unit: asidePanel.host.boardUnit
                        boardLine: true
                        text: asidePanel.host.selectedCol?.pinLabel ?? ""
                        size: 14
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                    TapHandler {
                        onTapped: asidePanel.collectionsModel.togglePin()
                    }
                }

                Rectangle {
                    objectName: "collectionsEditGamesBtn"
                    visible: asidePanel.host.selectedCol?.mutable === true
                    Layout.fillWidth: true
                    Layout.preferredHeight: 42 * asidePanel.host.boardUnit
                    radius: 21 * asidePanel.host.boardUnit
                    color: ThemeInk.glassPill
                    border.width: 1 * asidePanel.host.boardUnit
                    border.color: ThemeInk.hairline
                    CardLine {
                        anchors.centerIn: parent
                        unit: asidePanel.host.boardUnit
                        boardLine: true
                        text: asidePanel.host.view.editGamesLabel ?? ""
                        size: 14
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                    TapHandler {
                        onTapped: asidePanel.collectionsModel.openEditGames()
                    }
                }
            }

            RowLayout {
                visible: asidePanel.host.selectedCol?.mutable === true
                Layout.fillWidth: true
                spacing: 8 * asidePanel.host.boardUnit

                Rectangle {
                    objectName: "collectionsRenameBtn"
                    Layout.fillWidth: true
                    Layout.preferredHeight: 40 * asidePanel.host.boardUnit
                    radius: 20 * asidePanel.host.boardUnit
                    color: ThemeInk.glassPill
                    border.width: 1 * asidePanel.host.boardUnit
                    border.color: ThemeInk.hairline
                    CardLine {
                        anchors.centerIn: parent
                        unit: asidePanel.host.boardUnit
                        boardLine: true
                        text: asidePanel.host.view.renameLabel ?? ""
                        size: 14
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                    TapHandler {
                        onTapped: asidePanel.collectionsModel.startRename()
                    }
                }

                Rectangle {
                    objectName: "collectionsDeleteBtn"
                    Layout.preferredWidth: 116 * asidePanel.host.boardUnit
                    Layout.preferredHeight: 40 * asidePanel.host.boardUnit
                    radius: 20 * asidePanel.host.boardUnit
                    color: ThemeInk.errorFill
                    border.width: 1 * asidePanel.host.boardUnit
                    border.color: ThemeInk.error
                    CardLine {
                        anchors.centerIn: parent
                        unit: asidePanel.host.boardUnit
                        boardLine: true
                        text: asidePanel.host.view.deleteLabel ?? ""
                        size: 14
                        weight: Font.Bold
                        color: ThemeInk.error
                    }
                    TapHandler {
                        onTapped: asidePanel.collectionsModel.startDelete()
                    }
                }
            }
        }
    }
    }
}
