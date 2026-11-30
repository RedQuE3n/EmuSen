pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme
import "../parts"

// Eclipse 2.0 Unified Library: L2/R2 console ribbon, 5-mode toggle (Consoles | 2D | 3D | Mix | List), left A-Z rail, right preview pane, and empty onboarding CTAs.
ThemeScreen {
    id: screen
    objectName: "gridScreen"
    role: ThemeScreen.Games
    focusItems: [
        root.noLibrary ? onboardFolderBtn : (root.inConsoles ? consoleCards.itemAt(0) : (root.inList ? (listCells.count > 0 ? listCells : emptyFilterBtn) : (cells.count > 0 ? cells : emptyFilterBtn)))
    ]
    component Cell: Walkable {
        required property int index
        required property string key
        required property string title
        required property string cover
        required property string hero
        required property string box3d
        required property string miximage
        required property string consoleName
        required property real consoleHue
        required property int year
        required property string genre
        required property bool favourite
        required property bool played
        required property string lastPlayedWords
        required property int statesCount
        required property int discCount
        required property bool patched
    }
    NormalizedCanvas {
        id: canvas
        objectName: "gridCanvas"
        FocusScope {
            id: root
            objectName: "grid"
            anchors.fill: parent
            focus: true
            readonly property real px: board.unit
            readonly property real margin: 72 * root.px
            readonly property real previewWidth: 456 * root.px
            readonly property real railWidth: 34 * root.px
            readonly property real workTop: 238 * root.px
            readonly property real workFoot: 1084 * root.px
            readonly property real workHeight: root.workFoot - root.workTop
            readonly property real gridX: root.margin + root.railWidth + 14 * root.px
            readonly property real gridRight: root.margin + root.previewWidth + 22 * root.px
            readonly property real gridWidth: Math.max(240 * root.px, root.width - root.gridX - root.gridRight)
            readonly property real tileGap: 16 * root.px
            readonly property int columns: Math.max(2, Math.floor((root.gridWidth + root.tileGap) / (236 * root.px + root.tileGap)))
            readonly property real tileWidth: Math.floor(root.gridWidth / root.columns) - root.tileGap
            readonly property real tileHeight: Math.round(root.tileWidth * 1.24)
            readonly property int rowsShown: Math.max(1, Math.floor((root.workHeight + root.tileGap) / (root.tileHeight + root.tileGap)))
            readonly property real rowsHeight: root.rowsShown * (root.tileHeight + root.tileGap) - root.tileGap
            readonly property real reach: 28 * root.px
            // 0 = Consoles, 1 = 2D Box, 2 = 3D Box, 3 = Miximage, 4 = List
            property int viewMode: 1
            property int consoleIndex: 0
            property int filterAt: 0
            property bool previewMuted: true
            property string startWords
            property string pageWords
            property string backWords
            property string letterWords
            readonly property bool inConsoles: root.viewMode === 0
            readonly property bool inList: root.viewMode === 4
            readonly property bool noLibrary: !root.inConsoles && Library.consoles.count === 0 && cells.count === 0 && !Browse.searched
            readonly property var focusedCell: root.inList ? listCells.currentItem : cells.currentItem
            readonly property bool factsHere: root.focusedCell !== null && Browse.factsKey === root.focusedCell.key
            readonly property string focusedYear: root.focusedCell && root.focusedCell.year > 0 ? String(root.focusedCell.year) : (root.factsHere ? Browse.year : "")
            readonly property string focusedArt: root.focusedCell ? (root.focusedCell.hero.length > 0 ? root.focusedCell.hero : (root.focusedCell.miximage.length > 0 ? root.focusedCell.miximage : root.focusedCell.cover)) : ""
            readonly property var selectedConsole: consoleCards.count > 0 ? consoleCards.itemAt(Math.min(root.consoleIndex, consoleCards.count - 1)) : null
            readonly property var gamesHelp: Help.entries(Browse.searched ? Help.SectionSearched : Help.Section, { games: true })
            readonly property color successInk: "#45C49E"
            readonly property color successBg: Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.16)
            readonly property color roseBg: Qt.rgba(243 / 255, 201 / 255, 210 / 255, 0.16)
            readonly property color glassStroke: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 56 / 255)
            Board {
                id: board
                designHeight: canvas.designHeight
            }
            Ink {
                id: ink
            }
            GamesInk {
                id: own
            }
            ArtHues {
                id: hues
                key: root.focusedCell ? root.focusedCell.key : ""
                consoleHue: root.focusedCell ? root.focusedCell.consoleHue : NaN
            }
            FieldInk {
                id: field0
                board: ink.field0
                hue: root.inConsoles && root.selectedConsole ? Qt.color(root.selectedConsole.glow).hslHue * 360 : (hues.hues.length > 0 ? hues.hues[0] : NaN)
            }
            FieldInk {
                id: field1
                board: ink.field1
                hue: root.inConsoles && root.selectedConsole ? Qt.color(root.selectedConsole.glow).hslHue * 360 : (hues.hues.length > 1 ? hues.hues[1] : NaN)
            }
            // Eclipse 2.0 atmospheric backdrop with ambient fanart wash and readability vignette.
            Backdrop {
                objectName: "gamesBackdrop"
                readonly property bool backdrop: true
                anchors.fill: parent
                ground: ink.ground
                pixelScale: canvas.unit
                fields: [
                    BackdropField {
                        x: 760 * root.px
                        y: -180 * root.px
                        width: 960 * root.px
                        height: 820 * root.px
                        color: root.noLibrary ? "transparent" : field0.color
                        blur: 130 * root.px
                        opacity: 0.28
                    },
                    BackdropField {
                        x: 1180 * root.px
                        y: 440 * root.px
                        width: 860 * root.px
                        height: 820 * root.px
                        color: root.noLibrary ? "transparent" : field1.color
                        blur: 140 * root.px
                        opacity: 0.24
                    }
                ]
            }
            RoundPicture {
                objectName: "gamesFanartBackdrop"
                readonly property bool backdrop: true
                visible: !root.noLibrary && !root.inConsoles && root.focusedArt.length > 0
                x: parent.width * 0.28
                y: 0
                width: parent.width * 0.72
                height: parent.height * 0.78
                opacity: 0.24
                crop: true
                radius: 0
                pixelScale: canvas.unit
                source: visible ? root.focusedArt : ""
            }
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: ink.ground }
                    GradientStop { position: 0.56; color: Qt.rgba(ink.ground.r, ink.ground.g, ink.ground.b, 0.92) }
                    GradientStop { position: 1.0; color: Qt.rgba(ink.ground.r, ink.ground.g, ink.ground.b, 0.62) }
                }
            }
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: ink.ground }
                    GradientStop { position: 0.18; color: "transparent" }
                    GradientStop { position: 0.74; color: "transparent" }
                    GradientStop { position: 1.0; color: ink.ground }
                }
            }
            Frame {
                id: frame
                anchors.fill: parent
                surfaceDrawn: false
                padFamily: Device.family
                helpShown: false
                focus: true
                controller.navigationShown: false
                help: Help.entries(Browse.searched ? Help.SectionSearched : Help.Section, { letters: true })
                Connections {
                    target: frame.controller
                    function onBackDeclined() { Actions.back() }
                    function onActionInvoked(key) { Actions.act(key) }
                }
                Repeater {
                    model: frame.help
                    Item {
                        id: declared
                        required property int button
                        required property string label
                        Binding { when: declared.button === PadGlyph.Screensaver; target: root; property: "pageWords"; value: declared.label }
                        Binding { when: declared.button === PadGlyph.Back; target: root; property: "backWords"; value: declared.label }
                        Binding { when: declared.button === PadGlyph.First; target: root; property: "letterWords"; value: declared.label }
                    }
                }
                Repeater {
                    model: root.gamesHelp
                    Item {
                        id: named
                        required property int button
                        required property string label
                        Binding { when: named.button === PadGlyph.Accept; target: root; property: "startWords"; value: named.label }
                    }
                }
                Item {
                    x: -frame.safeX
                    y: -frame.safeY
                    width: root.width
                    height: root.height
                    // Global 4-tab top header.
                    Brand {
                        id: brand
                        objectName: "gamesBrand"
                        unit: root.px
                        named: true
                        x: root.margin
                        y: 62 * root.px - height / 2
                    }
                    Nav {
                        id: nav
                        unit: root.px
                        controller: frame.controller
                        x: brand.x + brand.width + 52 * root.px
                        y: 62 * root.px - height / 2
                    }
                    Status {
                        id: status
                        objectName: "gamesStatus"
                        unit: root.px
                        controller: frame.controller
                        searchable: true
                        battery: true
                        glassColor: ink.glass
                        pixelScale: canvas.unit
                        x: root.width - root.margin - width
                        y: 62 * root.px - height / 2
                        below: ribbonConsolesChip
                    }
                    // L2 / R2 Console Ribbon matching Pilot v2-library-consoles.png.
                    Item {
                        id: consoleRibbon
                        objectName: "gamesConsoleRibbon"
                        x: root.margin
                        y: 112 * root.px
                        width: root.width - 2 * root.margin
                        height: 44 * root.px
                        Item {
                            id: ribbonPrev
                            objectName: "gamesRibbonPrev"
                            x: 0
                            anchors.verticalCenter: parent.verticalCenter
                            width: 44 * root.px
                            height: 36 * root.px
                            TapHandler {
                                onTapped: Actions.stepSection(-1)
                            }
                            Rectangle {
                                anchors.fill: parent
                                radius: 10 * root.px
                                color: ink.glass
                                border.width: 1 * root.px
                                border.color: ink.plateEdge
                            }
                            Glyph {
                                unit: root.px
                                anchors.centerIn: parent
                                button: PadGlyph.First
                                wordSize: 13
                                ink: Tokens.muted
                            }
                        }
                        Item {
                            id: ribbonViewport
                            objectName: "gamesRibbonFlick"
                            x: ribbonPrev.width + 10 * root.px
                            y: 0
                            width: parent.width - ribbonPrev.width - ribbonNext.width - 20 * root.px
                            height: parent.height
                            clip: true
                            Row {
                                id: ribbonRow
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 10 * root.px
                                Walkable {
                                    id: ribbonConsolesChip
                                    objectName: "gamesRibbonConsoles"
                                    controller: frame.controller
                                    height: 38 * root.px
                                    width: rcRow.implicitWidth + 28 * root.px
                                    Accessible.name: Words.desktopConsolesHeading
                                    onActivated: root.viewMode = 0
                                    KeyNavigation.right: ribbonAllChip.visible ? ribbonAllChip : null
                                    KeyNavigation.up: status.search
                                    KeyNavigation.down: root.noLibrary ? onboardFolderBtn : filterCyclePill
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: height / 2
                                        color: root.inConsoles ? Tokens.accent : ink.glass
                                        border.width: root.inConsoles ? 0 : 1 * root.px
                                        border.color: ink.plateEdge
                                    }
                                    Row {
                                        id: rcRow
                                        anchors.centerIn: parent
                                        spacing: 8 * root.px
                                        Line {
                                            unit: root.px
                                            text: Words.desktopConsolesHeading
                                            color: root.inConsoles ? Tokens.overAccent : Tokens.text
                                            size: 14
                                            weight: Font.DemiBold
                                        }
                                        Line {
                                            unit: root.px
                                            text: Words.count(Library.consoles.count)
                                            color: root.inConsoles ? Tokens.overAccent : Tokens.muted
                                            size: 13
                                        }
                                    }
                                    FocusRing { anchors.fill: parent; radius: height / 2; visible: ribbonConsolesChip.activeFocus }
                                }
                                Walkable {
                                    id: ribbonAllChip
                                    objectName: "gamesRibbonAll"
                                    controller: frame.controller
                                    visible: ribbonAllChip.x + ribbonAllChip.width <= ribbonViewport.width
                                    readonly property bool active: !root.inConsoles && Browse.kind === Library.shelves.count ? false : (!root.inConsoles && Browse.section === Library.section)
                                    height: 38 * root.px
                                    width: raRow.implicitWidth + 28 * root.px
                                    Accessible.name: Words.desktopAllGamesLabel
                                    onActivated: {
                                        if (root.inConsoles)
                                            root.viewMode = 1
                                        Actions.openSection(nav.keys.length > 1 ? nav.keys[1] : "")
                                    }
                                    KeyNavigation.left: ribbonConsolesChip
                                    KeyNavigation.right: (ribbonSystems.count > 0 && ribbonSystems.itemAt(0)?.shown) ? ribbonSystems.itemAt(0).button : null
                                    KeyNavigation.up: status.search
                                    KeyNavigation.down: root.noLibrary ? onboardFolderBtn : filterCyclePill
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: height / 2
                                        color: !root.inConsoles && Browse.section === (nav.keys.length > 1 ? nav.keys[1] : "") ? Tokens.accent : ink.glass
                                        border.width: 1 * root.px
                                        border.color: ink.plateEdge
                                    }
                                    Row {
                                        id: raRow
                                        anchors.centerIn: parent
                                        spacing: 8 * root.px
                                        Line {
                                            unit: root.px
                                            text: Words.desktopAllGamesLabel
                                            color: !root.inConsoles && Browse.section === (nav.keys.length > 1 ? nav.keys[1] : "") ? Tokens.overAccent : Tokens.text
                                            size: 14
                                            weight: Font.DemiBold
                                        }
                                        Line {
                                            unit: root.px
                                            text: Words.count(Library.gameCount)
                                            color: !root.inConsoles && Browse.section === (nav.keys.length > 1 ? nav.keys[1] : "") ? Tokens.overAccent : Tokens.muted
                                            size: 13
                                        }
                                    }
                                    FocusRing { anchors.fill: parent; radius: height / 2; visible: ribbonAllChip.activeFocus }
                                }
                                Repeater {
                                    id: ribbonSystems
                                    model: Library.consoles
                                    Item {
                                        id: sysSlot
                                        required property int index
                                        required property string key
                                        required property string name
                                        required property int count
                                        readonly property alias button: sysChip
                                        readonly property bool shown: sysChip.visible
                                        height: 38 * root.px
                                        width: sysChip.chipWidth
                                        Walkable {
                                            id: sysChip
                                            readonly property real chipWidth: sysChipRow.implicitWidth + 24 * root.px
                                            readonly property bool active: !root.inConsoles && Browse.section === sysSlot.key
                                            objectName: "gamesRibbonConsole." + sysSlot.index
                                            controller: frame.controller
                                            visible: sysSlot.x + sysSlot.width <= ribbonViewport.width
                                            height: sysSlot.height
                                            width: sysChip.chipWidth
                                            Accessible.name: Words.line([sysSlot.name, Words.count(sysSlot.count)])
                                            onActivated: {
                                                if (root.inConsoles)
                                                    root.viewMode = 1
                                                Actions.openConsole(sysSlot.key)
                                            }
                                            KeyNavigation.left: (ribbonSystems && sysSlot.index > 0) ? (ribbonSystems.itemAt(sysSlot.index - 1)?.button ?? ribbonAllChip) : ribbonAllChip
                                            KeyNavigation.right: (ribbonSystems && sysSlot.index + 1 < ribbonSystems.count && ribbonSystems.itemAt(sysSlot.index + 1)?.shown) ? ribbonSystems.itemAt(sysSlot.index + 1).button : null
                                            KeyNavigation.up: status.search
                                            KeyNavigation.down: root.noLibrary ? onboardFolderBtn : filterCyclePill
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: height / 2
                                                color: sysChip.active ? Tokens.accent : ink.glass
                                                border.width: sysChip.active ? 0 : 1 * root.px
                                                border.color: ink.plateEdge
                                            }
                                            Row {
                                                id: sysChipRow
                                                anchors.centerIn: parent
                                                spacing: 7 * root.px
                                                PlanetSphere {
                                                    unit: root.px
                                                    planet: sysSlot.index
                                                    side: 15
                                                    pixelScale: canvas.unit
                                                    anchors.verticalCenter: parent.verticalCenter
                                                }
                                                Line {
                                                    unit: root.px
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: sysSlot.name
                                                    color: sysChip.active ? Tokens.overAccent : Tokens.text
                                                    size: 14
                                                    weight: sysChip.active ? Font.DemiBold : Font.Medium
                                                }
                                                Line {
                                                    unit: root.px
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: Words.count(sysSlot.count)
                                                    color: sysChip.active ? Tokens.overAccent : Tokens.muted
                                                    size: 12
                                                }
                                            }
                                            FocusRing { anchors.fill: parent; radius: height / 2; visible: sysChip.activeFocus }
                                        }
                                    }
                                }
                            }
                        }
                        Item {
                            id: ribbonNext
                            objectName: "gamesRibbonNext"
                            x: parent.width - width
                            anchors.verticalCenter: parent.verticalCenter
                            width: 44 * root.px
                            height: 36 * root.px
                            TapHandler {
                                onTapped: Actions.stepSection(1)
                            }
                            Rectangle {
                                anchors.fill: parent
                                radius: 10 * root.px
                                color: ink.glass
                                border.width: 1 * root.px
                                border.color: ink.plateEdge
                            }
                            Glyph {
                                unit: root.px
                                anchors.centerIn: parent
                                button: PadGlyph.Last
                                wordSize: 13
                                ink: Tokens.muted
                            }
                        }
                    }
                    // Utility Bar: Filter, Genre, Sort, List Options on left; 5-mode segmented toggle + Console Options on right.
                    Item {
                        id: utilityBar
                        objectName: "gamesUtilityBar"
                        visible: !root.noLibrary
                        x: root.margin
                        y: 170 * root.px
                        width: root.width - 2 * root.margin
                        height: 44 * root.px
                        // Track filters from Browse.filters so cycling works cleanly across all 7 quick filters.
                        Repeater {
                            id: filterItems
                            model: Browse.filters
                            Item {
                                id: fItem
                                required property int index
                                required property string key
                                required property string name
                                required property string chip
                                objectName: "gamesFilterItem." + fItem.index
                                Binding {
                                    when: fItem.key === Browse.filter
                                    target: root
                                    property: "filterAt"
                                    value: fItem.index
                                }
                            }
                        }
                        Row {
                            id: filterGroup
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10 * root.px
                            Walkable {
                                id: filterCyclePill
                                objectName: "gamesFilterCycle"
                                controller: frame.controller
                                height: 38 * root.px
                                width: Math.min(220 * root.px, filterCycleTxt.implicitWidth + 28 * root.px)
                                Accessible.name: filterCycleTxt.text
                                onActivated: {
                                    if (filterItems.count > 0) {
                                        const nextIdx = (root.filterAt + 1) % filterItems.count
                                        const item = filterItems.itemAt(nextIdx)
                                        if (item)
                                            Actions.setFilter(item.key)
                                    }
                                }
                                KeyNavigation.right: genrePill.visible ? genrePill : sortPill
                                KeyNavigation.up: ribbonConsolesChip
                                KeyNavigation.down: root.inConsoles ? consoleGrid : (root.inList ? (listCells.count > 0 ? listCells : emptyFilterBtn) : (cells.count > 0 ? cells : emptyFilterBtn))
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 10 * root.px
                                    color: ink.glass
                                    border.width: 1 * root.px
                                    border.color: ink.plateEdge
                                }
                                Line {
                                    id: filterCycleTxt
                                    objectName: "gamesFilterCycleWords"
                                    unit: root.px
                                    x: 14 * root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 28 * root.px
                                    elide: Text.ElideRight
                                    text: filterItems.count > 0 && filterItems.itemAt(root.filterAt) ? filterItems.itemAt(root.filterAt).name : Words.consoleShows[0]
                                    color: Tokens.text
                                    size: 14
                                    weight: Font.Medium
                                }
                                FocusRing { anchors.fill: parent; radius: 10 * root.px; visible: filterCyclePill.activeFocus }
                            }
                            Walkable {
                                id: genrePill
                                objectName: "gamesGenre"
                                visible: Browse.genres.count > 1
                                controller: frame.controller
                                height: 38 * root.px
                                width: Math.min(200 * root.px, genreWords.implicitWidth + 28 * root.px)
                                Accessible.name: genreWords.text
                                onActivated: Actions.stepGenre(1)
                                KeyNavigation.left: filterCyclePill
                                KeyNavigation.right: sortPill
                                KeyNavigation.up: ribbonConsolesChip
                                KeyNavigation.down: root.inConsoles ? consoleGrid : (root.inList ? (listCells.count > 0 ? listCells : emptyFilterBtn) : (cells.count > 0 ? cells : emptyFilterBtn))
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 10 * root.px
                                    color: Browse.genreFilter.length > 0 ? Tokens.accent : ink.glass
                                    border.width: Browse.genreFilter.length > 0 ? 0 : 1 * root.px
                                    border.color: ink.plateEdge
                                }
                                Line {
                                    id: genreWords
                                    objectName: "gamesGenreWords"
                                    unit: root.px
                                    x: 14 * root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 28 * root.px
                                    elide: Text.ElideRight
                                    text: Words.line([Words.desktopFactGenre, Browse.genreFilter.length > 0 ? Browse.genreFilter : Words.consoleShows[0]])
                                    color: Browse.genreFilter.length > 0 ? Tokens.overAccent : Tokens.text
                                    size: 14
                                    weight: Font.Medium
                                }
                                FocusRing { anchors.fill: parent; radius: 10 * root.px; visible: genrePill.activeFocus }
                            }
                            Walkable {
                                id: sortPill
                                objectName: "gamesSort"
                                visible: !root.noLibrary
                                controller: frame.controller
                                height: 38 * root.px
                                width: Math.min(280 * root.px, sortWords.implicitWidth + 28 * root.px)
                                Accessible.name: sortWords.text
                                onActivated: Actions.stepSort(1)
                                KeyNavigation.left: genrePill.visible ? genrePill : filterCyclePill
                                KeyNavigation.right: listOptionsPill
                                KeyNavigation.up: ribbonConsolesChip
                                KeyNavigation.down: root.inConsoles ? consoleGrid : (root.inList ? (listCells.count > 0 ? listCells : emptyFilterBtn) : (cells.count > 0 ? cells : emptyFilterBtn))
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 10 * root.px
                                    color: ink.glass
                                    border.width: 1 * root.px
                                    border.color: ink.plateEdge
                                }
                                Line {
                                    id: sortWords
                                    objectName: "gamesSortWords"
                                    unit: root.px
                                    x: 14 * root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 28 * root.px
                                    elide: Text.ElideRight
                                    text: Browse.sortLine.length > 0 ? Browse.sortLine : Words.desktopSortLabel
                                    color: Tokens.text
                                    size: 14
                                    weight: Font.Medium
                                }
                                FocusRing { anchors.fill: parent; radius: 10 * root.px; visible: sortPill.activeFocus }
                            }
                            Walkable {
                                id: listOptionsPill
                                objectName: "gamesListOptions"
                                controller: frame.controller
                                height: 38 * root.px
                                width: listOptRow.implicitWidth + 26 * root.px
                                Accessible.name: Words.places
                                onActivated: frame.controller.offer(PadGlyph.Options)
                                KeyNavigation.left: sortPill
                                KeyNavigation.right: modeToggle0
                                KeyNavigation.up: ribbonConsolesChip
                                KeyNavigation.down: root.inConsoles ? consoleGrid : (root.inList ? (listCells.count > 0 ? listCells : emptyFilterBtn) : (cells.count > 0 ? cells : emptyFilterBtn))
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 10 * root.px
                                    color: ink.glass
                                    border.width: 1 * root.px
                                    border.color: ink.plateEdge
                                }
                                Row {
                                    id: listOptRow
                                    anchors.centerIn: parent
                                    spacing: 8 * root.px
                                    Glyph {
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        button: PadGlyph.Options
                                        side: 22
                                        wordSize: 11
                                        padding: 6
                                        ink: Tokens.muted
                                    }
                                    Line {
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: Words.desktopConsoleOptionsLabel
                                        color: Tokens.text
                                        size: 13
                                        weight: Font.Medium
                                    }
                                }
                                FocusRing { anchors.fill: parent; radius: 10 * root.px; visible: listOptionsPill.activeFocus }
                            }
                        }
                        // Right side: 5-mode segmented toggle (Consoles | 2D Box | 3D Box | Miximage | List) + Console Options button.
                        Row {
                            id: viewControls
                            x: parent.width - width
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10 * root.px
                            Rectangle {
                                id: segBox
                                objectName: "gamesViewToggle"
                                height: 38 * root.px
                                width: segRow.implicitWidth + 8 * root.px
                                radius: 10 * root.px
                                color: ink.glass
                                border.width: 1 * root.px
                                border.color: ink.plateEdge
                                component ModeTab: Walkable {
                                    id: mtab
                                    required property int modeIndex
                                    required property string labelText
                                    readonly property bool active: root.viewMode === mtab.modeIndex
                                    controller: frame.controller
                                    height: 30 * root.px
                                    width: mtabTxt.implicitWidth + 20 * root.px
                                    Accessible.name: mtab.labelText
                                    onActivated: root.viewMode = mtab.modeIndex
                                    KeyNavigation.up: ribbonConsolesChip
                                    KeyNavigation.down: root.inConsoles ? consoleGrid : (root.inList ? (listCells.count > 0 ? listCells : emptyFilterBtn) : (cells.count > 0 ? cells : emptyFilterBtn))
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: 7 * root.px
                                        color: mtab.active ? Tokens.accent : "transparent"
                                    }
                                    Line {
                                        id: mtabTxt
                                        unit: root.px
                                        anchors.centerIn: parent
                                        text: mtab.labelText
                                        color: mtab.active ? Tokens.overAccent : Tokens.muted
                                        size: 13
                                        weight: mtab.active ? Font.DemiBold : Font.Medium
                                    }
                                    FocusRing { anchors.fill: parent; radius: 7 * root.px; visible: mtab.activeFocus }
                                }
                                Row {
                                    id: segRow
                                    anchors.centerIn: parent
                                    spacing: 4 * root.px
                                    ModeTab { id: modeToggle0; objectName: "gamesModeConsoles"; modeIndex: 0; labelText: Words.desktopConsolesHeading; KeyNavigation.left: listOptionsPill; KeyNavigation.right: modeToggle1 }
                                    ModeTab { id: modeToggle1; objectName: "gamesMode2d"; modeIndex: 1; labelText: Words.bigPictureArtModes[0]; KeyNavigation.left: modeToggle0; KeyNavigation.right: modeToggle2 }
                                    ModeTab { id: modeToggle2; objectName: "gamesMode3d"; modeIndex: 2; labelText: Words.bigPictureArtModes[1]; KeyNavigation.left: modeToggle1; KeyNavigation.right: modeToggle3 }
                                    ModeTab { id: modeToggle3; objectName: "gamesModeMix"; modeIndex: 3; labelText: Words.bigPictureArtModes[2]; KeyNavigation.left: modeToggle2; KeyNavigation.right: modeToggle4 }
                                    ModeTab { id: modeToggle4; objectName: "gamesModeList"; modeIndex: 4; labelText: Words.desktopViewModes[1]; KeyNavigation.left: modeToggle3; KeyNavigation.right: consoleOptBtn }
                                }
                            }
                            Walkable {
                                id: consoleOptBtn
                                objectName: "gamesConsoleOptions"
                                controller: frame.controller
                                height: 38 * root.px
                                width: conOptRow.implicitWidth + 24 * root.px
                                Accessible.name: Words.desktopConsoleOptionsLabel
                                onActivated: Actions.consoleOptions(root.inConsoles && root.selectedConsole ? root.selectedConsole.key : (root.focusedCell ? root.focusedCell.consoleName : Browse.section))
                                KeyNavigation.left: modeToggle4
                                KeyNavigation.up: status.search
                                KeyNavigation.down: root.inConsoles ? consoleGrid : (root.inList ? (listCells.count > 0 ? listCells : emptyFilterBtn) : (cells.count > 0 ? cells : emptyFilterBtn))
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 10 * root.px
                                    color: ink.glass
                                    border.width: 1 * root.px
                                    border.color: ink.plateEdge
                                }
                                Row {
                                    id: conOptRow
                                    anchors.centerIn: parent
                                    spacing: 8 * root.px
                                    PlanetSphere {
                                        unit: root.px
                                        planet: root.inConsoles ? root.consoleIndex : 0
                                        side: 16
                                        pixelScale: canvas.unit
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                    Line {
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: Words.desktopConsoleOptionsLabel
                                        color: Tokens.text
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                }
                                FocusRing { anchors.fill: parent; radius: 10 * root.px; visible: consoleOptBtn.activeFocus }
                            }
                        }
                    }
                    // VIEW 1: Consoles Mode (3-column cards + right 3-cover fan & 2x2 spec aside matching v2-library-consoles.png).
                    Item {
                        id: consolesModeWrap
                        objectName: "gamesConsolesMode"
                        visible: root.inConsoles
                        x: root.margin
                        y: root.workTop
                        width: root.width - 2 * root.margin
                        height: root.workHeight
                        Flickable {
                            id: consoleGrid
                            objectName: "gamesConsolesGrid"
                            x: 0
                            y: 0
                            width: parent.width - root.previewWidth - 24 * root.px
                            height: parent.height
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            readonly property int cols: 3
                            readonly property real cardGap: 14 * root.px
                            readonly property real cardW: Math.floor((width - (cols - 1) * cardGap) / cols)
                            readonly property real cardH: 112 * root.px
                            contentHeight: Math.ceil(consoleCards.count / cols) * (cardH + cardGap)
                            Repeater {
                                id: consoleCards
                                model: Library.consoles
                                Walkable {
                                    id: cCard
                                    required property int index
                                    required property string key
                                    required property string name
                                    required property string displayName
                                    required property string maker
                                    required property int year
                                    required property int count
                                    required property int played
                                    required property string glow
                                    required property string engineName
                                    required property bool libretro
                                    required property string screen
                                    required property bool startsEmpty
                                    objectName: "libConsoleCard." + cCard.index
                                    controller: frame.controller
                                    x: (cCard.index % consoleGrid.cols) * (consoleGrid.cardW + consoleGrid.cardGap)
                                    y: Math.floor(cCard.index / consoleGrid.cols) * (consoleGrid.cardH + consoleGrid.cardGap)
                                    width: consoleGrid.cardW
                                    height: consoleGrid.cardH
                                    Accessible.name: cCard.displayName
                                    onActiveFocusChanged: if (cCard.activeFocus) root.consoleIndex = cCard.index
                                    onActivated: {
                                        root.viewMode = 1
                                        Actions.openConsole(cCard.key)
                                    }
                                    KeyNavigation.left: cCard.index % consoleGrid.cols > 0 ? consoleCards.itemAt(cCard.index - 1) : null
                                    KeyNavigation.right: cCard.index % consoleGrid.cols + 1 < consoleGrid.cols && cCard.index + 1 < consoleCards.count ? consoleCards.itemAt(cCard.index + 1) : consoleBrowseBtn
                                    KeyNavigation.up: cCard.index >= consoleGrid.cols ? consoleCards.itemAt(cCard.index - consoleGrid.cols) : filterCyclePill
                                    KeyNavigation.down: cCard.index + consoleGrid.cols < consoleCards.count ? consoleCards.itemAt(cCard.index + consoleGrid.cols) : null
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: 14 * root.px
                                        color: Tokens.inputSurface
                                        border.width: cCard.activeFocus ? 0 : 1 * root.px
                                        border.color: ink.plateEdge
                                    }
                                    PlanetSphere {
                                        id: cCardSphere
                                        unit: root.px
                                        planet: cCard.index
                                        side: 26
                                        pixelScale: canvas.unit
                                        x: 16 * root.px
                                        y: 16 * root.px
                                    }
                                    Column {
                                        x: cCardSphere.x + cCardSphere.width + 10 * root.px
                                        y: 14 * root.px
                                        width: parent.width - x - cCardCorePill.width - 22 * root.px
                                        spacing: 2 * root.px
                                        Line {
                                            unit: root.px
                                            width: parent.width
                                            elide: Text.ElideRight
                                            text: cCard.name
                                            color: Tokens.textStrong
                                            size: 16
                                            weight: Font.Bold
                                        }
                                        Line {
                                            unit: root.px
                                            width: parent.width
                                            elide: Text.ElideRight
                                            text: Words.line([cCard.maker, cCard.year > 0 ? String(cCard.year) : ""])
                                            color: Tokens.muted
                                            size: 12
                                        }
                                    }
                                    Rectangle {
                                        id: cCardCorePill
                                        visible: cCard.engineName.length > 0
                                        x: parent.width - width - 14 * root.px
                                        y: 16 * root.px
                                        width: cCardCoreTxt.implicitWidth + 16 * root.px
                                        height: 24 * root.px
                                        radius: height / 2
                                        color: cCard.libretro ? ink.glass : root.successBg
                                        border.width: 1 * root.px
                                        border.color: cCard.libretro ? ink.plateEdge : root.successInk
                                        Line {
                                            id: cCardCoreTxt
                                            unit: root.px
                                            anchors.centerIn: parent
                                            text: cCard.engineName
                                            color: cCard.libretro ? Tokens.text : root.successInk
                                            size: 11
                                            weight: Font.DemiBold
                                        }
                                    }
                                    Line {
                                        unit: root.px
                                        x: 16 * root.px
                                        y: parent.height - height - 14 * root.px
                                        text: Words.games(cCard.count)
                                        color: Tokens.muted
                                        size: 13
                                    }
                                    Line {
                                        unit: root.px
                                        x: parent.width - width - 16 * root.px
                                        y: parent.height - height - 14 * root.px
                                        text: cCard.screen
                                        color: Tokens.muted
                                        size: 12
                                    }
                                    FocusRing {
                                        anchors.fill: parent
                                        radius: 14 * root.px
                                        gap: 3 * root.px
                                        thickness: 2.5 * root.px
                                        glowColor: ink.ringGlow
                                        glowBlur: 32 * root.px
                                        glowSpread: 8 * root.px
                                        bandRadius: 20 * root.px
                                        pixelScale: canvas.unit
                                        visible: cCard.activeFocus
                                    }
                                }
                            }
                        }
                        // Right Console Aside: 3-cover fan + 2x2 specs + Browse/Settings CTAs.
                        Rectangle {
                            id: consoleAside
                            objectName: "gamesConsoleAside"
                            x: parent.width - root.previewWidth
                            y: 0
                            width: root.previewWidth
                            height: parent.height
                            radius: 20 * root.px
                            color: ink.glass
                            border.width: 1 * root.px
                            border.color: ink.plateEdge
                            visible: root.selectedConsole !== null
                            Row {
                                id: cAsideHead
                                x: 24 * root.px
                                y: 24 * root.px
                                spacing: 14 * root.px
                                PlanetSphere {
                                    unit: root.px
                                    planet: root.consoleIndex
                                    side: 42
                                    pixelScale: canvas.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                }
                                Column {
                                    width: consoleAside.width - 104 * root.px
                                    spacing: 2 * root.px
                                    Line {
                                        unit: root.px
                                        width: parent.width
                                        elide: Text.ElideRight
                                        text: root.selectedConsole ? Words.line([root.selectedConsole.maker, root.selectedConsole.year > 0 ? String(root.selectedConsole.year) : ""]) : ""
                                        capitalization: Font.AllUppercase
                                        color: Tokens.muted
                                        size: 12
                                        weight: Font.Bold
                                        spacing: 0.08 * 12
                                    }
                                    Line {
                                        unit: root.px
                                        width: parent.width
                                        elide: Text.ElideRight
                                        text: root.selectedConsole ? root.selectedConsole.displayName : ""
                                        color: Tokens.textStrong
                                        size: 24
                                        weight: Font.Bold
                                    }
                                }
                            }
                            // 3-cover fan of the focused console's titles.
                            Item {
                                id: fanStage
                                objectName: "gamesConsoleFan"
                                x: 24 * root.px
                                y: cAsideHead.y + cAsideHead.height + 24 * root.px
                                width: parent.width - 48 * root.px
                                height: 174 * root.px
                                Repeater {
                                    model: root.selectedConsole ? Library.firstOf(root.selectedConsole.key, 3) : null
                                    RoundPicture {
                                        id: fanPic
                                        required property int index
                                        required property string cover
                                        required property string hero
                                        objectName: "gamesConsoleFanArt." + fanPic.index
                                        readonly property bool isCenter: fanPic.index === 0
                                        readonly property bool backdrop: !fanPic.isCenter
                                        z: isCenter ? 3 : (fanPic.index === 1 ? 1 : 2)
                                        width: (isCenter ? 116 : 98) * root.px
                                        height: (isCenter ? 156 : 132) * root.px
                                        x: (fanStage.width - width) / 2 + (isCenter ? 0 : (fanPic.index === 1 ? -76 * root.px : 76 * root.px))
                                        y: (fanStage.height - height) / 2 + (isCenter ? 0 : 10 * root.px)
                                        rotation: isCenter ? 0 : (fanPic.index === 1 ? -10 : 10)
                                        radius: 10 * root.px
                                        crop: true
                                        pixelScale: canvas.unit
                                        source: fanPic.cover.length > 0 ? fanPic.cover : fanPic.hero
                                    }
                                }
                            }
                            // 2x2 Console Spec Grid (Core, Count, Screen/Save Medium, Played).
                            Rectangle {
                                id: cSpecsCard
                                x: 24 * root.px
                                y: fanStage.y + fanStage.height + 20 * root.px
                                width: parent.width - 48 * root.px
                                height: 126 * root.px
                                radius: 14 * root.px
                                color: Tokens.inputSurface
                                border.width: 1 * root.px
                                border.color: ink.plateEdge
                                Grid {
                                    anchors.fill: parent
                                    anchors.margins: 16 * root.px
                                    columns: 2
                                    rowSpacing: 14 * root.px
                                    columnSpacing: 16 * root.px
                                    Repeater {
                                        model: Words.factLabels
                                        Column {
                                            id: cSpecItem
                                            required property int index
                                            required property string modelData
                                            width: (cSpecsCard.width - 48 * root.px) / 2
                                            spacing: 3 * root.px
                                            Line {
                                                unit: root.px
                                                text: cSpecItem.modelData
                                                capitalization: Font.AllUppercase
                                                color: Tokens.muted
                                                size: 11
                                                weight: Font.Bold
                                            }
                                            Line {
                                                unit: root.px
                                                width: parent.width
                                                elide: Text.ElideRight
                                                text: root.selectedConsole ? (cSpecItem.index === 0 ? Words.games(root.selectedConsole.count) : cSpecItem.index === 1 ? Words.count(root.selectedConsole.played) : cSpecItem.index === 2 ? root.selectedConsole.engineName : root.selectedConsole.screen) : ""
                                                color: cSpecItem.index === 2 ? root.successInk : Tokens.textStrong
                                                size: 15
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }
                                }
                            }
                            Column {
                                x: 24 * root.px
                                y: parent.height - height - 24 * root.px
                                width: parent.width - 48 * root.px
                                spacing: 10 * root.px
                                Pill {
                                    id: consoleBrowseBtn
                                    objectName: "gamesConsoleBrowse"
                                    width: parent.width
                                    controller: frame.controller
                                    unit: root.px
                                    button: PadGlyph.Accept
                                    label: root.selectedConsole ? Words.line([root.selectedConsole.name, Words.games(root.selectedConsole.count)]) : Words.desktopAllGamesLabel
                                    filled: true
                                    glows: false
                                    tall: 52
                                    glyphSide: 32
                                    labelSize: 16
                                    pixelScale: canvas.unit
                                    onActivated: {
                                        root.viewMode = 1
                                        if (root.selectedConsole)
                                            Actions.openConsole(root.selectedConsole.key)
                                    }
                                    KeyNavigation.left: consoleGrid
                                    KeyNavigation.down: consoleSettingsBtn
                                }
                                Pill {
                                    id: consoleSettingsBtn
                                    objectName: "gamesConsoleSettingsBtn"
                                    width: parent.width
                                    controller: frame.controller
                                    unit: root.px
                                    button: PadGlyph.Screensaver
                                    label: Words.desktopConsoleOptionsLabel
                                    outline: ink.pillLine
                                    tall: 46
                                    glyphSide: 28
                                    labelSize: 15
                                    pixelScale: canvas.unit
                                    onActivated: if (root.selectedConsole) Actions.consoleOptions(root.selectedConsole.key)
                                    KeyNavigation.left: consoleGrid
                                    KeyNavigation.up: consoleBrowseBtn
                                }
                            }
                        }
                    }
                    // VIEW 2: Empty Library Onboarding CTAs.
                    Item {
                        id: emptyOnboarding
                        objectName: "gamesEmptyOnboarding"
                        visible: root.noLibrary
                        x: root.margin
                        y: root.workTop
                        width: root.width - 2 * root.margin
                        height: root.workHeight
                        Rectangle {
                            anchors.centerIn: parent
                            width: 740 * root.px
                            height: emptyCol.implicitHeight + 80 * root.px
                            radius: 24 * root.px
                            color: ink.glass
                            border.width: 1 * root.px
                            border.color: ink.plateEdge
                            Column {
                                id: emptyCol
                                anchors.centerIn: parent
                                width: parent.width - 96 * root.px
                                spacing: 18 * root.px
                                Brand {
                                    unit: root.px
                                    named: false
                                    anchors.horizontalCenter: parent.horizontalCenter
                                }
                                Line {
                                    objectName: "emptyHeading"
                                    unit: root.px
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    text: Words.noGames
                                    wrapMode: Text.Wrap
                                    color: Tokens.textStrong
                                    size: 38
                                    weight: Font.Bold
                                }
                                Line {
                                    objectName: "emptyLine"
                                    unit: root.px
                                    width: parent.width
                                    horizontalAlignment: Text.AlignHCenter
                                    text: Words.addFolder
                                    wrapMode: Text.Wrap
                                    color: own.words
                                    size: 18
                                }
                                Row {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    spacing: 14 * root.px
                                    Pill {
                                        id: onboardFolderBtn
                                        objectName: "emptyConfigureFolder"
                                        controller: frame.controller
                                        focus: root.noLibrary
                                        unit: root.px
                                        button: PadGlyph.Accept
                                        label: Words.desktopSettingsHeading
                                        filled: true
                                        glows: false
                                        tall: 52
                                        glyphSide: 32
                                        labelSize: 16
                                        pixelScale: canvas.unit
                                        onActivated: Actions.openSection(nav.keys.length > 3 ? nav.keys[3] : "")
                                        KeyNavigation.up: ribbonConsolesChip
                                        KeyNavigation.right: onboardScanBtn
                                    }
                                    Pill {
                                        id: onboardScanBtn
                                        objectName: "emptyScanLibrary"
                                        controller: frame.controller
                                        unit: root.px
                                        button: PadGlyph.Screensaver
                                        label: Words.desktopLibraryManagerLabel
                                        outline: ink.pillLine
                                        tall: 52
                                        glyphSide: 32
                                        labelSize: 16
                                        pixelScale: canvas.unit
                                        onActivated: Actions.openSection(nav.keys.length > 3 ? nav.keys[3] : "")
                                        KeyNavigation.up: ribbonAllChip
                                        KeyNavigation.left: onboardFolderBtn
                                    }
                                }
                            }
                        }
                    }
                    // VIEW 3: Unified Game Grid / List + Left Interactive A-Z Rail + Right Preview Pane.
                    Item {
                        id: libSplit
                        objectName: "gamesSplit"
                        visible: !root.inConsoles && !root.noLibrary
                        x: root.margin
                        y: root.workTop
                        width: root.width - 2 * root.margin
                        height: root.workHeight
                        // Left interactive A-Z rail matching Pilot screens_main.js:548-552.
                        Column {
                            id: azRail
                            objectName: "gamesRail"
                            readonly property string activeLetter: Browse.letter
                            x: 0
                            y: 0
                            width: root.railWidth
                            height: parent.height
                            spacing: 2 * root.px
                            visible: cells.count > 0
                            Repeater {
                                id: letters
                                model: Browse.letters
                                Walkable {
                                    id: letterBtn
                                    required property int index
                                    required property string letter
                                    readonly property bool active: letterBtn.letter === Browse.letter
                                    objectName: "gamesRailLetter." + letterBtn.index
                                    controller: frame.controller
                                    width: root.railWidth
                                    height: Math.max(20 * root.px, Math.min(30 * root.px, Math.floor(azRail.height / Math.max(1, letters.count)) - 2 * root.px))
                                    Accessible.name: letterBtn.letter
                                    onActivated: {
                                        let at = -1
                                        for (let i = 0; i < letters.count; ++i)
                                            if (letters.itemAt(i).letter === Browse.letter)
                                                at = i
                                        if (at >= 0 && letterBtn.index !== at)
                                            Actions.stepLetter(letterBtn.index - at)
                                    }
                                    KeyNavigation.right: root.inList ? listCells : cells
                                    KeyNavigation.up: letterBtn.index > 0 ? letters.itemAt(letterBtn.index - 1) : filterCyclePill
                                    KeyNavigation.down: letterBtn.index + 1 < letters.count ? letters.itemAt(letterBtn.index + 1) : null
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: 8 * root.px
                                        color: letterBtn.active ? Tokens.accent : "transparent"
                                    }
                                    Line {
                                        unit: root.px
                                        anchors.centerIn: parent
                                        text: letterBtn.letter
                                        color: letterBtn.active ? Tokens.overAccent : Tokens.muted
                                        size: 13
                                        weight: letterBtn.active ? Font.Bold : Font.Medium
                                    }
                                    FocusRing { anchors.fill: parent; radius: 8 * root.px; visible: letterBtn.activeFocus }
                                }
                            }
                        }
                        // Center Pane: 2D / 3D / Miximage GridView.
                        GridView {
                            id: cells
                            objectName: "gamesGrid"
                            visible: !root.inList && cells.count > 0
                            x: root.railWidth + 14 * root.px - root.reach
                            y: -root.reach
                            width: root.gridWidth + 2 * root.reach
                            height: root.rowsHeight + 2 * root.reach
                            leftMargin: root.reach
                            rightMargin: root.reach
                            topMargin: root.reach
                            bottomMargin: root.reach
                            clip: true
                            focus: !root.inConsoles && !root.inList && !root.noLibrary && cells.count > 0
                            cellWidth: root.tileWidth + root.tileGap
                            cellHeight: root.tileHeight + root.tileGap
                            highlightFollowsCurrentItem: false
                            keyNavigationEnabled: true
                            boundsBehavior: Flickable.StopAtBounds
                            readonly property int lastFirst: Math.max(0, Math.ceil(cells.count / root.columns) - root.rowsShown)
                            property int firstRow: 0
                            readonly property int focusRow: Math.floor(Math.max(0, cells.currentIndex) / root.columns)
                            onFocusRowChanged: cells.firstRow = Math.max(0, Math.min(cells.firstRow, cells.focusRow), cells.focusRow - root.rowsShown + 1)
                            signal placeRows()
                            onPlaceRows: cells.contentY = cells.originY - cells.topMargin + cells.cellHeight * cells.firstRow
                            onFirstRowChanged: cells.placeRows()
                            onHeightChanged: cells.placeRows()
                            onWidthChanged: cells.placeRows()
                            onCountChanged: {
                                if (cells.firstRow > cells.lastFirst)
                                    cells.firstRow = cells.lastFirst
                                cells.placeRows()
                            }
                            onMovementEnded: {
                                cells.firstRow = Math.max(0, Math.min(cells.lastFirst, Math.round((cells.contentY - cells.originY + cells.topMargin) / cells.cellHeight)))
                                cells.placeRows()
                            }
                            model: Browse.games
                            WheelHandler {
                                onWheel: (event) => {
                                    const notches = Math.max(1, Math.round(Math.abs(event.angleDelta.y) / 120))
                                    cells.firstRow = Math.max(0, Math.min(cells.lastFirst, cells.firstRow + (event.angleDelta.y < 0 ? notches : -notches)))
                                    event.accepted = true
                                }
                            }
                            Keys.onLeftPressed: (event) => {
                                if (cells.currentIndex % root.columns === 0 && letters.count > 0)
                                    letters.itemAt(0).forceActiveFocus()
                                else
                                    event.accepted = false
                            }
                            Keys.onRightPressed: (event) => {
                                if (cells.currentIndex % root.columns === root.columns - 1 || cells.currentIndex + 1 >= cells.count)
                                    startPill.forceActiveFocus()
                                else
                                    event.accepted = false
                            }
                            Keys.onUpPressed: (event) => {
                                if (cells.currentIndex < root.columns) {
                                    filterCyclePill.forceActiveFocus()
                                    event.accepted = true
                                } else {
                                    event.accepted = false
                                }
                            }
                            delegate: Cell {
                                id: cell
                                readonly property bool lit: cell.GridView.isCurrentItem && cells.activeFocus
                                readonly property int row: Math.floor(cell.index / root.columns)
                                visible: cells.moving || (cell.row >= cells.firstRow && cell.row < cells.firstRow + root.rowsShown)
                                controller: frame.controller
                                objectName: "gamesTile." + cell.index
                                Accessible.name: cell.title
                                width: root.tileWidth
                                height: root.tileHeight
                                z: cell.lit ? 1 : 0
                                onActivated: Actions.play(cell.key)
                                onActiveFocusChanged: if (cell.activeFocus) Actions.focus(cell.key)
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 14 * root.px
                                    color: Tokens.surface
                                    border.width: cell.lit ? 0 : 1 * root.px
                                    border.color: ink.plateEdge
                                }
                                RoundPicture {
                                    id: picture
                                    objectName: "gamesTileCover." + cell.index
                                    readonly property string chosenArt: root.viewMode === 2 && cell.box3d.length > 0 ? cell.box3d : (root.viewMode === 3 && cell.miximage.length > 0 ? cell.miximage : cell.cover)
                                    x: 0
                                    y: 0
                                    width: parent.width
                                    height: parent.height - 56 * root.px
                                    visible: picture.chosenArt.length > 0
                                    source: picture.chosenArt
                                    crop: root.viewMode !== 2
                                    radius: 14 * root.px
                                    pixelScale: canvas.unit
                                }
                                Rectangle {
                                    objectName: "gamesTileBadge." + cell.index
                                    visible: cell.statesCount > 0 || cell.discCount > 1 || cell.patched
                                    x: 8 * root.px
                                    y: 8 * root.px
                                    width: tileBadgeWords.implicitWidth + 14 * root.px
                                    height: 22 * root.px
                                    radius: height / 2
                                    color: ink.glass
                                    Line {
                                        id: tileBadgeWords
                                        unit: root.px
                                        anchors.centerIn: parent
                                        text: Words.line([cell.statesCount > 0 ? Words.count(cell.statesCount) : "", cell.patched ? Words.bigPicturePatchedLabel : (cell.discCount > 1 ? Words.count(cell.discCount) : "")])
                                        color: Tokens.textStrong
                                        size: 11
                                        weight: Font.DemiBold
                                    }
                                }
                                Line {
                                    objectName: "tileTitle." + cell.index
                                    unit: root.px
                                    x: 12 * root.px
                                    y: parent.height - 48 * root.px
                                    width: parent.width - 24 * root.px
                                    text: cell.title
                                    elide: Text.ElideRight
                                    color: Tokens.textStrong
                                    size: 15
                                    weight: Font.DemiBold
                                }
                                Line {
                                    unit: root.px
                                    x: 12 * root.px
                                    y: parent.height - 24 * root.px
                                    width: parent.width - 24 * root.px
                                    text: Words.line([cell.year > 0 ? String(cell.year) : "", cell.genre, cell.lastPlayedWords])
                                    elide: Text.ElideRight
                                    color: Tokens.muted
                                    size: 12
                                }
                                FocusRing {
                                    objectName: "gamesRing." + cell.index
                                    visible: cell.lit
                                    anchors.fill: parent
                                    radius: 14 * root.px
                                    gap: 4 * root.px
                                    thickness: 3 * root.px
                                    glowColor: ink.ringGlow
                                    glowBlur: 36 * root.px
                                    glowSpread: 8 * root.px
                                    bandRadius: 21 * root.px
                                    pixelScale: canvas.unit
                                }
                            }
                        }
                        // Center Pane: List / Table View (viewMode === 4).
                        ListView {
                            id: listCells
                            objectName: "gamesListView"
                            visible: root.inList && listCells.count > 0
                            x: root.railWidth + 14 * root.px
                            y: 0
                            width: root.gridWidth
                            height: parent.height
                            clip: true
                            spacing: 8 * root.px
                            focus: root.inList && !root.noLibrary && listCells.count > 0
                            highlightMoveDuration: 0
                            keyNavigationEnabled: true
                            boundsBehavior: Flickable.StopAtBounds
                            model: root.inList ? Browse.games : null
                            Keys.onLeftPressed: if (letters.count > 0) letters.itemAt(0).forceActiveFocus()
                            Keys.onRightPressed: startPill.forceActiveFocus()
                            Keys.onUpPressed: (event) => {
                                if (listCells.currentIndex <= 0) {
                                    filterCyclePill.forceActiveFocus()
                                    event.accepted = true
                                } else {
                                    event.accepted = false
                                }
                            }
                            delegate: Cell {
                                id: rowCell
                                readonly property bool lit: rowCell.ListView.isCurrentItem && listCells.activeFocus
                                controller: frame.controller
                                objectName: "gamesListRow." + rowCell.index
                                Accessible.name: rowCell.title
                                width: listCells.width
                                height: 70 * root.px
                                onActivated: Actions.play(rowCell.key)
                                onActiveFocusChanged: if (rowCell.activeFocus) Actions.focus(rowCell.key)
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 12 * root.px
                                    color: rowCell.lit ? Tokens.surfaceRaised : Tokens.inputSurface
                                    border.width: rowCell.lit ? 0 : 1 * root.px
                                    border.color: ink.plateEdge
                                }
                                RoundPicture {
                                    id: rowThumb
                                    x: 12 * root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 40 * root.px
                                    height: 52 * root.px
                                    radius: 6 * root.px
                                    crop: true
                                    pixelScale: canvas.unit
                                    source: rowCell.cover.length > 0 ? rowCell.cover : rowCell.hero
                                }
                                Column {
                                    x: rowThumb.x + rowThumb.width + 14 * root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - x - rowBadges.width - 28 * root.px
                                    spacing: 3 * root.px
                                    Line {
                                        unit: root.px
                                        width: parent.width
                                        elide: Text.ElideRight
                                        text: rowCell.title
                                        color: Tokens.textStrong
                                        size: 16
                                        weight: Font.DemiBold
                                    }
                                    Line {
                                        unit: root.px
                                        width: parent.width
                                        elide: Text.ElideRight
                                        text: Words.line([rowCell.consoleName, rowCell.year > 0 ? String(rowCell.year) : "", rowCell.genre])
                                        color: Tokens.muted
                                        size: 13
                                    }
                                }
                                Row {
                                    id: rowBadges
                                    x: parent.width - width - 16 * root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 8 * root.px
                                    Rectangle {
                                        visible: rowCell.patched
                                        height: 24 * root.px
                                        width: pLbl.implicitWidth + 14 * root.px
                                        radius: height / 2
                                        color: root.roseBg
                                        Line { id: pLbl; unit: root.px; anchors.centerIn: parent; text: Words.bigPicturePatchedLabel; color: ink.rose; size: 11; weight: Font.DemiBold }
                                    }
                                    Rectangle {
                                        visible: rowCell.discCount > 1
                                        height: 24 * root.px
                                        width: dLbl.implicitWidth + 14 * root.px
                                        radius: height / 2
                                        color: ink.glass
                                        Line { id: dLbl; unit: root.px; anchors.centerIn: parent; text: Words.line([Words.count(rowCell.discCount), Words.bigPictureDiscLabel]); color: Tokens.accent; size: 11; weight: Font.DemiBold }
                                    }
                                    Line {
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: rowCell.lastPlayedWords
                                        color: Tokens.muted
                                        size: 13
                                    }
                                }
                                FocusRing {
                                    anchors.fill: parent
                                    radius: 12 * root.px
                                    pixelScale: canvas.unit
                                    visible: rowCell.lit
                                }
                            }
                        }
                        // Empty filter match message inside grid pane.
                        Column {
                            visible: cells.count === 0
                            x: root.railWidth + 48 * root.px
                            anchors.verticalCenter: parent.verticalCenter
                            width: root.gridWidth - 64 * root.px
                            spacing: 14 * root.px
                            Line {
                                objectName: "emptyFilterHeading"
                                unit: root.px
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                text: Browse.emptyWords
                                color: Tokens.textStrong
                                size: 28
                                weight: Font.DemiBold
                            }
                            Pill {
                                id: emptyFilterBtn
                                objectName: "gamesClearFilters"
                                focus: !root.inConsoles && !root.noLibrary && cells.count === 0
                                anchors.horizontalCenter: parent.horizontalCenter
                                controller: frame.controller
                                unit: root.px
                                button: PadGlyph.Accept
                                label: Words.desktopClearFiltersLabel
                                filled: true
                                glows: false
                                tall: 46
                                glyphSide: 28
                                labelSize: 15
                                pixelScale: canvas.unit
                                KeyNavigation.up: filterCyclePill
                                KeyNavigation.left: letters.count > 0 ? letters.itemAt(0) : null
                                onActivated: Actions.setFilter(filterItems.count > 0 ? filterItems.itemAt(0).key : "")
                            }
                        }
                        // Right Preview Pane: video/still stage, marquee title, fav badge, fact chips, description, 2x2 specs, and CTA row.
                        Rectangle {
                            id: previewPanel
                            objectName: "gamesAside"
                            visible: root.focusedCell !== null
                            x: parent.width - root.previewWidth
                            y: 0
                            width: root.previewWidth
                            height: parent.height
                            radius: 20 * root.px
                            color: ink.glass
                            border.width: 1 * root.px
                            border.color: ink.plateEdge
                            Column {
                                id: previewTopCol
                                x: 20 * root.px
                                y: 20 * root.px
                                width: parent.width - 40 * root.px
                                spacing: 12 * root.px
                                // Top 16:9 media preview frame.
                                Rectangle {
                                    id: previewVideoWrap
                                    objectName: "gamesPreviewStage"
                                    width: parent.width
                                    height: 224 * root.px
                                    radius: 14 * root.px
                                    color: Tokens.surface
                                    border.width: 1 * root.px
                                    border.color: ink.plateEdge
                                    RoundPicture {
                                        anchors.fill: parent
                                        radius: 14 * root.px
                                        crop: true
                                        pixelScale: canvas.unit
                                        source: root.focusedArt
                                    }
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: 14 * root.px
                                        gradient: Gradient {
                                            GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0.25) }
                                            GradientStop { position: 0.6; color: "transparent" }
                                            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.72) }
                                        }
                                    }
                                    Rectangle {
                                        x: 10 * root.px
                                        y: 10 * root.px
                                        width: pvBadgeRow.implicitWidth + 18 * root.px
                                        height: 24 * root.px
                                        radius: height / 2
                                        color: ink.glass
                                        Row {
                                            id: pvBadgeRow
                                            anchors.centerIn: parent
                                            spacing: 6 * root.px
                                            Rectangle { width: 6 * root.px; height: 6 * root.px; radius: 3 * root.px; anchors.verticalCenter: parent.verticalCenter; color: root.successInk }
                                            Line { unit: root.px; anchors.verticalCenter: parent.verticalCenter; text: Words.desktopStripShot; capitalization: Font.AllUppercase; color: Tokens.textStrong; size: 11; weight: Font.DemiBold }
                                        }
                                    }
                                    Rectangle {
                                        x: parent.width - width - 10 * root.px
                                        y: 10 * root.px
                                        width: pvMuteTxt.implicitWidth + 18 * root.px
                                        height: 24 * root.px
                                        radius: height / 2
                                        color: ink.glass
                                        TapHandler { onTapped: root.previewMuted = !root.previewMuted }
                                        Line { id: pvMuteTxt; unit: root.px; anchors.centerIn: parent; text: root.previewMuted ? Words.desktopIdleStatus : Words.desktopRunningStatus; color: Tokens.muted; size: 11 }
                                    }
                                }
                                // Title + Favorite badge row.
                                Item {
                                    width: parent.width
                                    height: Math.max(titleWords.height, favBadgeBtn.height)
                                    Line {
                                        id: titleWords
                                        objectName: "gamesTitle"
                                        unit: root.px
                                        width: parent.width - favBadgeBtn.width - 10 * root.px
                                        text: root.focusedCell ? root.focusedCell.title : ""
                                        wrapMode: Text.WordWrap
                                        maximumLineCount: 2
                                        elide: Text.ElideRight
                                        color: Tokens.textStrong
                                        size: 24
                                        weight: Font.Bold
                                    }
                                    Walkable {
                                        id: favBadgeBtn
                                        objectName: "gamesFavBtn"
                                        controller: frame.controller
                                        x: parent.width - width
                                        y: 0
                                        height: 30 * root.px
                                        width: favBadgeTxt.implicitWidth + 20 * root.px
                                        Accessible.name: Words.desktopFavouriteLabel
                                        KeyNavigation.left: root.inList ? listCells : cells
                                        KeyNavigation.up: consoleOptBtn
                                        KeyNavigation.down: startPill
                                        onActivated: Actions.favourite(root.focusedCell?.key ?? "")
                                        Rectangle {
                                            anchors.fill: parent
                                            radius: height / 2
                                            color: root.focusedCell && root.focusedCell.favourite ? root.roseBg : Tokens.inputSurface
                                            border.width: 1 * root.px
                                            border.color: root.focusedCell && root.focusedCell.favourite ? ink.rose : ink.plateEdge
                                        }
                                        Line {
                                            id: favBadgeTxt
                                            unit: root.px
                                            anchors.centerIn: parent
                                            text: root.focusedCell && root.focusedCell.favourite ? Words.desktopUnfavouriteLabel : Words.desktopFavouriteLabel
                                            color: root.focusedCell && root.focusedCell.favourite ? ink.rose : Tokens.muted
                                            size: 12
                                            weight: Font.DemiBold
                                        }
                                        FocusRing { anchors.fill: parent; radius: height / 2; visible: favBadgeBtn.activeFocus }
                                    }
                                }
                                // Fact chips row.
                                Flow {
                                    id: chips
                                    objectName: "gamesChips"
                                    width: parent.width
                                    spacing: 6 * root.px
                                    component FactTag: Rectangle {
                                        id: ftag
                                        required property string tagText
                                        property color bg: Tokens.inputSurface
                                        property color fg: Tokens.text
                                        visible: ftag.tagText.length > 0
                                        height: 26 * root.px
                                        width: visible ? ftagTxt.implicitWidth + 16 * root.px : 0
                                        radius: height / 2
                                        color: ftag.bg
                                        border.width: 1 * root.px
                                        border.color: ink.plateEdge
                                        Line { id: ftagTxt; unit: root.px; anchors.centerIn: parent; text: ftag.tagText; color: ftag.fg; size: 12; weight: Font.Medium }
                                    }
                                    FactTag { objectName: "gamesConsole"; tagText: root.focusedCell ? root.focusedCell.consoleName : "" }
                                    FactTag { tagText: root.focusedYear }
                                    FactTag { objectName: "genreChip"; tagText: root.factsHere ? Browse.genre : "" }
                                    FactTag { objectName: "playersChip"; tagText: root.factsHere ? Browse.players : "" }
                                    FactTag { tagText: root.focusedCell && root.focusedCell.patched ? Words.bigPicturePatchedLabel : ""; bg: root.roseBg; fg: ink.rose }
                                    FactTag { tagText: root.focusedCell && root.focusedCell.discCount > 1 ? Words.line([Words.count(root.focusedCell.discCount), Words.bigPictureDiscLabel]) : "" }
                                }
                                Line {
                                    id: about
                                    objectName: "description"
                                    visible: root.factsHere && Browse.description.length > 0
                                    unit: root.px
                                    width: parent.width
                                    text: root.factsHere ? Browse.description : ""
                                    wrapMode: Text.WordWrap
                                    maximumLineCount: 4
                                    elide: Text.ElideRight
                                    color: own.words
                                    size: 14
                                    lineHeightMode: Text.FixedHeight
                                    lineHeight: 20
                                }
                            }
                            // Bottom 2x2 spec box + CTA buttons.
                            Column {
                                x: 20 * root.px
                                y: parent.height - height - 20 * root.px
                                width: parent.width - 40 * root.px
                                spacing: 12 * root.px
                                Rectangle {
                                    id: previewSpecs
                                    objectName: "gamesFacts"
                                    width: parent.width
                                    height: 112 * root.px
                                    radius: 14 * root.px
                                    color: Tokens.inputSurface
                                    border.width: 1 * root.px
                                    border.color: ink.plateEdge
                                    Grid {
                                        anchors.fill: parent
                                        anchors.margins: 14 * root.px
                                        columns: 2
                                        rowSpacing: 10 * root.px
                                        columnSpacing: 14 * root.px
                                        component SpecCell: Column {
                                            id: sc
                                            required property int factIndex
                                            required property string lbl
                                            required property string val
                                            property color valColor: Tokens.textStrong
                                            objectName: "gamesFact." + sc.factIndex
                                            width: (previewSpecs.width - 44 * root.px) / 2
                                            spacing: 2 * root.px
                                            Line { objectName: "gamesFactLabel." + sc.factIndex; unit: root.px; text: sc.lbl; capitalization: Font.AllUppercase; color: Tokens.muted; size: 11; weight: Font.Bold }
                                            Line { objectName: "gamesFactValue." + sc.factIndex; unit: root.px; width: parent.width; elide: Text.ElideRight; text: sc.val.length > 0 ? sc.val : Words.desktopDash; color: sc.valColor; size: 14; weight: Font.DemiBold }
                                        }
                                        SpecCell { factIndex: 0; lbl: Words.desktopFactCore; val: root.focusedCell ? root.focusedCell.consoleName : "" }
                                        SpecCell { factIndex: 1; lbl: Words.desktopFactLastPlayed; val: root.focusedCell ? root.focusedCell.lastPlayedWords : "" }
                                        SpecCell { factIndex: 2; lbl: Words.desktopStripStates; val: root.factsHere && Browse.states > 0 ? Words.count(Browse.states) : (root.focusedCell && root.focusedCell.statesCount > 0 ? Words.count(root.focusedCell.statesCount) : Words.count(0)); valColor: root.successInk }
                                        SpecCell { factIndex: 3; lbl: Words.desktopFactPlayed; val: root.factsHere ? Browse.timePlayed : "" }
                                    }
                                }
                                Row {
                                    id: actions
                                    objectName: "gamesActions"
                                    width: parent.width
                                    spacing: 6 * root.px
                                    Pill {
                                        id: startPill
                                        objectName: "gamesStart"
                                        controller: frame.controller
                                        unit: root.px
                                        button: PadGlyph.Accept
                                        label: root.focusedCell && root.focusedCell.statesCount > 0 ? Words.desktopResumeLabel : (root.startWords.length > 0 ? root.startWords : Words.desktopPlayLabel)
                                        filled: true
                                        glows: false
                                        tall: 44
                                        glyphSide: 22
                                        leadLetterSize: 12
                                        labelSize: 13
                                        lead: 6
                                        trail: 10
                                        gap: 5
                                        place: 0
                                        pixelScale: canvas.unit
                                        onActivated: Actions.play(root.focusedCell?.key ?? "")
                                        KeyNavigation.left: root.inList ? listCells : cells
                                        KeyNavigation.right: pagePill
                                        KeyNavigation.up: favBadgeBtn
                                    }
                                    Pill {
                                        id: pagePill
                                        objectName: "gamesPage"
                                        controller: frame.controller
                                        unit: root.px
                                        button: PadGlyph.Screensaver
                                        label: root.pageWords.length > 0 ? root.pageWords : Words.desktopDetailsLabel
                                        outline: ink.pillLine
                                        tall: 44
                                        glyphSide: 22
                                        letterSize: 11
                                        labelSize: 13
                                        lead: 6
                                        trail: 10
                                        gap: 5
                                        place: 1
                                        pixelScale: canvas.unit
                                        onActivated: Actions.openPage(root.focusedCell?.key ?? "")
                                        KeyNavigation.left: startPill
                                        KeyNavigation.right: menuPill
                                        KeyNavigation.up: favBadgeBtn
                                    }
                                    Pill {
                                        id: menuPill
                                        objectName: "gamesMenuBtn"
                                        controller: frame.controller
                                        unit: root.px
                                        button: PadGlyph.Options
                                        label: Words.places
                                        outline: ink.pillLine
                                        tall: 44
                                        glyphSide: 20
                                        letterSize: 10
                                        labelSize: 12
                                        lead: 6
                                        trail: 10
                                        gap: 5
                                        place: 2
                                        pixelScale: canvas.unit
                                        onActivated: Actions.openListCard()
                                        KeyNavigation.left: pagePill
                                        KeyNavigation.up: favBadgeBtn
                                    }
                                }
                            }
                        }
                    }
                    Binding {
                        cells.currentIndex: Browse.focusRow
                    }
                    Binding {
                        when: root.inList
                        listCells.currentIndex: Browse.focusRow
                    }
                    HelpLine {
                        objectName: "gamesHelp"
                        unit: root.px
                        controller: frame.controller
                        visible: !Browse.typing && !root.noLibrary
                        model: root.gamesHelp
                        ink: ink.help
                        Line {
                            objectName: "gamesFootSummary"
                            unit: root.px
                            text: root.inConsoles ? Words.summary(Library.consoles.count, Library.gameCount) : Words.line([Browse.heading, Browse.countLine])
                            color: ink.help
                            size: 16
                        }
                    }
                }
            }
        }
    }
}
