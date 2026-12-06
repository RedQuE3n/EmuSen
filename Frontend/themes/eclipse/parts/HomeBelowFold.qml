pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme

// Below-fold opaque 2-column panels for Eclipse 2.0 Home: Jump to System and Pinned & Favorites.
Item {
    id: belowFold
    objectName: "homeBelowFold"
    required property real unit
    required property real pixelScale
    required property var controller
    required property var navKeys
    required property color panelFill
    required property color panelBorder
    required property color chipFill
    required property color chipBorder
    required property Item currentTile
    required property Item allGamesChip
    required property Item searchItem
    property Item firstQuickConsole: null
    property Item firstFavMini: null
    readonly property Item firstQuickItem: firstQuickConsole && firstQuickConsole.visible ? firstQuickConsole : (firstFavMini && firstFavMini.visible ? firstFavMini : null)
    readonly property alias browseAllConsolesItem: browseAllConsoles
    readonly property alias openCollectionsLinkItem: openCollectionsLink

    Ink {
        id: ink
    }

    height: 132 * belowFold.unit

    Rectangle {
        id: jumpPanel
        objectName: "homeJumpPanel"
        x: 0
        y: 0
        width: Math.round(parent.width * 0.55)
        height: parent.height
        radius: 17 * belowFold.unit
        color: belowFold.panelFill
        border.width: 1 * belowFold.unit
        border.color: belowFold.panelBorder
        Line {
            id: jumpHeading
            objectName: "homeJumpHeading"
            unit: belowFold.unit
            x: 18 * belowFold.unit
            y: 14 * belowFold.unit
            text: Words.jumpToSystem
            color: Tokens.textStrong
            size: 15
            weight: Font.DemiBold
        }
        Walkable {
            id: browseAllConsoles
            objectName: "homeBrowseConsoles"
            controller: belowFold.controller
            visible: Library.consoles.count > 0
            x: parent.width - 18 * belowFold.unit - width
            y: 12 * belowFold.unit
            width: browseAllConsolesWords.implicitWidth + 16 * belowFold.unit
            height: 26 * belowFold.unit
            Accessible.name: Words.browseAllConsoles(Library.consoles.count)
            onActivated: Actions.openSection(belowFold.navKeys.length > 1 ? belowFold.navKeys[1] : "")
            KeyNavigation.up: belowFold.currentTile ?? (belowFold.allGamesChip && belowFold.allGamesChip.visible ? belowFold.allGamesChip : belowFold.searchItem)
            KeyNavigation.down: belowFold.firstQuickConsole ?? (allSystemsChip.visible ? allSystemsChip : null)
            KeyNavigation.right: openCollectionsLink.visible ? openCollectionsLink : (belowFold.allGamesChip && belowFold.allGamesChip.visible ? belowFold.allGamesChip : null)
            Line {
                id: browseAllConsolesWords
                objectName: "homeBrowseConsolesWords"
                unit: belowFold.unit
                anchors.centerIn: parent
                text: Words.browseAllConsoles(Library.consoles.count)
                color: Tokens.muted
                size: 12.5
                weight: Font.Medium
            }
            FocusRing {
                anchors.fill: parent
                radius: 8 * belowFold.unit
                pixelScale: belowFold.pixelScale
                visible: browseAllConsoles.activeFocus
            }
        }
        Row {
            id: systemChipsRow
            objectName: "homeSystemChips"
            x: 18 * belowFold.unit
            y: 50 * belowFold.unit
            spacing: 10 * belowFold.unit
            Repeater {
                id: quickConsoles
                model: Library.consoles
                onItemAdded: (index, item) => belowFold.firstQuickConsole = index === 0 ? item : belowFold.firstQuickConsole
                Walkable {
                    id: quickConsole
                    required property int index
                    required property string key
                    required property string name
                    required property int count
                    required property real hue
                    readonly property real u: belowFold.unit
                    readonly property real ps: belowFold.pixelScale
                    controller: belowFold.controller
                    objectName: "quickConsole." + quickConsole.index
                    visible: quickConsole.index < 4
                    width: visible ? Math.floor((jumpPanel.width - 36 * quickConsole.u - 40 * quickConsole.u) / 5) : 0
                    height: 64 * quickConsole.u
                    Accessible.name: quickConsole.name
                    onActivated: Actions.openConsole(quickConsole.key)
                    KeyNavigation.up: browseAllConsoles
                    KeyNavigation.left: quickConsole.index > 0 ? quickConsoles.itemAt(quickConsole.index - 1) : null
                    KeyNavigation.right: quickConsole.index + 1 < Math.min(4, quickConsoles.count) ? quickConsoles.itemAt(quickConsole.index + 1) : allSystemsChip
                    Rectangle {
                        anchors.fill: parent
                        radius: 12 * quickConsole.u
                        color: belowFold.chipFill
                        border.width: quickConsole.activeFocus ? 0 : 1 * quickConsole.u
                        border.color: belowFold.chipBorder
                    }
                    PlanetSphere {
                        id: quickSphere
                        unit: quickConsole.u
                        planet: quickConsole.index
                        side: 22
                        pixelScale: quickConsole.ps
                        x: 11 * quickConsole.u
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Column {
                        x: quickSphere.x + quickSphere.width + 9 * quickConsole.u
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(20 * quickConsole.u, quickConsole.width - x - 10 * quickConsole.u)
                        spacing: 2 * quickConsole.u
                        Line {
                            unit: quickConsole.u
                            width: parent.width
                            elide: Text.ElideRight
                            text: quickConsole.name
                            color: Tokens.textStrong
                            size: 13.5
                            weight: Font.DemiBold
                        }
                        Line {
                            unit: quickConsole.u
                            width: parent.width
                            elide: Text.ElideRight
                            family: Tokens.faceCode
                            text: Words.games(quickConsole.count)
                            color: Tokens.muted
                            size: 11
                        }
                    }
                    FocusRing {
                        anchors.fill: parent
                        radius: 12 * quickConsole.u
                        pixelScale: quickConsole.ps
                        visible: quickConsole.visible && quickConsole.activeFocus
                    }
                }
            }
            Walkable {
                id: allSystemsChip
                objectName: "homeAllSystemsChip"
                controller: belowFold.controller
                visible: Library.consoles.count > 0
                width: Math.floor((jumpPanel.width - 36 * belowFold.unit - 40 * belowFold.unit) / 5)
                height: 64 * belowFold.unit
                Accessible.name: Words.allSystemsChip(Library.consoles.count)
                onActivated: Actions.openSection(belowFold.navKeys.length > 1 ? belowFold.navKeys[1] : "")
                KeyNavigation.up: browseAllConsoles
                KeyNavigation.left: quickConsoles.count > 0 ? quickConsoles.itemAt(Math.min(4, quickConsoles.count) - 1) : null
                KeyNavigation.right: belowFold.firstFavMini ?? (openCollectionsLink.visible ? openCollectionsLink : null)
                Rectangle {
                    anchors.fill: parent
                    radius: 12 * belowFold.unit
                    color: belowFold.chipFill
                    border.width: allSystemsChip.activeFocus ? 0 : 1 * belowFold.unit
                    border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.34)
                }
                Rectangle {
                    id: allSysBadge
                    x: 11 * belowFold.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: 24 * belowFold.unit
                    height: 24 * belowFold.unit
                    radius: 12 * belowFold.unit
                    color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.16)
                    Line {
                        unit: belowFold.unit
                        anchors.centerIn: parent
                        text: Words.count(Library.consoles.count)
                        color: Tokens.accent
                        size: 12
                        weight: Font.Bold
                    }
                }
                Column {
                    x: allSysBadge.x + allSysBadge.width + 9 * belowFold.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(20 * belowFold.unit, parent.width - x - 10 * belowFold.unit)
                    spacing: 2 * belowFold.unit
                    Line {
                        objectName: "homeAllSystemsTitle"
                        unit: belowFold.unit
                        width: parent.width
                        elide: Text.ElideRight
                        text: Words.allSystemsChip(Library.consoles.count)
                        color: Tokens.textStrong
                        size: 13.5
                        weight: Font.DemiBold
                    }
                    Line {
                        objectName: "homeAllSystemsSub"
                        unit: belowFold.unit
                        width: parent.width
                        elide: Text.ElideRight
                        family: Tokens.faceCode
                        text: Words.homeConsoleGallery
                        color: Tokens.muted
                        size: 11
                    }
                }
                FocusRing {
                    anchors.fill: parent
                    radius: 12 * belowFold.unit
                    pixelScale: belowFold.pixelScale
                    visible: allSystemsChip.activeFocus
                }
            }
        }
    }

    Rectangle {
        id: favPanel
        objectName: "homeFavPanel"
        x: jumpPanel.width + 20 * belowFold.unit
        y: 0
        width: parent.width - x
        height: parent.height
        radius: 17 * belowFold.unit
        color: belowFold.panelFill
        border.width: 1 * belowFold.unit
        border.color: belowFold.panelBorder
        Row {
            id: favHeadRow
            x: 18 * belowFold.unit
            y: 12 * belowFold.unit
            spacing: 8 * belowFold.unit
            Line {
                objectName: "homeFavHeading"
                unit: belowFold.unit
                anchors.verticalCenter: parent.verticalCenter
                text: Words.pinnedAndFavorites
                color: Tokens.textStrong
                size: 15
                weight: Font.DemiBold
            }
            Repeater {
                id: pinnedBadges
                model: Library.collections
                Rectangle {
                    id: pinBadge
                    required property int index
                    required property string key
                    required property string name
                    required property bool pinned
                    readonly property real u: belowFold.unit
                    visible: pinBadge.pinned && pinBadge.index < 2
                    width: visible ? (pinBadgeWords.implicitWidth + 16 * pinBadge.u) : 0
                    height: visible ? 22 * pinBadge.u : 0
                    radius: height / 2
                    color: Qt.rgba(ink.rose.r, ink.rose.g, ink.rose.b, 0.16)
                    border.width: 1 * pinBadge.u
                    border.color: Qt.rgba(ink.rose.r, ink.rose.g, ink.rose.b, 0.35)
                    TapHandler {
                        onTapped: Actions.openPlace(pinBadge.key)
                    }
                    Line {
                        id: pinBadgeWords
                        unit: pinBadge.u
                        anchors.centerIn: parent
                        text: pinBadge.name
                        color: ink.rose
                        size: 11.5
                        weight: Font.DemiBold
                    }
                }
            }
        }
        Walkable {
            id: openCollectionsLink
            objectName: "homeOpenCollections"
            controller: belowFold.controller
            x: parent.width - 18 * belowFold.unit - width
            y: 12 * belowFold.unit
            width: openColWords.implicitWidth + 16 * belowFold.unit
            height: 26 * belowFold.unit
            Accessible.name: Words.homeOpenCollections
            onActivated: Actions.openSection(belowFold.navKeys.length > 2 ? belowFold.navKeys[2] : "")
            KeyNavigation.left: browseAllConsoles.visible ? browseAllConsoles : null
            KeyNavigation.up: belowFold.allGamesChip && belowFold.allGamesChip.visible ? belowFold.allGamesChip : (belowFold.currentTile ?? belowFold.searchItem)
            KeyNavigation.down: belowFold.firstFavMini ?? (allSystemsChip.visible ? allSystemsChip : null)
            Line {
                id: openColWords
                objectName: "homeOpenCollectionsWords"
                unit: belowFold.unit
                anchors.centerIn: parent
                text: Words.homeOpenCollections
                color: Tokens.muted
                size: 12.5
                weight: Font.Medium
            }
            FocusRing {
                anchors.fill: parent
                radius: 8 * belowFold.unit
                pixelScale: belowFold.pixelScale
                visible: openCollectionsLink.activeFocus
            }
        }
        Row {
            id: favMiniRow
            objectName: "homeFavMiniRow"
            x: 18 * belowFold.unit
            y: 50 * belowFold.unit
            spacing: 10 * belowFold.unit
            Repeater {
                id: favMinis
                model: Library.favourites
                onItemAdded: (index, item) => belowFold.firstFavMini = index === 0 ? item : belowFold.firstFavMini
                Walkable {
                    id: favCard
                    required property int index
                    required property string key
                    required property string title
                    required property string cover
                    required property string hero
                    required property string consoleName
                    readonly property real u: belowFold.unit
                    readonly property real ps: belowFold.pixelScale
                    controller: belowFold.controller
                    objectName: "homeFavCard." + favCard.index
                    visible: favCard.index < 4
                    width: visible ? Math.floor((favPanel.width - 36 * favCard.u - 30 * favCard.u) / 4) : 0
                    height: 64 * favCard.u
                    Accessible.name: favCard.title
                    onActivated: Actions.openPage(favCard.key)
                    KeyNavigation.up: openCollectionsLink
                    KeyNavigation.left: favCard.index > 0 ? favMinis.itemAt(favCard.index - 1) : (allSystemsChip.visible ? allSystemsChip : openCollectionsLink)
                    KeyNavigation.right: favCard.index + 1 < Math.min(4, favMinis.count) ? favMinis.itemAt(favCard.index + 1) : null
                    Rectangle {
                        anchors.fill: parent
                        radius: 11 * favCard.u
                        color: belowFold.chipFill
                        border.width: favCard.activeFocus ? 0 : 1 * favCard.u
                        border.color: belowFold.chipBorder
                    }
                    RoundPicture {
                        id: favThumb
                        x: 8 * favCard.u
                        anchors.verticalCenter: parent.verticalCenter
                        width: 38 * favCard.u
                        height: 50 * favCard.u
                        radius: 6 * favCard.u
                        crop: true
                        pixelScale: favCard.ps
                        source: favCard.visible ? (favCard.cover.length > 0 ? favCard.cover : favCard.hero) : ""
                    }
                    Column {
                        x: favThumb.x + favThumb.width + 8 * favCard.u
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.max(20 * favCard.u, parent.width - x - 8 * favCard.u)
                        spacing: 2 * favCard.u
                        Line {
                            unit: favCard.u
                            width: parent.width
                            elide: Text.ElideRight
                            text: favCard.title
                            color: Tokens.textStrong
                            size: 12.5
                            weight: Font.DemiBold
                        }
                        Line {
                            unit: favCard.u
                            width: parent.width
                            elide: Text.ElideRight
                            text: favCard.consoleName
                            color: Tokens.muted
                            size: 11
                        }
                    }
                    FocusRing {
                        anchors.fill: parent
                        radius: 11 * favCard.u
                        pixelScale: favCard.ps
                        visible: favCard.visible && favCard.activeFocus
                    }
                }
            }
        }
    }
}
