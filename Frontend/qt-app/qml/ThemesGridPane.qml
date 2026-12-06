pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.App

// Column 2 (Zone 1) of Themes workbench: 2-column theme card grid with auto-scroll.
Rectangle {
    id: pane
    objectName: "themesGridPane"
    required property var host
    required property var cardsModel

    radius: 20 * pane.host.px
    color: ThemeInk.glassStrong
    border.width: (pane.host.wb.focusZone === 1 ? 2 : 1) * pane.host.px
    border.color: pane.host.wb.focusZone === 1 ? ThemeInk.coronaSoft : ThemeInk.hairline

    CardLine {
        anchors.centerIn: parent
        visible: pane.cardsModel.count === 0
        unit: pane.host.px
        boardLine: true
        text: pane.host.words.emptyCatalog ?? ""
        size: 16
        color: Kit.Tokens.muted
    }

    GridView {
        id: themeCardsGrid
        objectName: "themesCardGrid"
        anchors.fill: parent
        anchors.margins: 16 * pane.host.px
        cellWidth: Math.floor(width / 2)
        cellHeight: 232 * pane.host.px
        clip: true
        model: pane.cardsModel
        currentIndex: pane.host.wb.selectedIndex ?? 0
        highlightFollowsCurrentItem: true
        onCurrentIndexChanged: if (currentIndex >= 0 && currentIndex < count) positionViewAtIndex(currentIndex, GridView.Contain)
        onCountChanged: if (currentIndex >= 0 && currentIndex < count) positionViewAtIndex(currentIndex, GridView.Contain)
        onHeightChanged: if (currentIndex >= 0 && currentIndex < count) positionViewAtIndex(currentIndex, GridView.Contain)
        delegate: Item {
            id: tCard
            required property int index
            required property var item
            readonly property bool isSel: tCard.item?.selected === true
            readonly property bool isFoc: tCard.item?.focused === true
            readonly property bool inUse: tCard.item?.current === true
            objectName: tCard.item?.objectName ?? ""
            width: themeCardsGrid.cellWidth - 12 * pane.host.px
            height: themeCardsGrid.cellHeight - 12 * pane.host.px

            Rectangle {
                anchors.fill: parent
                radius: 16 * pane.host.px
                color: tCard.isSel ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                border.width: (tCard.isFoc ? 3 : tCard.isSel ? 1.5 : 1) * pane.host.px
                border.color: tCard.isFoc ? Kit.Tokens.coronaColor : (tCard.isSel ? ThemeInk.coronaSoft : ThemeInk.hairline)

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 11 * pane.host.px
                    spacing: 7 * pane.host.px

                    // Card thumbnail mockup or real cached screenshot.
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 11 * pane.host.px
                        color: Kit.Tokens.surface
                        border.width: 1 * pane.host.px
                        border.color: ThemeInk.hairline
                        clip: true

                        Image {
                            anchors.fill: parent
                            visible: (tCard.item?.preview ?? "").length > 0
                            source: tCard.item?.preview ?? ""
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            smooth: true
                        }

                        Item {
                            anchors.fill: parent
                            visible: (tCard.item?.preview ?? "").length === 0
                            Rectangle {
                                x: 14 * pane.host.px
                                y: 18 * pane.host.px
                                width: 92 * pane.host.px
                                height: 11 * pane.host.px
                                radius: 5.5 * pane.host.px
                                color: Kit.Tokens.text
                            }
                            Rectangle {
                                x: 14 * pane.host.px
                                y: 38 * pane.host.px
                                width: 132 * pane.host.px
                                height: 7 * pane.host.px
                                radius: 3.5 * pane.host.px
                                color: tCard.item?.accent ?? Kit.Tokens.coronaColor
                                opacity: 0.85
                            }
                            Row {
                                x: 14 * pane.host.px
                                anchors.bottom: parent.bottom
                                anchors.bottomMargin: 12 * pane.host.px
                                spacing: 8 * pane.host.px
                                Repeater {
                                    model: 4
                                    Rectangle {
                                        required property int index
                                        width: 42 * pane.host.px
                                        height: 42 * pane.host.px
                                        radius: 6 * pane.host.px
                                        color: ThemeInk.surfaceRaised
                                        border.width: 1 * pane.host.px
                                        border.color: index === 0 ? (tCard.item?.accent ?? Kit.Tokens.coronaColor) : ThemeInk.hairline
                                    }
                                }
                            }
                        }

                        Rectangle {
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 8 * pane.host.px
                            width: chipTxt.width + 16 * pane.host.px
                            height: 22 * pane.host.px
                            radius: 11 * pane.host.px
                            color: tCard.inUse ? ThemeInk.successFill : ThemeInk.glassStrong
                            border.width: 1 * pane.host.px
                            border.color: tCard.inUse ? ThemeInk.success : ThemeInk.hairline
                            CardLine {
                                id: chipTxt
                                anchors.centerIn: parent
                                unit: pane.host.px
                                boardLine: true
                                text: tCard.item?.badgeLabel ?? ""
                                size: 11
                                weight: Font.Bold
                                color: tCard.inUse ? ThemeInk.success : Kit.Tokens.muted
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8 * pane.host.px
                        CardLine {
                            Layout.fillWidth: true
                            unit: pane.host.px
                            boardLine: true
                            text: tCard.item?.name ?? ""
                            size: 17
                            weight: Font.Bold
                            color: Kit.Tokens.text
                            elide: Text.ElideRight
                        }
                        Rectangle {
                            Layout.preferredWidth: licBadgeTxt.width + 14 * pane.host.px
                            Layout.preferredHeight: 21 * pane.host.px
                            radius: 10.5 * pane.host.px
                            color: tCard.item?.isVerified === true ? ThemeInk.successFill : tCard.item?.isExperimental === true ? ThemeInk.errorFill : ThemeInk.attentionFill
                            border.width: 1 * pane.host.px
                            border.color: tCard.item?.isVerified === true ? ThemeInk.success : tCard.item?.isExperimental === true ? ThemeInk.error : ThemeInk.attention
                            CardLine {
                                id: licBadgeTxt
                                anchors.centerIn: parent
                                unit: pane.host.px
                                boardLine: true
                                text: tCard.item?.licence ?? ""
                                size: 10
                                weight: Font.Bold
                                color: tCard.item?.isVerified === true ? ThemeInk.success : tCard.item?.isExperimental === true ? ThemeInk.error : ThemeInk.attention
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        CardLine {
                            Layout.fillWidth: true
                            unit: pane.host.px
                            boardLine: true
                            text: tCard.item?.authorLine ?? ""
                            size: 12.5
                            color: Kit.Tokens.muted
                            elide: Text.ElideRight
                        }
                        CardLine {
                            unit: pane.host.px
                            boardLine: true
                            text: tCard.item?.variants ?? ""
                            size: 12.5
                            color: ThemeInk.dim
                            elide: Text.ElideRight
                            Layout.maximumWidth: 160 * pane.host.px
                        }
                    }
                }

                TapHandler {
                    onTapped: pane.host.themes.selectCard(tCard.item?.id ?? "")
                }
            }
        }
    }
}
