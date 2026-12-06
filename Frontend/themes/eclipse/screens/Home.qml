pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme
import "../parts"

// Eclipse 2.0 Home: landscape moon handover, hero marquee and video preview stage, 6-card art-only shelf, opaque Jump/Favorites panels, and 5-prompt + telemetry footer pills.
ThemeScreen {
    id: screen
    objectName: "homeScreen"
    role: ThemeScreen.Home
    splashPlace: splashPlace
    focusItems: [
        root.firstTile ?? status.search
    ]
    // Trusted host video preview stage bindings read by ThemeHost.qml's homeClipStage.
    readonly property string previewClipSource: root.currentTile ? root.currentTile.video : ""
    readonly property bool previewMuted: root.previewMuted
    readonly property bool previewClipActive: root.currentTile !== null && !root.resuming && Library.playVideos && screen.previewClipSource.length > 0 && encore.handed > 0.1
    NormalizedCanvas {
        id: canvas
        objectName: "homeCanvas"
        FocusScope {
            id: root
            objectName: "home"
            anchors.fill: parent
            focus: true
            property int current: 0
            property bool previewMuted: true
            property Item firstTile: null
            readonly property Item currentTile: tiles.count > 0 ? tiles.itemAt(Math.min(root.current, tiles.count - 1)) : null
            readonly property bool resuming: Session.hasGame && root.currentTile !== null && root.currentTile.key === Session.key
            readonly property int helpKind: root.resuming ? Help.Continue : Help.Game
            readonly property bool useShaderEffects: GraphicsInfo.api !== GraphicsInfo.Software
            readonly property color accentHairline: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 148 / 255)
            readonly property color glassStroke: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 56 / 255)
            readonly property color eyebrowBg: ink.isLight ? "#E8FFF8F3" : "#D611131C"
            readonly property color eyebrowBorder: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.22) : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.22)
            readonly property color eyebrowInk: ink.isLight ? Tokens.textStrong : Tokens.accent
            readonly property color panelFill: ink.isLight ? "#EBFFF8F3" : "#ED11131C"
            readonly property color panelBorder: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.16) : Qt.rgba(1, 1, 1, 0.10)
            readonly property color chipFill: ink.isLight ? "#FFFBF7" : "#181C2B"
            readonly property color chipBorder: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.18) : Qt.rgba(1, 1, 1, 0.12)
            Board {
                id: design
                designHeight: canvas.designHeight
            }
            Ink {
                id: ink
            }
            Encore {
                id: encore
            }
            ArtHues {
                id: shownHues
                key: root.currentTile ? root.currentTile.key : ""
                consoleHue: root.currentTile ? root.currentTile.consoleHue : NaN
            }
            readonly property var hues: shownHues.hues
            readonly property color heroAccent: root.hues.length > 0 ? Qt.hsla((((root.hues[0] % 360) + 360) % 360) / 360, 0.88, 0.66, 1) : Tokens.coronaColor
            readonly property color heroSecondary: root.hues.length > 1 ? Qt.hsla((((root.hues[1] % 360) + 360) % 360) / 360, 0.82, 0.58, 1) : root.heroAccent
            readonly property color heroTitleTint: ink.isLight ? ink.overScene : Qt.rgba(root.heroAccent.r * 0.45 + 0.55, root.heroAccent.g * 0.45 + 0.55, root.heroAccent.b * 0.45 + 0.55, 1)
            // Shared night/dawn/dusk forest-mountain-moon landscape backdrop with smooth moon handover.
            EclipseLandscape {
                id: backdrop
                objectName: "backdrop"
                anchors.fill: parent
                unit: design.unit
                pixelScale: canvas.unit
                tone: Tokens.tone
                accentColor: root.heroAccent
                secondaryColor: root.heroSecondary
                moonVisible: !encore.splashing
                terrainOffsetY: encore.splashing ? 56 * (1 - encore.h3.value) : 0
            }
            // Moon disc bounds alias matching Splash.qml's morph target (cx=230, cy=226, r=116 -> 114, 110, 232x232).
            Item {
                id: disc
                objectName: "disc"
                readonly property real pixelScale: canvas.unit
                visible: !encore.splashing
                x: 114 * design.unit
                y: 110 * design.unit
                width: 232 * design.unit
                height: 232 * design.unit
            }
            Item {
                id: splashPlace
                objectName: "splashPlace"
                anchors.fill: parent
            }
            Frame {
                id: frame
                anchors.fill: parent
                surfaceDrawn: false
                helpShown: false
                help: Help.entries(root.helpKind)
                padFamily: Device.family
                focus: true
                controller.navigationShown: false
                Connections {
                    target: frame.controller
                    function onActionInvoked(key) { Actions.act(key) }
                }
                Item {
                    x: -frame.safeX
                    y: -frame.safeY
                    width: root.width
                    height: root.height
                    // Header arriving during splash handover.
                    Item {
                        objectName: "arrivalHeader"
                        anchors.fill: parent
                        opacity: encore.headerOpacity
                        transform: Translate { y: encore.headerY * design.unit }
                        Rectangle {
                            objectName: "headerPill"
                            visible: ink.isLight
                            x: brand.x - 16 * design.unit
                            y: 80 * design.unit - height / 2
                            width: (nav.x + nav.width - brand.x) + 36 * design.unit
                            height: 54 * design.unit
                            radius: height / 2
                            color: ink.glass
                            border.width: 1 * design.unit
                            border.color: root.glassStroke
                        }
                        Brand {
                            id: brand
                            unit: design.unit
                            x: 96 * design.unit
                            y: 80 * design.unit - height / 2
                        }
                        Nav {
                            id: nav
                            unit: design.unit
                            controller: frame.controller
                            showHint: false
                            x: brand.x + brand.width + 64 * design.unit
                            y: 80 * design.unit - height / 2
                        }
                        Status {
                            id: status
                            unit: design.unit
                            controller: frame.controller
                            glassColor: ink.glass
                            pixelScale: canvas.unit
                            battery: true
                            batteryPicture: true
                            x: parent.width - 96 * design.unit - width
                            y: 80 * design.unit - height / 2
                            below: root.currentTile ?? (allGamesChip.visible ? allGamesChip : (belowFold.firstQuickItem ?? (belowFold.openCollectionsLinkItem.visible ? belowFold.openCollectionsLinkItem : null)))
                        }
                        Binding {
                            target: status.search
                            property: "focus"
                            value: tiles.count === 0
                        }
                    }
                    // Hero stage: left glass eyebrow + marquee/display title + metadata/auto-save + multi-line blurb, right 16:9 video/still stage + overlapping 3D box.
                    HomeHeroStage {
                        unit: design.unit
                        pixelScale: canvas.unit
                        currentTile: root.currentTile
                        resuming: root.resuming
                        useShaderEffects: root.useShaderEffects
                        previewMuted: root.previewMuted
                        encoreHanded: encore.handed
                        encoreMainOpacity: encore.mainOpacity
                        encoreMainX: encore.mainX
                        heroTitleTint: root.heroTitleTint
                        eyebrowBg: root.eyebrowBg
                        eyebrowBorder: root.eyebrowBorder
                        eyebrowInk: root.eyebrowInk
                        recentHeadingY: recentHeading.y
                        onToggleMuteRequested: root.previewMuted = !root.previewMuted
                    }
                    // Continue Playing 6-tile shelf + opaque below-fold Jump to System and Pinned & Favorites panels.
                    Item {
                        objectName: "arrivalRecent"
                        anchors.fill: parent
                        opacity: encore.recentOpacity
                        transform: Translate { y: encore.recentY * design.unit }
                        Line {
                            id: recentHeading
                            objectName: "recentHeading"
                            unit: design.unit
                            x: 96 * design.unit
                            y: 544 * design.unit
                            text: Words.continuePlaying.toLowerCase()
                            capitalization: Font.Capitalize
                            color: ink.overScene
                            size: 24
                            weight: Font.DemiBold
                        }
                        Line {
                            id: recentSub
                            objectName: "recentSub"
                            unit: design.unit
                            x: recentHeading.x + recentHeading.width + 14 * design.unit
                            y: recentHeading.y + (recentHeading.height - height) / 2 + 1 * design.unit
                            width: Math.max(40 * design.unit, (allGamesChip.visible ? allGamesChip.x : parent.width - 96 * design.unit) - x - 18 * design.unit)
                            text: Words.homeContinueSub
                            color: ink.overSceneSub
                            elide: Text.ElideRight
                            size: 14.5
                            weight: Font.Normal
                        }
                        Walkable {
                            id: allGamesChip
                            objectName: "allGamesChip"
                            controller: frame.controller
                            x: parent.width - 96 * design.unit - width
                            y: recentHeading.y + (recentHeading.height - height) / 2
                            visible: Library.gameCount > 0 && encore.handed > 0.1
                            width: allGamesLabel.implicitWidth + 28 * design.unit
                            height: 34 * design.unit
                            Accessible.name: Words.viewAllGames(Library.gameCount)
                            onActivated: Actions.openSection(nav.keys.length > 1 ? nav.keys[1] : "")
                            KeyNavigation.left: status.search
                            KeyNavigation.up: status.search
                            KeyNavigation.down: root.currentTile ?? (belowFold.openCollectionsLinkItem.visible ? belowFold.openCollectionsLinkItem : belowFold.firstQuickItem)
                            Rectangle {
                                anchors.fill: parent
                                radius: height / 2
                                color: root.eyebrowBg
                                border.width: allGamesChip.activeFocus ? 0 : 1 * design.unit
                                border.color: root.eyebrowBorder
                            }
                            Line {
                                id: allGamesLabel
                                objectName: "allGamesLabel"
                                unit: design.unit
                                x: 14 * design.unit
                                y: (parent.height - height) / 2
                                text: Words.viewAllGames(Library.gameCount)
                                color: ink.isLight ? Tokens.textStrong : Tokens.text
                                size: 13.5
                                weight: Font.DemiBold
                            }
                            FocusRing {
                                anchors.fill: parent
                                radius: allGamesChip.height / 2
                                gap: 3 * design.unit
                                thickness: 2 * design.unit
                                glowColor: ink.ringGlow
                                glowBlur: 24 * design.unit
                                glowSpread: 6 * design.unit
                                bandRadius: allGamesChip.height / 2 + 5 * design.unit
                                pixelScale: canvas.unit
                                visible: allGamesChip.visible && allGamesChip.activeFocus
                            }
                        }
                        // Six equal-width tiles across row.width; FocusRing frames tileCoverWrap art box ONLY.
                        Item {
                            id: row
                            objectName: "recent"
                            x: 96 * design.unit
                            y: recentHeading.y + recentHeading.height + 14 * design.unit
                            width: parent.width - 192 * design.unit
                            height: 318 * design.unit
                            readonly property real tileGap: 20 * design.unit
                            readonly property real tileW: Math.floor((row.width - 5 * row.tileGap) / 6)
                            readonly property real coverH: 252 * design.unit
                            Repeater {
                                id: tiles
                                model: Library.recent
                                onItemAdded: (index, item) => root.firstTile = index === 0 ? item : root.firstTile
                                Walkable {
                                    id: tile
                                    required property int index
                                    required property string key
                                    required property string title
                                    required property string hero
                                    required property string consoleName
                                    required property real consoleHue
                                    required property string facts
                                    required property string description
                                    required property string cover
                                    required property string box3d
                                    required property string miximage
                                    required property string marquee
                                    required property string video
                                    required property int year
                                    required property string genre
                                    required property bool played
                                    required property bool favourite
                                    required property string playedWords
                                    required property string heroPlayedWords
                                    required property string playersWords
                                    required property string engineName
                                    required property bool libretro
                                    required property string statePicture
                                    required property string stateWords
                                    required property int statesCount
                                    readonly property real u: design ? design.unit : 1
                                    readonly property real ps: canvas ? canvas.unit : 1
                                    readonly property real radius: 15 * tile.u
                                    controller: frame.controller
                                    objectName: "tile." + tile.index
                                    focus: tile.index === 0
                                    Accessible.name: tile.title
                                    x: tile.index * (row.tileW + row.tileGap)
                                    y: 0
                                    width: row.tileW
                                    height: row.height
                                    visible: tile.index < 6
                                    onActivated: Actions.play(tile.key)
                                    onActiveFocusChanged: {
                                        if (!tile.activeFocus)
                                            return
                                        root.current = tile.index
                                        Actions.focus(tile.key)
                                    }
                                    KeyNavigation.left: tile.index > 0 ? tiles.itemAt(tile.index - 1) : null
                                    KeyNavigation.right: tiles.count > tile.index + 1 && tile.index < 5 ? tiles.itemAt(tile.index + 1) : null
                                    KeyNavigation.up: tile.index >= 4 && allGamesChip.visible ? allGamesChip : status.search
                                    KeyNavigation.down: belowFold.firstQuickItem ?? (belowFold.browseAllConsolesItem.visible ? belowFold.browseAllConsolesItem : (belowFold.openCollectionsLinkItem.visible ? belowFold.openCollectionsLinkItem : (allGamesChip.visible ? allGamesChip : null)))
                                    Glow {
                                        objectName: "tileShadow." + tile.index
                                        x: tileCoverWrap.x
                                        y: tileCoverWrap.y
                                        width: tileCoverWrap.width
                                        height: tileCoverWrap.height
                                        visible: tile.visible && !tile.activeFocus
                                        radius: tile.radius
                                        color: Qt.rgba(0, 0, 0, 0.48)
                                        blur: 24 * tile.u
                                        offsetY: 10 * tile.u
                                        pixelScale: tile.ps
                                    }
                                    // Art-only frame: dimmed ambient backdrop behind crisp uncropped save state or cover art.
                                    Rectangle {
                                        id: tileCoverWrap
                                        objectName: "tileCoverWrap." + tile.index
                                        x: 0
                                        y: 0
                                        width: parent.width
                                        height: row.coverH
                                        radius: tile.radius
                                        color: ink.isLight ? "#201730" : "#0A0D18"
                                        border.width: tile.activeFocus ? 0 : 1.5 * tile.u
                                        border.color: ink.isLight ? Qt.rgba(1, 1, 1, 0.22) : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.14)
                                        readonly property bool hasStatePic: tile.statePicture.length > 0
                                        readonly property string artSrc: tile.visible ? (hasStatePic ? tile.statePicture : (tile.cover.length > 0 ? tile.cover : tile.hero)) : ""
                                        RoundPicture {
                                            objectName: "tileArtBg." + tile.index
                                            anchors.fill: parent
                                            visible: tileCoverWrap.artSrc.length > 0
                                            source: tileCoverWrap.artSrc
                                            radius: tile.radius
                                            crop: true
                                            opacity: 0.30
                                            pixelScale: tile.ps
                                        }
                                        RoundPicture {
                                            objectName: "tileArt." + tile.index
                                            anchors.fill: parent
                                            anchors.margins: tileCoverWrap.hasStatePic ? 0 : 8 * tile.u
                                            visible: tileCoverWrap.artSrc.length > 0
                                            source: tileCoverWrap.artSrc
                                            radius: tileCoverWrap.hasStatePic ? tile.radius : 8 * tile.u
                                            crop: false
                                            pixelScale: tile.ps
                                        }
                                        Rectangle {
                                            id: tileFallbackBg
                                            objectName: "tileFallbackBg." + tile.index
                                            anchors.fill: parent
                                            visible: tile.visible && tileCoverWrap.artSrc.length === 0
                                            radius: tile.radius
                                            readonly property real h: isNaN(tile.consoleHue) ? 0.68 : ((((tile.consoleHue % 360) + 360) % 360) / 360)
                                            gradient: Gradient {
                                                GradientStop { position: 0.0; color: Qt.hsla(tileFallbackBg.h, 0.36, 0.19, 1) }
                                                GradientStop { position: 1.0; color: Qt.hsla(tileFallbackBg.h, 0.42, 0.09, 1) }
                                            }
                                            Column {
                                                anchors.centerIn: parent
                                                width: parent.width - 24 * tile.u
                                                spacing: 10 * tile.u
                                                Rectangle {
                                                    anchors.horizontalCenter: parent.horizontalCenter
                                                    width: Math.min(parent.width, tileFallbackConsole.implicitWidth + 18 * tile.u)
                                                    height: 24 * tile.u
                                                    radius: height / 2
                                                    color: Qt.rgba(1, 1, 1, 0.10)
                                                    border.width: 1 * tile.u
                                                    border.color: Qt.rgba(1, 1, 1, 0.18)
                                                    Line {
                                                        id: tileFallbackConsole
                                                        objectName: "tileFallbackConsole." + tile.index
                                                        unit: tile.u
                                                        anchors.centerIn: parent
                                                        width: Math.min(implicitWidth, parent.width - 14 * tile.u)
                                                        text: tile.consoleName
                                                        capitalization: Font.AllUppercase
                                                        color: "#E8E6F0"
                                                        elide: Text.ElideRight
                                                        horizontalAlignment: Text.AlignHCenter
                                                        size: 11.5
                                                        weight: Font.DemiBold
                                                    }
                                                }
                                                Line {
                                                    objectName: "tileFallbackTitle." + tile.index
                                                    unit: tile.u
                                                    width: parent.width
                                                    text: tile.title
                                                    color: "#F4F1EC"
                                                    horizontalAlignment: Text.AlignHCenter
                                                    wrapMode: Text.WordWrap
                                                    maximumLineCount: 3
                                                    elide: Text.ElideRight
                                                    size: 16
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Rectangle {
                                            objectName: "tileStateTag." + tile.index
                                            x: 10 * tile.u
                                            y: 10 * tile.u
                                            visible: tile.visible && tile.statesCount > 0
                                            width: tileStateWords.implicitWidth + 18 * tile.u
                                            height: 24 * tile.u
                                            radius: height / 2
                                            color: "#DB07080F"
                                            border.width: 1 * tile.u
                                            border.color: Qt.rgba(1, 1, 1, 0.16)
                                            Line {
                                                id: tileStateWords
                                                objectName: "tileStateWords." + tile.index
                                                unit: tile.u
                                                x: 9 * tile.u
                                                y: (parent.height - height) / 2
                                                text: Words.statesBadge(tile.statesCount)
                                                color: "#F4F1EC"
                                                size: 11.5
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }
                                    // FocusRing binds around tileCoverWrap art box only while keeping tile as parent.
                                    FocusRing {
                                        objectName: "tileRing"
                                        x: tileCoverWrap.x
                                        y: tileCoverWrap.y
                                        width: tileCoverWrap.width
                                        height: tileCoverWrap.height
                                        radius: tile.radius
                                        gap: 4 * tile.u
                                        thickness: 3 * tile.u
                                        glowColor: ink.ringGlow
                                        glowBlur: 36 * tile.u
                                        glowSpread: 8 * tile.u
                                        bandRadius: tile.radius + 7 * tile.u
                                        pixelScale: tile.ps
                                        visible: tile.visible && tile.activeFocus
                                        opacity: encore.handed
                                    }
                                    // Below art box: title and console · core symbol + playtime row.
                                    Line {
                                        objectName: "tileTitle." + tile.index
                                        unit: tile.u
                                        x: 2 * tile.u
                                        y: tileCoverWrap.height + 10 * tile.u
                                        width: parent.width - 4 * tile.u
                                        text: tile.title
                                        color: ink.overScene
                                        elide: Text.ElideRight
                                        size: 15.5
                                        weight: Font.DemiBold
                                    }
                                    Row {
                                        id: tileMetaRow
                                        x: 2 * tile.u
                                        y: tileCoverWrap.height + 34 * tile.u
                                        spacing: 5 * tile.u
                                        Line {
                                            objectName: "tileFacts." + tile.index
                                            unit: tile.u
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: Math.min(implicitWidth, Math.max(20 * tile.u, tile.width - 4 * tile.u - (tilePlayed.visible ? tilePlayed.width + 8 * tile.u : 0) - (tileCoreSymbol.visible ? tileCoreSymbol.width + 5 * tile.u : 0)))
                                            text: Words.line([tile.consoleName, tile.engineName])
                                            color: ink.overSceneSub
                                            elide: Text.ElideRight
                                            size: 12.5
                                            weight: Font.Normal
                                        }
                                        CoreSymbol {
                                            id: tileCoreSymbol
                                            objectName: "tileCoreSymbol." + tile.index
                                            anchors.verticalCenter: parent.verticalCenter
                                            visible: tile.engineName.length > 0
                                            name: tile.engineName
                                            libretro: tile.libretro
                                            side: 12
                                            unit: tile.u
                                            fallbackInk: ink.overSceneSub
                                            cut: ink.isLight ? "#2B1A45" : "#07080F"
                                        }
                                    }
                                    Line {
                                        id: tilePlayed
                                        objectName: "tilePlayed." + tile.index
                                        unit: tile.u
                                        readonly property string sessionPlayedText: tile.key === Session.key && Session.hasGame && Session.played > 0 ? Words.compactPlayed(Session.played) : ""
                                        readonly property string shownPlayedText: tile.playedWords.length > 0 ? tile.playedWords : tilePlayed.sessionPlayedText
                                        visible: tilePlayed.shownPlayedText.length > 0
                                        x: parent.width - 2 * tile.u - width
                                        y: tileCoverWrap.height + 34 * tile.u
                                        width: Math.min(implicitWidth, 72 * tile.u)
                                        text: tilePlayed.shownPlayedText
                                        color: ink.overSceneSub
                                        elide: Text.ElideRight
                                        size: 12
                                        weight: Font.Normal
                                    }
                                }
                            }
                        }
                        // Below-fold opaque 2-column panels: left Jump to System, right Pinned & Favorites.
                        HomeBelowFold {
                            id: belowFold
                            x: 96 * design.unit
                            y: row.y + row.height + 24 * design.unit
                            width: parent.width - 192 * design.unit
                            visible: (Library.consoles.count > 0 || Library.favourites.count > 0) && encore.handed > 0.1
                            opacity: encore.footerOpacity
                            unit: design.unit
                            pixelScale: canvas.unit
                            controller: frame.controller
                            navKeys: nav.keys
                            panelFill: root.panelFill
                            panelBorder: root.panelBorder
                            chipFill: root.chipFill
                            chipBorder: root.chipBorder
                            currentTile: root.currentTile
                            allGamesChip: allGamesChip
                            searchItem: status.search
                        }
                    }
                    // Bottom footer: left opaque 5-prompt help pill and right opaque library telemetry pill.
                    Item {
                        objectName: "help"
                        anchors.fill: parent
                        opacity: encore.footerOpacity
                        Item {
                            id: homeFooter
                            objectName: "homeFooter"
                            x: 96 * design.unit
                            y: 1110 * design.unit
                            width: parent.width - 192 * design.unit
                            height: 46 * design.unit
                        Rectangle {
                            id: homeHelpPill
                            objectName: "homeHelpPill"
                            x: 0
                            anchors.verticalCenter: parent.verticalCenter
                            width: homeHelpRow.implicitWidth + 36 * design.unit
                            height: 46 * design.unit
                            radius: height / 2
                            color: root.panelFill
                            border.width: 1 * design.unit
                            border.color: root.panelBorder
                            Row {
                                id: homeHelpRow
                                x: 18 * design.unit
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 20 * design.unit
                                FooterPrompt {
                                    objectName: "help-ResumePlay"
                                    wordsItem.objectName: "helpWords-ResumePlay"
                                    unit: design.unit
                                    button: PadGlyph.Accept
                                    lead: true
                                    label: Words.homeResumeOrPlay
                                    onTriggered: Actions.play(root.currentTile?.key ?? "")
                                }
                                FooterPrompt {
                                    objectName: "help-LaunchFresh"
                                    wordsItem.objectName: "helpWords-LaunchFresh"
                                    unit: design.unit
                                    button: PadGlyph.Search
                                    label: Words.homeLaunchFresh
                                    onTriggered: Actions.playFresh(root.currentTile?.key ?? "")
                                }
                                FooterPrompt {
                                    objectName: "help-GameDetails"
                                    wordsItem.objectName: "helpWords-GameDetails"
                                    unit: design.unit
                                    button: PadGlyph.Screensaver
                                    label: Words.homeGameDetails
                                    onTriggered: Actions.openPage(root.currentTile?.key ?? "")
                                }
                                FooterPrompt {
                                    objectName: "help-SwitchTab"
                                    wordsItem.objectName: "helpWords-SwitchTab"
                                    unit: design.unit
                                    button: PadGlyph.PageUp
                                    secondButton: PadGlyph.PageDown
                                    label: Words.homeSwitchTab
                                    onTriggered: Actions.stepSection(1)
                                }
                                Row {
                                    objectName: "help-QuickMenu"
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 8 * design.unit
                                    TapHandler {
                                        onTapped: Actions.openHomeCard()
                                    }
                                    Glyph {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        button: PadGlyph.Menu
                                        family: Device.family
                                        leads: false
                                        boxMenu: true
                                        boxSide: 24
                                        boxRadius: 6
                                        boxPadding: 8
                                        wordSize: 12
                                        ring: Tokens.muted
                                        ink: Tokens.text
                                    }
                                    Line {
                                        objectName: "helpWords-QuickMenu"
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        text: Words.homeQuickMenu
                                        color: Tokens.text
                                        size: 15
                                        weight: Font.Normal
                                    }
                                }
                            }
                        }
                        Rectangle {
                            id: homeTelemetryPill
                            objectName: "homeTelemetryPill"
                            x: parent.width - width
                            anchors.verticalCenter: parent.verticalCenter
                            width: homeTelemetryWords.implicitWidth + 36 * design.unit
                            height: 46 * design.unit
                            radius: height / 2
                            color: root.panelFill
                            border.width: 1 * design.unit
                            border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.24)
                            Line {
                                id: homeTelemetryWords
                                objectName: "homeTelemetryWords"
                                unit: design.unit
                                anchors.centerIn: parent
                                text: Words.homeFooterSummary(Library.gameCount, Library.consoles.count, Library.nativeCoreCount, Library.libretroCoreCount)
                                color: Tokens.muted
                                size: 14.5
                                weight: Font.Normal
                            }
                        }
                        }
                    }
                }
            }
        }
    }
}
