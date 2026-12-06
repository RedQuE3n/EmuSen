pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Left rail: system filters and library game switcher (x: 88, y: 222, w: 236).
Rectangle {
    id: cheatsSystemRail
    objectName: "cheatsSystemRail"
    required property var host

    readonly property int zoneCode: cheatsSystemRail.host.zoneCode
    readonly property int sysRailCursor: cheatsSystemRail.host.sysRailCursor
    readonly property int gameRailCursor: cheatsSystemRail.host.gameRailCursor
    onZoneCodeChanged: {
        if (cheatsSystemRail.zoneCode === 0 && cheatsSystemRail.sysRailCursor >= 0 && cheatsSystemRail.sysRailCursor < cheatsSysList.count)
            cheatsSysList.positionViewAtIndex(cheatsSystemRail.sysRailCursor, ListView.Contain)
        else if (cheatsSystemRail.zoneCode === 1 && cheatsSystemRail.gameRailCursor >= 0 && cheatsSystemRail.gameRailCursor < cheatsGamesList.count)
            cheatsGamesList.positionViewAtIndex(cheatsSystemRail.gameRailCursor, ListView.Contain)
    }
    onSysRailCursorChanged: {
        if (cheatsSystemRail.sysRailCursor >= 0 && cheatsSystemRail.sysRailCursor < cheatsSysList.count)
            cheatsSysList.positionViewAtIndex(cheatsSystemRail.sysRailCursor, ListView.Contain)
    }
    onGameRailCursorChanged: {
        if (cheatsSystemRail.gameRailCursor >= 0 && cheatsSystemRail.gameRailCursor < cheatsGamesList.count)
            cheatsGamesList.positionViewAtIndex(cheatsSystemRail.gameRailCursor, ListView.Contain)
    }

    component RailList: ListView {
        x: -6 * cheatsSystemRail.host.unit
        width: parent.width + 12 * cheatsSystemRail.host.unit
        topMargin: 6 * cheatsSystemRail.host.unit
        bottomMargin: 6 * cheatsSystemRail.host.unit
        leftMargin: 6 * cheatsSystemRail.host.unit
        rightMargin: 6 * cheatsSystemRail.host.unit
        spacing: 6 * cheatsSystemRail.host.unit
        clip: true
        boundsBehavior: Flickable.StopAtBounds
    }

    component RailTile: Item {
        id: tile
        property bool focused: false
        property bool highlighted: false
        property real tileRadius: 10 * cheatsSystemRail.host.unit
        property real activeBorderAlpha: 0.5
        property real ringBlur: 20 * cheatsSystemRail.host.unit
        property real ringSpread: 3 * cheatsSystemRail.host.unit
        signal activated()

        Kit.FocusRing {
            anchors.fill: parent
            visible: tile.focused
            radius: tile.tileRadius
            gap: 2 * cheatsSystemRail.host.unit
            thickness: 2 * cheatsSystemRail.host.unit
            glowColor: Kit.Tokens.glowColor
            glowBlur: tile.ringBlur
            glowSpread: tile.ringSpread
            pixelScale: cheatsSystemRail.host.pixelScale
        }

        Rectangle {
            anchors.fill: parent
            radius: tile.tileRadius
            color: tile.highlighted ? Qt.alpha(cheatsSystemRail.host.coronaColor, 0.14) : cheatsSystemRail.host.raisedColor
            border.width: tile.focused ? 1.5 * cheatsSystemRail.host.unit : 1 * cheatsSystemRail.host.unit
            border.color: tile.focused ? cheatsSystemRail.host.coronaColor : (tile.highlighted ? Qt.alpha(cheatsSystemRail.host.coronaColor, tile.activeBorderAlpha) : cheatsSystemRail.host.hairlineColor)
        }

        MouseArea {
            anchors.fill: parent
            z: 1
            cursorShape: Qt.PointingHandCursor
            onClicked: tile.activated()
        }
    }

    x: 88 * host.unit
    y: 222 * host.unit
    width: 236 * host.unit
    height: parent.height - 222 * host.unit - 94 * host.unit
    radius: 20 * host.unit
    color: host.cardColor
    border.width: 1 * host.unit
    border.color: host.hairlineColor

    Column {
        anchors.fill: parent
        anchors.margins: 14 * cheatsSystemRail.host.unit
        spacing: 10 * cheatsSystemRail.host.unit

        CardLine {
            unit: cheatsSystemRail.host.unit
            boardLine: true
            text: cheatsSystemRail.host.view?.ui?.systemsHeading ?? ""
            size: 12
            weight: Font.DemiBold
            spacing: 1.8
            color: cheatsSystemRail.host.dimColor
        }

        RailList {
            id: cheatsSysList
            objectName: "cheatsSysList"
            height: Math.min(204 * cheatsSystemRail.host.unit, Math.max(46 * cheatsSystemRail.host.unit, cheatsSysList.count * 40 * cheatsSystemRail.host.unit + 12 * cheatsSystemRail.host.unit))
            model: cheatsSystemRail.host.view?.systemFilters ?? []
            delegate: RailTile {
                id: sysBtn
                required property int index
                required property var modelData
                objectName: sysBtn.modelData.objectName ?? ""
                width: cheatsSysList.width - 12 * cheatsSystemRail.host.unit
                height: 34 * cheatsSystemRail.host.unit
                focused: cheatsSystemRail.host.zoneCode === 0 && cheatsSystemRail.host.ringAllowed && sysBtn.index === cheatsSystemRail.host.sysRailCursor
                highlighted: sysBtn.modelData.active === true
                onActivated: cheatsSystemRail.host.tool.eclipseActCode(31, sysBtn.modelData.id ?? "")

                Row {
                    anchors.fill: parent
                    anchors.leftMargin: 10 * cheatsSystemRail.host.unit
                    anchors.rightMargin: 10 * cheatsSystemRail.host.unit
                    spacing: 6 * cheatsSystemRail.host.unit
                    CardLine {
                        width: parent.width - sysCntLine.implicitWidth - 6 * cheatsSystemRail.host.unit
                        anchors.verticalCenter: parent.verticalCenter
                        unit: cheatsSystemRail.host.unit
                        boardLine: true
                        text: sysBtn.modelData.displayLabel ?? ""
                        size: 13
                        weight: sysBtn.highlighted ? Font.DemiBold : Font.Normal
                        color: sysBtn.highlighted ? cheatsSystemRail.host.inkColor : cheatsSystemRail.host.mutedColor
                        elide: Text.ElideRight
                    }
                    CardLine {
                        id: sysCntLine
                        anchors.verticalCenter: parent.verticalCenter
                        unit: cheatsSystemRail.host.unit
                        boardLine: true
                        text: String(sysBtn.modelData.count ?? 0)
                        family: Kit.Tokens.faceCode
                        size: 12
                        color: sysBtn.highlighted ? cheatsSystemRail.host.coronaColor : cheatsSystemRail.host.dimColor
                    }
                }
            }
        }

        Rectangle {
            width: parent.width
            height: 1
            color: cheatsSystemRail.host.hairlineColor
        }

        CardLine {
            unit: cheatsSystemRail.host.unit
            boardLine: true
            text: cheatsSystemRail.host.view?.ui?.gamesHeading ?? ""
            size: 12
            weight: Font.DemiBold
            spacing: 1.8
            color: cheatsSystemRail.host.dimColor
        }

        RailList {
            id: cheatsGamesList
            objectName: "cheatsGamesList"
            height: Math.max(80 * cheatsSystemRail.host.unit, parent.height - cheatsSysList.height - 76 * cheatsSystemRail.host.unit)
            model: cheatsSystemRail.host.view?.gamesStrip ?? []
            delegate: RailTile {
                id: gameSwitchItem
                required property int index
                required property var modelData
                objectName: gameSwitchItem.modelData.objectName ?? ""
                width: cheatsGamesList.width - 12 * cheatsSystemRail.host.unit
                height: 50 * cheatsSystemRail.host.unit
                tileRadius: 12 * cheatsSystemRail.host.unit
                activeBorderAlpha: 0.55
                ringBlur: 22 * cheatsSystemRail.host.unit
                ringSpread: 4 * cheatsSystemRail.host.unit
                focused: cheatsSystemRail.host.zoneCode === 1 && cheatsSystemRail.host.ringAllowed && gameSwitchItem.index === cheatsSystemRail.host.gameRailCursor
                highlighted: gameSwitchItem.modelData.selected === true
                onActivated: cheatsSystemRail.host.tool.eclipseActCode(32, gameSwitchItem.modelData.path ?? "")

                Column {
                    anchors.fill: parent
                    anchors.leftMargin: 10 * cheatsSystemRail.host.unit
                    anchors.rightMargin: 10 * cheatsSystemRail.host.unit
                    anchors.topMargin: 7 * cheatsSystemRail.host.unit
                    spacing: 2 * cheatsSystemRail.host.unit
                    CardLine {
                        width: parent.width
                        unit: cheatsSystemRail.host.unit
                        boardLine: true
                        text: gameSwitchItem.modelData.title ?? ""
                        size: 13.5
                        weight: gameSwitchItem.highlighted ? Font.DemiBold : Font.Normal
                        color: gameSwitchItem.highlighted ? cheatsSystemRail.host.inkColor : cheatsSystemRail.host.mutedColor
                        elide: Text.ElideRight
                    }
                    CardLine {
                        width: parent.width
                        unit: cheatsSystemRail.host.unit
                        boardLine: true
                        text: gameSwitchItem.modelData.countLine ?? ""
                        family: Kit.Tokens.faceCode
                        size: 11.5
                        color: gameSwitchItem.highlighted ? cheatsSystemRail.host.coronaColor : cheatsSystemRail.host.dimColor
                        elide: Text.ElideRight
                    }
                }
            }
        }
    }
}
