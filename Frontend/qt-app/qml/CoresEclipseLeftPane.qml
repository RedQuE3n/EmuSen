pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Pane 1 (Left) of CoresEclipse: status filters, remaining/installed view toggle, and console selector rail.
Rectangle {
    id: leftPane
    objectName: "coresLeftPane"
    required property var host
    required property var cardsModel

    readonly property int focusedConsoleIndex: leftPane.host.focusedConsoleIndex
    onFocusedConsoleIndexChanged: {
        if (leftPane.focusedConsoleIndex >= 0 && leftPane.focusedConsoleIndex < leftPane.cardsModel.count)
            consoleList.positionViewAtIndex(leftPane.focusedConsoleIndex, ListView.Contain)
    }

    radius: 20 * leftPane.host.unit
    color: ThemeInk.glass
    border.width: 1 * leftPane.host.unit
    border.color: ThemeInk.hairline

    Column {
        anchors.fill: parent
        anchors.margins: 16 * leftPane.host.unit
        spacing: 8 * leftPane.host.unit

        CardLine {
            unit: leftPane.host.unit
            boardLine: true
            text: leftPane.host.labels?.statusFiltersHeading ?? ""
            size: 13
            weight: Font.DemiBold
            spacing: 1.4
            color: Kit.Tokens.muted
        }

        Column {
            id: filterCol
            width: parent.width
            spacing: 5 * leftPane.host.unit
            Repeater {
                model: leftPane.host.view?.filters ?? []
                Rectangle {
                    id: fRow
                    required property int index
                    required property var modelData
                    readonly property bool active: fRow.modelData.active === true
                    readonly property bool focused: leftPane.host.focusZone === 0 && leftPane.host.focusedTopIndex === fRow.index
                    objectName: "filterPill." + (fRow.modelData.key ?? fRow.index)
                    width: filterCol.width
                    height: 36 * leftPane.host.unit
                    radius: 10 * leftPane.host.unit
                    color: fRow.active ? Kit.Tokens.accent : (fRow.focused ? Kit.Tokens.surfaceRaised : "transparent")
                    border.width: fRow.focused ? 2 * leftPane.host.unit : 0
                    border.color: Kit.Tokens.coronaColor
                    CardLine {
                        objectName: "filterWords." + (fRow.modelData.key ?? fRow.index)
                        anchors.left: parent.left
                        anchors.leftMargin: 12 * leftPane.host.unit
                        anchors.right: parent.right
                        anchors.rightMargin: 12 * leftPane.host.unit
                        anchors.verticalCenter: parent.verticalCenter
                        unit: leftPane.host.unit
                        boardLine: true
                        text: fRow.modelData.label ?? ""
                        size: 15
                        weight: fRow.active ? Font.DemiBold : Font.Normal
                        color: fRow.active ? Kit.Tokens.overAccent : (fRow.modelData.attention ? Kit.Tokens.attention : Kit.Tokens.text)
                        elide: Text.ElideRight
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: leftPane.host.tool.eclipseChooseFilter(fRow.modelData.key ?? "")
                    }
                }
            }

            Rectangle {
                objectName: "coresViewButton"
                readonly property bool focused: leftPane.host.focusZone === 0 && leftPane.host.focusedTopIndex === (leftPane.host.view?.filters?.length ?? 0)
                width: filterCol.width
                height: 36 * leftPane.host.unit
                radius: 10 * leftPane.host.unit
                color: leftPane.host.view?.showingRemaining === true ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                border.width: focused ? 2 * leftPane.host.unit : 1 * leftPane.host.unit
                border.color: focused ? Kit.Tokens.coronaColor : ThemeInk.hairline
                CardLine {
                    objectName: "viewLabel"
                    anchors.left: parent.left
                    anchors.leftMargin: 12 * leftPane.host.unit
                    anchors.right: parent.right
                    anchors.rightMargin: 12 * leftPane.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    unit: leftPane.host.unit
                    boardLine: true
                    text: leftPane.host.view?.viewLabel ?? ""
                    size: 14
                    weight: Font.Medium
                    color: Kit.Tokens.textStrong
                    elide: Text.ElideRight
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: leftPane.host.tool.eclipseToggleView()
                }
            }
        }

        CardLine {
            unit: leftPane.host.unit
            boardLine: true
            text: leftPane.host.view?.consolesHeading ?? ""
            size: 13
            weight: Font.DemiBold
            spacing: 1.4
            color: Kit.Tokens.muted
        }

        ListView {
            id: consoleList
            objectName: "coresConsoleList"
            width: parent.width
            height: Math.max(80 * leftPane.host.unit, leftPane.height - filterCol.height - 96 * leftPane.host.unit)
            clip: true
            spacing: 5 * leftPane.host.unit
            boundsBehavior: Flickable.StopAtBounds
            model: leftPane.cardsModel
            delegate: Rectangle {
                id: cRow
                required property int index
                required property var model
                readonly property var item: cRow.model.item
                readonly property bool selected: leftPane.host.focusedConsoleIndex === cRow.index
                readonly property bool focused: leftPane.host.focusZone === 1 && cRow.selected
                objectName: "consoleRow." + cRow.index
                width: consoleList.width
                height: 44 * leftPane.host.unit
                radius: 10 * leftPane.host.unit
                color: cRow.focused ? Kit.Tokens.accent : (cRow.selected ? Kit.Tokens.surfaceRaised : "transparent")
                border.width: cRow.selected && !cRow.focused ? 1.5 * leftPane.host.unit : 0
                border.color: ThemeInk.accentSoft

                Row {
                    anchors.fill: parent
                    anchors.leftMargin: 10 * leftPane.host.unit
                    anchors.rightMargin: 10 * leftPane.host.unit
                    spacing: 9 * leftPane.host.unit

                    Item {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 18 * leftPane.host.unit
                        height: 18 * leftPane.host.unit
                        CardPlanet {
                            anchors.fill: parent
                            visible: (cRow.item.planet ?? -2) >= 0
                            unit: leftPane.host.unit
                            planet: cRow.item.planet ?? 0
                            side: 18
                            glowBlur: 6
                            glowSpread: 1
                            glowAlpha: 0.4
                            pixelScale: leftPane.host.pixelScale
                        }
                        CoresEclipseLibretroMark {
                            anchors.fill: parent
                            visible: (cRow.item.planet ?? -2) === -1
                            unit: leftPane.host.unit
                            side: 18
                            light: cRow.focused ? Kit.Tokens.overAccent : Kit.Tokens.muted
                            dark: cRow.focused ? Kit.Tokens.accent : Kit.Tokens.surface
                        }
                    }

                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 42 * leftPane.host.unit
                        spacing: 1 * leftPane.host.unit
                        CardLine {
                            objectName: "consoleName." + cRow.index
                            width: parent.width
                            unit: leftPane.host.unit
                            boardLine: true
                            text: cRow.item.railTitle ?? ""
                            size: 14.5
                            weight: cRow.selected ? Font.DemiBold : Font.Normal
                            color: cRow.focused ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                            elide: Text.ElideRight
                        }
                        CardLine {
                            objectName: "consoleMaker." + cRow.index
                            width: parent.width
                            unit: leftPane.host.unit
                            boardLine: true
                            text: cRow.item.makerLine ?? ""
                            size: 11
                            color: cRow.focused ? Kit.Tokens.overAccent : Kit.Tokens.muted
                            elide: Text.ElideRight
                        }
                    }

                    Rectangle {
                        visible: (cRow.item.flag ?? "").length > 0
                        anchors.verticalCenter: parent.verticalCenter
                        width: 8 * leftPane.host.unit
                        height: 8 * leftPane.host.unit
                        radius: 4 * leftPane.host.unit
                        color: cRow.item.flagRose ? Kit.Tokens.attention : Kit.Tokens.coronaColor
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        leftPane.host.tool.eclipseFocusZoneCode(1)
                        leftPane.host.tool.eclipseFocusConsole(cRow.item.console ?? "")
                    }
                }
            }
        }
    }
}
