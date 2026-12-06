pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Scraper left systems rail and middle game table pane with status filters and mark bar.
Item {
    id: listPane
    required property var host
    required property var rowsModel

    readonly property int focusedIndex: listPane.host.focusedIndex
    onFocusedIndexChanged: {
        if (listPane.focusedIndex >= 0 && listPane.focusedIndex < listPane.rowsModel.count)
            scrapeGameList.positionViewAtIndex(listPane.focusedIndex, ListView.Contain)
    }

    // LEFT PANE: Vertical Systems (N) sidebar rail.
    Rectangle {
        id: systemsRail
        objectName: "scraperSystemsRail"
        x: listPane.host.padX
        y: listPane.host.paneY
        width: listPane.host.railW
        height: listPane.host.paneH
        radius: 18 * listPane.host.unit
        color: Kit.Tokens.inputSurface
        border.width: 1 * listPane.host.unit
        border.color: ThemeInk.hairline
        Column {
            anchors.fill: parent
            anchors.margins: 12 * listPane.host.unit
            spacing: 8 * listPane.host.unit
            CardLine {
                objectName: "scraperSystemsHeading"
                width: parent.width
                unit: listPane.host.unit
                boardLine: true
                text: listPane.host.view?.systemsRailHeading ?? ""
                size: 12
                weight: Font.Bold
                spacing: 1.4
                color: Kit.Tokens.muted
            }
            Flickable {
                width: parent.width
                height: Math.max(40 * listPane.host.unit, parent.height - 26 * listPane.host.unit)
                contentWidth: width
                contentHeight: sysCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: sysCol
                    width: parent.width
                    spacing: 4 * listPane.host.unit
                    Repeater {
                        model: listPane.host.view?.filters ?? []
                        Rectangle {
                            id: sysRow
                            required property int index
                            required property var modelData
                            readonly property bool active: sysRow.modelData.active === true
                            readonly property bool focusedRow: listPane.host.tool.eclipseFocusedZone === 0 && listPane.host.tool.eclipseFilterIndex === sysRow.index
                            objectName: sysRow.modelData.objectName ?? ""
                            width: parent.width
                            height: 36 * listPane.host.unit
                            radius: 10 * listPane.host.unit
                            color: sysRow.active ? Kit.Tokens.accent : (sysRow.focusedRow ? Kit.Tokens.surfaceRaised : "transparent")
                            border.width: sysRow.focusedRow && !sysRow.active ? 1.5 * listPane.host.unit : 0
                            border.color: Kit.Tokens.coronaColor
                            CardLine {
                                objectName: sysRow.modelData.labelObjectName ?? ""
                                anchors.left: parent.left
                                anchors.leftMargin: 12 * listPane.host.unit
                                anchors.right: sysCount.left
                                anchors.rightMargin: 8 * listPane.host.unit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: listPane.host.unit
                                boardLine: true
                                text: sysRow.modelData.label ?? ""
                                size: 15
                                weight: sysRow.active ? Font.DemiBold : Font.Normal
                                color: sysRow.active ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                elide: Text.ElideRight
                            }
                            CardLine {
                                id: sysCount
                                anchors.right: parent.right
                                anchors.rightMargin: 10 * listPane.host.unit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: listPane.host.unit
                                boardLine: true
                                text: sysRow.modelData.railCount ?? ""
                                size: 12
                                family: Kit.Tokens.faceCode
                                weight: sysRow.active ? Font.Bold : Font.Normal
                                color: sysRow.active ? Kit.Tokens.overAccent : (sysRow.modelData.hasMissing === true ? Kit.Tokens.coronaColor : Kit.Tokens.muted)
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: listPane.host.tool.eclipseChooseFilter(sysRow.modelData.key ?? "")
                            }
                        }
                    }
                }
            }
        }
    }

    // MIDDLE PANE: Status filter strip, game rows table, and compact mark bar with Videos/Overwrite toggles.
    Rectangle {
        id: midPane
        objectName: "scraperMidPane"
        x: systemsRail.x + systemsRail.width + listPane.host.colGap
        y: listPane.host.paneY
        width: listPane.host.midW
        height: listPane.host.paneH
        radius: 18 * listPane.host.unit
        color: Qt.alpha(Kit.Tokens.surface, 0.76)
        border.width: 1 * listPane.host.unit
        border.color: ThemeInk.hairline

        Row {
            id: statusBar
            objectName: "scrapeStatusFilterBar"
            x: 14 * listPane.host.unit
            y: 12 * listPane.host.unit
            width: parent.width - 28 * listPane.host.unit
            height: 32 * listPane.host.unit
            spacing: 8 * listPane.host.unit
            Repeater {
                model: listPane.host.view?.statusFilters ?? []
                Rectangle {
                    id: sfPill
                    required property var modelData
                    objectName: sfPill.modelData.objectName ?? ""
                    height: 30 * listPane.host.unit
                    width: sfTxt.implicitWidth + 20 * listPane.host.unit
                    radius: 15 * listPane.host.unit
                    color: sfPill.modelData.active === true ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                    border.width: sfPill.modelData.active === true ? 0 : 1 * listPane.host.unit
                    border.color: ThemeInk.pillBorder
                    CardLine {
                        id: sfTxt
                        anchors.centerIn: parent
                        unit: listPane.host.unit
                        boardLine: true
                        text: sfPill.modelData.label ?? ""
                        size: 13
                        weight: sfPill.modelData.active === true ? Font.DemiBold : Font.Normal
                        color: sfPill.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.muted
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: listPane.host.tool.eclipseActCode(11, sfPill.modelData.key ?? "")
                    }
                }
            }
        }

        ListView {
            id: scrapeGameList
            objectName: "scraperGameList"
            x: 14 * listPane.host.unit
            y: 52 * listPane.host.unit
            width: parent.width - 28 * listPane.host.unit
            height: Math.max(80 * listPane.host.unit, parent.height - 114 * listPane.host.unit)
            clip: true
            spacing: 6 * listPane.host.unit
            boundsBehavior: Flickable.StopAtBounds
            model: listPane.rowsModel
            delegate: Rectangle {
                id: gRow
                required property int index
                required property var model
                readonly property var itemData: gRow.model.item
                readonly property bool isFocused: listPane.host.tool.eclipseFocusedZone === 1 && listPane.host.focusedIndex === gRow.index
                readonly property bool isMarked: gRow.itemData.marked === true
                objectName: gRow.itemData.objectName ?? ""
                width: scrapeGameList.width
                height: 60 * listPane.host.unit
                radius: 12 * listPane.host.unit
                color: gRow.isFocused ? Qt.alpha(Kit.Tokens.accent, 0.14) : Kit.Tokens.inputSurface
                border.width: (gRow.isFocused ? 2 : 1) * listPane.host.unit
                border.color: gRow.isFocused ? Kit.Tokens.accent : ThemeInk.hairline

                Rectangle {
                    x: 12 * listPane.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: 20 * listPane.host.unit
                    height: 20 * listPane.host.unit
                    radius: 5 * listPane.host.unit
                    color: gRow.isMarked ? Kit.Tokens.accent : "transparent"
                    border.width: 1.5 * listPane.host.unit
                    border.color: gRow.isMarked ? Kit.Tokens.accent : ThemeInk.pillBorder
                    CardLine {
                        anchors.centerIn: parent
                        visible: gRow.isMarked
                        unit: listPane.host.unit
                        boardLine: true
                        text: gRow.itemData.markGlyph ?? ""
                        size: 13
                        weight: Font.Bold
                        color: Kit.Tokens.overAccent
                    }
                }

                Column {
                    x: 44 * listPane.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(120 * listPane.host.unit, parent.width - 236 * listPane.host.unit)
                    spacing: 2 * listPane.host.unit
                    CardLine {
                        width: parent.width
                        unit: listPane.host.unit
                        boardLine: true
                        text: gRow.itemData.cells?.[1] ?? ""
                        size: 16
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                        elide: Text.ElideRight
                    }
                    CardLine {
                        width: parent.width
                        unit: listPane.host.unit
                        boardLine: true
                        text: gRow.itemData.cells?.[3] ?? ""
                        size: 13
                        color: Kit.Tokens.muted
                        elide: Text.ElideRight
                    }
                }

                Rectangle {
                    id: mediaBadge
                    anchors.right: matchBtn.left
                    anchors.rightMargin: 8 * listPane.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    height: 24 * listPane.host.unit
                    width: mediaCountTxt.implicitWidth + 16 * listPane.host.unit
                    radius: 12 * listPane.host.unit
                    color: ThemeInk.successFill
                    CardLine {
                        id: mediaCountTxt
                        anchors.centerIn: parent
                        unit: listPane.host.unit
                        boardLine: true
                        text: gRow.itemData.cells?.[2] ?? ""
                        size: 12
                        family: Kit.Tokens.faceCode
                        weight: Font.DemiBold
                        color: Kit.Tokens.success
                    }
                }

                Rectangle {
                    id: matchBtn
                    visible: (gRow.itemData.rowActionLabel ?? "").length > 0
                    anchors.right: parent.right
                    anchors.rightMargin: 12 * listPane.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: matchTxt.implicitWidth + 20 * listPane.host.unit
                    height: 28 * listPane.host.unit
                    radius: 14 * listPane.host.unit
                    color: Kit.Tokens.surfaceRaised
                    border.width: 1 * listPane.host.unit
                    border.color: ThemeInk.pillBorder
                    CardLine {
                        id: matchTxt
                        anchors.centerIn: parent
                        unit: listPane.host.unit
                        boardLine: true
                        text: gRow.itemData.rowActionLabel ?? ""
                        size: 13
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: listPane.host.tool.eclipseActCode(gRow.itemData.rowActionCode ?? 12, gRow.itemData.key ?? "")
                    }
                }

                MouseArea {
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    anchors.right: matchBtn.visible ? matchBtn.left : parent.right
                    onClicked: listPane.host.tool.eclipseActCode(3, gRow.itemData.key ?? "")
                    onDoubleClicked: listPane.host.tool.eclipseNav(4)
                }
            }
            CardLine {
                visible: listPane.rowsModel.count === 0
                anchors.centerIn: parent
                unit: listPane.host.unit
                boardLine: true
                text: listPane.host.view?.emptyMessage ?? ""
                size: 17
                color: Kit.Tokens.muted
            }
        }

        // Bottom mark summary bar with live Videos / Overwrite toggles.
        Rectangle {
            objectName: listPane.host.view?.markBarObjectName ?? ""
            x: 14 * listPane.host.unit
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 10 * listPane.host.unit
            width: parent.width - 28 * listPane.host.unit
            height: 44 * listPane.host.unit
            radius: 12 * listPane.host.unit
            color: Kit.Tokens.surfaceRaised
            border.width: 1 * listPane.host.unit
            border.color: ThemeInk.hairline
            CardLine {
                objectName: listPane.host.view?.markBarTextObjectName ?? ""
                anchors.left: parent.left
                anchors.leftMargin: 14 * listPane.host.unit
                anchors.right: togglesRow.left
                anchors.rightMargin: 12 * listPane.host.unit
                anchors.verticalCenter: parent.verticalCenter
                unit: listPane.host.unit
                boardLine: true
                text: listPane.host.view?.markBarText ?? ""
                size: 14
                color: Kit.Tokens.textStrong
                elide: Text.ElideRight
            }
            Row {
                id: togglesRow
                anchors.right: parent.right
                anchors.rightMargin: 10 * listPane.host.unit
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8 * listPane.host.unit
                Repeater {
                    model: listPane.host.view?.toggles ?? []
                    Rectangle {
                        id: togBox
                        required property var modelData
                        objectName: togBox.modelData.objectName ?? ""
                        height: 30 * listPane.host.unit
                        width: togWords.implicitWidth + 22 * listPane.host.unit
                        radius: 15 * listPane.host.unit
                        color: togBox.modelData.on ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                        border.width: togBox.modelData.on ? 0 : 1.5 * listPane.host.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: togWords
                            objectName: togBox.modelData.labelObjectName ?? ""
                            anchors.centerIn: parent
                            unit: listPane.host.unit
                            boardLine: true
                            text: togBox.modelData.label ?? ""
                            size: 13
                            weight: togBox.modelData.on ? Font.DemiBold : Font.Normal
                            color: togBox.modelData.on ? Kit.Tokens.overAccent : Kit.Tokens.muted
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: listPane.host.tool.eclipseActCode(4, togBox.modelData.key ?? "")
                        }
                    }
                }
            }
        }
    }
}
