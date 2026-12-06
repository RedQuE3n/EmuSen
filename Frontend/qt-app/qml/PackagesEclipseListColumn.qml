pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Center Packages Library column: eyebrow/sort header and virtualized package rows list.
Item {
    id: listWrap
    required property var host
    required property var rowsModel

    Item {
        id: centerColumn
        objectName: "centerColumn"
        readonly property var host: listWrap.host
        readonly property var rowsModel: listWrap.rowsModel
        x: 420 * centerColumn.host.unit
        y: 218 * centerColumn.host.unit
        width: 744 * centerColumn.host.unit
        height: 882 * centerColumn.host.unit

    Item {
        id: centerHeader
        width: parent.width
        height: 21 * centerColumn.host.unit
        CardLine {
            objectName: "centerEyebrow"
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            unit: centerColumn.host.unit
            boardLine: true
            size: 12
            weight: Font.DemiBold
            spacing: 1.8
            capitalization: Font.AllUppercase
            color: centerColumn.host.dimColor
            text: centerColumn.host.view?.centerEyebrow ?? ""
        }
        CardLine {
            objectName: "sortEyebrow"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            unit: centerColumn.host.unit
            boardLine: true
            size: 12
            weight: Font.DemiBold
            spacing: 1.4
            capitalization: Font.AllUppercase
            color: centerColumn.host.dimColor
            text: centerColumn.host.view?.sortEyebrow ?? ""
        }
    }

    CardLine {
        objectName: "emptyStateLabel"
        visible: centerColumn.rowsModel.count === 0
        anchors.centerIn: parent
        unit: centerColumn.host.unit
        boardLine: true
        size: 20
        weight: Font.Normal
        color: centerColumn.host.mutedColor
        text: centerColumn.host.view?.emptyText ?? ""
    }

    ListView {
        id: gamesList
        objectName: "packagesRowsList"
        y: 34 * centerColumn.host.unit
        width: parent.width
        height: parent.height - 34 * centerColumn.host.unit
        spacing: 10 * centerColumn.host.unit
        reuseItems: true
        clip: gamesList.contentHeight > gamesList.height
        interactive: gamesList.contentHeight > gamesList.height
        boundsBehavior: Flickable.StopAtBounds
        highlightFollowsCurrentItem: true
        highlightMoveDuration: 0
        preferredHighlightBegin: 84 * centerColumn.host.unit
        preferredHighlightEnd: height - 84 * centerColumn.host.unit
        highlightRangeMode: ListView.ApplyRange
        readonly property int targetFocusIndex: centerColumn.host.tool && centerColumn.host.tool.eclipseScreen === 5 && centerColumn.host.tool.eclipseFocusedIndex >= 0 && centerColumn.host.tool.eclipseFocusedIndex < centerColumn.rowsModel.count ? centerColumn.host.tool.eclipseFocusedIndex : -1
        model: centerColumn.rowsModel
        Binding {
            target: gamesList
            property: "currentIndex"
            value: gamesList.targetFocusIndex
        }
        onCountChanged: {
            if (gamesList.currentIndex !== gamesList.targetFocusIndex) gamesList.currentIndex = gamesList.targetFocusIndex
            if (gamesList.targetFocusIndex >= 0) gamesList.positionViewAtIndex(gamesList.targetFocusIndex, ListView.Contain)
        }
        onCurrentIndexChanged: {
            if (gamesList.currentIndex !== gamesList.targetFocusIndex) gamesList.currentIndex = gamesList.targetFocusIndex
            if (gamesList.currentIndex >= 0) gamesList.positionViewAtIndex(gamesList.currentIndex, ListView.Contain)
        }

        delegate: Item {
            id: gameRow
            required property int index
            required property var model
            readonly property var modelData: gameRow.model.item
            readonly property bool isRowFocused: centerColumn.host.tool && centerColumn.host.tool.eclipseScreen === 5 && gameRow.index === centerColumn.host.tool.eclipseFocusedIndex
            readonly property bool isFocused: gameRow.isRowFocused && centerColumn.host.tool.eclipseFocusedZone === 1
            readonly property int badgeKind: gameRow.modelData.badgeKind ?? 0

            objectName: "packageRow." + gameRow.index
            width: gamesList.width
            height: 84 * centerColumn.host.unit

            Kit.FocusRing {
                objectName: "packageRowRing." + gameRow.index
                anchors.fill: parent
                visible: gameRow.isFocused
                radius: 18 * centerColumn.host.unit
                gap: 3 * centerColumn.host.unit
                thickness: 2.5 * centerColumn.host.unit
                bandRadius: 23.5 * centerColumn.host.unit
                glowColor: Qt.alpha(Kit.Tokens.glowColor, 0.42)
                glowBlur: 38 * centerColumn.host.unit
                glowSpread: 7 * centerColumn.host.unit
                pixelScale: centerColumn.host.pixelScale
            }

            Rectangle {
                anchors.fill: parent
                radius: 18 * centerColumn.host.unit
                color: gameRow.isRowFocused ? centerColumn.host.raisedColor : centerColumn.host.surfaceColor
                border.width: 1 * centerColumn.host.unit
                border.color: centerColumn.host.hairlineColor

                Column {
                    x: 22 * centerColumn.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 310 * centerColumn.host.unit
                    spacing: 4 * centerColumn.host.unit

                    CardLine {
                        objectName: "packageRowTitle." + gameRow.index
                        width: parent.width
                        elide: Text.ElideRight
                        unit: centerColumn.host.unit
                        boardLine: true
                        size: 21
                        weight: Font.DemiBold
                        color: centerColumn.host.inkColor
                        text: gameRow.modelData.title ?? ""
                    }

                    CardLine {
                        objectName: "packageRowSub." + gameRow.index
                        width: parent.width
                        elide: Text.ElideRight
                        unit: centerColumn.host.unit
                        boardLine: true
                        size: 15
                        weight: Font.Normal
                        color: centerColumn.host.mutedColor
                        text: gameRow.modelData.subtitle ?? ""
                    }
                }

                Row {
                    anchors.right: parent.right
                    anchors.rightMargin: 22 * centerColumn.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 16 * centerColumn.host.unit

                    Rectangle {
                        objectName: "packageRowBadge." + gameRow.index
                        anchors.verticalCenter: parent.verticalCenter
                        height: gameRow.badgeKind === 1 || gameRow.badgeKind === 2 ? 30 * centerColumn.host.unit : 28 * centerColumn.host.unit
                        width: badgeLabel.width + 26 * centerColumn.host.unit
                        radius: height / 2
                        color: gameRow.badgeKind === 1 ? centerColumn.host.roseColor : (gameRow.badgeKind === 2 ? Qt.alpha(centerColumn.host.roseColor, 0.1) : Qt.alpha(centerColumn.host.coronaColor, 0.08))
                        border.width: gameRow.badgeKind === 2 ? 1.5 * centerColumn.host.unit : (gameRow.badgeKind === 1 ? 0 : 1 * centerColumn.host.unit)
                        border.color: gameRow.badgeKind === 2 ? centerColumn.host.roseColor : centerColumn.host.hairlineColor

                        CardLine {
                            id: badgeLabel
                            anchors.centerIn: parent
                            unit: centerColumn.host.unit
                            boardLine: true
                            size: gameRow.badgeKind === 0 ? 13 : 13.5
                            weight: gameRow.badgeKind === 1 ? Font.Bold : Font.DemiBold
                            color: gameRow.badgeKind === 1 ? centerColumn.host.groundColor : (gameRow.badgeKind === 2 ? centerColumn.host.roseColor : centerColumn.host.mutedColor)
                            text: gameRow.modelData.badgeText ?? ""
                        }
                    }

                    CardLine {
                        objectName: "packageRowSize." + gameRow.index
                        width: 92 * centerColumn.host.unit
                        horizontalAlignment: Text.AlignRight
                        anchors.verticalCenter: parent.verticalCenter
                        unit: centerColumn.host.unit
                        boardLine: true
                        size: 16
                        weight: Font.Normal
                        family: Kit.Tokens.faceCode
                        color: centerColumn.host.mutedColor
                        text: gameRow.modelData.sizeText ?? ""
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: centerColumn.host.tool.eclipseActCode(3, gameRow.modelData.key)
                    onDoubleClicked: centerColumn.host.tool.eclipseActCode(0, gameRow.modelData.key)
                }
            }
        }
    }
    }
}
