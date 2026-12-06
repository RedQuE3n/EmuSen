pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Left Packages Library rail: status filters, console scope pill, and batch review card.
Item {
    id: railWrap
    required property var host

    Item {
        id: leftRail
        objectName: "leftRail"
        readonly property var host: railWrap.host
        x: 88 * leftRail.host.unit
        y: 218 * leftRail.host.unit
        width: 304 * leftRail.host.unit
        height: 882 * leftRail.host.unit

    Column {
        width: parent.width
        spacing: 6 * leftRail.host.unit

        CardLine {
            objectName: "filterEyebrow"
            unit: leftRail.host.unit
            boardLine: true
            size: 12
            weight: Font.DemiBold
            spacing: 1.8
            capitalization: Font.AllUppercase
            color: leftRail.host.dimColor
            text: leftRail.host.view?.filterEyebrow ?? ""
        }

        Item { width: 1; height: 6 * leftRail.host.unit }

        Repeater {
            model: leftRail.host.view?.filters
            Item {
                id: filterItem
                required property int index
                required property var modelData
                readonly property bool selected: modelData.selected === true
                readonly property bool zoneFocused: (leftRail.host.tool ? leftRail.host.tool.eclipseFocusedZone : 1) === 0 && selected

                objectName: "filterRow." + filterItem.modelData.key
                width: 304 * leftRail.host.unit
                height: 39 * leftRail.host.unit

                Kit.FocusRing {
                    anchors.fill: parent
                    visible: filterItem.zoneFocused
                    radius: 14 * leftRail.host.unit
                    gap: 3 * leftRail.host.unit
                    thickness: 2.5 * leftRail.host.unit
                    bandRadius: 19.5 * leftRail.host.unit
                    glowColor: Qt.alpha(Kit.Tokens.glowColor, 0.42)
                    glowBlur: 32 * leftRail.host.unit
                    glowSpread: 6 * leftRail.host.unit
                    pixelScale: leftRail.host.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 14 * leftRail.host.unit
                    color: filterItem.selected ? leftRail.host.raisedColor : Qt.rgba(0, 0, 0, 0)
                    border.width: filterItem.selected ? 1 * leftRail.host.unit : 0
                    border.color: filterItem.selected ? Qt.alpha(leftRail.host.coronaColor, 0.48) : Qt.rgba(0, 0, 0, 0)

                    CardLine {
                        x: 16 * leftRail.host.unit
                        anchors.verticalCenter: parent.verticalCenter
                        unit: leftRail.host.unit
                        boardLine: true
                        size: 17
                        weight: filterItem.selected ? Font.DemiBold : Font.Normal
                        color: filterItem.selected ? leftRail.host.inkColor : leftRail.host.mutedColor
                        text: filterItem.modelData.label ?? ""
                    }

                    CardLine {
                        anchors.right: parent.right
                        anchors.rightMargin: 16 * leftRail.host.unit
                        anchors.verticalCenter: parent.verticalCenter
                        unit: leftRail.host.unit
                        boardLine: true
                        size: 14
                        weight: Font.Normal
                        family: Kit.Tokens.faceCode
                        color: filterItem.selected ? leftRail.host.coronaColor : leftRail.host.dimColor
                        text: filterItem.modelData.count ?? ""
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: leftRail.host.tool.eclipseChooseFilter(filterItem.modelData.key)
                }
            }
        }

        Item { width: 1; height: 8 * leftRail.host.unit }

        Rectangle {
            id: consoleScopePill
            objectName: "consoleScopePill"
            width: 304 * leftRail.host.unit
            height: 50 * leftRail.host.unit
            radius: 25 * leftRail.host.unit
            color: leftRail.host.surfaceColor
            border.width: 1 * leftRail.host.unit
            border.color: leftRail.host.outlineColor

            CardLine {
                objectName: "consoleScopeLabel"
                x: 18 * leftRail.host.unit
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 96 * leftRail.host.unit
                elide: Text.ElideRight
                unit: leftRail.host.unit
                boardLine: true
                size: 16
                weight: Font.Medium
                color: leftRail.host.inkColor
                text: leftRail.host.view?.consoleScope ?? ""
            }

            Rectangle {
                anchors.right: parent.right
                anchors.rightMargin: 12 * leftRail.host.unit
                anchors.verticalCenter: parent.verticalCenter
                width: consoleHintLine.width + 16 * leftRail.host.unit
                height: 24 * leftRail.host.unit
                radius: 6 * leftRail.host.unit
                color: leftRail.host.raisedColor
                border.width: 1 * leftRail.host.unit
                border.color: leftRail.host.outlineColor
                CardLine {
                    id: consoleHintLine
                    anchors.centerIn: parent
                    unit: leftRail.host.unit
                    boardLine: true
                    size: 12
                    weight: Font.Normal
                    family: Kit.Tokens.faceCode
                    color: leftRail.host.mutedColor
                    text: leftRail.host.view?.consoleHint ?? ""
                }
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: leftRail.host.tool.eclipseActCode(4, leftRail.host.emptyText)
            }
        }
    }

    Rectangle {
        id: batchCard
        objectName: "batchCard"
        anchors.bottom: parent.bottom
        width: 304 * leftRail.host.unit
        height: 158 * leftRail.host.unit
        radius: 20 * leftRail.host.unit
        color: leftRail.host.raisedColor
        border.width: 1 * leftRail.host.unit
        border.color: Qt.alpha(leftRail.host.roseColor, 0.42)

        Column {
            x: 20 * leftRail.host.unit
            y: 16 * leftRail.host.unit
            width: 264 * leftRail.host.unit
            spacing: 9 * leftRail.host.unit

            Item {
                width: parent.width
                height: 24 * leftRail.host.unit
                CardLine {
                    objectName: "batchTitle"
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    unit: leftRail.host.unit
                    boardLine: true
                    size: 16.5
                    weight: Font.DemiBold
                    color: leftRail.host.inkColor
                    text: leftRail.host.view?.batchTitle ?? ""
                }
                Rectangle {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    height: 24 * leftRail.host.unit
                    width: batchChipLine.width + 18 * leftRail.host.unit
                    radius: 12 * leftRail.host.unit
                    color: Qt.alpha(leftRail.host.roseColor, 0.14)
                    border.width: 1 * leftRail.host.unit
                    border.color: Qt.alpha(leftRail.host.roseColor, 0.45)
                    CardLine {
                        id: batchChipLine
                        objectName: "batchChip"
                        anchors.centerIn: parent
                        unit: leftRail.host.unit
                        boardLine: true
                        size: 12
                        weight: Font.Bold
                        family: Kit.Tokens.faceCode
                        color: leftRail.host.roseColor
                        text: leftRail.host.view?.batchChip ?? ""
                    }
                }
            }

            CardLine {
                objectName: "batchSummary"
                width: parent.width
                unit: leftRail.host.unit
                boardLine: true
                boardLineHeight: 19
                size: 14
                weight: Font.Normal
                color: leftRail.host.mutedColor
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
                text: leftRail.host.view?.batchSummary ?? ""
            }

            Rectangle {
                objectName: "batchReviewButton"
                width: parent.width
                height: 44 * leftRail.host.unit
                radius: 22 * leftRail.host.unit
                color: leftRail.host.surfaceColor
                border.width: 1.5 * leftRail.host.unit
                border.color: (leftRail.host.view?.batchCount ?? 0) > 0 ? leftRail.host.coronaColor : leftRail.host.outlineColor

                Row {
                    anchors.centerIn: parent
                    spacing: 10 * leftRail.host.unit

                    Rectangle {
                        width: menuBadgeLine.width + 14 * leftRail.host.unit
                        height: 22 * leftRail.host.unit
                        radius: 6 * leftRail.host.unit
                        color: leftRail.host.raisedColor
                        border.width: 1 * leftRail.host.unit
                        border.color: leftRail.host.outlineColor
                        anchors.verticalCenter: parent.verticalCenter
                        CardLine {
                            id: menuBadgeLine
                            anchors.centerIn: parent
                            unit: leftRail.host.unit
                            boardLine: true
                            size: 11.5
                            weight: Font.Bold
                            family: Kit.Tokens.faceCode
                            color: leftRail.host.mutedColor
                            text: leftRail.host.view?.batchBtnKey ?? ""
                        }
                    }

                    CardLine {
                        anchors.verticalCenter: parent.verticalCenter
                        unit: leftRail.host.unit
                        boardLine: true
                        size: 15
                        weight: Font.DemiBold
                        color: leftRail.host.inkColor
                        text: leftRail.host.view?.batchBtnText ?? ""
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: leftRail.host.tool.eclipseActCode(2, leftRail.host.emptyText)
                }
            }
        }
    }
    }
}
